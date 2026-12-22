# Exchange EWS 账户支持工作点（2026-12-18）

- **分支与提交**：`feat/ews-exchange`，BASE `56545c9`（设计文档提交），代码 HEAD `c68950d`。设计文档 [EWS_EXCHANGE_PLAN](../../plans/EWS_EXCHANGE_PLAN.md)（已提交）；执行 plan 与 SDD 台账为本地工作产物，不入 PR。
- **范围**：8 任务计划——1 NTLMv2 客户端、2 EWS SOAP 客户端、3 账号模型/校验/表单、4 存储/同步/文件夹/已读回写、5 发信/定时/连接测试、6 文档与全量门禁、7 用户授权实机验收、8 PR。Tasks 1–6 已完成，Tasks 7–8 未执行。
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

1. **手写 NTLMv2 而非 sspi crate**：sspi 0.24 依赖树含智能卡/Kerberos DNS/ASN.1 全栈，对仅需 NTLM 的邮件客户端过重；只新增 RustCrypto 的 `md4`/`md-5`/`hmac`。正确性双保险：MS-NLMP 官方向量单测 + 对服务器实际接受的 NTLMv2 向量逐字节校准（校准证明该服务器接受的 NTOWFv2 key 域为空串）。生产 Type3 域字段取 Type2 挑战的 NbDomainName（key 与域字段自洽）；带域形态的实网接受性留 Task 7 实证，若被拒改域字段为空即可。校准向量与抓包含密码派生材料，只存本机临时目录，严禁入 Git。
2. **可注入传输**：EWS 客户端持有 `Fn` 传输闭包（生产 = reqwest blocking + native-tls 系统信任库；测试 = 固定 SOAP 响应脚本），沿用 `send_with` 注入风格。SOAP POST 不跟随重定向（3xx 视为配置错误）；全局代理覆盖 EWS，代理密码从凭据库取；TLS 始终校验主机名与系统信任链，无跳过选项。
3. **存储**：`ews_items(account_id, folder, item_id, change_key, mail_id, active)` 与 `ews_sync_state(account_id, folder, state)`，`CREATE TABLE IF NOT EXISTS` 幂等建表，无破坏性迁移。`sources.remote_id` 存 `ews:{ItemId}`（不含 ChangeKey，避免标志更新破坏去重）；ChangeKey 只存 `ews_items`。IMAP 标志回写/移动/APPEND 队列按既有协议守卫自动跳过，不伪造 UID/UIDVALIDITY。
4. **删除即墓碑**：SyncFolderItems Delete 事件置 `sources.active=0` 并走既有 reconcile/留存收敛；不做任何服务器侧删除，`server_retention_days` 对 ews 不生效。
5. **已读回写**：`UpdateItem IsRead`（ItemId + 当前 ChangeKey）；ChangeKey 冲突时重取 GetItem 刷新一次再试，仍失败记 folder_health，不静默丢。星标保持本地（与 POP3 现状一致）。
6. **发信成功须正面证据**：CreateItem `MessageDisposition="SendAndSaveCopy"`，成功判据为 `ResponseClass="Success"` 或 NoError；HTTP 200 但无 SOAP 成功证据（如 HTML 门户/登录页）→ uncertain，不标 sent 不删草稿；POST 送达后读响应体失败同属传输类 → uncertain。failed/uncertain 一律不自动重发（「接受 ≠ 送达」红线零改动）。不做本地 outbox-UUID 的 Sent ingest，已发送视图由 Sent 文件夹同步带回服务器副本。
7. **PGP 保护路径**：ews 账户的 PGP 签名/加密即时发送与定时/队列同路走 `build_prepared_raw`，投递受保护原件；保护失败 → failed，绝不明文发出；PGP 直连 SMTP 捷径排除 ews。
8. **失败分类与目录隔离**：瞬时传输失败不得隔离目录（仓库不变量「传输失败 alone 不判来源无效」；隔离会隐藏 online-only 邮件并阻断已读 enqueue）；ErrorServerBusy 是 Exchange 限流瞬时态——回写 → Retry、同步 → 只 log+Err 不隔离；仅 SOAP Fault/认证/URL 类故障隔离。分类靠错误串特征（`account.editor.ews*` key 前缀、401 认证文案、「EWS 请求失败/响应读取失败」传输前缀）。
9. **能力边界**：无推送（按补查间隔轮询）、无日历/联系人、schema 固定 Exchange2010、NTLM only、URL 主机名须在证书 SAN 内、无服务器侧移动/复制/服务器规则动作（本地规则仍生效）。

## 验证证据（2026-12-18，本机 macOS arm64）

- **Rust 全量**：`pnpm test:rust` 600 passed / 0 failed / 9 ignored，另有 1 项集成测试通过。各任务评审轮计数：Task 2 修复轮 ntlm 8+1ign、Task 4 修复轮 589 passed、Task 5 修复轮 600 passed。
- **校准**：NTLMv2 对服务器接受向量逐字节匹配（PASS）；向量文件不入仓库。
- **全量门禁**（Task 6，逐项）：
  - `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`：通过。
  - `pnpm test:rust`：600 passed / 9 ignored（+1 集成）。
  - `cargo test --manifest-path src-tauri/vendor/imap-proto/Cargo.toml`：40 passed。
  - `pnpm check:ui`：通过。
  - `pnpm check:i18n`：通过（2,322 条双语键，键与插值一致）。
  - `pnpm format:check`：通过。
  - `pnpm test:changed`：纯文档改动无用例入选（`--passWithNoTests` 通过）；另行直跑 EWS 相关前端文件（见下）。
  - `pnpm build`（含 check:ui / check:i18n / tsc -b / vite build）：通过。
  - `git diff --check`：通过。
- **前端 EWS 专项直跑**：`pnpm vitest run src/components/account-dialog.test.tsx src/components/remove-account-dialog.test.tsx src/components/remote-folder-actions.test.tsx` → 3 文件 17 项全部通过（account-dialog 12、remove-account-dialog 3、remote-folder-actions 2）。本轮未出现既知的 jsdom 并行超时抖动（App.test.tsx / translation-activity.test.ts 未在直跑范围，全量 Rust 与构建均一次通过）。
- **真实场景验收、云端构建、正式发布**：未验证（见下「下一步」）。

## 已知边界与遗留 minor（评审裁定推迟，不阻塞 PR）

- DisplayName 重名文件夹 first-match（与 IMAP 同名行为一致）。
- FindFolder 返回行全部 `selectable=true`（msgfolderroot 已排除日历/联系人等非邮件目录）。
- INBOX 识别仅中英别名（德/法语等服务器需 DistinguishedFolderId 解析）。
- 后端错误串硬编码中文为存量惯例（前端 toast 原样展示），i18n 债务后续统一治理。
- 无推送/日历/联系人；星标仅本地；无服务器侧移动/复制/服务器规则。
- 冲突刷新 GetItem 下载全量 MIME 即弃（可改 IdOnly + parse_update 省带宽）；Update 无 ChangeKey 未变跳过（ingest hash 去重保正确）。
- DisplayName 含 `&…-` 形态会被 modified-UTF7 误解码（仅展示）；`content:` 远端 id 在 ews enqueue 被收但 apply 拒（建议限 `ews:` 前缀）。
- NTLM MIC 分支克隆 target_info 再插入的 AvFlags 重复/终止符边角；Type3 后非 200 一律报凭据错误，文案未带状态码；负路径（401 不重试/非 NTLM 挑战/畸形 Type2）无专测。
- `send()`/`send_scheduled()` 的 ews 路由未直测（钥匙串依赖，同 SMTP 先例）→ Task 7 实网覆盖即时 + 定时。
- 前后端 URL 校验非严格镜像；大写 scheme `HTTPS://` 被拒（从严）；URL 带端口时占位 host 含 `:port`（仅展示）。

## 下一步

1. **Task 7 授权实机验收**（用户另行明确授权的例外）：只读 spike（NTLM 登录 + FindFolder + GetItem 最新一封）与自发自收测试（收件人仅本人公司邮箱）；凭据经用户明确同意存 macOS 钥匙串、脚本 stdin 取用，不进 argv/日志/Git。实证生产 Type3 域形态与 MIC 路径；失败按裁定回改。验收结果补记本工作点与 DEVELOPMENT_STATUS。
2. **Task 8 PR**：`gh auth login` 浏览器确认（用户闸门）后 push `feat/ews-exchange`，PR 至 `ansermail/anser:main`，body 含动机/实测证据/设计链接/测试/授权验收/局限。
3. 云端构建与正式发布未验证；未验收分支不混入正式发布。
