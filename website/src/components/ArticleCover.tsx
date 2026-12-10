import { Activity, Gamepad2, RefreshCw, Sparkles, Terminal, Zap } from "lucide-react";
import { getArticleById, type ArticleId } from "../data/kuroBlog";
import type { PaletteConfig } from "../data/kuroData";
import { BrandLogo, ClipIcon, DiscordIcon, PlatformMark } from "./BrandIcons";

interface ArticleCoverProps {
  articleId: ArticleId;
  size?: "card" | "hero";
  palette?: PaletteConfig;
  className?: string;
}

export function ArticleCover({
  articleId,
  size = "card",
  palette,
  className = "",
}: ArticleCoverProps) {
  const article = getArticleById(articleId);
  const isHero = size === "hero";

  if (article.mediaType === "screenshot" && article.screenshotSrc) {
    if (isHero) {
      return (
        <div
          className={`rounded-[22px] p-3 sm:p-4 overflow-hidden ${className}`}
          style={palette ? { background: palette.studioMesh } : { background: "#2a2a2a" }}
        >
          <img
            src={article.screenshotSrc}
            alt={article.title}
            width={1360}
            height={820}
            className="w-full h-auto block rounded-[14px] shadow-[0_18px_48px_rgba(0,0,0,0.45)]"
          />
        </div>
      );
    }

    return (
      <div className={`w-full h-full bg-[#161618] overflow-hidden ${className}`}>
        <img
          src={article.screenshotSrc}
          alt={article.title}
          width={1360}
          height={820}
          className="w-full h-full object-cover object-top block"
        />
      </div>
    );
  }

  const iconSize = isHero ? "w-14 h-14" : "w-8 h-8";
  const labelClass = isHero
    ? "font-mono text-sm font-bold tracking-tight text-[#171717]"
    : "font-mono text-[11px] font-bold tracking-tight text-[#171717]";

  const renderEmblem = () => {
    switch (articleId) {
      case "steam":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <PlatformMark platform="steam" className={iconSize} />
            <span className={labelClass}>Steam</span>
          </div>
        );
      case "riot":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <PlatformMark platform="riot" className={iconSize} />
            <span className={labelClass}>Riot Games</span>
          </div>
        );
      case "battlenet-epic":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <div className="flex items-center gap-3.5">
              <PlatformMark
                platform="battlenet"
                className={isHero ? "w-11 h-11" : "w-7 h-7"}
              />
              <PlatformMark
                platform="epic"
                className={isHero ? "w-11 h-11" : "w-7 h-7"}
              />
            </div>
            <span className={labelClass}>Battle.net · Epic</span>
          </div>
        );
      case "multi-store":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <div className={`grid grid-cols-2 ${isHero ? "gap-2.5" : "gap-1.5"}`}>
              <PlatformMark
                platform="ubisoft"
                className={isHero ? "w-6 h-6" : "w-4 h-4"}
              />
              <PlatformMark
                platform="ea"
                className={isHero ? "w-6 h-6" : "w-4 h-4"}
              />
              <PlatformMark
                platform="gog"
                className={isHero ? "w-6 h-6" : "w-4 h-4"}
              />
              <PlatformMark
                platform="xbox"
                className={isHero ? "w-6 h-6" : "w-4 h-4"}
              />
            </div>
            <span className={labelClass}>Multi-Launchers</span>
          </div>
        );
      case "tauri-rust":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <BrandLogo className={iconSize} />
            <span className={labelClass}>Tauri v2 · Rust</span>
          </div>
        );
      case "boost":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <Zap className={iconSize} strokeWidth={2} />
            <span className={labelClass}>Kuro Boost</span>
          </div>
        );
      case "replay":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <ClipIcon className={iconSize} />
            <span className={labelClass}>GPU Instant Replay</span>
          </div>
        );
      case "wrapped":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <Activity className={iconSize} strokeWidth={2} />
            <span className={labelClass}>Wrapped &amp; Heatmap</span>
          </div>
        );
      case "auto-clips":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <Sparkles className={iconSize} strokeWidth={2} />
            <span className={labelClass}>Auto-Clips</span>
          </div>
        );
      case "zero-copy-replay":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <ClipIcon className={iconSize} />
            <span className={labelClass}>Zero-copy Replay</span>
          </div>
        );
      case "rockstar-recomp":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <Gamepad2 className={iconSize} strokeWidth={2} />
            <span className={labelClass}>Rockstar · Recomp</span>
          </div>
        );
      case "linux-macos":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <Terminal className={iconSize} strokeWidth={2} />
            <span className={labelClass}>Windows · macOS · Linux</span>
          </div>
        );
      case "silent-updates":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <RefreshCw className={iconSize} strokeWidth={2} />
            <span className={labelClass}>Silent Updates</span>
          </div>
        );
      case "social":
        return (
          <div className="flex flex-col items-center justify-center gap-2 text-[#171717]">
            <DiscordIcon className={iconSize} />
            <span className={labelClass}>Discord IPC · Social</span>
          </div>
        );
    }
  };

  return (
    <div
      className={`w-full ${
        isHero ? "h-[210px] sm:h-[240px] rounded-[22px]" : "h-full"
      } bg-white flex items-center justify-center p-4 ${className}`}
    >
      {renderEmblem()}
    </div>
  );
}
