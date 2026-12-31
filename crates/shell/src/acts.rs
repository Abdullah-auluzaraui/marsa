//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Settings(to) => {
                self.open(What::Settings(to.page), Some(at.monitor), None);
                self.st.aim = to.row;
                self.reveal = true;
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = matches!(w, What::Widget(smooth_core::config::Island::Apps)).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            // *More* next to an open panel: without the panel there is room for the other apps, so the bar has to stay.
            Act::Close if at.slot == Slot::Bar(smooth_core::config::Island::Apps) && self.covered.contains(&at.monitor) => self.close_panel_only(at.monitor),
            Act::Close => self.close(true),

            Act::App(id) => self.app(&id),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if wins::end_task(pid) {
                    tray::sweep_after(pid);
                    self.keep_panel(pid, at);
                } else {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.unlist(h);
                self.after(Tick::Windows, 200);
            }

            Act::Source => self.source(at),
            Act::Enlarge => self.enlarge(),
            Act::Sing => {
                self.st.sing ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Words => self.set(|c| c.home.lyrics = true),
            Act::Again => {
                if let Some(t) = &self.st.track {
                    self.st.lyrics.retain(|l| !l.0.is(&t.app, &t.title, t.duration));
                }
                self.dirty |= topic::VIEW;
            }
            // A player that lands a hair before it would show the line above.
            Act::Verse(at) => {
                self.st.leaf = None;
                self.seek(at + 0.05);
            }
            Act::Leap(by) => {
                if let Some(now) = self.st.track.as_ref().map(|t| t.now()) {
                    self.seek(now + by);
                }
            }
            Act::SourceTab(i) => {
                if let Some(t) = self.st.tabs.get(i).cloned() {
                    self.close(false);
                    jobs::turn_to(&self.link, t);
                }
            }
            Act::CloseSource => self.close_source(at),
            Act::CloseTab(i) => {
                if let Some(t) = self.st.tabs.get(i).cloned() {
                    self.close_menu();
                    jobs::close_tab(&self.link, self.before, t);
                }
            }
            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.st.paused_until = (!t.playing).then(|| Instant::now() + crate::app::PAUSED);
                        self.touched = true;
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes.max(1) * 60, true),
            Act::Call(c) => drop(self.to.discord.send(c)),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.resume(left),
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.end_timer();
                self.cancel(Tick::Second);
            }

            Act::Waiting => {
                self.set_field(None);
                let there = self.is_open(&What::Home, at.monitor) && !self.soft;
                let on = std::mem::replace(&mut self.st.tab, Tab::Notes) == Tab::Notes;
                self.dirty |= topic::VIEW;
                if !there || on && !self.st.large {
                    self.act(Act::Toggle(What::Home), at);
                }
                // The large song has no lists.
                self.st.large = false;
            }
            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                let _ = self.to.notes.send(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::MailLink(None) => {
                self.st.linking = None;
                self.dirty |= topic::VIEW | topic::PILL;
            }
            Act::MailLink(Some(address)) => {
                self.st.linking = Some(Linking { address, step: Step::Key });
                self.act(Act::MailPage(Step::Key), at);
            }
            Act::MailPage(step) => {
                let Some(l) = &self.st.linking else { return };
                let Some(p) = smooth_core::mail::provider(&l.address) else { return };
                let page = p.page(p.twice.filter(|_| step == Step::Twice).unwrap_or(p.keys), &l.address);
                self.st.drafts.remove(&Field::MailKey);
                self.link_step(step);
                self.act(Act::Url(page), at);
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get_mut(i) {
                    let act = h.sure().then(|| h.act.clone());
                    self.dirty |= topic::SEARCH;
                    if let Some(a) = act {
                        self.act(a, at);
                    }
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                // A test never turns the computer off.
                if self.run.hands_off {
                    return;
                }
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                self.dirty |= topic::NET;
            }
            Act::NightLight => {
                if power::flip_night().is_none() {
                    return self.act(Act::Url(NIGHT.into()), at);
                }
                self.st.night = power::night();
                self.dirty |= topic::POWER;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Microphone(id) => {
                self.st.sound.mic.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                power::set_mode(m);
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                power::set_plan(id);
                self.st.plans = power::plans();
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Licences => {
                let file = util::data_dir().join("licences.txt");
                // The program is given to others as a single file, so it carries them inside.
                match std::fs::write(&file, concat!(include_str!("../../../THIRD_PARTY_NOTICES.md"), "\n\n", include_str!("../../../LICENSE"))) {
                    Ok(()) => self.act(Act::Url(file.to_string_lossy().into_owned()), at),
                    Err(e) => self.say(tr("Licences"), &e.to_string()),
                }
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::City(name, zone) => {
                self.st.drafts.insert(Field::City, TextBox::default());
                self.set_field(None);
                self.set(|c| c.feeds.cities.push((name, zone)));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::ClaudeSetup => {
                match crate::install::claude_setup() {
                    Ok(()) => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Err(e) => self.say(tr("That did not work"), &e),
                }
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::NextLanguage => smooth_platform::keys::next_language(),
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::BringBack(true) => self.bring_back(),
            Act::BringBack(false) => self.stay(),
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str) -> Vec<isize> {
        self.st.tasks.iter().find(|t| t.id == id).map(|t| t.windows.clone()).unwrap_or_default()
    }
    fn seek(&mut self, to: f64) {
        if let Some(t) = &mut self.st.track {
            (t.position, t.at) = (to.clamp(0.0, t.duration), Instant::now());
            let _ = self.to.media.send(media::Cmd::Seek(t.position));
            self.dirty |= topic::MEDIA;
        }
    }
    /// Bring up what plays the music, and in a browser its tab.
    fn source(&mut self, at: At) {
        let (Some(id), Some(t)) = (self.st.source(), &self.st.track) else { return };
        let windows: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.hwnd).collect();
        if windows.is_empty() {
            // It plays without a window; starting it again brings that back.
            return self.launch(id, false);
        }
        let heard = self.heard.get(&t.app).map(|h| (h.1.clone(), h.0 == t.title));
        jobs::source(&self.link, t.title.clone(), t.playing, windows, heard);
        self.asked = Some(at);
    }
    /// Close the page the music comes from, and leave the rest of the browser alone.
    fn close_source(&mut self, at: At) {
        let (Some(id), Some(t)) = (self.st.source(), &self.st.track) else { return };
        let windows: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.hwnd).collect();
        if windows.is_empty() {
            return;
        }
        let heard = self.heard.get(&t.app).map(|h| (h.1.clone(), h.0 == t.title));
        jobs::close_source(&self.link, self.before, t.title.clone(), t.playing, windows, heard);
        self.asked = Some(at);
    }
    /// It has been found, or there is more than one place it could be.
    pub fn found(&mut self, r: Result<isize, Vec<smooth_platform::tabs::Tab>>) {
        match r {
            Ok(h) => {
                self.asked = None;
                self.close(false);
                wins::activate(h);
            }
            Err(tabs) => self.which(tabs, Menu::Tabs),
        }
    }
    /// Ask which of these tabs is meant.
    pub fn which(&mut self, tabs: Vec<smooth_platform::tabs::Tab>, menu: Menu) {
        // Whoever has left the panel by now does not want to be asked.
        if let Some(at) = self.asked.take().filter(|_| self.panel() == Some(&What::Home)) {
            self.st.tabs = tabs;
            self.open_menu(What::Menu(menu), at.monitor, at.x, at.y);
        }
    }
    /// What was typed for a mailbox cannot be used. The panel for it lies on top of the pill, so it says so itself.
    fn amiss(&mut self, typed: String, title: &str, body: &str) {
        if self.panel() != Some(&What::Mail) {
            return self.say(title, body);
        }
        let why = [title, body].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(". ");
        crate::uia::announce(self, &why);
        self.st.amiss = Some((typed, why));
        self.dirty |= topic::VIEW;
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str) {
        let w = self.windows_of(id);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        let Some(w) = smooth_core::tasks::to_show(&self.windows_of(id), self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            let _ = self.to.notes.send(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i), self.screen(at.monitor)) {
            let x = |v: f32| screen.m.x + (v * screen.scale).round() as i32;
            let y = |v: f32| screen.m.y + (v * screen.scale).round() as i32;
            let place = windows::Win32::Foundation::RECT { left: x(at.from.x), top: y(at.from.y), right: x(at.from.right()), bottom: y(at.from.bottom()) };
            let pid = tray::owner_pid(t);
            tray::click(t, c, x(at.x), y(at.y), place);
            if c == tray::Click::Right && self.shown.panel.is_some() {
                self.lend(pid, at);
            }
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                // On another day's page a day has to be named only to mean a different one.
                let day = if f == Field::Agenda && e.day == today { self.st.day } else { e.day };
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        let start = day.at(m.unwrap_or(0));
                        if self.st.cfg.feeds.remind.ahead().is_some_and(|a| start - a <= util::local_now()) {
                            self.soon.push(start);
                        }
                        self.st.own.push(OwnEvent { title: e.title, start });
                        self.events_changed();
                    }
                }
                clear(self);
                // With a time it went to the calendar, so that is where to see it.
                if f == Field::Todo && e.minutes.is_some() {
                    self.open(What::Calendar, None, None);
                    self.st.day = day;
                }
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::City => {
                let first = smooth_core::zones::cities(&self.st.zones, &text).first().map(|(n, z)| (n.to_string(), z.to_string()));
                if let Some((n, z)) = first.filter(|_| !text.is_empty()) {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.feeds.cities.push((n, z)));
                }
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Mail => match smooth_core::mail::address(&text) {
                Some(a) if smooth_core::mail::provider(&a).is_some() => {
                    clear(self);
                    self.set_field(None);
                    self.act(Act::MailLink(Some(a)), self.keyboard());
                }
                Some(_) => self.amiss(text, tr("Only Gmail, iCloud and Yahoo work for now"), tr("Mailboxes of a school or a company do not")),
                None if !text.is_empty() => self.amiss(text, tr("That is not a mail address"), ""),
                None => {}
            },
            Field::MailKey => match smooth_core::mail::key(&text) {
                Some(k) => self.link_mail(&k),
                None if !text.is_empty() => self.amiss(text, tr("That is not an app password"), tr("It has sixteen letters")),
                None => {}
            },
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::Font | Field::Github => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.tip = None;
        self.dirty |= topic::VIEW;
        let Some((c, _, _, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
