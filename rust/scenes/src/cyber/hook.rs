//! cyber.py's own 嘉宾 marks for the overlay: neon brackets locking onto the button with dashes running round it, a
//! smoked-glass hexagon chip with a stuttering magenta bolt, a HUD panel with a header and blinking cursor, a lit cyan
//! chevron before each name.

use std::sync::{Arc, OnceLock};

use overlay::canvas::Canvas;
use overlay::paint::RectF;
use overlay::text::Face;
use overlay::{Look, MarkHook};
use tiny_skia::{
    BlendMode, Color, IntSize, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Shader, SpreadMode, Stroke,
    StrokeDash, Transform,
};

use super::bolt::{bolt_points, strike_light};
use super::light::{bloom, blur, glow, picture, rgb, smooth, Pic, Plane};
use super::pics::dot;
use super::{CYAN, MAGENTA, VIOLET};
use crate::draw::{ease_in_out, ease_out, mix, win};
use crate::marks_kit::{self as kit, adjusted, col, Made};
use crate::np::Pcg64;
use crate::pyrand::PyRandom;

const MARKS_ANIMATED: bool = true;
const CARD_TOP: f64 = 17.0;
const CARD_PAD: [i32; 4] = [12, 7, 14, 9];
/// The card's smoked glass at its top and bottom.
const GLASS: (&str, &str) = ("#170c3c", "#0a0720");
const BOLT: [(f64, f64); 6] = [(0.2, -1.0), (-0.5, 0.14), (-0.04, 0.14), (-0.24, 1.0), (0.52, -0.2), (0.06, -0.2)];

#[derive(Default)]
pub struct CyberMarks {
    made: Made<Vec<Pixmap>>,
    /// The card's picture and where its cursor blinks.
    cards: Made<(Pixmap, RectF)>,
}

/// The overlay's look for 赛博: cyber.LOOK, its marks drawn by `CyberMarks`.
pub fn look() -> Look {
    Look {
        key: "cyber",
        glow: (33, 246, 255),
        rim: CYAN,
        band: (MAGENTA, CYAN),
        card: ("#140a34", "#08061b"),
        edge: CYAN,
        ink: "#f6f8ff",
        flowers: [("#effeff", "#7ff9ff", "#14b8d6"), ("#fff0fb", "#ff7fe6", "#ff2bd6")],
        disc: ("#2a1462", "#0b0622"),
        heart: ("#ff7fe6", "#d4149f"),
        deep: "#d4149f",
        deep_glow: (255, 43, 214),
        marks: Some(Arc::new(CyberMarks::default())),
    }
}

fn pixmap(p: Pic) -> Option<Pixmap> {
    Pixmap::from_vec(p.px, IntSize::from_wh(p.w as u32, p.h as u32)?)
}

fn rgba(c: [f32; 3], alpha: f64) -> Color {
    Color::from_rgba(c[0], c[1], c[2], alpha.clamp(0.0, 1.0) as f32).unwrap_or(Color::TRANSPARENT)
}

fn rect_f(x: f64, y: f64, w: f64, h: f64) -> RectF {
    RectF::new(x as f32, y as f32, w as f32, h as f32)
}

/// A pen along `path` in `paint`'s colour, through the canvas's transform and clip.
fn pen_on(c: &mut Canvas, path: &Path, color: Color, pen: &Stroke, blend_mode: BlendMode) {
    let paint = Paint { shader: Shader::SolidColor(color), anti_alias: true, blend_mode, ..Paint::default() };
    let at = c.transform();
    c.pixmap.stroke_path(path, &paint, pen, at, c.clip.as_ref());
}

/// light.mask over `w` by `h` pixels at `scale` pixels to the point.
fn mask(w: usize, h: usize, scale: f64, marks: &[(&Path, Option<Stroke>)]) -> Plane {
    Plane { w, h, v: kit::coverage(w, h, Transform::from_scale(scale as f32, scale as f32), marks) }
}

/// cyber._hum: a mark's neon stuttering on, then a faint hum.
fn hum(t: f64, on: f64) -> f64 {
    let age = t - on;
    if age < 0.0 {
        return 0.0;
    }
    for (end, level) in [(0.05, 1.0), (0.1, 0.2), (0.16, 0.9), (0.2, 0.1), (0.27, 0.75)] {
        if age < end {
            return level;
        }
    }
    0.93 + 0.07 * (t * 19.0).sin() * (t * 6.1).sin()
}

/// cyber._tube: a lit neon tube along `path`, its coloured glass and then its white-hot middle.
fn tube(c: &mut Canvas, path: &Path, tint: &str, level: f64, width: f64) {
    let round = |w: f64| kit::pen(w, LineCap::Round, LineJoin::Round);
    pen_on(c, path, col(tint, 0.5 * level), &round(width), BlendMode::SourceOver);
    pen_on(c, path, rgba(mix(tint, "#ffffff", 0.75), 0.95 * level), &round(width * 3.0 / 7.0), BlendMode::SourceOver);
}

/// cyber._ring_glow: magenta along the button's edge, violet further out, cyan where the brackets hold its corners.
fn ring_glow(w: f64, h: f64) -> Option<Vec<Pixmap>> {
    let m = 9.0;
    let (sw, sh) = ((w + 2.0 * m).round_ties_even() as usize, (h + 2.0 * m).round_ties_even() as usize);
    let radius = (h * 0.14).max(4.0);
    let edge = kit::rounded(adjusted(rect_f(m, m, w, h), 1.5, 1.5, -1.5, -1.5), radius)?;
    let (left, top, right, bottom) = (m - 4.0, m - 4.0, m + w + 4.0, m + h + 4.0);
    let arm = (h * 0.36).min(26.0);
    let mut hold = Vec::new();
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let cx = if sx < 0.0 { left } else { right };
        let cy = if sy < 0.0 { top } else { bottom };
        hold.extend(kit::line((cx, cy), (cx, cy - sy * arm)));
        hold.extend(kit::line((cx, cy), (cx - sx * arm * 1.6, cy)));
    }
    let line = mask(sw, sh, 1.0, &[(&edge, Some(kit::pen(2.4, LineCap::Square, LineJoin::Bevel)))]);
    let flat = kit::pen(3.4, LineCap::Butt, LineJoin::Bevel);
    let held: Vec<(&Path, Option<Stroke>)> = hold.iter().map(|p| (p, Some(flat.clone()))).collect();
    let hold = mask(sw, sh, 1.0, &held);
    let (near, far, corner) = (blur(&line, 2.2), blur(&line, 5.5), blur(&hold, 3.0));
    let (magenta, violet, cyan) = (rgb(MAGENTA), rgb(VIOLET), rgb(CYAN));
    let light = glow(sw, sh, |x, y| {
        let i = y * sw + x;
        std::array::from_fn(|k| near.v[i] * magenta[k] * 0.9 + far.v[i] * violet[k] + corner.v[i] * cyan[k] * 1.2)
    });
    Some(vec![pixmap(light)?])
}

fn hexagon(cx: f64, cy: f64, r: f64) -> Vec<(f64, f64)> {
    (0..6).map(|k| {
        let a = (90.0 + 60.0 * f64::from(k)).to_radians();
        (cx + r * a.cos(), cy + r * a.sin())
    }).collect()
}

/// cyber._badge_pictures: the chip (dark glass graded down, a bevel lit along its upper edges, grain, faint traces,
/// the cyan neon rim in its bloom), the bolt in its own bloom, and the bolt's red and blue ghosts.
fn badge_pictures(side: f64, scale: f64) -> Option<Vec<Pixmap>> {
    let m = 9.0;
    let n = (((side + 2.0 * m) * scale).ceil() as usize).max(4);
    let (cx, cy, r) = (m + side / 2.0, m + side / 2.0, side * 0.5);
    let outline = hexagon(cx, cy, r * 0.94);
    let chip = kit::polyline(&outline, true)?;
    let bolt_at: Vec<(f64, f64)> = BOLT.iter().map(|&(x, y)| (cx + x * r * 0.5, cy + y * r * 0.52)).collect();
    let bolt = kit::polyline(&bolt_at, true)?;
    let inside = mask(n, n, scale, &[(&chip, None)]);
    let edge = mask(n, n, scale, &[(&chip, Some(kit::pen((side * 0.04).max(1.5), LineCap::Butt, LineJoin::Miter)))]);
    let soft = blur(&inside, 1.6 * scale);
    let grain = Pcg64::new(3u64).f32s(n * n);
    let (top, bottom, lit) = (rgb("#2c1668"), rgb("#07031a"), rgb("#9ffcff"));
    let plate = picture(n, n, |x, y| {
        let i = y * n + x;
        let down = (((y as f64 + 0.5) / scale - (cy - r)) / (2.0 * r)).clamp(0.0, 1.0) as f32;
        let bevel = (inside.v[i] - soft.v[i]).clamp(0.0, 1.0) * (1.0 - down).powf(1.5);
        let g = (grain[i] - 0.5) * 0.04;
        (std::array::from_fn(|k| top[k] * (1.0 - down) + bottom[k] * down + bevel * lit[k] * 1.4 + g), inside.v[i] * 0.95)
    });
    let mut body = Canvas { pixmap: pixmap(plate)?, ratio: scale as f32, local: Transform::identity(), clip: None };
    let light = pixmap(bloom(&edge, CYAN, &[(1.2 * scale, 0.9), (3.5 * scale, 0.75)], 0.5))?;
    body.draw_pixmap(0, 0, &light);
    let fine = kit::pen((side * 0.016).max(0.6), LineCap::Square, LineJoin::Bevel);
    if let Some(ring) = kit::polyline(&hexagon(cx, cy, r * 0.72), true) {
        pen_on(&mut body, &ring, col(CYAN, 0.28), &fine, BlendMode::SourceOver);
    }
    for k in [1.0, 3.0, 5.0] {
        let a = (90.0f64 + 60.0 * k).to_radians();
        let start = (cx + a.cos() * r * 0.72, cy + a.sin() * r * 0.72);
        if let Some(trace) = kit::line(start, (cx + a.cos() * r * 0.86, cy + a.sin() * r * 0.86)) {
            pen_on(&mut body, &trace, col(MAGENTA, 0.3), &fine, BlendMode::SourceOver);
        }
        if let Some(pad) = PathBuilder::from_circle(start.0 as f32, start.1 as f32, (side * 0.025) as f32) {
            pen_on(&mut body, &pad, col(MAGENTA, 0.3), &fine, BlendMode::SourceOver);
        }
    }
    let shape = mask(n, n, scale, &[(&bolt, None)]);
    let (tight, near, far) = (blur(&shape, 0.9 * scale), blur(&shape, 2.0 * scale), blur(&shape, 5.0 * scale));
    let (glass, magenta) = (mix(MAGENTA, "#ffffff", 0.35), rgb(MAGENTA));
    let bolt_light = glow(n, n, |x, y| {
        let i = y * n + x;
        let core = ((tight.v[i] - 0.55) * 2.5).clamp(0.0, 1.0) * shape.v[i];
        let halo = near.v[i] * 1.1 + far.v[i] * 0.9;
        std::array::from_fn(|k| shape.v[i] * glass[k] + halo * magenta[k] + core * 1.2)
    });
    let ghost = |tint: &str| {
        let c = rgb(tint);
        let mut px = bolt_light.px.clone();
        for p in px.chunks_mut(4) {
            let a = f32::from(p[3]) / 255.0;
            for k in 0..3 {
                p[k] = (c[k] * a * 255.0).round() as u8;
            }
        }
        pixmap(Pic { w: n, h: n, px })
    };
    let (red, blue) = (ghost("#ff2a55")?, ghost("#2a7dff")?);
    Some(vec![body.pixmap, pixmap(bolt_light)?, red, blue])
}

/// cyber._card_outline: the top left and bottom right corners cut, the others only nicked.
fn card_outline(w: f64, h: f64) -> Vec<(f64, f64)> {
    let (c, n) = (9.0, 2.5);
    vec![(c, 0.0), (w - n, 0.0), (w, n), (w, h - c), (w - c, h), (n, h), (0.0, h - n), (0.0, c), (c, 0.0)]
}

/// The faces the card's header is set in: Bahnschrift (or a sans where it is missing) and, for 嘉宾, the Chinese face.
fn faces() -> &'static (Option<Face>, Option<Face>) {
    static FACES: OnceLock<(Option<Face>, Option<Face>)> = OnceLock::new();
    FACES.get_or_init(|| {
        let latin = ["C:\\Windows\\Fonts\\bahnschrift.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
            .iter()
            .find_map(|path| std::fs::read(path).ok().and_then(|b| Face::from_bytes(b, 0)));
        (latin, Face::system())
    })
}

/// "嘉宾 // LINK" at (x, baseline), 10 px with 0.6 px between letters; where it ends.
fn header(c: &mut Canvas, x: f64, baseline: f64, color: Color) -> f64 {
    let (latin, han) = faces();
    let mut at = x;
    for ch in "嘉宾 // LINK".chars() {
        let face = if ch.is_ascii() { latin.as_ref().or(han.as_ref()) } else { han.as_ref().or(latin.as_ref()) };
        let Some(face) = face else { continue };
        let s = ch.to_string();
        face.draw(c, &s, at as f32, baseline as f32, 10.0, color);
        at += f64::from(face.advance(&s, 10.0)) + 0.6;
    }
    at
}

/// cyber._card_pictures: smoked glass graded down, grain, a sheen, scan lines, a faint magenta glow behind the names,
/// a cyan light inside its edge; its edge, header and small marks drawn sharp. And where the cursor blinks.
fn card_pictures(w: f64, h: f64, scale: f64) -> Option<(Pixmap, RectF)> {
    let (width, height) = (((w * scale).ceil() as usize).max(2), ((h * scale).ceil() as usize).max(2));
    let pane: Vec<(f64, f64)> = card_outline(w - 0.5, h - 0.5).into_iter().map(|(x, y)| (x + 0.25, y + 0.25)).collect();
    let pane_path = kit::polyline(&pane, false)?;
    let inside = mask(width, height, scale, &[(&pane_path, None)]);
    let rim = mask(width, height, scale, &[(&pane_path, Some(kit::pen(1.4, LineCap::Square, LineJoin::Bevel)))]);
    let within = blur(&rim, 3.0 * scale);
    let grain = Pcg64::new(7u64).f32s(width * height);
    let (top_c, low_c, magenta, cyan) = (rgb(GLASS.0), rgb(GLASS.1), rgb(MAGENTA), rgb(CYAN));
    let body = h - CARD_TOP;
    let glass = picture(width, height, |xi, yi| {
        let i = yi * width + xi;
        let (x, y) = ((xi as f64 + 0.5) / scale, (yi as f64 + 0.5) / scale);
        let down = (y / h).clamp(0.0, 1.0);
        let haze = (-((x - w * 0.42) / (w * 0.5)).powi(2) - ((y - CARD_TOP - body * 0.45) / (body * 0.5)).powi(2)).exp() * 0.26 * (1.0 - smooth(h - 36.0, h - 14.0, y));
        let sheen = (-((x * 0.45 + y - h * 0.3) / (h * 0.16)).powi(2)).exp() * 0.05 * (1.0 - down);
        let g = (f64::from(grain[i]) - 0.5) * 0.03;
        let scan = 1.0 - 0.28 * ((y / 1.5).floor() % 2.0);
        let lit = f64::from(within.v[i] * inside.v[i]);
        let color = std::array::from_fn(|k| {
            let base = f64::from(top_c[k]) * (1.0 - down) + f64::from(low_c[k]) * down;
            ((base + haze * f64::from(magenta[k]) * 0.55 + sheen + g) * scan + lit * f64::from(cyan[k]) * 0.45) as f32
        });
        (color, inside.v[i] * 0.94)
    });
    let mut c = Canvas { pixmap: pixmap(glass)?, ratio: scale as f32, local: Transform::identity(), clip: None };
    pen_on(&mut c, &pane_path, col(CYAN, 0.95), &kit::pen(1.1, LineCap::Square, LineJoin::Bevel), BlendMode::SourceOver);
    let cut = kit::pen(2.0, LineCap::Butt, LineJoin::Bevel);
    for (a, b) in [((0.8, 9.0), (9.0, 0.8)), ((w - 1.3, h - 9.5), (w - 9.5, h - 1.3))] {
        if let Some(line) = kit::line(a, b) {
            pen_on(&mut c, &line, col(MAGENTA, 0.95), &cut, BlendMode::SourceOver);
        }
    }
    let after = header(&mut c, 12.0, CARD_TOP - 5.0, col(CYAN, 0.9)) + 3.0;
    let cursor = rect_f(after, CARD_TOP - 13.0, 5.0, 9.0);
    let rules = [
        ((9.0, CARD_TOP - 1.0), (w - 6.0, CARD_TOP - 1.0), col(CYAN, 0.45), kit::pen(0.8, LineCap::Square, LineJoin::Bevel)),
        ((w - 24.0, CARD_TOP - 1.0), (w - 6.0, CARD_TOP - 1.0), col(CYAN, 0.95), kit::pen(1.6, LineCap::Butt, LineJoin::Bevel)),
    ];
    for (a, b, color, pen) in rules {
        if let Some(line) = kit::line(a, b) {
            pen_on(&mut c, &line, color, &pen, BlendMode::SourceOver);
        }
    }
    let tick = kit::pen(1.0, LineCap::Square, LineJoin::Bevel);
    for i in 0..3 {
        let yy = CARD_TOP + 6.0 + f64::from(i) * 4.0;
        if let Some(line) = kit::line((w - 4.5, yy), (w - 1.5, yy)) {
            pen_on(&mut c, &line, col(CYAN, 0.7), &tick, BlendMode::SourceOver);
        }
    }
    Some((c.pixmap, cursor))
}

/// cyber._chevron: a bright cyan chevron with a fainter one behind it, both in their glow, `size` pixels.
fn chevron(size: f64) -> Option<Pixmap> {
    let n = (size.round_ties_even() as usize).max(4);
    // Python draws it at 3 pixels to the point of an 18-point lead: its blurs are in those points.
    let px = size / 18.0;
    let pen = kit::pen(size * 0.12, LineCap::Square, LineJoin::Miter);
    let shape = |dx: f64| kit::polyline(&[(size * (0.36 + dx), size * 0.24), (size * (0.62 + dx), size * 0.5), (size * (0.36 + dx), size * 0.76)], false);
    let (front, back) = (shape(0.1)?, shape(-0.16)?);
    let front = mask(n, n, 1.0, &[(&front, Some(pen.clone()))]);
    let back = mask(n, n, 1.0, &[(&back, Some(pen))]);
    let (front_soft, back_soft) = (blur(&front, 1.6 * px), blur(&back, 1.4 * px));
    let cyan = rgb(CYAN);
    pixmap(glow(n, n, |x, y| {
        let i = y * n + x;
        std::array::from_fn(|k| {
            front_soft.v[i] * cyan[k] * 1.3 + front.v[i].powf(1.5) * (cyan[k] * 0.5 + 0.6) + back.v[i] * cyan[k] * 0.45 + back_soft.v[i] * cyan[k] * 0.4
        })
    }))
}

fn cyan_dot() -> Option<&'static Pixmap> {
    static DOT: OnceLock<Option<Pixmap>> = OnceLock::new();
    DOT.get_or_init(|| pixmap(dot(rgb(CYAN), 0.5, 64))).as_ref()
}

impl MarkHook for CyberMarks {
    /// Neon brackets lock onto the button's corners and hold it, breathing; magenta dashes run round its edge over a
    /// soft glow; now and then an arc jumps across a corner.
    fn ring(&self, c: &mut Canvas, cover: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let (w, h) = (f64::from(cover.w), f64::from(cover.h));
        let Some(halo) = self.made.get(format!("ring {} {}", w.round(), h.round()), || ring_glow(w, h)) else { return false };
        let lock = ease_out(win(t, 0.0, 0.45));
        let level = hum(t, 0.0);
        kit::lay(c, adjusted(cover, -9.0, -9.0, 9.0, 9.0), &halo[0], ((0.4 + 0.6 * win(t, 0.0, 0.3)) * (0.75 + 0.25 * (t * 2.4).sin())) as f32);
        // The dashes run round the edge.
        let radius = (h * 0.14).max(4.0);
        let dashes = win(t, 0.15, 0.45);
        if let Some(edge) = kit::rounded(adjusted(cover, 1.6, 1.6, -1.6, -1.6), radius) {
            let pattern: Vec<f32> = [16.0, 6.0, 3.0, 6.0, 3.0, 6.0, 34.0, 10.0].iter().map(|v| v * 2.0).collect();
            let offset = (-t * 26.0).rem_euclid(168.0) as f32;
            for (width, color, alpha) in [(5.0, MAGENTA, 0.3), (2.0, "#ff8ee9", 0.95)] {
                let pen = Stroke { dash: StrokeDash::new(pattern.clone(), offset), ..kit::pen(width, LineCap::Butt, LineJoin::Bevel) };
                pen_on(c, &edge, col(color, alpha * dashes), &pen, BlendMode::SourceOver);
            }
        }
        // The brackets close in onto the corners, then breathe.
        let out = 4.2 + 3.5 * (1.0 - lock) + 0.9 * (t * 2.2).sin();
        let arm = (h * 0.36).min(26.0) * (0.4 + 0.6 * lock);
        let b = adjusted(cover, -out as f32, -out as f32, out as f32, out as f32);
        let corner_at = |sx: f64, sy: f64| (if sx < 0.0 { f64::from(b.x) } else { f64::from(b.right()) }, if sy < 0.0 { f64::from(b.y) } else { f64::from(b.bottom()) });
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let mut pb = PathBuilder::new();
        for (sx, sy) in corners {
            let (cx, cy) = corner_at(sx, sy);
            pb.move_to(cx as f32, (cy - sy * arm) as f32);
            pb.line_to(cx as f32, cy as f32);
            pb.line_to((cx - sx * arm * 1.6) as f32, cy as f32);
        }
        if let Some(brackets) = pb.finish() {
            tube(c, &brackets, CYAN, level, 3.4);
        }
        // Little marks at the middle of each side, pointing in.
        let mid = f64::from(cover.x + cover.w / 2.0);
        for (y, way) in [(f64::from(cover.y) - 2.5, -1.0), (f64::from(cover.bottom()) + 2.5, 1.0)] {
            if let Some(mark) = kit::polygon(&[(mid, y), (mid - 4.0, y + way * 4.5), (mid + 4.0, y + way * 4.5)]) {
                kit::fill(c, &mark, Shader::SolidColor(col(CYAN, 0.9 * level)));
            }
        }
        // Now and then an arc jumps across a corner.
        let (cycle, age) = ((t / 2.9).floor(), t.rem_euclid(2.9));
        if (1.7..1.9).contains(&age) {
            let (sx, sy) = corners[(cycle as usize) % 4];
            let (cx, cy) = corner_at(sx, sy);
            let points = bolt_points([cx, cy - sy * arm], [cx - sx * arm * 1.6, cy], &mut PyRandom::new((t * 30.0) as u32), 0.25, 4);
            let light = 1.0 - (age - 1.7) / 0.2;
            let path: Vec<(f64, f64)> = points.iter().map(|p| (p[0], p[1])).collect();
            if let Some(arc) = kit::polyline(&path, false) {
                for (width, color, alpha) in [(10.0, CYAN, 0.25), (3.5, "#9ffcff", 0.7), (1.4, "#ffffff", 1.0)] {
                    pen_on(c, &arc, col(color, alpha * light), &kit::pen(width * 0.32, LineCap::Round, LineJoin::Round), BlendMode::Plus);
                }
            }
        }
        true
    }

    /// A hexagonal chip of smoked glass with a cyan neon rim and a light running round it; the magenta bolt in it
    /// stutters on, hums, and every few seconds surges with its colours split.
    fn badge(&self, c: &mut Canvas, b: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let scale = kit::sharpness(c);
        let side = f64::from(b.w);
        let Some(art) = self.made.get(format!("badge {side:.1} {scale}"), || badge_pictures(side, scale)) else { return false };
        let area = adjusted(b, -9.0, -9.0, 9.0, 9.0);
        kit::lay(c, area, &art[0], 1.0);
        let on = win(t, 0.0, 0.3);
        kit::lay(c, area, &art[1], hum(t, 0.15) as f32);
        let surge = strike_light((t % 3.2) - 2.3);
        if surge > 0.02 {
            kit::lay_as(c, area, &art[1], (surge * 0.8) as f32, BlendMode::Plus);
            let split = (2.2 * surge) as f32;
            kit::lay_as(c, RectF::new(area.x - split, area.y, area.w, area.h), &art[2], (surge * 0.75) as f32, BlendMode::Plus);
            kit::lay_as(c, RectF::new(area.x + split, area.y, area.w, area.h), &art[3], (surge * 0.75) as f32, BlendMode::Plus);
        }
        // A light runs round the rim.
        let m = 9.0;
        let mut rim = hexagon(m + side / 2.0, m + side / 2.0, side * 0.5 * 0.94);
        rim.push(rim[0]);
        let rim: Vec<(f64, f64)> = rim.into_iter().map(|(x, y)| (f64::from(area.x) + x, f64::from(area.y) + y)).collect();
        let run = kit::lengths(&rim);
        let (x, y) = kit::point_at(&rim, &run, run[run.len() - 1] * (t / 2.4).rem_euclid(1.0));
        let r = side * 0.16;
        if on * 0.9 > 0.01 {
            if let Some(dot) = cyan_dot() {
                kit::lay(c, rect_f(x - r, y - r, 2.0 * r, 2.0 * r), dot, (on * 0.9) as f32);
            }
        }
        kit::star(c, x, y, side * 0.1, "#ffffff", 0.85 * on, 0.12);
        true
    }

    /// A smoked-glass HUD panel with two corners cut: its header's cursor blinks, a scan band slides down it now and
    /// then and a light runs along its edge.
    fn card(&self, c: &mut Canvas, rect: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let scale = kit::sharpness(c);
        let (x0, y0, w, h) = (f64::from(rect.x), f64::from(rect.y), f64::from(rect.w), f64::from(rect.h));
        let key = format!("card {} {} {scale}", w.round(), h.round());
        let Some(art) = self.cards.get(key, || card_pictures(w, h, scale)) else { return false };
        kit::lay(c, rect, &art.0, 1.0);
        if t.rem_euclid(1.06) < 0.62 {
            let r = art.1;
            if let Some(cursor) = kit::polygon(&[(x0 + f64::from(r.x), y0 + f64::from(r.y)), (x0 + f64::from(r.right()), y0 + f64::from(r.y)), (x0 + f64::from(r.right()), y0 + f64::from(r.bottom())), (x0 + f64::from(r.x), y0 + f64::from(r.bottom()))]) {
                kit::fill(c, &cursor, Shader::SolidColor(col(CYAN, 0.95)));
            }
        }
        let outline: Vec<(f64, f64)> = card_outline(w - 0.5, h - 0.5).into_iter().map(|(x, y)| (x + x0, y + y0)).collect();
        let k = t.rem_euclid(3.6) / 1.4;
        if k < 1.0 {
            if let Some(shape) = kit::polyline(&outline, true) {
                let y = y0 + CARD_TOP - 10.0 + (h - CARD_TOP + 20.0) * k;
                let stops = [(0.0, col(CYAN, 0.0)), (0.5, col(CYAN, 0.12 * (std::f64::consts::PI * k).sin())), (1.0, col(CYAN, 0.0))];
                kit::fill(c, &shape, kit::gradient((x0, y - 9.0), (x0, y + 9.0), &stops, SpreadMode::Pad));
            }
        }
        let k = t.rem_euclid(2.8) / 1.6;
        if k < 1.0 {
            let reach = kit::lengths(&outline);
            let total = reach[reach.len() - 1];
            let head = total * ease_in_out(k);
            let trail: Vec<(f64, f64)> = (0..9).map(|i| kit::point_at(&outline, &reach, head - total * 0.12 * f64::from(i) / 8.0)).collect();
            let fade = (std::f64::consts::PI * k).sin();
            if let Some(path) = kit::polyline(&trail, false) {
                for (width, color, alpha) in [(4.0, CYAN, 0.35), (1.4, "#ffffff", 0.95)] {
                    pen_on(c, &path, col(color, alpha * fade), &kit::pen(width, LineCap::Round, LineJoin::Round), BlendMode::SourceOver);
                }
            }
        }
        true
    }

    fn draws_card(&self) -> bool {
        true
    }

    /// A cyan chevron, lit, `size` canvas pixels.
    fn lead(&self, size: f32, _index: usize) -> Option<Option<Pixmap>> {
        let key = format!("lead {}", (size * 10.0).round());
        Some(self.made.get(key, || chevron(f64::from(size)).map(|p| vec![p])).map(|v| v[0].clone()))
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
    fn the_overlay_gets_cybers_own_marks_and_they_move() {
        let look = look();
        assert_eq!(look.key, "cyber");
        let hook = look.marks.clone().expect("cyber draws its marks");
        let draw = |t: f32| {
            let mut c = Canvas::new(420, 220, 1.5);
            assert!(hook.ring(&mut c, RectF::new(40.0, 40.0, 160.0, 50.0), t));
            assert!(hook.badge(&mut c, RectF::new(280.0, 30.0, 48.0, 48.0), t));
            assert!(hook.card(&mut c, RectF::new(40.0, 110.0, 200.0, 100.0), t));
            c
        };
        let (early, late) = (draw(0.3), draw(1.8));
        if let Some(dir) = std::env::var_os("BLACKLIST_SHOTS") {
            let _ = early.pixmap.save_png(std::path::Path::new(&dir).join("cyber_marks.png"));
            let _ = draw(2.5).pixmap.save_png(std::path::Path::new(&dir).join("cyber_marks_late.png"));
        }
        assert!(shown(&early) > 12000, "{}", shown(&early));
        assert_ne!(early.pixmap.data(), late.pixmap.data(), "the dashes run");
        // The chip: dark violet glass inside a cyan rim; the bolt magenta.
        let art = badge_pictures(48.0, 1.0).unwrap();
        let glass = art[0].pixel(33, 22).unwrap();
        assert!(glass.alpha() > 200 && glass.blue() > glass.green(), "violet glass {glass:?}");
        let (red, green) = art[1].pixels().iter().fold((0u64, 0u64), |(r, g), p| (r + u64::from(p.red()), g + u64::from(p.green())));
        assert!(red * 2 > green * 3, "a magenta bolt, white only in its middle: {red} {green}");
        assert_eq!(art[1].pixel(33, 33).unwrap().green(), 255, "white-hot middle");
        // The card: its top left corner cut away.
        let (card, cursor) = card_pictures(200.0, 100.0, 1.0).unwrap();
        assert_eq!(card.pixel(1, 1).unwrap().alpha(), 0);
        assert!(card.pixel(100, 60).unwrap().alpha() > 200);
        assert!(cursor.x > 40.0, "the cursor follows the header: {cursor:?}");
        let lead = hook.lead(27.0, 0).flatten().unwrap();
        assert_eq!((lead.width(), lead.height()), (27, 27));
        assert!(hook.animated() && hook.draws_card());
        assert_eq!((hook.card_top(), hook.card_pad()), (Some(17), Some([12, 7, 14, 9])));
    }
}
