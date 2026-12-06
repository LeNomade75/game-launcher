import { useCallback, useEffect, useRef, useState } from "react";
import {
  Check,
  Maximize,
  Minimize,
  Pause,
  Play,
  Volume2,
  VolumeX,
} from "lucide-react";
import type { ClipMarker } from "../types";
import { useI18n } from "../lib/i18n";

interface CustomVideoPlayerProps {
  src: string;
  markers?: ClipMarker[];
  speed?: number;
  loop?: boolean;
  trimMode?: boolean;
  onTrimModeChange?: (next: boolean) => void;
  onTimeUpdate?: (timeSec: number) => void;
  onTrimClip?: (startSec: number, endSec: number) => Promise<void>;
}

function formatClock(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return "0:00";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${String(s).padStart(2, "0")}`;
}

function formatRemaining(currentSec: number, totalSec: number): string {
  const rem = Math.max(0, Math.round(totalSec - currentSec));
  return `-${formatClock(rem)}`;
}

export function CustomVideoPlayer({
  src,
  markers = [],
  speed = 1,
  loop = true,
  trimMode = false,
  onTrimModeChange,
  onTimeUpdate,
  onTrimClip,
}: CustomVideoPlayerProps) {
  const { pick } = useI18n();
  const containerRef = useRef<HTMLDivElement>(null);
  const videoRef = useRef<HTMLVideoElement>(null);
  const barRef = useRef<HTMLDivElement>(null);
  const volBarRef = useRef<HTMLDivElement>(null);

  const [playing, setPlaying] = useState(true);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [volume, setVolume] = useState(0.85);
  const [muted, setMuted] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);
  const [controlsVisible, setControlsVisible] = useState(true);
  const [volOpen, setVolOpen] = useState(false);
  const [hoverTime, setHoverTime] = useState<{ pct: number; sec: number } | null>(
    null
  );
  const [hoveredMarkerIdx, setHoveredMarkerIdx] = useState<number | null>(null);

  const [trimStart, setTrimStart] = useState(0);
  const [trimEnd, setTrimEnd] = useState(0);
  const [draggingHandle, setDraggingHandle] = useState<
    "start" | "end" | "seek" | null
  >(null);
  const [draggingVol, setDraggingVol] = useState(false);
  const [trimming, setTrimming] = useState(false);

  const idleTimer = useRef<number | null>(null);

  const bumpIdle = useCallback(() => {
    setControlsVisible(true);
    if (idleTimer.current) window.clearTimeout(idleTimer.current);
    idleTimer.current = window.setTimeout(() => {
      if (videoRef.current && !videoRef.current.paused) {
        setControlsVisible(false);
      }
    }, 2600);
  }, []);

  useEffect(() => {
    setCurrentTime(0);
    setDuration(0);
    setPlaying(true);
  }, [src]);

  useEffect(() => {
    if (videoRef.current) {
      videoRef.current.playbackRate = speed;
    }
  }, [speed]);

  useEffect(() => {
    if (trimMode && duration > 0 && trimEnd <= trimStart) {
      setTrimStart(0);
      setTrimEnd(duration);
    }
  }, [trimMode, duration, trimStart, trimEnd]);

  useEffect(() => {
    const onFs = () => setFullscreen(Boolean(document.fullscreenElement));
    document.addEventListener("fullscreenchange", onFs);
    return () => document.removeEventListener("fullscreenchange", onFs);
  }, []);

  const togglePlay = useCallback(() => {
    const v = videoRef.current;
    if (!v) return;
    if (v.paused) void v.play();
    else v.pause();
    bumpIdle();
  }, [bumpIdle]);

  const skipBy = useCallback(
    (delta: number) => {
      const v = videoRef.current;
      if (!v) return;
      const next = Math.max(0, Math.min(v.duration || 0, v.currentTime + delta));
      v.currentTime = next;
      setCurrentTime(next);
      onTimeUpdate?.(next);
      bumpIdle();
    },
    [bumpIdle, onTimeUpdate]
  );

  const stepFrame = useCallback(
    (dir: -1 | 1) => {
      const v = videoRef.current;
      if (!v) return;
      if (!v.paused) v.pause();
      const next = Math.max(
        0,
        Math.min(v.duration || 0, v.currentTime + dir * (1 / 60))
      );
      v.currentTime = next;
      setCurrentTime(next);
      onTimeUpdate?.(next);
      bumpIdle();
    },
    [bumpIdle, onTimeUpdate]
  );

  const toggleMute = useCallback(() => {
    const v = videoRef.current;
    if (!v) return;
    v.muted = !v.muted;
    setMuted(v.muted);
    bumpIdle();
  }, [bumpIdle]);

  const toggleFullscreen = useCallback(() => {
    const el = containerRef.current;
    if (!el) return;
    if (document.fullscreenElement) void document.exitFullscreen();
    else void el.requestFullscreen();
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        e.target instanceof HTMLInputElement ||
        e.target instanceof HTMLTextAreaElement
      ) {
        return;
      }
      if (e.code === "Space") {
        e.preventDefault();
        togglePlay();
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        skipBy(-5);
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        skipBy(5);
      } else if (e.key === "," || e.key === ";") {
        e.preventDefault();
        stepFrame(-1);
      } else if (e.key === "." || e.key === ":") {
        e.preventDefault();
        stepFrame(1);
      } else if (e.key.toLowerCase() === "i" && duration > 0) {
        e.preventDefault();
        onTrimModeChange?.(true);
        setTrimStart(Math.min(currentTime, trimEnd - 0.5));
      } else if (e.key.toLowerCase() === "o" && duration > 0) {
        e.preventDefault();
        onTrimModeChange?.(true);
        setTrimEnd(Math.max(currentTime, trimStart + 0.5));
      } else if (e.key.toLowerCase() === "m") {
        toggleMute();
      } else if (e.key.toLowerCase() === "f") {
        toggleFullscreen();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    togglePlay,
    skipBy,
    stepFrame,
    toggleMute,
    toggleFullscreen,
    currentTime,
    duration,
    trimStart,
    trimEnd,
    onTrimModeChange,
  ]);

  useEffect(() => {
    if (!draggingHandle) return;
    const onMove = (e: MouseEvent) => {
      const bar = barRef.current;
      const v = videoRef.current;
      if (!bar || !duration) return;
      const rect = bar.getBoundingClientRect();
      const pct = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
      const sec = pct * duration;

      if (draggingHandle === "seek" && v) {
        v.currentTime = sec;
        setCurrentTime(sec);
        onTimeUpdate?.(sec);
      } else if (draggingHandle === "start") {
        const clamped = Math.min(sec, Math.max(0, trimEnd - 0.5));
        setTrimStart(clamped);
        if (v) v.currentTime = clamped;
      } else if (draggingHandle === "end") {
        const clamped = Math.max(sec, Math.min(duration, trimStart + 0.5));
        setTrimEnd(clamped);
        if (v) v.currentTime = clamped;
      }
    };
    const onUp = () => setDraggingHandle(null);
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [draggingHandle, duration, trimStart, trimEnd, onTimeUpdate]);

  const applyVolumeFromClientX = useCallback((clientX: number) => {
    const bar = volBarRef.current;
    if (!bar) return;
    const rect = bar.getBoundingClientRect();
    const val = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    setVolume(val);
    setMuted(val === 0);
    if (videoRef.current) {
      videoRef.current.volume = val;
      videoRef.current.muted = val === 0;
    }
  }, []);

  useEffect(() => {
    if (!draggingVol) return;
    const onMove = (e: MouseEvent) => applyVolumeFromClientX(e.clientX);
    const onUp = () => setDraggingVol(false);
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [draggingVol, applyVolumeFromClientX]);

  const seekTo = (sec: number) => {
    if (!videoRef.current || !duration) return;
    const clamped = Math.max(0, Math.min(duration, sec));
    videoRef.current.currentTime = clamped;
    setCurrentTime(clamped);
    onTimeUpdate?.(clamped);
    bumpIdle();
  };

  const handleExportTrim = async () => {
    if (!onTrimClip) return;
    setTrimming(true);
    try {
      await onTrimClip(trimStart, trimEnd);
      onTrimModeChange?.(false);
    } finally {
      setTrimming(false);
    }
  };

  const progressPct = duration > 0 ? (currentTime / duration) * 100 : 0;
  const trimStartPct = duration > 0 ? (trimStart / duration) * 100 : 0;
  const trimEndPct = duration > 0 ? (trimEnd / duration) * 100 : 100;
  const showControls =
    controlsVisible || !playing || trimMode || Boolean(draggingHandle) || volOpen;

  return (
    <div
      ref={containerRef}
      onMouseMove={bumpIdle}
      onMouseLeave={() => {
        if (playing && !draggingHandle && !draggingVol && !volOpen) {
          setControlsVisible(false);
        }
      }}
      className="relative flex-1 min-h-0 w-full rounded-2xl overflow-hidden bg-black/50 backdrop-blur-xl ring-1 ring-white/[0.1] flex items-center justify-center group select-none shadow-[0_24px_64px_rgba(0,0,0,0.55)]"
    >
      <video
        ref={videoRef}
        src={src}
        autoPlay
        loop={loop}
        playsInline
        onClick={togglePlay}
        onPlay={() => setPlaying(true)}
        onPause={() => {
          setPlaying(false);
          setControlsVisible(true);
        }}
        onLoadedMetadata={(e) => {
          const v = e.currentTarget;
          const d = v.duration || 0;
          setDuration(d);
          setTrimStart(0);
          setTrimEnd(d);
          v.volume = volume;
          v.muted = muted;
          v.playbackRate = speed;
        }}
        onTimeUpdate={(e) => {
          const t = e.currentTarget.currentTime;
          setCurrentTime(t);
          onTimeUpdate?.(t);
          if (trimMode && trimEnd > trimStart && t >= trimEnd) {
            e.currentTarget.currentTime = trimStart;
          }
        }}
        className="w-full h-full object-contain bg-transparent cursor-pointer"
      />

      {/* Discreet Frosted Glass Center Play Button when paused */}
      {!playing && (
        <button
          onClick={togglePlay}
          aria-label={pick("Lire", "Play", "Reproducir", "Abspielen")}
          className="absolute inset-0 flex items-center justify-center bg-black/15 backdrop-blur-[2px] transition"
        >
          <span className="w-16 h-16 rounded-full bg-white/85 backdrop-blur-xl border border-white/40 text-zinc-950 flex items-center justify-center shadow-2xl hover:scale-105 transition-transform">
            <Play className="w-7 h-7 fill-current ml-1" />
          </span>
        </button>
      )}

      {/* Optional Frosted Glass Trim Export Pill (appears ONLY when Découper is toggled on) */}
      {trimMode && duration > 0 && (
        <div className="absolute inset-x-4 bottom-20 z-30 flex items-center justify-between gap-3 px-4 py-2 rounded-full bg-black/55 backdrop-blur-2xl border border-white/15 text-xs shadow-xl">
          <div className="flex items-center gap-2.5 font-mono text-[11px] text-white/90 tabular-nums">
            <span className="text-white/50 font-sans">
              {pick("Découpe :", "Trim:", "Recorte:", "Schnitt:")}
            </span>
            <span>
              {formatClock(trimStart)} → {formatClock(trimEnd)}
            </span>
            <span className="text-white/55">
              ({(trimEnd - trimStart).toFixed(1)}s)
            </span>
          </div>

          <button
            onClick={() => void handleExportTrim()}
            disabled={trimming}
            className="inline-flex items-center gap-1.5 px-3.5 h-7 rounded-full bg-white text-zinc-950 font-semibold text-[11px] hover:bg-zinc-100 transition disabled:opacity-50"
          >
            <Check className="w-3 h-3" />
            <span>
              {trimming
                ? pick("Export...", "Exporting...", "Exportando...", "Exportiere...")
                : pick(
                    "Exporter la découpe",
                    "Export trim",
                    "Exportar recorte",
                    "Schnitt exportieren"
                  )}
            </span>
          </button>
        </div>
      )}

      {/* Floating Frosted Glassmorphism Bottom Control Capsule */}
      <div
        className={`absolute inset-x-0 bottom-0 z-20 pointer-events-none transition-all duration-200 ${
          showControls ? "opacity-100 translate-y-0" : "opacity-0 translate-y-2"
        }`}
      >
        <div className="pointer-events-auto mx-4 mb-4 px-4 py-2.5 rounded-full bg-black/45 backdrop-blur-2xl border border-white/15 shadow-[0_12px_36px_rgba(0,0,0,0.45)] flex items-center gap-3.5">
          {/* Play / Pause */}
          <button
            onClick={togglePlay}
            title={
              playing
                ? pick(
                    "Pause (Espace)",
                    "Pause (Space)",
                    "Pausa (Espacio)",
                    "Pause (Leertaste)"
                  )
                : pick(
                    "Lire (Espace)",
                    "Play (Space)",
                    "Reproducir (Espacio)",
                    "Abspielen (Leertaste)"
                  )
            }
            className="w-7 h-7 rounded-full flex items-center justify-center text-white/95 hover:text-white hover:scale-110 transition shrink-0"
          >
            {playing ? (
              <Pause className="w-4 h-4 fill-current" />
            ) : (
              <Play className="w-4 h-4 fill-current ml-0.5" />
            )}
          </button>

          {/* Volume + Clean Hover Slider */}
          <div
            className="relative flex items-center gap-1.5 shrink-0"
            onMouseEnter={() => setVolOpen(true)}
            onMouseLeave={() => {
              if (!draggingVol) setVolOpen(false);
            }}
          >
            <button
              onClick={toggleMute}
              title={pick("Muet (M)", "Mute (M)", "Silenciar (M)", "Stumm (M)")}
              className="w-7 h-7 rounded-full flex items-center justify-center text-white/90 hover:text-white transition"
            >
              {muted || volume === 0 ? (
                <VolumeX className="w-4 h-4" strokeWidth={2} />
              ) : (
                <Volume2 className="w-4 h-4" strokeWidth={2} />
              )}
            </button>

            <div
              className={`overflow-hidden transition-all duration-200 flex items-center ${
                volOpen || draggingVol ? "w-16 opacity-100" : "w-0 opacity-0"
              }`}
            >
              <div
                ref={volBarRef}
                onMouseDown={(e) => {
                  applyVolumeFromClientX(e.clientX);
                  setDraggingVol(true);
                }}
                className="w-16 h-5 flex items-center cursor-pointer px-0.5"
              >
                <div className="w-full h-1.5 rounded-full bg-white/30 overflow-hidden">
                  <div
                    className="h-full bg-white rounded-full"
                    style={{ width: `${(muted ? 0 : volume) * 100}%` }}
                  />
                </div>
              </div>
            </div>
          </div>

          {/* Elapsed Time (0:02) */}
          <span className="text-xs font-medium text-white/95 tabular-nums shrink-0 min-w-[34px]">
            {formatClock(currentTime)}
          </span>

          {/* Pill Scrubber Track */}
          <div
            ref={barRef}
            onMouseDown={(e) => {
              if (!duration || !barRef.current) return;
              const rect = barRef.current.getBoundingClientRect();
              const pct = Math.max(
                0,
                Math.min(1, (e.clientX - rect.left) / rect.width)
              );
              seekTo(pct * duration);
              setDraggingHandle("seek");
            }}
            onMouseMove={(e) => {
              if (!barRef.current || !duration) return;
              const rect = barRef.current.getBoundingClientRect();
              const pct = Math.max(
                0,
                Math.min(1, (e.clientX - rect.left) / rect.width)
              );
              setHoverTime({ pct, sec: pct * duration });
            }}
            onMouseLeave={() => {
              setHoverTime(null);
              setHoveredMarkerIdx(null);
            }}
            className="relative flex-1 h-6 flex items-center cursor-pointer group/scrubber"
          >
            <div className="relative w-full h-2 rounded-full bg-white/30 overflow-hidden">
              {trimMode && (
                <div
                  className="absolute inset-y-0 bg-white/40 rounded-full"
                  style={{
                    left: `${trimStartPct}%`,
                    width: `${Math.max(0, trimEndPct - trimStartPct)}%`,
                  }}
                />
              )}
              <div
                className="h-full bg-white rounded-full"
                style={{ width: `${progressPct}%` }}
              />
            </div>

            {/* Subtle Clickable Timeline Markers */}
            {duration > 0 &&
              markers.map((mk, idx) => {
                const mkPct = Math.max(
                  1,
                  Math.min(99, (mk.time_sec / duration) * 100)
                );
                const isAuto = mk.kind === "autoclip";
                return (
                  <button
                    key={`${mk.time_sec}-${idx}`}
                    type="button"
                    onMouseDown={(e) => e.stopPropagation()}
                    onClick={(e) => {
                      e.stopPropagation();
                      seekTo(mk.time_sec);
                    }}
                    onMouseEnter={() => setHoveredMarkerIdx(idx)}
                    onMouseLeave={() => setHoveredMarkerIdx(null)}
                    className="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 z-20 focus:outline-none"
                    style={{ left: `${mkPct}%` }}
                  >
                    <span
                      className={`block w-2.5 h-2.5 rounded-full ring-2 ring-black/70 transition-transform hover:scale-125 ${
                        isAuto ? "bg-amber-300" : "bg-sky-300"
                      }`}
                    />
                    {hoveredMarkerIdx === idx && (
                      <span className="absolute -top-9 left-1/2 -translate-x-1/2 px-2.5 py-1 rounded-full bg-black/65 backdrop-blur-xl border border-white/15 text-[10px] font-medium text-white whitespace-nowrap shadow-xl">
                        {mk.label} · {formatClock(mk.time_sec)}
                      </span>
                    )}
                  </button>
                );
              })}

            {/* Trim Handles (only in Trim Mode) */}
            {trimMode && duration > 0 && (
              <>
                <div
                  onMouseDown={(e) => {
                    e.stopPropagation();
                    setDraggingHandle("start");
                  }}
                  title={pick(
                    "Début de découpe (I)",
                    "Trim start (I)",
                    "Inicio de recorte (I)",
                    "Schnittanfang (I)"
                  )}
                  className="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 w-3 h-5 rounded-full bg-white text-zinc-950 shadow-lg cursor-ew-resize z-30"
                  style={{ left: `${trimStartPct}%` }}
                />
                <div
                  onMouseDown={(e) => {
                    e.stopPropagation();
                    setDraggingHandle("end");
                  }}
                  title={pick(
                    "Fin de découpe (O)",
                    "Trim end (O)",
                    "Fin de recorte (O)",
                    "Schnittende (O)"
                  )}
                  className="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 w-3 h-5 rounded-full bg-white text-zinc-950 shadow-lg cursor-ew-resize z-30"
                  style={{ left: `${trimEndPct}%` }}
                />
              </>
            )}

            {/* Hover Timestamp Pill */}
            {hoverTime && hoveredMarkerIdx === null && !draggingHandle && (
              <span
                className="pointer-events-none absolute -top-9 -translate-x-1/2 px-2.5 py-0.5 rounded-full bg-black/65 backdrop-blur-xl border border-white/15 text-[10px] font-mono text-white tabular-nums shadow-lg"
                style={{ left: `${hoverTime.pct * 100}%` }}
              >
                {formatClock(hoverTime.sec)}
              </span>
            )}
          </div>

          {/* Remaining Time (-0:57) */}
          <span className="text-xs font-medium text-white/95 tabular-nums shrink-0 min-w-[40px] text-right">
            {formatRemaining(currentTime, duration)}
          </span>

          {/* Fullscreen */}
          <button
            onClick={toggleFullscreen}
            title={pick(
              "Plein écran (F)",
              "Fullscreen (F)",
              "Pantalla completa (F)",
              "Vollbild (F)"
            )}
            className="w-7 h-7 rounded-full flex items-center justify-center text-white/90 hover:text-white hover:scale-110 transition shrink-0"
          >
            {fullscreen ? (
              <Minimize className="w-4 h-4" strokeWidth={2} />
            ) : (
              <Maximize className="w-4 h-4" strokeWidth={2} />
            )}
          </button>
        </div>
      </div>
    </div>
  );
}
