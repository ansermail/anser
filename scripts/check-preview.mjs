import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import assert from "node:assert/strict";
const root = "dist-preview";
const files = await readdir(join(root, "assets"));
const css = (
  await Promise.all(
    files
      .filter((x) => x.endsWith(".css"))
      .map((x) => readFile(join(root, "assets", x), "utf8")),
  )
).join("\n");
// These utilities belong to shared desktop components, outside Vite's preview root.
for (const utility of [".flex{", ".flex-col{", ".grid{", ".gap-6{"])
  assert.ok(css.includes(utility), `Pages 缺少布局样式 ${utility}`);
const js = (
  await Promise.all(
    files
      .filter((x) => x.endsWith(".js"))
      .map((x) => readFile(join(root, "assets", x), "utf8")),
  )
).join("\n");
assert.ok(!js.includes("__TAURI_INTERNALS__"), "Pages 不得包含原生 IPC 实现");
assert.ok(js.includes("页面预览 · 虚构数据"), "必须明确标记示例数据");
assert.ok(js.includes("页面预览不连接邮箱"), "缺少桌面操作禁用边界");
const html = await readFile(join(root, "index.html"), "utf8");
assert.match(html, /\/assets\//);
console.log(
  "Pages 检查通过：共用界面布局样式、虚构数据、原生桥隔离及发布路径。",
);
const demoHtml = await readFile(join(root, "demo/index.html"), "utf8");
assert.match(demoHtml, /\/assets\//);
assert.match(html, /重要的邮件，留在自己手里/);
assert.ok(js.includes("demo/"), "官网必须提供 Web 演示入口");
assert.ok(js.includes("demo-home-link"), "演示页必须能返回官网");
const privacyHtml = await readFile(join(root, "privacy/index.html"), "utf8");
const termsHtml = await readFile(join(root, "terms/index.html"), "utf8");
const mcpHtml = await readFile(join(root, "mcp/index.html"), "utf8");
assert.match(privacyHtml, /\/assets\//);
assert.match(termsHtml, /\/assets\//);
assert.match(mcpHtml, /<h1>MCP 集成<\/h1>/);
assert.match(mcpHtml, /工作台/);
assert.match(html, /href="\/mcp\//);
assert.ok(
  privacyHtml.includes("Limited Use"),
  "隐私政策静态 HTML 必须包含 Limited Use 声明，供不执行脚本的审核抓取",
);
assert.ok(
  privacyHtml.includes("https://mail.google.com/"),
  "隐私政策静态 HTML 必须说明 Gmail 授权范围",
);
assert.ok(termsHtml.includes("服务条款"), "服务条款静态 HTML 必须包含正文");
assert.ok(
  html.includes("雁信 Anser") && html.includes("本地优先"),
  "首页静态 HTML 必须说明应用名称与用途，供不执行脚本的审核抓取",
);
assert.ok(
  js.includes("Google API 服务用户数据政策"),
  "隐私政策必须声明遵守 Google API 服务用户数据政策",
);
assert.ok(js.includes("Limited Use"), "隐私政策必须包含 Limited Use 声明");
assert.ok(
  js.includes("https://mail.google.com/"),
  "隐私政策必须说明 Gmail 授权范围",
);
const zhSite = JSON.parse(
  await readFile("src/locales/site.zh-CN.json", "utf8"),
);
const enSite = JSON.parse(await readFile("src/locales/site.en.json", "utf8"));
assert.deepEqual(Object.keys(zhSite).sort(), Object.keys(enSite).sort());
for (const key of Object.keys(zhSite))
  assert.ok(enSite[key]?.trim(), `Missing website translation: ${key}`);
const zhLegal = JSON.parse(
  await readFile("src/locales/legal.zh-CN.json", "utf8"),
);
const enLegal = JSON.parse(await readFile("src/locales/legal.en.json", "utf8"));
assert.deepEqual(Object.keys(zhLegal).sort(), Object.keys(enLegal).sort());
assert.equal(
  zhLegal.privacySections.length,
  enLegal.privacySections.length,
  "Privacy policy section count differs",
);
assert.equal(
  zhLegal.termsSections.length,
  enLegal.termsSections.length,
  "Terms section count differs",
);
assert.ok(js.includes("site-demo-frame"), "官网展示区必须嵌入共用演示");
assert.ok(
  !files.some((file) =>
    /^(inbox-dark|archive|rules|compose)-.*\.png$/.test(file),
  ),
  "官网不得打包旧展示截图",
);
console.log(
  "Website checks passed: embedded demo, return navigation and bilingual resources.",
);
