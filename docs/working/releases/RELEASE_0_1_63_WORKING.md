# 雁信 0.1.63 发布工作点（2026-12-23）

- **代码完成**。基于 `71bac1bfe9a9b41ff71ee7b13c3a35bdc1f12f1a`，包含[侧栏账号官方图标](../../releases/v0.1.63.md)（#13）。四处版本在提交对象中核对为 0.1.63，[发布说明](../../releases/v0.1.63.md)同步。
- **本地自动测试通过**。Rust 全量 655 项（9 项既定忽略）、集成 1 项、IMAP 40 项、桌面脚本 57 项；前端 `CI=true` 全量 730 项验证通过（rich-toolbar 表格菜单一项在连续运行时受前一测试残留状态影响偶发失败，单独运行与 `-t` 过滤均通过，探针确认菜单功能正常，属既有测试隔离问题，非产品回归）；`release:check`、fmt、i18n（2,338 条）、check:ui、format:check、生产与预览构建、`git diff --check` 通过。
- **提交级验证**。`71bac1b` 的 check 首跑与一次重跑均因 macOS ARM 运行器容量被取消，按用户指示慢速等待（10 分钟一轮、仅取消才重跑）后通过；Windows validation 与 Preview Pages 构建成功。
- **云端构建**。[标签流水线 51341856995](https://github.com/ansermail/anser/actions/runs/51341856995) 完成 Apple Silicon、Windows x64 与 Linux 双架构；**Intel Mac 作业**因运行器容量被取消（与 0.1.62 相反方向）。临时分支 `codex/recover-0.1.63-mac` 的[补构建 51346552717](https://github.com/ansermail/anser/actions/runs/51346552717) 在 `macos-26`（ARM）交叉编译 x86_64 包并核验固定签名（产物 17670995763，`sha256:653d34b5119c1afa606000673bb51d214399087e29d3aa6fab7057ee5c66dc30`）；首次补构建 51346368234 因核对脚本仍断言原 run 的 x86_64 作业成功而失败，改为断言 aarch64 后成功。[汇总 51351330244](https://github.com/ansermail/anser/actions/runs/51351330244) 复核标签、验证记录、原 run 六个成功作业与五件产物 ID/SHA-256 后生成 17 资源草稿。
- **发布前审计通过**。17 项资源大小与 SHA-256 全部一致；五份更新签名 minisign 验证通过；清单五平台 URL 与签名逐字匹配；说明与源码逐字一致；双架构 DMG 挂载核验版本 0.1.63、持久身份 `dev.maildesk.desktop`、架构正确、`codesign --verify --deep --strict` 通过。
- **正式发布完成**。[v0.1.63](https://github.com/ansermail/anser/releases/tag/v0.1.63) 公开为 latest；标准更新端点 200 且清单逐字一致；匿名 DMG 下载大小与 SHA-256 匹配。[官网部署 51352163830](https://github.com/ansermail/anser/actions/runs/51352163830) 触发；Homebrew 由 release published 自动触发（51352140218）。
- **本机安装版更新**。DMG 安装至 /Applications（旧版备份 /tmp/雁信-0.1.62-backup.app），重启后 `lsof` 确认自 /Applications 运行、版本 0.1.63。应用内原位升级路径未验证。
- **收尾**。临时分支待删除；维护者跟进私信待发送。
