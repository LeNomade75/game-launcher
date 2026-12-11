import { useEffect, useRef } from "react";

type Direction = "up" | "down" | "left" | "right";
type Action = Direction | "confirm" | "back" | "favorite" | "secondary" | "prev_tab" | "next_tab" | "menu";

const FOCUSABLE = [
  "button:not([disabled])",
  "a[href]",
  "input:not([type='hidden']):not([disabled])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  "[role='button']:not([aria-disabled='true'])",
  "[role='switch']:not([aria-disabled='true'])",
  "[role='tab']:not([aria-disabled='true'])",
  "[tabindex]:not([tabindex='-1'])",
].join(",");

function visible(el: HTMLElement): boolean {
  if (el.closest("[data-pad-skip]")) return false;
  const rect = el.getBoundingClientRect();
  if (rect.width < 2 || rect.height < 2) return false;
  const style = getComputedStyle(el);
  return style.display !== "none" && style.visibility !== "hidden" && Number(style.opacity) !== 0;
}

function focusable(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(visible);
}

function focusElement(el: HTMLElement) {
  el.focus({ preventScroll: true });
  el.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
}

function navigate(direction: Direction) {
  const current = document.activeElement as HTMLElement | null;
  const libraryCards = Array.from(
    document.querySelectorAll<HTMLElement>("[data-pad-library-card]")
  ).filter(visible);

  // In the library, move between game covers/rows as a single navigation grid.
  // Ignore the nested favorite/play buttons until the user tabs into them.
  if (libraryCards.length > 0 && (
    current?.hasAttribute("data-pad-library-card") ||
    current?.closest("[data-pad-library-card]") ||
    !current || !focusable().includes(current)
  )) {
    if (!current || !libraryCards.includes(current)) {
      focusElement(libraryCards[0]);
      return;
    }
    const a = current.getBoundingClientRect();
    const ax = a.left + a.width / 2;
    const ay = a.top + a.height / 2;
    let best: HTMLElement | null = null;
    let bestScore = Infinity;
    for (const el of libraryCards) {
      if (el === current) continue;
      const b = el.getBoundingClientRect();
      const bx = b.left + b.width / 2;
      const by = b.top + b.height / 2;
      let along = 0;
      let across = 0;
      if (direction === "right") {
        if (bx <= ax) continue;
        along = Math.max(0, b.left - a.right);
        across = Math.abs(by - ay);
      } else if (direction === "left") {
        if (bx >= ax) continue;
        along = Math.max(0, a.left - b.right);
        across = Math.abs(by - ay);
      } else if (direction === "down") {
        if (by <= ay) continue;
        along = Math.max(0, b.top - a.bottom);
        across = Math.abs(bx - ax);
      } else {
        if (by >= ay) continue;
        along = Math.max(0, a.top - b.bottom);
        across = Math.abs(bx - ax);
      }
      const score = along + across * 2.2;
      if (score < bestScore) { best = el; bestScore = score; }
    }
    if (best) {
      focusElement(best);
      return;
    }

    // At the edge of the poster grid, allow navigation to surrounding controls
    // (filters, search, left navigation dock) instead of trapping focus in cards.
    const surrounding = focusable().filter(
      (el) => !el.hasAttribute("data-pad-library-card") && !el.closest("[data-pad-library-card]")
    );
    const origin = current?.getBoundingClientRect();
    if (origin) {
      const ax = origin.left + origin.width / 2;
      const ay = origin.top + origin.height / 2;
      let outsideBest: HTMLElement | null = null;
      let outsideScore = Infinity;
      for (const el of surrounding) {
        const rect = el.getBoundingClientRect();
        const bx = rect.left + rect.width / 2;
        const by = rect.top + rect.height / 2;
        let along = 0;
        let across = 0;
        if (direction === "right") {
          if (bx <= ax) continue;
          along = Math.max(0, rect.left - origin.right);
          across = Math.abs(by - ay);
        } else if (direction === "left") {
          if (bx >= ax) continue;
          along = Math.max(0, origin.left - rect.right);
          across = Math.abs(by - ay);
        } else if (direction === "down") {
          if (by <= ay) continue;
          along = Math.max(0, rect.top - origin.bottom);
          across = Math.abs(bx - ax);
        } else {
          if (by >= ay) continue;
          along = Math.max(0, origin.top - rect.bottom);
          across = Math.abs(bx - ax);
        }
        const score = along + across * 2.2;
        if (score < outsideScore) {
          outsideBest = el;
          outsideScore = score;
        }
      }
      if (outsideBest) focusElement(outsideBest);
    }
    return;
  }

  const items = focusable();
  if (!current || !items.includes(current)) {
    const preferred = items.find((el) => el.hasAttribute("data-pad-default"));
    if (preferred ?? items[0]) focusElement((preferred ?? items[0])!);
    return;
  }
  const a = current.getBoundingClientRect();
  const ax = a.left + a.width / 2;
  const ay = a.top + a.height / 2;
  let best: HTMLElement | null = null;
  let bestScore = Infinity;
  for (const el of items) {
    if (el === current || el.contains(current) || current.contains(el)) continue;
    const b = el.getBoundingClientRect();
    const bx = b.left + b.width / 2;
    const by = b.top + b.height / 2;
    let along = 0;
    let across = 0;
    if (direction === "right") {
      if (bx <= ax) continue;
      along = Math.max(0, b.left - a.right);
      across = Math.abs(by - ay);
    } else if (direction === "left") {
      if (bx >= ax) continue;
      along = Math.max(0, a.left - b.right);
      across = Math.abs(by - ay);
    } else if (direction === "down") {
      if (by <= ay) continue;
      along = Math.max(0, b.top - a.bottom);
      across = Math.abs(bx - ax);
    } else {
      if (by >= ay) continue;
      along = Math.max(0, a.top - b.bottom);
      across = Math.abs(bx - ax);
    }
    const score = along + across * 2.2;
    if (score < bestScore) { best = el; bestScore = score; }
  }
  if (best) focusElement(best);
}

function scrollWithRightStick(axis: number) {
  if (Math.abs(axis) < 0.18) return;
  const current = document.activeElement as HTMLElement | null;
  let target: HTMLElement | null = current;
  while (target && target !== document.body && target !== document.documentElement) {
    const style = getComputedStyle(target);
    if (/(auto|scroll)/.test(style.overflowY) && target.scrollHeight > target.clientHeight + 2) break;
    target = target.parentElement;
  }
  if (!target || target === document.body || target === document.documentElement) {
    const candidates = Array.from(document.querySelectorAll<HTMLElement>("*")).filter((el) => {
      if (!visible(el)) return false;
      const style = getComputedStyle(el);
      return /(auto|scroll)/.test(style.overflowY) && el.scrollHeight > el.clientHeight + 2;
    });
    target = candidates.sort((a, b) => (b.clientHeight * b.clientWidth) - (a.clientHeight * a.clientWidth))[0] ?? null;
  }
  const amount = Math.sign(axis) * Math.max(3, Math.abs(axis) * 22);
  if (target) target.scrollTop += amount;
  else window.scrollBy(0, amount);
}

function switchLibraryFilter(delta: number): boolean {
  const filters = Array.from(
    document.querySelectorAll<HTMLElement>("[data-pad-library-filter]:not([disabled])")
  ).filter(visible);
  if (!filters.length) return false;
  const current = filters.findIndex((filter) => filter.getAttribute("aria-pressed") === "true");
  const next = filters[(Math.max(0, current) + delta + filters.length) % filters.length];
  next.click();
  focusElement(next);
  return true;
}

function switchTab(delta: number) {
  const tabs = Array.from(document.querySelectorAll<HTMLElement>("[role='tab']:not([disabled])")).filter(visible);
  if (!tabs.length) return;
  const current = tabs.findIndex((tab) => tab.getAttribute("aria-selected") === "true");
  const next = tabs[(Math.max(0, current) + delta + tabs.length) % tabs.length];
  next.click();
  focusElement(next);
}

function dispatch(
  action: Action,
  onMenu: () => void,
  onHeroNavigate?: (delta: number) => boolean
) {
  if (["up", "down", "left", "right"].includes(action)) navigate(action as Direction);
  else if (action === "confirm") (document.activeElement as HTMLElement | null)?.click();
  else if (action === "back") {
    (document.activeElement as HTMLElement | null)?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true })
    );
  } else if (action === "prev_tab") {
    if (!onHeroNavigate?.(-1) && !switchLibraryFilter(-1)) switchTab(-1);
  } else if (action === "next_tab") {
    if (!onHeroNavigate?.(1) && !switchLibraryFilter(1)) switchTab(1);
  } else if (action === "menu") onMenu();
  else if (action === "favorite" || action === "secondary") {
    const card = (document.activeElement as HTMLElement | null)?.closest<HTMLElement>("[data-pad-card]");
    card?.querySelector<HTMLElement>(`[data-pad-action='${action === "favorite" ? "favorite" : "play"}']`)?.click();
  }
}

/** Standard Gamepad API mapping works with Xbox, PlayStation and Switch Pro pads. */
export function useGamepadNavigation(
  enabled: boolean,
  onMenu: () => void,
  onHeroNavigate?: (delta: number) => boolean
) {
  const menuRef = useRef(onMenu);
  menuRef.current = onMenu;
  const heroNavigateRef = useRef(onHeroNavigate);
  heroNavigateRef.current = onHeroNavigate;

  useEffect(() => {
    if (!enabled || typeof navigator.getGamepads !== "function") return;
    let frame = 0;
    let previous = new Map<number, boolean>();
    let heldDirection: { action: Direction; started: number; last: number } | null = null;
    let disposed = false;
    const root = document.documentElement;
    const clearPadMode = () => root.classList.remove("pad-mode");
    window.addEventListener("mousemove", clearPadMode);
    window.addEventListener("mousedown", clearPadMode);

    const act = (action: Action) => {
      root.classList.add("pad-mode");
      dispatch(
        action,
        () => menuRef.current(),
        (delta) => heroNavigateRef.current?.(delta) ?? false
      );
    };

    const tick = (now: number) => {
      if (disposed) return;
      if (!document.hasFocus()) {
        previous = new Map();
        heldDirection = null;
        frame = requestAnimationFrame(tick);
        return;
      }

      const pads = navigator.getGamepads();
      const pad = Array.from(pads).find(
        (candidate) =>
          candidate?.connected &&
          (candidate.mapping === "standard" || candidate.buttons.length >= 16)
      );

      if (pad) {
        const pressed = (index: number) => Boolean(pad.buttons[index]?.pressed);
        const buttonActions: Array<[number, Action]> = [
          [0, "confirm"],
          [1, "back"],
          [3, "favorite"],
          [2, "secondary"],
          [4, "prev_tab"],
          [5, "next_tab"],
          [9, "menu"],
        ];

        for (const [index, action] of buttonActions) {
          const down = pressed(index);
          if (down && !previous.get(index)) act(action);
          previous.set(index, down);
        }

        // Standard Gamepad mapping: right stick vertical axis is axes[3].
        scrollWithRightStick(pad.axes[3] ?? 0);

        let direction: Direction | null = null;
        if (pressed(12)) direction = "up";
        else if (pressed(13)) direction = "down";
        else if (pressed(14)) direction = "left";
        else if (pressed(15)) direction = "right";
        else {
          const x = pad.axes[0] ?? 0;
          const y = pad.axes[1] ?? 0;
          if (Math.max(Math.abs(x), Math.abs(y)) > 0.55) {
            direction =
              Math.abs(x) > Math.abs(y)
                ? x > 0 ? "right" : "left"
                : y > 0 ? "down" : "up";
          }
        }

        if (direction !== heldDirection?.action) {
          heldDirection = direction
            ? { action: direction, started: now, last: now }
            : null;
          if (direction) act(direction);
        } else if (
          heldDirection &&
          now - heldDirection.started > 380 &&
          now - heldDirection.last > 145
        ) {
          heldDirection.last = now;
          act(heldDirection.action);
        }
      } else {
        previous = new Map();
        heldDirection = null;
      }

      frame = requestAnimationFrame(tick);
    };

    frame = requestAnimationFrame(tick);
    return () => {
      disposed = true;
      cancelAnimationFrame(frame);
      clearPadMode();
      window.removeEventListener("mousemove", clearPadMode);
      window.removeEventListener("mousedown", clearPadMode);
    };
  }, [enabled]);
}
