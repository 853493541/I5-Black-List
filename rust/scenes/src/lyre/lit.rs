//! What goes beside a picture so it can be lit as it turns: the way its surface faces, or how far along its line each
//! pixel is; and pictures made soft, for what is near.

use super::img::{Map, Pic};
use super::raster::Pt;
use super::smooth;

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// The way each part of a picture faces (red across, green down, both 0.5 when flat), at half size. `round`: how far in
/// from its rim the surface curves, in the picture's pixels; `detail`: how much its own light and dark stand out.
pub fn facing(p: &Pic, round: f64, detail: f32) -> Pic {
    let (w, h) = ((p.w / 2).max(1), (p.h / 2).max(1));
    let (mut solid, mut tone) = (Map::new(w, h, 0.0), Map::new(w, h, 0.0));
    for y in 0..h {
        for x in 0..w {
            let px = p.px[(y * 2).min(p.h - 1) * p.w + (x * 2).min(p.w - 1)];
            // Shadows and halos round a thing are not the thing.
            solid.v[y * w + x] = ((f32::from(px[3]) / 255.0 - 0.5) * 2.0).max(0.0);
            tone.v[y * w + x] = (f32::from(px[0]) * 0.3 + f32::from(px[1]) * 0.6 + f32::from(px[2]) * 0.1) / 255.0;
        }
    }
    let (rim, tone) = (solid.blur(round / 2.0), tone.blur(1.0));
    let gain = round as f32 * 0.9;
    let high = Map { w, h, v: (0..w * h).map(|i| rim.v[i] * solid.v[i].sqrt() * gain + tone.v[i] * detail).collect() };
    let (gy, gx) = high.gradient();
    let px = (0..w * h)
        .map(|i| {
            let (x, y) = (-gx.v[i], -gy.v[i]);
            let n = (x * x + y * y + 1.0).sqrt();
            [byte(0.5 + 0.5 * x / n), byte(0.5 + 0.5 * y / n), 0, 255]
        })
        .collect();
    Pic { w, h, px }
}

/// How far along its line (0..1, red) the nearest part of the line is, at half size, for a picture with its corner at
/// (left, top) and `scale` pixels a point.
pub fn along(p: &Pic, line: &[Pt], left: f64, top: f64, scale: f64) -> Pic {
    let (w, h) = ((p.w / 2).max(1), (p.h / 2).max(1));
    let mut px = vec![[0u8, 0, 0, 255]; w * h];
    let step = (line.len() / 90).max(1);
    let pts: Vec<(f32, f32, f32)> = (0..line.len())
        .step_by(step)
        .map(|i| {
            (
                ((line[i][0] - left) * scale / 2.0) as f32,
                ((line[i][1] - top) * scale / 2.0) as f32,
                i as f32 / (line.len() - 1) as f32,
            )
        })
        .collect();
    for (i, o) in px.iter_mut().enumerate() {
        if p.px[(i / w * 2).min(p.h - 1) * p.w + (i % w * 2).min(p.w - 1)][3] == 0 {
            continue;
        }
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        // The two nearest marks, weighed, so the way along is smooth between them.
        let (mut sum, mut total, mut best) = (0f32, 0f32, f32::MAX);
        for &(lx, ly, _) in &pts {
            best = best.min((x - lx).powi(2) + (y - ly).powi(2));
        }
        for &(lx, ly, k) in &pts {
            let d = (x - lx).powi(2) + (y - ly).powi(2);
            if d <= best + 12.0 {
                let weight = 1.0 / (0.5 + d - best);
                sum += k * weight;
                total += weight;
            }
        }
        o[0] = byte(sum / total);
    }
    Pic { w, h, px }
}

/// The picture out of focus.
pub fn soft(p: &Pic, sigma: f64) -> Pic {
    let mut out = p.clone();
    for c in 0..4 {
        let one = Map { w: p.w, h: p.h, v: p.px.iter().map(|q| f32::from(q[c])).collect() }.blur(sigma);
        for (o, v) in out.px.iter_mut().zip(&one.v) {
            o[c] = (v + 0.5) as u8;
        }
    }
    out
}

/// The picture fading out within `margin` (a share of its size) of its edges, so a halo cut off there does not show it.
pub fn feathered(mut p: Pic, margin: f64) -> Pic {
    let ramp = |i: usize, n: usize| smooth(0.0, margin, (i.min(n - 1 - i) as f64 + 0.5) / n as f64) as f32;
    let across: Vec<f32> = (0..p.w).map(|x| ramp(x, p.w)).collect();
    for (y, row) in p.px.chunks_mut(p.w).enumerate() {
        let down = ramp(y, p.h);
        for (q, k) in row.iter_mut().zip(&across) {
            *q = q.map(|c| (f32::from(c) * k * down + 0.5) as u8);
        }
    }
    p
}
