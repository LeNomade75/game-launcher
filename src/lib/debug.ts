/// <reference types="vite/client" />
import { invoke } from "@tauri-apps/api/core";

const t0 = performance.now();

/** Enable debug with `localStorage.setItem("game_launcher_debug", "1")` in devtools, then restart Game Launcher. */
const ENABLED = (() => {
  try {
    return import.meta.env.DEV || (localStorage.getItem("game_launcher_debug") === "1" || localStorage.getItem("kuro_debug") === "1");
  } catch {
    return false;
  }
})();

/** Writes a timestamped line to the devtools console and to <app local data>/debug.log. */
export function dlog(scope: string, message: string, data?: unknown): void {
  if (!ENABLED) return;
  const ms = (performance.now() - t0).toFixed(0).padStart(7);
  const extra = data === undefined ? "" : ` ${safe(data)}`;
  const line = `${new Date().toISOString()} +${ms}ms [${scope}] ${message}${extra}`;
  console.debug(line);
  void invoke("debug_log", { line }).catch(() => {});
}

function safe(data: unknown): string {
  if (data instanceof Error) return `${data.name}: ${data.message}\n${data.stack ?? ""}`;
  try {
    return JSON.stringify(data);
  } catch {
    return String(data);
  }
}

/** Logs frames slower than ~2 frames for `durationMs`, to pin down visible stutter/flashes. */
export function watchFrames(label: string, durationMs = 800): void {
  if (!ENABLED) return;
  const start = performance.now();
  watchMutations(label, durationMs, start);
  let last = start;
  let frames = 0;
  const tick = (now: number) => {
    frames += 1;
    const dt = now - last;
    last = now;
    if (dt > 34) dlog("frames", `${label}: slow frame ${dt.toFixed(0)}ms at +${(now - start).toFixed(0)}ms`);
    if (now - start < durationMs) requestAnimationFrame(tick);
    else dlog("frames", `${label}: ${frames} frames in ${(now - start).toFixed(0)}ms`);
  };
  requestAnimationFrame(tick);
}

let installed = false;
export function installGlobalErrorLogging(): void {
  if (installed || !ENABLED) return;
  installed = true;
  window.addEventListener("error", (e) =>
    dlog("error", e.message, { file: e.filename, line: e.lineno, col: e.colno })
  );
  window.addEventListener("unhandledrejection", (e) => dlog("error", "unhandled rejection", e.reason));
  const origError = console.error;
  console.error = (...args: unknown[]) => {
    dlog("console.error", args.map((a) => (typeof a === "string" ? a : safe(a))).join(" "));
    origError(...args);
  };
  dlog("app", "debug logging started", { ua: navigator.userAgent });
}

function describe(n: Node | null): string {
  if (!n) return "?";
  const el = (n.nodeType === 1 ? n : n.parentElement) as HTMLElement | null;
  if (!el) return "?";
  const cls = typeof el.className === "string" ? el.className.split(/\s+/).slice(0, 3).join(".") : "";
  return `${el.tagName.toLowerCase()}${cls ? "." + cls : ""}`.slice(0, 70);
}

/** Records which elements change after a page switch (what is "refreshing" on screen). */
function watchMutations(label: string, durationMs: number, start: number): void {
  const hits = new Map<string, { n: number; first: number; last: number; kind: string }>();
  const obs = new MutationObserver((list) => {
    const t = Math.round(performance.now() - start);
    for (const m of list) {
      const key = `${m.type}${m.attributeName ? ":" + m.attributeName : ""} ${describe(m.target)}`;
      const h = hits.get(key);
      if (h) {
        h.n += 1;
        h.last = t;
      } else {
        hits.set(key, { n: 1, first: t, last: t, kind: m.type });
      }
    }
  });
  obs.observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
  window.setTimeout(() => {
    obs.disconnect();
    const rows = [...hits.entries()]
      .filter(([, h]) => h.first > 250) // after the 200ms fade: late changes are the suspicious ones
      .sort((a, b) => a[1].first - b[1].first)
      .slice(0, 12);
    dlog("dom", `${label}: ${hits.size} distinct changes, late ones:`, rows.map(([k, h]) => `${k} x${h.n} @${h.first}-${h.last}ms`));
  }, durationMs);
}
