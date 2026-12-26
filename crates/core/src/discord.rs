//! The voice call, from what Discord offers to screen readers: a flat list of everything in its window.

use std::time::{Duration, Instant};

/// One thing in the window, in the order of the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub kind: Kind,
    pub class: String,
    pub name: String,
    /// For what can be switched.
    pub on: Option<bool>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Button,
    Link,
    Text,
    #[default]
    Other,
}
impl Node {
    /// Classes are a word and a number that changes with every version: `voiceUser_YUoOxm`. Unlike names they are the
    /// same in every language.
    fn is(&self, word: &str) -> bool {
        self.class.split(' ').any(|c| c.split_once('_').map_or(c, |c| c.0) == word)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    pub muted: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub room: String,
    pub server: String,
    /// The others, as far as Discord shows them: it does only while their server is open there.
    pub people: Vec<Person>,
    /// Our own microphone, or all sound.
    pub muted: bool,
    pub deaf: bool,
}
/// Where in the list the keys are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    /// What says that there is a call.
    pub panel: usize,
    pub mute: usize,
    pub deafen: usize,
    pub leave: usize,
}

/// Whether the panel at the bottom shows a call.
pub fn open(class: &str) -> bool {
    Node { class: class.into(), ..Default::default() }.is("containerRtcOpened")
}
/// The call, if there is one and everything about it is where it belongs. Anything else is nothing: rather no call
/// than a wrong one.
pub fn read(all: &[Node]) -> Option<(Call, Keys)> {
    let panel = all.iter().position(|n| open(&n.class))?;
    let find = |from: usize, f: &dyn Fn(&Node) -> bool| all.iter().skip(from).position(f).map(|i| i + from);
    // Above the frame of the account lies that of the call, which begins with the way to the room.
    let from = all[..panel].iter().rposition(|n| n.is("panels"))?;
    let link = find(from, &|n| n.kind == Kind::Link).filter(|i| *i < panel)?;
    let key = |n: &Node| n.kind == Kind::Button && n.is("audioButtonWithMenu") && n.on.is_some();
    let mute = find(panel, &key)?;
    let deafen = find(mute + 1, &key)?;
    // Beside the name of the room are only quiet keys, and the last one leaves.
    let end = find(link, &|n| n.is("lookFilled")).filter(|i| *i < panel)?;
    let leave = (link..end).rev().find(|i| all[*i].kind == Kind::Button && all[*i].on.is_none())?;
    let mine: Vec<_> = all[panel..mute].iter().filter(|n| n.kind == Kind::Text && n.is_name()).map(|n| n.name.as_str()).collect();
    // A room can have a slash in its name, a server too; the last one is as good a guess as any.
    let (room, server) = all[link].name.rsplit_once(" / ").unwrap_or((&all[link].name, ""));
    let (deaf, muted) = (all[deafen].on?, all[mute].on?);
    let mut people = rooms(&all[..from]).into_iter().find(|r| !room.trim().is_empty() && r.0.contains(room.trim())).unwrap_or_default().1;
    // A name of one's own for this server is not known; then we are in there too.
    people.retain(|p| !mine.contains(&p.name.as_str()));
    Some((Call { room: room.trim().into(), server: server.trim().into(), people, muted: muted || deaf, deaf }, Keys { panel, mute, deafen, leave }))
}
impl Node {
    fn is_name(&self) -> bool {
        !self.name.trim().is_empty()
    }
}
/// What each room of the list at the side is called, and the people in it.
fn rooms(all: &[Node]) -> Vec<(String, Vec<Person>)> {
    let mut out: Vec<(String, Vec<Person>)> = vec![];
    let mut i = 0;
    while i < all.len() {
        if all[i].is("containerDefault") {
            // The way into a room is what has its name.
            let way = all[i + 1..].iter().take_while(|n| !n.is("containerDefault") && !n.is("voiceUser")).find(|n| n.kind == Kind::Link);
            out.push((way.map_or(String::new(), |n| n.name.clone()), vec![]));
        }
        if all[i].is("voiceUser") {
            let end = (i + 1..all.len()).find(|k| all[*k].is("voiceUser") || all[*k].is("containerDefault")).unwrap_or(all.len());
            let words: Vec<_> = all[i + 1..end].iter().filter(|n| n.kind == Kind::Text && n.is_name()).collect();
            if let (Some(n), Some(room)) = (words.first(), out.last_mut()) {
                // shortcut: only in English; what it is called elsewhere has to be looked up when somebody misses it.
                room.1.push(Person { name: n.name.clone(), muted: words.iter().skip(1).any(|w| w.name == "Muted" || w.name == "Deafened") });
            }
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Mute,
    Deafen,
}
impl Key {
    /// What it makes of being muted and deaf. As in Discord, opening the microphone ends deafness too.
    fn on(self, (muted, deaf): (bool, bool)) -> (bool, bool) {
        match self {
            Key::Mute => (!muted, false),
            Key::Deafen => (!deaf, !deaf),
        }
    }
}
/// Discord takes a while to say what a key did, longer when it is minimized. Another press in the meantime would count
/// from a state that is over, so there is one at a time and the next one waits for it.
#[derive(Debug, Default)]
pub struct Presses {
    /// The key on its way, what was so before it, and since when.
    sent: Option<(Key, (bool, bool), Instant)>,
    next: Vec<Key>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Nothing,
    Press(Key),
    /// The key did nothing. What Discord says counts, and may have to be read anew.
    Lost,
}
impl Presses {
    const PATIENCE: Duration = Duration::from_millis(2500);
    /// The user presses a key while Discord says `is`. `true`: press it there now.
    pub fn press(&mut self, k: Key, is: (bool, bool), now: Instant) -> bool {
        if self.sent.is_none() {
            self.sent = Some((k, is, now));
            return true;
        }
        // Twice the same is as good as not at all.
        if self.next.last() == Some(&k) {
            self.next.pop();
        } else {
            self.next.push(k);
        }
        false
    }
    pub fn look(&mut self, is: (bool, bool), now: Instant) -> Then {
        match self.sent {
            None => Then::Nothing,
            // The sound takes the microphone with it, and one of the two may be seen first.
            Some((k, was, _)) if (if k == Key::Mute { is.0 != was.0 } else { is.1 != was.1 }) => {
                self.sent = None;
                if self.next.is_empty() {
                    return Then::Nothing;
                }
                let k = self.next.remove(0);
                self.sent = Some((k, is, now));
                Then::Press(k)
            }
            Some((.., t)) if now.duration_since(t) > Self::PATIENCE => {
                *self = Self::default();
                Then::Lost
            }
            _ => Then::Nothing,
        }
    }
    pub fn waits(&self) -> bool {
        self.sent.is_some()
    }
    /// What it will be when all of them are through.
    pub fn shown(&self, is: (bool, bool)) -> (bool, bool) {
        self.sent.iter().map(|s| s.0).chain(self.next.iter().copied()).fold(is, |s, k| k.on(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_quick_presses_end_where_they_began() {
        let (t, open, muted) = (Instant::now(), (false, false), (true, false));
        let mut p = Presses::default();
        assert!(p.press(Key::Mute, open, t));
        assert_eq!(p.shown(open), muted);
        assert!(!p.press(Key::Mute, open, t), "Discord has not said yet what the first one did");
        assert_eq!(p.shown(open), open);
        assert_eq!(p.look(open, t), Then::Nothing);
        assert_eq!(p.look(muted, t), Then::Press(Key::Mute));
        assert_eq!(p.shown(muted), open);
        assert_eq!(p.look(open, t), Then::Nothing);
        assert!(!p.waits());
        // Three are one.
        assert!(p.press(Key::Mute, open, t));
        p.press(Key::Mute, open, t);
        p.press(Key::Mute, open, t);
        assert_eq!(p.shown(open), muted);
        assert_eq!(p.look(muted, t), Then::Nothing);
        assert!(!p.waits());
    }
    #[test]
    fn the_microphone_alone_does_not_end_a_press_of_the_sound() {
        let t = Instant::now();
        let mut p = Presses::default();
        p.press(Key::Deafen, (false, false), t);
        assert_eq!((p.look((true, false), t), p.waits(), p.shown((true, false))), (Then::Nothing, true, (true, true)));
        p.look((true, true), t);
        assert!(!p.waits());
    }
    #[test]
    fn a_key_that_does_nothing_is_given_up_with_all_that_wait() {
        let (t, open) = (Instant::now(), (false, false));
        let mut p = Presses::default();
        p.press(Key::Mute, open, t);
        p.press(Key::Deafen, open, t);
        assert_eq!(p.look(open, t + Duration::from_secs(3)), Then::Lost);
        assert_eq!((p.shown(open), p.waits()), (open, false));
        // Not deaf any more, but still muted as before: never open a microphone nobody asked for.
        p.press(Key::Deafen, (true, true), t);
        assert_eq!(p.look((true, false), t), Then::Nothing);
        assert_eq!(p.shown((true, false)), (true, false));
    }
    fn n(kind: Kind, class: &str, name: &str) -> Node {
        Node { kind, class: class.into(), name: name.into(), on: None }
    }
    fn person(name: &str, more: &[&str]) -> Vec<Node> {
        let mut v = vec![n(Kind::Other, "voiceUser_YUoOxm clickable_YUoOxm", ""), n(Kind::Button, "focusTarget_E", name), n(Kind::Text, "", name)];
        v.extend(more.iter().map(|t| n(Kind::Text, "", t)));
        v
    }
    /// The window as it was in December 2026.
    fn window(muted: bool) -> Vec<Node> {
        let mut v = vec![n(Kind::Other, "containerDefault_W", "Other room")];
        v.extend(person("Zed", &[]));
        v.push(n(Kind::Other, "containerDefault_W wrapper_T", ""));
        v.push(n(Kind::Link, "link_T", "Day / Night (voice channel), 3 users"));
        v.extend(person("Ada", &["Muted"]));
        v.extend(person("Bo", &["A game", "Muted"]));
        v.extend(person("Cy", &[]));
        v.push(n(Kind::Other, "panels_p", "User area"));
        v.push(n(Kind::Button, "clickablePing_4L", ""));
        v.push(n(Kind::Link, "", "Day / Night / Server"));
        v.push(n(Kind::Button, "button_Y", "Noise Suppression"));
        v.push(n(Kind::Button, "button_Y", "Disconnect"));
        v.push(Node { on: Some(false), ..n(Kind::Button, "button_9 lookFilled_9", "") });
        v.push(n(Kind::Text, "", "Turn On Camera"));
        v.push(n(Kind::Other, "container_g6 containerRtcOpened_g6", ""));
        v.push(n(Kind::Text, "", "Ada"));
        v.push(Node { on: Some(muted), ..n(Kind::Button, "button_Y audioButtonWithMenu_g", "Mute") });
        v.push(n(Kind::Button, "button_Y buttonChevron_g", "Input Options"));
        v.push(Node { on: Some(false), ..n(Kind::Button, "button_Y audioButtonWithMenu_g", "Deafen") });
        v
    }
    #[test]
    fn a_call_and_its_keys() {
        let all = window(true);
        let (c, k) = read(&all).unwrap();
        assert_eq!((c.room.as_str(), c.server.as_str(), c.muted, c.deaf), ("Day / Night", "Server", true, false));
        assert_eq!(c.people, [Person { name: "Bo".into(), muted: true }, Person { name: "Cy".into(), muted: false }]);
        assert_eq!([k.mute, k.deafen, k.leave].map(|i| all[i].name.as_str()), ["Mute", "Deafen", "Disconnect"]);
        assert!(!read(&window(false)).unwrap().0.muted);
    }
    #[test]
    fn rather_nothing_than_something_wrong() {
        // No call: the panel is not open.
        let mut all = window(true);
        all.iter_mut().for_each(|n| n.class = n.class.replace("containerRtcOpened_g6", ""));
        assert_eq!(read(&all), None);
        // Another version, with a piece missing: never the wrong key.
        for gone in ["audioButtonWithMenu", "panels", "lookFilled"] {
            let mut all = window(true);
            all.iter_mut().for_each(|n| n.class = n.class.replace(gone, "x"));
            assert_eq!(read(&all), None, "{gone}");
        }
        let all: Vec<_> = window(true).into_iter().filter(|n| n.name != "Disconnect" && n.name != "Noise Suppression").collect();
        assert_eq!(read(&all), None);
        // Another server is on show.
        let mut all = window(true);
        all.iter_mut().filter(|n| n.name.starts_with("Day / Night (")).for_each(|n| n.name = "Elsewhere".into());
        assert!(read(&all).unwrap().0.people.is_empty());
    }
}
