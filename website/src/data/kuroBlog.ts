export type BlogCategory = "all" | "launchers" | "performance" | "product";

export type ArticleId =
  | "tauri-rust"
  | "boost"
  | "replay"
  | "wrapped"
  | "social"
  | "steam"
  | "riot"
  | "battlenet-epic"
  | "multi-store"
  | "auto-clips"
  | "zero-copy-replay"
  | "rockstar-recomp"
  | "linux-macos"
  | "silent-updates";

export interface BlogArticle {
  id: ArticleId;
  category: Exclude<BlogCategory, "all">;
  categoryLabel: string;
  title: string;
  date: string;
  dateIso: string;
  readTime: string;
  summary: string;
  searchKeywords: string;
  mediaType: "screenshot" | "emblem";
  screenshotSrc?: string;
  platform?: "steam" | "riot" | "battlenet" | "xbox" | "rust";
  markdown: string;
}

export const BLOG_FILTERS: { id: BlogCategory; label: string }[] = [
  { id: "all", label: "All" },
  { id: "launchers", label: "Launchers" },
  { id: "performance", label: "Performance" },
  { id: "product", label: "Product & Social" },
];

export const BLOG_ARTICLES: BlogArticle[] = [
  {
    id: "auto-clips",
    category: "product",
    categoryLabel: "Capture · Auto-Clips",
    title: "Medal-style auto-clips: VALORANT kill feed, CS2, Dota 2 & LoL",
    date: "Dec 10, 2026",
    dateIso: "2026-12-10",
    readTime: "4 min read",
    summary:
      "How Kuro clips your multi-kills automatically: it reads the VALORANT kill feed, chains kills into Double, Triple and Quadra clips, and shows a recap at the end of each match.",
    searchKeywords: "auto clip valorant kill feed medal alternative cs2 gsi dota 2 lol multikill double kill ace clutch end of match recap",
    mediaType: "emblem",
    markdown: `## One clip per action, named after the best moment

Kuro keeps the last seconds of gameplay in a GPU replay buffer. When something happens, it doesn't save a clip right away: it opens a short window. If a second kill lands in that window, the window is extended and the clip gets a better name: **Double Kill**, then **Triple Kill**, then **Quadra Kill** or **ACE**.

You get a single clip covering the whole sequence, saved a few seconds after the last kill so the aftermath is in it too. A lone kill doesn't make a clip on its own: it's kept in case a second one follows.

## VALORANT: reading the kill feed

VALORANT has no game-event API for third-party apps, and a double kill shows no text on screen. So Kuro reads the **kill feed** in the top-right corner:

1. Your Riot name comes from the Riot Client running on your PC (its local API).
2. Each finished replay segment is decoded on its keyframes only, which keeps it light.
3. The white names are isolated from the red and teal plates and read with the Windows OCR engine.
4. In each feed row, the killer is on the left and the victim on the right: your name on the left is **your kill**, on the right it's **your death** and is ignored.

Kuro only does this **during a match**: menus, agent select and your desktop when you alt-tab are skipped.

| Game | How kills are detected |
| --- | --- |
| **VALORANT** | Kill feed reading + ACE, CLUTCH and FLAWLESS banners |
| **Counter-Strike 2** | Game State Integration (round kills) |
| **Dota 2** | Game State Integration (kills, streaks) |
| **League of Legends** | Live Client Data API (multikills, First Blood, Baron, Dragon) |
| **Other games** | On-screen banners (Play of the Game, Victory Royale, boss kills…) |

## End-of-match recap

When a VALORANT match ends, Kuro shows how many clips were saved, how many were automatic, and how many of your kills it detected, both in game and in the launcher. For other games, the recap appears when you close the game.

> If a moment was missed, \`captures/.buffer/.ocr/ocr.log\` lists what was read on each segment, so it can be checked instead of guessed.`,
  },
  {
    id: "zero-copy-replay",
    category: "performance",
    categoryLabel: "Capture · GPU",
    title: "Zero-copy GPU replay: 5x less CPU while you record",
    date: "Dec 10, 2026",
    dateIso: "2026-12-10",
    readTime: "3 min read",
    summary:
      "Kuro's instant replay now keeps every frame on the graphics card, from screen capture to NVENC or AMF encoding. Measured on an RTX 4070 laptop: about 5x less CPU.",
    searchKeywords: "zero copy capture ddagrab nvenc amf quick sync instant replay low cpu desktop duplication shadowplay alternative",
    mediaType: "emblem",
    markdown: `## The problem: a round trip through the CPU

Capturing the screen with the Desktop Duplication API gives you frames that already live on the GPU. Many recorders then copy each frame back to system memory, convert its colors on the CPU, and send it to the GPU encoder again, 60 times per second.

## What Kuro does now

The captured frame goes **straight to the hardware encoder**: NVIDIA NVENC and AMD AMF take Direct3D 11 textures directly, Intel Quick Sync maps them without a copy. The older paths are still there as fallbacks, tried in order, and Kuro remembers which one worked last time.

| Path | CPU time for 8 s of 1080p60 capture* |
| --- | --- |
| Capture → CPU copy → color conversion → NVENC | 10.7 s |
| **Capture → NVENC (zero-copy)** | **2.0 s** |

*Measured with ffmpeg on an RTX 4070 laptop GPU.

## Smaller fixes that matter

- **The last seconds are kept.** The segment being written when you press the hotkey used to be dropped, so clips missed up to 3 seconds of the action. It's now included and cut cleanly before its unfinished end.
- **One recorder only.** Two parts of the launcher could start the replay at once and record into the same folder. Starts are now serialized.
- **No orphan recorder.** On Windows, the capture process is tied to Kuro: if Kuro crashes or is killed, the recorder stops with it.
- **Game audio stays in.** Started on a silent desktop, the replay used to fall back to video only for the whole session. It now restarts with sound once a game is running.`,
  },
  {
    id: "rockstar-recomp",
    category: "launchers",
    categoryLabel: "Launchers · New",
    title: "Rockstar Games Launcher & RecompLauncher support",
    date: "Dec 10, 2026",
    dateIso: "2026-12-10",
    readTime: "2 min read",
    summary:
      "GTA V, Red Dead Redemption 2 and other Rockstar titles now appear in Kuro with their artwork, and so do PC recomps installed with RecompLauncher.",
    searchKeywords: "rockstar games launcher gta v red dead redemption 2 recomplauncher recomp zelda 64 recompiled majora's mask n64 pc port launcher",
    mediaType: "emblem",
    markdown: `## Rockstar Games Launcher

Kuro reads the games registered by the Rockstar Games Launcher on Windows and starts them through it, so sign-in and updates keep working.

- The real game program is picked, not the BattlEye loader or the language selector.
- Copies bought on Steam or Epic stay under those stores and aren't listed twice.
- Covers, backgrounds and the game page (description, screenshots) come from the game's Steam store page.

## RecompLauncher

[RecompLauncher](https://github.com/elripalda/RecompLauncher) installs PC recomps: native PC versions of console games, built from your own copy of the game. Kuro reads its library and lists every installed recomp:

- On **Windows, macOS and Linux**, including the Flatpak and portable installs.
- Games start through RecompLauncher (\`--play\`), so its play time, save backups and quick menu keep working. Without the launcher, Kuro runs the game's program directly.
- Your custom covers from RecompLauncher are reused, and the original game's name is shown when it's known.`,
  },
  {
    id: "linux-macos",
    category: "launchers",
    categoryLabel: "Platforms",
    title: "Kuro on Windows, macOS and Linux",
    date: "Dec 10, 2026",
    dateIso: "2026-12-10",
    readTime: "3 min read",
    summary:
      "Kuro ships for Windows, macOS and Linux (AppImage, deb, rpm). Here is what works on each system, from Heroic and Prism Launcher to Epic on macOS.",
    searchKeywords: "linux game launcher appimage deb rpm heroic legendary proton wine macos epic games prism launcher minecraft cross platform",
    mediaType: "emblem",
    markdown: `## One launcher, three systems

Every release is built and tested on Windows, macOS and Linux by the project's CI.

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Steam | Yes | Yes | Yes (Proton games included) |
| Epic Games | Yes | Yes | Through Heroic / Legendary |
| GOG | Yes | — | Through Heroic |
| Riot, Battle.net, Ubisoft, EA, Xbox, Rockstar | Yes | — | — |
| RecompLauncher | Yes | Yes | Yes (incl. Flatpak) |
| Prism Launcher (Minecraft) | Yes | Yes | Yes (incl. Flatpak & AppImage) |
| Instant replay & auto-clips | Yes | — | X11 / XWayland |

## What changed recently

- **macOS**: Epic games are also found through the launcher's install list, and Prism Launcher instances are detected and started directly.
- **Linux**: the game boost only acts during a detected game session and never empties the page cache, which would make the game reload its files from disk.
- **Updates**: the AppImage updates itself silently; \`.deb\` and \`.rpm\` installs are offered the matching package.`,
  },
  {
    id: "silent-updates",
    category: "product",
    categoryLabel: "Product · Updates",
    title: "Silent, signed auto-updates (and safer saves)",
    date: "Dec 10, 2026",
    dateIso: "2026-12-10",
    readTime: "2 min read",
    summary:
      "Kuro now downloads, verifies and installs new versions in the background with no installer window, never during a game, and can no longer lose your stats in a crash.",
    searchKeywords: "auto update silent tauri updater signed release no installer window windows macos linux appimage atomic save",
    mediaType: "emblem",
    markdown: `## Updates you don't have to think about

With **Settings → Automatic updates** on (the default), Kuro checks for a new version at startup and every few hours:

1. The update is downloaded in the background.
2. Its signature is checked against the key built into Kuro, so a tampered file is refused.
3. It installs with **no installer window** and Kuro restarts on its own.

Kuro never restarts under a running game: the update waits until you're done. You can also check by hand from the same settings card.

## Your stats are safer too

Kuro stores your playtime, favorites and settings in a single file. It used to be written in place: a crash or power cut during a save could corrupt it, and the launcher would then start from zero. Saves are now written to a temporary file and swapped in atomically, and a file that can't be read is set aside instead of being overwritten.`,
  },
  {
    id: "tauri-rust",
    category: "product",
    categoryLabel: "Architecture · Rust",
    title: "Tauri v2 + Rust: why Kuro uses ~45 MB of RAM",
    date: "Dec 6, 2026",
    dateIso: "2026-12-06",
    readTime: "3 min read",
    summary:
      "How Kuro's Tauri v2 (Rust + WebView2) architecture replaces heavy Electron processes with a native, ultra-fast Windows desktop app.",
    searchKeywords: "tauri v2 rust react typescript tailwind framer motion memory ram electron",
    mediaType: "emblem",
    platform: "rust",
    markdown: `## A launcher built to get out of the way the moment your game starts

Most modern PC launchers bundle an entire Chromium browser and Node.js runtime via Electron. That means hundreds of megabytes of RAM consumed continuously before you even launch a single game.

**Kuro** takes the opposite approach with **Tauri v2**:

- The system backend (launcher scanning, process tracking, Kuro Boost, GPU recording, Discord IPC) is compiled natively in **Rust**.
- The UI (React, TypeScript, Tailwind CSS, Framer Motion) runs inside Windows' built-in **WebView2** engine instead of shipping another browser.

## Architecture comparison

| Component | Kuro (Tauri v2) | Typical Electron Launchers |
| --- | --- | --- |
| System core | Native Rust binary | Node.js runtime + JS IPC |
| Rendering engine | Windows WebView2 | Bundled full Chromium |
| Idle memory footprint | ~45 MB RAM | ~480 MB RAM |
| Windows shell | Custom frameless window | Heavy standard frame |

## Obsidian & frosted-glass design

Kuro's visual identity pairs pure black (\`#000000\`) and obsidian tones with borderless floating pills and \`backdrop-blur\` surfaces that let fullscreen HD game artwork breathe in the background.

\`\`\`json
{
  "palettes": ["mono", "ocean", "sage", "amber"],
  "scrolling": "Inertial smooth scroll",
  "startup": "Animated loading screen + custom frameless window"
}
\`\`\`

> Switch accent palettes anytime under **Settings > Appearance** or tune frosted-glass intensity and hero vignette depth.`,
  },
  {
    id: "boost",
    category: "performance",
    categoryLabel: "Performance · Kuro Boost",
    title: "Kuro Boost: what really adds FPS on a gaming PC",
    date: "Dec 10, 2026",
    dateIso: "2026-12-10",
    readTime: "3 min read",
    summary:
      "Kuro Boost sets the dedicated GPU before launch, lifts power limits, holds background apps back and never throttles the game, then restores everything when you quit.",
    searchKeywords: "kuro boost fps gaming laptop dedicated gpu optimus power mode best performance ecoqos background apps anti-cheat priority",
    mediaType: "screenshot",
    screenshotSrc: `${import.meta.env.BASE_URL}screenshots/kuro-boost.png`,
    markdown: `## What actually adds FPS

A launcher can't invent frames. What it can do is remove what holds your game back. On a gaming laptop or desktop, that comes down to a few things, and Kuro Boost now focuses on them:

1. **The dedicated GPU, set before the game starts.** Windows only reads the "high performance GPU" preference when a program launches, so Kuro assigns it to every game in your library ahead of time instead of mid-session.
2. **Power limits.** For the duration of the game, Kuro switches to the High or Ultimate Performance plan. Many laptops only allow the Balanced plan: there, Kuro moves the Windows power mode to **Best performance** instead.
3. **Background apps held back.** Browsers, launchers idling in the tray, Spotify, OneDrive and RGB tools get a lower priority and Windows' efficiency mode while you play. Any app you switch back to gets its full speed again right away.
4. **The game is never throttled.** Kuro opts the game out of Windows' efficiency mode and timer coalescing, so it keeps its pace even on a second monitor.

## What it no longer does

- **No more emptying every process's memory.** Flushing the game's own memory causes stutters when it reads that memory back. Kuro only reclaims memory from known background apps, once at launch and then only when RAM is really short.
- **Nothing on the desktop.** Boost only runs during a game session (a game from your library, or a fullscreen app in the foreground) and everything is restored when it ends, mouse acceleration included.
- **Audio, anti-cheat, overlays and voice chat are never touched.** Slowing them down causes crackling audio, overlay stutter or anti-cheat kicks.

> Some anti-cheats (BattlEye, Vanguard…) block priority changes on the game. Kuro now says so instead of counting the game as boosted.

## Windows checks & cache cleaner

Under **Settings → Boost**, Kuro shows the power plan, Game Mode, HAGS and DirectFlip status, and offers a one-click cleaner for temporary files and DirectX shader caches.`,
  },
  {
    id: "replay",
    category: "performance",
    categoryLabel: "Capture · Instant Replay",
    title: "GPU Instant Replay (AV1 60 FPS) & Smart Auto-Clips",
    date: "Nov 29, 2026",
    dateIso: "2026-11-29",
    readTime: "4 min read",
    summary:
      "Hardware circular buffer recording via NVENC, AMF, or QuickSync, plus automatic highlight detection with CS2 GSI, LoL API, Steam achievements, and WinRT OCR.",
    searchKeywords: "instant replay gpu nvenc amf quicksync av1 hevc h264 auto-clip cs2 dota2 lol ocr winrt webhook discord",
    mediaType: "screenshot",
    screenshotSrc: `${import.meta.env.BASE_URL}screenshots/kuro-replay.png`,
    markdown: `## Hardware circular buffer without FPS drops

Instant Replay continuously records your recent gameplay in a circular buffer encoded directly on your GPU:

- **Hardware encoders**: NVIDIA \`NVENC\`, AMD \`AMF\`, Intel \`QuickSync\`
- **Codecs**: \`H.264\`, \`HEVC\`, \`AV1\` up to **60 FPS**
- **Audio**: game audio + microphone input with built-in **noise suppression**

## Global in-game hotkeys

\`\`\`text
F9  -> Save Instant Replay clip
F8  -> Take HD screenshot
F10 -> Drop a timeline bookmark
\`\`\`

## 4 smart Auto-Clip triggers

Beyond manual hotkeys, Kuro automatically captures your best moments without interrupting gameplay:

| Source | Triggered events |
| --- | --- |
| **Steam Achievements** | Instant clip when a Steam achievement unlocks |
| **CS2 & Dota 2 GSI** | Game State Integration (kills, clutches, round highlights) |
| **LoL Live Client API** | Real-time League of Legends combat events |
| **Native Windows OCR (WinRT)** | Multi-game screen detection for kills, aces, and victories |

## Minimalist gallery & Discord Webhook sharing

Every clip and screenshot lands in Kuro's clean built-in gallery with a streamlined video player, quick delete, and **1-click Discord channel sharing via Webhook**.`,
  },
  {
    id: "wrapped",
    category: "product",
    categoryLabel: "Analytics · Stats",
    title: "Advanced Stats, Activity Heatmap & Monthly Wrapped",
    date: "Nov 24, 2026",
    dateIso: "2026-11-24",
    readTime: "3 min read",
    summary:
      "Unify Steam playtime with live-tracked Epic, Riot, Battle.net, and local .exe sessions in an interactive heatmap and animated monthly Wrapped.",
    searchKeywords: "stats wrapped monthly recap heatmap streaks podium playtime analytics",
    mediaType: "screenshot",
    screenshotSrc: `${import.meta.env.BASE_URL}screenshots/kuro-wrapped.png`,
    markdown: `## Complete PC playtime tracking across every store

Most playtime trackers miss everything outside Steam. Kuro unifies:

- Your existing **Steam** playtime history
- **Live-tracked sessions** across **Epic Games, Riot Games, Battle.net**, and **local \`.exe\` games**

## Your Monthly Recap ("Wrapped")

Open **Settings > Activity** anytime to view your monthly summary for the current or previous month:

- **#1 game of the month** with share of total playtime
- **Month-over-month delta** compared to the previous month
- **Animated Top 3 podium** of your most played titles
- **Favorite time slot**, **active days**, and **longest session**

## Activity heatmap & streaks

The annual activity calendar maps your daily gaming rhythm alongside an hourly weekday matrix, per-game and per-platform breakdowns, session records, and active **streaks**.`,
  },
  {
    id: "social",
    category: "product",
    categoryLabel: "Social · Discord IPC",
    title: "Native Discord Rich Presence & Steam Friends Dock",
    date: "Nov 19, 2026",
    dateIso: "2026-11-19",
    readTime: "2 min read",
    summary:
      "Always-on local Discord IPC with live session timer, real-time online Steam friends dock, and customizable profile pop-up.",
    searchKeywords: "discord rich presence rpc local ipc steam friends profile avatar banner ring",
    mediaType: "screenshot",
    screenshotSrc: `${import.meta.env.BASE_URL}screenshots/kuro-social.png`,
    markdown: `## Native Discord Rich Presence built in Rust

Kuro communicates directly with your local Discord desktop client over **native local IPC**, requiring zero external dependencies or background scripts:

\`\`\`text
In launcher -> "Playing Kuro · In Kuro"
In game     -> "Playing <Game Name>" + live session timer
\`\`\`

## Live Steam friends dock & profile pop-up

The floating dock on the right displays your online Steam friends and what they are currently playing in real time.

Click your profile pill in the top bar to open the customization pop-up:

- **Display name** and **custom status**
- **Avatar** and local **banner**
- **Accent ring color** and presence status`,
  },
  {
    id: "steam",
    category: "launchers",
    categoryLabel: "Guide · Steam",
    title: "Steam: VDF detection, global achievements & live friends",
    date: "Nov 14, 2026",
    dateIso: "2026-11-14",
    readTime: "3 min read",
    summary:
      "Local indexing of all SteamLibrary folders, full Game Dossier with Metacritic scores, and Steam achievement progress with global rarity.",
    searchKeywords: "steam vdf acf achievements global rarity metacritic dossier friends",
    mediaType: "emblem",
    platform: "steam",
    markdown: `## Automatic local indexing of Steam libraries

On startup, Kuro automatically locates your Steam installation and parses \`libraryfolders.vdf\` along with local app manifests to surface every installed game across all drives.

## Game Dossier & global achievement rarity

Every Steam title includes a full dossier view:

- Editorial description, developers, publishers, and **Metacritic score**
- Screenshot galleries and **randomized or custom HD backdrop slideshows**
- Full **Steam achievements** list showing completion progress and **global rarity percentages**

> Pin up to 16 favorite games from Steam or any other launcher right into the floating top bar for 1-click launching.`,
  },
  {
    id: "riot",
    category: "launchers",
    categoryLabel: "Guide · Riot Games",
    title: "Riot Games: VALORANT, LoL, TFT, LoR & 2XKO",
    date: "Nov 10, 2026",
    dateIso: "2026-11-10",
    readTime: "2 min read",
    summary:
      "Automatic detection of all Riot titles, real-time session tracking, and smart Auto-Clips via LoL Live Client API and WinRT OCR.",
    searchKeywords: "riot games valorant lol league of legends tft lor 2xko live client api ocr",
    mediaType: "emblem",
    platform: "riot",
    markdown: `## Every Riot Games title in one library

Kuro automatically detects installed Riot Games titles on Windows:

- **VALORANT**
- **League of Legends** & **Teamfight Tactics (TFT)**
- **Legends of Runeterra (LoR)**
- **2XKO**

## Live tracking & Auto-Clip triggers

Whenever a Riot game is running, Kuro tracks your session in real time to populate your monthly stats and Discord Rich Presence.

In **League of Legends**, Kuro connects to the local **Live Client API** to clip key plays automatically. In **VALORANT**, native **Windows OCR (WinRT)** captures aces, multi-kills, and match victories.`,
  },
  {
    id: "battlenet-epic",
    category: "launchers",
    categoryLabel: "Guide · Battle.net & Epic",
    title: "Battle.net & Epic Games: unified live tracking",
    date: "Nov 5, 2026",
    dateIso: "2026-11-05",
    readTime: "2 min read",
    summary:
      "Access Overwatch 2, Call of Duty, Diablo IV, WoW, Hearthstone, and your entire Epic Games library inside Kuro.",
    searchKeywords: "battle.net epic games overwatch 2 call of duty diablo iv wow hearthstone",
    mediaType: "emblem",
    platform: "battlenet",
    markdown: `## Automatic Epic Games & Battle.net indexing

Stop opening multiple clients just to see what is installed on your PC. Kuro automatically detects:

- **Battle.net**: *Overwatch 2*, *Call of Duty*, *Diablo IV*, *World of Warcraft*, *Hearthstone*, and more
- **Epic Games**: direct local parsing of your installed Epic manifests

## 1-click launch & Focus Mode

Every Epic and Battle.net session gets live playtime tracking, Discord Rich Presence timers, and **Kuro Boost**—which automatically throttles third-party clients in the background once your game launches.`,
  },
  {
    id: "multi-store",
    category: "launchers",
    categoryLabel: "Guide · Multi-Launchers",
    title: "Ubisoft, EA, GOG, Xbox & local .exe games",
    date: "Nov 1, 2026",
    dateIso: "2026-11-01",
    readTime: "3 min read",
    summary:
      "Unify Ubisoft Connect, EA App, GOG Galaxy, Xbox / Microsoft Store, and add any local Windows .exe game manually.",
    searchKeywords: "ubisoft connect ea app gog galaxy xbox microsoft store exe local games",
    mediaType: "emblem",
    platform: "xbox",
    markdown: `## 8 PC storefronts in a single view

Alongside Steam, Epic, Riot, and Battle.net, Kuro automatically detects games installed from:

- **Ubisoft Connect**
- **EA App**
- **GOG Galaxy**
- **Xbox / Microsoft Store**

## Add any local .exe game

Have an indie build, DRM-free install, or standalone game? Click **\`+ .exe\`** in the library toolbar (or open **Settings > Local Games**):

1. Select any \`.exe\` executable on your drive.
2. Assign a title, custom cover art, and HD backdrop.
3. Get full **live playtime tracking**, **Kuro Boost**, **Instant Replay**, and **Discord Rich Presence**.`,
  },
];

export function getArticleById(id: ArticleId): BlogArticle {
  return BLOG_ARTICLES.find((a) => a.id === id) ?? BLOG_ARTICLES[0];
}
