//! When things happen: the circles trace the heart while the formulas are written, it fills and beats, the last formula
//! is done by 3.5 s, the heart's light swells softly to the music's climax at 3.9 s, then it all crumbles.

use crate::draw::{ease_in, ease_out, win};
use crate::play::Play;

/// The heart is at its brightest.
pub const CLIMAX: f64 = 3.9;
/// The heart's circles start and close its line.
pub const LAP: (f64, f64) = (0.6, 2.45);
/// It fills from its middle out.
pub const FILL: (f64, f64) = (2.45, 3.3);
/// It beats once, and a line ripples away from it.
pub const BEAT: (f64, f64) = (3.3, 3.62);
pub const RIPPLE: (f64, f64) = (3.32, 4.1);
/// The cardioid and the golden spiral are drawn.
pub const POLAR: (f64, f64) = (0.95, 2.6);
pub const SPIRAL: (f64, f64) = (0.9, 3.0);
/// How long a formula takes to crumble.
pub const CRUMBLE: f64 = 0.4;
/// The heart and the other big drawings do, a little after the first formulas.
pub const BREAKS: (f64, f64) = (4.5, 4.9);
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

/// Each formula's first and last stroke, and when it starts to crumble and is gone: in turn, the last written last.
/// The readout's name goes as its lap ends, with the circles it counts for.
pub fn times(seed: u32) -> [(f64, f64, f64, f64); FORMULAS] {
    // The brace, x(t), y(t), Euler, Gauss, the cardioid's, the golden ratio's, the limit, t =.
    let mut out =
        [(0.3, 0.5), (0.45, 0.95), (0.8, 1.65), (1.1, 1.75), (1.85, 2.6), (1.0, 1.6), (2.05, 2.7), (2.85, 3.6), (0.45, 0.72)];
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
        let leaves = if at == NAME { LAP.1 } else { 4.47 + 0.008 * at as f64 + 0.02 * roll(seed, at, 3) };
        let gone = leaves + if at == NAME { 0.5 } else { CRUMBLE };
        at += 1;
        // The chalk of v1.0.1 came over the letters with an ease at both ends, the last of them by three quarters of its time.
        let long = end - start;
        (start + nudge + 0.07 * long, start + nudge + 0.75 * long, leaves, gone)
    })
}

/// How brightly the heart shines, 0..1: softly once it is full, and swelling to the climax.
pub fn power(t: f64) -> f64 {
    let rise = 0.35 * smooth(win(t, FILL.0, FILL.1)) + 0.65 * smooth(win(t, FILL.1, CLIMAX));
    rise * (1.0 - 0.4 * smooth(win(t, CLIMAX + 0.04, 4.35))) * (1.0 - smooth(win(t, BREAKS.0, BREAKS.1)))
}

/// How much of the paper is there.
pub fn paper(t: f64) -> f64 {
    win(t, 0.0, 0.3) * ease_out(win(t, 0.0, 0.8)) * stays(t)
}

/// The end: everything fades, and the last of it is gone just before 5 s.
pub fn stays(t: f64) -> f64 {
    1.0 - ease_in(win(t, 4.3, 4.98))
}

/// The big drawings crumble a little after the formulas.
pub fn crumbled(t: f64) -> f64 {
    smooth(win(t, BREAKS.0, BREAKS.1))
}

/// Half of `full` at the light level.
pub fn some(play: Play, full: usize) -> usize {
    if play.level == crate::play::Level::Light {
        full / 2
    } else {
        full
    }
}
