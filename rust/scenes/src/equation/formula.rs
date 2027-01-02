//! The equations in chalk: set once, their letters, glow and the order they are written in kept in the atlas, written
//! stroke by stroke behind a point of light that sheds a few crumbs, crumbling at the end.

use std::f64::consts::TAU;

use super::atlas::{Atlas, Tile};
use super::light::{blur, Image};
use super::play_times::{hand, roll, smooth, some};
use super::prim::{Frame, HALO, WRITE};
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
const SPECKS: usize = 64;

/// Letters in one picture, red their chalk, blue how close a stroke is, green and alpha when the chalk gets there and, as
/// their highest bit, whether it is the accent's; and their glow in another.
pub struct Lit {
    pub tile: Tile,
    pub rect: [f64; 4],
    /// Their glow, at half the size, and the wider box it fills.
    pub glow: Tile,
    pub round: [f64; 4],
}

/// The chalk's way over the letters: each stroke's points, and when it is at each, 0..1.
#[derive(Default)]
struct Way {
    strokes: Vec<Vec<(Pt, f64)>>,
    /// How far it goes altogether, lifted from stroke to stroke too.
    long: f64,
}

impl Way {
    fn new(hand: &[Vec<Pt>], px: f64) -> Self {
        let far = |a: Pt, b: Pt| (b[0] - a[0]).hypot(b[1] - a[1]);
        let (mut strokes, mut long, mut last) = (Vec::new(), 0.0, None);
        for stroke in hand.iter().filter(|s| s.len() > 1) {
            long += last.map_or(0.0, |last| 0.12 * px + 0.3 * far(last, stroke[0]).min(px));
            let mut line = vec![(stroke[0], long)];
            for s in stroke.windows(2) {
                long += far(s[0], s[1]).max(0.03 * px);
                line.push((s[1], long));
            }
            last = stroke.last().copied();
            strokes.push(line);
        }
        let long = f64::max(long, 1e-6);
        strokes.iter_mut().flatten().for_each(|p| p.1 /= long);
        Self { strokes, long }
    }

    /// Where the chalk is at k, 0..1.
    fn at(&self, k: f64) -> Pt {
        let mut last = (self.strokes[0][0].0, 0.0);
        for &(p, t) in self.strokes.iter().flatten() {
            if t >= k {
                let q = ((k - last.1) / (t - last.1).max(1e-9)).clamp(0.0, 1.0);
                return [last.0[0] + (p[0] - last.0[0]) * q, last.0[1] + (p[1] - last.0[1]) * q];
            }
            last = (p, t);
        }
        last.0
    }

    /// For each pixel of the picture `ink` at x0, y0: when the chalk gets there, and how hard it presses, a little harder where
    /// a stroke starts and lighter where it is lifted.
    fn over(&self, px: f64, (x0, y0): (f64, f64), (w, h): (usize, usize), ink: &[f32]) -> Vec<(f32, f32)> {
        let all: Vec<(Pt, f64)> = self.strokes.iter().flatten().copied().collect();
        // Far from any stroke (the glow's outer part) with the one above or below it.
        let column = |x: usize| {
            let off = |p: &Pt| (p[0] - x0 - x as f64 - 0.5).abs();
            all.iter().min_by(|a, b| off(&a.0).total_cmp(&off(&b.0))).map_or(0.0, |p| p.1 as f32)
        };
        let row: Vec<(f32, f32)> = (0..w).map(|x| (column(x), 1.0)).collect();
        let mut out: Vec<(f32, f32)> = (0..h).flat_map(|_| row.iter().copied()).collect();
        let (far, core) = (0.4 * px, 0.05 * px);
        // Ink may be this much farther, as it is measured with what follows.
        let mut near: Vec<f64> = ink.iter().map(|&c| if c > 0.02 { far + 0.08 * px } else { far }).collect();
        let thick = |x: f64, y: f64| {
            let inside = x >= 0.0 && y >= 0.0 && x < w as f64 && y < h as f64;
            if inside { ink[y as usize * w + x as usize] } else { 0.0 }
        };
        for stroke in &self.strokes {
            let (from, to) = (stroke[0].1, stroke[stroke.len() - 1].1);
            for s in stroke.windows(2) {
                let ((a, ta), (b, tb)) = (s[0], s[1]);
                let span = |i: usize, from: f64, most: usize| {
                    let (lo, hi) = (a[i].min(b[i]) - far - from, a[i].max(b[i]) + far - from);
                    lo.clamp(0.0, most as f64) as usize..hi.ceil().clamp(0.0, most as f64) as usize
                };
                let ab = [b[0] - a[0], b[1] - a[1]];
                let len = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-12);
                let step = [0, 1].map(|i| ab[i] / len.sqrt() * 0.03 * px);
                for y in span(1, y0, h) {
                    for x in span(0, x0, w) {
                        let ap = [x0 + x as f64 + 0.5 - a[0], y0 + y as f64 + 0.5 - a[1]];
                        let k = ((ap[0] * ab[0] + ap[1] * ab[1]) / len).clamp(0.0, 1.0);
                        let d = [ap[0] - ab[0] * k, ap[1] - ab[1] * k];
                        // Where strokes cross, the first one's.
                        let d = (d[0] * d[0] + d[1] * d[1]).sqrt().max(core);
                        let i = y * w + x;
                        // Ink that does not go on this stroke's way for a bit is another one's that crosses it.
                        let d = if ink[i] > 0.02 && d < near[i] {
                            let goes_on = |way: f64| {
                                let at = |n: usize, i: usize| [x, y][i] as f64 + 0.5 + step[i] * way * n as f64;
                                (1..=4).take_while(|&n| thick(at(n, 0), at(n, 1)) > 0.4 * ink[i]).count()
                            };
                            let run = if d < 0.14 * px { goes_on(1.0).max(goes_on(-1.0)) } else { 0 };
                            d + 0.02 * px * (4 - run) as f64
                        } else {
                            d
                        };
                        if d < near[i] {
                            near[i] = d;
                            let t = ta + (tb - ta) * k;
                            let along = (t - from) / (to - from).max(1e-9);
                            let press = 0.92 + 0.08 * (1.0 - smooth(along / 0.25)) - 0.2 * smooth((along - 0.7) / 0.3);
                            out[i] = (t as f32, press as f32);
                        }
                    }
                }
            }
        }
        // A pixel or two of ink on their own, out of turn with what is round them, go with their thickest neighbour.
        let turn = 0.3 * px / self.long;
        let first = out.clone();
        for i in (0..w * h).filter(|&i| ink[i] > 0.02 && (1..w - 1).contains(&(i % w)) && (1..h - 1).contains(&(i / w))) {
            let round = [i - w - 1, i - w, i - w + 1, i - 1, i + 1, i + w - 1, i + w, i + w + 1];
            let with = round.iter().filter(|&&j| ink[j] > 0.02 && f64::from((first[j].0 - first[i].0).abs()) < turn).count();
            if with < 2 {
                out[i] = round.into_iter().max_by(|&a, &b| ink[a].total_cmp(&ink[b])).map_or(first[i], |j| first[j]);
            }
        }
        out
    }
}

pub struct Formula {
    lit: Lit,
    way: Way,
    pub bbox: [f64; 4],
    /// Points on the letters, where the dust comes off, and when the chalk was there.
    specks: Vec<(Pt, f64)>,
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

impl Lit {
    /// Its glow and then its letters, moved by `by`.
    pub fn paint(&self, f: &mut Frame, by: Pt, how: [f64; 4], colors: [(&str, f64); 2]) {
        let moved = |r: [f64; 4]| [r[0] + by[0], r[1] + by[1], r[2], r[3]];
        f.tile(HALO, self.glow, moved(self.round), how, colors);
        f.tile(WRITE, self.tile, moved(self.rect), how, colors);
    }
}

/// The picture of letters set as shapes, and for whoever wants to pick points on it its ink and when that is written.
fn light_up(px: f64, ink: &Shape, accent: &Shape, way: &Way, atlas: &mut Atlas) -> (Lit, Vec<f32>, Vec<(f32, f32)>) {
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
    let over = way.over(px, (x0, y0), (w, h), &all);
    // The glow is a picture of its own, half the size: it comes evenly, whichever stroke is the nearest, and lies under
    // strokes not written yet as well.
    let early: Vec<f32> = (0..sw * sh).map(|i| over[i / sw * 2 * w + i % sw * 2].0).collect();
    let soft = blur(&early, sw, sh, px * 0.16);
    let glow = (0..sw * sh)
        .flat_map(|i| {
            let when = (soft[i].clamp(0.0, 1.0) * 65535.0) as u32;
            [(when >> 8) as u8, (when & 255) as u8, byte(near[i] * 0.9 + far[i] * 0.75), 255]
        })
        .collect();
    let glow = atlas.add(&Image { w: sw, h: sh, rgba: glow });
    // The letters themselves need little round them.
    let edge = (px * 0.5) as usize;
    let (tw, th) = (w - 2 * edge, h - 2 * edge);
    let rgba = (0..tw * th)
        .map(|i| (i % tw + edge, i / tw + edge))
        .flat_map(|(x, y)| {
            let i = y * w + x;
            let (when, press) = over[i];
            let bits = (when.clamp(0.0, 1.0) * 32767.0) as u32 | u32::from(green[i] > red[i]) << 15;
            [byte(all[i] * press), (bits >> 8) as u8, byte(grown(&near, x, y)), (bits & 255) as u8]
        })
        .collect();
    let tile = atlas.add(&Image { w: tw, h: th, rgba });
    let rect = [x0 + edge as f64, y0 + edge as f64, tw as f64, th as f64];
    (Lit { tile, rect, glow, round: [x0, y0, w as f64, h as f64] }, all, over)
}

/// One letter in the accent's color, there all at once: a figure that is swapped for the next.
pub fn figure(px: f64, letter: &Shape, atlas: &mut Atlas) -> Lit {
    light_up(px, &Shape::default(), letter, &Way::new(&letter.hand, px), atlas).0
}

/// Letters already set as shapes, ready to be written.
pub fn lit(px: f64, ink: &Shape, accent: &Shape, style: Style, atlas: &mut Atlas) -> Formula {
    let mut both = ink.clone();
    both.add(accent);
    let bbox = both.rect();
    let way = Way::new(&both.hand, px);
    let (lit, all, over) = light_up(px, ink, accent, &way, atlas);
    let w = lit.round[2] as usize;
    let hits: Vec<usize> = (0..all.len()).filter(|&i| all[i] > 0.5).collect();
    let count = hits.len().min(SPECKS);
    // One in every stretch of the ink, in an order that leaves any first half of them spread out.
    let pick = |i: usize| {
        hits[((((i * 13) % SPECKS) as f64 + roll(5, i, 1)) / SPECKS as f64 * hits.len() as f64) as usize % hits.len()]
    };
    let specks = (0..count)
        .map(pick)
        .map(|i| ([lit.round[0] + (i % w) as f64 + 0.5, lit.round[1] + (i / w) as f64 + 0.5], f64::from(over[i].0)))
        .collect();
    Formula { lit, way, bbox, specks, px, tint: style.tint, mark: style.mark, left: 0.0 }
}

/// An equation set px high, its baseline starting at `at` (ending there, if `ends`).
pub fn formula(fonts: &Fonts, items: &[Item], px: f64, at: Pt, style: Style, atlas: &mut Atlas) -> Formula {
    let (mut ink, mut accent) = (Shape::default(), Shape::default());
    let small = px * 0.62;
    // A root's and a fraction's bar, on whole pixels too.
    let bar = (px * 0.055).round().max(1.0);
    let mut x = 0.0;
    let mut last = (0.0, 0.0, 0.0);
    let mut script: Option<(bool, f64)> = None;
    // Ink and accent in the order they are written.
    let mut hand = Vec::new();
    for item in items {
        let mut next_script = None;
        match item {
            Item::T(text, acc) | Item::Han(text, acc) => {
                let han = matches!(item, Item::Han(..));
                let out = if *acc { &mut accent } else { &mut ink };
                let at = [x, 0.0];
                let advance = if han { out.add_text(fonts, true, px, at, text) } else { out.add_crisp(fonts, px, at, text) };
                last = (x, x + advance, px * 0.66);
                x += advance;
            }
            Item::Sup(text) | Item::Sub(text) => {
                let sup = matches!(item, Item::Sup(_));
                let stacked = script.is_some_and(|(s, _)| s != sup);
                let left = if stacked { script.map_or(x, |s| s.1) } else { x };
                let advance =
                    ink.add_crisp(fonts, small, [left + px * 0.03, if sup { -px * 0.42 } else { px * 0.24 }], text);
                x = f64::max(x, left + px * 0.03 + advance);
                next_script = Some((sup, left));
            }
            Item::Under(text) => {
                let advance = fonts.advance(false, small, text);
                let middle = (last.0 + last.1) / 2.0;
                ink.add_crisp(fonts, small, [middle - advance / 2.0, last.2], text);
                x = f64::max(x, middle + advance / 2.0);
            }
            Item::Root(text) => {
                let mut sign = Shape::default();
                let wide = sign.add_crisp(fonts, px, [x, 0.0], "√");
                let top = if sign.is_empty() { -px * 0.8 } else { sign.rect()[1] };
                ink.add(&sign);
                x += wide;
                let advance = fonts.advance(false, px, text);
                ink.add_rect(x - px * 0.04, top.round(), advance + px * 0.1, bar);
                ink.add_crisp(fonts, px, [x + px * 0.03, 0.0], text);
                x += advance + px * 0.1;
            }
            Item::Frac(top, bottom) => {
                let fp = px * 0.74;
                let (a, b) = (fonts.advance(false, fp, top), fonts.advance(false, fp, bottom));
                let span = a.max(b) + px * 0.24;
                let axis = -px * 0.3;
                ink.add_rect(x + px * 0.04, (axis - px * 0.03).round(), span - px * 0.08, bar);
                ink.add_crisp(fonts, fp, [x + (span - a) / 2.0, axis - px * 0.16], top);
                ink.add_crisp(fonts, fp, [x + (span - b) / 2.0, axis + px * 0.16 + fonts.ascent(false, fp) * 0.78], bottom);
                x += span;
            }
        }
        script = next_script;
        hand.append(&mut ink.hand);
        hand.append(&mut accent.hand);
    }
    ink.hand = hand;
    // The line they stand on lies between two pixels, so their feet are sharp.
    let at = [if style.ends { at[0] - x } else { at[0] }, at[1].round()];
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

/// A crumb that came off the chalk at `from`, `age` seconds ago: it falls, faster and faster.
pub fn fall(f: &mut Frame, from: Pt, age: f64, u: f64, dice: [f64; 2], color: &str) {
    const LASTS: f64 = 0.85;
    if !(0.0..LASTS).contains(&age) {
        return;
    }
    let k = age / LASTS;
    let at =
        [from[0] + (dice[0] - 0.5) * 16.0 * u * k.sqrt(), from[1] + (6.0 * age + 62.0 * age * age) * u * (0.6 + 0.8 * dice[1])];
    f.disc(at, (0.45 + 0.55 * dice[1]) * u, 0.4, color, 0.6 * (age * 14.0).min(1.0) * (1.0 - k));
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
        let gone = win(t, leaves, over);
        // A little over the last stretch of its way, each stroke comes up to its full strength.
        let fresh = 14.0 * u / self.way.long;
        // The hand's own path is quicker than an eye follows: the light keeps to its middle.
        let nib = |t: f64| {
            let at: [Pt; 5] = std::array::from_fn(|i| self.way.at(hand(win(t + (i as f64 - 2.0) * 0.02, start, end))));
            [0, 1].map(|axis| at.iter().map(|p| p[axis]).sum::<f64>() / 5.0)
        };
        if gone < 1.0 {
            // The chalk's brightness goes out over the last strokes, not at once.
            let writing = 1.0 - smooth(win(t, end - 0.05, end + 0.25));
            let how = [hand(write) * (1.0 + fresh), 1.0 / fresh, gone, writing];
            self.lit.paint(f, [0.0, 0.0], how, [(self.tint, 1.0), (self.mark, 1.0)]);
            f.nib(nib(t), u, self.tint, smooth(win(t, start, start + 0.08)) * (1.0 - smooth(win(t, end - 0.06, end + 0.06))));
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
            self.crumble(f, gone, u, play, index);
        }
    }

    /// Its dust: loosened in the order it was written, it hangs for a moment, sinks and drifts off.
    fn crumble(&self, f: &mut Frame, k: f64, u: f64, play: Play, index: usize) {
        let s = self.px / 26.0;
        // A short formula sheds fewer, so they never make a block.
        let count = SPECKS.min((self.bbox[2] / self.px * 12.0) as usize);
        for (i, &(at, when)) in self.specks.iter().take(some(play, count)).enumerate() {
            let dice = |ask: u32| roll(play.seed, index * 70 + i, ask);
            let delay = 0.3 * when + 0.15 * dice(7);
            let k = ((k - delay) / (1.0 - delay)).clamp(0.0, 1.0);
            let a = smooth(k / 0.15) * (1.0 - k * k);
            let p = [
                at[0] + ((6.0 + 22.0 * dice(9) * dice(9)) * k + 2.5 * (TAU * (dice(10) + 0.7 * k)).sin() * k) * s,
                at[1] + (-7.0 * dice(11) * ease_out(k) + (14.0 + 32.0 * dice(8)) * k.powf(1.7)) * s,
            ];
            f.disc(p, (0.6 + 0.9 * dice(12) * dice(12)) * s.max(0.9 * u), 0.35, INK, 0.9 * a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Written pixels nobody would take for a part of a stroke: one or two that touch no other written one.
    fn alone(written: &[bool], w: usize) -> Vec<usize> {
        let mut seen = vec![false; written.len()];
        let mut out = Vec::new();
        for first in (0..written.len()).filter(|&i| written[i]) {
            let (mut all, mut next) = (Vec::new(), vec![first]);
            while let Some(i) = next.pop() {
                if seen[i] || !written[i] {
                    continue;
                }
                seen[i] = true;
                all.push(i);
                next.extend([i - w - 1, i - w, i - w + 1, i - 1, i + 1, i + w - 1, i + w, i + w + 1]);
            }
            if (1..3).contains(&all.len()) {
                out.extend(all);
            }
        }
        out
    }

    /// Where strokes cross, the second one's ink beside the first once showed as beads on it before its turn.
    #[test]
    fn no_bead_shows_before_its_stroke() {
        let Ok(fonts) = Fonts::load() else { return };
        for (text, han) in [("心", true), ("动", true), ("4", false), ("5", false), ("t", false), ("+", false), ("θ", false)] {
            for px in [31.0, 36.4] {
                let mut shape = Shape::default();
                shape.add_text(&fonts, han, px, [8.0, 50.0], text);
                let (w, h) = (64, 72);
                let ink = shape.raster(0.0, 0.0, w, h, 1.0);
                let over = Way::new(&shape.hand, px).over(px, (0.0, 0.0), (w, h), &ink);
                let written = |k: f32| (0..w * h).map(|i| ink[i] > 0.25 && over[i].0 < k).collect::<Vec<_>>();
                // A letter takes some three frames, so what stands alone for a fifth of it is hardly seen.
                let steps: Vec<Vec<usize>> = (1..=30).map(|i| alone(&written(i as f32 / 30.0), w)).collect();
                for (i, some) in steps.windows(7).enumerate() {
                    let stays: Vec<_> = some[0].iter().filter(|i| some.iter().all(|s| s.contains(i))).collect();
                    let at: Vec<_> = stays.iter().map(|&i| (i % w, i / w)).collect();
                    assert!(at.is_empty(), "{text} at {px} px: {at:?} stand alone from {i}/30 on");
                }
            }
        }
    }
}
