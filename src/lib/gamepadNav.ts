import { useEffect, useRef } from "react";
import { listen } from "@tauri-apps/api/event";

/**
 * Controller navigation for the whole UI.
 *
 * The Rust side (src-tauri/src/gamepad.rs) emits `gamepad-action` events.
 * Directions move focus to the nearest focusable element in that direction
 * ("spatial navigation"), so every view works without per-view wiring.
 *
 * Markup hooks:
 * - `data-pad-scope`   on overlay roots: navigation stays inside the topmost one.
 * - `data-pad-default` element focused first when nothing is focused.
 * - `data-pad-card`    focusable card; Y / X click its
 *   `[data-pad-action="favorite"]` / `[data-pad-action="play"]` buttons.
 * - `data-pad-skip`    never focused by the pad.
 * - `role="tab"` + `aria-selected` buttons are switched with LB / RB.
 */

export type PadAction =
  | "up"
  | "down"
  | "left"
  | "right"
  | "confirm"
  | "back"
  | "favorite"
  | "secondary"
  | "prev_tab"
  | "next_tab"
  | "menu"
  | "home";

interface PadEvent {
  action: PadAction;
  repeat: boolean;
}

const FOCUSABLE = [
  "button",
  "a[href]",
  "input:not([type='hidden'])",
  "select",
  "textarea",
  "[role='button']",
  "[role='switch']",
  "[role='tab']",
  "[tabindex]:not([tabindex='-1'])",
].join(",");

const PAD_MODE_CLASS = "pad-mode";

function activeScope(): HTMLElement {
  const scopes = document.querySelectorAll<HTMLElement>("[data-pad-scope]");
  return scopes.length > 0 ? scopes[scopes.length - 1] : document.body;
}

function isVisible(el: HTMLElement): boolean {
  if (el.closest("[data-pad-skip]")) return false;
  if ((el as HTMLButtonElement).disabled) return false;
  const rect = el.getBoundingClientRect();
  if (rect.width < 2 || rect.height < 2) return false;
  const style = getComputedStyle(el);
  if (style.visibility === "hidden" || style.display === "none" || Number(style.opacity) === 0) {
    return false;
  }
  // On-screen elements must not be covered by something else (dropdowns, overlays).
  const cx = rect.left + rect.width / 2;
  const cy = rect.top + rect.height / 2;
  if (cx >= 0 && cy >= 0 && cx <= window.innerWidth && cy <= window.innerHeight) {
    const hit = document.elementFromPoint(cx, cy);
    if (hit && hit !== el && !el.contains(hit) && !hit.contains(el)) return false;
  }
  return true;
}

function candidates(scope: HTMLElement): HTMLElement[] {
  return Array.from(scope.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(isVisible);
}

function currentFocus(scope: HTMLElement): HTMLElement | null {
  const el = document.activeElement as HTMLElement | null;
  if (!el || el === document.body || !scope.contains(el)) return null;
  return el;
}

function focusEl(el: HTMLElement) {
  el.focus({ preventScroll: true });
  el.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
}

function focusDefault(scope: HTMLElement) {
  const preferred = Array.from(scope.querySelectorAll<HTMLElement>("[data-pad-default]")).find(isVisible);
  const first = preferred ?? candidates(scope)[0];
  if (first) focusEl(first);
}

/** Nearest candidate in a direction: distance along the axis plus a penalty
 *  for being off-axis, ignoring anything behind the current element. */
function moveFocus(scope: HTMLElement, dir: "up" | "down" | "left" | "right") {
  const from = currentFocus(scope);
  if (!from) {
    focusDefault(scope);
    return;
  }
  const a = from.getBoundingClientRect();
  const ax = a.left + a.width / 2;
  const ay = a.top + a.height / 2;
  let best: HTMLElement | null = null;
  let bestScore = Infinity;
  for (const el of candidates(scope)) {
    if (el === from || el.contains(from) || from.contains(el)) continue;
    const b = el.getBoundingClientRect();
    const bx = b.left + b.width / 2;
    const by = b.top + b.height / 2;
    let along: number;
    let across: number;
    switch (dir) {
      case "right":
        if (bx <= ax) continue;
        along = Math.max(0, b.left - a.right);
        across = Math.max(a.top, b.top) < Math.min(a.bottom, b.bottom) ? 0 : Math.abs(by - ay);
        break;
      case "left":
        if (bx >= ax) continue;
        along = Math.max(0, a.left - b.right);
        across = Math.max(a.top, b.top) < Math.min(a.bottom, b.bottom) ? 0 : Math.abs(by - ay);
        break;
      case "down":
        if (by <= ay) continue;
        along = Math.max(0, b.top - a.bottom);
        across = Math.max(a.left, b.left) < Math.min(a.right, b.right) ? 0 : Math.abs(bx - ax);
        break;
      default:
        if (by >= ay) continue;
        along = Math.max(0, a.top - b.bottom);
        across = Math.max(a.left, b.left) < Math.min(a.right, b.right) ? 0 : Math.abs(bx - ax);
    }
    const score = along + across * 2.5;
    if (score < bestScore) {
      bestScore = score;
      best = el;
    }
  }
  if (best) focusEl(best);
}

function switchTab(scope: HTMLElement, delta: number) {
  const first = scope.querySelector<HTMLElement>("[role='tab']");
  const group = first?.parentElement;
  if (!group) return;
  const tabs = Array.from(group.querySelectorAll<HTMLElement>(":scope > [role='tab']")).filter(isVisible);
  if (tabs.length === 0) return;
  const current = tabs.findIndex((t) => t.getAttribute("aria-selected") === "true");
  const next = tabs[(Math.max(0, current) + delta + tabs.length) % tabs.length];
  next.click();
  focusEl(next);
}

function clickCardAction(scope: HTMLElement, action: string) {
  const el = currentFocus(scope);
  const card = el?.closest<HTMLElement>("[data-pad-card]");
  card?.querySelector<HTMLElement>(`[data-pad-action='${action}']`)?.click();
}

function pressEscape() {
  const target = (document.activeElement as HTMLElement | null) ?? document.body;
  target.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true }));
}

export function useGamepadNavigation(
  enabled: boolean,
  handlers: { onMenu: () => void; onHome: () => void }
) {
  const handlersRef = useRef(handlers);
  handlersRef.current = handlers;

  useEffect(() => {
    if (!enabled) return;
    const root = document.documentElement;
    const leavePadMode = () => root.classList.remove(PAD_MODE_CLASS);
    window.addEventListener("mousemove", leavePadMode);
    window.addEventListener("mousedown", leavePadMode);

    let disposed = false;
    let unlisten: (() => void) | null = null;
    void listen<PadEvent>("gamepad-action", ({ payload }) => {
      root.classList.add(PAD_MODE_CLASS);
      const scope = activeScope();
      switch (payload.action) {
        case "up":
        case "down":
        case "left":
        case "right":
          moveFocus(scope, payload.action);
          break;
        case "confirm": {
          const el = currentFocus(scope);
          if (el) el.click();
          else focusDefault(scope);
          break;
        }
        case "back":
          pressEscape();
          break;
        case "favorite":
          clickCardAction(scope, "favorite");
          break;
        case "secondary":
          clickCardAction(scope, "play");
          break;
        case "prev_tab":
          switchTab(scope, -1);
          break;
        case "next_tab":
          switchTab(scope, 1);
          break;
        case "menu":
          handlersRef.current.onMenu();
          break;
        case "home":
          handlersRef.current.onHome();
          break;
      }
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });

    return () => {
      disposed = true;
      unlisten?.();
      leavePadMode();
      window.removeEventListener("mousemove", leavePadMode);
      window.removeEventListener("mousedown", leavePadMode);
    };
  }, [enabled]);
}
