<div align="center">

# AppRecch

**一套本地 Rust 内核打通 14+ 国内外主流应用商店——无需 Mac、免 Apple Transporter，在 Windows / Linux 上也能直接传 `.ipa` 上架 App Store。**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Rust 1.92+](https://img.shields.io/badge/Rust-1.92%2B-orange?logo=rust)
![Tauri 2](https://img.shields.io/badge/Tauri-2.0-24C8DB?logo=tauri)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[English](README.md) · **简体中文** · [한국어](README.ko.md) · [Português (BR)](README.pt-BR.md)

<br />

<img src="docs/assets/hero-zh-CN.jpg" alt="AppRecch — 本地优先跨应用商店发布工具" width="900" />

</div>

<br />

AppRecch 是源码公开、**100% 运行在你自己电脑上、零中转服务器**的跨平台发布管理器（Rust + Tauri 2）。为应用绑定构建目录后，即可将 `.apk`、`.aab`、`.app`（鸿蒙）、`.ipa`、`.msix` 安装包通过统一流水线分发到 **App Store、Mac App Store、Google Play、华为（安卓 / 鸿蒙 / 海外）、荣耀、小米、OPPO、vivo、Samsung Galaxy Store、Microsoft Store、Amazon Appstore、RuStore** 等渠道。

---

## 为什么选择 AppRecch？

| 能力对比 | **AppRecch** | Fastlane | 云端发布 SaaS | 手工逐个后台传包 |
| --- | :---: | :---: | :---: | :---: |
| **无需 Mac / Xcode / Transporter，Windows & Linux 直传 iOS `.ipa`** | **支持** | 仅 macOS | 需托管云端 | 仅 macOS Transporter |
| **Windows / Linux 直接管理 Apple 证书、Bundle ID 与描述文件** | **支持** | 仅 macOS | 部分支持 | 仅网页手动操作 |
| **打通海外 + 国内安卓 + 华为鸿蒙（`.app`）** | **14+ 商店** | 仅 iOS / Google Play | 覆盖不全 | 逐个登录点网页 |
| **100% 本地运行，密钥绝不经过第三方服务器** | **是** | 是 | 否（需上传密钥） | 是 |
| **提交前按各商店规则本地预检（防签错包/文案违规）** | **支持** | 极少 | 部分 | 审核被打回才知道 |
| **桌面端 + CLI（`--json`）+ AI 编程工具 MCP 三栖** | **全支持** | 仅 CLI | 仅 Web | 仅 Web |

---

## 核心亮点

- **无需 Mac、免 Xcode / Transporter，全平台直传 App Store `.ipa`（支持 Windows / macOS / Linux）**：基于 Apple Build Uploads REST API 分片直传构建到 App Store Connect，自动轮询云端处理状态、自动更新草稿版本号、绑定构建并提审——特别适合在 Windows / Linux 上做 Flutter、Unity、React Native、UniApp 或云构建的开发者。
- **三步流水线发布向导 + 真实字节级实时进度**：
  1. **选包与渠道**：为每个应用绑定固定安装包目录，自动扫描新包并与已选商店双向智能联动；自动标出「已有在审版本」的商店并默认取消勾选，避免白选安装包或盲目撞审。
  2. **体检与配置**：按各商店规则本地预检（包名、版本号、签名指纹、短描述、素材规格）；小米发版自动复用其他已配置商店的隐私政策链接；支持定时发布与本地图标/截图自动同步。
  3. **预览与流水线提交**：先只读预览将调用的全部接口，确认后再发；上传时展示真实字节级百分比与 `MB/s` 实时速率，传完一家自动折叠为单行绿色回执记录并自动推进下一家，商店回执永久保存且支持一键复制。
- **跨平台签名与证书管理**：本地统一管理 Android（`.jks` / `.keystore` / `.p12`）、鸿蒙（`.p12` / `.cer` / `.p7b`）和 Apple 签名资产；支持直接通过 App Store Connect API 管理 iOS/macOS 证书、Bundle ID、测试设备与描述文件（Windows/Linux 同样可用）。
- **独立的「备份与恢复」中心**：一键将本机所有商店凭据与签名库打包为 [age](https://age-encryption.org) 口令加密单文件，换电脑一键恢复；或直接加密备份到你自己名下的腾讯云 COS / 阿里云 OSS / S3 存储桶。
- **商店资料与素材统一维护**：一键拉取线上文案、图标与截图，与本地目录可视化对比，按各商店规范校验尺寸并自动适配，发版时同步更新。
- **桌面端 + CLI + MCP 共用一套内核**：提供 Tauri 2 桌面界面、支持 `--json` 的命令行工具 `apprecch`，以及给 Claude Code / Codex / Gemini CLI / Cursor 等 AI 编程工具用的内置 stdio MCP 服务。
- **100% 本地运行，密钥只在你手里**：没有后端服务器，不弹系统钥匙串密码框。凭据保存在本机私有文件（`0600`）。
- **原生多语言界面**：完整同步 **简体中文**、**English**、**한국어**、**Português (Brasil)** 四国语言。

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
