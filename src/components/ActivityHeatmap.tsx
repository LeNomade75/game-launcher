import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { AccentPalette, Game } from "../types";
import { formatMinutesShort } from "../lib/tauri";
import { useI18n } from "../lib/i18n";

export interface ActivityDay {
  t: number;
  minutes: number;
  hasEstimatedSession: boolean;
}

const DAY_MS = 86_400_000;
const WEEKDAYS_BY_LANG = {
  fr: ["Dim", "Lun", "Mar", "Mer", "Jeu", "Ven", "Sam"],
  en: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
  es: ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"],
  de: ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"],
};

const PALETTE_STEPS: Record<AccentPalette, [string, string, string, string]> = {
  mono: [
    "rgba(255,255,255,0.16)",
    "rgba(255,255,255,0.34)",
    "rgba(255,255,255,0.62)",
    "rgba(255,255,255,0.92)",
  ],
  ocean: ["#1d4e73", "#2b73a8", "#56a3d9", "#9cd3f8"],
  sage: ["#1f4b38", "#2f6b4f", "#56a07b", "#96dbb6"],
  amber: ["#664410", "#9c6818", "#d69429", "#f6c96c"],
};

function toLocalYmd(ms: number): string {
  const date = new Date(ms);
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

function weekStart(t: number): number {
  return t - new Date(t).getUTCDay() * DAY_MS;
}

interface ActivityHeatmapProps {
  games: Game[];
  dailyMinutes: Record<string, number>;
  palette: AccentPalette;
}

export function ActivityHeatmap({
  games,
  dailyMinutes,
  palette,
}: ActivityHeatmapProps) {
  const { pick, lang, locale } = useI18n();
  const weekdays = WEEKDAYS_BY_LANG[lang];
  const monthFmt = useMemo(
    () =>
      new Intl.DateTimeFormat(locale, {
        month: "short",
        timeZone: "UTC",
      }),
    [locale]
  );
  const dayFmt = useMemo(
    () =>
      new Intl.DateTimeFormat(locale, {
        weekday: "short",
        day: "numeric",
        month: "short",
        year: "numeric",
        timeZone: "UTC",
      }),
    [locale]
  );
  const wrapRef = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [hovered, setHovered] = useState<ActivityDay | null>(null);

  useEffect(() => {
    setHovered(null);
  }, [dailyMinutes]);

  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width ?? 0;
      if (w > 0) setWidth(w);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const data = useMemo<ActivityDay[]>(() => {
    const minutesMap = new Map<string, number>();
    const estimatedDates = new Set<string>();

    for (const [dateStr, mins] of Object.entries(dailyMinutes)) {
      if (mins > 0) {
        minutesMap.set(dateStr, (minutesMap.get(dateStr) ?? 0) + mins);
      }
    }

    // Mark older Steam LastPlayed dates that precede log retention
    for (const g of games) {
      if (g.last_played > 0) {
        const ymd = toLocalYmd(g.last_played * 1000);
        if (!minutesMap.has(ymd)) {
          estimatedDates.add(ymd);
        }
      }
    }

    const now = new Date();
    const endUtc = Date.UTC(
      now.getFullYear(),
      now.getMonth(),
      now.getDate()
    );
    const totalDays = 371;
    const out: ActivityDay[] = [];

    for (let i = totalDays - 1; i >= 0; i -= 1) {
      const t = endUtc - i * DAY_MS;
      const ymd = new Date(t).toISOString().slice(0, 10);
      const mins = minutesMap.get(ymd) ?? 0;
      out.push({
        t,
        minutes: mins,
        hasEstimatedSession: mins === 0 && estimatedDates.has(ymd),
      });
    }
    return out;
  }, [games, dailyMinutes]);

  const byDay = useMemo(() => {
    const map = new Map<number, ActivityDay>();
    for (const day of data) map.set(day.t, day);
    return map;
  }, [data]);

  const weeks = useMemo(() => {
    if (!data.length) return [];
    const first = weekStart(data[0].t);
    const last = weekStart(data[data.length - 1].t);
    const columns: (ActivityDay | null)[][] = [];
    for (let w = first; w <= last; w += 7 * DAY_MS) {
      const column: (ActivityDay | null)[] = [];
      for (let d = 0; d < 7; d += 1) {
        const t = w + d * DAY_MS;
        column.push(
          byDay.get(t) ??
            (t >= data[0].t && t <= data[data.length - 1].t
              ? { t, minutes: 0, hasEstimatedSession: false }
              : null)
        );
      }
      columns.push(column);
    }
    return columns;
  }, [data, byDay]);

  const maxMinutes = useMemo(
    () => Math.max(30, ...data.map((d) => d.minutes)),
    [data]
  );

  const totalMinutes = useMemo(
    () => data.reduce((sum, d) => sum + d.minutes, 0),
    [data]
  );

  const activeDaysTotal = useMemo(
    () => data.filter((d) => d.minutes > 0 || d.hasEstimatedSession).length,
    [data]
  );

  const streaks = useMemo(() => {
    let longest = 0;
    let run = 0;
    for (const day of data) {
      const active = day.minutes > 0 || day.hasEstimatedSession;
      run = active ? run + 1 : 0;
      longest = Math.max(longest, run);
    }
    let current = 0;
    for (
      let i = data.length - 1;
      i >= 0 && (data[i].minutes > 0 || data[i].hasEstimatedSession);
      i -= 1
    ) {
      current += 1;
    }
    return { longest, current };
  }, [data]);

  const LABEL_W = 30;
  const MONTH_H = 16;
  const available = Math.max(120, width - LABEL_W - 8);
  const size = Math.max(
    6,
    Math.min(13, Math.floor(available / Math.max(weeks.length, 1)) - 2)
  );
  const gapped = size + 2;
  const gridW = weeks.length * gapped;
  const gridH = 7 * gapped;
  const w = LABEL_W + gridW;
  const h = MONTH_H + gridH;

  const bucket = useCallback(
    (day: ActivityDay) => {
      if (day.minutes > 0) {
        return Math.min(4, Math.max(1, Math.ceil((day.minutes / maxMinutes) * 4)));
      }
      return day.hasEstimatedSession ? 1 : 0;
    },
    [maxMinutes]
  );

  const monthMarks = useMemo(() => {
    const marks: { x: number; label: string }[] = [];
    let lastMonth = -1;
    weeks.forEach((column, index) => {
      const day = column.find(Boolean);
      if (!day) return;
      const month = new Date(day.t).getUTCMonth();
      if (month === lastMonth) return;
      lastMonth = month;
      const x = LABEL_W + index * gapped;
      if (marks.length && x - marks[marks.length - 1].x < 28) return;
      marks.push({ x, label: monthFmt.format(day.t) });
    });
    return marks;
  }, [weeks, gapped, monthFmt]);

  const colors = PALETTE_STEPS[palette];
  const colorForStep = (step: number) =>
    step === 0 ? "rgba(255,255,255,0.06)" : colors[step - 1];

  return (
    <div ref={wrapRef} className="flex w-full flex-col text-white/45">
      <div className="mb-3 flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
        <div>
          <p className="text-sm font-semibold text-white">
            {pick(
              "Calendrier d'activité",
              "Activity calendar",
              "Calendario de actividad",
              "Aktivitätskalender"
            )}{" "}
            ·{" "}
            <span className="font-mono">
              {totalMinutes > 0
                ? formatMinutesShort(totalMinutes)
                : `${activeDaysTotal} ${pick("jours", "days", "días", "Tage")}`}
            </span>
          </p>
          <p className="mt-0.5 font-mono text-[11px] tabular-nums text-white/50">
            {activeDaysTotal}{" "}
            {pick("jours actifs", "active days", "días activos", "aktive Tage")} ·{" "}
            {pick("Série", "Streak", "Racha", "Serie")} : {streaks.current}{" "}
            {pick("j", "d", "d", "T")} ·{" "}
            {pick("Record", "Best", "Récord", "Rekord")} : {streaks.longest}{" "}
            {pick("j", "d", "d", "T")}
          </p>
        </div>
        <div className="flex items-center gap-1.5 font-mono text-[10px] text-white/45">
          {pick("Moins", "Less", "Menos", "Weniger")}
          {[0, 1, 2, 3, 4].map((step) => (
            <span
              key={step}
              className="w-[11px] h-[11px] rounded-[2.5px]"
              style={{ background: colorForStep(step) }}
            />
          ))}
          {pick("Plus", "More", "Más", "Mehr")}
        </div>
      </div>

      <div className="relative w-full overflow-x-auto no-scrollbar">
        {width > 0 && (
          <svg
            width={w}
            height={h}
            viewBox={`0 0 ${w} ${h}`}
            className="block select-none"
            role="img"
            aria-label={pick(
              "Calendrier de temps de jeu sur 12 mois",
              "12-month playtime calendar",
              "Calendario de tiempo de juego de 12 meses",
              "12-Monats-Spielzeitkalender"
            )}
            onPointerLeave={() => setHovered(null)}
          >
            <g className="font-mono">
              {monthMarks.map((mark) => (
                <text
                  key={`${mark.x}-${mark.label}`}
                  x={mark.x}
                  y={11}
                  fontSize={9.5}
                  fill="currentColor"
                >
                  {mark.label}
                </text>
              ))}
              {[1, 3, 5].map((row) => (
                <text
                  key={row}
                  x={0}
                  y={MONTH_H + row * gapped + size / 2}
                  dominantBaseline="middle"
                  fontSize={9.5}
                  fill="currentColor"
                >
                  {weekdays[row]}
                </text>
              ))}
            </g>

            {weeks.map((column, col) =>
              column.map((day, row) => {
                if (!day) return null;
                const step = bucket(day);
                const active = hovered?.t === day.t;
                return (
                  <rect
                    key={day.t}
                    x={LABEL_W + col * gapped}
                    y={MONTH_H + row * gapped}
                    width={size}
                    height={size}
                    rx={Math.max(1.5, size * 0.22)}
                    fill={colorForStep(step)}
                    stroke={active ? "#ffffff" : "transparent"}
                    strokeWidth={1.25}
                    onPointerEnter={() => setHovered(day)}
                    className="transition-[stroke] duration-100"
                  />
                );
              })
            )}
          </svg>
        )}
      </div>

      <p
        className="mt-2 h-4 font-mono text-[11px] tabular-nums text-white/75 transition-opacity duration-150"
        style={{ opacity: hovered ? 1 : 0 }}
        aria-live="polite"
      >
        {hovered
          ? hovered.minutes > 0
            ? pick(
                `${formatMinutesShort(hovered.minutes)} jouées le ${dayFmt.format(hovered.t)}`,
                `${formatMinutesShort(hovered.minutes)} played on ${dayFmt.format(hovered.t)}`,
                `${formatMinutesShort(hovered.minutes)} jugadas el ${dayFmt.format(hovered.t)}`,
                `${formatMinutesShort(hovered.minutes)} gespielt am ${dayFmt.format(hovered.t)}`
              )
            : hovered.hasEstimatedSession
              ? pick(
                  `Session Steam détectée le ${dayFmt.format(hovered.t)}`,
                  `Steam session detected on ${dayFmt.format(hovered.t)}`,
                  `Sesión de Steam detectada el ${dayFmt.format(hovered.t)}`,
                  `Steam-Sitzung erkannt am ${dayFmt.format(hovered.t)}`
                )
              : pick(
                  `Aucune activité le ${dayFmt.format(hovered.t)}`,
                  `No activity on ${dayFmt.format(hovered.t)}`,
                  `Sin actividad el ${dayFmt.format(hovered.t)}`,
                  `Keine Aktivität am ${dayFmt.format(hovered.t)}`
                )
          : "\u00a0"}
      </p>
    </div>
  );
}
