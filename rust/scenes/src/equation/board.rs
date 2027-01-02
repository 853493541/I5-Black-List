//! The board the scene is chalked on: one square of grain, its edges meeting so it repeats, worked out once.
//! Red: the tooth the chalk catches on. Green: slow unevenness. Blue: the paper's pulp. Alpha: a stroke's streaks.

use super::atlas::{Atlas, Tile};
use super::light::Image;
use super::play_times::{roll, smooth};

/// The shader reads it with `& 255`.
const N: usize = 256;

pub fn grain(atlas: &mut Atlas) -> Tile {
    let noise = |ask: u32| (0..N * N).map(move |i| roll(9, i, ask) as f32).collect::<Vec<_>>();
    let raw = noise(11);
    let round = drag(&drag(&raw, 1, true), 1, false);
    let tooth: Vec<f32> =
        round.iter().zip(&raw).map(|(&r, &w)| (0.5 + (r - 0.5) * 2.1 + (w - 0.5) * 0.3).clamp(0.0, 1.0)).collect();
    let streak: Vec<f32> =
        drag(&drag(&noise(12), 7, true), 7, true).iter().map(|&v| (0.5 + (v - 0.5) * 4.0).clamp(0.0, 1.0)).collect();
    let (slow, fibre) = (slow(), fibres());
    let byte = |v: f32| (v * 255.0 + 0.5) as u8;
    let rgba = (0..N * N).flat_map(|i| [byte(tooth[i]), byte(slow[i]), byte(fibre[i]), byte(streak[i])]).collect();
    atlas.add(&Image { w: N, h: N, rgba })
}

/// The mean of r pixels either side along x (or y), round the edge.
fn drag(a: &[f32], r: usize, along: bool) -> Vec<f32> {
    let at = |x: usize, y: usize| if along { a[y * N + x % N] } else { a[(x % N) * N + y] };
    let mut out = vec![0.0; N * N];
    for y in 0..N {
        let mut sum: f32 = (0..=2 * r).map(|k| at(N - r + k, y)).sum();
        for x in 0..N {
            out[if along { y * N + x } else { x * N + y }] = sum / (2 * r + 1) as f32;
            sum += at(x + r + 1, y) - at(N + x - r, y);
        }
    }
    out
}

/// Four octaves of soft noise.
fn slow() -> Vec<f32> {
    let mut out = vec![0.0f64; N * N];
    for (octave, weight) in [(4usize, 0.46), (8, 0.28), (16, 0.17), (32, 0.09)] {
        let cell = N / octave;
        let knot = |x: usize, y: usize| roll(9, (y % octave) * octave + x % octave, 20 + octave as u32);
        for (i, v) in out.iter_mut().enumerate() {
            let (x, y) = (i % N, i / N);
            let (kx, ky) = (smooth((x % cell) as f64 / cell as f64), smooth((y % cell) as f64 / cell as f64));
            let (cx, cy) = (x / cell, y / cell);
            let row = |y: usize| knot(cx, y) * (1.0 - kx) + knot(cx + 1, y) * kx;
            *v += weight * (row(cy) * (1.0 - ky) + row(cy + 1) * ky);
        }
    }
    out.iter().map(|&v| (0.5 + (v - 0.5) * 1.9).clamp(0.0, 1.0) as f32).collect()
}

/// Felted pulp: very many short bent hairs over each other, pressed soft, so that none is seen alone.
fn fibres() -> Vec<f32> {
    let mut out = vec![0.0f32; N * N];
    for i in 0..3600 {
        let r = |ask: u32| roll(9, i, 40 + ask);
        let (mut x, mut y) = (r(0) * N as f64, r(1) * N as f64);
        let (mut turn, bend) = (r(2) * std::f64::consts::TAU, (r(3) - 0.5) * 0.07);
        let (steps, faint) = ((3.0 + 8.0 * r(4)) as usize, 0.35 + 0.65 * r(5));
        for k in 0..steps {
            let fade = (std::f64::consts::PI * (k as f64 + 0.5) / steps as f64).sin() * faint;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let part = (1.0 - (x.fract() - f64::from(dx)).abs()) * (1.0 - (y.fract() - f64::from(dy)).abs());
                let at = ((y as usize + dy as usize) % N) * N + (x as usize + dx as usize) % N;
                out[at] += (part * fade) as f32;
            }
            x = (x + turn.cos()).rem_euclid(N as f64);
            y = (y + turn.sin()).rem_euclid(N as f64);
            turn += bend;
        }
    }
    let soft = drag(&drag(&out, 1, true), 1, false);
    let mean = soft.iter().sum::<f32>() / soft.len() as f32;
    soft.iter().map(|&v| (0.5 + (v - mean) / mean * 0.45).clamp(0.0, 1.0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grain_repeats_without_a_seam() {
        let slow = slow();
        let step = |a: usize, b: usize| (0..N).map(|y| (slow[y * N + a] - slow[y * N + b]).abs()).fold(0.0, f32::max);
        assert!(step(N - 1, 0) < 0.12, "{}", step(N - 1, 0));
        let spread = slow.iter().fold((1.0f32, 0.0f32), |s, &v| (s.0.min(v), s.1.max(v)));
        assert!(spread.0 < 0.25 && spread.1 > 0.75, "{spread:?}");
    }
}
