# 本机 MCP 邮件、工作台和接入指南（2026-12-06）

## send_draft 显式发信（2026-12-23）

- **代码完成**。新增第 17 项邮件工具 `send_draft`（邮件 16→17，含工作台 8 项合计 **25 项**；默认只读仍 14 项，`--mcp-account` 单账号只读 10 项 / 写入 17 项）。两步设计：`create_draft` 先写入草稿供核对，`send_draft` 再按 `draftId` 显式发送，把「写内容」与「不可逆外发」分成两次独立授权。发送复用桌面 `network::send` 入口（钥匙串凭据、SMTP/EWS 路由、PGP 与发件箱去重守卫全部沿用），MCP 层不重新实现发信、不自行删除草稿，生命周期与桌面路径一致。标注 `destructiveHint=true`、`readOnlyHint=false`、`idempotentHint=false`、`openWorldHint=true`。**边界变更提案**：仅解除「对外发信」的桌面独占（显式 `send_draft` + `--mcp-write`，草稿须先存在）；收取、服务器移动/删除、附件导出与凭据仍由桌面端独占，信任警告保留。同步更新 USAGE 工具表与计数、IMPLEMENTATION MCP 节、官网 `/mcp/` 手册（`mcp-guide.tsx` 与双语站点文案、首页统计）、欢迎页 writeHint 与 AI 自动配置提示词。
- **守卫**。id 校验（`valid_id`）→ 草稿存在性 → 账号范围（单账号会话跨账号草稿按不存在拒绝）→ 复用 outbox 锁定谓词（scheduled/overdue/paused/sending/sent），命中即拒绝并提示检查 Sent/Outbox；uncertain/failed 记录虽通过 MCP 谓词，仍被后端 `send_with` 去重守卫拦截（「这封邮件已有发送记录」），绝不自动重发。跨进程竞态的真正串行点是 outbox 主键 INSERT（先于任何网络投递）：败者撞 UNIQUE 约束，MCP 层把裸约束报错映射为与锁定谓词一致的友好文案。后端中文错误以英文前缀透传：`Send failed: {e}`。
- **自动测试**。TDD：先写 4 项新测试，RED 共 6 项失败（4 项新测试 + 2 项工具计数断言 16/24），实现后 GREEN。覆盖：写门控与 destructive 标注（只读会话不可见、调用不可用）；非法/未知/跨账号 draftId 拒绝且不产生 outbox 记录；五种锁定状态逐一拒绝且不新增记录、uncertain/failed 由后端守卫拦截且原状态不变；禁用账号错误透传（`Send failed: 此账号已暂停…`）且无 outbox 记录。钥匙串成功路径无法在 MCP 上下文测试（`send()` 对 MCP 无可注入传输缝），由既有 `network::send_with` 测试覆盖，未引入钥匙串 mock。Rust 全量 623 项库测试通过（9 项既定忽略）、1 项 MCP stdio 集成测试通过；`cargo fmt --check`、`pnpm check:i18n`（2,326 条）、`pnpm check:ui`、`pnpm format:check`、`git diff --check` 通过；前端 `mcp-setup` 5 项与 `App.test.tsx` 111 项通过（并行负载下一次 seek 超时单独复跑通过，与本改动无关）。
- **未验证**。经 MCP 的真实服务器发送（SMTP/EWS）未执行；钥匙串成功路径依赖既有 `send()` 测试；真实客户端对 `destructiveHint` 的确认交互、原生实机、云端构建、官网部署与正式发布未执行。

## 深度邮件能力、通用接入体验与官网视觉升级

- **代码完成**。Rust MCP 邮件工具由 6 项扩展至 16 项，加上工作台 8 项合计 **24 项**（默认只读 14 项，追加 `--mcp-write` 启用全部 24 项；`--mcp-account` 下为只读 10 项 / 写入 16 项）。新增 `get_conversation`（只读会话线程）、`get_mailbox_overview`（账号/目录未读与标签/草稿概览）、`get_mail_activity`（年度收发与联系人排行）、`list_tags`、`manage_mail_tag`、`file_mail_local`、`list_drafts`、`get_draft`、`update_draft`、`delete_draft`；增强 `search_mail`（`tag`/`attachmentsOnly`）、`get_mail`（`cc`/会话信息/本地存档附件元信息）、`set_mail_flags`（支持 1–50 封 `mailIds` 批量更新）与 `create_draft`（支持 `replyToMailId`/`replyAll` 回复头与收件人自动填充），同步更新 `scripts/windows-smoke.ps1` 工具数量校验。桌面欢迎页移除裸露 shell 启动行，改为轻量 MCP 快捷栏 + shadcn 弹窗，提供发给任意 AI 的自动配置提示词、通用 `mcpServers` JSON、独立 `command`/`args` 字段与 CLI 命令。官网首页与 `/mcp/` 统一深色编辑质感，首页新增工作台实时演示标签、工作台与 24 项 MCP 展示区及 Linux 双架构三格式下载，`/mcp/` 升级为支持写入开关和单账号范围的通用生成器及可筛选 24 项工具参考。
- **自动验证**。Rust 全量 546 项库测试与 1 项 MCP stdio 进程测试通过（8 项既定忽略，含 8 项 MCP 专项测试）；前端 `mcp-setup`（5 项）、`download-platform`（11 项）及 `App.test.tsx`（106 项）共 122 项通过；`pnpm check:ui`、`pnpm check:i18n`（2,302 条）、`pnpm format:check`、`cargo fmt --check`、`pnpm build`、`pnpm build:preview` 与 `git diff --check` 通过。
- **场景验收**。通过隔离浏览器在 1440×900 与 390×844 检查首页、`/mcp/` 与 `/demo/` 欢迎页，核对 5 标签演示、工作台与 MCP 区块、Linux 下载、写入开关联动、4 种通用接入方式、24 项工具筛选、英文切换与欢迎页弹窗交互，并修复英文重复品牌名、双栏标签对齐、吸顶顶栏不透明度、JSON 换行与高度裁切等视觉细节（修复后已重跑生产与预览构建）。桌面原生实机、真实邮箱、原生剪贴板与安装包尚未点验。
- **云端构建、官网部署、正式发布**未执行。

## 欢迎页接入命令与官网工具手册

- **代码完成**。欢迎页在三项功能下以 11px 展示可复制的通用 MCP 启动参数，不预设特定智能体；桌面取当前可执行路径，演示路径标为示例。「查看更多」打开官网双语指南。指南默认展示通用 JSON，可切换各客户端，按操作系统及自定义路径生成配置，逐项说明十四项工具的读写权限和返回内容，并提供未读邮件、邮件跟进及周报草稿示例。
- **自动验证**。官网目录与 Rust 注册名称逐一比对，14 项工具及两种语言的说明齐全。命令生成测试覆盖通用启动参数、PowerShell 当前用户目录、自定义含引号路径和 JSON 路径。桌面前端和官网预览生产构建、UI/i18n、格式和差异检查通过。
- **场景验收**。浏览器演示中核对功能行下方字号、复制成功状态及跳转，1000 × 650 窗口完整显示提示。官网实测通用 JSON、Windows PowerShell 命令、自定义 Windows JSON、Linux 路径与复制反馈，390px 英文页显示 14 项工具且无横向溢出。macOS 原生开发版欢迎页已实机查看，确认通用启动参数、复制按钮与「查看更多」显示正常。桌面原生剪贴板写入及 Windows/Linux 安装包运行未验证。
- **云端构建、官网部署、正式发布**未执行。

## 工作台与接入入口

- **代码完成**。`list_work_projects`、`list_work_items`、`get_work_item`、`get_work_report` 提供只读工作台查询。写权限下增强 `save_work_item`、`save_work_project`，并新增 `delete_work_item`、`delete_work_project`，覆盖事项、关联邮件、子任务、提醒设置、项目创建、重命名和删除。删除按 revision 校验，删除事项保留关联邮件，删除项目保留事项并归为未分配。写入复用桌面事务与记录版本约束。欢迎页加入复制通用 MCP 启动参数和帮助链接，官网新增双语 `/mcp/` 页面。
- **自动测试**。Rust 全量 544 项库测试和 1 项 MCP stdio 进程测试通过、8 项既定忽略，包含 MCP 八项工作台与六项邮件工具。专项覆盖虚构邮件关联、跨日查询与报告口径、父子状态、项目重命名、删除数据边界及过期版本拒绝。App 106 项、MCP 配置生成 4 项、桌面生产构建、官网与演示构建及双语检查通过。
- **场景验收**。隔离浏览器在 1000px 深色演示打开指南，核对 390px 标签页无重叠或横向溢出、客户端切换、复制内容、双语和实用示例。macOS 的 Codex 用隔离配置发现默认只读 8 项、显式写入 14 项、限账号只读 4 项。macOS 原生开发版欢迎页已实机查看，接入提示与跳转链接显示正常。桌面原生剪贴板写入、真实邮箱写入和 Windows/Linux 安装包未验证。
- **云端构建**未验证。
- **官网部署与正式发布**未执行。

## 邮件 MCP 首轮

- **代码完成**。基于工作树起点 `1c60931`。桌面程序通过 `--mcp` 提供 JSON-RPC stdio 入口。默认提供查询与读取工具，可限制单一账号，显式启用写入后可修改已读、星标及创建纯文本草稿。Windows 已安装 GUI 子系统的冒烟脚本增加重定向管道、工具发现及退出检查。
- **自动测试**。`cargo check --locked --manifest-path src-tauri/Cargo.toml` 与 `cargo test --locked --manifest-path src-tauri/Cargo.toml` 通过。Rust 全量 542 项库测试和 1 项进程测试通过，8 项既定忽略，包含 MCP 五项。桌面脚本 57 项、Rust 格式、Prettier 和差异检查通过。临时数据库验证只读连接和账号限制、分页代次失效、正文缺失和 UTF-8 截取、标记入队、原件字节不变和草稿请求去重。
- **场景验收**。macOS 的 Codex CLI 0.174.0 用临时启动参数连接本次构建的桌面二进制，成功发现四个只读工具。进程级测试使用未初始化的隔离路径，启动、发现工具、关闭 stdin 后退出，并核对目录未被创建。真实邮箱、自签应用包和 Windows/Linux 原生 MCP 运行未验证。
- **云端构建**未验证。
- **正式发布**未执行。

接入参数和使用方式见 [使用说明](../../USAGE.md#智能体通过-mcp-管理邮件和工作台开发预览)，协议与数据边界见 [实施说明](../../IMPLEMENTATION.md#本机-mcp-邮件与工作台接口2026-12-06开发预览)。
