<div align="center">

# AppRecch

**Mac 不要・Windows / Linux から iOS `.ipa` を App Store に直接アップロード — 14 以上の国内外アプリストアを一括配信。**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: 累計ユーザー数](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: 累計ユーザー数](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: 累計ユーザー数](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · **🇯🇵 日本語** · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — ローカルファーストのクロスストア配信ツール" width="900" />

</div>

<br />

AppRecch は **100% ローカル実行・中継サーバー不要**のアプリ配信マネージャーです。ビルドフォルダを指定するだけで、`.apk` / `.aab` / `.app` (HarmonyOS) / `.ipa` / `.msix` を **App Store、Mac App Store、Google Play、Huawei (Android / HarmonyOS / Global)、Honor、Xiaomi、OPPO、vivo、Samsung Galaxy Store、Microsoft Store、Amazon Appstore、RuStore** へ一括リリースできます。

---

## 主な特長

- **Mac・Xcode・Transporter 不要で Windows / Linux から iOS `.ipa` を直接アップロード**：App Store Connect へチャンクアップロードし、処理完了の待機・バージョン更新・審査提出まで自動化。Windows / Linux から Apple 証明書・Bundle ID・プロビジョニングプロファイルも直接管理できます。
- **14 以上のグローバル＆中国アプリストアを一元管理**：App Store、Google Play、Huawei (Android / HarmonyOS / Global)、Honor、Xiaomi、OPPO、vivo、Samsung、Microsoft、Amazon、RuStore の公開状況・審査ステータス・リジェクト理由を 1 つのダッシュボードで確認できます。
- **3 ステップ配信ウィザード＆事前チェック**：ビルドフォルダを監視して最新パッケージを自動検出し、審査中のストアを自動回避。パッケージ名・署名フィンガープリント・説明文・画像サイズを提出前にローカル検証します。
- **メタデータ・スクリーンショット・署名資産の一元管理**：オンラインのストア情報とローカル資産を差分比較して一括同期。Android / HarmonyOS / Apple の署名証明書をローカルで安全に保管します。
- **ローカル暗号化エクスポートと復元（.age ファイル）**  暗号化バックアップにはアプリ、素材、履歴、署名、ストアとプッシュの認証情報、以前保存したミニプログラムのデータが含まれます。環境変数、クラウドの鍵、インストーラーは除外されます。 [0.1.16](../upgrade-0.1.16.md#english)
- **デスクトップ GUI + CLI（`--json`）+ MCP サーバー対応**：Claude Code / Codex / Gemini CLI / Cursor などの AI エージェントから直接操作できます。

---

## 対応ストア一覧

各ストア公式 API の実仕様に合わせて正直に対応範囲を明示しています：

**App Store** (iOS `.ipa`) · **Mac App Store** (`.pkg`) · **Google Play** (`.apk`/`.aab`) · **Huawei (Android / HarmonyOS `.app` / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** (`.msix`) · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (読み取り専用)

---

## プライバシーとネットワーク

通信先は選択したサービスです。AppRecch の運営者は認証情報を預かりません。

**匿名のユーザー数集計 (v0.1.25+)** · 初回利用時に、このコンピューターを Mac、Windows、Linux いずれかの 1 ユーザーとして数えます。二度は数えません。累計は「設定 → このアプリについて」と GitHub で公開されます。GitHub にリクエストを 1 回送り、GitHub が数えます。ファイルは保存せず、端末 ID、アカウント、アプリ、ストアの情報も送信しません。初期設定はオンです。集計前なら「設定 → プライバシーとネットワーク」でオフにできます。集計後の取り消しはできません。 [プライバシーとネットワーク](../privacy.md#anonymous-user-count)

**v0.1.25** · AI ツールに「AppRecch で新バージョンをすべてのストアに公開して」と頼むだけでリリースできます。AI はまず各ストアのバージョン、リリースノート、問題点を示し、同意後にのみアップロードして審査に提出します。接続済みの場合は、AI ツールのページでコマンドラインツールを更新し、AI ツールを再起動してください。匿名のユーザー数集計を追加し、結果を公開します。各コンピューターを初回利用時に一度だけ、Mac、Windows、Linux の別に数えます。累計は「設定 → このアプリについて」で見られます。初期設定はオンで、集計前なら「設定 → プライバシーとネットワーク」でオフにできます。ストア規約のお知らせは上部のベルに移り、専用の一覧になりました。サイドバーと「このアプリについて」に GitHub プロジェクトへのリンクを追加しました。

**v0.1.24** · 「ストア掲載情報」に「情報のみ更新」タブを追加しました。公開中のアプリの文章、アイコン、スクリーンショットを変更し、新バージョンなしで審査に提出できます。対応ストアは Huawei（HarmonyOS、Android、グローバル）、Honor、Xiaomi、OPPO、Meizu、Google Play、Samsung です。Amazon と Microsoft は文章のみです。送信前にプレビューと確認があります。審査中の内容や未公開の新バージョンがある場合は停止します。ミニプログラム管理を削除しました。保存済みのデータはこのコンピューターに残ります。

**v0.1.23** · ダッシュボードと提出前チェックに、各アプリに関係する App Store と Google Play の規約変更を、残り日数、対応内容、公式ページとともに表示します。AppRecch の起動中は、期日の 30、14、7、3、1 日前と当日にシステム通知が届きます。通知はオフにできます。お知らせのみで、リリースは妨げません。対応後に「対応済み」または「対象外」と記録できます。

**v0.1.22** · 「バックアップと復元」ページの書き出しボタンが常に無効だった問題を修正しました。書き出しと復元を分けて表示し、対象が現在のクライアントのみであることを明記しました。結果はボタンの下に表示されます。設定を、一般設定から認証情報の暗号化、バージョン情報まで 5 つのタブに分けました。プライバシーとネットワークのスイッチは、切り替えるとすぐに保存されます。

**v0.1.20** · AI ツールのページにコピーできる例文を追加しました。ミニプログラムの設定をプレビューして確認できます。 WeChat 開発版のアップロードはプロジェクトごとに有効にし、毎回確認します。ローカル履歴から WeChat を開いて審査申請や公開ができます。 App Store の配信状況を国・地域別に確認できます。プッシュ通知の管理画面へのリンクを修正しました。バージョン番号から更新内容を再表示できます。

**v0.1.19** · [ドメインと証明書](../domains.md) · [App Store · このバージョンをリリース](../apple-release.md) · [プライバシーとネットワーク](../privacy.md) · [オフラインパッケージ検査](../store-release-audit.md)

ストアの認証情報は今回だけ使用するか、この端末に保存できます。 先にバックアップしてください。12 文字以上のパスフレーズで、全顧客の保存済み認証情報、審査情報、管理中の署名ファイルを暗号化します。外部の原本と既存のバックアップは変更されません。パスフレーズの復旧はできません。

---

## クイックスタート

> [公式配布版](https://github.com/happydigua/AppRecch/releases/latest)と、デスクトップ版の設定からインストールできる付属の CLI をご利用ください。以下のソースからのビルド手順は検証専用です。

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
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## ライセンス

v0.1.17 から[公式版の無償利用とソース確認に関するライセンス（中国語・英語）](../../LICENSE)が適用されます。v0.1.16 以前のリリースには[従来のライセンス](../licenses/LICENSE-through-v0.1.16.txt)が適用されます。

個人も企業も、公式版を無料で使用して自社または自分の商用アプリを公開・保守できます。顧客の許可を得て公開・保守を代行し、料金を受け取ることもできます。収益の分配は不要です。

ソースの閲覧、クローン、ビルド、テストは検証目的に限り可能です。改変、別ブランドでの公開、再配布、転売、他製品への組み込み、第三者が直接操作できるホスティングサービスの提供には、有償・無償を問わず事前の書面による許可が必要です。
