import { useEffect, useMemo, useState } from "react";
import { motion } from "framer-motion";
import { ChevronLeft, ChevronRight, Gamepad2, LayoutGrid } from "lucide-react";
import type { Game } from "../types";
import { fallbackArt } from "../lib/fallbackArt";
import { resolveImageSrc } from "../lib/tauri";

function GameDockIcon({
  game,
  isSelected,
  onClick,
}: {
  game: Game;
  isSelected: boolean;
  onClick: () => void;
}) {
  const [imgIdx, setImgIdx] = useState(0);

  const candidates = useMemo(() => {
    const raw: string[] = [];
    if (game.icon_url) raw.push(resolveImageSrc(game.icon_url));
    if (game.cover_url) raw.push(resolveImageSrc(game.cover_url));
    if (game.hero_url) raw.push(resolveImageSrc(game.hero_url));
    if (game.source === "steam" && game.appid) {
      raw.push(
        `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${game.appid}/capsule_231x87.jpg`
      );
      raw.push(
        `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${game.appid}/library_600x900.jpg`
      );
    }
    raw.push(fallbackArt(game));
    return Array.from(new Set(raw.filter(Boolean)));
  }, [game.id, game.name, game.icon_url, game.cover_url, game.hero_url, game.source, game.appid]);

  useEffect(() => {
    setImgIdx(0);
  }, [game.id, candidates]);

  const activeSrc = imgIdx < candidates.length ? candidates[imgIdx] : "";

  return (
    <div className="relative group/dockitem shrink-0">
      <button
        type="button"
        onClick={onClick}
        aria-label={game.name}
        className={`relative w-7 h-7 rounded-full overflow-hidden transition-opacity duration-150 flex items-center justify-center bg-zinc-900 ${
          isSelected
            ? "ring-2 ring-white/85 opacity-100"
            : "opacity-70 hover:opacity-100"
        }`}
      >
        {activeSrc ? (
          <img
            src={activeSrc}
            alt={game.name}
            decoding="async"
            onError={() => setImgIdx((prev) => prev + 1)}
            className="w-full h-full object-cover"
          />
        ) : (
          <Gamepad2 className="w-4 h-4 text-white/60" strokeWidth={1.75} />
        )}
      </button>
      <div className="pointer-events-none opacity-0 group-hover/dockitem:opacity-100 transition-opacity duration-150 absolute bottom-11 left-1/2 -translate-x-1/2 z-50 whitespace-nowrap px-2.5 py-1 rounded-lg bg-black border border-white/10 text-[11px] font-medium text-white shadow-2xl">
        {game.name}
      </div>
    </div>
  );
}

export function HeroQuickDock({
  games,
  selectedGameId,
  onSelectGame,
  onOpenLibrary,
}: {
  games: Game[];
  selectedGameId: string | null;
  onSelectGame: (game: Game) => void;
  onOpenLibrary: () => void;
}) {
  if (games.length === 0) return null;

  const selectRelative = (delta: number) => {
    const index = games.findIndex((game) => game.id === selectedGameId);
    const current = index >= 0 ? index : 0;
    onSelectGame(games[(current + delta + games.length) % games.length]);
  };

  return (
    <div className="absolute bottom-5 left-1/2 -translate-x-1/2 z-30 max-w-[calc(100%-2rem)] pointer-events-none">
      <motion.nav
        aria-label="Jeux rapides"
        initial={{ opacity: 0, y: 14, scale: 0.94 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        transition={{ duration: 0.32, ease: [0.22, 1, 0.36, 1] }}
        className="pointer-events-auto h-12 max-w-full flex items-center gap-2 px-2.5 rounded-full bg-black/95 border border-white/10 shadow-[0_12px_36px_rgba(0,0,0,0.7)] backdrop-blur-xl"
      >
      <button
        type="button"
        onClick={() => selectRelative(-1)}
        disabled={games.length < 2}
        aria-label="Jeu précédent"
        title="Jeu précédent"
        className="w-8 h-8 shrink-0 rounded-full flex items-center justify-center text-white/65 hover:text-white hover:bg-white/10 disabled:opacity-30 transition"
      >
        <ChevronLeft className="w-4 h-4" strokeWidth={2} />
      </button>

      <div className="flex items-center gap-1.5 overflow-x-auto no-scrollbar">
        {games.map((game) => (
          <GameDockIcon
            key={game.id}
            game={game}
            isSelected={game.id === selectedGameId}
            onClick={() => onSelectGame(game)}
          />
        ))}
      </div>

      <button
        type="button"
        onClick={() => selectRelative(1)}
        disabled={games.length < 2}
        aria-label="Jeu suivant"
        title="Jeu suivant"
        className="w-8 h-8 shrink-0 rounded-full flex items-center justify-center text-white/65 hover:text-white hover:bg-white/10 disabled:opacity-30 transition"
      >
        <ChevronRight className="w-4 h-4" strokeWidth={2} />
      </button>

      <div className="h-5 border-l border-white/10 mx-0.5 shrink-0" />

      <button
        type="button"
        onClick={onOpenLibrary}
        title="Voir toute la bibliothèque"
        aria-label="Bibliothèque complète"
        className="w-8 h-8 shrink-0 rounded-full flex items-center justify-center text-white/65 hover:text-white hover:bg-white/10 transition"
      >
        <LayoutGrid className="w-4 h-4" strokeWidth={1.75} />
      </button>
      </motion.nav>
    </div>
  );
}
