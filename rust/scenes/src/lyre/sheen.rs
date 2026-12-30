//! The light that passes over 竖琴清风's marks: round the wind ribbon, over the glass card's bevel, over the badge's
//! jade and gold. Made of what `equation/sheen.rs` gives.

use tiny_skia::Pixmap;

use super::super::img::noise;
use super::super::raster::Pt;
use super::super::{CARD_TOP, CORE, MINT};
pub use crate::equation::hook::sheen::{Passes, Sheen};
use crate::equation::hook::sheen::{bell, hushed, round_dome, slope, smooth};

/// The tune's strong notes, then calmly.
pub const PASSES: Passes = Passes { beats: &[0.90, 2.24, 4.02], take: 1.3, calm: 2.0, every: 6.0 };

/// Where on the ribbon each pixel lies: how far round, and how far off its middle (outward is positive), in points.
fn on_ribbon(w: usize, h: usize, area: [f64; 4], pts: &[Pt], s: &[f64], scale: f64) -> Vec<(f64, f64)> {
    let mut out = vec![(0.0, f64::INFINITY); w * h];
    let reach = (9.0 * scale) as i64;
    let n = pts.len();
    for i in 0..n {
        let (p, a, b) = (pts[i], pts[i.saturating_sub(1)], pts[(i + 1).min(n - 1)]);
        let long = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
        let out_of = ((b[1] - a[1]) / long, -(b[0] - a[0]) / long);
        let (cx, cy) = ((p[0] - area[0]) * scale, (p[1] - area[1]) * scale);
        for y in (cy as i64 - reach).max(0)..(cy as i64 + reach + 1).min(h as i64) {
            for x in (cx as i64 - reach).max(0)..(cx as i64 + reach + 1).min(w as i64) {
                let (dx, dy) = ((x as f64 + 0.5 - cx) / scale, (y as f64 + 0.5 - cy) / scale);
                let slot = &mut out[y as usize * w + x as usize];
                if dx.hypot(dy) < slot.1.abs() {
                    let side = dx * out_of.0 + dy * out_of.1;
                    // Exact between two points: what lies along the ribbon adds to how far round.
                    *slot = (s[i] - dx * out_of.1 + dy * out_of.0, dx.hypot(dy).copysign(side));
                }
            }
        }
    }
    out
}

/// The ribbon: the light runs both ways round from the top left, along its lit flank, its glow swelling under it.
pub fn ring(still: &Pixmap, area: [f64; 4], pts: &[Pt], s: &[f64], scale: f64) -> Sheen {
    let w = still.width() as usize;
    let on = on_ribbon(w, still.height() as usize, area, pts, s, scale);
    let total = s[s.len() - 1];
    let round = |far: f64| far.min(total - far);
    let folds = |far: f64| 0.8 + 0.2 * (far / total * 6.0 * std::f64::consts::PI).sin();
    let silk = |x: usize, y: usize| {
        let (far, off) = on[y * w + x];
        (round(far) - off * 2.0, 0.75 * folds(far) * bell(off - 0.5, 1.5))
    };
    let glow = |x: usize, y: usize| {
        let (far, off) = on[y * w + x];
        (round(far), 0.3 * bell(off, 4.0) * smooth(9.0, 6.0, off.abs()))
    };
    Sheen::default().with(still, total * 0.12, MINT, glow).with(still, total * 0.1, CORE, silk)
}

/// The jade disc and its lyre: a crescent over the polished stone, a sharper light down the gold's edges.
pub fn badge(still: &Pixmap, box_w: f64, box_h: f64, scale: f64) -> Sheen {
    let radius = box_w.min(box_h) * 0.375;
    let place = |x: usize, y: usize| {
        let at = |v: usize, side: f64| ((v as f64 + 0.5) / scale - side / 2.0) / radius;
        (at(x, box_w), at(y, box_h))
    };
    // The gilded wood is redder than it is blue, jade never.
    let gold = |x: usize, y: usize| {
        still.pixel(x as u32, y as u32).map_or(0.0, |p| smooth(5.0, 60.0, f64::from(p.red()) - f64::from(p.blue())))
    };
    let jade = |x: usize, y: usize| {
        let (lx, ly) = place(x, y);
        let d = lx.hypot(ly);
        let (stone, rim) = (0.08 + 0.42 * bell(ly + 0.45 - lx * 0.2, 0.32), 0.5 * smooth(0.84, 0.95, d) * (0.7 - 0.4 * ly));
        (round_dome(lx, ly), (stone + rim) * (1.0 - 0.8 * gold(x, y)) * (1.0 - smooth(0.99, 1.06, d)))
    };
    let metal = |x: usize, y: usize| {
        let ((lx, ly), (sx, sy)) = (place(x, y), slope(still, x, y));
        let lift = sx * 0.94 + sy * 0.34;
        (round_dome(lx, ly) - lift * 0.8, gold(x, y) * (0.35 + 1.6 * sx.hypot(sy)).min(0.8))
    };
    Sheen::default().with(still, 0.8, CORE, jade).with(still, 0.72, "#fff6d2", metal)
}

/// The glass card: the light runs in its bevel and along its two edge lines, and through the glass between only
/// as a breath where the names are.
pub fn card(still: &Pixmap, rect_w: f64, rect_h: f64, scale: f64) -> Sheen {
    let (w, h) = (still.width() as usize, still.height() as usize);
    let (bw, bh) = (rect_w - 1.3, rect_h - CARD_TOP - 1.3);
    let radius = 12.0f64.min(bh / 3.0);
    // How far inside the edge a pixel is, and which way that edge faces.
    let edge = |x: usize, y: usize| {
        let (px, py) = ((x as f64 + 0.5) / scale - rect_w / 2.0, (y as f64 + 0.5) / scale - CARD_TOP - 0.65 - bh / 2.0);
        let (qx, qy) = (px.abs() - bw / 2.0 + radius, py.abs() - bh / 2.0 + radius);
        let (ox, oy) = (qx.max(0.0), qy.max(0.0));
        let (nx, ny) = match ox.hypot(oy) {
            long if long > 0.0 => (ox / long, oy / long),
            _ if qx > qy => (1.0, 0.0),
            _ => (0.0, 1.0),
        };
        (radius - ox.hypot(oy) - qx.max(qy).min(0.0), nx.copysign(px), ny.copysign(py))
    };
    let way = |x: usize, y: usize| (x as f64 * 0.94 + y as f64 * 0.34) / scale;
    let wave = noise(w, h, 26.0 * scale, 2, 5);
    let hush = hushed(still, scale, [12.0, CARD_TOP + 8.0, rect_w - 12.0, rect_h - 8.0], MINT);
    let glass = |x: usize, y: usize| {
        let (deep, nx, ny) = edge(x, y);
        let tilt = (1.0 - deep / 8.0).clamp(0.0, 1.0);
        let faces = 0.55 - 0.45 * (nx * 0.6 + ny * 0.8);
        let ripple = f64::from(wave.v[y * w + x]) - 0.5;
        let catch = 0.04 + 0.6 * tilt * tilt * faces + 0.04 * ripple;
        (way(x, y) + 14.0 * tilt * (nx * 0.94 + ny * 0.34) + 24.0 * ripple, hush(x, y, catch))
    };
    let lines = |x: usize, y: usize| {
        let (deep, nx, ny) = edge(x, y);
        let faces = 0.65 - 0.35 * (nx * 0.6 + ny * 0.8);
        (way(x, y) + 8.0 * (nx * 0.94 + ny * 0.34), faces * (0.85 * bell(deep, 0.8) + 0.45 * bell(deep - 2.2, 0.5)))
    };
    Sheen::default().with(still, (rect_w * 0.24).max(26.0), MINT, glass).with(still, (rect_w * 0.2).max(24.0), CORE, lines)
}

#[cfg(test)]
mod tests {
    use super::super::{look, LyreMarks};
    use super::*;
    use crate::equation::hook::sheen::checks::Marks;

    fn marks() -> Marks {
        let bare = overlay::Look { marks: Some(std::sync::Arc::new(LyreMarks::default())), ..look() };
        Marks { lit: look(), bare, passes: PASSES, pad: [12.0, 8.0, 12.0, 8.0] }
    }

    #[test]
    fn the_light_passes_on_the_strong_notes_then_calmly() {
        marks().passes_on_time();
    }

    #[test]
    fn the_light_runs_across_and_stays_on_the_marks() {
        marks().runs_across();
        marks().stays_inside();
    }

    #[test]
    fn names_stay_readable_under_the_light() {
        marks().names_stay_readable();
    }

    #[test]
    fn the_light_never_jumps() {
        marks().never_jumps();
    }

    #[test]
    #[ignore = "times a redraw; run alone, in release"]
    fn cost_of_a_redraw() {
        marks().cost();
    }

    #[test]
    #[ignore = "writes pictures to BLACKLIST_SHOTS"]
    fn shots() {
        marks().shots("lyre");
    }
}
