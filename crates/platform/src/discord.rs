//! The voice call in Discord, read and used the way a screen reader does it. Nothing is asked of Discord's servers, and
//! there is nothing to set up.
use crate::audio::{Line, Mixer};
use crate::util::{self, file_stem, process_path};
use crate::Post;
pub use smooth_core::discord::News;
use smooth_core::discord::{inside, open, read, Call, Company, Key, Keys, Kind, Node, Presses, Then};
use smooth_core::mix::{Ear, Mix, Unheard};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Mute,
    Deafen,
    Leave,
    /// Whether anyone sees the call.
    Watch(bool),
    /// Look for calls at all.
    On(bool),
    /// Whether to tell when we talk while muted.
    Warn(bool),
    /// How loud everything is while there is a call.
    Mix(Mix),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub call: Option<Call>,
    /// Somebody can be heard.
    pub voice: bool,
    /// We talk, but are muted.
    pub unheard: bool,
    /// What was last told of the others in this call, and when.
    pub news: Option<(Instant, News)>,
}

/// Between two looks whether Discord has its sound open.
/// shortcut: a call shows up to half a second late; `IAudioSessionNotification` would tell at once.
const LOOK: Duration = Duration::from_millis(500);
/// It has, but there is no call: a video, or the test in its settings.
const NO_CALL: Duration = Duration::from_secs(12);
/// The sound may open before the page shows the call, so for this long it is looked for at every `LOOK`.
const JOINING: Duration = Duration::from_secs(5);
/// Reading the whole window costs Discord a tenth of a second, so who is there is not news at once.
const PEOPLE: Duration = Duration::from_secs(10);
/// Our room alone takes a fiftieth.
const ROOM: Duration = Duration::from_secs(2);
const PATIENCE: u32 = 1500;

/// Runs until the sender is dropped. `lowered` is where it writes down which programs it made quieter.
pub fn start(post: Post<Report>, lowered: PathBuf) -> Sender<Cmd> {
    let (tx, rx) = channel();
    util::thread("call", move || {
        let mut w = Watcher { rx, post, told: Report::default(), seen: true, on: false, warn: false, news: None, mix: Mix::default(), mixer: Mixer::new(lowered), opened: None };
        while w.wait_for_call().is_some() {}
        w.mixer.restore();
    });
    tx
}
fn ours(exe: &str) -> bool {
    // `DiscordPTB` and `DiscordCanary` too.
    file_stem(exe).starts_with("Discord")
}

struct Watcher {
    rx: Receiver<Cmd>,
    post: Post<Report>,
    told: Report,
    seen: bool,
    on: bool,
    warn: bool,
    news: Option<(Instant, News)>,
    mix: Mix,
    mixer: Mixer,
    /// Since when Discord has its sound open without a call.
    opened: Option<Instant>,
}
impl Watcher {
    fn tell(&mut self, call: Option<Call>, voice: bool, unheard: bool) {
        let r = Report { call, voice, unheard, news: self.news.clone() };
        if r != self.told {
            self.told = r.clone();
            (self.post)(r);
        }
    }
    /// Something to press, nothing for now, or an error when nobody will ask any more.
    fn next(&mut self, wait: Duration) -> std::result::Result<Option<Cmd>, ()> {
        let c = if self.on || self.mixer.owes() { self.rx.recv_timeout(wait) } else { self.rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        match c {
            Ok(Cmd::Watch(s)) => self.seen = s,
            Ok(Cmd::On(o)) => self.on = o,
            Ok(Cmd::Warn(w)) => self.warn = w,
            Ok(Cmd::Mix(m)) => self.mix = m,
            Ok(c) => return Ok(Some(c)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(_) => return Err(()),
        }
        Ok(None)
    }
    /// `None` when the program ends.
    fn wait_for_call(&mut self) -> Option<()> {
        self.news = None;
        self.tell(None, false, false);
        // Also a program that was closed while it was quieter, and what an end without warning left behind.
        self.mixer.restore();
        self.next(LOOK).ok()?;
        if !self.on {
            return Some(());
        }
        let line = Line::of(ours);
        if !line.open() {
            self.opened = None;
            return Some(());
        }
        let opened = *self.opened.get_or_insert_with(Instant::now);
        let Some(page) = Page::find() else {
            if opened.elapsed() > JOINING {
                self.next(NO_CALL).ok()?;
            }
            return Some(());
        };
        self.opened = None;
        self.stay(page, line)
    }
    fn stay(&mut self, mut page: Page, mut line: Line) -> Option<()> {
        let (mut read, mut checked, mut heard) = (Instant::now(), Instant::now(), None::<Instant>);
        let mut presses = Presses::default();
        // A key that did not get through, and whether the page has been found anew since.
        let mut missed = None::<(Key, bool)>;
        // Reading takes a fifth of a second. It happens elsewhere, as nothing may hold up a key.
        let mut reading = None::<Receiver<Found>>;
        let (mut company, mut looked) = (Company::default(), Instant::now());
        company.look(&page.call, looked);
        let (mut ear, mut own, mut stepped) = (Ear::default(), Unheard::default(), Instant::now());
        while self.on {
            let mixes = !self.mix.idle() || self.mixer.owes();
            let dt = std::mem::replace(&mut stepped, Instant::now()).elapsed().as_secs_f32().min(0.2);
            if (self.seen || mixes) && ear.hear(line.loud(), dt) {
                heard = Some(Instant::now());
            }
            let talk = ear.talk();
            let gain = |exe: &str| self.mix.gain(&file_stem(exe), ours(exe), talk);
            let ramps = mixes && self.mixer.step(gain, dt);
            // Between two words there is a moment of silence.
            let voice = self.seen && heard.is_some_and(|t| t.elapsed() < Duration::from_millis(450));
            // A key shows at once what it was pressed for; Discord takes half a second to say the same.
            let mut shown = page.call.clone();
            (shown.muted, shown.deaf) = presses.shown((shown.muted, shown.deaf));
            // Whoever is deaf as well has left for a while, and knows.
            let unheard = if self.warn && self.seen && shown.muted && !shown.deaf {
                own.hear(line.own(), dt, voice)
            } else {
                own = Unheard::default();
                false
            };
            self.tell(Some(shown.clone()), voice, unheard);
            let pressed = self
                .next(Duration::from_millis(match (presses.waits(), ramps, self.seen || mixes) {
                    (true, ..) => 15,
                    (_, true, _) => 30,
                    (.., true) => 100,
                    _ => 1000,
                }))
                .ok()?;
            let key = match pressed {
                Some(Cmd::Leave) => {
                    page.press(&page.leave);
                    continue;
                }
                Some(Cmd::Mute) => Some(Key::Mute),
                Some(Cmd::Deafen) => Some(Key::Deafen),
                _ => None,
            };
            if let Some(k) = key {
                // It may have been pressed in Discord itself a moment ago.
                if !presses.waits() {
                    page.refresh();
                }
                let now = presses.press(k, (page.call.muted, page.call.deaf), Instant::now());
                // Seen before it is done.
                (shown.muted, shown.deaf) = presses.shown((page.call.muted, page.call.deaf));
                self.tell(Some(shown), voice, false);
                if now && !page.key(k) {
                    missed = Some((k, false));
                }
                continue;
            }
            if !presses.waits() && checked.elapsed() < Duration::from_millis(400) {
                continue;
            }
            checked = Instant::now();
            // It costs Discord a little, so it is done often only while a key is on its way.
            page.wake(if presses.waits() { 100 } else { 1000 });
            let stands = page.refresh();
            let then = presses.look((page.call.muted, page.call.deaf), Instant::now());
            if !presses.waits() {
                missed = None;
            }
            let k = match (then, missed) {
                (Then::Press(k), _) | (Then::Nothing, Some((k, true))) => Some(k),
                _ => None,
            };
            if let Some(k) = k {
                missed = (!stands || !page.key(k)).then_some((k, false));
            }
            let mut moved = false;
            if stands && self.seen && !presses.waits() && looked.elapsed() > ROOM {
                looked = Instant::now();
                match page.look_inside() {
                    Some(true) => self.news = company.look(&page.call, looked).map(|n| (looked, n)).or(self.news.take()),
                    gone => moved = gone.is_some(),
                }
            }
            match reading.as_ref().map(|r| r.try_recv()) {
                Some(Err(TryRecvError::Empty)) => {}
                Some(found) => {
                    reading = None;
                    match found.ok().and_then(|f| f.0) {
                        Some(p) => {
                            (page, line) = (p, Line::of(ours));
                            // A key may have been pressed since it was read.
                            page.refresh();
                            missed = missed.map(|(k, _)| (k, true));
                        }
                        None if !stands => return Some(()),
                        None => {}
                    }
                    read = Instant::now();
                }
                // The page may have been drawn anew, so look once more before the call is over.
                None if !stands || moved || missed.is_some() || then == Then::Lost || self.seen && read.elapsed() > PEOPLE => {
                    let (tx, rx) = channel();
                    util::thread("call page", move || drop(tx.send(Found(Page::find()))));
                    reading = Some(rx);
                }
                None => {}
            }
        }
        Some(())
    }
}

/// What was found in the window of Discord.
struct Page {
    window: HWND,
    call: Call,
    panel: IUIAutomationElement,
    mute: IUIAutomationElement,
    deafen: IUIAutomationElement,
    leave: IUIAutomationElement,
    link: IUIAutomationElement,
    /// Our room in the list at the side, while it is shown, and what is asked of everything in it.
    room: Option<IUIAutomationElement>,
    want: IUIAutomationCacheRequest,
    all: IUIAutomationCondition,
    me: Vec<String>,
    /// The microphone and the sound for the older interface, looked up ahead: that takes longer than a press may.
    ready: [Option<IAccessible>; 2],
    woken: Instant,
}
struct Found(Option<Page>);
// All of it lives in the apartment that every thread of `util::thread` shares.
unsafe impl Send for Found {}
impl Page {
    fn find() -> Option<Page> {
        windows().into_iter().find_map(|w| Page::in_window(w).ok().flatten())
    }
    fn in_window(w: HWND) -> Result<Option<Page>> {
        unsafe {
            let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            ui.SetConnectionTimeout(PATIENCE)?;
            ui.SetTransactionTimeout(PATIENCE)?;
            let want = ui.CreateCacheRequest()?;
            for p in [UIA_ControlTypePropertyId, UIA_NamePropertyId, UIA_ClassNamePropertyId, UIA_IsTogglePatternAvailablePropertyId, UIA_ToggleToggleStatePropertyId] {
                want.AddProperty(p)?;
            }
            // What tells of a call is a frame without a name, which the other views leave out.
            want.SetTreeFilter(&ui.RawViewCondition()?)?;
            let root = ui.ElementFromHandle(w)?;
            let mut out = None;
            // Discord only begins to describe its page when somebody asks, so the first answer may be nearly empty.
            for wait in [0, 400, 1200] {
                std::thread::sleep(Duration::from_millis(wait));
                let every = ui.CreateTrueCondition()?;
                let all = root.FindAllBuildCache(TreeScope_Descendants, &every, &want)?;
                let n = all.Length()?;
                let nodes = nodes(&all)?;
                if let Some((call, Keys { panel, link, room, me, mute, deafen, leave })) = read(&nodes) {
                    let at = |i: usize| all.GetElement(i as i32);
                    let ready = old_way(w, ROLE_SYSTEM_CHECKBUTTON, [mute, deafen].map(|i| nodes[i].name.as_str()));
                    out = Some(Page {
                        window: w,
                        call,
                        panel: at(panel)?,
                        mute: at(mute)?,
                        deafen: at(deafen)?,
                        leave: at(leave)?,
                        link: at(link)?,
                        room: room.map(at).transpose()?,
                        want,
                        all: every,
                        me,
                        ready,
                        woken: Instant::now(),
                    });
                    break;
                }
                if n > 60 {
                    break;
                }
            }
            Ok(out)
        }
    }
    /// Look at the keys again. `false`: this call is over, or another one.
    fn refresh(&mut self) -> bool {
        let on = |e: &IUIAutomationElement| unsafe { Ok::<_, Error>(e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)?.CurrentToggleState()? == ToggleState_On) };
        let class = unsafe { self.panel.CurrentClassName() }.map(|c| c.to_string()).unwrap_or_default();
        let (Ok(mute), Ok(deaf)) = (on(&self.mute), on(&self.deafen)) else { return false };
        (self.call.muted, self.call.deaf) = (mute || deaf, deaf);
        open(&class)
    }
    /// Look who is in the room. `false`: it is another one now, or it is gone; `None`: it is not shown.
    fn look_inside(&mut self) -> Option<bool> {
        let room = self.room.as_ref()?;
        let found = unsafe {
            let here = self.link.CurrentName().and_then(|n| Ok(n == self.link.CachedName()?));
            here.is_ok_and(|h| h).then(|| nodes(&room.FindAllBuildCache(TreeScope_Subtree, &self.all, &self.want)?))
        };
        match found.and_then(Result::ok).map(|n| inside(&n, &self.me)).filter(|f| f.0 > 0) {
            Some(f) => (self.call.there, self.call.people) = f,
            None => self.room = None,
        }
        Some(self.room.is_some())
    }
    /// Behind other windows or minimized, Discord keeps telling of keys as they were when it was last seen. Asked to
    /// bring a key into view, it catches up a moment later; the key is in view already, so nothing moves.
    fn wake(&mut self, every: u64) {
        if self.woken.elapsed() > Duration::from_millis(every) {
            self.woken = Instant::now();
            let _ = unsafe { self.mute.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId).and_then(|p| p.ScrollIntoView()) };
        }
    }
    /// `false`: it did not get through.
    fn key(&self, k: Key) -> bool {
        self.ready[k as usize].as_ref().is_some_and(push)
    }
    fn press(&self, e: &IUIAutomationElement) {
        let Ok(name) = (unsafe { e.CurrentName() }) else { return };
        if let [Some(k)] = old_way(self.window, ROLE_SYSTEM_PUSHBUTTON, [&name.to_string()]) {
            push(&k);
        }
    }
}
/// The patterns for keys and switches bring Discord to the front; this older way leaves every window where it is.
fn push(k: &IAccessible) -> bool {
    unsafe { k.accDoDefaultAction(&VARIANT::from(0i32)) }.is_ok()
}
/// The keys of these names, for the older interface. Nothing leads from one interface to the other.
fn old_way<const N: usize>(w: HWND, role: u32, names: [&str; N]) -> [Option<IAccessible>; N] {
    let me = VARIANT::from(0i32);
    let end = Instant::now() + Duration::from_millis(PATIENCE as u64 * 2);
    let mut out = [const { None }; N];
    unsafe {
        let page = FindWindowExW(Some(w), None, w!("Chrome_RenderWidgetHostHWND"), None).unwrap_or(w);
        let mut root = None::<IAccessible>;
        let _ = AccessibleObjectFromWindow(page, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut root as *mut _ as _);
        let mut next = Vec::from_iter(root);
        while let Some(a) = next.pop().filter(|_| Instant::now() < end && out.iter().any(Option::is_none)) {
            let name = a.get_accName(&me).unwrap_or_default();
            if let Some(i) = names.iter().position(|n| name == *n).filter(|i| out[*i].is_none()) {
                if a.get_accRole(&me).is_ok_and(|r| i32::try_from(&r) == Ok(role as i32)) {
                    out[i] = Some(a);
                    continue;
                }
            }
            let mut kids = vec![VARIANT::default(); a.accChildCount().unwrap_or(0).max(0) as usize];
            let mut n = 0;
            if !kids.is_empty() && AccessibleChildren(&a, 0, &mut kids, &mut n).is_ok() {
                next.extend(kids.iter().take(n as usize).filter_map(|k| IDispatch::try_from(k).ok()?.cast().ok()));
            }
        }
    }
    out
}
fn nodes(all: &IUIAutomationElementArray) -> Result<Vec<Node>> {
    unsafe { (0..all.Length()?).map(|i| node(&all.GetElement(i)?)).collect() }
}
#[allow(non_upper_case_globals)]
fn node(e: &IUIAutomationElement) -> Result<Node> {
    unsafe {
        let kind = match e.CachedControlType()? {
            UIA_ButtonControlTypeId | UIA_CheckBoxControlTypeId => Kind::Button,
            UIA_HyperlinkControlTypeId => Kind::Link,
            UIA_TextControlTypeId => Kind::Text,
            _ => Kind::Other,
        };
        let switch = bool::try_from(&e.GetCachedPropertyValue(UIA_IsTogglePatternAvailablePropertyId)?).unwrap_or(false);
        let on = i32::try_from(&e.GetCachedPropertyValue(UIA_ToggleToggleStatePropertyId)?).ok().filter(|_| switch).map(|s| s == ToggleState_On.0);
        Ok(Node { kind, on, class: e.CachedClassName()?.to_string(), name: e.CachedName()?.to_string() })
    }
}
/// The windows of Discord, hidden beside the clock too.
fn windows() -> Vec<HWND> {
    unsafe extern "system" fn add(w: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let mut b = [0u16; 64];
            let n = GetClassNameW(w, &mut b).max(0) as usize;
            if String::from_utf16_lossy(&b[..n]).starts_with("Chrome_WidgetWin") && GetWindowTextLengthW(w) > 0 {
                (*(l.0 as *mut Vec<HWND>)).push(w);
            }
        }
        true.into()
    }
    let mut v: Vec<HWND> = vec![];
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v.retain(|w| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(*w, Some(&mut pid)) };
        process_path(pid).is_some_and(|p| ours(&p))
    });
    v
}
