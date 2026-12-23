# 雁信 0.1.61 发布工作点（2026-12-23）

- **代码完成**。基于 `25ae43c`，包含[小屏自适应](../features/ADAPTIVE_LAYOUT_AUDIT_WORKING.md)（`d50a5b0`）、[Exchange EWS 支持](../features/EWS_EXCHANGE_WORKING.md)与后续修复。已同步四处版本及[发布说明](../../releases/v0.1.61.md)。
- **本地自动测试通过**。前端 717 项（606 + 111）、桌面脚本 57 项、Rust 库 619 项（另有 9 项既定忽略）、集成测试 1 项、IMAP 40 项通过。版本、格式、UI、双语、类型、生产构建、网页预览构建与差异检查通过。
- **场景验收**。在本次 Chrome 预览中使用虚构数据，1380、1000 和 996 像素显示三栏，995 和 708 像素显示两栏，707 和 680 像素显示单栏。680×650 下打开邮件、返回列表及恢复到 1380 像素后分栏宽度复原通过。安装版小屏、系统缩放、原位升级、Exchange 多页实网、跨设备已读及密送实际投递和地址隐藏未验证。
- **构建环境调整**。基线 `25ae43c` 的 [Windows validation](https://github.com/ansermail/anser/actions/runs/51238449061) 通过。[Checks](https://github.com/ansermail/anser/actions/runs/51238449087) 连续三次在 15 分钟内未分配到 macOS 15 ARM 运行器，均未执行测试。检查、发布和 Homebrew 改用 macOS 26 ARM 运行器，保留原测试、签名、构建目标及超时。
- **首轮云端验证**。`7166c2a` 的 [Windows validation](https://github.com/ansermail/anser/actions/runs/51245872598) 和 [Pages 构建](https://github.com/ansermail/anser/actions/runs/51245872668) 通过。[Checks](https://github.com/ansermail/anser/actions/runs/51245872630) 中邮件标签页正文切换和右键批量关闭分别用时 6485ms、7219ms，超出 5 秒。仅这两项改用 CI 15 秒、本机 5 秒，保留全部断言。标签页专项 3 项和本地全量门槛复跑通过。
- **云端构建**。未验证。
- **正式发布**。未验证。
