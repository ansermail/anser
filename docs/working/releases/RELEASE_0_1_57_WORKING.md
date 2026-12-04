# 雁信 0.1.57 发布工作点（2026-12-04）

- **代码完成**。本版交付 Linux 桌面首版与 AppImage 自动更新、邮件活动欢迎页、Windows 安装位置选择、工作台当日清单与三端标题栏改进。四处版本同步至 `0.1.57`，详见 [版本说明](../../releases/v0.1.57.md)。
- **发布流程修复**。`v0.1.56` 的 Linux arm64 构建成功生成 `.deb`、`.AppImage` 与签名，但打包脚本按 `arm64` 查找 Tauri 实际命名的 `aarch64` AppImage，导致构建作业误报失败。现将源文件名架构与公开产物架构分开映射，并增加桌面脚本回归。`v0.1.56` 标签与源码保持不变，使用 `0.1.57` 重新发布。
- **本地检查通过**。`pnpm release:check`、`pnpm format:check`、`pnpm test:desktop`（57 项）、`pnpm build` 与 `git diff --check` 通过。新增回归检查确认 arm64 打包使用 Tauri 输出的 `aarch64` AppImage 源文件，并将公开产物统一命名为 `arm64`。
- **云端构建与正式发布**。待记录。
- **未验证边界**。待记录。
