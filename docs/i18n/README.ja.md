<div align="center">

# AppRecch

**Mac 不要・Windows / Linux から iOS `.ipa` を App Store に直接アップロード — 14 以上の国内外アプリストアとミニプログラムを一括配信。**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · **🇯🇵 日本語** · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — ローカルファーストのクロスストア配信ツール" width="900" />

</div>

<br />

AppRecch は **100% ローカル実行・中継サーバー不要**のアプリ配信マネージャーです。ビルドフォルダを指定するだけで、`.apk` / `.aab` / `.app` (HarmonyOS) / `.ipa` / `.msix` や WeChat・Alipay・Douyin ミニプログラムを **App Store、Mac App Store、Google Play、Huawei (Android / HarmonyOS / Global)、Honor、Xiaomi、OPPO、vivo、Samsung Galaxy Store、Microsoft Store、Amazon Appstore、RuStore** へ一括リリースできます。

---

## 主な特長

- **Mac・Xcode・Transporter 不要で Windows / Linux から iOS `.ipa` を直接アップロード**：App Store Connect へチャンクアップロードし、処理完了の待機・バージョン更新・審査提出まで自動化。Windows / Linux から Apple 証明書・Bundle ID・プロビジョニングプロファイルも直接管理できます。
- **14 以上のグローバル＆中国アプリストアを一元管理**：App Store、Google Play、Huawei (Android / HarmonyOS / Global)、Honor、Xiaomi、OPPO、vivo、Samsung、Microsoft、Amazon、RuStore の公開状況・審査ステータス・リジェクト理由を 1 つのダッシュボードで確認できます。
- **WeChat / Alipay / Douyin ミニプログラム対応**：ローカルディレクトリを指定するだけでプラットフォーム・AppID・バージョン（`manifest.json` / `package.json`）を自動検出し、ワンクリックでアップロード・プレビュー QR 生成・公式コンソールへの審査提出リンク表示を行います。
- **3 ステップ配信ウィザード＆事前チェック**：ビルドフォルダを監視して最新パッケージを自動検出し、審査中のストアを自動回避。パッケージ名・署名フィンガープリント・説明文・画像サイズを提出前にローカル検証します。
- **メタデータ・スクリーンショット・署名資産の一元管理**：オンラインのストア情報とローカル資産を差分比較して一括同期。Android / HarmonyOS / Apple の署名証明書をローカルで安全に保管します。
- **ローカル暗号化エクスポートと復元（.age ファイル）**  暗号化バックアップにはアプリ、素材、履歴、署名、ストア、プッシュ、ミニプログラムの認証情報が含まれます。環境変数、クラウドの鍵、インストーラーは除外されます。 [0.1.16](../upgrade-0.1.16.md#english)
- **デスクトップ GUI + CLI（`--json`）+ MCP サーバー対応**：Claude Code / Codex / Gemini CLI / Cursor などの AI エージェントから直接操作できます。

---

## 対応ストア一覧

各ストア公式 API の実仕様に合わせて正直に対応範囲を明示しています：

**App Store** (iOS `.ipa`) · **Mac App Store** (`.ipa`/`.pkg`) · **Google Play** (`.apk`/`.aab`) · **Huawei (Android / HarmonyOS `.app` / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** (`.msix`) · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (読み取り専用) · **WeChat / Alipay / Douyin ミニプログラム**

---

## クイックスタート

[Rust](https://rustup.rs) 1.92+ と各 OS の Tauri 2 ビルド依存関係が必要です。

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## AI ツール連携（MCP）

```bash
cargo install --path crates/cli
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## ライセンス

[CC BY-NC-SA 4.0](../../LICENSE) ライセンスで公開されています。個人学習・研究などの非商用利用は無料です。商用利用（自社アプリの業務リリースを含む）には別途商用ライセンスが必要です。
