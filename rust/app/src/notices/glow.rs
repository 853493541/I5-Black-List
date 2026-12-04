//! The red glow round the game's screen while a lobby with 黑名单 players is shown (ui_alert.py), and
//! the sample lobby as a whole 16:9 game screen (ui_demo.py), as numbers: the overlay draws them.
//!
//! The glow comes in from every edge, a little over a twentieth of the shorter side deep, and
//! breathes slowly (opacity 1 to 0.68 and back over 2.8 s) while the result is up. It fades in and
//! out over 260 ms. Clicks pass through it.

// The glow itself is drawn by overlay::glow.

/// The sample lobby (assets/sample-lobby.jpg, made-up names) and where it lies on a whole 16:9 game
/// screen: from (-56, -52) to (3544, 1973) in the crop's pixels, the rest in the lobby's dark edge.
pub const SCREEN_IN_CROP: (i32, i32, i32, i32) = (-56, -52, 3544, 1973);
pub const EDGE: (u8, u8, u8) = (12, 16, 23);
/// 准备案件还原 on that whole screen, in fractions of it: left, top, right, bottom.
pub const BUTTON: (f64, f64, f64, f64) = (0.430, 0.776, 0.572, 0.846);
/// The whole screen is built at half size.
pub const SCALE: f64 = 0.5;

/// The whole sample screen's size, and where the crop goes on it (x, y), at half size.
pub fn sample_screen() -> ((u32, u32), (f64, f64)) {
    let (left, top, right, bottom) = SCREEN_IN_CROP;
    let size = (((right - left) as f64 * SCALE).round_ties_even() as u32, ((bottom - top) as f64 * SCALE).round_ties_even() as u32);
    (size, (-left as f64 * SCALE, -top as f64 * SCALE))
}

/// 准备案件还原 on a whole screen of `width` by `height`: x, y, width, height.
pub fn button_on(width: f64, height: f64) -> (f64, f64, f64, f64) {
    let (left, top, right, bottom) = BUTTON;
    (left * width, top * height, (right - left) * width, (bottom - top) * height)
}
