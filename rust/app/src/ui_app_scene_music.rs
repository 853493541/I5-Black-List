//! 场景管理's 配乐 in the window (ui_effects.EffectsPage's sound part): the hotkey's ✓, 音量, the songs chosen, played,
//! deleted and uploaded (a long one cut in 选择片段), ▶ 播放 with its music, all through the app's music
//! (wiring::scene_music). A child of ui_app, so it reaches MainUi's own parts.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::time::Instant;

use app::wiring::scene_music::{self, with_music, MusicPort, Preview, ScenePlay, Trimming};
use slint::{ComponentHandle, ModelRc, VecModel};

use super::MainUi;
use crate::dialogs::trim::{clock, peaks, scaled, INSET, W};
use crate::guestedit::dialogs::{fill_manager, ManagerState};
use crate::guestedit::{SceneAction as S, TrimAction as T};
use crate::ui_dialogs::{self, About};
use crate::ui_events::UiEvent;
use crate::{SceneManagerDialog, SoundTrimDialog};

/// Two ✕ closer than this are a double-click's: the second would delete the song that moved up under it.
const DOUBLE_CLICK_S: f64 = 0.5;

/// 选择片段 open over 场景管理: the dialog and its sound.
struct TrimOpen {
    ui: SoundTrimDialog,
    trim: Trimming,
}

/// What 场景管理's sound keeps between the player's clicks.
pub(super) struct SceneSound {
    /// The app's music, lent by the runner (main.rs); None in tests that give none and in a build without sound.
    music: RefCell<Option<MusicPort>>,
    play: RefCell<ScenePlay>,
    /// The 场景 shown on the right, and a note about its 配乐 (warn: in red), said for the 场景 it was about.
    shown: RefCell<String>,
    note: RefCell<(String, bool, String)>,
    trim: RefCell<Option<TrimOpen>>,
    removed_at: Cell<f64>,
    muted: Cell<bool>,
    clock: Instant,
    /// Where the scenes' own tunes are (默认's length).
    pub assets: PathBuf,
}

impl SceneSound {
    pub fn new(assets: PathBuf) -> Self {
        Self {
            music: RefCell::default(),
            play: RefCell::default(),
            shown: RefCell::default(),
            note: RefCell::default(),
            trim: RefCell::default(),
            removed_at: Cell::new(f64::NEG_INFINITY),
            muted: Cell::new(false),
            clock: Instant::now(),
            assets,
        }
    }

    fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64()
    }
}

impl MainUi {
    /// The music 场景管理's ▶s and 选择片段 play through (main.rs: the runner's player).
    pub fn set_music(&self, port: MusicPort) {
        *self.sound.music.borrow_mut() = Some(port);
    }

    fn with_music<R>(&self, f: impl FnOnce(Option<&mut sound::music::ThemeMusic>) -> R) -> R {
        let port = self.sound.music.borrow().clone();
        with_music(port.as_ref(), f)
    }

    /// The 场景 场景管理 shows now.
    pub fn shown_scene(&self) -> String {
        self.sound.shown.borrow().clone()
    }

    /// 场景管理 just opened, on the hotkey's 场景: what a note said before is old news.
    pub(super) fn scenes_opened(&self) {
        let quick = self.store.borrow().settings.quick_scene.clone();
        *self.sound.shown.borrow_mut() = crate::guestedit::shown(&quick).to_string();
        *self.sound.note.borrow_mut() = Default::default();
        self.sound.muted.set(self.store.borrow().settings.sound_muted);
        self.refill_scenes();
    }

    /// 场景管理 as the store and its sound are now (_sync_marks, _sync_rows, sync_sound).
    fn refill_scenes(&self) {
        let current = self.current.borrow();
        let Some(ui) = current.as_ref().filter(|o| o.about == About::Scenes).and_then(|o| o.dialog::<SceneManagerDialog>()) else {
            return;
        };
        fill_manager(ui, &self.manager_state());
    }

    fn manager_state(&self) -> ManagerState {
        let shown = self.shown_scene();
        let play = self.sound.play.borrow();
        let (note, warn, about) = self.sound.note.borrow().clone();
        let told = about == shown;
        ManagerState {
            playing_row: play.row(),
            sounding: play.scene_playing(),
            note: if told { note } else { String::new() },
            note_warn: told && warn,
            ..ui_dialogs::manager_state(&self.store.borrow(), &shown, &self.sound.assets)
        }
    }

    fn tell(&self, text: &str, warn: bool) {
        *self.sound.note.borrow_mut() = (text.to_string(), warn, self.shown_scene());
    }

    fn preview_does(&self, todo: Vec<Preview>) {
        for step in todo {
            match step {
                Preview::Start => {
                    let key = self.shown_scene();
                    if let Some(note) = self.preview_click(&UiEvent::Scenes(S::Show(key))) {
                        self.notes.borrow_mut().push(note);
                    }
                }
                Preview::Hold => self.preview.borrow_mut().hold(),
                Preview::Go => self.preview.borrow_mut().go(),
            }
        }
    }

    /// Whatever a ▶ here started stopped, and 选择片段 closed (another dialog, × on 场景管理).
    pub(super) fn scenes_settle(&self) {
        let now = self.sound.now();
        let todo = self.with_music(|music| self.sound.play.borrow_mut().settle(true, music));
        drop(todo);
        self.close_trim(now);
    }

    /// One of 场景管理's or 选择片段's events: Some(changed) when done here (the store saved where it changed).
    pub(super) fn scene_action(&self, action: &S) -> Option<bool> {
        let now = self.sound.now();
        let key = self.shown_scene();
        match action {
            S::Show(new) => {
                // A click on a scene: shown, playing quietly; what a ▶ started stops, and a note about another goes.
                let todo = self.with_music(|music| self.sound.play.borrow_mut().settle(true, music));
                drop(todo);
                *self.sound.shown.borrow_mut() = crate::guestedit::shown(new).to_string();
                if let Some(note) = self.preview_click(&UiEvent::Scenes(action.clone())) {
                    self.notes.borrow_mut().push(note);
                }
            }
            S::GiveHotkey(new) => {
                // The hotkey plays that 场景 from now on; the one shown stays.
                let mut store = self.store.borrow_mut();
                store.settings.quick_scene = new.clone();
                if let Err(error) = store.save_settings() {
                    eprintln!("save: {error}");
                }
            }
            S::Play => {
                let todo = self.with_music(|music| self.sound.play.borrow_mut().play(now, &key, music));
                self.preview_does(todo);
            }
            S::Volume(key, volume) => {
                // Let go: saved for the 场景 the slider was on, and a moment of its sound at it, unless 静音.
                {
                    let mut store = self.store.borrow_mut();
                    store.set_scene_volume(key, i64::from(*volume));
                    if let Err(error) = store.save_settings() {
                        eprintln!("save: {error}");
                    }
                }
                self.notes.borrow_mut().push(format!("场景管理: {key} 音量 {volume}%"));
                let todo = self.with_music(|mut music| {
                    let todo = self.sound.play.borrow_mut().settle(false, music.as_deref_mut());
                    if let Some(music) = music.filter(|music| !music.muted) {
                        music.taste(key);
                    }
                    todo
                });
                self.preview_does(todo);
            }
            S::ChooseSong(row) => {
                // The 场景 plays it from now on; nothing plays now: ▶ does.
                let file = self.song_file(&key, *row).unwrap_or_default();
                if let Err(error) = self.store.borrow_mut().choose_scene_song(&key, &file) {
                    eprintln!("save: {error}");
                }
            }
            S::Listen(row) => {
                let path = self.song_file(&key, *row).map(|file| self.store.borrow().sound_dir().join(file));
                if *row > 0 && path.is_none() {
                    return Some(false);
                }
                let todo = self.with_music(|music| self.sound.play.borrow_mut().listen(now, &key, *row, path, music));
                self.preview_does(todo);
            }
            S::RemoveSong(row) => self.remove_song(now, &key, *row),
            S::Upload => self.upload(now, &key),
            S::Trim(step) => self.trim_step(now, step),
            S::Hotkey(_) | S::Close => return None,
        }
        self.refill_scenes();
        Some(false)
    }

    /// The file of the song on `row` (1 for the first), None for 默认 or no such row.
    fn song_file(&self, key: &str, row: usize) -> Option<String> {
        let at = row.checked_sub(1)?;
        self.store.borrow().scene_songs(key).get(at).map(|song| song.file.clone())
    }

    /// ✕ beside a song: it gone, its file too, and 默认 played if it was the one chosen.
    fn remove_song(&self, now: f64, key: &str, row: usize) {
        if now - self.sound.removed_at.get() < DOUBLE_CLICK_S {
            return;
        }
        let Some(file) = self.song_file(key, row) else { return };
        self.sound.removed_at.set(now);
        let todo = self.with_music(|mut music| {
            if let Some(music) = music.as_deref_mut() {
                music.stop();
            }
            self.sound.play.borrow_mut().settle(false, music)
        });
        self.preview_does(todo);
        let own = self.store.borrow().sound_dir().join(&file);
        // Held by something else: the next song for this 场景 takes another name.
        let _ = std::fs::remove_file(own);
        if let Err(error) = self.store.borrow_mut().remove_scene_song(key, &file) {
            eprintln!("save: {error}");
        }
    }

    /// 上传: a sound or video of the player's, one more song for the shown 场景 (up to three), the one it plays from
    /// then on. One longer than a 场景's sound may be is cut to the part picked in 选择片段.
    fn upload(&self, now: f64, key: &str) {
        if self.store.borrow().scene_songs(key).len() >= data::store::sounds::MAX_SONGS || self.sound.trim.borrow().is_some() {
            return;
        }
        let name = crate::guestedit::SCENES.iter().find(|(k, _, _)| *k == key).map_or(key, |(_, name, _)| *name);
        let Some(source) = pick_sound(&format!("给「{name}」上传配乐"), self.window.window()) else { return };
        self.upload_from(now, key, &source);
    }

    /// The file chosen for 上传 read: kept at once when short, else 选择片段 opened on it.
    pub(super) fn upload_from(&self, now: f64, key: &str, source: &Path) {
        let file_name = source.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let decoded = match sound::decode(source) {
            Ok(decoded) => decoded,
            Err(error) => {
                self.tell(error.message(), true);
                return;
            }
        };
        self.tell("", false);
        if decoded.seconds <= sound::level::CLIP_S {
            self.keep(key, &file_name, &decoded, 0.0, sound::level::CLIP_S);
            return;
        }
        let muted = self.with_music(|music| music.is_none_or(|music| music.muted || music.level(key) <= 0));
        let trim = Trimming::new(key, &file_name, decoded, scene_music::trial_folder(), muted);
        match SoundTrimDialog::new() {
            Ok(ui) => {
                self.wire_trim(&ui, &trim);
                if ui.show().is_ok() {
                    ui_dialogs::place(ui.window());
                }
                *self.sound.trim.borrow_mut() = Some(TrimOpen { ui, trim });
                // The sound plays from its start as the dialog opens: the player listens for the part.
                self.trim_step(now, &T::ToggleSong);
            }
            Err(error) => eprintln!("dialog: {error}"),
        }
    }

    fn wire_trim(&self, ui: &SoundTrimDialog, trim: &Trimming) {
        let send = self.bus.sender(|step: T| UiEvent::Scenes(S::Trim(step)));
        let send = std::rc::Rc::new(send);
        ui.set_file_name(trim.name.as_str().into());
        let columns = (W - 2.0 * INSET) as usize;
        ui.set_peaks(ModelRc::new(VecModel::from(scaled(&peaks(&trim.decoded.samples, columns)))));
        ui.set_duration(trim.strip.duration as f32);
        ui.set_muted(trim.muted);
        ui.set_cut_label(format!("截取刚听到的 {} 秒", trim.strip.limit).into());
        let s = send.clone();
        ui.on_pressed(move |x| s(T::Press(x)));
        let s = send.clone();
        ui.on_dragged(move |x| s(T::Drag(x)));
        let s = send.clone();
        ui.on_released(move |x| s(T::Release(x)));
        let s = send.clone();
        ui.on_toggle_song(move || s(T::ToggleSong));
        let s = send.clone();
        ui.on_cut(move || s(T::Cut));
        let s = send.clone();
        ui.on_nudge(move |step| s(T::Nudge(step)));
        let s = send.clone();
        ui.on_toggle_preview(move || s(T::TogglePreview));
        let s = send.clone();
        ui.on_ok(move || s(T::Ok));
        ui.on_closed(move || send(T::Close));
    }

    /// One of 选择片段's events, then the dialog as its sound is.
    fn trim_step(&self, now: f64, step: &T) {
        let accepted = {
            let mut open = self.sound.trim.borrow_mut();
            let Some(TrimOpen { trim, .. }) = open.as_mut() else { return };
            let port = self.sound.music.borrow().clone();
            with_music(port.as_ref(), |music| {
                match step {
                    T::Press(x) => trim.press(now, f64::from(*x), music),
                    T::Drag(x) => trim.drag(now, f64::from(*x), music),
                    T::Release(x) => trim.release(now, f64::from(*x), music),
                    T::ToggleSong => trim.toggle_song(now, music),
                    T::Cut => trim.cut(now, music),
                    T::Nudge(step) => trim.nudge(f64::from(*step) * sound::trim::NUDGE_S, music),
                    T::TogglePreview => trim.toggle_preview(now, music),
                    // 确定: the part kept, unless it cannot be (why says so).
                    T::Ok => return trim.accept(now, music).map(Some),
                    T::Close => return Some(None),
                }
                None
            })
        };
        match accepted {
            Some(Some((start, length))) => {
                let open = self.sound.trim.borrow_mut().take();
                if let Some(TrimOpen { ui, trim }) = open {
                    let _ = ui.hide();
                    self.keep(&trim.key, &trim.name, &trim.decoded, start, length);
                }
            }
            Some(None) => self.close_trim(now),
            None => self.show_trim(now),
        }
    }

    fn show_trim(&self, now: f64) {
        let open = self.sound.trim.borrow();
        let Some(TrimOpen { ui, trim }) = open.as_ref() else { return };
        let head = trim.head(now);
        ui.set_start(trim.strip.start as f32);
        ui.set_length(trim.strip.length as f32);
        ui.set_playhead(head as f32);
        ui.set_trial(trim.trial(now).map_or(-1.0, |at| at as f32));
        ui.set_running(trim.running);
        ui.set_previewing(trim.playing);
        ui.set_why(trim.why.as_str().into());
        ui.set_where(format!("{} / {}", clock(head), clock(trim.strip.duration)).into());
    }

    /// 选择片段 gone without a part kept: nothing it started plays on.
    fn close_trim(&self, now: f64) {
        let open = self.sound.trim.borrow_mut().take();
        if let Some(TrimOpen { ui, mut trim }) = open {
            self.with_music(|music| trim.quiet(now, music));
            let _ = ui.hide();
        }
    }

    /// The part picked kept as one more of the 场景's songs, the one it plays, its 音量 as it was; nothing plays.
    fn keep(&self, key: &str, name: &str, decoded: &sound::Decoded, start: f64, length: f64) {
        let folder = self.store.borrow().sound_dir();
        let todo = self.with_music(|mut music| {
            if let Some(music) = music.as_deref_mut() {
                music.stop();
            }
            self.sound.play.borrow_mut().settle(false, music)
        });
        self.preview_does(todo);
        let kept = match sound::save_clip(decoded, &sound::song_name(key, &folder), &folder, start, length) {
            Ok(kept) => kept,
            Err(error) => {
                self.tell(error.message(), true);
                self.refill_scenes();
                return;
            }
        };
        let ms = |seconds: f64| (seconds * 1000.0).round() / 1000.0;
        let song = data::store::sounds::Song {
            file: kept.path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
            name: name.to_string(),
            start: Some(ms(kept.start_s)),
            length: Some(ms(kept.length_s)),
        };
        if let Err(error) = self.store.borrow_mut().add_scene_song(key, song) {
            eprintln!("save: {error}");
        }
        self.refill_scenes();
    }

    /// The window's 50 ms turn: ▶ 播放's music starts with its scene, what plays ends by itself, 静音 stops it, the
    /// row's wave moves and 选择片段's playhead goes on.
    pub(super) fn scenes_tick(&self) {
        if self.about() != Some(About::Scenes) {
            return;
        }
        let now = self.sound.now();
        let key = self.shown_scene();
        let mut changed = false;
        let starting = self.sound.play.borrow().starting();
        // The scene's pictures came (or none will: no preview, nothing being made): its music starts with them.
        let came = starting && (self.preview.borrow_mut().ready() || self.preview.borrow().key().is_none());
        if came {
            let duration = self.preview.borrow().duration().unwrap_or(0.0);
            self.with_music(|music| self.sound.play.borrow_mut().scene_started(now, &key, duration, music));
            changed = true;
        }
        let muted = self.store.borrow().settings.sound_muted;
        let todo = self.with_music(|music| {
            let mut play = self.sound.play.borrow_mut();
            if muted && play.busy() {
                play.settle(true, music)
            } else {
                play.tick(now, music)
            }
        });
        changed |= !todo.is_empty() || (self.sound.play.borrow().row().is_none() && self.wave_row_shown());
        self.preview_does(todo);
        if muted != self.sound.muted.replace(muted) {
            changed = true;
        }
        if changed {
            self.refill_scenes();
        }
        self.move_wave(now);
        let ended = {
            let mut open = self.sound.trim.borrow_mut();
            open.as_mut().map(|o| {
                let was = (o.trim.running, o.trim.playing);
                o.trim.advance(now);
                was != (o.trim.running, o.trim.playing) || o.trim.running || o.trim.playing
            })
        };
        if ended == Some(true) {
            self.show_trim(now);
        }
    }

    /// Whether 场景管理 still shows a row playing (its sound ended by itself since).
    fn wave_row_shown(&self) -> bool {
        let current = self.current.borrow();
        let Some(ui) = current.as_ref().and_then(|o| o.dialog::<SceneManagerDialog>()) else { return false };
        slint::Model::iter(&ui.get_songs()).any(|song| song.playing || song.paused)
    }

    fn move_wave(&self, now: f64) {
        if self.sound.play.borrow().row().is_none_or(|(_, paused)| paused) {
            return;
        }
        let current = self.current.borrow();
        if let Some(ui) = current.as_ref().and_then(|o| o.dialog::<SceneManagerDialog>()) {
            let levels: Vec<f32> = sound::trim::wave_levels(now).iter().map(|&l| l as f32).collect();
            ui.set_wave_levels(ModelRc::new(VecModel::from(levels)));
        }
    }
}

/// The open-file dialog for 上传 (QFileDialog.getOpenFileName): a sound or video.
#[cfg(windows)]
fn pick_sound(title: &str, owner: &slint::Window) -> Option<PathBuf> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let slint_handle = owner.window_handle();
    let hwnd = match slint_handle.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
        _ => 0,
    };
    win::file_dialog::open_file(hwnd, title, "声音或视频", sound::import::FILTER)
}

#[cfg(not(windows))]
fn pick_sound(_title: &str, _owner: &slint::Window) -> Option<PathBuf> {
    None
}

#[cfg(test)]
#[path = "ui_app_scene_music_tests.rs"]
mod tests;
