//! Cities out of the names Windows has for time zones, like "(UTC+03:00) Kuwait, Riyadh".
use crate::search::{best, readings};

/// The cities that fit what was typed: their name, and which of the zones they are in.
pub fn cities<'a>(zones: &'a [(String, String)], query: &str) -> Vec<(&'a str, &'a str)> {
    let typed = readings(query.trim());
    let mut v: Vec<(i32, &str, &str)> = zones
        .iter()
        .flat_map(|(key, name)| {
            let names = name.split_once(") ").map_or(name.as_str(), |n| n.1);
            names.split([',', '،']).map(move |c| (c.trim(), key.as_str()))
        })
        .filter_map(|(city, key)| Some((best(&typed, city)?, city, key)))
        .collect();
    v.sort_by_key(|x| -x.0);
    v.into_iter().map(|x| (x.1, x.2)).collect()
}

/// The time elsewhere, `ahead` seconds ahead of the clock here: minutes of the day, and how many days from the one here.
pub fn there(now: i64, ahead: i64) -> (i64, i64) {
    let day = |t: i64| crate::date::Date::of(t).days();
    (crate::date::minutes(now + ahead), day(now + ahead) - day(now))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    #[test]
    fn cities_are_found_by_name() {
        let z = [("Arab Standard Time", "(UTC+03:00) Kuwait, Riyadh"), ("Tokyo Standard Time", "(UTC+09:00) Osaka, Sapporo, Tokyo"), ("UTC", "(UTC) Coordinated Universal Time")]
            .map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(cities(&z, "riy"), [("Riyadh", "Arab Standard Time")]);
        assert_eq!(cities(&z, "tokyo")[0], ("Tokyo", "Tokyo Standard Time"));
        assert!(cities(&z, "zzz").is_empty());
    }
    #[test]
    fn it_may_be_tomorrow_there() {
        let d = Date::new(2026, 12, 27);
        assert_eq!(there(d.at(20 * 60), 9 * 3600), (5 * 60, 1));
        assert_eq!(there(d.at(60), -5 * 3600), (20 * 60, -1));
    }
}
