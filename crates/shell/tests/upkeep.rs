//! Keeps the papers true to the code: licences, the README, the changelog and what goes online.
//! Each failure says what to write, and where.
use serde_json::Value;
use smooth_core::config::{Config, Island};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

const NOTICES: &str = "THIRD_PARTY_NOTICES.md";
const MARK: &str = "<!-- From here on written by the test: MARSA_NOTICES=write cargo test -p smooth-shell --test upkeep -->\n";

/// Licences whose code may be part of a program under GPL-3.0-only.
const FINE: &[&str] =
    &["MIT", "Apache-2.0", "Zlib", "ISC", "BSD-2-Clause", "BSD-3-Clause", "Unlicense", "0BSD", "CC0-1.0", "WTFPL", "Unicode-3.0", "GPL-2.0-or-later", "GPL-3.0", "GPL-3.0-only", "GPL-3.0-or-later"];
/// Those that ask for their copyright line to be passed on.
const NAMED: &[&str] = &["MIT", "Apache-2.0", "Zlib", "ISC", "BSD-2-Clause", "BSD-3-Clause"];

/// What a setting or an island is called in the README: in Arabic, in English.
const TOLD: &[(&str, &str, &str)] = &[
    ("general.language", "الواجهة بالعربية والإنجليزية", "works in English too"),
    ("general.alt_tab", "Alt+Tab", "Alt+Tab"),
    ("general.clips_key", "سجل للحافظة", "Clipboard history"),
    ("general.updates", "ليشوف التحديثات", "checks GitHub for updates"),
    ("general.again", "بعد إعادة التشغيل يفتح", "After a restart it opens"),
    ("search.currency", "تحويل عملات", "currency conversion"),
    ("home.media", "للموسيقى", "for music"),
    ("home.large_music", "الأغنية تملأ اللوحة", "the song fills the panel"),
    ("home.clear_covers", "الأغلفة الواضحة", "clear covers"),
    ("home.lyrics", "كلمات الأغنية", "words of the song"),
    ("home.downloads", "تنزيلات المتصفح", "Downloads of your browser"),
    ("home.timer", "المؤقت", "timers"),
    ("home.call", "مكالمة ديسكورد", "Discord call"),
    ("home.quiet_music", "الموسيقى تهدأ", "music gets quieter"),
    ("home.unheard", "تكلمت وأنت مكتوم", "talk while muted"),
    ("home.comings", "مين دخل ومين طلع", "who joins or leaves"),
    ("home.stash", "سجل للحافظة", "Clipboard history"),
    ("home.todo", "المهام", "your tasks"),
    ("home.notifications", "الإشعارات", "notifications"),
    ("weather.town", "الطقس", "Weather"),
    ("search.engine", "بحث في التطبيقات والملفات والويب", "Search for apps, files and the web"),
    ("search.files", "بحث في التطبيقات والملفات والويب", "Search for apps, files and the web"),
    ("alerts.codes", "رموز التحقق", "login codes"),
    ("alerts.mail", "رموز الدخول من بريدك", "Login codes from your mail"),
    ("feeds.github", "مساهمات GitHub", "GitHub contributions"),
    ("feeds.calendars", "التقاويم", "calendars"),
    ("feeds.remind", "تذكير إذا حان موعد", "a reminder when"),
    ("feeds.cities", "الوقت في مدن ثانية", "The time in other cities"),
    ("feeds.clipboard", "سجل للحافظة", "Clipboard history"),
    ("ai.claude", "Claude وCodex", "Claude and Codex"),
    ("ai.codex", "Claude وCodex", "Claude and Codex"),
    ("island.pill", "كبسولة وسط الشريط", "A pill in the middle"),
    ("island.memory", "المعالج والذاكرة والأقراص", "Processor, memory and disks"),
    ("island.cpu", "المعالج والذاكرة والأقراص", "Processor, memory and disks"),
    ("island.disk", "المعالج والذاكرة والأقراص", "Processor, memory and disks"),
    ("island.ai", "Claude وCodex", "Claude and Codex"),
    ("island.github", "مساهمات GitHub", "GitHub contributions"),
];
/// Too small for the README, by decision.
const SMALL: &str = "
    general.name general.size general.replace_taskbar general.win_key general.media_keys general.clock general.week_starts_monday general.welcomed general.switcher
    look.theme look.glass look.tint look.accent look.font look.style look.speed look.marquee look.album_colour
    bar.edge bar.order bar.gauges bar.all_screens bar.hide bar.reserve_space bar.magnify bar.labels bar.pins bar.hidden_apps bar.icons bar.start_pins
    home.keep_music_size home.balance home.voice_ring home.focus_minutes home.timer_sound weather.units search.recent search.all_apps
    alerts.do_not_disturb alerts.in_pill alerts.seconds alerts.agents alerts.shots alerts.muted alerts.count feeds.remind_sound games.step_aside games.exes
    ai.t3 ai.sources ai.number ai.count ai.detail ai.warn ai.accounts
    island.status island.apps island.network island.screen-time island.wallpaper";

/// Addresses the program itself asks, and the name they go by in the README and on the privacy page.
const ASKED: &[(&str, &str)] = &[
    ("api.github.com", "GitHub"),
    ("github.com", "GitHub"),
    ("api.open-meteo.com", "Open-Meteo"),
    ("geocoding-api.open-meteo.com", "Open-Meteo"),
    ("itunes.apple.com", "Apple"),
    ("lrclib.net", "LRCLIB"),
    ("open.er-api.com", "Exchange Rate API"),
    ("www.youtube.com", "YouTube"),
    ("i.ytimg.com", "YouTube"),
];
/// Addresses that only open in the browser, or stand in a sample picture.
const OPENED: &[&str] = &[
    "www.google.com",
    "duckduckgo.com",
    "www.bing.com",
    "search.brave.com",
    "en.wikipedia.org",
    "stackoverflow.com",
    "crates.io",
    "www.rust-lang.org",
    "www.exchangerate-api.com",
    "myaccount.google.com",
    "accounts.google.com",
    "account.apple.com",
    "support.apple.com",
    "login.yahoo.com",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read(name: &str) -> String {
    std::fs::read_to_string(root().join(name)).unwrap_or_else(|e| panic!("{name}: {e}")).replace("\r\n", "\n")
}
/// Every text file below `dir`, by its path from the root.
fn texts(dir: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    for f in std::fs::read_dir(root().join(dir)).unwrap().flatten() {
        let name = format!("{dir}/{}", f.file_name().to_string_lossy());
        if f.path().is_dir() {
            out.extend(texts(&name));
        } else if [".rs", ".md", ".txt", ".toml"].iter().any(|e| name.ends_with(e)) && !name.ends_with("tests/upkeep.rs") {
            out.push((name.clone(), read(&name)));
        }
    }
    out
}
fn name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-_.".contains(c)
}
/// The projects on GitHub that a text names, as `owner/name`.
fn projects(text: &str) -> BTreeSet<String> {
    // An address may go on in the next line of a comment.
    let text = text.replace("/\n//! ", "/");
    let found = text.split("github.com/").skip(1).filter_map(|t| {
        let (owner, rest) = t.split_once('/')?;
        let name = rest.split(|c| !name_char(c)).next()?.trim_end_matches('.');
        let page = ["users", "search", "repos"].contains(&owner) || (owner, name) == ("owner", "name");
        (!owner.is_empty() && owner.chars().all(name_char) && !name.is_empty() && !page).then(|| format!("{owner}/{name}"))
    });
    found.collect()
}
/// The rows of the tables: project, licence, copyright.
fn rows(notices: &str) -> Vec<(String, String, String)> {
    let row = |l: &str| {
        let mut c = l.strip_prefix("| [")?.split('|').map(str::trim);
        let project = c.next()?.split(']').next()?.to_string();
        Some((project, c.next()?.to_string(), c.next()?.to_string()))
    };
    notices.lines().filter_map(row).collect()
}
/// What is wrong with a row, if anything.
fn fault(licence: &str, copyright: &str) -> Option<&'static str> {
    if licence.ends_with("(facts only)") {
        return None;
    }
    let first = licence.split([',', ' ']).next().unwrap_or("");
    if !FINE.contains(&first) {
        return Some("its licence does not allow its code in a GPL-3.0 program: take the code out, or write \"(facts only)\" if that is true");
    }
    (NAMED.contains(&first) && copyright.is_empty()).then_some("its copyright line is missing")
}
/// Whether one of the choices of an SPDX expression may be used.
fn usable(licence: &str) -> bool {
    let each = |s: &str| s.split(" AND ").all(|l| FINE.contains(&l.trim_matches(['(', ')', ' '])));
    each(licence) || (!licence.contains(" AND ") && licence.replace('/', " OR ").split(" OR ").any(each))
}

#[test]
fn every_source_is_in_the_notices() {
    let notices = read(NOTICES);
    let known: BTreeSet<String> = rows(&notices).into_iter().map(|r| r.0.to_lowercase()).collect();
    let mut missing = vec![];
    for (file, text) in texts("crates").into_iter().chain(texts("docs")) {
        for p in projects(&text) {
            if !p.to_lowercase().starts_with("abdullah-auluzaraui/") && !known.contains(&p.to_lowercase()) {
                missing.push(format!("{p}, named in {file}"));
            }
        }
    }
    assert!(missing.is_empty(), "look up the licence and the copyright line of these, and add a row to {NOTICES}:\n{}", missing.join("\n"));
    let faults: Vec<_> = rows(&notices).iter().filter_map(|r| Some(format!("{}: {}", r.0, fault(&r.1, &r.2)?))).collect();
    assert!(faults.is_empty(), "{NOTICES}:\n{}", faults.join("\n"));
}

/// Name, version, licence and folder of every library that ends up in the program.
fn libraries() -> Vec<(String, String, PathBuf)> {
    let out = Command::new(env!("CARGO")).args(["metadata", "--format-version=1", "--locked", "--offline", "--filter-platform=x86_64-pc-windows-msvc"]).current_dir(root()).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let meta: Value = serde_json::from_slice(&out.stdout).unwrap();
    let by_id = |v: &Value| v.as_array().unwrap().iter().map(|p| (p["id"].as_str().unwrap().to_string(), p.clone())).collect::<BTreeMap<_, _>>();
    let (packages, nodes) = (by_id(&meta["packages"]), by_id(&meta["resolve"]["nodes"]));
    let mut todo: Vec<String> = packages.iter().filter(|p| p.1["name"] == "smooth-shell").map(|p| p.0.clone()).collect();
    let (mut seen, mut all) = (BTreeSet::new(), vec![]);
    while let Some(id) = todo.pop() {
        let p = &packages[&id];
        // Macros run while building and are not part of the program.
        if p["targets"][0]["kind"][0] == "proc-macro" || !seen.insert(id.clone()) {
            continue;
        }
        let used = |d: &&Value| d["dep_kinds"].as_array().unwrap().iter().any(|k| k["kind"].is_null());
        todo.extend(nodes[&id]["deps"].as_array().unwrap().iter().filter(used).map(|d| d["pkg"].as_str().unwrap().to_string()));
        // Our own crates have no source.
        if !p["source"].is_null() {
            let dir = Path::new(p["manifest_path"].as_str().unwrap()).parent().unwrap().to_path_buf();
            all.push((format!("{} {}", p["name"].as_str().unwrap(), p["version"].as_str().unwrap()), p["license"].as_str().unwrap_or("none").to_string(), dir));
        }
    }
    all.sort();
    all
}
/// The licence a library comes with; MIT where there is a choice.
fn licence_text(dir: &Path) -> Option<String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|f| f.path()).collect();
    files.retain(|f| ["licen", "copying"].iter().any(|n| f.file_name().unwrap().to_string_lossy().to_lowercase().starts_with(n)));
    files.sort_by_key(|f| (!f.to_string_lossy().to_lowercase().ends_with("-mit"), f.clone()));
    let text = std::fs::read_to_string(files.first()?).ok()?.replace("\r\n", "\n");
    Some(text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim_matches('\n').to_string())
}

#[test]
fn every_library_is_in_the_notices() {
    let libraries = libraries();
    assert!(libraries.len() > 10);
    let bad: Vec<_> = libraries.iter().filter(|l| !usable(&l.1)).map(|l| format!("{} ({})", l.0, l.1)).collect();
    assert!(bad.is_empty(), "the licence of these does not go with the GPL-3.0, use something else: {bad:?}");
    let mut by_text: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, licence, dir) in &libraries {
        let text = licence_text(dir).unwrap_or_else(|| panic!("{name} ({licence}) comes without its licence"));
        by_text.entry(text).or_default().push(format!("{name} ({licence})"));
    }
    let mut parts: Vec<_> = by_text.into_iter().map(|(text, names)| format!("\n{}\n\n```\n{text}\n```\n", names.join(", "))).collect();
    parts.sort();
    let want = format!("\n## Libraries in the program\n{}", parts.concat());
    let notices = read(NOTICES);
    let (kept, is) = notices.split_once(MARK).expect("the mark above the last part is gone");
    if std::env::var("MARSA_NOTICES").is_ok_and(|v| v == "write") {
        std::fs::write(root().join(NOTICES), format!("{kept}{MARK}{want}")).unwrap();
    } else {
        assert!(is == want, "the libraries changed. Run: MARSA_NOTICES=write cargo test -p smooth-shell --test upkeep");
    }
}

/// The Arabic and the English half.
fn readme() -> (String, String) {
    let all = read("README.md");
    let (ar, en) = all.split_once("<a name=\"english\"></a>").expect("the README has an Arabic and an English half");
    (ar.to_string(), en.to_string())
}

#[test]
fn the_readme_tells_of_every_feature() {
    let config = serde_json::to_value(Config::default()).unwrap();
    let mut is: BTreeSet<String> = config
        .as_object()
        .unwrap()
        .iter()
        .flat_map(|(part, v)| match v.as_object() {
            Some(v) => v.keys().map(|k| format!("{part}.{k}")).collect(),
            None => vec![part.clone()],
        })
        .collect();
    is.extend(Island::ALL.iter().map(|i| format!("island.{}", serde_json::to_value(i).unwrap().as_str().unwrap())));
    let listed: BTreeSet<String> = TOLD.iter().map(|t| t.0).chain(SMALL.split_whitespace()).map(String::from).collect();
    let new: Vec<_> = is.difference(&listed).collect();
    assert!(new.is_empty(), "new: {new:?}. Tell of it in both halves of the README and add it to TOLD in this file, or to SMALL if it is too small for that");
    let gone: Vec<_> = listed.difference(&is).collect();
    assert!(gone.is_empty(), "no longer there: {gone:?}. Take it out of the README and of this file");
    let (ar, en) = readme();
    let untold: Vec<_> = TOLD.iter().filter(|t| !ar.contains(t.1) || !en.contains(t.2)).collect();
    assert!(untold.is_empty(), "the README no longer says this in both languages: {untold:?}");
    let points = |s: &str| s.lines().filter(|l| l.starts_with("- ")).count();
    assert_eq!(points(&ar), points(&en), "one half of the README lists more than the other");
    assert!(ar.contains(NOTICES) && en.contains(NOTICES), "both halves of the README link to {NOTICES}");
}

/// The servers named in code, without comments and tests.
fn servers(code: &str) -> BTreeSet<String> {
    let code = code.split("#[cfg(test)]").next().unwrap_or("");
    let lines = code.lines().filter(|l| !l.trim_start().starts_with("//"));
    let hosts = lines.flat_map(|l| l.split("https://").skip(1)).map(|t| t.split(|c| !name_char(c)).next().unwrap_or(""));
    hosts.filter(|h| h.contains('.')).map(String::from).collect()
}

#[test]
fn whatever_goes_online_is_said() {
    let (ar, en) = readme();
    let settings = read("crates/shell/src/views/settings.rs");
    let page = settings.split("What goes online").nth(1).and_then(|t| t.lines().nth(1)).unwrap();
    for (file, text) in texts("crates").iter().filter(|f| f.0.ends_with(".rs") && f.0.contains("/src/")) {
        for host in servers(text) {
            if OPENED.contains(&host.as_str()) {
                continue;
            }
            let name = ASKED.iter().find(|a| a.0 == host).map(|a| a.1);
            let name = name.unwrap_or_else(|| panic!("{file} asks {host}. Say so under Privacy in both halves of the README and on the privacy page of the settings, then add it to ASKED"));
            assert!(ar.contains(name) && en.contains(name) && page.contains(name), "{file} asks {host}, but {name} is not named in both halves of the README and on the privacy page");
        }
    }
}

#[test]
fn the_changelog_goes_along() {
    let git = |args: &[&str]| Command::new("git").args(args).current_dir(root()).output().ok();
    // A copy of the sources without their history has nothing to compare with.
    let Some(tag) = git(&["describe", "--tags", "--abbrev=0"]).filter(|o| o.status.success()) else { return };
    let tag = String::from_utf8(tag.stdout).unwrap().trim().to_string();
    let changed = |what: &str| git(&["diff", "--quiet", &tag, "--", what]).is_some_and(|o| o.status.code() == Some(1));
    assert!(!changed(":(glob)crates/*/src/**") || changed("CHANGELOG.md"), "the program changed since {tag}: say what people will notice at the top of CHANGELOG.md, under \"## Next\"");
}

/// The checks themselves notice what they are for.
#[test]
fn the_checks_catch_mistakes() {
    let named = projects("//! (github.com/a-b/c.d, x), https://github.com/E/\n//! f_g. and github.com/users/x/y github.com/only");
    assert_eq!(named.into_iter().collect::<Vec<_>>(), ["E/f_g", "a-b/c.d"]);
    assert!(fault("GPL-2.0-only", "x").is_some() && fault("none", "").is_some() && fault("AGPL-3.0", "x").is_some());
    assert!(fault("MIT", "").is_some() && fault("MIT, GPL-3.0 since its 2.0", "x").is_none() && fault("none (facts only)", "").is_none());
    assert!(usable("Unlicense OR MIT") && usable("MIT/Apache-2.0") && usable("MIT AND Zlib"));
    assert!(!usable("GPL-2.0-only") && !usable("MIT AND CC-BY-NC-4.0") && !usable("none"));
    let code = "// https://a.example\nget(\"https://b.example/x\");\nlet s = \"https://\";\n#[cfg(test)]\nget(\"https://c.example\")";
    assert_eq!(servers(code).into_iter().collect::<Vec<_>>(), ["b.example"]);
}
