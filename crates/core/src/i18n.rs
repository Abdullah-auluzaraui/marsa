//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tongue {
    #[default]
    English,
    Polish,
    Arabic,
}
use Tongue::*;

#[cfg(not(test))]
mod now {
    use super::Tongue;
    use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
    static NOW: AtomicU8 = AtomicU8::new(0);
    pub fn set(t: Tongue) {
        NOW.store(t as u8, Relaxed);
    }
    pub fn get() -> Tongue {
        match NOW.load(Relaxed) {
            1 => Tongue::Polish,
            2 => Tongue::Arabic,
            _ => Tongue::English,
        }
    }
}
/// Tests run side by side, and each needs a language of its own.
#[cfg(test)]
mod now {
    use super::Tongue;
    thread_local!(static NOW: std::cell::Cell<Tongue> = const { std::cell::Cell::new(Tongue::English) });
    pub fn set(t: Tongue) {
        NOW.set(t);
    }
    pub fn get() -> Tongue {
        NOW.get()
    }
}

pub fn speak(t: Tongue) {
    now::set(t);
}
pub fn tongue() -> Tongue {
    now::get()
}
pub fn polish() -> bool {
    tongue() == Polish
}
pub fn arabic() -> bool {
    tongue() == Arabic
}
/// Whether the interface is laid out from right to left.
/// Western digits and plain spaces, without the marks Arabic text carries.
pub fn plain(s: &str) -> String {
    let digit = |c: char, zero: char| char::from(b'0' + (c as u32 - zero as u32) as u8);
    s.chars()
        .filter_map(|c| match c {
            '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{640}' | '\u{64B}'..='\u{652}' | '٬' => None,
            '٠'..='٩' => Some(digit(c, '٠')),
            '۰'..='۹' => Some(digit(c, '۰')),
            '\u{A0}' | '\u{202F}' => Some(' '),
            '٫' => Some('.'),
            '٪' => Some('%'),
            '،' => Some(','),
            c => Some(c),
        })
        .collect()
}
pub fn rtl() -> bool {
    arabic()
}

type Table = HashMap<&'static str, &'static str>;
fn table(t: Tongue) -> &'static Table {
    static PL: OnceLock<Table> = OnceLock::new();
    static AR: OnceLock<Table> = OnceLock::new();
    let read = |s: &'static str| s.lines().filter_map(|l| l.split_once(" = ")).collect();
    if t == Arabic {
        AR.get_or_init(|| read(include_str!("ar.txt")))
    } else {
        PL.get_or_init(|| read(include_str!("pl.txt")))
    }
}

pub fn tr(en: &'static str) -> &'static str {
    match tongue() {
        English => en,
        t => table(t).get(en).copied().unwrap_or(en),
    }
}
pub fn known(en: &str, t: Tongue) -> bool {
    table(t).contains_key(en)
}

/// `n` of something, with the plural forms of each language: `plural(5, "app", "apps",
/// ["aplikacja", "aplikacje", "aplikacji"], ["تطبيق واحد", "تطبيقان", "تطبيقات", "تطبيقًا"])`.
/// The first two Arabic forms say how many by themselves.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3], ar: [&str; 4]) -> String {
    let word = match (tongue(), n, n % 10, n % 100) {
        (English, 1, ..) => one,
        (English, ..) => many,
        (Polish, 1, ..) => pl[0],
        (Polish, _, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
        (Polish, ..) => pl[2],
        (Arabic, 1, ..) => return ar[0].into(),
        (Arabic, 2, ..) => return ar[1].into(),
        (Arabic, _, _, 3..=10) => ar[2],
        (Arabic, ..) => ar[3],
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const MONTHS_AR: [&str; 12] = ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];
const DAYS_AR: [&str; 7] = ["الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت", "الأحد"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];

pub fn weekday(w: usize) -> &'static str {
    match tongue() {
        English => DAYS[w % 7],
        Polish => DAYS_PL[w % 7],
        Arabic => DAYS_AR[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match tongue() {
        English => &DAYS[w % 7][..3],
        Polish => SHORT_PL[w % 7],
        // Short enough as they are.
        Arabic => DAYS_AR[w % 7],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match tongue() {
        English => MONTHS[i],
        Polish => MONTHS_PL_NOM[i],
        Arabic => MONTHS_AR[i],
    }
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    let day = weekday(d.weekday());
    match tongue() {
        English => format!("{day}, {} {}", MONTHS[i], d.d),
        Polish => format!("{day}, {} {}", d.d, MONTHS_PL[i]),
        Arabic => format!("{day}، {} {}", d.d, MONTHS_AR[i]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p, ["ملف واحد", "ملفان", "ملفات", "ملفًا"]);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        speak(Polish);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        speak(Arabic);
        assert_eq!([f(1), f(2), f(3), f(10), f(11), f(105)], ["ملف واحد", "ملفان", "3 ملفات", "10 ملفات", "11 ملفًا", "105 ملفات"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "الخميس، 24 ديسمبر");
        speak(English);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
}
