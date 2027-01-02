//! 数学公式: the blueprint night with the heart's equations writing themselves in chalk, its Fourier circles tracing it,
//! a cardioid in gold, a golden spiral, drifting symbols, and the chalk crumbling to dust at the end.
//!
//! The still parts (letters and their glow, the big drawings, the heart's glass, the board's grain) are worked out per
//! pixel once on the CPU and kept in one atlas; the shader draws them in chalk as far as they have got. Letters come from
//! the font files named in `text`, the order a hand writes them in from `letters`.

mod air;
pub mod atlas;
mod board;
pub mod formula;
pub mod gpu;
pub mod heart;
pub mod hook;
mod letters;
pub mod light;
mod plate;
mod play_times;
pub mod prim;
mod sketch;
pub mod text;

use std::f64::consts::TAU;

use atlas::{Atlas, Tile};
use formula::{brace, formula, it, lit, Formula, Item, Style};
use heart::{Heart, Readout};
use play_times::{power, roll, times, NAME};
use prim::{f4, Frame, Globals};
use sketch::{Polar, Spiral};
use text::{Fonts, Shape};

use crate::draw::win;
use crate::play::{Level, Play};

pub const DURATION: f64 = 5.0;
const CHALK: &str = "#7fd8ff";
const INK: &str = "#eaf6ff";
const PINK: &str = "#ff9fc4";
const ROSE: &str = "#e0507f";
/// The paper's own colors, also in paper.wgsl.
#[cfg_attr(not(test), allow(dead_code))]
const NAVY: &str = "#0f2440";
#[cfg_attr(not(test), allow(dead_code))]
const DEEP: &str = "#06142a";
const GOLD: &str = "#f3cf7a";
const SYMBOLS: [char; 9] = ['π', 'Σ', '∞', '√', 'θ', '∫', 'φ', '∂', 'Δ'];
const DESIGN: [f64; 2] = [1635.0, 848.0];

type Rect = [f64; 4];

pub struct Equation {
    pub width: f64,
    pub height: f64,
    pub gap: Rect,
    /// 准备案件还原 itself.
    pub button: Rect,
    u: f64,
    pub atlas: Atlas,
    grain: Tile,
    /// In the order of `play_times::times`, all but the last, which is the readout's.
    formulas: Vec<Formula>,
    readout: Readout,
    heart: Heart,
    polar: Polar,
    spiral: Spiral,
    symbols: Vec<air::Picture>,
    /// Where symbols fade: round every formula and drawing.
    boxes: Vec<Rect>,
}

impl Equation {
    /// The sample lobby's button gap at this size.
    pub fn sample(width: f64, height: f64, fonts: &Fonts) -> Self {
        let s = width / DESIGN[0];
        let keep = [549.0 * s, 749.0 * s, 556.0 * s, 94.0 * s];
        let gap = [keep[0] - 28.0 * s, keep[1] - 30.0 * s, keep[2] + 56.0 * s, height - keep[1] + 30.0 * s];
        Self::new(width, height, gap, crate::button::sample(s), fonts)
    }

    pub fn new(width: f64, height: f64, gap: Rect, button: Rect, fonts: &Fonts) -> Self {
        let u = (width / DESIGN[0]).min(height / DESIGN[1]);
        let mut atlas = Atlas::new(2048);
        let grain = board::grain(&mut atlas);
        let st = |tint, ends| Style { tint, mark: PINK, ends };
        let px = 23.0 * u;
        let t_ = || it("t");
        let plain = |s: &str| Item::T(s.into(), false);
        let lower = [
            plain(&(it("y") + "(")),
            Item::T(t_(), true),
            plain(") = 13 cos "),
            Item::T(t_(), true),
            plain(" − 5 cos 2"),
            Item::T(t_(), true),
            plain(" − 2 cos 3"),
            Item::T(t_(), true),
            plain(" − cos 4"),
            Item::T(t_(), true),
        ];
        let lower = formula(fonts, &lower, px, [width - 22.0 * u, 66.0 * u], st(CHALK, true), &mut atlas);
        let upper =
            [plain(&(it("x") + "(")), Item::T(t_(), true), plain(") = 16 sin"), Item::Sup("3".into()), Item::T(t_(), true)];
        let upper = formula(fonts, &upper, px, [lower.left, 35.0 * u], st(CHALK, false), &mut atlas);
        let line = brace(lower.left - px * 0.22, 35.0 * u - px * 0.86, 66.0 * u + px * 0.3, px);
        let brace = lit(px, &line, &Shape::default(), st(CHALK, false), &mut atlas);
        let heart_at = [width * 0.873, height * 0.177];
        let size = 152.0 * u;
        let heart = Heart::new(heart_at, size, u, fonts, &mut atlas);
        let (origin, k) = (heart.origin, size / 34.0);
        let readout = Readout::new([origin[0] - 21.0 * k - 16.0 * u, origin[1] + 8.0 * u], px * 1.05, fonts, &mut atlas);
        let gauss = vec![
            plain("∫"),
            Item::Sup("∞".into()),
            Item::Sub("−∞".into()),
            plain(&format!(" {}", it("e"))),
            Item::Sup(format!("−{}²", it("x"))),
            plain(&format!(" d{} = ", it("x"))),
            Item::Root(it("π")),
        ];
        let limit = vec![
            plain("lim"),
            Item::Under(it("t") + "→∞"),
            plain(" "),
            Item::Han("心动".into(), true),
            plain(&format!("({}) = ", it("t"))),
            Item::T("∞".into(), true),
        ];
        let more = [
            (vec![plain(&it("e")), Item::Sup(it("iπ")), plain(" + 1 = 0")], 30.0, [24.0 * u, height * 0.44], CHALK),
            (gauss, 26.0, [22.0 * u, height * 0.62], CHALK),
            (vec![plain(&(it("r") + " = 1 − sin " + &it("θ")))], 27.0, [width * 0.19, height * 0.085], GOLD),
            (
                vec![plain(&(it("φ") + " = ")), Item::Frac("1 + √5".into(), "2".into())],
                28.0,
                [width * 0.718, height * 0.91],
                GOLD,
            ),
            (limit, 31.0, [30.0 * u, height * 0.915], PINK),
        ];
        let mut formulas = vec![brace, upper, lower];
        formulas.extend(
            more.into_iter().map(|(items, px, at, tint)| formula(fonts, &items, px * u, at, st(tint, false), &mut atlas)),
        );
        let polar_at = [width * 0.1, height * 0.12];
        let polar = Polar::new(polar_at, 46.0 * u, u, &mut atlas);
        let (gw, gh) = (136.0 * u * (1.0 + 5f64.sqrt()) / 2.0, 136.0 * u);
        let golden = [width - 14.0 * u - gw, height - 10.0 * u - gh, gw, gh];
        let spiral = Spiral::new(golden, u, fonts, &mut atlas);
        let symbols = air::symbols(u, fonts, &mut atlas);
        let grow = |r: Rect, d: f64| [r[0] - d, r[1] - d, r[2] + 2.0 * d, r[3] + 2.0 * d];
        let mut boxes: Vec<Rect> = formulas.iter().chain([&readout.name]).map(|f| grow(f.bbox, 14.0 * u)).collect();
        boxes.push([origin[0] - 130.0 * u, 0.0, 260.0 * u, origin[1] + 100.0 * u]);
        boxes.push([polar_at[0] - 104.0 * u, 0.0, 208.0 * u, polar_at[1] + 104.0 * u]);
        boxes.push(grow(golden, 10.0 * u));
        // The button with the marks beside it, and the players.
        boxes.push([gap[0], gap[1], gap[2], button[1] + button[3] + 10.0 * u - gap[1]]);
        boxes.push([0.136 * width, 0.297 * height, 0.8 * width, 0.53 * height]);
        Self { width, height, gap, button, u, atlas, grain, formulas, readout, heart, polar, spiral, symbols, boxes }
    }

    fn globals(&self, t: f64, seed: u32) -> Globals {
        let m = self.heart.middle;
        let sides = |r: Rect| f4(r[0], r[1], r[2], r[3]);
        let shift = |ask: u32| if seed == 0 { 0.0 } else { (roll(seed, 0, ask) * 256.0).floor() };
        Globals {
            size: f4(self.width, self.height, self.u, play_times::paper(t)),
            heart: f4(m[0], m[1], power(t), t),
            button: sides(self.button),
            ready: sides(crate::button::ready_line(self.button)),
            grain: f4(self.grain.x, self.grain.y, shift(60), shift(61)),
        }
    }

    /// What the paper is drawn from, once.
    pub fn paper(&self) -> Frame {
        Frame::new(self.globals(0.0, 0))
    }

    /// Everything drawn at t seconds over the lobby and the paper.
    pub fn paint(&self, t: f64, play: Play) -> Frame {
        let (w, u) = (self.width, self.u);
        let mut f = Frame::new(self.globals(t, play.seed));
        if t >= DURATION {
            return f;
        }
        f.opacity = win(t, 0.0, 0.3);
        if play.level == Level::Full {
            // At the climax the heart lights the paper close round it a little.
            let (m, r) = (self.heart.middle, 230.0 * u);
            f.light([m[0] - r, 0.0, w, m[1] + r], r, "#f0a0ba", 0.13 * power(t));
        }
        air::drift(self, &mut f, t, play);
        self.spiral.paint(&mut f, t, play);
        self.polar.paint(&mut f, t, play);
        let when = times(play.seed);
        for (i, formula) in self.formulas.iter().enumerate() {
            formula.paint(&mut f, t, u, play, i, when[i]);
        }
        self.readout.name.paint(&mut f, t, u, play, NAME, when[NAME]);
        self.readout.paint(&mut f, t, TAU * self.heart.lap(t));
        self.heart.paint(&mut f, t, play);
        f
    }
}

#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod tests;
