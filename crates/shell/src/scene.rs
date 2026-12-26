//! What the panel is made of while the song has all of it: the cover from edge to edge, which melts into
//! a blurred copy of itself. The text lies on that copy, so wherever it could not be read, the copy gives way.
use crate::views::home::{FOOT, W};
use smooth_compose::Bitmap;
use smooth_core::color::{Color, Palette};
use smooth_platform::image::Pixels;
use std::rc::Rc;

/// The time lies on the cover itself, this far down.
const HEAD: f32 = 46.0;
/// How long the cover takes to melt.
const MELT: f32 = 112.0;
/// How wide the blurred copy is, in pixels.
const COPY: u32 = 48;

pub struct Scene {
    /// The cover, transparent towards the title.
    pub art: Rc<Bitmap>,
    /// The blurred copy, as large as the panel.
    pub back: Rc<Bitmap>,
    /// The colour of all of it; decides about black or white ink.
    pub mean: Color,
}

/// Height by width as it is shown: covers are square, the pictures of videos are wide, anything beyond is cut.
pub fn ratio(p: &Pixels) -> f32 {
    (p.h as f32 / p.w.max(1) as f32).clamp(9.0 / 16.0, 1.0)
}
/// How tall the panel is with this cover.
pub fn height(p: Option<&Pixels>) -> f32 {
    // The title sits just above the lower edge of a wide picture, and further up on a square one.
    let square = p.map_or(0.0, |p| (ratio(p) - 9.0 / 16.0) / (7.0 / 16.0));
    (FOOT + 243.0 + 120.0 * square).round()
}

fn colour(p: &[u8; 4]) -> Color {
    Color { r: p[2] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[0] as f32 / 255.0, a: 1.0 }
}
fn bytes(c: Color) -> [u8; 4] {
    [c.b, c.g, c.r, 1.0].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

impl Scene {
    pub fn new(p: &Pixels) -> Scene {
        let (art, back, mean) = make(p);
        let up = |p: Pixels| Bitmap::new(p.w, p.h, p.bgra);
        Scene { art: up(art), back: up(back), mean }
    }
}

fn make(p: &Pixels) -> (Pixels, Pixels, Color) {
    // The part that is shown.
    let tall = ((p.w as f32 * ratio(p)).round() as u32).clamp(1, p.h.max(1));
    let wide = ((tall as f32 / ratio(p)).round() as u32).clamp(1, p.w.max(1));
    let (x0, y0) = ((p.w - wide) / 2, (p.h - tall) / 2);
    let mut art = Pixels { w: wide, h: tall, bgra: (y0..y0 + tall).flat_map(|y| &p.bgra[((y * p.w + x0) * 4) as usize..((y * p.w + x0 + wide) * 4) as usize]).copied().collect() };

    let small = art.shrink(COPY, (COPY as f32 * ratio(p)).round() as u32);
    let (w, h) = (small.w as usize, small.h as usize);
    let title = height(Some(p)) - FOOT;
    let rows = (w as f32 * (title + FOOT) / W).round() as usize;
    // Below the cover it goes on as its own reflection.
    let row = |y: usize| if y < h { y } else { (2 * h - 1).saturating_sub(y) };
    let mut back = Pixels { w: small.w, h: rows as u32, bgra: (0..rows).flat_map(|y| &small.bgra[row(y) * w * 4..][..w * 4]).copied().collect() };
    back.blur((w / 12).max(1));
    let n = (w * rows).max(1) as f32;
    let sum = back.bgra.as_chunks::<4>().0.iter().map(colour).fold([0f32; 3], |s, c| [s[0] + c.r, s[1] + c.g, s[2] + c.b]);
    let mean = Color { r: sum[0] / n, g: sum[1] / n, b: sum[2] / n, a: 1.0 };
    let ink = Palette::new(true, Color::WHITE, 0.7).on(mean).text;
    let away = if ink == Color::WHITE { Color::BLACK } else { Color::WHITE };
    for q in back.bgra.as_chunks_mut::<4>().0 {
        let c = colour(q);
        // Blurring takes the life out of colours; put some back.
        let grey = 0.3 * c.r + 0.59 * c.g + 0.11 * c.b;
        let [r, g, b] = [c.r, c.g, c.b].map(|v| (grey + (v - grey) * 1.4).clamp(0.0, 1.0));
        let c = Color { r, g, b, a: 1.0 };
        *q = bytes(c.mix(away, c.yield_to(ink, Palette::DIM)));
    }

    // Under the time the cover is shaded, only as much as it needs.
    let unit = W / wide as f32;
    let band = (HEAD / W * w as f32).ceil() as usize * w * 4;
    let shade = small.bgra[..band.min(small.bgra.len())].as_chunks::<4>().0.iter().map(|q| colour(q).yield_to(ink, 1.0)).fold(0.0, f32::max);
    let to = away.r * 255.0;
    for (y, line) in art.bgra.chunks_exact_mut(wide as usize * 4).enumerate() {
        let y = y as f32 * unit;
        let ease = |t: f32| t.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * t.clamp(0.0, 1.0));
        let (dark, left) = (shade * (1.0 - ease((y - HEAD) / 60.0)), ease((title - 4.0 - y) / MELT));
        if dark == 0.0 && left == 1.0 {
            continue;
        }
        for q in line.as_chunks_mut::<4>().0 {
            let a = q[3] as f32 / 255.0;
            q[..3].iter_mut().for_each(|v| *v = ((*v as f32 + (to * a - *v as f32) * dark) * left) as u8);
            q[3] = (q[3] as f32 * left) as u8;
        }
    }
    (art, back, mean)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32, f: impl Fn(u32, u32) -> u32) -> Pixels {
        Pixels { w, h, bgra: (0..w * h).flat_map(|i| (f(i % w, i / w) | 0xff000000).to_le_bytes()).collect() }
    }

    #[test]
    fn text_can_be_read_on_every_scene() {
        let looks: [fn(u32, u32) -> u32; 7] = [
            |_, _| 0xffffff,
            |_, _| 0,
            |_, _| 0xffd400,
            |x, _| if x < 75 { 0xffffff } else { 0x101010 },
            |_, y| if y < 20 { 0xffffff } else { 0x1a2050 },
            |x, y| if (x / 9 + y / 9) % 2 == 0 { 0xff2020 } else { 0x20ffff },
            |x, y| (x * 255 / 150) << 16 | (y * 255 / 150).min(255) << 8 | 0x80,
        ];
        for (n, f) in looks.into_iter().enumerate() {
            for (w, h) in [(150, 84), (150, 150), (90, 150), (300, 60), (1, 1), (7, 5)] {
                let p = picture(w, h, f);
                let (art, back, mean) = make(&p);
                let ink = Palette::new(true, Color::WHITE, 0.7).on(mean).text;
                for q in back.bgra.as_chunks::<4>().0 {
                    let c = colour(q);
                    assert!(c.mix(ink, Palette::DIM).contrast(c) >= 4.5, "{n} {w}x{h}: {}", c.hex());
                }
                // Nothing of the cover itself is left where the title is.
                let title = ((height(Some(&p)) - FOOT) / W * art.w as f32).ceil() as usize;
                assert!(art.bgra.chunks_exact(art.w as usize * 4).skip(title).flatten().all(|v| *v == 0), "{n} {w}x{h}");
                // The time can be read on the cover.
                let top = art.shrink(COPY, (COPY as f32 * ratio(&p)) as u32);
                for q in top.bgra[..(top.w * (top.w * 40 / W as u32) * 4) as usize].as_chunks::<4>().0 {
                    assert!(colour(q).contrast(ink) >= 4.3, "{n} {w}x{h}: {}", colour(q).hex());
                }
            }
        }
    }
    #[test]
    fn the_panel_fits_the_cover() {
        let of = |w, h| height(Some(&picture(w, h, |_, _| 0)));
        assert_eq!((of(150, 84), of(640, 640), of(300, 900)), (398.0, 518.0, 518.0));
        assert_eq!(height(None), 398.0);
    }
}
