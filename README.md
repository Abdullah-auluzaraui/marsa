<div dir="rtl">

# مرسى

شريط مهام بديل لويندوز 11، عربي ومن اليمين لليسار. معه قائمة ابدأ وAlt+Tab وإعدادات سريعة بنفس الشكل.

**[تنزيل](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe)** · [وش الجديد](CHANGELOG.md) · [English](#english)

<img src="docs/images/marsa.jpg" width="100%" alt="الشريط وفوقه قائمة ابدأ واللوحة الرئيسية والإعدادات السريعة">

## وش فيه

- كبسولة وسط الشريط للموسيقى والمؤقت والإشعارات ورموز التحقق. اضغطها تفتح لك المهام، واضغط الساعة تفتح لك التقويم.
- مكالمة ديسكورد جنب الأغنية: اكتم المايك أو السماعة من الشريط، وشوف مين معك، والموسيقى تهدأ لحالها إذا أحد تكلم. وإذا تكلمت وأنت مكتوم ينبهك.
- الأغنية تملأ اللوحة إذا ضغطت على غلافها، وإذا قاطعها مقطع ترجع تكمل بعده.
- كلمات الأغنية تمشي مع الغناء إذا شغّلتها.
- مساحات تجمع تطبيقات الشغل أو اللعب وتنقلك بينها بضغطة، و<kbd>Win</kbd>+<kbd>T</kbd> يرتب النوافذ جنب بعض.
- تنزيلات المتصفح في الكبسولة وهي توصل، وتذكير إذا حان موعد في التقويم.
- الوقت في مدن ثانية داخل التقويم.
- بعد إعادة التشغيل يفتح لك التطبيقات اللي كانت مفتوحة ويرجع نوافذها لأماكنها، إذا اخترت.
- لف عجلة الماوس فوق أي تطبيق في الشريط وتغيّر صوته لحاله.
- بحث في التطبيقات والملفات والويب، وفيه آلة حاسبة وتحويل وحدات.
- سجل للحافظة على <kbd>Win</kbd>+<kbd>V</kbd>: نصوص وصور وملفات.
- المعالج والذاكرة والأقراص، ومين أكثر برنامج يستهلك.
- بطارية الماوس والكيبورد والسماعة ويد التحكم.
- زر يوريك لغة الكتابة ويبدلها.
- كم باقي لك في Claude وCodex.

الواجهة بالعربية والإنجليزية.

<img src="docs/images/languages.jpg" width="100%" alt="الإعدادات السريعة بالإنجليزية والعربية">

## التثبيت

نزّل [Marsa-Setup.exe](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe) وشغّله. الملف غير موقّع، فإذا اعترض ويندوز اضغط «مزيد من المعلومات» ثم «تشغيل على أي حال».

جُرّب على ويندوز 11 بإصدار 26300 فقط. إذا خرب معك شيء افتح [issue](https://github.com/Abdullah-auluzaraui/marsa/issues).

### رجّع شريط ويندوز

الإعدادات ← حول ← إنهاء. وإذا ما رجع الشريط، شغّل هذا في PowerShell:

</div>

```powershell
& "$env:LOCALAPPDATA\Programs\Marsa\marsa.exe" --restore
```

<div dir="rtl">

ولحذف مرسى نهائيًا: «التطبيقات المثبتة» في إعدادات ويندوز.

## الخصوصية

بدون حساب وبدون تتبع، وبياناتك تبقى على جهازك. يتصل مرسى بـ GitHub ليشوف التحديثات، ويقرأ حدود Claude من Claude Code اللي عندك، وتقدر توقف الاثنين. مكالمة ديسكورد يقرأها من نافذته على جهازك بدون تسجيل دخول، وتقدر توقفها من الإعدادات. ولتنبيه «أنت مكتوم» يقرأ مستوى صوت المايك فقط وما يسجّل شيء. الطقس والتقاويم ومساهمات GitHub والأغلفة الواضحة للأغاني وكلماتها مطفية إلى أن تشغّلها، والأغلفة ترسل اسم الأغنية والفنان إلى Apple وYouTube، والكلمات ترسلهما إلى LRCLIB.

## للمطورين

تحتاج [Rust](https://rustup.rs) وأدوات Visual Studio C++‎، ثم:

</div>

```
cargo build --release
```

<div dir="rtl">

قبل ما ترسل تعديل، شوف [CONTRIBUTING.md](CONTRIBUTING.md) و[DESIGN.md](docs/DESIGN.md).

## المصادر والترخيص

مرسى مبني على [Smooth](https://github.com/fursonek/smooth) لـ [fursonek](https://github.com/fursonek)، ومعدّل عنه منذ ديسمبر 2026. قراءة البطاريات من [Wireless Battery](https://github.com/cngksy/wireless-battery) لـ [cngksy](https://github.com/cngksy)، المبني على [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) لـ Ferloom وkrisgfx9 ([التفاصيل](crates/gear/README.md)). الطقس من [Open-Meteo](https://open-meteo.com) برخصة CC BY 4.0.

الترخيص [GPL-3.0](LICENSE)، وكل المصادر ورخصها في [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). الحزم `motion` و`shapes` و`compose` متاحة أيضًا برخصة MIT أو Apache-2.0. المشروع غير تابع لمايكروسوفت ولا لصاحب Smooth.

</div>

---

<a name="english"></a>

# Marsa

A replacement taskbar for Windows 11, built for Arabic and right-to-left, and it works in English too. Comes with its own Start, Alt+Tab and quick settings.

**[Download](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe)** · [What's new](CHANGELOG.md)

## What's in it

- A pill in the middle of the bar for music, timers, notifications and login codes. Click it for your tasks, and click the clock for your calendar.
- Your Discord call next to the song: mute your microphone or stop hearing the others from the bar, see who is there, and the music gets quieter while somebody talks. It also tells you when you talk while muted.
- Click the cover and the song fills the panel. When a clip interrupts it, it goes on afterwards.
- The words of the song in time with the singing, if you turn them on.
- Spaces that keep the apps for work or for a game together, one click apart, and <kbd>Win</kbd>+<kbd>T</kbd> to lay windows side by side.
- Downloads of your browser in the pill as they come in, and a reminder when something in your calendar is due.
- The time in other cities, inside the calendar.
- After a restart it opens the apps you had open and puts their windows back, if you choose that.
- Turn the wheel over an app on the bar to change the volume of that app alone.
- Search for apps, files and the web, with a calculator and unit conversion.
- Clipboard history on <kbd>Win</kbd>+<kbd>V</kbd>: text, images and files.
- Processor, memory and disks, and which programs are using them.
- Battery of your mouse, keyboard, headset and controller.
- A button that shows your typing language and switches it.
- What's left of your Claude and Codex limits.

## Install

Download [Marsa-Setup.exe](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe) and run it. It isn't signed, so if Windows complains, click *More info*, then *Run anyway*.

Only tested on Windows 11 build 26300. If something breaks, open an [issue](https://github.com/Abdullah-auluzaraui/marsa/issues).

### Getting the Windows taskbar back

*Settings → About → Quit*. If the taskbar doesn't come back, run this in PowerShell:

```powershell
& "$env:LOCALAPPDATA\Programs\Marsa\marsa.exe" --restore
```

To remove Marsa, use *Installed apps* in Windows settings.

## Privacy

No account, no tracking, and your data stays on your computer. Marsa checks GitHub for updates and reads your Claude limits through your own Claude Code; you can turn both off. A Discord call is read from its window on your computer, with nothing to sign in to; you can turn that off in the settings. To tell you that you are muted it only looks at how loud your microphone is, and records nothing. Weather, calendars, GitHub contributions, clear covers and the words of songs are off until you turn them on; the covers send the title and the artist to Apple and YouTube, the words send them to LRCLIB.

## Building

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
cargo build --release
```

Before sending a change, see [CONTRIBUTING.md](CONTRIBUTING.md) and [DESIGN.md](docs/DESIGN.md).

## Credits and licence

Marsa is built on [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek), and modified since December 2026. The battery readers come from [Wireless Battery](https://github.com/cngksy/wireless-battery) by [cngksy](https://github.com/cngksy), which builds on [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) by Ferloom and krisgfx9 ([details](crates/gear/README.md)). Weather by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

[GPL-3.0](LICENSE); every source and its licence is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The `motion`, `shapes` and `compose` crates are also available under MIT or Apache-2.0. Not affiliated with Microsoft or the author of Smooth.
