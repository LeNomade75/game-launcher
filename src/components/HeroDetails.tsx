import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  Check,
  Clock3,
  Download,
  FolderPlus,
  HardDrive,
  Play,
  Square,
  Star,
  Timer,
} from "lucide-react";
import type { Game } from "../types";
import { useI18n } from "../lib/i18n";
import { usePlatformInfo } from "../lib/platformInfo";
import { PLATFORM_LABELS } from "../lib/platforms";
import {
  formatLastPlayed,
  formatPlaytime,
  formatSize,
  resolveImageSrc,
} from "../lib/tauri";

interface HeroDetailsProps {
  game: Game | null;
  launching: boolean;
  stopping: boolean;
  isRunning: boolean;
  justLaunched: boolean;
  onPlay: (game: Game) => void;
  onStop: (game: Game) => void;
  onToggleFavorite: (game: Game) => void;
  onOpenSettings: () => void;
}

export function HeroDetails({
  game,
  launching,
  stopping,
  isRunning,
  justLaunched,
  onPlay,
  onStop,
  onToggleFavorite,
  onOpenSettings,
}: HeroDetailsProps) {
  const { pick } = useI18n();
  const platformInfo = usePlatformInfo();
  const stores = (platformInfo?.launchers ?? ["steam"])
    .filter((l) => l !== "local")
    .map((l) => PLATFORM_LABELS[l])
    .join(", ");
  const [logoError, setLogoError] = useState(false);

  useEffect(() => {
    setLogoError(false);
  }, [game?.id, game?.logo_url]);

  if (!game) {
    return (
      <div className="flex flex-col items-start justify-center max-w-lg z-10">
        <span className="px-3.5 py-1 rounded-full bg-white/15 backdrop-blur-xl text-xs font-medium text-white/85 mb-5">
          {pick("Bibliothèque vide", "Empty library", "Biblioteca vacía", "Leere Bibliothek")}
        </span>
        <h1 className="text-4xl font-bold tracking-tight text-white mb-3">
          {pick("Aucun jeu détecté", "No games detected", "No se detectaron juegos", "Keine Spiele erkannt")}
        </h1>
        <p className="text-sm text-white/70 leading-relaxed mb-7">
          {pick(
            `Aucun jeu installé (${stores}) n'a été trouvé automatiquement. Vous pouvez ajouter manuellement vos exécutables depuis les paramètres.`,
            `No installed games from ${stores} were detected automatically. You can add your executables manually in settings.`,
            `No se encontraron juegos instalados de ${stores} automáticamente. Puedes añadir tus ejecutables manualmente en ajustes.`,
            `Es wurden keine installierten Spiele von ${stores} gefunden. Du kannst Programme manuell in den Einstellungen hinzufügen.`
          )}
        </p>
        <button
          onClick={onOpenSettings}
          className="flex items-center gap-2.5 px-6 py-3 rounded-full bg-white text-zinc-950 font-semibold text-sm hover:bg-zinc-100 transition shadow-lg"
        >
          <FolderPlus className="w-4 h-4" strokeWidth={1.85} />
          <span>{pick("AJOUTER UN JEU (.EXE)", "ADD A GAME (.EXE)", "AÑADIR JUEGO (.EXE)", "SPIEL HINZUFÜGEN (.EXE)")}</span>
        </button>
      </div>
    );
  }

  const logoSrc = game.logo_url ? resolveImageSrc(game.logo_url) : "";
  const showLogo = Boolean(logoSrc) && !logoError;

  return (
    <AnimatePresence mode="wait">
      <motion.div
        key={game.id}
        initial={{ opacity: 0, y: 8 }}
        animate={{ opacity: 1, y: 0 }}
        exit={{ opacity: 0, y: -6 }}
        transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
        className="flex flex-col items-start max-w-[500px] z-10"
      >
        {/* Large transparent game logo or clean fallback display title */}
        <div className="min-h-[96px] flex items-end mb-5 w-full">
          {showLogo ? (
            <img
              src={logoSrc}
              alt={game.name}
              onError={() => setLogoError(true)}
              className="max-h-36 max-w-[380px] w-auto object-contain object-left drop-shadow-[0_10px_24px_rgba(0,0,0,0.65)]"
            />
          ) : (
            <h1 className="text-4xl sm:text-5xl font-extrabold tracking-tight text-white [text-shadow:0_4px_18px_rgba(0,0,0,0.75)] leading-tight py-1">
              {game.name}
            </h1>
          )}
        </div>

        {/* Quick info metadata */}
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-[13px] text-white/85 mb-7 drop-shadow">
          {(game.source !== "local" || game.playtime_minutes > 0) && (
            <>
              <span className="inline-flex items-center gap-1.5">
                <Timer className="w-3.5 h-3.5 text-white/70" strokeWidth={1.75} />
                {formatPlaytime(game.playtime_minutes)}
              </span>
              <span className="w-1 h-1 rounded-full bg-white/35" />
            </>
          )}
          <span className="inline-flex items-center gap-1.5">
            <Clock3 className="w-3.5 h-3.5 text-white/70" strokeWidth={1.75} />
            {formatLastPlayed(game.last_played)}
          </span>
          <span className="w-1 h-1 rounded-full bg-white/35" />
          <span className="inline-flex items-center gap-1.5">
            <HardDrive className="w-3.5 h-3.5 text-white/70" strokeWidth={1.75} />
            {formatSize(game.size_on_disk)}
          </span>
        </div>

        {/* Uninstalled Steam notice */}
        {game.source === "steam" && !game.install_dir && (
          <div className="mb-4 px-3.5 py-2 rounded-xl bg-amber-500/15 border border-amber-400/25 text-xs text-amber-200 flex items-center gap-2">
            <Download className="w-3.5 h-3.5 shrink-0" />
            <span>
              {pick(
                "Jeu non téléchargé — installe-le via Steam pour pouvoir le lancer.",
                "Not downloaded — install this game on Steam before launching.",
                "Juego no descargado — instálalo en Steam para poder jugarlo.",
                "Nicht heruntergeladen — installiere das Spiel über Steam."
              )}
            </span>
          </div>
        )}

        {/* Sleek cohesive action pills (zero harsh red) */}
        <div className="flex items-center gap-3">
          {isRunning ? (
            <button
              data-pad-default
              onClick={() => onStop(game)}
              disabled={stopping}
              className="group inline-flex items-center gap-2.5 h-11 px-6 rounded-full bg-white/20 hover:bg-white/30 backdrop-blur-2xl text-white font-semibold text-xs tracking-wider uppercase shadow-[0_10px_30px_rgba(0,0,0,0.35)] active:scale-[0.98] transition disabled:opacity-70"
            >
              <Square className="w-3 h-3 fill-current rounded-[2px]" strokeWidth={2} />
              <span>
                {stopping
                  ? pick("ARRÊT...", "STOPPING...", "DETENIENDO...", "STOPPT...")
                  : pick("ARRÊTER", "STOP", "DETENER", "STOPPEN")}
              </span>
            </button>
          ) : game.source === "steam" && !game.install_dir ? (
            <button
              data-pad-default
              onClick={() => onPlay(game)}
              disabled={launching}
              className="group inline-flex items-center gap-2.5 h-11 px-7 rounded-full bg-white/15 hover:bg-white/25 border border-white/25 text-white font-bold text-xs tracking-wider uppercase shadow-[0_10px_30px_rgba(0,0,0,0.45)] active:scale-[0.98] transition disabled:opacity-70"
            >
              <Download className="w-4 h-4" strokeWidth={2} />
              <span>
                {pick("INSTALLER SUR STEAM", "INSTALL ON STEAM", "INSTALAR EN STEAM", "AUF STEAM INSTALLIEREN")}
              </span>
            </button>
          ) : (
            <button
              data-pad-default
              onClick={() => onPlay(game)}
              disabled={launching}
              className="group inline-flex items-center gap-2.5 h-11 px-7 rounded-full bg-white text-zinc-950 font-bold text-xs tracking-wider uppercase shadow-[0_10px_30px_rgba(0,0,0,0.45)] hover:bg-zinc-100 active:scale-[0.98] transition disabled:opacity-70"
            >
              {justLaunched ? (
                <Check className="w-4 h-4" strokeWidth={2.2} />
              ) : (
                <Play className="w-3.5 h-3.5 fill-current" strokeWidth={1.8} />
              )}
              <span>
                {justLaunched
                  ? pick("LANCÉ", "LAUNCHED", "INICIADO", "GESTARTET")
                  : launching
                    ? pick("LANCEMENT...", "LAUNCHING...", "INICIANDO...", "STARTET...")
                    : pick("JOUER", "PLAY", "JUGAR", "SPIELEN")}
              </span>
            </button>
          )}

          <button
            onClick={() => onToggleFavorite(game)}
            className={`inline-flex items-center gap-2 h-11 px-5 rounded-full backdrop-blur-2xl text-xs font-semibold tracking-wider uppercase transition active:scale-[0.98] ${
              game.is_favorite
                ? "bg-white/25 text-white"
                : "bg-white/12 text-white/90 hover:bg-white/20 hover:text-white"
            }`}
          >
            <Star
              className={`w-3.5 h-3.5 ${
                game.is_favorite ? "fill-amber-400 text-amber-400" : "text-white/90"
              }`}
              strokeWidth={1.85}
            />
            <span>
              {game.is_favorite
                ? pick("FAVORI", "FAVORITE", "FAVORITO", "FAVORIT")
                : pick("AJOUTER AUX FAVORIS", "ADD TO FAVORITES", "AÑADIR A FAVORITOS", "ZU FAVORITEN")}
            </span>
          </button>
        </div>
      </motion.div>
    </AnimatePresence>
  );
}
