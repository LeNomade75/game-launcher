import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AnimatePresence, MotionConfig, motion } from "framer-motion";
import type {
  AppSettings,
  IgdbGameMetadata,
  BoostPreset,
  BoostSettings,
  CaptureItem,
  CaptureSettings,
  Game,
  LauncherPreferences,
  PlaytimeAnalytics,
  ProfileCustomization,
  ReplayStatus,
  SteamSocialData,
  ViewMode,
} from "./types";
import { api, playCaptureChime, type UpdateCheckResult } from "./lib/tauri";
import { detectSystemLanguage, I18nProvider, normalizeLang, pickText } from "./lib/i18n";
import { installSmoothWheelScroll } from "./lib/smoothScroll";
import { useGamepadNavigation } from "./lib/gamepadNav";
import { HeroBackdrop } from "./components/HeroBackdrop";
import { HeroDetails } from "./components/HeroDetails";
import { HeroQuickDock } from "./components/HeroQuickDock";
import { LeftDock } from "./components/LeftDock";
import { TopBar } from "./components/TopBar";
import { FriendsDock } from "./components/FriendsDock";
import { LibraryGrid } from "./components/LibraryGrid";
import { SettingsView, type SettingsTab } from "./components/SettingsView";
import { GameDossier } from "./components/GameDossier";
import { CapturesView } from "./components/CapturesView";
import { BrandLogo } from "./components/BrandLogo";
import { dlog, watchFrames } from "./lib/debug";

export default function App() {
  const [games, setGames] = useState<Game[]>([]);
  const [runningGameIds, setRunningGameIds] = useState<Set<string>>(new Set());
  const [selectedGameId, setSelectedGameId] = useState<string | null>(null);
  const [viewMode, setViewMode] = useState<ViewMode>("hero");
  const [libraryFilter, setLibraryFilter] = useState<"all" | "favorites">("all");
  const [showUninstalledSteam, setShowUninstalledSteam] = useState<boolean>(() => {
    try {
      return localStorage.getItem("game_launcher_show_uninstalled_steam") === "1";
    } catch {
      return false;
    }
  });
  const [uninstalledSteamGames, setUninstalledSteamGames] = useState<Game[]>([]);
  const [loadingUninstalled, setLoadingUninstalled] = useState(false);
  const [uninstalledSteamLoaded, setUninstalledSteamLoaded] = useState(false);
  const [settings, setSettings] = useState<AppSettings>({
    steam_api_key: "",
    steam_id: "",
    favorites: [],
    custom_games: [],
    activity_log: {},
    game_daily_playtime: {},
    accent_palette: "mono",
    show_friends: true,
    show_favorites_bar: true,
    show_profile_pill: true,
    show_hero_teaser: true,
    right_list_count: 6,
    glass_intensity: "normal",
    hero_vignette: "normal",
    reduced_motion: false,
    default_sort: "recent",
    hide_unplayed_quick: false,
    minimize_on_launch: false,
    process_poll_secs: 3,
    language: detectSystemLanguage(),
    custom_heroes: {},
    hero_shuffle_images: {},    capture: {
      enabled: true,
      clip_hotkey: "F9",
      screenshot_hotkey: "F8",
      bookmark_hotkey: "F10",
      replay_duration: 30,
      fps: 60,
      codec: "h264",
      quality: "medium",
      resolution: "native",
      include_cursor: true,
      auto_start_replay: false,
      auto_record_on_game: true,
      auto_clip_achievements: true,
      auto_clip_cs2_gsi: false,
      auto_clip_dota2_gsi: false,
      auto_clip_ocr: true,
      auto_clip_lol_api: true,
      auto_clip_cooldown_secs: 25,
      sound_feedback: true,
      custom_captures_dir: "",
      audio_device: "auto",
      mic_device: "none",
      mic_noise_suppression: true,
      max_storage_gb: 0,
      overlay_enabled: true,
      overlay_position: "top-right",
    },
  });
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("activity");
  const [gamepadNavigationEnabled, setGamepadNavigationEnabled] = useState(true);
  const prevViewRef = useRef<ViewMode>("hero");
  // Overlay -> overlay swaps are instant; only hero <-> overlay fades
  const [nav, setNav] = useState({ cur: "hero" as ViewMode, instant: false });
  if (nav.cur !== viewMode) {
    setNav({ cur: viewMode, instant: nav.cur !== "hero" && viewMode !== "hero" });
  }
  const prevSelectedGameRef = useRef<string | null>(null);
  useEffect(() => {
    const from = prevViewRef.current;
    if (from !== viewMode) {
      dlog("nav", `view ${from} -> ${viewMode}`, { settingsTab });
      watchFrames(`${from}->${viewMode}`);
      if (
        from !== "hero" &&
        viewMode === "hero" &&
        prevSelectedGameRef.current === selectedGameId
      ) {
        setHeroSelectionNonce((n) => n + 1);
      }
      prevViewRef.current = viewMode;
    }
    prevSelectedGameRef.current = selectedGameId;
  }, [viewMode, settingsTab, selectedGameId]);
  useEffect(() => {
    dlog("nav", `settingsTab = ${settingsTab}`);
  }, [settingsTab]);
  const [analytics, setAnalytics] = useState<PlaytimeAnalytics>({
    daily_totals: {},
    game_daily_minutes: {},
    hourly_matrix: [
      [0, 0, 0, 0, 0, 0, 0],
      [0, 0, 0, 0, 0, 0, 0],
      [0, 0, 0, 0, 0, 0, 0],
      [0, 0, 0, 0, 0, 0, 0],
    ],
    total_sessions: 0,
    avg_session_mins: 0,
    recent_sessions: [],
  });
  const [steamPath, setSteamPath] = useState<string | null>(null);
  const [epicPath, setEpicPath] = useState<string | null>(null);
  const [social, setSocial] = useState<SteamSocialData | null>(null);
  const [socialLoading, setSocialLoading] = useState(false);
  const [refreshingLibrary, setRefreshingLibrary] = useState(false);
  const [launching, setLaunching] = useState(false);
  const [stopping, setStopping] = useState(false);
  const [justLaunched, setJustLaunched] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [initialLoading, setInitialLoading] = useState(true);
  const [bootMessage, setBootMessage] = useState(() =>
    pickText(
      detectSystemLanguage(),
      "Détection des jeux...",
      "Detecting games...",
      "Detectando juegos...",
      "Spiele werden erkannt..."
    )
  );
  const [captures, setCaptures] = useState<CaptureItem[]>([]);
  const [replayStatus, setReplayStatus] = useState<ReplayStatus>({
    active: false,
    encoder: "",
    ffmpeg_available: true,
    replay_duration: 30,
    fps: 60,
    clip_hotkey: "F9",
    screenshot_hotkey: "F8",
    bookmark_hotkey: "F10",
    buffered_secs: 0,
    audio_active: false,
    mic_active: false,
    audio_device: "",
    active_game: null,
    last_error: null,
    last_event: null,
  });
  const [togglingReplay, setTogglingReplay] = useState(false);
  const [savingClip, setSavingClip] = useState(false);
  const [takingScreen, setTakingScreen] = useState(false);
  const [heroSelectionNonce, setHeroSelectionNonce] = useState(0);
  const [heroScrolled, setHeroScrolled] = useState(false);
  const [availableUpdate, setAvailableUpdate] = useState<UpdateCheckResult | null>(null);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const heroScrollRef = useRef<HTMLDivElement>(null);
  const heroTouchStartRef = useRef<{ x: number; y: number } | null>(null);

  const lang = normalizeLang(settings.language);
  const pick = (fr: string, en: string, es?: string, de?: string) =>
    pickText(lang, fr, en, es, de);

  const showToast = useCallback((message: string) => {
    setToast(message);
    setTimeout(() => {
      setToast((prev) => (prev === message ? null : prev));
    }, 3200);
  }, []);

  const loadUninstalledSteam = useCallback(async (notify = false) => {
    setLoadingUninstalled(true);
    try {
      const list = await api.getUninstalledSteamGames();
      setUninstalledSteamGames(list);
      setUninstalledSteamLoaded(true);
      if (notify) {
        showToast(
          list.length > 0
            ? pick(
                `${list.length} jeu(x) Steam non installé(s) détecté(s)`,
                `Found ${list.length} uninstalled Steam game(s)`
              )
            : pick(
                "Aucun jeu Steam non installé détecté dans le cache local",
                "No uninstalled Steam games found in the local cache"
              )
        );
      }
    } catch (error) {
      setUninstalledSteamLoaded(true);
      if (notify) showToast(`${pick("Erreur Steam", "Steam error")}: ${String(error)}`);
    } finally {
      setLoadingUninstalled(false);
    }
  }, [pick, showToast]);

  useEffect(() => {
    if (
      viewMode === "library" &&
      showUninstalledSteam &&
      !uninstalledSteamLoaded &&
      !loadingUninstalled
    ) {
      void loadUninstalledSteam(false);
    }
  }, [viewMode, showUninstalledSteam, uninstalledSteamLoaded, loadingUninstalled, loadUninstalledSteam]);

  const handleToggleShowUninstalled = useCallback(() => {
    const next = !showUninstalledSteam;
    setShowUninstalledSteam(next);
    if (!next) setUninstalledSteamLoaded(false);
    try {
      localStorage.setItem("game_launcher_show_uninstalled_steam", next ? "1" : "0");
    } catch {
      // Ignore unavailable local storage.
    }
    if (next && !uninstalledSteamLoaded) {
      void loadUninstalledSteam(true);
    }
  }, [showUninstalledSteam, uninstalledSteamLoaded, loadUninstalledSteam]);

  const loadLibrary = useCallback(async () => {
    setRefreshingLibrary(true);
    try {
      const [
        fetchedGames,
        fetchedSettings,
        detectedPath,
        detectedEpicPath,
        fetchedAnalytics,
      ] = await Promise.all([
        api.getGames(),
        api.getSettings(),
        api.getSteamPath(),
        api.getEpicPath(),
        api.getPlaytimeAnalytics(),
      ]);
      setGames(fetchedGames);
      setSettings(fetchedSettings);
      setSteamPath(detectedPath);
      setEpicPath(detectedEpicPath);
      setAnalytics(fetchedAnalytics);
      setSelectedGameId((prev) => {
        if (prev && fetchedGames.some((g) => g.id === prev)) return prev;
        return fetchedGames[0]?.id ?? null;
      });
    } catch (err) {
      showToast(`Erreur de scan: ${String(err)}`);
    } finally {
      setRefreshingLibrary(false);
    }
  }, [showToast]);

  const loadRunningGames = useCallback(async () => {
    try {
      const ids = await api.getRunningGames();
      setRunningGameIds(new Set(ids));
    } catch {
      // Ignore transient process polling errors
    }
  }, []);

  const loadSocial = useCallback(async () => {
    setSocialLoading(true);
    try {
      const data = await api.getSteamSocial();
      setSocial(data);
    } catch {
      // Silently ignore network issues; local info remains available
    } finally {
      setSocialLoading(false);
    }
  }, []);

  const loadCaptures = useCallback(async () => {
    try {
      const [items, status] = await Promise.all([
        api.listCaptures(),
        api.getReplayStatus(),
      ]);
      dlog("captures", "list loaded", { count: items.length, replayActive: status.active });
      setCaptures(items);
      setReplayStatus(status);
    } catch (e) {
      dlog("captures", "list load failed", e);
    }
  }, []);

  useEffect(() => {
    let active = true;
    const boot = async () => {
      const minDelay = new Promise<void>((resolve) => setTimeout(resolve, 650));
      setBootMessage(
        pick(
          "Scan des bibliothèques PC...",
          "Scanning PC game libraries...",
          "Escaneando bibliotecas de PC...",
          "PC-Bibliotheken werden gescannt..."
        )
      );
      await Promise.all([loadLibrary(), minDelay]);
      if (!active) return;
      setBootMessage(
        pick(
          "Préparation de l'interface...",
          "Preparing interface...",
          "Preparando la interfaz...",
          "Oberfläche wird vorbereitet..."
        )
      );
      setInitialLoading(false);
    };
    void boot();
    void loadSocial();
    void loadRunningGames();
    void loadCaptures();
    return () => {
      active = false;
    };
  }, [loadLibrary, loadSocial, loadRunningGames, loadCaptures]);

  // Inertial wheel smoothing across every scrollable container
  useEffect(() => {
    return installSmoothWheelScroll(!(settings.reduced_motion ?? false));
  }, [settings.reduced_motion]);

  // Block F11 fullscreen globally and close active overlays with Escape
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "F11") {
        e.preventDefault();
        return;
      }
      if (e.key !== "Escape" || viewMode === "hero") return;
      if (
        e.target instanceof HTMLInputElement ||
        e.target instanceof HTMLTextAreaElement
      ) {
        (e.target as HTMLElement).blur();
        return;
      }
      setViewMode("hero");
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [viewMode]);

  // Listen to global hotkey captures & runtime events emitted from Rust
  useEffect(() => {
    const unlistenCreated = listen<CaptureItem>("capture-created", (event) => {
      setCaptures((prev) => {
        if (prev.some((c) => c.id === event.payload.id)) return prev;
        return [event.payload, ...prev];
      });
    });

    const unlistenNotice = listen<{
      message: string;
      kind: string;
      play_sound: boolean;
    }>("capture-notice", (event) => {
      showToast(event.payload.message);
      if (event.payload.play_sound) {
        if (event.payload.kind === "clip") playCaptureChime("clip");
        else if (event.payload.kind === "screenshot") playCaptureChime("screenshot");
      }
    });

    const unlistenPlaytime = listen("playtime-updated", () => {
      void loadLibrary();
    });

    // Thumbnails finished generating in the background: swap them in without the refresh spinner
    const unlistenThumbs = listen("thumbs-updated", () => {
      void api.getGames().then(setGames).catch(() => {});
    });

    const unlistenReplay = listen<ReplayStatus>(
      "replay-status-changed",
      (event) => {
        setReplayStatus(event.payload);
      }
    );

    return () => {
      void unlistenCreated.then((fn) => fn());
      void unlistenNotice.then((fn) => fn());
      void unlistenPlaytime.then((fn) => fn());
      void unlistenReplay.then((fn) => fn());
      void unlistenThumbs.then((fn) => fn());
    };
  }, [showToast, loadLibrary]);

  // Poll running Steam / local .exe processes at user-configured interval
  useEffect(() => {
    const pollMs = Math.max(2, Math.min(15, settings.process_poll_secs ?? 3)) * 1000;
    const interval = setInterval(() => {
      void loadRunningGames();
    }, pollMs);
    return () => clearInterval(interval);
  }, [loadRunningGames, settings.process_poll_secs]);

  // Auto-refresh Steam profile & friends every 60 seconds
  useEffect(() => {
    const interval = setInterval(() => {
      void loadSocial();
    }, 60_000);
    return () => clearInterval(interval);
  }, [loadSocial]);

  // Live telemetry polling while Captures overlay is open (buffered seconds, active game, audio state)
  useEffect(() => {
    if (viewMode !== "captures") return;
    const sync = () => {
      void api
        .getReplayStatus()
        .then((st) => {
          dlog("captures", "status poll", { active: st.active, buffered: st.buffered_secs, event: st.last_event });
          setReplayStatus(st);
        })
        .catch((e) => dlog("captures", "status poll failed", e));
    };
    sync();
    const interval = setInterval(sync, 4_000);
    return () => clearInterval(interval);
  }, [viewMode]);

  const sortedGames = useMemo(() => {
    const mode = settings.default_sort ?? "recent";
    const copy = [...games];
    copy.sort((a, b) => {
      if (mode === "name") return a.name.localeCompare(b.name);
      if (mode === "playtime") {
        return b.playtime_minutes - a.playtime_minutes || a.name.localeCompare(b.name);
      }
      if (mode === "size") {
        return b.size_on_disk - a.size_on_disk || a.name.localeCompare(b.name);
      }
      return b.last_played - a.last_played || a.name.localeCompare(b.name);
    });
    return copy;
  }, [games, settings.default_sort]);

  const quickListGames = useMemo(() => {
    if (!settings.hide_unplayed_quick) return sortedGames;
    const played = sortedGames.filter(
      (g) => g.last_played > 0 || g.playtime_minutes > 0 || g.source !== "steam"
    );
    return played.length > 0 ? played : sortedGames;
  }, [sortedGames, settings.hide_unplayed_quick]);

  const selectedGame = useMemo(
    () =>
      sortedGames.find((g) => g.id === selectedGameId) ??
      uninstalledSteamGames.find((g) => g.id === selectedGameId) ??
      sortedGames[0] ??
      null,
    [sortedGames, uninstalledSteamGames, selectedGameId]
  );

  const quickDockGames = useMemo(() => {
    const favs = sortedGames.filter((g) => g.is_favorite);
    const seen = new Set(favs.map((g) => g.id));
    const merged = [...favs];
    for (const g of quickListGames) {
      if (!seen.has(g.id)) {
        merged.push(g);
        seen.add(g.id);
      }
    }
    const configured = Math.min(16, Math.max(4, settings.right_list_count ?? 10));
    const limit = Math.min(16, Math.max(favs.length, configured));
    return merged.slice(0, limit);
  }, [sortedGames, quickListGames, settings.right_list_count]);

  // Move through the same ordered games shown in the top quick dock.
  const stepQuickDockGame = useCallback((delta: number) => {
    if (quickDockGames.length < 2) return;
    const currentIndex = quickDockGames.findIndex((game) => game.id === selectedGameId);
    const baseIndex = currentIndex >= 0 ? currentIndex : 0;
    const nextIndex = (baseIndex + delta + quickDockGames.length) % quickDockGames.length;
    const nextGame = quickDockGames[nextIndex];
    if (!nextGame || nextGame.id === selectedGameId) return;
    setSelectedGameId(nextGame.id);
    setHeroSelectionNonce((nonce) => nonce + 1);
    heroScrollRef.current?.scrollTo({ top: 0, behavior: "smooth" });
  }, [quickDockGames, selectedGameId]);

  useGamepadNavigation(gamepadNavigationEnabled, () => {
    setSettingsTab("system");
    setViewMode("settings");
  }, (delta) => {
    if (viewMode !== "hero") return false;
    stepQuickDockGame(delta);
    return true;
  });

  const hasFriendsDock = Boolean(
    (settings.show_friends ?? true) && (social?.friends?.length ?? 0) > 0
  );

  const handlePlay = async (game: Game) => {
    if (game.source === "steam" && !game.install_dir && game.appid) {
      try {
        await api.installSteamGame(game.appid);
        showToast(
          pick(
            `Installation Steam ouverte pour ${game.name}`,
            `Opened Steam install for ${game.name}`
          )
        );
      } catch (error) {
        showToast(`${pick("Erreur", "Error")}: ${String(error)}`);
      }
      return;
    }

    setLaunching(true);
    try {
      await api.launchGame(game.id, game.source, game.exe_path);
      setJustLaunched(true);
      showToast(
        pick(
          `Lancement de ${game.name}`,
          `Launching ${game.name}`,
          `Iniciando ${game.name}`,
          `Starte ${game.name}`
        )
      );
      setTimeout(() => setJustLaunched(false), 2500);
      setTimeout(() => void loadRunningGames(), 1500);
      const updatedSettings = await api.getSettings();
      setSettings(updatedSettings);
      if (updatedSettings.minimize_on_launch) {
        void getCurrentWindow().minimize();
      }
    } catch (err) {
      showToast(
        `${pick("Erreur", "Error", "Error", "Fehler")}: ${String(err)}`
      );
    } finally {
      setLaunching(false);
    }
  };

  const handleStop = async (game: Game) => {
    setStopping(true);
    try {
      await api.stopGame(game.id, game.source, game.exe_path);
      showToast(
        pick(
          `${game.name} arrêté`,
          `${game.name} stopped`,
          `${game.name} detenido`,
          `${game.name} beendet`
        )
      );
      await loadRunningGames();
    } catch (err) {
      showToast(
        `${pick("Erreur arrêt", "Stop error", "Error al detener", "Stopp-Fehler")}: ${String(err)}`
      );
    } finally {
      setStopping(false);
    }
  };

  const handleToggleFavorite = async (game: Game) => {
    try {
      const updatedFavs = await api.toggleFavorite(game.id);
      const favSet = new Set(updatedFavs);
      setGames((prev) =>
        prev.map((g) => ({ ...g, is_favorite: favSet.has(g.id) }))
      );
      setSettings((prev) => ({ ...prev, favorites: updatedFavs }));
    } catch (err) {
      showToast(
        `${pick("Erreur favoris", "Favorites error", "Error de favoritos", "Favoriten-Fehler")}: ${String(err)}`
      );
    }
  };

  const handleUpdatePreferences = async (patch: Partial<LauncherPreferences>) => {
    const nextPrefs: LauncherPreferences = {
      accent_palette: patch.accent_palette ?? settings.accent_palette ?? "mono",
      show_friends: patch.show_friends ?? settings.show_friends ?? true,
      show_favorites_bar:
        patch.show_favorites_bar ?? settings.show_favorites_bar ?? true,
      show_profile_pill:
        patch.show_profile_pill ?? settings.show_profile_pill ?? true,
      show_hero_teaser: patch.show_hero_teaser ?? settings.show_hero_teaser ?? true,
      right_list_count: patch.right_list_count ?? settings.right_list_count ?? 6,
      glass_intensity: patch.glass_intensity ?? settings.glass_intensity ?? "normal",
      hero_vignette: patch.hero_vignette ?? settings.hero_vignette ?? "normal",
      hero_shuffle_images: patch.hero_shuffle_images ?? settings.hero_shuffle_images ?? {},
      reduced_motion: patch.reduced_motion ?? settings.reduced_motion ?? false,
      default_sort: patch.default_sort ?? settings.default_sort ?? "recent",
      hide_unplayed_quick:
        patch.hide_unplayed_quick ?? settings.hide_unplayed_quick ?? false,
      minimize_on_launch:
        patch.minimize_on_launch ?? settings.minimize_on_launch ?? false,
      process_poll_secs: patch.process_poll_secs ?? settings.process_poll_secs ?? 3,
      language: patch.language ?? settings.language ?? detectSystemLanguage(),
    };
    const updated = await api.updatePreferences(nextPrefs);
    setSettings(updated);
  };

  const handleUpdateProfileCustom = async (profile: ProfileCustomization) => {
    const updated = await api.updateProfileCustomization(profile);
    setSettings(updated);
    showToast(
      pick(
        "Profil mis à jour",
        "Profile updated",
        "Perfil actualizado",
        "Profil aktualisiert"
      )
    );
  };

  const handleResetCustomHeroes = async () => {
    const updated = await api.resetCustomHeroes();
    setSettings(updated);
    await loadLibrary();
    showToast(
      pick(
        "Fonds d'écran personnalisés réinitialisés",
        "Custom wallpapers reset",
        "Fondos personalizados restablecidos",
        "Benutzerdefinierte Hintergründe zurückgesetzt"
      )
    );
  };

  const handleUpdateCaptureSettings = async (capture: CaptureSettings) => {
    const updated = await api.updateCaptureSettings(capture);
    setSettings(updated);
    const status = await api.getReplayStatus();
    setReplayStatus(status);
    showToast(
      pick(
        "Paramètres de capture mis à jour",
        "Capture settings updated",
        "Ajustes de captura actualizados",
        "Aufnahmeeinstellungen aktualisiert"
      )
    );
  };

  const handleUpdateBoostSettings = async (boost: BoostSettings) => {
    const updated = await api.updateBoostSettings(boost);
    setSettings(updated);
    showToast(
      pick(
        "Paramètres Game Launcher Boost mis à jour",
        "Game Launcher Boost settings updated",
        "Ajustes de Game Launcher Boost actualizados",
        "Game Launcher Boost-Einstellungen aktualisiert"
      )
    );
  };

  const handleApplyBoostPreset = async (preset: BoostPreset) => {
    const updated = await api.applyBoostPreset(preset);
    setSettings(updated);
    showToast(
      pick(
        `Profil ${preset} activé`,
        `${preset} profile activated`,
        `Perfil ${preset} activado`,
        `Profil ${preset} aktiviert`
      )
    );
  };

  const handleUpdateDiscordSettings = async (
    enabled: boolean,
    clientId: string,
    webhookUrl: string,
    showIdle: boolean,
    onlySelectedGames: boolean,
    selectedGameIds: string[]
  ) => {
    try {
      const updated = await api.updateDiscordSettings(enabled, clientId, webhookUrl, showIdle, onlySelectedGames, selectedGameIds);
      setSettings(updated);
      showToast(
        pick(
          "Paramètres Discord enregistrés",
          "Discord settings saved",
          "Ajustes de Discord guardados",
          "Discord-Einstellungen gespeichert"
        )
      );
    } catch (err) {
      showToast(
        `${pick("Erreur Discord", "Discord error", "Error de Discord", "Discord-Fehler")}: ${String(err)}`
      );
    }
  };

  const handleSetCustomHero = async (gameId: string, heroUrl: string) => {
    const updated = await api.setCustomHero(gameId, heroUrl);
    setSettings(updated);
    await loadLibrary();
    showToast(
      heroUrl.trim()
        ? pick(
            "Fond d'écran mis à jour",
            "Wallpaper updated",
            "Fondo de pantalla actualizado",
            "Hintergrundbild aktualisiert"
          )
        : pick(
            "Fond d'écran par défaut restauré",
            "Default wallpaper restored",
            "Fondo predeterminado restaurado",
            "Standard-Hintergrund wiederhergestellt"
          )
    );
  };

  const handleOpenFolder = async (game: Game) => {
    try {
      await api.openGameFolder(game.id, game.source, game.exe_path);
    } catch (err) {
      showToast(
        `${pick("Erreur", "Error", "Error", "Fehler")}: ${String(err)}`
      );
    }
  };

  const handleToggleReplay = async () => {
    setTogglingReplay(true);
    try {
      const status = replayStatus.active
        ? await api.stopReplayBuffer()
        : await api.startReplayBuffer();
      setReplayStatus(status);
      showToast(
        status.active
          ? pick(
              `Replay ${status.replay_duration}s activé (${status.encoder})`,
              `Replay ${status.replay_duration}s enabled (${status.encoder})`,
              `Repetición ${status.replay_duration}s activada (${status.encoder})`,
              `Replay ${status.replay_duration}s aktiv (${status.encoder})`
            )
          : pick(
              "Replay désactivé",
              "Replay disabled",
              "Repetición desactivada",
              "Replay deaktiviert"
            )
      );
    } catch (err) {
      showToast(
        `${pick("Erreur Replay", "Replay error", "Error de repetición", "Replay-Fehler")}: ${String(err)}`
      );
    } finally {
      setTogglingReplay(false);
    }
  };

  const handleSaveClip = async () => {
    setSavingClip(true);
    try {
      const clip = await api.saveReplayClip();
      setCaptures((prev) => [clip, ...prev]);
      if (settings.capture.sound_feedback) playCaptureChime("clip");
      showToast(
        pick(
          "Clip sauvegardé",
          "Clip saved",
          "Clip guardado",
          "Clip gespeichert"
        )
      );
    } catch (err) {
      showToast(
        `${pick("Erreur clip", "Clip error", "Error de clip", "Clip-Fehler")}: ${String(err)}`
      );
    } finally {
      setSavingClip(false);
    }
  };

  const handleApplyCaptureAudioVolumes = async (
    path: string,
    systemVolume: number,
    microphoneVolume: number
  ): Promise<CaptureItem> => {
    const adjusted = await api.applyClipAudioVolumes(path, systemVolume, microphoneVolume);
    setCaptures((prev) => [adjusted, ...prev]);
    showToast(
      pick(
        "Copie du clip exportée avec les volumes séparés",
        "Clip copy exported with separate track volumes",
        "Copia del clip exportada con volúmenes separados",
        "Clipkopie mit getrennten Spurlautstärken exportiert"
      )
    );
    return adjusted;
  };

  const handleTakeScreenshot = async () => {
    setTakingScreen(true);
    try {
      const shot = await api.takeScreenshot();
      setCaptures((prev) => [shot, ...prev]);
      if (settings.capture.sound_feedback) playCaptureChime("screenshot");
      showToast(
        pick(
          "Capture d'écran enregistrée",
          "Screenshot saved",
          "Captura de pantalla guardada",
          "Screenshot gespeichert"
        )
      );
    } catch (err) {
      showToast(
        `${pick("Erreur capture", "Screenshot error", "Error de captura", "Aufnahmefehler")}: ${String(err)}`
      );
    } finally {
      setTakingScreen(false);
    }
  };

  const handleDeleteCapture = async (path: string) => {
    try {
      await api.deleteCapture(path);
      setCaptures((prev) => prev.filter((c) => c.path !== path));
      showToast(
        pick(
          "Capture supprimée",
          "Capture deleted",
          "Captura eliminada",
          "Aufnahme gelöscht"
        )
      );
    } catch (err) {
      showToast(
        `${pick("Erreur suppression", "Delete error", "Error al eliminar", "Löschfehler")}: ${String(err)}`
      );
    }
  };

  const handleOpenCapturesFolder = async () => {
    try {
      await api.openCapturesFolder();
    } catch (err) {
      showToast(
        `${pick("Erreur", "Error", "Error", "Fehler")}: ${String(err)}`
      );
    }
  };

  const handleTogglePinCapture = async (filename: string) => {
    try {
      const pinned = await api.togglePinCapture(filename);
      setCaptures((prev) =>
        prev.map((c) => (c.filename === filename ? { ...c, pinned } : c))
      );
      showToast(
        pinned
          ? pick("Clip épinglé", "Clip pinned", "Clip fijado", "Clip angeheftet")
          : pick(
              "Épingle retirée",
              "Pin removed",
              "Fijación quitada",
              "Anheftung entfernt"
            )
      );
    } catch (err) {
      showToast(
        `${pick("Erreur", "Error", "Error", "Fehler")}: ${String(err)}`
      );
    }
  };

  const handleCopyCapture = async (path: string) => {
    try {
      await api.copyCaptureToClipboard(path);
      showToast(
        pick(
          "Copié — faites Ctrl+V sur Discord",
          "Copied — press Ctrl+V on Discord",
          "Copiado — pulsa Ctrl+V en Discord",
          "Kopiert — drücke Strg+V in Discord"
        )
      );
    } catch (err) {
      showToast(
        `${pick("Erreur copie", "Copy error", "Error al copiar", "Kopierfehler")}: ${String(err)}`
      );
    }
  };

  const handleSendToDiscord = async (path: string) => {
    if (!settings.discord_webhook_url?.trim()) {
      showToast(
        pick(
          "Configurez votre Webhook Discord dans Paramètres → Système",
          "Configure your Discord Webhook in Settings → System",
          "Configura tu Webhook de Discord en Ajustes → Sistema",
          "Konfiguriere deinen Discord-Webhook unter Einstellungen → System"
        )
      );
      setSettingsTab("system");
      setViewMode("settings");
      return;
    }
    try {
      const msg = await api.sendCaptureToDiscordWebhook(path);
      showToast(msg);
    } catch (err) {
      showToast(
        `${pick("Erreur Discord", "Discord error", "Error de Discord", "Discord-Fehler")}: ${String(err)}`
      );
    }
  };

  const handleAddBookmark = async () => {
    try {
      await api.addTimelineBookmark(
        pick(
          "Marqueur manuel",
          "Manual bookmark",
          "Marcador manual",
          "Manuelle Markierung"
        )
      );
      showToast(
        pick(
          "Marqueur posé sur le replay",
          "Bookmark placed on replay",
          "Marcador colocado en la repetición",
          "Markierung im Replay gesetzt"
        )
      );
    } catch (err) {
      showToast(
        `${pick("Erreur marqueur", "Bookmark error", "Error de marcador", "Markierungsfehler")}: ${String(err)}`
      );
    }
  };

  const handleAddCustomGame = async (
    name: string,
    exePath: string,
    heroUrl?: string,
    coverUrl?: string,
    igdbMetadata?: IgdbGameMetadata | null,
    logoUrl?: string,
    installDir?: string
  ) => {
    const created = await api.addCustomGame(name, exePath, heroUrl, coverUrl, igdbMetadata, logoUrl, installDir);
    await loadLibrary();
    setSelectedGameId(created.id);
    showToast(
      pick(
        `${created.name} ajouté à la bibliothèque`,
        `${created.name} added to library`,
        `${created.name} añadido a la biblioteca`,
        `${created.name} zur Bibliothek hinzugefügt`
      )
    );
  };

  const handleImportPlaynite = async (filePath: string) => {
    const result = await api.importPlayniteCustomGames(filePath);
    await loadLibrary();
    const updatedSettings = await api.getSettings();
    setSettings(updatedSettings);
    return result;
  };

  const handleSetCustomGameLogo = async (gameId: string, logoUrl: string | null) => {
    await api.setCustomGameLogo(gameId, logoUrl);
    await loadLibrary();
    setSettings(await api.getSettings());
    showToast(
      logoUrl
        ? pick("Logo du jeu mis à jour", "Game logo updated")
        : pick("Logo personnalisé retiré", "Custom logo removed")
    );
  };

  const handleSaveGameDiscordRpcProfile = async (gameId: string, profile: import("./types").GameDiscordRpcProfile) => {
    const updated = await api.setGameDiscordRpcProfile(gameId, profile); setSettings(updated);
    showToast(pick("Profil Discord RPC enregistré", "Discord RPC profile saved"));
  };

  const handleRemoveCustomGame = async (gameId: string) => {
    await api.removeCustomGame(gameId);
    await loadLibrary();
    showToast(
      pick(
        "Jeu local supprimé",
        "Local game removed",
        "Juego local eliminado",
        "Lokales Spiel entfernt"
      )
    );
  };

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void api
        .checkForUpdate()
        .then((res) => {
          if (!res.update_available) return;
          try {
            if ((localStorage.getItem("game_launcher_dismissed_update") ?? localStorage.getItem("kuro_dismissed_update")) === res.latest_version) {
              return;
            }
          } catch {
            // Ignore storage error
          }
          setAvailableUpdate(res);
        })
        .catch(() => {
          // Offline or GitHub rate limit: fail silently
        });
    }, 2500);
    return () => window.clearTimeout(timer);
  }, []);

  const handleCheckForUpdate = async (): Promise<UpdateCheckResult> => {
    const result = await api.checkForUpdate();
    setAvailableUpdate(result.update_available ? result : null);
    return result;
  };

  const handleInstallUpdate = async (
    targetUpdate: UpdateCheckResult | null = availableUpdate
  ) => {
    if (!targetUpdate) return;
    if (!targetUpdate.download_url || !targetUpdate.asset_name) {
      window.open(targetUpdate.release_url, "_blank", "noopener,noreferrer");
      return;
    }
    setInstallingUpdate(true);
    try {
      showToast(
        pick(
          `Téléchargement de Game Launcher v${targetUpdate.latest_version}...`,
          `Downloading Game Launcher v${targetUpdate.latest_version}...`
        )
      );
      await api.downloadAndInstallUpdate(
        targetUpdate.download_url,
        targetUpdate.asset_name
      );
      showToast(
        pick(
          "Installeur lancé !",
          "Installer launched!"
        )
      );
    } catch (err) {
      showToast(
        pick(
          `Mise à jour impossible: ${String(err)}`,
          `Update failed: ${String(err)}`
        )
      );
    } finally {
      setInstallingUpdate(false);
    }
  };

  const handleDismissUpdate = () => {
    if (availableUpdate) {
      try {
        localStorage.setItem("game_launcher_dismissed_update", availableUpdate.latest_version);
      } catch {
        // Ignore
      }
    }
    setAvailableUpdate(null);
  };

  const handleSelectGame = (game: Game) => {
    setSelectedGameId(game.id);
    setHeroSelectionNonce((n) => n + 1);
    if (viewMode !== "hero") {
      setViewMode("hero");
    }
    heroScrollRef.current?.scrollTo({ top: 0, behavior: "smooth" });
  };

  return (
    <I18nProvider language={lang}>
      <MotionConfig reducedMotion={settings.reduced_motion ? "always" : "user"}>
      <div className={`relative h-screen w-screen overflow-hidden bg-zinc-950 text-white select-none ${settings.reduced_motion ? "perf-eco" : ""}`}>
        {/* Dynamic Hero Background (randomized on selection unless custom, plus slideshow) */}
        <HeroBackdrop
          game={selectedGame}
          dimmed={viewMode !== "hero"}
          vignette={settings.hero_vignette ?? "normal"}
          customHeroUrl={selectedGame ? settings.custom_heroes?.[selectedGame.id] ?? null : null}
          reducedMotion={settings.reduced_motion ?? false}
          selectionNonce={heroSelectionNonce}
          shuffleImages={selectedGame ? settings.hero_shuffle_images?.[selectedGame.id] ?? [] : []}
        />

        {/* Left Navigation Dock */}
        <LeftDock
          activeView={viewMode}
          onSelectView={(mode) => {
            if (mode === "library") setLibraryFilter("all");
            if (mode === "settings") setSettingsTab("activity");
            setViewMode(mode);
          }}
          onRefresh={() => void loadLibrary()}
          refreshing={refreshingLibrary}
        />

        {/* Frameless Title Bar + Top-Right Quick Game Dock & Profile */}
        <TopBar
          quickGames={quickDockGames}
          allGames={sortedGames}
          selectedGameId={selectedGame?.id ?? null}
          profile={social?.profile ?? null}
          profileCustom={settings.profile_custom}
          socialLoading={socialLoading}
          showGameAndProfile={viewMode === "hero"}
          showFavorites={settings.show_favorites_bar ?? true}
          showProfile={settings.show_profile_pill ?? true}
          heroScrolled={heroScrolled}
          onSelectGame={handleSelectGame}
          onPlayGame={(g) => void handlePlay(g)}
          onOpenLibrary={() => {
            setLibraryFilter("all");
            setViewMode("library");
          }}
          onRefreshSocial={() => void loadSocial()}
          onUpdateProfileCustom={handleUpdateProfileCustom}
        />

        {/* Right Friends Dock */}
        {hasFriendsDock && <FriendsDock friends={social?.friends ?? []} />}

        {/* Main Hero Foreground View + Scrollable Game Dossier below */}
        {viewMode === "hero" && (
          <div
            ref={heroScrollRef}
            onScroll={(e) => {
              const scrolled = e.currentTarget.scrollTop > 60;
              if (scrolled !== heroScrolled) setHeroScrolled(scrolled);
            }}
            className="relative z-10 h-full w-full overflow-y-auto no-scrollbar"
            onTouchStart={(event) => {
              const touch = event.changedTouches[0];
              if (touch) heroTouchStartRef.current = { x: touch.clientX, y: touch.clientY };
            }}
            onTouchEnd={(event) => {
              const start = heroTouchStartRef.current;
              heroTouchStartRef.current = null;
              const touch = event.changedTouches[0];
              if (!start || !touch) return;
              const dx = touch.clientX - start.x;
              const dy = touch.clientY - start.y;
              if (Math.abs(dx) < 55 || Math.abs(dx) < Math.abs(dy) * 1.25) return;
              stepQuickDockGame(dx < 0 ? 1 : -1);
            }}
          >
            <main
              className={`relative h-screen w-full flex items-center justify-between pl-28 pt-16 pb-20 ${
                hasFriendsDock ? "pr-28" : "pr-10"
              }`}
            >
              {(!initialLoading || selectedGame) && (
                <HeroDetails
                  game={selectedGame}
                  launching={launching}
                  stopping={stopping}
                  isRunning={
                    selectedGame ? runningGameIds.has(selectedGame.id) : false
                  }
                  justLaunched={justLaunched}
                  onPlay={(g) => void handlePlay(g)}
                  onStop={(g) => void handleStop(g)}
                  onToggleFavorite={(g) => void handleToggleFavorite(g)}
                  onOpenSettings={() => setViewMode("settings")}
                />
              )}

              {settings.show_favorites_bar ?? true ? (
                <HeroQuickDock
                  games={quickDockGames}
                  selectedGameId={selectedGame?.id ?? null}
                  onSelectGame={handleSelectGame}
                  onOpenLibrary={() => {
                    setLibraryFilter("all");
                    setViewMode("library");
                  }}
                />
              ) : null}
            </main>

            <GameDossier
              game={selectedGame}
              gameDailyMinutes={
                selectedGame
                  ? analytics.game_daily_minutes?.[selectedGame.id]
                  : undefined
              }
              hasCustomHero={Boolean(
                selectedGame && settings.custom_heroes?.[selectedGame.id]
              )}
              customHeroUrl={selectedGame ? settings.custom_heroes?.[selectedGame.id] ?? null : null}
              shuffleImages={selectedGame ? settings.hero_shuffle_images?.[selectedGame.id] ?? [] : []}
              onUpdateShuffleImages={(gameId, images) =>
                handleUpdatePreferences({
                  hero_shuffle_images: {
                    ...(settings.hero_shuffle_images ?? {}),
                    [gameId]: images,
                  },
                })
              }
              hasFriendsDock={hasFriendsDock}
              onSetCustomHero={handleSetCustomHero}
              onOpenFolder={handleOpenFolder}
            />
          </div>
        )}

        {/* Full-screen overlays: one at a time, so a leaving view never shows through the next */}
        <AnimatePresence
          custom={nav.instant}
          onExitComplete={() => dlog("nav", "overlay exit complete", { viewMode })}
        >
          {/* Full Library Grid Overlay */}
          {viewMode === "library" && (
            <LibraryGrid
              key="library"
              games={sortedGames}
              uninstalledGames={uninstalledSteamGames}
              showUninstalled={showUninstalledSteam}
              loadingUninstalled={loadingUninstalled}
              onToggleShowUninstalled={handleToggleShowUninstalled}
              runningGameIds={runningGameIds}
              initialFilter={libraryFilter}
              defaultSort={settings.default_sort ?? "recent"}
              hasFriendsDock={hasFriendsDock}
              onSelectGame={handleSelectGame}
              onPlayGame={(g) => void handlePlay(g)}
              onStopGame={(g) => void handleStop(g)}
              onToggleFavorite={(g) => void handleToggleFavorite(g)}
              onOpenSettings={() => {
                setSettingsTab("local");
                setViewMode("settings");
              }}
              onClose={() => setViewMode("hero")}
            />
          )}

          {/* Captures & Clips Overlay */}
          {viewMode === "captures" && (
            <CapturesView
              key="captures"
              captures={captures}
              replayStatus={replayStatus}
              togglingReplay={togglingReplay}
              savingClip={savingClip}
              takingScreen={takingScreen}
              hasFriendsDock={hasFriendsDock}
              hasDiscordWebhook={Boolean(settings.discord_webhook_url?.trim())}
              onToggleReplay={handleToggleReplay}
              onSaveClip={handleSaveClip}
              onAddBookmark={handleAddBookmark}
              onTogglePin={handleTogglePinCapture}
              onCopyCapture={handleCopyCapture}
              onSendToDiscord={handleSendToDiscord}
              onTakeScreenshot={handleTakeScreenshot}
              onDeleteCapture={handleDeleteCapture}
              onApplyAudioVolumes={handleApplyCaptureAudioVolumes}
              onOpenFolder={handleOpenCapturesFolder}
              onOpenCaptureSettings={() => {
                setSettingsTab("captures");
                setViewMode("settings");
              }}
              onClose={() => setViewMode("hero")}
            />
          )}

          {/* Settings & Activity Overlay */}
          {viewMode === "settings" && (
            <SettingsView
              key="settings"
              settings={settings}
              analytics={analytics}
              initialTab={settingsTab}
              games={games}
              steamPath={steamPath}
              epicPath={epicPath}
              profile={social?.profile ?? null}
              hasFriendsDock={hasFriendsDock}
              gamepadNavigationEnabled={gamepadNavigationEnabled}
              onGamepadNavigationChange={setGamepadNavigationEnabled}
              onUpdatePreferences={handleUpdatePreferences}
              onUpdateCaptureSettings={handleUpdateCaptureSettings}
              onUpdateBoostSettings={handleUpdateBoostSettings}
              onApplyBoostPreset={handleApplyBoostPreset}
              onUpdateDiscordSettings={handleUpdateDiscordSettings}
              onResetCustomHeroes={handleResetCustomHeroes}
              onRefreshBoostStatus={() => void loadRunningGames()}
              onAddCustomGame={handleAddCustomGame}
              onSetCustomGameLogo={handleSetCustomGameLogo}
              onSaveGameDiscordRpcProfile={handleSaveGameDiscordRpcProfile}
              onRemoveCustomGame={handleRemoveCustomGame}
              onImportPlaynite={handleImportPlaynite}
              availableUpdate={availableUpdate}
              onCheckForUpdate={handleCheckForUpdate}
              onInstallUpdate={handleInstallUpdate}
              onRescanSteam={() => void loadLibrary()}
              onClose={() => setViewMode("hero")}
            />
          )}
        </AnimatePresence>

        {/* Startup Loading Screen */}
        <AnimatePresence>
          {initialLoading && (
            <motion.div
              data-tauri-drag-region
              initial={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.35, ease: [0.22, 1, 0.36, 1] }}
              className="fixed inset-0 z-[120] bg-black flex flex-col items-center justify-center gap-6 select-none"
            >
              <motion.div
                initial={{ opacity: 0, scale: 0.92 }}
                animate={{ opacity: 1, scale: 1 }}
                transition={{ duration: 0.35, ease: [0.22, 1, 0.36, 1] }}
                className="flex items-center justify-center text-white pointer-events-none"
              >
                <BrandLogo className="w-14 h-14" />
              </motion.div>

              <div className="flex flex-col items-center gap-3 pointer-events-none">
                <div className="w-40 h-[2px] rounded-full bg-white/10 overflow-hidden relative">
                  <motion.div
                    className="absolute inset-y-0 w-16 rounded-full bg-white"
                    initial={{ x: -64 }}
                    animate={{ x: 160 }}
                    transition={{
                      repeat: Infinity,
                      duration: 1.05,
                      ease: "easeInOut",
                    }}
                  />
                </div>
                <span className="text-[11px] uppercase tracking-[0.2em] text-white/45 font-medium">
                  {bootMessage}
                </span>
              </div>
            </motion.div>
          )}
        </AnimatePresence>

        {/* Automatic Update Notification */}
        <AnimatePresence>
          {availableUpdate && (
            <motion.div
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: 8 }}
              className="fixed bottom-5 left-24 z-50 flex items-center gap-3 px-4 py-2.5 rounded-2xl bg-black/95 border border-white/15 shadow-[0_16px_40px_rgba(0,0,0,0.85)] text-xs text-white"
            >
              <span className="w-2 h-2 rounded-full bg-emerald-400 shrink-0" />
              <div className="flex flex-col">
                <span className="font-semibold">
                  {pick(
                    `Mise à jour disponible : v${availableUpdate.latest_version}`,
                    `Update available: v${availableUpdate.latest_version}`
                  )}
                </span>
                <span className="text-[11px] text-white/50">
                  {pick(
                    `Version actuelle v${availableUpdate.current_version}`,
                    `Current v${availableUpdate.current_version}`
                  )}
                </span>
              </div>
              <button
                type="button"
                disabled={installingUpdate}
                onClick={() => void handleInstallUpdate()}
                className="ml-1 h-7 px-3 rounded-full bg-white text-zinc-950 font-semibold hover:bg-zinc-100 transition disabled:opacity-60"
              >
                {installingUpdate
                  ? pick("Téléchargement...", "Downloading...")
                  : pick("Mettre à jour", "Update")}
              </button>
              <a
                href={availableUpdate.release_url}
                target="_blank"
                rel="noreferrer"
                className="text-[11px] text-white/60 hover:text-white underline"
              >
                {pick("Notes", "Notes")}
              </a>
              <button
                type="button"
                onClick={handleDismissUpdate}
                aria-label={pick("Ignorer", "Dismiss")}
                className="text-white/45 hover:text-white pl-1"
              >
                ×
              </button>
            </motion.div>
          )}
        </AnimatePresence>

        {/* Discreet toast notification */}
        <AnimatePresence>
          {toast && (
            <motion.div
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: 8 }}
              className={`fixed bottom-5 z-50 px-4 py-2 rounded-full bg-black/85 backdrop-blur-xl text-xs font-medium text-white shadow-xl ${
                hasFriendsDock ? "right-28" : "right-8"
              }`}
            >
              {toast}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </MotionConfig>
    </I18nProvider>
  );
}
