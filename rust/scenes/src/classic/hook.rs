//! classic.py's own 嘉宾 marks for the overlay: a fine gold double line round the button with a glint running round
//! it, a gold medallion on navy enamel, a navy glass card edged in gold with a clasp, a gold diamond before each name.

use std::f64::consts::PI;
use std::sync::Arc;

use overlay::canvas::Canvas;
use overlay::paint::RectF;
use overlay::{Look, MarkHook};
use tiny_skia::{LineCap, Pixmap, Shader, SpreadMode};

use super::soft::{blur, gradient, rgb, smooth, Grid};
use super::{CHAMPAGNE, DEEP, LIGHT};
use crate::draw::{ease_in_out, win};
use crate::marks_kit::{self as kit, adjusted, col, Made};

const NAVY: &str = "#141a2a";
const MARKS_ANIMATED: bool = true;
const CARD_TOP: f64 = 8.0;
const CARD_PAD: [i32; 4] = [14, 8, 14, 8];

#[derive(Default)]
pub struct ClassicMarks {
    made: Made,
}

/// The overlay's look for 经典: classic.LOOK, its marks drawn by `ClassicMarks`.
pub fn look() -> Look {
    Look {
        key: "classic",
        glow: (233, 201, 135),
        rim: "#f3dca6",
        band: (CHAMPAGNE, LIGHT),
        card: ("#222a3e", NAVY),
        edge: "#c9a45c",
        ink: "#fbefd2",
        flowers: [(LIGHT, CHAMPAGNE, DEEP), (LIGHT, CHAMPAGNE, DEEP)],
        disc: ("#262e44", NAVY),
        heart: (LIGHT, DEEP),
        deep: "#b8913f",
        deep_glow: (233, 190, 110),
        marks: Some(Arc::new(ClassicMarks::default())),
    }
}

/// classic._diamond: a small gold diamond lit from above, with a fine dark edge.
fn diamond(c: &mut Canvas, at: (f64, f64), r: f64, alpha: f64) {
    if alpha <= 0.01 || r <= 0.3 {
        return;
    }
    let (x, y) = at;
    let Some(path) = kit::polygon(&[(x, y - r), (x + r * 0.72, y), (x, y + r), (x - r * 0.72, y)]) else { return };
    let fill = kit::gradient((x, y - r), (x, y + r), &[(0.0, col(LIGHT, alpha)), (0.5, col(CHAMPAGNE, alpha)), (1.0, col(DEEP, alpha))], SpreadMode::Pad);
    kit::fill(c, &path, fill);
    kit::stroke(c, &path, Shader::SolidColor(col("#3a2a10", 0.55 * alpha)), (r * 0.12).max(0.6), LineCap::Square);
}

/// classic._medallion: the medallion `n` pixels across, lit per pixel from the top left.
fn medallion(n: usize) -> Option<Pixmap> {
    let nf = n as f32;
    let at = |i: usize| -> (f32, f32) { (((i % n) as f32 + 0.5) / nf * 2.0 - 1.0, ((i / n) as f32 + 0.5) / nf * 2.0 - 1.0) };
    let px = 2.0 / nf;
    let field = |f: &dyn Fn(f32, f32) -> f32| Grid::from_fn(n, n, |x, y| f(((x as f32 + 0.5) / nf) * 2.0 - 1.0, ((y as f32 + 0.5) / nf) * 2.0 - 1.0));
    let cover = field(&|x, y| 1.0 - smooth(0.96 - px, 0.96, x.hypot(y)));
    let rim = field(&|x, y| smooth(0.79 - px, 0.79 + px, x.hypot(y)) * (1.0 - smooth(0.96 - px, 0.96, x.hypot(y))));
    // An eight-point star: four long points and four short between them.
    let star_in = field(&|x, y| {
        let theta = y.atan2(x);
        let reach = (0.17 + 0.43 * (2.0 * theta).cos().abs().powi(7)).max(0.17 + 0.2 * (2.0 * theta).sin().abs().powi(7));
        1.0 - smooth(reach - px, reach + px, x.hypot(y))
    });
    let (rim_soft, star_soft) = (blur(&rim, f64::from(nf * 0.02).max(1.0)), blur(&star_in, f64::from(nf * 0.03).max(1.0)));
    let height = Grid::from_fn(n, n, |x, y| rim_soft.v[y * n + x] * 0.6 + star_soft.v[y * n + x] * 0.9);
    let (gy, gx) = gradient(&height);
    let norm = |v: [f32; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|c| c / l)
    };
    let light = norm([-0.45, -0.6, 0.66]);
    let halfway = norm([light[0], light[1], light[2] + 1.0]);
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (deep, lit, navy, blue) = (rgb(DEEP), rgb(LIGHT), rgb(NAVY), rgb("#3a4a72"));
    let color = |i: usize| -> [f32; 3] {
        let normal = norm([-gx.v[i] * nf * 0.12, -gy.v[i] * nf * 0.12, 1.0]);
        let lambert = dot(normal, light).clamp(0.0, 1.0);
        let spec = dot(normal, halfway).clamp(0.0, 1.0).powi(36);
        let tone = (lambert * 1.1 - 0.15).clamp(0.0, 1.0);
        let (x, y) = at(i);
        let sheen = (0.55 - (x + y) * 0.35).clamp(0.0, 1.0);
        let metal = (rim.v[i] + star_in.v[i]).clamp(0.0, 1.0);
        std::array::from_fn(|c| {
            let gold = deep[c] * (1.0 - tone) + lit[c] * tone + spec * 0.7;
            let enamel = navy[c] * (1.0 - sheen * 0.5) + blue[c] * (sheen * 0.5) + spec * 0.25;
            enamel * (1.0 - metal) + gold * metal
        })
    };
    kit::picture(n, n, color, |i| cover.v[i])
}

impl MarkHook for ClassicMarks {
    /// A fine gold double line on the button, a diamond at each side, a glint running round it.
    fn ring(&self, c: &mut Canvas, cover: RectF, t: f32) -> bool {
        let t = f64::from(t);
        let (w, h) = (f64::from(cover.w), f64::from(cover.h));
        let radius = h * 0.16;
        let outer = adjusted(cover, -1.5, -1.5, 1.5, 1.5);
        let inner = adjusted(cover, 3.5, 3.5, -3.5, -3.5);
        let (Some(outer_path), Some(inner_path)) = (kit::rounded(outer, radius), kit::rounded(inner, radius * 0.75)) else { return false };
        for (width, alpha) in [(9.0, 0.08), (5.5, 0.14), (3.0, 0.24)] {
            kit::stroke(c, &outer_path, Shader::SolidColor(col(CHAMPAGNE, alpha)), width, LineCap::Square);
        }
        kit::stroke(c, &outer_path, kit::gold(1.0, w * 0.35), 1.9, LineCap::Round);
        kit::stroke(c, &inner_path, kit::gold(0.8, w * 0.35), 0.9, LineCap::Round);
        let middle = f64::from(outer.y) + f64::from(outer.h) / 2.0;
        for x in [outer.x, outer.right()] {
            diamond(c, (f64::from(x), middle), h * 0.085, 1.0);
        }
        for offset in [0.0, 0.5] {
            let (x, y) = kit::along_rounded(outer, radius, (t * 0.14 + offset).rem_euclid(1.0));
            let shine = 0.6 + 0.4 * (t * 2.6 + offset * 7.0).sin();
            kit::soft_dot(c, x, y, h * 0.18, LIGHT, 0.5 * shine);
            kit::star(c, x, y, h * (0.05 + 0.03 * shine), "#ffffff", 0.9 * shine, 0.12);
        }
        true
    }

    /// A gold medallion: a navy enamel field in a raised gold rim, a gold star on it; it catches the light now and
    /// then.
    fn badge(&self, c: &mut Canvas, b: RectF, t: f32) -> bool {
        let side = ((f64::from(b.w) * kit::sharpness(c)).round() as usize).max(16);
        let Some(art) = self.made.get(format!("badge {side}"), || medallion(side)) else { return false };
        let (cx, cy, w, h) = (f64::from(b.x + b.w / 2.0), f64::from(b.y + b.h / 2.0), f64::from(b.w), f64::from(b.h));
        kit::soft_dot(c, cx, cy, w * 0.62, CHAMPAGNE, 0.22);
        kit::lay(c, b, &art, 1.0);
        let glint = win(f64::from(t).rem_euclid(3.2), 0.0, 0.7);
        if 0.0 < glint && glint < 1.0 {
            let k = (PI * glint).sin();
            kit::star(c, cx + w * 0.16, cy - h * 0.2, w * 0.16 * k, "#ffffff", 0.95 * k, 0.1);
        }
        true
    }

    /// Navy glass edged in a gold hairline, a finer line inside it, a gold clasp on its top edge; now and then a
    /// glint runs along the top.
    fn card(&self, c: &mut Canvas, rect: RectF, t: f32) -> bool {
        let top = CARD_TOP as f32;
        let body = RectF::new(rect.x + 1.0, rect.y + top, rect.w - 2.0, rect.h - top - 1.0);
        let radius = 9.0;
        let (x0, y0, bottom) = (f64::from(body.x), f64::from(body.y), f64::from(body.bottom()));
        let Some(face) = kit::rounded(body, radius) else { return false };
        let fill = kit::gradient((x0, y0), (x0, bottom), &[(0.0, col("#262f46", 0.96)), (1.0, col(NAVY, 0.96))], SpreadMode::Pad);
        kit::fill(c, &face, fill);
        let gloss = kit::gradient((x0, y0), (x0, y0 + f64::from(body.h) * 0.5), &[(0.0, col("#ffffff", 0.07)), (1.0, col("#ffffff", 0.0))], SpreadMode::Pad);
        kit::fill(c, &face, gloss);
        if let Some(edge) = kit::rounded(adjusted(body, 0.5, 0.5, -0.5, -0.5), radius) {
            kit::stroke(c, &edge, kit::gold(0.95, f64::from(body.w) * 0.5), 1.3, LineCap::Round);
        }
        if let Some(line) = kit::rounded(adjusted(body, 3.5, 3.5, -3.5, -3.5), radius - 3.0) {
            kit::stroke(c, &line, Shader::SolidColor(col(CHAMPAGNE, 0.35)), 0.7, LineCap::Square);
        }
        // The clasp: a diamond on the top edge, a short line either side of it.
        let clasp = (x0 + f64::from(body.w) / 2.0, y0);
        for side in [-1.0, 1.0] {
            if let Some(line) = kit::line((clasp.0 + side * 7.0, clasp.1), (clasp.0 + side * 18.0, clasp.1)) {
                kit::stroke(c, &line, kit::gold(0.9, 40.0), 1.1, LineCap::Round);
            }
        }
        diamond(c, clasp, 5.0, 1.0);
        let k = f64::from(t).rem_euclid(4.0) / 1.1;
        if k < 1.0 {
            let x = x0 + radius + (f64::from(body.w) - 2.0 * radius) * ease_in_out(k);
            let shine = (PI * k).sin();
            kit::soft_dot(c, x, y0, 9.0, LIGHT, 0.55 * shine);
            kit::star(c, x, y0, 3.5 * shine, "#ffffff", 0.9 * shine, 0.12);
        }
        true
    }

    fn draws_card(&self) -> bool {
        true
    }

    /// A small gold diamond before each name, `size` canvas pixels the lead's room.
    fn lead(&self, size: f32, _index: usize) -> Option<Option<Pixmap>> {
        let side = (f64::from(size) * 0.62).round().max(6.0);
        Some(Some(kit::drawn(side, 1.0, |c| diamond(c, (side / 2.0, side / 2.0), side * 0.42, 1.0))))
    }

    fn lead_width(&self, size: f32) -> f32 {
        (size * 0.62).round().max(6.0)
    }

    fn card_top(&self) -> Option<i32> {
        Some(CARD_TOP as i32)
    }

    fn card_pad(&self) -> Option<[i32; 4]> {
        Some(CARD_PAD)
    }

    fn animated(&self) -> bool {
        MARKS_ANIMATED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(c: &Canvas) -> usize {
        c.pixmap.pixels().iter().filter(|p| p.alpha() > 0).count()
    }

    #[test]
    fn the_overlay_gets_classics_own_marks_and_they_move() {
        let look = look();
        assert_eq!(look.key, "classic");
        let hook = look.marks.clone().expect("classic draws its marks");
        let draw = |t: f32| {
            let mut c = Canvas::new(400, 200, 1.5);
            assert!(hook.ring(&mut c, RectF::new(40.0, 40.0, 160.0, 50.0), t));
            assert!(hook.badge(&mut c, RectF::new(260.0, 30.0, 48.0, 48.0), t));
            assert!(hook.card(&mut c, RectF::new(40.0, 110.0, 200.0, 80.0), t));
            c
        };
        let (early, late) = (draw(0.3), draw(1.9));
        if let Some(dir) = std::env::var_os("BLACKLIST_SHOTS") {
            let _ = early.pixmap.save_png(std::path::Path::new(&dir).join("classic_marks.png"));
        }
        assert!(shown(&early) > 9000, "{}", shown(&early));
        assert_ne!(early.pixmap.data(), late.pixmap.data(), "the glints run");
        // The medallion: gold at its rim, navy enamel in its field between the star's points.
        let art = medallion(64).unwrap();
        let px = |x: u32, y: u32| art.pixel(x, y).unwrap();
        let rim = px(32, 4);
        assert!(rim.alpha() == 255 && rim.red() > rim.blue() + 40, "gold rim {rim:?}");
        let field = px(45, 45);
        assert!(field.blue() > field.red(), "navy field {field:?}");
        assert_eq!(px(0, 0).alpha(), 0, "round");
        let lead = hook.lead(18.0, 0).flatten().unwrap();
        assert_eq!((lead.width(), lead.height()), (11, 11));
        assert_eq!(hook.lead_width(18.0), 11.0);
        assert!(hook.animated() && hook.draws_card());
        assert_eq!((hook.card_top(), hook.card_pad()), (Some(8), Some([14, 8, 14, 8])));
    }
}
