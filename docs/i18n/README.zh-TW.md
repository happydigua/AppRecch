<div align="center">

# AppRecch

**Windows / Linux 免 Mac 直傳 iOS `.ipa` 上架 App Store，一站式上架 14+ 國內外應用商店。**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: 累計使用者](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: 累計使用者](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: 累計使用者](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · **繁體中文** · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero-zh-CN.jpg" alt="AppRecch — 本地優先跨應用商店發布工具" width="900" />

</div>

<br />

AppRecch 是一款**100% 本地運行、零中轉伺服器**的跨平台應用發布工具。為應用綁定建置目錄後，即可將 `.apk`、`.aab`、`.app`（鴻蒙）、`.ipa`、`.msix` 安裝包，透過統一流水線分發到 **App Store、Mac App Store、Google Play、華為（Android / HarmonyOS / 海外）、榮耀、小米、OPPO、vivo、Samsung Galaxy Store、Microsoft Store、Amazon Appstore、RuStore** 等通路。

---

## 核心亮點

- **Windows / Linux 免 Mac 直傳 iOS `.ipa` 上架 App Store**：無需蘋果電腦、無需 Xcode 或 Apple Transporter，直接分片上傳建置到 App Store Connect，自動輪詢處理狀態、更新版本號並提審；同時支援在 Windows / Linux 上直接管理 Apple 憑證、Bundle ID、測試裝置與描述檔。
- **一站式上架 14+ 國內外應用商店**：一次設定涵蓋華為（鴻蒙 `.app` / Android / 海外）、榮耀、小米、OPPO、vivo、Samsung Galaxy Store、App Store、Mac App Store、Google Play、Microsoft Store、Amazon Appstore、RuStore，統一看板即時查看在架版本、審核進度與退審原因。
- **三步發版流水線 + 提交前預檢**：綁定建置目錄自動掃描新包並標出在審通路防撞審；提交前依各商店規則檢查包名、簽章指紋與文案；先預覽將呼叫的介面再串行上傳，顯示即時位元組進度與速率並永久保存回執。
- **商店文案、圖示截圖與簽章資產統一管理**：一鍵拉取線上文案與截圖進行本地對比同步並自動適配尺寸；本地統一託管 Android、鴻蒙與 Apple 憑證。
- **本機加密匯出與還原（.age 檔案）**  加密備份包含目前客戶的應用程式、素材、紀錄、簽署、商店及推播憑證，以及舊版留下的小程式資料。環境變數、雲端金鑰及安裝檔除外。 [0.1.16](../upgrade-0.1.16.md#english)
- **桌面端 + CLI + AI 程式設計工具（MCP）全打通**：提供圖形介面、支援 `--json` 的命令列 `apprecch`，以及給 Claude Code / Codex / Gemini CLI / Cursor 呼叫的本地 MCP 服務。

---

## 支援的應用商店

AppRecch 如實標註各商店官方介面的實際能力邊界：

**App Store** (iOS `.ipa`) · **Mac App Store** (`.pkg`) · **Google Play** (`.apk`/`.aab`) · **華為（國內 Android / 鴻蒙 `.app` / 海外）** · **榮耀** · **小米** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** (`.msix`) · **Amazon Appstore** · **RuStore** · **騰訊應用寶**（唯讀）

---

## 隱私權與網路

連線操作直接存取所選服務，AppRecch 團隊不代管你的憑證。

**匿名使用者統計 (v0.1.25+)** · 首次使用時，這台電腦計為一位使用者，只區分 Mac、Windows 和 Linux，以後不再重複計。累計人數在「設定 → 關於」和 GitHub 首頁公開顯示。軟體只向 GitHub 發送一次請求，由 GitHub 計數，不在電腦上儲存檔案，也不傳送裝置識別碼、帳號、應用程式或商店資訊。預設開啟，計入前可在「設定 → 隱私權與網路」關閉，已計入的無法撤回。 [隱私權與網路](../privacy.md#anonymous-user-count)

**v0.1.25** · 接入 AI 工具後，說一句「用 AppRecch 發布新版本，上傳到全部商店」就能發版。AI 會先列出每家商店的版本、更新說明和問題，你同意後才上傳並提交審核。已接入的使用者，請在 AI 工具頁面更新命令列工具，再重新啟動 AI 工具。新增公開的匿名使用者統計：每台電腦首次使用時計一次，區分 Mac、Windows 和 Linux，人數顯示在「設定 → 關於」。預設開啟，計入前可在「設定 → 隱私權與網路」關閉。商店新規提醒移到頂部的鈴鐺裡，有單獨的列表。側欄和「關於」新增 GitHub 專案連結。

**v0.1.24** · 「商店資訊」頁新增「只更新資料」：不帶新版本，就能修改已上架應用程式的文案、圖示和截圖，並提交商店審核。支援華為（鴻蒙、安卓、海外）、榮耀、小米、OPPO、魅族、Google Play 和三星。亞馬遜和微軟只能改文案。提交前先預覽並確認。商店裡有內容正在審核，或有未發佈的新版本時，會停止提交。移除小程式管理。已儲存的小程式資料仍留在本機。

**v0.1.23** · 發布看板和提審前預檢新增商店新規提醒，列出與目前應用程式有關的 App Store 和 Google Play 新規、剩餘天數、處理方式和官方說明。AppRecch 開啟時，會在到期前 30、14、7、3、1 天和當天跳出系統通知，可以關閉。僅提醒，不會阻擋發布。處理後可標記為「已處理」或「不適用」。

**v0.1.22** · 修正「備份與還原」頁匯出按鈕一直無法使用的問題。匯出備份和從備份還原分開顯示，註明只處理目前客戶的資料，結果顯示在按鈕下方。設定頁改為五個分頁：一般、通知與重新整理、隱私權與網路、憑證加密、關於。隱私權與網路的開關切換後立即儲存。

**v0.1.20** · 「AI 工具接入」新增可複製的範例，支援預覽並確認小程式設定。 上傳微信開發版須逐一啟用專案並每次確認。可查看本機紀錄，前往微信送審及發佈。 可依國家或地區查看 App Store 發佈狀態。修正推播後台無法開啟的問題，點選版本號可重看更新說明。

**v0.1.19** · [網域與憑證](../domains.md) · [App Store · 發佈此版本](../apple-release.md) · [隱私權與網路](../privacy.md) · [離線套件檢查](../store-release-audit.md)

商店憑證可僅供本次工作階段使用，或儲存在本機。 請先備份，通行片語至少 12 個字元。將加密所有客戶已儲存的憑證、審查資料和簽署檔案副本。外部原始檔及舊備份維持原狀。遺失通行片語將無法復原。

---

## 快速開始

> 請使用[官方安裝套件](https://github.com/happydigua/AppRecch/releases/latest)和桌面版設定中隨附的 CLI。以下原始碼建置步驟僅供驗證。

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
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## 授權條款

自 v0.1.17 起，適用[官方軟體免費使用與原始碼審閱授權條款（中英文）](../../LICENSE)。v0.1.16 及更早發布的版本保留[原授權](../licenses/LICENSE-through-v0.1.16.txt)。

個人和企業可免費使用官方版發布及維護自己的商業應用程式。經客戶授權，也可代為發布及維護並收取服務費，無須向授權方分配應用程式收益。

可檢視、複製原始碼並自行編譯測試，編譯成果僅供驗證。二次開發、改名換標後發布、再散布、轉售、嵌入其他產品或提供讓第三方直接操作的代管服務，即使免費也須事先取得書面許可。
