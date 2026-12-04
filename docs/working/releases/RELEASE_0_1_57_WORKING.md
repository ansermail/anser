# 雁信 0.1.57 发布工作点（2026-12-04）

- **代码完成**。本版交付 Linux 桌面首版与 AppImage 自动更新、邮件活动欢迎页、Windows 安装位置选择、工作台当日清单与三端标题栏改进。四处版本同步至 `0.1.57`，详见 [版本说明](../../releases/v0.1.57.md)。
- **发布流程修复**。`v0.1.56` 的 Linux arm64 构建成功生成 `.deb`、`.AppImage` 与签名，但打包脚本按 `arm64` 查找 Tauri 实际命名的 `aarch64` AppImage，导致构建作业误报失败。现将源文件名架构与公开产物架构分开映射，并增加桌面脚本回归。`v0.1.56` 标签与源码保持不变，使用 `0.1.57` 重新发布。
- **本地检查通过**。`pnpm release:check`、`pnpm format:check`、`pnpm test:desktop`（57 项）、`pnpm build` 与 `git diff --check` 通过。新增回归检查确认 arm64 打包使用 Tauri 输出的 `aarch64` AppImage 源文件，并将公开产物统一命名为 `arm64`。
- **源码验证通过**。提交 `ce38cae2cf512a56f30f493dda914c731a647f26` 的 [Checks 47341868772](https://github.com/ansermail/anser/actions/runs/47341868772)、[Windows validation 47341868685](https://github.com/ansermail/anser/actions/runs/47341868685) 与 [Preview Pages 47341868516](https://github.com/ansermail/anser/actions/runs/47341868516) 全部成功；Windows validation 包含正式安装和 WebView2 启动冒烟。
- **云端构建通过**。标签 `v0.1.57` 的 [Release desktop 47346541885](https://github.com/ansermail/anser/actions/runs/47346541885) 完成 Apple Silicon、Intel Mac、Windows x64 与 Linux `amd64` / `arm64` 构建。先前失败的 Linux ARM64 打包已实际通过，生成 `Anser_0.1.57_arm64.AppImage` 及其更新签名。
- **草稿核验通过**。草稿资源为 17 项，覆盖双架构 Mac DMG/更新包/签名、Windows NSIS/签名、双架构 Linux `.deb`/`.tar.gz`/AppImage/签名及 `latest.json`。发布说明与 [0.1.57 版本说明](../../releases/v0.1.57.md) 逐字一致，`latest.json` 包含五个平台，版本与标签均为 `0.1.57`。
- **正式发布通过**。2026-12-04 14:07:26（UTC）将 [v0.1.57](https://github.com/ansermail/anser/releases/tag/v0.1.57) 公开为 latest，Release ID `469244230`。17 项匿名下载的大小与 SHA-256 全部匹配公开清单，标准更新端点返回 `0.1.57` 与五平台签名项。
- **分发同步通过**。[Homebrew 47350616152](https://github.com/ansermail/anser/actions/runs/47350616152) 的 `brew style`、`audit` 与 `fetch` 通过，并在 [43f7eef](https://github.com/ansermail/anser/commit/43f7eeff86863a592a2f1cf2e35510ce20a73551) 仅更新 `Casks/anser.rb`；版本与双架构 DMG 摘要匹配。官网首页、`/demo/` 与 `/privacy/` 均返回 HTTP 200。
- **未验证边界**。本机未执行 0.1.57 原位升级或 Homebrew 安装/升级；Linux 正式包的图形界面、AppImage 应用内下载替换、真实 IMAP 收发与统信 UOS 兼容性未在目标系统验收；macOS Intel 原生运行未执行。
