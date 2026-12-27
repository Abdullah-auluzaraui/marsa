//! Parsers for the few things that come from the network, and for Steam's own files.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

/// Open-Meteo's geocoding answer: every town of that name, so the user can pick.
pub fn towns(json: &str) -> Vec<Town> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let region = [s(t, "admin1"), s(t, "country")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            Some(Town { name: s(t, "name"), region, lat: t["latitude"].as_f64()?, lon: t["longitude"].as_f64()? })
        })
        .collect()
}

/// The name of a song without what videos add to it: “(Official Video)”, “ft. …”.
pub(crate) fn plain(title: &str) -> String {
    let (mut out, mut deep) = (String::new(), 0);
    for c in title.chars() {
        match c {
            '(' | '[' => deep += 1,
            ')' | ']' => deep -= 1,
            _ if deep <= 0 => out.push(c),
            _ => {}
        }
    }
    let low = out.to_ascii_lowercase();
    let end = [" ft.", " ft ", " feat"].iter().filter_map(|m| low.find(m)).min().unwrap_or(out.len());
    out[..end].trim().to_string()
}
/// What to search for.
pub fn song(title: &str, artist: &str) -> String {
    format!("{} {artist}", plain(title)).trim().to_string()
}
/// Letters and numbers only, words apart by one space.
pub(crate) fn words(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_alphanumeric() { crate::search::fold(c) } else { ' ' }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// The consonants of an Arabic name, the same whether it is written in Arabic or in Latin letters.
pub(crate) fn bones(s: &str) -> String {
    let mut out = String::new();
    let low = s.to_lowercase();
    let mut it = low.chars().peekable();
    while let Some(c) = it.next() {
        // “sh”, “kh”, “gh”, “th” and “dh” are one letter each.
        let two = it.peek() == Some(&'h');
        let b = match c {
            'ب' => 'b',
            'ت' | 'ط' => 't',
            'ث' => 'θ',
            't' if two => 'θ',
            'ج' | 'g' if !two => 'j',
            'ح' | 'ه' => 'h',
            'خ' => 'x',
            'k' if two => 'x',
            'د' | 'ض' => 'd',
            'ذ' | 'ظ' => 'z',
            'd' if two => 'z',
            'ر' => 'r',
            'ز' => 'z',
            'س' | 'ص' => 's',
            'ش' => 'š',
            's' if two => 'š',
            'غ' => 'ğ',
            'g' => 'ğ',
            'ف' => 'f',
            'ق' | 'ك' | 'q' => 'k',
            'ل' => 'l',
            'م' => 'm',
            'ن' => 'n',
            'b' | 't' | 'j' | 'h' | 'k' | 'd' | 'z' | 'r' | 's' | 'f' | 'l' | 'm' | 'n' => c,
            _ => continue,
        };
        if two && matches!(c, 't' | 'k' | 'd' | 's' | 'g') {
            it.next();
        }
        if !out.ends_with(b) {
            out.push(b);
        }
    }
    out
}

/// Whether somebody of that name is among these words, in either kind of letters.
pub(crate) fn same_singer(name: &str, among: &str) -> bool {
    let (a, b) = (words(name), words(among));
    let bone = |w: &str| Some(bones(w)).filter(|b| b.chars().count() > 1);
    a.split(' ').any(|w| w.chars().count() > 2 && w != "the" && b.split(' ').any(|s| s == w || s.is_ascii() != w.is_ascii() && bone(s).is_some_and(|s| Some(s) == bone(w))))
}

/// The address of the cover in an answer of Apple's search. It lists what is only similar too, so the
/// names have to agree: a wrong cover is worse than a small one.
pub fn cover(json: &str, title: &str, artist: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let arabic = |s: &str| s.chars().any(|c| ('\u{620}'..='\u{64a}').contains(&c));
    // Videos are often called “Artist - Title”.
    let ours: Vec<String> = plain(title).replace(" | ", " - ").replace(" – ", " - ").split(" - ").map(|s| if arabic(s) { bones(s) } else { words(s) }).filter(|s| !s.is_empty()).collect();
    let singers = words(artist);
    let fits = |r: &&Value| {
        let (Some(t), Some(a)) = (r["trackName"].as_str(), r["artistName"].as_str()) else { return false };
        let t = plain(t.split(" - ").next().unwrap_or(t));
        if arabic(title) && !arabic(&t) {
            let t = bones(&t);
            // Two consonants say too little.
            return ours.iter().any(|o| o.chars().count() > 2 && t.starts_with(o.as_str()));
        }
        let t = if arabic(title) { bones(&t) } else { words(&t) };
        let theirs = words(a);
        ours.contains(&t) && theirs.split(' ').any(|w| w.len() > 2 && w != "the" && singers.split(' ').any(|s| s == w))
    };
    let all: Vec<&Value> = v["results"].as_array()?.iter().filter(fits).collect();
    // The song itself rather than a concert or a remix.
    let exact = all.iter().find(|r| r["trackName"].as_str().is_some_and(|t| words(t) == words(title)));
    let url = exact.or(all.first())?["artworkUrl100"].as_str()?;
    let host = url.strip_prefix("https://")?.split('/').next()?;
    (host.ends_with(".mzstatic.com")).then(|| url.replace("/100x100bb.", "/800x800bb."))
}

/// The id of a video on YouTube's page of results: the one with this very title, from this very channel.
// shortcut: reads the data inside the page, which YouTube may change; then nothing is found and the small cover stays.
pub fn video(page: &str, title: &str, channel: &str) -> Option<String> {
    fn find(v: &Value, fits: &dyn Fn(&Value) -> bool) -> Option<String> {
        match v {
            Value::Object(o) => match o.get("videoRenderer").filter(|r| fits(r)) {
                Some(r) => r["videoId"].as_str().map(str::to_string),
                None => o.values().find_map(|v| find(v, fits)),
            },
            Value::Array(a) => a.iter().find_map(|v| find(v, fits)),
            _ => None,
        }
    }
    let data = page.split_once("ytInitialData = ")?.1;
    let data = serde_json::Deserializer::from_str(data).into_iter::<Value>().next()?.ok()?;
    let same = |v: &Value, ours: &str| {
        let theirs: String = v["runs"].as_array().into_iter().flatten().filter_map(|r| r["text"].as_str()).collect();
        let (theirs, ours) = (theirs.trim().trim_end_matches(" - Topic"), ours.trim().trim_end_matches(" - Topic"));
        theirs == ours || !words(ours).is_empty() && words(theirs) == words(ours)
    };
    let id = find(&data, &|r| same(&r["title"], title) && same(&r["ownerText"], channel))?;
    // It becomes part of an address.
    (id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then_some(id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

pub fn sky(code: i64) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 => Sky::Partly,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95.. => Sky::Storm,
        _ => Sky::Cloudy,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub temp: f32,
    pub feels: f32,
    pub wind: f32,
    pub humidity: f32,
    pub sky: Sky,
    pub day: bool,
    /// Local hour, temperature, sky, chance of rain.
    pub hours: Vec<(u8, f32, Sky, f32)>,
    /// Date, low, high, sky.
    pub days: Vec<(Date, f32, f32, Sky)>,
}

pub fn weather(json: &str) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let c = v.get("current")?;
    let f = |x: &Value| x.as_f64().unwrap_or(0.0) as f32;
    let now = c["time"].as_str()?;
    let h = &v["hourly"];
    let hours = h["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter(|(_, t)| t.as_str().is_some_and(|t| t >= now.get(..13).unwrap_or(now)))
        .take(24)
        .filter_map(|(i, t)| Some((t.as_str()?.get(11..13)?.parse().ok()?, f(&h["temperature_2m"][i]), sky(h["weather_code"][i].as_i64()?), f(&h["precipitation_probability"][i]))))
        .collect();
    let d = &v["daily"];
    let days = d["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, t)| Some((Date::parse(t.as_str()?)?, f(&d["temperature_2m_min"][i]), f(&d["temperature_2m_max"][i]), sky(d["weather_code"][i].as_i64()?))))
        .collect();
    Some(Weather {
        temp: f(&c["temperature_2m"]),
        feels: f(&c["apparent_temperature"]),
        wind: f(&c["wind_speed_10m"]),
        humidity: f(&c["relative_humidity_2m"]),
        sky: sky(c["weather_code"].as_i64()?),
        day: c["is_day"].as_i64() != Some(0),
        hours,
        days,
    })
}

/// The public contributions calendar of a GitHub profile: `(date, level 0-4, count)`, oldest first.
pub fn contributions(html: &str) -> Vec<(Date, u8, u32)> {
    let attr = |tag: &str, k: &str| -> Option<String> {
        let s = tag.find(&format!("{k}=\""))? + k.len() + 2;
        Some(tag[s..].split('"').next()?.to_string())
    };
    let mut counts = std::collections::HashMap::new();
    for t in html.split("<tool-tip").skip(1) {
        let (Some(id), Some(text)) = (attr(t.split('>').next().unwrap_or(""), "for"), t.split('>').nth(1)) else { continue };
        let n = text.trim_start().split(' ').next().unwrap_or("").replace(',', "").parse::<u32>().unwrap_or(0);
        counts.insert(id, n);
    }
    let mut out: Vec<_> = html
        .split("<td")
        .skip(1)
        .filter_map(|t| {
            let tag = t.split('>').next()?;
            let date = Date::parse(&attr(tag, "data-date")?)?;
            let n = attr(tag, "id").and_then(|id| counts.get(&id).copied()).unwrap_or(0);
            Some((date, attr(tag, "data-level")?.parse().ok()?, n))
        })
        .collect();
    out.sort();
    out
}

/// `"key" "value"` pairs anywhere in a Valve KeyValues file.
pub fn vdf<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    text.lines()
        .filter_map(|l| {
            let mut q = l.split('"');
            q.next()?;
            let k = q.next()?;
            q.next()?;
            let v = q.next()?;
            k.eq_ignore_ascii_case(key).then_some(v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn covers_only_of_the_same_song() {
        let answer = |songs: &[(&str, &str)]| {
            let r: Vec<Value> =
                songs.iter().enumerate().map(|(i, s)| serde_json::json!({ "trackName": s.0, "artistName": s.1, "artworkUrl100": format!("https://is1-ssl.mzstatic.com/{i}/100x100bb.jpg") })).collect();
            serde_json::json!({ "results": r }).to_string()
        };
        let hit = |songs: &[(&str, &str)], t: &str, a: &str| cover(&answer(songs), t, a).map(|u| u.split('/').nth(3).unwrap().to_string());
        let line = [("Stressed Out", "twenty one pilots"), ("The Line (from the series Arcane)", "twenty one pilots, Arcane"), ("The Line (Live)", "twenty one pilots")];
        assert_eq!(hit(&line, "The Line", "Twenty One Pilots").as_deref(), Some("1"));
        assert_eq!(hit(&line, "Twenty One Pilots - The Line (Official Video)", "Twenty One Pilots").as_deref(), Some("1"));
        assert_eq!(hit(&line, "The Line", "Somebody Else"), None);
        assert_eq!(hit(&line, "Another Line", "Twenty One Pilots"), None);
        let just = [("Something Just Like This (Alesso Remix)", "The Chainsmokers & Coldplay"), ("Something Just Like This", "The Chainsmokers & Coldplay")];
        assert_eq!(hit(&just, "Something Just Like This", "The Chainsmokers & Coldplay").as_deref(), Some("1"));
        assert_eq!(hit(&[("Heavy Is the Crown", "LINKIN PARK")], "Heavy Is The Crown ft. Linkin Park (Official Music Video)", "Linkin Park").as_deref(), Some("0"));
        // Apple writes Arabic names in Latin letters.
        for (t, theirs) in [("الأماكن", "Al Amaken"), ("يا طيب القلب", "Ya Tayeb Lqalb - Kuwait 2024"), ("زي الهوا", "Zay Elhawa Live Record"), ("تملي معاك", "Tamly Maak")]
        {
            assert_eq!(hit(&[("Ma Kan Lh Daee", "x"), (theirs, "x")], t, "س").as_deref(), Some("1"), "{t}");
        }
        assert_eq!(cover("", "a", "b"), None);
        assert_eq!(cover(&answer(&line).replace("is1-ssl.mzstatic.com", "example.com"), "The Line", "Twenty One Pilots"), None);
        assert_eq!(song("Birds (Animated Video)", "Imagine Dragons"), "Birds Imagine Dragons");
    }
    #[test]
    fn a_video_is_found_by_its_title_and_its_channel() {
        let page = |id: &str| {
            let one = |id: &str, t: &str, c: &str| serde_json::json!({ "videoRenderer": { "videoId": id, "title": { "runs": [{ "text": t }] }, "ownerText": { "runs": [{ "text": c }] } } });
            let all = serde_json::json!({ "contents": [{ "x": [one("aaaaaaaaaaa", "A Party", "Else"), one("bbbbbbbbbbb", "A Party (Live)", "Me"), one(id, "A Party", "Me")] }] });
            format!("<script>var ytInitialData = {all};</script><p>")
        };
        assert_eq!(video(&page("gSsOn-hqh_4"), "A  party", "Me - Topic").as_deref(), Some("gSsOn-hqh_4"));
        assert_eq!(video(&page("gSsOn-hqh_4"), "A Party", "Nobody"), None);
        assert_eq!(video(&page("../../../ab"), "A Party", "Me"), None);
        assert_eq!(video("<p>", "A Party", "Me"), None);
        assert_eq!(video("ytInitialData = {", "A Party", "Me"), None);
    }
    #[test]
    fn picks_a_london() {
        let t = towns(
            r#"{"results":[{"name":"London","admin1":"England","country":"United Kingdom","latitude":51.5,"longitude":-0.1},{"name":"London","admin1":"Ontario","country":"Canada","latitude":42.9,"longitude":-81.2}]}"#,
        );
        assert_eq!(t[1].region, "Ontario, Canada");
        assert!(towns("{}").is_empty() && towns("x").is_empty());
    }
    #[test]
    fn reads_weather() {
        let w = weather(
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":5.1,"apparent_temperature":2.0,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1},
          "hourly":{"time":["2026-12-24T10:00","2026-12-24T11:00","2026-12-24T12:00"],"temperature_2m":[4,5,6],"weather_code":[3,61,0],"precipitation_probability":[1,2,3]},
          "daily":{"time":["2026-12-24"],"temperature_2m_min":[1],"temperature_2m_max":[7],"weather_code":[95]}}"#,
        )
        .unwrap();
        assert_eq!((w.sky, w.hours.len(), w.hours[0].0, w.days[0].3), (Sky::Rain, 2, 11, Sky::Storm));
        assert!(weather("{}").is_none());
    }
    #[test]
    fn reads_contributions() {
        let h = r#"<td data-date="2026-12-24" id="d-0-1" data-level="3" role="x"></td><td data-date="2026-12-23" id="d-0-0" data-level="0"></td>
          <tool-tip id="t1" for="d-0-1" x>13 contributions on December 24th.</tool-tip><tool-tip for="d-0-0">No contributions on December 23rd.</tool-tip>"#;
        assert_eq!(contributions(h), [(Date::new(2026, 12, 23), 0, 0), (Date::new(2026, 12, 24), 3, 13)]);
    }
    #[test]
    fn reads_steam() {
        assert_eq!(vdf("\"AppState\"\n{\n\t\"appid\"\t\t\"322170\"\n\t\"name\"\t\t\"Geometry Dash\"\n}", "name"), ["Geometry Dash"]);
    }
}
