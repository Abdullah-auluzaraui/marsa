//! After a restart: offering to open again what was open, and putting the windows where they were.
use crate::app::{file, App, Tick};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::Again;
use smooth_core::session::{self, Place, Session};
use smooth_core::store;
use smooth_platform::{apps, keys, util, wins};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

/// How long after the sign-in the question comes: what starts with Windows is there by then.
pub const SETTLED: u64 = 8000;
const ASKED: Duration = Duration::from_secs(60);
/// Some take a while to show their first window.
const PATIENCE: Duration = Duration::from_secs(45);
/// How long the next app waits for the window of the one before.
const TURN: Duration = Duration::from_secs(8);

/// The windows that are still to come, and those that were there before.
pub struct Returning {
    places: Vec<Place>,
    known: Vec<isize>,
    until: Instant,
    /// Tells the thread that starts them whose window has come.
    came: Sender<String>,
}

/// Wait for the window of this app, but not for ever.
fn turn(came: &Receiver<String>, app: &str, most: Duration) {
    let end = Instant::now() + most;
    while came.recv_timeout(end.saturating_duration_since(Instant::now())).is_ok_and(|a| a != app) {}
}

impl App {
    /// Called a moment after the windows have changed, and once after the start.
    pub fn session(&mut self) {
        if self.st.cfg.general.again == Again::Never {
            return;
        }
        if let Some(old) = self.last_session.take() {
            let gone = self.closed(&old.places);
            if !gone.is_empty() {
                self.places = old.places;
                if self.st.cfg.general.again == Again::Always {
                    return self.bring_back();
                }
                self.st.back = Some(Back { apps: gone, stage: Return::Ask, until: Instant::now() + ASKED });
                self.dirty |= topic::PILL;
                return;
            }
        }
        // What was open last time is remembered until there is an answer.
        if self.st.back.is_none() && !util::shutting_down() {
            let (boot, logon) = util::logon();
            let now = Session { boot, logon, places: self.open_places() };
            if now.places != self.places || !self.kept_session {
                self.kept_session = store::save(&file("session.json"), &now).is_ok();
                self.places = now.places;
            }
        }
    }
    fn open_places(&self) -> Vec<Place> {
        let st = &self.st;
        let mine = |w: &&wins::Win| w.pid != std::process::id() && !util::file_stem(&w.exe).eq_ignore_ascii_case("explorer");
        st.wins
            .iter()
            .filter(mine)
            .filter_map(|w| wins::place(w.hwnd).map(|(at, maximized)| Place { app: st.owner.get(&w.hwnd).cloned().unwrap_or_default(), at, maximized, minimized: w.minimized }))
            .collect()
    }
    /// Those apps of the last session that are not open but could be.
    fn closed(&self, places: &[Place]) -> Vec<String> {
        let open: Vec<String> = self.st.owner.values().cloned().collect();
        let there = |a: &String| self.st.app(a).is_some() || a.contains(":\\") && std::path::Path::new(a).exists();
        session::missing(places, &open).into_iter().filter(there).collect()
    }
    pub fn bring_back(&mut self) {
        let gone = self.closed(&self.places);
        if gone.is_empty() {
            return self.stay();
        }
        let until = Instant::now() + PATIENCE + TURN * (gone.len() as u32 - 1);
        let (came, comes) = channel();
        let places = self.places.iter().filter(|p| gone.contains(&p.app)).cloned().collect();
        self.returning = Some(Returning { places, known: self.st.wins.iter().map(|w| w.hwnd).collect(), until, came });
        self.st.back = Some(Back { apps: gone.clone(), stage: Return::Opening(0), until });
        self.dirty |= topic::PILL;
        util::thread("bring back", move || {
            for a in gone {
                apps::launch(&a, false);
                // One after the other: all at once, right after the sign-in, they slow down everything, the keys too.
                turn(&comes, &a, TURN);
                std::thread::sleep(Duration::from_millis(600));
            }
        });
    }
    /// No, or nobody answered.
    pub fn stay(&mut self) {
        self.st.back = None;
        self.dirty |= topic::PILL;
        self.after(Tick::Session, 0);
    }
    /// The windows have changed: see whether some of those that are awaited have come.
    pub fn returned(&mut self) {
        let Some(r) = &mut self.returning else { return };
        let st = &mut self.st;
        // Many show a small window first, which stays as it is; the place waits for the real one.
        let fresh: Vec<(isize, String)> = st.wins.iter().filter(|w| !w.minimized && !r.known.contains(&w.hwnd) && wins::resizable(w.hwnd)).map(|w| (w.hwnd, st.owner[&w.hwnd].clone())).collect();
        r.known.extend(fresh.iter().map(|f| f.0));
        for (_, app) in &fresh {
            let _ = r.came.send(app.clone());
        }
        for (w, p) in session::settle(&mut r.places, &fresh) {
            wins::put(w, p.at, p.maximized);
            if p.minimized {
                wins::minimize(w);
            }
        }
        if let Some(b) = st.back.as_mut().filter(|b| matches!(b.stage, Return::Opening(_))) {
            let done = b.apps.iter().filter(|a| st.owner.values().any(|o| o == *a)).count();
            if b.stage != Return::Opening(done) {
                b.stage = Return::Opening(done);
                self.dirty |= topic::PILL;
            }
            if done == b.apps.len() {
                b.finish();
                keys::renew();
            }
        }
        if r.places.is_empty() || r.until < Instant::now() {
            self.returning = None;
        }
    }
    /// What the pill says about it has run out.
    pub fn back_expires(&mut self) {
        let Some(b) = self.st.back.as_mut().filter(|b| b.until <= Instant::now()) else { return };
        match b.stage {
            Return::Opening(_) => {
                b.finish();
                keys::renew();
            }
            _ => self.stay(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_next_app_waits_for_the_one_before() {
        let (came, comes) = channel();
        came.send("mail".to_string()).unwrap();
        came.send("code".to_string()).unwrap();
        came.send("web".to_string()).unwrap();
        turn(&comes, "code", Duration::from_secs(60));
        assert_eq!(comes.try_recv().as_deref(), Ok("web"), "waited for its own window and no longer");
        let start = Instant::now();
        turn(&comes, "code", Duration::from_millis(50));
        assert!(start.elapsed() >= Duration::from_millis(50), "one that shows nothing gets its time");
        drop(came);
        turn(&comes, "code", Duration::from_secs(60));
        assert!(start.elapsed() < Duration::from_secs(30), "nobody is listening for windows any more");
    }
}
