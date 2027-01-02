<div align="center">

# AppRecch

**Envie iOS `.ipa` para a App Store pelo Windows e Linux sem Mac — publicação unificada para 14+ lojas globais e chinesas.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: Usuários até agora](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: Usuários até agora](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: Usuários até agora](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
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
- **Exportação e restauração local criptografada (arquivo .age)**  O backup criptografado inclui apps, mídia, histórico, assinaturas e credenciais de lojas e push, além de dados antigos de miniprogramas. Exclui variáveis de ambiente, chaves da nuvem e instaladores. [0.1.16](../upgrade-0.1.16.md#english)
- **Interface Multilíngue.** Paridade completa em **English**, **简体中文**, **한국어** e **Português (Brasil)**.

---

## Lojas Suportadas

| Loja | Plataforma | Status e Motivo | Upload e Envio | Textos / Mídia | Observações |
| --- | --- | :---: | :---: | :---: | --- |
| **App Store** | iOS | Apenas status | Sim (`.ipa`) | Sim | Build Uploads API (sem Transporter); gestão de certificados e perfis |
| **Mac App Store** | macOS | Apenas status | Sim (`.pkg`) | Sim | Compartilha a chave do App Store Connect |
| **Google Play** | Android | Apenas status | Sim (`.apk` / `.aab`) | Sim | Service Account JSON |
| **Huawei AppGallery (CN)** | Android | Sim | Sim (`.apk` / `.aab`) | Sim | Publishing API v2 |
| **Huawei HarmonyOS** | HarmonyOS | Sim | Sim (`.app`) | Sim | Mesmas credenciais AGC |
| **Huawei AppGallery (Global)** | Android | Sim | Sim (`.apk` / `.aab`) | Sim | Mesmas credenciais AGC |
| **Honor** | Android | Sim | Sim (`.apk`) | Sim | Honor Publishing API |
| **Xiaomi** | Android | Versão publicada e permissão para atualizar | Sim (`.apk`) | Ícone e capturas | Consulte o resultado no console. A diferença de versão não comprova uma rejeição. |
| **OPPO** | Android | Sim | Sim (`.apk`) | Ícone e capturas | OPPO Publishing API |
| **vivo** | Android | Status, motivo não verificado | Sim (`.apk`) | Mídia via console | vivo Publishing API |
| **Meizu App Store** | Android | Apenas status | Atualização de `.apk` de 64 bits | Mídia com a versão | Crie o app no console primeiro |
| **Samsung Galaxy Store** | Android | Status, motivo não verificado | Sim (`.apk`) | Textos e mídia | Seller Portal API |
| **Amazon Appstore** | Android | Resposta original | Sim (`.apk`) | Textos | App Submission API |
| **Microsoft Store** | Windows | Sim | Sim (`.msix` / `.msixbundle` / `.appx`) | Textos | Store Submission API |
| **RuStore** | Android | Apenas status | Sim (`.apk`) | — | RuStore Public API |
| **Tencent MyApp** | Android | Somente consulta, sem verificação | — | — | Adaptador pronto; aguardando verificação com conta real |
| **ONE store / GetApps Global** | Android | — | — | — | Sem API pública de publicação |

---

## Privacidade e rede

As operações on-line se conectam diretamente ao serviço escolhido. A equipe do AppRecch não hospeda suas credenciais.

**Contagem anônima de usuários (v0.1.25+)** · No primeiro uso, este computador é contado uma única vez como usuário de Mac, Windows ou Linux. Os totais são públicos em Configurações → Sobre e no GitHub. O app faz uma única solicitação ao GitHub, que faz a contagem. Ele não salva nenhum arquivo nem envia identificador do dispositivo ou dados de contas, apps ou lojas. Vem ativado por padrão. Você pode desativar em Configurações → Privacidade e rede antes de ser contado. Uma contagem já feita não pode ser desfeita. [Privacidade e rede](../privacy.md#anonymous-user-count)

**v0.1.25** · Publique pela sua ferramenta de IA só pedindo: “Use o AppRecch para publicar a nova versão em todas as lojas.” A IA mostra primeiro a versão, as notas e os problemas de cada loja e só envia depois que você concordar. Se já estava conectada, atualize a ferramenta de linha de comando na página de ferramentas de IA e reinicie a ferramenta. Nova contagem pública e anônima de usuários: cada computador é contado uma vez, no primeiro uso, como Mac, Windows ou Linux. Veja os totais em Configurações → Sobre. Vem ativada por padrão e pode ser desativada em Configurações → Privacidade e rede antes da contagem. Os avisos de regras das lojas foram para um sino no topo, com lista própria. A barra lateral e Sobre trazem o link do projeto no GitHub.

**v0.1.24** · “Ficha da loja” tem a nova aba “Atualizar só a página”: altere o texto, o ícone e as capturas de um app publicado e envie para análise sem uma nova versão. Funciona com Huawei (HarmonyOS, Android e global), Honor, Xiaomi, OPPO, Meizu, Google Play e Samsung. Na Amazon e na Microsoft, somente texto. Há prévia e confirmação antes do envio. O envio para se algo estiver em análise ou se houver uma nova versão não publicada. O gerenciamento de miniprogramas foi removido. Os dados salvos continuam neste computador.

**v0.1.23** · O painel e a verificação antes do envio mostram as novas regras da App Store e do Google Play que afetam cada app, com os dias restantes, o que fazer e a página oficial. Com o AppRecch aberto, as notificações do sistema chegam 30, 14, 7, 3 e 1 dias antes e no próprio dia. Você pode desativá-las. Os lembretes nunca bloqueiam um lançamento. Marque cada um como feito ou não aplicável.

**v0.1.22** · O botão de exportar da página Backup e restauração voltou a funcionar; ele estava sempre desativado. Exportar e restaurar agora ficam separados, informam que valem só para o cliente atual e mostram o resultado abaixo do botão. As configurações agora estão divididas em cinco abas, das opções gerais à criptografia e à versão. As chaves de privacidade e rede são salvas na hora.

**v0.1.20** · A página de ferramentas de IA traz exemplos para copiar, revisar e confirmar as configurações de miniprogramas. Ative os envios de desenvolvimento do WeChat por projeto e confirme cada envio. Consulte o histórico local e abra o WeChat para revisão e publicação. Consulte a disponibilidade na App Store por país ou região. Corrigimos os links dos consoles de notificações. Clique na versão para rever as novidades.

**v0.1.19** · [Domínios e certificados](../domains.md) · [App Store · Liberar esta versão](../apple-release.md) · [Privacidade e rede](../privacy.md) · [Verificação offline do pacote](../store-release-audit.md)

Use as credenciais das lojas só nesta sessão ou salve-as neste computador. Faça um backup primeiro. Use ao menos 12 caracteres para criptografar as credenciais salvas, os dados de análise e os arquivos de assinatura gerenciados de todos os clientes. Originais externos e backups anteriores ficam inalterados. A frase perdida não pode ser recuperada.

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
