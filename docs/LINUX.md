# Linux 客户端

Linux 预览支持 amd64 和 arm64。两种架构均使用相同的 React 界面、Rust 邮件协议和 SQLite 存档。每个架构提供 `.AppImage`、`.deb` 和 `.tar.gz` 三种格式，其中 `.AppImage` 支持应用内自动更新。正式发布及统信 UOS 的兼容性以各自的验收记录为准。

## 安装与运行

- `.AppImage` 是单文件可执行包。下载后为文件增加执行权限并直接运行，例如 `chmod +x Anser_0.1.55_amd64.AppImage && ./Anser_0.1.55_amd64.AppImage`。它仍依赖系统的 WebKitGTK 4.1、GTK 3、Secret Service 等运行库，并在系统未启用 FUSE 时需要以 `--appimage-extract-and-run` 方式启动。
- 在 Debian 系发行版上，用系统包管理器安装当前架构的 `.deb`，例如 `sudo apt install ./Anser_0.1.55_amd64.deb`。完成后从应用菜单打开 Anser。
- 使用 `.tar.gz` 时，先安装系统的 WebKitGTK 4.1、GTK 3、Ayatana AppIndicator、D-Bus、OpenSSL 3 和 Secret Service 密钥环，再解压并运行目录中的 `./anser`。解压目录保留完整的 `usr/`，这样程序可以找到许可和其他资源。
- 三种包使用同一份 XDG 用户数据和系统的 Secret Service 密钥环。应在正常的图形会话中运行，并解锁系统登录密钥环。邮箱凭据仍保存在应用的加密凭据库里。
- `.AppImage` 在「关于雁信」中检查、下载并原位更新，更新清单与其他平台共用 `latest.json`。`.deb` 与 `.tar.gz` 保持手动更新，在「关于雁信」中打开 GitHub Releases 按首次安装方式替换。

## 系统密码与邮箱密码

首次保存账号或应用凭据时，GNOME 可能弹出「Authentication required」窗口。这里要求输入的是创建系统登录密钥环时使用的密码，也就是当前 Linux 用户的系统密码。邮箱密码只填写在雁信的邮箱账号表单中，不需要重复输入到系统密钥环窗口。

如果系统密钥环来自旧环境、已经损坏或与当前登录密码不一致，可在 Seahorse（密码和密钥）中重置或重新创建登录密钥环。仅用于一次性测试、且其中没有其他系统密钥时，也可以先备份 `~/.local/share/keyrings/` 再移除旧密钥环，然后注销并重新登录。办公电脑应先确认密钥环中没有其他软件保存的密码，不能直接删除。

当前 `.deb` 声明以下运行依赖：

```text
gnome-keyring, libdbus-1-3, libssl3 | libssl3t64,
libayatana-appindicator3-1, libwebkit2gtk-4.1-0, libgtk-3-0
```

## 原生构建

在对应架构的 Ubuntu Linux 上准备 Rust 1.91.1、Node.js 22 和 pnpm 10.28.0。Ubuntu 22.04 或 24.04 的系统依赖可用以下命令安装：

```sh
sudo apt install build-essential pkg-config curl file libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev libssl-dev libdbus-1-dev
pnpm install --frozen-lockfile
pnpm desktop:build:linux
```

如需在带凭据的构建环境验证桌面 OAuth，沿用现有仓库外的 OAuth 配置。未设置更新签名私钥时，本地构建只生成不含更新清单的 `.AppImage`、`.deb` 和 `.tar.gz`；正式构建必须提供 `TAURI_SIGNING_PRIVATE_KEY`，并同时产出 `.AppImage.sig`。三个包输出到 `src-tauri/target/linux-artifacts/`。构建基线决定最低可运行的 glibc 版本。

## 云端发布流水线

`Release desktop` 在版本标签构建阶段并行执行 Linux 双架构任务。`amd64` 与 `arm64` 均使用 Ubuntu 22.04 runner，以统一降低构建产物的 glibc 基线；任务安装 WebKitGTK 4.1、Ayatana AppIndicator、D-Bus、OpenSSL 和 Tauri 构建依赖后运行 `pnpm desktop:build:linux`。

每个架构上传 `.AppImage`、`.AppImage.sig`、`.deb` 与 `.tar.gz` 四个资源，统一交给 `draft` 作业和 macOS、Windows 资源一起生成草稿 Release。发布资源校验要求以下八份 Linux 包完整存在：

```text
Anser_<version>_amd64.AppImage
Anser_<version>_amd64.AppImage.sig
Anser_<version>_amd64.deb
anser-<version>-linux-amd64.tar.gz
Anser_<version>_arm64.AppImage
Anser_<version>_arm64.AppImage.sig
Anser_<version>_arm64.deb
anser-<version>-linux-arm64.tar.gz
```

`latest.json` 新增 `linux-x86_64-appimage` 与 `linux-aarch64-appimage` 两个平台签名项。`.deb` 与 `.tar.gz` 不进入更新清单。Linux 云端双架构构建尚未首次运行，runner、依赖、AppImage 签名、产物和真实草稿发布结果仍需在下一版本标签构建时验收。

## 本地验收记录

2026 年 12 月 4 日，`0.1.55` 的两套包分别在以下原生环境构建：

| 架构 | 构建与检查环境 | 产物 |
| --- | --- | --- |
| `amd64` | Ubuntu 22.04、OrbStack | `Anser_0.1.55_amd64.deb`、`anser-0.1.55-linux-amd64.tar.gz` |
| `arm64` | Ubuntu 24.04.3、Parallels | `Anser_0.1.55_arm64.deb`、`anser-0.1.55-linux-arm64.tar.gz` |

同日 `0.1.55` 的 amd64 AppImage 在 Ubuntu 22.04、OrbStack 构建为 `Anser_0.1.55_amd64.AppImage`，SHA-256 `55e1c349b8c1270f0ca27c9c5ddf7a8de229953af05e4b8c2a319d92b2aaa259`。文件为 x86-64 ELF，自解包后的 `usr/bin/anser` 无缺失动态库，在 Xvfb 下运行 15 秒未崩溃，构建日志确认已打上 `appimage` 包类型。ARM64 AppImage 未在本地完成，Parallels 虚拟机访问 GitHub 打包工具时下载停滞，留待云端构建或后续原生构建验收。

ARM64 `.deb` 已通过 `sudo apt install ./Anser_0.1.55_arm64.deb` 安装，并确认主界面、中文文案、品牌样式和 Ubuntu 顶栏托盘图标正常显示。ARM64 `.tar.gz` 已解压，并由包内 `./anser` 启动器打开图形进程，进程实际运行 `usr/bin/anser`。两种格式的 Secret Service 凭据库读写已验证。

标题栏与品牌区定稿后，ARM64 原生预览再次目视核对无独立标题行的拖拽区、右侧三个圆形窗口按钮、12px 外框圆角、品牌图标与两行文字等高、主题按钮与窗口按钮组间距及启动焦点。ARM64 `.deb` 重新安装后运行 `/usr/bin/anser`，SHA-256 `7847de7a587ca7dd323dd6d68927accf9467acb660314f8a61249f938db760f7` 与包内主二进制一致。两架构从同一份最终 CSS 重新打包，编译后 CSS 的 SHA-256 相同（`d96c151234e78cb9ffa54fd1f4aca49c5395f3233a5f2932bb8fbeb821a74215`），amd64 主二进制为 `76a06fb8c51cbf94bdc2fa9a19db399ae271bcabdc17b6e6d4702e9f773e2492`。

四个包均完成以下本地检查：

- `.deb` 与 `.tar.gz` 的架构、版本和主二进制一致。
- `.tar.gz` 根目录启动器可执行，能够找到包内 `usr/` 资源。
- `ldd` 无缺失动态库。
- `.deb` 的控制字段和依赖字段正确。
- SHA-256 已重新计算并与构建产物核对。

amd64 构建环境没有桌面会话，因此 amd64 包只完成结构和依赖检查。Linux 真实 IMAP 收发尚未验收。统信 UOS 也尚未实机验证，尤其需要确认目标版本的 glibc、WebKitGTK 4.1 和系统依赖。当前 amd64 包最高要求 `GLIBC_2.34`，ARM64 包最高要求 `GLIBC_2.39`，不能仅凭 Ubuntu 构建成功推定旧版 UOS 可以直接安装运行。
