import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { readFileSync } from "node:fs";
import path from "node:path";

type LegalSection = { heading: string; body: string[] };
type LegalCopy = {
  privacyTitle: string;
  termsTitle: string;
  updated: string;
  contact: string;
  privacyIntro: string;
  privacySections: LegalSection[];
  termsIntro: string;
  termsSections: LegalSection[];
};

const escapeHtml = (value: string) =>
  value.replace(
    /[&<>"]/g,
    (char) =>
      ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[char] ?? char,
  );

const renderLegal = (copy: LegalCopy, kind: "privacy" | "terms") => {
  const sections =
    kind === "privacy" ? copy.privacySections : copy.termsSections;
  const intro = kind === "privacy" ? copy.privacyIntro : copy.termsIntro;
  return [
    '<div class="prerender-legal">',
    "<p>雁信 Anser · 法律条款</p>",
    `<h1>${escapeHtml(kind === "privacy" ? copy.privacyTitle : copy.termsTitle)}</h1>`,
    `<p>${escapeHtml(copy.updated)}</p>`,
    `<p>${escapeHtml(intro)}</p>`,
    ...sections.map(
      (section) =>
        `<section><h2>${escapeHtml(section.heading)}</h2>${section.body
          .map((paragraph) => `<p>${escapeHtml(paragraph)}</p>`)
          .join("")}</section>`,
    ),
    `<p>${escapeHtml(copy.contact)}</p>`,
    "</div>",
  ].join("");
};

const renderHomeStatic = () =>
  [
    '<div class="prerender-home">',
    "<h1>雁信 Anser</h1>",
    "<p>邮件，自在有序。</p>",
    "<p>雁信（Anser）是面向 macOS、Windows 与 Linux 的本地优先多账号邮件客户端：在同一处收取多个邮箱，把完整邮件与附件保存在自己的电脑上，用规则自动整理往来，内置工作台并支持通过本机 MCP 接入 AI 智能体。</p>",
    "<p>支持 IMAP、POP3 与 SMTP，可离线阅读已完整保存的邮件。个人自用免费，源码公开。</p>",
    '<p><a href="/privacy/">隐私政策</a> · <a href="/terms/">服务条款</a> · <a href="/demo/">在线演示</a> · <a href="/mcp/">MCP 集成</a></p>',
    "</div>",
  ].join("");

const previewMode = (mode: string) => {
  if (mode !== "preview") return null;
  const legal = JSON.parse(
    readFileSync(
      path.resolve(__dirname, "src/locales/legal.zh-CN.json"),
      "utf8",
    ),
  ) as LegalCopy;
  const site = JSON.parse(
    readFileSync(
      path.resolve(__dirname, "src/locales/site.zh-CN.json"),
      "utf8",
    ),
  ) as Record<string, string>;
  return { legal, site };
};

const staticContentPlugin = (mode: string) => ({
  name: "preview-static-content",
  apply: "build" as const,
  transformIndexHtml(html: string, ctx: { path: string }) {
    const data = previewMode(mode);
    if (!data) return html;
    const entry = ctx.path.replace(/^\//, "");
    const markup = entry.startsWith("privacy/")
      ? renderLegal(data.legal, "privacy")
      : entry.startsWith("terms/")
        ? renderLegal(data.legal, "terms")
        : entry.startsWith("mcp/")
          ? `<main><h1>${escapeHtml(data.site.mcpTitle)}</h1><p>${escapeHtml(data.site.mcpIntro)}</p><p>${escapeHtml(data.site.mcpPrerequisite)}</p><h2>${escapeHtml(data.site.mcpTools)}</h2><p>${escapeHtml(data.site.mcpMailRead)}</p><p>${escapeHtml(data.site.mcpWorkRead)}</p><a href="/">${escapeHtml(data.site.mcpHome)}</a></main>`
          : entry === "index.html"
            ? renderHomeStatic()
            : null;
    if (!markup) return html;
    return html.replace(
      '<div id="root"></div>',
      `<div id="root">${markup}</div>`,
    );
  },
});

export default defineConfig(({ mode }) => ({
  root: mode === "preview" ? path.resolve(__dirname, "preview") : __dirname,
  base: "/",
  publicDir: path.resolve(__dirname, "public"),
  build: {
    outDir: path.resolve(
      __dirname,
      mode === "preview" ? "dist-preview" : "dist",
    ),
    emptyOutDir: true,
    ...(mode === "preview"
      ? {
          rollupOptions: {
            input: {
              home: path.resolve(__dirname, "preview/index.html"),
              demo: path.resolve(__dirname, "preview/demo/index.html"),
              privacy: path.resolve(__dirname, "preview/privacy/index.html"),
              terms: path.resolve(__dirname, "preview/terms/index.html"),
              mcp: path.resolve(__dirname, "preview/mcp/index.html"),
            },
          },
        }
      : {}),
  },
  plugins: [react(), tailwindcss(), staticContentPlugin(mode)],
  resolve: {
    alias: [
      ...(mode === "preview"
        ? [
            "@tauri-apps/api/core",
            "@tauri-apps/api/app",
            "@tauri-apps/api/event",
            "@tauri-apps/api/webview",
            "@tauri-apps/plugin-updater",
            "@tauri-apps/plugin-dialog",
          ].map((find) => ({
            find,
            replacement: path.resolve(__dirname, "src/lib/preview-bridge.ts"),
          }))
        : []),
      { find: "@", replacement: path.resolve(__dirname, "src") },
    ],
  },
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  test: {
    setupFiles: "./src/test-setup.ts",
  },
  clearScreen: false,
}));
