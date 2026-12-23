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
