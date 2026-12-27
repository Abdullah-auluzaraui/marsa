//! Money inside search: `100 usd to sar`, `$20 in euro`, `٥٠ ألف ريال يمني بالسعودي`.
use crate::{i18n, search, units};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The code, and its names: how it is written first, then what else is typed; in English and in Arabic.
/// A name that several countries share stands with the one that is meant most often around here.
type Money = (&'static str, &'static str, &'static str);
#[rustfmt::skip]
const ALL: &[Money] = &[
    ("SAR", "saudi riyal,riyal,riyals,saudi,saudi riyals", "ريال سعودي,ريال,ريالات,سعودي,ر.س"),
    ("USD", "us dollar,dollar,dollars,us dollars,us usd,bucks", "دولار أمريكي,دولار,دولارات,دولار اميركي"),
    ("EUR", "euro,euros", "يورو"),
    ("GBP", "british pound,pound,pounds,sterling,pound sterling,british pounds,quid", "جنيه إسترليني,استرليني,باوند,باوند استرليني,جنيه بريطاني"),
    ("AED", "uae dirham,dirham,dirhams,emirati dirham", "درهم إماراتي,درهم,دراهم,اماراتي"),
    ("KWD", "kuwaiti dinar,dinar,dinars", "دينار كويتي,دينار,دنانير,كويتي"),
    ("QAR", "qatari riyal,qatari riyals", "ريال قطري,قطري"),
    ("BHD", "bahraini dinar,bahraini dinars", "دينار بحريني,بحريني"),
    ("OMR", "omani rial,omani riyal,omani rials", "ريال عماني,عماني"),
    ("YER", "yemeni rial,yemeni riyal,yemeni rials", "ريال يمني,يمني"),
    ("EGP", "egyptian pound,egyptian pounds", "جنيه مصري,جنيه,جنيهات,مصري"),
    ("JOD", "jordanian dinar,jordanian dinars", "دينار أردني,اردني"),
    ("IQD", "iraqi dinar,iraqi dinars", "دينار عراقي,عراقي"),
    ("SYP", "syrian pound,syrian lira", "ليرة سورية,سوري"),
    ("LBP", "lebanese pound,lebanese lira", "ليرة لبنانية,لبناني"),
    ("SDG", "sudanese pound", "جنيه سوداني,سوداني"),
    ("MAD", "moroccan dirham", "درهم مغربي,مغربي"),
    ("TND", "tunisian dinar", "دينار تونسي,تونسي"),
    ("DZD", "algerian dinar", "دينار جزائري,جزائري"),
    ("LYD", "libyan dinar", "دينار ليبي,ليبي"),
    ("TRY", "turkish lira,lira,liras", "ليرة تركية,ليرة,ليرات,تركي"),
    ("INR", "indian rupee,rupee,rupees,indian rupees", "روبية هندية,روبية,روبيات,هندي"),
    ("PKR", "pakistani rupee,pakistani rupees", "روبية باكستانية,باكستاني"),
    ("BDT", "bangladeshi taka,taka", "تاكا بنغلاديشي,تاكا"),
    ("LKR", "sri lankan rupee", "روبية سريلانكية"),
    ("IRR", "iranian rial", "ريال إيراني,ايراني"),
    ("AFN", "afghan afghani,afghani", "أفغاني"),
    ("ETB", "ethiopian birr,birr", "بر إثيوبي,بر"),
    ("JPY", "japanese yen,yen", "ين ياباني,ين"),
    ("CNY", "chinese yuan,yuan,rmb,renminbi", "يوان صيني,يوان"),
    ("KRW", "south korean won,won,korean won", "وون كوري,وون"),
    ("IDR", "indonesian rupiah,rupiah", "روبية إندونيسية"),
    ("MYR", "malaysian ringgit,ringgit", "رينغيت ماليزي,رينغيت,رنجت"),
    ("PHP", "philippine peso", "بيزو فلبيني"),
    ("THB", "thai baht,baht", "بات تايلندي,بات"),
    ("VND", "vietnamese dong,dong", "دونغ فيتنامي,دونغ"),
    ("SGD", "singapore dollar", "دولار سنغافوري"),
    ("HKD", "hong kong dollar", "دولار هونغ كونغ"),
    ("TWD", "taiwan dollar", "دولار تايواني"),
    ("AUD", "australian dollar,australian dollars", "دولار أسترالي"),
    ("NZD", "new zealand dollar", "دولار نيوزيلندي"),
    ("CAD", "canadian dollar,canadian dollars", "دولار كندي"),
    ("CHF", "swiss franc,franc,francs", "فرنك سويسري,فرنك"),
    ("SEK", "swedish krona,krona", "كرونة سويدية,كرونة"),
    ("NOK", "norwegian krone", "كرونة نرويجية"),
    ("DKK", "danish krone,krone", "كرونة دنماركية"),
    ("PLN", "polish zloty,zloty", "زلوتي بولندي,زلوتي"),
    ("CZK", "czech koruna,koruna", "كرونة تشيكية"),
    ("HUF", "hungarian forint,forint", "فورنت مجري"),
    ("RON", "romanian leu", "ليو روماني"),
    ("UAH", "ukrainian hryvnia,hryvnia", "هريفنيا أوكرانية"),
    ("RUB", "russian ruble,ruble,rubles,rouble", "روبل روسي,روبل"),
    ("BRL", "brazilian real", "ريال برازيلي"),
    ("MXN", "mexican peso,peso,pesos", "بيزو مكسيكي,بيزو"),
    ("ARS", "argentine peso", "بيزو أرجنتيني"),
    ("ZAR", "south african rand,rand", "راند جنوب أفريقي,راند"),
    ("NGN", "nigerian naira,naira", "نايرا نيجيرية,نايرا"),
    ("KES", "kenyan shilling", "شلن كيني"),
];
const SIGNS: &[(char, &str)] = &[('$', "usd"), ('€', "eur"), ('£', "gbp"), ('¥', "jpy"), ('₺', "try"), ('₹', "inr"), ('₽', "rub"), ('₩', "krw"), ('﷼', "sar"), ('\u{20c1}', "sar")];
/// Said around the question, and nothing to do with it.
const FILLERS: &[&str] = &["كم", "يساوي", "تساوي", "يعادل", "حول", "تحويل", "من", "ب", "convert", "into", "="];
const TIMES: &[(&str, f64)] = &[("k", 1e3), ("thousand", 1e3), ("الف", 1e3), ("الاف", 1e3), ("million", 1e6), ("مليون", 1e6), ("ملايين", 1e6), ("billion", 1e9), ("مليار", 1e9), ("مليارات", 1e9)];

/// What one dollar is worth, as the server last said it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rates {
    /// When they were made, and when there will be newer ones: seconds since 1970.
    pub at: i64,
    pub next: i64,
    pub rates: BTreeMap<String, f64>,
}
impl Rates {
    pub fn read(json: &str) -> Option<Rates> {
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        if v["result"] != "success" || v["base_code"] != "USD" {
            return None;
        }
        let rates: BTreeMap<_, _> = v["rates"].as_object()?.iter().filter_map(|(k, r)| Some((k.clone(), r.as_f64().filter(|r| r.is_finite() && *r > 0.0)?))).collect();
        (!rates.is_empty()).then_some(Rates { at: v["time_last_update_unix"].as_i64()?, next: v["time_next_update_unix"].as_i64()?, rates })
    }
}

/// So much of one currency, to be told in another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Question {
    amount: f64,
    from: &'static Money,
    to: &'static Money,
}
impl Question {
    /// How much that is, and what a single one is worth.
    pub fn answer(&self, r: &Rates) -> Option<(f64, f64)> {
        let one = r.rates.get(self.to.0)? / r.rates.get(self.from.0)?;
        Some((rounded(self.amount * one, 2), rounded(one, 4))).filter(|a| a.0.is_finite() && a.1.is_finite())
    }
    pub fn from(&self) -> &'static str {
        written(self.from)
    }
    pub fn to(&self) -> &'static str {
        written(self.to)
    }
}
fn written(m: &Money) -> &'static str {
    if i18n::arabic() {
        m.2.split(',').next().unwrap_or(m.0)
    } else {
        m.0
    }
}
/// Cents are enough for a sum, but what is worth less than one keeps four digits.
fn rounded(v: f64, cents: i32) -> f64 {
    let digits = if v.abs() >= 1.0 { cents } else { (3 - v.abs().max(1e-12).log10().floor() as i32).clamp(2, 10) };
    let p = 10f64.powi(digits);
    (v * p).round() / p
}

/// What is asked for, if it is about money. Both currencies have to be there.
pub fn question(src: &str) -> Option<Question> {
    let mut s = String::new();
    for c in i18n::plain(src).to_lowercase().chars().map(search::fold) {
        match SIGNS.iter().find(|x| x.0 == c) {
            Some((_, code)) => s.extend([" ", code, " "]),
            None => s.push(c),
        }
    }
    let mut words: Vec<&str> = s.split_whitespace().filter(|w| !FILLERS.contains(w)).collect();
    // "$100", "usd 100".
    if words.len() > 1 && find(words[0]).is_some() && words[1].starts_with(|c: char| c.is_ascii_digit()) {
        words.swap(0, 1);
    }
    let (n, (times, from, to)) = units::asked(&words.join(" "), |a, b| {
        let (times, a) = a.split_once(' ').and_then(|(w, rest)| Some((TIMES.iter().find(|t| t.0 == w)?.1, rest))).unwrap_or((1.0, a));
        Some((times, find(a)?, find(b)?))
    })?;
    (from.0 != to.0).then_some(Question { amount: n * times, from, to })
}
fn find(name: &str) -> Option<&'static Money> {
    let is = |w: &str| ALL.iter().find(|m| m.0.eq_ignore_ascii_case(w) || m.1.split(',').any(|n| n == w) || m.2.split(',').any(|n| n.chars().map(search::fold).eq(w.chars())));
    // "بالريال السعودي": each word can have its article.
    let bare = name.split(' ').map(|w| w.strip_prefix("ال").unwrap_or(w)).collect::<Vec<_>>().join(" ");
    is(name).or_else(|| is(&bare)).or_else(|| ["بال", "لل", "ب", "ل"].iter().find_map(|p| is(bare.strip_prefix(p)?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    const JSON: &str = r#"{"result":"success","time_last_update_unix":1798329751,"time_next_update_unix":1798417981,"base_code":"USD","rates":{"USD":1,"SAR":3.75,"EUR":0.9375,"YER":250,"EGP":50,"KWD":0.3,"XXX":0}}"#;
    #[test]
    fn money_becomes_other_money() {
        let r = Rates::read(JSON).unwrap();
        assert_eq!((r.at, r.next, r.rates.len()), (1798329751, 1798417981, 6));
        let ok = |s: &str, v: f64, to: &str| {
            let q = question(s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!((q.answer(&r).unwrap().0, q.to()), (v, to), "{s}");
        };
        ok("100 usd to sar", 375.0, "SAR");
        ok("100usd sar", 375.0, "SAR");
        ok("$100 in riyal", 375.0, "SAR");
        ok("100$ to sar", 375.0, "SAR");
        ok("usd 1,500 = sar", 5625.0, "SAR");
        ok("€20 to dollars", 21.33, "USD");
        ok("100 US$ to sar", 375.0, "SAR");
        ok("100 usd into sar", 375.0, "SAR");
        ok("100 دولار ب ريال", 375.0, "SAR");
        ok("2k usd to sar", 7500.0, "SAR");
        ok("1.5 million egyptian pounds in saudi riyals", 112500.0, "SAR");
        ok("١٠٠ دولار بالريال", 375.0, "SAR");
        ok("100 دولار إلى ريال سعودي", 375.0, "SAR");
        ok("100 دولار بالريال السعودي", 375.0, "SAR");
        ok("كم 100 دولار بالريال", 375.0, "SAR");
        ok("100 دولار كم يساوي بالسعودي", 375.0, "SAR");
        ok("50 ألف ريال يمني بالسعودي", 750.0, "SAR");
        ok("3 ملايين ريال يمني للدولار", 12000.0, "USD");
        ok("10 دينار كويتي بالجنيه المصري", 1666.67, "EGP");
        ok("1 ريال يمني بالدولار", 0.004, "USD");
        ok("1 ريال يمني باليورو", 0.00375, "EUR");
        for not in ["100 usd", "100", "usd to sar", "10 km in miles", "5 كيلو بالباوند", "100 usd to usd", "100 usd to go", "20 min", "", "$", "1/0 usd in sar", "100 تومان بالدولار"]
        {
            assert_eq!(question(not), None, "{not}");
        }
        assert_eq!(question("100 eur to usd").unwrap().answer(&r), Some((106.67, 1.0667)), "a single one is told more exactly");
        assert_eq!(question("5 usd to jpy").unwrap().answer(&r), None, "the server does not know it");
    }
    #[test]
    fn a_wrong_answer_is_none() {
        for bad in ["", "{}", "[]", r#"{"result":"error"}"#, &JSON.replace("\"USD\",\"rates\"", "\"EUR\",\"rates\""), &JSON.replace("1798417981", "null")] {
            assert_eq!(Rates::read(bad), None, "{bad}");
        }
    }
    #[test]
    fn no_name_means_two_currencies() {
        let mut seen = std::collections::HashSet::new();
        for m in ALL {
            for n in [m.0].into_iter().chain(m.1.split(',')).chain(m.2.split(',')) {
                let n: String = n.chars().map(search::fold).collect();
                assert!(seen.insert(n.clone()), "{n}");
                assert_eq!(find(&n).map(|f| f.0), Some(m.0), "{n}");
            }
        }
    }
}
