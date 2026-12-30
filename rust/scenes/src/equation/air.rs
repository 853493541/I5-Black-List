//! What hangs in the air: symbols drifting up the sides on far and near layers, and chalk dust, some of it
//! close in front and out of focus.

use std::f64::consts::TAU;

use super::atlas::{Atlas, Tile};
use super::light::{blur, Image};
use super::play_times::{power, roll, smooth, some, stays};
use super::prim::{Frame, SYMBOL};
use super::sketch::centred;
use super::text::Fonts;
use super::{Equation, CHALK, INK, SYMBOLS};
use crate::draw::{win, Pt};
use crate::play::{Level, Play};

/// Side of a symbol's picture, in scene units.
const SIDE: f64 = 52.0;
/// The layers, far to near: size, speed, how far out of focus, brightness.
const LAYERS: [(f64, f64, f64, f64); 3] = [(0.62, 13.0, 0.55, 0.3), (0.95, 23.0, 0.0, 0.62), (1.6, 40.0, 1.0, 0.34)];

/// Each symbol once: red its chalk, green its glow, blue itself out of focus.
pub fn symbols(u: f64, fonts: &Fonts, atlas: &mut Atlas) -> Vec<Tile> {
    let n = (SIDE * u).round().max(8.0) as usize;
    let side = n as f64;
    SYMBOLS
        .iter()
        .map(|g| {
            let shape = centred(fonts, 30.0 * u, &g.to_string(), [0.0, 0.0, side, side]).raster(0.0, 0.0, n, n, 1.0);
            let (glow, soft) = (blur(&shape, n, n, 3.0 * u), blur(&shape, n, n, 1.9 * u));
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let rgba = (0..n * n).flat_map(|i| [byte(shape[i]), byte(glow[i]), byte(soft[i]), 0]).collect();
            atlas.add(&Image { w: n, h: n, rgba })
        })
        .collect()
}

/// The symbols of one play: any first half of them is spread out too. Dimmed where a formula or drawing is.
pub fn drift(e: &Equation, f: &mut Frame, t: f64, play: Play) {
    let u = e.u;
    let turn = roll(play.seed, 0, 30);
    for i in 0..some(play, 26) {
        let dice = |ask: u32| roll(play.seed, 300 + i, ask);
        let layer = [1, 0, 1, 2, 0, 1, 0][i % 7];
        let (size, speed, focus, bright) = LAYERS[layer];
        let size = SIDE * u * size * (0.88 + 0.24 * dice(1));
        // Down each side in even steps, a little off them; a third of them on the left, where there is more to read.
        let down = (i as f64 * 0.618_034 + turn + 0.05 * dice(2)).fract();
        let lane = if i % 3 == 0 { [0.014, 0.112] } else { [0.944, 0.99] };
        let lane = [lane[0] * e.width + size * 0.3, lane[1] * e.width - size * 0.3];
        let x = lane[0]
            + (lane[1] - lane[0]) * (i as f64 * 0.414_214 + 0.3 * dice(3) + turn).fract()
            + 5.0 * u * (t * 0.9 + TAU * dice(4)).sin();
        let y = (0.08 + 1.05 * down) * e.height - speed * u * t;
        let born = 0.2 + 1.1 * dice(5);
        let there = smooth(win(t, born, born + 0.7)) * stays(t);
        let twinkle = 0.72 + 0.28 * (t * 1.7 + TAU * dice(6)).sin();
        let clear = e
            .boxes
            .iter()
            .map(|b| ((x - b[0] - b[2] / 2.0).abs() - b[2] / 2.0).max((y - b[1] - b[3] / 2.0).abs() - b[3] / 2.0))
            .fold(f64::MAX, f64::min);
        let alpha = bright * there * twinkle * smooth((clear - size * 0.12) / (26.0 * u));
        if alpha > 0.01 {
            let glyph = (i * 4 + (turn * 9.0) as usize) % SYMBOLS.len();
            f.tile(
                SYMBOL,
                e.symbols[glyph],
                [x - size / 2.0, y - size / 2.0, size, size],
                [focus, 0.0, 0.0, 0.0],
                [(CHALK, alpha), (INK, 1.0)],
            );
        }
    }
}

/// How far a fleck is let near the names, the title and the button: the shader's `room`.
fn room(e: &Equation, p: Pt) -> f64 {
    let (w, h, gap) = (e.width, e.height, e.gap);
    let boxes = [
        [0.136 * w, 0.297 * h, 0.9365 * w, 0.82 * h],
        [0.395 * w, 0.07 * h, 0.668 * w, 0.31 * h],
        [gap[0], gap[1], gap[0] + gap[2], gap[1] + gap[3]],
    ];
    let away = |b: [f64; 4]| (b[0] - p[0]).max(p[0] - b[2]).max(0.0).hypot((b[1] - p[1]).max(p[1] - b[3]).max(0.0));
    boxes.into_iter().map(|b| smooth(away(b) / (118.0 * e.u))).product()
}

/// Fine dust drifting down the sides and through the heart's light, brighter the more light it is in.
pub fn dust(e: &Equation, f: &mut Frame, t: f64, play: Play) {
    let (u, (w, h)) = (e.u, (e.width, e.height));
    let heart = e.heart.middle;
    let shines = power(t);
    let there = smooth(win(t, 0.1, 0.9)) * stays(t);
    let light = |p: Pt| shines / (1.0 + ((p[0] - heart[0]).hypot(p[1] - heart[1]) / (190.0 * u)).powi(2));
    for i in 0..some(play, 84) {
        let dice = |ask: u32| roll(play.seed, 500 + i, ask);
        // Half round the heart, a quarter down each side.
        let (x, y) = match i % 4 {
            0 => (w * 0.13 * dice(1), h * dice(2)),
            1 => (w * (0.94 + 0.06 * dice(1)), h * dice(2)),
            _ => (heart[0] + (dice(1) - 0.5) * 520.0 * u, h * 0.3 * dice(2)),
        };
        let sway = (t * (0.6 + dice(3)) + TAU * dice(4)).sin();
        let p = [x + (9.0 * sway - 6.0 * t) * u, y + (4.0 + 9.0 * dice(5)) * t * u];
        let twinkle = 0.6 + 0.4 * (t * (1.5 + 2.0 * dice(6)) + TAU * dice(7)).sin();
        let bright = 0.2 + 1.1 * light(p);
        f.disc(
            p,
            (0.55 + 0.85 * dice(8) * dice(8)) * u,
            0.5,
            if i % 4 > 1 { "#ffe3ec" } else { INK },
            (bright * twinkle * there * room(e, p)).min(0.95),
        );
    }
    if play.level == Level::Light {
        return;
    }
    // Close in front of everything: a few large flecks, out of focus.
    for i in 0..9 {
        let dice = |ask: u32| roll(play.seed, 700 + i, ask);
        let x = if i % 3 == 0 { 0.012 + 0.1 * dice(1) } else { 0.83 + 0.16 * dice(1) } * w;
        let y = if i % 3 == 0 { h * (0.1 + 0.8 * dice(2)) } else { h * (0.02 + 0.25 * dice(2)) };
        let p = [x - 16.0 * u * t, y + (12.0 + 16.0 * dice(3)) * u * t];
        f.disc(p, (4.0 + 6.0 * dice(4)) * u, 0.75, "#ffd9e6", (0.05 + 0.3 * light(p)) * there * room(e, p));
    }
}
