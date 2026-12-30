<div align="center">

# AppRecch

**Wysyłaj iOS `.ipa` do App Store z Windows i Linuxa bez Maca — publikacja w jednym miejscu do 14+ globalnych i chińskich sklepów z aplikacjami oraz mini programów.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · **🇵🇱 Polski** · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Lokalny wydawca aplikacji do wielu sklepów" width="900" />

</div>

<br />

AppRecch to **w 100% lokalny menedżer wydań bez serwerów pośredniczących**. Wskaż folder kompilacji i publikuj pakiety `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa`, `.msix` oraz mini programy WeChat, Alipay i Douyin w **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore i RuStore**.

---

## Najważniejsze funkcje

- **Wysyłanie iOS `.ipa` z Windows i Linuxa bez Maca i Apple Transporter**: bezpośredni upload do App Store Connect, śledzenie przetwarzania, aktualizacja wersji i wysyłka do recenzji oraz zarządzanie certyfikatami i profilami Apple.
- **14+ globalnych i chińskich sklepów w jednym panelu**: podgląd aktywnych wersji, statusów recenzji i powodów odrzuceń na żywo.
- **Mini programy WeChat, Alipay i Douyin**: automatyczne wykrywanie platformy, AppID i wersji (`manifest.json` / `package.json`) z lokalnego katalogu oraz wysyłka jednym kliknięciem.
- **3-etapowy kreator publikacji i lokalna walidacja**: skanowanie nowych buildów, pomijanie sklepów w trakcie recenzji, kontrola podpisów i metadanych oraz postęp wysyłania w czasie rzeczywistym.
- **Centralne zarządzanie opisami, zrzutami ekranu i certyfikatami**: porównywanie i synchronizacja zasobów z automatycznym dopasowaniem rozdzielczości oraz lokalny sejf kluczy Android, HarmonyOS i Apple.
- **Lokalny zaszyfrowany eksport i przywracanie (plik .age)**  Zaszyfrowana kopia zawiera aplikacje, media, historię, podpisy oraz dane logowania do sklepów, push i miniaplikacji. Pomija zmienne środowiskowe, klucze chmury i instalatory. [0.1.16](../upgrade-0.1.16.md#english)
- **Aplikacja desktopowa + CLI (`--json`) + serwer MCP**: gotowe do współpracy z Claude Code, Codex, Gemini CLI i Cursor.

---

## Obsługiwane sklepy

Uczciwe oznaczenie możliwości oficjalnych API:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (tylko odczyt) · **Mini programy WeChat / Alipay / Douyin**

---

## Szybki start

Wymaga [Rust](https://rustup.rs) 1.92+ oraz zależności systemowych Tauri 2.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## Integracja z narzędziami AI (MCP)

```bash
cargo install --path crates/cli
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Licencja

Udostępniane na licencji [CC BY-NC-SA 4.0](../../LICENSE). Bezpłatne do użytku niekomercyjnego; użytek komercyjny wymaga odrębnej licencji.
