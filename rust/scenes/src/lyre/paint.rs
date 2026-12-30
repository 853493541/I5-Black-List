//! One frame of 竖琴清风 as a list of things to lay on, from back to front, and the state of the air for the shader.

use super::acts::{chance, spring};
use super::art::{Art, Laid, Thread, NEAR_SHARP};
use super::drift::{hero, Adrift, Kind, HERO, SLOTS};
use super::flow::{air_parts, current_parts};
use super::score::{blown, flare, gust, leave, since_gust, strum, swell, PEAK};
use super::things::{flyer, lyre, nest, perched, released, strands};
use super::{angle, dip, ease_out, smooth, win, CORE, MINT, PINE};
use crate::play::{Level, Play};
use std::f64::consts::PI;

/// x' = a x + c y + e, y' = b x + d y + f.
pub type Aff = [f64; 6];
pub const ID: Aff = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
/// How many points of light drift near the frame.
const MOTES: u32 = 46;

pub fn mul(a: Aff, b: Aff) -> Aff {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}
pub fn tr(x: f64, y: f64) -> Aff {
    [1.0, 0.0, 0.0, 1.0, x, y]
}
pub fn rot(deg: f64) -> Aff {
    let r = deg.to_radians();
    [r.cos(), r.sin(), -r.sin(), r.cos(), 0.0, 0.0]
}
pub fn sc(x: f64, y: f64) -> Aff {
    [x, 0.0, 0.0, y, 0.0, 0.0]
}

/// How a bird's picture is bent: its face (middle and reach, shares of the picture) moved across by `turn` and tilted,
/// or a wing's tip trailing by `bend`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bent {
    pub face: [f64; 3],
    pub turn: f64,
    pub tilt: f64,
    pub bend: f64,
}

#[derive(Clone, Debug)]
pub enum Item {
    /// The green air, or the current, in one part of the screen.
    Air([f64; 4]),
    Current([f64; 4]),
    Pic {
        id: usize,
        m: Aff,
        alpha: f64,
    },
    /// A picture under the scene's one light: `shine` its gloss when the strings flash, `firm` how strongly it is shaped.
    Lit {
        id: usize,
        m: Aff,
        alpha: f64,
        shine: f64,
        firm: f64,
    },
    /// A line drawn as far as `shown` along (over 1: all of it), a light running along it at `pulse`.
    Thread {
        id: usize,
        m: Aff,
        alpha: f64,
        shown: f64,
        pulse: f64,
        power: f64,
    },
    Bird {
        id: usize,
        m: Aff,
        alpha: f64,
        bent: Bent,
    },
    Dot {
        x: f64,
        y: f64,
        rx: f64,
        ry: f64,
        color: &'static str,
        alpha: f64,
    },
}

/// The air's state for the shader.
#[derive(Clone, Copy, Debug, Default)]
pub struct Air {
    pub gap: [f64; 4],
    pub u: f64,
    pub t: f64,
    pub blown: f64,
    /// The gust's front (shares of the way round) and strength.
    pub gust: (f64, f64),
    pub band: f64,
    /// How far the current is drawn, and how much of it shows.
    pub drawn: f64,
    pub current: f64,
    pub flare: f64,
    pub swell: f64,
    pub lyre: [f64; 2],
    /// Where in the noise this play's wind is, and where its current's swings start.
    pub seed: [f64; 4],
    pub light: bool,
}

#[derive(Default)]
pub struct Frame {
    pub items: Vec<Item>,
    pub air: Air,
}

/// A frame being listed.
pub struct P<'a> {
    pub art: &'a Art,
    pub items: Vec<Item>,
}

impl P<'_> {
    pub fn laid(&self, l: Laid, base: Aff) -> Aff {
        let p = &self.art.store[l.id];
        let [x0, y0, x1, y1] = l.rect;
        mul(base, mul(tr(x0, y0), sc((x1 - x0) / p.w as f64, (y1 - y0) / p.h as f64)))
    }
    pub fn thread(&mut self, l: &Thread, base: Aff, alpha: f64, shown: f64, pulse: f64, power: f64) {
        if alpha > 0.0 && shown > 0.0 {
            let m = self.laid(l.laid, base);
            self.items.push(Item::Thread { id: l.laid.id, m, alpha, shown, pulse, power });
        }
    }
    pub fn dot(&mut self, x: f64, y: f64, r: f64, color: &'static str, alpha: f64) {
        self.oval(x, y, r, r, color, alpha);
    }
    /// A soft light, or (pine) a soft shadow.
    pub fn oval(&mut self, x: f64, y: f64, rx: f64, ry: f64, color: &'static str, alpha: f64) {
        if alpha > 0.004 && rx > 0.2 {
            self.items.push(Item::Dot { x, y, rx, ry, color, alpha: alpha.min(1.0) });
        }
    }
    pub fn lit(&mut self, id: usize, m: Aff, alpha: f64, shine: f64, firm: f64) {
        if alpha > 0.002 {
            self.items.push(Item::Lit { id, m, alpha: alpha.min(1.0), shine, firm });
        }
    }
    /// A picture centred on (x, y), turned and squashed, px pixels a point.
    pub fn place(&mut self, id: usize, d: Adrift, wide: f64, px: f64) {
        let p = &self.art.store[id];
        let m = mul(
            mul(mul(tr(d.x, d.y), rot(d.angle)), sc(d.scale * wide / px, d.scale * d.flip.abs() * wide / px)),
            tr(-(p.w as f64) / 2.0, -(p.h as f64) / 2.0),
        );
        self.lit(id, m, d.alpha, 0.25, 0.4);
    }
    /// A leaf shows one side or the other, thinning to nothing between.
    pub fn tumble(&mut self, pair: [usize; 2], mut d: Adrift, px: f64) {
        d.alpha *= smooth(0.0, 0.16, d.flip.abs());
        let m = if d.flip > 0.0 { pair[0] } else { pair[1] };
        let p = &self.art.store[m];
        let at = mul(
            mul(mul(tr(d.x, d.y), rot(d.angle)), sc(d.scale / px, d.scale * d.flip / px)),
            tr(-(p.w as f64) / 2.0, -(p.h as f64) / 2.0),
        );
        self.lit(m, at, d.alpha, 0.5, 0.55);
    }
}

pub fn paint(art: &Art, t: f64, play: Play) -> Frame {
    let mut p = P { art, items: Vec::new() };
    let (g, u) = (art.g, art.g.u);
    let light = play.level == Level::Light;
    let xy = |x: f64, y: f64| g.at(x, y, false);
    let px = 2.0 * art.scale;
    let fade = 1.0 - leave(t);
    let life = t - 1.3;
    let (st, flash) = (strum(t), flare(t));
    let (front, strength) = gust(t);
    let drawn = smooth(0.0, 1.0, win(t, 0.24, 0.98)) * 1.06;
    let own = |c: u32| chance(play.seed, c);
    let ang = angle(t) + 1.6 * dip(t - PEAK, 0.1, 0.7);
    let air = Air {
        gap: g.gap,
        u,
        t,
        blown: blown(t),
        gust: (front, strength),
        band: smooth(0.0, 0.8, t) * fade,
        drawn,
        current: (fade * 1.3).min(1.0),
        flare: flash,
        swell: swell(t),
        lyre: art.lyre_pt(0.0, -30.0, ang, 0.0),
        light,
        seed: [0.13 + 0.5 * own(1), 0.29 + 0.5 * own(2), 0.5 * own(3), PI * own(4)],
    };
    if fade <= 0.0 {
        return Frame { items: Vec::new(), air };
    }
    p.items.extend(air_parts(&g).into_iter().map(Item::Air));
    p.items.extend(current_parts(&g).into_iter().map(Item::Current));
    // A light runs along a line when a gust passes its place on the frame.
    let passing = |share: f64| (front - share) * if strength > 0.45 { 2.2 } else { 3.0 };
    for (k, l) in art.peels.iter().enumerate() {
        let at = l.run / art.round;
        let sway = (2.0 * u) * ripple(l.run / art.round, air.blown, art.round / u, air.seed[3]);
        let push = 5.0 * dip(since_gust(t, at), 0.12, 0.5) * if k % 2 == 1 { 1.0 } else { -1.0 };
        let turn =
            mul(mul(tr(l.start[0] + l.nrm[0] * sway, l.start[1] + l.nrm[1] * sway), rot(push)), tr(-l.start[0], -l.start[1]));
        p.thread(l, turn, air.current, (drawn - at) * 5.0, passing(at), 0.5 + strength);
    }
    let hero_a = ease_out(win(t, 0.4, 1.1)) * fade;
    let down = spring(t) * u;
    for (k, l) in art.curls.iter().enumerate() {
        let shown = win(t, 0.55 + 0.12 * k as f64, 1.5 + 0.08 * k as f64) * 1.1;
        let sway = 0.9 * (life * 1.5 + k as f64).sin() + 2.5 * dip(since_gust(t, l.share), 0.12, 0.6);
        let turn = mul(
            mul(tr(l.start[0], l.start[1] + if k < 2 { 0.6 * down } else { 0.0 }), rot(sway * 0.6)),
            tr(-l.start[0], -l.start[1]),
        );
        p.thread(l, turn, hero_a, shown, passing(l.share), 0.5 + strength);
    }
    if !light {
        motes(&mut p, art, t, play, air.blown, fade, flash);
    }
    // Far things first, behind everything that sits on the frame.
    drifting(&mut p, art, t, play, |near| near < 0.5, px);
    nest(&mut p, art, t, play, hero_a, px);
    lyre(&mut p, art, t, ang, &st, flash, fade, light);
    strands(&mut p, art, t, ang, &st, fade);
    perched(&mut p, art, t, ang, play, fade, px);
    released(&mut p, art, t, ang, play, fade, px);
    for (k, ids) in art.hero.iter().enumerate() {
        let d = hero(k, t, &g, play);
        if !light {
            p.oval(d.x + 5.0 * u, d.y + 9.0 * u, HERO[k].2 * 0.95 * u, HERO[k].2 * 0.8 * u, PINE, 0.34 * d.alpha);
        }
        p.tumble(*ids, d, px);
    }
    drifting(&mut p, art, t, play, |near| near == 0.5, px);
    flyer(&mut p, art, t, play, fade, down, &xy, px);
    drifting(&mut p, art, t, play, |near| near > 0.5, px);
    Frame { items: p.items, air }
}

/// The current's slow swing to either side, -1..1, as lyre.wgsl has it. `length`: the current's, design points.
fn ripple(at: f64, blown: f64, length: f64, phase: f64) -> f64 {
    (2.0 * PI * at * (length / 360.0).round() - blown * 0.022 + 0.7 + phase).sin()
}

fn drifting(p: &mut P, art: &Art, t: f64, play: Play, layer: impl Fn(f64) -> bool, px: f64) {
    for (k, s) in SLOTS.iter().enumerate().filter(|(k, s)| layer(s.near) && s.shown(*k, play.level)) {
        let d = s.adrift(k, t, &art.g, play, |at| art.way.share(at));
        let px = if s.near >= 1.0 { px * NEAR_SHARP } else { px };
        match s.kind {
            Kind::Leaf | Kind::Ember => p.tumble(art.slots[k], d, px),
            Kind::Feather => p.place(art.slots[k][0], d, 1.0, px),
            Kind::Seed => p.place(art.slots[k][0], d, s.size / 18.0, px),
        }
    }
}

/// Points of light carried along near the frame.
fn motes(p: &mut P, art: &Art, t: f64, play: Play, blown: f64, fade: f64, flash: f64) {
    let u = art.g.u;
    let [gl, gt, gw, _] = art.g.gap;
    for k in 0..MOTES {
        // Spread evenly, then each off its place: a seed of its own for the still too.
        let own = |c: u32| chance(play.seed.wrapping_add(0x51ED), 5000 + 8 * k + c);
        let size = 1.4 + 2.2 * (0.5 + 0.5 * own(0)).powi(2);
        let s = (f64::from(k) + 0.5 * own(1)) / f64::from(MOTES) * art.way.length + (blown * (0.22 + 0.07 * size) - 40.0) * u;
        let n = (36.0 + 18.0 * own(2) + 5.0 * (t * 1.4 + 3.0 * own(3)).sin()) * u;
        let [x, y] = art.way.at(s, n);
        let off = (gl - x).max(x - gl - gw).max(gt - y);
        let glint = 0.55 + 0.45 * (t * (2.2 + own(4)) + 6.0 * own(5)).sin();
        let a = smooth(0.0, 0.8, t - 0.8 - 0.4 * own(6)) * fade * glint * smooth(12.0 * u, 60.0 * u, off);
        p.dot(x, y, size * 2.6 * u, MINT, a * (0.34 + 0.3 * flash));
        p.dot(x, y, size * 0.9 * u, CORE, a * 0.85);
    }
}
