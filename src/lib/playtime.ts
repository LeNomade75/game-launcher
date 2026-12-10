/** Minutes played over the last `daysBack` days (today included) from a YYYY-MM-DD map. */
export function sumDaysInWindow(
  dailyMap: Record<string, number> | undefined,
  daysBack: number
): number {
  if (!dailyMap) return 0;
  const now = new Date();
  const cutoffMs =
    Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate()) -
    (daysBack - 1) * 86_400_000;
  let total = 0;
  for (const [ymd, mins] of Object.entries(dailyMap)) {
    const t = Date.parse(`${ymd}T00:00:00Z`);
    if (!Number.isNaN(t) && t >= cutoffMs) {
      total += mins;
    }
  }
  return total;
}
