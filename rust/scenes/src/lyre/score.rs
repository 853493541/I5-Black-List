//! 竖琴清风 follows lyre.wav: its strings sound on the tune's onsets, and everything builds to the 4.02 s one, its loudest.

use super::{clamp, dip, smooth, win};

/// The onsets that are strummed across the strings: when, seconds from string to string, strength.
pub const STRUMS: [(f64, f64, f64); 4] = [(0.90, 0.045, 0.6), (2.24, 0.045, 0.7), (3.12, 0.035, 0.8), (4.02, 0.012, 1.0)];
/// The onsets between them: one string each.
pub const PLUCKS: [(f64, usize); 6] = [(0.24, 5), (1.34, 2), (1.80, 4), (2.68, 1), (3.56, 3), (4.44, 6)];
/// The climax.
pub const PEAK: f64 = 4.02;
/// How long the climax's gust takes round the whole frame, and a small one.
pub const RUN: (f64, f64) = (0.34, 1.7);
const LEAVE: (f64, f64) = (4.4, 4.96);

/// A string or a light struck x seconds ago: up at once, then ringing out.
fn struck(x: f64, up: f64, fall: f64) -> f64 {
    if x <= 0.0 {
        0.0
    } else {
        (1.0 - (-x / up).exp()) * (-x * fall).exp()
    }
}

/// How bright each string is t seconds in.
pub fn strum(t: f64) -> [f64; 7] {
    let mut out = [0.0; 7];
    for (i, o) in out.iter_mut().enumerate() {
        let strummed: f64 = STRUMS.iter().map(|(when, step, k)| k * struck(t - when - i as f64 * step, 0.025, 3.2)).sum();
        let plucked: f64 = PLUCKS
            .iter()
            .filter(|(_, at)| at.abs_diff(i) < 2)
            .map(|(when, at)| {
                let near = if *at == i { 0.75 } else { 0.25 };
                near * struck(t - when, 0.025, 4.5)
            })
            .sum();
        *o = (strummed + plucked).min(1.0);
    }
    out
}

/// The light the strings throw on what is near, 1 at the climax.
pub fn flare(t: f64) -> f64 {
    let small: f64 = STRUMS[..3].iter().map(|(when, _, k)| 0.34 * k * struck(t - when, 0.05, 3.4)).sum();
    let single: f64 = PLUCKS.iter().map(|(when, _)| 0.09 * struck(t - when, 0.04, 5.0)).sum();
    // The climax holds a moment before it falls, as the tune does.
    let x = t - PEAK;
    let peak = smooth(-0.03, 0.03, x) * (1.0 - 0.8 * smooth(0.14, 0.6, x));
    (small + single + peak).min(1.0)
}

/// How strongly the air blows: it builds, holds its breath before the climax, then lets go.
pub fn swell(t: f64) -> f64 {
    let build = 0.55 + 0.45 * smooth(0.9, 3.5, t);
    build - 0.3 * smooth(3.55, 3.95, t) * (1.0 - smooth(0.0, 0.08, t - PEAK)) + 0.35 * smooth(0.0, 0.1, t - PEAK)
}

/// How far the air has come, in design points: steady, a push at each strum, a long one at the climax.
pub fn blown(t: f64) -> f64 {
    let push =
        |x: f64, a: f64| if x <= 0.0 { 0.0 } else { a * ((1.0 - (-3.2 * x).exp()) / 3.2 - (1.0 - (-19.2 * x).exp()) / 19.2) };
    let small: f64 = STRUMS[..3].iter().map(|(when, _, k)| push(t - when, 170.0 * k)).sum();
    75.0 * t + small + push(t - PEAK, 950.0)
}

/// The gust running round the frame: how far it has come (1: the whole way) and how strong it is.
pub fn gust(t: f64) -> (f64, f64) {
    let Some(i) = STRUMS.iter().rposition(|(when, _, _)| t >= *when) else { return (0.0, 0.0) };
    let (when, _, k) = STRUMS[i];
    if i == 3 {
        return ((t - when) / RUN.0, 1.0 - 0.6 * win(t, PEAK + RUN.0, PEAK + 0.95));
    }
    let next = STRUMS[i + 1].0;
    ((t - when) / RUN.1, 0.42 * k * (1.0 - win(t, when + 0.4, next - 0.06)))
}

/// Seconds since the climax's gust reached a place `share` of the way round; below 0 before it does.
pub fn since_gust(t: f64, share: f64) -> f64 {
    t - PEAK - 0.02 - RUN.0 * share
}

/// 0 while the scene is there, 1 when it has gone.
pub fn leave(t: f64) -> f64 {
    let k = win(t, LEAVE.0, LEAVE.1);
    clamp(k * k * (3.0 - 2.0 * k))
}

/// The birds on their perches feel every strum.
pub fn nod(t: f64) -> f64 {
    STRUMS.iter().map(|(when, _, k)| k * dip(t - when, 0.15, 0.6)).sum()
}
