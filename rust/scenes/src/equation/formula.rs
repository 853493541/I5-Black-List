//! The equations in chalk: set once, their letters, glow and smears kept in the atlas, written on left to
//! right behind a nib of light that sheds dust, crumbling at the end.

use std::f64::consts::PI;

use super::atlas::{Atlas, Tile};
use super::light::{blur, Image};
use super::play_times::{hand, roll, smooth, some};
use super::prim::{Frame, WRITE};
use super::text::{Fonts, Shape};
use super::INK;
use crate::draw::{ease_out, win, Pt};
use crate::play::Play;

/// One piece of an equation: text (accent?), Han text (accent?), sup, sub, a line centred under
/// the piece before, a square root, a fraction.
pub enum Item {
    T(String, bool),
    Han(String, bool),
    Sup(String),
    Sub(String),
    Under(String),
    Root(String),
    Frac(String, String),
}

/// Letters as Cambria Math sets variables: in math italic, from Unicode's own alphabet.
pub fn it(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            'h' => 'ℎ',
            'a'..='z' => char::from_u32(0x1D44E + ch as u32 - 'a' as u32).unwrap_or(ch),
            'θ' => '\u{1d703}',
            'π' => '\u{1d70b}',
            'φ' => '\u{1d711}',
            _ => ch,
        })
        .collect()
}

/// A formula's letters fly off as this many specks.
const SPECKS: usize = 34;

/// Letters and their glow in one picture: red ink, green accent, blue glow, alpha smear.
pub struct Lit {
    pub tile: Tile,
    pub rect: [f64; 4],
}

pub struct Formula {
    lit: Lit,
    pub bbox: [f64; 4],
    /// Points on the letters, where the dust comes off.
    specks: Vec<Pt>,
    px: f64,
    tint: &'static str,
    mark: &'static str,
    pub left: f64,
}

pub struct Style {
    pub tint: &'static str,
    pub mark: &'static str,
    /// The baseline ends at `at` instead of starting there.
    pub ends: bool,
}

/// The picture of letters set as shapes, and its ink for whoever wants to pick points on it.
pub fn light_up(px: f64, ink: &Shape, accent: &Shape, atlas: &mut Atlas) -> (Lit, Vec<f32>) {
    let mut both = ink.clone();
    both.add(accent);
    let r = both.rect();
    let (x0, y0) = ((r[0] - px * 0.7).floor(), (r[1] - px * 0.7).floor());
    // Even, so the glow is worked out at half the size.
    let even = |v: f64| (v / 2.0).ceil() as usize * 2;
    let (w, h) = (even(r[0] + r[2] + px * 0.7 - x0), even(r[1] + r[3] + px * 0.7 - y0));
    let (red, green) = (ink.raster(x0, y0, w, h, 1.0), accent.raster(x0, y0, w, h, 1.0));
    let all: Vec<f32> = red.iter().zip(&green).map(|(&a, &b)| a.max(b)).collect();
    let (sw, sh) = (w / 2, h / 2);
    let at = |x: usize, y: usize| all[y * w + x];
    let small: Vec<f32> = (0..sw * sh)
        .map(|i| (i % sw * 2, i / sw * 2))
        .map(|(x, y)| (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0)
        .collect();
    let (near, far) = (blur(&small, sw, sh, px * 0.05), blur(&small, sw, sh, px * 0.2));
    let smear = drag(&small, sw, (px * 0.45) as usize);
    let glow: Vec<f32> = near.iter().zip(&far).map(|(&a, &b)| a * 0.9 + b * 0.75).collect();
    // Back to full size, smoothly.
    let grown = |a: &[f32], x: usize, y: usize| {
        let step = |v: usize, n: usize| {
            let q = (v as f32 - 0.5) / 2.0;
            let lo = q.floor().max(0.0);
            (lo as usize, (lo as usize + 1).min(n - 1), (q - lo).max(0.0))
        };
        let ((xa, xb, fx), (ya, yb, fy)) = (step(x, sw), step(y, sh));
        let row = |y: usize| a[y * sw + xa] * (1.0 - fx) + a[y * sw + xb] * fx;
        row(ya) * (1.0 - fy) + row(yb) * fy
    };
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let rgba = (0..w * h)
        .flat_map(|i| [byte(red[i]), byte(green[i]), byte(grown(&glow, i % w, i / w)), byte(grown(&smear, i % w, i / w))])
        .collect();
    let tile = atlas.add(&Image { w, h, rgba });
    (Lit { tile, rect: [x0, y0, w as f64, h as f64] }, all)
}

/// Dragged to the right and a little down, as by the side of a hand.
fn drag(a: &[f32], w: usize, far: usize) -> Vec<f32> {
    let mut out = vec![0.0; a.len()];
    for (y, line) in out.chunks_mut(w).enumerate() {
        let from = &a[y.saturating_sub(2) * w..][..w];
        let mut kept = 0.0;
        for (x, v) in line.iter_mut().enumerate() {
            kept += (from[x] - kept) / far.max(1) as f32;
            *v = kept * 1.6;
        }
    }
    out
}

/// Letters already set as shapes, ready to be written.
pub fn lit(px: f64, ink: &Shape, accent: &Shape, style: Style, atlas: &mut Atlas) -> Formula {
    let mut both = ink.clone();
    both.add(accent);
    let bbox = both.rect();
    let (lit, all) = light_up(px, ink, accent, atlas);
    let w = lit.rect[2] as usize;
    let hits: Vec<usize> = (0..all.len()).filter(|&i| all[i] > 0.5).collect();
    let count = hits.len().min(SPECKS);
    // One in every stretch of the ink, in an order that leaves any first half of them spread out.
    let pick = |i: usize| {
        hits[((((i * 13) % SPECKS) as f64 + roll(5, i, 1)) / SPECKS as f64 * hits.len() as f64) as usize % hits.len()]
    };
    let specks =
        (0..count).map(pick).map(|i| [lit.rect[0] + (i % w) as f64 + 0.5, lit.rect[1] + (i / w) as f64 + 0.5]).collect();
    Formula { lit, bbox, specks, px, tint: style.tint, mark: style.mark, left: 0.0 }
}

/// An equation set px high, its baseline starting at `at` (ending there, if `ends`).
pub fn formula(fonts: &Fonts, items: &[Item], px: f64, at: Pt, style: Style, atlas: &mut Atlas) -> Formula {
    let (mut ink, mut accent) = (Shape::default(), Shape::default());
    let small = px * 0.62;
    let mut x = 0.0;
    let mut last = (0.0, 0.0, 0.0);
    let mut script: Option<(bool, f64)> = None;
    for item in items {
        let mut next_script = None;
        match item {
            Item::T(text, acc) | Item::Han(text, acc) => {
                let han = matches!(item, Item::Han(..));
                let out = if *acc { &mut accent } else { &mut ink };
                let advance = out.add_text(fonts, han, px, [x, 0.0], text);
                last = (x, x + advance, px * 0.66);
                x += advance;
            }
            Item::Sup(text) | Item::Sub(text) => {
                let sup = matches!(item, Item::Sup(_));
                let stacked = script.is_some_and(|(s, _)| s != sup);
                let left = if stacked { script.map_or(x, |s| s.1) } else { x };
                let advance =
                    ink.add_text(fonts, false, small, [left + px * 0.03, if sup { -px * 0.42 } else { px * 0.24 }], text);
                x = f64::max(x, left + px * 0.03 + advance);
                next_script = Some((sup, left));
            }
            Item::Under(text) => {
                let advance = fonts.advance(false, small, text);
                let middle = (last.0 + last.1) / 2.0;
                ink.add_text(fonts, false, small, [middle - advance / 2.0, last.2], text);
                x = f64::max(x, middle + advance / 2.0);
            }
            Item::Root(text) => {
                let mut sign = Shape::default();
                let wide = sign.add_text(fonts, false, px, [x, 0.0], "√");
                let top = if sign.is_empty() { -px * 0.8 } else { sign.rect()[1] };
                ink.add(&sign);
                x += wide;
                let advance = fonts.advance(false, px, text);
                ink.add_rect(x - px * 0.04, top, advance + px * 0.1, px * 0.055);
                ink.add_text(fonts, false, px, [x + px * 0.03, 0.0], text);
                x += advance + px * 0.1;
            }
            Item::Frac(top, bottom) => {
                let fp = px * 0.74;
                let (a, b) = (fonts.advance(false, fp, top), fonts.advance(false, fp, bottom));
                let span = a.max(b) + px * 0.24;
                let axis = -px * 0.3;
                ink.add_rect(x + px * 0.04, axis - px * 0.03, span - px * 0.08, px * 0.055);
                ink.add_text(fonts, false, fp, [x + (span - a) / 2.0, axis - px * 0.16], top);
                ink.add_text(
                    fonts,
                    false,
                    fp,
                    [x + (span - b) / 2.0, axis + px * 0.16 + fonts.ascent(false, fp) * 0.78],
                    bottom,
                );
                x += span;
            }
        }
        script = next_script;
    }
    let at = if style.ends { [at[0] - x, at[1]] } else { at };
    ink.translate(at[0], at[1]);
    accent.translate(at[0], at[1]);
    let mut f = lit(px, &ink, &accent, style, atlas);
    f.left = at[0];
    f
}

/// A left curly brace in a chalk line, its point at x's left, from top to bottom.
pub fn brace(x: f64, top: f64, bottom: f64, px: f64) -> Shape {
    let wide = px * 0.34;
    let middle = (top + bottom) / 2.0;
    let bend = (wide * 0.9).min((bottom - top) / 6.0);
    let (stem, tip) = (x - wide * 0.5, x - wide);
    let mut points = vec![[x, top]];
    let quad = |c: Pt, b: Pt, points: &mut Vec<Pt>| {
        let a = *points.last().expect("starts with a point");
        points.extend((1..=16).map(|i| super::text::quad_at(a, c, b, f64::from(i) / 16.0)));
    };
    quad([stem, top], [stem, top + bend], &mut points);
    points.push([stem, middle - bend]);
    quad([stem, middle], [tip, middle], &mut points);
    quad([stem, middle], [stem, middle + bend], &mut points);
    points.push([stem, bottom - bend]);
    quad([stem, bottom], [x, bottom], &mut points);
    let mut shape = Shape::default();
    shape.add_stroke(points, px * 0.065 / 2.0);
    shape
}

/// Dust that came off a nib at `from`, `age` seconds ago: it falls, spreading.
pub fn fall(f: &mut Frame, from: Pt, age: f64, u: f64, dice: [f64; 2], color: &str) {
    const LASTS: f64 = 0.95;
    if !(0.0..LASTS).contains(&age) {
        return;
    }
    let k = age / LASTS;
    let at =
        [from[0] + (dice[0] - 0.5) * 26.0 * u * k.sqrt(), from[1] + (14.0 * age + 46.0 * age * age) * u * (0.6 + 0.8 * dice[1])];
    f.disc(at, (0.6 + 0.8 * dice[1]) * u, 0.4, color, 0.75 * (age * 14.0).min(1.0) * (1.0 - k));
}

impl Formula {
    /// Drawn from `start` to `end`, crumbling from `leaves` until `over`; `index` tells one formula's dice from another's.
    pub fn paint(
        &self,
        f: &mut Frame,
        t: f64,
        u: f64,
        play: Play,
        index: usize,
        (start, end, leaves, over): (f64, f64, f64, f64),
    ) {
        let write = win(t, start, end);
        if write <= 0.0 {
            return;
        }
        let gone = smooth(win(t, leaves, over));
        let (r, b) = (self.lit.rect, self.bbox);
        let feather = 22.0 * u;
        let front = |t: f64| r[0] + (r[2] + feather) * hand(win(t, start, end));
        let nib = |t: f64| {
            let k = (t * 17.0 + index as f64 * 2.1).sin() * 0.6 + (t * 29.0).sin() * 0.4;
            [(front(t) - feather * 0.6).clamp(b[0], b[0] + b[2]), b[1] + b[3] * (0.5 + 0.32 * k)]
        };
        if gone < 1.0 {
            // The nib's heat goes out over the last strokes, not at once.
            let writing = 1.0 - smooth(win(t, end - 0.05, end + 0.25));
            let shimmer = 0.93 + 0.07 * (t * 2.2 + index as f64).sin();
            f.tile(WRITE, self.lit.tile, r, [front(t), feather, gone, writing], [(self.tint, 1.0), (self.mark, shimmer)]);
            let held = smooth(win(t, start, start + 0.08)) * (1.0 - smooth(win(t, end - 0.08, end)));
            f.glow(nib(t), 15.0 * u, self.tint, 0.6 * held);
            f.glow(nib(t), 5.0 * u, "#ffffff", held);
        }
        let shed = some(play, 12);
        for j in 0..shed {
            let dice = [roll(play.seed, index * 40 + j, 5), roll(play.seed, index * 40 + j, 6)];
            let born = start + (end - start) * (j as f64 + dice[0]) / shed as f64;
            if t > born {
                fall(f, nib(born), t - born, u, dice, INK);
            }
        }
        if gone > 0.0 {
            self.crumble(f, win(t, leaves, over), u, play, index);
        }
    }

    fn crumble(&self, f: &mut Frame, k: f64, u: f64, play: Play, index: usize) {
        let s = self.px / 26.0;
        let b = self.bbox;
        // A short formula sheds fewer, so they never make a block.
        let count = SPECKS.min((b[2] / self.px * 9.0) as usize);
        for (i, at) in self.specks.iter().take(some(play, count)).enumerate() {
            // Outward from the middle.
            let out = [(at[0] - b[0]) / b[2] - 0.5, (at[1] - b[1]) / b[3] - 0.5]
                .map(|v| v * (20.0 + 50.0 * roll(play.seed, index * 40 + i, 12)) * s);
            let dice = |ask: u32| roll(play.seed, index * 40 + i, ask);
            let delay = 0.4 * dice(7);
            let k = ((k - delay) / (1.0 - delay)).clamp(0.0, 1.0);
            let a = (PI * k).sin() * (1.0 - k * 0.4);
            let r = (0.7 + 1.1 * dice(8) * dice(8)) * s;
            let p = [
                at[0] + out[0] * ease_out(k) + (dice(9) - 0.5) * 24.0 * s * k,
                at[1] + out[1] * ease_out(k) - (12.0 + 30.0 * dice(10)) * s * ease_out(k) + 20.0 * s * k * k,
            ];
            f.disc(p, r, 0.35, INK, 0.85 * a);
            if r > 1.3 * u {
                f.glow(p, r * 4.5, self.tint, 0.4 * a);
            }
        }
    }
}
