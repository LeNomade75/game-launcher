import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "framer-motion";
import {
  AlertCircle,
  Bookmark,
  ChevronDown,
  Copy,
  FolderOpen,
  Gamepad2,
  Loader2,
  Pin,
  Play,
  Send,
  SlidersHorizontal,
  Trash2,
  X,
} from "lucide-react";
import type { CaptureItem, ReplayStatus } from "../types";
import { dlog } from "../lib/debug";
import { OVERLAY_FADE } from "../lib/overlayMotion";
import { usePlatformInfo } from "../lib/platformInfo";
import { formatSize, resolveImageSrc } from "../lib/tauri";
import { useI18n } from "../lib/i18n";
import { ClipIcon } from "./BrandLogo";
import { CustomVideoPlayer } from "./CustomVideoPlayer";

type CaptureFilter = "all" | "clip" | "auto" | "pinned" | "screenshot";

interface CapturesViewProps {
  captures: CaptureItem[];
  replayStatus: ReplayStatus;
  togglingReplay: boolean;
  savingClip: boolean;
  takingScreen: boolean;
  hasFriendsDock: boolean;
  hasDiscordWebhook: boolean;
  onToggleReplay: () => Promise<void>;
  onSaveClip: () => Promise<void>;
  onAddBookmark: () => Promise<void>;
  onTogglePin: (filename: string) => Promise<void>;
  onCopyCapture: (path: string) => Promise<void>;
  onSendToDiscord: (path: string) => Promise<void>;
  onTakeScreenshot: () => Promise<void>;
  onDeleteCapture: (path: string) => Promise<void>;
  onOpenFolder: () => Promise<void>;
  onOpenCaptureSettings: () => void;
  onClose: () => void;
}

const CALM: [number, number, number, number] = [0.16, 1, 0.3, 1];

function formatCaptureTime(unixSec: number, locale: string): string {
  if (!unixSec) return "";
  return new Date(unixSec * 1000).toLocaleTimeString(locale, {
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** "DDA+NVENC zero-copy" → "NVIDIA NVENC · GPU direct": the raw pipeline label is for logs. */
function friendlyEncoder(raw: string): { name: string; direct: boolean } {
  const u = raw.toUpperCase();
  const name = u.includes("NVENC")
    ? "NVIDIA NVENC"
    : u.includes("AMF")
      ? "AMD AMF"
      : u.includes("QSV")
        ? "Intel Quick Sync"
        : u.includes("X264")
          ? "CPU (x264)"
          : raw;
  const codec = u.includes("AV1") ? " AV1" : u.includes("HEVC") ? " HEVC" : "";
  return { name: name + codec, direct: u.includes("ZERO-COPY") };
}

// Thumbnails that already loaded once this session: skip the fade so reopening the view doesn't flash
const loadedThumbs = new Set<string>();

function Thumb({ src, kind, id }: { src: string; kind: "clip" | "screenshot"; id: string }) {
  const [ready, setReady] = useState(() => loadedThumbs.has(src));
  const startedAt = useRef(performance.now());
  const done = () => {
    if (!loadedThumbs.has(src)) {
      dlog("captures", `thumb loaded ${kind} ${id}`, {
        ms: Math.round(performance.now() - startedAt.current),
      });
    }
    loadedThumbs.add(src);
    setReady(true);
  };
  const cls = `w-full h-full object-cover transition-[opacity,transform] duration-300 group-hover:scale-[1.04] ${
    ready ? "opacity-100" : "opacity-0"
  }`;
  return kind === "screenshot" ? (
    <img src={src} alt={id} loading="lazy" decoding="async" onLoad={done} onError={() => dlog("captures", `thumb FAILED ${id}`, { src })} className={cls} />
  ) : (
    <video
      // #t=0.1 makes the engine decode and paint a real frame instead of a black box
      src={`${src}#t=0.1`}
      preload="metadata"
      muted
      onLoadedData={done}
      onError={() => dlog("captures", `thumb FAILED ${id}`, { src })}
      className={cls}
    />
  );
}

function Kbd({ children, dark = false }: { children: React.ReactNode; dark?: boolean }) {
  return (
    <kbd
      className={`px-1.5 py-0.5 rounded-md text-[10px] font-mono font-medium ${
        dark ? "bg-zinc-950/10 text-zinc-950/70" : "bg-white/10 text-white/75"
      }`}
    >
      {children}
    </kbd>
  );
}

export function CapturesView({
  captures,
  replayStatus,
  togglingReplay,
  savingClip,
  takingScreen,
  hasFriendsDock,
  hasDiscordWebhook,
  onToggleReplay,
  onSaveClip,
  onAddBookmark,
  onTogglePin,
  onCopyCapture,
  onSendToDiscord,
  onTakeScreenshot,
  onDeleteCapture,
  onOpenFolder,
  onOpenCaptureSettings,
  onClose,
}: CapturesViewProps) {
  useEffect(() => {
    dlog("mount", "CapturesView mounted");
    return () => dlog("mount", "CapturesView unmounted");
  }, []);
  const { pick, locale } = useI18n();
  const platform = usePlatformInfo();
  const [filter, setFilter] = useState<CaptureFilter>("all");
  const [gameFilter, setGameFilter] = useState<string>("ALL");
  const [previewItem, setPreviewItem] = useState<CaptureItem | null>(null);
  const [sendingPath, setSendingPath] = useState<string | null>(null);

  const handleSendDiscordClick = async (path: string) => {
    setSendingPath(path);
    try {
      await onSendToDiscord(path);
    } finally {
      setSendingPath((cur) => (cur === path ? null : cur));
    }
  };

  useEffect(() => {
    if (!previewItem) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setPreviewItem(null);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [previewItem]);

  const gameNames = useMemo(() => {
    const set = new Set<string>();
    for (const c of captures) {
      if (c.game_name) set.add(c.game_name);
    }
    return Array.from(set).sort((a, b) => a.localeCompare(b));
  }, [captures]);

  const filtered = useMemo(() => {
    return captures.filter((c) => {
      if (gameFilter !== "ALL" && c.game_name !== gameFilter) return false;
      if (filter === "auto") return c.auto_captured;
      if (filter === "pinned") return c.pinned;
      if (filter === "clip" || filter === "screenshot") return c.kind === filter;
      return true;
    });
  }, [captures, filter, gameFilter]);

  // Newest first, grouped by calendar day.
  const groups = useMemo(() => {
    const dayKey = (unix: number) => {
      const d = new Date(unix * 1000);
      return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
    };
    const today = dayKey(Date.now() / 1000);
    const yesterday = today - 86_400_000;
    const map = new Map<number, CaptureItem[]>();
    for (const c of [...filtered].sort((a, b) => b.created_at - a.created_at)) {
      const k = dayKey(c.created_at);
      if (!map.has(k)) map.set(k, []);
      map.get(k)!.push(c);
    }
    return Array.from(map.entries()).map(([k, items]) => ({
      key: k,
      label:
        k === today
          ? pick("Aujourd'hui", "Today", "Hoy", "Heute", "Dzisiaj")
          : k === yesterday
            ? pick("Hier", "Yesterday", "Ayer", "Gestern", "Wczoraj")
            : new Date(k).toLocaleDateString(locale, { weekday: "long", day: "numeric", month: "long" }),
      items,
    }));
  }, [filtered, locale, pick]);

  const filters: { id: CaptureFilter; label: string; count: number }[] = [
    { id: "all", label: pick("Tout", "All", "Todo", "Alle", "Wszystko"), count: captures.length },
    { id: "clip", label: "Clips", count: captures.filter((c) => c.kind === "clip").length },
    { id: "auto", label: "Auto", count: captures.filter((c) => c.auto_captured).length },
    { id: "pinned", label: pick("Épinglés", "Pinned", "Fijados", "Angeheftet", "Przypięte"), count: captures.filter((c) => c.pinned).length },
    { id: "screenshot", label: pick("Screens", "Shots", "Capturas", "Shots", "Zrzuty"), count: captures.filter((c) => c.kind === "screenshot").length },
  ];
  const filterIdx = filters.findIndex((f) => f.id === filter);

  const encoder = friendlyEncoder(replayStatus.encoder || "");

  const iconBtn =
    "w-9 h-9 rounded-full flex items-center justify-center text-white/60 hover:text-white hover:bg-white/10 transition";

  return (
    <motion.section
      data-pad-scope
      variants={OVERLAY_FADE}
      initial="hidden"
      animate={previewItem ? "preview" : "shown"}
      exit="leave"
      className={`fixed inset-0 z-20 flex flex-col bg-zinc-950/96 pl-28 pt-[74px] pb-8 overflow-hidden ${
        previewItem ? "pointer-events-none" : ""
      } ${hasFriendsDock ? "pr-28" : "pr-10"}`}
    >
      <div className="max-w-7xl mx-auto w-full flex flex-col flex-1 min-h-0 gap-5">
        {/* Header */}
        <div className="flex items-center justify-between gap-4">
          <div className="flex items-baseline gap-3">
            <h2 className="text-xl font-semibold text-white tracking-tight">
              {pick("Captures", "Captures", "Capturas", "Aufnahmen", "Nagrania")}
            </h2>
            {captures.length > 0 && (
              <span className="text-xs text-white/40 tabular-nums">
                {captures.length} · {formatSize(captures.reduce((s, c) => s + c.size_bytes, 0))}
              </span>
            )}
          </div>
          <div className="flex items-center gap-1">
            <button
              onClick={onOpenCaptureSettings}
              title={pick("Paramètres de capture", "Capture settings", "Ajustes de captura", "Aufnahme-Einstellungen", "Ustawienia nagrywania")}
              className={iconBtn}
            >
              <SlidersHorizontal className="w-4 h-4" strokeWidth={1.75} />
            </button>
            <button
              onClick={() => void onOpenFolder()}
              title={pick("Ouvrir le dossier", "Open folder", "Abrir carpeta", "Ordner öffnen", "Otwórz folder")}
              className={iconBtn}
            >
              <FolderOpen className="w-4 h-4" strokeWidth={1.75} />
            </button>
            <button
              onClick={onClose}
              title={pick("Fermer (Échap)", "Close (Esc)", "Cerrar (Esc)", "Schließen (Esc)", "Zamknij (Esc)")}
              className={iconBtn}
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Replay */}
        {platform?.replay_capture && (
          <div className="rounded-2xl bg-white/[0.04] border border-white/[0.07] px-5 py-4">
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div className="flex items-center gap-3.5 min-w-0">
                <button
                  type="button"
                  role="switch"
                  aria-checked={replayStatus.active}
                  disabled={togglingReplay || !replayStatus.ffmpeg_available}
                  onClick={() => void onToggleReplay()}
                  title={pick("Activer / désactiver le replay", "Turn replay on / off", "Activar / desactivar replay", "Replay ein / aus", "Włącz / wyłącz replay")}
                  className={`relative inline-flex h-6 w-10 flex-none items-center rounded-full p-[2px] transition-colors duration-300 disabled:opacity-40 ${
                    replayStatus.active ? "bg-white" : "bg-white/20"
                  }`}
                >
                  <motion.span
                    aria-hidden="true"
                    className={`block h-5 w-5 rounded-full shadow-sm ${replayStatus.active ? "bg-zinc-950" : "bg-white"}`}
                    initial={false}
                    animate={{ x: replayStatus.active ? 16 : 0 }}
                    transition={{ duration: 0.3, ease: [0.22, 1, 0.36, 1] }}
                  />
                </button>
                <div className="min-w-0">
                  <div className="text-sm font-medium text-white">
                    {replayStatus.active
                      ? pick(
                          `Replay · ${replayStatus.buffered_secs ?? 0} / ${replayStatus.replay_duration} s`,
                          `Replay · ${replayStatus.buffered_secs ?? 0} / ${replayStatus.replay_duration}s`
                        )
                      : pick("Replay désactivé", "Replay off", "Replay desactivado", "Replay aus", "Replay wyłączony")}
                  </div>
                  <div className="text-xs text-white/45 truncate mt-0.5">
                    {replayStatus.active
                      ? [
                          `${encoder.name}${encoder.direct ? ` (${pick("GPU direct", "GPU direct", "GPU directo", "GPU direkt", "GPU direct")})` : ""}`,
                          `${replayStatus.fps} fps`,
                          replayStatus.audio_active
                            ? pick("son du jeu", "game audio", "audio del juego", "Spielaudio", "dźwięk gry")
                            : pick("sans son", "no audio", "sin audio", "kein Ton", "bez dźwięku"),
                          replayStatus.mic_active ? pick("micro", "mic", "micro", "Mikro", "mikrofon") : null,
                          replayStatus.active_game,
                        ]
                          .filter(Boolean)
                          .join(" · ")
                      : replayStatus.ffmpeg_available
                        ? pick(
                            `Garde en mémoire les ${replayStatus.replay_duration} dernières secondes pour les clipper à tout moment.`,
                            `Keeps the last ${replayStatus.replay_duration} seconds ready to clip at any time.`,
                            `Guarda los últimos ${replayStatus.replay_duration} segundos para clipearlos cuando quieras.`,
                            `Hält die letzten ${replayStatus.replay_duration} Sekunden zum Clippen bereit.`,
                            `Trzyma ostatnie ${replayStatus.replay_duration} s gotowe do zapisania.`
                          )
                        : pick("FFmpeg est requis pour le replay.", "FFmpeg is required for replay.", "Se requiere FFmpeg.", "FFmpeg wird benötigt.", "Wymagany jest FFmpeg.")}
                  </div>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                {replayStatus.active && (
                  <button
                    onClick={() => void onAddBookmark()}
                    title={pick("Poser un marqueur", "Place a bookmark", "Colocar marcador", "Markierung setzen", "Dodaj znacznik")}
                    className="inline-flex items-center gap-2 h-8 px-3 rounded-full text-xs font-medium text-white/75 hover:text-white hover:bg-white/[0.08] transition"
                  >
                    {pick("Marqueur", "Bookmark", "Marcador", "Marker", "Znacznik")}
                    {replayStatus.bookmark_hotkey && <Kbd>{replayStatus.bookmark_hotkey}</Kbd>}
                  </button>
                )}
                {platform?.screenshot && (
                  <button
                    onClick={() => void onTakeScreenshot()}
                    disabled={takingScreen}
                    className="inline-flex items-center gap-2 h-8 px-3 rounded-full text-xs font-medium text-white/75 hover:text-white hover:bg-white/[0.08] transition disabled:opacity-40"
                  >
                    {pick("Screenshot", "Screenshot", "Captura", "Screenshot", "Zrzut")}
                    {replayStatus.screenshot_hotkey && <Kbd>{replayStatus.screenshot_hotkey}</Kbd>}
                  </button>
                )}
                <button
                  onClick={() => void onSaveClip()}
                  disabled={!replayStatus.active || savingClip}
                  title={replayStatus.active ? undefined : pick("Activez d'abord le Replay", "Enable Replay first", "Activa primero el Replay", "Aktiviere zuerst Replay", "Najpierw włącz Replay")}
                  className="inline-flex items-center gap-2 h-8 px-4 rounded-full bg-white text-zinc-950 font-semibold text-xs hover:bg-zinc-200 transition disabled:opacity-30"
                >
                  {savingClip ? pick("Export…", "Saving…", "Guardando…", "Speichern…", "Zapisywanie…") : "Clip"}
                  {replayStatus.clip_hotkey && <Kbd dark>{replayStatus.clip_hotkey}</Kbd>}
                </button>
              </div>
            </div>

            {replayStatus.last_error && (
              <div className="mt-3 flex items-center gap-2 text-xs text-white/60">
                <AlertCircle className="w-3.5 h-3.5 shrink-0" />
                <span className="truncate">{replayStatus.last_error}</span>
              </div>
            )}
          </div>
        )}

        {/* Filters */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="relative inline-grid auto-cols-fr grid-flow-col rounded-full bg-white/[0.06] p-[3px]">
            <span
              aria-hidden="true"
              className="pointer-events-none absolute inset-y-[3px] left-[3px]"
              style={{ width: `calc((100% - 6px) / ${filters.length})` }}
            >
              <motion.span
                className="block h-full rounded-full bg-white shadow-sm"
                initial={false}
                animate={{ x: `${filterIdx * 100}%` }}
                transition={{ duration: 0.35, ease: CALM }}
              />
            </span>
            {filters.map((f) => {
              const active = filter === f.id;
              return (
                <button
                  key={f.id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setFilter(f.id)}
                  className={`relative z-[1] h-8 px-3.5 rounded-full text-xs font-semibold whitespace-nowrap transition-colors ${
                    active ? "text-zinc-950" : "text-white/60 hover:text-white"
                  }`}
                >
                  {f.label}
                  <span className={`ml-1.5 tabular-nums ${active ? "text-zinc-950/50" : "text-white/35"}`}>{f.count}</span>
                </button>
              );
            })}
          </div>

          {gameNames.length > 1 && (
            <label className="relative inline-flex items-center">
              <Gamepad2 className="absolute left-3 w-3.5 h-3.5 text-white/45 pointer-events-none" />
              <select
                value={gameFilter}
                onChange={(e) => setGameFilter(e.target.value)}
                className="appearance-none h-9 pl-8 pr-8 rounded-full bg-white/[0.06] hover:bg-white/[0.1] text-xs font-medium text-white/85 focus:outline-none cursor-pointer transition"
              >
                <option value="ALL" className="bg-zinc-900">
                  {pick("Tous les jeux", "All games", "Todos los juegos", "Alle Spiele", "Wszystkie gry")}
                </option>
                {gameNames.map((g) => (
                  <option key={g} value={g} className="bg-zinc-900">
                    {g}
                  </option>
                ))}
              </select>
              <ChevronDown className="absolute right-3 w-3.5 h-3.5 text-white/45 pointer-events-none" />
            </label>
          )}
        </div>

        {/* Gallery */}
        <div className="flex-1 min-h-0 overflow-y-auto no-scrollbar pr-1 -mt-1">
          {filtered.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center text-center gap-3">
              <div className="w-14 h-14 rounded-2xl bg-white/[0.05] flex items-center justify-center">
                <ClipIcon className="w-6 h-6 text-white/35" />
              </div>
              <p className="text-sm font-medium text-white/75">
                {pick("Aucune capture ici pour l'instant", "Nothing here yet", "Aún no hay nada aquí", "Noch nichts hier", "Jeszcze nic tu nie ma")}
              </p>
              <p className="text-xs text-white/45 max-w-md leading-relaxed">
                <Kbd>{replayStatus.clip_hotkey || "F9"}</Kbd>{" "}
                {pick("clip", "clip", "clip", "Clip", "klip")} ·{" "}
                <Kbd>{replayStatus.screenshot_hotkey || "F8"}</Kbd>{" "}
                {pick("screenshot", "screenshot", "captura", "Screenshot", "zrzut")} ·{" "}
                <Kbd>{replayStatus.bookmark_hotkey || "F10"}</Kbd>{" "}
                {pick("marqueur", "bookmark", "marcador", "Markierung", "znacznik")}
              </p>
            </div>
          ) : (
            <div className="flex flex-col gap-7 pb-4">
              {groups.map((group) => (
                <section key={group.key}>
                  <h3 className="mb-3 text-xs font-semibold text-white/50 first-letter:uppercase">
                    {group.label}
                    <span className="ml-2 font-normal text-white/30">{group.items.length}</span>
                  </h3>
                  <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-x-5 gap-y-6">
                    {group.items.map((item) => (
                      <CaptureCard
                        key={item.id}
                        item={item}
                        locale={locale}
                        sending={sendingPath === item.path}
                        hasDiscordWebhook={hasDiscordWebhook}
                        onOpen={() => setPreviewItem(item)}
                        onTogglePin={() => void onTogglePin(item.filename)}
                        onCopy={() => void onCopyCapture(item.path)}
                        onSend={() => void handleSendDiscordClick(item.path)}
                        onDelete={() => void onDeleteCapture(item.path)}
                      />
                    ))}
                  </div>
                </section>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Full-view lightbox */}
      {typeof document !== "undefined" &&
        createPortal(
          <AnimatePresence>
            {previewItem && (
              <motion.div
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                exit={{ opacity: 0 }}
                transition={{ duration: 0.16 }}
                onClick={() => setPreviewItem(null)}
                className="fixed inset-0 z-[100] bg-black/75 backdrop-blur-3xl flex items-center justify-center p-6 text-white select-none"
              >
                <div
                  onClick={(e) => e.stopPropagation()}
                  className="fixed top-4 left-6 right-5 z-20 flex items-center justify-between gap-4"
                >
                  <div className="min-w-0">
                    <div className="text-sm font-semibold truncate">
                      {previewItem.custom_title || previewItem.game_name || (previewItem.kind === "clip" ? "Clip" : "Screenshot")}
                    </div>
                    <div className="text-[11px] text-white/50">
                      {previewItem.trigger_label ? `${previewItem.trigger_label} · ` : ""}
                      {new Date(previewItem.created_at * 1000).toLocaleString(locale, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}
                      {` · ${formatSize(previewItem.size_bytes)}`}
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => void onCopyCapture(previewItem.path)}
                      title={pick("Copier (Ctrl+V sur Discord)", "Copy (Ctrl+V on Discord)", "Copiar (Ctrl+V en Discord)", "Kopieren (Strg+V in Discord)", "Kopiuj (Ctrl+V w Discord)")}
                      className="w-10 h-10 rounded-full bg-white/[0.08] hover:bg-white/[0.16] flex items-center justify-center text-white/85 hover:text-white transition"
                    >
                      <Copy className="w-4 h-4" strokeWidth={1.85} />
                    </button>
                    <button
                      type="button"
                      disabled={sendingPath === previewItem.path}
                      onClick={() => void handleSendDiscordClick(previewItem.path)}
                      title={hasDiscordWebhook ? pick("Envoyer sur Discord", "Send to Discord", "Enviar a Discord", "An Discord senden", "Wyślij na Discord") : pick("Configurer le Webhook Discord", "Configure Discord Webhook", "Configurar Webhook de Discord", "Discord-Webhook konfigurieren", "Skonfiguruj webhook Discord")}
                      className="w-10 h-10 rounded-full bg-white/[0.08] hover:bg-white/[0.16] flex items-center justify-center text-white/85 hover:text-white transition disabled:opacity-50"
                    >
                      {sendingPath === previewItem.path ? <Loader2 className="w-4 h-4 animate-spin" /> : <Send className="w-4 h-4" strokeWidth={1.85} />}
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        const p = previewItem.path;
                        setPreviewItem(null);
                        void onDeleteCapture(p);
                      }}
                      title={pick("Supprimer", "Delete", "Eliminar", "Löschen", "Usuń")}
                      className="w-10 h-10 rounded-full bg-white/[0.08] hover:bg-red-500/25 flex items-center justify-center text-white/85 hover:text-red-200 transition"
                    >
                      <Trash2 className="w-4 h-4" strokeWidth={1.85} />
                    </button>
                    <button
                      type="button"
                      onClick={() => setPreviewItem(null)}
                      title={pick("Fermer (Échap)", "Close (Esc)", "Cerrar (Esc)", "Schließen (Esc)", "Zamknij (Esc)")}
                      className="w-10 h-10 rounded-full bg-white text-zinc-950 flex items-center justify-center transition hover:bg-zinc-200"
                    >
                      <X className="w-4 h-4" strokeWidth={2} />
                    </button>
                  </div>
                </div>

                <div
                  onClick={(e) => e.stopPropagation()}
                  className="w-full max-w-6xl h-full max-h-[84vh] mt-10 flex flex-col"
                >
                  {previewItem.kind === "screenshot" ? (
                    <div className="flex-1 min-h-0 rounded-2xl overflow-hidden bg-black/50 ring-1 ring-white/[0.1] flex items-center justify-center shadow-[0_24px_64px_rgba(0,0,0,0.65)]">
                      <img
                        src={resolveImageSrc(previewItem.path)}
                        alt={previewItem.filename}
                        className="max-h-full max-w-full object-contain"
                      />
                    </div>
                  ) : (
                    <CustomVideoPlayer
                      src={resolveImageSrc(previewItem.path)}
                      markers={previewItem.markers}
                      loop
                    />
                  )}
                </div>
              </motion.div>
            )}
          </AnimatePresence>,
          document.body
        )}
    </motion.section>
  );
}

function CaptureCard({
  item,
  locale,
  sending,
  hasDiscordWebhook,
  onOpen,
  onTogglePin,
  onCopy,
  onSend,
  onDelete,
}: {
  item: CaptureItem;
  locale: string;
  sending: boolean;
  hasDiscordWebhook: boolean;
  onOpen: () => void;
  onTogglePin: () => void;
  onCopy: () => void;
  onSend: () => void;
  onDelete: () => void;
}) {
  const { pick } = useI18n();
  const isShot = item.kind === "screenshot";
  const title = item.custom_title || item.game_name || (isShot ? "Screenshot" : "Clip");
  const stop = (fn: () => void) => (e: React.MouseEvent) => {
    e.stopPropagation();
    fn();
  };
  const action =
    "w-8 h-8 rounded-full flex items-center justify-center text-white/80 hover:text-white hover:bg-white/15 transition";

  return (
    <div onClick={onOpen} className="group cursor-pointer flex flex-col">
      <div className="relative aspect-video rounded-2xl overflow-hidden bg-zinc-900 ring-1 ring-white/[0.06] group-hover:ring-white/20 transition">
        <Thumb src={resolveImageSrc(item.path)} kind={isShot ? "screenshot" : "clip"} id={item.filename} />
        <div className="absolute inset-0 bg-gradient-to-t from-black/70 via-transparent to-black/20 opacity-70 group-hover:opacity-100 transition-opacity" />

        {/* Type badge */}
        <div className="absolute top-2.5 left-2.5 flex items-center gap-1.5">
          {item.auto_captured ? (
            <span className="px-2 py-1 rounded-md bg-black/60 backdrop-blur-md text-[10px] font-semibold text-white">
              {item.trigger_label || "Auto"}
            </span>
          ) : (
            <span className="px-2 py-1 rounded-md bg-black/60 backdrop-blur-md text-[10px] font-medium text-white/75">
              {isShot ? pick("Screen", "Shot", "Captura", "Shot", "Zrzut") : "Clip"}
            </span>
          )}
          {item.pinned && (
            <span className="w-6 h-6 rounded-md bg-black/60 backdrop-blur-md flex items-center justify-center text-white">
              <Pin className="w-3 h-3" strokeWidth={2} />
            </span>
          )}
        </div>

        {!isShot && (
          <div className="absolute inset-0 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity">
            <span className="w-12 h-12 rounded-full bg-white/95 text-zinc-950 flex items-center justify-center shadow-xl">
              <Play className="w-5 h-5 fill-current ml-0.5" />
            </span>
          </div>
        )}

        {item.markers && item.markers.length > 0 && (
          <span className="absolute bottom-2.5 left-2.5 inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-black/55 backdrop-blur-md text-[10px] font-medium text-white/85">
            <Bookmark className="w-2.5 h-2.5" />
            {item.markers.length}
          </span>
        )}

        {/* Hover actions */}
        <div className="absolute bottom-2 right-2 flex items-center gap-0.5 p-0.5 rounded-full bg-black/60 backdrop-blur-md opacity-0 translate-y-1 group-hover:opacity-100 group-hover:translate-y-0 transition">
          <button
            onClick={stop(onTogglePin)}
            title={item.pinned ? pick("Désépingler", "Unpin", "Desfijar", "Lösen", "Odepnij") : pick("Épingler (jamais supprimé auto)", "Pin (never auto-deleted)", "Fijar (nunca se borra)", "Anheften (nie auto-gelöscht)", "Przypnij (nigdy nie usuwany)")}
            className={`${action} ${item.pinned ? "text-white" : ""}`}
          >
            <Pin className={`w-3.5 h-3.5 ${item.pinned ? "fill-current" : ""}`} strokeWidth={1.9} />
          </button>
          <button
            onClick={stop(onCopy)}
            title={pick("Copier (Ctrl+V sur Discord)", "Copy (Ctrl+V on Discord)", "Copiar (Ctrl+V en Discord)", "Kopieren (Strg+V in Discord)", "Kopiuj (Ctrl+V w Discord)")}
            className={action}
          >
            <Copy className="w-3.5 h-3.5" strokeWidth={1.8} />
          </button>
          <button
            onClick={stop(onSend)}
            disabled={sending}
            title={hasDiscordWebhook ? pick("Envoyer sur Discord", "Send to Discord", "Enviar a Discord", "An Discord senden", "Wyślij na Discord") : pick("Configurer le Webhook Discord", "Configure Discord Webhook", "Configurar Webhook de Discord", "Discord-Webhook konfigurieren", "Skonfiguruj webhook Discord")}
            className={action}
          >
            {sending ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Send className="w-3.5 h-3.5" strokeWidth={1.8} />}
          </button>
          <button
            onClick={stop(onDelete)}
            title={pick("Supprimer", "Delete", "Eliminar", "Löschen", "Usuń")}
            className={`${action} hover:!bg-red-500/30 hover:!text-red-100`}
          >
            <Trash2 className="w-3.5 h-3.5" strokeWidth={1.8} />
          </button>
        </div>
      </div>

      <div className="mt-2.5 px-0.5 flex items-baseline justify-between gap-2">
        <span className="text-sm font-medium text-white/90 truncate">{title}</span>
        <span className="text-[11px] text-white/40 tabular-nums shrink-0">
          {formatCaptureTime(item.created_at, locale)} · {formatSize(item.size_bytes)}
        </span>
      </div>
    </div>
  );
}
