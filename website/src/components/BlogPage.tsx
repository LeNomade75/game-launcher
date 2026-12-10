import { useEffect, useState } from "react";
import { Search } from "lucide-react";
import {
  BLOG_ARTICLES,
  BLOG_FILTERS,
  type ArticleId,
  type BlogCategory,
} from "../data/gameLauncherBlog";
import type { PaletteConfig } from "../data/gameLauncherData";
import { getArticleHref } from "../data/seo";
import { ArticleCover } from "./ArticleCover";

interface BlogPageProps {
  palette: PaletteConfig;
  onSelectArticle: (id: ArticleId) => void;
}

export function BlogPage({ palette, onSelectArticle }: BlogPageProps) {
  const [filter, setFilter] = useState<BlogCategory>("all");
  const [query, setQuery] = useState("");

  useEffect(() => {
    window.scrollTo({ top: 0, behavior: "smooth" });
  }, []);

  const q = query.trim().toLowerCase();
  const visibleArticles = BLOG_ARTICLES.filter((article) => {
    const matchesCat = filter === "all" || article.category === filter;
    if (!matchesCat) return false;
    if (!q) return true;
    return (
      article.title.toLowerCase().includes(q) ||
      article.summary.toLowerCase().includes(q) ||
      article.searchKeywords.toLowerCase().includes(q)
    );
  });

  return (
    <main className="w-full max-w-[1280px] mx-auto px-5 sm:px-10 lg:px-14 pt-8 sm:pt-12 pb-24">
      {/* Heading */}
      <div className="flex flex-col items-center justify-center text-center pt-4 pb-12 sm:pb-14">
        <h1
          className="font-semibold text-[#f5f5f5] tracking-[-0.035em] leading-[0.86]"
          style={{ fontSize: "clamp(3.3rem, 7.5vw, 5.75rem)" }}
        >
          Blog
        </h1>
      </div>

      {/* Filters + Search */}
      <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-4 mb-8">
        <div
          className="flex flex-wrap items-center gap-2"
          role="group"
          aria-label="Filter articles"
        >
          {BLOG_FILTERS.map((f) => {
            const active = filter === f.id;
            return (
              <button
                key={f.id}
                type="button"
                aria-pressed={active}
                onClick={() => setFilter(f.id)}
                className={`px-4 py-[0.7rem] rounded-full text-[13.5px] font-semibold transition-colors ${
                  active
                    ? ""
                    : "bg-[#2c2c2c] text-[#d4d4d4] hover:bg-[#383838] hover:text-white"
                }`}
                style={
                  active
                    ? {
                        backgroundColor: palette.primaryHex,
                        color: palette.primaryTextHex,
                      }
                    : undefined
                }
              >
                {f.label}
              </button>
            );
          })}
        </div>

        <label className="relative w-full lg:w-[280px]">
          <Search className="w-4 h-4 text-[#8c8c8c] absolute left-4 top-1/2 -translate-y-1/2 pointer-events-none" />
          <input
            id="game-launcher-blog-search"
            name="gameLauncherBlogSearch"
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search articles"
            aria-label="Search articles"
            className="w-full min-h-[44px] rounded-full bg-[#2a2a2a] pl-11 pr-4 text-[13.5px] text-[#f5f5f5] placeholder-[#8c8c8c] focus:outline-none focus:bg-[#333333] transition-colors"
          />
        </label>
      </div>

      {/* 3-Column Grid */}
      {visibleArticles.length > 0 ? (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5 sm:gap-6 items-stretch">
          {visibleArticles.map((article) => (
            <a
              key={article.id}
              href={getArticleHref(article.id)}
              onClick={(e) => {
                if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
                e.preventDefault();
                onSelectArticle(article.id);
              }}
              className="group flex flex-col min-w-0 p-[0.55rem] rounded-[1.6rem] bg-[#2a2a2a] hover:bg-[#323232] transition-colors text-left"
            >
              <div className="w-full h-[160px] rounded-[1.15rem] overflow-hidden">
                <ArticleCover articleId={article.id} size="card" />
              </div>

              <div className="flex-1 flex flex-col items-start justify-between gap-6 px-[0.8rem] pt-[1.35rem] pb-[0.85rem]">
                <h2
                  className="w-full font-semibold text-[21px] sm:text-[25px] leading-[1.05] tracking-[-0.045em] text-[#f5f5f5] group-hover:text-white transition-colors"
                  style={{ textWrap: "balance" }}
                >
                  {article.title}
                </h2>
                <time
                  dateTime={article.dateIso}
                  className="text-[13px] font-medium text-[#9e9e9e]"
                >
                  {article.date}
                </time>
              </div>
            </a>
          ))}
        </div>
      ) : (
        <div className="rounded-[1.6rem] bg-[#262626] p-12 text-center space-y-2">
          <p className="text-base font-semibold text-[#f5f5f5]">
            No articles match &ldquo;{query}&rdquo;
          </p>
          <p className="text-sm text-[#9e9e9e]">
            Try another keyword or clear your active filter.
          </p>
        </div>
      )}
    </main>
  );
}
