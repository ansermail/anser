# 网易邮箱 IMAP 连接与标签核查（2026-11-29）

## 用户反馈与范围

- 用户自注册网易邮箱，网页已开启 POP3/SMTP/IMAP，并给两封邮件添加 `gpt` 标签。
- 原 IMAP 连接后台任务 panic：`imap 2.4.1 client.rs:1369` 标签断言，实际收到 `a2`，客户端期待 `a3`。
- 只读核查现有账号与服务器响应；不发送邮件，不修改真实邮件标记、文件夹或原件，不输出授权码与邮件正文。

## 根因与修复

1. **错误配置会先造成假象**：失败日志中 `imap.163.com:993` 被配成 STARTTLS，SMTP `465` 也被配成 STARTTLS，代理读取超时。前端现在联动标准端口与加密模式，后端也拒绝错误组合；自定义端口保持用户选择。POP3 使用 `995/TLS` 或 `110/STARTTLS`，不再误配为 STARTTLS。
2. **IMAP 依赖 panic**：本地修补 `imap 2.4.1`，非预期 tagged completion 返回 `ParseError::Unexpected`，应用丢弃连接并显示中文错误，不再继续发送命令。
3. **网易安全登录握手**：网易 capability 声明 `ID`，登录后必须完成 RFC 8471 `ID`。原代码忽略了结果；随后 `EXAMINE`/`SELECT` 均返回 `Unsafe Login`。
4. **ID 响应未实现**：实测网易返回 `* ID ("name" "Coremail Imap" "vendor" "Mailtech" "TransID" ...)`，原 `imap-proto` 不识别该响应，整条连接失步。现补充 `MailboxDatum::Id` 与 RFC 8471 解析，保留 literal/tagged completion 严格校验；网易登录后仅在服务器声明 `ID` 时发送识别命令，失败即停止。

## 真实只读核查结果

- 修复后：IMAP 登录、`ID`、CAPABILITY、7 个目录发现、`EXAMINE INBOX`、16 个 UID 的 SEARCH、UID/FLAGS 均成功；`Unsafe Login` 消失。
- 开发版后台日志确认 `全部文件夹收取本轮结束，新增 16 封邮件`，随后轮次新增 0；未发送邮件或执行 STORE/MOVE/DELETE。
- 七个目录为收件箱、草稿箱、已发送、已删除、垃圾邮件、广告邮件、病毒文件夹；没有网页 `gpt` 标签对应目录。
- 该账号 capability 不含 Gmail `X-GM-LABELS`；主动 FETCH 返回 `BAD Parse command error`。16 封邮件的 UID/FLAGS 可读，但当前应用只同步 `\\Seen`/`\\Flagged`，不导入自定义关键字或网页标签。
- 因无法把网页两封标签邮件与 IMAP UID 安全对应，且不允许修改真实邮件做写入试验，本轮不声称已完成网易网页标签同步验收。

## 标签能力边界

| 服务商                  | 当前可用能力                                                   | 边界                                                              |
| ----------------------- | -------------------------------------------------------------- | ----------------------------------------------------------------- |
| Gmail                   | IMAP LIST 动态发现系统目录和用户标签；同一邮件可出现在多个标签 | 尚未实现 `X-GM-LABELS` 标签写入；网页隐藏标签不保证出现           |
| QQ 邮箱                 | 标准 FLAGS 已读/星标同步                                       | 自定义 `$Label`/keyword 标签导入与写回尚未实现                    |
| 腾讯企业邮箱            | 服务器目录、已读/星标                                          | 网页分类/标签不按当前本地标签同步                                 |
| 网易个人邮箱            | 服务器目录、已读/星标                                          | 实测无 `X-GM-LABELS`，网页标签未暴露为目录；自定义 keyword 未实现 |
| 网易企业邮箱            | 服务器目录、已读/星标                                          | 使用同一 Coremail ID 兼容修复；真实企业账号标签未验收             |
| Outlook / Microsoft 365 | IMAP 目录、已读/星标                                           | Outlook 分类颜色与主类别列表不通过标准 IMAP 同步                  |
| 自定义 IMAP             | 目录、已读/星标；协议支持时可读自定义 flag                     | 不自动把任意自定义 flag 当作用户标签，避免污染本地标签            |
| POP3                    | 收件、本地整理、SMTP 发信                                      | 无服务器目录/标签/已读星标同步/IDLE；服务器已发送副本能力受限     |

## 验证与未验证

- `imap-proto` ID 响应测试、网易 ID 后续 EXAMINE 合成回归、错位回执不 panic 回归、账号模型端口测试通过。
- `network::tests` 54 项、账号模型 2 项、前端账号相关 15 项、UI/i18n/format/cargo fmt/diff 检查通过。
- `pnpm desktop` 原生开发版启动，固定签名 `dev.maildesk.desktop`，真实网易 IMAP 收取通过。
- 网页预览 `/demo/` 仅用于隔离界面检查，不能替代原生邮箱验收；用户明确要求使用 `pnpm desktop`。
- 网易企业邮箱真实账号、Gmail/QQ 自定义标签导入写回、其他客户端修改标签与 Windows/Intel 实机未验证；云端构建与正式发布已随 0.1.53 通过，证据见 [发布工作点](../releases/RELEASE_0_1_53_WORKING.md)。
