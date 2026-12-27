//! What is playing, from whichever app plays it.
use crate::image::{self, Pixels};
use crate::Post;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Media::MediaPlaybackAutoRepeatMode;
use windows::Storage::Streams::*;

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

#[derive(Clone, Debug)]
pub struct Track {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Pixels>>,
    pub playing: bool,
    /// Seconds at the moment `at`.
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    /// A song, and not a clip.
    pub music: bool,
    /// `None`: the player has no such thing.
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
    /// This one, and the one to go back to, if there is one.
    pub sources: Vec<Source>,
    /// The other one goes on by itself when this one is over.
    pub waits: bool,
    /// This one is over, and the other goes on at that moment.
    pub due: Option<Instant>,
}
/// What an app has to play.
#[derive(Clone, Debug)]
pub struct Source {
    pub app: String,
    pub title: String,
    pub cover: Option<Arc<Pixels>>,
}
impl PartialEq for Source {
    fn eq(&self, o: &Self) -> bool {
        self.app == o.app && self.title == o.title && same(&self.cover, &o.cover)
    }
}
fn same(a: &Option<Arc<Pixels>>, b: &Option<Arc<Pixels>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (a, b) => a.is_none() && b.is_none(),
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Repeat {
    Off,
    All,
    One,
}
impl From<MediaPlaybackAutoRepeatMode> for Repeat {
    fn from(m: MediaPlaybackAutoRepeatMode) -> Repeat {
        match m {
            MediaPlaybackAutoRepeatMode::List => Repeat::All,
            MediaPlaybackAutoRepeatMode::Track => Repeat::One,
            _ => Repeat::Off,
        }
    }
}
impl From<Repeat> for MediaPlaybackAutoRepeatMode {
    fn from(r: Repeat) -> Self {
        match r {
            Repeat::Off => Self::None,
            Repeat::All => Self::List,
            Repeat::One => Self::Track,
        }
    }
}
impl Track {
    pub fn now(&self) -> f64 {
        let p = self.position + if self.playing { self.at.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            p.min(self.duration)
        } else {
            p
        }
    }
    /// How many seconds until the other one goes on. `None`: nobody knows, or it does not.
    pub fn left(&self) -> Option<f64> {
        match self.due {
            Some(t) => Some(t.saturating_duration_since(Instant::now()).as_secs_f64()),
            None => (self.waits && self.duration > 0.0).then(|| self.duration - self.now()),
        }
    }
}
impl PartialEq for Track {
    fn eq(&self, o: &Self) -> bool {
        same(&self.cover, &o.cover)
            && (self.waits, self.due) == (o.waits, o.due)
            && (self.shuffle, self.repeat) == (o.shuffle, o.repeat)
            && (&self.app, &self.title, &self.artist, self.playing, self.duration, self.can_next, self.can_prev, self.can_seek, &self.sources)
                == (&o.app, &o.title, &o.artist, o.playing, o.duration, o.can_next, o.can_prev, o.can_seek, &o.sources)
            && (self.now() - o.now()).abs() < 1.5
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Sessions came or went; look again.
    Sessions,
    /// Something about the current one changed.
    Changed,
    /// Title or cover of this app changed.
    Song(String),
    Toggle,
    Next,
    Prev,
    Seek(f64),
    Shuffle(bool),
    Repeat(Repeat),
    /// Let this app play instead.
    Play(String),
    /// Whoever paused something here has turned to something else.
    Settle,
    /// The window in front has this title now.
    Look(String),
}

const TICKS: f64 = 1e7;

fn cover(r: &IRandomAccessStreamReference) -> Option<Pixels> {
    let s = r.OpenReadAsync().ok()?.join().ok()?;
    let n = s.Size().ok()?;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    rd.LoadAsync(n as u32).ok()?.join().ok()?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b).ok()?;
    // Large enough for the song that has the whole panel.
    image::decode(&b, 800).ok()
}

#[derive(Clone, PartialEq)]
struct Song {
    title: String,
    artist: String,
    cover: Option<Arc<Pixels>>,
}

impl Song {
    /// From another page of the same browser. A page may rename itself, so the title alone does not tell.
    fn elsewhere(&self, o: &Song) -> bool {
        self.title != o.title && self.artist != o.artist
    }
    /// Whether it is music, rather than a clip or some other page with sound; `length` in seconds. Windows does not tell: browsers
    /// call everything music. But a page that names no artist has none, and Chromium then names the site at most.
    /// shortcut: a long video of a channel passes for a song, until players say more about what they play.
    fn musical(&self, length: f64) -> bool {
        let a = self.artist.trim();
        let site = !a.contains(' ') && a.rsplit_once('.').is_some_and(|(_, end)| end.len() > 2 && end.chars().all(|c| c.is_ascii_lowercase()));
        !a.is_empty() && !site && !(length > 0.0 && length < 75.0)
    }
}

/// Whether a window shows the page of this piece. Pages count what is new in front of their name, and long names are cut.
fn shows(window: &str, title: &str) -> bool {
    let plain = |s: &str| {
        let s = s.trim();
        let s = s.strip_prefix('(').and_then(|r| r.split_once(')')).filter(|r| r.0.chars().all(|c| c.is_ascii_digit() || c == '+')).map_or(s, |r| r.1);
        s.chars().filter(|c| c.is_alphanumeric()).take(200).collect::<String>()
    };
    let piece: String = plain(title).chars().take(40).collect();
    !piece.is_empty() && plain(window).contains(&piece)
}

/// One player.
struct Watch {
    session: Session,
    app: String,
    /// `None` until it has been read.
    song: Option<Song>,
    stale: bool,
    playing: bool,
    /// When it played last, or was first seen.
    last: Instant,
    songs: i64,
    states: i64,
    /// Where the piece is matters only for the one in front; players tell about that all the time.
    runs: Option<i64>,
}
impl Watch {
    fn new(session: Session, app: String, song: Option<Song>, playing: bool, last: Instant, tx: &Sender<Cmd>) -> Result<Watch> {
        let (tx, id, state) = (tx.clone(), app.clone(), tx.clone());
        let songs = session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Cmd::Song(id.clone()));
            Ok(())
        }))?;
        let states = session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            let _ = state.send(Cmd::Changed);
            Ok(())
        }))?;
        Ok(Watch { session, app, song, stale: true, playing, last, songs, states, runs: None })
    }
    /// Look whether it plays. `true` if it did not before.
    fn started(&mut self) -> bool {
        use GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
        let was = self.playing;
        self.playing = match self.session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()) {
            Ok(Status::Playing) => true,
            // Between two songs nothing has stopped.
            Ok(Status::Changing | Status::Opened) => was,
            _ => false,
        };
        if self.playing || was {
            self.last = Instant::now();
        }
        self.playing && !was
    }
    fn front(&mut self, on: bool, tx: &Sender<Cmd>) -> Result<()> {
        if !on {
            if let Some(r) = self.runs.take() {
                let _ = self.session.RemoveTimelinePropertiesChanged(r);
            }
        } else if self.runs.is_none() {
            let tx = tx.clone();
            self.runs = Some(self.session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                let _ = tx.send(Cmd::Changed);
                Ok(())
            }))?);
        }
        Ok(())
    }
    fn source(&self) -> Option<Source> {
        self.song.as_ref().filter(|s| !s.title.is_empty()).map(|s| Source { app: self.app.clone(), title: s.title.clone(), cover: s.cover.clone() })
    }
    /// `None` until it is known.
    fn musical(&self) -> Option<bool> {
        Some(self.song.as_ref().filter(|s| !s.title.is_empty())?.musical(clock(&self.session, false).map_or(0.0, |c| c.1)))
    }
    /// Read the title and the cover again.
    fn load(&mut self) {
        self.stale = false;
        let Ok(p) = self.session.TryGetMediaPropertiesAsync().and_then(|a| a.join()) else { return };
        let mut new = Song {
            title: p.Title().map(|t| t.to_string()).unwrap_or_default(),
            artist: p.Artist().map(|t| t.to_string()).unwrap_or_default(),
            cover: p.Thumbnail().ok().and_then(|t| cover(&t)).map(Arc::new),
        };
        // Keep the same picture object when nothing changed, so nothing is redrawn.
        if let Some(old) = self.song.take().filter(|o| o.cover == new.cover) {
            new.cover = old.cover;
        }
        self.song = Some(new);
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.songs);
        let _ = self.session.RemovePlaybackInfoChanged(self.states);
        if let Some(r) = self.runs {
            let _ = self.session.RemoveTimelinePropertiesChanged(r);
        }
    }
}

/// What was paused this long ago is not offered any more.
const HOUR: Duration = Duration::from_secs(3600);

/// What to go back to: whatever was interrupted, or else what played last. One without a title has nothing to show.
fn other<'a>(all: &'a [Watch], front: &str, held: Option<&str>) -> Option<&'a Watch> {
    let mut rest = all.iter().filter(|w| w.app != front && w.source().is_some());
    rest.clone().find(|w| Some(w.app.as_str()) == held).or_else(|| rest.by_ref().filter(|w| w.last.elapsed() < HOUR).max_by_key(|w| w.last))
}

/// Where the piece is and how long it is, in seconds.
fn clock(s: &Session, playing: bool) -> Result<(f64, f64)> {
    let t = s.GetTimelineProperties()?;
    let end = t.EndTime()?.Duration as f64 / TICKS - t.StartTime()?.Duration as f64 / TICKS;
    // The position is as old as its timestamp says.
    let stamp = t.LastUpdatedTime()?.UniversalTime as f64 / TICKS - 11_644_473_600.0;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let age = if playing && stamp > 1e9 { (now - stamp).clamp(0.0, 6.0 * 3600.0) } else { 0.0 };
    Ok(((t.Position()?.Duration as f64 / TICKS + age).max(0.0), end.max(0.0)))
}

/// Whoever was paused for something else, to play on when that is over.
#[derive(Default)]
struct Held {
    /// The last one goes on first.
    apps: Vec<String>,
    /// What started last.
    by: Option<String>,
    /// What it played last.
    song: Option<Song>,
    /// When its piece ends, as long as it plays; stays once the end has come.
    ends: Option<Instant>,
    due: Option<Instant>,
    /// When the last of them was interrupted.
    since: Option<Instant>,
    /// It was paused here, and the pointer is still there: nothing may change under it.
    still: bool,
    /// It is a song. Whoever starts one has chosen it, so nothing waits for its end.
    music: bool,
    /// When its page was in front last.
    looked: Option<Instant>,
    /// It is a clip, and paused.
    rests: bool,
    /// Its page was in front when it was paused, or has been since.
    seen: bool,
    /// And is not any more.
    left: bool,
}
impl Held {
    /// Who has listened to something else for longer than this would be startled.
    const LONG: Duration = Duration::from_secs(15 * 60);
    /// Players pause for a moment while somebody looks for another place in the piece.
    const PAUSE: Duration = Duration::from_millis(350);
    /// The end of a piece is not met to the instant.
    const NEAR: Duration = Duration::from_millis(1500);
    /// The next video of a list may follow; YouTube counts down for eight seconds.
    const NEXT: Duration = Duration::from_secs(10);
    /// A page that is left may be left for the next video.
    const GONE: Duration = Duration::from_secs(2);

    fn started(&mut self, app: &str, paused: impl Iterator<Item = String>, now: Instant) {
        let paused: Vec<String> = paused.collect();
        // What was paused by hand in between has ended the matter.
        if paused.is_empty() && self.due.is_none() && self.by.as_deref() != Some(app) {
            self.apps.clear();
        }
        if !paused.is_empty() {
            self.since = Some(now);
        }
        self.apps.retain(|a| a != app && !paused.contains(a));
        self.apps.extend(paused);
        (self.by, self.song, self.ends, self.due, self.music) = (Some(app.into()), None, None, None, false);
    }
    /// Whether it may still go on without being asked, `more` from now.
    fn fresh(&self, now: Instant, more: Duration) -> bool {
        !self.music && self.since.is_some_and(|s| now + more <= s + Self::LONG)
    }
    /// Whoever pauses a clip and stays may read what is below it. Whoever turns to something else is done with it. `rests`: it is a clip that
    /// made the music stop, and is paused. `looks`: its page is in front.
    fn turn(&mut self, rests: bool, looks: bool, now: Instant) {
        // Some pages pause by themselves once they are out of sight.
        let just = rests && !std::mem::replace(&mut self.rests, rests) && self.looked.is_some_and(|t| now < t + Self::GONE);
        self.seen = rests && (self.seen || looks || just);
        self.left = self.seen && !looks;
        if looks {
            self.looked = Some(now);
        }
    }
    /// `plays`: whether the one that started last does, `None` if it is gone. `left`: how much of its piece is left.
    /// `true` when it is time to give way.
    fn over(&mut self, plays: Option<bool>, left: Option<Duration>, now: Instant) -> bool {
        if plays == Some(true) {
            // Browsers clear the clock just before the session goes; the last known end still holds.
            self.ends = left.map(|l| now + l).or(self.ends);
        } else if self.due.is_none() && self.ends.is_some_and(|e| e > now + Self::NEAR || now > e + Self::NEAR) {
            // Long past its end it was going round, and browsers do not tell when it starts over.
            self.ends = None;
        }
        let wait = match (plays, self.ends) {
            (Some(false), None) if self.left => Some(Self::GONE),
            (Some(true), _) | (Some(false), None) => None,
            (_, Some(_)) => Some(Self::NEXT),
            (None, None) => Some(Self::GONE),
        };
        self.due = wait.filter(|_| self.by.is_some() && !self.apps.is_empty()).map(|w| self.due.unwrap_or(now + w));
        self.due.is_some_and(|d| d <= now)
    }
}

/// When the player last said where it is.
fn word(s: &Session) -> i64 {
    s.GetTimelineProperties().and_then(|t| t.LastUpdatedTime()).map_or(0, |t| t.UniversalTime)
}
/// Whether the player can repeat by itself.
fn repeats(s: &Session) -> bool {
    s.GetPlaybackInfo().and_then(|i| i.Controls()?.IsRepeatEnabled()).unwrap_or(false)
}
/// A song that begins anew each time, for players that cannot do that themselves, such as browsers.
struct Again {
    app: String,
    title: String,
    /// When it was sent to its beginning last, and how old the player's word on its place was then.
    turned: Option<(Instant, i64)>,
}
impl Again {
    /// Once the end is there a browser moves on, so it turns a little before.
    /// shortcut: a song played faster gets there sooner than the clock says and is not repeated, until the speed is read too.
    const BEFORE: f64 = 0.8;
    /// So long a player may take to tell that it went back.
    const SLOW: Duration = Duration::from_secs(3);

    fn is(&self, app: &str, song: &Song) -> bool {
        self.app == app && self.title == song.title
    }
    /// Where it is. Some players tell only seconds later that they went back; `word` is how old what they say is.
    fn place(&self, at: f64, word: i64, now: Instant) -> f64 {
        self.turned.filter(|t| t.1 == word).map_or(at, |t| now.saturating_duration_since(t.0).as_secs_f64())
    }
    /// How long until it has to turn; nothing if that is now.
    fn wait(&self, at: f64, end: f64, now: Instant) -> Duration {
        let slow = self.turned.map_or(Duration::ZERO, |t| (t.0 + Self::SLOW).saturating_duration_since(now));
        Duration::from_secs_f64((end - at - Self::BEFORE).max(0.0)).max(slow)
    }
}

fn read(s: &Session, song: &Song, again: Option<&Again>, sources: Vec<Source>, waits: bool, due: Option<Instant>) -> Result<Track> {
    let i = s.GetPlaybackInfo()?;
    let c = i.Controls()?;
    let playing = i.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let (position, duration) = clock(s, playing)?;
    let position = again.filter(|_| playing).map_or(position, |a| a.place(position, word(s), Instant::now()));
    let can_seek = c.IsPlaybackPositionEnabled()? && duration > 0.0;
    Ok(Track {
        app: s.SourceAppUserModelId()?.to_string(),
        title: song.title.clone(),
        artist: song.artist.clone(),
        cover: song.cover.clone(),
        playing,
        position,
        duration,
        at: Instant::now(),
        can_next: c.IsNextEnabled()?,
        can_prev: c.IsPreviousEnabled()?,
        can_seek,
        music: song.musical(duration),
        shuffle: i.IsShuffleActive().and_then(|b| b.Value()).ok().filter(|_| c.IsShuffleEnabled().unwrap_or(false)),
        // Where the player cannot, Marsa goes back to the beginning.
        repeat: i
            .AutoRepeatMode()
            .and_then(|r| r.Value())
            .ok()
            .filter(|_| c.IsRepeatEnabled().unwrap_or(false))
            .map(Repeat::from)
            .or_else(|| can_seek.then_some(if again.is_some() { Repeat::One } else { Repeat::Off })),
        sources,
        waits,
        due,
    })
}

pub fn start(post: Post<Option<Track>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("media", move || {
        let Ok(m) = Manager::RequestAsync().and_then(|a| a.join()) else { return };
        let send = own.clone();
        let _ = m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let send = own.clone();
        let _ = m.SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let mut all: Vec<Watch> = vec![];
        // The one in front.
        let mut front: Option<String> = None;
        let mut picked: Option<String> = None;
        // Chosen here a moment ago. It does not make way again for what it took the place of.
        let mut chosen: Option<(String, Instant)> = None;
        let mut last: Option<Track> = None;
        // What plays already when Marsa starts is left alone.
        let mut first = true;
        let mut held = Held::default();
        let mut again: Option<Again> = None;
        // The title of the window in front.
        let mut window = String::new();
        let mut cmd = Cmd::Sessions;
        loop {
            match &cmd {
                Cmd::Play(app) => {
                    chosen = Some((app.clone(), Instant::now()));
                    if !all.iter().any(|w| w.app == *app && w.session.TryPlayAsync().and_then(|a| a.join()).unwrap_or(false)) {
                        // It does not want to. Its own keys may do better.
                        picked = Some(app.clone());
                    }
                }
                Cmd::Toggle => held.still = true,
                Cmd::Settle => held.still = false,
                _ => {}
            }
            if let Cmd::Song(app) = &cmd {
                all.iter_mut().filter(|w| w.app == *app).for_each(|w| w.stale = true);
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Play(_)) || front.is_none() {
                // One for each app. Windows hands out the current session as an object of its own, not the one
                // from the list, so they can only be told apart by the app.
                let current = m.GetCurrentSession().ok();
                let mut now: Vec<(String, Session)> = vec![];
                for s in current.iter().cloned().chain(m.GetSessions().into_iter().flatten()) {
                    let app = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
                    if !now.iter().any(|n| n.0 == app) {
                        now.push((app, s));
                    }
                }
                front = picked.clone().filter(|p| now.iter().any(|n| n.0 == *p)).or_else(|| Some(now.first().filter(|_| current.is_some())?.0.clone()));
                let mut old = std::mem::take(&mut all);
                for (app, s) in now {
                    let was = old.iter().position(|w| w.app == app).map(|i| old.swap_remove(i));
                    match was {
                        Some(w) if w.session == s => all.push(w),
                        was => {
                            let (song, playing, last) = was.map_or((None, false, Instant::now()), |mut w| (w.song.take(), w.playing, w.last));
                            all.extend(Watch::new(s, app, song, playing, last, &own))
                        }
                    }
                }
            }
            // Whoever starts comes to the front, and the others pause.
            let started = all.iter_mut().filter_map(|w| w.started().then(|| w.app.clone())).last();
            if let Some(app) = started.filter(|_| !first) {
                // They still count as playing until they are seen paused, or two that start at once would stop each other.
                let others = all.iter().filter(|w| w.playing && w.app != app);
                let paused: Vec<String> = others.inspect(|w| drop(w.session.TryPauseAsync())).map(|w| w.app.clone()).collect();
                let mine = chosen.take_if(|c| c.0 == app).is_some_and(|c| c.1.elapsed() < Duration::from_secs(5));
                held.started(&app, paused.into_iter().filter(|_| !mine), Instant::now());
                (picked, front) = (Some(app.clone()), Some(app));
            }
            first = false;
            if let Some(w) = all.iter_mut().find(|w| w.stale && held.by.as_ref() == Some(&w.app)) {
                w.load();
            }
            // When a page is closed, a browser goes back to one that was paused before: what played is gone all the same.
            let by = all.iter().find(|w| held.by.as_ref() == Some(&w.app)).filter(|w| w.playing || !w.song.as_ref().zip(held.song.as_ref()).is_some_and(|(a, b)| a.elsewhere(b)));
            if let Some(w) = by.filter(|w| w.playing) {
                held.song.clone_from(&w.song);
                held.music = w.musical() == Some(true);
            }
            let left = by.and_then(|w| clock(&w.session, w.playing).ok()).filter(|c| c.0 < c.1).map(|(at, end)| Duration::from_secs_f64(end - at));
            let (plays, now) = (by.map(|w| w.playing), Instant::now());
            let looks = |s: &str| by.and_then(|w| w.song.as_ref()).is_some_and(|w| shows(s, &w.title));
            if let Cmd::Look(to) = &cmd {
                // Until this moment it was the other one.
                if looks(&window) {
                    held.looked = Some(now);
                }
                window.clone_from(to);
            }
            let music = held.apps.last().is_some_and(|a| all.iter().any(|w| w.app == *a && w.musical() == Some(true)));
            let clip = music && by.is_some_and(|w| !w.playing && w.musical() == Some(false));
            held.turn(clip, looks(&window), now);
            if held.over(plays, left, now) {
                held.due = None;
                while let Some(app) = held.apps.pop() {
                    if let Some(w) = all.iter_mut().find(|w| w.app == app) {
                        if held.fresh(now, Duration::ZERO) {
                            let _ = w.session.TryPlayAsync();
                        }
                        // After all that time it only comes forward, and is offered for another while.
                        w.last = now;
                        (picked, front) = (Some(app.clone()), Some(app));
                        break;
                    }
                }
                // Until the next one starts there is nothing to wait for.
                held.by = None;
            }
            // A clip that was paused makes room for the music, whether or not it had stopped it. A song that is paused stays where it is.
            let mut rests = None;
            let quiet = all.iter().find(|w| front.as_ref() == Some(&w.app) && !w.playing && chosen.as_ref().is_none_or(|c| c.0 != w.app));
            if let Some(w) = quiet.filter(|w| w.musical() == Some(false) && !held.still && held.due.is_none()) {
                let song = all.iter().filter(|o| !o.playing && o.musical() == Some(true) && o.last.elapsed() < HOUR).max_by_key(|o| o.last);
                let at = w.last + Held::PAUSE;
                if now < at {
                    rests = song.map(|_| at);
                } else if let Some(o) = song {
                    (picked, front) = (Some(o.app.clone()), Some(o.app.clone()));
                }
            }
            for w in &mut all {
                let _ = w.front(front.as_ref() == Some(&w.app), &own);
            }
            // Before the look at the clock: whoever asks for it in the last seconds means this very end.
            if let (Cmd::Repeat(_), Some(w)) = (&cmd, all.iter().find(|w| front.as_ref() == Some(&w.app) && !repeats(&w.session))) {
                let on = again.as_ref().is_some_and(|a| w.song.as_ref().is_some_and(|s| a.is(&w.app, s)));
                again = w.song.as_ref().filter(|_| !on).map(|s| Again { app: w.app.clone(), title: s.title.clone(), turned: None });
            }
            // The song that is to be heard again. Another one ends that, and so does whoever closes it.
            let mut round = None;
            again = again.filter(|a| all.iter().any(|w| w.app == a.app && w.song.as_ref().is_some_and(|s| w.stale || s.title == a.title)));
            if let Some((a, w)) = again.as_mut().and_then(|a| all.iter().find(|w| w.app == a.app && w.playing && !w.stale).map(|w| (a, w))) {
                if let Ok((at, end)) = clock(&w.session, true) {
                    let wait = a.wait(a.place(at, word(&w.session), now), end, now);
                    if wait.is_zero() {
                        a.turned = Some((now, word(&w.session)));
                        let _ = w.session.TryChangePlaybackPositionAsync(0);
                    }
                    round = (end > 0.0).then(|| now + if wait.is_zero() { Again::SLOW } else { wait });
                }
            }
            let mut wake = held.due.into_iter().chain(rests).chain(round).min();
            let mut show = None;
            if let Some(i) = all.iter().position(|w| front.as_ref() == Some(&w.app)) {
                let s = &all[i].session;
                let _ = match &cmd {
                    Cmd::Toggle => s.TryTogglePlayPauseAsync().map(|_| ()),
                    Cmd::Next => s.TrySkipNextAsync().map(|_| ()),
                    Cmd::Prev => s.TrySkipPreviousAsync().map(|_| ()),
                    Cmd::Seek(t) => s.TryChangePlaybackPositionAsync((t * TICKS) as i64).map(|_| ()),
                    Cmd::Shuffle(on) => s.TryChangeShuffleActiveAsync(*on).map(|_| ()),
                    // Marsa sees to it itself, above.
                    Cmd::Repeat(_) if !repeats(s) => Ok(()),
                    Cmd::Repeat(r) => s.TryChangeAutoRepeatModeAsync((*r).into()).map(|_| ()),
                    _ => Ok(()),
                };
                if all[i].stale {
                    all[i].load();
                }
                let w = &all[i];
                let kept = held.apps.last().filter(|_| held.by.as_ref() == Some(&w.app)).map(String::as_str);
                let back = other(&all, &w.app, kept);
                let kept = back.is_some_and(|b| Some(b.app.as_str()) == kept);
                let waits = kept && (held.due.is_some() || w.playing) && held.fresh(now, left.unwrap_or_default());
                // When it is not offered any more, or does not go on by itself any more.
                let turns = [back.filter(|_| !kept).map(|b| b.last + HOUR), held.since.filter(|_| waits).map(|s| s + Held::LONG)];
                wake = wake.into_iter().chain(turns.into_iter().flatten().filter(|t| *t > now)).min();
                let sources = w.source().into_iter().chain(back.and_then(Watch::source)).collect();
                show = w
                    .song
                    .as_ref()
                    .filter(|s| !s.title.is_empty())
                    .and_then(|song| read(&w.session, song, again.as_ref().filter(|a| a.is(&w.app, song)), sources, waits, held.due.filter(|_| waits)).ok());
            }
            if show != last {
                last = show.clone();
                post(show);
            }
            // The others can wait until the one in front is on show.
            if let Some(w) = all.iter_mut().find(|w| w.stale) {
                w.load();
                cmd = Cmd::Changed;
                continue;
            }
            let wait = wake.map_or(Duration::MAX, |d| d.saturating_duration_since(Instant::now()));
            cmd = match rx.recv_timeout(wait) {
                Ok(c) => c,
                Err(RecvTimeoutError::Timeout) => Cmd::Changed,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            // Players announce every change several times over.
            while cmd == Cmd::Changed {
                match rx.try_recv() {
                    Ok(c) => cmd = c,
                    Err(_) => break,
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }
    fn paused(v: &[&str]) -> impl Iterator<Item = String> {
        v.iter().map(|a| a.to_string()).collect::<Vec<_>>().into_iter()
    }

    #[test]
    fn a_song_goes_on_when_the_video_is_over() {
        let t = Instant::now();
        let video = || {
            let mut h = Held::default();
            h.started("video", paused(&["song"]), t);
            assert!(!h.over(Some(true), Some(s(60)), t));
            h
        };
        // Watched to its end: the next one has ten seconds to follow.
        let mut h = video();
        assert!(!h.over(None, None, t + s(60)) && !h.over(None, None, t + s(69)) && h.over(None, None, t + s(70)));
        let mut h = video();
        assert!(!h.over(Some(true), None, t + s(60)) && !h.over(None, None, t + s(60)) && !h.over(None, None, t + s(69)));
        let mut h = video();
        assert!(!h.over(Some(false), Some(s(0)), t + s(60)) && h.over(Some(false), Some(s(0)), t + s(70)));
        // The page is closed.
        let mut h = video();
        assert!(!h.over(None, None, t + s(5)) && h.over(None, None, t + s(7)));
        // It went round, and was left or paused somewhere in between.
        let mut h = video();
        assert!(!h.over(Some(true), None, t + s(80)) && !h.over(None, None, t + s(80)) && h.over(None, None, t + s(82)));
        let mut h = video();
        assert!(!h.over(Some(false), None, t + s(80)) && !h.over(Some(false), None, t + s(900)));
        // Paused by hand: nothing, until the page is closed.
        let mut h = video();
        assert!(!h.over(Some(false), Some(s(55)), t + s(5)) && !h.over(Some(false), Some(s(55)), t + s(900)));
        assert!(!h.over(None, None, t + s(901)) && h.over(None, None, t + s(903)));
        // The next video follows, and it is its end that counts.
        let mut h = video();
        assert!(!h.over(None, None, t + s(60)));
        h.started("video", paused(&[]), t);
        assert!(!h.over(Some(true), Some(s(60)), t + s(68)) && !h.over(Some(true), Some(s(50)), t + s(78)));
        assert_eq!(h.apps, ["song"]);
    }
    #[test]
    fn whoever_leaves_a_paused_clip_gets_the_music_back() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let step = |h: &mut Held, plays: bool, looks: bool, at: Instant| {
            h.turn(!plays, looks, at);
            h.over(Some(plays), None, at)
        };
        let clip = || {
            let mut h = Held::default();
            h.started("clip", paused(&["song"]), t);
            assert!(!step(&mut h, true, true, ms(0)));
            h
        };
        // Staying is not leaving, and who comes back at once has not left.
        let mut h = clip();
        assert!(!step(&mut h, false, true, ms(5000)) && !step(&mut h, false, true, ms(90_000)));
        assert!(!step(&mut h, false, false, ms(91_000)) && !step(&mut h, false, true, ms(92_000)) && !step(&mut h, false, true, ms(99_000)));
        assert!(!step(&mut h, false, false, ms(100_000)) && step(&mut h, false, false, ms(102_000)));
        // It goes on playing out of sight, and pausing it from afar later says nothing about the music.
        let mut h = clip();
        assert!(!step(&mut h, true, false, ms(5000)) && !step(&mut h, true, false, ms(60_000)));
        assert!(!step(&mut h, false, false, ms(61_000)) && !step(&mut h, false, false, ms(99_000)));
        // The page itself pauses when it is out of sight.
        let mut h = clip();
        assert!(!step(&mut h, true, false, ms(500)) && !step(&mut h, false, false, ms(900)) && step(&mut h, false, false, ms(2900)));
    }
    #[test]
    fn a_page_is_known_by_its_window() {
        assert!(shows("(3) A clip | TikTok - Helium", "(26)A clip | TikTok") && shows("كوفي الرياض | TikTok", "(2) كوفي الرياض | TikTok"));
        assert!(!shows("Mail - Helium", "A clip | TikTok") && !shows("Mail", "") && !shows("", "A clip"));
        assert!(shows("(Live) A song - Edge", "(Live) A song") && !shows("A song - Edge", "(Live) A song"));
    }
    #[test]
    fn a_song_turns_just_before_its_end() {
        let t = Instant::now();
        let mut a = Again { app: String::new(), title: String::new(), turned: None };
        assert_eq!(a.wait(190.0, 200.8, t), s(10));
        assert!(a.wait(200.5, 200.8, t).is_zero() && a.wait(300.0, 200.8, t).is_zero());
        // The player still tells of the old place.
        a.turned = Some((t, 7));
        assert!(!a.wait(200.5, 200.8, t + s(1)).is_zero() && a.wait(200.5, 200.8, t + s(3)).is_zero());
        assert_eq!((a.place(202.0, 7, t + s(5)), a.place(4.0, 8, t + s(5))), (5.0, 4.0), "its own word counts again once there is a new one");
    }
    #[test]
    fn a_clip_is_no_music() {
        let song = |a: &str, length| Song { title: "x".into(), artist: a.into(), cover: None }.musical(length);
        assert!(song("Adele", 225.0) && song("will.i.am", 225.0) && song("محمد عبده", 0.0));
        assert!(!song("", 225.0) && !song("tiktok.com", 225.0) && !song("www.tiktok.com", 0.0) && !song("Some channel", 34.0));
    }
    #[test]
    fn after_a_long_time_nothing_starts_by_itself() {
        let t = Instant::now();
        let mut h = Held::default();
        h.started("video", paused(&["song"]), t);
        assert!(h.fresh(t, s(900)) && !h.fresh(t, s(901)));
        // Another song was a choice, not an interruption.
        h.music = true;
        assert!(!h.fresh(t, s(0)));
        h.music = false;
        // The next video of the list does not start the time anew.
        h.started("video", paused(&[]), t + s(600));
        assert!(h.fresh(t + s(900), s(0)) && !h.fresh(t + s(901), s(0)));
    }
    #[test]
    fn another_page_is_told_from_a_new_title() {
        let song = |t: &str, a: &str| Song { title: t.into(), artist: a.into(), cover: None };
        assert!(song("Oh My God", "Adele").elsewhere(&song("A clip", "tiktok.com")));
        assert!(!song("(1) A clip", "tiktok.com").elsewhere(&song("A clip", "tiktok.com")));
    }
    #[test]
    fn only_what_was_interrupted_goes_on() {
        let t = Instant::now();
        // Nothing was playing.
        let mut h = Held::default();
        h.started("video", paused(&[]), t);
        assert!(!h.over(None, None, t) && !h.over(None, None, t + s(100)));
        // One interrupts the other: they go on in turn.
        h.started("clip", paused(&["video"]), t);
        h.started("call", paused(&["clip"]), t);
        assert_eq!(h.apps, ["video", "clip"]);
        // Started by hand, it waits no more.
        h.started("video", paused(&["call"]), t);
        assert_eq!(h.apps, ["clip", "call"]);
        // Everything was paused by hand, then something else began.
        h.started("radio", paused(&[]), t);
        assert!(h.apps.is_empty());
    }
}
