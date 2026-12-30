use crate::play::STILL;
use super::text::{Fonts, Shape};
use super::*;

/// The fonts are on this machine (FreeSerif and WenQuanYi Zen Hei here, Cambria Math and KaiTi on Windows).
fn fonts() -> Option<Fonts> {
    Fonts::load().ok()
}

#[test]
fn advances_match_qt() {
    let Some(fonts) = fonts() else { return };
    // The widths Qt gives in the Linux container (FreeSerif): Qt cuts FreeType's 16.16 advance to 1/64.
    if !std::path::Path::new("/usr/share/fonts/truetype/freefont/FreeSerif.ttf").exists() {
        return;
    }
    assert_eq!(fonts.advance(false, 27.0, "0"), 13.484375);
    assert_eq!(fonts.advance(false, 27.0, ") = 13 cos "), 113.03125);
    assert_eq!(fonts.advance(false, 36.0, "lim"), 47.03125);
    assert_eq!(fonts.ascent(false, 27.0), 21.59375);
}

#[test]
fn text_outline_sits_where_qt_puts_it() {
    let Some(fonts) = fonts() else { return };
    if !std::path::Path::new("/usr/share/fonts/truetype/freefont/FreeSerif.ttf").exists() {
        return;
    }
    let mut s = Shape::default();
    s.add_text(&fonts, false, 27.0, [0.0, 0.0], "0");
    // The bounds Qt gives the outline of "0": (0.640625, -18.25, 12.203125, 18.625).
    let r = s.rect();
    assert!((r[0] - 0.640625).abs() < 0.02 && (r[1] + 18.25).abs() < 0.02 && (r[2] - 12.203125).abs() < 0.03, "{r:?}");
}

#[test]
fn a_filled_square_covers_its_pixels() {
    let mut s = Shape::default();
    s.add_rect(1.5, 1.0, 2.0, 2.0);
    let c = s.raster(0.0, 0.0, 5, 4, 1.0);
    assert_eq!(&c[5..10], &[0.0, 128.0 / 255.0, 1.0, 128.0 / 255.0, 0.0]);
}

#[test]
fn math_italic_letters() {
    assert_eq!(formula::it("x+h"), "\u{1d465}+ℎ");
}

#[test]
fn lays_out_the_same_every_time() {
    let Some(fonts) = fonts() else { return };
    let a = Equation::sample(1920.0, 1080.0, &fonts);
    let b = Equation::sample(1920.0, 1080.0, &fonts);
    assert_eq!(a.atlas.rgba, b.atlas.rgba);
    assert_eq!(a.paint(2.0, STILL).prims.len(), b.paint(2.0, STILL).prims.len());
    // Before anything: the lobby and the paper at nothing.
    assert!(a.paint(0.0, STILL).prims.len() <= 3);
}

#[test]
fn a_slanted_edge_covers_by_area() {
    // A triangle under the diagonal of a 4x4 box: pixels on the diagonal half covered.
    let mut s = Shape::default();
    s.add_rect(0.0, 0.0, 0.0, 0.0);
    let mut t = Shape::default();
    t.lines = vec![([0.0, 0.0], [4.0, 4.0]), ([4.0, 4.0], [0.0, 4.0]), ([0.0, 4.0], [0.0, 0.0])];
    let c = t.raster(0.0, 0.0, 4, 4, 1.0);
    for y in 0..4 {
        for x in 0..4 {
            let want = if x == y { 0.5 } else if x < y { 1.0 } else { 0.0 };
            assert!((c[y * 4 + x] - want).abs() < 0.01, "({x}, {y}): {} {c:?}", c[y * 4 + x]);
        }
    }
    let mut t = Shape::default();
    t.lines = vec![([0.0, 0.0], [1.0, 4.0]), ([1.0, 4.0], [0.0, 4.0]), ([0.0, 4.0], [0.0, 0.0])];
    let c = t.raster(0.0, 0.0, 2, 4, 1.0);
    // Row 0: the edge runs from x 0 to 0.25, covering 0.125 of the pixel.
    assert!((c[0] - 0.125).abs() < 0.01 && (c[6] - 0.875).abs() < 0.01, "{c:?}");
}
