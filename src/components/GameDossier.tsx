import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Check,
  FolderOpen,
  Image as ImageIcon,
  Lock,
  RotateCcw,
  Trophy,
  Upload,
  Package,
  Shuffle,
} from "lucide-react";
import type { Game, GameAchievementsSummary, GameDetails, PrismInstanceDetails } from "../types";
import { api, formatLastPlayed, formatMinutesShort, formatPlaytime, formatSize, resolveImageSrc } from "../lib/tauri";
import { PLATFORM_LABELS } from "../lib/platforms";
import { useI18n } from "../lib/i18n";
import { sumDaysInWindow } from "./StatsCharts";

interface GameDossierProps {
  game: Game | null;
  gameDailyMinutes?: Record<string, number>;
  hasCustomHero: boolean;
  customHeroUrl: string | null;
  shuffleImages: string[];
  onUpdateShuffleImages: (gameId: string, images: string[]) => Promise<void>;
  hasFriendsDock: boolean;
  onSetCustomHero: (gameId: string, heroUrl: string) => Promise<void>;
  onOpenFolder: (game: Game) => Promise<void>;
}

export function GameDossier({
  game,
  gameDailyMinutes,
  hasCustomHero,
  customHeroUrl,
  shuffleImages,
  onUpdateShuffleImages,
  hasFriendsDock,
  onSetCustomHero,
  onOpenFolder,
}: GameDossierProps) {
  const { pick, locale } = useI18n();
  const [details, setDetails] = useState<GameDetails | null>(null);
  const [prismDetails, setPrismDetails] = useState<PrismInstanceDetails | null>(null);
  const [achievements, setAchievements] = useState<GameAchievementsSummary | null>(
    null
  );
  const [achFilter, setAchFilter] = useState<"all" | "unlocked" | "locked">("all");
  const [showAllAch, setShowAllAch] = useState(false);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setDetails(null);
    setPrismDetails(null);
    setAchievements(null);
    setAchFilter("all");
    setShowAllAch(false);

    if (!game || !game.appid) {
      setLoading(false);
      return;
    }

    setLoading(true);
    const detailsPromise = api.getGameDetails(game.appid);
    const prismPromise = game.source === "prism"
      ? api.getPrismInstanceDetails(game.id)
      : Promise.resolve(null);
    const achPromise =
      game.source === "steam"
        ? api.getGameAchievements(game.appid)
        : Promise.resolve(null);

    void Promise.all([detailsPromise, achPromise, prismPromise])
      .then(([det, ach, prism]) => {
        if (!cancelled) {
          setDetails(det);
          setPrismDetails(prism);
          setAchievements(ach);
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [game?.id, game?.appid, game?.source]);

  if (!game) {
    return null;
  }

  const handleBrowseWallpaper = async () => {
    const selected = await open({
      multiple: false,
      title: pick("Choisir un fond d'écran personnalisé", "Choose a custom wallpaper", "Elegir un fondo personalizado", "Eigenes Hintergrundbild wählen"),
      filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    if (typeof selected === "string" && selected) {
      await onSetCustomHero(game.id, selected);
      if (shuffleEnabled && !shuffleImages.includes(selected)) await onUpdateShuffleImages(game.id, [...shuffleImages, selected]);
    }
  };

  const screenshots = details?.screenshots ?? [];
  const wallpaperOptions = Array.from(new Set([game.hero_url, ...screenshots, customHeroUrl ?? ""].filter(Boolean)));
  const shuffleEnabled = shuffleImages.length > 0;
  const toggleShuffleImage = (imageUrl: string) => {
    const next = shuffleImages.includes(imageUrl) ? shuffleImages.filter((url) => url !== imageUrl) : [...shuffleImages, imageUrl];
    void onUpdateShuffleImages(game.id, next);
  };
  const real14DaysMins = Math.max(
    game.playtime_2weeks_minutes || 0,
    sumDaysInWindow(gameDailyMinutes, 14)
  );

  return (
    <section
      aria-label={`${pick("Fiche de", "Details for", "Ficha de", "Details zu")} ${game.name}`}
      className={`relative z-10 w-full bg-black/75 backdrop-blur-2xl border-t border-white/10 pl-28 py-10 ${
        hasFriendsDock ? "pr-28" : "pr-10"
      }`}
    >
      <div className="max-w-6xl mx-auto flex flex-col gap-8">
        {/* Top Row: Title, Genres, Metacritic, Open Folder */}
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex flex-col gap-2 min-w-0">
            <div className="flex flex-wrap items-center gap-2.5">
              <h2 className="text-2xl font-bold tracking-tight text-white">
                {game.name}
              </h2>
              {details?.metacritic_score !== null &&
                details?.metacritic_score !== undefined && (
                  <span className="px-2.5 py-0.5 rounded-full bg-white/10 text-white/85 text-xs font-semibold tabular-nums">
                    Metacritic {details.metacritic_score}
                  </span>
                )}
            </div>

            {details && details.genres.length > 0 && (
              <div className="flex flex-wrap items-center gap-2">
                {details.genres.map((genre) => (
                  <span
                    key={genre}
                    className="px-3 py-0.5 rounded-full bg-white/[0.07] text-[11px] font-medium text-white/75"
                  >
                    {genre}
                  </span>
                ))}
              </div>
            )}
          </div>

          <button
            onClick={() => void onOpenFolder(game)}
            className="inline-flex items-center gap-2 px-4 py-2 rounded-full bg-white/[0.08] hover:bg-white/[0.15] text-xs font-semibold text-white transition shrink-0"
          >
            <FolderOpen className="w-3.5 h-3.5" />
            <span>{pick("Ouvrir le dossier", "Open folder", "Abrir carpeta", "Ordner öffnen")}</span>
          </button>
        </div>

        {/* Synopsis + Metadata Grid */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
          <div className="lg:col-span-7 rounded-2xl bg-white/[0.04] p-5 flex flex-col justify-between gap-4">
            <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
              {pick("À propos", "About", "Acerca de", "Info")}
            </div>
            {loading ? (
              <div className="flex flex-col gap-2 animate-pulse">
                <div className="h-3 w-full rounded-full bg-white/10" />
                <div className="h-3 w-5/6 rounded-full bg-white/10" />
                <div className="h-3 w-2/3 rounded-full bg-white/10" />
              </div>
            ) : details?.short_description ? (
              <p className="text-sm text-white/80 leading-relaxed">
                {details.short_description}
              </p>
            ) : (
              <p className="text-sm text-white/55 leading-relaxed">
                {game.source === "local"
                  ? pick(
                      `Exécutable local situé dans ${game.exe_path ?? "votre disque"}.`,
                      `Local executable located at ${game.exe_path ?? "your disk"}.`,
                      `Ejecutable local ubicado en ${game.exe_path ?? "tu disco"}.`,
                      `Lokale Datei unter ${game.exe_path ?? "deinem Laufwerk"}.`
                    )
                  : pick(
                      `Description ${PLATFORM_LABELS[game.source] ?? game.source} indisponible hors ligne.`,
                      `${PLATFORM_LABELS[game.source] ?? game.source} description unavailable offline.`,
                      `Descripción de ${PLATFORM_LABELS[game.source] ?? game.source} no disponible sin conexión.`,
                      `${PLATFORM_LABELS[game.source] ?? game.source}-Beschreibung offline nicht verfügbar.`
                    )}
              </p>
            )}
          </div>

          <div className="lg:col-span-5 rounded-2xl bg-white/[0.04] p-5 grid grid-cols-2 gap-4">
            <div>
              <div className="text-[11px] text-white/45">{pick("Développeur", "Developer", "Desarrollador", "Entwickler")}</div>
              <div className="text-xs font-semibold text-white mt-0.5 truncate">
                {details?.developers.join(", ") ||
                  (game.source === "local"
                    ? "Local"
                    : game.source !== "steam"
                      ? PLATFORM_LABELS[game.source] ?? game.source
                      : "—")}
              </div>
            </div>
            <div>
              <div className="text-[11px] text-white/45">{pick("Éditeur", "Publisher", "Editor", "Publisher")}</div>
              <div className="text-xs font-semibold text-white mt-0.5 truncate">
                {details?.publishers.join(", ") || "—"}
              </div>
            </div>
            <div>
              <div className="text-[11px] text-white/45">{pick("Temps de jeu total", "Total playtime", "Tiempo de juego total", "Gesamtspielzeit")}</div>
              <div className="text-xs font-semibold text-white mt-0.5">
                {game.source === "local" && game.playtime_minutes === 0
                  ? "Local"
                  : formatPlaytime(game.playtime_minutes)}
              </div>
            </div>
            <div>
              <div className="text-[11px] text-white/45">{pick("14 derniers jours", "Last 14 days", "Últimos 14 días", "Letzte 14 Tage")}</div>
              <div className="text-xs font-semibold text-white mt-0.5">
                {game.source !== "local"
                  ? formatMinutesShort(real14DaysMins)
                  : real14DaysMins > 0
                    ? formatMinutesShort(real14DaysMins)
                    : "—"}
              </div>
            </div>
            <div>
              <div className="text-[11px] text-white/45">{pick("Dernière session", "Last session", "Última sesión", "Letzte Sitzung")}</div>
              <div className="text-xs font-semibold text-white mt-0.5">
                {formatLastPlayed(game.last_played)}
              </div>
            </div>
            <div>
              <div className="text-[11px] text-white/45">{pick("Sortie", "Release", "Lanzamiento", "Erscheinung")}</div>
              <div className="text-xs font-semibold text-white mt-0.5 truncate">
                {details?.release_date || "—"}
              </div>
            </div>
          </div>
        </div>

        {/* Prism instance: loader and installed mods resolved through Modrinth hashes */}
        {game.source === "prism" && (
          <div className="rounded-2xl bg-white/[0.04] border border-white/[0.07] p-5 flex flex-col gap-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2">
                <Package className="w-4 h-4 text-white/65" />
                <h3 className="text-sm font-semibold text-white">
                  {pick("Instance Minecraft", "Minecraft instance", "Instancia Minecraft", "Minecraft-Instanz")}
                </h3>
              </div>
              <span className="text-xs text-white/55">
                {prismDetails ? formatSize(prismDetails.size_on_disk) : "—"}
              </span>
            </div>
            {prismDetails ? (
              <>
                <div className="grid grid-cols-2 sm:grid-cols-3 gap-3">
                  <div className="rounded-xl bg-white/[0.04] p-3">
                    <div className="text-[11px] text-white/45">Minecraft</div>
                    <div className="text-sm font-semibold text-white mt-1">{prismDetails.minecraft_version ?? "—"}</div>
                  </div>
                  <div className="rounded-xl bg-white/[0.04] p-3">
                    <div className="text-[11px] text-white/45">{pick("Chargeur de mods", "Mod loader", "Cargador de mods", "Mod-Loader")}</div>
                    <div className="text-sm font-semibold text-white mt-1">{prismDetails.mod_loader ?? pick("Non détecté", "Not detected", "No detectado", "Nicht erkannt")}</div>
                  </div>
                  <div className="rounded-xl bg-white/[0.04] p-3">
                    <div className="text-[11px] text-white/45">{pick("Mods installés", "Installed mods", "Mods instalados", "Installierte Mods")}</div>
                    <div className="text-sm font-semibold text-white mt-1">{prismDetails.mods.length}</div>
                    <div className="text-[10px] text-white/40">{prismDetails.modrinth_matched} Modrinth</div>
                  </div>
                </div>
                {prismDetails.mods.length > 0 ? (
                  <div className="flex flex-col gap-2">
                    {prismDetails.mods.map((mod) => (
                      <div key={mod.file_name} className="flex items-center gap-3 rounded-xl bg-white/[0.035] px-3 py-2.5 min-w-0">
                        {mod.icon_url ? (
                          <img src={mod.icon_url} alt="" className="w-9 h-9 rounded-lg object-cover bg-white/5 shrink-0" />
                        ) : (
                          <div className="w-9 h-9 rounded-lg bg-white/[0.07] flex items-center justify-center shrink-0">
                            <Package className="w-4 h-4 text-white/45" />
                          </div>
                        )}
                        <div className="min-w-0 flex-1">
                          <div className="text-xs font-semibold text-white truncate">{mod.title}</div>
                          <div className="text-[10px] text-white/45 truncate">
                            {mod.version ? `v${mod.version} · ` : ""}{mod.file_name}
                          </div>
                          {mod.description && <div className="text-[10px] text-white/55 line-clamp-2 mt-0.5">{mod.description}</div>}
                        </div>
                        <div className="text-[10px] text-white/40 shrink-0">{formatSize(mod.size_bytes)}</div>
                        {mod.project_url && (
                          <a href={mod.project_url} target="_blank" rel="noreferrer" className="text-[10px] text-white/60 hover:text-white shrink-0">
                            Modrinth ↗
                          </a>
                        )}
                      </div>
                    ))}
                  </div>
                ) : (
                  <p className="text-xs text-white/45">{pick("Aucun fichier .jar trouvé dans le dossier mods.", "No .jar files found in the mods folder.", "No se encontraron archivos .jar en mods.", "Keine .jar-Dateien im Mods-Ordner gefunden.")}</p>
                )}
              </>
            ) : loading ? (
              <div className="text-xs text-white/45 animate-pulse">
                {pick("Analyse de l'instance et identification des mods…", "Scanning instance and identifying mods…", "Analizando la instancia e identificando mods…", "Instanz und Mods werden analysiert…")}
              </div>
            ) : (
              <p className="text-xs text-white/45">
                {pick("Impossible de lire les informations de cette instance.", "Unable to read this instance's details.", "No se pudo leer la información de esta instancia.", "Instanzinformationen konnten nicht gelesen werden.")}
              </p>
            )}
          </div>
        )}

        {/* Steam Achievements Showcase */}
        {game.source === "steam" && achievements && achievements.total > 0 && (() => {
          const list = achievements.achievements.filter((a) => {
            if (achFilter === "unlocked") return a.unlocked;
            if (achFilter === "locked") return !a.unlocked;
            return true;
          });
          const visibleList = showAllAch ? list : list.slice(0, 8);
          return (
            <div className="rounded-2xl bg-white/[0.04] border border-white/[0.07] p-5 flex flex-col gap-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-2.5">
                  <Trophy className="w-4 h-4 text-amber-300" />
                  <h3 className="text-sm font-semibold text-white">
                    {pick("Succès Steam", "Steam Achievements", "Logros de Steam", "Steam-Erfolge")}
                  </h3>
                  <span className="px-2.5 py-0.5 rounded-full bg-white/[0.08] text-xs font-mono text-white/85 tabular-nums">
                    {achievements.unlocked} / {achievements.total} · {achievements.percent}%
                  </span>
                </div>

                <div className="inline-flex rounded-full bg-white/[0.06] p-0.5 gap-0.5">
                  {(
                    [
                      ["all", pick("Tous", "All", "Todos", "Alle")],
                      ["unlocked", pick("Débloqués", "Unlocked", "Desbloqueados", "Freigeschaltet")],
                      ["locked", pick("Verrouillés", "Locked", "Bloqueados", "Gesperrt")],
                    ] as const
                  ).map(([id, label]) => (
                    <button
                      key={id}
                      type="button"
                      onClick={() => setAchFilter(id)}
                      className={`px-3 h-7 rounded-full text-[11px] font-medium transition ${
                        achFilter === id
                          ? "bg-white text-zinc-950 font-semibold"
                          : "text-white/60 hover:text-white"
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="w-full h-1.5 rounded-full bg-white/10 overflow-hidden">
                <div
                  className="h-full rounded-full bg-white transition-all duration-500"
                  style={{ width: `${Math.min(100, achievements.percent)}%` }}
                />
              </div>

              {visibleList.length === 0 ? (
                <p className="text-xs text-white/45 py-2">
                  {pick("Aucun succès dans cette catégorie.", "No achievements in this category.", "Sin logros en esta categoría.", "Keine Erfolge in dieser Kategorie.")}
                </p>
              ) : (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
                  {visibleList.map((ach) => (
                    <div
                      key={ach.api_name || ach.name}
                      className={`flex items-center gap-3 rounded-xl px-3 py-2.5 transition ${
                        ach.unlocked ? "bg-white/[0.06]" : "bg-white/[0.025] opacity-70"
                      }`}
                    >
                      <div className="relative w-10 h-10 rounded-lg overflow-hidden bg-zinc-900 shrink-0 flex items-center justify-center">
                        {ach.icon_url ? (
                          <img
                            src={ach.icon_url}
                            alt={ach.name}
                            loading="lazy"
                            className={`w-full h-full object-cover ${
                              ach.unlocked ? "" : "grayscale opacity-65"
                            }`}
                          />
                        ) : (
                          <Trophy className="w-4 h-4 text-white/35" />
                        )}
                        {!ach.unlocked && (
                          <span className="absolute bottom-0.5 right-0.5 w-4 h-4 rounded-full bg-black/75 flex items-center justify-center">
                            <Lock className="w-2.5 h-2.5 text-white/70" />
                          </span>
                        )}
                      </div>

                      <div className="min-w-0 flex-1">
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-xs font-semibold text-white truncate">
                            {ach.name}
                          </span>
                          {ach.unlock_time && (
                            <span className="text-[10px] font-mono text-white/40 shrink-0">
                              {new Date(ach.unlock_time * 1000).toLocaleDateString(
                                locale,
                                { day: "2-digit", month: "short", year: "2-digit" }
                              )}
                            </span>
                          )}
                        </div>
                        {ach.description && (
                          <p className="text-[11px] text-white/50 line-clamp-1 mt-0.5">
                            {ach.description}
                          </p>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              )}

              {list.length > 8 && (
                <div className="flex justify-center pt-1">
                  <button
                    type="button"
                    onClick={() => setShowAllAch((v) => !v)}
                    className="px-4 h-8 rounded-full bg-white/[0.07] hover:bg-white/[0.14] text-xs font-medium text-white/80 hover:text-white transition"
                  >
                    {showAllAch
                      ? pick("Réduire", "Collapse", "Reducir", "Einklappen")
                      : `${pick("Voir tout", "View all", "Ver todo", "Alle anzeigen")} (${list.length})`}
                  </button>
                </div>
              )}
            </div>
          );
        })()}

        {/* Customize Wallpapers & HD Screenshots */}
        <div className="flex flex-col gap-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <ImageIcon className="w-4 h-4 text-white/60" />
              <h3 className="text-sm font-semibold text-white">
                {pick("Personnaliser le fond d'écran", "Customize wallpaper", "Personalizar fondo", "Hintergrund anpassen")}
              </h3>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => void onUpdateShuffleImages(game.id, shuffleEnabled ? [] : wallpaperOptions)}
                disabled={wallpaperOptions.length < 2 && !shuffleEnabled}
                aria-pressed={shuffleEnabled}
                title={pick("Mélanger uniquement les images cochées", "Shuffle only the checked images")}
                className={"inline-flex items-center gap-1.5 px-1.5 py-1.5 text-xs font-semibold transition disabled:opacity-30 " + (shuffleEnabled ? "text-yellow-400" : "text-white/60 hover:text-white")}
              >
                <Shuffle className="w-3.5 h-3.5" />
                <span>shuffle</span>
              </button>
              <button
                onClick={() => void handleBrowseWallpaper()}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-white/[0.08] hover:bg-white/[0.15] text-xs font-medium text-white transition"
              >
                <Upload className="w-3.5 h-3.5" />
                <span>{pick("Image locale", "Local image", "Imagen local", "Lokales Bild")}</span>
              </button>
              {hasCustomHero && (
                <button
                  onClick={async () => {
                    await onSetCustomHero(game.id, "");
                    if (customHeroUrl) await onUpdateShuffleImages(game.id, shuffleImages.filter((url) => url !== customHeroUrl));
                  }}
                  className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-white/[0.06] hover:bg-white/[0.12] text-xs font-medium text-white/75 hover:text-white transition"
                >
                  <RotateCcw className="w-3.5 h-3.5" />
                  <span>{pick("Par défaut", "Default", "Predeterminado", "Standard")}</span>
                </button>
              )}
            </div>
          </div>

          {wallpaperOptions.length > 0 ? (
            <>
              {shuffleEnabled && (
                <p className="text-xs text-yellow-400/80">
                  {shuffleImages.length} image(s) sélectionnée(s) pour le shuffle.
                </p>
              )}
              <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-3.5">
                {wallpaperOptions.map((shotUrl) => {
                const isSelected = shuffleEnabled
                  ? shuffleImages.includes(shotUrl)
                  : resolveImageSrc(customHeroUrl ?? game.hero_url) === resolveImageSrc(shotUrl);
                return (
                  <button
                    key={shotUrl}
                    onClick={() => shuffleEnabled ? toggleShuffleImage(shotUrl) : void onSetCustomHero(game.id, shotUrl)}
                    title={shuffleEnabled ? pick("Inclure ou exclure du shuffle", "Include or exclude from shuffle") : pick("Définir comme fond d’écran", "Set as wallpaper")}
                    aria-pressed={isSelected}
                    className={`group relative aspect-video rounded-xl overflow-hidden bg-zinc-900 transition-transform duration-200 hover:scale-[1.02] ${
                      isSelected ? "ring-2 ring-white" : ""
                    }`}
                  >
                    <img
                      src={resolveImageSrc(shotUrl)}
                      alt={game.name}
                      loading="lazy"
                      className="w-full h-full object-cover"
                    />
                    <div
                      className={`absolute inset-0 transition-opacity ${
                        isSelected
                          ? "bg-black/25 opacity-100"
                          : "bg-black/35 opacity-0 group-hover:opacity-100"
                      }`}
                    />
                    {isSelected && (
                      <span className="absolute top-2 right-2 w-6 h-6 rounded-full bg-white text-zinc-950 flex items-center justify-center shadow">
                        <Check className="w-3.5 h-3.5" />
                      </span>
                    )}
                  </button>
                );
              })}
              </div>
            </>
          ) : (
            !loading && (
              <p className="text-xs text-white/45">
                {pick(
                  "Utilisez le bouton « Image locale » ci-dessus pour personnaliser l'arrière-plan de ce jeu.",
                  "Use the “Local image” button above to customize this game's background.",
                  "Usa el botón «Imagen local» de arriba para personalizar el fondo de este juego.",
                  "Nutze die Schaltfläche „Lokales Bild“ oben, um den Hintergrund anzupassen."
                )}
              </p>
            )
          )}
        </div>
      </div>
    </section>
  );
}
