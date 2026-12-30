//! The two gold drawings: the cardioid on its polar grid, and the golden spiral through its squares.

use std::f64::consts::PI;

use super::atlas::{Atlas, Tile};
use super::plate::Plate;
use super::play_times::{crumbled, hand, roll, smooth, some};
use super::prim::{Frame, Pen, TRACE};
use super::text::{Fonts, Shape};
use super::GOLD;
use crate::draw::{ease_out, win, Pt};
use crate::play::Play;

type Rect = [f64; 4];
const CREAM: &str = "#fff1c9";

pub struct Sketch {
    tile: Tile,
    rect: Rect,
    line: Vec<(Pt, f64)>,
    /// The line's length, for its grain.
    long: f64,
    /// Tells its dice from the other's.
    dice: usize,
    u: f64,
}

impl Sketch {
    /// Where the nib is, 0..1 of the way.
    fn at(&self, k: f64) -> Pt {
        let i = self.line.partition_point(|p| p.1 < k).clamp(1, self.line.len() - 1);
        let ((a, ta), (b, tb)) = (self.line[i - 1], self.line[i]);
        let q = ((k - ta) / (tb - ta).max(1e-9)).clamp(0.0, 1.0);
        [a[0] + (b[0] - a[0]) * q, a[1] + (b[1] - a[1]) * q]
    }

    /// The drawing as far as it has got between `start` and `end`, its nib and the dust it sheds; `lines` as the
    /// shader's trace has it.
    fn paint(&self, f: &mut Frame, t: f64, play: Play, (start, end): (f64, f64), lines: f64) {
        let index = self.dice;
        let way = |t: f64| hand(win(t, start, end));
        let front = if t >= end { 1.1 } else { way(t) };
        f.tile(TRACE, self.tile, self.rect, [front, self.long, crumbled(t), lines], [(GOLD, 1.0), (CREAM, 1.0)]);
        let held = smooth(win(t, start, start + 0.1)) * (1.0 - smooth(win(t, end - 0.05, end + 0.2)));
        f.glow(self.at(way(t)), 17.0 * self.u, GOLD, 0.8 * held);
        f.glow(self.at(way(t)), 5.0 * self.u, "#ffffff", held);
        let shed = some(play, 24);
        for j in 0..shed {
            let dice = [roll(play.seed, index + j, 5), roll(play.seed, index + j, 6)];
            let born = start + (end - start) * (j as f64 + dice[0]) / shed as f64;
            if t > born {
                super::formula::fall(f, self.at(way(born)), t - born, self.u, dice, "#ffe9b8");
            }
        }
        let k = win(t, 4.25, 4.95);
        for j in (0..some(play, 40)).filter(|_| k > 0.0) {
            let dice = |ask: u32| roll(play.seed, index + j, ask);
            let k = ((k - 0.4 * dice(7)) / (1.0 - 0.4 * dice(7))).clamp(0.0, 1.0);
            let from = self.at((j as f64 * 0.618_034 + dice(8) * 0.02).fract());
            let p = [from[0] + (dice(9) - 0.5) * 34.0 * self.u * k, from[1] + (24.0 * dice(10) - 16.0) * self.u * k];
            f.disc(p, (0.7 + dice(11)) * self.u, 0.4, "#ffe9b8", 0.85 * (PI * k).sin());
        }
    }
}

pub struct Polar {
    sketch: Sketch,
    o: Pt,
    s: f64,
}

impl Polar {
    pub fn new(o: Pt, s: f64, u: f64, atlas: &mut Atlas) -> Self {
        let far = s * 2.3;
        let mut plate = Plate::new([o[0] - far, o[1] - far, far * 2.0, far * 2.0], u);
        for i in 1..5 {
            plate.ring(o, s * 0.5 * f64::from(i), 0.95 * u, if i % 2 == 0 { 0.34 } else { 0.19 });
        }
        for i in 0..12 {
            let a = f64::from(i) * PI / 6.0;
            plate.line(
                o,
                [o[0] + a.cos() * s * 2.15, o[1] - a.sin() * s * 2.15],
                0.95 * u,
                if i % 3 == 0 { 0.34 } else { 0.17 },
                (0.0, 0.0),
            );
        }
        let line: Vec<_> =
            (0..=150).map(|i| f64::from(i) / 150.0).map(|k| (Self::curve(o, s, k * 2.0 * PI - PI / 2.0), k)).collect();
        plate.trace(&line);
        let (tile, rect) = plate.done(atlas);
        Self { sketch: Sketch { tile, rect, line, long: 330.0 * u, dice: 1200, u }, o, s }
    }

    fn curve(o: Pt, s: f64, theta: f64) -> Pt {
        let r = (1.0 - theta.sin()) * s;
        [o[0] + r * theta.cos(), o[1] - r * theta.sin()]
    }

    pub fn paint(&self, f: &mut Frame, t: f64, play: Play) {
        let a = ease_out(win(t, 0.35, 0.95));
        if a <= 0.0 || crumbled(t) >= 1.0 {
            return;
        }
        let (o, s, u) = (self.o, self.s, self.sketch.u);
        let when = (0.7, 2.5);
        let turned = 2.0 * PI * hand(win(t, when.0, when.1)) + (t - when.1).max(0.0) * 1.3;
        let theta = turned - PI / 2.0;
        let there = smooth(win(t, when.0 - 0.1, when.0 + 0.15)) * (1.0 - smooth(win(t, 4.2, 4.6)));
        let pen = Pen { half: 0.6 * u, color: CREAM, alpha: 0.6 * there, reach: 0.0, glow: GOLD, shine: 0.0 };
        let point = Self::curve(o, s, theta);
        self.sketch.paint(f, t, play, when, a);
        f.dashed(o, point, pen);
        // The angle's arc, from the axis round to the radius.
        let sweep = theta.rem_euclid(2.0 * PI);
        let steps = (sweep / 0.22).ceil().max(1.0) as usize;
        let whole = smooth(sweep / 0.3) * smooth((2.0 * PI - sweep) / 0.3);
        let arc: Vec<Pt> = (0..=steps)
            .map(|i| sweep * i as f64 / steps as f64)
            .map(|a| [o[0] + 0.3 * s * a.cos(), o[1] - 0.3 * s * a.sin()])
            .collect();
        f.stroke(&arc, Pen { color: GOLD, alpha: 0.6 * there * whole, ..pen });
        f.glow(point, 14.0 * u, GOLD, 0.75 * there);
        f.glow(point, 4.6 * u, "#ffffff", there);
    }
}

/// The golden spiral in `rect`, from its eye out.
pub fn spiral(rect: Rect, u: f64, fonts: &Fonts, atlas: &mut Atlas) -> Sketch {
    let squares = squares(rect);
    let n = squares.len();
    let mut plate = Plate::new([rect[0] - 14.0 * u, rect[1] - 14.0 * u, rect[2] + 28.0 * u, rect[3] + 28.0 * u], u);
    let mut line = Vec::new();
    // The hand takes longer over the larger quarters.
    let pace = |step: usize| (1.3f64.powi(step as i32) - 1.0) / (1.3f64.powi(n as i32) - 1.0);
    for (step, &(sq, pivot, angle)) in squares.iter().rev().enumerate() {
        let (starts, takes) = (pace(step), pace(step + 1) - pace(step));
        let [x, y, w, h] = sq;
        let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]];
        for (side, c) in corners.windows(2).enumerate() {
            let at = |i: usize| starts + 0.1 * i as f64 * takes;
            plate.line(c[0], c[1], 1.05 * u, 0.46, (at(side), at(side + 1)));
        }
        let first = usize::from(step > 0);
        for j in first..=20 {
            let k = j as f64 / 20.0;
            let theta = angle - PI / 2.0 * (1.0 - k);
            line.push(([pivot[0] + w * theta.cos(), pivot[1] + w * theta.sin()], starts + k * takes));
        }
    }
    plate.trace(&line);
    for (i, text) in ["21", "13", "8"].iter().enumerate() {
        plate.letters(&centred(fonts, squares[i].0[2] * 0.2, text, squares[i].0), 0.5, pace(n - i) - 0.03);
    }
    let (tile, rect) = plate.done(atlas);
    Sketch { tile, rect, line, long: 1300.0 * u, dice: 1300, u }
}

pub fn paint_spiral(sketch: &Sketch, f: &mut Frame, t: f64, play: Play) {
    if t > 0.6 && crumbled(t) < 1.0 {
        sketch.paint(f, t, play, (0.6, 2.9), -1.0);
    }
}

/// The Fibonacci tiling of a golden rectangle, largest square first: (square, the corner its
/// quarter of the spiral turns about, the angle the quarter starts at going inward).
fn squares(rect: Rect) -> Vec<(Rect, Pt, f64)> {
    let [mut x, mut y, mut w, mut h] = rect;
    (0..9)
        .map(|i| {
            let side = w.min(h);
            let cut = i % 4;
            let sq = [if cut == 0 { x + w - side } else { x }, if cut == 3 { y + h - side } else { y }, side, side];
            match cut {
                0 => w -= side,
                1 => {
                    y += side;
                    h -= side;
                }
                2 => {
                    x += side;
                    w -= side;
                }
                _ => h -= side,
            }
            let pivot = [[0.0, side], [side, side], [side, 0.0], [0.0, 0.0]][cut];
            (sq, [sq[0] + pivot[0], sq[1] + pivot[1]], -(cut as f64) * PI / 2.0)
        })
        .collect()
}

/// A text centred in a square.
pub fn centred(fonts: &Fonts, px: f64, text: &str, sq: Rect) -> Shape {
    let (adv, asc) = (fonts.advance(false, px, text), fonts.ascent(false, px));
    let height = asc + fonts.descent(false, px);
    let mut shape = Shape::default();
    shape.add_text(fonts, false, px, [sq[0] + (sq[2] - adv) / 2.0, sq[1] + (sq[3] - height) / 2.0 + asc], text);
    shape
}
