//! Every picture 竖琴清风 lays on, made once for a stage and all ahead of time, each with what it is lit or drawn in by.

use super::drift::{Kind, HERO, SLOTS};
use super::flow::{self, Way};
use super::img::Pic;
use super::wind::{self, Line, Placed};
use super::{birds, lit, lyre_art, sprites, Geo, LYRE_AT, LYRE_SCALE, SHARP, STARTS, U};

/// A picture in the store and the box it is laid on (left, top, right, bottom), for those laid on a box.
#[derive(Clone, Copy, Default)]
pub struct Laid {
    pub id: usize,
    pub rect: [f64; 4],
}

/// A line's picture: where it is laid, where it starts, and how far round the frame (0..1) and which way it hangs there.
#[derive(Clone, Copy, Default)]
pub struct Thread {
    pub laid: Laid,
    pub start: [f64; 2],
    pub share: f64,
    pub run: f64,
    pub nrm: [f64; 2],
}

pub type Sprig = ((f64, f64), (f64, f64), (f64, f64), f64, f64);

pub const RELEASED: [(f64, f64, f64, f64, u32); 2] = [(262.0, 66.0, -32.0, 38.0, 31), (346.0, 128.0, -12.0, 34.0, 32)];
pub const SPRIG: [Sprig; 3] = [
    ((60.0, 838.0), (40.0, 780.0), (72.0, 735.0), 30.0, -8.0),
    ((96.0, 842.0), (110.0, 790.0), (138.0, 768.0), 25.0, 14.0),
    ((34.0, 840.0), (20.0, 805.0), (30.0, 772.0), 21.0, -24.0),
];
pub const BUDS: [Sprig; 2] =
    [((76.0, 840.0), (92.0, 760.0), (110.0, 722.0), 15.0, 18.0), ((48.0, 842.0), (60.0, 800.0), (160.0, 815.0), 13.0, 50.0)];
/// What is near is made at half the sharpness: it is out of focus anyway.
pub const NEAR_SHARP: f64 = 0.5;

pub struct Art {
    pub g: Geo,
    pub scale: f64,
    pub store: Vec<Pic>,
    /// Beside each picture: the way its surface faces, or how far along its line each pixel is.
    pub beside: Vec<Option<Pic>>,
    pub noise: Pic,
    pub way: Way,
    pub lyre_at: [f64; 2],
    pub pt: f64,
    /// The current's length, and its strands' lines.
    pub round: f64,
    pub route: Vec<[f64; 2]>,
    pub run: Vec<f64>,
    pub strands: Vec<Line>,
    pub strand_pics: Vec<Thread>,
    pub peels: Vec<Thread>,
    /// The two curls the flyer lands by, then the two of the rising air.
    pub curls: Vec<Thread>,
    pub stalks: Laid,
    pub lyre: usize,
    pub aura: usize,
    pub string: usize,
    pub cecilia: Vec<usize>,
    pub bud: Vec<usize>,
    pub hero: Vec<[usize; 2]>,
    pub released: Vec<usize>,
    pub released_leaf: [usize; 2],
    /// For each of `SLOTS`: its picture, or a leaf's two sides.
    pub slots: Vec<[usize; 2]>,
    /// flyer, flyer_blink, wing, perch, perch_blink, lily, lily_blink.
    pub birds: [usize; 7],
}

impl Art {
    pub fn lyre_pt(&self, x: f64, y: f64, angle: f64, rise: f64) -> [f64; 2] {
        let r = angle.to_radians();
        let (x, y) = (x * self.pt, y * self.pt);
        [self.lyre_at[0] + x * r.cos() - y * r.sin(), self.lyre_at[1] + rise + x * r.sin() + y * r.cos()]
    }

    fn add(&mut self, p: Pic, beside: Option<Pic>) -> usize {
        self.store.push(p);
        self.beside.push(beside);
        self.store.len() - 1
    }

    /// A picture that is lit as it turns.
    fn add_lit(&mut self, p: Pic, round: f64, detail: f32) -> usize {
        let beside = lit::facing(&p, round, detail);
        self.add(p, Some(beside))
    }

    fn add_line(&mut self, p: Placed, line: &[[f64; 2]], scale: f64) -> Thread {
        let beside = lit::along(&p.pic, line, p.left, p.top, scale);
        let rect = [p.left, p.top, p.right, p.bottom];
        let laid = Laid { id: self.add(p.pic, Some(beside)), rect };
        Thread { laid, start: line[0], share: self.way.share(line[0]), ..Default::default() }
    }

    /// Every picture for a stage at scale pixels a point.
    pub fn new(g: Geo, scale: f64) -> Result<Self, String> {
        let u = g.u;
        let lyre_at = g.at(LYRE_AT.0, LYRE_AT.1, false);
        let pt = U * LYRE_SCALE * u;
        let route = wind::route(g.width, g.height, 14.0 * u, 44.0 * u);
        let run = wind::arclen(&route);
        let nrm = wind::normals(&route);
        let mut art = Art {
            g,
            scale,
            store: Vec::new(),
            beside: Vec::new(),
            noise: flow::noise(),
            way: Way::new(&g),
            lyre_at,
            pt,
            round: run[run.len() - 1],
            route,
            run,
            strands: Vec::new(),
            strand_pics: Vec::new(),
            peels: Vec::new(),
            curls: Vec::new(),
            stalks: Laid::default(),
            lyre: 0,
            aura: 0,
            string: 0,
            cecilia: Vec::new(),
            bud: Vec::new(),
            hero: Vec::new(),
            released: Vec::new(),
            released_leaf: [0; 2],
            slots: Vec::new(),
            birds: [0; 7],
        };
        let still = super::angle(super::STILL);
        let xy = |x: f64, y: f64| g.at(x, y, false);
        let lp = |x: f64, y: f64| art.lyre_pt(x, y, still, 0.0);
        let ends = [
            [lp(STARTS[0].0, STARTS[0].1), lp(95.0, -150.0), xy(250.0, 30.0), xy(350.0, 15.0)],
            [lp(STARTS[1].0, STARTS[1].1), lp(115.0, -110.0), xy(262.0, 72.0), xy(310.0, 62.0)],
            [lp(STARTS[2].0, STARTS[2].1), lp(110.0, -80.0), xy(268.0, 122.0), xy(302.0, 110.0)],
        ];
        art.strands = wind::strand_lines(ends, u);
        let d = u * scale;
        let ss = 2.0 * d;
        for k in 0..3 {
            let line = art.strands[k].0.clone();
            let p = wind::strokes_image(&art.strands[k..=k], scale, d);
            let thread = art.add_line(p, &line, scale);
            art.strand_pics.push(thread);
        }
        for (p, line, i, run) in wind::peels(&g, &art.route, &art.run, &nrm, scale) {
            let mut thread = art.add_line(p, &line, scale);
            (thread.run, thread.nrm) = (run, nrm[i]);
            art.peels.push(thread);
        }
        for (p, line) in wind::curls(&g, scale) {
            let thread = art.add_line(p, &line, scale);
            art.curls.push(thread);
        }
        let ppr = SHARP * pt * scale;
        art.lyre = art.add_lit(lit::feathered(lyre_art::lyre_image(super::LEAN, ppr, true), 0.13), 5.0 * ppr, 5.0);
        art.aura = art.add(lit::feathered(lyre_art::aura(ppr), 0.13), None);
        art.string = art.add(lyre_art::string_glow(ppr), None);
        for (k, s) in SPRIG.iter().enumerate() {
            let id = art.add_lit(sprites::cecilia(s.3 * 0.72, s.4, 40 + k as u32, ss), 3.0 * ss, 3.0);
            art.cecilia.push(id);
        }
        for s in BUDS {
            let id = art.add_lit(sprites::bud(s.3 * 1.7, s.4, ss), 3.0 * ss, 2.0);
            art.bud.push(id);
        }
        for (k, (_, _, r, a, _, ember)) in HERO.into_iter().enumerate() {
            let ids = art.leaf(r, a, ember, k as u64 + 1, ss, false);
            art.hero.push(ids);
        }
        for (_, _, a, length, seed) in RELEASED {
            let id = art.feather(length, a, seed, ss, false);
            art.released.push(id);
        }
        art.released_leaf = art.leaf(22.0, 30.0, true, 33, ss, false);
        let seed = art.add(sprites::seed(18.0, ss), None);
        for (k, s) in SLOTS.iter().enumerate() {
            let near = s.near >= 1.0;
            let sharp = if near { ss * NEAR_SHARP } else { ss };
            let ids = match s.kind {
                Kind::Feather => [art.feather(s.size, s.angle, k as u32 + 1, sharp, near); 2],
                Kind::Leaf | Kind::Ember => art.leaf(s.size, s.angle, s.kind == Kind::Ember, 10 + k as u64, sharp, near),
                Kind::Seed => [seed; 2],
            };
            art.slots.push(ids);
        }
        let wides = [
            ("flyer", 47.0),
            ("flyer_blink", 47.0),
            ("wing", 47.0),
            ("perch", 57.0),
            ("perch_blink", 57.0),
            ("lily", 70.0),
            ("lily_blink", 70.0),
        ];
        for (k, (name, wide)) in wides.into_iter().enumerate() {
            let pic = birds::bird(name, wide * ss)?;
            art.birds[k] = art.add_lit(pic, if name == "wing" { 5.0 } else { 11.0 } * ss, 0.6);
        }
        let curves: Vec<[(f64, f64); 3]> = SPRIG.iter().chain(BUDS.iter()).map(|s| [s.0, s.1, s.2]).collect();
        let p = wind::stalks(&g, &curves);
        let rect = [p.left, p.top, p.right, p.bottom];
        art.stalks = Laid { id: art.add(p.pic, None), rect };
        Ok(art)
    }

    fn leaf(&mut self, r: f64, angle: f64, ember: bool, seed: u64, ss: f64, near: bool) -> [usize; 2] {
        sprites::maple_pair(r, angle, ember, seed, ss).map(|p| {
            let p = if near { lit::soft(&p, 1.3 * ss) } else { p };
            self.add_lit(p, 0.12 * r * ss, 3.0)
        })
    }

    fn feather(&mut self, length: f64, angle: f64, seed: u32, ss: f64, near: bool) -> usize {
        let p = sprites::feather(length, angle, seed, ss, 0.06);
        let p = if near { lit::soft(&p, 1.3 * ss) } else { p };
        self.add_lit(p, 0.07 * length * ss, 2.0)
    }
}
