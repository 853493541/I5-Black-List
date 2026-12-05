//! neon.py's own 嘉宾 marks for the overlay: a magenta neon tube bent round the button with electrodes and clips,
//! stuttering on and humming; a cyan neon star on a smoked acrylic plate; a wet glass billboard with city lights
//! blurred in it, beaded with rain, a drop now and then running down, its tube and the cyan diamond on its plate
//! flickering on; a lit cyan diamond before each name.

use std::f64::consts::PI;
use std::sync::Arc;

use overlay::canvas::Canvas;
use overlay::paint::RectF;
use overlay::{Look, MarkHook};
use tiny_skia::{Color, IntSize, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Shader, Stroke, Transform};

use super::raster::{blur, glow, noise, picture, smooth, Grid, Img, Light};
use super::{rgb, CYAN, MAGENTA};
use crate::draw::{mix, win, Pt};
use crate::marks_kit::{self as kit, adjusted, col, Made};
use crate::pyrand::PyRandom;

const MARKS_ANIMATED: bool = true;
/// Room above the card for the little plate on its top edge.
const CARD_TOP: f64 = 8.0;
/// Room inside the card's neon tube for the names.
const CARD_PAD: [i32; 4] = [15, 10, 15, 10];
/// The marks' windows reach this far past what they mark (ui_overlay's _GLOW).
const ROOM: f64 = 9.0;
/// The lead's size in points that its picture is drawn for.
const LEAD: f64 = 18.0;

#[derive(Default)]
pub struct NeonMarks {
    made: Made<Vec<Pixmap>>,
}

/// The overlay's look for 霓虹: neon.LOOK, its marks drawn by `NeonMarks`.
pub fn look() -> Look {
    Look {
        key: "neon",
        glow: (255, 43, 214),
        rim: MAGENTA,
        band: (MAGENTA, CYAN),
        card: ("#1b0d3f", "#0a0620"),
        edge: MAGENTA,
        ink: "#f4fbff",
        flowers: [("#effeff", "#7ff9ff", CYAN), ("#fff0fb", "#ff7fe6", MAGENTA)],
        disc: ("#1d0f42", "#0a0620"),
        heart: ("#7ff9ff", "#14b8d6"),
        deep: "#d4149f",
        deep_glow: (255, 43, 214),
        marks: Some(Arc::new(NeonMarks::default())),
    }
}

fn pixmap(i: Img) -> Option<Pixmap> {
    Pixmap::from_vec(i.px.into_iter().flatten().collect(), IntSize::from_wh(i.w as u32, i.h as u32)?)
}

fn rgba(c: [f32; 3], alpha: f64) -> Color {
    Color::from_rgba(c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0), alpha.clamp(0.0, 1.0) as f32).unwrap_or(Color::TRANSPARENT)
}

/// A picture's size in pixels for `rect` at `scale`.
fn size_of(rect: RectF, scale: f64) -> (usize, usize) {
    ((f64::from(rect.w) * scale).ceil().max(1.0) as usize, (f64::from(rect.h) * scale).ceil().max(1.0) as usize)
}

/// _baked: what `draw` paints over `rect`, as a picture of `scale` pixels to the point.
fn baked(rect: RectF, scale: f64, draw: impl FnOnce(&mut Canvas)) -> Option<Pixmap> {
    let (w, h) = size_of(rect, scale);
    let (sx, sy) = (w as f32 / rect.w, h as f32 / rect.h);
    let mut c = Canvas { pixmap: Pixmap::new(w as u32, h as u32)?, ratio: 1.0, local: Transform::from_row(sx, 0.0, 0.0, sy, -rect.x * sx, -rect.y * sy), clip: None };
    draw(&mut c);
    Some(c.pixmap)
}

/// _over: what the strokes paint in white over `rect`, 0..1 per pixel.
fn over(rect: RectF, scale: f64, marks: &[(&Path, Stroke)]) -> Grid {
    let (w, h) = size_of(rect, scale);
    let (sx, sy) = (w as f32 / rect.w, h as f32 / rect.h);
    let at = Transform::from_row(sx, 0.0, 0.0, sy, -rect.x * sx, -rect.y * sy);
    let list: Vec<(&Path, Option<Stroke>)> = marks.iter().map(|(p, s)| (*p, Some(s.clone()))).collect();
    Grid { w, h, v: kit::coverage(w, h, at, &list) }
}

fn round_pen(width: f64) -> Stroke {
    kit::pen(width, LineCap::Round, LineJoin::Round)
}

fn pen_on(c: &mut Canvas, path: &Path, color: Color, pen: &Stroke) {
    let paint = Paint { shader: Shader::SolidColor(color), anti_alias: true, ..Paint::default() };
    let at = c.transform();
    c.pixmap.stroke_path(path, &paint, pen, at, c.clip.as_ref());
}

/// _mark_glow: the bloom of a mark's tube, per pixel; `spread` its reach, fading out over `fade` points toward
/// the picture's edges so they never cut it off.
fn mark_glow(rect: RectF, scale: f64, tube: &Path, width: f64, tint: &str, spread: f64, fade: f64) -> Option<Pixmap> {
    let core = over(rect, scale, &[(tube, round_pen(width))]);
    let (w, h) = (core.w, core.h);
    let (a, b, d) = (blur(&core, 0.8 * scale), blur(&core, 2.8 * scale * spread), blur(&core, 6.5 * scale * spread));
    let color = rgb(tint);
    let reach = (fade * scale) as f32;
    let light: Light = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let edge = x.min(w as f32 - 1.0 - x).min(y.min(h as f32 - 1.0 - y));
            let k = smooth(0.0, reach, edge);
            let halo = a.v[i] * 1.2 + b.v[i] * 1.1 + d.v[i] * 0.85;
            let hot = core.v[i].powf(1.5);
            std::array::from_fn(|c| (halo * color[c] + hot * (color[c] * 0.5 + 0.35)) * k)
        })
        .collect();
    pixmap(glow(w, h, &light))
}

/// _tube: a lit neon tube along path, `width` wide: its coloured glass, then its white-hot middle.
fn tube(c: &mut Canvas, path: &Path, tint: &str, level: f64, width: f64) {
    pen_on(c, path, rgba(rgb(tint), 0.5 * level), &round_pen(width));
    pen_on(c, path, rgba(mix(tint, "#ffffff", 0.75), 0.95 * level), &round_pen(width * 3.0 / 7.0));
}

/// _unlit: a neon tube switched off: pale glass, a highlight along its top.
fn unlit(c: &mut Canvas, path: &Path, width: f64) {
    pen_on(c, path, col("#6a5a80", 0.55), &round_pen(width));
    if let Some(up) = path.clone().transform(Transform::from_translate(0.0, (-width * 0.18) as f32)) {
        pen_on(c, &up, col("#efe6ff", 0.32), &round_pen(width * 0.3));
    }
}

/// _metal: a little piece of dark metal, lit from above.
fn metal(c: &mut Canvas, x: f64, y: f64, w: f64, h: f64, radius: f64) {
    if let Some(piece) = kit::rounded(RectF::new(x as f32, y as f32, w as f32, h as f32), radius) {
        kit::fill(c, &piece, Shader::SolidColor(col("#2c2540", 1.0)));
        pen_on(c, &piece, col("#0e0a16", 0.9), &kit::pen(0.6, LineCap::Square, LineJoin::Bevel));
    }
    if let Some(top) = kit::line((x + radius * 0.6, y + 0.5), (x + w - radius * 0.6, y + 0.5)) {
        pen_on(c, &top, col("#8d82ad", 0.8), &kit::pen(0.6, LineCap::Square, LineJoin::Bevel));
    }
}

/// _flick: how lit a mark's tube is, t seconds after the mark showed: stuttering on at `on`, then humming, and once a
/// period stuttering again, as a tired tube does.
fn flick(t: f64, on: f64, period: f64) -> f64 {
    let age = t - on;
    if age < 0.0 {
        return 0.0;
    }
    for (end, level) in [(0.05, 1.0), (0.1, 0.12), (0.16, 0.85), (0.2, 0.05), (0.26, 0.7), (0.3, 0.3), (0.36, 0.9)] {
        if age < end {
            return level;
        }
    }
    let again = (age - 0.36).rem_euclid(period) - (period - 0.3);
    if again > 0.0 {
        for (end, level) in [(0.04, 0.3), (0.08, 1.0), (0.13, 0.15), (0.3, 0.95)] {
            if again < end {
                return level;
            }
        }
    }
    0.94 + 0.06 * (t * 21.0).sin() * (t * 6.7).sin()
}

/// A quarter of a circle round (cx, cy) from `from` degrees, counterclockwise as Qt's arcTo goes.
fn arc(pb: &mut PathBuilder, cx: f64, cy: f64, r: f64, from: f64) {
    for i in 1..=12 {
        let a = (from + 90.0 * f64::from(i) / 12.0).to_radians();
        pb.line_to((cx + r * a.cos()) as f32, (cy - r * a.sin()) as f32);
    }
}

/// The ring's tube: bent round the button, its ends meeting at the bottom left; and where the ends are.
fn ring_path(cover: RectF) -> Option<(Path, [f64; 2], [f64; 4])> {
    let body = adjusted(cover, 1.8, 1.8, -1.8, -1.8);
    let (left, top, right, bottom) = (f64::from(body.x), f64::from(body.y), f64::from(body.right()), f64::from(body.bottom()));
    let r = (f64::from(body.h) * 0.2).min(11.0);
    let ends = [left + r + 6.0, left + r + 17.0];
    let mut pb = PathBuilder::new();
    pb.move_to(ends[1] as f32, bottom as f32);
    pb.line_to((right - r) as f32, bottom as f32);
    arc(&mut pb, right - r, bottom - r, r, 270.0);
    pb.line_to(right as f32, (top + r) as f32);
    arc(&mut pb, right - r, top + r, r, 0.0);
    pb.line_to((left + r) as f32, top as f32);
    arc(&mut pb, left + r, top + r, r, 90.0);
    pb.line_to(left as f32, (bottom - r) as f32);
    arc(&mut pb, left + r, bottom - r, r, 180.0);
    pb.line_to(ends[0] as f32, bottom as f32);
    Some((pb.finish()?, ends, [left, top, right, bottom]))
}

/// _ring_art: the button's neon tube, held by clips: pictures of it off, lit with its bloom, and its hardware.
fn ring_art(cover: RectF, scale: f64) -> Option<Vec<Pixmap>> {
    let area = adjusted(cover, -ROOM as f32, -ROOM as f32, ROOM as f32, ROOM as f32);
    let width = 3.0;
    let (path, ends, [left, top, right, bottom]) = ring_path(cover)?;
    let light = mark_glow(area, scale, &path, width, MAGENTA, 1.0, ROOM * 0.8)?;
    let off = baked(area, scale, |q| unlit(q, &path, width))?;
    let lit = baked(area, scale, |q| {
        kit::lay(q, area, &light, 1.0);
        tube(q, &path, MAGENTA, 1.0, width);
    })?;
    let hardware = baked(area, scale, |q| {
        // The electrodes: dark metal caps on the tube's two ends.
        for (x, way) in [(ends[0], 1.0), (ends[1], -1.0)] {
            metal(q, x - if way > 0.0 { 5.0 } else { 0.0 }, bottom - 2.4, 5.0, 4.8, 1.4);
            if let Some(wire) = kit::line((x + way * 0.5, bottom + 2.4), (x + way * 0.5, bottom + 5.5)) {
                pen_on(q, &wire, col("#120c1c", 0.9), &kit::pen(0.9, LineCap::Square, LineJoin::Bevel));
            }
        }
        // Clips holding it to the wall.
        let (w, h) = (right - left, bottom - top);
        for (x, y) in [(left + w * 0.3, top), (left + w * 0.7, top), (left + w * 0.72, bottom)] {
            metal(q, x - 1.3, y - 3.2, 2.6, 6.4, 0.6);
        }
        for (x, y) in [(left, top + h / 2.0), (right, top + h / 2.0)] {
            metal(q, x - 3.2, y - 1.3, 6.4, 2.6, 0.6);
        }
    })?;
    Some(vec![off, lit, hardware])
}

/// _star_path: a five-pointed star round `at`.
fn star_path(at: Pt, r: f64, inner: f64) -> Option<Path> {
    let points: Vec<(f64, f64)> = (0..10)
        .map(|i| {
            let a = -PI / 2.0 + f64::from(i) * PI / 5.0;
            let d = if i % 2 == 0 { r } else { inner };
            (at[0] + a.cos() * d, at[1] + a.sin() * d)
        })
        .collect();
    kit::polygon(&points)
}

/// _plate: a dark sign plate over `area`, per pixel: smoked violet acrylic with a faint grain and sheen, a lit bevel
/// along its top left and a dark one at its bottom right.
fn plate(area: RectF, rect: RectF, scale: f64, radius: f64) -> Option<Pixmap> {
    let (w, h) = size_of(area, scale);
    let (sx, sy) = (w as f32 / area.w, h as f32 / area.h);
    let mut shape = kit::Ink::new(w, h, Transform::from_row(sx, 0.0, 0.0, sy, -area.x * sx, -area.y * sy))?;
    shape.fill(&kit::rounded(rect, radius)?, 1.0);
    let m = shape.coverage();
    let grain = noise(w, h, (2.5 * scale).max(2.0), 2, 3);
    let k = (scale.round() as usize).max(1);
    let at = |x: usize, y: usize| m[y * w + x];
    let (top_c, bottom_c, sheen_c, bevel) = (rgb("#1d0f44"), rgb("#08041c"), rgb("#bfb3ff"), rgb("#a79ad6"));
    let (rl, rt, rh) = (f64::from(rect.x), f64::from(rect.y), f64::from(rect.h));
    let color: Light = (0..w * h)
        .map(|i| {
            let (xi, yi) = (i % w, i / w);
            let x = f64::from(area.x) + (xi as f64 + 0.5) * f64::from(area.w) / w as f64;
            let y = f64::from(area.y) + (yi as f64 + 0.5) * f64::from(area.h) / h as f64;
            let v = ((y - rt) / rh).clamp(0.0, 1.0) as f32;
            let sheen = (-(((x - rl) * 0.55 + (y - rt) - rh * 0.32) / (rh * 0.16)).powi(2)).exp() as f32;
            // np.roll: the pixel k up and left of this one, or k down and right, wrapping round.
            let lit = (m[i] - at((xi + w - k % w) % w, (yi + h - k % h) % h)).clamp(0.0, 1.0);
            let shade = (m[i] - at((xi + k) % w, (yi + k) % h)).clamp(0.0, 1.0);
            std::array::from_fn(|c| {
                let base = (top_c[c] * (1.0 - v) + bottom_c[c] * v) * (0.86 + 0.28 * grain.v[i]) + sheen_c[c] * sheen * 0.08;
                base * (1.0 - shade * 0.6) + bevel[c] * lit * 0.55
            })
        })
        .collect();
    let alpha: Vec<f32> = m.iter().map(|a| a * 0.95).collect();
    pixmap(picture(w, h, &color, &alpha))
}

/// _badge_art: the neon star sign, a dark plate with four screws and a cyan star tube on it: pictures of the plate,
/// the tube off, and the tube lit with its bloom.
fn badge_art(b: RectF, scale: f64) -> Option<Vec<Pixmap>> {
    let area = adjusted(b, -ROOM as f32, -ROOM as f32, ROOM as f32, ROOM as f32);
    let side = f64::from(b.w);
    let s = (side * 0.05) as f32;
    let sheet = adjusted(b, s, s, -s, -s);
    let back = plate(area, sheet, scale, side * 0.2)?;
    let path = star_path([f64::from(b.x + b.w / 2.0), f64::from(b.y + b.h / 2.0) + side * 0.03], side * 0.33, side * 0.145)?;
    let width = (side * 0.055).max(1.6);
    let light = mark_glow(area, scale, &path, width, CYAN, side / 56.0, ROOM * 0.8)?;
    let plated = baked(area, scale, |q| {
        kit::lay(q, area, &back, 1.0);
        for (dx, dy) in [(0.15, 0.15), (0.85, 0.15), (0.15, 0.85), (0.85, 0.85)] {
            let (x, y) = (f64::from(sheet.x) + f64::from(sheet.w) * dx, f64::from(sheet.y) + f64::from(sheet.h) * dy);
            for (cx, cy, r, color, alpha) in [(x, y, side * 0.028, "#463c63", 1.0), (x - side * 0.008, y - side * 0.008, side * 0.011, "#b4a8dc", 0.8)] {
                if let Some(dot) = PathBuilder::from_circle(cx as f32, cy as f32, r as f32) {
                    kit::fill(q, &dot, Shader::SolidColor(col(color, alpha)));
                }
            }
        }
    })?;
    let off = baked(area, scale, |q| unlit(q, &path, width))?;
    let lit = baked(area, scale, |q| {
        kit::lay(q, area, &light, 1.0);
        tube(q, &path, CYAN, 1.0, width);
    })?;
    Some(vec![plated, off, lit])
}

/// _drops: raindrops beaded on glass, shaded per pixel into `color` (a picture of `rect`): each a little lens, dark
/// at its top edge, bright at its bottom where the light comes through, a sharp highlight up and left, and a faint
/// shadow ring round it.
fn drops(color: &mut Light, w: usize, h: usize, rect: RectF, beads: &[(f64, f64, f64)], scale: f64) {
    let (px, py) = (f64::from(rect.w) / w as f64, f64::from(rect.h) / h as f64);
    let (x0, y0) = (f64::from(rect.x) + 0.5 * px, f64::from(rect.y) + 0.5 * py);
    let pink = rgb("#e7a0ff");
    for &(cx, cy, r) in beads {
        let rows = (((cy - r * 1.6 - y0) * scale) as i64).max(0) as usize..((((cy + r * 1.6 - y0) * scale) as i64 + 2).max(0) as usize).min(h);
        let cols = (((cx - r * 1.6 - x0) * scale) as i64).max(0) as usize..((((cx + r * 1.6 - x0) * scale) as i64 + 2).max(0) as usize).min(w);
        let edge = (1.0 / (r * scale).max(1.0)) as f32;
        for yi in rows {
            for xi in cols.clone() {
                let (dx, dy) = (((x0 + xi as f64 * px - cx) / r) as f32, ((y0 + yi as f64 * py - cy) / r) as f32);
                let d = dx.hypot(dy);
                let inside = 1.0 - smooth(1.0 - edge, 1.0 + edge, d);
                let ring = smooth(0.95, 1.1, d) * (1.0 - smooth(1.1, 1.5, d));
                let dark = smooth(0.35, 1.0, d) * smooth(0.2, -0.9, dy) * 0.7;
                let bright = smooth(-0.1, 0.8, dy) * (1.0 - smooth(0.75, 1.0, d)) * smooth(0.2, 0.75, d);
                let shine = (-((dx + 0.3).powi(2) + (dy + 0.4).powi(2)) / 0.05).exp();
                let p = &mut color[yi * w + xi];
                for c in 0..3 {
                    p[c] = p[c] * (1.0 - ring * 0.4 - inside * dark) + inside * bright * pink[c] * 0.6 + inside * shine * 0.7;
                }
            }
        }
    }
}

fn diamond(at: Pt, half_width: f64, half_height: f64) -> PathBuilder {
    let mut pb = PathBuilder::new();
    pb.move_to(at[0] as f32, (at[1] - half_height) as f32);
    pb.line_to((at[0] + half_width) as f32, at[1] as f32);
    pb.line_to(at[0] as f32, (at[1] + half_height) as f32);
    pb.line_to((at[0] - half_width) as f32, at[1] as f32);
    pb.close();
    pb
}

/// _card_art: the billboard, wet smoked glass per pixel with city lights blurred in it, raindrops beaded on it and two
/// clear runs where drops slid down; its magenta tube off and lit with its bloom; and the little plate on its top edge
/// with a cyan diamond lit with its bloom.
fn card_art(rect: RectF, scale: f64) -> Option<Vec<Pixmap>> {
    let body = adjusted(rect, 0.5, CARD_TOP as f32 + 0.5, -0.5, -0.5);
    let (bl, bt, bw, bh) = (f64::from(body.x), f64::from(body.y), f64::from(body.w), f64::from(body.h));
    let radius = 5.0;
    let (w, h) = size_of(rect, scale);
    let (sx, sy) = (w as f32 / rect.w, h as f32 / rect.h);
    let mut shape = kit::Ink::new(w, h, Transform::from_row(sx, 0.0, 0.0, sy, -rect.x * sx, -rect.y * sy))?;
    shape.fill(&kit::rounded(body, radius)?, 1.0);
    let m = shape.coverage();
    let (px, py) = (f64::from(rect.w) / w as f64, f64::from(rect.h) / h as f64);
    let xy = |i: usize| (f64::from(rect.x) + ((i % w) as f64 + 0.5) * px, f64::from(rect.y) + ((i / w) as f64 + 0.5) * py);
    let (top_c, bottom_c) = (rgb("#1d0e44"), rgb("#0a0520"));
    let mut color: Light = (0..w * h)
        .map(|i| {
            let v = ((xy(i).1 - bt) / bh).clamp(0.0, 1.0) as f32;
            std::array::from_fn(|c| top_c[c] * (1.0 - v) + bottom_c[c] * v)
        })
        .collect();
    let mut rnd = PyRandom::new((bw * 7.0 + bh) as u32);
    // City lights far behind the glass, out of focus.
    for _ in 0..8 {
        let (cx, cy) = (bl + rnd.uniform(0.0, bw), bt + bh * rnd.uniform(0.3, 1.0));
        let r = rnd.uniform(5.0, 12.0);
        let tint = rgb(rnd.choice(&["#ffb46a", "#ffb46a", CYAN, MAGENTA, "#7f6bff"]));
        let k = rnd.uniform(0.08, 0.16) as f32;
        for (i, p) in color.iter_mut().enumerate() {
            let (x, y) = xy(i);
            let d = ((x - cx).hypot(y - cy) / r) as f32;
            let disc = (1.0 - smooth(0.85, 1.0, d)) * (0.55 + 0.45 * smooth(0.5, 0.95, d));
            for c in 0..3 {
                p[c] += disc * tint[c] * k;
            }
        }
    }
    let mist = noise(w, h, (4.0 * scale).max(2.0), 3, 12);
    let runs = [bl + bw * rnd.uniform(0.15, 0.85), bl + bw * rnd.uniform(0.15, 0.85)];
    let sheen_c = rgb("#c8bfff");
    for (i, p) in color.iter_mut().enumerate() {
        let (x, y) = xy(i);
        let clear = runs
            .iter()
            .map(|run| (-((x - run) / 1.6).powi(2)).exp() as f32 * smooth((bt + 4.0) as f32, (bt + bh * 0.5) as f32, y as f32))
            .fold(0f32, f32::max);
        let sheen = (-(((x - bl) * 0.5 + (y - bt) - bh * 0.15) / (bh * 0.22)).powi(2)).exp() as f32;
        for c in 0..3 {
            p[c] = p[c] * (0.86 + 0.26 * mist.v[i] * (1.0 - clear)) * (1.0 - 0.25 * clear) + sheen_c[c] * sheen * 0.08;
        }
    }
    let mut beads = Vec::new();
    for _ in 0..(bw * bh / 120.0) as usize {
        let r = if rnd.random() < 0.65 { rnd.uniform(0.8, 1.4) } else { rnd.uniform(1.6, 2.8) };
        let x = bl + rnd.uniform(3.0, bw - 3.0);
        beads.push((x, bt + rnd.uniform(3.0, bh - 3.0), r));
    }
    for run in runs {
        for k in 0..4 {
            let x = run + rnd.uniform(-0.8, 0.8);
            beads.push((x, bt + bh * (0.55 + 0.1 * f64::from(k)), rnd.uniform(0.5, 0.9)));
        }
    }
    drops(&mut color, w, h, rect, &beads, scale);
    let alpha: Vec<f32> = m.iter().map(|a| a * 0.94).collect();
    let glass = pixmap(picture(w, h, &color, &alpha))?;
    let width = 2.2;
    let frame = kit::rounded(adjusted(body, 2.6, 2.6, -2.6, -2.6), radius - 1.5)?;
    let light = mark_glow(rect, scale, &frame, width, MAGENTA, 0.8, 2.0)?;
    let tag = RectF::new(body.x + body.w / 2.0 - 17.0, rect.y + 0.8, 34.0, CARD_TOP as f32 + 4.5);
    let mid = [f64::from(tag.x + tag.w / 2.0), f64::from(tag.y + tag.h / 2.0)];
    let mut mark = diamond(mid, f64::from(tag.h) * 0.28, f64::from(tag.h) * 0.36);
    for way in [-1.0, 1.0] {
        mark.move_to((mid[0] + way * 5.5) as f32, mid[1] as f32);
        mark.line_to((mid[0] + way * 11.5) as f32, mid[1] as f32);
    }
    let mark = mark.finish()?;
    let off = baked(rect, scale, |q| {
        unlit(q, &frame, width);
        if let Some(plate) = kit::rounded(tag, 2.5) {
            kit::fill(q, &plate, Shader::SolidColor(col("#0d0722", 0.96)));
            pen_on(q, &plate, col("#5a4c7a", 0.9), &kit::pen(0.8, LineCap::Square, LineJoin::Bevel));
        }
        let (l, t, r) = (f64::from(tag.x), f64::from(tag.y), f64::from(tag.right()));
        if let Some(edge) = kit::line((l + 2.5, t + 0.6), (r - 2.5, t + 0.6)) {
            pen_on(q, &edge, col("#a79ad6", 0.7), &kit::pen(0.6, LineCap::Square, LineJoin::Bevel));
        }
    })?;
    let lit = baked(rect, scale, |q| {
        kit::lay(q, rect, &light, 1.0);
        tube(q, &frame, MAGENTA, 1.0, width);
    })?;
    let mark_light = mark_glow(rect, scale, &mark, 1.3, CYAN, 0.4, 2.0)?;
    let sign = baked(rect, scale, |q| {
        kit::lay(q, rect, &mark_light, 1.0);
        tube(q, &mark, CYAN, 1.0, 1.3);
    })?;
    Some(vec![glass, off, lit, sign])
}

/// _bead: one raindrop on the glass, a picture to slide down it, and its size in points.
fn bead(scale: f64) -> Option<Vec<Pixmap>> {
    let r = 2.2;
    let rect = RectF::new((-r * 1.6) as f32, (-r * 1.6) as f32, (r * 3.2) as f32, (r * 3.2) as f32);
    let side = ((f64::from(rect.w) * scale).ceil() as usize).max(4);
    let mut color: Light = vec![rgb("#120830"); side * side];
    drops(&mut color, side, side, rect, &[(0.0, 0.0, r)], scale);
    let step = f64::from(rect.w) / side as f64;
    let alpha: Vec<f32> = (0..side * side)
        .map(|i| {
            let (x, y) = (f64::from(rect.x) + ((i % side) as f64 + 0.5) * step, f64::from(rect.y) + ((i / side) as f64 + 0.5) * step);
            (1.0 - smooth(0.9, 1.45, (x.hypot(y) / r) as f32)) * 0.95
        })
        .collect();
    pixmap(picture(side, side, &color, &alpha)).map(|p| vec![p])
}

impl MarkHook for NeonMarks {
    /// The button ringed by a magenta neon tube that stutters on, hums, and now and then flickers.
    fn ring(&self, c: &mut Canvas, cover: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let scale = kit::sharpness(c).max(1.0);
        let key = format!("ring {:.1} {:.1} {scale}", cover.w, cover.h);
        let Some(art) = self.made.get(key, || ring_art(RectF::new(0.0, 0.0, cover.w, cover.h), scale)) else { return false };
        let area = adjusted(cover, -ROOM as f32, -ROOM as f32, ROOM as f32, ROOM as f32);
        kit::lay(c, area, &art[0], 1.0);
        kit::lay(c, area, &art[1], flick(t, 0.0, 6.2) as f32);
        kit::lay(c, area, &art[2], 1.0);
        true
    }

    /// A cyan neon star on a dark sign plate, stuttering on just after the ring.
    fn badge(&self, c: &mut Canvas, b: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let scale = kit::sharpness(c).max(1.0);
        let key = format!("badge {:.1} {scale}", b.w);
        let Some(art) = self.made.get(key, || badge_art(RectF::new(0.0, 0.0, b.w, b.h), scale)) else { return false };
        let area = adjusted(b, -ROOM as f32, -ROOM as f32, ROOM as f32, ROOM as f32);
        kit::lay(c, area, &art[0], 1.0);
        kit::lay(c, area, &art[1], 1.0);
        kit::lay(c, area, &art[2], flick(t, 0.2, 5.3) as f32);
        true
    }

    /// The wet glass billboard: its tube flickering on, and every few seconds a drop running down.
    fn card(&self, c: &mut Canvas, rect: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let scale = kit::sharpness(c).max(1.0);
        let key = format!("card {:.1} {:.1} {scale}", rect.w, rect.h);
        let Some(art) = self.made.get(key, || card_art(RectF::new(0.0, 0.0, rect.w, rect.h), scale)) else { return false };
        let Some(drop) = self.made.get(format!("bead {scale}"), || bead(scale)) else { return false };
        kit::lay(c, rect, &art[0], 1.0);
        let body = adjusted(rect, 4.0, CARD_TOP as f32 + 4.0, -4.0, -4.0);
        let (cycle, age) = ((t + 1.2).div_euclid(4.6), (t + 1.2).rem_euclid(4.6));
        if age < 1.6 && body.h > 8.0 {
            let mut rnd = PyRandom::new(cycle as u32);
            let at = f64::from(body.x) + f64::from(body.w) * rnd.uniform(0.1, 0.9);
            let k = (age / 1.6).powf(1.7);
            let top = f64::from(body.y) + 2.0;
            let y = top + (f64::from(body.h) - 4.0) * k;
            let fade = 1.0 - win(age, 1.35, 1.6);
            if let Some(trail) = kit::line((at, top), (at + 0.4, y)) {
                pen_on(c, &trail, col("#05021a", 0.35 * fade), &kit::pen(1.6, LineCap::Round, LineJoin::Bevel));
            }
            let side = f64::from(drop[0].width()) / scale;
            kit::lay(c, RectF::new((at - side / 2.0) as f32, (y - side / 2.0) as f32, side as f32, side as f32), &drop[0], fade as f32);
        }
        kit::lay(c, rect, &art[1], 1.0);
        kit::lay(c, rect, &art[2], flick(t, 0.1, 7.4) as f32);
        kit::lay(c, rect, &art[3], flick(t, 0.45, 8.1) as f32);
        true
    }

    fn draws_card(&self) -> bool {
        true
    }

    /// A cyan neon diamond, lit, with its bloom; `size` canvas pixels, drawn as an 18-point lead is.
    fn lead(&self, size: f32, _index: usize) -> Option<Option<Pixmap>> {
        let device = f64::from(size).round().max(1.0);
        let scale = device / LEAD;
        let built = self.made.get(format!("lead {device}"), || {
            let rect = RectF::new(0.0, 0.0, LEAD as f32, LEAD as f32);
            let m = LEAD / 2.0;
            let gem = diamond([m, m], LEAD * 0.24, LEAD * 0.34).finish()?;
            let width = LEAD * 0.09;
            let light = mark_glow(rect, scale, &gem, width, CYAN, LEAD / 40.0, LEAD * 0.15)?;
            let mut out = baked(rect, scale, |q| {
                kit::lay(q, rect, &light, 1.0);
                tube(q, &gem, CYAN, 1.0, width);
                if let Some(heart) = diamond([m, m], LEAD * 0.05, LEAD * 0.07).finish() {
                    kit::fill(q, &heart, Shader::SolidColor(col("#ffd6f6", 0.9)));
                }
            })?;
            // The picture is exactly `device` pixels square, as the lead's place is.
            if out.width() as f64 != device {
                out = baked(rect, scale, |q| kit::lay(q, rect, &out, 1.0))?;
            }
            Some(vec![out])
        });
        Some(built.map(|b| b[0].clone()))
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
    fn the_overlay_gets_neons_own_marks_and_they_flicker_on() {
        let look = look();
        assert_eq!(look.key, "neon");
        let hook = look.marks.clone().expect("neon draws its marks");
        let draw = |t: f32| {
            let mut c = Canvas::new(420, 220, 1.5);
            assert!(hook.ring(&mut c, RectF::new(40.0, 40.0, 160.0, 50.0), t));
            assert!(hook.badge(&mut c, RectF::new(280.0, 30.0, 48.0, 48.0), t));
            assert!(hook.card(&mut c, RectF::new(40.0, 110.0, 200.0, 100.0), t));
            c
        };
        let (dark, lit) = (draw(0.075), draw(1.9));
        if let Some(dir) = std::env::var_os("BLACKLIST_SHOTS") {
            let _ = lit.pixmap.save_png(std::path::Path::new(&dir).join("neon_marks.png"));
        }
        assert!(shown(&lit) > 12000, "{}", shown(&lit));
        // Stuttering on: at 0.075 s the ring's tube is nearly dark, by 1.9 s it hums.
        let tube_at = |c: &Canvas| c.pixmap.pixel(((40.0 + 80.0) * 1.5) as u32, ((40.0 + 1.8) * 1.5) as u32).unwrap();
        let (off, on) = (tube_at(&dark), tube_at(&lit));
        assert!(on.red() > off.red() + 60 && on.blue() > 150, "the ring lights magenta: {off:?} → {on:?}");
        assert_eq!(flick(-0.1, 0.0, 6.2), 0.0);
        assert!((flick(0.33, 0.0, 6.2) - 0.9).abs() < 1e-9);
        // The glass is dark violet, the star cyan when lit.
        let art = card_art(RectF::new(0.0, 0.0, 200.0, 100.0), 1.0).unwrap();
        let glass = art[0].pixel(100, 60).unwrap();
        assert!(glass.alpha() > 200 && glass.blue() > glass.green(), "violet glass {glass:?}");
        let badge = badge_art(RectF::new(0.0, 0.0, 48.0, 48.0), 1.0).unwrap();
        let star = badge[2].pixel(9 + 24, 9 + 24 + 1 - 16).unwrap();
        assert!(star.green() > star.red() + 40, "a cyan star {star:?}");
        let lead = hook.lead(27.0, 0).flatten().unwrap();
        assert_eq!((lead.width(), lead.height()), (27, 27));
        let gem = lead.pixel(13, 4).unwrap();
        assert!(gem.alpha() > 120 && gem.green() > gem.red(), "a cyan diamond {gem:?}");
        assert!(hook.animated() && hook.draws_card());
        assert_eq!((hook.card_top(), hook.card_pad()), (Some(8), Some([15, 10, 15, 10])));
    }
}
