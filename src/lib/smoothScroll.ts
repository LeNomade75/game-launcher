interface ScrollState {
  current: number;
  target: number;
  lastApplied: number;
  rafId: number | null;
  lastTime: number;
}

function findScrollableAncestor(
  start: HTMLElement | null,
  deltaY: number
): HTMLElement | null {
  let node: HTMLElement | null = start;
  while (node && node !== document.documentElement && node !== document.body) {
    const style = window.getComputedStyle(node);
    const overflowY = style.overflowY;
    if (
      (overflowY === "auto" || overflowY === "scroll" || overflowY === "overlay") &&
      node.scrollHeight > node.clientHeight + 2
    ) {
      const atTop = node.scrollTop <= 0.5;
      const atBottom = node.scrollTop + node.clientHeight >= node.scrollHeight - 0.5;
      if ((deltaY < 0 && !atTop) || (deltaY > 0 && !atBottom)) {
        return node;
      }
    }
    node = node.parentElement;
  }

  const docEl = document.scrollingElement as HTMLElement | null;
  if (docEl && docEl.scrollHeight > docEl.clientHeight + 2) {
    return docEl;
  }
  return null;
}

export function installSmoothWheelScroll(enabled: boolean): () => void {
  if (!enabled || typeof window === "undefined") {
    return () => {};
  }

  const states = new WeakMap<HTMLElement, ScrollState>();
  const activeElements = new Set<HTMLElement>();

  const stopAnimation = (el: HTMLElement) => {
    const st = states.get(el);
    if (st && st.rafId !== null) {
      cancelAnimationFrame(st.rafId);
      st.rafId = null;
    }
    activeElements.delete(el);
  };

  const stopAll = () => {
    for (const el of Array.from(activeElements)) {
      stopAnimation(el);
    }
  };

  const step = (el: HTMLElement, now: number) => {
    const st = states.get(el);
    if (!st) {
      activeElements.delete(el);
      return;
    }

    // Abort gently if another mechanism (chevron scroll, scrollIntoView, etc.) moved scrollTop
    if (Math.abs(el.scrollTop - st.lastApplied) > 6) {
      st.rafId = null;
      activeElements.delete(el);
      return;
    }

    const dt = Math.min((now - st.lastTime) / 1000, 0.05);
    st.lastTime = now;

    const maxScroll = Math.max(0, el.scrollHeight - el.clientHeight);
    st.target = Math.max(0, Math.min(maxScroll, st.target));

    const alpha = 1 - Math.exp(-12 * dt);
    const diff = st.target - st.current;

    if (Math.abs(diff) < 0.35) {
      st.current = st.target;
      el.scrollTo({ top: st.current, behavior: "instant" as ScrollBehavior });
      st.lastApplied = el.scrollTop;
      st.rafId = null;
      activeElements.delete(el);
      return;
    }

    st.current += diff * alpha;
    el.scrollTo({ top: st.current, behavior: "instant" as ScrollBehavior });
    st.lastApplied = el.scrollTop;
    st.rafId = requestAnimationFrame((ts) => step(el, ts));
  };

  const onWheel = (e: WheelEvent) => {
    if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.shiftKey) return;
    if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
    if (e.deltaY === 0) return;

    const targetEl = findScrollableAncestor(e.target as HTMLElement | null, e.deltaY);
    if (!targetEl) return;

    e.preventDefault();

    let deltaPx = e.deltaY;
    if (e.deltaMode === 1) {
      deltaPx *= 36;
    } else if (e.deltaMode === 2) {
      deltaPx *= targetEl.clientHeight * 0.85;
    }

    const maxScroll = Math.max(0, targetEl.scrollHeight - targetEl.clientHeight);
    let st = states.get(targetEl);

    if (!st || st.rafId === null) {
      st = {
        current: targetEl.scrollTop,
        target: targetEl.scrollTop,
        lastApplied: targetEl.scrollTop,
        rafId: null,
        lastTime: performance.now(),
      };
      states.set(targetEl, st);
    }

    st.target = Math.max(0, Math.min(maxScroll, st.target + deltaPx));

    if (st.rafId === null) {
      st.lastTime = performance.now();
      activeElements.add(targetEl);
      st.rafId = requestAnimationFrame((ts) => step(targetEl, ts));
    }
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (
      e.key === "PageUp" ||
      e.key === "PageDown" ||
      e.key === "Home" ||
      e.key === "End" ||
      e.key === "ArrowUp" ||
      e.key === "ArrowDown"
    ) {
      stopAll();
    }
  };

  window.addEventListener("wheel", onWheel, { passive: false });
  window.addEventListener("keydown", onKeyDown, { passive: true });
  window.addEventListener("pointerdown", stopAll, { passive: true });

  return () => {
    window.removeEventListener("wheel", onWheel);
    window.removeEventListener("keydown", onKeyDown);
    window.removeEventListener("pointerdown", stopAll);
    stopAll();
  };
}
