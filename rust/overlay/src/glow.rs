//! The red glow round the game's screen while a lobby with 黑名单 players is shown (ui_alert.py AlertGlow).
//!
//! The glow comes in from every edge, a little over a twentieth of the shorter side deep, and breathes slowly
//! (opacity 1 to 0.68 and back over 2.8 s) while the result is up. It fades in and out over 260 ms. It is painted
//! once; the breath only changes the window's opacity. Clicks pass through it.

use std::f64::consts::PI;

/// The glow's red, its alpha at the very edge, and how deep it reaches as a share of the shorter side.
pub const RED: (u8, u8, u8) = (225, 38, 52);
pub const EDGE_ALPHA: f64 = 150.0;
pub const DEPTH: f64 = 0.055;
/// The slow breath: from full to this opacity and back, over this long.
pub const LOW: f64 = 0.68;
pub const BREATH_MS: u64 = 2_800;
pub const FADE_MS: u64 = 260;

/// One ring of the glow: a rectangle inset this far, drawn with a pen this wide in this alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub inset: f64,
    pub pen: f64,
    pub alpha: u8,
}

/// The rings that make the glow on a `width` by `height` area, outermost first (paint_glow).
pub fn rings(width: f64, height: f64) -> Vec<Ring> {
    let depth = (width.min(height) * DEPTH).max(24.0);
    let steps = ((depth / 2.0).round_ties_even() as usize).max(12);
    (0..steps)
        .map(|step| {
            let fade = (1.0 - step as f64 / steps as f64).powf(2.2);
            Ring { inset: depth * step as f64 / steps as f64, pen: depth / steps as f64 + 0.6, alpha: (EDGE_ALPHA * fade).round_ties_even() as u8 }
        })
        .collect()
}

/// Qt's InOutSine.
fn in_out_sine(t: f64) -> f64 {
    -((PI * t).cos() - 1.0) / 2.0
}

/// Qt's OutCubic.
fn out_cubic(t: f64) -> f64 {
    let t = t - 1.0;
    t * t * t + 1.0
}

/// The window's opacity `ms` into the breath: 1, down to 0.68 halfway, back to 1, over and over.
pub fn breath(ms: u64) -> f64 {
    let t = in_out_sine((ms % BREATH_MS) as f64 / BREATH_MS as f64);
    if t <= 0.5 {
        1.0 + (LOW - 1.0) * (t / 0.5)
    } else {
        LOW + (1.0 - LOW) * ((t - 0.5) / 0.5)
    }
}

/// The opacity `ms` into a fade from `from` to `to`.
pub fn fade(from: f64, to: f64, ms: u64) -> f64 {
    from + (to - from) * out_cubic((ms as f64 / FADE_MS as f64).min(1.0))
}

/// The glow on a `width` by `height` area (device pixels, `ratio` of them to a logical pixel), as paint_glow draws
/// it: each ring a rectangle's outline, its pen centred on the inset rectangle's edge.
pub fn paint(width: u32, height: u32, ratio: f32) -> Option<tiny_skia::Pixmap> {
    use tiny_skia::{Color, Paint, PathBuilder, Rect, Stroke, Transform};
    let mut pixmap = tiny_skia::Pixmap::new(width.max(1), height.max(1))?;
    let ratio = f64::from(ratio.max(0.5));
    let (w, h) = (f64::from(width) / ratio, f64::from(height) / ratio);
    for ring in rings(w, h) {
        let (x, y) = ((ring.inset * ratio) as f32, (ring.inset * ratio) as f32);
        let (rw, rh) = (((w - 2.0 * ring.inset) * ratio) as f32, ((h - 2.0 * ring.inset) * ratio) as f32);
        let Some(rect) = Rect::from_xywh(x, y, rw, rh) else { continue };
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(RED.0, RED.1, RED.2, ring.alpha));
        paint.anti_alias = true;
        let stroke = Stroke { width: (ring.pen * ratio) as f32, ..Stroke::default() };
        pixmap.stroke_path(&PathBuilder::from_rect(rect), &paint, &stroke, Transform::identity(), None);
    }
    Some(pixmap)
}

/// The glow's opacity, 0 to 255, `ms` after it was asked to show (fading in, then breathing) or, once `leaving` at
/// `from` (its opacity then), `ms` into the fade out; None once it has faded out.
pub fn opacity(ms: u64, leaving: Option<f64>) -> Option<u8> {
    let level = match leaving {
        Some(_) if ms >= FADE_MS => return None,
        Some(from) => fade(from, 0.0, ms),
        None if ms < FADE_MS => fade(0.0, 1.0, ms),
        None => breath(ms - FADE_MS),
    };
    Some((level * 255.0).round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fades_in_breathes_and_fades_out() {
        assert_eq!(opacity(0, None), Some(0));
        assert_eq!(opacity(FADE_MS, None), Some(255), "full once faded in");
        assert_eq!(opacity(FADE_MS + BREATH_MS / 2, None), Some((LOW * 255.0).round() as u8), "down at half a breath");
        assert_eq!(opacity(FADE_MS + BREATH_MS, None), Some(255), "and back");
        assert_eq!(opacity(0, Some(0.8)), Some(204), "a fade out starts where the breath was");
        assert_eq!(opacity(FADE_MS, Some(0.8)), None, "then it is gone");
    }

    #[test]
    fn it_is_red_at_the_edges_and_clear_in_the_middle() {
        let pixmap = paint(400, 300, 1.0).unwrap();
        let at = |x: u32, y: u32| pixmap.pixel(x, y).unwrap();
        let edge = at(0, 150);
        assert!(edge.alpha() > 100 && edge.red() > edge.green(), "red at the edge: {edge:?}");
        assert_eq!(at(200, 150).alpha(), 0, "nothing in the middle");
        assert!(at(10, 150).alpha() < edge.alpha(), "fading inward");
        assert_eq!(at(30, 150).alpha(), 0, "24 px deep at most on a small area");
    }
}
