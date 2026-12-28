//! Finds one-time codes in notification text. Runs on this PC only.

const HINTS: &[&str] = &[
    "code",
    "otp",
    "one-time",
    "one time",
    "passcode",
    "verification",
    "verify",
    "login",
    "log in",
    "sign in",
    "sign-in",
    "2fa",
    "kod",
    "kodu",
    "kodem",
    "hasło jednorazowe",
    "weryfik",
    "logowani",
    "autoryz",
    "uwierzyteln",
    "código",
    "codigo",
    "codice",
    "bestätigung",
    "bestatigung",
    "رمز",
    "كود",
    "المرور المؤقت",
    "مرور مؤقت",
    "السري المؤقت",
];
/// A number after one of these is something else. Only the bare word: "حسابك 604418" is the code for "your account".
const BEFORE: &[&str] = &[
    "sar",
    "sr",
    "usd",
    "eur",
    "gbp",
    "aed",
    "kwd",
    "qar",
    "bhd",
    "omr",
    "egp",
    "pln",
    "ref",
    "reference",
    "order",
    "invoice",
    "ticket",
    "account",
    "acct",
    "card",
    "transaction",
    "flight",
    "call",
    "ending",
    "line",
    "room",
    "amount",
    "ريال",
    "ريالا",
    "دولار",
    "مبلغ",
    "بمبلغ",
    "سعر",
    "بسعر",
    "عملية",
    "طلب",
    "مرجع",
    "حساب",
    "فاتورة",
    "بطاقة",
    "تذكرة",
    "رحلة",
    "شحنة",
    "هاتف",
    "جوال",
    "اتصل",
    "خصم",
    "منتهية",
    "رقم",
];
const MONEY: &[&str] = &["sar", "sr", "usd", "eur", "gbp", "aed", "kwd", "qar", "bhd", "omr", "egp", "pln", "zł", "ر", "ريال", "ريالا", "دولار", "درهم", "دينار", "جنيه"];
/// "Promo code", "كود الخصم": codes nobody logs in with.
const OTHER: &[&str] = &[
    "promo",
    "discount",
    "coupon",
    "voucher",
    "referral",
    "gift",
    "zip",
    "postal",
    "area",
    "country",
    "error",
    "status",
    "source",
    "qr",
    "booking",
    "tracking",
    "order",
    "product",
    "خصم",
    "بريدي",
    "منتج",
    "شحنة",
    "حجز",
    "دعوة",
    "خطأ",
    "طلب",
];

fn bare(word: &str) -> &str {
    word.strip_prefix("ال").unwrap_or(word)
}
fn listed(list: &[&str], word: &str) -> bool {
    list.contains(&bare(word))
}
/// Arabic words also count with their endings.
fn begins(list: &[&str], word: &str) -> bool {
    listed(list, word) || list.iter().any(|l| !l.is_ascii() && bare(word).starts_with(l))
}

/// Where the words are, and the words in small letters.
fn words(c: &[char]) -> Vec<(usize, usize, String)> {
    let mut v = vec![];
    let mut i = 0;
    while i < c.len() {
        let s = i;
        while i < c.len() && c[i].is_alphanumeric() {
            i += 1;
        }
        if i > s {
            v.push((s, i, c[s..i].iter().collect::<String>().to_lowercase()));
        }
        i += 1;
    }
    v
}

/// Takes out the codes that are not for logging in, together with what follows them.
fn without_others(c: &mut [char]) {
    let w = words(c);
    for i in 1..w.len() {
        let code = |s: &str| s == "code" || s == "codes";
        let arabic = |s: &str| s.starts_with("كود") || s.starts_with("رمز");
        if !(code(&w[i].2) && listed(OTHER, &w[i - 1].2) || arabic(&w[i - 1].2) && begins(OTHER, &w[i].2)) {
            continue;
        }
        let is = w.get(i + 1).is_some_and(|n| ["is", "هو"].contains(&n.2.as_str())) as usize;
        let end = w.get(i + 1 + is).filter(|n| n.0 <= w[i + is].1 + 3).map_or(w[i].1, |n| n.1);
        c[w[i - 1].0..end].fill('_');
    }
}

fn plausible(tok: &str) -> bool {
    let n = tok.chars().count();
    let digits = tok.chars().filter(|c| c.is_ascii_digit()).count();
    if digits == n {
        return (4..=8).contains(&n) && !(n == 4 && (tok.starts_with("19") || tok.starts_with("20")));
    }
    // Mixed codes: 5-8 characters, upper case only, at least one digit.
    (5..=8).contains(&n) && digits >= 1 && tok.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

pub fn find(text: &str) -> Option<String> {
    let mut bytes: Vec<char> = crate::i18n::plain(text).chars().collect();
    without_others(&mut bytes);
    let low = bytes.iter().collect::<String>().to_lowercase();
    if !HINTS.iter().any(|h| low.contains(h)) {
        return None;
    }
    let hint_at = HINTS.iter().filter_map(|h| low.find(h)).min().map_or(0, |b| low[..b].chars().count());
    let words = words(&bytes);
    let mut toks: Vec<(usize, String, bool)> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphanumeric() {
            let s = i;
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let money = s > 0 && matches!(bytes[s - 1], '$' | '€' | '£' | '#' | '.' | ',' | ':' | '/' | '+' | '@' | '*')
                || i < bytes.len() && matches!(bytes[i], ':' | '/' | '%' | '@' | '*')
                || i + 1 < bytes.len() && matches!(bytes[i], '.' | ',') && bytes[i + 1].is_ascii_digit();
            let bad = money && !(s > 0 && bytes[s - 1] == ':' && (s < 2 || !bytes[s - 2].is_ascii_digit()));
            let tok: String = bytes[s..i].iter().collect();
            let before = words.iter().rev().find(|w| w.1 <= s && s - w.1 <= 4);
            let after = words.iter().find(|w| w.0 >= i && w.0 - i <= 1);
            let named = before.is_some_and(|w| listed(BEFORE, &w.2)) || after.is_some_and(|w| bytes[i] == ' ' && listed(MONEY, &w.2));
            // Five letters and digits are a code only right after the word for it.
            let short = tok.len() == 5 && !tok.bytes().all(|b| b.is_ascii_digit()) && !before.is_some_and(|w| ["is", "code", "otp", "هو", "رمز", "كود"].contains(&w.2.as_str()));
            toks.push((s, tok, bad || named || short));
        } else {
            i += 1;
        }
    }
    // "482 913" and "482-913" are one code.
    let mut cands: Vec<(usize, String)> = Vec::new();
    // Phone and card numbers come in groups.
    let part = |s: usize, e: usize| {
        let group = |sep: char, n: usize| sep == '-' && n > 0 || sep == ' ' && n >= 3;
        let run = |it: &mut dyn Iterator<Item = &char>| it.take_while(|c| c.is_ascii_digit()).count();
        s > 0 && group(bytes[s - 1], run(&mut bytes[..s - 1].iter().rev())) || e < bytes.len() && group(bytes[e], run(&mut bytes[e + 1..].iter()))
    };
    for w in toks.windows(2) {
        let d3 = |t: &str| t.len() == 3 && t.bytes().all(|c| c.is_ascii_digit());
        if d3(&w[0].1) && d3(&w[1].1) && w[1].0 == w[0].0 + 4 && !w[0].2 && !w[1].2 && !part(w[0].0, w[1].0 + 3) {
            cands.push((w[0].0, format!("{}{}", w[0].1, w[1].1)));
        }
    }
    cands.extend(toks.iter().filter(|t| !t.2 && plausible(&t.1) && !part(t.0, t.0 + t.1.len())).map(|t| (t.0, t.1.clone())));
    cands.into_iter().min_by_key(|(at, c)| (c.len() != 6, (*at as i64 - hint_at as i64).abs())).map(|c| c.1)
}

/// A letter that has none of these is not about getting in anywhere.
const ENTRY: &[&str] = &[
    "verif",
    "sign in",
    "sign-in",
    "signin",
    "signing",
    "sign up",
    "log in",
    "log-in",
    "login",
    "logging",
    "two-factor",
    "2-step",
    "two-step",
    "one-time",
    "one time",
    "onetime",
    "otp",
    "passcode",
    "password",
    "security code",
    "authenti",
    "confirm",
    "weryfik",
    "logowa",
    "iniciar",
    "bestätig",
    "anmeld",
    "connexion",
    "vérif",
    "تحقق",
    "دخول",
    "مؤقت",
    "تأكيد",
    "تاكيد",
    "توثيق",
    "تفعيل",
    "السري",
    "not share",
    "code expires",
    "code will expire",
    "لا تشارك",
];
/// Whoever writes these is selling something.
const SALE: &[&str] = &["% off", "discount", "coupon", "voucher", "promo", "off your", "خصم", "كوبون", "قسيمة", "rabat", "descuento"];
/// The word for a code. Several of them ("codes") are something else.
const CODE: &[&str] = &["code", "passcode", "otp", "pin", "kod", "kodu", "kodem", "código", "codigo", "codice"];
/// "Pickup code", "code review": codes of another kind, told by the word before or after.
const OTHER_BEFORE: &[&str] = &["pickup", "delivery", "parcel", "locker", "collection", "source", "dress", "bar", "error", "claude", "vs", "studio", "الاستلام", "التسليم"];
const OTHER_AFTER: &[&str] = &["review", "coverage", "quality", "snippet", "scanning", "owner", "base", "editor", "changes", "of", "الاستلام", "التسليم"];
/// What stands between the word for a code and the code itself, right beside it.
const LINK: &[&str] = &["is", "are", "use", "enter", "to", "es", "é", "è", "ist", "est", "هو", "بك", "استخدم", "ادخل", "أدخل"];

/// The code in a letter. A letter is long and full of other numbers, so here one has to stand where codes stand:
/// right beside the word for it, or on a line of its own just below. In doubt there is none.
pub fn in_letter(subject: &str, text: &str) -> Option<String> {
    let all = crate::i18n::plain(&format!("{subject}\n{text}"));
    let low = all.to_lowercase();
    if !ENTRY.iter().any(|w| low.contains(w)) || SALE.iter().any(|w| low.contains(w)) {
        return None;
    }
    let lines: Vec<&str> = all.lines().map(|l| l.trim_matches(|c: char| c.is_whitespace() || "*_|>#`".contains(c))).filter(|l| !l.is_empty()).collect();
    let mut asks = vec![];
    for (i, l) in lines.iter().enumerate() {
        let mut any = false;
        for s in sentences(l).filter(|s| names_a_code(s)) {
            if let Some(c) = beside(s) {
                return Some(c);
            }
            any = true;
        }
        if any {
            asks.push(i);
        }
    }
    // The longer it is, the farther down it may be: short ones are postcodes and years too.
    let below = |i: usize| lines[i + 1..].iter().take(6).enumerate().find_map(|(n, l)| alone(l).filter(|c| n < 3 || c.len() >= 6));
    // "482913", and only then "This code expires in 5 minutes".
    let above = |i: &usize| lines[..*i].last().and_then(|l| alone(l)).filter(|c| c.len() >= 6);
    asks.iter().copied().find_map(below).or_else(|| asks.iter().find_map(above))
}
fn sentences(line: &str) -> impl Iterator<Item = &str> {
    line.split_inclusive(['.', '!', '?', '؟']).scan((line, 0, 0), |(all, from, to), s| {
        *to += s.len();
        // A dot inside of a word or a number ends nothing.
        if all[*to..].starts_with(|c: char| !c.is_whitespace()) {
            return Some("");
        }
        let s = &all[*from..*to];
        *from = *to;
        Some(s)
    })
}
fn is_code(w: &str) -> bool {
    CODE.contains(&w) || bare(w).starts_with("رمز") || bare(w).starts_with("كود")
}
fn names_a_code(s: &str) -> bool {
    let mut c: Vec<char> = s.chars().collect();
    without_others(&mut c);
    let w = words(&c);
    let at = |i: usize| w.get(i).map_or("", |w| w.2.as_str());
    (0..w.len()).any(|i| {
        let before = if i > 0 { at(i - 1) } else { "" };
        is_code(at(i)) && !OTHER_BEFORE.contains(&before) && !OTHER_AFTER.contains(&at(i + 1)) || at(i) == "password" && ["time", "temporary"].contains(&before)
    })
}
/// "Your code is 482913", "482913 is your code".
fn beside(s: &str) -> Option<String> {
    let c = find(s).or_else(|| {
        // The other one only knows the words for it that notifications use.
        find(&format!("otp {s}")).filter(|_| words(&s.chars().collect::<Vec<_>>()).iter().any(|w| is_code(&w.2) || w.2 == "password"))
    })?;
    let chars: Vec<char> = s.chars().collect();
    let w = words(&chars);
    let low = c.to_lowercase();
    let i = w.iter().position(|w| w.2 == low || w.2.len() == 3 && low.len() == 6 && low.starts_with(&w.2))?;
    let last = if w[i].2 == low { i } else { i + 1 };
    let after = w.get(last + 1).is_some_and(|n| ["is", "هو", "to", "jest", "es", "as"].contains(&n.2.as_str()) && w[last + 1..].iter().take(8).any(|w| is_code(&w.2)));
    let before = i > 0 && {
        let gap: String = chars[w[i - 1].1..w[i].0].iter().collect();
        let p = w[i - 1].2.as_str();
        let named = is_code(p) || LINK.contains(&p) || p == "password" || ["تحقق", "دخول", "مؤقت", "تأكيد", "تفعيل"].iter().any(|a| bare(p).starts_with(a));
        // "Code: 1234", but not "Code for order: 1234".
        let told = gap.contains([':', '=']) && w[..i].iter().rev().take(6).any(|w| is_code(&w.2) || w.2 == "otp" || w.2 == "password") && !w[..i].iter().any(|w| listed(BEFORE, &w.2));
        named && w[..i].iter().any(|w| is_code(&w.2) || w.2 == "password") || told || w[..i].iter().all(|w| ["use", "enter", "استخدم", "أدخل", "ادخل"].contains(&w.2.as_str()))
    };
    (after || before).then_some(c)
}
/// A line that is a code and nothing else: `482913`, `482 913`, `4 8 2 9 1 3`, `XK7-P2M`.
fn alone(line: &str) -> Option<String> {
    if line.len() > 20 || !line.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || " -–".contains(c)) {
        return None;
    }
    let parts: Vec<&str> = line.split([' ', '-', '–']).filter(|p| !p.is_empty()).collect();
    let whole = parts.concat();
    let same = parts.iter().all(|p| p.len() == parts[0].len());
    let digits = whole.bytes().all(|b| b.is_ascii_digit());
    if !plausible(&whole) || parts.len() > 1 && (!same || parts.len() > 2 && parts[0].len() > 1) {
        return None;
    }
    // A dash between letters is typed too; between digits it only helps to read.
    Some(if digits || parts.len() != 2 || line.contains(' ') { whole } else { parts.join("-") })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds() {
        assert_eq!(find("Your login code is 482913").as_deref(), Some("482913"));
        assert_eq!(find("482 913 to Twój kod weryfikacyjny").as_deref(), Some("482913"));
        assert_eq!(find("Verification code: 7KQ2XM").as_deref(), Some("7KQ2XM"));
        assert_eq!(find("Kod: 0042. Ważny 10 minut").as_deref(), Some("0042"));
        assert_eq!(find("G-123456 is your Google verification code").as_deref(), Some("123456"));
    }
    #[test]
    fn finds_in_messages_from_banks() {
        for (t, code) in [
            ("Your verification code is 482913. It expires in 10 minutes.", "482913"),
            ("482913 is your Instagram code", "482913"),
            ("WhatsApp code: 123-456\nDon't share it", "123456"),
            ("Your Steam code is A7K2Q", "A7K2Q"),
            ("رمز التحقق: 4821 لعملية شراء بمبلغ 350.00 ر.س من بطاقة 1234*", "4821"),
            ("رمز التحقق هو ٥٨٣٩٢١ ولا تشاركه مع أحد", "583921"),
            ("OTP 7391 for SAR 2500 at 15:30 on 2026-12-25", "7391"),
            ("شراء بمبلغ 1500 ريال، كود التفعيل 604418", "604418"),
            ("Use code 918273. SAR 50 will be charged. Call 920012345", "918273"),
            ("Bank\nرمز:4417\nمبلغ:SAR 129.00\nبطاقة:*8812", "4417"),
            ("OTP Code:5582 For:Online Purchase Card:1234;Visa Amount:SAR 249", "5582"),
            ("كلمة المرور المؤقتة 55120 لتسجيل الدخول 25/12/2026", "55120"),
            ("رمز تفعيل حسابك 604418", "604418"),
            ("كود التحقق لطلبك رقم 88213 هو 7391", "7391"),
        ] {
            assert_eq!(find(t).as_deref(), Some(code), "{t}");
        }
    }
    #[test]
    fn finds_in_letters() {
        const FOOT: &str = "\n\nAcme, Inc. 88 Colin P Kelly Jr Street, San Francisco, CA 94107";
        for (subject, text, code) in [
            ("", "A sign in attempt requires further verification.\n\nDevice: Firefox on Windows\nVerification code: 731046\n\nIf it was not you, visit https://example.com/log.", "731046"),
            (
                "",
                "Here is the Steam Guard code you need to login to account demo:\n\nR7K4P\n\nThis was a login attempt from 203.0.113.7 (SA).\nValve Corporation PO Box 1688 Bellevue, WA 98009",
                "R7K4P",
            ),
            ("", "Security code\nPlease use the following security code for the account de**1@example.com.\nSecurity code: 482913", "482913"),
            ("", "Confirm your email address\nYour confirmation code is below\n\nXK7-P2M", "XK7-P2M"),
            ("Your Stripe verification code", "Hi, here is your code:\n\n604 118\n\nIt expires in 10 minutes.", "604118"),
            ("", "Your two-factor sign in code:\n0 7 1 5 5 8\nIf you did not request this, reset your password.", "071558"),
            ("", "To verify your address, please use the following One Time Password (OTP):\n\n**338209**\n\nDo not share this OTP.", "338209"),
            ("", "Your Apple Account Code is: 559201. Do not share it with anyone.", "559201"),
            ("220417 is your verification code", "Hello", "220417"),
            ("", "Hi Demo,\n482-913\nThis code expires in 5 minutes.", "482913"),
            ("", "عزيزي العميل\nرمز التحقق الخاص بك هو:\n\n٥٨٣٩٢١\n\nصالح لمدة 5 دقائق. للاستفسار 920001234\nالرياض 11564", "583921"),
            ("", "عميلنا العزيز، الرمز المؤقت لتسجيل الدخول: 7714 ولا تشاركه مع أحد", "7714"),
        ] {
            assert_eq!(in_letter(subject, &format!("{text}{FOOT}")).as_deref(), Some(code), "{subject}\n{text}");
        }
    }
    #[test]
    fn leaves_other_letters_alone() {
        for text in [
            "10 tips to write better code\nVerify your setup today. Read issue 48213.\nUnsubscribe. Acme Inc, 548 Market St, San Francisco, CA 94104",
            "New sign-in to your account\nWe noticed a new login, 27 December 2026.\nGoogle LLC, 1600 Amphitheatre Parkway, Mountain View, CA 94043",
            "Order confirmation\nThanks! Order number 7741982. Track with code on our site. Total 249.00 SAR\nRiyadh 12345",
            "Use code SAVE20 today\nUp to 50% off. Log in to shop. PO Box 98101 Seattle",
            "[demo/app] Run failed\nVerify code coverage: job 48213377\nView workflow run",
            "Verify your email address by clicking the link below. It expires in 24 hours. Acme, 548 Market St, San Francisco, CA 94104",
            "Your login code\nLogin with this temporary login code:\n\nmaple-otter-river-stone\n\nNotion Labs, 2300 Harrison St, San Francisco, CA 94110",
            "Why one-time passwords are dying\nRead our 2026 report\n94107\nUnsubscribe",
            "Your security code settings were changed\nTime: 14:20, case 88120934",
            "Your card ending 4821 was charged. Never share your security code with anyone. Call 920001234",
            "Your parcel arrives today. Confirm it. Pickup code: 5521. Locker 12, King Fahd Rd 11564",
            "رمز استلام الشحنة: 5521. سجل الدخول لمتابعة طلبك 7741982",
            "",
        ] {
            assert_eq!(in_letter("", text), None, "{text}");
        }
    }
    #[test]
    fn ignores() {
        for t in [
            "Ahmed: check line 4821 in the code",
            "Code: 1234 5678",
            "Amount 2500 SAR paid at 15:30 on 25/12/2026",
            "تم خصم 1250 ريال من حساب 4455",
            "Call me on 0501234567 about the code",
            "+966 50 123 4567 أرسل لك رمز",
            "Use promo code SAVE2024 for 20% off",
            "كود الخصم 5050 على كل الطلبات",
            "Your order code 88213 has shipped",
            "Code review meeting, December 2026",
            "The code for ticket 48213 is merged",
            "كود جديد بسعر 1999 ريال",
            "كود خصمك 5050 على كل الطلبات",
            "رمز الطلب: 88213",
            "Meeting room 4821",
            "The verification will be on 2026-12-25 at 10:30",
            "Meeting at 14:30 in room 204512",
            "Your code review is ready, 2026",
            "Kod rabatowy na zakupy za 199,99 zł",
            "Login from 192.168.1.10",
            "Order #123456 login to view",
        ] {
            assert_eq!(find(t), None, "{t}");
        }
    }
}
