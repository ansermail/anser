# iCloud 邮件接入（2026-11-29，更新：2026-11-30）

- **代码完成**。添加账号提供「iCloud 邮件」入口，地址字段支持 `@icloud.com`、`@me.com`、`@mac.com` 和完整地址。预设使用 `imap.mail.me.com:993/TLS`、`smtp.mail.me.com:587/STARTTLS`，两者共用 App 专用密码。收件默认使用常用 iCloud 域名地址的本地部分，发件默认使用完整邮箱地址。两种用户名均可在高级配置单独调整。凭据沿用现有密码认证和加密存储。
- **自动测试通过**。前端全量 682 项通过，账号与 OAuth 专项 9 项通过，覆盖预设服务器、专用密码提示、旧域名粘贴、收件用户名覆盖和 SMTP 使用完整地址。生产及 Pages 预览构建、shadcn UI 检查、2,130 条双语文案和格式检查通过。
- **场景验收**。本地 Chromium 使用虚构地址走查添加入口，确认图标加载、专用密码指引、IMAP 固定选项、端口与用户名填充，以及 640px 宽窗口内表单和提交按钮可见。Apple 公共端点的 IMAP TLS、SMTP STARTTLS、证书校验及 SMTP AUTH 能力公告已检查。真实 iCloud 账号认证、目录同步、收发及 macOS/Windows 原生界面未验证。
- **云端构建 / 正式发布**未验证。

## 2026-11-30 登录退出失败修复

- **根因**。用户截图显示 `IMAP 登录成功，但退出测试连接失败（imap.mail.me.com:993）：Unable to parse status response`。捆绑 IMAP 客户端的 `Session::logout()` 等待 tagged `LOGOUT` completion；Apple 可先返回未标记 `BYE` 并关闭连接，于是已成功的认证被退出解析错误覆盖。
- **修复**。连接测试只在建立认证会话时把 IMAP 错误返回给用户；认证成功后的 `LOGOUT` 改为 best-effort，解析、传输错误和客户端 panic 均不否决认证结果。SMTP 阶段仍照常执行并独立返回错误。
- **图标**。`icloud.png` 已替换为本地 `icloud.svg`，测试确认 Vite 输出 `data:image/svg+xml`。矢量图来源为 [Simple Icons iCloud](https://cdn.simpleicons.org/icloud)，不宣称是 Apple 官方图标文件。
- **自动测试**。新增 `imap_logout_accepts_bye_without_tagged_completion`，模拟服务端只返回 `BYE` 后断开，确认退出不会抛出或覆盖成功认证。账号弹窗 iCloud 用例、`tsc -b`、Rust 网络目录/退出专项 7 项通过。
- **卡片顺序**。添加账号两列卡片调整为 Gmail/iCloud、Microsoft 365/Outlook，账号弹窗新增顺序断言；同轮前端完整 88 文件、685 项，Rust 完整 522 项通过、5 项既定手工用例忽略，生产与 Pages 预览构建通过。
- **原生界面**。固定签名开发版通过雁信自身 Computer Use 核对 iCloud 服务商按钮显示蓝色矢量云图标，连接表单显示 App 专用密码、`@icloud.com` 和高级配置入口。
- **未验证**。没有使用真实 iCloud App 专用密码重新提交，因此真实账号重新连接、目录同步和收发仍未验收；云端构建与正式发布未验证。

[Apple 邮件服务器设置](https://support.apple.com/zh-cn/102525) · [Apple App 专用密码](https://support.apple.com/102654)
