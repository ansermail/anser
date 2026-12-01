# Google OAuth 应用验证 · 工作点

状态：代码完成、本地检查通过；自有域名 `anser.chaizhou.cn` 已部署并通过 HTTPS 上线；品牌验证已通过并发布，控制台显示“正在向用户显示”；受限范围验证与 CASA 待执行。

## 背景

用户以 Gmail 个人账号的 Google Cloud 项目 `ansermail` 提交品牌验证，被驳回两项：

1. 首页 `https://ansermail.github.io/anser/` 对应的网站未注册到开发者名下，需要先验证首页所有权。
2. 隐私权政策页面 `https://ansermail.github.io/anser/` 内容不足，需要清晰、完整地说明数据收集与使用。

控制台当前状态：发布状态**正式版**、用户类型**外部**（项目不属于任何 Google Workspace 组织，“设为内部”不可用）、OAuth 用户数上限 100 已用 5、数据访问未登记任何范围，验证中心因此显示“无需验证”。

## 关键结论

- Google 明确不接受把首页/隐私政策托管在无法证明子域所有权的第三方平台；`github.io` 即使能通过 HTML 文件完成 Search Console 的 URL 前缀验证，也多次被品牌验证判为“未注册到您的名下”。要过审必须使用自有域名（可在 GitHub Pages 上绑定自定义域名与免费 HTTPS）。
- 雁信运行时请求 Gmail 的 `https://mail.google.com/`（IMAP/SMTP 受限范围）。即使品牌验证通过，受限范围验证仍需提交范围用途、演示视频，并通过 CASA Tier 2 第三方安全评估（每年复审，约 540 美元起）。未完成前，外部用户授权仍会看到“此应用未经 Google 验证”页。
- 仅个人自用或小范围使用时，可继续点“转至雁信（不安全）”完成授权；如不想看到 Google 授权页，可改用 Gmail 应用专用密码（需开启两步验证）。

## 本次代码改动

- 新增隐私政策与服务条款页面：`preview/privacy/index.html`、`preview/terms/index.html` 作为 Vite 多入口，渲染组件 `src/site/legal.tsx`、入口 `src/site/legal-main.tsx`，输出 `https://<域名>/privacy/` 与 `/terms/`。
- 文案位于 `src/locales/legal.zh-CN.json` / `legal.en.json`，中英双语、可切换；隐私政策覆盖 Google 用户数据使用、存储与安全、共享、保留与删除、Limited Use 声明及联系方式，服务条款覆盖许可范围、用户责任、第三方服务、免责与责任限制。
- 官网页脚新增“隐私政策 / 服务条款”入口，站点词典补充 `privacy`、`terms`；新增 `.site-legal-*` 样式与窄屏适配。
- `scripts/check-preview.mjs` 增加隐私/条款页面产物、Google API 服务用户数据政策与 Limited Use 声明、双语条款结构一致性检查。

## 本地验证

- `pnpm build:preview` 通过，`privacy/index.html`、`terms/index.html` 均按根基路径 `/` 输出（自定义域名站点位于根路径）。
- `pnpm check:i18n`（2,246 条）、`pnpm check:ui`、`tsc -b`、Prettier、`git diff --check` 通过。
- 本地静态服务预览确认真实渲染：标题、更新日期、分节正文与页脚正常，窄屏规则已加但未逐档截图。

## 域名与基础设施

- 自有域名选用 `chaizhou.cn`（阿里云 DNS），放弃 `bt66.cn`。新增 `anser` CNAME → `ansermail.github.io`；`@` 增加 Search Console 域验证 TXT（真实值只保存在 DNS 中，不入库）。未改动既有 `www` A、`@` A、`@` MX(QQ)、`img` CNAME 与 `_dnsauth` TXT。
- Search Console 以「域」资源验证 `chaizhou.cn`，DNS TXT 验证已通过，所有权归当前 Google 账号。
- GitHub Pages 自定义域名已设为 `anser.chaizhou.cn`，站点从根路径提供；`http://anser.chaizhou.cn/` 已返回 200。
- 预览流水线新增手动 `force` 输入：`package.json` 为 `0.1.55`、最新正式版为 `0.1.54` 时默认为防误发而推迟部署，验证期间可用 `force=true` 手动部署。

## 部署验证

- 提交 `feat(site): add privacy and terms pages for OAuth verification`（`f89ef53`）并推送 `main`；推送触发的 Pages 因并发被手动部署取代，手动 `force=true` 运行 `46571933883` 成功。
- `https://anser.chaizhou.cn/`、`/privacy/`、`/terms/`、`/demo/` 均返回 HTTP 200，页面资源使用根路径 `/assets/` 并返回 200；隐私页实际渲染包含 Limited Use、`https://mail.google.com/` 与 GitHub 联系方式。
- GitHub Pages 自定义域名 `anser.chaizhou.cn` 已签发证书并开启 `https_enforced`；旧地址 `ansermail.github.io/anser/` 返回 301 跳转到新域名。

## 品牌重新提交

- 品牌塑造已保存：首页 `https://anser.chaizhou.cn/`、隐私政策 `https://anser.chaizhou.cn/privacy/`、服务条款 `https://anser.chaizhou.cn/terms/`、已获授权网域 `chaizhou.cn`。
- 第一次重新提交后，隐私政策“内容不足”已消失；首页仍被判定为“在登录页面之后显示”“未说明应用用途”，且应用名称与首页不一致。
- 原因判断：站点为纯客户端渲染，审核抓取看不到正文。`vite.config.ts` 新增 `preview-static-content` 构建插件，把首页用途与隐私政策/服务条款全文写入 `#root` 静态 HTML；隐私页与条款页的不执行脚本抓取内容已验证。
- 应用名称改为 `雁信 Anser`，首页品牌链接 `aria-label`、首屏眉题与首段文案同步显示 `雁信 Anser`，并补充 `og:site_name` 与 `SoftwareApplication` JSON-LD。
- 第三次重新提交后验证通过，控制台提示 7 天内发布品牌；已在品牌塑造页点击“发布品牌”，验证状态变为“您的品牌已经过验证，正在向用户显示”。

## 未验证

- 数据访问范围登记、受限范围验证、CASA 评估均未执行；`https://mail.google.com/` 属受限范围，未完成前外部用户授权仍可能看到“未经 Google 验证”提示，并受未验证应用用户数上限约束。
- 发布后真实新用户授权页的品牌展示、Windows 与 Intel Mac 客户端未验证。

## 下一步

1. 部署并验证 `https://anser.chaizhou.cn/`、`/privacy/`、`/terms/`、`/demo/` 与 HTTPS。
2. Google Cloud Console → 品牌塑造：首页填 `https://anser.chaizhou.cn/`，隐私政策填 `https://anser.chaizhou.cn/privacy/`，服务条款填 `https://anser.chaizhou.cn/terms/`，已获授权网域填 `chaizhou.cn`，保存后点击“我已解决相关问题”重新提交品牌验证。
3. 品牌已通过；如需对外部用户完全去除提示，登记 `https://mail.google.com/`，提交受限范围验证（用途说明 + 演示视频）并完成 CASA Tier 2（付费、年度复审）。
4. 仅个人自用时可继续在提示页选择继续授权，或改用 Gmail 应用专用密码。
