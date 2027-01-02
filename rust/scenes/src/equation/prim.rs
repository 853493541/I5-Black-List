//! A frame as a list of shapes the shader fills pixel by pixel, from back to front, over the lobby and
//! the paper. Colors are straight, with their alpha beside them; the shader premultiplies.

use bytemuck::{Pod, Zeroable};

use super::atlas::Tile;
use crate::draw::{hex, Pt};

pub const GLOW: u32 = 0;
pub const DISC: u32 = 1;
pub const STROKE: u32 = 2;
pub const RING: u32 = 3;
pub const WRITE: u32 = 4;
pub const TRACE: u32 = 5;
pub const GLASS: u32 = 6;
pub const SYMBOL: u32 = 7;
pub const LIGHT: u32 = 8;
pub const HALO: u32 = 9;

/// One shape as the shader reads it (std430: 112 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Prim {
    /// The shape; the rest unused.
    pub kind: [u32; 4],
    pub bbox: [f32; 4],
    pub s0: [f32; 4],
    pub s1: [f32; 4],
    pub s2: [f32; 4],
    pub c0: [f32; 4],
    pub c1: [f32; 4],
}

/// What every pixel of a frame may need to know.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Globals {
    /// Width, height, the scene's unit, how much of the paper is laid on.
    pub size: [f32; 4],
    /// The heart's middle, how brightly it shines, seconds in.
    pub heart: [f32; 4],
    /// The button, its face left alone: x, y, w, h.
    pub button: [f32; 4],
    /// The line of 准备就绪 over it: x, y, w, h.
    pub ready: [f32; 4],
    /// The board's grain in the atlas (x, y), and where this play's chalk starts on it.
    pub grain: [f32; 4],
}

#[derive(Default)]
pub struct Frame {
    pub prims: Vec<Prim>,
    pub points: Vec<[f32; 2]>,
    /// Every alpha is multiplied by it.
    pub opacity: f64,
    pub globals: Globals,
}

/// A line's core and the glow round it: half the core's width, its color and alpha, the glow's reach and alpha.
#[derive(Clone, Copy)]
pub struct Pen {
    pub half: f64,
    pub color: &'static str,
    pub alpha: f64,
    pub reach: f64,
    pub glow: &'static str,
    pub shine: f64,
}

pub fn f4(a: f64, b: f64, c: f64, d: f64) -> [f32; 4] {
    [a as f32, b as f32, c as f32, d as f32]
}

fn rgba(color: &str, alpha: f64) -> [f32; 4] {
    let c = hex(color);
    [c[0], c[1], c[2], alpha as f32]
}

impl Frame {
    pub fn new(globals: Globals) -> Self {
        Self { opacity: 1.0, globals, ..Self::default() }
    }

    fn faded(&self, color: &str, alpha: f64) -> [f32; 4] {
        rgba(color, alpha.clamp(0.0, 1.0) * self.opacity)
    }

    fn push(&mut self, kind: u32, b: [f64; 4], prim: Prim) {
        self.prims.push(Prim { kind: [kind, 0, 0, 0], bbox: f4(b[0], b[1], b[2], b[3]), ..prim });
    }

    /// A round glow, bright core, soft edge.
    pub fn glow(&mut self, at: Pt, r: f64, color: &str, alpha: f64) {
        if alpha * self.opacity <= 0.004 || r <= 0.2 {
            return;
        }
        let c0 = self.faded(color, alpha);
        self.push(
            GLOW,
            [at[0] - r, at[1] - r, at[0] + r, at[1] + r],
            Prim { s0: f4(at[0], at[1], r, 0.0), c0, ..Prim::default() },
        );
    }

    /// A speck: a disc whose outer `soft` share fades out.
    pub fn disc(&mut self, at: Pt, r: f64, soft: f64, color: &str, alpha: f64) {
        if alpha * self.opacity <= 0.004 {
            return;
        }
        let (c0, o) = (self.faded(color, alpha), r + 1.0);
        self.push(
            DISC,
            [at[0] - o, at[1] - o, at[0] + o, at[1] + o],
            Prim { s0: f4(at[0], at[1], r, soft), c0, ..Prim::default() },
        );
    }

    /// A chalk line through the points, round at its ends.
    pub fn stroke(&mut self, points: &[Pt], pen: Pen) {
        if points.len() < 2 || pen.alpha <= 0.004 {
            return;
        }
        let offset = self.points.len();
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for p in points {
            self.points.push([p[0] as f32, p[1] as f32]);
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
        let o = pen.reach.max(pen.half + 1.0);
        let prim = Prim {
            s0: f4(offset as f64, points.len() as f64, pen.half, pen.reach),
            c0: self.faded(pen.color, pen.alpha),
            c1: self.faded(pen.glow, pen.shine),
            ..Prim::default()
        };
        self.push(STROKE, [b[0] - o, b[1] - o, b[2] + o, b[3] + o], prim);
    }

    /// The point of light where chalk meets the board: small and soft.
    pub fn nib(&mut self, at: Pt, u: f64, color: &str, held: f64) {
        self.glow(at, 11.0 * u, color, 0.42 * held);
        self.glow(at, 3.8 * u, "#fff6ee", 0.9 * held);
    }

    /// Dashes along a straight line, 4 pen widths long, 3 apart.
    pub fn dashed(&mut self, a: Pt, b: Pt, pen: Pen) {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let at = |d: f64| [a[0] + (b[0] - a[0]) * d / len, a[1] + (b[1] - a[1]) * d / len];
        let mut d = 0.0;
        while d < len {
            self.stroke(&[at(d), at((d + 8.0 * pen.half).min(len))], pen);
            d += 14.0 * pen.half.max(0.2);
        }
    }

    /// A circle in chalk.
    pub fn ring(&mut self, c: Pt, r: f64, pen: Pen) {
        let o = r + pen.reach.max(pen.half + 1.0);
        let prim = Prim {
            s0: f4(c[0], c[1], r, pen.half),
            s1: f4(pen.reach, 0.0, 0.0, 0.0),
            c0: self.faded(pen.color, pen.alpha),
            c1: self.faded(pen.glow, pen.shine),
            ..Prim::default()
        };
        self.push(RING, [c[0] - o, c[1] - o, c[0] + o, c[1] + o], prim);
    }

    /// A picture from the atlas laid over `rect` as `kind` shades it: `how` its settings, two colors with their alphas.
    pub fn tile(&mut self, kind: u32, tile: Tile, rect: [f64; 4], how: [f64; 4], colors: [(&str, f64); 2]) {
        let prim = Prim {
            s0: f4(rect[0], rect[1], rect[2], rect[3]),
            s1: f4(tile.x, tile.y, tile.w, tile.h),
            s2: f4(how[0], how[1], how[2], how[3]),
            c0: self.faded(colors[0].0, colors[0].1),
            c1: rgba(colors[1].0, colors[1].1),
            ..Prim::default()
        };
        self.push(kind, [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]], prim);
    }

    /// The heart's light on the paper over the box x0, y0, x1, y1, as far as `reach` from it.
    pub fn light(&mut self, b: [f64; 4], reach: f64, color: &str, alpha: f64) {
        if alpha * self.opacity > 0.004 {
            let c0 = self.faded(color, alpha);
            self.push(LIGHT, b, Prim { s0: f4(reach, 0.0, 0.0, 0.0), c0, ..Prim::default() });
        }
    }
}
