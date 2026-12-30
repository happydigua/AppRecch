<div align="center">

# AppRecch

**Windows / Linux 免 Mac 直傳 iOS `.ipa` 上架 App Store，一站式上架 14+ 國內外應用商店與小程式。**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · **繁體中文** · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero-zh-CN.jpg" alt="AppRecch — 本地優先跨應用商店發布工具" width="900" />

</div>

<br />

AppRecch 是一款**100% 本地運行、零中轉伺服器**的跨平台應用發布工具。為應用綁定建置目錄後，即可將 `.apk`、`.aab`、`.app`（鴻蒙）、`.ipa`、`.msix` 安裝包以及微信 / 支付寶 / 抖音小程式，透過統一流水線分發到 **App Store、Mac App Store、Google Play、華為（Android / HarmonyOS / 海外）、榮耀、小米、OPPO、vivo、Samsung Galaxy Store、Microsoft Store、Amazon Appstore、RuStore** 等通路。

---

## 核心亮點

- **Windows / Linux 免 Mac 直傳 iOS `.ipa` 上架 App Store**：無需蘋果電腦、無需 Xcode 或 Apple Transporter，直接分片上傳建置到 App Store Connect，自動輪詢處理狀態、更新版本號並提審；同時支援在 Windows / Linux 上直接管理 Apple 憑證、Bundle ID、測試裝置與描述檔。
- **一站式上架 14+ 國內外應用商店**：一次設定涵蓋華為（鴻蒙 `.app` / Android / 海外）、榮耀、小米、OPPO、vivo、Samsung Galaxy Store、App Store、Mac App Store、Google Play、Microsoft Store、Amazon Appstore、RuStore，統一看板即時查看在架版本、審核進度與退審原因。
- **微信 / 支付寶 / 抖音小程式一鍵上傳**：綁定本機小程式目錄後自動識別平台、AppID 與版本號（`manifest.json` / `package.json`），一鍵上傳程式碼或產生微信預覽碼，上傳完成一步直達官方後台送審。
- **三步發版流水線 + 提交前預檢**：綁定建置目錄自動掃描新包並標出在審通路防撞審；提交前依各商店規則檢查包名、簽章指紋與文案；先預覽將呼叫的介面再串行上傳，顯示即時位元組進度與速率並永久保存回執。
- **商店文案、圖示截圖與簽章資產統一管理**：一鍵拉取線上文案與截圖進行本地對比同步並自動適配尺寸；本地統一託管 Android、鴻蒙與 Apple 憑證。
- **本機加密匯出與還原（.age 檔案）**  加密備份包含目前客戶的應用程式、素材、紀錄、簽署、商店、推播及小程式憑證。環境變數、雲端金鑰及安裝檔除外。 [0.1.16](../upgrade-0.1.16.md#english)
- **桌面端 + CLI + AI 程式設計工具（MCP）全打通**：提供圖形介面、支援 `--json` 的命令列 `apprecch`，以及給 Claude Code / Codex / Gemini CLI / Cursor 呼叫的本地 MCP 服務。

---

## 支援的應用商店

AppRecch 如實標註各商店官方介面的實際能力邊界：

**App Store** (iOS `.ipa`) · **Mac App Store** (`.ipa`/`.pkg`) · **Google Play** (`.apk`/`.aab`) · **華為（國內 Android / 鴻蒙 `.app` / 海外）** · **榮耀** · **小米** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** (`.msix`) · **Amazon Appstore** · **RuStore** · **騰訊應用寶**（唯讀） · **微信 / 支付寶 / 抖音小程式**

---

## 快速開始

需要 [Rust](https://rustup.rs) 1.92+（以及對應作業系統的 Tauri 2 建置依賴）。

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## 接入 AI 程式設計工具（MCP）

```bash
cargo install --path crates/cli
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## 授權條款

本專案採用 [CC BY-NC-SA 4.0](../../LICENSE) 授權。個人學習、研究等非商業用途免費；任何商業用途（包含企業內部發布自家應用）需另行取得書面商業授權。
