<div align="center">

# AppRecch

**Mac olmadan Windows ve Linux'tan App Store'a doğrudan iOS `.ipa` yükleyin — 14+ küresel ve Çin uygulama mağazası için tek noktadan yayınlama.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: Toplam kullanıcı](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: Toplam kullanıcı](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: Toplam kullanıcı](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · **🇹🇷 Türkçe** · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Yerel çoklu mağaza uygulama yayınlayıcı" width="900" />

</div>

<br />

AppRecch, **%100 yerel çalışan ve aracı sunucu kullanmayan** bir yayın yöneticisidir. Derleme klasörünüzü bağlayın ve `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa` ve `.msix` paketlerini **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore ve RuStore** mağazalarına tek akıştan yayınlayın.

---

## Öne Çıkanlar

- **Mac, Xcode veya Apple Transporter olmadan Windows / Linux'tan iOS `.ipa` yükleme**: App Store Connect'e doğrudan parçalı yükleme, otomatik sürüm güncelleme ve incelemeye gönderme; ayrıca Apple sertifikaları, Bundle ID ve profil yönetimi.
- **14+ küresel ve Çin mağazası tek panoda**: Canlı sürümleri, inceleme durumlarını ve reddedilme nedenlerini anlık izleyin.
- **3 adımlı yayın sihirbazı ve gönderim öncesi kontroller**: Otomatik paket tarama, incelemedeki mağazaları atlama, imza/metin doğrulama ve gerçek zamanlı yükleme ilerlemesi.
- **Mağaza metinleri, ekran görüntüleri ve imza kasası**: Çevrimiçi ve yerel içerikleri karşılaştırıp senkronize edin; Android, HarmonyOS ve Apple sertifikalarını yerelde yönetin.
- **Yerel şifreli dışa aktarma ve geri yükleme (.age dosyası)**  Şifreli arşiv uygulamaları, medyayı, geçmişi, imzaları, mağaza ve bildirim kimlik bilgilerini ve eski mini program verilerini içerir. Ortam değişkenleri, bulut anahtarları ve kurulum paketleri hariçtir. [0.1.16](../upgrade-0.1.16.md#english)
- **Masaüstü + CLI (`--json`) + MCP sunucusu**: Claude Code, Codex, Gemini CLI ve Cursor ile doğrudan çalışır.

---

## Desteklenen Mağazalar

Resmi mağaza API sınırlarına göre şeffaf destek:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (salt okunur)

---

## Gizlilik ve ağ

Çevrimiçi işlemler seçilen hizmete doğrudan bağlanır. AppRecch ekibi kimlik bilgilerinizi barındırmaz.

**Anonim kullanıcı sayımı (v0.1.25+)** · İlk kullanımda bu bilgisayar bir Mac, Windows veya Linux kullanıcısı olarak yalnızca bir kez sayılır. Toplamlar Ayarlar → Hakkında bölümünde ve GitHub’da herkese açıktır. Uygulama GitHub’a tek bir istek gönderir ve sayımı GitHub yapar. Dosya kaydedilmez, cihaz kimliği, hesap, uygulama veya mağaza bilgisi gönderilmez. Varsayılan olarak açıktır. Sayılmadan önce Ayarlar → Gizlilik ve ağ bölümünden kapatabilirsiniz. Yapılmış sayım geri alınamaz. [Gizlilik ve ağ](../privacy.md#anonymous-user-count)

**v0.1.25** · Yapay zekâ aracınızdan isteyerek yayımlayın: “AppRecch ile yeni sürümü tüm mağazalarda yayımla.” Yapay zekâ önce her mağazanın sürümünü, sürüm notlarını ve sorunlarını gösterir, yalnızca siz onayladıktan sonra yükler. Daha önce bağladıysanız, yapay zekâ araçları sayfasında komut satırı aracını güncelleyip aracı yeniden başlatın. Yeni herkese açık, anonim kullanıcı sayımı: her bilgisayar ilk kullanımda bir kez Mac, Windows veya Linux olarak sayılır. Toplamlar Ayarlar → Hakkında bölümündedir. Varsayılan olarak açıktır, sayılmadan önce Ayarlar → Gizlilik ve ağ bölümünden kapatılabilir. Mağaza kuralı hatırlatmaları üstteki zile taşındı ve kendi listesi var. Kenar çubuğu ve Hakkında GitHub projesine bağlantı içerir.

**v0.1.24** · “Mağaza kayıtları” bölümünde yeni “Yalnızca sayfayı güncelle” sekmesi var: yayındaki uygulamanın metnini, simgesini ve ekran görüntülerini değiştirip yeni sürüm olmadan incelemeye gönderin. Huawei (HarmonyOS, Android ve küresel), Honor, Xiaomi, OPPO, Meizu, Google Play ve Samsung desteklenir. Amazon ve Microsoft’ta yalnızca metin değişir. Göndermeden önce önizleme ve onay vardır. İncelemede içerik veya yayımlanmamış yeni sürüm varsa işlem durur. Mini program yönetimi kaldırıldı. Kayıtlı mini program verileri bu bilgisayarda kalır.

**v0.1.23** · Gösterge paneli ve gönderim öncesi kontrol, uygulamanızı etkileyen yeni App Store ve Google Play kurallarını kalan gün, yapılacaklar ve resmî sayfayla birlikte gösterir. AppRecch açıkken 30, 14, 7, 3 ve 1 gün önce ve son gün sistem bildirimi gelir. Bildirimleri kapatabilirsiniz. Hatırlatmalar yayını engellemez. Her birini tamamlandı veya geçerli değil olarak işaretleyin.

**v0.1.22** · Yedekleme ve geri yükleme sayfasında hep devre dışı olan dışa aktarma düğmesi artık çalışıyor. Dışa aktarma ve geri yükleme ayrıldı; yalnızca geçerli müşteriyi kapsadıkları belirtiliyor ve sonuç düğmenin altında gösteriliyor. Ayarlar artık genel seçeneklerden şifreleme ve sürüm bilgilerine kadar beş sekmeye ayrıldı. Gizlilik ve ağ anahtarları değiştirildiği anda kaydedilir.

**v0.1.20** · Yapay zekâ araçları sayfasında mini program ayarlarını önizleyip onaylamak için örnek komutlar bulabilirsiniz. WeChat geliştirme sürümü yüklemelerini proje bazında açın ve her yüklemeyi onaylayın. Yerel geçmişi görüntüleyin, inceleme ve yayın için WeChat’i açın. Ülke veya bölgeye göre App Store durumunu kontrol edin. Bildirim konsolu bağlantıları düzeltildi. Yenilikleri tekrar görmek için sürüm numarasına tıklayın.

**v0.1.19** · [Alan adları ve sertifikalar](../domains.md) · [App Store · Bu sürümü yayımla](../apple-release.md) · [Gizlilik ve ağ](../privacy.md) · [Çevrimdışı paket denetimi](../store-release-audit.md)

Mağaza kimlik bilgilerini yalnızca bu oturumda kullanın veya bu bilgisayara kaydedin. Önce yedek alın. Tüm müşterilerin kayıtlı kimlik bilgilerini, inceleme verilerini ve yönetilen imza dosyalarını en az 12 karakterlik parolayla şifreleyin. Harici asıllar ve eski yedekler değişmez. Kaybolan parola kurtarılamaz.

---

## Hızlı Başlangıç

> [Resmî sürümü](https://github.com/happydigua/AppRecch/releases/latest) ve masaüstü ayarlarından yükleyebileceğiniz CLI aracını kullanın. Aşağıdaki derleme adımları yalnızca doğrulama içindir.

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
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Lisans

v0.1.17 sürümünden itibaren [ücretsiz kullanım ve kaynak kodu inceleme lisansı (İngilizce ve Çince)](../../LICENSE) geçerlidir. v0.1.16 ve daha önce yayımlanan sürümler [önceki lisanslarını](../licenses/LICENSE-through-v0.1.16.txt) korur.

Bireyler ve şirketler resmî sürümü kendi ticari uygulamalarını yayımlamak ve bakımını yapmak için ücretsiz kullanabilir. Müşterilerinin izniyle bu hizmetleri onlar adına ücret karşılığında da sunabilirler. Gelir paylaşımı gerekmez.

Kaynak kodu yalnızca doğrulama amacıyla inceleyebilir, klonlayabilir, derleyebilir ve test edebilirsiniz. Değişiklik yapmak, başka bir marka altında yayımlamak, yeniden dağıtmak, satmak, başka bir ürüne eklemek veya üçüncü taraflara çevrimiçi bir hizmet üzerinden doğrudan erişim sağlamak için ücret alınmasa bile önceden yazılı izin gerekir.
