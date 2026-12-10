-- Game Launcher: account and multi-device playtime foundation.
-- Apply this migration to the official or self-hosted Supabase project.

create table if not exists public.gl_profiles (
  user_id uuid primary key references auth.users(id) on delete cascade,
  display_name text not null default '',
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table if not exists public.gl_devices (
  device_id text not null,
  user_id uuid not null references auth.users(id) on delete cascade,
  device_name text not null,
  created_at timestamptz not null default now(),
  last_seen_at timestamptz not null default now(),
  primary key (user_id, device_id)
);

create table if not exists public.gl_play_sessions (
  session_id text not null,
  user_id uuid not null references auth.users(id) on delete cascade,
  device_id text not null,
  game_id text not null,
  game_name text not null,
  started_at timestamptz not null,
  ended_at timestamptz,
  duration_seconds integer not null check (duration_seconds >= 0),
  created_at timestamptz not null default now(),
  primary key (user_id, session_id),
  constraint gl_play_sessions_device_owner_fk
    foreign key (user_id, device_id)
    references public.gl_devices(user_id, device_id)
    on delete cascade
);

create index if not exists gl_play_sessions_user_started_idx
  on public.gl_play_sessions(user_id, started_at desc);
create index if not exists gl_play_sessions_user_device_started_idx
  on public.gl_play_sessions(user_id, device_id, started_at desc);

alter table public.gl_profiles enable row level security;
alter table public.gl_devices enable row level security;
alter table public.gl_play_sessions enable row level security;

drop policy if exists "Users manage their own Game Launcher profile" on public.gl_profiles;
create policy "Users manage their own Game Launcher profile"
  on public.gl_profiles for all
  using (auth.uid() = user_id)
  with check (auth.uid() = user_id);

drop policy if exists "Users manage their own Game Launcher devices" on public.gl_devices;
create policy "Users manage their own Game Launcher devices"
  on public.gl_devices for all
  using (auth.uid() = user_id)
  with check (auth.uid() = user_id);

drop policy if exists "Users manage their own Game Launcher sessions" on public.gl_play_sessions;
create policy "Users manage their own Game Launcher sessions"
  on public.gl_play_sessions for all
  using (auth.uid() = user_id)
  with check (auth.uid() = user_id);

grant select, insert, update, delete on public.gl_profiles to authenticated;
grant select, insert, update, delete on public.gl_devices to authenticated;
grant select, insert, update, delete on public.gl_play_sessions to authenticated;

-- Create a profile row automatically when a new Supabase Auth user registers.
create or replace function public.gl_handle_new_user()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
begin
  insert into public.gl_profiles (user_id, display_name)
  values (new.id, coalesce(new.raw_user_meta_data ->> 'display_name', ''))
  on conflict (user_id) do nothing;
  return new;
end;
$$;

drop trigger if exists gl_on_auth_user_created on auth.users;
create trigger gl_on_auth_user_created
  after insert on auth.users
  for each row execute procedure public.gl_handle_new_user();


-- Artwork and display metadata travel with each synced session so a PC
-- without the original game's local files can still render the correct card.
alter table public.gl_play_sessions
  add column if not exists hero_url text not null default '',
  add column if not exists logo_url text not null default '',
  add column if not exists cover_url text not null default '',
  add column if not exists icon_url text not null default '';
