//! angel.py's own 嘉宾 marks for the overlay: a gilded frame on the button with two glints running round it, a gold
//! rosette with a honey-glass boss, a lancet window of golden glass, a cut gold star before each name.

use std::f64::consts::PI;
use std::sync::{Arc, OnceLock};

use overlay::canvas::Canvas;
use overlay::paint::RectF;
use overlay::{Look, MarkHook};
use tiny_skia::{
    BlendMode, FillRule, IntSize, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, SpreadMode, Stroke,
    Transform,
};

use super::gild::gild_shaded;
use super::glass::{noise, HONEY};
use super::light::spark;
use super::lines::{circle, foil, scroll};
use super::px::{blur, glow, metal, picture, pyround, ramp, rgb, shift, smooth, Grid, Pic};
use crate::draw::{ease_in_out, Pt};
use crate::marks_kit::{self as kit, adjusted, col, Made};
use crate::neon::fx::catmull;

const MARKS_ANIMATED: bool = true;
const CARD_TOP: f64 = 30.0;
const CARD_PAD: [i32; 4] = [15, 5, 15, 10];
const CARD_LOW: &str = "#f4cf7c";

#[derive(Default)]
pub struct AngelMarks {
    made: Made<Vec<Pixmap>>,
}

/// The overlay's look for 金色传说: angel.LOOK, its marks drawn by `AngelMarks`.
pub fn look() -> Look {
    Look {
        key: "angel",
        glow: (255, 208, 120),
        rim: "#e9bd5c",
        band: ("#fff1c4", "#d9a441"),
        card: ("#fff0c4", CARD_LOW),
        edge: "#c8952e",
        ink: "#3a2206",
        flowers: [("#fffbea", "#f5d47e", "#c8922e"), ("#fff3d0", "#ffd98a", "#b07a22")],
        disc: ("#fff3d0", "#e9bd5c"),
        heart: ("#ffe08a", "#c8922e"),
        deep: "#b8862b",
        deep_glow: (240, 190, 90),
        marks: Some(Arc::new(AngelMarks::default())),
    }
}

fn pixmap(p: Pic) -> Option<Pixmap> {
    Pixmap::from_vec(p.px, IntSize::from_wh(p.w as u32, p.h as u32)?)
}

/// angel._spark, made once.
fn mote() -> Option<&'static Pixmap> {
    static SPARK: OnceLock<Option<Pixmap>> = OnceLock::new();
    SPARK.get_or_init(|| pixmap(spark())).as_ref()
}

/// angel._lay in Plus: the mote `r` round at (x, y), as bright as `alpha`.
fn lay_light(c: &mut Canvas, x: f64, y: f64, r: f64, alpha: f64) {
    if alpha <= 0.01 || r <= 0.2 {
        return;
    }
    if let Some(spark) = mote() {
        let rect = RectF::new((x - r) as f32, (y - r) as f32, (2.0 * r) as f32, (2.0 * r) as f32);
        kit::lay_as(c, rect, spark, alpha.clamp(0.0, 1.0) as f32, BlendMode::Plus);
    }
}

fn polyline(points: &[Pt]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(points[0][0] as f32, points[0][1] as f32);
    for p in &points[1..] {
        pb.line_to(p[0] as f32, p[1] as f32);
    }
    pb.finish()
}

fn rect_f(x: f64, y: f64, w: f64, h: f64) -> RectF {
    RectF::new(x as f32, y as f32, w as f32, h as f32)
}

/// light.mask: what white pens `width` wide (or fills, for None) cover of each pixel, 0..1, over `w` by `h` pixels
/// at `scale` pixels to the point from `origin`.
fn mask(w: usize, h: usize, scale: f64, origin: (f64, f64), marks: &[(&Path, Option<f64>)]) -> Grid {
    let Some(mut pm) = Pixmap::new(w as u32, h as u32) else { return Grid::new(w, h) };
    let at = Transform::from_row(scale as f32, 0.0, 0.0, scale as f32, (-origin.0 * scale) as f32, (-origin.1 * scale) as f32);
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    for (path, width) in marks {
        match width {
            Some(width) => {
                let pen = Stroke { width: *width as f32, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
                pm.stroke_path(path, &paint, &pen, at, None);
            }
            None => pm.fill_path(path, &paint, FillRule::Winding, at, None),
        }
    }
    Grid { w, h, v: pm.pixels().iter().map(|p| f32::from(p.alpha()) / 255.0).collect() }
}

/// angel._ring_lines: the frame (molding, a fine line within it, a quatrefoil at each corner, a crest over the middle
/// and a pendant under it, filigree scrolls either side) and the molding alone.
fn ring_lines(cover: RectF) -> Option<(Vec<Path>, Path, RectF, f64)> {
    let (left, top, right, bottom) = (f64::from(cover.x), f64::from(cover.y), f64::from(cover.right()), f64::from(cover.bottom()));
    let radius = f64::from(cover.h) * 0.14;
    let molding_rect = adjusted(cover, 1.8, 1.8, -1.8, -1.8);
    let molding = kit::rounded(molding_rect, radius)?;
    let mut frame = vec![molding.clone()];
    frame.extend(kit::rounded(adjusted(cover, 5.5, 5.5, -5.5, -5.5), (radius - 4.0).max(1.0)));
    let unit = f64::from(cover.h) / 80.0;
    for (x, y) in [(left, top), (right, top), (left, bottom), (right, bottom)] {
        let cx = x + if x == left { 4.5 } else { -4.5 } * unit;
        let cy = y + if y == top { 4.5 } else { -4.5 } * unit;
        frame.extend(polyline(&foil(cx, cy, 7.5 * unit, 4, PI / 4.0)));
        frame.extend(polyline(&circle(cx, cy, 1.6 * unit, 8)));
    }
    let cx = (left + right) / 2.0;
    let (top, bottom) = (top + 1.8, bottom - 1.8);
    for (y, sign) in [(top, -1.0), (bottom, 1.0)] {
        let rise = 7.5 * unit;
        let crest = [[cx - 17.0 * unit, y], [cx - 7.0 * unit, y + sign * rise * 0.55], [cx, y + sign * rise], [cx + 7.0 * unit, y + sign * rise * 0.55], [cx + 17.0 * unit, y]];
        frame.extend(polyline(&catmull(&crest, 8)));
        frame.extend(polyline(&circle(cx, y + sign * rise * 0.25, 1.7 * unit, 8)));
    }
    for side in [-1.0, 1.0] {
        for (k, length) in [(0.0, 30.0), (1.0, 20.0)] {
            let heading = if side > 0.0 { 0.0 } else { PI };
            let x = cx + side * (21.0 + 13.0 * k) * unit;
            frame.extend(polyline(&scroll([x, top + 0.5], heading + side * 0.25, length * unit, side * (4.8 + 0.4 * k))));
            frame.extend(polyline(&scroll([x, bottom - 0.5], heading - side * 0.25, length * unit, -side * (4.8 + 0.4 * k))));
        }
    }
    Some((frame, molding, molding_rect, radius))
}

/// angel._ring_art: the frame in gold and its warm glow, over `window` at `scale`.
fn ring_art(window: RectF, cover: RectF, scale: f64) -> Option<Vec<Pixmap>> {
    let (frame, molding, _, _) = ring_lines(cover)?;
    let unit = f64::from(cover.h) / 80.0;
    let (w, h) = ((f64::from(window.w) * scale).ceil().max(1.0) as usize, (f64::from(window.h) * scale).ceil().max(1.0) as usize);
    let origin = (f64::from(window.x), f64::from(window.y));
    let lines: Vec<(&Path, Option<f64>)> = frame.iter().map(|p| (p, Some(1.5 * unit))).collect();
    let thin = mask(w, h, scale, origin, &lines);
    let thick = mask(w, h, scale, origin, &[(&molding, Some(3.2 * unit))]);
    let cover_px = thin.zip(&thick, f32::max);
    let px = unit * scale;
    let gold = gild_shaded(&cover_px, px, 0.5);
    let (near, far) = (blur(&cover_px, 2.0 * px), blur(&cover_px, 5.0 * px));
    let honey = rgb(HONEY);
    let halo = glow(w, h, |i| {
        let light = near.v[i] * 0.7 + far.v[i] * 0.6;
        honey.map(|c| c * light)
    });
    Some(vec![pixmap(gold)?, pixmap(halo)?])
}

/// angel._rosette: a gold rosette `side` pixels across (a rim of twelve foils, eight carved petals with a vein each, a
/// cabochon of honey glass in the middle), and its warm halo twice as wide.
fn rosette(side: usize) -> Option<Vec<Pixmap>> {
    let sf = side as f32;
    let px = sf / 2.0;
    let at = |i: usize| (((i % side) as f32 + 0.5) / sf * 2.0 - 1.0, ((i / side) as f32 + 0.5) / sf * 2.0 - 1.0);
    let n = side * side;
    let (mut cover, mut lift) = (vec![0f32; n], Grid::new(side, side));
    for (i, cover_at) in cover.iter_mut().enumerate() {
        let (x, y) = at(i);
        let (rho, theta) = (x.hypot(y), y.atan2(x));
        let rim_r = 0.9 + 0.1 * (6.0 * theta).cos().abs().sqrt();
        let cv = 1.0 - smooth(rim_r - 1.2 / px, rim_r, rho);
        let plate = 0.25 * cv;
        let ring_h = 0.35 * (-((rho - (rim_r - 0.08)) / 0.06).powi(2)).exp() * cv;
        let eighth = std::f32::consts::PI / 8.0;
        let phi = (theta + eighth).rem_euclid(std::f32::consts::PI / 4.0) - eighth;
        let reach = ((rho - 0.26) / 0.48).clamp(0.0, 1.0);
        let breadth = (std::f32::consts::PI * reach.powf(0.8)).sin() * eighth * 0.95;
        let inside = if rho > 0.26 && rho < 0.74 { 1.0 } else { 0.0 };
        let petal = (1.0 - (phi.abs() / breadth.max(1e-3)).powi(2)).clamp(0.0, 1.0) * inside;
        let vein = (-(phi * rho / 0.018).powi(2)).exp() * petal;
        *cover_at = cv;
        lift.v[i] = plate + ring_h + 0.32 * petal.sqrt() + 0.06 * vein;
    }
    let height = blur(&lift, f64::from(sf / 90.0).max(0.6));
    let gold = metal(&height, sf * 0.35, 1.0);
    let (amber, window, warm, rim) = (rgb("#f0a63a"), rgb("#fff1c2"), rgb("#ffd56e"), ramp(0.8));
    let color = |i: usize| -> [f32; 3] {
        let (x, y) = at(i);
        let rho = x.hypot(y);
        let base = if rho < 0.27 {
            let dome = (1.0 - (rho / 0.27).powi(2)).clamp(0.0, 1.0).sqrt();
            let shine = (-((x + 0.09).powi(2) + (y + 0.1).powi(2)) / 0.006).exp() * 1.2;
            let glow = (-((x - 0.06).powi(2) + (y - 0.08).powi(2)) / 0.02).exp() * 0.5;
            std::array::from_fn(|c| amber[c] * (0.55 + 0.45 * dome) + window[c] * shine + warm[c] * glow)
        } else {
            gold[i]
        };
        let bezel = (-((rho - 0.27) / 0.025).powi(2)).exp();
        std::array::from_fn(|c| base[c] * (1.0 - 0.55 * bezel) + rim[c] * (bezel * 0.55))
    };
    let art = picture(side, side, color, |i| cover[i]);
    let big = side * 2;
    let honey = rgb(HONEY);
    let halo = glow(big, big, |i| {
        let (x, y) = (((i % big) as f32 + 0.5) / big as f32 * 2.0 - 1.0, ((i / big) as f32 + 0.5) / big as f32 * 2.0 - 1.0);
        let d = x.hypot(y) * 2.0;
        let light = (-((d - 0.7).max(0.0) / 0.3).powi(2)).exp() * 0.75 * smooth(0.4, 0.9, d);
        honey.map(|c| c * light)
    });
    Some(vec![pixmap(art)?, pixmap(halo)?])
}

/// angel._lancet: the card's outline, straight sides and a flat foot under an ogee arch.
fn lancet(rect: RectF) -> Option<Path> {
    let (left, right) = (f64::from(rect.x) + 1.5, f64::from(rect.right()) - 1.5);
    let mid = (left + right) / 2.0;
    let apex = f64::from(rect.y) + 9.0;
    let spring = f64::from(rect.y) + CARD_TOP + 2.0;
    let (half, rise) = ((right - left) / 2.0, spring - apex);
    let foot = f64::from(rect.bottom()) - 1.5;
    let f = |v: f64| v as f32;
    let mut pb = PathBuilder::new();
    pb.move_to(f(left), f(foot));
    pb.line_to(f(left), f(spring));
    pb.cubic_to(f(left), f(spring - rise * 0.55), f(mid - half * 0.1), f(apex + rise * 0.62), f(mid), f(apex));
    pb.cubic_to(f(mid + half * 0.1), f(apex + rise * 0.62), f(right), f(spring - rise * 0.55), f(right), f(spring));
    pb.line_to(f(right), f(foot));
    pb.close();
    pb.finish()
}

/// angel._star_height: a four-point star `r` pixels long at (cx, cy), as a height, 1 at its middle.
fn star_height(w: usize, h: usize, cx: f32, cy: f32, r: f32) -> Grid {
    Grid::from_fn(w, h, |x, y| {
        let (dx, dy) = (((x as f32 + 0.5) - cx).abs() / r, ((y as f32 + 0.5) - cy).abs() / r);
        (1.0 - (dx.sqrt() + dy.sqrt())).clamp(0.0, 1.0)
    })
}

/// angel._card_art: golden glass, mottled, brightest at the top, faintly leaded in tall diamonds, in a gold frame
/// with a fine line inside it, a quatrefoil in the arch's head, a star on its tip and a sill at its foot; and the
/// gold alone, for the glint that crosses it.
fn card_art(rect: RectF, scale: f64) -> Option<Vec<Pixmap>> {
    let (w, h) = ((f64::from(rect.w) * scale).ceil().max(1.0) as usize, (f64::from(rect.h) * scale).ceil().max(1.0) as usize);
    let outline = lancet(rect)?;
    let bound = outline.bounds();
    let (bx, by) = (f64::from(bound.x() + bound.width() / 2.0), f64::from(bound.y() + bound.height() / 2.0));
    let inset = 4.0;
    let (sx, sy) = ((f64::from(bound.width()) - 2.0 * inset) / f64::from(bound.width()), (f64::from(bound.height()) - 2.0 * inset) / f64::from(bound.height()));
    let shrink = Transform::from_translate(bx as f32, (by + 1.0) as f32).pre_scale(sx as f32, sy as f32).pre_translate(-bx as f32, -by as f32);
    let inner = outline.clone().transform(shrink)?;
    let head = f64::from(rect.y) + CARD_TOP - 5.5;
    let mid = f64::from(rect.x + rect.w / 2.0);
    let mut trim = vec![polyline(&circle(mid, head, 6.6, 32))?, polyline(&foil(mid, head, 5.4, 4, PI / 4.0))?];
    let sill = f64::from(rect.bottom()) - 4.5;
    trim.push(polyline(&[[f64::from(rect.x) + 4.0, sill], [f64::from(rect.right()) - 4.0, sill]])?);
    let origin = (f64::from(rect.x), f64::from(rect.y));
    let mut strokes = vec![(&outline, Some(2.6)), (&inner, Some(1.0))];
    strokes.extend(trim.iter().map(|p| (p, Some(1.1))));
    let tip = star_height(w, h, ((mid - origin.0) * scale) as f32, (6.5 * scale) as f32, (6.5 * scale) as f32);
    let lines = mask(w, h, scale, origin, &strokes).zip(&tip, |l, t| l.max((t * 4.0).clamp(0.0, 1.0)));
    let pane = mask(w, h, scale, origin, &[(&outline, None)]);
    let mottle = noise(w, h, (18.0 * scale).max(4.0), 3, 21);
    let (pale, low) = (rgb("#fff4d2"), rgb(CARD_LOW));
    let soft = blur(&lines, (0.7 * scale).max(0.6));
    let height = soft.zip(&tip, |s, t| s + t * 0.6);
    let gold = metal(&height, (2.4 * scale) as f32, 1.0);
    let shadow = shift(&blur(&lines, scale.max(0.6)), pyround(scale).max(1), 0).zip(&lines, |s, l| s * 0.35 * (1.0 - l));
    let (dark, rect_h, top) = (rgb("#6b4410"), f64::from(rect.h), CARD_TOP as f32);
    let cell = 12.0f32;
    let color = |i: usize| -> [f32; 3] {
        let (xs, ys) = (((i % w) as f32 + 0.5) / scale as f32, ((i / w) as f32 + 0.5) / scale as f32);
        let down = smooth(0.0, 1.0, ys / rect_h as f32);
        let (a, b) = ((xs + ys * 0.62) / cell, (xs - ys * 0.62) / cell);
        let lead = |v: f32| (-((v - v.round_ties_even()).abs() * cell / 0.5).powi(2)).exp();
        let lattice = lead(a).max(lead(b)) * smooth(top + 1.0, top + 4.0, ys);
        let shade = 0.93 + 0.12 * mottle.v[i] - 0.16 * lattice;
        let (l, u) = (lines.v[i], shadow.v[i]);
        std::array::from_fn(|c| {
            let glass = (pale[c] + (low[c] - pale[c]) * down) * shade;
            let lit = glass * (1.0 - l) + gold[i][c] * l;
            lit * (1.0 - u) + dark[c] * u
        })
    };
    let art = picture(w, h, color, |i| (pane.v[i] * 0.97).max(lines.v[i]));
    let bare = picture(w, h, |i| gold[i], |i| lines.v[i]);
    Some(vec![pixmap(art)?, pixmap(bare)?])
}

/// The gold alone with a soft band of it lit, the band's middle at `k` (0..1) across: the glint over the card.
fn glint(gold: &Pixmap, k: f64) -> Option<Pixmap> {
    let mut band = gold.clone();
    let (bw, bh) = (f64::from(band.width()), f64::from(band.height()));
    let x = (-0.3 + 1.6 * ease_in_out(k)) * bw;
    let stops = [(0.0, col("#ffffff", 0.0)), (0.5, col("#ffffff", 1.0)), (1.0, col("#ffffff", 0.0))];
    let paint = Paint { shader: kit::gradient((x - bw * 0.25, 0.0), (x + bw * 0.25, bh), &stops, SpreadMode::Pad), blend_mode: BlendMode::DestinationIn, ..Paint::default() };
    band.fill_rect(Rect::from_xywh(0.0, 0.0, bw as f32, bh as f32)?, &paint, Transform::identity(), None);
    Some(band)
}

impl MarkHook for AngelMarks {
    /// A gilded frame on the button, breathing warm light, two glints running round it.
    fn ring(&self, c: &mut Canvas, cover: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let scale = kit::sharpness(c);
        let window = adjusted(cover, -9.0, -9.0, 9.0, 9.0);
        let key = format!("ring {:.1} {:.1} {scale}", cover.w, cover.h);
        let Some(art) = self.made.get(key, || ring_art(window, cover, scale)) else { return false };
        let Some((_, _, molding, radius)) = ring_lines(cover) else { return false };
        kit::lay(c, window, &art[1], (0.75 + 0.25 * (t * 2.0).sin()) as f32);
        kit::lay(c, window, &art[0], 1.0);
        let unit = f64::from(cover.h) / 80.0;
        for offset in [0.0, 0.5] {
            let (x, y) = kit::along_rounded(molding, radius, (t * 0.16 + offset).rem_euclid(1.0));
            let shine = 0.6 + 0.4 * (t * 3.0 + offset * 9.0).sin();
            lay_light(c, x, y, 11.0 * unit, 0.75 * shine);
            kit::star(c, x, y, (5.0 + 3.0 * shine) * unit, "#fffbea", shine, 0.1);
        }
        true
    }

    /// A gold rosette in a warm halo, a glint walking round its foils and its glass boss glowing.
    fn badge(&self, c: &mut Canvas, b: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let side = ((f64::from(b.w) * kit::sharpness(c)).ceil() as usize).max(16);
        let Some(art) = self.made.get(format!("rosette {side}"), || rosette(side)) else { return false };
        let (cx, cy, r) = (f64::from(b.x + b.w / 2.0), f64::from(b.y + b.h / 2.0), f64::from(b.w) / 2.0);
        kit::lay(c, rect_f(cx - 2.0 * r, cy - 2.0 * r, 4.0 * r, 4.0 * r), &art[1], (0.7 + 0.3 * (t * 2.0 + 1.0).sin()) as f32);
        kit::lay(c, b, &art[0], 1.0);
        lay_light(c, cx, cy, r * 0.45, 0.25 + 0.2 * (t * 2.6).sin());
        let turn = t * 1.1 - 2.2;
        let (gx, gy) = (cx + r * 0.86 * turn.cos(), cy + r * 0.86 * turn.sin());
        let shine = 0.55 + 0.45 * (t * 2.3).sin();
        lay_light(c, gx, gy, r * 0.42, 0.7 * shine);
        kit::star(c, gx, gy, r * (0.22 + 0.12 * shine), "#fffbea", shine, 0.1);
        true
    }

    /// The lancet window: its glass with the light behind it drifting slowly, and now and then a glint crossing its
    /// gold.
    fn card(&self, c: &mut Canvas, rect: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let scale = kit::sharpness(c);
        let key = format!("card {:.1} {:.1} {scale}", rect.w, rect.h);
        let Some(art) = self.made.get(key, || card_art(rect, scale)) else { return false };
        kit::lay(c, rect, &art[0], 1.0);
        let (x, y, w, h) = (f64::from(rect.x), f64::from(rect.y), f64::from(rect.w), f64::from(rect.h));
        let drift = x + w * (0.5 + 0.4 * (t * 0.5).sin());
        if let Some(outline) = lancet(rect) {
            kit::fill(c, &outline, kit::radial((drift, y + h * 0.35), w * 0.6, &[(0.0, col("#fffbe8", 0.32)), (1.0, col("#fffbe8", 0.0))]));
        }
        let k = t.rem_euclid(3.6) / 1.2;
        if k < 1.0 {
            if let Some(band) = glint(&art[1], k) {
                kit::lay_as(c, rect, &band, 0.7, BlendMode::Plus);
            }
        }
        true
    }

    fn draws_card(&self) -> bool {
        true
    }

    /// A gold four-point star, cut and raised, with a fine dark edge so it stands out on the glass; `size` canvas
    /// pixels.
    fn lead(&self, size: f32, _index: usize) -> Option<Option<Pixmap>> {
        let n = (f64::from(size).round() as usize).max(8);
        let nf = n as f32;
        let height = star_height(n, n, nf / 2.0, nf / 2.0, nf * 0.42);
        let cover = height.map(|v| (v * 9.0).clamp(0.0, 1.0));
        let color = metal(&height, nf * 0.9, 1.0);
        let soft = blur(&cover, f64::from(nf / 40.0).max(0.6));
        let edge = |i: usize| (soft.v[i] * 1.6).clamp(0.0, 1.0) * (1.0 - cover.v[i]);
        let dark = rgb("#4a2c06");
        let total = |i: usize| cover.v[i] + edge(i) * 0.7;
        let art = picture(n, n, |i| std::array::from_fn(|c| (color[i][c] * cover.v[i] + dark[c] * edge(i) * 0.7) / total(i).max(1e-4)), total);
        Some(pixmap(art))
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
    fn the_overlay_gets_angels_own_marks_and_they_move() {
        let look = look();
        assert_eq!(look.key, "angel");
        let hook = look.marks.clone().expect("angel draws its marks");
        let draw = |t: f32| {
            let mut c = Canvas::new(420, 220, 1.5);
            assert!(hook.ring(&mut c, RectF::new(40.0, 40.0, 160.0, 50.0), t));
            assert!(hook.badge(&mut c, RectF::new(280.0, 30.0, 48.0, 48.0), t));
            assert!(hook.card(&mut c, RectF::new(40.0, 110.0, 200.0, 100.0), t));
            c
        };
        let (early, late) = (draw(0.3), draw(1.9));
        if let Some(dir) = std::env::var_os("BLACKLIST_SHOTS") {
            let _ = early.pixmap.save_png(std::path::Path::new(&dir).join("angel_marks.png"));
        }
        assert!(shown(&early) > 12000, "{}", shown(&early));
        assert_ne!(early.pixmap.data(), late.pixmap.data(), "the glints run");
        // The rosette: gold petals, a honey-glass boss, round.
        let art = rosette(64).unwrap();
        let px = |x: u32, y: u32| art[0].pixel(x, y).unwrap();
        let boss = px(32, 32);
        assert!(boss.alpha() == 255 && boss.red() > boss.blue() + 80, "honey boss {boss:?}");
        assert_eq!(px(0, 0).alpha(), 0, "round");
        assert_eq!((art[1].width(), art[1].height()), (128, 128), "the halo is twice as wide");
        // The card: glass under the arch, nothing above its point's corners.
        let card = card_art(RectF::new(0.0, 0.0, 200.0, 100.0), 1.0).unwrap();
        assert_eq!(card[0].pixel(3, 3).unwrap().alpha(), 0, "the arch leaves the corners clear");
        let glass = card[0].pixel(100, 70).unwrap();
        assert!(glass.alpha() > 240 && glass.red() > glass.blue(), "golden glass {glass:?}");
        let lead = hook.lead(27.0, 0).flatten().unwrap();
        assert_eq!((lead.width(), lead.height()), (27, 27));
        assert!(lead.pixel(13, 13).unwrap().alpha() == 255 && lead.pixel(0, 0).unwrap().alpha() == 0);
        assert!(hook.animated() && hook.draws_card());
        assert_eq!((hook.card_top(), hook.card_pad()), (Some(30), Some([15, 5, 15, 10])));
    }
}
