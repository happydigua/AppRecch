<div align="center">

# AppRecch

**ارفع ملفات iOS `.ipa` إلى App Store من Windows وLinux دون الحاجة إلى Mac — نشر موحّد لأكثر من 14 متجر تطبيقات عالميًا وصينيًا.**

[![CI](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml/badge.svg)](https://github.com/happydigua/AppRecch/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue)
![Stores](https://img.shields.io/badge/App%20Stores-14%2B-10B981)
![MCP Ready](https://img.shields.io/badge/AI%20Agents-MCP%20Server-8B5CF6)
[![Release file downloads](https://img.shields.io/github/downloads/happydigua/AppRecch/total?label=release%20file%20downloads&color=2563eb)](../downloads.md)
[![Mac: إجمالي المستخدمين](https://img.shields.io/github/downloads/happydigua/AppRecch/users-mac.txt?displayAssetName=false&label=Mac%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Windows: إجمالي المستخدمين](https://img.shields.io/github/downloads/happydigua/AppRecch/users-windows.txt?displayAssetName=false&label=Windows%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![Linux: إجمالي المستخدمين](https://img.shields.io/github/downloads/happydigua/AppRecch/users-linux.txt?displayAssetName=false&label=Linux%20users&color=10B981)](../privacy.md#anonymous-user-count)
[![AppRecch Source Available](https://img.shields.io/badge/License-Source%20Available-blue)](../../LICENSE)

[🇨🇳 简体中文](../../README.md) · [🇺🇸 English](../../README.en.md) · [繁體中文](README.zh-TW.md) · [🇯🇵 日本語](README.ja.md) · [🇩🇪 Deutsch](README.de.md) · [🇪🇸 Español](README.es.md) · [🇫🇷 Français](README.fr.md) · [🇮🇹 Italiano](README.it.md) · [🇰🇷 한국어](README.ko.md) · [🇧🇷 Português](README.pt-BR.md) · [🇷🇺 Русский](README.ru.md) · [🇹🇷 Türkçe](README.tr.md) · [🇵🇱 Polski](README.pl.md) · [🇨🇿 Čeština](README.cs.md) · **🇸🇦 العربية** · [🇻🇳 Tiếng Việt](README.vi.md) · [🇮🇩 Bahasa Indonesia](README.id.md)

<br />

<img src="../assets/hero.jpg" alt="AppRecch — أداة محلية لنشر التطبيقات عبر المتاجر" width="900" />

</div>

<br />

AppRecch هو مدير إصدارات **يعمل محليًا بنسبة 100% دون أي خوادم وسيطة**. اربط مجلد البناء الخاص بك وانشر حزم `.apk` و`.aab` و`.app` (HarmonyOS) و`.ipa` و`.msix` إلى **App Store وMac App Store وGoogle Play وHuawei (Android / HarmonyOS / Global) وHonor وXiaomi وOPPO وvivo وSamsung Galaxy Store وMicrosoft Store وAmazon Appstore وRuStore** من مسار واحد.

---

## أبرز المزايا

- **رفع ملفات iOS `.ipa` من Windows وLinux دون Mac أو Apple Transporter**: رفع مباشر إلى App Store Connect مع متابعة المعالجة وتحديث الإصدار وإرسال المراجعة، بالإضافة إلى إدارة شهادات Apple وBundle IDs وملفات التعريف.
- **أكثر من 14 متجرًا عالميًا وصينيًا في لوحة واحدة**: متابعة فورية للإصدارات المنشورة وحالة المراجعة وأسباب الرفض.
- **مسار نشر من 3 خطوات وفحوصات محلية مسبقة**: فحص تلقائي للحزم الجديدة وتجنّب المتاجر قيد المراجعة والتحقق من التوقيعات والنصوص قبل الإرسال.
- **إدارة موحّدة لبيانات المتجر ولقطات الشاشة والشهادات**: مزامنة النصوص والصور مع تكييف المقاسات تلقائيًا وخزينة محلية لشهادات Android وHarmonyOS وApple.
- **تصدير واستعادة محلية مشفرة (ملف .age)**  يشمل الأرشيف المشفر التطبيقات والوسائط والسجل والتوقيعات وبيانات اعتماد المتاجر والإشعارات، وأي بيانات قديمة للبرامج الصغيرة. تُستثنى متغيرات البيئة ومفاتيح السحابة وحزم التثبيت. [0.1.16](../upgrade-0.1.16.md#english)
- **تطبيق سطح مكتب + CLI (`--json`) + خادم MCP**: جاهز للتكامل مع Claude Code وCodex وGemini CLI وCursor.

---

## المتاجر المدعومة

توثيق واضح لقدرات واجهات API الرسمية:

**App Store** · **Mac App Store** · **Google Play** · **Huawei (Android / HarmonyOS / Global)** · **Honor** · **Xiaomi** · **OPPO** · **vivo** · **Samsung Galaxy Store** · **Microsoft Store** · **Amazon Appstore** · **RuStore** · **Tencent MyApp** (قراءة فقط)

---

## الخصوصية والشبكة

تتصل العمليات عبر الإنترنت بالخدمة المختارة مباشرةً. لا يستضيف فريق AppRecch بيانات اعتمادك.

**عدّ المستخدمين دون تحديد الهوية (v0.1.25+)** · عند أول استخدام، يُحتسب هذا الكمبيوتر مرة واحدة فقط كمستخدم Mac أو Windows أو Linux. الأرقام الإجمالية متاحة للجميع في الإعدادات ← حول وعلى GitHub. يرسل التطبيق طلبًا واحدًا إلى GitHub الذي يتولى العدّ. لا يحفظ أي ملف ولا يرسل معرّف الجهاز أو بيانات الحسابات أو التطبيقات أو المتاجر. هذه الميزة مفعّلة افتراضيًا. يمكنك إيقافها من الإعدادات ← الخصوصية والشبكة قبل احتسابك. لا يمكن التراجع عمّا احتُسب. [الخصوصية والشبكة](../privacy.md#anonymous-user-count)

**v0.1.25** · انشر من أداة الذكاء الاصطناعي بمجرد الطلب: «استخدم AppRecch لنشر الإصدار الجديد في جميع المتاجر». يعرض الذكاء الاصطناعي أولًا الإصدار وملاحظاته والمشكلات لكل متجر، ولا يرفع شيئًا إلا بعد موافقتك. إذا كانت الأداة متصلة من قبل، فحدّث أداة سطر الأوامر من صفحة أدوات الذكاء الاصطناعي ثم أعد تشغيل الأداة. عدّ جديد للمستخدمين، علني ودون تحديد الهوية: يُحتسب كل كمبيوتر مرة واحدة عند أول استخدام حسب Mac أو Windows أو Linux. تظهر الأرقام في الإعدادات ← حول. وهو مفعّل افتراضيًا ويمكن إيقافه من الإعدادات ← الخصوصية والشبكة قبل الاحتساب. انتقلت تذكيرات قواعد المتاجر إلى جرس في الأعلى مع قائمة خاصة بها. يتضمن الشريط الجانبي وصفحة حول رابط المشروع على GitHub.

**v0.1.24** · يضم قسم «بطاقات المتاجر» تبويبًا جديدًا «تحديث الصفحة فقط»: غيّر نص التطبيق المنشور وأيقونته ولقطات شاشته وأرسلها للمراجعة دون إصدار جديد. يعمل مع Huawei (HarmonyOS وAndroid والمتجر العالمي) وHonor وXiaomi وOPPO وMeizu وGoogle Play وSamsung. أما Amazon وMicrosoft فللنص فقط. توجد معاينة وتأكيد قبل الإرسال. يتوقف الإرسال إذا كان هناك محتوى قيد المراجعة أو إصدار جديد غير منشور. أزيلت إدارة البرامج المصغرة. تبقى بياناتها المحفوظة على هذا الكمبيوتر.

**v0.1.23** · تعرض لوحة المعلومات والفحص قبل الإرسال قواعد App Store وGoogle Play الجديدة التي تخص كل تطبيق، مع الأيام المتبقية والمطلوب والصفحة الرسمية. عندما يكون AppRecch مفتوحًا، تصل إشعارات النظام قبل 30 و14 و7 و3 أيام ويوم واحد وفي اليوم نفسه. يمكنك إيقافها. التذكيرات لا تمنع النشر. ضع علامة تم أو لا ينطبق على كل منها.

**v0.1.22** · عاد زر التصدير في صفحة النسخ الاحتياطي والاستعادة إلى العمل بعد أن كان معطّلًا دائمًا. أصبح التصدير والاستعادة منفصلين، مع توضيح أنهما يخصان العميل الحالي فقط، وتظهر النتيجة أسفل الزر. قُسمت الإعدادات إلى خمس علامات تبويب، من الخيارات العامة إلى التشفير ومعلومات الإصدار. تُحفظ مفاتيح الخصوصية والشبكة فور تبديلها.

**v0.1.20** · تتضمن صفحة أدوات الذكاء الاصطناعي أمثلة قابلة للنسخ لمعاينة إعدادات البرامج المصغّرة وتأكيدها. فعّل رفع إصدارات التطوير في WeChat لكل مشروع وأكّد كل عملية رفع. راجع السجل المحلي وافتح WeChat لطلب المراجعة والنشر. تحقّق من التوفر في App Store حسب البلد أو المنطقة. أُصلحت روابط لوحات الإشعارات. انقر على رقم الإصدار لقراءة المستجدات مجددًا.

**v0.1.19** · [النطاقات والشهادات](../domains.md) · [App Store · نشر هذا الإصدار](../apple-release.md) · [الخصوصية والشبكة](../privacy.md) · [فحص الحزمة دون اتصال](../store-release-audit.md)

استخدم بيانات اعتماد المتاجر لهذه الجلسة فقط أو احفظها على هذا الكمبيوتر. أنشئ نسخة احتياطية أولًا. استخدم عبارة من 12 حرفًا على الأقل لتشفير بيانات الاعتماد المحفوظة ومعلومات المراجعة وملفات التوقيع المُدارة لكل العملاء. لن تتغير الملفات الأصلية الخارجية والنسخ السابقة. لا يمكن استرجاع العبارة المفقودة.

---

## البدء السريع

> استخدم [الإصدار الرسمي](https://github.com/happydigua/AppRecch/releases/latest) وأداة CLI المرفقة التي يمكنك تثبيتها من إعدادات تطبيق سطح المكتب. خطوات البناء التالية مخصصة للتحقق فقط.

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
claude mcp add apprecch -- apprecch mcp
codex mcp add apprecch -- apprecch mcp
gemini mcp add -s user apprecch apprecch mcp
```

---

## الترخيص

بدءًا من v0.1.17 تسري [رخصة الاستخدام المجاني ومراجعة الشيفرة المصدرية بالإنجليزية والصينية](../../LICENSE). وتظل الإصدارات حتى v0.1.16 شاملة خاضعة [للرخصة الأصلية](../licenses/LICENSE-through-v0.1.16.txt).

يحق للأفراد والشركات استخدام الإصدار الرسمي مجانًا لنشر تطبيقاتهم التجارية وصيانتها. ويمكنهم تقاضي رسوم مقابل نشر تطبيقات العملاء وصيانتها بتفويض منهم. لا يلزم دفع حصة من الإيرادات.

يمكن الاطلاع على الشيفرة المصدرية واستنساخها وبناؤها واختبارها للتحقق فقط. يتطلب تعديل البرنامج أو نشره بعلامة أخرى أو إعادة توزيعه أو بيعه أو دمجه في منتجات أخرى أو إتاحة وظائفه مباشرة للغير عبر خدمة مستضافة إذنًا كتابيًا مسبقًا، حتى لو كان ذلك مجانًا.
