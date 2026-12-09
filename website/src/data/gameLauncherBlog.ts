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
  | "multi-store";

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
    id: "tauri-rust",
    category: "product",
    categoryLabel: "Architecture · Rust",
    title: "Tauri v2 + Rust: why Game Launcher uses ~45 MB of RAM",
    date: "Dec 6, 2026",
    dateIso: "2026-12-06",
    readTime: "3 min read",
    summary:
      "How Game Launcher's Tauri v2 (Rust + WebView2) architecture replaces heavy Electron processes with a native, ultra-fast Windows desktop app.",
    searchKeywords: "tauri v2 rust react typescript tailwind framer motion memory ram electron",
    mediaType: "emblem",
    platform: "rust",
    markdown: `## A launcher built to get out of the way the moment your game starts

Most modern PC launchers bundle an entire Chromium browser and Node.js runtime via Electron. That means hundreds of megabytes of RAM consumed continuously before you even launch a single game.

**Game Launcher** takes the opposite approach with **Tauri v2**:

- The system backend (launcher scanning, process tracking, Game Launcher Boost, GPU recording, Discord IPC) is compiled natively in **Rust**.
- The UI (React, TypeScript, Tailwind CSS, Framer Motion) runs inside Windows' built-in **WebView2** engine instead of shipping another browser.

## Architecture comparison

| Component | Game Launcher (Tauri v2) | Typical Electron Launchers |
| --- | --- | --- |
| System core | Native Rust binary | Node.js runtime + JS IPC |
| Rendering engine | Windows WebView2 | Bundled full Chromium |
| Idle memory footprint | ~45 MB RAM | ~480 MB RAM |
| Windows shell | Custom frameless window | Heavy standard frame |

## Obsidian & frosted-glass design

Game Launcher's visual identity pairs pure black (\`#000000\`) and obsidian tones with borderless floating pills and \`backdrop-blur\` surfaces that let fullscreen HD game artwork breathe in the background.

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
    categoryLabel: "Performance · Game Launcher Boost",
    title: "Game Launcher Boost: Working Set Trim & Focus Mode",
    date: "Dec 4, 2026",
    dateIso: "2026-12-04",
    readTime: "3 min read",
    summary:
      "Automatic Windows optimization when launching any game: power plan switching, CPU priority, RAM trimming, and background app throttling.",
    searchKeywords: "game launcher boost performance ram working set trim high_priority_class hags shaders directx",
    mediaType: "screenshot",
    screenshotSrc: `${import.meta.env.BASE_URL}screenshots/game-launcher-boost.png`,
    markdown: `## What runs automatically on game launch

The moment you hit **Play** in Game Launcher, the Rust engine applies targeted Windows optimizations and **automatically restores everything** as soon as the game exits.

1. **High Performance / Ultimate Performance power plan** enabled temporarily for your session.
2. **High CPU priority (\`HIGH_PRIORITY_CLASS\`)** applied to the active game process.
3. **Real-time Working Set Trim** before launch, displaying the exact MB of RAM freed.
4. **Focus Mode** to lower the priority of resource-heavy background apps.

## Apps throttled by Focus Mode

While you play, Game Launcher reduces the CPU contention of background processes without closing them:

- Web browsers (\`chrome.exe\`, \`msedge.exe\`, etc.)
- Third-party game launchers idling in the tray
- Media apps such as \`Spotify.exe\`

\`\`\`text
[Game Launcher Boost] Power Plan       -> Ultimate Performance
[Game Launcher Boost] Working Set Trim -> +1840 MB freed
[Game Launcher Boost] Active Game      -> HIGH_PRIORITY_CLASS
[Game Launcher Boost] Focus Mode       -> 4 background apps lowered
\`\`\`

## Windows checks & 1-click cache cleaner

Under **Settings > Performance**, Game Launcher verifies **Windows Game Mode** and **HAGS** (Hardware-Accelerated GPU Scheduling), offers an option to disable Xbox Game DVR, and includes a 1-click cleaner for temporary files and **DirectX shader caches**.

> Nothing is left altered permanently: as soon as your game closes, Game Launcher restores your original power plan and process priorities.`,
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
    screenshotSrc: `${import.meta.env.BASE_URL}screenshots/game-launcher-replay.png`,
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

Beyond manual hotkeys, Game Launcher automatically captures your best moments without interrupting gameplay:

| Source | Triggered events |
| --- | --- |
| **Steam Achievements** | Instant clip when a Steam achievement unlocks |
| **CS2 & Dota 2 GSI** | Game State Integration (kills, clutches, round highlights) |
| **LoL Live Client API** | Real-time League of Legends combat events |
| **Native Windows OCR (WinRT)** | Multi-game screen detection for kills, aces, and victories |

## Minimalist gallery & Discord Webhook sharing

Every clip and screenshot lands in Game Launcher's clean built-in gallery with a streamlined video player, quick delete, and **1-click Discord channel sharing via Webhook**.`,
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
    screenshotSrc: `${import.meta.env.BASE_URL}screenshots/game-launcher-wrapped.png`,
    markdown: `## Complete PC playtime tracking across every store

Most playtime trackers miss everything outside Steam. Game Launcher unifies:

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
    screenshotSrc: `${import.meta.env.BASE_URL}screenshots/game-launcher-social.png`,
    markdown: `## Native Discord Rich Presence built in Rust

Game Launcher communicates directly with your local Discord desktop client over **native local IPC**, requiring zero external dependencies or background scripts:

\`\`\`text
In launcher -> "Playing Game Launcher · In Game Launcher"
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

On startup, Game Launcher automatically locates your Steam installation and parses \`libraryfolders.vdf\` along with local app manifests to surface every installed game across all drives.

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

Game Launcher automatically detects installed Riot Games titles on Windows:

- **VALORANT**
- **League of Legends** & **Teamfight Tactics (TFT)**
- **Legends of Runeterra (LoR)**
- **2XKO**

## Live tracking & Auto-Clip triggers

Whenever a Riot game is running, Game Launcher tracks your session in real time to populate your monthly stats and Discord Rich Presence.

In **League of Legends**, Game Launcher connects to the local **Live Client API** to clip key plays automatically. In **VALORANT**, native **Windows OCR (WinRT)** captures aces, multi-kills, and match victories.`,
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
      "Access Overwatch 2, Call of Duty, Diablo IV, WoW, Hearthstone, and your entire Epic Games library inside Game Launcher.",
    searchKeywords: "battle.net epic games overwatch 2 call of duty diablo iv wow hearthstone",
    mediaType: "emblem",
    platform: "battlenet",
    markdown: `## Automatic Epic Games & Battle.net indexing

Stop opening multiple clients just to see what is installed on your PC. Game Launcher automatically detects:

- **Battle.net**: *Overwatch 2*, *Call of Duty*, *Diablo IV*, *World of Warcraft*, *Hearthstone*, and more
- **Epic Games**: direct local parsing of your installed Epic manifests

## 1-click launch & Focus Mode

Every Epic and Battle.net session gets live playtime tracking, Discord Rich Presence timers, and **Game Launcher Boost**—which automatically throttles third-party clients in the background once your game launches.`,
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

Alongside Steam, Epic, Riot, and Battle.net, Game Launcher automatically detects games installed from:

- **Ubisoft Connect**
- **EA App**
- **GOG Galaxy**
- **Xbox / Microsoft Store**

## Add any local .exe game

Have an indie build, DRM-free install, or standalone game? Click **\`+ .exe\`** in the library toolbar (or open **Settings > Local Games**):

1. Select any \`.exe\` executable on your drive.
2. Assign a title, custom cover art, and HD backdrop.
3. Get full **live playtime tracking**, **Game Launcher Boost**, **Instant Replay**, and **Discord Rich Presence**.`,
  },
];

export function getArticleById(id: ArticleId): BlogArticle {
  return BLOG_ARTICLES.find((a) => a.id === id) ?? BLOG_ARTICLES[0];
}
