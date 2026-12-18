<div align="center">

# AppRecch

**Windows / Linux 免 Mac 直传 iOS `.ipa` 上架 App Store，一站式上架 14+ 国内外应用商店与小程序。**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

**🇨🇳 简体中文** · [🇺🇸 English](README.en.md) · [繁體中文](docs/i18n/README.zh-TW.md) · [🇯🇵 日本語](docs/i18n/README.ja.md) · [🇩🇪 Deutsch](docs/i18n/README.de.md) · [🇪🇸 Español](docs/i18n/README.es.md) · [🇫🇷 Français](docs/i18n/README.fr.md) · [🇮🇹 Italiano](docs/i18n/README.it.md) · [🇰🇷 한국어](docs/i18n/README.ko.md) · [🇧🇷 Português](docs/i18n/README.pt-BR.md) · [🇷🇺 Русский](docs/i18n/README.ru.md) · [🇹🇷 Türkçe](docs/i18n/README.tr.md) · [🇵🇱 Polski](docs/i18n/README.pl.md) · [🇨🇿 Čeština](docs/i18n/README.cs.md) · [🇸🇦 العربية](docs/i18n/README.ar.md) · [🇻🇳 Tiếng Việt](docs/i18n/README.vi.md) · [🇮🇩 Bahasa Indonesia](docs/i18n/README.id.md)

<br />

<img src="docs/assets/hero-zh-CN.jpg" alt="AppRecch — 本地优先跨应用商店发布工具" width="900" />

</div>

<br />

AppRecch 是一款**100% 本地运行、零中转服务器**的跨平台应用发布工具。为应用绑定构建目录后，即可将 `.apk`、`.aab`、`.app`（鸿蒙）、`.ipa`、`.msix` 安装包以及微信/支付宝/抖音小程序，通过统一流水线分发到 **App Store、Mac App Store、Google Play、华为（安卓 / 鸿蒙 / 海外）、荣耀、小米、OPPO、vivo、Samsung Galaxy Store、Microsoft Store、Amazon Appstore、RuStore** 等渠道。

---

## 为什么选择 AppRecch？

| 能力对比 | **AppRecch** | Fastlane | 云端发布 SaaS | 手工逐个后台传包 |
| --- | :---: | :---: | :---: | :---: |
| **无需 Mac / Xcode / Transporter，Windows & Linux 直传 iOS `.ipa`** | **支持** | 仅 macOS | 需托管云端 | 仅 macOS Transporter |
| **Windows / Linux 直接管理 Apple 证书、Bundle ID 与描述文件** | **支持** | 仅 macOS | 部分支持 | 仅网页手动操作 |
| **打通海外 + 国内安卓 + 华为鸿蒙（`.app`）+ 主流小程序** | **14+ 商店 & 小程序** | 仅 iOS / Google Play | 覆盖不全 | 逐个登录点网页 |
| **100% 本地运行，密钥绝不经过第三方服务器** | **是** | 是 | 否（需上传密钥） | 是 |
| **提交前按各商店规则本地预检（防签错包/文案违规）** | **支持** | 极少 | 部分 | 审核被打回才知道 |
| **桌面端 + CLI（`--json`）+ AI 编程工具 MCP 三栖** | **全支持** | 仅 CLI | 仅 Web | 仅 Web |

---

## 核心亮点

- **Windows / Linux 免 Mac 直传 iOS `.ipa` 上架 App Store**：无需苹果电脑、无需 Xcode 或 Apple Transporter，直接分片上传构建到 App Store Connect，自动轮询处理状态、更新版本号并提审；同时支持在 Windows / Linux 上直接管理 Apple 证书、Bundle ID、测试设备与描述文件——特别适合 Flutter、Unity、React Native、uni-app 及云构建团队。
- **一站式上架 14+ 国内外应用商店**：一次配置覆盖华为（鸿蒙 `.app` / 安卓 / 海外）、荣耀、小米、OPPO、vivo、Samsung Galaxy Store、App Store、Mac App Store、Google Play、Microsoft Store、Amazon Appstore、RuStore，统一看板实时查看各渠道在架版本、审核进度与驳回原因。
- **微信 / 支付宝 / 抖音小程序一键上传**：绑定本机小程序目录后自动识别平台、AppID 与版本号（`manifest.json` / `package.json`），一键上传代码或生成微信预览码，上传完成一步直达官方后台点提审，告别反复开开发者工具。
- **三步发版流水线 + 提交前防踩坑预检**：
  1. **自动扫包防撞审**：绑定构建目录自动识别新包，自动标出「已有在审版本」的商店并默认取消勾选，避免盲目撞审。
  2. **本地体检**：按各商店规则预检包名、版本号、签名指纹、短描述和素材规格；小米自动复用已有隐私政策链接。
  3. **先预览再提交**：先只读列出将调用的接口，确认后串行上传，实时显示字节级百分比与 `MB/s` 速率，每家完成后自动收起为绿色回执并永久留档。
- **商店文案、图标截图与签名资产统一管理**：一键拉取线上文案、图标与截图和本地对比同步，按各商店尺寸规范自动适配；本地统一托管 Android（`.jks` / `.keystore` / `.p12`）、鸿蒙（`.p12` / `.cer` / `.p7b`）与 Apple 证书。
- **100% 本地运行 + 一键加密换机备份**：零中转服务器，所有凭据与私钥只存在本机私有文件（`0600`）；支持打包为 [age](https://age-encryption.org) 口令加密单文件换电脑一分钟还原，或加密备份到你自己名下的腾讯云 COS / 阿里云 OSS / S3 存储桶。
- **桌面端 + CLI + AI 编程工具（MCP）全打通**：同时提供图形桌面端、支持 `--json` 的命令行工具 `apprecch`，以及给 Claude Code / Codex / Gemini CLI / Cursor 等 AI 助手直接调用的本地 MCP 服务，内置 **简体中文 / English / 한국어 / Português** 四语界面。

---

## 支持的应用商店与真实能力矩阵

AppRecch 如实标注每家商店官方接口的真实边界：接口不支持查审核状态或撤审的，直接说明并提供后台直达入口。

| 应用商店 | 平台 | 状态与驳回原因 | 传包与提审 | 文案 / 素材同步 | 说明 |
| --- | --- | :---: | :---: | :---: | --- |
| **App Store** | iOS | 支持 | 支持（`.ipa`） | 支持 | Build Uploads API 免 Transporter 直传；支持证书与描述文件管理 |
| **Mac App Store** | macOS | 支持 | 支持（`.ipa` / `.pkg`） | 支持 | 与 App Store 共用 API Key |
| **Google Play** | Android | 支持 | 支持（`.apk` / `.aab`） | 支持 | Service Account JSON |
| **华为应用市场（国内）** | Android | 支持 | 支持（`.apk` / `.aab`） | 支持 | Publishing API v2 |
| **华为 鸿蒙** | HarmonyOS | 支持 | 支持（`.app`） | 支持 | 与华为安卓共用 AGC 凭据 |
| **华为应用市场（海外）** | Android | 支持 | 支持（`.apk` / `.aab`） | 支持 | 与华为共用 AGC 凭据 |
| **荣耀** | Android | 支持 | 支持（`.apk`） | 支持 | 荣耀开放平台发布接口 |
| **小米** | Android | 推算* | 支持（`.apk`） | 图标 + 自动复用隐私链接 | *小米 `/dev/query` 不返回审核状态，AppRecch 结合本地提交记录推算结果 |
| **OPPO** | Android | 支持 | 支持（`.apk`） | 图标与截图 | OPPO 开放平台发布接口 |
| **vivo** | Android | 支持 | 支持（`.apk`） | 需在后台维护素材 | vivo 开放平台发布接口 |
| **Samsung Galaxy Store** | Android | 支持 | 支持（`.apk`） | — | Seller Portal API |
| **Amazon Appstore** | Android | 支持 | 支持（`.apk`） | — | App Submission API |
| **Microsoft Store** | Windows | 支持 | 支持（`.msix` / `.appx`） | — | Store Submission API |
| **RuStore** | Android | 支持 | 支持（`.apk`） | — | RuStore Public API |
| **腾讯应用宝** | Android | 只读 | — | — | 已写好适配器，待真实账号核实 |
| **ONE store / 小米海外** | Android | — | — | — | 已列入能力表，官方暂未开放公开提审接口 |

---

## 安全与隐私原则

- **零中转服务器**：所有请求均由你本机直接发往各商店官方接口。
- **本机私有存储**：所有凭据和密钥仅存放在 AppRecch 本地数据目录（目录 `0700`、文件 `0600`），仅当前操作系统账户可读。
- **加密迁移与云备份**：一键导出为 `age` 加密单文件，换电脑一分钟还原；支持加密备份到你自己的腾讯云 COS、阿里云 OSS 或任意 S3 兼容存储桶。
- **AI / MCP 安全隔离**：凭据与私钥永远不会暴露给 MCP 模型或日志；提审失败绝不自动静默重试，防止触发商店风控。

---

## 快速开始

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
apprecch creds import AppRecch-credentials-20261217.age
```

在 CI 环境中可直接通过环境变量 `APPRECCH_<账号>_<字段>` 传入凭据（例如 `APPRECCH_OPPO_CLIENT_ID`、`APPRECCH_OPPO_CLIENT_SECRET`）。

---

## 在 AI 编程工具中接入（MCP）

先安装命令行（`cargo install --path crates/cli`），再注册为 stdio MCP 服务：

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

```text
crates/core      商店适配器、安装包解析、预检引擎、发布与签名核心
crates/cli       apprecch 命令行（所有子命令均支持 --json）
crates/mcp       面向 AI 编程工具的 stdio MCP 服务
crates/desktop   Tauri 2 桌面端（ui/ 为零构建纯 HTML/CSS/JS + 四国语言包）
rules/           各商店预检规则数据文件（编译期内置）
docs/            配置文件与使用说明文档
```

---

## 反馈与许可证

- **欢迎提 Issue**：反馈 Bug、商店规则变更、真实遇到的驳回原因或希望新增的商店。为保持许可证清晰简单，本仓库暂不接受外部 Pull Request。
- **许可证**：[CC BY-NC-SA 4.0](LICENSE)。个人学习、研究等非商业用途免费。任何商业用途（包括公司用于发布自家 App）均需另行获取书面商业授权，请提 Issue 或联系作者获取报价。「AppRecch」名称与图标保留。
