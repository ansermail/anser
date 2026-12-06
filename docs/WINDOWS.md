# Windows 客户端

首阶段面向 Windows 10/11 x64，使用融合式窗口顶栏、Microsoft Edge WebView2 和每用户 NSIS 安装器。与 macOS 共用邮件协议、SQLite 索引和原始 MIME 存档。0.1.35 已正式发布，完成 Windows 11 实机与云端安装冒烟；Windows 10 实机仍未验证。

## 安装与使用

0.1.35 可从[官网](https://ansermail.github.io/anser/)或[GitHub Releases](https://github.com/ansermail/anser/releases/latest)下载 `Anser_0.1.35_x86_64-setup.exe`。官网默认选择访问电脑的 Windows/macOS，也可手动切换；手机或未知系统显示通用电脑下载提示。

安装器默认仅安装给当前用户。未安装 WebView2 Runtime 时，通过嵌入的引导程序下载运行环境，此时需要联网。当前没有 Windows Authenticode 代码签名，系统可能显示未知发布者；Tauri 更新签名与 Windows 发布者签名分别验证。

首次安装时，在「选择安装位置」输入如 `D:\Anser` 的路径，也可点击「浏览」选择其他盘符的文件夹。新版安装器中，已安装用户手动运行同版或较新的 EXE 时，默认选择「直接覆盖安装」。选「更改安装位置」可指定新目录，再开始安装。安装器此时移除旧目录里的程序，保留邮件、账号、凭据及应用数据。安装程序的目录和邮件存档目录分别设置。应用内更新继续使用原安装目录。旧 MSI 迁移和降级仍走对应的维护流程。

Windows 顶栏与应用界面融合，右上角提供最小化、最大化/还原和关闭按钮，不重复显示图标与应用名，也不额外展示 File/Edit 等默认菜单栏；新建邮件、搜索、回复和转发使用 Ctrl 快捷键。左右与顶部抽屉及其遮罩（含工作台工作记录抽屉）均从顶栏下方开始并占剩余视口高度，抽屉自身的关闭按钮不与窗口关闭按钮重叠。邮箱密码、OAuth 令牌和代理密码仍保存在本地加密凭据库，库的密钥存入当前用户的 Windows Credential Manager。

安装器注册 EML 打开方式和 `anser:` 通知激活协议，但不替用户修改受保护的默认应用选择。需要设为默认应用时，在“设置与账号 → 应用偏好”打开 Windows 默认应用设置，由用户选择；也可从资源管理器的“打开方式”选择雁信。

Windows 主窗口最小化或关闭后继续在后台运行，可通过系统托盘打开、检查邮件或退出；独立邮件窗口按系统方式最小化。Windows 可能将新图标收进右下角“显示隐藏图标”，可在系统任务栏设置中将雁信固定显示。系统通知使用持久化的不透明定位令牌；通知目标失效时不会按主题或服务器 UID 猜测邮件。真实收发、通知点击、系统打印和升级验收单独记录。

## Windows 开发

需要 Node.js 22.15+、pnpm 10（见 `packageManager`）、Rust MSVC 工具链、Visual Studio Build Tools 的“使用 C++ 的桌面开发”及 Windows SDK、WebView2 Runtime。CI 固定 Rust 1.91.1，PowerShell 脚本使用 PowerShell 7。

```powershell
pnpm install --frozen-lockfile
pnpm desktop
```

`pnpm desktop` 复用项目启动器，在 Windows 不执行 macOS 签名或应用包封装。OAuth 配置仍由仓库外配置或环境变量加载，不提交令牌或客户端配置。

```powershell
pnpm build
node scripts/windows-build.mjs
```

上述命令生成不发布更新的验证安装器，输出在 `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/`。本地构建需配置既有三项桌面 OAuth 环境变量。正式打包使用 `pnpm desktop:build` 或 Release desktop 工作流，并要求既有 Tauri 更新私钥。

## 验证与发布边界

### 平台工程约束

- **可执行子系统与菜单**：Windows 发布二进制必须使用 GUI 子系统（`PE Subsystem=2`），避免双击应用弹出终端；默认 `File / Edit / Window / Help` 原生菜单仅在 macOS 设置。
- **融合顶栏与窗口权限**：主窗口与外部邮件窗口按融合式布局共用由 shadcn `Button` 组合的最小化 / 最大化还原 / 关闭按钮，不重复展示独立原生标题栏的图标与应用名。保留拖动、边缘缩放、最大化/还原状态同步、主窗口最小化或关闭后隐藏到后台与系统托盘，以及外部邮件窗口正常关闭（不套用主窗口隐藏策略）。同步核对主/外部 capability 的 `minimize` / `toggle-maximize` / `close` 权限；标题栏操作不得触发写信或设置 `Dialog` 的外部点击关闭。
- **系统托盘与通知区域**：托盘图标可见性由 Windows 用户决定，禁止改写通知区域注册表来强制显示，优先在实际桌面通过系统界面固定；Windows 托盘保留随界面语言切换的静态提示。
- **安装器与文件关联边界**：安装器仅注册 `OpenWithProgids`、`Applications/SupportedTypes` 与 `Capabilities` 候选项，严禁写入扩展名默认值或改写受保护的 `UserChoice` 来绕过系统默认应用确认。当前 Tauri NSIS 默认关联宏会写扩展名默认值，因此 Windows 配置清空继承的 `fileAssociations` 并使用专用 hooks；更换安装器时须同时核对默认值、可选处理程序与卸载清理，不能仅检查 `UserChoice`。
- **源码换行与 CI 脚本**：仓库源文件统一使用 LF（由 `.gitattributes` 固定），避免 Windows checkout 的自动 CRLF 转换引起全项目格式检查误报；Windows CI 脚本统一使用 PowerShell 7（`pwsh`）读取 UTF-8，不依赖 Windows PowerShell 5 的本地代码页。
- **Windows CI 与托盘验收**：Windows CI 须实测 GUI 子系统、主/外部窗口无原生菜单、点击三类自定义顶栏按钮、最小化隐藏及真实托盘点击恢复。托盘验收同时兼容 UI Automation 与 MSAA：部分 Windows Server runner 仅暴露任务栏 Pane、不暴露图标子节点，不能将定位失败判为托盘未创建；须通过 MSAA 读取真实图标名称与边界后实际点击并检查主窗口恢复，不以直接调用窗口恢复代替。编译、安装包、启动冒烟与真实桌面验收分别记录。

Windows validation 执行格式、前端与脚本测试、生产构建、Rust 与 IMAP 测试，然后安装 NSIS 包。原生冒烟检查 WebView2 首屏、外部虚构 EML 正文、正文外链实际点击、通知协议注册及默认关联未被改写，并通过重定向管道验证已安装 GUI 程序的 MCP 启动、工具发现和退出。完成后卸载隔离测试应用。它不连接真实邮箱。自动触发仅覆盖 `main` 与 Pull Request，不再监听已废弃的 `codex/windows-support` 分支。

Release desktop 在推送版本标签前要求同一提交 SHA 的 Checks 与 Windows validation 全部成功，通过 `scripts/release-validation.mjs` 精确匹配工作流文件、名称、提交和最新运行结果；验证缺失、排队或失败即阻断。门禁通过后 macOS 两架构与 Windows x64 并行构建，不再重复执行前端、Rust 与 IMAP 全量回归。Windows 验证和正式发布共享按平台区分的 Rust 构建缓存；验证缓存使用独立后缀，避免两种构建互相覆盖。正式 Windows 安装包仍执行安装与原生冒烟，正式包和验证包分别记录。

Release desktop 将 macOS 两架构与 Windows x64 一并收齐后才生成草稿。新版本共九项资源：两组 Mac DMG/更新归档/签名，Windows NSIS EXE/签名，以及包含三平台的 `latest.json`。Homebrew 仍仅同步两份 Mac DMG。

Windows 11 真实窗口、草稿、系统通知横幅及外部邮件已检查；发送与打印由用户实测通过。Windows 10 实机、IDLE 新到达、绑定邮件通知冷启动及原位升级尚未验证。完整记录见 [Windows 发布工作点](working/releases/WINDOWS_RELEASE_WORKING.md)。

## 2026-10-28 实机与云端验收

- [x] 真实 Windows 11 的融合顶栏、最大化/还原、最小化隐藏；原有账号及邮件可读。
- [x] 空白写信关闭没有新增草稿；虚构草稿保存后重开仍保留主题和正文。
- [x] 测试系统通知横幅实际显示。
- [x] 外部长 EML 的收件人/抄送、60 段正文末尾及附件名称可见。
- [x] 用户确认邮件发送、打印已测且没有问题；未由代理另行发送或逐页审计打印 PDF。
- [x] 最终源码的 Windows validation：前端 463、Rust 432（2 项既有忽略）、IMAP 39、桌面脚本 37，安装与原生窗口/托盘/EML/外链/默认关联保护通过。
- [ ] Windows 10 实机、Ctrl 快捷键完整组合、全服务商兼容、凭据重启读取专项。
- [ ] IDLE 主动新到达、绑定邮件通知在运行中与冷启动的定位。
- [ ] EMLX/MSG、普通附件实际打开、系统默认应用选择及真实桌面卸载专项。
- [ ] 跨版本升级及数据保留；首次安装不作为升级证据。

用户实机安装的是 `9c3aaae` 验证包；最终源码 `bd4d062` 的 Windows validation 40650747611 全部通过，安装器 SHA-256 为 `187263d11a4bc28b78af3fa55018b2656d4bfe5d2b8f9a60f8fe8c43743fe0bc`。该验证包不等同于随后带更新签名的正式资源，正式资源审计继续见发布工作点。虚构 `WINDOWS-QA-20261028` 测试草稿未发送，保留供核对。

正式资源：`Anser_0.1.35_x86_64-setup.exe`，10172155 字节，SHA-256 `46d51eb38a29d743ae777c2634447a9931b16e85768f66856f521e7eed5eb8d4`。已核对公开匿名下载和 Tauri 更新签名；该签名不等同于 Authenticode。
