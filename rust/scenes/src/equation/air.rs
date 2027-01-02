//! What hangs in the air: symbols drifting up the sides, and now and then one along the bottom, nearer and farther away.

use std::f64::consts::TAU;

use super::atlas::{Atlas, Tile};
use super::light::{blur, Image};
use super::play_times::{roll, smooth, some, stays};
use super::prim::{Frame, SYMBOL};
use super::sketch::centred;
use super::text::Fonts;
use super::{Equation, CHALK, DURATION, INK, SYMBOLS};
use crate::draw::{ease_out, win};
use crate::play::Play;

/// Side of a symbol's picture, in scene units.
const SIDE: f64 = 44.0;

/// The symbols of seed 0, v1.0.1's own on a whole screen: which, where at 0 s in shares of the stage, units a second up,
/// size, where its twinkle starts, when it comes.
type Symbol = (char, [f64; 2], f64, f64, f64, f64);
#[rustfmt::skip]
const DRIFT: [Symbol; 25] = [
    ('∫', [0.0984, 0.5593], 33.3, 1.07, 0.89, 0.74),
    ('∫', [0.9596, 0.5897], 25.5, 0.68, 4.64, 0.62),
    ('∂', [0.9554, 0.4639], 30.4, 0.74, 6.09, 0.13),
    ('√', [0.0144, 0.6534], 32.2, 0.83, 5.99, 0.14),
    ('∞', [0.9750, 0.9535], 23.8, 0.89, 2.26, 0.91),
    ('∂', [0.9728, 0.5828], 32.2, 0.63, 0.86, 1.07),
    ('Σ', [0.0206, 0.7396], 18.2, 0.81, 0.24, 1.02),
    ('∫', [0.9562, 0.9651], 28.8, 0.72, 4.34, 1.08),
    ('φ', [0.9559, 0.8665], 18.5, 0.68, 5.18, 0.62),
    ('Σ', [0.0721, 0.9232], 22.0, 0.69, 1.82, 1.04),
    ('∫', [0.9701, 0.8677], 23.5, 0.97, 4.94, 0.61),
    ('∂', [0.9709, 0.8089], 30.2, 1.02, 5.83, 0.97),
    ('∞', [0.0929, 0.5486], 22.7, 1.06, 4.57, 0.10),
    ('∫', [0.9706, 0.8487], 30.6, 0.79, 6.03, 0.81),
    ('Δ', [0.9660, 0.6183], 20.1, 0.96, 1.37, 0.90),
    ('Σ', [0.0639, 0.3836], 31.0, 0.61, 3.68, 0.37),
    ('π', [0.9644, 0.3606], 20.9, 0.61, 2.30, 0.09),
    ('∞', [0.9536, 0.4881], 25.3, 0.61, 1.24, 1.10),
    ('Δ', [0.0599, 0.7139], 31.3, 1.04, 0.71, 0.67),
    ('∂', [0.9701, 0.4510], 20.6, 0.67, 4.67, 0.36),
    ('∂', [0.9602, 0.9340], 23.4, 0.80, 3.22, 0.57),
    ('θ', [0.0135, 1.0327], 22.9, 0.74, 1.75, 0.79),
    // Along the bottom, where the sheet runs on under the button.
    ('φ', [0.2310, 1.0600], 24.0, 0.84, 0.40, 0.30),
    ('∂', [0.6460, 1.0300], 26.0, 0.78, 5.10, 0.50),
    ('π', [0.4030, 1.1200], 23.0, 0.70, 1.30, 1.60),
];

/// A symbol's picture, and how far its letter reaches from the middle, across and down, at size 1.
pub struct Picture {
    pub tile: Tile,
    pub half: [f64; 2],
}

/// Each symbol once: red its chalk, green its glow, blue itself out of focus.
pub fn symbols(u: f64, fonts: &Fonts, atlas: &mut Atlas) -> Vec<Picture> {
    let n = (SIDE * u).round().max(8.0) as usize;
    let side = n as f64;
    SYMBOLS
        .iter()
        .map(|g| {
            let outline = centred(fonts, 30.0 * u, &g.to_string(), [0.0, 0.0, side, side]);
            let [x, y, w, h] = outline.rect();
            let half = [f64::max(side / 2.0 - x, x + w - side / 2.0), f64::max(side / 2.0 - y, y + h - side / 2.0)];
            let shape = outline.raster(0.0, 0.0, n, n, 1.0);
            let (glow, soft) = (blur(&shape, n, n, 2.5 * u), blur(&shape, n, n, 1.1 * u));
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let rgba = (0..n * n).flat_map(|i| [byte(shape[i]), byte(glow[i]), byte(soft[i]), 0]).collect();
            Picture { tile: atlas.add(&Image { w: n, h: n, rgba }), half }
        })
        .collect()
}

/// A symbol on its way up: which picture, its middle at 0 s, how fast it rises, its size, twinkle and when it comes.
struct Floating {
    which: usize,
    at: [f64; 2],
    speed: f64,
    size: f64,
    phase: f64,
    born: f64,
}

impl Floating {
    /// Whether the two ever come over each other, or closer than a little gap.
    fn meets(&self, other: &Self, e: &Equation) -> bool {
        let half = |s: &Self, i: usize| e.symbols[s.which].half[i] * s.size;
        let reach = |i: usize| half(self, i) + half(other, i) + 5.0 * e.u;
        if (self.at[0] - other.at[0]).abs() >= reach(0) {
            return false;
        }
        let apart = |t: f64| self.at[1] - other.at[1] - (self.speed - other.speed) * t;
        let (first, last) = (apart(self.born.max(other.born)), apart(DURATION));
        first * last <= 0.0 || first.abs().min(last.abs()) < reach(1)
    }
}

/// The symbols of a play, each with its place in the table. One that would come over another is put elsewhere in its own
/// strip, at a pace more like the others'; the few that find no room stay away.
fn floating(e: &Equation, seed: u32) -> Vec<(usize, Floating)> {
    let mut out: Vec<(usize, Floating)> = Vec::new();
    for (i, &(glyph, [x, y], speed, size, phase, born)) in DRIFT.iter().enumerate() {
        // Another play has them a little aside, higher or lower, and takes other ones.
        let dice = |ask: u32| if seed == 0 { 0.0 } else { roll(seed, 300 + i, ask) };
        let which = SYMBOLS.iter().position(|&g| g == glyph).unwrap_or(0) + (dice(5) * 9.0) as usize;
        let at = [x * e.width + 14.0 * e.u * (dice(1) - dice(2)), (y + 0.16 * (dice(3) - dice(4))) * e.height];
        let strip = match x {
            x if x < 0.11 => [0.012, 0.1],
            x if x > 0.9 => [0.952, 0.986],
            _ => [0.2, 0.7],
        };
        let other = |n: u32| {
            let (far, near) = (roll(seed, 300 + i, 100 + 2 * n), roll(seed, 300 + i, 101 + 2 * n));
            let k = f64::from(n) / 60.0;
            let y = (y + (near - 0.5) * (0.2 + 1.2 * k)).clamp(0.25, 1.12);
            let at = [(strip[0] + (strip[1] - strip[0]) * far) * e.width, y * e.height];
            (at, speed + (26.0 - speed) * (2.0 * k).min(1.0))
        };
        let place = (0..60).map(|n| if n == 0 { (at, speed) } else { other(n) });
        let put = |(at, speed): ([f64; 2], f64)| {
            Floating { which: which % SYMBOLS.len(), at, speed: speed * e.u, size, phase: phase + TAU * dice(6), born }
        };
        out.extend(place.map(put).find(|new| out.iter().all(|(_, old)| !new.meets(old, e))).map(|new| (i, new)));
    }
    out
}

/// The symbols of one play, the larger the nearer: brighter, sharper, quicker. Dimmed where a formula or drawing is.
pub fn drift(e: &Equation, f: &mut Frame, t: f64, play: Play) {
    let u = e.u;
    // Any first half of the table is spread out too.
    let shown = |i: usize| i * 2 % DRIFT.len() < some(play, DRIFT.len());
    for (_, s) in floating(e, play.seed).iter().filter(|(i, _)| shown(*i)) {
        let [x, y] = [s.at[0], s.at[1] - s.speed * t];
        let near = ((s.size - 0.61) / 0.45).clamp(0.0, 1.0);
        let there = ease_out(win(t, s.born, s.born + 0.6)) * ease_out(win(t, 0.2, 1.0)) * stays(t);
        let twinkle = 0.55 + 0.45 * (t * 2.3 + s.phase).sin();
        // The boxes stand 14 points off what is in them.
        let half = e.symbols[s.which].half.map(|h| h * s.size - 14.0 * u);
        let clear = e
            .boxes
            .iter()
            .map(|b| {
                let off = [x - b[0] - b[2] / 2.0, y - b[1] - b[3] / 2.0].map(f64::abs);
                f64::max(off[0] - b[2] / 2.0 - half[0].max(0.0), off[1] - b[3] / 2.0 - half[1].max(0.0))
            })
            .fold(f64::MAX, f64::min);
        let alpha = (0.42 + 0.1 * near) * there * twinkle * smooth(clear / (24.0 * u));
        if alpha > 0.01 {
            let side = SIDE * u * s.size;
            f.tile(
                SYMBOL,
                e.symbols[s.which].tile,
                [x - side / 2.0, y - side / 2.0, side, side],
                [0.7 * (1.0 - near), 0.0, 0.0, 0.0],
                [(CHALK, alpha), (INK, 1.0)],
            );
        }
    }
}
