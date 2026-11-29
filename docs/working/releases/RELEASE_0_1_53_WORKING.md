# 雁信 0.1.53 发布工作点（2026-11-29）

- **代码完成**。本版包含工作台时间提醒、当日日程与工作报告时间线、数字等宽、账号移除时可选删除本地存档、网易 IMAP `ID` 握手修复、阅读缓存设置整行布局与滚动条/发送记录/设置卡片细节调整。四处版本同步至 `0.1.53`，详见 [版本说明](../../releases/v0.1.53.md)。
- **发布流程修复**。复用门禁输出改为直接生成验证记录文件，禁止对已序列化 JSON 再调用 `toJSON`；Apple Silicon、Intel Mac 与 Windows 构建均在 Tauri 之前安装冻结锁文件依赖。专项回归同时锁定记录写入与依赖安装顺序。
- **自动测试通过**。发布验证脚本 10 项与桌面脚本全量 52 项通过，包含构建依赖顺序断言；`pnpm release:check`、完整 Prettier 与差异检查通过。发版工作流精确匹配同一 SHA 的 `Checks` 与 `Windows validation`，两者的成功结果被 [Release desktop](https://github.com/ansermail/anser/actions/runs/46255784936) 直接复用。
- **场景验收**。`/demo/` 已用虚构数据核对日程跨分钟分组、报告时间线、窄窗与等宽字体，以及保存和重开事项提醒；macOS 固定签名开发版已显示报告时间线。系统通知横幅、正式版原位升级与 Windows 实机未物理验证。
- **云端构建通过**。[Release desktop 46255784936](https://github.com/ansermail/anser/actions/runs/46255784936) 在源码 `1d573df8133ccedba1d0974964189d1c9176d4d0` 成功完成 Apple Silicon、Intel Mac、Windows x64 与草稿创建四项作业。
- **资源审计通过**。九项资源齐全，八份构建产物与 Actions 原件逐字节一致，三份 Minisign 签名有效；两份 macOS 包的签名、架构、版本与包标识有效，DMG 与更新归档解包内容一致。`latest.json` 报告 `0.1.53` 与三个平台，说明与 [正式版本说明](../../releases/v0.1.53.md) 完全一致。
- **正式发布通过**。2026-11-29 19:22:30（Asia/Shanghai，UTC 11:22:30）将 [v0.1.53 Alpha](https://github.com/ansermail/anser/releases/tag/v0.1.53) 公开为 latest（Release ID `462293356`）。两份 DMG、Windows 安装包与 `latest.json` 匿名访问均返回 HTTP 200。
- **分发通过**。[Homebrew 流水线 46256926862](https://github.com/ansermail/anser/actions/runs/46256926862) 成功并在 `80d94f6` 更新 Cask，双架构 DMG 摘要与审计值一致（Apple Silicon `0ba545dd2af5d41849b67f693b4b268b33140d253a9bf4fb92a7568d32f04d91`，Intel `50297b4b49b675e073c6c10a16f8d7fc84f985364a8f4d4fcc723568a4ff62f2`）。[Preview Pages 46257128428](https://github.com/ansermail/anser/actions/runs/46257128428) 部署成功，官网返回 HTTP 200 并提供引用 `0.1.53` 的构建资源。
- **未验证边界**。本机 `/Applications/雁信.app` 未执行原位升级，正式包更新弹窗、Windows 实机覆盖升级与系统通知横幅的实际显示均未物理验证。

## 已终止候选

- `v0.1.51` 指向 `c1b696afbd07ee012c8eaaae8f82355163d220fd`。[Release desktop 46252519696](https://github.com/ansermail/anser/actions/runs/46252519696) 在 `validations` 因验证记录被二次 JSON 编码后失败，三平台构建与草稿均未执行。
- `v0.1.52` 指向 `b018954981f62e8283c507194234b3c6f68df42e`。[Release desktop 46254153863](https://github.com/ansermail/anser/actions/runs/46254153863) 的 `check` 与 `validations` 成功，但三个构建作业均因缺少 `pnpm install` 找不到本地 `tauri`，草稿未执行。
- 两个候选均未生成任何发布资源。按仓库“已推送版本标签不移动、不改写、同版本不自动复用”的约定，使用 0.1.53 交付同一批产品改动。
