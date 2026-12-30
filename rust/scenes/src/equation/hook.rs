//! 数学公式's own 嘉宾 marks for the overlay: the button drawn to scale in chalk (extension lines, a ruler with a
//! pink cursor, dimension lines with arrowheads and a pulse along them), an enamel dial with ∞ and a light running
//! round it, blueprint paper with { 嘉宾 } on its top edge, a plotted point before each name;
//! now and then a light passes over them (`sheen`).

use std::f64::consts::PI;
use std::sync::{Arc, OnceLock};

use overlay::canvas::Canvas;
use overlay::paint::RectF;
use overlay::{Look, MarkHook};
use tiny_skia::{IntSize, LineCap, LineJoin, Path, PathBuilder, Pixmap, Shader, Stroke, Transform};

use super::light::{blur, bloom, glow, rgb, Image};
use super::text::{Fonts, Shape};
use super::{CHALK, GOLD, INK, PINK, ROSE};
use crate::draw::ease_in_out;
use crate::marks_kit::{self as kit, adjusted, col, Ink, Made};
use sheen::{Passes, Sheen};

#[path = "sheen.rs"]
pub(crate) mod sheen;

const MARKS_ANIMATED: bool = true;
/// Room above the card's paper for its { 嘉宾 } heading, which sits on the paper's top edge.
const CARD_TOP: f64 = 11.0;
const CARD_PAD: [i32; 4] = [12, 11, 14, 9];
const PAPER: (&str, &str) = ("#14335c", "#0a1c38");

#[derive(Default)]
pub struct EquationMarks {
    made: Made<(Vec<Pixmap>, Sheen)>,
    headings: Made<Heading>,
    /// When the light passes; never without.
    passes: Option<Passes>,
}

impl EquationMarks {
    /// The light over a picture laid at (x, y), when one passes.
    fn shine(&self, c: &mut Canvas, light: &Sheen, x: f32, y: f32, t: f64) {
        if let Some(pass) = self.passes.as_ref().and_then(|passes| passes.at(t)) {
            light.draw(c, f64::from(x), f64::from(y), pass);
        }
    }
}

/// The overlay's look for 方程式; its marks drawn by `EquationMarks`.
pub fn look() -> Look {
    Look {
        key: "equation",
        glow: (127, 216, 255),
        rim: CHALK,
        band: (CHALK, PINK),
        card: PAPER,
        edge: "#5fb8e6",
        ink: INK,
        flowers: [("#f2fbff", "#9fe1ff", "#3fa9e0"), ("#fff0f6", PINK, ROSE)],
        disc: ("#13304f", "#0a1a30"),
        heart: (PINK, ROSE),
        deep: ROSE,
        deep_glow: (255, 110, 160),
        marks: Some(Arc::new(EquationMarks { passes: Some(sheen::PASSES), ..EquationMarks::default() })),
    }
}

fn pixmap(w: usize, h: usize, px: Vec<u8>) -> Option<Pixmap> {
    Pixmap::from_vec(px, IntSize::from_wh(w as u32, h as u32)?)
}

fn image(i: Image) -> Option<Pixmap> {
    pixmap(i.w, i.h, i.rgba)
}

/// Straight colour and alpha to premultiplied bytes.
fn picture(w: usize, h: usize, color: impl Fn(usize) -> [f32; 3], alpha: impl Fn(usize) -> f32) -> Option<Pixmap> {
    kit::picture(w, h, color, alpha)
}

/// Device pixels to the point, at least 1.
fn ratio(c: &Canvas) -> f64 {
    kit::sharpness(c).max(1.0)
}

fn rect_f(x: f64, y: f64, w: f64, h: f64) -> RectF {
    RectF::new(x as f32, y as f32, w as f32, h as f32)
}

/// A pen as Qt's default one: square ends, bevelled joins.
fn qpen(width: f64) -> Stroke {
    kit::pen(width, LineCap::Square, LineJoin::Bevel)
}

/// A mask drawn in points from `origin` at `ratio` pixels to the point.
fn ink(w: usize, h: usize, ratio: f64, origin: (f64, f64)) -> Option<Ink> {
    let r = ratio as f32;
    Ink::new(w, h, Transform::from_row(r, 0.0, 0.0, r, (-origin.0 * ratio) as f32, (-origin.1 * ratio) as f32))
}

fn ellipse(cx: f64, cy: f64, r: f64) -> Option<Path> {
    PathBuilder::from_circle(cx as f32, cy as f32, r as f32)
}

/// A slim drafting arrowhead at `tip`, pointing along `toward` (a unit vector).
fn arrow(c: &mut Canvas, tip: (f64, f64), toward: (f64, f64), length: f64, color: &str, alpha: f64) {
    let side = (-toward.1 * length * 0.3, toward.0 * length * 0.3);
    let back = (tip.0 - toward.0 * length, tip.1 - toward.1 * length);
    if let Some(head) = kit::polygon(&[tip, (back.0 + side.0, back.1 + side.1), (back.0 - side.0, back.1 - side.1)]) {
        kit::fill(c, &head, Shader::SolidColor(col(color, alpha)));
    }
}

fn line_on(c: &mut Canvas, a: (f64, f64), b: (f64, f64), color: &str, alpha: f64, pen: &Stroke) {
    if let Some(path) = kit::line(a, b) {
        let paint = tiny_skia::Paint { shader: Shader::SolidColor(col(color, alpha)), anti_alias: true, ..tiny_skia::Paint::default() };
        let at = c.transform();
        c.pixmap.stroke_path(&path, &paint, pen, at, c.clip.as_ref());
    }
}

type Edge = ((f64, f64), (f64, f64), f64);

/// The button's edges run on past the corners, the dimension lines 4.5 points out, and a ruler
/// of ticks along the top: (from, to, strength).
fn ring_lines(cover: RectF) -> Vec<Edge> {
    let (left, top, right, bottom) = (f64::from(cover.x) + 0.5, f64::from(cover.y) + 0.5, f64::from(cover.right()) - 0.5, f64::from(cover.bottom()) - 0.5);
    let reach = 7.5;
    let mut out = vec![
        ((left - reach, top), (right + reach, top), 1.0),
        ((left - reach, bottom), (right + reach, bottom), 1.0),
        ((left, top - reach), (left, bottom + reach), 1.0),
        ((right, top - reach), (right, bottom + reach), 1.0),
        ((left - 4.5, top + 1.0), (left - 4.5, bottom - 1.0), 0.75),
        ((right + 4.5, top + 1.0), (right + 4.5, bottom - 1.0), 0.75),
        ((left + 1.0, bottom + 4.5), (right - 1.0, bottom + 4.5), 0.75),
    ];
    let count = (((right - left) / 5.5 / 10.0).round_ties_even() as i64 * 10).max(10);
    for i in 1..count {
        let x = left + (right - left) * i as f64 / count as f64;
        let length = if i % 10 == 0 { 6.0 } else if i % 5 == 0 { 4.0 } else { 2.2 };
        out.push(((x, top), (x, top - length), if i % 5 == 0 { 0.85 } else { 0.6 }));
    }
    out
}

fn ring_still(window: RectF, cover: RectF, ratio: f64) -> Option<Vec<Pixmap>> {
    let (w, h) = ((f64::from(window.w) * ratio).round().max(1.0) as usize, (f64::from(window.h) * ratio).round().max(1.0) as usize);
    let mut core = ink(w, h, ratio, (f64::from(window.x), f64::from(window.y)))?;
    for (a, b, strength) in ring_lines(cover) {
        if let Some(path) = kit::line(a, b) {
            core.stroke(&path, &qpen(if strength >= 1.0 { 1.25 } else { 1.0 }), strength as f32);
        }
    }
    image(bloom(&core.coverage(), w, h, CHALK, &[(1.5 * ratio, 0.95), (4.0 * ratio, 0.6)], 0.6)).map(|p| vec![p])
}

/// Bernoulli's ∞, `reach` from its middle to either end, as count + 1 points round it.
fn lemniscate(centre: (f64, f64), reach: f64, count: usize) -> Vec<(f64, f64)> {
    (0..=count).map(|i| {
        let s = 2.0 * PI * i as f64 / count as f64;
        let q = 1.0 + s.sin().powi(2);
        (centre.0 + reach * s.cos() / q, centre.1 + reach * s.sin() * s.cos() / q)
    }).collect()
}

/// The badge's still part: navy enamel lit from the upper left, faint graph lines, a chalk rim with ticks, the ∞
/// glowing pink, and a chalk-blue glow round the dial.
fn badge_still(window: RectF, b: RectF, ratio: f64) -> Option<Vec<Pixmap>> {
    let (w, h) = ((f64::from(window.w) * ratio).round().max(1.0) as usize, (f64::from(window.h) * ratio).round().max(1.0) as usize);
    let side = f64::from(b.w);
    let centre = (f64::from(b.x) + side / 2.0, f64::from(b.y) + f64::from(b.h) / 2.0);
    let origin = (f64::from(window.x), f64::from(window.y));
    let (cx, cy) = ((centre.0 - origin.0) * ratio, (centre.1 - origin.1) * ratio);
    let radius = (side / 2.0 - 0.8) * ratio;
    let at = |i: usize| -> (f64, f64, f64) {
        let (x, y) = ((i % w) as f64 + 0.5 - cx, (i / w) as f64 + 0.5 - cy);
        (x / radius, y / radius, x.hypot(y) / radius)
    };
    let n = w * h;
    let disc: Vec<f32> = (0..n).map(|i| ((1.0 - at(i).2) * radius + 0.5).clamp(0.0, 1.0) as f32).collect();
    let mut grid = ink(w, h, ratio, origin)?;
    let step = side / 8.0;
    for i in -4..=4 {
        let k = f64::from(i) * step;
        grid.stroke(&kit::line((f64::from(b.x), centre.1 + k), (f64::from(b.right()), centre.1 + k))?, &qpen(0.6), 1.0);
        grid.stroke(&kit::line((centre.0 + k, f64::from(b.y)), (centre.0 + k, f64::from(b.bottom())))?, &qpen(0.6), 1.0);
    }
    let grid = grid.coverage();
    let mut dial = ink(w, h, ratio, origin)?;
    let r = side / 2.0 - 0.8;
    dial.stroke(&ellipse(centre.0, centre.1, r)?, &qpen(1.2), 1.0);
    dial.stroke(&ellipse(centre.0, centre.1, r * 0.84)?, &qpen(0.8), 0.7);
    for i in 0..24 {
        let angle = f64::from(i) * PI / 12.0;
        let inner = r * if i % 6 == 0 { 0.86 } else { 0.91 };
        let tick = kit::line((centre.0 + angle.cos() * inner, centre.1 + angle.sin() * inner), (centre.0 + angle.cos() * r * 0.97, centre.1 + angle.sin() * r * 0.97))?;
        dial.stroke(&tick, &qpen(0.9), if i % 6 == 0 { 1.0 } else { 0.7 });
    }
    let rim = dial.coverage();
    let mut sign = ink(w, h, ratio, origin)?;
    sign.stroke(&kit::polyline(&lemniscate(centre, side * 0.36, 160), false)?, &kit::pen(side * 0.05, LineCap::Round, LineJoin::Round), 1.0);
    let sign = sign.coverage();
    let (near, far) = (blur(&sign, w, h, 2.2 * ratio), blur(&sign, w, h, 5.0 * ratio));
    let (soft_disc, soft_rim) = (blur(&disc, w, h, 4.0 * ratio), blur(&rim, w, h, 2.0 * ratio));
    let (dark, lit, bounce, chalk, pink) = (rgb("#0a1b33"), rgb("#1d4a7c"), rgb("#3d7fb8"), rgb(CHALK), rgb(PINK));
    let color = |i: usize| -> [f32; 3] {
        let (lx, ly, d) = at(i);
        let light = (0.55 - 0.45 * (lx * 0.6 + ly * 0.8)).clamp(0.0, 1.0) as f32;
        let shade = (1.0 - d.powi(3) * 0.55).clamp(0.0, 1.0) as f32;
        let glint = ((-((lx - 0.45).powi(2) + (ly - 0.55).powi(2)) / 0.08).exp() * 0.25) as f32;
        let lines = grid[i] * (1.2 - d as f32).clamp(0.0, 1.0);
        let halo = near[i] * 0.9 + far[i] * 0.5;
        let outside = (soft_disc[i] * 0.5 + soft_rim[i] * 0.45).clamp(0.0, 1.0) * (1.0 - disc[i]);
        let alpha = (disc[i] + outside).clamp(0.0, 1.0).max(1e-4);
        std::array::from_fn(|k| {
            let enamel = (dark[k] * (1.0 - light) + lit[k] * light) * shade + bounce[k] * glint + chalk[k] * (lines * 0.2 + rim[i] * 0.85);
            let signed = enamel * (1.0 - halo.clamp(0.0, 1.0) * 0.3) + pink[k] * halo;
            (signed * disc[i] + chalk[k] * outside) / alpha
        })
    };
    let alpha = |i: usize| {
        let outside = (soft_disc[i] * 0.5 + soft_rim[i] * 0.45).clamp(0.0, 1.0) * (1.0 - disc[i]);
        (disc[i] + outside).clamp(0.0, 1.0)
    };
    picture(w, h, color, alpha).map(|p| vec![p])
}

/// The card's { 嘉宾 }: its braces (ink) and 嘉宾 (accent) set at the origin, their box, and 嘉宾's pink glow.
pub struct Heading {
    ink: Shape,
    accent: Shape,
    /// x, y, w, h.
    pub boxed: [f64; 4],
    glow: Option<Pixmap>,
    glow_box: [f64; 4],
}

fn fonts() -> Option<&'static Fonts> {
    static FONTS: OnceLock<Option<Fonts>> = OnceLock::new();
    FONTS.get_or_init(|| Fonts::load().ok()).as_ref()
}

/// The heading { 嘉宾 }, `px` high.
fn heading(px: f64) -> Option<Heading> {
    let fonts = fonts()?;
    let (mut ink, mut accent) = (Shape::default(), Shape::default());
    let mut x = 0.0;
    for (text, han) in [("{ ", false), ("嘉宾", true), (" }", false)] {
        let size = if han { px * 1.08 } else { px * 1.25 };
        let out = if han { &mut accent } else { &mut ink };
        x += out.add_text(fonts, han, size, [x, 0.0], text);
    }
    let unite = |a: [f64; 4], b: [f64; 4]| {
        if a[2] <= 0.0 && a[3] <= 0.0 {
            return b;
        }
        let (x0, y0) = (a[0].min(b[0]), a[1].min(b[1]));
        [x0, y0, (a[0] + a[2]).max(b[0] + b[2]) - x0, (a[1] + a[3]).max(b[1] + b[3]) - y0]
    };
    let mut boxed = unite(ink.rect(), accent.rect());
    if boxed[2] <= 0.0 || boxed[3] <= 0.0 {
        boxed = [0.0, -px, x.max(1.0), px];
    }
    let ratio = 3.0;
    let glow_box = [boxed[0] - px * 0.5, boxed[1] - px * 0.5, boxed[2] + px, boxed[3] + px];
    let (w, h) = ((glow_box[2] * ratio).round().max(1.0) as usize, (glow_box[3] * ratio).round().max(1.0) as usize);
    let shape = accent.raster(glow_box[0], glow_box[1], w, h, ratio);
    let (a, b) = (blur(&shape, w, h, px * ratio * 0.12), blur(&shape, w, h, px * ratio * 0.35));
    let pink = rgb(PINK);
    let light: Vec<[f32; 3]> = a.iter().zip(&b).map(|(&a, &b)| pink.map(|c| (a * 0.8 + b * 0.5) * c)).collect();
    Some(Heading { ink, accent, boxed, glow: image(glow(&light, w, h)), glow_box })
}

/// The heading's letters at `ratio`: the braces in ink, 嘉宾 in pink, over its box and a pixel round it.
fn letters(head: &Heading, ratio: f64) -> Option<Pixmap> {
    let [x, y, bw, bh] = head.boxed;
    let (w, h) = (((bw + 2.0) * ratio).ceil() as usize, ((bh + 2.0) * ratio).ceil() as usize);
    let ink = head.ink.raster(x - 1.0, y - 1.0, w, h, ratio);
    let accent = head.accent.raster(x - 1.0, y - 1.0, w, h, ratio);
    let (white, pink) = (rgb(INK), rgb(PINK));
    let alpha = |i: usize| accent[i] + ink[i] * 0.95 * (1.0 - accent[i]);
    let color = |i: usize| -> [f32; 3] {
        let (a, b) = (accent[i], ink[i] * 0.95 * (1.0 - accent[i]));
        std::array::from_fn(|k| (pink[k] * a + white[k] * b) / (a + b).max(1e-4))
    };
    picture(w, h, color, alpha)
}

/// The card's paper: navy, mottled, a fine chalk grid, ticks along its left and bottom edges, a chalk border broken
/// where the heading sits.
fn card_still(rect: RectF, ratio: f64, gap: f64) -> Option<Vec<Pixmap>> {
    let (rw, rh) = (f64::from(rect.w), f64::from(rect.h));
    let (w, h) = ((rw * ratio).ceil().max(1.0) as usize, (rh * ratio).ceil().max(1.0) as usize);
    let top = CARD_TOP * ratio;
    let sheet = rect_f(0.5, CARD_TOP + 0.5, rw - 1.0, rh - CARD_TOP - 1.0);
    let (sl, st, sr, sb) = (f64::from(sheet.x), f64::from(sheet.y), f64::from(sheet.right()), f64::from(sheet.bottom()));
    let mut shape = ink(w, h, ratio, (0.0, 0.0))?;
    shape.fill(&kit::rounded(adjusted(sheet, -0.5, -0.5, 0.5, 0.5), 2.5)?, 1.0);
    let within = shape.coverage();
    let step = 6.0;
    let mut grid = ink(w, h, ratio, (0.0, 0.0))?;
    for i in 0..(rw / step) as i64 + 2 {
        let x = sl + i as f64 * step;
        grid.stroke(&kit::line((x, st), (x, sb))?, &qpen(0.5), if i % 5 == 0 { 1.0 } else { 0.45 });
    }
    for i in 0..(f64::from(sheet.h) / step) as i64 + 2 {
        let y = sb - i as f64 * step;
        grid.stroke(&kit::line((sl, y), (sr, y))?, &qpen(0.5), if i % 5 == 0 { 1.0 } else { 0.45 });
    }
    let lines = grid.coverage();
    let mut border = ink(w, h, ratio, (0.0, 0.0))?;
    border.stroke(&kit::rounded(sheet, 2.5)?, &qpen(1.0), 1.0);
    for i in 1..(f64::from(sheet.h) / step) as i64 {
        let y = sb - i as f64 * step;
        if y > st + 3.0 {
            border.stroke(&kit::line((sl, y), (sl + if i % 5 == 0 { 3.2 } else { 1.8 }, y))?, &qpen(0.8), 0.8);
        }
    }
    for i in 1..(f64::from(sheet.w) / step) as i64 {
        let x = sl + i as f64 * step;
        border.stroke(&kit::line((x, sb), (x, sb - if i % 5 == 0 { 3.2 } else { 1.8 }))?, &qpen(0.8), 0.8);
    }
    if let Some(cut) = tiny_skia::Rect::from_xywh((rw / 2.0 - gap / 2.0) as f32, (st - 2.0) as f32, gap as f32, 4.0) {
        border.clear(cut);
    }
    let rim = border.coverage();
    let soft_rim = blur(&rim, w, h, 1.6 * ratio);
    let mut grain = crate::neon::raster::noise(w, h, 9.0 * ratio, 3, 7).v;
    grain.iter_mut().for_each(|g| *g -= 0.5);
    let (upper, lower, chalk) = (rgb(PAPER.0), rgb(PAPER.1), rgb(CHALK));
    let color = |i: usize| -> [f32; 3] {
        let (xs, ys) = ((i % w) as f64, (i / w) as f64);
        let down = ((ys - top) / (h as f64 - top).max(1.0)).clamp(0.0, 1.0) as f32;
        let (lx, ly) = (xs / (w.max(1)) as f64, (ys - top) / (h as f64 - top).max(1.0));
        let lift = ((-((lx - 0.2).powi(2) / 0.18 + (ly - 0.1).powi(2) / 0.5)).exp() * 0.07) as f32;
        let edge = ((lx.min(1.0 - lx) * w as f64).min((ly * (h as f64 - top)).min((1.0 - ly) * (h as f64 - top))) / ratio) as f32;
        let dim = (-edge / 6.0).exp() * 0.05;
        std::array::from_fn(|k| {
            let paper = (upper[k] * (1.0 - down) + lower[k] * down) * (1.0 + grain[i] * 0.14) + lift - dim;
            paper + chalk[k] * (lines[i] * within[i] * 0.13 + rim[i] * 0.75) + chalk[k] * soft_rim[i] * 0.35
        })
    };
    picture(w, h, color, |i| (within[i] * 0.95 + rim[i] * 0.05).clamp(0.0, 1.0)).map(|p| vec![p])
}

/// A plotted point, fine chalk crosshairs and a glowing dot on them, pink and gold in turn; `size`
/// canvas pixels.
fn plotted(size: f64, index: usize) -> Pixmap {
    kit::drawn(size, 1.0, |c| {
        let m = size / 2.0;
        let tint = [PINK, GOLD][index % 2];
        let (reach, hole) = (size * 0.44, size * 0.2);
        let hair = kit::pen((size * 0.05).max(0.6), LineCap::Butt, LineJoin::Bevel);
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            line_on(c, (m + dx * hole, m + dy * hole), (m + dx * reach, m + dy * reach), CHALK, 0.75, &hair);
        }
        kit::soft_dot(c, m, m, size * 0.34, tint, 0.55);
        if let Some(dot) = ellipse(m, m, size * 0.12) {
            kit::fill(c, &dot, Shader::SolidColor(col(tint, 1.0)));
            kit::stroke(c, &dot, Shader::SolidColor(col("#ffffff", 0.85)), (size * 0.04).max(0.5), LineCap::Square);
        }
        kit::soft_dot(c, m - size * 0.03, m - size * 0.03, size * 0.07, "#ffffff", 0.95);
    })
}

impl MarkHook for EquationMarks {
    /// The button drawn to scale: its edge in chalk with extension lines, a ruler along the top with a pink cursor
    /// sliding on it, dimension lines with arrowheads, a pulse running out along them to the arrowheads.
    fn ring(&self, c: &mut Canvas, cover: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let ratio = ratio(c);
        let window = adjusted(cover, -9.0, -9.0, 9.0, 9.0);
        let key = format!("ring {} {} {ratio}", window.w, window.h);
        let Some(made) = self.made.get(key, || {
            let still = ring_still(window, cover, ratio)?;
            let light = sheen::ring(&still[0], cover, ratio);
            Some((still, light))
        }) else {
            return false;
        };
        let (still, light) = &*made;
        let s = &still[0];
        kit::lay(c, rect_f(f64::from(window.x), f64::from(window.y), f64::from(s.width()) / ratio, f64::from(s.height()) / ratio), s, 1.0);
        self.shine(c, light, window.x, window.y, t);
        let (left, top, right, bottom) = (f64::from(cover.x) + 0.5, f64::from(cover.y) + 0.5, f64::from(cover.right()) - 0.5, f64::from(cover.bottom()) - 0.5);
        for (tip, toward) in [
            ((left - 4.5, top + 0.6), (0.0, -1.0)),
            ((left - 4.5, bottom - 0.6), (0.0, 1.0)),
            ((right + 4.5, top + 0.6), (0.0, -1.0)),
            ((right + 4.5, bottom - 0.6), (0.0, 1.0)),
            ((left + 0.6, bottom + 4.5), (-1.0, 0.0)),
            ((right - 0.6, bottom + 4.5), (1.0, 0.0)),
        ] {
            arrow(c, tip, toward, 5.5, "#cfefff", 0.95);
        }
        let pulse = t.rem_euclid(2.6) / 1.3;
        if pulse < 1.0 {
            let (k, a) = (ease_in_out(pulse), (PI * pulse).sin());
            let (mid_x, mid_y) = (f64::from(cover.x + cover.w / 2.0), f64::from(cover.y + cover.h / 2.0));
            let (half_w, half_h) = ((right - left) / 2.0, (bottom - top) / 2.0);
            for (x, y) in [
                (mid_x - half_w * k, bottom + 4.5),
                (mid_x + half_w * k, bottom + 4.5),
                (left - 4.5, mid_y - half_h * k),
                (left - 4.5, mid_y + half_h * k),
                (right + 4.5, mid_y - half_h * k),
                (right + 4.5, mid_y + half_h * k),
            ] {
                kit::soft_dot(c, x, y, 6.0, CHALK, 0.7 * a);
                kit::soft_dot(c, x, y, 1.6, "#ffffff", 0.9 * a);
            }
        }
        let swing = (t / 3.4).rem_euclid(2.0);
        let k = ease_in_out(if swing < 1.0 { swing } else { 2.0 - swing });
        let x = left + 10.0 + (right - left - 20.0) * k;
        line_on(c, (x, top - 7.5), (x, top + 3.5), PINK, 0.85, &qpen(1.0));
        kit::soft_dot(c, x, top - 1.0, 9.0, PINK, 0.6);
        arrow(c, (x, top - 3.2), (0.0, 1.0), 4.2, "#ffd6e6", 1.0);
        kit::soft_dot(c, x, top, 1.8, "#ffffff", 0.95);
        true
    }

    /// An enamel dial with ∞ on it, the sign drawn crisp over it, a point of light running round it with a trail.
    fn badge(&self, c: &mut Canvas, b: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let ratio = ratio(c);
        let side = f64::from(b.w);
        let window = adjusted(b, -9.0, -9.0, 9.0, 9.0);
        let key = format!("badge {side} {ratio}");
        let Some(made) = self.made.get(key, || {
            let still = badge_still(window, b, ratio)?;
            let light = sheen::badge(&still[0], side, ratio);
            Some((still, light))
        }) else {
            return false;
        };
        let (still, light) = &*made;
        let s = &still[0];
        kit::lay(c, rect_f(f64::from(window.x), f64::from(window.y), f64::from(s.width()) / ratio, f64::from(s.height()) / ratio), s, 1.0);
        self.shine(c, light, window.x, window.y, t);
        let curve = lemniscate((f64::from(b.x) + side / 2.0, f64::from(b.y + b.h / 2.0)), side * 0.36, 160);
        if let Some(path) = kit::polyline(&curve, false) {
            for (width, color, alpha) in [(side * 0.06, PINK, 0.85), (side * 0.024, "#ffe3ee", 0.9)] {
                kit::stroke(c, &path, Shader::SolidColor(col(color, alpha)), width, LineCap::Round);
            }
        }
        let n = curve.len() - 1;
        let head = (t / 2.8).rem_euclid(1.0) * n as f64;
        let trail = 26;
        for j in 0..trail {
            let (a0, a1) = (head - f64::from(j) - 1.0, head - f64::from(j));
            let (i0, i1) = ((a0.floor() as i64).rem_euclid(n as i64) as usize, (a1.floor() as i64).rem_euclid(n as i64) as usize);
            let k = 1.0 - f64::from(j) / f64::from(trail);
            line_on(c, curve[i0], curve[i1], "#ffffff", 0.9 * k * k, &kit::pen(side * 0.05 * (0.4 + 0.6 * k), LineCap::Round, LineJoin::Bevel));
        }
        let i = head as usize % n;
        let f = head - head.floor();
        let (a, z) = (curve[i], curve[i + 1]);
        let (x, y) = (a.0 + (z.0 - a.0) * f, a.1 + (z.1 - a.1) * f);
        kit::soft_dot(c, x, y, side * 0.2, "#ffd6e6", 0.85);
        kit::soft_dot(c, x, y, side * 0.05, "#ffffff", 1.0);
        true
    }

    /// Blueprint paper with { 嘉宾 } on its top edge, the border broken round it, its 嘉宾 breathing.
    fn card(&self, c: &mut Canvas, rect: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let ratio = ratio(c);
        let px = (f64::from(rect.h) - CARD_TOP).mul_add(0.22, 0.0).clamp(10.0, 14.0);
        let Some(head) = self.headings.get(format!("heading {}", (px * 4.0).round()), || heading(px)) else { return false };
        let gap = head.boxed[2] + 8.0;
        let key = format!("card {} {} {ratio}", rect.w, rect.h);
        let Some(made) = self.made.get(key, || {
            let mut out = card_still(rect, ratio, gap)?;
            out.push(letters(&head, ratio)?);
            let light = sheen::card(&out[0], rect, ratio);
            Some((out, light))
        }) else {
            return false;
        };
        let (still, light) = &*made;
        let s = &still[0];
        kit::lay(c, rect_f(f64::from(rect.x), f64::from(rect.y), f64::from(s.width()) / ratio, f64::from(s.height()) / ratio), s, 1.0);
        self.shine(c, light, rect.x, rect.y, t);
        let [bx, by, bw, bh] = head.boxed;
        let (ox, oy) = (f64::from(rect.x + rect.w / 2.0) - bw / 2.0 - bx, f64::from(rect.y) + CARD_TOP - (by + bh / 2.0));
        let breathe = 0.75 + 0.25 * (t * 2.0 * PI / 3.6).sin();
        if let Some(glow) = &head.glow {
            let g = head.glow_box;
            kit::lay(c, rect_f(ox + g[0], oy + g[1], g[2], g[3]), glow, breathe as f32);
        }
        let l = &still[1];
        kit::lay(c, rect_f(ox + bx - 1.0, oy + by - 1.0, f64::from(l.width()) / ratio, f64::from(l.height()) / ratio), l, 1.0);
        true
    }

    fn draws_card(&self) -> bool {
        true
    }

    /// A plotted point, `size` canvas pixels.
    fn lead(&self, size: f32, index: usize) -> Option<Option<Pixmap>> {
        Some(Some(plotted(f64::from(size).round(), index)))
    }

    fn card_top(&self) -> Option<i32> {
        Some(CARD_TOP as i32)
    }

    fn card_pad(&self) -> Option<[i32; 4]> {
        Some(CARD_PAD)
    }

    fn animated(&self) -> bool {
        MARKS_ANIMATED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(c: &Canvas) -> usize {
        c.pixmap.pixels().iter().filter(|p| p.alpha() > 0).count()
    }

    #[test]
    fn the_overlay_gets_equations_own_marks_and_they_move() {
        let look = look();
        assert_eq!(look.key, "equation");
        let hook = look.marks.clone().expect("equation draws its marks");
        let draw = |t: f32| {
            let mut c = Canvas::new(420, 220, 1.5);
            assert!(hook.ring(&mut c, RectF::new(40.0, 40.0, 160.0, 50.0), t));
            assert!(hook.badge(&mut c, RectF::new(280.0, 30.0, 48.0, 48.0), t));
            assert!(hook.card(&mut c, RectF::new(40.0, 110.0, 200.0, 100.0), t));
            c
        };
        let (early, late) = (draw(0.3), draw(1.9));
        if let Some(dir) = std::env::var_os("BLACKLIST_SHOTS") {
            let _ = early.pixmap.save_png(std::path::Path::new(&dir).join("equation_marks.png"));
        }
        assert!(shown(&early) > 12000, "{}", shown(&early));
        assert_ne!(early.pixmap.data(), late.pixmap.data(), "the cursor and the light run");
        // The paper: navy, its border broken in the middle of the top edge for the heading.
        let paper = card_still(RectF::new(0.0, 0.0, 200.0, 100.0), 1.0, 60.0).unwrap();
        let mid = paper[0].pixel(100, 60).unwrap();
        assert!(mid.alpha() > 200 && mid.blue() > mid.red() + 30, "navy {mid:?}");
        let (edge, gap) = (paper[0].pixel(30, 11).unwrap(), paper[0].pixel(100, 11).unwrap());
        assert!(edge.green() > gap.green() + 40, "the border is broken where the heading sits: {edge:?} {gap:?}");
        let head = heading(12.0).unwrap();
        assert!(head.boxed[2] > 30.0 && head.glow.is_some(), "{:?}", head.boxed);
        let lead = hook.lead(27.0, 1).flatten().unwrap();
        assert_eq!((lead.width(), lead.height()), (27, 27));
        let dot = lead.pixel(13, 13).unwrap();
        assert!(dot.alpha() > 200 && dot.red() > dot.blue(), "the second lead is gold {dot:?}");
        assert!(hook.animated() && hook.draws_card());
        assert_eq!((hook.card_top(), hook.card_pad()), (Some(11), Some([12, 11, 14, 9])));
    }
}
