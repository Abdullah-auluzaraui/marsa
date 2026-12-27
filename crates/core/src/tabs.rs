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

/// Whether a tab of this name is surely the one with the song. The title alone is not enough: a document may be called the same.
pub fn sure(name: &str, title: &str) -> bool {
    !title.is_empty() && name.contains(title) && (name.contains(HEARD) || site(name) || name.contains(" - YouTube"))
}
/// The one to close: `Err` has those to ask about. What a closed page held is lost, so a guess is never enough, not even when there
/// is only one. `heard` is the tab this very song was surely heard from.
pub fn to_close(names: &[&str], title: &str, playing: bool, heard: Option<usize>) -> Result<usize, Vec<usize>> {
    if let Some(i) = heard {
        return Ok(i);
    }
    let v = likely(names, title, playing);
    match v[..] {
        [i] if sure(names[i], title) => Ok(i),
        // A namesake may hide the right one, so everything that could play is offered too.
        _ => Err((0..names.len()).filter(|i| v.contains(i) || site(names[*i]) || playing && names[*i].contains(HEARD)).collect()),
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
    fn closing_asks_unless_it_is_sure() {
        let two = ["Spotify - Web Player", "Mail", "YouTube Music"];
        assert_eq!(to_close(&two, "In Circles", false, Some(2)), Ok(2));
        assert_eq!(to_close(&two, "In Circles", false, None), Err(vec![0, 2]));
        assert_eq!(to_close(&["Mail", "In Circles | YouTube Music"], "In Circles", false, None), Ok(1));
        assert_eq!(to_close(&["Mail", "In Circles - YouTube"], "In Circles", true, None), Ok(1));
        assert_eq!(to_close(&["Mail", "In Circles • Polyphia - Audio playing"], "In Circles", true, None), Ok(1));
        // The only page for music need not be the one that plays.
        assert_eq!(to_close(&two[..2], "In Circles", false, None), Err(vec![0]));
        // A document with the name of the song, and the page that really plays it.
        assert_eq!(to_close(&["Hello - Google Docs", "Radio - Audio playing"], "Hello", true, None), Err(vec![0, 1]));
        assert_eq!(to_close(&["Mail"], "In Circles", false, None), Err(vec![]));
        assert!(!sure("Mail - Audio playing", ""));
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
