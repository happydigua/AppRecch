<div align="center">

# AppRecch

**Mac olmadan Windows ve Linux'tan App Store'a doğrudan iOS `.ipa` yükleyin — 14+ küresel ve Çin uygulama mağazası ile mini programlar için tek noktadan yayınlama.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · **🇹🇷 Türkçe** · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Yerel çoklu mağaza uygulama yayınlayıcı" width="900" />

</div>

<br />

AppRecch, **%100 yerel çalışan ve aracı sunucu kullanmayan** bir yayın yöneticisidir. Derleme klasörünüzü bağlayın ve `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa`, `.msix` paketleri ile WeChat / Alipay / Douyin mini programlarını **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore ve RuStore** mağazalarına tek akıştan yayınlayın.

---

## Öne Çıkanlar

- **Mac, Xcode veya Apple Transporter olmadan Windows / Linux'tan iOS `.ipa` yükleme**: App Store Connect'e doğrudan parçalı yükleme, otomatik sürüm güncelleme ve incelemeye gönderme; ayrıca Apple sertifikaları, Bundle ID ve profil yönetimi.
- **14+ küresel ve Çin mağazası tek panoda**: Canlı sürümleri, inceleme durumlarını ve reddedilme nedenlerini anlık izleyin.
- **WeChat, Alipay ve Douyin mini programları**: Yerel proje klasöründen platform, AppID ve sürümü (`manifest.json` / `package.json`) otomatik algılayın, tek tıkla yükleyin ve resmi konsola geçin.
- **3 adımlı yayın sihirbazı ve gönderim öncesi kontroller**: Otomatik paket tarama, incelemedeki mağazaları atlama, imza/metin doğrulama ve gerçek zamanlı yükleme ilerlemesi.
- **Mağaza metinleri, ekran görüntüleri ve imza kasası**: Çevrimiçi ve yerel içerikleri karşılaştırıp senkronize edin; Android, HarmonyOS ve Apple sertifikalarını yerelde yönetin.
- **Yerel şifreli dışa aktarma ve geri yükleme (.age dosyası)**  Şifreli arşiv uygulamaları, medyayı, geçmişi, imzaları, mağaza, bildirim ve mini program kimlik bilgilerini içerir. Ortam değişkenleri, bulut anahtarları ve kurulum paketleri hariçtir. [0.1.16](../upgrade-0.1.16.md#english)
- **Masaüstü + CLI (`--json`) + MCP sunucusu**: Claude Code, Codex, Gemini CLI ve Cursor ile doğrudan çalışır.

---

## Desteklenen Mağazalar

Resmi mağaza API sınırlarına göre şeffaf destek:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (salt okunur) · **WeChat / Alipay / Douyin Mini Programları**

---

## Hızlı Başlangıç

[Rust](https://rustup.rs) 1.92+ ve işletim sisteminize uygun Tauri 2 derleme araçları gerekir.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## Yapay Zeka Araçlarıyla Bağlantı (MCP)

```bash
cargo install --path crates/cli
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Lisans

[CC BY-NC-SA 4.0](../../LICENSE) ile lisanslanmıştır. Ticari olmayan kullanım ücretsizdir; her türlü ticari kullanım için ayrı ticari lisans gerekir.
