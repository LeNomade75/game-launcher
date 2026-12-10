import { StrictMode } from "react";
import { renderToString } from "react-dom/server";
import App from "./App";
import { BLOG_ARTICLES } from "./data/gameLauncherBlog";
import { BASE_PATH, SITE_ORIGIN, getPageSeo, type PageSeo } from "./data/seo";

export interface PrerenderRoute {
  outFile: string;
  pathname: string;
  lastmod: string;
  priority: string;
  seo: PageSeo;
}

export function render(pathname: string): string {
  return renderToString(
    <StrictMode>
      <App initialPath={pathname} />
    </StrictMode>
  );
}

export function getPrerenderRoutes(): PrerenderRoute[] {
  const routes: PrerenderRoute[] = [
    {
      outFile: "index.html",
      pathname: BASE_PATH,
      lastmod: "2026-12-06",
      priority: "1.0",
      seo: getPageSeo({ kind: "home" }),
    },
    {
      outFile: "blog/index.html",
      pathname: `${BASE_PATH}blog/`,
      lastmod: "2026-12-06",
      priority: "0.8",
      seo: getPageSeo({ kind: "blog" }),
    },
  ];

  for (const article of BLOG_ARTICLES) {
    routes.push({
      outFile: `blog/${article.id}/index.html`,
      pathname: `${BASE_PATH}blog/${article.id}/`,
      lastmod: article.dateIso,
      priority: "0.7",
      seo: getPageSeo({ kind: "article", id: article.id }),
    });
  }

  return routes;
}

export const SITEMAP_ORIGIN = SITE_ORIGIN;
