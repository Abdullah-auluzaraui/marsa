//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use smooth_compose::painter::reads_rtl;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::i18n::rtl;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const LARGER: char = '\u{E740}';
    pub const SMALLER: char = '\u{E73F}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const MIC_OFF: char = '\u{EC54}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{E968}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const MOUSE: char = '\u{E962}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const GAMEPAD: char = '\u{E7FC}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const SHUFFLE: char = '\u{E8B1}';
    pub const REPEAT: char = '\u{E8EE}';
    pub const REPEAT_ONE: char = '\u{E8ED}';
    pub const MUSIC: char = '\u{E8D6}';
    pub const WORDS: char = '\u{E90A}';
    pub const MORE: char = '\u{E712}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const HIDE: char = '\u{ED1A}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const FOCUS: char = '\u{F272}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const EDIT: char = '\u{E70F}';
    pub const KEY: char = '\u{E8D7}';
    pub const STOP: char = '\u{E71A}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    Field,
    /// Only to be read, by a screen reader too: neither the pointer nor the keyboard stops at it.
    Text,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Where the bubble goes when it takes the place of a name; `None`: next to the spot.
    pub over: Option<Rect>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// Grows when the pointer comes near.
    pub magnify: bool,
}
impl Sprite {
    /// It may change its size, and does so on the way to its new place.
    pub fn travels(&self) -> bool {
        !self.magnify && !matches!(self.draw, Drawn::Dot(_) | Drawn::Mark)
    }
}
#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// The mark of Start.
    Mark,
    /// The cover of a song. Without one it is the icon of the app that plays it.
    Cover {
        pic: Option<Rc<Bitmap>>,
        icon: Option<Rc<Bitmap>>,
        name: String,
        /// Paused while another one plays: it lies in the shade.
        behind: bool,
        /// How round its corners are, as a part of its width: the same shape at every size on its way.
        round: f32,
    },
    /// What a click on the cover does.
    Hint(char),
    /// The key that plays and pauses, its ink and its disc.
    Key(bool, Color, Color),
    /// A key that silences something, and whether it is silent.
    Mute(char, bool),
    /// Someone without a picture: their letter, or how many they are.
    Face(String),
    /// Around whoever is heard.
    Halo(Color),
    /// How much of a timer is left, and what it is for.
    Ring(f32, char),
    /// Words that come and go by themselves: size, weight and colour.
    Words(String, f32, u16, Color),
    /// A line of a song: its size and how wide it is at that size, its colour, and its place among the others. It is broken in the same places however large it is shown, so it can grow as one piece.
    Verse(String, f32, f32, Color, Row),
}
/// Where a line stands in its song.
#[derive(Clone, Copy)]
pub struct Row {
    pub n: usize,
    /// How many lines after the one in the middle it comes.
    pub after: usize,
    /// Between which heights the lines can be seen.
    pub within: (f32, f32),
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Mark, Drawn::Mark) => true,
            (Drawn::Cover { pic, icon, name, behind, round }, Drawn::Cover { pic: p, icon: i, name: n, behind: b, round: r }) => {
                let same = |a: &Option<Rc<Bitmap>>, b: &Option<Rc<Bitmap>>| a.as_ref().map(Rc::as_ptr) == b.as_ref().map(Rc::as_ptr);
                same(pic, p) && same(icon, i) && name == n && behind == b && round == r
            }
            (Drawn::Hint(a), Drawn::Hint(b)) => a == b,
            (Drawn::Key(a, i, d), Drawn::Key(b, j, e)) => a == b && i == j && d == e,
            (Drawn::Mute(a, x), Drawn::Mute(b, y)) => a == b && x == y,
            (Drawn::Halo(a), Drawn::Halo(b)) => a == b,
            (Drawn::Face(a), Drawn::Face(b)) => a == b,
            (Drawn::Ring(a, g), Drawn::Ring(b, h)) => a == b && g == h,
            // Where it stands among the others is not to be seen on it.
            (Drawn::Verse(a, s, w, x, ..), Drawn::Verse(b, t, v, y, ..)) => a == b && s == t && w == v && x == y,
            (Drawn::Words(a, s, w, x), Drawn::Words(b, t, v, y)) => a == b && s == t && w == v && x == y,
            _ => false,
        }
    }
}

/// Shapes that glide to their new place and turn into their new colour, and what is written on them.
#[derive(Clone)]
pub struct Glider {
    /// Tells it from the others of the page, also after a change.
    pub key: String,
    /// Nothing of it reaches beyond this.
    pub r: Rect,
    pub chips: Vec<(Rect, f32, Color)>,
    pub front: Vec<Ink>,
    /// The front is seen only where the first shape is: ink for its ground, over what is painted in the usual one.
    pub inlay: bool,
}
#[derive(Clone, PartialEq)]
pub enum Ink {
    /// Text in the middle of its place.
    Text(String, Rect, f32, u16, Color),
    Icon(char, Rect, f32, Color),
    Dot(Rect, Color),
}
impl Ink {
    pub fn offset(&self, x: f32, y: f32) -> Ink {
        let mut i = self.clone();
        let (Ink::Text(_, r, ..) | Ink::Icon(_, r, ..) | Ink::Dot(r, _)) = &mut i;
        *r = r.offset(x, y);
        i
    }
}
/// What is written on a slide.
pub fn draw_front(p: &Painter, front: &[Ink]) {
    for i in front {
        match i {
            Ink::Text(t, r, size, weight, col) => p.text(t, *r, Ui::style(*size, *weight, *col, Align::Center)),
            Ink::Icon(gl, r, size, col) => p.icon(*gl, *r, *size, *col),
            Ink::Dot(r, col) => p.fill(*r, r.h / 2.0, *col),
        }
    }
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    /// A part below the rest, and what it shows: when that changes, only this part cross-fades.
    pub under: Option<(Rect, String)>,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    /// The same for a second choice in one scrolled part.
    pub ring_too: Option<(Rect, f32)>,
    pub sprites: Vec<Sprite>,
    pub slides: Vec<Glider>,
    pub wave: Option<(Rect, Color)>,
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
    /// Colours of its own, for what lights up on it.
    pub pal: Option<Palette>,
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    /// There are fewer of them than usual, because of the panel that is open.
    pub squeezed: bool,
    /// Which of the two pills is only a circle, to make room for the other.
    pub folded: Option<smooth_core::config::Island>,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        p.mirror(rtl());
        Ui { p, st, c: st.pal, out: Out::default(), ctx }
    }
    /// What was declared, at the places where it really is.
    pub fn finish(self) -> Out {
        let (p, mut o) = (self.p, self.out);
        o.spots.iter_mut().for_each(|s| (s.r, s.over) = (p.flip(s.r), s.over.map(|r| p.flip(r))));
        o.sprites.iter_mut().for_each(|s| s.r = p.flip(s.r));
        for i in 0..o.slides.len() {
            let same = o.slides[..i].iter().filter(|s| s.key.split('#').next() == Some(&o.slides[i].key)).count();
            let s = &mut o.slides[i];
            if same > 0 {
                s.key += &format!("#{same}");
            }
            s.r = p.flip(s.r);
            s.chips.iter_mut().for_each(|c| c.0 = p.flip(c.0));
            for i in &mut s.front {
                let (Ink::Text(_, r, ..) | Ink::Icon(_, r, ..) | Ink::Dot(r, _)) = i;
                *r = p.flip(*r);
            }
        }
        o.thumbs.iter_mut().for_each(|t| t.1 = p.flip(t.1));
        o.edits.iter_mut().for_each(|e| e.1 = p.flip(e.1));
        o.body = o.body.map(|(r, h)| (p.flip(r), h));
        o.under = o.under.map(|(r, k)| (p.flip(r), k));
        for ring in [&mut o.ring, &mut o.ring_too].into_iter().flatten() {
            ring.0 = p.flip(ring.0);
        }
        o.wave = o.wave.map(|(r, c)| (p.flip(r), c));
        o.marquee = o.marquee.map(|(r, t, s)| (p.flip(r), t, s));
        o.caret = o.caret.map(|r| p.flip(r));
        p.mirror(false);
        o
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    pub fn card(&self, r: Rect) {
        self.p.fill(r, 16.0, self.c.card);
    }
    /// Whatever shows a choice or a state is declared here instead of being painted, so that it moves.
    pub fn slide(&mut self, key: &str, r: Rect, chips: Vec<(Rect, f32, Color)>, front: Vec<Ink>) -> &mut Glider {
        // Numbers count things, and a `#` counts the slides of one name.
        let key = key.chars().filter(|c| !c.is_numeric() && *c != '#').collect();
        self.out.slides.push(Glider { key, r, chips, front, inlay: false });
        self.out.slides.last_mut().unwrap()
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            value: 0.0,
            tip: None,
            over: None,
            drag: None,
            take: None,
            pic: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        self.spot(r, label, r.h / 2.0, act)
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
        };
        let q = (r.h / 2.0).min(14.0);
        self.p.fill(r, q, bg);
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, 13.0, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    pub fn toggle(&mut self, r: Rect, on: bool, label: &str, act: Act) -> &mut Spot {
        let t = rect(r.right() - 42.0, r.cy() - 12.0, 42.0, 24.0);
        let x = if on { t.right() - 12.0 } else { t.x + 12.0 };
        let (back, knob) = if on { (self.c.accent, self.c.on_accent) } else { (self.c.track, self.c.dim) };
        self.slide(label, t, vec![(t, 12.0, back), (rect(x - 8.5, t.cy() - 8.5, 17.0, 17.0), 8.5, knob)], vec![]);
        let s = self.spot(r, label, 12.0, act);
        s.role = Role::Toggle(on);
        s
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        let q = r.h / 2.0;
        self.p.fill(r, q, self.c.track);
        let fill = rect(r.x, r.y, (r.h + (r.w - r.h) * v).max(r.h), r.h);
        self.p.fill(fill, q, self.c.accent);
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.on_accent);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    /// A thin one with a knob, for a row that has its name above. Filled `from` there to the knob.
    pub fn thin_slider(&mut self, r: Rect, from: f32, value: f32, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
        self.p.fill(b, 3.0, self.c.track);
        let at = |v: f32| b.x + 6.0 + (b.w - 12.0) * v;
        let (x0, x1) = (if from == 0.0 { b.x } else { at(from.min(v)) }, at(from.max(v)));
        self.p.fill(rect(x0, b.y, (x1 - x0).max(6.0), 6.0), 3.0, self.c.accent);
        self.p.circle(at(v), b.cy(), 7.0, self.c.accent.mix(self.c.text, 0.35));
        let s = self.spot(r, label, 0.0, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        self.p.fill(r, 12.0, self.c.well);
        let cells = r.inset(3.0, 3.0).columns(items.len(), 3.0);
        let (mut chips, mut front) = (vec![], vec![]);
        for ((label, on, act), cell) in items.iter().zip(cells) {
            if *on {
                chips.push((cell, 9.5, self.c.raised));
            }
            let (weight, ink) = if *on { (600, self.c.text) } else { (400, self.c.dim) };
            front.push(Ink::Text(label.clone(), cell.inset(4.0, 0.0), 12.5, weight, ink));
            let s = self.spot(cell, label, 9.5, act.clone());
            s.role = Role::Radio(*on);
        }
        self.slide(&items.iter().map(|i| i.0.as_str()).collect::<String>(), r, chips, front);
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        let on = self.st.field == Some(f);
        self.p.fill(r, (r.h / 2.0).min(14.0), if on { self.c.raised } else { self.c.well });
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, 14.0, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection and caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = f.secret();
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(t.text.clone());
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        // Measured from the side where the field begins.
        let (way, wide) = (reads_rtl(&shown, self.p.mirrored()), self.p.shared().typed_width(&shown, size, 400));
        let x = |at: usize| {
            let x = self.p.shared().caret_x(&shown, size, 400, way, at);
            if self.p.mirrored() {
                wide - x
            } else {
                x
            }
        };
        let caret = x(t.caret);
        let marked = t.selection();
        let marked = (marked.0 != marked.1).then(|| (x(marked.0), x(marked.1))).map(|(a, b)| (a.min(b), a.max(b)));
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        if let Some((l, r)) = marked.filter(|_| on) {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            // A little wider than it needs, or rounding could cut it short.
            self.p.text(&shown, rect(a.x - shift, a.y, wide + 0.5, a.h), Self::style(size, 400, self.c.text, Align::Start));
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) | IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &smooth_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.dim);
    }
}

/// How round the corners of a small cover are, as a part of its width.
pub const COVER_ROUND: f32 = 0.18;

pub fn initial(name: &str) -> String {
    name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().collect()
}
pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    p.fill(r, r.h * 0.26, c.track);
    p.text(&initial(name), r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        Drawn::Cover { pic, icon, name, behind, round } => {
            let q = r.w * round;
            match (pic, icon) {
                (Some(b), _) => p.image(b, r, q, 1.0),
                (None, i) => {
                    // Nothing may shine through from the one behind.
                    p.fill(r, q, c.solid.mix(c.text, 0.14).alpha(1.0));
                    match i {
                        Some(b) => p.image_fit(b, r.center(r.w * 0.46, r.h * 0.46), 1.0),
                        None => p.text(&initial(name), r, Ui::style(r.h * 0.46, 600, c.text, Align::Center)),
                    }
                }
            }
            if *behind {
                p.fill(r, q, Color::BLACK.alpha(0.55));
                p.icon(g::PAUSE, r, r.h * 0.38, Color::WHITE);
            }
        }
        Drawn::Hint(glyph) => {
            p.circle(r.cx(), r.cy(), r.h / 2.0, Color::BLACK.alpha(0.55));
            p.icon(*glyph, r, r.h * 0.44, Color::WHITE);
        }
        Drawn::Key(playing, ink, disc) => {
            p.circle(r.cx(), r.cy(), r.h / 2.0, *disc);
            p.icon(if *playing { g::PAUSE } else { g::PLAY }, r, r.h * 0.42, *ink);
        }
        Drawn::Mute(glyph, muted) => {
            p.circle(r.cx(), r.cy(), r.h / 2.0, if *muted { c.bad.alpha(0.18) } else { c.track });
            p.icon(*glyph, r, r.h * 0.46, if *muted { c.bad } else { c.text });
        }
        Drawn::Face(words) => {
            p.circle(r.cx(), r.cy(), r.h / 2.0, c.track);
            p.text(words, r, Ui::style(r.h * 0.46, 600, c.text, Align::Center));
        }
        Drawn::Halo(col) => p.ring(r.cx(), r.cy(), r.h / 2.0 - 1.0, 2.0, 1.0, *col, *col),
        Drawn::Ring(left, glyph) => {
            p.ring(r.cx(), r.cy(), r.h * 0.43, r.h * 0.107, *left, c.accent, c.track);
            p.icon(*glyph, r, r.h * 0.39, c.dim);
        }
        // Where there is room for a second line it is used.
        Drawn::Words(words, size, weight, ink) => p.text(words, r, TextStyle { wrap: r.h > size * 2.0, ..Ui::style(*size, *weight, *ink, if rtl() { Align::Right } else { Align::Left }) }),
        Drawn::Verse(words, size, wide, ink, ..) => p.enlarged(r, r.w / wide, |p| {
            let a = rect(0.0, 0.0, *wide, p.size.1);
            p.text(words, a, TextStyle { wrap: a.h > size * 2.0, ..Ui::style(*size, 600, *ink, if rtl() { Align::Right } else { Align::Left }) })
        }),
        // Four drops around a point.
        Drawn::Mark => {
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let s = r.h * 0.285;
                let q = rect(r.cx() + if dx < 0.0 { -s - 1.0 } else { 1.0 }, r.cy() + if dy < 0.0 { -s - 1.0 } else { 1.0 }, s, s);
                p.fill(q, s * 0.38, if dx * dy > 0.0 { c.accent } else { c.accent.mix(c.text, 0.55) });
            }
        }
    }
}

/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{s} {u}")
}
