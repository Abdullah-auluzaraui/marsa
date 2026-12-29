//! Linking a mailbox. It stands beside the browser, where the work is, so nobody has to go back to the settings for it.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::mail::provider;

const W: f32 = 400.0;
const PAD: f32 = 20.0;
const HEAD: f32 = 24.0;
const FIELD: f32 = 38.0;
const GAP: f32 = 14.0;

/// What the pill says: what comes next, for which mailbox, and what can be pressed.
pub fn told(l: &Linking) -> (&'static str, Option<(&'static str, Act)>) {
    let twice = provider(&l.address).is_some_and(|p| p.twice.is_some());
    match l.step {
        Step::Key => (tr("Name it Marsa, then copy the password"), twice.then(|| (tr("Not available?"), Act::MailPage(Step::Twice)))),
        Step::Twice => (tr("Turn on 2-step verification"), Some((tr("It is on"), Act::MailPage(Step::Key)))),
        Step::Trying => (tr("Connecting…"), None),
        Step::On => (tr("Connected"), Some((tr("Add another"), Act::Open(What::Mail)))),
        Step::Refused => (tr("The password is not accepted"), Some((tr("Try again"), Act::MailPage(Step::Key)))),
    }
}
/// The mailbox being linked, while there is still something to do for it.
fn open(st: &State) -> Option<&Linking> {
    st.linking.as_ref().filter(|l| l.step != Step::On)
}
/// What to do now, in full. Before there is a mailbox: what linking one means.
pub fn how(l: Option<&Linking>) -> String {
    let Some(l) = l else { return format!("{} {}", tr("The page where you make an app password opens in your browser."), tr(WHOLE)) };
    let owner = provider(&l.address).map_or("", |p| p.owner);
    match l.step {
        Step::Key => {
            let make = match owner {
                "Apple" => tr("On the page, open “Sign-In and Security”, then “App-Specific Passwords”, and make one called Marsa."),
                "Yahoo" => tr("On the page, choose “Create app password” and call it Marsa. If that is not there, Yahoo does not offer it for your account."),
                _ => tr("On the page, type Marsa as the name and create the password."),
            };
            format!("{make} {}", tr("Copy it, sixteen letters, and Marsa takes it from the clipboard by itself."))
        }
        Step::Twice => {
            tr("{} gives out app passwords only when 2-step verification is on. A code on your phone when you sign in does not always mean that it is: see what the page says.").replace("{}", owner)
        }
        Step::Refused => tr("Make a new one, and see that the page is open for this account.").into(),
        Step::Trying | Step::On => told(l).0.into(),
    }
}
const WHOLE: &str =
    "This password opens your whole mailbox, and may open more of your account. Marsa keeps it only on this PC and looks for nothing but codes. You can delete it in your account at any time.";

/// The words of the panel, and whether they are about a mistake.
fn words(st: &State, l: Option<&Linking>) -> (String, bool) {
    let typed = field(l).map(|f| st.draft(f.0).trim());
    match &st.amiss {
        Some((text, why)) if typed == Some(text.trim()) => (why.clone(), true),
        _ => (how(l), false),
    }
}
fn field(l: Option<&Linking>) -> Option<(Field, &'static str)> {
    match l.map(|l| l.step) {
        None => Some((Field::Mail, tr("Gmail, iCloud or Yahoo"))),
        Some(Step::Key) => Some((Field::MailKey, tr("Or paste it here"))),
        _ => None,
    }
}
pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    let l = open(st);
    let (words, _) = words(st, l);
    let mut h = PAD * 2.0 + HEAD + GAP + sh.measure(&words, 13.0, 400, Some(W - PAD * 2.0)).1.ceil() + 2.0;
    if field(l).is_some() {
        h += GAP + FIELD;
    }
    if l.is_some_and(|l| l.step != Step::Trying) {
        h += GAP + 36.0;
    }
    (W, h)
}
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let l = open(st);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    ui.icon_button(head.cut_right(24.0).center(24.0, 24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 15.0, c.accent);
    head.cut_left(8.0);
    head.cut_right(8.0);
    ui.text(l.map_or(tr("Codes from your mail"), |l| &l.address), head, 14.0, 600, c.text);
    if let Some((f, hint)) = field(l).filter(|f| f.0 == Field::Mail) {
        a.cut_top(GAP);
        ui.field(a.cut_top(FIELD), f, hint, None, 13.0);
    }
    a.cut_top(GAP);
    let (words, wrong) = words(st, l);
    let h = ui.para(&words, a, 13.0, if wrong { c.bad } else { c.dim });
    a.cut_top(h.ceil() + 2.0);
    let Some(l) = l else { return };
    if let Some((f, hint)) = field(Some(l)) {
        a.cut_top(GAP);
        ui.field(a.cut_top(FIELD), f, hint, None, 13.0);
    }
    if l.step == Step::Trying {
        return;
    }
    a.cut_top(GAP);
    let mut foot = a.cut_top(36.0);
    let mut buttons = vec![];
    if l.step == Step::Key {
        buttons.push((tr("Open the page again"), Kind::Primary, Act::MailPage(Step::Key)));
    }
    if let (_, Some((label, act))) = told(l) {
        buttons.push((label, if buttons.is_empty() { Kind::Primary } else { Kind::Normal }, act));
    }
    buttons.push((tr("Cancel"), Kind::Quiet, Act::MailLink(None)));
    for (label, kind, act) in buttons {
        let w = ui.p.measure(label, 13.0, 600).ceil() + 28.0;
        ui.button(foot.cut_left(w), None, label, kind, act);
        foot.cut_left(6.0);
    }
}
