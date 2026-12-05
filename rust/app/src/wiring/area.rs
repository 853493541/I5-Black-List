//! Where the game is drawn, for the border and the scenes (ui._window_frame, _game_part, _sixteen_nine): the
//! window under the lobby's button cut to its screen, and where the 场景 hotkey plays before any check
//! (ui._quick_place). Plain arithmetic here; the Windows questions are asked in `worker` and `runner`.

use super::stubs::Rect;
use pipeline::game_area::ScreenRect;

/// 直播模式's window, the one 直播姬 shows over the game (the app's `stream::TITLE`).
pub const STREAM_TITLE: &str = "模仿者小工具·直播画面";

/// (left, top, right, bottom) in desktop pixels as a Rect.
pub fn from_ltrb([left, top, right, bottom]: ScreenRect) -> Rect {
    Rect { x: left as i32, y: top as i32, w: (right - left) as i32, h: (bottom - top) as i32 }
}

/// What two rects share (QRect.intersected); None when nothing.
pub fn intersect(a: Rect, b: Rect) -> Option<Rect> {
    let (left, top) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = ((a.x + a.w).min(b.x + b.w), (a.y + a.h).min(b.y + b.h));
    (right > left && bottom > top).then_some(Rect { x: left, y: top, w: right - left, h: bottom - top })
}

/// The middle of a rect, as Python's `(left + right) // 2` has it.
pub fn middle(rect: Rect) -> (i32, i32) {
    ((2 * rect.x + rect.w).div_euclid(2), (2 * rect.y + rect.h).div_euclid(2))
}

/// ui._window_frame(innermost=True): where the game is drawn on `screen` for the lobby whose button is `button`. The
/// window `found` under the button, or where the lobby `estimate`s the game inside it when the window is much
/// bigger (a picture of the lobby in 照片) (game_area.game_rect); cut to the screen, since the marks stay on it. The
/// whole screen when nothing is found, or what is found is not much bigger than the button (a tooltip, a stray control).
pub fn game_area(found: Option<ScreenRect>, estimate: Option<Rect>, button: Rect, screen: Rect) -> Rect {
    let estimate = estimate.map(|r| [r.x, r.y, r.x + r.w, r.y + r.h].map(f64::from));
    let shown = pipeline::game_area::game_rect(found, estimate).and_then(|found| intersect(from_ltrb(found), screen));
    match shown {
        Some(shown) if shown.w >= 3 * button.w && shown.h >= 3 * button.h => shown,
        _ => screen,
    }
}

/// ui._window_frame(innermost=False): the game's whole window `found` under the lobby's button, what a 窗口捕捉
/// captures, even partly off its screen; the whole screen when nothing is found, or what is found is not much bigger
/// than the button where it is on the screen (a tooltip, a stray control).
pub fn window_frame(found: Option<ScreenRect>, button: Rect, screen: Rect) -> Rect {
    let Some(found) = found.map(from_ltrb) else { return screen };
    match intersect(found, screen) {
        Some(shown) if shown.w >= 3 * button.w && shown.h >= 3 * button.h => found,
        _ => screen,
    }
}

/// ui._game_part: a window found, cut to `within`; None when there is none, or it is too small a part of `within`
/// to be the game.
pub fn game_part(found: Option<ScreenRect>, within: Rect) -> Option<Rect> {
    let rect = intersect(from_ltrb(found?), within)?;
    (4 * rect.w >= within.w && 4 * rect.h >= within.h).then_some(rect)
}

/// ui._sixteen_nine: the biggest 16:9 area in `target`, in its middle (QRect.moveCenter on its center()).
pub fn sixteen_nine(target: Rect) -> Rect {
    let scale = (f64::from(target.w) / 16.0).min(f64::from(target.h) / 9.0);
    let (w, h) = (pipeline::image::py_round(16.0 * scale) as i32, pipeline::image::py_round(9.0 * scale) as i32);
    // Qt's center() and moveCenter() work on the last pixel in; rounded down, so a screen left of the main one keeps
    // its edge (C's division moved it a pixel right there).
    let center = |start: i32, size: i32| (i64::from(start) + i64::from(start + size - 1)).div_euclid(2) as i32;
    Rect { x: center(target.x, target.w) - (w - 1) / 2, y: center(target.y, target.h) - (h - 1) / 2, w, h }
}

/// Where the 场景 hotkey plays with no lobby checked yet (ui._quick_place), and what that is, for the log: with
/// 直播模式, in the window 直播姬 shows the game with (`stream`: that window and the innermost of its own at its middle,
/// MuMu's game under its bar); else in the window under the pointer (`under_pointer`) on the pointer's `screen`, else
/// on that screen as a full-screen game. The game's 16:9 screen sits in the middle of it.
pub fn quick_place(stream: Option<(Rect, Option<ScreenRect>, String)>, screen: Rect, under_pointer: Option<ScreenRect>) -> (Rect, String) {
    let (game, where_) = match stream {
        Some((window, inner, what)) => (game_part(inner, window).unwrap_or(window), what),
        None => match game_part(under_pointer, screen) {
            Some(window) => (window, "the window under the pointer".to_string()),
            None => (screen, "the screen under the pointer".to_string()),
        },
    };
    (sixteen_nine(game), where_)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT_SCREEN: Rect = Rect { x: -1920, y: 0, w: 1920, h: 1080 };
    const BUTTON: Rect = Rect { x: -1371, y: 749, w: 556, h: 94 };

    #[test]
    fn the_game_is_the_window_under_its_button_not_the_estimate() {
        // MuMu windowed: its game surface is the window; the estimate is off by a few pixels.
        let window = [-1800, 100, -1000, 550];
        let estimate = Rect { x: -1806, y: 104, w: 806, h: 450 };
        let button = Rect { x: -1570, y: 412, w: 233, h: 39 };
        assert_eq!(game_area(Some(window), Some(estimate), button, LEFT_SCREEN), Rect { x: -1800, y: 100, w: 800, h: 450 });
    }

    #[test]
    fn a_picture_of_the_lobby_gives_way_to_where_the_lobby_puts_the_game() {
        // 照片 showing a screenshot: its window is much bigger than the game in it.
        let window = [-1920, 0, 0, 1040];
        let estimate = Rect { x: -1700, y: 200, w: 1280, h: 720 };
        let button = Rect { x: -1334, y: 699, w: 371, h: 63 };
        assert_eq!(game_area(Some(window), Some(estimate), button, LEFT_SCREEN), estimate);
    }

    #[test]
    fn the_game_is_cut_to_its_screen() {
        // A window hanging off the right edge of the left screen: the marks stay on that screen.
        let window = [-1000, 100, 200, 775];
        let button = Rect { x: -657, y: 568, w: 300, h: 50 };
        assert_eq!(game_area(Some(window), None, button, LEFT_SCREEN), Rect { x: -1000, y: 100, w: 1000, h: 675 });
    }

    #[test]
    fn nothing_found_or_a_tiny_window_is_the_whole_screen() {
        assert_eq!(game_area(None, None, BUTTON, LEFT_SCREEN), LEFT_SCREEN);
        // A tooltip over the button.
        assert_eq!(game_area(Some([-1400, 740, -800, 860]), None, BUTTON, LEFT_SCREEN), LEFT_SCREEN);
        // Off Windows nothing is found: the lobby's own estimate.
        let estimate = Rect { x: -1920, y: 0, w: 1920, h: 1080 };
        assert_eq!(game_area(None, Some(estimate), BUTTON, LEFT_SCREEN), estimate);
    }

    #[test]
    fn the_stream_mirrors_the_games_whole_window_even_partly_off_its_screen() {
        // MuMu with its bar and frame, hanging off the left screen's right edge.
        let window = [-1000, 60, 200, 775];
        let button = Rect { x: -657, y: 568, w: 300, h: 50 };
        assert_eq!(window_frame(Some(window), button, LEFT_SCREEN), Rect { x: -1000, y: 60, w: 1200, h: 715 });
        assert_eq!(window_frame(None, BUTTON, LEFT_SCREEN), LEFT_SCREEN);
        assert_eq!(window_frame(Some([-1400, 740, -800, 860]), BUTTON, LEFT_SCREEN), LEFT_SCREEN, "a tooltip");
    }

    #[test]
    fn the_biggest_16_by_9_sits_in_the_middle() {
        assert_eq!(sixteen_nine(Rect { x: 0, y: 0, w: 1920, h: 1080 }), Rect { x: 0, y: 0, w: 1920, h: 1080 });
        // MuMu's window with its bar: bands above and below, none at the sides.
        assert_eq!(sixteen_nine(Rect { x: 100, y: 50, w: 1280, h: 800 }), Rect { x: 100, y: 90, w: 1280, h: 720 });
        // A 21:9 screen: bands at the sides.
        assert_eq!(sixteen_nine(Rect { x: 0, y: 0, w: 2560, h: 1080 }), Rect { x: 320, y: 0, w: 1920, h: 1080 });
    }

    #[test]
    fn the_quick_play_takes_the_stream_window_then_the_one_under_the_pointer_then_the_screen() {
        let right = Rect { x: 0, y: 0, w: 2560, h: 1440 };
        // 直播模式: MuMu's game under its bar in the window 直播姬 captures, even with the pointer elsewhere.
        let mumu = Rect { x: 200, y: 100, w: 1280, h: 760 };
        let stream = Some((mumu, Some([200, 140, 1480, 860]), "直播姬's capture (MuMu)".to_string()));
        assert_eq!(quick_place(stream, right, Some([0, 0, 2560, 1440])), (Rect { x: 200, y: 140, w: 1280, h: 720 }, "直播姬's capture (MuMu)".into()));
        // The window under the pointer, on the pointer's screen only.
        let (game, said) = quick_place(None, right, Some([300, 200, 1580, 920]));
        assert_eq!((game, said.as_str()), (Rect { x: 300, y: 200, w: 1280, h: 720 }, "the window under the pointer"));
        // A small window (a chat) is not the game: the whole screen, never both screens.
        let (game, said) = quick_place(None, right, Some([0, 0, 400, 300]));
        assert_eq!((game, said.as_str()), (right, "the screen under the pointer"));
        assert_eq!(quick_place(None, LEFT_SCREEN, None).0, LEFT_SCREEN);
    }
}
