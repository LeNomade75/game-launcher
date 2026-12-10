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
} from "lucide-react";
import type { Game, GameAchievementsSummary, GameDetails } from "../types";
import { api, formatLastPlayed, formatMinutesShort, formatPlaytime, resolveImageSrc } from "../lib/tauri";
import { PLATFORM_LABELS } from "../lib/platforms";
import { useI18n } from "../lib/i18n";

/** ISO dates (Epic) are formatted in the UI language; Steam already sends localized text. */
function formatReleaseDate(raw: string | undefined, locale: string): string {
  const value = raw?.trim();
  if (!value) return "—";
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!m) return value;
  const date = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return date.toLocaleDateString(locale, { day: "numeric", month: "short", year: "numeric" });
}
import { sumDaysInWindow } from "../lib/playtime";

interface GameDossierProps {
  game: Game | null;
  gameDailyMinutes?: Record<string, number>;
  hasCustomHero: boolean;
  hasFriendsDock: boolean;
  onSetCustomHero: (gameId: string, heroUrl: string) => Promise<void>;
  onOpenFolder: (game: Game) => Promise<void>;
}

export function GameDossier({
  game,
  gameDailyMinutes,
  hasCustomHero,
  hasFriendsDock,
  onSetCustomHero,
  onOpenFolder,
}: GameDossierProps) {
  const { pick, locale } = useI18n();
  const [details, setDetails] = useState<GameDetails | null>(null);
  const [achievements, setAchievements] = useState<GameAchievementsSummary | null>(
    null
  );
  const [achFilter, setAchFilter] = useState<"all" | "unlocked" | "locked">("all");
  const [showAllAch, setShowAllAch] = useState(false);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setDetails(null);
    setAchievements(null);
    setAchFilter("all");
    setShowAllAch(false);

    if (!game || !game.appid) {
      setLoading(false);
      return;
    }

    setLoading(true);
    const detailsPromise = api.getGameDetails(game.appid);
    const achPromise =
      game.source === "steam"
        ? api.getGameAchievements(game.appid)
        : Promise.resolve(null);

    void Promise.all([detailsPromise, achPromise])
      .then(([det, ach]) => {
        if (!cancelled) {
          setDetails(det);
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
    }
  };

  const screenshots = details?.screenshots ?? [];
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
                      `Lokale Datei unter ${game.exe_path ?? "deinem Laufwerk"}.`,
`Lokalny plik wykonywalny: ${game.exe_path ?? "na Twoim dysku"}.`
                    )
                  : pick(
                      `Description ${PLATFORM_LABELS[game.source] ?? game.source} indisponible hors ligne.`,
                      `${PLATFORM_LABELS[game.source] ?? game.source} description unavailable offline.`,
                      `Descripción de ${PLATFORM_LABELS[game.source] ?? game.source} no disponible sin conexión.`,
                      `${PLATFORM_LABELS[game.source] ?? game.source}-Beschreibung offline nicht verfügbar.`,
`Opis z ${PLATFORM_LABELS[game.source] ?? game.source} jest niedostępny offline.`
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
                {formatReleaseDate(details?.release_date, locale)}
              </div>
            </div>
          </div>
        </div>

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
                onClick={() => void handleBrowseWallpaper()}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-white/[0.08] hover:bg-white/[0.15] text-xs font-medium text-white transition"
              >
                <Upload className="w-3.5 h-3.5" />
                <span>{pick("Image locale", "Local image", "Imagen local", "Lokales Bild")}</span>
              </button>
              {hasCustomHero && (
                <button
                  onClick={() => void onSetCustomHero(game.id, "")}
                  className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-white/[0.06] hover:bg-white/[0.12] text-xs font-medium text-white/75 hover:text-white transition"
                >
                  <RotateCcw className="w-3.5 h-3.5" />
                  <span>{pick("Par défaut", "Default", "Predeterminado", "Standard")}</span>
                </button>
              )}
            </div>
          </div>

          {screenshots.length > 0 ? (
            <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-3.5">
              {screenshots.map((shotUrl) => {
                const isSelected =
                  resolveImageSrc(game.hero_url) === resolveImageSrc(shotUrl);
                return (
                  <button
                    key={shotUrl}
                    onClick={() => void onSetCustomHero(game.id, shotUrl)}
                    title={pick("Définir comme fond d'écran", "Set as wallpaper", "Usar como fondo", "Als Hintergrund festlegen", "Ustaw jako tapetę")}
                    className={`group relative aspect-video rounded-xl overflow-hidden bg-zinc-900 transition-transform duration-200 hover:scale-[1.02] ${
                      isSelected ? "ring-2 ring-white" : ""
                    }`}
                  >
                    <img
                      src={shotUrl}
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
