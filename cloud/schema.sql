-- The account service's one table: each person's settings backup, seen and changed by them alone.

create table if not exists public.user_backups (
  user_id uuid primary key references auth.users (id) on delete cascade,
  payload jsonb not null default '{}'::jsonb,
  app_version text not null default '',
  updated_at timestamptz not null default now(),
  constraint payload_size check (octet_length(payload::text) <= 2097152),
  constraint app_version_size check (char_length(app_version) <= 40)
);

alter table public.user_backups enable row level security;
revoke all on table public.user_backups from public, anon, authenticated;
grant select, insert, update, delete on table public.user_backups to authenticated;

drop policy if exists "Users can read their own backup" on public.user_backups;
create policy "Users can read their own backup" on public.user_backups
  for select to authenticated using ((select auth.uid()) = user_id);
drop policy if exists "Users can insert their own backup" on public.user_backups;
create policy "Users can insert their own backup" on public.user_backups
  for insert to authenticated with check ((select auth.uid()) = user_id);
drop policy if exists "Users can update their own backup" on public.user_backups;
create policy "Users can update their own backup" on public.user_backups
  for update to authenticated using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);
drop policy if exists "Users can delete their own backup" on public.user_backups;
create policy "Users can delete their own backup" on public.user_backups
  for delete to authenticated using ((select auth.uid()) = user_id);

-- the server's own clock says when a backup was made
create or replace function public.touch_backup() returns trigger
  language plpgsql security invoker set search_path = '' as $$
begin
  new.updated_at := now();
  return new;
end $$;
revoke execute on function public.touch_backup() from public, anon, authenticated;
drop trigger if exists touch_backup on public.user_backups;
create trigger touch_backup before insert or update on public.user_backups
  for each row execute function public.touch_backup();

create schema if not exists private;
revoke all on schema private from public, anon;
grant usage on schema private to authenticated;

-- whoever switched the second step on is let in only after it
create or replace function private.strong() returns boolean
  language sql stable security definer set search_path = '' as $$
  select coalesce((select auth.jwt()) ->> 'aal', '') = 'aal2'
    or not exists (select 1 from auth.mfa_factors f where f.user_id = (select auth.uid()) and f.status = 'verified')
$$;
revoke execute on function private.strong() from public, anon;
grant execute on function private.strong() to authenticated;

-- the backup's key, itself locked: with the password, and with the recovery code
alter table public.user_backups add column if not exists keys jsonb not null default '{}'::jsonb;
alter table public.user_backups drop constraint if exists keys_size;
alter table public.user_backups add constraint keys_size check (octet_length(keys::text) <= 2000);
drop policy if exists "Only after the second step" on public.user_backups;
create policy "Only after the second step" on public.user_backups
  as restrictive for all to authenticated using ((select private.strong())) with check ((select private.strong()));

-- the two pictures of a profile, sealed on the PC they come from
insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
  values ('pictures', 'pictures', false, 4194304, array['application/octet-stream']) on conflict (id) do nothing;
drop policy if exists "Own pictures" on storage.objects;
create policy "Own pictures" on storage.objects for all to authenticated
  using (bucket_id = 'pictures' and name in ((select auth.uid())::text || '/pic', (select auth.uid())::text || '/back') and (select private.strong()))
  with check (bucket_id = 'pictures' and name in ((select auth.uid())::text || '/pic', (select auth.uid())::text || '/back') and (select private.strong()));

-- a lost phone: the recovery code takes the second step away again. Only its hash is here.
create table if not exists private.rescue (
  user_id uuid primary key references auth.users (id) on delete cascade,
  hash bytea not null
);
alter table private.rescue enable row level security;
revoke all on table private.rescue from public, anon, authenticated;

create or replace function public.set_rescue(secret text) returns void
  language plpgsql security definer set search_path = '' as $$
begin
  if (select auth.uid()) is null or not private.strong() or secret !~ '^[0-9a-f]{64}$' then
    raise exception 'not allowed';
  end if;
  insert into private.rescue (user_id, hash) values ((select auth.uid()), sha256(convert_to(secret, 'UTF8')))
    on conflict (user_id) do update set hash = excluded.hash;
end $$;

-- it works once, and ten tries a day are enough for whoever has it
create or replace function public.use_rescue(secret text) returns boolean
  language plpgsql security definer set search_path = '' as $$
declare me uuid := (select auth.uid());
begin
  if me is null then
    return false;
  end if;
  perform pg_advisory_xact_lock(hashtextextended(me::text || 'rescue', 0));
  delete from private.tries t where t.user_id = me and t.what = 'rescue' and t.at < now() - interval '1 day';
  if (select count(*) from private.tries t where t.user_id = me and t.what = 'rescue') >= 10 then
    return false;
  end if;
  delete from private.rescue r where r.user_id = me and r.hash = sha256(convert_to(secret, 'UTF8'));
  if not found then
    insert into private.tries (user_id, what) values (me, 'rescue');
    return false;
  end if;
  delete from auth.mfa_factors f where f.user_id = me;
  return true;
end $$;

-- a new recovery code: what the server knows it by and the backup's key locked with it change together, or neither does
create or replace function public.new_rescue(secret text, key_ text) returns timestamptz
  language plpgsql security definer set search_path = '' as $$
declare me uuid := (select auth.uid()); r timestamptz;
begin
  if me is null or not private.strong() or secret !~ '^[0-9a-f]{64}$' or key_ !~ '^[A-Za-z0-9+/=]+$' or char_length(key_) not between 40 and 400 then
    raise exception 'not allowed';
  end if;
  update public.user_backups b set keys = b.keys || jsonb_build_object('code', key_) where b.user_id = me returning b.updated_at into r;
  if r is null then
    return null;
  end if;
  insert into private.rescue (user_id, hash) values (me, sha256(convert_to(secret, 'UTF8')))
    on conflict (user_id) do update set hash = excluded.hash;
  return r;
end $$;

-- the account and all its rows. Its files go first, by the program: rows without their owner nobody could find again.
create or replace function public.delete_me() returns void
  language plpgsql security definer set search_path = '' as $$
declare me uuid := (select auth.uid());
begin
  if me is null or not private.strong() then
    raise exception 'not allowed';
  end if;
  if exists (select 1 from storage.objects o where o.bucket_id in ('chats', 'pictures') and o.name like me::text || '/%') then
    raise exception 'files left';
  end if;
  delete from auth.users u where u.id = me;
end $$;
revoke execute on function public.set_rescue(text), public.new_rescue(text, text), public.use_rescue(text), public.delete_me() from public, anon;
grant execute on function public.set_rescue(text), public.new_rescue(text, text), public.use_rescue(text), public.delete_me() to authenticated;


-- Profiles: off until somebody switches theirs on. Unlike the backup, what is on it can be read here: who types the whole @name sees it.
-- Nobody reaches these tables themselves; everything goes through the functions below, and none of them lists or suggests anybody.
create table if not exists public.profiles (
  user_id uuid primary key references auth.users (id) on delete cascade,
  handle text not null unique,
  handle_at timestamptz not null default now(),
  name text not null default '',
  about text not null default '',
  look jsonb not null default '{}'::jsonb,
  pic text not null default '',
  back text not null default '',
  asks boolean not null default true,
  updated_at timestamptz not null default now(),
  constraint handle_form check (handle ~ '^[a-z0-9][a-z0-9_.]{1,18}[a-z0-9]$' and handle !~ '[_.]{2}'),
  constraint name_size check (char_length(name) between 1 and 32),
  constraint about_size check (char_length(about) <= 190),
  constraint look_size check (jsonb_typeof(look) = 'object' and octet_length(look::text) <= 600),
  constraint pic_form check (octet_length(pic) <= 160000 and pic ~ '^[A-Za-z0-9+/=]*$'),
  constraint back_form check (octet_length(back) <= 320000 and back ~ '^[A-Za-z0-9+/=]*$')
);
alter table public.profiles enable row level security;
revoke all on table public.profiles from public, anon, authenticated;

-- a name that was given up is nobody's for a while, so no one else can pass for its owner
create table if not exists private.old_handles (
  handle text primary key,
  user_id uuid references auth.users (id) on delete set null,
  until timestamptz not null
);
-- what one person did lately, to stop trying names one after the other
create table if not exists private.tries (
  user_id uuid not null references auth.users (id) on delete cascade,
  what text not null,
  at timestamptz not null default now()
);
create index if not exists tries_of on private.tries (user_id, what, at);
-- a name given up in any way (another one, the profile off, the account deleted) is kept from others for a month
create or replace function private.keep_handle() returns trigger
  language plpgsql security definer set search_path = '' as $$
begin
  if tg_op = 'UPDATE' and new.handle = old.handle then
    return null;
  end if;
  -- (with the account itself gone it is nobody's)
  insert into private.old_handles (handle, user_id, until) values (old.handle, (select u.id from auth.users u where u.id = old.user_id), now() + interval '30 days')
    on conflict (handle) do update set user_id = excluded.user_id, until = excluded.until;
  return null;
end $$;
revoke execute on function private.keep_handle() from public, anon, authenticated;
drop trigger if exists keep_handle on public.profiles;
create trigger keep_handle after update or delete on public.profiles for each row execute function private.keep_handle();
-- names that would pass for us, also written with dots, lines or numbers in place of letters
create or replace function private.not_a_name(h text) returns boolean
  language sql immutable set search_path = '' as $$
  select translate(replace(replace(h, '_', ''), '.', ''), '0134578', 'oieastb') ~ '(foolmoon|moon(call|agent|play|files|get|browser|notes|term|task|keep))'
    or h ~ '(^|[_.0-9])(admin|administrator|mod|moderator|support|official|resmi|destek|yonetici|yonetim|sistem|system|security|guvenlik)([_.0-9]|$)'
$$;
revoke execute on function private.not_a_name(text) from public, anon, authenticated;
create table if not exists private.blocks (
  user_id uuid not null references auth.users (id) on delete cascade,
  other uuid not null references auth.users (id) on delete cascade,
  primary key (user_id, other)
);
create index if not exists blocks_other on private.blocks (other);
-- asking to be friends. `invite` is MoonCall's own code; it is filled in by who says yes, and read once by who asked.
create table if not exists private.asks (
  id uuid primary key default gen_random_uuid(),
  sender uuid not null references auth.users (id) on delete cascade,
  receiver uuid not null references auth.users (id) on delete cascade,
  state text not null default 'open' check (state in ('open', 'yes', 'no')),
  invite text not null default '' check (char_length(invite) <= 600),
  at timestamptz not null default now(),
  unique (sender, receiver),
  check (sender <> receiver)
);
create index if not exists asks_receiver on private.asks (receiver);
alter table private.old_handles enable row level security;
alter table private.tries enable row level security;
alter table private.blocks enable row level security;
alter table private.asks enable row level security;
revoke all on private.old_handles, private.tries, private.blocks, private.asks from public, anon, authenticated;

-- who is asking: signed in all the way, or nothing happens
create or replace function private.me() returns uuid
  language plpgsql stable security definer set search_path = '' as $$
begin
  if (select auth.uid()) is null or not private.strong() then
    raise exception 'not allowed';
  end if;
  return (select auth.uid());
end $$;
-- true while `what` was done fewer than `most` times in `span`; counts this time
create or replace function private.may(what_ text, most integer, span interval) returns boolean
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me();
begin
  perform pg_advisory_xact_lock(hashtextextended(me::text || what_, 0));
  delete from private.tries t where t.user_id = me and t.what = what_ and t.at < now() - span;
  if (select count(*) from private.tries t where t.user_id = me and t.what = what_) >= most then
    return false;
  end if;
  insert into private.tries (user_id, what) values (me, what_);
  return true;
end $$;
-- The maker's tag: given by hand, to an account; nobody can put it on by saying so. `who` is the print of the MoonCall that account uses
-- (a hash of its public id, which is nowhere else), so friends' apps can tell the real one from somebody who only claims it.
create table if not exists private.makers (
  user_id uuid primary key references auth.users (id) on delete cascade,
  who text unique check (who ~ '^[0-9a-f]{64}$')
);
alter table private.makers enable row level security;
revoke all on private.makers from public, anon, authenticated;
create or replace function public.maker_claim(who_ text) returns boolean
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me();
begin
  if who_ is null or who_ !~ '^[0-9a-f]{64}$' then
    return false;
  end if;
  update private.makers m set who = who_ where m.user_id = me;
  return found;
end $$;
revoke execute on function public.maker_claim(text) from public, anon;
grant execute on function public.maker_claim(text) to authenticated;
create or replace function public.makers() returns jsonb
  language sql stable security definer set search_path = '' as $$
  select coalesce(jsonb_agg(m.who), '[]'::jsonb) from private.makers m where m.who is not null
$$;
revoke execute on function public.makers() from public;
grant execute on function public.makers() to anon, authenticated;

create or replace function private.card(p public.profiles, pictures boolean) returns jsonb
  language sql stable security definer set search_path = '' as $$
  select jsonb_build_object('handle', p.handle, 'name', p.name, 'about', p.about, 'look', p.look, 'pic', p.pic, 'back', case when pictures then p.back else '' end,
    'maker', exists (select 1 from private.makers m where m.user_id = p.user_id))
$$;
revoke execute on function private.me(), private.may(text, integer, interval), private.card(public.profiles, boolean) from public, anon, authenticated;

create or replace function public.profile_mine() returns jsonb
  language plpgsql stable security definer set search_path = '' as $$
declare p public.profiles;
begin
  select * into p from public.profiles x where x.user_id = private.me();
  if p.user_id is null then
    return null;
  end if;
  return private.card(p, true) || jsonb_build_object('asks', p.asks, 'handle_at', p.handle_at);
end $$;

-- `pic_` and `back_`: null leaves the picture as it is, an empty one takes it away
create or replace function public.profile_save(handle_ text, name_ text, about_ text, look_ jsonb, asks_ boolean, pic_ text default null, back_ text default null) returns text
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); h text := lower(btrim(handle_)); was public.profiles;
begin
  if h is null or h !~ '^[a-z0-9][a-z0-9_.]{1,18}[a-z0-9]$' or h ~ '[_.]{2}' then
    return 'form';
  end if;
  if private.not_a_name(h) then
    return 'taken';
  end if;
  if not private.may('save', 60, interval '1 hour') then
    return 'often';
  end if;
  perform pg_advisory_xact_lock(hashtextextended('handle ' || h, 0));
  select * into was from public.profiles p where p.user_id = me for update;
  if was.handle is distinct from h then
    if exists (select 1 from public.profiles p where p.handle = h)
      or exists (select 1 from private.old_handles o where o.handle = h and o.until > now() and o.user_id is distinct from me) then
      return 'taken';
    end if;
    if was.user_id is not null then
      if was.handle_at > now() - interval '7 days' and was.handle_at > (select u.created_at from auth.users u where u.id = me) + interval '1 day' then
        return 'soon';
      end if;
    -- (nor by way of taking the profile off in between)
    elsif h is distinct from (select o.handle from private.old_handles o where o.user_id = me order by o.until desc limit 1)
      and exists (select 1 from private.old_handles o where o.user_id = me and o.until > now() + interval '23 days'
        and o.until - interval '30 days' > (select u.created_at from auth.users u where u.id = me) + interval '1 day') then
      return 'soon';
    end if;
    delete from private.old_handles o where o.handle = h;
  end if;
  insert into public.profiles as p (user_id, handle, name, about, look, asks, pic, back)
    values (me, h, btrim(name_), btrim(about_), look_, asks_, coalesce(pic_, ''), coalesce(back_, ''))
    on conflict (user_id) do update set handle = excluded.handle, handle_at = case when p.handle = excluded.handle then p.handle_at else now() end,
      name = excluded.name, about = excluded.about, look = excluded.look, asks = excluded.asks, updated_at = now(),
      pic = coalesce(pic_, p.pic), back = coalesce(back_, p.back);
  return 'ok';
end $$;

-- off again: the row is gone, with its pictures and what was asked
create or replace function public.profile_off() returns void
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me();
begin
  delete from public.profiles p where p.user_id = me;
  delete from private.asks a where a.sender = me or a.receiver = me;
end $$;

-- only the whole name finds somebody; who said no is not told apart from who has not answered; one who blocked you is not there, and
-- neither is one you have not written right
create or replace function public.profile_find(handle_ text) returns jsonb
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); p public.profiles;
begin
  if not private.may('find', 40, interval '1 hour') then
    return '{"often": true}'::jsonb;
  end if;
  select * into p from public.profiles x where x.handle = lower(btrim(handle_));
  if p.user_id is null or exists (select 1 from private.blocks b where b.user_id = p.user_id and b.other = me) then
    return null;
  end if;
  return private.card(p, true) || jsonb_build_object('me', p.user_id = me, 'asks', p.asks,
    'asked', exists (select 1 from private.asks a where a.sender = me and a.receiver = p.user_id and a.state in ('open', 'no') and a.at > now() - interval '30 days'),
    'blocked', exists (select 1 from private.blocks b where b.user_id = me and b.other = p.user_id));
end $$;

-- asking needs a profile of one's own: nobody is asked by somebody they cannot see
create or replace function public.friend_ask(handle_ text) returns text
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); p public.profiles; was private.asks;
begin
  if not exists (select 1 from public.profiles x where x.user_id = me) then
    return 'profile';
  end if;
  if not private.may('ask', 20, interval '1 day') then
    return 'often';
  end if;
  select * into p from public.profiles x where x.handle = lower(btrim(handle_));
  if p.user_id is null or p.user_id = me or exists (select 1 from private.blocks b where b.user_id = p.user_id and b.other = me) then
    return 'none';
  end if;
  if not p.asks then
    return 'closed';
  end if;
  delete from private.asks a where a.at < now() - interval '30 days' and (a.sender = me or a.receiver = me);
  select * into was from private.asks a where a.sender = me and a.receiver = p.user_id;
  -- a no is not told, and is not asked again for a month; a yes is on its way already
  if was.id is null then
    if (select count(*) from private.asks a where a.receiver = p.user_id and a.state = 'open') >= 100 then
      return 'closed';
    end if;
    insert into private.asks (sender, receiver) values (me, p.user_id) on conflict do nothing;
  end if;
  return 'ok';
end $$;

-- the same without taking the codes away: they stay until the program says they are on its disk (friend_got)
create or replace function public.friend_news() returns jsonb
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me();
begin
  delete from private.asks a where (a.sender = me or a.receiver = me) and a.at < now() - interval '30 days';
  return jsonb_build_object(
    'came', (select coalesce(jsonb_agg(private.card(p, false) || jsonb_build_object('id', a.id, 'at', a.at) order by a.at desc), '[]'::jsonb)
      from private.asks a join public.profiles p on p.user_id = a.sender where a.receiver = me and a.state = 'open'),
    'yes', (select coalesce(jsonb_agg(jsonb_build_object('id', a.id, 'invite', a.invite)), '[]'::jsonb) from private.asks a where a.sender = me and a.state = 'yes'));
end $$;
create or replace function public.friend_got(ids_ uuid[]) returns void
  language plpgsql security definer set search_path = '' as $$
begin
  delete from private.asks a where a.id = any (ids_) and a.sender = private.me() and a.state = 'yes';
end $$;

-- for programs from before friend_news. A code is given out once.
create or replace function public.friend_asks() returns jsonb
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); came jsonb; yes jsonb;
begin
  delete from private.asks a where (a.sender = me or a.receiver = me) and a.at < now() - interval '30 days';
  select coalesce(jsonb_agg(private.card(p, false) || jsonb_build_object('id', a.id, 'at', a.at) order by a.at desc), '[]'::jsonb) into came
    from private.asks a join public.profiles p on p.user_id = a.sender where a.receiver = me and a.state = 'open';
  with taken as (delete from private.asks a where a.sender = me and a.state = 'yes' returning a.receiver, a.invite)
  select coalesce(jsonb_agg(jsonb_build_object('handle', p.handle, 'name', p.name, 'invite', t.invite)), '[]'::jsonb) into yes
    from taken t join public.profiles p on p.user_id = t.receiver;
  return jsonb_build_object('came', came, 'yes', yes);
end $$;

create or replace function public.friend_answer(ask_ uuid, answer_ text, invite_ text default '') returns boolean
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); who uuid;
begin
  if answer_ not in ('yes', 'no', 'block') or (answer_ = 'yes' and coalesce(invite_, '') = '') then
    return false;
  end if;
  update private.asks a set state = case when answer_ = 'yes' then 'yes' else 'no' end, invite = case when answer_ = 'yes' then invite_ else '' end, at = now()
    where a.id = ask_ and a.receiver = me and a.state = 'open' returning a.sender into who;
  if who is null then
    return false;
  end if;
  if answer_ = 'block' then
    insert into private.blocks (user_id, other) values (me, who) on conflict do nothing;
  end if;
  return true;
end $$;

-- (blocking tells no more than looking for the name would: who blocked you is not there, unless they asked you themselves)
create or replace function public.profile_block(handle_ text, on_ boolean) returns void
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); who uuid; asked boolean;
begin
  select p.user_id into who from public.profiles p where p.handle = lower(btrim(handle_)) and p.user_id <> me;
  asked := exists (select 1 from private.asks a where a.sender = who and a.receiver = me);
  if on_ and not asked and not private.may('block', 40, interval '1 hour') then
    raise sqlstate 'PT429' using message = 'rate limit';
  end if;
  if who is null or (on_ and not asked and exists (select 1 from private.blocks b where b.user_id = who and b.other = me)) then
    return;
  end if;
  if on_ then
    insert into private.blocks (user_id, other) values (me, who) on conflict do nothing;
    delete from private.asks a where (a.sender = who and a.receiver = me) or (a.sender = me and a.receiver = who);
  else
    delete from private.blocks b where b.user_id = me and b.other = who;
  end if;
end $$;
-- whom one blocked, to be able to take it back
create or replace function public.profile_blocked() returns jsonb
  language plpgsql stable security definer set search_path = '' as $$
begin
  return (select coalesce(jsonb_agg(jsonb_build_object('handle', p.handle, 'name', p.name) order by p.handle), '[]'::jsonb)
    from private.blocks b join public.profiles p on p.user_id = b.other where b.user_id = private.me());
end $$;

revoke execute on function public.profile_mine(), public.profile_save(text, text, text, jsonb, boolean, text, text), public.profile_off(), public.profile_find(text),
  public.friend_ask(text), public.friend_asks(), public.friend_news(), public.friend_got(uuid[]), public.friend_answer(uuid, text, text), public.profile_block(text, boolean), public.profile_blocked() from public, anon;
grant execute on function public.profile_mine(), public.profile_save(text, text, text, jsonb, boolean, text, text), public.profile_off(), public.profile_find(text),
  public.friend_ask(text), public.friend_asks(), public.friend_news(), public.friend_got(uuid[]), public.friend_answer(uuid, text, text), public.profile_block(text, boolean), public.profile_blocked() to authenticated;


-- MoonCall's letters: a message for a friend whose PC is off waits here, sealed between the two. A box is the hash of a word only
-- those two can work out; neither who wrote it nor who it is for is written down. It goes when it is taken, or after a month.
create table if not exists private.letters (
  id uuid primary key default gen_random_uuid(),
  box text not null check (box ~ '^[0-9a-f]{64}$'),
  body text not null check (octet_length(body) between 1 and 70000 and body ~ '^[A-Za-z0-9+/=]*$'),
  at timestamptz not null default now()
);
create index if not exists letters_box on private.letters (box, at);
create index if not exists letters_at on private.letters (at);
alter table private.letters enable row level security;
revoke all on private.letters from public, anon, authenticated;

create or replace function private.box_of(word text) returns text
  language sql immutable set search_path = '' as $$ select encode(sha256(convert_to(word, 'UTF8')), 'hex') $$;
revoke execute on function private.box_of(text) from public, anon, authenticated;

-- how much each person left on each day, and nothing of where to: 4 MB a day, 20 MB a month
create table if not exists private.post_size (
  user_id uuid not null references auth.users (id) on delete cascade,
  day date not null default current_date,
  bytes bigint not null default 0,
  primary key (user_id, day)
);
alter table private.post_size enable row level security;
revoke all on private.post_size from public, anon, authenticated;

create or replace function public.post_drop(box_ text, body_ text) returns text
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); today bigint; month bigint;
begin
  if box_ is null or box_ !~ '^[0-9a-f]{64}$' or body_ is null or octet_length(body_) not between 1 and 70000 or body_ !~ '^[A-Za-z0-9+/=]*$' then
    return 'form';
  end if;
  delete from private.letters l where l.at < now() - interval '30 days';
  -- (a full box is said first: it costs nothing of what one may write to others today)
  if (select count(*) from private.letters l where l.box = box_) >= 60 then
    return 'full';
  end if;
  if not private.may('post', 400, interval '1 day') then
    return 'often';
  end if;
  delete from private.post_size s where s.user_id = me and s.day <= current_date - 30;
  select coalesce(sum(s.bytes) filter (where s.day = current_date), 0), coalesce(sum(s.bytes), 0) into today, month from private.post_size s where s.user_id = me;
  if today + octet_length(body_) > 4000000 or month + octet_length(body_) > 20000000
    -- (all of it together; the table itself does not shrink when letters go, so what is in it is counted once it is big)
    or (pg_total_relation_size('private.letters') > 300000000 and (select sum(octet_length(l.body)) from private.letters l) > 250000000) then
    return 'often';
  end if;
  insert into private.post_size as s (user_id, bytes) values (me, octet_length(body_)) on conflict (user_id, day) do update set bytes = s.bytes + excluded.bytes;
  insert into private.letters (box, body) values (box_, body_);
  return 'ok';
end $$;

-- the oldest first, up to about a megabyte; `more` when some are left
create or replace function public.post_take(words_ text[]) returns jsonb
  language plpgsql security definer set search_path = '' as $$
declare r jsonb;
begin
  perform private.me();
  if coalesce(array_length(words_, 1), 0) not between 1 and 1000 or not private.may('take', 1500, interval '1 day') then
    return '{"letters": [], "more": false}'::jsonb;
  end if;
  with mine as (
    select l.id, w.word, l.body, l.at, sum(octet_length(l.body)) over (order by l.at, l.id) as size
      from (select distinct unnest(words_) as word) w join private.letters l on l.box = private.box_of(w.word)
      where l.at >= now() - interval '30 days')
  select jsonb_build_object('letters', coalesce(jsonb_agg(jsonb_build_object('id', m.id, 'word', m.word, 'body', m.body) order by m.at, m.id) filter (where m.size <= 1100000), '[]'::jsonb),
    'more', coalesce(max(m.size) > 1100000, false)) into r from mine m;
  return r;
end $$;

-- on the disk of who it was for: gone here
create or replace function public.post_done(words_ text[], ids_ uuid[]) returns void
  language plpgsql security definer set search_path = '' as $$
begin
  perform private.me();
  delete from private.letters l where l.id = any (ids_) and l.box in (select private.box_of(w) from unnest(words_) w);
end $$;
revoke execute on function public.post_drop(text, text), public.post_take(text[]), public.post_done(text[], uuid[]) from public, anon;
grant execute on function public.post_drop(text, text), public.post_take(text[]), public.post_done(text[], uuid[]) to authenticated;


-- MoonCall's conversations, for those who want them in their account: sealed pages with names that say nothing, 25 MB for each person
insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
  values ('chats', 'chats', false, 3145728, array['application/octet-stream']) on conflict (id) do nothing;
create or replace function private.chat_room(name_ text) returns boolean
  language plpgsql stable security definer set search_path = '' as $$
declare me text := (select auth.uid())::text; n bigint; size bigint;
begin
  if me is null or not private.strong() or name_ !~ ('^' || me || '/[0-9a-f]{32}$') then
    return false;
  end if;
  -- (a page written over counts as gone: what the others take is what decides, for a new one and for an old one alike)
  select count(*), coalesce(sum((o.metadata ->> 'size')::bigint), 0) into n, size
    from storage.objects o where o.bucket_id = 'chats' and o.name like me || '/%' and o.name <> name_;
  return n < 400 and size < 26214400;
end $$;
revoke execute on function private.chat_room(text) from public, anon;
grant execute on function private.chat_room(text) to authenticated;
drop policy if exists "Own conversations" on storage.objects;
create policy "Own conversations" on storage.objects for all to authenticated
  using (bucket_id = 'chats' and (storage.foldername(name))[1] = (select auth.uid())::text and (select private.strong()))
  with check (bucket_id = 'chats' and private.chat_room(name));
create or replace function public.chats_there() returns jsonb
  language plpgsql stable security definer set search_path = '' as $$
declare me text := private.me()::text;
begin
  return (select coalesce(jsonb_object_agg(split_part(o.name, '/', 2), coalesce((o.metadata ->> 'size')::bigint, 0)), '{}'::jsonb)
    from storage.objects o where o.bucket_id = 'chats' and o.name like me || '/%');
end $$;
revoke execute on function public.chats_there() from public, anon;
grant execute on function public.chats_there() to authenticated;


-- The store: looks and widgets people made. Only codes of colours, numbers and choices; the app checks each one again. Anybody can
-- look; putting something in needs a profile, and what several people report is not shown any more.
create table if not exists private.goods (
  id uuid primary key default gen_random_uuid(),
  owner uuid not null references auth.users (id) on delete cascade,
  kind text not null check (kind in ('look', 'widget')),
  name text not null check (char_length(name) between 1 and 48),
  about text not null default '' check (char_length(about) <= 140),
  tags text[] not null default '{}' check (coalesce(array_length(tags, 1), 0) <= 4),
  code text not null check (octet_length(code) <= 40000 and code ~ '^foolmoon://[a-z]+/[A-Za-z0-9_-]+$'),
  likes integer not null default 0,
  uses integer not null default 0,
  hidden boolean not null default false,
  at timestamptz not null default now()
);
create unique index if not exists goods_code on private.goods (md5(code));
create index if not exists goods_owner on private.goods (owner);
create index if not exists goods_kind on private.goods (kind, at desc);
-- '': nobody asked us to look again. 'again': shown again after its maker asked, once. 'wait': hidden until we have looked.
alter table private.goods add column if not exists appeal text not null default '' check (appeal in ('', 'again', 'wait'));
alter table private.goods add column if not exists appeal_words text not null default '' check (char_length(appeal_words) <= 500);
-- what was hidden is not put in again by taking it out first
create table if not exists private.goods_barred (
  code text primary key,
  at timestamptz not null default now()
);
alter table private.goods_barred enable row level security;
revoke all on private.goods_barred from public, anon, authenticated;
create or replace function private.bar_good() returns trigger
  language plpgsql security definer set search_path = '' as $$
begin
  if old.hidden then
    insert into private.goods_barred (code) values (md5(old.code)) on conflict do nothing;
  end if;
  return null;
end $$;
revoke execute on function private.bar_good() from public, anon, authenticated;
drop trigger if exists bar_good on private.goods;
create trigger bar_good after delete on private.goods for each row execute function private.bar_good();
-- how often the store was asked in this hour, by whom: a hash that is another one every day, for a day
create table if not exists private.looks (
  who text not null,
  hour timestamptz not null,
  n integer not null default 1,
  primary key (who, hour)
);
create table if not exists private.salt (day date primary key, salt uuid not null default gen_random_uuid());
alter table private.looks enable row level security;
alter table private.salt enable row level security;
revoke all on private.looks, private.salt from public, anon, authenticated;
create or replace function private.may_look(most integer) returns boolean
  language plpgsql security definer set search_path = '' as $$
declare h jsonb := coalesce(nullif(current_setting('request.headers', true), ''), '{}')::jsonb; who_ text; c integer; s uuid;
begin
  insert into private.salt (day) values (current_date) on conflict do nothing;
  if found then
    delete from private.salt x where x.day < current_date;
    delete from private.looks l where l.hour < now() - interval '1 day';
  end if;
  select x.salt into s from private.salt x where x.day = current_date;
  who_ := encode(sha256(convert_to(s::text || coalesce((select auth.uid())::text, h ->> 'cf-connecting-ip', split_part(h ->> 'x-forwarded-for', ',', 1), ''), 'UTF8')), 'hex');
  insert into private.looks as l (who, hour) values (who_, date_trunc('hour', now())) on conflict (who, hour) do update set n = l.n + 1 returning l.n into c;
  return c <= most;
end $$;
revoke execute on function private.may_look(integer) from public, anon, authenticated;
create table if not exists private.goods_marks (
  item uuid not null references private.goods (id) on delete cascade,
  user_id uuid not null references auth.users (id) on delete cascade,
  what text not null check (what in ('like', 'use')),
  primary key (item, user_id, what)
);
create index if not exists goods_marks_user on private.goods_marks (user_id);
-- what somebody wants us to look at. `proof`: the messages they chose to send along.
create table if not exists private.reports (
  id uuid primary key default gen_random_uuid(),
  sender uuid not null references auth.users (id) on delete cascade,
  kind text not null check (kind in ('person', 'item')),
  about text not null check (char_length(about) between 1 and 80),
  why text not null check (why in ('spam', 'abuse', 'threat', 'sexual', 'child', 'stolen', 'other')),
  words text not null default '' check (char_length(words) <= 1000),
  proof jsonb not null default '[]'::jsonb check (jsonb_typeof(proof) = 'array' and octet_length(proof::text) <= 24000),
  at timestamptz not null default now(),
  unique (sender, kind, about)
);
alter table private.goods enable row level security;
alter table private.goods_marks enable row level security;
alter table private.reports enable row level security;
revoke all on private.goods, private.goods_marks, private.reports from public, anon, authenticated;

create or replace function private.good(g private.goods, me uuid) returns jsonb
  language sql stable security definer set search_path = '' as $$
  select jsonb_build_object('id', g.id, 'kind', g.kind, 'name', g.name, 'about', g.about, 'tags', g.tags, 'code', g.code, 'likes', g.likes, 'uses', g.uses, 'at', g.at,
    -- (who made it is told to those who have an account; asks go to people, not to whoever passes by)
    'by', case when me is null then '' else coalesce((select p.handle from public.profiles p where p.user_id = g.owner), '') end, 'appeal', case when g.owner = me then g.appeal else '' end, 'mine', coalesce(g.owner = me, false),
    'liked', exists (select 1 from private.goods_marks m where m.item = g.id and m.user_id = me and m.what = 'like'), 'hidden', g.hidden)
$$;
revoke execute on function private.good(private.goods, uuid) from public, anon, authenticated;

create or replace function public.goods_list(kind_ text, order_ text default 'liked', words_ text default '', skip_ integer default 0) returns jsonb
  language plpgsql security definer set search_path = '' as $$
declare me uuid := (select auth.uid()); w text := lower(left(btrim(coalesce(words_, '')), 40));
begin
  if not private.may_look(600) then
    raise sqlstate 'PT429' using message = 'rate limit';
  end if;
  return (select coalesce(jsonb_agg(private.good(x.g, me) order by x.n), '[]'::jsonb) from (
    select g, row_number() over (order by case when order_ = 'liked' then g.likes end desc nulls last, case when order_ = 'used' then g.uses end desc nulls last, g.at desc, g.id) as n
      from private.goods g where g.kind = kind_ and (case when order_ = 'mine' then g.owner = me else not g.hidden end)
        and (w = '' or position(w in lower(g.name || ' ' || g.about || ' ' || array_to_string(g.tags, ' '))) > 0
          or (me is not null and exists (select 1 from public.profiles p where p.user_id = g.owner and p.handle = ltrim(w, '@'))))
      order by n limit 36 offset least(greatest(coalesce(skip_, 0), 0), 2000)) x);
end $$;

create or replace function public.goods_put(kind_ text, name_ text, about_ text, tags_ text[], code_ text) returns text
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me();
begin
  if not exists (select 1 from public.profiles p where p.user_id = me) then
    return 'profile';
  end if;
  if (select count(*) from private.goods g where g.owner = me) >= 100 or not private.may('put', 20, interval '1 day') then
    return 'often';
  end if;
  if exists (select 1 from private.goods_barred b where b.code = md5(code_)) then
    return 'barred';
  end if;
  insert into private.goods (owner, kind, name, about, tags, code) values (me, kind_, btrim(name_), btrim(coalesce(about_, '')), coalesce(tags_, '{}'), code_)
    on conflict do nothing;
  return case when found then 'ok' else 'there' end;
exception when check_violation or not_null_violation then
  return 'form';
end $$;
create or replace function public.goods_drop(id_ uuid) returns void
  language plpgsql security definer set search_path = '' as $$
begin
  delete from private.goods g where g.id = id_ and g.owner = private.me();
end $$;
-- its maker asks to look again. It is shown again at once, the first time, and then stands more reports; where something grave was
-- reported, or the second time, somebody looks at it first.
create or replace function public.goods_again(id_ uuid, words_ text default '') returns text
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); g private.goods; grave boolean;
begin
  if not private.may('again', 20, interval '1 day') then
    return 'often';
  end if;
  select * into g from private.goods x where x.id = id_ and x.owner = me for update;
  if g.id is null or not g.hidden then
    return 'none';
  end if;
  grave := exists (select 1 from private.reports r where r.kind = 'item' and r.about = id_::text and r.why in ('child', 'sexual', 'threat'));
  update private.goods x set appeal = case when g.appeal = '' and not grave then 'again' else 'wait' end, hidden = g.appeal <> '' or grave,
    appeal_words = left(btrim(coalesce(words_, '')), 500) where x.id = id_;
  return case when g.appeal = '' and not grave then 'ok' else 'wait' end;
end $$;
-- `what_`: 'like', which can be taken back, or 'use', which counts once for each person
create or replace function public.goods_mark(id_ uuid, what_ text, on_ boolean) returns void
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); n integer := 0;
begin
  if what_ not in ('like', 'use') or not private.may('mark', 300, interval '1 hour') or not exists (select 1 from private.goods g where g.id = id_ and g.owner <> me) then
    return;
  end if;
  if on_ then
    insert into private.goods_marks (item, user_id, what) values (id_, me, what_) on conflict do nothing;
    get diagnostics n = row_count;
  elsif what_ = 'like' then
    delete from private.goods_marks m where m.item = id_ and m.user_id = me and m.what = 'like';
    get diagnostics n = row_count;
    n := -n;
  end if;
  update private.goods g set likes = g.likes + case when what_ = 'like' then n else 0 end, uses = g.uses + case when what_ = 'use' then n else 0 end where g.id = id_ and n <> 0;
end $$;

create or replace function public.report(kind_ text, about_ text, why_ text, words_ text default '', proof_ jsonb default '[]'::jsonb) returns text
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me();
begin
  if not private.may('report', 20, interval '1 day') then
    return 'often';
  end if;
  insert into private.reports as r (sender, kind, about, why, words, proof) values (me, kind_, about_, why_, coalesce(words_, ''), coalesce(proof_, '[]'::jsonb))
    on conflict (sender, kind, about) do update set why = excluded.why, words = excluded.words, proof = excluded.proof, at = now();
  -- (accounts made for this alone do not count; what many use needs more than three to go, and so does what was shown again)
  if kind_ = 'item' then
    update private.goods g set hidden = true where g.id::text = about_ and not g.hidden
      and (select count(*) from private.reports r join auth.users u on u.id = r.sender
        where r.kind = 'item' and r.about = about_ and r.sender <> g.owner and u.created_at < now() - interval '3 days')
        >= greatest(case when g.appeal = '' then 3 else 8 end, (g.likes + g.uses) / 50);
  end if;
  return 'ok';
exception when check_violation or not_null_violation then
  return 'form';
end $$;
revoke execute on function public.goods_list(text, text, text, integer), public.goods_put(text, text, text, text[], text), public.goods_drop(uuid),
  public.goods_mark(uuid, text, boolean), public.goods_again(uuid, text), public.report(text, text, text, text, jsonb) from public, anon;
grant execute on function public.goods_put(text, text, text, text[], text), public.goods_drop(uuid), public.goods_mark(uuid, text, boolean), public.goods_again(uuid, text),
  public.report(text, text, text, text, jsonb) to authenticated;
grant execute on function public.goods_list(text, text, text, integer) to anon, authenticated;
create index if not exists reports_about on private.reports (kind, about);

-- Luna: who has it, and the codes that open it. A code belongs to the first account that uses it and to nobody after that; only its hash
-- is here, so whoever could read this table could still use none. Nobody reaches these tables themselves.
create table if not exists private.luna_members (
  user_id uuid primary key references auth.users (id) on delete cascade,
  until timestamptz,
  forever boolean not null default false,
  used integer not null default 0
);
-- the one account that makes codes: put here by hand, and there is room for one
create table if not exists private.luna_owner (
  only_one boolean primary key default true check (only_one),
  user_id uuid not null references auth.users (id) on delete cascade
);
create table if not exists private.luna_codes (
  hash bytea primary key check (octet_length(hash) = 32),
  days integer check (days between 1 and 366),
  forever boolean not null default false,
  -- made for one account: no other can use it (kept when that account goes, so that its code stays spent)
  for_user uuid,
  use_by timestamptz not null,
  made_at timestamptz not null default now(),
  used_at timestamptz,
  used_by uuid references auth.users (id) on delete set null,
  constraint what_it_opens check (forever = (days is null)),
  constraint forever_is_for_somebody check (not forever or for_user is not null)
);
-- a code without an end was made once, and never can be again
create unique index if not exists luna_forever_once on private.luna_codes (forever) where forever;
alter table private.luna_members enable row level security;
alter table private.luna_owner enable row level security;
alter table private.luna_codes enable row level security;
revoke all on private.luna_members, private.luna_owner, private.luna_codes from public, anon, authenticated;

-- `code_`: the twenty signs after "LUNA-", as the app reads them
create or replace function private.luna_hash(code_ text) returns bytea
  language sql immutable set search_path = '' as $$
  select sha256(convert_to('foolmoon luna ' || code_, 'UTF8'))
$$;
revoke execute on function private.luna_hash(text) from public, anon, authenticated;

-- 'ok', or why not: 'no' (there is no such code), 'used', 'other' (made for another account), 'late', 'often'
create or replace function public.luna_use(code_ text) returns text
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); c private.luna_codes;
begin
  if not private.may('luna', 10, interval '1 hour') then
    return 'often';
  end if;
  if code_ is null or code_ !~ '^[0-9A-HJKMNP-TV-Z]{20}$' then
    return 'no';
  end if;
  -- (two at the same moment: the second waits here, and then finds it used)
  select * into c from private.luna_codes l where l.hash = private.luna_hash(code_) for update;
  if not found then
    return 'no';
  elsif c.for_user is not null and c.for_user <> me then
    return 'other';
  elsif c.used_at is not null then
    return 'used';
  elsif c.use_by < now() then
    return 'late';
  end if;
  update private.luna_codes l set used_at = now(), used_by = me where l.hash = c.hash;
  insert into private.luna_members as m (user_id, until, forever, used)
    values (me, case when c.forever then null else now() + make_interval(days => c.days) end, c.forever, 1)
    on conflict (user_id) do update set forever = m.forever or c.forever, used = m.used + 1,
      until = case when c.forever then m.until else greatest(coalesce(m.until, now()), now()) + make_interval(days => c.days) end;
  return 'ok';
end $$;

-- a new code for a week, for whoever makes FoolMoon alone; it is told once, and kept only as its hash
create or replace function public.luna_make() returns text
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); r bytea; code text := ''; i integer;
begin
  if not exists (select 1 from private.luna_owner o where o.user_id = me) then
    raise exception 'not allowed';
  end if;
  if not private.may('luna_make', 50, interval '1 day') then
    return 'often';
  end if;
  r := sha256(uuid_send(gen_random_uuid()) || uuid_send(gen_random_uuid()));
  for i in 0..19 loop
    code := code || substr('0123456789ABCDEFGHJKMNPQRSTVWXYZ', (get_byte(r, i) & 31) + 1, 1);
  end loop;
  insert into private.luna_codes (hash, days, use_by) values (private.luna_hash(code), 7, now() + interval '30 days');
  return code;
end $$;
revoke execute on function public.luna_use(text), public.luna_make() from public, anon;
grant execute on function public.luna_use(text), public.luna_make() to authenticated;

-- Luna paid for once, and open for good. What was paid for is kept apart from what codes opened, so neither takes the other away. Only the
-- payment gate may say so, with a key of which nothing but the hash is here, and all it can say is that one account paid, or got it back.
alter table private.luna_members add column if not exists paid boolean not null default false;
alter table private.luna_members add column if not exists paid_at timestamptz;
create table if not exists private.luna_gate (
  only_one boolean primary key default true check (only_one),
  hash bytea not null check (octet_length(hash) = 32)
);
alter table private.luna_gate enable row level security;
revoke all on private.luna_gate from public, anon, authenticated;

-- What was bought in Turkey, order by order, so that what is paid back is taken off again and nothing else with it.
create table if not exists private.luna_orders (
  id text primary key check (id ~ '^[A-Za-z0-9]{1,64}$'),
  user_id uuid not null references auth.users(id) on delete cascade,
  at timestamptz not null,
  back boolean not null default false
);
create index if not exists luna_orders_user on private.luna_orders (user_id);
alter table private.luna_orders enable row level security;
revoke all on private.luna_orders from public, anon, authenticated;

-- A week for nothing, without a card, once: for one account, one mail address, one PC, and only so many from one network. What was used is kept
-- as hashes with a secret of their own, and stays when the account is deleted; a new account is no new week.
create table if not exists private.luna_secret (only_one boolean primary key default true check (only_one), salt uuid not null default gen_random_uuid());
insert into private.luna_secret default values on conflict do nothing;
create table if not exists private.luna_tries (mark bytea primary key, at timestamptz not null default now());
create table if not exists private.luna_nets (net bytea not null, at timestamptz not null default now());
alter table private.luna_secret enable row level security;
alter table private.luna_tries enable row level security;
alter table private.luna_nets enable row level security;
revoke all on private.luna_secret, private.luna_tries, private.luna_nets from public, anon, authenticated;

create or replace function private.luna_mark(kind_ text, what_ text) returns bytea
  language sql stable security definer set search_path = '' as $$
  select sha256(convert_to(s.salt::text || kind_ || ':' || what_, 'UTF8')) from private.luna_secret s
$$;
-- one mailbox, however it is written: what follows a + is dropped, and the dots Gmail does not look at
create or replace function private.luna_mail(mail_ text) returns text
  language sql immutable set search_path = '' as $$
  select case when d in ('gmail.com', 'googlemail.com') then replace(n, '.', '') || '@gmail.com' else n || '@' || d end
  from (select split_part(split_part(lower(btrim(mail_)), '@', 1), '+', 1) as n, split_part(lower(btrim(mail_)), '@', 2) as d) x
$$;
create or replace function private.luna_fresh(user_ uuid) returns boolean
  language sql stable security definer set search_path = '' as $$
  select not exists (select 1 from private.luna_members m where m.user_id = user_ and (m.used > 0 or m.forever or m.paid_at is not null))
    and not exists (select 1 from private.luna_orders o where o.user_id = user_)
$$;
-- 'ok', or why not: 'had' (this account, mailbox or PC had its week), 'mail' (the address was never confirmed), 'many' (from this network), 'often'.
-- `pcs_`: hashes the PC makes of its own numbers. Somebody who rewrites the app can make them up; the mailbox and the network are looked at here.
create or replace function public.luna_try(pcs_ text[]) returns text
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); u auth.users; marks bytea[]; net_ bytea; ip inet;
  h jsonb := coalesce(nullif(current_setting('request.headers', true), ''), '{}')::jsonb;
begin
  if not private.may('luna_try', 5, interval '1 hour') then
    return 'often';
  end if;
  if pcs_ is null or cardinality(pcs_) not between 1 and 2 or exists (select 1 from unnest(pcs_) p where p is null or p !~ '^[0-9a-f]{64}$') then
    raise exception 'not a pc';
  end if;
  -- one after the other, so that two at the same moment are not both the first
  perform pg_advisory_xact_lock(hashtextextended('luna_try', 0));
  select * into u from auth.users x where x.id = me;
  if u.email is null or u.email_confirmed_at is null then
    return 'mail';
  end if;
  marks := array[private.luna_mark('user', me::text), private.luna_mark('mail', private.luna_mail(u.email))] || array(select distinct private.luna_mark('pc', p) from unnest(pcs_) p);
  if not private.luna_fresh(me) or exists (select 1 from private.luna_tries t where t.mark = any (marks)) then
    return 'had';
  end if;
  -- (a home has a whole /64 of the new addresses)
  begin
    ip := coalesce(h ->> 'cf-connecting-ip', btrim(split_part(h ->> 'x-forwarded-for', ',', 1)))::inet;
  exception when others then
    ip := null;
  end;
  net_ := private.luna_mark('net', host(network(set_masklen(ip, case family(ip) when 6 then 64 else 32 end))));
  delete from private.luna_nets n where n.at < now() - interval '7 days';
  if (select count(*) from private.luna_nets n where n.net = net_) >= 5 then
    return 'many';
  end if;
  if net_ is not null then
    insert into private.luna_nets (net) values (net_);
  end if;
  insert into private.luna_tries (mark) select unnest(marks);
  insert into private.luna_members as m (user_id, until, used) values (me, now() + interval '7 days', 1)
    on conflict (user_id) do update set until = excluded.until, used = 1;
  return 'ok';
end $$;
revoke execute on function private.luna_mark(text, text), private.luna_mail(text), private.luna_fresh(uuid), public.luna_try(text[]) from public, anon, authenticated;
grant execute on function public.luna_try(text[]) to authenticated;

create or replace function public.luna_mine() returns jsonb
  language plpgsql stable security definer set search_path = '' as $$
declare me uuid := private.me(); m private.luna_members;
begin
  select * into m from private.luna_members l where l.user_id = me;
  return jsonb_build_object('forever', coalesce(m.forever or m.paid, false) or exists (select 1 from private.luna_orders o where o.user_id = me and not o.back),
    'left', greatest(0, coalesce(ceil(extract(epoch from m.until - now())), 0))::bigint,
    'trial', private.luna_fresh(me), 'used', coalesce(m.used, 0), 'paid', coalesce(m.paid, false), 'owner', exists (select 1 from private.luna_owner o where o.user_id = me));
end $$;

-- `paid_` false: it was never paid for, or the money went back. `at_`: when the gate looked; what it saw before is not written over what it saw after.
create or replace function public.luna_paid(key_ text, user_ uuid, paid_ boolean, at_ timestamptz) returns text
  language plpgsql security definer set search_path = '' as $$
begin
  if key_ is null or length(key_) not between 32 and 200 or not exists (select 1 from private.luna_gate g where g.hash = sha256(convert_to(key_, 'UTF8'))) then
    raise exception 'not allowed';
  end if;
  if paid_ is null or at_ is null or at_ > now() + interval '5 minutes' then
    raise exception 'not a time';
  end if;
  if not exists (select 1 from auth.users u where u.id = user_) then
    return 'nobody';
  end if;
  insert into private.luna_members as m (user_id, paid, paid_at) values (user_, paid_, at_)
    on conflict (user_id) do update set paid = excluded.paid, paid_at = excluded.paid_at where m.paid_at is null or m.paid_at < excluded.paid_at;
  return 'ok';
end $$;
-- one that was paid back; said by hand, in the SQL page
create or replace function private.luna_back(order_ text) returns text
  language plpgsql security definer set search_path = '' as $$
begin
  update private.luna_orders l set back = true where l.id = order_;
  return case when found then 'ok' else 'no such order' end;
end $$;
revoke execute on function private.luna_back(text) from public, anon, authenticated;

create or replace function public.luna_order(key_ text, user_ uuid, order_ text, at_ timestamptz) returns text
  language plpgsql security definer set search_path = '' as $$
begin
  if key_ is null or length(key_) not between 32 and 200 or not exists (select 1 from private.luna_gate g where g.hash = sha256(convert_to(key_, 'UTF8'))) then
    raise exception 'not allowed';
  end if;
  if at_ is null or at_ not between now() - interval '1 day' and now() + interval '5 minutes' then
    raise exception 'not a time';
  end if;
  if not exists (select 1 from auth.users u where u.id = user_) then
    return 'nobody';
  end if;
  insert into private.luna_orders (id, user_id, at) values (order_, user_, at_) on conflict (id) do nothing;
  return 'ok';
end $$;
revoke execute on function public.luna_mine(), public.luna_paid(text, uuid, boolean, timestamptz), public.luna_order(text, uuid, text, timestamptz) from public, anon, authenticated;
grant execute on function public.luna_mine() to authenticated;
grant execute on function public.luna_paid(text, uuid, boolean, timestamptz), public.luna_order(text, uuid, text, timestamptz) to anon;
-- Where Luna is open: one account, five PCs. One that was not used for thirty days gives its place back. The PC is told apart by a hash that is
-- made with the account's own number, so it says nothing about the PC to anybody, and not that two accounts use the same one.
create table if not exists private.luna_pcs (user_id uuid not null references auth.users(id) on delete cascade, pc bytea not null check (octet_length(pc) = 32), seen timestamptz not null default now(), primary key (user_id, pc));
alter table private.luna_pcs enable row level security;
revoke all on private.luna_pcs from public, anon, authenticated;
create or replace function public.luna_seat(pc_ text) returns boolean
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); h bytea;
begin
  if pc_ is null or pc_ !~ '^[0-9a-f]{64}$' then
    raise exception 'not a pc';
  end if;
  h := decode(pc_, 'hex');
  -- one after the other for one account, so that two new PCs do not both take the last place
  perform pg_advisory_xact_lock(hashtextextended('luna_seat' || me::text, 0));
  delete from private.luna_pcs p where p.user_id = me and p.seen < now() - interval '30 days';
  update private.luna_pcs p set seen = now() where p.user_id = me and p.pc = h;
  if found then return true; end if;
  if (select count(*) from private.luna_pcs p where p.user_id = me) >= 5 then return false; end if;
  insert into private.luna_pcs (user_id, pc) values (me, h);
  return true;
end $$;
revoke execute on function public.luna_seat(text) from public, anon, authenticated;
grant execute on function public.luna_seat(text) to authenticated;
