<div dir="rtl">

# مرسى

شريط ويندوز 11 بشكل أخف وأنعم: يأخذ مكان شريط المهام وقائمة ابدأ وAlt+Tab والإعدادات السريعة. برنامج واحد صغير، بالعربية والإنجليزية، والاتجاه يتبدل مع اللغة.

## التثبيت

1. نزّل [Marsa-Setup.exe](https://github.com/Abdullah-auluzaraui/marsa/releases/latest/download/Marsa-Setup.exe) وافتحه.
2. إذا ظهر تحذير أزرق من ويندوز فالسبب أن الملف غير موقّع: اضغط **مزيد من المعلومات** ثم **تشغيل على أي حال**.
3. اختر اللغة والشكل، وانتهيت.

لإغلاقه: **الإعدادات ← حول ← إنهاء**، ويعود شريط ويندوز فورًا. ولإزالته: من **التطبيقات المثبتة** في ويندوز.

ولمن يفضل الأوامر:

| الأمر | ماذا يفعل |
|---|---|
| `marsa.exe --try` | يجربه بجانب شريط ويندوز، ولا يخفي شيئًا |
| `marsa.exe --quit` | يغلقه ويعيد شريط ويندوز |
| `marsa.exe --restore` | يعيد شريط ويندوز إذا بقي مخفيًا |
| `marsa.exe --uninstall` | يزيله |

يحتاج ويندوز 11 بمعالج x64. جُرّب على جهاز واحد فقط حتى الآن، إصدار ويندوز 26300.

## الخصوصية

لا حساب ولا تتبع. يسأل GitHub عن الإصدارات الجديدة ويمكن إيقاف ذلك، وما عداه (الطقس والتقاويم) لا يتصل بالإنترنت إلا إذا فعّلته. إعداداتك في `%LOCALAPPDATA%\Marsa`.

</div>

## Based on Smooth

Marsa is a modified version of [Smooth](https://github.com/fursonek/smooth) by fursonek and its contributors, changed since December 2026.
Smooth is the work this stands on; faults of this version are ours. What is different:

- Arabic, laid out from right to left, in place of Polish
- a keyboard language button that also follows Alt+Shift
- batteries of wireless mice and headsets, and the limits of Claude Code from the program itself
- restarting and shutting down from the search ask first; a file held over an icon brings its window up
- maximised windows stay off the bar on Windows build 26300

## Building

Get [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then `cargo build --release`. The program is `target\release\marsa.exe`.
[docs/DESIGN.md](docs/DESIGN.md) explains how it works, [CONTRIBUTING.md](CONTRIBUTING.md) how to change it.

## Licence

[GNU GPL, version 3](LICENSE), as for Smooth. Whoever gets the program may also have its source, change it and pass it on.
`motion`, `shapes` and `compose` can be used under MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.
Not affiliated with Microsoft.
