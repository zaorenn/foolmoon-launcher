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
