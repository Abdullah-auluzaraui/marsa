//! Two pieces of glass that part or join like drops: while they are close, one outline goes around both,
//! with a neck between them that gets thinner and lets go. It takes the place of what the two are made of;
//! what is on them stays theirs. The outline follows the springs that move the two, worked out ahead.
use crate::gfx::Gfx;
use crate::glass::{fade, span, Glass, GlassStyle};
use smooth_shapes::color::Palette;
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

/// The neck lets go when the two are this far apart, and a little further on nothing is left of it. Units.
const SNAP: f32 = 5.5;
const REST: f32 = 7.5;
const FRAME: Duration = Duration::from_micros(16_667);

type Point = (f64, f64);
/// Where a line begins, and its curves.
type Line = (Point, Vec<[Point; 3]>);

/// The outlines of both, from the neck around the far end and back to the neck. `inset`: that much further in.
/// Both always have the same number of curves, so one outline can turn into the next.
fn outline(a: Rect, b: Rect, k: f32, inset: f32) -> [Line; 2] {
    let (a, b) = if a.cx() <= b.cx() { (a, b) } else { (b, a) };
    let full = a.h as f64 / 2.0;
    let (r, y) = (full - inset as f64, a.cy() as f64);
    let (left, right) = (a.x.min(b.x) as f64 + full, a.right().max(b.right()) as f64 - full);
    // The middles of the two round ends that face each other.
    let (mut c, mut d) = (a.right() as f64 - full, b.x as f64 + full);
    if d < c {
        (c, d) = ((c + d) / 2.0, (c + d) / 2.0);
    }
    let (snap, rest) = (2.0 * full + (SNAP * k) as f64, 2.0 * full + (REST * k) as f64);
    let far = d - c;
    let s = (far / snap).max(0.02);
    // How far the tip of each is from the middle of its end, and half of how thick the neck is there.
    let (tip, thick) = if s < 1.0 {
        (far / 2.0, full * (1.0 - s.powi(3)).sqrt())
    } else {
        let u = ((far - snap) / (rest - snap)).min(1.0);
        (snap / 2.0 + (full - snap / 2.0) * u, 0.0)
    };
    let (tip, thick) = (if thick > 0.0 { tip } else { (tip - inset as f64).max(r) }, (thick - inset as f64).max(0.0));
    // A circle that touches the round end from outside hollows out the neck.
    let q = ((tip * tip + thick * thick - r * r) / (2.0 * (r - thick).max(1e-6))).max(0.0);
    let h = thick + q;
    // `way`: 1 for the one on the left. The other is the same, turned around.
    let half = |c: f64, end: f64, way: f64| -> Line {
        let at = |x: f64, dy: f64| (c + way * x, y + way * dy);
        let back = (end - c) * way;
        // Around `m`, by angles from the horizontal.
        let arc = |m: Point, r: f64, from: f64, to: f64| {
            let t = 4.0 / 3.0 * ((to - from) / 4.0).tan() * r;
            let (p, e) = ((m.0 + r * from.cos(), m.1 + r * from.sin()), (m.0 + r * to.cos(), m.1 + r * to.sin()));
            [at(p.0 - t * from.sin(), p.1 + t * from.cos()), at(e.0 + t * to.sin(), e.1 - t * to.cos()), at(e.0, e.1)]
        };
        let line = |a: Point, b: Point| {
            let part = |t: f64| at(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            [part(1.0 / 3.0), part(2.0 / 3.0), part(1.0)]
        };
        let (pi, turn) = (std::f64::consts::PI, std::f64::consts::FRAC_PI_2);
        let v = h.atan2(tip);
        let curves = vec![
            arc((tip, h), q, -turn, v - pi),
            arc((0.0, 0.0), r, v, turn),
            line((0.0, r), (back, r)),
            arc((back, 0.0), r, turn, pi),
            arc((back, 0.0), r, pi, 3.0 * turn),
            line((back, -r), (0.0, -r)),
            arc((0.0, 0.0), r, -turn, -v),
            arc((tip, -h), q, pi - v, turn),
        ];
        (at(tip, thick), curves)
    };
    [half(c, left, 1.0), half(d, right, -1.0)]
}

#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Source(ID2D1Geometry);
impl IGeometrySource2D_Impl for Source_Impl {}
impl IGeometrySource2DInterop_Impl for Source_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
    fn TryGetGeometryUsingFactory(&self, _: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}

/// `solid`: to be filled, so each half is closed and reaches a little over the seam.
fn path(gfx: &Gfx, lines: [Line; 2], solid: bool) -> Result<CompositionPath> {
    let v = |p: Point| Vector2 { X: p.0 as f32, Y: p.1 as f32 };
    unsafe {
        let g = gfx.factory.CreatePathGeometry()?;
        let sink = g.Open()?;
        sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        for ((from, curves), over) in lines.into_iter().zip([0.75, -0.75]) {
            let last = curves[curves.len() - 1][2];
            sink.BeginFigure(v(from), if solid { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
            for c in curves {
                sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(c[0]), point2: v(c[1]), point3: v(c[2]) });
            }
            if solid {
                sink.AddLine(v((last.0 + over, last.1)));
                sink.AddLine(v((from.0 + over, from.1)));
            }
            sink.EndFigure(if solid { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        }
        sink.Close()?;
        let source: IGeometrySource2D = Source(g.cast()?).into();
        CompositionPath::Create(&source)
    }
}

pub struct Liquid {
    /// Belongs below everything the two glasses hold.
    pub root: ContainerVisual,
    gfx: Rc<Gfx>,
    scale: f32,
    body: ContainerVisual,
    fills: [SpriteVisual; 2],
    /// The wallpaper lies still; everything else is as large as the two.
    still: bool,
    rim: ShapeVisual,
    clip: CompositionPathGeometry,
    line: CompositionPathGeometry,
    shades: [SpriteVisual; 2],
}

impl Liquid {
    /// Only what stands side by side and is equally tall can flow together.
    pub fn fits(a: &Glass, b: &Glass) -> bool {
        let now = Instant::now();
        let all = [a.shape(now), a.target(), b.shape(now), b.target()].map(|s| (s.rect.y, s.rect.h));
        all.iter().all(|s| (s.0 - all[0].0).abs() < 0.6 && (s.1 - all[0].1).abs() < 0.6)
    }
    /// Takes the place of both. The shadow of one may lie on the other piece, which it does not here: it
    /// changes over in `time`.
    pub fn new(gfx: &Rc<Gfx>, style: &GlassStyle, pal: &Palette, overlay: (f32, f32), scale: f32, (a, b): (&Glass, &Glass), time: Duration) -> Result<Liquid> {
        let c = &gfx.compositor;
        let size = Vector2 { X: overlay.0, Y: overlay.1 };
        let root = c.CreateContainerVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(size)?;
        let (clip, line) = (c.CreatePathGeometry()?, c.CreatePathGeometry()?);
        body.SetClip(&c.CreateGeometricClipWithGeometry(&clip)?)?;
        let fills = [c.CreateSpriteVisual()?, c.CreateSpriteVisual()?];
        let still = matches!(style.backdrop, crate::Backdrop::Wallpaper(_));
        fills[0].SetBrush(&style.behind(c, pal)?)?;
        fills[1].SetBrush(&style.tint(c, pal)?)?;
        if still {
            fills[0].SetSize(size)?;
        }
        for f in &fills {
            body.Children()?.InsertAtTop(f)?;
        }
        let rim = c.CreateShapeVisual()?;
        rim.SetSize(size)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        shape.SetStrokeBrush(&style.rim(c, pal)?)?;
        rim.Shapes()?.Append(&shape)?;
        let shades = [a.shade(style)?, b.shade(style)?];
        let kids = root.Children()?;
        for v in &shades {
            kids.InsertAtTop(v)?;
        }
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        if !time.is_zero() {
            shades.iter().try_for_each(|s| fade(s, Some(0.0), 1.0, time, Duration::ZERO))?;
        }
        a.bare(true, time)?;
        b.bare(true, time)?;
        Ok(Liquid { root, gfx: gfx.clone(), scale, body, fills, still, rim, clip, line, shades })
    }
    /// Go along with the two from now on. Returns when they are there.
    pub fn follow(&self, a: &Glass, b: &Glass) -> Result<Instant> {
        let now = Instant::now();
        let mut shapes = vec![];
        for i in 0..90 {
            let t = now + FRAME * i;
            shapes.push((a.shape(t).rect, b.shape(t).rect));
            if a.settled(t) && b.settled(t) {
                break;
            }
        }
        let left = shapes.iter().map(|s| s.0.x.min(s.1.x)).fold(f32::MAX, f32::min).floor() - 2.0;
        let right = shapes.iter().map(|s| s.0.right().max(s.1.right())).fold(f32::MIN, f32::max).ceil() + 2.0;
        let r = a.target().rect;
        for f in &self.fills[self.still as usize..] {
            f.SetOffset(windows_numerics::Vector3 { X: left, Y: r.y, Z: 0.0 })?;
            f.SetSize(Vector2 { X: right - left, Y: r.h })?;
        }
        let c = &self.gfx.compositor;
        let time = FRAME * (shapes.len() as u32 - 1).max(1);
        let even = c.CreateLinearEasingFunction()?;
        for (geo, inset) in [(&self.clip, 0.0), (&self.line, 0.5)] {
            let x = c.CreatePathKeyFrameAnimation()?;
            let last = (shapes.len() - 1).max(1) as f32;
            for (i, (a, b)) in shapes.iter().enumerate() {
                // The pair is as tall as it stands, whatever is left of an earlier movement.
                let (a, b) = (rect(a.x, r.y, a.w, r.h), rect(b.x, r.y, b.w, r.h));
                let p = path(&self.gfx, outline(a, b, self.scale, inset), inset == 0.0)?;
                if i == 0 {
                    geo.SetPath(&p)?;
                }
                x.InsertKeyFrameWithEasingFunction(i as f32 / last, &p, &even)?;
            }
            x.SetDuration(span(time))?;
            geo.StartAnimation(h!("Path"), &x)?;
        }
        Ok(now + time)
    }
    /// The glasses are themselves again. Only the shadows still take `time` to change over.
    pub fn end(&self, time: Duration) -> Result<()> {
        self.body.SetIsVisible(false)?;
        self.rim.SetIsVisible(false)?;
        self.shades.iter().try_for_each(|s| fade(s, None, 0.0, time, Duration::ZERO))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// How thick what is filled is between the two, and how far apart their tips are.
    fn neck(gap: f32) -> (f64, f64) {
        let [a, b] = outline(rect(0.0, 0.0, 200.0, 44.0), rect(200.0 + gap, 0.0, 110.0, 44.0), 1.0, 0.0);
        ((a.0 .1 - 22.0).abs() * 2.0, b.0 .0 - a.0 .0)
    }
    #[test]
    fn the_neck_gets_thinner_and_lets_go() {
        assert!((neck(-60.0).0 - 44.0).abs() < 0.01);
        let thick: Vec<f64> = (-44..=5).map(|g| neck(g as f32).0).collect();
        assert!(thick.windows(2).all(|w| w[1] <= w[0]), "{thick:?}");
        assert!(neck(0.0).0 > 15.0 && neck(5.0).0 < 20.0 && neck(6.0).0 == 0.0);
        // At rest nothing is left of it: each ends where the glass does.
        assert!((neck(8.0).1 - 8.0).abs() < 0.01);
    }
    #[test]
    fn the_outline_has_no_gaps_and_stays_in_place() {
        for gap in [-80.0, -44.0, -30.0, -3.0, 2.0, 5.4, 6.5, 8.0, 20.0] {
            let (a, b) = (rect(10.0, 5.0, 150.0, 44.0), rect(160.0 + gap, 5.0, 90.0, 44.0));
            for (from, curves) in outline(a, b, 1.0, 0.0).into_iter().chain(outline(b, a, 1.0, 0.5)) {
                let points: Vec<Point> = [from].into_iter().chain(curves.iter().flatten().copied()).collect();
                assert_eq!(curves.len(), 8);
                assert!(points.iter().all(|p| p.0.is_finite() && p.0 > 9.9 && p.0 < 250.1 + gap.max(0.0) as f64 && p.1 > 4.9 && p.1 < 49.1), "{gap} {points:?}");
                // What comes back is right above what went out.
                assert!((points[points.len() - 1].0 - from.0).abs() < 0.01, "{gap}");
            }
        }
    }
}
