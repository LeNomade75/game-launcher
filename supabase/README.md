# Game Launcher — account and multi-device sync

This folder contains the first backend migration for optional Game Launcher accounts.

## Deployment modes

- **Official service:** point the desktop client at the Supabase project operated by Game Launcher.
- **Personal Supabase:** the user creates a Supabase project (hosted or self-hosted), applies every migration in this folder, then enters the project URL and publishable/anon key in the app.
- **Local only:** do not configure a remote endpoint; the existing local playtime history remains authoritative.

The same schema is used in official and personal projects so a client can target either without changing its data model.

## Apply the migration

Run the SQL file in the Supabase SQL Editor, or apply it with the Supabase CLI:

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
- Upsert sessions using the authenticated user's ID and session identifier. The composite primary key makes retries idempotent.
- Never merge data from different Supabase projects automatically. A project change is a data-source change and should require an explicit confirmation/export.

## Current implementation status

Implemented on `feature/multi-device-playtime`:
- Supabase endpoint + public key configuration in Settings → Account.
- A connectivity test against the Supabase Auth settings endpoint.
- Local device naming.
- Device identity metadata on newly recorded sessions.
- An independent device selector in Activity, with per-device daily, per-game, hourly, KPI, and recent-session views.

Not yet implemented:
- Game Launcher account sign-up/sign-in and password recovery.
- Secure refresh-token storage in the operating system credential vault.
- Device registration and session upload/download against Supabase.
- Conflict/retry handling and cross-PC aggregation.

The configuration screen only saves and tests the endpoint; it does not claim that remote account sync is active yet. The local-only mode and existing history remain available.
