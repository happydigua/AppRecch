<div align="center">

# AppRecch

**iOS-`.ipa` ohne Mac direkt von Windows & Linux in den App Store hochladen — One-Stop-Publishing für 14+ globale & chinesische App-Stores.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: Nutzer bisher](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: Nutzer bisher](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: Nutzer bisher](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · **🇩🇪 Deutsch** · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Lokaler Multi-Store App-Publisher" width="900" />

</div>

<br />

AppRecch ist ein **100 % lokaler Release-Manager ohne Vermittlungsserver**. Verknüpfen Sie Ihren Build-Ordner und veröffentlichen Sie `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa` und `.msix` in einer einzigen Pipeline für **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore und RuStore**.

---

## Highlights

- **iOS-`.ipa` ohne Mac, Xcode oder Apple Transporter hochladen (Windows / Linux / macOS)**: Chunked Upload direkt an App Store Connect inklusive Status-Polling, Versions-Update und Einreichung sowie Verwaltung von Apple-Zertifikaten, Bundle IDs und Provisioning Profiles.
- **14+ globale & chinesische App-Stores in einem Dashboard**: Live-Status, Review-Fortschritt und Ablehnungsgründe für App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung, Microsoft, Amazon und RuStore.
- **3-Schritte-Release-Pipeline mit lokalen Vorabprüfungen**: Automatisches Scannen neuer Builds, Erkennung laufender Reviews, lokale Prüfung von Paketnamen, Signatur-Fingerabdrücken und Store-Texten sowie Echtzeit-Upload-Fortschritt.
- **Store-Metadaten, Screenshots & Signaturschlüssel zentral verwalten**: Online- und lokale Texte/Screenshots vergleichen, Größen automatisch anpassen und Android-/HarmonyOS-/Apple-Zertifikate lokal verwalten.
- **Lokaler verschlüsselter Export & Wiederherstellung (.age-Datei)**  Das verschlüsselte Archiv enthält Apps, Medien, Verlauf, Signaturen sowie Store- und Push-Zugangsdaten und ältere Mini-App-Daten. Umgebungsvariablen, Cloud-Schlüssel und Installationspakete sind ausgeschlossen. [0.1.16](../upgrade-0.1.16.md#english)
- **Desktop-App + CLI (`--json`) + MCP-Server**: Nahtlose Integration in CI-Workflows sowie KI-Coding-Tools wie Claude Code, Codex, Gemini CLI und Cursor.

---

## Unterstützte Stores

Ehrliche Unterstützung entlang der offiziellen Store-APIs:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (Nur Lesen)

---

## Datenschutz und Netzwerk

Onlineaktionen verbinden sich direkt mit dem gewählten Dienst. Das AppRecch-Team verwahrt keine Zugangsdaten.

**Anonyme Nutzerzählung (v0.1.25+)** · Bei der ersten Nutzung wird dieser Computer einmalig als Mac-, Windows- oder Linux-Nutzer gezählt, danach nie wieder. Die Summen sind unter Einstellungen → Über und auf GitHub öffentlich. Die App sendet eine einzige Anfrage an GitHub, und GitHub zählt. Sie speichert keine Datei und sendet weder Gerätekennung noch Konto-, App- oder Store-Daten. Die Zählung ist standardmäßig an. Vor dem Zählen kannst du sie unter Einstellungen → Datenschutz und Netzwerk ausschalten. Eine erfolgte Zählung lässt sich nicht zurücknehmen. [Datenschutz und Netzwerk](../privacy.md#anonymous-user-count)

**v0.1.25** · Veröffentliche direkt aus deinem KI-Tool: „Veröffentliche die neue Version mit AppRecch in allen Stores.“ Die KI zeigt zuerst Version, Versionshinweise und Probleme je Store und lädt erst nach deiner Zustimmung hoch. Falls schon verbunden: Aktualisiere das Befehlszeilentool auf der Seite für KI-Tools und starte das KI-Tool neu. Neue öffentliche, anonyme Nutzerzählung: Jeder Computer wird bei der ersten Nutzung einmal als Mac, Windows oder Linux gezählt. Die Summen stehen unter Einstellungen → Über. Sie ist standardmäßig an und lässt sich vor dem Zählen unter Einstellungen → Datenschutz und Netzwerk ausschalten. Hinweise zu Store-Regeln sind jetzt oben unter der Glocke mit eigener Liste. Seitenleiste und Über verlinken das GitHub-Projekt.

**v0.1.24** · Unter „Store-Einträge“ gibt es den neuen Tab „Nur Eintrag aktualisieren“: Text, Symbol und Screenshots einer veröffentlichten App ändern und ohne neue Version zur Prüfung einreichen. Verfügbar für Huawei (HarmonyOS, Android und global), Honor, Xiaomi, OPPO, Meizu, Google Play und Samsung. Bei Amazon und Microsoft nur Text. Vor dem Senden gibt es Vorschau und Bestätigung. Bei laufender Prüfung oder einer unveröffentlichten neuen Version wird abgebrochen. Die Verwaltung von Mini-Programmen wurde entfernt. Gespeicherte Daten dazu bleiben auf diesem Computer.

**v0.1.23** · Dashboard und Prüfung vor der Einreichung zeigen neue Regeln von App Store und Google Play, die Ihre App betreffen, mit verbleibenden Tagen, nötigen Schritten und offizieller Seite. Solange AppRecch geöffnet ist, erscheinen 30, 14, 7, 3 und 1 Tag vorher sowie am Stichtag Systembenachrichtigungen. Sie lassen sich abschalten. Erinnerungen blockieren keine Veröffentlichung. Markieren Sie sie als erledigt oder nicht zutreffend.

**v0.1.22** · Die Export-Schaltfläche unter „Backup & Wiederherstellung“ funktioniert wieder; sie war immer deaktiviert. Export und Wiederherstellung sind jetzt getrennt, gelten erkennbar nur für den aktuellen Mandanten und zeigen Ergebnisse unter der Schaltfläche. Die Einstellungen sind jetzt auf fünf Tabs verteilt, von allgemeinen Optionen bis zu Verschlüsselung und Versionsangaben. Schalter für Datenschutz und Netzwerk werden sofort gespeichert.

**v0.1.20** · Die Seite für KI-Tools bietet kopierbare Beispiele zur Vorschau und Bestätigung der Mini-Programm-Einstellungen. WeChat-Entwicklungsversionen pro Projekt freischalten und jeden Upload bestätigen. Den lokalen Verlauf ansehen und WeChat für Prüfung und Veröffentlichung öffnen. App Store-Verfügbarkeit nach Land oder Region prüfen. Links zu Push-Konsolen funktionieren wieder. Ein Klick auf die Versionsnummer zeigt die Änderungen.

**v0.1.19** · [Domains & Zertifikate](../domains.md) · [App Store · Diese Version freigeben](../apple-release.md) · [Datenschutz und Netzwerk](../privacy.md) · [Offline-Paketprüfung](../store-release-audit.md)

Zugangsdaten für Stores nur in dieser Sitzung verwenden oder lokal speichern. Zuerst sichern. Eine Passphrase ab 12 Zeichen verschlüsselt Zugangsdaten, Prüfinformationen und verwaltete Signaturdateien aller Kunden. Externe Originale und alte Sicherungen bleiben unverändert. Verlorene Passphrasen sind nicht wiederherstellbar.

---

## Schnellstart

> Verwenden Sie die [offizielle Version](https://github.com/happydigua/AppRecch/releases/latest) und die mitgelieferte CLI aus den Desktop-Einstellungen. Die folgenden Schritte zum Kompilieren dienen nur der Überprüfung.

Benötigt [Rust](https://rustup.rs) 1.92+ sowie die Tauri-2-Systemabhängigkeiten.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## KI-Tools verbinden (MCP)

```bash
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Lizenz

Ab v0.1.17 gilt die [Lizenz für kostenfreie Nutzung und Quellcodeprüfung (Englisch und Chinesisch)](../../LICENSE). Für Veröffentlichungen bis einschließlich v0.1.16 gilt die [bisherige Lizenz](../licenses/LICENSE-through-v0.1.16.txt).

Privatpersonen und Unternehmen dürfen die offizielle Version kostenlos zur Veröffentlichung und Pflege eigener kommerzieller Apps verwenden. Mit Zustimmung ihrer Kunden dürfen sie diese Leistungen auch gegen Entgelt erbringen. Eine Umsatzbeteiligung fällt nicht an.

Sie dürfen den Quellcode zur Prüfung einsehen, klonen, kompilieren und testen. Änderungen, Veröffentlichung unter anderer Marke, Weitergabe, Weiterverkauf, Einbindung in andere Produkte und gehostete Dienste mit direktem Zugriff für Dritte erfordern auch bei unentgeltlicher Bereitstellung eine vorherige schriftliche Genehmigung.
