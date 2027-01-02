//! The heart: labelled axes, its Fourier circles tracing it in one lap, then thin rose glass growing in it from its middle
//! out, one beat and a line rippling away; beside it t = 0.00 … 6.28 in chalk.

use std::f64::consts::{PI, TAU};

use super::atlas::{Atlas, Tile};
use super::formula::{fall, figure, formula, it, Formula, Item, Lit, Style};
use super::light::{blur, Image};
use super::plate::Plate;
use super::play_times::{roll, smooth, some, BEAT, FILL, LAP, RIPPLE};
use super::prim::{Frame, Pen, GLASS, TRACE};
use super::text::{Fonts, Shape};
use super::{CHALK, INK, PINK, ROSE};
use crate::draw::{ease_in_out, ease_out, heart_points, win, Pt};
use crate::play::Play;

type C = (f64, f64);

/// The heart curve's Fourier series, largest circle first: (turns per lap, its arm).
fn terms() -> Vec<(i32, C)> {
    let n = 64;
    let z: Vec<C> = (0..n)
        .map(|i| {
            let s = TAU * f64::from(i) / f64::from(n);
            let y = 13.0 * s.cos() - 5.0 * (2.0 * s).cos() - 2.0 * (3.0 * s).cos() - (4.0 * s).cos();
            (16.0 * s.sin().powi(3), -y)
        })
        .collect();
    let mut out: Vec<(i32, C)> = (0..n)
        .map(|k| {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, &(a, b)) in z.iter().enumerate() {
                let ang = -TAU * f64::from(k) * i as f64 / f64::from(n);
                re += a * ang.cos() - b * ang.sin();
                im += a * ang.sin() + b * ang.cos();
            }
            (if k < n / 2 { k } else { k - n }, (re / f64::from(n), im / f64::from(n)))
        })
        .filter(|(_, c)| c.0.hypot(c.1) > 1e-6)
        .collect();
    out.sort_by(|a, b| b.1 .0.hypot(b.1 .1).total_cmp(&a.1 .0.hypot(a.1 .1)));
    out
}

/// The circles' centres along the chain, and its tip last, for a lap s in radians.
fn chain(terms: &[(i32, C)], s: f64) -> Vec<C> {
    let mut out = vec![(0.0, 0.0)];
    for &(k, (a, b)) in terms {
        let (c, sn) = ((f64::from(k) * s).cos(), (f64::from(k) * s).sin());
        let last = out[out.len() - 1];
        out.push((last.0 + a * c - b * sn, last.1 + a * sn + b * c));
    }
    out
}

type Drawn = (Tile, [f64; 4]);

/// The glass reaches this many times the heart's size, for its glow and ripple; the shader reads it too.
const OUT: f64 = 1.6;

pub struct Heart {
    u: f64,
    k: f64,
    pub origin: Pt,
    /// What it grows and beats about.
    pub middle: Pt,
    terms: Vec<(i32, C)>,
    line: Drawn,
    glass: Drawn,
    axes: Drawn,
    /// Points on the line, where the dust comes off.
    specks: Vec<Pt>,
}

impl Heart {
    pub fn new(centre: Pt, size: f64, u: f64, fonts: &Fonts, atlas: &mut Atlas) -> Self {
        let k = size / 34.0;
        let terms = terms();
        let origin = [centre[0], centre[1] + 2.5 * k];
        let middle = [centre[0], centre[1] + 3.5 * k];
        let traced: Vec<(Pt, f64)> = (0..=160)
            .map(|i| f64::from(i) / 160.0)
            .map(|s| (chain(&terms, TAU * s)[terms.len()], s))
            .map(|(z, s)| ([origin[0] + z.0 * k, origin[1] + z.1 * k], s))
            .collect();
        let mut line = Plate::new([centre[0] - 20.0 * k, centre[1] - 17.0 * k, 40.0 * k, 40.0 * k], u);
        line.trace(&traced);
        let line = line.done(atlas);
        let glass = glass(&heart_points(centre[0], centre[1], size, 240), middle, k, atlas);
        let axes = axes(origin, k, u, fonts, atlas);
        let specks = evenly(&traced.iter().map(|p| p.0).collect::<Vec<_>>(), 160);
        Self { u, k, origin, middle, terms, line, glass, axes, specks }
    }

    /// How far round the circles have gone, 0..1.
    pub fn lap(&self, t: f64) -> f64 {
        ease_in_out(win(t, LAP.0, LAP.1))
    }

    fn tip(&self, t: f64) -> Pt {
        let z = chain(&self.terms, self.lap(t) * TAU)[self.terms.len()];
        [self.origin[0] + z.0 * self.k, self.origin[1] + z.1 * self.k]
    }

    pub fn paint(&self, f: &mut Frame, t: f64, play: Play) {
        let gone = smooth(win(t, 4.25, 4.9));
        if gone >= 1.0 {
            return;
        }
        // Strong while the circles turn on them, then faint under the heart.
        let axes = ease_out(win(t, 0.3, 0.8)) * (1.0 - 0.45 * smooth(win(t, LAP.1 + 0.05, 3.1)));
        let reach = 1.05 * ease_out(win(t, 0.3, 0.95));
        f.tile(TRACE, self.axes.0, self.axes.1, [reach, 1.0, gone, -1.0], [(CHALK, axes), (INK, 0.0)]);
        let beat = 1.0 + 0.06 * (PI * smooth(win(t, BEAT.0, BEAT.1))).sin();
        let m = self.middle;
        let grown = |r: [f64; 4]| [m[0] + (r[0] - m[0]) * beat, m[1] + (r[1] - m[1]) * beat, r[2] * beat, r[3] * beat];
        let fill = ease_out(win(t, FILL.0, FILL.1));
        if fill > 0.0 {
            let k = win(t, RIPPLE.0, RIPPLE.1);
            f.tile(
                GLASS,
                self.glass.0,
                grown(self.glass.1),
                [1.06 * fill, gone, 1.0 + 0.36 * ease_out(k), 0.6 * (1.0 - k) * (k * 10.0).min(1.0)],
                [(ROSE, 1.0), (PINK, 1.0)],
            );
        }
        let lap = self.lap(t);
        if lap > 0.0 {
            f.tile(
                TRACE,
                self.line.0,
                grown(self.line.1),
                [if lap >= 1.0 { 1.1 } else { lap }, 480.0 * self.u, gone, 0.0],
                [(PINK, 1.0), ("#fff0f4", 1.0)],
            );
        }
        self.circles(f, t, lap * TAU);
        self.dust(f, t, play);
    }

    /// What falls from the nib, and the line coming off as specks at the end.
    fn dust(&self, f: &mut Frame, t: f64, play: Play) {
        let shed = some(play, 44);
        for j in 0..shed {
            let dice = [roll(play.seed, 900 + j, 5), roll(play.seed, 900 + j, 6)];
            let born = LAP.0 + (LAP.1 - LAP.0) * (j as f64 + dice[0]) / shed as f64;
            if t > born && t < born + 1.0 {
                fall(f, self.tip(born), t - born, self.u, dice, "#f7d9e2");
            }
        }
        let k = win(t, 4.22, 4.95);
        if k <= 0.0 {
            return;
        }
        for (i, at) in self.specks.iter().enumerate().step_by(if some(play, 2) == 2 { 1 } else { 2 }) {
            let dice = |ask: u32| roll(play.seed, 1000 + i, ask);
            let k = ((k - 0.35 * dice(7)) / (1.0 - 0.35 * dice(7))).clamp(0.0, 1.0);
            let out = [at[0] - self.middle[0], at[1] - self.middle[1]];
            // A little outward, then down and off to the side like the letters' dust.
            let far = (0.02 + 0.2 * dice(8) * dice(8)) * ease_out(k);
            let side = (4.0 + 30.0 * dice(11) * dice(11)) * k + 2.5 * (TAU * (dice(9) + 0.7 * k)).sin() * k;
            let down = (14.0 + 50.0 * dice(12)) * k.powf(1.7) - 4.0 * ease_out(k);
            let p = [at[0] + out[0] * far + side * self.u, at[1] + out[1] * far + down * self.u];
            let a = smooth(k / 0.15) * (1.0 - k * k);
            f.disc(p, (0.6 + 1.0 * dice(10).powi(2)) * self.u, 0.4, "#f7d9e2", 0.9 * a);
        }
    }

    /// The circles, quieter than the line they trace, and straight from their tip to both axes where x(t) and y(t) are.
    fn circles(&self, f: &mut Frame, t: f64, s: f64) {
        let grow = ease_out(win(t, 0.3, 0.75));
        let a = grow * (1.0 - smooth(win(t, LAP.1, LAP.1 + 0.5)));
        if a <= 0.0 {
            return;
        }
        let (u, k, o) = (self.u, self.k, self.origin);
        let links: Vec<Pt> = chain(&self.terms, s).into_iter().map(|z| [o[0] + z.0 * k * grow, o[1] + z.1 * k * grow]).collect();
        let tip = links[links.len() - 1];
        let pen = Pen { half: 0.55 * u, color: CHALK, alpha: 0.58 * a, reach: 3.0 * u, glow: CHALK, shine: 0.07 * a };
        for foot in [[tip[0], o[1]], [o[0], tip[1]]] {
            f.dashed(tip, foot, Pen { half: 0.5 * u, color: PINK, alpha: 0.5 * a, reach: 0.0, shine: 0.0, ..pen });
            f.glow(foot, 7.0 * u, PINK, 0.4 * a);
            f.glow(foot, 3.0 * u, "#fff6ee", 0.85 * a);
        }
        for (&(_, c), &centre) in self.terms.iter().zip(&links) {
            let r = c.0.hypot(c.1) * k * grow;
            if r > 1.5 * u {
                f.ring(centre, r, pen);
            }
        }
        f.stroke(&links, Pen { half: 0.7 * u, color: INK, alpha: 0.9 * a, reach: 3.0 * u, glow: CHALK, shine: 0.1 * a });
        for c in &links[..links.len() - 1] {
            f.disc(*c, 1.9 * u, 0.15, INK, 0.9 * a);
        }
        f.nib(tip, 1.25 * u, PINK, a);
    }
}

/// `n` points as far from each other along a line as they can be.
fn evenly(line: &[Pt], n: usize) -> Vec<Pt> {
    let long = |w: &[Pt]| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
    let all: f64 = line.windows(2).map(long).sum();
    let mut out = Vec::with_capacity(n);
    let mut gone = 0.0;
    for w in line.windows(2) {
        let d = long(w);
        while out.len() < n && out.len() as f64 * all / n as f64 <= gone + d {
            let k = (out.len() as f64 * all / n as f64 - gone) / d.max(1e-9);
            out.push([w[0][0] + (w[1][0] - w[0][0]) * k, w[0][1] + (w[1][1] - w[0][1]) * k]);
        }
        gone += d;
    }
    out
}

/// The glass worked out once: how far out each pixel is, 1 on the line (red and green), how thick it is there, its light.
fn glass(outline: &[Pt], middle: Pt, k: f64, atlas: &mut Atlas) -> Drawn {
    let ring: Vec<Pt> = outline.iter().chain(&outline[..1]).copied().collect();
    let polar = |p: Pt| ((p[1] - middle[1]).atan2(p[0] - middle[0]), (p[0] - middle[0]).hypot(p[1] - middle[1]));
    // The line's distance from the middle by angle.
    const TURN: usize = 720;
    let mut reach = vec![0.0f64; TURN];
    for s in ring.windows(2) {
        for j in 0..12 {
            let q = f64::from(j) / 12.0;
            let (a, r) = polar([s[0][0] + (s[1][0] - s[0][0]) * q, s[0][1] + (s[1][1] - s[0][1]) * q]);
            let at = (a / TAU).rem_euclid(1.0) * TURN as f64;
            reach[at as usize % TURN] = r;
        }
    }
    for i in 0..TURN * 2 {
        if reach[i % TURN] == 0.0 {
            reach[i % TURN] = reach[(i + TURN - 1) % TURN];
        }
    }
    let (x0, y0) = ((middle[0] - 24.0 * k).floor(), (middle[1] - 23.0 * k).floor());
    let (w, h) = ((48.0 * k).ceil() as usize, (48.0 * k).ceil() as usize);
    let out: Vec<f64> = (0..w * h)
        .map(|i| {
            let (a, r) = polar([x0 + (i % w) as f64 + 0.5, y0 + (i / w) as f64 + 0.5]);
            let at = (a / TAU).rem_euclid(1.0) * TURN as f64 - 0.5;
            let (lo, part) = (at.rem_euclid(TURN as f64) as usize % TURN, at.rem_euclid(1.0));
            r / (reach[lo] * (1.0 - part) + reach[(lo + 1) % TURN] * part)
        })
        .collect();
    let within: Vec<f32> = out.iter().map(|&v| ((1.0 - v) * 16.0 * k + 0.5).clamp(0.0, 1.0) as f32).collect();
    // How deep inside: 0 at the line, 1 where the glass is thickest.
    let soft = blur(&within, w, h, 3.4 * k);
    let depth: Vec<f32> = soft.iter().zip(&within).map(|(&s, &v)| ((s - 0.5) * 2.1).clamp(0.0, 1.0) * v).collect();
    let round = blur(&depth, w, h, 1.6 * k);
    let at = |x: usize, y: usize| f64::from(round[y.min(h - 1) * w + x.min(w - 1)]);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for (i, &v) in out.iter().enumerate() {
        let (x, y) = (i % w, i / w);
        // Lit from the upper left: that flank is lighter, the lower right one darker, and a soft light lies on its left lobe.
        let slope = [at(x + 1, y) - at(x.saturating_sub(1), y), at(x, y + 1) - at(x, y.saturating_sub(1))].map(|d| d * 2.0 * k);
        let flank = (slope[0] * 0.55 + slope[1] * 0.83).clamp(-1.0, 1.0);
        let lobe = [(x0 + x as f64 - middle[0]) / k + 7.5, (y0 + y as f64 - middle[1]) / k + 6.5];
        let soft = (-(lobe[0] * lobe[0] + 1.6 * lobe[1] * lobe[1]) / 34.0).exp();
        let far = (v / OUT).clamp(0.0, 1.0) * 65535.0;
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        rgba.extend([(far as u32 >> 8) as u8, (far as u32 & 255) as u8, byte(at(x, y)), byte(0.4 + 0.4 * flank + 0.3 * soft)]);
    }
    (atlas.add(&Image { w, h, rgba }), [x0, y0, w as f64, h as f64])
}

/// The axes with their ticks, names and numbers, drawn from the origin out.
fn axes(o: Pt, k: f64, u: f64, fonts: &Fonts, atlas: &mut Atlas) -> Drawn {
    let mut p = Plate::new([o[0] - 25.0 * k, o[1] - 20.0 * k, 50.0 * k, 38.0 * k], u);
    for (way, far) in [([1.0, 0.0], 21.0), ([-1.0, 0.0], 21.0), ([0.0, 1.0], 16.0), ([0.0, -1.0], 16.0)] {
        p.line(o, [o[0] + way[0] * far * k, o[1] + way[1] * far * k], 1.0 * u, 0.5, (0.0, 0.9));
    }
    for i in (-5i32..6).filter(|&i| i != 0) {
        let (tick, d) = (if i % 2 == 0 { 4.5 } else { 2.5 } * u, f64::from(i) * 4.0 * k);
        let when = f64::from(i).abs() * 0.18;
        p.line([o[0] + d, o[1] - tick], [o[0] + d, o[1] + tick], u, 0.5, (when, when));
        if i.abs() < 4 {
            p.line([o[0] - tick, o[1] + d], [o[0] + tick, o[1] + d], u, 0.5, (when, when));
        }
    }
    for (tip, back) in [([o[0] + 21.0 * k, o[1]], [-7.0 * u, 0.0]), ([o[0], o[1] - 16.0 * k], [0.0, 7.0 * u])] {
        // A slim solid head, hollow at its back.
        let at = |far: f64, side: f64| [tip[0] + back[0] * far + back[1] * side, tip[1] + back[1] * far + back[0] * side];
        let mut head = Shape::default();
        head.outline(&[tip, at(1.1, 0.42), at(0.8, 0.0), at(1.1, -0.42)]);
        p.shape(&head, 0.66, 0.9, false);
    }
    let mut names = Shape::default();
    let mut put = |text: &str, px: f64, x: f64, y: f64, align: f64| {
        let mut path = Shape::default();
        path.add_text(fonts, false, px, [0.0, 0.0], text);
        let r = path.rect();
        path.translate(x - r[2] * align - r[0], y - r[1] - r[3] / 2.0);
        names.add(&path);
    };
    for value in [-8.0, 8.0] {
        let text = format!("{value}").replace('-', "−");
        put(&text, 12.0 * u, o[0] + value * k, o[1] + 11.0 * u, 0.5);
        put(&text, 12.0 * u, o[0] - 7.0 * u, o[1] - value * k, 1.0);
    }
    put(&it("x"), 17.0 * u, o[0] + 21.0 * k + 2.0 * u, o[1] - 11.0 * u, 0.5);
    put(&it("y"), 17.0 * u, o[0] + 9.0 * u, o[1] - 16.0 * k + 2.0 * u, 0.0);
    p.letters(&names, 0.66, 0.7);
    p.done(atlas)
}

/// t = 0.00 … 6.28: each figure lit once, laid in whichever cell it sits in.
pub struct Readout {
    pub name: Formula,
    /// The figure, its picture (about a baseline starting at 0, 0) and its advance.
    figures: Vec<(char, Lit, f64)>,
    /// Where each cell starts, and how wide it is.
    cells: [(f64, f64); 4],
    base: f64,
}

impl Readout {
    pub fn new(at: Pt, px: f64, fonts: &Fonts, atlas: &mut Atlas) -> Self {
        let step = "0123456789".chars().map(|c| fonts.advance(false, px, &c.to_string())).fold(0.0, f64::max);
        let dot = fonts.advance(false, px, ".");
        let left = at[0] - (step * 3.0 + dot);
        let prefix = fonts.advance(false, px, &it("t")) + fonts.advance(false, px, " = ");
        let items = [Item::T(it("t"), true), Item::T(" = ".into(), false)];
        let name = formula(fonts, &items, px, [left - prefix, at[1]], Style { tint: CHALK, mark: PINK, ends: false }, atlas);
        let figures = "0123456789."
            .chars()
            .map(|ch| {
                let mut path = Shape::default();
                path.add_crisp(fonts, px, [0.0, 0.0], &ch.to_string());
                (ch, figure(px, &path, atlas), fonts.advance(false, px, &ch.to_string()))
            })
            .collect();
        let cells = [(left, step), (left + step, dot), (left + step + dot, step), (left + 2.0 * step + dot, step)];
        Self { name, figures, cells, base: at[1].round() }
    }

    pub fn paint(&self, f: &mut Frame, t: f64, value: f64) {
        let a = ease_out(win(t, 0.55, 0.8)) * (1.0 - smooth(win(t, LAP.1, LAP.1 + 0.5)));
        if a <= 0.0 {
            return;
        }
        for (ch, (left, wide)) in format!("{value:.2}").chars().zip(self.cells) {
            if let Some((_, lit, advance)) = self.figures.iter().find(|c| c.0 == ch) {
                let r = lit.rect;
                let at = [r[0] + (left + (wide - advance) / 2.0).round(), r[1] + self.base, r[2], r[3]];
                lit.paint(f, at, [1e6, 1.0, 0.0, 0.0], [(PINK, a), ("#fff2f7", 1.0)]);
            }
        }
    }
}
