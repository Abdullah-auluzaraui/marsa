<p align="center"><img src="docs/images/marsa.jpg" width="100%" alt="مرسى: قائمة ابدأ واللوحة الرئيسية والإعدادات السريعة فوق الشريط، كلها بالعربية"></p>

<h3 align="center"><a href="https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe">تنزيل مرسى لويندوز 11</a></h3>
<p align="center"><a href="#english">Read in English</a></p>

<p align="center" dir="rtl">مبني على مشروع <a href="https://github.com/fursonek/smooth"><b>Smooth</b></a> لصاحبه <a href="https://github.com/fursonek">fursonek</a>، والفضل في الأساس كله له.</p>

<div dir="rtl">

# مرسى

شريط عائم من الزجاج يأخذ مكان شريط المهام، وقائمة ابدأ، وAlt+Tab، والإعدادات السريعة. برنامج واحد صغير مكتوب بلغة Rust، بالعربية والإنجليزية.

## المزايا

- **عربي من أساسه:** الواجهة كلها من اليمين لليسار، وتنقلب مع اللغة، والكتابة والمؤشر في مكانهما الصحيح.
- **الكبسولة:** في وسط الشريط، تعرض ما يهمك الآن: موسيقى، مؤقت، إشعار، رمز دخول تنسخه بضغطة.
- **اللوحة الرئيسية:** مشغل، ومهام، وتقويم، وآخر ما نسخته.
- **البحث:** تطبيقات وملفات وحسابات والويب من مكان واحد.
- **لغة الكتابة على الشريط:** تتبع Alt+Shift وWin+Space، وتبدلها بضغطة.
- **بطاريات الأجهزة اللاسلكية:** ماوس وكيبورد وسماعة ويد تحكم، بلا برنامج إضافي، وتظهر على الشريط إذا قاربت الانتهاء.
- **حدود Claude وCodex** لمن يستخدمهما.

<p align="center"><img src="docs/images/languages.jpg" width="100%" alt="الإعدادات السريعة بالإنجليزية من اليسار وبالعربية من اليمين"></p>

## التثبيت

1. نزّل [**Marsa-Setup.exe**](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe) وافتحه.
2. إذا ظهر تحذير أزرق من ويندوز فالسبب أن الملف غير موقّع: اضغط **مزيد من المعلومات** ثم **تشغيل على أي حال**.
3. اختر اللغة والشكل، وانتهيت.

**لإغلاقه:** الإعدادات ← حول ← إنهاء، ويعود شريط ويندوز فورًا.<br>
**لإزالته:** من التطبيقات المثبتة في ويندوز.

> **ملاحظة:** ما زال في بدايته، وجُرّب على جهاز واحد (ويندوز 11، إصدار 26300). إذا بقي شريط ويندوز مخفيًا لأي سبب، شغّل `marsa.exe --restore`.

<p align="center"><img src="docs/images/search.jpg" width="100%" alt="البحث بالعربية"></p>

## الفضل لأهله

مرسى نسخة معدلة من [Smooth](https://github.com/fursonek/smooth)، وليس مشروعًا من الصفر.

| من Smooth، عمل fursonek والمساهمين معه | ما أضفناه أو غيّرناه في مرسى |
|---|---|
| فكرة البرنامج وتصميمه وشعاره | الاسم، وصفحة المشروع، وصورها |
| الشريط والجزر والكبسولة واللوحة الرئيسية | الترجمة العربية وقلب الواجهة كاملة من اليمين |
| الزجاج والحركة ومحرك الرسم | الكتابة العربية: المؤشر والتحديد وشكل الأرقام |
| قائمة ابدأ والبحث وAlt+Tab ومعاينة النوافذ | البحث والأوامر والتواريخ بالعربية |
| الإعدادات السريعة والصوت والشبكة والطقس | زر لغة الكتابة على الشريط |
| الإشعارات والحافظة ولقطات الشاشة | بطاريات الأجهزة اللاسلكية، بكود Wireless Battery (تفاصيله تحت) |
| حدود الذكاء الاصطناعي من T3 Code وCodex | حدود Claude من برنامج Claude Code مباشرة |
| إخفاء شريط ويندوز وإعادته بأمان | تأكيد قبل إيقاف الجهاز من البحث |
| التحديث من داخل البرنامج | رفع نافذة التطبيق عند سحب ملف فوق أيقونته |
| | التثبيت بضغطتين، واختيار اللغة في أول شاشة |
| | إصلاح النوافذ المكبرة التي كانت تنزل تحت الشريط |

**قراءة البطاريات** مأخوذة من [Wireless Battery](https://github.com/cngksy/wireless-battery) لصاحبه [cngksy](https://github.com/cngksy) والمساهمين معه، وأصلها عمل [Ferloom](https://github.com/ferloom/Wireless-Device-Battery-Monitor) وkrisgfx9 في BatteryHub. الفضل في دعم كل هذه الأجهزة لهم، و[التفاصيل هنا](crates/gear/README.md).

أعجبك البرنامج؟ ضع نجمة [للمشروع الأصلي](https://github.com/fursonek/smooth) أيضًا. وأخطاء هذه النسخة تُبلّغ [هنا](https://github.com/Abdullah-auluzaraui/marsa/issues)، لا عنده.

## الخصوصية

لا حساب ولا تتبع. يسأل GitHub عن الإصدارات الجديدة ويمكن إيقاف ذلك. الطقس والتقاويم ومساهمات GitHub لا تتصل بالإنترنت إلا إذا فعّلتها. وحدود Claude يسأل عنها برنامج Claude Code المثبت على جهازك، ويمكن إيقافها من الإعدادات.

</div>

---

<a name="english"></a>
## English

Marsa (*harbour*) is a floating glass bar for Windows 11 in place of the taskbar, Start, Alt+Tab and the quick settings. It speaks Arabic,
laid out from right to left, and English.

**Install:** open [Marsa-Setup.exe](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe). The file is not signed, so Windows may warn:
*More info*, then *Run anyway*. To quit: *Settings → About → Quit*; the Windows taskbar comes back at once.

**Credit:** Marsa is a modified version of [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek) and its contributors, changed since
December 2026. The idea, the design, the logo, the drawing engine and nearly all of the program are theirs. Added or changed here:

- Arabic, with a mirrored interface and right-to-left typing, in place of Polish
- a keyboard language button that follows Alt+Shift
- batteries of wireless mice, keyboards, headsets and controllers, with nothing else to install
- the limits of Claude Code, asked from the program itself
- a second confirmation before turning the computer off from the search; a file held over an icon raises its window
- installing with a double click, and a fix for maximised windows going under the bar

**Battery readers:** taken from [Wireless Battery](https://github.com/cngksy/wireless-battery) by [cngksy](https://github.com/cngksy) and its contributors,
which builds on [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) by Ferloom and krisgfx9. That so many devices are known is their work;
[details](crates/gear/README.md).

**Building:** [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then `cargo build --release`. See [docs/DESIGN.md](docs/DESIGN.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

**Licence:** [GNU GPL v3](LICENSE), as for Smooth. `motion`, `shapes` and `compose` can also be used under MIT or Apache 2.0.
Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0. Not affiliated with Microsoft or with the author of Smooth.
