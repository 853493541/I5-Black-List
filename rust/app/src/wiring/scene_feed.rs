//! 直播画面's copy of the 嘉宾 scene while it plays: the frame the scene shows
//! now, handed from the scenes to 直播画面 on the window's timer. Over the game (完整模式) the scene's window is read
//! back; in 基础模式 with 直播模式 nothing goes on the screen, so the scene is drawn offscreen only (`Headless`), as
//! v1.0.1 kept its window off the screen and copied it into 直播画面.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use stage::paint::{Gpu, Offscreen, Painter};
use stage::scene::{shoot_into, Scene};

/// How often 直播画面 takes a new frame.
pub const EVERY_MS: u128 = 45;

/// When 直播画面 takes its next frame: `EVERY_MS` apart taken together, as the scene draws every 33 ms. Counted from the
/// last frame taken it would be every second one, 15 a second.
#[derive(Default)]
pub struct Pace {
    next: Option<Instant>,
}

impl Pace {
    pub fn due(&self, now: Instant) -> bool {
        self.next.is_none_or(|next| now >= next)
    }

    pub fn took(&mut self, now: Instant) {
        let every = Duration::from_millis(EVERY_MS as u64);
        // A frame that came late is not made up for by two at once.
        let from = self.next.filter(|&next| now < next + every).unwrap_or(now);
        self.next = Some(from + every);
    }
}

/// One frame of the scene: where it plays on the screen (x, y, width, height in screen pixels) and its premultiplied
/// RGBA pixels, `width` by `height`.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneShot {
    pub area: [i32; 4],
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl SceneShot {
    /// A frame read back from the scene's window, in GDI's BGRA order.
    pub fn from_bgra(area: [i32; 4], mut bgra: Vec<u8>) -> SceneShot {
        stage::seen::swap_red_blue(&mut bgra);
        SceneShot { area, width: area[2].max(1) as u32, height: area[3].max(1) as u32, rgba: bgra }
    }
}

/// What 直播画面 is shown of the scene: whether it wants frames (直播模式 is on) and the latest, numbered so it is
/// taken once.
#[derive(Default, Debug)]
pub struct SceneFeed {
    pub wanted: bool,
    shot: Option<Rc<SceneShot>>,
    number: u64,
}

pub type Feed = Rc<RefCell<SceneFeed>>;

impl SceneFeed {
    pub fn put(&mut self, shot: SceneShot) {
        self.shot = Some(Rc::new(shot));
        self.number += 1;
    }

    /// The scene ended or was stopped: 直播画面 shows it no more.
    pub fn clear(&mut self) {
        if self.shot.take().is_some() {
            self.number += 1;
        }
    }

    /// The frame showing now, and its number (a new number: a new frame, or none any more).
    pub fn shot(&self) -> (u64, Option<Rc<SceneShot>>) {
        (self.number, self.shot.clone())
    }
}

/// A scene drawn offscreen only, at the size of the game's screen: 基础模式 with 直播模式 shows it in 直播画面 and
/// never over the game.
pub struct Headless {
    scene: Box<dyn Scene + Send>,
    painter: Painter,
    off: Offscreen,
    area: [i32; 4],
}

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Headless {
    /// `area`: where it would play on the screen (x, y, width, height).
    pub fn new(gpu: &Gpu, scene: Box<dyn Scene + Send>, area: [i32; 4]) -> Headless {
        let (width, height) = (area[2].max(1) as u32, area[3].max(1) as u32);
        let painter = Painter::new(gpu, width, height, FORMAT, None);
        if let Some(still) = scene.still() {
            painter.set_still(gpu, &still);
        }
        Headless { scene, painter, off: Offscreen::new(gpu, width, height, FORMAT), area }
    }

    pub fn duration(&self) -> f64 {
        self.scene.duration()
    }

    /// The scene at t, as 直播画面 shows it; Err when the device failed.
    pub fn shot(&mut self, gpu: &Gpu, t: f64) -> Result<SceneShot, String> {
        let (frame, pixels) = shoot_into(self.scene.as_mut(), t, self.painter.still_texture());
        if let Some(pixels) = pixels {
            self.painter.set_still_pixels(gpu, &pixels);
        }
        self.painter.render(gpu, &frame, &self.off.view);
        let (width, height) = (self.area[2].max(1) as u32, self.area[3].max(1) as u32);
        let rgba = self.off.read(gpu)?;
        gpu.check()?;
        Ok(SceneShot { area: self.area, width, height, rgba })
    }
}

/// The tests that draw on the chip take turns: lavapipe (Linux's software Vulkan) can crash with several devices at once.
#[cfg(test)]
pub fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    static CHIP: std::sync::Mutex<()> = std::sync::Mutex::new(());
    CHIP.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A scene whose drop panics, as wgpu's queue does when its chip was lost or hangs.
#[cfg(test)]
pub struct PanicsDropped;

#[cfg(test)]
impl Scene for PanicsDropped {
    fn duration(&self) -> f64 {
        5.0
    }
    fn frame(&mut self, _t: f64) -> scenes::prim::Frame {
        scenes::prim::Frame::new()
    }
}

#[cfg(test)]
impl Drop for PanicsDropped {
    fn drop(&mut self) {
        panic!("timed out while waiting on the last successful submission");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stage::paint::Adapter;

    #[test]
    fn a_frame_is_taken_once_and_a_stopped_scene_takes_its_frame_away() {
        let mut feed = SceneFeed::default();
        let (none, empty) = feed.shot();
        assert!(empty.is_none());
        feed.put(SceneShot::from_bgra([10, 20, 1, 1], vec![1, 2, 3, 4]));
        let (first, shot) = feed.shot();
        assert_ne!(first, none);
        // GDI's blue-green-red becomes red-green-blue.
        assert_eq!(shot.as_deref().map(|shot| shot.rgba.clone()), Some(vec![3, 2, 1, 4]));
        assert_eq!(feed.shot().0, first, "the same frame until the next");
        feed.clear();
        let (cleared, gone) = feed.shot();
        assert!(gone.is_none());
        assert_ne!(cleared, first);
        feed.clear();
        assert_eq!(feed.shot().0, cleared, "nothing more to take away");
    }

    #[test]
    fn in_basic_mode_the_scene_is_drawn_offscreen_for_the_stream_and_moves() {
        let _turn = one_at_a_time();
        // No adapter here (no Mesa, no WARP): nothing to draw on.
        let Ok(gpu) = Gpu::new(Adapter::Default) else { return };
        let area = [100, 50, 320, 180];
        let stage = stage::geom::Placement { area, keep_clear: [180, 130, 80, 20], badge: None, seats: Vec::new() }.stage();
        let scene = stage::scene::make_on("stars", &stage, &gpu).expect("stars is made on any chip");
        let mut headless = Headless::new(&gpu, scene, area);
        assert!(headless.duration() > 2.0);
        let early = headless.shot(&gpu, 1.0).expect("a frame");
        let late = headless.shot(&gpu, 2.0).expect("a frame");
        assert_eq!((early.area, early.width, early.height), (area, 320, 180));
        assert_eq!(early.rgba.len(), 320 * 180 * 4);
        let seen = |shot: &SceneShot| shot.rgba.chunks(4).filter(|p| p[3] > 0).count();
        assert!(seen(&early) > 320 * 180 / 50, "the scene draws nothing");
        assert_ne!(early.rgba, late.rgba, "the scene does not move");
        gpu.device.destroy();
        assert!(headless.shot(&gpu, 2.1).is_err(), "a lost device: said, not a panic");
    }

    /// 直播画面's frames when a scene ticks every `tick` ms for 5 s, `work` ms going into each: the seconds they come at.
    fn taken(tick: u64, work: u64) -> Vec<f64> {
        let start = Instant::now();
        let (mut pace, mut at, mut frames) = (Pace::default(), 0, Vec::new());
        while at < 5000 {
            let now = start + Duration::from_millis(at);
            let due = pace.due(now);
            if due {
                pace.took(now);
                frames.push(at as f64 / 1000.0);
            }
            at += tick + if due { work } else { 0 };
        }
        frames
    }

    #[test]
    fn the_stream_gets_its_frames_from_a_scene_that_ticks_every_33_ms() {
        use scenes::play::{Level, Turn};
        let level = |frames: &[f64]| {
            let mut turn = Turn::new(false, false);
            frames.iter().fold(Level::Full, |_, &t| turn.at(t, t).level)
        };
        for tick in [33, 34, 35, 47] {
            let frames = taken(tick, 0);
            assert!((100..=115).contains(&frames.len()), "{} frames in 5 s at {tick} ms", frames.len());
            assert_eq!(level(&frames), Level::Full, "a PC that keeps up, at {tick} ms");
        }
        assert_eq!(level(&taken(33, 60)), Level::Light, "a frame every 93 ms: slow");
    }
}
