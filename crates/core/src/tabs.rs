//! Which tab of a browser a piece of music comes from. Windows only says which browser it is.

/// What Chromium adds to the name of a tab that can be heard, if it speaks English. Firefox adds nothing.
const HEARD: &str = "Audio playing";
/// Pages for music that take the title out of their own while they are paused.
const SITES: [&str; 7] = ["YouTube Music", "Spotify", "SoundCloud", "Anghami", "Deezer", "TIDAL", "Apple Music"];

/// Programs that show pages in tabs, by their file names.
const BROWSERS: [&str; 10] = ["brave", "chrome", "chromium", "msedge", "firefox", "opera", "vivaldi", "arc", "zen", "librewolf"];

/// Whether what this program plays comes from a page, which can be closed without closing the program.
pub fn browser(program: &str) -> bool {
    BROWSERS.iter().any(|b| b.eq_ignore_ascii_case(program))
}
fn site(name: &str) -> bool {
    SITES.iter().any(|s| name.contains(s))
}
/// Those of `v` that pass, or all of them when none does.
fn prefer(v: Vec<usize>, f: impl Fn(usize) -> bool) -> Vec<usize> {
    let some: Vec<usize> = v.iter().copied().filter(|i| f(*i)).collect();
    if some.is_empty() {
        v
    } else {
        some
    }
}

/// The tabs that show by themselves that it is them.
pub fn known(names: &[&str], title: &str, playing: bool) -> Vec<usize> {
    let heard = |i: usize| playing && names[i].contains(HEARD);
    let named: Vec<usize> = (0..names.len()).filter(|i| !title.is_empty() && names[*i].contains(title)).collect();
    if named.is_empty() {
        return (0..names.len()).filter(|i| heard(*i)).collect();
    }
    prefer(prefer(named, heard), |i| site(names[i]))
}
/// The same, or else those it could be, going by the page.
pub fn likely(names: &[&str], title: &str, playing: bool) -> Vec<usize> {
    let v = known(names, title, playing);
    if v.is_empty() {
        (0..names.len()).filter(|i| site(names[*i])).collect()
    } else {
        v
    }
}

/// The one to close: `Err` has those to ask about, and asking is only for when nothing tells them apart. `heard` is the tab the
/// music was last heard from, and whether that was this very song.
pub fn to_close(names: &[&str], title: &str, playing: bool, heard: Option<(usize, bool)>) -> Result<usize, Vec<usize>> {
    if let Some((i, true)) = heard {
        return Ok(i);
    }
    let v = likely(names, title, playing);
    match (&v[..], heard) {
        ([i], _) => Ok(*i),
        (_, Some((i, _))) if v.contains(&i) => Ok(i),
        _ => Err(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_title_and_the_sound_give_a_tab_away() {
        let tabs = ["In Circles - Search", "In Circles | YouTube Music - Audio playing", "Mail", "Library | YouTube Music"];
        assert_eq!(known(&tabs, "In Circles", true), [1]);
        // Firefox says nothing about sound, so the kind of page decides.
        assert_eq!(known(&["In Circles - Search", "In Circles | YouTube Music"], "In Circles", true), [1]);
        // A page that keeps its name to itself can still be heard.
        assert_eq!(known(&["Mail", "Radio - Audio playing"], "In Circles", true), [1]);
        // What is heard while the music is paused is something else.
        assert!(known(&["Mail", "Meeting - Audio playing"], "In Circles", false).is_empty());
        assert!(known(&["Mail"], "", true).is_empty());
    }
    #[test]
    fn closing_asks_only_when_nothing_tells_them_apart() {
        let two = ["Spotify - Web Player", "Mail", "YouTube Music"];
        assert_eq!(to_close(&two[..2], "In Circles", false, None), Ok(0));
        assert_eq!(to_close(&two, "In Circles", false, None), Err(vec![0, 2]));
        // It was heard from there, if with another song.
        assert_eq!(to_close(&two, "In Circles", false, Some((2, false))), Ok(2));
        assert_eq!(to_close(&two, "In Circles", false, Some((1, false))), Err(vec![0, 2]));
        assert_eq!(to_close(&two, "In Circles", false, Some((1, true))), Ok(1));
        assert_eq!(to_close(&["Mail"], "In Circles", false, None), Err(vec![]));
    }
    #[test]
    fn only_browsers_have_pages() {
        assert!(browser("brave") && browser("MSEdge"));
        assert!(!browser("Spotify") && !browser("Bravely") && !browser(""));
    }
    #[test]
    fn a_paused_page_is_found_by_its_name_or_asked_for() {
        assert_eq!(likely(&["Mail", "YouTube Music"], "In Circles", false), [1]);
        assert_eq!(likely(&["YouTube Music", "Mail", "Library | YouTube Music"], "In Circles", false), [0, 2]);
        assert!(likely(&["Mail", "News"], "In Circles", false).is_empty());
    }
}
