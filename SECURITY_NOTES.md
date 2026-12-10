# Game Launcher — Hardened and playtime-history variant

## Applied changes
- Added a WebView Content Security Policy (replacing `csp: null`).
- Discord Rich Presence now defaults to disabled and the UI has an explicit opt-in switch.
- Discord presence uses the configured Application ID and disconnects when disabled.
- Discord webhook URLs are validated as HTTPS Discord webhook URLs.
- Session history is no longer truncated to the last 300 entries.
- Local config saves keep up to five recovery snapshots, with a six-hour snapshot cadence.
- The Activity tab includes a user-triggered CSV export of daily totals and all locally tracked sessions.
- On Unix-like systems, the local settings JSON file is set to mode 0600.
- Updater URLs are parsed structurally, redirects are restricted to HTTPS GitHub release hosts, and downloaded files are capped at 1 GiB.

## Security caveats
- The updater still needs signed release verification or trusted SHA-256 digest verification before launching installers.
- API keys and webhook URLs remain in local JSON settings; they are not encrypted.
- Tauri asset protocol scope remains broad for compatibility with local game art and capture paths.
- Optimizer actions alter process priorities and some Windows settings.
- No compiled binaries or installer are included in this branch.
- CI/build/test validation has not yet been run for this change set.
- CSV contains Game Launcher's stored daily totals and tracked non-Steam session records; it does not reconstruct historical individual Steam sessions that were never recorded.
