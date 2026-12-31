<div dir="rtl">

# مرسى

شريط مهام بديل لويندوز 11، عربي ومن اليمين لليسار. معه قائمة ابدأ وAlt+Tab وإعدادات سريعة بنفس الشكل. مكتوب بـ Rust، ملف واحد وبدون متصفح داخله.

**[تنزيل](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe)** · [وش الجديد](CHANGELOG.md) · [English](#english)

<img src="docs/images/marsa.jpg" width="100%" alt="الشريط وفيه أغنية ومكالمة ديسكورد، وفوقه اللوحة اللي تفتح من الكبسولة">

## وش فيه

**الكبسولة**

- كبسولة وسط الشريط للموسيقى والمؤقت والإشعارات ورموز التحقق. اضغطها تفتح لك المهام، واضغط الساعة تفتح لك التقويم.
- رموز الدخول من بريدك (Gmail وiCloud وYahoo) تطلع لك في الكبسولة أول ما توصل، وتنسخها بضغطة، إذا ربطته.
- تنزيلات المتصفح تطلع فيها وهي توصل، وتذكير إذا حان موعد في التقويم.

**الصوت**

- الأغنية تملأ اللوحة إذا ضغطت على غلافها، وإذا قاطعها مقطع ترجع تكمل بعده.
- كلمات الأغنية تمشي مع الغناء إذا شغّلتها. حرّكها بالعجلة، واضغط سطرًا تروح له الأغنية.
- مكالمة ديسكورد جنب الأغنية: اكتم المايك أو السماعة من الشريط، وشوف مين معك، والموسيقى تهدأ لحالها إذا أحد تكلم. وإذا تكلمت وأنت مكتوم ينبهك. ويقول لك مين دخل ومين طلع، وإذا بقيت لحالك.
- صوت كل تطبيق لحاله: وقّف الماوس على أيقونته ويطلع لك شريط صوته.

<img src="docs/images/panels.jpg" width="100%" alt="كلمات الأغنية، ومكالمة ديسكورد، والأقراص، ونوافذ تطبيق وفوقها شريط صوته">

**الشغل اليومي**

- بحث في التطبيقات والملفات والويب، وفيه آلة حاسبة وتحويل وحدات، وتحويل عملات إذا شغّلته.
- سجل للحافظة على <kbd>Win</kbd>+<kbd>V</kbd>: نصوص وصور وملفات.
- زر يوريك لغة الكتابة ويبدلها.
- الوقت في مدن ثانية داخل التقويم.
- بعد إعادة التشغيل يفتح لك التطبيقات اللي كانت مفتوحة ويرجع نوافذها لأماكنها، إذا اخترت.

**الجهاز**

- المعالج والذاكرة والأقراص، ومين أكثر برنامج يستهلك.
- بطارية الماوس والكيبورد والسماعة ويد التحكم.
- كم باقي لك في Claude وCodex.

الواجهة بالعربية والإنجليزية، فاتحة وداكنة.

<img src="docs/images/languages.jpg" width="100%" alt="قائمة ابدأ بالإنجليزية والعربية">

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

بدون حساب وبدون تتبع، وبياناتك تبقى على جهازك.

**شغّال من البداية، وتقدر توقفه من الإعدادات**

- **التحديثات:** يتصل مرسى بـ GitHub ليشوف التحديثات.
- **حدود Claude:** يقرأها من Claude Code اللي عندك.
- **مكالمة ديسكورد:** يقرأها من نافذته على جهازك بدون تسجيل دخول. ولتنبيه «أنت مكتوم» يقرأ مستوى صوت المايك فقط وما يسجّل شيء.

**مطفي إلى أن تشغّله**

- **الطقس والتقاويم ومساهمات GitHub.**
- **الأغلفة الواضحة:** ترسل اسم الأغنية والفنان إلى Apple وYouTube.
- **كلمات الأغاني:** ترسل اسم الأغنية والفنان إلى LRCLIB، وممكن يسجّل عنوان الإنترنت حقك.
- **تحويل العملات:** الأسعار تجي من Exchange Rate API بدون ما يعرف وش كتبت.
- **رموز الدخول من بريدك:** يقرأ مرسى بريدك في Gmail أو iCloud أو Yahoo مباشرة من جهازك وبدون ما يغيّر فيه شيء. يدوّر رمز الدخول بس، وما يحفظ أي رسالة.

كلمة المرور اللي تسويها لمرسى عشان الرموز **تفتح بريدك كامل، وممكن أكثر في حسابك**. مرسى يحفظها في خزنة ويندوز فقط. وإذا شلت البريد من مرسى تنحذف من جهازك، لكن إلغاءها يكون من حسابك عند Google أو Apple أو Yahoo.

## للمطورين

تحتاج [Rust](https://rustup.rs) وأدوات Visual Studio C++‎، ثم:

</div>

```
cargo build --release
```

<div dir="rtl">

تجربه بدون ما تلمس شريط ويندوز بـ `marsa --try`، وترسم أي واجهة في صورة بـ `marsa --render home out.png ar`.

| الحزمة | وش فيها |
| --- | --- |
| `shell` | البرنامج نفسه: النوافذ والواجهات |
| `core` | المنطق والإعدادات والترجمة، بدون أي استدعاء لويندوز |
| `platform` | كل ما يكلّم ويندوز: الصوت والوسائط والشبكة والإشعارات |
| `compose` | الرسم بـ Direct2D وWindows.UI.Composition |
| `motion` و`shapes` | الحركة، والألوان والأشكال |
| `gear` | بطاريات الأجهزة |

كيف ينبني من الداخل في [DESIGN.md](docs/DESIGN.md)، وقبل ما ترسل تعديل شوف [CONTRIBUTING.md](CONTRIBUTING.md).

## المصادر والترخيص

مرسى مبني على [Smooth](https://github.com/fursonek/smooth) لـ [fursonek](https://github.com/fursonek)، ومعدّل عنه منذ ديسمبر 2026. قراءة البطاريات من [Wireless Battery](https://github.com/cngksy/wireless-battery) لـ [cngksy](https://github.com/cngksy)، المبني على [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) لـ Ferloom وkrisgfx9 ([التفاصيل](crates/gear/README.md)). الطقس من [Open-Meteo](https://open-meteo.com) برخصة CC BY 4.0.

الترخيص [GPL-3.0](LICENSE)، وكل المصادر ورخصها في [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). الحزم `motion` و`shapes` و`compose` متاحة أيضًا برخصة MIT أو Apache-2.0. المشروع غير تابع لمايكروسوفت ولا لصاحب Smooth.

</div>

---

<a name="english"></a>

# Marsa

A replacement taskbar for Windows 11, built for Arabic and right-to-left, and it works in English too. Comes with its own Start, Alt+Tab and quick settings. Written in Rust: one file, no browser inside.

**[Download](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe)** · [What's new](CHANGELOG.md)

## What's in it

**The pill**

- A pill in the middle of the bar for music, timers, notifications and login codes. Click it for your tasks, and click the clock for your calendar.
- Login codes from your mail (Gmail, iCloud and Yahoo) show up in the pill as they arrive, one click from the clipboard, once you link it.
- Downloads of your browser show in it as they come in, and a reminder when something in your calendar is due.

**Sound**

- Click the cover and the song fills the panel. When a clip interrupts it, it goes on afterwards.
- The words of the song in time with the singing, if you turn them on. Scroll through them, and click a line to go there.
- Your Discord call next to the song: mute your microphone or stop hearing the others from the bar, see who is there, and the music gets quieter while somebody talks. It also tells you when you talk while muted, who joins or leaves, and when only you are left.
- The volume of each app alone: point at its icon and use the slider.

**Every day**

- Search for apps, files and the web, with a calculator and unit conversion, and currency conversion if you turn it on.
- Clipboard history on <kbd>Win</kbd>+<kbd>V</kbd>: text, images and files.
- A button that shows your typing language and switches it.
- The time in other cities, inside the calendar.
- After a restart it opens the apps you had open and puts their windows back, if you choose that.

**The computer**

- Processor, memory and disks, and which programs are using them.
- Battery of your mouse, keyboard, headset and controller.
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

No account, no tracking, and your data stays on your computer.

**On from the start; you can turn it off in the settings**

- **Updates:** Marsa checks GitHub for updates.
- **Claude limits:** read through your own Claude Code.
- **Discord calls:** read from the window of Discord on your computer, with nothing to sign in to. To tell you that you are muted, Marsa only looks at how loud your microphone is, and records nothing.

**Off until you turn it on**

- **Weather, calendars and GitHub contributions.**
- **Pictures of songs:** clear covers send the title and the artist to Apple and YouTube.
- **Words of songs:** send the title and the artist to LRCLIB, which may record your internet address.
- **Currency conversion:** the rates come from Exchange Rate API, which does not learn what you type.
- **Login codes from your mail:** your computer reads your mailbox at Gmail, iCloud or Yahoo directly and changes nothing in it. Marsa only looks for a login code and keeps no message.

The password you make for Marsa to find those codes **opens your whole mailbox, and may open more of your account**. Marsa keeps it only in the credential vault of Windows. Removing the mailbox from Marsa deletes it from your computer; to cancel it, go to your account at Google, Apple or Yahoo.

## Building

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
cargo build --release
```

`marsa --try` runs it without touching the Windows taskbar, and `marsa --render home out.png` draws any view into a picture.

| Crate | What's in it |
| --- | --- |
| `shell` | The program itself: windows and views |
| `core` | Logic, settings and translation, without a single call to Windows |
| `platform` | Everything that talks to Windows: sound, media, network, notifications |
| `compose` | Drawing with Direct2D and Windows.UI.Composition |
| `motion`, `shapes` | Movement, and colours and shapes |
| `gear` | Batteries of devices |

How it works inside is in [DESIGN.md](docs/DESIGN.md). Before sending a change, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits and licence

Marsa is built on [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek), and modified since December 2026. The battery readers come from [Wireless Battery](https://github.com/cngksy/wireless-battery) by [cngksy](https://github.com/cngksy), which builds on [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) by Ferloom and krisgfx9 ([details](crates/gear/README.md)). Weather by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

[GPL-3.0](LICENSE); every source and its licence is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The `motion`, `shapes` and `compose` crates are also available under MIT or Apache-2.0. Not affiliated with Microsoft or the author of Smooth.
