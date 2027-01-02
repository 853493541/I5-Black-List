//! A scene in a dialog's preview (添加嘉宾 / 编辑嘉宾, 组合, 场景管理): drawn offscreen over the sample lobby, silent,
//! read back as RGBA for the dialog's `frame`.

use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::Instant;

use stage::geom::sample_stage;
use stage::paint::{Adapter, Gpu, Offscreen, Painter};
use stage::scene::{make_on, shoot_into, Scene};

use super::uncaught::{catching, let_go};
use super::worker::panic_text;

/// The preview's pixels: twice the 448 px the dialogs show it at, less 192 for the GPU's sake, in the shape of the
/// dialogs' box and the sample lobby (1635 x 848). At 16:9 the box cut the top and bottom off
/// (image-fit cover) and the scene's border went outside the preview.
pub const WIDTH: u32 = 704;
pub const HEIGHT: u32 = 365;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct Playing {
    key: String,
    scene: Box<dyn Scene + Send>,
    painter: Painter,
    since: Instant,
    ended: bool,
    /// Held still this many seconds in (场景管理's ⏸ 暂停): no frames come until it goes on.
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

/// One scene at a time; the GPU opened at the first, and again after it failed.
pub struct ScenePreview {
    gpu: Option<Gpu>,
    off: Option<Offscreen>,
    lobby: Vec<u8>,
    playing: Option<Playing>,
    warming: Option<Warming>,
    /// The scene that stopped as the GPU failed, for 重播.
    lost: Option<String>,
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

impl ScenePreview {
    pub fn new(lobby: Vec<u8>) -> Self {
        Self { gpu: None, off: None, lobby, playing: None, warming: None, lost: None, notes: Vec::new() }
    }

    /// Plays `key` from its start. Ok says how (for the log); Err why nothing plays.
    pub fn start(&mut self, key: &str) -> Result<String, String> {
        self.stop();
        let began = self.safely(|preview| preview.begin(key)).and_then(|began| began);
        if self.gpu.is_none() {
            self.lost = Some(key.into());
        }
        began
    }

    /// Runs what uses the GPU. A device that failed or was lost (a driver update or reset), or a panic of wgpu's over it,
    /// ends the scene, never the app: Err says why, and the next scene opens the GPU again.
    fn safely<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> Result<R, String> {
        let key = self.key().map(str::to_string);
        let why = match catching(AssertUnwindSafe(|| run(self))) {
            Ok(done) => match self.gpu.as_ref().map_or(Ok(()), Gpu::check) {
                Ok(()) => return Ok(done),
                Err(why) => why,
            },
            Err(panic) => panic_text(&*panic),
        };
        self.stop();
        let_go(self.off.take());
        let_go(self.gpu.take());
        self.lost = key;
        Err(format!("the graphics chip failed: {why}"))
    }

    fn begin(&mut self, key: &str) -> Result<String, String> {
        if !self.gpu.as_ref().is_some_and(Gpu::works) {
            let gpu = Gpu::new(Adapter::Default).or_else(|first| Gpu::new(Adapter::Software).map_err(|e| format!("{first}; WARP: {e}")))?;
            self.off = Some(Offscreen::new(&gpu, WIDTH, HEIGHT, FORMAT));
            self.gpu = Some(gpu);
        }
        let Some(gpu) = self.gpu.as_ref() else { return Err("no GPU".into()) };
        let stage = sample_stage(f64::from(WIDTH), f64::from(HEIGHT));
        if stage::clock::WARMED.contains(&key) {
            let gpu = gpu.clone();
            let (sender, made) = channel();
            let made_key = key.to_string();
            std::thread::Builder::new()
                .name("PreviewWarm".into())
                .spawn(move || {
                    let _ = catching(AssertUnwindSafe(move || sender.send(make_on(&made_key, &stage, &gpu))));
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
                let note = match self.safely(|preview| preview.install(&key, scene)) {
                    Ok(()) => format!("Preview {key}: playing, made on a thread in {took:.0} ms"),
                    Err(why) => format!("Preview {key}: not played: {why}"),
                };
                self.notes.push(note);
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
        let key = self.playing.as_ref().map(|p| p.key.clone()).or(self.lost.clone()).ok_or("nothing to play again")?;
        self.start(&key)
    }

    pub fn stop(&mut self) {
        let_go(self.playing.take());
        let_go(self.warming.take());
        self.lost = None;
    }

    /// How long the scene playing lasts, in seconds; None while nothing plays (or it is still being made).
    pub fn duration(&self) -> Option<f64> {
        self.playing.as_ref().map(|p| p.scene.duration())
    }

    /// The scene held still where it is (场景管理's ⏸ 暂停): its last frame stays.
    pub fn hold(&mut self) {
        if let Some(playing) = self.playing.as_mut().filter(|p| p.held.is_none()) {
            playing.held = Some(playing.since.elapsed().as_secs_f64());
        }
    }

    /// Whether the scene playing is held still.
    pub fn held(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| p.held.is_some())
    }

    /// A scene held still goes on from where it was.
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
        let key = self.key()?.to_string();
        match self.safely(Self::next_frame) {
            Ok(frame) => frame,
            Err(why) => {
                self.notes.push(format!("Preview {key}: stopped: {why}"));
                None
            }
        }
    }

    fn next_frame(&mut self) -> Option<Vec<u8>> {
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
        Self::draw(gpu, off, playing, t)
    }

    /// The frame at t (tests).
    pub fn frame_at(&mut self, t: f64) -> Option<Vec<u8>> {
        let (Some(gpu), Some(off), Some(playing)) = (self.gpu.as_ref(), self.off.as_ref(), self.playing.as_mut()) else { return None };
        Self::draw(gpu, off, playing, t)
    }

    fn draw(gpu: &Gpu, off: &Offscreen, playing: &mut Playing, t: f64) -> Option<Vec<u8>> {
        let (frame, pixels) = shoot_into(playing.scene.as_mut(), t, playing.painter.still_texture());
        if let Some(pixels) = pixels {
            playing.painter.set_still_pixels(gpu, &pixels);
        }
        playing.painter.render(gpu, &frame, &off.view);
        off.read(gpu).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::super::scene_feed::{one_at_a_time, PanicsDropped};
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

    /// The frames have the box's shape (ScenePreview: 1635 x 848), so none of the scene is cut off.
    #[test]
    fn the_frames_have_the_preview_boxs_shape() {
        let box_height = f64::from(WIDTH) * 848.0 / 1635.0;
        assert!((f64::from(HEIGHT) - box_height).abs() < 1.0, "{HEIGHT} vs {box_height}");
        assert_eq!(WIDTH * 4 % 256, 0, "rows the GPU copies without padding");
    }

    #[test]
    fn a_picked_scene_plays_over_the_lobby_and_moves() {
        let _turn = one_at_a_time();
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
        let _turn = one_at_a_time();
        let Some(mut preview) = preview() else { return };
        assert!(preview.restart().is_ok());
        assert_eq!(preview.key(), Some("stars"));
        assert!(preview.start("no-such-scene").is_err());
        assert_eq!(preview.key(), None);
        assert!(preview.restart().is_err());
    }

    /// wgpu panics as the last thing on a chip that was lost or hangs is dropped.
    #[test]
    fn a_panic_as_the_preview_is_let_go_of_never_closes_the_app() {
        let _turn = one_at_a_time();
        let Some(mut preview) = preview() else { return };
        for _ in 0..2 {
            preview.install("stars", Box::new(PanicsDropped));
            preview.stop();
            assert!(preview.key().is_none());
        }
        preview.install("stars", Box::new(PanicsDropped));
        assert!(preview.start("stars").is_ok() && preview.frame().is_some());
    }

    /// A driver update or reset: the preview stops where it is, and the next click plays on a GPU opened again.
    #[test]
    fn a_lost_gpu_stops_the_preview_and_the_next_click_opens_it_again() {
        let _turn = one_at_a_time();
        let Some(mut preview) = preview() else { return };
        let lose = |preview: &ScenePreview| preview.gpu.as_ref().expect("a gpu").device.destroy();
        for round in 0..2 {
            assert!(preview.frame().is_some(), "{round}");
            lose(&preview);
            assert!(preview.frame().is_none() && preview.frame().is_none(), "{round}: no frame, no panic");
            assert!(preview.key().is_none() && preview.gpu.is_none(), "{round}: let go of");
            assert_eq!(preview.notes.drain(..).filter(|note| note.contains("stars: stopped")).count(), 1, "said once");
            assert!(preview.restart().is_ok(), "{round}: 重播 plays it again");
        }
        // Lost while nothing was drawn, and while a scene was being made.
        lose(&preview);
        assert!(preview.start("ice").is_ok());
        assert!(preview.frame().is_some());
        assert!(preview.start("claw").is_ok());
        lose(&preview);
        wait_until_none(&mut preview);
        assert!(preview.start("stars").is_ok() && preview.frame().is_some());
    }

    /// Asks for frames, as the dialog's timer does, until nothing plays or is being made.
    fn wait_until_none(preview: &mut ScenePreview) {
        let since = Instant::now();
        while preview.key().is_some() && since.elapsed().as_secs() < 120 {
            assert!(preview.frame().is_none(), "nothing drawn on a lost GPU");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(preview.key(), None);
    }

    #[test]
    fn every_scene_plays_in_the_preview() {
        let _turn = one_at_a_time();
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
    use super::super::scene_feed::one_at_a_time;
    use super::*;

    /// 竖琴清风 takes seconds to make (3.3 s on llvmpipe, longer on WARP): the click answers at once, and frames
    /// follow once its thread is done. Only the click is timed (the UI thread's wait), with the GPU already open as
    /// it is after the dialog's first scene; how long the making takes depends on the chip and is only waited for.
    /// What is checked is that the click returns with the scene still being made, not a tight time.
    #[test]
    fn a_warmed_scene_answers_at_once_and_plays_when_made() {
        let _turn = one_at_a_time();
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
