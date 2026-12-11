# Changelog

## 1.8.0 — 2026-12-10

A large release: Medal-style auto-clips, a much lighter replay, a game boost that does what it says,
two new launchers, silent auto-updates, and a long list of fixes across Windows, macOS and Linux.

### New

- **Medal-style auto-clips.** Events no longer save a clip each: the first one opens a short window,
  the next ones extend it and upgrade its name (Double → Triple → Quadra Kill / ACE), and a single clip
  is saved once the action settles. A lone kill waits for a second one.
- **VALORANT kill detection.** VALORANT has no event API, so Kuro reads the kill feed: the player's
  Riot name comes from the Riot Client's local API, names are isolated from the colored plates and read
  with the Windows OCR engine, and a row is a kill when the player's name is on the left. Scanning only
  runs during a match (`sessionLoopState = INGAME`), never in menus, agent select or on the desktop.
- **End-of-match recap** in game and in the launcher: clips saved, automatic ones, and VALORANT kills
  detected. Other games show it when they close.
- **Rockstar Games Launcher** (Windows): GTA V, Red Dead Redemption 2 and other titles, started through
  the launcher, with artwork and store page from Steam.
- **RecompLauncher** (Windows, macOS, Linux incl. Flatpak and portable installs): every installed PC
  recomp, started with `--play` so RecompLauncher keeps tracking play time and backups.
- **Silent, signed auto-updates** (`tauri-plugin-updater`): downloaded in the background, signature
  checked, installed with no installer window, never during a game. Toggle and manual check in
  Settings → Updates. Releases now publish `latest.json`.
- **Prism Launcher on macOS** and **Epic `LauncherInstalled.dat` fallback on macOS**.
- **Linux download** on the website (AppImage, deb, rpm).
- **License:** PolyForm Noncommercial 1.0.0 (`LICENSE.md`).

### Replay & clips

- **Zero-copy GPU capture**: Desktop Duplication frames go straight to NVENC/AMF (Quick Sync through
  `hwmap`) instead of a CPU round-trip. Measured on an RTX 4070 laptop: 2.0 s of CPU for 8 s of
  capture instead of 10.7 s. Older pipelines remain as fallbacks; the last working one is tried first.
- Clips now include the segment being written when the hotkey is pressed (cut cleanly with `outpoint`),
  so the last 0–3 seconds are no longer lost.
- Fixed two replay buffers recording at once into the same folder (concurrent starts are serialized).
- The capture `ffmpeg` is tied to Kuro's lifetime on Windows (Job Object): no orphan recorder after a
  crash.
- A replay started on a silent desktop no longer stays video-only: it restarts with game audio once a
  game runs.
- OCR now scans every finished segment (it skipped ~40% of the footage) and decodes keyframes only.
- Debug logs: `captures/.buffer/.ocr/ocr.log` (what each segment read) and `captures/.buffer/replay.log`
  (why a pipeline was skipped).

### Game boost

- Only acts during a game session (library game, or a fullscreen app in the foreground) and restores
  everything afterwards, mouse acceleration included. Nothing changes on the desktop anymore.
- Sets the dedicated GPU for every library game **before** launch, when Windows actually reads it.
- One-time repair of `GpuPreference=2` entries that 1.7 wrote for Windows shell components, WebView2
  and Kuro itself (they kept the dGPU from idling on laptops), plus a guard against it.
- Falls back to the Windows "Best performance" power mode on laptops that only allow the Balanced plan.
- Never empties the game's memory (hard page faults = stutter); only known background apps are trimmed.
- Never contains audio, anti-cheat, overlays, voice chat or the game's own helper processes; releases an
  app as soon as it comes back to the foreground.
- Reports games whose anti-cheat blocks priority changes instead of counting them as boosted.
- No pinning on multi-CCD Ryzen (could pick the CCD without 3D V-Cache).
- Linux: session-only real-time loop, no `drop_caches`.

### Performance & reliability

- Settings are cached in memory and saved atomically (temp file + rename); an unreadable file is set
  aside instead of being overwritten. Previously a crash during a save could reset all stats.
- Library scans are reused for 30 s by the running-game poll instead of rescanning every launcher every
  3 seconds; the poll pauses while Kuro is minimized.
- `ffmpeg -version` is no longer spawned on every replay status check.
- Startup bundle 613 KB → 421 KB (Settings and Captures load lazily).

### Fixes

- Windows: URIs were opened through `cmd /C start`, which cut Epic launch URIs at `&`.
- Legacy updater: Linux picked the AppImage and opened it with `xdg-open`; it now offers `.deb`/`.rpm`.
- Release notes links now open in the browser (`window.open` did nothing in the webview).
- Windows-only path separators in a Legendary test.
- macOS/Linux dead-code warnings.

### Interface

- Captures view: flat replay bar, readable encoder names, filters with counts, game picker, clips grouped
  by day, one action bar per card.
- Boost tab: plain status, live figures, profile cards, advanced settings folded and written in plain
  language.

### Project

- CI on every push and pull request: frontend build and Rust tests on Windows, macOS and Linux.
- Release workflow: signed updater artifacts and `latest.json`. Needs the `TAURI_SIGNING_PRIVATE_KEY` and
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` repository secrets.
- Website: SEO for Windows/macOS/Linux and the new features, five new articles, rewritten Kuro Boost
  article.
