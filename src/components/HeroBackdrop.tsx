import { useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import type { Game, HeroVignette } from "../types";
import { api, resolveImageSrc } from "../lib/tauri";

interface HeroBackdropProps {
  game: Game | null;
  dimmed?: boolean;
  vignette?: HeroVignette;
  reducedMotion?: boolean;
  selectionNonce?: number;
  shuffleImages?: string[];
  customHeroUrl?: string | null;
}

const LAST_BG_BY_GAME = new Map<string, string>();

function pickRandomIndex(pool: string[], excludeUrl?: string): number {
  if (pool.length <= 1) return 0;
  const candidates: number[] = [];
  for (let i = 0; i < pool.length; i += 1) {
    if (!excludeUrl || pool[i] !== excludeUrl) {
      candidates.push(i);
    }
  }
  const list = candidates.length > 0 ? candidates : pool.map((_, i) => i);
  return list[Math.floor(Math.random() * list.length)];
}

export function HeroBackdrop({
  game,
  dimmed = false,
  vignette = "normal",
  reducedMotion = false,
  selectionNonce = 0,
  shuffleImages = [],
  customHeroUrl = null,
}: HeroBackdropProps) {
  const [stage, setStage] = useState<number>(0);
  const [hdStoreUrl, setHdStoreUrl] = useState<string | null>(null);
  const [failedUrls, setFailedUrls] = useState<Set<string>>(new Set());
  const [slideIndex, setSlideIndex] = useState<number>(0);
  const pickedForKeyRef = useRef<string>("");

  const primarySrc = game ? resolveImageSrc(customHeroUrl || game.hero_url) : "";
  const appid = game?.appid ?? null;
  const steamLegacySrc =
    game?.source === "steam" && appid
      ? `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${appid}/library_hero.jpg`
      : "";
  const iconFallbackSrc = game
    ? resolveImageSrc(game.icon_url || game.cover_url)
    : "";

  const selectionKey = `${game?.id ?? "none"}:${selectionNonce}:${customHeroUrl ? "custom" : "auto"}:${shuffleImages.join("|")}`;

  // Reset primary fallback stage cleanly when selected game or custom hero URL changes
  useEffect(() => {
    setStage(0);
    setHdStoreUrl(null);
    setFailedUrls(new Set());
  }, [game?.id, primarySrc, selectionKey]);

  // If primary Steam hero fails (stage === 1), query Store appdetails for HD artwork/screenshot
  useEffect(() => {
    let cancelled = false;
    if (stage !== 1) return;

    if (!appid) {
      setStage(3);
      return;
    }

    void api.getHdBackdrop(appid).then((url) => {
      if (cancelled) return;
      if (url) {
        setHdStoreUrl(url);
      } else {
        setStage(2);
      }
    });

    return () => {
      cancelled = true;
    };
  }, [stage, appid, game?.source]);

  let primaryActiveSrc = "";
  if (game) {
    if (stage === 0) {
      primaryActiveSrc = primarySrc || iconFallbackSrc;
    } else if (stage === 1) {
      primaryActiveSrc = hdStoreUrl ?? "";
    } else if (stage === 2) {
      primaryActiveSrc = steamLegacySrc || iconFallbackSrc;
    } else if (stage === 3) {
      primaryActiveSrc = iconFallbackSrc;
    }
  }

  const slides = useMemo(() => {
    const ordered: string[] = [];
    const seen = new Set<string>();
    const pushIfValid = (raw: string) => {
      const resolved = resolveImageSrc(raw);
      if (!resolved || seen.has(resolved) || failedUrls.has(resolved)) return;
      seen.add(resolved);
      ordered.push(resolved);
    };
    if (shuffleImages.length > 0) {
      for (const selected of shuffleImages) pushIfValid(selected);
    } else if (stage < 4 && primaryActiveSrc) {
      pushIfValid(primaryActiveSrc);
    }
    return ordered;
  }, [primaryActiveSrc, stage, failedUrls, shuffleImages]);

  useEffect(() => {
    if (!game || slides.length <= 1) {
      setSlideIndex(0);
      return;
    }
    if (pickedForKeyRef.current === selectionKey) return;
    pickedForKeyRef.current = selectionKey;
    setSlideIndex(pickRandomIndex(slides, LAST_BG_BY_GAME.get(game.id)));
  }, [game?.id, slides, selectionKey]);
  const safeIdx = slides.length > 0 ? slideIndex % slides.length : 0;
  const activeSrc = slides[safeIdx] ?? "";

  useEffect(() => {
    if (game?.id && activeSrc) {
      LAST_BG_BY_GAME.set(game.id, activeSrc);
    }
  }, [game?.id, activeSrc]);

  // Shuffle only the wallpapers explicitly selected for this game.
  useEffect(() => {
    if (dimmed || shuffleImages.length <= 1 || slides.length <= 1) return;
    const timer = window.setInterval(() => {
      setSlideIndex((prev) => pickRandomIndex(slides, slides[prev]));
    }, 8000);
    return () => window.clearInterval(timer);
  }, [dimmed, slides, shuffleImages.length]);
  // Preload upcoming slide so transitions stay instant and flicker-free
  useEffect(() => {
    if (slides.length <= 1) return;
    const nextUrl = slides[(safeIdx + 1) % slides.length];
    if (!nextUrl) return;
    const preload = new Image();
    preload.src = nextUrl;
  }, [slides, safeIdx]);

  const handleImageError = () => {
    if (shuffleImages.length > 0 && activeSrc) {
      setFailedUrls((prev) => new Set(prev).add(activeSrc));
      setSlideIndex(0);
      return;
    }
    if (activeSrc && safeIdx > 0) {
      setFailedUrls((prev) => {
        const next = new Set(prev);
        next.add(activeSrc);
        return next;
      });
      setSlideIndex((prev) => prev + 1);
      return;
    }
    if (stage === 0) {
      setStage(game?.source === "steam" && appid ? 1 : 3);
    } else if (stage === 1) {
      setStage(2);
    } else if (stage === 2) {
      setStage(3);
    } else {
      setStage(4);
    }
  };

  const vignetteClasses =
    vignette === "light"
      ? {
          horiz: "from-black/70 via-black/25 to-black/25",
          bottom: "from-black/75 via-black/30 to-transparent",
          top: "from-black/35 via-transparent to-transparent",
        }
      : vignette === "dark"
        ? {
            horiz: "from-black/95 via-black/50 to-black/55",
            bottom: "from-black/95 via-black/55 to-transparent",
            top: "from-black/55 via-transparent to-transparent",
          }
        : {
            horiz: "from-black/85 via-black/35 to-black/40",
            bottom: "from-black/90 via-black/40 to-transparent",
            top: "from-black/45 via-transparent to-transparent",
          };

  return (
    <div className="absolute inset-0 overflow-hidden bg-zinc-950 pointer-events-none">
      <AnimatePresence initial={false}>
        {game && activeSrc ? (
          <motion.img
            key={`${game.id}-${activeSrc}`}
            src={activeSrc}
            alt={game.name}
            initial={{ opacity: 0, scale: reducedMotion ? 1 : 1.04 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0 }}
            transition={{
              duration: reducedMotion ? 0.25 : 1.15,
              ease: [0.22, 1, 0.36, 1],
            }}
            onError={handleImageError}
            className="absolute inset-0 w-full h-full object-cover object-center"
          />
        ) : (
          <motion.div
            key="fallback-gradient"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.3 }}
            className="absolute inset-0 bg-[radial-gradient(ellipse_at_top_right,_rgba(56,189,248,0.18),_transparent_55%),radial-gradient(ellipse_at_bottom_left,_rgba(16,185,129,0.14),_transparent_50%),linear-gradient(135deg,#09090b_0%,#18181b_55%,#09090b_100%)]"
          />
        )}
      </AnimatePresence>

      {/* Reinforced directional gradients securing UI legibility over vivid artwork */}
      <div className={`absolute inset-0 bg-gradient-to-r ${vignetteClasses.horiz}`} />
      <div className={`absolute inset-0 bg-gradient-to-t ${vignetteClasses.bottom}`} />
      <div className={`absolute inset-0 bg-gradient-to-b ${vignetteClasses.top}`} />

      {dimmed && (
        <div className="absolute inset-0 bg-black/55 backdrop-blur-md transition-opacity duration-300" />
      )}
    </div>
  );
}
