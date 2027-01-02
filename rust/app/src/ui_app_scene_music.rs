//! 场景管理's 配乐 in the window: the hotkey's ✓, 音量, the songs chosen, played,
//! deleted and uploaded (a long one cut in 选择片段), ▶ 播放 with its music, all through the app's music
//! (wiring::scene_music). A child of ui_app, so it reaches MainUi's own parts.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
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

/// A file whose reader died.
const UNREADABLE: sound::ImportError = sound::ImportError::Player("这个文件放不了");

/// 选择片段 open over 场景管理: the dialog and its sound.
struct TrimOpen {
    ui: SoundTrimDialog,
    trim: Trimming,
}

/// A file 上传 picked, being read on a thread of its own (a video can take seconds): the 场景 it is for, its name, and
/// where its sound comes. Let go of (场景管理 closed, another file picked), what comes is dropped.
struct Reading {
    key: String,
    file_name: String,
    sound: Receiver<Result<sound::Decoded, sound::ImportError>>,
}

/// What 场景管理's sound keeps between the player's clicks.
pub(super) struct SceneSound {
    /// The app's music, lent by the runner (main.rs); None in tests that give none and in a build without sound.
    music: RefCell<Option<MusicPort>>,
    play: RefCell<ScenePlay>,
    /// The 场景 shown on the right, and a note about its 配乐 (warn: in red), said for the 场景 it was about.
    pub(super) shown: RefCell<String>,
    note: RefCell<(String, bool, String)>,
    trim: RefCell<Option<TrimOpen>>,
    removed_at: Cell<f64>,
    muted: Cell<bool>,
    clock: Instant,
    /// Where the scenes' own tunes are (默认's length).
    pub assets: PathBuf,
    /// The 场景 hotkey's box waits for a key, and what is said under it (a key that will not do, or one an earlier
    /// version took).
    pub key_waiting: Cell<bool>,
    pub key_note: RefCell<String>,
    /// The note is about the hotkey as it stands (a key an earlier version took, 检查 on its key): it stays as
    /// 场景管理 opens again; one about a key once pressed goes.
    pub key_held: Cell<bool>,
    /// Out of sight (the window minimised, or another program in front), the preview rests, held still by this
    /// and not by ⏸; `sight` says whether the dialog is in sight (tests give their own).
    rested: Cell<bool>,
    pub sight: RefCell<SightFn>,
    reading: RefCell<Option<Reading>>,
}

/// What says whether a window is in sight.
pub type SightFn = Box<dyn Fn(&slint::Window) -> Sight>;

/// Whether 场景管理 can be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sight {
    Seen,
    /// Another program in front: the preview rests, a sound ▶ started plays on.
    Behind,
    /// The window minimised: the preview rests and nothing a ▶ started plays on.
    Minimised,
}

/// The main window's sight as Windows has it.
fn sight_of(window: &slint::Window) -> Sight {
    if window.is_minimized() {
        return Sight::Minimised;
    }
    #[cfg(windows)]
    if !win::float::foreground_is_ours() {
        return Sight::Behind;
    }
    Sight::Seen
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
            key_waiting: Cell::new(false),
            key_note: RefCell::default(),
            key_held: Cell::new(false),
            rested: Cell::new(false),
            sight: RefCell::new(Box::new(sight_of)),
            reading: RefCell::default(),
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

    /// 场景管理 just opened, on the 场景 it showed last (the hotkey's the first time):
    /// what a note said before, about a 配乐 or a key once pressed, is old news, and the
    /// hotkey's box no longer waits.
    pub(super) fn scenes_opened(&self) {
        if self.sound.shown.borrow().is_empty() {
            let quick = self.store.borrow().settings.quick_scene.clone();
            *self.sound.shown.borrow_mut() = crate::guestedit::shown(&quick).to_string();
        }
        *self.sound.note.borrow_mut() = Default::default();
        if !self.sound.key_held.get() {
            self.sound.key_note.borrow_mut().clear();
        }
        self.sound.key_waiting.set(false);
        self.sound.muted.set(self.store.borrow().settings.sound_muted);
        self.refill_scenes();
    }

    /// 场景管理 as the store and its sound are now.
    pub(super) fn refill_scenes(&self) {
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
            // A key pressed in the box is said first; else the 场景 key another program holds (held, as v1.0.1).
            key_note: Some(self.sound.key_note.borrow().clone()).filter(|note| !note.is_empty()).unwrap_or_else(|| self.scene_taken_note.borrow().clone()),
            hotkey_waiting: self.sound.key_waiting.get(),
            ..ui_dialogs::manager_state(&self.store.borrow(), &shown, &self.sound.assets)
        }
    }

    fn tell(&self, key: &str, text: &str, warn: bool) {
        *self.sound.note.borrow_mut() = (text.to_string(), warn, key.to_string());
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
        *self.sound.reading.borrow_mut() = None;
        self.sound.key_waiting.set(false);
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
            S::Upload => self.upload(&key),
            S::Trim(step) => self.trim_step(now, step),
            S::BeginHotkey => {
                self.sound.key_waiting.set(true);
                self.sound.key_note.borrow_mut().clear();
                self.sound.key_held.set(false);
            }
            S::HotkeyKey { text, ctrl, alt, shift, win } => self.take_scene_key(text, &super::held_modifiers(*ctrl, *alt, *shift, *win)),
            S::Close => return None,
        }
        self.refill_scenes();
        Some(false)
    }

    /// A key pressed in the 场景 hotkey's box: Backspace or Delete leaves it
    /// 未设置, a good key becomes the hotkey (saved; the runner takes it up), a wrong one is said under the box,
    /// which keeps waiting; Escape ends the wait.
    fn take_scene_key(&self, text: &str, modifiers: &[win::hotkey::Modifier]) {
        use crate::shell::Pressed;
        let (waiting, note) = (&self.sound.key_waiting, &self.sound.key_note);
        self.sound.key_held.set(false);
        let mut store = self.store.borrow_mut();
        let check = store.settings.hotkey.clone();
        let mut keep = |display: String, what: &str| {
            store.settings.effect_hotkey = display;
            if let Err(error) = store.save_settings() {
                eprintln!("save: {error}");
            }
            self.notes.borrow_mut().push(what.to_string());
            note.borrow_mut().clear();
            waiting.set(false);
        };
        if text == "\u{8}" || text == "\u{7f}" {
            // The 场景 hotkey can be none: its key is then free in every other program.
            keep(String::new(), "场景 hotkey set to none.");
            return;
        }
        let key = match crate::shell::pressed_key(text) {
            Pressed::Modifier => return,
            Pressed::Escape => return waiting.set(false),
            Pressed::Key(key) => key,
        };
        match win::hotkey::take_key(key.as_deref(), modifiers, &check) {
            // 检查 and 场景 never share a key: one press would do both.
            Err("这个键已经给场景用了，换一个") => *note.borrow_mut() = "这个键已经给检查用了，换一个".into(),
            Err(wrong) => *note.borrow_mut() = wrong.into(),
            Ok(display) if !super::key_free(&display) => {
                // Refused: the key it had before is kept, and works again as the box lets go.
                self.notes.borrow_mut().push(format!("场景 hotkey {display} did not register; the one before is kept."));
                *note.borrow_mut() = "这个键被别的程序占了，换一个".into();
                waiting.set(false);
            }
            Ok(display) => keep(display.clone(), &format!("场景 hotkey set to {display}.")),
        }
    }

    /// 选择片段, if open, as 深色 or 浅色.
    pub(super) fn paint_trim(&self, dark: bool) {
        if let Some(open) = self.sound.trim.borrow().as_ref() {
            crate::modal::paint(&open.ui, dark);
        }
    }

    /// Out of sight, the preview rests where it is (and, minimised, nothing a ▶ started plays on); back in sight, a
    /// scene playing quietly plays again from its start and ▶ 播放's goes on with its music. One held by ⏸ stays held.
    fn rest_out_of_sight(&self) {
        let sight = (self.sound.sight.borrow())(self.window.window());
        if sight == Sight::Minimised {
            let todo = self.with_music(|music| self.sound.play.borrow_mut().settle(true, music));
            self.preview_does(todo);
        }
        let mut preview = self.preview.borrow_mut();
        match (sight, self.sound.rested.get()) {
            (Sight::Seen, true) => {
                self.sound.rested.set(false);
                preview.go();
                if !self.sound.play.borrow().scene_playing() {
                    let _ = preview.restart();
                }
            }
            (Sight::Behind | Sight::Minimised, false) if preview.key().is_some() && !preview.held() => {
                preview.hold();
                self.sound.rested.set(true);
            }
            _ => {}
        }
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
    fn upload(&self, key: &str) {
        if self.store.borrow().scene_songs(key).len() >= data::store::sounds::MAX_SONGS || self.sound.trim.borrow().is_some() {
            return;
        }
        let name = crate::guestedit::SCENES.iter().find(|(k, _, _)| *k == key).map_or(key, |(_, name, _)| *name);
        // Over 场景管理, not the main window under it, which is off: the front goes back to 场景管理 after.
        let manager = self.current.borrow().as_ref().and_then(|o| o.dialog::<SceneManagerDialog>()).map(|ui| ui.clone_strong());
        let over = manager.as_ref().map_or(self.window.window(), |ui| ui.window());
        let Some(source) = pick_sound(&format!("给「{name}」上传配乐"), over) else { return };
        self.read_soon(key, source);
    }

    /// 正在读取… under the 配乐 while the file is read, the window as alive as ever; `scenes_tick` takes what came.
    pub(super) fn read_soon(&self, key: &str, source: PathBuf) {
        self.tell(key, "正在读取…", false);
        let file_name = source.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let (done, sound) = channel();
        // No thread: the sender goes with it, and the file could not be read.
        let _ = std::thread::Builder::new().name("upload".into()).spawn(move || {
            // A damaged file the decoder panics on is refused in its own words, not as 出了点问题 in the pill.
            let _ = done.send(app::wiring::uncaught::catching(|| sound::decode(&source)).unwrap_or(Err(UNREADABLE)));
        });
        *self.sound.reading.borrow_mut() = Some(Reading { key: key.to_string(), file_name, sound });
    }

    /// The file being read, if its sound came since: taken in. True when it did.
    fn take_reading(&self, now: f64) -> bool {
        let came = match self.sound.reading.borrow().as_ref().map(|reading| reading.sound.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => return false,
            Some(Ok(came)) => came,
            Some(Err(TryRecvError::Disconnected)) => Err(UNREADABLE),
        };
        let Some(Reading { key, file_name, .. }) = self.sound.reading.borrow_mut().take() else { return false };
        self.uploaded(now, &key, &file_name, came);
        true
    }

    /// The file chosen for 上传 is read: kept at once when short, else 选择片段 opened on it.
    fn uploaded(&self, now: f64, key: &str, file_name: &str, decoded: Result<sound::Decoded, sound::ImportError>) {
        let decoded = match decoded {
            Ok(decoded) => decoded,
            Err(error) => {
                self.tell(key, error.message(), true);
                return;
            }
        };
        self.tell(key, "", false);
        if decoded.seconds <= sound::level::CLIP_S {
            self.keep(key, file_name, &decoded, 0.0, sound::level::CLIP_S);
            return;
        }
        let muted = self.with_music(|music| music.is_none_or(|music| music.muted || music.level(key) <= 0));
        let trim = Trimming::new(key, file_name, decoded, scene_music::trial_folder(), muted);
        match SoundTrimDialog::new() {
            Ok(ui) => {
                self.wire_trim(&ui, &trim);
                let weak = ui.as_weak();
                let _ = ui_dialogs::show_laid(&ui, move || if let Some(ui) = weak.upgrade() { ui.invoke_closed() });
                crate::modal::paint(&ui, self.window.get_dark());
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
        // The part picked moved since it opened.
        let (weak, first) = (ui.as_weak(), (trim.strip.start as f32, trim.strip.length as f32));
        let s = send.clone();
        crate::modal::ways_out(ui, move || s(T::Close), move || weak.upgrade().is_some_and(|ui| (ui.get_start(), ui.get_length()) != first));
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
                    ui_dialogs::close(&ui);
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
            ui_dialogs::close(&ui);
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
                self.tell(key, error.message(), true);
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
        self.rest_out_of_sight();
        let now = self.sound.now();
        if self.take_reading(now) {
            self.refill_scenes();
        }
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

/// The open-file dialog for 上传: a sound or video.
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
