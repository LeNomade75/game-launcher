import type { Variants } from "framer-motion";

/**
 * Fade for full-screen overlays. `custom` (set on AnimatePresence) is true when one overlay
 * replaces another: the new one appears fully opaque and the old one is dropped at once,
 * so the hero screen underneath never shows through between them.
 */
export const OVERLAY_FADE: Variants = {
  hidden: (instant: boolean) => ({ opacity: instant ? 1 : 0 }),
  shown: { opacity: 1, transition: { duration: 0.2 } },
  // Captures hides its grid behind the full-screen preview; one motion owner, no CSS opacity fight
  preview: { opacity: 0, transition: { duration: 0.15 } },
  leave: (instant: boolean) => ({
    opacity: instant ? 1 : 0,
    transition: { duration: instant ? 0 : 0.2 },
  }),
};
