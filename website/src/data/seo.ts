import { BLOG_ARTICLES, getArticleById, type ArticleId } from "./gameLauncherBlog";
import { GAME_LAUNCHER_LINKS } from "./gameLauncherData";

export const SITE_ORIGIN = "https://lenomade75.github.io";
export const BASE_PATH = "/game-launcher/";

export type RouteView =
  | { kind: "home" }
  | { kind: "blog" }
  | { kind: "article"; id: ArticleId };

export function getBasePrefix(): string {
  const base = import.meta.env.BASE_URL || BASE_PATH;
  return base.endsWith("/") ? base : `${base}/`;
}

export function getHomeHref(hash?: string): string {
  const prefix = getBasePrefix();
  return hash ? `${prefix}${hash}` : prefix;
}

export function getBlogHref(): string {
  return `${getBasePrefix()}blog/`;
}

export function getArticleHref(id: ArticleId): string {
  return `${getBasePrefix()}blog/${id}/`;
}

export function parseRoutePath(pathname: string): RouteView {
  let rel = pathname;
  const prefix = getBasePrefix();
  if (rel.startsWith(prefix)) {
    rel = rel.slice(prefix.length);
  } else if (rel.startsWith(BASE_PATH)) {
    rel = rel.slice(BASE_PATH.length);
  } else if (rel.startsWith("/")) {
    rel = rel.slice(1);
  }
  rel = rel.replace(/\/+$/, "").replace(/^index\.html$/, "");

  if (!rel) return { kind: "home" };
  if (rel === "blog") return { kind: "blog" };
  if (rel.startsWith("blog/")) {
    const slug = rel.slice("blog/".length);
    const match = BLOG_ARTICLES.find((a) => a.id === slug);
    if (match) return { kind: "article", id: match.id };
    return { kind: "blog" };
  }
  return { kind: "home" };
}

export interface PageSeo {
  routePath: string;
  title: string;
  description: string;
  canonical: string;
  ogType: "website" | "article";
  ogImage: string;
  jsonLd: Record<string, unknown>;
}

const PUBLISHER_ORG = {
  "@type": "Organization",
  "@id": `${SITE_ORIGIN}${BASE_PATH}#organization`,
  name: "Game Launcher",
  url: `${SITE_ORIGIN}${BASE_PATH}`,
  logo: {
    "@type": "ImageObject",
    url: `${SITE_ORIGIN}${BASE_PATH}game-launcher-logo.png`,
    width: 1024,
    height: 1024,
  },
  sameAs: [GAME_LAUNCHER_LINKS.github, GAME_LAUNCHER_LINKS.discord],
};

export function getPageSeo(route: RouteView): PageSeo {
  if (route.kind === "home") {
    const canonical = `${SITE_ORIGIN}${BASE_PATH}`;
    return {
      routePath: "/",
      title: "Game Launcher — All-in-One Native PC Game Launcher (Tauri v2 & Rust)",
      description:
        "Unify Steam, Epic, Riot, Battle.net, Ubisoft, EA, GOG & Xbox in one ~45 MB launcher with Game Launcher Boost, GPU Instant Replay, Wrapped stats & Discord RPC.",
      canonical,
      ogType: "website",
      ogImage: `${SITE_ORIGIN}${BASE_PATH}game-launcher-cover.png`,
      jsonLd: {
        "@context": "https://schema.org",
        "@graph": [
          PUBLISHER_ORG,
          {
            "@type": "SoftwareApplication",
            "@id": `${canonical}#software`,
            name: "Game Launcher Desktop",
            applicationCategory: "GameApplication",
            operatingSystem: "Windows 10, Windows 11 (x64), macOS (Apple Silicon & Intel)",
            description:
              "All-in-one, ultra-fast PC game launcher built with Tauri v2 (Rust) and React: multi-launcher library, Game Launcher Boost, GPU Instant Replay, monthly Wrapped stats, and native Discord Rich Presence.",
            url: canonical,
            downloadUrl: GAME_LAUNCHER_LINKS.release,
            image: `${SITE_ORIGIN}${BASE_PATH}game-launcher-cover.png`,
            screenshot: `${SITE_ORIGIN}${BASE_PATH}screenshots/game-launcher-hero.png`,
            offers: {
              "@type": "Offer",
              price: "0",
              priceCurrency: "USD",
            },
            publisher: { "@id": `${SITE_ORIGIN}${BASE_PATH}#organization` },
          },
        ],
      },
    };
  }

  if (route.kind === "blog") {
    const canonical = `${SITE_ORIGIN}${BASE_PATH}blog/`;
    return {
      routePath: "/blog/",
      title: "Blog — Game Launcher PC Game Launcher Guides, Performance & Replay",
      description:
        "Technical guides for Game Launcher Desktop: Tauri v2 Rust architecture, Game Launcher Boost RAM trimming, AV1 GPU Instant Replay, Wrapped stats, and 8 PC stores.",
      canonical,
      ogType: "website",
      ogImage: `${SITE_ORIGIN}${BASE_PATH}game-launcher-cover.png`,
      jsonLd: {
        "@context": "https://schema.org",
        "@graph": [
          PUBLISHER_ORG,
          {
            "@type": "CollectionPage",
            name: "Game Launcher Blog",
            url: canonical,
            description:
              "Guides and architecture notes for Game Launcher Desktop PC game launcher.",
            inLanguage: "en",
          },
          {
            "@type": "BreadcrumbList",
            itemListElement: [
              {
                "@type": "ListItem",
                position: 1,
                name: "Home",
                item: `${SITE_ORIGIN}${BASE_PATH}`,
              },
              {
                "@type": "ListItem",
                position: 2,
                name: "Blog",
                item: canonical,
              },
            ],
          },
        ],
      },
    };
  }

  const article = getArticleById(route.id);
  const canonical = `${SITE_ORIGIN}${BASE_PATH}blog/${article.id}/`;
  const rawImage = article.mediaType === "screenshot" && article.screenshotSrc
    ? article.screenshotSrc.replace(import.meta.env.BASE_URL || BASE_PATH, "")
    : "game-launcher-cover.png";
  const cleanRelImg = rawImage.replace(/^\/+/, "");
  const ogImage = `${SITE_ORIGIN}${BASE_PATH}${cleanRelImg}`;

  return {
    routePath: `/blog/${article.id}/`,
    title: `${article.title} — Game Launcher`,
    description:
      article.summary.length > 155
        ? `${article.summary.slice(0, 152)}...`
        : article.summary,
    canonical,
    ogType: "article",
    ogImage,
    jsonLd: {
      "@context": "https://schema.org",
      "@graph": [
        PUBLISHER_ORG,
        {
          "@type": "BlogPosting",
          headline: article.title,
          description: article.summary,
          image: ogImage,
          datePublished: article.dateIso,
          dateModified: article.dateIso,
          inLanguage: "en",
          author: {
            "@type": "Organization",
            name: "Game Launcher",
            url: `${SITE_ORIGIN}${BASE_PATH}`,
          },
          publisher: { "@id": `${SITE_ORIGIN}${BASE_PATH}#organization` },
          mainEntityOfPage: {
            "@type": "WebPage",
            "@id": canonical,
          },
        },
        {
          "@type": "BreadcrumbList",
          itemListElement: [
            {
              "@type": "ListItem",
              position: 1,
              name: "Home",
              item: `${SITE_ORIGIN}${BASE_PATH}`,
            },
            {
              "@type": "ListItem",
              position: 2,
              name: "Blog",
              item: `${SITE_ORIGIN}${BASE_PATH}blog/`,
            },
            {
              "@type": "ListItem",
              position: 3,
              name: article.title,
              item: canonical,
            },
          ],
        },
      ],
    },
  };
}
