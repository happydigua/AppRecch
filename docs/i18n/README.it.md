<div align="center">

# AppRecch

**Carica `.ipa` iOS su App Store da Windows e Linux senza Mac — pubblicazione unificata su 14+ app store globali e cinesi e mini programmi.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · **🇮🇹 Italiano** · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Strumento locale di pubblicazione multi-store" width="900" />

</div>

<br />

AppRecch è un release manager **100% locale e senza server intermedi**. Collega la cartella di build per pubblicare `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa`, `.msix` e mini programmi (WeChat, Alipay, Douyin) su **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore e RuStore**.

---

## Punti di forza

- **Caricamento diretto di `.ipa` iOS da Windows e Linux senza Mac né Apple Transporter**: upload a blocchi su App Store Connect, polling automatico, invio in revisione e gestione di certificati, Bundle ID e profili Apple.
- **14+ store globali e cinesi in un'unica dashboard**: stato in tempo reale, versioni pubblicate e motivi di rifiuto.
- **Mini programmi WeChat, Alipay e Douyin**: rilevamento automatico di piattaforma, AppID e versione (`manifest.json` / `package.json`) dalla cartella locale, upload con un clic e apertura diretta della console ufficiale.
- **Flusso di rilascio in 3 passaggi con controlli preventivi**: scansione automatica dei pacchetti, esclusione degli store già in revisione, verifica locale di firme e testi e avanzamento in tempo reale.
- **Schede store, screenshot e certificati in un unico posto**: confronto e sincronizzazione dei metadati con adattamento automatico delle immagini, più cassaforte locale per certificati Android, HarmonyOS e Apple.
- **Esportazione e ripristino locale crittografato (file .age)**  L’archivio cifrato include app, contenuti, cronologia, firme e credenziali per store, push e mini programmi. Esclude variabili di ambiente, chiavi cloud e pacchetti. [0.1.16](../upgrade-0.1.16.md#english)
- **Desktop + CLI (`--json`) + server MCP**: pronto per Claude Code, Codex, Gemini CLI e Cursor.

---

## Store supportati

Supporto trasparente basato sulle API ufficiali:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (sola lettura) · **Mini programmi WeChat / Alipay / Douyin**

---

## Avvio rapido

Richiede [Rust](https://rustup.rs) 1.92+ e le dipendenze di sistema Tauri 2.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## Integrazione AI (MCP)

```bash
cargo install --path crates/cli
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Licenza

Rilasciato con licenza [CC BY-NC-SA 4.0](../../LICENSE). Gratuito per uso non commerciale; per qualsiasi uso commerciale è richiesta una licenza separata.
