# Exchange EWS 账户支持方案（EWS_EXCHANGE_PLAN）

日期：2026-12-18 · 状态：已实施；自动测试与授权实机验收通过（2026-12-22）；云端构建/正式发布未验证 · 分支：`feat/ews-exchange`

## 1. 背景与实测证据

目标：让雁信能接入只暴露 EWS 的企业内网 Exchange 邮箱（实测环境：某企业内网 Exchange 2010，CAS 主机名 `cas.example.internal`；本节主机名与 IP 均为脱敏占位，技术事实保留）。2026-12-18 实测：

| 项 | 结果 |
| --- | --- |
| `webmail.example.internal` / `autodiscover.example.internal` / `mail.example.internal` | 同指 192.0.2.10（RFC 5737 文档地址段） |
| IMAP 143/993、POP3 995、SMTP 465/587 | 全部关闭 |
| POP3 110 | 开，Exchange 2010 POP3；STLS 仅旧版 TLS（openssl 以 TLS1.2/1.1 均握手失败） |
| SMTP 25 | 开，仅明文 AUTH NTLM LOGIN，EHLO 无 STARTTLS |
| HTTPS 443 | TLS 1.2 可协商（ECDHE-RSA-AES256-SHA384） |
| 证书 SAN | 仅 `mail.example.internal`、`autodiscover.example.internal`（**不含 webmail**）；系统信任库已含该内网 CA（不带 `-k` 请求返回 401 而非证书错误） |
| `https://mail.example.internal/EWS/Exchange.asmx` 与 autodiscover 同名端点 | 401，`WWW-Authenticate: Negotiate` + `NTLM`，**无 Basic** |

结论：IMAP/POP3/SMTP 路均不可用或不满足「强制证书校验 + 加密」红线；EWS over HTTPS + NTLM 是唯一全功能路。本方案新增 `ews` 协议后端，不改动 IMAP/POP3/SMTP 既有行为。

## 2. 目标与非目标

目标（单个 PR 内的完整基本循环）：

1. 添加 Exchange 账户：EWS URL + 用户名 + 密码，NTLM 认证。
2. 服务器文件夹树发现与缓存。
3. 增量同步（SyncFolderItems）+ 原始 MIME 存档 + 复用现有索引/规则/FTS。
4. 阅读与附件（走现有 MIME 路径）。
5. 已读状态回写（UpdateItem IsRead）；星标保持本地。
6. 发信/回复/转发/定时发信（CreateItem SendAndSaveCopy）。
7. 连接测试（认证 + 收件箱文件夹可达）。

非目标：autodiscover 自动发现、IDLE/推送、日历/联系人/会议室、EWS 账户的服务器侧移动/复制/服务器规则动作（本地规则仍生效）、Basic/明文连接选项、Exchange Online OAuth（M365 已走 IMAP OAuth）、比 Exchange2010 更新的 schema 特性。

## 3. 账户模型与校验

- `models.rs` Account 新增字段 `ews_url: String`（`#[serde(default)]`，camelCase `ewsUrl`），存完整 https URL（含 `/EWS/Exchange.asmx` 路径）。现有 `incoming_host` 校验禁 `/`（models.rs:89），故路径不能塞旧字段。
- `protocol` 白名单加 `"ews"`（models.rs:65）；`auth` 仍为 `"password"`（NTLM 是传输层认证机制，不是新的账户认证种类，凭据复用 vault 的 `Secret.password`）。
- 校验分支：`protocol == "ews"` 时跳过 incoming/smtp 的 host/port/tls 配对校验，改为校验 `ews_url`：scheme 必须 https、host 非空且不含空白/控制字符、允许 path；其余通用校验（邮箱地址、用户名非空等）不变。
- 前端 `makeAccount` 为 ews 预设派生占位值：`incoming_host`/`smtp_host` = URL host、port = 443、tls = `"tls"`，保证通用展示/指纹代码（operations.rs:48 含 protocol）不缺字段；所有网络入口先按 protocol 分支，不会用这些占位值建 IMAP/SMTP 连接。
- `types.ts` protocol 联合加 `"ews"`、Account 加 `ewsUrl: string`。

## 4. NTLM 客户端（新模块 `src-tauri/src/ntlm.rs`）

选型变更说明：原设计拟用 sspi crate；核实 sspi 0.24.0 无 feature 开关，依赖树含 cryptoki（智能卡）、hickory（Kerberos DNS）、picky（ASN.1）等全栈，对仅需 NTLM 的邮件客户端过重。改为手写 MS-NLMP 认证子集（NTLMv2），依赖仅 `md4`、`md-5`、`hmac`（RustCrypto，与 sspi 内部 NTLM 所用同族）。

- 消息：Type1（协商 flags：NTLMv2、Unicode、Target Info、Always Sign、NTLM、Request Target、Version；带 workstation/domain 可选空）、Type2 解析（server challenge、target name、flags、Target Info AV 对：NbDomainName/NbComputerName/DnsDomainName/DnsComputerName/AvFlags/Timestamp）、Type3（NTLMv2 response + MIC + session base key + flags + UTF-16LE domain/user/workstation）。
- NTLMv2：NTOWFv2 = HMAC-MD5(MD4(UTF16LE(password)), UTF16LE(upper(user)+domain))；response = HMAC-MD5(NTOWFv2, server_challenge || blob)，blob 含 timestamp（Type2 Timestamp AV 对优先，否则本机时间）与 client challenge；MIC = HMAC-MD5(ExportedSessionKey, Type1||Type2||Type3)，当 Type2 flags 含 MsvAvFlags MIC 位时置零重算流程按 MS-NLMP 3.1.5.1.2；ExportedSessionKey = HMAC-MD5(NTOWFv2, NTLMv2 response 的 HMAC 部分)。
- domain 取 Type2 Target Info 的 NbDomainName（用户只填邮箱前缀用户名，域由挑战给出）；user 原样大写化按 MS-NLMP。
- HTTP 承载：Type1 base64 放 `Authorization: NTLM <b64>` → 401 带 Type2 → Type3 同连接重发 → 200。reqwest blocking 连接池保持同 TCP 连接（NTLM 连接级认证）；每会话一个 client；Type3 后仍 401 直接报认证错误，不循环重试。
- 正确性门禁：MS-NLMP 4.2.4 NTLMv2 官方测试向量单测（含 MIC 用例）；另以脚本化 401 挑战做握手单测；真实服务器 spike 见 §12。
- 红线：密码只从 vault 取；NTLM 中间值（hash/session key）不落日志、不落盘。

## 5. EWS SOAP 客户端（新模块 `src-tauri/src/ews.rs`）

- 传输：reqwest blocking（现有依赖，native-tls 系统信任库）+ quick-xml 0.42 手写 SOAP envelope；`RequestServerVersion Version="Exchange2010"`（2010 RTM 安全，更新服务器亦接受旧版本请求）。
- TLS 策略：始终校验原服务器名与系统信任链（红线 rust-backend.md:28/55），不提供跳过校验选项；URL host 不在证书 SAN 时握手失败，按传输类错误直出「EWS 请求失败：{reqwest 原始错误}」，无专用提示键（实测 webmail 主机名不在 SAN，需改用证书包含的 mail/autodiscover 主机名，见 §10）。
- 代理：全局 ProxyConfig 覆盖 ews（红线 :53-55），reqwest::Proxy 按 kind 建 http/https/socks5，代理密码从 vault 取；直连回退仅限发信数据前（沿用现有语义）。
- 重定向：SOAP POST 不跟随重定向；3xx 视为配置错误 surfaced。
- 操作集：`FindFolder`（文件夹树）、`SyncFolderItems`（增量）、`GetItem`（含 `MimeContent` base64 与 ItemId/ChangeKey）、`CreateItem`（发信）、`UpdateItem`（IsRead）。SOAP Fault 解析出 ResponseCode/MessageText 映射双语错误（§10）。
- 可测试性：客户端结构体持有可注入传输闭包 `Fn(Request) -> Result<Response>`（生产 = reqwest；测试 = 固定 SOAP 响应脚本），沿用 `send_with` 的注入风格。
- 分页：SyncFolderItems `MaxChangesReturned=512`，循环直到 `MoreChangesAvailable=false`；SyncState 持久化（§6）。

## 6. 同步语义与存储

- 新表两张（store.rs init batch，幂等 CREATE TABLE IF NOT EXISTS，无破坏性迁移）：
  `ews_items(account_id TEXT NOT NULL, folder TEXT NOT NULL, item_id TEXT NOT NULL, change_key TEXT NOT NULL, mail_id TEXT, active INTEGER NOT NULL DEFAULT 1, PRIMARY KEY(account_id, folder, item_id))`；
  `ews_sync_state(account_id TEXT NOT NULL, folder TEXT NOT NULL, state TEXT NOT NULL, PRIMARY KEY(account_id, folder))`。
- `sources.remote_id` 存 `ews:{ItemId}`（**不含 ChangeKey**：ChangeKey 随标志更新变化，进 remote_id 会破坏去重与 reconcile）；ChangeKey 只存 `ews_items`。`operations.rs:61 remote_identity` 对该格式返回 None，IMAP 标志回写/移动/APPEND 队列自动跳过（既有 `protocol != "imap"` 守卫），不伪造 UID/UIDVALIDITY（红线 :27/:32/:61-62）。
- 同步入口：`network.rs:1652 sync_inner` 与单目录入口 `sync_folder_with_updates`（network.rs:4996，其 :5002 非 imap 回落处）各加 `else if a.protocol == "ews"` 分支：读 ews_sync_state → SyncFolderItems 分页 → Create/Update 事件 GetItem(MimeContent) → base64 解码 → `store.ingest(raw, folder, "ews:{ItemId}")`（复用存档/索引/规则/FTS，POP3 已走同路径）→ 更新 ews_items.change_key 与 ews_sync_state；Delete 事件 →  sources.active=0 + 按现有 reconcile/留存语义收敛（store.rs:1025 路径）。
- 留存语义：ews 不做任何服务器侧删除，`server_retention_days` 对 ews 不生效（界面该字段对 ews 隐藏）；本地留存跟随 `save_locally` 既有语义。
- 首同步：SyncState 空时 SyncFolderItems 返回全量 Create 事件，无需单独 FindItem 全量路。
- 失败记录：ews 同步失败写 `folder_health` + `logs`（folder_health.rs:28 既有表）；**不改 `sync_failures`**（其 uid INTEGER NOT NULL 为 IMAP 语义）。
- 无 IDLE：realtime.rs 已只筛 imap；ews 走周期 sync_interval_minutes 轮询。单账号独占连接红线对 ews 表述为：同一账号同一时刻仅一个同步任务（沿用 sync_scope 的停止/独占判定）。
- 长网络等待与 MIME 写入不入 SQLite 长写事务、两阶段提交（红线 :21/:22）：GetItem 网络在事务外，ingest 沿用现有两阶段。

## 7. 已读回写与文件夹

- 回写：`operations.rs:103` 的 `protocol != "imap"` 跳过改为「imap 走既有队列；ews 仅 read 入队；其余协议跳过」；worker 加 ews 分支：`UpdateItem` 设 `IsRead`（ItemId + 当前 ChangeKey；ChangeKey 冲突时重取 GetItem 一次再试，仍失败记 folder_health，不静默丢）。star 不入服务器队列（与 POP3 现状一致）。
- 文件夹树：`network.rs:4644 folder_list` 加 ews 分支 → FindFolder（区分公共/根，遍历子文件夹）→ 写 `remote_folders` 缓存（remote.rs:35）。重构 `remote.rs:553 listed_folder` 的入参从 `imap::types::Name` 改为中性 `FolderDescriptor { name, display_name, role, delimiter, selectable }`；IMAP 路径在调用处转换（modified-UTF7 解码留在 IMAP 转换层），ews 直接构造（DisplayName 原样，角色按 FolderClass/WellKnownFolderName 映射 Inbox/Sent/Drafts/Deleted）。
- 文件夹增删改 command（network.rs:4704/4757 非 imap 拒绝）保持拒绝 ews（非目标）。
- 前端树构造 remote-folders.ts 不变（读缓存行）。

## 8. 发信

- `send_with`（network.rs:1998）的 deliver 闭包加 ews 分支：`CreateItem` `MessageDisposition="SendAndSaveCopy"`，`MimeContent` = outbox 原始 RFC822 base64（含附件，原件不可变红线）。服务器接受 = outbox sent；**不做本地 outbox-UUID 的 Sent ingest**（network.rs:1970/2095 分支跳过 ews），Sent 视图由 Sent 文件夹同步带回服务器副本；`sent_uploads::insert` 既有非 imap 跳过不变。
- 「接受 ≠ 送达、结果不明不自动重发」语义零改动（outbox uncertain 重启语义沿用 store.rs:218）。
- 定时发信：`deliver_scheduled`（network.rs:2070）同一 deliver 闭包分支。
- PGP 分支：现有 PGP 直连 SMTP 捷径（network.rs:1934）条件加 `protocol != "ews"`；ews 账户的 PGP 签名/加密产物本身就是 MIME，统一经 send_with 的 ews deliver 走 CreateItem MimeContent，不建 SMTP 连接。
- 连接测试 `test_with_progress`（network.rs:639）ews 分支：NTLM 认证 + FindFolder 收件箱 → 成功文案沿用「收件和发信服务器均已验证」改为 ews 专用双语文案（EWS 端点已验证）。

## 9. 前端

- providers.ts 预设：Provider 类型加可选 `ews?: boolean`；新增 `{ id: "exchange", name: t("account.provider.exchange"), domain: "", ews: true }`；makeAccount 对 exchange 设 protocol ews、auth password、ewsUrl 空串 + 派生占位（§3）。
- account-dialog.tsx：protocol ews 时表单仅 显示名称/邮箱地址/EWS URL/用户名/密码；隐藏 incoming/smtp host/port/加密下拉与 OAuth 区；URL 输入 placeholder `https://mail.example.com/EWS/Exchange.asmx`；校验镜像 models.rs ews 分支；连接中/失败文案双语。组件全 shadcn/ui（UI 铁律）。
- account-dialog.test.tsx 增 ews 用例（字段显隐、校验、预设顺序不破坏既有用例）。
- i18n 新键（zh-CN/en 同步，check:i18n 绿）：`account.provider.exchange`、`account.editor.ewsUrl`、`account.editor.ewsUrlPlaceholder`、`account.editor.ewsUrlInvalid`、`account.editor.ewsConnected`、`account.editor.ewsAuthFailed`、`account.editor.ewsFault`（插值 ResponseCode）。原稿另列的 `ewsUrlHostMismatch` 与 `ews.syncFailed` 未接线，已随终审删除（见 §10 实际行为）。

## 10. 错误映射

| 情形 | 用户可见（双语键） |
| --- | --- |
| NTLM 401 终态 | ewsAuthFailed（用户名或密码错误，或账户不允许 NTLM） |
| TLS 握手/主机名不符 | 「EWS 请求失败：{reqwest 原始错误}」（传输层原始错误直出，无专用提示键；需自行改用证书包含的主机名） |
| SOAP Fault ErrorAccessDenied | ewsAuthFailed |
| SOAP Fault ErrorInvalidUrl / ErrorServerNotFound | ewsUrlInvalid |
| 其他 Fault | ewsFault（带 ResponseCode） |
| 同步网络中断 | 仅记日志（文件夹保持可见，传输类瞬时错误绝不隔离），下周期重试（不自动重发任何写操作） |

诊断日志只输出协议结构与任务状态（红线 architecture-and-security.md:24），不含密码/NTLM 中间值/邮件正文。

## 11. 测试与门禁

- ntlm.rs：MS-NLMP 4.2.4 向量单测（NTLMv2 + MIC）、脚本化 Type2 挑战握手单测、domain 取自 AV 对单测。
- ews.rs：注入传输的固定 SOAP 单测（FindFolder/SyncFolderItems 分页/GetItem MimeContent/CreateItem/UpdateItem/Fault 映射/重定向拒绝）。
- 同步分支：temp store + 注入传输端到端（首同步全量、增量 Create/Update/Delete、sync_state 持久化、remote_id 格式、ingest 复用断言）。
- 回写：operations 队列 ews read 入队/star 不入队单测。
- 发信：send_with 注入 ews deliver 单测（SendAndSaveCopy、跳过本地 Sent ingest、uncertain 不重发）。
- 前端：account-dialog.test.tsx ews 用例；providers 预设经其覆盖。
- 门禁：`cargo fmt --check`、`pnpm test:rust`、vendored imap-proto 测试、`pnpm check:i18n`、`pnpm check:ui`、`pnpm format:check`、`pnpm test:changed`、`pnpm build`、`git diff --check`。

## 12. 验收与授权边界

- 仓库默认真实收发边界（腾讯企业邮 ↔ QQ）不变。内网 Exchange 实机验收为**用户另行明确授权的例外**：只读 spike（NTLM 登录 + FindFolder + GetItem 最新一封）与自发自收测试（收件人仅本人公司邮箱），凭据经用户同意存 macOS 钥匙串、脚本 stdin 取用、不进 argv/日志/Git。
- 五阶段记录进 docs/DEVELOPMENT_STATUS.md 新检查点（working 文档同步）：代码完成 / 自动测试通过 / 场景验收（授权例外，附 spike 证据脱敏摘要）/ 云端构建、正式发布 = 未验证。
- spike 脚本为本地一次性产物，不入仓库。

## 13. 局限（PR 描述与 USAGE 明示）

无推送（轮询）；星标本地；ews 账户无服务器侧移动/复制/服务器规则；无日历/联系人；schema 固定 Exchange2010；URL 主机名须在证书 SAN 内；NTLM only（服务器无 Basic 时唯一路，有 Basic 的服务器本方案亦走 NTLM）。

## 14. 交付与提交顺序

1. `feat(ews): NTLMv2 client with MS-NLMP vectors`（ntlm.rs + 依赖 md4/md-5/hmac + 单测）
2. `feat(ews): SOAP client with injectable transport`（ews.rs + 单测）
3. `feat(ews): account model, validation and dialog form`（models/types/providers/dialog/i18n + 前端测试）
4. `feat(ews): folder discovery and incremental sync`（store 表/sync 分支/folder 中性重构/回写 + 测试）
5. `feat(ews): send and scheduled send via CreateItem`（send_with/deliver_scheduled/test_with_progress + 测试）
6. `docs: EWS usage, development status checkpoint`（USAGE/DEVELOPMENT_STATUS/working）
7. 授权 spike + 验收记录（本地，不入 Git）
8. fork（用户 GitHub 账号，gh auth login 浏览器确认）→ push `feat/ews-exchange` → PR 至 `ansermail/anser:main`，标题 `feat: Exchange EWS accounts (NTLM auth, sync, read, send)`，body 含动机/实测证据/设计链接/测试/授权验收/局限。

每步独立可回滚；未验收分支不混入正式发布（红线）。
