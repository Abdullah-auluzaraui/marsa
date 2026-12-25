<div dir="rtl">

# مرسى

شريط بديل لشريط المهام في ويندوز 11، بواجهة عربية من اليمين لليسار. يحل أيضًا محل قائمة ابدأ وAlt+Tab والإعدادات السريعة.

**[تنزيل](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe)** · [الإصدارات](https://github.com/Abdullah-auluzaraui/marsa/releases) · [English](#english)

<img src="docs/images/marsa.jpg" width="100%" alt="الشريط وفوقه قائمة ابدأ واللوحة الرئيسية والإعدادات السريعة">

## المزايا

- كبسولة في وسط الشريط تعرض الموسيقى والمؤقت والإشعارات ورموز التحقق، وتفتح لوحة فيها المهام والتقويم.
- بحث في التطبيقات والملفات والويب، ويحسب العمليات الحسابية.
- سجل للحافظة يفتح بـ <kbd>Win</kbd>+<kbd>V</kbd>، يحفظ النصوص والصور والملفات.
- استهلاك المعالج والذاكرة ومساحة الأقراص، مع أكثر البرامج استهلاكًا.
- بطارية الماوس والكيبورد والسماعة ويد التحكم اللاسلكية.
- زر للغة الكتابة على الشريط.
- المتبقي من حدود Claude وCodex.

الواجهة بالعربية والإنجليزية، وينعكس اتجاهها مع اللغة.

<img src="docs/images/languages.jpg" width="100%" alt="الإعدادات السريعة بالإنجليزية والعربية">

## التثبيت

نزّل [Marsa-Setup.exe](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe) وشغّله. الملف غير موقّع رقميًا، فإذا أوقفه ويندوز اختر «مزيد من المعلومات» ثم «تشغيل على أي حال».

ينبّهك البرنامج عند صدور نسخة جديدة، ولا يثبّتها إلا بموافقتك.

للإزالة: «التطبيقات المثبتة» في إعدادات ويندوز.

للخروج: الإعدادات ← حول ← إنهاء، فيرجع شريط ويندوز. إن لم يرجع فشغّل هذا الأمر في PowerShell:

</div>

```powershell
& "$env:LOCALAPPDATA\Programs\Marsa\marsa.exe" --restore
```

<div dir="rtl">

المشروع في بدايته، ولم يُجرَّب إلا على ويندوز 11 بإصدار 26300. إن واجهت مشكلة فافتح [issue](https://github.com/Abdullah-auluzaraui/marsa/issues).

## الخصوصية

لا حسابات ولا جمع بيانات، وكل ما يحفظه البرنامج يبقى على جهازك. يتصل بـ GitHub للتحقق من التحديثات، ويقرأ حدود Claude عن طريق Claude Code المثبت عندك، ويمكن إيقاف الاثنين. الطقس والتقاويم ومساهمات GitHub لا تعمل إلا إذا فعّلتها.

## البناء من المصدر

تحتاج [Rust](https://rustup.rs) وأدوات Visual Studio C++‎.

</div>

```
cargo build --release
```

<div dir="rtl">

بنية المشروع مشروحة في [DESIGN.md](docs/DESIGN.md)، وطريقة المساهمة في [CONTRIBUTING.md](CONTRIBUTING.md).

## التغييرات عن Smooth

فورك من [fursonek/smooth](https://github.com/fursonek/smooth)، ومدموج معه حتى [`be7aef9`](https://github.com/fursonek/smooth/commit/be7aef9) (بعد 0.4.1).

| | Smooth | مرسى |
|---|---|---|
| لغات الواجهة | الإنجليزية والبولندية | العربية (RTL) والإنجليزية |
| التشغيل مع ويندوز | مفتاح `Run` في الريجستري | مهمة في Task Scheduler عند تسجيل الدخول |
| شريط ويندوز عند إطفاء الجهاز | يُستعاد | يبقى مخفيًا إذا كان مرسى يبدأ مع ويندوز |
| التطبيقات والأيقونات | تُقرأ عند كل تشغيل | كاش في `apps.json` و`icons.bin` |
| المثبّت في ابدأ | من شريط المهام | من قائمة ابدأ في ويندوز |
| بطاريات الأجهزة اللاسلكية | — | [`crates/gear`](crates/gear/README.md) |
| زر لغة الكتابة | — | على الشريط |
| حدود Claude | سطر الحالة أو T3 Code | وأيضًا `claude -p /usage` |
| المعالج والذاكرة والأقراص | عناصر منفصلة | عنصر واحد، ويمكن فصلها |
| التثبيت | `--install` | `Marsa-Setup.exe` |

## المصادر والترخيص

مرسى نسخة معدّلة من [Smooth](https://github.com/fursonek/smooth) لـ [fursonek](https://github.com/fursonek)، بدأ تعديلها في ديسمبر 2026. قراءة البطاريات من [Wireless Battery](https://github.com/cngksy/wireless-battery) لـ [cngksy](https://github.com/cngksy)، المبني على [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) لـ Ferloom وkrisgfx9 ([التفاصيل](crates/gear/README.md)). بيانات الطقس من [Open-Meteo](https://open-meteo.com) برخصة CC BY 4.0.

الترخيص [GPL-3.0](LICENSE). الحزم `motion` و`shapes` و`compose` متاحة أيضًا برخصة MIT أو Apache-2.0.

المشروع غير تابع لمايكروسوفت ولا لصاحب Smooth.

</div>

---

<a name="english"></a>

# Marsa

A taskbar replacement for Windows 11, with a right-to-left Arabic interface. It also replaces Start, Alt+Tab and the quick settings.

**[Download](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe)** · [Releases](https://github.com/Abdullah-auluzaraui/marsa/releases)

## Features

- A pill in the middle of the bar for music, timers, notifications and login codes. It opens into a panel with tasks and a calendar.
- Search for apps, files and the web, with a calculator.
- Clipboard history on <kbd>Win</kbd>+<kbd>V</kbd> for text, images and files.
- Processor, memory and disk usage, with the programs that use the most.
- Battery level of wireless mice, keyboards, headsets and controllers.
- A keyboard language button on the bar.
- What is left of your Claude and Codex limits.

The interface is in Arabic and English, and its direction follows the language.

## Install

Download [Marsa-Setup.exe](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe) and run it. The file is not signed, so if Windows blocks it, choose *More info*, then *Run anyway*.

Marsa tells you when there is a new version and installs it only if you agree.

To uninstall: *Installed apps* in Windows settings.

To quit: *Settings → About → Quit*. The Windows taskbar comes back; if it does not, run this in PowerShell:

```powershell
& "$env:LOCALAPPDATA\Programs\Marsa\marsa.exe" --restore
```

This is an early version, tested only on Windows 11 build 26300. Please report problems in the [issues](https://github.com/Abdullah-auluzaraui/marsa/issues).

## Privacy

No account and no tracking; everything Marsa saves stays on your computer. It asks GitHub for updates and reads your Claude limits through your own copy of Claude Code. Both can be turned off. Weather, calendars and GitHub contributions are off until you turn them on.

## Build

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
cargo build --release
```

See [DESIGN.md](docs/DESIGN.md) for how it works and [CONTRIBUTING.md](CONTRIBUTING.md) before sending a change.

## Changes from Smooth

Fork of [fursonek/smooth](https://github.com/fursonek/smooth), merged up to [`be7aef9`](https://github.com/fursonek/smooth/commit/be7aef9) (after 0.4.1).

| | Smooth | Marsa |
|---|---|---|
| Interface languages | English, Polish | Arabic (RTL), English |
| Start with Windows | `Run` registry key | Task Scheduler task at sign-in |
| Windows taskbar at shutdown | restored | stays hidden if Marsa starts with Windows |
| Apps and icons | read on every start | cached in `apps.json` and `icons.bin` |
| Pins in Start | from the taskbar | from the Windows Start menu |
| Batteries of wireless devices | — | [`crates/gear`](crates/gear/README.md) |
| Keyboard language button | — | on the bar |
| Claude limits | status line or T3 Code | also `claude -p /usage` |
| Processor, memory, disks | separate islands | one island, can be split |
| Install | `--install` | `Marsa-Setup.exe` |

## Credits and licence

Marsa is a modified version of [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek), changed since December 2026. The battery readers come from [Wireless Battery](https://github.com/cngksy/wireless-battery) by [cngksy](https://github.com/cngksy), which builds on [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) by Ferloom and krisgfx9 ([details](crates/gear/README.md)). Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Licensed under [GPL-3.0](LICENSE). The `motion`, `shapes` and `compose` crates are also available under MIT or Apache-2.0.

Not affiliated with Microsoft or with the author of Smooth.
