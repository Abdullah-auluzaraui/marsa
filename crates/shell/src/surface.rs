//! A piece of glass together with what is in it. Painting happens only here; everything that
//! moves is handed to the compositor.
use crate::state::{Field, State, What};
use crate::ui::{draw_front, draw_sprite, Ctx, Drawn, Glider, Ink, Out, Role, Spot, Sprite, Ui};
use crate::views;
use smooth_compose::glass::{between, fade, go, scale, travel, zoom};
use smooth_compose::parts::{glide, soft_edges, soft_place, Caret, Frame, Lens, Marquee, Wave};
use smooth_compose::play;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Edge, Island};
use smooth_core::{rect, Rect};
use smooth_motion::{Animated, Motion, Spring};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// What painting needs to know.
pub struct Cx<'a> {
    pub gfx: &'a Rc<Gfx>,
    pub st: &'a State,
    pub motion: Motion,
    pub ctx: Ctx,
    pub scale: f32,
    pub lens: &'a Lens,
}

const TILE: f32 = 480.0;
/// How much an icon grows right under the pointer.
const GROWTH: f32 = 1.4;

pub fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}

/// The lines of a song are one sheet: who comes or goes moves as far as those that stay. When none stays, all of it
/// goes by.
fn sheet(list: &[Sprite], old: &HashMap<String, Live>) -> Option<f32> {
    let row = |s: &Sprite| if let Drawn::Verse(.., row) = s.draw { Some(row) } else { None };
    let new = || list.iter().filter_map(|s| Some((s, row(s)?)));
    let by = new().find_map(|(s, _)| Some(s.r.y - old.get(&s.key)?.sprite.r.y)).or_else(|| {
        let (is, was) = (new().next()?.1, old.values().find_map(|l| row(&l.sprite))?);
        Some(if is.n > was.n { is.within.0 - is.within.1 } else { is.within.1 - is.within.0 })
    });
    by.filter(|y| *y != 0.0)
}

/// One of the clickable places of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chrome(usize),
    Body(usize),
}

/// Where the shapes of slides are, within their slide, and their colours.
type Places = HashMap<String, Vec<(Rect, Color)>>;

struct Sliding {
    holder: ContainerVisual,
    r: Rect,
    chips: Vec<(Frame, Color)>,
    front: Option<(Layer, Vec<Ink>)>,
    /// Where the shapes last set out from, and when.
    left: Option<(Vec<(Rect, Color)>, Instant)>,
}
impl Sliding {
    fn places(&self) -> Vec<(Rect, Color)> {
        self.chips.iter().filter_map(|(f, c)| Some((f.at()?, *c))).collect()
    }
}

/// The slides of a page or of its scrolled part.
struct Slides {
    all: ContainerVisual,
    live: HashMap<String, Sliding>,
    /// What the page before left behind: the shapes set out from there.
    from: Places,
    gone: Vec<(ContainerVisual, Visual, Instant)>,
}

impl Slides {
    fn new(cx: &Cx, from: Places) -> Result<Slides> {
        Ok(Slides { all: cx.gfx.compositor.CreateContainerVisual()?, live: HashMap::new(), from, gone: vec![] })
    }
    fn places(&self) -> Places {
        // One that has hardly set out, as when a new theme paints everything again, does so once more.
        let new = |t: &Instant| t.elapsed() < Duration::from_millis(80);
        self.live.iter().map(|(k, s)| (k.clone(), s.left.as_ref().filter(|l| new(&l.1)).map_or_else(|| s.places(), |l| l.0.clone()))).collect()
    }
    /// `placed` is called for each one that is new or has moved as a whole.
    fn show(&mut self, cx: &Cx, list: &[Glider], placed: impl Fn(&ContainerVisual, Rect) -> Result<()>) -> Result<()> {
        let (k, time, kids) = (cx.scale, cx.motion.content_in(), self.all.Children()?);
        let mut old = std::mem::take(&mut self.live);
        for s in list {
            let r = px(s.r, k);
            let was = old.remove(&s.key).filter(|o| {
                (o.r.w, o.r.h, o.chips.len()) == (r.w, r.h, s.chips.len()) || {
                    let _ = kids.Remove(&o.holder);
                    false
                }
            });
            let fresh = was.is_none();
            let mut l = match was {
                Some(l) => l,
                None => {
                    let holder = cx.gfx.compositor.CreateContainerVisual()?;
                    holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                    kids.InsertAtTop(&holder)?;
                    let from = self.from.remove(&s.key).filter(|f| f.len() == s.chips.len());
                    let mut chips = vec![];
                    for (i, (at, q, col)) in s.chips.iter().enumerate() {
                        let (at, col) = from.as_ref().map_or((px(*at, k).offset(-r.x, -r.y), *col), |f| f[i]);
                        let f = Frame::new(cx.gfx, (r.w, r.h), 0.0, col)?;
                        f.go(at, q * k, None, Duration::ZERO)?;
                        holder.Children()?.InsertAtTop(&f.visual)?;
                        chips.push((f, col));
                    }
                    Sliding { holder, r, chips, front: None, left: None }
                }
            };
            if fresh || l.r != r {
                l.r = r;
                l.holder.SetOffset(Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
                placed(&l.holder, r)?;
            }
            let was = l.places();
            for ((f, was), (at, q, col)) in l.chips.iter_mut().zip(&s.chips) {
                f.go(px(*at, k).offset(-r.x, -r.y), q * k, cx.motion.follow(), Duration::ZERO)?;
                if was != col {
                    f.turn(cx.gfx, *was, *col, time)?;
                    *was = *col;
                }
            }
            if was != l.places() {
                l.left = Some((was, Instant::now()));
            }
            // Written anew, it fades over what was there: the ink may have to turn from white to black.
            let front: Vec<Ink> = s.front.iter().map(|i| i.offset(-r.x / k, -r.y / k)).collect();
            if l.front.as_ref().is_none_or(|(p, f)| *f != front || p.stale()) {
                let next = cx.gfx.layer()?;
                next.paint(r.w / k, r.h / k, k, |p| draw_front(p, &front))?;
                if let Some((f, _)) = l.chips.first().filter(|_| s.inlay) {
                    f.hold(&next.visual)?;
                }
                l.holder.Children()?.InsertAtTop(&next.visual)?;
                if !fresh {
                    fade(&next.visual, Some(0.0), 1.0, time, Duration::ZERO)?;
                }
                if let Some((was, _)) = l.front.replace((next, front)) {
                    fade(&was.visual, None, 0.0, time, Duration::ZERO)?;
                    self.gone.push((l.holder.clone(), was.visual.cast()?, Instant::now() + time));
                }
            }
            self.live.insert(s.key.clone(), l);
        }
        old.values().try_for_each(|l| kids.Remove(&l.holder))?;
        self.from.clear();
        Ok(())
    }
}

/// The scrolled part. It is painted in strips, and only the ones near the view exist.
struct Body {
    of: What,
    clip: ContainerVisual,
    scroller: ContainerVisual,
    strips: BTreeMap<i32, Layer>,
    slides: Slides,
    hover: Frame,
    ring: Option<Frame>,
    ring_too: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    thumb: SpriteVisual,
    area: Rect,
    total: f32,
    scroll: f32,
    out: Out,
}

impl Body {
    fn new(cx: &Cx, host: &ContainerVisual, of: &What, area: Rect, total: f32, from: Places) -> Result<Body> {
        let c = &cx.gfx.compositor;
        let k = cx.scale;
        let a = px(area, k);
        let clip = c.CreateContainerVisual()?;
        clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        clip.SetSize(Vector2 { X: a.w, Y: a.h })?;
        clip.SetClip(&c.CreateInsetClip()?)?;
        let scroller = c.CreateContainerVisual()?;
        clip.Children()?.InsertAtTop(&scroller)?;
        let slides = Slides::new(cx, from)?;
        scroller.Children()?.InsertAtTop(&slides.all)?;
        let hover = Frame::new(cx.gfx, (a.w, total * k), 0.0, cx.st.pal.glow)?;
        scroller.Children()?.InsertAtTop(&hover.visual)?;
        let thumb = c.CreateSpriteVisual()?;
        thumb.SetBrush(&c.CreateColorBrushWithColor(smooth_compose::glass::ui_color(cx.st.pal.faint))?)?;
        thumb.SetOpacity(0.0)?;
        clip.Children()?.InsertAtTop(&thumb)?;
        host.Children()?.InsertAtTop(&clip)?;
        Ok(Body { of: of.clone(), clip, scroller, strips: BTreeMap::new(), slides, hover, ring: None, ring_too: None, focus: None, caret: None, thumb, area, total, scroll: 0.0, out: Out::default() })
    }
    fn paint(&mut self, cx: &Cx, w: &What, again: bool) -> Result<()> {
        let k = cx.scale;
        let last = ((self.total / TILE).ceil() as i32 - 1).max(0);
        let from = (((self.scroll - TILE * 0.5) / TILE).floor() as i32).clamp(0, last);
        let to = (((self.scroll + self.area.h + TILE * 0.5) / TILE).floor() as i32).clamp(0, last);
        let kids = self.scroller.Children()?;
        self.strips.retain(|i, l| {
            let keep = (from - !again as i32..=to + !again as i32).contains(i);
            if !keep {
                let _ = kids.Remove(&l.visual);
            }
            keep
        });
        for i in from..=to {
            if self.strips.contains_key(&i) && !again {
                continue;
            }
            let y = i as f32 * TILE;
            let h = TILE.min(self.total - y).max(1.0);
            let fresh = !self.strips.contains_key(&i);
            if fresh {
                self.strips.insert(i, cx.gfx.layer()?);
            }
            let l = &self.strips[&i];
            let out = &mut self.out;
            l.paint(self.area.w, h, k, |p| {
                p.inner(rect(0.0, -y, self.area.w, self.total), |p| {
                    let mut ui = Ui::new(p, cx.st, cx.ctx);
                    views::body(&mut ui, w);
                    *out = ui.finish();
                })
            })?;
            if fresh {
                let top = (y * k).round();
                l.visual.SetOffset(Vector3 { X: 0.0, Y: top, Z: 0.0 })?;
                if self.limit() > 0.0 {
                    soft_edges(cx.gfx, l, &self.scroller.cast()?, top, self.area.h * k, self.total * k, 26.0 * k)?;
                }
                kids.InsertAtBottom(&l.visual)?;
            }
        }
        let (view, total, fades) = (self.area.h * k, self.total * k, self.limit() > 0.0);
        self.slides.show(cx, &self.out.slides, |v, r| if fades { soft_place(v, &self.scroller.cast()?, r.cy(), view, total, 26.0 * k) } else { Ok(()) })?;
        for (at, ring) in [(self.out.ring, &mut self.ring), (self.out.ring_too, &mut self.ring_too)] {
            match at {
                Some((r, q)) => {
                    if ring.is_none() {
                        let f = Frame::new(cx.gfx, (self.area.w * k, self.total * k), (2.0 * k).round(), cx.st.pal.accent)?;
                        kids.InsertAtTop(&f.visual)?;
                        *ring = Some(f);
                    }
                    ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
                }
                None => {
                    if let Some(f) = ring.take() {
                        kids.Remove(&f.visual)?;
                    }
                }
            }
        }
        match (self.out.caret, &self.caret) {
            (Some(r), Some(c)) => c.place(px(r, k))?,
            (Some(r), None) => {
                let c = Caret::new(cx.gfx, cx.st.pal.accent)?;
                kids.InsertAtTop(&c.visual)?;
                c.place(px(r, k))?;
                self.caret = Some(c);
            }
            (None, _) => {
                if let Some(c) = self.caret.take() {
                    kids.Remove(&c.visual)?;
                }
            }
        }
        Ok(())
    }
    /// Scroll no further than it takes to see all of `r`.
    fn show(&mut self, cx: &Cx, w: &What, r: Rect) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        // Clear of the edges, where everything fades. At the top the heading above it comes along.
        const EDGE: f32 = 24.0;
        if r.y < 60.0 {
            self.go(cx, w, 0.0, spring)
        } else if r.y - EDGE < self.scroll {
            self.go(cx, w, r.y - EDGE, spring)
        } else if r.bottom() + EDGE > self.scroll + self.area.h {
            self.go(cx, w, r.bottom() + EDGE - self.area.h, spring)
        } else {
            Ok(())
        }
    }
    fn limit(&self) -> f32 {
        (self.total - self.area.h).max(0.0)
    }
    /// Put the mark on the outer edge where the scrolling has got to.
    fn mark(&self, k: f32, spring: Option<Spring>) -> Result<()> {
        let h = (self.area.h * self.area.h / self.total.max(1.0)).max(24.0);
        let y = (self.area.h - h) * self.scroll / self.limit().max(1.0);
        self.thumb.SetSize(Vector2 { X: (3.0 * k).round(), Y: h * k })?;
        let x = if smooth_core::i18n::rtl() { 1.0 } else { self.area.w - 4.0 };
        glide(&self.thumb, (x * k).round(), y * k, spring)
    }
    fn go(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        let to = to.clamp(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        self.scroll = to;
        self.paint(cx, w, false)?;
        glide(&self.scroller, 0.0, -(to * cx.scale).round(), spring)?;
        // Show for a moment where we are.
        self.mark(cx.scale, spring)?;
        let a = cx.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        for (t, v) in [(0.1, 1.0), (0.6, 1.0), (1.0, 0.0)] {
            a.InsertKeyFrame(t, v)?;
        }
        a.SetDuration(smooth_compose::glass::span(Duration::from_millis(900)))?;
        self.thumb.StartAnimation(h!("Opacity"), &a)
    }
}

/// A sprite on screen. A picture has two parts: the outer one glides to its place and grows under
/// the pointer, the picture inside gives way and hops.
struct Live {
    sprite: Sprite,
    pic: Option<(ContainerVisual, Layer)>,
    dot: Option<Frame>,
    /// Where one that travels is, and how wide.
    at: [Animated; 3],
}

/// What can happen to a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    Down,
    Up,
    /// So many units high.
    Hop(f32),
    Dip,
}
/// How far a hop goes when something opens, and when it only comes to the front.
pub const LEAP: f32 = 15.0;
pub const STEP: f32 = 6.0;

/// What the pills show and what opens out of them hold the same things: a cover, a ring, a key. Those move
/// from one page to the next instead of fading.
fn kin(a: &What, b: &What) -> bool {
    [a, b].iter().all(|w| matches!(w, What::Home | What::Timer | What::Downs | What::Call | What::Island(Island::Pill | Island::Twin)))
}

/// One content of the glass. When the content becomes something else, a new page fades in.
pub struct Page {
    root: ContainerVisual,
    /// What travels: inside the glass like the root, but it does not fade with it.
    inside: ContainerVisual,
    above: ContainerVisual,
    chrome: Layer,
    slides: Slides,
    under: Option<(String, Layer)>,
    size: Rect,
    body: Option<Body>,
    hover: Option<Frame>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Wave)>,
    marquee: Option<(Rect, String, Marquee)>,
    sprites: HashMap<String, Live>,
    /// Those that travel, from the back to the front.
    stack: Vec<String>,
    /// The ones on show have come from the page before.
    taken: bool,
    /// It has been painted before, so what is new from now on comes in by itself.
    shown: bool,
    /// On their way out: from where to take them, and when.
    gone: Vec<(ContainerVisual, Visual, Instant)>,
    turned: bool,
    /// Follows the pointer, so it is not told where to be.
    pub held: Option<String>,
    pub out: Out,
}

impl Page {
    fn new(cx: &Cx, glass: &Glass, from: Places) -> Result<Page> {
        let c = &cx.gfx.compositor;
        let (root, inside, above) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let chrome = cx.gfx.layer()?;
        root.Children()?.InsertAtTop(&chrome.visual)?;
        let slides = Slides::new(cx, from)?;
        root.Children()?.InsertAtTop(&slides.all)?;
        glass.content.Children()?.InsertAtTop(&root)?;
        glass.content.Children()?.InsertAtTop(&inside)?;
        glass.above.Children()?.InsertAtTop(&above)?;
        Ok(Page {
            root,
            inside,
            above,
            chrome,
            slides,
            under: None,
            size: Rect::default(),
            body: None,
            hover: None,
            ring: None,
            focus: None,
            caret: None,
            wave: None,
            marquee: None,
            sprites: HashMap::new(),
            stack: vec![],
            taken: false,
            shown: false,
            gone: vec![],
            turned: false,
            held: None,
            out: Out::default(),
        })
    }

    /// Where its slides are, for the page that takes its place.
    fn places(&self) -> Places {
        let mut all = self.slides.places();
        all.extend(self.body.iter().flat_map(|b| b.slides.places()));
        all
    }
    /// Take over the pictures that travel, so that they set out from where the old page has them. That one
    /// begins `dx`, `dy` pixels further on.
    fn adopt(&mut self, old: &mut Page, (dx, dy): (f32, f32)) -> Result<()> {
        let (from, to) = (old.inside.Children()?, self.inside.Children()?);
        for (key, mut l) in std::mem::take(&mut old.sprites) {
            if let (true, Some((holder, _))) = (l.sprite.travels(), &l.pic) {
                from.Remove(holder)?;
                // What it was kept within belongs to the old page.
                holder.SetClip(None)?;
                to.InsertAtTop(holder)?;
                l.at[0].shift(dx);
                l.at[1].shift(dy);
                // Also for one that has no place on the new page.
                let now = Instant::now();
                glide(holder, l.at[0].value(now), l.at[1].value(now), None)?;
                self.sprites.insert(key, l);
                self.taken = true;
            }
        }
        Ok(())
    }
    /// The colours of what is on show.
    fn pal(&self, cx: &Cx) -> Palette {
        self.out.pal.unwrap_or(cx.st.pal)
    }

    fn drop_part(&self, v: &impl Interface) {
        if let Ok(v) = v.cast::<Visual>() {
            let _ = self.root.Children().and_then(|c| c.Remove(&v));
        }
    }

    /// The selection frame sets out from here.
    fn ring_at(&mut self, cx: &Cx, at: Rect) -> Result<()> {
        let f = Frame::new(cx.gfx, (self.size.w, self.size.h), (2.0 * cx.scale).round(), cx.st.pal.accent)?;
        f.go(at, 12.0 * cx.scale, None, Duration::ZERO)?;
        self.root.Children()?.InsertAtTop(&f.visual)?;
        self.ring = Some(f);
        Ok(())
    }

    /// `at`: the glass' target in units of the interface.
    fn paint(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect) -> Result<()> {
        let k = cx.scale;
        let p = px(at, k);
        // The page is measured from its top, but the glass may stand on its lower edge: what is on show has
        // to stay where it is while the glass grows.
        let (ax, ay) = glass.anchor();
        let (dx, dy) = if self.size.h > 0.0 { ((p.w - self.size.w) * ax, (p.h - self.size.h) * ay) } else { (0.0, 0.0) };
        if (p.w, p.h) != (self.size.w, self.size.h) {
            self.size = p;
            glass.pin(&self.root, p.w, p.h)?;
            glass.pin(&self.inside, p.w, p.h)?;
            glass.pin(&self.above, p.w, p.h)?;
            // These are as large as the page.
            let ring = self.ring.as_ref().and_then(|f| f.at());
            for f in [self.hover.take(), self.ring.take()].into_iter().flatten() {
                self.drop_part(&f.visual);
            }
            if let Some(f) = self.focus.take() {
                self.inside.Children()?.Remove(&f.visual)?;
            }
            if let Some(at) = ring {
                self.ring_at(cx, at)?;
            }
        }
        let mut out = Out::default();
        self.chrome.paint(at.w, at.h, k, |p| {
            let mut ui = Ui::new(p, cx.st, cx.ctx);
            views::draw(&mut ui, w);
            out = ui.finish();
        })?;
        let glow = self.pal(cx).glow;
        self.out = out;
        let pal = self.pal(cx);
        if pal.glow != glow {
            self.hover.iter().try_for_each(|f| f.color(cx.gfx, pal.glow))?;
            self.focus.iter().try_for_each(|f| f.color(cx.gfx, pal.text))?;
        }
        self.under(cx, w, at, dy)?;
        // The scrolled part, if it is new too, finds its own among them.
        let mut from = self.slides.from.clone();
        self.slides.show(cx, &self.out.slides, |_, _| Ok(()))?;
        self.parts(cx, dx)?;
        self.sprites(cx, (dx, dy))?;
        match self.out.body {
            Some((area, total)) => {
                if self.body.as_ref().is_none_or(|b| b.area != area || b.total != total || b.of != *w) {
                    let mut was = self.body.take();
                    if let Some(old) = was.as_ref() {
                        from = old.slides.places();
                    }
                    let mut b = Body::new(cx, &self.root, w, area, total, from)?;
                    if let Some(old) = was.take_if(|b| b.of != *w) {
                        // Something else in the same place: one fades into the other.
                        let out = cx.motion.content_out();
                        fade(&old.clip, None, 0.0, out, Duration::ZERO)?;
                        fade(&b.clip, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        self.gone.push((self.root.clone(), old.clip.cast()?, Instant::now() + out));
                    }
                    if let Some(old) = was {
                        self.drop_part(&old.clip);
                        b.scroll = old.scroll.clamp(0.0, b.limit());
                        glide(&b.scroller, 0.0, -(b.scroll * k).round(), None)?;
                    }
                    // It must be in its place before it is seen for the first time.
                    b.mark(k, None)?;
                    self.body = Some(b);
                }
                self.body.as_mut().unwrap().paint(cx, w, true)?;
            }
            None => {
                if let Some(b) = self.body.take() {
                    self.drop_part(&b.clip);
                }
            }
        }
        self.shown = true;
        Ok(())
    }

    fn under(&mut self, cx: &Cx, w: &What, at: Rect, dy: f32) -> Result<()> {
        let k = cx.scale;
        let Some((r, key)) = self.out.under.clone() else {
            if let Some((_, l)) = self.under.take() {
                self.drop_part(&l.visual);
            }
            return Ok(());
        };
        if self.under.as_ref().is_none_or(|u| u.0 != key) {
            let l = cx.gfx.layer()?;
            self.root.Children()?.InsertAtBottom(&l.visual)?;
            if let Some((_, old)) = self.under.replace((key, l)) {
                let time = cx.motion.content_in();
                let o = old.visual.Offset()?;
                old.visual.SetOffset(Vector3 { Y: o.Y + dy, ..o })?;
                fade(&old.visual, None, 0.0, time, Duration::ZERO)?;
                fade(&self.under.as_ref().unwrap().1.visual, Some(0.0), 1.0, time, Duration::ZERO)?;
                self.gone.push((self.root.clone(), old.visual.cast()?, Instant::now() + time));
            }
        }
        let l = &self.under.as_ref().unwrap().1;
        let p = px(r, k);
        l.visual.SetOffset(Vector3 { X: p.x, Y: p.y, Z: 0.0 })?;
        l.paint(p.w / k, p.h / k, k, |q| q.inner(rect(-p.x / k, -p.y / k, at.w, at.h), |q| views::under(&mut Ui::new(q, cx.st, cx.ctx), w)))
    }

    fn parts(&mut self, cx: &Cx, dx: f32) -> Result<()> {
        let (k, pal, kids) = (cx.scale, &cx.st.pal, self.root.Children()?);
        let area = (self.size.w, self.size.h);
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, area, (2.0 * k).round(), pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    self.drop_part(&f.visual);
                }
            }
        }
        match self.out.wave {
            Some((r, c)) => {
                let r = px(r, k);
                match &mut self.wave {
                    Some((at, col, w)) if *at == r => {
                        if *col != c {
                            *col = c;
                            w.color(cx.gfx, c)?;
                        }
                        if dx != 0.0 {
                            glide(&w.visual, r.x, r.y, None)?;
                        }
                    }
                    // As large as before: it moves there.
                    Some((at, _, w)) if (at.w, at.h) == (r.w, r.h) => {
                        w.color(cx.gfx, c)?;
                        go(&w.visual, h!("Offset.X"), Some(at.x + dx), r.x, cx.motion.follow(), Duration::ZERO)?;
                        go(&w.visual, h!("Offset.Y"), None, r.y, cx.motion.follow(), Duration::ZERO)?;
                        self.wave.as_mut().unwrap().0 = r;
                        self.wave.as_mut().unwrap().1 = c;
                    }
                    _ => {
                        let was = self.wave.take();
                        if let Some(w) = &was {
                            self.drop_part(&w.2.visual);
                        }
                        let w = Wave::new(cx.gfx, r, c)?;
                        if was.is_none() && self.shown {
                            fade(&w.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        }
                        kids.InsertAtTop(&w.visual)?;
                        self.wave = Some((r, c, w));
                    }
                }
            }
            None => {
                if let Some((_, _, w)) = self.wave.take() {
                    let out = cx.motion.content_out();
                    fade(&w.visual, None, 0.0, out, Duration::ZERO)?;
                    self.gone.push((self.root.clone(), w.visual.cast()?, Instant::now() + out));
                }
            }
        }
        match self.out.marquee.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.marquee.as_ref().is_none_or(|m| m.0 != r || m.1 != t) {
                    if let Some(m) = self.marquee.take() {
                        self.drop_part(&m.2.visual);
                    }
                    let m = Marquee::new(cx.gfx, r, k, &t, s)?;
                    kids.InsertAtTop(&m.visual)?;
                    self.marquee = Some((r, t, m));
                }
            }
            None => {
                if let Some(m) = self.marquee.take() {
                    self.drop_part(&m.2.visual);
                }
            }
        }
        match self.out.caret {
            Some(r) => {
                if self.caret.is_none() {
                    let c = Caret::new(cx.gfx, pal.accent)?;
                    kids.InsertAtTop(&c.visual)?;
                    self.caret = Some(c);
                }
                self.caret.as_ref().unwrap().place(px(r, k))?;
            }
            None => {
                if let Some(c) = self.caret.take() {
                    self.drop_part(&c.visual);
                }
            }
        }
        Ok(())
    }

    /// Match the sprites on screen with the ones the view declared: move, change, add, remove.
    fn sprites(&mut self, cx: &Cx, (dx, dy): (f32, f32)) -> Result<()> {
        let k = cx.scale;
        let (above, inside) = (self.above.Children()?, self.inside.Children()?);
        let list = std::mem::take(&mut self.out.sprites);
        let first = !self.shown && self.sprites.is_empty();
        // What was measured from another page has to set out anew.
        let moved = dx != 0.0 || dy != 0.0 || !self.shown;
        let mut old = std::mem::take(&mut self.sprites);
        let sheet = if moved { None } else { sheet(&list, &old).map(|y| (y * k).round()) };
        for s in &list {
            let r = px(s.r, k);
            let was = old.remove(&s.key);
            let fresh = was.is_none();
            let mut live = was.unwrap_or_else(|| Live { sprite: s.clone(), pic: None, dot: None, at: [r.x, r.y, r.w].map(Animated::new) });
            let q = r.h / 2.0;
            match &s.draw {
                Drawn::Dot(col) => {
                    if live.dot.is_none() {
                        let f = Frame::new(cx.gfx, (self.size.w * 4.0, self.size.h * 2.0), 0.0, *col)?;
                        above.InsertAtBottom(&f.visual)?;
                        live.dot = Some(f);
                    }
                    let d = live.dot.as_ref().unwrap();
                    if live.sprite.draw != s.draw {
                        d.color(cx.gfx, *col)?;
                    }
                    d.go(r, q, cx.motion.follow(), cx.motion.content_in())?;
                }
                _ => {
                    let changed = live.sprite.draw != s.draw || live.sprite.r.w != s.r.w;
                    if live.pic.is_none() {
                        let (holder, l) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                        holder.Children()?.InsertAtTop(&l.visual)?;
                        if s.travels() { &inside } else { &above }.InsertAtTop(&holder)?;
                        live.pic = Some((holder, l));
                    }
                    // Another song, or rounder corners: its cover comes out from under the one before. A key
                    // that says something else springs up in front of what it said.
                    let turns = matches!((&live.sprite.draw, &s.draw), (Drawn::Key(a, ..), Drawn::Key(b, ..)) | (Drawn::Mute(_, a), Drawn::Mute(_, b)) if a != b);
                    let lights = matches!(s.draw, Drawn::Verse(..)) && !fresh && live.sprite.draw != s.draw;
                    let swaps = turns
                        || lights
                        || matches!((&live.sprite.draw, &s.draw), (Drawn::Cover { pic: Some(_), round: a, .. }, Drawn::Cover { pic: Some(_), round: b, .. }) if changed && (live.sprite.r.w == s.r.w || a != b));
                    if swaps {
                        let (holder, l) = live.pic.as_mut().unwrap();
                        let (time, next) = (if lights { cx.motion.light() } else { cx.motion.content_in() }, cx.gfx.layer()?);
                        if turns || lights {
                            holder.Children()?.InsertAtTop(&next.visual)?;
                            fade(&next.visual, Some(0.0), 1.0, time, Duration::ZERO)?;
                        } else {
                            holder.Children()?.InsertAtBottom(&next.visual)?;
                        }
                        let was = std::mem::replace(l, next);
                        // What it lies in has a new size, and it fills that.
                        was.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        fade(&was.visual, None, 0.0, time, Duration::ZERO)?;
                        self.gone.push((holder.clone(), was.visual.cast()?, Instant::now() + time));
                    }
                    let (holder, l) = live.pic.as_ref().unwrap();
                    if fresh || changed || l.stale() {
                        // Twice the pixels where the picture may grow; one that shrinks is as sharp as it was.
                        // A line of a song stays small for long, and is read there.
                        let more = if s.magnify {
                            2.0
                        } else if matches!(s.draw, Drawn::Verse(..)) {
                            1.0
                        } else {
                            (live.sprite.r.w / s.r.w).max(1.0)
                        };
                        l.paint(s.r.w, s.r.h, k * more, |p| {
                            let a = p.area();
                            draw_sprite(p, &cx.st.pal, &s.draw, a)
                        })?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                    }
                    if let (Drawn::Verse(.., row), true) = (&s.draw, fresh || moved) {
                        between(holder, row.within.0 * k, row.within.1 * k)?;
                    }
                    if s.travels() {
                        l.visual.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: r.h / 2.0, Z: 0.0 })?;
                        if turns {
                            scale(&l.visual, Some(0.7), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                        }
                    } else if fresh {
                        // It stands on the edge of the screen; the mark turns around its middle.
                        let ground = if s.draw == Drawn::Mark { r.h / 2.0 } else { self.ground(cx, r.h) };
                        l.visual.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: ground, Z: 0.0 })?;
                    }
                    if fresh && s.magnify {
                        holder.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: self.ground(cx, r.h), Z: 0.0 })?;
                        if cx.st.cfg.bar.magnify && !cx.motion.reduced {
                            cx.lens.attach(&holder.cast()?, 92.0 * k, GROWTH)?;
                        }
                    }
                    if s.travels() {
                        if !fresh {
                            live.at[0].shift(dx);
                            live.at[1].shift(dy);
                        }
                        // A wide picture that becomes square, or the other way round, keeps its height.
                        let (was, is) = (live.sprite.r.h / live.sprite.r.w, r.h / r.w);
                        if (was - is).abs() > 0.02 && !matches!(s.draw, Drawn::Verse(..)) {
                            let by = live.at[2].value(Instant::now()) * (was / is - 1.0);
                            live.at[2].shift(by);
                            live.at[0].shift(-by / 2.0);
                        }
                        if fresh || moved || live.at.map(|a| a.target()) != [r.x, r.y, r.w] || changed {
                            let (on, from) = match s.draw {
                                Drawn::Verse(.., row) => (cx.motion.verse(row.after), sheet),
                                _ => (cx.motion.follow(), None),
                            };
                            if let (true, Some(y)) = (fresh, from) {
                                travel(holder, &mut live.at, r.offset(0.0, -y), None)?;
                            }
                            travel(holder, &mut live.at, r, on.filter(|_| !fresh || from.is_some()))?;
                        }
                    } else if self.held.as_deref() != Some(&s.key) {
                        glide(holder, r.x, r.y, cx.motion.follow().filter(|_| !fresh))?;
                    }
                    if fresh && !first {
                        let verse = matches!(s.draw, Drawn::Verse(..));
                        fade(holder, Some(0.0), 1.0, if verse { cx.motion.light() } else { cx.motion.content_in() }, Duration::ZERO)?;
                        if !verse && !matches!(s.draw, Drawn::Words(..)) {
                            scale(&l.visual, Some(0.35), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                        }
                    }
                }
            }
            live.sprite = s.clone();
            self.sprites.insert(s.key.clone(), live);
        }
        let stack: Vec<String> = list.iter().filter(|s| s.travels()).map(|s| s.key.clone()).collect();
        if stack != self.stack {
            for (holder, _) in stack.iter().filter_map(|k| self.sprites[k].pic.as_ref()) {
                inside.Remove(holder)?;
                inside.InsertAtTop(holder)?;
            }
            self.stack = stack;
        }
        for (_, mut l) in old {
            let mut out = cx.motion.popover();
            // It goes from where it is seen, also when the page is measured from elsewhere now.
            if let (true, Some((holder, _))) = (l.sprite.travels() && (dx, dy) != (0.0, 0.0), &l.pic) {
                l.at[0].shift(dx);
                l.at[1].shift(dy);
                let now = Instant::now();
                glide(holder, l.at[0].value(now), l.at[1].value(now), None)?;
            }
            if let (Drawn::Verse(.., row), Some(y), Some((holder, _))) = (&l.sprite.draw, sheet, &l.pic) {
                glide(holder, l.at[0].target(), l.at[1].target() + y, cx.motion.verse(row.after))?;
                out = cx.motion.light();
            }
            let draw = &l.sprite.draw;
            let v: Visual = match (&l.pic, &l.dot) {
                (Some((holder, l)), _) => {
                    if !matches!(draw, Drawn::Words(..) | Drawn::Verse(..)) {
                        zoom(&l.visual, None, 0.4, out)?;
                    }
                    holder.cast()?
                }
                (_, Some(d)) => d.visual.cast()?,
                _ => continue,
            };
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((if l.sprite.travels() { &self.inside } else { &self.above }.clone(), v, Instant::now() + out));
        }
        self.out.sprites = list;
        Ok(())
    }
    /// Put a held sprite under the pointer.
    pub fn carry(&self, key: &str, x: f32, k: f32) -> Result<()> {
        if let Some((l, s)) = self.sprites.get(key).and_then(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            glide(&l.0, ((x - s.r.w / 2.0) * k).round(), (s.r.y * k).round(), None)?;
        }
        Ok(())
    }

    /// The side of a picture that is towards the edge of the screen.
    fn ground(&self, cx: &Cx, h: f32) -> f32 {
        if cx.st.cfg.bar.edge == Edge::Bottom {
            h
        } else {
            0.0
        }
    }
    /// Let a picture feel what happened to it.
    pub fn poke(&self, cx: &Cx, key: &str, p: Poke) -> Result<()> {
        let Some(live) = self.sprites.get(key) else { return Ok(()) };
        let Some((_, l)) = &live.pic else { return Ok(()) };
        let up = if cx.st.cfg.bar.edge == Edge::Bottom { cx.scale } else { -cx.scale };
        let v: Visual = l.visual.cast()?;
        match p {
            _ if cx.motion.reduced => Ok(()),
            Poke::Down => scale(&v, None, if matches!(live.sprite.draw, Drawn::Cover { .. }) { 0.96 } else { 0.8 }, cx.motion.feedback(), Duration::ZERO),
            Poke::Up => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(_) if cx.motion.hop().is_zero() => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            // A smaller hop takes less time.
            Poke::Hop(high) => play::hop(&v, high * up, cx.motion.hop().mul_f32((high / LEAP).sqrt().min(1.0))),
            Poke::Dip => play::dip(&v, 7.0 * up, cx.motion.bounce()),
        }
    }
    /// The pictures come out one after another, starting at the pointer. `x` is where that is on the page.
    pub fn emerge(&self, cx: &Cx, x: f32, after: Duration) -> Result<()> {
        let down = if cx.st.cfg.bar.edge == Edge::Bottom { 30.0 } else { -30.0 } * cx.scale;
        for l in self.sprites.values().filter(|l| l.sprite.magnify) {
            let Some((_, p)) = &l.pic else { continue };
            let far = (l.sprite.r.cx() - x).abs();
            let after = after + cx.motion.wave(far * 2.2);
            let on = cx.motion.emerge((1.0 - far / 400.0).max(0.0));
            go(&p.visual, h!("Offset.Y"), on.map(|_| down), 0.0, on, after)?;
            scale(&p.visual, on.map(|_| 0.3), 1.0, on, after)?;
        }
        Ok(())
    }
    /// The mark lies on its side while Start is open.
    pub fn turn(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.turned, on) == on {
            return Ok(());
        }
        match self.sprites.values().find(|l| l.sprite.draw == Drawn::Mark).and_then(|l| l.pic.as_ref()) {
            Some((_, l)) => go(&l.visual, h!("RotationAngleInDegrees"), None, if on { 90.0 } else { 0.0 }, cx.motion.panel(), Duration::ZERO),
            None => Ok(()),
        }
    }

    /// A place gives way under the finger and lights up from there; `None` when it is let go.
    pub fn press(&mut self, cx: &Cx, p: Place, at: Option<(f32, f32)>) -> Result<()> {
        let k = cx.scale;
        let frame = match p {
            Place::Chrome(_) => self.hover.as_ref(),
            Place::Body(_) => self.body.as_ref().map(|b| &b.hover),
        };
        if let Some(f) = frame {
            let (by, on) = if at.is_some() { (2.0 * k, cx.motion.feedback()) } else { (0.0, cx.motion.bounce()) };
            f.squeeze(by, on)?;
        }
        let time = cx.motion.bloom();
        let Some(((x, y), (r, q))) = at.zip(self.spot(p).and_then(|s| Some((s.r, s.glow?)))).filter(|_| !time.is_zero()) else { return Ok(()) };
        let c = self.pal(cx).glow;
        let light = c.alpha((c.a * 3.2).min(0.5));
        // Above what is painted, below what moves.
        let (host, above, x, y): (_, Visual, _, _) = match (p, &self.body) {
            (Place::Body(_), Some(b)) => (b.scroller.clone(), b.hover.visual.cast()?, x - b.area.x, y - b.area.y + b.scroll),
            _ => (self.root.clone(), self.slides.all.cast()?, x, y),
        };
        let v = play::bloom(cx.gfx, px(r, k), q * k, (x * k, y * k), light, time)?;
        host.Children()?.InsertAbove(&v, &above)?;
        self.gone.push((host, v.cast()?, Instant::now() + time));
        Ok(())
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        if let Some(w) = &self.wave {
            let _ = w.2.set(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.wave.is_some()
    }

    /// What is at a point of the page. Later spots lie on top of earlier ones.
    pub fn hit(&self, x: f32, y: f32) -> Option<Place> {
        if let Some(b) = self.body.as_ref().filter(|b| b.area.contains(x, y)) {
            let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
            return b.out.spots.iter().rposition(|s| s.role != Role::Text && s.r.contains(bx, by)).map(Place::Body);
        }
        self.out.spots.iter().rposition(|s| s.role != Role::Text && s.r.contains(x, y)).map(Place::Chrome)
    }
    pub fn spot(&self, p: Place) -> Option<&Spot> {
        match p {
            Place::Chrome(i) => self.out.spots.get(i),
            Place::Body(i) => self.body.as_ref()?.out.spots.get(i),
        }
    }
    /// Where a spot is on the page, scrolling included.
    pub fn place(&self, p: Place) -> Option<Rect> {
        let r = self.spot(p)?.r;
        Some(match (p, &self.body) {
            (Place::Body(_), Some(b)) => r.offset(b.area.x, b.area.y - b.scroll),
            _ => r,
        })
    }
    /// Whether something in the scrolled part can be seen.
    pub fn in_view(&self, r: Rect) -> bool {
        self.body.as_ref().is_none_or(|b| r.bottom() > b.area.y + 2.0 && r.y < b.area.bottom() - 2.0)
    }
    /// All places in reading order: what is above the scrolled part, the part itself, the rest.
    pub fn order(&self) -> Vec<Place> {
        let chrome = (0..self.out.spots.len()).map(Place::Chrome);
        let Some(b) = &self.body else { return chrome.collect() };
        let (top, bottom): (Vec<_>, Vec<_>) = chrome.partition(|p| matches!(p, Place::Chrome(i) if self.out.spots[*i].r.y < b.area.y));
        top.into_iter().chain((0..b.out.spots.len()).map(Place::Body)).chain(bottom).collect()
    }
    /// What the keyboard stops at, in that order.
    pub fn stops(&self) -> Vec<Place> {
        self.order().into_iter().filter(|p| self.spot(*p).is_some_and(|s| s.role != Role::Text)).collect()
    }
    /// The place of a field's text on the page and the size of its letters.
    pub fn edit(&self, f: Field) -> Option<(Rect, f32)> {
        let find = |o: &Out| o.edits.iter().find(|e| e.0 == f).map(|e| (e.1, e.2));
        find(&self.out).or_else(|| {
            let b = self.body.as_ref()?;
            find(&b.out).map(|(r, s)| (r.offset(b.area.x, b.area.y - b.scroll), s))
        })
    }
    /// The caret on the page, for input methods.
    pub fn caret(&self) -> Option<Rect> {
        self.out.caret.or_else(|| {
            let b = self.body.as_ref()?;
            b.out.caret.map(|r| r.offset(b.area.x, b.area.y - b.scroll))
        })
    }

    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        let k = cx.scale;
        let light = self.pal(cx).glow;
        let glow = p.and_then(|p| self.spot(p).and_then(|s| Some((p, s.r, s.glow?))));
        let (time, spring) = (cx.motion.content_in().mul_f32(0.6), cx.motion.feedback());
        // Within a list the highlight slides, across the page it does not.
        let near = |f: &Frame, r: Rect| {
            spring.filter(|_| {
                f.at().is_some_and(|a| (a.w - r.w).abs() < 1.0 && (a.cx() - r.cx()).abs().min((a.cy() - r.cy()).abs()) < 1.0 && (a.cx() - r.cx()).hypot(a.cy() - r.cy()) < r.w.max(r.h) * 1.6)
            })
        };
        let mut done = [false; 2];
        match glow {
            Some((Place::Chrome(_), r, q)) => {
                if self.hover.is_none() {
                    let f = Frame::new(cx.gfx, (self.size.w, self.size.h), 0.0, light)?;
                    self.root.Children()?.InsertAbove(&f.visual, &self.slides.all)?;
                    self.hover = Some(f);
                }
                let f = self.hover.as_ref().unwrap();
                let r = px(r, k);
                f.go(r, q * k, near(f, r), time)?;
                done[0] = true;
            }
            Some((Place::Body(_), r, q)) => {
                if let Some(b) = &self.body {
                    let r = px(r, k);
                    b.hover.go(r, q * k, near(&b.hover, r), time)?;
                    done[1] = true;
                }
            }
            None => {}
        }
        if let Some(f) = self.hover.as_ref().filter(|_| !done[0]) {
            f.hide(time)?;
        }
        if let Some(b) = self.body.as_ref().filter(|_| !done[1]) {
            b.hover.hide(time)?;
        }
        Ok(())
    }

    /// The frame that shows where the keyboard is.
    pub fn focus(&mut self, cx: &Cx, w: &What, p: Option<Place>) -> Result<()> {
        if let Some(f) = &self.focus {
            f.hide(Duration::ZERO)?;
        }
        if let Some(f) = self.body.as_ref().and_then(|b| b.focus.as_ref()) {
            f.hide(Duration::ZERO)?;
        }
        let Some((p, r, q)) = p.and_then(|p| self.spot(p).map(|s| (p, s.r, s.glow.unwrap_or(10.0)))) else { return Ok(()) };
        let k = cx.scale;
        let ink = self.pal(cx).text;
        let make = |w: f32, h: f32| Frame::new(cx.gfx, (w, h), (2.0 * k).round(), ink);
        match p {
            Place::Chrome(_) => {
                if self.focus.is_none() {
                    let f = make(self.size.w, self.size.h)?;
                    // On top of the pictures too.
                    self.inside.Children()?.InsertAtTop(&f.visual)?;
                    self.focus = Some(f);
                }
                self.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)
            }
            Place::Body(_) => {
                let Some(b) = &mut self.body else { return Ok(()) };
                if b.focus.is_none() {
                    let f = make(b.area.w * k, b.total * k)?;
                    b.scroller.Children()?.InsertAtTop(&f.visual)?;
                    b.focus = Some(f);
                }
                b.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)?;
                b.show(cx, w, r)
            }
        }
    }

    /// Bring what is selected in the scrolled part into view.
    pub fn reveal(&mut self, cx: &Cx, w: &What) -> Result<()> {
        match self.body.as_mut().and_then(|b| Some((b.out.ring?.0, b))) {
            // Whoever is sent to a row of the settings sees what comes after it too.
            Some((r, b)) if matches!(w, What::Settings(_)) => b.go(cx, w, r.y - 90.0, None),
            Some((r, b)) => b.show(cx, w, r),
            None => Ok(()),
        }
    }
    /// Returns whether there was anything to scroll. The pointer may be anywhere on the page.
    pub fn scroll(&mut self, cx: &Cx, w: &What, by: f32) -> Result<bool> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        match self.body.as_mut().filter(|b| b.limit() > 0.0) {
            Some(b) => b.go(cx, w, b.scroll + by, spring).map(|_| true),
            None => Ok(false),
        }
    }

    fn leave(&self, time: Duration) -> Result<()> {
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        fade(&self.inside, None, 0.0, time, Duration::ZERO)?;
        fade(&self.above, None, 0.0, time, Duration::ZERO)
    }
    fn remove(&self, glass: &Glass) {
        let _ = glass.content.Children().and_then(|c| c.Remove(&self.root));
        let _ = glass.content.Children().and_then(|c| c.Remove(&self.inside));
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.above));
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        self.gone.append(&mut self.slides.gone);
        self.gone.extend(self.body.iter_mut().flat_map(|b| b.slides.gone.drain(..)));
        // Touching the compositor without need would wake this thread again, forever.
        self.gone.retain(|(host, v, t)| {
            if now >= *t {
                let _ = host.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        self.gone.iter().map(|g| g.2).min()
    }
}

pub struct Surface {
    pub what: What,
    key: String,
    pub glass: Glass,
    pub page: Page,
    old: Vec<(Page, Instant)>,
    /// Where it is or is heading, in units of the interface.
    pub rect: Rect,
}

impl Surface {
    /// `anchor`: the point that stays while the glass grows.
    pub fn new(cx: &Cx, style: &GlassStyle, overlay: (f32, f32), what: &What, r: Rect, anchor: (f32, f32)) -> Result<Surface> {
        let glass = Glass::new(cx.gfx, overlay)?;
        if matches!(what, What::Menu(_)) {
            glass.over()?;
        }
        glass.style(style, &cx.st.pal)?;
        glass.set_anchor(anchor.0, anchor.1)?;
        let mut s = Surface { what: what.clone(), key: views::key(cx.st, cx.ctx, what), page: Page::new(cx, &glass, Places::new())?, glass, old: vec![], rect: r };
        s.glass.move_to(s.shape(cx, r), None)?;
        s.page.paint(cx, &s.glass, what, r)?;
        Ok(s)
    }
    fn shape(&self, cx: &Cx, r: Rect) -> Shape {
        Shape { rect: px(r, cx.scale), radius: views::radius(&self.what, r.h) * cx.scale }
    }
    /// Show `what` at `r`. Paints only when `dirty` touches what is shown.
    pub fn update(&mut self, cx: &Cx, what: &What, r: Rect, dirty: u32, spring: Option<Spring>) -> Result<()> {
        let key = views::key(cx.st, cx.ctx, what);
        let same = self.key == key && (self.what == *what || views::flows(cx.st, &self.what, what));
        let other = self.what != *what;
        // The song and the timer stay while the rest changes.
        let stays = kin(&self.what, what);
        self.what = what.clone();
        let sized = (px(r, cx.scale).w, px(r, cx.scale).h) != (self.page.size.w, self.page.size.h);
        if !same {
            self.key = key;
            let ring = self.page.ring.as_ref().and_then(|f| f.at());
            let mut next = Page::new(cx, &self.glass, self.page.places())?;
            // The selection frame crosses over from the old page.
            if let Some(at) = ring {
                next.size = px(r, cx.scale);
                self.glass.pin(&next.root, next.size.w, next.size.h)?;
                self.glass.pin(&next.inside, next.size.w, next.size.h)?;
                self.glass.pin(&next.above, next.size.w, next.size.h)?;
                next.ring_at(cx, at)?;
            }
            if stays {
                let (to, was, (ax, ay)) = (px(r, cx.scale), self.page.size, self.glass.anchor());
                next.adopt(&mut self.page, ((to.w - was.w) * ax, (to.h - was.h) * ay))?;
            }
            next.paint(cx, &self.glass, what, r)?;
            let (out, into) = (cx.motion.content_out(), cx.motion.content_in());
            if !into.is_zero() {
                let (ax, ay) = self.glass.anchor();
                for v in [Some(&next.root), (!next.taken).then_some(&next.inside), Some(&next.above)].into_iter().flatten() {
                    fade(v, Some(0.0), 1.0, into, out.mul_f32(0.5))?;
                    // It opens up together with the glass.
                    v.SetCenterPoint(Vector3 { X: next.size.w * ax, Y: next.size.h * ay, Z: 0.0 })?;
                    zoom(v, Some(0.95), 1.0, into * 3)?;
                }
            }
            let was = std::mem::replace(&mut self.page, next);
            was.leave(out)?;
            self.old.push((was, Instant::now() + out));
        } else if sized || other || dirty & views::topics(what) != 0 {
            self.page.paint(cx, &self.glass, what, r)?;
        }
        self.rect = r;
        self.glass.move_to(self.shape(cx, r), spring)
    }
    /// Come out from below another piece of glass, where it lay at `from`. What is on it follows a little later.
    pub fn part(&self, cx: &Cx, from: Rect) -> Result<()> {
        self.glass.show()?;
        self.glass.move_to(self.shape(cx, from), None)?;
        if !cx.motion.content_in().is_zero() {
            // Its picture leads the way as soon as it is clear of the other, and the words come when there is room.
            let (soon, later) = (cx.motion.content_out(), cx.motion.content_in());
            for (v, after) in [(&self.page.inside, soon), (&self.page.root, later), (&self.page.above, soon)] {
                fade(v, Some(0.0), 1.0, cx.motion.content_in(), after)?;
            }
        }
        self.glass.move_to(self.shape(cx, self.rect), cx.motion.part())
    }
    /// Go back below it and disappear there.
    pub fn join(&mut self, cx: &Cx, to: Rect) -> Result<()> {
        self.what = What::Island(Island::Twin);
        self.glass.move_to(self.shape(cx, to), cx.motion.join())?;
        for v in [&self.page.root, &self.page.inside, &self.page.above] {
            fade(v, None, 0.0, cx.motion.joined() / 2, Duration::ZERO)?;
        }
        self.glass.sink(cx.motion.joined())
    }
    /// Whether the timer is what it shows, small or on its panel.
    pub fn timed(&self) -> bool {
        self.key == views::TIMED
    }
    /// Colours or sizes changed: start over, without a transition.
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle) -> Result<()> {
        self.glass.style(style, &cx.st.pal)?;
        for (p, _) in self.old.drain(..) {
            p.remove(&self.glass);
        }
        let mut next = Page::new(cx, &self.glass, self.page.places())?;
        next.paint(cx, &self.glass, &self.what, self.rect)?;
        std::mem::replace(&mut self.page, next).remove(&self.glass);
        Ok(())
    }
    /// A point of the overlay as a point of the page, if it is on this glass.
    pub fn local(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.rect.contains(x, y).then_some((x - self.rect.x, y - self.rect.y))
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let glass = &self.glass;
        self.old.retain(|(p, t)| {
            if now >= *t {
                p.remove(glass);
            }
            now < *t
        });
        let a = self.glass.tick(now).ok().flatten();
        let b = self.page.tick(now);
        self.old.iter().map(|o| o.1).chain(a).chain(b).min()
    }
}
