import { useEffect, useMemo, useState } from "react";
import { motion } from "framer-motion";
import { Download, Gamepad2, LayoutGrid, List, Play, Plus, Search, Square, Star, X } from "lucide-react";
import type { Game, GameSource, LibrarySortMode } from "../types";
import { formatPlaytime, formatSize, resolveImageSrc } from "../lib/tauri";
import { PLATFORM_LABELS, PLATFORM_ORDER } from "../lib/platforms";
import { dlog } from "../lib/debug";
import { fallbackArt } from "../lib/fallbackArt";
import { OVERLAY_FADE } from "../lib/overlayMotion";
import { useI18n } from "../lib/i18n";

type FilterKind = "all" | "favorites" | GameSource;

interface LibraryGridProps {
  games: Game[];
  uninstalledGames?: Game[];
  showUninstalled?: boolean;
  loadingUninstalled?: boolean;
  onToggleShowUninstalled?: () => void;
  runningGameIds: Set<string>;
  initialFilter?: FilterKind;
  defaultSort?: LibrarySortMode;
  hasFriendsDock: boolean;
  onSelectGame: (game: Game) => void;
  onPlayGame: (game: Game) => void;
  onStopGame: (game: Game) => void;
  onToggleFavorite: (game: Game) => void;
  onOpenSettings: () => void;
  onClose: () => void;
}

const CALM: [number, number, number, number] = [0.16, 1, 0.3, 1];

function LibraryCard({
  game,
  isRunning,
  onSelect,
  onPlay,
  onStop,
  onToggleFavorite,
}: {
  game: Game;
  isRunning: boolean;
  onSelect: () => void;
  onPlay: () => void;
  onStop: () => void;
  onToggleFavorite: () => void;
}) {
  const { pick } = useI18n();
  const [imgIdx, setImgIdx] = useState(0);

  const candidates = useMemo(() => {
    const raw: string[] = [];
    if (game.cover_url) raw.push(resolveImageSrc(game.cover_url));
    if (game.icon_url) raw.push(resolveImageSrc(game.icon_url));
    if (game.hero_url) raw.push(resolveImageSrc(game.hero_url));
    if (game.source === "steam" && game.appid) {
      raw.push(
        `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${game.appid}/library_600x900.jpg`
      );
      raw.push(
        `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${game.appid}/header.jpg`
      );
    }
    raw.push(fallbackArt(game));
    return Array.from(new Set(raw.filter(Boolean)));
  }, [game.id, game.name, game.cover_url, game.icon_url, game.hero_url, game.source, game.appid]);

  useEffect(() => {
    setImgIdx(0);
  }, [game.id, candidates]);

  const src = imgIdx < candidates.length ? candidates[imgIdx] : "";

  const isUninstalledSteam = game.source === "steam" && !game.install_dir;

  return (
    <div
      onClick={onSelect}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onSelect();
        }
      }}
      role="button"
      tabIndex={0}
      aria-label={game.name}
      data-pad-card
      className={`group cursor-pointer flex flex-col rounded-xl focus:outline-none ${isUninstalledSteam ? "opacity-75 hover:opacity-100" : ""}`}
      // Offscreen cards skip layout and paint until scrolled near
      style={{ contentVisibility: "auto", containIntrinsicSize: "auto 300px" }}
    >
      <div className="relative aspect-[2/3] rounded-xl overflow-hidden bg-white/[0.04]">
        {src ? (
          <img
            src={src}
            alt={game.name}
            onError={() => setImgIdx((prev) => prev + 1)}
            loading="lazy"
            decoding="async"
            className="w-full h-full object-cover transition-transform duration-200 group-hover:scale-[1.04]"
          />
        ) : (
          <div className="w-full h-full flex flex-col items-center justify-center p-4 text-center bg-zinc-900/80">
            <Gamepad2 className="w-7 h-7 text-white/25 mb-2" />
            <span className="text-xs font-medium text-white/60 line-clamp-2">
              {game.name}
            </span>
          </div>
        )}

        {/* Minecraft instance icon (Prism / CurseForge / Modrinth) */}
        {game.id.startsWith("mc_") && game.icon_url && game.icon_url !== game.cover_url && (
          <img
            src={resolveImageSrc(game.icon_url)}
            alt=""
            loading="lazy"
            decoding="async"
            onError={(e) => (e.currentTarget.style.display = "none")}
            className="absolute top-[27%] left-1/2 -translate-x-1/2 w-[46%] aspect-square rounded-2xl object-cover ring-1 ring-white/25 shadow-xl bg-black/40"
          />
        )}

        {/* Subtle hover vignette */}
        <div className="absolute inset-0 bg-black/25 opacity-0 group-hover:opacity-100 transition-opacity duration-200" />

        {/* Uninstalled Steam badge */}
        {isUninstalledSteam && (
          <span className="absolute top-2.5 left-2.5 px-2 py-0.5 rounded-md bg-black/80 border border-white/15 text-[10px] font-semibold text-amber-300">
            {pick("Non installé", "Not installed", "No instalado", "Nicht installiert")}
          </span>
        )}

        {/* Favorite toggle */}
        <button
          data-pad-skip
          data-pad-action="favorite"
          tabIndex={-1}
          onClick={(e) => {
            e.stopPropagation();
            onToggleFavorite();
          }}
          title={
            game.is_favorite
              ? pick("Retirer des favoris", "Remove from favorites", "Quitar de favoritos", "Aus Favoriten entfernen", "Usuń z ulubionych")
              : pick("Ajouter aux favoris", "Add to favorites", "Añadir a favoritos", "Zu Favoriten hinzufügen", "Dodaj do ulubionych")
          }
          className={`absolute top-2.5 right-2.5 w-7 h-7 rounded-full flex items-center justify-center transition-opacity duration-200 ${
            game.is_favorite
              ? "bg-black/60 text-amber-400 opacity-100"
              : "bg-black/50 text-white/75 hover:text-white opacity-0 group-hover:opacity-100 group-focus:opacity-100"
          }`}
        >
          <Star
            className={`w-3.5 h-3.5 ${game.is_favorite ? "fill-amber-400" : ""}`}
          />
        </button>

        {/* Minimal Play / Stop action */}
        {isRunning ? (
          <button
            data-pad-skip
            data-pad-action="play"
            tabIndex={-1}
            onClick={(e) => {
              e.stopPropagation();
              onStop();
            }}
            title={`${pick("Arrêter", "Stop", "Detener", "Beenden", "Zatrzymaj")} ${game.name}`}
            className="absolute bottom-2.5 right-2.5 w-9 h-9 rounded-full bg-white text-zinc-950 flex items-center justify-center shadow-lg transition-all duration-200 hover:bg-zinc-100 hover:scale-105"
          >
            <Square className="w-3 h-3 fill-current rounded-[2px]" strokeWidth={2} />
          </button>
        ) : isUninstalledSteam ? (
          <button
            data-pad-skip
            data-pad-action="play"
            tabIndex={-1}
            onClick={(e) => {
              e.stopPropagation();
              onPlay();
            }}
            title={pick(
              `Non téléchargé — cliquer pour installer ${game.name} sur Steam`,
              `Not downloaded — click to install ${game.name} on Steam`
            )}
            className="absolute bottom-2.5 right-2.5 h-8 px-3 rounded-full bg-black/85 border border-white/20 text-white text-[11px] font-semibold inline-flex items-center gap-1.5 shadow-lg hover:bg-white hover:text-zinc-950 transition-colors"
          >
            <Download className="w-3.5 h-3.5" />
            <span>{pick("Installer", "Install", "Instalar", "Installieren")}</span>
          </button>
        ) : (
          <button
            data-pad-skip
            data-pad-action="play"
            tabIndex={-1}
            onClick={(e) => {
              e.stopPropagation();
              onPlay();
            }}
            title={`${pick("Lancer", "Launch", "Iniciar", "Starten", "Uruchom")} ${game.name}`}
            className="absolute bottom-2.5 right-2.5 w-9 h-9 rounded-full bg-white text-zinc-950 flex items-center justify-center shadow-lg opacity-0 translate-y-1 group-hover:opacity-100 group-hover:translate-y-0 group-focus:opacity-100 group-focus:translate-y-0 transition-all duration-200 hover:scale-105"
          >
            <Play className="w-3.5 h-3.5 fill-current ml-0.5" />
          </button>
        )}
      </div>

      <span className="mt-2 text-xs leading-normal font-medium text-white/85 group-hover:text-white truncate transition-colors">
        {game.name}
      </span>
      {isUninstalledSteam && (
        <span className="text-[10px] text-amber-300/80 truncate">
          {pick("Non téléchargé", "Not downloaded", "No descargado", "Nicht heruntergeladen")}
        </span>
      )}
    </div>
  );
}

export function LibraryGrid({
  games,
  uninstalledGames = [],
  showUninstalled = false,
  loadingUninstalled = false,
  onToggleShowUninstalled,
  runningGameIds,
  initialFilter = "all",
  defaultSort = "recent",
  hasFriendsDock,
  onSelectGame,
  onPlayGame,
  onStopGame,
  onToggleFavorite,
  onOpenSettings,
  onClose,
}: LibraryGridProps) {
  useEffect(() => {
    dlog("mount", "LibraryGrid mounted");
    return () => dlog("mount", "LibraryGrid unmounted");
  }, []);
  const { pick } = useI18n();
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<FilterKind>(initialFilter);
  const [sort, setSort] = useState<LibrarySortMode>(defaultSort);
  const [displayMode, setDisplayMode] = useState<"grid" | "list">(() => {
    try {
      return localStorage.getItem("kuro_library_view") === "list" ? "list" : "grid";
    } catch {
      return "grid";
    }
  });

  const handleSetDisplayMode = (next: "grid" | "list") => {
    setDisplayMode(next);
    try {
      localStorage.setItem("kuro_library_view", next);
    } catch {
      // Ignore storage error
    }
  };

  useEffect(() => {
    setFilter(initialFilter);
  }, [initialFilter]);

  useEffect(() => {
    setSort(defaultSort);
  }, [defaultSort]);

  const combinedGames = useMemo(() => {
    if (!showUninstalled || uninstalledGames.length === 0) return games;
    const seen = new Set(games.map((g) => g.id));
    const extras = uninstalledGames.filter((g) => !seen.has(g.id));
    return [...games, ...extras];
  }, [games, uninstalledGames, showUninstalled]);

  const filteredGames = useMemo(() => {
    const q = search.trim().toLowerCase();
    const list = combinedGames.filter((g) => {
      if (filter === "favorites" && !g.is_favorite) return false;
      if (filter !== "all" && filter !== "favorites" && g.source !== filter) {
        return false;
      }
      if (q && !g.name.toLowerCase().includes(q)) return false;
      return true;
    });

    list.sort((a, b) => {
      if (sort === "name") return a.name.localeCompare(b.name);
      if (sort === "playtime") {
        return b.playtime_minutes - a.playtime_minutes || a.name.localeCompare(b.name);
      }
      if (sort === "size") {
        return b.size_on_disk - a.size_on_disk || a.name.localeCompare(b.name);
      }
      return b.last_played - a.last_played || a.name.localeCompare(b.name);
    });
    return list;
  }, [combinedGames, search, filter, sort]);

  const filters = useMemo<{ id: FilterKind; label: string }[]>(() => {
    const present = new Set<GameSource>(games.map((g) => g.source));
    const platformFilters = PLATFORM_ORDER.filter((src) => present.has(src)).map(
      (src) => ({
        id: src as FilterKind,
        label:
          src === "local"
            ? pick("Locaux", "Local", "Locales", "Lokal")
            : PLATFORM_LABELS[src],
      })
    );
    return [
      { id: "all", label: pick("Tous", "All", "Todos", "Alle") },
      { id: "favorites", label: pick("Favoris", "Favorites", "Favoritos", "Favoriten") },
      ...platformFilters,
    ];
  }, [games, pick]);
  const filterIdx = filters.findIndex((f) => f.id === filter);

  const sorts: { id: LibrarySortMode; label: string }[] = [
    { id: "recent", label: pick("Récents", "Recent", "Recientes", "Zuletzt") },
    { id: "playtime", label: pick("Temps", "Time", "Tiempo", "Spielzeit") },
    { id: "name", label: "A–Z" },
    { id: "size", label: pick("Taille", "Size", "Tamaño", "Größe") },
  ];

  return (
    <motion.section
      data-pad-scope
      variants={OVERLAY_FADE}
      initial="hidden"
      animate="shown"
      exit="leave"
      className={`fixed inset-0 z-20 flex flex-col bg-zinc-950/96 pl-28 pt-[74px] pb-8 overflow-hidden ${
        hasFriendsDock ? "pr-28" : "pr-10"
      }`}
    >
      <div className="max-w-7xl mx-auto w-full flex flex-col flex-1 min-h-0">
        {/* Clean single-line header */}
        <div className="flex flex-wrap items-center justify-between gap-4 pb-5 border-b border-white/10">
          <div className="flex flex-wrap items-center gap-5">
            <h2 className="text-lg font-semibold text-white tracking-tight">
              {pick("Bibliothèque", "Library", "Biblioteca", "Bibliothek")}{" "}
              <span className="text-xs font-mono text-white/40 ml-1">
                {filteredGames.length}
              </span>
            </h2>

            <div className="relative inline-grid auto-cols-fr grid-flow-col rounded-full bg-white/[0.06] p-[3px]">
              <span
                aria-hidden="true"
                className="pointer-events-none absolute inset-y-[3px] left-[3px]"
                style={{ width: `calc((100% - 6px) / ${filters.length})` }}
              >
                <motion.span
                  className="block h-full rounded-full bg-white shadow-sm"
                  initial={false}
                  animate={{ x: `${filterIdx * 100}%` }}
                  transition={{ duration: 0.35, ease: CALM }}
                />
              </span>
              {filters.map((f) => {
                const active = filter === f.id;
                return (
                  <button
                    key={f.id}
                    type="button"
                    role="tab"
                    aria-selected={active}
                    onClick={() => setFilter(f.id)}
                    className={`relative z-[1] h-7 px-3.5 rounded-full text-xs font-semibold transition-colors ${
                      active ? "text-zinc-950" : "text-white/60 hover:text-white"
                    }`}
                  >
                    {f.label}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            <div className="relative">
              <Search className="w-3.5 h-3.5 text-white/40 absolute left-3.5 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={pick("Rechercher...", "Search...", "Buscar...", "Suchen...")}
                className="pl-9 pr-3.5 h-8 w-44 rounded-full bg-white/[0.06] text-xs text-white placeholder:text-white/35 focus:outline-none focus:bg-white/[0.11] transition-colors"
              />
            </div>

            {onToggleShowUninstalled && (
              <button
                type="button"
                onClick={onToggleShowUninstalled}
                title={pick(
                  "Afficher les jeux Steam non installés",
                  "Show uninstalled Steam games",
                  "Mostrar juegos de Steam no instalados",
                  "Nicht installierte Steam-Spiele anzeigen"
                )}
                className={`inline-flex items-center gap-1.5 px-3 h-8 rounded-full text-xs font-medium transition ${
                  showUninstalled
                    ? "bg-white text-zinc-950 font-semibold"
                    : "bg-white/[0.06] text-white/70 hover:text-white hover:bg-white/[0.12]"
                }`}
              >
                <Download className={`w-3.5 h-3.5 ${loadingUninstalled ? "animate-bounce" : ""}`} />
                <span>
                  {loadingUninstalled
                    ? pick("Chargement...", "Loading...")
                    : pick("Non installés", "Uninstalled", "No instalados", "Nicht installiert")}
                </span>
              </button>
            )}

            <div className="inline-flex rounded-full bg-white/[0.06] p-0.5 gap-0.5">
              {sorts.map((s) => {
                const on = sort === s.id;
                return (
                  <button
                    key={s.id}
                    type="button"
                    onClick={() => setSort(s.id)}
                    className={`px-3 h-7 rounded-full text-xs font-medium transition ${
                      on
                        ? "bg-white text-zinc-950 font-semibold"
                        : "text-white/60 hover:text-white"
                    }`}
                  >
                    {s.label}
                  </button>
                );
              })}
            </div>

            {onToggleShowUninstalled && (
              <button
                type="button"
                onClick={onToggleShowUninstalled}
                title={pick(
                  "Afficher les jeux Steam non installés",
                  "Show uninstalled Steam games",
                  "Mostrar juegos de Steam no instalados",
                  "Nicht installierte Steam-Spiele anzeigen"
                )}
                className={`inline-flex items-center gap-1.5 px-3 h-8 rounded-full text-xs font-medium transition ${
                  showUninstalled
                    ? "bg-white text-zinc-950 font-semibold"
                    : "bg-white/[0.06] text-white/70 hover:text-white hover:bg-white/[0.12]"
                }`}
              >
                <Download className={`w-3.5 h-3.5 ${loadingUninstalled ? "animate-bounce" : ""}`} />
                <span>
                  {loadingUninstalled
                    ? pick("Chargement...", "Loading...")
                    : pick("Non installés", "Uninstalled", "No instalados", "Nicht installiert")}
                </span>
              </button>
            )}

            <div className="inline-flex rounded-full bg-white/[0.06] p-0.5 gap-0.5">
              <button
                type="button"
                onClick={() => handleSetDisplayMode("grid")}
                title={pick("Vue grille", "Grid view", "Vista de cuadrícula", "Rasteransicht")}
                className={`w-7 h-7 rounded-full flex items-center justify-center transition ${
                  displayMode === "grid"
                    ? "bg-white text-zinc-950"
                    : "text-white/60 hover:text-white"
                }`}
              >
                <LayoutGrid className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => handleSetDisplayMode("list")}
                title={pick("Vue liste", "List view", "Vista de lista", "Listenansicht")}
                className={`w-7 h-7 rounded-full flex items-center justify-center transition ${
                  displayMode === "list"
                    ? "bg-white text-zinc-950"
                    : "text-white/60 hover:text-white"
                }`}
              >
                <List className="w-3.5 h-3.5" />
              </button>
            </div>

            <button
              onClick={onOpenSettings}
              title={pick("Ajouter un exécutable (.exe)", "Add executable (.exe)", "Añadir ejecutable (.exe)", "Programm hinzufügen (.exe)")}
              className="inline-flex items-center gap-1.5 px-3.5 h-8 rounded-full bg-white/[0.08] hover:bg-white/[0.14] text-xs font-medium text-white transition"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>.exe</span>
            </button>

            <button
              onClick={onClose}
              title={pick("Fermer (Échap)", "Close (Esc)", "Cerrar (Esc)", "Schließen (Esc)")}
              className="w-8 h-8 rounded-full flex items-center justify-center text-white/55 hover:text-white hover:bg-white/10 transition"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Poster grid or Steam-style List */}
        <div className="flex-1 overflow-y-auto no-scrollbar pt-6 pr-1">
          {filteredGames.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center text-center">
              <p className="text-sm text-white/45">
                {pick("Aucun jeu trouvé", "No games found", "No se encontraron juegos", "Keine Spiele gefunden")}
              </p>
            </div>
          ) : displayMode === "grid" ? (
            <div className="grid grid-cols-3 sm:grid-cols-4 md:grid-cols-5 lg:grid-cols-6 xl:grid-cols-7 gap-5 pb-4">
              {filteredGames.map((game) => (
                <LibraryCard
                  key={game.id}
                  game={game}
                  isRunning={runningGameIds.has(game.id)}
                  onSelect={() => {
                    onSelectGame(game);
                    onClose();
                  }}
                  onPlay={() => onPlayGame(game)}
                  onStop={() => onStopGame(game)}
                  onToggleFavorite={() => onToggleFavorite(game)}
                />
              ))}
            </div>
          ) : (
            <div className="flex flex-col gap-1 pb-6">
              {filteredGames.map((game) => {
                const running = runningGameIds.has(game.id);
                const isUninstalled = game.source === "steam" && !game.install_dir;
                const iconSrc = resolveImageSrc(game.cover_url || game.icon_url || game.hero_url) || fallbackArt(game);
                return (
                  <div
                    key={game.id}
                    onClick={() => {
                      onSelectGame(game);
                      onClose();
                    }}
                    onDoubleClick={(e) => {
                      e.stopPropagation();
                      if (running) onStopGame(game);
                      else onPlayGame(game);
                    }}
                    className={`group flex items-center gap-4 px-3 py-2 rounded-xl hover:px-4 hover:py-3 hover:bg-white/[0.08] cursor-pointer transition-[padding,background-color] duration-150 ${
                      isUninstalled ? "opacity-80 hover:opacity-100" : ""
                    }`}
                  >
                    <div className="w-9 h-9 group-hover:w-14 group-hover:h-14 rounded-lg bg-zinc-900 overflow-hidden shrink-0 flex items-center justify-center transition-[width,height] duration-150">
                      <img
                        src={iconSrc}
                        alt=""
                        loading="lazy"
                        decoding="async"
                        className="w-full h-full object-cover"
                      />
                    </div>

                    <div className="flex-1 min-w-0 flex items-center gap-2.5">
                      <span className="text-sm leading-normal font-semibold text-white/90 group-hover:text-white truncate">
                        {game.name}
                      </span>
                      <span className="px-2 py-0.5 rounded-md bg-white/[0.07] text-[10px] font-semibold uppercase text-white/60 group-hover:text-white/85 shrink-0">
                        {PLATFORM_LABELS[game.source]}
                      </span>
                      {isUninstalled && (
                        <span className="px-2 py-0.5 rounded-md bg-amber-500/15 border border-amber-400/25 text-[10px] font-semibold text-amber-300 shrink-0">
                          {pick("Non téléchargé", "Not downloaded", "No descargado", "Nicht heruntergeladen")}
                        </span>
                      )}
                    </div>

                    <span className="hidden sm:inline text-xs font-mono text-white/45 group-hover:text-white/75 tabular-nums w-20 text-right shrink-0">
                      {game.size_on_disk > 0 ? formatSize(game.size_on_disk) : "—"}
                    </span>

                    <span className="text-xs font-mono text-white/60 group-hover:text-white tabular-nums w-20 text-right shrink-0">
                      {game.playtime_minutes > 0 ? formatPlaytime(game.playtime_minutes) : "—"}
                    </span>

                    <div className="flex items-center justify-end gap-1.5 shrink-0">
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onToggleFavorite(game);
                        }}
                        title={game.is_favorite ? "Retirer des favoris" : "Ajouter aux favoris"}
                        className={`w-8 h-8 rounded-full flex items-center justify-center transition ${
                          game.is_favorite
                            ? "text-amber-400"
                            : "text-white/35 opacity-0 group-hover:opacity-100 hover:text-white"
                        }`}
                      >
                        <Star className={`w-3.5 h-3.5 ${game.is_favorite ? "fill-amber-400" : ""}`} />
                      </button>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          if (running) onStopGame(game);
                          else onPlayGame(game);
                        }}
                        className={`h-8 px-3.5 rounded-full text-[11px] font-semibold inline-flex items-center gap-1.5 transition-colors duration-150 ${
                          running
                            ? "bg-white/20 text-white hover:bg-white/30"
                            : isUninstalled
                              ? "bg-white/10 border border-white/15 text-white hover:bg-white hover:text-zinc-950"
                              : "bg-white text-zinc-950 opacity-0 group-hover:opacity-100 hover:bg-zinc-100"
                        }`}
                      >
                        {running ? (
                          <>
                            <Square className="w-2.5 h-2.5 fill-current" />
                            <span>{pick("Stop", "Stop", "Detener", "Stop")}</span>
                          </>
                        ) : isUninstalled ? (
                          <>
                            <Download className="w-3 h-3" />
                            <span>{pick("Installer", "Install", "Instalar", "Installieren")}</span>
                          </>
                        ) : (
                          <>
                            <Play className="w-2.5 h-2.5 fill-current" />
                            <span>{pick("Jouer", "Play", "Jugar", "Spielen")}</span>
                          </>
                        )}
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </motion.section>
  );
}
