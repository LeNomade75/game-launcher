<div align="center">
  <img src="website/public/game-launcher-logo.png" alt="Game Launcher logo" width="84" />
  <h1>Game Launcher</h1>
  <p><a href="https://github.com/LeNomade75/game-launcher/releases/latest"><img src="https://img.shields.io/github/v/release/LeNomade75/game-launcher?display_name=tag" alt="Latest release" /></a> <a href="https://github.com/LeNomade75/game-launcher/blob/master/LICENSE"><img src="https://img.shields.io/github/license/LeNomade75/game-launcher" alt="License" /></a> <a href="https://github.com/LeNomade75/game-launcher"><img src="https://img.shields.io/github/stars/LeNomade75/game-launcher" alt="GitHub stars" /></a></p>
  <p><strong>A cross-platform desktop game library, playtime dashboard, performance toolkit and capture studio.</strong></p>

  <p>
    <a href="https://lenomade75.github.io/game-launcher/"><strong>Website</strong></a> ·
    <a href="https://discord.gg/mnvFkqQ7j"><strong>Discord</strong></a> ·
    <a href="https://github.com/LeNomade75/game-launcher/releases/latest"><strong>Latest release</strong></a> ·
    <a href="https://github.com/LeNomade75/game-launcher/issues"><strong>Issues</strong></a>
  </p>

  <img src="website/public/screenshots/game-launcher-hero.png" alt="Game Launcher desktop interface" width="100%" />
</div>

---

## What is Game Launcher?

Game Launcher is a native desktop application built with **Tauri 2, Rust, React and TypeScript**. It brings installed games from supported storefronts and custom executable paths into one library, then adds game launching, local playtime tracking, activity analytics, optional multi-device sync, save management and game capture tools.

The feature set is platform-aware. Windows has the broadest launcher detection, Windows-specific performance controls and replay capture. Linux has its own process and power-profile optimizer, plus capture support when the required desktop tools are available. macOS supports the library, playtime, settings and screenshots, but does not currently expose the replay-buffer or performance-boost features.

## Mobile companion

Game Launcher also has a dedicated mobile companion: **[Game Launcher Activity Mobile](https://github.com/LeNomade75/game-launcher-mobile)**.

It is a mobile-first, read-only web app that can also be installed as a Progressive Web App (PWA). It connects to the same Supabase project as the desktop application and lets you check your synchronized gaming activity from a phone or browser, including:

- Playtime summaries, activity heatmaps, recent sessions and monthly recaps.
- Per-game statistics with Day, Week, Month, Year and Total views.
- Activity and game-library views filtered by one PC or across synchronized devices.
- Device status and per-device library snapshots.

The mobile companion is designed to complement the desktop application, not replace it. It does not launch games or access local files. It requires a network connection and a Game Launcher account/project configured for Supabase synchronization.

**Open the mobile app:** https://lenomade75.github.io/game-launcher-mobile/

See the [mobile repository](https://github.com/LeNomade75/game-launcher-mobile) for setup instructions, installation as a PWA, deployment details and the exact analytics calculation rules.

---

## Features

### Unified game library

- Detects installed games from supported launchers and local game paths.
- Launches and stops games, opens their install folders, and tracks running sessions.
- Search, favorites, grid/list layouts, and sorting by recent activity, playtime, name or disk usage.
- Add custom games with an executable path, launch arguments and working directory.
- Per-game hero art, cover art, icons and custom backgrounds.
- Steam game details, store screenshots and achievement summaries where Steam data is available.
- Steam profile and friends presence in the desktop interface.

### Supported game sources

Detection depends on the operating system and on the corresponding launcher being installed.

| Platform | Detected sources |
| --- | --- |
| **Windows** | Steam, Epic Games, Riot Games, Battle.net, Ubisoft Connect, EA app, GOG Galaxy, Xbox / Microsoft Store, and custom local games |
| **Linux** | Steam, Epic Games and GOG through Heroic Games Launcher, and custom local games |
| **macOS** | Steam, Epic Games, and custom local games |
| **Playnite migration** | Custom Playnite games can be imported on a supported desktop installation using the companion exporter |

On Linux, Heroic's local configuration is used to discover Epic and GOG entries. Storefront-specific detection and launch behavior is not identical on every platform.

### Local game metadata with IGDB

Custom local games can be enriched with metadata from [IGDB](https://www.igdb.com/): cover art, background artwork, summaries, release dates, genres, platforms, developers and publishers.

To enable lookup:

1. Create an application in the [Twitch Developer Console](https://dev.twitch.tv/console/apps).
2. Open **Settings → Local Games** in Game Launcher.
3. Enter the Twitch **Client ID** and **Client Secret**, then choose **Save and test**.
4. Search IGDB while adding or editing a local game and select the metadata to apply.

IGDB credentials are stored in the operating system's credential vault rather than in the regular application settings file. IGDB is an external service and its API limits apply.

### Playnite custom-game migration

The companion Playnite extension exports **custom Playnite games** to a JSON file that Game Launcher can import. The export can include:

- Playnite's stable game UUID, name and executable path.
- Launch arguments and working directory.
- Cover and background images, copied beside the export file.
- Lifetime playtime and last activity.

In **Settings → Local Games**, use **Download plugin** to download the exporter packaged for the matching Game Launcher release. Install the .pext extension in Playnite, run **Extensions → Export custom games to Game Launcher**, then use **Import from Playnite** and select the JSON file.

The exporter intentionally includes entries where Playnite's <code>IsCustomGame</code> flag is true; it does not export games already managed by Playnite's Steam, Epic, GOG, Xbox or other library integrations. The import is designed as a one-time migration per Game Launcher installation. Duplicate games are matched rather than blindly recreated.

See [tools/playnite-exporter/README.md](tools/playnite-exporter/README.md) for manual build and installation instructions.

### Playtime analytics and Monthly Wrapped

- Local game sessions, daily totals and per-game playtime history.
- Day, week, rolling 30-day, current-year and lifetime views.
- A 52-week activity heatmap, hourly activity matrix, recent-session timeline and per-game charts.
- Activity indicators, session statistics, monthly recap cards and a storage-usage breakdown.
- CSV export of locally stored daily totals and tracked sessions.
- Optional per-device views when Supabase synchronization is configured.

Steam lifetime playtime and Playnite-imported lifetime totals contribute to the **Total** view. They are cumulative snapshots, not historical sessions: daily, weekly, monthly and yearly activity is based on sessions recorded by Game Launcher. The app does not reconstruct past individual Steam sessions that were never recorded by its watcher.

### Optional account and multi-device synchronization

Game Launcher can remain **local-only**. For shared activity across PCs, configure a hosted or self-hosted Supabase project in **Settings → Account**:

1. Create a Supabase project.
2. Apply the SQL migrations in [supabase/migrations](supabase/migrations) in timestamp order.
3. Select **My Supabase server** and enter the project URL and its public publishable (or legacy <code>anon</code>) key.
4. Create or sign in to the same Game Launcher account on each device.
5. Sync automatically or use **Sync now**.

The migrations create profile, device, session and per-device game-stat tables with Row Level Security policies. Account refresh tokens are stored in the operating system's credential vault. Only use a public publishable/anon key in the desktop app; **never enter a Supabase <code>service_role</code> or secret key**.

See [supabase/README.md](supabase/README.md) for deployment modes, migration steps, the sync model and data ownership rules.

### Save Manager

The **Settings → Saves** panel uses [Ludusavi](https://github.com/mtkennerly/ludusavi) for game-save backups and restores.

- Detects an existing Ludusavi executable or lets you choose it manually.
- Can download the latest compatible Ludusavi release for Windows x64, macOS or Linux.
- Initializes or updates the Ludusavi manifest during installation and repair.
- Lists games and available backups, with single-game and multi-game backup/restore actions.
- Exposes Ludusavi's cloud upload/download actions.

Cloud save providers are managed by Ludusavi and [Rclone](https://rclone.org/). Configure your provider in Ludusavi's official interface before using cloud upload/download; Game Launcher does not provision cloud-provider accounts or credentials for you.

### Replay, clips and screenshots

The capture studio includes:

- A rolling replay buffer, configurable duration, frame rate, quality, resolution and video codec (H.264, HEVC or AV1).
- Available hardware/software encoder selection, depending on the machine and installed FFmpeg build.
- Configurable game audio and microphone input, with optional microphone noise suppression.
- Hotkeys for saving a replay clip, taking a screenshot and adding a timeline bookmark.
- Clip trimming, waveform display, frame capture, pinning, renaming, copying and deletion.
- Overlay notifications and optional sound feedback.
- Automatic highlight triggers for supported sources, including Steam achievements, CS2 and Dota 2 Game State Integration, League of Legends Live Client API and OCR where supported.
- Optional Discord webhook sharing.

**Capture availability by platform**

| Platform | Replay buffer | Screenshots | Notes |
| --- | --- | --- | --- |
| **Windows** | Yes, with FFmpeg available | Yes, with FFmpeg available | Windows OCR uses the native Windows OCR API. |
| **Linux** | Yes on X11/XWayland with FFmpeg | FFmpeg, <code>grim</code>, <code>spectacle</code> or <code>gnome-screenshot</code> | Replay capture is disabled in a Wayland-only session. OCR uses Tesseract when installed. System audio capture uses <code>pactl</code>. |
| **macOS** | Not currently available | Yes | The current macOS platform configuration does not expose the replay buffer. |

### Performance tools

Performance controls are shown only when supported by the current operating system.

- **Windows:** process priority, CPU-set and hybrid-core controls, EcoQoS background containment, dynamic process balancing, high-resolution timer, power-plan switching, DirectX/GPU preferences, RAM trimming and selected Windows gaming settings.
- **Linux:** game/background process priority, I/O priority, CPU affinity, power-profile switching when <code>powerprofilesctl</code> is available, and optional mouse settings through GNOME <code>gsettings</code>.
- **macOS:** the current build does not expose the performance-boost engine.

Presets include **Balanced**, **Competitive** and **Extreme**, with per-game profiles where supported. These settings change operating-system process or power behavior; results depend on hardware, drivers and workload. They are not a guarantee of higher frame rates.

### Desktop experience

- Native Tauri window with a system tray / macOS menu-bar presence.
- Optional launch-at-login, including a background launch mode.
- Discord Rich Presence with an explicit opt-in setting.
- Automatic update checks against GitHub Releases.
- French, English, Spanish and German interface languages.
- Appearance preferences including accent palette, glass intensity, motion and library layout.

---

## Screenshots

| Library | Performance tools | Replay & captures |
| :---: | :---: | :---: |
| ![Game library](website/public/screenshots/game-launcher-library.png) | ![Performance settings](website/public/screenshots/game-launcher-boost.png) | ![Replay studio](website/public/screenshots/game-launcher-replay.png) |

| Social and profile | Monthly activity recap |
| :---: | :---: |
| ![Social view](website/public/screenshots/game-launcher-social.png) | ![Monthly Wrapped](website/public/screenshots/game-launcher-wrapped.png) |

---

## Download

Get the latest packaged desktop release from [GitHub Releases](https://github.com/LeNomade75/game-launcher/releases/latest).

The release workflow is configured to build Windows, Linux and macOS packages. Available installers and assets are published on the [latest release page](https://github.com/LeNomade75/game-launcher/releases/latest). The Playnite exporter is packaged by a dedicated Windows workflow.

## Build from source

### Prerequisites

- **Node.js 20+** and npm.
- **Rust stable** installed with [rustup](https://rustup.rs/).
- The native build tools required by [Tauri 2](https://v2.tauri.app/start/prerequisites/).

Platform-specific requirements:

- **Windows:** Microsoft C++ Build Tools (MSVC) and the WebView2 runtime.
- **macOS:** Xcode Command Line Tools. The Tauri configuration declares macOS 10.15 as the minimum system version.
- **Linux (Debian / Ubuntu):** Tauri's WebKitGTK, GTK and app-indicator development libraries:

  ~~~bash
  sudo apt-get update
  sudo apt-get install -y \
    libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev librsvg2-dev patchelf \
    libgtk-3-dev libayatana-appindicator3-dev
  ~~~

Optional Linux runtime tools enable additional features:

| Tool | Used for |
| --- | --- |
| <code>ffmpeg</code> | Replay buffer, clips and supported screenshot paths |
| <code>grim</code>, <code>spectacle</code>, <code>gnome-screenshot</code> | Screenshot capture paths |
| <code>pactl</code> | System audio device detection/capture |
| <code>tesseract</code> | OCR-based highlight detection |
| <code>powerprofilesctl</code> | Performance power-profile switching |
| <code>gsettings</code> | GNOME mouse acceleration settings |
| Heroic Games Launcher | Epic and GOG library discovery |

### Desktop application

From the repository root:

~~~bash
npm ci
npm run tauri dev
~~~

Create a production build for the current host:

~~~bash
npm run tauri build
~~~

Tauri writes the application binary and platform bundles under <code>src-tauri/target/release/</code> (including the platform-specific <code>bundle/</code> directory).

### Website

The public site lives in <code>website/</code>. It uses Vite, React, Tailwind CSS and a server-rendered prerendering step.

~~~bash
cd website
npm ci
npm run dev
npm run build
npm run preview
~~~

The public website is deployed through the GitHub Pages workflow.

### Playnite exporter

The Playnite extension targets .NET Framework 4.6.2 and must be built on Windows with the Playnite SDK available. For a manual build:

~~~powershell
dotnet build .\PlayniteGameLauncherExporter.csproj -c Release -p:PlayniteInstallDir="C:\Program Files\Playnite"
~~~

See [the exporter guide](tools/playnite-exporter/README.md) for the full manual installation process. The release workflow also builds and packages the extension automatically on Windows.

---

## Repository layout

~~~text
.
├── .github/workflows/       # Desktop checks, release builds, Playnite packaging and Pages deploy
├── src/                     # React + TypeScript desktop UI
│   ├── components/          # Library, game dossier, captures, settings and analytics views
│   ├── lib/                 # Tauri API, localization, platform helpers and UI utilities
│   └── types/               # Shared frontend data models
├── src-tauri/               # Tauri 2 application and Rust backend
│   ├── src/                 # Game discovery, launch, watcher, capture, optimizer, auth and APIs
│   ├── capabilities/        # Tauri plugin permissions
│   └── icons/               # Desktop and platform icons
├── tools/playnite-exporter/ # .NET Playnite custom-game export extension
├── supabase/                # Account and multi-device SQL migrations and setup notes
└── website/                 # Public website, guides, blog and screenshots
~~~

## Security and data notes

- The app can be used without an account or remote service; local playtime history remains available in local-only mode.
- IGDB Twitch credentials and account refresh tokens are stored in the operating system's credential vault.
- Other settings, including some API keys and Discord webhook configuration, remain in the local application settings file and are not encrypted. Protect the local account and device.
- Supabase migrations enable Row Level Security and scope user-owned rows to the authenticated user. Never put an administrator/service-role key in the desktop client.
- Date-based activity views use Game Launcher-recorded sessions. Imported lifetime counters are not converted into historical daily activity.
- See [SECURITY_NOTES.md](SECURITY_NOTES.md) for the current security caveats and data-handling details.

## Contributing

Contributions, bug reports and feature ideas are welcome. Before opening a pull request, please:

1. Check existing [issues](https://github.com/LeNomade75/game-launcher/issues) to avoid duplicates.
2. Describe the affected operating system and steps to reproduce when reporting a bug.
3. Keep platform-specific behavior explicit and avoid introducing unsupported platform assumptions.
4. Run the relevant build checks locally and include a clear summary of the change.

For security-sensitive reports, avoid posting credentials, webhook URLs, tokens or private configuration in public issues. Review [SECURITY_NOTES.md](SECURITY_NOTES.md) before sharing diagnostic data.

## License

No `LICENSE` file is currently present in the repository. Until a license is added, the project should not be assumed to be available for redistribution, modification or commercial reuse under an open-source license.

## Community

- **Website:** https://lenomade75.github.io/game-launcher/
- **Discord:** https://discord.gg/mnvFkqQ7j
- **Releases:** https://github.com/LeNomade75/game-launcher/releases
- **Issues and feature requests:** https://github.com/LeNomade75/game-launcher/issues
