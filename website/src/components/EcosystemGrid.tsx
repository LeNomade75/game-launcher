import { ArrowRight } from "lucide-react";
import { ECOSYSTEM_CARDS, type PaletteConfig } from "../data/kuroData";
import type { ArticleId } from "../data/kuroBlog";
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
        <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
          {ECOSYSTEM_CARDS.map((card) => (
            <button
              key={card.id}
              type="button"
              onClick={() => onOpenArticle(card.id)}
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
            </button>
          ))}
        </div>

        <div className="mt-6 flex justify-end">
          <button
            type="button"
            onClick={onOpenBlog}
            className="inline-flex items-center gap-2 text-[14px] font-semibold hover:opacity-70 transition-opacity"
            style={{ color: palette.accentHex }}
          >
            <span>View all articles</span>
            <ArrowRight className="w-4 h-4" />
          </button>
        </div>
      </div>
    </section>
  );
}
