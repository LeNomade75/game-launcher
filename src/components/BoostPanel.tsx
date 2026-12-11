import { useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { ChevronDown, Loader2, RotateCcw } from "lucide-react";
import type { BoostPreset, BoostSettings, BoostStatus, CacheCleanResult, PlatformInfo } from "../types";
import { api } from "../lib/tauri";
import { useI18n } from "../lib/i18n";
import { CorbelSwitch } from "./SettingsView";

const CALM: [number, number, number, number] = [0.16, 1, 0.3, 1];

interface ToggleSpec {
  key: keyof BoostSettings;
  title: string;
  desc: string;
  /** Hidden when the OS lacks the feature. */
  show?: boolean;
  fallback?: boolean;
}

/** Settings → Boost: session status, presets, auto-detection and advanced switches. */
export function BoostPanel({
  boostCfg,
  boostStatus,
  platform,
  setBoostStatus,
  onApplyBoostPreset,
  applyBoostPatch,
  onRefreshBoostStatus,
}: {
  boostCfg: BoostSettings;
  boostStatus: BoostStatus | null;
  platform: PlatformInfo | null;
  setBoostStatus: (s: BoostStatus) => void;
  onApplyBoostPreset: (preset: BoostPreset) => Promise<void>;
  applyBoostPatch: (patch: Partial<BoostSettings>) => Promise<void>;
  onRefreshBoostStatus?: () => void;
}) {
  const { pick } = useI18n();
  const [running, setRunning] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [applyingTweaks, setApplyingTweaks] = useState(false);
  const [cleanResult, setCleanResult] = useState<CacheCleanResult | null>(null);
  const [advancedOpen, setAdvancedOpen] = useState(false);

  const active = Boolean(boostStatus?.active);
  const protectedCount = boostStatus?.protected_pids_count ?? 0;
  const gameName = boostStatus?.boosted_game || boostStatus?.foreground_boosted_app || null;
  const isWindows = platform?.os === "windows";

  const runAction = async (setBusy: (b: boolean) => void, fn: () => Promise<BoostStatus>) => {
    setBusy(true);
    try {
      setBoostStatus(await fn());
      onRefreshBoostStatus?.();
    } finally {
      setBusy(false);
    }
  };

  const presets: { id: BoostPreset; name: string; desc: string }[] = [
    {
      id: "balanced",
      name: pick("Équilibré", "Balanced", "Equilibrado", "Ausgewogen", "Zrównoważony"),
      desc: pick(
        "Priorité au jeu, apps en retrait. Ne touche pas à l'alimentation : idéal sur batterie.",
        "Game first, background apps held back. Leaves power settings alone: ideal on battery.",
        "Prioridad al juego y apps en segundo plano contenidas. No toca la energía: ideal con batería.",
        "Spiel zuerst, Hintergrund-Apps gebremst. Energie bleibt unverändert: ideal im Akkubetrieb.",
        "Gra na pierwszym miejscu, aplikacje w tle ograniczone. Bez zmian zasilania: idealne na baterii."
      ),
    },
    {
      id: "competitive",
      name: pick("Compétitif", "Competitive", "Competitivo", "Kompetitiv", "Rywalizacja"),
      desc: pick(
        "Le bon réglage pour la plupart des jeux : performances max, RAM libérée, jeux détectés automatiquement.",
        "The right pick for most games: max performance, RAM freed, games detected automatically.",
        "La mejor opción para la mayoría: rendimiento máximo, RAM liberada, juegos detectados solos.",
        "Die richtige Wahl für die meisten Spiele: maximale Leistung, RAM frei, Spiele automatisch erkannt.",
        "Najlepszy wybór dla większości gier: maks. wydajność, zwolniona RAM, automatyczne wykrywanie gier."
      ),
    },
    {
      id: "extreme",
      name: pick("Extrême", "Extreme", "Extremo", "Extrem", "Ekstremalny"),
      desc: pick(
        "Tout activé, y compris la capture Xbox Game Bar coupée. Pour tirer chaque image.",
        "Everything on, Xbox Game Bar capture turned off too. For every last frame.",
        "Todo activado, incluida la captura de Xbox Game Bar desactivada. Para cada fotograma.",
        "Alles an, auch die Xbox-Game-Bar-Aufnahme aus. Für jedes letzte Bild.",
        "Wszystko włączone, także wyłączone nagrywanie Xbox Game Bar. Dla każdej klatki."
      ),
    },
  ];
  const currentPreset = boostCfg.profile ?? "competitive";

  const groups: { title: string; items: ToggleSpec[] }[] = [
    {
      title: pick("Processeur", "Processor", "Procesador", "Prozessor", "Procesor"),
      items: [
        {
          key: "high_cpu_priority",
          title: pick("Priorité haute pour le jeu", "High priority for the game", "Prioridad alta para el juego", "Hohe Priorität für das Spiel", "Wysoki priorytet dla gry"),
          desc: pick("Le jeu passe avant les autres programmes quand le processeur est chargé.", "The game goes first when the CPU is busy.", "El juego va primero cuando la CPU está ocupada.", "Das Spiel hat Vorrang, wenn die CPU ausgelastet ist.", "Gra ma pierwszeństwo, gdy procesor jest obciążony."),
        },
        {
          key: "cpu_sets_optimization",
          title: pick("Cœurs performance pour le jeu", "Performance cores for the game", "Núcleos de rendimiento para el juego", "Leistungskerne für das Spiel", "Rdzenie wydajnościowe dla gry"),
          desc: pick("Processeurs Intel hybrides : le jeu sur les P-cores, l'arrière-plan sur les E-cores.", "Hybrid Intel CPUs: game on P-cores, background on E-cores.", "CPU Intel híbridas: juego en P-cores, segundo plano en E-cores.", "Hybride Intel-CPUs: Spiel auf P-Kernen, Hintergrund auf E-Kernen.", "Hybrydowe CPU Intel: gra na rdzeniach P, tło na rdzeniach E."),
          fallback: true,
        },
        {
          key: "eco_qos_background",
          title: pick("Mode efficacité pour l'arrière-plan", "Efficiency mode for background apps", "Modo eficiencia en segundo plano", "Effizienzmodus für Hintergrund-Apps", "Tryb wydajności dla aplikacji w tle"),
          desc: pick("Windows ralentit les apps en arrière-plan et ne bride jamais le jeu.", "Windows slows background apps and never throttles the game.", "Windows frena las apps en segundo plano y nunca limita el juego.", "Windows bremst Hintergrund-Apps und drosselt nie das Spiel.", "Windows spowalnia aplikacje w tle i nigdy nie dławi gry."),
          show: platform?.eco_qos,
          fallback: true,
        },
        {
          key: "pro_balance_dynamic",
          title: pick("Calmer les pics CPU", "Tame CPU spikes", "Calmar picos de CPU", "CPU-Spitzen dämpfen", "Uspokajanie skoków CPU"),
          desc: pick("Une app qui s'emballe pendant la partie est mise en retrait (audio, anti-cheat et Discord jamais touchés).", "An app spiking mid-game is held back (audio, anti-cheat and Discord never touched).", "Una app que se dispara se contiene (audio, anti-cheat y Discord nunca se tocan).", "Eine ausreißende App wird gebremst (Audio, Anti-Cheat und Discord nie).", "Aplikacja z nagłym skokiem jest ograniczana (audio, anti-cheat i Discord nietknięte)."),
          fallback: true,
        },
        {
          key: "throttle_background_apps",
          title: pick("Navigateurs et launchers en retrait", "Hold back browsers & launchers", "Navegadores y launchers en segundo plano", "Browser & Launcher bremsen", "Ogranicz przeglądarki i launchery"),
          desc: pick("Chrome, Edge, Spotify, OneDrive, logiciels RGB… pendant la partie. Rendus dès que tu reviens dessus.", "Chrome, Edge, Spotify, OneDrive, RGB tools… while you play. Released as soon as you switch back.", "Chrome, Edge, Spotify, OneDrive, RGB… mientras juegas. Liberados al volver a ellos.", "Chrome, Edge, Spotify, OneDrive, RGB-Tools… beim Spielen. Freigegeben, sobald du zurückwechselst.", "Chrome, Edge, Spotify, OneDrive, RGB… podczas gry. Zwalniane po powrocie do nich."),
        },
      ],
    },
    {
      title: pick("Système", "System", "Sistema", "System", "System"),
      items: [
        {
          key: "high_performance_power",
          title: pick("Alimentation performances max", "Max performance power plan", "Energía de máximo rendimiento", "Höchstleistungs-Energieplan", "Plan zasilania maks. wydajności"),
          desc: pick("Seulement pendant la partie, ton plan habituel revient ensuite.", "Only while playing, your usual plan comes back after.", "Solo durante la partida, luego vuelve tu plan habitual.", "Nur beim Spielen, danach kommt dein üblicher Plan zurück.", "Tylko podczas gry, potem wraca zwykły plan."),
          show: platform?.power_profile,
        },
        {
          key: "trim_ram_on_launch",
          title: pick("Libérer la RAM", "Free up RAM", "Liberar RAM", "RAM freigeben", "Zwalnianie RAM"),
          desc: pick("Récupère la mémoire des navigateurs et launchers au lancement, puis seulement si elle manque.", "Reclaims memory from browsers and launchers at launch, then only when running low.", "Recupera memoria de navegadores y launchers al iniciar, y luego solo si falta.", "Holt Speicher von Browsern und Launchern beim Start zurück, danach nur bei Knappheit.", "Odzyskuje pamięć przeglądarek i launcherów przy starcie, potem tylko gdy brakuje."),
          show: platform?.ram_trim,
        },
        {
          key: "high_res_timer",
          title: pick("Horloge haute précision", "High-precision timer", "Temporizador de alta precisión", "Hochpräziser Timer", "Zegar wysokiej precyzji"),
          desc: pick("Minuterie système à 0,5 ms pendant la partie.", "0.5 ms system timer while playing.", "Temporizador de 0,5 ms durante la partida.", "0,5-ms-Systemtimer beim Spielen.", "Zegar systemowy 0,5 ms podczas gry."),
          show: platform?.timer_resolution,
          fallback: true,
        },
        {
          key: "enable_windows_game_mode",
          title: pick("Mode Jeu Windows", "Windows Game Mode", "Modo Juego de Windows", "Windows-Spielmodus", "Tryb gry Windows"),
          desc: pick("S'assure que le Mode Jeu de Windows est activé.", "Makes sure Windows Game Mode is on.", "Comprueba que el Modo Juego esté activado.", "Stellt sicher, dass der Spielmodus aktiv ist.", "Upewnia się, że Tryb gry jest włączony."),
          show: platform?.windows_game_mode,
        },
        {
          key: "disable_game_dvr",
          title: pick("Couper l'enregistrement Xbox Game Bar", "Turn off Xbox Game Bar recording", "Desactivar la grabación de Xbox Game Bar", "Xbox-Game-Bar-Aufnahme aus", "Wyłącz nagrywanie Xbox Game Bar"),
          desc: pick("Inutile avec le replay Kuro, et il consomme des ressources.", "Redundant with Kuro replay, and it costs resources.", "Innecesario con el replay de Kuro y consume recursos.", "Überflüssig mit Kuro-Replay und kostet Leistung.", "Zbędne przy replay Kuro i zużywa zasoby."),
          show: platform?.game_dvr,
        },
      ],
    },
    {
      title: pick("Graphismes & souris", "Graphics & mouse", "Gráficos y ratón", "Grafik & Maus", "Grafika i mysz"),
      items: [
        {
          key: "directx_gpu_optimizations",
          title: pick("GPU dédié + DirectFlip", "Dedicated GPU + DirectFlip", "GPU dedicada + DirectFlip", "Dedizierte GPU + DirectFlip", "Dedykowane GPU + DirectFlip"),
          desc: pick("Force la carte graphique dédiée pour chaque jeu et réduit la latence en mode fenêtré.", "Forces the dedicated graphics card for each game and lowers windowed latency.", "Fuerza la gráfica dedicada en cada juego y reduce la latencia en ventana.", "Erzwingt die dedizierte Grafikkarte pro Spiel und senkt die Fensterlatenz.", "Wymusza dedykowaną kartę dla każdej gry i zmniejsza opóźnienie w oknie."),
          show: platform?.directx,
          fallback: true,
        },
        {
          key: "disable_mouse_accel",
          title: pick("Souris 1:1 (sans accélération)", "1:1 mouse (no acceleration)", "Ratón 1:1 (sin aceleración)", "1:1-Maus (ohne Beschleunigung)", "Mysz 1:1 (bez akceleracji)"),
          desc: pick("Visée constante en jeu, l'accélération revient après la partie.", "Consistent aim in game, acceleration comes back afterwards.", "Puntería constante, la aceleración vuelve después.", "Konstantes Zielen, Beschleunigung kommt danach zurück.", "Stałe celowanie, akceleracja wraca po grze."),
          show: platform?.mouse_accel,
          fallback: false,
        },
      ],
    },
  ];

  const visibleItems = groups.flatMap((g) => g.items).filter((i) => i.show !== false);
  const enabledCount = visibleItems.filter((i) => Boolean(boostCfg[i.key] ?? i.fallback)).length;

  const systemFlags = boostStatus
    ? ([
        platform?.windows_game_mode ? [pick("Mode Jeu", "Game Mode", "Modo Juego", "Spielmodus", "Tryb gry"), boostStatus.game_mode_enabled] : null,
        platform?.directx ? ["HAGS", boostStatus.hags_enabled] : null,
        platform?.directx ? ["DirectFlip", boostStatus.direct_flip_enabled] : null,
        platform?.mouse_accel ? [pick("Souris 1:1", "1:1 mouse", "Ratón 1:1", "1:1-Maus", "Mysz 1:1"), boostStatus.mouse_accel_disabled] : null,
      ].filter(Boolean) as [string, boolean][])
    : [];

  const secondaryBtn =
    "inline-flex items-center gap-1.5 h-8 px-3.5 rounded-full text-xs font-medium text-white/70 hover:text-white hover:bg-white/[0.08] transition disabled:opacity-50";

  return (
    <div className="flex flex-col gap-5 pb-6">
      {/* Session status */}
      <div className="rounded-2xl bg-white/[0.04] border border-white/[0.07] p-5 flex flex-col gap-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="min-w-0">
            <div className="text-xs font-medium text-white/45 uppercase tracking-wider">Boost</div>
            <div className="mt-1.5 text-base font-semibold text-white">
              {active
                ? gameName ?? pick("Session de jeu en cours", "Game session running", "Sesión de juego activa", "Spielsitzung läuft", "Sesja gry trwa")
                : pick("Aucun jeu en cours", "No game running", "Ningún juego en curso", "Kein Spiel aktiv", "Brak uruchomionej gry")}
            </div>
            <p className="text-xs text-white/45 mt-0.5 max-w-xl">
              {active
                ? protectedCount > 0
                  ? pick(
                      "Optimisations appliquées. L'anti-cheat du jeu bloque le changement de priorité : le reste est actif.",
                      "Optimizations applied. The game's anti-cheat blocks the priority change; everything else is active.",
                      "Optimizaciones aplicadas. El anti-cheat bloquea el cambio de prioridad; el resto está activo.",
                      "Optimierungen aktiv. Das Anti-Cheat blockiert die Prioritätsänderung, der Rest ist aktiv.",
                      "Optymalizacje włączone. Anti-cheat blokuje zmianę priorytetu, reszta działa."
                    )
                  : pick("Optimisations appliquées, tout sera restauré à la fermeture du jeu.", "Optimizations applied, everything is restored when the game closes.", "Optimizaciones aplicadas, todo se restaura al cerrar el juego.", "Optimierungen aktiv, beim Beenden wird alles wiederhergestellt.", "Optymalizacje włączone, wszystko wróci po zamknięciu gry.")
                : pick(
                    "S'active tout seul au lancement d'un jeu.",
                    "Turns on by itself when a game starts.",
                    "Se activa solo al iniciar un juego.",
                    "Schaltet sich beim Spielstart von selbst ein.",
                    "Włącza się sam przy starcie gry."
                  )}
            </p>
          </div>
          <div className="flex items-center gap-3">
            <span className="text-xs text-white/55">
              {pick("Automatique", "Automatic", "Automático", "Automatisch", "Automatycznie")}
            </span>
            <CorbelSwitch
              on={boostCfg.auto_boost_on_launch}
              label={pick("Boost automatique", "Auto boost", "Boost automático", "Auto-Boost", "Auto boost")}
              onChange={(next) => void applyBoostPatch({ auto_boost_on_launch: next })}
            />
          </div>
        </div>

        {boostStatus && (
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-x-6 gap-y-4 py-4 border-y border-white/[0.07]">
            <Stat
              label={pick("Processeur", "Processor", "Procesador", "Prozessor", "Procesor")}
              value={`${Math.round(boostStatus.cpu_usage_pct)} %`}
              hint={boostStatus.cpu_topology.label}
            />
            <Stat
              label={pick("Mémoire libre", "Free memory", "Memoria libre", "Freier Speicher", "Wolna pamięć")}
              value={`${boostStatus.ram_available_gb.toFixed(1)} Go`}
              hint={
                boostStatus.ram_freed_mb > 0
                  ? pick(`${boostStatus.ram_freed_mb} Mo récupérés`, `${boostStatus.ram_freed_mb} MB reclaimed`, `${boostStatus.ram_freed_mb} MB recuperados`, `${boostStatus.ram_freed_mb} MB zurückgeholt`, `odzyskano ${boostStatus.ram_freed_mb} MB`)
                  : pick(`sur ${boostStatus.ram_total_gb.toFixed(0)} Go`, `of ${boostStatus.ram_total_gb.toFixed(0)} GB`, `de ${boostStatus.ram_total_gb.toFixed(0)} GB`, `von ${boostStatus.ram_total_gb.toFixed(0)} GB`, `z ${boostStatus.ram_total_gb.toFixed(0)} GB`)
              }
            />
            <Stat
              label={pick("Alimentation", "Power", "Energía", "Energie", "Zasilanie")}
              value={boostStatus.power_plan_name || "—"}
              hint={systemFlags.filter(([, on]) => on).map(([l]) => l).join(" · ") || undefined}
            />
            <Stat
              label={pick("Arrière-plan", "Background", "Segundo plano", "Hintergrund", "Tło")}
              value={pick(
                `${Math.max(boostStatus.eco_qos_apps_count, boostStatus.throttled_apps_count)} app(s) en retrait`,
                `${Math.max(boostStatus.eco_qos_apps_count, boostStatus.throttled_apps_count)} app(s) held back`,
                `${Math.max(boostStatus.eco_qos_apps_count, boostStatus.throttled_apps_count)} app(s) contenidas`,
                `${Math.max(boostStatus.eco_qos_apps_count, boostStatus.throttled_apps_count)} App(s) gebremst`,
                `${Math.max(boostStatus.eco_qos_apps_count, boostStatus.throttled_apps_count)} apl. ograniczonych`
              )}
              hint={boostStatus.contained_apps.slice(0, 3).map((n) => n.replace(/\.exe$/i, "")).join(", ") || undefined}
            />
          </div>
        )}

        <div className="flex flex-wrap items-center justify-end gap-2">
          {active && (
            <button type="button" onClick={() => void runAction(() => {}, api.restoreBoost)} className={secondaryBtn}>
              <RotateCcw className="w-3.5 h-3.5" />
              {pick("Restaurer", "Restore", "Restaurar", "Zurücksetzen", "Przywróć")}
            </button>
          )}
          <button
            type="button"
            disabled={cleaning}
            onClick={async () => {
              setCleaning(true);
              try {
                setCleanResult(await api.cleanShaderAndTempCache());
              } finally {
                setCleaning(false);
              }
            }}
            className={secondaryBtn}
          >
            {cleaning && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
            {pick("Vider les caches GPU", "Clear GPU caches", "Vaciar cachés GPU", "GPU-Caches leeren", "Wyczyść cache GPU")}
          </button>
          {isWindows && (
            <button
              type="button"
              disabled={applyingTweaks}
              onClick={() => void runAction(setApplyingTweaks, api.applyWindowsGamingBaseline)}
              className={secondaryBtn}
            >
              {applyingTweaks && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
              {pick("Réglages Windows", "Windows tweaks", "Ajustes de Windows", "Windows-Tweaks", "Ustawienia Windows")}
            </button>
          )}
          <button
            type="button"
            disabled={running}
            onClick={() => void runAction(setRunning, api.runManualBoost)}
            className="inline-flex items-center gap-1.5 h-8 px-4 rounded-full bg-white text-zinc-950 font-semibold text-xs hover:bg-zinc-200 transition disabled:opacity-50"
          >
            {running && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
            {pick("Booster maintenant", "Boost now", "Potenciar ahora", "Jetzt boosten", "Przyspiesz teraz")}
          </button>
        </div>

        {cleanResult && (
          <div className="text-xs text-white/60">
            {pick(
              `${cleanResult.freed_mb} Mo libérés · ${cleanResult.files_removed} fichier(s)`,
              `${cleanResult.freed_mb} MB freed · ${cleanResult.files_removed} file(s)`,
              `${cleanResult.freed_mb} MB liberados · ${cleanResult.files_removed} archivo(s)`,
              `${cleanResult.freed_mb} MB frei · ${cleanResult.files_removed} Datei(en)`,
              `Zwolniono ${cleanResult.freed_mb} MB · plików: ${cleanResult.files_removed}`
            )}
            {cleanResult.sources_cleaned.length > 0 ? ` (${cleanResult.sources_cleaned.join(", ")})` : ""}
          </div>
        )}
      </div>

      {/* Presets */}
      <div>
        <div className="mb-2.5 text-xs font-medium text-white/45 uppercase tracking-wider">
          {pick("Profil", "Profile", "Perfil", "Profil", "Profil")}
        </div>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
          {presets.map((p) => {
            const on = currentPreset === p.id;
            return (
              <button
                key={p.id}
                type="button"
                onClick={() => void onApplyBoostPreset(p.id)}
                className={`text-left rounded-2xl p-4 border transition ${
                  on ? "bg-white/[0.07] border-white/30" : "bg-white/[0.03] border-white/[0.07] hover:border-white/15"
                }`}
              >
                <div className="flex items-center justify-between">
                  <span className="text-sm font-medium text-white">{p.name}</span>
                  <span
                    className={`w-4 h-4 rounded-full border transition ${
                      on ? "border-white bg-white shadow-[inset_0_0_0_3px_rgb(24,24,27)]" : "border-white/25"
                    }`}
                  />
                </div>
                <p className="mt-1.5 text-xs leading-relaxed text-white/45">{p.desc}</p>
              </button>
            );
          })}
        </div>
      </div>

      {/* Auto-detection of games started outside Kuro */}
      <div className="rounded-2xl bg-white/[0.03] border border-white/[0.07] px-5 py-4 flex items-center justify-between gap-4">
        <div>
          <div className="text-sm font-medium text-white">
            {pick("Détecter aussi les jeux lancés hors de Kuro", "Also detect games started outside Kuro", "Detectar también juegos abiertos fuera de Kuro", "Auch außerhalb von Kuro gestartete Spiele erkennen", "Wykrywaj też gry uruchomione poza Kuro")}
          </div>
          <div className="text-xs text-white/45 mt-0.5">
            {isWindows
              ? pick(
                  "Toute appli plein écran au premier plan est boostée. Rien ne change sur le bureau.",
                  "Any fullscreen app in the foreground gets boosted. Nothing changes on the desktop.",
                  "Cualquier app a pantalla completa en primer plano se potencia. Nada cambia en el escritorio.",
                  "Jede Vollbild-App im Vordergrund wird geboostet. Auf dem Desktop ändert sich nichts.",
                  "Każda pełnoekranowa aplikacja na pierwszym planie jest przyspieszana. Pulpit bez zmian."
                )
              : pick(
                  "Garde le jeu au premier plan prioritaire pendant une partie détectée.",
                  "Keeps the foreground game prioritized during a detected session.",
                  "Mantiene priorizado el juego en primer plano durante una sesión detectada.",
                  "Hält das Vordergrundspiel während einer erkannten Sitzung priorisiert.",
                  "Utrzymuje priorytet gry na pierwszym planie podczas wykrytej sesji."
                )}
          </div>
        </div>
        <CorbelSwitch
          on={boostCfg.realtime_boost ?? true}
          label={pick("Détection automatique", "Auto detection", "Detección automática", "Auto-Erkennung", "Automatyczne wykrywanie")}
          onChange={(next) => void applyBoostPatch({ realtime_boost: next })}
        />
      </div>

      {/* Advanced */}
      <div className="rounded-2xl bg-white/[0.03] border border-white/[0.07] overflow-hidden">
        <button
          type="button"
          onClick={() => setAdvancedOpen((o) => !o)}
          className="w-full px-5 py-4 flex items-center justify-between gap-4 hover:bg-white/[0.03] transition"
        >
          <div className="text-left">
            <div className="text-sm font-medium text-white">
              {pick("Réglages avancés", "Advanced settings", "Ajustes avanzados", "Erweiterte Einstellungen", "Ustawienia zaawansowane")}
            </div>
            <div className="text-xs text-white/45 mt-0.5">
              {pick(
                `${enabledCount} sur ${visibleItems.length} optimisations actives`,
                `${enabledCount} of ${visibleItems.length} optimizations on`,
                `${enabledCount} de ${visibleItems.length} optimizaciones activas`,
                `${enabledCount} von ${visibleItems.length} Optimierungen aktiv`,
                `${enabledCount} z ${visibleItems.length} optymalizacji włączonych`
              )}
            </div>
          </div>
          <ChevronDown
            className={`w-4 h-4 text-white/50 transition-transform duration-300 ${advancedOpen ? "rotate-180" : ""}`}
          />
        </button>
        <AnimatePresence initial={false}>
          {advancedOpen && (
            <motion.div
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: "auto", opacity: 1 }}
              exit={{ height: 0, opacity: 0 }}
              transition={{ duration: 0.3, ease: CALM }}
              className="overflow-hidden"
            >
              {groups.map((g) => {
                const items = g.items.filter((i) => i.show !== false);
                if (items.length === 0) return null;
                return (
                  <div key={g.title} className="border-t border-white/[0.06]">
                    <div className="px-5 pt-4 pb-1 text-[11px] font-medium uppercase tracking-wider text-white/35">
                      {g.title}
                    </div>
                    {items.map((item) => (
                      <div key={item.key} className="px-5 py-3 flex items-center justify-between gap-4">
                        <div>
                          <div className="text-sm text-white/90">{item.title}</div>
                          <div className="text-xs text-white/45 mt-0.5">{item.desc}</div>
                        </div>
                        <CorbelSwitch
                          on={Boolean(boostCfg[item.key] ?? item.fallback)}
                          label={item.title}
                          onChange={(next) => void applyBoostPatch({ [item.key]: next } as Partial<BoostSettings>)}
                        />
                      </div>
                    ))}
                  </div>
                );
              })}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </div>
  );
}

function Stat({ label, value, hint }: { label: string; value: string; hint?: string }) {
  return (
    <div className="flex flex-col gap-1 min-w-0">
      <span className="text-[11px] text-white/45">{label}</span>
      <span className="text-sm font-semibold text-white truncate tabular-nums">{value}</span>
      {hint && <span className="text-[11px] text-white/40 truncate">{hint}</span>}
    </div>
  );
}
