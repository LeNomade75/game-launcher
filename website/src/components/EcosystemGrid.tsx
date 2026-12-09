import { ArrowRight } from "lucide-react";
import { ECOSYSTEM_CARDS, type PaletteConfig } from "../data/gameLauncherData";
import type { ArticleId } from "../data/gameLauncherBlog";
import { getArticleHref, getBlogHref } from "../data/seo";
import { ArticleCover } from "./ArticleCover";

interface EcosystemGridProps {
  palette: PaletteConfig;
  onOpenArticle: (id: ArticleId) => void;
  onOpenBlog: () => void;
}

export function EcosystemGrid({
  palette,
  onOpenArticle,
  onOpenBlog,
}: EcosystemGridProps) {
  return (
    <section id="ecosystem" className="py-16 sm:py-24">
      <div className="u-shell">
        <h2 className="sr-only">Supported PC Launchers &amp; Architecture</h2>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
          {ECOSYSTEM_CARDS.map((card) => (
            <a
              key={card.id}
              href={getArticleHref(card.id)}
              onClick={(e) => {
                if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                e.preventDefault();
                onOpenArticle(card.id);
              }}
              className="group text-left rounded-[26px] bg-[#2a2a2a] hover:bg-[#333333] transition-colors p-3.5 sm:px-[18px] sm:py-[14px] min-h-[186px] grid grid-cols-1 sm:grid-cols-[200px_minmax(0,1fr)] items-center gap-4 sm:gap-[22px]"
            >
              <div className="w-full sm:w-[200px] h-[136px] sm:h-[164px] rounded-[20px] overflow-hidden">
                <ArticleCover articleId={card.id} size="card" />
              </div>

              <div className="min-w-0 px-1 sm:px-0 pb-1 sm:pb-0">
                <span
                  className="block text-[12px] font-medium"
                  style={{ color: palette.accentHex }}
                >
                  {card.category}
                </span>
                <h3
                  className="mt-2.5 font-semibold text-[23px] sm:text-[26px] lg:text-[30px] leading-[1.06] tracking-[-0.04em] text-[#f5f5f5]"
                  style={{ textWrap: "balance" }}
                >
                  {card.title}
                </h3>
              </div>
            </a>
          ))}
        </div>

        <div className="mt-6 flex justify-end">
          <a
            href={getBlogHref()}
            onClick={(e) => {
              if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
              e.preventDefault();
              onOpenBlog();
            }}
            className="inline-flex items-center gap-2 text-[14px] font-semibold hover:opacity-70 transition-opacity"
            style={{ color: palette.accentHex }}
          >
            <span>View all articles</span>
            <ArrowRight className="w-4 h-4" />
          </a>
        </div>
      </div>
    </section>
  );
}
