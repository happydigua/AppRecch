<div align="center">

# AppRecch

**Upload iOS `.ipa` to the App Store from Windows & Linux without a Mac — one-stop publishing for 14+ global & Chinese app stores and mini programs.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](README.md) · **🇺🇸 English** · [繁體中文](docs/i18n/README.zh-TW.md) · [🇯🇵 日本語](docs/i18n/README.ja.md) · [🇩🇪 Deutsch](docs/i18n/README.de.md) · [🇪🇸 Español](docs/i18n/README.es.md) · [🇫🇷 Français](docs/i18n/README.fr.md) · [🇮🇹 Italiano](docs/i18n/README.it.md) · [🇰🇷 한국어](docs/i18n/README.ko.md) · [🇧🇷 Português](docs/i18n/README.pt-BR.md) · [🇷🇺 Русский](docs/i18n/README.ru.md) · [🇹🇷 Türkçe](docs/i18n/README.tr.md) · [🇵🇱 Polski](docs/i18n/README.pl.md) · [🇨🇿 Čeština](docs/i18n/README.cs.md) · [🇸🇦 العربية](docs/i18n/README.ar.md) · [🇻🇳 Tiếng Việt](docs/i18n/README.vi.md) · [🇮🇩 Bahasa Indonesia](docs/i18n/README.id.md)

<br />

<img src="docs/assets/hero.jpg" alt="AppRecch — Local-first cross-store app publisher" width="900" />

</div>

<br />

AppRecch is a **local-first, zero-server** release manager. Point it at your build folder once, and ship `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa`, and `.msix` packages to **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore, and RuStore** — all from one streamlined pipeline.

---

## Why AppRecch?

| Capability | **AppRecch** | Fastlane | Cloud Release SaaS | Manual Web Consoles |
| --- | :---: | :---: | :---: | :---: |
| **Ship iOS `.ipa` from Windows & Linux (No Mac / No Transporter)** | **Yes** | macOS only | Yes (cloud) | macOS Transporter only |
| **Manage Apple certs, Bundle IDs & profiles from Windows/Linux** | **Yes** | macOS only | Partial | Web only |
| **Global + Chinese stores (incl. HarmonyOS `.app`)** | **14+ stores** | iOS & Google Play | Varies | One by one |
| **100% local-first (keys never touch a third-party server)** | **Yes** | Yes | No | Yes |
| **Pre-check rejection traps before submitting** | **Yes** | Minimal | Partial | After 1–3 days review |
| **Desktop UI + CLI (`--json`) + AI MCP Server** | **All 3** | CLI only | Web only | Web only |

---

## Key Highlights

- **Ship iOS `.ipa` without a Mac, Xcode, or Transporter (Windows / macOS / Linux).** Uses Apple's Build Uploads REST API to stream chunked uploads directly to App Store Connect, track cloud build processing, update draft versions, bind builds, and submit for review — ideal for Flutter, React Native, Unity, and cloud-build developers on Windows or Linux.
- **3-Step Pipeline Publish Wizard with Real-Time Byte-Level Telemetry.**
  1. **Packages & Stores**: Bind a fixed build folder per app; AppRecch scans new builds, auto-matches them to target stores, flags stores that already have a version in review, and only selects packages you actually need.
  2. **Pre-check & Config**: Runs per-store rule checks (package ID, version code, signing fingerprint, short description, media specs), auto-reuses privacy policy URLs across stores (e.g. for Xiaomi), and syncs updated icons/screenshots.
  3. **Preview & Pipeline Submit**: Dry-run every API call before sending. During upload, watch real-time byte-level percentage and `MB/s` throughput; finished stores automatically collapse into single-line rows with persisted, one-click copyable store receipts.
- **Cross-Platform Signing & Certificate Vault.** Manage Android keystores (`.jks`, `.keystore`, `.p12`), HarmonyOS signing files (`.p12`, `.cer`, `.p7b`), and Apple certificates, Bundle IDs, devices, and provisioning profiles directly via App Store Connect API.
- **Dedicated Backup & Restore.** Export all store credentials and signing assets into a single passphrase-encrypted `.age` archive, restore on a new machine in one click, or back up encrypted directly to your own Tencent COS, Alibaba OSS, or S3-compatible bucket.
- **Unified Store Listings & Media Sync.** Pull live store copy and screenshots, compare against your local folder, validate per-store image dimensions, auto-adapt assets, and push updates alongside releases.
- **Desktop + CLI + MCP on One Rust Core.** Use the Tauri 2 desktop UI, automate CI with `apprecch --json`, or connect Claude Code / Cursor / Codex / Gemini CLI via the built-in stdio MCP server.
- **100% Local-First. Your keys never leave your machine.** No backend servers, no telemetry, no OS keychain popups. Credentials stay in a private local file (`0600`).
- **Multilingual Out of the Box.** Full UI parity across **English**, **简体中文**, **한국어**, and **Português (Brasil)**.

---

## Supported Stores

AppRecch is honest about what each store's official API actually supports. Where an API cannot report review status or withdraw a submission, AppRecch states it clearly and links straight to the store console.

| Store | Platform | Status & Reason | Upload & Submit | Listings / Media Sync | Notes |
| --- | --- | :---: | :---: | :---: | --- |
| **App Store** | iOS | Yes | Yes (`.ipa`) | Yes | Direct Build Uploads API (no Transporter); also manages certs & profiles |
| **Mac App Store** | macOS | Yes | Yes (`.ipa` / `.pkg`) | Yes | Shares App Store Connect API key |
| **Google Play** | Android | Yes | Yes (`.apk` / `.aab`) | Yes | Service account JSON |
| **Huawei AppGallery (CN)** | Android | Yes | Yes (`.apk` / `.aab`) | Yes | Publishing API v2 |
| **Huawei HarmonyOS** | HarmonyOS | Yes | Yes (`.app`) | Yes | Same AGC credentials |
| **Huawei AppGallery (Global)** | Android | Yes | Yes (`.apk` / `.aab`) | Yes | Same AGC credentials |
| **Honor** | Android | Yes | Yes (`.apk`) | Yes | Honor Developer Publishing API |
| **Xiaomi** | Android | Partial* | Yes (`.apk`) | Icon + auto privacy URL | *Xiaomi's `/dev/query` returns only update eligibility; AppRecch infers outcomes from local release history |
| **OPPO** | Android | Yes | Yes (`.apk`) | Icon & screenshots | OPPO Open Platform Publishing API |
| **vivo** | Android | Yes | Yes (`.apk`) | Console-only media | vivo Open Platform Publishing API |
| **Samsung Galaxy Store** | Android | Yes | Yes (`.apk`) | — | Seller Portal API |
| **Amazon Appstore** | Android | Yes | Yes (`.apk`) | — | App Submission API |
| **Microsoft Store** | Windows | Yes | Yes (`.msix` / `.appx`) | — | Store Submission API |
| **RuStore** | Android | Yes | Yes (`.apk`) | — | RuStore Public API |
| **Tencent MyApp** | Android | Read-only | — | — | Adapter ready; pending real-account verification |
| **ONE store / GetApps Global** | Android | — | — | — | Listed in capability matrix; no public publishing API |

---

## Security & Privacy Model

- **Zero servers**: AppRecch talks directly from your computer to each official store API.
- **Private local storage**: Credentials and keys live only in AppRecch's local data directory (`0700` folder, `0600` file), readable only by your OS user account.
- **Encrypted portability**: Export all accounts and signing assets into a single passphrase-encrypted `.age` archive, or schedule encrypted backups to your own Tencent COS, Alibaba OSS, or S3-compatible bucket.
- **Safe AI / MCP boundary**: Credentials and private keys are never returned to MCP clients or logged in error messages. Submissions are never auto-retried to avoid triggering store risk controls.

---

## Quick Start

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
apprecch creds import AppRecch-credentials-20261217.age
```

In CI pipelines, supply credentials via `APPRECCH_<ACCOUNT>_<FIELD>` environment variables (for example `APPRECCH_OPPO_CLIENT_ID` and `APPRECCH_OPPO_CLIENT_SECRET`).

---

## AI Coding Tools (MCP)

Install the CLI (`cargo install --path crates/cli`), then register AppRecch as a stdio MCP server:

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

```text
crates/core      Store adapters, package parser, pre-check engine, release & signing core
crates/cli       `apprecch` CLI (every command supports --json)
crates/mcp       Stdio MCP server for AI coding agents
crates/desktop   Tauri 2 desktop app (ui/ is zero-build HTML, CSS, JS + 4 locales)
rules/           Per-store pre-check rules (embedded at compile time)
docs/            Configuration and setup documentation
```

---

## Feedback & License

- **Issues welcome**: Bug reports, store API/rule changes, rejection reasons you've encountered, and store requests. To keep licensing clean and simple, this repository does not accept external pull requests.
- **License**: [CC BY-NC-SA 4.0](LICENSE). Free for personal, learning, research, and other non-commercial use. Any commercial use — including a company using AppRecch to publish its own apps — requires a separate written commercial license (open an issue or contact the author). The "AppRecch" name and logo are reserved.
