<div align="center">

# AppRecch

**Nahrávejte iOS `.ipa` do App Store z Windows a Linuxu bez Macu — jednotná publikace do 14+ globálních a čínských obchodů a mini programů.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · **🇨🇿 Čeština** · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Lokální nástroj pro publikaci do obchodů s aplikacemi" width="900" />

</div>

<br />

AppRecch je **100% lokální správce vydání bez zprostředkujících serverů**. Propojte složku sestavení a publikujte balíčky `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa`, `.msix` a mini programy WeChat, Alipay a Douyin do **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore a RuStore**.

---

## Hlavní přednosti

- **Nahrávání iOS `.ipa` z Windows a Linuxu bez Macu a Apple Transporteru**: přímý upload do App Store Connect, sledování zpracování, odeslání ke schválení a správa Apple certifikátů, Bundle ID a profilů.
- **14+ globálních a čínských obchodů na jednom přehledu**: aktuální verze, stav schvalování a důvody zamítnutí v reálném čase.
- **Mini programy WeChat, Alipay a Douyin**: automatická detekce platformy, AppID a verze (`manifest.json` / `package.json`) z lokální složky a nahrání jedním kliknutím.
- **3krokový průvodce vydáním a lokální předkontroly**: automatické vyhledání nových balíčků, ochrana proti kolizi probíhajícího schvalování, kontrola podpisů a průběh nahrávání v reálném čase.
- **Jednotná správa popisů, snímků obrazovky a podpisových klíčů**: synchronizace textů a obrázků s automatickým přizpůsobením rozměrů a lokální trezor certifikátů Android, HarmonyOS a Apple.
- **Lokální šifrovaný export a obnovení (soubor .age)**  Šifrovaná záloha zahrnuje aplikace, média, historii, podpisy a přístupy k obchodům, push a miniaplikacím. Neobsahuje proměnné prostředí, cloudové klíče ani instalační balíčky. [0.1.16](../upgrade-0.1.16.md#english)
- **Desktop + CLI (`--json`) + MCP server**: připraveno pro Claude Code, Codex, Gemini CLI a Cursor.

---

## Podporované obchody

Transparentní podpora podle oficiálních API:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (pouze čtení) · **Mini programy WeChat / Alipay / Douyin**

---

## Rychlý start

Vyžaduje [Rust](https://rustup.rs) 1.92+ a systémové závislosti Tauri 2.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## Propojení s AI nástroji (MCP)

```bash
cargo install --path crates/cli
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Licence

Licencováno pod [CC BY-NC-SA 4.0](../../LICENSE). Zdarma pro nekomerční použití; komerční využití vyžaduje samostatnou licenci.
