//! settings.json: every 设置 the store keeps, read from any version's file and written as v1.0.1 reads it.

use super::saved::Fields;
use super::sounds::{self, Sounds};
use super::text::{clean_stored_name, clean_tag, parse_hotkey, shown, two_keys, MAX_NAME, SCENE_KEYS, TAGS};
use crate::import::read_game_words;
use common::text::head;
use serde::{Deserialize, Serialize, Serializer};
use std::path::Path;

pub const DEFAULT_COLUMN_WIDTHS: [i64; 4] = [200, 176, 340, 120];
pub const DEFAULT_HOTKEY: &str = "Alt+1";
pub const DEFAULT_EFFECT_HOTKEY: &str = "Alt+F12";
pub const MAX_CUSTOM_TAGS: usize = 24;

/// The accent colour picked in 1.x. 2.0 has no such choice and only keeps it, for a player who goes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    #[serde(rename = "蓝色")]
    Blue,
    #[serde(rename = "棕色")]
    Brown,
    #[serde(rename = "紫色")]
    Purple,
    #[serde(rename = "绿色")]
    Green,
    #[serde(rename = "红色")]
    Red,
}

/// 主题: 浅色, 深色 or 跟随系统.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    Light,
    Dark,
    System,
}

impl Appearance {
    /// Whether the app is drawn dark; `system_dark` is asked only for 跟随系统.
    pub fn is_dark(self, system_dark: impl FnOnce() -> bool) -> bool {
        match self {
            Appearance::Light => false,
            Appearance::Dark => true,
            Appearance::System => system_dark(),
        }
    }
}

/// What the player agreed to once and is not asked again: 完整模式, and 自动检查 (asked by 1.x only, kept for it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Consent {
    Full,
    Auto,
}

/// The fields are in the file's order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Settings {
    pub hotkey: String,
    pub auto_capture: bool,
    pub auto_resume: bool,
    pub save_debug_frames: bool,
    pub panel_pos: Option<(i64, i64)>,
    pub window_size: Option<(i64, i64)>,
    pub window_geometry: String,
    pub theme: Theme,
    pub appearance: Appearance,
    pub player_name: String,
    pub custom_tags: Vec<String>,
    pub hidden_tags: Vec<String>,
    pub column_order: Vec<i64>,
    pub column_widths: Vec<i64>,
    pub names_hidden: bool,
    pub env_checked: String,
    pub welcomed: bool,
    pub close_to_tray: bool,
    pub safe_mode: bool,
    pub sound_muted: bool,
    #[serde(flatten, serialize_with = "sounds::save")]
    pub scene_sounds: Sounds,
    pub quick_scene: String,
    pub effect_hotkey: String,
    /// A saved hotkey that cannot be used any more, said once at open.
    #[serde(skip)]
    pub dropped_hotkey: String,
    #[serde(skip)]
    pub dropped_effect_hotkey: String,
    #[serde(serialize_with = "on_or_empty")]
    pub stream_mode: bool,
    pub consented: Vec<Consent>,
    pub disclaimer_accepted: bool,
    pub stream_guided: bool,
    /// 设置 › 游戏词: the player's own game words, kept out of the 标签 import suggests (new in 2.0). With none the
    /// file is v1.0.1's, byte for byte.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub game_words: Vec<String>,
    /// 设置 › 直播黑名单 (new in 2.0): true shows viewers no 黑名单 card, as v1.0.1 did; false (the default) shows the card
    /// with 玩家一, 玩家二 and the tags in place of the names.
    #[serde(rename = "stream_card", skip_serializing_if = "is_false", serialize_with = "off")]
    pub stream_card_off: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            hotkey: DEFAULT_HOTKEY.into(),
            auto_capture: false,
            auto_resume: false,
            save_debug_frames: false,
            panel_pos: None,
            window_size: None,
            window_geometry: String::new(),
            theme: Theme::default(),
            appearance: Appearance::default(),
            player_name: String::new(),
            custom_tags: Vec::new(),
            hidden_tags: Vec::new(),
            column_order: vec![0, 1, 2, 3],
            column_widths: DEFAULT_COLUMN_WIDTHS.to_vec(),
            names_hidden: false,
            env_checked: String::new(),
            welcomed: false,
            close_to_tray: true,
            safe_mode: true,
            sound_muted: false,
            scene_sounds: Sounds::new(),
            quick_scene: "classic".into(),
            effect_hotkey: DEFAULT_EFFECT_HOTKEY.into(),
            dropped_hotkey: String::new(),
            dropped_effect_hotkey: String::new(),
            stream_mode: false,
            consented: Vec::new(),
            disclaimer_accepted: false,
            stream_guided: false,
            game_words: Vec::new(),
            stream_card_off: false,
        }
    }
}

/// 直播模式 in the file: "on", or "" for off.
fn on_or_empty<S: Serializer>(on: &bool, out: S) -> Result<S::Ok, S::Error> {
    out.serialize_str(if *on { "on" } else { "" })
}

fn off<S: Serializer>(_: &bool, out: S) -> Result<S::Ok, S::Error> {
    out.serialize_str("off")
}

fn is_false(flag: &bool) -> bool {
    !flag
}

/// A saved hotkey as two keys, and what was saved when it cannot be used (then it is the default).
fn usable_hotkey(saved: &str, default: &str) -> (String, String) {
    match parse_hotkey(&two_keys(saved)) {
        Some((keys, _)) => (keys, String::new()),
        None => (default.into(), saved.into()),
    }
}

/// What v0.9.14 and older kept for all 场景 at once: 声音's level, and 嘉宾 › 场景 turned off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedSound {
    pub volume: i64,
    pub scenes_off: bool,
}

impl SharedSound {
    pub fn read(saved: &Fields) -> SharedSound {
        let scenes_off = saved.text("love_scene").as_deref() == Some("off");
        SharedSound { volume: saved.get("sound_volume").map_or(100, sounds::volume), scenes_off }
    }
}

impl Settings {
    /// The settings of a file, the player's songs looked up in `sound_folder`.
    pub fn read(saved: &Fields, sound_folder: &Path) -> Settings {
        let flag = |key: &str, default: bool| saved.get(key).unwrap_or(default);
        let text = |key: &str| saved.text(key).unwrap_or_default();
        let scene = shown(&text("quick_scene"));
        let agreed = saved.texts("consented").unwrap_or_default();
        let agreed = |to: &str| agreed.iter().any(|kept| kept == to);
        let default = Settings::default();
        let mut settings = Settings {
            auto_capture: flag("auto_capture", false),
            auto_resume: flag("auto_resume", false),
            save_debug_frames: flag("save_debug_frames", false),
            panel_pos: saved.get("panel_pos"),
            window_size: saved
                .get("window_size")
                .filter(|(width, height): &(i64, i64)| *width > 0 && *height > 0)
                .map(|(width, height)| (width.max(900), height.max(560))),
            window_geometry: text("window_geometry"),
            theme: saved.get("theme").unwrap_or_default(),
            appearance: saved.get("appearance").unwrap_or_default(),
            player_name: head(&clean_stored_name(&text("player_name")), MAX_NAME).into(),
            column_order: saved.get("column_order").filter(each_column_once).map_or(default.column_order, |order| order.to_vec()),
            column_widths: saved
                .get("column_widths")
                .filter(|widths: &[i64; 4]| widths.iter().all(|width| (72..=2000).contains(width)))
                .map_or(default.column_widths, |widths| widths.to_vec()),
            names_hidden: flag("names_hidden", false),
            env_checked: text("env_checked"),
            welcomed: flag("welcomed", true),
            close_to_tray: flag("close_to_tray", true),
            safe_mode: flag("safe_mode", true) || !agreed("full"),
            sound_muted: flag("sound_muted", text("love_music") == "off"),
            scene_sounds: sounds::read(saved, sound_folder),
            quick_scene: if SCENE_KEYS.contains(&scene.as_str()) { scene } else { default.quick_scene },
            stream_mode: matches!(text("stream_mode").as_str(), "on" | "key" | "alpha"),
            consented: [("full", Consent::Full), ("auto", Consent::Auto)].into_iter().filter(|(to, _)| agreed(to)).map(|(_, to)| to).collect(),
            disclaimer_accepted: flag("disclaimer_accepted", false),
            stream_guided: flag("stream_guided", false),
            game_words: read_game_words(saved.texts("game_words").unwrap_or_default().iter().map(String::as_str)),
            stream_card_off: text("stream_card") == "off",
            ..Settings::default()
        };
        if settings.safe_mode {
            // 基础模式 has no 自动检查: it waits for 完整模式 to come back.
            settings.auto_resume |= settings.auto_capture;
            settings.auto_capture = false;
        }
        settings.read_hotkeys(saved);
        for tag in saved.texts("hidden_tags").unwrap_or_default().iter().map(|tag| clean_tag(tag)) {
            if TAGS.contains(&tag.as_str()) && !settings.hidden_tags.contains(&tag) {
                settings.hidden_tags.push(tag);
            }
        }
        for tag in saved.texts("custom_tags").unwrap_or_default() {
            settings.add_custom_tag(&tag);
        }
        settings
    }

    /// Both hotkeys. One set by the player wins over a default that is the same.
    fn read_hotkeys(&mut self, saved: &Fields) {
        let own = saved.text("hotkey").filter(|keys| !keys.is_empty());
        (self.hotkey, self.dropped_hotkey) = usable_hotkey(own.as_deref().unwrap_or(DEFAULT_HOTKEY), DEFAULT_HOTKEY);
        let effect = saved.text("effect_hotkey").unwrap_or_else(|| DEFAULT_EFFECT_HOTKEY.into());
        (self.effect_hotkey, self.dropped_effect_hotkey) =
            if effect.is_empty() { Default::default() } else { usable_hotkey(&effect, DEFAULT_EFFECT_HOTKEY) };
        if self.hotkey == self.effect_hotkey {
            if own.is_some() && self.dropped_hotkey.is_empty() {
                self.effect_hotkey.clear();
            } else {
                self.hotkey.clear();
            }
        }
    }

    /// The built-in tags not hidden, then the player's own.
    pub fn tag_catalog(&self) -> Vec<String> {
        let mut names: Vec<String> = TAGS.iter().filter(|t| !self.hidden_tags.iter().any(|h| h == *t)).map(|t| t.to_string()).collect();
        for tag in &self.custom_tags {
            if !names.contains(tag) {
                names.push(tag.clone());
            }
        }
        names
    }

    /// False for a tag that is none, is there already, or is one too many.
    pub fn add_custom_tag(&mut self, raw: &str) -> bool {
        let tag = clean_tag(raw);
        if tag.is_empty() || self.tag_catalog().contains(&tag) {
            return false;
        }
        if TAGS.contains(&tag.as_str()) {
            self.hidden_tags.retain(|t| *t != tag);
        } else if self.custom_tags.len() >= MAX_CUSTOM_TAGS {
            return false;
        } else {
            self.custom_tags.push(tag);
        }
        true
    }
}

fn each_column_once(order: &[i64; 4]) -> bool {
    (0..4).all(|column| order.contains(&column))
}
