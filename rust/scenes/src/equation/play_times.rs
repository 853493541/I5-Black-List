//! When things happen. The tune swells to about 1.5 s, dips at 3.0-3.4 s and swells again to about 3.9 s:
//! everything is written by the dip, the heart closes and lights up into the second swell, then it all crumbles.

use crate::draw::{ease_in, ease_out, win};
use crate::play::Play;

/// The heart is at its brightest.
pub const CLIMAX: f64 = 3.9;
/// The heart's circles start and close its line.
pub const LAP: (f64, f64) = (0.6, 3.42);
/// How long a formula takes to crumble.
pub const CRUMBLE: f64 = 0.56;
pub const FORMULAS: usize = 9;
/// Places in the list of formulas.
pub const EULER: usize = 3;
pub const GAUSS: usize = 4;
pub const LIMIT: usize = 7;
pub const NAME: usize = 8;

/// 0..1, the same for the same play, thing and question.
pub fn roll(seed: u32, thing: usize, ask: u32) -> f64 {
    let mut h = seed ^ (thing as u32).wrapping_mul(0x9E37_79B1) ^ ask.wrapping_mul(0x85EB_CA77);
    for k in [0x7FEB_352D_u32, 0x846C_A68B] {
        h = (h ^ (h >> 15)).wrapping_add(0x6D2B_79F5).wrapping_mul(k);
    }
    f64::from(h ^ (h >> 16)) / 4_294_967_296.0
}

/// Slow at both ends.
pub fn smooth(k: f64) -> f64 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// A hand's pace: nearly even, easing at both ends.
pub fn hand(k: f64) -> f64 {
    0.45 * k.clamp(0.0, 1.0) + 0.55 * smooth(k)
}

/// Each formula's first and last stroke, and when it starts to crumble and is gone.
/// The readout's name goes as its lap ends, before the climax.
pub fn times(seed: u32) -> [(f64, f64, f64, f64); FORMULAS] {
    // The brace, x(t), y(t), Euler, Gauss, the cardioid's, the golden ratio's, the limit, t =.
    let mut out =
        [(0.3, 0.5), (0.42, 0.95), (0.82, 1.6), (1.0, 1.55), (1.6, 2.25), (0.85, 1.4), (1.8, 2.35), (2.35, 3.0), (0.45, 0.72)];
    // Down the left side any of the three may come first.
    let left = [EULER, GAUSS, LIMIT];
    let slots = left.map(|i| out[i]);
    let order = [[0, 1, 2], [1, 0, 2], [0, 2, 1], [2, 0, 1], [1, 2, 0], [2, 1, 0]]
        [if seed == 0 { 0 } else { (roll(seed, 0, 1) * 6.0) as usize }];
    for (i, slot) in left.into_iter().zip(order) {
        out[i] = slots[slot];
    }
    let mut at = 0;
    out.map(|(start, end)| {
        let nudge = (roll(seed, at, 2) - 0.5) * 0.14;
        let leaves = if at == NAME { LAP.1 - 0.14 } else { 4.12 + 0.25 * roll(seed, at, 3) };
        let gone = leaves + if at == NAME { 0.42 } else { CRUMBLE };
        at += 1;
        (start + nudge, end + nudge, leaves, gone)
    })
}

/// How brightly the heart shines, 0..1.
pub fn power(t: f64) -> f64 {
    let rise = 0.1 * smooth(win(t, 0.6, 1.4)) + 0.9 * smooth(win(t, LAP.1 - 0.05, CLIMAX));
    rise * (1.0 - 0.5 * smooth(win(t, CLIMAX + 0.04, 4.35))) * (1.0 - smooth(win(t, 4.3, 4.92)))
}

/// How much of the paper is there.
pub fn paper(t: f64) -> f64 {
    win(t, 0.0, 0.3) * ease_out(win(t, 0.0, 0.8)) * stays(t)
}

/// The end: everything fades by 5 s.
pub fn stays(t: f64) -> f64 {
    1.0 - ease_in(win(t, 4.3, 5.0))
}

/// The big drawings crumble a little after the formulas.
pub fn crumbled(t: f64) -> f64 {
    smooth(win(t, 4.25, 4.92))
}

/// Half of `full` at the light level.
pub fn some(play: Play, full: usize) -> usize {
    if play.level == crate::play::Level::Light {
        full / 2
    } else {
        full
    }
}
