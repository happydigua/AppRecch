<div align="center">

# AppRecch

**Envoyez vos `.ipa` iOS sur l'App Store depuis Windows et Linux sans Mac — publication tout-en-un vers 14+ boutiques mondiales & chinoises.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: Utilisateurs à ce jour](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: Utilisateurs à ce jour](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: Utilisateurs à ce jour](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · **🇫🇷 Français** · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Outil local de publication multi-stores" width="900" />

</div>

<br />

AppRecch est un gestionnaire de publication **100 % local et sans serveur intermédiaire**. Associez votre dossier de build pour déployer `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa` et `.msix` vers **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore et RuStore**.

---

## Points forts

- **Envoi direct de `.ipa` iOS depuis Windows / Linux sans Mac ni Apple Transporter** : téléversement par morceaux vers App Store Connect, suivi du traitement, mise à jour de version et soumission, plus gestion des certificats, Bundle IDs et profils Apple.
- **14+ boutiques mondiales et chinoises dans un tableau de bord unique** : suivi en temps réel des versions en ligne, validations et motifs de refus.
- **Assistant de publication en 3 étapes + vérifications locales** : détection des nouveaux paquets, exclusion automatique des boutiques déjà en cours de validation, contrôles de signature/métadonnées et progression réelle en temps réel.
- **Fiches boutique, captures d'écran et certificats centralisés** : synchronisation des textes et visuels avec adaptation aux formats exigés, et coffre local pour clés Android, HarmonyOS et Apple.
- **Export et restauration locale chiffrée (fichier .age)**  L’archive chiffrée inclut les applications, médias, historique, signatures et accès aux boutiques et notifications, ainsi que les anciennes données de mini-applications. Variables d’environnement, clés cloud et paquets sont exclus. [0.1.16](../upgrade-0.1.16.md#english)
- **Application de bureau + CLI (`--json`) + serveur MCP** : prêt pour Claude Code, Codex, Gemini CLI et Cursor.

---

## Boutiques prises en charge

Prise en charge transparente basée sur les API officielles :

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (lecture seule)

---

## Confidentialité et réseau

Les opérations en ligne contactent directement le service choisi. L’équipe AppRecch n’héberge pas vos identifiants.

**Comptage anonyme des utilisateurs (v0.1.25+)** · À la première utilisation, cet ordinateur est compté une seule fois comme utilisateur Mac, Windows ou Linux. Les totaux sont publics dans Paramètres → À propos et sur GitHub. L’app envoie une seule requête à GitHub, qui fait le décompte. Elle n’enregistre aucun fichier et n’envoie aucun identifiant d’appareil ni aucune donnée de compte, d’app ou de store. Ce comptage est activé par défaut. Vous pouvez le désactiver dans Paramètres → Confidentialité et réseau avant d’être compté. Un décompte déjà fait ne peut pas être annulé. [Confidentialité et réseau](../privacy.md#anonymous-user-count)

**v0.1.25** · Publiez depuis votre outil d’IA en le demandant : « Utilise AppRecch pour publier la nouvelle version sur tous les stores. » L’IA présente d’abord la version, les notes et les problèmes de chaque store, puis n’envoie qu’après votre accord. Si l’outil était déjà connecté, mettez à jour l’outil en ligne de commande sur la page des outils d’IA, puis redémarrez l’outil d’IA. Nouveau comptage public et anonyme des utilisateurs : chaque ordinateur est compté une fois, à la première utilisation, comme Mac, Windows ou Linux. Les totaux sont dans Paramètres → À propos. Il est activé par défaut et peut être désactivé dans Paramètres → Confidentialité et réseau avant le décompte. Les rappels de règles des stores passent dans une cloche en haut, avec leur propre liste. La barre latérale et À propos renvoient au projet GitHub.

**v0.1.24** · « Fiches stores » propose un nouvel onglet « Mettre à jour la fiche seule » : modifiez le texte, l’icône et les captures d’une app publiée, puis envoyez-les en validation sans nouvelle version. Disponible pour Huawei (HarmonyOS, Android et international), Honor, Xiaomi, OPPO, Meizu, Google Play et Samsung. Texte uniquement pour Amazon et Microsoft. Aperçu et confirmation avant tout envoi. L’opération s’arrête si un contenu est en cours de validation ou si une nouvelle version n’est pas encore publiée. La gestion des mini-programmes est supprimée. Leurs données enregistrées restent sur cet ordinateur.

**v0.1.23** · Le tableau de bord et le contrôle avant soumission affichent les nouvelles règles de l’App Store et de Google Play qui concernent chaque app, avec les jours restants, la marche à suivre et la page officielle. Quand AppRecch est ouvert, des notifications système arrivent 30, 14, 7, 3 et 1 jours avant, puis le jour même. Vous pouvez les désactiver. Les rappels ne bloquent jamais une publication. Marquez-les comme traités ou non concernés.

**v0.1.22** · Le bouton d’export de la page Sauvegarde et restauration fonctionne à nouveau ; il était toujours désactivé. L’export et la restauration sont séparés, précisent qu’ils concernent uniquement le client actuel et affichent le résultat sous le bouton. Les réglages sont désormais répartis en cinq onglets, des options générales au chiffrement et à la version. Les interrupteurs de confidentialité et de réseau sont enregistrés immédiatement.

**v0.1.20** · La page des outils d’IA propose des exemples à copier pour vérifier et confirmer les réglages des mini-programmes. Activez les envois de développement WeChat par projet et confirmez chaque envoi. Consultez l’historique local et ouvrez WeChat pour la validation et la publication. Vérifiez la disponibilité sur l’App Store par pays ou région. Les liens des consoles de notifications ont été corrigés. Cliquez sur la version pour relire les nouveautés.

**v0.1.19** · [Domaines et certificats](../domains.md) · [App Store · Publier cette version](../apple-release.md) · [Confidentialité et réseau](../privacy.md) · [Contrôle de paquet hors ligne](../store-release-audit.md)

Utilisez les identifiants des boutiques pour cette session ou enregistrez-les sur cet ordinateur. Sauvegardez d’abord. Une phrase de 12 caractères minimum chiffre les identifiants, les données de validation et les fichiers de signature gérés de tous les clients. Les originaux externes et les anciennes sauvegardes restent inchangés. Toute phrase perdue est irrécupérable.

---

## Démarrage rapide

> Utilisez la [version officielle](https://github.com/happydigua/AppRecch/releases/latest) et la CLI fournie dans les paramètres de l’application de bureau. Les étapes de compilation ci-dessous servent uniquement à la vérification.

Nécessite [Rust](https://rustup.rs) 1.92+ et les prérequis système Tauri 2.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## Connexion aux outils IA (MCP)

```bash
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Licence

Depuis la v0.1.17, la [licence d’utilisation gratuite et d’examen du code (anglais et chinois)](../../LICENSE) s’applique. Les versions publiées jusqu’à la v0.1.16 incluse conservent leur [licence d’origine](../licenses/LICENSE-through-v0.1.16.txt).

Particuliers et entreprises peuvent utiliser gratuitement la version officielle pour publier et maintenir leurs applications commerciales. Avec l’autorisation de leurs clients, ils peuvent aussi leur facturer ces prestations. Aucun partage des revenus n’est exigé.

Vous pouvez consulter, cloner, compiler et tester le code à des fins de vérification uniquement. Toute modification, publication sous une autre marque, redistribution, revente, intégration à un autre produit ou mise à disposition d’un service hébergé permettant un accès direct à des tiers nécessite une autorisation écrite préalable, même à titre gratuit.
