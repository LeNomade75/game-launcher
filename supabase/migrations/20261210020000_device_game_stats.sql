-- Per-device game counters are snapshots of the owning machine's local library data.
-- They are deliberately separate from gl_play_sessions (which is the dated activity feed).

create table if not exists public.gl_device_game_stats (
  user_id uuid not null references auth.users(id) on delete cascade,
  device_id text not null,
  game_id text not null,
  game_name text not null default '',
  source text not null default '',
  playtime_minutes bigint not null default 0 check (playtime_minutes >= 0),
  playtime_2weeks_minutes bigint not null default 0 check (playtime_2weeks_minutes >= 0),
  last_played bigint not null default 0 check (last_played >= 0),
  hero_url text not null default '',
  logo_url text not null default '',
  cover_url text not null default '',
  icon_url text not null default '',
  captured_at bigint not null default 0,
  primary key (user_id, device_id, game_id),
  constraint gl_device_game_stats_device_owner_fk
    foreign key (user_id, device_id)
    references public.gl_devices(user_id, device_id)
    on delete cascade
);

create index if not exists gl_device_game_stats_user_device_idx
  on public.gl_device_game_stats(user_id, device_id);

alter table public.gl_device_game_stats enable row level security;

drop policy if exists "Users manage their own Game Launcher device game stats"
  on public.gl_device_game_stats;
create policy "Users manage their own Game Launcher device game stats"
  on public.gl_device_game_stats for all
  using (auth.uid() = user_id)
  with check (auth.uid() = user_id);

grant select, insert, update, delete
  on public.gl_device_game_stats to authenticated;
