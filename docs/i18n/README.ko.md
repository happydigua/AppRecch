<div align="center">

# AppRecch

**Mac 없이 Windows / Linux에서 iOS `.ipa`를 App Store에 직접 업로드 — 14개 이상의 글로벌·중국 앱 스토어 원스톱 배포.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: 누적 사용자](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: 누적 사용자](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: 누적 사용자](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · **🇰🇷 한국어** · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero-ko.jpg" alt="AppRecch — 로컬 우선 크로스 스토어 앱 배포 도구" width="900" />

</div>

<br />

AppRecch는 **100% 로컬 실행 · 서버 없음** 앱 배포 도구입니다. 빌드 폴더를 한 번 지정하면 `.apk`, `.aab`, `.app`(HarmonyOS), `.ipa`, `.msix` 패키지를 Huawei(Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, App Store, Mac App Store, Google Play, Samsung Galaxy Store, Microsoft Store, Amazon Appstore, RuStore로 단일 파이프라인에서 배포할 수 있습니다.

---

## 주요 기능

- **Xcode · Transporter 없이 App Store `.ipa` 직접 업로드 (Windows / macOS / Linux 지원)**: Apple Build Uploads REST API를 통해 App Store Connect에 직접 청크 업로드하고, 클라우드 처리 상태 추적, 초안 버전 업데이트, 빌드 연결 및 심사 제출까지 한 번에 처리합니다.
- **실시간 바이트 단위 진행률을 제공하는 3단계 파이프라인 배포 마법사**:
  1. **패키지 및 스토어 선택**: 앱별 고정 빌드 폴더를 스캔해 대상 스토어와 양방향으로 자동 매칭하며, 이미 심사 중인 스토어는 표시 후 기본 선택에서 제외합니다.
  2. **사전 점검 및 설정**: 스토어별 규칙(패키지명, 버전 코드, 서명 지문, 짧은 설명, 미디어 규격)을 사전 점검하고, Xiaomi 배포 시 다른 스토어의 개인정보 처리방침 URL을 자동 재사용합니다.
  3. **미리보기 및 파이프라인 제출**: 실제 전송 전 모든 API 호출을 읽기 전용으로 미리 확인합니다. 업로드 중 실시간 퍼센트(`0%–100%`)와 `MB/s` 속도를 표시하며, 완료된 스토어는 자동으로 한 줄 영수증 행으로 접히고 영수증 번호가 영구 저장됩니다.
- **크로스 플랫폼 서명 및 인증서 보관함**: Android(`.jks`, `.keystore`, `.p12`), HarmonyOS(`.p12`, `.cer`, `.p7b`), Apple 인증서 · Bundle ID · 기기 · 프로비저닝 프로파일을 로컬 및 App Store Connect API로 통합 관리합니다.
- **스토어 문구 및 미디어 동기화**: 라이브 스토어 문구와 스크린샷을 가져와 로컬 자산과 비교하고 규격 검사 및 자동 변환 후 함께 배포합니다.
- **데스크톱 + CLI + MCP 단일 Rust 코어**: Tauri 2 앱, `--json` 지원 CLI(`apprecch`), AI 코딩 도구용 stdio MCP 서버를 하나의 코어로 제공합니다.
- **로컬 암호화 내보내기 및 복원 (.age 파일)**  암호화 백업에는 앱, 미디어, 기록, 서명, 스토어 및 푸시 자격 증명과 이전에 저장한 미니 프로그램 데이터가 포함됩니다. 환경 변수, 클라우드 키와 설치 파일은 제외됩니다. [0.1.16](../upgrade-0.1.16.md#english)
- **다국어 UI 기본 지원**: English, 简体中文, 한국어, Português (Brasil) 4개 언어 완벽 동기화.

---

## 지원 스토어

| 스토어 | 플랫폼 | 상태 / 반려 사유 | 업로드 및 제출 | 문구 / 미디어 동기화 | 비고 |
| --- | --- | :---: | :---: | :---: | --- |
| **App Store** | iOS | 상태만 제공 | 지원 (`.ipa`) | 지원 | Build Uploads API 직전송; 인증서/프로파일 관리 지원 |
| **Mac App Store** | macOS | 상태만 제공 | 지원 (`.pkg`) | 지원 | App Store Connect API 키 공유 |
| **Google Play** | Android | 상태만 제공 | 지원 (`.apk` / `.aab`) | 지원 | Service Account JSON |
| **Huawei AppGallery (CN)** | Android | 지원 | 지원 (`.apk` / `.aab`) | 지원 | Publishing API v2 |
| **Huawei HarmonyOS** | HarmonyOS | 지원 | 지원 (`.app`) | 지원 | AGC 자격 증명 공유 |
| **Huawei AppGallery (Global)** | Android | 지원 | 지원 (`.apk` / `.aab`) | 지원 | AGC 자격 증명 공유 |
| **Honor** | Android | 지원 | 지원 (`.apk`) | 지원 | Honor Publishing API |
| **Xiaomi** | Android | 출시 버전 및 업데이트 가능 여부 | 지원 (`.apk`) | 아이콘 및 스크린샷 | 심사 결과는 콘솔에서 확인하세요. 버전 차이만으로 거절 여부를 알 수 없습니다. |
| **OPPO** | Android | 지원 | 지원 (`.apk`) | 아이콘 및 스크린샷 | OPPO Publishing API |
| **vivo** | Android | 상태 제공, 사유 미확인 | 지원 (`.apk`) | 콘솔에서 수동 관리 | vivo Publishing API |
| **Meizu App Store** | Android | 상태만 제공 | 64비트 `.apk` 업데이트 | 출시와 함께 미디어 전송 | 콘솔에서 먼저 앱 생성 |
| **Samsung Galaxy Store** | Android | 상태 제공, 사유 미확인 | 지원 (`.apk`) | 문구 및 미디어 | Seller Portal API |
| **Amazon Appstore** | Android | 스토어 원문 | 지원 (`.apk`) | 문구 | App Submission API |
| **Microsoft Store** | Windows | 지원 | 지원 (`.msix` / `.msixbundle` / `.appx`) | 문구 | Store Submission API |
| **RuStore** | Android | 상태만 제공 | 지원 (`.apk`) | — | RuStore Public API |
| **Tencent MyApp** | Android | 조회 전용, 미확인 | — | — | 어댑터 구현 완료, 실계정 검증 대기 |
| **ONE store / GetApps Global** | Android | — | — | — | 공개 배포 API 없음 |

---

## 개인정보 및 네트워크

온라인 작업은 선택한 서비스에 직접 연결됩니다. AppRecch 팀은 인증 정보를 보관하지 않습니다.

**익명 사용자 집계 (v0.1.25+)** · 처음 사용할 때 이 컴퓨터를 Mac, Windows, Linux 중 하나의 사용자 1명으로 세며, 다시 세지 않습니다. 누적 수는 설정 → 정보와 GitHub에 공개됩니다. GitHub에 요청을 한 번 보내면 GitHub가 집계합니다. 파일을 저장하지 않고 기기 식별자, 계정, 앱, 스토어 정보도 보내지 않습니다. 기본으로 켜져 있으며, 집계 전에 설정 → 개인정보 및 네트워크에서 끌 수 있습니다. 이미 집계된 것은 취소할 수 없습니다. [개인정보 및 네트워크](../privacy.md#anonymous-user-count)

**v0.1.25** · AI 도구에 “AppRecch로 새 버전을 모든 스토어에 출시해 줘”라고 말하면 출시할 수 있습니다. AI가 먼저 스토어별 버전, 출시 노트, 문제점을 보여 주고, 동의한 뒤에만 업로드하고 심사에 제출합니다. 이미 연결했다면 AI 도구 페이지에서 명령줄 도구를 업데이트한 뒤 AI 도구를 다시 시작하세요. 공개되는 익명 사용자 집계를 추가했습니다. 컴퓨터마다 처음 사용할 때 한 번만 Mac, Windows, Linux로 나누어 셉니다. 누적 수는 설정 → 정보에서 볼 수 있습니다. 기본으로 켜져 있으며 집계 전에 설정 → 개인정보 및 네트워크에서 끌 수 있습니다. 스토어 정책 알림이 상단의 종 아이콘과 별도 목록으로 옮겨졌습니다. 사이드바와 정보에 GitHub 프로젝트 링크를 추가했습니다.

**v0.1.24** · ‘스토어 등록 정보’에 ‘정보만 업데이트’ 탭이 추가되었습니다. 출시된 앱의 문구, 아이콘, 스크린샷을 바꾸고 새 버전 없이 심사에 제출할 수 있습니다. Huawei(HarmonyOS, Android, 글로벌), Honor, Xiaomi, OPPO, Meizu, Google Play, Samsung을 지원합니다. Amazon과 Microsoft는 문구만 변경할 수 있습니다. 보내기 전에 미리 보고 확인합니다. 심사 중인 내용이나 출시하지 않은 새 버전이 있으면 중단합니다. 미니 프로그램 관리 기능을 제거했습니다. 저장된 데이터는 이 컴퓨터에 남아 있습니다.

**v0.1.23** · 대시보드와 제출 전 점검에서 앱에 해당하는 App Store 및 Google Play 정책 변경을 남은 일수, 할 일, 공식 안내와 함께 보여 줍니다. AppRecch가 열려 있으면 30, 14, 7, 3, 1일 전과 당일에 시스템 알림을 보냅니다. 알림은 끌 수 있습니다. 알림은 출시를 막지 않습니다. 처리 후 처리함 또는 해당 없음으로 표시하세요.

**v0.1.22** · 백업 및 복원 페이지의 내보내기 버튼이 항상 비활성화되던 문제를 수정했습니다. 내보내기와 복원을 나누고, 현재 고객사의 데이터만 대상임을 표시하며, 결과를 버튼 아래에 보여 줍니다. 설정을 일반 옵션부터 자격 증명 암호화, 버전 정보까지 다섯 개의 탭으로 나누었습니다. 개인정보 및 네트워크 스위치는 전환하는 즉시 저장됩니다.

**v0.1.20** · AI 도구 페이지의 예시를 복사해 미니 프로그램 설정을 미리 보고 확인할 수 있습니다. WeChat 개발 버전 업로드는 프로젝트별로 켜고 매번 확인합니다. 로컬 기록을 보고 WeChat에서 심사 요청과 출시를 진행하세요. 국가 또는 지역별 App Store 배포 상태를 확인할 수 있습니다. 푸시 콘솔 링크를 수정했습니다. 버전 번호를 누르면 업데이트 내용을 다시 볼 수 있습니다.

**v0.1.19** · [도메인 및 인증서](../domains.md) · [App Store · 이 버전 출시](../apple-release.md) · [개인정보 및 네트워크](../privacy.md) · [오프라인 패키지 검사](../store-release-audit.md)

스토어 인증 정보를 이번 세션에서만 사용하거나 이 컴퓨터에 저장할 수 있습니다. 먼저 백업하세요. 12자 이상의 암호로 모든 고객의 저장된 자격 증명, 심사 자료 및 관리되는 서명 파일을 암호화합니다. 외부 원본과 기존 백업은 그대로 유지됩니다. 분실한 암호는 복구할 수 없습니다.

---

## 빠른 시작

> [공식 배포판](https://github.com/happydigua/AppRecch/releases/latest)과 데스크톱 설정에서 설치할 수 있는 내장 CLI를 사용하세요. 아래 소스 빌드 절차는 검증용입니다.

[Rust](https://rustup.rs) 1.92 이상이 필요합니다. macOS는 Xcode CLI 도구(`xcode-select --install`), Linux는 [Tauri 2 사전 요구 사항](https://v2.tauri.app/start/prerequisites/)을 설치하세요.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch

# 데스크톱 앱 실행
cargo run -p apprecch-desktop

# CLI 실행
cargo run -p apprecch-cli -- stores --json
cargo test --workspace
```

설치 패키지(`.dmg`, `.msi`, `.AppImage`) 빌드:

```bash
cargo install tauri-cli --version "^2"
cd crates/desktop && cargo tauri build
```

## AI 코딩 도구 연동 (MCP)

```bash
claude mcp add apprecch -- apprecch mcp              # Claude Code
codex mcp add apprecch -- apprecch mcp               # Codex
gemini mcp add -s user apprecch apprecch mcp         # Gemini CLI
```

Cursor, Windsurf, Trae, Kiro, CodeBuddy 등에서는 MCP 설정에 다음을 추가하세요:

```json
{ "mcpServers": { "apprecch": { "command": "apprecch", "args": ["mcp"] } } }
```

## 피드백 및 라이선스

- **이슈 환영**: 버그 제보, 스토어 정책 변경, 반려 사유 제보, 스토어 추가 요청을 환영합니다. 라이선스를 단순하게 유지하기 위해 외부 PR은 받지 않습니다.

v0.1.17부터 [공식 소프트웨어 무료 사용 및 소스 검토 라이선스(영문 및 중문)](../../LICENSE)가 적용됩니다. v0.1.16 및 그 이전에 출시된 버전에는 [기존 라이선스](../licenses/LICENSE-through-v0.1.16.txt)가 적용됩니다.

개인과 기업은 공식 버전을 무료로 사용하여 자체 상용 앱을 출시하고 유지 관리할 수 있습니다. 고객의 위임을 받아 앱 출시와 유지 관리를 대행하고 비용을 청구할 수도 있습니다. 수익을 배분할 의무는 없습니다.

소스 코드는 검증 목적으로만 열람, 복제, 빌드 및 테스트할 수 있습니다. 수정, 다른 브랜드로 출시, 재배포, 재판매, 타 제품에 통합하거나 제3자가 직접 사용하는 호스팅 서비스로 제공하려면 유료·무료에 관계없이 사전에 서면 허가를 받아야 합니다.
