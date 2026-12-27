//! Units inside search: `10 km in miles`, `72f to c`, `٥ كيلو بالباوند`.
use crate::{calc, i18n, search};
use Kind::*;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Length,
    Area,
    Volume,
    Mass,
    Heat,
    Speed,
    Time,
    Data,
    Rate,
    Energy,
    Pressure,
}

/// Kind, how many of the basic unit it is, and its names: how it is written first, then what else is typed; in Arabic as well.
type Unit = (Kind, f64, &'static str, &'static str);
#[rustfmt::skip]
const UNITS: &[Unit] = &[
    (Length, 1.0, "m,meter,meters,metre,metres", "م,متر,امتار"),
    (Length, 1000.0, "km,kilometer,kilometers,kilometre,kilometres,kms", "كم,كيلومتر,كيلو متر,كيلو"),
    (Length, 0.01, "cm,centimeter,centimeters,centimetre,centimetres", "سم,سنتيمتر,سنتي,سانتي"),
    (Length, 0.001, "mm,millimeter,millimeters,millimetre,millimetres", "مم,مليمتر,ملي"),
    (Length, 0.0254, "in,inch,inches,\"", "بوصة,انش,بوصات"),
    (Length, 0.3048, "ft,foot,feet,'", "قدم,اقدام"),
    (Length, 0.9144, "yd,yard,yards", "ياردة,ياردات"),
    (Length, 1609.344, "mi,mile,miles", "ميل,اميال"),
    (Length, 1852.0, "nmi,nautical mile,nautical miles", "ميل بحري"),
    (Area, 1.0, "m²,m2,sqm,sq m,square meter,square meters,square metre,square metres", "م²,متر مربع,م2"),
    (Area, 1e6, "km²,km2,sq km,square kilometer,square kilometers", "كم²,كيلومتر مربع,كم2,كيلو مربع"),
    (Area, 0.09290304, "ft²,ft2,sqft,sq ft,square foot,square feet", "قدم²,قدم مربع"),
    (Area, 4046.8564224, "acre,acres", "إيكر,أكر"),
    (Area, 1e4, "ha,hectare,hectares", "هكتار"),
    (Area, 1000.0, "dunam,dunams", "دونم"),
    (Volume, 1.0, "l,liter,liters,litre,litres", "لتر,لترات"),
    (Volume, 0.001, "ml,milliliter,milliliters,millilitre,millilitres", "مل,ملليلتر,مليلتر"),
    (Volume, 1000.0, "m³,m3,cubic meter,cubic meters,cubic metre,cubic metres", "م³,متر مكعب,م3"),
    (Volume, 3.785411784, "gal,gallon,gallons", "جالون,غالون"),
    (Volume, 0.2365882365, "cup,cups", "كوب,اكواب"),
    (Volume, 0.0295735295625, "fl oz,floz", "أونصة سائلة"),
    (Volume, 0.01478676478125, "tbsp,tablespoon,tablespoons", "ملعقة كبيرة"),
    (Volume, 0.00492892159375, "tsp,teaspoon,teaspoons", "ملعقة صغيرة"),
    (Mass, 1.0, "kg,kilogram,kilograms,kilo,kilos,kgs", "كجم,كيلوجرام,كيلوغرام,كيلو,كغ,كغم,كيلو جرام,كيلو غرام"),
    (Mass, 0.001, "g,gram,grams", "جم,جرام,غرام,غ,غم,جرامات,غرامات"),
    (Mass, 1e-6, "mg,milligram,milligrams", "ملجم,مليجرام,مليغرام,ملغ,ملغم"),
    (Mass, 1000.0, "t,ton,tons,tonne,tonnes", "طن,اطنان"),
    (Mass, 0.45359237, "lb,lbs,pound,pounds", "رطل,باوند,ارطال,رطلا"),
    (Mass, 0.028349523125, "oz,ounce,ounces", "أونصة,اونصات"),
    (Heat, 1.0, "°C,c,celsius", "°م,مئويه,مئوي,سيليزيوس"),
    (Heat, 5.0 / 9.0, "°F,f,fahrenheit", "°ف,فهرنهايت,ف"),
    (Heat, 1.0, "K,k,kelvin", "كلفن"),
    (Speed, 1.0 / 3.6, "km/h,kmh,kph,kmph", "كم/س,كم في الساعه,كم بالساعه"),
    (Speed, 0.44704, "mph,mi/h,miles per hour", "ميل/س,ميل في الساعه,ميل بالساعه"),
    (Speed, 1.0, "m/s,mps", "م/ث"),
    (Speed, 1852.0 / 3600.0, "kn,knot,knots,kt", "عقدة"),
    (Time, 1.0, "s,sec,secs,second,seconds", "ث,ثانيه,ثواني"),
    (Time, 60.0, "min,mins,minute,minutes", "د,دقيقه,دقايق,دقائق"),
    (Time, 3600.0, "h,hr,hrs,hour,hours", "س,ساعه,ساعات"),
    (Time, 86400.0, "days,day,d", "يوم,ايام"),
    (Time, 604800.0, "weeks,week,wk", "اسبوع,اسابيع"),
    (Time, 31536000.0, "years,year,yr", "سنه,سنوات,سنين"),
    (Data, 1.0, "B,b,byte,bytes", "بايت"),
    (Data, 1e3, "KB,kb,kilobyte,kilobytes", "كيلوبايت,كيلو بايت"),
    (Data, 1e6, "MB,mb,megabyte,megabytes", "ميجابايت,ميجا,ميغابايت,ميغا,ميجا بايت"),
    (Data, 1e9, "GB,gb,gigabyte,gigabytes", "جيجابايت,جيجا,غيغابايت,جيجا بايت,قيقا"),
    (Data, 1e12, "TB,tb,terabyte,terabytes", "تيرابايت,تيرا,تيرا بايت"),
    (Data, 1048576.0, "MiB,mib", "MiB"),
    (Data, 1073741824.0, "GiB,gib", "GiB"),
    (Data, 1099511627776.0, "TiB,tib", "TiB"),
    (Rate, 125e3, "Mbps,mbps,mbit/s,megabits", "ميجابت,ميجابت/ث,ميغابت"),
    (Rate, 125e6, "Gbps,gbps,gbit/s,gigabits", "جيجابت,جيجابت/ث"),
    (Rate, 1e6, "MB/s,mb/s", "ميجابايت/ث,ميجا/ث"),
    (Energy, 1.0, "kJ,kj,kilojoule,kilojoules", "كيلوجول"),
    (Energy, 4.184, "kcal,calories,cal", "سعرة,سعرات,سعره حراريه,كالوري"),
    (Energy, 3600.0, "kWh,kwh", "كيلوواط ساعه,كيلو واط ساعه"),
    (Pressure, 1.0, "bar,bars", "بار"),
    (Pressure, 0.0689475729, "psi", "رطل/بوصة"),
    (Pressure, 0.01, "kPa,kpa", "كيلوباسكال"),
    (Pressure, 1.01325, "atm", "ضغط جوي"),
];

/// Nothing that is not asked for: both the unit and what it should become have to be there.
pub fn convert(src: &str) -> Option<(f64, &'static str)> {
    let s: String = i18n::plain(src).to_lowercase().chars().map(search::fold).collect();
    let (n, (from, to)) = asked(&s, pair)?;
    let zero = |u: &Unit| if u.0 != Heat { 0.0 } else { [273.15, 459.67, 0.0][["°C", "°F", "K"].iter().position(|n| u.2.starts_with(n)).unwrap_or(2)] };
    let v = (n + zero(from)) * from.1 / to.1 - zero(to);
    Some((rounded(v), if i18n::arabic() { to.3 } else { to.2 }.split(',').next().unwrap_or_default()))
}
/// A number, what it is of, and what that should become; `pair` knows the names.
pub(crate) fn asked<T>(s: &str, pair: impl Fn(&str, &str) -> Option<T>) -> Option<(f64, T)> {
    let (num, rest) = s.trim().split_at(s.trim().find(|c: char| !(c.is_ascii_digit() || " .,+-*/()".contains(c)))?);
    let num = calc::thousands(num.trim()).replace(',', ".");
    let n: f64 = num.parse().ok().or_else(|| calc::eval(&num)).filter(|n: &f64| n.is_finite())?;
    let words: Vec<&str> = rest.split_whitespace().filter(|w| *w != "=").collect();
    let found = (1..words.len()).find_map(|i| {
        let (a, b) = (words[..i].join(" "), &words[i..]);
        // "in" is an inch as well, so what follows is tried with and without it.
        let ends = [b.strip_prefix(&["in"]), b.strip_prefix(&["to"]), b.strip_prefix(&["الي"]), Some(b)];
        ends.into_iter().flatten().find_map(|b| pair(&a, &b.join(" ")))
    })?;
    Some((n, found))
}
/// "كيلو" is a weight and a distance: the other unit tells which.
fn pair(a: &str, b: &str) -> Option<(&'static Unit, &'static Unit)> {
    UNITS.iter().filter(|u| named(u, a)).find_map(|a| UNITS.iter().find(|u| u.0 == a.0 && named(u, b)).map(|b| (a, b)))
}
fn named(u: &Unit, word: &str) -> bool {
    let is = |w: &str| u.2.split(',').chain(u.3.split(',')).any(|n| n.chars().map(search::fold).eq(w.chars()));
    is(word) || ["بال", "لل", "ال", "ب", "ل", "°"].iter().any(|p| word.strip_prefix(p).is_some_and(is))
}
/// Six digits say all there is to say.
fn rounded(v: f64) -> f64 {
    let p = 10f64.powi((5 - v.abs().max(1e-12).log10().floor() as i32).clamp(0, 12));
    (v * p).round() / p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units_become_others() {
        let ok = |s: &str, v: f64, to: &str| assert_eq!(convert(s), Some((v, to)), "{s}");
        ok("10 km in miles", 6.21371, "mi");
        ok("10km to mi", 6.21371, "mi");
        ok("72f in c", 22.2222, "°C");
        ok("-40 °C to F", -40.0, "°F");
        ok("0 c in kelvin", 273.15, "K");
        ok("5 in in cm", 12.7, "cm");
        ok("5 in to cm", 12.7, "cm");
        ok("5 cm in in", 1.9685, "in");
        ok("1,500 m = km", 1.5, "km");
        ok("3/4 inch in mm", 19.05, "mm");
        ok("6 ft in m", 1.8288, "m");
        ok("100 mbps in mb/s", 12.5, "MB/s");
        ok("2 sq ft in square meters", 0.185806, "m²");
        ok("٥ كيلو بالباوند", 11.0231, "lb");
        ok("٥ كيلو إلى ميل", 3.10686, "mi");
        ok("70 كجم بالرطل", 154.324, "lb");
        ok("100 فهرنهايت مئوية", 37.7778, "°C");
        ok("120 كم في الساعة إلى ميل في الساعة", 74.5645, "mph");
        for not in ["10 km", "20 min", "10", "km in miles", "10 kg in km", "3 idiots in space", "7 zip to go", "", "1/0 km in m"] {
            assert_eq!(convert(not), None, "{not}");
        }
    }
    #[test]
    fn no_name_means_two_things_of_a_kind() {
        for (i, a) in UNITS.iter().enumerate() {
            for n in a.2.split(',').chain(a.3.split(',')) {
                assert!(!UNITS[i + 1..].iter().any(|b| b.0 == a.0 && b.2.split(',').chain(b.3.split(',')).any(|m| m == n)), "{n}");
            }
        }
    }
}
