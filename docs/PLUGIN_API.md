# 雁信外置插件规范

插件由独立仓库发布，支持包含「插件」工作区的雁信桌面构建。ZIP 根目录放置 UTF-8 编码的 `plugin.json`。可附同层 `LICENSE`。API v2 的网页标签提供者还需放入 `module.wasm`。GitHub Release 的资产名为 `anser-plugin.zip`。

## 插件清单

```json
{
  "schemaVersion": 1,
  "apiVersion": 1,
  "id": "io.github.example.mail-guide",
  "name": { "en": "Mail Guide", "zh-CN": "邮箱使用指南" },
  "description": {
    "en": "Quick reference for the mail workspace.",
    "zh-CN": "在雁信内查看邮件工作区速查。"
  },
  "version": "1.0.0",
  "minAppVersion": "0.1.54",
  "permissions": [],
  "contributes": {
    "kind": "settingsPanel",
    "content": {
      "en": "Archive messages you may need later.",
      "zh-CN": "将需要以后查阅的邮件保存在本地存档。"
    }
  }
}
```

- `id` 使用至少三段的小写反向域名标识，合计至多 96 字节，每段以字母起始，允许字母、数字和段内连字符。
- `version` 和 `minAppVersion` 采用稳定 SemVer，GitHub Release 标签使用 `v<version>`。早于插件功能的历史构建即使使用相同应用版本号，也没有相应 API。
- 本地化字典必须有 `en`，可选 `zh-CN`。名称和描述的上限分别为 120 和 1,024 字节。API v1 的 `settingsPanel` 权限为空，显示上限 8,192 字节的纯文本。
- ZIP 上限 5 MiB。清单及许可证分别上限 64 KiB，Wasm 模块上限 3 MiB。宿主直接读取包内固定文件，登记时保存校验过的版本和包摘要。

## 网页标签提供者 · API v2

`contributes.kind` 取 `webTagProvider`，权限必须声明 `web.session.request` 和 `mail.tags.project`。配置写在 `contributes.configuration`。完整可编译示例见 [网易邮箱标签源码](https://github.com/ansermail/anser-plugin-netease-tags/tree/v2.0.0)。

| 字段                                    | 用途                                                                                                                 |
| --------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `accountTypes`                          | 账号配置列表。每项含宿主 `provider`、`loginUrl`、可选的按邮箱域名匹配的 `emailLogins` 和 `loginPresentation`         |
| `domains`                               | 安装确认展示的 HTTPS 登录域名范围，包含所列域名及其子域名                                                            |
| `sessionQueryKey`、`sessionCookieNames` | 宿主识别网页登录完成并绑定会话的参数名与 Cookie 名                                                                   |
| `requests`                              | 授权的请求规则。每条声明 `method`、相对 `path` 和至少一个固定 `query` 键值。需要使用 GET 和 JSON POST 的接口分别声明 |

宿主为用户所选账号打开独立网页登录窗口，获取的站点会话保存在现有加密凭据库。窗口顶部为雁信品牌与账号说明，下方承载服务商官方登录页。账号类型可声明 `loginPresentation`，用页面、布局、卡片和扫码选择器描述如何收紧官方登录页。宿主按这些选择器隐藏宣传与导航、居中认证卡片，并在扫码面板尚未显示时点击官方扫码入口。选择器只用于查找并设置承载布局，宿主不读取或改写账号、密码、验证码等表单值，也不会替用户提交表单。认证控件、二维码和条款仍来自服务商页面，雁信壳层不接收密码。认证完成后窗口自动关闭。插件通过宿主请求同一已授权会话来源，宿主附加会话，插件本身无需接收 Cookie 或会话令牌。请求不会跟随重定向。插件输出标签及邮件标识证据，宿主在选定账号的本地索引内匹配并保存派生状态。

`loginPresentation` 的可选字段：

| 字段             | 用途                                                                                                                     |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `reset`          | 清除外层页面宽度、背景或阴影的选择器列表                                                                                 |
| `hide`           | 隐藏宣传、导航、页脚等非认证区域的选择器列表                                                                             |
| `layout`         | 设置为居中纵向容器的选择器列表                                                                                           |
| `card`           | 服务商官方认证卡片的容器选择器，必需                                                                                     |
| `hideWhenQrOpen` | 扫码面板显示时隐藏、返回密码登录后恢复的选择器列表                                                                       |
| `cardContent`    | 卡片内部需要铺满容器的选择器                                                                                             |
| `cardMinHeight`  | 卡片最小高度，范围 120–640 像素，用于承载绝对定位的官方扫码浮层                                                          |
| `qr`             | 可选扫码信息。`trigger` 是官方扫码入口，`panel` 是扫码面板，`close` 是返回密码登录的官方控件，`overlay` 表示面板铺满卡片 |

选择器上限 200 字节，只允许常见 CSS 选择器字符。清单校验拒绝空值、控制字符和样式语句注入字符，运行时也无法通过该能力访问表单值。

同步结果分为三层。`plugin_tag_catalog` 保存插件返回并通过校验的全部标签。`plugin_tag_links` 只为已经匹配到当前账号本地邮件的标签保存关联。侧栏「插件标签」、本地标签投影和标签筛选都以关联为准，所以没有本地邮件的标签不会出现在这些位置，也不会创建本地邮件标签。插件详情的账号卡片读取完整目录，显示全部标签及每个标签匹配到的本地邮件数。零匹配标签使用弱化样式保留在卡片中，并显示说明文字。这样用户仍能确认远端确实存在该标签，但它不会占用侧栏空间。

模块目标为 `wasm32-unknown-unknown`。通过 Wasmi 在无 WASI 的实例内运行，宿主禁止启动函数，限制实例内存、计算量、请求数、单个请求大小及动作时限。

- 导出 `memory`、`alloc(u32 len) -> u32` 和 `run(u32 ptr, u32 len) -> u64`。输入是 JSON `{ "action": "syncTags", "sessionPath": "/mail/" }`，其中路径只使用清单内的静态请求前缀。返回值高 32 位为结果地址，低 32 位为结果长度。每次操作使用新实例。
- 可导入 `anser.request(ptr, len) -> i32`、`anser.read_response(ptr, len) -> i32`。请求 JSON 由 `path`、`method`、`query` 和可选 `json` 构成。第一次调用返回待拷贝的字节数，第二次把响应 `{ status, contentType, body }` 写入指定缓冲区。失败返回负数。
- 结果使用 `{ "ok": { "tags": [...], "messages": [...], "truncated": false } }` 或 `{ "error": "..." }`。服务商明确拒绝当前授权时返回 `{ "error": "sessionRequired" }`，宿主提示重新连接并保留上次已同步的标签。标签字段包括 `name`、`remoteId`、`color`、`groupName`、`groupPosition`、`isSystem`、`isHidden`、`position`。邮件字段包括 `messageId`、`subject`、`sender`、`date`、可空 `size` 和 `tagIds`。UI 的错误提示由宿主翻译。

## 发布

1. 在开发版通过「插件 → 添加插件 → 从本地 ZIP 安装」试装，并在虚构资料库验证。
2. 在 GitHub 公开仓库的正式 Release 上传稳定版本 ZIP。设置 `anser-plugin` Topic，即可随 GitHub 索引进入雁信社区。
3. 更新时提升版本号。雁信核对同一 GitHub 仓库与所有者的数字 ID、Release 资产及 SHA-256，并在提交安装前显示实际版本、来源和权限。更新保留启停状态。已有兼容版本可用于回退。

开发者可用 `ANSER_PREVIEW_PLUGIN_MANIFEST=/absolute/path/to/plugin.json pnpm desktop` 在已安装并启用的插件上预览网页登录布局。雁信校验候选清单，并在插件 ID、账号类型和实际登录地址一致时使用候选的 `loginPresentation`。安装登记、网络权限、会话和 Wasm 模块仍使用已安装版本。此参数仅在开发构建中有效。

## 后续登录能力

自建登录页面和二维码登录需要服务商支持稳定的授权接口。通用宿主不会直接采集账号密码，也不会代插件实现某家邮箱的非公开登录流程，也不会从官方页面截取二维码协议或登录请求。后续 API 可增加由插件声明的登录能力，包括二维码申请、轮询状态和一次性会话交付，端点与协议仍由对应插件维护。宿主只负责受限网络调用、超时、取消、凭据加密保存和会话失效。接入前需要逐个服务商核对授权方式、自动化和反滥用规则。
