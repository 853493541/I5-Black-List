//! Shapes Qt would build with path booleans (united, subtracted, intersected) for the 嘉宾 marks, made here from
//! coverage instead: each part filled on a fine grid, the grids combined, and the result's outline traced back
//! into polygons (marching squares), so a sticker can shade the shape and a hand can ink its edge.

use std::collections::HashMap;

use super::pixels::{coverage, Shape};
use crate::draw::Pt;

/// A fine grid over a box of points: `k` samples to the point, `origin` its top left.
#[derive(Clone, Copy)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub k: f64,
    pub origin: Pt,
}

impl Grid {
    /// A grid over `rect` (x, y, w, h in points) about `samples` across its longer side, a little room round it.
    pub fn over(rect: [f64; 4], samples: f64) -> Self {
        let k = samples / rect[2].max(rect[3]).max(1e-6);
        let pad = 2.0 / k;
        let origin = [rect[0] - pad, rect[1] - pad];
        Self { w: ((rect[2] + 2.0 * pad) * k).ceil() as usize + 1, h: ((rect[3] + 2.0 * pad) * k).ceil() as usize + 1, k, origin }
    }

    /// How much of each sample's pixel the shape covers.
    pub fn fill(&self, shape: &Shape) -> Vec<f32> {
        let (k, o) = (self.k, self.origin);
        coverage(self.w, self.h, shape, &|p| [(p[0] - o[0]) * k, (p[1] - o[1]) * k]).v
    }

    /// The union of shapes.
    pub fn union(&self, shapes: &[&Shape]) -> Vec<f32> {
        let mut out = vec![0f32; self.w * self.h];
        for shape in shapes {
            for (o, v) in out.iter_mut().zip(self.fill(shape)) {
                *o = o.max(v);
            }
        }
        out
    }

    /// The outline of where `cover` is at least half: closed polygons in points, holes going the other way round.
    pub fn trace(&self, cover: &[f32]) -> Shape {
        let (w, h) = (self.w as i64, self.h as i64);
        let at = |x: i64, y: i64| if x < 0 || y < 0 || x >= w || y >= h { 0.0 } else { cover[(y * w + x) as usize] };
        let inside = |x: i64, y: i64| at(x, y) >= 0.5;
        // Where the outline crosses the edge from grid point a to grid point b (b right of or below a).
        let crossing = |a: (i64, i64), b: (i64, i64)| -> Pt {
            let (va, vb) = (f64::from(at(a.0, a.1)), f64::from(at(b.0, b.1)));
            let t = if (vb - va).abs() < 1e-9 { 0.5 } else { ((0.5 - va) / (vb - va)).clamp(0.0, 1.0) };
            let (x, y) = (a.0 as f64 + (b.0 - a.0) as f64 * t, a.1 as f64 + (b.1 - a.1) as f64 * t);
            [(x + 0.5) / self.k + self.origin[0], (y + 0.5) / self.k + self.origin[1]]
        };
        // An edge's key: its first grid point and whether it runs down (1) or across (0).
        let mut next: HashMap<(i64, i64, u8), (i64, i64, u8)> = HashMap::new();
        let mut point: HashMap<(i64, i64, u8), Pt> = HashMap::new();
        for y in -1..h {
            for x in -1..w {
                let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
                let edges = [(x, y, 0u8), (x + 1, y, 1u8), (x, y + 1, 0u8), (x, y, 1u8)];
                // Going round the cell clockwise: where it crosses the outline, and whether it goes out there.
                let mut found: Vec<((i64, i64, u8), bool)> = Vec::with_capacity(4);
                for i in 0..4 {
                    let (a, b) = (corners[i], corners[(i + 1) % 4]);
                    let (ia, ib) = (inside(a.0, a.1), inside(b.0, b.1));
                    if ia != ib {
                        let e = edges[i];
                        let (lo, hi) = if e.2 == 0 { ((e.0, e.1), (e.0 + 1, e.1)) } else { ((e.0, e.1), (e.0, e.1 + 1)) };
                        point.entry(e).or_insert_with(|| crossing(lo, hi));
                        found.push((e, ia));
                    }
                }
                let n = found.len();
                for j in 0..n {
                    if !found[j].1 {
                        next.insert(found[j].0, found[(j + 1) % n].0);
                    }
                }
            }
        }
        let mut out = Shape::new();
        let mut keys: Vec<_> = next.keys().copied().collect();
        keys.sort_unstable();
        let mut seen = std::collections::HashSet::new();
        for start in keys {
            if seen.contains(&start) {
                continue;
            }
            let mut poly = Vec::new();
            let mut e = start;
            while seen.insert(e) {
                poly.push(point[&e]);
                match next.get(&e) {
                    Some(&n) => e = n,
                    None => break,
                }
            }
            if poly.len() >= 3 {
                out.push((1.0, poly));
            }
        }
        out
    }
}

/// An ellipse as a polygon, `count` points round it, turned `turn` degrees about its middle.
pub fn ellipse(centre: Pt, rx: f64, ry: f64, turn: f64, count: usize) -> Shape {
    let (s, c) = turn.to_radians().sin_cos();
    let poly = (0..count)
        .map(|i| {
            let a = 2.0 * std::f64::consts::PI * i as f64 / count as f64;
            let (x, y) = (rx * a.cos(), ry * a.sin());
            [centre[0] + x * c - y * s, centre[1] + x * s + y * c]
        })
        .collect();
    vec![(1.0, poly)]
}

/// A rounded rectangle (QPainterPath.addRoundedRect) as a polygon; `reverse` goes the other way round.
pub fn rounded(rect: [f64; 4], r: f64, reverse: bool) -> Shape {
    let r = r.min(rect[2] / 2.0).min(rect[3] / 2.0).max(0.0);
    let (l, t, rt, b) = (rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]);
    let mut poly = Vec::new();
    for (cx, cy, from) in [(rt - r, t + r, -90.0f64), (rt - r, b - r, 0.0), (l + r, b - r, 90.0), (l + r, t + r, 180.0)] {
        for i in 0..=12 {
            let a = (from + 90.0 * f64::from(i) / 12.0).to_radians();
            poly.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    if reverse {
        poly.reverse();
    }
    vec![(1.0, poly)]
}

/// Each polygon's points moved: a QTransform's map.
pub fn mapped(shape: &Shape, f: impl Fn(Pt) -> Pt) -> Shape {
    shape.iter().map(|(s, poly)| (*s, poly.iter().map(|&p| f(p)).collect())).collect()
}

/// A shape's bounding box: x, y, w, h.
pub fn bounds(shape: &Shape) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (_, poly) in shape {
        for p in poly {
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
    }
    [b[0], b[1], b[2] - b[0], b[3] - b[1]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(shape: &Shape) -> f64 {
        shape
            .iter()
            .map(|(_, p)| {
                let n = p.len();
                (0..n).map(|i| p[i][0] * p[(i + 1) % n][1] - p[(i + 1) % n][0] * p[i][1]).sum::<f64>() / 2.0
            })
            .sum::<f64>()
            .abs()
    }

    #[test]
    fn a_traced_disc_with_a_bite_out_of_it_keeps_its_area_and_one_outline() {
        let disc = ellipse([0.0, 0.0], 10.0, 10.0, 0.0, 120);
        let grid = Grid::over(bounds(&disc), 200.0);
        let whole = grid.trace(&grid.fill(&disc));
        assert_eq!(whole.len(), 1);
        assert!((area(&whole) - std::f64::consts::PI * 100.0).abs() < 2.0, "{}", area(&whole));
        // A crescent: the disc less a disc over its top right, as _leaf_path is.
        let bite = ellipse([4.0, -4.0], 7.0, 7.0, 0.0, 120);
        let (a, b) = (grid.fill(&disc), grid.fill(&bite));
        let moon: Vec<f32> = a.iter().zip(&b).map(|(a, b)| a * (1.0 - b)).collect();
        let crescent = grid.trace(&moon);
        assert_eq!(crescent.len(), 1);
        assert!(area(&crescent) < area(&whole) * 0.75);
        // A ring traces as two outlines going opposite ways, and fills as a ring.
        let ring: Vec<f32> = a.iter().zip(grid.fill(&ellipse([0.0, 0.0], 5.0, 5.0, 0.0, 120))).map(|(a, b)| a * (1.0 - b)).collect();
        let traced = grid.trace(&ring);
        assert_eq!(traced.len(), 2);
        let refill = grid.fill(&traced);
        let middle = (grid.h / 2) * grid.w + grid.w / 2;
        assert!(refill[middle] < 0.01 && refill[(grid.h / 2) * grid.w + grid.w / 2 + (7.5 * grid.k) as usize] > 0.99);
    }
}
