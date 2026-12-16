# 雁信 0.1.60 发布工作点（2026-12-16）

- **代码完成**。新增默认关闭的邮件标签页与右键批量关闭菜单，macOS 增加主窗口唤起本地时序诊断。详见[版本说明](../../releases/v0.1.60.md)。
- **场景验收**。Chromium 虚构邮件验证标签切换、正文、窄窗、悬浮与五项右键操作。原生 WebKit 视觉、长时后台白屏复现、正式包原位升级未验证。
- **自动测试**。Rust 库 552 项通过、8 项忽略，进程测试 1 项和 IMAP 40 项通过。桌面脚本 57 项、版本、格式、UI、双语、生产和预览构建通过。与编译并行时四项前端测试触及 5 秒限制。编译结束后单独执行完整 pnpm test:ci，保持原超时和断言，706 项通过。
- **首次云端验证**。866ef44 的 Checks 通过，Windows 前端标签综合用例耗时 5787ms，超过默认 5 秒。将其拆为偏好与重启、正文与目录、右键关闭三项，保留原断言和超时。本机专项通过。
- **最终验证通过**。源码 `2512e1aba1cd8db94c39b61796b6331f27d0b80d` 本机前端 708 项、生产构建和版本检查通过。[Windows validation](https://github.com/ansermail/anser/actions/runs/49718636335) 前端和原生通过。[Checks](https://github.com/ansermail/anser/actions/runs/49718636087) 首轮授权回环测试连接重置并超时，单项本机通过，同一提交重跑通过。
- **云端构建通过**。[Release desktop](https://github.com/ansermail/anser/actions/runs/49722301233) 完成双架构 macOS 自签名、Windows x64 和 Linux 双架构构建。草稿 484294703 的提交、17 项资源、发布说明和五平台更新清单与签名文件匹配。
- **正式发布完成**。[v0.1.60](https://github.com/ansermail/anser/releases/tag/v0.1.60) 为 latest。17 项资源和标准更新端点匿名访问均为 200。[Homebrew](https://github.com/ansermail/anser/actions/runs/49724130732) 更新至 55d1afc，两份 DMG 的 SHA-256 与配方一致。[Pages](https://github.com/ansermail/anser/actions/runs/49724222645) 部署成功，五个页面返回 200，三端九个下载链接匹配正式资源。实际原位升级未验证。
