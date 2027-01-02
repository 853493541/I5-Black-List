//! What hangs in the air: symbols drifting up the sides, and now and then one along the bottom, nearer and farther away.

use std::f64::consts::TAU;

use super::atlas::{Atlas, Tile};
use super::light::{blur, Image};
use super::play_times::{roll, smooth, some, stays};
use super::prim::{Frame, SYMBOL};
use super::sketch::centred;
use super::text::Fonts;
use super::{Equation, CHALK, INK, SYMBOLS};
use crate::draw::{ease_out, win};
use crate::play::Play;

/// Side of a symbol's picture, in scene units.
const SIDE: f64 = 44.0;

/// The symbols of seed 0: which, where at 0 s in shares of the stage, units a second up, size, where its twinkle starts,
/// when it comes.
type Symbol = (char, [f64; 2], f64, f64, f64, f64);
#[rustfmt::skip]
const DRIFT: [Symbol; 27] = [
    ('π', [0.0962, 0.2526], 33.3, 0.93, 6.24, 0.49),
    ('Δ', [0.9844, 0.3259], 26.1, 1.03, 1.95, 0.81),
    ('π', [0.9721, 0.7004], 22.8, 0.75, 6.19, 0.00),
    ('∞', [0.0252, 0.5476], 25.9, 0.80, 2.06, 0.39),
    ('π', [0.9703, 0.9979], 20.3, 0.91, 1.33, 0.41),
    ('√', [0.9630, 0.3849], 29.8, 0.86, 0.60, 0.53),
    ('θ', [0.0522, 1.0449], 32.9, 0.93, 3.23, 0.61),
    ('∂', [0.9839, 0.5702], 30.0, 0.93, 1.52, 1.06),
    ('∫', [0.9650, 0.3695], 33.2, 0.95, 2.61, 1.07),
    ('∞', [0.0170, 0.9301], 32.8, 0.80, 0.46, 0.24),
    ('∞', [0.9857, 0.2806], 31.6, 0.66, 6.06, 1.07),
    ('√', [0.9763, 0.6525], 31.4, 0.94, 2.90, 0.92),
    ('∞', [0.0150, 0.7156], 24.9, 1.00, 2.13, 0.10),
    ('√', [0.9743, 0.3916], 22.6, 1.03, 3.17, 0.92),
    ('∫', [0.9798, 0.7146], 23.3, 0.85, 4.78, 0.06),
    ('√', [0.0735, 0.9244], 32.9, 1.00, 5.77, 0.20),
    ('Σ', [0.9548, 0.2945], 23.5, 0.97, 4.96, 0.45),
    ('φ', [0.9866, 0.3462], 26.3, 0.82, 4.01, 0.08),
    ('Δ', [0.0813, 0.7216], 19.5, 0.94, 4.92, 0.32),
    ('θ', [0.9653, 0.5244], 33.5, 0.67, 1.16, 0.01),
    ('Σ', [0.9652, 0.5309], 22.5, 1.01, 3.77, 0.36),
    ('π', [0.0521, 0.3916], 20.5, 0.85, 0.33, 0.70),
    // Along the bottom, where the sheet runs on under the button.
    ('φ', [0.2310, 1.0600], 24.0, 0.84, 0.40, 0.30),
    ('θ', [0.5520, 1.0700], 20.0, 0.78, 2.20, 1.10),
    ('∂', [0.6460, 1.0300], 26.0, 0.92, 5.10, 0.50),
    ('π', [0.4030, 1.1200], 23.0, 0.88, 1.30, 1.60),
    ('√', [0.3120, 1.0000], 17.0, 0.70, 3.90, 0.20),
];

/// Each symbol once: red its chalk, green its glow, blue itself out of focus.
pub fn symbols(u: f64, fonts: &Fonts, atlas: &mut Atlas) -> Vec<Tile> {
    let n = (SIDE * u).round().max(8.0) as usize;
    let side = n as f64;
    SYMBOLS
        .iter()
        .map(|g| {
            let shape = centred(fonts, 30.0 * u, &g.to_string(), [0.0, 0.0, side, side]).raster(0.0, 0.0, n, n, 1.0);
            let (glow, soft) = (blur(&shape, n, n, 2.5 * u), blur(&shape, n, n, 1.1 * u));
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let rgba = (0..n * n).flat_map(|i| [byte(shape[i]), byte(glow[i]), byte(soft[i]), 0]).collect();
            atlas.add(&Image { w: n, h: n, rgba })
        })
        .collect()
}

/// The symbols of one play, the larger the nearer: brighter, sharper, quicker. Dimmed where a formula or drawing is.
pub fn drift(e: &Equation, f: &mut Frame, t: f64, play: Play) {
    let u = e.u;
    for i in 0..some(play, DRIFT.len()) {
        // Any first half of them is spread out too.
        let i = i * 10 % DRIFT.len();
        let (glyph, [x, y], speed, size, phase, born) = DRIFT[i];
        // Another play has them a little aside, higher or lower, and takes other ones.
        let dice = |ask: u32| if play.seed == 0 { 0.0 } else { roll(play.seed, 300 + i, ask) };
        let x = x * e.width + 14.0 * u * (dice(1) - dice(2));
        let y = (y + 0.16 * (dice(3) - dice(4))) * e.height - speed * u * t;
        let which = SYMBOLS.iter().position(|&g| g == glyph).unwrap_or(0) + (dice(5) * 9.0) as usize;
        let near = ((size - 0.66) / 0.37).clamp(0.0, 1.0);
        let side = SIDE * u * size;
        let there = ease_out(win(t, born, born + 0.6)) * ease_out(win(t, 0.2, 1.0)) * stays(t);
        let twinkle = 0.62 + 0.38 * (t * 2.3 + phase + TAU * dice(6)).sin();
        let clear = e
            .boxes
            .iter()
            .map(|b| ((x - b[0] - b[2] / 2.0).abs() - b[2] / 2.0).max((y - b[1] - b[3] / 2.0).abs() - b[3] / 2.0))
            .fold(f64::MAX, f64::min);
        let alpha = (0.34 + 0.2 * near) * there * twinkle * smooth(clear / (24.0 * u));
        if alpha > 0.01 {
            f.tile(
                SYMBOL,
                e.symbols[which % SYMBOLS.len()],
                [x - side / 2.0, y - side / 2.0, side, side],
                [0.7 * (1.0 - near), 0.0, 0.0, 0.0],
                [(CHALK, alpha), (INK, 1.0)],
            );
        }
    }
}
