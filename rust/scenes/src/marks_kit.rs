//! What the scenes' own 嘉宾 marks (ring, badge, card, lead) draw with on the overlay's canvas: QPainter's few
//! calls they use (love_scenes/draw.py's soft_dot, star, gold_pen; drawRoundedRect; QPainterPath.pointAtPercent;
//! drawImage), and a store of pictures made once per size and sharpness, as each scene's `_made` keeps them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use overlay::canvas::Canvas;
use overlay::paint::{hex, RectF};
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, IntSize, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    PixmapPaint, Point, RadialGradient, Shader, SpreadMode, Stroke, Transform,
};

/// Pictures made once for their key (a mark's size and sharpness), at most a couple of dozen kept.
pub struct Made<T = Pixmap> {
    kept: Mutex<HashMap<String, Arc<T>>>,
}

impl<T> Default for Made<T> {
    fn default() -> Self {
        Self { kept: Mutex::new(HashMap::new()) }
    }
}

impl<T> Made<T> {
    pub fn get(&self, key: String, make: impl FnOnce() -> Option<T>) -> Option<Arc<T>> {
        let mut kept = self.kept.lock().ok()?;
        if !kept.contains_key(&key) {
            if kept.len() > 24 {
                kept.clear();
            }
            kept.insert(key.clone(), Arc::new(make()?));
        }
        kept.get(&key).cloned()
    }
}

/// `_sharpness`: device pixels to a point where the canvas draws.
pub fn sharpness(c: &Canvas) -> f64 {
    let t = c.transform();
    (f64::from(t.sx.hypot(t.ky)) * 100.0).round() / 100.0
}

/// QColor with an alpha (draw.col).
pub fn col(color: &str, alpha: f64) -> Color {
    hex(color, alpha.clamp(0.0, 1.0) as f32)
}

/// drawImage(rect, image), smooth, at an opacity.
pub fn lay(c: &mut Canvas, rect: RectF, pm: &Pixmap, opacity: f32) {
    lay_as(c, rect, pm, opacity, BlendMode::SourceOver);
}

/// drawImage(rect, image) in a composition mode (Plus: light added to what is under).
pub fn lay_as(c: &mut Canvas, rect: RectF, pm: &Pixmap, opacity: f32, blend_mode: BlendMode) {
    if opacity <= 0.0 {
        return;
    }
    let (sx, sy) = (rect.w / pm.width() as f32, rect.h / pm.height() as f32);
    let at = Transform::from_row(sx, 0.0, 0.0, sy, rect.x, rect.y).post_concat(c.transform());
    let paint = PixmapPaint { opacity: opacity.min(1.0), blend_mode, quality: FilterQuality::Bilinear };
    c.pixmap.draw_pixmap(0, 0, pm.as_ref(), &paint, at, c.clip.as_ref());
}

/// draw.soft_dot: a round glow, `alpha` at the middle, 0.35 of it a third of the way out, none at the edge.
pub fn soft_dot(c: &mut Canvas, x: f64, y: f64, r: f64, color: &str, alpha: f64) {
    if alpha <= 0.01 || r <= 0.2 {
        return;
    }
    let at = |k: f64| col(color, k);
    let stops = vec![GradientStop::new(0.0, at(alpha)), GradientStop::new(0.35, at(alpha * 0.35)), GradientStop::new(1.0, at(0.0))];
    let centre = Point::from_xy(x as f32, y as f32);
    let Some(shader) = RadialGradient::new(centre, centre, r as f32, stops, SpreadMode::Pad, Transform::identity()) else { return };
    let Some(path) = PathBuilder::from_circle(x as f32, y as f32, r as f32) else { return };
    c.fill(&path, shader);
}

/// draw.star: a four-point star, its arms `thin` of its reach wide.
pub fn star(c: &mut Canvas, x: f64, y: f64, r: f64, color: &str, alpha: f64, thin: f64) {
    if alpha <= 0.01 || r < 0.4 {
        return;
    }
    let k = thin;
    let mut pb = PathBuilder::new();
    pb.move_to(x as f32, (y - r) as f32);
    for (px, py) in [(r * k, -r * k), (r, 0.0), (r * k, r * k), (0.0, r), (-r * k, r * k), (-r, 0.0), (-r * k, -r * k)] {
        pb.line_to((x + px) as f32, (y + py) as f32);
    }
    pb.close();
    if let Some(path) = pb.finish() {
        c.fill(&path, Shader::SolidColor(col(color, alpha)));
    }
}

/// A round gradient from `centre` out to `r` through (at, color) stops (QRadialGradient).
pub fn radial(centre: (f64, f64), r: f64, stops: &[(f32, Color)]) -> Shader<'static> {
    let list = stops.iter().map(|&(at, c)| GradientStop::new(at, c)).collect();
    let p = Point::from_xy(centre.0 as f32, centre.1 as f32);
    RadialGradient::new(p, p, r as f32, list, SpreadMode::Pad, Transform::identity()).unwrap_or(Shader::SolidColor(stops[0].1))
}

/// A gradient between two points through (at, color) stops, spread as asked.
pub fn gradient(a: (f64, f64), b: (f64, f64), stops: &[(f32, Color)], spread: SpreadMode) -> Shader<'static> {
    let list = stops.iter().map(|&(at, c)| GradientStop::new(at, c)).collect();
    LinearGradient::new(Point::from_xy(a.0 as f32, a.1 as f32), Point::from_xy(b.0 as f32, b.1 as f32), list, spread, Transform::identity())
        .unwrap_or(Shader::SolidColor(stops[0].1))
}

/// draw.gold_pen's paint: champagne gold that catches the light every so often along the line.
pub fn gold(alpha: f64, span: f64) -> Shader<'static> {
    let stops = [(0.0, col("#b98a55", alpha)), (0.45, col("#e2c08d", alpha)), (0.55, col("#fbecd0", alpha)), (1.0, col("#e2c08d", alpha))];
    gradient((0.0, 0.0), (span, span * 0.35), &stops, SpreadMode::Reflect)
}

/// A pen along `path`: `width` wide, with Qt's end (QPen's default square, or round).
pub fn stroke(c: &mut Canvas, path: &Path, shader: Shader<'_>, width: f64, cap: LineCap) {
    let paint = Paint { shader, anti_alias: true, ..Paint::default() };
    let stroke = Stroke { width: width as f32, line_cap: cap, ..Stroke::default() };
    let t = c.transform();
    c.pixmap.stroke_path(path, &paint, &stroke, t, c.clip.as_ref());
}

pub fn fill(c: &mut Canvas, path: &Path, shader: Shader<'_>) {
    let paint = Paint { shader, anti_alias: true, ..Paint::default() };
    let t = c.transform();
    c.pixmap.fill_path(path, &paint, FillRule::Winding, t, c.clip.as_ref());
}

/// A straight line from a to b.
pub fn line(a: (f64, f64), b: (f64, f64)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0 as f32, a.1 as f32);
    pb.line_to(b.0 as f32, b.1 as f32);
    pb.finish()
}

/// A closed polygon through `points`.
pub fn polygon(points: &[(f64, f64)]) -> Option<Path> {
    let (first, rest) = points.split_first()?;
    let mut pb = PathBuilder::new();
    pb.move_to(first.0 as f32, first.1 as f32);
    for p in rest {
        pb.line_to(p.0 as f32, p.1 as f32);
    }
    pb.close();
    pb.finish()
}

/// QRectF.adjusted.
pub fn adjusted(r: RectF, dx1: f32, dy1: f32, dx2: f32, dy2: f32) -> RectF {
    RectF::new(r.x + dx1, r.y + dy1, r.w - dx1 + dx2, r.h - dy1 + dy2)
}

const KAPPA: f64 = 0.552_284_75;

/// QPainterPath.addRoundedRect's outline (radius in points, at most half a side), as Qt lays it: from the left
/// side's top end, clockwise on the screen: over the top left corner, along the top, down the right, back along the
/// bottom and up the left.
fn rounded_segments(r: RectF, radius: f64) -> Vec<[(f64, f64); 4]> {
    let (x, y, w, h) = (f64::from(r.x), f64::from(r.y), f64::from(r.w), f64::from(r.h));
    let rad = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = rad * KAPPA;
    let line = |a: (f64, f64), b: (f64, f64)| [a, a, b, b];
    vec![
        [(x, y + rad), (x, y + rad - k), (x + rad - k, y), (x + rad, y)],
        line((x + rad, y), (x + w - rad, y)),
        [(x + w - rad, y), (x + w - rad + k, y), (x + w, y + rad - k), (x + w, y + rad)],
        line((x + w, y + rad), (x + w, y + h - rad)),
        [(x + w, y + h - rad), (x + w, y + h - rad + k), (x + w - rad + k, y + h), (x + w - rad, y + h)],
        line((x + w - rad, y + h), (x + rad, y + h)),
        [(x + rad, y + h), (x + rad - k, y + h), (x, y + h - rad + k), (x, y + h - rad)],
        line((x, y + h - rad), (x, y + rad)),
    ]
}

/// QPainter.drawRoundedRect's outline as a path.
pub fn rounded(r: RectF, radius: f64) -> Option<Path> {
    let parts = rounded_segments(r, radius);
    let mut pb = PathBuilder::new();
    let start = parts[0][0];
    pb.move_to(start.0 as f32, start.1 as f32);
    for [_, c1, c2, end] in parts {
        pb.cubic_to(c1.0 as f32, c1.1 as f32, c2.0 as f32, c2.1 as f32, end.0 as f32, end.1 as f32);
    }
    pb.close();
    pb.finish()
}

/// The rounded outline as many short steps (each a point), for walking along it.
fn rounded_points(r: RectF, radius: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for [p0, p1, p2, p3] in rounded_segments(r, radius) {
        for i in 0..24 {
            let t = f64::from(i) / 24.0;
            let m = 1.0 - t;
            let at = |a: f64, b: f64, c: f64, d: f64| m * m * m * a + 3.0 * m * m * t * b + 3.0 * m * t * t * c + t * t * t * d;
            out.push((at(p0.0, p1.0, p2.0, p3.0), at(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out.push(out[0]);
    out
}

/// QPainterPath.pointAtPercent on the rounded outline: the point `share` of its length along it.
pub fn along_rounded(r: RectF, radius: f64, share: f64) -> (f64, f64) {
    let points = rounded_points(r, radius);
    let steps: Vec<f64> = points.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).collect();
    let total: f64 = steps.iter().sum();
    let mut left = share.clamp(0.0, 1.0) * total;
    for (w, step) in points.windows(2).zip(&steps) {
        if left <= *step && *step > 0.0 {
            let k = left / step;
            return (w[0].0 + (w[1].0 - w[0].0) * k, w[0].1 + (w[1].1 - w[0].1) * k);
        }
        left -= step;
    }
    points[0]
}

/// light.mask: what white pens (or fills, for None) cover of each of `w` by `h` pixels, 0..1, drawn through `at`.
pub fn coverage(w: usize, h: usize, at: Transform, marks: &[(&Path, Option<Stroke>)]) -> Vec<f32> {
    let Some(mut ink) = Ink::new(w, h, at) else { return vec![0.0; w * h] };
    for (path, pen) in marks {
        match pen {
            Some(pen) => ink.stroke(path, pen, 1.0),
            None => ink.fill(path, 1.0),
        }
    }
    ink.coverage()
}

/// A mask being drawn as light.mask's painter draws it: white pens and fills at an alpha through `at`, cut with
/// Clear; then how much of each pixel it covers.
pub struct Ink {
    pm: Pixmap,
    at: Transform,
}

impl Ink {
    pub fn new(w: usize, h: usize, at: Transform) -> Option<Ink> {
        Some(Ink { pm: Pixmap::new(w as u32, h as u32)?, at })
    }

    fn paint(alpha: f32, blend_mode: BlendMode) -> Paint<'static> {
        let mut paint = Paint { anti_alias: true, blend_mode, ..Paint::default() };
        paint.set_color(Color::from_rgba(1.0, 1.0, 1.0, alpha.clamp(0.0, 1.0)).unwrap_or(Color::WHITE));
        paint
    }

    pub fn stroke(&mut self, path: &Path, pen: &Stroke, alpha: f32) {
        self.pm.stroke_path(path, &Self::paint(alpha, BlendMode::SourceOver), pen, self.at, None);
    }

    pub fn fill(&mut self, path: &Path, alpha: f32) {
        self.pm.fill_path(path, &Self::paint(alpha, BlendMode::SourceOver), FillRule::Winding, self.at, None);
    }

    /// CompositionMode_Clear over `rect` (in the drawing's own units).
    pub fn clear(&mut self, rect: tiny_skia::Rect) {
        self.pm.fill_rect(rect, &Self::paint(1.0, BlendMode::Clear), self.at, None);
    }

    pub fn coverage(&self) -> Vec<f32> {
        self.pm.pixels().iter().map(|p| f32::from(p.alpha()) / 255.0).collect()
    }
}

/// A pen `width` wide with these ends and joins (QPen).
pub fn pen(width: f64, line_cap: LineCap, line_join: LineJoin) -> Stroke {
    Stroke { width: width as f32, line_cap, line_join, ..Stroke::default() }
}

/// A path through `points`, open, or closed back to the first.
pub fn polyline(points: &[(f64, f64)], closed: bool) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let (x, y) = *points.first()?;
    pb.move_to(x as f32, y as f32);
    for &(x, y) in &points[1..] {
        pb.line_to(x as f32, y as f32);
    }
    if closed {
        pb.close();
    }
    pb.finish()
}

/// How far along a polyline each of its points is.
pub fn lengths(points: &[(f64, f64)]) -> Vec<f64> {
    let mut out = vec![0.0];
    for w in points.windows(2) {
        out.push(out[out.len() - 1] + (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1));
    }
    out
}

/// draw.point_at: the point `distance` along a polyline (held at its ends).
pub fn point_at(points: &[(f64, f64)], run: &[f64], distance: f64) -> (f64, f64) {
    let d = distance.clamp(0.0, run[run.len() - 1]);
    let i = run.partition_point(|&r| r < d).clamp(1, run.len() - 1);
    let (a, b, seg) = (points[i - 1], points[i], run[i] - run[i - 1]);
    let k = if seg == 0.0 { 0.0 } else { (d - run[i - 1]) / seg };
    (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
}

/// light.picture: straight colour per pixel and alpha, both 0..1, as a premultiplied picture `w` by `h`.
pub fn picture(w: usize, h: usize, color: impl Fn(usize) -> [f32; 3], alpha: impl Fn(usize) -> f32) -> Option<Pixmap> {
    let mut px = Vec::with_capacity(w * h * 4);
    for i in 0..w * h {
        let a = alpha(i).clamp(0.0, 1.0);
        for ch in color(i) {
            px.push((ch.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8);
        }
        px.push((a * 255.0 + 0.5) as u8);
    }
    Pixmap::from_vec(px, IntSize::from_wh(w as u32, h as u32)?)
}

/// A picture `side` by `side` device pixels drawn by `draw` on a canvas of `logical` points at `ratio` (a lead).
pub fn drawn(logical: f64, ratio: f32, draw: impl FnOnce(&mut Canvas)) -> Pixmap {
    let n = logical.round().max(1.0) as i32;
    let mut c = Canvas::new(n, n, ratio);
    draw(&mut c);
    c.pixmap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_along_the_rounded_outline_goes_clockwise_from_the_left_sides_top() {
        let r = RectF::new(0.0, 0.0, 100.0, 40.0);
        let start = along_rounded(r, 10.0, 0.0);
        assert!(start.0.abs() < 1e-6 && (start.1 - 10.0).abs() < 1e-6, "{start:?}");
        // a fifth of the way round: on the top edge, heading right
        let top = along_rounded(r, 10.0, 0.2);
        assert!(top.1.abs() < 0.5 && top.0 > 10.0, "{top:?}");
        let half = along_rounded(r, 10.0, 0.5);
        assert!(half.0 > 89.5, "the right side by half way: {half:?}");
    }

    #[test]
    fn a_soft_dot_and_a_star_draw_and_a_made_picture_is_kept() {
        let mut c = Canvas::new(40, 40, 1.5);
        soft_dot(&mut c, 20.0, 20.0, 10.0, "#ffffff", 0.8);
        star(&mut c, 20.0, 20.0, 8.0, "#ffffff", 1.0, 0.12);
        assert!(c.pixmap.pixels().iter().filter(|p| p.alpha() > 0).count() > 300);
        let made = Made::default();
        let mut calls = 0;
        for _ in 0..3 {
            made.get("a".into(), || {
                calls += 1;
                Pixmap::new(2, 2)
            });
        }
        assert_eq!(calls, 1);
    }
}
