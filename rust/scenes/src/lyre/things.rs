//! What sits on 竖琴清风's frame, laid on in `paint`: the cecilias, the lyre and its strands, the three birds, and what the
//! strings let go.

use super::acts::{chance, flight, pose, pull, Pose, Wings, FLYER, LILY, PERCHED};
use super::art::{Art, BUDS, RELEASED, SPRIG};
use super::drift::Adrift;
use super::paint::{mul, rot, sc, tr, Bent, Item, ID, P};
use super::score::{since_gust, PEAK, STRUMS};
use super::{
    bezier_at, birds, dip, ease_out, smooth, win, CORE, CX, CY, FLY, LIFT, NEST, PERCH, PINE, SHARP, STARTS, STILL, STRING_X,
    STRING_Y, STROKE, WAY_IN,
};
use crate::play::Play;
use std::f64::consts::PI;

impl P<'_> {
    /// A bird sitting with its feet on (x, y); the shut-eyed picture laid over it as it blinks.
    #[allow(clippy::too_many_arguments)]
    fn bird(&mut self, ids: [usize; 2], x: f64, y: f64, lean: f64, p: &Pose, face: [f64; 3], alpha: f64, px: f64) {
        if alpha <= 0.002 {
            return;
        }
        let pic = &self.art.store[ids[0]];
        let base = mul(mul(tr(x, y), rot(lean)), sc(p.wide / px, p.tall / px));
        let m = mul(base, tr(-(pic.w as f64) / 2.0, -(pic.h as f64)));
        let bent = Bent { face, turn: 0.075 * p.look, tilt: p.tilt.to_radians(), bend: 0.0 };
        self.items.push(Item::Bird { id: ids[0], m, alpha, bent });
        if p.shut > 0.0 {
            self.items.push(Item::Bird { id: ids[1], m, alpha: alpha * p.shut, bent });
        }
    }
    /// The flyer's two wings, behind its body.
    #[allow(clippy::too_many_arguments)]
    fn wings(&mut self, x: f64, y: f64, lean: f64, p: &Pose, w: &Wings, alpha: f64, px: f64) {
        if alpha <= 0.002 {
            return;
        }
        let (body, wing) = (&self.art.store[self.art.birds[0]], self.art.birds[2]);
        let (bw, bh) = (body.w as f64, body.h as f64);
        let (kx, ky) = (bw / birds::FRONT_SIZE.0, bh / birds::FRONT_SIZE.1);
        let ((rx, ry), (tx, ty)) = (birds::WING_ROOT, birds::WING_TIP);
        let along = ((tx - rx) * kx).atan2((ry - ty) * ky).to_degrees();
        let length = 1.0 - 0.25 * (PI / 2.0 * (w.down / STROKE).clamp(0.0, 1.0)).sin();
        for ((ax, ay), mirror) in [(birds::FRONT_RIGHT, 1.0), (birds::FRONT_LEFT, -1.0)] {
            let mut m = mul(mul(tr(x, y), rot(lean)), sc(p.wide / px, p.tall / px));
            m = mul(m, tr(ax * kx - bw / 2.0, ay * ky - bh));
            m = mul(m, sc(mirror, 1.0));
            m = mul(m, rot(w.down + along));
            m = mul(m, sc(w.reach, length * w.reach));
            m = mul(m, rot(-along));
            m = mul(m, tr(-rx * kx, -ry * ky));
            self.items.push(Item::Bird { id: wing, m, alpha, bent: Bent { bend: 0.34 * w.trail, ..Default::default() } });
        }
    }
}

/// The cecilias and the bird among them.
pub fn nest(p: &mut P, art: &Art, t: f64, play: Play, a: f64, px: f64) {
    let xy = |x: f64, y: f64| art.g.at(x, y, false);
    let u = art.g.u;
    let bent = dip(since_gust(t, 0.72), 0.14, 0.6);
    let nod = ((t - 1.3) * 1.6).sin() * 3.0 + 9.0 * bent;
    let m = p.laid(art.stalks, ID);
    p.items.push(Item::Pic { id: art.stalks.id, m, alpha: a });
    let s = pose(t, LILY, play);
    let [nx, ny] = xy(NEST.0, NEST.1);
    p.oval(nx + 3.0 * u, ny - 2.0 * u, 42.0 * u, 11.0 * u, PINE, 0.6 * a * (1.0 - 0.04 * s.up));
    p.bird([art.birds[5], art.birds[6]], nx, ny - s.up * u, s.lean, &s, [0.70, 0.50, 0.30], a, px);
    let flowers = SPRIG.iter().map(|s| (s.2, s.4)).zip(&art.cecilia).chain(BUDS.iter().map(|s| (s.2, s.4)).zip(&art.bud));
    for (k, ((at, turned), id)) in flowers.enumerate() {
        let [x, y] = xy(at.0 + 1.2 * bent, at.1);
        let (flat, side) = if k < SPRIG.len() { (0.82, if k % 2 == 1 { 1.0 } else { -1.0 }) } else { (1.0, 1.0) };
        p.place(*id, Adrift { x, y, angle: turned + nod * side, flip: flat, alpha: a, scale: 1.0 }, 1.0, px);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn lyre(p: &mut P, art: &Art, t: f64, ang: f64, st: &[f64; 7], flash: f64, fade: f64, light: bool) {
    let u = art.g.u;
    let come = smooth(0.03, 0.62, t);
    let (a, rise) = (come * fade, 12.0 * u * (1.0 - come));
    let ppr = SHARP * art.pt * art.scale;
    let base = mul(mul(tr(art.lyre_at[0], art.lyre_at[1] + rise), rot(ang)), sc(art.pt, art.pt));
    let ring: f64 = st.iter().sum::<f64>() / 7.0;
    let side = art.store[art.lyre].w as f64 / ppr;
    let square = mul(base, mul(tr(-side / 2.0, -side / 2.0), sc(1.0 / ppr, 1.0 / ppr)));
    let [mx, my] = art.lyre_pt(0.0, -45.0, ang, rise);
    if !light {
        // The strings' light in the air round them.
        p.oval(mx, my, 104.0 * u, 122.0 * u, "#9ff5e0", a * (0.10 * ring + 0.42 * flash));
    }
    p.items.push(Item::Pic { id: art.aura, m: square, alpha: a * (ring * 1.5).min(1.0) });
    p.lit(art.lyre, square, a, 0.8 + 1.4 * flash, 0.22 + 0.2 * flash);
    let rw = art.store[art.string].w as f64 / ppr;
    for (i, sx) in STRING_X.iter().enumerate() {
        if st[i] > 0.01 {
            let shiver = 0.9 * st[i] * (t * 71.0 + i as f64 * 1.9).sin();
            let wide = 1.0 + 0.9 * flash;
            let m = mul(base, mul(tr(sx - CX - rw * wide / 2.0 + shiver, STRING_Y.0 - CY - 4.0), sc(wide / ppr, 1.0 / ppr)));
            p.items.push(Item::Pic { id: art.string, m, alpha: a * st[i] });
        }
    }
    if flash > 0.02 {
        p.oval(mx, my + 6.0 * u, 34.0 * u, 58.0 * u, CORE, a * 0.75 * flash * flash);
        // The gem answers with a star.
        let [x, y] = art.lyre_pt(-3.0, 68.0, ang, rise);
        let k = a * flash;
        p.oval(x, y, 26.0 * u * k, 1.8 * u, CORE, k);
        p.oval(x, y, 1.8 * u, 26.0 * u * k, CORE, k);
        p.dot(x, y, 13.0 * u, "#9ff5e0", 0.7 * k);
    }
}

/// The three strands leaving the strings, a light running along them at every strum.
pub fn strands(p: &mut P, art: &Art, t: f64, ang: f64, st: &[f64; 7], fade: f64) {
    let u = art.g.u;
    let rise = 12.0 * u * (1.0 - smooth(0.03, 0.62, t));
    let last = STRUMS.iter().rev().find(|(when, _, _)| t >= *when).map_or(0.24, |s| s.0);
    let ring: f64 = st.iter().sum::<f64>() / 7.0;
    for (k, l) in art.strand_pics.iter().enumerate() {
        let sway = 1.1 * ((t - 1.3) * 1.3 + k as f64 * 1.4).sin() + 3.0 * dip(t - PEAK - 0.05, 0.12, 0.6);
        let turn = mul(mul(tr(l.start[0], l.start[1] + rise), rot(sway)), tr(-l.start[0], -l.start[1]));
        let shown = win(t, 0.24 + 0.05 * k as f64, 1.05 + 0.05 * k as f64) * 1.1;
        p.thread(l, turn, fade, shown, (t - last - 0.05 * k as f64) * 1.9, 1.0);
    }
    for (k, ((x, y), r)) in STARTS.iter().zip([16.0, 13.0, 11.0]).enumerate() {
        let [sx, sy] = art.lyre_pt(*x, *y, ang, rise);
        let on = smooth(0.0, 0.5, t - 0.2 - 0.05 * k as f64) * fade;
        p.dot(sx, sy, r * 2.1 * u, "#9ff5e0", (0.5 + 0.5 * ring) * on);
        p.dot(sx, sy, r * 0.9 * u, CORE, (0.3 + 0.6 * ring) * on);
    }
}

pub fn perched(p: &mut P, art: &Art, t: f64, ang: f64, play: Play, fade: f64, px: f64) {
    let u = art.g.u;
    let come = smooth(0.03, 0.62, t);
    let [x, y] = art.lyre_pt(PERCH.0, PERCH.1, ang, 12.0 * u * (1.0 - come));
    let s = pose(t, PERCHED, play);
    p.oval(x + 2.0 * u, y + 1.0 * u, 26.0 * u, 7.0 * u, PINE, 0.55 * come * fade * (1.0 - 0.04 * s.up));
    p.bird([art.birds[3], art.birds[4]], x, y - s.up * u, 0.35 * ang + 0.6 * s.lean, &s, [0.83, 0.45, 0.22], come * fade, px);
}

/// Two feathers and a leaf let go by the strings at the first strum.
pub fn released(p: &mut P, art: &Art, t: f64, ang: f64, play: Play, fade: f64, px: f64) {
    let (u, life) = (art.g.u, t - 1.3);
    let own = |c: u32| chance(play.seed, 4000 + c);
    let gone = 1.0 - fade;
    let kick = 1.0 - (-3.0 * (t - PEAK - 0.05).max(0.0)).exp();
    let places =
        [(RELEASED[0].0, RELEASED[0].1, RELEASED[0].2), (RELEASED[1].0, RELEASED[1].1, RELEASED[1].2), (326.0, 50.0, 30.0)];
    for (k, (x, y, a)) in places.into_iter().enumerate() {
        let (kf, c) = (k as f64, 8 * k as u32);
        let when = t - 0.94 - 0.07 * kf;
        let carry = ease_out(when / 0.85);
        let [sx, sy] = art.lyre_pt(STARTS[k % 2].0, STARTS[k % 2].1, ang, 0.0);
        let [mut tx, mut ty] = art.g.at(x + 12.0 * own(c), y + 6.0 * own(c + 1), false);
        tx += (5.0 * (life + kf).sin() + 8.0 * (t - STILL) + 52.0 * kick + 60.0 * gone * gone) * u;
        ty -= (3.0 * (life * 1.2 + kf).sin() + 2.0 * (t - STILL) + 12.0 * dip(t - PEAK - 0.05, 0.18, 0.6) + 14.0 * gone) * u;
        let arc = -16.0 * u * (PI * carry).sin();
        let mut d = Adrift {
            x: sx + (tx - sx) * carry,
            y: sy + (ty - sy) * carry + arc,
            angle: a,
            flip: 1.0,
            alpha: smooth(0.0, 0.25, when) * fade,
            scale: 1.0,
        };
        if k < 2 {
            d.angle += 8.0 * (life * 1.5 + kf * 2.0).sin() + 20.0 * own(c + 2) + 26.0 * dip(t - PEAK - 0.05, 0.14, 0.6)
                - 50.0 * (1.0 - carry);
            d.flip = 0.92 + 0.08 * (life * 1.2 + kf).cos();
            p.place(art.released[k], d, 1.0, px);
        } else {
            d.angle += life * 50.0 + 110.0 * kick;
            d.flip = super::flip(super::matched(0.7, 1.6, 0.6) + PI * own(c + 3) + 2.0 * kick, 1.6, life);
            p.tumble(art.released_leaf, d, px);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn flyer(p: &mut P, art: &Art, t: f64, play: Play, fade: f64, down: f64, xy: &dyn Fn(f64, f64) -> [f64; 2], px: f64) {
    if t <= FLY.0 {
        return;
    }
    let u = art.g.u;
    let own = |c: u32| chance(play.seed, 6000 + c);
    let mut way = WAY_IN;
    way[1].0 += 30.0 * own(0);
    way[1].1 += 14.0 * own(1);
    way[2].1 += 10.0 * own(2);
    let way = way.map(|(x, y)| xy(x, y));
    let (at, wings, landed) = flight(t);
    let [x, y] = bezier_at(&way, at);
    let seen = ease_out(win(t, FLY.0, FLY.0 + 0.18)) * fade;
    let k = win(t, FLY.0, FLY.1);
    let [nx, _] = bezier_at(&way, (at + 0.02).min(1.0));
    let mut s = pose(t, FLYER, play);
    // In the air it leans into its way, looks where it goes and rises on each stroke; down, the curl gives under it.
    let sits = smooth(0.0, 0.25, t - FLY.1);
    let toward = ((nx - x) / (2.0 * u)).clamp(-1.0, 1.0) * (1.0 - smooth(0.92, 1.0, k));
    let lifted = pull(&wings, k);
    let size = 0.86 + 0.14 * smooth(0.75, 1.0, k);
    s.look = s.look * sits + toward * 0.9 * (1.0 - sits);
    s.shut *= sits;
    s.wide = size * (1.0 + (s.wide - 1.0) * sits) * (1.0 + 0.11 * landed - 0.03 * lifted);
    s.tall = size * (1.0 + (s.tall - 1.0) * sits) * (1.0 - 0.15 * landed + 0.05 * lifted);
    let lean = s.lean * sits + toward * (13.0 - 19.0 * smooth(0.7, 0.92, k));
    let y = y - LIFT * u * lifted - s.up * u + down * sits;
    p.oval(x + 3.0 * u, y + (4.0 + s.up) * u, 27.0 * u, 8.0 * u, PINE, 0.5 * seen * sits);
    p.wings(x, y, lean, &s, &wings, seen, px);
    p.bird([art.birds[0], art.birds[1]], x, y, lean, &s, [0.42, 0.44, 0.40], seen, px);
}
