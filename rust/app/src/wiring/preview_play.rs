//! A scene in a dialog's preview (添加嘉宾 / 编辑嘉宾, 组合, 场景管理): drawn offscreen over the sample lobby, silent,
//! read back as RGBA for the dialog's `frame` (love_scenes.Stage over sample_stage, as the Python preview plays it).

use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::Instant;

use stage::geom::sample_stage;
use stage::paint::{Adapter, Gpu, Offscreen, Painter};
use stage::scene::{make_on, shoot_into, Scene};

/// The preview's pixels: 16:9, twice the 448 px the dialogs show it at, less 192 for the GPU's sake.
pub const WIDTH: u32 = 704;
pub const HEIGHT: u32 = 396;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct Playing {
    key: String,
    scene: Box<dyn Scene + Send>,
    painter: Painter,
    since: Instant,
    ended: bool,
    /// Held still this many seconds in (▶ 播放's ⏸ 暂停), until `go`.
    held: Option<f64>,
}

type Made = Option<Box<dyn Scene + Send>>;

/// A scene whose pictures take long to make (stage::clock::WARMED: 0.6 to 3 s), made on a thread so the dialog
/// keeps answering.
struct Warming {
    key: String,
    made: Receiver<Made>,
    since: Instant,
}

/// One scene at a time; the GPU opened at the first.
pub struct ScenePreview {
    gpu: Option<Gpu>,
    off: Option<Offscreen>,
    lobby: Vec<u8>,
    playing: Option<Playing>,
    warming: Option<Warming>,
    /// What happened after `start` returned (a warmed scene ready or not made), for the log.
    pub notes: Vec<String>,
}

/// The sample lobby (made-up names) at the preview's size, RGBA; a dark plain one where it cannot be read.
pub fn lobby(path: &Path) -> Vec<u8> {
    match image::open(path) {
        Ok(picture) => picture.resize_exact(WIDTH, HEIGHT, image::imageops::FilterType::Triangle).to_rgba8().into_raw(),
        Err(_) => [24, 22, 30, 255].repeat((WIDTH * HEIGHT) as usize),
    }
}

/// Why make_on gave nothing: a key this version does not have, or one that cannot be made on this PC.
fn not_made(key: &str) -> String {
    if stage::scene::KEYS.contains(&key) {
        "it cannot be made on this PC (a missing font or picture, or the graphics chip)".into()
    } else {
        "this version has no such scene".into()
    }
}

/// What 场景管理's ▶ 播放 asks of the sound, which the runner's player does (ui_effects.play_preview, _toggle, _settle):
/// a scene's 配乐 from `at` seconds in, at that 场景's 音量, or the end of it.
#[derive(Debug, Clone, PartialEq)]
pub enum TuneAsk {
    Play { key: String, at: f64 },
    /// 音量 let go: a moment of that 场景's sound at it (ui_effects._volume_set).
    Taste { key: String },
    Stop,
}

/// What a press of ▶ 播放 / ⏸ 暂停 does to the preview.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Press {
    /// The scene from its start, with its music.
    Start,
    /// ⏸ on what plays: held still this far in, its music stopped.
    Pause(f64),
    /// ▶ on what was paused: on with both from this far in.
    GoOn(f64),
}

/// 场景管理's ▶ 播放: one scene with its music, ⏸ 暂停 while it plays, ▶ again on from where it was. Times are
/// seconds on any steady clock.
#[derive(Debug, Default)]
pub struct PlayButton {
    key: Option<String>,
    began: f64,
    length: f64,
    paused_at: Option<f64>,
}

impl PlayButton {
    /// ▶ / ⏸ pressed at `now` with `key` shown, a scene `length` seconds long: what the preview does, and the sound.
    pub fn press(&mut self, key: &str, now: f64, length: f64) -> (Press, TuneAsk) {
        let ours = self.key.as_deref() == Some(key);
        match self.paused_at {
            Some(at) if ours => {
                self.began = now - at;
                self.paused_at = None;
                (Press::GoOn(at), TuneAsk::Play { key: key.into(), at })
            }
            None if ours && now < self.began + self.length => {
                let at = now - self.began;
                self.paused_at = Some(at);
                (Press::Pause(at), TuneAsk::Stop)
            }
            _ => {
                *self = PlayButton { key: Some(key.into()), began: now, length, paused_at: None };
                (Press::Start, TuneAsk::Play { key: key.into(), at: 0.0 })
            }
        }
    }

    /// Whether the button reads ⏸ 暂停: ▶'s scene plays, not paused, before its end.
    pub fn sounding(&self, now: f64) -> bool {
        self.key.is_some() && self.paused_at.is_none() && now < self.began + self.length
    }

    /// Anything else in the preview (a scene clicked, the dialog closed): ▶ again; Stop when ▶'s music may still play.
    pub fn settle(&mut self, now: f64) -> Option<TuneAsk> {
        let playing = self.sounding(now);
        *self = PlayButton::default();
        playing.then_some(TuneAsk::Stop)
    }
}

impl ScenePreview {
    pub fn new(lobby: Vec<u8>) -> Self {
        Self { gpu: None, off: None, lobby, playing: None, warming: None, notes: Vec::new() }
    }

    /// Plays `key` from its start. Ok says how (for the log); Err why nothing plays.
    pub fn start(&mut self, key: &str) -> Result<String, String> {
        self.playing = None;
        self.warming = None;
        if self.gpu.is_none() {
            let gpu = Gpu::new(Adapter::Default).or_else(|first| Gpu::new(Adapter::Software).map_err(|e| format!("{first}; WARP: {e}")))?;
            self.off = Some(Offscreen::new(&gpu, WIDTH, HEIGHT, FORMAT));
            self.gpu = Some(gpu);
        }
        let Some(gpu) = self.gpu.as_ref() else { return Err("no GPU".into()) };
        let stage = sample_stage(f64::from(WIDTH), f64::from(HEIGHT));
        if stage::clock::WARMED.contains(&key) {
            let gpu = Gpu { instance: gpu.instance.clone(), adapter: gpu.adapter.clone(), device: gpu.device.clone(), queue: gpu.queue.clone() };
            let (sender, made) = channel();
            let made_key = key.to_string();
            std::thread::Builder::new()
                .name("PreviewWarm".into())
                .spawn(move || {
                    let _ = sender.send(make_on(&made_key, &stage, &gpu));
                })
                .map_err(|error| error.to_string())?;
            self.warming = Some(Warming { key: key.into(), made, since: Instant::now() });
            return Ok(format!("its pictures are made on a thread, on {}", self.gpu.as_ref().map(Gpu::name).unwrap_or_default()));
        }
        let made = Instant::now();
        let scene = make_on(key, &stage, gpu).ok_or_else(|| not_made(key))?;
        let said = format!("made in {:.0} ms on {}", made.elapsed().as_secs_f64() * 1000.0, gpu.name());
        self.install(key, scene);
        Ok(said)
    }

    fn install(&mut self, key: &str, scene: Box<dyn Scene + Send>) {
        let Some(gpu) = self.gpu.as_ref() else { return };
        let painter = Painter::new(gpu, WIDTH, HEIGHT, FORMAT, Some(&self.lobby));
        if let Some(still) = scene.still() {
            painter.set_still(gpu, &still);
        }
        self.playing = Some(Playing { key: key.into(), scene, painter, since: Instant::now(), ended: false, held: None });
    }

    /// A warmed scene, once its thread is done.
    fn poll(&mut self) {
        let Some(warming) = self.warming.as_ref() else { return };
        let got = warming.made.try_recv();
        let (key, took) = (warming.key.clone(), warming.since.elapsed().as_secs_f64() * 1000.0);
        match got {
            Err(TryRecvError::Empty) => return,
            Ok(Some(scene)) => {
                self.notes.push(format!("Preview {key}: playing, made on a thread in {took:.0} ms"));
                self.install(&key, scene);
            }
            Ok(None) => self.notes.push(format!("Preview {key}: not played: {}", not_made(&key))),
            Err(TryRecvError::Disconnected) => self.notes.push(format!("Preview {key}: not played: its pictures were not made")),
        }
        self.warming = None;
    }

    /// Whether frames come (false while a warmed scene is still being made).
    pub fn ready(&mut self) -> bool {
        self.poll();
        self.playing.is_some()
    }

    /// The scene showing, from its start again.
    pub fn restart(&mut self) -> Result<String, String> {
        let key = self.playing.as_ref().map(|p| p.key.clone()).ok_or("nothing to play again")?;
        self.start(&key)
    }

    pub fn stop(&mut self) {
        self.playing = None;
        self.warming = None;
    }

    /// ⏸ 暂停: the scene held still where it is (ui_effects' preview.hold); its last frame stays.
    pub fn hold(&mut self) {
        if let Some(playing) = self.playing.as_mut() {
            playing.held = playing.held.or(Some(playing.since.elapsed().as_secs_f64()));
        }
    }

    /// ▶ again on a held scene: it goes on from where it was held (preview.go).
    pub fn go(&mut self) {
        if let Some(playing) = self.playing.as_mut() {
            if let Some(at) = playing.held.take() {
                playing.since = Instant::now() - std::time::Duration::from_secs_f64(at);
            }
        }
    }

    pub fn key(&self) -> Option<&str> {
        self.playing.as_ref().map(|p| p.key.as_str()).or(self.warming.as_ref().map(|w| w.key.as_str()))
    }

    /// The next frame, RGBA WIDTH x HEIGHT; None when nothing plays or the scene has ended (its last frame stays).
    pub fn frame(&mut self) -> Option<Vec<u8>> {
        self.poll();
        let (Some(gpu), Some(off), Some(playing)) = (self.gpu.as_ref(), self.off.as_ref(), self.playing.as_mut()) else { return None };
        if playing.ended || playing.held.is_some() {
            return None;
        }
        let duration = playing.scene.duration();
        let mut t = playing.since.elapsed().as_secs_f64();
        if t >= duration {
            playing.ended = true;
            t = (duration - 0.05).max(0.0);
        }
        Some(Self::draw(gpu, off, playing, t))
    }

    /// The frame at t (tests).
    pub fn frame_at(&mut self, t: f64) -> Option<Vec<u8>> {
        let (Some(gpu), Some(off), Some(playing)) = (self.gpu.as_ref(), self.off.as_ref(), self.playing.as_mut()) else { return None };
        Some(Self::draw(gpu, off, playing, t))
    }

    fn draw(gpu: &Gpu, off: &Offscreen, playing: &mut Playing, t: f64) -> Vec<u8> {
        let (frame, pixels) = shoot_into(playing.scene.as_mut(), t, playing.painter.still_texture());
        if let Some(pixels) = pixels {
            playing.painter.set_still_pixels(gpu, &pixels);
        }
        playing.painter.render(gpu, &frame, &off.view);
        off.read(gpu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether 数学公式's fonts are on this machine (CI's Linux runner has none of them).
    fn fonts_here() -> bool {
        scenes::equation::text::Fonts::load().is_ok()
    }

    /// Waits for a warmed scene's thread: up to two minutes, as a software chip (WARP) can take that long.
    fn wait(preview: &mut ScenePreview) -> bool {
        let since = Instant::now();
        while since.elapsed().as_secs() < 120 {
            if preview.ready() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        false
    }

    fn preview() -> Option<ScenePreview> {
        let mut preview = ScenePreview::new(lobby(Path::new("no-such-lobby.jpg")));
        // No adapter here (no Mesa, no WARP): nothing to draw on.
        match preview.start("stars") {
            Ok(_) => Some(preview),
            Err(error) => {
                eprintln!("no adapter: {error}");
                None
            }
        }
    }

    #[test]
    fn a_picked_scene_plays_over_the_lobby_and_moves() {
        let Some(mut preview) = preview() else { return };
        let plain = lobby(Path::new("no-such-lobby.jpg"));
        let early = preview.frame_at(1.0).unwrap();
        let late = preview.frame_at(2.5).unwrap();
        assert_eq!(early.len(), (WIDTH * HEIGHT * 4) as usize);
        let differ = |a: &[u8], b: &[u8]| a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x[..3] != y[..3]).count();
        assert!(differ(&early, &plain) > early.len() / 4 / 20, "the scene is not over the lobby");
        assert!(differ(&early, &late) > 100, "the scene does not move");
        assert!(preview.frame().is_some());
    }

    #[test]
    fn replay_starts_the_same_scene_again_and_an_unknown_one_says_why() {
        let Some(mut preview) = preview() else { return };
        assert!(preview.restart().is_ok());
        assert_eq!(preview.key(), Some("stars"));
        assert!(preview.start("no-such-scene").is_err());
        assert_eq!(preview.key(), None);
        assert!(preview.restart().is_err());
    }

    #[test]
    fn every_scene_plays_in_the_preview() {
        let Some(mut preview) = preview() else { return };
        for key in stage::scene::KEYS {
            let asked = Instant::now();
            let said = preview.start(key);
            let answered = asked.elapsed().as_secs_f64();
            eprintln!("PREVIEW {key}: {said:?}, answered in {:.0} ms", answered * 1000.0);
            if key == "equation" && !fonts_here() {
                // 数学公式 needs Cambria Math and KaiTi (or their stand-ins); without them it says so.
                assert!(said.is_err_and(|why| why.contains("cannot be made on this PC")), "{key}");
                continue;
            }
            assert!(said.is_ok(), "{key}");
            assert!(wait(&mut preview), "{key} never ready");
            assert!(preview.frame_at(1.5).is_some(), "{key}");
        }
    }
}

#[cfg(test)]
mod warm_tests {
    use super::*;

    /// 竖琴清风 takes seconds to make (3.3 s on llvmpipe, longer on WARP): the click answers at once, and frames
    /// follow once its thread is done. Only the click is timed (the UI thread's wait), with the GPU already open as
    /// it is after the dialog's first scene; how long the making takes depends on the chip and is only waited for.
    /// What is checked is that the click returns with the scene still being made, not a tight time.
    #[test]
    fn a_warmed_scene_answers_at_once_and_plays_when_made() {
        let mut preview = ScenePreview::new(lobby(Path::new("no-such-lobby.jpg")));
        // The GPU opens with the first scene (seconds on WARP); the click under test comes after.
        if preview.start("stars").is_err() {
            return;
        }
        let asked = Instant::now();
        let said = preview.start("lyre").expect("lyre starts");
        let waited = asked.elapsed();
        // The click hands the making to its thread and returns: when it is back, the scene is still being made
        // (nothing plays until a later tick picks it up), however busy the machine is.
        assert!(preview.warming.is_some() && preview.playing.is_none(), "the click made the scene itself: {said}");
        assert!(said.contains("made on a thread"), "{said}");
        // A loose bound for a shared CI runner (0.6 s seen on llvmpipe with every test running); the making alone
        // takes seconds there.
        assert!(waited.as_secs_f64() < 2.0, "the click waited {waited:?}: {said}");
        assert_eq!(preview.key(), Some("lyre"));
        // Made on its thread whenever the chip gets there: polled up to two minutes.
        let made = Instant::now();
        while !preview.ready() && made.elapsed().as_secs() < 120 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(preview.frame().is_some(), "lyre not made in {:?}", made.elapsed());
        assert!(preview.notes.iter().any(|note| note.contains("lyre: playing, made on a thread")), "{:?}", preview.notes);
    }
}

#[cfg(test)]
mod play_button_tests {
    use super::*;

    fn play(key: &str, at: f64) -> TuneAsk {
        TuneAsk::Play { key: key.into(), at }
    }

    #[test]
    fn play_starts_the_scene_with_its_music_and_pause_stops_both_where_they_are() {
        let mut button = PlayButton::default();
        assert!(!button.sounding(0.0));
        assert_eq!(button.press("stars", 1.0, 6.0), (Press::Start, play("stars", 0.0)));
        assert!(button.sounding(2.0));
        assert_eq!(button.press("stars", 3.5, 6.0), (Press::Pause(2.5), TuneAsk::Stop));
        assert!(!button.sounding(4.0), "▶ again while paused");
        // ▶ on the paused one: both go on from 2.5 s in, and it ends 3.5 s later.
        assert_eq!(button.press("stars", 10.0, 6.0), (Press::GoOn(2.5), play("stars", 2.5)));
        assert!(button.sounding(13.0));
        assert!(!button.sounding(13.5), "over at its end");
        // After the end, ▶ starts it over.
        assert_eq!(button.press("stars", 14.0, 6.0), (Press::Start, play("stars", 0.0)));
    }

    #[test]
    fn another_scene_or_closing_the_dialog_stops_the_music() {
        let mut button = PlayButton::default();
        button.press("stars", 0.0, 6.0);
        assert_eq!(button.press("ice", 1.0, 5.0), (Press::Start, play("ice", 0.0)), "another scene shown starts afresh");
        assert_eq!(button.settle(2.0), Some(TuneAsk::Stop));
        assert_eq!(button.settle(2.5), None, "nothing of ▶'s plays: another's music is left alone");
        button.press("ice", 3.0, 5.0);
        assert_eq!(button.settle(9.0), None, "over by itself");
    }
}
