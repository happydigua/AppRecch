<div align="center">

# AppRecch

**Windows / Linux 免 Mac 直传 iOS `.ipa` 上架 App Store，一站式上架 14+ 国内外应用商店。**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](docs/downloads.md)
[![Mac: 累计用户](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](docs/privacy.md#中文摘要)
[![Windows: 累计用户](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](docs/privacy.md#中文摘要)
[![Linux: 累计用户](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](docs/privacy.md#中文摘要)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](LICENSE)

**🇨🇳 简体中文** · [🇺🇸 English](README.en.md) · [繁體中文](docs/i18n/README.zh-TW.md) · [🇯🇵 日本語](docs/i18n/README.ja.md) · [🇩🇪 Deutsch](docs/i18n/README.de.md) · [🇪🇸 Español](docs/i18n/README.es.md) · [🇫🇷 Français](docs/i18n/README.fr.md) · [🇮🇹 Italiano](docs/i18n/README.it.md) · [🇰🇷 한국어](docs/i18n/README.ko.md) · [🇧🇷 Português](docs/i18n/README.pt-BR.md) · [🇷🇺 Русский](docs/i18n/README.ru.md) · [🇹🇷 Türkçe](docs/i18n/README.tr.md) · [🇵🇱 Polski](docs/i18n/README.pl.md) · [🇨🇿 Čeština](docs/i18n/README.cs.md) · [🇸🇦 العربية](docs/i18n/README.ar.md) · [🇻🇳 Tiếng Việt](docs/i18n/README.vi.md) · [🇮🇩 Bahasa Indonesia](docs/i18n/README.id.md)

<br />

<img src="docs/assets/hero-zh-CN.jpg" alt="AppRecch — 本地优先跨应用商店发布工具" width="900" />

</div>

<br />

AppRecch 是一款**100% 本地运行、零中转服务器**的跨平台应用发布工具。为应用绑定构建目录后，即可将 `.apk`、`.aab`、`.app`（鸿蒙）、`.ipa`、`.msix` 安装包，通过统一流水线分发到 **App Store、Mac App Store、Google Play、华为（安卓 / 鸿蒙 / 海外）、荣耀、小米、OPPO、vivo、魅族、Samsung Galaxy Store、Microsoft Store、Amazon Appstore、RuStore** 等渠道。

---

## 什么时候用 AppRecch

- **准备一次多商店发布**　选好构建目录，核对包名、版本、签名和文案，再预览每家商店将收到的内容。
- **跟进审核和上架**　在看板检查各渠道的进度。Apple 审核通过后，可以确认发布待手动上架的版本，也可以按国家和地区查看应用的分发状态。
- **为多个客户代发**　将应用、账号、签名文件和发布记录分开管理，每次操作前核对当前客户。

---

## 核心亮点

- **Windows / Linux 免 Mac 直传 iOS `.ipa` 上架 App Store**：无需苹果电脑、无需 Xcode 或 Apple Transporter，直接分片上传构建到 App Store Connect，自动轮询处理状态、更新版本号并提审；同时支持在 Windows / Linux 上直接管理 Apple 证书、Bundle ID、测试设备与描述文件——特别适合 Flutter、Unity、React Native、uni-app 及云构建团队。
- **一站式上架 14+ 国内外应用商店**：一次配置覆盖华为（鸿蒙 `.app` / 安卓 / 海外）、荣耀、小米、OPPO、vivo、魅族、Samsung Galaxy Store、App Store、Mac App Store、Google Play、Microsoft Store、Amazon Appstore、RuStore，在看板查看各渠道返回的版本、审核进度和可用的驳回原因。
- **三步发版流水线 + 提交前防踩坑预检**：
  1. **自动扫包防撞审**：绑定构建目录自动识别新包，自动标出「已有在审版本」的商店并默认取消勾选，避免盲目撞审。
  2. **本地体检**：按各商店规则预检包名、版本号、签名指纹、短描述和素材规格；小米自动复用已有隐私政策链接。
  3. **预览与提交**　同一账号组按顺序提交，最多同时运行 4 个独立组。发版页可查当前客户的本机记录。中断或状态不明时，先到商店后台核对再决定是否重提。
- **商店文案、图标截图与签名资产统一管理**：一键拉取线上文案、图标与截图和本地对比同步，按各商店尺寸规范自动适配；本地统一托管 Android（`.jks` / `.keystore` / `.p12`）、鸿蒙（`.p12` / `.cer` / `.p7b`）与 Apple 证书。
- **本机凭据与加密归档**　用 [age](https://age-encryption.org) 口令加密导出，也可选择自己的 COS、OSS 或 S3 存储桶。
- **17 种界面语言**　桌面应用随附同版本 CLI，可在「AI 工具接入」中查看安装位置。MCP 让 AI 工具查询状态、预检并发布新版本，提交前需要你同意。

---

## 支持的应用商店与真实能力矩阵

下表记录 AppRecch 的实现范围。15 个发布入口中，部分只支持更新已有应用。审核状态、驳回原因与素材同步分别核对，详见[逐店复盘](docs/store-release-audit.md)。

| 应用商店 | 平台 | 状态与驳回原因 | 传包与提审 | 文案 / 素材同步 | 说明 |
| --- | --- | :---: | :---: | :---: | --- |
| **App Store** | iOS | 状态，原因需到后台查看 | 支持（`.ipa`） | 支持 | Build Uploads API 免 Transporter 直传；支持证书与描述文件管理 |
| **Mac App Store** | macOS | 状态，原因需到后台查看 | 支持（`.pkg`） | 支持 | 与 App Store 共用 API Key |
| **Google Play** | Android | 状态，原因需到后台查看 | 支持（`.apk` / `.aab`） | 支持 | Service Account JSON |
| **华为应用市场（国内）** | Android | 支持 | 支持（`.apk` / `.aab`） | 支持 | Publishing API v2 |
| **华为 鸿蒙** | HarmonyOS | 支持 | 支持（`.app`） | 支持 | 与华为安卓共用 AGC 凭据 |
| **华为应用市场（海外）** | Android | 支持 | 支持（`.apk` / `.aab`） | 支持 | 与华为共用 AGC 凭据 |
| **荣耀** | Android | 支持 | 支持（`.apk`） | 支持 | 荣耀开放平台发布接口 |
| **小米** | Android | 在架版本和更新限制 | 支持（`.apk`） | 文案、图标和截图 | 须到后台核实审核结果，版本差异不足以判断驳回 |
| **OPPO** | Android | 支持 | 支持（`.apk`） | 文案、图标和截图 | OPPO 开放平台发布接口 |
| **vivo** | Android | 状态，原因待核实 | 支持（`.apk`） | 需在后台维护素材 | vivo 开放平台发布接口 |
| **魅族应用商店** | Android | 仅状态 | 更新 64 位 `.apk` | 文案、图标和截图 | 首发需先在后台创建 |
| **Samsung Galaxy Store** | Android | 状态，原因待核实 | 支持（`.apk`） | 文案和素材 | Seller Portal API |
| **Amazon Appstore** | Android | 商店原文 | 支持（`.apk`） | 文案 | App Submission API |
| **Microsoft Store** | Windows | 支持 | 支持（`.msix` / `.msixbundle` / `.appx`） | 文案 | Store Submission API |
| **RuStore** | Android | 状态，原因需到后台查看 | 支持（`.apk`） | — | RuStore Public API |
| **腾讯应用宝** | Android | 仅查询，待核实 | — | — | 已写好适配器，待真实账号核实 |
| **ONE store / 小米海外** | Android | — | — | — | 已列入能力表，官方暂未开放公开提审接口 |

在架应用可以只更新资料，不发新版本：在「资料 → 只更新资料」选好商店、文案和图片，预览后提交审核。支持华为（鸿蒙、国内、海外）、荣耀、小米、OPPO、魅族、Google Play、Samsung，以及只改文案的 Amazon 和 Microsoft。vivo 和 RuStore 的官方接口要求带安装包，App Store 需要新版本。

---

## 安全与隐私原则

**v0.1.25** · 接入 AI 工具后，说一句「用 AppRecch 发布新版本，上传到全部商店」就能发版。AI 先列出每家商店的版本、更新说明和问题，你同意后才上传并提交审核。已接入的用户，请在「AI 工具接入」页更新命令行工具，再重启 AI 工具。新增公开的匿名用户统计：每台电脑首次使用时计一次，区分 Mac、Windows 和 Linux，人数显示在「设置 → 关于」。默认开启，计入前可在「设置 → 隐私与网络」关闭。商店新规提醒移到顶部的铃铛里，有单独的列表。侧栏和「关于」新增 GitHub 项目链接。

**v0.1.24** · 「资料」页新增「只更新资料」：不带新版本，就能修改已上架应用的文案、图标和截图，并提交商店审核。支持华为（鸿蒙、安卓、海外）、荣耀、小米、OPPO、魅族、Google Play 和三星。亚马逊和微软只能改文案。提交前先预览并确认。商店里有内容正在审核，或有未发布的新版本时，会停止提交。移除小程序管理。已保存的小程序数据仍留在本机。

**v0.1.23** · 发布看板和提审前预检新增商店新规提醒，列出与当前应用有关的 App Store 和 Google Play 新规、剩余天数、处理办法和官方说明。AppRecch 打开时，会在到期前 30、14、7、3、1 天和当天弹出系统通知，可以关闭。只提醒，不拦截发布。处理后可标记为「已处理」或「不适用」。

**v0.1.22** · 修复「备份与恢复」页导出按钮一直不可用的问题。导出备份和从备份恢复分开显示，注明只处理当前客户的数据，结果显示在按钮下方。设置页改为五个标签页：常规、通知和刷新、隐私与网络、凭据加密、关于。隐私与网络的开关拨动后立即保存。

**v0.1.20** · 「AI 工具接入」新增可复制的示例，支持预览并确认小程序配置。 微信开发版上传须按项目开启并逐次确认。可查看本机记录，跳转微信提审和发布。 可按国家或地区查看 App Store 分发状态。修复推送后台打不开的问题，点击版本号可回看更新说明。

**v0.1.19**　新增[域名与证书](docs/domains.md)，可本机检查 SSL、区分 CDN 与源站、离线查看证书及设置到期提醒。在发布看板可[手动发布已审核的 iOS 和 macOS 版本](docs/apple-release.md)，发布前须逐个确认。

支持不配置账号直接体检安装包、仅本次授权、可选本机加密和离线模式。见[隐私与网络](docs/privacy.md#中文摘要)及[逐店能力和验收记录](docs/store-release-audit.md)。
- **网络范围**　应用在本机运行。联网验证、推送测试和发布会向所选服务发送所需资料。可选云备份会把加密文件上传到你指定的存储桶。
- **匿名用户统计（自 v0.1.25）**　首次使用时，这台电脑计为一位用户，只区分 Mac、Windows 和 Linux，以后不再重复计。累计人数在「设置 → 关于」和 GitHub 首页公开显示。软件只向 GitHub 发一次请求，由 GitHub 计数，不在电脑上保存文件，也不发送设备标识、账号、应用或商店信息。默认开启，计入前可在「设置 → 隐私与网络」关闭，已计入的无法撤回。[详细说明](docs/privacy.md#中文摘要)
- **本机存储**　凭据及审核资料存放在数据目录的 `secrets.json`。开启本机凭据库加密前，此文件仍是明文。在 Unix 系统上目录使用 `0700`、文件使用 `0600`。Windows 依赖当前用户目录的访问控制。建议启用磁盘加密。
- **升级与迁移**　先安全备份原数据目录。新版首次读取应用库时迁移旧版审核资料。旧导出、旧迁移副本和其他设备上的文件需单独管理。请用新的空客户恢复，再核对凭据、证书和账号绑定。
- **AI 与 MCP**　在线查询会访问相应商店。路径、应用名、包名、状态和驳回说明等业务数据可能进入对话。只接入可信客户端。
- **发布确认**　客户、账号、包、素材、审核信息或商店状态变化后须重新预览。提交失败不会自动重试。详见 [0.1.16 升级和使用说明](docs/upgrade-0.1.16.md)。

---

## 快速开始

[选择合适的安装包和核对来源](docs/downloads.md#installers)

> 请使用[官方安装包](https://github.com/happydigua/AppRecch/releases/latest)和桌面端「AI 工具接入」中列出的 CLI。以下源码构建步骤仅用于验证。

### 环境要求

- [Rust](https://rustup.rs) **1.92+**
- **macOS**：安装 Xcode 命令行工具（`xcode-select --install`）
- **Linux**：安装 [Tauri 2 系统依赖](https://v2.tauri.app/start/prerequisites/)
- **Windows**：WebView2（Win10/11 默认内置）与 MSVC 构建工具

### 从源码运行

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch

# 启动桌面端
cargo run -p apprecch-desktop

# 运行命令行
cargo run -p apprecch-cli -- stores --json
cargo run -p apprecch-cli -- check short-desc "随手记账三秒记一笔"

# 运行全部单元测试
cargo test --workspace
```

### 打包原生安装包

```bash
cargo install tauri-cli --version "^2"
cd crates/desktop
cargo tauri build
```

构建产物会生成对应平台的 `.dmg`、`.msi` 或 `.AppImage` 安装包。

---

## 命令行与 CI 使用

可以在桌面端的 **商店与凭据** 中填写账号，也可以直接使用命令行：

```bash
apprecch creds fields oppo        # 查看 OPPO 所需凭据字段及获取入口
apprecch creds set oppo           # 安全输入，密钥不在终端回显
apprecch doctor                   # 批量校验所有已保存的商店账号
apprecch status --package com.example.app

apprecch creds export             # 导出为 age 口令加密的备份文件
apprecch creds import /path/to/backup.age
```

默认客户可用环境变量 `APPRECCH_<账号>_<字段>`。其他客户使用 `APPRECCH_<客户ID>_<账号>_<字段>`，ID 大写并把短横线替换成下划线。详见 [配置说明](docs/config.md)。

---

## 在 AI 编程工具中接入（MCP）

在桌面侧栏打开 **AI 工具接入**，选择 Claude Desktop、Claude Code 或其他客户端。预览配置，确认后重启客户端，在项目里新建对话，直接这样说：

- 用 AppRecch 发布新版本，上传到全部商店。
- 用 AppRecch 把新版本上传到 App Store。
- 用 AppRecch 把新版本上传到华为和小米，更新说明写“修复已知问题，提升稳定性”。
- 用 AppRecch 检查新版本能不能发布，先不要提交。
- 用 AppRecch 看看各商店审核到哪一步了，被拒的告诉我原因。

AI 使用你给出的安装包，或应用里设置的安装包文件夹。无需允许 AI 操作电脑。

AI 会先列出每家商店要发的版本、更新说明和问题，你同意后才上传并提交审核。只有 `submit_release` 会提交内容，其余工具都是只读的。每家商店只提交一次，失败不会自动重试。不要在聊天中粘贴密钥。

也可手动注册 stdio MCP 服务。

```bash
claude mcp add apprecch -- apprecch mcp              # Claude Code
codex mcp add apprecch -- apprecch mcp               # Codex
gemini mcp add -s user apprecch apprecch mcp         # Gemini CLI
```

在 **Cursor、Windsurf、Trae、Kiro、CodeBuddy** 等工具的 MCP 配置中加入：

```json
{
  "mcpServers": {
    "apprecch": {
      "command": "apprecch",
      "args": ["mcp"]
    }
  }
}
```

---

## 仓库目录

参阅[产品规划](docs/product-roadmap.md)，了解当前能力、桌面端开发优先级和验收标准。

```text
crates/core      商店适配器、安装包解析、预检引擎、发布与签名核心
crates/cli       apprecch 命令行（所有子命令均支持 --json）
crates/mcp       面向 AI 编程工具的 stdio MCP 服务
crates/desktop   Tauri 2 桌面端（ui/ 为零构建纯 HTML/CSS/JS + 17 种语言包）
rules/           各商店预检规则数据文件（编译期内置）
docs/            配置文件与使用说明文档
```

---

## 反馈与许可证

- **欢迎提 Issue**：反馈 Bug、商店规则变更、真实遇到的驳回原因或希望新增的商店。为保持许可证清晰简单，本仓库暂不接受外部 Pull Request。

自 v0.1.17 起，适用[官方软件免费使用与源码审阅许可协议（中英文）](LICENSE)。v0.1.16 及此前已发布版本保留[原许可](docs/licenses/LICENSE-through-v0.1.16.txt)。

个人和企业可免费使用官方版发布、维护自有商业应用。经客户授权，也可代客户发布和维护应用并收取服务费。应用收入无需分成。

可以查看、克隆源码并自行编译测试，所编译的程序仅供验证。二次开发、换壳发布、再分发、转售、嵌入其他产品或提供让第三方直接操作的托管服务，均需事先取得书面许可，即使免费提供也一样。
