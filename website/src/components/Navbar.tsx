import { useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Menu, Star, X } from "lucide-react";
import { DiscordIcon, GitHubIcon } from "./BrandIcons";
import { GAME_LAUNCHER_LINKS, type PaletteConfig } from "../data/gameLauncherData";
import { getBlogHref, getHomeHref } from "../data/seo";

interface NavbarProps {
  palette: PaletteConfig;
  isBlogActive: boolean;
  onOpenDownload: () => void;
  onOpenBlog: () => void;
  onNavigateHome: (anchor?: string) => void;
}

const NAV_LINKS = [
  { label: "Library", href: "#library" },
  { label: "Game Launcher Boost", href: "#boost" },
  { label: "Instant Replay", href: "#replay" },
];

export function Navbar({
  palette,
  isBlogActive,
  onOpenDownload,
  onOpenBlog,
  onNavigateHome,
}: NavbarProps) {
  const [mobileOpen, setMobileOpen] = useState(false);

  return (
    <header className="sticky top-0 z-50 pt-4 sm:pt-5 pointer-events-none">
      <div className="u-shell flex justify-center">
        <nav
          aria-label="Primary navigation"
          className="pointer-events-auto w-full max-w-[1080px] min-h-[60px] rounded-full bg-[#2a2a2a]/90 backdrop-blur-xl px-4 py-2 pl-[18px] pr-[10px] flex items-center justify-between gap-6 shadow-[0_14px_40px_rgba(0,0,0,0.28)]"
        >
          {/* Left: Game Launcher emblem + wordmark */}
          <a
            href={getHomeHref()}
            onClick={(e) => {
              if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
              e.preventDefault();
              onNavigateHome("#top");
            }}
            className="inline-flex items-center gap-2.5 flex-none text-[21px] font-semibold tracking-[-0.035em] text-[#f5f5f5] hover:opacity-80 transition-opacity"
          >
            <img
              src={`${import.meta.env.BASE_URL}game-launcher-logo.png`}
              alt="Game Launcher logo"
              width={36}
              height={36}
              className="w-9 h-9 rounded-full object-cover"
            />
            <span>Game Launcher</span>
          </a>

          {/* Center-right links */}
          <div className="hidden lg:flex items-center gap-[28px] ml-auto">
            {NAV_LINKS.map((link) => (
              <a
                key={link.href}
                href={getHomeHref(link.href)}
                onClick={(e) => {
                  if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                  e.preventDefault();
                  onNavigateHome(link.href);
                }}
                className="text-[14px] font-medium tracking-[-0.012em] text-[#f5f5f5] hover:opacity-55 transition-opacity whitespace-nowrap"
              >
                {link.label}
              </a>
            ))}
            <a
              href={getBlogHref()}
              onClick={(e) => {
                if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                e.preventDefault();
                onOpenBlog();
              }}
              className="text-[14px] font-medium tracking-[-0.012em] hover:opacity-75 transition-opacity whitespace-nowrap"
              style={{ color: isBlogActive ? palette.accentHex : "#f5f5f5" }}
            >
              Blog
            </a>
          </div>

          {/* Right actions */}
          <div className="flex items-center gap-2 sm:gap-2.5">
            <button
              type="button"
              onClick={onOpenDownload}
              className="game-launcher-press inline-flex items-center justify-center min-h-[40px] px-[18px] rounded-full text-[14px] font-semibold leading-none tracking-[-0.012em] whitespace-nowrap"
              style={{
                backgroundColor: palette.primaryHex,
                color: palette.primaryTextHex,
              }}
              onMouseEnter={(e) => {
                e.currentTarget.style.backgroundColor = palette.primaryHoverHex;
              }}
              onMouseLeave={(e) => {
                e.currentTarget.style.backgroundColor = palette.primaryHex;
              }}
            >
              Download
            </button>

            <div className="hidden xl:flex items-center gap-1.5 px-1">
              <a
                href={GAME_LAUNCHER_LINKS.discord}
                target="_blank"
                rel="noopener noreferrer"
                aria-label="Join Game Launcher on Discord"
                title="Join Game Launcher on Discord"
                className="w-7 h-7 rounded-full inline-flex items-center justify-center text-[#d4d4d4] hover:text-white hover:bg-white/10 transition-colors"
              >
                <DiscordIcon className="w-4 h-4" />
              </a>
            </div>

            <a
              href={GAME_LAUNCHER_LINKS.github}
              target="_blank"
              rel="noopener noreferrer"
              aria-label="Game Launcher on GitHub"
              title="Game Launcher on GitHub"
              className="hidden sm:inline-flex items-center justify-center gap-1.5 h-[38px] px-[13px] rounded-full bg-black/40 hover:bg-black/55 text-[#f5f5f5] text-[13px] font-semibold tracking-[0.01em] transition-colors whitespace-nowrap"
            >
              <GitHubIcon className="w-4 h-4 text-[#f5f5f5]" />
              <Star className="w-3.5 h-3.5 text-[#d3d3d3]" />
              <span>GitHub</span>
            </a>

            <button
              type="button"
              onClick={() => setMobileOpen((prev) => !prev)}
              aria-label={mobileOpen ? "Close menu" : "Open menu"}
              className="lg:hidden w-9 h-9 rounded-full flex items-center justify-center text-[#f5f5f5] hover:bg-white/10 transition-colors"
            >
              {mobileOpen ? <X className="w-4 h-4" /> : <Menu className="w-4 h-4" />}
            </button>
          </div>
        </nav>
      </div>

      {/* Mobile navigation drawer */}
      <AnimatePresence>
        {mobileOpen && (
          <div className="u-shell flex justify-end">
            <motion.div
              initial={{ opacity: 0, y: -8, scale: 0.97 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: -8, scale: 0.97 }}
              transition={{ duration: 0.18, ease: [0.23, 1, 0.32, 1] }}
              className="pointer-events-auto lg:hidden mt-3 w-[min(340px,calc(100vw-28px))] rounded-[24px] bg-[#2c2c2c] p-4 shadow-[0_24px_50px_rgba(0,0,0,0.55)]"
            >
              <nav className="grid grid-cols-1 gap-1">
                {NAV_LINKS.map((link) => (
                  <a
                    key={link.href}
                    href={getHomeHref(link.href)}
                    onClick={(e) => {
                      if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                      e.preventDefault();
                      setMobileOpen(false);
                      onNavigateHome(link.href);
                    }}
                    className="flex items-center min-h-[46px] px-4 rounded-[14px] text-[15px] font-medium text-[#f5f5f5] hover:bg-[#383838] transition-colors"
                  >
                    {link.label}
                  </a>
                ))}
                <a
                  href={getBlogHref()}
                  onClick={(e) => {
                    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                    e.preventDefault();
                    setMobileOpen(false);
                    onOpenBlog();
                  }}
                  className="flex items-center min-h-[46px] px-4 rounded-[14px] text-left text-[15px] font-medium text-[#f5f5f5] hover:bg-[#383838] transition-colors"
                >
                  Blog
                </a>
                <div className="flex items-center gap-2 pt-2 mt-1 border-t border-white/[0.08]">
                  <a
                    href={GAME_LAUNCHER_LINKS.discord}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="flex-1 inline-flex items-center justify-center gap-2 min-h-[42px] rounded-[12px] bg-[#383838] hover:bg-[#444444] text-sm font-medium text-[#f5f5f5] transition-colors"
                  >
                    <DiscordIcon className="w-4 h-4" />
                    <span>Discord</span>
                  </a>
                  <a
                    href={GAME_LAUNCHER_LINKS.github}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="flex-1 inline-flex items-center justify-center gap-2 min-h-[42px] rounded-[12px] bg-[#383838] hover:bg-[#444444] text-sm font-medium text-[#f5f5f5] transition-colors"
                  >
                    <GitHubIcon className="w-4 h-4" />
                    <span>GitHub</span>
                  </a>
                </div>
              </nav>
            </motion.div>
          </div>
        )}
      </AnimatePresence>
    </header>
  );
}
