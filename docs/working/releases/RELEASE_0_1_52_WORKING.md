# 雁信 0.1.52 发布工作点（2026-11-29）

- **代码完成**。本版包含工作台时间提醒、当日日程与工作报告时间线、数字等宽、账号移除时可选删除本地存档、网易 IMAP `ID` 握手修复、阅读缓存设置整行布局与滚动条/发送记录/设置卡片细节调整。四处版本同步至 `0.1.52`，详见 [版本说明](../../releases/v0.1.52.md)。
- **发布流程修复**。复用门禁输出改为直接生成验证记录文件，禁止对已序列化 JSON 再调用 `toJSON`；专项回归断言锁定工作流只编码一次。首次发标暴露此问题后，没有进入三平台构建，也没有创建草稿或资源。
- **自动测试通过（局部）**。发布验证脚本 9 项与相关 Prettier 检查通过；完整提交门禁待新提交执行。
- **场景验收**。此前 `/demo/` 已用虚构数据核对日程跨分钟分组、报告时间线、窄窗与等宽字体，以及保存和重开事项提醒。系统通知横幅与正式版原位升级未验证。
- **云端构建 / 正式发布**未验证。新提交先通过同一 SHA 的 `Checks` 与 `Windows validation`，再推进标签与九项资源审计。

## 0.1.51 终止记录

- `v0.1.51` 指向 `c1b696afbd07ee012c8eaaae8f82355163d220fd`，该提交的 `Checks` 与 `Windows validation` 均成功。
- [Release desktop 46252519696](https://github.com/ansermail/anser/actions/runs/46252519696) 的 `check` 成功，`validations` 因 `VALIDATION_RECORDS` 被二次 JSON 编码后不再是数组而失败；`build-windows`、`build` 与 `draft` 均跳过。
- 未生成任何发布资源。按仓库“已推送版本标签不移动、不改写、同版本不自动复用”的约定，使用 0.1.52 交付同一批产品改动。
- **终止**。[Release desktop 46254153863](https://github.com/ansermail/anser/actions/runs/46254153863) 的 `check` 与 `validations` 成功，但三个构建作业均因缺少 `pnpm install` 找不到本地 `tauri`，草稿未执行且未生成资源。按同一约定改用 0.1.53，见 [新发布工作点](RELEASE_0_1_53_WORKING.md)。
