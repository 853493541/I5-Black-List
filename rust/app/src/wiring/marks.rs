//! The marks over the game (ui_overlay through the overlay crate): the check's seats as the overlay draws them,
//! dressed in the look of the scene that greets the lobby.

use super::stubs::{CheckResult, MarkKind, Rect};

/// (left, top, right, bottom), as the overlay crate takes boxes.
pub fn ltrb(rect: Rect) -> [i32; 4] {
    [rect.x, rect.y, rect.x + rect.w, rect.y + rect.h]
}

/// The check in the overlay's terms.
pub fn overlay_result(result: &CheckResult) -> overlay::CheckResult {
    let seats = result
        .seats
        .iter()
        .map(|seat| overlay::Seat {
            name: seat.name.clone(),
            rect: ltrb(seat.rect),
            kind: match &seat.kind {
                MarkKind::Blacklist { tags } => overlay::SeatKind::Blacklist { tags: tags.clone() },
                MarkKind::Guest => overlay::SeatKind::Guest,
                MarkKind::None => overlay::SeatKind::None,
            },
        })
        .collect();
    overlay::CheckResult { seats, button_box: result.button_box.map(ltrb), game_box: result.game_box.map(ltrb) }
}

/// Whether the check found 黑名单 players: the red glow goes round the game's screen while it is shown (ui._show_alert).
pub fn glows(result: &CheckResult) -> bool {
    result.seats.iter().any(|seat| matches!(seat.kind, MarkKind::Blacklist { .. }))
}

/// The look for the scene that greets the lobby: its own (LOOKS; the scenes that draw their own marks bring them),
/// 经典's for none (ui._dress_love).
pub fn look_of(scene: &str) -> overlay::Look {
    scenes::look(scene, &stage::scene_own::assets_dir())
}

/// The marks fade in over 120 ms (ui_overlay._fade_in, linear): the opacity `ms` after they showed, None once done.
pub const FADE_MS: u128 = 120;

pub fn fade_opacity(ms: u128) -> Option<u8> {
    (ms < FADE_MS).then(|| (ms * 255 / FADE_MS) as u8)
}

/// The overlay's errors, each said in the log once (a fade that fails would say so every 50 ms), and at most
/// `SAID_MAX` of them in all.
#[derive(Debug, Default)]
pub struct OnceEach(Vec<String>);

pub const SAID_MAX: usize = 16;

impl OnceEach {
    /// True the first time `line` comes, while fewer than `SAID_MAX` were said.
    pub fn first(&mut self, line: &str) -> bool {
        if self.0.len() >= SAID_MAX || self.0.iter().any(|said| said == line) {
            return false;
        }
        self.0.push(line.to_string());
        true
    }
}

/// How far the game's window moved, from the window found under a point of the game before and now; None when it did
/// not move, or when what is there now is another window (one brought over the game, or the desktop when the game is
/// minimised): the game's window keeps its size as it is dragged, so a window of another size is not it, and the marks
/// stay where the game is instead of jumping onto that window.
pub fn moved_by(before: [i64; 4], now: [i64; 4]) -> Option<(i32, i32)> {
    let size = |rect: [i64; 4]| (rect[2] - rect[0], rect[3] - rect[1]);
    if size(before) != size(now) {
        return None;
    }
    let (dx, dy) = ((now[0] - before[0]) as i32, (now[1] - before[1]) as i32);
    ((dx, dy) != (0, 0)).then_some((dx, dy))
}

#[cfg(windows)]
pub use self::windows::ScreenMarks;

#[cfg(windows)]
mod windows {
    use super::super::stubs::{CheckResult, Look, Overlay, Rect, Target};
    use super::super::startup::AppLog;
    use super::{fade_opacity, glows, look_of, ltrb, overlay_result, OnceEach};
    use std::time::Instant;

    /// The layered window of marks, made at the first check that shows any.
    pub struct ScreenMarks {
        window: Option<overlay::window::Overlay>,
        /// The red glow round the game's screen while 黑名单 players are shown.
        glow: Option<overlay::window::Glow>,
        look: overlay::Look,
        fading: Option<Instant>,
        /// The game's rect the marks were laid out for, a point inside the game, and the window found there.
        tracked: Option<Tracked>,
        log: AppLog,
        said: OnceEach,
    }

    /// The game's rect the marks were laid out for, a point inside the game, and the window found there.
    type Tracked = ([i32; 4], (i32, i32), [i64; 4]);

    /// The game's window at a point (game_area.window_rect_at, the innermost one).
    fn window_at((x, y): (i32, i32)) -> Option<[i64; 4]> {
        pipeline::game_area::window_rect_at(x, y, &pipeline::game_area::window_order(), true)
    }

    impl ScreenMarks {
        pub fn new(log: AppLog) -> Self {
            ScreenMarks { window: None, glow: None, look: overlay::rose(), fading: None, tracked: None, log, said: OnceEach::default() }
        }

        /// An error of the marks, in the log once.
        fn failed(&mut self, line: String) {
            if self.said.first(&line) {
                self.log.warn(&line);
            }
        }

        fn window(&mut self) -> Option<&mut overlay::window::Overlay> {
            if self.window.is_none() {
                match overlay::window::Overlay::new() {
                    Ok(window) => self.window = Some(window),
                    Err(error) => self.failed(format!("Overlay: no window: {error}")),
                }
            }
            self.window.as_mut()
        }

        /// The glow round `game` (ui._show_alert), or away with a fade (alert.leave) when `on` is false.
        fn glow(&mut self, game: [i32; 4], on: bool) {
            if !on {
                if let Some(glow) = self.glow.as_mut() {
                    glow.leave();
                }
                return;
            }
            if self.glow.is_none() {
                match overlay::window::Glow::new() {
                    Ok(glow) => self.glow = Some(glow),
                    Err(error) => return self.failed(format!("Overlay: no glow: {error}")),
                }
            }
            let shown = self.glow.as_mut().map(|glow| glow.show_on(game));
            if let Some(Err(error)) = shown {
                self.failed(format!("Overlay: glow not shown: {error}"));
            }
        }
    }

    impl Overlay for ScreenMarks {
        fn dress(&mut self, scene: &str) {
            self.look = look_of(scene);
        }

        fn show(&mut self, game_rect: Rect, result: &CheckResult, look: Look, target: Target) {
            if target != Target::Screen {
                self.hide();
                return;
            }
            let game = ltrb(result.game_area.or(result.game_box).unwrap_or(game_rect));
            let button = result.button_box.unwrap_or(game_rect);
            let inside = (button.x + button.w / 2, button.y + button.h / 2);
            self.tracked = window_at(inside).map(|found| (game, inside, found));
            // The glow first: the marks shown after it stay over it.
            self.glow(game, glows(result));
            let dress = self.look.clone();
            let Some(window) = self.window() else { return };
            // 我's 场景 with nobody listed: the rose ring and badge alone.
            let extras = overlay::Extras { checking: None, mine: look == Look::Liked && result.likes.is_empty() };
            match window.show_faded(game, &overlay_result(result), &dress, extras, 0) {
                Ok(shown) => self.fading = shown.then(Instant::now),
                Err(error) => self.failed(format!("Overlay: not shown: {error}")),
            }
        }

        fn checking(&mut self, button: Rect, target: Target) {
            if target != Target::Screen {
                return;
            }
            self.glow([0; 4], false);
            let Some(window) = self.window() else { return };
            let at = ltrb(button);
            if let Err(error) = window.show_checking(at, at, "检查中") {
                self.failed(format!("Overlay: 检查中 not shown: {error}"));
            }
            self.fading = None;
            // The glint is laid out for the button: the game moving moves it from there, not from the last lobby's game.
            let inside = (button.x + button.w / 2, button.y + button.h / 2);
            self.tracked = window_at(inside).map(|found| (at, inside, found));
        }

        fn follow(&mut self) {
            let Some((game, inside, before)) = self.tracked else { return };
            let Some(now) = window_at(inside) else { return };
            let Some((dx, dy)) = super::moved_by(before, now) else { return };
            let moved = [game[0] + dx, game[1] + dy, game[2] + dx, game[3] + dy];
            self.tracked = Some((moved, (inside.0 + dx, inside.1 + dy), now));
            let glow = self.glow.as_mut().map(|glow| glow.follow(moved));
            let moved = self.window.as_mut().map(|window| window.follow(moved));
            for error in [glow, moved].into_iter().flatten().filter_map(Result::err) {
                self.failed(format!("Overlay: not moved: {error}"));
            }
        }

        fn tick(&mut self) {
            let breathed = self.glow.as_mut().map(overlay::window::Glow::tick);
            if let Some(Err(error)) = breathed {
                self.failed(format!("Overlay: glow: {error}"));
            }
            // The 检查中 glint, and the marks a scene draws moving.
            if let Some(Err(error)) = self.window.as_mut().map(overlay::window::Overlay::step) {
                self.failed(format!("Overlay: marks not moved: {error}"));
            }
            let (Some(since), Some(window)) = (self.fading, self.window.as_mut()) else { return };
            let opacity = fade_opacity(since.elapsed().as_millis());
            if opacity.is_none() {
                self.fading = None;
            }
            if let Err(error) = window.set_opacity(opacity.unwrap_or(255)) {
                self.failed(format!("Overlay: fade: {error}"));
            }
        }

        fn hide(&mut self) {
            self.glow([0; 4], false);
            self.fading = None;
            self.tracked = None;
            if let Some(window) = self.window.as_mut() {
                window.hide();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::stubs::SeatMark;
    use super::*;

    #[test]
    fn the_marks_follow_the_game_and_not_a_window_brought_over_it() {
        let game = [200, 100, 1738, 1014];
        assert_eq!(moved_by(game, [260, 140, 1798, 1054]), Some((60, 40)), "the game was dragged");
        assert_eq!(moved_by(game, game), None, "it stayed");
        assert_eq!(moved_by(game, [0, 0, 1920, 1040]), None, "a browser brought over the game");
        assert_eq!(moved_by(game, [0, 0, 1920, 1080]), None, "the desktop, the game minimised");
    }

    #[test]
    fn seats_reach_the_overlay_as_boxes_with_their_marks() {
        let result = CheckResult {
            seats: vec![
                SeatMark { name: "示例坏人".into(), rect: Rect { x: 10, y: 20, w: 100, h: 30 }, kind: MarkKind::Blacklist { tags: vec!["挂机".into()] } },
                SeatMark { name: "小鹿".into(), rect: Rect { x: 10, y: 60, w: 100, h: 30 }, kind: MarkKind::Guest },
            ],
            button_box: Some(Rect { x: -1720, y: 300, w: 200, h: 40 }),
            ..CheckResult::default()
        };
        let shown = overlay_result(&result);
        assert_eq!(shown.button_box, Some([-1720, 300, -1520, 340]));
        assert_eq!(shown.game_box, None);
        assert_eq!(shown.seats[0].rect, [10, 20, 110, 50]);
        assert_eq!(shown.seats[0].kind, overlay::SeatKind::Blacklist { tags: vec!["挂机".into()] });
        assert_eq!(shown.seats[1].kind, overlay::SeatKind::Guest);
    }

    #[test]
    fn an_overlay_error_is_logged_once_and_the_list_stays_small() {
        let mut said = OnceEach::default();
        assert!(said.first("Overlay: fade: 拒绝访问"));
        // A fade that fails every 50 ms says so once.
        assert!((0..100).all(|_| !said.first("Overlay: fade: 拒绝访问")));
        assert!(said.first("Overlay: not moved: 拒绝访问"));
        for at in 0..100 {
            said.first(&format!("Overlay: not shown: {at}"));
        }
        assert_eq!(said.0.len(), SAID_MAX);
    }

    #[test]
    fn only_a_lobby_with_blacklist_players_glows() {
        let seat = |kind| SeatMark { name: "示例坏人".into(), rect: Rect { x: 0, y: 0, w: 10, h: 10 }, kind };
        let with = |kinds: Vec<MarkKind>| CheckResult { seats: kinds.into_iter().map(seat).collect(), ..CheckResult::default() };
        assert!(glows(&with(vec![MarkKind::Guest, MarkKind::Blacklist { tags: vec![] }])));
        assert!(!glows(&with(vec![MarkKind::Guest, MarkKind::None])), "嘉宾 alone: no red");
        assert!(!glows(&with(vec![])));
    }

    #[test]
    fn the_marks_fade_in_over_120_ms() {
        assert_eq!(fade_opacity(0), Some(0));
        assert_eq!(fade_opacity(60), Some(127));
        assert_eq!(fade_opacity(119), Some(252));
        assert_eq!(fade_opacity(120), None);
    }

    #[test]
    fn the_marks_wear_the_greeting_scenes_look() {
        // No scene greets it (不放, 随机 not settled): 经典's, the default (ui._dress_love's "classic").
        assert_eq!(look_of("").key, "classic");
        assert!(look_of("").marks.is_some(), "经典 draws its own marks");
        assert_eq!(look_of("lace").key, overlay::rose().key);
        assert_eq!(look_of("ice").key, overlay::look_for("ice").key);
        assert!(look_of("lyre").marks.is_some(), "竖琴清风 draws its own marks");
    }
}
