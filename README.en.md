<div align="center">

# AppRecch

**Upload iOS `.ipa` to the App Store from Windows & Linux without a Mac — one-stop publishing for 14+ global & Chinese app stores.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](docs/downloads.md)
[![Mac: Users so far](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](docs/privacy.md#anonymous-user-count)
[![Windows: Users so far](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](docs/privacy.md#anonymous-user-count)
[![Linux: Users so far](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](docs/privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](LICENSE)

[🇨🇳 简体中文](README.md) · **🇺🇸 English** · [繁體中文](docs/i18n/README.zh-TW.md) · [🇯🇵 日本語](docs/i18n/README.ja.md) · [🇩🇪 Deutsch](docs/i18n/README.de.md) · [🇪🇸 Español](docs/i18n/README.es.md) · [🇫🇷 Français](docs/i18n/README.fr.md) · [🇮🇹 Italiano](docs/i18n/README.it.md) · [🇰🇷 한국어](docs/i18n/README.ko.md) · [🇧🇷 Português](docs/i18n/README.pt-BR.md) · [🇷🇺 Русский](docs/i18n/README.ru.md) · [🇹🇷 Türkçe](docs/i18n/README.tr.md) · [🇵🇱 Polski](docs/i18n/README.pl.md) · [🇨🇿 Čeština](docs/i18n/README.cs.md) · [🇸🇦 العربية](docs/i18n/README.ar.md) · [🇻🇳 Tiếng Việt](docs/i18n/README.vi.md) · [🇮🇩 Bahasa Indonesia](docs/i18n/README.id.md)

<br />

<img src="docs/assets/hero.jpg" alt="AppRecch — Local-first cross-store app publisher" width="900" />

</div>

<br />

AppRecch is a **local-first, zero-server** release manager. Point it at your build folder once, and ship `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa`, and `.msix` packages to **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Meizu, Samsung Galaxy Store, Microsoft Store, Amazon Appstore, and RuStore** — all from one streamlined pipeline.

---

## When to use AppRecch

- **Prepare a release for several stores.** Choose a build folder, check identifiers, versions, signatures and listing copy, then preview what each store will receive.
- **Follow review and distribution.** Check progress on the dashboard. After Apple approves a version that awaits manual release, confirm its release or inspect app availability by country and region.
- **Publish for clients.** Keep each client’s apps, accounts, signing files and release history separate. Check the selected client before taking action.

---

## Key Highlights

- **Ship iOS `.ipa` without a Mac, Xcode, or Transporter (Windows / macOS / Linux).** Uses Apple's Build Uploads REST API to stream chunked uploads directly to App Store Connect, track cloud build processing, update draft versions, bind builds, and submit for review — ideal for Flutter, React Native, Unity, and cloud-build developers on Windows or Linux.
- **3-Step Pipeline Publish Wizard with Real-Time Byte-Level Telemetry.**
  1. **Packages & Stores**: Bind a fixed build folder per app; AppRecch scans new builds, auto-matches them to target stores, flags stores that already have a version in review, and only selects packages you actually need.
  2. **Pre-check & Config**: Runs per-store rule checks (package ID, version code, signing fingerprint, short description, media specs), auto-reuses privacy policy URLs across stores (e.g. for Xiaomi), and syncs updated icons/screenshots.
  3. **Preview and submit**. The desktop app serializes each account group and runs up to four independent groups at a time. Check the client’s release history and the store console before repeating an interrupted submission.
- **Cross-Platform Signing & Certificate Vault.** Manage Android keystores (`.jks`, `.keystore`, `.p12`), HarmonyOS signing files (`.p12`, `.cer`, `.p7b`), and Apple certificates, Bundle IDs, devices, and provisioning profiles directly via App Store Connect API.
- **Encrypted archives** include apps, media, release history, store accounts, push credentials, signing assets and any older mini program data. Use a new empty client when restoring.
- **Unified Store Listings & Media Sync.** Pull live store copy and screenshots, compare against your local folder, validate per-store image dimensions, auto-adapt assets, and push updates alongside releases.
- **Desktop + CLI + MCP on One Rust Core.** Use the Tauri 2 desktop UI, automate CI with `apprecch --json`, or connect Claude Code / Cursor / Codex / Gemini CLI via the built-in stdio MCP server.
- **Local storage** uses a private credentials file. You can also send an encrypted backup to your own COS, OSS or S3 bucket.
- **17 interface languages** with automated checks for translation keys and placeholders.

---

## Supported Stores

The table describes the 15 publishing channels implemented in AppRecch. Some support updates to existing apps only. Review status, rejection details and media support vary independently. See the [channel audit](docs/store-release-audit.md) (Chinese).

| Store | Platform | Status & Reason | Upload & Submit | Listings / Media Sync | Notes |
| --- | --- | :---: | :---: | :---: | --- |
| **App Store** | iOS | Status only | Yes (`.ipa`) | Yes | Direct Build Uploads API (no Transporter); also manages certs & profiles |
| **Mac App Store** | macOS | Status only | Yes (`.pkg`) | Yes | Shares App Store Connect API key |
| **Google Play** | Android | Status only | Yes (`.apk` / `.aab`) | Yes | Service account JSON |
| **Huawei AppGallery (CN)** | Android | Yes | Yes (`.apk` / `.aab`) | Yes | Publishing API v2 |
| **Huawei HarmonyOS** | HarmonyOS | Yes | Yes (`.app`) | Yes | Same AGC credentials |
| **Huawei AppGallery (Global)** | Android | Yes | Yes (`.apk` / `.aab`) | Yes | Same AGC credentials |
| **Honor** | Android | Yes | Yes (`.apk`) | Yes | Honor Developer Publishing API |
| **Xiaomi** | Android | Live version and update eligibility | Yes (`.apk`) | Text, icon and screenshots | Check the review result in the console. A version gap alone cannot establish rejection. |
| **OPPO** | Android | Yes | Yes (`.apk`) | Text, icon and screenshots | OPPO Open Platform Publishing API |
| **vivo** | Android | Status, reason unverified | Yes (`.apk`) | Console-only media | vivo Open Platform Publishing API |
| **Meizu App Store** | Android | Status only | Update a 64-bit `.apk` | Text, icon and screenshots | Create the app in the console first |
| **Samsung Galaxy Store** | Android | Status, reason unverified | Yes (`.apk`) | Text and media | Seller Portal API |
| **Amazon Appstore** | Android | Raw store response | Yes (`.apk`) | Text | App Submission API |
| **Microsoft Store** | Windows | Yes | Yes (`.msix` / `.msixbundle` / `.appx`) | Text | Store Submission API |
| **RuStore** | Android | Status only | Yes (`.apk`) | — | RuStore Public API |
| **Tencent MyApp** | Android | Query only, unverified | — | — | Adapter ready; pending real-account verification |
| **ONE store / GetApps Global** | Android | — | — | — | Listed in capability matrix; no public publishing API |

You can update the listing of a live app without a new version: open **Listings → Update listing only**, choose stores, text and images, preview, then submit for review. It covers Huawei (HarmonyOS, China, global), Honor, Xiaomi, OPPO, Meizu, Google Play and Samsung, plus text only on Amazon and Microsoft. The vivo and RuStore APIs require a package, and the App Store needs a new version.

---

## Security & Privacy Model

**v0.1.25** · Release from your AI tool by asking: “Use AppRecch to release the new version to all stores.” The AI first lists each store’s version, release notes and problems, and uploads only after you agree. If you connected a tool before, update the command line tool on the AI tools page, then restart the AI tool. New public, anonymous user count: each computer is counted once, on first use, as Mac, Windows or Linux. See the totals in Settings → About. It is on by default, and you can turn it off in Settings → Privacy and network before you are counted. Store rule reminders moved to a bell at the top with their own list. The sidebar and About link to the GitHub project.

**v0.1.24** · Listings has a new “Update listing only” tab: change the text, icon and screenshots of a live app and submit them for store review without a new version. It works for Huawei (HarmonyOS, Android and global), Honor, Xiaomi, OPPO, Meizu, Google Play and Samsung. Amazon and Microsoft take text only. You preview and confirm before anything is sent. It stops when something is in review or an unpublished new version exists. Mini program management is removed. Saved mini program data stays on this computer.

**v0.1.23** · The dashboard and the pre-submission check now list new App Store and Google Play rules that affect each app, with the days left, what to do and the official page. While AppRecch is open, system notifications arrive 30, 14, 7, 3 and 1 days ahead and on the day. You can turn them off. Reminders never block a release. Mark each one done or not applicable.

**v0.1.22** · The export button on the Backup & restore page works again; it was always disabled. Export and restore are now separate, state that they cover the current client only, and show results below the button. Settings are now split into five tabs, from general options to credential encryption and version details. Privacy and network switches save as soon as you flip them.

**v0.1.20** · The AI tools page has sample prompts to preview and confirm mini program settings. Enable WeChat development uploads per project and confirm each upload. View local history and open WeChat for review and publication. Check App Store availability by country or region. Push console links work again. Click the version number to revisit release notes.

**v0.1.19** adds [Domains & TLS](docs/domains.md#english-guide) for direct TLS checks, CDN and origin comparisons, offline certificates and local reminders. The dashboard can [release an approved iOS or macOS version](docs/apple-release.md#english) after individual confirmation.

AppRecch includes offline package checks without an account, session-only store access, optional local vault encryption and network controls. See [privacy and recovery](docs/privacy.md) and the [store-by-store audit](docs/store-release-audit.md).

- **Network access**. Online checks, test notifications and publishing send the required data directly to the selected provider. Optional encrypted cloud backups use your bucket.
- **Anonymous user count (from v0.1.25)**. On first use, this computer is counted as one Mac, Windows or Linux user, and never again. The totals are public in Settings → About and on GitHub. The app makes one request to GitHub, which does the counting. It saves no file and sends no device ID, account, app or store details. This is on by default. You can turn it off in Settings → Privacy and network before you are counted. A count already made cannot be undone. [Details](docs/privacy.md#anonymous-user-count)
- **Private files**. Store credentials and saved reviewer details are kept in the local `secrets.json` file. It stays unencrypted until you enable local vault encryption. Unix permissions are `0700` for the data folder and `0600` for private files. Windows relies on user directory permissions. Enable full-disk encryption.
- **Upgrade**. Securely back up the data directory first. Opening the library migrates legacy review credentials. Old backups and exports must be managed separately. See the [migration notes](docs/upgrade-0.1.16.md#english).
- **MCP** lets AI tools check status, run pre-checks and release new versions. Only `submit_release` writes, and it needs a preview first. Clients may see paths, names, package IDs, status and rejection reasons. Choose trusted clients. Store submissions require a fresh preview after a change and are never retried automatically.

---

## Quick Start

[Choose an installer and verify its source](docs/downloads.md#installers)

> Use an [official installer](https://github.com/happydigua/AppRecch/releases/latest) and the bundled CLI listed on the AI tools page. The source build instructions below are for verification only.

### Prerequisites

- [Rust](https://rustup.rs) **1.92+**
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Linux**: [Tauri 2 system prerequisites](https://v2.tauri.app/start/prerequisites/)
- **Windows**: WebView2 (pre-installed on Windows 10/11) and MSVC build tools

### Run from Source

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch

# Launch the desktop app
cargo run -p apprecch-desktop

# Run the CLI
cargo run -p apprecch-cli -- stores --json
cargo run -p apprecch-cli -- check short-desc "Fast local release manager"

# Run the full test suite
cargo test --workspace
```

### Build an Installable Package

```bash
cargo install tauri-cli --version "^2"
cd crates/desktop
cargo tauri build
```

This produces native installers (`.dmg`, `.msi`, `.AppImage`) for your platform.

---

## CLI & CI Usage

Configure accounts in the desktop app under **Stores & credentials**, or via the CLI:

```bash
apprecch creds fields oppo        # Show required fields and where to obtain them
apprecch creds set oppo           # Prompt securely (no echo)
apprecch doctor                   # Verify every configured store account
apprecch status --package com.example.app

apprecch creds export             # Export an age-encrypted backup file
apprecch creds import /path/to/backup.age
```

In CI use `APPRECCH_<CLIENT_ID>_<SET>_<FIELD>`. Only the default client also accepts unscoped `APPRECCH_<SET>_<FIELD>` values.

---

## AI Coding Tools (MCP)

Open **AI tools** in the desktop sidebar. Choose Claude Desktop, Claude Code or another client, review and confirm its configuration, then restart it. Start a new chat in your project and just say:

- Use AppRecch to release the new version to all stores.
- Use AppRecch to upload the new version to the App Store.
- Use AppRecch to upload the new version to Google Play and Huawei. Release notes: “Bug fixes and stability improvements.”
- Use AppRecch to check whether the new version is ready to release. Don’t submit yet.
- Use AppRecch to check where each store’s review stands, and tell me why if anything was rejected.

The AI uses the packages you point it to, or the build folder set for the app. Computer control is unnecessary.

The AI first lists each store’s version, release notes and problems, and uploads and submits only after you agree. Only `submit_release` sends anything; every other tool is read-only. Each store is sent once and a failure is never retried automatically. Keep keys out of chat.

You can also register the stdio MCP service manually.

```bash
claude mcp add apprecch -- apprecch mcp              # Claude Code
codex mcp add apprecch -- apprecch mcp               # Codex
gemini mcp add -s user apprecch apprecch mcp         # Gemini CLI
```

For **Cursor, Windsurf, Trae, Kiro, CodeBuddy**, or other MCP-compatible editors:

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

## Repository Layout

See the [product roadmap](docs/product-roadmap.md) for desktop priorities, current capabilities and acceptance criteria. The roadmap includes an English overview and a detailed plan in Chinese.

```text
crates/core      Store adapters, package parser, pre-check engine, release & signing core
crates/cli       `apprecch` CLI (every command supports --json)
crates/mcp       Stdio MCP server for AI coding agents
crates/desktop   Tauri 2 desktop app (ui/ is zero-build HTML, CSS, JS + 17 locales)
rules/           Per-store pre-check rules (embedded at compile time)
docs/            Configuration and setup documentation
```

---

## Feedback & License

- **Issues welcome**: Bug reports, store API/rule changes, rejection reasons you've encountered, and store requests. To keep licensing clean and simple, this repository does not accept external pull requests.

The [AppRecch License for Free Use of Official Software and Source Review (English and Chinese)](LICENSE) applies starting with v0.1.17. Releases through v0.1.16 retain their [original license](docs/licenses/LICENSE-through-v0.1.16.txt).

Individuals and businesses may use official builds free of charge to publish and maintain their own commercial apps. You may charge clients for publishing and maintaining their apps with their authorization. No revenue share is due.

You may inspect, clone, build and test the source for verification only. Modifying, rebranding, redistributing, reselling, embedding AppRecch in other products or offering third parties direct access through a hosted service requires prior written permission, even at no charge.
