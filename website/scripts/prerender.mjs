import fs from "fs";
import path from "path";
import { fileURLToPath, pathToFileURL } from "url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");
const distDir = path.join(rootDir, "dist");
const ssrDir = path.join(rootDir, "dist-ssr");

function escapeHtml(str) {
  return String(str)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function buildSeoHead(seo) {
  const title = escapeHtml(seo.title);
  const desc = escapeHtml(seo.description);
  const canonical = escapeHtml(seo.canonical);
  const ogImage = escapeHtml(seo.ogImage);
  const ogType = escapeHtml(seo.ogType);
  const jsonLd = JSON.stringify(seo.jsonLd);

  return [
    `<title>${title}</title>`,
    `    <meta name="description" content="${desc}" />`,
    `    <link rel="canonical" href="${canonical}" />`,
    `    <meta property="og:type" content="${ogType}" />`,
    `    <meta property="og:site_name" content="Game Launcher" />`,
    `    <meta property="og:title" content="${title}" />`,
    `    <meta property="og:description" content="${desc}" />`,
    `    <meta property="og:url" content="${canonical}" />`,
    `    <meta property="og:image" content="${ogImage}" />`,
    `    <meta name="twitter:card" content="summary_large_image" />`,
    `    <meta name="twitter:title" content="${title}" />`,
    `    <meta name="twitter:description" content="${desc}" />`,
    `    <meta name="twitter:image" content="${ogImage}" />`,
    `    <script type="application/ld+json">${jsonLd}</script>`,
  ].join("\n");
}

async function main() {
  const templatePath = path.join(distDir, "index.html");
  const template = fs.readFileSync(templatePath, "utf8");

  const entryUrl = pathToFileURL(path.join(ssrDir, "entry-server.js")).href;
  const { render, getPrerenderRoutes } = await import(entryUrl);
  const routes = getPrerenderRoutes();

  for (const route of routes) {
    const appHtml = render(route.pathname);
    const seoHead = buildSeoHead(route.seo);

    let html = template.replace(
      /<!--seo-start-->[\s\S]*?<!--seo-end-->/,
      seoHead
    );
    html = html.replace("<!--app-html-->", appHtml);

    const outPath = path.join(distDir, route.outFile);
    fs.mkdirSync(path.dirname(outPath), { recursive: true });
    fs.writeFileSync(outPath, html, "utf8");
    console.log(`Prerendered: ${route.outFile}`);
  }

  // Generate sitemap.xml
  const urlNodes = routes
    .map(
      (r) => `  <url>
    <loc>${escapeHtml(r.seo.canonical)}</loc>
    <lastmod>${r.lastmod}</lastmod>
    <priority>${r.priority}</priority>
  </url>`
    )
    .join("\n");

  const sitemapXml = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${urlNodes}
</urlset>
`;
  fs.writeFileSync(path.join(distDir, "sitemap.xml"), sitemapXml, "utf8");
  console.log(`Generated: sitemap.xml (${routes.length} URLs)`);

  // Generate styled 404.html for GitHub Pages (with helpful links to Home & Blog)
  const notFoundHtml = `<!doctype html>
<html lang="en" class="dark">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <meta name="robots" content="noindex" />
    <title>404 — Page Not Found | Game Launcher</title>
    <link rel="icon" type="image/png" href="/game-launcher/game-launcher-logo.png" />
    <style>
      body { margin: 0; min-height: 100vh; display: grid; place-items: center; background: #1f1f1f; color: #f5f5f5; font-family: system-ui, -apple-system, sans-serif; padding: 24px; }
      .card { max-width: 520px; width: 100%; background: #2a2a2a; border-radius: 28px; padding: 40px 32px; text-align: center; }
      .code { font-family: ui-monospace, monospace; font-size: 13px; color: #6ce0b8; margin-bottom: 12px; }
      h1 { margin: 0 0 12px; font-size: 32px; letter-spacing: -0.04em; }
      p { margin: 0 0 28px; color: #b4b4b4; line-height: 1.6; font-size: 15px; }
      .actions { display: flex; flex-wrap: wrap; gap: 12px; justify-content: center; }
      a { text-decoration: none; border-radius: 999px; padding: 12px 22px; font-size: 14px; font-weight: 600; }
      .primary { background: #24aa84; color: #ffffff; }
      .secondary { background: #383838; color: #f5f5f5; }
    </style>
  </head>
  <body>
    <main class="card">
      <div class="code">404 · PAGE NOT FOUND</div>
      <h1>This page doesn't exist</h1>
      <p>The link may be outdated or mistyped. Jump back to Game Launcher Desktop or browse our guides.</p>
      <div class="actions">
        <a class="primary" href="/game-launcher/">Game Launcher Home</a>
        <a class="secondary" href="/game-launcher/blog/">Read the Blog</a>
      </div>
    </main>
  </body>
</html>
`;
  fs.writeFileSync(path.join(distDir, "404.html"), notFoundHtml, "utf8");
  console.log("Generated: 404.html");

  // Clean up temporary SSR bundle
  fs.rmSync(ssrDir, { recursive: true, force: true });
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
