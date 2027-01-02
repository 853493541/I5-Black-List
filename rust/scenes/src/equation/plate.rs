//! A drawing worked out once per pixel: how far each pixel is from its one traced line and when the nib
//! gets there, and the fine construction lines round it. The shader draws it in chalk as far as it has got.

use super::atlas::{Atlas, Tile};
use super::light::Image;
use super::text::{seg_dist, Shape};
use crate::draw::Pt;

/// The line's distance is kept this far out, in scene units (the shader's REACH).
pub const REACH: f64 = 14.0;

pub struct Plate {
    pub rect: [f64; 4],
    reach: f64,
    w: usize,
    h: usize,
    /// When the nib gets here, 0..1.
    when: Vec<f32>,
    /// Pixels from the traced line.
    off: Vec<f32>,
    guide: Vec<f32>,
    /// Whether there is a traced line; and without one, 1 where the guides are letters, which are whiter.
    traced: bool,
    white: Vec<f32>,
}

impl Plate {
    /// Over the whole pixels round x, y, w, h.
    pub fn new(rect: [f64; 4], u: f64) -> Self {
        let (x, y) = (rect[0].floor(), rect[1].floor());
        let (w, h) = ((rect[0] + rect[2]).ceil() - x, (rect[1] + rect[3]).ceil() - y);
        let (pw, ph) = (w as usize, h as usize);
        let reach = REACH * u;
        Self {
            rect: [x, y, w, h],
            reach,
            w: pw,
            h: ph,
            when: vec![0.0; pw * ph],
            off: vec![reach as f32; pw * ph],
            guide: vec![0.0; pw * ph],
            traced: false,
            white: vec![0.0; pw * ph],
        }
    }

    /// Calls `f` with each pixel's index and centre within `far` of the box round a and b.
    fn near(&self, a: Pt, b: Pt, far: f64, mut f: impl FnMut(usize, Pt)) {
        let [x0, y0, w, h] = self.rect;
        let span = |lo: f64, hi: f64, from: f64, n: f64| {
            ((lo - far - from).clamp(0.0, n) as usize, (hi + far - from).ceil().clamp(0.0, n) as usize)
        };
        let (left, right) = span(a[0].min(b[0]), a[0].max(b[0]), x0, w);
        let (top, bottom) = span(a[1].min(b[1]), a[1].max(b[1]), y0, h);
        for y in top..bottom {
            for x in left..right {
                f(y * self.w + x, [x0 + x as f64 + 0.5, y0 + y as f64 + 0.5]);
            }
        }
    }

    /// The traced line: points and when the nib is at each.
    pub fn trace(&mut self, points: &[(Pt, f64)]) {
        self.traced = true;
        let (mut off, mut when) = (std::mem::take(&mut self.off), std::mem::take(&mut self.when));
        for s in points.windows(2) {
            let ((a, ta), (b, tb)) = (s[0], s[1]);
            let ab = [b[0] - a[0], b[1] - a[1]];
            let len = (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-12);
            self.near(a, b, self.reach, |i, p| {
                let ap = [p[0] - a[0], p[1] - a[1]];
                let k = ((ap[0] * ab[0] + ap[1] * ab[1]) / len).clamp(0.0, 1.0);
                let (dx, dy) = (ap[0] - ab[0] * k, ap[1] - ab[1] * k);
                let d = (dx * dx + dy * dy).sqrt() as f32;
                if d < off[i] {
                    off[i] = d;
                    when[i] = (ta + (tb - ta) * k) as f32;
                }
            });
        }
        (self.off, self.when) = (off, when);
    }

    fn lay(&mut self, i: usize, cover: f64, when: f64) {
        if cover as f32 > self.guide[i] {
            self.guide[i] = cover as f32;
            if self.off[i] >= self.reach as f32 {
                self.when[i] = when as f32;
            }
        }
    }

    /// A construction line `wide` across, drawn from `when.0` to `when.1`.
    pub fn line(&mut self, a: Pt, b: Pt, wide: f64, alpha: f64, when: (f64, f64)) {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
        if a[0] == b[0] || a[1] == b[1] {
            return self.rule(a, b, wide, alpha, when);
        }
        let mut hits = Vec::new();
        self.near(a, b, wide + 1.0, |i, p| {
            let cover = thin(seg_dist(p, a, b), wide) * alpha;
            hits.push((i, cover, when.0 + (when.1 - when.0) * ((p[0] - a[0]).hypot(p[1] - a[1]) / len).min(1.0)));
        });
        hits.into_iter().for_each(|(i, cover, when)| self.lay(i, cover, when));
    }

    /// A line along an axis, on whole pixels: even and sharp wherever it lies.
    fn rule(&mut self, a: Pt, b: Pt, wide: f64, alpha: f64, when: (f64, f64)) {
        let solid = wide.round().max(1.0);
        let across = usize::from(a[1] == b[1]);
        let along = 1 - across;
        let edge = (a[across] - self.rect[across] - solid / 2.0).round() as i64;
        let (lo, hi) = (a[along].min(b[along]) - self.rect[along], a[along].max(b[along]) - self.rect[along]);
        let size = [self.w as i64, self.h as i64];
        for i in lo.floor() as i64..hi.ceil() as i64 {
            let cover = (i as f64 + 1.0).min(hi) - (i as f64).max(lo);
            let far = (i as f64 + 0.5 - (a[along] - self.rect[along])).abs() / (hi - lo).max(1e-9);
            for j in edge..edge + solid as i64 {
                let (x, y) = if across == 0 { (j, i) } else { (i, j) };
                if (0..size[0]).contains(&x) && (0..size[1]).contains(&y) {
                    let share = cover * alpha * (wide / solid).min(1.0);
                    self.lay(y as usize * self.w + x as usize, share, when.0 + (when.1 - when.0) * far.min(1.0));
                }
            }
        }
    }

    pub fn ring(&mut self, c: Pt, r: f64, wide: f64, alpha: f64) {
        let mut hits = Vec::new();
        self.near(c, c, r + wide + 1.0, |i, p| hits.push((i, thin(((p[0] - c[0]).hypot(p[1] - c[1]) - r).abs(), wide) * alpha)));
        hits.into_iter().for_each(|(i, cover)| self.lay(i, cover, 0.0));
    }

    /// Letters set in the drawing, there from `when` on.
    pub fn letters(&mut self, shape: &Shape, alpha: f64, when: f64) {
        self.shape(shape, alpha, when, true);
    }

    /// Any filled shape; `white` as the letters are.
    pub fn shape(&mut self, shape: &Shape, alpha: f64, when: f64, white: bool) {
        for (i, c) in shape.raster(self.rect[0], self.rect[1], self.w, self.h, 1.0).into_iter().enumerate() {
            if white && f64::from(c) * alpha > f64::from(self.guide[i]) {
                self.white[i] = 1.0;
            }
            self.lay(i, f64::from(c) * alpha, when);
        }
    }

    pub fn done(self, atlas: &mut Atlas) -> (Tile, [f64; 4]) {
        let mut rgba = Vec::with_capacity(self.w * self.h * 4);
        for i in 0..self.w * self.h {
            let when = (self.when[i].clamp(0.0, 1.0) * 65535.0) as u32;
            let off = if self.traced { self.off[i] / self.reach as f32 } else { self.white[i] } * 255.0 + 0.5;
            rgba.extend([(when >> 8) as u8, (when & 255) as u8, off as u8, (self.guide[i] * 255.0 + 0.5) as u8]);
        }
        (atlas.add(&Image { w: self.w, h: self.h, rgba }), self.rect)
    }
}

/// A line's cover at a distance; one thinner than a pixel is fainter instead.
fn thin(d: f64, wide: f64) -> f64 {
    if wide < 1.0 {
        (1.0 - d).clamp(0.0, 1.0) * wide
    } else {
        (wide / 2.0 + 0.5 - d).clamp(0.0, 1.0)
    }
}
