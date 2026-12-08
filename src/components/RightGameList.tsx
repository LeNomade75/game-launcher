import { useState } from "react";
import { ChevronRight } from "lucide-react";
import type { Game, GlassIntensity } from "../types";
import { resolveImageSrc } from "../lib/tauri";
import { fallbackArt } from "../lib/fallbackArt";
import { PLATFORM_LABELS } from "../lib/platforms";
import { useI18n } from "../lib/i18n";

interface RightGameListProps {
  games: Game[];
  selectedGameId: string | null;
  maxCount?: number;
  glassIntensity?: GlassIntensity;
  onSelectGame: (game: Game) => void;
  onShowAll: () => void;
}

const GLASS_CLASSES: Record<
  GlassIntensity,
  { selected: string; idle: string }
> = {
  subtle: {
    selected: "bg-white/20 shadow-[0_10px_30px_rgba(0,0,0,0.22)] scale-[1.02]",
    idle: "bg-white/10 hover:bg-white/18 shadow-[0_6px_24px_rgba(0,0,0,0.14)]",
  },
  normal: {
    selected: "bg-white/30 shadow-[0_10px_34px_rgba(0,0,0,0.28)] scale-[1.02]",
    idle: "bg-white/15 hover:bg-white/25 shadow-[0_8px_32px_rgba(0,0,0,0.18)]",
  },
  strong: {
    selected: "bg-white/38 shadow-[0_12px_36px_rgba(0,0,0,0.34)] scale-[1.02]",
    idle: "bg-white/22 hover:bg-white/32 shadow-[0_8px_32px_rgba(0,0,0,0.22)]",
  },
};

function GameCardItem({
  game,
  selected,
  glassIntensity,
  onSelect,
}: {
  game: Game;
  selected: boolean;
  glassIntensity: GlassIntensity;
  onSelect: () => void;
}) {
  const [imgFailed, setImgFailed] = useState(false);
  const src = resolveImageSrc(game.cover_url || game.icon_url);
  const styles = GLASS_CLASSES[glassIntensity] ?? GLASS_CLASSES.normal;

  return (
    <button
      onClick={onSelect}
      className={`group w-full flex items-center gap-3 p-2.5 rounded-2xl backdrop-blur-2xl border-0 text-left transition-all duration-200 ${
        selected ? styles.selected : styles.idle
      }`}
    >
      {/* Clean square thumbnail */}
      <div className="w-11 h-11 rounded-xl overflow-hidden bg-white/10 shrink-0 flex items-center justify-center">
        <img
          src={src && !imgFailed ? src : fallbackArt(game)}
          alt={game.name}
          loading="lazy"
          decoding="async"
          onError={() => setImgFailed(true)}
          className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
        />
      </div>

      {/* Crisp title + discreet source tag when from non-Steam launcher */}
      <span className="text-[13px] font-semibold text-white drop-shadow-sm truncate flex-1 pr-1">
        {game.name}
      </span>
      {game.source !== "steam" && (
        <span className="text-[9px] font-semibold uppercase tracking-wider text-white/45 shrink-0 pr-0.5">
          {PLATFORM_LABELS[game.source] ?? game.source}
        </span>
      )}
    </button>
  );
}

export function RightGameList({
  games,
  selectedGameId,
  maxCount = 6,
  glassIntensity = "normal",
  onSelectGame,
  onShowAll,
}: RightGameListProps) {
  const { pick } = useI18n();
  const visibleGames = games.slice(0, Math.max(3, Math.min(8, maxCount)));

  if (visibleGames.length === 0) {
    return null;
  }

  const buttonGlass =
    glassIntensity === "subtle"
      ? "bg-white/10 hover:bg-white/20"
      : glassIntensity === "strong"
        ? "bg-white/22 hover:bg-white/32"
        : "bg-white/15 hover:bg-white/25";

  return (
    <aside className="flex flex-col items-center gap-2.5 w-[236px] z-20">
      <div className="w-full flex flex-col gap-2">
        {visibleGames.map((game) => (
          <GameCardItem
            key={game.id}
            game={game}
            selected={game.id === selectedGameId}
            glassIntensity={glassIntensity}
            onSelect={() => onSelectGame(game)}
          />
        ))}
      </div>

      <button
        onClick={onShowAll}
        className={`mt-1 inline-flex items-center gap-1.5 px-4 py-1.5 rounded-full ${buttonGlass} backdrop-blur-2xl border-0 text-[11px] font-semibold tracking-wider uppercase text-white transition shadow-[0_8px_24px_rgba(0,0,0,0.2)]`}
      >
        <span>{pick("Voir tout", "View all", "Ver todo", "Alle anzeigen")}</span>
        <ChevronRight className="w-3.5 h-3.5" />
      </button>
    </aside>
  );
}
