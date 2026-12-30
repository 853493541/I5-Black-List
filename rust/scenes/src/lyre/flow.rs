//! What the wind is drawn from: a tile of noise that repeats both ways, the parts of the screen the wind is in, and the
//! places along the way round the frame.

use super::img::Pic;
use super::npr::Pcg64;
use super::Geo;
use std::f64::consts::PI;

pub const TILE: (usize, usize) = (512, 256);
/// The air turns the frame's corners on this radius (design points).
pub const TURN: f64 = 200.0;

/// Value noise that repeats: `cells` across the tile, each octave twice as fine and half as strong.
fn tile(cells: (usize, usize), octaves: usize, rnd: &mut Pcg64) -> Vec<f32> {
    let (w, h) = TILE;
    let mut out = vec![0f32; w * h];
    let (mut amp, mut total) = (1f32, 0f32);
    for o in 0..octaves {
        let (cx, cy) = (cells.0 << o, cells.1 << o);
        let grid = rnd.f32s(cx * cy);
        let split = |i: usize, n: usize, c: usize| {
            let f = i as f32 * c as f32 / n as f32;
            let k = f as usize;
            let s = f - k as f32;
            (k % c, (k + 1) % c, s * s * (3.0 - 2.0 * s))
        };
        let xs: Vec<_> = (0..w).map(|x| split(x, w, cx)).collect();
        for y in 0..h {
            let (y0, y1, sy) = split(y, h, cy);
            for (x, &(x0, x1, sx)) in xs.iter().enumerate() {
                let row = |r: usize| grid[r * cx + x0] * (1.0 - sx) + grid[r * cx + x1] * sx;
                out[y * w + x] += (row(y0) * (1.0 - sy) + row(y1) * sy) * amp;
            }
        }
        total += amp;
        amp *= 0.5;
    }
    out.iter().map(|v| v / total).collect()
}

/// The noise: long streaks, slow clouds, thin wisps, mist.
pub fn noise() -> Pic {
    let mut rnd = Pcg64::new(23u64);
    let streak = tile((5, 24), 3, &mut rnd);
    let cloud = tile((6, 2), 2, &mut rnd);
    let (fine, thick) = (tile((4, 40), 2, &mut rnd), tile((9, 5), 2, &mut rnd));
    let mist = tile((11, 3), 4, &mut rnd);
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let wide = |v: f32| q((v - 0.5) * 1.5 + 0.5);
    let px = (0..TILE.0 * TILE.1)
        .map(|i| {
            // Wisps: only the brightest of long fine streaks, and in places only.
            let line = ((fine[i] - 0.56) * 3.6).clamp(0.0, 1.0);
            let wisp = line * ((thick[i] - 0.40) * 3.2).clamp(0.0, 1.0);
            [wide(streak[i]), wide(cloud[i]), q(wisp), wide(mist[i])]
        })
        .collect();
    Pic { w: TILE.0, h: TILE.1, px }
}

/// Where the green air is: left, top, right, bottom of each part, none over the button's gap.
pub fn air_parts(g: &Geo) -> Vec<[f64; 4]> {
    let (w, h, u) = (g.width, g.height, g.u);
    let [gl, _, gw, _] = g.gap;
    let (top, left, right, low) = (190.0 * u, 190.0 * u, w - 112.0 * u, h - 122.0 * u);
    let all = [
        [0.0, 0.0, w, top],
        [0.0, top, left, h],
        [right, top, w, h],
        [left, low, gl.min(right), h],
        [(gl + gw).max(left), low, right, h],
        [left, top, 372.0 * u, 274.0 * u],
    ];
    all.into_iter().filter(|r| r[2] > r[0] && r[3] > r[1]).collect()
}

/// Where the current is, the same way.
pub fn current_parts(g: &Geo) -> Vec<[f64; 4]> {
    let (w, h, d) = (g.width, g.height, 42.0 * g.u);
    let [gl, _, gw, _] = g.gap;
    let all = [[0.0, 0.0, w, d], [0.0, d, d, h], [w - d, d, w, h], [d, h - d, gl, h], [gl + gw, h - d, w - d, h]];
    all.into_iter().filter(|r| r[2] > r[0] && r[3] > r[1]).collect()
}

/// The way round at a distance `inset` from the edge's own line: a rounded frame turning on `TURN`.
pub struct Way {
    pub length: f64,
    w: f64,
    h: f64,
    r: f64,
}

impl Way {
    pub fn new(g: &Geo) -> Self {
        let r = TURN * g.u;
        Self { length: 2.0 * (g.width + g.height) - 8.0 * r + 2.0 * PI * r, w: g.width, h: g.height, r }
    }

    /// The point s along (from the top-left corner's end, clockwise) and n in from the edge.
    pub fn at(&self, s: f64, n: f64) -> [f64; 2] {
        let (w, h, r) = (self.w, self.h, self.r);
        let (across, down, turn) = (w - 2.0 * r, h - 2.0 * r, r * PI / 2.0);
        let mut s = s.rem_euclid(self.length);
        let bent = |cx: f64, cy: f64, from: f64, s: f64| {
            let a = from + s / r;
            [cx + (r - n) * a.cos(), cy + (r - n) * a.sin()]
        };
        for (straight, line, corner) in [
            (across, 0, (w - r, r, -PI / 2.0)),
            (down, 1, (w - r, h - r, 0.0)),
            (across, 2, (r, h - r, PI / 2.0)),
            (down, 3, (r, r, PI)),
        ] {
            if s < straight {
                return match line {
                    0 => [r + s, n],
                    1 => [w - n, r + s],
                    2 => [w - r - s, h - n],
                    _ => [n, h - r - s],
                };
            }
            s -= straight;
            if s < turn {
                return bent(corner.0, corner.1, corner.2, s);
            }
            s -= turn;
        }
        [r, n]
    }

    /// How far round (0..1) the point is, near enough to time a gust by.
    pub fn share(&self, p: [f64; 2]) -> f64 {
        let (w, h) = (self.w, self.h);
        let [x, y] = p;
        let half = w + h;
        let edges = [(y, x), (w - x, w + y), (h - y, half + w - x), (x, half + w + h - y)];
        let best = edges.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0.0, |e| e.1);
        best / (2.0 * half)
    }
}
