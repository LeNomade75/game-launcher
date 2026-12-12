import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import type {
  AppSettings,
  BoostSettings,
  BoostStatus,
  CacheCleanResult,
  CaptureItem,
  CaptureSettings,
  CustomGame,
  DiscordRpcStatus,
  Game,
  GameDiscordRpcProfile,
  GameAchievementsSummary,
  GameDetails,
  GameSource,
  IgdbGameMetadata,
  IgdbStatus,
  LauncherPreferences,
  OverlayToastPayload,
  PlatformInfo,
  PluginInfo,
  PrismInstanceDetails,
  PlaytimeAnalytics,
  ProfileCustomization,
  ReplayStatus,
  ShareLinkResult,
  SteamSocialData,
  StorageOverview,
} from "../types";
import { getActiveLanguage, LOCALE_BY_LANG, pickText } from "./i18n";

export interface LauncherDiagnostics {
  report: {
    app_version: string;
    os: string;
    arch: string;
    generated_at_unix: number;
    launchers: Array<{
      id: string;
      name: string;
      supported: boolean;
      detected: boolean;
      games: number;
      hint: string;
      probes: Array<{ kind: string; target: string; found: boolean }>;
    }>;
  };
  text: string;
}

export interface UpdateCheckResult {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  release_url: string;
  download_url: string | null;
  asset_name: string | null;
  notes: string;
}

export interface SaveManagerStatus {
  ludusavi_path: string | null;
  ludusavi_version: string | null;
  rclone_path: string | null;
  rclone_version: string | null;
}

export interface SaveManagerCommandResult {
  success: boolean;
  exit_code: number | null;
  stdout: string;
  stderr: string;
}

export interface PlayniteImportResult {
  imported: number;
  enriched: number;
  skipped_duplicates: number;
  skipped_invalid: number;
  already_completed: boolean;
}

export const api = {
  getPlatformInfo: () => invoke<PlatformInfo>("get_platform_info"),
  installFfmpeg: () => invoke<string>("install_ffmpeg"),
  saveManagerStatus: () => invoke<SaveManagerStatus>("save_manager_status"),
  saveManagerSetLudusaviPath: (path: string) =>
    invoke<SaveManagerStatus>("save_manager_set_ludusavi_path", { path }),
  saveManagerInstallLudusavi: () => invoke<SaveManagerStatus>("save_manager_install_ludusavi"),
  downloadPlayniteExporter: () => invoke<string>("download_playnite_exporter"),
  saveManagerLaunchGui: () => invoke<void>("save_manager_launch_gui"),
  saveManagerRun: (action: string, gameName?: string) =>
    invoke<SaveManagerCommandResult>("save_manager_run", { action, gameName: gameName ?? null }),
  getSteamPath: () => invoke<string | null>("get_steam_path"),
  getEpicPath: () => invoke<string | null>("get_epic_path"),
  getLauncherDiagnostics: () => invoke<LauncherDiagnostics>("get_launcher_diagnostics"),
  exportLauncherDiagnostics: (path: string) => invoke<void>("export_launcher_diagnostics", { path }),
  getGames: () => invoke<Game[]>("get_games"),
  getUninstalledSteamGames: () => invoke<Game[]>("get_uninstalled_steam_games"),
  installSteamGame: (appid: string) => invoke<void>("install_steam_game", { appid }),
  getStorageOverview: () => invoke<StorageOverview>("get_storage_overview"),
  getPlaytimeAnalytics: () =>
    invoke<PlaytimeAnalytics>("get_playtime_analytics"),
  exportPlaytimeCsv: (outputPath: string) =>
    invoke<string>("export_playtime_csv", { outputPath }),
  launchGame: (id: string, source: GameSource, exePath: string | null) =>
    invoke<void>("launch_game", { id, source, exePath }),
  getRunningGames: () => invoke<string[]>("get_running_games"),
  stopGame: (id: string, source: GameSource, exePath: string | null) =>
    invoke<void>("stop_game", { id, source, exePath }),
  getSettings: () => invoke<AppSettings>("get_settings"),
  getPlugins: () => invoke<PluginInfo[]>("get_plugins"),
  setPluginEnabled: (id: string, enabled: boolean) =>
    invoke<PluginInfo[]>("set_plugin_enabled", { id, enabled }),
  getAutostartEnabled: () => invoke<boolean>("get_autostart_enabled"),
  setAutostartEnabled: (enabled: boolean) =>
    invoke<boolean>("set_autostart_enabled", { enabled }),
  updateCloudSyncSettings: (config: import("../types").CloudSyncSettings) =>
    invoke<AppSettings>("update_cloud_sync_settings", { config }),
  testSupabaseConnection: (url: string, anonKey: string) =>
    invoke<string>("test_supabase_connection", { url, anonKey }),
  gameLauncherSignUp: (email: string, password: string) =>
    invoke<string>("game_launcher_sign_up", { email, password }),
  gameLauncherResendConfirmation: (email: string) =>
    invoke<string>("game_launcher_resend_confirmation", { email }),
  gameLauncherSignIn: (email: string, password: string) =>
    invoke<{ authenticated: boolean; email: string | null; user_id: string | null }>(
      "game_launcher_sign_in", { email, password }
    ),
  gameLauncherRestoreSession: () =>
    invoke<{ authenticated: boolean; email: string | null; user_id: string | null }>(
      "game_launcher_restore_session"
    ),
  gameLauncherAuthStatus: () =>
    invoke<{ authenticated: boolean; email: string | null; user_id: string | null }>(
      "game_launcher_auth_status"
    ),
  gameLauncherSyncNow: () => invoke<string>("game_launcher_sync_now"),
  resetLocalPlaytimeData: () => invoke<string>("reset_local_playtime_data"),
  resetCloudPlaytimeData: () => invoke<string>("game_launcher_reset_cloud_playtime_data"),
  gameLauncherSignOut: () => invoke<void>("game_launcher_sign_out"),
  updatePreferences: (preferences: LauncherPreferences) =>
    invoke<AppSettings>("update_preferences", { preferences }),
  updateProfileCustomization: (profile: ProfileCustomization) =>
    invoke<AppSettings>("update_profile_customization", { profile }),
  updateDiscordSettings: (enabled: boolean, clientId: string, webhookUrl: string, showIdle: boolean, onlySelectedGames: boolean, selectedGameIds: string[]) =>
    invoke<AppSettings>("update_discord_settings", { enabled, clientId, webhookUrl, showIdle, onlySelectedGames, selectedGameIds }),
  setGameDiscordRpcProfile: (gameId: string, profile: GameDiscordRpcProfile) => invoke<AppSettings>("set_game_discord_rpc_profile", { gameId, profile }),
  getDiscordRpcStatus: () => invoke<DiscordRpcStatus>("get_discord_rpc_status"),
  sendCaptureToDiscordWebhook: (path: string) =>
    invoke<string>("send_capture_to_discord_webhook", { path }),
  getBoostStatus: () => invoke<BoostStatus>("get_boost_status"),
  updateBoostSettings: (boostSettings: BoostSettings) =>
    invoke<AppSettings>("update_boost_settings", { boostSettings }),
  applyBoostPreset: (preset: string) =>
    invoke<AppSettings>("apply_boost_preset", { preset }),
  setGameBoostConfig: (gameId: string, profile: string, launchArgs: string) =>
    invoke<AppSettings>("set_game_boost_config", { gameId, profile, launchArgs }),
  applyWindowsGamingBaseline: () =>
    invoke<BoostStatus>("apply_windows_gaming_baseline"),
  runManualBoost: () => invoke<BoostStatus>("run_manual_boost"),
  restoreBoost: () => invoke<BoostStatus>("restore_boost"),
  cleanShaderAndTempCache: () =>
    invoke<CacheCleanResult>("clean_shader_and_temp_cache"),
  getGameAchievements: (appid: string) =>
    invoke<GameAchievementsSummary | null>("get_game_achievements", { appid }),
  resetCustomHeroes: () => invoke<AppSettings>("reset_custom_heroes"),
  openAppDataFolder: () => invoke<void>("open_app_data_folder"),
  updateCaptureSettings: (captureSettings: CaptureSettings) =>
    invoke<AppSettings>("update_capture_settings", { captureSettings }),
  toggleFavorite: (gameId: string) =>
    invoke<string[]>("toggle_favorite", { gameId }),
  getIgdbStatus: () => invoke<IgdbStatus>("get_igdb_status"),
  setIgdbCredentials: (clientId: string, clientSecret: string) =>
    invoke<IgdbStatus>("set_igdb_credentials", { clientId, clientSecret }),
  clearIgdbCredentials: () => invoke<IgdbStatus>("clear_igdb_credentials"),
  testIgdbConnection: () => invoke<string>("test_igdb_connection"),
  searchIgdbGames: (query: string) =>
    invoke<IgdbGameMetadata[]>("search_igdb_games", { query }),
  addCustomGame: (
    name: string,
    exePath: string,
    heroUrl?: string,
    coverUrl?: string,
    igdbMetadata?: IgdbGameMetadata | null,
    logoUrl?: string,
    installDir?: string
  ) =>
    invoke<CustomGame>("add_custom_game", {
      name,
      exePath,
      heroUrl: heroUrl || null,
      coverUrl: coverUrl || null,
      igdbMetadata: igdbMetadata ?? null,
      logoUrl: logoUrl || null,
      installDir: installDir || null,
    }),
  setCustomGameLogo: (gameId: string, logoUrl: string | null) =>
    invoke<void>("set_custom_game_logo", { gameId, logoUrl }),
  removeCustomGame: (gameId: string) =>
    invoke<void>("remove_custom_game", { gameId }),
  importPlayniteCustomGames: (filePath: string) =>
    invoke<PlayniteImportResult>("import_playnite_custom_games", { filePath }),
  getSteamSocial: () => invoke<SteamSocialData | null>("get_steam_social"),
  getHdBackdrop: (appid: string) =>
    invoke<string | null>("get_hd_backdrop", { appid }),
  getGameDetails: (appid: string) =>
    invoke<GameDetails | null>("get_game_details", { appid }),
  getPrismInstanceDetails: (gameId: string) =>
    invoke<PrismInstanceDetails | null>("get_prism_instance_details", { gameId }),
  setCustomHero: (gameId: string, heroUrl: string) =>
    invoke<AppSettings>("set_custom_hero", { gameId, heroUrl }),
  openGameFolder: (id: string, source: GameSource, exePath: string | null) =>
    invoke<void>("open_game_folder", { id, source, exePath }),
  installCs2Gsi: () => invoke<string>("install_cs2_gsi"),
  installDota2Gsi: () => invoke<string>("install_dota2_gsi"),
  listAudioDevices: () => invoke<string[]>("list_audio_devices"),
  getMicrophoneInputLevel: (deviceName: string) =>
    invoke<number>("get_microphone_input_level", { deviceName }),
  getReplayStatus: () => invoke<ReplayStatus>("get_replay_status"),
  startReplayBuffer: () => invoke<ReplayStatus>("start_replay_buffer"),
  stopReplayBuffer: () => invoke<ReplayStatus>("stop_replay_buffer"),
  saveReplayClip: () => invoke<CaptureItem>("save_replay_clip"),
  trimClip: (path: string, startSec: number, endSec: number) =>
    invoke<CaptureItem>("trim_clip", { path, startSec, endSec }),
  applyClipAudioVolumes: (path: string, systemVolume: number, microphoneVolume: number) =>
    invoke<CaptureItem>("apply_clip_audio_volumes", {
      path,
      systemVolume,
      microphoneVolume,
    }),
  compressForDiscord: (path: string) =>
    invoke<CaptureItem>("compress_for_discord", { path }),
  shareClipLink: (path: string, expireMinutes: number) =>
    invoke<ShareLinkResult>("share_clip_link", { path, expireMinutes }),
  getClipWaveform: (path: string) =>
    invoke<number[]>("get_clip_waveform", { path }),
  captureClipFrame: (path: string, timeSec: number) =>
    invoke<CaptureItem>("capture_clip_frame", { path, timeSec }),
  renameCapture: (filename: string, title: string) =>
    invoke<string | null>("rename_capture", { filename, title }),
  addTimelineBookmark: (label?: string) =>
    invoke<void>("add_timeline_bookmark", { label: label ?? null }),
  getLatestOverlayToast: () =>
    invoke<OverlayToastPayload | null>("get_latest_overlay_toast"),
  testOverlayNotification: () => invoke<void>("test_overlay_notification"),
  copyCaptureToClipboard: (path: string) =>
    invoke<void>("copy_capture_to_clipboard", { path }),
  togglePinCapture: (filename: string) =>
    invoke<boolean>("toggle_pin_capture", { filename }),
  takeScreenshot: () => invoke<CaptureItem>("take_screenshot"),
  listCaptures: () => invoke<CaptureItem[]>("list_captures"),
  deleteCapture: (path: string) => invoke<void>("delete_capture", { path }),
  openCapturesFolder: () => invoke<void>("open_captures_folder"),
  uninstallApp: () => invoke<void>("uninstall_app"),
  getAppVersion: () => invoke<string>("get_app_version"),
  checkForUpdate: () => invoke<UpdateCheckResult>("check_for_update"),
  downloadAndInstallUpdate: (url: string, filename: string) =>
    invoke<string>("download_and_install_update", { url, filename }),
};

export function resolveImageSrc(url: string | null | undefined): string {
  if (!url) return "";
  if (url.startsWith("http://") || url.startsWith("https://") || url.startsWith("data:")) {
    return url;
  }
  return convertFileSrc(url);
}

export function formatSize(bytes: number): string {
  const lang = getActiveLanguage();
  if (!bytes || bytes <= 0) {
    return pickText(
      lang,
      "Taille inconnue",
      "Unknown size",
      "Tamaño desconocido",
      "Unbekannte Größe"
    );
  }
  const gb = bytes / (1024 * 1024 * 1024);
  if (gb >= 1) {
    return `${gb.toFixed(1)} ${pickText(lang, "Go", "GB", "GB", "GB")}`;
  }
  const mb = bytes / (1024 * 1024);
  return `${Math.round(mb)} ${pickText(lang, "Mo", "MB", "MB", "MB")}`;
}

export function formatPlaytime(minutes: number): string {
  if (!minutes || minutes <= 0) return "0 h";
  if (minutes < 60) return `${minutes} min`;
  const hours = minutes / 60;
  return hours >= 100 ? `${Math.round(hours)} h` : `${hours.toFixed(1)} h`;
}

export function formatMinutesShort(minutes: number): string {
  if (!minutes || minutes <= 0) return "0 min";
  if (minutes < 60) return `${Math.round(minutes)} min`;
  const h = Math.floor(minutes / 60);
  const m = Math.round(minutes % 60);
  return m > 0 ? `${h}h ${String(m).padStart(2, "0")}m` : `${h}h`;
}

export function formatLastPlayed(unixSeconds: number): string {
  const lang = getActiveLanguage();
  if (!unixSeconds || unixSeconds <= 0) {
    return pickText(
      lang,
      "Jamais lancé",
      "Never played",
      "Nunca jugado",
      "Nie gespielt"
    );
  }
  const diffSec = Math.max(0, Math.floor(Date.now() / 1000) - unixSeconds);
  const days = Math.floor(diffSec / 86400);
  if (days === 0) {
    return pickText(
      lang,
      "Joué aujourd'hui",
      "Played today",
      "Jugado hoy",
      "Heute gespielt"
    );
  }
  if (days === 1) {
    return pickText(
      lang,
      "Joué hier",
      "Played yesterday",
      "Jugado ayer",
      "Gestern gespielt"
    );
  }
  if (days < 30) {
    return pickText(
      lang,
      `Il y a ${days} jours`,
      `${days} days ago`,
      `Hace ${days} días`,
      `Vor ${days} Tagen`
    );
  }
  const date = new Date(unixSeconds * 1000);
  return date.toLocaleDateString(LOCALE_BY_LANG[lang], {
    day: "2-digit",
    month: "short",
    year: "numeric",
  });
}

export function personaStateLabel(state: number, gameExtraInfo: string | null): string {
  const lang = getActiveLanguage();
  if (gameExtraInfo) {
    return `${pickText(lang, "En jeu", "In-Game", "Jugando", "Im Spiel")} : ${gameExtraInfo}`;
  }
  switch (state) {
    case 1:
      return pickText(lang, "En ligne", "Online", "En línea", "Online");
    case 2:
      return pickText(lang, "Occupé", "Busy", "Ocupado", "Beschäftigt");
    case 3:
      return pickText(lang, "Absent", "Away", "Ausente", "Abwesend");
    case 4:
      return pickText(lang, "Assoupi", "Snooze", "Inactivo", "Schlummernd");
    case 5:
    case 6:
      return pickText(lang, "En ligne", "Online", "En línea", "Online");
    default:
      return pickText(lang, "Hors ligne", "Offline", "Desconectado", "Offline");
  }
}

export function playCaptureChime(kind: "clip" | "screenshot") {
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext })
        .webkitAudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const now = ctx.currentTime;
    const notes = kind === "clip" ? [523.25, 659.25] : [659.25, 880.0];
    notes.forEach((freq, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(freq, now + i * 0.08);
      gain.gain.setValueAtTime(0.0001, now + i * 0.08);
      gain.gain.exponentialRampToValueAtTime(0.08, now + i * 0.08 + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + i * 0.08 + 0.22);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now + i * 0.08);
      osc.stop(now + i * 0.08 + 0.24);
    });
    setTimeout(() => void ctx.close(), 600);
  } catch {
    // Ignore audio context restriction errors
  }
}
