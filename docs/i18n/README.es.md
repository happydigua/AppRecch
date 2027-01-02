<div align="center">

# AppRecch

**Sube `.ipa` de iOS a la App Store desde Windows y Linux sin Mac — publicación unificada para 14+ tiendas globales y chinas.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: Usuarios hasta ahora](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: Usuarios hasta ahora](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: Usuarios hasta ahora](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · **🇪🇸 Español** · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · [🇸🇦 العربية](README.ar.md) · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — Publicador local multi-tiendas" width="900" />

</div>

<br />

AppRecch es un gestor de lanzamientos **100 % local y sin servidores intermedios**. Conecta tu carpeta de compilación y publica paquetes `.apk`, `.aab`, `.app` (HarmonyOS), `.ipa` y `.msix` en **App Store, Mac App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung Galaxy Store, Microsoft Store, Amazon Appstore y RuStore** desde un solo flujo.

---

## Puntos destacados

- **Sube `.ipa` de iOS desde Windows y Linux sin Mac ni Apple Transporter**: Subida directa por fragmentos a App Store Connect con seguimiento de procesamiento, actualización de versión y envío a revisión, además de gestión de certificados, Bundle IDs y perfiles de Apple.
- **14+ tiendas globales y chinas en un solo panel**: Consulta versiones activas, estados de revisión y motivos de rechazo en tiempo real para App Store, Google Play, Huawei (Android / HarmonyOS / Global), Honor, Xiaomi, OPPO, vivo, Samsung, Microsoft, Amazon y RuStore.
- **Flujo de lanzamiento en 3 pasos con verificaciones previas**: Escaneo automático de paquetes, detección de tiendas con revisión en curso, validación local de firmas y textos, y progreso de subida en bytes en tiempo real.
- **Metadatos, capturas y certificados centralizados**: Compara y sincroniza fichas de tienda e imágenes con adaptación automática de tamaño, junto con una bóveda local de firmas Android, HarmonyOS y Apple.
- **Exportación y restauración local cifrada (archivo .age)**  La copia cifrada incluye aplicaciones, medios, historial, firmas y credenciales de tiendas y notificaciones, además de datos antiguos de miniprogramas. Excluye variables de entorno, claves de nube e instaladores. [0.1.16](../upgrade-0.1.16.md#english)
- **Escritorio + CLI (`--json`) + servidor MCP**: Integración directa con Claude Code, Codex, Gemini CLI y Cursor.

---

## Tiendas compatibles

Capacidades documentadas con transparencia según las API oficiales:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (solo lectura)

---

## Privacidad y red

Las operaciones en línea se conectan directamente al servicio elegido. El equipo de AppRecch no aloja tus credenciales.

**Recuento anónimo de usuarios (v0.1.25+)** · En el primer uso, este equipo se cuenta una sola vez como usuario de Mac, Windows o Linux. Los totales son públicos en Configuración → Acerca de y en GitHub. La app hace una única solicitud a GitHub, que lleva la cuenta. No guarda ningún archivo ni envía identificadores del dispositivo o datos de cuentas, apps o tiendas. Está activado de forma predeterminada. Puedes desactivarlo en Configuración → Privacidad y red antes de que se cuente. Un recuento ya hecho no se puede deshacer. [Privacidad y red](../privacy.md#anonymous-user-count)

**v0.1.25** · Publica desde tu herramienta de IA con solo pedirlo: «Usa AppRecch para publicar la nueva versión en todas las tiendas». La IA muestra primero la versión, las notas y los problemas de cada tienda, y solo sube cuando aceptas. Si ya la habías conectado, actualiza la herramienta de línea de comandos en la página de herramientas de IA y reinicia la herramienta. Nuevo recuento público y anónimo de usuarios: cada equipo se cuenta una vez, en el primer uso, como Mac, Windows o Linux. Consulta los totales en Configuración → Acerca de. Está activado de forma predeterminada y puedes desactivarlo en Configuración → Privacidad y red antes de que se cuente. Los avisos de normas de las tiendas pasan a una campana en la parte superior, con su propia lista. La barra lateral y Acerca de enlazan al proyecto en GitHub.

**v0.1.24** · «Fichas de tienda» incluye la nueva pestaña «Actualizar solo la ficha»: cambia el texto, el icono y las capturas de una app publicada y envíalos a revisión sin una versión nueva. Funciona con Huawei (HarmonyOS, Android y global), Honor, Xiaomi, OPPO, Meizu, Google Play y Samsung. En Amazon y Microsoft, solo texto. Antes de enviar hay vista previa y confirmación. Se detiene si hay algo en revisión o una versión nueva sin publicar. Se ha eliminado la gestión de miniprogramas. Sus datos guardados permanecen en este equipo.

**v0.1.23** · El panel y la comprobación previa muestran las nuevas normas de App Store y Google Play que afectan a cada app, con los días restantes, qué hacer y la página oficial. Con AppRecch abierto, llegan notificaciones del sistema 30, 14, 7, 3 y 1 días antes y el mismo día. Puedes desactivarlas. Los recordatorios nunca bloquean una publicación. Márcalos como hechos o no aplicables.

**v0.1.22** · El botón de exportar de la página de copia y restauración vuelve a funcionar; estaba siempre desactivado. Exportar y restaurar aparecen por separado, indican que solo afectan al cliente actual y muestran el resultado bajo el botón. Los ajustes se dividen ahora en cinco pestañas, desde opciones generales hasta cifrado de credenciales y versión. Los interruptores de privacidad y red se guardan al instante.

**v0.1.20** · La sección de herramientas de IA incluye ejemplos para revisar y confirmar la configuración de miniprogramas. Activa las subidas de desarrollo de WeChat por proyecto y confirma cada una. Consulta el historial local y abre WeChat para solicitar la revisión y publicar. Consulta la disponibilidad en App Store por país o región. Se corrigieron los enlaces a consolas de notificaciones. Pulsa la versión para volver a leer las novedades.

**v0.1.19** · [Dominios y certificados](../domains.md) · [App Store · Publicar esta versión](../apple-release.md) · [Privacidad y red](../privacy.md) · [Comprobación local sin conexión](../store-release-audit.md)

Usa las credenciales de las tiendas solo en esta sesión o guárdalas en este equipo. Haz una copia antes. Usa al menos 12 caracteres para cifrar credenciales guardadas, datos de revisión y archivos de firma gestionados de todos los clientes. Los originales externos y las copias anteriores no cambian. La frase perdida no se puede recuperar.

---

## Inicio rápido

> Usa la [versión oficial](https://github.com/happydigua/AppRecch/releases/latest) y la CLI incluida en los ajustes de la aplicación de escritorio. Las instrucciones de compilación solo sirven para verificar el código.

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
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## Licencia

Desde v0.1.17 se aplica la [licencia de uso gratuito y revisión del código (inglés y chino)](../../LICENSE). Las versiones publicadas hasta v0.1.16 inclusive conservan su [licencia original](../licenses/LICENSE-through-v0.1.16.txt).

Las personas y las empresas pueden usar la versión oficial gratis para publicar y mantener sus propias aplicaciones comerciales. Con autorización del cliente, también pueden cobrar por publicar y mantener sus aplicaciones. No se exige compartir ingresos.

Puedes consultar, clonar, compilar y probar el código solo para verificarlo. Modificar AppRecch, publicarlo con otra marca, redistribuirlo, revenderlo, integrarlo en otros productos u ofrecerlo como servicio alojado con acceso directo para terceros requiere autorización previa por escrito, incluso si se ofrece gratis.
