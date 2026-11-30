# Anser（雁信）

**邮件，自在有序。**

雁信是一款多账号邮件客户端，支持 macOS 与 Windows 10/11 x64。它将不同邮箱的邮件集中呈现，提供清晰的阅读与回复体验，并支持将完整邮件和附件独立保存在本机。

网页预览与桌面共用界面，相关代码推送到 `main` 后自动部署；只展示虚构邮箱，不能实际连接或收发邮件。

[下载最新版本](https://github.com/ansermail/anser/releases/latest) · [产品官网](https://ansermail.github.io/anser/) · [Web 演示](https://ansermail.github.io/anser/demo/) · [使用说明](docs/USAGE.md) · [开发进度](docs/DEVELOPMENT_STATUS.md) · [反馈问题](https://github.com/ansermail/anser/issues/new/choose)

> **0.1.46 Alpha** 已正式发布，支持 Apple Silicon / Intel Mac 与 Windows 10/11 x64。长期稳定性、部分服务商兼容性及真实场景验收仍在持续完善。

0.1.46 启用暖白底、墨绿「大雁传书」图标，并调整邮件列表、设置、写信和工作台的可读性与操作反馈。可从[最新正式版](https://github.com/ansermail/anser/releases/latest)下载安装。详见 [0.1.46 发布说明](docs/releases/v0.1.46.md)。

![雁信的多账号收件箱与邮件阅读界面](docs/screenshots/inbox-demo.png)

_以下截图拍摄于 macOS 上运行的雁信 0.1.49 桌面开发版，使用内置示例邮箱，画面中的账号和邮件均为虚构。_

[在线界面预览](https://ansermail.github.io/anser/demo/)使用虚构邮件，可阅读、搜索、切换主题和调整分栏；不连接真实邮箱、不保存邮件或发送消息。正式桌面包隐藏示例邮箱入口。

0.1.6 已包含按账号设置的邮件签名、可选择的存档保存位置、EML 文件查看和设置页整理，并保留“按对话 / 逐封邮件”切换、连续阅读及服务器已发送副本核对。具体完成项与待办见[开发进度](docs/DEVELOPMENT_STATUS.md)。

0.1.10 已由 GitHub 双架构构建并发布，增加本地全文候选索引、日期筛选和正文检索范围说明；逐封与对话列表改为固定页，解除累计 5000 条限制，并支持远距离连续阅读。完整本地保存、规则、附件预览及 Finder 打开 EML 保留。真实繁忙收件、部分服务商兼容性和正式升级仍在验收。

0.1.11 增加原附件转发与逐项选择、原生文件拖拽及阅读快捷键，并修复筛选菜单层级、日期入口和 HTML 表格窄列排版。双架构安装包与更新资源已核验发布；真实大附件、故障矩阵及原位升级仍独立验收。

0.1.12 已完成双架构发布，增加完整写信默认富文本、正文图片与中英文字体工具，修复图片右键菜单、图片内文字误选和输入选区对比度；更新中心可排版 Markdown 发布说明。真实互发、草稿重开与原位升级仍需下载后验收。

0.1.14 已完成双架构发布：系统通知点击直达对应邮件，正文图片支持加载超时与重试并排除隐藏统计像素误提示，正文右键可打开开发者工具。修复打印权限、账号整行背景与间距、Gmail系统目录分组及目录加载误判，增加本地草稿箱清空入口。真实长期使用与原位升级仍需下载后验收；Apple Developer ID签名与公证尚未完成。

## 主要功能

| 功能       | 说明                                                                                                    |
| ---------- | ------------------------------------------------------------------------------------------------------- |
| 多账号管理 | 统一收件箱、账号独立视图与服务器文件夹树，支持自定义收发服务器。                                        |
| 邮件收取   | IMAP / POP3 收件、SMTP 发件；IMAP IDLE 监听收件箱，定时补查作为补充。                                   |
| 阅读与对话 | 单封邮件独立阅读，有回复引用关系的邮件按往来对话展示；支持搜索、未读、星标及附件筛选。                  |
| 双语翻译   | 点击后在原段落下方显示译文，支持 OpenAI 兼容服务、本机模型、缓存与活动记录；自 0.1.17 提供。            |
| 写信与回复 | 纯文本、富文本、Markdown 与 HTML 正文，草稿自动保存、回复、全部回复、转发及发送预览。                   |
| 附件处理   | 调用系统默认应用预览附件，也可另存到指定位置。                                                          |
| 本地留存   | 按账号选择完整存档或在线阅读；完整原始邮件独立保存，支持备份、恢复与完整性校验。                        |
| 自动归类   | 按账号与多条件配置规则，支持优先级、命中后停止及历史邮件处理。支持本地归类及明确的服务器复制/移动动作。 |
| 桌面集成   | 新邮件与发送结果通知、菜单栏入口、登录自启、本机定时发送及应用内更新。                                  |

### 写信

在同一编辑窗口中管理收件人、正文格式、附件与发送时间。回复默认不附原文，转发默认附原文，也可手动调整；发送预览用于检查最终正文。

![写信窗口中的示例回复草稿、格式工具栏与草稿保存状态](docs/screenshots/compose-demo.png)

### 过滤规则

为项目往来、账单或订阅邮件设置归类条件，减少重复整理。规则支持先预览，再对历史邮件执行。

![按主题自动归入本地文件夹的示例规则](docs/screenshots/rules-demo.png)

## 使用许可

**个人自用免费，包含处理自己的工作邮件；企业统一部署、商业集成或销售需另行授权。**

项目源码公开，采用 [Anser Personal Use License](LICENSE)，不是允许不受限商业使用的 MIT/Apache/GPL 许可。[使用边界与商业授权说明](docs/LICENSING.md)。第三方依赖保留原许可。

## 下载与安装

### Windows 安装

从[官网](https://ansermail.github.io/anser/)选择 Windows，下载 Windows x64 安装程序（文件名以 `_x86_64-setup.exe` 结尾） 并运行。安装器面向 Windows 10/11 x64，默认仅安装给当前用户；缺少 WebView2 时需联网下载运行环境。当前未提供 Authenticode 发布者签名，系统可能显示未知发布者。默认邮件应用由用户在 Windows 系统设置中选择。

### Homebrew 安装（macOS）

Homebrew 配方与应用源码在[同一仓库](https://github.com/ansermail/anser/blob/main/Casks/anser.rb)维护。首次安装先指定仓库来源：

```sh
brew tap --custom-remote ansermail/tap https://github.com/ansermail/anser
brew install --cask ansermail/tap/anser
```

曾添加旧 Tap 的用户先按[迁移说明](docs/HOMEBREW.md#已有旧-tap-的迁移)切换来源，无需重装应用。Homebrew 会按 Mac 架构选择已发布的 DMG 并核对 SHA-256。已由 Homebrew 安装的用户可运行 `brew upgrade --cask ansermail/tap/anser`，也可使用应用内更新。若「应用程序」中已有手动安装的「雁信」，先退出并备份或移走旧应用，再用 Homebrew 安装；邮箱账号和本地存档不会因移走应用包而自动删除。维护方式与验证范围见 [Homebrew 分发说明](docs/HOMEBREW.md)。

### 手动安装（macOS）

1. 前往 [GitHub Releases](https://github.com/ansermail/anser/releases/latest) 下载 DMG。
2. Apple Silicon Mac 选择文件名含 `aarch64` 的版本；Intel Mac 选择含 `x86_64` 的版本。
3. 打开 DMG，将「雁信」拖入「应用程序」，再启动应用。
4. 添加邮箱账号，按服务商要求填写密码、授权码或 OAuth 配置。

当前分发包使用固定免费的项目自签名，未使用 Apple Developer ID 签名或公证；无论采用 Homebrew 还是手动安装，首次启动都可能需要在 macOS「系统设置 → 隐私与安全性」（旧版称「安全与隐私」）中确认打开。应用内更新包有独立签名校验，但这不等同于 Apple 公证。

若已确认安装包来源，并已将「雁信」拖入「应用程序」，也可以在「终端」执行下面这条命令，只清除该应用从网络下载时附带的隔离属性，然后重新打开应用：

```sh
xattr -d -r com.apple.quarantine "/Applications/雁信.app"
```

该命令仅作用于指定的「雁信.app」，不会给应用添加 Apple Developer ID 签名或完成公证；应用安装在其他位置时需替换路径。请只对自己确认来源的安装包执行。

### 应用内更新

正式应用启动后自动检查更新，之后每 6 小时检查一次。发现新版本时，顶部状态区域显示更新图标；也可以在「设置与账号 → 关于与更新」中手动检查。

点击更新入口即可查看发布说明、下载进度，并安装重启。后续升级在当前应用位置完成，无需再次手动拖入「应用程序」。

## 邮箱配置

提供 Gmail、Outlook、Microsoft 365、QQ、网易、腾讯企业邮、网易企业邮及自定义服务器的配置入口。**配置入口不代表所有服务商均已完成真实账号验收**；已使用腾讯企业邮箱与 QQ 邮箱开展实际收发联调，完整结果见 [开发进度](docs/DEVELOPMENT_STATUS.md)。

QQ、网易等服务通常需要先启用 IMAP / POP3 / SMTP 并获取授权码。Gmail 与 Microsoft OAuth 需要配置相应应用的 Client ID，详细步骤与限制见 [使用说明](docs/USAGE.md#连接真实邮箱前)。

## 数据与使用边界

- **本地优先**：账号凭据和模型密钥存入本地加密凭据库，库密钥由系统凭据存储保管，列表索引与操作状态存入本地 SQLite；完整留存的邮件以原始 MIME 文件保存。没有遥测或自动上传正文；主动使用翻译时，可见正文文字会发送至用户配置的模型服务，译文缓存只保存在本机。
- **按账号留存**：关闭本地保存后，新收到的邮件只保留列表信息，正文与附件按需从服务器读取；已有完整存档保留。需要长期保存的邮件，应在服务器删除前完成下载。
- **发送状态**：「发送成功」表示 SMTP 服务器已接受邮件，不等同于最终送达或对方已读。发送结果不明时不会自动重发。
- **后台运行**：关闭窗口后应用仍可收取邮件；完全退出、电脑睡眠或断网时不能继续收取。本机定时发送同样需要应用运行、电脑醒着且 SMTP 可用。
- **备份范围**：存档备份包含邮件、存档元数据、规则和联系人；不包含账号凭据、草稿、待发计划及服务端操作队列。邮件文件尚未进行应用层加密。

具体行为、兼容限制与尚未完成的功能见 [使用说明](docs/USAGE.md) 和 [开发进度](docs/DEVELOPMENT_STATUS.md)。

## 本地开发

技术栈：**React 19 · TypeScript · shadcn/ui · Tauri 2 · Rust · SQLite**。

macOS 开发环境需要 Node.js 22.15 或更新版本、pnpm 10（见 `packageManager`）、Rust 工具链和 Xcode Command Line Tools。CI 当前使用 Rust 1.91.1。

```sh
pnpm install --frozen-lockfile
pnpm desktop
```

`pnpm desktop` 直接运行桌面开发预览，支持真实收发与本地存档，无需重复安装。前端支持热更新，Rust 修改后自动重新编译；本机开发签名要求见 [本地开发与签名](docs/USAGE.md#本地开发与签名)。

仅体验界面：运行 `pnpm dev`，访问 `http://127.0.0.1:1420`，点击「先体验一下」。浏览器演示不连接真实邮箱，也不会发送邮件。

常用检查命令：

```sh
pnpm test:changed
pnpm test:related -- src/components/mail-signatures.tsx
pnpm test
pnpm test:rust
pnpm test:desktop
pnpm format:check
pnpm build
```

`test:changed` 根据当前 Git 改动选择关联测试，`test:related` 根据指定源码文件选择导入它的测试；日常迭代使用这两个入口，交付前仍以完整 `pnpm test` 为准。

所有界面组件统一使用 shadcn/ui，开发约定见 [AGENTS.md](AGENTS.md)。发布构建、密钥配置和 GitHub Actions 流程见 [发布与应用内更新](docs/UPDATES.md)。

## 项目文档

- [文档总览与目录索引](docs/README.md)：文档分类结构、专题方案与历史工作点入口。
- [功能与使用说明](docs/USAGE.md)：具体功能、数据行为及开发运行方式。
- [开发进度与继续检查点](docs/DEVELOPMENT_STATUS.md)：已完成事项、验收证据和剩余任务。
- [发布与应用内更新](docs/UPDATES.md)：构建、签名、版本发布与升级流程。
- [产品需求](PRD.md)与[实施记录](docs/IMPLEMENTATION.md)：需求范围与实现过程。
