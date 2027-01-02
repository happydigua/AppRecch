<div align="center">

# AppRecch

**Wysyłaj iOS `.ipa` do App Store z Windows i Linuxa bez Maca — publikacja w jednym miejscu do 14+ globalnych i chińskich sklepów z aplikacjami.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: Użytkownicy łącznie](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: Użytkownicy łącznie](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: Użytkownicy łącznie](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · **🇵🇱 Polski** · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Lokalny wydawca aplikacji do wielu sklepów" width="900" />

</div>

<br />

AppRecch to **w 100% lokalny menedżer wydań bez serwerów pośredniczących**. Wskaż folder kompilacji i publikuj pakiety `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa` i `.msix` w **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore i RuStore**.

---

## Najważniejsze funkcje

- **Wysyłanie iOS `.ipa` z Windows i Linuxa bez Maca i Apple Transporter**: bezpośredni upload do App Store Connect, śledzenie przetwarzania, aktualizacja wersji i wysyłka do recenzji oraz zarządzanie certyfikatami i profilami Apple.
- **14+ globalnych i chińskich sklepów w jednym panelu**: podgląd aktywnych wersji, statusów recenzji i powodów odrzuceń na żywo.
- **3-etapowy kreator publikacji i lokalna walidacja**: skanowanie nowych buildów, pomijanie sklepów w trakcie recenzji, kontrola podpisów i metadanych oraz postęp wysyłania w czasie rzeczywistym.
- **Centralne zarządzanie opisami, zrzutami ekranu i certyfikatami**: porównywanie i synchronizacja zasobów z automatycznym dopasowaniem rozdzielczości oraz lokalny sejf kluczy Android, HarmonyOS i Apple.
- **Lokalny zaszyfrowany eksport i przywracanie (plik .age)**  Zaszyfrowana kopia zawiera aplikacje, media, historię, podpisy oraz dane logowania do sklepów i push, a także starsze dane miniaplikacji. Pomija zmienne środowiskowe, klucze chmury i instalatory. [0.1.16](../upgrade-0.1.16.md#english)
- **Aplikacja desktopowa + CLI (`--json`) + serwer MCP**: gotowe do współpracy z Claude Code, Codex, Gemini CLI i Cursor.

---

## Obsługiwane sklepy

Uczciwe oznaczenie możliwości oficjalnych API:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (tylko odczyt)

---

## Prywatność i sieć

Operacje online łączą się bezpośrednio z wybraną usługą. Zespół AppRecch nie przechowuje danych logowania.

**Anonimowe zliczanie użytkowników (v0.1.25+)** · Przy pierwszym użyciu ten komputer jest zliczany tylko raz jako użytkownik systemu Mac, Windows lub Linux. Sumy są publiczne w Ustawienia → Informacje oraz na GitHubie. Aplikacja wysyła jedno żądanie do GitHuba, który prowadzi licznik. Nie zapisuje żadnego pliku i nie wysyła identyfikatora urządzenia ani danych kont, aplikacji i sklepów. Zliczanie jest domyślnie włączone. Możesz je wyłączyć w Ustawienia → Prywatność i sieć, zanim nastąpi. Wykonanego zliczenia nie można cofnąć. [Prywatność i sieć](../privacy.md#anonymous-user-count)

**v0.1.25** · Publikuj z narzędzia AI, po prostu o to prosząc: „Użyj AppRecch, aby wydać nową wersję we wszystkich sklepach”. AI najpierw pokaże wersję, informacje o wydaniu i problemy dla każdego sklepu, a wyśle dopiero po Twojej zgodzie. Jeśli narzędzie było już połączone, zaktualizuj narzędzie wiersza poleceń na stronie narzędzi AI i uruchom ponownie narzędzie AI. Nowe publiczne, anonimowe zliczanie użytkowników: każdy komputer jest liczony raz, przy pierwszym użyciu, jako Mac, Windows lub Linux. Sumy znajdziesz w Ustawienia → Informacje. Jest domyślnie włączone i można je wyłączyć w Ustawienia → Prywatność i sieć przed zliczeniem. Przypomnienia o zasadach sklepów są teraz pod dzwonkiem u góry, z własną listą. Pasek boczny i Informacje zawierają link do projektu na GitHubie.

**v0.1.24** · W sekcji „Karty sklepów” jest nowa zakładka „Tylko karta aplikacji”: zmień tekst, ikonę i zrzuty ekranu opublikowanej aplikacji i wyślij je do weryfikacji bez nowej wersji. Działa z Huawei (HarmonyOS, Android i wersja globalna), Honor, Xiaomi, OPPO, Meizu, Google Play i Samsung. W Amazon i Microsoft tylko tekst. Przed wysłaniem jest podgląd i potwierdzenie. Wysyłka zatrzymuje się, gdy coś jest w weryfikacji lub istnieje nieopublikowana nowa wersja. Usunięto zarządzanie miniprogramami. Zapisane dane pozostają na tym komputerze.

**v0.1.23** · Pulpit i kontrola przed wysłaniem pokazują nowe zasady App Store i Google Play dotyczące aplikacji, wraz z liczbą pozostałych dni, instrukcją i oficjalną stroną. Gdy AppRecch jest otwarty, powiadomienia systemowe pojawiają się 30, 14, 7, 3 i 1 dzień wcześniej oraz w dniu terminu. Można je wyłączyć. Przypomnienia nie blokują publikacji. Oznacz je jako gotowe lub nie dotyczy.

**v0.1.22** · Przycisk eksportu na stronie kopii zapasowej znów działa; wcześniej był zawsze nieaktywny. Eksport i przywracanie są rozdzielone, dotyczą wyraźnie tylko bieżącego klienta, a wynik pojawia się pod przyciskiem. Ustawienia podzielono na pięć kart: od opcji ogólnych po szyfrowanie i informacje o wersji. Przełączniki prywatności i sieci zapisują się od razu.

**v0.1.20** · Na stronie narzędzi AI znajdziesz przykłady poleceń do sprawdzenia i zatwierdzenia ustawień miniprogramów. Włącz wysyłanie wersji deweloperskich WeChat dla projektu i potwierdzaj każdą wysyłkę. Sprawdź lokalną historię i otwórz WeChat, aby zgłosić wersję do weryfikacji lub ją opublikować. Sprawdź dostępność w App Store według kraju lub regionu. Poprawiono linki do konsol powiadomień. Kliknij numer wersji, aby ponownie przeczytać listę zmian.

**v0.1.19** · [Domeny i certyfikaty](../domains.md) · [App Store · Opublikuj tę wersję](../apple-release.md) · [Prywatność i sieć](../privacy.md) · [Sprawdzanie pakietu offline](../store-release-audit.md)

Użyj danych logowania do sklepów tylko w tej sesji lub zapisz je na komputerze. Najpierw utwórz kopię. Hasło od 12 znaków szyfruje zapisane dane logowania, informacje dla recenzentów i zarządzane pliki podpisów wszystkich klientów. Zewnętrzne oryginały i stare kopie pozostają bez zmian. Utraconego hasła nie można odzyskać.

---

## Szybki start

> Użyj [oficjalnej wersji](https://github.com/happydigua/AppRecch/releases/latest) i dołączonego narzędzia CLI dostępnego w ustawieniach aplikacji. Poniższe instrukcje kompilacji służą wyłącznie do weryfikacji.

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
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Licencja

Od v0.1.17 obowiązuje [licencja na bezpłatne użytkowanie i przegląd kodu (po angielsku i chińsku)](../../LICENSE). Wydania do v0.1.16 włącznie zachowują [pierwotną licencję](../licenses/LICENSE-through-v0.1.16.txt).

Osoby prywatne i firmy mogą bezpłatnie korzystać z oficjalnej wersji do publikowania i utrzymywania własnych aplikacji komercyjnych. Za zgodą klientów mogą też odpłatnie wykonywać te czynności na ich rzecz. Nie trzeba dzielić się przychodami.

Kod można przeglądać, klonować, kompilować i testować w celu weryfikacji. Modyfikowanie, publikowanie pod inną marką, redystrybucja, odsprzedaż, włączanie do innych produktów lub udostępnianie funkcji bezpośrednio osobom trzecim w ramach usługi hostingowej wymaga uprzedniej pisemnej zgody, także w przypadku usług bezpłatnych.
