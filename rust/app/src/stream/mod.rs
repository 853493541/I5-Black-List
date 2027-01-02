//! 直播模式, the stream side of the UI.
//!
//! What the player sees while 直播模式 is on:
//! - [`StreamPanel`](ui/stream/panel.slint): the 检查 panel's 直播模式 row, right of its name: 关闭 | 开启,
//!   the ⓘ that opens the guide, and 直播姬's state in words (green when it shows 直播画面, red and
//!   underlined until it does). ui-shell places it in the row; [`row_status`] fills its words.
//! - `StreamGuideDialog` (ui/stream/guide.slint): 直播模式说明, what viewers see and how to add the window in
//!   直播姬. It opens from the ⓘ, and by itself the first time 直播模式 is turned on ([`on_choice`]).
//! - `StreamMirrorWindow` (ui/stream/mirror.slint): 直播画面, the window a streaming app captures. The marks
//!   are copied into it where they are on the game, never the card with the 黑名单 names. Its size and
//!   where it sits are [`mirror`]; the marks themselves are the overlay package's pictures.
//! - Masked 黑名单 names: always while 直播模式 is on ([`names_hidden`], [`masked_name`]).
//!
//! Actions the app performs go out as [`StreamAction`]; app-wiring runs them.

// The app is a binary and app-wiring does not call this yet: nothing here counts as dead meanwhile.
#![allow(dead_code)]

pub mod mirror;
pub mod render;

/// 直播姬's state, from the livehime package (its detection and its scene file).
// stub: livehime
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LivehimeState {
    /// 直播姬 is not running.
    NotFound,
    /// 直播姬 runs, and its current scene does not show 直播画面 yet, for this reason.
    Found(SceneIssue),
    /// The current scene shows 直播画面, nothing of the game's over it.
    Capturing,
    /// Its log or scene could not be read: the row says nothing, the log has it.
    Error(String),
}

/// Why 直播姬's current scene does not show 直播画面.
// stub: livehime
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneIssue {
    /// The scene is not known yet: nothing is said.
    Unknown,
    /// No capture of 直播画面 in the scene.
    Missing,
    /// It is there, hidden: the eye in 直播姬's list.
    Hidden,
    /// The game's capture is over it, so the marks are under the game.
    Behind,
}

/// How the state's words are drawn: green, or red and underlined.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    Ok,
    #[default]
    Warn,
}

/// The window's title, as 直播姬 lists it.
pub const TITLE: &str = app::wiring::area::STREAM_TITLE;
/// How often the marks are copied, in ms.
pub const FRAME_MS: u64 = 45;
/// After the window shows or moves, before Windows is asked whether it captures it.
pub const ASK_MS: u64 = 300;
/// How often 直播姬's scene file is read again.
pub const FOLLOW_MS: u64 = 3_000;
/// How often 直播姬's state is checked while 直播模式 is on.
pub const WATCH_MS: u64 = 2_000;

/// When 直播姬 is looked at: every WATCH_MS while 直播模式 is on, and
/// at once when the mode changes (at start, 关闭 / 开启, 清空数据) or, while it is on, a check finds the game's window
/// somewhere new.
#[derive(Default)]
pub struct Watch {
    seen: Option<(bool, Option<(i32, i32)>)>,
    looked: Option<std::time::Instant>,
}

impl Watch {
    /// Whether to look now, given the mode and the game's point from the last check.
    pub fn due(&mut self, on: bool, point: Option<(i32, i32)>, now: std::time::Instant) -> bool {
        let changed = match self.seen {
            None => true,
            Some((was_on, was_point)) => was_on != on || (on && was_point != point),
        };
        let tick = on && self.looked.is_none_or(|at| now.duration_since(at).as_millis() >= u128::from(WATCH_MS));
        if !(changed || tick) {
            return false;
        }
        self.seen = Some((on, point));
        self.looked = Some(now);
        true
    }
}

impl LivehimeState {
    /// win::livehime's answer; None, not known yet, says nothing.
    pub fn from_status(status: Option<win::livehime::Status>) -> LivehimeState {
        use win::livehime::Status;
        match status {
            None => Self::Found(SceneIssue::Unknown),
            Some(Status::Ok) => Self::Capturing,
            Some(Status::Closed) => Self::NotFound,
            Some(Status::Missing) => Self::Found(SceneIssue::Missing),
            Some(Status::Hidden) => Self::Found(SceneIssue::Hidden),
            Some(Status::Behind) => Self::Found(SceneIssue::Behind),
        }
    }

    /// The key of this state for the log, "" for one that says nothing.
    pub fn key(&self) -> &'static str {
        match self {
            Self::NotFound => "closed",
            Self::Capturing => "ok",
            Self::Found(SceneIssue::Missing) => "missing",
            Self::Found(SceneIssue::Hidden) => "hidden",
            Self::Found(SceneIssue::Behind) => "behind",
            Self::Found(SceneIssue::Unknown) | Self::Error(_) => "",
        }
    }

    /// Everything said of this state, "" when nothing is.
    pub fn words(&self) -> &'static str {
        match self.key() {
            "ok" => "✓ 已连上直播姬",
            "missing" => "直播姬里还没加「直播画面」",
            "hidden" => "「直播画面」被隐藏了，让它显示，再切换一次直播姬场景",
            "behind" => "「直播画面」要放在游戏上面，拖上去，再切换一次直播姬场景",
            "closed" => "直播姬没有打开",
            _ => "",
        }
    }

    pub fn tone(&self) -> Tone {
        if *self == Self::Capturing {
            Tone::Ok
        } else {
            Tone::Warn
        }
    }
}

/// What the row says, without how to set it right after the comma.
pub fn said_first(words: &str) -> &str {
    words.split('，').next().unwrap_or_default()
}

/// The 直播模式 row's words and tone; None hides them (their room is kept). None while 直播模式 is off.
pub fn row_status(stream_mode: bool, state: &LivehimeState) -> Option<(String, Tone)> {
    let words = said_first(state.words());
    (stream_mode && !words.is_empty()).then(|| (words.to_string(), state.tone()))
}

/// 黑名单's names masked: by the eye, or always while 直播模式 is on.
pub fn names_hidden(eye_closed: bool, stream_mode: bool) -> bool {
    eye_closed || stream_mode
}

/// First character, then a star for every character after it, and always at least one star.
pub fn masked_name(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => format!("{first}{}", "*".repeat(chars.count().max(1))),
    }
}

/// A 黑名单 name as shown on a page that may be on stream: masked whenever the pages mask it.
pub fn listed(name: &str, eye_closed: bool, stream_mode: bool) -> String {
    if names_hidden(eye_closed, stream_mode) {
        masked_name(name)
    } else {
        name.to_string()
    }
}

/// What the app must do for the stream UI; app-wiring performs these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StreamAction {
    /// Save `stream_mode` and open or close 直播画面; start or stop watching 直播姬 every [`WATCH_MS`].
    SetStreamMode(bool),
    /// Save `stream_guided = true` (the guide has been shown once).
    MarkGuided,
    /// Open `StreamGuideDialog`.
    ShowGuide,
    /// In 基础模式: end a 场景 hotkey play, its marks now go where a check's go.
    EndQuickPlay,
    /// Put the marks where [`overlay_target`] says.
    SyncOverlayTarget,
    /// Mask or unmask 黑名单's names on the pages (黑名单, 记录) and lock the eye while 直播模式 is on.
    SyncNameHiding,
    /// Check 直播姬's state now and show it with [`row_status`].
    CheckSetup,
}

/// Where the marks go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayTarget {
    /// Over the game (完整模式).
    Screen,
    /// Made but never put on the screen, only into 直播画面 (基础模式 with 直播模式).
    Stream,
    /// Nowhere (基础模式).
    Nowhere,
}

pub fn overlay_target(safe_mode: bool, stream_mode: bool) -> OverlayTarget {
    match (safe_mode, stream_mode) {
        (false, _) => OverlayTarget::Screen,
        (true, true) => OverlayTarget::Stream,
        (true, false) => OverlayTarget::Nowhere,
    }
}

/// 直播模式 turned on or off, in the order the app does it.
pub fn set_stream_mode(on: bool, safe_mode: bool) -> Vec<StreamAction> {
    let mut actions = vec![StreamAction::SetStreamMode(on)];
    if safe_mode {
        actions.push(StreamAction::EndQuickPlay);
    }
    actions.extend([StreamAction::SyncOverlayTarget, StreamAction::SyncNameHiding, StreamAction::CheckSetup]);
    actions
}

/// 关闭 | 开启 clicked: the first time it is turned on, the guide comes with it.
pub fn on_choice(on: bool, guided: bool, safe_mode: bool) -> Vec<StreamAction> {
    let mut actions = set_stream_mode(on, safe_mode);
    if on && !guided {
        actions.extend([StreamAction::MarkGuided, StreamAction::ShowGuide]);
    }
    actions
}

#[cfg(test)]
mod tests;
