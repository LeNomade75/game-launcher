import { BLOG_ARTICLES, getArticleById, type ArticleId } from "./kuroBlog";
import { KURO_LINKS } from "./kuroData";

export const SITE_ORIGIN = "https://blasteur1916.github.io";
export const BASE_PATH = "/kuro-launcher/";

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
  name: "Kuro",
  url: `${SITE_ORIGIN}${BASE_PATH}`,
  logo: {
    "@type": "ImageObject",
    url: `${SITE_ORIGIN}${BASE_PATH}kuro-logo.png`,
    width: 1024,
    height: 1024,
  },
  sameAs: [KURO_LINKS.github, KURO_LINKS.discord],
};

export function getPageSeo(route: RouteView): PageSeo {
  if (route.kind === "home") {
    const canonical = `${SITE_ORIGIN}${BASE_PATH}`;
    return {
      routePath: "/",
      title: "Kuro — Free PC Game Launcher for Windows, macOS & Linux with Auto-Clips",
      description:
        "One launcher for Steam, Epic, Riot, Battle.net, Ubisoft, EA, GOG, Xbox, Rockstar & RecompLauncher: Medal-style auto-clips, zero-copy GPU replay, game boost, silent updates.",
      canonical,
      ogType: "website",
      ogImage: `${SITE_ORIGIN}${BASE_PATH}kuro-cover.png`,
      jsonLd: {
        "@context": "https://schema.org",
        "@graph": [
          PUBLISHER_ORG,
          {
            "@type": "SoftwareApplication",
            "@id": `${canonical}#software`,
            name: "Kuro Desktop",
            applicationCategory: "GameApplication",
            operatingSystem: "Windows 10, Windows 11, macOS, Linux",
            softwareVersion: "1.8.0",
            license: "https://polyformproject.org/licenses/noncommercial/1.0.0/",
            featureList: [
              "Unified library: Steam, Epic Games, Riot, Battle.net, Ubisoft Connect, EA App, GOG, Xbox, Rockstar Games Launcher, RecompLauncher, Prism Launcher",
              "Medal-style auto-clips: VALORANT kill feed, CS2, Dota 2 and League of Legends kill chains",
              "Zero-copy GPU instant replay (NVENC, AMF, Quick Sync)",
              "Game boost: dedicated GPU, power mode, background apps held back",
              "Silent signed auto-updates",
              "Playtime stats, Wrapped and Discord Rich Presence",
            ],
            description:
              "Free, lightweight PC game launcher built with Tauri v2 (Rust) and React for Windows, macOS and Linux: every store in one library, Medal-style auto-clips, zero-copy GPU instant replay, game boost and silent updates.",
            url: canonical,
            downloadUrl: KURO_LINKS.release,
            image: `${SITE_ORIGIN}${BASE_PATH}kuro-cover.png`,
            screenshot: `${SITE_ORIGIN}${BASE_PATH}screenshots/kuro-hero.png`,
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
      title: "Kuro Blog — Auto-Clips, GPU Replay, Game Boost & Launcher Guides",
      description:
        "Guides for Kuro: VALORANT auto-clips, zero-copy GPU replay, what really boosts FPS on a gaming laptop, Rockstar & RecompLauncher support, Linux and macOS.",
      canonical,
      ogType: "website",
      ogImage: `${SITE_ORIGIN}${BASE_PATH}kuro-cover.png`,
      jsonLd: {
        "@context": "https://schema.org",
        "@graph": [
          PUBLISHER_ORG,
          {
            "@type": "CollectionPage",
            name: "Kuro Blog",
            url: canonical,
            description:
              "Guides and architecture notes for Kuro Desktop PC game launcher.",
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
    : "kuro-cover.png";
  const cleanRelImg = rawImage.replace(/^\/+/, "");
  const ogImage = `${SITE_ORIGIN}${BASE_PATH}${cleanRelImg}`;

  return {
    routePath: `/blog/${article.id}/`,
    title: `${article.title} — Kuro`,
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
            name: "Kuro",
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
