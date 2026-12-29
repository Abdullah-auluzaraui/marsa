//! Waits for new messages in a mailbox (IMAP) and looks for a login code in each. The words of a message never
//! leave its thread: only a code does. Mailboxes are opened read-only, so nothing in them can change.
use crate::{util::thread, Post};
use schannel::{schannel_cred::*, tls_stream};
use smooth_core::{codes, mail};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Connected, and waiting for messages.
    On,
    /// The server does not take the password, not even after a while. Nothing more is tried.
    Refused,
    /// Not reached; tried again by itself.
    Lost,
    Code {
        digits: String,
        from: String,
    },
}
enum Ev {
    Stop,
    Wake,
}
/// Why a conversation ended.
#[derive(Debug, PartialEq)]
enum End {
    Lost,
    Refused,
    Stop,
    /// It has been quiet for the time given.
    Quiet,
    /// The PC was asleep, so who knows what the connection is worth.
    Wake,
}
type Res<T> = std::result::Result<T, End>;

/// The connection of the moment, so that others can end it: its thread sleeps in it.
type Open = Arc<Mutex<Option<TcpStream>>>;

/// A mailbox that is being watched, for as long as this exists.
pub struct Watch(Sender<Ev>, Open);
impl Watch {
    pub fn wake(&self) {
        self.tell(Ev::Wake);
    }
    fn tell(&self, e: Ev) {
        let _ = self.0.send(e);
        if let Some(s) = &*self.1.lock().unwrap() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.tell(Ev::Stop);
    }
}

/// How long a server may take to answer.
const ANSWER: Duration = Duration::from_secs(30);
/// Routers forget connections that are quiet for longer, and servers end them after half an hour.
const QUIET: Duration = Duration::from_secs(9 * 60);
/// How often to ask a server that does not speak up by itself.
const ASK: Duration = Duration::from_secs(20);
/// Seconds until a refused password is tried again. One that has just been made is not known everywhere at once.
const AGAIN: [u64; 4] = [3, 5, 10, 20];
/// How much of a message is read. The words come before the pictures.
const MUCH: usize = 150_000;
/// Older codes have run out.
const FRESH: i64 = 10 * 60;

pub fn watch(address: &str, password: String, server: &'static str, post: Post<(String, News)>) -> Watch {
    let (tx, rx) = channel();
    let open = Open::default();
    let (me, address) = (Watch(tx, open.clone()), address.to_string());
    thread("mail", move || {
        let tell = |n: News| post((address.clone(), n));
        let (mut seen, mut wait) = (Seen::default(), 5);
        let mut again = AGAIN.into_iter();
        loop {
            let since = Instant::now();
            let end = match Line::open(server, &open, &rx) {
                Ok(l) => Talk::new(l).run(&address, &password, &mut seen, &tell),
                Err(e) => e,
            };
            // Asked for in the meantime, or the reason why it ended.
            let end = match rx.try_recv() {
                Ok(Ev::Stop) | Err(TryRecvError::Disconnected) => End::Stop,
                Ok(Ev::Wake) => End::Wake,
                Err(TryRecvError::Empty) => end,
            };
            match end {
                End::Stop => return,
                End::Refused => match again.next() {
                    Some(s) => wait = s,
                    None => return tell(News::Refused),
                },
                End::Wake => wait = 2,
                _ => {
                    // Servers end every connection now and then; that is no news.
                    if since.elapsed() > Duration::from_secs(60) {
                        wait = 2;
                    } else {
                        tell(News::Lost);
                    }
                }
            }
            match rx.recv_timeout(Duration::from_secs(wait)) {
                Ok(Ev::Wake) => wait = 5,
                Ok(Ev::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => wait = (wait * 2).min(300),
            }
        }
    });
    me
}

/// What carries the words to the server and back.
trait Wire {
    fn send(&mut self, s: &str) -> Res<()>;
    /// Whatever comes next.
    fn more(&mut self, wait: Duration) -> Res<Vec<u8>>;
}

/// An encrypted connection. Windows does the encryption, and checks that the server is who it says.
/// (Its own `StreamSocket` cannot: it fails at the first thing Yahoo sends.)
struct Line {
    tls: tls_stream::TlsStream<TcpStream>,
    open: Open,
}
impl Line {
    fn open(server: &str, open: &Open, rx: &Receiver<Ev>) -> Res<Line> {
        let tcp = Line::reach(server).map_err(|_| End::Lost)?;
        *open.lock().unwrap() = tcp.try_clone().ok();
        let open = open.clone();
        // Whoever wanted to end it before it was there has only left word.
        match rx.try_recv() {
            Ok(Ev::Wake) => return Err(End::Wake),
            Ok(Ev::Stop) | Err(TryRecvError::Disconnected) => return Err(End::Stop),
            Err(TryRecvError::Empty) => {}
        }
        let cred = SchannelCred::builder().enabled_protocols(&[Protocol::Tls12]).acquire(Direction::Outbound).map_err(|_| End::Lost)?;
        let tls = tls_stream::Builder::new().domain(server).connect(cred, tcp).map_err(|_| End::Lost)?;
        Ok(Line { tls, open })
    }
    fn reach(server: &str) -> io::Result<TcpStream> {
        const REACH: Duration = Duration::from_secs(10);
        let mut tcp = Err(ErrorKind::NotFound.into());
        for a in (server, 993).to_socket_addrs()? {
            tcp = TcpStream::connect_timeout(&a, REACH);
            if tcp.is_ok() {
                break;
            }
        }
        let tcp = tcp?;
        tcp.set_read_timeout(Some(ANSWER))?;
        tcp.set_write_timeout(Some(ANSWER))?;
        Ok(tcp)
    }
}
impl Drop for Line {
    fn drop(&mut self) {
        *self.open.lock().unwrap() = None;
    }
}
impl Wire for Line {
    fn send(&mut self, s: &str) -> Res<()> {
        self.tls.write_all(s.as_bytes()).and_then(|_| self.tls.flush()).map_err(|_| End::Lost)
    }
    fn more(&mut self, wait: Duration) -> Res<Vec<u8>> {
        let mut b = vec![0; 16384];
        // None at all would mean for ever.
        let _ = self.tls.get_ref().set_read_timeout(Some(wait.max(Duration::from_millis(1))));
        match self.tls.read(&mut b) {
            Ok(n) if n > 0 => {
                b.truncate(n);
                Ok(b)
            }
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => Err(End::Quiet),
            _ => Err(End::Lost),
        }
    }
}

/// How far the mailbox has been read, from one connection to the next: which numbering, and the next number.
#[derive(Default)]
struct Seen(Option<(u32, u32)>);

struct Talk<W: Wire> {
    wire: W,
    buf: Vec<u8>,
    nth: u32,
    /// The server has said that there is something new.
    news: bool,
}
impl<W: Wire> Talk<W> {
    fn new(wire: W) -> Self {
        Talk { wire, buf: vec![], nth: 0, news: false }
    }
    /// One line, together with the blocks of bytes in it (`{12}` at the end of a line announces one).
    fn line(&mut self, wait: Duration) -> Res<Vec<u8>> {
        // Nothing we ask for is this long.
        const LONGEST: usize = MUCH + 100_000;
        let mut from = 0;
        loop {
            if let Some(i) = self.buf[from..].iter().position(|b| *b == b'\n') {
                let end = from + i + 1;
                match block(&self.buf[from..end]) {
                    Some(n) if end + n <= self.buf.len() => {
                        from = end + n;
                        continue;
                    }
                    Some(n) if n > LONGEST => return Err(End::Lost),
                    Some(_) => {}
                    None => {
                        let rest = self.buf.split_off(end);
                        let l = std::mem::replace(&mut self.buf, rest);
                        self.news |= numbered(&l, "EXISTS").is_some();
                        return Ok(l);
                    }
                }
            }
            if self.buf.len() > 2 * LONGEST {
                return Err(End::Lost);
            }
            let b = self.wire.more(wait)?;
            self.buf.extend(b);
        }
    }
    /// The lines before the one that ends the answer, and how that begins: `OK`, `NO` or `BAD`.
    fn ask(&mut self, what: &str) -> Res<(Vec<Vec<u8>>, String)> {
        self.nth += 1;
        let tag = format!("m{} ", self.nth);
        self.wire.send(&format!("{tag}{what}\r\n"))?;
        self.answer(&tag)
    }
    fn answer(&mut self, tag: &str) -> Res<(Vec<Vec<u8>>, String)> {
        let mut out = vec![];
        loop {
            let l = self.line(ANSWER).map_err(late)?;
            if let Some(end) = l.strip_prefix(tag.as_bytes()) {
                return Ok((out, String::from_utf8_lossy(end).trim().to_string()));
            }
            out.push(l);
        }
    }
    fn must(&mut self, what: &str) -> Res<Vec<Vec<u8>>> {
        let (l, end) = self.ask(what)?;
        if end.starts_with("OK") {
            Ok(l)
        } else {
            Err(End::Lost)
        }
    }

    fn run(mut self, address: &str, password: &str, seen: &mut Seen, tell: &dyn Fn(News)) -> End {
        match self.watch(address, password, seen, tell) {
            Ok(()) => End::Lost,
            Err(e) => e,
        }
    }
    fn watch(&mut self, address: &str, password: &str, seen: &mut Seen, tell: &dyn Fn(News)) -> Res<()> {
        self.line(ANSWER).map_err(late)?;
        let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let (_, end) = self.ask(&format!("LOGIN \"{}\" \"{}\"", quote(address), quote(password)))?;
        if !end.starts_with("OK") {
            // Some say no when they only have too much to do.
            let up = end.to_uppercase();
            let busy = ["[UNAVAILABLE]", "[LIMIT]", "[INUSE]", "[SERVERBUG]", "[THROTTLED]", "TOO MANY"].iter().any(|w| up.contains(w));
            return Err(if busy { End::Lost } else { End::Refused });
        }
        let able = self.must("CAPABILITY")?;
        let speaks = able.iter().any(|l| String::from_utf8_lossy(l).to_uppercase().split_whitespace().any(|w| w == "IDLE"));
        let about = self.must("EXAMINE INBOX")?;
        let told = |name: &str| about.iter().find_map(|l| number(&String::from_utf8_lossy(l), name));
        let (Some(order), Some(next)) = (told("[UIDVALIDITY "), told("[UIDNEXT ")) else { return Err(End::Lost) };
        // What was there before the first look is not news.
        let mut next = seen.0.filter(|s| s.0 == order).map_or(next, |s| s.1);
        seen.0 = Some((order, next));
        tell(News::On);
        loop {
            self.news = false;
            for uid in self.since(next)? {
                next = uid + 1;
                seen.0 = Some((order, next));
                self.look(uid, tell)?;
            }
            if self.news {
                continue;
            }
            if speaks {
                self.idle()?;
            } else {
                match self.line(ASK) {
                    Ok(_) | Err(End::Quiet) => drop(self.must("NOOP")?),
                    Err(e) => return Err(e),
                }
            }
        }
    }
    /// The numbers of the messages from this one on, not more than the last few.
    fn since(&mut self, next: u32) -> Res<Vec<u32>> {
        const FEW: usize = 5;
        let l = self.must(&format!("UID SEARCH UID {next}:*"))?;
        let found = l.iter().filter_map(|l| String::from_utf8_lossy(l).strip_prefix("* SEARCH").map(str::to_string));
        // There is always an answer: the last one, even if it is older.
        let mut v: Vec<u32> = found.flat_map(|l| l.split_whitespace().filter_map(|n| n.parse().ok()).collect::<Vec<u32>>()).filter(|n| (next..u32::MAX).contains(n)).collect();
        v.sort();
        Ok(v.split_off(v.len().saturating_sub(FEW)))
    }
    fn look(&mut self, uid: u32, tell: &dyn Fn(News)) -> Res<()> {
        let l = self.must(&format!("UID FETCH {uid} (INTERNALDATE BODY.PEEK[]<0.{MUCH}>)"))?;
        let Some(l) = l.iter().find(|l| numbered(l, "FETCH").is_some()) else { return Ok(()) };
        let Some((head, raw)) = opened(l) else { return Ok(()) };
        // The date may stand before the message or after it.
        let around = head.to_string() + &String::from_utf8_lossy(&l[l.len().min(head.len() + raw.len())..]);
        let at = around.split("INTERNALDATE \"").nth(1).and_then(|t| mail::arrived(t.split('"').next()?));
        if at.is_some_and(|t| crate::util::now() - t > FRESH) {
            return Ok(());
        }
        let letter = mail::read(raw);
        if let Some(digits) = letter.texts.iter().find_map(|t| codes::in_letter(&letter.subject, t)).or_else(|| codes::in_letter(&letter.subject, "")) {
            tell(News::Code { digits, from: letter.from });
        }
        Ok(())
    }
    /// Until the server has something to say, or has been quiet for long.
    fn idle(&mut self) -> Res<()> {
        self.nth += 1;
        let tag = format!("m{} ", self.nth);
        self.wire.send(&format!("{tag}IDLE\r\n"))?;
        let until = Instant::now() + QUIET;
        while !self.news {
            match self.line(until.saturating_duration_since(Instant::now())) {
                Ok(l) if l.starts_with(tag.as_bytes()) || l.starts_with(b"* BYE") => return Err(End::Lost),
                Ok(_) => {}
                Err(End::Quiet) => break,
                Err(e) => return Err(e),
            }
        }
        self.wire.send("DONE\r\n")?;
        self.answer(&tag).map(|_| ())
    }
}
/// Silence where an answer is due.
fn late(e: End) -> End {
    if e == End::Quiet {
        End::Lost
    } else {
        e
    }
}
/// The length in `{12}` at the end of a line.
fn block(line: &[u8]) -> Option<usize> {
    let l = line.strip_suffix(b"\n")?;
    let l = l.strip_suffix(b"\r").unwrap_or(l).strip_suffix(b"}")?;
    std::str::from_utf8(&l[l.iter().rposition(|b| *b == b'{')? + 1..]).ok()?.parse().ok()
}
/// `n` in `* n EXISTS`.
fn numbered(line: &[u8], what: &str) -> Option<u32> {
    let l = String::from_utf8_lossy(&line[..line.len().min(60)]);
    let mut w = l.split_whitespace();
    (w.next()? == "*").then_some(())?;
    let n = w.next()?.parse().ok()?;
    w.next()?.eq_ignore_ascii_case(what).then_some(n)
}
fn number(line: &str, after: &str) -> Option<u32> {
    line.split(after).nth(1)?.split(']').next()?.trim().parse().ok()
}
/// What stands before the first block, and the block.
fn opened(l: &[u8]) -> Option<(std::borrow::Cow<'_, str>, &[u8])> {
    let i = l.iter().position(|b| *b == b'\n')? + 1;
    let n = block(&l[..i])?;
    // As it is, so that its length is that of the bytes.
    let head = std::str::from_utf8(&l[..i]).ok()?;
    Some((head.into(), l.get(i..i + n)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    /// A server that follows a script: what it expects, without the tag, and what it says then. `@` is the tag.
    struct Script {
        steps: VecDeque<(&'static str, Vec<u8>)>,
        said: VecDeque<Vec<u8>>,
        end: End,
        heard: Rc<RefCell<Vec<String>>>,
        tag: String,
    }
    impl Wire for Script {
        fn send(&mut self, s: &str) -> Res<()> {
            self.heard.borrow_mut().push(s.into());
            assert!(s.ends_with("\r\n") && s.matches('\n').count() == 1, "{s:?}");
            let what = if s == "DONE\r\n" {
                s
            } else {
                let (tag, what) = s.split_once(' ').unwrap();
                self.tag = tag.into();
                what
            };
            let (want, say) = self.steps.pop_front().unwrap_or_else(|| panic!("nothing more was expected: {s}"));
            assert_eq!(what.trim_end(), want);
            let i = say.windows(2).rposition(|w| w == b"@ ");
            let say = match i {
                Some(i) => [&say[..i], self.tag.as_bytes(), &say[i + 1..]].concat(),
                None => say,
            };
            // In small pieces, as a slow network brings it.
            self.said.extend(say.chunks(7).map(|c| c.to_vec()));
            Ok(())
        }
        fn more(&mut self, _: Duration) -> Res<Vec<u8>> {
            self.said.pop_front().ok_or_else(|| std::mem::replace(&mut self.end, End::Lost))
        }
    }
    fn play(end: End, seen: &mut Seen, steps: Vec<(&'static str, String)>) -> (End, Vec<News>, usize) {
        let steps: VecDeque<_> = steps.into_iter().map(|(a, b)| (a, b.into_bytes())).collect();
        let n = steps.len();
        let heard = Rc::new(RefCell::new(vec![]));
        let news = RefCell::new(vec![]);
        let s = Script { steps, said: [b"* OK hi\r\n".to_vec()].into(), end, heard: heard.clone(), tag: String::new() };
        let end = Talk::new(s).run("a@gmail.com", "pass\"word", seen, &|n| news.borrow_mut().push(n));
        let left = n - heard.borrow().len();
        (end, news.into_inner(), left)
    }
    const LOGIN: &str = "LOGIN \"a@gmail.com\" \"pass\\\"word\"";
    fn start(next: u32) -> Vec<(&'static str, String)> {
        vec![
            (LOGIN, "@ OK hello\r\n".into()),
            ("CAPABILITY", "* CAPABILITY IMAP4rev1 IDLE\r\n@ OK\r\n".into()),
            ("EXAMINE INBOX", format!("* 3 EXISTS\r\n* OK [UIDVALIDITY 7] x\r\n* OK [UIDNEXT {next}] x\r\n@ OK [READ-ONLY]\r\n")),
        ]
    }
    fn letter(uid: u32, ago: i64, words: &str) -> String {
        let t = crate::util::now() - ago;
        let d = smooth_core::date::Date::of(t);
        let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][d.m as usize - 1];
        let s = t.rem_euclid(86400);
        let raw = format!("From: GitHub <a@b.example>\r\nSubject: Hello\r\n\r\n{words}\r\nm9 OK not the end\r\n");
        format!("* 4 FETCH (UID {uid} BODY[]<0> {{{}}}\r\n{raw} INTERNALDATE \"{:02}-{m}-{} {:02}:{:02}:{:02} +0000\")\r\n@ OK\r\n", raw.len(), d.d, d.y, s / 3600, s / 60 % 60, s % 60)
    }
    const CODE: &str = "Your verification code is 731046";

    #[test]
    fn hears_of_a_code() {
        let mut steps = start(10);
        steps.extend([
            ("UID SEARCH UID 10:*", "* SEARCH 9\r\n@ OK\r\n".into()),
            ("IDLE", "+ idling\r\n* 4 EXISTS\r\n".into()),
            ("DONE", "@ OK\r\n".into()),
            ("UID SEARCH UID 10:*", "* SEARCH 10\r\n@ OK\r\n".into()),
            ("UID FETCH 10 (INTERNALDATE BODY.PEEK[]<0.150000>)", letter(10, 5, CODE)),
            ("UID SEARCH UID 11:*", "* SEARCH 10\r\n@ OK\r\n".into()),
            ("IDLE", "+ idling\r\n".into()),
        ]);
        // The one that says there is something new may come while the message is fetched.
        steps[7].1 = steps[7].1.replacen("* 4 FETCH", "* 5 EXISTS\r\n* 4 FETCH", 1);
        let mut seen = Seen::default();
        let (end, news, left) = play(End::Stop, &mut seen, steps);
        assert_eq!((end, left), (End::Stop, 0));
        assert_eq!(news, [News::On, News::Code { digits: "731046".into(), from: "GitHub".into() }]);
        assert_eq!(seen.0, Some((7, 11)));
    }
    #[test]
    fn catches_up_after_a_break_but_not_with_old_ones() {
        let mut steps = start(13);
        steps.extend([
            ("UID SEARCH UID 11:*", "* SEARCH 12 11\r\n@ OK\r\n".into()),
            ("UID FETCH 11 (INTERNALDATE BODY.PEEK[]<0.150000>)", letter(11, 3600, CODE)),
            ("UID FETCH 12 (INTERNALDATE BODY.PEEK[]<0.150000>)", letter(12, 60, "Your code: 482913. Do not share it.")),
            ("IDLE", "+ idling\r\n".into()),
        ]);
        let (end, news, left) = play(End::Wake, &mut Seen(Some((7, 11))), steps);
        assert_eq!((end, left), (End::Wake, 0));
        assert_eq!(news, [News::On, News::Code { digits: "482913".into(), from: "GitHub".into() }]);
        // The mailbox was numbered anew: begin at its end.
        let mut steps = start(3);
        steps.push(("UID SEARCH UID 3:*", "* SEARCH\r\n* BYE\r\n".into()));
        assert_eq!(play(End::Lost, &mut Seen(Some((6, 11))), steps).2, 0);
    }
    #[test]
    fn tells_a_wrong_password_from_a_busy_server() {
        let no = |s: &str| play(End::Lost, &mut Seen::default(), vec![(LOGIN, format!("@ {s}\r\n"))]);
        assert_eq!(no("NO [AUTHENTICATIONFAILED] Invalid credentials (Failure)").0, End::Refused);
        assert_eq!(no("NO [ALERT] Application-specific password required").0, End::Refused);
        assert_eq!(no("NO [UNAVAILABLE] later").0, End::Lost);
        assert_eq!(no("NO [ALERT] Too many simultaneous connections. (Failure)").0, End::Lost);
        assert_eq!(no("NO").1, []);
    }
    #[test]
    fn asks_servers_that_do_not_speak_up() {
        let mut steps = start(10);
        steps[1].1 = "* CAPABILITY IMAP4rev1\r\n@ OK\r\n".into();
        steps.extend([
            ("UID SEARCH UID 10:*", "* SEARCH 9\r\n@ OK\r\n".into()),
            ("NOOP", "* 4 EXISTS\r\n@ OK\r\n".into()),
            ("UID SEARCH UID 10:*", "* SEARCH 10\r\n@ OK\r\n".into()),
            ("UID FETCH 10 (INTERNALDATE BODY.PEEK[]<0.150000>)", letter(10, 5, "Lunch at 12:30?")),
        ]);
        let (_, news, left) = play(End::Quiet, &mut Seen::default(), steps);
        assert_eq!((news, left), (vec![News::On], 0));
    }
    #[test]
    #[ignore]
    fn goes_on_after_silence_and_can_be_ended() {
        let (open, (_tx, rx)) = (Open::default(), channel());
        let mut l = Line::open("imap.gmail.com", &open, &rx).unwrap();
        assert!(l.more(ANSWER).unwrap().starts_with(b"* OK"));
        assert_eq!(l.more(Duration::from_millis(700)), Err(End::Quiet));
        l.send("m1 CAPABILITY\r\n").unwrap();
        assert!(l.more(ANSWER).unwrap().starts_with(b"* CAPABILITY"));
        while l.more(Duration::from_millis(700)).is_ok() {}
        let other = open.clone();
        thread("end", move || {
            std::thread::sleep(Duration::from_millis(300));
            other.lock().unwrap().as_ref().unwrap().shutdown(Shutdown::Both).unwrap();
        });
        let since = Instant::now();
        assert_eq!(l.more(Duration::from_secs(50)), Err(End::Lost));
        assert!(since.elapsed() < Duration::from_secs(5));
    }
    /// Goes online: `cargo test -p smooth-platform reaches -- --ignored`. The address cannot exist at any of them.
    #[test]
    #[ignore]
    fn does_not_trust_just_anybody() {
        let go = |server| {
            let (_tx, rx) = channel();
            Line::open(server, &Open::default(), &rx).map(|_| ())
        };
        assert_eq!(go("imap.gmail.com"), Ok(()));
        // The right server, by a name its certificate does not have.
        let bare = ("imap.gmail.com", 993).to_socket_addrs().unwrap().find(|a| a.is_ipv4()).unwrap().ip().to_string();
        assert_eq!(go(&bare), Err(End::Lost));
    }
    #[test]
    #[ignore]
    fn reaches_the_servers() {
        let since = Instant::now();
        let all = ["gmail.com", "icloud.com", "yahoo.com"].map(|home| {
            let a = format!("a..b@{home}");
            let (tx, rx) = channel();
            let tx = std::sync::Mutex::new(tx);
            let w = watch(&a, "abcdefghijklmnop".into(), mail::provider(&a).unwrap().server, std::sync::Arc::new(move |n| drop(tx.lock().unwrap().send(n))));
            (a, rx, w)
        });
        for (a, rx, _w) in all {
            assert_eq!(rx.recv_timeout(Duration::from_secs(90)), Ok((a, News::Refused)));
            assert!(since.elapsed() >= Duration::from_secs(AGAIN.iter().sum()), "a new password gets time");
        }
    }
    #[test]
    fn survives_nonsense() {
        for said in ["{99999999999}\r\n", "* 1 FETCH (BODY[] {5}\r\nab", "\r\n\r\n", "@ ", "* 4 FETCH (BODY[] {900000}\r\n", "* 4 FETCH ({0}\r\n)\r\n@ OK\r\n"] {
            let mut steps = start(1);
            steps.extend([("UID SEARCH UID 1:*", "* SEARCH 1 x -5 99999999999\r\n@ OK\r\n".into()), ("UID FETCH 1 (INTERNALDATE BODY.PEEK[]<0.150000>)", said.into())]);
            if said.contains("@ OK") {
                steps.push(("IDLE", String::new()));
            }
            assert_eq!(play(End::Lost, &mut Seen::default(), steps).0, End::Lost, "{said}");
        }
    }
}
