//! What the three wind birds do: breathe, blink, look about, hop, and the one that flies in and lands. All worked out
//! from the time and the play's seed.

use super::score::{nod, PEAK};
use super::{breath, clamp, dip, ease_in_out, smooth, way, win, BREATH, FLAP, FLY, REST, REST_REACH, STROKE};
use crate::play::Play;
use std::f64::consts::PI;

/// The bird on the lyre, the one that flies in, the one among the cecilias.
pub const PERCHED: usize = 0;
pub const FLYER: usize = 1;
pub const LILY: usize = 2;

/// A number in -1..1 for a play's seed and what it is for; always 0 for seed 0, the scene as its pictures show it.
pub fn chance(seed: u32, what: u32) -> f64 {
    if seed == 0 {
        return 0.0;
    }
    let mut x = seed.wrapping_mul(0x9E37_79B1) ^ what.wrapping_mul(0x85EB_CA77);
    for _ in 0..2 {
        x ^= x >> 15;
        x = x.wrapping_mul(0x2C1B_3C6D);
        x ^= x >> 12;
        x = x.wrapping_mul(0x297A_2D39);
        x ^= x >> 15;
    }
    f64::from(x) / f64::from(u32::MAX) * 2.0 - 1.0
}

/// How a bird sits this moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    /// How far its eyes are shut, 0..1.
    pub shut: f64,
    /// Which way it looks: -1 left, 1 right.
    pub look: f64,
    /// Its head's tilt, degrees.
    pub tilt: f64,
    /// Its width and height.
    pub wide: f64,
    pub tall: f64,
    /// Its lean, degrees, and how high off its perch it is, design points.
    pub lean: f64,
    pub up: f64,
}

/// A hop x seconds after it starts, `long` seconds in the air: how high (0..1), and how flat the bird is (below 0: stretched).
fn hop(x: f64, long: f64) -> (f64, f64) {
    let ready = 0.09;
    let k = win(x, ready, ready + long);
    let high = 4.0 * k * (1.0 - k);
    let crouch = dip(x, ready * 0.8, 0.07);
    let landed = dip(x - ready - long, 0.05, 0.3);
    (high, 0.6 * crouch + landed - 0.45 * (PI * k).sin())
}

/// What it does on one of the small beats: which bird hops then, the others looking its way.
fn small_hop(seed: u32) -> (usize, f64) {
    let which = if seed == 0 { LILY } else { (seed / 7 % 3) as usize };
    (which, if chance(seed, 71) < 0.0 { 2.68 } else { 3.12 })
}

/// Where a bird looks, moving from mark to mark: (when, which way).
fn looks(t: f64, marks: &[(f64, f64)]) -> f64 {
    let mut at = 0.0;
    for (when, to) in marks {
        at += (to - at) * smooth(0.0, 0.22, t - when);
    }
    at
}

pub fn pose(t: f64, which: usize, play: Play) -> Pose {
    let seed = play.seed;
    let own = |k: u32| chance(seed, 100 + 10 * which as u32 + k);
    let blinks: [f64; 3] = [[1.15, 2.35, 3.70], [2.05, 2.95, 3.78], [1.55, 2.95, 3.62]][which];
    let shut = blinks.iter().enumerate().map(|(i, w)| {
        let x = t - w - 0.18 * own(i as u32);
        smooth(0.0, 0.07, x) * (1.0 - smooth(0.11, 0.20, x))
    });
    // At the climax they shut their eyes for joy.
    let glad =
        smooth(0.0, 0.05, t - PEAK - 0.04) * (1.0 - smooth(0.42, 0.5, t - PEAK - 0.04)) * f64::from(u8::from(which != LILY));
    let shut = shut.fold(glad, f64::max);
    let start = [0.0, 0.35, 0.7][which] + 0.5 * own(3);
    let b = breath(t / BREATH + start);
    let (hopper, when) = small_hop(seed);
    // The hopper seen from each bird; the flyer coming in; the lyre at the climax.
    let toward = |other: usize| {
        if other == which {
            0.0
        } else if other > which || which == LILY {
            1.0
        } else {
            -1.0
        }
    };
    let marks: [(f64, f64); 6] = match which {
        PERCHED => [(0.95, 0.9), (1.9, 0.0), (2.25, -0.9), (when + 0.1, toward(hopper) * 0.9), (3.6, -0.5), (PEAK, 0.7)],
        FLYER => [(1.9, -0.9), (2.3, 0.6), (2.5, 0.1), (when + 0.1, toward(hopper) * 0.9), (3.6, 0.5), (PEAK, -0.6)],
        _ => [(0.95, 0.4), (1.5, 1.0), (2.2, -0.7), (when + 0.1, toward(hopper) * 0.8), (3.6, 0.0), (PEAK, 0.9)],
    };
    let shifted = marks.map(|(at, to)| (if at == PEAK { at } else { at + 0.12 * own(5) }, to));
    let look = looks(t, &shifted);
    let mut p = Pose {
        shut,
        look,
        tilt: 3.0 * looks(t, &shifted.map(|(at, to)| (at + 0.05, to))) + 1.5 * (t * 1.7 + start * 9.0).sin(),
        wide: 1.0 + 0.012 * b,
        tall: 1.0 + 0.022 * b,
        lean: 0.9 * (2.0 * PI * (t / 5.3 + start)).sin(),
        up: 0.0,
    };
    let mut jump = |x: f64, long: f64, high: f64| {
        let (h, flat) = hop(x, long);
        p.up += high * h;
        p.wide *= 1.0 + 0.10 * flat;
        p.tall *= 1.0 - 0.12 * flat;
    };
    if hopper == which {
        jump(t - when, 0.2, 6.0);
    }
    jump(t - PEAK - 0.02 - [0.0, 0.05, 0.08][which], 0.27, [15.0, 11.0, 10.0][which]);
    let felt = nod(t);
    p.wide *= 1.0 + 0.03 * felt;
    p.tall *= 1.0 - 0.04 * felt;
    p
}

/// The flyer's wings: how far they are down (degrees), how far out they reach, and how much the tips trail (-1..1).
#[derive(Clone, Copy, Debug)]
pub struct Wings {
    pub down: f64,
    pub reach: f64,
    pub trail: f64,
}

/// One beat, k = 0 with the wings up: down fast, up slowly, never stopping short.
fn beat(k: f64) -> (f64, f64) {
    let k = k.rem_euclid(1.0);
    let bent = k + 0.1 * (PI * k).sin();
    (0.5 - 0.5 * (2.0 * PI * bent).cos(), (2.0 * PI * bent).sin())
}

/// The flyer t seconds in: how far along its way, its wings, and how hard it has just landed (0..1).
pub fn flight(t: f64) -> (f64, Wings, f64) {
    let k = win(t, FLY.0, FLY.1);
    // Whole beats end as it touches down.
    let (down, trail) = beat((t - FLY.1) / FLAP);
    let air = 1.0 - smooth(-0.10, 0.14, t - FLY.1);
    // Spread wide to brake, then folded.
    let brake = smooth(-0.34, -0.12, t - FLY.1) * air;
    let joy = smooth(0.02, 0.10, t - PEAK) * (1.0 - smooth(0.42, 0.62, t - PEAK));
    let (jd, jt) = beat((t - PEAK) / 0.17);
    let landed = dip(t - FLY.1, 0.07, 0.34);
    let folded = REST + 10.0 * landed;
    let flying = STROKE * (down * (1.0 - 0.45 * brake));
    let mut w =
        Wings { down: folded + (flying - folded) * air, reach: REST_REACH + (1.0 - REST_REACH) * air, trail: trail * air };
    w.down += (STROKE * 0.75 * jd - 8.0 - w.down) * joy;
    w.reach += (1.0 - w.reach) * joy;
    w.trail += jt * joy * 0.8;
    (if k >= 1.0 { 1.0 } else { way(k) }, w, landed)
}

/// How far the curl it lands on is pushed down, design points: a spring, let go at the climax's hop.
pub fn spring(t: f64) -> f64 {
    let ring = |x: f64, a: f64| if x <= 0.0 { 0.0 } else { a * (-5.0 * x).exp() * (15.0 * x).sin() };
    ring(t - FLY.1, 7.0) + ring(t - PEAK - 0.42, 4.5)
}

/// How soon its body rises on each stroke.
pub fn pull(w: &Wings, k: f64) -> f64 {
    ease_in_out(clamp(w.down / STROKE)) * (1.0 - smooth(0.85, 1.0, k))
}
