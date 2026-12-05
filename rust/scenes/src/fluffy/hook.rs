//! fluffy.py's own 嘉宾 marks for the overlay: a hand-drawn double line round the button, boiling, in a mint glow,
//! with a kitten's paw prints trotting round it; a fluffy white paw that boops; a dotted notebook page with binder
//! holes, a sprout swaying over it and a ❖ on its corner; a puffy ❖ before each name.

use std::f64::consts::PI;
use std::sync::{Arc, OnceLock};

use overlay::canvas::Canvas;
use overlay::paint::RectF;
use overlay::{Look, MarkHook};
use tiny_skia::{FillRule, FilterQuality, IntSize, LineCap, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Shader, Transform};

use super::bake::{sticker, Ink, Look as Sheen, Part, Pic, Shapes};
use super::lines::{along, even, fillet, normals, ribbon, stroke};
use super::pixels::Shape;
use super::trace::{bounds, ellipse, mapped, rounded, Grid};
use super::{rgb, star_sticker, BAND, BEAD, INK, MINT, PAPER, PINK, PRINT, TEAL};
use crate::draw::Pt;
use crate::equation::light::{blur, glow};
use crate::marks_kit::{self as kit, adjusted, col, Made};
use crate::pyrand::PyRandom;

const LEAF: &str = "#9ccf6e";
const VEIN: &str = "#4f8f3c";
const MARKS_ANIMATED: bool = true;
/// Room over the card for the sprout peeking over its top.
const CARD_TOP: f64 = 15.0;
/// The binder holes down the card's right take room there.
const CARD_PAD: [i32; 4] = [12, 8, 22, 8];
/// The ring's lines are redrawn this many times a second, a little differently each time, as a drawn line boils.
const BOIL: f64 = 6.0;

/// A picture and its size in points.
struct Still {
    pm: Pixmap,
    w: f64,
    h: f64,
}

/// The ring's two lines for one boil: the boiling outer one and the light inner one.
struct Lines {
    main: Option<Path>,
    thin: Option<Path>,
}

struct Route {
    points: Vec<Pt>,
    at: Vec<f64>,
    normals: Vec<Pt>,
}

#[derive(Default)]
pub struct FluffyMarks {
    stills: Made<Still>,
    lines: Made<Lines>,
    routes: Made<Route>,
    sprouts: Made<(Still, Pt)>,
    badges: Made<[Still; 2]>,
}

/// The overlay's look for 软萌: fluffy.LOOK, its marks drawn by `FluffyMarks`.
pub fn look() -> Look {
    Look {
        key: "fluffy",
        glow: (108, 205, 196),
        rim: "#6fcfc6",
        band: ("#6fcfc6", "#c4ece6"),
        card: (PAPER, PAPER),
        edge: "#6fc4bd",
        ink: INK,
        flowers: [("#f2fbf9", MINT, TEAL), ("#f3fbff", "#bfe3f6", "#7cc0e4")],
        disc: (PAPER, "#d6f1ec"),
        heart: (MINT, TEAL),
        deep: "#4fb0aa",
        deep_glow: (100, 200, 192),
        marks: Some(Arc::new(FluffyMarks::default())),
    }
}

fn shapes() -> &'static Shapes {
    static SHAPES: OnceLock<Shapes> = OnceLock::new();
    SHAPES.get_or_init(Shapes::load)
}

fn still(pic: Pic) -> Option<Still> {
    let px = pic.canvas.px.iter().flatten().copied().collect();
    let pm = Pixmap::from_vec(px, IntSize::from_wh(pic.canvas.w as u32, pic.canvas.h as u32)?)?;
    Some(Still { pm, w: pic.rect[2], h: pic.rect[3] })
}

fn sheen(soft: f64, gloss: f64, grain: f64, seed: u32, shadow: f64) -> Sheen {
    Sheen { soft, gloss, grain, seed, shadow, fur: false, middle: None, blush: None, cut: None }
}

fn part(shape: Shape, color: &str, lift: f64) -> Part {
    Part { shape, color: rgb(color), lift }
}

fn ink(shape: Shape, width: f64, color: &str) -> Ink {
    Ink { shape, width, color: rgb(color) }
}

/// A shape as a path, filled by winding (QPainterPath's WindingFill).
fn path(shape: &Shape) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for (_, poly) in shape {
        let Some(first) = poly.first() else { continue };
        pb.move_to(first[0] as f32, first[1] as f32);
        for p in &poly[1..] {
            pb.line_to(p[0] as f32, p[1] as f32);
        }
        pb.close();
    }
    pb.finish()
}

fn fill(c: &mut Canvas, p: &Path, color: &str, alpha: f64) {
    let paint = Paint { shader: Shader::SolidColor(col(color, alpha)), anti_alias: true, ..Paint::default() };
    let at = c.transform();
    c.pixmap.fill_path(p, &paint, FillRule::Winding, at, c.clip.as_ref());
}

/// _place: a picture put with its pivot (its middle unless given, points from its top left) at `at`, turned
/// `angle` degrees about it and sized by `size`.
fn place(c: &mut Canvas, s: &Still, at: Pt, angle: f64, size: f64, pivot: Option<Pt>, opacity: f64) {
    if size <= 0.01 || opacity <= 0.0 {
        return;
    }
    let pivot = pivot.unwrap_or([s.w / 2.0, s.h / 2.0]);
    let m = Transform::from_scale((s.w / f64::from(s.pm.width())) as f32, (s.h / f64::from(s.pm.height())) as f32)
        .post_translate(-pivot[0] as f32, -pivot[1] as f32)
        .post_scale(size as f32, size as f32)
        .post_rotate(angle as f32)
        .post_translate(at[0] as f32, at[1] as f32)
        .post_concat(c.transform());
    let paint = PixmapPaint { opacity: opacity.clamp(0.0, 1.0) as f32, quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    c.pixmap.draw_pixmap(0, 0, s.pm.as_ref(), &paint, m, c.clip.as_ref());
}

/// _round_route: points round a rounded rectangle, clockwise from the middle of its top, `step` apart.
fn round_route(r: [f64; 4], radius: f64, step: f64) -> Vec<Pt> {
    let (left, top, right, bottom, middle) = (r[0], r[1], r[0] + r[2], r[1] + r[3], r[0] + r[2] / 2.0);
    let corners = [[middle, top, 0.0], [right, top, radius], [right, bottom, radius], [left, bottom, radius], [left, top, radius], [middle, top, 0.0]];
    let mut line = fillet(&corners);
    line.pop();
    even(&line, step, true)
}

fn grown(cover: RectF, d: f64) -> [f64; 4] {
    [f64::from(cover.x) - d, f64::from(cover.y) - d, f64::from(cover.w) + 2.0 * d, f64::from(cover.h) + 2.0 * d]
}

/// _ring_lines: the ring's two lines as a hand draws them, the outer one going round a little more than once so its
/// ends overlap, spiralling out as it goes, the inner one closed but lifted once.
fn ring_lines(cover: RectF, seed: u32) -> Lines {
    let mut rnd = PyRandom::new(seed);
    let radius = f64::from(cover.h) * 0.3;
    let outer = round_route(grown(cover, 2.5), radius + 2.5, 1.2);
    let n = outer.len();
    let start = rnd.below(n);
    let mut points: Vec<Pt> = (start..start + (n as f64 * 1.07) as usize).map(|i| outer[i % n]).collect();
    let s = along(&points);
    let last = s[s.len() - 1];
    let side = normals(&points, false);
    for ((p, nm), d) in points.iter_mut().zip(&side).zip(&s) {
        let k = d / last * 2.2;
        *p = [p[0] - nm[0] * k, p[1] - nm[1] * k];
    }
    let s = along(&points);
    let main = stroke(&points, &s, 2.6, &mut rnd, 0.7, 10.0, 16.0);
    let inner = round_route(grown(cover, -0.5), radius, 1.2);
    let lift = rnd.below(inner.len());
    let keep = (inner.len() as f64 * 0.95) as usize;
    let inner: Vec<Pt> = (0..keep).map(|i| inner[(i + lift) % inner.len()]).collect();
    let thin = stroke(&inner, &along(&inner), 1.3, &mut rnd, 0.45, 6.0, 6.0);
    Lines { main: path(&ribbon(&main.points, &main.widths)), thin: path(&ribbon(&thin.points, &thin.widths)) }
}

/// _ring_glow: a soft mint glow round the ring, per pixel.
fn ring_glow(cover: RectF, scale: f64) -> Option<Still> {
    let area = adjusted(cover, -9.0, -9.0, 9.0, 9.0);
    let (w, h) = ((f64::from(area.w) * scale).ceil().max(1.0) as usize, (f64::from(area.h) * scale).ceil().max(1.0) as usize);
    let s = scale as f32;
    let mut line = kit::Ink::new(w, h, Transform::from_row(s, 0.0, 0.0, s, -area.x * s, -area.y * s))?;
    let r = f64::from(cover.h) * 0.33;
    line.stroke(&kit::rounded(adjusted(cover, -2.5, -2.5, 2.5, 2.5), r)?, &kit::pen(3.5, LineCap::Square, tiny_skia::LineJoin::Bevel), 1.0);
    let line = line.coverage();
    let (a, b) = (blur(&line, w, h, 2.2 * scale), blur(&line, w, h, 5.5 * scale));
    let mint = rgb("#5fd6c8");
    let light: Vec<[f32; 3]> = a.iter().zip(&b).map(|(a, b)| mint.map(|c| (a * 0.9 + b * 0.7) * c)).collect();
    let g = glow(&light, w, h);
    Some(Still { pm: Pixmap::from_vec(g.rgba, IntSize::from_wh(g.w as u32, g.h as u32)?)?, w: f64::from(area.w), h: f64::from(area.h) })
}

/// _paw_route: where the paw prints go round the ring.
fn paw_route(cover: RectF) -> Route {
    let points = round_route(grown(cover, 2.5), f64::from(cover.h) * 0.3 + 2.5, 0.5);
    Route { at: along(&points), normals: normals(&points, true), points }
}

/// _paw_shapes: a cat's paw, `s` tall, toes up: its palm pad (one shape) and its four toe beans.
fn paw_shapes(s: f64) -> (Shape, Shape) {
    let mut palm = ellipse([0.0, 0.17 * s], 0.25 * s, 0.17 * s, 0.0, 72);
    for (x, y, r) in [(-0.13, 0.27, 0.11), (0.0, 0.29, 0.11), (0.13, 0.27, 0.11)] {
        palm.extend(ellipse([x * s, y * s], r * s, r * s, 0.0, 48));
    }
    let grid = Grid::over(bounds(&palm), 240.0);
    let palm = grid.trace(&grid.union(&[&palm]));
    let mut toes = Shape::new();
    for (x, y, angle) in [(-0.33, -0.08, -25.0), (-0.12, -0.27, -8.0), (0.12, -0.27, 8.0), (0.33, -0.08, 25.0)] {
        toes.extend(ellipse([x * s, y * s], 0.095 * s, 0.125 * s, angle, 48));
    }
    (palm, toes)
}

/// _tiny_paw: a tiny paw print in the scene's pale pink, toes up.
fn tiny_paw(s: f64, scale: f64) -> Option<Still> {
    let (palm, toes) = paw_shapes(s);
    let rect = [-s * 0.6, -s * 0.6, s * 1.2, s * 1.2];
    still(sticker(rect, scale, &[part(palm, PRINT, 0.0), part(toes, PRINT, 0.0)], &sheen(0.6, 0.2, 0.0, 2, 0.0), &[], &[]))
}

/// _fluffy_paw: a fluffy white cat's paw, `s` across, toes up: its furry outline, its palm pad and its beans.
fn fluffy_paw(s: f64) -> (Shape, Shape, Shape) {
    let mut body = ellipse([0.0, s * 0.1], s * 0.33, s * 0.31, 0.0, 96);
    for (x, y) in [(-0.29, -0.1), (-0.11, -0.27), (0.11, -0.27), (0.29, -0.1)] {
        body.extend(ellipse([x * s, y * s], s * 0.155, s * 0.155, 0.0, 64));
    }
    let grid = Grid::over([-s * 0.55, -s * 0.55, s * 1.1, s * 1.1], 320.0);
    let body = grid.trace(&grid.union(&[&body]));
    // Tufts of fur all round its edge.
    let mut fur = body.clone();
    if let Some((_, edge)) = body.first() {
        for (index, p) in even(edge, s * 0.05, true).into_iter().enumerate() {
            let r = s * (0.035 + if index % 3 == 0 { 0.012 } else { 0.0 });
            fur.extend(ellipse(p, r, r, 0.0, 24));
        }
    }
    let fur = grid.trace(&grid.union(&[&fur]));
    let (palm, toes) = paw_shapes(s * 0.82);
    (fur, mapped(&palm, |p| [p[0], p[1] + s * 0.05]), mapped(&toes, |p| [p[0], p[1] + s * 0.02]))
}

/// _badge_parts: the paw as a sticker, and a soft mint glow round it.
fn badge_parts(b: RectF, scale: f64) -> Option<[Still; 2]> {
    let (bw, bh) = (f64::from(b.w), f64::from(b.h));
    let s = bw * 0.82;
    let (fur, palm, toes) = fluffy_paw(s);
    let square = [-bw / 2.0 - 4.0, -bh / 2.0 - 4.0, bw + 8.0, bh + 8.0];
    let parts = [part(fur.clone(), "#ffffff", 0.0), part(palm, PINK, 0.9), part(toes, PINK, 0.9)];
    let outline = [ink(fur.clone(), (s * 0.022).max(0.8), INK)];
    let paw = still(sticker(square, scale, &parts, &sheen(s * 0.08, 0.5, 0.07, 4, (s * 0.03).max(0.8)), &outline, &[]))?;
    let area = adjusted(b, -9.0, -9.0, 9.0, 9.0);
    let (w, h) = ((f64::from(area.w) * scale).ceil().max(1.0) as usize, (f64::from(area.h) * scale).ceil().max(1.0) as usize);
    let (ox, oy) = (f64::from(b.x + b.w / 2.0 - area.x), f64::from(b.y + b.h / 2.0 - area.y));
    let shape = super::pixels::coverage(w, h, &fur, &|p| [(p[0] + ox) * scale, (p[1] + oy) * scale]).v;
    let (near, far) = (blur(&shape, w, h, 3.0 * scale), blur(&shape, w, h, 7.0 * scale));
    let mint = rgb("#7fe0d4");
    let light: Vec<[f32; 3]> = near.iter().zip(&far).map(|(a, b)| mint.map(|c| (a * 0.55 + b * 0.5) * c)).collect();
    let g = glow(&light, w, h);
    let halo = Still { pm: Pixmap::from_vec(g.rgba, IntSize::from_wh(g.w as u32, g.h as u32)?)?, w: f64::from(area.w), h: f64::from(area.h) };
    Some([paw, halo])
}

/// _page: the card, a white notebook page dotted like a bullet journal in a pale teal frame, its edges inked by
/// hand, with binder holes down its right; drawn with its top left at 0, 0.
fn page(w: f64, h: f64, scale: f64) -> Option<Still> {
    let body = [0.5, CARD_TOP + 0.5, w - 1.0, h - CARD_TOP - 1.0];
    let frame = rounded(body, 8.0, false);
    let inner = [body[0] + 4.0, body[1] + 4.0, body[2] - 8.0, body[3] - 8.0];
    let sheet = rounded(inner, 5.0, false);
    let count = (((body[3] - 10.0) / 11.0) as usize).max(2);
    let hole_y = |k: usize| body[1] + 7.0 + (body[3] - 14.0) * (k as f64 + 0.5) / count as f64;
    let right = body[0] + body[2];
    let mut holes = Shape::new();
    for k in 0..count {
        holes.extend(ellipse([right - 5.5, hole_y(k)], 2.7, 2.7, 0.0, 32));
    }
    // The dots, kept to the page and out of the holes, then each hole's far side in shade, as a punched hole is.
    let mut dots = Shape::new();
    let inside = |x: f64, y: f64| {
        let r = 5.0;
        let (cx, cy) = (x.clamp(inner[0] + r, inner[0] + inner[2] - r), y.clamp(inner[1] + r, inner[1] + inner[3] - r));
        (x - cx).hypot(y - cy) <= r - 0.55
    };
    let mut y = inner[1] + 4.0;
    while y < inner[1] + inner[3] {
        let mut x = inner[0] + 4.0;
        while x < inner[0] + inner[2] {
            let clear = (0..count).all(|k| (x - (right - 5.5)).hypot(y - hole_y(k)) > 2.7 + 0.55);
            if inside(x, y) && clear {
                dots.extend(ellipse([x, y], 0.55, 0.55, 0.0, 10));
            }
            x += 7.0;
        }
        y += 7.0;
    }
    let mut shades = Shape::new();
    for k in 0..count {
        shades.extend(ellipse([right - 5.0, hole_y(k) + 0.6], 1.7, 1.7, 0.0, 24));
    }
    let edge = |d: f64, r: f64, reverse: bool| rounded([inner[0] - d, inner[1] - d, inner[2] + 2.0 * d, inner[3] + 2.0 * d], r + d, reverse);
    let mut line = edge(0.35, 5.0, false);
    line.extend(edge(-0.35, 5.0, true));
    let parts = [part(frame.clone(), BAND, 0.0), part(sheet, PAPER, 0.25), part(holes.clone(), "#ffffff", 0.6)];
    let outline = [ink(frame, 1.1, INK), ink(holes, 0.6, INK)];
    let teal = rgb(TEAL);
    let after = [
        Ink { shape: dots, width: 0.32, color: teal },
        Ink { shape: shades, width: 0.35, color: teal },
        Ink { shape: line, width: 0.3, color: rgb(INK) },
    ];
    still(sticker([0.0, 0.0, w, h], scale, &parts, &sheen(2.0, 0.1, 0.035, 8, 0.0), &outline, &after))
}

/// A line `width` wide with round ends through points, as a shape (QPainterPathStroker with RoundCap).
fn stroked(points: &[Pt], width: f64) -> Shape {
    let mut out = ribbon(points, &vec![width; points.len()]);
    for p in [points[0], points[points.len() - 1]] {
        out.extend(ellipse(p, width / 2.0, width / 2.0, 0.0, 16));
    }
    out
}

/// A point on the circle round `centre` at `angle` degrees, counterclockwise from the right as Qt's arcs go.
fn on_arc(centre: Pt, r: f64, angle: f64) -> Pt {
    let a = angle.to_radians();
    [centre[0] + r * a.cos(), centre[1] - r * a.sin()]
}

/// _sprout: her crescent-leaf sprout as a sticker, and where its stem's foot is in it (points from its top left).
fn sprout(size: f64, scale: f64, seed: u32) -> Option<(Still, Pt)> {
    let stem_top = [size * 0.05, -size * 0.55];
    let points = even(&[[0.0, 0.0], [size * 0.07, -size * 0.25], stem_top], (size * 0.02).max(0.3), false);
    let n = points.len();
    let wide: Vec<f64> = (0..n).map(|i| size * 0.09 + (size * 0.06 - size * 0.09) * i as f64 / (n - 1).max(1) as f64).collect();
    let mut stem = ribbon(&points, &wide);
    stem.extend(ellipse(stem_top, size * 0.03, size * 0.03, 0.0, 24));
    // The leaf meets the stem at its thick middle.
    let place = |p: Pt| [p[0] + stem_top[0] + size * 0.2, p[1] + stem_top[1] - size * 0.43];
    let disc = mapped(&ellipse([0.0, 0.0], size / 2.0, size / 2.0, 0.0, 96), place);
    let bite = mapped(&ellipse([size * 0.24, -size * 0.24], size * 0.42, size * 0.42, 0.0, 96), place);
    let middle = [size * 0.12, -size * 0.12];
    let arc: Vec<Pt> = (0..=60).map(|i| on_arc(middle, size * 0.46, 136.0 + 178.0 * f64::from(i) / 60.0)).collect();
    let mut veins = stroked(&arc, (size * 0.028).max(0.3));
    for angle in [185.0, 225.0, 265.0] {
        let start = on_arc(middle, size * 0.46, angle);
        let end = [start[0] + (start[0] - middle[0]) * 0.17, start[1] + (start[1] - middle[1]) * 0.17];
        veins.extend(stroked(&[start, end], (size * 0.018).max(0.25)));
    }
    let veins = mapped(&veins, place);
    let bead = ellipse(place([-size * 0.1, -size * 0.52]), size * 0.09, size * 0.09, 0.0, 40);
    let grid = Grid::over(bounds(&[stem.clone(), disc.clone(), bead.clone()].concat()), 360.0);
    let (moon, cut) = (grid.fill(&disc), grid.fill(&bite));
    let leaf_cover: Vec<f32> = moon.iter().zip(&cut).map(|(a, b)| a * (1.0 - b)).collect();
    let stem_cover = grid.union(&[&stem]);
    let vein_cover: Vec<f32> = grid.union(&[&veins]).iter().zip(&leaf_cover).map(|(a, b)| a * b).collect();
    let both: Vec<f32> = stem_cover.iter().zip(&leaf_cover).map(|(a, b)| a.max(*b)).collect();
    let (stem, leaf, veins) = (grid.trace(&stem_cover), grid.trace(&leaf_cover), grid.trace(&vein_cover));
    let whole = grid.trace(&both);
    let b = bounds(&[stem.clone(), leaf.clone(), bead.clone()].concat());
    let rect = [b[0] - size * 0.08, b[1] - size * 0.08, b[2] + size * 0.16, b[3] + size * 0.18];
    let parts = [part(stem, "#7fbf5a", 0.0), part(leaf, LEAF, 0.0), part(veins, VEIN, -0.3), part(bead.clone(), BEAD, 1.2)];
    let outline = [ink(whole, (size * 0.022).max(0.7), INK), ink(bead, (size * 0.016).max(0.6), INK)];
    let look = sheen((size * 0.07).max(1.0), 0.45, 0.05, 11 + seed, (size * 0.025).max(0.6));
    Some((still(sticker(rect, scale, &parts, &look, &outline, &[]))?, [-rect[0], -rect[1]]))
}

impl MarkHook for FluffyMarks {
    /// A hand-drawn double line round the button, boiling, a mint glow under it, and tiny paw prints trotting round.
    fn ring(&self, c: &mut Canvas, cover: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let scale = kit::sharpness(c);
        let where_ = format!("{:.1} {:.1} {:.1} {:.1}", cover.x, cover.y, cover.w, cover.h);
        let Some(light) = self.stills.get(format!("ring-glow {where_} {scale}"), || ring_glow(cover, scale)) else { return false };
        let area = adjusted(cover, -9.0, -9.0, 9.0, 9.0);
        kit::lay(c, area, &light.pm, (0.75 + 0.25 * (t * 2.2).sin()) as f32);
        let boil = (t * BOIL) as u32 % 3;
        let Some(lines) = self.lines.get(format!("ring {where_} {boil}"), || Some(ring_lines(cover, boil))) else { return false };
        if let Some(main) = &lines.main {
            fill(c, main, "#6fd3c9", 1.0);
        }
        if let Some(thin) = &lines.thin {
            fill(c, thin, "#f0fcf9", 0.92);
        }
        let Some(route) = self.routes.get(format!("ring-route {where_}"), || Some(paw_route(cover))) else { return true };
        let paw_scale = scale.max(2.0);
        let Some(paw) = self.stills.get(format!("ring-paw {paw_scale}"), || tiny_paw(14.0, paw_scale)) else { return true };
        // A kitten trotting round: a print every step, left and right foot in turn, the old ones fading.
        let (step, speed) = (16.0, 40.0);
        let walked = t * speed;
        let total = route.at[route.at.len() - 1];
        for k in 0..5 {
            let index = (walked / step).floor() as i64 - k;
            if index < 0 {
                continue;
            }
            let n = route.at.partition_point(|&a| a < (index as f64 * step).rem_euclid(total)).min(route.points.len() - 1);
            let (p, nm) = (route.points[n], route.normals[n]);
            let side = if index % 2 == 1 { 1.8 } else { -1.8 };
            let age = (walked - index as f64 * step) / speed;
            let opacity = (1.2 - age * 0.55).clamp(0.0, 1.0) * (age * 8.0).min(1.0);
            place(c, &paw, [p[0] + nm[0] * side, p[1] + nm[1] * side], nm[1].atan2(nm[0]).to_degrees(), 1.0, None, opacity);
        }
        true
    }

    /// A fluffy white cat paw with pink pads in a mint glow; now and then it boops, squashing down and springing
    /// back, and a ❖ twinkles by it.
    fn badge(&self, c: &mut Canvas, b: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let scale = kit::sharpness(c);
        let Some(made) = self.badges.get(format!("badge {:.1} {scale}", b.w), || badge_parts(b, scale)) else { return false };
        let [paw, halo] = &*made;
        kit::lay(c, adjusted(b, -9.0, -9.0, 9.0, 9.0), &halo.pm, (0.7 + 0.3 * (t * 2.0).sin()) as f32);
        // A boop every 2.6 seconds: down and up, then a little bounce that dies away.
        let since = t.rem_euclid(2.6);
        let press = if since < 0.3 { (PI * since / 0.3).sin() } else { -0.3 * (2.0 * PI * (since - 0.3) / 0.35).sin() * (-(since - 0.3) * 6.0).exp() };
        let (w, h) = (paw.w, paw.h);
        let foot = [f64::from(b.x + b.w / 2.0), f64::from(b.y + b.h / 2.0) + h * 0.42];
        let m = Transform::from_scale((w / f64::from(paw.pm.width())) as f32, (h / f64::from(paw.pm.height())) as f32)
            .post_translate((-w / 2.0) as f32, (-h * 0.92) as f32)
            .post_scale((1.0 + 0.06 * press) as f32, (1.0 - 0.1 * press) as f32)
            .post_translate(foot[0] as f32, foot[1] as f32)
            .post_concat(c.transform());
        let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
        c.pixmap.draw_pixmap(0, 0, paw.pm.as_ref(), &paint, m, c.clip.as_ref());
        let twinkle = 0.5 + 0.5 * (t * 3.1).sin();
        let r = f64::from(b.w) * 0.13;
        if let Some(star) = self.stills.get(format!("badge-star {r:.2} {scale}"), || still(star_sticker(shapes(), r, MINT, scale))) {
            place(c, &star, [f64::from(b.right()) - r * 0.2, f64::from(b.y) + r * 0.4], 10.0 * (t * 1.3).sin(), 0.8 + 0.25 * twinkle, None, 1.0);
        }
        kit::star(c, f64::from(b.x) + r * 0.5, f64::from(b.y) + r * 1.1, r * 0.55 * (1.0 - twinkle) + 0.5, "#ffffff", 0.9 * (1.0 - twinkle), 0.13);
        true
    }

    /// The notebook page, a sprout peeking over its top and swaying, and a ❖ on its top right corner.
    fn card(&self, c: &mut Canvas, rect: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let scale = kit::sharpness(c);
        let (w, h) = (f64::from(rect.w).round(), f64::from(rect.h).round());
        let Some(sheet) = self.stills.get(format!("card {w} {h} {scale}"), || page(f64::from(rect.w), f64::from(rect.h), scale)) else {
            return false;
        };
        kit::lay(c, rect, &sheet.pm, 1.0);
        let (left, top, right) = (f64::from(rect.x), f64::from(rect.y) + CARD_TOP, f64::from(rect.right()));
        let fine = scale.max(2.0);
        if let Some(grown) = self.sprouts.get(format!("card-sprout {fine}"), || sprout(11.0, fine, 3)) {
            let (s, foot) = (&grown.0, grown.1);
            place(c, s, [left + 16.0, top + 3.0], -6.0 + 7.0 * (t * 1.8).sin(), 1.0, Some(foot), 1.0);
        }
        if let Some(star) = self.stills.get(format!("card-star {fine}"), || still(star_sticker(shapes(), 6.5, BEAD, fine))) {
            place(c, &star, [right - 7.0, top + 2.0], 8.0 * (t * 1.1).sin(), 0.92 + 0.1 * (t * 2.9).sin(), None, 1.0);
        }
        true
    }

    fn draws_card(&self) -> bool {
        true
    }

    /// A puffy ❖ before each name, mint and bead blue in turn; `size` canvas pixels.
    fn lead(&self, size: f32, index: usize) -> Option<Option<Pixmap>> {
        let size = f64::from(size).round().max(1.0);
        let r = size * 0.36;
        let shape = shapes().shape("star.part0", r);
        let edge = shapes().shape("star.out0", r);
        let tint = [MINT, BEAD][index % 2];
        let pic = sticker(
            [-size / 2.0, -size / 2.0, size, size],
            1.0,
            &[part(shape, tint, 0.0)],
            &sheen(size * 0.08, 0.55, 0.0, 5, 0.0),
            &[ink(edge, (size * 0.04).max(0.6), INK)],
            &[],
        );
        Some(still(pic).map(|s| s.pm))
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
    fn the_overlay_gets_fluffys_own_marks_and_they_move() {
        let look = look();
        assert_eq!(look.key, "fluffy");
        let hook = look.marks.clone().expect("fluffy draws its marks");
        let draw = |t: f32| {
            let mut c = Canvas::new(420, 220, 1.5);
            assert!(hook.ring(&mut c, RectF::new(40.0, 40.0, 160.0, 50.0), t));
            assert!(hook.badge(&mut c, RectF::new(280.0, 30.0, 48.0, 48.0), t));
            assert!(hook.card(&mut c, RectF::new(40.0, 110.0, 200.0, 100.0), t));
            c
        };
        let (early, late) = (draw(0.3), draw(1.9));
        if let Some(dir) = std::env::var_os("BLACKLIST_SHOTS") {
            let _ = early.pixmap.save_png(std::path::Path::new(&dir).join("fluffy_marks.png"));
        }
        assert!(shown(&early) > 12000, "{}", shown(&early));
        assert_ne!(early.pixmap.data(), late.pixmap.data(), "the lines boil and the paw prints trot");
        // The page is white paper in a pale teal frame.
        let sheet = page(200.0, 100.0, 1.0).unwrap();
        let mid = sheet.pm.pixel(100, 60).unwrap();
        assert!(mid.alpha() == 255 && mid.red() > 220 && mid.green() > 220, "paper {mid:?}");
        let frame = sheet.pm.pixel(3, 60).unwrap();
        assert!(frame.alpha() > 200 && frame.green() > frame.red() + 20, "the frame is teal {frame:?}");
        // The paw is white with pink pads.
        let [paw, _] = badge_parts(RectF::new(0.0, 0.0, 48.0, 48.0), 1.0).unwrap();
        let (cx, cy) = (paw.pm.width() / 2, paw.pm.height() / 2);
        let pad = paw.pm.pixel(cx, cy + 4).unwrap();
        assert!(pad.red() > pad.green() + 30, "pink pad {pad:?}");
        let (sprouted, foot) = sprout(11.0, 2.0, 3).unwrap();
        assert!(sprouted.h > 11.0 && foot[1] > sprouted.h * 0.6, "{} {foot:?}", sprouted.h);
        let lead = hook.lead(27.0, 0).flatten().unwrap();
        assert_eq!((lead.width(), lead.height()), (27, 27));
        let mint = lead.pixel(13, 6).unwrap();
        assert!(mint.alpha() > 200 && mint.green() > mint.red(), "a mint ❖ {mint:?}");
        assert!(hook.animated() && hook.draws_card());
        assert_eq!((hook.card_top(), hook.card_pad()), (Some(15), Some([12, 8, 22, 8])));
    }
}
