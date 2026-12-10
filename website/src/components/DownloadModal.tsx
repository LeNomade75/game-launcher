import { useEffect } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Cpu, Download, ShieldCheck, Terminal, X } from "lucide-react";
import { KURO_LINKS, type PaletteConfig } from "../data/kuroData";
import { AppleIcon, BrandLogo, DiscordIcon, GitHubIcon, WindowsIcon } from "./BrandIcons";

interface DownloadModalProps {
  open: boolean;
  onClose: () => void;
  palette: PaletteConfig;
}

export function DownloadModal({ open, onClose, palette }: DownloadModalProps) {
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  return (
    <AnimatePresence>
      {open && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          role="dialog"
          aria-modal="true"
          aria-labelledby="kuro-download-title"
        >
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.18 }}
            onClick={onClose}
            className="fixed inset-0 bg-black/70 backdrop-blur-md"
          />

          <motion.div
            initial={{ opacity: 0, scale: 0.96, y: 10 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: 10 }}
            transition={{ duration: 0.22, ease: [0.23, 1, 0.32, 1] }}
            className="relative z-10 w-full max-w-xl rounded-[28px] bg-[#2a2a2a] p-6 sm:p-7 shadow-[0_32px_90px_rgba(0,0,0,0.65)]"
          >
            <div className="flex items-start justify-between gap-4">
              <div className="flex items-center gap-3">
                <span className="w-10 h-10 rounded-2xl bg-[#1a1a1a] flex items-center justify-center text-white">
                  <BrandLogo className="w-5 h-5" />
                </span>
                <div>
                  <h3
                    id="kuro-download-title"
                    className="font-semibold text-xl tracking-tight text-[#f5f5f5]"
                  >
                    Download Kuro
                  </h3>
                  <p className="text-xs text-[#b4b4b4]">
                    Windows, macOS &amp; Linux · Tauri v2 (Rust)
                  </p>
                </div>
              </div>

              <button
                type="button"
                onClick={onClose}
                aria-label="Close download modal"
                className="w-8 h-8 rounded-full bg-[#383838] hover:bg-[#484848] flex items-center justify-center text-zinc-200 transition-colors"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            {/* Installers linking directly to GitHub v0.1.0 Release */}
            <div className="mt-6 grid grid-cols-1 sm:grid-cols-3 gap-3">
              <a
                href={KURO_LINKS.release}
                target="_blank"
                rel="noopener noreferrer"
                className="kuro-press block text-left rounded-[20px] p-4"
                style={{
                  backgroundColor: palette.primaryHex,
                  color: palette.primaryTextHex,
                }}
              >
                <div className="flex items-center justify-between">
                  <span className="inline-flex items-center gap-1.5 text-xs font-mono font-semibold uppercase">
                    <WindowsIcon className="w-3.5 h-3.5" />
                    .EXE Installer
                  </span>
                  <Download className="w-4 h-4" />
                </div>
                <p className="mt-2 font-semibold text-base">
                  Kuro for Windows (.exe)
                </p>
                <p className="mt-0.5 text-xs opacity-85 font-mono whitespace-nowrap">
                  GitHub Release · Windows 10/11 x64
                </p>
              </a>

              <a
                href={KURO_LINKS.release}
                target="_blank"
                rel="noopener noreferrer"
                className="kuro-press block text-left rounded-[20px] p-4 bg-[#363636] hover:bg-[#424242] text-white"
              >
                <div className="flex items-center justify-between text-zinc-300">
                  <span className="inline-flex items-center gap-1.5 text-xs font-mono font-semibold uppercase">
                    <AppleIcon className="w-3.5 h-3.5" />
                    .DMG Universal
                  </span>
                  <Download className="w-4 h-4" />
                </div>
                <p className="mt-2 font-semibold text-base">
                  Kuro for macOS (.dmg)
                </p>
                <p className="mt-0.5 text-xs text-[#b4b4b4] font-mono whitespace-nowrap">
                  GitHub Release · Apple Silicon &amp; Intel
                </p>
              </a>

              <a
                href={KURO_LINKS.release}
                target="_blank"
                rel="noopener noreferrer"
                className="kuro-press block text-left rounded-[20px] p-4 bg-[#363636] hover:bg-[#424242] text-white"
              >
                <div className="flex items-center justify-between text-zinc-300">
                  <span className="inline-flex items-center gap-1.5 text-xs font-mono font-semibold uppercase">
                    <Terminal className="w-3.5 h-3.5" />
                    AppImage · deb · rpm
                  </span>
                  <Download className="w-4 h-4" />
                </div>
                <p className="mt-2 font-semibold text-base">
                  Kuro for Linux
                </p>
                <p className="mt-0.5 text-xs text-[#b4b4b4] font-mono whitespace-nowrap">
                  GitHub Release · x86_64
                </p>
              </a>
            </div>

            {/* RAM footprint comparison */}
            <div className="mt-5 rounded-[20px] bg-[#1f1f1f] p-4 space-y-3">
              <div className="flex items-center justify-between text-xs">
                <span className="font-medium text-zinc-200 flex items-center gap-1.5">
                  <Cpu className="w-3.5 h-3.5" style={{ color: palette.accentHex }} />
                  Idle memory footprint
                </span>
                <span className="font-mono text-[#b4b4b4]">
                  ~10x lighter than Electron
                </span>
              </div>

              <div className="space-y-2.5">
                <div>
                  <div className="flex justify-between text-[11px] font-mono mb-1">
                    <span className="text-white font-semibold">
                      Kuro (Tauri v2 · Rust)
                    </span>
                    <span style={{ color: palette.accentHex }}>44.8 MB RAM</span>
                  </div>
                  <div className="h-2 rounded-full bg-white/[0.08] overflow-hidden">
                    <div
                      className="h-full rounded-full w-[11%]"
                      style={{ backgroundColor: palette.accentHex }}
                    />
                  </div>
                </div>

                <div>
                  <div className="flex justify-between text-[11px] font-mono mb-1 text-[#9e9e9e]">
                    <span>Typical Electron launchers</span>
                    <span>480 MB RAM</span>
                  </div>
                  <div className="h-2 rounded-full bg-white/[0.08] overflow-hidden">
                    <div className="h-full rounded-full w-[88%] bg-zinc-600" />
                  </div>
                </div>
              </div>
            </div>

            <div className="mt-5 flex flex-wrap items-center justify-between gap-3 text-[11px] text-[#b4b4b4]">
              <span className="inline-flex items-center gap-1.5">
                <ShieldCheck className="w-3.5 h-3.5 text-zinc-300" />
                100% local · Open on GitHub
              </span>
              <div className="flex items-center gap-3">
                <a
                  href={KURO_LINKS.github}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="inline-flex items-center gap-1.5 text-zinc-200 hover:text-white transition-colors"
                >
                  <GitHubIcon className="w-3.5 h-3.5" />
                  <span>GitHub</span>
                </a>
                <a
                  href={KURO_LINKS.discord}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="inline-flex items-center gap-1.5 text-zinc-200 hover:text-white transition-colors"
                >
                  <DiscordIcon className="w-3.5 h-3.5" />
                  <span>Discord</span>
                </a>
              </div>
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
