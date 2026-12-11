import { useEffect, useId, useMemo, useState } from "react";
import { motion, animate, useMotionValue, useTransform } from "framer-motion";
import { Clock3, Flame, Gamepad2, Sparkles, Trophy } from "lucide-react";
import type { AccentPalette, Game, GameSource, PlaySession, PlaytimeAnalytics } from "../types";
import { PLATFORM_LABELS, PLATFORM_ORDER } from "../lib/platforms";
import { fallbackArt } from "../lib/fallbackArt";
import {
  formatMinutesShort,
  formatPlaytime,
  formatSize,
  resolveImageSrc,
} from "../lib/tauri";
import { useI18n } from "../lib/i18n";

const EXPO: [number, number, number, number] = [0.16, 1, 0.3, 1];
const BACK: [number, number, number, number] = [0.22, 1, 0.36, 1];

const PALETTE_HEX: Record<
  AccentPalette,
  [string, string, string, string, string]
> = {
  mono: ["#ffffff", "#d4d4d8", "#a1a1aa", "#71717a", "#52525b"],
  ocean: ["#56a3d9", "#9cd3f8", "#38bdf8", "#818cf8", "#22d3ee"],
  sage: ["#8fd1ad", "#c9e8d3", "#56a07b", "#ece2a8", "#a9dcc6"],
  amber: ["#f6c96c", "#fde68a", "#d69429", "#fb923c", "#f59e0b"],
};

const HEAT_PALETTES: Record<AccentPalette, [string, string, string, string, string]> = {
  mono: [
    "rgba(255,255,255,0.06)",
    "rgba(255,255,255,0.16)",
    "rgba(255,255,255,0.34)",
    "rgba(255,255,255,0.62)",
    "rgba(255,255,255,0.92)",
  ],
  ocean: ["rgba(255,255,255,0.06)", "#1d4e73", "#2b73a8", "#56a3d9", "#9cd3f8"],
  sage: ["rgba(255,255,255,0.06)", "#1f4b38", "#2f6b4f", "#56a07b", "#96dbb6"],
  amber: ["rgba(255,255,255,0.06)", "#664410", "#9c6818", "#d69429", "#f6c96c"],
};

export function AnimatedCount({
  value,
  format,
}: {
  value: number;
  format: (n: number) => string;
}) {
  const mv = useMotionValue(0);
  const txt = useTransform(mv, (v) => format(v));
  useEffect(() => {
    const c = animate(mv, value, { duration: 0.9, ease: [0.33, 1, 0.68, 1] });
    return () => c.stop();
  }, [value, mv]);
  return <motion.span>{txt}</motion.span>;
}

function GameThumb({
  game,
  imageUrl,
  fallbackImageUrl,
  steamAppId,
  alt,
  className = "w-9 h-9 rounded-xl",
}: {
  game: Game | undefined;
  imageUrl?: string;
  fallbackImageUrl?: string;
  steamAppId?: string;
  alt?: string;
  className?: string;
}) {
  const [imageStage, setImageStage] = useState(0);
  const appId = steamAppId || (/^\d+$/.test(game?.id ?? "") ? game?.id : "");
  const candidates = [
    imageUrl,
    game?.cover_url,
    game?.icon_url,
    appId ? `https://cdn.cloudflare.steamstatic.com/steam/apps/${appId}/library_600x900.jpg` : "",
    appId ? `https://cdn.cloudflare.steamstatic.com/steam/apps/${appId}/header.jpg` : "",
    fallbackImageUrl,
    game ? fallbackArt(game) : "",
  ]
    .map((url) => resolveImageSrc(url || ""))
    .filter((url, index, all) => Boolean(url) && all.indexOf(url) === index);

  useEffect(() => {
    setImageStage(0);
  }, [candidates.join("|")]);

  const src = candidates[imageStage];

  return (
    <div
      className={`${className} overflow-hidden bg-white/10 shrink-0 flex items-center justify-center`}
    >
      {src ? (
        <img
          src={src}
          alt={alt || game?.name || ""}
          loading="lazy"
          decoding="async"
          onError={() => setImageStage((stage) => stage + 1)}
          className="w-full h-full object-cover"
        />
      ) : (
        <Gamepad2 className="w-4 h-4 text-white/45" />
      )}
    </div>
  );
}

function ymdToDayNumber(ymd: string): number {
  const [year, month, day] = ymd.split("-").map(Number);
  if (!year || !month || !day) return Number.NaN;
  return Date.UTC(year, month - 1, day);
}

function localTodayDayNumber(): number {
  const now = new Date();
  return Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
}

export function sumDaysInWindow(
  dailyMap: Record<string, number> | undefined,
  daysBack: number
): number {
  if (!dailyMap || daysBack <= 0) return 0;
  const today = localTodayDayNumber();
  const cutoff = today - (daysBack - 1) * 86_400_000;
  let total = 0;
  for (const [ymd, mins] of Object.entries(dailyMap)) {
    const day = ymdToDayNumber(ymd);
    if (Number.isFinite(day) && day >= cutoff && day <= today) total += mins;
  }
  return total;
}

export function sumDaysRange(
  dailyMap: Record<string, number> | undefined,
  startDaysAgo: number,
  endDaysAgo: number
): number {
  if (!dailyMap) return 0;
  const today = localTodayDayNumber();
  const start = today - startDaysAgo * 86_400_000;
  const end = today - endDaysAgo * 86_400_000;
  let total = 0;
  for (const [ymd, mins] of Object.entries(dailyMap)) {
    const day = ymdToDayNumber(ymd);
    if (Number.isFinite(day) && day >= start && day <= end) total += mins;
  }
  return total;
}

/** Sum only Game Launcher sessions from January 1 through today (local calendar year). */
export function sumDaysInCurrentYear(
  dailyMap: Record<string, number> | undefined
): number {
  if (!dailyMap) return 0;
  const now = new Date();
  const firstDay = Date.UTC(now.getFullYear(), 0, 1);
  const today = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
  let total = 0;
  for (const [ymd, mins] of Object.entries(dailyMap)) {
    const day = ymdToDayNumber(ymd);
    if (Number.isFinite(day) && day >= firstDay && day <= today) total += mins;
  }
  return total;
}

export function getDailySeries(
  dailyMap: Record<string, number> | undefined,
  daysBack: number
): number[] {
  const today = localTodayDayNumber();
  const out: number[] = [];
  for (let i = daysBack - 1; i >= 0; i -= 1) {
    const ymd = new Date(today - i * 86_400_000).toISOString().slice(0, 10);
    out.push(dailyMap?.[ymd] ?? 0);
  }
  return out;
}

function DeltaBadge({ pct }: { pct: number | null }) {
  if (pct === null || !Number.isFinite(pct)) {
    return (
      <span className="inline-flex items-center px-2 py-0.5 rounded-full bg-white/[0.08] text-[10px] font-semibold text-white/60 tabular-nums">
        En direct
      </span>
    );
  }
  const positive = pct >= 0;
  return (
    <span
      className={`inline-flex items-center gap-0.5 px-2 py-0.5 rounded-full text-[10px] font-semibold tabular-nums ${
        positive
          ? "bg-emerald-500/15 text-emerald-300"
          : "bg-rose-500/15 text-rose-300"
      }`}
    >
      <span>{positive ? "↑" : "↓"}</span>
      <span>{Math.abs(Math.round(pct))}%</span>
    </span>
  );
}

/* -------------------------------------------------------------------------
   0A. 4 Editorial Mini-Chart KPI Cards (Frosted Glass + Interactive Hover)
   ------------------------------------------------------------------------- */
export function ActivityKpiGrid({
  games,
  localGames,
  dailyTotals,
  gameDailyMinutes,
  gameLifetimeMinutes,
  dailySessionCounts,
  palette,
}: {
  games: Game[];
  localGames: Game[];
  dailyTotals: Record<string, number>;
  gameDailyMinutes: Record<string, Record<string, number>>;
  gameLifetimeMinutes: Record<string, number>;
  dailySessionCounts: Record<string, number>;
  palette: AccentPalette;
}) {
  const { pick, lang } = useI18n();
  const colors = PALETTE_HEX[palette];
  const uid = useId().replace(/:/g, "");

  const [hoveredBar3, setHoveredBar3] = useState<number | null>(null);
  const [hoveredDay7, setHoveredDay7] = useState<number | null>(null);
  const [hoveredRing30, setHoveredRing30] = useState(false);
  const [hoveredTopGame, setHoveredTopGame] = useState<number | null>(null);

  useEffect(() => {
    setHoveredBar3(null);
    setHoveredDay7(null);
    setHoveredRing30(false);
    setHoveredTopGame(null);
  }, [dailyTotals, gameDailyMinutes]);

  const series7 = useMemo(() => getDailySeries(dailyTotals, 7), [dailyTotals]);
  const last3 = series7.slice(-3);
  const max3 = Math.max(1, ...last3);
  const dayLabels3 = [
    pick("Avant-hier", "2 days ago", "Anteayer", "Vorgestern"),
    pick("Hier", "Yesterday", "Ayer", "Gestern"),
    pick("Aujourd'hui", "Today", "Hoy", "Heute"),
  ] as const;

  const days7Meta = useMemo(() => {
    const now = new Date();
    const weekdaysByLang = {
      fr: ["Dim.", "Lun.", "Mar.", "Mer.", "Jeu.", "Ven.", "Sam."],
      en: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
      es: ["Dom.", "Lun.", "Mar.", "Mié.", "Jue.", "Vie.", "Sáb."],
      de: ["So.", "Mo.", "Di.", "Mi.", "Do.", "Fr.", "Sa."],
      pl: ["Ndz.", "Pon.", "Wt.", "Śr.", "Czw.", "Pt.", "Sob."],
    };
    const weekdays = weekdaysByLang[lang];
    return series7.map((_, idx) => {
      const d = new Date(now);
      d.setDate(now.getDate() - (6 - idx));
      return {
        short: `${weekdays[d.getDay()]} ${d.getDate()}`,
        isToday: idx === 6,
      };
    });
  }, [series7, lang]);

  const todayMins = series7[series7.length - 1] ?? 0;
  const weekMins = series7.reduce((s, v) => s + v, 0);
  const prevWeekMins = useMemo(
    () => sumDaysRange(dailyTotals, 13, 7),
    [dailyTotals]
  );

  const avgDaily7 = weekMins / 7;
  const todayDelta =
    avgDaily7 > 0 ? ((todayMins - avgDaily7) / avgDaily7) * 100 : null;
  const weekDelta =
    prevWeekMins > 0 ? ((weekMins - prevWeekMins) / prevWeekMins) * 100 : null;

  const series30 = useMemo(() => getDailySeries(dailyTotals, 30), [dailyTotals]);
  const monthMins = series30.reduce((s, v) => s + v, 0);
  const monthSessions = sumDaysInWindow(dailySessionCounts, 30);
  const avgSessionMins30 =
    monthSessions > 0 ? Math.round(monthMins / monthSessions) : 0;
  const weekSessions = sumDaysInWindow(dailySessionCounts, 7);
  const activeDays30 = series30.filter((v) => v > 0).length;
  const activePct30 = Math.round((activeDays30 / 30) * 100);
  const avgActiveDay30 =
    activeDays30 > 0 ? Math.round(monthMins / activeDays30) : 0;

  // Lifetime playtime is a per-device snapshot; recent periods remain session-based.
  const totalPlaytimeMins = useMemo(
    () => games.reduce((sum, game) => sum + (gameLifetimeMinutes?.[game.id] ?? 0), 0),
    [games, gameLifetimeMinutes]
  );
  // Disk usage belongs to this installation, not to the selected remote device.
  const totalStorageBytes = useMemo(
    () => localGames.reduce((sum, game) => sum + (game.size_on_disk || 0), 0),
    [localGames]
  );
  const platformSummary = useMemo(() => {
    const counts = new Map<GameSource, number>();
    for (const g of games) {
      counts.set(g.source, (counts.get(g.source) ?? 0) + 1);
    }
    const parts = PLATFORM_ORDER.filter((src) => (counts.get(src) ?? 0) > 0).map(
      (src) =>
        `${counts.get(src)} ${src === "local" ? pick("locaux", "local", "locales", "lokal") : PLATFORM_LABELS[src]}`
    );
    const minecraftInstances = games.filter((game) =>
      ["prism", "multimc", "atlauncher"].includes(game.source)
    );
    if (minecraftInstances.length > 0) {
      const minecraftMinutes = minecraftInstances.reduce(
        (sum, game) => sum + (gameLifetimeMinutes?.[game.id] ?? 0),
        0
      );
      parts.push(
        `Minecraft · ${minecraftInstances.length} ${pick("instances", "instances", "instancias", "Instanzen")} · ${formatPlaytime(minecraftMinutes)}`
      );
    }
    return parts.length > 0 ? parts.join(" · ") : pick("0 jeu", "0 games", "0 juegos", "0 Spiele");
  }, [games, gameLifetimeMinutes, pick]);

  const top8Games = useMemo(() => {
    const items: Array<{ name: string; minutes: number }> = [...games]
      .map((game) => ({
        name: game.name,
        minutes: gameLifetimeMinutes?.[game.id] ?? 0,
      }))
      .sort((a, b) => b.minutes - a.minutes)
      .slice(0, 8);
    while (items.length < 8) {
      items.push({
        name: pick("Aucun jeu", "No game", "Sin juego", "Kein Spiel"),
        minutes: 0,
      });
    }
    return items;
  }, [games, gameLifetimeMinutes, pick]);
  const maxTop8 = Math.max(1, ...top8Games.map((g) => g.minutes));

  // Build 7-day SVG sparkline path (92 x 40 viewBox)
  const spark = useMemo(() => {
    const W = 92;
    const H = 40;
    const maxV = Math.max(1, ...series7);
    const pts = series7.map((v, i) => {
      const x = 4 + (i / 6) * (W - 8);
      const y = H - 6 - (v / maxV) * (H - 14);
      return { x, y, v };
    });
    const lineD = pts
      .map((p, i) => `${i === 0 ? "M" : "L"}${p.x.toFixed(1)},${p.y.toFixed(1)}`)
      .join(" ");
    const areaD = `${lineD} L${pts[pts.length - 1].x.toFixed(1)},${H} L${pts[0].x.toFixed(1)},${H} Z`;
    return { lineD, areaD, pts, W, H };
  }, [series7]);

  const activeSparkIdx = hoveredDay7 ?? spark.pts.length - 1;
  const activeSparkPt = spark.pts[activeSparkIdx];

  return (
    <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3.5">
      {/* Card 1: Aujourd'hui (Frosted glass card + interactive 3 vertical bars) */}
      <div className="rounded-2xl bg-white/[0.05] hover:bg-white/[0.07] backdrop-blur-xl border border-white/[0.08] p-4 flex flex-col justify-between gap-3 transition-colors">
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-medium text-white/60">
            {hoveredBar3 !== null
              ? dayLabels3[hoveredBar3]
              : pick("Aujourd'hui", "Today", "Hoy", "Heute")}
          </span>
          <span className="text-[10px] font-mono text-white/40">
            {pick("3 jours", "3 days", "3 días", "3 Tage")}
          </span>
        </div>

        <div className="flex items-end justify-between gap-2">
          <div className="min-w-0">
            <div className="text-2xl font-bold tracking-tight text-white tabular-nums">
              <AnimatedCount
                value={hoveredBar3 !== null ? last3[hoveredBar3] : todayMins}
                format={(n) => formatMinutesShort(Math.round(n))}
              />
            </div>
            <div className="mt-1.5 flex items-center gap-1.5 h-4">
              {hoveredBar3 !== null ? (
                <span className="text-[10px] text-white/75 font-medium truncate">
                  {dayLabels3[hoveredBar3]} ·{" "}
                  <span className="font-mono text-white">
                    {formatMinutesShort(last3[hoveredBar3])}
                  </span>
                </span>
              ) : (
                <>
                  <DeltaBadge pct={todayDelta} />
                  <span className="text-[10px] text-white/40">
                    {pick("vs moy. 7j", "vs 7d avg", "vs prom. 7d", "vs 7T-Ø")}
                  </span>
                </>
              )}
            </div>
          </div>

          <div
            className="flex items-end gap-1 h-11 shrink-0 pb-0.5"
            onMouseLeave={() => setHoveredBar3(null)}
          >
            {last3.map((v, idx) => {
              const hPct = Math.max(24, Math.round((v / max3) * 100));
              const isHighlighted =
                hoveredBar3 !== null ? hoveredBar3 === idx : idx === 2;
              return (
                <button
                  key={idx}
                  type="button"
                  onMouseEnter={() => setHoveredBar3(idx)}
                  aria-label={`${dayLabels3[idx]} : ${formatMinutesShort(v)}`}
                  className="px-0.5 h-full flex items-end cursor-pointer focus:outline-none"
                >
                  <div
                    className={`w-2.5 h-full rounded-full bg-white/[0.08] flex items-end overflow-hidden transition-transform duration-150 ${
                      hoveredBar3 === idx ? "scale-110" : ""
                    }`}
                  >
                    <motion.div
                      initial={{ height: 0 }}
                      animate={{ height: `${hPct}%` }}
                      transition={{
                        duration: 0.5,
                        ease: EXPO,
                        delay: idx * 0.05,
                      }}
                      className="w-full rounded-full transition-colors duration-150"
                      style={{
                        background: isHighlighted
                          ? colors[0]
                          : "rgba(255,255,255,0.24)",
                      }}
                    />
                  </div>
                </button>
              );
            })}
          </div>
        </div>
      </div>

      {/* Card 2: 7 derniers jours (Frosted glass + interactive SVG sparkline) */}
      <div className="rounded-2xl bg-white/[0.05] hover:bg-white/[0.07] backdrop-blur-xl border border-white/[0.08] p-4 flex flex-col justify-between gap-3 transition-colors">
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-medium text-white/60">
            {pick(
              "7 derniers jours",
              "Last 7 days",
              "Últimos 7 días",
              "Letzte 7 Tage"
            )}
          </span>
          <span className="text-[10px] font-mono text-white/40">
            {hoveredDay7 !== null
              ? days7Meta[hoveredDay7]?.short
              : `${weekSessions} ${pick("sess.", "sess.", "ses.", "Sitz.")}`}
          </span>
        </div>

        <div className="flex items-end justify-between gap-2">
          <div className="min-w-0">
            <div className="text-2xl font-bold tracking-tight text-white tabular-nums">
              <AnimatedCount
                value={
                  hoveredDay7 !== null ? series7[hoveredDay7] : weekMins
                }
                format={(n) => formatMinutesShort(Math.round(n))}
              />
            </div>
            <div className="mt-1.5 flex items-center gap-1.5 h-4">
              {hoveredDay7 !== null ? (
                <span className="text-[10px] text-white/80 font-medium truncate">
                  {days7Meta[hoveredDay7]?.isToday
                    ? pick("Aujourd'hui", "Today", "Hoy", "Heute")
                    : days7Meta[hoveredDay7]?.short}{" "}
                  ·{" "}
                  <span className="font-mono text-white">
                    {formatMinutesShort(series7[hoveredDay7])}
                  </span>
                </span>
              ) : (
                <>
                  <DeltaBadge pct={weekDelta} />
                  <span className="text-[10px] text-white/40">
                    {pick("vs 7j préc.", "vs prev 7d", "vs 7d ant.", "vs Vorwoche")}
                  </span>
                </>
              )}
            </div>
          </div>

          <svg
            width={spark.W}
            height={spark.H}
            viewBox={`0 0 ${spark.W} ${spark.H}`}
            className="shrink-0 overflow-visible cursor-crosshair"
            onMouseLeave={() => setHoveredDay7(null)}
          >
            <defs>
              <linearGradient id={`spk-${uid}`} x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor={colors[0]} stopOpacity="0.32" />
                <stop offset="100%" stopColor={colors[0]} stopOpacity="0" />
              </linearGradient>
            </defs>
            <path d={spark.areaD} fill={`url(#spk-${uid})`} />
            <motion.path
              d={spark.lineD}
              fill="none"
              stroke={colors[0]}
              strokeWidth="2"
              strokeLinecap="round"
              strokeLinejoin="round"
              pathLength={100}
              strokeDasharray="100"
              initial={{ strokeDashoffset: 100 }}
              animate={{ strokeDashoffset: 0 }}
              transition={{ duration: 0.85, ease: EXPO }}
            />
            {hoveredDay7 !== null && (
              <line
                x1={activeSparkPt.x}
                y1={4}
                x2={activeSparkPt.x}
                y2={spark.H}
                stroke="rgba(255,255,255,0.28)"
                strokeWidth="1"
                strokeDasharray="2 2"
              />
            )}
            <circle
              cx={activeSparkPt.x}
              cy={activeSparkPt.y}
              r={hoveredDay7 !== null ? 3.8 : 3}
              fill="#18181b"
              stroke={colors[0]}
              strokeWidth="2"
              className="transition-all duration-150"
            />
            {/* 7 invisible hover columns for effortless scrubbing */}
            {spark.pts.map((_, idx) => {
              const colW = spark.W / 7;
              return (
                <rect
                  key={idx}
                  x={idx * colW}
                  y={0}
                  width={colW}
                  height={spark.H}
                  fill="transparent"
                  onMouseEnter={() => setHoveredDay7(idx)}
                />
              );
            })}
          </svg>
        </div>
      </div>

      {/* Card 3: 30 derniers jours (Frosted glass + interactive circular ring gauge) */}
      <div className="rounded-2xl bg-white/[0.05] hover:bg-white/[0.07] backdrop-blur-xl border border-white/[0.08] p-4 flex flex-col justify-between gap-3 transition-colors">
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-medium text-white/60">
            {pick(
              "30 derniers jours",
              "Last 30 days",
              "Últimos 30 días",
              "Letzte 30 Tage"
            )}
          </span>
          <span className="text-[10px] font-mono text-white/40">
            {activeDays30}/30 {pick("j", "d", "d", "T")}
          </span>
        </div>

        <div className="flex items-end justify-between gap-2">
          <div className="min-w-0">
            <div className="text-2xl font-bold tracking-tight text-white tabular-nums">
              <AnimatedCount
                value={monthMins}
                format={(n) => formatMinutesShort(Math.round(n))}
              />
            </div>
            <div className="mt-1.5 text-[10px] text-white/45 h-4 flex items-center truncate">
              {hoveredRing30 ? (
                <span className="text-white/80 font-medium">
                  {activeDays30} {pick("j actifs", "active d", "d activos", "aktive T")} ·{" "}
                  <span className="font-mono text-white">
                    ~{formatMinutesShort(avgActiveDay30)}
                  </span>
                  /{pick("j", "d", "d", "T")}
                </span>
              ) : (
                <span>
                  {pick("Moy.", "Avg", "Prom.", "Ø")}{" "}
                  <span className="text-white/80 font-mono">
                    {formatMinutesShort(avgSessionMins30)}
                  </span>{" "}
                  / {pick("session", "session", "sesión", "Sitzung")}
                </span>
              )}
            </div>
          </div>

          <div
            className={`relative w-12 h-12 shrink-0 cursor-pointer transition-transform duration-200 ${
              hoveredRing30 ? "scale-105" : ""
            }`}
            onMouseEnter={() => setHoveredRing30(true)}
            onMouseLeave={() => setHoveredRing30(false)}
          >
            <svg viewBox="0 0 48 48" className="w-full h-full -rotate-90">
              <circle
                cx="24"
                cy="24"
                r="19"
                fill="none"
                stroke="rgba(255,255,255,0.1)"
                strokeWidth="4.5"
              />
              <motion.circle
                cx="24"
                cy="24"
                r="19"
                fill="none"
                stroke={colors[0]}
                strokeWidth={hoveredRing30 ? 5.2 : 4.5}
                strokeLinecap="round"
                pathLength={100}
                strokeDasharray="100"
                initial={{ strokeDashoffset: 100 }}
                animate={{ strokeDashoffset: 100 - Math.max(4, activePct30) }}
                transition={{ duration: 0.9, ease: EXPO }}
              />
            </svg>
            <span className="absolute inset-0 flex items-center justify-center text-[10px] font-mono font-bold text-white tabular-nums">
              {activePct30}%
            </span>
          </div>
        </div>
      </div>

      {/* Card 4: Temps de jeu total (Frosted glass + interactive 8-bar top games equalizer) */}
      <div className="rounded-2xl bg-white/[0.05] hover:bg-white/[0.07] backdrop-blur-xl border border-white/[0.08] p-4 flex flex-col justify-between gap-3 transition-colors">
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-medium text-white/60">
            {pick(
              "Temps de jeu suivi",
              "Tracked playtime",
              "Tiempo de juego registrado",
              "Erfasste Spielzeit"
            )}
          </span>
          <span className="text-[10px] font-mono text-white/40">
            {pick(
              `${formatSize(totalStorageBytes)} · local`,
              `${formatSize(totalStorageBytes)} · local`,
              `${formatSize(totalStorageBytes)} · local`,
              `${formatSize(totalStorageBytes)} · lokal`
            )}
          </span>
        </div>

        <div className="flex items-end justify-between gap-2">
          <div className="min-w-0 flex-1">
            <div className="text-2xl font-bold tracking-tight text-white tabular-nums">
              <AnimatedCount
                value={
                  hoveredTopGame !== null
                    ? top8Games[hoveredTopGame]?.minutes ?? 0
                    : totalPlaytimeMins
                }
                format={(n) => formatPlaytime(Math.round(n))}
              />
            </div>
            <div className="mt-1.5 text-[10px] text-white/45 h-4 flex items-center truncate">
              {hoveredTopGame !== null ? (
                <span className="text-white/85 font-medium truncate">
                  #{hoveredTopGame + 1} · {top8Games[hoveredTopGame]?.name}
                </span>
              ) : (
                <span>{platformSummary}</span>
              )}
            </div>
          </div>

          <div
            className="flex items-end gap-[2px] h-10 shrink-0 pb-0.5"
            onMouseLeave={() => setHoveredTopGame(null)}
          >
            {top8Games.map((item, idx) => {
              const pct = Math.max(18, Math.round((item.minutes / maxTop8) * 100));
              const isHighlighted =
                hoveredTopGame !== null ? hoveredTopGame === idx : idx < 2;
              return (
                <button
                  key={idx}
                  type="button"
                  onMouseEnter={() => setHoveredTopGame(idx)}
                  aria-label={`${item.name} : ${formatPlaytime(item.minutes)}`}
                  className="px-[1px] h-full flex items-end cursor-pointer focus:outline-none"
                >
                  <div
                    className={`w-1.5 h-full rounded-full bg-white/[0.07] flex items-end overflow-hidden transition-transform duration-150 ${
                      hoveredTopGame === idx ? "scale-125" : ""
                    }`}
                  >
                    <motion.div
                      initial={{ height: 0 }}
                      animate={{ height: `${pct}%` }}
                      transition={{
                        duration: 0.55,
                        ease: EXPO,
                        delay: idx * 0.03,
                      }}
                      className="w-full rounded-full transition-colors duration-150"
                      style={{
                        background: isHighlighted
                          ? colors[0]
                          : hoveredTopGame !== null
                            ? "rgba(255,255,255,0.16)"
                            : "rgba(255,255,255,0.28)",
                      }}
                    />
                  </div>
                </button>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}


/* -------------------------------------------------------------------------
   0B. 180° Semi-Circular Tick-Mark Activity Performance Gauge (Frosted Glass)
   ------------------------------------------------------------------------- */
export function ActivityPerformanceGauge({
  games,
  dailyTotals,
  gameDailyMinutes,
  palette,
  onSeeDetails,
}: {
  games: Game[];
  dailyTotals: Record<string, number>;
  gameDailyMinutes: Record<string, Record<string, number>>;
  palette: AccentPalette;
  onSeeDetails?: () => void;
}) {
  const { pick } = useI18n();
  const uid = useId().replace(/:/g, "");
  const colors = PALETTE_HEX[palette];

  const [focusMetric, setFocusMetric] = useState<"all" | "regularity" | "volume">(
    "all"
  );
  const [hoveredTick, setHoveredTick] = useState<number | null>(null);

  useEffect(() => {
    setHoveredTick(null);
  }, [dailyTotals, gameDailyMinutes]);

  const stats = useMemo(() => {
    const last7 = getDailySeries(dailyTotals, 7);
    const weekMins = last7.reduce((s, v) => s + v, 0);
    const prevWeekMins = sumDaysRange(dailyTotals, 13, 7);
    const activeDays7 = last7.filter((v) => v > 0).length;

    const regularityPts = Math.min(50, Math.round((activeDays7 / 7) * 50));
    const volumePts = Math.min(50, Math.round(Math.min(1, weekMins / 840) * 50));
    const score = Math.min(100, regularityPts + volumePts);

    const prevActiveDays = (() => {
      const s14 = getDailySeries(dailyTotals, 14).slice(0, 7);
      return s14.filter((v) => v > 0).length;
    })();
    const prevScore = Math.min(
      100,
      Math.round((prevActiveDays / 7) * 50 + Math.min(1, prevWeekMins / 840) * 50)
    );
    const deltaPts = score - prevScore;

    // Top game in last 7 days
    let topGameName = "";
    let topGameMins = 0;
    for (const g of games) {
      const m = sumDaysInWindow(gameDailyMinutes?.[g.id], 7);
      if (m > topGameMins) {
        topGameMins = m;
        topGameName = g.name;
      }
    }
    const topPct = weekMins > 0 ? Math.round((topGameMins / weekMins) * 100) : 0;

    return {
      score,
      regularityPts,
      volumePts,
      deltaPts,
      weekMins,
      activeDays7,
      topGameName,
      topPct,
    };
  }, [games, dailyTotals, gameDailyMinutes]);

  const ratio =
    focusMetric === "regularity"
      ? stats.regularityPts / 50
      : focusMetric === "volume"
        ? stats.volumePts / 50
        : stats.score / 100;

  const displayScore =
    focusMetric === "regularity"
      ? stats.regularityPts
      : focusMetric === "volume"
        ? stats.volumePts
        : stats.score;

  const scoreCap = focusMetric === "all" ? 100 : 50;

  // SVG 180-degree arc math (center 140, 138, radius 86)
  const cx = 140;
  const cy = 138;
  const r = 86;
  const arcLen = Math.PI * r;
  const filledLen = Math.max(0.03, ratio) * arcLen;

  // Angle from left (PI) to right (0)
  const theta = Math.PI * (1 - ratio);
  const knobX = cx + r * Math.cos(theta);
  const knobY = cy - r * Math.sin(theta);

  // 31 radial tick marks along outer perimeter with interactive hover target
  const ticks = useMemo(() => {
    const arr = [];
    const totalTicks = 31;
    for (let i = 0; i < totalTicks; i += 1) {
      const pct = i / (totalTicks - 1);
      const t = Math.PI * (1 - pct);
      const innerR = i % 5 === 0 ? 104 : 108;
      const outerR = i % 5 === 0 ? 117 : 114;
      const x1 = cx + innerR * Math.cos(t);
      const y1 = cy - innerR * Math.sin(t);
      const x2 = cx + outerR * Math.cos(t);
      const y2 = cy - outerR * Math.sin(t);
      const active = pct <= ratio + 0.005;
      arr.push({ x1, y1, x2, y2, active, major: i % 5 === 0, pct });
    }
    return arr;
  }, [ratio]);

  const headline =
    focusMetric === "regularity"
      ? pick(
          `Régularité · ${stats.activeDays7}/7 jours actifs`,
          `Consistency · ${stats.activeDays7}/7 active days`,
          `Regularidad · ${stats.activeDays7}/7 días activos`,
          `Regelmäßigkeit · ${stats.activeDays7}/7 aktive Tage`
        )
      : focusMetric === "volume"
        ? pick(
            `Volume hebdomadaire · ${formatMinutesShort(stats.weekMins)}`,
            `Weekly volume · ${formatMinutesShort(stats.weekMins)}`,
            `Volumen semanal · ${formatMinutesShort(stats.weekMins)}`,
            `Wochenvolumen · ${formatMinutesShort(stats.weekMins)}`
          )
        : stats.score >= 75
          ? pick("Rythme intense", "Intense pace", "Ritmo intenso", "Intensives Tempo")
          : stats.score >= 45
            ? pick("Bonne régularité", "Steady pace", "Buena regularidad", "Gute Regelmäßigkeit")
            : stats.score > 0
              ? pick("Semaine modérée", "Moderate week", "Semana moderada", "Moderate Woche")
              : pick(
                  "En attente de sessions",
                  "Waiting for sessions",
                  "Esperando sesiones",
                  "Warte auf Sitzungen"
                );

  const detailCopy =
    focusMetric === "regularity"
      ? pick(
          `Vous avez joué ${stats.activeDays7} jour${stats.activeDays7 > 1 ? "s" : ""} sur les 7 derniers jours (${stats.regularityPts} points sur 50 possibles).`,
          `You played on ${stats.activeDays7} of the last 7 days (${stats.regularityPts} out of 50 points).`,
          `Jugaste ${stats.activeDays7} día${stats.activeDays7 > 1 ? "s" : ""} en los últimos 7 días (${stats.regularityPts} de 50 puntos).`,
          `Du hast an ${stats.activeDays7} der letzten 7 Tage gespielt (${stats.regularityPts} von 50 Punkten).`
        )
      : focusMetric === "volume"
        ? pick(
            `Cumul de ${formatMinutesShort(stats.weekMins)} cette semaine par rapport à un palier de 14h (${stats.volumePts} points sur 50).`,
            `Total of ${formatMinutesShort(stats.weekMins)} this week toward a 14h target (${stats.volumePts} of 50 points).`,
            `Total de ${formatMinutesShort(stats.weekMins)} esta semana frente a un objetivo de 14h (${stats.volumePts} de 50 puntos).`,
            `Insgesamt ${formatMinutesShort(stats.weekMins)} diese Woche gegenüber einem 14h-Ziel (${stats.volumePts} von 50 Punkten).`
          )
        : stats.weekMins > 0 && stats.topGameName
          ? pick(
              `${stats.topGameName} représente ${stats.topPct}% de votre temps sur 7 jours (${formatMinutesShort(stats.weekMins)} sur ${stats.activeDays7} j. actifs).`,
              `${stats.topGameName} accounts for ${stats.topPct}% of your 7-day playtime (${formatMinutesShort(stats.weekMins)} across ${stats.activeDays7} active days).`,
              `${stats.topGameName} representa el ${stats.topPct}% de tu tiempo en 7 días (${formatMinutesShort(stats.weekMins)} en ${stats.activeDays7} días activos).`,
              `${stats.topGameName} macht ${stats.topPct}% deiner 7-Tage-Spielzeit aus (${formatMinutesShort(stats.weekMins)} an ${stats.activeDays7} aktiven Tagen).`
            )
          : pick(
              "Lancez un jeu Steam, Epic ou local pour enregistrer vos statistiques en direct.",
              "Launch a Steam, Epic or local game to record your live stats.",
              "Inicia un juego de Steam, Epic o local para registrar tus estadísticas en vivo.",
              "Starte ein Steam-, Epic- oder lokales Spiel, um Live-Statistiken aufzuzeichnen."
            );

  return (
    <div className="rounded-2xl bg-white/[0.05] hover:bg-white/[0.06] backdrop-blur-xl border border-white/[0.08] px-6 py-5 flex flex-col md:flex-row items-center justify-between gap-6 transition-colors">
      <div className="flex flex-col items-center md:items-start">
        <div className="text-xs font-medium text-white/60 mb-1">
          {pick(
            "Indice d'activité hebdomadaire",
            "Weekly activity index",
            "Índice de actividad semanal",
            "Wöchentlicher Aktivitätsindex"
          )}
        </div>

        <div className="relative w-[280px] h-[160px]">
          <svg
            viewBox="0 0 280 160"
            className="w-full h-full overflow-visible"
            role="img"
            aria-label={pick(
              `Indice d'activité : ${displayScore} sur ${scoreCap}`,
              `Activity index: ${displayScore} out of ${scoreCap}`,
              `Índice de actividad: ${displayScore} de ${scoreCap}`,
              `Aktivitätsindex: ${displayScore} von ${scoreCap}`
            )}
            onMouseLeave={() => setHoveredTick(null)}
          >
            <defs>
              <linearGradient id={`gauge-${uid}`} x1="0%" y1="0%" x2="100%" y2="0%">
                <stop offset="0%" stopColor={colors[2]} />
                <stop offset="100%" stopColor={colors[0]} />
              </linearGradient>
            </defs>

            {/* Radial outer tick marks */}
            {ticks.map((tk, i) => {
              const isTickHot = hoveredTick === i;
              return (
                <g
                  key={i}
                  onMouseEnter={() => setHoveredTick(i)}
                  className="cursor-pointer"
                >
                  <line
                    x1={tk.x1}
                    y1={tk.y1}
                    x2={tk.x2}
                    y2={tk.y2}
                    stroke="transparent"
                    strokeWidth={8}
                  />
                  <line
                    x1={tk.x1}
                    y1={tk.y1}
                    x2={tk.x2}
                    y2={tk.y2}
                    stroke={
                      isTickHot
                        ? "#ffffff"
                        : tk.active
                          ? "rgba(255,255,255,0.68)"
                          : "rgba(255,255,255,0.16)"
                    }
                    strokeWidth={isTickHot ? 2.4 : tk.major ? 1.6 : 1.1}
                    strokeLinecap="round"
                    className="transition-all duration-150"
                  />
                </g>
              );
            })}

            {/* Background dark semicircular arc */}
            <path
              d={`M ${cx - r} ${cy} A ${r} ${r} 0 0 1 ${cx + r} ${cy}`}
              fill="none"
              stroke="rgba(255,255,255,0.1)"
              strokeWidth={18}
              strokeLinecap="round"
            />

            {/* Animated active gradient arc */}
            <motion.path
              d={`M ${cx - r} ${cy} A ${r} ${r} 0 0 1 ${cx + r} ${cy}`}
              fill="none"
              stroke={`url(#gauge-${uid})`}
              strokeWidth={18}
              strokeLinecap="round"
              strokeDasharray={`${arcLen} ${arcLen}`}
              initial={{ strokeDashoffset: arcLen }}
              animate={{ strokeDashoffset: arcLen - filledLen }}
              transition={{ duration: 0.7, ease: EXPO }}
            />

            {/* Ring knob indicator */}
            <motion.circle
              cx={knobX}
              cy={knobY}
              r={8.5}
              fill="#18181b"
              stroke="#ffffff"
              strokeWidth={3.5}
              animate={{ cx: knobX, cy: knobY }}
              transition={{ duration: 0.55, ease: EXPO }}
            />
          </svg>

          {/* Centered Score & Delta */}
          <div className="pointer-events-none absolute inset-x-0 bottom-2 flex flex-col items-center">
            <div className="flex items-center gap-2">
              <span className="text-3xl font-bold tracking-tight text-white tabular-nums">
                {hoveredTick !== null
                  ? Math.round(ticks[hoveredTick].pct * scoreCap)
                  : displayScore}
              </span>
              {hoveredTick === null &&
                focusMetric === "all" &&
                stats.deltaPts !== 0 && (
                  <span
                    className={`px-2 py-0.5 rounded-full text-[10px] font-semibold tabular-nums ${
                      stats.deltaPts > 0
                        ? "bg-emerald-500/15 text-emerald-300"
                        : "bg-rose-500/15 text-rose-300"
                    }`}
                  >
                    {stats.deltaPts > 0
                      ? `↑ +${stats.deltaPts}`
                      : `↓ ${stats.deltaPts}`}
                  </span>
                )}
            </div>
            <span className="text-[11px] text-white/45 mt-0.5">
              {hoveredTick !== null
                ? `${pick("Palier", "Level", "Nivel", "Stufe")} · ${Math.round(ticks[hoveredTick].pct * 100)}%`
                : pick(
                    `sur ${scoreCap} points`,
                    `out of ${scoreCap} points`,
                    `de ${scoreCap} puntos`,
                    `von ${scoreCap} Punkten`
                  )}
            </span>
          </div>
        </div>
      </div>

      {/* Right Insight Column + Interactive Breakdown Pills */}
      <div className="flex-1 min-w-0 flex flex-col items-center md:items-start text-center md:text-left gap-2.5">
        <h3 className="text-base font-semibold text-white">{headline}</h3>
        <p className="text-xs text-white/65 leading-relaxed max-w-md">
          {detailCopy}
        </p>

        <div className="flex flex-wrap items-center justify-center md:justify-start gap-2 pt-0.5">
          <button
            type="button"
            onMouseEnter={() => setFocusMetric("regularity")}
            onMouseLeave={() => setFocusMetric("all")}
            onClick={() =>
              setFocusMetric((prev) =>
                prev === "regularity" ? "all" : "regularity"
              )
            }
            className={`px-3 py-1 rounded-full text-[11px] font-medium border transition ${
              focusMetric === "regularity"
                ? "bg-white text-zinc-950 border-white"
                : "bg-white/[0.06] hover:bg-white/[0.12] text-white/80 border-white/10"
            }`}
          >
            {pick("Régularité", "Consistency", "Regularidad", "Regelmäßigkeit")} ·{" "}
            {stats.regularityPts}/50
          </button>

          <button
            type="button"
            onMouseEnter={() => setFocusMetric("volume")}
            onMouseLeave={() => setFocusMetric("all")}
            onClick={() =>
              setFocusMetric((prev) => (prev === "volume" ? "all" : "volume"))
            }
            className={`px-3 py-1 rounded-full text-[11px] font-medium border transition ${
              focusMetric === "volume"
                ? "bg-white text-zinc-950 border-white"
                : "bg-white/[0.06] hover:bg-white/[0.12] text-white/80 border-white/10"
            }`}
          >
            {pick("Volume", "Volume", "Volumen", "Volumen")} · {stats.volumePts}/50
          </button>

          {onSeeDetails && (
            <button
              type="button"
              onClick={onSeeDetails}
              className="px-2 py-1 text-xs font-semibold text-white/80 hover:text-white underline underline-offset-4 decoration-white/30 hover:decoration-white transition"
            >
              {pick(
                "Voir le détail par jeu →",
                "View breakdown by game →",
                "Ver detalle por juego →",
                "Details nach Spiel ansehen →"
              )}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}


/* -------------------------------------------------------------------------
   1. Streamlined Single-Period Interactive Per-Game Chart
   ------------------------------------------------------------------------- */
type PlayPeriod = "day" | "week" | "month" | "year" | "total";

export function PerGameInteractiveChart({
  games,
  gameDailyMinutes,
  gameLifetimeMinutes,
  palette,
}: {
  games: Game[];
  gameDailyMinutes: Record<string, Record<string, number>>;
  gameLifetimeMinutes: Record<string, number>;
  palette: AccentPalette;
}) {
  const { pick } = useI18n();
  const patternId = useId().replace(/:/g, "");
  const [period, setPeriod] = useState<PlayPeriod>("total");
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);
  const [pinnedIdx, setPinnedIdx] = useState<number>(0);

  const colors = PALETTE_HEX[palette];

  const rows = useMemo(() => {
    return games
      .map((g) => {
        const daily = gameDailyMinutes?.[g.id];
        const activeValue =
          period === "day"
            ? sumDaysInWindow(daily, 1)
            : period === "week"
              ? sumDaysInWindow(daily, 7)
              : period === "month"
                ? sumDaysInWindow(daily, 30)
                : period === "year"
                  ? sumDaysInCurrentYear(daily)
                  : (gameLifetimeMinutes?.[g.id] ?? 0);
        return { game: g, activeValue };
      })
      .filter((r) => r.activeValue > 0)
      // Non-total periods must not use lifetime (Steam) data even as a tie-breaker.
      .sort((a, b) => b.activeValue - a.activeValue || a.game.name.localeCompare(b.game.name));
  }, [games, gameDailyMinutes, gameLifetimeMinutes, period]);

  const topChartRows = useMemo(() => rows.slice(0, 8), [rows]);

  useEffect(() => {
    setPinnedIdx(0);
    setHoveredIdx(null);
  }, [period, gameDailyMinutes]);

  const activeIdx =
    hoveredIdx !== null && hoveredIdx < topChartRows.length
      ? hoveredIdx
      : Math.min(pinnedIdx, Math.max(0, topChartRows.length - 1));
  const activeRow = topChartRows[activeIdx] ?? null;

  const periodTotal = useMemo(
    () => rows.reduce((s, r) => s + r.activeValue, 0),
    [rows]
  );
  const maxVal = Math.max(1, topChartRows[0]?.activeValue ?? 1);

  const formatPeriodValue = (mins: number) =>
    period === "total" ? formatPlaytime(mins) : formatMinutesShort(mins);

  const activePct =
    activeRow && periodTotal > 0
      ? Math.max(1, Math.round((activeRow.activeValue / periodTotal) * 100))
      : 0;

  const periodLabels: Record<PlayPeriod, string> = {
    day: pick("Aujourd'hui", "Today", "Hoy", "Heute"),
    week: pick("7 derniers jours", "Last 7 days", "Últimos 7 días", "Letzte 7 Tage"),
    month: pick("30 derniers jours", "Last 30 days", "Últimos 30 días", "Letzte 30 Tage"),
    year: pick("Année en cours", "Current year", "Año actual", "Aktuelles Jahr"),
    total: pick("Total cumulé", "All-time total", "Total acumulado", "Gesamtzeit"),
  };

  const periods: { id: PlayPeriod; label: string }[] = [
    { id: "day", label: pick("Jour", "Day", "Día", "Tag") },
    { id: "week", label: pick("Semaine", "Week", "Semana", "Woche") },
    { id: "month", label: pick("Mois", "Month", "Mes", "Monat") },
    { id: "year", label: pick("Année", "Year", "Año", "Jahr") },
    { id: "total", label: pick("Total", "Total", "Total", "Gesamt") },
  ];
  const periodIdx = periods.findIndex((p) => p.id === period);

  return (
    <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
      {/* Header + smooth sliding period selector */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h3 className="text-base font-semibold text-white tracking-tight">
            {pick(
              "Temps de jeu par jeu",
              "Playtime by game",
              "Tiempo de juego por juego",
              "Spielzeit nach Spiel"
            )}
          </h3>
          <p className="text-xs text-white/50 mt-0.5">
            {periodLabels[period]} ·{" "}
            <span className="text-white font-semibold tabular-nums">
              {formatPeriodValue(periodTotal)}
            </span>
          </p>
          <p className="mt-1 text-[10px] text-white/35">
            {period === "total"
              ? pick(
                  "Total : compteur cumulatif local Steam pour chaque PC.",
                  "Total: local Steam lifetime counter for each PC.",
                  "Total: contador acumulado local de Steam para cada PC.",
                  "Gesamt: lokaler Steam-Gesamtzähler pro PC."
                )
              : pick(
                  "Périodes : sessions enregistrées par Game Launcher uniquement.",
                  "Periods: sessions recorded by Game Launcher only.",
                  "Períodos: solo sesiones registradas por Game Launcher.",
                  "Zeiträume: nur von Game Launcher erfasste Sitzungen."
                )}
          </p>
        </div>

        <div className="relative inline-grid auto-cols-fr grid-flow-col rounded-full bg-white/[0.07] p-[3px]">
          <span
            aria-hidden="true"
            className="pointer-events-none absolute inset-y-[3px] left-[3px]"
            style={{ width: `calc((100% - 6px) / ${periods.length})` }}
          >
            <motion.span
              className="block h-full rounded-full bg-white shadow-sm"
              initial={false}
              animate={{ x: `${periodIdx * 100}%` }}
              transition={{ duration: 0.38, ease: EXPO }}
            />
          </span>
          {periods.map((p) => {
            const on = period === p.id;
            return (
              <button
                key={p.id}
                type="button"
                onClick={() => setPeriod(p.id)}
                className={`relative z-[1] px-4 h-7 rounded-full text-xs font-semibold transition-colors ${
                  on ? "text-zinc-950" : "text-white/65 hover:text-white"
                }`}
              >
                {p.label}
              </button>
            );
          })}
        </div>
      </div>

      {topChartRows.length === 0 ? (
        <div className="py-10 text-center text-xs text-white/45">
          {pick(
            "Aucune session enregistrée sur cette période (l'historique Steam et les sessions en direct s'affichent automatiquement ici).",
            "No sessions recorded in this period (Steam history and live sessions appear automatically here).",
            "No hay sesiones registradas en este período (el historial de Steam y las sesiones en vivo aparecen aquí automáticamente).",
            "Keine Sitzungen in diesem Zeitraum aufgezeichnet (Steam-Verlauf und Live-Sitzungen erscheinen automatisch hier)."
          )}
        </div>
      ) : (
        <>
          {/* Compact instant-update inline focus indicator (zero clutter, zero flicker) */}
          {activeRow && (
            <div className="h-11 px-3 rounded-xl bg-white/[0.04] flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 min-w-0">
                <GameThumb
                  game={activeRow.game}
                  className="w-7 h-7 rounded-lg"
                />
                <span className="text-xs font-semibold text-white truncate">
                  {activeRow.game.name}
                </span>
              </div>

              <div className="flex items-center gap-2 text-xs font-mono tabular-nums shrink-0">
                <span className="font-semibold text-white">
                  {formatPeriodValue(activeRow.activeValue)}
                </span>
                <span className="text-white/45">· {activePct}%</span>
              </div>
            </div>
          )}

          {/* Unified Zero-Flicker Bar + Icon Columns */}
          <div className="relative pt-2 pb-1">
            <svg width="0" height="0" className="absolute">
              <defs>
                <pattern
                  id={patternId}
                  width="6"
                  height="6"
                  patternTransform="rotate(45 0 0)"
                  patternUnits="userSpaceOnUse"
                >
                  <line
                    x1="0"
                    y1="0"
                    x2="0"
                    y2="6"
                    stroke="rgba(255,255,255,0.22)"
                    strokeWidth="2"
                  />
                </pattern>
              </defs>
            </svg>

            <div
              onMouseLeave={() => setHoveredIdx(null)}
              className="grid items-end"
              style={{
                gridTemplateColumns: `repeat(${topChartRows.length}, minmax(0, 1fr))`,
              }}
            >
              {topChartRows.map((r, idx) => {
                const barPct = Math.max(
                  10,
                  Math.round((r.activeValue / maxVal) * 100)
                );
                const isActive = idx === activeIdx;

                return (
                  <button
                    key={r.game.id}
                    type="button"
                    title={r.game.name}
                    onMouseEnter={() => setHoveredIdx(idx)}
                    onClick={() => setPinnedIdx(idx)}
                    className="px-1.5 flex flex-col items-center justify-end group focus:outline-none cursor-pointer"
                  >
                    {/* Crisp single value above bar */}
                    <span
                      className={`mb-2 text-[11px] font-mono tabular-nums whitespace-nowrap transition-colors duration-150 ${
                        isActive
                          ? "font-bold text-white"
                          : "font-medium text-white/40 group-hover:text-white/75"
                      }`}
                    >
                      {formatPeriodValue(r.activeValue)}
                    </span>

                    {/* Bar well + animated capsule */}
                    <div className="relative w-full max-w-[42px] h-40 rounded-full bg-white/[0.04] overflow-hidden flex items-end">
                      <motion.div
                        initial={false}
                        animate={{ height: `${barPct}%` }}
                        transition={{
                          duration: 0.45,
                          ease: EXPO,
                        }}
                        className="relative w-full rounded-full overflow-hidden"
                        style={{
                          background: isActive
                            ? `linear-gradient(180deg, ${colors[0]} 0%, ${colors[2]} 100%)`
                            : "rgba(255,255,255,0.06)",
                        }}
                      >
                        {!isActive && (
                          <svg className="w-full h-full">
                            <rect
                              width="100%"
                              height="100%"
                              fill={`url(#${patternId})`}
                            />
                          </svg>
                        )}
                      </motion.div>
                    </div>

                    {/* Unified Game Icon directly inside column hit-area */}
                    <div
                      className={`mt-3 transition-transform duration-200 rounded-xl ${
                        isActive
                          ? "scale-110 ring-2 ring-white"
                          : "opacity-65 group-hover:opacity-100"
                      }`}
                    >
                      <GameThumb
                        game={r.game}
                        className="w-9 h-9 rounded-xl"
                      />
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Minimal Scannable List: single period duration only */}
          <div
            onMouseLeave={() => setHoveredIdx(null)}
            className="flex flex-col gap-1.5 max-h-60 overflow-y-auto no-scrollbar"
          >
            {rows.slice(0, 15).map((r, i) => {
              const barPct = Math.max(3, (r.activeValue / maxVal) * 100);
              const isHighlighted = i < topChartRows.length && i === activeIdx;
              return (
                <button
                  key={r.game.id}
                  type="button"
                  onMouseEnter={() => {
                    if (i < topChartRows.length) setHoveredIdx(i);
                  }}
                  onClick={() => {
                    if (i < topChartRows.length) setPinnedIdx(i);
                  }}
                  className={`w-full text-left flex items-center gap-3 rounded-xl px-3 py-2 transition ${
                    isHighlighted
                      ? "bg-white/[0.08]"
                      : "bg-white/[0.03] hover:bg-white/[0.06]"
                  }`}
                >
                  <GameThumb game={r.game} className="w-7 h-7 rounded-lg" />

                  <div className="flex-1 min-w-0 flex flex-col gap-1">
                    <div className="flex items-center justify-between gap-2 text-xs">
                      <span className="text-white font-medium truncate">
                        {r.game.name}
                      </span>
                      <span className="text-[11px] font-mono font-semibold text-white tabular-nums shrink-0">
                        {formatPeriodValue(r.activeValue)}
                      </span>
                    </div>

                    <div className="h-[3px] w-full rounded-full bg-white/[0.06] overflow-hidden">
                      <motion.div
                        initial={false}
                        animate={{ width: `${barPct}%` }}
                        transition={{ duration: 0.42, ease: EXPO }}
                        className="h-full rounded-full"
                        style={{ background: colors[i % colors.length] }}
                      />
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        </>
      )}
    </div>
  );
}

/* -------------------------------------------------------------------------
   2. Corbel-inspired 4×7 Playtime by Hour & Weekday Heatmap (100% Real)
   ------------------------------------------------------------------------- */
const WEEKDAY_LABELS_BY_LANG = {
  fr: ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim"],
  en: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
  es: ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"],
  de: ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
  pl: ["Pon", "Wt", "Śr", "Czw", "Pt", "Sob", "Ndz"],
};
const DAYPART_LABELS_BY_LANG = {
  fr: ["00h – 08h", "08h – 12h", "12h – 18h", "18h – 00h"],
  en: ["00:00 – 08:00", "08:00 – 12:00", "12:00 – 18:00", "18:00 – 00:00"],
  es: ["00h – 08h", "08h – 12h", "12h – 18h", "18h – 00h"],
  de: ["00 – 08 Uhr", "08 – 12 Uhr", "12 – 18 Uhr", "18 – 00 Uhr"],
  pl: ["00:00 – 08:00", "08:00 – 12:00", "12:00 – 18:00", "18:00 – 00:00"],
};

export function PlaytimeByHourHeatmap({
  hourlyMatrix,
  palette,
}: {
  hourlyMatrix: number[][];
  palette: AccentPalette;
}) {
  const { pick, lang } = useI18n();
  const weekdayLabels = WEEKDAY_LABELS_BY_LANG[lang];
  const daypartLabels = DAYPART_LABELS_BY_LANG[lang];
  const heatColors = HEAT_PALETTES[palette];
  const [hovered, setHovered] = useState<{
    r: number;
    c: number;
    mins: number;
  } | null>(null);

  useEffect(() => {
    setHovered(null);
  }, [hourlyMatrix]);

  const maxVal = useMemo(() => {
    let m = 1;
    for (const row of hourlyMatrix) {
      for (const v of row) {
        if (v > m) m = v;
      }
    }
    return m;
  }, [hourlyMatrix]);

  const levelFor = (v: number) =>
    v <= 0 ? 0 : Math.min(4, Math.max(1, Math.ceil((v / maxVal) * 4)));

  return (
    <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col justify-between h-full">
      <div className="flex flex-wrap items-center justify-between gap-2 mb-4">
        <div>
          <h3 className="text-sm font-semibold text-white">
            {pick(
              "Habitudes de jeu par heure",
              "Playtime habits by hour",
              "Hábitos de juego por hora",
              "Spielgewohnheiten nach Uhrzeit"
            )}
          </h3>
          <p className="text-xs text-white/45 mt-0.5">
            {hovered
              ? `${formatMinutesShort(hovered.mins)} · ${weekdayLabels[hovered.c]}, ${daypartLabels[hovered.r]}`
              : pick(
                  "Basé sur vos sessions de jeu réelles",
                  "Based on your actual play sessions",
                  "Basado en tus sesiones de juego reales",
                  "Basierend auf deinen tatsächlichen Spielsitzungen"
                )}
          </p>
        </div>

        <div className="flex items-center gap-1 text-[10px] font-mono text-white/45">
          <span>0</span>
          {heatColors.map((bg, i) => (
            <span
              key={i}
              className="w-3 h-3 rounded-[3px]"
              style={{ background: bg }}
            />
          ))}
          <span>{formatMinutesShort(maxVal)}</span>
        </div>
      </div>

      <div
        className="grid grid-cols-[74px_repeat(7,minmax(0,1fr))] items-center gap-1.5 my-auto"
        onMouseLeave={() => setHovered(null)}
      >
        <span />
        {weekdayLabels.map((d) => (
          <span
            key={d}
            className="text-center text-[10px] font-mono text-white/45 pb-1"
          >
            {d}
          </span>
        ))}

        {daypartLabels.map((dp, r) => (
          <div key={dp} className="contents">
            <span className="text-[10px] font-mono text-white/45 whitespace-nowrap">
              {dp}
            </span>
            {weekdayLabels.map((_, c) => {
              const mins = hourlyMatrix[r]?.[c] ?? 0;
              const lvl = levelFor(mins);
              const isHot = hovered?.r === r && hovered?.c === c;
              return (
                <motion.button
                  key={`${r}-${c}`}
                  type="button"
                  onMouseEnter={() => setHovered({ r, c, mins })}
                  initial={{ scale: 0.7, opacity: 0 }}
                  animate={{ scale: 1, opacity: 1 }}
                  transition={{
                    duration: 0.45,
                    ease: BACK,
                    delay: (r * 7 + c) * 0.015,
                  }}
                  className={`h-8 rounded-lg transition-shadow focus:outline-none ${
                    isHot ? "ring-2 ring-white" : ""
                  }`}
                  style={{ background: heatColors[lvl] }}
                  aria-label={`${weekdayLabels[c]} ${dp}: ${formatMinutesShort(mins)}`}
                />
              );
            })}
          </div>
        ))}
      </div>
    </div>
  );
}


function getCoverAccentColor(urls: string[]): Promise<string | null> {
  return new Promise((resolve) => {
    const candidates = [...new Set(urls.filter(Boolean))];
    const sample = (index: number): void => {
      if (index >= candidates.length || typeof document === "undefined") { resolve(null); return; }
      const image = new Image();
      if (/^https?:/i.test(candidates[index])) image.crossOrigin = "anonymous";
      image.onload = () => {
        try {
          const canvas = document.createElement("canvas");
          canvas.width = 48;
          canvas.height = 48;
          const context = canvas.getContext("2d", { willReadFrequently: true });
          if (!context) { sample(index + 1); return; }
          context.drawImage(image, 0, 0, 48, 48);
          const pixels = context.getImageData(0, 0, 48, 48).data;
          const buckets = new Map<string, { count: number; r: number; g: number; b: number; saturation: number }>();
          for (let i = 0; i < pixels.length; i += 16) {
            if (pixels[i + 3] < 170) continue;
            const r = pixels[i], g = pixels[i + 1], b = pixels[i + 2];
            const max = Math.max(r, g, b), min = Math.min(r, g, b);
            const saturation = max === 0 ? 0 : (max - min) / max;
            if (max < 32 || saturation < 0.18) continue;
            const key = [Math.round(r / 24), Math.round(g / 24), Math.round(b / 24)].join("-");
            const bucket = buckets.get(key) ?? { count: 0, r: 0, g: 0, b: 0, saturation: 0 };
            bucket.count += 1;
            bucket.r += r; bucket.g += g; bucket.b += b; bucket.saturation += saturation;
            buckets.set(key, bucket);
          }
          const dominant = [...buckets.values()].sort((a, b) =>
            (b.count * (0.65 + b.saturation / b.count)) -
            (a.count * (0.65 + a.saturation / a.count))
          )[0];
          if (!dominant) { sample(index + 1); return; }
          let r = dominant.r / dominant.count;
          let g = dominant.g / dominant.count;
          let b = dominant.b / dominant.count;
          const max = Math.max(r, g, b);
          const lift = max < 150 ? 150 / Math.max(1, max) : 1;
          r = Math.min(255, Math.round(r * lift));
          g = Math.min(255, Math.round(g * lift));
          b = Math.min(255, Math.round(b * lift));
          resolve("rgb(" + r + ", " + g + ", " + b + ")");
        } catch {
          // A cover may be readable as an image but blocked from canvas sampling by CORS.
          sample(index + 1);
        }
      };
      image.onerror = () => sample(index + 1);
      image.src = candidates[index];
    };
    sample(0);
  });
}

/* -------------------------------------------------------------------------
   3. Storage Breakdown Donut with Real Game Icons
   ------------------------------------------------------------------------- */
export function StorageBreakdownDonut({
  games,
  palette,
  freeSpaceBytes = 0,
}: {
  games: Game[];
  palette: AccentPalette;
  freeSpaceBytes?: number;
}) {
  const { pick } = useI18n();
  const colors = PALETTE_HEX[palette];
  const [focusIdx, setFocusIdx] = useState<number>(-1);
  const [coverColors, setCoverColors] = useState<Record<string, string>>({});
  const [zoomGames, setZoomGames] = useState(false);

  const { parts, gamesBytes, totalBytes } = useMemo(() => {
    const total = games.reduce((sum, game) => sum + (game.size_on_disk || 0), 0);
    const sorted = [...games]
      .filter((game) => game.size_on_disk > 0)
      .sort((a, b) => b.size_on_disk - a.size_on_disk);

    const allGames: { label: string; value: number; game?: Game; isFreeSpace: boolean }[] = sorted.map((game) => ({
      label: game.name,
      value: game.size_on_disk,
      game,
      isFreeSpace: false,
    }));
    if (freeSpaceBytes > 0) {
      allGames.push({
        label: pick("Espace libre", "Free space", "Espacio libre", "Freier Speicher"),
        value: freeSpaceBytes,
        game: undefined,
        isFreeSpace: true,
      });
    }
    return {
      parts: allGames,
      gamesBytes: total,
      totalBytes: Math.max(1, total + freeSpaceBytes),
    };
  }, [games, freeSpaceBytes, pick]);

  useEffect(() => {
    let active = true;
    void Promise.all(parts.filter((part) => part.game).map(async (part) => {
      const game = part.game!;
      const urls = [game.cover_url, game.icon_url, game.hero_url]
        .map((url) => resolveImageSrc(url))
        .filter(Boolean);
      const color = await getCoverAccentColor(urls);
      return color ? [game.id, color] as const : null;
    })).then((entries) => {
      if (!active) return;
      setCoverColors((current) => {
        const next = { ...current };
        for (const entry of entries) if (entry) next[entry[0]] = entry[1];
        return next;
      });
    });
    return () => { active = false; };
  }, [parts]);

  const freeSegmentPct = zoomGames && freeSpaceBytes > 0 ? 0.5 : 0;
  const gameChartPct = zoomGames && freeSpaceBytes > 0 ? 100 - freeSegmentPct : 100;
  let acc = 0;
  const segs = parts.map((part) => {
    const len = part.isFreeSpace
      ? (zoomGames ? freeSegmentPct : (part.value / totalBytes) * 100)
      : zoomGames
        ? (gamesBytes > 0 ? (part.value / gamesBytes) * gameChartPct : 0)
        : (part.value / totalBytes) * 100;
    const item = { start: acc, len };
    acc += len;
    return item;
  });

  const activeIdx = focusIdx >= 0 ? focusIdx : 0;
  const activePart = parts[activeIdx];
  const activePct = activePart
    ? activePart.isFreeSpace && zoomGames
      ? 0.5
      : Math.round((activePart.value / (zoomGames && !activePart.isFreeSpace ? gamesBytes : totalBytes)) * 100)
    : 0;

  return (
    <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col justify-between h-full">
      <div className="mb-3 flex flex-wrap items-start justify-between gap-3">
        <div>
        <h3 className="text-sm font-semibold text-white">
          {pick(
            "Stockage installé sur cet ordinateur",
            "Storage installed on this computer",
            "Almacenamiento instalado en este equipo",
            "Auf diesem PC installierter Speicher"
          )}
        </h3>
        <p className="text-xs text-white/45 mt-0.5">
          {pick(
            `${formatSize(gamesBytes)} de jeux · ${formatSize(freeSpaceBytes)} libres`,
            `${formatSize(gamesBytes)} of games · ${formatSize(freeSpaceBytes)} free`,
            `${formatSize(gamesBytes)} de juegos · ${formatSize(freeSpaceBytes)} libres`,
            `${formatSize(gamesBytes)} Spiele · ${formatSize(freeSpaceBytes)} frei`
          )}
        </p>
        </div>
        {freeSpaceBytes > 0 && (
          <div
            role="group"
            aria-label={pick("Mode d'affichage du graphique", "Chart display mode")}
            className="relative inline-grid grid-cols-2 rounded-full bg-white/[0.06] p-[3px]"
          >
            <span aria-hidden="true" className="pointer-events-none absolute inset-y-[3px] left-[3px] w-[calc((100%-6px)/2)]">
              <motion.span
                className="block h-full rounded-full bg-white shadow-sm"
                initial={false}
                animate={{ x: zoomGames ? "100%" : "0%" }}
                transition={{ duration: 0.35, ease: BACK }}
              />
            </span>
            <button
              type="button"
              aria-pressed={!zoomGames}
              onClick={() => { setZoomGames(false); setFocusIdx(-1); }}
              className={`relative z-[1] rounded-full px-3 py-1.5 text-[11px] font-semibold whitespace-nowrap transition-colors ${!zoomGames ? "text-zinc-950" : "text-white/60 hover:text-white"}`}
            >
              {pick("Normal", "Normal")}
            </button>
            <button
              type="button"
              aria-pressed={zoomGames}
              onClick={() => { setZoomGames(true); setFocusIdx(-1); }}
              title={pick("Réduit visuellement l'espace libre à 0,5 % pour mieux voir les jeux.", "Visually reduces free space to 0.5% so game segments are easier to see.")}
              className={`relative z-[1] rounded-full px-3 py-1.5 text-[11px] font-semibold whitespace-nowrap transition-colors ${zoomGames ? "text-zinc-950" : "text-white/60 hover:text-white"}`}
            >
              {pick("Zoom jeux", "Game zoom")}
            </button>
          </div>
        )}
      </div>

      {parts.length === 0 ? (
        <p className="text-xs text-white/45 py-6">
          {pick(
            "Aucune donnée disponible.",
            "No data available.",
            "No hay datos disponibles.",
            "Keine Daten verfügbar."
          )}
        </p>
      ) : (
        <div className="flex flex-col sm:flex-row items-center gap-4 my-auto">
          <ul className="flex-1 w-full min-w-0 max-h-64 overflow-y-auto overscroll-contain pr-1 flex flex-col gap-1">
            {parts.map((part, i) => (
              <li key={part.game?.id ?? part.label}>
                <button
                  type="button"
                  onMouseEnter={() => setFocusIdx(i)}
                  onMouseLeave={() => setFocusIdx(-1)}
                  className={`w-full flex items-center gap-2 px-2 py-1.5 rounded-lg text-left transition ${
                    focusIdx >= 0 && focusIdx !== i
                      ? "opacity-40"
                      : "hover:bg-white/[0.05]"
                  }`}
                >
                  {part.game ? (
                    <GameThumb
                      game={part.game}
                      className="w-5 h-5 rounded-md"
                    />
                  ) : (
                    <span
                      className="w-5 h-5 rounded-md shrink-0"
                      style={{ background: part.isFreeSpace ? "rgba(255,255,255,0.28)" : colors[i % colors.length] }}
                    />
                  )}
                  <span className="text-xs text-white/80 truncate flex-1">
                    {part.label}
                  </span>
                  <span className="text-[11px] font-mono font-semibold text-white tabular-nums shrink-0">
                    {formatSize(part.value)}
                  </span>
                </button>
              </li>
            ))}
          </ul>

          <div className="relative w-32 h-32 shrink-0">
            <svg viewBox="0 0 160 160" className="w-full h-full overflow-visible">
              <circle
                cx="80"
                cy="80"
                r="60"
                fill="none"
                stroke="rgba(255,255,255,0.06)"
                strokeWidth={18}
              />
              {segs.map((s, i) => {
                const gap = parts.length > 1 ? 1.5 : 0;
                const isFocused = focusIdx === i;
                const segLen = Math.max(0, s.len - gap);
                return (
                  <motion.circle
                    key={parts[i]?.label ?? i}
                    cx="80"
                    cy="80"
                    r="60"
                    fill="none"
                    stroke={parts[i]?.isFreeSpace ? "rgba(255,255,255,0.28)" : parts[i]?.game ? coverColors[parts[i].game!.id] ?? colors[i % colors.length] : colors[i % colors.length]}
                    strokeWidth={18}
                    pathLength={100}
                    strokeDasharray={`${segLen} 100`}
                    onMouseEnter={() => setFocusIdx(i)}
                    onMouseLeave={() => setFocusIdx(-1)}
                    initial={{ strokeDashoffset: segLen, rotate: -90 }}
                    animate={{
                      strokeDashoffset: 0,
                      rotate: -90 + (s.start + gap / 2) * 3.6,
                      opacity: focusIdx < 0 || isFocused ? 1 : 0.3,
                      scale: isFocused ? 1.05 : 1,
                    }}
                    transition={{ duration: 0.75, ease: EXPO }}
                    style={{ originX: "50%", originY: "50%" }}
                    className="cursor-pointer"
                  />
                );
              })}
            </svg>
            <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center px-3">
              <span className="text-lg font-semibold text-white tabular-nums">
                {activePart?.isFreeSpace && zoomGames ? "<1%" : `${activePct}%`}
              </span>
              <span className="text-[10px] text-white/55 truncate max-w-[76px]">
                {activePart?.label}
              </span>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

/* -------------------------------------------------------------------------
   4. Recent Real Steam Sessions Timeline
   ------------------------------------------------------------------------- */
export function RecentSessionsList({
  sessions,
  games,
}: {
  sessions: PlaySession[];
  games: Game[];
}) {
  const { pick } = useI18n();
  const gameById = useMemo(() => {
    const map = new Map<string, Game>();
    for (const g of games) map.set(g.id, g);
    return map;
  }, [games]);

  if (sessions.length === 0) {
    return null;
  }

  return (
    <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-3">
      <div className="flex items-center justify-between">
        <div>
          <h3 className="text-sm font-semibold text-white">
            {pick(
              "Dernières sessions enregistrées",
              "Latest recorded sessions",
              "Últimas sesiones registradas",
              "Letzte aufgezeichnete Sitzungen"
            )}
          </h3>
          <p className="text-xs text-white/45 mt-0.5">
            {pick(
              "Journal des sessions détectées (Steam, Epic & locaux)",
              "Log of detected sessions (Steam, Epic & local)",
              "Registro de sesiones detectadas (Steam, Epic y locales)",
              "Protokoll erkannter Sitzungen (Steam, Epic & lokal)"
            )}
          </p>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
        {sessions.slice(0, 8).map((s, idx) => {
          const g = gameById.get(s.game_id);
          return (
            <div
              key={`${s.game_id}-${s.started_at}-${idx}`}
              className="flex items-center justify-between gap-3 rounded-xl bg-white/[0.03] px-3 py-2.5"
            >
              <div className="flex items-center gap-3 min-w-0">
                <GameThumb game={g} imageUrl={s.cover_url} fallbackImageUrl={s.icon_url} alt={s.game_name} className="w-9 h-9 rounded-lg" />
                <div className="min-w-0">
                  <div className="text-xs font-semibold text-white truncate">
                    {s.game_name && !/^\d+$/.test(s.game_name) && s.game_name !== `Jeu ${s.game_id}`
                      ? s.game_name
                      : g?.name ?? s.game_name}
                  </div>
                  <div className="text-[11px] text-white/45 flex items-center gap-1">
                    <Clock3 className="w-3 h-3" />
                    <span>
                      {s.date} · {s.start_time}
                    </span>
                  </div>
                </div>
              </div>

              <span className="px-2.5 py-1 rounded-full bg-white/[0.08] text-[11px] font-mono font-semibold text-white tabular-nums shrink-0">
                {formatMinutesShort(s.duration_mins)}
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

/* -------------------------------------------------------------------------
   5. Monthly Wrapped Recap Card (Top Game, Evolution, Streak, Podium)
   ------------------------------------------------------------------------- */
const WRAPPED_DAY_NAMES_BY_LANG = {
  fr: ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche"],
  en: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
  es: ["Lunes", "Martes", "Miércoles", "Jueves", "Viernes", "Sábado", "Domingo"],
  de: ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
  pl: ["Poniedziałek", "Wtorek", "Środa", "Czwartek", "Piątek", "Sobota", "Niedziela"],
};
const WRAPPED_SLOT_NAMES_BY_LANG = {
  fr: ["Nuit (0h-8h)", "Matin (8h-12h)", "Après-midi", "Soirée"],
  en: ["Night (12am-8am)", "Morning (8am-12pm)", "Afternoon", "Evening"],
  es: ["Noche (0h-8h)", "Mañana (8h-12h)", "Tarde", "Noche"],
  de: ["Nacht (0-8 Uhr)", "Morgen (8-12 Uhr)", "Nachmittag", "Abend"],
  pl: ["Noc (00:00-08:00)", "Rano (08:00-12:00)", "Popołudnie", "Wieczór"],
};

function monthKeyOffset(offsetMonths: number, locale: string): { ym: string; label: string } {
  const now = new Date();
  const d = new Date(now.getFullYear(), now.getMonth() + offsetMonths, 1);
  const ym = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
  const raw = d.toLocaleDateString(locale, { month: "long", year: "numeric" });
  const label = raw.charAt(0).toUpperCase() + raw.slice(1);
  return { ym, label };
}

function longestConsecutiveStreak(days: string[]): number {
  if (days.length === 0) return 0;
  const sorted = [...new Set(days)].sort();
  let best = 1;
  let cur = 1;
  for (let i = 1; i < sorted.length; i += 1) {
    const prevMs = new Date(`${sorted[i - 1]}T12:00:00Z`).getTime();
    const curMs = new Date(`${sorted[i]}T12:00:00Z`).getTime();
    if (Math.round((curMs - prevMs) / 86_400_000) === 1) {
      cur += 1;
      if (cur > best) best = cur;
    } else {
      cur = 1;
    }
  }
  return best;
}

export function MonthlyWrappedCard({
  games,
  analytics,
  palette,
}: {
  games: Game[];
  analytics: PlaytimeAnalytics;
  palette: AccentPalette;
}) {
  const { pick, lang, locale } = useI18n();
  const [monthOffset, setMonthOffset] = useState<0 | -1>(0);
  const colors = PALETTE_HEX[palette];

  const currentMonth = useMemo(() => monthKeyOffset(monthOffset, locale), [monthOffset, locale]);
  const prevMonth = useMemo(() => monthKeyOffset(monthOffset - 1, locale), [monthOffset, locale]);

  const gameById = useMemo(() => {
    const m = new Map<string, Game>();
    for (const g of games) m.set(g.id, g);
    return m;
  }, [games]);

  const wrapped = useMemo(() => {
    const { ym } = currentMonth;
    const prevYm = prevMonth.ym;

    let monthMins = 0;
    let prevMonthMins = 0;
    const activeDates: string[] = [];

    for (const [date, mins] of Object.entries(analytics.daily_totals ?? {})) {
      if (date.startsWith(ym) && mins > 0) {
        monthMins += mins;
        activeDates.push(date);
      } else if (date.startsWith(prevYm) && mins > 0) {
        prevMonthMins += mins;
      }
    }

    const perGame: {
      game: Game | undefined;
      id: string;
      name: string;
      mins: number;
      heroUrl: string;
      coverUrl: string;
      iconUrl: string;
    }[] = [];
    for (const [gameId, dayMap] of Object.entries(
      analytics.game_daily_minutes ?? {}
    )) {
      let gm = 0;
      for (const [date, mins] of Object.entries(dayMap)) {
        if (date.startsWith(ym)) gm += mins;
      }
      if (gm > 0) {
        const g = gameById.get(gameId);
        const gameMetadata = analytics.game_metadata?.[gameId];
        const sessionMeta = analytics.recent_sessions.find((session) => session.game_id === gameId);
        perGame.push({
          game: g,
          id: gameId,
          name: gameMetadata?.game_name
            || (sessionMeta?.game_name && !/^\d+$/.test(sessionMeta.game_name) && sessionMeta.game_name !== `Jeu ${gameId}`
              ? sessionMeta.game_name
              : g?.name ?? `${pick("Jeu", "Game", "Juego", "Spiel")} ${gameId}`),
          mins: gm,
          heroUrl: gameMetadata?.hero_url || sessionMeta?.hero_url || "",
          coverUrl: gameMetadata?.cover_url || sessionMeta?.cover_url || "",
          iconUrl: gameMetadata?.icon_url || sessionMeta?.icon_url || "",
        });
      }
    }
    perGame.sort((a, b) => b.mins - a.mins);

    const topGame = perGame[0] ?? null;
    const topPct =
      topGame && monthMins > 0 ? Math.round((topGame.mins / monthMins) * 100) : 0;

    const deltaPct =
      prevMonthMins > 0
        ? ((monthMins - prevMonthMins) / prevMonthMins) * 100
        : null;

    const monthSessions = (analytics.recent_sessions ?? []).filter((s) =>
      s.date.startsWith(ym)
    );
    const longestSess = analytics.longest_session_by_month?.[ym]
      ?? monthSessions.reduce<PlaySession | null>(
        (best, cur) => (!best || cur.duration_mins > best.duration_mins ? cur : best),
        null
      );

    // Peak hour slot + weekday from hourly_matrix
    let peakSlot = 3;
    let peakDay = 5;
    let peakVal = -1;
    for (let r = 0; r < analytics.hourly_matrix.length; r += 1) {
      for (let c = 0; c < analytics.hourly_matrix[r].length; c += 1) {
        const v = analytics.hourly_matrix[r][c] ?? 0;
        if (v > peakVal) {
          peakVal = v;
          peakSlot = r;
          peakDay = c;
        }
      }
    }

    const bestStreak = longestConsecutiveStreak(activeDates);

    return {
      monthMins,
      deltaPct,
      activeDays: activeDates.length,
      bestStreak,
      topGame,
      topPct,
      podium: perGame.slice(0, 3),
      longestSess,
      peakLabel:
        peakVal > 0
          ? `${WRAPPED_DAY_NAMES_BY_LANG[lang][peakDay]} · ${WRAPPED_SLOT_NAMES_BY_LANG[lang][peakSlot]}`
          : pick(
              "Données insuffisantes",
              "Not enough data",
              "Datos insuficientes",
              "Unzureichende Daten"
            ),
    };
  }, [analytics, currentMonth, prevMonth, gameById, lang, pick]);

  const topBackdrop = resolveImageSrc(
    wrapped.topGame?.game?.hero_url || wrapped.topGame?.heroUrl || wrapped.topGame?.game?.icon_url
  );

  return (
    <div className="relative overflow-hidden rounded-2xl bg-white/[0.05] backdrop-blur-xl border border-white/[0.08] p-6 flex flex-col gap-6">
      {topBackdrop && (
        <>
          <img
            src={topBackdrop}
            alt=""
            aria-hidden="true"
            className="pointer-events-none absolute inset-y-0 left-0 w-2/3 h-full object-cover opacity-[0.12] blur-xl scale-110"
          />
          <div
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 bg-gradient-to-r from-black/35 via-[#0b0b0f]/80 to-[#0b0b0f]/95"
          />
        </>
      )}

      <div className="relative z-10 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <Sparkles className="w-4 h-4 text-white/80" />
          <div>
            <h3 className="text-sm font-semibold text-white">
              {pick("Récap mensuel", "Monthly recap", "Resumen mensual", "Monatsrückblick")} ·{" "}
              {currentMonth.label}
            </h3>
            <p className="text-xs text-white/50">
              {pick(
                "Vos temps forts et records personnels du mois",
                "Your highlights and personal bests this month",
                "Tus mejores momentos y récords del mes",
                "Deine Highlights und persönlichen Rekorde des Monats"
              )}
            </p>
          </div>
        </div>

        <div className="inline-flex rounded-full bg-white/[0.06] border border-white/[0.08] p-0.5 gap-0.5">
          {(
            [
              [0, pick("Ce mois", "This month", "Este mes", "Dieser Monat")],
              [-1, pick("Mois dernier", "Last month", "Mes pasado", "Letzter Monat")],
            ] as const
          ).map(([off, lbl]) => (
            <button
              key={off}
              type="button"
              onClick={() => setMonthOffset(off)}
              className={`px-3 h-7 rounded-full text-[11px] font-medium transition ${
                monthOffset === off
                  ? "bg-white text-zinc-950 font-semibold"
                  : "text-white/65 hover:text-white"
              }`}
            >
              {lbl}
            </button>
          ))}
        </div>
      </div>

      {wrapped.monthMins === 0 ? (
        <div className="relative z-10 py-8 text-center text-xs text-white/45">
          {pick(
            `Aucune session enregistrée pour ${currentMonth.label}.`,
            `No sessions recorded for ${currentMonth.label}.`,
            `No hay sesiones registradas para ${currentMonth.label}.`,
            `Keine Sitzungen für ${currentMonth.label} aufgezeichnet.`
          )}
        </div>
      ) : (
        <div className="relative z-10 grid grid-cols-1 lg:grid-cols-12 gap-6 lg:gap-8 lg:divide-x lg:divide-white/[0.08]">
          {/* Left Spotlight: Total Time, #1 Game & Compact Stat Strip */}
          <div className="lg:col-span-5 flex flex-col justify-between gap-5">
            <div className="flex items-end justify-between gap-3">
              <div>
                <div className="text-[11px] text-white/45">
                  {pick(
                    "Temps de jeu du mois",
                    "Monthly playtime",
                    "Tiempo de juego del mes",
                    "Spielzeit des Monats"
                  )}
                </div>
                <div className="text-3xl font-bold tracking-tight text-white tabular-nums mt-0.5">
                  {formatMinutesShort(wrapped.monthMins)}
                </div>
              </div>
              <DeltaBadge pct={wrapped.deltaPct} />
            </div>

            {wrapped.topGame && (
              <div className="flex flex-col gap-2.5">
                <div className="flex items-center gap-3">
                  <GameThumb
                    game={wrapped.topGame.game}
                    steamAppId={wrapped.topGame.id}
                    imageUrl={wrapped.topGame.coverUrl}
                    fallbackImageUrl={wrapped.topGame.iconUrl}
                    className="w-12 h-12 rounded-xl ring-1 ring-white/15 shrink-0"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="inline-flex items-center gap-1 text-[10px] font-semibold uppercase tracking-wider text-amber-300/90">
                      <Trophy className="w-3 h-3" />
                      <span>
                        {pick(
                          "Jeu #1 du mois",
                          "#1 Game of the month",
                          "Juego #1 del mes",
                          "Spiel #1 des Monats"
                        )}
                      </span>
                    </div>
                    <div className="text-sm font-bold text-white truncate mt-0.5">
                      {wrapped.topGame.name}
                    </div>
                    <div className="text-xs text-white/55 font-mono">
                      {formatMinutesShort(wrapped.topGame.mins)} · {wrapped.topPct}%{" "}
                      {pick("du mois", "of month", "del mes", "des Monats")}
                    </div>
                  </div>
                </div>
                <div className="h-1 w-full rounded-full bg-white/[0.08] overflow-hidden">
                  <motion.div
                    initial={{ width: 0 }}
                    animate={{ width: `${Math.min(100, Math.max(8, wrapped.topPct))}%` }}
                    transition={{ duration: 0.55, ease: EXPO }}
                    className="h-full rounded-full"
                    style={{ background: colors[0] }}
                  />
                </div>
              </div>
            )}

            <div className="grid grid-cols-3 gap-3 pt-3.5 border-t border-white/[0.08]">
              <div>
                <div className="text-[10px] text-white/45">
                  {pick("Jours actifs", "Active days", "Días activos", "Aktive Tage")}
                </div>
                <div className="text-sm font-semibold text-white tabular-nums mt-0.5">
                  {wrapped.activeDays} {pick("j", "d", "d", "T")}
                </div>
              </div>
              <div>
                <div className="text-[10px] text-white/45">
                  {pick("Série max", "Best streak", "Racha máx.", "Beste Serie")}
                </div>
                <div className="text-sm font-semibold text-white tabular-nums inline-flex items-center gap-1 mt-0.5">
                  <Flame className="w-3.5 h-3.5 text-amber-300" />
                  <span>
                    {wrapped.bestStreak} {pick("j", "d", "d", "T")}
                  </span>
                </div>
              </div>
              <div className="min-w-0">
                <div className="text-[10px] text-white/45">
                  {pick("Créneau favori", "Peak slot", "Franja favorita", "Lieblingszeit")}
                </div>
                <div
                  className="text-xs font-semibold text-white truncate mt-1"
                  title={wrapped.peakLabel}
                >
                  {wrapped.peakLabel}
                </div>
              </div>
            </div>
          </div>

          {/* Right Column: Top 3 Podium & Longest Session Footer */}
          <div className="lg:col-span-7 lg:pl-8 flex flex-col justify-between gap-4">
            <div className="flex flex-col gap-1.5">
              <div className="text-[11px] font-medium text-white/45 px-2.5 mb-1">
                {pick("Podium du mois", "Monthly podium", "Podio del mes", "Monatspodium")}
              </div>
              {wrapped.podium.map((item, idx) => {
                const maxM = wrapped.podium[0]?.mins || 1;
                const wPct = Math.max(8, Math.round((item.mins / maxM) * 100));
                return (
                  <div
                    key={item.id}
                    className="flex items-center gap-3 px-2.5 py-2 rounded-xl hover:bg-white/[0.05] transition-colors"
                  >
                    <span className="w-5 text-[11px] font-mono font-bold text-white/45">
                      #{idx + 1}
                    </span>
                    <GameThumb
                      game={item.game}
                      steamAppId={item.id}
                      imageUrl={item.coverUrl}
                      fallbackImageUrl={item.iconUrl}
                      className="w-8 h-8 rounded-lg shrink-0"
                    />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between text-xs mb-1.5 gap-2">
                        <span className="font-medium text-white truncate">
                          {item.name}
                        </span>
                        <span className="font-mono text-white/75 shrink-0 tabular-nums">
                          {formatMinutesShort(item.mins)}
                        </span>
                      </div>
                      <div className="h-1.5 w-full rounded-full bg-white/[0.08] overflow-hidden">
                        <motion.div
                          initial={{ width: 0 }}
                          animate={{ width: `${wPct}%` }}
                          transition={{
                            duration: 0.5,
                            delay: idx * 0.06,
                            ease: EXPO,
                          }}
                          className="h-full rounded-full"
                          style={{
                            background: colors[idx % colors.length],
                          }}
                        />
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>

            <div className="flex items-center justify-between gap-3 pt-3.5 border-t border-white/[0.08] px-2.5">
              <div className="inline-flex items-center gap-1.5 text-xs text-white/50 shrink-0">
                <Clock3 className="w-3.5 h-3.5 text-white/45" />
                <span>
                  {pick(
                    "Plus longue session",
                    "Longest session",
                    "Sesión más larga",
                    "Längste Sitzung"
                  )}
                </span>
              </div>
              <div className="text-xs font-semibold text-white truncate text-right">
                {wrapped.longestSess
                  ? `${formatMinutesShort(wrapped.longestSess.duration_mins)} · ${
                      gameById.get(wrapped.longestSess.game_id)?.name ??
                      wrapped.longestSess.game_name
                    }`
                  : pick(
                      "Aucune session récente",
                      "No recent session",
                      "Sin sesiones recientes",
                      "Keine aktuelle Sitzung"
                    )}
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
