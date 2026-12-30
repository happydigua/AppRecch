<div align="center">

# AppRecch

**Sube `.ipa` de iOS a la App Store desde Windows y Linux sin Mac — publicación unificada para 14+ tiendas globales y chinas y miniprogramas.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · **🇪🇸 Español** · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Publicador local multi-tiendas" width="900" />

</div>

<br />

AppRecch es un gestor de lanzamientos **100 % local y sin servidores intermedios**. Conecta tu carpeta de compilación y publica paquetes `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa`, `.msix` y miniprogramas (WeChat, Alipay, Douyin) en **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore y RuStore** desde un solo flujo.

---

## Puntos destacados

- **Sube `.ipa` de iOS desde Windows y Linux sin Mac ni Apple Transporter**: Subida directa por fragmentos a App Store Connect con seguimiento de procesamiento, actualización de versión y envío a revisión, además de gestión de certificados, Bundle IDs y perfiles de Apple.
- **14+ tiendas globales y chinas en un solo panel**: Consulta versiones activas, estados de revisión y motivos de rechazo en tiempo real para App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung, Microsoft, Amazon y RuStore.
- **Miniprogramas de WeChat, Alipay y Douyin**: Selecciona la carpeta local para detectar plataforma, AppID y versión (`manifest.json` / `package.json`), sube en un clic y abre directamente la consola oficial para enviar a revisión.
- **Flujo de lanzamiento en 3 pasos con verificaciones previas**: Escaneo automático de paquetes, detección de tiendas con revisión en curso, validación local de firmas y textos, y progreso de subida en bytes en tiempo real.
- **Metadatos, capturas y certificados centralizados**: Compara y sincroniza fichas de tienda e imágenes con adaptación automática de tamaño, junto con una bóveda local de firmas Android, HarmonyOS y Apple.
- **Exportación y restauración local cifrada (archivo .age)**  La copia cifrada incluye aplicaciones, medios, historial, firmas y credenciales de tiendas, notificaciones y miniprogramas. Excluye variables de entorno, claves de nube e instaladores. [0.1.16](../upgrade-0.1.16.md#english)
- **Escritorio + CLI (`--json`) + servidor MCP**: Integración directa con Claude Code, Codex, Gemini CLI y Cursor.

---

## Tiendas compatibles

Capacidades documentadas con transparencia según las API oficiales:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (solo lectura) · **Miniprogramas WeChat / Alipay / Douyin**

---

## Inicio rápido

Requiere [Rust](https://rustup.rs) 1.92+ y las dependencias del sistema de Tauri 2.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## Integración con agentes de IA (MCP)

```bash
cargo install --path crates/cli
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Licencia

Licenciado bajo [CC BY-NC-SA 4.0](../../LICENSE). Gratuito para uso no comercial; cualquier uso comercial requiere una licencia comercial por separado.
