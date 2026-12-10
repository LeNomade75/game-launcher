# Game Launcher — account and multi-device sync

This folder contains the Supabase migrations for optional Game Launcher accounts, multi-device playtime, and transferable game artwork.

## Deployment modes

- **Official service:** point the desktop client at the Supabase project operated by Game Launcher.
- **Personal Supabase:** the user creates a Supabase project (hosted or self-hosted), applies every migration in this folder, then enters the project URL and publishable/anon key in the app.
- **Local only:** do not configure a remote endpoint; the existing local playtime history remains authoritative.

The same schema is used in official and personal projects so a client can target either without changing its data model.

## Apply the migrations

Apply every SQL migration in timestamp order in the Supabase SQL Editor, or apply them with the Supabase CLI:

```sh
supabase db push
```

For a new project, first link the CLI to that project and place this repository's migration under the Supabase CLI migrations directory as appropriate for your checkout.

## Client security requirements

- Only the Supabase project URL and publishable (or legacy anon) key may be shipped in the desktop client.
- Never put a `service_role` or secret key in the desktop application.
- Keep Row Level Security enabled. The policies in the migration restrict profile, device, and session rows to `auth.uid()`.
- Do not disable email verification or password security controls just to simplify setup.
- A personal Supabase project must be reachable by every device that should synchronize.

## Session identity and synchronization contract

- Generate one stable opaque session identifier per locally recorded play session and reuse it for every retry.
- Register one stable opaque device identifier per machine/user profile; the current desktop implementation derives it deterministically from the machine name and OS username.
- The local watcher records sessions for detected games with device ID and display name. Legacy sessions without device metadata remain visible in the aggregate view but cannot be assigned retroactively to a device.
- Store durations as integer seconds in the remote table; convert the launcher's existing minute-based session duration at the sync boundary.
- Include game display names and only public HTTP(S) artwork URLs with each session. Local filesystem paths must never be uploaded.
- Resolve Steam App IDs through the public Steam Store appdetails endpoint when a session has only an ID; cache successful metadata locally and use the CDN artwork URLs as fallbacks.
- Upsert sessions using the authenticated user's ID and session identifier. The composite primary key makes retries idempotent.
- Never merge data from different Supabase projects automatically. A project change is a data-source change and should require an explicit confirmation/export.

## Current implementation status

Implemented on `feature/multi-device-playtime`:
- Supabase endpoint + public key configuration in Settings → Account and connectivity test.
- Game Launcher account sign-up/sign-in, secure refresh-token storage via the operating-system credential vault, automatic token refresh, and local-device sign-out.
- Device registration plus play-session upload/download, with idempotent upserts and updates to already imported sessions.
- Automatic background synchronization every 30 seconds when cloud mode is configured, plus a manual sync action.
- Session metadata includes the game title and public artwork URLs; local file paths are deliberately excluded.
- Steam App IDs are resolved through the public Steam Store appdetails endpoint when the session only has an ID, with CDN artwork fallbacks.
- Activity views use synchronized session titles and artwork, including the monthly recap and recent sessions.
- The additional `20261210010000_game_session_artwork.sql` migration adds the artwork columns to existing projects.

Still to validate:
- The latest Rust and frontend builds after the persistent-auth and artwork changes.
- End-to-end synchronization on two real PCs, including an already imported session whose metadata is enriched later.
- Behavior on systems without an available OS credential vault.

The local-only mode and existing history remain available.
