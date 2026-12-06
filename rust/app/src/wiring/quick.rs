//! The 场景 hotkey's quick play (ui.py play_quick_scene): the chosen 场景 at once, with no check, as a 嘉宾 lobby
//! would get it: the rose ring on 准备案件还原, the scene over the game, its music.

use super::flow::Flow;
use super::stubs::{CheckResult, Look, Rect, Stage, Target};

/// How long the marks stay up once the scene is over (ui.QUICK_HOLD_MS).
pub const QUICK_HOLD_S: f64 = 1.2;

/// 准备案件还原 on a 16:9 game screen (love_scenes.sample_stage's button, at 1920 x 1080).
pub fn button_on(game: Rect) -> Rect {
    let (sx, sy) = (f64::from(game.w) / 1920.0, f64::from(game.h) / 1080.0);
    let at = |v: f64, s: f64| (v * s).round() as i32;
    Rect { x: game.x + at(549.0, sx), y: game.y + at(749.0, sy), w: at(556.0, sx), h: at(94.0, sy) }
}

impl Flow {
    /// Why the quick play plays nothing now (_quick_refusal): before 使用声明, and while a real lobby is checked or
    /// its marks show.
    pub fn quick_refusal(&self) -> Option<&'static str> {
        if !self.mode.disclaimer {
            Some("使用声明 not agreed to")
        } else if self.check_started.is_some() {
            // Only a real check: in 自动 the 400 ms glance is busy most of the time.
            Some("a check runs")
        } else if self.marks_shown() {
            Some("a lobby's marks show")
        } else {
            None
        }
    }

    /// Plays `scene` over the last lobby's game, else where `place` finds the game (ui._quick_place: the window
    /// 直播姬 shows it with, the window under the pointer, or the pointer's screen), what that is, and the window
    /// 直播画面 mirrors (直播姬's capture, or the pointer's screen); pressed again it starts over. True when it played.
    pub fn quick_play(&mut self, scene: &str, place: impl FnOnce() -> (Rect, String, Rect), now: f64) -> bool {
        if let Some(why) = self.quick_refusal() {
            self.log.push(format!("场景 hotkey: nothing played ({why})."));
            return false;
        }
        self.end_quick();
        let (game, button, where_, frame) = match self.last_game {
            Some((game, button)) => (game, button, "the last lobby's game".to_string(), self.last_frame),
            None => {
                let (game, where_, frame) = place();
                (game, button_on(game), where_, Some(frame))
            }
        };
        let marks = CheckResult {
            header_found: true,
            button_box: Some(button),
            game_box: Some(game),
            game_area: Some(game),
            window_frame: frame,
            ..CheckResult::default()
        };
        self.ports.overlay.dress(scene);
        self.ports.overlay.show(button, &marks, Look::Liked, Target::Screen);
        self.ports.scenes.play(scene, Stage { game, button, target: Target::Screen });
        self.tune_with_scene(scene);
        self.tune_greets = false;
        // The music is the play's now, not 场景管理's preview's (that sees the music move on and lets it be).
        self.quick_turn = self.ports.player.music_turn();
        self.quick_until = Some(now + stage::clock::duration(scene) + QUICK_HOLD_S);
        self.log.push(format!("场景 hotkey: {scene} plays over {where_}."));
        true
    }

    /// The quick play cut short (by a check, by the hotkey again, by 基础模式, by 清空数据): its marks and scene come
    /// down, and its music stops too, unless ▶ on 场景管理 took the music over since (_end_quick_play()).
    pub fn end_quick(&mut self) {
        if self.quick_until.take().is_some() {
            let turn = self.quick_turn.take();
            self.ports.overlay.hide();
            self.stop_scene();
            if turn.is_some() && self.ports.player.music_turn() == turn {
                self.ports.player.stop_tune();
            }
        }
    }

    /// Its time is up (_end_quick_play(turn)): the marks come down, the music plays on. A scene that made its pictures
    /// first and started late keeps them up until it is over.
    pub(super) fn quick_over(&mut self, now: f64) {
        if self.ports.scenes.covers_screen() || self.ports.scenes.waiting() {
            self.quick_until = Some(now + QUICK_HOLD_S);
            return;
        }
        self.quick_until = None;
        self.quick_turn = None;
        self.ports.overlay.hide();
        self.stop_scene();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_sits_where_the_lobby_puts_it_on_a_16_by_9_game() {
        assert_eq!(button_on(Rect { x: 0, y: 0, w: 1920, h: 1080 }), Rect { x: 549, y: 749, w: 556, h: 94 });
        assert_eq!(button_on(Rect { x: -2560, y: 0, w: 2560, h: 1440 }), Rect { x: -1828, y: 999, w: 741, h: 125 });
    }
}
