import { useState } from "react";
import { MotionConfig } from "framer-motion";
import { PALETTES, type PaletteId } from "./data/kuroData";
import type { ArticleId } from "./data/kuroBlog";
import { Navbar } from "./components/Navbar";
import { HeroSection } from "./components/HeroSection";
import { FeatureZigZag } from "./components/FeatureZigZag";
import { EcosystemGrid } from "./components/EcosystemGrid";
import { PillarsAndCta } from "./components/PillarsAndCta";
import { DownloadModal } from "./components/DownloadModal";
import { ImageLightbox, type LightboxImage } from "./components/ImageLightbox";
import { BlogPage } from "./components/BlogPage";
import { ArticlePage } from "./components/ArticlePage";

type PageView =
  | { kind: "home" }
  | { kind: "blog" }
  | { kind: "article"; id: ArticleId; from: "home" | "blog" };

export default function App() {
  const [paletteId, setPaletteId] = useState<PaletteId>("sage");
  const [downloadOpen, setDownloadOpen] = useState(false);
  const [lightboxImage, setLightboxImage] = useState<LightboxImage | null>(null);
  const [view, setView] = useState<PageView>({ kind: "home" });

  const palette = PALETTES[paletteId];

  const handleNavigateHome = (anchor?: string) => {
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
  };

  const handleBackFromArticle = () => {
    if (view.kind === "article" && view.from === "blog") {
      setView({ kind: "blog" });
      return;
    }
    handleNavigateHome("#ecosystem");
  };

  return (
    <MotionConfig reducedMotion="user">
      <div className="min-h-[100dvh] w-full bg-[#1f1f1f] text-[#f5f5f5] relative">
        <Navbar
          palette={palette}
          isBlogActive={view.kind === "blog" || view.kind === "article"}
          onOpenDownload={() => setDownloadOpen(true)}
          onOpenBlog={() => setView({ kind: "blog" })}
          onOpenArticle={(id) => setView({ kind: "article", id, from: "blog" })}
          onNavigateHome={handleNavigateHome}
        />

        {view.kind === "blog" && (
          <BlogPage
            palette={palette}
            onSelectArticle={(id) => setView({ kind: "article", id, from: "blog" })}
          />
        )}

        {view.kind === "article" && (
          <ArticlePage
            articleId={view.id}
            from={view.from}
            palette={palette}
            onBack={handleBackFromArticle}
            onOpenBlog={() => setView({ kind: "blog" })}
            onSelectArticle={(id) =>
              setView({ kind: "article", id, from: view.from })
            }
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
              onOpenArticle={(id) =>
                setView({ kind: "article", id, from: "home" })
              }
              onOpenLightbox={setLightboxImage}
            />

            <EcosystemGrid
              palette={palette}
              onOpenArticle={(id) =>
                setView({ kind: "article", id, from: "home" })
              }
              onOpenBlog={() => setView({ kind: "blog" })}
            />

            <PillarsAndCta
              palette={palette}
              onSelectPalette={setPaletteId}
              onOpenDownload={() => setDownloadOpen(true)}
              onOpenBlog={() => setView({ kind: "blog" })}
              onOpenArticle={(id) =>
                setView({ kind: "article", id, from: "blog" })
              }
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
