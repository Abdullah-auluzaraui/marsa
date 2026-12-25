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
