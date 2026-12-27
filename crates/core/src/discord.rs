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
    /// Hears nobody either.
    pub deaf: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub room: String,
    pub server: String,
    /// The others, as far as Discord shows them: it does only while their server is open there.
    pub people: Vec<Person>,
    /// How many are in the room with us counted, 0 while it is not shown.
    pub there: usize,
    /// Our own microphone, or all sound.
    pub muted: bool,
    pub deaf: bool,
}
/// Where in the list the keys are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    /// What says that there is a call.
    pub panel: usize,
    /// The way to the room, which is called like it.
    pub link: usize,
    /// The room in the list at the side, if it is shown.
    pub room: Option<usize>,
    /// What we are called.
    pub me: Vec<String>,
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
    let me: Vec<_> = all[panel..mute].iter().filter(|n| n.kind == Kind::Text && n.is_name()).map(|n| n.name.clone()).collect();
    // A room can have a slash in its name, a server too; the last one is as good a guess as any.
    let (room, server) = all[link].name.rsplit_once(" / ").unwrap_or((&all[link].name, ""));
    let (deaf, muted) = (all[deafen].on?, all[mute].on?);
    let ours = rooms(&all[..from]).into_iter().find(|r| !room.trim().is_empty() && r.name.contains(room.trim()));
    let at = ours.as_ref().map(|r| r.at);
    let (there, people) = ours.map_or((0, vec![]), |r| r.others(&me));
    Some((Call { room: room.trim().into(), server: server.trim().into(), people, there, muted: muted || deaf, deaf }, Keys { panel, link, room: at, me, mute, deafen, leave }))
}
/// The same for the one room alone: how many are there, and who beside us.
pub fn inside(room: &[Node], me: &[String]) -> (usize, Vec<Person>) {
    rooms(room).into_iter().next().map_or((0, vec![]), |r| r.others(me))
}
impl Node {
    fn is_name(&self) -> bool {
        !self.name.trim().is_empty()
    }
}
/// A room of the list at the side, and everybody in it.
struct Room {
    at: usize,
    name: String,
    people: Vec<Person>,
}
impl Room {
    fn others(mut self, me: &[String]) -> (usize, Vec<Person>) {
        let there = self.people.len();
        // A name of one's own for this server is not known; then we are in there too.
        self.people.retain(|p| !me.contains(&p.name));
        (there, self.people)
    }
}
fn rooms(all: &[Node]) -> Vec<Room> {
    let mut out: Vec<Room> = vec![];
    let mut i = 0;
    while i < all.len() {
        if all[i].is("containerDefault") {
            // The way into a room is what has its name.
            let way = all[i + 1..].iter().take_while(|n| !n.is("containerDefault") && !n.is("voiceUser")).find(|n| n.kind == Kind::Link);
            out.push(Room { at: i, name: way.map_or(String::new(), |n| n.name.clone()), people: vec![] });
        }
        if all[i].is("voiceUser") {
            let end = (i + 1..all.len()).find(|k| all[*k].is("voiceUser") || all[*k].is("containerDefault")).unwrap_or(all.len());
            let words: Vec<_> = all[i + 1..end].iter().filter(|n| n.kind == Kind::Text && n.is_name()).collect();
            if let (Some(n), Some(room)) = (words.first(), out.last_mut()) {
                // shortcut: only in English; what it is called elsewhere has to be looked up when somebody misses it.
                let says = |what: &str| words.iter().skip(1).any(|w| w.name == what);
                let deaf = says("Deafened");
                room.people.push(Person { name: n.name.clone(), muted: deaf || says("Muted"), deaf });
            }
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

/// What there is to tell of the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Came(Vec<String>),
    Left(Vec<String>),
    /// All of them have left.
    Alone,
}
/// Notices who comes and goes, from one look at the room to the next.
#[derive(Debug, Default)]
pub struct Company {
    place: (String, String),
    since: Option<Instant>,
    seen: Option<Instant>,
    was: Vec<String>,
    alone: bool,
    /// Seen once. It counts when the next look says the same: a list may be on its way in, or we on ours to another room.
    maybe: Option<Vec<String>>,
    late: bool,
}
impl Company {
    /// Just after joining the list may not be complete.
    const SETTLE: Duration = Duration::from_secs(5);
    /// Whoever came while nobody looked for this long is no news.
    const LATE: Duration = Duration::from_secs(30);
    pub fn look(&mut self, c: &Call, now: Instant) -> Option<News> {
        if c.there == 0 {
            return None;
        }
        let mut names: Vec<_> = c.people.iter().map(|p| p.name.clone()).collect();
        names.sort();
        let place = (c.server.clone(), c.room.clone());
        let since = self.since.filter(|_| self.place == place);
        if since.is_none_or(|t| now.duration_since(t) < Self::SETTLE) {
            *self = Company { place, since: since.or(Some(now)), seen: Some(now), was: names, alone: c.there == 1, ..Default::default() };
            return None;
        }
        self.late |= self.seen.replace(now).is_some_and(|t| now.duration_since(t) > Self::LATE);
        if names == self.was {
            (self.maybe, self.late) = (None, false);
            return None;
        }
        if self.maybe.as_ref() != Some(&names) {
            self.maybe = Some(names);
            return None;
        }
        self.maybe = None;
        let late = std::mem::take(&mut self.late);
        let was = std::mem::replace(&mut self.was, names);
        if !std::mem::replace(&mut self.alone, c.there == 1) && self.alone {
            return Some(News::Alone);
        }
        let but = |a: &[String], b: &[String]| a.iter().filter(|n| !b.contains(n)).cloned().collect::<Vec<_>>();
        let (came, left) = (but(&self.was, &was), but(&was, &self.was));
        match () {
            _ if late => None,
            _ if !came.is_empty() => Some(News::Came(came)),
            _ if !left.is_empty() => Some(News::Left(left)),
            _ => None,
        }
    }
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
        v.extend(person("Di", &["Muted", "Deafened"]));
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
        let who = |name: &str, muted, deaf| Person { name: name.into(), muted, deaf };
        assert_eq!(c.people, [who("Bo", true, false), who("Di", true, true), who("Cy", false, false)]);
        assert_eq!([k.mute, k.deafen, k.leave].map(|i| all[i].name.as_str()), ["Mute", "Deafen", "Disconnect"]);
        assert!(!read(&window(false)).unwrap().0.muted);
        // The room alone says the same as the whole window.
        let at = k.room.unwrap();
        assert_eq!((c.there, all[k.link].name.as_str()), (4, "Day / Night / Server"));
        assert_eq!(inside(&all[at..at + 19], &k.me), (4, c.people));
        assert_eq!(inside(&[], &k.me), (0, vec![]));
    }
    #[test]
    fn it_tells_who_comes_and_goes() {
        let t = Instant::now();
        // With us it is one more. Seconds since the start, who is there, what is told.
        let call =
            |who: &[&str]| Call { room: "Room".into(), there: who.len() + 1, people: who.iter().map(|n| Person { name: n.to_string(), muted: false, deaf: false }).collect(), ..Default::default() };
        let names = |n: &[&str]| n.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let look = |c: &mut Company, s: u64, who: &Call| c.look(who, t + Duration::from_secs(s));
        let mut c = Company::default();
        // Those who were there before us, one after the other.
        assert_eq!([look(&mut c, 0, &call(&[])), look(&mut c, 2, &call(&["Bo"])), look(&mut c, 6, &call(&["Bo"]))], [None, None, None]);
        assert_eq!((look(&mut c, 8, &call(&["Bo", "Ada"])), look(&mut c, 10, &call(&["Ada", "Bo"]))), (None, Some(News::Came(names(&["Ada"])))));
        // Lost for a moment, as when the connection breaks; then the list itself is gone.
        assert_eq!((look(&mut c, 12, &call(&["Bo"])), look(&mut c, 14, &call(&["Ada", "Bo"]))), (None, None));
        assert_eq!(look(&mut c, 16, &Call { room: "Room".into(), ..Default::default() }), None);
        assert_eq!((look(&mut c, 18, &call(&["Bo"])), look(&mut c, 20, &call(&["Bo"]))), (None, Some(News::Left(names(&["Ada"])))));
        assert_eq!((look(&mut c, 22, &call(&[])), look(&mut c, 24, &call(&[]))), (None, Some(News::Alone)));
        assert_eq!(look(&mut c, 26, &call(&[])), None);
        // Nobody looked for minutes: who came is no news, but being the last one is.
        assert_eq!((look(&mut c, 200, &call(&["Bo"])), look(&mut c, 202, &call(&["Bo"])), look(&mut c, 204, &call(&["Bo"]))), (None, None, None));
        assert_eq!((look(&mut c, 400, &call(&[])), look(&mut c, 402, &call(&[]))), (None, Some(News::Alone)));
        // Another room begins anew.
        let other = Call { room: "Other".into(), ..call(&["Cy"]) };
        assert_eq!((look(&mut c, 404, &other), look(&mut c, 406, &other)), (None, None));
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
