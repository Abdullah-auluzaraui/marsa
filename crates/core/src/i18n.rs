//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tongue {
    #[default]
    English,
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
            1 => Tongue::Arabic,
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
pub fn arabic() -> bool {
    tongue() == Arabic
}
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
/// Whether the interface is laid out from right to left.
pub fn rtl() -> bool {
    arabic()
}

type Table = HashMap<&'static str, &'static str>;
fn table() -> &'static Table {
    static AR: OnceLock<Table> = OnceLock::new();
    AR.get_or_init(|| include_str!("ar.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

pub fn tr(en: &'static str) -> &'static str {
    match tongue() {
        English => en,
        Arabic => table().get(en).copied().unwrap_or(en),
    }
}
pub fn known(en: &str) -> bool {
    table().contains_key(en)
}

/// `n` of something, with the plural forms of each language: `plural(5, "app", "apps",
/// ["تطبيق واحد", "تطبيقان", "تطبيقات", "تطبيقًا"])`.
/// The first two Arabic forms say how many by themselves.
pub fn plural(n: u64, one: &str, many: &str, ar: [&str; 4]) -> String {
    let word = match (tongue(), n, n % 100) {
        (English, 1, ..) => one,
        (English, ..) => many,
        (Arabic, 1, ..) => return ar[0].into(),
        (Arabic, 2, ..) => return ar[1].into(),
        (Arabic, _, 3..=10) => ar[2],
        (Arabic, ..) => ar[3],
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS_AR: [&str; 12] = ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];
const DAYS_AR: [&str; 7] = ["الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت", "الأحد"];

pub fn weekday(w: usize) -> &'static str {
    match tongue() {
        English => DAYS[w % 7],
        Arabic => DAYS_AR[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match tongue() {
        English => &DAYS[w % 7][..3],
        // Short enough as they are.
        Arabic => DAYS_AR[w % 7],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match tongue() {
        English => MONTHS[i],
        Arabic => MONTHS_AR[i],
    }
}
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `الخميس، 24 ديسمبر`.
pub fn long_date(d: crate::date::Date) -> String {
    let day = weekday(d.weekday());
    match tongue() {
        English => format!("{day}, {}", short_date(d)),
        Arabic => format!("{day}، {}", short_date(d)),
    }
}
/// `December 24` / `24 ديسمبر`.
pub fn short_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    match tongue() {
        English => format!("{} {}", MONTHS[i], d.d),
        Arabic => format!("{} {}", d.d, MONTHS_AR[i]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let f = |n| plural(n, "file", "files", ["ملف واحد", "ملفان", "ملفات", "ملفًا"]);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        speak(Arabic);
        assert_eq!([f(1), f(2), f(3), f(10), f(11), f(105)], ["ملف واحد", "ملفان", "3 ملفات", "10 ملفات", "11 ملفًا", "105 ملفات"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "الخميس، 24 ديسمبر");
        speak(English);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
}
