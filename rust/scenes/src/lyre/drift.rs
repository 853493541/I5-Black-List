//! Where the leaves, feathers and seeds adrift go. Each has a place of its own along the frame and is carried with the
//! air, so whatever the seed the picture stays composed; the seed moves each a little along the edge, turns it another
//! way and gives it another pace. Nothing is ever carried in over the names.

use super::acts::chance;
use super::score::{leave, since_gust, STRUMS};
use super::{dip, ease_out, matched, smooth, Geo, STILL};
use crate::play::{Level, Play};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Feather,
    /// A maple leaf, or one with an ember edge.
    Leaf,
    Ember,
    /// A dandelion seed; they all share one picture.
    Seed,
}

/// Which way the air carries it: along the edge it is near.
#[derive(Clone, Copy, Debug)]
pub enum Edge {
    Top,
    Right,
    Bottom,
    Left,
    /// Straight up, in the rising air of the right corner.
    Rise,
}

/// A place: what drifts there, where (design points), how big, turned how, on which edge, and how near it is
/// (0 far, 0.5 on the frame, 1 near).
pub struct Slot {
    pub kind: Kind,
    pub at: (f64, f64),
    pub size: f64,
    pub angle: f64,
    pub edge: Edge,
    pub near: f64,
    phase: f64,
}

const fn slot(kind: Kind, at: (f64, f64), size: f64, angle: f64, edge: Edge, near: f64, phase: f64) -> Slot {
    Slot { kind, at, size, angle, edge, near, phase }
}

use Edge::{Bottom, Left, Right, Rise, Top};
use Kind::{Ember, Feather, Leaf, Seed};

/// Far first: they are laid on in this order.
pub const SLOTS: [Slot; 29] = [
    slot(Feather, (505.0, 86.0), 27.0, 28.0, Top, 0.0, 0.4),
    slot(Feather, (1262.0, 30.0), 26.0, -8.0, Top, 0.0, 1.9),
    slot(Feather, (128.0, 560.0), 28.0, 100.0, Left, 0.0, 3.1),
    slot(Feather, (32.0, 412.0), 25.0, 64.0, Left, 0.0, 4.4),
    slot(Leaf, (1548.0, 396.0), 13.0, 80.0, Right, 0.0, 0.9),
    slot(Leaf, (1613.0, 552.0), 12.0, 10.0, Right, 0.0, 2.6),
    slot(Leaf, (1330.0, 828.0), 12.0, 240.0, Bottom, 0.0, 4.9),
    slot(Leaf, (338.0, 776.0), 13.0, 20.0, Bottom, 0.0, 1.2),
    slot(Seed, (470.0, 118.0), 18.0, -20.0, Rise, 0.3, 0.0),
    slot(Seed, (1424.0, 206.0), 15.0, 25.0, Rise, 0.3, 1.0),
    slot(Seed, (152.0, 644.0), 16.0, 10.0, Rise, 0.3, 2.0),
    slot(Seed, (1560.0, 690.0), 14.0, -30.0, Rise, 0.3, 3.0),
    slot(Feather, (408.0, 58.0), 62.0, -18.0, Top, 0.5, 0.0),
    slot(Feather, (600.0, 36.0), 50.0, 12.0, Top, 0.5, 1.7),
    slot(Feather, (1186.0, 56.0), 56.0, -30.0, Top, 0.5, 3.4),
    slot(Feather, (1340.0, 104.0), 46.0, 24.0, Top, 0.5, 5.1),
    slot(Feather, (66.0, 320.0), 66.0, 72.0, Left, 0.5, 0.6),
    slot(Feather, (106.0, 478.0), 54.0, 108.0, Left, 0.5, 2.3),
    slot(Feather, (56.0, 622.0), 60.0, 84.0, Left, 0.5, 4.0),
    slot(Leaf, (1586.0, 296.0), 29.0, 20.0, Right, 0.5, 0.4),
    slot(Ember, (1580.0, 468.0), 27.0, 130.0, Right, 0.5, 2.2),
    slot(Leaf, (1592.0, 612.0), 28.0, 60.0, Right, 0.5, 4.0),
    slot(Leaf, (1300.0, 800.0), 28.0, 200.0, Bottom, 0.5, 1.1),
    slot(Leaf, (1424.0, 792.0), 26.0, 300.0, Bottom, 0.5, 2.9),
    slot(Leaf, (420.0, 802.0), 27.0, 150.0, Bottom, 0.5, 5.2),
    slot(Leaf, (1560.0, 772.0), 26.0, -40.0, Rise, 0.5, 0.9),
    slot(Feather, (806.0, 12.0), 92.0, -7.0, Top, 1.0, 2.0),
    slot(Ember, (1622.0, 706.0), 47.0, 34.0, Rise, 1.0, 2.4),
    slot(Leaf, (330.0, 846.0), 40.0, 100.0, Bottom, 1.0, 0.2),
];
/// The leaves round the flyer's curl: where, how big, turned how, phase, ember.
pub const HERO: [(f64, f64, f64, f64, f64, bool); 3] = [
    (1440.0, 80.0, 46.0, -24.0, 0.3, false),
    (1598.0, 156.0, 38.0, 38.0, 1.9, true),
    (1504.0, 162.0, 32.0, 76.0, 3.1, false),
];

/// One thing adrift this moment: where (points), turned how, squashed how as it tumbles, how much of it shows, and how
/// much bigger or smaller than its picture.
#[derive(Clone, Copy, Debug)]
pub struct Adrift {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub flip: f64,
    pub alpha: f64,
    pub scale: f64,
}

impl Slot {
    /// Light leaves out every other small thing.
    pub fn shown(&self, k: usize, level: Level) -> bool {
        level == Level::Full || self.near == 0.5 || (self.near < 0.5 && k.is_multiple_of(2))
    }

    /// The thing in place k, t seconds in. `share`: how far round the frame a point is (0..1), to time the gust.
    pub fn adrift(&self, k: usize, t: f64, g: &Geo, play: Play, share: impl Fn([f64; 2]) -> f64) -> Adrift {
        let (u, life) = (g.u, t - 1.3);
        let own = |c: u32| chance(play.seed, 1000 + 16 * k as u32 + c);
        let side = matches!(self.edge, Left | Right) || (matches!(self.edge, Rise) && self.at.1 > 200.0 && self.at.1 < 700.0);
        let (dir, out) = match self.edge {
            Top => ((1.0, 0.0), (0.0, -1.0)),
            Right => ((0.0, 1.0), (1.0, 0.0)),
            Bottom => ((-1.0, 0.0), (0.0, 1.0)),
            Left => ((0.0, -1.0), (-1.0, 0.0)),
            Rise => ((0.0, -1.0), (1.0, 0.0)),
        };
        let mut p = g.at(self.at.0, self.at.1, side);
        // The seed: along the edge freely, across it hardly at all.
        let (slide, across) = if matches!(self.edge, Rise) { (14.0, 5.0) } else { (52.0, 6.0) };
        let (a, c) = (slide * own(0), across * own(1));
        let here = share(p);
        let hit = since_gust(t, here).max(0.0);
        let near = 0.55 + 0.9 * self.near;
        let pace = near * (1.0 + 0.2 * own(2));
        // Carried in, along with the air, pushed on at each strum, then off with the climax's gust.
        let born = 0.9 + 0.5 * here;
        let come = ease_out((t - born) / 0.75);
        let pushed: f64 = STRUMS[1..3].iter().map(|(when, _, _)| ease_out((t - when - 1.2 * here) / 0.9)).sum();
        let gone = leave(t);
        let far = 9.0 * (t - STILL) + 7.0 * (pushed - 0.5) + 58.0 * (1.0 - (-3.4 * hit).exp()) + 70.0 * gone * gone
            - 46.0 * (1.0 - come);
        let phase = self.phase + PI * own(3);
        let wave = (4.5 + 1.5 * own(8)) * (life * (1.1 + 0.25 * own(4)) + phase).sin();
        let lifted = 9.0 * dip(hit, 0.16, 0.6);
        let (along, aside) = (a + far * pace, wave - lifted - c);
        // `aside` is inward: never more than a few points of it, so nothing comes near the names.
        p[0] += (dir.0 * along - out.0 * aside) * u;
        p[1] += (dir.1 * along - out.1 * aside) * u;
        let alpha = ease_out((t - born) / 0.45)
            * (1.0 - gone)
            * match self.kind {
                Seed => 0.45,
                _ if self.near < 0.5 => 0.62,
                _ => 0.97,
            };
        // Near the button's room it is gone before it gets there.
        let [gl, gt, gw, _] = g.gap;
        let reach = if self.kind == Feather { 0.55 } else { 1.1 } * self.size * u;
        let off = (gl - p[0]).max(p[0] - gl - gw).max(0.0).hypot((gt - p[1]).max(0.0));
        let alpha = alpha * smooth(reach + 6.0 * u, reach + 46.0 * u, off);
        // What is near is long and must not swing down into the title.
        let loose = if self.near >= 1.0 { 0.3 } else { 1.0 };
        let turned = 40.0 * own(5) * loose;
        let kick = 1.0 - (-2.6 * hit).exp();
        let (angle, flip) = match self.kind {
            Feather => {
                let sway = 7.0 * (life * 1.3 + phase).sin()
                    + 24.0 * loose * dip(hit, 0.14, 0.7) * if k % 2 == 1 { 1.0 } else { -1.0 };
                (self.angle + turned * 0.5 + sway, 0.9 + 0.1 * (life * 1.1 + phase).cos())
            }
            Leaf | Ember => {
                let way = if k % 2 == 1 { 1.0 } else { -1.0 };
                let still = if play.seed == 0 { matched(self.phase, 1.7, 0.7) } else { phase };
                (
                    self.angle + turned + way * (life * 42.0 + 130.0 * kick),
                    super::flip(still + 1.8 * kick, 1.5 + 0.3 * own(6), life),
                )
            }
            Seed => (self.angle + turned * 0.4 + 6.0 * (life * 1.3 + phase).sin(), 1.0),
        };
        Adrift { x: p[0], y: p[1], angle, flip, alpha, scale: 1.0 + 0.1 * own(7) }
    }
}

/// A leaf round the flyer's curl: they turn about their places, and whirl up as the gust passes.
pub fn hero(k: usize, t: f64, g: &Geo, play: Play) -> Adrift {
    let (x, y, _, a, phase, _) = HERO[k];
    let own = |c: u32| chance(play.seed, 3000 + 16 * k as u32 + c);
    let (u, life, turn) = (g.u, t - 1.3, k as f64 * 2.1);
    let hit = since_gust(t, 0.3).max(0.0);
    let kick = 1.0 - (-3.0 * hit).exp();
    let [mut px, mut py] = g.at(x + 12.0 * own(0), y + 7.0 * own(1), false);
    let swirl = (t - STILL) * 0.9 + turn + 2.2 * kick;
    let gone = leave(t);
    let come = ease_out((t - 0.75 - 0.12 * k as f64) / 0.8);
    px += (6.0 * (swirl.sin() - turn.sin()) + 7.0 * dip(hit, 0.2, 0.7) + 60.0 * gone * gone - 40.0 * (1.0 - come)) * u;
    py += (4.0 * (swirl.cos() - turn.cos()) - 16.0 * dip(hit, 0.18, 0.7) - 24.0 * gone * gone - 12.0 * (1.0 - come)) * u;
    let spin = (life * 40.0 + 60.0 * kick) * if k == 2 { 0.6 } else { 0.35 };
    let start = if play.seed == 0 { matched(phase, 1.1, 0.82) } else { matched(phase, 1.1, 0.82) + 0.7 * own(3) };
    let alpha = smooth(0.0, 0.4, t - 0.75 - 0.12 * k as f64) * (1.0 - gone);
    Adrift {
        x: px,
        y: py,
        angle: a + 30.0 * own(2) + spin,
        flip: super::flip(start + 1.2 * kick, 1.1, life),
        alpha,
        scale: 1.0 + 0.08 * own(4),
    }
}
