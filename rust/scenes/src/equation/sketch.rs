//! The two gold drawings: the cardioid on its polar grid, and the golden spiral through its squares.

use std::f64::consts::{PI, TAU};

use super::atlas::{Atlas, Tile};
use super::plate::Plate;
use super::play_times::{self, crumbled, roll, smooth, some};
use super::prim::{Frame, Pen, TRACE};
use super::text::{Fonts, Shape};
use super::{CHALK, GOLD};
use crate::draw::{ease_in_out, ease_out, win, Pt};
use crate::play::Play;

type Rect = [f64; 4];
const CREAM: &str = "#fdf0cf";
/// Its dust.
const FLOUR: &str = "#f2e3bd";

struct Sketch {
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

    /// The line as far as it has got between `start` and `end`, its nib and the crumbs it sheds; `guides` as the shader's
    /// trace has them.
    fn paint(&self, f: &mut Frame, t: f64, play: Play, (start, end): (f64, f64), guides: f64) {
        let index = self.dice;
        let way = |t: f64| ease_in_out(win(t, start, end));
        let front = if t >= end { 1.1 } else { way(t) };
        f.tile(TRACE, self.tile, self.rect, [front, self.long, crumbled(t), guides], [(GOLD, 1.0), (CREAM, 1.0)]);
        let held = smooth(win(t, start, start + 0.1)) * (1.0 - smooth(win(t, end - 0.05, end + 0.2)));
        f.nib(self.at(way(t)), self.u, GOLD, held);
        let shed = some(play, 24);
        for j in 0..shed {
            let dice = [roll(play.seed, index + j, 5), roll(play.seed, index + j, 6)];
            let born = start + (end - start) * (j as f64 + dice[0]) / shed as f64;
            if t > born {
                super::formula::fall(f, self.at(way(born)), t - born, self.u, dice, FLOUR);
            }
        }
        let k = win(t, play_times::BREAKS.0, 4.96);
        for j in (0..some(play, 72)).filter(|_| k > 0.0) {
            let dice = |ask: u32| roll(play.seed, index + j, ask);
            let k = ((k - 0.35 * dice(7)) / (1.0 - 0.35 * dice(7))).clamp(0.0, 1.0);
            let from = self.at((j as f64 * 0.618_034 + dice(8) * 0.02).fract());
            let a = smooth(k / 0.15) * (1.0 - k * k);
            let side = (4.0 + 22.0 * dice(9) * dice(9)) * k + 2.5 * (TAU * (dice(10) + 0.7 * k)).sin() * k;
            let p = [from[0] + side * self.u, from[1] + ((12.0 + 34.0 * dice(11)) * k.powf(1.7) - 4.0 * ease_out(k)) * self.u];
            f.disc(p, (0.6 + 0.8 * dice(12) * dice(12)) * self.u, 0.4, FLOUR, 0.9 * a);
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
            plate.ring(o, s * 0.5 * f64::from(i), 0.95 * u, if i % 2 == 0 { 0.32 } else { 0.18 });
        }
        for i in 0..12 {
            let a = f64::from(i) * PI / 6.0;
            plate.line(
                o,
                [o[0] + a.cos() * s * 2.15, o[1] - a.sin() * s * 2.15],
                0.95 * u,
                if i % 3 == 0 { 0.32 } else { 0.16 },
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
        let a = ease_out(win(t, 0.45, 1.0));
        if a <= 0.0 || crumbled(t) >= 1.0 {
            return;
        }
        let (o, s, u) = (self.o, self.s, self.sketch.u);
        // The radius, the point on its end and the line behind it all go by the same turn.
        let when = play_times::POLAR;
        let after = smooth(win(t, when.1, when.1 + 0.3)) * (t - when.1).max(0.0);
        let turned = TAU * ease_in_out(win(t, when.0, when.1)) + after * 1.6;
        let theta = turned - PI / 2.0;
        let there = smooth(win(t, when.0 - 0.1, when.0 + 0.1)) * (1.0 - smooth(win(t, play_times::BREAKS.0 - 0.05, 4.75)));
        let pen = Pen { half: 0.55 * u, color: CREAM, alpha: 0.6 * there, reach: 0.0, glow: GOLD, shine: 0.0 };
        let point = Self::curve(o, s, theta);
        self.sketch.paint(f, t, play, when, a);
        f.dashed(o, point, pen);
        // The angle's arc, from the axis round to the radius.
        let sweep = theta.rem_euclid(2.0 * PI);
        let steps = (sweep / 0.22).ceil().max(1.0) as usize;
        let whole = smooth(sweep / 1.1) * smooth((2.0 * PI - sweep) / 1.1);
        let arc: Vec<Pt> = (0..=steps)
            .map(|i| sweep * i as f64 / steps as f64)
            .map(|a| [o[0] + 0.3 * s * a.cos(), o[1] - 0.3 * s * a.sin()])
            .collect();
        f.stroke(&arc, Pen { color: GOLD, alpha: 0.55 * there * whole, ..pen });
        f.nib(point, u, GOLD, there);
    }
}

/// The golden spiral from its eye out, and the squares it turns through, each drawn as the line comes to it.
pub struct Spiral {
    line: Sketch,
    squares: (Tile, Rect),
}

impl Spiral {
    pub fn new(rect: Rect, u: f64, fonts: &Fonts, atlas: &mut Atlas) -> Self {
        let squares = squares(rect);
        let n = squares.len();
        let round = [rect[0] - 14.0 * u, rect[1] - 14.0 * u, rect[2] + 28.0 * u, rect[3] + 28.0 * u];
        let (mut plate, mut guides) = (Plate::new(round, u), Plate::new(round, u));
        let mut line = Vec::new();
        for (step, &([x, y, w, h], pivot, angle)) in squares.iter().rev().enumerate() {
            let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]];
            for (side, c) in corners.windows(2).enumerate() {
                let at = |i: usize| (step as f64 + 0.09 * i as f64) / n as f64;
                guides.line(c[0], c[1], 1.0 * u, 0.42, (at(side), at(side + 1)));
            }
            let first = usize::from(step > 0);
            for j in first..=24 {
                let k = j as f64 / 24.0;
                let theta = angle - PI / 2.0 * (1.0 - k);
                line.push(([pivot[0] + w * theta.cos(), pivot[1] + w * theta.sin()], (step as f64 + k) / n as f64));
            }
        }
        plate.trace(&line);
        for (i, text) in ["21", "13", "8"].iter().enumerate() {
            // As the line leaves its square.
            let when = (n - i) as f64 / n as f64 - 0.04;
            guides.letters(&centred(fonts, squares[i].0[2] * 0.2, text, squares[i].0), 0.46, when);
        }
        let (tile, rect) = plate.done(atlas);
        Self { line: Sketch { tile, rect, line, long: 1300.0 * u, dice: 1300, u }, squares: guides.done(atlas) }
    }

    pub fn paint(&self, f: &mut Frame, t: f64, play: Play) {
        let (start, end) = play_times::SPIRAL;
        if t > start && crumbled(t) < 1.0 {
            let way = if t >= end { 1.1 } else { ease_in_out(win(t, start, end)) };
            f.tile(TRACE, self.squares.0, self.squares.1, [way, 1.0, crumbled(t), -1.0], [(CHALK, 1.0), (CHALK, 0.0)]);
            self.line.paint(f, t, play, (start, end), 0.0);
        }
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
