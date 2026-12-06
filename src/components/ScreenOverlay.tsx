import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Bookmark, Camera, Link2, Sparkles } from "lucide-react";
import type { OverlayToastPayload } from "../types";
import { api } from "../lib/tauri";
import { ClipIcon } from "./BrandLogo";

export function ScreenOverlay() {
  const [toast, setToast] = useState<OverlayToastPayload | null>(null);
  const [progress, setProgress] = useState(100);

  useEffect(() => {
    void api
      .getLatestOverlayToast()
      .then((initial) => {
        if (initial) setToast(initial);
      })
      .catch(() => {});

    const unlistenPromise = listen<OverlayToastPayload>("overlay-toast", (event) => {
      setToast(event.payload);
      setProgress(100);
    });

    return () => {
      void unlistenPromise.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (!toast) return;
    setProgress(100);
    const raf = requestAnimationFrame(() => setProgress(0));
    return () => cancelAnimationFrame(raf);
  }, [toast?.id]);

  if (!toast) {
    return null;
  }

  const renderIcon = () => {
    if (toast.kind === "autoclip") {
      return <Sparkles className="w-4 h-4 text-zinc-950" strokeWidth={2} />;
    }
    if (toast.kind === "screenshot") {
      return <Camera className="w-4 h-4 text-zinc-950" strokeWidth={2} />;
    }
    if (toast.kind === "bookmark") {
      return <Bookmark className="w-4 h-4 text-zinc-950" strokeWidth={2} />;
    }
    if (toast.kind === "share") {
      return <Link2 className="w-4 h-4 text-zinc-950" strokeWidth={2} />;
    }
    return <ClipIcon className="w-4 h-4 text-zinc-950" />;
  };

  return (
    <div className="w-screen h-screen bg-transparent flex items-center justify-center p-2 pointer-events-none select-none">
      <div className="relative w-full overflow-hidden rounded-2xl bg-[#09090b]/92 backdrop-blur-2xl border border-white/15 px-3.5 py-2.5 shadow-[0_14px_38px_rgba(0,0,0,0.65)] flex items-center gap-3">
        <div className="w-9 h-9 rounded-xl bg-white flex items-center justify-center shrink-0 shadow-sm">
          {renderIcon()}
        </div>

        <div className="min-w-0 flex-1">
          <div className="text-xs font-semibold text-white truncate">
            {toast.title}
          </div>
          <div className="text-[11px] text-white/60 truncate mt-0.5">
            {toast.subtitle}
          </div>
        </div>

        <div className="absolute inset-x-0 bottom-0 h-[2px] bg-white/10">
          <div
            className="h-full bg-white origin-left"
            style={{
              width: `${progress}%`,
              transition: `width ${toast.duration_ms}ms linear`,
            }}
          />
        </div>
      </div>
    </div>
  );
}
