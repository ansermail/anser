# Exchange EWS 账户支持工作点（2026-12-18）

- **发布进度**。功能和复核修复已随 [0.1.61](../releases/RELEASE_0_1_61_WORKING.md) 发布，标注为预览。本次未进行 Exchange 实网多页、跨设备已读和密送投递验收。下文保留各阶段原始记录。
- **分支与提交**：`feat/ews-exchange`，BASE `56545c9`（设计文档提交），代码 HEAD `c68950d`。设计文档 [EWS_EXCHANGE_PLAN](../../plans/EWS_EXCHANGE_PLAN.md)（已提交）；执行 plan 与 SDD 台账为本地工作产物，不入 PR。
- **范围**：8 任务计划——1 NTLMv2 客户端、2 EWS SOAP 客户端、3 账号模型/校验/表单、4 存储/同步/文件夹/已读回写、5 发信/定时/连接测试、6 文档与全量门禁、7 用户授权实机验收、8 PR。Tasks 1–7 已完成（Task 7 实测见下），Task 8 已通过 [PR #7](https://github.com/ansermail/anser/pull/7) 合入主线。
- **目标**：让雁信接入只暴露 EWS 的企业内网 Exchange 邮箱（实测内网 Exchange 2010：IMAP/POP3/SMTP 全灭或明文，EWS over HTTPS + NTLM 是唯一满足「强制证书校验 + 加密」红线的全功能路）。不改动 IMAP/POP3/SMTP 既有行为。

## 各任务落地（commits）

| 任务 | 提交 | 内容 |
| --- | --- | --- |
| 1 NTLMv2 | `672f943`、`e4868b7` | 新模块 `src-tauri/src/ntlm.rs`：Type1/Type2/Type3 握手、NTLMv2 response、MIC；MS-NLMP 4.2.4 官方向量单测；修正 MsvAvFlags 为 AV pair id 6（9 是 TargetName，plan 原稿笔误） |
| 2 SOAP 客户端 | `1cd5929`、`fcf87d7`、`f14dc5c` | 新模块 `src-tauri/src/ews.rs`：FindFolder / SyncFolderItems / GetItem / CreateItem / UpdateItem 与 Fault 解析，可注入传输闭包；`fault()` 对 NoError 返回 None；末腿任意 HTTP 状态回传 `(status, body)` 供故障映射；传输自持 reqwest Client；首腿 200 直接返回，不重复 POST |
| 3 账号入口 | `7391329` | `models.rs` 新增 `ews_url` 字段与 https 校验分支（拒 userinfo/空白/控制字符）；`types.ts`/`providers.ts` 新增「Exchange（EWS）」预设与占位 host 派生；`account-dialog.tsx` 仅显示名称/地址/EWS URL/用户名/密码；中英 i18n 键同步 |
| 4 同步与回写 | `d0ae88a`、`1367a09`、`5f5e3dd` | `ews_items`/`ews_sync_state` 两张幂等新表；FindFolder 文件夹树（中性 `FolderDescriptor` 重构）；SyncFolderItems 分页增量 + GetItem MIME ingest 复用存档/索引/规则/FTS；已读 UpdateItem 回写；隔离仅限故障类，ErrorServerBusy（限流）与传输类不隔离目录 |
| 5 发信 | `7d9254b`、`c68950d` | `send_with`/`deliver_scheduled` 的 CreateItem `SendAndSaveCopy` 分支；连接测试 NTLM + FindFolder 收件箱；PGP 保护原件统一经 CreateItem 投递；正文读取失败归类 uncertain；CreateItem 成功须正面证据 |
| 6 文档与门禁 | 本提交 | USAGE 邮箱配置节 EWS 段、DEVELOPMENT_STATUS 新检查点、本工作点；全量门禁（证据见下） |

## 关键设计决策

1. **手写 NTLMv2 而非 sspi crate**：sspi 0.24 依赖树含智能卡/Kerberos DNS/ASN.1 全栈，对仅需 NTLM 的邮件客户端过重；只新增 RustCrypto 的 `md4`/`md-5`/`hmac`。正确性双保险：MS-NLMP 官方向量单测 + 对服务器实际接受的 NTLMv2 向量逐字节校准（校准证明该服务器接受的 NTOWFv2 key 域为空串）。生产 Type3 域字段取 Type2 挑战的 NbDomainName（key 与域字段自洽）；带域形态的实网接受性已由 Task 7 实证：服务器接受（末腿 HTTP 200），无需改码。校准向量与抓包含密码派生材料，只存本机临时目录，严禁入 Git。
2. **可注入传输**：EWS 客户端持有 `Fn` 传输闭包（生产 = reqwest blocking + native-tls 系统信任库；测试 = 固定 SOAP 响应脚本），沿用 `send_with` 注入风格。SOAP POST 不跟随重定向（3xx 视为配置错误）；全局代理覆盖 EWS，代理密码从凭据库取；TLS 始终校验主机名与系统信任链，无跳过选项。
3. **存储**：`ews_items(account_id, folder, item_id, change_key, mail_id, active)` 与 `ews_sync_state(account_id, folder, state)`，`CREATE TABLE IF NOT EXISTS` 幂等建表，无破坏性迁移。`sources.remote_id` 存 `ews:{ItemId}`（不含 ChangeKey，避免标志更新破坏去重）；ChangeKey 只存 `ews_items`。IMAP 标志回写/移动/APPEND 队列按既有协议守卫自动跳过，不伪造 UID/UIDVALIDITY。
4. **删除即墓碑**：SyncFolderItems Delete 事件置 `sources.active=0` 并走既有 reconcile/留存收敛；不做任何服务器侧删除，`server_retention_days` 对 ews 不生效。
5. **已读回写**：`UpdateItem IsRead`（ItemId + 当前 ChangeKey）；ChangeKey 冲突时重取 GetItem 刷新一次再试，仍失败记 folder_health，不静默丢。星标保持本地（与 POP3 现状一致）。
6. **发信成功须正面证据**：CreateItem `MessageDisposition="SendAndSaveCopy"`，成功判据为 `ResponseClass="Success"` 或 NoError；HTTP 200 但无 SOAP 成功证据（如 HTML 门户/登录页）→ uncertain，不标 sent 不删草稿；POST 送达后读响应体失败同属传输类 → uncertain。failed/uncertain 一律不自动重发（「接受 ≠ 送达」红线零改动）。不做本地 outbox-UUID 的 Sent ingest，已发送视图由 Sent 文件夹同步带回服务器副本。
7. **PGP 保护路径**：ews 账户的 PGP 签名/加密即时发送与定时/队列同路走 `build_prepared_raw`，投递受保护原件；保护失败 → failed，绝不明文发出；PGP 直连 SMTP 捷径排除 ews。
8. **失败分类与目录隔离**：瞬时传输失败不得隔离目录（仓库不变量「传输失败 alone 不判来源无效」；隔离会隐藏 online-only 邮件并阻断已读 enqueue）；ErrorServerBusy 是 Exchange 限流瞬时态——回写 → Retry、同步 → 只 log+Err 不隔离；仅 SOAP Fault/认证/URL 类故障隔离。分类靠错误串特征（`account.editor.ews*` key 前缀、401 认证文案、「EWS 请求失败/响应读取失败」传输前缀）。
9. **能力边界**：无推送（按补查间隔轮询）、无日历/联系人、schema 固定 Exchange2010、NTLM only、URL 主机名须在证书 SAN 内、无服务器侧移动/复制/服务器规则动作（本地规则仍生效）。

## 验证证据（2026-12-18，本机 macOS arm64）

- **Rust 全量**：`pnpm test:rust` 602 passed / 0 failed / 9 ignored，另有 1 项集成测试通过。各任务评审轮计数：Task 2 修复轮 ntlm 8+1ign、Task 4 修复轮 589 passed、Task 5 修复轮 600 passed；终审修复波新增 ErrorItemNotFound 竞态 2 项后 602 passed，NTLM 校准（ignored）复跑 PASS。
- **校准**：NTLMv2 对服务器接受向量逐字节匹配（PASS）；向量文件不入仓库。
- **全量门禁**（Task 6，逐项）：
  - `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`：通过。
  - `pnpm test:rust`：602 passed / 9 ignored（+1 集成）。
  - `cargo test --manifest-path src-tauri/vendor/imap-proto/Cargo.toml`：40 passed。
  - `pnpm check:ui`：通过。
  - `pnpm check:i18n`：通过（2,320 条双语键，键与插值一致；终审删除 2 个未接线键）。
  - `pnpm format:check`：通过。
  - `pnpm test:changed`：纯文档改动无用例入选（`--passWithNoTests` 通过）；另行直跑 EWS 相关前端文件（见下）。
  - `pnpm build`（含 check:ui / check:i18n / tsc -b / vite build）：通过。
  - `git diff --check`：通过。
- **前端 EWS 专项直跑**：`pnpm vitest run src/components/account-dialog.test.tsx src/components/remove-account-dialog.test.tsx src/components/remote-folder-actions.test.tsx` → 3 文件 17 项全部通过（account-dialog 12、remove-account-dialog 3、remote-folder-actions 2）。本轮未出现既知的 jsdom 并行超时抖动（App.test.tsx / translation-activity.test.ts 未在直跑范围，全量 Rust 与构建均一次通过）。
- **真实场景验收**：通过（2026-12-22，用户明确授权例外，见下「实机验收证据」）。**云端构建、正式发布**：未验证。

## 实机验收证据（2026-12-22，Task 7，用户明确授权的例外）

环境：内网 Exchange 2010（mail.example.internal/EWS/Exchange.asmx，主机名脱敏），直连无代理（`ews::http_client` 内置 `no_proxy`），TLS 走系统信任链（内部 CA 已入本机钥匙串），未跳过任何校验。凭据经用户同意存 macOS 钥匙串（service=anser-ews-acceptance），运行时 `security … -w` 经 stdin 进入 harness 内存，不进 argv/日志/文件/Git；harness 为临时 `#[ignore]` 测试（network.rs 内临时模块），运行后整块删除、未入 Git；断言输出仅计数/布尔/状态码，不含密码、NTLM 值与真实邮件主题/正文/地址。

- **NTLM 握手**：Type1 → 401 挑战 → Type3（企业域，key 与域字段自洽的生产形态）→ 末腿 HTTP 200。**遗留裁定实证：服务器接受企业域 Type3，无需改域字段**。Type2 无 AvFlags（mic_required=false），MIC 路径实网未覆盖（与抓包一致）。
- **只读同步**：`ews_folders` 生产入口返回 9 个文件夹（INBOX TotalCount=76）；`sync_ews` 生产入口 INBOX 入库 76 封；最新一封真实邮件的 MIME 存档与 GetItem 原件逐字节一致，store 检索/FTS 路径命中（matched=1）。
- **自发自收**：主题「雁信联调」、收件人仅本人公司邮箱（地址脱敏）、无抄送密送。seam：`send_with` + 仓库真实投递核心 `ews_deliver_with_transport`（prepare 缝注入内存凭据以绕开钥匙串应用集成，直连传输由 `ews::http_transport` 构建）。CreateItem 正面成功凭据（ResponseClass=Success）、outbox 状态 sent；Sent 文件夹（显示名「已发送邮件」）参数化同步带回服务器保存副本；INBOX 增量同步收到自收副本。观察：CreateItem 成功后 Sent 副本非即时可见（Exchange 异步保存），数秒后的同步才带回——harness 以轮询等待处理，非客户端缺陷。
- **已读回写**：operations worker 路径（change_mail → due/claim → `apply_ews_read_with_transport` → finish），UpdateItem Success，新 ChangeKey 持久化且与旧值不同，本地已读态一致。
- **清理**：仅按精确 ItemId 对本次自建两封（INBOX 副本 + Sent 副本）执行 EWS DeleteItem（DeleteType=MoveToDeletedItems，可恢复删除；仓库无 DeleteItem 构造器，清理信封由 harness 构造、仍经仓库 `call_with` NTLM 传输投递），两封均 Success；随后同步的 Delete 事件将两条来源置 active=0 确认服务器侧删除。测试副本留在「已删除邮件」，未触碰其他真实邮件；本地临时库运行后销毁。
- **仍未验证**：云端构建、正式发布；PGP+EWS 实网发送（用户无 PGP 密钥，不扩授权）；定时发送实网（`send_scheduled` 钥匙串路由）；`send()`/`send_scheduled()` 完整钥匙串路由（harness 走 send_with seam）；MIC 路径（服务器 Type2 无 AvFlags，无法实网触发）。

## 已知边界

- 不同父目录下的同名子文件夹按层级路径区分。旧目录名只在无歧义时回退。
- FindFolder 返回行全部 `selectable=true`（msgfolderroot 已排除日历/联系人等非邮件目录）。
- INBOX 识别仅中英别名（德/法语等服务器需 DistinguishedFolderId 解析）。
- 后端错误串硬编码中文为存量惯例（前端 toast 原样展示），i18n 债务后续统一治理。
- 无推送/日历/联系人；星标仅本地；无服务器侧移动/复制/服务器规则。
- 冲突刷新 GetItem 下载全量 MIME 即弃（可改 IdOnly + parse_update 省带宽）；Update 无 ChangeKey 未变跳过（ingest hash 去重保正确）。
- DisplayName 含 `&…-` 形态会被 modified-UTF7 误解码（仅展示）；`content:` 远端 id 在 ews enqueue 被收但 apply 拒（建议限 `ews:` 前缀）。
- NTLM MIC 分支克隆 target_info 再插入的 AvFlags 重复/终止符边角；Type3 后非 200 一律报凭据错误，文案未带状态码；负路径（401 不重试/非 NTLM 挑战/畸形 Type2）无专测。
- `send()`/`send_scheduled()` 的 ews 路由未直测（钥匙串依赖，同 SMTP 先例）：Task 7 已实网覆盖 send_with + 真实投递核心 seam（即时发送）；完整钥匙串路由与定时发送实网仍未验证。
- 前后端 URL 校验非严格镜像；大写 scheme `HTTPS://` 被拒（从严）；URL 带端口时占位 host 含 `:port`（仅展示）。

## 外部评审修复（2026-12-23，PR #7 核查反馈）

[作者在原 PR 评论中提供了两笔修复](https://github.com/ansermail/anser/pull/7#issuecomment-7977774085)。原提交 `25a069a`、`fad79fb` 依次对应主线 `92e58d9`、`bc2c70e`，文件内容已比对一致。下表记录作者改动。

| 问题 | 核实 | 修复 |
| --- | --- | --- |
| 密送遗漏却显示成功 | 属实（lettre 默认丢 Bcc 头） | build_message_parts 对 ews 协议 keep_bcc()；SMTP 信封携带 Bcc、头部不泄露的既有行为不变并有回归断言 |
| 不完整回执判成功删草稿 | 属实（scan 容忍截断） | scan 到 Eof 元素栈非空即 Err；create_item_succeeded 要求 scan 完整成功，截断的 Success 片段→uncertain、草稿保留 |
| 截断同步推进游标 | 属实 | 同上严格 scan；截断页 parse_sync Err，游标不推进 |
| 分页字段 | 属实（只认 "true"） | MoreChangesAvailable 兼容 "1" |
| 他端已读不回传 | 属实（GetItem 只取 MimeContent） | GetItem 增取 message:IsRead；ews_merge_server_read 只改派生索引，本地待回写意图/本地导入覆盖优先，已发送/草稿类不接受未读观察 |
| 换服务器留旧游标 | 属实 | save_account 同事务清 ews_sync_state/ews_items、停用 ews: 来源；edit_account 的 source_changed 纳入 ews_url 并同清两表 |
| 同名子文件夹刷新失败 | 属实（name=显示名，重名 Err） | 文件夹名按父级链层级限定；sync 按限定名解析，保留无歧义旧名回退 |
| HTML 登录页判连接成功 | 属实（只查 200+无 Fault） | 连接测试须 parse_folders 非空，否则报「可能遇到登录页或代理拦截」 |

作者报告的测试结果为 Rust 617 通过 / 9 忽略（基线 602 + 评审修复 14 + edit_account 路径 1），全部先 RED 后 GREEN；cargo fmt / check:i18n / check:ui / format:check / git diff --check 通过。未做实网复测（合成注入传输测试，遵守真实收发授权边界）；Bcc 实网投递、IsRead 实网回传待维护者环境或后续授权验收。

## 维护者复核（2026-12-23）

- **代码完成**。原 PR 合并后在作者分支上追加的两笔提交通过 7/9 项复现测试。仅兼容 MoreChangesAvailable 的数字值仍会在标准响应中提前结束，仅在 GetItem 中获取 IsRead 则会遗漏 ReadFlagChange。补齐两项后，读取同步页时先验证游标，拒绝停滞的续页、缺少标识和无效的已读事件。收到已读变更时不下载原件，不覆盖本地待回写意图，按需更新 ChangeKey。
- **自动测试通过**。macOS arm64，在独立工作区临时应用上次的 9 项测试补丁，执行 `cargo test --locked --manifest-path src-tauri/Cargo.toml --lib pr7_`，补修后全部通过。移除临时补丁，保留标准多页、纯已读事件、错误游标及定时密送断言。`pnpm test:rust` 619 项库测试及 1 项集成测试通过，9 项既定忽略。vendored imap-proto 40 项、`cargo fmt --check` 与 `git diff --check` 通过。
- **真实场景验收**。本轮未验证。下一步需验证真实 Exchange 多页、跨设备已读、密送投递及收件人看不到密送名单。另需单独跟进在线阅读与空间估算回落 POP3、自动收取范围仅 INBOX 的既有问题。
- **云端构建**。未验证。
- **正式发布**。未验证。

## 账号设置 UX 跟进：用户名默认本地部分 + EWS URL 自动发现（2026-12-23）

**范围裁定**：autodiscover 自动发现是原批准方案 [EWS_EXCHANGE_PLAN](../../plans/EWS_EXCHANGE_PLAN.md) §2 的明确非目标，本轮按用户要求作为后续跟进加入；批准方案的非目标行不改写，以本节记录该跟进决定。分支 `feat/ews-autodiscover-ux`（自 origin/main）。

### 设计

- **用户名自动填充**：`account-dialog.tsx` 邮箱 onChange 对 EWS 账户（`protocol === "ews"`）默认填 @ 前的本地部分（与 iCloud 同规则），其余服务商仍填完整邮箱。依据：实机验证 NTLM 域账号的 @ 前本地部分可登录、完整邮箱形态被拒。EWS 用户名输入框下新增双语提示（`account.editor.ewsUsernameHint`）：通常为邮箱 @ 前的部分；域环境也可填 `DOMAIN\用户名`。
- **Autodiscover 协议（Outlook 风格 POX）**：`ews.rs` 新增 `autodiscover_request_soap(email)`（标准 requestschema/2006 请求，邮箱经 `esc()` 转义）与 `parse_autodiscover(xml)`（复用 `scan()` local-name 匹配）：提取 Protocol 下 EwsUrl（首选 Type=EXCH/EWS 的 Protocol，其次按出现顺序），Action=redirectUrl 的 RedirectUrl 供一跳跟随；Response/Error（ErrorCode/Message 属性或子元素形态）→ Err 携带服务器错误文本；非 https EwsUrl 拒绝；两者皆无 → Err。
- **网络核心**：`network.rs` `ews_autodiscover_with_transport(email, user, password, t)`：域名取邮箱最后一个 @ 之后（校验非空、无空白/控制字符/斜杠，本地部分非空且不含 @），请求 `https://autodiscover.{domain}/autodiscover/autodiscover.xml`，NTLM 与其余 EWS 入口同经 `call_with`；无 EwsUrl 且有 RedirectUrl 时仅跟随一跳（https only），第二次重定向不再跟随；传输类失败附「可手动填写 EWS URL」提示。生产入口 `ews_autodiscover` 经 `ews_transport()`（全局代理、不跟随 HTTP 重定向、60 秒超时）。
- **命令与前端**：`lib.rs` 新增 `#[tauri::command] ews_autodiscover(email, username, password)`（spawn_blocking，密码去换行后仅入 NTLM 传输，不落日志/存储），注册 invoke_handler。`api.ts` 新增 `ewsAutodiscover` 包装并列入 publicPreview 拒绝清单；EWS URL 输入框旁新增 shadcn Button（outline/sm，`account.editor.ewsUrlAutodetect`「自动获取 / Auto-detect」），邮箱/用户名/密码任一为空或正在获取时禁用；成功填入 `ewsUrl` 并清除错误，失败经既有 `form-error` 展示。获取中 busy（`detecting`）与连接 busy 分离，期间禁用表单与提交。
- **手动填写仍是兜底**：自动发现失败不阻断手动输入 URL 连接。

### 测试（全部合成注入传输，不触真实服务器）

- `ews.rs` 6 项：请求转义与 schema；EXCH 优先解析；redirect-only；Error 属性/子元素两形态；非 https EwsUrl 拒绝；空响应报错。夹具 `tests/fixtures/ews_autodiscover_{settings,redirect,error}.xml`。
- `network.rs` 6 项（`ews_fake_transport` 缝）：直取 EwsUrl；请求 URL 为 autodiscover.{domain}（两腿闭包断言）；一跳跟随；第二跳不跟随（恰好 2 次请求）；非 https 重定向拒绝；7 种无效邮箱在发起任何请求前被拒。
- 前端 `account-dialog.test.tsx` 新增 5 项：EWS 用户名填本地部分并显示提示；非 EWS 服务商仍填完整邮箱；自动获取成功填 URL 并清除 URL 错误；失败展示错误且保留已填 URL；邮箱/用户名/密码不全时按钮禁用。既有「trimmed EWS URL 连接」用例的 username 断言随行为更新为本地部分。

### 五阶段

- **代码完成**。见上；Rust 全量与前端专项结果记入 [开发进度](../../DEVELOPMENT_STATUS.md) 当日检查点。
- **自动测试通过**。`cargo test` 全量、`cargo fmt --check`、`pnpm check:i18n`（2,328 条双语键）、`pnpm check:ui`、`pnpm format:check`、EWS 相关前端文件直跑与 `git diff --check` 通过（逐项数字见开发进度检查点）。
- **真实场景验收＝未验证**。未在真实 Exchange 上执行 Autodiscover（需内网 autodiscover 主机可达与用户授权）；用户名本地部分可登录沿用 2026-12-22 实机结论。
- **云端构建＝未验证**。
- **正式发布＝未验证**。
