<div align="center">

# AppRecch

**Carica `.ipa` iOS su App Store da Windows e Linux senza Mac — pubblicazione unificata su 14+ app store globali e cinesi.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: Utenti finora](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: Utenti finora](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: Utenti finora](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · **🇮🇹 Italiano** · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Strumento locale di pubblicazione multi-store" width="900" />

</div>

<br />

AppRecch è un release manager **100% locale e senza server intermedi**. Collega la cartella di build per pubblicare `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa` e `.msix` su **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore e RuStore**.

---

## Punti di forza

- **Caricamento diretto di `.ipa` iOS da Windows e Linux senza Mac né Apple Transporter**: upload a blocchi su App Store Connect, polling automatico, invio in revisione e gestione di certificati, Bundle ID e profili Apple.
- **14+ store globali e cinesi in un'unica dashboard**: stato in tempo reale, versioni pubblicate e motivi di rifiuto.
- **Flusso di rilascio in 3 passaggi con controlli preventivi**: scansione automatica dei pacchetti, esclusione degli store già in revisione, verifica locale di firme e testi e avanzamento in tempo reale.
- **Schede store, screenshot e certificati in un unico posto**: confronto e sincronizzazione dei metadati con adattamento automatico delle immagini, più cassaforte locale per certificati Android, HarmonyOS e Apple.
- **Esportazione e ripristino locale crittografato (file .age)**  L’archivio cifrato include app, contenuti, cronologia, firme e credenziali per store e push, oltre ai vecchi dati dei mini programmi. Esclude variabili di ambiente, chiavi cloud e pacchetti. [0.1.16](../upgrade-0.1.16.md#english)
- **Desktop + CLI (`--json`) + server MCP**: pronto per Claude Code, Codex, Gemini CLI e Cursor.

---

## Store supportati

Supporto trasparente basato sulle API ufficiali:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (sola lettura)

---

## Privacy e rete

Le operazioni online si collegano direttamente al servizio scelto. Il team di AppRecch non custodisce le tue credenziali.

**Conteggio anonimo degli utenti (v0.1.25+)** · Al primo utilizzo questo computer viene contato una sola volta come utente Mac, Windows o Linux. I totali sono pubblici in Impostazioni → Informazioni e su GitHub. L’app invia una sola richiesta a GitHub, che tiene il conto. Non salva alcun file e non invia identificativi del dispositivo né dati di account, app o store. È attivo per impostazione predefinita. Puoi disattivarlo in Impostazioni → Privacy e rete prima del conteggio. Un conteggio già avvenuto non si può annullare. [Privacy e rete](../privacy.md#anonymous-user-count)

**v0.1.25** · Pubblica dal tuo strumento di IA con una semplice richiesta: «Usa AppRecch per pubblicare la nuova versione su tutti gli store». L’IA mostra prima versione, note e problemi di ogni store e carica solo dopo il tuo consenso. Se lo avevi già collegato, aggiorna lo strumento a riga di comando nella pagina degli strumenti di IA e riavvia lo strumento. Nuovo conteggio pubblico e anonimo degli utenti: ogni computer viene contato una volta, al primo utilizzo, come Mac, Windows o Linux. I totali sono in Impostazioni → Informazioni. È attivo per impostazione predefinita e si può disattivare in Impostazioni → Privacy e rete prima del conteggio. Gli avvisi sulle regole degli store sono ora nella campanella in alto, con un elenco dedicato. La barra laterale e Informazioni rimandano al progetto GitHub.

**v0.1.24** · In «Schede store» c’è la nuova scheda «Aggiorna solo la scheda»: modifica testo, icona e screenshot di un’app pubblicata e inviali alla revisione senza una nuova versione. Disponibile per Huawei (HarmonyOS, Android e globale), Honor, Xiaomi, OPPO, Meizu, Google Play e Samsung. Solo testo per Amazon e Microsoft. Prima dell’invio ci sono anteprima e conferma. Si ferma se qualcosa è in revisione o se esiste una nuova versione non pubblicata. La gestione dei mini programmi è stata rimossa. I dati salvati restano su questo computer.

**v0.1.23** · La dashboard e il controllo prima dell’invio mostrano le nuove regole di App Store e Google Play che riguardano ogni app, con giorni rimanenti, cosa fare e pagina ufficiale. Con AppRecch aperto, le notifiche di sistema arrivano 30, 14, 7, 3 e 1 giorni prima e il giorno stesso. Puoi disattivarle. I promemoria non bloccano mai una pubblicazione. Segnali come fatti o non applicabili.

**v0.1.22** · Il pulsante di esportazione nella pagina Backup e ripristino funziona di nuovo; era sempre disattivato. Esportazione e ripristino sono separati, indicano che riguardano solo il cliente attuale e mostrano il risultato sotto il pulsante. Le impostazioni sono ora divise in cinque schede, dalle opzioni generali alla crittografia e alla versione. Gli interruttori di privacy e rete vengono salvati subito.

**v0.1.20** · La pagina degli strumenti IA include esempi da copiare per verificare e confermare le impostazioni dei mini programmi. Abilita i caricamenti di sviluppo WeChat per progetto e conferma ogni invio. Consulta la cronologia locale e apri WeChat per la revisione e la pubblicazione. Controlla la disponibilità su App Store per paese o area geografica. Ripristinati i link alle console push. Fai clic sulla versione per rileggere le novità.

**v0.1.19** · [Domini e certificati](../domains.md) · [App Store · Pubblica questa versione](../apple-release.md) · [Privacy e rete](../privacy.md) · [Controllo pacchetti offline](../store-release-audit.md)

Usa le credenziali degli store per questa sessione o salvale sul computer. Esegui prima un backup. Usa almeno 12 caratteri per cifrare credenziali, dati di revisione e file di firma gestiti di tutti i clienti. Gli originali esterni e i vecchi backup restano invariati. La frase persa non è recuperabile.

---

## Avvio rapido

> Usa la [versione ufficiale](https://github.com/happydigua/AppRecch/releases/latest) e la CLI inclusa nelle impostazioni dell’app desktop. Le istruzioni per la compilazione servono solo alla verifica.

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
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Licenza

Dalla v0.1.17 si applica la [licenza per l’uso gratuito e l’esame del codice (inglese e cinese)](../../LICENSE). Le versioni pubblicate fino alla v0.1.16 inclusa mantengono la [licenza originale](../licenses/LICENSE-through-v0.1.16.txt).

Privati e aziende possono usare gratuitamente la versione ufficiale per pubblicare e mantenere le proprie app commerciali. Con l’autorizzazione dei clienti possono anche offrire loro questi servizi a pagamento. Non è dovuta alcuna quota dei ricavi.

Puoi esaminare, clonare, compilare e testare il codice solo a fini di verifica. Modifiche, pubblicazione con un altro marchio, ridistribuzione, rivendita, integrazione in altri prodotti o servizi ospitati che consentono l’accesso diretto a terzi richiedono un’autorizzazione scritta preventiva, anche se offerti gratuitamente.
