# 邮件列表退订工作点（2026-12-23）

- **分支与基线**：`feat/unsubscribe`，BASE `a568f9f`（origin/main，0.1.61 发布记录提交）；收尾合并 main `837f29e`（#8 send_draft、#9 Exchange 图标），冲突解决后计数以代码为准。独立 worktree 开发，不触碰父检出的进行中 EWS autodiscover 工作。
- **范围**：RFC 2369 `List-Unsubscribe` / RFC 8058 `List-Unsubscribe-Post` 邮件列表退订——阅读栏「退订」按钮（一键确认 / 手动外链 / mailto 草稿预填）与 MCP 工具 `unsubscribe_mail`。
- **红线**：存档 MIME 原件不可变（只读派生，无 schema 迁移）；仅 https、拒绝 userinfo；不跟随重定向；不带认证头/Cookie；系统 TLS 信任链不变；UI 先确认再外发；MCP destructiveHint；日志只记主机名与状态；mailto 绝不自动发信；不触碰真实邮件服务器、不发真实邮件（全部合成注入传输测试）。

## 关键设计决策

1. **新模块 `src-tauri/src/unsubscribe.rs`，按需解析原件**：`get_unsubscribe_info` / `unsubscribe_mail` 经 `store.mail(id)` → `archive::read_raw(root, mail.hash)` 读原始 MIME，用 mailparse 提取两个头。不新增索引列、不重写存档。解析失败或无头返回空信息（UI 隐藏按钮）。
2. **提取规则**：`List-Unsubscribe` 按逗号拆分、去尖括号；保留首个合法 https 与首个 mailto。https 校验用 `url::Url`：scheme 必须 https、拒绝 username/password（userinfo）、host 必须存在；整条拒绝空白/控制字符。mailto 取 `?` 前地址（去掉 subject 等头字段），仅用于草稿预填。`List-Unsubscribe-Post` 大小写不敏感包含 `List-Unsubscribe=One-Click` → `one_click=true`。
3. **执行缝在 `network.rs`，沿用 `ews_fake_transport` 模式**：`UnsubscribeTransport = Fn(url, content_type, body) -> Result<u16, String>`——签名上就没有 auth 参数，结构上杜绝凭据。`unsubscribe_with`：one_click 且有 https → POST 固定正文 `List-Unsubscribe=One-Click`（`application/x-www-form-urlencoded`），2xx → `{status:"unsubscribed"}`，其余状态码 → Err（含状态码），传输错误 → Err；仅 https（无 one_click）→ `{status:"manual", httpsUrl}` 零请求；仅 mailto → `{status:"mailto-only", mailto}` 零请求；两者皆无 → Err。
4. **生产客户端沿用 `ews::http_client` 形态**：reqwest blocking + native-tls 系统信任、`redirect(Policy::none())`、60 秒超时、`.no_proxy()` 后按 `crate::proxy::current()` 配置走 `crate::proxy::http_proxy`。不加 Authorization、不开 cookie store。reqwest 错误 Display 可能内嵌完整 URL（含令牌），生产传输只回错误类别（timeout / connection failed / invalid response / request failed），不回显 URL。
5. **日志只记主机名与状态**：`unsubscribe::host()` 用 `url::Url` 取 host；命令层 `log_diagnostic("INFO"/"ERROR", "unsubscribe", "host=… status=…")`。完整 URL 与 mailto 地址不落日志。
6. **MCP 工具**：`Tool::UnsubscribeMail`，name `unsubscribe_mail`，writable=true、destructive=true；annotations `readOnlyHint=false / destructiveHint=true / idempotentHint=false / openWorldHint=true`。输入仅 `mailId`。账号范围沿用 `readable_listing`  scoped 查询：未知/跨账号邮件统一 `Message is unavailable in this session.`（不泄漏存在性）。返回 `{mailId, status, httpsUrl?, mailto?, message}`；错误英文。工具计数（合并 main `837f29e` 后从代码重算）：邮件 17→18、总数 25→26、写入 11→12、单账号写入 17→18（只读 14/10 不变）。
   - **计数口径说明**：开发时基线 `a568f9f` 尚无 send_draft（24 总数），收尾时 main 已合入 #8 send_draft 与 #9 图标（`837f29e`）；合并冲突解决后按代码重算，落在 18 邮件 / 26 总数，与设计稿「17→18 / 25→26」一致。
7. **MCP 层守卫与诚实缺口**：写门（只读会话 `call` 返回 None）、未知/跨账号拒绝、无头拒绝、manual/mailto-only 零请求路径均可在 MCP 层直测（manual/mailto 分支构造上不发起请求，可安全跑真实 handler）。**一键成功路径在 MCP 层不可注入**（handler 直连生产传输），不做 mock，未验证；其请求形状由 network.rs 缝测试覆盖。另：MCP stdio 进程在代理/凭据初始化之前返回，`proxy::current()` 为初始空状态 → 一键退订直连（该请求不需要凭据）；桌面命令路径则正常走全局代理。
8. **前端**：新组件 `src/components/mail-unsubscribe.tsx` 挂在阅读栏操作区（App.tsx reader-actions，转发按钮之后）。按 mailId 拉 `get_unsubscribe_info`，无 https/mailto 或读取失败 → 不渲染。一键：shadcn AlertDialog 显示目标主机（完整 URL 经 Collapsible 展开，默认不渲染，避免令牌 incidental 展示）+ 联系发件方服务器警示；确认按钮 busy/disabled/aria-busy，成功 toast、失败弹窗内 Alert 内联。manual：Dialog 展示 URL，经 App 既有 `openMailLink`（native `open_mail_link` / web `window.open noopener`）打开，零请求。mailto-only：App 预填草稿（收件账号优先、主题固定 "Unsubscribe"，属邮件内容不翻译），用户手动发送。api.ts 新增 `getUnsubscribeInfo` / `unsubscribeMail` 包装；`unsubscribe_mail` 加入 publicPreview 阻断清单。
9. **i18n**：`reader.unsubscribe.*` 10 键双语；`reader.mcp.writeHint`、官网 `site.*.json` 计数与 `mcpToolUnsubscribe` 双语同步；mcp-guide.tsx / website.tsx 硬编码计数同步。`mcp-setup.ts` 未枚举工具数，无需改动。

## 测试（TDD：先 RED 后 GREEN）

- **解析（unsubscribe.rs，10 项）**：https+mailto+one-click；mailto-only；无头；userinfo/非 https/空白/控制字符/空 host 拒绝；多条目取首个 https+首个 mailto（ folded 续行）；one-click 大小写不敏感且可无 https；无关 Post 头不误判；mailto `?subject=` 剥离；坏 MIME 空信息；host 提取不含路径查询。
- **执行缝（network.rs，7 项）**：一键 POST 的 URL/Content-Type/正文逐字断言且仅一次调用（缝无 auth 参数）；204 亦成功；500/404 → Err 含状态码；传输 Err 透传；manual 与 mailto-only 用「被调即 panic」缝证明零请求；无头 → Err。
- **MCP（mcp/tests.rs）**：只读会话拒绝（None）；工具定义 destructive/readonly/idempotent/openWorld 四 hint；未知 mailId 与跨账号同文案拒绝；无头邮件拒绝；manual 与 mailto-only 邮件经真实 handler 返回对应 status（零请求分支）；计数断言 18/26 更新（合并 send_draft 后）。
- **前端（mail-unsubscribe.test.tsx，8 项）**：无头/读取失败不渲染；一键先确认（显示 host、默认不含令牌）后调用；失败内联且弹窗不关；busy 禁用；manual 弹窗经 onOpenLink 零请求；mailto-only 直达 compose 零请求；one-click 无 https 回落 mailto。

## 验证证据

- **Rust 全量**（合并 main `ab96412` 后）：655 项库测试通过、0 失败、9 项既定忽略；MCP stdio 集成测试 1 项通过（2026-12-23 16:54）。
- **前端**：`mail-unsubscribe.test.tsx` 8 项、`mcp-setup` 5 项、`App.test.tsx` 111 项通过；完整前端套件 730 项通过（preview-api 与 translation-activity 两项在并行负载下超时，单独复跑均通过，属已知负载抖动）。
- **静态门禁**：`cargo fmt --check`、`pnpm check:i18n`（2,338 条双语）、`pnpm check:ui`、`pnpm format:check`、`git diff --check` 全部通过。
- **TDD 轨迹**：解析/执行缝/MCP 守卫 RED（12 失败/7 通过，桩实现）→ GREEN（19 项过滤通过）；合并 send_draft 后计数断言更新为 18/26 并复跑全量。

## 真实验收（2026-12-23 17:55，用户逐封确认）

- **一键退订真实通过**：经用户明确选定并确认 QQ 邮箱中的 Coursera 促销邮件（2026-12-19「New Year sale: 50% off a year of Coursera Plus」），用生产代码路径（`unsubscribe::parse` → `network::unsubscribe_with` + 生产 reqwest 客户端）向真实端点 `05.emailinboundprocessing.com` 直连发送固定正文一键 POST，服务器返回 2xx，`status=unsubscribed`。临时验收测试跑完即删，未提交；日志仅主机名与状态。

## 未验证

- 手动 https 与 mailto-only 的真实端点未执行（零请求分支由合成测试覆盖）；未发送真实退订邮件。
- MCP 层一键成功路径不可注入，未做端到端验证（守卫路径已测）。
- MCP stdio 进程直连形态未在有代理的真实环境验证。
- 原生桌面（Tauri WebView）实机走查、Windows、云端构建、正式发布：未验证。
