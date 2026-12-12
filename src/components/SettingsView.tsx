import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Check,
  FolderOpen,
  Keyboard,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Sparkles,
  Image as ImageIcon,
  Loader2,
  CheckCircle2,
  ExternalLink,
  Gamepad2,
  ShieldCheck,
  Trash2,
  X,
  Zap,
} from "lucide-react";
import type {
  AccentPalette,
  AppSettings,
  BoostPreset,
  BoostSettings,
  BoostStatus,
  CacheCleanResult,
  CaptureSettings,
  CustomGame,
  DiscordRpcStatus,
  Game,
  GameDiscordRpcProfile,
  GameSource,
  GlassIntensity,
  HeroVignette,
  IgdbGameMetadata,
  LauncherPreferences,
  LibrarySortMode,
  OverlayPosition,
  PlaytimeAnalytics,
  SteamProfile,
  VideoCodec,
  StorageOverview,
} from "../types";
import { api, formatSize, resolveImageSrc, type PlayniteImportResult, type UpdateCheckResult } from "../lib/tauri";
import { dlog } from "../lib/debug";
import { OVERLAY_FADE } from "../lib/overlayMotion";
import { LANGUAGE_OPTIONS, useI18n } from "../lib/i18n";
import { PLATFORM_LABELS, PLATFORM_ORDER } from "../lib/platforms";
import { usePlatformInfo } from "../lib/platformInfo";
import { ActivityHeatmap } from "./ActivityHeatmap";
import { LauncherDiagnosticsPanel } from "./LauncherDiagnosticsPanel";
import SaveManagerPanel from "./SaveManagerPanel";
import { PluginsPanel } from "./PluginsPanel";
import {
  ActivityKpiGrid,
  ActivityPerformanceGauge,
  MonthlyWrappedCard,
  PerGameInteractiveChart,
  PlaytimeByHourHeatmap,
  RecentSessionsList,
  StorageBreakdownDonut,
} from "./StatsCharts";

export type SettingsTab =
  | "activity"
  | "account"
  | "captures"
  | "boost"
  | "local"
  | "saves"
  | "appearance"
  | "system"
  | "about";

const TABS: { id: SettingsTab; label: string }[] = [
  { id: "activity", label: "Activité" },
  { id: "account", label: "Compte" },
  { id: "captures", label: "Captures" },
  { id: "boost", label: "Performance" },
  { id: "local", label: "Jeux locaux" },
  { id: "saves", label: "Sauvegardes" },
  { id: "appearance", label: "Apparence" },
  { id: "system", label: "Système" },
  { id: "about", label: "À propos" },
];

const DEFAULT_BOOST_SETTINGS: BoostSettings = {
  profile: "competitive",
  realtime_boost: true,
  auto_boost_on_launch: true,
  high_performance_power: true,
  high_cpu_priority: true,
  cpu_sets_optimization: true,
  eco_qos_background: true,
  pro_balance_dynamic: true,
  high_res_timer: true,
  directx_gpu_optimizations: true,
  trim_ram_on_launch: true,
  throttle_background_apps: true,
  enable_windows_game_mode: true,
  disable_game_dvr: false,
  disable_mouse_accel: false,
};

const PALETTES: { id: AccentPalette; label: string; sw: string[] }[] = [
  { id: "mono", label: "Mono", sw: ["#121212", "#ffffff", "#d4d4d8", "#71717a"] },
  { id: "ocean", label: "Ocean", sw: ["#173f5f", "#56a3d9", "#9cd3f8", "#8fc6d6"] },
  { id: "sage", label: "Sage", sw: ["#1f4b38", "#2f6b4f", "#96dbb6", "#ece2a8"] },
  { id: "amber", label: "Amber", sw: ["#664410", "#9c6818", "#d69429", "#f6c96c"] },
];

const CALM: [number, number, number, number] = [0.16, 1, 0.3, 1];

export function CorbelSwitch({
  on,
  onChange,
  label,
  disabled = false,
}: {
  on: boolean;
  onChange: (next: boolean) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!on)}
      className={`relative inline-flex h-7 w-12 flex-none items-center rounded-full p-[3px] transition-colors duration-300 disabled:opacity-50 ${
        on ? "bg-white" : "bg-white/20"
      }`}
    >
      <motion.span
        aria-hidden="true"
        className={`block h-[22px] w-[22px] rounded-full shadow-sm ${
          on ? "bg-zinc-950" : "bg-white"
        }`}
        initial={false}
        animate={{ x: on ? 20 : 0 }}
        transition={{ duration: 0.35, ease: [0.22, 1, 0.36, 1] }}
      />
    </button>
  );
}

function formatKeyEventToShortcut(e: KeyboardEvent): string | null {
  const ignored = new Set(["Control", "Shift", "Alt", "Meta", "OS"]);
  if (ignored.has(e.key)) return null;

  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");

  let key = e.key;
  if (key === " ") key = "Space";
  else if (key.length === 1) key = key.toUpperCase();
  else if (/^f\d+$/i.test(key)) key = key.toUpperCase();

  return [...mods, key].join("+");
}

function HotkeyRecorder({
  label,
  description,
  value,
  onChange,
}: {
  label: string;
  description: string;
  value: string;
  onChange: (next: string) => void;
}) {
  const [listening, setListening] = useState(false);

  useEffect(() => {
    if (!listening) return;
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        setListening(false);
        return;
      }
      const shortcut = formatKeyEventToShortcut(e);
      if (shortcut) {
        setListening(false);
        onChange(shortcut);
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [listening, onChange]);

  return (
    <div className="flex flex-wrap items-center justify-between gap-4">
      <div>
        <div className="text-sm font-semibold text-white">{label}</div>
        <div className="text-xs text-white/50 mt-0.5">{description}</div>
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={() => setListening((v) => !v)}
          className={`inline-flex items-center gap-2 px-4 h-9 rounded-full text-xs font-mono font-semibold transition ${
            listening
              ? "bg-white text-zinc-950 animate-pulse"
              : "bg-white/[0.08] hover:bg-white/[0.15] text-white"
          }`}
        >
          <Keyboard className="w-3.5 h-3.5" strokeWidth={1.75} />
          <span>{listening ? "..." : value || "—"}</span>
        </button>

        {value && !listening && (
          <button
            type="button"
            onClick={() => onChange("")}
            aria-label="Clear hotkey"
            className="w-8 h-8 rounded-full flex items-center justify-center text-white/45 hover:text-white hover:bg-white/10 transition"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        )}
      </div>
    </div>
  );
}

interface SettingsViewProps {
  settings: AppSettings;
  analytics: PlaytimeAnalytics;
  initialTab?: SettingsTab;
  games: Game[];
  steamPath: string | null;
  epicPath: string | null;
  profile: SteamProfile | null;
  hasFriendsDock: boolean;
  gamepadNavigationEnabled: boolean;
  onGamepadNavigationChange: (enabled: boolean) => void;
  onUpdatePreferences: (patch: Partial<LauncherPreferences>) => Promise<void>;
  onUpdateCaptureSettings: (capture: CaptureSettings) => Promise<void>;
  onUpdateBoostSettings: (boost: BoostSettings) => Promise<void>;
  onApplyBoostPreset: (preset: BoostPreset) => Promise<void>;
  onUpdateDiscordSettings: (
    enabled: boolean,
    clientId: string,
    webhookUrl: string,
    showIdle: boolean,
    onlySelectedGames: boolean,
    selectedGameIds: string[]
  ) => Promise<void>;
  onResetCustomHeroes: () => Promise<void>;
  onRefreshBoostStatus?: () => void;
  onAddCustomGame: (
    name: string,
    exePath: string,
    heroUrl?: string,
    coverUrl?: string,
    igdbMetadata?: IgdbGameMetadata | null,
    logoUrl?: string,
    installDir?: string
  ) => Promise<void>;
  onSetCustomGameLogo: (gameId: string, logoUrl: string | null) => Promise<void>;
  onSaveGameDiscordRpcProfile: (gameId: string, profile: GameDiscordRpcProfile) => Promise<void>;
  onRemoveCustomGame: (gameId: string) => Promise<void>;
  onImportPlaynite: (filePath: string) => Promise<PlayniteImportResult>;
  availableUpdate: UpdateCheckResult | null;
  onCheckForUpdate: () => Promise<UpdateCheckResult>;
  onInstallUpdate: (update: UpdateCheckResult) => Promise<void>;
  onRescanSteam: () => void;
  onClose: () => void;
}

export function SettingsView({
  settings,
  analytics,
  initialTab = "activity",
  games,
  steamPath,
  epicPath,
  profile,
  hasFriendsDock,
  gamepadNavigationEnabled,
  onGamepadNavigationChange,
  onUpdatePreferences,
  onUpdateCaptureSettings,
  onUpdateBoostSettings,
  onApplyBoostPreset,
  onUpdateDiscordSettings,
  onResetCustomHeroes,
  onRefreshBoostStatus,
  onAddCustomGame,
  onSetCustomGameLogo,
  onSaveGameDiscordRpcProfile,
  onRemoveCustomGame,
  onImportPlaynite,
  availableUpdate,
  onCheckForUpdate,
  onInstallUpdate,
  onRescanSteam,
  onClose,
}: SettingsViewProps) {
  useEffect(() => {
    dlog("mount", "SettingsView mounted");
    return () => dlog("mount", "SettingsView unmounted");
  }, []);
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [storageOverview, setStorageOverview] = useState<StorageOverview | null>(null);
  const [selectedStorageDisks, setSelectedStorageDisks] = useState<string[] | null>(() => {
    try {
      const saved = window.localStorage.getItem("game-launcher.storage-visible-drives");
      if (saved === null) return null;
      const parsed: unknown = JSON.parse(saved);
      return Array.isArray(parsed) && parsed.every((item) => typeof item === "string")
        ? parsed
        : null;
    } catch {
      return null;
    }
  });
  const [storageLoading, setStorageLoading] = useState(false);
  const [storageError, setStorageError] = useState<string | null>(null);
  const [appVersion, setAppVersion] = useState<string | null>(null);
  const [aboutUpdate, setAboutUpdate] = useState<UpdateCheckResult | null>(null);
  const [checkingAboutUpdate, setCheckingAboutUpdate] = useState(false);
  const [aboutUpdateError, setAboutUpdateError] = useState<string | null>(null);
  const [aboutOpenError, setAboutOpenError] = useState<string | null>(null);

  const openAboutUrl = (url: string) => {
    setAboutOpenError(null);
    void openUrl(url).catch((error: unknown) => {
      const message = String(error);
      dlog("about", "Could not open external URL", message);
      setAboutOpenError(message);
    });
  };
  const { pick, lang } = useI18n();
  const platform = usePlatformInfo();
  useEffect(() => {
    let active = true;
    void api.getAppVersion().then((version) => {
      if (active) setAppVersion(version);
    }).catch((error) => {
      dlog("about", "Could not read application version", String(error));
    });
    return () => { active = false; };
  }, []);

  const tabLabel = (id: SettingsTab): string => {
    switch (id) {
      case "activity":
        return pick("Activité", "Activity", "Actividad", "Aktivität");
      case "account":
        return pick("Compte", "Account", "Cuenta", "Konto");
      case "captures":
        return pick("Captures", "Captures", "Capturas", "Aufnahmen");
      case "boost":
        return pick("Performance", "Performance", "Rendimiento", "Leistung");
      case "local":
        return pick("Jeux locaux", "Local games", "Juegos locales", "Lokale Spiele");
      case "saves":
        return pick("Sauvegardes", "Game saves", "Partidas guardadas", "Spielstände");
      case "appearance":
        return pick("Apparence", "Appearance", "Apariencia", "Darstellung");
      case "about":
        return pick("À propos", "About", "Acerca de", "Über");
      default:
        return pick("Système", "System", "Sistema", "System");
    }
  };
  const [captureError, setCaptureError] = useState<string | null>(null);
  const [installingFfmpeg, setInstallingFfmpeg] = useState(false);
  const [ffmpegInstalled, setFfmpegInstalled] = useState(false);
  const [ffmpegInstallNotice, setFfmpegInstallNotice] = useState<{ kind: "success" | "error"; message: string } | null>(null);
  const [audioDevices, setAudioDevices] = useState<string[]>([]);
  const [microphoneLevel, setMicrophoneLevel] = useState<number | null>(null);
  const [microphoneMeterError, setMicrophoneMeterError] = useState<string | null>(null);
  const [webhookUrl, setWebhookUrl] = useState<string>(
    settings.discord_webhook_url ?? ""
  );
  const [discordEnabled, setDiscordEnabled] = useState<boolean>(settings.discord_rpc_enabled ?? false);
  const [discordClientId, setDiscordClientId] = useState(settings.discord_client_id ?? "");
  const [discordShowIdle, setDiscordShowIdle] = useState(settings.discord_rpc_show_idle ?? true);
  const [discordOnlySelected, setDiscordOnlySelected] = useState(settings.discord_rpc_only_selected_games ?? false);
  const [discordSelectedGames, setDiscordSelectedGames] = useState<string[]>(settings.discord_rpc_selected_games ?? []);
  const [rpcStatus, setRpcStatus] = useState<DiscordRpcStatus | null>(null);
  const [savingDiscord, setSavingDiscord] = useState(false);
  const [boostStatus, setBoostStatus] = useState<BoostStatus | null>(null);
  const [runningBoost, setRunningBoost] = useState(false);
  const [applyingBaseline, setApplyingBaseline] = useState(false);
  const [cleaningCache, setCleaningCache] = useState(false);
  const [cleanResult, setCleanResult] = useState<CacheCleanResult | null>(null);
  const [confirmUninstall, setConfirmUninstall] = useState(false);
  const [syncMode, setSyncMode] = useState<"local" | "custom">(settings.sync_mode ?? "local");
  const [supabaseUrl, setSupabaseUrl] = useState(settings.supabase_url ?? "");
  const [supabaseKey, setSupabaseKey] = useState(settings.supabase_anon_key ?? "");
  const [deviceName, setDeviceName] = useState(settings.device_name ?? "Mon PC");
  const [syncNotice, setSyncNotice] = useState<string | null>(null);
  const [syncBusy, setSyncBusy] = useState(false);
  const [authEmail, setAuthEmail] = useState("");
  const [authPassword, setAuthPassword] = useState("");
  const [authBusy, setAuthBusy] = useState(false);
  const [cloudSyncBusy, setCloudSyncBusy] = useState(false);
  const [cloudSyncNotice, setCloudSyncNotice] = useState<string | null>(null);
  const [resetLocalBusy, setResetLocalBusy] = useState(false);
  const [resetCloudBusy, setResetCloudBusy] = useState(false);
  const [resetNotice, setResetNotice] = useState<string | null>(null);
  const [authNotice, setAuthNotice] = useState<string | null>(null);
  const [authStatus, setAuthStatus] = useState<{ authenticated: boolean; email: string | null; user_id: string | null }>({ authenticated: false, email: null, user_id: null });
  const [autostartEnabled, setAutostartEnabled] = useState(false);
  const [autostartLoading, setAutostartLoading] = useState(false);
  const [autostartNotice, setAutostartNotice] = useState<string | null>(null);
  const [selectedDeviceId, setSelectedDeviceId] = useState("all");
  const selectedDeviceAnalytics = selectedDeviceId === "all"
    ? undefined
    : analytics.device_analytics?.find((device) => device.device_id === selectedDeviceId);
  const activityAnalytics: PlaytimeAnalytics = selectedDeviceAnalytics
    ? {
        ...analytics,
        daily_totals: selectedDeviceAnalytics.daily_totals,
        game_daily_minutes: selectedDeviceAnalytics.game_daily_minutes,
        game_lifetime_minutes: selectedDeviceAnalytics.game_lifetime_minutes ?? {},
        daily_session_counts: selectedDeviceAnalytics.daily_session_counts ?? {},
        longest_session_by_month: selectedDeviceAnalytics.longest_session_by_month ?? {},
        hourly_matrix: selectedDeviceAnalytics.hourly_matrix,
        total_sessions: selectedDeviceAnalytics.total_sessions,
        avg_session_mins: selectedDeviceAnalytics.avg_session_mins,
        recent_sessions: selectedDeviceAnalytics.recent_sessions,
        game_metadata: selectedDeviceAnalytics.game_metadata ?? {},
      }
    : analytics;

  useEffect(() => {
    if (
      selectedDeviceId !== "all"
      && !analytics.device_analytics?.some((device) => device.device_id === selectedDeviceId)
    ) {
      setSelectedDeviceId("all");
    }
  }, [analytics.device_analytics, selectedDeviceId]);

  // Build the catalogue from the selected device's lifetime snapshots and dated sessions.
  // Local library counters are never reused for a remote device.
  const activityGames: Game[] = (() => {
    const localGames = new Map(games.map((game) => [game.id, game]));
    const gameIds = new Set([
      ...Object.keys(activityAnalytics.game_daily_minutes ?? {}),
      ...Object.keys(activityAnalytics.game_lifetime_minutes ?? {}),
    ]);
    const result: Game[] = [];
    for (const gameId of gameIds) {
      const days = activityAnalytics.game_daily_minutes?.[gameId] ?? {};
      const current = localGames.get(gameId);
      const metadata = activityAnalytics.game_metadata?.[gameId];
      const isSteamId = /^\d+$/.test(gameId);
      const sessionMinutes = Object.values(days).reduce(
        (total, minutes) => total + (Number.isFinite(minutes) ? minutes : 0),
        0
      );
      const lifetimeMinutes = activityAnalytics.game_lifetime_minutes?.[gameId] ?? sessionMinutes;
      if (lifetimeMinutes <= 0 && sessionMinutes <= 0) continue;

      const session = activityAnalytics.recent_sessions?.find((item) => item.game_id === gameId);
      const sessionName = session?.game_name?.trim();
      const resolvedName =
        metadata?.game_name
        || (sessionName && sessionName !== `Jeu ${gameId}` ? sessionName : "")
        || current?.name
        || `Jeu ${gameId}`;

      result.push({
        id: gameId,
        appid: current?.appid ?? (isSteamId ? gameId : null),
        name: resolvedName,
        source: current?.source ?? (metadata?.source as Game["source"] | undefined) ?? (isSteamId ? "steam" : "local"),
        size_on_disk: current?.size_on_disk ?? 0,
        // These catalogue fields are not period sources in the activity view.
        // Period charts read only the selected device's Game Launcher session buckets.
        last_played: 0,
        playtime_minutes: lifetimeMinutes,
        playtime_2weeks_minutes: 0,
        exe_path: current?.exe_path ?? null,
        install_dir: current?.install_dir ?? null,
        hero_url: current?.hero_url || metadata?.hero_url || session?.hero_url || "",
        logo_url: current?.logo_url || metadata?.logo_url || session?.logo_url || "",
        cover_url: current?.cover_url || metadata?.cover_url || session?.cover_url || "",
        icon_url: current?.icon_url || metadata?.icon_url || session?.icon_url || "",
        is_favorite: current?.is_favorite ?? false,
        tag: current?.tag ?? "",
      });
    }
    return result;
  })();


  useEffect(() => {
    try {
      window.localStorage.setItem(
        "game-launcher.storage-visible-drives",
        JSON.stringify(selectedStorageDisks)
      );
    } catch {
      // Storage preferences are best-effort; the view remains usable if storage is unavailable.
    }
  }, [selectedStorageDisks]);

  useEffect(() => {
    if (tab !== "activity") return;
    let active = true;
    setStorageLoading(true);
    setStorageError(null);
    void api.getStorageOverview()
      .then((overview) => {
        if (!active) return;
        setStorageOverview(overview);
        setSelectedStorageDisks((current) => current === null
          ? null
          : current.filter((mount) => overview.disks.some((disk) => disk.mount_point === mount)));
      })
      .catch((error) => { if (active) setStorageError(String(error)); })
      .finally(() => { if (active) setStorageLoading(false); });
    return () => { active = false; };
  }, [tab]);

  useEffect(() => {
    if (tab !== "account") return;
    let active = true;
    // Explicitly restore the OS-vault session when opening Account settings;
    // the status-only command cannot restore a session after a process restart.
    void api.gameLauncherRestoreSession()
      .then((status) => {
        if (active) {
          setAuthStatus(status);
          setAuthNotice(null);
        }
      })
      .catch((error) => {
        if (active) setAuthNotice(String(error));
      });
    const refresh = () => {
      void api.gameLauncherAuthStatus().then((status) => {
        if (active) setAuthStatus(status);
      }).catch(() => {});
    };
    const timer = window.setInterval(refresh, 1500);
    return () => { active = false; window.clearInterval(timer); };
  }, [tab]);

  useEffect(() => {
    setSyncMode(settings.sync_mode ?? "local");
    setSupabaseUrl(settings.supabase_url ?? "");
    setSupabaseKey(settings.supabase_anon_key ?? "");
    setDeviceName(settings.device_name ?? "Mon PC");
  }, [settings.sync_mode, settings.supabase_url, settings.supabase_anon_key, settings.device_name]);

  useEffect(() => {
    setWebhookUrl(settings.discord_webhook_url ?? "");
    setDiscordEnabled(settings.discord_rpc_enabled ?? false);
    setDiscordClientId(settings.discord_client_id ?? "");
    setDiscordShowIdle(settings.discord_rpc_show_idle ?? true);
    setDiscordOnlySelected(settings.discord_rpc_only_selected_games ?? false);
    setDiscordSelectedGames(settings.discord_rpc_selected_games ?? []);
  }, [settings.discord_webhook_url, settings.discord_rpc_enabled, settings.discord_client_id, settings.discord_rpc_show_idle, settings.discord_rpc_only_selected_games, settings.discord_rpc_selected_games]);

  useEffect(() => {
    if (tab !== "system") return;
    let active = true;
    setAutostartLoading(true);
    void api.getAutostartEnabled()
      .then((enabled) => {
        if (active) {
          setAutostartEnabled(enabled);
          setAutostartNotice(null);
        }
      })
      .catch((error) => {
        if (active) setAutostartNotice(String(error));
      })
      .finally(() => {
        if (active) setAutostartLoading(false);
      });
    return () => {
      active = false;
    };
  }, [tab]);

  useEffect(() => {
    setTab(initialTab);
  }, [initialTab]);

  useEffect(() => {
    if (tab !== "captures") return;
    void api
      .listAudioDevices()
      .then((devs) => setAudioDevices(devs))
      .catch(() => setAudioDevices([]));
  }, [tab]);

  useEffect(() => {
    const device = settings.capture.mic_device ?? "none";
    if (tab !== "captures" || (platform?.os !== "macos" && platform?.os !== "windows") || device === "none") {
      setMicrophoneLevel(null);
      setMicrophoneMeterError(null);
      return;
    }
    let active = true;
    let busy = false;
    const poll = async () => {
      if (busy) return;
      busy = true;
      try {
        const level = await api.getMicrophoneInputLevel(device);
        if (active) {
          setMicrophoneLevel(Math.max(0, Math.min(1, level)));
          setMicrophoneMeterError(null);
        }
      } catch (error) {
        if (active) {
          setMicrophoneLevel(null);
          setMicrophoneMeterError(String(error));
        }
      } finally {
        busy = false;
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 700);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [tab, platform?.os, settings.capture.mic_device]);

  useEffect(() => {
    if (tab !== "boost") return;
    const sync = () => {
      void api.getBoostStatus().then(setBoostStatus).catch(() => {});
    };
    sync();
    const id = setInterval(sync, 2000);
    return () => clearInterval(id);
  }, [tab]);

  const boostCfg: BoostSettings = settings.boost ?? DEFAULT_BOOST_SETTINGS;

  const applyBoostPatch = async (patch: Partial<BoostSettings>) => {
    const next: BoostSettings = { ...boostCfg, ...patch };
    await onUpdateBoostSettings(next);
  };

  useEffect(() => {
    if (tab !== "system") return;
    void api
      .getDiscordRpcStatus()
      .then(setRpcStatus)
      .catch(() => setRpcStatus(null));
  }, [tab]);

  const applyCapturePatch = async (patch: Partial<CaptureSettings>) => {
    setCaptureError(null);
    const next: CaptureSettings = {
      ...settings.capture,
      ...patch,
    };
    try {
      await onUpdateCaptureSettings(next);
    } catch (err) {
      setCaptureError(String(err));
    }
  };

  const handleBrowseCapturesDir = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Choisir le dossier d'enregistrement des captures",
    });
    if (typeof selected === "string" && selected) {
      await applyCapturePatch({ custom_captures_dir: selected });
    }
  };
  const [gameName, setGameName] = useState("");
  const [exePath, setExePath] = useState("");
  const [installDir, setInstallDir] = useState("");
  const [heroUrl, setHeroUrl] = useState("");
  const [coverUrl, setCoverUrl] = useState("");
  const [logoUrl, setLogoUrl] = useState("");
  const [customLogoNotice, setCustomLogoNotice] = useState<string | null>(null);
  const [editingRpcGameId, setEditingRpcGameId] = useState<string | null>(null);
  const [rpcDraft, setRpcDraft] = useState<GameDiscordRpcProfile>({ enabled:false, application_id:"", details:"", state:"", large_image_url:"", large_text:"", small_image_url:"", small_text:"", show_elapsed_time:true });
  const [rpcNotice, setRpcNotice] = useState<string | null>(null);
  const [rpcSaving, setRpcSaving] = useState(false);
  const [selectedIgdbGame, setSelectedIgdbGame] = useState<IgdbGameMetadata | null>(null);
  const [igdbResults, setIgdbResults] = useState<IgdbGameMetadata[]>([]);
  const [igdbSearching, setIgdbSearching] = useState(false);
  const [igdbSearchNotice, setIgdbSearchNotice] = useState<string | null>(null);
  const [igdbConfigured, setIgdbConfigured] = useState<boolean | null>(null);
  const [igdbCredentialsEditing, setIgdbCredentialsEditing] = useState(false);
  const [igdbClientId, setIgdbClientId] = useState("");
  const [igdbClientSecret, setIgdbClientSecret] = useState("");
  const [igdbCredentialsBusy, setIgdbCredentialsBusy] = useState(false);
  const [igdbCredentialsNotice, setIgdbCredentialsNotice] = useState<string | null>(null);
  const [igdbCredentialsError, setIgdbCredentialsError] = useState(false);
  const [addingGame, setAddingGame] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [playniteImportBusy, setPlayniteImportBusy] = useState(false);
  const [playniteImportNotice, setPlayniteImportNotice] = useState<string | null>(null);
  const perGameChartRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (tab !== "local") return;
    let active = true;
    void api.getIgdbStatus()
      .then((status) => {
        if (active) setIgdbConfigured(status.configured);
      })
      .catch((error) => {
        if (active) {
          setIgdbConfigured(false);
          setIgdbCredentialsError(true);
          setIgdbCredentialsNotice(String(error));
        }
      });
    return () => {
      active = false;
    };
  }, [tab]);

  const handleSaveIgdbCredentials = async () => {
    if (!igdbClientId.trim() || !igdbClientSecret.trim()) {
      setIgdbCredentialsError(true);
      setIgdbCredentialsNotice(pick(
        "Renseignez le Client ID et le Client Secret Twitch.",
        "Enter both the Twitch Client ID and Client Secret.",
        "Introduce el Client ID y el Client Secret de Twitch.",
        "Gib Twitch Client ID und Client Secret ein."
      ));
      return;
    }
    setIgdbCredentialsBusy(true);
    setIgdbCredentialsNotice(null);
    setIgdbCredentialsError(false);
    try {
      await api.setIgdbCredentials(igdbClientId, igdbClientSecret);
      await api.testIgdbConnection();
      setIgdbConfigured(true);
      setIgdbCredentialsEditing(false);
      setIgdbClientSecret("");
      setIgdbCredentialsNotice(pick(
        "Connexion IGDB vérifiée. Les identifiants sont enregistrés dans le coffre sécurisé de votre système.",
        "IGDB connection verified. Credentials are stored in your system keychain.",
        "Conexión IGDB verificada. Las credenciales se guardan en el almacén seguro del sistema.",
        "IGDB-Verbindung geprüft. Die Zugangsdaten werden im sicheren Systemspeicher abgelegt."
      ));
    } catch (error) {
      const status = await api.getIgdbStatus().catch(() => ({ configured: false }));
      setIgdbConfigured(status.configured);
      setIgdbCredentialsError(true);
      setIgdbCredentialsNotice(String(error));
    } finally {
      setIgdbCredentialsBusy(false);
    }
  };

  const handleClearIgdbCredentials = async () => {
    setIgdbCredentialsBusy(true);
    setIgdbCredentialsNotice(null);
    setIgdbCredentialsError(false);
    try {
      await api.clearIgdbCredentials();
      setIgdbConfigured(false);
      setIgdbClientId("");
      setIgdbClientSecret("");
      setIgdbCredentialsEditing(true);
      setIgdbCredentialsNotice(pick(
        "Identifiants IGDB supprimés du coffre sécurisé.",
        "IGDB credentials removed from the system keychain.",
        "Credenciales IGDB eliminadas del almacén seguro.",
        "IGDB-Zugangsdaten aus dem sicheren Systemspeicher entfernt."
      ));
    } catch (error) {
      setIgdbCredentialsError(true);
      setIgdbCredentialsNotice(String(error));
    } finally {
      setIgdbCredentialsBusy(false);
    }
  };

  const handleSearchIgdb = async () => {
    const executableName = exePath.trim().split(/[/\\\\]/).pop()?.replace(/\\.exe$/i, "").replace(/[_-]+/g, " ") ?? "";
    const query = gameName.trim() || executableName.trim();
    if (!query) {
      setIgdbSearchNotice(pick("Choisissez un exécutable ou saisissez un nom de jeu.", "Choose an executable or enter a game name."));
      return;
    }
    if (!igdbConfigured) {
      setIgdbSearchNotice(pick("Configurez d'abord vos identifiants IGDB ci-dessus.", "Configure your IGDB credentials above first."));
      return;
    }
    setGameName(query);
    setIgdbSearching(true);
    setIgdbSearchNotice(null);
    setSelectedIgdbGame(null);
    try {
      const results = await api.searchIgdbGames(query);
      setIgdbResults(results);
      if (results.length === 0) {
        setIgdbSearchNotice(pick("Aucun résultat trouvé. Essayez un autre nom.", "No results found. Try a different name."));
      }
    } catch (error) {
      setIgdbResults([]);
      setIgdbSearchNotice(String(error));
    } finally {
      setIgdbSearching(false);
    }
  };

  const handleSelectIgdbGame = (game: IgdbGameMetadata) => {
    setSelectedIgdbGame(game);
    setGameName(game.name);
    if (game.coverUrl) setCoverUrl(game.coverUrl);
    // Clear a previous selection's logo when the newly selected IGDB game has none.
    setLogoUrl(game.logoUrl ?? "");
    if (game.artworkUrls[0]) setHeroUrl(game.artworkUrls[0]);
    setIgdbSearchNotice(null);
  };

  const handleBrowseExe = async () => {
    const selected = await open({
      multiple: false,
      title: "Sélectionner l'exécutable (.exe)",
    });
    if (typeof selected === "string" && selected) {
      setExePath(selected);
      setSelectedIgdbGame(null);
      setIgdbResults([]);
      setIgdbSearchNotice(null);
      if (!gameName.trim()) {
        const base = selected.split(/[/\\]/).pop() ?? "";
        setGameName(base.replace(/\.exe$/i, ""));
      }
    }
  };


  const handleBrowseInstallDir = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: pick("Sélectionner le dossier d'installation du jeu", "Select the game's installation folder"),
    });
    if (typeof selected === "string" && selected) setInstallDir(selected);
  };

  const handleImportPlaynite = async () => {
    setPlayniteImportNotice(null);
    const selected = await open({
      multiple: false,
      title: "Sélectionner l'export Playnite",
      filters: [{ name: "Export Playnite", extensions: ["json"] }],
    });
    if (typeof selected !== "string" || !selected) return;
    setPlayniteImportBusy(true);
    try {
      const result = await onImportPlaynite(selected);
      setPlayniteImportNotice(
        result.already_completed
          ? "L'import Playnite a déjà été effectué sur cette installation."
          : `Import terminé : ${result.imported} ajouté(s), ${result.enriched} complété(s), ${result.skipped_duplicates} doublon(s) ignoré(s), ${result.skipped_invalid} entrée(s) invalide(s).`
      );
    } catch (error) {
      setPlayniteImportNotice(`Échec de l'import Playnite : ${String(error)}`);
    } finally {
      setPlayniteImportBusy(false);
    }
  };

  const handleBrowseImage = async (target: "hero" | "cover" | "logo") => {
    const selected = await open({
      multiple: false,
      title: "Sélectionner une image",
      filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    if (typeof selected === "string" && selected) {
      if (target === "hero") setHeroUrl(selected);
      else if (target === "cover") setCoverUrl(selected);
      else setLogoUrl(selected);
    }
  };

  const openGameRpcEditor = (gameId: string) => {
    const saved = settings.game_discord_rpc_profiles?.[gameId];
    setRpcDraft(saved ? { ...saved, application_id: saved.application_id ?? "" } : { enabled:false, application_id:"", details:"", state:"", large_image_url:"", large_text:"", small_image_url:"", small_text:"", show_elapsed_time:true });
    setRpcNotice(null); setEditingRpcGameId((current) => current === gameId ? null : gameId);
  };
  const suggestRpcFromIgdb = (game: CustomGame) => {
    const summary = game.igdb_summary?.trim();
    const details = summary ? (summary.split(/(?<=[.!?])\\s+/)[0] || summary).slice(0, 128) : game.name;
    const tags = [...(game.igdb_genres ?? []).slice(0, 2), ...(game.igdb_platforms ?? []).slice(0, 1)];
    const state = tags.join(" · ").slice(0, 128) || (game.igdb_developers?.[0] ?? "").slice(0, 128);
    const publicImage = (value?: string | null) => value?.startsWith("https://") ? value : "";
    const largeImage = publicImage(game.cover_url) || publicImage(game.hero_url);
    const smallImage = publicImage(game.logo_url);
    setRpcDraft((current) => ({
      ...current,
      enabled: true,
      details,
      state,
      large_image_url: largeImage || current.large_image_url,
      large_text: game.name.slice(0, 128),
      small_image_url: smallImage || current.small_image_url,
      small_text: (game.igdb_genres?.[0] || game.igdb_developers?.[0] || "").slice(0, 128),
    }));
    setRpcNotice(pick("Suggestions IGDB appliquées — vous pouvez tout modifier avant d’enregistrer.", "IGDB suggestions applied — edit anything before saving."));
  };

  const saveGameRpcProfile = async (gameId: string) => {
    setRpcSaving(true); setRpcNotice(null);
    try { await onSaveGameDiscordRpcProfile(gameId, rpcDraft); setRpcNotice(pick("Profil RPC enregistré.", "RPC profile saved.")); }
    catch (error) { setRpcNotice(String(error)); } finally { setRpcSaving(false); }
  };

  const handleBrowseExistingGameLogo = async (gameId: string) => {
    try {
      const selected = await open({
        multiple: false,
        title: pick("Choisir le logo du jeu", "Choose game logo"),
        filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
      });
      if (typeof selected === "string" && selected) {
        await onSetCustomGameLogo(gameId, selected);
        setCustomLogoNotice(null);
      }
    } catch (error) {
      setCustomLogoNotice(String(error));
    }
  };

  const handleClearExistingGameLogo = async (gameId: string) => {
    try {
      await onSetCustomGameLogo(gameId, null);
      setCustomLogoNotice(null);
    } catch (error) {
      setCustomLogoNotice(String(error));
    }
  };

  const submitCustomGame = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);
    if (!gameName.trim() || !exePath.trim()) {
      setFormError(
        pick(
          "Nom et exécutable requis.",
          "Name and executable required.",
          "Nombre y ejecutable requeridos.",
          "Name und ausführbare Datei erforderlich."
        )
      );
      return;
    }
    setAddingGame(true);
    try {
      await onAddCustomGame(gameName, exePath, heroUrl, coverUrl, selectedIgdbGame, logoUrl, installDir);
      setGameName("");
      setExePath("");
      setInstallDir("");
      setHeroUrl("");
      setCoverUrl("");
      setLogoUrl("");
      setSelectedIgdbGame(null);
      setIgdbResults([]);
      setIgdbSearchNotice(null);
    } catch (err) {
      setFormError(String(err));
    } finally {
      setAddingGame(false);
    }
  };

  const handleAutostartChange = async (enabled: boolean) => {
    setAutostartLoading(true);
    setAutostartNotice(null);
    try {
      setAutostartEnabled(await api.setAutostartEnabled(enabled));
    } catch (error) {
      setAutostartNotice(String(error));
    } finally {
      setAutostartLoading(false);
    }
  };

  useEffect(() => {
    dlog("settings", `tab = ${tab}`, { platformLoaded: !!platform, os: platform?.os });
  }, [tab, platform]);
  const tabs = TABS.filter((t) => {
    // Windows users must be able to open capture settings even if FFmpeg is
    // missing from PATH; otherwise there is no way to diagnose the issue.
    if (t.id === "captures") {
      return platform?.os === "windows" || !!platform && (platform.replay_capture || platform.screenshot);
    }
    if (t.id === "boost") return !!platform?.hyperboost;
    return true;
  });
  const activeTabIndex = Math.max(0, tabs.findIndex((t) => t.id === tab));
  const customHeroCount = Object.keys(settings.custom_heroes ?? {}).length;
  const steamGamesCount = games.filter((g) => g.source === "steam").length;
  const epicGamesCount = games.filter((g) => g.source === "epic").length;
  const otherPlatformsList = PLATFORM_ORDER.filter(
    (src) =>
      src !== "steam" &&
      src !== "epic" &&
      src !== "local" &&
      (platform?.launchers.includes(src) ?? false)
  )
    .map((src: GameSource) => ({
      id: src,
      label: PLATFORM_LABELS[src],
      count: games.filter((g) => g.source === src).length,
    }))
    .filter((item) => item.count > 0);

  return (
    <motion.section
      variants={OVERLAY_FADE}
      initial="hidden"
      animate="shown"
      exit="leave"
      className={`fixed inset-0 z-20 flex flex-col bg-black/82 pl-28 pt-[74px] pb-8 overflow-hidden ${
        hasFriendsDock ? "pr-28" : "pr-10"
      }`}
    >
      <div className="max-w-5xl mx-auto w-full flex flex-col flex-1 min-h-0">
      {/* Header with segmented pill */}
      <div className="flex flex-wrap items-center justify-between gap-4 pb-5 border-b border-white/10">
        <div className="flex flex-wrap items-center gap-6">
          <h2 className="text-lg font-semibold text-white tracking-tight">
            {pick("Paramètres", "Settings", "Ajustes", "Einstellungen")}
          </h2>

          <div
            role="tablist"
            aria-label="Sections des paramètres"
            className="relative inline-grid auto-cols-fr grid-flow-col rounded-full bg-white/[0.06] p-[3px]"
          >
            <span
              aria-hidden="true"
              className="pointer-events-none absolute inset-y-[3px] left-[3px]"
              style={{ width: `calc((100% - 6px) / ${tabs.length})` }}
            >
              <motion.span
                className="block h-full rounded-full bg-white shadow-sm"
                initial={false}
                animate={{ x: `${activeTabIndex * 100}%` }}
                transition={{ duration: 0.45, ease: CALM }}
              />
            </span>
            {tabs.map((t) => {
              const active = t.id === tab;
              return (
                <button
                  key={t.id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setTab(t.id)}
                  className={`relative z-[1] h-8 px-4 rounded-full text-xs font-semibold whitespace-nowrap transition-colors ${
                    active
                      ? "text-zinc-950"
                      : "text-white/60 hover:text-white"
                  }`}
                >
                  {tabLabel(t.id)}
                </button>
              );
            })}
          </div>
        </div>

        <button
          onClick={onClose}
          title="Fermer (Échap)"
          className="w-8 h-8 rounded-full flex items-center justify-center text-white/55 hover:text-white hover:bg-white/10 transition"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* Tab body */}
      <div className="flex-1 overflow-y-auto no-scrollbar pt-6 pr-1">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={tab}
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -6, transition: { duration: 0.15 } }}
            transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
            className="w-full"
          >
            {tab === "saves" && <SaveManagerPanel />}

            {tab === "activity" && (
              <div className="flex flex-col gap-5 pb-6">
                <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl bg-white/[0.05] border border-white/[0.08] p-4">
                  <div>
                    <div className="text-sm font-semibold text-white">
                      {pick("Sauvegarde de l'historique", "Playtime history backup", "Copia del historial", "Spielzeit-Verlauf sichern")}
                    </div>
                    <div className="text-xs text-white/50 mt-1">
                      {pick("Historique local conservé et exportable en CSV.", "History stays on this device and can be exported to CSV.", "El historial se conserva localmente y se puede exportar a CSV.", "Verlauf bleibt lokal und kann als CSV exportiert werden.")}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={async () => {
                      try {
                        const path = await save({
                          defaultPath: "game-launcher-playtime-history.csv",
                          filters: [{ name: "CSV", extensions: ["csv"] }],
                        });
                        if (path) await api.exportPlaytimeCsv(path);
                      } catch (error) {
                        dlog("Playtime CSV export failed", String(error));
                      }
                    }}
                    className="inline-flex items-center gap-2 rounded-full bg-white px-4 py-2 text-xs font-semibold text-zinc-950 hover:bg-zinc-200 transition"
                  >
                    <RefreshCw className="h-3.5 w-3.5" />
                    {pick("Exporter CSV", "Export CSV", "Exportar CSV", "CSV exportieren")}
                  </button>
                </div>
                <div className="flex flex-wrap items-center gap-2 rounded-2xl bg-white/[0.05] border border-white/[0.08] p-3">
                  <span className="text-xs font-semibold text-white/55 mr-1">Appareil</span>
                  <button type="button" aria-pressed={selectedDeviceId === "all"} onClick={() => setSelectedDeviceId("all")} className={`rounded-full px-3.5 py-2 text-xs font-semibold transition ${selectedDeviceId === "all" ? "bg-white text-zinc-950" : "bg-white/[0.06] text-white/65 hover:text-white"}`}>Tous les appareils</button>
                  {(analytics.device_analytics ?? []).map((device) => {
                    const isCurrentDevice = device.device_id === analytics.current_device_id;
                    const isSelected = selectedDeviceId === device.device_id;
                    return (
                      <button
                        key={device.device_id}
                        type="button"
                        aria-pressed={isSelected}
                        onClick={() => setSelectedDeviceId(device.device_id)}
                        className={`inline-flex items-center gap-2 rounded-full px-3.5 py-2 text-xs font-semibold transition ${isSelected ? "bg-white text-zinc-950" : "bg-white/[0.06] text-white/65 hover:text-white"}`}
                      >
                        <span>{device.device_name}</span>
                        {isCurrentDevice && (
                          <span className={`rounded-full px-2 py-0.5 text-[9px] font-bold uppercase tracking-wide ${isSelected ? "bg-zinc-950/10 text-zinc-700" : "bg-emerald-400/15 text-emerald-300"}`}>
                            {pick("Cet appareil", "This device", "Este dispositivo", "Dieses Gerät")}
                          </span>
                        )}
                      </button>
                    );
                  })}
                  {(!analytics.device_analytics || analytics.device_analytics.length === 0) && (
                    <span className="text-xs text-white/35">Les appareils apparaîtront après l'enregistrement de nouvelles sessions.</span>
                  )}
                </div>
                <p className="px-1 text-[11px] leading-relaxed text-white/35">
                  {pick(
                    "Les compteurs Steam et sessions du PC courant sont lus localement. Les autres appareils sont récupérés depuis le cloud.",
                    "Steam counters and sessions for this PC are read locally. Other devices are pulled from the cloud.",
                    "Los contadores de Steam y las sesiones de este PC se leen localmente. Los demás dispositivos se obtienen de la nube.",
                    "Steam-Zähler und Sitzungen dieses PCs werden lokal gelesen. Andere Geräte werden aus der Cloud geladen."
                  )}
                </p>
                {/* 4 Editorial Mini-Chart KPI Cards (Frosted Glass + Interactive) */}
                <ActivityKpiGrid
                  games={activityGames}
                  localGames={games}
                  gameDailyMinutes={activityAnalytics.game_daily_minutes}
                  dailyTotals={activityAnalytics.daily_totals}
                  gameLifetimeMinutes={activityAnalytics.game_lifetime_minutes ?? {}}
                  dailySessionCounts={activityAnalytics.daily_session_counts ?? {}}
                  palette={settings.accent_palette ?? "mono"}
                />

                {/* Streamlined Single-Period Interactive Per-Game Chart */}
                <div ref={perGameChartRef}>
                  <PerGameInteractiveChart
                    games={activityGames}
                    gameDailyMinutes={activityAnalytics.game_daily_minutes}
                    gameLifetimeMinutes={activityAnalytics.game_lifetime_minutes ?? {}}
                    palette={settings.accent_palette ?? "mono"}
                  />
                </div>

                {/* Monthly Wrapped Recap Card */}
                <MonthlyWrappedCard
                  games={activityGames}
                  analytics={activityAnalytics}
                  palette={settings.accent_palette ?? "mono"}
                />

                {/* 52-week Real Minutes Heatmap */}
                <div className="rounded-2xl bg-white/[0.05] backdrop-blur-xl border border-white/[0.08] p-5">
                  <ActivityHeatmap
                    dailyMinutes={activityAnalytics.daily_totals}
                    palette={settings.accent_palette ?? "mono"}
                  />
                </div>

                {/* 180-deg Tick-Mark Activity Performance Gauge (moved below calendar) */}
                <ActivityPerformanceGauge
                  games={activityGames}
                  dailyTotals={activityAnalytics.daily_totals}
                  gameDailyMinutes={activityAnalytics.game_daily_minutes}
                  palette={settings.accent_palette ?? "mono"}
                  onSeeDetails={() =>
                    perGameChartRef.current?.scrollIntoView({ behavior: "smooth" })
                  }
                />

                {/* 4x7 Real Hourly Heatmap + Storage Donut with Game Icons */}
                <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
                  <div className="lg:col-span-7">
                    <PlaytimeByHourHeatmap
                      hourlyMatrix={activityAnalytics.hourly_matrix}
                      palette={settings.accent_palette ?? "mono"}
                    />
                  </div>
                  <div className="lg:col-span-5">
                    <StorageBreakdownDonut
                      games={games}
                      palette={settings.accent_palette ?? "mono"}
                      freeSpaceBytes={storageOverview?.disks.reduce((total, disk) => total + disk.available_bytes, 0) ?? 0}
                    />
                  </div>
                </div>


                <section className="relative overflow-hidden rounded-3xl border border-white/[0.08] bg-gradient-to-br from-white/[0.075] via-white/[0.035] to-transparent p-6 sm:p-7">
                  <div className="pointer-events-none absolute -right-20 -top-24 h-64 w-64 rounded-full bg-white/[0.035] blur-3xl" />
                  <div className="relative flex flex-wrap items-start justify-between gap-4 mb-6">
                    <div>
                      <h3 className="text-base font-semibold tracking-tight text-white">{pick("Espace disque de cet ordinateur", "Disk space on this computer")}</h3>
                      <p className="mt-1 text-sm text-white/45">{pick("Jeux installés, autres fichiers et espace encore disponible.", "Installed games, other files and remaining free space.")}</p>
                    </div>
                    <button type="button" disabled={storageLoading} onClick={() => {
                      setStorageLoading(true); setStorageError(null);
                      void api.getStorageOverview().then(setStorageOverview).catch((error) => setStorageError(String(error))).finally(() => setStorageLoading(false));
                    }} className="inline-flex items-center gap-2 rounded-full border border-white/10 bg-white/[0.07] px-4 py-2.5 text-xs font-semibold text-white/80 transition hover:bg-white/[0.12] disabled:opacity-50">
                      <RefreshCw className={`h-3.5 w-3.5 ${storageLoading ? "animate-spin" : ""}`} /> {pick("Actualiser", "Refresh")}
                    </button>
                  </div>
                  {storageError && <p role="alert" className="relative mb-4 text-xs text-red-300">{storageError}</p>}
                  {!storageOverview && storageLoading && <p className="relative py-8 text-sm text-white/45">{pick("Analyse des disques…", "Scanning disks…")}</p>}
                  {storageOverview && <div className="relative flex flex-col gap-5">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="mr-1 text-xs text-white/45">{pick("Afficher les disques", "Show drives")} :</span>
                      {storageOverview.disks.map((disk) => {
                        const active = selectedStorageDisks === null || selectedStorageDisks.includes(disk.mount_point);
                        return <button key={disk.mount_point} type="button" aria-pressed={active} onClick={() => setSelectedStorageDisks((current) => {
                          const all = storageOverview.disks.map((item) => item.mount_point);
                          const selected = current === null ? all : current;
                          const next = selected.includes(disk.mount_point)
                            ? selected.filter((mount) => mount !== disk.mount_point)
                            : [...selected, disk.mount_point];
                          return next.length === all.length ? null : next;
                        })} className={"rounded-full border px-3 py-1.5 text-xs transition " + (active ? "border-white/30 bg-white/[0.12] text-white" : "border-white/[0.08] bg-black/10 text-white/40 hover:text-white/70")}>
                          {active ? "✓ " : ""}{disk.name || disk.mount_point}
                        </button>;
                      })}
                      {selectedStorageDisks !== null && <button type="button" onClick={() => setSelectedStorageDisks(null)} className="rounded-full px-2 py-1.5 text-xs text-white/45 hover:text-white">{pick("Tout afficher", "Show all")}</button>}
                    </div>
                    {selectedStorageDisks !== null && selectedStorageDisks.length === 0 && <p className="rounded-xl border border-white/[0.07] bg-black/[0.12] px-4 py-5 text-xs text-white/45">{pick("Aucun disque sélectionné.", "No drives selected.")}</p>}
                    {storageOverview.disks.filter((disk) => selectedStorageDisks === null || selectedStorageDisks.includes(disk.mount_point)).map((disk) => {
                      const usedPct = disk.total_bytes > 0 ? Math.min(100, disk.used_bytes / disk.total_bytes * 100) : 0;
                      const gamePct = disk.total_bytes > 0 ? Math.min(usedPct, disk.games_bytes / disk.total_bytes * 100) : 0;
                      const otherPct = disk.total_bytes > 0 ? Math.min(Math.max(0, usedPct - gamePct), 100 - gamePct) : 0;
                      return <div key={disk.mount_point} className="rounded-2xl border border-white/[0.07] bg-black/[0.16] p-4 sm:p-5">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div className="min-w-0">
                            <div className="text-sm font-semibold text-white truncate">{disk.name || disk.mount_point}</div>
                            <div className="mt-1 text-[11px] text-white/40 truncate">{disk.mount_point} · {disk.file_system}</div>
                          </div>
                          <div className="text-xs text-white/55 tabular-nums">{formatSize(disk.total_bytes)} {pick("au total", "total")}</div>
                        </div>
                        <div className="mt-5 flex flex-col sm:flex-row items-center gap-5 sm:gap-8">
                          <div className="relative h-36 w-36 shrink-0 rounded-full" style={{ background: `conic-gradient(#ffffff 0% ${gamePct}%, rgba(255,255,255,0.48) ${gamePct}% ${gamePct + otherPct}%, rgba(255,255,255,0.10) ${gamePct + otherPct}% 100%)` }}>
                            <div className="absolute inset-[18px] flex flex-col items-center justify-center rounded-full bg-[#24231f] text-center">
                              <span className="text-2xl font-semibold tracking-tight text-white tabular-nums">{Math.round(usedPct)}%</span>
                              <span className="mt-0.5 text-[10px] text-white/45">{pick("utilisé", "used")}</span>
                            </div>
                          </div>
                          <div className="grid flex-1 grid-cols-1 sm:grid-cols-2 gap-x-8 gap-y-4 w-full">
                            <div className="flex items-center gap-3">
                              <span className="h-2.5 w-2.5 shrink-0 rounded-full bg-white" />
                              <div className="min-w-0 flex-1"><div className="text-xs text-white/55">{pick("Jeux détectés", "Detected games")}</div><div className="mt-0.5 text-sm font-semibold text-white tabular-nums">{formatSize(disk.games_bytes)}</div></div>
                            </div>
                            <div className="flex items-center gap-3">
                              <span className="h-2.5 w-2.5 shrink-0 rounded-full bg-white/50" />
                              <div className="min-w-0 flex-1"><div className="text-xs text-white/55">{pick("Autres fichiers", "Other files")}</div><div className="mt-0.5 text-sm font-semibold text-white tabular-nums">{formatSize(disk.other_bytes)}</div></div>
                            </div>
                            <div className="flex items-center gap-3">
                              <span className="h-2.5 w-2.5 shrink-0 rounded-full bg-white/15" />
                              <div className="min-w-0 flex-1"><div className="text-xs text-white/55">{pick("Espace libre", "Free space")}</div><div className="mt-0.5 text-sm font-semibold text-white tabular-nums">{formatSize(disk.available_bytes)}</div></div>
                            </div>
                            <div className="flex items-center gap-3">
                              <span className="h-2.5 w-2.5 shrink-0 rounded-full bg-white/25" />
                              <div className="min-w-0 flex-1"><div className="text-xs text-white/55">{pick("Espace utilisé", "Used space")}</div><div className="mt-0.5 text-sm font-semibold text-white tabular-nums">{formatSize(disk.used_bytes)}</div></div>
                            </div>
                          </div>
                        </div>
                      </div>;
                    })}
                    <div className="rounded-2xl border border-white/[0.07] bg-black/[0.12] p-4 sm:p-5">
                      <div className="mb-4">
                        <h4 className="text-sm font-semibold text-white">{pick("Jeux installés sur cet ordinateur", "Games installed on this computer")}</h4>
                        <p className="mt-1 text-xs text-white/40">{pick("Chaque jeu détecté et sa taille sur le disque.", "Every detected game and its disk size.")}</p>
                      </div>
                      {games.filter((game) => game.size_on_disk > 0).length === 0 ? (
                        <p className="py-4 text-xs text-white/40">{pick("Aucune taille de jeu détectée pour le moment.", "No game sizes detected yet.")}</p>
                      ) : (
                        <div className="grid grid-cols-1 md:grid-cols-2 gap-x-6 gap-y-1">
                          {[...games].filter((game) => {
                            if (game.size_on_disk <= 0) return false;
                            if (selectedStorageDisks === null) return true;
                            const rawPath = game.install_dir || game.exe_path?.replace(/[\\/][^\\/]+$/, "") || "";
                            const normalized = rawPath.replace(/\\/g, "/").replace(/\/$/, "").toLowerCase();
                            return storageOverview.disks.some((disk) => {
                              if (!selectedStorageDisks.includes(disk.mount_point)) return false;
                              const mount = disk.mount_point.replace(/\\/g, "/").replace(/\/$/, "").toLowerCase();
                              return normalized === mount || normalized.startsWith(mount + "/");
                            });
                          }).sort((a, b) => b.size_on_disk - a.size_on_disk).map((game) => {
                            const imageUrl = resolveImageSrc(game.icon_url || game.cover_url || game.hero_url);
                            return <div key={game.id} className="flex min-w-0 items-center gap-3 rounded-xl px-2 py-2 transition hover:bg-white/[0.04]">
                              {imageUrl ? (
                                <img src={imageUrl} alt="" className="h-10 w-10 shrink-0 rounded-lg object-cover bg-white/[0.06]" />
                              ) : (
                                <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-white/[0.07]"><Gamepad2 className="h-5 w-5 text-white/45" /></div>
                              )}
                              <span className="min-w-0 flex-1 truncate text-sm text-white/80">{game.name}</span>
                              <span className="shrink-0 text-xs font-semibold tabular-nums text-white">{formatSize(game.size_on_disk)}</span>
                            </div>;
                          })}
                        </div>
                      )}
                    </div>
                    <div className="flex flex-wrap items-center justify-between gap-2 px-1 text-xs text-white/45">
                      <span>{pick("Total des jeux sur les disques affichés", "Games total on displayed drives")}</span>
                      <span className="font-semibold text-white/80 tabular-nums">{formatSize(storageOverview.disks.filter((disk) => selectedStorageDisks === null || selectedStorageDisks.includes(disk.mount_point)).reduce((total, disk) => total + disk.games_bytes, 0))}</span>
                    </div>
                    <p className="text-[11px] leading-relaxed text-white/35">{pick("« Autres fichiers » est une estimation : espace utilisé moins les dossiers de jeux détectés.", "“Other files” is an estimate: used space minus detected game folders.")}</p>
                  </div>}
                </section>

                {/* Real Timestamped Sessions Timeline */}
                <RecentSessionsList
                  sessions={activityAnalytics.recent_sessions}
                  games={activityGames}
                />
              </div>
            )}

            {tab === "account" && (
              <div className="flex flex-col gap-5 pb-6">
                <div className="rounded-2xl bg-white/[0.05] border border-white/[0.08] p-5 flex flex-col gap-4">
                  <div>
                    <div className="text-sm font-semibold text-white">Compte Game Launcher & synchronisation</div>
                    <div className="text-xs text-white/50 mt-1">Configurez le serveur qui accueillera votre compte et l'historique partagé entre vos appareils. Le mode local continue de fonctionner sans Internet.</div>
                  </div>
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                    <button type="button" onClick={() => setSyncMode("local")} className={`rounded-xl border p-3 text-left transition ${syncMode === "local" ? "border-white/60 bg-white/10" : "border-white/10 bg-black/10"}`}>
                      <div className="text-sm font-semibold text-white">Local uniquement</div>
                      <div className="text-xs text-white/45 mt-1">Aucun compte distant ni synchronisation.</div>
                    </button>
                    <button type="button" onClick={() => setSyncMode("custom")} className={`rounded-xl border p-3 text-left transition ${syncMode === "custom" ? "border-white/60 bg-white/10" : "border-white/10 bg-black/10"}`}>
                      <div className="text-sm font-semibold text-white">Mon serveur Supabase</div>
                      <div className="text-xs text-white/45 mt-1">Votre projet hébergé ou auto-hébergé.</div>
                    </button>
                  </div>
                  {syncMode === "custom" && (
                    <div className="flex flex-col gap-3">
                      <label className="text-xs text-white/65 flex flex-col gap-1">URL du projet Supabase
                        <input value={supabaseUrl} onChange={(e) => setSupabaseUrl(e.target.value)} placeholder="https://xxxx.supabase.co" className="h-10 rounded-xl bg-black/20 border border-white/10 px-3 text-sm text-white outline-none focus:border-white/40" />
                      </label>
                      <label className="text-xs text-white/65 flex flex-col gap-1">Clé publique (publishable / anon)
                        <input value={supabaseKey} onChange={(e) => setSupabaseKey(e.target.value)} placeholder="sb_publishable_..." autoComplete="off" className="h-10 rounded-xl bg-black/20 border border-white/10 px-3 text-sm text-white outline-none focus:border-white/40" />
                      </label>
                    </div>
                  )}
                  <label className="text-xs text-white/65 flex flex-col gap-1">Nom de cet appareil
                    <input value={deviceName} onChange={(e) => setDeviceName(e.target.value)} maxLength={80} placeholder="PC principal" className="h-10 rounded-xl bg-black/20 border border-white/10 px-3 text-sm text-white outline-none focus:border-white/40" />
                  </label>
                  {syncMode === "custom" && (
                    <div className="rounded-xl border border-white/10 bg-black/20 p-4 flex flex-col gap-3">
                      <div>
                        <div className="text-sm font-semibold text-white">Compte Game Launcher</div>
                        <div className="text-xs text-white/45 mt-1">Utilisez le même compte sur chacun de vos PC. L'inscription peut nécessiter une confirmation par e-mail selon les réglages Supabase.</div>
                      </div>
                      {authStatus.authenticated ? (
                        <div className="flex flex-wrap items-center justify-between gap-3">
                          <div className="text-xs text-emerald-300">Connecté : {authStatus.email ?? "Compte Game Launcher"}</div>
                          <button type="button" disabled={authBusy} onClick={async () => { setAuthBusy(true); setAuthNotice(null); try { await api.gameLauncherSignOut(); setAuthStatus({ authenticated: false, email: null, user_id: null }); setAuthNotice("Déconnexion effectuée."); } catch (e) { setAuthNotice(String(e)); } finally { setAuthBusy(false); } }} className="rounded-full bg-white/10 hover:bg-white/15 px-4 py-2 text-xs font-semibold text-white disabled:opacity-50">Se déconnecter</button>
                        </div>
                      ) : (
                        <>
                          <label className="text-xs text-white/65 flex flex-col gap-1">Adresse e-mail
                            <input type="email" value={authEmail} onChange={(e) => setAuthEmail(e.target.value)} autoComplete="email" placeholder="vous@exemple.com" className="h-10 rounded-xl bg-black/30 border border-white/10 px-3 text-sm text-white outline-none focus:border-white/40" />
                          </label>
                          <label className="text-xs text-white/65 flex flex-col gap-1">Mot de passe (8 caractères minimum)
                            <input type="password" value={authPassword} onChange={(e) => setAuthPassword(e.target.value)} autoComplete="current-password" minLength={8} maxLength={128} className="h-10 rounded-xl bg-black/30 border border-white/10 px-3 text-sm text-white outline-none focus:border-white/40" />
                          </label>
                          <div className="flex flex-wrap gap-2">
                            <button type="button" disabled={authBusy || !authEmail.trim() || authPassword.length < 8} onClick={async () => { setAuthBusy(true); setAuthNotice(null); try { const msg = await api.gameLauncherSignUp(authEmail, authPassword); const status = await api.gameLauncherAuthStatus(); setAuthStatus(status); setAuthNotice(msg); setAuthPassword(""); } catch (e) { setAuthNotice(String(e)); } finally { setAuthBusy(false); } }} className="rounded-full bg-white px-4 py-2 text-xs font-semibold text-zinc-950 disabled:opacity-50">{authBusy ? "Patientez…" : "Créer un compte"}</button>
                            <button type="button" disabled={authBusy || !authEmail.trim() || authPassword.length < 8} onClick={async () => { setAuthBusy(true); setAuthNotice(null); try { const status = await api.gameLauncherSignIn(authEmail, authPassword); setAuthStatus(status); setAuthNotice("Connexion au compte réussie."); setAuthPassword(""); } catch (e) { setAuthNotice(String(e)); } finally { setAuthBusy(false); } }} className="rounded-full bg-white/10 hover:bg-white/15 px-4 py-2 text-xs font-semibold text-white disabled:opacity-50">Se connecter</button>
                            <button type="button" disabled={authBusy || !authEmail.trim()} onClick={async () => { setAuthBusy(true); setAuthNotice(null); try { const msg = await api.gameLauncherResendConfirmation(authEmail); setAuthNotice(msg); } catch (e) { setAuthNotice(String(e)); } finally { setAuthBusy(false); } }} className="rounded-full bg-white/5 hover:bg-white/10 px-4 py-2 text-xs font-semibold text-white/75 disabled:opacity-50">Renvoyer l'e-mail</button>
                          </div>
                        </>
                      )}
                      {authStatus.authenticated && (
                        <div className="flex flex-col gap-2">
                          <button type="button" disabled={cloudSyncBusy} onClick={async () => { setCloudSyncBusy(true); setCloudSyncNotice(null); try { const msg = await api.gameLauncherSyncNow(); setCloudSyncNotice(msg); } catch (e) { setCloudSyncNotice(String(e)); } finally { setCloudSyncBusy(false); } }} className="self-start rounded-full bg-white px-4 py-2 text-xs font-semibold text-zinc-950 disabled:opacity-50">{cloudSyncBusy ? "Synchronisation…" : "Synchroniser maintenant"}</button>
                          {cloudSyncNotice && <div role="status" className="rounded-xl bg-white/[0.07] px-3 py-2 text-xs text-white/75">{cloudSyncNotice}</div>}
                        </div>
                      )}
                      <div className="mt-4 border-t border-white/10 pt-4 flex flex-col gap-3">
<div><div className="text-xs font-semibold text-white">Réinitialisation des données</div><p className="mt-1 text-[11px] leading-relaxed text-white/45">Les actions sont indépendantes. Le reset cloud concerne tous les appareils de ce compte.</p></div>
<div className="flex flex-wrap gap-2">
<button type="button" disabled={resetLocalBusy || resetCloudBusy} onClick={async () => { if (!window.confirm("Effacer les sessions et statistiques locales de cet appareil ? Les données cloud ne seront pas touchées.")) return; setResetLocalBusy(true); setResetNotice(null); try { setResetNotice(await api.resetLocalPlaytimeData()); } catch(e) { setResetNotice(String(e)); } finally { setResetLocalBusy(false); } }} className="rounded-full border border-red-400/30 bg-red-500/10 hover:bg-red-500/20 px-4 py-2 text-xs font-semibold text-red-200 disabled:opacity-50">{resetLocalBusy ? "Réinitialisation…" : "Réinitialiser les données locales"}</button>
<button type="button" disabled={!authStatus.authenticated || resetLocalBusy || resetCloudBusy} onClick={async () => { if (!window.confirm("ATTENTION : supprimer définitivement toutes les sessions et tous les appareils synchronisés de ce compte, sur Windows, macOS et les autres appareils ? Action irréversible.")) return; setResetCloudBusy(true); setResetNotice(null); try { setResetNotice(await api.resetCloudPlaytimeData()); } catch(e) { setResetNotice(String(e)); } finally { setResetCloudBusy(false); } }} className="rounded-full border border-red-400/30 bg-red-500/10 hover:bg-red-500/20 px-4 py-2 text-xs font-semibold text-red-200 disabled:opacity-50">{resetCloudBusy ? "Suppression…" : "Réinitialiser les données cloud"}</button>
</div>{resetNotice && <div role="status" className="rounded-xl bg-white/[0.07] px-3 py-2 text-xs text-white/75">{resetNotice}</div>}</div>{authNotice && <div role="status" className="rounded-xl bg-white/[0.07] px-3 py-2 text-xs text-white/75">{authNotice}</div>}
                      <p className="text-[11px] leading-relaxed text-white/40">La session est conservée dans le coffre sécurisé du système et renouvelée automatiquement. Les appareils et l’historique de jeu se synchronisent toutes les 30 secondes.</p>
                    </div>
                  )}
                  {syncNotice && <div role="status" className="rounded-xl bg-white/[0.07] px-3 py-2 text-xs text-white/75">{syncNotice}</div>}
                  <div className="flex flex-wrap gap-2">
                    {syncMode === "custom" && <button type="button" disabled={syncBusy} onClick={async () => { setSyncBusy(true); setSyncNotice(null); try { const msg = await api.testSupabaseConnection(supabaseUrl, supabaseKey); setSyncNotice(msg); } catch (e) { setSyncNotice(String(e)); } finally { setSyncBusy(false); } }} className="rounded-full bg-white/10 hover:bg-white/15 px-4 py-2 text-xs font-semibold text-white disabled:opacity-50">{syncBusy ? "Test en cours…" : "Tester la connexion"}</button>}
                    <button type="button" disabled={syncBusy} onClick={async () => { setSyncBusy(true); setSyncNotice(null); try { await api.updateCloudSyncSettings({ sync_mode: syncMode, supabase_url: supabaseUrl, supabase_anon_key: supabaseKey, device_name: deviceName }); setSyncNotice("Configuration enregistrée."); } catch (e) { setSyncNotice(String(e)); } finally { setSyncBusy(false); } }} className="rounded-full bg-white px-4 py-2 text-xs font-semibold text-zinc-950 hover:bg-zinc-200 disabled:opacity-50">Enregistrer la configuration</button>
                  </div>
                  <p className="text-[11px] leading-relaxed text-white/40">La clé publique Supabase n'est pas un secret administrateur. N'utilisez jamais une clé service_role ici. Cette étape configure et teste le serveur ; la connexion au compte et la synchronisation automatique seront activées par l'intégration suivante.</p>
                </div>
              </div>
            )}

            {tab === "captures" && (
              <div className="flex flex-col gap-5 pb-6">
                {captureError && (
                  <div className="rounded-xl bg-white/10 px-4 py-2.5 text-xs text-amber-300">
                    {captureError}
                  </div>
                )}
                {platform?.os === "macos" && !platform.ffmpeg && (
                  <div role="alert" className="rounded-xl border border-amber-400/20 bg-amber-400/[0.08] px-4 py-3 flex flex-col gap-2 text-xs leading-relaxed text-amber-200">
                    <div>
                      {pick(
                        "FFmpeg est requis pour le Replay et l'export des clips sur macOS.",
                        "FFmpeg is required for Replay and clip export on macOS.",
                        "FFmpeg es necesario para Replay y exportar clips en macOS.",
                        "FFmpeg wird für Replay und Clip-Export unter macOS benötigt."
                      )}
                    </div>
                    <code className="w-fit rounded bg-black/30 px-2.5 py-1.5 text-white">brew install ffmpeg</code>
                  </div>
                )}
                {platform?.os === "windows" && !platform.ffmpeg && !ffmpegInstalled && (
                  <div role="alert" className="rounded-xl border border-amber-400/20 bg-amber-400/[0.08] px-4 py-3 flex flex-col gap-3 text-xs leading-relaxed text-amber-200">
                    <div>
                      {pick(
                        "FFmpeg n’est pas détecté dans le PATH Windows. Installez-le automatiquement pour activer Replay, les clips et l’export vidéo.",
                        "FFmpeg was not found in the Windows PATH. Install it automatically to enable Replay, clips and video export.",
                        "FFmpeg no se detecta en PATH de Windows. Instálalo automáticamente para activar Replay, clips y exportación de vídeo.",
                        "FFmpeg wurde im Windows-PATH nicht gefunden. Installieren Sie es automatisch, um Replay, Clips und Videoexport zu aktivieren."
                      )}
                    </div>
                    <button
                      type="button"
                      disabled={installingFfmpeg}
                      onClick={async () => {
                        setInstallingFfmpeg(true);
                        setFfmpegInstallNotice(null);
                        try {
                          const installedPath = await api.installFfmpeg();
                          setFfmpegInstalled(true);
                          setFfmpegInstallNotice({
                            kind: "success",
                            message: pick(
                              `FFmpeg installé et ajouté au PATH utilisateur : ${installedPath}. Replay et clips sont prêts.`,
                              `FFmpeg installed and added to your user PATH: ${installedPath}. Replay and clips are ready.`,
                              `FFmpeg instalado y añadido al PATH de usuario: ${installedPath}. Replay y clips están listos.`,
                              `FFmpeg installiert und zum Benutzer-PATH hinzugefügt: ${installedPath}. Replay und Clips sind bereit.`
                            ),
                          });
                        } catch (error) {
                          setFfmpegInstallNotice({
                            kind: "error",
                            message: String(error),
                          });
                        } finally {
                          setInstallingFfmpeg(false);
                        }
                      }}
                      className="inline-flex w-fit items-center gap-2 rounded-full bg-white px-4 py-2.5 text-xs font-semibold text-zinc-950 transition hover:bg-zinc-200 disabled:opacity-50"
                    >
                      {installingFfmpeg ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <CheckCircle2 className="h-3.5 w-3.5" />}
                      {installingFfmpeg
                        ? pick("Téléchargement et installation…", "Downloading and installing…", "Descargando e instalando…", "Wird heruntergeladen und installiert…")
                        : pick("Installer FFmpeg automatiquement", "Install FFmpeg automatically", "Instalar FFmpeg automáticamente", "FFmpeg automatisch installieren")}
                    </button>
                  </div>
                )}
                {ffmpegInstallNotice && (
                  <div role={ffmpegInstallNotice.kind === "error" ? "alert" : "status"} className={`rounded-xl border px-4 py-3 text-xs leading-relaxed ${ffmpegInstallNotice.kind === "success" ? "border-emerald-400/20 bg-emerald-400/[0.08] text-emerald-200" : "border-rose-400/20 bg-rose-400/[0.08] text-rose-200"}`}>
                    {ffmpegInstallNotice.message}
                  </div>
                )}

                <div className="rounded-2xl bg-white/[0.05] p-5 flex items-center justify-between gap-4">
                  <div>
                    <div className="text-sm font-semibold text-white">
                      {pick("Activer les captures", "Enable captures", "Activar capturas", "Aufnahmen aktivieren")}
                    </div>
                    <div className="text-xs text-white/50 mt-0.5">
                      {pick(
                        "Désactive entièrement le Replay, les clips, les screenshots, les captures automatiques et leurs raccourcis.",
                        "Completely disables Replay, clips, screenshots, automatic captures and their hotkeys.",
                        "Desactiva Replay, clips, capturas de pantalla, capturas automáticas y sus atajos.",
                        "Deaktiviert Replay, Clips, Screenshots, automatische Aufnahmen und Tastenkürzel."
                      )}
                    </div>
                  </div>
                  <CorbelSwitch
                    on={settings.capture.enabled ?? true}
                    label={pick("Captures activées", "Captures enabled", "Capturas activadas", "Aufnahmen aktiviert")}
                    onChange={(v) => void applyCapturePatch({ enabled: v })}
                  />
                </div>

                {/* Global Hotkeys */}
                <div className={`rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5 ${settings.capture.enabled === false ? "opacity-45 pointer-events-none" : ""}`}>
                  <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                    {pick(
                      "Raccourcis globaux (actifs en jeu)",
                      "Global hotkeys (active in-game)",
                      "Atajos globales (activos en juego)",
                      "Globale Kürzel (im Spiel aktiv)"
                    )}
                  </div>

                  <HotkeyRecorder
                    label={pick(
                      "Sauvegarder le clip Replay",
                      "Save Replay clip",
                      "Guardar clip de repetición",
                      "Replay-Clip speichern"
                    )}
                    description={pick(
                      "Enregistre les dernières secondes sans quitter votre jeu",
                      "Saves the last seconds without leaving your game",
                      "Guarda los últimos segundos sin salir del juego",
                      "Speichert die letzten Sekunden ohne das Spiel zu verlassen"
                    )}
                    value={settings.capture.clip_hotkey}
                    onChange={(v) => void applyCapturePatch({ clip_hotkey: v })}
                  />

                  <div className="border-t border-white/10 pt-5">
                    <HotkeyRecorder
                      label={pick(
                        "Prendre un screenshot",
                        "Take screenshot",
                        "Tomar captura de pantalla",
                        "Screenshot aufnehmen"
                      )}
                      description={pick(
                        "Capture instantanément tout l'écran en PNG",
                        "Instantly captures the full screen as PNG",
                        "Captura instantáneamente toda la pantalla en PNG",
                        "Nimmt sofort den gesamten Bildschirm als PNG auf"
                      )}
                      value={settings.capture.screenshot_hotkey}
                      onChange={(v) =>
                        void applyCapturePatch({ screenshot_hotkey: v })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-5">
                    <HotkeyRecorder
                      label={pick(
                        "Poser un marqueur sur la timeline",
                        "Place timeline bookmark",
                        "Colocar marcador en la línea de tiempo",
                        "Markierung auf Timeline setzen"
                      )}
                      description={pick(
                        "Ajoute un repère cliquable sur le lecteur (comme Segra)",
                        "Adds a clickable marker on the player (like Segra)",
                        "Añade un marcador clicable en el reproductor (como Segra)",
                        "Fügt eine klickbare Markierung im Player hinzu (wie Segra)"
                      )}
                      value={settings.capture.bookmark_hotkey ?? "F10"}
                      onChange={(v) =>
                        void applyCapturePatch({ bookmark_hotkey: v })
                      }
                    />
                  </div>
                </div>

                {/* On-Screen In-Game Overlay */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
                  <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                    {pick(
                      "Overlay à l'écran en jeu",
                      "In-game screen overlay",
                      "Overlay en pantalla en juego",
                      "In-Game-Bildschirm-Overlay"
                    )}
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Afficher l'overlay lors d'un clip / auto-clip",
                          "Show overlay on clip / auto-clip",
                          "Mostrar overlay en clip / auto-clip",
                          "Overlay bei Clip / Auto-Clip anzeigen"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Affiche une notification transparente non-cliquable par-dessus vos jeux",
                          "Shows a click-through transparent notification over your games",
                          "Muestra una notificación transparente no clicable sobre tus juegos",
                          "Zeigt eine transparente, nicht anklickbare Benachrichtigung über Spielen"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.capture.overlay_enabled ?? true}
                      label={pick(
                        "Afficher l'overlay",
                        "Show overlay",
                        "Mostrar overlay",
                        "Overlay anzeigen"
                      )}
                      onChange={(v) =>
                        void applyCapturePatch({ overlay_enabled: v })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Position de l'overlay",
                          "Overlay position",
                          "Posición del overlay",
                          "Overlay-Position"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Coin de l'écran où apparaît la notification",
                          "Screen corner where the notification appears",
                          "Esquina de la pantalla donde aparece la notificación",
                          "Bildschirmecke, in der die Benachrichtigung erscheint"
                        )}
                      </div>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                      <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                        {(
                          [
                            ["top-right", pick("Haut-Droite", "Top-Right", "Arr.-Der.", "Oben-Rechts")],
                            ["top-left", pick("Haut-Gauche", "Top-Left", "Arr.-Izq.", "Oben-Links")],
                            ["bottom-right", pick("Bas-Droite", "Bottom-Right", "Abj.-Der.", "Unten-Rechts")],
                            ["bottom-left", pick("Bas-Gauche", "Bottom-Left", "Abj.-Izq.", "Unten-Links")],
                          ] as [OverlayPosition, string][]
                        ).map(([pos, label]) => {
                          const on =
                            (settings.capture.overlay_position ?? "top-right") === pos;
                          return (
                            <button
                              key={pos}
                              type="button"
                              onClick={() =>
                                void applyCapturePatch({ overlay_position: pos })
                              }
                              className={`px-3 h-7 rounded-full text-xs font-semibold transition ${
                                on
                                  ? "bg-white text-zinc-950"
                                  : "text-white/65 hover:text-white"
                              }`}
                            >
                              {label}
                            </button>
                          );
                        })}
                      </div>

                      <button
                        type="button"
                        onClick={() => void api.testOverlayNotification()}
                        className="px-3.5 h-7 rounded-full bg-white/[0.1] hover:bg-white/[0.18] text-xs font-semibold text-white transition"
                      >
                        {pick("Tester", "Test", "Probar", "Testen")}
                      </button>
                    </div>
                  </div>
                </div>

                {/* Video Quality & Buffer Parameters */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
                  <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                    {pick(
                      "Qualité & Buffer vidéo",
                      "Video Quality & Buffer",
                      "Calidad y Búfer de vídeo",
                      "Videoqualität & Puffer"
                    )}
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick("Durée du Replay", "Replay duration", "Duración de repetición", "Replay-Dauer")}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Fenêtre enregistrée en continu",
                          "Continuously recorded window",
                          "Ventana grabada continuamente",
                          "Kontinuierlich aufgezeichnetes Fenster"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {[15, 30, 60, 120].map((sec) => {
                        const on = settings.capture.replay_duration === sec;
                        return (
                          <button
                            key={sec}
                            type="button"
                            onClick={() =>
                              void applyCapturePatch({ replay_duration: sec })
                            }
                            className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {sec}s
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick("Fréquence d'images", "Frame rate", "Tasa de fotogramas", "Bildrate")}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "60 FPS recommandé avec NVENC / QSV",
                          "60 FPS recommended with NVENC / QSV",
                          "60 FPS recomendados con NVENC / QSV",
                          "60 FPS empfohlen mit NVENC / QSV"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {[30, 60, 120].map((fps) => {
                        const on = settings.capture.fps === fps;
                        return (
                          <button
                            key={fps}
                            type="button"
                            onClick={() => void applyCapturePatch({ fps })}
                            className={`px-4 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {fps} FPS
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Codec vidéo matériel",
                          "Hardware video codec",
                          "Códec de vídeo por hardware",
                          "Hardware-Videocodec"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "HEVC / AV1 (NVENC RTX 40) pour des clips ultra nets et légers",
                          "HEVC / AV1 (NVENC RTX 40) for crisp, lightweight clips",
                          "HEVC / AV1 (NVENC RTX 40) para clips nítidos y ligeros",
                          "HEVC / AV1 (NVENC RTX 40) für scharfe, kompakte Clips"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {(
                        [
                          ["h264", "H.264"],
                          ["hevc", "HEVC"],
                          ["av1", "AV1"],
                        ] as [VideoCodec, string][]
                      ).map(([id, label]) => {
                        const on = (settings.capture.codec ?? "h264") === id;
                        return (
                          <button
                            key={id}
                            type="button"
                            onClick={() =>
                              void applyCapturePatch({ codec: id })
                            }
                            className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {label}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick("Qualité d'encodage", "Encoding quality", "Calidad de codificación", "Codierungsqualität")}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Compromis poids du fichier / netteté",
                          "File size vs sharpness balance",
                          "Equilibrio entre tamaño y nitidez",
                          "Dateigröße vs. Schärfe"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {(
                        [
                          ["low", pick("Basse", "Low", "Baja", "Niedrig")],
                          ["medium", pick("Moyenne", "Medium", "Media", "Mittel")],
                          ["high", pick("Haute", "High", "Alta", "Hoch")],
                        ] as const
                      ).map(([id, label]) => {
                        const on = settings.capture.quality === id;
                        return (
                          <button
                            key={id}
                            type="button"
                            onClick={() =>
                              void applyCapturePatch({ quality: id })
                            }
                            className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {label}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick("Résolution", "Resolution", "Resolución", "Auflösung")}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Résolution de sortie des clips",
                          "Output resolution for clips",
                          "Resolución de salida de los clips",
                          "Ausgabeauflösung für Clips"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {(
                        [
                          ["native", pick("Native", "Native", "Nativa", "Nativ")],
                          ["1440p", "1440p"],
                          ["1080p", "1080p"],
                          ["720p", "720p"],
                        ] as const
                      ).map(([id, label]) => {
                        const on = settings.capture.resolution === id;
                        return (
                          <button
                            key={id}
                            type="button"
                            onClick={() =>
                              void applyCapturePatch({ resolution: id })
                            }
                            className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {label}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                </div>

                {/* Folder & Behavior Switches */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
                  <div className="flex flex-wrap items-center justify-between gap-4">
                    <div className="min-w-0 flex-1">
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Dossier de sauvegarde",
                          "Save folder",
                          "Carpeta de guardado",
                          "Speicherordner"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5 truncate">
                        {settings.capture.custom_captures_dir ||
                          pick(
                            "Dossier local par défaut de l'application",
                            "Default local application folder",
                            "Carpeta local predeterminada de la aplicación",
                            "Standard-App-Ordner"
                          )}
                      </div>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <button
                        type="button"
                        onClick={() => void handleBrowseCapturesDir()}
                        className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-full bg-white/[0.08] hover:bg-white/[0.15] text-xs font-medium text-white transition"
                      >
                        <FolderOpen className="w-3.5 h-3.5" />
                        <span>{pick("Choisir", "Choose", "Elegir", "Wählen")}</span>
                      </button>
                      {settings.capture.custom_captures_dir && (
                        <button
                          type="button"
                          onClick={() =>
                            void applyCapturePatch({ custom_captures_dir: "" })
                          }
                          title={pick("Réinitialiser", "Reset", "Restablecer", "Zurücksetzen")}
                          className="w-8 h-8 rounded-full flex items-center justify-center text-white/60 hover:text-white hover:bg-white/10 transition"
                        >
                          <RotateCcw className="w-3.5 h-3.5" />
                        </button>
                      )}
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick("Inclure le curseur", "Include cursor", "Incluir cursor", "Mauszeiger einschließen")}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Affiche le pointeur de la souris dans les clips et screenshots",
                          "Shows the mouse pointer in clips and screenshots",
                          "Muestra el puntero del ratón en clips y capturas",
                          "Zeigt den Mauszeiger in Clips und Screenshots"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.capture.include_cursor}
                      label={pick("Inclure le curseur", "Include cursor", "Incluir cursor", "Mauszeiger einschließen")}
                      onChange={(v) =>
                        void applyCapturePatch({ include_cursor: v })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Démarrer le Replay au lancement",
                          "Start Replay on launch",
                          "Iniciar repetición al abrir",
                          "Replay beim Start aktivieren"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Active automatiquement le tampon vidéo dès l'ouverture",
                          "Automatically enables the video buffer on startup",
                          "Activa automáticamente el búfer de vídeo al iniciar",
                          "Aktiviert den Videopuffer automatisch beim Start"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.capture.auto_start_replay}
                      label={pick(
                        "Démarrer le Replay au lancement",
                        "Start Replay on launch",
                        "Iniciar repetición al abrir",
                        "Replay beim Start aktivieren"
                      )}
                      onChange={(v) =>
                        void applyCapturePatch({ auto_start_replay: v })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Source audio des clips",
                          "Clip audio source",
                          "Fuente de audio de clips",
                          "Clip-Audioquelle"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Enregistre le son du Mac ; il sera mixé avec le micro si celui-ci est activé.",
                          "Records Mac system audio and mixes it with the microphone when enabled.",
                          "Graba el audio del Mac y lo mezcla con el micrófono si está activado.",
                          "Nimmt Mac-Systemaudio auf und mischt es bei Bedarf mit dem Mikrofon."
                        )}
                      </div>
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => void applyCapturePatch({ audio_device: "auto" })}
                        className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                          (settings.capture.audio_device ?? "auto") === "auto"
                            ? "bg-white text-zinc-950"
                            : "bg-white/[0.06] text-white/65 hover:text-white"
                        }`}
                      >
                        {platform?.os === "windows"
                          ? pick(
                              "Auto (WASAPI — son PC)",
                              "Auto (WASAPI — PC audio)",
                              "Auto (WASAPI — audio del PC)",
                              "Auto (WASAPI — PC-Audio)"
                            )
                          : platform?.os === "macos"
                            ? pick(
                                "Auto (Son du Mac)",
                                "Auto (Mac Audio)",
                                "Auto (Audio del Mac)",
                                "Auto (Mac-Audio)"
                              )
                            : pick("Auto (Son PC)", "Auto (PC Audio)", "Auto (Audio PC)", "Auto (PC-Audio)")}
                      </button>
                      {platform?.os !== "macos" && audioDevices.slice(0, 4).map((dev) => {
                        const on = settings.capture.audio_device === dev;
                        const shortLabel = dev.length > 26 ? `${dev.slice(0, 24)}…` : dev;
                        return (
                          <button
                            key={dev}
                            type="button"
                            title={dev}
                            onClick={() => void applyCapturePatch({ audio_device: dev })}
                            className={`px-3 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "bg-white/[0.06] text-white/65 hover:text-white"
                            }`}
                          >
                            {shortLabel}
                          </button>
                        );
                      })}
                      <button
                        type="button"
                        onClick={() => void applyCapturePatch({ audio_device: "none" })}
                        className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                          settings.capture.audio_device === "none"
                            ? "bg-white text-zinc-950"
                            : "bg-white/[0.06] text-white/65 hover:text-white"
                        }`}
                      >
                        {pick("Muet", "Muted", "Silenciado", "Stumm")}
                      </button>
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Microphone (mixé au son du Mac)",
                          "Microphone (mixed with Mac audio)",
                          "Micrófono (mezclado con el audio del Mac)",
                          "Mikrofon (mit Mac-Audio gemischt)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {platform?.os === "macos"
                          ? pick(
                              "Optionnel : ajoute votre voix au son du Mac dans la même piste audio.",
                              "Optional: mixes your voice with Mac system audio into one track.",
                              "Opcional: mezcla tu voz con el audio del Mac en una sola pista.",
                              "Optional: mischt deine Stimme mit dem Mac-Systemaudio in einer Spur."
                            )
                          : pick(
                              "Ajoute votre voix dans les clips en plus du son du jeu",
                              "Adds your voice to clips alongside game audio",
                              "Añade tu voz a los clips junto al sonido del juego",
                              "Fügt deine Stimme zusätzlich zum Spielton hinzu"
                            )}
                      </div>
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => void applyCapturePatch({ mic_device: "none" })}
                        className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                          (settings.capture.mic_device ?? "none") === "none"
                            ? "bg-white text-zinc-950"
                            : "bg-white/[0.06] text-white/65 hover:text-white"
                        }`}
                      >
                        {pick("Désactivé", "Disabled", "Desactivado", "Deaktiviert")}
                      </button>
                      {(platform?.os === "macos"
                        ? audioDevices
                        : audioDevices.filter((d) =>
                            /mic|micro|voicemod|fifine|headset|casque/i.test(d)
                          ))
                        .slice(0, platform?.os === "macos" ? 8 : 4)
                        .map((dev) => {
                          const on = settings.capture.mic_device === dev;
                          const shortLabel =
                            dev.length > 26 ? `${dev.slice(0, 24)}…` : dev;
                          return (
                            <button
                              key={dev}
                              type="button"
                              title={dev}
                              onClick={() =>
                                void applyCapturePatch({ mic_device: dev })
                              }
                              className={`px-3 h-7 rounded-full text-xs font-semibold transition ${
                                on
                                  ? "bg-white text-zinc-950"
                                  : "bg-white/[0.06] text-white/65 hover:text-white"
                              }`}
                            >
                              {shortLabel}
                            </button>
                          );
                        })}
                    </div>
                  </div>

                  {(platform?.os === "macos" || platform?.os === "windows") && (settings.capture.mic_device ?? "none") !== "none" && (
                    <div className="border-t border-white/10 pt-4 space-y-2">
                      <div className="flex items-center justify-between gap-3">
                        <div className="text-sm font-semibold text-white">
                          {pick("Test du microphone", "Microphone test", "Prueba del micrófono", "Mikrofontest")}
                        </div>
                        <div className={`text-xs font-medium ${microphoneMeterError ? "text-red-300" : microphoneLevel !== null && microphoneLevel > 0.008 ? "text-emerald-300" : "text-white/50"}`}>
                          {microphoneMeterError
                            ? pick("Aucun signal détecté", "No input detected", "No se detecta entrada", "Kein Eingang erkannt")
                            : microphoneLevel !== null && microphoneLevel > 0.008
                              ? pick("Signal reçu", "Input detected", "Señal recibida", "Signal erkannt")
                              : pick("En attente de signal…", "Waiting for input…", "Esperando señal…", "Warte auf Signal…")}
                        </div>
                      </div>
                      <div className="h-2.5 rounded-full bg-white/10 overflow-hidden">
                        <div
                          className="h-full rounded-full bg-emerald-400 transition-[width] duration-150"
                          style={{ width: `${Math.max(0, Math.min(100, (microphoneLevel ?? 0) * 500))}%` }}
                        />
                      </div>
                      <div className="text-xs text-white/45">
                        {microphoneMeterError
                          ? microphoneMeterError
                          : pick("Parlez ou tapotez le micro : le niveau doit réagir. Ce test vérifie l'entrée audio, indépendamment de l'enregistrement des clips.", "Speak or tap the mic: the meter should react. This checks microphone input independently from clip recording.", "Habla o toca el micrófono: el medidor debe reaccionar. Comprueba CoreAudio independientemente de la grabación.", "Sprich oder tippe ans Mikrofon: der Pegel sollte reagieren. Prüft CoreAudio unabhängig von der Aufnahme.")}
                      </div>
                    </div>
                  )}

                  {(settings.capture.mic_device ?? "none") !== "none" && (
                    <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                      <div>
                        <div className="text-sm font-semibold text-white">
                          {pick(
                            "Suppression de bruit du microphone",
                            "Microphone noise suppression",
                            "Supresión de ruido del micrófono",
                            "Mikrofon-Rauschunterdrückung"
                          )}
                        </div>
                        <div className="text-xs text-white/50 mt-0.5">
                          {pick(
                            "Filtre passe-haut + débruitage FFmpeg en temps réel",
                            "Real-time FFmpeg high-pass filter + denoising",
                            "Filtro paso alto + reducción de ruido FFmpeg en tiempo real",
                            "Echtzeit-Hochpassfilter + FFmpeg-Entrauschung"
                          )}
                        </div>
                      </div>
                      <CorbelSwitch
                        on={settings.capture.mic_noise_suppression ?? true}
                        label={pick(
                          "Suppression de bruit micro",
                          "Mic noise suppression",
                          "Supresión de ruido micro",
                          "Mikro-Rauschunterdrückung"
                        )}
                        onChange={(v) =>
                          void applyCapturePatch({ mic_noise_suppression: v })
                        }
                      />
                    </div>
                  )}

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Limite de stockage automatique",
                          "Automatic storage limit",
                          "Límite de almacenamiento automático",
                          "Automatisches Speicherlimit"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Supprime les anciens clips non épinglés au-delà du quota",
                          "Deletes old unpinned clips above the quota",
                          "Elimina clips antiguos no fijados al superar el límite",
                          "Löscht alte nicht angeheftete Clips über dem Limit"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {[
                        [0, pick("Illimité", "Unlimited", "Ilimitado", "Unbegrenzt")],
                        [5, "5 GB"],
                        [10, "10 GB"],
                        [25, "25 GB"],
                        [50, "50 GB"],
                      ].map(([gb, label]) => {
                        const on = (settings.capture.max_storage_gb ?? 0) === gb;
                        return (
                          <button
                            key={String(gb)}
                            type="button"
                            onClick={() =>
                              void applyCapturePatch({ max_storage_gb: Number(gb) })
                            }
                            className={`px-3 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {label}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Son de confirmation",
                          "Confirmation sound",
                          "Sonido de confirmación",
                          "Bestätigungston"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          `Joue un discret signal sonore quand ${settings.capture.screenshot_hotkey || "F8"}/${settings.capture.clip_hotkey || "F9"} capture en jeu`,
                          `Plays a subtle chime when ${settings.capture.screenshot_hotkey || "F8"}/${settings.capture.clip_hotkey || "F9"} captures in-game`,
                          `Reproduce un aviso sutil cuando ${settings.capture.screenshot_hotkey || "F8"}/${settings.capture.clip_hotkey || "F9"} captura en juego`,
                          `Spielt einen dezenten Ton, wenn ${settings.capture.screenshot_hotkey || "F8"}/${settings.capture.clip_hotkey || "F9"} im Spiel aufnimmt`
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.capture.sound_feedback}
                      label={pick(
                        "Son de confirmation",
                        "Confirmation sound",
                        "Sonido de confirmación",
                        "Bestätigungston"
                      )}
                      onChange={(v) =>
                        void applyCapturePatch({ sound_feedback: v })
                      }
                    />
                  </div>
                </div>

                {/* Medal-inspired Auto-Clip Engine */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
                  <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                    {pick(
                      "Auto-Capture intelligente (style Medal)",
                      "Smart Auto-Capture (Medal style)",
                      "Auto-Captura inteligente (estilo Medal)",
                      "Intelligente Auto-Aufnahme (Medal-Stil)"
                    )}
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Démarrer le Replay automatiquement en jeu",
                          "Auto-start Replay in game",
                          "Iniciar repetición automáticamente en juego",
                          "Replay im Spiel automatisch starten"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Active le buffer GPU (DDA + NVENC) dès qu'un jeu démarre et l'arrête à la fermeture",
                          "Starts GPU buffer (DDA + NVENC) on game launch and stops on exit",
                          "Activa el búfer GPU (DDA + NVENC) al iniciar un juego y lo detiene al salir",
                          "Startet GPU-Puffer (DDA + NVENC) bei Spielstart und stoppt beim Beenden"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.capture.auto_record_on_game}
                      label={pick(
                        "Démarrer le Replay automatiquement en jeu",
                        "Auto-start Replay in game",
                        "Iniciar repetición automáticamente en juego",
                        "Replay im Spiel automatisch starten"
                      )}
                      onChange={(v) =>
                        void applyCapturePatch({ auto_record_on_game: v })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Auto-Clip sur succès Steam",
                          "Auto-Clip on Steam achievement",
                          "Auto-Clip al desbloquear logro Steam",
                          "Auto-Clip bei Steam-Erfolg"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Détecte les succès débloqués et sauvegarde le moment automatiquement",
                          "Detects unlocked achievements and saves the moment automatically",
                          "Detecta logros desbloqueados y guarda el momento automáticamente",
                          "Erkennt freigeschaltete Erfolge und speichert den Moment automatisch"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.capture.auto_clip_achievements}
                      label={pick(
                        "Auto-Clip sur succès Steam",
                        "Auto-Clip on Steam achievement",
                        "Auto-Clip al desbloquear logro Steam",
                        "Auto-Clip bei Steam-Erfolg"
                      )}
                      onChange={(v) =>
                        void applyCapturePatch({ auto_clip_achievements: v })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Auto-Clip CS2 (Multi-kills via GSI)",
                          "CS2 Auto-Clip (Multi-kills via GSI)",
                          "Auto-Clip CS2 (Multi-kills vía GSI)",
                          "CS2 Auto-Clip (Multi-Kills via GSI)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "100 % officiel & VAC-safe : clip automatique sur 2K, 3K, 4K ou ACE",
                          "100% official & VAC-safe: auto-clip on 2K, 3K, 4K or ACE",
                          "100% oficial y VAC-safe: clip automático en 2K, 3K, 4K o ACE",
                          "100% offiziell & VAC-safe: Auto-Clip bei 2K, 3K, 4K oder ACE"
                        )}
                      </div>
                    </div>
                    <div className="flex items-center gap-3">
                      <button
                        type="button"
                        onClick={() => {
                          void api
                            .installCs2Gsi()
                            .then(() =>
                              setCaptureError(
                                pick(
                                  "Config CS2 GSI installée (redémarrez CS2 si ouvert).",
                                  "CS2 GSI config installed (restart CS2 if running).",
                                  "Configuración CS2 GSI instalada (reinicia CS2 si está abierto).",
                                  "CS2-GSI-Konfiguration installiert (CS2 neu starten falls offen)."
                                )
                              )
                            )
                            .catch((e) => setCaptureError(String(e)));
                        }}
                        className="px-3.5 py-1.5 rounded-full bg-white/[0.08] hover:bg-white/[0.15] text-xs font-medium text-white transition"
                      >
                        {pick(
                          "Installer config CS2",
                          "Install CS2 config",
                          "Instalar config CS2",
                          "CS2-Config installieren"
                        )}
                      </button>
                      <CorbelSwitch
                        on={settings.capture.auto_clip_cs2_gsi}
                        label="Auto-Clip CS2"
                        onChange={(v) =>
                          void applyCapturePatch({ auto_clip_cs2_gsi: v })
                        }
                      />
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Auto-Clip Dota 2 (GSI officiel)",
                          "Dota 2 Auto-Clip (official GSI)",
                          "Auto-Clip Dota 2 (GSI oficial)",
                          "Dota 2 Auto-Clip (offizielle GSI)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Détecte Double Kill, Triple Kill, Ultra Kill, Rampage et séries de kills",
                          "Detects Double Kill, Triple Kill, Ultra Kill, Rampage & killstreaks",
                          "Detecta Double Kill, Triple Kill, Ultra Kill, Rampage y rachas",
                          "Erkennt Double Kill, Triple Kill, Ultra Kill, Rampage & Killstreaks"
                        )}
                      </div>
                    </div>
                    <div className="flex items-center gap-3">
                      <button
                        type="button"
                        onClick={() => {
                          void api
                            .installDota2Gsi()
                            .then(() =>
                              setCaptureError(
                                pick(
                                  "Config Dota 2 GSI installée (redémarrez Dota 2 si ouvert).",
                                  "Dota 2 GSI config installed (restart Dota 2 if running).",
                                  "Configuración Dota 2 GSI instalada (reinicia Dota 2 si está abierto).",
                                  "Dota 2-GSI-Konfiguration installiert (Dota 2 neu starten falls offen)."
                                )
                              )
                            )
                            .catch((e) => setCaptureError(String(e)));
                        }}
                        className="px-3.5 py-1.5 rounded-full bg-white/[0.08] hover:bg-white/[0.15] text-xs font-medium text-white transition"
                      >
                        {pick(
                          "Installer config Dota 2",
                          "Install Dota 2 config",
                          "Instalar config Dota 2",
                          "Dota 2-Config installieren"
                        )}
                      </button>
                      <CorbelSwitch
                        on={settings.capture.auto_clip_dota2_gsi}
                        label="Auto-Clip Dota 2"
                        onChange={(v) =>
                          void applyCapturePatch({ auto_clip_dota2_gsi: v })
                        }
                      />
                    </div>
                  </div>

                  {platform?.ocr && (
<div className="border-t border-white/10 pt-4 flex flex-col gap-3">
                    <div className="flex items-center justify-between gap-4">
                      <div>
                        <div className="text-sm font-semibold text-white">
                          {pick(
                            "Auto-Clip Universel (OCR natif Windows)",
                            "Universal Auto-Clip (Windows native OCR)",
                            "Auto-Clip Universal (OCR nativo de Windows)",
                            "Universelles Auto-Clip (natives Windows-OCR)"
                          )}
                        </div>
                        <div className="text-xs text-white/50 mt-0.5">
                          {pick(
                            "Analyse les segments terminés sans impact FPS ni injection anti-cheat (100 % externe)",
                            "Analyzes completed segments with zero FPS impact and no anti-cheat injection (100% external)",
                            "Analiza segmentos completados sin impacto en FPS ni inyección anti-cheat (100% externo)",
                            "Analysiert abgeschlossene Segmente ohne FPS-Verlust oder Anti-Cheat-Injektion (100% extern)"
                          )}
                        </div>
                      </div>
                      <CorbelSwitch
                        on={settings.capture.auto_clip_ocr}
                        label="Auto-Clip OCR"
                        onChange={(v) =>
                          void applyCapturePatch({ auto_clip_ocr: v })
                        }
                      />
                    </div>
                    <div className="flex flex-wrap gap-1.5">
                      {[
                        "Valorant",
                        "Overwatch 2",
                        "Apex Legends",
                        "Fortnite",
                        "Rocket League",
                        "LoL",
                        pick("+ tous les jeux", "+ all games", "+ todos los juegos", "+ alle Spiele"),
                      ].map((g) => (
                        <span
                          key={g}
                          className="px-2.5 py-0.5 rounded-full bg-white/[0.06] text-[10px] font-medium text-white/65"
                        >
                          {g}
                        </span>
                      ))}
                    </div>
                  </div>
)}

                  <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Auto-Clip League of Legends (Riot Live API)",
                          "League of Legends Auto-Clip (Riot Live API)",
                          "Auto-Clip League of Legends (Riot Live API)",
                          "League of Legends Auto-Clip (Riot Live API)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Détecte Multikill, ACE, Baron, Dragon et First Blood via l'API officielle Riot",
                          "Detects Multikill, ACE, Baron, Dragon & First Blood via official Riot API",
                          "Detecta Multikill, ACE, Baron, Dragon y First Blood vía API oficial de Riot",
                          "Erkennt Multikill, ACE, Baron, Dragon & First Blood über offizielle Riot-API"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.capture.auto_clip_lol_api}
                      label="Auto-Clip League of Legends"
                      onChange={(v) =>
                        void applyCapturePatch({ auto_clip_lol_api: v })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Cooldown entre 2 Auto-Clips",
                          "Cooldown between Auto-Clips",
                          "Espera entre 2 Auto-Clips",
                          "Abklingzeit zwischen Auto-Clips"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Évite les doublons lors d'une même action",
                          "Prevents duplicates during the same play",
                          "Evita duplicados durante la misma jugada",
                          "Verhindert Duplikate während derselben Aktion"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {[15, 25, 45, 60].map((sec) => {
                        const on =
                          (settings.capture.auto_clip_cooldown_secs ?? 25) === sec;
                        return (
                          <button
                            key={sec}
                            type="button"
                            onClick={() =>
                              void applyCapturePatch({
                                auto_clip_cooldown_secs: sec,
                              })
                            }
                            className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {sec}s
                          </button>
                        );
                      })}
                    </div>
                  </div>
                </div>
              </div>
            )}

            {tab === "boost" && (
              <div className="flex flex-col gap-5 pb-6">
                {/* Single Editorial Hero Surface */}
                <div className="rounded-2xl bg-white/[0.04] border border-white/[0.07] p-6 flex flex-col gap-6">
                  {/* Top Row: Score Ring + Title + Preset Switcher */}
                  <div className="flex flex-wrap items-center justify-between gap-4">
                    <div className="flex items-center gap-4">
                      {(() => {
                        const score = boostStatus?.optimization_score ?? 0;
                        const r = 23;
                        const c = 2 * Math.PI * r;
                        const offset = c * (1 - Math.min(100, Math.max(0, score)) / 100);
                        return (
                          <div className="relative w-14 h-14 flex items-center justify-center shrink-0">
                            <svg
                              viewBox="0 0 56 56"
                              className="w-14 h-14 -rotate-90"
                              aria-hidden="true"
                            >
                              <circle
                                cx="28"
                                cy="28"
                                r={r}
                                fill="none"
                                stroke="rgba(255,255,255,0.08)"
                                strokeWidth="2.5"
                              />
                              <motion.circle
                                cx="28"
                                cy="28"
                                r={r}
                                fill="none"
                                stroke="rgba(255,255,255,0.9)"
                                strokeWidth="2.5"
                                strokeLinecap="round"
                                strokeDasharray={c}
                                initial={{ strokeDashoffset: c }}
                                animate={{ strokeDashoffset: offset }}
                                transition={{ duration: 0.65, ease: CALM }}
                              />
                            </svg>
                            <span className="absolute text-base font-semibold tracking-tight text-white tabular-nums">
                              {boostStatus ? score : "—"}
                            </span>
                          </div>
                        );
                      })()}

                      <div>
                        <div className="flex items-center gap-2.5">
                          <h3 className="text-base font-semibold tracking-tight text-white">
                            Game Launcher Boost
                          </h3>
                          <span className="inline-flex items-center gap-1.5 text-xs text-white/60">
                            <span
                              className={`w-1.5 h-1.5 rounded-full ${
                                boostStatus?.realtime_loop_active || boostStatus?.active
                                  ? "bg-emerald-400"
                                  : "bg-white/30"
                              }`}
                            />
                            <span>
                              {boostStatus?.realtime_loop_active
                                ? pick("Temps réel actif", "Real-time active", "Tiempo real activo", "Echtzeit aktiv")
                                : boostStatus?.active
                                  ? pick("Actif", "Active", "Activo", "Aktiv")
                                  : pick("Prêt", "Ready", "Listo", "Bereit")}
                            </span>
                          </span>
                        </div>
                        <p className="text-xs text-white/45 mt-1">
                          {boostStatus
                            ? `${boostStatus.cpu_topology.label} · ${boostStatus.power_plan_name}`
                            : "Optimisation système Win32 · 100% compatible anti-cheats"}
                        </p>
                      </div>
                    </div>

                    <div className="inline-flex rounded-full bg-black/45 border border-white/[0.08] p-1 gap-0.5">
                      {(
                        [
                          ["balanced", pick("Équilibré", "Balanced", "Equilibrado", "Ausgewogen")],
                          ["competitive", pick("Compétitif", "Competitive", "Competitivo", "Kompetitiv")],
                          ["extreme", pick("Extrême", "Extreme", "Extremo", "Extrem")],
                        ] as [BoostPreset, string][]
                      ).map(([id, label]) => {
                        const on = (boostCfg.profile ?? "competitive") === id;
                        return (
                          <button
                            key={id}
                            type="button"
                            onClick={() => void onApplyBoostPreset(id)}
                            className={`px-3.5 h-7 rounded-full text-xs font-medium transition ${
                              on
                                ? "bg-white text-zinc-950 font-semibold"
                                : "text-white/55 hover:text-white"
                            }`}
                          >
                            {label}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  {/* Borderless 4-Column Telemetry Strip */}
                  {boostStatus && (
                    <div className={`grid grid-cols-2 ${platform?.timer_resolution ? "lg:grid-cols-4" : "lg:grid-cols-3"} gap-6 py-5 border-y border-white/[0.07]`}>
                      {platform?.timer_resolution && (
                      <div className="flex flex-col gap-1">
                        <span className="text-[11px] text-white/45">{pick("Horloge", "Clock", "Reloj", "Takt")}</span>
                        <div className="text-2xl font-semibold tracking-tight text-white tabular-nums">
                          {boostStatus.timer_resolution_ms.toFixed(2)}{" "}
                          <span className="text-xs font-normal text-white/45">ms</span>
                        </div>
                        <span className="text-[11px] text-white/40">
                          {boostStatus.timer_resolution_ms <= 1.2
                            ? "Haute précision"
                            : "Standard Windows"}
                        </span>
                      </div>
                      )}

                      <div className="flex flex-col gap-1.5">
                        <span className="text-[11px] text-white/45">{pick("Mémoire libre", "Free memory", "Memoria libre", "Freier Speicher")}</span>
                        <div className="text-2xl font-semibold tracking-tight text-white tabular-nums">
                          {boostStatus.ram_available_gb.toFixed(1)}{" "}
                          <span className="text-xs font-normal text-white/40">
                            / {boostStatus.ram_total_gb.toFixed(1)} Go
                          </span>
                        </div>
                        <div className="h-[2px] w-full rounded-full bg-white/[0.08] overflow-hidden">
                          <div
                            className="h-full rounded-full bg-white/80 transition-all duration-300"
                            style={{
                              width: `${Math.min(100, Math.max(4, Math.round(boostStatus.ram_used_pct)))}%`,
                            }}
                          />
                        </div>
                        <span className="text-[11px] text-white/40">
                          {boostStatus.ram_freed_mb > 0
                            ? `+${boostStatus.ram_freed_mb} Mo libérés`
                            : `${Math.round(boostStatus.ram_used_pct)}% utilisée`}
                        </span>
                      </div>

                      <div className="flex flex-col gap-1">
                        <span className="text-[11px] text-white/45">{pick("Processeur", "Processor", "Procesador", "Prozessor")}</span>
                        <div className="text-2xl font-semibold tracking-tight text-white tabular-nums">
                          {Math.round(boostStatus.cpu_usage_pct)}
                          <span className="text-xs font-normal text-white/45">%</span>
                        </div>
                        <span className="text-[11px] text-white/40 truncate">
                          {boostStatus.boosted_pids_count} prioritaire ·{" "}
                          {boostStatus.eco_qos_apps_count} {platform?.os === "windows" ? "EcoQoS" : "idle I/O"}
                        </span>
                      </div>

                      <div className="flex flex-col gap-2">
                        <span className="text-[11px] text-white/45">
                          {platform?.os === "windows" ? "Windows & DirectX" : pick("Système", "System", "Sistema", "System")}
                        </span>
                        <div className="grid grid-cols-2 gap-x-3 gap-y-1.5 text-xs">
                          {(
                            [
                              platform?.windows_game_mode ? ["Mode Jeu", boostStatus.game_mode_enabled] : null,
                              platform?.directx ? ["HAGS", boostStatus.hags_enabled] : null,
                              platform?.directx ? ["DirectFlip", boostStatus.direct_flip_enabled] : null,
                              platform?.power_profile && platform.os !== "windows"
                                ? ["Performance", boostStatus.game_mode_enabled]
                                : null,
                              platform?.mouse_accel ? ["Raw Mouse", boostStatus.mouse_accel_disabled] : null,
                            ].filter(Boolean) as [string, boolean][]
                          ).map(([label, enabled]) => (
                            <span
                              key={label}
                              className={`inline-flex items-center gap-1.5 ${
                                enabled ? "text-white/85" : "text-white/35"
                              }`}
                            >
                              <span
                                className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                                  enabled ? "bg-white" : "bg-white/20"
                                }`}
                              />
                              <span className="truncate">{label}</span>
                            </span>
                          ))}
                        </div>
                      </div>
                    </div>
                  )}

                  {/* Clean Inline Footer Controls */}
                  <div className="flex flex-wrap items-center justify-between gap-4">
                    <div className="flex items-center gap-3.5">
                      <CorbelSwitch
                        on={boostCfg.realtime_boost ?? true}
                        label="Mode Boost Temps Réel"
                        onChange={(next) =>
                          void applyBoostPatch({ realtime_boost: next })
                        }
                      />
                      <div>
                        <div className="text-sm font-medium text-white">
                          Boost temps réel continu
                        </div>
                        <div className="text-xs text-white/45">
                          {pick(
                            "Priorise la fenêtre active et isole l'arrière-plan toutes les 1.5s",
                            "Prioritizes the active window and isolates background apps every 1.5s",
                            "Prioriza la ventana activa y aísla el segundo plano cada 1.5s",
                            "Priorisiert das aktive Fenster und isoliert den Hintergrund alle 1,5 s"
                          )}
                        </div>
                      </div>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                      <button
                        type="button"
                        disabled={runningBoost}
                        onClick={async () => {
                          setRunningBoost(true);
                          try {
                            const st = await api.runManualBoost();
                            setBoostStatus(st);
                            onRefreshBoostStatus?.();
                          } finally {
                            setRunningBoost(false);
                          }
                        }}
                        className="inline-flex items-center gap-1.5 px-4 h-8 rounded-full bg-white text-zinc-950 font-semibold text-xs hover:bg-zinc-100 transition disabled:opacity-50"
                      >
                        <Zap className="w-3.5 h-3.5" />
                        <span>{runningBoost ? pick("En cours...", "Running...", "En curso...", "Läuft...") : pick("Optimiser", "Optimize", "Optimizar", "Optimieren")}</span>
                      </button>

                      {boostStatus?.active && (
                        <button
                          type="button"
                          onClick={async () => {
                            const st = await api.restoreBoost();
                            setBoostStatus(st);
                            onRefreshBoostStatus?.();
                          }}
                          className="inline-flex items-center gap-1.5 px-3.5 h-8 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.08] text-xs font-medium text-white/80 hover:text-white transition"
                        >
                          <RotateCcw className="w-3 h-3" />
                          <span>{pick("Restaurer", "Restore", "Restaurar", "Zurücksetzen")}</span>
                        </button>
                      )}

                      <button
                        type="button"
                        disabled={cleaningCache}
                        onClick={async () => {
                          setCleaningCache(true);
                          try {
                            const res = await api.cleanShaderAndTempCache();
                            setCleanResult(res);
                          } finally {
                            setCleaningCache(false);
                          }
                        }}
                        className="inline-flex items-center gap-1.5 px-3.5 h-8 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.08] text-xs font-medium text-white/80 hover:text-white transition disabled:opacity-50"
                      >
                        <Trash2 className="w-3 h-3" />
                        <span>{cleaningCache ? pick("Nettoyage...", "Cleaning...", "Limpiando...", "Bereinigen...") : pick("Caches GPU", "GPU caches", "Cachés GPU", "GPU-Caches")}</span>
                      </button>

                      {(platform?.windows_game_mode || platform?.mouse_accel) && (
                      <button
                        type="button"
                        disabled={applyingBaseline}
                        onClick={async () => {
                          setApplyingBaseline(true);
                          try {
                            const st = await api.applyWindowsGamingBaseline();
                            setBoostStatus(st);
                            onRefreshBoostStatus?.();
                          } finally {
                            setApplyingBaseline(false);
                          }
                        }}
                        className="inline-flex items-center gap-1.5 px-3.5 h-8 rounded-full bg-white/[0.06] hover:bg-white/[0.12] border border-white/[0.08] text-xs font-medium text-white/80 hover:text-white transition disabled:opacity-50"
                      >
                        <span>{applyingBaseline ? "..." : platform?.os === "windows" ? pick("Tweaks Windows", "Windows tweaks", "Ajustes de Windows", "Windows-Tweaks") : pick("Appliquer les tweaks", "Apply tweaks", "Aplicar ajustes", "Tweaks anwenden")}</span>
                      </button>
                      )}
                    </div>
                  </div>

                  {/* Quiet Single-Line Status Caption */}
                  {cleanResult ? (
                    <div className="text-xs text-emerald-300/90">
                      {pick(
                        `Caches nettoyés · ${cleanResult.files_removed} fichier(s) · ${cleanResult.freed_mb} Mo récupérés`,
                        `Caches cleaned · ${cleanResult.files_removed} file(s) · ${cleanResult.freed_mb} MB freed`,
                        `Cachés limpiadas · ${cleanResult.files_removed} archivo(s) · ${cleanResult.freed_mb} MB liberados`,
                        `Caches bereinigt · ${cleanResult.files_removed} Datei(en) · ${cleanResult.freed_mb} MB frei`
                      )}
                      {cleanResult.sources_cleaned.length > 0
                        ? ` (${cleanResult.sources_cleaned.join(", ")})`
                        : ""}
                    </div>
                  ) : boostStatus && boostStatus.contained_apps.length > 0 ? (
                    <div className="text-xs text-white/40 truncate">
                      {pick(
                        "Arrière-plan isolé (EcoQoS) :",
                        "Contained background (EcoQoS):",
                        "Segundo plano aislado (EcoQoS):",
                        "Hintergrund isoliert (EcoQoS):"
                      )}{" "}
                      {boostStatus.contained_apps
                        .slice(0, 4)
                        .map((n) => n.replace(/\.exe$/i, ""))
                        .join(", ")}
                      {boostStatus.eco_qos_apps_count > 4
                        ? ` (+${boostStatus.eco_qos_apps_count - 4} ${pick("autres", "more", "más", "weitere")})`
                        : ""}
                    </div>
                  ) : null}
                </div>

                {/* Clean Grouped Switches Surface */}
                <div className="rounded-2xl bg-white/[0.04] border border-white/[0.07] overflow-hidden">
                  <div className="px-6 pt-5 pb-2 text-[11px] font-medium uppercase tracking-wider text-white/35">
                    {pick(
                      "Processeur & Ordonnancement",
                      "Processor & Scheduling",
                      "Procesador y Planificación",
                      "Prozessor & Scheduling"
                    )}
                  </div>

                  <div className="px-6 py-3.5 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Activer Game Launcher Boost au lancement d'un jeu",
                          "Enable Game Launcher Boost on game launch",
                          "Activar Game Launcher Boost al iniciar un juego",
                          "Game Launcher Boost beim Spielstart aktivieren"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Applique les réglages dès le lancement et restaure à la fermeture",
                          "Applies tweaks on launch and restores them on exit",
                          "Aplica los ajustes al iniciar y los restaura al salir",
                          "Wendet Optimierungen beim Start an und stellt beim Beenden wieder her"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.auto_boost_on_launch}
                      label={pick("Activer Game Launcher Boost", "Enable Game Launcher Boost", "Activar Game Launcher Boost", "Game Launcher Boost aktivieren")}
                      onChange={(next) =>
                        void applyBoostPatch({ auto_boost_on_launch: next })
                      }
                    />
                  </div>

                  <div className="px-6 py-3.5 border-t border-white/[0.06] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Affinité P-Cores / CCD0 (CPU Sets)",
                          "P-Cores / CCD0 Affinity (CPU Sets)",
                          "Afinidad P-Cores / CCD0 (CPU Sets)",
                          "P-Cores / CCD0-Affinität (CPU Sets)"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Place le jeu sur les cœurs haute performance et l'arrière-plan sur les E-Cores",
                          "Places the game on performance cores and background apps on E-Cores",
                          "Coloca el juego en núcleos de rendimiento y el segundo plano en E-Cores",
                          "Weist dem Spiel Performance-Kerne und Hintergrund-Apps E-Cores zu"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.cpu_sets_optimization ?? true}
                      label="CPU Sets P-Cores"
                      onChange={(next) =>
                        void applyBoostPatch({ cpu_sets_optimization: next })
                      }
                    />
                  </div>

                  {platform?.eco_qos && (
<div className="px-6 py-3.5 border-t border-white/[0.06] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Isolation EcoQoS Windows 11",
                          "Windows 11 EcoQoS Isolation",
                          "Aislamiento EcoQoS de Windows 11",
                          "Windows 11 EcoQoS-Isolierung"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Isole les apps en arrière-plan tout en empêchant Windows de brider le jeu",
                          "Throttles background apps while preventing Windows from throttling the game",
                          "Aísla apps en segundo plano evitando que Windows limite el juego",
                          "Drosselt Hintergrund-Apps und verhindert Spiel-Drosselung durch Windows"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.eco_qos_background ?? true}
                      label="EcoQoS"
                      onChange={(next) =>
                        void applyBoostPatch({ eco_qos_background: next })
                      }
                    />
                  </div>
)}

                  <div className="px-6 py-3.5 border-t border-white/[0.06] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Gouverneur ProBalance dynamique",
                          "Dynamic ProBalance Governor",
                          "Gobernador ProBalance dinámico",
                          "Dynamischer ProBalance-Governor"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Contient automatiquement les pics CPU en arrière-plan (Discord et OBS préservés)",
                          "Automatically restrains background CPU spikes (Discord & OBS preserved)",
                          "Contiene automáticamente picos de CPU en segundo plano (Discord y OBS preservados)",
                          "Begrenzt Hintergrund-CPU-Spitzen automatisch (Discord & OBS geschützt)"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.pro_balance_dynamic ?? true}
                      label="ProBalance"
                      onChange={(next) =>
                        void applyBoostPatch({ pro_balance_dynamic: next })
                      }
                    />
                  </div>

                  <div className="px-6 py-3.5 border-t border-white/[0.06] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Priorité CPU Haute sur le jeu actif",
                          "High CPU Priority on active game",
                          "Prioridad de CPU Alta en el juego activo",
                          "Hohe CPU-Priorität für aktives Spiel"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Alloue davantage de cycles CPU pour réduire les micro-freezes",
                          "Allocates more CPU cycles to reduce micro-stutters",
                          "Asigna más ciclos de CPU para reducir micro-tirones",
                          "Weist mehr CPU-Zyklen zu, um Mikroruckler zu reduzieren"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.high_cpu_priority}
                      label={pick("Priorité CPU haute", "High CPU priority", "Prioridad CPU alta", "Hohe CPU-Priorität")}
                      onChange={(next) =>
                        void applyBoostPatch({ high_cpu_priority: next })
                      }
                    />
                  </div>

                  <div className="px-6 pt-5 pb-2 border-t border-white/[0.07] text-[11px] font-medium uppercase tracking-wider text-white/35">
                    {pick(
                      "Latence & Graphismes",
                      "Latency & Graphics",
                      "Latencia y Gráficos",
                      "Latenz & Grafik"
                    )}
                  </div>

                  {platform?.timer_resolution && (
<div className="px-6 py-3.5 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Horloge haute précision (0.50 ms)",
                          "High-precision timer (0.50 ms)",
                          "Temporizador de alta precisión (0.50 ms)",
                          "Hochpräzisionstimer (0.50 ms)"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Améliore le frame-pacing et diminue la latence d'ordonnancement",
                          "Improves frame-pacing and reduces scheduling latency",
                          "Mejora el frame-pacing y reduce la latencia de planificación",
                          "Verbessert Frame-Pacing und senkt Scheduling-Latenz"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.high_res_timer ?? true}
                      label="Timer 0.5ms"
                      onChange={(next) =>
                        void applyBoostPatch({ high_res_timer: next })
                      }
                    />
                  </div>
)}

                  {platform?.directx && (
<div className="px-6 py-3.5 border-t border-white/[0.06] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "DirectFlip + GPU dédié haute performance",
                          "DirectFlip + High-Performance Discrete GPU",
                          "DirectFlip + GPU dedicada de alto rendimiento",
                          "DirectFlip + dedizierte Hochleistungs-GPU"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Réduit la latence fenêtrée DX10/DX11 et force le GPU dédié par jeu",
                          "Reduces DX10/DX11 windowed latency and enforces discrete GPU per game",
                          "Reduce la latencia en ventana DX10/DX11 y fuerza GPU dedicada por juego",
                          "Senkt DX10/DX11-Fensterlatenz und erzwingt dedizierte GPU pro Spiel"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.directx_gpu_optimizations ?? true}
                      label="DirectFlip"
                      onChange={(next) =>
                        void applyBoostPatch({ directx_gpu_optimizations: next })
                      }
                    />
                  </div>
)}

                  {platform?.power_profile && (
<div className="px-6 py-3.5 border-t border-white/[0.06] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Plan d'alimentation Haute Performance",
                          "High Performance Power Plan",
                          "Plan de energía de Alto Rendimiento",
                          "Höchstleistungs-Energiesparplan"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Bascule temporairement Windows sur Performances élevées/optimales",
                          "Temporarily switches Windows to High/Ultimate Performance",
                          "Cambia temporalmente Windows a Alto/Máximo Rendimiento",
                          "Schaltet Windows vorübergehend auf Höchstleistung"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.high_performance_power}
                      label={pick("Plan haute performance", "High performance plan", "Plan alto rendimiento", "Höchstleistungsplan")}
                      onChange={(next) =>
                        void applyBoostPatch({ high_performance_power: next })
                      }
                    />
                  </div>
)}

                  <div className="px-6 pt-5 pb-2 border-t border-white/[0.07] text-[11px] font-medium uppercase tracking-wider text-white/35">
                    {pick(
                      "Mémoire & Windows",
                      "Memory & Windows",
                      "Memoria y Windows",
                      "Speicher & Windows"
                    )}
                  </div>

                  {platform?.ram_trim && (
<div className="px-6 py-3.5 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick("RAM Guard intelligent", "Smart RAM Guard", "RAM Guard inteligente", "Intelligenter RAM Guard")}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Libère la RAM au lancement puis uniquement si la mémoire disponible devient faible",
                          "Frees RAM on launch, then only when available memory gets low",
                          "Libera RAM al iniciar y luego solo si la memoria disponible es baja",
                          "Gibt RAM beim Start frei und danach nur bei knappem Speicher"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.trim_ram_on_launch}
                      label="RAM Guard"
                      onChange={(next) =>
                        void applyBoostPatch({ trim_ram_on_launch: next })
                      }
                    />
                  </div>
)}

                  <div className="px-6 py-3.5 border-t border-white/[0.06] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Mode Concentration (navigateurs & apps connues)",
                          "Focus Mode (browsers & known apps)",
                          "Modo Concentración (navegadores y apps conocidas)",
                          "Fokusmodus (Browser & bekannte Apps)"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Contient Chrome, Edge, Spotify, OneDrive et helpers RGB pendant vos parties",
                          "Restrains Chrome, Edge, Spotify, OneDrive & RGB helpers during gameplay",
                          "Contiene Chrome, Edge, Spotify, OneDrive y helpers RGB durante tus partidas",
                          "Bremst Chrome, Edge, Spotify, OneDrive & RGB-Helfer während des Spielens"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.throttle_background_apps}
                      label="Focus Mode"
                      onChange={(next) =>
                        void applyBoostPatch({ throttle_background_apps: next })
                      }
                    />
                  </div>

                  {platform?.windows_game_mode && (
<div className="px-6 py-3.5 border-t border-white/[0.06] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Mode Jeu Windows automatique",
                          "Automatic Windows Game Mode",
                          "Modo Juego de Windows automático",
                          "Automatischer Windows-Spielmodus"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Vérifie et active le Game Mode natif de Windows 11",
                          "Verifies and enables native Windows 11 Game Mode",
                          "Verifica y activa el Modo Juego nativo de Windows 11",
                          "Prüft und aktiviert den nativen Windows 11-Spielmodus"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.enable_windows_game_mode}
                      label="Game Mode"
                      onChange={(next) =>
                        void applyBoostPatch({ enable_windows_game_mode: next })
                      }
                    />
                  </div>
)}

                  {platform?.game_dvr && (
<div className="px-6 py-3.5 border-t border-white/[0.06] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Désactiver Xbox Game DVR en arrière-plan",
                          "Disable background Xbox Game DVR",
                          "Desactivar Xbox Game DVR en segundo plano",
                          "Xbox Game DVR im Hintergrund deaktivieren"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Coupe la capture cachée Windows Game Bar si vous utilisez Game Launcher Replay",
                          "Disables hidden Windows Game Bar capture when using Game Launcher Replay",
                          "Desactiva la captura oculta de Windows Game Bar si usas Game Launcher Replay",
                          "Deaktiviert versteckte Windows Game Bar-Aufnahme bei Nutzung von Game Launcher Replay"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.disable_game_dvr}
                      label="Xbox Game DVR"
                      onChange={(next) =>
                        void applyBoostPatch({ disable_game_dvr: next })
                      }
                    />
                  </div>
)}

                  {platform?.mouse_accel && (
<div className="px-6 py-3.5 border-t border-white/[0.06] flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-medium text-white">
                        {pick(
                          "Désactiver l'accélération souris Windows (1:1)",
                          "Disable Windows mouse acceleration (1:1)",
                          "Desactivar aceleración del ratón de Windows (1:1)",
                          "Windows-Mausbeschleunigung deaktivieren (1:1)"
                        )}
                      </div>
                      <div className="text-xs text-white/45 mt-0.5">
                        {pick(
                          "Désactive « Améliorer la précision du pointeur » pour une visée constante",
                          "Turns off 'Enhance pointer precision' for consistent aim",
                          "Desactiva «Mejorar la precisión del puntero» para una puntería constante",
                          "Deaktiviert 'Zeigerbeschleunigung verbessern' für konstantes Aim"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={boostCfg.disable_mouse_accel ?? false}
                      label="Désactiver accélération souris"
                      onChange={(next) =>
                        void applyBoostPatch({ disable_mouse_accel: next })
                      }
                    />
                  </div>
)}
                </div>
              </div>
            )}

            {tab === "local" && (
              <div className="flex flex-col gap-5 pb-6">
                <PluginsPanel onPluginsChanged={onRescanSteam} />
                {/* IGDB credentials */}
                <section className="rounded-3xl border border-white/[0.09] bg-gradient-to-br from-white/[0.075] via-white/[0.04] to-transparent p-5 sm:p-6 flex flex-col gap-4">
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="flex items-start gap-3">
                      <div className="flex h-10 w-10 items-center justify-center rounded-2xl bg-white/[0.08] border border-white/10">
                        <Sparkles className="h-5 w-5 text-white/85" />
                      </div>
                      <div>
                        <div className="text-sm font-semibold text-white">IGDB · Métadonnées de jeux</div>
                        <p className="mt-1 max-w-2xl text-xs leading-relaxed text-white/50">
                          {pick(
                            "Connectez votre application Twitch pour rechercher automatiquement jaquettes, fonds, résumés, genres, plateformes et studios.",
                            "Connect your Twitch application to find covers, backgrounds, summaries, genres, platforms and studios."
                          )}
                        </p>
                      </div>
                    </div>
                    <span className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-[10px] font-semibold ${igdbConfigured ? "border-emerald-400/20 bg-emerald-400/10 text-emerald-300" : "border-white/10 bg-white/[0.04] text-white/50"}`}>
                      <span className={`h-1.5 w-1.5 rounded-full ${igdbConfigured ? "bg-emerald-300" : "bg-white/35"}`} />
                      {igdbConfigured === null
                        ? pick("Vérification…", "Checking…")
                        : igdbConfigured
                          ? pick("Configuré", "Configured")
                          : pick("Non configuré", "Not configured")}
                    </span>
                  </div>

                  {igdbConfigured && !igdbCredentialsEditing ? (
                    <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-emerald-400/15 bg-emerald-400/[0.045] p-4">
                      <div className="flex items-center gap-2.5">
                        <ShieldCheck className="h-4 w-4 text-emerald-300" />
                        <div>
                          <div className="text-xs font-semibold text-white">{pick("Identifiants enregistrés de manière sécurisée", "Credentials securely stored")}</div>
                          <div className="mt-0.5 text-[10px] text-white/45">{pick("Le Client Secret n'est jamais affiché ni stocké dans le fichier de configuration.", "The Client Secret is never displayed or stored in the settings file.")}</div>
                        </div>
                      </div>
                      <div className="flex flex-wrap gap-2">
                        <button type="button" onClick={() => setIgdbCredentialsEditing(true)} className="rounded-full bg-white/[0.08] px-3.5 py-2 text-[11px] font-semibold text-white/80 transition hover:bg-white/[0.14]">
                          {pick("Modifier", "Edit credentials")}
                        </button>
                        <button type="button" disabled={igdbCredentialsBusy} onClick={() => void handleClearIgdbCredentials()} className="rounded-full border border-rose-400/20 bg-rose-400/[0.07] px-3.5 py-2 text-[11px] font-semibold text-rose-200 transition hover:bg-rose-400/[0.13] disabled:opacity-50">
                          {pick("Déconnecter", "Disconnect")}
                        </button>
                      </div>
                    </div>
                  ) : (
                    <div className="flex flex-col gap-3">
                      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                        <label className="flex flex-col gap-1.5">
                          <span className="text-[10px] font-semibold uppercase tracking-wider text-white/45">Twitch Client ID</span>
                          <input
                            type="text"
                            autoComplete="off"
                            value={igdbClientId}
                            onChange={(event) => setIgdbClientId(event.target.value)}
                            placeholder="Client ID"
                            className="rounded-xl border border-white/[0.08] bg-black/20 px-3.5 py-3 text-xs text-white placeholder:text-white/25 outline-none transition focus:border-white/25"
                          />
                        </label>
                        <label className="flex flex-col gap-1.5">
                          <span className="text-[10px] font-semibold uppercase tracking-wider text-white/45">Twitch Client Secret</span>
                          <input
                            type="password"
                            autoComplete="new-password"
                            value={igdbClientSecret}
                            onChange={(event) => setIgdbClientSecret(event.target.value)}
                            placeholder="Client Secret"
                            className="rounded-xl border border-white/[0.08] bg-black/20 px-3.5 py-3 text-xs text-white placeholder:text-white/25 outline-none transition focus:border-white/25"
                          />
                        </label>
                      </div>
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <button type="button" onClick={() => void openUrl("https://dev.twitch.tv/console/apps").catch((error: unknown) => { setIgdbCredentialsError(true); setIgdbCredentialsNotice(`Impossible d’ouvrir le navigateur : ${String(error)}`); })} className="inline-flex items-center gap-1.5 text-[11px] text-white/55 underline decoration-white/20 underline-offset-4 transition hover:text-white">
                          {pick("Créer une application Twitch", "Create a Twitch application")}
                          <ExternalLink className="h-3 w-3" />
                        </button>
                        <div className="flex flex-wrap gap-2">
                          {igdbConfigured && (
                            <button type="button" onClick={() => { setIgdbCredentialsEditing(false); setIgdbClientId(""); setIgdbClientSecret(""); }} className="rounded-full bg-white/[0.06] px-3.5 py-2 text-[11px] font-semibold text-white/65 hover:bg-white/[0.1]">
                              {pick("Annuler", "Cancel")}
                            </button>
                          )}
                          <button
                            type="button"
                            disabled={igdbCredentialsBusy || !igdbClientId.trim() || !igdbClientSecret.trim()}
                            onClick={() => void handleSaveIgdbCredentials()}
                            className="inline-flex items-center gap-2 rounded-full bg-white px-4 py-2 text-[11px] font-bold text-zinc-950 transition hover:bg-zinc-200 disabled:opacity-40"
                          >
                            {igdbCredentialsBusy ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <CheckCircle2 className="h-3.5 w-3.5" />}
                            {igdbCredentialsBusy ? pick("Vérification…", "Verifying…") : pick("Enregistrer et tester", "Save and test")}
                          </button>
                        </div>
                      </div>
                    </div>
                  )}
                  {igdbCredentialsNotice && (
                    <p className={`break-words text-[11px] ${igdbCredentialsError ? "text-amber-300" : "text-emerald-300/85"}`}>{igdbCredentialsNotice}</p>
                  )}
                  <p className="text-[10px] leading-relaxed text-white/30">
                    {pick(
                      "IGDB est un service externe soumis à ses limites d'API. Les identifiants sont propres à votre application Twitch et restent sur cet appareil.",
                      "IGDB is an external service subject to API limits. Your Twitch application credentials remain on this device."
                    )}
                  </p>
                </section>

                {/* Playnite importer */}
                <section className="rounded-2xl border border-white/[0.07] bg-white/[0.035] p-4 sm:p-5 flex flex-wrap items-center justify-between gap-4">
                  <div className="flex items-start gap-3">
                    <div className="flex h-9 w-9 flex-none items-center justify-center rounded-xl bg-white/[0.06]">
                      <Gamepad2 className="h-4 w-4 text-white/65" />
                    </div>
                    <div>
                      <div className="text-sm font-semibold text-white">Migration Playnite</div>
                      <p className="mt-1 max-w-2xl text-xs leading-relaxed text-white/45">
                        {pick(
                          "Importez les jeux personnalisés Playnite, leurs exécutables, arguments, temps de jeu et illustrations.",
                          "Import your Playnite custom games, executables, launch arguments, playtime and artwork."
                        )}
                      </p>
                      {playniteImportNotice && <p className="mt-2 break-words text-[11px] text-white/70">{playniteImportNotice}</p>}
                    </div>
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <button type="button" onClick={() => void api.downloadPlayniteExporter().then((path) => setPlayniteImportNotice(`Plugin téléchargé : ${path}. Installez le fichier dans Playnite, puis exportez vos jeux.`)).catch((error) => setPlayniteImportNotice(`Téléchargement du plugin impossible : ${String(error)}`))} disabled={playniteImportBusy} className="rounded-full border border-white/[0.12] bg-white/[0.04] px-4 py-2.5 text-[11px] font-semibold text-white/75 transition hover:bg-white/[0.09] disabled:opacity-40">
                      <span className="inline-flex items-center gap-2"><ExternalLink className="h-3.5 w-3.5" /> {pick("Télécharger le plugin", "Download plugin")}</span>
                    </button>
                    <button type="button" onClick={() => void handleImportPlaynite()} disabled={playniteImportBusy || !!settings.playnite_import_completed} className="rounded-full bg-white/[0.08] px-4 py-2.5 text-[11px] font-semibold text-white/85 transition hover:bg-white/[0.14] disabled:opacity-40">
                      {playniteImportBusy ? pick("Import en cours…", "Importing…") : settings.playnite_import_completed ? pick("Import déjà effectué", "Already imported") : pick("Importer depuis Playnite", "Import from Playnite")}
                    </button>
                  </div>
                </section>

                {/* Add local game */}
                <form onSubmit={submitCustomGame} className="overflow-hidden rounded-3xl border border-white/[0.09] bg-gradient-to-br from-white/[0.075] via-white/[0.04] to-transparent">
                  <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/[0.07] px-5 py-4 sm:px-6">
                    <div>
                      <div className="text-sm font-semibold text-white">{pick("Ajouter un jeu local", "Add a local game")}</div>
                      <p className="mt-1 text-[11px] text-white/40">{pick("Sélectionnez l'exécutable, puis trouvez les visuels et informations correspondants.", "Choose the executable, then find matching artwork and game information.")}</p>
                    </div>
                    <span className="rounded-full border border-white/10 bg-black/15 px-2.5 py-1 text-[9px] font-bold uppercase tracking-[0.14em] text-white/35">LOCAL LIBRARY</span>
                  </div>
                  <div className="flex flex-col gap-5 p-5 sm:p-6">
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-[minmax(0,0.8fr)_minmax(0,1.2fr)]">
                      <label className="flex flex-col gap-1.5">
                        <span className="text-[10px] font-semibold uppercase tracking-wider text-white/45">{pick("Nom du jeu", "Game title")}</span>
                        <input
                          type="text"
                          value={gameName}
                          onChange={(event) => { setGameName(event.target.value); setSelectedIgdbGame(null); }}
                          placeholder={pick("Ex. : Hades II", "e.g. Hades II")}
                          className="rounded-xl border border-white/[0.08] bg-black/20 px-3.5 py-3 text-xs text-white placeholder:text-white/25 outline-none transition focus:border-white/25"
                        />
                      </label>
                      <label className="flex flex-col gap-1.5">
                        <span className="text-[10px] font-semibold uppercase tracking-wider text-white/45">{pick("Exécutable du jeu", "Game executable")}</span>
                        <div className="flex gap-2">
                          <input
                            type="text"
                            value={exePath}
                            onChange={(event) => setExePath(event.target.value)}
                            placeholder={pick("Chemin vers le fichier .exe", "Path to the .exe file")}
                            className="min-w-0 flex-1 rounded-xl border border-white/[0.08] bg-black/20 px-3.5 py-3 text-xs text-white placeholder:text-white/25 outline-none transition focus:border-white/25"
                          />
                          <button
                            type="button"
                            onClick={() => void handleBrowseExe()}
                            title={pick("Parcourir", "Browse")}
                            className="flex h-[42px] w-[46px] flex-none items-center justify-center rounded-xl border border-white/[0.08] bg-white/[0.06] text-white/75 transition hover:bg-white/[0.12] hover:text-white"
                          >
                            <FolderOpen className="h-4 w-4" />
                          </button>
                        </div>
                      </label>
                    </div>

                      <label className="flex flex-col gap-1.5">
                        <span className="text-[10px] font-semibold uppercase tracking-wider text-white/45">{pick("Dossier d'installation (pour calculer la taille)", "Installation folder (for disk size calculation)")}</span>
                        <div className="flex gap-2">
                          <input
                            type="text"
                            value={installDir}
                            onChange={(event) => setInstallDir(event.target.value)}
                            placeholder={pick("Facultatif — dossier contenant les fichiers du jeu", "Optional — folder containing the game files")}
                            className="min-w-0 flex-1 rounded-xl border border-white/[0.08] bg-black/20 px-3.5 py-3 text-xs text-white placeholder:text-white/25 outline-none transition focus:border-white/25"
                          />
                          <button
                            type="button"
                            onClick={() => void handleBrowseInstallDir()}
                            title={pick("Choisir le dossier", "Choose folder")}
                            className="flex h-[42px] w-[46px] flex-none items-center justify-center rounded-xl border border-white/[0.08] bg-white/[0.06] text-white/75 transition hover:bg-white/[0.12] hover:text-white"
                          >
                            <FolderOpen className="h-4 w-4" />
                          </button>
                        </div>
                        <span className="text-[10px] text-white/35">{pick("Si aucun dossier n'est choisi, le dossier parent de l'exécutable sera utilisé.", "If omitted, the executable's parent folder will be used.")}</span>
                      </label>

                    {/* Search metadata */}
                    <div className="rounded-2xl border border-white/[0.07] bg-black/15 p-4 sm:p-5">
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div className="flex items-center gap-2.5">
                          <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-white/[0.07]">
                            <Search className="h-4 w-4 text-white/70" />
                          </div>
                          <div>
                            <div className="text-xs font-semibold text-white">{pick("Trouver les métadonnées", "Find game metadata")}</div>
                            <div className="mt-0.5 text-[10px] text-white/40">{pick("Recherche IGDB à partir du nom du jeu ou de l'exécutable.", "Search IGDB using the game title or executable name.")}</div>
                          </div>
                        </div>
                        <button
                          type="button"
                          onClick={() => void handleSearchIgdb()}
                          disabled={igdbSearching || !igdbConfigured}
                          className="inline-flex items-center gap-2 rounded-full bg-white px-4 py-2.5 text-[11px] font-bold text-zinc-950 transition hover:bg-zinc-200 disabled:cursor-not-allowed disabled:opacity-35"
                        >
                          {igdbSearching ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Search className="h-3.5 w-3.5" />}
                          {igdbSearching ? pick("Recherche…", "Searching…") : pick("Rechercher sur IGDB", "Search IGDB")}
                        </button>
                      </div>
                      {!igdbConfigured && (
                        <p className="mt-3 text-[10px] leading-relaxed text-amber-200/75">
                          {pick("Configurez vos identifiants IGDB dans le panneau ci-dessus pour activer la recherche.", "Configure your IGDB credentials in the panel above to enable search.")}
                        </p>
                      )}
                      {igdbSearchNotice && <p className="mt-3 break-words text-[11px] text-amber-200/85">{igdbSearchNotice}</p>}

                      {igdbResults.length > 0 && (
                        <div className="mt-4 grid grid-cols-1 gap-2.5 lg:grid-cols-2">
                          {igdbResults.map((result) => {
                            const selected = selectedIgdbGame?.id === result.id;
                            const year = result.firstReleaseDate ? new Date(result.firstReleaseDate * 1000).getFullYear() : null;
                            return (
                              <button
                                key={result.id}
                                type="button"
                                aria-pressed={selected}
                                onClick={() => handleSelectIgdbGame(result)}
                                className={`flex min-w-0 items-start gap-3 rounded-2xl border p-3 text-left transition ${selected ? "border-emerald-300/45 bg-emerald-300/[0.07]" : "border-white/[0.07] bg-white/[0.025] hover:border-white/20 hover:bg-white/[0.055]"}`}
                              >
                                <div className="h-[82px] w-[58px] flex-none overflow-hidden rounded-lg bg-white/[0.06]">
                                  {result.coverUrl ? (
                                    <img src={result.coverUrl} alt="" className="h-full w-full object-cover" />
                                  ) : (
                                    <div className="flex h-full items-center justify-center"><ImageIcon className="h-5 w-5 text-white/25" /></div>
                                  )}
                                </div>
                                <div className="min-w-0 flex-1">
                                  <div className="flex items-start justify-between gap-2">
                                    <div className="min-w-0">
                                      <div className="truncate text-xs font-semibold text-white">{result.name}</div>
                                      <div className="mt-1 text-[10px] text-white/40">{[year, result.platforms.slice(0, 2).join(" · ")].filter(Boolean).join(" · ")}</div>
                                    </div>
                                    {selected && <CheckCircle2 className="h-4 w-4 flex-none text-emerald-300" />}
                                  </div>
                                  <p className="mt-2 line-clamp-2 text-[10px] leading-relaxed text-white/45">{result.summary || pick("Aucun résumé disponible.", "No summary available.")}</p>
                                  <div className="mt-2 truncate text-[9px] text-white/30">{result.genres.slice(0, 3).join(" · ")}</div>
                                </div>
                              </button>
                            );
                          })}
                        </div>
                      )}
                    </div>

                    {/* Chosen metadata */}
                    {selectedIgdbGame && (
                      <div className="rounded-2xl border border-emerald-300/20 bg-emerald-300/[0.045] p-4">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div className="flex items-center gap-2 text-xs font-semibold text-emerald-200">
                            <CheckCircle2 className="h-4 w-4" />
                            {pick("Métadonnées sélectionnées", "Selected metadata")}
                          </div>
                          {selectedIgdbGame.url && (
                            <a href={selectedIgdbGame.url} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 text-[10px] text-white/45 underline decoration-white/20 underline-offset-4 hover:text-white">
                              IGDB <ExternalLink className="h-3 w-3" />
                            </a>
                          )}
                        </div>
                        <div className="mt-3 flex flex-wrap items-start gap-3">
                          {selectedIgdbGame.coverUrl && <img src={selectedIgdbGame.coverUrl} alt="" className="h-24 w-[68px] flex-none rounded-lg object-cover" />}
                          {selectedIgdbGame.logoUrl && (
                            <div className="flex h-24 min-w-[150px] max-w-[220px] items-center justify-center rounded-xl bg-black/20 p-3">
                              <img src={selectedIgdbGame.logoUrl} alt={pick("Logo du jeu", "Game logo")} className="max-h-full max-w-full object-contain" />
                            </div>
                          )}
                          <div className="min-w-0 flex-1">
                            <div className="text-sm font-semibold text-white">{selectedIgdbGame.name}</div>
                            <div className="mt-1 text-[10px] leading-relaxed text-white/50">
                              {[selectedIgdbGame.firstReleaseDate ? new Date(selectedIgdbGame.firstReleaseDate * 1000).getFullYear() : null, selectedIgdbGame.genres.join(" · ")].filter(Boolean).join("  •  ")}
                            </div>
                            <div className="mt-1 text-[10px] leading-relaxed text-white/40">
                              {[selectedIgdbGame.developers.join(", "), selectedIgdbGame.publishers.join(", ")].filter(Boolean).join("  ·  ")}
                            </div>
                            {selectedIgdbGame.summary && <p className="mt-2 line-clamp-3 text-[10px] leading-relaxed text-white/55">{selectedIgdbGame.summary}</p>}
                          </div>
                        </div>
                        {selectedIgdbGame.artworkUrls.length > 1 && (
                          <div className="mt-3 flex gap-2 overflow-x-auto pb-1">
                            {selectedIgdbGame.artworkUrls.slice(0, 5).map((url) => (
                              <button key={url} type="button" onClick={() => setHeroUrl(url)} className={`h-14 w-24 flex-none overflow-hidden rounded-lg border transition ${heroUrl === url ? "border-white/70" : "border-white/10 opacity-70 hover:opacity-100"}`} title={pick("Utiliser comme fond Hero", "Use as Hero background")}>
                                <img src={url} alt="" className="h-full w-full object-cover" />
                              </button>
                            ))}
                          </div>
                        )}
                      </div>
                    )}

                    {/* Manual artwork overrides */}
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                      <label className="flex flex-col gap-1.5">
                        <span className="text-[10px] font-semibold uppercase tracking-wider text-white/40">{pick("Image de fond / Hero", "Hero background")}</span>
                        <div className="flex gap-2">
                          <input type="text" value={heroUrl} onChange={(event) => setHeroUrl(event.target.value)} placeholder={pick("URL ou image locale", "URL or local image")} className="min-w-0 flex-1 rounded-xl border border-white/[0.08] bg-black/20 px-3 py-2.5 text-[11px] text-white placeholder:text-white/25 outline-none focus:border-white/25" />
                          <button type="button" onClick={() => void handleBrowseImage("hero")} className="flex h-9 w-10 flex-none items-center justify-center rounded-xl bg-white/[0.07] text-white/65 hover:bg-white/[0.12]"><FolderOpen className="h-3.5 w-3.5" /></button>
                        </div>
                      </label>
                      <label className="flex flex-col gap-1.5">
                        <span className="text-[10px] font-semibold uppercase tracking-wider text-white/40">{pick("Jaquette", "Cover art")}</span>
                        <div className="flex gap-2">
                          <input type="text" value={coverUrl} onChange={(event) => setCoverUrl(event.target.value)} placeholder={pick("URL ou image locale", "URL or local image")} className="min-w-0 flex-1 rounded-xl border border-white/[0.08] bg-black/20 px-3 py-2.5 text-[11px] text-white placeholder:text-white/25 outline-none focus:border-white/25" />
                          <button type="button" onClick={() => void handleBrowseImage("cover")} className="flex h-9 w-10 flex-none items-center justify-center rounded-xl bg-white/[0.07] text-white/65 hover:bg-white/[0.12]"><FolderOpen className="h-3.5 w-3.5" /></button>
                        </div>
                      </label>
                      <label className="flex flex-col gap-1.5 sm:col-span-2">
                        <span className="text-[10px] font-semibold uppercase tracking-wider text-white/40">{pick("Logo du jeu (idéalement transparent)", "Game logo (transparent background recommended)")}</span>
                        <div className="flex items-center gap-2">
                          <input type="text" value={logoUrl} onChange={(event) => setLogoUrl(event.target.value)} placeholder={pick("URL ou image locale PNG, WebP…", "URL or local PNG, WebP image…")} className="min-w-0 flex-1 rounded-xl border border-white/[0.08] bg-black/20 px-3 py-2.5 text-[11px] text-white placeholder:text-white/25 outline-none focus:border-white/25" />
                          <button type="button" onClick={() => void handleBrowseImage("logo")} title={pick("Choisir un logo", "Choose a logo")} className="flex h-9 w-10 flex-none items-center justify-center rounded-xl bg-white/[0.07] text-white/65 hover:bg-white/[0.12]"><ImageIcon className="h-3.5 w-3.5" /></button>
                        </div>
                        <span className="text-[10px] text-white/30">{pick("Le logo apparaît dans le bandeau principal. Sans logo ou si l’image est indisponible, le nom du jeu reste affiché.", "The logo appears in the main hero. If no logo is set or its image is unavailable, the game title is shown instead.")}</span>
                      </label>
                    </div>

                    {formError && <p className="break-words text-xs text-amber-300">{formError}</p>}
                    <div className="flex flex-wrap items-center justify-between gap-3 border-t border-white/[0.07] pt-4">
                      <p className="text-[10px] text-white/30">
                        {selectedIgdbGame ? pick("Les métadonnées sélectionnées seront sauvegardées avec ce jeu.", "Selected metadata will be saved with this game.") : pick("Vous pouvez ajouter le jeu sans métadonnées et les compléter plus tard.", "You can add the game without metadata and enrich it later.")}
                      </p>
                      <button type="submit" disabled={addingGame} className="inline-flex items-center gap-2 rounded-full bg-white px-5 py-2.5 text-xs font-bold text-zinc-950 transition hover:bg-zinc-200 disabled:opacity-50">
                        {addingGame ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Plus className="h-3.5 w-3.5" />}
                        {addingGame ? pick("Ajout en cours…", "Adding…") : pick("Ajouter à la bibliothèque", "Add to library")}
                      </button>
                    </div>
                  </div>
                </form>

                {/* Existing local games */}
                {settings.custom_games.length > 0 && (
                  <section className="rounded-3xl border border-white/[0.08] bg-white/[0.035] p-4 sm:p-5">
                    <div className="mb-3 flex items-center justify-between gap-3">
                      <div>
                        <div className="text-sm font-semibold text-white">{pick("Jeux locaux", "Local games")}</div>
                        <div className="mt-0.5 text-[10px] text-white/35">{settings.custom_games.length} {pick("jeu(x) personnalisé(s)", "custom game(s)")}</div>
                      </div>
                    </div>
                    {customLogoNotice && <p className="mb-3 break-words text-[11px] text-amber-200/80">{customLogoNotice}</p>}
                    <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                      {settings.custom_games.map((cg) => (
                        <div key={cg.id} className="flex min-w-0 items-center gap-3 rounded-2xl border border-white/[0.06] bg-black/15 p-3">
                          <div className="h-[62px] w-[46px] flex-none overflow-hidden rounded-lg bg-white/[0.06]">
                            {cg.cover_url ? <img src={resolveImageSrc(cg.cover_url)} alt="" className="h-full w-full object-cover" /> : <div className="flex h-full items-center justify-center"><Gamepad2 className="h-5 w-5 text-white/25" /></div>}
                          </div>
                          <div className="min-w-0 flex-1">
                            <div className="truncate text-xs font-semibold text-white">{cg.name}</div>
                            <div className="mt-1 truncate text-[10px] text-white/35">{cg.exe_path}</div>
                            <div className="mt-1 flex flex-wrap items-center gap-1.5">
                              {cg.igdb_id && <span className="rounded-full bg-emerald-300/[0.08] px-2 py-0.5 text-[9px] font-semibold text-emerald-200/80">IGDB</span>}
                              {!!cg.igdb_genres?.length && <span className="truncate text-[9px] text-white/35">{cg.igdb_genres.slice(0, 2).join(" · ")}</span>}
                            </div>
                          <button type="button" onClick={() => openGameRpcEditor(cg.id)} className="mt-2 inline-flex items-center gap-1.5 rounded-full border border-indigo-300/20 px-2.5 py-1 text-[10px] font-semibold text-indigo-100/80 hover:bg-indigo-300/10"><Sparkles className="h-3 w-3" /> {editingRpcGameId === cg.id ? pick("Fermer RPC", "Close RPC") : pick("Personnaliser Discord RPC", "Customize Discord RPC")}</button>
                          {editingRpcGameId === cg.id && <div className="mt-3 space-y-2 rounded-xl border border-indigo-300/15 bg-indigo-300/[0.04] p-3">
                            <label className="flex items-center gap-2 text-[11px] font-medium text-white/80"><input type="checkbox" checked={rpcDraft.enabled} onChange={(e) => setRpcDraft((p) => ({ ...p, enabled: e.target.checked }))} /> {pick("Activer ce profil lorsque le jeu est lancé", "Use this profile while the game is running")}</label>
                            <label className="block space-y-1 text-[10px] text-white/55">{pick("Application ID Discord (laisser vide pour utiliser celle de Game Launcher)", "Discord Application ID (leave blank to use Game Launcher)")}
                              <input value={rpcDraft.application_id ?? ""} onChange={(e) => setRpcDraft((p) => ({ ...p, application_id: e.target.value.replace(/[^0-9]/g, "") }))} inputMode="numeric" maxLength={24} placeholder={pick("Application ID personnelle", "Your Discord Application ID")} className="w-full rounded-lg border border-white/10 bg-black/25 px-2.5 py-2 text-xs text-white outline-none focus:border-indigo-300/40" />
                            </label>
                            <div className="flex flex-wrap items-center gap-2">
                              <button type="button" disabled={!cg.igdb_id} onClick={() => suggestRpcFromIgdb(cg)} className="rounded-full border border-emerald-300/20 px-3 py-1.5 text-[10px] font-semibold text-emerald-100/80 hover:bg-emerald-300/10 disabled:cursor-not-allowed disabled:opacity-30">{pick("Générer des suggestions avec IGDB", "Generate suggestions with IGDB")}</button>
                              {!cg.igdb_id && <span className="text-[10px] text-white/35">{pick("Associez d’abord ce jeu à IGDB.", "Link this game to IGDB first.")}</span>}
                            </div>
                            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                              {([["details", "Activity details"], ["state", "State"], ["large_image_url", "Large image HTTPS URL"], ["large_text", "Large image hover text"], ["small_image_url", "Small image HTTPS URL"], ["small_text", "Small image hover text"]] as const).map(([field, label]) => <label key={field} className="space-y-1 text-[10px] text-white/50">{label}<input value={rpcDraft[field]} maxLength={field.includes("url") ? 2048 : 128} onChange={(e) => setRpcDraft((p) => ({ ...p, [field]: e.target.value }))} placeholder={field.includes("url") ? "https://example.com/image.png" : ""} className="w-full rounded-lg border border-white/10 bg-black/25 px-2.5 py-2 text-xs text-white outline-none focus:border-indigo-300/40" /></label>)}
                            </div>
                            <label className="flex items-center gap-2 text-[10px] text-white/60"><input type="checkbox" checked={rpcDraft.show_elapsed_time} onChange={(e) => setRpcDraft((p) => ({ ...p, show_elapsed_time: e.target.checked }))} /> {pick("Afficher le temps écoulé", "Show elapsed time")}</label>
                            <p className="text-[10px] leading-relaxed text-white/35">{pick("Utilisez des URL HTTPS publiques. Les images doivent être accessibles par Discord.", "Use public HTTPS image URLs. Images must be accessible to Discord.")}</p>
                            {rpcNotice && <p className="break-words text-[10px] text-emerald-200/80">{rpcNotice}</p>}
                            <button type="button" disabled={rpcSaving} onClick={() => void saveGameRpcProfile(cg.id)} className="rounded-full bg-white px-3 py-1.5 text-[10px] font-bold text-zinc-950 disabled:opacity-50">{rpcSaving ? pick("Enregistrement…", "Saving…") : pick("Enregistrer le profil", "Save profile")}</button>
                          </div>}
                          </div>
                          <div className="flex flex-none items-center gap-1">
                            <button type="button" onClick={() => void handleBrowseExistingGameLogo(cg.id)} title={cg.logo_url ? pick("Modifier le logo", "Change logo") : pick("Ajouter un logo", "Add logo")} className="flex h-8 w-8 items-center justify-center rounded-full text-white/45 transition hover:bg-white/[0.08] hover:text-white">
                              <ImageIcon className="h-3.5 w-3.5" />
                            </button>
                            {cg.logo_url && (
                              <button type="button" onClick={() => void handleClearExistingGameLogo(cg.id)} title={pick("Retirer le logo personnalisé", "Remove custom logo")} className="flex h-8 w-8 items-center justify-center rounded-full text-white/35 transition hover:bg-white/[0.08] hover:text-white">
                                <X className="h-3.5 w-3.5" />
                              </button>
                            )}
                            <button type="button" onClick={() => void onRemoveCustomGame(cg.id)} title={pick("Supprimer", "Remove")} className="flex h-8 w-8 items-center justify-center rounded-full text-white/35 transition hover:bg-rose-400/10 hover:text-rose-200">
                              <Trash2 className="h-3.5 w-3.5" />
                            </button>
                          </div>
                        </div>
                      ))}
                    </div>
                  </section>
                )}
              </div>
            )}

            {tab === "appearance" && (
              <div className="flex flex-col gap-5 pb-6">
                {/* Palette & Visual Atmosphere */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
                  <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                    {pick(
                      "Couleurs & Atmosphère",
                      "Colors & Atmosphere",
                      "Colores y Atmósfera",
                      "Farben & Atmosphäre"
                    )}
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Palette des graphiques d'activité",
                          "Activity charts palette",
                          "Paleta de gráficos de actividad",
                          "Farbpalette für Aktivitätsdiagramme"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Appliquée aux barres et calendriers d'activité",
                          "Applied to activity bars and heatmaps",
                          "Aplicada a barras y calendarios de actividad",
                          "Wird auf Balken und Aktivitätskalender angewendet"
                        )}
                      </div>
                    </div>

                    <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                      {PALETTES.map((p) => {
                        const on = (settings.accent_palette ?? "mono") === p.id;
                        return (
                          <button
                            key={p.id}
                            type="button"
                            onClick={() =>
                              void onUpdatePreferences({ accent_palette: p.id })
                            }
                            className={`flex items-center gap-2.5 rounded-xl p-2 pr-3 text-xs font-semibold transition ${
                              on
                                ? "bg-white/15 ring-1 ring-white/70 text-white"
                                : "bg-white/[0.05] text-white/70 hover:bg-white/10"
                            }`}
                          >
                            <span className="grid h-7 w-7 flex-none grid-cols-2 overflow-hidden rounded-lg">
                              {p.sw.map((c) => (
                                <i key={c} style={{ background: c }} />
                              ))}
                            </span>
                            <span>{p.label}</span>
                            {on && <Check className="w-3.5 h-3.5 ml-auto" />}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Intensité du verre (liste de jeux)",
                          "Glass intensity (game list)",
                          "Intensidad del cristal (lista de juegos)",
                          "Glas-Intensität (Spieleliste)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Transparence et contraste des cartes à droite de l'accueil",
                          "Transparency and contrast of home right-side cards",
                          "Transparencia y contraste de las tarjetas a la derecha del inicio",
                          "Transparenz und Kontrast der Karten rechts auf der Startseite"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {(
                        [
                          ["subtle", pick("Subtil", "Subtle", "Sutil", "Dezent")],
                          ["normal", pick("Normal", "Normal", "Normal", "Normal")],
                          ["strong", pick("Prononcé", "Strong", "Intenso", "Kräftig")],
                        ] as [GlassIntensity, string][]
                      ).map(([id, label]) => {
                        const on = (settings.glass_intensity ?? "normal") === id;
                        return (
                          <button
                            key={id}
                            type="button"
                            onClick={() =>
                              void onUpdatePreferences({ glass_intensity: id })
                            }
                            className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {label}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Vignette d'arrière-plan (Hero)",
                          "Background vignette (Hero)",
                          "Viñeta de fondo (Hero)",
                          "Hintergrund-Vignette (Hero)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Contrôle l'assombrissement du fond pour la lisibilité du logo",
                          "Controls background darkening for logo readability",
                          "Controla el oscurecimiento del fondo para legibilidad del logo",
                          "Steuert die Hintergrundabdunklung für bessere Lesbarkeit"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {(
                        [
                          ["light", pick("Légère", "Light", "Ligera", "Leicht")],
                          ["normal", pick("Normale", "Normal", "Normal", "Normal")],
                          ["dark", pick("Sombre", "Dark", "Oscura", "Dunkel")],
                        ] as [HeroVignette, string][]
                      ).map(([id, label]) => {
                        const on = (settings.hero_vignette ?? "normal") === id;
                        return (
                          <button
                            key={id}
                            type="button"
                            onClick={() =>
                              void onUpdatePreferences({ hero_vignette: id })
                            }
                            className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {label}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Nombre de jeux dans le dock rapide",
                          "Games count in quick dock",
                          "Número de juegos en el dock rápido",
                          "Anzahl Spiele im Schnell-Dock"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Inclut automatiquement tous vos favoris (jusqu'à 16) puis les jeux récents",
                          "Automatically includes all favorites (up to 16) then recent games",
                          "Incluye automáticamente todos tus favoritos (hasta 16) y luego recientes",
                          "Enthält automatisch alle Favoriten (bis 16) und dann letzte Spiele"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {[6, 8, 10, 12, 16].map((count) => {
                        const on = (settings.right_list_count ?? 6) === count;
                        return (
                          <button
                            key={count}
                            type="button"
                            onClick={() =>
                              void onUpdatePreferences({ right_list_count: count })
                            }
                            className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {count}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                </div>

                {/* Interface Elements */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
                  <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                    {pick(
                      "Éléments de l'interface",
                      "Interface elements",
                      "Elementos de la interfaz",
                      "Oberflächenelemente"
                    )}
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Dock de jeux rapide (en haut)",
                          "Quick game dock (top)",
                          "Dock rápido de juegos (arriba)",
                          "Schnell-Spiele-Dock (oben)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Accès rapide à vos jeux favoris et récents en haut à droite",
                          "Quick access to favorite and recent games at top right",
                          "Acceso rápido a juegos favoritos y recientes arriba a la derecha",
                          "Schnellzugriff auf Favoriten und letzte Spiele oben rechts"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.show_favorites_bar ?? true}
                      label={pick(
                        "Afficher le dock de jeux rapide",
                        "Show quick game dock",
                        "Mostrar dock rápido de juegos",
                        "Schnell-Spiele-Dock anzeigen"
                      )}
                      onChange={(next) =>
                        void onUpdatePreferences({ show_favorites_bar: next })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Pilule profil Steam (en haut)",
                          "Steam profile pill (top)",
                          "Píldora de perfil Steam (arriba)",
                          "Steam-Profil-Pille (oben)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Affiche votre avatar et statut Steam en ligne",
                          "Shows your Steam avatar and online status",
                          "Muestra tu avatar y estado de Steam en línea",
                          "Zeigt deinen Steam-Avatar und Online-Status"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.show_profile_pill ?? true}
                      label={pick(
                        "Afficher le profil Steam",
                        "Show Steam profile",
                        "Mostrar perfil Steam",
                        "Steam-Profil anzeigen"
                      )}
                      onChange={(next) =>
                        void onUpdatePreferences({ show_profile_pill: next })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Dock amis Steam (à droite)",
                          "Steam friends dock (right)",
                          "Dock de amigos Steam (derecha)",
                          "Steam-Freunde-Dock (rechts)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Affiche la pilule verticale des amis connectés",
                          "Shows the vertical pill of online friends",
                          "Muestra la píldora vertical de amigos conectados",
                          "Zeigt die vertikale Leiste der Online-Freunde"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.show_friends ?? true}
                      label={pick(
                        "Afficher le dock amis Steam",
                        "Show Steam friends dock",
                        "Mostrar dock de amigos Steam",
                        "Steam-Freunde-Dock anzeigen"
                      )}
                      onChange={(next) =>
                        void onUpdatePreferences({ show_friends: next })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Mode Low-End / Performance (sans animations)",
                          "Low-End / Performance Mode (no animations)",
                          "Modo Bajo Consumo / Rendimiento (sin animaciones)",
                          "Low-End / Performance-Modus (ohne Animationen)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Coupe toutes les animations (Framer Motion, survols, flous) pour les petits PC portables",
                          "Disables all animations (Framer Motion, hover transitions, blur) for low-end laptops",
                          "Desactiva todas las animaciones y desenfoques para portátiles modestos",
                          "Deaktiviert alle Animationen und Unschärfe-Effekte für schwächere Laptops"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.reduced_motion ?? false}
                      label={pick(
                        "Mode Low-End / Performance",
                        "Low-End / Performance Mode",
                        "Modo Bajo Consumo",
                        "Low-End-Modus"
                      )}
                      onChange={(next) =>
                        void onUpdatePreferences({ reduced_motion: next })
                      }
                    />
                  </div>
                </div>
              </div>
            )}

            {tab === "system" && (
              <div className="flex flex-col gap-5 pb-6">
                {/* Startup & background behavior */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-4">
                  <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                    {pick("Démarrage & arrière-plan", "Startup & background", "Inicio y segundo plano", "Start & Hintergrund")}
                  </div>
                  <div className="flex flex-wrap items-center justify-between gap-4">
                    <div className="max-w-3xl">
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Lancer Game Launcher à l'ouverture de session",
                          "Launch Game Launcher at login",
                          "Iniciar Game Launcher al iniciar sesión",
                          "Game Launcher bei der Anmeldung starten"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Démarre automatiquement avec votre session et reste masqué jusqu'à ce que vous ouvriez l'icône.",
                          "Starts with your session and stays hidden until you open it from its tray icon.",
                          "Se inicia con tu sesión y permanece oculto hasta que lo abras desde su icono.",
                          "Startet mit deiner Sitzung und bleibt verborgen, bis du es über das Symbol öffnest."
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={autostartEnabled}
                      disabled={autostartLoading}
                      label={pick("Lancer Game Launcher à l'ouverture de session", "Launch Game Launcher at login", "Iniciar Game Launcher al iniciar sesión", "Game Launcher bei der Anmeldung starten")}
                      onChange={(next) => void handleAutostartChange(next)}
                    />
                  </div>
                  {autostartNotice && (
                    <p className="text-xs text-amber-300 break-words">{autostartNotice}</p>
                  )}
                  <div className="border-t border-white/10 pt-4">
                    <div className="text-sm font-semibold text-white">
                      {pick("Fonctionnement en arrière-plan", "Background behavior", "Funcionamiento en segundo plano", "Hintergrundbetrieb")}
                    </div>
                    <div className="text-xs text-white/50 mt-0.5">
                      {pick(
                        "Fermer la fenêtre masque Game Launcher : il reste actif dans la barre des menus de macOS ou la zone de notification de Windows. Cliquez sur l'icône pour le rouvrir ; utilisez « Quitter » dans son menu pour fermer complètement l'application.",
                        "Closing the window hides Game Launcher: it keeps running in the macOS menu bar or Windows notification area. Click the icon to reopen it, or use Quit in its menu to fully exit.",
                        "Al cerrar la ventana, Game Launcher permanece activo en la barra de menús de macOS o el área de notificación de Windows. Pulsa el icono para abrirlo o usa Salir para cerrar la aplicación.",
                        "Beim Schließen des Fensters bleibt Game Launcher in der macOS-Menüleiste oder im Windows-Infobereich aktiv. Klicke zum Öffnen auf das Symbol oder wähle Beenden, um die App vollständig zu schließen."
                      )}
                    </div>
                  </div>
                </div>

                {/* Language Selector */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-wrap items-center justify-between gap-4">
                  <div>
                    <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                      {pick("Langue", "Language", "Idioma", "Sprache")}
                    </div>
                    <div className="text-xs text-white/50 mt-1">
                      {pick(
                        "Langue de l'interface de Game Launcher",
                        "Game Launcher interface language",
                        "Idioma de la interfaz de Game Launcher",
                        "Sprache der Game Launcher-Oberfläche"
                      )}
                    </div>
                  </div>
                  <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                    {LANGUAGE_OPTIONS.map((opt) => {
                      const on = lang === opt.id;
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          onClick={() => void onUpdatePreferences({ language: opt.id })}
                          className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                            on
                              ? "bg-white text-zinc-950"
                              : "text-white/65 hover:text-white"
                          }`}
                        >
                          {opt.label}
                        </button>
                      );
                    })}
                  </div>
                </div>

                {/* Library & Launch Behavior */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
                  <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                    {pick("Bibliothèque & Lancement", "Library & Launch", "Biblioteca y Lanzamiento", "Bibliothek & Start")}
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick("Tri par défaut des jeux", "Default game sorting", "Orden predeterminado de juegos", "Standardsortierung der Spiele")}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick("Ordre d'affichage utilisé sur l'accueil et la grille", "Display order used on home and the grid", "Orden usado en inicio y en la cuadrícula", "Reihenfolge auf Startseite und Raster")}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {(
                        [
                          ["recent", pick("Récents", "Recent", "Recientes", "Zuletzt")],
                          ["playtime", pick("Temps", "Time", "Tiempo", "Spielzeit")],
                          ["name", "A–Z"],
                          ["size", pick("Taille", "Size", "Tamaño", "Größe")],
                        ] as [LibrarySortMode, string][]
                      ).map(([id, label]) => {
                        const on = (settings.default_sort ?? "recent") === id;
                        return (
                          <button
                            key={id}
                            type="button"
                            onClick={() =>
                              void onUpdatePreferences({ default_sort: id })
                            }
                            className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {label}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Masquer les jeux jamais lancés (liste rapide)",
                          "Hide unplayed games (quick list)",
                          "Ocultar juegos nunca jugados (lista rápida)",
                          "Ungespielte Spiele ausblenden (Schnellliste)"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Conserve uniquement vos jeux actifs à droite de l'accueil",
                          "Keeps only your active games on the right of home",
                          "Mantiene solo tus juegos activos a la derecha del inicio",
                          "Zeigt rechts auf der Startseite nur aktive Spiele"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.hide_unplayed_quick ?? false}
                      label={pick(
                        "Masquer les jeux jamais lancés",
                        "Hide unplayed games",
                        "Ocultar juegos nunca jugados",
                        "Ungespielte Spiele ausblenden"
                      )}
                      onChange={(next) =>
                        void onUpdatePreferences({ hide_unplayed_quick: next })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Réduire le launcher au lancement d'un jeu",
                          "Minimize launcher on game launch",
                          "Minimizar el launcher al iniciar un juego",
                          "Launcher beim Spielstart minimieren"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Minimise automatiquement la fenêtre quand vous cliquez sur JOUER",
                          "Automatically minimizes the window when you click PLAY",
                          "Minimiza automáticamente la ventana al pulsar JUGAR",
                          "Minimiert das Fenster automatisch beim Klick auf SPIELEN"
                        )}
                      </div>
                    </div>
                    <CorbelSwitch
                      on={settings.minimize_on_launch ?? false}
                      label={pick(
                        "Réduire au lancement",
                        "Minimize on launch",
                        "Minimizar al iniciar",
                        "Beim Start minimieren"
                      )}
                      onChange={(next) =>
                        void onUpdatePreferences({ minimize_on_launch: next })
                      }
                    />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Fréquence de détection des jeux actifs",
                          "Active game detection frequency",
                          "Frecuencia de detección de juegos activos",
                          "Erkennungsfrequenz aktiver Spiele"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Intervalle de vérification des processus en cours",
                          "Check interval for running processes",
                          "Intervalo de comprobación de procesos activos",
                          "Prüfintervall für laufende Prozesse"
                        )}
                      </div>
                    </div>
                    <div className="inline-flex rounded-full bg-white/[0.06] p-1 gap-1">
                      {[3, 5, 10].map((sec) => {
                        const on = (settings.process_poll_secs ?? 3) === sec;
                        return (
                          <button
                            key={sec}
                            type="button"
                            onClick={() =>
                              void onUpdatePreferences({ process_poll_secs: sec })
                            }
                            className={`px-3.5 h-7 rounded-full text-xs font-semibold transition ${
                              on
                                ? "bg-white text-zinc-950"
                                : "text-white/65 hover:text-white"
                            }`}
                          >
                            {sec}s
                          </button>
                        );
                      })}
                    </div>
                  </div>
                </div>

                {/* Navigation à la manette */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-4">
                  <div className="flex items-center justify-between gap-4">
                    <div className="flex min-w-0 items-start gap-3">
                      <div className="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-white/[0.08]">
                        <Gamepad2 className="h-4 w-4 text-white/80" />
                      </div>
                      <div className="min-w-0">
                        <div className="text-sm font-semibold text-white">
                          {pick("Navigation à la manette", "Gamepad navigation", "Navegación con mando", "Gamepad-Navigation")}
                        </div>
                        <div className="mt-0.5 text-xs text-white/50">
                          {pick(
                            "Manettes Xbox, PlayStation et Switch (mode standard) : croix directionnelle ou stick gauche pour naviguer, bouton du bas pour valider, bouton de droite pour revenir, LB/RB pour changer d’onglet. Fonctionne lorsque l’application est au premier plan.",
                            "Xbox, PlayStation and Switch controllers (standard mapping): D-pad or left stick to navigate, bottom button to select, right button to go back, LB/RB to change tabs. Works while the app is focused.",
                            "Mandos Xbox, PlayStation y Switch (modo estándar): cruceta o stick izquierdo para navegar, botón inferior para confirmar, botón derecho para volver y LB/RB para cambiar de pestaña.",
                            "Xbox-, PlayStation- und Switch-Controller (Standardbelegung): Steuerkreuz oder linker Stick zum Navigieren, untere Taste zum Bestätigen, rechte Taste für Zurück und LB/RB zum Tabwechsel."
                          )}
                        </div>
                      </div>
                    </div>
                    <CorbelSwitch
                      on={gamepadNavigationEnabled}
                      label={pick("Activer la navigation à la manette", "Enable gamepad navigation", "Activar navegación con mando", "Gamepad-Navigation aktivieren")}
                      onChange={onGamepadNavigationChange}
                    />
                  </div>
                  <div className="flex items-center justify-between border-t border-white/10 pt-3 text-xs">
                    <span className="text-white/45">{pick("Déplacement", "Movement", "Movimiento", "Bewegung")}</span>
                    <span className="rounded-full bg-white/[0.08] px-3 py-1 font-medium text-white/75">
                      {pick("Croix directionnelle / Stick gauche", "D-pad / Left stick", "Cruceta / Stick izquierdo", "Steuerkreuz / Linker Stick")}
                    </span>
                  </div>
                </div>

                {/* Intégrations Discord */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                      {pick(
                        "Intégrations Discord",
                        "Discord Integrations",
                        "Integraciones de Discord",
                        "Discord-Integrationen"
                      )}
                    </div>
                    {rpcStatus && (
                      <span
                        className={`px-2.5 py-0.5 rounded-full text-[11px] font-medium ${
                          rpcStatus.connected
                            ? "bg-emerald-500/15 text-emerald-300"
                            : "bg-white/[0.08] text-white/60"
                        }`}
                      >
                        {rpcStatus.status}
                      </span>
                    )}
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Discord Rich Presence intégré",
                          "Built-in Discord Rich Presence",
                          "Discord Rich Presence integrado",
                          "Integrierte Discord Rich Presence"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Partage votre jeu et votre activité Game Launcher sur Discord uniquement si activé.",
                          "Shares your game and Game Launcher activity on Discord only when enabled.",
                          "Comparte tu juego y actividad de Game Launcher en Discord solo si está activado.",
                          "Teilt dein Spiel und deine Game Launcher-Aktivität auf Discord nur, wenn aktiviert."
                        )}
                      </div>
                    </div>
                    <label className="inline-flex items-center gap-2 text-xs text-white/75 shrink-0 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={discordEnabled}
                        onChange={(e) => setDiscordEnabled(e.target.checked)}
                        className="accent-white"
                      />
                      {discordEnabled
                        ? pick("Activé", "Enabled", "Activado", "Aktiviert")
                        : pick("Désactivé", "Disabled", "Desactivado", "Deaktiviert")}
                    </label>
                  </div>

                  <div className="flex flex-col gap-1.5">
                    <label className="text-xs font-medium text-white/75">{pick("Application ID Discord par défaut", "Default Discord Application ID")}</label>
                    <input type="text" inputMode="numeric" value={discordClientId} onChange={(e) => setDiscordClientId(e.target.value.replace(/[^0-9]/g, ""))} maxLength={24} placeholder={pick("Vide = application Game Launcher", "Empty = Game Launcher application")} className="h-9 px-3.5 rounded-xl bg-white/[0.06] border border-white/10 text-xs text-white placeholder:text-white/30 focus:outline-none focus:border-white/30 transition" />
                    <p className="text-[10px] text-white/35">{pick("Un Application ID personnalisé peut aussi être défini individuellement dans chaque jeu local.", "A custom Application ID can also be set separately for each local game.")}</p>
                  </div>

                  <div className="flex items-center justify-between gap-4 border-t border-white/10 pt-4">
                    <div><div className="text-sm font-semibold text-white">{pick("Afficher le RPC quand aucun jeu ne tourne", "Show Rich Presence when no game is running")}</div><div className="text-xs text-white/45">{pick("Affiche Game Launcher dans Discord lorsque vous êtes dans la bibliothèque.", "Show Game Launcher on Discord while browsing your library.")}</div></div>
                    <CorbelSwitch on={discordShowIdle} label={pick("RPC au repos", "Idle Rich Presence")} onChange={setDiscordShowIdle} />
                  </div>

                  <div className="flex items-center justify-between gap-4 border-t border-white/10 pt-4">
                    <div><div className="text-sm font-semibold text-white">{pick("Limiter le RPC à certains jeux", "Only show Rich Presence for selected games")}</div><div className="text-xs text-white/45">{pick("Les autres jeux ne publieront aucune présence Discord.", "Other games will not publish a Discord presence.")}</div></div>
                    <CorbelSwitch on={discordOnlySelected} label={pick("Jeux sélectionnés uniquement", "Selected games only")} onChange={setDiscordOnlySelected} />
                  </div>
                  {discordOnlySelected && <><div className="grid grid-cols-1 gap-2 rounded-xl border border-white/10 bg-black/15 p-3 sm:grid-cols-2">{games.map((game) => <label key={game.id} className="flex min-w-0 items-center gap-2 text-xs text-white/70"><input type="checkbox" checked={discordSelectedGames.includes(game.id)} onChange={(e) => setDiscordSelectedGames((current) => e.target.checked ? [...current, game.id] : current.filter((id) => id !== game.id))} className="accent-white" /><span className="truncate">{game.name}</span></label>)}{games.length === 0 && <p className="text-xs text-white/40">{pick("Aucun jeu détecté dans la bibliothèque.", "No games found in the library.")}</p>}</div>{discordSelectedGames.length === 0 && <p className="text-[10px] text-amber-200/80">{pick("Aucun jeu sélectionné : le RPC restera masqué pour tous les jeux.", "No games selected: Rich Presence will stay hidden for every game.")}</p>}</>}

                  <div className="flex flex-col gap-1.5">
                    <label className="text-xs font-medium text-white/75">
                      {pick(
                        "URL Webhook Discord (envoi clips 1 clic)",
                        "Discord Webhook URL (1-click clip sharing)",
                        "URL Webhook de Discord (envío de clips en 1 clic)",
                        "Discord-Webhook-URL (1-Klick-Clip-Versand)"
                      )}
                    </label>
                    <input
                      type="url"
                      value={webhookUrl}
                      onChange={(e) => setWebhookUrl(e.target.value)}
                      placeholder="https://discord.com/api/webhooks/..."
                      className="h-9 px-3.5 rounded-xl bg-white/[0.06] border border-white/10 text-xs text-white placeholder:text-white/30 focus:outline-none focus:border-white/30 transition"
                    />
                  </div>

                  <div className="flex justify-end">
                    <button
                      type="button"
                      disabled={savingDiscord}
                      onClick={async () => {
                        setSavingDiscord(true);
                        try {
                          await onUpdateDiscordSettings(discordEnabled, discordClientId, webhookUrl, discordShowIdle, discordOnlySelected, discordSelectedGames);
                          const st = await api.getDiscordRpcStatus();
                          setRpcStatus(st);
                        } finally {
                          setSavingDiscord(false);
                        }
                      }}
                      className="inline-flex items-center gap-1.5 px-4 py-2 rounded-full bg-white text-zinc-950 font-semibold text-xs hover:bg-zinc-100 transition disabled:opacity-50"
                    >
                      <Check className="w-3.5 h-3.5" />
                      <span>
                        {savingDiscord
                          ? pick(
                              "Enregistrement...",
                              "Saving...",
                              "Guardando...",
                              "Speichern..."
                            )
                          : pick(
                              "Enregistrer Discord",
                              "Save Discord settings",
                              "Guardar Discord",
                              "Discord speichern"
                            )}
                      </span>
                    </button>
                  </div>
                </div>

                {/* Plateformes & Maintenance */}
                <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
                  <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
                    {pick(
                      "Plateformes & Maintenance",
                      "Platforms & Maintenance",
                      "Plataformas y Mantenimiento",
                      "Plattformen & Wartung"
                    )}
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-4">
                    <div className="min-w-0">
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Installation Steam détectée",
                          "Detected Steam installation",
                          "Instalación de Steam detectada",
                          "Erkannte Steam-Installation"
                        )}
                      </div>
                      <div className="text-xs text-white/55 mt-0.5 truncate">
                        {steamPath ??
                          pick("Non détecté", "Not detected", "No detectado", "Nicht erkannt")}
                        {steamGamesCount > 0
                          ? ` · ${steamGamesCount} ${pick("jeux", "games", "juegos", "Spiele")}`
                          : ""}
                        {profile
                          ? ` · ${pick("Compte actif", "Active account", "Cuenta activa", "Aktives Konto")} : ${profile.persona_name}`
                          : ""}
                      </div>
                    </div>
                    <button
                      onClick={onRescanSteam}
                      className="shrink-0 inline-flex items-center gap-1.5 px-4 py-2 rounded-full bg-white text-zinc-950 font-semibold text-xs hover:bg-zinc-100 transition"
                    >
                      <RefreshCw className="w-3.5 h-3.5" />
                      <span>{pick("Rescanner", "Rescan", "Reescanear", "Neu scannen")}</span>
                    </button>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div className="min-w-0">
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Installation Epic Games détectée",
                          "Detected Epic Games installation",
                          "Instalación de Epic Games detectada",
                          "Erkannte Epic Games-Installation"
                        )}
                      </div>
                      <div className="text-xs text-white/55 mt-0.5 truncate">
                        {epicPath ??
                          pick("Non détecté", "Not detected", "No detectado", "Nicht erkannt")}
                        {epicPath
                          ? ` · ${epicGamesCount} ${pick("jeu(x) détecté(s)", "game(s) detected", "juego(s) detectado(s)", "Spiel(e) erkannt")}`
                          : ""}
                      </div>
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div className="min-w-0">
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Autres launchers PC (Riot, Battle.net, Ubisoft, EA, GOG, Xbox)",
                          "Other PC launchers (Riot, Battle.net, Ubisoft, EA, GOG, Xbox)",
                          "Otros launchers de PC (Riot, Battle.net, Ubisoft, EA, GOG, Xbox)",
                          "Andere PC-Launcher (Riot, Battle.net, Ubisoft, EA, GOG, Xbox)"
                        )}
                      </div>
                      <div className="text-xs text-white/55 mt-0.5 truncate">
                        {otherPlatformsList.length > 0
                          ? otherPlatformsList
                              .map((p) => `${p.label} (${p.count})`)
                              .join(" · ")
                          : pick(
                              "Aucun jeu tiers détecté",
                              "No third-party games detected",
                              "No se detectaron juegos de terceros",
                              "Keine Drittanbieter-Spiele erkannt"
                            )}
                      </div>
                    </div>
                  </div>

                  <div className="border-t border-white/10 pt-4">
                    <LauncherDiagnosticsPanel />
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Fonds d'écran personnalisés",
                          "Custom wallpapers",
                          "Fondos de pantalla personalizados",
                          "Benutzerdefinierte Hintergründe"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {customHeroCount > 0
                          ? pick(
                              `${customHeroCount} fond(s) personnalisé(s) enregistré(s)`,
                              `${customHeroCount} custom wallpaper(s) saved`,
                              `${customHeroCount} fondo(s) personalizado(s) guardado(s)`,
                              `${customHeroCount} benutzerdefinierte(r) Hintergrund(e) gespeichert`
                            )
                          : pick(
                              "Aucun fond personnalisé enregistré",
                              "No custom wallpapers saved",
                              "No hay fondos personalizados guardados",
                              "Keine benutzerdefinierten Hintergründe gespeichert"
                            )}
                      </div>
                    </div>
                    <button
                      type="button"
                      disabled={customHeroCount === 0}
                      onClick={() => void onResetCustomHeroes()}
                      className="inline-flex items-center gap-1.5 px-4 py-2 rounded-full bg-white/[0.08] hover:bg-white/[0.15] text-xs font-semibold text-white transition disabled:opacity-40"
                    >
                      <RotateCcw className="w-3.5 h-3.5" />
                      <span>{pick("Réinitialiser", "Reset", "Restablecer", "Zurücksetzen")}</span>
                    </button>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Données & configuration locale",
                          "Local data & configuration",
                          "Datos y configuración local",
                          "Lokale Daten & Konfiguration"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Ouvrir le dossier contenant settings.json et vos journaux",
                          "Open the folder containing settings.json and logs",
                          "Abrir la carpeta con settings.json y registros",
                          "Ordner mit settings.json und Protokollen öffnen"
                        )}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => void api.openAppDataFolder()}
                      className="inline-flex items-center gap-1.5 px-4 py-2 rounded-full bg-white/[0.08] hover:bg-white/[0.15] text-xs font-semibold text-white transition"
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                      <span>
                        {pick(
                          "Ouvrir le dossier",
                          "Open folder",
                          "Abrir carpeta",
                          "Ordner öffnen"
                        )}
                      </span>
                    </button>
                  </div>

                  <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold text-white">
                        {pick(
                          "Désinstaller Game Launcher",
                          "Uninstall Game Launcher",
                          "Desinstalar Game Launcher",
                          "Game Launcher deinstallieren"
                        )}
                      </div>
                      <div className="text-xs text-white/50 mt-0.5">
                        {pick(
                          "Supprime les données locales et désinstalle l'application",
                          "Removes local data and uninstalls the application",
                          "Elimina los datos locales y desinstala la aplicación",
                          "Löscht lokale Daten und deinstalliert die Anwendung"
                        )}
                      </div>
                    </div>
                    {confirmUninstall ? (
                      <div className="flex items-center gap-2">
                        <button
                          type="button"
                          onClick={() => setConfirmUninstall(false)}
                          className="px-3.5 py-2 rounded-full bg-white/[0.08] hover:bg-white/[0.15] text-xs font-medium text-white/80 transition"
                        >
                          {pick("Annuler", "Cancel", "Cancelar", "Abbrechen")}
                        </button>
                        <button
                          type="button"
                          onClick={() => void api.uninstallApp()}
                          className="inline-flex items-center gap-1.5 px-4 py-2 rounded-full bg-rose-500 hover:bg-rose-400 text-xs font-semibold text-white transition"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                          <span>
                            {pick(
                              "Confirmer la désinstallation",
                              "Confirm uninstall",
                              "Confirmar desinstalación",
                              "Deinstallation bestätigen"
                            )}
                          </span>
                        </button>
                      </div>
                    ) : (
                      <button
                        type="button"
                        onClick={() => setConfirmUninstall(true)}
                        className="inline-flex items-center gap-1.5 px-4 py-2 rounded-full bg-rose-500/15 hover:bg-rose-500/25 text-xs font-semibold text-rose-300 border border-rose-500/25 transition"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                        <span>
                          {pick(
                            "Désinstaller",
                            "Uninstall",
                            "Desinstalar",
                            "Deinstallieren"
                          )}
                        </span>
                      </button>
                    )}
                  </div>
                </div>
              </div>
            )}

            {tab === "about" && (
              <div className="flex flex-col gap-5 pb-6">
                <section className="rounded-3xl border border-white/[0.09] bg-gradient-to-br from-white/[0.075] via-white/[0.04] to-transparent p-6 sm:p-7 flex flex-col gap-5">
                  <div className="flex flex-wrap items-start justify-between gap-4">
                    <div className="flex items-start gap-3">
                      <div className="flex h-11 w-11 items-center justify-center rounded-2xl bg-white/[0.08] border border-white/10">
                        <Gamepad2 className="h-5 w-5 text-white/85" />
                      </div>
                      <div>
                        <h3 className="text-base font-semibold text-white">Game Launcher</h3>
                        <p className="mt-1 text-xs text-white/45">
                          {pick("Votre bibliothèque de jeux, vos sessions et vos outils réunis.", "Your game library, sessions and tools in one place.")}
                        </p>
                      </div>
                    </div>
                    <div className="rounded-2xl border border-white/10 bg-black/20 px-4 py-3 min-w-[148px]">
                      <div className="text-[10px] uppercase tracking-wider font-semibold text-white/40">
                        {pick("Version actuelle", "Current version")}
                      </div>
                      <div className="mt-1 text-xl font-bold tracking-tight text-white tabular-nums">
                        {appVersion ? `v${appVersion}` : "—"}
                      </div>
                    </div>
                  </div>

                  <div className="flex flex-wrap items-center gap-3">
                    <button
                      type="button"
                      disabled={checkingAboutUpdate}
                      onClick={async () => {
                        setCheckingAboutUpdate(true);
                        setAboutUpdateError(null);
                        try {
                          const result = await onCheckForUpdate();
                          setAboutUpdate(result);
                        } catch (error) {
                          setAboutUpdate(null);
                          setAboutUpdateError(String(error));
                        } finally {
                          setCheckingAboutUpdate(false);
                        }
                      }}
                      className="inline-flex items-center gap-2 rounded-full bg-white px-4 py-2.5 text-xs font-semibold text-zinc-950 transition hover:bg-zinc-200 disabled:opacity-50"
                    >
                      <RefreshCw className={`h-3.5 w-3.5 ${checkingAboutUpdate ? "animate-spin" : ""}`} />
                      {checkingAboutUpdate
                        ? pick("Recherche en cours…", "Checking…")
                        : pick("Rechercher une mise à jour", "Check for updates")}
                    </button>
                    <button
                      type="button"
                      onClick={() => openAboutUrl("https://github.com/LeNomade75/game-launcher/releases")}
                      className="inline-flex items-center gap-1.5 text-xs text-white/55 underline decoration-white/20 underline-offset-4 hover:text-white"
                    >
                      {pick("Toutes les versions", "All releases")}
                      <ExternalLink className="h-3 w-3" />
                    </button>
                  </div>

                  {aboutUpdateError && (
                    <div role="alert" className="rounded-xl border border-amber-400/15 bg-amber-400/[0.06] px-4 py-3 text-xs text-amber-200/90">
                      {pick("Recherche impossible :", "Update check failed:")} {aboutUpdateError}
                    </div>
                  )}

                  {aboutOpenError && (
                    <div role="alert" className="rounded-xl border border-amber-400/15 bg-amber-400/[0.06] px-4 py-3 text-xs text-amber-200/90">
                      {pick("Impossible d’ouvrir le lien :", "Could not open link:")} {aboutOpenError}
                    </div>
                  )}

                  {(aboutUpdate ?? availableUpdate) && (
                    <div className="rounded-2xl border border-white/[0.09] bg-black/20 p-4 flex flex-col gap-3">
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                          <div className="text-sm font-semibold text-white">
                            {(aboutUpdate ?? availableUpdate)!.update_available
                              ? pick("Nouvelle version disponible", "A new version is available")
                              : pick("Vous utilisez la dernière version", "You're up to date")}
                          </div>
                          <div className="mt-1 text-xs text-white/45">
                            {pick("Dernière version publiée :", "Latest published version:")} v{(aboutUpdate ?? availableUpdate)!.latest_version}
                          </div>
                        </div>
                        {(aboutUpdate ?? availableUpdate)!.update_available && (
                          <span className="rounded-full border border-emerald-400/20 bg-emerald-400/[0.08] px-3 py-1 text-[10px] font-semibold text-emerald-300">
                            {pick("Mise à jour", "Update")}
                          </span>
                        )}
                      </div>
                      {(aboutUpdate ?? availableUpdate)!.notes && (
                        <p className="whitespace-pre-wrap text-xs leading-relaxed text-white/55 line-clamp-5">
                          {(aboutUpdate ?? availableUpdate)!.notes}
                        </p>
                      )}
                      <div className="flex flex-wrap items-center gap-3">
                        {(aboutUpdate ?? availableUpdate)!.update_available && (
                          <button
                            type="button"
                            onClick={() => {
                              const result = (aboutUpdate ?? availableUpdate)!;
                              if (result.download_url && result.asset_name) {
                                void onInstallUpdate(result);
                              } else {
                                openAboutUrl(result.release_url);
                              }
                            }}
                            className="rounded-full bg-white px-4 py-2 text-xs font-semibold text-zinc-950 transition hover:bg-zinc-200"
                          >
                            {(aboutUpdate ?? availableUpdate)!.download_url && (aboutUpdate ?? availableUpdate)!.asset_name
                              ? pick("Installer et fermer Game Launcher", "Install and close Game Launcher")
                              : pick("Ouvrir la page de téléchargement", "Open download page")}
                          </button>
                        )}
                        <button
                          type="button"
                          onClick={() => openAboutUrl((aboutUpdate ?? availableUpdate)!.release_url)}
                          className="text-xs text-white/55 underline decoration-white/20 underline-offset-4 hover:text-white"
                        >
                          {pick("Notes de version", "Release notes")}
                        </button>
                      </div>
                    </div>
                  )}

                  {!aboutUpdate && !availableUpdate && !checkingAboutUpdate && !aboutUpdateError && (
                    <p className="text-xs text-white/35">
                      {pick("Recherchez les dernières versions publiées sur GitHub.", "Check GitHub for the latest published version.")}
                    </p>
                  )}
                </section>

                <section className="rounded-2xl border border-white/[0.07] bg-white/[0.035] p-5 flex flex-wrap items-center justify-between gap-4">
                  <div>
                    <div className="text-sm font-semibold text-white">
                      {pick("Projet open source", "Open-source project")}
                    </div>
                    <p className="mt-1 text-xs text-white/45">
                      {pick("Consultez le code source, signalez un problème ou rejoignez la communauté.", "Browse the source code, report an issue or join the community.")}
                    </p>
                  </div>
                  <div className="flex flex-wrap gap-3 text-xs">
                    <button type="button" onClick={() => openAboutUrl("https://github.com/LeNomade75/game-launcher")} className="text-white/65 underline decoration-white/20 underline-offset-4 hover:text-white">GitHub</button>
                    <button type="button" onClick={() => openAboutUrl("https://lenomade75.github.io/game-launcher/")} className="text-white/65 underline decoration-white/20 underline-offset-4 hover:text-white">Website</button>
                    <button type="button" onClick={() => openAboutUrl("https://discord.gg/mnvFkqQ7j")} className="text-white/65 underline decoration-white/20 underline-offset-4 hover:text-white">Discord</button>
                  </div>
                </section>
              </div>
            )}
          </motion.div>
        </AnimatePresence>
      </div>
      </div>
    </motion.section>
  );
}
