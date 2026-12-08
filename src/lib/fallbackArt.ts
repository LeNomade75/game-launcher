import type { Game } from "../types";
import { PLATFORM_LABELS } from "./platforms";

const cache = new Map<string, string>();

function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

function initials(name: string): string {
  const words = name
    .replace(/[^\p{L}\p{N}\s]/gu, " ")
    .split(/\s+/)
    .filter(Boolean);
  if (words.length === 0) return "?";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[1][0]).toUpperCase();
}

function esc(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Generated artwork for games whose cover/icon is missing or fails to load:
 * a dark gradient tinted from the game's name, its initials and the launcher label.
 * Returned as a data URI so it works in <img> everywhere and never hits the network.
 */
export function fallbackArt(game: Pick<Game, "id" | "name" | "source">): string {
  const key = `${game.id}|${game.name}|${game.source}`;
  const hit = cache.get(key);
  if (hit) return hit;

  const h = hash(game.name || game.id);
  const hue = h % 360;
  const hue2 = (hue + 40) % 360;
  const label = esc(PLATFORM_LABELS[game.source] ?? game.source);
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 300" preserveAspectRatio="xMidYMid slice">` +
    `<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">` +
    `<stop offset="0" stop-color="hsl(${hue} 45% 26%)"/><stop offset="1" stop-color="hsl(${hue2} 50% 12%)"/>` +
    `</linearGradient></defs>` +
    `<rect width="200" height="300" fill="url(#g)"/>` +
    `<text x="100" y="168" text-anchor="middle" font-family="system-ui,sans-serif" font-size="78" font-weight="700" fill="rgba(255,255,255,0.88)">${esc(initials(game.name))}</text>` +
    `<text x="100" y="278" text-anchor="middle" font-family="system-ui,sans-serif" font-size="15" letter-spacing="2" fill="rgba(255,255,255,0.45)">${label.toUpperCase()}</text>` +
    `</svg>`;
  const uri = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  cache.set(key, uri);
  return uri;
}
