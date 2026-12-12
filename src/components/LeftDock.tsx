import type { ComponentType } from "react";
import { motion } from "framer-motion";
import { Compass, LayoutGrid, RotateCw, SlidersHorizontal } from "lucide-react";
import type { ViewMode } from "../types";
import { usePlatformInfo } from "../lib/platformInfo";
import { useI18n } from "../lib/i18n";
import { BrandLogo, ClipIcon } from "./BrandLogo";

interface LeftDockProps {
  activeView: ViewMode;
  onSelectView: (view: ViewMode) => void;
  onRefresh: () => void;
  refreshing: boolean;
}

export function LeftDock({
  activeView,
  onSelectView,
  onRefresh,
  refreshing,
}: LeftDockProps) {
  const { pick } = useI18n();
  const platform = usePlatformInfo();
  const navItemsAll: {
    id: ViewMode;
    label: string;
    icon: ComponentType<{ className?: string; strokeWidth?: string | number }>;
  }[] = [
    { id: "hero", label: pick("Accueil", "Home", "Inicio", "Start"), icon: Compass },
    {
      id: "library",
      label: pick(
        "Bibliothèque complète",
        "Full Library",
        "Biblioteca completa",
        "Gesamte Bibliothek"
      ),
      icon: LayoutGrid,
    },
    {
      id: "captures",
      label: pick(
        "Captures & Clips",
        "Captures & Clips",
        "Capturas y Clips",
        "Aufnahmen & Clips"
      ),
      icon: ClipIcon,
    },
    {
      id: "settings",
      label: pick(
        "Statistiques & Paramètres",
        "Stats & Settings",
        "Estadísticas y Ajustes",
        "Statistiken & Einstellungen"
      ),
      icon: SlidersHorizontal,
    },
  ];
  // Keep the entry point available on Windows even when FFmpeg is not detected.
  // This lets users reach capture settings and see/fix the missing dependency.
  const navItems = navItemsAll.filter(
    (n) =>
      n.id !== "captures" ||
      platform?.os === "windows" ||
      (platform !== null && (platform.replay_capture || platform.screenshot))
  );

  return (
    <div className="fixed left-5 top-4 bottom-5 z-40 w-[52px] flex flex-col items-center pointer-events-none">
      {/* Top-left bare brand emblem without background or circle */}
      <button
        data-pad-skip
        tabIndex={-1}
        onClick={() => onSelectView("hero")}
        title="Accueil"
        className="pointer-events-auto w-11 h-11 flex items-center justify-center text-white/95 hover:text-white active:scale-95 transition-all drop-shadow-[0_4px_14px_rgba(0,0,0,0.75)]"
      >
        <BrandLogo className="w-7 h-7" />
      </button>

      {/* Center floating pill with navigation + integrated refresh button */}
      <nav
        aria-label="Navigation principale"
        className="pointer-events-auto my-auto w-[52px] py-2 rounded-full bg-black border-0 shadow-[0_12px_36px_rgba(0,0,0,0.65)] flex flex-col items-center gap-1.5"
      >
        {navItems.map((item) => {
          const Icon = item.icon;
          const isActive = activeView === item.id;
          return (
            <button
              key={item.id}
              onClick={() => onSelectView(item.id)}
              title={item.label}
              aria-current={isActive ? "page" : undefined}
              className={`relative w-9 h-9 rounded-full flex items-center justify-center transition-colors ${
                isActive
                  ? "text-zinc-950"
                  : "text-white/60 hover:text-white hover:bg-white/10"
              }`}
            >
              {isActive && (
                <motion.span
                  layoutId="left-dock-pill"
                  transition={{ type: "spring", stiffness: 460, damping: 34 }}
                  className="absolute inset-0 rounded-full bg-white shadow-sm"
                />
              )}
              <Icon className="relative z-10 w-[18px] h-[18px]" strokeWidth={1.75} />
            </button>
          );
        })}

        <div className="w-6 border-t border-white/10 my-1" />

        <button
          onClick={onRefresh}
          title={pick(
            "Actualiser la bibliothèque",
            "Refresh library",
            "Actualizar biblioteca",
            "Bibliothek aktualisieren"
          )}
          className="w-9 h-9 rounded-full flex items-center justify-center text-white/60 hover:text-white hover:bg-white/10 active:scale-95 transition"
        >
          <RotateCw
            className={`w-[16px] h-[16px] ${refreshing ? "animate-spin" : ""}`}
            strokeWidth={1.75}
          />
        </button>
      </nav>

      {/* Bottom spacer so the central nav pill stays optically balanced */}
      <div className="w-11 h-11" aria-hidden="true" />
    </div>
  );
}
