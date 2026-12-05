//! 场景管理's 配乐 as it sounds (ui_effects.EffectsPage, ui_sound_trim.SoundTrimDialog): one sound at a time from its
//! ▶s, played, paused and played on; and 选择片段's, the sound from a moment on and 试听 the part picked. What is
//! heard goes through the app's [`ThemeMusic`], at the 场景's own 音量 and never while 静音; with no music (tests,
//! a build without sound) every ▶ still says what it would do.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use sound::import::{Decoded, RATE};
use sound::level::{rest_samples, rolling_gain, save_clip};
use sound::music::ThemeMusic;
use sound::trim::{Grip, Trim};
use sound::tunes::{tune_seconds, Clip};

/// The app's music, lent for one call: the runner's player behind its RefCell (main.rs sets it). Not called when the
/// app has no music.
pub type MusicPort = Rc<dyn Fn(&mut dyn FnMut(&mut ThemeMusic))>;

/// `f` with the music when there is a port and the port lends it, else with None.
pub fn with_music<R>(port: Option<&MusicPort>, f: impl FnOnce(Option<&mut ThemeMusic>) -> R) -> R {
    let mut f = Some(f);
    let mut out = None;
    if let Some(port) = port {
        port(&mut |music| {
            if let Some(f) = f.take() {
                out = Some(f(Some(music)));
            }
        });
    }
    match (out, f) {
        (Some(out), _) => out,
        (None, Some(f)) => f(None),
        (None, None) => unreachable!("f is taken only when it ran"),
    }
}

/// What a ▶ in 场景管理 started.
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// ▶ 播放: the scene in the preview with its music.
    Scene,
    /// A 配乐 row's ▶: row 0 is 默认 (None: the scene's own tune), the rest the player's songs (the file's path).
    Row(usize, Option<PathBuf>),
}

/// What the preview does as the sound does: start the scene from its start, hold it still where it is, or go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preview {
    Start,
    Hold,
    Go,
}

/// What a ▶ in 场景管理 started (EffectsPage._what and its clock): one sound at a time, its end timed from its length,
/// as the speakers say nothing when a sound ends. `now` is seconds on a clock that only goes forward.
#[derive(Debug, Default)]
pub struct ScenePlay {
    what: Option<What>,
    paused_at: Option<f64>,
    began: f64,
    length: f64,
    /// How long ▶ 播放's music is (it may end before its scene, or after).
    music_s: f64,
    /// The music playing is the one a ▶ here started.
    sounding: bool,
    /// ▶ 播放 pressed, its scene not started yet (its pictures being made): its music starts as it does.
    starting: bool,
    /// The music's turn (ThemeMusic::turn) after a ▶ here last did something: moved on since, the music is another's
    /// (a lobby's, the 场景 hotkey's), so nothing here stops it, and every ▶ is ▶ again.
    turn: u64,
}

impl ScenePlay {
    /// ▶ 播放 shows ⏸ 暂停: its scene and music play.
    pub fn scene_playing(&self) -> bool {
        self.what == Some(What::Scene) && self.paused_at.is_none()
    }

    /// The 配乐 row a ▶ started, and whether it waits paused.
    pub fn row(&self) -> Option<(usize, bool)> {
        match &self.what {
            Some(What::Row(row, _)) => Some((*row, self.paused_at.is_some())),
            _ => None,
        }
    }

    /// ▶ 播放 waits for its scene to start.
    pub fn starting(&self) -> bool {
        self.starting
    }

    /// Something a ▶ here started plays or waits paused.
    pub fn busy(&self) -> bool {
        self.what.is_some() || self.starting
    }

    /// ▶ 播放 (play_preview): the scene from its start with its music, or, while they play, 暂停, and ▶ on from there.
    pub fn play(&mut self, now: f64, scene: &str, music: Option<&mut ThemeMusic>) -> Vec<Preview> {
        if self.what == Some(What::Scene) {
            return self.toggle(now, scene, music);
        }
        // The preview starts anew, so a scene held still need not go on first.
        self.settle(true, music);
        self.starting = true;
        vec![Preview::Start]
    }

    /// The preview's scene started (_scene_started): ▶ 播放's music with it, from the scene's start to the end of the
    /// longer of the two. A click on a scene in the list plays quietly and is not this.
    pub fn scene_started(&mut self, now: f64, scene: &str, duration: f64, music: Option<&mut ThemeMusic>) {
        if !self.starting {
            return;
        }
        self.starting = false;
        let (started, music_s) = match music {
            Some(music) => {
                let started = !music.preview(scene, 0.0).is_empty();
                self.turn = music.turn();
                (started, if started { tune_seconds(music.tune_of(scene).as_deref()) } else { 0.0 })
            }
            None => (false, 0.0),
        };
        self.music_s = music_s;
        self.run(What::Scene, 0.0, duration.max(music_s), started, now);
    }

    /// A row's ▶ (_listen): its sound whole at the 场景's 音量, in place of whatever a ▶ here started; on the row
    /// playing, ⏸, and ▶ again on from there. path: the player's song, None for 默认.
    pub fn listen(&mut self, now: f64, scene: &str, row: usize, path: Option<PathBuf>, mut music: Option<&mut ThemeMusic>) -> Vec<Preview> {
        if matches!(&self.what, Some(What::Row(playing, _)) if *playing == row) {
            return self.toggle(now, scene, music);
        }
        let todo = self.settle(false, music.as_deref_mut());
        if let Some(music) = music {
            let sung = music.song(scene, path.as_deref(), 0.0);
            self.turn = music.turn();
            if sung {
                let length = tune_seconds(path.clone().or_else(|| music.own_tune(scene)).as_deref());
                self.run(What::Row(row, path), 0.0, length, true, now);
            }
        }
        todo
    }

    /// ⏸ on what plays: stopped where it is, 播放's scene held still there. ▶ on it paused: on from there.
    pub fn toggle(&mut self, now: f64, scene: &str, music: Option<&mut ThemeMusic>) -> Vec<Preview> {
        let Some(what) = self.what.clone() else { return Vec::new() };
        let Some(at) = self.paused_at else {
            let at = (now - self.began).clamp(0.0, self.length);
            if let Some(music) = music.filter(|music| self.sounding && music.turn() == self.turn) {
                music.stop();
            }
            self.sounding = false;
            self.paused_at = Some(at);
            return if what == What::Scene { vec![Preview::Hold] } else { Vec::new() };
        };
        let mut todo = Vec::new();
        let started = match (&what, music) {
            (What::Scene, music) => {
                todo.push(Preview::Go);
                at < self.music_s && music.is_some_and(|music| self.heard(!music.preview(scene, at).is_empty(), music))
            }
            (What::Row(_, path), Some(music)) => {
                let sung = music.song(scene, path.as_deref(), at);
                self.heard(sung, music)
            }
            (What::Row(..), None) => false,
        };
        if matches!(what, What::Row(..)) && !started {
            self.reset();
            return todo;
        }
        let length = self.length;
        self.run(what, at, length, started, now);
        todo
    }

    /// The clock moved on: what plays ended by itself once its length is past.
    /// The music became another's since (a lobby's, the 场景 hotkey's): every ▶ is ▶ again, and it plays on.
    pub fn tick(&mut self, now: f64, music: Option<&mut ThemeMusic>) -> Vec<Preview> {
        let taken = self.busy() && music.as_deref().is_some_and(|music| music.turn() != self.turn);
        if taken || (self.what.is_some() && self.paused_at.is_none() && now - self.began >= self.length) {
            return self.settle(false, music);
        }
        Vec::new()
    }

    /// Nothing a ▶ here started plays or waits paused (_settle): a scene held still goes on, and with stop the music
    /// a ▶ started is stopped.
    pub fn settle(&mut self, stop: bool, music: Option<&mut ThemeMusic>) -> Vec<Preview> {
        if let Some(music) = music {
            if stop && self.sounding && music.turn() == self.turn {
                music.stop();
            }
            self.turn = music.turn();
        }
        let held = self.what == Some(What::Scene) && self.paused_at.is_some();
        self.reset();
        if held {
            vec![Preview::Go]
        } else {
            Vec::new()
        }
    }

    /// What a ▶ here just started, the music's turn noted as its own.
    fn heard(&mut self, started: bool, music: &ThemeMusic) -> bool {
        self.turn = music.turn();
        started
    }

    fn reset(&mut self) {
        (self.what, self.paused_at, self.sounding, self.starting) = (None, None, false, false);
    }

    fn run(&mut self, what: What, at: f64, length: f64, sounding: bool, now: f64) {
        (self.what, self.paused_at, self.sounding) = (Some(what), None, sounding);
        self.began = now - at;
        self.length = length;
    }
}

/// 选择片段 (SoundTrimDialog with EffectsPage._trim's play, preview and check): a sound longer than a 场景's may be,
/// the part picked, the sound playing from its playhead and 试听 the part as the 场景 will play it.
pub struct Trimming {
    pub key: String,
    pub name: String,
    pub decoded: Decoded,
    pub strip: Trim,
    /// How loud each moment of the sound plays, worked out once for every 播放 and seek.
    gains: Vec<f64>,
    /// A folder of its own for the 试听 part, gone with the dialog.
    folder: PathBuf,
    /// The sound plays (running) from offset seconds in at began; 试听 plays (playing) since tried.
    pub running: bool,
    pub playing: bool,
    offset: f64,
    began: f64,
    tried: f64,
    /// A press on the strip: what it took, and whether the sound waits to go on once it is let go.
    held: Option<Grip>,
    resume: bool,
    /// Why the part picked cannot be heard or kept, in red; "" once it may be.
    pub why: String,
    /// Nothing would be heard (静音, or the 场景's 音量 at 0%): 播放 and 试听 cannot be pressed.
    pub muted: bool,
}

impl Trimming {
    /// The sound for `key`, read from the file called `name`; `folder` is where 试听's part is made.
    pub fn new(key: &str, name: &str, decoded: Decoded, folder: PathBuf, muted: bool) -> Self {
        let strip = Trim::new(decoded.samples.len(), RATE, sound::level::CLIP_S);
        let gains = rolling_gain(&decoded.samples);
        Self {
            key: key.into(),
            name: name.into(),
            decoded,
            strip,
            gains,
            folder,
            running: false,
            playing: false,
            offset: 0.0,
            began: 0.0,
            tried: 0.0,
            held: None,
            resume: false,
            why: String::new(),
            muted,
        }
    }

    /// Where the sound is, in seconds: on with the clock while it plays.
    pub fn head(&self, now: f64) -> f64 {
        if self.running {
            (self.offset + now - self.began).min(self.strip.duration)
        } else {
            self.offset
        }
    }

    /// Where 试听 is in the sound while it plays.
    pub fn trial(&self, now: f64) -> Option<f64> {
        self.playing.then_some(self.strip.start + (now - self.tried))
    }

    /// The sound on from the playhead (from its start once it has played to its end): opened, and 播放.
    pub fn start_song(&mut self, now: f64, music: Option<&mut ThemeMusic>) {
        if self.running || self.muted {
            return;
        }
        self.end(false, None);
        if self.offset >= self.strip.duration {
            self.offset = 0.0;
        }
        if let Some(music) = music {
            music.stop();
            let level = music.level(&self.key);
            if level > 0 {
                let samples = rest_samples(&self.decoded, self.offset, level, Some(&self.gains));
                music.play_clip(Clip { channels: 1, rate: RATE, samples });
            }
        }
        self.running = true;
        self.began = now;
    }

    /// The sound paused where it is.
    fn halt(&mut self, now: f64, music: Option<&mut ThemeMusic>) {
        if !self.running {
            return;
        }
        self.offset = self.head(now);
        self.running = false;
        if let Some(music) = music {
            music.stop();
        }
    }

    /// 暂停 while the sound plays, else 播放 from the playhead.
    pub fn toggle_song(&mut self, now: f64, music: Option<&mut ThemeMusic>) {
        if self.running {
            self.halt(now, music);
        } else {
            self.start_song(now, music);
        }
    }

    /// 截取: the seconds just heard, up to the playhead.
    pub fn cut(&mut self, now: f64, music: Option<&mut ThemeMusic>) {
        let head = self.head(now);
        if self.strip.cut(head) {
            self.changed(music);
        }
    }

    /// ◀ ▶: the window a step on or back.
    pub fn nudge(&mut self, seconds: f64, music: Option<&mut ThemeMusic>) {
        if self.strip.nudge(seconds) {
            self.changed(music);
        }
    }

    /// A press on the strip at x: an edge of the window, or the playhead (the sound waits while it is held).
    pub fn press(&mut self, now: f64, x: f64, music: Option<&mut ThemeMusic>) {
        let grip = self.strip.grip_at(x);
        self.held = Some(grip);
        if grip == Grip::Seek {
            self.seek(now, self.strip.time_at(x), false, music);
        }
    }

    /// The press dragged to x.
    pub fn drag(&mut self, now: f64, x: f64, music: Option<&mut ThemeMusic>) {
        match self.held {
            Some(Grip::Seek) => self.seek(now, self.strip.time_at(x), false, music),
            Some(grip) if self.strip.drag(grip, x) => self.changed(music),
            _ => {}
        }
    }

    /// The press let go at x: a held playhead goes on from there.
    pub fn release(&mut self, now: f64, x: f64, music: Option<&mut ThemeMusic>) {
        if self.held.take() == Some(Grip::Seek) {
            self.seek(now, self.strip.time_at(x), true, music);
        }
    }

    fn seek(&mut self, now: f64, at: f64, done: bool, mut music: Option<&mut ThemeMusic>) {
        if self.running {
            self.halt(now, music.as_deref_mut());
            self.resume = true;
        }
        self.offset = at;
        if done && self.resume {
            self.resume = false;
            self.start_song(now, music);
        }
    }

    /// 试听: the sound paused, and the part picked from its start, made as the 场景 will play it; while it plays, 停止.
    pub fn toggle_preview(&mut self, now: f64, mut music: Option<&mut ThemeMusic>) {
        if self.playing {
            self.end(true, music);
            return;
        }
        if self.muted {
            return;
        }
        self.halt(now, music.as_deref_mut());
        let (start, length) = self.strip.selection();
        let clip = match save_clip(&self.decoded, "trial", &self.folder, start, length) {
            Ok(clip) => clip,
            Err(error) => {
                self.why = error.message().to_string();
                return;
            }
        };
        if let Some(music) = music {
            music.stop();
            music.trial(&clip.path, &self.key);
        }
        self.playing = true;
        self.tried = now;
    }

    /// The clock moved on: 试听 done once its part has played, the sound once it reached its end.
    pub fn advance(&mut self, now: f64) {
        if self.playing && now - self.tried >= self.strip.length {
            self.end(false, None);
        }
        if self.running && self.head(now) >= self.strip.duration {
            self.offset = self.strip.duration;
            self.running = false;
        }
    }

    /// 试听 no longer playing; stop: its sound cut short too.
    fn end(&mut self, stop: bool, music: Option<&mut ThemeMusic>) {
        if !self.playing {
            return;
        }
        if stop {
            if let Some(music) = music {
                music.stop();
            }
        }
        self.playing = false;
    }

    /// The window moved: what 试听 plays is no longer what is picked, so it stops, and why the last could not be
    /// heard or kept goes.
    fn changed(&mut self, music: Option<&mut ThemeMusic>) {
        self.end(true, music);
        self.why.clear();
    }

    /// Nothing plays: 试听 and the sound stopped (确定, the dialog closed).
    pub fn quiet(&mut self, now: f64, mut music: Option<&mut ThemeMusic>) {
        self.end(true, music.as_deref_mut());
        self.halt(now, music);
        self.resume = false;
    }

    /// 确定: the part picked, or None with why it cannot be kept (a silent part); nothing plays either way.
    pub fn accept(&mut self, now: f64, music: Option<&mut ThemeMusic>) -> Option<(f64, f64)> {
        self.quiet(now, music);
        let (start, length) = self.strip.selection();
        match save_clip(&self.decoded, "trial", &self.folder, start, length) {
            Ok(_) => Some((start, length)),
            Err(error) => {
                self.why = error.message().to_string();
                None
            }
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }
}

impl Drop for Trimming {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// A folder of its own for 选择片段's 试听, in the system's temporary folder.
pub fn trial_folder() -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    std::env::temp_dir().join(format!("blacklist_detect_trial_{}_{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}

#[cfg(test)]
#[path = "scene_music_tests.rs"]
mod tests;
