//! The light that passes over 数学公式's marks now and then, and what 竖琴清风's (`lyre/sheen.rs`) is made with too.
//! Where each pixel lies on its shape and how much it catches is worked out once with the picture; a redraw only
//! walks the pixels the light is on.

use overlay::canvas::Canvas;
use overlay::paint::RectF;
use tiny_skia::Pixmap;

use super::super::light::rgb;
use super::super::{CHALK, INK};
use super::{CARD_PAD, CARD_TOP};

/// When the light passes: once from each beat of the scene, then calmly every few seconds.
pub struct Passes {
    pub beats: &'static [f64],
    /// Seconds a pass takes on a beat, and a calm one.
    pub take: f64,
    pub calm: f64,
    /// Seconds from one calm pass to the next.
    pub every: f64,
}

/// 数学公式's: the heart's climax.
pub const PASSES: Passes = Passes { beats: &[3.9], take: 1.7, calm: 2.2, every: 6.0 };
/// How strong a calm pass is beside one on a beat.
const CALM: f32 = 0.8;

impl Passes {
    /// How far the light is on its way (0..1) and how strong, or None between passes.
    pub fn at(&self, t: f64) -> Option<(f32, f32)> {
        let last = *self.beats.last()?;
        if t >= last + self.every {
            let k = (t - last).rem_euclid(self.every) / self.calm;
            return (k < 1.0).then_some((k as f32, CALM));
        }
        let beat = self.beats.iter().rev().find(|&&beat| t >= beat)?;
        let k = (t - beat) / self.take;
        (k < 1.0).then(|| ((1.0 - (1.0 - k).powf(1.3)) as f32, 1.0))
    }
}

/// A pixel the light reaches: where it is on the picture, how far along the light's way, how much it catches.
struct Spot {
    x: u16,
    y: u16,
    along: f32,
    catch: f32,
}

/// One material: its pixels in the order the light reaches them, half the light's width on it, the light's color.
struct Layer {
    spots: Vec<Spot>,
    half: f32,
    tint: [f32; 3],
}

/// The light over one mark's picture.
#[derive(Default)]
pub struct Sheen {
    layers: Vec<Layer>,
    from: f32,
    to: f32,
}

impl Sheen {
    /// A material of `still`: `spot` gives a pixel's place along the light's way and how much it catches (0..1).
    /// Pixels the picture leaves clear stay clear.
    pub fn with(mut self, still: &Pixmap, half: f64, tint: &str, spot: impl Fn(usize, usize) -> (f64, f64)) -> Sheen {
        let (w, half) = (still.width() as usize, half as f32);
        let mut spots = Vec::new();
        for (i, px) in still.pixels().iter().enumerate().filter(|(_, px)| px.alpha() > 0) {
            let (x, y) = (i % w, i / w);
            let (along, catch) = spot(x, y);
            let catch = catch.min(f64::from(px.alpha()) / 255.0 * 1.3) as f32;
            if catch > 0.003 {
                spots.push(Spot { x: x as u16, y: y as u16, along: along as f32, catch });
            }
        }
        spots.sort_by(|a, b| a.along.total_cmp(&b.along));
        if let (Some(first), Some(last)) = (spots.first(), spots.last()) {
            let (from, to) = (first.along - half, last.along + half);
            let empty = self.layers.is_empty();
            (self.from, self.to) = if empty { (from, to) } else { (self.from.min(from), self.to.max(to)) };
            self.layers.push(Layer { spots, half, tint: rgb(tint) });
        }
        self
    }

    /// The light `way` along (0..1), over the picture laid with its corner at (x, y) points.
    pub fn draw(&self, c: &mut Canvas, x: f64, y: f64, (way, strength): (f32, f32)) {
        let at = c.transform();
        let (left, top) = ((x as f32 * at.sx + at.tx).round() as i32, (y as f32 * at.sy + at.ty).round() as i32);
        let (w, h) = (c.pixmap.width() as i32, c.pixmap.height() as i32);
        let head = self.from + (self.to - self.from) * way;
        let clip = c.clip.as_ref().map(|mask| mask.data());
        let data = c.pixmap.data_mut();
        for layer in &self.layers {
            let first = layer.spots.partition_point(|s| s.along <= head - layer.half);
            let light = layer.tint.map(|v| v * 255.0);
            for s in layer.spots[first..].iter().take_while(|s| s.along < head + layer.half) {
                let (px, py) = (left + i32::from(s.x), top + i32::from(s.y));
                if px < 0 || py < 0 || px >= w || py >= h {
                    continue;
                }
                let i = (py * w + px) as usize;
                let off = (s.along - head) / layer.half;
                let near = 1.0 - off * off;
                let a = s.catch * strength * near * near * clip.map_or(1.0, |mask| f32::from(mask[i]) / 255.0);
                let d = &mut data[i * 4..i * 4 + 4];
                if d[3] == 0 {
                    continue;
                }
                for k in 0..3 {
                    d[k] = (light[k] * a + f32::from(d[k]) * (1.0 - a) + 0.5) as u8;
                }
                d[3] = (255.0 * a + f32::from(d[3]) * (1.0 - a) + 0.5) as u8;
            }
        }
    }
}

/// 0 below `a`, 1 above `b`, smooth between.
pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

pub fn bell(x: f64, wide: f64) -> f64 {
    (-(x / wide).powi(2)).exp()
}

/// How bright a picture's pixel is (0..1, as laid on black), 0 off the picture.
pub fn bright(still: &Pixmap, x: i64, y: i64) -> f64 {
    let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else { return 0.0 };
    let Some(p) = still.pixel(x, y) else { return 0.0 };
    (0.3 * f64::from(p.red()) + 0.59 * f64::from(p.green()) + 0.11 * f64::from(p.blue())) / 255.0
}

/// Which way the picture's relief rises at a pixel, its brightness taken as height.
pub fn slope(still: &Pixmap, x: usize, y: usize) -> (f64, f64) {
    let (x, y) = (x as i64, y as i64);
    (bright(still, x + 1, y) - bright(still, x - 1, y), bright(still, x, y + 1) - bright(still, x, y - 1))
}

/// WCAG's relative luminance of premultiplied bytes on black.
pub fn luminance(px: [f64; 3]) -> f64 {
    let [r, g, b] = px.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The most light that leaves the names on this pixel as readable: their contrast falls by 3 % at most.
fn quiet(still: &Pixmap, x: usize, y: usize, tint: [f32; 3]) -> f64 {
    let Some(p) = still.pixel(x as u32, y as u32) else { return 0.0 };
    let px = [p.red(), p.green(), p.blue()].map(|v| f64::from(v) / 255.0);
    let most = (luminance(px) + 0.05) * 1.03 - 0.05;
    let (mut low, mut high) = (0.0, 0.2);
    for _ in 0..10 {
        let a = (low + high) / 2.0;
        let lit = std::array::from_fn(|k| px[k] + (f64::from(tint[k]) - px[k]) * a);
        if luminance(lit) <= most { low = a } else { high = a }
    }
    low
}

/// `catch` where no name comes, held down inside `names` (left, top, right, bottom in points), softly at its edge.
pub fn hushed(still: &Pixmap, ratio: f64, names: [f64; 4], tint: &str) -> impl Fn(usize, usize, f64) -> f64 {
    let (still, tint) = (still.clone(), rgb(tint));
    move |x, y, catch| {
        let (px, py) = ((x as f64 + 0.5) / ratio, (y as f64 + 0.5) / ratio);
        let inside = (px - names[0]).min(names[2] - px).min(py - names[1]).min(names[3] - py);
        let open = smooth(0.0, 4.0, -inside);
        if open >= 1.0 {
            return catch;
        }
        let low = catch.min(quiet(&still, x, y, tint));
        low + (catch - low) * open
    }
}

/// How far round a rectangle's edge from its top left corner, the shorter way, the point nearest (x, y) is.
fn round_edge(x: f64, y: f64, w: f64, h: f64) -> f64 {
    let sides = [(y.abs(), x), (x.abs(), y), ((y - h).abs(), h + x), ((x - w).abs(), w + y)];
    let near = sides.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0.0, |side| side.1);
    near.clamp(0.0, w + h)
}

/// The ruler ring: the light runs both ways from the top left, up each tick as it comes to it, the chalk's glow
/// swelling under it.
pub fn ring(still: &Pixmap, cover: RectF, ratio: f64) -> Sheen {
    let (w, h) = (f64::from(cover.w) - 1.0, f64::from(cover.h) - 1.0);
    let spot = |x: usize, y: usize| {
        let (px, py) = ((x as f64 + 0.5) / ratio - 9.5, (y as f64 + 0.5) / ratio - 9.5);
        let climb = (-py).max(0.0) * 2.0;
        let chalk = bright(still, x as i64, y as i64);
        (round_edge(px, py, w, h) + climb, 0.7 * smooth(0.05, 0.75, chalk))
    };
    Sheen::default().with(still, (w + h) * 0.3, "#ffffff", spot)
}

/// How far round a dome (its lit side -1.57..1.57) a point at (x, y) of its radius lies: the light crosses it as a
/// crescent, bent as the dome is. Drawn in a little, so the crescents do not meet in a point on the rim.
pub fn round_dome(x: f64, y: f64) -> f64 {
    let (x, y) = (x * 0.86, y * 0.86);
    let (along, across) = (x * 0.94 + y * 0.34, y * 0.94 - x * 0.34);
    (along / (1.0 - across * across).max(0.02).sqrt()).clamp(-1.0, 1.0).asin()
}

/// The enamel dial: a soft crescent over the glaze, a crisp glint in it, the chalk rim and its ticks catching it.
pub fn badge(still: &Pixmap, side: f64, ratio: f64) -> Sheen {
    let radius = (side / 2.0 - 0.8) * ratio;
    let middle = (9.0 + side / 2.0) * ratio;
    let place = |x: usize, y: usize| ((x as f64 + 0.5 - middle) / radius, (y as f64 + 0.5 - middle) / radius);
    let glaze = |x: usize, y: usize| {
        let (lx, ly) = place(x, y);
        let edge = 1.0 - smooth(0.74, 0.84, lx.hypot(ly));
        (round_dome(lx, ly), edge * (0.1 + 0.3 * bell(ly + 0.42 - lx * 0.2, 0.4)))
    };
    let glint = |x: usize, y: usize| {
        let (lx, ly) = place(x, y);
        (round_dome(lx, ly), (1.0 - smooth(0.7, 0.8, lx.hypot(ly))) * 0.5 * bell(ly + 0.52 - lx * 0.2, 0.14))
    };
    let rim = |x: usize, y: usize| {
        let (lx, ly) = place(x, y);
        let d = lx.hypot(ly);
        let chalk = smooth(0.25, 0.7, bright(still, x as i64, y as i64));
        (round_dome(lx, ly), smooth(0.8, 0.84, d) * (0.12 + 0.8 * chalk) * (1.0 - smooth(1.02, 1.14, d)))
    };
    Sheen::default().with(still, 0.75, CHALK, glaze).with(still, 0.42, "#ffffff", glint).with(still, 0.85, "#ffffff", rim)
}

/// The paper: a broad faint light that shows its grain and grid, brighter on the chalk border and its ticks.
pub fn card(still: &Pixmap, rect: RectF, ratio: f64) -> Sheen {
    let (w, h) = (f64::from(rect.w), f64::from(rect.h));
    let pad = CARD_PAD.map(f64::from);
    let names = [pad[0], CARD_TOP + pad[1], w - pad[2], h - pad[3]];
    let hush = hushed(still, ratio, names, INK);
    let way = |x: usize, y: usize| (x as f64 * 0.94 + y as f64 * 0.34) / ratio;
    // How far inside the paper's edge a pixel is, in points.
    let edge = |x: usize, y: usize| {
        let (px, py) = ((x as f64 + 0.5) / ratio, (y as f64 + 0.5) / ratio - CARD_TOP);
        px.min(w - px).min(py).min(h - CARD_TOP - py)
    };
    let paper = |x: usize, y: usize| {
        let (sx, sy) = slope(still, x, y);
        let fibre = (0.6 - 6.0 * (sx * 0.94 + sy * 0.34)).clamp(0.2, 1.4);
        (way(x, y), hush(x, y, (0.04 + 0.2 * (1.0 - edge(x, y) / 12.0).clamp(0.0, 1.0).powi(2)) * fibre))
    };
    let rim = |x: usize, y: usize| {
        let chalk = smooth(0.3, 0.7, bright(still, x as i64, y as i64));
        (way(x, y), 0.8 * chalk * (1.0 - smooth(3.4, 4.4, edge(x, y))))
    };
    Sheen::default().with(still, (w * 0.28).max(30.0), INK, paper).with(still, (w * 0.22).max(24.0), "#ffffff", rim)
}

#[cfg(test)]
#[path = "sheen_checks.rs"]
pub mod checks;

#[cfg(test)]
mod tests {
    use super::super::{look, EquationMarks};
    use super::checks::Marks;
    use super::*;

    fn marks() -> Marks {
        let bare = overlay::Look { marks: Some(std::sync::Arc::new(EquationMarks::default())), ..look() };
        Marks { lit: look(), bare, passes: PASSES, pad: CARD_PAD.map(f64::from) }
    }

    #[test]
    fn the_light_passes_at_the_climax_then_calmly() {
        marks().passes_on_time();
    }

    #[test]
    fn the_light_runs_across_and_stays_on_the_marks() {
        marks().runs_across();
        marks().stays_inside();
    }

    #[test]
    fn names_stay_readable_under_the_light() {
        marks().names_stay_readable();
    }

    #[test]
    fn the_light_never_jumps() {
        marks().never_jumps();
    }

    #[test]
    #[ignore = "times a redraw; run alone, in release"]
    fn cost_of_a_redraw() {
        marks().cost();
    }

    #[test]
    #[ignore = "writes pictures to BLACKLIST_SHOTS"]
    fn shots() {
        marks().shots("equation");
    }
}
