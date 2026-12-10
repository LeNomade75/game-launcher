<div align="center">
  <img src="website/public/kuro-logo.png" alt="Kuro Logo" width="84" />
  <h1>Kuro</h1>
  <p><strong>Minimalist, ultra-fast Windows PC game launcher, real-time optimizer, and GPU replay studio.</strong></p>

  <p>
    <a href="https://blasteur1916.github.io/kuro-launcher/"><strong>Website</strong></a> ·
    <a href="https://discord.gg/mnvFkqQ7j"><strong>Join the Discord</strong></a> ·
    <a href="https://github.com/blasteur1916/kuro-launcher/releases"><strong>Releases</strong></a>
  </p>

  <img src="website/public/screenshots/kuro-hero.png" alt="Kuro Launcher Preview" width="100%" />
</div>

---

## Features

- **Unified Multi-Platform Library** — Automatically detects installed games across **Steam**, **Epic Games**, **Riot Games**, **Battle.net**, **Ubisoft Connect**, **EA App**, **GOG Galaxy**, **Xbox / Microsoft Store**, and custom local `.exe` games.
  - **Epic Games on Linux** — games installed through **Heroic Games Launcher** (native or Flatpak) or the **Legendary** CLI, with store artwork, Heroic playtime, and Wine/Proton process tracking.
- **Optional Plugins** (Settings → Plugins, all off by default) — **Minecraft** instances as library entries:
  - **Prism Launcher** (Windows & Linux, incl. Flatpak) — PLAY launches the instance directly.
  - **CurseForge** and **Modrinth App** (Windows) — PLAY opens the app; playtime is tracked from the instance's Java process.
- **Kuro HyperBoost Engine** — Real-time Windows performance optimizer (100% anti-cheat safe):
  - Dynamic **ProBalance** CPU governor & **Windows 11 EcoQoS** background containment
  - Hybrid **P-Cores / CCD0 CPU Sets** affinity
  - **0.50 ms** high-resolution timer & High Performance power plan
  - **DirectFlip** + discrete GPU enforcement & **Smart RAM Guard**
  - Presets: **Balanced**, **Competitive**, **Extreme**, plus per-game profiles & GPU shader cache cleaner
- **GPU Replay & Auto-Clip Studio** — Hardware-accelerated **DDA + NVENC / QSV / AMF** (`H.264`, `HEVC`, `AV1`) continuous replay buffer with:
  - In-game click-through overlay notifications
  - **Auto-Clip** triggers for Steam Achievements, **CS2** & **Dota 2** GSI, **League of Legends** Live Client API, and native **Windows OCR (WinRT)**
  - Dual-track game audio + denoised microphone, custom video player with timeline bookmarks & trimming, and 1-click **Discord Webhook** sharing
- **Activity Analytics & Monthly Wrapped** — 52-week playtime heatmap, weekly activity gauge, per-game breakdown, hourly habit matrix, storage donut, and monthly recap card.
- **Native Discord Rich Presence** — Built-in local Discord IPC showing your active game and session timer, with **Join the Discord** and **Website** buttons. On Linux it also finds Flatpak / Snap Discord and Vesktop.
- **Controller Support** — Navigate the whole launcher with an Xbox, PlayStation, Switch Pro or generic pad (D-pad / stick to move, A select, B back, Y favorite, X play, LB/RB tabs, Menu settings). Guide, or View + Menu, brings Kuro to the front. Toggle in **Settings → System**.
- **Multi-Language UI** — Instant switching between **Français**, **English**, **Español**, **Deutsch**, and **Polski** in **Settings → System**. Steam store text and achievements follow the selected language.

---

## Screenshots

| Library | HyperBoost Engine | Replay & Captures |
| :---: | :---: | :---: |
| ![Library](website/public/screenshots/kuro-library.png) | ![HyperBoost](website/public/screenshots/kuro-boost.png) | ![Replay](website/public/screenshots/kuro-replay.png) |

---

## Tech Stack

- **Desktop Shell & Backend**: [Tauri v2](https://v2.tauri.app/) + **Rust** (`windows` Win32 APIs, `sysinfo`, `reqwest`, local Discord IPC, WinRT OCR)
- **Frontend**: **React 18**, **TypeScript**, **Tailwind CSS**, **Framer Motion**, **Lucide Icons**
- **Website** (`website/`): **Vite + React + Tailwind CSS**, hosted on [GitHub Pages](https://blasteur1916.github.io/kuro-launcher/)

---

## Build from Source

### Prerequisites
- **Node.js** 18+
- **Rust** toolchain (`rustup`)
- **Windows 10 / 11** (WebView2 + MSVC Build Tools), **macOS**, or **Linux** (`webkit2gtk-4.1`, `gtk3`, `librsvg`, `libayatana-appindicator`)

### Linux runtime tools (all optional, features degrade gracefully)
- `ffmpeg` (X11 session / XWayland) — replay buffer & clips, `pactl` (PulseAudio/PipeWire) — system & mic audio
- `grim` (Wayland) / `spectacle` / `gnome-screenshot` — screenshots; `wl-copy` or `xclip` — clipboard
- `tesseract` — Auto-Clip OCR; `xdotool` or `xprop` — foreground game detection
- `powerprofilesctl` — HyperBoost performance profile; Heroic Games Launcher — Epic & GOG libraries; `umu-run`/`wine` — custom `.exe` games

### Desktop App
```bash
npm install
npm run tauri dev      # Development
npm run tauri build    # Production build (src-tauri/target/release/Kuro.exe)
```

### Releases & auto-update
Pushing a `v*` tag runs `.github/workflows/release.yml`: it builds Windows, macOS and Linux, signs the
updater artifacts and publishes `latest.json`. Installed copies of Kuro poll it and, when
**Settings → Automatic updates** is on, install the new version silently (no installer window) and restart.

The build needs two repository secrets: `TAURI_SIGNING_PRIVATE_KEY` (content of the private key created with
`npx tauri signer generate`) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Its public key is `plugins.updater.pubkey`
in `src-tauri/tauri.conf.json`; losing the private key means installed copies can no longer auto-update.

### Website
```bash
cd website
npm install
npm run dev            # Local preview
npm run build          # Production bundle
```

---

## Community

- **Discord**: https://discord.gg/mnvFkqQ7j
- **Website**: https://blasteur1916.github.io/kuro-launcher/

---

## License

Kuro is source-available under the [PolyForm Noncommercial License 1.0.0](LICENSE.md): you can use, study,
modify and share it for any **noncommercial** purpose. Any commercial use (selling it, bundling it in a paid
product, using it inside a business) requires a separate agreement with the author.
