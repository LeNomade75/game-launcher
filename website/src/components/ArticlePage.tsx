import { useEffect } from "react";
import { ArrowLeft, ArrowRight } from "lucide-react";
import { BLOG_ARTICLES, getArticleById, type ArticleId } from "../data/kuroBlog";
import type { PaletteConfig } from "../data/kuroData";
import { MarkdownRenderer } from "./MarkdownRenderer";
import { ArticleCover } from "./ArticleCover";

interface ArticlePageProps {
  articleId: ArticleId;
  from: "home" | "blog";
  palette: PaletteConfig;
  onBack: () => void;
  onOpenBlog: () => void;
  onSelectArticle: (id: ArticleId) => void;
}

export function ArticlePage({
  articleId,
  from,
  palette,
  onBack,
  onOpenBlog,
  onSelectArticle,
}: ArticlePageProps) {
  const article = getArticleById(articleId);
  const idx = BLOG_ARTICLES.findIndex((a) => a.id === article.id);
  const nextArticle =
    idx >= 0 && idx < BLOG_ARTICLES.length - 1 ? BLOG_ARTICLES[idx + 1] : BLOG_ARTICLES[0];

  useEffect(() => {
    window.scrollTo({ top: 0, behavior: "smooth" });
  }, [articleId]);

  return (
    <main className="w-full max-w-[780px] mx-auto px-5 sm:px-8 pt-10 sm:pt-14 pb-24">
      {/* Top Back Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 mb-10">
        <button
          type="button"
          onClick={onBack}
          className="kuro-press inline-flex items-center gap-2 px-4 py-2 rounded-full bg-[#2c2c2c] hover:bg-[#383838] text-sm font-medium text-[#f5f5f5]"
        >
          <ArrowLeft className="w-4 h-4" />
          <span>{from === "blog" ? "Back to blog" : "Back"}</span>
        </button>

        {from !== "blog" && (
          <button
            type="button"
            onClick={onOpenBlog}
            className="text-sm font-medium hover:opacity-75 transition-opacity"
            style={{ color: palette.accentHex }}
          >
            All articles →
          </button>
        )}
      </div>

      {/* Article Header */}
      <article>
        <header className="space-y-4 mb-8">
          <div className="flex flex-wrap items-center gap-3 text-xs">
            <span
              className="inline-flex items-center rounded-full bg-[#2a2a2a] px-3 py-1 font-semibold"
              style={{ color: palette.accentHex }}
            >
              {article.categoryLabel}
            </span>
            <time dateTime={article.dateIso} className="text-[#9e9e9e] font-medium">
              {article.date}
            </time>
            <span className="text-[#6e6e6e]">·</span>
            <span className="font-mono text-[#9e9e9e]">{article.readTime}</span>
          </div>

          <h1
            className="font-semibold text-[32px] sm:text-[46px] leading-[1.04] tracking-[-0.045em] text-[#f5f5f5]"
            style={{ textWrap: "balance" }}
          >
            {article.title}
          </h1>

          <p className="text-[17px] sm:text-[18px] leading-[1.6] text-[#c8c8c8]">
            {article.summary}
          </p>
        </header>

        {/* Identical cover as the clicked card */}
        <div className="mb-10">
          <ArticleCover articleId={article.id} size="hero" palette={palette} />
        </div>

        {/* Markdown Body */}
        <MarkdownRenderer content={article.markdown} palette={palette} />

        {/* Bottom Back + Next Article */}
        <footer className="mt-14 pt-8 border-t border-white/[0.08] flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-4">
          <button
            type="button"
            onClick={onBack}
            className="kuro-press inline-flex items-center justify-center gap-2 px-5 py-3 rounded-full bg-[#2c2c2c] hover:bg-[#383838] text-sm font-semibold text-[#f5f5f5]"
          >
            <ArrowLeft className="w-4 h-4" />
            <span>{from === "blog" ? "Back to blog" : "Back to home"}</span>
          </button>

          {nextArticle && nextArticle.id !== article.id && (
            <button
              type="button"
              onClick={() => onSelectArticle(nextArticle.id)}
              className="kuro-press inline-flex items-center justify-center gap-2 px-5 py-3 rounded-full bg-[#262626] hover:bg-[#323232] text-sm font-medium text-[#e4e4e4]"
            >
              <span className="truncate max-w-[260px]">
                Next: {nextArticle.title}
              </span>
              <ArrowRight className="w-4 h-4 shrink-0" />
            </button>
          )}
        </footer>
      </article>
    </main>
  );
}
