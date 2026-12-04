# 雁信 0.1.56 发布工作点（2026-12-04）

- **代码完成**。本版交付 Linux 桌面首版与 AppImage 自动更新、邮件活动欢迎页、Windows 安装位置选择、工作台当日清单与三端标题栏改进。四处版本同步至 `0.1.56`，详见 [版本说明](../../releases/v0.1.56.md)。
- **本地检查通过**。`pnpm release:check`、`pnpm format:check`、`pnpm test:desktop`（56 项）、`pnpm test:ci`（105 项 App 测试及其余前端回归）、`pnpm build`、`pnpm build:preview`、`pnpm test:rust`（536 项通过、8 项既定手工用例忽略）、vendored `imap-proto`（40 项）与 `git diff --check` 通过。邮件活动、Linux AppImage、工作台和安装器专项均在前端与桌面脚本回归内。
- **已由 0.1.57 取代**。`v0.1.56` 的 [Release desktop 47338960985](https://github.com/ansermail/anser/actions/runs/47338960985) 在 Linux arm64 包已生成后，因脚本按 `arm64` 查找 Tauri 实际命名的 `aarch64` AppImage 而失败。标签保持不动，修复和正式发布记录见 [0.1.57 发布工作点](RELEASE_0_1_57_WORKING.md)。
