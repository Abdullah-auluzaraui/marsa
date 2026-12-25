//! "Dentist tomorrow 3pm" / "Dentysta jutro 15:30" → a title, a day and maybe a time.
use crate::date::Date;
use crate::i18n::plain;
use crate::search::fold;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub day: Date,
    /// Minutes after midnight. `None` means a thing to do, not an appointment.
    pub minutes: Option<i64>,
}

const DAYS: [&[&str]; 7] = [
    &["monday", "mon", "poniedziałek", "poniedzialek", "pon"],
    &["tuesday", "tue", "wtorek", "wt"],
    &["wednesday", "wed", "środa", "środę", "sroda", "srode", "śr"],
    &["thursday", "thu", "czwartek", "czw"],
    &["friday", "fri", "piątek", "piatek", "pt"],
    &["saturday", "sat", "sobota", "sobotę", "sobote", "sob"],
    &["sunday", "sun", "niedziela", "niedzielę", "niedziele", "nd"],
];

/// The same days in Arabic, as `fold` leaves them.
const ARABIC_DAYS: [&[&str]; 7] = [&["الاثنين", "الاتنين"], &["الثلاثاء", "الثلاثا"], &["الاربعاء", "الاربعا"], &["الخميس"], &["الجمعه"], &["السبت"], &["الاحد"]];

/// Whether an hour with this word after it is in the afternoon.
fn half(word: &str, hour: i64) -> Option<bool> {
    Some(match word {
        "pm" | "م" | "مساء" | "العصر" | "المغرب" | "العشاء" => true,
        "am" | "ص" | "صباحا" | "الصبح" | "الفجر" => false,
        "الظهر" => !(10..12).contains(&hour),
        "الليل" | "بالليل" => (5..12).contains(&hour),
        _ => return None,
    })
}

fn time(tok: &str, after: Option<&str>) -> Option<i64> {
    let t = tok.to_lowercase();
    let (body, pm) = if let Some(w) = after {
        let hour = t.split([':', '.']).next()?.parse().ok()?;
        (t, Some(half(w, hour)?))
    } else if let Some(b) = t.strip_suffix('م') {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix('ص') {
        (b.to_string(), Some(false))
    } else if let Some(b) = t.strip_suffix("pm") {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b.to_string(), Some(false))
    } else {
        (t, None)
    };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
        Some(_) => return None,
        None if pm.is_some() => (body.parse().ok()?, 0),
        None => return None,
    };
    let h = match pm {
        Some(p) if (1..=12).contains(&h) => h % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

pub fn parse(text: &str, today: Date) -> Option<Entry> {
    let mut day = today;
    let mut minutes = None;
    let mut words: Vec<&str> = Vec::new();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < toks.len() {
        let raw = toks[i];
        let clean = |t: &str| plain(t).trim_matches([',', ';']).to_lowercase();
        let low = clean(raw);
        i += 1;
        if minutes.is_none() {
            // "3 pm"
            if let Some(m) = toks.get(i).and_then(|t| time(&low, Some(&clean(t)))) {
                minutes = Some(m);
                i += 1;
                drop_joiner(&mut words);
                continue;
            }
            if let Some(m) = time(&low, None) {
                minutes = Some(m);
                drop_joiner(&mut words);
                continue;
            }
        }
        if day == today {
            let ar: String = low.chars().map(fold).collect();
            let next: String = toks.get(i).map(|t| clean(t).chars().map(fold).collect()).unwrap_or_default();
            // Without the article "أحد" is somebody and "جمعة" a name, unless "يوم" says it is a day.
            let named = if words.last() == Some(&"يوم") && !ar.starts_with("ال") { format!("ال{ar}") } else { ar.clone() };
            let hit = match low.as_str() {
                _ if ar == "بعد" && ["بكره", "بكرا", "غد", "غدا"].contains(&next.as_str()) => {
                    i += 1;
                    Some(today.add(2))
                }
                _ if ["بكره", "بكرا", "غد", "غدا"].contains(&ar.as_str()) => Some(today.add(1)),
                "اليوم" => Some(today),
                "today" | "dzisiaj" | "dziś" | "dzis" => Some(today),
                "tomorrow" | "jutro" => Some(today.add(1)),
                "pojutrze" => Some(today.add(2)),
                _ => (0..7).find(|&d| DAYS[d].contains(&low.as_str()) || ARABIC_DAYS[d].contains(&named.as_str())).map(|wd| {
                    let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
                    today.add(if ahead == 0 { 7 } else { ahead })
                }),
            };
            if let Some(d) = hit {
                day = d;
                drop_joiner(&mut words);
                continue;
            }
        }
        words.push(raw);
    }
    let title = words.join(" ").trim_matches([',', '،', ' ']).to_string();
    (!title.is_empty()).then_some(Entry { title, day, minutes })
}

fn drop_joiner(words: &mut Vec<&str>) {
    while words.last().is_some_and(|w| ["at", "on", "o", "w", "we", "na", "@", "الساعة", "الساعه", "يوم", "في", "عند"].contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
}

/// `25`, `10m`, `1h 30m`, `90s`, `1:30` → seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t: String = plain(text).trim().chars().map(fold).collect();
    match t.as_str() {
        "ربع ساعه" => return Some(900),
        "نص ساعه" | "نصف ساعه" => return Some(1800),
        "ساعه" => return Some(3600),
        "ساعه ونص" | "ساعه ونصف" => return Some(5400),
        "ساعتين" => return Some(7200),
        _ => {}
    }
    // "ساعة و 30 دقيقة"
    let t = t.replace(" و", " ");
    if let Ok(m) = t.parse::<i64>() {
        return (1..=1440).contains(&m).then(|| m * 60);
    }
    if let Some((m, s)) = t.split_once(':') {
        let v = m.trim().parse::<i64>().ok()?.checked_mul(60)?.checked_add(s.trim().parse().ok()?)?;
        return (v > 0 && v <= DAY_MAX).then_some(v);
    }
    let (mut total, mut num) = (0i64, String::new());
    let mut unit = String::new();
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() && unit.is_empty() {
            return Some(());
        }
        let k = match unit.as_str() {
            "h" | "hr" | "hour" | "hours" | "godz" | "g" | "س" | "ساعه" | "ساعات" => 3600,
            "m" | "min" | "mins" | "minute" | "minutes" | "minut" | "د" | "دقيقه" | "دقايق" => 60,
            "s" | "sec" | "secs" | "sek" | "ث" | "ثانيه" | "ثواني" => 1,
            _ => return None,
        };
        total = total.checked_add(num.parse::<i64>().ok()?.checked_mul(k)?)?;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    (total > 0 && total <= DAY_MAX).then_some(total)
}
const DAY_MAX: i64 = 86_400;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("Dentist 3pm"), Some(("Dentist".into(), t, Some(900))));
        assert_eq!(p("Dentist at 3 pm tomorrow"), Some(("Dentist".into(), t.add(1), Some(900))));
        assert_eq!(p("Dentysta jutro o 15:30"), Some(("Dentysta".into(), t.add(1), Some(930))));
        assert_eq!(p("Call Sam on Friday"), Some(("Call Sam".into(), t.add(1), None)));
        assert_eq!(p("Obiad w czwartek 12.00"), Some(("Obiad".into(), t.add(7), Some(720))));
        assert_eq!(p("Buy 2 tickets"), Some(("Buy 2 tickets".into(), t, None)));
        assert_eq!(p("15:00"), None);
        for (s, title, day, m) in [
            ("موعد الأسنان بكرة الساعة ٣:٣٠ م", "موعد الأسنان", 1, Some(930)),
            ("اجتماع يوم الأحد 10 صباحًا", "اجتماع", 3, Some(600)),
            ("عشاء في يوم جمعة 9 الليل", "عشاء", 1, Some(1260)),
            ("قهوة بعد بكره 5م", "قهوة", 2, Some(1020)),
            ("غداء، غدًا 12 الظهر", "غداء", 1, Some(720)),
            ("دواء 12 الليل", "دواء", 0, Some(0)),
            ("3:30 موعد", "موعد", 0, Some(210)),
            ("كلم أحد من الدعم", "كلم أحد من الدعم", 0, None),
            ("شراء ٢ قلم", "شراء ٢ قلم", 0, None),
        ] {
            assert_eq!(p(s), Some((title.into(), t.add(day), m)), "{s}");
        }
        assert_eq!(p("  "), None);
    }
    #[test]
    fn durations() {
        for (s, v) in [
            ("25", 1500),
            ("10m", 600),
            ("1h 30m", 5400),
            ("1h30", 0),
            ("90s", 90),
            ("1:30", 90),
            ("5 min", 300),
            ("0", 0),
            ("abc", 0),
            ("99999999999999999999h", 0),
            ("١٥", 900),
            ("10 دقايق", 600),
            ("٥ دقائق", 300),
            ("1 ساعة و 30 دقيقة", 5400),
            ("نص ساعة", 1800),
            ("30 ث", 30),
            ("ساعتين", 7200),
        ] {
            assert_eq!(duration(s).unwrap_or(0), v, "{s}");
        }
    }
}
