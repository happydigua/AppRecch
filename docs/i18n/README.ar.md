<div align="center">

# AppRecch

**ارفع ملفات iOS `.ipa` إلى App Store من Windows وLinux دون الحاجة إلى Mac — نشر موحّد لأكثر من 14 متجر تطبيقات عالميًا وصينيًا بالإضافة إلى البرامج المصغّرة.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
![License](https://img.shields.io/badge/License-CC%20BY--NC--SA%204.0-lightgrey)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · **🇸🇦 العربية** · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — أداة محلية لنشر التطبيقات عبر المتاجر" width="900" />

</div>

<br />

AppRecch هو مدير إصدارات **يعمل محليًا بنسبة 100% دون أي خوادم وسيطة**. اربط مجلد البناء الخاص بك وانشر حزم `.apk` و`.aab` و`.app` (HarmonyOS) و`.ipa` و`.msix` وبرامج WeChat وAlipay وDouyin المصغّرة إلى **App Store وMac App Store وGoogle Play وHuawei (Android / HarmonyOS / Global) وHonor وXiaomi وOPPO وvivo وSamsung Galaxy Store وMicrosoft Store وAmazon Appstore وRuStore** من مسار واحد.

---

## أبرز المزايا

- **رفع ملفات iOS `.ipa` من Windows وLinux دون Mac أو Apple Transporter**: رفع مباشر إلى App Store Connect مع متابعة المعالجة وتحديث الإصدار وإرسال المراجعة، بالإضافة إلى إدارة شهادات Apple وBundle IDs وملفات التعريف.
- **أكثر من 14 متجرًا عالميًا وصينيًا في لوحة واحدة**: متابعة فورية للإصدارات المنشورة وحالة المراجعة وأسباب الرفض.
- **دعم البرامج المصغّرة (WeChat / Alipay / Douyin)**: اكتشاف تلقائي للمنصة وAppID ورقم الإصدار (`manifest.json` / `package.json`) من المجلد المحلي والرفع بنقرة واحدة.
- **مسار نشر من 3 خطوات وفحوصات محلية مسبقة**: فحص تلقائي للحزم الجديدة وتجنّب المتاجر قيد المراجعة والتحقق من التوقيعات والنصوص قبل الإرسال.
- **إدارة موحّدة لبيانات المتجر ولقطات الشاشة والشهادات**: مزامنة النصوص والصور مع تكييف المقاسات تلقائيًا وخزينة محلية لشهادات Android وHarmonyOS وApple.
- **تصدير واستعادة محلية مشفرة (ملف .age)**  يشمل الأرشيف المشفر التطبيقات والوسائط والسجل والتوقيعات وبيانات اعتماد المتاجر والإشعارات والبرامج الصغيرة. تُستثنى متغيرات البيئة ومفاتيح السحابة وحزم التثبيت. [0.1.16](../upgrade-0.1.16.md#english)
- **تطبيق سطح مكتب + CLI (`--json`) + خادم MCP**: جاهز للتكامل مع Claude Code وCodex وGemini CLI وCursor.

---

## المتاجر المدعومة

توثيق واضح لقدرات واجهات API الرسمية:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (قراءة فقط) · **برامج WeChat / Alipay / Douyin المصغّرة**

---

## البدء السريع

يتطلب [Rust](https://rustup.rs) 1.92+ ومتطلبات بناء Tauri 2 لنظام التشغيل.

```bash
git clone https://github.com/happydigua/AppRecch.git
cd AppRecch
cargo run -p apprecch-desktop
cargo test --workspace
```

---

## الربط مع أدوات الذكاء الاصطناعي (MCP)

```bash
cargo install --path crates/cli
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## الترخيص

مرخّص بموجب [CC BY-NC-SA 4.0](../../LICENSE). مجاني للاستخدام غير التجاري؛ يتطلب أي استخدام تجاري ترخيصًا تجاريًا منفصلًا.
