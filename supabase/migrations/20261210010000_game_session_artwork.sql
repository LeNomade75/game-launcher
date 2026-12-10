-- Apply this migration to existing Game Launcher Supabase projects.
alter table public.gl_play_sessions
  add column if not exists hero_url text not null default '',
  add column if not exists logo_url text not null default '',
  add column if not exists cover_url text not null default '',
  add column if not exists icon_url text not null default '';
