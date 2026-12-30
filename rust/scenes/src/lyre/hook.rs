//! 竖琴清风's own marks (ring, badge, card, lead) for the overlay: `marks`'s pictures, made once per size and
//! sharpness, laid into the overlay's canvas with the soft dots of the ring's shimmer, and the light that passes over
//! them (`sheen`).

use std::sync::Arc;

use overlay::canvas::Canvas;
use overlay::paint::RectF;
use overlay::{Look, MarkHook};
use tiny_skia::{Color, FilterQuality, GradientStop, IntSize, PathBuilder, Pixmap, PixmapPaint, Point, RadialGradient, SpreadMode, Transform};

use super::img::Pic;
use super::marks::{badge_art, card_art, lead, ring_art, ring_shimmer};
use super::{ANEMO, CARD_TOP, LOOK, MARKS_ANIMATED};
use crate::marks_kit::Made;
use sheen::{Passes, Sheen};

#[path = "sheen.rs"]
mod sheen;

/// A cached picture: where it goes (points; the ring's reaches past its cover), its pixels, the ring's run, and the
/// light over it.
struct Art {
    area: [f64; 4],
    pm: Pixmap,
    pts: Vec<[f64; 2]>,
    s: Vec<f64>,
    sheen: Sheen,
}

#[derive(Default)]
pub struct LyreMarks {
    made: Made<Art>,
    /// When the light passes; never without.
    passes: Option<Passes>,
}

/// The overlay's look for 竖琴清风; its marks drawn by `LyreMarks`.
pub fn look() -> Look {
    Look {
        key: "lyre",
        glow: LOOK.glow,
        rim: LOOK.rim,
        band: LOOK.band,
        card: LOOK.card,
        edge: LOOK.edge,
        ink: LOOK.ink,
        flowers: LOOK.flowers,
        disc: LOOK.disc,
        heart: LOOK.heart,
        deep: LOOK.deep,
        deep_glow: LOOK.deep_glow,
        marks: Some(Arc::new(LyreMarks { passes: Some(sheen::PASSES), ..LyreMarks::default() })),
    }
}

pub fn pixmap(pic: &Pic) -> Option<Pixmap> {
    let size = IntSize::from_wh(pic.w as u32, pic.h as u32)?;
    Pixmap::from_vec(pic.px.iter().flatten().copied().collect(), size)
}

/// Device pixels a point where the canvas draws.
fn sharpness(c: &Canvas) -> f64 {
    let t = c.transform();
    (f64::from(t.sx.hypot(t.ky)) * 100.0).round() / 100.0
}

fn r1(v: f32) -> f64 {
    (f64::from(v) * 10.0).round() / 10.0
}

/// drawImage(rect, image), smooth, at an opacity.
fn lay(c: &mut Canvas, rect: [f64; 4], pm: &Pixmap, opacity: f32) {
    let (sx, sy) = (rect[2] / f64::from(pm.width()), rect[3] / f64::from(pm.height()));
    let at = Transform::from_row(sx as f32, 0.0, 0.0, sy as f32, rect[0] as f32, rect[1] as f32).post_concat(c.transform());
    let paint = PixmapPaint { opacity, quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    c.pixmap.draw_pixmap(0, 0, pm.as_ref(), &paint, at, c.clip.as_ref());
}

/// A radial glow, alpha at the middle, 0.35 of it a third of the way out, none at the edge.
pub fn soft_dot(c: &mut Canvas, x: f64, y: f64, r: f64, color: &str, alpha: f64) {
    if alpha <= 0.01 || r <= 0.2 {
        return;
    }
    let [cr, cg, cb] = crate::draw::hex(color);
    let a = alpha.clamp(0.0, 1.0) as f32;
    let at = |k: f32| Color::from_rgba(cr, cg, cb, k).unwrap_or(Color::TRANSPARENT);
    let stops = vec![GradientStop::new(0.0, at(a)), GradientStop::new(0.35, at(a * 0.35)), GradientStop::new(1.0, at(0.0))];
    let centre = Point::from_xy(x as f32, y as f32);
    let Some(shader) = RadialGradient::new(centre, centre, r as f32, stops, SpreadMode::Pad, Transform::identity()) else { return };
    let Some(path) = PathBuilder::from_circle(x as f32, y as f32, r as f32) else { return };
    c.fill(&path, shader);
}

impl LyreMarks {
    /// The light over a picture laid at (x, y), when one passes.
    fn shine(&self, c: &mut Canvas, art: &Art, x: f64, y: f64, t: f32) {
        if let Some(pass) = self.passes.as_ref().and_then(|passes| passes.at(f64::from(t))) {
            art.sheen.draw(c, x, y, pass);
        }
    }
}

impl MarkHook for LyreMarks {
    fn ring(&self, c: &mut Canvas, cover: RectF, t: f32) -> bool {
        let scale = sharpness(c);
        let rect = [f64::from(cover.x), f64::from(cover.y), f64::from(cover.w), f64::from(cover.h)];
        let key = format!("ring {} {} {} {} {scale}", r1(cover.x), r1(cover.y), r1(cover.w), r1(cover.h));
        let Some(art) = self.made.get(key, || {
            let (area, pic, pts, s) = ring_art(rect, scale);
            let pm = pixmap(&pic)?;
            let sheen = sheen::ring(&pm, area, &pts, &s, scale);
            Some(Art { area, pm, pts, s, sheen })
        }) else {
            return false;
        };
        let (opacity, dots) = ring_shimmer(&art.pts, &art.s, f64::from(t));
        lay(c, art.area, &art.pm, opacity as f32);
        self.shine(c, &art, art.area[0], art.area[1], t);
        for (x, y, r, color, alpha) in dots {
            soft_dot(c, x, y, r, color, alpha);
        }
        true
    }

    fn badge(&self, c: &mut Canvas, b: RectF, t: f32) -> bool {
        let scale = sharpness(c);
        let (w, h) = (f64::from(b.w), f64::from(b.h));
        let key = format!("badge {} {} {scale}", r1(b.w), r1(b.h));
        let Some(art) = self.made.get(key, || {
            let pm = pixmap(&badge_art(w, h, scale))?;
            let sheen = sheen::badge(&pm, w, h, scale);
            Some(Art { area: [0.0; 4], pm, pts: Vec::new(), s: Vec::new(), sheen })
        }) else {
            return false;
        };
        let since = f64::from(t).rem_euclid(3.2);
        let swell = (1.0 - (-since / 0.05).exp()) * (-since * 2.2).exp();
        let (cx, cy) = (f64::from(b.x) + w / 2.0, f64::from(b.y) + h / 2.0);
        soft_dot(c, cx, cy, w.min(h) * 0.375 * 1.35, ANEMO, 0.18 + 0.3 * swell);
        lay(c, [f64::from(b.x), f64::from(b.y), w, h], &art.pm, 1.0);
        self.shine(c, &art, f64::from(b.x), f64::from(b.y), t);
        true
    }

    fn card(&self, c: &mut Canvas, r: RectF, t: f32) -> bool {
        let scale = sharpness(c);
        let rect = [f64::from(r.x), f64::from(r.y), f64::from(r.w), f64::from(r.h)];
        let key = format!("card {} {} {scale}", r1(r.w), r1(r.h));
        let Some(art) = self.made.get(key, || {
            let pm = pixmap(&card_art(rect, scale))?;
            let sheen = sheen::card(&pm, rect[2], rect[3], scale);
            Some(Art { area: [0.0; 4], pm, pts: Vec::new(), s: Vec::new(), sheen })
        }) else {
            return false;
        };
        lay(c, rect, &art.pm, 1.0);
        self.shine(c, &art, rect[0], rect[1], t);
        true
    }

    fn draws_card(&self) -> bool {
        true
    }

    /// A feather or a maple leaf, `size` pixels across (drawn unscaled by the overlay), from a picture
    /// made at three pixels a point.
    fn lead(&self, size: f32, index: usize) -> Option<Option<Pixmap>> {
        let big = pixmap(&lead(f64::from(size), index))?;
        let n = size.ceil().max(1.0) as u32;
        let mut out = Pixmap::new(n, n)?;
        let k = size / big.width() as f32;
        let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
        out.draw_pixmap(0, 0, big.as_ref(), &paint, Transform::from_scale(k, k), None);
        Some(Some(out))
    }

    fn card_top(&self) -> Option<i32> {
        Some(CARD_TOP as i32)
    }

    fn animated(&self) -> bool {
        MARKS_ANIMATED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(c: &Canvas) -> usize {
        c.pixmap.pixels().iter().filter(|p| p.alpha() > 0).count()
    }

    #[test]
    fn the_overlay_gets_lyres_own_marks() {
        let look = look();
        let hook = look.marks.clone().expect("lyre draws its marks");
        let mut c = Canvas::new(400, 200, 1.5);
        assert!(hook.ring(&mut c, RectF::new(40.0, 40.0, 160.0, 50.0), 1.0));
        let ring = shown(&c);
        assert!(ring > 2000, "{ring}");
        assert!(hook.badge(&mut c, RectF::new(260.0, 30.0, 48.0, 48.0), 0.5));
        assert!(hook.card(&mut c, RectF::new(40.0, 110.0, 200.0, 70.0), 0.0));
        assert!(shown(&c) > ring + 5000);
        // made once per size and sharpness
        assert!(hook.ring(&mut c, RectF::new(40.0, 40.0, 160.0, 50.0), 2.0));
        assert_eq!(hook.lead(27.0, 1).flatten().map(|p| (p.width(), p.height())), Some((27, 27)));
        assert!(hook.animated() && hook.draws_card());
    }
}
