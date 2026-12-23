# 开发计划与继续检查点（更新：2026-12-23）

依据 PRD 第 5、8、9 节、实施记录和当前代码核查。当前仍为 Alpha；功能代码已存在与真实场景验收通过分别记录。早期回归使用临时存储/演示数据；2026-10-05 用户授权后增加当前腾讯企业邮箱与 QQ 邮箱互发测试，未向其他地址发送，未删除真实邮件。

## [邮件列表退订](working/features/UNSUBSCRIBE_WORKING.md)（2026-12-23，开发版）

- **代码完成**。`feat/unsubscribe`（基线 `a568f9f`，已合并 main `837f29e`，含 send_draft）新增 RFC 2369/8058 退订：`unsubscribe.rs` 按需解析存档原件（MIME 不可变、无迁移）、`network.rs` 可注入传输执行一键 HTTPS POST（无凭据、不跟随重定向、系统 TLS）、`get_unsubscribe_info`/`unsubscribe_mail` 命令、阅读栏「退订」按钮（一键 AlertDialog 确认显示目标主机 / manual 外链 / mailto 草稿预填）、MCP `unsubscribe_mail`（写门 + destructiveHint，工具总数 25→26）。设计、守卫与缺口见[退订工作点](working/features/UNSUBSCRIBE_WORKING.md)。
- **自动测试通过**。Rust 全量 655 项库测试（9 项既定忽略）与 1 项 MCP stdio 集成测试通过；前端退订组件 8 项、mcp-setup 5 项、App 交互 111 项通过；`cargo fmt --check`、`pnpm check:i18n`（2,338 条）、`pnpm check:ui`、`pnpm format:check`、`git diff --check` 通过。
- **真实场景验收（一键路径）通过**。2026-12-23 经用户逐封确认，对 QQ 邮箱 Coursera 促销邮件用生产代码路径向真实端点直连发送一键 POST，服务器 2xx、`status=unsubscribed`；临时测试跑完即删。手动 https / mailto-only 真实端点与原生实机走查未验证。
- **云端构建完成**。标签流水线五平台中四平台直接成功，Apple Silicon 因运行器容量由临时分支 Intel 交叉补构建；17 资源草稿经逐项审计。见[0.1.62 发布工作点](working/releases/RELEASE_0_1_62_WORKING.md)。
- **正式发布完成**。随 [v0.1.62](https://github.com/ansermail/anser/releases/tag/v0.1.62) 公开为 latest（2026-12-23 20:04）。

## [0.1.63 已发布](working/releases/RELEASE_0_1_63_WORKING.md)（2026-12-23）

- **代码完成**。`71bac1b` 同步四处版本与[发布说明](releases/v0.1.63.md)，含侧栏账号官方图标（#13）。
- **本地自动测试通过**。Rust 655 项、集成 1 项、IMAP 40 项、桌面 57 项、前端 730 项（rich-toolbar 一项既有测试隔离问题单独复跑通过）；静态门禁与双构建通过。
- **云端构建完成**。check 经慢速等待容量后通过；Intel Mac 作业容量不足由 ARM 交叉补构建（与 0.1.62 方向相反），五平台产物逐项审计。
- **正式发布完成**。v0.1.63 公开为 latest，更新端点与匿名下载核验通过；官网部署与 Homebrew 自动触发；本机安装版已更新。

## [0.1.62 已发布](working/releases/RELEASE_0_1_62_WORKING.md)（2026-12-23）

- **代码完成**。`1df19b3` 同步四处版本与[发布说明](releases/v0.1.62.md)，含退订（#12）、EWS 自动发现（#11）、MCP send_draft（#8）、Exchange 官方图标（#9）。
- **本地自动测试通过**。Rust 655 项、集成 1 项、IMAP 40 项、桌面脚本 57 项、前端 730 项（含单独复跑的并行抖动项）；格式、版本、UI、双语、生产与预览构建通过。
- **场景验收**。退订一键路径真实端点通过（用户逐封确认）；手动/mailto 真实端点与原生走查未验证。
- **云端构建完成**。提交级验证全绿后推标签；ARM 运行器容量不足由 Intel 交叉补构建，五平台产物 ID/SHA-256 与签名逐项审计。
- **正式发布完成**。v0.1.62 公开为 latest，更新端点、匿名下载、官网 0.1.62 版本块核验通过；Homebrew 自动触发。本机安装版已更新。

## [MCP send_draft 显式发信](working/features/MCP_WORKING.md)（2026-12-23，开发预览）

- **代码完成**。新增 `send_draft` MCP 工具：两步设计（`create_draft` 先写草稿、`send_draft` 按 `draftId` 显式发送），复用桌面 `network::send` 入口（SMTP/EWS、钥匙串、PGP 与去重守卫沿用），写模式共 25 项工具（单账号写入 17 项），`destructiveHint=true`。MCP 层复用 outbox 锁定谓词拒绝已有发送记录的草稿，后端守卫保证结果不明绝不自动重发。边界变更提案：仅解除对外发信的桌面独占，收取/服务器移动删除/附件导出/凭据仍桌面独占。同步更新 USAGE、IMPLEMENTATION、官网 `/mcp/` 手册与双语文案。
- **自动测试通过**。TDD 4 项新 MCP 测试 RED→GREEN；Rust 全量 624 项库测试（9 项既定忽略）与 1 项 MCP stdio 集成测试通过；`cargo fmt --check`、`pnpm check:i18n`（2,326 条）、`pnpm check:ui`、`pnpm format:check`、`git diff --check` 通过；前端 `mcp-setup` 5 项与 `App.test.tsx` 111 项通过。
- **真实场景验收＝未验证**。经 MCP 的真实服务器发送未执行；钥匙串成功路径由既有 `send_with` 测试覆盖；真实客户端 destructiveHint 确认交互未验证。
- **云端构建＝未验证**。
- **正式发布＝未验证**。

## [0.1.61 已发布](working/releases/RELEASE_0_1_61_WORKING.md) · 小屏自适应与 Exchange 邮箱（2026-12-23）

- **代码完成**。同步版本和[发布说明](releases/v0.1.61.md)，包含三栏、两栏、单栏切换与 Exchange EWS 支持及修复。
- **本地自动测试通过**。前端 717 项、桌面脚本 57 项、Rust 库 619 项（另忽略 9 项）、集成测试 1 项、IMAP 40 项通过。格式、版本、UI、双语、生产和预览构建通过。
- **场景验收**。Chrome 虚构数据通过 707/708、995/996 像素临界宽度与 680×650 单栏阅读和返回检查。原生安装版小屏、原位升级及本轮 Exchange 实网未验证。
- **云端构建完成**。固定源码 `8fa578c` 的 Checks、Windows validation 与 Pages 构建通过。GitHub ARM 运行器容量不足，Apple Silicon 包由 Intel Mac 补构建，五个平台完成后独立汇总和审计。
- **正式发布完成**。[v0.1.61](https://github.com/ansermail/anser/releases/tag/v0.1.61) 已公开为 latest，17 项资源、五平台更新签名、标准更新端点、官网和 Homebrew 已核验。以下为各开发阶段的历史记录。

## [Exchange EWS 复核](working/features/EWS_EXCHANGE_WORKING.md)（2026-12-23，开发版）

- **代码完成**。接入 [PR #7 作者补交的两笔修复](https://github.com/ansermail/anser/pull/7#issuecomment-7977774085)，覆盖密送、截断响应、目录重名、换服务器、连接验证等问题。复测发现标准分页和独立已读事件仍未处理，已补齐这两条路径。
- **自动测试通过**。原 9 项复现用例从 7 项通过提升到全部通过。最终 Rust 库 619 项通过、9 项既定忽略，集成测试 1 项与 vendored imap-proto 40 项通过。Rust 格式及差异检查通过。本轮无前端改动，未重跑前端测试。
- **真实场景验收**。本轮仅使用模拟响应和临时库。Exchange 密送实际投递与地址隐藏、真实多页邮箱及跨设备已读同步未验证。
- **云端构建**。未验证。
- **正式发布**。未验证。

## 窗口自适应与读写布局（2026-12-23，基于 0.1.60 的本地开发版）

- **追加调整**。单栏邮件操作栏移到「返回邮件列表」下方，发件人与收件人连续显示，键盘焦点同步调整。专项测试 15 项、格式检查、生产与网页预览构建通过，Chrome 和独立 macOS WKWebView 使用虚构数据复核。安装版、Windows、Linux、真实触屏、云端构建和正式发布未验证。
- **首轮代码完成**。[走查、修复对照图与实测数据](working/features/ADAPTIVE_LAYOUT_AUDIT_WORKING.md)。先修复长主题、目录标题与写信预览，再补齐三栏、两栏和单栏切换、工作台当日清单与设置导航。主窗口下限调为 680×650，保留默认尺寸和用户拖动宽度。
- **首轮自动测试通过**。`pnpm test:ci` 前端 713 项（602 + 111）、`pnpm test:desktop` 桌面脚本 57 项、UI、双语、类型、格式、生产与网页预览构建通过。
- **真实场景验收**。Chrome 及独立 macOS WKWebView 使用虚构数据核对临界宽度。已安装客户端、原生桌面分屏、外部 EML 窗口、Windows、Linux、真实触屏和系统显示缩放未验证。
- **云端构建**。未验证。
- **正式发布**。未验证。

## [Exchange 初版开发记录](working/features/EWS_EXCHANGE_WORKING.md) · Exchange EWS 账户支持（2026-12-18）

- **代码完成**。新增 `ews` 协议后端与「Exchange（EWS）」账号入口，覆盖手写 NTLMv2 认证、可注入传输的 EWS SOAP 客户端、账号模型与表单校验、文件夹发现与增量同步、已读回写、CreateItem SendAndSaveCopy 发信/定时发信及连接测试；IMAP/POP3/SMTP 既有行为不变。Tasks 1–5 提交范围 `56545c9..c68950d`（11 个提交），每个任务经独立评审通过。设计取舍、验证证据与已知边界见 [EWS 工作点](working/features/EWS_EXCHANGE_WORKING.md)。
- **自动测试通过**。Rust 全量 602 项通过、9 项既定忽略，另有 1 项集成测试；vendored `imap-proto` 40 项通过。`cargo fmt --check`、`pnpm check:ui`、`pnpm check:i18n`（2,320 条双语键）、`pnpm format:check`、`pnpm build` 与 `git diff --check` 通过；`pnpm test:changed` 在纯文档改动下无用例入选，另行直跑 account-dialog / remove-account-dialog / remote-folder-actions 三个 EWS 相关前端文件，17 项全部通过。逐项命令与结果见 [EWS 工作点](working/features/EWS_EXCHANGE_WORKING.md)。
- **真实场景验收＝通过（2026-12-22，用户明确授权的例外，Task 7）**。内网 Exchange 2010（mail.example.internal，主机名脱敏）直连、无代理、TLS 系统信任链校验：NTLM 握手末腿 HTTP 200，生产 Type3 的企业域形态（key 与域字段自洽）被服务器接受（此前遗留裁定就此实证，无需改码）；FindFolder 返回 9 个文件夹；INBOX 同步入库 76 封，最新一封 MIME 存档与 GetItem 原件逐字节一致且检索/FTS 可命中；自发自收「雁信联调」（收件人仅本人公司邮箱，地址脱敏）经 send_with + 仓库投递核心完成，CreateItem 正面成功凭据、outbox sent、Sent 文件夹同步带回服务器副本、INBOX 收到自收副本；已读回写 UpdateItem Success 且新 ChangeKey 持久化；清理仅按精确 ItemId 删除本次自建两封（MoveToDeletedItems 可恢复），同步 Delete 事件确认墓碑。凭据经钥匙串→stdin→内存，不入 argv/日志/Git；临时 harness 与临时库运行后销毁。未验证：云端构建、正式发布、PGP+EWS 实网发送（无 PGP 密钥）、定时发送实网、MIC 路径（服务器 Type2 无 AvFlags）。详见 [EWS 工作点](working/features/EWS_EXCHANGE_WORKING.md)。
- **云端构建＝未验证**。
- **正式发布＝未验证**。未验收分支不混入正式发布。

## [0.1.60 已发布](working/releases/RELEASE_0_1_60_WORKING.md) · 邮件标签页与 macOS 后台恢复核查（2026-12-16）

- **标签右键菜单与悬停调整（2026-12-16）**。代码完成。未选中标签悬停时显示独立圆角底色。右键可关闭本页、其他、左侧、右侧或全部标签，当前邮件未被关闭时保留正文。标签交互专项测试、UI、双语、格式、生产与演示构建通过。Chromium 用虚构邮件实测五项操作和正文切换通过。原生 WebKit 场景未验证。
- **代码完成**。应用偏好新增默认关闭的「邮件标签页」。启用后单击邮件打开独立标签，栏内只显示已打开的邮件，选中标签和正文共用邮件 ID。macOS 增加窗口返回前台时的本地时序记录。[邮件标签页工作点](working/features/MAIL_READER_TABS_WORKING.md) · [后台恢复工作点](working/features/MACOS_WINDOW_RESUME_WORKING.md)
- **自动测试通过**。首轮前端 706 项与 Rust 库 552 项（8 项既定忽略）。调整标签后，`App.test.tsx` 107 项通过，覆盖打开、去重、正文切换、选中后换目录、关闭及重启。UI、双语、格式、生产与演示预览构建通过。
- **场景验收**。本机固定签名开发预览已启动。Chromium 使用示例邮件，在宽窗和窄窗验证透明标签栏、长标题截断、点击标签更新正文、下拉切换和关闭后的正文。用户报告白屏的入口是 macOS 菜单栏图标。安装版记录未对到白屏时点，新标签栏原生视觉与长时后台复现未验证。
- **云端构建、正式发布完成**。最终前端 708 项通过，五平台构建、17 项资源、更新端点、Homebrew 和官网均已核验。

## 已发布 · 0.1.59 高频磁盘读写与 SQLite WAL 抖动优化（2026-12-10）

- **代码完成**。实测 0.1.58 长时运行进程空闲写入约 `375–450 KB/s`（约 3.8 天累计 136 GB）、60 秒内读取 `78.1 MB`（含单次 0 新增收件箱补查与列表扫描尖峰，3.8 天累计 459 GB），空闲平均 CPU `8.89%`。核心原因：（1）`Store::db()` 无连接复用叠加 11 个高频后台轮询线程每秒约 19–20 次开关库导致反复触发 `sqlite3WalClose` 删建 `-wal`/`-shm` 与 `sqlite3InitOne`；（2）`merge_remote_flags` 在状态未变时仍全量读取含正文的 `messages` 表；（3）前端每 20 秒 `mail_page` 刷新在 `query_revision` 未变时仍全扫 `search_documents`（30.8 MB 含正文列）与 `message_listing`。现已完成五项修复：（1）`Store` 新增上限 6 条的 `PooledConnection` 连接池（归还自动回滚未提交事务，托盘退出清理空闲连接）；（2）`merge_remote_flags` 先查不含 `$.body` 的 `message_listing` 预筛，仅对确有变更的邮件开启 `BEGIN IMMEDIATE` 读写 `messages`；（3）同步目录前一次读取 `sync_failures` 失败键跳过逐封 `DELETE`，为 `prune_sync_failures`、`restore_folder_trust` 增加只读快路径，`Store::log` 合并为单事务；（4）`operations`、`directory_operations`、`sent_uploads`、`archive_jobs`、`rule_runs`、`eml_imports`、`claim_scheduled` 与 `realtime` 改用 `WakeSignal` 事件唤醒 + 30 秒低频兜底（`work_items` 提醒调为 15 秒）；（5）`mail_page` 按 `(query_revision, scope, limit)` 缓存首页 `PageRows` 并为 `search_documents` 增补不破坏 schema 版本兼容的标量覆盖索引 `search_listing_meta`。四处版本同步至 `0.1.59`，发布说明见 [v0.1.59.md](releases/v0.1.59.md)，相关约束已沉淀至 [性能优化规范](guidelines/performance.md)。
- **自动测试通过**。新增 5 项 Rust 回归测试（连接池复用与 `-shm` inode 稳定及未提交回滚、无变更 `merge_remote_flags` 跳过写锁与 `messages`、`WakeSignal` 防丢失唤醒、`Store::log` 单事务 500 条上限、`mail_page` 版本缓存命中与失效），`pnpm release:check`、`pnpm format:check`、`cargo fmt --check`、`pnpm test:desktop`（57 项）、`pnpm build`、`pnpm build:preview`、全量前端 `pnpm test:ci`（含 `App.test.tsx` 106 项）、Rust 全量 551 项库测试（8 项既定忽略）与 1 项 `mcp_stdio` 进程测试、vendored `imap-proto` 40 项与 `git diff --check` 全部通过。提交 `a534b6d` 的 [Checks 48467193335](https://github.com/ansermail/anser/actions/runs/48467193335)、[Windows validation 48467193252](https://github.com/ansermail/anser/actions/runs/48467193252) 与 [Preview Pages 48467193255](https://github.com/ansermail/anser/actions/runs/48467193255) 全部成功。
- **场景验收（本机固定签名开发版实测）**。同机同资料库（130 MB / 10,230 封邮件、5 个真实 IMAP 账号）用 `proc_pid_rusage` 同口径对比：0.1.58 60 秒基线物理写入 `24,060 KB（401.0 KB/s）`、逻辑写 `40,128 KB（668.8 KB/s）`、读取 `78,096 KB（1,301.6 KB/s）`、平均 CPU `8.89%`；修复后固定签名开发版含完整 5 分钟 5 账号同步周期（150 秒）总写入 `1,064 KB（7.09 KB/s，-98.2%）`、稳态 60 秒物理与逻辑写入均为 **`0.0 KB（-100%）`**、读取 `1,008 KB`（后 45 秒连续 **`0.0 KB`**）、平均 CPU **`0.30%（-96.6%）`**，`mail.sqlite3-shm` inode 全程未变。
- **云端构建与正式发布通过**。[Release desktop 48469183728](https://github.com/ansermail/anser/actions/runs/48469183728) 完成五平台 17 项资产与草稿（Release ID `476166248`），独立核验资产数、版本号、`latest.json` 五平台与发布说明一致后公开 [v0.1.59](https://github.com/ansermail/anser/releases/tag/v0.1.59) 为 `latest`，17 项资产与标准更新端点匿名访问全部 HTTP 200。[Update Homebrew Cask 48471307386](https://github.com/ansermail/anser/actions/runs/48471307386) 于 [a4e7441](https://github.com/ansermail/anser/commit/a4e7441) 更新配方至 `0.1.59`；[Preview Pages 48471312892](https://github.com/ansermail/anser/actions/runs/48471312892) 部署成功，官网五个入口全部返回 HTTP 200。
- **未验证边界**。数天长时连续运行验证、本机 0.1.59 原位升级与 Homebrew 升级、Windows / Linux 正式包实机 I/O 对比及统信 UOS 兼容性仍未执行。详见 [0.1.59 发布工作点](working/releases/RELEASE_0_1_59_WORKING.md)。

## 已发布 · 0.1.58 本机 MCP 24 项工具、通用欢迎页与官网升级（2026-12-06）

- **代码完成**。本机 MCP 工具扩展至 **24 项**（默认只读 14 项、追加 `--mcp-write` 解锁 24 项；`--mcp-account` 单账号只读 10 项 / 写入 16 项），覆盖会话上下文、附件元信息、邮箱概览、年度活动统计、标签管理、本地归档、回复/编辑/删除草稿、批量标记与工作台全流程；欢迎页改为轻量快捷栏与 shadcn 通用配置弹窗；官网首页与 `/mcp/` 统一深色视觉并补齐工作台演示、MCP 能力区与 Linux 三端下载；同时随版发布 macOS 启动白屏与侧栏导航修复。四处版本同步至 `0.1.58`，发布说明见 [v0.1.58.md](releases/v0.1.58.md)。
- **自动测试通过**。`pnpm release:check`、`pnpm format:check`、`cargo fmt --check`、`pnpm test:desktop`（57 项）、`pnpm build`、`pnpm build:preview`、全量前端 `pnpm test:ci`（含 `App.test.tsx` 106 项）、Rust 全量 546 项库测试（8 项既定忽略）与 1 项 `mcp_stdio` 进程测试、vendored `imap-proto` 40 项与 `git diff --check` 全部通过。提交 `ceafa19` 的 [Checks 47611181803](https://github.com/ansermail/anser/actions/runs/47611181803)、[Windows validation 47611181823](https://github.com/ansermail/anser/actions/runs/47611181823)（含安装、WebView2 与 MCP 14 项只读工具冒烟）与 [Preview Pages 47611181844](https://github.com/ansermail/anser/actions/runs/47611181844) 全部成功。
- **场景验收**。隔离浏览器在 1440×900 与 390×844 核对新版首页、`/mcp/` 与 `/demo/` 欢迎页并修复视觉细节；本机用 `src-tauri/target/debug/anser --mcp` 对真实资料库做严格只读 stdio 实测，13 项只读工具现场返回 `isError=False`（`get_draft` 因无草稿由隔离单测覆盖）。
- **云端构建与正式发布通过**。[Release desktop 47612938630](https://github.com/ansermail/anser/actions/runs/47612938630) 完成五平台 17 项资产与草稿（Release ID `470933052`），独立核验资产数、版本号、`latest.json` 五平台与发布说明一致后公开 [v0.1.58](https://github.com/ansermail/anser/releases/tag/v0.1.58) 为 `latest`，17 项匿名访问全部 HTTP 200。[Update Homebrew Cask 47614184823](https://github.com/ansermail/anser/actions/runs/47614184823) 于 [5dbff41](https://github.com/ansermail/anser/commit/5dbff41) 更新配方至 `0.1.58`；[Preview Pages 47614292461](https://github.com/ansermail/anser/actions/runs/47614292461) 已上线新版官网，首页、`/mcp/`、`/demo/`、`/privacy/` 与 `/terms/` 全部返回 HTTP 200。
- **未验证边界**。本机原位升级、Homebrew 安装/升级、MCP 写入工具对真实库实机写入、三平台正式安装包原生图形界面与原生剪贴板、外部客户端挂接新 24 项工具、Linux AppImage 原位更新与统信 UOS 仍未执行。详见 [0.1.58 发布工作点](working/releases/RELEASE_0_1_58_WORKING.md)与 [MCP 工作点](working/features/MCP_WORKING.md)。

## 本地修复 · macOS 启动白屏与侧栏邮件列表等待（2026-12-05）

- **定位及代码完成**。0.1.57 的 macOS 登录现场中，原生窗口比 WebKit 主页面提前约 16 秒显示。改为等待主界面挂载后显示，重复的后台自启动请求不改变窗口，采用 Tauri 2.12.2 的 LaunchServices 重开实现。
- **侧栏复现**。暂缓首次「全部邮件」查询可复现「星标邮件」查询一直排队，设置、通讯录和过滤规则在同一用例中仍可切换。刷新按当前查询合并，切换筛选范围立即发起新查询，迟到的结果不覆盖当前页面。升级现场的点击时序和所有侧栏入口失效仍未复现。
- **本地验证**。生产构建、Rust 538 项（8 项既定忽略）、桌面脚本 57 项和前端 App 106 项通过。固定签名开发版实测主界面挂载后显示窗口。真实冷登录、实际安装更新后的重开、云端构建及正式发布未验证。详见 [macOS 启动白屏与侧栏工作点](working/features/MACOS_LOGIN_WHITE_SCREEN_WORKING.md)。

## 待实机验收 · 欢迎页与邮件活动（2026-12-04）

- **代码完成**。右侧默认打开欢迎页。点击两页的品牌 Logo 往返切换，手动收取仍可从邮件列表发起。年度热力图下新增收发联系人前三名，颜色随应用明暗主题变化。
- **自动测试**。生产与演示构建、UI、双语、2 项前端专项及 2 项 Rust 专项通过。见 [邮件活动工作点](working/features/MAIL_ACTIVITY_WORKING.md)。
- **场景验收**。浏览器演示邮箱确认 Logo 双向切换、按年份及邮箱刷新排行、窄窗排行布局，以及模拟系统明暗切换后热力图、卡片和条形颜色即时变化。macOS 固定签名开发预览由当前工作树运行。桌面真实邮箱的排行与系统主题联动未验证。
- **云端构建、正式发布**未验证。
- **收件排行修正**。本地索引只读核对发现共用通知地址合计被冠以其中一个显示名，已改为按 From 地址和显示名分别计数。固定签名桌面预览的收件前三名逐项与独立只读查询相符。见 [邮件活动工作点](working/features/MAIL_ACTIVITY_WORKING.md)。
- **排行显示**。收发榜单统一显示完整的小写邮箱地址，继续按既有口径忽略大小写统计。生产构建和前端专项通过，桌面预览已核对两组各三行。

## 已发布 · 0.1.57 Linux 双架构（2026-12-04）

- **发布流程修复**。`v0.1.56` 的 Linux arm64 云端构建已成功生成 `.deb`、`.AppImage` 与更新签名，但打包脚本按公开名 `arm64` 查找 Tauri 实际给出的 `aarch64` AppImage，导致作业在产物收集前误报失败。现分开映射源文件架构与公开产物架构，并增加桌面脚本回归。原标签 `v0.1.56` 保持不动，候选版本提升为 `0.1.57`。
- **自动测试通过**。四处版本同步至 `0.1.57`；本地 `pnpm release:check`、`pnpm format:check`、`pnpm test:desktop`（57 项）、`pnpm build` 与 `git diff --check` 通过。提交 `ce38cae` 的 Checks、Windows validation（含安装启动冒烟）与 Preview Pages 全部成功。
- **云端构建 / 正式发布通过**。[Release desktop 47346541885](https://github.com/ansermail/anser/actions/runs/47346541885) 完成五平台构建和 17 项资源草稿；[v0.1.57](https://github.com/ansermail/anser/releases/tag/v0.1.57) 已公开为 latest，双架构 Linux AppImage 均进入 `latest.json`。17 项匿名下载大小与 SHA-256 全部匹配，[Homebrew 47350616152](https://github.com/ansermail/anser/actions/runs/47350616152) 已更新配方至 `0.1.57`，官网三个入口返回 HTTP 200。
- **未验证边界**。本机原位升级、Homebrew 安装/升级、Linux 正式包图形界面与 AppImage 应用内替换、真实 IMAP 收发、统信 UOS 与 Intel Mac 原生运行未执行。详见 [0.1.57 发布工作点](working/releases/RELEASE_0_1_57_WORKING.md)。

## Linux 首版本地验收（2026-12-04）

- **已定范围**。参考 [Motty v0.4.59](https://github.com/t8y2/motty/releases/tag/v0.4.59)，雁信 Linux 首版面向 `amd64` 和 `arm64`，每个架构提供 `.AppImage`、`.deb` 和 `.tar.gz`。`.AppImage` 支持应用内自动更新，另外两种保持手动更新。
- **构建通过**。Ubuntu 24.04.3 ARM64 与 Ubuntu 22.04 amd64 均完成原生 `.deb` / `.tar.gz` 构建；amd64 另在 OrbStack 完成 `.AppImage` 构建，产物汇总到 `src-tauri/target/linux-artifacts/`。
- **代码完成**。添加 Linux 原生窗口、Ctrl 快捷键、Secret Service 密钥环和 `.AppImage` / `.deb` / `.tar.gz` 构建命令；更新中心按运行包类型处理，AppImage 启用检查与原位安装，Deb 与便携包继续打开发布页。见 [Linux 构建与安装说明](LINUX.md)。
- **云端发布流水线代码完成**。`Release desktop` 新增 Linux 双架构矩阵，在 Ubuntu 22.04 的 x64 与 ARM runner 分别构建 `amd64`、`arm64`，每个架构上传 `.AppImage`、`.AppImage.sig`、`.deb` 和 `.tar.gz`。发布资源校验由 13 份扩展为 17 份，`latest.json` 新增 `linux-x86_64-appimage` 与 `linux-aarch64-appimage` 两个签名项。
- **窗口与侧栏界面**。Linux 使用无重复「雁信」标题行的透明拖拽区，最小化、最大化/还原和关闭控件采用 shadcn 按钮，窗口保留 12px 圆角并在最大化时取消圆角和裁剪。最终 ARM64 包已从独立解压目录重新启动，确认前台进程使用新二进制；原生预览核对四个窗口圆角、按钮位置及左侧品牌区，品牌区上移到与 macOS 版相同的紧凑位置。
- **自动测试通过**。更新中心 21 项、桌面脚本 56 项、`pnpm build`、`pnpm release:check`、Prettier 与差异检查通过。
- **安装与启动通过**。ARM64 `.deb` 经 `apt` 安装后成功打开主界面，Ubuntu 顶栏显示雁信托盘图标。ARM64 `.tar.gz` 解压后通过包内 `./anser` 启动器打开图形进程，实际执行文件位于解压根目录的 `usr/bin/anser`。Secret Service 与 `keyring` 分别完成读写验证。
- **amd64 AppImage 通过本地检查**。`Anser_0.1.55_amd64.AppImage` 为 x86-64 ELF，SHA-256 `55e1c349b8c1270f0ca27c9c5ddf7a8de229953af05e4b8c2a319d92b2aaa259`；自解包目录内 `usr/bin/anser` 的 `ldd` 无缺失动态库，Xvfb 下运行 15 秒未崩溃，仅因无 D-Bus 会话出现托盘警告。构建日志确认二进制已打上 `bundle type information: appimage`。
- **最终包检查通过**。窗口、侧栏、品牌区和标题栏定稿后重新生成两架构 `.deb` / `.tar.gz`；两架构内置 CSS 哈希一致（`d96c151234e78cb9ffa54fd1f4aca49c5395f3233a5f2932bb8fbeb821a74215`），包的架构、版本、依赖字段和 SHA-256 已重算，包内启动器可执行，`ldd` 无缺失动态库。标题栏专项 8 项、工作台专项 31 项通过。amd64 在无桌面会话的 OrbStack 环境完成结构与 AppImage 启动检查，窗口按钮点击未执行原生实机验收。
- **兼容边界**。amd64 包最高要求 `GLIBC_2.34`，ARM64 包最高要求 `GLIBC_2.39`。Ubuntu 包可作为 Debian 系预览候选，统信 UOS 的 glibc、WebKitGTK 4.1 和系统依赖兼容性仍需在客户目标机器验证。
- **未验证**。ARM64 AppImage 本地构建因 Parallels 虚拟机访问 GitHub 打包工具持续停滞而未完成；AppImage 应用内真实下载与替换、Linux 真实 IMAP 收发、amd64 图形化按钮点击、统信 UOS、Linux 云端十七资源构建和正式发布均未验证。

## 待验收 · 三端品牌区与原生标题栏（2026-12-04）

- **代码完成**。品牌图标改为 `36 × 36`、`9px` 圆角，与「雁信 / 邮件，自在有序」两行文字块等高；品牌区去掉顶部额外留白，macOS 保留原生标题栏避让，Windows/Linux 跟随各自自定义标题栏。Linux 主题切换按钮与最小化、最大化、关闭按钮组间距约 `8px`，启动窗口后的焦点从窗口按钮释放。
- **自动测试通过**。桌面标题栏专项 8 项、`check:ui`、2,246 条双语、Prettier、生产构建和差异检查通过。`desktop-titlebar.test.tsx` 覆盖品牌尺寸、三平台顶部间距和 Linux 主题按钮位置。
- **Linux 原生验收**。ARM64 `.deb` 重新构建并通过 `apt` 安装，`/usr/bin/anser` SHA-256 `7847de7a587ca7dd323dd6d68927accf9467acb660314f8a61249f938db760f7` 与包内主二进制一致；启动后确认品牌图标、顶部间距、主题按钮位置和窗口按钮无初始焦点。amd64、arm64 的 `.deb`/`.tar.gz` 均重新生成，包内主二进制分别一致（amd64 `76a06fb8c51cbf94bdc2fa9a19db399ae271bcabdc17b6e6d4702e9f773e2492`），`ldd` 无缺失动态库，两架构编译 CSS SHA-256 同为 `d96c151234e78cb9ffa54fd1f4aca49c5395f3233a5f2932bb8fbeb821a74215`。
- **macOS 原生验收**。开发预览已打开，确认品牌图标与两行文字等高，品牌区仅小幅上移。
- **Windows 验收、云端构建、正式发布**未执行。

## 待验收 · Windows 安装位置选择（2026-12-04）

- **代码完成**。首次安装的目录页显示其他盘符示例。手动重装或向前升级已识别的当前用户安装时，默认原位覆盖，可显式选择更换安装位置。选择新目录后，实际安装开始时才移除旧程序，保留邮箱数据；应用内更新继续使用已登记位置。
- **自动检查通过**。桌面脚本 53 项、Prettier 和差异检查通过。Tauri 用合成 x64 PE 渲染模板，macOS 上的 NSIS 编译生成测试安装器。
- **场景验收、云端构建、正式发布**未验证。详见 [Windows 工作点](working/features/WINDOWS_SUPPORT_WORKING.md#windows-安装位置选择2026-12-04)。

## 待验收 · 工作台当日清单（2026-12-04）

- **代码完成**。移除全天未分配组的额外上边距。相邻项目组的分隔线左对齐复选框、右对齐状态列，上下间距相等。日程直接用实际开始时刻作为时间线节点，同一时刻显示一次。
- **自动测试通过**。工作台专项 31 项、生产构建（含 UI、双语和类型检查）、Prettier 与差异检查通过。
- **场景验收**。macOS 固定签名开发版已打开工作台月历，并确认实际开始时刻显示为节点标题。事项行等宽分隔线已热更新，待用户确认原生视觉效果。
- **云端构建、正式发布**均未验证。详见 [工作台工作点](working/features/WORKBENCH_WORKING.md#当日清单分隔线与日程节点2026-12-04)。

## 排查中 · 中企动力全球邮收件 UID 查询（2026-12-03）

- **代码核查**。`v0.1.53` 和 `v0.1.55` 均在只读打开收件箱后调用 `UID SEARCH ALL`，报告的解析错误覆盖搜索数据与命令完成回执。兼容修复待确认实际回包。
- **验证**。合成 UID 搜索回包复现相同错误。公开 IMAP 端点通过 TLS 证书校验，未认证能力行存在双空格且被当前解析器拒绝，登录后的 UID 搜索回包与真实收件尚未验证。云端构建与正式发布未验证。详见 [全球邮收件排查工作点](working/features/ZMAIL300_IMAP_WORKING.md)。
- **现场日志补证**。Windows x64 直连，账号收发连接测试通过。脱敏文件日志有 82 条 UID 查询解析失败，涉及 `INBOX` 和另一个文件夹，账号未记录成功同步。日志未包含可用于复现的 IMAP 搜索回包。
- **12 月 4 日登录复测**。标准版与专业版公共 IMAP 主机的 993/TLS 证书校验通过。用保留的虚构域名在标准版端点复现 `NO domain not exist`，对应新增截图中的登录拒绝。此前的 UID 查询失败发生在认证后，仍待可登录的全球邮邮箱复现并导出脱敏回包结构。
- **诊断代码完成，待发布**。同步遇到 UID 搜索解析错误时，将限长脱敏的响应结构写入现有文件日志和导出报告。待包含该诊断的 Windows 构建和用户现场复现。
- **自动测试通过**。Rust 533 项通过、8 项既定忽略，vendored `imap-proto` 40 项通过。两种合成回包均验证了记录可导出、UID 与自由文本已遮蔽、错误后未发出后续命令。
- **详细诊断增强（12 月 4 日）**。为 UID 查询失败补充 `EXAMINE` 结果、耗时、发送／读取／结果解析阶段、服务器拒绝／断连／标签不匹配等类型，以及失败响应偏移和限长脱敏结构。全球邮登录后现场、云端构建及正式发布未验证。
- **增强诊断验证**。Rust 533 项通过、8 项既定忽略，vendored `imap-proto` 40 项通过。两项 UID 诊断回归覆盖六种失败回包、导出脱敏及失败后停止命令。macOS 固定签名开发版已重新编译并启动。

## Google OAuth 验证 · 隐私政策与服务条款页面（2026-12-01，待发布）

- **代码完成**。新增 `/privacy/` 与 `/terms/` 两个官网页面（Vite 多入口 + 中英双语可切换），隐私政策覆盖 Google 用户数据使用、存储、共享、保留与删除、Limited Use 声明与联系方式；官网页脚加入口。审核驳回的“隐私政策页内容不足”已由独立页面解决。
- **自动测试通过**。`pnpm build:preview`、`pnpm check:i18n`（2,246 条）、`pnpm check:ui`、`tsc -b`、Prettier 与 `git diff --check` 通过；预览检查新增法律页面产物、Google API 服务用户数据政策与 Limited Use 声明、双语结构一致性断言。
- **真实场景验收**。自有域名 `anser.chaizhou.cn` 已绑定 GitHub Pages，`main` 提交 `f89ef53` 后以 `force=true` 手动部署成功；首页、`/privacy/`、`/terms/`、`/demo/` 线上均返回 200，隐私页实际渲染包含 Limited Use 与 Gmail 范围声明，强制 HTTPS 已开启，旧 `github.io/anser/` 地址 301 跳转新域名。
- **品牌验证通过**。品牌塑造改为新域名首页/隐私政策/服务条款及已获授权网域 `chaizhou.cn`；针对审核“首页在登录页面之后、未说明用途、名称不一致”，构建时把首页用途与法务全文写入静态 HTML，并让首屏显示 `雁信 Anser` 与用途。第三次重新提交后验证通过，已点击“发布品牌”，控制台显示“正在向用户显示”。
- **未解决边界**。Gmail `https://mail.google.com/` 属受限范围，后续还需数据访问登记、受限范围验证与 CASA 年度评估。详见 [OAuth 验证工作点](working/features/OAUTH_VERIFICATION_WORKING.md)。
- **云端构建 / 正式发布**未验证。

## 已发布 · 0.1.55 外置插件平台（2026-12-01）

- **代码完成**。外置插件中心、GitHub Topic 发现、仓库/ZIP 安装与升级、受限 Wasm 沙箱、品牌化网页登录窗口和通用标签投影已实现，内建网易标签模块移除。四处版本同步至 `0.1.55`，用户可见改动见 [0.1.55 发布说明](releases/v0.1.55.md)。
- **插件发布**。网易邮箱标签 v2.0.1 已提交 `55ec1a8` 并以标签 `v2.0.1` 推送，云端 [Publish plugin 46567597494](https://github.com/ansermail/anser-plugin-netease-tags/actions/runs/46567597494) 成功发布正式 ZIP，匿名下载 SHA-256 为 `05318bfa81dbec7914a5ed2ba194037ad2b1cd22f710cf0df200e580fbb7cd39`，包含 `plugin.json`、`LICENSE` 与 `module.wasm`。
- **自动测试通过**。完整前端 91 个文件 692 项、Rust 531 项通过与 8 项忽略、桌面脚本 52 项、vendored IMAP 40 项；UI、2,246 条双语、Prettier、Rust 格式、生产与 Pages 预览构建、`release:check` 和差异检查通过；正式 v2.0.1 ZIP 的宿主安装/投影与公开 Release 安装测试通过。
- **真实场景验收**。沿用 [外置插件工作点](working/features/EXTERNAL_PLUGINS_WORKING.md) 的 Apple Silicon 原生验收，本轮未新增真实收发。
- **云端构建 / 正式发布通过**。[v0.1.55](https://github.com/ansermail/anser/releases/tag/v0.1.55) 已公开为 latest，9 项资源、三平台签名、更新清单与发布说明核验一致；Homebrew Cask 更新至 `0.1.55`，官网已部署并显示 `0.1.55`。未验证项见 [0.1.55 发布工作点](working/releases/RELEASE_0_1_55_WORKING.md)。

## 外置插件 · 网易标签独立实现（2026-11-30）

- **代码完成**。网易标签网络请求、解析和同步分页已迁入独立仓库的 WebAssembly 模块。宿主移除了内建网易标签模块、命令和设置界面，新增通用网页标签插件接口。旧数据迁移保留已导入的本地标签和规则引用。仅在对应账号已连接且成功同步后显示该账号的插件标签。
- **自动测试**。独立仓库 Rust 8 项与 Wasm 构建通过。宿主 UI、2,238 条双语键、生产与预览构建、689 项前端测试和旧库迁移专项通过。宿主外置运行、安装与标签投影的分层证据见 [工作点](working/features/EXTERNAL_PLUGINS_WORKING.md)。
- **真实场景验收**。GitHub 正式 ZIP 摘要匹配，宿主从仓库地址完成匿名下载和隔离库安装。正式包通过虚构邮件同步与标签投影测试。Apple Silicon 原生开发版完成旧库启动与 v2 安装权限确认。用户安装后发现未连接时显示旧缓存，已修正并在两个账号均未连接的开发版复验，侧栏不显示插件标签。真实网易账号登录、同步、Windows 和 Intel Mac 未验证。
- **云端构建**。独立插件 [云端测试、编译与发布](https://github.com/ansermail/anser-plugin-netease-tags/actions/runs/46440331108) 通过。雁信宿主云端构建未验证。
- **正式发布**。独立 [网易邮箱标签 v2.0.0](https://github.com/ansermail/anser-plugin-netease-tags/releases/tag/v2.0.0) 已发布。雁信宿主未发布。

## 外置插件 · 网页邮箱登录品牌窗口（2026-12-01，待发布）

- **代码完成**。网页登录窗口改为雁信品牌壳层加服务商官方认证页。插件清单可声明页面隐藏、居中卡片、扫码面板、扫码时隐藏项和返回密码登录控件，宿主只调整承载布局和点击官方扫码入口，不读取、改写或提交表单。网易消费版与企业邮已分别配置选择器。
- **自动测试通过**。Rust 插件专项 6 项通过、3 项依赖外部包的用例保持忽略；独立插件 8 项、本地候选 ZIP 的宿主安装运行投影专项、UI、2,244 条双语、Prettier、生产构建、Pages 预览构建及差异检查通过。隔离 Chromium 验证消费版自动打开官方二维码、企业邮扫码卡片和返回密码表单。
- **真实场景验收**。`pnpm desktop` 已重新启动，Vite 与固定签名开发版运行中。macOS 处于锁屏状态，最新原生窗口外观未再次通过 Computer Use 核验；真实网易登录、标签同步和 Cookie 续期未验证。
- **云端构建 / 正式发布**未验证。本地候选插件 ZIP 已按最新清单重建，未推送或发布。详见 [外置插件工作点](working/features/EXTERNAL_PLUGINS_WORKING.md)。
- **扫码卡片回归修复**。本机登记的 GitHub v2.0.0 缺少紧凑布局，单独重启宿主后会显示完整网页。开发版通过启动参数读取本地候选布局，Apple Silicon 已复验个人版默认扫码、切回密码以及企业邮出现扫码控件。插件候选版本为 v2.0.1，云端构建、正式发布及真实登录同步未验证。
- **插件入口调整**。在「设置与账号 → 插件」直接显示插件列表、社区、搜索和添加操作，详情及返回留在同一内容区。三项前端专项与本地生产构建通过，Apple Silicon 开发版已验证完整导航。Windows、Intel Mac、云端构建和正式发布未验证。
- **插件标签栏排版**。嵌套标签使用本组的布局方向。设置分类纵排时，插件的「已安装」与「社区」仍横排。四项前端专项与本地生产构建通过，Apple Silicon 开发版已目视确认。云端构建和正式发布未验证。
- **企业邮同步排查**。在 Apple Silicon 开发版复现服务商拒绝旧网页登录会话。账号卡片现提示重新连接，并保留上次同步结果。宿主与独立插件专项、本地构建通过。真实重新授权后的同步、云端构建和正式发布未验证。
- **macOS 网页会话兼容修复**。外置宿主读取 Cookie 时漏掉了适用于登录站点的父域 Cookie。现通过 WebKit 原始域名范围筛选并保留这些 Cookie。宿主 Rust 专项与隔离 WebKit 合成数据检查通过。Apple Silicon 原生开发版重新授权后已完成真实企业邮同步，1 个标签匹配 1 封本地邮件，投影状态已生效。Windows、Intel Mac、云端构建和正式发布未验证。

- **侧栏标题**。仅显示网易来源的插件标签时，侧栏标题为「网易标签」，英文为「NetEase tags」。混合来源使用「插件标签」。双语检查及本地生产构建通过。开发服务器已提供新文案，原生窗口显示、云端构建和正式发布未验证。

## GitHub Issue 提报表单（2026-11-30）

- **代码完成**。新增中英双语 Bug 反馈与功能和优化建议表单。提报人二选一，提交后自动添加 `bug` 或 `enhancement` 标签；普通提报者从表单入口进入。Bug 表单要求填写平台、系统和应用版本、功能、复现步骤、实际与预期结果、复现频率和脱敏日志或无法提供的原因，截图和录屏可选。README 和使用说明已链接到模板选择页。
- **自动测试通过**。仓库格式检查、表单 YAML 格式及解析、必填字段与标签映射检查、`git diff --check` 通过。
- **真实场景验收**。`fec18c2` 已推送到默认分支，GitHub [社区规范页](https://github.com/ansermail/anser/community) 已将 Issue templates 标记为已添加，仓库 API 返回两份表单与入口配置。新建 Issue 页面需要登录，实际表单渲染、必填交互及提报后的标签未验证。
- **云端构建**。该提交的 [Checks](https://github.com/ansermail/anser/actions/runs/46414907394) 和 [Windows validation](https://github.com/ansermail/anser/actions/runs/46414907395) 已启动，完成结果未验证。
- **正式发布**。未执行桌面应用发版。

## 已发布 · 0.1.54（2026-11-30，源码 `f1451e8`）

- **代码完成**。四处版本同步至 `0.1.54`，用户可见改动见 [0.1.54 发布说明](releases/v0.1.54.md)。
- **自动测试通过**。完整前端套件通过（`App.test.tsx` 103 项）、Rust 536 项通过且 5 项既定手工用例忽略、桌面脚本 52 项、vendored IMAP 解析器通过；格式、UI、双语、生产构建、Pages 预览构建与发布资源检查通过。
- **云端构建通过**。[Release desktop 46384647667](https://github.com/ansermail/anser/actions/runs/46384647667) 在 `f1451e8` 完成 Apple Silicon、Intel Mac、Windows x64 与草稿汇总。九项资源与 Actions 产物逐字节一致，三份更新签名、双架构固定签名、应用版本/标识及 DMG 与更新归档内二进制一致性通过。
- **正式发布通过**。2026-11-30 09:02:30（UTC）将 [v0.1.54 Alpha](https://github.com/ansermail/anser/releases/tag/v0.1.54) 公开为 latest（Release ID `463116672`），三份安装器与标准更新端点匿名访问均返回 HTTP 200。[Homebrew 46386866486](https://github.com/ansermail/anser/actions/runs/46386866486) 成功并在 `0600d83` 更新 Cask，双架构摘要与正式资源一致；[Preview Pages 46387043873](https://github.com/ansermail/anser/actions/runs/46387043873) 部署成功，官网返回 HTTP 200 且线上版本为 `0.1.54`。
- **未验证边界**。本机 `/Applications/雁信.app` 未执行原位升级，Windows 与 Intel Mac 实机覆盖升级未验证。

## 已完成 · 远程文件夹重命名/删除与规则文件夹同行（2026-11-30，待发布）

- **代码完成**。远程 IMAP 自定义目录右键新增重命名和删除，复用 shadcn `Dialog`、`Checkbox` 与 destructive 按钮。后端新增 `rename_remote_folder`、`delete_remote_folder`，补齐 RFC 3501 modified UTF-7 文件夹名编码，只允许精确匹配的可选非特殊目录；成功后重新 `LIST` 替换缓存，结果不明时只重连观察、不重放命令。删除必须勾选服务器永久删除确认，文案同时说明本机原件保留。规则编辑弹窗的远程来源/目标文件夹改为同行等宽，窄屏上下排列；“对已有邮件执行”使用三角轮廓、圆角顶点和圆角线端的自定义播放图标。账号不可用和暂无目录提示改为图标加弱化文字，加载错误改为图标加红色文字，均不再使用 Alert 卡片。
- **自动测试通过**。`tsc -b`、`pnpm check:i18n`（2,155 条双语键）、`pnpm check:ui`、Prettier、远程目录与规则专项前端 22 项、`App.test.tsx` 103 项、`pnpm build`、`cargo check`、远程目录专项 Rust 测试、`pnpm test:rust`（523 项通过、5 项既定手工用例忽略）通过。未重复执行完整前端测试套件。
- **真实场景验收**。本地预览通过雁信自身 Computer Use 核对规则远程文件夹来源/目标实际同一行、两列等宽、箭头与说明正常，“对已有邮件执行”的圆形播放图标，以及账号不可用提示的图标加弱化文字效果；预览发现初版下拉仍为 `w-fit` 留下大空隙，已补 `w-full` 后复查。Mac 锁屏后原生窗口无法继续操作，原生自定义目录右键菜单、重命名/删除弹窗外观及真实服务器操作未验证；演示账号没有自定义远程目录，未创建、重命名或删除任何真实服务器目录。
- **云端构建 / 正式发布**未验证。详见 [账号菜单与规则目标工作点](working/features/ACCOUNT_ACTIONS_AND_RULE_DESTINATIONS_WORKING.md)。

## 已完成 · 账号菜单、规则四种目标与 iCloud 登录修复（2026-11-30，待发布）

- **代码完成**。侧栏账号右键菜单新增编辑账号、新建远程文件夹、特殊文件夹、立即检查收件箱、暂停/启用收取、本地保存设置和移除账号。规则动作补齐复制/移动到本地文件夹、复制/移动到远程文件夹四种目标；本地复制增加多目录归属而不复制原件，本地移动移除旧归属，远程移动继续以目标副本核验成功作为删除精确来源的前提。新建远程文件夹在 `CREATE` 成功后重新 `LIST`，结果不明只观察目录、不自动重放。添加账号卡片按要求交换为 Gmail/iCloud、Microsoft 365/Outlook、QQ/腾讯企业、网易/网易企业，显示和键盘顺序共用同一配置。
- **iCloud 登录修复**。真实失败发生在 IMAP 登录成功后的退出阶段，Apple 可发送未标记 `BYE` 后直接关闭，而捆绑客户端等待 tagged `LOGOUT` 完成并返回 `Unable to parse status response`。连接测试现将认证后的 IMAP 退出改为 best effort，认证、TLS 或 SMTP 阶段错误仍使测试失败。iCloud 图标由位图替换为本地矢量图，并更新长期 UI 规范为已有可靠 SVG 时统一使用 SVG。
- **回归修复**。完整 Rust 回归暴露两处新增状态合并问题。邮件 EML 补全执行消息 UPSERT 时，本地文件夹同步触发器并发添加同一归属，现将触发器改为显式检查后再插入；规则标签动作把已存在的标签误计为再次执行，现仅在新增标签时返回已应用，使重复运行真实幂等并返回 0。两处均为生产逻辑修复，未放宽原断言。
- **自动测试通过**。前端完整 88 文件、685 项通过，其中 `App.test.tsx` 103 项，账号弹窗 8 项覆盖请求的卡片顺序和 iCloud SVG；Rust 完整 522 项通过、5 项既定手工用例忽略。`tsc -b`、shadcn UI、2,141 条双语、Prettier、Rust 格式、生产构建、Pages 预览构建和差异检查通过。
- **真实场景验收**。固定签名桌面开发版通过雁信自身 Computer Use 核对账号右键菜单、新建远程文件夹弹窗、规则动作下拉的实际四种目标，以及 iCloud 矢量图标和连接表单；最新添加账号弹窗已实际核对两列卡片顺序。未输入真实凭据，未创建真实远程文件夹，未保存测试规则，未移动或删除真实邮件。
- **云端构建 / 正式发布**未验证。详见 [账号菜单与规则目标工作点](working/features/ACCOUNT_ACTIONS_AND_RULE_DESTINATIONS_WORKING.md) 与 [iCloud 邮件工作点](working/features/ICLOUD_MAIL_WORKING.md)。

## 已完成 · 本地文件夹新建（2026-11-30，待发布）

- **代码完成**。「保存在这台设备」标题旁新增 shadcn 加号入口，点击后在本地废纸篓之后、标签之前直接展开输入框并自动聚焦，不再弹出对话框。失焦或按回车自动保存，空内容静默取消，按 Escape 取消并把焦点还给加号。同名和非法名称在输入框下就地提示并保留内容；保存成功后关闭输入并刷新空目录。Rust 使用 `local_folders` 持久目录表与 `create_local_folder` 命令，侧栏合并持久目录和旧邮件派生目录。空目录可重命名、删除并随备份恢复，含邮件目录继续沿用原永久删除流程。
- **自动测试通过**。本轮未改 Rust，后端专项继续沿用全量 519 项通过、5 项手工用例忽略的结果。前端完整 683 项通过，其中 `App.test.tsx` 102 项；本地文件夹界面用例覆盖无对话框、内联输入位置、失焦自动创建、输入关闭、空目录出现在侧栏及同名就地反馈。`tsc -b`、UI、2,131 条双语、Prettier、生产构建、预览构建和差异检查通过。
- **真实场景验收**。固定签名桌面开发版通过雁信自身 Computer Use 检查加号入口，确认内联输入位于本地废纸篓之后并已聚焦、占位文案与浅色界面正常。输入临时名称后按 Escape，输入框关闭、焦点返回加号且未创建目录。为不污染真实邮箱库，原生失焦保存未提交实际目录，自动保存、刷新与同名反馈由 jsdom 用例完成；原生关闭再开后的持久化仍标注为未验证。
- **云端构建 / 正式发布**未验证。详见 [本地文件夹新建工作点](working/features/LOCAL_FOLDERS_WORKING.md)。

## 开发版 · iCloud 邮件接入（2026-11-29）

- **代码完成**。新增 iCloud 邮件预设和 App 专用密码指引，使用 IMAP 993/TLS 与 SMTP 587/STARTTLS，收件与发件用户名分别配置。
- **退出阶段修复**。用户真实测试暴露登录成功后 Apple 以未标记 `BYE` 关闭连接，原逻辑把 `LOGOUT` 解析失败误判为登录失败。连接测试现仅在认证阶段失败时返回错误，认证后的 IMAP 退出不再否决成功结果；专项回归已加入。
- **图标修正**。iCloud 服务商标识由位图替换为本地 SVG。
- **自动测试通过**。最新账号弹窗 iCloud 用例、类型检查及账号/规则联合 125 项通过。此前生产、预览、UI、双语和格式检查通过。
- **场景验收**。本地 Chromium 使用虚构数据核对入口、预设字段及窄窗布局；固定签名原生开发版通过雁信自身 Computer Use 核对 iCloud 矢量图标、专用密码字段、端口与用户名配置入口。Apple 公共 IMAP TLS 和 SMTP STARTTLS 端点握手通过。真实 iCloud 账号重新连接、目录同步、收发仍未验证。
- **云端构建 / 正式发布**未验证。详见 [iCloud 邮件工作点](working/features/ICLOUD_MAIL_WORKING.md)。

## 已发布 · 0.1.53（2026-11-29，源码 `1d573df`）

- **代码完成**。四处版本同步至 `0.1.53`，包含工作台时间提醒与报告/日程时间线、工作台数字等宽、应用词典短键迁移、移除账号时可选删除本地存档、网易 IMAP `ID` 握手修复、阅读缓存设置整行布局及滚动条/发送记录/设置卡片细节。用户可见改动见 [0.1.53 发布说明](releases/v0.1.53.md)。
- **自动测试通过**。前端 680 项、Rust 517 项通过和 5 项忽略、桌面脚本 52 项、IMAP 40 项；`pnpm release:check`、完整 Prettier 与差异检查通过。发版工作流精确复用同一 SHA 的成功 `Checks` 与 `Windows validation`。
- **云端构建通过**。[Release desktop 46255784936](https://github.com/ansermail/anser/actions/runs/46255784936) 在 `1d573df` 成功完成 Apple Silicon、Intel Mac、Windows x64 与草稿创建四项作业。九项资源齐全，八份构建产物与 Actions 原件逐字节一致，三份 Minisign 签名、双架构签名/架构/版本/包标识、DMG 与更新归档一致性及 `latest.json` 均通过独立审计。
- **正式发布通过**。2026-11-29 19:22:30（Asia/Shanghai）将 [v0.1.53 Alpha](https://github.com/ansermail/anser/releases/tag/v0.1.53) 公开为 latest（Release ID `462293356`），三份安装器与更新端点匿名访问均返回 HTTP 200。[Homebrew 流水线 46256926862](https://github.com/ansermail/anser/actions/runs/46256926862) 成功并在 `80d94f6` 更新 Cask，双架构摘要与审计值一致；[Preview Pages 46257128428](https://github.com/ansermail/anser/actions/runs/46257128428) 部署成功，官网返回 HTTP 200 并提供引用 `0.1.53` 的构建资源。
- **未验证边界**。本机 `/Applications/雁信.app` 未执行原位升级，正式包更新弹窗、Windows 实机覆盖升级与系统通知横幅的实际显示均未物理验证。`v0.1.51`、`v0.1.52` 作为失败证据保留，未移动、未复用。详见 [0.1.53 发布工作点](working/releases/RELEASE_0_1_53_WORKING.md)。

## 已随 0.1.53 发布 · 应用国际化短键迁移（2026-11-29）

- **代码完成**。应用中英词典从英文文案键迁移到功能短键，保留原有 2,122 条译文，补录四个此前直接显示的品牌和字体标签。前端、Rust 原生菜单与系统通知共用新键，官网词典独立维护。门禁检查键名、双语插值、前端和 Rust 引用。
- **自动测试通过**。前端 680 项、Rust 517 项通过和 5 项忽略、桌面脚本 51 项、IMAP 40 项。双语逐条比对、UI、格式、版本、生产与演示构建通过。**场景验收**。隔离浏览器从中文切换到英文核对报告范围，再恢复中文；正式版原生界面未验证。
- **发布**。用户确认先迁移再发布。`v0.1.51` 因验证记录二次编码、`v0.1.52` 因构建作业漏装前端依赖，均在生成资源前终止。按标签不改写约定使用 0.1.53 交付，两个失败运行均保留证据，正式发布证据见上方 0.1.53 记录。

## 已随 0.1.53 发布 · 工作台时间提醒与报告时间线（2026-11-29）

- **代码完成**。有具体时间的记录可独立开启系统提醒，可选准时或提前 1、5、10、15、30、60 分钟。桌面后台按本机时间触发，完成、删除或改期后重新核对，防止旧提醒或重启重复触发。报告左侧为范围卡，右侧按日期倒序展示时间线。按反馈移除报告目录及跳转逻辑。
- **自动测试通过**。初版前端全量 680 项、Rust 全量 517 项通过（5 项手工用例忽略），生产与演示构建通过。移除目录后，工作台专项 31 项、生产构建、UI、2,123 条双语、格式和差异检查通过。
- **场景验收**。初版以虚构记录验证提醒保存后重开，macOS 固定签名开发版显示报告时间线。移除目录后，在隔离浏览器 1000px 和 1440px 下验证左侧仅显示范围卡、右侧五天时间线可滚动，无横向溢出。移除目录后的原生界面、系统通知横幅和 Windows 实机未验证。详见 [工作台工作点](working/features/WORKBENCH_WORKING.md#时间提醒与工作报告时间线2026-11-29)。
- **云端构建与正式发布**随 0.1.53 通过；正式版原生界面、系统通知横幅与 Windows 实机仍未物理验证。
- **自定义报告范围补充**。移除弹层底部的日期顺序提示，日历继续限制可选日期。隔离浏览器确认提示已移除、早于开始日期的选项禁用。详见 [工作台工作点](working/features/WORKBENCH_WORKING.md#时间提醒与工作报告时间线2026-11-29)。
- **当日日程时间线**。右侧「日程」按小时设置节点，小时内按具体时刻和项目分组，竖线和圆点复用报告样式。工作台专项 31 项、生产构建、UI、双语、格式与差异检查通过。隔离浏览器以虚构事项验证混合时刻、浅深色和窄窗布局；原生实机仍未验证，云端构建与正式发布随 0.1.53 通过。详见 [工作台工作点](working/features/WORKBENCH_WORKING.md#当日日程时间线2026-11-29)。
- **工作台数字字体**。日历、日程和报告使用统一的系统等宽字体规则，Windows 优先 Consolas。工作台及平台专项 33 项、生产构建、UI、双语、格式和差异检查通过。隔离浏览器验证 macOS 和模拟 Windows 的样式分支及数字等宽；Windows 实机仍未验证，云端构建与正式发布随 0.1.53 通过。详见 [工作台工作点](working/features/WORKBENCH_WORKING.md#工作台数字字体2026-11-29)。

## 已随 0.1.53 发布 · 0.1.53 工作台改版（2026-11-29）

- **代码完成**。右侧当日清单把全天与跨日续项集中在单一「全天」区并按项目聚合，项目下事项以 `20px` 缩进体现层级，不再逐条重复「全天」或展示「未分配项目」；无项目事项留在末尾、不显示标题，但保持与项目内事项相同的 `20px` 缩进。「日程」区按具体时刻分组并从早到晚排列，时刻标题置于组内上方，组内沿用全天同样的项目聚合（项目标题、色点与 `20px` 缩进，无项目不显示标题并保持同样缩进，也不保留项目标题空位），时间不再逐条重复；全天与日程之间使用一条细分隔线区分。两个分区的子任务均缩进展开并可独立勾选；未完成状态统一右对齐到清单右缘，完成状态标签隐藏。父子完成状态双向联动：勾选父事项完成全部子任务，子任务全部完成自动完成父事项，取消父事项或任一子任务会重新打开父事项。完成事项保留原分区与位置、仅整行降低不透明度且不显示删除线。新增/编辑抽屉的子任务列表与添加框整体缩进 `20px`，列表行距 `2px`，删除按钮保持紧凑。勾选事项、子任务或通过右键/拖动快速修改时只进入局部保存状态，顶部「添加工作记录」按钮与快速添加输入不再短暂禁用变淡。月历日期格按格内可用高度动态计算事项条数，事项行高 `18px`、行距 `4px`；隐藏事项只在末行显示 `+N`，窗口高度或周行高度变化时重新计算，不再固定只展示两条。工作报告的每个日期改为按项目集中：项目标题前显示与日历一致的项目色点，项目之间以细分隔线区分，各项目事项在每个日期内连续编号，编号行间距收紧至 `8px`，子任务仅缩进展开且不再显示 `--` 前缀，未分配项目的空白或缺失值归并为同一组并排在最后、不显示标题，状态继续右对齐；复制/下载 Markdown、打印/PDF 与邮件草稿同步使用该分组和子任务结构，AI 请求则发送期间内每条记录的完整字段，不按展示分组裁剪。保留优先级、续项、关联邮件、编辑、共享右键及当日复制语义，不影响事项表格、看板与四象限。
- **自动测试通过**。工作台专项 31 项通过，覆盖按格子可用高度展示事项与 `+N`、报告项目分组与复制结构，以及单条保存期间全局操作保持可用；渲染密集用例按 CI `30s`、本地 `15s` 单独定界，避免并行全量下的 jsdom 默认 5 秒误判。完整前端 `pnpm test:ci` 共 88 个文件、680 项通过；`pnpm format:check`、`git diff --check`、`pnpm build`（含 UI、2,116 条双语和类型检查）与 `pnpm build:preview` 通过。
- **隔离浏览器场景验收通过**。`/demo/` 虚构数据验证浅色/深色、全部项目筛选与 1280px 窄窗；全天项目分组与 `20px` 缩进、无项目事项与项目内事项同列对齐、日程 `09:00 → 10:30 → 12:00 → 14:30` 时刻分块、10:30 下同时展示「产品设计」「客户协作」项目分组、状态右对齐、父子联动、完成仅置灰且无删除线均通过；无项目时刻标题与事项间只保留 `2px` 列表间距、不出现项目空位，全天与日程之间实测 `1px` 分隔线；勾选完成期间顶部添加按钮与快速添加输入未产生禁用属性变化；编辑抽屉实测子任务组左缘比标签缩进 `20px`、列表行距 `2px`、单行高 `24px`；1280px 下清单宽 213px 且无横向溢出。月历密度在 1920×1200 下按 149px 格子展示 5 条时全部显示，6 条时显示 4 条并显示 `+2`；1280×900 下按 100px 格子展示 1 条并显示 `+5`。工作报告用两个项目、两条未分配记录（其中一条项目值为空白）实测：项目标题带各自色点，项目之间实测 `1px` 分隔线，每个日期内跨项目连续编号 `1–6` 且无重复，编号行间距 `8px`，空白项目值与空字符串正确归并为同一未分配组，子任务无 `--` 前缀、仅保留 `16px` 缩进且已完成项降低不透明度，状态在 `1600px` 与 `980px` 下均贴齐右缘，未分配记录最后且无标题；窄窗无横向溢出。未访问真实邮箱、凭据或工作记录。
- **云端构建 / 正式发布通过**。`v0.1.51` 因复用验证记录二次编码、`v0.1.52` 因三个构建作业漏装前端依赖而终止，均未创建草稿或资源。已补齐 Apple Silicon、Intel 与 Windows 构建的 `pnpm install --frozen-lockfile`，并用顺序回归锁定依赖安装先于 Tauri；0.1.53 的同一 SHA 门禁、三平台构建、九资源审计与正式发布均通过。macOS / Windows 原生实机安装与升级仍未验证。详见 [工作台工作点](working/features/WORKBENCH_WORKING.md)与 [0.1.53 发布工作点](working/releases/RELEASE_0_1_53_WORKING.md)，用户可见改动见 [0.1.53 发布说明](releases/v0.1.53.md)。

## 已随 0.1.53 发布 · 发布复用提交级验证与 Windows 流程精简（2026-11-29）

- **代码完成**。`release.yml` 移除串行全量检查，改为精确匹配同一提交 SHA 的成功 `Checks` / `Windows validation`；三平台验证通过后并行构建。保留 Mac 固定签名与资源核对、Windows 正式安装/原生冒烟和九资源草稿汇总。Windows 验证只监听 `main` 与 PR，移除 `codex/windows-support`；验证与发版共享按平台区分的 Rust 缓存。
- **自动测试通过**。首次云端发版暴露工作流再次 `toJSON` 编码输出，记录文件成为字符串，`validations` 作业在构建前正确拒绝；第二版通过记录门禁后，又暴露三个构建作业未安装前端依赖，找不到本地 Tauri。工作流已改为直接写入单次输出的 JSON，并在两个构建作业的 Tauri 步骤前执行 `pnpm install --frozen-lockfile`；专项 10 项同时锁定禁止二次编码与依赖安装顺序。修正后的 0.1.53 发版由 `validations` 复用同一 SHA 的门禁记录，三平台构建与草稿五项作业全部成功。
- **耗时依据**。2026-11-28 `Release desktop 46138791359` 总耗时约 36 分钟：`check` 约 10 分钟、Windows 约 25 分钟、Mac 最长约 13 分钟。新流程消除了发版内串行重复门禁，Windows 也去掉重复 Rust 回归，但 Rust 编译与正式冒烟仍是主要成本。
- **云端构建 / 正式发布通过**。新工作流先复用同一 SHA 的 `Checks` / `Windows validation`，再由固定发布标签触发，0.1.53 首次完整跑通，三平台构建与草稿汇总成功。真实场景验收仍仅限脚本与隔离浏览器。规范见 [测试与发布规范](guidelines/testing-and-release.md#1-分层检查命令与发布全量门槛)。

## 已随 0.1.53 发布 · 移除账号时可选择删除本地存档（2026-11-29）

- **代码完成**。移除确认默认保留存档；明确勾选后可同时删除该账号已核对的本地存档。显示数量、大小和仅本地邮件数量，要求二次确认；服务器邮件不受影响。组合操作持有存档写锁，删档与账号移除在同一 SQLite 事务提交；范围变化、文件系统检查或账号删除失败时整体回滚，共享原件保留至最后一个引用。
- **自动测试通过**。账号删档安全 11 项、移除/删档界面 6 项通过；类型、UI、2,115 条双语、Prettier、Rust 格式与差异检查通过。
- **真实场景验收**未执行真实账号删除；最新 `pnpm desktop` 开发版已加载代码，未进行真实删除点验。**云端构建 / 正式发布**随 0.1.53 通过。

## 已随 0.1.53 发布 · 网易 IMAP 连接修复与标签能力核查（2026-11-29）

- **代码完成**。本地修补 `imap 2.4.1` 的非预期回执 panic；补充 RFC 8471 `ID` 响应解析，网易登录后完成客户端识别，解决 `EXAMINE Unsafe Login`。账号表单与后端联动标准端口和 TLS/STARTTLS，保留自定义端口。
- **自动测试通过**。网易 ID 后续 EXAMINE、错位回执安全失败、端口配置等回归通过；`network::tests` 54 项、账号模型 2 项、前端账号相关 15 项及 UI/i18n/格式检查通过。
- **真实场景验收**。`pnpm desktop` 固定签名开发版通过网易 IMAP 登录、ID、7 个目录、16 封邮件收取；`Unsafe Login` 消失。未发送邮件、未改真实标记/文件夹/原件，未输出凭据或正文。网页 `gpt` 标签未出现在 IMAP 目录，`X-GM-LABELS` 被服务器拒绝；尚未实现自定义关键字/网页标签同步。
- **云端构建 / 正式发布**随 0.1.53 通过。详见 [网易 IMAP 工作点](working/features/NETEASE_IMAP_WORKING.md)。

## 已随 0.1.53 发布 · 设置卡片标题与 OpenPGP 图标（2026-11-28）

- **代码完成**。移除「阅读与写信 → OpenPGP 加密与密钥」卡片标题前的盾牌图标，标题与相邻设置卡片保持纯文字一致。
- **自动测试通过**。`tsc -b`、`pnpm check:ui`、`pnpm check:i18n`、`pnpm format:check`、`git diff --check` 与 `pnpm build:preview` 通过。
- **场景验收**。浏览器预览仅用于查看，未做交互点验；桌面原生外观未验证。**云端构建**与**正式发布**随 0.1.53 通过。

## 已随 0.1.53 发布 · 全局滚动条显隐与宽度（2026-11-28）

- **代码完成**。原生滚动条与 shadcn `ScrollArea` 统一改为默认隐藏，悬停或键盘聚焦滚动区时显现；滑块统一使用 `--secondary` 弱化色，避免邮件列表出现比左侧栏更深的滑块。原生 4px、`ScrollArea` 垂直 6px/水平 4px，触屏设备保持可见。侧栏仍保留稳定滚动槽。发送记录与侧栏专项规则保留，详见 [组件/页面专项约定](guidelines/ui-design.md#31-侧栏与导航)。
- **自动测试通过**。新增全局滚动条 CSS 与 `ScrollArea` 尺寸回归；`pnpm check:ui`、`pnpm check:i18n`、`pnpm format:check`、`git diff --check` 与 `pnpm build` 通过。
- **场景验收**。未启动浏览器乱点其他页面；实际桌面 WebView、浅色/深色与触屏交互未验证。**云端构建与正式发布**随 0.1.53 通过。

## 已随 0.1.53 发布 · 侧栏滚动条与发送记录表格高度（2026-11-28）

- **代码完成**。左侧 `.sidebar` 改为默认隐藏滚动条，仅在鼠标悬停或键盘聚焦容器时显示；保留稳定滚动槽、滚动能力与滚动边界。发送记录的 `.workspace-panel > .task-data-table` 改为占满工作区剩余高度，取消表格视口原先 `clamp(232px, 43vh, 400px)` 的上限；每页行数按窗口可用高度动态增加且至少保留 15 条，分页仍用于超出可显示数量的记录。详见 [UI 设计规范](UI_DESIGN_GUIDELINES.md) 与已经同步的[组件/页面专项约定](guidelines/ui-design.md#53-tanstack-table-表格与折叠卡片)。
- **自动测试通过**。新增 CSS 布局与响应式分页 Hook 回归；`outbox-panel`、`task-data-table` 相关 Vitest 12 项通过，`pnpm check:ui`、`pnpm check:i18n`、`pnpm format:check`、`git diff --check` 与 `pnpm build` 通过。`pnpm test:ci`、Rust、桌面脚本及 `pnpm build:preview` 未在本轮单独重复。
- **场景验收**。隔离浏览器预览未完成交互确认，开发预览的深色模式、侧栏滚动条悬停/聚焦显隐、发送记录表格占满高度及窄窗口分页仍标注未验证；浅色和 macOS/Windows 原生实机未验证。**云端构建与正式发布**随 0.1.53 通过。

## 文档补充 · macOS 首次打开命令（2026-11-28）

- **代码完成**。`README.md` 的 macOS 手动安装说明增加针对已确认来源应用的 `xattr -d -r com.apple.quarantine "/Applications/雁信.app"`，明确仅移除下载隔离属性，不替代 Apple Developer ID 签名或 Apple 公证。未改动应用代码、发布资源及已发布的 `v0.1.50`。
- **自动测试通过**。仅文档改动，执行 `pnpm format:check`、`pnpm test:changed` 与 `git diff --check`；未重复构建桌面应用。**真实场景验收、云端构建、正式发布**未验证（本次不改变已发布版本）。

## 已发布 · 0.1.50（2026-11-28，源码 `c7b96df`）

- **代码完成**。四处版本号同步至 `0.1.50`，正式版本说明保留 `@xbcmzaa` 的逐条署名。详见 [0.1.50 发布说明](releases/v0.1.50.md) 与 [发布工作点](working/releases/RELEASE_0_1_50_WORKING.md)。
- **自动测试通过**。前端 663 项、Rust 505 项通过和 5 项忽略、桌面脚本 42 项、vendored `imap-proto` 39 项；生产与 Pages 预览构建、发布预检和逐条署名渲染通过。
- **云端构建通过**。[Release desktop](https://github.com/ansermail/anser/actions/runs/46138791359) 的 check、双架构 macOS 构建、Windows 原生回归与草稿五项任务全部成功；三份 Minisign 签名、八份产物与 Actions 原件逐字节、双架构签名与 DMG/归档一致性及九份资源通过独立审计。
- **正式发布通过**。2026-11-28 19:53:52（Asia/Shanghai）公开 [v0.1.50 Alpha](https://github.com/ansermail/anser/releases/tag/v0.1.50) 为 latest。三份安装器 HTTP 200，标准更新端点返回 `0.1.50` 且 `latest.json` 的两条 `@xbcmzaa` 署名与正式说明一致。[Homebrew 流水线](https://github.com/ansermail/anser/actions/runs/46142023879) 成功并更新配方；[Preview Pages](https://github.com/ansermail/anser/actions/runs/46142318970) 部署成功，官网三个安装链接、配方双架构摘要与公开资源匿名下载及更新端点均已独立验证。正式包更新弹窗、Windows 内网离线覆盖升级、升级后凭据与存档读取未验证。

## 已发布 · Issue #5 Windows 安装器与 AI 开关（2026-11-28）

- **代码完成**。[Issue #5](https://github.com/ansermail/anser/issues/5) 的 Windows NSIS 安装包显式使用雁信图标。同一用户、同一已登记目录、同版或向前升级，手动运行 EXE 时直接覆盖安装。旧 NSIS 安装记录若进入维护页，向前升级默认选择「直接覆盖安装」。AI 开关位于「设置与账号 → 应用偏好」，现有用户默认开启。关闭隐藏模型功能，取消在途模型请求并保留配置、凭据和缓存。详见 [Windows 工作点](working/features/WINDOWS_SUPPORT_WORKING.md) 与 [AI 工作点](working/features/AI_FEATURES_WORKING.md)。
- **自动测试通过**。前端 85 文件、663 项，Rust 505 项通过、5 项忽略，桌面脚本 42 项（含覆盖安装默认项复验）。生产、Pages 演示、UI、2,105 条双语、Prettier、Rust 格式与差异检查通过。macOS 通过官方 Tauri CLI 编译带合成 x64 PE 的 NSIS 测试安装器，验证资源含雁信 ICO 六个原始尺寸和 WebView2 引导程序。
- **场景验收**。macOS 固定签名桌面开发版已通过 Orca 重拍三张浅色 README 截图，均为 3840 × 2100。已核对收件箱、回复草稿和过滤规则的可见内容，全部使用虚构数据。Windows 内网覆盖升级、升级后凭据与存档读取和 AI 开关原生使用场景未验证。云端构建与正式发布已于 0.1.50 完成，见上方发布记录。

- **下一版更新说明**。Windows 安装包和 AI 开关条目末尾均标注 `@xbcmzaa`，发布时按[发版规范](guidelines/testing-and-release.md#5-版本核对与正式发布流水线)带入版本说明。[Issue #5](https://github.com/ansermail/anser/issues/5) 已按「已完成」关闭，[原回复](https://github.com/ansermail/anser/issues/5#issuecomment-7237914651)已简化为处理结果与下版提供。此次修正仅涉及文档和回复，应用更新说明渲染、格式与发布预检通过。正式包内弹窗待安装版点验；云端发布构建与正式发布已于 0.1.50 完成。

## 进行中 · 过滤规则添加标签（2026-11-28，待发布）

- **代码完成**。规则可选择已有本地标签，与归类、标星等动作按顺序组合。新收到的匹配邮件、对已有邮件执行，以及需要先核对正文的规则任务共用本地标签目录。执行保留其他标签并去重，缺失目标跳过。示例使用相同规则编辑器与标签选择。详见 [规则工作点](working/features/RULES_03_WORKING.md#过滤规则添加标签2026-11-28)。
- **自动测试通过**。前端全量 85 个文件、662 项通过，最终版规则编辑器复验 15 项通过。Rust 全量 503 项通过、5 项忽略，最终版标签动作专项 2 项通过。两套本地构建、UI 规范、2,101 条双语文案、Prettier 和 Rust 格式检查均通过。
- **场景验收**。本地生产演示构建使用虚构数据，验证「主题包含账单 → 添加标签『稍后阅读』 → 添加星标」。预览匹配 1 封且无标签变更，手动执行后标签视图显示 1 个对话、单个标签，阅读页显示已标星。再次执行标签未重复。1024px 下条件和动作同排，760px 下自然换行。macOS 原生和 Windows 实机未验证。**云端构建**未验证。**正式发布**未验证。

## 进行中 · 列表示例对齐、正文段距修复与过滤规则卡片重设计（2026-11-28，待发布）

- **代码完成**。
  - 修复纯文本邮件阅读页（[translatable-mail-body.tsx](../src/components/translatable-mail-body.tsx) + [index.css](../src/index.css)）段落间距过大缺陷：外层 `.message-body` 改为 `white-space: normal` 折叠段落间裸 `"\n\n"` 文本节点、由 `.message-body > p` 保留 `white-space: pre-wrap` 并用 `margin-top: 0.75em`（约 `11px`）控制段距，同时保持 `textContent` 与逐段双语翻译兼容。
  - 按 C 方案优化内置示例邮箱（[demo.ts](../src/lib/demo.ts)），混入 5 封无摘要紧凑行与 3 封带摘要归档行并精简多余胶囊，贴近真实日常收件箱观感。
  - 重设计过滤规则卡片（[rules-panel.tsx](../src/components/rules-panel.tsx) + [index.css](../src/index.css)）：移除顶部冗余说明句，保持页面与卡片全宽对齐，每条规则放入统一细分隔列表卡片并按紧凑两行排布（第一行标题与徽章，第二行 `条件胶囊 → 动作胶囊` 同排流式展示、内容多时自然折行，右侧开关与排序编辑居中分组）。
  - 统一全部一级页面标题栏（[index.css](../src/index.css)、[contacts-panel.tsx](../src/components/contacts-panel.tsx)、[ui-design.md](guidelines/ui-design.md)）：邮件列表、草稿箱、发送记录、工作台、通讯录、过滤规则与设置与账号统一 `18px / 20px` 顶左内边距、`min-height: 36px` 标题行、`8px` 图标字距、`20px / 600 / line-height 1.25 / margin 0` 标题样式，通讯录计数改为标题同行内联等宽数字，消除切换页面时图标与文字跳动错位。
  - `README.md` 引用的三张示例图已更新为浅色真机截图，拍摄信息见 [截图说明](screenshots/README.md)。
- **自动测试通过**。`pnpm check:ui`、`pnpm check:i18n`（2,097 条双语键）、`pnpm format:check`、`pnpm build`、`pnpm build:preview` 全部通过；关联 Vitest 6 文件 / 135 项全绿（`translatable-mail-body.test.tsx`、`rules-panel.test.tsx`、`demo-rules.test.ts`、`demo-outbox.test.ts`、`mail-pages.test.ts`、`App.test.tsx`）及 `outbox-panel.test.tsx`（8 项）通过。Rust / 桌面脚本测试未验证（本次无后端与脚本改动）。
- **场景验证**。独立离屏 WKWebView（`1440 × 900`）已实测验证段距 `11px`、混合列表高度、全宽分组规则卡片（`1083px × 78px`，标题行与 `条件 → 动作` 行紧凑两行排布），以及全部 8 个一级页面标题栏坐标/字号/字重/中心线完全一致（`0px` 偏移）。macOS 固定签名桌面开发版已通过 Orca 重拍浅色收件箱、写信与过滤规则，深色与窄窗原生点验未验证。
- **云端构建**未验证。**正式发布**未验证。本轮更新见 [待发布更新说明](releases/UNRELEASED.md)。

## 已发布 · 0.1.49（2026-11-28，源码 `3e38f84`）

- **代码完成**。完整写信和对话简短回复使用 `queue_send` 返回的持久化发送时间显示撤销剩余秒数。到期时先隐藏撤销提示，再交给 Sonner 清理，避免悬停、失焦或 WebView 停止绘制时留下撤销入口。发送记录中的提前发送和取消也关闭对应提示。详见 [Issue #1 工作点](working/features/ISSUE_1_WORKING.md)。
- **自动测试通过**。`pnpm test:ci` 共 85 文件、660 项（第一组 560 项，App 100 项）。Rust 501 项通过、5 项忽略，vendored `imap-proto` 39 项、桌面脚本 38 项均通过。最终生产和 Pages 预览构建、发布预检、UI、双语文案 2,098 项、格式与差异检查通过。
- **场景补验**。Apple Silicon 固定签名开发版仍能解密此前联调邮件，历史列表仍保有旧纸夹。独立 WKWebView 用合成数据验证撤销剩余秒数、悬停到期隐藏、限时撤销恢复草稿，以及 OpenPGP 状态和 AI 提示在 1100 px 同排、360 px 换行，附件提示图标居中。原生外部 EML 窗口显示合成密信缺钥提示。GnuPG 2.5.21 与雁信双向签名加密互通通过，使用合成密钥、OpenPGP v4 和 RFC 4880 配置。
- **真实场景待验**。修复后的真实 SMTP 倒计时、QQ → 腾讯企业邮箱反向发送及新邮件列表纸夹、外部 EML 密码短语解锁、真实收取中暂停恢复、英文引用头回复和转发投递、Windows x64 实机交互、Intel Mac 与正式安装包原位升级。此前单向收发记录未单独确认 IMAP IDLE 触发来源。
- **云端构建 / 正式发布**。[Release desktop 46109067806](https://github.com/ansermail/anser/actions/runs/46109067806) 五项全绿，九份草稿资源和三份更新签名独立审计通过。2026-11-28 13:25:41（Asia/Shanghai）将 [v0.1.49 Alpha](https://github.com/ansermail/anser/releases/tag/v0.1.49) 公开为 latest（Release ID `461322908`），安装器可下载后快进远端 `main`。分发与 PR 状态见 [发布工作点](working/releases/RELEASE_0_1_49_WORKING.md)。

## 进行中 · 暂停账号中断进行中的收取与实机细节打磨（2026-11-28，基于 `1fdfa89` 未发布）

- **代码完成**。
  - 修复 `account_action` 暂停/启用与移除共用全局同步锁、INBOX 目录锁与发信锁导致收取期间点击暂停报错的问题：新增 `Store::toggle_account_enabled` 以 `Immediate` 事务原子翻转 `enabled`，避免与并发 `save_sync_status` / `edit_account_preferences` 互相覆盖；暂停时通过 `sync_control::interrupt_account` 精准中断该账号下所有活跃只读下载（覆盖 INBOX 与非 INBOX 目录），并通过 `RealtimeControl::restart_account` 立即断开该账号实时监听而不影响其他账号的 IDLE 会话；移除账号继续保留完整互斥锁。
  - 修正中断判定与收尾：`sync_imap_scope_controlled`（含 `sync_inbox_session` 实时监听收取）在 `should_yield` / `interrupted` / 目录循环 / 空目录核对前优先检查账号暂停或配置变更并返回 `SYNC_STOPPED_BY_ACCOUNT_CHANGE`，避免误记「新实时通知已到达」、误打 `last_sync` 或误写 `sync_failures`；同步补齐 POP3 暂停检查点及 `sync_scope` / `sync_folder` 在快速「暂停 → 恢复」竞态下不写错误、不覆写新轮状态的静默收尾；补充 [docs/WINDOWS.md](WINDOWS.md) 抽屉避让说明。
  - **实机点验发现并顺手修正三处细节**：
    1. [src/lib/mail-translation.ts](../src/lib/mail-translation.ts)：移除译文块负横向外边距 `margin-inline: -0.55em` 并补齐 `box-sizing: border-box` 与统一内边距（`0.3em 0.65em` / 紧凑单元格 `0.25em 0.55em`），修复贴近 `iframe` 边缘的标题（`Summary`/`Tests` 等）译文左侧无间距及四角圆角被裁平的问题。
    2. [src/components/openpgp-settings.tsx](../src/components/openpgp-settings.tsx)：为「生成 OpenPGP 密钥对」弹窗内的邮箱账号、算法、有效期下拉框补齐 `w-full`，与输入框宽度严格齐平。
    3. [src/App.tsx](../src/App.tsx)、[src-tauri/src/network.rs](../src-tauri/src/network.rs)、[src-tauri/src/archive.rs](../src-tauri/src/archive.rs)：修复 `multipart/encrypted` 外层 `encrypted.asc` 及 `application/pgp-signature` / `application/pgp-encrypted` 协议壳被 `BODYSTRUCTURE` 和 `archive::parse` 记为附件，以及 `App.tsx` 合并列表元数据时覆盖 `detail.mail.hasAttachments` 导致加密无附件邮件误显「邮件标记了附件，目前没有可单独打开的文件」的问题。
    4. [src/components/mail-attachments.tsx](../src/components/mail-attachments.tsx) 与 [src/components/openpgp-banner.tsx](../src/components/openpgp-banner.tsx)：修复 `MailAttachmentNotice` 图标尺寸与垂直居中对齐；将已解密/已验签的 OpenPGP 状态从正文顶部大横幅收敛为邮件信息栏内的锁形图标按钮（`OpenPgpIndicator`）+ 点击 shadcn `Popover` 展示详情与指纹（主阅读区、多封对话消息头及外部 EML 窗口三处统一），仅在密文未解锁/缺私钥/解密失败阻塞正文阅读时内联展示解锁条。
- **自动测试通过**。发布前全量自动化检查均已通过：前端 84 文件 / **656 项**（`pnpm test:ci`：83 文件 556 项 + `src/App.test.tsx` 100 项）、Rust 后端 **501 项**（5 项手工用例跳过，零警告）、vendored `imap-proto` **39 项**、`pnpm test:desktop`、`pnpm release:check`、`pnpm check:ui`、`pnpm check:i18n`（2,100 条双语键）、`pnpm format:check`、`pnpm build`、`pnpm build:preview`、`cargo fmt --check`、`git diff --check`；本次附件壳修复后复验 `openpgp::tests`（2/2，新增 `archive::parse` 不把签名/加密壳计为附件断言）、`mail-attachments.test.tsx` + `conversation-reader.test.tsx`（8/8）、`cargo fmt --check`、`pnpm format:check`、`pnpm build`、`pnpm build:preview` 通过。
- **真实场景验收**：Apple Silicon 本地 `pnpm desktop`（固定自签 `Authority=Anser Project Code Signing`，`Identifier=dev.maildesk.desktop`）通过 Orca Computer Use 已实机核对：
  - **OpenPGP 端到端真实收发闭环（已实机通过）**：为 QQ 邮箱与腾讯企业邮箱生成并绑定 Ed25519 / Curve25519 密钥 → 腾讯企业邮箱向 QQ 邮箱发送「雁信联调：OpenPGP 签名并加密实测」（开启数字签名 + 端到端加密，验证收件人公钥显示「就绪」且写信「AI 助手」自动隐藏）→ SMTP 接受并保存本地已发送副本 → QQ 收件箱在手动检查前出现该邮件（未单独捕获 IMAP IDLE 触发诊断） → 实机打开收件与「已发送」副本均自动内存解密出完整正文、状态栏显示「OpenPGP 已加密（已解密）· 数字签名有效」与「加密邮件已禁用 AI」、翻译按钮禁用、误报附件提示消除。
  - **邮件双语翻译排版（已实机通过）**：PR #4 邮件真实双语翻译中 `Tests → 测试`、`Patch Links → 补丁链接：` 标题块及列表项现具备一致左侧间距与完整 `6px` 四角圆角，行内代码自然内嵌。
  - **设置页与弹窗排版（已实机通过）**：「设置与账号 → 阅读与写信」中英文 RFC 引用头卡片、OpenPGP 加密与密钥卡片与相邻卡片标题字号及间距统一；「生成 OpenPGP 密钥对」弹窗下拉框热更新后确认齐平。
  - **仍未实机验证**：英文 RFC 引用头实际回复发信、收取中点击暂停账号的真实点击、与其他客户端（如 Thunderbird / GnuPG）互测 OpenPGP、Windows 端抽屉避让与设置卡片实机渲染、正式版原位升级与 Intel Mac 实机。
- **云端构建 / 正式发布**：**未验证**。

## 已提交本地主分支 · OpenPGP 端到端加密与数字签名及 Windows UI 修正（2026-11-28，提交 `1fdfa89`，未发布）

- **代码完成**。设计方案见 [docs/plans/OPENPGP_PLAN.md](plans/OPENPGP_PLAN.md)。
  1. **纯 Rust 加密内核与密钥托管（`src-tauri/src/openpgp.rs`、`Cargo.toml`）**：接入 `pgp = "0.21"`（`default-features = false`，纯 Rust 零 C 依赖，MIT / Apache-2.0），新增 SQLite `pgp_keys` 公钥元数据表，私钥与可选密码短语仅存入 AES-256-GCM 加密的 `credentials.vault`（`pgp-secret-<FINGERPRINT>`），并支持单会话内存密码短语缓存与手动锁定。支持生成 `Ed25519 / Curve25519` 或 `RSA 4096` 密钥对、导入导出 `.asc`/`.gpg` 与粘贴文本、一键从 `.asc` / `application/pgp-keys` 附件导入公钥、按账号绑定密钥。
  2. **标准 PGP/MIME（RFC 3156）收发与 Inline PGP 兼容（`network.rs`、`store.rs`、`eml_files.rs`、`compose_files.rs`、`lib.rs`）**：发信支持数字签名（`multipart/signed`）、端到端加密（`multipart/encrypted`，自动同时加密给发件人自身公钥以保证已发送副本可读）、签名并加密及附带本人公钥，使用 `send_raw` 逐字节投递防止边界重编码破坏签名；阅读与外部 EML 窗口支持 PGP/MIME 与 Inline PGP 内存按需解密与验签（含 `senderMatchesSigner` 发件人匹配核对），解密后的正文与附件不落盘 SQLite/搜索索引且原始 MIME 密文不可变；附件保存、预览、缩略图与转发附件准备复用内存解密通道。
  3. **界面与 AI 隐私隔离（`openpgp-settings.tsx`、`openpgp-banner.tsx`、`compose-pgp-control.tsx`、`contacts-panel.tsx`、`translatable-mail-body.tsx`、`compose-dialog.tsx`、`api.ts`）**：统一使用 shadcn/ui 在「设置 → 阅读与写信」新增 OpenPGP 密钥管理卡片，在通讯录展示与管理联系人公钥，在阅读页展示验签/解密状态栏与密码短语解锁条，在写信底部新增签名/加密与收件人公钥就绪检查弹层；已加密邮件在阅读页禁用 AI 翻译与 AI 摘要，开启加密写信时禁用写信 AI 助手；演示模式同步补齐桩数据。
  4. **Windows 桌面端 UI 修正（`src/index.css`、`src/components/ui/sheet.tsx`）**：移除 `.system-defaults-card [data-slot="card-title"]` 的 `16px` 特例覆盖，使「系统默认应用」卡片标题与其他设置卡片统一为 `15px`；为 `SheetContent` 补充 `data-side` 属性，并在 `:root[data-platform="windows"][data-desktop="true"]` 下将抽屉遮罩及左右/顶部抽屉（含工作台右侧抽屉 `.wb-editor`）统一下移至 `var(--window-titlebar-height)`（`32px`）以下并设置剩余视口高度，避免抽屉关闭按钮被窗口控制按钮遮挡。
- **自动测试通过**。
  - 前端：`openpgp.test.tsx`（3 项）、`compose-dialog.test.tsx` / `conversation-reader.test.tsx` / `translatable-mail-body.test.tsx`（28 项）、`file-associations.test.tsx`、`desktop-titlebar.test.tsx`（7 项，含 Windows 抽屉避让回归）及 `workbench.test.tsx`（26 项）全部通过；`pnpm check:ui`、`pnpm check:i18n`（2,100 条双语键）、`pnpm format:check`、`pnpm build`、`pnpm build:preview` 全部通过。
  - Rust：`cargo fmt --check` 通过；全量 `pnpm test:rust` **498 项通过**（5 项手工用例跳过，零编译警告），含新增 `openpgp::tests` 2 项（覆盖密钥生成、PGP/MIME 签名/验签/篡改检测、签名并加密、Inline PGP 验签、密码短语内存解锁/重锁、缺失收件人公钥拦截及加密附件内存提取）；`git diff --check` 通过。
- **真实场景验收 / 云端构建 / 正式发布**：**未验证**（尚未在桌面实机与其他客户端如 Thunderbird / GnuPG 互测，也未验证 Windows MSVC 云端编译）。

## 已提交本地主分支 · 翻译行内代码占位、测连分阶段报错与英文 RFC 引用头（2026-11-28，提交 `ab617d8`，未发布）

- **代码完成**。
  1. **回复与转发英文 RFC 引用头开关**：`Preferences` 新增 `englishQuoteHeader`（Rust `english_quote_header`，`#[serde(default)]` 默认关闭，兼容旧配置）。在「设置 → 阅读与写信」新增 `ComposeQuoteSettings` 开关卡片；关闭时沿用当前界面语言，开启后回复/转发在发送预览、立即发送、定时发送及外部 EML 窗口中统一生成英文 RFC 引用头（`Original Message` / `Forwarded Message`、`From`、`To`、`Date` 含时区偏移、`Subject`），避免中文界面下在发出邮件中混入中文发件信息。
  2. **账号连接与代理分阶段报错及统一诊断日志**：为 `src-tauri/src/proxy.rs`（SOCKS5/HTTP 握手与本地转发隧道）、`src-tauri/src/network.rs`（代理路由、DNS 解析、TCP 建连/超时、STARTTLS、TLS 握手、IMAP 问候与登出、POP3 收发与退出、SMTP 建连与测试，携带 `host:port` 且不泄露密码或代理凭据）及 `src-tauri/src/lib.rs` 补齐中文阶段前缀，消除裸系统错误（如 `Bad file descriptor (os error 9)`）难以定位的问题；统一 `connect_account` 与 `edit_account` 的脱敏诊断日志记录（覆盖 `test` / `save_secret` / `save_account` 阶段）。
  3. **邮件双语翻译重构（借鉴 FluentRead 行内占位思路）**：将行内 `<code>`/`<kbd>`/`<samp>`/`<var>`（含仅包裹代码的 `<a>`/`<strong>` 等内联标签）、纯 URL/邮箱链接及 `translate="no"` 内联元素从 `ignored` 拆出，保留整块代码（`<pre><code>`、块级代码、纯代码段）跳过不译，而在正文段内以无碰撞不透明占位符（`[[CODE_N]]`/`[[LINK_N]]`/`[[KEEP_N]]`）合并进相邻正文片段；代码与链接原文不发送给模型，译文按段落级占位映射克隆原元素还原（支持语序重排、防嵌套 `<a>`、段落以代码结尾正确锚定、隐藏精确恢复）；同步补齐 `chunks()` 不截断占位、目标语为主混合段落与纯技术标识符过滤、演示模式占位回显、后端 `anser-translation-v5` 缓存版本升级、`<think>...</think>` 剥离与前后端一致的占位完整性校验。
- **自动测试通过**。
  - 前端专项通过：引用头 4 文件 / 42 项（`compose-format`、`compose-quote-settings`、`compose-dialog`、`storage-tools`）、翻译 4 文件 / 41 项（`mail-translation` 21 项、`translatable-mail-body` 11 项、`mail-translation-settings` 7 项、`translation-activity` 2 项）。
  - 门禁与构建通过：`pnpm check:ui`、`pnpm check:i18n`（1,997 条双语键）、`pnpm format:check`、`pnpm build`、`pnpm build:preview`、`cargo fmt --check`、`git diff --check`。
  - Rust 测试通过：测连与代理改动后全量 `pnpm test:rust` 495 项通过（5 项手工用例跳过）；本次翻译改动后 `cargo test --manifest-path src-tauri/Cargo.toml translation::tests` **20 项通过**（含新增 `<think>` 剥离与行内占位校验回归）。
- **真实场景验收 / 云端构建 / 正式发布**：**未验证**。

## 最近正式发布：0.1.48（2026-11-27）

- **代码完成**。提交 [`986f783`](https://github.com/ansermail/anser/commit/986f7839827f5b082a093bc4e9fa5e010383a4d9)（注释标签 `v0.1.48`）合入以下改动，四处版本文件同步至 `0.1.48`，发布说明见 [docs/releases/v0.1.48.md](releases/v0.1.48.md)：
  1. **正文深色适配、原地过渡与失效图片占位**：统一亮度反演与对比度求解，按作者样式实际生效后的文档底色判断是否已适配深色（修复空深色媒体规则导致切换无效的问题），并在 WebKit 等待嵌入文档媒体查询同步；原生图片代理返回原字节并按解码前总像素与内存预算采样分类黑白线稿（含高分辨率标志），切换主题或单封原色时复用 `iframe` 与图片地址并原地过渡；失效或超时的正文图片显示适配明暗的 Lucide 图标占位并保留声明尺寸与重试入口。
  2. **外观选择与欢迎页动效**：`AppearanceSettings` 移除二级明暗切换，每套主题卡片并排展示浅深色样圆圈；空阅读页增加轻轨道动效、鼠标轻视差、时段轻问候语与点击品牌图标检查新邮件（尊重减弱动态效果）。
  3. **多账号排序、目录缓存与收取异常治理**：新增 `accounts.position` 与 `reorder_accounts` 支持侧栏与设置拖拽排序及菜单上移/下移；重新展开已加载目录复用会话缓存；新增 `sync_failures` 持久化与「邮件收取异常」面板（支持重试、仅在线加载邮件头、跳过）；加固腾讯企业邮连接流程，新增本地轮转诊断日志与脱敏导出，整理「关于雁信」更新与项目入口。
- **自动测试通过**。本机发布前全量通过：前端 82 文件 / **647 项**（81 文件 547 项 + `src/App.test.tsx` 100 项）、桌面脚本 **38 项**、Rust 后端 **493 项**（5 项手工用例跳过）、vendored `imap-proto` **39 项**，以及 `release:check`、UI 铁律、1,993 条双语键、格式检查、生产构建与 Pages 预览构建。
- **云端构建与正式发布**。[Release desktop](https://github.com/ansermail/anser/actions/runs/45947574985)（5/5 任务含 macOS Apple Silicon / Intel 固定签名校验与 Windows x64 WebView2 冒烟）、[Checks](https://github.com/ansermail/anser/actions/runs/45951261699)、[Windows validation](https://github.com/ansermail/anser/actions/runs/45951261689) 与 [Preview Pages](https://github.com/ansermail/anser/actions/runs/45951261426) 全部通过。草稿审计核对九份资源大小与 SHA-256、八份产物与 Actions 产物逐字节一致、三份更新签名（`minisign` 公钥校验）、Mac 双架构固定签名与 DMG/更新归档一致以及 `latest.json` 原文匹配后，于 14:20:43（Asia/Shanghai）正式公开 [v0.1.48 Alpha](https://github.com/ansermail/anser/releases/tag/v0.1.48)（Release ID `460232665`）。公开后核验全部九份资源与标准 `releases/latest/download/latest.json` 匿名下载返回 HTTP 200 且摘要逐字节一致，官网 `https://ansermail.github.io/anser/` 返回 HTTP 200 并提供 0.1.48 构建产物（`home-B9e5PfYg.js`），[Homebrew 同步流水线](https://github.com/ansermail/anser/actions/runs/45951250966) 通过并更新配方（提交 [`8167d4a`](https://github.com/ansermail/anser/commit/8167d4a)）。详见 [0.1.48 发布工作点](working/releases/RELEASE_0_1_48_WORKING.md)。
- **真实场景验收与剩余边界**。Apple Silicon `pnpm desktop` 开发预览已实机复核 Ollama、Grok 与 Adobe 正文深色适配及切换过渡，以及 Dribbble 外链连接失败时的图片占位与重试（两张失败图均指向 `files.catbox.moe`，当前代理下常规与 HTTP/1.1 请求均未获响应，图床与中间代理责任归属未定），独立 WKWebView 校验颜色过渡中间态、占位尺寸与作者深色媒体规则。**正式安装版原位升级（含升级后凭据读取）、Intel Mac 实机、Windows 实机，以及多账号拖拽排序、收取异常面板、目录折叠展开流畅度与 Windows 端腾讯企业邮登录实机点验**仍标注**未验证**，已安装正式版由用户按需自行升级。

## 前一正式发布：0.1.47（2026-11-26）

- **代码完成**。提交 [`f17db6f`](https://github.com/ansermail/anser/commit/f17db6f)（标签 `v0.1.47`）合入 10 套明暗外观配色预设、基于 [UI 设计规范](UI_DESIGN_GUIDELINES.md) 的四波优化、移除 `@assistant-ui/react` 迁移至 `src/components/ai-elements/` 纯 shadcn AI Elements（含思考链、Rust `mail_ai.rs` 提取 `reasoning_content` / `<think>` 真实模型思考过程、结构化修改计划卡片）、AI 邮件摘要右上角悬浮与翻译胶囊纵向右对齐错开、无左侧竖线左对齐微底色双语翻译、写信段首与连续空格保留至发送预览与发出邮件、以及模态弹窗 Toast 撤销与列表行按压修复。四处版本文件同步至 `0.1.47`，发布说明见 [docs/releases/v0.1.47.md](releases/v0.1.47.md)。
- **自动测试通过**。本机与远端 CI 全量通过：前端 78 文件 / **632 项**、桌面脚本 **38 项**、Rust 后端 **483 项**（5 项手工用例跳过）、vendored `imap-proto` **39 项**，以及 `release:check`、UI 铁律、1,950 条双语键、20 套明暗配色 WCAG 2.2 AA 对比度门禁、格式检查与生产/演示构建。
- **云端构建与正式发布**。[Release desktop](https://github.com/ansermail/anser/actions/runs/45781327729)（5/5 任务含 macOS Apple Silicon / Intel 固定签名校验与 Windows x64 WebView2 冒烟）、[Checks](https://github.com/ansermail/anser/actions/runs/45781318036)、[Windows validation](https://github.com/ansermail/anser/actions/runs/45781318030) 与 [Preview Pages](https://github.com/ansermail/anser/actions/runs/45781318123) 全绿通过。公开前核对草稿 `latest.json` 版本、原文逐字节匹配及三平台 `.sig` 签名后，已正式公开 [v0.1.47 Alpha](https://github.com/ansermail/anser/releases/tag/v0.1.47)（9 份完整产物）。公开后已核验匿名访问 `latest.json` 及三端安装包返回 HTTP 200，官网 `https://ansermail.github.io/anser/` 返回 HTTP 200，且 [Homebrew 同步流水线](https://github.com/ansermail/anser/actions/runs/45787835595) 运行成功。
- **场景验收与剩余边界**。隔离 Chromium 演示（12 组同数据对照）及 macOS Apple Silicon 本地 `pnpm desktop` 实机已核对本次交互改动；**正式安装版原位升级（含升级后凭据读取）、Intel Mac 实机与 Windows 实机**仍标注**未验证**，已安装正式版由用户按需自行升级。

## 前一阶段 · 外观配色预设（2026-11-26）

- **代码完成**。应用偏好增加外观卡片，内置 10 套浅深配色。浅色和深色分别保存，顶栏三态切换与跟随系统共用同一配色状态。打开的邮件正文同步当前深色底面。
- **自动测试通过**。前端 78 个文件、631 项及桌面脚本 37 项通过，主题、正文及外部邮件窗口 21 项专项复验通过。UI 铁律、1,909 条双语键、格式检查和生产及演示构建通过。
- **场景验收**。生产演示用虚构数据验证 GitHub 浅色、Dracula 深色分别选择，系统明暗变化与刷新恢复。1000px 深色英文设置内容无横向溢出。20 个配色版本实测的文字和控件对比度分别至少为 4.79:1 和 3.08:1。正式安装启动、真实邮箱、Intel 和 Windows WebView2 未验证。
- **本地构建**。Apple Silicon 0.1.46 应用通过项目固定签名验证。最终预览 ZIP 已通过完整性检查，解包二进制与最终应用逐字节一致。
- **云端构建**未验证。**正式发布**未验证。

详见 [外观配色工作点](working/features/APPEARANCE_PALETTES_WORKING.md)。

## 前一阶段 · 记录表格、动效与操作反馈（2026-11-25）

- **代码完成**。后台任务、过滤规则和发送记录共用的记录表格增加吸顶表头、双向滚动和紧凑操作列固定。修正空操作列判定、日期和文本截断、导入状态列宽及分页计数。后台任务首读使用列骨架。导入和账号菜单、通讯录次要操作按悬停与键盘焦点显现，触控下常驻。
- **操作反馈**。发送记录和两处存档刷新复用任务刷新反馈，目录重查与同步重试稳定按钮宽度。设置中通知、后台间隔和 AI 的独立操作各自显示忙碌态。菜单轻移入场并缩短退出时间，弹窗收敛缩放，尊重减弱动效。
- **自动测试通过**。前端 78 个文件、628 项及桌面脚本 37 项通过，最后一轮列宽调整后复验 29 项。UI 铁律、1,886 条双语键、格式与 diff 检查通过。
- **场景验收**。隔离 macOS WKWebView 采集 7 组同数据对照。1000px 深色英文下确认记录表的固定表头与操作列、首次载入骨架和刷新保留记录。Chromium 核验鼠标与 Tab 显现、Esc 焦点恢复、触控模拟下次要操作常驻、菜单 120ms 入场和减弱动效关闭。
- **本地构建**。最终 Apple Silicon `雁信.app` 为 0.1.46，应用标识 `dev.maildesk.desktop`。已用最终应用重打预览 ZIP，校验归档完整性，解包后核对可执行文件逐字节一致与项目固定签名。
- **验收边界**。正式安装启动、真实邮箱、Intel 与 Windows WebView2 未验证。**云端构建**未验证。**正式发布**未验证。

详见 [表格与操作反馈工作点](working/features/UI_DESIGN_AUDIT_0_1_45_WORKING.md#记录表格动效与操作反馈2026-11-25)。

## 前一阶段 · 设置六类配置复查（2026-11-25）

- **代码完成**。逐页核对邮箱账号、本地存档、应用偏好、阅读与写信、后台任务和关于。调整账号快捷操作、存档位置和未配置空态、偏好保存反馈、代理字段校验、签名与 AI 配置层次、任务折叠密度及更新入口。
- **自动测试通过**。前端 78 个文件、626 项及桌面脚本 37 项通过。生产与 Pages 演示构建、UI 铁律、1,885 条双语键、格式及 diff 检查通过。
- **场景验收**。隔离 macOS WKWebView 同数据采集 19 组 Retina 对比。1000×760 深色英文界面下，代理弹窗从高 782px 缩至 577px。Chromium 核验分类滚动恢复、缓存未保存值保留、字段错误关联与代理关闭焦点返回。真实账户操作、原生系统设置修改、安装启动、Windows WebView2 和 Intel 未验证。
- **本地构建**。Apple Silicon `雁信.app` 通过项目固定签名与 ZIP 完整性校验。**云端构建**未验证。**正式发布**未验证。

详见 [设置复查工作点](working/features/UI_DESIGN_AUDIT_0_1_45_WORKING.md#设置六类配置复查2026-11-25)。

## 前一阶段 · 通用界面视觉复查（2026-11-25）

- **代码完成**。基于 `d716995` 复查 Topinspo 规范。统一主按钮与键盘焦点的松绿强调，调整深色底面层次及输入、下拉、开关对比度。改进列表密度、搜索清除后的焦点、阅读回复组合按钮，以及通讯录、草稿和规则的空态入口。
- **自动测试通过**。前端 78 个文件、626 项，桌面脚本 37 项。生产与 Pages 演示构建、UI 铁律、1,861 条双语键、格式与 diff 检查通过。
- **场景验收**。隔离 macOS WKWebView 以相同演示数据采集 8 组 Retina 对比。覆盖 1380×900 浅色中文及 1000×760 深色英文。1000px 阅读工具栏从两行缩为一行，按钮保持 28px 点击尺寸。Chromium 核验搜索清除后回到输入框、回复菜单关闭后焦点返回及通讯录空态到搜索恢复。正式安装启动、真实邮箱、Windows WebView2 和 Intel 未验证。
- **本地构建**。Apple Silicon `雁信.app` 使用项目固定签名构建，核对包身份、版本、架构与 ZIP 完整性。**云端构建**未验证。**正式发布**未验证。

详见 [视觉复核工作点](working/features/UI_DESIGN_AUDIT_0_1_45_WORKING.md#通用界面视觉复查2026-11-25)。

## 前一阶段：侧栏间距、默认应用层级与复选框居中（2026-11-25）

- **代码完成**。收紧账号文字与箭头之间的留白。系统默认应用强调卡片标题、分组标题和列头。复选框及其点击区按邮件卡片高度垂直居中。
- **自动测试通过**。文件关联、渐隐及主界面相关 16 项通过，生产构建、UI 铁律、1,864 条双语键、格式及 diff 检查通过。
- **场景验收**。相同虚构数据的隔离 WKWebView 对比，220px 侧栏文字到箭头的间距从 24px 降至 10px，箭头点击区为 32px。85px 与 118px 两种邮件行的复选框选中与未选中均位于行中心。默认应用卡片在 1380px 浅色中文及 1000px 深色英文下复核。正式桌面安装启动、Windows、Intel 与真实系统关联未验证。
- **本地构建**。Apple Silicon 本地包通过项目固定签名与压缩包完整性检查。**云端构建**未验证。**正式发布**未验证。

详见 [视觉复核工作点](working/features/UI_DESIGN_AUDIT_0_1_45_WORKING.md#侧栏间距默认应用层级与复选框居中2026-11-25)。

## 前一阶段：邮件选择与应用偏好视觉优化（2026-11-25）

- **代码完成**。固定邮件行复选框位置，扩大批量操作点击区。侧栏溢出的账号名和地址分别从右缘渐隐。系统默认应用突出实际应用名，文件关联共用列标题，网络代理与阅读缓存同步整理信息层次。
- **自动测试通过**。全量前端 78 个文件、626 项通过，最终文案调整后复验文件关联与阅读缓存专项 11 项。生产构建、Pages 预览、UI 铁律、1,864 条双语键、格式及 diff 检查通过。
- **场景验收**。相同虚构数据下，macOS 隔离 WKWebView 实测同一行复选框的勾选位移从 6.66px 降为 0，默认应用卡片高度从约 381px 降到 299px。Chromium 拖动侧栏核对长邮箱渐隐与恢复，并打开阅读、写信、工作台和过滤规则页面。正式桌面实机、Windows 和 Intel 未验证。
- **本地构建**。Apple Silicon 生成独立应用包，项目固定签名及压缩包完整性通过。**云端构建**未验证。**正式发布**未验证。

详见 [界面视觉优化工作点](working/features/UI_DESIGN_AUDIT_0_1_45_WORKING.md#0146-之后邮件列表和应用偏好复查2026-11-25)。

## 前一阶段：Windows 跨页验证已修复并通过（2026-11-25）

邮件列表在单次渲染内复用日期格式化器，测试保留实际 200 行分页、双模式、跨页往返、连续导航与末封禁用。[Windows validation](https://github.com/ansermail/anser/actions/runs/45574430358) 的前端、原生安装包和 WebView2 冒烟均通过，两条用例分别用时 37.6 秒和 42.7 秒，原 60 秒 CI 期限保留。详见 [0.1.46 发布工作点](working/releases/RELEASE_0_1_46_WORKING.md#主分支-windows-前端验证超时2026-11-25)。

## 最近正式发布：0.1.46（2026-11-25）

新版品牌图标及界面修订已随 [0.1.46 Alpha](https://github.com/ansermail/anser/releases/tag/v0.1.46) 于 15:28 正式公开。三平台构建、九份资源、更新签名、公开更新清单及官网下载链接已核验，Homebrew 配方已同步。隔离预览已退出，已安装的正式应用由用户自行升级。验收状态见 [0.1.46 发布工作点](working/releases/RELEASE_0_1_46_WORKING.md)。

## 前一阶段：品牌图标替换（2026-11-25）

首轮完成信封内的大雁剪影、飞雁衔信、折纸大雁三款草案，随后比较圆润折纸雁的翼根折面、雁身折面与衔信版本。用户提供新的雁形与信封共用轮廓的参考，当前以该轮廓为方向，试用墨绿 `#244D3F`、灰绿 `#74967D` 与暖白 `#FAF6EC`。

用户确认采用暖白底、墨绿「大雁传书」应用图标。沿认可的造型绘制可编辑的 [SVG 母版](../assets/branding/anser-app-icon.svg)，以 Tauri CLI `icon` 命令生成 macOS、Windows 桌面资源，再以 `icon --png 1024` 生成官网与客户端共用的 `public/app-icon.png`。官网首页与演示页标签栏也使用同一 PNG。

本地通过 `npm run build`、`npm run build:preview`、`npm run test:desktop`（37 项）、官网与演示专项测试（11 项）、`npm run format:check` 和 `git diff --check`。浏览器核对官网页首、演示侧栏与两页的标签栏引用均加载同一 PNG。使用 `iconutil` 解包 macOS ICNS，并解码 Windows ICO，核对现有尺寸列表与透明边缘。同步最新 main 后，用 pnpm 10.28.0 复验生产和 Pages 构建、格式及 11 项专项测试。

图标提交 [`937b451`](https://github.com/ansermail/anser/commit/937b4519b2f873f41e1a6d20712a1a4adf1f560c) 已推送到 `main`。[Preview Pages](https://github.com/ansermail/anser/actions/runs/45556019391) 部署通过，线上 PNG 与本地 SHA-256 一致。macOS Apple Silicon 已构建并启动隔离的「雁信预览」（`dev.maildesk.brandpreview`），核对项目固定签名、包内 ICNS 和原生窗口侧栏的新图标。预览无账号，与正式版并行运行，留给用户体验。记录时 [Checks](https://github.com/ansermail/anser/actions/runs/45556019392) 与 [Windows validation](https://github.com/ansermail/anser/actions/runs/45556019518) 仍在运行，未创建桌面发行版本。

## 前一阶段：升级包管理器至 pnpm 10 并合入 main（2026-11-25）

- **迁移范围**：
  - [package.json](../package.json)：声明 `"packageManager": "pnpm@10.28.0"`，将内部脚本 `build` / `build:preview` 切换为 `pnpm`，配置 `pnpm.onlyBuiltDependencies: ["esbuild"]`（消除 pnpm 10 忽略构建脚本警告），并显式补全此前在 `npm` 扁平依赖下被隐式提升的直接依赖 `@tiptap/core`（`^3.31.3`）。
  - 锁文件与配置：由 `package-lock.json` 导入并生成 `pnpm-lock.yaml`，移除 `package-lock.json`；[src-tauri/tauri.conf.json](../src-tauri/tauri.conf.json) 的 `beforeDevCommand` / `beforeBuildCommand` 切换为 `pnpm dev` / `pnpm build`。
  - GitHub Actions 流水线：[ci.yml](../.github/workflows/ci.yml)、[windows.yml](../.github/workflows/windows.yml)、[release.yml](../.github/workflows/release.yml)、[signing-check.yml](../.github/workflows/signing-check.yml) 与 [preview.yml](../.github/workflows/preview.yml) 统一接入 `pnpm/action-setup@v4`（自动读取 `packageManager`）+ `actions/setup-node@v6` (`cache: pnpm`) + `pnpm install --frozen-lockfile`（[preview.yml](../.github/workflows/preview.yml) 路径触发同步改为 `package.json` + `pnpm-lock.yaml`；[homebrew.yml](../.github/workflows/homebrew.yml) 仅运行裸 `node` 脚本保持不变）。
  - 文档同步：更新 [AGENTS.md](../AGENTS.md)、[README.md](../README.md)、[USAGE.md](USAGE.md)、[WINDOWS.md](WINDOWS.md)、[UPDATES.md](UPDATES.md)、[HOMEBREW.md](HOMEBREW.md) 与 `docs/guidelines/` 中的常用命令与四文件版本同步约定（`pnpm-lock.yaml` 不写入根包 `version`）。
- **五阶段验证记录**：
  - **代码完成**：已完成（已提交并快进合入本地 `main`，尚未推送远端）。
  - **自动测试通过**：本机 macOS（Node `v22.18.0` / `pnpm 10.28.0`）全绿通过 `pnpm install --frozen-lockfile`（无忽略构建脚本警告）、`pnpm format:check`、`pnpm check:ui`、`pnpm check:i18n`（1,868 条双语键）、`pnpm release:check`、`pnpm test:desktop`（37 项）、`pnpm build`、`pnpm build:preview`、`pnpm test:ci`（78 文件 / 626 项）、`pnpm tauri --version`（`2.12.0`）与 `git diff --check`。
  - **真实场景验收 / 云端构建 / 正式发布**：**未验证**（尚未提交推送触发 GitHub Actions 的 macOS / Windows / Pages 流水线，亦未在 Windows 实机执行 `pnpm install --frozen-lockfile` 与打包验证）。

## 前一阶段：全量 70 项 UI 设计规范沉淀与 U1–U11 全量打磨已合入本地 main（2026-11-25）

- **本机 Codex 配置与项目规范拆分**：备份 `~/.codex/config.toml` 为 `~/.codex/config.toml.backup-20261125`，设置 `project_doc_max_bytes = 131072`，移除不支持的 `mcp_servers.penpot.type` 字段，`codex doctor` 启动配置警告清零且 Penpot MCP 实测连通；根目录 [AGENTS.md](../AGENTS.md) 从 `82,757 B` 精简至 `8,494 B`，详细规范拆分至 `docs/guidelines/`（7 份）；[雁信 UI 设计规范](UI_DESIGN_GUIDELINES.md) 扩展为完整收录 Topinspo Design Vocabulary **全部 70 项设计词条**加「克制文案与反冗余副标题」原则，并同步更新 [WINDOWS.md](WINDOWS.md)、[KEYCHAIN.md](KEYCHAIN.md) 与 [docs/README.md](README.md)。
- **UI/UX 走查与 Codex 三轮修复（U1–U11，共 36 个前端文件 +808/-420 行，未改动 `src-tauri/`）**：
  - **U1–U8**：WKWebView `trackPointerFocus` 区分指针点击与键盘绿环、`--control-border` 提升复选框/周历/四象限对比度至 WCAG AA、写信三行左对齐（461px）、统一应用偏好标题与存档 8px 基线指标并精简冗余线、发送记录 7 列 shadcn `Skeleton` 骨架、过滤规则单一主按钮/工作台结构化空态/通讯录删除危险态、`tabular-nums` 与侧栏底部 20px 缓冲、全局 `prefers-reduced-motion`。
  - **U9–U10**：删除设置页 8 条冗余副标题与 23 对废弃双语键并精简自解释小字；新增 `src/lib/scroll-fade.ts`，为主侧栏纵向（18px）与写信富文本工具栏横向（16px）接入透明通道 CSS `mask-image` 动态边缘渐隐。
  - **U11**：补齐标题 `text-wrap: balance`、按钮/导航无缩放按压反馈、统一自然缓动 `--ease-out`（`cubic-bezier(0.22, 1, 0.36, 1)`）、高频异步按钮按双语最长文案稳定宽度（防宽跳）、设置右侧滚动区与邮件列表 18px 边缘渐隐，以及邮件行键盘焦点 `hover-reveal` 勾选框显现。详见 [0.1.45 UI 设计规范走查工作点](working/features/UI_DESIGN_AUDIT_0_1_45_WORKING.md)。
- **五阶段验证记录**：
  - **代码完成**：已完成（规范文档拆分与 U1–U11 纯前端 36 文件已提交并快进合入本地 `main`，尚未推送远端）。
  - **自动测试通过**：Codex 三轮均全绿通过 `npm run check:ui`、`npm run check:i18n`、`npm run format:check`、`npm run test:ci`（**78 文件 / 626 项通过**）、`npm run build`、`npm run build:preview` 与 `git diff --check`。
  - **真实场景验收（分层记录）**：
    - **隔离 Chromium 实测（1920×1050 & 1000×760，明暗双主题）**：已完成，U1–U11 全部达标（含鼠标 `pointerdown` 隐藏焦点环、键盘绿环、Checkbox 3.65:1/4.77:1、写信三行 461px 左对齐、侧栏与写信工具栏渐隐、双语异步按钮稳宽、邮件行键盘焦点显现复选框）。
    - **macOS 原生 WKWebView 隔离实包复验（`dev.maildesk.preview0145`，1440×900，0 账号，明暗双主题）**：已完成并清理临时包与数据目录——实测确认 U4/U9 设置页瘦身与 8px 基线存档指标、U10/U11 浅/深双主题 18px `-webkit-mask-image` 边缘渐隐、U2/U6/U7 工作台周历刻度/四象限/居中结构化空态与双列等宽统计、U1 粗黑三重框消除并收敛为单层品牌绿环。注：自动化经 `AXPress` 触发不派发 `pointerdown`，物理鼠标点击 `data-pointer-focus` 及带账号写信/签名勾选框在原生 WKWebView 下仍待带账号环境顺手点验。
    - **Windows 10/11 原生 WebView2 实机验收**：**未验证**。
  - **云端构建 / 正式发布**：**未验证**（尚未提交推送、未运行云端 CI/Release；正式发布版本仍为 **0.1.45 Alpha**）。

## 前一阶段：UI 设计规范（2026-11-24）

已将 Topinspo 词汇表中适用于雁信的间距、层级、状态、组件模式与交互反馈整理为 [雁信 UI 设计规范](UI_DESIGN_GUIDELINES.md)，并接入 AGENTS.md、UI 专项规范与文档索引。本轮范围为文档，后续 UI 任务使用新规范及其验收清单，界面与原生验收随实际 UI 改动开展。

## 前一阶段：0.1.45 已发布（2026-11-24）

基于本机已安装 `/Applications/雁信.app`（v0.1.44）只读全界面走查与前后端全量审计，已完成一轮前端（`src/` 40 文件）与 Rust 桌面后端（`src-tauri/` 21 文件）联合优化（详见 [0.1.44 真机走查与前后端优化工作点](working/features/UI_UX_AND_BACKEND_AUDIT_0_1_44_WORKING.md)），并正式发布 **0.1.45 Alpha**。按用户意见跳过左侧「我的账号」邮箱截断项（侧栏可拖动调宽），保留 macOS 菜单栏左键唤起主窗口及 SQLite 持久化级别约定。

- **前端重点**：修复 AI 智能助手卡片中宽排版溢出、补齐 `:root`/`.dark` 未定义的 `--muted-foreground`/`--ring`、修复规则提示条按钮对齐、深色写信输入背景、通讯录搜索图标、`SelectTrigger` 省略号、1000px 阅读与周历工具栏裁切、发送详情滚动与单列看板宽度；工作台改用共享 shadcn `InputGroup` 数字时分控件（`time-spinbox.tsx`），并将「日期」与「具体时间」优化为等高标题行（右侧正向开关）+ 36px 严格单行等高控件（全天按钮 / `09 : 00` 原地切换，结束日期保持纯日期）；修复多步服务器规则校验、富文本主题切换、写信会话关闭与 Windows 附件名、`localChanges` 清理、收件人串档/展开态泄漏、侧栏双高亮、隐藏设置页轮询暂停与 `ArchiveTier` 输入保护，以及多处双语文案（含将后端测试通知正文统一迁入 `src/locales/`）。
- **后端重点**：`reconcile_folder` 与 `save_remote_folders` 改为差异写入，空同步不再破坏分页游标或重建会话图；`realtime.rs` 改用每线程独立令牌 `WatchClaim` 消除重启竞态；`Store::new()` 按需回填 `message_listing`；补齐 `messageId`/`serverMessageId` 索引与单事务 `mark_folder_read`；补齐 `imap` `catch_unwind`、优化定时轮询只读预检、`Store::outbox()` 去 BLOB/去 N+1 连接、18 个重型/写库命令异步化、远端资源复用代理缓存 `reqwest::Client`、附件缩略图单次解析加 32 项缓存、`mail_page` 复用结果集，以及托盘/Dock 按版本刷新、安全退出等待 `send_gate`、外部 `.eml` 窗口复用与双语测试通知。
- **本地与云端验证**：本地门禁全绿——`npm run release:check`、`npm run check:i18n`（1,887 条双语键）、`npm run check:ui`、`npm run format:check`、`npm run build`、`npm run build:preview`、`npm run test:ci`（77 文件 616 项）、`npm run test:desktop`（37 项）、`cargo fmt --check`、`cargo test --lib`（482 通过/5 项既有条件忽略）、vendored IMAP（39 项）与 `git diff --check`。隔离 macOS 原生开发预览包（`dev.maildesk.preview0144`）已实机复核 7 组核心视觉改动及工作台明暗双主题时间布局，并已停止清理。
- **正式发布与分发**：固定源码 `1e7e238bb8cd974c289cd570afc5dde641307664`、注释标签 `v0.1.45`。[Checks 45340348743](https://github.com/ansermail/anser/actions/runs/45340348743)、[Windows validation 45340348545](https://github.com/ansermail/anser/actions/runs/45340348545)（重跑失败作业后全绿）与 [Release desktop 45340357092](https://github.com/ansermail/anser/actions/runs/45340357092) 全部成功。[Release v0.1.45](https://github.com/ansermail/anser/releases/tag/v0.1.45)（ID `456407212`）于 2026-11-24 15:04:35（Asia/Shanghai）公开为 latest，九份资源与 `latest.json` 核验通过，三端安装器及标准更新端点匿名返回 HTTP 200。[Homebrew 45345188443](https://github.com/ansermail/anser/actions/runs/45345188443) 成功并生成配方提交 `b962bd0`；首次 [Preview Pages 45340348583](https://github.com/ansermail/anser/actions/runs/45340348583) 在安装器公开前取消，公开后 [Preview Pages 45345215670](https://github.com/ansermail/anser/actions/runs/45345215670) 部署成功。本机正式应用未替换，由用户自行更新；Windows/Intel 实机、短窗发送详情定时改期、托盘/通知/外部窗口复用与原位升级仍待后续验收，完整证据见 [0.1.45 发布工作点](working/releases/RELEASE_0_1_45_WORKING.md)。

## 前一阶段：文档目录归类（2026-11-23）

`docs/` 根目录从 89 个文件精简为 9 个核心长期文档，新增 [文档索引](README.md) 并记录后续归类约定。专项方案迁入 `docs/plans/`，功能/走查/排查工作点迁入 `docs/working/features/`，发版审计工作点迁入 `docs/working/releases/`，演示截图迁入 `docs/screenshots/`；全部使用 `git mv` 保留历史。同步更新 AGENTS.md、README.md 及文档内相对链接，`docs/releases/`、`docs/licenses/`、`docs/USAGE.md` 等被官网、许可声明和发布脚本引用的固定路径保持不变。

本轮核对：全仓库 143 份 Markdown 的 299 处相对链接全部可达，`npm run release:check`、`npm run test:desktop`（37/37）与 `git diff --check` 通过。仅目录与链接整理，未修改代码、构建配置或发布产物。

## 前一阶段：0.1.44 已发布（2026-11-22）

从本地 `main` 的 `1bcb544` 创建 `codex/ui-ux-review`。按走查报告整改深色邮件、签名、存档路径、写信、阅读、后台任务和窄窗。逐项修复、复现数据与验收记录见 [0.1.43 走查工作点](working/features/UI_UX_REVIEW_0_1_43_WORKING.md)。写信升级与邮箱服务商图标已在本地 `main`，走查修复已合入本地 `main`。

本轮 macOS 隔离 QA 与 Chromium 实页验收已完成。前端 76 个文件、595 项通过，Rust 库 473 项通过、5 项既有条件忽略，生产与 Pages 示例构建、双语、UI 铁律与格式检查通过。临时 QA 已清理。Windows/Intel、原始服务商邮件资源、正式安装包和云端构建当时未复验，走查修复当时尚未推送或发布，后续已并入 0.1.44。

用户用真实 Soniox 邮件复核 P0-1，发现页脚仍有黑底替换。根因是保护逻辑只接受 320 字以内的品牌区域，而该页脚为 3 行、571 字。现为带紧凑图片的多行品牌页脚放宽到 1200 字，自动回归覆盖超过 320 字的页脚；本地重建的 0.1.43 arm64 实包在深色下已显示完整 `#f4f4f4` 圆角底板、文字和黑色 Soniox 字标。该补充修复仍留在本地 `main` 未提交，应用保持运行供用户复核。

第二轮实机复验继续修复 4 组问题：服务器状态同步表改用 56.5rem 紧凑列宽并保留 9rem 操作列，1920×1050 实包已完整显示操作表头与关闭提醒按钮；非编辑区 Backspace 在捕获阶段取消 WebKit 的整页后退，顶层主应用和外部邮件窗口增加 React 错误边界，实机连续按键 10 次保持原页；英文侧栏副标题改为自然折行、窄窗收取状态上限增至 220px，1000px 宽实包完整显示两项，阅读容器低于 620px 时发件人与操作栏分行；附件声明但无独立文件时的提示移到正文上方。后端、MIME 和真实邮件未修改。

最新一轮继续完成附件、定时发送、表格菜单和账号弹窗布局：附件恢复紧凑自适应卡片，并为首屏 PNG/JPEG/GIF/WebP 显示真实缩略图；定时发送改为不占正文高度的 Popover；表格菜单改为完整可达的两列操作布局；保存范围的服务器保留期输入与说明同行；特殊文件夹改为用途、目录和已识别结果三列。最新 macOS arm64 本地实包已只读复核 ArcZip 图片附件缩略图、2×3 表格前后菜单、定时面板覆盖位置、保存范围同行控件及 Gmail 长路径三列布局。复测邮件已清空并舍弃，定时发送未确认，设置未保存。代码仍在本地 `main` 未提交，安装版、Windows、Intel、云端构建及正式发布未验证。

实机复核继续发现附件缩略图四角为直角、透明区域呈灰色。根因是 CSS 引用了未定义的 `--radius`，且缩略图容器铺了 `var(--muted)`。现改为 8px 命名圆角并移除灰底，透明图片直接使用附件卡片背景。重建后的 macOS arm64 实包已重新打开 ArcZip 邮件，`logo-188.png` 保持透明背景和原始灰、紫、橙配色，不再出现灰色方块。

定时发送的 24/60 项小时分钟长菜单已替换为使用 shadcn `InputGroup` 的紧凑数字输入。支持两位直接输入、回车或失焦校验补零、键盘上下键、聚焦时滚轮及输入框内上下按钮，越界值恢复上一有效值。按用户复核把箭头从右边框向内收拢。未来时间约束进一步改为静默限制：过去日期灰显禁用，当天的输入范围从不早于下一分钟开始，越界输入恢复、调节按钮停在边界，面板打开后计划时间过期会自动推进；不再显示红色错误行，提交函数继续复用同一校验。macOS arm64 实包已实际输入当天过去的时分并确认界面自动回到有效时间，日期面板中 11 月 16–21 日均不可点，取消面板且未创建计划。

收件人、抄送和密送在阅读页、对话气泡及外部邮件窗口统一改为前 3 项加可点击的 `+N`。点击后不再弹层，而是在该字段行内展开全部地址、按可用宽度自然换行，按钮改为“收起”；三个字段共用同一组件，保留每个地址原有右键动作，并移除整行包含全部地址的超长悬停提示。macOS arm64 实包只读打开含 24 个抄送的 MVNE 邮件，头部显示 3 个地址与 `+21`，行内展开完整地址并可收起，未修改或发送邮件。

写信表格菜单的 8×6 插入网格改为固定 20px 方格和 4px 间距，并把整个菜单改为按内容宽度收缩。行列操作仍为两列，尺寸、重置与删除改到底部单列整行，消除插入网格右侧的大片空白；菜单可访问高度保持不变。

最终完整门槛已通过：前端 77 个文件 601 项、桌面脚本 37 项、Rust 473 项且 5 项既有条件忽略、vendored IMAP 39 项，生产与 Pages 构建、UI 铁律、1,863 条双语键、TypeScript、Prettier、Rust 格式、发布资源及差异检查通过。本地 0.1.44 签名包版本、应用标识和严格签名有效。首轮 App 测试在并行负载下有一项本地 5 秒超时，单独重跑及整文件 91 项重跑均通过。

2026-11-22 已提交并推送本地 `main`，固定源码 `aa8ed1d019952b2868b711cc1186df1a35d3b27f`，创建注释标签 `v0.1.44`。远端保护分支拒绝合并提交后，历史线性化并保持候选文件树不变，未发布错误 Release。[Checks 45015594342](https://github.com/ansermail/anser/actions/runs/45015594342)、[Windows validation 45015594364](https://github.com/ansermail/anser/actions/runs/45015594364) 与 [Release desktop 45015608793](https://github.com/ansermail/anser/actions/runs/45015608793) 全部成功。正式 Release `454405997` 于同一天 19:48:37（Asia/Shanghai）公开为 latest。九份资源及更新签名、Mac 双架构元数据与固定签名、DMG/更新归档一致性、Windows 安装启动冒烟、匿名下载和标准更新端点核验通过。Homebrew 配方提交 `36c69b3` 与双 DMG 摘要一致；首页在安装器公开后由 [Preview Pages 45019437445](https://github.com/ansermail/anser/actions/runs/45019437445) 部署成功，线上 bundle 为 0.1.44，三个安装器链接均返回 HTTP 200。Windows/Intel 实机、长期使用及正式包原位升级仍待用户验收，完整证据见 [0.1.44 发布工作点](working/releases/RELEASE_0_1_44_WORKING.md)。

## 前一阶段：邮箱服务商图标（2026-11-21）

添加账号弹窗和设置页账号卡片按服务商 ID 使用同一套本地图标。Gmail、Outlook、Microsoft 365 使用官方 SVG，QQ 邮箱、腾讯企业邮箱和网易使用官网位图。网易个人和企业邮箱共用较清晰的 48px 品牌标识，自定义与未知服务商显示信封。来源记录在 [实施与验收状态](IMPLEMENTATION.md#邮箱服务商图标2026-11-21)，账号配置及侧栏色点保留既有行为。

Chromium 示例邮箱验证深浅两套主题，七个品牌选项、通用信封和两张已有账号卡片均正常绘制，核对两处使用同源的本地资源，并实测点击 QQ 邮箱仍进入对应表单。账号和保存策略专项 23 项、App 新增账号流程 1 项、生产与 Pages 预览构建、UI、国际化、Prettier 与差异检查通过。临时浏览器空间已关闭。改动已合入本地 `main`，尚未发布。

按用户要求启动隔离的 macOS 开发版 Anser Account QA，独立标识为 `dev.maildesk.providerqa`。原生浅色示例窗口实测打开邮箱账号设置和添加账号，核对新增弹窗全部 8 个图标正常绘制。2026-11-22 用户确认验收通过，已退出 QA、删除临时应用包并停止其 Vite 服务。写信编辑器和品牌图标一起进行本地合并验证，完整前端 74 个文件 584 项通过，Rust 库测试 472 项通过、5 项既有条件忽略。Windows 与正式安装包仍未复验。

## 写信编辑器升级（2026-11-20）

在 `codex/compose-editor` 工作树基于 0.1.43 发布记录提交 `c6af7d3` 推进 [写信编辑器方案](plans/COMPOSE_EDITOR_PLAN.md)。富文本和 Markdown 共用 Tiptap 画布，接入表格菜单与右键操作、行列拖拽及精确尺寸弹窗。Markdown 提供实时语法、结构化粘贴和源码视图。尺寸和合并关系用内联 HTML 保存在 Markdown 源码中，发送和右侧预览继续走同一套正文准备流程。

隔离的 macOS Tauri 开发实例已实测快捷插表、拖拽（当前列 394px、行 83px）、右键精确调整（总宽 640px、列宽 210px、行高 96px）、Markdown 标题、回车建表、智能粘贴、在源码与画布之间切换、草稿重开和深浅色画布。发送预览显示可投递表格和静态任务勾选，专项断言核对内联宽高。验收后已退出示例邮箱并停止开发进程。

生产和 Pages 预览构建、UI 铁律、1837 条双语键、Prettier 和差异检查通过。完整前端回归 74 个文件、582 项通过，详情见方案末尾。改动留在本地工作树，Windows 实机、真实收件客户端及云端构建未验证，版本尚未发布。

同日按截图反馈继续修正表格和任务排版。编辑区及发送预览表格四角为 8px 圆角，保留折叠边框和尺寸。编辑区按任务节点的勾选属性对齐复选框，预览与投递把静态符号放到任务正文首段或紧贴行内文本。macOS 隔离开发版已在深浅主题核对两侧实际绘制，实测切换任务勾选后预览更新，并复验列宽和行高拖拽。开发版留在深色示例预览。本轮写信与邮件 HTML 专项 68 项通过，生产和 Pages 预览构建、UI、国际化、Prettier 与差异检查通过。

用户随后在原生示例窗口发现中线向左拖动会选中单元格，最右边框也无法缩窄。原列宽逻辑依赖鼠标悬停命中，外框宽度又继续受 100% 规则约束。改用 Pointer Events 按下时直接命中边界，按实际单元格边界和 TableMap 读取宽度。中线双向调整相邻两列，外框双向调整总宽并尽量保持比例。macOS 在用户打开的示例草稿实测中线左右移动、表格缩窄及再次拉宽、预览更新和行高拖拽，最后弹窗读到总宽 444px、当前列 198px、行高 70px，开发窗口留在该示例预览。写信和邮件 HTML 专项 69 项、生产构建、格式与差异检查通过。

按 Markdown 截图反馈，编辑区和发送预览顶部内边距统一为 8px，首标题不再叠加默认上边距。代码块用 8px 圆角细边框，引用竖线两端收圆。演示版单独插入正文图片时使用明确的演示模式说明，剪贴板同时含文字和图片文件时保留文本粘贴。用户确认附件提醒已有正常表现，本轮沿用发送栏提醒和确认逻辑。macOS 示例窗口实测富文本和 Markdown 的标题间距、代码块、引用线及发送预览。写信、排版和附件提醒专项 91 项通过，覆盖混合剪贴板及图片提示。

用户要求写信画布、发送预览及收到的 HTML 配色与排版一致。将正文底色、字色、字号行距、标题、段落、列表、代码、表格及引用样式集中到同一组规则。画布使用同源 CSS，预览保留准备好的原配色，发信与定时提交均把当前配色内联到投递正文。引用的独立细条四角收圆，任务勾选用同色符号并保留编辑期操作。macOS 开发版核对了浅色示例的代码、引用及表格，锁屏后的最终深浅配色与边距通过 Chromium 对照验证，每种主题的 76 项计算样式一致，点击任务即时更新。写信及邮件 HTML 专项 111 项和 Rust MIME 专项 16 项通过，覆盖定时记录正文等于预览正文，以及从 MIME 解码得到原样的已准备 HTML。生产和 Pages 预览构建、UI 与国际化、前后端格式及差异检查通过。未发送测试邮件，收件端自身的版面宽度、样式支持与主题改色仍可能影响显示。

## 前一阶段：0.1.43 已发布（2026-11-18）

用户授权的工作台改动已提交推送，固定源码 `a5c6545dce7f110ec3b45383361558a65c3787ba`，注释标签 `v0.1.43`。0.1.43 于 2026-11-18 11:43:45（Asia/Shanghai）公开为 latest。发布前全量门槛通过，云端 Checks、Windows validation 和 Release desktop 均成功。九资源、三份更新签名、Mac 双架构元数据与固定签名、DMG/更新包一致性、Actions 产物及匿名公开下载、标准更新端点均核验通过。

Homebrew 校验与配方更新成功，Preview Pages 在安装器公开后恢复部署并成功，Chromium 实页核对首页版本和三个系统安装链接均为 0.1.43。本机复核已运行安装版 0.1.42，开发进程和 1420 端口已退出，用户自行升级到 0.1.43。Windows/Intel 实机工作台使用及用户原位升级仍待验证。源码、Actions、资源摘要和本轮检查结果见 [0.1.43 发布工作点](working/releases/RELEASE_0_1_43_WORKING.md)。

## 前一阶段：工作台各视图右键删除（2026-11-18）

按用户反馈，为月历里的单条事项、右侧当日清单（含已完成）、周/日全天及定时事件、四象限与看板添加共享 shadcn ContextMenu（编辑、删除），事项表格原有完整右键菜单追加删除。所有入口共用原有删除确认、ID/revision 校验与失败反馈，不修改 Rust 或存储协议。跨日显示删除的是同一条记录，菜单选择不会先打开编辑抽屉。

生产构建（含 UI 铁律、1800 条双语键、TypeScript）、工作台专项 24 项、关联回归 2 文件 115 项、完整格式与 diff 检查通过。新增十组测试覆盖月历、清单、已完成、周、日、全天、四象限、看板、表格、失败保留；每组都验证取消、确认与同名其他事项不被删除。macOS 固定签名开发版已热更新，原生实际右键验证清单、周/日全天事件及表格显示删除入口；清单选择删除直接打开确认并取消，既有事项完整保留，没有在本机删除用户记录。Windows 原生菜单及实际删除持久化仍未验收。

## 前一阶段：工作台时间红线修复（2026-11-18）

用户原生复核发现周/日视图时间红线不可见。根因是规则使用 `background: var(--destructive)`，而此前只在 Tailwind 主题中直接定义了 `--color-destructive` 色值，没有提供 `--destructive` 根变量；线与圆点透明。现统一定义 `--destructive` 并让 Tailwind 语义色引用它。此前仅确认时间线 DOM 存在，不能算实际显示通过，本轮更正。

macOS 正在运行的固定签名开发版已热更新，原生点击日历 → 周后截图确认：11 月 18 日今天列的 10 点小时格内，按当时约 10:18 的分钟位置显示红线及左侧圆点。页面已留在周视图方便用户查看。时间线仅在今天的对应列显示；其他日期或滚出当前时间段后不显示在可视区。本轮 `npm run build`、`npm run build:preview`（含 UI 铁律和 1800 条双语键）、工作台专项 14 项、CSS 格式及 diff 检查通过。Windows 原生显示仍未验证。

## 前一阶段：工作台走查修正（2026-11-17）

按 Gemini 对已安装 macOS 雁信的七张标注图修改工作台：周/日默认从 08:00 显示，保留 24 小时、今日描边及当前时间线；年览宽屏四列，固定迷你日期格高度并突出当前月/今日，窄区降为三列或两列；右侧当日清单空态提示回车快添。四象限可直接切前后日、选择日期或返回今天，并给坐标轴加文字、把新增入口靠近计数。事项顶部合并筛选、空表隐藏勾选列；状态看板按列新增，可拖到同组可见状态列并经既有版本校验保存。报告去掉公共筛选与重复标题行，抽屉直接显示结束日期入口，项目管理移到标签右侧。

`npm run build`、`npm run build:preview`（含 UI 铁律、1800 条双语键、TypeScript）、格式与 diff 检查通过；初版关联回归 2 文件 104 项，增加看板回归后工作台专项 14 项通过。Chromium 隔离演示复验周历 08:00 精确对齐、同周换日保留今天和时间线、年览在 1920×1050 一屏显示全部 12 个月，1340px 三列、640px 两列且工作台无横向溢出；深色今日描边、四象限日期切换、事项同排筛选、空表首列与报告的单一项目筛选均已核对。真实鼠标将带结束日期的虚构事项拖到空状态列，重开确认状态更新、结束日期保留；刷新演示后临时记录清空。未替换已安装客户端。按用户要求，macOS 已通过 `npm run desktop` 启动固定签名的本地开发版，并在原生窗口打开工作台供用户查看；完整原生交互、Windows 与发布构建仍未验收，后续从 [工作台工作点](working/features/WORKBENCH_WORKING.md) 的原生复验清单继续。

## 前一阶段：官网内嵌演示（2026-11-16）

官网原有的收件、本地留存、自动归类与写信四个截图位已改为共用 `/demo/` 的可交互场景，随同一次 Pages 构建更新。窄屏提供选中场景的全页入口，官网语言传给演示。移除四张过期展示截图。演示继续使用隔离内存虚构数据，并禁用正文和签名的本机文件导入。

本机 macOS 已通过 `npm run build:preview`、`npm run build`、`npm run format:check` 和 `git diff --check`，App、主题、平台识别、示例规则与发送记录共 5 个测试文件 109 项通过。Chromium 核对四个场景、切换示例邮件、编辑主题与打开投递预览、真实发送与正文文件导入禁用、中英文联动，以及 390px 宽度下全页入口和回官网链接。用户已确认提交并重新部署官网。部署前已匿名核对 0.1.42 的双架构 macOS DMG 与 Windows x64 EXE 均返回 HTTP 200。

官网代码提交 `83d2f305c094992e35b2b9e0f2ca028c78573a73` 已推送 main。[Preview Pages 43796890368](https://github.com/ansermail/anser/actions/runs/43796890368) 构建与部署成功。线上首页和独立演示加载新版资源，Chromium 打开四个场景并核对首页展示区已无旧截图，下载区三个链接均指向已公开的 0.1.42 安装包。本轮为官网部署，原生桌面与其他浏览器未重新验收。

## v0.1.42 正式发布（2026-11-15）

用户已授权提交当前工作台、邮件 AI 和邮件组织改动并发布新应用。0.1.42 固定源码为 `2faab2545d147f3c272cb08c68727da007a8c4a4`，注释标签为 `v0.1.42`，Release ID `446061216`，已于 `2026-11-15T13:08:09Z` 公开为 latest。正式范围见 [v0.1.42](releases/v0.1.42.md)，完整证据见 [0.1.42 发布工作点](working/releases/RELEASE_0_1_42_WORKING.md)。本地门槛通过：前端 74 文件 562 项，Rust 472 项通过/5 项条件忽略，桌面脚本 37 项，IMAP 39 项，钥匙串迁移示例 16 项通过/2 项条件忽略；生产与 Pages 构建、UI 铁律、1794 条双语键、Prettier、Rust 格式、发布资源检查及 diff 检查通过。

[Release desktop 43713551214](https://github.com/ansermail/anser/actions/runs/43713551214) 的检查、双架构 macOS、Windows x64 与草稿汇总全部通过。九项正式资源、三个更新签名、标准 latest 清单、macOS 双架构 App 元数据/架构/关联/许可/固定签名、DMG 与更新归档一致性及匿名下载均通过。[Homebrew 43717403327](https://github.com/ansermail/anser/actions/runs/43717403327) 已成功，配方提交 `0f63a6e` 只更新 `Casks/anser.rb`，版本与双 DMG 摘要正确。发布提交与文档收尾已线性推送到 `main`。[Windows validation 43717702282](https://github.com/ansermail/anser/actions/runs/43717702282) 的前端、Rust、安装器构建、正式安装启动与托盘恢复全部成功。[Preview Pages 43717702827](https://github.com/ansermail/anser/actions/runs/43717702827) 已部署，线上首页模块为 0.1.42，Windows EXE 与两个 Mac DMG 下载地址均返回 HTTP 200。主分支收尾提交因 `[skip ci]` 未重复创建 Checks；同一源码已在 Release desktop 的 `check` 作业通过。开发预览、测试 Vite 与无头 Chrome 已退出，端口 1420/1433 已释放；恢复检查时 `/Applications/雁信.app` 为 0.1.41，用户随后自行完成应用内升级，最终复核为 0.1.42、签名与 designated requirement 有效且应用正在运行。升级操作本身未旁观，Windows/Intel 实机长期使用和更多邮件模板仍未验收。

用户复核后指出月历仍缺少方格边框、今天圆圈、项目色点和具体时间，最后一行高度不一致；事项表字段仍混在一列，工作报告会让左侧范围与右侧正文一起滚动，自定义时间范围弹层宽度异常，AI 报告在真实模型配置下失败。本轮已按原型修正上述差异：月历恢复统一网格边框、今天数字圆圈、项目色点与时间，六周行等高；事项表拆为勾选、工作事项、状态、项目分类、所属日期、优先级、重要、紧急和关联邮件，默认按所属日期与具体时间倒序；关联邮件直接显示邮件图标和源邮件主题，悬停查看全文，点击打开源邮件；左侧报告范围与右侧报告标题固定，只有报告正文滚动；自定义日期范围使用固定宽度弹层。上一轮整体放大的工作台字号已回滚到原型的 10–12px 辅助/正文比例及 23px 报告标题，不扩展修改邮箱、写信或设置。

后续复核中，月历前后月份的占位格改为显示真实日期与对应事项，前后月内容降低视觉层级，点击后会切换到该日期所在月份。用户认为蓝色过重后，当前月改为低饱和灰绿色细框与同色系浅底，选中日期只加深一级。用户指出左上角框线偏粗后，进一步移除首行格子的上边框和首列格子的左边框，统一由外层卡片提供单线边界；实页计算样式确认首格上、左边框均为 0px，外层卡片各边为 1px，内部网格保持等宽单线。当天事项卡底部“邮件中的时间提醒可加入工作台”提示区已整体移除，内容区域延伸到卡片底部。月历导航标题和右侧当天日期标题改用同一套等宽字体与等宽数字，导航标题按年/月/周/日模式预留固定宽度。

AI 报告后端改为结构化结果优先并兼容常见实际返回：接受 `text`、`report`、`content` 等字段、Markdown 代码围栏和前后说明，普通纯文本报告也可直接展示；纯 JSON 却没有可用文本字段时仍会拒绝，避免把结构壳显示给用户。写作修复、摘要和报告的严格字段校验边界继续保留。

最新复核定稿一级入口为日历、四象限、事项、工作报告，导航下方不再显示分割线。事项表头缩至 31px，状态、项目分类和优先级统一使用图标或色点加文字；右键菜单图标为 14px，图标与文字间距统一 8px。看板改为中性列头、普通细边框卡片和局部状态色，项目名称使用色点。分组同时作用于表格与看板，分组看板只显示该组实际存在的状态列。四象限使用带中心轴、网格和 Q1–Q4 标识的统一平面，任务卡支持跨区域拖拽，放下后同步更新并持久保存重要与紧急标记；只展示当前选中日期的未完成事项，工具栏显示日期和当天待处理数量。

最终复核进一步要求关联邮件直接可用、摘要更紧凑。事项列表现按日期和具体时间倒序，SQL 查询在读取事项时联表生成只读 `mailSubject`，不将该派生字段写回事项 JSON。关联邮件列显示邮件图标与主题，单行省略、悬停查看全文，点击直接打开邮件；无关联时不再显示“已关联”占位。工作台表格的状态、优先级、重要和紧急使用 20px shadcn `Badge`，优先级以旗标、减号和警示三角区分。AI 工作摘要移除模型来源文字，在标题右侧提供复制图标，复制原始 Markdown。侧栏“保存在这台设备”下的条目保持约 30px 紧凑行高。工作台组件专项 13 项、Rust `work_items` 专项 4 项、完整 Rust 库 472 项通过（5 项既有条件忽略），相关前端回归 42 个文件通过；`npm run build`（含 UI 铁律、1794 条双语键、TypeScript 与 Vite）、`npm run check:i18n`、`cargo fmt --check` 与 diff 检查通过。`App.test.tsx` 标签用例曾在并行负载下单独触发一次 5 秒超时，单独重跑通过。浏览器开发页验证了日期/时间倒序、邮件主题省略与悬停、点击主题打开邮件、20px 徽章和明暗主题；macOS 原生应用本轮尚未重新验收，Windows 原生界面仍未验收。

用户原生实测指出四象限 HTML5 拖拽不生效，并且默认外框、网格横竖线和虚线空态框造成视觉误导。根因是桌面 WebView 的原生拖放接管会拦截页面 `dragstart/drop`，此前自动化仅模拟 DOM 拖放事件。当前已改用 Pointer Events，以卡片左侧圆点为视觉锚点并保留按下位置相对指针的偏移；目标象限内的任意位置都可放下。画布已去掉外框、底色、网格线和空态虚线框，只保留中心轴线及上端、右端细箭头。开发页已用真实鼠标完成 Q4 到 Q1 的按下、移动、释放，拖动胶囊、目标高亮与释放后状态更新均实际出现，临时记录已删除。

四象限事项已从固定整行改为按标题和时间内容宽度自适应的胶囊，并在象限内横向排列、自动换行。开发页以 8 条不同长度临时事项核对，单行可并排显示 3–4 条短事项，长标题不会撑满整行，拖动影像沿用原胶囊宽度；核对结束后验证数据已清空。

日历右侧当日清单已在新增按钮左侧加入复制入口，输出纯文本日期与带编号的事项标题。每条事项的全部子任务按原顺序紧随其后，以两空格缩进和 `-- ` 前缀展示。实现使用当前项目筛选下的当日全部记录，包含已完成事项并按时间排序；空日期禁用，复制成功和失败均有提示。专项测试覆盖纯文本顺序、父事项和多子任务格式；开发页已实测复制内容为 `2026/11/15` 后依次列出上午、已完成和下午事项，空日期按钮状态也已核对，临时数据已清空。

周/日视图事项进一步改为紧凑事件卡。周视图卡片高度约 39px，元信息行显示状态色点、时间和状态文字，标题行显示项目色点、单行省略标题及高优先级标记；日视图把状态文字展开，并允许标题显示两行。两类视图共用中性底、状态语义色柔和混色、1px 边框和 6px 圆角，已移除原来的粗左侧色条。浅色与深色、约 980px 宽窗口均实页核对，无横向溢出。

工作报告左侧新增「AI 报告提示词」入口，可保存最多 2000 个字符的自定义分组、章节、措辞与 Markdown 格式要求。附加要求通过独立 `instructions` 字段传给模型，后端仍保留工作记录不可信数据边界和单一 JSON `text` 返回约束。报告摘要内容改为经 DOMPurify 净化的 Markdown 渲染，支持标题、列表、表格、代码和链接。新增前端自定义提示词传递与 Markdown 渲染测试、后端提示词约束测试；工作台前端 11 项、关联回归 2 文件 102 项、Rust 库 471 项通过（5 项既有条件忽略），生产构建、1788 条双语键、UI 铁律、Prettier 与 diff 检查通过。真实模型尚未用自定义提示词复验，Windows 原生界面也未验收。

本轮工作台与通用表格专项 11 项通过，`npm run test:related -- src/components/workbench.tsx` 通过 2 文件 101 项；`npm run build` 含 UI 铁律、1775 条双语键、TypeScript 与 Vite 构建通过，Prettier 和 diff 检查通过。浏览器开发页在 1920、1440、980px 以及浅色、深色下实页核对入口顺序、无导航分割线、表头高度、菜单图标间距、看板分组与空列隐藏、项目色点、坐标平面和日期/数量说明；980px 下工作台内容区 `clientWidth = scrollWidth = 650px`，无横向溢出。此前完整前端 74 文件 559 项、Rust 库测试 469 项（5 项既有条件忽略）与原生 DeepSeek 报告结果保留为前一阶段验证；本轮未重跑完整前端/Rust 套件，也未重新验收 Windows 或原生坐标平面布局。

按用户要求，原型中的 12 条虚构记录继续保留在本机开发客户端 SQLite 供逐项比对，并保留客户协作、产品设计、日常工作三个项目。重新挂载后事项表读取 12 条，四象限待处理数量为 2/5/2/1，默认 11 月 9–15 日报告读取 1 条完成记录，切到本月为 12 条、完成 2 条。原型里的示意邮件没有对应本机邮件 ID，因此未伪造 `mailId`。临时写入的探测记录已删除，写入前数据库备份位于 `/tmp/anser-mail-before-workbench-seed-20261115-121218.sqlite3`。

周视图复核修正日期范围与全天区显示。中文周范围按钮从 21rem 扩至 23.5rem，日期范围、下拉图标、上一周、今天、下一周之间统一保留 6px 间隔；浏览器开发页实测最长范围 `clientWidth = scrollWidth = 376px`，无文字裁切或控件重叠。当天后续复核进一步把全天与定时事项统一为状态语义色事件卡，周视图标题单行、日视图两行，时间格最小高度继续保持 68px，全天区最小 50px、最多 150px 内部滚动。

事项表不保留行尾三点按钮，关联邮件列显示邮件图标、源邮件主题并可直接点击打开。右键任意表格行会先显示整行选中态，再打开 shadcn ContextMenu，提供编辑、状态、项目分类、优先级、四象限及可用的关联邮件操作。浏览器已实际通过右键菜单把一项“进行中”改为“已完成”，本地持久结果同步更新；菜单图标尺寸、间距以及分组看板实际渲染也已核对。

附件提醒已推送 `origin/main`，源码提交 `ba4f87b4f3333dcb86d564cf281a63aa877dc2cb`，版本保持 0.1.41。根据用户确认的工作台原型，本轮已将界面接入 Anser 的真实事项与 SQLite 项目数据。工作台采用日历、四象限、事项、工作报告四个入口，事项内部切表格/看板，支持搜索、项目/状态筛选与可选分组。复用 shadcn/ui、TanStack Table 和现有滚动容器，表格每页 14 条；关联邮件显示主题并可直接打开，右键菜单继续保留同一入口。

日历支持年/月/周/日与年份直达，全年 12 个月可点日期进入月历。周/日完整覆盖 24 小时，日期与全天区固定，无时间事项进入全天，00:00 为有效具体时间，时间格可直接新增。月/周/日/年均配当天清单，待处理与已完成分开，新增/编辑统一右侧抽屉。跨日事项、关联邮件、子任务、重要/紧急、版本保护与 CSV/Markdown/打印/邮件草稿继续可用。报告日期倒序，同日具体时间从晚到早。

新增持久 `work_projects` 项目目录，兼容提取已有事项项目，空项目也可独立保存。项目更名/删除在 SQLite 即时事务中更新关联记录与版本，删除项目保留事项并取消项目归属；前端同步未保存草稿的项目字段，并保留其他输入。预计/实际工时的前后端与旧 JSON 清理同本轮接入。

前一阶段接入验证为完整前端 `npm test` 74 文件 556 项、Rust `cargo test --manifest-path src-tauri/Cargo.toml --lib` 467 项通过（5 项既有条件忽略），`npm run build`、`npm run build:preview`、UI 规则、1736 条双语键、`npm run format:check`、Rust 格式与 diff 检查通过。专项覆盖项目事务、重启恢复、重复名称、旧版本拒绝、表单内新增自动选中和未保存输入保留、年览及报告顺序。Ego 浏览器在 Anser 实际页面使用虚构数据实测新增、项目增改删、刷新恢复、全天与 23:59、表格/看板、报告、年历及明暗主题。1440/1100/980/640px 页面无横向溢出，窄区按内容内部滚动。

曾按用户要求把工作台主体整体放大到 14px；用户随后要求先以原型为准比对，本轮已撤回该整体放大，恢复到原型日历事项、表格和报告约 10–12px 的层级，保留报告标题 23px、统计数字 25px 等原型的明确层级。字号规则仍只作用于工作台及其记录抽屉，没有扩散到邮箱阅读、写信或设置。

当前实现随 0.1.42 进入正式桌面构建。原生开发实例已载入本轮前后端代码，真实 DeepSeek 报告生成成功；原生项目增删改仍需完整验收，Windows 实机与系统 PDF 打印尚未复验。下一步从 `docs/working/features/WORKBENCH_WORKING.md` 的产品接入记录继续真实场景验收。

## 工作台原型反馈修订（2026-11-15）

独立 UI 原型已增加全年 12 个月总览、年份输入与逐年切换。周/日视图扩展为完整 24 小时，顶部日期和全天区固定，无具体时间的记录进入全天；全天/小时格直接新增并预填日期时间，支持 00:00 和 23:59。项目管理可从工具栏或记录表单打开，支持新增、更名、重名检查与删除确认；删除后保留记录并归到“未分配项目”。报告和 Markdown 导出使用日期倒序，同日具体时间从晚到早。

原型 TypeScript、Prettier、独立 Vite 构建通过。Ego 浏览器实测年览、跨年直达、全天与午夜/深夜记录、项目增删改及重复名称拒绝、报告顺序和实际 Markdown 下载。修复动态项目选项更新导致表单选择回退首项的问题并复验。年/周视图 1440、980、640px 页面无横向溢出，浅深色截图已查看。本轮新增交互保持设计原型范围，示例数据在内存中，刷新恢复；正式工作台、SQLite 项目管理和原生验收待接入。

## 前一阶段：写信附件提醒（2026-11-15）

按用户提供的附件提醒参考实现写信时的高精度提醒。当前作者正文出现“详见附件”“我会附上报告”等明确附件意图，而草稿没有选中附件、包含的转发附件或正文内嵌媒体时，发送栏同一行显示紧凑的 shadcn Alert，提供“添加附件”和关闭入口。提醒覆盖纯文本、富文本、Markdown 与 HTML 源码，不检查自动签名和引用原文；附件设置、大小/格式、失败、否定、他人及历史附件等描述性上下文会被排除。关闭只收起当前证据，发送和定时发送仍会在未添加附件时再次确认。

原生 macOS 开发实例以虚构英文正文实测提醒出现在发送栏按钮行，未选择附件、未发送邮件；测试正文清空后关闭，未保留测试草稿。附件检测与写信交互专项 53 项通过；完整前端 74 个测试文件 554 项、Rust 465 项通过且 5 项既有条件测试忽略、桌面脚本 37 项通过。生产构建、UI 铁律、1705 条双语键、Prettier、Rust 格式及 diff 检查通过，保留既有 Vite 动态导入及分包体积提示。本阶段按用户要求提交并推送到 `origin/main`，版本保持 0.1.41，后续转入工作台 UI 案例研究与设计方案。规则匹配是保守的高精度方案，不保证覆盖所有个性化表述，也未在 Windows 实机复验。

## 前一阶段：可选工作台入口（2026-11-14）

用户要求让不使用日历、事项视图或工作报告的人可以隐藏侧栏工作台入口。设置与账号 → 应用偏好新增「工作台」卡片和「显示工作台」开关，偏好持久保存，默认开启；旧偏好 JSON 缺少字段时继续显示。关闭只隐藏侧栏入口，不删除 SQLite 事项或任何工作台数据；停留工作台时返回邮件，摘要时间提醒和系统提醒入口提示先启用工作台。

原生 Tauri 开发实例通过辅助功能实际点击验证：关闭后设置开关为 `0`、侧栏工作台按钮数量由 `1` 变为 `0`，SQLite `showWorkbench` 写入 `false`；重新开启后开关为 `1`、侧栏按钮恢复为 `1`，数据库回到 `true`。App 集成测试同时覆盖关闭、重新挂载后保持隐藏、重新开启恢复入口和偏好值。前端完整 `npm test` 73 文件 511 项通过，Rust 465 项通过、5 项既有条件忽略，生产构建、UI 铁律、1701 条双语键、Prettier、Rust 格式、diff 检查及桌面脚本 37 项通过。Windows 原生外观仍未验收；改动保留本地，未提交或发布。

为降低日常回归等待，新增 `npm run test:changed` 按 Git 改动选择关联测试，以及 `npm run test:related -- <源码文件>` 按源码依赖选择测试；完整 `npm test` 仍是交付前门槛。当前完整前端耗时约 140 秒，其中单文件 `App.test.tsx` 的 91 项约占 130 秒，属于同一文件内串行执行的集成用例。

## 前一阶段：系统默认邮件应用与标签顺序（2026-11-14）

用户反馈开发版接收 `mailto:`、但 macOS 的默认邮件应用仍是 Thunderbird，要求从应用内直接修改。设置页“应用偏好”的原格式关联卡片已改为“系统默认应用”，顶部展示当前默认邮件应用。macOS 点击“设为默认邮件应用”后调用 Launch Services 将雁信设为 `mailto:` 默认处理程序，45 秒超时返回待处理，不自动重试；完成后重新读取实际处理程序，只有确认为雁信才显示成功。Windows 保持打开系统默认应用设置，不写注册表默认值或 UserChoice。

原生开发实例已实测：系统初始默认值恢复为 Thunderbird，设置页读到“当前默认：Thunderbird”；点击按钮后显示“雁信已是默认邮件应用”和“已是默认”，Toast 提示成功，Launch Services 实际 `mailto:` 应用为 `/Applications/雁信.app`。开发包和正式包共用 bundle ID，Launch Services 选择已安装副本符合既有按标识识别约定。未发送邮件，最终系统默认值按用户要求保留为雁信。

`mailto:` 的端到端原生流程也已复核：向稳定开发包显式打开带 `to / subject / body` 的链接后，macOS `RunEvent::Opened` 实际收到 URL，主窗口排空队列并打开预填写信窗口，不再误将 WebView 内的 shadcn Dialog 计入原生 sheet 而判定失败。验证生成的草稿已按精确 ID 清理，未发送邮件。该轮仅验证 macOS 稳定开发包；Windows 实机、正式安装包更新后的协议路由及默认应用行为仍需继续核验。

同一轮按新反馈将阅读区标签胶囊从时间后移到时间前，标题下方仍不重复标签。邮件列表、侧栏标签圆点和折叠层级沿用上一阶段，回归断言已覆盖标签胶囊是邮件元信息区首项。最终验证为前端 73 个测试文件 510 项、Rust 465 项通过且 5 项既有条件测试忽略、桌面脚本 37 项通过；生产构建内的 UI 铁律与 1697 条双语键、TypeScript、Vite 构建、Prettier、Rust 格式和 diff 检查通过，保留既有动态导入及分包体积提示。改动保留本地，未提交或发布。

## 前一阶段：空正文签名预览行距（2026-11-14）

用户反馈开启「附加邮件签名」后，左侧正文不应再出现签名，且首次打开发送预览、尚未输入正文时签名行距明显大于输入正文之后。左侧嵌入的签名预览已移除，写作正文只显示用户输入；签名只在右侧发送效果预览和最终投递内容中出现。

行距根因是默认富文本空编辑器尚未把 `<p><br></p>` 写回草稿，草稿 HTML 仍为空，而纯文本签名也不带 HTML。旧组合逻辑因此退回 `textToHtml` 的逐行 `<p>`，预览和收件 iframe 的默认段落下边距放大了行距；输入一个字后草稿 HTML 出现，才切到紧凑签名容器。现在空富文本正文也使用同一个 `data-anser-signature` 富文本路径，剔除不可见空段落，无正文时签名上边距为 0，有正文时为 18px。纯文本签名行高保持 1.45，HTML 签名的 `p/div/li` 使用零上下边距；预览和发送继续复用同一份 `prepareCompose` 投递正文。

已用 Chromium 示例页和隔离的多行纯文本签名复验：空正文时 iframe 无逐行段落，签名从顶部开始，行高约 20.3px、上边距 0；输入正文后签名上边距 18px、行高不变，左侧编辑器不含签名。签名、组合和写信专项 29 项、完整前端 72 个文件 501 项通过；UI 铁律、1660 条双语键、TypeScript、生产构建、Prettier 和 diff 检查通过，保留既有动态导入与分包体积提示。真实 Tauri 窗口及实际收件客户端尚未复验。改动保留本地，未提交或发布。

## 前一阶段：发送详情布局与发送记录密度（2026-11-14）

用户对比写信右侧发送预览、实际收到的邮件和设置页保存的纯文本签名，发现签名逐行间距过宽，并要求发送记录按业务字段拆成表格。发送路径与预览确实共同使用 `prepareCompose` 生成的 `deliveryHtml`，没有两套正文；问题出在组合纯文本签名时把每一行都转成 `<p>`，邮件正文 iframe 和收件客户端产生的默认段落外边距放大了视觉行距。现在纯文本签名使用保留空白和紧凑行距的单一容器，`<Name>` 等内容继续转义，HTML 签名保持原结构。回归测试确认签名不再生成逐行段落，预览和发送继续复用同一投递正文。

发送记录已从卡片列表改为 shadcn Table 与 TanStack Table，按状态、主题、收件人、计划时间、更新时间、服务器副本和详情操作拆列；整列为空时隐藏，长内容单行省略并保留悬浮完整值，每页 15 条，窄窗口只横向滚动表格。用户指出多人收件仍有展示缺口后，表格单元格改为“首个地址 + 剩余数量”，悬浮和可访问说明列出完整收件人、抄送和密送。详情弹层改为全宽信息网格，收件人、抄送和密送分别成组，地址标签支持换行，数量较多时只在固定高度的地址区滚动；SMTP 说明、错误、服务器副本诊断、改期与重发操作集中展示，操作位于右下角。

本轮已通过前端 72 个测试文件 498 项、UI 铁律、1660 条双语键、TypeScript 和生产构建。Chromium 使用 24 个收件人、5 个抄送和 2 个密送的虚构发送记录复验浅色、深色及 980×900 窄窗口：表格为 15 行、单行 41px，首个地址与 `+23` 同排；地址列表可视高度 88px、内容高度 312px 并在内部滚动，详情操作区保持可见，页面无横向溢出。尚未在签名修改后再次向真实收件人发送新邮件，实际客户端字体处理及大量真实联系人的排序和换行仍可能有差异。改动保留在本地，未提交或发布。

## 前一阶段：写信 AI 运行态与模型返回兼容（2026-11-14）

用户报告写信 AI 助手执行时出现一个孤立黑点，并最终提示通用“AI 请求失败”。黑点来自 assistant-ui 消息文本的默认运行态尾注，应用又额外渲染了“正在修改…”；现在消息部分只使用 assistant-ui 官方文字 primitive，运行中只保留一个旋转图标和状态文字。错误提示改为按配置变化、取消、超时、连接、代理/TLS、响应中断、格式、截断、响应大小、凭据和 HTTP 状态分类，未知错误仍有安全兜底。

真实 DeepSeek 请求确认失败发生在结果结构，不在连接或凭据：模型把每个改动段落写在 `replacement` 字段，而应用只接受 `text`，后端因此按严格格式拒绝。写信、摘要与翻译现在共用同一套官方 DeepSeek 结构化请求参数，修复提示明确要求 `index` 与 `text`，解析器同时兼容模型实际返回的 `replacement` 别名，仍拒绝未知段落、重复索引、多行旧段落和非法字符。解析错误只保留阶段、字段名和行列位置，不把邮件正文或原始模型响应写入错误提示或日志。

原生开发实例使用已保存的 DeepSeek 配置和一封虚构短草稿实测：“正在修改…”运行期间没有黑点，随后成功返回英文改写并在正文显示删除/新增 Diff；建议已舍弃，草稿清空后未保存，没有发送邮件。真实长邮件、其他兼容服务、Windows 及模型再次改变字段名仍未验收。

本轮验证：前端 72 个测试文件 496 项、Rust 461 项通过（5 项既有条件忽略）、UI 铁律、1657 条双语键、TypeScript、生产构建、Prettier、Rust 格式及 diff 检查通过；保留既有 Vite 动态导入与分包体积提示。改动仍在本地，未提交或发布。

## 前一阶段：表格滚动与任务卡视觉统一（2026-11-14）

邮件导入任务的状态色改为只由任务状态决定。“导入完成”即使包含单项失败也保持中性徽标，单项失败通过“失败”列表达，只有“导入已中断”使用红色。原生开发实例中的五条“导入完成”记录和一条“导入已中断”记录已核对颜色一致性与差异。

所有 shadcn Table 现在统一通过横向 shadcn ScrollArea 滚动，溢出时显示 5px、两端圆角的滑块，长文本继续单行省略并在悬停时显示完整内容；筛选规则、后台任务和写作业中的表格都复用这一基础容器。导入详情逐文件列表改为左侧文件名单行省略、右侧固定对齐的状态标签，“已导入”“文件不包含可识别的邮件”等反馈不再跟在文件名后参差排列；该失败文案末尾的句号已去掉。实际复验发现 Radix ScrollArea 自动生成的内部内容层仍会按完整文件名扩宽，现已单独约束其宽度，文件名单行截断且状态标签始终留在右侧可视区。

使用 Computer Use 在原生开发实例中核对导入任务状态、横向滑条和文件结果对齐，并打开真实长文件名记录确认文件名被截断、右侧“已导入”标签可见。全量前端 72 个测试文件 495 项通过，TypeScript、UI 铁律、1636 条双语键、生产构建、Pages 预览构建与格式检查通过。改动保留在本地，未提交或发布。

## 前一阶段：规则历史与规则任务表格化（2026-11-14）

过滤规则页的“服务器规则执行记录”和“规则处理任务”统一为 shadcn Table 与 TanStack Table。规则名称、主题、邮箱、操作类型、来源及目标文件夹、步骤、进度、匹配数、状态、详情、时间和行级操作按实际字段分列；整组为空的列及无可用动作的操作列隐藏。两表每页 10 条，刷新保留当前有效页，长内容保持单行并以悬停显示完整值。

“规则处理任务”的标题、说明和箭头现在是同一个折叠触发区，点击任一区域都能展开或收起，刷新为独立按钮且不会改变展开状态。按最新反馈移除了表格下方的重复说明与“查看保存与服务器任务”入口。原生 Tauri 开发实例使用真实规则记录实际点击标题、说明和刷新验证了上述行为，1000px 窄窗口确认表格在卡片内承接横向溢出。规则相关 4 个测试文件 19 项、完整前端 72 个文件 494 项、TypeScript、生产构建、Pages 预览构建、UI 铁律、1636 条双语键和 Prettier 检查通过。改动保留在本地，未提交或发布。

## 前一阶段：设置卡片统一与摘要目标语言（2026-11-14）

设置页所有普通 Card 和后台任务使用的折叠 Card 现在统一为 10px 圆角、轻边框、无阴影，覆盖邮箱账号、本地存档、应用偏好、阅读与写信、后台任务和关于雁信六类。AI 智能助手将模型配置与翻译偏好集中在同一张卡片的单列响应式布局中，宽区说明在左、控件在右，窄区上下排列；保存模型配置会先用固定测试文本验证候选地址、模型和密钥，验证失败时不写入配置、凭据或 revision。

邮件摘要改用翻译偏好中保存的目标语言，摘要缓存键包含语言并升级为 `summary-v3`。本机 Chromium 实测深色主题六个分类的可见卡片均为 `box-shadow: none`、`10px` 圆角，浅色截图也已核对。原生 Tauri 开发实例实际打开账号、AI 智能助手与后台任务页，确认单列布局、卡片观感和折叠卡边框一致。

前端 72 个测试文件 494 项、Rust 460 项通过，5 项既有测试按条件忽略；生产与 Pages 构建、UI 铁律、1637 条双语键、Prettier、Rust 格式及 diff 检查通过。真实模型请求、英文目标语言摘要的实际远端响应及 Windows 外观仍未验证。改动保留在本地，未提交或发布。

## 前一阶段：写信内容独立滚动（2026-11-14）

写信表单使用有界正文卡片，富文本和源码输入各自在编辑区滚动。发件人、收件人、主题、格式工具栏和发送栏保留原位，签名、引用及附件使用独立的限高区。卡片底部两角保持 12px，发送栏背景由正文底色纵向过渡到原有底色。

Chromium 用 100 段虚构草稿实测富文本、Markdown 和发送预览实际滚轮滚动。外层表单滚动量为 0，收件信息、工具栏、正文下沿及发送栏坐标保持不变，左右底角均为 12px，发送栏紧接卡片下方 6px。写信、富文本、转发附件 19 项测试及生产构建通过。原生桌面待复验。

## 前一阶段：正文输入留白与源码预览统一（2026-11-14）

正文输入的内边距收紧为上下 8px、左右 10px。Markdown 和 HTML 源码使用正文卡片全宽编辑，移除内嵌预览及其开关，统一使用右侧发送预览。保留原始源码保存及净化后的发送内容。Chromium 示例草稿实测富文本与 Markdown 的计算内边距、Markdown 编辑区占满卡片、以及 Markdown 和 HTML 修改后右侧预览实时更新。写信、富文本、转发附件和正文转换 31 项测试通过，生产构建、UI、1631 条双语键、Prettier 和 diff 检查通过。原生桌面待复验。

## 前一阶段：发送预览右侧面板（2026-11-14）

发送预览移入同一个写信窗口右侧，宽区并排约 464–608px，窄窗口从右侧覆盖。与 AI 助手互斥。预览复用发送正文生成与净化路径，编辑时实时更新，Esc 或关闭按钮回到预览入口。

Chromium 示例草稿实际验证较宽预览、面板切换、实时更新、Esc 关闭和 760px 窄窗覆盖。写信、富文本和转发附件专项 19 项通过，生产构建、UI、1635 条双语键、Prettier 和 diff 检查通过。原生桌面布局待复验，改动保留本地。

## 前一阶段：写信正文卡片与紧凑工具栏（2026-11-14）

正文及格式工具栏共用圆角卡片，移除单独的「正文」行。按反馈收紧外边距，左右 8px、顶部 6px，正文卡片到发送栏间隔 6px，移除发送栏顶部边框。Chromium 演示草稿实测上述间距及 0px 发送栏顶线，写信弹窗 10 项测试通过。AI 助手图标紧接主题切换，格式、发送预览及导入图标靠右，提供 shadcn Tooltip。格式菜单支持四种既有模式，源码当时有独立预览，现已统一到右侧发送预览。「包含原文」放到引用预览前。窄区左侧工具独立横向滚动。

Chromium 本机开发预览使用演示草稿实际验证卡片布局、图标顺序、富文本提示、切到 Markdown 再切回、发送预览及右侧助手。635px 宽度下右侧操作可见并能显示导入提示。写信、富文本及附件专项 20 项通过，生产和 Pages 构建、UI、1634 条双语键、格式及 diff 检查通过。原生桌面及实际正文文件选择待验收，改动保留本地。

## 前一阶段：后台任务按字段分列与紧凑行（2026-11-14）

按反馈拆出邮箱、目录、状态、操作类型及来源／目标；活动日志由显示层拆分能识别的时间、邮箱和事件，旧格式保留原文。整组空列和无实际动作的操作列隐藏。导入统计分列，整组为零才隐藏，保留单条记录的 0 值；详情直接打开，查看邮件、取消或清除收在行尾菜单。长内容单行省略，悬停查看原值和诊断。

7 个任务测试文件 34 项、App 活动专项 2 项通过，生产和 Pages 构建、UI、1633 条双语键、格式及 diff 检查通过。Chromium 使用现有表格组件及隔离的虚构保存、导入、目录核查数据，均实测单行 36px，已完成的保存记录没有操作列，目录详情溢出时保留完整悬停文字。原生和真实任务数据仍待验收，本轮改动保留在本地。

## 前一阶段：后台任务表格化（2026-11-14）

本地 `main` 中完整保存、邮件导入、服务器状态同步、目录来源检查、服务器文件夹操作及最近活动统一为 shadcn Table 与 TanStack Table 9.3.1。每个分组独立分页，每页 10 条，刷新保留当前有效页，清除后页数减少时回到有效页。导入保留处理计数、结果、详情与记录操作，进度条仅在排队或运行时展示。分类折叠、刷新及原有任务状态和操作条件沿用现有逻辑。

6 个任务面板和刷新测试文件 32 项、分页专项 1 项及 App 最近活动专项 2 项通过。生产和 Pages 构建、UI、1627 条双语键、格式和 diff 检查通过。Chromium 网页示例实测后台任务展开、导入表头与空态、最近活动表格和刷新不折叠，800px 窗口可在表内横向滚动，页面宽度未被撑开。真实导入数据及原生桌面布局待验收，任务操作以自动测试验证。改动保留在本地。

## 前一阶段：写信 AI 助手独立右侧面板（2026-11-14）

按用户第二张图调整，完整写信工具栏使用「AI 助手」，移除「插入本周事项」及其草稿插入路径。助手由 assistant-ui React 0.15.20 的 Thread、Message、Composer 和 ExternalStoreRuntime 驱动，按首次打开懒加载，现有锁文件依赖版本无变更。模型请求、草稿范围及应用后撤销沿用既有实现。宽窗独立并排，窄窗从右侧覆盖，关闭回到入口。

本轮 Chromium 生产预览使用虚构草稿验证两框顶部对齐、间隔 12px，760px 窄窗开启助手前后草稿宽度均 736px。实点指令发送、应用、撤销、Esc 关闭及关闭按钮回焦点均通过。写信、富文本、附件回归 20 项，App 写信和导航专项 12 项通过。生产和 Pages 构建、UI 及 1619 条双语键检查通过。原生桌面及真实模型待验收，本轮改动保留在本地。

## 前一阶段：邮件摘要浮层调整与复验（2026-11-14）

最新反馈已落实：摘要浮层移出正文和对话的滚动容器，固定在阅读区右上角，同一阅读区只展示一封邮件的摘要。去掉卡片上下分割线，「复制摘要」文字 11px、图标 12px。摘要和时间提醒使用一次模型请求，只有通过日期、时间和原文引文校验的提醒才展示。移除独立时钟入口，日历图标打开工作台预填事项，确认后才保存。外部邮件窗口也可打开同一入口，事项不关联本机不存在的邮件 ID。

本轮 Chromium 复验：正文实际滚动 130px 时摘要顶部保持 183px，浮层不在滚动节点内，卡片上下分割线均为 0px；使用隔离的网页预览数据实点日历图标，确认标题、日期及引文预填，保存后对应日期显示 1 个事项。前端相关 24 项及 Rust 模型组 21 项通过，生产和网页预览构建、UI、1616 条双语键及 Rust 格式检查通过。原生桌面与真实模型尚未验收，改动保留在本地。

主工作区 `main`，基线 `9f31dc9`。上一轮按用户截图调整摘要，正文右上角为轻边框、半透明浮层，正文和标题均为 12px，长内容在卡内滚动，时间提醒单独显示。收起可重新展开，关闭后焦点回到摘要入口。写信修复独立滚动对话区，应用和舍弃集中在改动区，以正文 Diff 审核。模型设置将连接测试集中展示，英文成功状态与中文一致，更改配置后提示保存再测。翻译目标语言可在对应卡片提交。

本轮本机 Chromium 使用虚构数据实际操作，检查摘要在明暗主题的渲染、收起及展开，并测得打开摘要前后正文均为 818×372px。宽写信窗口实际验证建议、应用及撤销，修正初版底部按钮被裁切的问题。约 600px 写信容器实测上下排列且无横向溢出，窄区舍弃的完整桌面交互待测。前端 `npm run test:ci` 71 文件 494 项通过，Rust `cargo test --manifest-path src-tauri/Cargo.toml --lib` 458 项通过、5 项条件忽略（模型与翻译组 21 项全通过）。生产及 Pages 构建、UI、1614 条双语键、格式与 diff 检查通过。已有本机 Tauri 开发实例，Computer Use 枚举超时，macOS/Windows 原生交互及真实服务、真实邮件仍待验收。未提交或发布。下一步见 [AI 功能工作点](working/features/AI_FEATURES_WORKING.md)。日历和多维工作台继续按原 PRD，阶段记录如下。

## 并行开发阶段：日历与多维工作台（2026-11-14）

2026-11-14 桌面交互复验：Computer Use 定位到本仓库的开发版雁信，但系统未批准它访问该应用，未读取窗口或操作日历。周视图日期列、年份下拉和跳转仍待原生实测，待访问获批后复用当前开发实例。

2026-11-14 开发预览状态复核：用户终端的 Tauri CLI 子进程已从本仓库开发版路径运行，且本仓库 Vite 正监听 1420，已观察到本机连接。复用现有实例。此前沙箱内启动端口受限，属于本会话限制；本次只核对进程和连接，界面显示与交互仍待实测。

2026-11-14 日历复验反馈：周／日时间格里的多个事项使用纵向布局，长标题在原日期列内换行，避免 14 日的事项横向盖住 15 日。年月跳转沿用 shadcn Select，年份下拉提供当前显示年份前后三年，其余年份可手动输入。工作台专项验证覆盖年份选项、下拉跳转、手动输入和同日事项所在列。当前环境拒绝监听 127.0.0.1:1420，原生布局和弹层待实测。

2026-11-14 参考用户日历截图，工作台新增月／周／日切换和独立四象限。周从周一开始，有全天栏及 24 小时时段，点时段的加号预填日期和时间。主入口、时段及象限添加使用 shadcn Dialog，既有事项仍从抽屉编辑。新增可选结束日期和独立的重要、紧急标记，复用原 SQLite 事项，缺省字段兼容已存数据。跨日事项覆盖起止日期，只有首日使用明确的时间，后续日期显示在全天栏。四象限与状态看板各自保留。截图中的重复规则、独立项目面板及跨日连条未在本轮实现。 本轮工作台前端 5 项、Rust 旧记录与日期校验专项 1 项、生产构建、UI 和 1611 条双语键及格式检查通过。常规开发预览在监听 127.0.0.1:1420 时被当前环境拒绝，原生界面待在已有开发实例复验。

2026-11-14 工作台界面反馈：入口移到侧栏底部通讯录正上方；月历卡片改用内边距和透明日历背景显示完整圆角，日期选中仅高亮数字圆圈。点顶部年月可以跳到目标年月，保留前后月份按钮及「今天」定位。工作报告按日期集中列出事项，每天从 1 开始编号，Markdown、邮件草稿和打印内容沿用日期分组，CSV 保持逐条明细。本轮工作台专项 3 项、UI、1588 条双语键与生产构建通过；开发预览仍被本机端口权限拦截，原生圆角外观待本机复验。

用户明确要求按原 PRD 继续，并要求使用中文计划。当前在本地 `main` 工作区，已新增工作台的月历、事项抽屉、多维表格、状态看板和工作报告。手动识别邮件时间后经确认入日历，工作报告可导出或开为草稿。计划、实现和未完项见 [日历与多维工作台实施计划](working/features/WORKBENCH_WORKING.md)。下一阶段包括自动化开关与任务、关联往来邮件结论、真实桌面验收；此前仅完成邮件 AI 首期的记录保留如下。

本阶段验证：生产构建通过；网页构建及隔离检查和格式检查通过；6 个前端专项文件 37 项通过，覆盖月历快速新增、表格/看板同步、阅读与写信回归；Rust 事项数据库和 AI 解析共 4 项通过，覆盖重开数据库、旧版本更新拒绝及提醒证据。真实桌面预览重试：常规开发端口仍返回 EPERM；内嵌前端后的原生编译成功，固定签名启动器仍无法解锁钥匙串，未打开应用。原生打印探针在系统服务连接失败后超时，PDF 真实排版与导出未验收。未触发真实模型或提交、推送、发布。

## 前一阶段：AI 功能首期实现，真实桌面验收待启动（2026-11-14）

用户已确认按 [AI 功能扩展 PRD](working/features/AI_FEATURES_WORKING.md) 实现首期，并亲自使用真实账号和已配置模型验收。当前 `main` 基线 `9f31dc9`，改动在本地工作区。三处入口已实现：阅读与写信的共享模型配置和翻译偏好、单封悬浮摘要、富文本写信修复对话及正文 Diff。兼容旧配置和 Key；会话缓存仅在窗口内；混合样式、含链接/图片的段落和表格不参与首期修复。应用 Diff 复用自动保存并支持一次撤销。使用既有 shadcn/ui 组件，自动化、工作台和日历按 PRD 留待后续。

验证：`npm run build`、`npm run build:preview`（含 UI、1514 条双语键、TypeScript 和 Pages 原生隔离检查）、7 个前端专项文件共 38 项、2 项 Rust 新功能专项、Rust 格式与 diff 检查通过。Rust 翻译组共 20 项，13 项通过，另外 7 项在尝试创建 loopback 测试监听器时因 EPERM 未能执行到 HTTP 断言。macOS/Windows 原生交互、真实模型和真实邮箱验收均待完成。

真实预览：`npm run desktop` 在本会话无法监听 127.0.0.1:1420（EPERM）。使用 `npm run desktop -- --no-watch --no-dev-server --config '{"build":{"devUrl":null,"beforeDevCommand":null}}'` 构建和嵌入生产前端，原生 Rust 编译完成，稳定开发启动器在解锁项目签名钥匙串时失败，未显示新版应用。当前会话查询本机代码签名身份返回 0 项。下一步在用户登录的 macOS 终端运行 `cd /Volumes/Others/mail && npm run desktop`，使用现有真实账号及配置，由用户点摘要和修复完成验收。未触发真实模型、发送邮件、替换正式应用、推送或发布。

## 前一阶段：分支清理与新功能准备（2026-11-14）

用户要求保留 `main`、清理其余分支，随后开始新功能开发。本地 `main` 与本地跟踪的 `origin/main` 同为 `9f31dc9`，GitHub 分支列表为 `main` 和 `codex/windows-support`。Windows 分支已合入 `main`，本地删除因 `.git` 写入受限失败。远程 Git 和 GitHub CLI 连接受限，浏览器也未打开分支管理页，远程删除未执行。

本地 `codex/release-0.1.36` 已合入且工作树干净。`local-backup/pre-release-0.1.38` 与主线对应的归档验收提交 `1a99af8` 仅存在三份文档的差异。`codex/mail-ai-development` 的提交已合入，但独立工作树仍有未提交和未跟踪的工作记录、邮件 AI 源码与文档，原样保留，恢复入口见该工作树内 `docs/LOCAL_FEATURES_WORKING.md`。其余本地分支均未删除。

## 前一阶段：正文间距与圆角复核（2026-11-12）

用户对照同一深色界面中的 GitHub 和 Supabase 两封邮件。核对已安装版本为 0.1.41，阅读区四周 10px 及 HTML iframe 12px 圆角均为主题无关的共用样式。只读核对本地缓存的模板结构：GitHub 正文以行内 1×1 图片开头，下一层容器在深色配色下使用 `#292929`，与截图像素一致。Supabase 正文开头没有该图片行，深灰内容从圆角边缘开始。

使用本机 WKWebView 和不联网的虚构结构样例复核。浅色、深色、深色界面下的原始配色三种模式均测得 10px 外间距和 12px 圆角。含该开头图片的样例中，内层内容起点比 iframe 顶部晚约 22.4px。不含开头图片的样例起点为 0px。此轮为核查，应用代码无变动，未重跑业务测试或构建，已发布版本见下方。若后续需要调整这类邮件，入口是单独评估首个行内像素图在正文中的占位，保留邮件作者的正常布局。

## 最近正式发布：0.1.41 正式发布与分发完成（2026-11-11）

0.1.41 于 20:55:53（Asia/Shanghai）公开为 [latest](https://github.com/ansermail/anser/releases/tag/v0.1.41)。源码 `c360d27b587a5b9aee4a1e07e24b00929cb5b65b` 包含已验收的主线改动 `49388dc`，统一阅读区正文四周 10px 留白，HTML 正文区域使用 12px 圆角。

本机前端 485 项、Rust 454 项、钥匙串迁移示例 16 项、桌面脚本 37 项、IMAP 39 项通过，生产和 Pages 构建及格式/版本检查通过。[Release desktop](https://github.com/ansermail/anser/actions/runs/43019626935) 全部成功，Windows 正式安装及托盘恢复冒烟通过。九资源匿名下载、三个更新签名、双架构固定 App 签名及 DMG/更新归档内容一致性、原始发布说明和标准 latest 更新清单已核验。

安装器公开后推送主线。[官网](https://ansermail.github.io/anser/)已切换到 0.1.41，三个安装链接均返回 HTTP 200。[Homebrew](https://github.com/ansermail/anser/actions/runs/43024599221) 校验通过，配方提交 `8cdd10a` 的版本与双架构摘要已核对。Windows 和 Intel 实机、正式包原位升级待验证。详见 [0.1.41 发布工作点](working/releases/RELEASE_0_1_41_WORKING.md)。

## 前一阶段：正文间距与圆角验收完成，提交主线（2026-11-10）

`main`，origin 为组织仓库，开工工作区干净。按用户要求将阅读区滚动内容四周间距统一为 10px，移除宽窄窗口和对话模式中的不同覆盖值；阅读区 HTML 正文不再叠加容器 margin，单封纯文本正文不再叠加 padding，HTML iframe 使用应用 `--radius-lg`（12px）圆角。样式仅作用于阅读区，邮件内部排版、写信/签名预览及打印入口不变；长期约定同步 AGENTS，行为同步 USAGE。

本轮验证：`npm run check:ui`、`npm run build`（含 1463 条双语键、TypeScript、Vite）、`npm test -- src/components/conversation-reader.test.tsx src/components/mail-content-loading.test.tsx src/components/translatable-mail-body.test.tsx src/components/external-mail-window.test.tsx`（4 文件 / 26 项）、`npx prettier --check src/index.css` 与 `git diff --check` 均通过。生产构建仅有既有分包/体积警告。网页示例已确认纯文本阅读区计算 padding 为 10px；网页虚构 HTML 动态挂载探针因模块导入/挂载失败，未取得圆角测量结果，不计作通过。

原生开发预览通过稳定启动器 `npm run desktop` 编译并输出 Running，新应用 PID 12306 的父进程为 Tauri CLI PID 12048，之后才绑定原生 UI。原账号与 5,499 封存档可见；深色界面的 HTML 邮件实际截图已观察到顶部/左右紧凑且一致的外层留白及内容圆角。用户随后明确表示“没问题，我验证完了”，本轮显示效果由用户验收通过。代理未独立完成浅色、窄区和多封对话的原生矩阵，不扩大本轮验收范围。

用户已授权将本轮四个文件提交并推送远程 `main`；提交前 `npm run format:check` 与 `git diff --check` 通过，已 fetch 并确认本地主线与远程一致。此检查点随正文样式一并提交主线；未改版本、创建标签或发布桌面包，正式版仍为下方 0.1.40。用户指定后续转到包含工作记录、摘要/分类建议/风险检测的独立工作树 `/Users/zhangxiaojun/.codex/worktrees/04d4d03e-f32a-48d1-8349-c6fea96cbdcb/mail`，保留其未提交工作后合并最新主线。切换、合并与后续开发状态以目标目录中的 `docs/LOCAL_FEATURES_WORKING.md` 和当前检查点为准。

## 上一正式发布：0.1.40 正式发布与分发完成（2026-11-08）

0.1.40 已于 2026-11-08T05:38:06Z 公开为 [latest](https://github.com/ansermail/anser/releases/tag/v0.1.40)，固定源码 `66b959e1f54ebb775fa4284c4ec4b120a55b63cf`，Release ID `438054978`。正式路径完成 Checks、Windows validation、三平台 Release desktop、九资源匿名审计、Homebrew 与官网；本机正式应用由用户自行升级。

最终本地门槛为前端 70 文件 / 485 项、Rust 454/5 条件忽略、凭据迁移示例 16/2 条件忽略、桌面脚本 37 项、IMAP 39 项；生产与预览构建、1463 条双语键、UI 铁律、发布资源与更新密钥、Prettier、Rust fmt 和 diff 检查通过。首轮云端大型分页用例超时只通过 `App.test.tsx` 的 CI 超时预算修正解决，业务断言均未失败，也未添加自动重试。

[Checks 42449075123](https://github.com/ansermail/anser/actions/runs/42449075123)、[Windows validation 42449075214](https://github.com/ansermail/anser/actions/runs/42449075214) 与 [Release desktop 42449122495](https://github.com/ansermail/anser/actions/runs/42449122495) 成功；Windows 正式安装、启动及真实托盘恢复冒烟通过。Mac 双架构固定签名/精确 DR、版本/架构/标识/中文本地化/EML 关联/许可、DMG 与更新归档一致性、三个更新签名和九个公开资源摘要均通过。

[Homebrew 42451544717](https://github.com/ansermail/anser/actions/runs/42451544717) 成功并只更新配方到 `5198b06`；[Preview Pages 42451625454](https://github.com/ansermail/anser/actions/runs/42451625454) 成功，线上模块为 0.1.40，双 DMG 与 Windows EXE 链接实际返回 HTTP 200。官网只在安装器公开后部署。

Windows 实机、Intel Mac、更多邮件模板与正式包原位升级尚未单独验收；`/Applications/雁信.app` 未替换。发版耗时与证据见 [0.1.40 发布工作点](working/releases/RELEASE_0_1_40_WORKING.md)，界面范围见 [UI / UX 改进工作点](working/features/UI_UX_REVIEW_WORKING.md)。

## 上一正式发布：0.1.39 正式发布与分发完成（2026-11-07）

`main`；0.1.39 已于 2026-11-06T15:40:16Z 公开为 latest，固定源码 `2f46fc6b9ac08f0e68ab8ecf0820699764aa7c3d`。Checks、Windows validation、Release desktop 和 Pages 成功，九资源与签名审计完成。Homebrew 首次排队超时、第二次因 Tap Trust 失败；修复 `49cad20` 后 [Homebrew 42327996645](https://github.com/ansermail/anser/actions/runs/42327996645) 完整成功，style/audit/fetch 通过，配方提交 `c2adfda6985dc313395997777c9005afae6ba19c` 仅更新 Casks/anser.rb，版本与双 DMG 哈希一致并已拉取。本轮未替换正式应用；收尾时其版本已为 0.1.39，用户升级过程未旁观验收。

已完成：

- 阅读区在选中邮件后立即用列表/本地索引显示发件人、收件人、主题、时间和操作栏，正文区域单独显示骨架；`mail_metadata` 补齐通知入口等列表尚未覆盖的头部，`mail_detail` 返回后替换为权威详情。正文加载失败时保留头部并显示“正文加载失败”和重试入口。回复、转发、打印、编辑为草稿等依赖正文的操作在详情就绪前禁用，键盘快捷键仍要求当前详情。
- 新增 `src-tauri/src/read_cache.rs` 与 `reading_cache` 表。在线阅读读取顺序为“完整本地存档 → 阅读缓存 → 服务器”；缓存键核对邮件 ID、账号、头部哈希和 Message-ID，读取时核对文件大小与 SHA-256。默认保留 30 天、容量 1 GB，按最后打开时间过期和淘汰；关闭缓存后每次重新联网。缓存文件位于应用数据根 `read-cache/`，不进入 `archive/`，不改变 `savedLocally`，不计入存档统计、备份、完整性校验或附加存档。
- 完整保存成功后删除该邮件缓存，移除账号前清理对应缓存；启动、保存偏好、清除缓存和写入后执行过期/容量维护，消息删除触发器与孤儿文件清理防止残留索引/文件。
- 设置与账号 → 应用偏好新增“阅读缓存”卡片，可设置关闭/7/30/90/365 天、256 MB–4 GB，显示邮件数与占用并确认后清除；演示模式和双语键已同步。

本轮自动验证：

- `npm test`：69 个测试文件、477 项全部通过，含 App 86 项、阅读头部即时显示、加载失败保留头部、阅读缓存设置卡片及跨卡片偏好保存保护。
- `cargo test --manifest-path src-tauri/Cargo.toml --lib`：454 项通过、5 项既有忽略，含 3 项阅读缓存专项（过期、身份变化、容量淘汰）。
- `npm run build`：UI 铁律、i18n 1439 条双语键、TypeScript、Vite 全部通过，仅有既有分包/体积警告。
- `npm run test:desktop`：37 项通过；`npm run check:i18n` 与 `git diff --check` 通过。
- `npm run format:check` 与 `cargo fmt -- --check` 通过。

原生开发预览已验证：

- 退出后台正式版后启动开发预览，确认 Tauri 输出 `Running` 且开发 App 为新进程后再操作；三账号均为在线阅读，打开 Gmail 与 QQ 邮件时头部（发件人、收件人、主题、时间、操作栏）先显示，正文区域单独显示骨架，随后正文加载完成；未再出现整页等待。
- 两封在线邮件打开后分别生成 `reading_cache` 记录与 `read-cache/*.eml` 文件（0600）；切到另一封再返回第一封，正文直接显示，数据库 `last_used_at` 从 22:08:35 更新到 22:08:53，确认缓存命中路径生效。
- 设置 → 应用偏好 → 阅读缓存显示“2 封 · 68 KB”、30 天保留、1 GB 容量和清除入口；容量选项已显示为 256 MB/512 MB/1 GB/2 GB/4 GB。
- 正式版 0.1.38 已正常退出并在验收后重新启动；本轮未发送邮件、未删除真实邮件、未执行清除缓存或完整保存，未替换 `/Applications/雁信.app`。

尚未完成：

发布收尾后已用 `npm run desktop` 恢复开发预览，确认 Running、新 App 为 Tauri 子进程，原生主界面显示三账号与 5,499 封本地存档；正式应用文件未替换，完整记录见发布工作点。

- 原生界面尚未实测缓存过期/关闭缓存后重新拉取、完整保存后缓存移除、设置保存及清除确认；这些路径由自动测试覆盖，仍需真实操作补验。
- 真实账号上的断网、磁盘不足、大附件和跨服务商长正文矩阵未验证；未在 Windows 实机验证。

下一步入口：缓存过期/关闭/清除路径继续补验；发布资源、Homebrew 修复及预览恢复见 [0.1.39 发布工作点](working/releases/RELEASE_0_1_39_WORKING.md)。

## 上一正式发布：0.1.38 已正式发布，分发核验完成（2026-11-04）

0.1.38 Alpha 于 2026-11-04 20:11:31（Asia/Shanghai）公开为 [latest](https://github.com/ansermail/anser/releases/tag/v0.1.38)，固定源码 `81656baf2e2df8e6415ad1d7ecb4a9686c5a3b06`、注释标签 `v0.1.38`。包含性能、附加存档、双级校验与此前翻译/排版修复；0.1.37 的旧源码标签与草稿保留未发布。

本轮完整本地门槛通过：前端 474、Rust 451/5 条件忽略、迁移示例 16/2 既有忽略、桌面 37、IMAP 39，生产/Pages/UI/i18n 1422 键/格式/版本通过。[Checks 41822622432](https://github.com/ansermail/anser/actions/runs/41822622432)、[Windows validation 41822622471](https://github.com/ansermail/anser/actions/runs/41822622471)、[Release desktop 41822622565](https://github.com/ansermail/anser/actions/runs/41822622565) 全成功，Windows Rust 450/3 条件忽略、前端 474 及正式安装/启动/真实托盘恢复冒烟通过。

九资源长度/摘要、三个更新签名、Mac 双架构固定签名/精确 DR/元数据/许可、DMG 与更新归档一致性、说明原文、匿名九资源下载与标准 latest 端点均通过。[Pages 41827157227](https://github.com/ansermail/anser/actions/runs/41827157227) 与 [Homebrew 41827139283](https://github.com/ansermail/anser/actions/runs/41827139283) 成功，配方 `60ae6eb` 的版本和双 DMG 哈希一致。官网在安装器公开前恢复并保持 0.1.36，公开后才部署新版。

本机正式应用未替换，更新由用户自行完成。原生完整归档进度/取消/取回、6.4 万封真实规模、磁盘满/热插拔、Windows/Intel 实机及正式安装升级仍未验证；既有副本和设置页验收范围不扩大。下一步为上述实际场景补验，发布与资源证据见 [0.1.38 发布工作点](working/releases/RELEASE_0_1_38_WORKING.md)。

## 前一阶段：性能与附加存档补丁已在本地提交（2026-11-04，以下为发布前历史）

`main`；性能与附加存档补丁只提交到本地，不推送、未改版本号、未打标签、未发布，公开 latest 仍为 0.1.36。用户提供的 `PERFORMANCE.md` 明确标注适用版本为 **0.2.8（本地 main，未推送）**，样本 62,988 封、DB 4.1–4.4 GB、外置存档约 13 GB；当前仓库版本仍为 0.1.37。性能热点已按当前代码定位并修复，但不能把 0.2.8 的完成状态或性能数字直接当作本仓库结果。

已提交的性能修改：

- `snapshot_metadata` 按 `query_revision` 缓存全库统计、目录列表、目录未读和账号星标未读；邮件、来源、目录健康、服务器目录与发件箱变化仍通过既有触发器使缓存失效。回归覆盖邮件改为已读后的统计/侧栏计数变化及来源隔离后的归零。
- 打开单封邮件和 `mail_metadata` 改读已物化的 `conversation_members` / `conversation_counts`，不再为一次读取重建全量会话图；对话读取也按根节点直接查询成员。
- 分页改为从 `search_documents d JOIN message_listing` 驱动，并显式保留 `readable_listing` 的“完整保存原件可读、隔离在线来源不可读”语义；正文覆盖只在正文搜索时计算。
- 为消息解析器版本及“完整保存 + 时间倒序”路径补充索引；会话投影和读取使用现有物化表。
- `mail-updated` 前端刷新改为 1 秒节流，保留执行期间到达的尾随刷新，后台事件失败不遗留永久 `running` 状态；手动刷新仍即时合并。

验证结果：`cargo check --lib` 通过；Rust 库测试 435 项通过、4 项既有忽略；前端 67 文件 470 项通过；`npm run build`（含 UI 铁律、1367 条双语键、TypeScript、Vite）、Prettier、rustfmt、桌面脚本 37 项与 `git diff --check` 通过。5 万封虚构库 release 门槛通过：逐封列表首屏 283 ms（热缓存 65 ms），对话列表 802 ms（热缓存 429 ms）；主题/正文搜索 46–142 ms，最慢的 2 字正文搜索逐封 271–272 ms、对话 535–541 ms。测试库为合成数据且未清 OS 缓存，不代表截图中的 6.4 万封 APFS 真实库或原生 UI 已验收。

截图判断：图中的“附加存档”、7 天保留、立即归档、取回本地、最近归档记录均来自另一套版本，当前 0.1.37 没有这些能力，不能只靠查询优化解决。对 **63,914 封 / 13.7 GB 原始邮件 / 435 MB 内置库**，建议建立独立“存档分层与校验”阶段；迁移仍须先复制校验再切换，不自动回退、不改写 MIME。

本轮已完成的存档双级校验改动：

- 新增 `src-tauri/src/archive_verification.rs` 与 `archive_verification_status`、`start_archive_verification`、`cancel_archive_verification` 三个命令。快速校验核对原件存在性、普通文件和索引大小；深度校验核对 SHA-256、MIME 解析与附件解码。后台线程执行，支持进度、取消、单实例、问题明细最多 200 条、结果持久化及重启后未完成任务标记为取消。
- 校验全程持有存档与存档位置读锁，阻止迁移或删除在校验中移动文件；外置盘不可用直接报错，不回退本机。
- 设置页统计增加内置 SQLite 索引大小；校验控件改为快速/深度/取消，600 ms 轮询进度，并防止迟到状态响应覆盖新操作。
- 验证：前端全量 67 文件 472 项、Rust 库 440 项（4 项既有忽略）、生产构建、UI、1377 条双语键、Prettier、rustfmt 与 diff 检查通过。真实存档副本（5,499 封、464 MB，原档未改动）快速校验 5,499/5,499、约 146–200 ms；深度校验 5,497/5,499、约 42–72 秒，2 封为数据库已记录的两条 HTML Base64 异常；取消实际停在 29/5,499，完成结果持久化可重新读取。原生界面与截图规模的 6.4 万封副本仍未验收；当前本机开发数据仅约 467 MB、5,499 个存档文件，不能冒充截图中的大体量样本。

本轮新增的“附加存档”能力：

- 新增 `src-tauri/src/archive_tier.rs`、`archive_tier_status`、`configure_archive_tier`、`archive_tier_now`、`archive_tier_retrieve`、`archive_tier_normalize`、`open_archive_tier`。外置目录配置、标识、SQLite 索引、保留天数、复制校验后移除本机原件、取回、规范年/月目录和独立 `index.html` 均已实现。
- 读取路径先本机、后附加存档；本机损坏不回退外置同名文件。断盘时账号与近期邮件可用，旧邮件明确提示连接原磁盘。删除存档/本地文件夹已同时处理外置原件、共享哈希与可恢复暂存；本机存档位置迁移允许附加存档接管的哈希。
- 快速/深度校验已覆盖本机与附加存档；外置盘断开时报告未完成。设置页“本地存档”下新增附加存档卡片，使用 shadcn Card/Select/Collapsible/Progress/Alert，显示统计、待归档、连接状态、操作按钮和最近记录；双语键 1422 条。
- 验证：前端 68 文件 474 项、Rust 库 451 项（5 项忽略，其中 4 项既有、1 项需临时真实副本）、生产/页面预览构建、桌面脚本 37 项、UI 铁律、i18n、Prettier、rustfmt 与 diff 检查通过。
- 原生开发预览实际核对设置页三项统计与附加存档卡片、保留天数 Select、目录选择器、空临时目录配置后的“已连接”状态、5,499 封待归档统计、立即归档确认框及取消。将临时目录移走后显示“未连接”与连接原磁盘提示，相关操作按钮禁用；移回后恢复连接。本次未执行真实归档或取回，临时配置、标识与目录已移入废纸篓。
- 真实副本验收：本机开发数据复制 5,499 封 / 464 MB，原目录未改；归档 5,499、取回 5,499，本地文件与完整保存哈希一致；快速校验 5,499/5,499；深度校验 5,497/5,499，2 封仍是数据库既有的 HTML Base64 异常（邮件主题已脱敏）；断盘旧邮件报错、恢复后读取、规范目录和取回完成。debug 深度校验整轮 565.23 秒，不是性能基准。
- 未验证：原生界面用有数据副本跑实际归档进度/取消/取回/规范目录、63,914 封 / 13.7 GB 规模、Windows 实机、热插拔、磁盘满、强制退出多阶段恢复。已有外置原件时更改目录只接受原存档或标识匹配目录，换新空盘需先取回本地。

该开发阶段的下一步：用有数据的临时副本在原生界面跑实际归档进度、取消、取回、规范目录与旧邮件打开提示；在可用的 6.4 万封副本上补做规模验收。性能与附加存档补丁只提交到本地，均未推送、未发版、未替换 `/Applications/雁信.app`。详见 [附加存档工作点](working/features/ARCHIVE_TIER_WORKING.md) 与 [存档双级校验工作点](working/features/ARCHIVE_VERIFICATION_WORKING.md)。

## 前一阶段：0.1.37 发布准备（2026-11-04，未发布）

该发布已产生绑定 `46b1928` 的标签与草稿，云端 Checks、Windows validation 和 Release desktop 均成功；因后续性能及附加存档改动改用新版本 0.1.38，0.1.37 不正式发布。当前入口以上方检查点为准。

用户已授权提交并正式发布，本地安装更新由用户自行完成。本版汇总未知翻译片段防护、横排链接/页尾整组排版、普通 HTML 空白与按钮高度修复、连续图片白缝修复；两处既有图片诊断改动一并进入发行源码。真实模型邮件与两封排版邮件已通过开发预览复验。完整本地门槛已通过：前端 66 文件 382 项与 App 85 项、Rust 435 项（4 项既有忽略）、凭据迁移示例 16 项（2 项既有忽略）、桌面脚本 37 项、IMAP 39 项，生产/页面预览构建、UI、1367 条双语键、格式、发布版本与 diff 检查均通过。前端全量任务与 Rust 编译并行时曾有一项 5 秒交互用例超时；未改期限或断言，停止争用后该用例单独及完整 `test:ci` 重跑均通过。五处版本更新为 0.1.37，公开 latest 仍为 0.1.36；下一步提交固定源码并推送 `main` 与 `v0.1.37`，三平台云端构建和资源审计按发布流程继续。入口见 [0.1.37 发布工作点](working/releases/RELEASE_0_1_37_WORKING.md) 与 [翻译工作点](working/features/TRANSLATION_WORKING.md)。

用户追加两类通用修复：纯图片拼接邮件出现白缝；双语按钮因高度和中文前导空白变形。已从正式应用导出两封只读临时副本，原件不改。图片邮件是同一零字号段落中的连续切片，但内层 span 带 18px 字号，默认行框产生约 8.3px 基线空隙。`safeMailHtml` 仅标识无文字、至少两图、无 BR/嵌套块的紧密媒体组，清除内联文字行框并将图按底边对齐，保留作者 margin/padding/BR 和混合正文图标。按钮原 HTML 的文本含多行源码缩进；旧译文统一 pre-wrap 将其变成可见空行和缩进。`mail-translation.ts` 让普通 HTML 译文遵循正常空白折叠，PRE/显式换行仍保留；按钮译文单独采用正常空白、1.35 行高、零缩进与内边距，克隆内联字形不继承原按钮的大行高，不改原按钮底色/宽度/内边距/链接，隐藏可完整恢复。

生产模块虚构样例 600px/320px 对比：图片基线空隙约 8.3px→0；含源码缩进的按钮 174px→90px，译文单行约 22px，无横向溢出；隐藏后 DOM 精确恢复。本轮四个相关测试文件 48/48 通过。正式实例已正常退出，稳定开发启动器 Running 后确认开发 PID 23233 为 Tauri CLI 22991 直接子进程，再开始原生复验。真实图片邮件原报告的 Codelabs/Profiler/最佳实践区域连续显示，无原白缝；真实促销邮件按钮中文单行居中、无源码缩进，双语按钮紧凑，隐藏后恢复原始单语高度，再次显示仍正常。开发预览保留该按钮双语画面，临时原件/HTML 副本及浏览器夹具已清理。该阶段当时未提交/推送/发版，用户随后授权将本轮和保留改动一并纳入 0.1.37；正式安装包未替换，Windows/Intel 实机未验证。当前入口以上方检查点为准，见 [翻译工作点](working/features/TRANSLATION_WORKING.md)。

## 前一阶段：横排链接翻译通用排版修复已通过原生复验（2026-11-04）

用户要求翻译后仍保留原文中同类横排链接/页尾的结构，明确禁止按 Website、Docs 等字段特判。临时导出同封邮件检查 HTML：普通链接及多层 span 重复设置与周围相同的背景色；旧 `decorated` 把任何背景、单边下划线或 inline-block 都当作按钮，将整行拆成多个独立译文。`mail-translation.ts` 现按通用盒子样式判断：同底色背景、单边下划线和仅内联布局不算按钮；只有独立背景加盒子布局/内边距、多边框或显式 button role 保留按钮分段。普通链接随原段落整组复制内联结构，原文一组、译文一组，宽度不足自然折行，不按发件人、域名或文案判断。

新增虚构词汇与两种背景/三种内联布局的回归，旧实现实际得到 4 个独立译文而失败，修后 26 项翻译/组件测试通过。`npm run build`（含 UI/i18n/TS）、`npm run format:check` 与 diff 检查通过。ego-browser 900px/320px 夹具核对原文/译文链接各自同排、无横向溢出、真实按钮译文仍在按钮内，隐藏后完整 DOM 恢复。原生同封邮件模型仍偶发未知 ID，已遇到两次拒绝，未放宽校验、不自动重试；11:48 手动再次发起后真实模型 30/30、1199 字、2.8 秒成功；预览刷新后读取缓存，原生截图确认导航链接原文/译文各自横排，版权与退订也各自整行，隐藏后恢复原样。开发预览保留该邮件页尾双语供核对，诊断临时文件已清理。前一模板修复只能降低发生概率，不能称彻底解决模型格式异常。保留前阶段 Rust 与图片 WIP，未提交/推送/发版，正式包未替换。入口见 [翻译工作点](working/features/TRANSLATION_WORKING.md)。

## 前一阶段：翻译额外片段修复已通过自动验证与原生同封复验（2026-11-04）

`main` / `be4b549` 基线；保留 `src/lib/mail-images.ts` 与测试两处既有 WIP，不纳入本轮修改。用户报告 Soniox 邮件“模型返回了未知文字片段标识”。本机日志 11:00–11:01 三次均为 30 片段/1199 字失败；历史日志未存响应，不能倒推三次的具体额外编号。将用户当前选中邮件通过原生导出为临时只读诊断副本，用生产净化/分段代码复现完全一致的 30 片段/1199 字；旧请求真实 DeepSeek 两次中一次成功，一次返回 31 条（完整原 30 条外新增 `p10_t4`），确认模型编造额外 ID，而非正文读取/网络故障。请求与响应仅在本地诊断内处理，不写入仓库/日志，密钥不输出或落入临时文件。

`translation.rs` 为每批生成精确完整的 JSON 返回模板及条目数，只允许填充 text；明确输入是已分好的排版片段，不得按语句/标点新增、拆分或重编号。模板只含已验证 ID，正文仍在不可信 user message；未知/重复/遗漏/空段等严格校验与不自动重试保持。缓存协议升级 v4，避免沿用旧提示的缓存结果。新增后续批次/长段起点/正文注入隔离/缓存版本和 30→31 额外片段的真实回环回归，确认失败不写缓存、不自动重试、任务释放和活动脱敏。

本轮 Rust 翻译 18/18、前端翻译相关 33/33、`npm run build`（含 UI/i18n 1367 键/TypeScript）通过，只有既有分包/体积提示。`npm run format:check`、Rust fmt 与 `git diff --check` 通过；原生开发应用已完成稳定签名构建，PID 16631 为 Tauri CLI 16364 直接子进程，同封邮件 11:16 的真实模型请求完成 30 片段/1199 字、2.7 秒；原生画面核对首段、列表、链接及页尾均显示双语且无错误。隐藏恢复原文、再次显示成功，11:17 活动确认命中本地缓存、0.0 秒。开发预览保留该邮件译文供用户核对，正式安装包未替换。临时邮件/HTML/分段/诊断脚本已清理；未运行全量发布门槛，未提交/推送/发版或替换安装包。模型仍可能违反模板，严格校验继续阻止错配，不能宣称消除所有服务端格式错误。下一入口为用户核对当前开发预览，后续提交/发布按实际指令和完整门槛继续，见 [翻译工作点](working/features/TRANSLATION_WORKING.md)。

## 上一正式发布：0.1.36 已正式发布，官网、Homebrew 与本机正式版更新完成（2026-11-03）

0.1.36 Alpha 于 2026-11-03 11:00:02（Asia/Shanghai）公开为 [latest](https://github.com/ansermail/anser/releases/tag/v0.1.36)。固定源码 `68b509ad4d5894c97827baf542914412aad11882`，唯一注释标签 `v0.1.36`；悬停提示修复提交 `8abb6d7`。原工作区两处图片处理 WIP 保留且未进入发行源码。

本地干净源码前端 463、Rust 433/4 既有忽略、迁移示例 16/2 既有忽略、桌面 37、IMAP 39，以及生产/Pages/UI/i18n/格式/版本检查均通过。[Release desktop 41566370328](https://github.com/ansermail/anser/actions/runs/41566370328)、[Checks 41566362477](https://github.com/ansermail/anser/actions/runs/41566362477)、[Windows validation 41566362451](https://github.com/ansermail/anser/actions/runs/41566362451) 全成功；Windows 原生库 432/2 既有忽略、前端 463 通过，正式安装与启动冒烟成功。九资源大小/摘要、三个更新签名、双架构固定签名/DR、元数据/许可/DMG 一致性、匿名公开下载及标准 latest/说明原文均核验通过。[Pages 41566362433](https://github.com/ansermail/anser/actions/runs/41566362433) 最终成功且线上为 0.1.36；[Homebrew 41569507114](https://github.com/ansermail/anser/actions/runs/41569507114) style/audit/fetch 通过，`f961c70` 仅更新配方且双 DMG 摘要一致。

用户随后要求恢复本机正式版：已退出开发预览及启动器，从 `/Applications/雁信.app` 的 0.1.35 更新中心完成 0.1.36 下载/签名校验、安装。更新后进程一度无可见窗口，停止该实例并重新启动正式 App 后主窗口恢复，原账号配置与 5499 封存档可见，“关于”显示正式 0.1.36，更新中心再次检查返回“当前没有可用更新”。已核对安装 App 固定签名及发行二进制；自动重启显示存在一次异常，不能称升级全程无问题。下一入口为按需复验该窗口恢复行为、真实收发/通知、Windows 与 Intel 实机及其他升级路径；不再运行开发预览。详见 [0.1.36 发布工作点](working/releases/RELEASE_0_1_36_WORKING.md)。

### 发布前修复与开发预览证据（2026-11-03，历史）

`main` / `8a63c49` 基线；保留 `src/lib/mail-images.ts` 与测试的两处既有未提交改动。用户报告雁信在后台时，其他应用的鼠标位置持续出现“雁信 · 0 封未读 · 点击打开”。已核对本机 `/Applications/雁信.app` 为 0.1.35，原生辅助功能树直接观察到后台雁信的独立“帮助标记”窗口，其截图内容与用户报告完全一致。源码 `lib.rs` 每 5 秒无条件设置标题和 tooltip；本机锁定的 tray-icon 0.25.1 将其交给 `NSStatusBarButton.setToolTip` 并刷新原生视图尺寸。确定提示来源；具体 AppKit 残留触发链尚未独立复现，不能仅凭定时调用断言系统内部根因。

已修复：macOS 创建和语言切换均不设置原生 tooltip；移除循环中的动态中文 tooltip，Windows 保留本地化静态提示；菜单栏标题只在未读数变化时更新（写入失败下轮重试），Dock 保持原定时刷新。菜单项、点击恢复和收取逻辑不变。同步 AGENTS 与 USAGE。`cargo test --manifest-path src-tauri/Cargo.toml --lib interface_language -- --nocapture` 1/1 通过；`cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` 与 `npm run build`（含 UI/i18n 1367 键、TypeScript、Vite）通过，只有既有分包/体积警告。`npm run format:check` 与 `git diff --check` 通过。稳定启动器 `npm run desktop` 原生编译通过，已确认开发 App 为 Tauri CLI 直接子进程，并通过固定项目签名及精确 designated requirement 核验。旧正式实例正常退出；修复版读取既有账号与存档，关闭主窗后继续后台运行，切到访达并跨至少 15 秒（三个刷新周期）观察，未见原提示残留。CUA 访问 SystemUIServer 超时，未完成菜单栏图标实际点击恢复验收；不能把 CUA 重新打开窗口算作图标点击通过。该阶段保留修复版开发预览后台运行，未发送邮件、修改账号或删除存档；当时原安装包未替换。该开发验证阶段尚未提交、云端构建或发布，Windows 实机未验证。用户随后已授权发布，当前流程以上方检查点为准；菜单栏点击、未读数变化与语言切换仍列为实机验收边界；当时重新打开 `/Applications/雁信.app` 仍为未修复的 0.1.35；本机随后升级至 0.1.36，以上方当前检查点为准。

### 前一正式发布：0.1.35，官网与 Homebrew 同步完成（2026-10-28）

用户确认 Windows 发送、打印实测通过，代理完成 Windows 11 窗口、空白写信、草稿重开、系统通知横幅和外部长 EML 检查；未重复发送邮件，保留虚构测试草稿。最终源码 `bd4d062faaa46c20b5f15ad997af00bbfd981011` 已发布为 [0.1.35 latest](https://github.com/ansermail/anser/releases/tag/v0.1.35)。[Release desktop 40650749349](https://github.com/ansermail/anser/actions/runs/40650749349) 与 [Windows validation 40650747611](https://github.com/ansermail/anser/actions/runs/40650747611) 全部成功；Mac/Windows 前端各 463、桌面脚本 37、IMAP 39 通过，Mac Rust 433/4 忽略、Windows Rust 432/2 忽略；未修改既有测试时限或断言。[main Checks 40654140111](https://github.com/ansermail/anser/actions/runs/40654140111) 同一源码的全量门槛也已成功。

九项资源的大小/散列、三个更新签名、Mac 双架构固定代码签名/DR、包内标识/架构/语言/许可和 DMG/更新归档一致性通过；九资源匿名公开下载与标准 latest 清单、源码/Release/清单说明原文一致性通过。[Pages 40654140088](https://github.com/ansermail/anser/actions/runs/40654140088) 已成功，线上核对 Windows/macOS 默认选择、手动切换、双语与英文 390px 下载区；本地双语/双平台 390px 无溢出。[Homebrew 40654170192](https://github.com/ansermail/anser/actions/runs/40654170192) 已通过 style/audit/fetch，配方提交 `547e78a` 的双 DMG 哈希与正式资源一致。完整证据和下一入口见 [Windows 发布工作点](working/releases/WINDOWS_RELEASE_WORKING.md)。Windows 10 实机、主动 IDLE 新到达、绑定邮件通知冷启动、跨版本升级及 Mac Intel 实机仍未验证；本机 Mac 应用未替换，两处既有图片诊断 WIP 保留。

### 前一检查点：0.1.35 早期草稿与 Mac 验证（历史）

按用户要求仅保存草稿。[0.1.35 草稿](https://github.com/ansermail/anser/releases/tag/untagged-5a07cfca4e948c873840) target `cb8b832`、九资源齐全，draft=true / 未发布；[Release desktop 40522234419](https://github.com/ansermail/anser/actions/runs/40522234419) 同提交重跑一次后 check、Mac 双架构、Windows 安装冒烟与草稿全部成功。公开 latest 仍为 0.1.34，未合并 main、未更新 Homebrew。九资源大小/散列、三个更新签名、Mac 双架构固定身份/DR/许可/DMG 一致性已核验。

Mac 页顶额外留白/字号缩小及外部长邮件截断已修复。四组合原生 PDF 自动回归全部通过；候选 App 系统面板 A4/竖排/100%/7 页实际确认，保存 PDF 后 60 段按序各一次、末尾/附件完整，文字顶 50.24pt（16mm 边距加字体内留白），首末页目视通过。原账号/存档、快捷键、空白写信、EML/CID/外链已实测；真实纸张打印与 Intel 实机未验证。本机正式 0.1.34 未替换，既有图片诊断 WIP 保留。

Windows 安装器已放入 `~/Downloads/Anser-0.1.35-draft/`，真实账号收发/IDLE、通知冷启动、打印、升级由用户在 Windows 验收。下一步入口为 [Windows 检查清单](WINDOWS.md)；完整源码、CI、资源及验收证据见 [0.1.35 草稿工作点](working/releases/RELEASE_0_1_35_DRAFT_WORKING.md)。继续保持草稿，正式发布等待后续指令。

### Windows 局域网实机验收（2026-10-28，临时验证包待构建）

用户已完成远程登录，代理通过微软 Windows App 进入其 Windows 11 专业版真实桌面；已实见雁信主窗口。用户指出默认 File/Edit/Window/Help 菜单、双击启动带终端、最小化/托盘行为问题。源码确认：默认菜单无平台门控、入口缺少发布版 Windows GUI 子系统声明；主窗口最小化也未隐藏。托盘图标实际已在 Windows 折叠区域找到，不能误记为托盘未创建。

已实现 Windows 发布 GUI 子系统、仅 Mac 设置默认原生菜单、Windows 主窗口最小化隐藏至托盘；用户随后指定 DBX 风格融合式顶栏，已新增共享 shadcn 窗口按钮、关闭 Windows 原生 decorations、去掉重复标题栏图标/应用名，并同步主/外部窗口权限与双语。`8c662ab` 的 Windows frontend 成功，native 的 Rust 432 passed / 2 ignored、IMAP 39 passed、NSIS 编译均通过，失败只在安装后通知区域自动化找不到托盘按钮；该流程已拆分安装器与冒烟报告上传，使安装包可在检查失败时仍供真实 Windows 验证。用户最新顺序为先构建临时验证包、推送 Windows 实测，最后统一处理草稿。三平台草稿构建 40628599647 因 Windows 冒烟失败，草稿步骤跳过；原 0.1.35 草稿保持 draft=true。下一步：推送流程调整，运行新 Windows 验证构建，下载并核对安装器 SHA-256，在当前 RDP 会话复验窗口外壳与托盘。未正式发布，连接地址/用户名/凭据不进入公共仓库。

### 以下为 2026-10-27 开发阶段历史记录

### Mac 原生打印复验发现（2026-10-27 22:30，修复中）

干净 0.1.35 候选包的 Mac 全量 Rust 433/4 忽略、迁移示例 16/2 忽略、前端 447、桌面脚本 37、生产构建及固定签名/DR 通过。原三个账号及 5,499 封完整存档可读，Cmd+K/Cmd+N、空白写信关闭不新增草稿、Finder 冷启动打开虚构 EML、CID 图片和正文外链实际打开系统浏览器通过。实际 A4/100% 打印面板却只显示 60 段长邮件的第一页；用户同时指出页顶留白过大。当前先定位并修复原生分页与上边距，未宣称打印验收通过；已取消旧草稿构建 40517803029，修后重新构建草稿。未发出真实邮件，未替换 `/Applications/雁信.app`。

### 打印修复已通过原生自动回归（2026-10-27）

已修复外层固定高度/隐藏溢出导致的外部邮件打印截断；Mac 初始 NSPrintInfo 页边距与 CSS 同为 16mm，WebKit 用计算值替换而非相加，消除额外缩放和页顶留白。生产 printableMail + 构建 CSS + 实际 WKWebView 的四组合 PDF 回归均完整输出 60 段/5 页 A4，首行左 45.35pt、文字顶 50.24pt；首末页目视核验通过。下一步为干净候选 App 系统面板复验、新源码三平台草稿构建及资源审计；仍不发布。

### Windows 开发阶段检查点

用户要求增加 Windows 客户端。分支 `codex/windows-support` 基于 `05f40f1`，保留两处既有图片诊断 WIP；首阶段为 Windows 10/11 x64、WebView2、每用户 NSIS 安装。已实现凭据后端与文件落盘、原生窗口/Ctrl 提示、HTTPS 正文资源/CSP、通知协议及三平台发布资源。macOS 本地前端 447、Rust 全目标库 432/4 忽略与迁移示例 16/2 忽略、桌面脚本 37、生产与 Pages 隔离构建通过；浏览器模拟 Win32 的界面与 Ctrl 入口通过。Windows checkout LF 已修复，按两次实测为重渲染用例单独定界；`f5123b5` 的 Windows validation 40510640832 前端 447/447、脚本 37/37 成功，Windows 库与测试已编译，整轮在迁移示例遗漏模块 E0433 失败。`d61e1df` 已补齐迁移示例、可移植参数测试和安装/附件边界，该轮 Windows validation 后续已完整成功；当前 0.1.35 草稿构建与资源审计也已完成，见顶部。真实 Windows 账号收发、通知、打印及升级未验证；公开 0.1.34 与本机已安装 Mac 应用保持不变。入口见 [Windows 工作点](working/features/WINDOWS_SUPPORT_WORKING.md) 和 [Windows 说明](WINDOWS.md)。

## 上一正式发布：0.1.34 已发布并完成清理（2026-10-27）

用户要求原格式/A4 打印、恢复本机原正式版并清理预览、提交发版。固定源码 `c1e827e0b908c73307cb23e106c4a4368a7a40b2` 与新标签 `v0.1.34` 已推送，2026-10-27 16:35:01（Asia/Shanghai）正式发布为 latest。[Checks 40472389821](https://github.com/ansermail/anser/actions/runs/40472389821)、[Pages 40472389775](https://github.com/ansermail/anser/actions/runs/40472389775) 和 [Release macOS 40472397842](https://github.com/ansermail/anser/actions/runs/40472397842) 全部成功。本地前端 445、Rust 429/4 既有忽略、桌面 36、IMAP 39，UI/i18n/生产/Pages/格式/版本检查通过；七资源、更新签名、两架构固定签名/DR/包元信息/许可、DMG 一致性和匿名公开下载/标准 latest 均通过。

本机仍运行原 `/Applications/雁信.app` 0.1.33，原三个账号、5,499 封完整存档与 5,939 个对话正常；开发启动器停止，14 个开发/审计 App、30 个打印测试文件及 3 个生成目录移入废纸篓，LaunchServices 只保留正式应用。两处开工前图片诊断 WIP 逐字节恢复，未混入发布。[Homebrew 40474521258](https://github.com/ansermail/anser/actions/runs/40474521258) 已完成 style/audit/fetch 并生成配方提交 `866ab92`，重复运行 [40474833538](https://github.com/ansermail/anser/actions/runs/40474833538) 确认幂等。最后下载和审计临时目录已一并移入废纸篓，清单共 49 项。后续入口为用户按需使用公开新版；未安装 0.1.34，真实纸张打印、原生长正文分页、原位升级与 Intel 实机仍未验证。完整证据见 [0.1.34 发布工作点](working/releases/RELEASE_0_1_34_WORKING.md)。

## 原格式与 A4 打印（2026-10-27，本地开发完成）

用户要求打印保留邮件原始排版，随后明确正常比例、一般使用 A4。已核对主目录 `main` / `origin=git@github.com:ansermail/anser.git`，基线 `c6985a2`，保留既有 `src/lib/mail-images.ts` 与测试的未提交工作。根因为旧 `mail-print.ts` 丢弃净化文档 head、style/link 与 html/body 属性，正文进入应用主文档后又受到全局 CSS reset 影响。现以完整净化文档和 Shadow DOM 隔离排版，保留 CSS、品牌色、原字号与留白；资源有界等待，私有字体注册不污染应用。新增桌面 `print_mail`：macOS 独立 NSPrintInfo 使用 A4 纵向、100%、不居中，CSS 设置 16mm 页边距，长正文分页，不修改共享打印偏好。

验证分层：打印/净化/外部窗口专项 29/29（打印 9 项），Rust 429 通过/4 项既有条件忽略，桌面脚本 36 项；UI/i18n（1,348 条）/TypeScript/生产构建、Pages 隔离构建、前端/Rust 格式与 diff 检查通过。macOS 原生参数探针确认独立 A4、100%、不居中、分页及共享参数不变；稳定签名开发包的中文系统面板实测显示 A4 210×297毫米、竖排及 100%，同一 BigME 邮件保留蓝色标题/色条/段落结构，系统“保存为 PDF”输出 595×842pt A4、16mm 左边距与正常字号。Chromium 最终 A4 PDF 的 100 个编号段落按序各一次，首尾完整，5 页无空白页。开发阶段未执行纸张实打、原生长正文分页、正式包安装/升级与 Intel 实机；后续 0.1.34 云端构建与发布结果见顶部记录。后续发布结果见顶部 0.1.34 记录；开发预览已按用户要求清理，不沿用开发包结果作为正式包安装验收。详细记录见 `docs/working/features/MAIL_PRINT_FORMAT_WORKING.md`。

## 官网与宣传片重做（2026-10-24，已上线）

基于本地最新 origin/main / 38fe9b7，在桌面 mail_video/source 的 codex/website-video 独立工作树重做 Pages。原主目录文档 WIP 保留。根目录改为官网，/demo/ 保留共享 App 和原生桥隔离，互相提供导航。官网复用 shadcn Button/Tabs/Dialog，增加独立双语文案、双架构下载、Retina 测试数据截图与新版宣传片。素材由 0.1.27 共享 App 在无邮箱后端的独立原生 WebKit 展示窗口中采集，不作为正式安装包或真实收发验收。图标直接来自应用资源；新配音为中文神经语音，配乐为原创脚本生成。

已通过最终 Pages 构建/隔离/双入口/双语键/Retina 素材检查、桌面生产构建、格式及 diff 检查、主题与演示隐私专项 3 项；官网四功能切换、中英文切换、390px 中英文无横向溢出、演示往返导航、80.149 秒视频实际 readyState=4 播放及关闭后焦点恢复均实测通过。视频 3840×2160/1920×1080、30fps、H.264/AAC，最终响度 -16.0 LUFS、真峰值 -1.5dBFS；完整解码无错误，抽帧检查通过。桌面构建不包含网站媒体。官网实现提交 `a8d3ae25876ea2ef691cc4d6805ed9bad0462593` 已推送 main；[Pages 40066887631](https://github.com/ansermail/anser/actions/runs/40066887631) 与 [Checks 40066887628](https://github.com/ansermail/anser/actions/runs/40066887628) 均成功。公开 [官网](https://ansermail.github.io/anser/) → [演示](https://ansermail.github.io/anser/demo/) → 返回官网往返验证通过，线上视频实际时长 80.149 秒、readyState=4、无媒体错误，关闭弹窗后焦点恢复。该节点仅交付官网与宣传片，没有新发桌面包。下一入口：docs/working/features/WEBSITE_FILM_WORKING.md。

## 本机维护记录：EML 打开方式旧版本清理（2026-10-23）

用户授权删除多余雁信，仅保留最新本机安装版。当前 `/Applications/雁信.app` 实际为 0.1.25；本轮未执行 0.1.26 安装升级，不变更上方/下方云端发布结论。将 `yanxin-local-backups` 下六个旧应用备份（0.1.14/0.1.15/0.1.16，含 original-from-Applications）和主工作区 `target/release/bundle/macos` 下两个旧应用产物（0.1.23 雁信、0.1.0 Mail Desktop）移至用户废纸篓，并注销上述副本、已消失的测试/DMG 路径及开发预览的 LaunchServices 记录。核对八个原路径均不存在、废纸篓八个应用包完整保留，`lsregister -dump` 中 `dev.maildesk.desktop` 仅剩 `/Applications/雁信.app`。恢复映射见 `/Users/zhangxiaojun/.Trash/Anser-old-apps-20261023-202105/cleanup-report.json`。

正在运行的开发预览文件保留；其他开发进程重启该预览时可能再次注册 EML，本轮观察到一次并已再次注销。未修改默认打开应用、账号、邮件存档、钥匙串、业务源码或签名；未执行应用构建/自动测试/云端发布，未实际重开 Finder 菜单验收。后续如重复出现，先核对是否为开发预览重新注册，不清空全局 LaunchServices 数据库。

## 当前未完成事项总览（2026-10-24 核对）

**2026-10-27 当前入口：0.1.33 已正式发布**。用户报告三件事并要求列表右键菜单补齐操作：（1）部分邮件正文下半部分反复上下跳动——正文框初始 64px，测量时先出现内部竖向滚动条占掉约 15px 宽度，文字按窄宽度多折一行；拉高后滚动条消失又折回，窗口宽度接近换行临界点时两套排版来回切换。已改为测量期间禁止正文框内部竖向滚动条，横向仍可滚动并补偿高度。（2）右上角切换明暗主题后正文不跟随变色、需重开邮件——`.dark` 类原先在 App 普通 effect 中应用，正文 layout effect 更早读取 `--background` 拿到旧值。新增 `applyThemeClass()` 在主题变更与正文读取前同步应用根类。（3）正文图片加载失败时增加控制台诊断，地址/`srcset`/替代文字全部 URL 编码，每张图只打印一次。列表右键菜单扩展为标记已读/未读、星标/取消星标、完整保存、导出原始邮件、打印、归入本地文件夹、移到废纸篓或恢复、回复、全部回复、转发，按状态显示文案与快捷键。本地门槛：前端 64 文件 439/439、Rust 429 通过/4 既有忽略、桌面脚本 36/36、IMAP 39/39、UI、1,348 条双语键、生产构建、Pages 构建、Prettier、rustfmt、`release:check` 与 diff 检查通过。真实邮件 HTML 在 WebKit 中逐宽度复现（700px 修复前首帧 683px 后变 700px，修复后各宽度稳定），开发预览连续抓帧 14 张无重排、主题双向切换即时生效、右键菜单与星标切换实测通过。0.1.32 的标签在检查阶段因两条 205 封跨页导航用例超过 15 秒上限（断言全部通过）而未产出任何资源，按不移动旧标签的约定改用 0.1.33 交付，并把这两条用例单独定为 30 秒。0.1.33 已发布为 latest：固定源码 `4ae06793364525d548df96c3971ca9f29be02308`，[Checks 40349698910](https://github.com/ansermail/anser/actions/runs/40349698910)、[Pages 40349698920](https://github.com/ansermail/anser/actions/runs/40349698920) 与 [Release macOS 40349710839](https://github.com/ansermail/anser/actions/runs/40349710839) 成功；七资源、更新签名、固定签名/DR、包内元信息、DMG 一致性、匿名下载与标准 latest 端点通过；Homebrew 生成配方提交 `d7afe95` 且重复运行幂等；正式 DMG 已替换本机应用，启动无钥匙串弹窗、三个账号完成 IMAP IDLE 连接。应用内原位升级与 Intel 实机仍未验收。入口见 [0.1.33 发布工作点](working/releases/RELEASE_0_1_33_WORKING.md)。

**2026-10-26 前一正式版：0.1.31 已正式发布**。本版把邮箱密码、OAuth 令牌、代理密码与模型 API Key 改为 AES-256-GCM 加密的本地凭据库 `credentials.vault`，32 字节密钥只存登录钥匙串并由 `/usr/bin/security` 创建读取，应用重新构建、升级或重启后不再反复要求输入登录钥匙串密码；旧凭据首次启动迁移一次，读取失败不阻塞启动。固定源码 `96528aebae343116dfb4794dff1ce2f888f3fb2f`，16:45:34（Asia/Shanghai）发布为 latest；[Checks 40283009916](https://github.com/ansermail/anser/actions/runs/40283009916)、[Pages 40283009865](https://github.com/ansermail/anser/actions/runs/40283009865) 与 [Release macOS 40283017684](https://github.com/ansermail/anser/actions/runs/40283017684) 成功（Release 首轮因大列表两条 205 封跨页导航用例在较慢 runner 上 17.1s/16.3s 超时，核对断言与同提交 Checks 的 13.3s/12.9s 通过记录后重跑失败作业）。七资源、更新签名、固定签名/DR、包内元信息、DMG 与更新归档一致性通过；匿名 REST 接口下载逐项校验通过，本机直连 github.com 超时导致标准 latest 端点未完成逐字节复核。Homebrew [40294505784](https://github.com/ansermail/anser/actions/runs/40294505784) 生成配方提交 `c28a444`，重复运行 [40295031165](https://github.com/ansermail/anser/actions/runs/40295031165) 返回已是最新。正式 0.1.31 DMG 已替换本机应用，启动与重启均无钥匙串弹窗，两账号从凭据库完成 IMAP IDLE 连接与收取。应用内原位升级与 Intel 实机仍未验收。详情见 [0.1.31 发布工作点](working/releases/RELEASE_0_1_31_WORKING.md)。

**又一正式版：0.1.30（2026-10-25）**。本版修复 0.1.29 安装实测发现的仅在线旧索引跳过邮件头重读问题：在线索引若 `headerMetadataKnown` 为假，同步会重新读取并持久化 `Sender`、抄送和优先级；启动迁移把无本地原件的旧记录标为未知，解析版本升至 7。阅读页、对话、外部邮件窗口和打印页的姓名、地址、代发行完整换行，存在 `Sender` 时不隐藏。固定源码 `4c79b891d3827daf2023e0a31ccb2f97e70845de`，注释标签 `v0.1.30` 指向同一提交；11:29:54（Asia/Shanghai）公开为 latest。[Checks 40157210690](https://github.com/ansermail/anser/actions/runs/40157210690)、[Pages 40157210657](https://github.com/ansermail/anser/actions/runs/40157210657) 和 [Release macOS 40157276511](https://github.com/ansermail/anser/actions/runs/40157276511) 全部成功。前端 434、Rust 424（3 既有忽略）、脚本 36、IMAP 39 全量门槛通过；两架构七资源、更新签名、固定签名/DR、包内元信息、DMG/更新应用一致性及匿名标准更新端点通过。Homebrew [40158423490](https://github.com/ansermail/anser/actions/runs/40158423490) 成功，配方提交 `cbd7774`；重复运行 [40158762056](https://github.com/ansermail/anser/actions/runs/40158762056) 验证幂等。正式 0.1.30 DMG 已替换本机应用；真实邮件来源重抓后，阅读页完整地址与“由 xxx 代发”已实际核对通过；应用内原位升级、系统剪贴板与 Intel 实机仍未验收。详情以 [0.1.30 发布工作点](working/releases/RELEASE_0_1_30_WORKING.md) 为准。

**前一发布入口：0.1.28 已正式发布（2026-10-24）**。0.1.28 将 `codex/eml-filechanged` 已完成改动合入含官网的最新主线，固定源码 `dd2fe9be5357942a82794f2acc543d901f075d1c`，注释标签 `v0.1.28` 指向同一提交；14:14:49（Asia/Shanghai）公开为 latest。[Checks 40068379904](https://github.com/ansermail/anser/actions/runs/40068379904)、[Pages 40068379953](https://github.com/ansermail/anser/actions/runs/40068379953) 和 [Release macOS 40068386396](https://github.com/ansermail/anser/actions/runs/40068386396) 全部成功。前端 432、Rust 422（3 既有忽略）、脚本 36、IMAP 39 全量门槛通过；两架构七资源、更新签名、固定签名/DR、包内元信息、DMG/更新应用一致性及匿名标准更新端点通过。Homebrew [40069438215](https://github.com/ansermail/anser/actions/runs/40069438215) 成功，配方提交 `78bf04c`。原开发工作区逐文件内容未改，主工作区既有文档 WIP 保留。正式安装/原位升级/系统剪贴板/Intel 实机仍未验收。详情以 [0.1.28 发布工作点](working/releases/RELEASE_0_1_28_WORKING.md) 为准。

**2026-10-24 修复：外部邮件随机提示 `fileChanged`（代码完成，未发布）**。用户报告从 Finder/打开方式打开已有邮件时偶发“无法打开邮件文件：fileChanged”，再次点击又可能正常。核查确认不是文件内容变化：`eml_input::fingerprint` 把 ctime 纳入内容指纹，而 macOS LaunchServices 每次打开文档会写入 `com.apple.lastuseddate#PS` 扩展属性；实测该写入只改变 ctime（约 110–235 ms 内发生），大小、mtime 与字节均不变，读取期间只要跨过这次写入即被误判。修复为指纹只使用设备、inode、大小与 mtime（含纳秒），保留同大小真实改写的拒绝；打开失败改用既有 `mailFileError` 本地化提示，不再暴露后端错误码。分支 `codex/eml-filechanged`（基线 `38fe9b7`）：新增 xattr 不改指纹、同大小改写仍返回 `fileChanged` 的 Rust 回归；Rust `eml` 相关 25 项、前端 EML 三文件 15 项、`check:ui`、`check:i18n`、生产构建、`cargo fmt`、Prettier 与 diff 检查通过。未在原生窗口反复双击复验，未提交、合并或发布。

**2026-10-24 调整：阅读页收件人信息分行（代码完成，未发布）**。用户要求存在抄送或密送时不能接在收件人后，应与收件人分行并对齐。主阅读页与外部邮件窗口共用 `MailRecipients`，按“收件人 / 抄送 / 密送”建立标签列与地址列网格；对话气泡使用同类紧凑网格。`Detail` 增加仅取自原始 `Bcc` 头的解析地址，缺失时不渲染空行，也不推断密送；回复/全部回复仍只使用既有 To/Cc 逻辑，不把 Bcc 带入新草稿。旧记录用已存收件人/抄送文本回退，解析头优先；展示格式只给含逗号、分号、引号或尖括号的姓名加引号，普通姓名不加。最终门槛：前端 **64 文件 429/429**、Rust **422 通过/3 既有忽略**、`check:ui`、`check:i18n`（1,338 键）、生产构建、Prettier、`cargo fmt` 与 diff 检查全部通过。浏览器开发预览以虚构邮件核对：1440×900 下收件人标签在 x=664、y=98，抄送标签在同一 x=664、y=118，两行地址同在 x=720，确认分行且标签/地址列对齐；1050×760 下两行仍对齐且无横向溢出，无密送时该行不渲染。该轮未启动原生开发包（同标识正式应用正在运行），不宣称原生窗口目视完成。未提交、合并或发布。

**2026-10-24 调整：联系人地址悬停与右键操作（代码完成，未发布）**。用户要求阅读页联系人地址在鼠标悬停时显示类似选择的高亮，并可右键写信、复制地址、添加联系人等。已新增共用 `ContactAddress`，将发件人及收件人/抄送/密送拆分到单个地址；可解析地址使用 shadcn `Button` + `ContextMenu`，无法解析的原文保留普通文本。菜单只提供实际支持的“写信、复制邮件地址、复制名字和邮件地址、添加联系人”，姓名复制项仅在有姓名时出现；主窗口写信使用当前启用账号，外部邮件窗口复用现有独立写信窗口，无可用账号时提示。添加联系人复用本地通讯录并在保存前按邮箱去重，重复操作不会重复写入；复制使用 Clipboard API，失败时回退到临时文本选区。支持 Shift+F10 或菜单键打开地址菜单。最终门槛：前端 **64 文件 432/432**、`tsc -b`、`check:ui`、`check:i18n`（1,346 键）、生产构建、Prettier 与 diff 检查全部通过。浏览器开发预览实测发件人和收件人地址悬停背景为 `--secondary`、圆角 4px，菜单四项正确；“写邮件”带入正确收件人，“添加联系人”显示“联系人已保存”且通讯录出现该地址。未启动同标识原生开发包，原生右键菜单与系统剪贴板写入尚未目视/系统级验收；未提交、合并或发布。

**2026-10-24 调整：通讯录卡片紧凑网格（代码完成，未发布）**。用户指出通讯录只有少量联系人却让单张卡片横跨整个内容区。仅调整 `src/index.css`：`.contact-list` 改为 `repeat(auto-fill, minmax(min(100%, 320px), 1fr))` 网格、间距 10px，空态跨满整行；`.contact-card` 内边距收至 10/12px、头像 32px、姓名 13px、邮箱 11px 单行省略；`outbox-list` 与发件记录保持原纵向布局。浏览器开发预览在 1440×900、内容区 1119px 下为 3 列，每列约 350px、卡片高 60px，窄宽度回落单列。已通过 `check:ui`、`tsc -b`、Prettier 与 diff 检查；原生应用包尚需重建后目视复验，未提交、合并或发布。

**2026-10-24 前一正式版：0.1.27 已正式发布**。独立工作树 `/Users/zhangxiaojun/.codex/worktrees/eml-import/mail` 的 `codex/eml-import` 已合入 `origin/main` 的 0.1.26 代码，五处版本已同步为 0.1.27，并接入六分类设置布局；“格式关联”位于应用偏好。多格式本地导入、原件保留与导出、后台任务、取消/中断、本地文件夹重命名和连同邮件永久删除已完成；外部邮件使用具备 macOS 原生窗口按钮的独立阅读窗口，复用普通邮件头、安全正文、附件、打印、回复/全部回复/转发，上一封/下一封展示但禁用。主题支持浅色、深色、跟随系统三态，图标分别用太阳、月亮、显示器表示当前模式，提示文字说明下一次点击结果；正文 iframe 同步明暗主题，深色中性底色复用应用实际 `--background` 并与邮件信息栏一致，保留作者品牌色、背景图和正文图片，打印保持白底。

0.1.27 Alpha 于 2026-10-24 10:36:00（Asia/Shanghai）正式发布为 latest，固定源码 `f176bfe4fab0a64380fc1b54ea94c9670e4277b6`，注释标签 `v0.1.27` 解引用为同一提交。[Release macOS 40053508877](https://github.com/ansermail/anser/actions/runs/40053508877)、[Checks 40053489470](https://github.com/ansermail/anser/actions/runs/40053489470) 与 [Preview Pages 40053489611](https://github.com/ansermail/anser/actions/runs/40053489611) 全部成功。最终本地门槛为前端 **63 文件 425/425**、Rust **421 通过/3 既有忽略**、桌面脚本 36/36、IMAP 39/39、UI/i18n **1,338 键**、类型、格式、生产构建、Pages 构建、发布资源与 diff 检查全部通过，敏感信息和真实邮件文件扫描无命中。七资源大小/SHA-256、双架构更新签名、固定代码签名及精确 DR、DMG/更新归档一致性、匿名公开下载及标准 latest 端点均通过；[Homebrew 40054843111](https://github.com/ansermail/anser/actions/runs/40054843111) 生成单文件配方提交 [4590879](https://github.com/ansermail/anser/commit/4590879646fbde33fa87db931263a311b49d2b81)，重复运行 [40054930237](https://github.com/ansermail/anser/actions/runs/40054930237) 验证幂等。Issue [#3](https://github.com/ansermail/anser/issues/3) 已回复并以 completed 关闭。正式安装默认双击/冷启动、应用内原位升级和 Intel 实机运行仍未验证；IMAP 服务器导入已由用户取消，最终范围为本地存档与本地分类管理。发布说明见 [v0.1.27](releases/v0.1.27.md)，证据入口见 [0.1.27 发布工作点](working/releases/RELEASE_0_1_27_WORKING.md)。

**特性分支入口：Issue #3 EML 本地导入（2026-10-23 开发，2026-10-24 随 0.1.27 发布）**。代码在独立工作树 `/Users/zhangxiaojun/.codex/worktrees/eml-import/mail` 的 `codex/eml-import`（基线 `2ee8613`），没有携带或改写本工作区 0.1.26 未提交业务代码。第一阶段本地导入、目标选择、后台任务、完整原件、hash 去重/补全、取消/重启中断、备份来源和双语界面完成；Rust 全量 409 通过/3 既有忽略、最终相关 Rust 13 项、前端相关 21 项及生产/Pages/格式/UI/i18n/桌面脚本/IMAP 检查通过。用户解锁后，原生实际多选/选择取消、两封虚构邮件新增与损坏隔离、已有分类重复导入、HTML/CID/附件另存、千份重复批次后台运行与 939/1000 取消、用户确认清除该任务、重启后阅读均通过；原件字节/日期/无远端来源核对通过。保留专用验收分类两封样本，当前 1420 原生预览来自特性工作树，旧主工作区启动器已停止，主工作区 WIP 保留。详细证据及最终检查见该工作树 `docs/EML_IMPORT_WORKING.md`；最终全量前端门槛已在发布提交前以 425/425 复跑通过。服务器上传已于 2026-10-24 取消，不保留为待办或后续阶段；功能已提交、合并并随 0.1.27 正式发布。

**前一发布入口：0.1.26 已正式发布（2026-10-23）**。0.1.26 Alpha 于 2026-10-23 17:44:15（Asia/Shanghai）正式发布为 latest，固定源码 `f48904ce35eb3c29cb56a9111c14ac0f6542bbef`，唯一注释标签 `v0.1.26` 与源码一致。[Release macOS 39921639505](https://github.com/ansermail/anser/actions/runs/39921639505)、[Checks 39921639584](https://github.com/ansermail/anser/actions/runs/39921639584)、[Preview Pages 39921639544](https://github.com/ansermail/anser/actions/runs/39921639544) 全成功；[0.1.26 正式版本](https://github.com/ansermail/anser/releases/tag/v0.1.26) 七资源、更新签名、固定代码签名及精确 DR、双架构 App/DMG/许可/语言/EML/OAuth 编译配置与匿名公开下载、标准 latest 端点已核验。[Homebrew 39934030738](https://github.com/ansermail/anser/actions/runs/39934030738) 成功并生成单文件配方提交 [ec205ab](https://github.com/ansermail/anser/commit/ec205ab89a1cdc36fecb78b740df02312e9f1398)，重复运行 [39935459365](https://github.com/ansermail/anser/actions/runs/39935459365) 验证幂等。本版包含：（1）取消宽屏下 `.settings-workspace` 与 `.settings-section` 脱离左侧导航的独立居中漂移，内容区紧贴左侧分类导航（固定 32px 间距左对齐）并与顶部“设置与账号”标题网格对齐；（2）设置导航扩充为“邮箱账号 / 本地存档 / 应用偏好 / 阅读与写信 / 后台任务 / 关于雁信”六类，将“邮件签名”与“大模型翻译”归入独立的“阅读与写信”分类，“应用偏好”内的“界面语言、后台检查、系统通知与启动、网络代理”改为从上到下的单列整行卡片（左侧标题与说明、右侧交互控件，“测试系统通知”移入通知卡片右上角 `CardAction`，网络代理关闭时显示直连状态说明）；（3）“邮件签名”改为上下结构：顶部工具栏集中放置“使用 HTML”与签名文件导入，中部全宽区域展示编辑框（HTML/图片签名时左右 1:1 等宽、280px 等高、`var(--radius-md)` 一致圆角并排展示编辑与实时预览），底部操作栏放置“保存签名”与保存状态 Badge；（4）主侧栏、设置分类导航与按钮禁用文字选区并在右键时清除落入其中的选区，修复 macOS WebKit 右键出现黑底字符选中问题；（5）搜索框旁“邮件筛选”弹层新增默认勾选的“过滤已发送邮件”（`excludeSent` / `exclude_sent`），在“全部邮件”等综合视图下默认排除已发送邮件，取消勾选后展示（“已发送”与具体服务器目录视图不受影响）；（6）原生开发预览完成两授权账号双向实时收件复验：`lalis@chaizhou.cn -> ynzxj@qq.com`（`20261023-RT-01`）于 SMTP 确认后 2.95s 触发“服务器实时通知”（894ms 收完），`ynzxj@qq.com -> lalis@chaizhou.cn`（`20261023-RT-02`）于 SMTP 确认后 4.67s 触发“服务器实时通知”（815ms 收完）。本地全量门槛（前端 59 文件 399 项、桌面脚本 35 项、Rust 394 通过/3 既有忽略、IMAP 39 项、check:ui、check:i18n 1226 键、build、build:preview、format:check、cargo fmt、release:check、git diff --check）全部通过。真实通知横幅点击、正式安装/升级、Intel 实机仍未复验。说明见 [v0.1.26](releases/v0.1.26.md)，详情见 [0.1.26 发布工作点](working/releases/RELEASE_0_1_26_WORKING.md)。

**上一发布入口：0.1.25 已正式发布（2026-10-22）**。0.1.25 Alpha 于 2026-10-22 11:29:39（Asia/Shanghai）发布为 latest，固定源码 `6d965c3e1f37a83e130969e726c503572fb6fdc5`，标签 `v0.1.25` 与源码一致。[Release macOS 39715043732](https://github.com/ansermail/anser/actions/runs/39715043732)、[Checks 39715044036](https://github.com/ansermail/anser/actions/runs/39715044036)、[Pages 39715044018](https://github.com/ansermail/anser/actions/runs/39715044018) 全成功；[正式版本](https://github.com/ansermail/anser/releases/tag/v0.1.25) 七资源、签名、双架构 App/DMG/许可/语言/EML/OAuth 编译配置与公开下载、标准 latest 已核验。通知重复定位、长对话选中单封锚定、固定头尾、常驻正文滑块及数量 Badge 已进入此版。本地前端 397、桌面脚本 35、Rust 393/3 既有忽略、IMAP 39 与生产/Pages/格式/版本检查通过。Homebrew 39717132990 成功并生成单文件配方提交 `132613c`，本机 style/audit/Apple Silicon fetch 通过；重复运行 39717314552 成功且无多余提交。真实通知横幅点击、正式安装/升级、Intel 实机仍未复验。详情见 [发布工作点](working/releases/RELEASE_0_1_25_WORKING.md)；下方阅读阶段记录保留历史发生时的状态。

**发布前开发记录：通知重复定位与长对话阅读布局（2026-10-22，开发预览已验证）**。`main` / `490a432` 干净基线。通知成功打开时保存点击代际，重复点击同一条通知重建单封阅读区并回到开头，仍按绑定本机 ID 定位且只标记该封已读。对话不再一打开就滚至正文末尾；改为对齐选中单封的头部，先前正文异步变高时维持锚点，用户主动滚动后释放。WebKit iframe 加载引起的布局滚动不能当作用户操作，现由实际滚轮/触摸/按下或滚动键解除锚点，ResizeObserver 仅安排下一帧核对。新增官方 shadcn ScrollArea（常驻可拖动滑块），正文单独滚动，父阅读面板限制溢出，顶部信息和底部回复保留；对话数量使用清晰的 outline Badge 并补双语可访问说明。完整相关测试 `npm test -- src/components/conversation-reader.test.tsx src/App.test.tsx src/hooks/use-notification-mail.test.tsx` 85/85 通过；`npm run build`（含 check:ui、check:i18n 1219 键、tsc、Vite）和修改文件 Prettier/diff 检查通过。浏览器 41 封虚构长对话实际拖动滑块，scrollTop 37012.5→2239.5，邮件信息 top=41、回复 top=692 均不变。稳定签名原生开发实例由 Tauri 直接管理，真实 GitHub 41 封对话从较旧 undici 错位恢复为最新 markdown-it 邮件，顶部信息/底部回复与 Badge 目视通过；原生拖动后 scrollTop=4088，可到较早邮件。通过现有 `test_notification` 生成一条绑定当前邮件的本机通知；CUA 访问 Notification Center 返回 -10005 timeoutReached，未实际点击横幅，故不宣称系统通知端到端验收完成，亦未发送测试邮件。开发预览已关闭检查器并恢复当前最新邮件供用户核对；未提交、未云端构建或发布。剩余入口见 [阅读工作点](working/features/READING_LAYOUT_WORKING.md)，公开发行仍为 0.1.24；下面较早入口均为历史。

**上一发布状态：0.1.24 已正式发布（2026-10-20 晚）**。0.1.24 Alpha 于 2026-10-20 19:11:12（Asia/Shanghai）发布为 latest，固定源码 `04391876cd605fe81b3df834e086c0bd81f0ec93`。[Release macOS 39411133657](https://github.com/ansermail/anser/actions/runs/39411133657)、[Verify macOS signing 39411123348](https://github.com/ansermail/anser/actions/runs/39411123348)、[Checks 39411123293](https://github.com/ansermail/anser/actions/runs/39411123293) 与 [Preview Pages 39411123273](https://github.com/ansermail/anser/actions/runs/39411123273) 均成功，[0.1.24 正式版本](https://github.com/ansermail/anser/releases/tag/v0.1.24) 已公开。本版包含：收件箱由单条 IDLE 监听连接独占（QQ 与企业邮主动推送已复验）、Gmail OAuth 后台刷新令牌的非交互钥匙串写入失败不再判整次收取失败、写信输入行 416px 与“抄送/密送”靠右、空正文单行、Tiptap 表格粘贴、界面文案键迁移为英文源文案及原生托盘/通知英文、富文本字体颜色（rgb→十六进制）。七资源、更新签名/固定代码签名、两架构 App/DMG/许可/语言声明、公开下载与标准 latest 均核验；[Homebrew 39413158105](https://github.com/ansermail/anser/actions/runs/39413158105) 生成 [e0f05a3](https://github.com/ansermail/anser/commit/e0f05a337669d80b64d7b9c6927b5072830323df)，重复核验 [39413252399](https://github.com/ansermail/anser/actions/runs/39413252399) 幂等。本地门槛：前端 395（58 文件）、桌面脚本 35、Rust 393 通过/3 既有忽略、IMAP 39、生产构建、check:ui、check:i18n（1218 键）、Prettier、cargo fmt、diff 检查通过。本轮未验证正式包安装/原位升级、系统通知横幅、托盘实际点击、Intel 实机、Gmail 交互重写与外部代理/睡眠弱网。完整证据见 [发布工作点](working/releases/RELEASE_0_1_24_WORKING.md)。

**当前入口（前一阶段）：实时推送已真实验证；Gmail 钥匙串写入与 i18n 英文键迁移完成修复（2026-10-20 晚）**。用户回复实时收取“好像没问题了”；活动日志补充真实证据：QQ 在 16:49:16.408Z、腾讯企业邮在 16:57:21.479Z 均由“服务器实时通知”（IDLE 主动推送）在同一监听连接触发收取，分别 3754ms / 1214ms 成功，早于五分钟兜底；17:50 重开开发预览后三账号均“实时收取已连接”并完成连接后补查，未再出现实时失败。Gmail 钥匙串问题根因是后台 OAuth 刷新令牌成功后的非交互写入被系统拒绝，旧代码把整次收取判失败；现改为继续在内存使用新令牌并标记待写，后台不弹授权，仅在用户显式检查、连接或保存设置时交互重写。三账号 `error` 均为空且 Gmail 持续收取成功，一次性活动提示每个进程仅出现一条；交互写尚未由用户触发，提示保持“下次手动检查邮件时重试保存”。i18n 键已由中文句子迁移为英文源文案（1214 键），服务商、目录角色、字体、规则值与翻译服务名等动态来源同步英文键；check:i18n、tsc、前端 393 项、UI 检查与生产构建通过。写信发件人 Select 弹层实测 238px，收件人/抄送/密送建议弹层 288px；收件人/抄送/密送输入行本身由整行 800px 收窄为 416px，“抄送/密送”入口仍靠右；主题行保持整行。写信正文空内容曾因 `textToHtml("")` 生成 `<p><br></p>` 多出一行，点击正文时光标落在第二行；现空内容直接使用空文档，只保留一个尾随换行。富文本接入官方 `@tiptap/extension-table` 3.31.3，从网页或 Excel 粘贴的表格保留行列、合并单元格与统一边框样式，表格随草稿和邮件 HTML 保存。写信工具栏新增字体颜色菜单（灰/红/橙/绿/蓝/紫/粉与“默认颜色”），图标随选区颜色同步，颜色按选区应用；正文内部经 CSSOM 得到 rgb()，保存与发送预览前统一转为十六进制，发送预览实测为 `<span style="color: #c5221f">`，避免 Outlook 等客户端不识别 rgb()。check:ui、check:i18n（1218 键）、tsc、395 项前端测试（新增颜色样式归一化回归）与生产构建通过。该项已随 0.1.24 发布；钥匙串交互写仍待用户点击一次“检查邮件”验证。

**上一入口：收件箱改由 IDLE 监听连接独占（2026-10-20）**。用户要求按 Mac Mail / Thunderbird 的方式核查实时收取。根因方向：0.1.8 有约两秒主动通知样本时，监听连接可长期停留在 IDLE；此后推送触发、五分钟兜底和手动检查都会为收件箱新开短连接，服务端可能把新通知交给最新会话并在其关闭后丢失；上一阶段 20 分钟持续 IDLE 与 SELECT 两项失败实验仍保留这些短连接，未隔离该变量。现将收件箱改为由 IDLE 连接独占：连接后补查、推送下载、每分钟只读 EXAMINE 复核和定时补查都在同一会话完成，DONE 回执后才下载，下载后再复核；后台全目录收取跳过被监听 INBOX；手动立即检查收完后重启该账号监听。完整 Rust 391 通过/3 既有忽略（network 50 项，含 DONE 后同连接下载、复核被拒丢弃会话等新回归），格式与 diff 检查通过。main / `9398046` 基线，未提交/发布；开发预览已按稳定启动器重开，QQ 与企业邮均记录“实时收取已连接”并在同一连接完成连接后补查；后台全目录收取按代码过滤跳过被监听 INBOX。**真实 QQ 主动推送尚未验证**，需一封企业邮 → QQ 测试邮件观察日志是否出现“服务器实时通知”，不得以分钟级复核代替。外部代理、其他服务商与睡眠/弱网未验证，详情见 [实时收件工作点](working/features/REALTIME_RECEIVE_WORKING.md)，不擅自关闭全局代理。（该真实推送验证已于 2026-10-20 晚完成，以上方当前入口为准。）

**前一阶段：QQ 防漏检已验证，即时推送未恢复（2026-10-20）**。用户要求区分即时推送与轮询提速。0.1.8 确有 QQ 约两秒主动通知历史证据；本轮恢复 20 分钟持续 IDLE、改用 SELECT 两项真实对照均未恢复主动触发，已撤销临时实验。类型级诊断显示新邮件后 IDLE 无新完整响应，NOOP 只回完成，EXAMINE 才返回变化的 EXISTS/UIDNEXT；未见被忽略的 RECENT，当前定位在服务器/外部代理到监听连接的通知行为，具体根因未独立隔离。最终保留既有 60 秒检查与五分钟配置，新增只读目录复核防漏检；该措施不是即时推送修复。临时诊断已删除，清理后完整 Rust 393 通过/3 既有忽略，新增回环代理纯服务端推送回归通过，格式与开发固定签名通过。main / `9398046` 基线，未提交/发布；后续线路对照及限制见 [实时收件工作点](working/features/REALTIME_RECEIVE_WORKING.md)，不擅自关闭全局代理。后续预览另见 Gmail 凭据库写入失败，未改凭据或 ACL，不扩充为 Gmail 持续收件验收。

**更早阶段：QQ 防漏检措施验证（2026-10-20，开发预览已验证）**。用户所报 14:30–14:45 与本机定时收取记录相符，旧版基线联调也等到全目录定时收取。已补 60 秒只读 EXAMINE 目录复核和 UIDNEXT/UIDVALIDITY 变化检测，区分主动推送、NOOP、目录复核和定时补查。该阶段完整 Rust 392 通过/3 既有忽略、IMAP 39、格式与开发包固定签名通过。第一轮原生修正样本约 11 秒收完；用户解除系统钥匙串授权后，第二轮 SMTP 于 15:04:47.680 确认，15:05:31.516 明确由新增 EXAMINE 目录复核发现变化，约 4 秒收完（合计约 48.2 秒），NOOP/IDLE 均未触发，早于下一次五分钟补查。两轮均未手动刷新或在收发期间重启，第二轮原生正文核对通过，三封 QQ 测试各有唯一活动 INBOX 来源，五分钟设置未改。main / `9398046` 基线，修正尚未提交/发布；该阶段完成仅指防漏检验证，即时推送后续核查以上方当前入口为准；其他服务商/睡眠弱网不扩充验收，下面 0.1.23 发布证据不代表该修正已分发。

**当前发布状态：0.1.23 已正式发布（2026-10-20）**。0.1.23 Alpha 于 2026-10-20 11:19:48（Asia/Shanghai）正式发布为 latest，固定源码 `6fb7d55c3cfb2167a860efbf5cc65de4e41ea1ef`。[Release macOS 39362486985](https://github.com/ansermail/anser/actions/runs/39362486985)、[Checks 39362479797](https://github.com/ansermail/anser/actions/runs/39362479797) 与 [Pages 39362479801](https://github.com/ansermail/anser/actions/runs/39362479801) 均成功，[0.1.23 正式版本](https://github.com/ansermail/anser/releases/tag/v0.1.23) 已公开。 七资源、更新/固定代码签名、两架构 App/DMG/OAuth/许可/语言声明、公开下载与标准 latest 均核验；Homebrew 自动同步与幂等通过。本机新 App 构建完成但未安装/启动。原生交互、正式安装/升级与 Intel 实机仍未验收。完整证据见 [发布工作点](working/releases/RELEASE_0_1_23_WORKING.md)。

**当前开发检查点：本地加密凭据库消除升级后钥匙串授权（2026-10-26，0.1.31 发布中）**。根因已实测：macOS 把钥匙串条目的访问控制与分区绑定到创建二进制的 CDHash，同一固定自签证书重新构建后进程内读取仍返回 `errSecAuthFailed`；修改条目 ACL 需要登录密码，把 ACL 应用列表设为任意应用也不能绕过，Data Protection 钥匙串缺少描述文件授权且自声明 entitlement 会挂起。“始终允许”无法跨自签应用升级持久化。新结构：AES-256-GCM 加密的 `credentials.vault`（应用数据根目录、0600、临时文件 + fsync + 原子替换、2 MiB 上限），32 字节密钥只存 `dev.maildesk.desktop` / `anser-credentials-key-v2`，并只由 `/usr/bin/security` 创建和读取（密钥经标准输入，不经 argv）。首次创建时尝试读取旧 `anser-credentials-v1` 一次；读取失败或损坏不阻塞启动，创建空库并保留旧条目，旧账号需重新连接/填写。登录钥匙串锁定时报错而不弹授权；损坏或未知版本拒绝覆盖。验证：完整 `cargo test --lib` 428 项通过（其中 credentials 16 项覆盖密文不含明文、篡改/错误密钥/截断/版本拒绝、密钥十六进制、0600 原子写、旧库失败回退）；原生探针用固定证书签名测试二进制，`seed` 创建凭据与密钥后重新编译并重新签名（CDHash 变化），`read` 无授权读取并写回成功，`cleanup` 删除隔离探针条目与文件，未触碰生产凭据。真实开发预览已验收：2026-10-26 14:29 启动后出现一次旧库授权（用户完成），14:30 生成 0600 的 `credentials.vault` 与 `anser-credentials-key-v2` 条目，密文无明文；14:31 重启开发预览后没有 SecurityAgent 或钥匙串弹窗，凭据库未被重写，`ynzxj@qq.com` 与 `lalis@chaizhou.cn` 均从凭据库完成 IMAP IDLE 连接与收件箱收取（新增 0 封，成功）。Gmail 同期为 `oauth2.googleapis.com/token` 网络请求失败，与凭据读取无关。功能提交 `669a1be`，五处版本同步为 0.1.31；本地发布门槛已通过（前端 64 文件 434 项、Rust 429 通过/4 项既有条件忽略、桌面脚本 36、IMAP 39、格式/UI/生产构建/Pages/发布资源检查）。正式包升级与跨版本（新二进制）实机升级仍待发布后验收，文档已同步 KEYCHAIN/USAGE/IMPLEMENTATION/AGENTS。下一步：推送 `main` 与 `v0.1.31`，核对云端构建、七资源与草稿草身份后正式发布并同步 Homebrew；入口见 [0.1.31 发布工作点](working/releases/RELEASE_0_1_31_WORKING.md)。

**上一开发检查点：中英文国际化已发布（2026-10-20）**。分支 `codex/i18n`，基线 `331e05c`；1196 条文案集中在中英文 JSON，配置文件管理语言选项，应用偏好独立持久化并即时切换，保留表单/草稿与邮件原文。按用户截图将语言标签与 160px 下拉框同行显示。前端 393、Rust 390（3 既有忽略）、桌面脚本 35 通过；UI/国际化配置/生产构建/Pages 隔离/格式/plist/diff 检查通过，浏览器中英文切换与页面几何检查通过。已合入 `6fb7d55` 并随 0.1.23 发布；原生菜单/通知/系统面板与正式升级未验收，详情见 [国际化工作点](working/features/I18N_WORKING.md)。

**上一发布状态：0.1.21 已正式发布（2026-10-18）**。用户授权提交设置布局和后台任务交互并触发流水线发版。五处版本同步 0.1.21，完整前端 388 项（56 文件）、Rust 389 通过/3 既有条件忽略、脚本 35、IMAP 39 及格式/UI/生产/Pages 隔离/版本/diff 检查通过。源码 `1229985020909b8eccbd4d5343c4cbd0a2913a8b` 已进入组织 main，唯一标签 `v0.1.21` 指向同源；Release macOS 39090575840、Checks 39090571461、Preview Pages 39090571453 均成功。0.1.21 于 11:14:23（Asia/Shanghai）发布为 latest，七资源、更新签名、两架构 App/固定 DR/许可/OAuth 配置与 DMG 一致性审计通过；主仓库配方提交 `1c85297` 已同步，Homebrew style/audit/fetch 与重复运行幂等通过。完整证据见 [发布工作点](working/releases/RELEASE_0_1_21_WORKING.md)。下方设置“未提交/发布”文字保留为发布前阶段记录。

**设置后续交互修正（2026-10-18，开发预览已验证）**。用户要求后台任务可直接点击展开，并指出刷新缺少反馈。五张折叠卡片统一组合 shadcn Button/CollapsibleTrigger：标题、说明和箭头都可展开/收起，刷新按钮独立。核对原实现已分别读取 `archive_jobs`、`server_operations`、`folder_health`、`directory_operations`，最近活动由主快照刷新；现加实际 Promise 期间旋转/忙碌文字和防重复点击，快速读取保留至少 600ms 反馈但不延迟数据发布，卸载清理计时器。新增回归覆盖四类真实读取入口、新数据渲染、标题/说明展开、刷新不折叠、慢请求/失败恢复；五文件 24 项与 App 设置/活动专项 3 项通过，UI/生产构建/格式/diff 检查通过。原生开发预览实际展开完整保存任务并点击只读刷新，后台任务页保留供查看；没有操作暂停、取消或重试任务。该修正已合入 `1229985` 并随 0.1.21 发布，完整说明见 [设置布局工作点](working/features/SETTINGS_LAYOUT_WORKING.md)。

**设置分类布局重设计（2026-10-18，已完成并发布）**。分支 `codex/settings-layout`，从干净的组织 main 开始。设置页由单条长页面改为五类 shadcn Tabs，按容器宽度切换左右/顶部布局；卡片间距、账号信息和通知卡片统一。分类切换保留表单，规则/保存任务入口直接定位后台任务。现有相关 124 项回归及新增输入保留专项、活动/目录失败补跑 3 项通过；最终 UI/生产构建/全项目前端格式/diff 检查通过。稳定签名原生开发实例的账号、应用偏好和存档页已目视核对；虚构浏览器预览 1440px 左右布局、1000px 五分类顶部布局与无横向溢出通过。原生小窗口/深色完整矩阵未验证；未主动操作真实邮箱设置、备份或删除。该工作已作为 `1229985` 合入 main 并随 0.1.21 发布；正式包实际安装/原位升级与 Intel 实机仍未验证。后续设计细调从 [设置布局工作点](working/features/SETTINGS_LAYOUT_WORKING.md) 接续；其他产品待办保持下方清单。

**上一开发检查点：Homebrew 同仓库配方与发布自动化已部署（2026-10-17）**。提交 `c6f3426` 已进入组织 main，配方为 `Casks/anser.rb`，正式 Release 发布后由 `homebrew.yml` 校验双架构 DMG 并仅更新主仓库配方。[专项运行 39009167177](https://github.com/ansermail/anser/actions/runs/39009167177) 与源码完整 [Checks 39009166252](https://github.com/ansermail/anser/actions/runs/39009166252) 全部成功，当前 0.1.20 内容一致而无重复提交。完整本地脚本 35 项、格式/版本/diff/YAML、两架构公开下载、Homebrew style/audit/Apple Silicon fetch 通过；本机旧 `ansermail/tap` 已按说明切到主仓库，token 与配方正确，未安装或覆盖应用。下一正式版本公开后核对自动提交，token 发布需显式 dispatch；未提升桌面版本，详见 [Homebrew 工作点](working/features/HOMEBREW_WORKING.md)。

**当前发布：0.1.20 正式发布与 Homebrew 同步完成（2026-10-17）**。0.1.20 Alpha 于 2026-10-17 13:57:05（Asia/Shanghai）正式发布为 latest，固定源码 `eb80fa4a26909ec5f86427f86a4e66af7c71fb54`。[Release macOS 39007442860](https://github.com/ansermail/anser/actions/runs/39007442860)、[Checks 39007442979](https://github.com/ansermail/anser/actions/runs/39007442979) 与 [Preview Pages 39007442854](https://github.com/ansermail/anser/actions/runs/39007442854) 全部成功，[0.1.20 正式版本](https://github.com/ansermail/anser/releases/tag/v0.1.20) 已公开。本版包含已发送邮件新建可编辑草稿、8 秒发送撤回、紧凑发送记录与草稿、顺序多动作规则、抄送/优先级/已接收天数等条件，以及统一的“全部邮件”未读、菜单栏和 Dock 角标。 七资源大小/SHA-256、说明与清单完整原文（含末尾换行）、两架构更新签名及既有公钥、App 版本/架构/标识/中文配置/EML/许可/原生 OAuth 配置、固定证书与精确 DR、DMG 与更新归档逐文件一致性全部通过。发布前后资源身份与标签不变，七份按版本公开下载及不带查询参数的标准 latest 更新端点逐字节匹配。 [Tap 4db8165](https://github.com/ansermail/homebrew-tap/commit/4db8165d2a553080365b4f8cacb80c8912137c25) 已公开，配方、公开两架构 DMG 摘要及 brew style/audit/Apple Silicon fetch 通过；未覆盖安装本机应用。 本次本地完整门槛：前端 381 通过（55 文件）、Rust 389 通过/3 项既有条件忽略、桌面脚本 28、IMAP 39，格式/UI/生产/版本/发布资源/diff 检查通过。 本版正式包实际安装、应用内原位升级、Intel 实机、系统通知横幅与服务器规则动作端到端执行未验证，不沿用此前版本结果。自签名不等于 Apple Developer ID、公证或 Gatekeeper 认可；不修改用户系统信任或 quarantine。 下一步由用户验证正式包，其他待办按下表继续；入口见 [发布工作点](working/releases/RELEASE_0_1_20_WORKING.md)。下方为发布前及历史阶段。

**历史开发检查点：Issue #1 已合并且 0.1.20 发布准备中**。PR #2 的 squash 合并提交 `3d48afc` 已进入组织 `main`，[Checks 39006875683](https://github.com/ansermail/anser/actions/runs/39006875683) 与 [Preview Pages 39006875703](https://github.com/ansermail/anser/actions/runs/39006875703) 全部成功，Issue #1 已回复并关闭。候选 `0.1.20` 已同步 npm、lockfile、Cargo、Cargo lock 与 Tauri 版本，说明见 [v0.1.20](releases/v0.1.20.md)；本地发布门槛、固定源码、双架构构建、资源审计、正式发布与 Homebrew 同步从 [发布工作点](working/releases/RELEASE_0_1_20_WORKING.md) 继续。

**上一检查点：规则已读/星标状态条件与首次匹配快照（已随 PR #2 合并）**。分支 `codex/issue-1-improvements`。规则条件新增“已读状态”“星标状态”（`equals` + `true`/`false`，界面用 shadcn Select 显示已读/未读、有星标/无星标），规则条件的邮件日期改为 shadcn `Calendar` + `Popover`。`Store::apply_configured_rules` 在展开动作前记录 `ObservedStatus`，所有步骤按首次命中状态判断，正文/大小/附件仍取当前解析结果，因此“未读 → 标记已读 → 归类”完整执行；持久规则任务把同一快照写入 `RuleRun.observed`，旧任务缺少该字段时退回当前状态，用户手动改过的字段继续走既有意图保护。完整 Rust 382 通过/3 既有条件忽略，前端 378 通过（55 文件），UI/格式/Rust 格式/生产构建/diff 检查通过；原生开发预览确认两个状态条件、布尔值下拉、日历弹层（含年月下拉、选择后回填 2026/10/16、绘制在弹窗之上），并以“已读状态 = 未读”只读预览命中 738 项后取消，未保存规则、未修改真实邮件。代码提交 `5f34c0a` 已推送，[Checks 39000767593](https://github.com/ansermail/anser/actions/runs/39000767593) 全部成功。托盘菜单、菜单栏数字与 Dock 角标已由用户截图核对，通知横幅实际显示与服务器规则动作仍未原生验收。接续见 [Issue #1 工作点](working/features/ISSUE_1_WORKING.md)。

**2026-10-17 托盘与 Dock 原生目视验收（用户截图确认）**：用户提供的运行中开发预览截图显示，菜单栏状态项为信封图标加 `692`，左键展开的托盘菜单依次为“打开雁信 / 立即检查新邮件 / 暂停新邮件通知 / 退出雁信”；Dock 图标右上角红色角标同样为 `692`，悬停提示为“雁信”。两个数字与应用内“全部邮件”未读数一致，说明菜单栏与 Dock 使用同一全范围未读口径。本次只做目视核对，没有切换“暂停新邮件通知”或执行菜单动作；免打扰开关的持久化仍以 `save_preferences` 专项测试为准。系统通知横幅实际显示与服务器规则动作保持未验收；草稿 PR #2 未合并、未打包、未发布。记录提交 `e127387` 的 [Checks 39002413734](https://github.com/ansermail/anser/actions/runs/39002413734) 全部成功。

**历史开发检查点：规则新增抄送、优先级与已接收天数（草稿 PR / 未发布）**。分支 `codex/issue-1-improvements`。`Mail` 增加 `cc`、`priority`、`header_metadata_known`；解析版本升到 `archive::PARSER_VERSION = 5`，启动迁移只读取已校验原件的邮件头块回填抄送与优先级，不重新解码正文；从未保存过原件的在线记录升版后保留“头信息未知”，命中抄送/优先级条件时进入 `NeedsBody`，由既有规则任务补存完整邮件后再核对。规则条件新增“抄送”“收件人或抄送”“优先级（高/普通/低）”“已接收天数（大于/小于/等于）”；预览会分别报告实际匹配数与等待完整邮件核对的条目数。阅读页在收件人后显示抄送地址。完整 Rust 389 通过/3 既有条件忽略，前端 381 通过（55 文件），UI/格式/Rust 格式/生产构建/diff 检查通过。原生开发预览完成 9,787 封邮件的版本迁移（5,487 封有本地原件，4,300 封仅在线），状态条件预览、抄送地址条件预览（命中 26 封、4,300 封等待）、优先级=高（5 封）、已接收天数>365（7,776 封）均正常，真实邮件头显示非空抄送地址；测试规则全部取消，未保存、未执行、未改动邮件。代码提交 `4627914` 的 [Checks 39006027664](https://github.com/ansermail/anser/actions/runs/39006027664) 全部成功。通知横幅与服务器规则动作仍未原生验收；草稿 PR #2 未合并、未打包、未发布。

**2026-10-17 远程审阅入口**：`codex/issue-1-improvements` 已推送，草稿 [PR #2](https://github.com/ansermail/anser/pull/2) 指向 `main`。提交 `1ae6d4f` 的 [Checks 38990157402](https://github.com/ansermail/anser/actions/runs/38990157402) 全部通过，涵盖格式、前端、桌面脚本、生产构建、Rust 与 IMAP vendor 测试；草稿 PR 不是合并或正式发布。系统托盘、Dock 角标与通知仍需实际目视验收，见 [Issue #1 工作点](working/features/ISSUE_1_WORKING.md)。

**历史开发检查点：Issue #1 增强与 10 月 17 日“全部邮件”范围修正（草稿 PR / 未发布）**。分支 `codex/issue-1-improvements`；持久 8 秒撤回、顺序多动作规则、文字边界/完整邮件大小条件、已发送邮件复制为新草稿、紧凑待发/草稿、目录未读徽标、托盘/通知暂停与 Dock 数字已进入本地提交。规则弹窗已采用固定宽度、本地目标文件夹同行、操作图标靠右，新规则菜单隐藏服务器复制/移动并保留旧规则兼容。用户指出上一提交把“全部收件箱”角标缩到 INBOX 与 Dock/菜单栏的全范围数字矛盾；现撤销该口径并改为“全部邮件”，汇总各账号、各文件夹中可阅读的未删除邮件，列表“未读”在此范围筛选，侧栏/Dock/菜单栏共用相同未读范围，非 INBOX 服务器动作来源保护同步调整。后续又统一排除已发送和草稿邮件：它们不能标记为未读，不进入未读筛选、侧栏/菜单栏/Dock 数字；账号下收件箱、已发送、草稿箱不再提供目录右键“标记为已读”，其他目录与账号星标保留。完整前端 376 项、Rust 375 通过/3 忽略，另有来源去重专项通过，UI/格式/生产构建通过；原生右键复核确认目标三个目录无菜单而普通目录仍有“标记为已读”，未执行任何标记操作。代码提交 `b9b3b90` 的 [Checks 38998968273](https://github.com/ansermail/anser/actions/runs/38998968273) 全部成功。原生预览曾见侧栏 758 封未读，选中“未读”后出现邮件，对话模式聚合为 705 个对话、首屏 200 项。Dock/菜单栏实际系统绘制仍待核对；该阶段没有主动点击或标记真实邮件，之后的原生收发验收另记于下。服务器规则动作、系统托盘/通知未验收；代码已推送草稿 PR，未合并或发布。接续见 [Issue #1 工作点](working/features/ISSUE_1_WORKING.md)。

**2026-10-17 原生验收补记**：规则新建菜单已目视确认无服务器复制/移动选项，未保存测试规则。两授权账号间完成一次八秒内取消，内容恢复并保存为紧凑草稿；随后复用草稿执行立即发送，发送记录显示 SMTP 已确认且本地副本已保存，一次正常同步后 QQ 收件范围出现对应邮件，正文与发送内容一致。取消轮在 QQ 范围搜索无结果。仅打开本轮测试邮件使其变已读，没有操作其他真实邮件。系统托盘、Dock 数字的实际绘制、通知横幅与服务器规则动作仍未原生验收；SystemUIServer 辅助功能读取超时。该次验收时尚未推送，现已创建草稿 PR；详见 [Issue #1 工作点](working/features/ISSUE_1_WORKING.md)。

**2026-10-17 多动作原生补验**：以已收到的联调邮件为唯一预览命中，在 QQ 账号范围执行“标记未读 → 添加星标”，两个结果在侧栏计数与星标列表中可见；随后恢复该测试邮件的已读/无星标状态并删除临时规则。修正执行提示把动作数称为规则数的文案，UI 检查、规则面板 8 项测试和生产构建通过。服务器目录动作与系统托盘/通知仍未原生验收；该次补验时尚未推送，现已创建草稿 PR，见 [Issue #1 工作点](working/features/ISSUE_1_WORKING.md)。

**2026-10-16 后续修正：发送记录时间倒序**。本地分支将发送记录改为按最近更新时间的实际时间从新到旧排列，未来计划时间不再把较早记录提前。Rust 和演示专项各 1 项、生产构建/UI 检查通过；稳定签名原生开发预览已看到 10 月 16、14、11 日的记录依更新时间递减，且计划取消记录不再被提前。真实发送未对本项执行。当前公开版本仍为 0.1.19，分支已推送草稿 PR，未合并或发布。

**2026-10-16 后续修正：macOS Dock 未读角标**。本地分支复用本机未读统计，使用 Tauri 主窗口能力给 Dock 图标设置数字，零未读清除；与菜单栏计数同为约 5 秒刷新。macOS 开发目标编译及未读统计专项通过。当前自动化无法访问 Dock/SystemUIServer，红色角标实际绘制和动态刷新尚未目视验收；分支已推送草稿 PR，未合并或发布。

**前一发布：0.1.19 正式发布与 Homebrew 同步完成（2026-10-16）**。0.1.19 Alpha 于 2026-10-16 15:55:41（Asia/Shanghai）正式发布为 latest，固定源码 `037d7aaaa8a2104236af3bd1675e8dd830afb5ee`。[Release macOS 38869273847](https://github.com/ansermail/anser/actions/runs/38869273847)、[Checks 38869273770](https://github.com/ansermail/anser/actions/runs/38869273770)、[Pages 38869273892](https://github.com/ansermail/anser/actions/runs/38869273892) 全部成功，[0.1.19 正式版本](https://github.com/ansermail/anser/releases/tag/v0.1.19) 已公开。包含正文图片通用状态修复、跨版本完整更新说明、统一钥匙串与本地/云端一致的固定免费项目签名。 七资源大小/SHA-256、说明与清单完整原文（含末尾换行）、两架构更新签名及既有公钥、App 版本/架构/标识/中文配置/EML/许可/原生 OAuth 配置、固定证书与精确 DR、DMG 与更新归档逐文件一致性全部通过。发布前后资源身份与标签不变，七份按版本公开下载及不带查询参数的标准 latest 更新端点逐字节匹配。 [Tap 18a6820](https://github.com/ansermail/homebrew-tap/commit/18a6820f2385e340ce094b202b172ddf1e5fa7f0) 已公开，配方/公开两架构 DMG 摘要及 brew style/audit/Apple Silicon fetch 通过；未覆盖安装本机应用。 本次本地完整门槛：前端 363、Rust 368 通过/3 忽略、桌面脚本 28、IMAP 39，格式/UI/生产/Pages 隔离/版本/diff/隐私通过。本机 Rust 1.91.1，与 CI 一致。 本版正式包实际安装/应用内原位升级、Intel 实机及系统拒绝/锁定矩阵未执行，不沿用此前版本结果。自签名不等于 Apple Developer ID、公证或 Gatekeeper 认可；不修改用户系统信任或 quarantine。 下一步由用户验证正式包，其他待办按下表继续；入口见 [发布工作点](working/releases/RELEASE_0_1_19_WORKING.md)。下方为发布前及历史阶段。

**发布前已完成：正文图片通用状态修复已完成本地、原生与云端验证（2026-10-16）**。main / 功能提交 `380f566`。原银行邮件 11 张图片中 10 张正文图正常，唯一失败为明确 0×0 的统计资源，GET 声明 JPEG 但只有 1 字节；WebKit 将失败占位显示成 0×20 导致误计。通用分类不依赖发件人/域名，覆盖明确零尺寸、隐藏/零面积裁剪/折叠与样式放大后的重新检测，未知/语义/响应式真实内容保留告警；提示显示正文缺图数量及失败/超时。专项 54、完整前端 363、UI/格式/生产/Pages 隔离通过；原邮件原生 11/10、无告警/忙碌，放大和虚构可见坏图对照正常提示，已恢复并清理夹具、关闭检查器。已推送组织 main，[Checks 38868131921](https://github.com/ansermail/anser/actions/runs/38868131921) 与 [Pages 38868132044](https://github.com/ansermail/anser/actions/runs/38868132044) 均成功；未新发正式包，公开仍 0.1.18。入口见 [图片工作点](working/features/MAIL_IMAGES_DEBUG_WORKING.md)。

**上一阶段：统一钥匙串/固定签名与跨版本说明已提交 main 并完成云端检查（2026-10-16）**。提交 `e639292` / `2aa8dc6` 已推送组织 main；[Checks 38866145993](https://github.com/ansermail/anser/actions/runs/38866145993)、[Preview Pages 38866146159](https://github.com/ansermail/anser/actions/runs/38866146159)、[双架构签名验证 38866146219](https://github.com/ansermail/anser/actions/runs/38866146219) 全部成功。最终 Rust 368/3 忽略、桌面脚本 28、IMAP 39 通过。此前下载双架构 App 严格签名/DR 核验、本地及云端 arm64 复用用户一次统一授权和三个账号收取通过；Intel 实机及正式自动更新安装未执行。更新历史实际公共 0.1.13→0.1.18 查询、完整说明/五版计数及宽窄画面验证通过，临时夹具已清理。新功能仍待新正式版本分发，未创建标签或改写 0.1.18。入口见 [更新历史工作点](working/features/UPDATE_HISTORY_WORKING.md) 和 [钥匙串工作点](working/features/KEYCHAIN_WORKING.md)。下方为历史阶段。

**前一发布：0.1.18 正式发布及 Homebrew 同步完成（2026-10-16）**。0.1.18 Alpha 于 10:16:28（Asia/Shanghai）正式发布为 latest，固定源码 `71224095b21aefea3f59d2cc89c23a87a85fb86d`；[Release macOS 38838641843](https://github.com/ansermail/anser/actions/runs/38838641843) 的完整检查、Apple Silicon / Intel 构建与草稿任务全部成功，[Checks 38838641804](https://github.com/ansermail/anser/actions/runs/38838641804) 和同源 Pages 也成功。[正式下载](https://github.com/ansermail/anser/releases/tag/v0.1.18)。 七资源大小/SHA-256、说明与清单完整原文（含末尾换行）、两架构更新签名及原公钥、App 版本/架构/稳定标识/中文配置/EML/许可/codesign/原生 OAuth 配置、DMG 与更新归档逐文件一致性均核验通过。发布前后资源身份与标签不变，七份按版本公开下载及不带查询参数的标准 latest 更新端点逐字节匹配。 Tap `870f4b43a48e9fc9cbd31ec9da51ed15a2147406` 已公开，配方/下载检查通过；本地前端 335、Rust 348/1 忽略、脚本 30、IMAP 39 及完整发布门槛通过。开发预览的原邮件两批真实模型请求共 102 个片段成功；0.1.18 正式包实际安装/原位升级及 Intel 实机运行未执行，不沿用此前版本验收。保持 ad hoc 应用代码签名与项目更新签名，按用户决定不办理 Developer ID/公证。 下一步用户验证正式包，其他待办按下表继续；入口见 [发布工作点](working/releases/RELEASE_0_1_18_WORKING.md)。下方为历史阶段。

**发布前阶段：翻译返回校验及原邮件验证（2026-10-16，历史）**。修正前后端拒绝同段局部空译文及批次截断段落的问题，保留 ID/整段非空/容量/取消边界，活动区区分具体固定原因；历史原始响应未保存，不能断定 09:43 的唯一子原因。前端 335/335、Rust 348 通过/1 忽略、最终专项 16/16、生产/Pages 隔离/UI/格式/diff 通过；浏览器 102 片段/51 段显示及完整 DOM 恢复通过。用户完成系统授权后，稳定原生开发包的同封邮件已显示 102/102；活动实际为 64 片段/3166 字/6.1 秒和 38 片段/955 字/3.2 秒两批模型请求成功，非缓存。开发预览保留给用户核对；未提交/推送/发版，公开仍 0.1.17，后续按新版本流程交付。详见 [翻译工作点](working/features/TRANSLATION_WORKING.md)；下方为发布历史。

**前一发布记录：0.1.17（2026-10-15，历史）**。固定源码 `7312e5c01f7e7cc4f08e8b40e14e4a2a853724c1` 的 [Release macOS 38695017325](https://github.com/ansermail/anser/actions/runs/38695017325) 全量检查、双架构构建与草稿全部成功，[正式版本](https://github.com/ansermail/anser/releases/tag/v0.1.17) 于 15:05:12（Asia/Shanghai）发布。七资源/两架构签名与 App/DMG/中文配置/原生 OAuth 装包核验通过，公开下载及标准 latest 清单逐字节匹配，标签和发布资源不变。独立 Checks 曾有两项 205 封分页测试默认 5 秒超时，测试修复 `bc383b4` 后 [新 Checks 38695703813](https://github.com/ansermail/anser/actions/runs/38695703813) 和 Pages 均成功。Tap 提交 `6f4bb790b3e0d5d199498d69853241205725b240` 已推送并核对公开配方，style/audit/arm64 fetch 及两架构 DMG 摘要通过。本地前端 330、Rust 345/1 忽略、桌面脚本 30、IMAP 39 及全部发布门槛通过。0.1.17 实际安装/升级与 Intel 实机运行未执行；Developer ID/公证按用户决定不做。下一步由用户下载验证，其他待办从下表继续；见 [发布工作点](working/releases/RELEASE_0_1_17_WORKING.md)。下方未提交/未发布说明均为发布前历史，以本项为当前状态。

**发布前阶段：翻译任务写入最近活动已完成开发预览验证（2026-10-15）**。共用后端翻译任务记录批次/连接测试的完成、失败、取消或未执行，以及片段数/字数/耗时和模型/缓存来源；错误只记固定分类，不存正文/译文/地址/密钥。前端沿用现有活动区并在操作结束后刷新。前端相关 82 项、Rust 翻译 13 项及生产/Pages/UI/格式检查通过；原生固定测试成功，最近活动实际显示 1 个片段、13 字、模型请求、耗时 0.6 秒。未发真实邮件或改配置，停留设置活动区供查看，见 [翻译工作点](working/features/TRANSLATION_WORKING.md)。未提交/安装新包/发布。

**发布前阶段：X 邮件细条排版占位图误报已完成开发预览验证（2026-10-15）**。已定位 5 张 130×1 占位资源在外部服务器返回 HTTP 500/HTML；X 标志正常，旧逻辑遗漏单边 1px 的排版细条。已加入通用装饰分类及明确透明占位资源的本地替代，保留真实内容图片失败检测与 MIME。专项 33/33、完整前端 327/327、生产/Pages/UI/格式/diff 检查通过。原生 X 7/7（5 张本地占位）、Google 8/8、Qoder 4 张正文图均正常，均无忙碌/失败提示；保留 X 原邮件供用户核对，检查器已关闭，见 [图片工作点](working/features/MAIL_IMAGES_DEBUG_WORKING.md)。未提交/安装新包/发布。

**发布前阶段：邮件按钮内双语换行已完成开发预览验证（2026-10-15）**。按钮译文放在原按钮内部下一行，沿用同一个安全链接、底色和边框，不生成第二个按钮；覆盖内层装饰标签、flex/grid 和定高按钮，隐藏还原。相关 20 项测试、生产/UI/格式及 diff 检查通过；Chromium 的 4 链接与译文路由、原生 WebKit 四种按钮的实际画面/390px 窄屏/隐藏后完整 DOM 恢复均通过。顺带修复 WebKit 延迟 CSSOM 导致空 style 残留。本阶段未调用真实模型或更改已有配置，用户截图原邮件的最终效果待其验收；开发预览已更新，未提交/安装新包/发布。见 [翻译工作点](working/features/TRANSLATION_WORKING.md)。

**发布前阶段：邮件翻译左右布局与模型切换已完成开发预览验证（2026-10-15，尚未发布）**。原生已保存 DeepSeek 配置的固定文本请求已实际成功返回“你好，世界。”；保留官方域名的非思考 JSON 请求、180 秒等待及明确错误分类，其他服务继续标准 OpenAI 兼容参数。设置卡片改为左侧服务/地址/密钥/模型，右侧语言/连接测试/缓存，小卡片折叠。支持预设与自定义地址、手填或按需获取模型列表后切换；更换地址不复用旧 Key，未保存配置不误测旧模型。完整前端 319/319、Rust 344 通过/1 忽略及专项通过，生产/Pages 构建、UI/格式/原生桥隔离检查通过；原生左右排版、模型列表 2 项和连接成功可见，浏览器演示模型切换与宽窄布局核验通过。真实邮件翻译和其他服务的真实认证尚未验收。未提交、安装新包或发布，保留全部既有暂存改动；见 [翻译工作点](working/features/TRANSLATION_WORKING.md)。

**发布前阶段：邮件字体样式与资源代理已本地安装验证（2026-10-15）**。原生正文的 HTTPS 样式表、@import 与 @font-face 已接入专用资源协议并共用全局代理，保留脚本/用户激活导航隔离；ResizeObserver 改为下一帧写高度并忽略 iframe 自身高度。完整前端 294、Rust 332/1 忽略、30 桌面脚本及格式/UI/生产/Pages 隔离检查通过。开发预览和最终安装包的原 Google 邮件均实际加载 Google Sans/Roboto/Open Sans，字体错误 0，图片 8/8 正常，busy=false；真实鼠标外链点击进入系统 Chrome。AX 程序化点击不具用户激活仍被拦，未放宽沙箱。稳定签名 arm64 包已备份旧版后覆盖安装，designated requirement/应用标识/中文配置保持；安装/构建 SHA-256 一致，检查器已关闭，应用保留该邮件供用户验证。源码尚未提交、推送或发布，Intel/其他模板及故障矩阵未扩充为通过；见 [资源工作点](working/features/MAIL_IMAGES_DEBUG_WORKING.md)。

**发布前阶段：正文图片代理通用修复已本地安装验证（2026-10-15）**。根因为原生 WebView 图片未使用应用代理，Google AI Studio 多张正文图直连超时。已接入受限图片协议，覆盖 img/srcset/背景图与打印图片，保留 MIME、净化、脚本隔离及隐藏像素排除。全量前端、Rust 330 通过/1 忽略、30 桌面脚本、UI/格式/生产/Pages 隔离检查通过；原生开发及安装包均确认这封邮件 8/8 图片已解码、busy=false、无超时/失败提示，Qoder 可见四图正常且失败隐藏统计像素不误报。稳定签名本地包已备份旧版后覆盖安装并启动，源码尚未提交，未推送或发版。细节及剩余验证见 [图片诊断工作点](working/features/MAIL_IMAGES_DEBUG_WORKING.md)。

**当前分发检查点：Homebrew Tap 已发布（2026-10-15）**。组织公开仓库 [ansermail/homebrew-tap](https://github.com/ansermail/homebrew-tap) 的配方提交为 `ea1418ffd9a4f9b95eefac4a90ebef53d0d95f6b`，支持 Apple Silicon / Intel，指向既有 0.1.16 DMG。`brew style`、`brew audit`、Apple Silicon 的 `brew fetch` 和 Intel DMG 公开下载 SHA-256 核对通过。重新从公开仓库 tap 后，`brew install --cask --appdir=/tmp/anser-homebrew-install-20261015 ansermail/tap/anser` 实际成功，版本/标识与严格代码签名核对通过；测试副本已用普通 `brew uninstall --cask` 清理，原 `/Applications/雁信.app` 二进制散列不变。未启动测试副本，Intel 实机安装和首次 Gatekeeper 确认未验证。README 与维护文档已随提交 `83c1a4a164af1958acf1da10bd98e6c57e387aac` 推送组织 main，匿名公开 README 与配方核对一致；同源 [Checks 38663267672](https://github.com/ansermail/anser/actions/runs/38663267672) 的格式、前端、桌面脚本、生产构建、Rust 及 vendored IMAP 回归全部成功。本机 `npm run format:check`、`git diff --check` 也通过。维护入口见 [Homebrew 分发说明](HOMEBREW.md)。本轮不重发或替换桌面资源，已有打印本地化等未提交改动保留。

**历史开发检查点：macOS 打印面板简体中文已本地安装并验收（2026-10-14）**。源码使正式 Tauri 包和开发预览包均声明 `zh-Hans`。`npm run desktop:build` 成功；本地 arm64 包的 `CFBundleDevelopmentRegion`/`CFBundleLocalizations` 均为 `zh-Hans`，标识 `dev.maildesk.desktop`、版本 0.1.16 保持不变，严格签名校验通过。正常退出旧实例后备份旧应用至 `/Volumes/Others/yanxin-local-backups/2026-10-14-print-locale-preinstall/雁信.app`，覆盖安装并启动 `/Applications/雁信.app`；安装二进制 SHA-256 与构建包相同。原生打印面板实际显示“打印机 / 预置 / 默认设置 / 取消 / 打印”等中文标签，用户也反馈打印面板显示中文没有问题。此前 `npm run test:desktop` 30/30、`npm run check:ui`、`npm run build`、`npm run format:check`、`plutil -lint` 与 `git diff --check` 通过；本次重新构建再次通过 UI/前端构建。本改动仍未提交、未触发云端构建或发布新版。

**用户验收与签名方向更新（2026-10-14）**。用户反馈全局代理下收发邮件及正式包原位升级均已验证通过；现阶段记录为用户验收结果，未取得具体服务商、收件/发件样本、升级起止版本和钥匙串状态等独立证据，OAuth 令牌刷新仍未验收。用户明确不办理付费 Developer ID/Application 证书或 Apple 公证，改用项目自行签名。现有组织发布包采用 ad hoc 应用代码签名，更新归档使用项目自有 Tauri 密钥签名；本地包使用 Apple Development 固定签名。若未来要求正式包也具备固定自签身份，需另行接入双架构流水线并验证升级/钥匙串；这种签名不提供 Gatekeeper 的 Developer ID 信任。

**历史发布检查点：0.1.16 已正式发布并完成公开资源核对（2026-10-14）**。0.1.15 桌面版邮件正文外链被 CSP `frame-src` 拦截；0.1.16 改用用户点击触发的顶层安全路由及 Anser 内部标识。原生开发预览用虚构邮件点击 `https://example.com/`，系统 Chrome 成功打开，应用未离开阅读页。完整本地门槛通过：前端 290、Rust 326/1 忽略、桌面脚本 30、IMAP 39，版本/格式/UI/生产/Pages 隔离检查均通过；本地 arm64 0.1.16 稳定签名并安装启动，账号和代理配置可见。固定源码 `8a13673a5bdd0cc8f13f976956f84e035e64ec61` 经组织 [Release macOS 38547036796](https://github.com/ansermail/anser/actions/runs/38547036796) 完整成功并于 18:16:42（Asia/Shanghai）发布 [v0.1.16](https://github.com/ansermail/anser/releases/tag/v0.1.16)。七资源、更新签名、App/DMG 与 OAuth 编译配置已审计，标签与七份公开按版本下载资源匹配；标准 `releases/latest/download/latest.json` 经短暂缓存后已逐字节匹配 0.1.16。代理收发与正式包原位升级现已有用户反馈验证通过；OAuth 令牌刷新仍待验收，Developer ID/公证已按用户决定退出计划，见上方当前更新及[发布工作点](working/releases/RELEASE_0_1_16_WORKING.md)。

**上一发布检查点：0.1.15 已正式发布（2026-10-14）**。全局代理源码 `63fb6c25e62506a790b61532127199251f701f5d` 经组织 [Release macOS 38510852394](https://github.com/ansermail/anser/actions/runs/38510852394) 的完整检查、双架构构建与草稿任务通过；七资源、两架构更新签名/App/DMG/OAuth 配置已审计，于 12:35:05（Asia/Shanghai）发布 [v0.1.15](https://github.com/ansermail/anser/releases/tag/v0.1.15)，标签与源码一致，公开 latest 清单逐字节匹配。用户随后发现正文链接故障，修复见上方；真实代理收发/OAuth 刷新、正式安装/原位升级与 Developer ID/公证仍待验收。细节见 [0.1.15 发布工作点](working/releases/RELEASE_015_WORKING.md)。

**上一执行检查点：全局网络代理本地包已安装，等待用户真实代理测试（2026-10-14）**。用户确认只需设置页一个全局代理，由代理端分流，不按邮箱分别配置。源码已加入 SOCKS5/HTTP/HTTPS、本地钥匙串密码、默认失败报错与可选预握手失败直连；新 IMAP/POP3、SMTP 和应用内 OAuth 令牌请求均读取同一配置。合成代理握手及回环隧道 5 项、偏好持久性专项 1 项已通过，前次 Rust 全量 325 通过/1 忽略；`npm run check:ui`、生产构建、Pages 预览隔离和格式已通过，浏览器演示配置保存/重开与布局已核对。首次前端全量发现演示偏好多写空代理字段，已修复；最终 `npm test` 全量 290/290 通过，相关 4 项复测通过。2026-10-14 `npm run desktop:build` 成功生成 arm64 本地包，经严格签名校验后安装并启动于 `/Applications/雁信.app`，原包已备份；应用标识 `dev.maildesk.desktop`、版本 `0.1.14` 保持不变。新包为 Apple Development 签名，旧安装包为 ad hoc 签名，首次钥匙串访问可能需用户确认。真实代理收发及 OAuth 刷新尚未验收；随后 0.1.15 已正式发布，下一步从 [代理工作点](working/features/PROXY_WORKING.md) 继续用户测试和结果核对。系统浏览器 OAuth 登录页仍使用浏览器网络设置。

**前一修复：Checks #41通知时序根因已修复，新Checks #42全部通过（2026-10-13）**。旧[Checks 38396331257](https://github.com/ansermail/anser/actions/runs/38396331257)在npm test中289通过/1失败。已稳定复现启动空搜索防抖创建无变化Query，误取消待返回的通知点击；App改为同值不更新Query，测试显式跨越初始防抖。修复提交`542aadc`已推送main，4项通知及290项完整前端、格式/UI/生产/Pages隔离/diff与虚构浏览器搜索/清空通过；同源[Checks #42 / 38400126975](https://github.com/ansermail/anser/actions/runs/38400126975)完整成功，[Preview Pages](https://github.com/ansermail/anser/actions/runs/38400126993)成功。详情见[0.1.14发布工作点](working/releases/RELEASE_014_WORKING.md)末节。0.1.14的Release构建/资源审计结果保留，已发布标签与资源不改写；新增修复尚未进入公开安装包。

**上一发布检查点：0.1.14已正式发布，公开更新及安装资源已核验（2026-10-13）**。固定源码`f1921c2cb9704b6641bb255be86c579b8b4ed542`经组织[Release macOS 38391912165](https://github.com/ansermail/anser/actions/runs/38391912165)全量检查/双架构/draft成功，于20:14:21（Asia/Shanghai）发布[0.1.14](https://github.com/ansermail/anser/releases/tag/v0.1.14)为latest。本轮包含打印ACL、账号侧栏/目录、草稿清空、通知直达邮件及正文图片/原生调试修复。290前端、321Rust通过（1独立性能项忽略）、30脚本、39IMAP与版本/格式/UI/生产/Pages隔离/diff通过，隐私核对通过；七资源/更新签名/两架构App/DMG及固定tag/匿名标准更新清单核验完成，两架构四份安装/更新文件公开下载字节一致。详情见[发布工作点](working/releases/RELEASE_014_WORKING.md)，实际正式安装/原位升级及Developer ID/公证继续独立待验收。此前“用户确认前不发布”的记录属于历史阶段，本次授权已完成发布。

**前一阶段：通知点击修复完成本地构建/安装与验证，等待用户验收（2026-10-13）**。新邮件通知绑定单封邮件，macOS设置页/隐藏/完全退出三种实际点击均直接进入目标正文；启动队列、草稿等待、精确单封已读、连续点击/迟到导航保护已接入。App及hook74项、Rust通知相关10项、桌面脚本30项和UI/生产/Pages隔离/格式检查通过。本地修复包已备份旧包后安装至`/Applications/雁信.app`，保留原存储标识/账号；系统冷启动的新安装二进制与仓库包一致、签名通过。详情/备份位置见 [通知点击工作点](working/features/NOTIFICATION_OPEN_WORKING.md)。真实新到达邮件未另发测试，非macOS点击路由未实现；正式全量发布门槛/Developer ID仍待后续。用户确认前不触发远程发布，公开仍0.1.13。

**前一阶段：最新本地修复包等待用户验收（2026-10-13）**。草稿清空本地入口/原生确认及虚构清空已通过，见 [草稿清空工作点](working/features/DRAFT_CLEAR_WORKING.md)。Gmail目录修复按用户要求保留原样“加载失败，重试”，具体阶段原因记录设置活动，已撤回侧栏告警卡与回退展示；完整LIST后直接关闭专用连接，避免等待LOGOUT误判失败。目录相关前端8项、完整network49项及UI/生产/格式检查通过，最终本地桌面包构建/签名通过并已启动，真实Gmail两次目录展开成功。之前间歇失败的原因尚未复现，后续依具体日志核对；收件箱421/所有邮件424共用421个ID，属于正常交集。详情见 [Gmail目录工作点](working/features/GMAIL_FOLDERS_WORKING.md)。用户确认前不触发远程发布，当前公开版仍0.1.13。

**前一阶段：本地修复包等待用户验收（2026-10-13）**。打印 ACL、账号留白/圆角/整行悬停、Gmail 分组展平及腾讯/QQ 分组误告警已修复；分组根目录不再直接收取，旧隔离来源保留。本轮前端9项、Rust目录/协议50项、桌面脚本30项及UI/生产构建/格式检查通过，桌面包已重建并启动。原生已看到 Gmail 同级系统目录、腾讯/QQ 分组告警消失；明暗悬停和展开前后宽度在共享界面演示预览中实测通过，原生自动点击因工具持续报告应用包变化而受阻，未扩充为原生交互验收。本地两次构建签名 DR 一致；正式升级钥匙串仍需 Developer ID 签名独立验收。详情见 [本地修复工作点](working/features/LOCAL_PRINT_014_WORKING.md)，用户确认前不触发远程流水线，当前公开版仍为 0.1.13。

**Developer ID Application 证书申请（2026-10-13，等待成员资格）**。用户登录后证书列表显示 Access Unavailable；账号主页显示 Join the Apple Developer Program / Enroll today，表明当前账号没有该开发者计划的证书访问资格。已打开官方入会页，页面要求在 iPhone、iPad 或 Mac 的 Apple Developer app 中继续；等待用户选择个人入会或加入已有组织团队并完成必要的身份/付款步骤。尚未创建证书、安装私钥或更改发布签名。接续见 [证书申请工作点](working/features/DEVELOPER_ID_WORKING.md)。

**前一关键节点：0.1.13 已发布（2026-10-13）**。固定源码 `887e297859938b640fd51104690f8be8c66a53f0` 经组织 [Release macOS 38334231416](https://github.com/ansermail/anser/actions/runs/38334231416) 完成全量检查、双架构构建与七资源审计，10:02:13（Asia/Shanghai）正式发布为 [v0.1.13](https://github.com/ansermail/anser/releases/tag/v0.1.13) latest。更新签名、公钥、App/DMG逐文件一致性及公开标准更新端点已核验；真实邮箱目录批量已读、macOS 系统打印、安装与原位升级待用户下载后验收，见 [发布工作点](working/releases/RELEASE_013_WORKING.md)。

**前一关键节点：0.1.12 已发布（2026-10-12）**。用户要求的富文本/正文图片和界面修复已从源码 `996738d82f5e55af5f0dddb13ddba9a5248a9d05` 通过组织 [Release macOS 38217856007](https://github.com/ansermail/anser/actions/runs/38217856007) 完成全量检查、双架构构建及资源审计，15:38:33（Asia/Shanghai）正式发布为 [v0.1.12](https://github.com/ansermail/anser/releases/tag/v0.1.12) 当时的 latest。七资源、更新签名、公钥、App/DMG一致性及公开标准更新端点逐字节核验通过；真实互发/草稿重开和原位升级由用户下载后继续验收，见 [发布工作点](working/releases/RELEASE_012_WORKING.md)。

**0.1.13 候选准备记录（历史）**。用户要求提交并触发远程流水线，随后补充邮件阅读页打印与所有账号文件夹右键标记已读；版本、说明、检查与远程发布均已完成，实际结果以上方最新关键节点及 [发布工作点](working/releases/RELEASE_013_WORKING.md) 为准。

**所有账号文件夹右键标记已读（2026-10-13，已发布）**。操作作用于文件夹本身并覆盖全部账号服务器文件夹与星标入口。旧候选的 Release macOS 38333548322 在检查阶段取消；新源码完成双架构发布。演示预览右键收件箱 2 封邮件及本机可信目录范围测试通过；真实邮箱批量操作尚未执行，见 [0.1.13 发布工作点](working/releases/RELEASE_013_WORKING.md)。

**账号目录展开（2026-10-12，已随 0.1.13 发布）**。账号名称/地址与箭头一样可展开或收起目录；展开时向服务器执行完整目录发现，加载期间只显示骨架屏，返回后一次展示完整结果，失败只显示重试入口。真实服务商目录验收仍待补。

**目录汇总/未读数/星标/已读（2026-10-12，已随 0.1.13 发布）**。有子目录的父项展示可信子目录邮件汇总，子项为精确目录；账号目录显示本机已同步可信来源的未读数与星标入口，文件夹及邮件行右键可标记已读。真实服务器数量可能与本地不同。

**Gmail 动态目录（2026-10-12，已随 0.1.13 发布）**。账号展开使用 IMAP `LIST` 动态发现向 IMAP 开放的系统目录与用户标签，并识别 Gmail `\Important`；网页侧栏显示/隐藏偏好不能仅从 IMAP `LIST` 获取，实际 Gmail 账号对照待验收。

**更早版本关键节点：0.1.11 已发布（2026-10-12）**。0.1.11 Alpha 已于 2026-10-12 08:55:48（Asia/Shanghai）正式发布为当时的 latest。源码 `652fad54779f330767b251b7acc23914ecdd29f4` 已合入组织 main；[Release38189306087](https://github.com/ansermail/anser/actions/runs/38189306087) 全量检查/双架构/draft 成功，[下载版本](https://github.com/ansermail/anser/releases/tag/v0.1.11)。本次云端 241 前端、305 Rust（1独立性能项忽略）、28桌面脚本、39 IMAP 及格式/UI/生产构建通过。七资源尺寸/摘要、完整说明/清单、更新签名、公钥、App 版本/架构/稳定标识/EML/许可/codesign/原生OAuth、DMG全部8文件与归档一致性已重新核验。发布前后资源未替换，标签指向固定源码，匿名标准更新端点逐字节等于本次清单，两架构更新包匿名下载字节一致、DMG HTTP200。首次公开查询短暂缓存0.1.10，随后标准端点已确认0.1.11；实际安装/原位升级未验证，Apple Developer ID/公证未完成。 已完成工作分支清理；该阶段后续从 VERIFICATION_011_WORKING.md 复杂边界/真实矩阵及 SAVE/SYNC/服务商/P1 接续。

**独立服务商事项：Microsoft OAuth 应用注册（2026-10-10）**。Anser 公共桌面客户端、组织/个人账号、`http://localhost/callback` 和 IMAP/POP/SMTP/offline_access 委托权限声明已配置；本机忽略配置（0600）和组织仓库 Secret 已同步，开发应用已重编译并载入配置。用户授权及 IMAP 连接验证通过，SMTP 535 尚未解决：当前仅有外部邮箱登录别名，且使用了企业发件配置，待添加实际 Outlook 地址并按个人预设重测。默认配置已随 0.1.9 双架构正式包发布并核对；装包通过不等于 SMTP/刷新验收通过。接续见 [Microsoft OAuth 工作点](working/features/MICROSOFT_OAUTH_WORKING.md)。

**前一阶段：Google OAuth Client 轮换（2026-10-10）**。已验证新 JSON 为桌面客户端，更新被忽略的 `.env.local`（0600）及组织仓库两项 Secrets；双架构原生发布步骤接入并检查同名配置。含新配置的 0.1.8/0.1.9 双架构包已核对发布，新客户端实际授权/刷新仍需独立验收；旧版本产物不变。下载抢占代码已完成，真实故障矩阵仍从 `SYNC_02B2_WORKING.md` 接续。

核查当前发布源码 `eb80fa4`（0.1.20），Issue #1 的发送、规则与统一未读工作已进入正式包；真实安装/原位升级、系统通知横幅与服务器规则动作仍待验收。下表按“尚需开发”“已实现但未完成真实验收”“已发布但未完整验收”区分；后文早期阶段的测试数量、未发布说明和下一步仅保留为历史，不覆盖此处及最新工作点。

| 类别                                | 剩余内容                                                                                                                                                                                                            | 接续入口/边界                                                                                                  |
| ----------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| 已实现，真实规模待验收              | FTS、日期/覆盖、两模式真分页与5000限制解除已随0.1.10发布；真实冷缓存/多Mac/并发负载规模验收待补                                                                                                                     | 所测单机合成Store五万条目标通过；真实矩阵不扩充为通过                                                          |
| 附件/快捷操作源码完成，部分实测待补 | 转发/选择/拖拽及五项快捷键已随0.1.11发布；双邮箱小附件、重启选择、用户拖入、原生回复/转发和定时取消通过；复杂焦点/窗口及拖拽边界待补，已正式发布                                                                    | VERIFICATION_011_WORKING.md / ATTACHMENTS_NEXT_WORKING.md / READ_SHORTCUTS_WORKING.md，真实大附件/故障矩阵保留 |
| 保存范围：补验与合并开发            | 所选目录数量/磁盘预算、引导与下载路径已实现；真实连接/按范围下载/完整目录发现待验收，相同完整内容安全合并恢复仍需开发                                                                                               | SAVE-01B2 / SAVE-02B，数量预算不等于实际保存通过                                                               |
| 尚需开发：同步与来源                | 旧隔离在线来源准确归属恢复、MOVE复杂冲突人工恢复；在途历史FETCH让出已实现，繁忙/睡眠等真实矩阵待补                                                                                                                  | SYNC-01A3B / SYNC-01B2B2B / SYNC-02B2；不猜来源，无UIDPLUS不删除回退                                           |
| 尚需开发：服务商与规则              | Gmail标签、域名自动发现、服务端规则永久删除与逐条件解释；Google/Microsoft原生配置已发布，但新授权/SMTP/刷新及审核独立待验收                                                                                         | 服务商工作点；已实现保存/saveFolder/在线正文规则不再列作待开发                                                 |
| 已实现，真实验收未完整              | 新账号保存范围下载；大附件、弱网/睡眠/强退恢复；真实外置盘/exFAT/磁盘满/只读权限；繁忙收件和长时间运行；无 MOVE 服务商与其他客户端标记回读                                                                          | SAVE-01B2、SAVE-02B、SYNC-02B2 及服务商矩阵；临时目录/合成协议通过不等于真机矩阵通过                           |
| 已实现，发送/桌面验收未完整         | SMTP 拒绝/断线/令牌到期、已发送上传、定时错过与睡眠退出；通知权限/专注模式、自启；多显示器/缩放和各 macOS 版本                                                                                                      | 已有双邮箱成功样本，不能扩大成所有故障或服务商通过                                                             |
| 发布/交付待办                       | 0.1.18 双架构发布、资源审计与 Tap 同步已完成；此前版本代理收发及原位升级已有用户验收，0.1.18 安装/升级仍待验证，默认 EML 冷启动/多 Mac、旧个人仓库客户端迁移与服务商支持矩阵仍待补；Developer ID/公证按用户决定不做 | 保持现有更新密钥；公开 App 为 ad hoc 签名，固定自签证书及其升级/钥匙串表现尚未验收                             |
| 已发布，真实验收待补                | 在途FETCH让出、IDLE/NOOP/补查、Google/Microsoft编译配置、已发送副本保护                                                                                                                                             | 已随0.1.8至0.1.10发布并核验装包；真实繁忙/其他服务商/刷新和失败矩阵不扩充为通过                                |
| P1 后续增强                         | 邮件模板、分别发送/优先级、标签/常用文件夹、保存搜索/服务端搜索、Contacts/CardDAV、加密/计划备份、更多企业预设/别名/代理、带宽/能耗控制                                                                             | 邮件签名、本机定时发送及存档路径迁移已实现；草稿/计划/待发队列仍不在存档备份中                                 |

0.1.12 源码提交、组织远程流水线、资源审计与正式发布已完成，见 RELEASE_012_WORKING.md；富文本原生图片/草稿/互发矩阵由用户下载后继续验收，入口仍为 RICH_BODY_WORKING.md。0.1.11 已完成远程发版和源码清理。后续优先接 SAVE-01B2 保存范围真实验收、SYNC-02B2 繁忙/网络睡眠矩阵，以及 VERIFICATION_011_WORKING.md 当前边界。安全合并/来源恢复/MOVE复杂冲突、本地单封与选中项永久清理/清空废纸篓、服务商与P1仍需开发；正式安装与升级安排独立验收。

## 历史执行检查点（截至 2026-10-24）

- **2026-10-24 当前发布入口**：0.1.27 已正式发布。固定源码 `f176bfe4fab0a64380fc1b54ea94c9670e4277b6`，注释标签与源码一致。多格式本地导入、原件导出、无选择器的系统关联开关、三态主题、存档按钮对齐及本地文件夹右键管理已通过原生复核；删除本地导入文件夹会永久移除其中本地邮件记录、分类、来源关系及仅由这些邮件引用的原件，共享原件保留，不发送服务器删除命令。Checks、Preview Pages、Release macOS、七资源审计、匿名公开下载、标准 latest、Homebrew 同步与幂等均通过，Issue #3 已回复关闭；新版安装/默认双击/冷启动、应用内原位升级及 Intel 实机仍未验证。详细入口见 [0.1.27 发布工作点](working/releases/RELEASE_0_1_27_WORKING.md)。

- **2026-10-22 当前入口：0.1.25 发布及 Homebrew 完成**。源码、云端构建、七资源、公开发布及配方同步通过；记录与剩余真实场景边界见 [发布工作点](working/releases/RELEASE_0_1_25_WORKING.md)。下方入口为历史。

- **2026-10-22 当前入口：阅读布局本地核对完成，通知真实横幅点击待复验**。85 项相关回归、生产构建与浏览器/原生长对话阅读核对通过，详情见顶部及 [阅读工作点](working/features/READING_LAYOUT_WORKING.md)。下一步由实际系统通知点击复验绑定的单封 ID 与开头位置；若仍不一致，从原生通知 token、前端选中 ID 与正文滚动位置逐层查证，不能改成按主题猜最新邮件。此前 0.1.24 发布证据不代表本次修改已发布。

- **2026-10-16 当前入口：0.1.18 发布完成**。源码 `71224095b21aefea3f59d2cc89c23a87a85fb86d` 已固定发布；远程 Checks/Pages/双架构与草稿全成功，七资源、签名、包内配置、公开下载及标准更新地址匹配，Homebrew 已同步。正式包实际安装/升级待用户核对，其他功能边界从下表继续。见 [发布工作点](working/releases/RELEASE_0_1_18_WORKING.md)，下方为历史。

- **2026-10-16 当前入口：翻译修复原邮件验证完成**。前端 335、Rust 348/1 忽略及构建/格式/浏览器 DOM 通过；系统授权完成后，原生同一封邮件两批真实模型请求成功并显示 102/102。保留开发预览给用户核对，未提交/发布；历史返回的唯一子原因不可复盘，其他模型/邮件矩阵未扩充通过。详见 [翻译工作点](working/features/TRANSLATION_WORKING.md)。下方为历史阶段。

- **2026-10-15 当前入口：0.1.17 正式发布与 Homebrew 同步完成**。源码 `7312e5c`、Release macOS 双架构与全量检查成功，七资源/签名/装包/标准更新端点及公开下载核验通过；测试期限修复 `bc383b4` 的新 Checks / Pages 成功。Tap `6f4bb790b3e0d5d199498d69853241205725b240` 已公开，配方与下载检查通过。0.1.17 实际安装/原位升级仍待用户验证，不扩充此前版本验收；Developer ID/公证按用户决定不做。当前交付入口见 [发布工作点](working/releases/RELEASE_0_1_17_WORKING.md)，功能剩余边界见下表；下方阶段入口均为历史。

- **2026-10-15 当前入口：翻译最近活动已完成开发预览验证**。正文批次与连接测试结果接入既有本地日志并立即刷新，区分缓存/模型来源并记录数量及耗时，不存正文/译文/地址/凭据。前端相关 82 项、Rust 翻译 13 项及生产/Pages/UI/格式检查通过，原生固定测试已看到成功活动记录。开发预览停留设置活动区；未发真实邮件/改配置/提交/安装新包/发版。前一阶段 X 占位图、按钮双语、模型连接及左右配置验收保留，见 [翻译工作点](working/features/TRANSLATION_WORKING.md) 与 [图片工作点](working/features/MAIL_IMAGES_DEBUG_WORKING.md)。下方较早“当前入口”为历史阶段，不覆盖本项。

- **2026-10-15 前一入口：图片代理修复已本地验证**。`/Applications/雁信.app` 已包含通用图片代理修复并停留在恢复的原邮件动图处；原件和账号配置保留。本轮全量测试/生产构建与稳定签名核验通过。等待用户核对本地效果；公开 Release/Homebrew 仍为原 0.1.16，本地修复及先前中文打印源码未提交或发布。详情见 [图片诊断工作点](working/features/MAIL_IMAGES_DEBUG_WORKING.md)。

- **2026-10-15 当前入口**：Homebrew Tap 的公开配方、双架构下载校验和 arm64 临时目录安装/卸载已验证；README 与维护文档同步。此渠道复用公开 0.1.16，不包含本机尚未提交的中文打印修复。后续正式桌面发版公开后按 [Homebrew 分发说明](HOMEBREW.md) 同步配方，原功能待办按下方工作点继续。

- **2026-10-14 当前入口**：0.1.16 已发布；本地中文打印面板修复已重建、覆盖安装，原生显示与用户反馈通过，源码尚未提交/远程发布。用户反馈全局代理真实收发和正式包原位升级已通过；OAuth 刷新仍待独立验收。Developer ID/公证申请按用户决定终止，沿用项目自有更新签名，正式 App 固定自签名身份尚未接入。下面标注“准备中”“未发布”的 0.1.15/0.1.13 等条目均是历史阶段状态，以本项和顶部当前检查点为准。

- **0.1.15 全局代理远程发版（2026-10-14，准备中）**：用户已授权提交与启动远程流水线；版本与说明准备中，真实代理收发/OAuth 刷新未验收。固定源码、全量检查、双架构草稿、资源审计和正式发布结果依次记录在 [0.1.15 发布工作点](working/releases/RELEASE_015_WORKING.md)。公开 latest 在核验发布前仍为 0.1.14。

- **全局网络代理本地测试包（2026-10-14，等待用户验收）**：全局 SOCKS5/HTTP/HTTPS 代理源码与设置界面已实现；`npm run desktop:build` 生成 arm64 `0.1.14` 本地包，Apple Development 签名与严格校验通过，已覆盖安装并启动 `/Applications/雁信.app`。旧 ad hoc 包保存在 `/Volumes/Others/yanxin-local-backups/2026-10-14-proxy-preinstall/`。真实代理下的收取、发送和 OAuth 刷新仍待用户测试，正式发布未开始；细节及后续入口见 [代理工作点](working/features/PROXY_WORKING.md)。以下旧阶段条目保留历史发生时的状态，不代表当前发布状态。

- **0.1.13 打印与发版（2026-10-12，进行中）**：阅读页在星标与删除之间增加单封打印入口，文字化邮件头/附件清单及净化后的正文进入临时打印 DOM，应用侧栏与列表不打印。2 项专项测试及隔离浏览器演示点击通过；浏览器生成的 PDF 文本仅有当前邮件头和正文，未验证 macOS 原生打印对话框。版本/说明已准备；本机 262 项前端、309 项 Rust（1 独立性能项忽略）、28 项桌面脚本、39 项 IMAP 解析器，UI/格式/生产及 Pages 构建、发布文件检查、cargo fmt 与 diff 检查通过。提交/推送、GitHub 双架构构建/草稿、资源审计与正式发布仍按 RELEASE_013_WORKING.md 顺序执行。原生 QQ/企业/Gmail 目录、真实安装与升级仍待用户下载后验收。

- **Gmail 动态目录与重要邮件（2026-10-12，源码完成，未发布）**：现有 `account_folders` 每次展开通过 IMAP `LIST` 返回目录，不硬编码 Gmail 截图中的标签；本轮增加 `\Important` 角色、中文“重要邮件”及排序图标，保留 `[Gmail]/Important` 原始协议路径，缺少特殊用途标记时只对 Gmail 系统目录按名称回退，避免把其他服务商的个人“Important”文件夹误认。Gmail `LIST` 合成响应测试确认系统目录与任意用户标签都能被发现，前端树测试确认原始层级/路径；相关前端 6 项通过，Rust 全量 309 项通过/1 手动性能项忽略，随后限定名称回退的改动有 4 项目录专项通过；`npm run check:ui`、`npm run build`、`cargo fmt --check`、`npm run format:check` 与 `git diff --check` 通过。Gmail 网页侧栏隐藏状态、类别标签的网页展示规则需 Gmail API 元数据，当前未实现；真实账号和原生预览尚未核对，既有账号及邮件未修改。

- **目录汇总/未读数/星标/已读（2026-10-12，源码完成，未发布）**：当前在 main 上接续本地提交 `1a23965`；`src-tauri` 增加按服务器分隔符限定的父目录查询和可信来源未读统计，同一邮件跨子目录在父项去重，账号星标未读独立统计。前端在父项展示自身与子目录邮件，子项只看自身；隔离父项不自动收取，无子目录的隔离“其他文件夹”占位隐藏，每个账号提供星标入口，右键邮件复用持久已读操作。用户确定数字口径为未读数；当前统计仅覆盖本机已同步可信来源，不能当作 QQ 网页的服务器实时总数。新增 App 交互与 Rust 分页/去重回归；相关前端 71 项、Rust 全量 308 项通过/1 手动性能项忽略，`npm run check:ui`、`npm run build`、`cargo fmt --check`、`npm run format:check` 与 `git diff --check` 通过。隔离浏览器演示中已点击账号并核对星标入口与未读数，截图接口超时；原生预览受正在运行的安装版单实例拦截，真实 QQ/企业邮箱目录与计数、正式发布均未验证。既有真实邮箱与原件未因本轮测试修改，当前测试使用虚构内存/临时数据库。

- **账号目录展开与加载修复（2026-10-12，源码完成待发布）**：`src/App.tsx` 将账号名称/地址按钮组合为 shadcn CollapsibleTrigger，点击时保留切换账号邮件的行为并展开/收起目录；每次展开调用 `account_folders` 完整发现，加载期间隐藏所有目录，只显示骨架屏；成功后用该次响应展示目录，失败仅留重试。新发现结果同时用于隔离判断与目录标题，避免旧快照覆盖后误触发隔离目录补收。`src/App.test.tsx` 新增缓存目录、待返回、完成结果和账号行收起回归；完整 App 60 项首次执行 59 通过、1 项因 Radix 收起容器保留 `hidden` 属性而断言错误，修正后该项及原有目录筛选/隔离共 3 项重跑通过。`npm run check:ui`、`npm run build`、`npm run format:check` 和 `git diff --check` 通过。隔离浏览器示例预览已实际点击账号行确认展开后显示 3 个目录、再次点击收起且可见目录归零；真实原生预览被当前正在运行的安装版单实例拦截，未动该窗口，也未验证真实服务器加载时序。后续仍需原生真实账号验收与新版发布；用户下载的 0.1.12 不含本次修复。

- **0.1.12 正式交付（2026-10-12）**：固定源码 `996738d82f5e55af5f0dddb13ddba9a5248a9d05` 已合入组织 main；[Release macOS 38217856007](https://github.com/ansermail/anser/actions/runs/38217856007) 的 check、双架构和 draft 全部成功，15:38:33（Asia/Shanghai）发布 [v0.1.12](https://github.com/ansermail/anser/releases/tag/v0.1.12) 为 latest。七资源/更新签名/版本架构/完整App签名/许可/EML/原生OAuth及DMG与归档逐文件一致通过；标签固定源码、发布前后草稿身份/说明/资源ID及摘要不变，匿名标准更新端点已逐字节等于0.1.12清单，两架构公开DMG和更新归档等于审计资源。真实安装/原位升级、图片粘贴/拖拽、草稿重开与完整富文本互发待用户下载后验收；Apple Developer ID/公证未完成。详情见 RELEASE_012_WORKING.md。

- **0.1.12 发布候选准备（发布前历史，2026-10-12）**：本轮范围为当前富文本/正文图片工作、此前图片菜单/选区修复和更新说明 Markdown；五处版本同步为 0.1.12，发布说明已准备。本机前端255项、Rust307项通过/1独立性能项忽略、桌面脚本28项、IMAP解析器39项、UI/格式/生产及Pages构建通过；提交/推送、GitHub 检查、双架构资源、公开端点和正式发布仍按 RELEASE_012_WORKING.md 顺序核验，不提前标记完成。真实富文本互发/草稿重开、原位更新及 Apple Developer ID/公证仍待验收。

- **更新说明 Markdown 显示（2026-10-12）**：更新弹窗原将 updater 的 `body` 作为纯文本输出，现接入项目已有的 marked/DOMPurify，按 Markdown 显示标题、列表、代码、表格、链接及 HTTPS 图片；HTML 受限净化，桌面外链经 `open_mail_link` 并在失败时反馈。更新交互测试12项、`npm run check:ui`、`npm run build`、`npm run build:preview`、`npm run format:check` 和 `git diff --check` 通过；浏览器虚构示例页临时展示同一渲染产物，DOM 确认标题/列表/表格和列表标记样式，截图接口超时，未声称像素视觉验收。真实更新包正文和正式原位升级未验收，源码现已随 0.1.12 提交并发布。继续入口为 RICH_BODY_WORKING.md 的图片/草稿/互发矩阵及独立正式升级验收。

- **正文图片内部文字误选（2026-10-12）**：仅对富文本编辑器图片禁用 WebKit 图片内识字选区，保留正文文字选择及图片右键尺寸菜单。原生预览 `⌘A` 核对图片前后正文可选，图片内文字不再独立高亮；右键菜单仍正常，现有草稿内容未改、未发信。相关7项测试、UI/格式/diff、生产及 Pages 构建通过；源码现已随 0.1.12 提交并发布。原图已有的蓝色高亮像素不由 CSS 消除，接续 RICH_BODY_WORKING.md。

- **全局选中文字对比度（2026-10-12）**：修正主文档 `::selection` 的浅底/浅字冲突，统一使用明暗主题语义色对；浏览器演示页8组数字输入/文本域/富文本/普通文本计算样式对比度为浅色17.2:1、深色14.2:1，实际搜索/收件人/主题/富文本控件计算色一致。原生尺寸框宽度数字 `⌘A` 实绘确认深底浅字可读，取消对话框后草稿尺寸/内容未改；源码现已随 0.1.12 提交并发布。工作点见 RICH_BODY_WORKING.md，剩余图片/草稿/互发矩阵继续保留。

- **图片右键菜单文字（2026-10-12）**：富文本分支去掉“调整图片尺寸”菜单项源码自带的末尾省略号，两项均完整显示六字；相关4项交互测试、`npm run check:ui`、`npm run build`、`npm run format:check`、`git diff --check` 通过，原生开发预览右键虚构图片的实际绘制与可访问树核对通过。仅修正文案，草稿未改、邮件未发；源码现已随 0.1.12 提交并发布，继续入口为 RICH_BODY_WORKING.md 的图片/草稿/互发矩阵。

- **英文字体补充（2026-10-12）**：富文本工作分支新增 Arial、Helvetica、Times New Roman、Georgia、Verdana、Tahoma、Trebuchet MS、Courier New；字体菜单按中文/英文分组，限高滚动且完整显示名称。18项相关前端、UI/生产构建通过；原生预览看到两组及全部英文选项，Arial选择/焦点返回/选中回显通过，实际收件端字体仍待验收。已随 0.1.12 提交并发布，继续入口仍为 RICH_BODY_WORKING.md。

- **富文本正文与紧凑工具条阶段（发布前历史，2026-10-12）**：`codex/rich-body-images` 从 main/a030672 接续，当时源码未提交、正式 latest 为0.1.11；现已随0.1.12正式发布。完整写信默认富文本；官方 Tiptap 3.31.3 扩展接入正文图片、中英文13字体/pt字号及 Simple Editor 格式、查找替换。工具条单行图标，标题/列表/字体/字号通过紧凑 shadcn 菜单选择，悬停提示当前选项；窄区横向滚动，字号菜单限高，查找替换紧凑布局。249前端全量通过；随后密度调整的8项相关回归、UI、生产/Pages构建通过；后端307通过/1独立性能项忽略。浏览器实际字体/字号、高亮/对齐、替换与620px单行布局通过；稳定原生预览确认单行、字号菜单及虚构PNG插入/保存草稿。原生图片粘贴/跨窗口拖拽、图片草稿重开、完整格式真实互发及不同客户端显示尚未验收，不能按自动测试扩大为通过。具体文件/命令/限制/下一入口见 [富文本工作点](working/features/RICH_BODY_WORKING.md)。其他服务商/硬件待办不因本次发布而缩减。

- **0.1.11 正式交付完成（2026-10-12）**：0.1.11 Alpha 已于 2026-10-12 08:55:48（Asia/Shanghai）正式发布为 latest。源码 `652fad54779f330767b251b7acc23914ecdd29f4` 已合入组织 main；[Release38189306087](https://github.com/ansermail/anser/actions/runs/38189306087) 全量检查/双架构/draft 成功，[下载版本](https://github.com/ansermail/anser/releases/tag/v0.1.11)。本次云端 241 前端、305 Rust（1独立性能项忽略）、28桌面脚本、39 IMAP 及格式/UI/生产构建通过。七资源尺寸/摘要、完整说明/清单、更新签名、公钥、App 版本/架构/稳定标识/EML/许可/codesign/原生OAuth、DMG全部8文件与归档一致性已重新核验。发布前后资源未替换，标签指向固定源码，匿名标准更新端点逐字节等于本次清单，两架构更新包匿名下载字节一致、DMG HTTP200。首次公开查询短暂缓存0.1.10，随后标准端点已确认0.1.11；实际安装/原位升级未验证，Apple Developer ID/公证未完成。 Checks38189305730及Pages38189305785也成功。确认合入后清理本地/远端附件分支及远端快捷操作旧分支，该发布阶段清理后只保留main；当前已另建富文本工作分支。接续 RELEASE_011_WORKING.md / VERIFICATION_011_WORKING.md；以下候选/准备/失败均为历史。

- **0.1.11 正式发布准备（2026-10-12）**：用户授权提交并远程发版。已核对组织仓库、干净工作树、main 为当前分支祖先；0.1.11 仍为草稿且无标签。附件/快捷操作、筛选和 Status 修复及发布保护已完成所记录核心验收；正式说明去除候选过程，合入 main 后固定新源重新执行 GitHub 全量门槛、双架构构建与七资源审计，再发布。此前候选审计不代替新源审计；实际安装/原位升级及复杂故障、SAVE/SYNC/服务商/P1 仍待完成。接续 RELEASE_011_WORKING.md。

- **最新0.1.11候选云端/资源核验完成（2026-10-11）**：源码fdc10499ab8752516cf4f2abdd26bcebfa042fc6 / Release38150754149的check/双架构/draft均成功，草稿409574987更新目标与完整说明（含末尾LF）。七资源摘要/尺寸/清单/更新签名、App版本架构/稳定标识/EML/全codesign/许可/原生OAuth、两DMG全部8文件一致性通过；审计后目标/说明/资源ID及摘要不变，匿名latest逐字节保持0.1.10。241前端/305Rust（1ignore）/28脚本/39IMAP及本机构建门槛、五项原生组合/标记恢复、计划取消及A/B收件字节、用户拖入已补验。尚未正式合main或发布、未安装/原位更新；下一入口RELEASE_011_WORKING.md / VERIFICATION_011_WORKING.md，复杂边界和所有SAVE/SYNC/服务商/P1仍待补。下方进行中/失败记录是当时状态，不能覆盖此处。

- **LF修复后新固定运行进行中（2026-10-11）**：fdc10499ab8752516cf4f2abdd26bcebfa042fc6已推送组织分支，Release38150754149的event/headSha一致，check成功、双架构构建中；28脚本包括真实生成/消费说明LF回归及格式通过，应用源码仍包含已原生确认的Status/快捷键/附件等。该运行接替已失败38149322470，未因超时重复触发。新审计入口RELEASE_011_WORKING.md，尚不算草稿/资源或正式发布通过；公开仍0.1.10，未完分类VERIFICATION_011_WORKING.md。

- **首次新候选汇总失败及修复（2026-10-11）**：751669c/38149322470的check与双架构成功，draft在GitHub写入前停止；生产清单保留说明最后LF，而新消费者trim，错误判断不一致。现在保留完整源码说明，9项保护中的资源测试直接串接生产manifest生成/消费（含最后LF），28脚本/格式/diff通过。真实查询确认草稿仍旧2786ec7/7资源，正式0.1.10未覆盖；需新固定提交/运行验证汇总及重新审计。双架构成功不等于草稿成功；当前B接收另存23字节也已逐字节通过，双向字节均完成，未完清单VERIFICATION_011_WORKING.md。

- **修复后0.1.11远程重建进行中（2026-10-11）**：751669c506c82738a7f5068fd75edc527e67be03已推送，固定Release38149322470的event/headSha一致，未重复触发；check成功、两架构构建中。241前端/305Rust（1ignore）/28脚本/39IMAP及两种构建/格式/版本通过；原生五项组合/标记恢复、计划取消与A/B双向附件字节已补验，用户确认系统拖入。待完成后重新审计目标/说明及七资源，公开latest仍0.1.10；入口RELEASE_011_WORKING.md，未完清单VERIFICATION_011_WORKING.md，源码/回归/样本/云端/正式发布分开。

- **五项原生快捷键补验完成（2026-10-11）**：⌘R/⌘⇧R/⌘⇧F只打开自己的联调草稿，主题内⌘N保持原草稿。QQ的A样本⌘⇧L置星/恢复、⌘⇧U置未读/恢复已读；只读持久快照确认最终原标记恢复且企业邮副本不变，无SMTP提交。正文仍加载或构建HMR重置时按键被保护忽略，等就绪后实际重测，不冒充此前动作通过。三份未发送测试草稿保留，详细入口VERIFICATION_011_WORKING.md；当前只剩复杂焦点/窗口/缩放矩阵，继续固定新源远程构建。

- **HTML窄表头排版修复（2026-10-11）**：GitHub通知Status逐字竖排。同类原件的列宽24px/Job100%/Annotations nowrap保留，邮件自身无全局任意换行；根因是正文注入overflow-wrap:anywhere，使表格min-content缩至单字。默认改break-word，保留作者样式优先、净化/CSP/链接隔离，MIME不改。虚构模板用实际修复前/后函数在340/640/1000px对照：Status原样及修复后66.67px/1行，修复前26.49px/6行；修复后长URL换行且scrollWidth等于视口。已打开截图中的同一原生邮件，Status/Job/Annotations正常横排；截图仅工具内查看，TaskSpace17结束。84相关及241完整前端、UI/生产/Pages隔离/格式/diff通过；Rust/脚本/IMAP沿用本轮前段实际305/28/39，未改后端。修复也需进入新固定候选，正式仍0.1.10。

- **未完成清单核查与补验（2026-10-11）**：用户确认拖入附件、⌘R回复及主题内⌘N保留草稿；代理稳定开发实例确认回复/转发，实际提交远期计划后立即取消，恢复两份同名附件[选中,未选]及独立归属。只读核对A收到的23/40字节附件副本逐字节/散列等于生成原文件，计划cancelled，无本轮SMTP提交。修复草稿重建只替换资源却保留旧源码/说明，新增release-draft与9项保护回归；真实只读GitHub查询验证正式/草稿分辨及无标签。240前端、305Rust/1ignore、28脚本、39IMAP、UI/生产/Pages隔离/格式/版本/diff通过。两份测试草稿保留，不删除真实邮件或迁存档；下一固定新源重建候选。复杂焦点/窗口及拖拽边界/B接收字节/故障矩阵及未开发范围见 VERIFICATION_011_WORKING.md。旧“工具不可用/未确认”记录为当时状态，以本节最新证据为准。

- **用户修复：筛选“全部字段”菜单被遮挡（2026-10-11）**：Popover 原自定义z=60高于Select的50，浏览器复现“全部字段/主题/发件人”位于父面板下方。统一基础Popover回shadcn默认z-50，保留Portal顺序，未在业务组件加层级覆盖。模态Select使父层pointer-events失效，因此最初普通命中检测假阳性；同步临时恢复父层命中资格、检测后finally恢复原样，确认修复前3项被覆盖、修复后全部5项都在Select上层，并实际选择“发件人”成功。筛选内日期弹层和写信Dialog内定时日期也实际确认在父层上方；虚构空白草稿舍弃，TaskSpace16结束。相关75项（App/日期/收件人/写信含定时）、UI/生产/Pages隔离/格式/diff通过；没有Rust/真实邮件操作，已恢复的开发预览通过HMR载入。此修复仍不在固定2786ec7候选资源内，正式发布/未完成矩阵不变。

- **用户 UI 调整：时间范围归入筛选（2026-10-11）**：开发根 codex/compose-attachments 新增 MailFilters，以 shadcn Popover/Checkbox/Select/Field 组合星标、附件、搜索字段与已有 Calendar 日期入口；列表顶部删除独立日期行，无正文范围说明时不保留空白占位。日期也计入筛选启用状态，清除日期保留其他条件。2项 App 嵌套弹层/组合条件回归与相关63项、UI/生产/Pages隔离/Prettier/diff通过。纯虚构静态预览确认日期入口只在筛选中、选择显示日期与启用提示；小窗口首次发现日历顶部裁切，增加可用高度/滚动后日历 y=29.35、height=405.65 全部在862px视口内。截图接口超时、窗口CDP返回无内容，未取得像素截图，不冒充完整原生视觉验收；原生控制工具仍不可用，当前稳定预览通过HMR载入。此变更未包含已审计2786ec7候选包，重建仍须先修正草稿源码目标/说明保护；未改变正式0.1.10或已生成候选资源，其他未完范围保留。

  浏览器补验：等待 Radix 退出动画结束后确认“应用筛选”关闭日历、清除日期恢复“不限时间”/图标未启用，再按 Escape 关闭父筛选；顶部无日期入口。首次即时检查仍看见退出动画中的 DOM，不能将它误判为未关闭；已使用元素隐藏条件完成实测。纯虚构 TaskSpace14/15均结束，4177辅助服务器随后停止；本轮没有真实收发、文件操作或 Rust 改动。

- **0.1.11 候选构建与资源已验证（2026-10-11）**：源码2786ec746a9ad81677a98affff9be4a0d471eea9，组织工作分支codex/mail-shortcuts；[Release38128874078](https://github.com/ansermail/anser/actions/runs/38128874078)的check/双架构/draft全部成功，固定headSha/event与草稿ID409574987核对；七资源摘要/更新签名/版本架构/全codesign/许可/EML/原生OAuth和DMG全部8文件一致性通过。发布版本下238前端、305Rust/1ignore、19脚本、39IMAP及两种构建/UI/格式/版本/diff门槛实际重跑通过；开发根已FF并恢复稳定0.1.11预览，开发Info无版本字段，不冒充正式包版本验收。原生拖拽/快捷键仍待人工结果，未合正式main、未发布，公开latest清单逐字节保持0.1.10。若改源码重建草稿，先处理流水线旧target_commitish/notes保护，不能混源码与产物；接续 RELEASE_011_WORKING.md / READ_SHORTCUTS_WORKING.md，其他 SAVE/SYNC/服务商/安装/P1未完范围完整保留。

- **READ-01B2B1 快捷操作（2026-10-11，源码7371ad4）**：从附件2336663接入 ⌘R/⌘⇧R/⌘⇧F/⌘⇧U/⌘⇧L，复用现有草稿、收件人、原附件快照及单封标记/撤销。输入/IME/重复/弹层/菜单、多选、切正文/搜索旧结果、异步写入和现有草稿保护已覆盖。新增9项、完整238前端及UI/生产/Pages/格式/diff通过；纯虚构静态预览实际回复/编辑内新建保护/Tooltip/星标恢复/菜单通过，原生实际键盘待验收。源码已合开发根 `/Volumes/Others/mail` / codex/compose-attachments；干净托管工作树归档、本地已合并快捷键分支删除，远端分支保留为固定候选入口。接续 READ_SHORTCUTS_WORKING.md，0.1.11云端候选已验证但正式仍0.1.10。

- **用户问题复核：时间倒序与圆点（2026-10-11）**：核对当前附件分支 75622b4，排序/未读修复已存在并随 0.1.9 发布，本轮未重复改业务代码。稳定开发预览 QQ 对话列表实际确认 2026/10/10 19:53:37→19:49:54→19:48:12→16:49:55；主题前黑点为未读，账号前彩色点为所属账号，长标题的未读点固定宽度。`npm test -- src/App.test.tsx src/lib/conversations.test.ts` 50 项通过；跨时区排序专项 1 项、`paging::tests` 9 项通过/1 性能门槛忽略。本轮未重新构建或发布，原件与日期不变；附件主线继续从下方 ATTACH-01 工作点接续。

- **当前主线 ATTACH-01（2026-10-11，codex/compose-attachments）**：管理附件/完整源hash/租约、字节与类型保持、选择/计划取消恢复/清理和拖拽代码已实现。授权双邮箱 A/B 已各发送一次并实际收取，2/1 冻结附件字节一致，B 草稿重启保留选择，收件端显示一份23字节附件；发送后草稿页旧卡片已修复为代际读取刷新。完整229前端、305Rust/1ignore、19脚本、39IMAP与两种构建/格式通过；嵌套FieldSet布局修复后相关61项/构建与虚构1000/1280px视觉核对通过。系统跨窗口拖拽自动化未得到添加结果，已请用户在保留的空白窗口拖入小文件确认；原生计划取消/收到的附件逐字节/真实大附件及故障矩阵仍待补。未发布，latest仍0.1.10。下一按ATTACHMENTS_NEXT_WORKING.md补实际拖拽并完整门槛后远程0.1.11；独立工作树可接快捷操作，其他SAVE/SYNC/服务商/正式升级/P1不缩减。

- **历史发布与接续（2026-10-11）**：0.1.10/fa6bb6e/38104135660已核验发布，公开清单/标签/下载链接正确，本地/远端search-scale分支清理完成；main工作成果完整。下一附件阶段尚未实施，入口ATTACHMENTS_NEXT_WORKING.md；SEARCH真实规模、SAVE/SYNC/服务商/正式升级及P1矩阵继续保留，不将本节点发布视作整体完成。

- **阶段记录 PAGING-02/0.1.10（2026-10-11，codex/search-scale）**：FTS/两模式固定页与前端cursor、锚点阅读、shadcn日期/正文覆盖、无变化刷新尾页保持、schema3统计索引已接入。单机五万条Release真实Store目标所测范围通过（逐封291ms、对话冷图1051ms、正文两字最慢748ms）；OS缓存不清空、多Mac/真实负载未验收。原生200→400页加载与纯虚构Pages日期/范围通过，最终全量门槛/合并/远程构建待写回RELEASE_010_WORKING.md。公开最新仍0.1.9；后续附件体验与SAVE/SYNC/服务商/正式升级/P1完整未完范围保留。

- **阶段记录 PAGING-01（2026-10-10，codex/search-scale）**：逐封/对话SQL固定页、图/查询版本拆分、同WAL快照元数据、游标reset、日期/正文覆盖字段和远距离阅读邻居IPC已接入；297Rust全量（9专项含6103条双模式、并发与5000后seek）、check/格式/diff通过。前端仍为旧snapshot/累计5000，尚未解除界面限制、加时间控件或验收五万封指标；未发布。下一步按SEARCH_SCALE_WORKING.md接api/App的cursor与邻居、shadcn日期/覆盖提示，再完整门槛合并/构建。

- **阶段记录 SEARCH-01（2026-10-10，codex/search-scale）**：事务全文候选/typed检索投影、旧数据迁移/缺索引恢复、短词与NUL回退和可信来源边界已接入；288 Rust全量（含5专项）及原生C/D标题搜索、cargo fmt/diff通过，尚未发布。本阶段仍保留全匹配反序列化和5000前缀限制，不声明分页完成。下一步从 SEARCH_SCALE_WORKING.md 接 SQL 对话成员/页游标、前端/时间/覆盖提示及五万封产品测量，再完整门槛合并/远程构建。

- **当前主线关键节点（2026-10-10）**：0.1.9 本机/云端完整门槛与授权双邮箱 C/D 样本已核对，已于 20:22:33 正式发布，源码 220f4cc / Actions 38051136526；代码、真实样本、构建和发布分开记录，接续 RELEASE_019_WORKING.md，搜索入口 SEARCH_SCALE_WORKING.md。Microsoft SMTP 等独立未完成项保持。

- **当前用户修复：列表时间与未读标识（2026-10-10）**：修复原生 SQL 直接比较带时区日期字符串导致的错序，按时间瞬间倒序、同时间按 ID 稳定排列、未知时间置后，再对话汇总和截取；对话阅读同样改按实际时间正序，不修改日期/MIME 原件。长标题增加独立省略区域，未读点固定宽度，补充未读/账号颜色说明。46 项前端相关回归、1 项跨时区/分页/原件保护专项、4 项既有对话 Rust 回归、UI/生产构建、格式与 diff 检查通过。开发原生界面已确认 19:53:37→19:49:54→19:48:12→16:49:55 倒序；虚构浏览器示例长标题下未读点 5×5px、标题正确省略，已读无未读点。该修复随后纳入 220f4cc / 0.1.9，并已完成云端构建和发布；SENT/IDLE 与 Microsoft 各自的真实场景限制继续保留。

- **Microsoft OAuth（2026-10-10，注册和配置已完成）**：Anser 已创建，支持组织及个人账号，移动和桌面平台回调 `http://localhost/callback`；当前目录通过 Microsoft Graph 入口保存四项委托权限声明，未授予全租户管理员同意。Client ID 已写入本机忽略配置与组织仓库 Secret，Release 接线与文档本轮提交；用户随后要求编译，已通过稳定启动器重新启动 0.1.9 开发版，二进制内微软配置和签名核验通过。当前授权码+PKCE 不需额外开启其他公共客户端 fallback 流。用户随后授权及 IMAP 连接验证通过，SMTP 返回 535；已确认个人账号仅有外部邮箱登录名且选用了企业 SMTP 配置，等待用户添加实际 Outlook 地址并按个人预设重测。含微软配置的云端包已随 0.1.9 核对发布；真实收发/刷新、发布者验证仍未验收，接续见 `MICROSOFT_OAUTH_WORKING.md`。

- **最新发布（2026-10-10：0.1.7 Alpha）**：已从 1de47d7 完成 GitHub 双架构构建与正式发布。[Release macOS 38017514986](https://github.com/ansermail/anser/actions/runs/38017514986) 全部成功；2026-10-10 10:59:30（Asia/Shanghai）发布 [0.1.7](https://github.com/ansermail/anser/releases/tag/v0.1.7) 为 latest。七份资源大小/SHA-256、两份更新签名、版本/架构/EML 声明、完整 codesign、DMG 与更新包二进制一致性通过；匿名公开 latest.json 逐字节匹配，更新资源链接 HTTP200，标签指向 1de47d7。源码后续 e2f7cf6 的 SYNC 下载边界让出未纳入此包。实际安装/原位更新、在途下载抢占及真实矩阵仍未完成；继续入口见 [SYNC 工作点](working/features/SYNC_02B2_WORKING.md)。

- **许可方向（2026-10-10）**：用户明确个人可用、商业使用需授权。维护为源码公开/商业授权模式；用户随后明确个人自用含工作邮件免费，企业部署/商业集成/销售需授权。项目专用 LICENSE、NOTICE、LICENSING.md 与打包资源/流水线门槛已落实；不加激活或付费界面，不改第三方原许可。

- **构建与接续（2026-10-10）**：0.1.7 已从 1de47d7 远程触发 [Release macOS 38017514986](https://github.com/ansermail/anser/actions/runs/38017514986)，check 成功，双架构 App/DMG 构建、资源核验和正式发布已完成（结果见上方最新发布）。SYNC-02B2 已完成下载边界的安全让出与下一轮新邮件优先，1 项专项及 273 Rust 全量通过；在途巨大响应取消、真实繁忙/断网睡眠矩阵仍未完成，见 [工作点](working/features/SYNC_02B2_WORKING.md)。接续先核验同一 0.1.7 运行，再继续在途只读下载抢占；不把新 SYNC 改动计入 0.1.7。

- **持续开发目标（2026-10-10）**：按用户要求，优先存档可靠性→收件稳定性→搜索规模→附件体验→服务商/正式包及 P1。SAVE-01B2 数量/预算子阶段代码、207 前端/272 Rust/19 脚本/39 IMAP 及原生 QQ 只读检查通过；完整真实新连接/范围下载与故障矩阵未完成。0.1.7 云端构建与发布已完成，触发/资源结果见 [发布工作点](working/releases/RELEASE_017_WORKING.md)，后续入口在 [保存工作点](working/features/SAVE_01B2_WORKING.md)。整体目标仍在推进。

- **EML 入口简化（2026-10-10）**：按用户要求删除应用顶部“打开 EML”按钮及其选择器调用，保留系统文件关联/Opened/启动参数、只读阅读和附件处理。现有测试改从系统事件触发；44 项 EML/App 相关回归、UI 检查、生产构建、格式与 diff 检查通过，正在运行的原生开发预览已确认按钮消失。本轮不发布新版；正式包默认关联/冷启动等矩阵仍按原计划待验收。

- **当前任务 RULES-03（2026-10-10）**：完整保存/saveFolder、在线正文/未知附件三态、持久顺序/暂停取消重启、保存与目录提交保护及任务界面已完成；203 前端、260 Rust、19 脚本、39 IMAP 与格式/UI/两种构建通过。授权 SYNC-02 A/B 原生保存完成（5476→5478），临时规则已关闭；5a0b09b 已合入并推送 main，本地/远端工作分支已删除，工作树已归档；GitHub Checks 与 Pages 部署均成功，结果见 [工作点](working/features/RULES_03_WORKING.md)。当时公开 0.1.6 不含此阶段；现已随 0.1.7 发布。

- **最新发布（2026-10-09：0.1.6 Alpha）**：用户指定的 GitHub 云端双架构构建与发版已完成，源码 e8e049d、[流水线](https://github.com/ansermail/anser/actions/runs/37940050741)、[Release](https://github.com/ansermail/anser/releases/tag/v0.1.6)。2026-10-09 22:13:59（Asia/Shanghai）发布为 latest，七个资源、更新签名、公钥、版本/架构/EML 声明、完整 codesign 与公开更新端点核验通过。195 前端、242 Rust、19 脚本、39 IMAP 及 UI/格式/构建通过；实际安装/默认 EML/冷启动及原位升级仍待验收。详见 [发布记录](working/releases/RELEASE_016_WORKING.md)。当时接续 RULES-03；该阶段现已完成，当前下一步以顶部 RULES-03 工作点和本页末节为准。

- **当前用户任务（2026-10-09：分支 / Pages / EML）**：已归档干净的旧发布工作树并删除已合并 `codex/release-0.1.3`，保留有独立 WIP 提交的 `codex/rules03-in-progress`。Pages 修复 Tailwind 漏扫并改为共用主 App、内存虚构数据与禁用原生桥；本地构建及浏览器三栏/设置检查已通过。EML 文件关联、只读查看和附件功能已实现，开发包系统打开样例、正文/日期及 TextEdit 附件预览已通过。195 前端、242 Rust、19 脚本与本地构建通过；ed5b6b1 已推送，公开 Pages 部署及 Checks（含 39 IMAP）均成功，浏览器实际核验通过。详见末节与 [本轮记录](working/features/PAGES_EML_WORKING.md)。该功能阶段当时未发桌面包；随后已由本页最新发布阶段纳入 0.1.6。当时接续 RULES-03；当前入口由顶部 2026-10-10 记录替代。

- **列表附件标识（2026-10-09）**：小回形针改为 12×12px 并移至信息行最右侧，保留可访问说明。41 项 App 回归、UI/格式/生产构建及虚构示例几何测量通过；后续开发与发布状态不变。

- **写信签名控制位置（2026-10-09）**：单封附加签名开关移至底栏定时发送后，正文保留签名预览；发送/关闭/倒计时期间锁定。追加后 63 项相关回归与 UI/格式/生产构建通过；本轮添加邮箱文字、返回对齐及空白邮件舍弃也已完成，完整前端 191 项曾在追加位置前通过。后续开发与发布状态不变。

- **空白新邮件舍弃（2026-10-09）**：无用户输入的新邮件不自动存稿，关闭直接舍弃；默认发件账号和签名不计内容，有收件人/主题/正文/附件或回复引用时保留。自动保存与关闭/发送/定时提交按顺序处理，避免草稿复活。191 项前端全量、UI/格式/生产构建与原生空白关闭检查通过；未修改后端或发布新包，后续入口不变。

- **添加邮箱文字与返回入口（2026-10-09）**：腾讯企业邮箱、网易企业邮箱显示全名，“返回其他邮箱”入口左对齐。2 项相关回归、UI/格式/生产构建与虚构示例导航/对齐检查通过；未连接或更改真实账号，后续开发入口不变。

- **最新设置间距（2026-10-09）**：同组卡片间距统一 24px，账号/存档/应用偏好/后台任务活动/关于说明组之间使用 shadcn Separator，两侧各 32px；移除旧 margin 与父 gap 的叠加。41 项 App 回归、UI/格式/生产构建及原生视觉检查通过。本轮仅布局调整，后续功能与发布状态不变。

- **最新设置整理（2026-10-09）**：完整性检查并入存档统计第三列；任务/目录检查默认折叠；签名顶部按账号启用开关控制展开，保留已保存内容和未保存编辑；最近活动补充说明；底部为关于与更新/后台说明/示例入口。仓库链接已改系统浏览器并实际打开成功。183 项前端全量及 10 项更新/链接专项、UI/格式/生产构建通过。未发布新桌面包，后续入口仍为 SETTINGS_NEXT_WORKING.md。

- **设置卡片排序与签名对齐（2026-10-09，阶段记录）**：HTML 编辑和预览框等高并对齐，相关回归、UI/格式/生产构建及示例几何测量通过。该阶段之后完整性已合并到存档统计、关于与更新已移至底部；最终顺序以最新设置整理为准。

- **签名布局调整（2026-10-09）**：左侧设置、右侧签名内容；HTML/图片增加右侧实时预览。59 项相关前端回归及 UI/格式/生产构建通过，原生纯文本/HTML 布局与预览检查完成；未保存测试签名或发信。功能仍在开发预览，后续主线继续参照 SETTINGS_NEXT_WORKING.md。

- **设置存档入口合并（2026-10-09）**：数量/大小、当前位置与修改/打开位置统一到上方存档卡片，删除下方重复卡片；迁移保护和异常提示保留。44 项相关前端测试、UI/格式/生产构建及原生选择取消验收通过，未改变真实存档路径。主线待办仍见 SETTINGS_NEXT_WORKING.md。

- **项目约定维护（2026-10-09）**：AGENTS.md 已补齐组织仓库、数据/存档/协议保护、稳定签名与凭据隐私、验证发布，以及每阶段同步更新完成项/未完成项/接续入口的规则。本次仅文档调整；功能开发继续沿下方工作点，未改变功能完成或发布状态。

- **最新工作点 SETTINGS-01 / ARCHIVE-LOCATION-01 / PREVIEW-01**：账号文字/HTML/文件签名、草稿快照与发送开关、存档路径迁移和断盘保护、设置默认折叠/间距/仓库入口已完成。176 前端、238 Rust、17 桌面脚本及 UI/格式/两种构建通过；授权企业邮 → QQ 的真实发送、自动收取与 HTML 签名渲染通过。这些改动处于开发版，公开桌面最新版本仍为 0.1.5。接续点见 [本轮工作点](working/features/SETTINGS_NEXT_WORKING.md)，Pages 部署结果见末节。

- 最新续作：2026-10-09 SAVE-01B1 已接入连接后保存引导、保存位置、已缓存/已保存/范围内待保存与失败项、最近成功时间和保留期提醒；摘要每 5 秒更新，不覆盖未保存表单。230 Rust、165 前端及 UI/格式/生产构建通过；实际 QQ 保存设置窗口已检查，未修改真实保存范围。真实范围下载验收仍待 SAVE-01B2，下一主线 RULES-03 保存规则。开发版未发布。
- 状态：2026-10-04 的 UI/基础目录/窗口阶段已验收；2026-10-05 扩展目录发现、连续阅读及 UID 1339 的文件名兼容修复通过回归；10:05 真实 QQ 全目录收取成功，新增 796 封。首版整体仍未完成。
- 已完成：6 处原生弹窗迁移及检查保护；特殊文件夹角色、扩展 LIST 发现及拒绝回退、中文展示、缓存迁移、已发送来源识别及用户自定义映射；主窗口状态保存/恢复；收取错误阶段/UID 与脱敏协议诊断；上一封/下一封及快捷键；双账号互发的回复目标修复。
- **下一步从这里继续**：SYNC-01A1/A2/A3A 已完成出站标记队列、批量回读、异常目录来源隔离及独立只读核查。SYNC-01B1 已实现可信来源的持久 COPY、回执与全文核对、结果不明保护及设置反馈；SYNC-01B2A 已实现单封 UID MOVE、双目录只读核验和回执异常后的人工只读恢复；SYNC-01B2B1 已完成目标目录下拉菜单和映射目录快捷入口；SYNC-01B2B2A 已实现有 UIDPLUS 的无 MOVE 兼容；SYNC-01B2B2B 的真实服务商验收与复杂冲突恢复仍待完成；服务端已发送保存及 RULES-02A 核心开发已推进，RULES-02B 的授权样本验收已完成，文件夹保存范围 SAVE-01A 已实现，手动补存 SAVE-02A 已完成，下一阶段接入保存引导/待保存数量和完整保存规则，优先排查本轮发现的实时延迟。SYNC-01A3B 的旧在线来源准确归属恢复单独保留待办，禁止按 UID 编号猜测目录。最新验证与限制见末节。
- 10:05 原生“最近活动”已确认 QQ 全部文件夹收取完成；这证明本次历史目录故障已恢复，不代表其他服务商或所有畸形邮件均已验证。不要在解析失败的连接上继续发送命令，不要删除 MIME 字节或放宽 literal 长度检查。
- 开发预览使用 `npm run desktop`，已退出演示模式并恢复真实账号；优先复用现有实例，保持 `dev.maildesk.desktop` 标识。
- 前一阶段已提交并推送 `6d0e1c2`；本阶段提交号以 Git HEAD 为准。后续按阶段提交；继续前检查 git status，避免覆盖新增工作。
- 下次先读本节和实施记录最后一节，检查实际代码与测试结果，再继续；不依赖临时测试日志或聊天历史。

### 本轮完成清单

- [x] UI-03：筛选图标移到搜索框右侧，全部/未读保留在下一行；启用筛选时显示选中背景。原生菜单开关、附件筛选取消、搜索快捷键和最小展开栏宽已核验。
- [x] UI-04：正常三栏禁止拖动/键盘自动折叠；左栏 220–380px，中栏 280–560px，右栏至少 320px，其最大宽度由中栏最小宽度约束。主动侧栏折叠和正文展开仍可用并恢复最新栏宽，已在原生预览核验。
- [x] UPDATE-01A：GitHub CI、双架构草稿发布流水线、签名更新清单和应用内更新中心已实现；仓库 Secret 已配置。首次 GitHub Checks 通过，Release 构建与真实安装升级的验收状态见末节及 UPDATES.md。
- [x] UPDATE-01B：0.1.2 双架构 GitHub 构建、完整 codesign、更新归档签名、公开清单和正式 Release 已验收；相同版本重复触发安全跳过。
- [x] UPDATE-01C1：实际 GitHub 0.1.1→0.1.2 下载、签名校验、原位替换、重启进程与主窗口可见启动日志已验收；新二进制与发布包一致，两个账号和 5460 存档保留，另行正常打开更新后的包显示 0.1.2/Alpha。
- [ ] UPDATE-01C2：自动重启当时窗口的即时视觉验收仍受 CUA 读取限制；Applications 权限授权、签名身份改变后的钥匙串提示及不同 Mac/缩放的正式验收仍待完成。
- [x] UI-01：移除账号、删除草稿、删除联系人、结果不明发送重试、空主题发送/定时确认改用 shadcn AlertDialog；富文本链接输入改用 shadcn Dialog + Field/Input。
- [x] UI-02：UI 检查拦截业务代码的原生 confirm/prompt/alert；取消、重复确认和卸载保护测试通过。
- [x] FOLDER-01：读取 LIST 特殊用途标记，精确名称回退；中文标签、角色图标和排序；旧目录缓存迁移保持服务器路径不变。
- [x] FOLDER-02：已发送视图依据活动服务器来源角色，兼容已确认本机 SMTP 发送；自动收取按垃圾/废纸篓角色过滤。
- [x] FOLDER-03A：按 SPECIAL-USE 能力协商扩展 LIST；明确 NO/BAD 后普通 LIST 回退；解析/连接错误不复用失败连接。4 项协议回归通过。
- [x] WINDOW-01：主窗口尺寸、位置与最大化状态持久化；开发预览重启后实际返回最大化=true。不同显示器/缩放仍待验收。
- [x] IMAP-01：失败日志包含阶段、UID 和不含邮件正文/地址的协议结构；已定位本轮失败在 UID 1339。
- [x] IMAP-02A：UID 1339 根因为非 UTF-8 附件名称元数据；窄范围兼容和原件/附件/时间/截断保护回归完成。
- [x] IMAP-02B：真实 QQ 历史目录完整收取验收；10:05 原生日志确认全部文件夹收取完成，新增 796 封。
- [x] READ-01A：当前加载范围内连续上一封/下一封和 ⌥↑/⌥↓；未读列表移除后保留邻近导航；编辑输入/弹层不抢按键。
- [x] READ-01B1：用户主动切换会话/逐封列表与阅读面板；显示方式本机记忆，逐封模式的已读及批量操作只作用于选中邮件。协议查询、前端回归与真实开发预览通过，已纳入后续正式版本发布。
- [x] READ-01B2A：连续阅读到已加载边界时自动加载下一批，覆盖会话/逐封模式、未读移出、失败重试、重复按键及过期导航取消；原生开发预览通过，已纳入后续正式版本发布。
- [x] READ-01B2B代码：五项阅读快捷操作已实现，回复/转发及编辑保护已原生补验；其余组合与边界独立待验收。固定后端分页/超过5000限制解除已随0.1.10发布，真实规模矩阵仍待补。
- [x] FOLDER-03B1：用户目录映射及持久化、恢复识别、失效目标保护和原生表单验证。
- [x] FOLDER-03B2A1：SMTP 确认后服务端已发送保存、独立持久阶段、已有副本去重、回执/全文核对和只读恢复、发送记录反馈；普通/定时发送共用冻结原件。
- [ ] FOLDER-03B2A2：其他服务商、真实大附件、计划发送与账号变化/弱网/睡眠的端到端上传矩阵。
- [ ] FOLDER-03B2B：Gmail 标签操作语义及真实账号验收。
- [x] SYNC-01A1：用户已读/星标操作及撤销接入出站持久队列；重试、重启恢复、来源保护和任务状态页面已实现；两个真实收件箱验收见末节。
- [x] SYNC-01A2：已缓存邮件的批量 read/star 回读、同事务意图保护、规则覆盖与初始星标已实现；原生验证及剩余限制见末节。
- [x] SYNC-01A3A：独立只读目录核查、持久来源隔离、列表/会话/读写保护及恢复条件回归；两个真实根目录拒绝读取已确认。
- [ ] SYNC-01A3B：旧在线邮件的准确归属恢复；仅按共享 mailId 确认替代来源，尚未把全部旧 root 记录重新关联或恢复服务端写入。
- [x] SYNC-01B1：服务器 COPY、独立持久任务、COPYUID/目标全文校验、确认丢失防重复及 shadcn 操作界面；原生验收见末节。
- [x] SYNC-01B2A：单封服务器 MOVE、持久日志升级、源/目标命名空间和全文核验、标记并发保护、未知结果只读恢复；真实验证与限制见末节。
- [x] SYNC-01B2B1：来源自动固定、选择目标直接提交的复制/移动菜单；归档、垃圾邮件、服务器废纸篓按有效映射的快捷操作；目录缓存加载与过期来源保护。
- [x] SYNC-01B2B2A：无 MOVE 但有 UIDPLUS 的单封兼容移动，分阶段持久回执/全文核验/精确 UID 移除，中断后只读核对或显式继续；合成协议与重启回归通过。
- [ ] SYNC-01B2B2B：无 MOVE 服务商真实联调；多个目标匹配或 UIDVALIDITY 变化等复杂冲突的进一步人工恢复。无 UIDPLUS 不执行删除回退。

## 一、首版尚未完整实现

- [x] RULES-02A：服务器 COPY/MOVE 单动作规则、账号/来源/目标范围、原子持久命中记录、防重发与关联任务状态、显式入队失败重试；代码回归及原生只读预览通过。
- [x] RULES-02B：授权双邮箱单封联调完成自动 COPY、历史 MOVE、异常回执后只读恢复、正文一致、来源保留/移除及防重复核对；QQ 在线账号不新增完整本地存档。即时 IDLE 延迟与其他服务商矩阵仍待验收。
- [x] SAVE-01A：账号默认与每文件夹完整保存/在线阅读覆盖，垃圾/废纸篓明确纳入、完整 FETCH/邮件头选择与收取途中变更检查，设置/清理/账号变更和备份边界。
- [x] SAVE-01B1：连接完成后的范围/磁盘位置引导、已缓存范围的待保存数量与失败项、保留期提醒、定时摘要刷新与过期/未保存表单保护。
- [x] SAVE-01B2A：当前表单范围的服务器历史位置/大小与实际存档磁盘预算；只读/取消/变化/断盘保护、207 前端/272 Rust 及 QQ 只读验收通过，已随0.1.7发布，预算不代表实际下载验收。
- [ ] SAVE-01B2：真实新账号连接引导/按范围下载、完整目录发现与服务商/故障矩阵验收；不得以数量/预算检查等同实际保存。
- [x] SAVE-02A：单封/批量完整补存、持久任务、暂停/继续/取消/失败重试、入队/完成事务、迟到请求保护；真实双邮箱小附件与六封样本验收。
- [ ] SAVE-02B：真实大附件、断网/睡眠/低磁盘/退出中断矩阵；不同本地记录对应相同完整内容时的来源与本地状态合并恢复。
- [x] RULES-03：显式完整保存及保存后归类、在线正文/附件未知条件延后核对，持久链保护保存先于目录提交；203 前端/260 Rust 与授权双样本补存通过，已随0.1.7发布，真实服务商/故障矩阵仍保留。
- [x] SYNC-02A：收到 EXISTS/EXPUNGE 即排队，不等待 DONE 确认；新邮件下载先于历史标记回读；阶段诊断与授权双邮箱稳定后端互发验收。
- [x] SYNC-02B1：复用收取数据库连接与预编译查询、即时设置检查；新通知打断旧标记/日期回读及合并的剩余批次，既有来源保留。
- [ ] SYNC-02B2：繁忙实际到达、长时间历史正文/大附件下载中的抢占、断网/睡眠/重连及其他服务商的延迟验收。

| 工作项               | 当前情况                                                                                                                                                                                                                                                                                                         | 还要完成                                                                                                                                                                                                                                                 |
| -------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 服务端操作与离线队列 | 用户已读/星标及撤销接入出站持久队列，支持断线退避、重启恢复、来源/UID 校验、失败与重试反馈；每轮回读缓存 read/star，保护未完成意图与规则覆盖；异常目录持久隔离，旧来源与原件保留。原归类/本地废纸篓按钮及规则的本地动作仍在本地；规则另有明确的服务器复制/移动动作；移动菜单另有服务器归档/垃圾邮件/废纸篓快捷项 | 旧在线来源准确归属恢复、其他客户端改标记的真实端到端验收；COPY/MOVE 已有持久任务和全文核对，MOVE 还核验原编号移除，未知结果可人工只读恢复。映射目录快捷操作已实现；有 UIDPLUS 的无 MOVE 兼容已实现；仍需真实无 MOVE 验收/复杂冲突处理。POP3 保持本地语义 |
| 特殊文件夹映射       | 目录树、普通/扩展 LIST 特殊用途标记与常见精确名称识别、中文标签/图标、旧缓存迁移已实现；已发送视图按活动来源角色识别，用户自定义映射及失效保护已实现                                                                                                                                                             | Gmail 标签操作语义；已实现独立 SMTP 后上传及去重；还需其他服务商与异常场景矩阵。当前不修改 Gmail 标签                                                                                                                                                    |
| 规则完整动作         | 多条件、排序、停止、预览、历史执行已实现；每条规则可选择一个本地动作或服务器复制/移动；服务器命中与任务原子保存，防重复入队并显示实际状态与失败原因                                                                                                                                                              | 其他服务商规则矩阵、服务器永久删除及更完整的本地命中/逐条件失败说明。RULES-03 保存/saveFolder、在线正文按需核对和保存先于目录提交已完成并随0.1.7发布                                                                                                     |
| 存档策略与保存状态   | 每账号/文件夹保存方式、完整性、独立保留、备份恢复/删除、范围引导、所选目录服务器数量/磁盘预算与失败重试已实现并发布                                                                                                                                                                                              | 真实新连接/按范围下载/完整目录发现、补存大附件/磁盘网络矩阵，相同完整内容安全合并恢复仍需开发                                                                                                                                                            |
| 搜索与大邮箱         | 派生FTS候选/精确回退、日期/覆盖、两模式固定SQL页/游标/锚点邻居和无变化尾页保留已随0.1.10发布；本机合成五万条所测目标通过                                                                                                                                                                                         | 实际冷缓存/多Mac/真实并发负载仍待验收；不把合成Store计作真实五万封日用验收                                                                                                                                                                               |
| 阅读模式及连续操作   | 会话/逐封、范围内锚点连续阅读、元信息刷新保留尾页已随0.1.10发布；五项快捷代码已随0.1.11发布，已逐项原生补验并恢复样本标记                                                                                                                                                                                        | 复杂焦点/窗口/缩放边界及新版本发布，不能保留旧5000上限说明                                                                                                                                                                                               |
| 转发附件、拖拽附件   | 0.1.11开发/候选已实现管理副本、选择与拖拽；双邮箱A/B小附件、重启选择、计划取消/归属及双向收件字节通过，用户确认系统拖入                                                                                                                                                                                          | 重复/窗口边界/锁定、大附件/中断矩阵；尚未正式发布                                                                                                                                                                                                        |
| 窗口记忆             | 栏宽与主窗口尺寸、位置、最大化状态已接入持久化；关闭保存，开发预览重启后最大化恢复已验证                                                                                                                                                                                                                         | 多显示器拔插与不同缩放比例、正式应用退出重开验收仍待完成；不记忆隐藏/最小化/原生全屏状态                                                                                                                                                                 |
| 账号自动发现         | 常见预设与自定义配置、OAuth PKCE/刷新代码已有                                                                                                                                                                                                                                                                    | 邮箱域名自动发现、Google新客户端授权/刷新、Microsoft实际Outlook SMTP/刷新和审核；原生默认配置已发布并核验，企业租户限制及预设支持矩阵仍待补                                                                                                              |
| shadcn 组件统一      | 6 处原生确认/输入窗口已全部迁移；检查脚本覆盖 confirm/prompt/alert                                                                                                                                                                                                                                               | 已完成本轮已知缺项，新增入口继续执行 UI 铁律与检查                                                                                                                                                                                                       |

### 删除存档的行为边界

普通列表删除仍进入本地废纸篓并可撤销；设置页的“删除本地存档”是已确认范围的直接清理。PRD 第 5.3 节原先约定先进入废纸篓，应补充区分这两个入口，并完善按单封/选择项永久清理或清空废纸篓的流程。设置清理不能被描述成可在废纸篓找回，只有已有备份能恢复仅本地副本。

## 二、已有实现，但首版验收还未完成

- **账号矩阵**：腾讯企业邮和 QQ 有实际收取记录；Gmail、Outlook.com、Microsoft 365、网易子品牌、其他企业邮和自建 IMAP/POP3 + SMTP 尚无完整真实收发、令牌刷新、异常恢复验收矩阵。预设存在不代表各组合已验证。
- **实时收取稳定性**：已实现 IDLE、每账号收件箱调度、重连、定时补查及手动排队；SYNC-02A 已有授权双邮箱延迟样本，仍缺繁忙下载/重连/其他服务商和长时间日用验证；10-04 17:31 QQ“其他文件夹”UID 1339 解析失败，10-05 定位并修复后，10:05 QQ 全目录成功新增 796 封。完整实时延迟矩阵和长期运行仍未验收，不能以全目录收取成功替代。
- **睡眠、断网、故障恢复**：有循环暂停检测与重连代码；仍需 macOS 实际睡眠唤醒、网络切换、弱网、磁盘满、强制退出、备份恢复及规则联动演练。
- **发送与定时发送**：发送状态/不确定结果保护与本机计划已实现；仍需真实 SMTP 拒绝、断线、OAuth 过期、附件超限，以及退出/睡眠/计划错过等端到端验证。
- **通知、自启**：系统通知及正式应用的 LaunchAgent 开关已实现；仍需真实新邮件和发送结果横幅、系统权限/专注模式、正式包登录自启验证。开发预览禁用开启自启是已有明确限制。
- **规模指标**：单机合成五万条Store已完成所测首屏/搜索指标；真实冷缓存、多Mac及实际并发负载仍待验收，合成结果不扩大为日用矩阵通过。
- **跨 macOS 版本**：配置声明最低 macOS 12.0，尚未建立多个支持版本的真机/WebKit 测试结果。

本轮代码验收：**90 项 Rust、76 项前端、11 项开发启动器/UI 检查脚本测试全部通过**；`npm run check:ui`、`npm run build`、`cargo check` 通过。生产构建仍提示现有大分包警告，未作为性能验收通过的依据。原生预览已检查账号移除取消、富文本链接无效输入/取消、空主题定时确认取消、目录中文角色展示和开发重启最大化恢复；测试不能代替上述真实环境验收。

2026-10-05 续作：扩展目录发现、更精确的脱敏诊断及非 UTF-8 附件名称元数据兼容加入后，**100 项 Rust 测试通过**；连续阅读新增后 **79 项前端测试、UI 检查及生产构建通过**。开发启动器/UI 检查脚本的 11 项本阶段重新运行全部通过。原生示例核验未读连续切换到最后一封、边界禁用和 ⌥↑ 切换；已退出演示。09:55 已退出残留旧进程并重新启动 `npm run desktop` 加载后端修复，预览与 Vite 保持运行。10:05 原生“最近活动”确认 QQ 全部文件夹收取完成、新增 796 封；腾讯企业邮 09:56 全目录成功。真实附件名称和旧日期没有逐封打开核验，协议回归已覆盖；未代用户发送测试邮件。

## 三、发布交付尚未完成

- Developer ID 正式分发签名、公证及发布流程；当前稳定签名解决的是本机开发身份。
- 更新流程及 GitHub 双架构发布已实现；组织版正式安装/原位升级、权限及多 Mac 矩阵和失败恢复/回滚验收未完整。
- 项目许可：个人自用含工作邮件免费、企业部署/商业集成/销售需授权的LICENSE与商业说明已落实；0.1.8至0.1.10双架构许可资源已核验，新候选另查。第三方依赖保留原许可，不受项目许可替换。
- 既有成果已提交并推送组织 GitHub，最新代码/发布见当前检查点。代码提交不等于正式签名、公证或发布验收。
- 公开已验证服务商矩阵、限制和正式包使用说明。

## 四、P1 后续增强

尚未实现的增强包括：邮件模板、分别发送/优先级、标签/常用文件夹、保存搜索/服务端搜索、macOS Contacts/CardDAV、加密备份/备份调度、更多企业预设/别名/代理、带宽与能耗控制。邮件签名及存档路径迁移已实现，不再列作未开发。定时发送已提前实现本机版本；云端定时不属于首版必须项。当前定时计划、草稿与待发队列不包含在存档备份中，备份范围扩大需要单独设计。

Thunderbird 历史迁移、完整 Exchange、日历、移动端及跨设备同步属于首版排除范围，不计为首版遗漏。Intel 起初排除，现已完成双架构云端构建，Intel 真机验收仍待完成。

## 五、建议推进顺序

1. RELEASE-011：fdc1049候选流水线与新资源审计已完成，继续按实际验收范围正式合入/发布及安装/升级矩阵；前次说明LF汇总失败仅保留历史，不重复触发已验证运行。
2. SAVE-01B2/SAVE-02B和SYNC-02B2：真实范围下载/目录发现、大附件/磁盘/网络/睡眠/繁忙矩阵；已有数量预算与FETCH让出代码不再列作未开发。
3. 来源安全合并/归属恢复、MOVE复杂冲突、本地选中项永久清理/清空废纸篓、Gmail标签、域名发现及规则服务器永久删除/逐条件说明仍需开发。
4. OAuth新授权/SMTP/刷新、正式安装/更新、通知自启、多Mac/缩放/真实规模独立验收；Developer ID/公证需要证书，许可已落实。
5. P1按上一节接续；首版排除范围不列作缺项，已完成FTS/分页和基础附件/五项原生快捷操作不重复开发。

## 核查代码入口

- `src-tauri/src/store.rs` / `search.rs` / `paging.rs`：本地操作、派生检索与固定页/锚点。
- `src-tauri/src/rules.rs`：目前动作范围。
- `src-tauri/src/network.rs`：文件夹过滤、只读 FETCH、SMTP 后本地 Sent 留存。
- `src-tauri/src/models.rs` / `retention.rs` / `retention_budget.rs`：账号/文件夹保存方式与预算。
- `src/App.tsx` / `compose_files.rs`：分页/筛选/快捷键、账号/草稿入口与管理附件。
- `src/hooks/use-confirmation.tsx`：shadcn AlertDialog 组合及取消/卸载处理。
- `src-tauri/src/remote.rs` / `src/lib/remote-folders.ts`：角色识别、中文展示、缓存迁移与目录排序。
- `src-tauri/src/folder_health.rs` / `src/components/folder-health.tsx`：来源隔离、可信来源/可阅读索引、设置页只读核查；`network.rs::probe_folder` 使用独立只读连接。
- `src/components/compose-dialog.tsx`：附件选择与空主题确认。
- `src/components/resizable-layout.tsx`：栏宽持久化已实现。
- `src-tauri/src/lib.rs`：窗口关闭隐藏、自启及 window-state 插件；仅保存主窗口 SIZE/POSITION/MAXIMIZED。

### IMAP-02 继续位置与验证命令

1. 设置页“最近活动”读取 2026-10-05 09:50 的 UID 1339 脱敏诊断，已定位 disposition 的 filename 为非 UTF-8（30 字节）。新兼容只对 name/filename 无效 UTF-8 值保留参数键和空的不可用名称；不猜字符集，完整 MIME 仍提供实际附件名称。其他结构字段保持 UTF-8 校验。
2. `network.rs::remote_tests` 已有合成双段 multipart 样例，覆盖引用/字面量文件名、有效 UTF-8 名称、有效附件识别、原始邮件头、旧时间、后续 tagged completion 与截断拒绝；vendor 的 `body_param_text` 是本次兼容入口。
3. 10:05 已确认实际 QQ 全目录成功日志（新增 796 封）；旧时间/附件的协议保护有回归，真实逐封核验仍可补充。如果出现另一个 UID 或字段错误，沿用 `response_outline` 脱敏诊断建立新样例，不能扩大到全部字符串无条件容错。原始协议字节仅用于本机分析，不提交个人邮件到仓库；失败连接应直接关闭。
4. 执行 `npm run test:rust`、`npm test`、`npm run test:desktop`、`npm run check:ui`、`npm run build`；复用开发预览核查历史目录和收件箱。实际失败与通过结果均追加实施记录。
5. 队列实现前先设计持久状态、每账号顺序、远端 UIDVALIDITY/来源校验、失败重试与本地完整存档保护；不可把本地改状态等同于服务器操作完成。

### 2026-10-05 自定义目录续作检查点

- 已完成 FOLDER-03B1，106 项 Rust、84 项前端、UI 检查及构建通过。入口在“设置与账号 → 账号操作 → 特殊文件夹”。原生表单保存/重开/刷新与恢复默认通过。
- 已修复登录两个自己的邮箱时回复地址为空；普通阅读和对话内回复都按当前发送账号计算排除。
- 用户允许真实收发测试，仅限当前腾讯企业邮箱和 QQ 邮箱互发；所有收件人/抄送/密送均限定这两个地址，测试主题以“雁信联调”标注。规则已加入 AGENTS.md。
- 实测 A 为重启补收，B 在持续运行的腾讯收件箱自动收到回复，C 的 HTML 标题、加粗及列表正确；C 到达时全目录与手动补查重叠，QQ IDLE 即时到达仍未验收。独立收件箱定时补查已加入实时调度器，避免历史目录拖延检查间隔；推送和补查合并并保留失败退避。
- 重编译时必须等 Tauri 的 Running 日志和真实运行 PID 确认后再绑定原生 UI。CUA 在原应用被关闭时会重新启动旧 app bundle，过早访问可使单实例检查拒绝新版，导致 Vite/Tauri 父进程退出、UI 留在旧版本。检查运行映像 UUID 与当前 bundle UUID 可确认版本，重启补收不算持续运行验收。
- 10:54 重新启动并确认新版后，E 测试邮件在持续运行期间自动出现于 QQ 收件箱，未手动收取或重启；活动来源核对 QQ INBOX。10:54、10:55、10:56 两账号均完成独立收件箱定时检查，全目录扫描仍在进行。检查间隔测试用 1 分钟，10:56 已恢复原 5 分钟。D 为重启补收；E 自动到达已验证，但不区分 IDLE/扫描/补查的首次触发来源，也不计为精确推送延迟验收。
- 下一步 SYNC-01：设计服务端 UID 操作的持久状态、账号/来源校验、队列重试与不确定结果，先完成已读/星标及回归，再逐项实现目录操作。当前阅读与星标操作仍为本地操作，不能把目录映射设置等同于移动邮件。

### 2026-10-05 服务端标记队列续作检查点（15:23）

- **已完成 SYNC-01A1**：`operations.rs` 持久保存用户 read/star 意图；与本地标记同事务提交，按账号执行，忙碌目录不挡另一个目录。连续点击/撤销通过 revision 合并，旧请求完成不能覆盖新意图。网络断线退避为 5 秒起、上限 5 分钟；服务端拒绝或身份冲突停为“需要处理”。启动恢复 running 任务；仅用于幂等状态，发送/目录删除不能套用这个恢复策略。
- 同一账号内同 Message-ID 副本按原有本地动作范围修改；每个活动 IMAP 来源独立同步。不处理本机 Sent 的 outbox UUID、POP3 UIDL、失效来源或其他账号。暂停时保留任务；账号连接改变/移除时阻止旧任务重放；存档备份明确排除服务端操作队列，恢复备份不重放远端操作。
- `network.rs::apply_flag_session` 使用 SELECT → UID 身份核对 → 单个 +/-FLAGS.SILENT → UID FLAGS 确认；不替换其他标记、不调用 CLOSE/EXPUNGE。稳定来源要求 UIDVALIDITY 一致；content 来源核对完整 MIME 或在线 HEADER 的散列，不能盲用 UID。`server_operations` / `retry_server_operation` 为命令入口。
- 原生真实样本：QQ **E** 的 INBOX 加星标、取消星标、标记未读、恢复已读均收到服务器确认；腾讯企业邮 **B** 的 INBOX 加星标/取消星标确认成功。测试邮件最后均为本地已读、无星标，INBOX 最终任务 completed。此次没有新增发送、删除、修改账号开关或泄露凭据。
- **尚未通过**：“其他文件夹”根路径在两账号 LIST 缓存都声称 selectable，但实际 SELECT 后 UID BODY.PEEK[] 返回 QQ `Folder not exist!`、腾讯 `Need to SELECT first!`。完整邮件核对失败，未提交该来源 STORE。失败记录已在设置页展示；腾讯手动重试实际入队再失败，文案已显示“核对完整邮件失败：服务器未保持该文件夹的选择状态”。不要把 INBOX 成功等同于根目录成功，不要删除原始来源或猜测 UID 替代目录。
- UI：设置与账号 → **服务器状态同步**，组合既有 shadcn Card/Badge/Button/Alert/Skeleton；展示数量、中文目录、具体动作、失败步骤和重试。原生检查正常记录、失败反馈和重试按钮；最多 50 条，失败任务优先。
- 验证：**120 项 Rust、88 项前端、11 项启动器/UI 脚本测试通过**，UI 检查及生产构建通过。真实断网/强退测试没有执行，恢复与不确定结果用持久化及合成协议回归覆盖。原有大分包警告仍存在。
- **下一步顺序**：先诊断上述根路径的只读/选择语义与重复来源，完善服务端 read/star 增量回读（不得覆盖未完成意图）；再设计 SYNC-01B 的目录动作、UIDPLUS/MOVE 能力、移动后的来源更新、复制结果不明和存档保护。当前不声称双向标记或服务端移动/删除完成。

### 2026-10-05 状态回读与目录响应校验续作检查点（16:59）

- **已实现 SYNC-01A2**：每轮收取对当前 UIDVALIDITY 下的已缓存邮件按 100 封批量 `UID FETCH (UID FLAGS)`，读取 Seen/Flagged，避免重新获取已缓存正文。新邮件同时写入初始星标；无 UIDVALIDITY 的来源仍需完整 MIME/HEADER 散列核对后合并。回读不创建出站队列，不修改分类、废纸篓或原始 MIME。
- **冲突保护**：`remote.rs::merge_remote_flags` 使用 IMMEDIATE 同事务读取当前账号/来源和未完成意图，再更新布尔 JSON。queued/running/blocked 的当前意图分别保护 read/star，completed 允许随后外部变化；停止/移除/改连接的旧响应被忽略。重复内容按 INBOX → 原始活动目录 → 稳定目录顺序选择状态来源，避免根目录副本覆盖收件箱。已失效来源在完整扫描并恢复活动后才合并缓存标记。
- **规则保持本地**：新执行的本地 read/unread/star 规则写入 `localReadOverride` / `localStarOverride`，回读保留该结果；用户手动改相应标记时仅释放该字段并入队。覆盖随存档升级、重启和备份 JSON 保留。旧记录默认没有覆盖字段，不猜测历史标记是否来自规则；需要保留旧规则结果时可重新执行已有规则。规则服务端动作仍未实现。
- **根目录实际诊断与修复范围**：16:55 腾讯企业邮根目录 EXAMINE/EXISTS=0，UID SEARCH 返回 267 项；16:56 QQ 根目录同样报告为空却返回 3424 项。这与正常目录选择语义矛盾，不能据此认定这些 UID 属于根目录。新校验拦截缺失 EXISTS 及 0 EXISTS/非空 SEARCH；SEARCH 中新的 unsolicited EXISTS 可证明打开后正常到达，回归允许该情况。根目录不执行 FETCH、不更新/删除原来源；自动全扫描继续检查其他目录，最后明确报告部分目录失败，协议断线/解析异常仍关闭连接。普通在线正文读取也校验 EXAMINE。
- **没有擅自清理旧来源**：本阶段根路径来源保持腾讯 532 条/267 活动、QQ 6223 条/3424 活动。这些旧来源的准确归属尚待只读核实；不能仅凭根目录名称删除，也不能将现在的错误来源用于 MOVE/DELETE。旧 root 标记任务继续保留为需要处理，真实服务端写入兼容仍未通过。
- **实际预览验收**：16:55 两个真实收件箱均完成回读；QQ E 在线正文成功显示。E 加星 → 手动收取 → 星标保持，INBOX STORE/FLAGS 确认；随后取消星标确认成功，最后已读、无星标。原生设置页待同步 0、需要处理 3、已同步 3。此次没有新增发信、删除或修改账号开关；没有用其他客户端独立改标记，不能将这次验收写成完整的跨客户端端到端验收或 IDLE 延迟验收。
- **验证**：129 项 Rust（新增 9 项，涵盖协议状态回读、字段完整性、矛盾/缺失目录响应、真正新到达、独立意图保护、账号/来源隔离、规则与升级/重启、失败事务回滚）、88 项前端、11 项开发脚本通过；`npm run build` 内的 UI 检查与生产构建通过。检查 SQLite 查询计划，按来源主键与邮件主键查找，不逐个标记扫描全账号。已有大分包警告仍在。
- **开发预览**：`npm run desktop` 保持运行，新 app PID 99612 的父进程为 Tauri 99362，日志 `/tmp/yanxin-flags-preview-final.log`。Rust 编译完成并确认父进程后才操作原生窗口；后续继续优先复用预览。PID/日志仅为当前本机检查点，恢复时重新核实。
- **下一步从 SYNC-01A3 继续**：独立只读会话核实根目录与真正文件夹的 UID/散列关系，设计旧误归属来源的修复和队列冲突反馈；补跨客户端改标记实测。随后 SYNC-01B：UIDPLUS/MOVE 能力发现、移动/复制后的来源更新、结果不明保护与本地存档留存。服务端移动/删除、已发送上传、规则服务端动作、FTS/五万封及发布矩阵仍未完成，详见主表。

### 2026-10-05 异常目录来源隔离续作检查点（17:46）

- **完成 SYNC-01A3A**：新增 `folder_health` 持久隔离记录、`trusted_sources` 与 `readable_listing` 视图。异常来源不再进入远端正文读取、已读/星标新任务、状态回读、目录列表和仅有异常在线来源的会话；完整本地存档仍可读取。原始 sources、邮件元数据、MIME 与附件不删除、不猜测迁移。来源增删/活动状态及隔离变化同步失效会话缓存，新增回归证明有效替代来源出现后会重新进入回复链。
- **旧任务处理**：该目录 queued/running/blocked 标记任务转为“来源已隔离”，递增 revision 防止旧完成响应覆盖。隔离任务不自动重试，设置卡片无重试按钮。账号身份改变继续隔离旧来源；账号/服务器来源变更按既有事务清除旧服务器关系，不影响完整存档。备份不包含隔离记录或服务器操作任务。
- **恢复条件**：只读核查成功不解除隔离。必须完成真实目录全量收取、重新核对来源并 reconcile 后恢复信任；隔离期间强制重新获取 MIME/HEADER，不能依赖旧缓存跳过。已有隔离目录的空响应必须有有效 UIDVALIDITY，否则不能清空旧来源。重新排队仅针对同账号身份、同活动来源/邮件 ID 且与当前本地意图一致的任务；过时任务继续隔离。
- **原生核查结果**：17:45 在设置与账号 → 目录来源检查，分别点击 QQ 与腾讯企业邮“重新核查”。每次新建独立只读 TLS 会话，不沿用历史扫描的选择状态。两者都报告 EXISTS=0，随后拒绝 UID SEARCH（Need to SELECT first），因此不能确认根目录真正打开。卡片与最近活动显示中文原因“服务器报告 0 封邮件，但拒绝查询邮件编号；继续隔离”。不执行该目录 BODY/STORE/COPY/MOVE/EXPUNGE；拒绝/传输异常连接不继续读取。编号重合也不能证明是同封邮件。
- **数据核对**：只读 SQL 检查仍为 9242 条邮件元数据、5460 封完整保存；腾讯根路径 532 条来源/267 活动，QQ 6223 条/3424 活动，与阶段开始相同。按相同 mailId 确认另有可信来源的活动记录分别只有 2/12 条，隔离根记录中完整存档为 0；其余在线条目暂停展示，待准确来源恢复。不能声称全部旧 root 邮件已经修复或已在本地完整保存。
- **原生界面**：异常根目录显示“目录来源已隔离”、0 个对话；恰饭/邮件归档/订阅等子目录仍正常展开。点击隔离目录只显示说明，不自动发起必然失败的补收；明确手动刷新仍可用于重新完整收取。QQ E 在线正文从有效 INBOX 成功渲染；企业邮 B 的在线回复正文成功渲染，当前显示 1 封回复；本轮只核验有效来源阅读，没有把它记录为原始邮件与完整链条恢复通过。待同步 0、需要处理 0、来源隔离 3、已同步 3。两个联调样本保持已读且无星标；本阶段无新增发送、删除或账号开关修改。
- **回归**：138 项 Rust、94 项前端、11 项开发脚本测试通过；`npm run build` 内 UI 铁律检查、TypeScript 和生产构建通过，已有大分包警告仍存在。覆盖隔离/重启、旧确认/身份变更、恢复前强制取回、回滚、可信替代来源与会话缓存、只读拒绝/矛盾/正常新到达、未经证明的空目录保护、并发核查禁用及错误跨自动刷新保留。
- **预览**：`npm run desktop` 运行，新 app PID 6419 父进程 Tauri 6177；日志 `/tmp/yanxin-health-preview-ready.log`。仅在 Running/父子进程核实后绑定 UI，继续复用，不重装。PID/日志是本机临时证据，下次先重新确认。真实实时延迟、外部客户端改标记验收仍未补齐，本轮没有以重启补收充当 IDLE 验收。
- **下一步 SYNC-01B1**：新增独立的目录动作持久日志，在发送 COPY 前写入状态；不要复用幂等 read/star 队列的重启自动重试。能力发现 UIDPLUS/MOVE，校验源账号指纹、可信目录、UIDVALIDITY/散列及目标目录；解析 COPYUID 和目标 UID 命名空间，核对复制结果后更新来源。断线/确认丢失进入结果不明，禁止自动再次 COPY。先完成复制回归与两个授权账号的“雁信联调”样本验证，再实现 MOVE/归档/垃圾邮件/远端废纸篓；不使用 CLOSE/EXPUNGE 或永久删除真实邮件。
- **保留待办**：SYNC-01A3B 旧在线来源准确归属；SYNC-01B 目录动作；服务端已发送上传、规则服务端动作、存档范围/补存任务、FTS/五万封、主动逐封模式、转发/拖拽附件及发布/故障矩阵。主表仍是完整剩余清单，不能把本次隔离保护标成首版全部完成。

### 2026-10-05 服务器复制与设置间距续作检查点（20:40）

- **完成 SYNC-01B1**：阅读工具栏新增“复制到服务器文件夹”，组合既有 shadcn Dialog/Field/Select/Button/Skeleton；来源仅可信活动 IMAP 关系，目标为同账号可选择且未隔离目录。设置页新增“服务器文件夹操作”，任务用中文目录名展示，实际命令保留服务器原始路径。服务器状态同步、目录来源检查和文件夹操作卡片之间增加 24px 间距，核查按钮与说明额外增加 8px，原生截图核验通过。
- **持久任务**：`directory_operations.rs` 使用独立日志，不复用幂等标记队列。状态 queued → preparing → submitted → confirmed/verifying → completed；preparing 重启可以重新预检，submitted 重启进入 uncertain，confirmed/verifying 仅允许只读核对。相同账号/来源/目标去重，取消只允许提交前或明确失败任务；结果不明没有重试/取消入口。存档备份排除目录任务，恢复不重放服务器请求。
- **协议与来源保护**：提交前检查 UIDPLUS 或 IMAP4rev2、账号指纹、可信目录、目标 UIDVALIDITY、源 UIDVALIDITY 或完整 MIME/HEADER 散列；最后 SELECT 来源后才 COPY，持久 submitted/hash 先于网络命令。imap 2.4 会丢弃 tagged COPYUID，新增仅在 COPY 期间启用的有界内存响应捕获，不捕获登录凭据或 FETCH 正文。只接受本次 tagged OK 且单封来源/目标匹配的 COPYUID；目标 BODY.PEEK[] 全文 SHA-256 一致后，同事务关联新来源并完成任务。目标已有其他 mailId、身份/隔离变化、回执存储或关联失败均保留确认，不重复 COPY。显式 NO/BAD 可由用户修复后重试，断线/确认丢失进入 uncertain；已保存确认的错误每分钟只读核对。
- **真实开发预览 COPY 验收**：后端保持稳定期间，原生阅读 QQ `ynzxj@qq.com` 的“雁信联调 20261005-新版 E”，从 INBOX `1763350225:4067` 复制到“其他文件夹/邮件归档”，目标确认 `1582296105:1703`；随后企业邮 `lalis@chaizhou.cn` 的“Re: 雁信联调 20261005-1030 A”（回复 B）从 INBOX `1587179777:294` 复制到现有“已发送”，目标确认 `1587179777:58`。两项均保存回执并核对目标全文，原生设置显示“复制完成”。这是现有联调样本的服务器副本测试，没有新发 SMTP、移动或删除；两个测试副本保留在目标目录。最后中文标签修改后的重启只核查已完成记录，没有重复提交。
- **数据核对**：本阶段预览加载后为 9244 条元数据、5460 封完整存档（相较前阶段新增普通来信元数据）；复制前后这两项数量相同。E/B 原 INBOX 来源仍活动，本地 metadata hash、已读/无星标保持不变，新增目标来源关联原 mailId。腾讯异常根目录仍 532 条/267 活动，QQ 6223 条/3424 活动；本阶段没有恢复或删除旧 root 来源。复制校验读取的全文散列与在线列表 HEADER 散列是不同字段，不以二者相等作为判据。
- **回归与检查**：149 项 Rust、101 项前端、11 项开发脚本通过；`npm run build` 内 UI 铁律检查/TypeScript/生产构建通过，已有大分包警告仍在。新增用例涵盖精确 tagged COPYUID、断线/缺失/错误回执、显式拒绝、能力/UIDVALIDITY 变化、目标内容错误后的只读恢复、重启去重、回执/事务失败、隔离/身份变化、中文显示与 wire 路径分离、备份排除；界面覆盖无来源/非法目标、切换来源、异步旧响应、重复提交与任务安全动作。
- **最终预览**：`npm run desktop` 保持运行，app PID 15256 的父进程为 Tauri 15009，日志 `/tmp/yanxin-copy-preview-final.log`。Running 后才绑定新原生实例；设置页中文“收件箱 → 已发送 / 其他文件夹/邮件归档”与两个 completed 状态核验通过。只读 SQL 确认重启后仍只有两项 completed、原 COPYUID 未变化，没有再次 COPY。PID/日志是临时本机证据，下次重新确认并优先复用。
- **下一步 SYNC-01B2**：先补 MOVE 能力协商及持久日志扩展，设计源/目标命名空间、移动后的活动来源更新、回执丢失与跨目录收取冲突；无 MOVE 时的 COPY + 精确 UID 删除必须另行设计，不能使用普通 EXPUNGE/CLOSE 清除其他邮件。再接入服务端归档、垃圾邮件和废纸篓入口。本阶段仅实现 COPY，不声称 MOVE、SMTP 已发送上传或规则远端动作完成。SYNC-01A3B 旧在线来源准确归属、实时延迟/外部客户端标记、存档补存、FTS/五万封和发布矩阵继续保留。

### 2026-10-05 单封服务器移动与只读恢复续作检查点（21:25）

- **完成 SYNC-01B2A**：阅读工具栏新增“移动到服务器文件夹”，复用 COPY 的 shadcn Dialog/Field/Select/Button/Skeleton。独立日志新增 kind，迁移旧 COPY 表及唯一键时保留全部状态、回执和散列；COPY/MOVE 分开去重。MOVE 提交前要求可信活动来源和正数 UIDVALIDITY、UIDPLUS/MOVE 或 IMAP4rev2 能力，保存 submitted/hash 后只提交单封 UID MOVE，不使用 COPY + 普通 EXPUNGE/CLOSE 回退。
- **核验与并发**：同账号源/目标目录 gate；目标 UIDVALIDITY 与完整 BODY.PEEK[] SHA-256 一致、原目录 UIDVALIDITY 不变且原 UID 不再存在，才同事务关联目标/停用精确旧来源并完成。其他目录副本及本地原件不变。未完成的 read/star 意图阻止新 MOVE；移动待确认时该 mailId 的用户 read/star 更新回滚并提示，避免丢失意图或写入过时 UID。收取不能删除仍有目录任务的在线元数据。账号身份、隔离、源/目标关联冲突继续阻止完成。
- **未知结果保护与恢复**：支持 RFC 6851 的 untagged OK COPYUID，也接受匹配本次命令的 tagged 回执；冲突映射、错误源编号/目标命名空间、断线、缺完成响应均不算成功。MOVE 的 NO/BAD 也可能已部分执行；有可靠回执则只读核对，无回执则 uncertain，绝不自动再次 MOVE。设置页 uncertain MOVE 仅提供“只读核对”：先由用户刷新目标目录，必须找到同 mailId 的唯一可信、稳定编号候选，保存 observed 证据；仍由后端重新读目标全文并核对原 UID 消失。没有候选、多候选、内容不同、命名空间变化或原 UID 仍存在不会完成。observed 与服务器 COPYUID 明确区分；不通过 Message-ID、HEADER hash 或序号猜测成功。
- **真实 QQ 验收**：只移动前阶段创建的 E 测试副本，其他文件夹/邮件归档 `1582296105:1703` → 其他文件夹/恰饭。首次服务器返回的 COPYUID 不匹配，任务 `1ef93dd4-8018-4e62-b067-7a97250c6e6f` 保留 uncertain；当时诊断未保存具体错误编号，不能声称已定位服务器原因。刷新恰饭找到目标 `1624979665:12` 后，原生点击“只读核对”，全文 SHA-256 与提交前一致、原归档 UID 已消失，任务 completed/receiptOrigin=observed；未重发 MOVE。原 INBOX `1763350225:4067` 仍活动，旧归档精确来源 inactive，恰饭来源 active。后续诊断仅增加解析后的编号，未捕获凭据或正文。
- **真实腾讯企业邮验收**：只移动前阶段的 B 测试副本，已发送 `1587179777:58` → 垃圾邮件 `1587179777:43`。任务 `f3bdf635-df39-4f8a-a0cf-404ed8c865b8` 获得服务器 COPYUID 并通过目标全文/原 UID 消失核验，completed。原 INBOX `1587179777:294` 仍活动，精确旧 Sent 来源 inactive，新 Junk 来源 active。两份测试副本当前分别留在恰饭/垃圾邮件；没有新发 SMTP、永久删除、修改账号设置或向其他邮箱发送。
- **数据与原生 UI**：9245 条元数据、5460 封完整存档；相较前阶段新增 1 封普通来信元数据，移动没有新建邮件 ID。E/B metadata hash 与先前一致，均已读、无星标、在线阅读；核验使用完整 MIME hash，不与 HEADER hash 混为一谈。腾讯异常根来源仍 532/267 活动、QQ 6223/3424 活动，未恢复或清理。原生设置两个任务均显示“移动完成”，QQ 额外显示“目标全文与原目录只读核查通过”；目录检查与操作卡片保留 24px 间距，截图确认。
- **回归**：159 项 Rust、103 项前端、11 项开发脚本（合计 273）通过；UI 铁律检查、TypeScript/生产构建通过。新增覆盖旧日志迁移、标记意图/移动互斥及回滚、精确来源原子变更与其他 UID 保留、结果不明/重启不重放、元数据留存、MOVE 能力缺失、untagged/部分失败回执、原 UID 未移除/命名空间改变、人工只读候选唯一性/隔离/错误全文及 UI 安全动作。既有分包警告仍在。
- **预览与测试界限**：`npm run desktop` 保持运行，app PID 19116 父进程 Tauri 18872，日志 `/tmp/yanxin-move-preview-ready.log`；下次重新核实并复用。QQ 未知结果恢复入口开发时停止旧预览后重编译；恢复只做核查。企业邮移动期间后端保持稳定。本轮未新增实时到达或外部客户端改标记测试，不把重启补收当作 IDLE 延迟通过。测试中修改文档触发了前端页面重载，原生 PID 未改变；后续交互验收完成前不要编辑会触发 Vite 重载的文件。
- **下一步从 SYNC-01B2B 继续**：接入用户目录映射的归档/垃圾邮件/服务端废纸篓快捷入口，明确本地与服务器操作，复用当前 MOVE 日志和保护；无 MOVE 服务商兼容需先设计精确 UID 删除与部分执行恢复，不能盲目 EXPUNGE/CLOSE。回执错误且目标重复、旧源 UIDVALIDITY 变化等复杂冲突仍需要专门恢复流程。批量移动、SMTP 已发送上传、规则远端动作、SYNC-01A3B 旧在线来源准确恢复、存档补存/范围、FTS/五万封和发布矩阵继续未完成。不要将本次单封 MOVE 标为整个首版完成。

### 目标目录下拉菜单续作检查点（2026-10-05 22:05，2026-10-06 整理）

- **已完成 SYNC-01B2B1**：复制/移动均组合既有 shadcn DropdownMenu，移除对话框、来源选择及二次确认。只读显示自动选定来源，选目标即持久记录任务，完成状态仍由服务器核验决定。普通目标保留完整中文路径；有效映射唯一、可选择、未隔离且不同于来源时提供归档/垃圾邮件/服务器废纸篓快捷项。缺失、冲突或当前目录显示禁用说明，All 不视为归档。原本地废纸篓按钮仍在本地操作。
- 明确服务器目录的来源失效时提示刷新，禁止换成 INBOX 或其他副本。全部收件箱优先可信 INBOX，已发送聚合按有效 sent 角色，其他聚合优先规范收件来源；歧义要求打开具体目录。先读缓存，空缓存才发现目录；过期请求及重复点击不能覆盖新邮件或重复入队。
- **真实 QQ E**（mailId `d6e23939-9fc3-4ac0-be8d-0445f17bbb0a`）：受控副本恰饭 `1624979665:12` 移回邮件归档，任务 `2e2ec322-daba-4106-b041-53601a11175e`。COPYUID 返回 validity `1624979665`，预期目标 `1582296105`，source UID `12` 一致但目标命名空间错误；未确认且不重发。刷新目标找到唯一 `1582296105:1704` 后只读核对全文与原编号消失，receiptOrigin=observed，completed。INBOX 原件 `1763350225:4067` 仍活动。
- **真实企业邮 B**（mailId `2c9304af-f579-465c-b2c0-bf0a0b1a8f80`）：垃圾邮件 `1587179777:43` 经“移到服务器废纸篓”快捷项到 Deleted Messages `1587179777:15`，任务 `59a422f7-ea2d-43d3-91d4-edbcfe583fd5`；随后直接选择已发送恢复到 `1587179777:59`，任务 `a37218f9-42ad-439d-9c8b-a1d5eaafdff8`。两次回执、目标全文及原编号消失均通过。原 INBOX `1587179777:294` 未动。旧 Deleted Messages 阅读页实际提示来源失效，没有自动改为移动另一个副本。
- 两份测试副本恢复到原副本目录（QQ 邮件归档、企业邮已发送，UID 更新），原收件箱、read/star、metadata hash 保持。22:01 核查 9246 元数据、5460 完整存档；企业根来源 532/267、QQ 6223/3424 保持；7 个目录任务全部完成。无 SMTP、永久删除或账号映射修改。普通新邮件不计 IDLE 延迟验收。
- 原生验证固定中文来源、目标直接提交、当前目录/不可用映射禁用和菜单布局；真实执行服务器废纸篓快捷操作。两个账号未配置 archive 角色，缺失提示已实测；配置后归档动作仅由交互测试覆盖，未修改真实映射。
- **111 项前端、UI 铁律检查、TypeScript 和生产构建通过**，覆盖来源失效/歧义、映射、缓存/空缓存、失败/重复/过期请求。后端未改，159 项 Rust 与 11 项脚本为上一阶段结果，本轮未重跑。既有大分包警告仍在。实际移动期间后端稳定，开发应用 PID 19116 的父进程为 Tauri 18872；未安装新包。
- **下一步 SYNC-01B2B2**：无 MOVE 的分阶段持久任务须先 COPY 保存可靠回执并核对目标全文，再核验来源全文/UIDVALIDITY，使用精确 UID 标记删除及 UID EXPUNGE；禁止普通 EXPUNGE/CLOSE。网络写入前记录阶段，中断不能重复 COPY 或按不明结果删除。当前版本明确拒绝无 MOVE。随后继续已发送上传、规则远端动作、旧异常来源恢复、补存/FTS/阅读模式/附件及上表待办。

### 无 MOVE 兼容移动续作检查点（2026-10-06 10:25）

- **已完成 SYNC-01B2B2A**：优先使用原生 MOVE；服务器没有 MOVE/IMAP4rev2、但具备 UIDPLUS 时，使用同一个单封移动任务分阶段执行 UID COPY → 保存精确 COPYUID → 核验目标全文/命名空间 → 核验原目录 UIDVALIDITY 与精确来源全文 → 持久记录原目录移除边界 → UID STORE 精确编号添加 Deleted → 回读确认该编号的 Deleted → UID EXPUNGE 精确编号 → 重新核对目标全文与原编号消失 → 同事务更新活动来源。禁止普通 EXPUNGE/CLOSE；没有 UIDPLUS 的服务器在写入前拒绝。保留本地 MIME、附件及其他 UID 副本。
- `DirectoryOperation.strategy=copy-delete` 存在 JSON 数据中，旧 COPY/MOVE 日志没有该字段时仍走原生只读恢复，不改变旧任务含义。复制回执保存后为 cleanup_pending；核验中 cleanup_running；首次原目录写入前原子改为 cleanup_submitted。进程中断时前者可恢复待核验，后者恢复 cleanup_uncertain；结果不明不自动再复制或再次移除。
- 目标/来源核验失败在 cleanup_blocked 保留两个副本；原目录写入后的失败为 cleanup_uncertain。设置页区分状态，提供“只读核对”及有回执的兼容移动“继续移除原目录”。只读动作只检查目标全文与原编号消失；主动继续仅安排移除阶段，仍重新核对两个副本、账号身份、隔离、活动来源、未完成 read/star 与目标编号关联，绝不重发 COPY。原生 MOVE 或缺回执的任务没有继续移除按钮。
- **170 项 Rust、113 项前端、UI 铁律检查、TypeScript/生产构建通过**。新增协议/持久化回归覆盖各写入边界断线、重启前后阶段、来源/目标全文及命名空间变化、能力消失、缺/错误 COPYUID、数据库提交失败先于网络写入、Deleted 未回读不 EXPUNGE、原编号已消失不写入、唯一 UID 与其他标记/来源/本地原件保留、显式继续不重复 COPY；已有原生 COPY/MOVE 回归通过。11 项开发脚本为上一阶段结果，未修改脚本未重跑。既有大分包和 vendor 警告仍在。
- **开发预览已重建并启动**：10:20 Tauri 输出 Running 后确认 app PID 25859 为 Tauri PID 25605 的子进程，再绑定 UI。原生核验测试 B 正文、固定“从收件箱”的移动菜单、缺归档映射禁用、中文目标列表、任务卡片的新恢复说明与 7 个旧完成任务；旧 observed/服务器回执结果不变，存档仍为 5460。未安装新应用包；本轮无新增 SMTP、真实移动/删除或账号映射修改。
- **验收限制**：当前两个授权邮箱支持 MOVE，本阶段没有强制隐藏能力来冒充真实无 MOVE 验收。兼容分支目前为合成协议和真实代码持久化验收；其真实服务商行为、专门故障演练仍待 SYNC-01B2B2B。旧“其他文件夹”异常根来源仍隔离，不能按 UID 猜测目录；目标多副本、UIDVALIDITY 变化继续保留未完成，尚无强制选择/放宽核对的恢复入口。
- **下一步入口**：先阅读 `network.rs::cleanup_move_session`、`directory_operations.rs` 与本节，检查 Git HEAD/status；对 SYNC-01B2B2B 建立真实能力/恢复矩阵（授权账号之外需先确认测试范围）。没有适用真实账号时继续 FOLDER-03B2 的 SMTP 成功后服务端已发送上传，另建非幂等 APPEND 持久阶段及确认丢失防重复，不能复用 read/star 的自动重试策略。规则服务端动作、SYNC-01A3B 旧来源恢复、保存范围/补存、FTS/五万封、可切换阅读和附件待办仍未完成。

### GitHub Release 与应用内更新检查点（2026-10-06）

- **UPDATE-01A 代码完成**：首次推送 `43d858d`，正式应用启动后及每 6 小时检查 GitHub Release；有新版本才在“本地优先”前显示图标。更新中心使用 shadcn Dialog/Button/Progress/Alert，显示版本、纯文本发布说明、下载进度与失败，下载签名校验后才提供安装并重启；下载失败不安装，重启失败只重试重启。写信窗口未关闭时阻止安装，开发预览不下载安装。
- 官方 tauri-plugin-updater 注册与权限已配置；端点 `https://github.com/yn-zxj/yanxin/releases/latest/download/latest.json`。保持产品名和 `dev.maildesk.desktop`；重启前等待当前收取/SMTP 锁并保存窗口状态。
- **UPDATE-01B 构建启动**：Checks run `37407187998` 成功；Release macOS run `37407257846` 已通过登录后手动启动，构建结果尚在核验。两架构各自产出 DMG、app.tar.gz、sig，汇总检查齐全后生成 latest.json 并创建草稿 Release；禁止覆盖已发布版本。GitHub CLI 已登录仓库管理员账号，私钥通过 stdin 写入 Actions Secret，未进入仓库/日志。
- 更新密钥在 `~/.config/yanxin-release/updater.key`（0600），不可重新生成替换，须保留仓库外备份。使用 `npm run release:secrets` 核对本机公钥再上传；`npm run desktop:build` 从本机匹配的密钥构建签名更新包。用户确认无 Developer ID 证书，当前没有 Apple 分发签名/公证；更新签名不替代 Apple 身份签名，首次安装及签名身份变化仍可能触发系统/钥匙串确认。
- **本地验证**：120 项前端、170 项 Rust、13 项脚本、UI/TypeScript/生产构建通过。原生开发预览 Running 后确认 app PID 36686 的父进程为 Tauri 36422，验证设置页“关于与更新”、更新中心布局、检查状态、无正式发布时的失败反馈且顶部无更新图标。两个账号和 5460 本地存档保留；未发送测试邮件或改动真实远端来源。
- **下一步**：等待本机签名包及 run `37407257846` 完成，核对两架构资源、签名和 latest.json，再记录草稿/发布状态。首次含更新器的正式版需安装一次；后续新版本才可真实验收检测→下载→替换同一应用→重启→版本/账号/存档保持。不能把模拟测试或开发预览检查计为真实自更新成功。后台原有 SYNC-01B2B2B/FOLDER-03B2 等待办保持不变。发布步骤见 UPDATES.md。

### 更新原位替换与流水线修复（2026-10-06 11:40，进行中）

- run `37407257846` 首次两架构及草稿汇总成功，下载两个实际归档并用配置公钥验证签名、清单和 URL。v0.1.0 曾发布；临时 0.0.9 实际显示更新入口、完成下载/签名校验和原位替换到 0.1.0，进程重启但窗口未恢复，不能计为完整升级通过。
- 已定位 CI 原始 .app 缺完整 CodeResources 签名，`codesign --verify --strict` 失败；完整重新签名后同一 CI 应用可打开。因此 0.1.0 已标为 prerelease 并撤出 latest，保持原 tag/资源用于溯源；新修复版 0.1.1 明确 `signingIdentity="-"`，CI 同时检查 CodeResources 与完整 codesign 验证。本机 0.1.1 完整签名、更新归档签名已通过。
- 用户看到的失败 run `37408322858` 是发布 v0.1.0 产生 tag push 后又触发构建，最终步骤拒绝覆盖已发布版本，非解析宏警告导致失败。新流水线提前检测已发布版本并安全跳过构建，仍禁止改写已发布资源；后续验收实际重复版本的 skipped/success 结果。
- 旧 nom 5 的 do_parse 宏表达式末尾分号通过局部兼容宏修复，不全局屏蔽警告；补显式借用生命周期、移除未使用 enum 载荷；has_source 仅为测试辅助方法，改为 cfg(test)。已通过 170 项应用 Rust 和 39 项 imap-proto 单元测试，本机编译未出现此前 Rust 警告。
- 统一格式并新增 Prettier/cargo fmt CI 检查；CI Rust 固定为 1.91.1，Actions checkout/setup-node/upload/download 升至支持新运行时的 v6。底部硬编码版本与预览字样改为实际 native 版本/运行模式，更新中心与底部一致；IMAP 客户端 ID 版本跟随 Cargo 版本。
- 已通过原有 120 项前端、13 项脚本、生产构建及 UI 检查；新增运行版本优先于前端包版本的回归后，更新中心 8 项通过（总前端预期 121）。0.1.1 GitHub 构建、两架构归档签名及真实 0.1.0→0.1.1 原位更新/重启仍待执行。测试应用在 /tmp，未替换 Applications 中现有安装，存储标识和公钥未变；账号与本地存档保持。后续补确切结果再标记 UPDATE-01B/01C 完成。

### 2026-10-07 更新验收续作检查点（0.1.2）

- 0.1.1 的 run `37410372353` 已全部通过并发布，两个实际归档通过更新公钥验证、完整 codesign 验证及架构检查。Checks run `37410341315` 通过 121 前端、170 Rust、39 解析器及格式检查。发布后的 tag 再触发 run `37460122538` 成功，build/draft 为 skipped，验证同版本不再报失败。
- 在 /tmp 的实际 0.1.0 应用中检测到 0.1.1、下载并校验后点击安装重启，原位文件版本为 0.1.1、签名有效、可执行文件 SHA-256 与 GitHub 归档一致，新进程已启动。但 CUA 仍读不到窗口；没有收到用户关于是否关闭窗口的回复，尚不能把窗口自动恢复计为通过。本机另行正常启动 0.1.1 时，设置和底部显示 0.1.1/Alpha，两个账号及 5460 本地存档保留。
- **0.1.2 已推送 `32178a7`**：非 --autostart 启动在 RunEvent::Ready 主动显示/聚焦主窗口，并记录启动版本与实际可见状态；开机自启仍后台启动。更新器不改标识/公钥。download-artifact 更新到官方 v8.0.1（node24），处理 v6 遗留 Node 20 提示。
- 本机 121 前端、170 Rust、13 脚本、UI/格式/生产构建通过，0.1.2 完整签名包构建通过。新 Checks run `37578914629`、Release run `37579057964` 已启动；下一步等两架构签名检查/草稿完成，下载实际包核验后发布，再从实际 0.1.1 验收原位替换、启动日志和原生窗口/底部版本。
- 最新工具/应用状态须重新检查；不要操作仍在重编译的原生应用。开发预览正恢复到 0.1.2，日志 /tmp/yanxin-012-preview.log。日志/临时包不代替本检查点。原有 SYNC-01B2B2B/FOLDER-03B2 等待办继续保留，UPDATE-01C 窗口验收尚未完成。

### 2026-10-07 0.1.2 发布与原位升级结果

- **GitHub 全绿**：Checks `37578914629` 和 Release `37579057964` 成功；真实两架构完整签名、归档签名及 latest.json 版本/URL/签名已核对，0.1.2 已发布为 latest。新版 download-artifact 使用 node24，本次日志没有此前 Node 20/分号/借用生命周期警告；既有前端大分包提示及未提供 Apple 公证凭据的提示继续明确保留。
- **真实升级**：从 GitHub 下载验证过的 0.1.1 Apple Silicon 包，在 /tmp/yanxin-update-smoke/雁信.app 打开，检测到 0.1.2；应用内下载后提示签名校验完成，点击安装并重启。同一目录的 Info.plist 变为 0.1.2，完整 codesign 通过，运行文件 SHA-256 `ae818767ae9bcb1636ef7eaadfc7521cf6dd5b61162c4d7faa1c24d39989f2ce` 与实际 GitHub 归档完全相同；新 PID 15297，启动日志 14:16 明确“雁信 0.1.2 启动完成，主窗口已显示”。没有 SMTP 测试发送或改变账号配置。
- **保留验证**：只读 immutable SQLite 查询确认 2 个账号和 5460 完整存档；没有改存储/钥匙串标识、更新公钥或删除存档。直接查询只读 WAL 模式曾失败；使用 immutable URI 读取已落盘状态，未修改数据库。
- **视觉证据与限制分开**：自动重启后 CUA 返回 noWindowsAvailable；用户没有回答关于是否关闭窗口的可选问题，不能把即时窗口截图计为通过。停止该新进程后，正常打开已经原位升级的同一包，原生设置/底部显示“雁信 0.1.2 · Alpha”，账号及 5460 存档正常。这是正常重新打开的证据，不冒充自动重启时的视觉证据。主窗口可见日志属于实际自动重启结果。
- **完成与继续**：UPDATE-01A/B/C1 完成；UPDATE-01C2 保留上述视觉/权限/签名与跨设备矩阵。发布流程已可使用，后续版本按 UPDATES.md 的相同密钥、版本一致及草稿核验流程发布；不覆盖已发布资源。原有 SYNC-01B2B2B/FOLDER-03B2、FTS/五万封、附件/规则/保存范围等开发待办继续保留。首版仍为 Alpha。

## 2026-10-07 README 与展示截图

- [x] README 调整为正式项目介绍：主要功能、下载安装、应用内更新、邮箱配置、数据边界与开发入口。
- [x] 使用 0.1.2 浏览器演示模式采集收件箱、写信和过滤规则三张截图；账号及邮件均为虚构示例，没有使用真实邮箱截图或发送邮件。
- [x] 详细功能与开发签名说明迁入 `docs/USAGE.md`；截图来源及隐私审核要求记录于 `docs/screenshots/README.md` 和 `AGENTS.md`。
- [x] 三张截图逐张视觉检查，Markdown 格式、本地文件链接与 `git diff --check` 通过。本轮仅修改文档和图片，不改动应用代码。

## 2026-10-07 阅读模式续作检查点（READ-01B1）

- **已完成**：列表“全部 / 未读”右侧新增 shadcn DropdownMenu 单选菜单，可选择“按对话分组”或“逐封邮件”。显示方式存入本机 localStorage，切换账号/分类及重开应用保留。默认仍按对话分组。
- **查询与操作**：Query 新增受类型约束的 listMode，旧请求默认 conversations；messages 模式不聚合回复链，匹配数量与加载上限按单封计算，保留账号/目录/搜索/来源隔离约束。阅读面板只展示当前邮件；自动已读、批量已读、本地归类与废纸篓仅处理选择项，切换模式清空批量选择及旧邻近导航。旧会话请求返回后不会继续按旧模式标记整条回复链。
- **验证**：125 项前端、171 项 Rust 测试通过；覆盖模式记忆、查询范围与分页、单封正文及导航、批量操作范围、模式切换时延迟会话请求。`npm run check:ui`、`npm run format:check`、`cargo fmt --check` 与生产构建通过。既有 Vite 大分包/混合导入警告仍存在，不计为性能验收。
- **测试清理**：完整前端回归首次在 125 项断言通过后报告 Sonner 退出动画的定时器晚于 jsdom 销毁。App 测试清理先关闭通知并等待其 200ms 退出动画结束，再卸载根节点；完整回归重新运行确认退出状态。
- **真实开发预览**：复用 `npm run desktop`，确认新原生 PID 19406 的父进程仍为 Tauri。检索已有授权联调样本：按对话显示 3 封回复链，逐封显示当前原信 HTML；上一封切换到单封回复纯文本，模式菜单布局无挤压。恢复按对话并清除搜索。没有新发 SMTP、移动、删除或保存账号配置，也没有将真实邮箱截图写入文档。
- **下一步接续**：READ-01B2 的连续阅读到加载边界时自动加载及更多快捷键；后端主线仍为 FOLDER-03B2 的 SMTP 成功后服务端已发送上传，需要独立非幂等 APPEND 状态与确认丢失防重复。SYNC-01B2B2B 真实无 MOVE 验收需适用且经授权的账号；两个现有账号均支持 MOVE，不能以模拟去除能力冒充真实验收。旧在线来源恢复、规则远端动作、存档范围/补存、FTS/五万封、附件和 UPDATE-01C2 等待办保持未完成。
- **发布状态**：本轮保持 0.1.2 Alpha，不创建标签或发布包；该功能目前仅在开发代码与预览中。阶段提交号以 Git HEAD 为准，接续先检查工作树及本节。

## 2026-10-07 连续阅读边界加载检查点（READ-01B2A）

- **已完成**：无已加载下一封且还有匹配结果时，正文“下一封”或 ⌥↓ 请求增加 200 条并打开下一封；会话及逐封模式均使用当前账号、目录和筛选条件。已有邻近邮件时继续直接切换，最末尾禁用下一封。
- **边界与异步保护**：加载中阻止重复导航，提供 aria-busy 和状态说明；失败保留正文与原查询上限，可以再次尝试。切换账号、分类、筛选、搜索、显示模式或选择其他邮件，以及组件卸载，都会取消旧导航的后续作用。未读邮件移出列表时，保留原邻近关系，仅允许新加载的较旧结果延伸末尾，避免跳到新收到的来信。
- **验证**：新增 8 项交互测试，App 37 项、完整前端 133 项通过；覆盖两种模式的第 200→201 项、返回导航、真正末尾、未读移出、失败重试、重复快捷键、分类/模式/选择变化时迟到的结果，以及新筛选排除当前邮件后禁用旧位置。最终 UI 检查、格式检查和生产构建通过；原有 Vite 大分包及混合导入警告仍存在。后端代码未改动，本轮未重复 Rust 验收。
- **原生预览**：复用现有开发应用 PID 19406（父进程 Tauri 16092），没有重启补收。全部收件箱首批显示 200 / 3697；打开首批末尾后点击“下一封”，新加载的较旧邮件正确显示；⌥↑ 返回首批最后一封。最后回到普通全部收件箱。正常打开操作会标记阅读到的邮件及其回复链已读；没有发送、移动、删除、账号配置修改，也没有把真实截图加入文档。
- **限制保留**：前端仍按累计 limit 扩展，最多 5000 条；后端依然先查询完整匹配元数据再截取，不是游标分页，也不代表 FTS/五万封性能验收完成。持续增加列表的 DOM 数量仍需搜索与规模阶段处理。
- **下一步入口**：FOLDER-03B2 的服务端已发送上传：先设计 SMTP 接受后独立 APPEND 持久阶段、完整 MIME/Message-ID 核对与确认丢失防重复，再接入已发送目录映射及任务反馈。READ-01B2B 更多快捷键、真实无 MOVE/复杂冲突、旧来源恢复、规则远端动作、存档补存/范围、转发/拖拽附件、FTS/五万封及发布矩阵继续保留未完成。本阶段保持 0.1.2 Alpha，代码尚未发布；提交号以 Git HEAD 为准。

## 2026-10-07 已发送服务器副本检查点（FOLDER-03B2A1）

- **持久状态**：新增独立 sent_uploads 日志。SMTP 确认和任务入队同事务，普通/定时发送均使用 outbox 冻结 MIME；历史记录不自动补传，只能在“发送记录”主动安排。未提交的 preparing 在启动时恢复 queued；submitted 转为 uncertain，确认丢失绝不自动再次 APPEND。保存回执后的恢复仅查询。POP3 不安排上传。
- **提交保护**：核验账号指纹、启用状态、原件散列、唯一有效已发送目录与隔离状态；绑定目录 UIDVALIDITY。查找并验证已有副本，提交前重新核对账号/映射；记录 submitted 后才发送一次 APPEND，使用 Seen 及原始 Date。APPENDUID 严格校验命令 tag、目录命名空间及单 UID；缺少回执时按唯一内容只读发现。命令前明确拒绝且未传 MIME 才允许 retry；其他结果不明只允许 verify。不使用 CLOSE/EXPUNGE，不删除服务器邮件。
- **内容兼容**：保留全部原始邮件头、完整 MIME 正文和附件；允许服务器增加追踪邮件头。腾讯企业邮在完整 multipart 结束边界后额外增加最多两个空白 CRLF，仅在比较中兼容，不修改或删减原件。QQ 自动副本改写 Message-ID，核查只在 QQ 预设启用，要求生成的 multipart 边界、其余原始邮件头、完整 MIME 内容和唯一候选一致；按 Date 邮件头范围查找；服务商返回过宽结果时最多核对 1000 个邮件头，每批 50 个，仅符合全部原始邮件头的候选才读取完整 MIME，全文候选超过 20 个停止。多个匹配、内容修改或命名空间变化均不猜测。
- **回复与存档**：保留原始 Message-ID 并另存已核实的 serverMessageId；会话索引同时识别两者，回复使用服务器标识，副本显示及本地操作按核实的标识去重。只为仍存在的本地发送记录绑定服务器来源；用户已清理的本地存档不会因后台上传完成而自动恢复。手动恢复本地原件不受收到邮件的在线阅读开关影响，保留已核实的服务器回复标识。原始文件与本地修改保留；上传日志不进入存档备份，恢复备份不会恢复可执行上传任务。
- **界面**：发送记录分开显示 SMTP 结果、本地副本和服务器副本；使用既有 shadcn Badge/Button。未提交失败提供“重试保存副本”，未知结果/已保存回执只提供“只读核对副本”，历史已确认记录提供“保存到服务器已发送”；没有自动 SMTP 重发。
- **回归**：184 项 Rust、136 项前端回归通过；覆盖真实传输前/后的状态、重启防重复、APPENDUID/无回执、内容与重复副本、账号/映射/原件变化、QQ 改写标识与会话引用、定时入队及存档清理/备份隔离。UI/格式检查和生产构建通过；既有前端大分包/混合导入提示继续保留。
- **真实 A**：企业邮 → QQ 的“雁信联调 20261007-已发送上传 A”在原生发送记录确认 SMTP 成功、本地副本保留；APPEND 已保存回执 1587179777:60。初次严格比较发现空白 epilogue 差异，任务停在未确认，没有重发；读取联调原件确认其余头及完整 MIME 完全保留后加入窄兼容，通过原生只读核对完成。QQ 实际收件和正文显示另行核验；发生在补查阶段，不记作 IDLE 延迟通过。
- **真实 B/C**：QQ → 企业邮的两封联调均确认 SMTP 成功，B 收件正文已在原生核验；QQ 自动保存但改写 Message-ID。B 的旧 APPEND 结果保持未确认；C 明确返回“Mail has saved by smtp!”且没有传输原件，保留为未提交失败。没有按标题猜测或强制重复上传；最终只读恢复/已有副本核对结果在下面追加。
- **下一步**：优先 RULES-02 的服务器复制/移动规则动作及失败解释，复用现有持久任务与来源保护；显式完整保存动作需先接入存档补存，不能把本地归类当成服务器操作。Gmail 标签、其他上传矩阵、真实无 MOVE、旧来源恢复、FTS/五万封、转发/拖拽附件及 UPDATE-01C2 继续待办。版本保持 0.1.2 Alpha，尚未创建发布包。原生数据、日志和临时诊断原件不进入仓库，接续先检查 Git HEAD/status 与本节。

### 2026-10-08 最终原生核对与接续

- **B 完成**：保持后端稳定，对旧未确认任务执行“只读核对副本”。批量预筛邮件头后，仅唯一完整 MIME 匹配的 QQ 自动副本通过；任务显示“服务器已发送副本已核对”。没有再次提交 APPEND，也没有 SMTP 重发。
- **C 完成**：对明确未传原件的失败任务选择“重试保存副本”；预查发现已自动保存的唯一副本，显示“服务器已有相同副本，未重复上传”。没有传输新的 MIME 或重新发送 SMTP。B/C 的服务器 Message-ID 已记录并用于回复引用与会话聚合，原始 MIME 不变。
- **真实结果分开**：A/B/C 均有 SMTP 接受和服务器副本完成记录；A/B 的实际收件及正文已在修复前的稳定开发预览核验，C 在后续原生收件箱也正常显示，重编译后的显示不计为实时延迟验收。没有测试发送到授权双邮箱以外的地址，没有删除任何服务器邮件，没有把真实截图或诊断 EML 加入仓库。
- **验证补齐**：184 项 Rust、136 项前端、UI/格式/生产构建通过；新增的批量回归用 30 个邮件头证明只读取唯一候选的完整 MIME，歧义副本继续拒绝。原生已在 Tauri 子进程 PID 33795 核验上述 B/C 结果；最后的测试文件修改只触发相同功能代码重编译，不重发任务。
- **完成边界**：FOLDER-03B2A1 的核心流程及两个授权服务商样本完成。大附件、真实定时上传、弱网/睡眠/账号变化和其他服务商仍属 FOLDER-03B2A2；Gmail 标签为 FOLDER-03B2B。新的发送通常无需手动处理，历史 B/C 的保护状态需用户主动恢复，不能把它们当成持续自动上传稳定性矩阵。
- **下次从 RULES-02 接续**：先核对规则数据结构和本地/服务器动作的区别，接入 COPY/MOVE 持久任务及命中/失败反馈。涉及已隔离来源或尚未确认的目录操作应保留失败说明，不按 UID 猜测，也不通过普通 EXPUNGE 永久删除。保存范围/补存、在线正文规则、FTS/五万封、转发/拖拽附件和发布矩阵仍未完成。

### 2026-10-08 Google OAuth 本机测试配置

- 用户提供的 Google JSON 已确认是 installed 桌面客户端；Client ID 与 secret 仅保存于被忽略且权限为 600 的 `.env.local`，不记录凭据值、不提交原始 JSON。
- 开发和本机构建启动器加载三个后端 OAuth 配置项，显式进程环境优先；拒绝从该文件加载 VITE 前端变量、签名密钥或 PATH。15 项脚本测试和格式检查通过。
- 开发预览已重启，核对编译产物包含匹配的默认客户端配置，进程由 Tauri 启动；用户可添加 Gmail、填写地址并在系统浏览器授权。尚未完成真实 Google 授权、令牌刷新与 IMAP/SMTP 收发验收；未修改 Google 控制台设置，也未向新增邮箱发送邮件。此配置不进入 GitHub Release，正式 OAuth 发布审核仍保留待办。RULES-02 主线等待本次测试配置完成后接续。

### 2026-10-08 Google OAuth 授权等待修复与真实连接

- Google 403 测试用户限制由用户在控制台添加本人账号后解除；先前应用确实未收到回调并超时，未把等待状态视为邮箱服务器故障。
- Google 桌面客户端回调使用与监听一致的 IPv4 回环地址及临时端口；保留 state 校验及 PKCE。界面以 Tauri Channel 单次请求展示浏览器授权、令牌交换、收件/发件验证、保存阶段；等待浏览器时提供 shadcn 取消按钮，后端取消会结束监听且不保存账号。拒绝回调立即反馈，3 分钟超时给出重新授权说明。等待浏览器不持有全局收取/发送锁；编辑账号在授权后重新核对旧连接，防止覆盖变化。
- 用户完成浏览器授权，回调页面已返回收到授权；原生 PID 44478（父进程 Tauri 42087）确认 Gmail 账号已添加，历史邮件列表开始加载。账号添加成功意味着令牌交换及 IMAP/SMTP 连接测试均通过，不等于 SMTP 实际发送、令牌到期刷新、全目录成功或 IDLE 延迟验收。没有向 Gmail 或其他未授权地址发送测试邮件，没有把真实截图/凭据加入仓库。
- 4 项 OAuth Rust 回归及 4 项账号 UI 交互测试、UI 检查与生产构建通过；格式检查通过。覆盖回调 state/拒绝/无授权码、取消清理/重试、真实本机 HTTP 回调、超时、阶段提示与过期进度消息忽略。Gmail 标签语义、实际收发/刷新与其他异常矩阵、正式 OAuth 发布仍保留待办；后续主线继续 RULES-02。

### 2026-10-08 添加账号默认邮箱后缀

- 使用官方 shadcn InputGroup 与 Select 组合地址栏，QQ/Gmail/Outlook/网易默认展示已知后缀，只输入账号部分即可；网易可切换 163/126/yeah。完整地址粘贴自动识别，其他域名保留完整地址模式；企业邮箱、自定义邮箱及已有账号编辑保持完整地址输入。
- 内部账号地址、收件用户名与连接提交仍使用完整邮箱地址；网易地址切换继续适配对应 IMAP/POP3 与 SMTP 主机。没有新增账号、修改真实账号或发送测试邮件。
- 8 项后缀交互回归与既有 4 项账号/OAuth UI 测试通过；UI 检查、格式检查、TypeScript 与生产构建通过。原生开发预览已确认 QQ 默认后缀、完整地址粘贴及布局，网易切换到 126 后完整用户名及收发主机正确（PID 50182，父进程 Tauri 49935）。此项属于开发版，版本保持 0.1.2，下一主线仍为 RULES-02；Gmail 真实发信、令牌刷新与实时延迟等验收继续保留。

### 2026-10-08 RULES-02A 服务器规则动作与反馈

- **完成**：新增 serverCopy/serverMove，必须固定 IMAP 账号、来源目录及不同的目标目录。地址/目录控件保持 shadcn，目录显示中文但存储 wire 路径；POP3、暂停账号、Gmail 标签动作和服务器动作的正文条件不开放。旧规则通过缺省 sourceFolder 兼容，不改已有规则内容。
- **持久性**：rule_executions 与 directory_operations 在同一事务内入队；规则配置与邮件指纹防重入队，改名/停用/启用不改变动作指纹。重复扫描或再次执行不会重发已创建或失败的规则动作；隔离、来源失效/多来源、目标无效、未同步标记和移动冲突保留失败说明。只有未创建服务器任务的失败可以重新检查并入队；已有任务使用既有重试/只读核对保护。停用或删除规则不取消已创建任务，存档备份不携带规则任务。
- **覆盖**：新邮件自动匹配；同 MIME 在后续目录才发现规则来源时仍能触发，但不重复应用本地动作，保留规则顺序和停止语义。没有启用远端规则时重复收取快速返回，避免额外原件重读；已排队的远端任务继续使用现有工作线程、回执/全文核对、精确来源保护及结果不明防重发流程。
- **验证**：198 项 Rust、150 项前端全量回归通过；最终收取性能保护后另跑 10 项规则后端回归通过。覆盖并发防重、入队事务失败回滚、隔离失败/人工重试、结果不明、重启恢复、后来发现来源、本地停止顺序、变更/停用规则、来源歧义及备份隔离。4 项新增 UI 交互加既有目录/匹配回归共 23 项通过；UI/格式/生产构建通过。原生 PID 52940（父进程 Tauri 49935）已核验 QQ 中文来源/目标目录，预览“雁信联调 20261007-已发送上传 A”准确匹配 1 封；取消后无规则或服务器任务创建。没有实际 COPY/MOVE、发送邮件或删除真实邮件，未把真实截图放入文档。
- **接续**：RULES-02A 开发完成，RULES-02B 真实自动触发和服务端结果尚未验收，不能把只读预览计为完成。下次先检查 HEAD/status，再用授权双邮箱的单封联调邮件验收自动命中、历史执行、服务器结果及重复执行保护，测试期间保持后端稳定。之后推进按文件夹保存范围、单封/批量补存与保存任务；在线正文规则、Gmail 标签、搜索/五万封、转发/拖拽附件及发布矩阵继续保留。版本保持 0.1.2 Alpha，尚未新建发布包。

### 2026-10-08 RULES-02B 真实执行与历史扫描性能

- **真实发送与到达分开**：原生开发预览 PID 52940（父进程 Tauri 49935），企业邮 → QQ 仅发送一封明确联调主题的新邮件，无抄送/密送。13:35 SMTP 接受，本地已发送副本保留、服务器已发送副本核对完成；13:37 后台全目录收取新增该邮件并自动命中复制规则。本次属于定时补查触发，不记作 IDLE 即时延迟验收；没有重建补收来完成这一步。
- **自动复制**：固定 QQ、收件箱来源及唯一联调主题，预览为 0 后保存，再发送样本。规则自动创建一个 COPY，目标邮件归档回执 UID 1710，全文核对完成，收件箱来源仍有效。真实阅读面板显示完整测试正文。对已有邮件再次执行后，命中记录及服务器任务仍各为 1，没有重复复制。
- **历史移动及异常保护**：同一规则调整为邮件归档 → 恰饭，预览只匹配 1 封，主动执行已有邮件。QQ 返回错误的目标 UIDVALIDITY，任务停在 uncertain，不自动重发。第一次只读核对明确要求先发现唯一可信目标；后台目录刷新发现目标后，第二次只读核对确认目标全文及原目录 UID 已不存在，完成为目标 UID 13。收件箱原信仍保留，归档来源 inactive、恰饭来源 active；没有再次 MOVE，也没有永久删除服务器邮件。
- **数据边界**：企业邮发送原件 SHA-256 校验通过；QQ 账号保持在线阅读，联调记录 savedLocally=false，没有因复制/移动强制新增完整存档。目标正文已在原生阅读核验。规则最后停用，保留两条完成记录及联调邮件便于以后检查；没有把真实截图、EML、账号凭据写入仓库。
- **性能修复**：真实历史执行原先持续约 2 分钟，代码为每封邮件重新读取规则、读取并散列所有本地原件。现在每轮冻结规则顺序；无正文条件时扫描 body-free 元数据，仅候选加载当前完整记录及校验原件，保留停止语义与服务器队列保护。有正文条件时仍用完整已存正文。新版 PID 60828（父进程 Tauri 49935）在相同数据集原生点击后约 514ms 已显示处理完成；连续两次执行不新增任务。此为当前数据与主题规则样本，不能当成 FTS/五万封性能验收。
- **回归补正**：本轮重新运行发现上一阶段重复收取快速返回调整，使直接 apply_rules 在没有配置时跳过原件校验，原有 corruption_blocks_rules_and_restore 失败。已恢复完整执行的原件校验，仅重复收取且无远端规则仍快速返回。新增未匹配损坏原件不阻塞范围扫描、匹配损坏原件拒绝修改、正文条件及停止顺序回归；200 项 Rust 全量通过，最终代码再验证结果以日志及下次 Git HEAD 为准。UI 源码未改；真实 UI 使用既有规则/发送/只读核对入口。
- **继续入口**：按文件夹保存范围、单封/批量完整补存与持久保存任务。在线正文规则、Gmail 标签与 [Gmail] 容器目录兼容、真实 IDLE 延迟、无 MOVE/复杂冲突、搜索/五万封、转发/拖拽附件和发布矩阵继续未完成。版本仍 0.1.2 Alpha，没有发布新包。

### 2026-10-08 SAVE-01A 文件夹保存范围

- **策略与界面**：设置的 IMAP 账号操作新增 shadcn「文件夹保存范围」，每个可读取目录可跟随账号、完整保存或在线阅读。目录展示中文、提交原始路径，未知/不可选/重复目录及过期账号连接拒绝保存；消失的覆盖项需主动移除。账号编辑和徽标明确其开关是默认值；已有完整存档保留。POP3 使用账号设置。
- **收取与边界**：folder_retention 独立持久化。自动收取默认继续跳过垃圾/废纸篓，只有该目录明确选择完整保存才纳入。增量缓存按有效保存策略决定是否需要全文，开启目录留存后在线历史记录可在下一次该目录收取升级；关闭留存只保留邮件头/结构。FETCH 后重读最新策略，不能将邮件头当完整邮件保存；写入前再次核对，并以存档锁让范围保存与原件写入串行。
- **清理与迁移**：变更收件协议/主机/用户名导致来源变化、移除账号时清理覆盖；普通账号默认开关切换保留明确的文件夹覆盖。设置删除本地存档且选择停止保存时一并清除覆盖，旧 FETCH 不能重新发布存档。备份不含账号及服务器目录保存配置，恢复不复原自动下载策略。现有原件、发送副本和来源保护不变。
- **验证**：208 项 Rust、154 项前端全量通过；新增协议回归证明在线默认下目录完整 FETCH、垃圾目录明确纳入、在线目录只取 HEADER 并保留大小；策略回归覆盖持久化、账号隔离、失效输入、来源变更、已有原件、关闭留存/清理及备份，另覆盖服务器 Sent 目录遵守范围而已确认 SMTP 原件独立保存。4 项界面回归覆盖选项提交、继承/取消、失效目录/失败提示、账号切换时过期加载与保存完成忽略；UI/格式/生产构建通过。原有 Vite 大分包/混合导入提示保留。
- **原生预览**：PID 63224（父进程 Tauri 49935）确认真实 QQ 中文目录、账号默认在线阅读、垃圾邮件完整保存选项、布局和取消。未点击保存真实范围，没有额外下载整目录、发送/移动/删除邮件；真实截图只用于检查，未加入文档。最终后端已重启为 PID 63680（同一 Tauri 父进程）；代码与合成协议验证不冒充实际范围下载验收。
- **接续**：先实现 SAVE-02 持久补存任务，网络读取完整原件并核对可信来源后原子升级同一邮件、保留标记/归类与来源。提供单封/批量入队、失败/重试/暂停反馈，任务不进入备份；用授权联调样本做实际完整补存验收，再完成 SAVE-01B 连接引导和待保存数量。版本保持 0.1.2 Alpha，尚未发布。

### 2026-10-08 SAVE-02A 持久补存与附件字节修复

- **入口与范围**：阅读面板的在线邮件提供完整保存按钮，会话内每封菜单也可单独保存；多选工具栏可以批量补存。逐封只处理选项，会话模式展开整条回复链并去重，单次最多 5000 封。设置/存档管理的 shadcn 任务卡显示最近 100 项和实际失败原因，支持单项及全部待保存的暂停、继续与取消。入队提示与完成状态分开，演示模式不冒充服务器下载。
- **持久与原子性**：archive_jobs 按 mailId 唯一；重复入队不会重复下载。每次人工重试重新核对当前账号与可信来源，冻结账号连接、文件夹、UID/内容标识及元数据散列。批量入队同事务；下载为只读 FETCH/RETR，完成前再次核对来源/账号/任务 revision，并核对完整原件或完整邮件头的散列、Message-ID。落盘、同一邮件升级和任务完成受存档锁/数据库事务保护，保留原 ID、日期、标记、覆盖、本地归类、废纸篓与来源；不自动重跑过滤规则或触发服务器动作。
- **恢复边界**：退出时 running 在下次启动转为 queued，并增加 revision；可安全重新读取，不能写回旧进程结果。暂停/取消会撤销在途发布；账号移除或本地清理的停止保存会取消相关未完成任务。备份不携带任务。来源被隔离、同一目录有多个编号、元数据变化或不同本地记录已占用相同完整散列时明确失败，不猜 UID、不丢弃独立本地状态。重试重新下载整封，不是按字节断点续传。
- **真实小批量**：稳定原生 PID 66265（父进程 Tauri 49935），只选择授权双邮箱的联调样本：RULES-02B 单封成功（4087 字节）；批量 A/B/C 三封完成（4112/4374/4402 字节）。原 Mail ID、有效收件箱/目标来源保留；两个账号仍为在线阅读、没有修改自动保存范围。重复批量安排已保存的 RULES-02B 返回 0 待补存、1 已有完整存档，不产生第二个任务。本地原件 SHA-256 均匹配。
- **附件发现及修复**：生成 103 字节纯文本附件，仅企业邮 → QQ 发送两封明确联调主题，无抄送/密送。第一封 SMTP 接受、自动到达及完整补存均成功，但收件附件为 106 字节；原因为附件自动选择 7bit，SMTP DATA 将三个 LF 变为 CRLF，补存保留了收到的原件。文件附件与内嵌图片现明确使用 Base64；回归覆盖 LF、CRLF/孤立 CR、NUL/高字节、UTF-8 文件与 ASCII SVG 在传输规范化后逐字节一致，不改旧发送记录原件。
- **修复后真实复测**：新原生 PID 67654（同一 Tauri 父进程，最终保护回归后已更新为 68924），SMTP 确认后 QQ 在线收件，再单封完整补存。发送端本地原件、QQ 补存原件 SHA-256 均匹配其散列；双方解码附件均为 103 字节、与生成文件逐字节一致，QQ 任务 completed、账号默认仍为在线阅读，正文/日期/附件入口正常。六个补存任务全部完成，本地存档从 5464 增至 5472，其中两个新增 SMTP 本地副本、六个显式补存副本。未发送到双邮箱以外地址，未移动/删除真实邮件；真实截图只检查，不加入文档。
- **实时问题单独记录**：首封 SMTP 19:21:21.304，QQ 首次缓存 19:22:48.502；复测 SMTP 19:40:46.479，QQ 首次缓存 19:43:17.779。按 SMTP 接受到发现为约 87.2/151.3 秒；按记录的服务器内部日期为约 89.5/153.8 秒。两封发送至到达期间后端稳定、无手动收取，日志为收件箱新增 1。这不是即时 IDLE 验收通过；已连接日志不足以证明推送及时，必须排查推送、IDLE DONE 和收件箱调度阶段。
- **验证与继续**：221 项 Rust、160 项前端全量回归、UI/格式/生产构建通过，既有 Vite 大分包/混合导入提示保留。新增补存回归覆盖状态/重启/备份、批量回滚、并发意图与原状态、来源/账号/散列变化、取消及清理后迟到结果、正文/附件、会话范围与不同记录碰撞；界面覆盖单封与两种批量模式、状态/错误和重复点击；归档后原件散列变化时阅读面板重新读取正文/附件，避免沿用旧内容。自动收取已保存另一原件时，旧补存不能错误标记成功。下一步优先 SYNC-02 真实延迟诊断与修复；然后 SAVE-01B 的连接后范围/磁盘引导、待保存数量/保留期提示与 RULES-03 保存规则。大附件/弱网/睡眠和别的服务商、来源合并恢复、FTS/五万封、转发/拖拽附件及发布矩阵继续未完成。版本保持 0.1.2 Alpha，没有创建发布包。

### 2026-10-09 SYNC-02A 通知分发与新邮件优先

- **代码与原因**：此前 `wait_with_timeout` 返回后才触发收取，但 IMAP 库会先发送 DONE 并等待确认。现在 `ObservedStream` 完整解析 EXISTS/EXPUNGE 后立即通过回调向独立收件调度器发信号，回调不持有活动锁；注册在返回、错误及 unwind 时撤销。继续忽略 keepalive、重复数量与 RECENT；取消/过期监听仍由原代际校验忽略。未改为可写 SELECT，没有绕过目录核对。
- **下载顺序**：此前先批量回读数千封旧邮件标记，再取新原件。现在冻结旧 UID 集合，先按新到旧检查/下载并发页面更新，再回读旧 read/star 与缺失日期；仍在目录 gate 内核对账号、来源和 UIDVALIDITY，全部读取成功才对齐来源。旧标记合并仍保护本地未完成意图；没有省略旧标记回读。
- **诊断**：最近活动区分“服务器实时通知”“监听连接后补查”“定时补查”，记录毫秒时间、排队、连接/认证、目录准备/等待、新邮件检查阶段与整轮结束耗时。通知线程只发内存消息；数据库诊断写入在收取任务里执行。结束耗时可能远大于首封邮件入库时间，不混为收件延迟。
- **协议回归**：延迟 DONE 确认的合成服务器只有在独立回调已收到通知后才放行，证明新通知不被 ACK 挡住；测试同时确认回调在活动锁外。另覆盖 unwind 注册清理。新邮件协议用例检查页面通知已发出且来源已入库时旧 FLAGS 尚未请求，并确认稍后仍正确更新旧标记。224 Rust 全量回归通过；160 前端、UI/格式/TypeScript/生产构建通过，既有大分包/混合导入提示保留。
- **真实 A（企业 → QQ）**：主题“雁信联调 20261009-SYNC-02 实时收件 A”。SMTP 确认 09:45:32.199，服务器通知 09:45:34.320，QQ 入库 09:45:35.009：SMTP 后 2.809 秒、通知后 0.689 秒；排队 14 毫秒，同目录等待 0。整轮包含旧标记回读约 17.1 秒。QQ 收件记录 `b0102d21-4bb4-454b-bfaf-ce8889ae6295`，原文按在线方式打开且测试正文一致。
- **真实 B（QQ → 企业）**：主题“雁信联调 20261009-SYNC-02 实时收件 B”。SMTP 确认 09:48:10.474，服务器通知 09:48:16.354，企业入库 09:48:17.977：SMTP 后 7.503 秒、通知后 1.623 秒；排队 2 毫秒，同目录等待 0。企业收件记录 `1e5f1be4-3581-42ed-a23e-b7f04ae2d216`，在线正文一致。两个账号默认完整留存仍关闭；本轮未手动补存收到的样本，发送本地副本属于既有发信行为。
- **验收边界**：测试期间后端 PID 73447、父进程 Tauri 49935 保持稳定，没有手动刷新、重启或重建补收；发件/收件仅授权的企业与 QQ 邮箱，抄送/密送为空。两封为独立新邮件，本轮没有新增回复链验收。实际窗口确认收到和正文，未保存或发布真实邮箱截图。这两个样本证明本轮自动 IDLE 到达成功，不等于所有网络/服务器场景都能保证固定秒数；旧约 90–150 秒样本无阶段记录，不能据此断言全部根因均已证明。
- **接续入口**：先检查 HEAD/status 与本节。SYNC-02B 应在稳定后端测通知发生于长同目录任务中的等待、睡眠/断网与重连；现有同目录串行任务仍可推迟下一轮，缓存 UID 逐条数据库检查仍有成本。随后完成 SAVE-01B 的连接后保存范围/磁盘位置引导、待保存数量/保留期提示，再实现 RULES-03 保存规则；SAVE-02B、大规模 FTS/五万封、转发/拖拽附件、Gmail 标签、真实无 MOVE/复杂来源恢复及正式发布矩阵继续保留。版本仍 0.1.2 Alpha，未创建新发布包。

### 2026-10-09 SYNC-02B1 繁忙回读让出与数据库连接复用

- **逐封检查**：ReceiveLookup 在一轮 UID 检查中复用数据库连接与 prepared reads；不保持读事务或跨网络请求的快照。每封读取当前账号，并检查最新目录保存策略、来源/隔离和完整保存状态。按 ID 查询账号替代读取全部账号；收取最终写入前的原账号/来源/范围检查保留。
- **繁忙让出**：目录 gate 带原子活动代号，有效的新实时通知发信号时不等待目录锁。收件箱在每个旧 FLAGS、缺失日期及旧标记合并批次前检查代号；变化时停止剩余旧状态回读，释放目录，让已合并在持久监听调度中的下一轮先检查新邮件。已收取来源仍完整对齐，没有裁剪未读过的旧 UID；本轮让出在活动中说明，未完成的旧状态后续补查。其他账号/目录/存储根的信号互不影响。
- **回归**：227 项 Rust 全量通过。新增用例证明长寿命查询连接仍能看到另连接提交的账号默认/目录覆盖/隔离/暂停，不阻挡设置写入；活动信号在持有同目录锁时仍可发出；模拟 101 封缓存与新邮件的协议回读，通知发生在首个 FLAGS 批次时跳过剩余批次且保留全部 102 个活动来源。现有目录动作、账号变更、保存范围和标记意图回归继续通过。cargo fmt / git diff 检查通过；本阶段没有界面变更。
- **真实只读性能观察**：新版 Tauri 预览 PID 75477（父进程 49935）正常完成 QQ 收件箱空增量检查。无同目录等待样本：目录阶段 362/493/532 毫秒，整轮 3091/4035/3637 毫秒；此前 SYNC-02A 的空增量目录阶段 10916 毫秒、整轮 16439 毫秒。网络与后台竞争不同，因此记录观察值而非严格基准或固定 SLA。此处为连接后/定时补查，不能当作新邮件推送验收；本阶段没有新增 SMTP 发送。
- **仍未完成**：单个已经发出的请求仍受现有网络超时约束；大量历史正文/大附件下载阶段尚未抢占，新到达可等待正在执行的下载。真实繁忙收件、断网/睡眠和其他服务器仍留在 SYNC-02B2。下一主线 SAVE-01B 引导/待保存数量与 RULES-03，按此前待办继续；版本 0.1.2 Alpha、未发布。

### 2026-10-09 SAVE-01B1 连接后引导与保存状态

- **连接后**：新增账号验证成功后展示“邮箱已连接”，沿用已有默认保存选择，显示范围、保存位置与状态；可保存具体文件夹设置或以后再设置，跳过不提交范围。编辑已有账号不重复显示连接引导。canonical account 从后端设置响应取得，OAuth 默认客户端配置与前端空值不会造成保存连接指纹不匹配。POP3 只显示账号覆盖说明、位置与保留期，没有 IMAP 目录选择器；账号菜单也提供 POP3 本地保存设置。
- **数量范围**：按当前账号的已缓存元数据统计已缓存、完整保存、原件大小及自动保存范围内的待保存数。待保存仅计仍有可信活动来源、可读取且纳入自动保存的文件夹；同一邮件在多个目录只计一次，垃圾/废纸篓继承默认不纳入，必须明确完整保存。来源隔离不计为可自动保存；失败补存任务另列。统计使用短只读快照，期间没有网络或文件读写。尚未发现的服务器历史邮件不计入，0 待保存不代表整个服务器已完整下载。
- **提醒与持久化**：账号可填写 1–3650 天服务器保留期，也可留空；仅作提醒，不改服务器删除规则。范围内待保存邮件按服务器内部日期优先、缺省邮件日期估算，接近/超过所填期限显示提醒；未知时间明确不能估算。范围与天数同事务，非法范围/天数不部分提交。后台同步和旧账号编辑不会覆盖天数；较早收取的成功时间不能覆盖更新的成功记录。备份原来就移除账号，所以不恢复这项活动账号设置。
- **界面刷新**：摘要每 5 秒更新，手动可刷新或打开保存位置；只替换摘要，不重置未保存选择/保留期，也不将正在编辑的连接换成新连接。忙时不并发读，关闭后停止轮询，过期响应不写入新账号。错误中的服务器目录按既有中文解码显示。业务界面组合现有 shadcn Dialog/Field/Input/Select/Card/Alert/Button。
- **验证**：230 Rust、165 前端全量回归、UI/格式/TypeScript/生产构建通过；新增范围/隔离/多来源去重、原子天数、POP3、最近成功时间、提醒边界回归，以及连接引导/跳过、canonical 配置、未保存表单/定时刷新/关闭清理、无效天数与 POP3 交互。既有 Vite 大分包/混合导入提示保留。
- **真实只读窗口**：开发预览 QQ 保存设置显示已缓存 8672、完整保存 5135、范围内待保存 0、原始邮件 321.4 MB，保存位置和错误/保留期布局正常。账号仍在线阅读，关闭窗口未保存任何范围或天数，没有新增账号、SMTP 发送或真实删除。截图只用于检查，未保存/提交/发布；最终后端 PID 79482、父进程 Tauri 49935，之前布局检查 PID 78253。连接引导入口由合成成功响应的 App 集成用例验收，不能当作真实新账号连接验收。
- **接续**：SAVE-01B2 的真实新连接/范围自动补齐、尚未发现历史数量及磁盘预算仍未完成；数量当前属于元数据状态，不代替逐原件完整性校验。下一主线 RULES-03 显式完整保存与保存后归类、在线正文条件延后读取与先保存再移除顺序；SYNC-02B2、大附件/故障矩阵、旧来源恢复、FTS/五万封、转发/拖拽附件与发布矩阵继续保留。版本 0.1.2 Alpha，未创建发布包。
- **最终窗口复核**：PID 79482 的 QQ 状态页显示最近成功收取 10:30:26，目录错误显示中文“其他文件夹”，不再展示服务器编码名称；取消关闭后三个真实账号仍为在线阅读，没有提交保存设置。

### 2026-10-09 RELEASE-0.1.3 发布准备

- 0.1.3 从已验收的 0f00456 构建，包含本检查点此前完成的阅读模式、服务器已发送保存、服务器规则、保存范围/补存、收取优化及保存引导。
- 新增发布修复：在线或正文解码失败的邮件，不再把空正文当作“未包含”条件的命中；正文规则在此版本先对完整保存邮件执行。完整异步规则扩展仍开发中，代码保存在 codex/rules03-in-progress（54e82fe），不进入本发布。继续入口见该分支 docs/RULES_03_WORKING.md。
- 本机 231 Rust、166 前端、15 桌面脚本通过；UI/格式/TypeScript/生产构建通过。完整签名应用与更新归档构建成功，应用版本 0.1.3、存储标识不变，codesign 完整验证通过；更新归档用与 Tauri 同库的 minisign-verify 验证成功，签名中的版本为 0.1.3。
- GitHub 双架构构建、草稿资源与清单检查及正式发布仍待当前流水线完成；只有正式发布后的结果可以计作发布完成。本机 Gmail 测试 OAuth 配置不进入公开包。未安装/覆盖用户正在运行的应用，也不把本机包构建当成真实原位升级验收。

### 2026-10-09 Anser / 0.1.4 组织仓库迁移（准备）

- 用户要求英文名 Anser、中文名雁信，并将后续代码迁至 ansermail/anser。本地 origin 已切换，新仓库 main 与原已提交 66fd723 一致；新仓库 Actions 已启用，但没有发布密钥或运行记录。
- 现已配置原更新密钥到新仓库 Secret（不输出私钥、不换公钥），修改应用更新/发布链接、发布资产名称和 npm/Rust/开发运行程序名称。标识 dev.maildesk.desktop 与现有偏好/草稿格式保留，避免丢失账号、存档与签名访问。
- 使用新版本 0.1.4，不改写已导入的 v0.1.3 标签。个人仓库 0.1.3 的双架构构建和草稿已完成但不再发布；后续代码只提交组织仓库。
- 旧客户端还内置个人仓库更新 URL，克隆不会重定向。组织版发布与迁移入口完成前，不能把旧版自动迁移计作成功，也不能先删除旧仓库。
- 规则扩展仍在 codex/rules03-in-progress（54e82fe）开发分支，迁移发布不包含这些未验收功能。后续继续时合入新的命名、版本、URL 和 matches_with_body 修复，再按该分支 RULES_03_WORKING.md 接续。
- 更名后本机 231 Rust、166 前端、17 桌面脚本回归、UI/格式/生产构建通过；新增防止误发布旧仓库更新地址与签名环境变量兼容回归。原生 PID 95601（父 Tauri 49935）运行程序为 anser；界面显示 Anser · 雁信 0.1.4，原 5474 封存档保留。
- 本机 0.1.4 应用与更新归档构建成功，完整 codesign 和原更新公钥验签通过。签名版本 0.1.4，标识 dev.maildesk.desktop、中文包名和存储保持一致。组织库流水线及双架构发布资源验收继续等待新 tag 触发。

### 2026-10-09 Anser / 0.1.5 发布重试

- 更名与组织迁移提交 6e7096f，已推送新组织仓库 main / v0.1.4，开发中规则分支也已保存在新仓库。常规 Checks 37896800896 全部检查成功；发布检查 37896803754 的逐封分页集成用例耗时 6.3 秒，超过默认 5 秒，其余 165 项通过。
- 仅为该 205 封、多次导航用例提供 15 秒独立预算，保留分页数量、下一封、上一封与末尾禁用断言。不放宽整个测试套件，不改变业务导航逻辑。
- 使用 0.1.5 与新标签对应修复后的源码，保留 v0.1.4 标签及失败运行证据，不改写已有标签。组织库双架构构建、资源验签与公开发布仍等待本轮完成。
- 本轮云端 Checks 37897545343 成功：166 前端、231 Rust、39 IMAP 解析器、17 桌面脚本通过；格式/UI/TypeScript/生产构建通过。发布运行 37897545796 的检查阶段也全部通过，两个架构开始构建。开发预览 PID 99398（父 Tauri 49935）显示 Anser · 雁信 0.1.5，原账号及 5474 封本地存档保留。此次未发送、移动或删除真实邮件，未修改真实账号设置。
- **组织版已发布**：Release macOS 37897545796 的检查、Apple Silicon、Intel 与草稿汇总均成功。v0.1.5 对应源码 1e0b546，7 项公开资源齐全；2026-10-09 15:23:51（Asia/Shanghai）正式发布并设为 latest，地址 https://github.com/ansermail/anser/releases/tag/v0.1.5 。原个人仓库草稿未发布，后续代码 origin 为 git@github.com:ansermail/anser.git。
- **资源核验**：两个更新归档分别为 11450143 / 11964440 字节，用原更新公钥及 Tauri 同库 minisign-verify 验签通过，认证版本均为 0.1.5。两个完整 app 的 codesign --verify --strict --deep、CFBundleIdentifier=dev.maildesk.desktop、CFBundleExecutable=anser、CFBundleShortVersionString=0.1.5 和 arm64/x86_64 架构核验通过，DMG 的 hdiutil verify 通过。latest.json 的版本、发布说明、两个下载 URL 与签名均核对；公开无认证 latest 端点与已验收清单逐字节一致。
- **接续与限制**：这次没有覆盖安装/执行正式包，没有把开发预览重建当作原位升级验收。旧 0.1.2 仍内置个人仓库更新地址，旧仓库未删除，也没有自动建立迁移桥。先完成一次组织版安装或迁移更新，再删除旧仓库。后续回到 RULES-03 工作分支，先合入 main 的 Anser 名称/版本/组织地址及 matches_with_body 修复，再按 docs/working/features/RULES_03_WORKING.md 的未完成项继续；其余 SAVE-01B2、SYNC-02B2、保存故障/大附件、搜索/五万封、Gmail 与正式更新矩阵仍未完成。

### 2026-10-09 SETTINGS-01 / ARCHIVE-LOCATION-01 / PREVIEW-01

- **签名**：账号独立配置文字、HTML 和文本/HTML/图片文件。草稿保存签名快照，单封可关闭，切换发件账号读取新配置；在加载失败或尚未完成时阻止误发。签名在正文之后、引用之前，预览与发送共用最终内容，不改编辑正文或重复追加；图片沿用内嵌 MIME 发送。
- **路径**：仅完整邮件原件迁移到用户所选目录的 Anser-Archive/archive，SQLite、凭据和应用标识仍在本机。存档操作与迁移互斥，复制及 SHA-256 校验后原子切换配置，持久清理记录支持切换后恢复。外盘标识不匹配/断开时拒绝读取与写入，不回落到本机；源损坏或目标属于其他存档时拒绝切换。
- **界面**：shadcn Collapsible 默认收起三项指定区域，设置卡片间距 24px，移除重复版本页脚，关于页增加 ansermail/anser 仓库链接。生产原生包关闭示例入口并清理旧演示恢复状态；开发预览保留。独立 Pages 只导入虚构示例与展示组件，不导入桌面 API。
- **回归**：176 前端、238 Rust、17 桌面脚本通过，UI/格式/TypeScript/生产及独立预览构建通过。迁移覆盖断盘、回默认路径、外来目录、损坏原件、切换前后恢复、外置删除与并发原件写入；界面覆盖路径选择/取消/失败和签名草稿快照。
- **真实验收**：稳定原生 PID 6411（父 Tauri 49935），仅授权企业邮箱 → QQ，主题“雁信联调 20261009-SIGNATURE HTML 签名”，CC/BCC 为空、无附件。SMTP 已接受，QQ 自动出现邮件，在线正文正确显示祝语与加粗 Anser 联调签名，发送 MIME 只有一个签名块；没有用重启或手动补收冒充到达。未测量本封端到端延迟，因此不另算 IDLE 延迟验收。临时账号签名已恢复为空且关闭，真实存档未迁移或删除，存档数 5475（新增发送本地原件）。原生路径选择器取消、默认折叠和关于页间距已检查；真实截图未发布。
- **剩余边界**：真实外置盘/exFAT/只读权限/磁盘写满及大存档耗时仍待验收。当前桌面 Release 为 0.1.5，本轮功能未另发布。Pages 流水线公开部署结果在提交后补记。本轮继续入口 docs/working/features/SETTINGS_NEXT_WORKING.md，原 RULES-03 WIP 分支不变。
- **提交与 Pages**：814dfbb 已推送 ansermail/anser main。Preview Pages 37904590739 构建及部署成功，2026-10-09 16:23:39（Asia/Shanghai）完成，公开 https://ansermail.github.io/anser/ 。公开页图标加载、虚构数据、禁用写信、搜索账单并打开正文、主题切换已检查；没有真实邮箱 API 请求。浏览器截图接口超时，未将语义/尺寸检查称为网页截图验收；本轮原生设置和签名视觉检查已完成。
- **云端检查**：Checks 37904590813 成功，176 前端、238 Rust、39 IMAP 解析器、17 桌面脚本及格式/UI/生产构建通过。网页与代码已交付，桌面新版本发布和真实外置盘矩阵仍按上述边界保留。

### 2026-10-09 项目约定沉淀

- 检查 AGENTS.md、实际配置/脚本和最新开发工作点。保留 shadcn/ui new-york/Radix 铁律、开发预览时序、双邮箱发信范围和真实截图审核要求。
- 补充 Anser / ansermail/anser 仓库约定，项目结构、稳定开发签名、数据库并发、MIME 原件及外置存档路径、协议身份/未知结果保护、HTML/签名组合、凭据与只读 Pages、版本一致与双架构更新验收。
- 写入持续维护要求：每阶段结束或中断前更新当前检查点、完成/未完成与下一步；长期约定更新 AGENTS.md，具体行为更新 USAGE，发布更新 UPDATES/发布说明。完成代码、测试、真实验收和正式发布分别记录；不只依赖聊天或临时日志。
- 本次仅修改文档，检查文件引用、实际命令和 git diff --check；未改应用代码、账号或存档，未重复运行应用构建/收发测试。后续开发仍从 SETTINGS_NEXT_WORKING.md 接续 RULES-03 等待办。

### 2026-10-09 设置存档入口合并

- 上方「完整保存，独立留存」卡片集中显示数量、大小、当前位置与备份/恢复/删除/修改位置/打开位置操作；移除下方独立存档位置卡片及重复路径。ArchiveLocation 继续复用 shadcn Button/Alert/Progress 和既有迁移确认逻辑，在同一处显示进度、断盘与清理提示。
- 44 项 App/ArchiveLocation 交互回归、UI 检查、格式检查、TypeScript/生产构建和 git diff --check 通过。复用稳定原生开发预览，检查合并布局及上方按钮打开 macOS 目录选择器，取消后原路径与 5475 封存档保留；未迁移/删除真实数据或发送邮件，后端未改，未重复 Rust 回归。
- 用户的同一存档管理入口要求同步写入 AGENTS.md，USAGE 与工作点更新到实际按钮位置。开发预览已生效，桌面公开版仍未包含此改动；剩余后续开发不变。

### 2026-10-09 签名设置与内容分栏

- 主体左栏为发件账号、自动附加/HTML 开关、文件与保存；右栏为签名内容。纯文本保留完整编辑宽度，HTML 或图片签名在右栏并排显示编辑区和 shadcn Card 预览。导入纯文本增加只读内容展示；沿用签名快照、文件导入及净化逻辑。
- 以内容区域容器宽度适配：右栏不足 620px 时预览排在编辑区下方，主体不足 650px 时设置和内容纵向排列。没有自制输入或分栏交互基础组件。
- 59 项 App/ComposeDialog/签名格式相关回归、UI 检查、格式检查、TypeScript/生产构建与 git diff --check 通过。稳定原生开发预览实际检查纯文本两栏、HTML 源码/预览并排、加粗和换行；清除未保存的临时示例并还原 HTML 开关。未保存真实账号设置、发送邮件或修改存档，后端未改，未重复 Rust 测试；未将本轮布局验收计作新的收发验收或发布。
- USAGE、工作点与 AGENTS.md 同步记录用户布局要求；后续剩余功能及正式包发布状态不变。

### 2026-10-09 设置卡片排序与签名等高

- 按用户要求调整 StorageTools/ArchiveJobsPanel 位置：系统通知与启动、后台检查、存档完整性先于签名，完整保存任务紧接关于与更新。保留原组件行为和状态。
- 编辑与预览标题统一置于框体外，框体固定 320px 并内部滚动，避免预览卡片内部标题占高导致错位。小窗口继续按容器宽度上下排列；没有新增基础 UI 组件或后端变更。
- 59 项相关 App/ComposeDialog/签名格式回归及 UI/格式/TypeScript/生产构建通过；追加完整保存任务排序后，41 项 App 回归与生产构建复验通过。原生开发预览核对最终顺序；用户在原生窗口编辑期间保留其内容，改用虚构示例验证 HTML 排版：两个框高度均为 320px，顶部均 326.117px、底部均 646.117px，预览正确显示示例祝语/加粗文本。示例页验证后已关闭，未保存真实签名、发信或修改存档。
- 本轮布局约定、使用说明和工作点同步维护，尚未发布新的桌面安装包；后续开发/磁盘及收发矩阵保持既有待办。

### 2026-10-09 设置折叠、完整性合并与仓库链接

- 根据用户后续调整，以本节为最终顺序：存档卡片内原始大小后增加完整性检查，移除独立完整性卡片；通知与后台检查位于签名前；完整保存任务保留在诊断区域，关于与更新移到页面底部、紧接后台收取说明，开发示例入口最后。
- 完整保存任务与目录来源检查复用 shadcn Collapsible，设置中默认收起；展开后保留原任务操作和只读来源核查，后台状态刷新不被折叠取消。最近活动加入用途副标题。原生开发预览核对收起状态、统计区完整性入口与末尾顺序。
- 签名顶部账号选择始终可用，启用开关成功保存该账号状态后展开/收起；删除内部重复开关。关闭保留存储内容，切换只更新已保存配置的 enabled 字段，未保存的文本/文件编辑留在当前编辑状态，内容仍需保存按钮提交；保存失败保留原启用状态，并在折叠内容外显示错误。读取失败时禁用开关，避免写回空配置。虚构示例的开启/关闭及收起后账号选择验证通过，没有修改真实签名或发信。
- 完整性校验抽为 ArchiveIntegrity，沿用 archive_health，增加重复提交保护、进度/实际成功数量/问题明细/失败反馈；回归覆盖在途禁用和断盘错误，未实际校验或迁移用户全部原件。
- 项目仓库原先仅是 target=_blank 链接，桌面 WebView 的新窗口没有可靠系统打开入口。原生点击现阻止默认跳转并调用既有 open_mail_link，网页保留正常链接；失败使用提示。实际点击可见入口后，Chrome 地址栏确认 github.com/ansermail/anser，应用仍在设置页。
- 183 项前端全量（新增签名状态 3 项、两处折叠 2 项、完整性 2 项）及随后 10 项更新/仓库链接专项（新增打开命令与失败提示 2 项）通过，UI/格式/TypeScript/生产构建和 git diff --check 通过。修复开发过程中遗漏的 CardDescription 导入后最终构建通过。后端未改，未重复 Rust 回归；真实截图不进入文档，既有存档与账号保留，尚未另发桌面版本。

### 2026-10-09 设置内容组与卡片间距

- 原因：设置页父级 24px gap 与账号列表底部 25px、存档卡片上下 28px、工具组上下 18px、说明条上下 margin 叠加，造成不同位置留白不一致。
- 在设置/存档管理范围内清理上述外边距，账号与工具组统一 24px gap；按账号、存档、应用偏好、任务/服务器状态/活动、关于说明加入 shadcn Separator。分割线两侧各为 24px 父间距加 8px 分割线外边距，共 32px，不用额外空白元素或自绘基础组件。
- 41 项 App 回归、UI 检查、格式检查、TypeScript/生产构建和 git diff --check 通过；稳定原生预览查看账号卡片一致间距及账号到存档的留白/分割线。未保存账号配置、操作真实邮件/存档或修改后端；真实截图仅检查，未发布。布局规则和使用说明同步维护，后续开发与桌面 Release 状态不变。

### 2026-10-09 添加邮箱名称与返回入口

- 将 providers 中两个企业邮箱预设名称补全为“腾讯企业邮箱”“网易企业邮箱”；仅新连接的默认名称和服务商选择使用该预设，已有账号名称保留用户配置。协议、域名、服务器与账号标识不变。
- 连接表单返回按钮使用既有 shadcn Button，文案改为“返回其他邮箱”，self-start/justify-start 将按钮及内容与表单左边缘对齐。
- 2 项账号对话框回归、UI/格式/TypeScript/生产构建和 git diff --check 通过。浏览器虚构示例检查两个完整名称、标签无横向截断、返回按钮与表单左边缘相同及返回服务商列表成功；没有提交连接或 OAuth。原生窗口当时处于用户写信场景，未关闭或修改该窗口，未将浏览器检查写作原生弹窗验收。后台/存档未改，开发记录和规则同步维护。

### 2026-10-09 空白新邮件不留草稿

- hasDraftContent 区分默认账号/自动签名与用户输入。空白文字和空富文本结构不计内容；收件人、抄送/密送、主题、正文、编辑源码、附件、HTML 图片等资源或回复/引用上下文均保留。新的空白邮件跳过自动保存，关闭时仅清理本封 ID；不扫描/清理其他已有草稿。
- 关闭取消未启动的自动保存，并等待已开始的保存完成后再保存最终内容或清理空稿；旧排队请求在关闭期间跳过。发送及定时提交也先等待在途草稿写入，避免完成后旧请求重建草稿。关闭过程中禁用编辑和重复提交，失败反馈并保留窗口；关闭后刷新列表。
- 191 项前端全量（新增 2 项内容识别、4 项关闭/保存回归）、UI/格式/TypeScript/生产构建与 git diff --check 通过。覆盖默认签名不生成草稿、只填收件人保留、在途保存后清空并关闭不复活、清理失败保留窗口；已有回复/格式/定时与账号测试通过。
- 原生预览确认当时没有正在编辑的窗口后，新建一封完全空白测试邮件：默认签名仍显示，但按钮为“舍弃空白邮件”、底部为“空白邮件不会保存”；关闭成功，无清理失败提示。未输入收件人或内容，未发信，也未打开或删除其他草稿；未将界面检查写作全库草稿数量审计。后端与原件未改，规则/使用说明/工作点持续更新，桌面公开包仍为既有版本。

### 2026-10-09 写信底栏签名开关

- 将现有 shadcn Switch/Label 组合移到 compose-footer，紧接定时发送、位于附件入口前；签名渲染留在正文之后、引用之前，关闭签名时隐藏该预览区域。添加发送/关闭/倒计时禁用，保持签名草稿快照和单封选择行为。
- 追加后 63 项 App/ComposeDialog/格式/账号对话框相关回归、UI/格式/TypeScript/生产构建及 git diff --check 通过。原生窗口只读查看控件顺序：签名预览、定时发送、附加签名开关；用户窗口随后发生变化，未把这次屏幕读取写作新 SMTP 联调，也未代替用户修改或发送正在编辑的邮件。
- 本轮与此前未提交的企业邮箱全名/返回左对齐、空白新邮件舍弃一起提交，使用说明、AGENTS.md 和工作点持续维护。桌面公开包仍未另发新版本。

### 2026-10-09 列表附件标识缩小与右对齐

- 原图标的 size 属性被 shadcn Button 的默认嵌套 SVG 尺寸覆盖。现在使用显式 12px 尺寸类，放到 row-spacer 与星标之后，保持信息行最右边缘对齐、不挤在账号名称旁；增加“包含附件”可访问说明。
- 41 项 App 回归、UI/格式/TypeScript/生产构建及 git diff --check 通过。原生只读查看列表中的附件说明；虚构示例临时添加附件标记后实测 12×12px、距信息行右边缘 0px、为最后一项，随后恢复原示例数据并关闭检查页。未读取/下载/删除真实附件或发送邮件，截图不发布；后端及附件判定未改。
- 规则、使用说明与接续工作点已同步，开发预览生效，未另发布桌面安装包。

## 2026-10-09：无用分支、Pages 样式与 EML 文件支持

- 分支：`codex/release-0.1.3` 66fd723 已合入 main；其无改动工作树归档后删除分支。仅保留 main 和未合并规则工作分支 54e82fe（1 个 WIP 提交）；远端没有额外可清理的无用分支。
- Pages：公开旧 CSS 缺少 flex/flex-col/grid/gap-6；修复扫描路径，移除重复预览 App，使用共享 App 及构建时原生桥替换、内存示例隔离和操作禁用。main 自动部署，新增构建回归检查。浏览器本地 1500×794 三栏、图标和设置完整性卡片展示正常，数据为 example.com/example.net 虚构账号。
- EML：提供打开入口、系统文件关联、启动/运行中打开队列、原始日期/正文/附件、迟到结果保护与 64 MB 限制；不导入邮箱或修改原件。临时虚构 EML 通过 macOS `open -a` 打开到现有开发应用，HTML/日期正确，文本附件由 TextEdit 显示精确内容。未发送邮件、修改真实存档或更改全局默认打开方式。
- 验证与云端状态：本轮 242 Rust 全量、4 项追加 EML 回归（含原件覆盖保护）、195 前端全量、19 桌面脚本均通过；UI/格式/diff/fmt、桌面生产与 Pages 构建通过。现有大 JS 分包警告保留；真实超大 EML/损坏供应商样本矩阵及正式安装后的默认关联/冷启动仍待验收。功能源码 [ed5b6b1](https://github.com/ansermail/anser/commit/ed5b6b1b6dda96da186d00b0441b2c14ba0adfa7) 已推送。21:39 [Pages 部署](https://github.com/ansermail/anser/actions/runs/37938288994) 成功，公开页面实际核验三栏/CSS/图标、虚构账号及正文阅读、最新签名/关于设置；账号连接禁用、原生 IPC 不存在。21:41 [Checks](https://github.com/ansermail/anser/actions/runs/37938289003) 成功，含 195 前端、242 Rust、39 vendored IMAP、19 脚本及 UI/格式/生产构建。桌面正式包未发布。
- 接续：本轮用户三项任务完成，正式包 EML/default association 验收仍待下版安装；主线回 SETTINGS_NEXT_WORKING.md / codex/rules03-in-progress，先合入 main 最新代码。

## 2026-10-09：GitHub 0.1.6 Alpha 正式发布

- 用户明确要求 GitHub Actions 云端构建发版；本机仅执行门槛检查及下载资源核验，没有构建、安装或覆盖本地桌面发布应用。
- 源码提交 [e8e049d](https://github.com/ansermail/anser/commit/e8e049d219f529d32be1714e828ed7fa9e1d098b)，新标签 v0.1.6；[Release macOS 37940050741](https://github.com/ansermail/anser/actions/runs/37940050741) 的检查、Apple Silicon/Intel 构建、签名检查和草稿汇总全部成功。main Checks 37940041850、Preview Pages 37940041962 也成功。
- 本轮与云端门槛：195 前端、242 Rust、19 脚本、39 vendored IMAP；UI/格式/diff/fmt、release:check、生产构建通过，本地 Pages 构建及隔离检查也通过。
- 七个资源名称、大小与 GitHub SHA-256 全部一致；两份更新归档由与 Tauri 相同的 minisign-verify 库以既有公钥验证成功，清单签名与独立 sig 一致。两种 app 的版本均为 0.1.6、架构分别 arm64/x86_64、应用标识 dev.maildesk.desktop、EML Viewer/Alternate 关联正确；codesign 深度验证与 DMG 校验通过。只读挂载 DMG 检查包内 app，两架构的 DMG/更新归档二进制分别一致。
- 2026-10-09 22:13:59（Asia/Shanghai）[v0.1.6](https://github.com/ansermail/anser/releases/tag/v0.1.6) 从草稿发布为 latest。匿名 HTTPS 公开 latest.json 返回 0.1.6、darwin-aarch64/darwin-x86_64，与已验证清单逐字节相同；公开资源链接使用组织 v0.1.6 地址。
- 应用数据/钥匙串标识与更新公钥不变，本机 OAuth 测试配置未进入流水线或公开包。无 Apple Developer ID 签名/公证；实际正式安装、默认 EML 打开及冷启动、0.1.5→0.1.6 原位更新和其他 Mac 矩阵仍未验收。不能以归档检查代替实际安装结果。
- 本轮发布任务完成。后续主线从 SETTINGS_NEXT_WORKING.md / codex/rules03-in-progress 接续，先合入 main 最新命名/版本/签名/存档/EML 变化，再继续 RULES-03；其他存档故障、大邮箱与服务商矩阵仍待完成。

## 2026-10-10：完成 RULES-03 工作分支

- 已完成：保存规则/保存后归类、正文与附件未知处理、无正文候选筛选、持久 cursor/revision、配置/账号/源变化保护、规则自有 COPY/MOVE 等链结束再提交；来源隔离阻塞、显式重试和数据库回滚/文件失败保护；任务默认折叠与前端/示例一致性。
- 验证：203 前端、260 Rust、19 桌面脚本、39 IMAP 与 UI/格式/生产/预览构建；原生 QQ 与腾讯企业邮 SYNC-02 A/B 精确样本各补存成功，5476→5478，无新发送、服务器移动/删除或存档迁移。临时测试规则保留但已关闭，原规则及账号策略保留。
- 发布边界：未发布新版桌面包，0.1.6 Release 不包含本阶段；源码 5a0b09b 已推送 main；本地/远端 `codex/rules03-in-progress` 已删除，工作树已归档，仅保留 main。该源码的 Pages [38014860415](https://github.com/ansermail/anser/actions/runs/38014860415) 与 Checks [38014860407](https://github.com/ansermail/anser/actions/runs/38014860407) 均成功；后续仅补交验收记录，不重复构建。
- 下一主线：main 上接续 SAVE-01B2 保存范围/故障验收，再推进 SYNC-02B2 繁忙收件/下载抢占及 SYNC-01B2B2B 兼容移动冲突矩阵；Gmail 标签与网络、5 万封搜索、大附件、正式安装/更新矩阵仍未完成。旧章节中的“回 RULES-03 分支”是当时记录，由本工作点替代。

## 2026-10-10：移除应用内打开 EML 按钮

- 顶部不再展示“打开 EML”，移除专用文件选择函数与未使用导入；EmlViewer 仍监听系统文件队列，支持打开方式、已运行/启动时的文件事件和后续只读查看。未修改 Tauri 文件关联、MIME 解析、附件能力及默认应用设置。
- `npx vitest run src/components/eml-viewer.test.tsx src/App.test.tsx`：44 项通过，已有 EML 用例验证系统队列打开、迟到解析关闭清理及失败后再次打开；`npm run check:ui`、`npm run build`、`npm run format:check`、`git diff --check` 通过。现有大分包提示保留。
- 复用稳定主工作区开发预览，原生顶部已确认仅剩连接状态/主题等控件，无 EML 按钮。无 Rust 修改，未重跑 Rust 回归、安装发布包或执行冷启动；相关正式包矩阵仍未完成。USAGE 和 AGENTS 同步入口约定；下一阶段仍按未完成事项总览。

## 2026-10-10：0.1.7 云端发布与 SYNC 下载边界

- 0.1.7 固定源码1de47d7，经工作流38017514986双架构构建、草稿及全部资源核验后正式发布。七资源GitHub SHA-256/大小匹配，既有公钥以与更新器相同的minisign-verify 0.2.5核验两个签名；两架构version0.1.7/id/EML Viewer与Alternate/完整codesign/DMG验证通过，DMG与更新归档二进制分别一致。只读挂载核查完成后均卸载，没有安装/覆盖应用。
- 2026-10-10 10:59:30发布为latest；匿名公开清单逐字节匹配、两架构更新链接HTTP200，tag指向1de47d7；0.1.7门槛207前端/272Rust/19脚本/39IMAP，独立Checks38017513798成功。
- 0.1.7构建之后继续实现安全下载边界让出，e2f7cf6已推送main，1专项+273Rust与fmt/diff通过；Checks38018285361成功。未读完UID集合不用于来源清理，下轮先查新邮件；单个在途巨大literal及真实繁忙/恢复矩阵仍待处理，不算整个SYNC-02B2完成，不包含在0.1.7包。
- 用户确定个人可用/商用另行授权，已明确工作邮件也属于免费个人自用；落实项目专用许可，未采用不受限商业使用的开源许可。下一入口SYNC_02B2_WORKING.md，在途只读下载抢占→真实验收→搜索分页；整体持续目标仍在推进。

## 2026-10-10：个人许可与商业授权边界

用户明确个人自用免费、包含工作邮件；企业统一部署、商业集成或销售需授权。新增项目专用 LICENSE 1.0、中文 LICENSING.md、NOTICE，README/PRD/AGENTS 同步源码公开与商业许可。个人邮箱域名/工作内容不自动算商用；不增加激活、计费或权限拦截，也不把第三方原许可改为本项目许可。商业价格、规模、期限与支持需另行约定。

npm/Cargo 声明指向许可文件；Tauri resources 打包许可/说明/通知/上游 shadcn MIT 全文，Release 流水线增加资源存在门槛。通过 GitHub 官方 license API 获取原 MIT 文本（LICENSE.md），保留 vendor 原许可。首次错误 URL 缺 .md 导致文件未创建/Cargo 资源检查失败；修复后 cargo check/fmt、19 脚本、格式/diff/release:check 通过。此项不修改功能代码，不重复前端/Rust全量回归或本地构建分发包；正式 App 包内许可资源尚待下一云端构建验收。

0.1.7 已发布且资源不可改写，本轮许可文件及 e2f7cf6 的下载边界将在后续关键节点构建纳入；当前继续 SYNC_02B2_WORKING.md，在途只读下载抢占、真实繁忙/睡眠断网→搜索分页。整体目标仍未完成。

## Google OAuth Client 轮换与发布接入（2026-10-10）

- 用户提供新的 Google 桌面应用 JSON，已核对 `installed` 类型和必要字段；客户端内容不打印、不提交。更新本机被忽略的 `.env.local`，权限 0600，后端 loader 的两项值与新文件逐项匹配。
- 通过 stdin 更新组织仓库 `ansermail/anser` 的 `MAIL_GOOGLE_CLIENT_ID` / `MAIL_GOOGLE_CLIENT_SECRET` 两项仓库 Secrets；GitHub 名称/更新时间确认成功，未改更新签名密钥。没有使用公开 Variables 或 Pages 环境。
- `release.yml` 对两架构增加配置存在性检查，并将两项 Secrets 注入 tauri-action 原生构建；不在 PR/Pages 中使用。`AGENTS.md`、USAGE、UPDATES 同步编译生效和旧令牌/手填 Client ID 的重新授权边界。
- 验证：`npm run test:desktop` 19 项通过；`npm run format:check`、`npm run release:check`、`git diff --check` 通过。只改流水线/配置和文档，未重复全量前端/协议测试或生成本地分发包。
- 开发应用通过 `npm run desktop` 稳定启动器重新编译并启动；已确认新二进制包含与新文件一致的 OAuth 配置（不打印值），运行应用父进程仍为 Tauri。本轮未进行新客户端的浏览器授权、Gmail 发信或长期刷新验收；不沿用旧客户端结果。0.1.7 已发布资源不变；包含新配置的正式双架构包需下一版本流水线构建。主线接续 `SYNC_02B2_WORKING.md`。

## Microsoft OAuth 应用注册前置检查（2026-10-10）

- 用户要求代理打开浏览器并完成微软应用配置，用户本人负责登录。复用 ego-browser TaskSpace 9；当前代码使用 common v2 endpoint、PKCE、系统浏览器及 `http://localhost:<随机端口>/callback`，收发权限为 Exchange Online 的 IMAP.AccessAsUser.All / POP.AccessAsUser.All / SMTP.Send，加 offline_access。
- 实际浏览器验证：个人 Microsoft 账号可完成登录，但 Entra 管理中心返回 AADSTS16000，提示账号不在 Microsoft Services 目录中；目录切换亦被同一令牌错误阻塞。Azure 门户停在认证加载页面，未取得可管理目录。已按微软官方文档打开 Azure 免费账户注册，进入 Step 1 of 3 / Profile information；尚未提交注册资料、建立订阅或创建云资源。
- 已交还浏览器让用户填写真实地区、电话和必要的身份/银行卡验证；不猜测账单地区，不将页面默认 United States 当作用户所在地。尚未创建 Anser 应用或拿到 Client ID，未修改本机 OAuth 配置、GitHub Secrets 或发布流水线，未执行真实微软邮箱授权、刷新或收发。
- 接续：用户完成前置开通后 `takeOverTaskSpace(9)`，检查 `userPage()` / 当前 p2；切至可管理的 Entra 目录，先查现有 Anser 注册以避免重复，再配置支持组织和个人账号、Mobile and desktop applications 平台、自定义回调 `http://localhost/callback` 及 Exchange Online 委托权限。取得 Client ID 后继续本机/发布配置，真实授权、协议连接和刷新分别记录；邮件发送范围仍遵守 AGENTS。
- 依据：[建立 Entra 目录](https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-create-new-tenant)、[桌面客户端配置](https://learn.microsoft.com/en-us/entra/identity-platform/scenario-desktop-app-configuration)、[localhost 端口匹配](https://learn.microsoft.com/en-us/entra/identity-platform/reply-url)、[邮件协议 OAuth](https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth)。本轮仅记录浏览器前置阻塞；未修改业务代码或构建桌面包，协议测试未验证。

### Microsoft 注册银行卡受阻补充（2026-10-10）

- 用户报告中国银行卡验证失败；当前浏览器仍由用户控制，未读取或记录卡号/有效期/安全码，未重新提交付款验证。卡为信用卡或储蓄卡、卡组织、注册地区及原始报错仍待用户补充。
- 官方付款文档对中国列出银联/Visa/Mastercard 信用卡；免费账户 FAQ 的借记卡支持不能直接推定为中国所有储蓄卡可用。已提示核对注册页最初默认 United States 是否改为真实账单地区，信息与银行一致，并核实国际交易权限；不能把尚未确认的地区或银行卡原因记作已定位根因。
- 组织账号由现有组织管理员创建，或通过开通 Microsoft 365 商业版/Azure 建立目录；Microsoft 365 商业版试用同样可能需要信用卡并有续费条款，不计作已确认的免卡方案。雁信当前全球端点不能用中国世纪互联租户直接替代；国家云和全球云应用/令牌隔离。OAuth 注册仍未完成，未修改业务代码、配置或发布资源。

## SYNC-02B2 在途下载与 0.1.8 构建准备（2026-10-10）

- 同账号收件箱只读 FETCH 注册可中断 socket；新实时通知不等目录锁即 shutdown，注册前通知/移除/展开清理与跨账号/目录/存储保护已覆盖。中断丢弃响应，既有原件、时间、用户标记与来源保留；全目录会退出旧 session，不继续下一目录或 LOGOUT。普通断线仍报失败，后续完整扫描才核对来源消失。
- 合成 socket 四场景及续收新 UID 优先通过；完整门槛 207 前端/275 Rust/19 脚本/39 vendor IMAP、UI/格式/两种构建/cargo fmt/release:check/diff 通过。新版原生 0.1.8 启动、双账号 IDLE 补查、新轮次日志与 5478 本地存档可见；没有发信/改范围/移动/删除。异常服务器容器仍按旧隔离保护，不误记为收件箱问题；启动补查不算真实新到达或忙碌抢占。
- 0.1.8 将纳入 Google OAuth 配置与许可文件；构建、资源核验及发布状态独立记录 `RELEASE_018_WORKING.md`。现有 0.1.7 不覆盖；真实繁忙/睡眠/网络与其他服务商矩阵、正式升级仍未验收。

## 0.1.8 发布完成及真实回归发现（2026-10-10）

- 已从 f118cf34dbb0a1a4c2f978b76a22360b2ab2625e 远程触发 [Release macOS 38033190031](https://github.com/ansermail/anser/actions/runs/38033190031)，check/两架构/draft 全部成功；15:22:16（Asia/Shanghai）发布 [0.1.8](https://github.com/ansermail/anser/releases/tag/v0.1.8) 为 latest，标签指向固定源。
- 七资源大小/SHA256 匹配；两签名、公钥、App 版本/架构/标识/EML/完整 codesign、四许可资源与新 Google 编译配置通过。Intel Secret 被分段立即数写入，重建实际字节后匹配新输入；前端不含客户端值。两只读 DMG 的二进制/Info/资源签名表与更新归档一致，均退出挂载；匿名 latest.json 完全匹配，两个公开更新 URL HTTP200。未安装或执行分发包，正式升级与 Google 新客户端实际授权/刷新仍未验收。
- 稳定后端下完成授权双邮箱 A/B 小邮件互发，SMTP 均确认。A 的实时通知到本轮结束 3321ms；B 仅证明 15:26:29 定时补查收件，随后才观察到企业邮新通知。两 INBOX 活动来源确认，本地 5478 到 5480 为两次 SMTP 原件，默认在线范围/路径未变。正文渲染本轮未取得可靠结果，不记作真实大附件或即时到达验收。
- B 的 QQ 已发送 APPEND 在 literal 前明确拒绝“Mail has saved by smtp!”；需只读核对服务端已有副本，不能盲目重试/重发。下次先核查企业邮通知/实际投递时间差和 QQ 自动副本，再续繁忙/断网睡眠/其他服务商矩阵。搜索/分页代码入口已记 SEARCH_SCALE_WORKING.md，未计作搜索实现。
- 本轮未移动/删除真实邮件，未改真实签名/范围/路径，未上传真实截图或数据库。预存的 Microsoft 注册等待用户记录保留在本机，没有混入本阶段提交。完整发布与核验过程见 RELEASE_018_WORKING.md。

## Microsoft OAuth 注册及配置接线完成（2026-10-10）

- 用户在当前 Chrome 经 GitHub 登录进入可管理的 Entra 免费目录，全局管理员和空应用列表实际确认，旧 AADSTS16000/银行卡前置阻塞已解除。用户确认注册附带平台策略后，Anser 公共桌面客户端创建成功，支持组织及个人账号，唯一移动/桌面回调 `http://localhost/callback`。
- 当前目录搜索 Exchange Online API 返回空结果，在 Microsoft Graph 委托入口保存 IMAP.AccessAsUser.All / POP.AccessAsUser.All / SMTP.Send / offline_access；保存后清单五项（含默认 User.Read）确认。应用以用户同意访问，无全租户管理员同意、无客户端机密；PKCE native 回调已声明，其他 fallback 公共客户端开关保持禁用。旧聊天中概括为必须开启该开关不适用于当前授权码流。
- Client ID 仅存于忽略的 `.env.local`（0600）及组织仓库 Secret `MAIL_MICROSOFT_CLIENT_ID`，loader 和 Secret 名称/更新时间核对通过。Release 本地修改加入配置存在门槛和两架构原生 env，Pages/PR 不注入；AGENTS/USAGE/UPDATES 和工作点已更新。真实配置不进入 Git，既有 Google/更新密钥保留。
- 19 项桌面脚本、格式、release:check 和 diff 检查通过。当前工作区有另一阶段版本/收件可靠性/发件副本/UI 的未提交工作，本任务保留它们；未提交/推送流水线、重启稳定开发后端、构建或发布包。
- 应用注册和权限声明已完成，真实微软邮箱授权/协议连接/刷新/收发、企业管理员批准及正式发布者验证未完成。已向用户询问实际 Outlook.com / Microsoft 365 地址；Azure 管理账号登录地址不能推定为微软邮箱。后续复用现有开发预览手填 Client ID 或在合适阶段重编译，见 `MICROSOFT_OAUTH_WORKING.md`；不把旧收发结果或其他任务的发布当作本轮微软验收。

### Microsoft 默认配置开发应用重编译（2026-10-10）

- 用户明确要求编译。先核对旧开发进程及 Tauri 关系，再终止旧启动器和退出后的残留开发 app/Vite；保留独立的其他预览进程。通过原 `npm run desktop` 稳定签名启动器重新运行，Cargo 显示 `anser v0.1.9`，dev 编译 16.81 秒完成并进入 Running。
- 新开发应用 PID 74059 的父进程为 Tauri 73814；匹配 `.env.local` 中 Microsoft Client ID 的实际字节已编入新二进制，未输出配置。`codesign --verify --strict --deep` 通过，签名 bundle 的 Mach-O UUID 与 Cargo 二进制一致。首次直接比较 SHA-256 因签名修改二进制而不一致，改用 UUID 加实际配置匹配核对，未将此差异误判为编译失败。
- 本机阶段运行日志 `/tmp/anser-microsoft-oauth-preview.log` 仅为临时证据，不替代此记录。本轮重启不作为 IDLE 实时收件验收；其他未提交改动保留，未安装/覆盖正式包或触发云端发布。新版本仍为开发预览，微软真实登录/刷新/收发与发布者验证仍需独立完成。

- 重编译后的原生界面已正常显示，用户已自行进入 Outlook 授权流程；未再出现空 Client ID 阻塞。此项只确认启动与授权入口，尚未取得微软授权、令牌刷新或协议收发结果。

### Microsoft 登录测试 SMTP 535（2026-10-10）

- 新默认 Client ID 已在原生流程生效；用户完成浏览器授权，IMAP 登录/退出验证通过，SMTP 返回 535 5.7.3。此项仅为连接验证，不计真实收件、发送或刷新通过。
- 当前表单使用 Microsoft 365 / smtp.office365.com，用户确认仅用外部 QQ 地址注册 Microsoft 账号，没有 Outlook/Hotmail/Live 邮箱别名；该外部地址不是微软企业邮箱，Microsoft OAuth 也不会授权读取腾讯 QQ 邮箱。个人预设应使用 smtp-mail.outlook.com:587 / STARTTLS / OAuth2。已确认配置不匹配，但 535 具体服务端拒绝原因仍需正确身份重测，不凭一条错误断言权限缺失。
- 已打开官方账号别名管理入口，由用户选择地址并完成添加；未创建/删除别名、改主别名、保存新账号、再次授权或发送邮件。下一入口见 MICROSOFT_OAUTH_WORKING.md。

### Microsoft OAuth 阶段提交（2026-10-10）

用户要求提交本轮修改。提交范围为原生 Release 的 Microsoft Client ID Secret 检查/注入、Microsoft 使用与发布说明、长期约定和实际注册/编译/SMTP 535 工作记录。真实 Client ID、`.env.local`、截图、邮箱数据和令牌不提交。0.1.9 收件可靠性、发件副本、版本和相关工作点仍保留为独立未提交工作，不以本次配置提交宣称这些功能已完成验收。此次只创建本地 Git 提交；推送、云端构建和正式发布未执行。

## 2026-10-10 0.1.9 可靠性与列表修复关键节点

源码基线 1191ce1/main；本轮新增有限次只读副本核对、旧精确 QQ 记录迁移、IDLE 60 秒/NOOP 45 秒截止与区别触发、跨时区排序和固定未读标识。209 前端（npm test）、283 Rust（npm run test:rust）、19 桌面脚本、39 vendor IMAP、UI/生产构建、Pages 静态桥隔离、格式/cargo fmt/diff 与 release:check 通过；源码提交/Actions/发布资源以 RELEASE_019_WORKING.md 持续更新。

C 的实时通知/在线正文与 QQ 已存在副本核对成功；D 已收到且企业副本上传核对成功，不把 D 或静默 NOOP 记作延迟验收。C/D 原件 hash 与上传任务保持一致，B 旧副本已恢复只读核对，未向双邮箱外发信，真实原件/截图/数据库未提交。Google 新授权/刷新、微软 SMTP/刷新、繁忙大附件/断网睡眠、外置盘/正式升级仍未完整验收，下一阶段按工作点接续。

## 2026-10-10 0.1.9 正式发布与下一阶段

220f4cc 固定源已推送，Release macOS 38051136526 的 check、双架构和 draft 全成功；20:22:33（Asia/Shanghai）正式发布为 latest。七资源大小/SHA256、更新签名、公钥/manifest、版本/架构/稳定标识/EML/完整 codesign/许可资源、Google/Microsoft backend 编译配置、DMG 与归档全部 app 文件一致性通过。公开 latest.json 逐字节匹配、标签固定源与两架构更新 URL HTTP200；未执行本次实际安装/原位升级，详见 RELEASE_019_WORKING.md。Microsoft 仍待实际 Outlook 邮箱 SMTP/刷新验收，默认配置装包通过不代表服务商全面可用。

搜索后续在隔离的 rusqlite bundled SQLite3.46 虚构五万条库验证 trigram + literal 确认、短词回退与 SQL 对话固定页，记录数值/冷缓存限制/复现代码，生产 FTS/时间筛选/游标尚未接入。接续 SEARCH_SCALE_WORKING.md 的事务投影、引用图/查询代际和两种列表真分页；保留 SAVE/SYNC/服务商/正式安装及 P1 的全部未完成范围。

## 2026-10-10 SEARCH-01 生产索引子阶段

当前分支codex/search-scale，从7e4b122接续。search.rs + Store初始化/snapshot已使用事务维护的全文候选和typed投影；5项专项/288Rust全量、格式及原生标题搜索通过，原件/标记/日期/来源不修改，测试后恢复空搜索。FTS真实NUL截断已通过精确回退保护，迁移/重启/删除/回滚/解析修复及隔离边界有回归。

该子阶段不是整体搜索/规模完成：SQL两模式真分页、5000限制解除、日期筛选、正文覆盖提示及完整Store五万封指标仍待，正式版本保持0.1.9。接续同一分支SEARCH_SCALE_WORKING.md，完成完整功能门槛后合入main、清理工作分支并先远程构建新版本；SAVE/SYNC/服务商/升级/P1未完成项保留。

## 2026-10-10 PAGING-01 后端子阶段

当前分支codex/search-scale，基线b65e3ab。新paging.rs及IPC提供固定≤200 SQL页、完整图计数/范围状态、版本/范围游标、同快照metadata与直接seek邻居。8专项/297Rust全量通过，日期/未知正文/源隔离/重复更新/并发/5000后邻居均有虚构回归；未用真实MIME或改变邮件。无前端改动或云端新版，正式仍0.1.9。

下一入口SEARCH_SCALE_WORKING.md：前端api/App/demo真正页追加和reset、取消累计5000，阅读不得重载前缀或混入seek片段；shadcn日期/覆盖说明与完整Store五万封指标仍待。完成后完整门槛合并main清理分支并远程构建，其他SAVE/SYNC/服务商/安装/P1未完成项保留。

## 2026-10-11 PAGING-02 关键节点准备

工作分支codex/search-scale完成界面固定页/邻居、日期与正文覆盖、尾页刷新保持以及全局统计索引优化，已同步0.1.10版本。原生下一页400/4158及虚构静态页面操作验收；五万条合成Store测量满足所测单机首屏/首批目标，但并非真实冷缓存或多Mac。最终测试/源码/Actions/正式资源以RELEASE_010_WORKING.md持续更新，当前尚未构建发布。

下一步先完整门槛提交合并并远程触发新版，再核验双架构资源和公开端点；随后附件转发/拖拽及快捷操作。整个开发计划仍未完成，不删除繁忙/弱网/睡眠、外置存档、服务商OAuth/标签/发现、正式安装/升级/旧仓库迁移/签名及P1待办。

## 2026-10-11 0.1.10 正式发布

固定源fa6bb6e，Release38104135660四任务全成功，10:16:43发布为latest；七资源/签名/版本架构/稳定标识/EML/完整app签名/许可/原生OAuth配置、DMG与归档全部app文件一致性通过，公开manifest逐字节、tag固定源和两架构HTTP200核对。完整结果RELEASE_010_WORKING.md。工作分支已合并/删除，README/USAGE/UPDATES同步；未安装或原位升级，真实数据截图未提交。

下一阶段普通转发携带/选择原附件、写信管理副本与拖拽，现码/约束入口ATTACHMENTS_NEXT_WORKING.md；真实冷缓存、多Mac/繁忙网络、完整保存/外置盘、服务商/签名/旧客户端迁移与P1仍未全完成。

## 2026-10-11 ATTACH-01 管理副本与拖拽子阶段

分支codex/compose-attachments，基线1e597ef，实现范围/约束/失败和具体入口ATTACHMENTS_NEXT_WORKING.md。8Rust专项/305全量、227前端、UI/TS/生产/Pages隔离/格式/check通过；真实转发/实际系统拖拽/原生重启恢复待验收，没有本轮真实发信或数据破坏。正式仍0.1.10，未做下一版源码合并/构建/发布。

下一先稳定原生和授权双邮箱小附件验证，恢复测试设置，保留原件/姓名/实际收件范围保护；再完整门槛与关键节点远程新版，后续快捷键/真实矩阵仍未完成。
