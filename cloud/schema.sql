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

create or replace function public.use_rescue(secret text) returns boolean
  language plpgsql security definer set search_path = '' as $$
begin
  if not exists (select 1 from private.rescue r where r.user_id = (select auth.uid()) and r.hash = sha256(convert_to(secret, 'UTF8'))) then
    return false;
  end if;
  delete from auth.mfa_factors f where f.user_id = (select auth.uid());
  return true;
end $$;

create or replace function public.delete_me() returns void
  language plpgsql security definer set search_path = '' as $$
begin
  if (select auth.uid()) is null or not private.strong() then
    raise exception 'not allowed';
  end if;
  delete from auth.users u where u.id = (select auth.uid());
end $$;
revoke execute on function public.set_rescue(text), public.use_rescue(text), public.delete_me() from public, anon;
grant execute on function public.set_rescue(text), public.use_rescue(text), public.delete_me() to authenticated;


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
create or replace function private.card(p public.profiles, pictures boolean) returns jsonb
  language sql stable security definer set search_path = '' as $$
  select jsonb_build_object('handle', p.handle, 'name', p.name, 'about', p.about, 'look', p.look, 'pic', p.pic, 'back', case when pictures then p.back else '' end)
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
  if h ~ '(foolmoon|mooncall|moonagent|admin|moderator|support|official|resmi|destek|yonetici)' then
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
      insert into private.old_handles (handle, user_id, until) values (was.handle, me, now() + interval '30 days')
        on conflict (handle) do update set user_id = excluded.user_id, until = excluded.until;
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
declare me uuid := private.me(); h text;
begin
  delete from public.profiles p where p.user_id = me returning p.handle into h;
  if h is not null then
    insert into private.old_handles (handle, user_id, until) values (h, me, now() + interval '30 days')
      on conflict (handle) do update set user_id = excluded.user_id, until = excluded.until;
  end if;
  delete from private.asks a where a.sender = me or a.receiver = me;
end $$;

-- only the whole name finds somebody; one who blocked you is not there, and neither is one you have not written right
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
    'asked', exists (select 1 from private.asks a where a.sender = me and a.receiver = p.user_id and a.state = 'open'),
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
  -- a no is not told, and is not asked again for a month
  if was.id is null or was.state = 'yes' then
    if (select count(*) from private.asks a where a.receiver = p.user_id and a.state = 'open') >= 100 then
      return 'closed';
    end if;
    insert into private.asks (sender, receiver) values (me, p.user_id)
      on conflict (sender, receiver) do update set state = 'open', invite = '', at = now();
  end if;
  return 'ok';
end $$;

-- who asked, and which of one's own were said yes to. A code is given out once.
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

create or replace function public.profile_block(handle_ text, on_ boolean) returns void
  language plpgsql security definer set search_path = '' as $$
declare me uuid := private.me(); who uuid;
begin
  select p.user_id into who from public.profiles p where p.handle = lower(btrim(handle_)) and p.user_id <> me;
  if who is null then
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
  public.friend_ask(text), public.friend_asks(), public.friend_answer(uuid, text, text), public.profile_block(text, boolean), public.profile_blocked() from public, anon;
grant execute on function public.profile_mine(), public.profile_save(text, text, text, jsonb, boolean, text, text), public.profile_off(), public.profile_find(text),
  public.friend_ask(text), public.friend_asks(), public.friend_answer(uuid, text, text), public.profile_block(text, boolean), public.profile_blocked() to authenticated;
