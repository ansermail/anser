# 雁信 0.1.55 发布工作点（2026-12-01）

- **代码完成**。本版交付外置插件平台、网易标签外置插件、品牌化网页登录窗口、网页会话失效提示与父域 Cookie 兼容，四处版本同步至 `0.1.55`，详见 [版本说明](../../releases/v0.1.55.md)。插件仓库改动提交 `55ec1a8`，插件版本 `2.0.1`。
- **独立插件发布**。标签 `v2.0.1` 推送后 [Publish plugin 46567597494](https://github.com/ansermail/anser-plugin-netease-tags/actions/runs/46567597494) 成功发布正式 ZIP；匿名下载 SHA-256 为 `05318bfa81dbec7914a5ed2ba194037ad2b1cd22f710cf0df200e580fbb7cd39`（290,919 字节），包含 `plugin.json`（`2.0.1`、API v2）、`LICENSE` 与 `module.wasm`。
- **自动测试通过**。`pnpm check:ui`、`pnpm check:i18n`（2,246 条双语键）、`pnpm format:check`、`pnpm release:check`、`git diff --check`、`cargo fmt --check` 通过。完整前端 91 个文件 692 项（`App.test.tsx` 104 项）、Rust 531 项通过且 8 项既定手工用例忽略、桌面脚本 52 项、vendored IMAP 40 项通过。`pnpm build` 与 `pnpm build:preview` 通过。正式 v2.0.1 ZIP 的宿主安装/运行/标签投影集成测试与公开 Release 安装测试通过。沙箱内 Rust 测试因回环端口被拒绝，已在沙箱外复跑通过。
- **真实场景验收**。沿用 [外置插件工作点](../features/EXTERNAL_PLUGINS_WORKING.md) 的 Apple Silicon 原生验收：插件安装、网页登录返回、企业邮真实同步与投影、会话失效提示与重新授权恢复均已核对；公开 v2.0.1 包与 Windows、Intel Mac 原生安装未验证。本轮发版未新增真实收发操作。
- **云端构建**。未执行。
- **正式发布**。未执行。
