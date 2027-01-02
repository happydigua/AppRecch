<div align="center">

# AppRecch

**Nahrávejte iOS `.ipa` do App Store z Windows a Linuxu bez Macu — jednotná publikace do 14+ globálních a čínských obchodů.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: Uživatelů celkem](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: Uživatelů celkem](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: Uživatelů celkem](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · **🇨🇿 Čeština** · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Lokální nástroj pro publikaci do obchodů s aplikacemi" width="900" />

</div>

<br />

AppRecch je **100% lokální správce vydání bez zprostředkujících serverů**. Propojte složku sestavení a publikujte balíčky `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa` a `.msix` do **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore a RuStore**.

---

## Hlavní přednosti

- **Nahrávání iOS `.ipa` z Windows a Linuxu bez Macu a Apple Transporteru**: přímý upload do App Store Connect, sledování zpracování, odeslání ke schválení a správa Apple certifikátů, Bundle ID a profilů.
- **14+ globálních a čínských obchodů na jednom přehledu**: aktuální verze, stav schvalování a důvody zamítnutí v reálném čase.
- **3krokový průvodce vydáním a lokální předkontroly**: automatické vyhledání nových balíčků, ochrana proti kolizi probíhajícího schvalování, kontrola podpisů a průběh nahrávání v reálném čase.
- **Jednotná správa popisů, snímků obrazovky a podpisových klíčů**: synchronizace textů a obrázků s automatickým přizpůsobením rozměrů a lokální trezor certifikátů Android, HarmonyOS a Apple.
- **Lokální šifrovaný export a obnovení (soubor .age)**  Šifrovaná záloha zahrnuje aplikace, média, historii, podpisy a přístupy k obchodům a push i starší data miniaplikací. Neobsahuje proměnné prostředí, cloudové klíče ani instalační balíčky. [0.1.16](../upgrade-0.1.16.md#english)
- **Desktop + CLI (`--json`) + MCP server**: připraveno pro Claude Code, Codex, Gemini CLI a Cursor.

---

## Podporované obchody

Transparentní podpora podle oficiálních API:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (pouze čtení)

---

## Soukromí a síť

Online operace se připojují přímo ke zvolené službě. Tým AppRecch vaše přihlašovací údaje neuchovává.

**Anonymní počítání uživatelů (v0.1.25+)** · Při prvním použití se tento počítač jednou započítá jako uživatel systému Mac, Windows nebo Linux. Součty jsou veřejné v Nastavení → O aplikaci a na GitHubu. Aplikace odešle na GitHub jediný požadavek a počítá GitHub. Neukládá žádný soubor a neodesílá identifikátor zařízení ani údaje o účtech, aplikacích či obchodech. Počítání je ve výchozím stavu zapnuté. Před započítáním je můžete vypnout v Nastavení → Soukromí a síť. Provedené započítání nelze vzít zpět. [Soukromí a síť](../privacy.md#anonymous-user-count)

**v0.1.25** · Vydávejte ze svého nástroje AI pouhým požádáním: „Použij AppRecch a vydej novou verzi ve všech obchodech.“ AI nejprve ukáže verzi, poznámky k vydání a problémy u každého obchodu a nahraje až po vašem souhlasu. Pokud už je nástroj připojený, aktualizujte nástroj příkazového řádku na stránce nástrojů AI a nástroj AI restartujte. Nové veřejné anonymní počítání uživatelů: každý počítač se započítá jednou, při prvním použití, jako Mac, Windows nebo Linux. Součty najdete v Nastavení → O aplikaci. Ve výchozím stavu je zapnuté a před započítáním je lze vypnout v Nastavení → Soukromí a síť. Připomínky pravidel obchodů jsou nově pod zvonkem nahoře s vlastním seznamem. Postranní panel a O aplikaci odkazují na projekt na GitHubu.

**v0.1.24** · V části „Karty v obchodech“ je nová záložka „Jen záznam v obchodě“: změňte text, ikonu a snímky obrazovky vydané aplikace a odešlete je ke kontrole bez nové verze. Funguje pro Huawei (HarmonyOS, Android a globální), Honor, Xiaomi, OPPO, Meizu, Google Play a Samsung. U Amazonu a Microsoftu jen text. Před odesláním je náhled a potvrzení. Odeslání se zastaví, pokud něco čeká na kontrolu nebo existuje nevydaná nová verze. Správa miniprogramů byla odstraněna. Uložená data zůstávají v tomto počítači.

**v0.1.23** · Přehled a kontrola před odesláním zobrazují nová pravidla App Store a Google Play, která se týkají aplikace, se zbývajícími dny, postupem a oficiální stránkou. Když je AppRecch otevřený, systémová oznámení přijdou 30, 14, 7, 3 a 1 den předem a v den termínu. Lze je vypnout. Připomínky nikdy neblokují vydání. Označte je jako hotové nebo netýkající se.

**v0.1.22** · Tlačítko exportu na stránce Záloha a obnovení opět funguje; dříve bylo vždy neaktivní. Export a obnovení jsou oddělené, uvádějí, že se týkají jen aktuálního klienta, a výsledek ukazují pod tlačítkem. Nastavení je nově rozdělené do pěti karet, od obecných voleb po šifrování a informace o verzi. Přepínače soukromí a sítě se ukládají okamžitě.

**v0.1.20** · Stránka nástrojů AI obsahuje příklady pro kontrolu a potvrzení nastavení miniaplikací. Nahrávání vývojových verzí WeChat zapněte pro každý projekt a každé nahrání potvrďte. Prohlédněte si místní historii a otevřete WeChat pro kontrolu a vydání. Zkontrolujte dostupnost v App Store podle země nebo oblasti. Odkazy na konzole oznámení opět fungují. Kliknutím na verzi znovu zobrazíte novinky.

**v0.1.19** · [Domény a certifikáty](../domains.md) · [App Store · Vydat tuto verzi](../apple-release.md) · [Soukromí a síť](../privacy.md) · [Kontrola balíčku offline](../store-release-audit.md)

Přihlašovací údaje k obchodům použijte jen pro tuto relaci nebo je uložte do počítače. Nejprve vytvořte zálohu. Heslo s alespoň 12 znaky zašifruje uložené přihlašovací údaje, podklady ke kontrole a spravované podpisové soubory všech klientů. Externí originály a starší zálohy zůstanou beze změny. Ztracené heslo nelze obnovit.

---

## Rychlý start

> Použijte [oficiální vydání](https://github.com/happydigua/AppRecch/releases/latest) a přiložený nástroj CLI, který lze nainstalovat v nastavení aplikace. Následující postup sestavení slouží pouze k ověření.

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
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Licence

Od verze v0.1.17 platí [licence pro bezplatné používání a kontrolu zdrojového kódu (anglicky a čínsky)](../../LICENSE). Pro vydání do v0.1.16 včetně zůstává v platnosti [původní licence](../licenses/LICENSE-through-v0.1.16.txt).

Jednotlivci i firmy mohou oficiální verzi zdarma používat k vydávání a údržbě vlastních komerčních aplikací. Se souhlasem klientů mohou tyto služby poskytovat i za úplatu. Z příjmů se neodvádí žádný podíl.

Zdrojový kód můžete pro účely ověření prohlížet, klonovat, sestavit a testovat. Úpravy, vydání pod jinou značkou, další šíření, přeprodej, začlenění do jiných produktů či přímé zpřístupnění funkcí třetím stranám prostřednictvím hostované služby vyžadují předchozí písemný souhlas, a to i při bezplatném poskytování.
