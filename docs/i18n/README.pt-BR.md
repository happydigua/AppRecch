<div align="center">

# AppRecch

**Envie iOS `.ipa` para a App Store pelo Windows e Linux sem Mac — publicação unificada para 14+ lojas globais e chinesas e mini programas.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · **🇧🇷 Português** · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero-pt-BR.jpg" alt="AppRecch — Publicador multi-lojas local-first" width="900" />

</div>

<br />

AppRecch é um gerenciador de lançamentos **100% local e sem servidores intermediários**. Aponte para a pasta de builds do seu app e publique pacotes `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa` e `.msix` para Huawei (Android, HarmonyOS, Global), Honor, Xiaomi, OPPO, vivo, App Store, Mac App Store, Google Play, Samsung Galaxy Store, Microsoft Store, Amazon Appstore e RuStore em um único fluxo.

---

## Destaques

- **Envie `.ipa` para a App Store sem Xcode nem Transporter — no Windows, macOS e Linux.** Usa a Build Uploads REST API da Apple para upload em partes direto ao App Store Connect, acompanhando o processamento na nuvem, atualizando rascunhos, vinculando o build e enviando para revisão.
- **Assistente de Publicação em 3 Etapas com Telemetria em Tempo Real.**
  1. **Pacotes e Lojas**: Defina uma pasta fixa de builds por app; o AppRecch detecta novos pacotes, vincula automaticamente às lojas selecionadas, sinaliza lojas que já têm versão em revisão e marca apenas os pacotes necessários.
  2. **Pré-verificação e Configuração**: Valida regras por loja (pacote, código de versão, assinatura, descrição curta, mídia), reutiliza automaticamente URLs de política de privacidade entre lojas (ex.: Xiaomi) e sincroniza ícones e capturas de tela.
  3. **Prévia e Pipeline de Envio**: Simula todas as chamadas de API antes de enviar. Durante o upload, exibe porcentagem real por byte e velocidade em `MB/s`; lojas concluídas recolhem automaticamente em uma linha com recibo persistido e cópia em um clique.
- **Cofre de Assinaturas e Certificados Multiplataforma.** Gerencie keystores Android (`.jks`, `.keystore`, `.p12`), arquivos HarmonyOS (`.p12`, `.cer`, `.p7b`) e certificados, Bundle IDs, dispositivos e perfis da Apple via App Store Connect API.
- **Textos e Mídia Unificados.** Puxe metadados e capturas das lojas, compare com sua pasta local, valide dimensões por loja e envie atualizações junto com o lançamento.
- **Desktop + CLI + MCP em um Único Núcleo Rust.** App Tauri 2, CLI `apprecch` com `--json` para CI e servidor MCP via stdio para agentes de código com IA.
- **Exportação e restauração local criptografada (arquivo .age)**  O backup criptografado inclui apps, mídia, histórico, assinaturas e credenciais de lojas, push e miniprogramas. Exclui variáveis de ambiente, chaves da nuvem e instaladores. [0.1.16](../upgrade-0.1.16.md#english)
- **Interface Multilíngue.** Paridade completa em **English**, **简体中文**, **한국어** e **Português (Brasil)**.

---

## Lojas Suportadas

| Loja | Plataforma | Status e Motivo | Upload e Envio | Textos / Mídia | Observações |
| --- | --- | :---: | :---: | :---: | --- |
| **App Store** | iOS | Sim | Sim (`.ipa`) | Sim | Build Uploads API (sem Transporter); gestão de certificados e perfis |
| **Mac App Store** | macOS | Sim | Sim (`.pkg`) | Sim | Compartilha a chave do App Store Connect |
| **Google Play** | Android | Sim | Sim (`.apk` / `.aab`) | Sim | Service Account JSON |
| **Huawei AppGallery (CN)** | Android | Sim | Sim (`.apk` / `.aab`) | Sim | Publishing API v2 |
| **Huawei HarmonyOS** | HarmonyOS | Sim | Sim (`.app`) | Sim | Mesmas credenciais AGC |
| **Huawei AppGallery (Global)** | Android | Sim | Sim (`.apk` / `.aab`) | Sim | Mesmas credenciais AGC |
| **Honor** | Android | Sim | Sim (`.apk`) | Sim | Honor Publishing API |
| **Xiaomi** | Android | Inferido* | Sim (`.apk`) | Ícone + URL de privacidade automática | *`/dev/query` da Xiaomi não retorna status de revisão; inferido pelo histórico local |
| **OPPO** | Android | Sim | Sim (`.apk`) | Ícone e capturas | OPPO Publishing API |
| **vivo** | Android | Sim | Sim (`.apk`) | Mídia via console | vivo Publishing API |
| **Samsung Galaxy Store** | Android | Sim | Sim (`.apk`) | — | Seller Portal API |
| **Amazon Appstore** | Android | Sim | Sim (`.apk`) | — | App Submission API |
| **Microsoft Store** | Windows | Sim | Sim (`.msix` / `.msixbundle` / `.appx`) | — | Store Submission API |
| **RuStore** | Android | Sim | Sim (`.apk`) | — | RuStore Public API |
| **Tencent MyApp** | Android | Somente leitura | — | — | Adaptador pronto; aguardando verificação com conta real |
| **ONE store / GetApps Global** | Android | — | — | — | Sem API pública de publicação |

---

## Início Rápido

> Use a [versão oficial](https://github.com/happydigua/AppRecch/releases/latest) e a CLI incluída nas configurações do aplicativo para desktop. As instruções de compilação abaixo servem apenas para verificação.

Requer [Rust](https://rustup.rs) 1.92+. No macOS instale o Xcode CLI (`xcode-select --install`); no Linux instale os [pré-requisitos do Tauri 2](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch

# Executar o app desktop
cargo run -p apprecch-desktop

# Executar a CLI
cargo run -p apprecch-cli -- stores --json
cargo test --workspace
```

Para gerar instaladores (`.dmg`, `.msi`, `.AppImage`):

```bash
cargo install tauri-cli --version "^2"
cd crates/desktop && cargo tauri build
```

## Ferramentas de IA (MCP)

```bash
claude mcp add apprecch -- apprecch mcp              # Claude Code
codex mcp add apprecch -- apprecch mcp               # Codex
gemini mcp add -s user apprecch apprecch mcp         # Gemini CLI
```

No Cursor, Windsurf, Trae, Kiro ou CodeBuddy, adicione à configuração MCP:

```json
{ "mcpServers": { "apprecch": { "command": "apprecch", "args": ["mcp"] } } }
```

## Feedback e Licença

- **Issues são bem-vindas**: bugs, mudanças de regras das lojas, motivos de rejeição e pedidos de novas lojas. Este repositório não aceita pull requests externos para manter o licenciamento simples.

A partir da v0.1.17, aplica-se a [licença de uso gratuito e revisão do código (inglês e chinês)](../../LICENSE). As versões lançadas até a v0.1.16, inclusive, mantêm a [licença original](../licenses/LICENSE-through-v0.1.16.txt).

Pessoas físicas e empresas podem usar a versão oficial gratuitamente para publicar e manter seus próprios aplicativos comerciais. Com autorização dos clientes, também podem cobrar pela publicação e manutenção dos aplicativos deles. Não há participação na receita.

É permitido consultar, clonar, compilar e testar o código apenas para verificação. Modificar, publicar com outra marca, redistribuir, revender, integrar o AppRecch a outros produtos ou oferecer acesso direto a terceiros por um serviço hospedado exige autorização prévia por escrito, mesmo sem cobrança.
