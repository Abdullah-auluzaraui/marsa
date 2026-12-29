//! Mail from the user's own mailboxes: whose server to ask, and the words of a message.
use crate::date::Date;

/// Where a mailbox is, and where its owner gets a password for one program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Provider {
    pub name: &'static str,
    /// Whose account it is.
    pub owner: &'static str,
    pub server: &'static str,
    pub keys: &'static str,
    /// Where 2-step verification is, for those that make no such password without it.
    pub twice: Option<&'static str>,
}
impl Provider {
    /// The way to one of its pages as the owner of this mailbox. Without it Google takes the first account of the
    /// browser, and a password made there does not open the mailbox. Apple and Yahoo know no such way.
    pub fn page(&self, url: &str, address: &str) -> String {
        if self.owner != "Google" {
            return url.into();
        }
        let who = crate::search::encode(address);
        format!("https://accounts.google.com/AccountChooser?Email={who}&continue={}", crate::search::encode(&format!("{url}?authuser={who}")))
    }
}
const GMAIL: Provider = Provider {
    name: "Gmail",
    owner: "Google",
    server: "imap.gmail.com",
    keys: "https://myaccount.google.com/apppasswords",
    twice: Some("https://myaccount.google.com/signinoptions/two-step-verification"),
};
const ICLOUD: Provider = Provider { name: "iCloud", owner: "Apple", server: "imap.mail.me.com", keys: "https://account.apple.com/account/manage", twice: Some("https://support.apple.com/102660") };
const YAHOO: Provider = Provider { name: "Yahoo", owner: "Yahoo", server: "imap.mail.yahoo.com", keys: "https://login.yahoo.com/account/security", twice: None };

/// An address the way servers write it, if it can be one. Nothing in it may end a line or a quoted word.
pub fn address(typed: &str) -> Option<String> {
    let t = crate::i18n::plain(typed).trim().to_lowercase();
    let (name, domain) = t.split_once('@')?;
    let fine = |s: &str, more: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c));
    (fine(name, "._+-") && fine(domain, ".-") && domain.contains('.') && t.len() < 255).then_some(t)
}
/// `None` for those that do not let a program in with a password, or that we do not know.
pub fn provider(address: &str) -> Option<Provider> {
    let domain = address.rsplit('@').next()?;
    match domain {
        "gmail.com" | "googlemail.com" => Some(GMAIL),
        "icloud.com" | "me.com" | "mac.com" => Some(ICLOUD),
        "ymail.com" | "rocketmail.com" => Some(YAHOO),
        d if d.starts_with("yahoo.") => Some(YAHOO),
        _ => None,
    }
}
/// The password for one program, as Google, Apple and Yahoo write it: sixteen letters, mostly in groups of four.
pub fn key(copied: &str) -> Option<String> {
    let t = copied.trim();
    let letters: String = t.chars().filter(|c| !matches!(c, ' ' | '-' | '\u{A0}')).collect();
    let groups = letters.len() == t.chars().count() || t.split([' ', '-', '\u{A0}']).all(|g| g.len() == 4);
    (letters.len() == 16 && groups && letters.bytes().all(|b| b.is_ascii_lowercase())).then_some(letters)
}

/// When a message reached the server, UTC: `28-Dec-2026 09:10:11 +0300`.
pub fn arrived(s: &str) -> Option<i64> {
    let mut p = s.split_whitespace();
    let (day, time, zone) = (p.next()?, p.next()?, p.next()?);
    let mut d = day.splitn(3, '-');
    let (d, m, y) = (d.next()?.parse().ok()?, d.next()?, d.next()?.parse().ok()?);
    let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|n| n.eq_ignore_ascii_case(m))? as u8 + 1;
    let date = Date::new(y, m, d);
    let t: Vec<i64> = time.split(':').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let away: i64 = zone.parse().ok()?;
    ((1970..3000).contains(&y) && (1..=date.month_len()).contains(&d) && t.len() == 3 && t.iter().all(|n| (0..61).contains(n)) && away.abs() < 2400)
        .then(|| date.at(t[0] * 60 + t[1]) + t[2] - (away / 100 * 60 + away % 100) * 60)
}

/// What a message says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letter {
    /// The name of the sender, or the address.
    pub from: String,
    pub subject: String,
    /// The same words once or twice: plain ones first, then those of the page.
    pub texts: Vec<String>,
}

/// Reads a message as it travels. It may be cut off at the end.
pub fn read(raw: &[u8]) -> Letter {
    let (head, body) = halves(raw);
    let mut texts = vec![];
    part(&head, body, 0, &mut texts);
    texts.sort_by_key(|t: &(bool, String)| t.0);
    let from = words(&field(&head, "from").unwrap_or_default());
    let name = from.split('<').next().unwrap_or("").trim().trim_matches('"').trim();
    let name = if name.is_empty() { from.trim_matches(['<', '>', ' ']) } else { name };
    // One line, whatever the sender put in it.
    let line = |s: &str| s.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().take(80).collect();
    Letter { from: line(name), subject: words(&field(&head, "subject").unwrap_or_default()), texts: texts.into_iter().map(|t| t.1).collect() }
}
/// The lines above the first empty one, each with those that carry it on, and what comes below.
fn halves(raw: &[u8]) -> (Vec<String>, &[u8]) {
    let mut head: Vec<String> = vec![];
    let mut rest = raw;
    while !rest.is_empty() {
        let end = rest.iter().position(|b| *b == b'\n').map_or(rest.len(), |i| i + 1);
        let line = text(&rest[..end], "");
        rest = &rest[end..];
        let line = line.trim_end_matches(['\r', '\n']);
        match head.last_mut() {
            _ if line.is_empty() => break,
            Some(l) if line.starts_with([' ', '\t']) => l.push_str(line),
            _ => head.push(line.into()),
        }
    }
    (head, rest)
}
fn field(head: &[String], name: &str) -> Option<String> {
    head.iter().find_map(|l| l.split_once(':').filter(|(n, _)| n.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string()))
}
/// `boundary` in `multipart/mixed; boundary="x"`.
fn param(value: &str, name: &str) -> Option<String> {
    value.split(';').skip(1).find_map(|p| p.split_once('=').filter(|(n, _)| n.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().trim_matches('"').to_string()))
}

/// How deep parts may be inside of parts.
const DEEP: u8 = 6;
fn part(head: &[String], body: &[u8], depth: u8, out: &mut Vec<(bool, String)>) {
    let kind = field(head, "content-type").unwrap_or_else(|| "text/plain".into());
    let name = kind.split(';').next().unwrap_or("").trim().to_lowercase();
    if name.starts_with("multipart/") {
        let Some(b) = param(&kind, "boundary").filter(|b| !b.is_empty() && depth < DEEP) else { return };
        let mark = format!("--{b}");
        let mut start = None;
        let mut at = 0;
        for line in body.split_inclusive(|b| *b == b'\n') {
            if line.starts_with(mark.as_bytes()) {
                if let Some(s) = start {
                    let (h, b) = halves(&body[s..at]);
                    part(&h, b, depth + 1, out);
                }
                start = (!line[mark.len()..].starts_with(b"--")).then_some(at + line.len());
            }
            at += line.len();
        }
        // The end was cut off.
        if let Some(s) = start {
            let (h, b) = halves(&body[s..]);
            part(&h, b, depth + 1, out);
        }
        return;
    }
    let page = name == "text/html";
    if !page && name != "text/plain" || field(head, "content-disposition").is_some_and(|d| d.to_lowercase().starts_with("attachment")) {
        return;
    }
    let bytes = match field(head, "content-transfer-encoding").unwrap_or_default().to_lowercase().as_str() {
        "base64" => base64(body),
        "quoted-printable" => quoted(body, false),
        _ => body.to_vec(),
    };
    let t = text(&bytes, &param(&kind, "charset").unwrap_or_default());
    out.push((page, if page { visible(&t) } else { t }));
}

/// shortcut: only UTF-8 and Western letters; digits are the same in the others, so a code in them is missed
/// only where the word for it is not English. Ask Windows for the rest when somebody misses one.
fn text(b: &[u8], charset: &str) -> String {
    let western = ["iso-8859-1", "windows-1252"].iter().any(|c| charset.eq_ignore_ascii_case(c));
    match std::str::from_utf8(b) {
        Ok(t) if !western || t.is_ascii() => t.into(),
        _ if western => b.iter().map(|b| *b as char).collect(),
        _ => String::from_utf8_lossy(b).into_owned(),
    }
}
/// Leaves out whatever does not belong.
fn base64(b: &[u8]) -> Vec<u8> {
    let (mut out, mut bits, mut n) = (Vec::with_capacity(b.len() / 4 * 3), 0u32, 0);
    for c in b {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        (bits, n) = (bits << 6 | v as u32, n + 6);
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}
/// `=20`, and a `=` at the end of a line that goes on. In a header `_` is a space.
fn quoted(b: &[u8], header: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    let hex = |b: Option<&u8>| b.and_then(|b| (*b as char).to_digit(16));
    while i < b.len() {
        match (b[i], hex(b.get(i + 1)), hex(b.get(i + 2))) {
            (b'=', Some(x), Some(y)) => {
                out.push((x * 16 + y) as u8);
                i += 3;
            }
            (b'=', ..) if b.get(i + 1) == Some(&b'\n') => i += 2,
            (b'=', ..) if b.get(i + 1..i + 3) == Some(b"\r\n") => i += 3,
            (b'_', ..) if header => {
                out.push(b' ');
                i += 1;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}
/// `=?utf-8?B?…?=` in a header. A letter may be split between two of them.
fn words(s: &str) -> String {
    let mut out = String::new();
    let mut run: (Vec<u8>, String) = Default::default();
    let mut rest = s;
    while let Some(i) = rest.find("=?") {
        let mut p = rest[i + 2..].splitn(4, '?');
        let (Some(set), Some(way), Some(data), Some(after)) = (p.next(), p.next(), p.next(), p.next()) else { break };
        let bytes = match way {
            "B" | "b" => base64(data.as_bytes()),
            "Q" | "q" => quoted(data.as_bytes(), true),
            _ => break,
        };
        let Some(after) = after.strip_prefix('=') else { break };
        // Space between two of them means nothing.
        if !rest[..i].trim().is_empty() || run.1 != set {
            out += &text(&run.0, &run.1);
            run.0.clear();
            if !rest[..i].trim().is_empty() {
                out += &rest[..i];
            }
        }
        run.0.extend(bytes);
        run.1 = set.into();
        rest = after;
    }
    out + &text(&run.0, &run.1) + rest
}

/// The words of a page, one line for each block.
fn visible(page: &str) -> String {
    const BLOCKS: &[&str] = &["br", "p", "div", "tr", "table", "li", "ul", "ol", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "center", "section", "header", "footer", "pre", "blockquote", "title"];
    const UNSEEN: &[&str] = &["style", "script", "head"];
    // As long as the page, byte for byte.
    let low = page.to_ascii_lowercase();
    let mut out = String::new();
    let mut at = 0;
    while let Some(i) = page[at..].find('<') {
        // Line breaks in the source are only spaces.
        out.extend(page[at..at + i].chars().map(|c| if c.is_whitespace() { ' ' } else { c }));
        at += i + 1;
        if page[at..].starts_with("!--") {
            at = page[at..].find("-->").map_or(page.len(), |e| at + e + 3);
            continue;
        }
        let name: &str = low[at..].trim_start_matches('/').split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        let opens = !low[at..].starts_with('/');
        let end = crate::toast::end_of_tag(&page[at..]).map_or(page.len(), |e| at + e + 1);
        at = end;
        if opens && UNSEEN.contains(&name) {
            at = low[at..].find(&format!("</{name}")).map_or(page.len(), |e| at + e);
        } else if BLOCKS.contains(&name) {
            out.push('\n');
        } else if matches!(name, "td" | "th") {
            out.push(' ');
        }
    }
    out.extend(page[at..].chars().map(|c| if c.is_whitespace() { ' ' } else { c }));
    let out = crate::toast::plain(&out.replace("&nbsp;", " ").replace("&zwnj;", "").replace("&zwj;", "").replace("&shy;", ""));
    out.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_page_opens_for_the_mailbox_that_is_linked() {
        let page = |a: &str| provider(a).map(|p| p.page(p.keys, a)).unwrap();
        assert_eq!(
            page("a.b+c@gmail.com"),
            "https://accounts.google.com/AccountChooser?Email=a.b%2Bc%40gmail.com&continue=https%3A%2F%2Fmyaccount.google.com%2Fapppasswords%3Fauthuser%3Da.b%252Bc%2540gmail.com"
        );
        assert_eq!(page("a@yahoo.com"), YAHOO.keys);
    }
    #[test]
    fn knows_the_servers() {
        let server = |a: &str| provider(a).map(|p| p.server);
        assert_eq!(server("a@gmail.com"), Some("imap.gmail.com"));
        assert_eq!(server("a@me.com"), Some("imap.mail.me.com"));
        assert_eq!(server("a@yahoo.co.uk"), Some("imap.mail.yahoo.com"));
        for a in ["a@outlook.com", "a@notgmail.com", "a@gmail.com.example", "a@myyahoo.com", ""] {
            assert_eq!(server(a), None, "{a}");
        }
        assert_eq!(address(" Some.One+x@Gmail.com\u{200F} ").as_deref(), Some("some.one+x@gmail.com"));
        for a in ["", "a", "@gmail.com", "a@", "a@gmail", "a\"b@gmail.com", "a b@gmail.com", "a@b@gmail.com", "a\r\n@gmail.com", "a@gmail.com x"] {
            assert_eq!(address(a), None, "{a}");
        }
    }
    #[test]
    fn knows_a_password_when_it_is_copied() {
        for k in ["abcd efgh ijkl mnop", "abcdefghijklmnop", " abcd-efgh-ijkl-mnop\n", "abcd\u{A0}efgh\u{A0}ijkl\u{A0}mnop"] {
            assert_eq!(key(k).as_deref(), Some("abcdefghijklmnop"), "{k}");
        }
        for k in ["", "abcdefghijklmno", "abcdefghijklmnopq", "Abcd efgh ijkl mnop", "abcd efgh ijkl mn12", "it was a cold winter", "a quite long text", "ąbcdefghijklmno"] {
            assert_eq!(key(k), None, "{k}");
        }
    }
    #[test]
    fn knows_when_it_came() {
        assert_eq!(arrived("28-Dec-2026 09:10:11 +0300"), Some(1_798_438_211));
        assert_eq!(arrived(" 1-Jan-1970 00:00:00 -0130"), Some(5400));
        for s in ["", "28-Dec-2026", "28-Foo-2026 09:10:11 +0000", "31-Feb-2026 09:10:11 +0000", "x-y-z a:b:c d", "28-Dec-2026 09:10 +0000", "1-Jan-99999999 00:00:00 +0000"] {
            assert_eq!(arrived(s), None, "{s}");
        }
    }
    #[test]
    fn reads_plain_letters() {
        let l = read(b"From: \"GitHub\" <noreply@github.com>\r\nSUBJECT: Your\r\n code\r\n\r\nHello\r\n123");
        assert_eq!((l.from.as_str(), l.subject.as_str()), ("GitHub", "Your code"));
        assert_eq!(l.texts, ["Hello\r\n123"]);
        assert_eq!(read(b"From: <a@b.example>\n\nx").from, "a@b.example");
        assert_eq!(read(b"From: =?utf-8?Q?=D8=A3?=\n =?utf-8?B?2KjYtNix?= <a@b.example>\nSubject: =?iso-8859-1?q?caf=E9_1?= ok\n\n").from, "أبشر");
        assert_eq!(read(b"Subject: =?iso-8859-1?q?caf=E9_1?= ok\n\n").subject, "café 1 ok");
        assert_eq!(read(b"Subject: a =?x ?= =?utf-8?z?a?= b\n\n").subject, "a =?x ?= =?utf-8?z?a?= b");
    }
    #[test]
    fn reads_letters_with_parts() {
        let raw = b"Content-Type: multipart/mixed; boundary=\"out\"\r\n\r\nnot this\r\n--out\r\nContent-Type: multipart/alternative;\r\n boundary=in\r\n\r\n\
            --in\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n<p>=D8=B1=D9=85=D8=B2 1=\r\n23</p>\r\n\
            --in\r\nContent-Type: text/plain\r\nContent-Transfer-Encoding: base64\r\n\r\nY29kZQ==\r\n--in--\r\n\
            --out\r\nContent-Type: text/plain\r\nContent-Disposition: attachment; filename=a.txt\r\n\r\nnor this\r\n--out\r\nContent-Type: image/png\r\n\r\nnor\r\n--out--\r\nand this neither";
        assert_eq!(read(raw).texts, ["code", "رمز 123"]);
        // Cut off in the middle.
        assert_eq!(read(b"Content-Type: multipart/x; boundary=b\n\n--b\n\nhalf a wo").texts, ["half a wo"]);
    }
    #[test]
    fn sees_what_a_page_shows() {
        let page = "<html><head><title>no</title><style>p{color:#123456}</style></head><body><!-- 111111 --><p style=\"a>b\">Your\n  code:<br/><b>12</b>3&nbsp;456</p>\
            <table><tr><td>7</td><td>8</td></tr><tr><td>&lt;9</td></tr></table><script>var a = 222222;</script></body>";
        assert_eq!(visible(page), "Your code:\n123 456\n7 8\n<9");
        for p in ["<", "<style>x", "a<b", "<!--", "<p", "&", "<td"] {
            visible(p);
        }
    }
}
