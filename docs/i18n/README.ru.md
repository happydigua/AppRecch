<div align="center">

# AppRecch

**Прямая загрузка iOS `.ipa` в App Store с Windows и Linux без Mac — единая публикация в 14+ мировых и китайских магазинов приложений и мини-приложений.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · **🇷🇺 Русский** · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Локальный инструмент публикации в магазины приложений" width="900" />

</div>

<br />

AppRecch — это **100% локальный инструмент для релизов без промежуточных серверов**. Укажите папку сборки и публикуйте `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa`, `.msix`, а также мини-приложения WeChat, Alipay и Douyin в **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore и RuStore**.

---

## Ключевые возможности

- **Загрузка iOS `.ipa` с Windows и Linux без Mac и Apple Transporter**: прямая отправка сборок в App Store Connect, автоматическая проверка статуса обработки и отправка на ревью, плюс управление сертификатами, Bundle ID и профилями Apple.
- **14+ мировых и китайских сторов (включая RuStore и HarmonyOS)**: единый дашборд с текущими версиями, статусами модерации и причинами отклонения.
- **Мини-приложения WeChat, Alipay и Douyin**: автоопределение платформы, AppID и версии (`manifest.json` / `package.json`) из локальной папки, загрузка в один клик и быстрый переход в консоль модерации.
- **Пошаговый релиз в 3 этапа и локальные проверки**: автосканирование сборок, пропуск сторов с активным ревью, проверка подписей и описаний до отправки, прогресс в реальном времени.
- **Единое управление описаниями, скриншотами и ключами подписи**: синхронизация текстов и медиа с автоадаптацией размеров, локальное хранилище сертификатов Android, HarmonyOS и Apple.
- **Локальный зашифрованный экспорт и восстановление (.age)**  Зашифрованный архив включает приложения, медиа, историю, подписи и ключи магазинов, push и мини-программ. Исключены переменные окружения, облачные ключи и установщики. [0.1.16](../upgrade-0.1.16.md#english)
- **Desktop + CLI (`--json`) + встроенный MCP-сервер**: прямая интеграция с Claude Code, Codex, Gemini CLI и Cursor.

---

## Поддерживаемые магазины

Честное описание возможностей официальных API:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (только чтение) · **Мини-приложения WeChat / Alipay / Douyin**

---

## Быстрый старт

Требуется [Rust](https://rustup.rs) 1.92+ и системные зависимости Tauri 2.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## Подключение AI-инструментов (MCP)

```bash
cargo install --path crates/cli
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Лицензия

Распространяется под лицензией [CC BY-NC-SA 4.0](../../LICENSE). Бесплатно для некоммерческого использования; для коммерческого использования требуется отдельная лицензия.
