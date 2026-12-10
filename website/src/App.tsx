import { useCallback, useEffect, useState } from "react";
import { MotionConfig } from "framer-motion";
import { PALETTES, type PaletteId } from "./data/gameLauncherData";
import type { ArticleId } from "./data/gameLauncherBlog";
import {
  getArticleHref,
  getBlogHref,
  getHomeHref,
  getPageSeo,
  parseRoutePath,
  type RouteView,
} from "./data/seo";
import { Navbar } from "./components/Navbar";
import { HeroSection } from "./components/HeroSection";
import { FeatureZigZag } from "./components/FeatureZigZag";
import { EcosystemGrid } from "./components/EcosystemGrid";
import { PillarsAndCta } from "./components/PillarsAndCta";
import { DownloadModal } from "./components/DownloadModal";
import { ImageLightbox, type LightboxImage } from "./components/ImageLightbox";
import { BlogPage } from "./components/BlogPage";
import { ArticlePage } from "./components/ArticlePage";

type AppView =
  | { kind: "home" }
  | { kind: "blog" }
  | { kind: "article"; id: ArticleId; from: "home" | "blog" };

function routeToAppView(route: RouteView): AppView {
  if (route.kind === "article") {
    return { kind: "article", id: route.id, from: "blog" };
  }
  return route;
}

export default function App({ initialPath }: { initialPath?: string }) {
  const [paletteId, setPaletteId] = useState<PaletteId>("sage");
  const [downloadOpen, setDownloadOpen] = useState(false);
  const [lightboxImage, setLightboxImage] = useState<LightboxImage | null>(null);
  const [view, setView] = useState<AppView>(() => {
    const path =
      initialPath ??
      (typeof window !== "undefined" ? window.location.pathname : "/");
    return routeToAppView(parseRoutePath(path));
  });

  const palette = PALETTES[paletteId];

  // Sync document head metadata on client route transitions
  useEffect(() => {
    const seo = getPageSeo(
      view.kind === "article" ? { kind: "article", id: view.id } : { kind: view.kind }
    );
    document.title = seo.title;

    const metaDesc = document.querySelector('meta[name="description"]');
    if (metaDesc) metaDesc.setAttribute("content", seo.description);

    const canonical = document.querySelector('link[rel="canonical"]');
    if (canonical) canonical.setAttribute("href", seo.canonical);
  }, [view]);

  // Support browser back/forward navigation
  useEffect(() => {
    const onPopState = () => {
      setView(routeToAppView(parseRoutePath(window.location.pathname)));
    };
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, []);

  const navigateToHome = useCallback((anchor?: string) => {
    const url = getHomeHref(anchor && anchor !== "#top" ? anchor : undefined);
    if (typeof window !== "undefined") {
      window.history.pushState({}, "", url);
    }
    setView({ kind: "home" });
    if (!anchor || anchor === "#top") {
      window.setTimeout(() => {
        window.scrollTo({ top: 0, behavior: "smooth" });
      }, 20);
      return;
    }
    window.setTimeout(() => {
      const target = document.querySelector(anchor);
      if (target) target.scrollIntoView({ behavior: "smooth" });
    }, 40);
  }, []);

  const navigateToBlog = useCallback(() => {
    if (typeof window !== "undefined") {
      window.history.pushState({}, "", getBlogHref());
    }
    setView({ kind: "blog" });
  }, []);

  const navigateToArticle = useCallback((id: ArticleId, from: "home" | "blog") => {
    if (typeof window !== "undefined") {
      window.history.pushState({}, "", getArticleHref(id));
    }
    setView({ kind: "article", id, from });
  }, []);

  const handleBackFromArticle = () => {
    if (view.kind === "article" && view.from === "blog") {
      navigateToBlog();
      return;
    }
    navigateToHome("#ecosystem");
  };

  return (
    <MotionConfig reducedMotion="user">
      <div className="min-h-[100dvh] w-full bg-[#1f1f1f] text-[#f5f5f5] relative">
        <Navbar
          palette={palette}
          isBlogActive={view.kind === "blog" || view.kind === "article"}
          onOpenDownload={() => setDownloadOpen(true)}
          onOpenBlog={navigateToBlog}
          onNavigateHome={navigateToHome}
        />

        {view.kind === "blog" && (
          <BlogPage
            palette={palette}
            onSelectArticle={(id) => navigateToArticle(id, "blog")}
          />
        )}

        {view.kind === "article" && (
          <ArticlePage
            articleId={view.id}
            from={view.from}
            palette={palette}
            onBack={handleBackFromArticle}
            onOpenBlog={navigateToBlog}
            onSelectArticle={(id) => navigateToArticle(id, view.from)}
          />
        )}

        {view.kind === "home" && (
          <main>
            <HeroSection
              palette={palette}
              onOpenDownload={() => setDownloadOpen(true)}
              onOpenLightbox={setLightboxImage}
            />

            <FeatureZigZag
              palette={palette}
              onOpenArticle={(id) => navigateToArticle(id, "home")}
              onOpenLightbox={setLightboxImage}
            />

            <EcosystemGrid
              palette={palette}
              onOpenArticle={(id) => navigateToArticle(id, "home")}
              onOpenBlog={navigateToBlog}
            />

            <PillarsAndCta
              palette={palette}
              onSelectPalette={setPaletteId}
              onOpenDownload={() => setDownloadOpen(true)}
              onOpenBlog={navigateToBlog}
              onOpenArticle={(id) => navigateToArticle(id, "blog")}
              onNavigateHome={navigateToHome}
            />
          </main>
        )}

        <DownloadModal
          open={downloadOpen}
          onClose={() => setDownloadOpen(false)}
          palette={palette}
        />

        <ImageLightbox
          image={lightboxImage}
          onClose={() => setLightboxImage(null)}
        />
      </div>
    </MotionConfig>
  );
}
