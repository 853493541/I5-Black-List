//! The 嘉宾 scenes over the game (through the stage crate): the scene made for the game's screen with
//! the button left bare, its frames drawn on the window's timer until it has run its length.

use super::stubs::{Rect, Stage};

fn xywh(rect: Rect) -> [i32; 4] {
    [rect.x, rect.y, rect.w, rect.h]
}

/// What a scene is played with: the game's screen, and the button with its marks to leave bare.
pub fn placement(stage: &Stage) -> stage::geom::Placement {
    stage::geom::Placement { area: xywh(stage.game), keep_clear: xywh(stage.button), badge: None, seats: Vec::new() }
}

/// The scene for this key on this stage; None for a key this build has no port of (it plays nothing).
pub fn make(key: &str, stage: &Stage) -> Option<Box<dyn stage::scene::Scene + Send>> {
    stage::scene::make(key, &placement(stage).stage())
}

/// How far the button may sit from where a scene made ahead left it bare, in pixels, for that scene to play.
const NEAR_PX: i32 = 12;

/// Whether a scene made ahead for `ahead` fits `wanted`: the same game screen, and the button where it left it bare.
pub fn fits(ahead: &Stage, wanted: &Stage) -> bool {
    let (a, b) = (ahead.button, wanted.button);
    ahead.game == wanted.game && [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h].iter().all(|d| d.abs() <= NEAR_PX)
}

#[cfg(windows)]
pub use self::player::StageScenes;

// Off Windows only the tests play here, into a stand-in for the window.
#[cfg(any(windows, test))]
mod player {
    use super::super::scene_feed::{Feed, Headless, Pace, SceneShot};
    use super::super::stubs::{ScenePlayer, Stage, Target};
    use super::super::uncaught::{catching, let_go};
    use super::super::worker::panic_text;
    use stage::paint::{Adapter, Gpu};
    use stage::scene::{shoot_into, Scene};
    #[cfg(windows)]
    use stage::window;
    use std::panic::AssertUnwindSafe;
    use window::{Overlay, Path};

    #[cfg(not(windows))]
    #[path = "scenes_window_tests.rs"]
    mod window;
    #[cfg(test)]
    #[path = "scenes_tests.rs"]
    mod tests;

    use std::sync::mpsc::{channel, Receiver};
    use std::time::Instant;

    type Made = Option<Box<dyn Scene + Send>>;

    /// A scene whose pictures take a while, made ahead for where a lobby will play it.
    struct Ahead {
        key: String,
        stage: Stage,
        state: AheadState,
    }

    enum AheadState {
        Making(Receiver<Made>),
        Made(Box<dyn Scene + Send>),
    }

    /// Frames timed for the log at each scene's start.
    const TIMED: usize = 5;
    /// How long a scene has to show its pixels before Composition is judged (seconds after the first frame).
    const LOOK_FROM: f64 = 0.3;
    const LOOK_UNTIL: f64 = 2.5;

    struct Playing {
        key: String,
        scene: Box<dyn Scene + Send>,
        window: Overlay,
        since: Instant,
        times: Vec<f64>,
        /// The desktop under the window before the first frame (Composition only, until it is judged).
        before: Option<Vec<u8>>,
    }

    /// Whether scenes play on WARP because the hardware chip showed no first frame.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    enum Warp {
        #[default]
        No,
        /// The chip failed or was lost under the scene: the next one opens it again.
        ThisScene,
        /// The chip works but shows nothing in either window.
        Session,
    }

    /// The GPU, opened at the first scene and again after it failed, and the scene that plays. Every step is said in `notes` for the log; a
    /// failure falls back (another adapter, the layered window, WARP) and says why, never silently.
    #[derive(Default)]
    pub struct StageScenes {
        gpu: Option<Gpu>,
        warp: Warp,
        playing: Option<Playing>,
        /// A scene whose pictures take long to make (clock::WARMED), made on a thread, and where it will play.
        warming: Option<(Receiver<Made>, Stage, String)>,
        /// Those made ahead, before any lobby asks (one made at a time).
        ahead: Vec<Ahead>,
        /// The path this PC needs (a Composition that showed nothing): kept for the session.
        path: Option<Path>,
        notes: Vec<String>,
        /// 基础模式 with 直播模式: the scene drawn offscreen only, for 直播画面.
        streamed: Option<Streamed>,
        /// 直播画面's copy of the scene, and when it takes the next frame.
        feed: Feed,
        pace: Pace,
    }

    struct Streamed {
        key: String,
        headless: Headless,
        since: Instant,
    }

    /// Draws the scene at t: its shapes, and the picture a scene that paints itself hands over. Err once the device
    /// failed: wgpu draws on as if nothing were wrong.
    fn draw(gpu: &Gpu, window: &mut Overlay, scene: &mut dyn Scene, t: f64) -> Result<scenes::prim::Frame, String> {
        // A scene with its own renderer draws straight into the window's still picture; nothing is read back.
        let (frame, pixels) = shoot_into(scene, t, window.still_texture());
        if let Some(pixels) = pixels {
            window.set_still_pixels(gpu, &pixels);
        }
        window.present(gpu, &frame)?;
        gpu.check()?;
        Ok(frame)
    }

    impl StageScenes {
        fn note(&mut self, line: String) {
            self.notes.push(line);
        }

        /// Runs what uses the GPU. A device that failed or was lost (a driver update or reset, a chip switched off), or a
        /// panic of wgpu's over it, ends the scene, never the app.
        fn safely(&mut self, run: impl FnOnce(&mut Self)) {
            let why = match catching(AssertUnwindSafe(|| run(self))) {
                Ok(()) => self.gpu.as_ref().and_then(|gpu| gpu.check().err()),
                Err(panic) => Some(panic_text(&*panic)),
            };
            let Some(why) = why else { return };
            let playing = self.playing.as_ref().map(|playing| &playing.key).or(self.streamed.as_ref().map(|streamed| &streamed.key));
            let ended = playing.or(self.warming.as_ref().map(|(_, _, key)| key)).map(|key| format!(" under {key}, which ends"));
            self.note(format!("Scene: the GPU failed{}: {why}; opened again for the next", ended.unwrap_or_default()));
            self.drop_gpu();
        }

        /// The GPU let go of, with everything made on it: what plays, and the scenes made ahead.
        fn drop_gpu(&mut self) {
            self.stop();
            let_go(std::mem::take(&mut self.ahead));
            let_go(self.gpu.take());
            self.warp = Warp::No;
        }

        /// The GPU: the chip the desktop is on first (a hybrid laptop's other chip may present nothing), then the
        /// system's choice, then WARP.
        fn open_gpu(&mut self) -> Result<(), String> {
            if self.gpu.as_ref().is_some_and(Gpu::works) {
                return Ok(());
            }
            if let Some(why) = self.gpu.as_ref().and_then(|gpu| gpu.check().err()) {
                self.note(format!("Scene: the GPU failed since the last scene: {why}; opened again"));
                self.drop_gpu();
            }
            self.note(format!("Scene: adapters {:?}; monitors on {:04x?}", stage::paint::adapters(), window::display_ids()));
            let mut why = Vec::new();
            for which in [Adapter::Display, Adapter::Default, Adapter::Software] {
                match Gpu::new(which) {
                    Ok(gpu) => {
                        self.note(format!("Scene: GPU {which:?}: {}", gpu.name()));
                        self.gpu = Some(gpu);
                        return Ok(());
                    }
                    Err(error) => why.push(format!("{which:?}: {error}")),
                }
            }
            Err(format!("no GPU: {}", why.join("; ")))
        }

        /// Makes a scene whose pictures take 0.6 to 2.5 s on a thread, on the same device.
        fn make_off_thread(&self, key: &str, stage: &Stage) -> Result<Receiver<Made>, String> {
            let Some(gpu) = self.gpu.as_ref() else { return Err("no GPU".into()) };
            let inner = super::placement(stage).stage();
            let gpu = gpu.clone();
            let (sender, made) = channel();
            let made_key = key.to_string();
            std::thread::Builder::new()
                .name("SceneWarm".into())
                .spawn(move || {
                    let _ = catching(AssertUnwindSafe(move || sender.send(stage::scene::make_on(&made_key, &inner, &gpu))));
                })
                .map_err(|error| error.to_string())?;
            Ok(made)
        }

        /// Those made ahead: done ones kept, failed ones dropped.
        fn tick_ahead(&mut self) {
            let mut failed = Vec::new();
            for ahead in &mut self.ahead {
                let AheadState::Making(made) = &ahead.state else { continue };
                match made.try_recv() {
                    Ok(Some(scene)) => ahead.state = AheadState::Made(scene),
                    Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => failed.push(ahead.key.clone()),
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                }
            }
            for key in failed {
                self.note(format!("Scene {key}: not made ahead"));
                self.ahead.retain(|ahead| ahead.key != key);
            }
        }

        fn start(&mut self, key: &str, stage: Stage) -> Result<(), String> {
            if self.warp == Warp::ThisScene {
                self.drop_gpu();
            }
            self.open_gpu()?;
            if stage::clock::WARMED.contains(&key) {
                self.tick_ahead();
                if let Some(at) = self.ahead.iter().position(|ahead| ahead.key == key && super::fits(&ahead.stage, &stage)) {
                    let ahead = self.ahead.remove(at);
                    match ahead.state {
                        AheadState::Made(scene) => {
                            self.note(format!("Scene {key}: made ahead, shown at once"));
                            return self.install(key, scene, stage);
                        }
                        AheadState::Making(made) => {
                            self.note(format!("Scene {key}: being made ahead, shown once made"));
                            self.warming = Some((made, stage, key.to_string()));
                            return Ok(());
                        }
                    }
                }
            }
            self.make(key, stage)
        }

        /// The scene made on the GPU open now, and shown: at once, or once its thread has made it.
        fn make(&mut self, key: &str, stage: Stage) -> Result<(), String> {
            if stage::clock::WARMED.contains(&key) {
                let made = self.make_off_thread(key, &stage)?;
                self.warming = Some((made, stage, key.to_string()));
                return Ok(());
            }
            let Some(gpu) = self.gpu.as_ref() else { return Ok(()) };
            let inner = super::placement(&stage).stage();
            match stage::scene::make_on(key, &inner, gpu) {
                Some(scene) => self.install(key, scene, stage),
                None => Err("this version has no such scene".into()),
            }
        }

        /// The scene made: over the game, or in 基础模式 with 直播模式 only into 直播画面 (drawn offscreen).
        fn install(&mut self, key: &str, scene: Box<dyn Scene + Send>, stage: Stage) -> Result<(), String> {
            if stage.target == Target::Screen {
                return self.show(key, scene, stage);
            }
            let Some(gpu) = self.gpu.as_ref() else { return Err("no GPU".into()) };
            let area = super::xywh(stage.game);
            let headless = Headless::new(gpu, scene, area);
            self.note(format!("Scene {key}: playing only into 直播画面 (基础模式) at {area:?} on {}", gpu.name()));
            self.streamed = Some(Streamed { key: key.into(), headless, since: Instant::now() });
            self.pace = Pace::default();
            Ok(())
        }

        /// 直播画面's new frame; one that could not be read back is said, and the next one tried.
        fn fed(&mut self, shot: Result<SceneShot, String>, now: Instant) {
            self.pace.took(now);
            match shot {
                Ok(shot) => self.feed.borrow_mut().put(shot),
                Err(error) => self.note(format!("Scene: no frame for 直播画面: {error}")),
            }
        }

        /// The scene 直播画面 alone shows: its next frame, or stopped once it has run its length.
        fn tick_streamed(&mut self) {
            let (Some(streamed), Some(gpu)) = (self.streamed.as_mut(), self.gpu.as_ref()) else { return };
            let t = streamed.since.elapsed().as_secs_f64();
            if t >= streamed.headless.duration() {
                let key = streamed.key.clone();
                self.note(format!("Scene {key}: ended in 直播画面"));
                return self.stop();
            }
            let now = Instant::now();
            if !self.pace.due(now) {
                return;
            }
            let shot = streamed.headless.shot(gpu, t);
            self.fed(shot, now);
        }

        /// The window for the scene, shown with its first frame: the forced or learned path, else Composition then
        /// Layered; on a chip that fails both, or fails altogether, WARP's layered window, tried once.
        fn show(&mut self, key: &str, mut scene: Box<dyn Scene + Send>, stage: Stage) -> Result<(), String> {
            let area = super::xywh(stage.game);
            let prefer = if self.warp == Warp::No { window::forced_path().or(self.path) } else { Some(Path::Layered) };
            let mut panicked = false;
            let opened = catching(AssertUnwindSafe(|| self.open_window(key, scene.as_mut(), area, prefer))).unwrap_or_else(|panic| {
                panicked = true;
                Err(panic_text(&*panic))
            });
            match opened {
                Ok((window, before)) => {
                    self.playing = Some(Playing { key: key.into(), scene, window, since: Instant::now(), times: Vec::new(), before });
                    Ok(())
                }
                Err(error) if self.warp == Warp::No => {
                    self.note(format!("Scene {key}: {error}; trying WARP"));
                    let failed = panicked || self.gpu.as_ref().is_some_and(|gpu| gpu.check().is_err());
                    self.drop_gpu();
                    self.gpu = Some(Gpu::new(Adapter::Software)?);
                    self.warp = if failed { Warp::ThisScene } else { Warp::Session };
                    self.note(format!("Scene: GPU Software: {}", self.gpu.as_ref().map(Gpu::name).unwrap_or_default()));
                    // The scene's pictures are the old device's: made again on this one.
                    self.make(key, stage)
                }
                Err(error) => Err(error),
            }
        }

        fn open_window(
            &mut self,
            key: &str,
            scene: &mut (dyn Scene + Send),
            area: [i32; 4],
            prefer: Option<Path>,
        ) -> Result<(Overlay, Option<Vec<u8>>), String> {
            let Some(gpu) = self.gpu.as_ref() else { return Err("no GPU".into()) };
            let started = Instant::now();
            let mut over = Overlay::open(gpu, area, prefer).map_err(|e| format!("no window: {e}"))?;
            if let Some(still) = scene.still() {
                over.set_still(gpu, &still);
            }
            let path = over.path();
            // The desktop before the scene: what Composition's pixels are judged against.
            let before = (path == Path::Composition).then(|| window::capture(area).ok()).flatten();
            draw(gpu, &mut over, scene, 0.0).map_err(|e| format!("{path:?}: first frame not shown: {e}"))?;
            over.show().map_err(|e| format!("{path:?}: window not shown: {e}"))?;
            let tried = if over.tried.is_empty() { String::new() } else { format!(" (failed first: {})", over.tried.join("; ")) };
            let line = format!(
                "Scene {key}: playing via {path:?} at {area:?} on {}, first frame {:.0} ms{tried}",
                gpu.name(),
                started.elapsed().as_secs_f64() * 1000.0
            );
            self.note(line);
            Ok((over, before))
        }

        /// Composition only: whether the scene's pixels are on the desktop; if not, the layered window for the rest
        /// of the session, this scene moved to it.
        fn judge(&mut self, frame: &scenes::prim::Frame, t: f64) {
            let (Some(playing), Some(gpu)) = (self.playing.as_mut(), self.gpu.as_ref()) else { return };
            let Some(before) = playing.before.as_ref() else { return };
            if t < LOOK_FROM {
                return;
            }
            let area = playing.window.area();
            let after = window::capture(area).and_then(|after| Ok((after, playing.window.read_back_bgra(gpu, frame)?)));
            let share = after.as_ref().ok().and_then(|(after, expected)| stage::seen::shown_share(before, after, expected));
            let key = playing.key.clone();
            match share {
                Some(share) if share >= stage::seen::SHOWN => {
                    playing.before = None;
                    self.note(format!("Scene {key}: on screen ({:.0} % of its pixels)", share * 100.0));
                }
                Some(share) => {
                    playing.before = None;
                    self.note(format!("Scene {key}: Composition showed {:.0} % of its pixels on screen: using Layered", share * 100.0));
                    self.path = Some(Path::Layered);
                    self.move_to_layered();
                }
                None if t > LOOK_UNTIL => {
                    playing.before = None;
                    let why = after.err().unwrap_or_else(|| "too few solid pixels".into());
                    self.note(format!("Scene {key}: not judged on screen: {why}"));
                }
                None => {}
            }
        }

        fn move_to_layered(&mut self) {
            let (Some(playing), Some(gpu)) = (self.playing.as_mut(), self.gpu.as_ref()) else { return };
            let area = playing.window.area();
            match Overlay::open(gpu, area, Some(Path::Layered)) {
                Ok(mut window) => {
                    if let Some(still) = playing.scene.still() {
                        window.set_still(gpu, &still);
                    }
                    let t = playing.since.elapsed().as_secs_f64();
                    let shown = draw(gpu, &mut window, playing.scene.as_mut(), t).and_then(|_| window.show());
                    playing.window.hide();
                    playing.window = window;
                    if let Err(error) = shown {
                        self.notes.push(format!("Scene: Layered not shown: {error}"));
                    }
                }
                Err(error) => self.notes.push(format!("Scene: no Layered window: {error}")),
            }
        }
    }

    impl ScenePlayer for StageScenes {
        fn play(&mut self, scene_key: &str, stage: Stage) {
            self.stop();
            self.safely(|scenes| {
                if let Err(error) = scenes.start(scene_key, stage) {
                    scenes.note(format!("Scene {scene_key}: not played: {error}"));
                }
            });
        }

        fn stop(&mut self) {
            let_go(self.warming.take());
            let_go(self.streamed.take());
            if let Some(playing) = self.playing.take() {
                playing.window.hide();
                let_go(playing);
            }
            self.feed.borrow_mut().clear();
            self.pace = Pace::default();
        }

        fn tick(&mut self) {
            self.safely(Self::turn);
        }

        fn running(&self) -> bool {
            self.playing.is_some() || self.streamed.is_some() || self.warming.is_some()
        }

        fn notes(&mut self) -> Vec<String> {
            std::mem::take(&mut self.notes)
        }

        /// A scene over the game, or about to be: it covers 推演成功, so the 400 ms glance
        /// would read the lobby as gone, or start a check that stops the scene it is looking through.
        fn covers_screen(&self) -> bool {
            self.playing.is_some() || self.warming.as_ref().is_some_and(|(_, stage, _)| stage.target == Target::Screen)
        }

        fn feed_into(&mut self, feed: Feed) {
            self.feed = feed;
        }

        fn waiting(&self) -> bool {
            self.warming.is_some()
        }

        fn warm_ahead(&mut self, scene_key: &str, stage: Stage) -> bool {
            // Failed: nothing to wait for, it is made when it plays.
            let mut done = true;
            self.safely(|scenes| done = scenes.make_ahead(scene_key, stage));
            done
        }
    }

    impl StageScenes {
        /// One turn: the scene just made shown, or the next frame of the one that plays.
        fn turn(&mut self) {
            self.tick_ahead();
            if let Some((made, stage, key)) = &self.warming {
                match made.try_recv() {
                    Ok(scene) => {
                        let (stage, key) = (*stage, key.clone());
                        self.warming = None;
                        let shown = match scene {
                            Some(scene) => self.install(&key, scene, stage),
                            None => Err("this version has no such scene".into()),
                        };
                        if let Err(error) = shown {
                            self.note(format!("Scene {key}: not played: {error}"));
                        }
                    }
                    // Still made. A chip lost meanwhile ends the scene now (`safely`): the music waits for no scene.
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        let _ = self.gpu.as_ref().map(Gpu::answers);
                        return;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.note(format!("Scene {key}: not played: its pictures were not made"));
                        self.warming = None;
                    }
                }
            }
            if self.streamed.is_some() {
                return self.tick_streamed();
            }
            let now = Instant::now();
            let due = self.feed.borrow().wanted && self.pace.due(now);
            let (Some(playing), Some(gpu)) = (self.playing.as_mut(), self.gpu.as_ref()) else { return };
            let t = playing.since.elapsed().as_secs_f64();
            if t >= playing.scene.duration() {
                return self.stop();
            }
            let started = Instant::now();
            let drawn = draw(gpu, &mut playing.window, playing.scene.as_mut(), t);
            // Only the stage's own messages: the app's event loop dispatches the rest (a thread-wide pump took the main
            // window's clicks away from it).
            playing.window.pump_own();
            match drawn {
                Ok(frame) => {
                    // 完整模式 with 直播模式: 直播画面 copies what the scene shows over the game.
                    let shot = due.then(|| playing.window.read_back_bgra(gpu, &frame).map(|px| SceneShot::from_bgra(playing.window.area(), px)));
                    if playing.times.len() < TIMED {
                        playing.times.push(started.elapsed().as_secs_f64() * 1000.0);
                        if playing.times.len() == TIMED {
                            let line = format!("Scene {}: first frames {:.1?} ms", playing.key, playing.times);
                            self.note(line);
                        }
                    }
                    if let Some(shot) = shot {
                        self.fed(shot, now);
                    }
                    self.judge(&frame, t);
                }
                // The device itself failed: `safely` ends the scene.
                Err(_) if gpu.check().is_err() => {}
                Err(error) => {
                    let (key, path) = (playing.key.clone(), playing.window.path());
                    self.note(format!("Scene {key}: frame not shown via {path:?}: {error}"));
                    if path == Path::Composition {
                        self.path = Some(Path::Layered);
                        self.move_to_layered();
                    } else {
                        self.stop();
                    }
                }
            }
        }

        fn make_ahead(&mut self, scene_key: &str, stage: Stage) -> bool {
            if self.ahead.iter().any(|ahead| ahead.key == scene_key && super::fits(&ahead.stage, &stage)) {
                return true;
            }
            if self.ahead.iter().any(|ahead| matches!(ahead.state, AheadState::Making(_))) {
                return false;
            }
            if let Err(error) = self.open_gpu() {
                self.note(format!("Scene {scene_key}: not made ahead: {error}"));
                return true;
            }
            self.ahead.retain(|ahead| ahead.key != scene_key);
            match self.make_off_thread(scene_key, &stage) {
                Ok(made) => {
                    self.note(format!("Scene {scene_key}: made ahead for {:?}", super::xywh(stage.game)));
                    self.ahead.push(Ahead { key: scene_key.to_string(), stage, state: AheadState::Making(made) });
                }
                Err(error) => self.note(format!("Scene {scene_key}: not made ahead: {error}")),
            }
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::stubs::Target;
    use super::*;

    fn stage() -> Stage {
        Stage { game: Rect { x: -1920, y: 0, w: 1920, h: 1080 }, button: Rect { x: -1371, y: 749, w: 556, h: 94 }, target: Target::Screen }
    }

    #[test]
    fn the_scene_leaves_the_button_bare_on_the_games_screen() {
        let place = placement(&stage());
        assert_eq!(place.area, [-1920, 0, 1920, 1080]);
        let inner = place.stage();
        assert_eq!((inner.width, inner.height), (1920.0, 1080.0));
        // 28 points either side of the button, 30 above it, down to the bottom of the game.
        assert_eq!(inner.gap, [549.0 - 28.0, 749.0 - 30.0, 556.0 + 56.0, 1080.0 - 749.0 + 30.0]);
    }

    #[test]
    fn a_scene_made_ahead_plays_on_the_same_screen_with_the_button_where_it_left_it_bare() {
        let made = stage();
        let moved = |dx: i32, dw: i32| Stage { button: Rect { x: made.button.x + dx, w: made.button.w + dw, ..made.button }, ..made };
        assert!(fits(&made, &made));
        assert!(fits(&made, &moved(12, -12)), "a lobby's button found a few pixels off");
        assert!(!fits(&made, &moved(13, 0)), "too far: the scene would cover it");
        assert!(!fits(&made, &moved(0, 20)));
        let other_screen = Stage { game: Rect { x: 0, ..made.game }, ..made };
        assert!(!fits(&made, &other_screen));
        assert!(fits(&made, &Stage { target: Target::Stream, ..made }), "made the same for 直播画面");
    }

    #[test]
    fn a_ported_scene_is_made_and_an_unported_one_plays_nothing() {
        assert!(make("stars", &stage()).is_some_and(|scene| scene.duration() > 0.0));
        assert!(make("no-such-scene", &stage()).is_none());
    }
}
