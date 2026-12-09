import { GAME_LAUNCHER_LINKS, PALETTES, type PaletteConfig, type PaletteId } from "../data/gameLauncherData";
import type { ArticleId } from "../data/gameLauncherBlog";
import { getArticleHref, getBlogHref, getHomeHref } from "../data/seo";
import { DiscordIcon, GitHubIcon, WindowsIcon } from "./BrandIcons";

interface PillarsAndCtaProps {
  palette: PaletteConfig;
  onSelectPalette: (id: PaletteId) => void;
  onOpenDownload: () => void;
  onOpenBlog: () => void;
  onOpenArticle: (id: ArticleId) => void;
  onNavigateHome: (anchor?: string) => void;
}

const PILLARS = [
  {
    num: "01",
    title: "Centralize every PC game launcher in seconds.",
  },
  {
    num: "02",
    title: "Boost FPS automatically and capture highlights without thinking.",
  },
  {
    num: "03",
    title: "Explore your stats, monthly Wrapped, and live friends.",
  },
];

export function PillarsAndCta({
  palette,
  onSelectPalette,
  onOpenDownload,
  onOpenBlog,
  onOpenArticle,
  onNavigateHome,
}: PillarsAndCtaProps) {
  return (
    <>
      {/* Principles Section */}
      <section className="py-20 sm:py-28 lg:py-[132px]">
        <div className="u-shell grid grid-cols-1 lg:grid-cols-[minmax(0,1fr)_minmax(420px,0.88fr)] items-start gap-12 lg:gap-[116px]">
          <div className="max-w-[640px]">
            <span
              className="inline-flex items-center rounded-full bg-[#2a2a2a] px-3 py-1.5 text-[12px] font-semibold mb-7"
              style={{ color: palette.accentHex }}
            >
              Game Launcher Desktop
            </span>
            <h2
              className="font-semibold text-[38px] sm:text-[50px] lg:text-[62px] leading-[1.02] tracking-[-0.058em] text-[#f5f5f5]"
              style={{ textWrap: "balance" }}
            >
              Your complete local gaming workspace.
            </h2>
            <p className="mt-7 max-w-[600px] text-[17px] sm:text-[18px] leading-[1.62] text-[#d4d4d4]">
              Built natively for Windows &amp; macOS with Tauri v2 (Rust), React,
              and Framer Motion: custom frameless window, animated loading splash,
              inertial smooth scrolling, and 4 obsidian palettes with frosted-glass
              HD artwork slideshows.
            </p>
          </div>

          <div className="lg:pt-[42px] space-y-10 sm:space-y-[50px]">
            {PILLARS.map((item) => (
              <div
                key={item.num}
                className="grid grid-cols-[44px_minmax(0,1fr)] gap-5 sm:gap-6 items-start"
              >
                <span
                  className="text-[12px] font-semibold pt-1.5 font-mono"
                  style={{ color: palette.accentHex }}
                >
                  {item.num}
                </span>
                <h3
                  className="font-semibold text-[24px] sm:text-[30px] lg:text-[34px] leading-[1.08] tracking-[-0.04em] text-[#f5f5f5]"
                  style={{ textWrap: "balance" }}
                >
                  {item.title}
                </h3>
              </div>
            ))}
          </div>
        </div>
      </section>

      {/* Bottom Rounded CTA Banner */}
      <section className="pb-10">
        <div className="u-shell">
          <div className="rounded-[30px] sm:rounded-[42px] bg-[#333333] min-h-[420px] sm:min-h-[480px] lg:min-h-[520px] px-6 py-16 lg:p-[86px] flex flex-col items-center justify-center gap-8 text-center shadow-[0_16px_48px_rgba(0,0,0,0.22)]">
            <div>
              <span
                className="inline-flex items-center rounded-full bg-[#262626] px-3 py-1.5 text-[12px] font-semibold mb-7"
                style={{ color: palette.accentHex }}
              >
                100% Local · Windows &amp; macOS
              </span>
              <h2
                className="max-w-[900px] font-semibold text-[40px] sm:text-[58px] lg:text-[72px] leading-[0.98] tracking-[-0.06em] text-[#f5f5f5]"
                style={{ textWrap: "balance" }}
              >
                Ready to use Game Launcher?
              </h2>
            </div>

            <div className="flex flex-wrap items-center justify-center gap-3">
              <button
                type="button"
                onClick={onOpenDownload}
                className="game-launcher-press inline-flex items-center justify-center gap-2 min-h-[52px] px-6 rounded-full text-[14px] font-semibold"
                style={{
                  backgroundColor: palette.primaryHex,
                  color: palette.primaryTextHex,
                }}
              >
                <WindowsIcon className="w-4 h-4" />
                <span>Download</span>
              </button>

              <a
                href="#library"
                className="game-launcher-press inline-flex items-center justify-center min-h-[52px] px-6 rounded-full text-[14px] font-semibold bg-[#424242] hover:bg-[#505050] text-[#f5f5f5]"
              >
                Explore features
              </a>
            </div>
          </div>
        </div>
      </section>

      {/* 4-Column Footer */}
      <footer className="pt-20 sm:pt-28 pb-12 bg-[#1f1f1f]">
        <div className="u-shell">
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-[minmax(240px,1.35fr)_repeat(3,minmax(0,1fr))] items-start gap-12 lg:gap-[64px]">
            {/* Intro + Palette switcher */}
            <div className="sm:col-span-2 lg:col-span-1 space-y-5">
              <a
                href={getHomeHref()}
                onClick={(e) => {
                  if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                  e.preventDefault();
                  onNavigateHome("#top");
                }}
                className="inline-flex items-center gap-2.5 text-[20px] font-semibold tracking-[-0.035em] text-[#f5f5f5] hover:opacity-75 transition-opacity"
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

              <div>
                <p className="text-[12px] text-[#9e9e9e] mb-2">
                  Game Launcher accent palette
                </p>
                <div
                  role="radiogroup"
                  aria-label="Game Launcher accent color palette"
                  className="inline-flex items-center gap-1 rounded-full bg-[#2a2a2a] p-1"
                >
                  {(Object.keys(PALETTES) as PaletteId[]).map((id) => {
                    const p = PALETTES[id];
                    const active = palette.id === id;
                    return (
                      <button
                        key={id}
                        type="button"
                        role="radio"
                        aria-checked={active}
                        onClick={() => onSelectPalette(id)}
                        className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-medium transition-colors ${
                          active
                            ? "bg-[#3d3d3d] text-white font-semibold"
                            : "text-[#a6a6a6] hover:text-white"
                        }`}
                      >
                        <span
                          className="w-2.5 h-2.5 rounded-full"
                          style={{ backgroundColor: p.swatch }}
                        />
                        <span>{p.label}</span>
                      </button>
                    );
                  })}
                </div>
              </div>
            </div>

            {/* Column 2: Product */}
            <div>
              <p className="text-[15px] font-semibold tracking-[-0.02em] text-[#f5f5f5] mb-6">
                Product
              </p>
              <nav aria-label="Product links" className="grid grid-cols-1 gap-3.5 text-[15px] text-[#d4d4d4]">
                <a href={getHomeHref()} className="w-fit hover:opacity-55 transition-opacity">
                  Game Launcher Desktop
                </a>
                <a
                  href={getHomeHref("#library")}
                  className="w-fit hover:opacity-55 transition-opacity"
                >
                  Unified Library
                </a>
                <a href={getHomeHref("#boost")} className="w-fit hover:opacity-55 transition-opacity">
                  Game Launcher Boost
                </a>
                <button
                  type="button"
                  onClick={onOpenDownload}
                  className="w-fit text-left hover:opacity-55 transition-opacity"
                >
                  Download
                </button>
              </nav>
            </div>

            {/* Column 3: Blog */}
            <div>
              <p className="text-[15px] font-semibold tracking-[-0.02em] text-[#f5f5f5] mb-6">
                Blog
              </p>
              <nav aria-label="Blog links" className="grid grid-cols-1 gap-3.5 text-[15px] text-[#d4d4d4]">
                <a
                  href={getBlogHref()}
                  onClick={(e) => {
                    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                    e.preventDefault();
                    onOpenBlog();
                  }}
                  className="w-fit text-left hover:opacity-55 transition-opacity"
                >
                  All articles
                </a>
                <a
                  href={getArticleHref("replay")}
                  onClick={(e) => {
                    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                    e.preventDefault();
                    onOpenArticle("replay");
                  }}
                  className="w-fit text-left hover:opacity-55 transition-opacity"
                >
                  GPU Instant Replay
                </a>
                <a
                  href={getArticleHref("wrapped")}
                  onClick={(e) => {
                    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                    e.preventDefault();
                    onOpenArticle("wrapped");
                  }}
                  className="w-fit text-left hover:opacity-55 transition-opacity"
                >
                  Monthly Wrapped
                </a>
                <a
                  href={getArticleHref("boost")}
                  onClick={(e) => {
                    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                    e.preventDefault();
                    onOpenArticle("boost");
                  }}
                  className="w-fit text-left hover:opacity-55 transition-opacity"
                >
                  Game Launcher Boost
                </a>
              </nav>
            </div>

            {/* Column 4: Community */}
            <div>
              <p className="text-[15px] font-semibold tracking-[-0.02em] text-[#f5f5f5] mb-6">
                Community
              </p>
              <nav aria-label="Community links" className="grid grid-cols-1 gap-3.5 text-[15px] text-[#d4d4d4]">
                <a
                  href={GAME_LAUNCHER_LINKS.discord}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="w-fit inline-flex items-center gap-2.5 hover:opacity-55 transition-opacity"
                >
                  <DiscordIcon className="w-4 h-4 text-[#9e9e9e]" />
                  <span>Join Discord</span>
                </a>
                <a
                  href={GAME_LAUNCHER_LINKS.github}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="w-fit inline-flex items-center gap-2.5 hover:opacity-55 transition-opacity"
                >
                  <GitHubIcon className="w-4 h-4 text-[#9e9e9e]" />
                  <span>GitHub Repository</span>
                </a>
                <a
                  href={GAME_LAUNCHER_LINKS.release}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="w-fit hover:opacity-55 transition-opacity"
                >
                  Latest Release
                </a>
                <a
                  href={getArticleHref("tauri-rust")}
                  onClick={(e) => {
                    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                    e.preventDefault();
                    onOpenArticle("tauri-rust");
                  }}
                  className="w-fit text-left hover:opacity-55 transition-opacity"
                >
                  Tauri v2 &amp; Rust
                </a>
              </nav>
            </div>
          </div>

          <div className="mt-16 sm:mt-24 flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4 text-[13px] text-[#8e8e8e]">
            <span>© 2026 Game Launcher · All rights reserved.</span>
            <span>Tauri v2 (Rust) · React · TypeScript · Tailwind · Framer Motion</span>
          </div>
        </div>
      </footer>
    </>
  );
}
