<div align="center">
  <img src="website/public/game-launcher-logo.png" alt="Game Launcher logo" width="84" />
  <h1>Game Launcher</h1>
  <p>
    <a href="https://github.com/LeNomade75/game-launcher/releases/latest"><img src="https://img.shields.io/github/v/release/LeNomade75/game-launcher?display_name=tag" alt="Latest release" /></a>
    <a href="https://github.com/LeNomade75/game-launcher/blob/master/LICENSE"><img src="https://img.shields.io/github/license/LeNomade75/game-launcher" alt="License" /></a>
    <a href="https://github.com/LeNomade75/game-launcher/stargazers"><img src="https://img.shields.io/github/stars/LeNomade75/game-launcher" alt="GitHub stars" /></a>
  </p>
  <p><strong>A cross-platform desktop hub for your PC game library, playtime, performance tools and game captures.</strong></p>
  <p>
    <a href="https://lenomade75.github.io/game-launcher/"><strong>Website</strong></a> ·
    <a href="https://discord.gg/mnvFkqQ7j"><strong>Discord</strong></a> ·
    <a href="https://github.com/LeNomade75/game-launcher/releases/latest"><strong>Download</strong></a> ·
    <a href="https://github.com/LeNomade75/game-launcher/issues"><strong>Issues</strong></a>
  </p>
  <img src="website/public/screenshots/game-launcher-hero.png" alt="Game Launcher desktop interface" width="100%" />
</div>

---

## Overview

**Game Launcher** is a native desktop application built with **Tauri 2, Rust, React and TypeScript**. It brings games from supported storefronts and custom executable paths into one library, then provides game launching, local playtime tracking, activity analytics, optional multi-device synchronization, save management and a capture studio.

The application is designed to work locally without requiring an account. Connecting a Supabase project is optional and enables account-based synchronization between computers.

Feature availability depends on the operating system, installed launchers, drivers and external tools. Windows currently has the broadest feature set; Linux and macOS have platform-specific capabilities and limitations described below.

## Features

### One library for your PC games

- Discover installed games from supported storefronts.
- Add custom games with an executable, launch arguments and working directory.
- Launch and stop games, open installation folders and track play sessions.
- Search, favorite, sort and browse games in grid or list layouts.
- Customize game covers, icons, hero artwork and backgrounds.
- View Steam game details, screenshots and achievement summaries when Steam data is available.

### Supported game sources

Detection and launch behavior depend on the platform and installed launcher.

| Operating system | Detected sources |
| --- | --- |
| **Windows** | Steam, Epic Games, Riot Games, Battle.net, Ubisoft Connect, EA app, GOG Galaxy, Xbox / Microsoft Store, and custom local games |
| **Linux** | Steam, Epic Games and GOG through Heroic Games Launcher, and custom local games |
| **macOS** | Steam, Epic Games, and custom local games |

**Playnite compatibility:** an optional one-time importer remains available for legacy custom-game exports. The primary library is discovered natively from installed storefronts and custom local game entries. Existing Playnite IDs and playtime are preserved during compatibility import.

### Playtime and activity analytics

- Record local game sessions and per-game playtime.
- Explore day, week, rolling 30-day, calendar-year and lifetime views.
- Review activity heatmaps, hourly activity, recent sessions and per-game charts.
- View monthly recap cards and storage usage.
- Export locally stored daily totals and tracked sessions to CSV.
- Filter synchronized activity by device when cloud sync is configured.

**How totals work:** dated activity is based on sessions recorded by Game Launcher. Imported Playnite totals and Steam lifetime playtime are cumulative snapshots; they contribute to lifetime totals but do not recreate historical daily or monthly sessions that the application never recorded.

### Optional account and multi-device sync

Game Launcher supports three data modes:

- **Local only:** no account or remote service is required. Local history remains available on the computer.
- **Official service:** connect to the Supabase project operated for Game Launcher, when available to you.
- **Personal Supabase:** use your own hosted or self-hosted Supabase project.

With synchronization configured, the app can register devices, upload locally tracked sessions and share per-device game-stat snapshots. Offline changes are retained locally and can be synchronized later.

To configure a personal project:

1. Create a Supabase project.
2. Apply the SQL migrations in [supabase/migrations](supabase/migrations) in timestamp order.
3. In **Settings → Account**, choose the custom Supabase server and enter the project URL and its public publishable (or legacy `anon`) key.
4. Create or sign in to the same Game Launcher account on each computer.
5. Use automatic synchronization or **Sync now**.

**Security:** never enter a Supabase `service_role` or secret key in the desktop app. Keep Row Level Security enabled. See [supabase/README.md](supabase/README.md) for the schema, migration process and synchronization contract.

> Multi-device synchronization depends on a correctly configured and reachable Supabase project. Review the repository's Supabase notes for implementation status and outstanding end-to-end validation items.

### Save Manager

The Save Manager integrates [Ludusavi](https://github.com/mtkennerly/ludusavi) for game-save backups and restores.

- Detect an existing Ludusavi installation or select its executable manually.
- Download a compatible Ludusavi release from the application.
- Initialize or update the Ludusavi manifest.
- Back up and restore individual games or multiple games.
- Access Ludusavi cloud upload and download actions.

Cloud providers are configured through Ludusavi and [Rclone](https://rclone.org/). Game Launcher does not create cloud-provider accounts or configure provider credentials on your behalf.

### Replay, clips and screenshots

The capture studio provides tools for recording and managing gameplay moments:

- Rolling replay buffer with configurable duration, frame rate, quality, resolution and video codec.
- Hardware/software encoder selection when supported by the system and FFmpeg build.
- Game audio and microphone input settings, with optional microphone noise suppression.
- Global shortcuts for saving a replay, taking a screenshot and adding a timeline bookmark.
- Clip trimming, waveform display, frame capture, pinning, renaming, copying and deletion.
- Overlay notifications and optional sound feedback.
- Optional Discord webhook sharing.
- Automatic highlight integrations for supported sources, including Steam achievements, CS2 and Dota 2 Game State Integration, League of Legends Live Client API and OCR-based detection where available.

**Capture support by platform**

| Platform | Replay buffer | Screenshots | Notes |
| --- | --- | --- | --- |
| **Windows** | Available with FFmpeg | Available with FFmpeg | Uses the native Windows OCR API. |
| **Linux** | Available on X11/XWayland with FFmpeg | FFmpeg, `grim`, `spectacle` or `gnome-screenshot` | Replay is disabled in a Wayland-only session. OCR uses Tesseract when installed. System audio capture uses `pactl`. |
| **macOS** | Not currently available | Available | The current macOS configuration does not expose the replay buffer. |

### Performance tools

Performance controls are exposed according to operating-system support.

- **Windows:** process priority, CPU-set and hybrid-core controls, EcoQoS background containment, dynamic process balancing, high-resolution timer, power-plan switching, DirectX/GPU preferences, RAM trimming and selected Windows gaming settings.
- **Linux:** game/background process priority, I/O priority, CPU affinity, power-profile switching when `powerprofilesctl` is available, and optional GNOME mouse settings through `gsettings`.
- **macOS:** performance boost controls are not currently exposed.

Presets include **Balanced**, **Competitive** and **Extreme**, with per-game profiles where supported. These controls alter operating-system process or power behavior. Results vary by hardware, drivers and workload; they do not guarantee higher frame rates.

### IGDB metadata for custom games

Custom local games can be enriched with information from [IGDB](https://www.igdb.com/), including cover art, background artwork, summaries, release dates, genres, platforms, developers and publishers.

To enable lookup:

1. Create an application in the [Twitch Developer Console](https://dev.twitch.tv/console/apps).
2. Open **Settings → Local Games**.
3. Enter your Twitch **Client ID** and **Client Secret**.
4. Select **Save and test**, then search IGDB when adding or editing a local game.

IGDB credentials are stored in the operating system's credential vault. The service's API limits apply.

### Desktop experience

- Native Tauri window with a system tray / macOS menu-bar presence.
- Optional launch at login, including background launch.
- Discord Rich Presence with an explicit opt-in setting.
- Automatic update checks against GitHub Releases.
- French, English, Spanish and German interface languages.
- Appearance preferences for accent colors, glass intensity, motion and library layout.

---

## Mobile companion

**[Game Launcher Activity Mobile](https://github.com/LeNomade75/game-launcher-mobile)** is a companion mobile-first web application that can also be installed as a Progressive Web App (PWA).

It connects to the same Supabase project as the desktop app and provides a read-only view of synchronized gaming activity:

- Playtime summaries, activity heatmaps, recent sessions and monthly recaps.
- Per-game statistics with Day, Week, Month, Year and Total views.
- Activity and library views filtered by one PC or across synchronized devices.
- Device status and per-device library snapshots.

The mobile companion does not launch games or access local computer files. It requires a network connection and a Game Launcher account configured for Supabase synchronization.

**Open:** [Game Launcher Activity Mobile](https://lenomade75.github.io/game-launcher-mobile/)  
**Source and setup:** [game-launcher-mobile repository](https://github.com/LeNomade75/game-launcher-mobile)

---

## Screenshots

| Game library | Performance tools | Replay studio |
| :---: | :---: | :---: |
| ![Game library](website/public/screenshots/game-launcher-library.png) | ![Performance settings](website/public/screenshots/game-launcher-boost.png) | ![Replay studio](website/public/screenshots/game-launcher-replay.png) |

| Social and profile | Monthly activity recap |
| :---: | :---: |
| ![Social view](website/public/screenshots/game-launcher-social.png) | ![Monthly Wrapped](website/public/screenshots/game-launcher-wrapped.png) |

---

## Download

Download the latest desktop build from **[GitHub Releases](https://github.com/LeNomade75/game-launcher/releases/latest)**.

Release workflows are configured to build packages for Windows, Linux and macOS. The actual installers and supported formats are listed as assets on each release. The Playnite exporter is packaged by a dedicated Windows workflow.

---

## Build from source

### Requirements

- **Node.js 20 or newer** and npm.
- **Rust stable**, installed with [rustup](https://rustup.rs/).
- The native development dependencies required by [Tauri 2](https://v2.tauri.app/start/prerequisites/).

Additional platform requirements:

- **Windows:** Microsoft C++ Build Tools (MSVC) and the WebView2 runtime.
- **macOS:** Xcode Command Line Tools.
- **Linux (Debian / Ubuntu):** Tauri's WebKitGTK, GTK and app-indicator development libraries:

  ```bash
  sudo apt-get update
  sudo apt-get install -y \
    libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev librsvg2-dev patchelf \
    libgtk-3-dev libayatana-appindicator3-dev
  ```

See the official [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for other distributions and current platform requirements.

### Run the desktop app in development

From the repository root:

```bash
npm ci
npm run tauri dev
```

### Build the desktop app

```bash
npm run tauri build
```

Tauri writes compiled binaries and platform bundles under `src-tauri/target/release/`, including the platform-specific `bundle/` directory.

### Run and build the website

The public website lives in `website/` and uses Vite, React and Tailwind CSS.

```bash
cd website
npm ci
npm run dev
npm run build
npm run preview
```

The public website is deployed through the GitHub Pages workflow.

### Build the Playnite exporter

The Playnite extension targets .NET Framework 4.6.2 and must be built on Windows with the Playnite SDK available.

```powershell
dotnet build .\PlayniteGameLauncherExporter.csproj -c Release -p:PlayniteInstallDir="C:\Program Files\Playnite"
```

See [tools/playnite-exporter/README.md](tools/playnite-exporter/README.md) for installation and manual build instructions.

---

## Optional runtime tools

Some features rely on external programs being installed and available on the system.

| Tool | Purpose |
| --- | --- |
| [FFmpeg](https://ffmpeg.org/) | Replay buffer, clips and supported screenshot paths |
| `grim`, `spectacle`, `gnome-screenshot` | Linux screenshot capture alternatives |
| `pactl` | Linux system audio detection and capture |
| [Tesseract](https://tesseract-ocr.github.io/) | OCR-based highlight detection on supported Linux setups |
| `powerprofilesctl` | Linux power-profile switching |
| `gsettings` | GNOME mouse settings |
| [Heroic Games Launcher](https://heroicgameslauncher.com/) | Epic and GOG library discovery on Linux |
| [Ludusavi](https://github.com/mtkennerly/ludusavi) | Save backup and restore operations |
| [Rclone](https://rclone.org/) | Cloud storage providers used by Ludusavi |

Availability depends on platform, installation and configuration. Missing optional tools may disable the corresponding feature without preventing local library use.

---

## Repository structure

```text
.
├── .github/workflows/        # CI, release builds, Playnite packaging and Pages deploy
├── src/                      # React + TypeScript desktop interface
│   ├── components/           # Library, captures, settings and analytics views
│   ├── lib/                  # Tauri API, localization and platform helpers
│   └── types/                # Shared frontend data models
├── src-tauri/                # Tauri 2 application and Rust backend
│   ├── src/                  # Discovery, launch, watcher, capture, optimizer and APIs
│   ├── capabilities/         # Tauri plugin permissions
│   └── icons/                # Desktop and platform icons
├── tools/playnite-exporter/  # Playnite custom-game export extension
├── supabase/                 # Account and multi-device SQL migrations
└── website/                  # Public website, guides, blog and screenshots
```

---

## Privacy and security

- The application can be used without an account or remote service.
- IGDB credentials and account refresh tokens are stored in the operating system's credential vault.
- Some settings, including certain API keys and Discord webhook configuration, remain in the local application settings file and are **not encrypted**. Protect access to your computer and its local account.
- Supabase migrations use Row Level Security. Never place a Supabase administrator, `service_role` or secret key in the desktop client.
- The updater currently requires stronger signed-release or trusted-digest verification before downloaded installers can be considered fully verified.
- Performance controls can change process priorities and selected operating-system settings.
- CSV exports contain locally stored activity data. They do not reconstruct Steam sessions that were never recorded by Game Launcher.

Read [SECURITY_NOTES.md](SECURITY_NOTES.md) before sharing diagnostic information or configuring integrations. Do not publish passwords, access tokens, API secrets or webhook URLs in issues.

---

## Contributing

Contributions, bug reports and feature ideas are welcome.

Before opening an issue or pull request:

1. Search [existing issues](https://github.com/LeNomade75/game-launcher/issues) to avoid duplicates.
2. Include your operating system, relevant launcher and clear reproduction steps when reporting a bug.
3. Keep platform-specific behavior explicit and avoid assuming that a feature is supported identically on every OS.
4. Run the relevant checks locally and summarize what you tested.

For security-sensitive reports, do not open a public issue containing credentials or exploitable details. Review [SECURITY_NOTES.md](SECURITY_NOTES.md) first.

---

## License

**No `LICENSE` file is currently present in this repository.** Until a license is added, no permission to redistribute, modify or use this project commercially should be assumed. Please contact the repository owner before reusing the code.

---

## Links

- **Website:** https://lenomade75.github.io/game-launcher/
- **Discord:** https://discord.gg/mnvFkqQ7j
- **Downloads:** https://github.com/LeNomade75/game-launcher/releases
- **Issues and feature requests:** https://github.com/LeNomade75/game-launcher/issues
- **Mobile companion:** https://github.com/LeNomade75/game-launcher-mobile
