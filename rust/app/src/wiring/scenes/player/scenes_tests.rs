use super::super::super::scene_feed::one_at_a_time;
use super::super::super::stubs::{Rect, ScenePlayer, Stage, Target};
use super::*;

fn stage(target: Target) -> Stage {
    Stage { game: Rect { x: 0, y: 0, w: 640, h: 360 }, button: Rect { x: 200, y: 250, w: 240, h: 40 }, target }
}

/// The glance waits while a scene is over the game, and only then.
#[test]
fn the_stage_covers_the_screen_only_while_a_scene_plays() {
    let _turn = one_at_a_time();
    let mut scenes = StageScenes::default();
    assert!(!scenes.covers_screen() && !scenes.running(), "nothing plays yet");
    // claw is made on a thread: covered from the play on, before its first frame.
    scenes.play("claw", stage(Target::Screen));
    let notes = scenes.notes();
    if notes.iter().any(|note| note.contains("no GPU")) {
        return;
    }
    assert!(scenes.covers_screen() && scenes.running(), "a scene is on its way: {notes:?}");
    scenes.stop();
    assert!(!scenes.covers_screen() && !scenes.running(), "stopped");
    // Into 直播模式's window only: nothing over the game, and drawn on the scene's timer all the same.
    scenes.play("stars", stage(Target::Stream));
    assert!(!scenes.covers_screen() && scenes.running());
}

#[cfg(not(windows))]
mod on_the_stand_in {
    use super::super::super::super::uncaught;
    use super::window::{FRAMES, REFUSED, SHOWN};
    use super::*;

    /// The scenes, with 直播模式 on; None where this machine has no chip at all to draw on.
    fn scenes() -> Option<StageScenes> {
        let mut scenes = StageScenes::default();
        scenes.open_gpu().ok()?;
        scenes.feed.borrow_mut().wanted = true;
        Some(scenes)
    }

    fn lose(scenes: &StageScenes) {
        scenes.gpu.as_ref().expect("a gpu").device.destroy();
    }

    /// Ticks until `done`, up to two minutes: claw and lyre take a while to make here.
    fn until(scenes: &mut StageScenes, done: impl Fn(&StageScenes) -> bool) {
        let since = Instant::now();
        while !done(scenes) {
            assert!(since.elapsed().as_secs() < 120, "{:?}", scenes.notes);
            scenes.tick();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn a_lost_gpu_ends_the_scene_and_the_next_one_opens_it_again() {
        let _turn = one_at_a_time();
        let Some(mut scenes) = scenes() else { return };
        uncaught::take();
        for (round, target) in [Target::Screen, Target::Screen, Target::Stream, Target::Stream].into_iter().enumerate() {
            scenes.play("ice", stage(target));
            scenes.tick();
            assert!(scenes.running(), "{round}: it plays: {:?}", scenes.notes);
            assert_eq!(SHOWN.get(), i32::from(target == Target::Screen));
            assert!(scenes.feed.borrow().shot().1.is_some(), "{round}: 直播画面 shows it");
            scenes.notes();
            lose(&scenes);
            until(&mut scenes, |scenes| !scenes.running());
            assert_eq!(SHOWN.get(), 0, "{round}: the game's screen is clear");
            assert!(scenes.feed.borrow().shot().1.is_none(), "{round}: 直播画面 too");
            assert!(scenes.gpu.is_none());
            for _ in 0..5 {
                scenes.tick();
            }
            let notes = scenes.notes();
            assert_eq!(notes.iter().filter(|note| note.contains("the GPU failed under ice")).count(), 1, "said once: {notes:?}");
        }
        assert!(!uncaught::take(), "answered here, not 出了点问题 in the pill");
    }

    #[test]
    fn a_gpu_lost_between_scenes_or_while_one_is_made_is_opened_again() {
        let _turn = one_at_a_time();
        let Some(mut scenes) = scenes() else { return };
        assert!(scenes.warm_ahead("claw", stage(Target::Screen)));
        lose(&scenes);
        scenes.play("stars", stage(Target::Screen));
        assert!(scenes.playing.is_some() && scenes.ahead.is_empty(), "{:?}", scenes.notes);
        // Lost while its pictures are made: the scene ends, and no music waits for it for ever.
        scenes.play("claw", stage(Target::Screen));
        assert!(scenes.waiting());
        lose(&scenes);
        scenes.tick();
        assert!(!scenes.waiting() && !scenes.running());
        scenes.play("claw", stage(Target::Screen));
        until(&mut scenes, |scenes| !scenes.waiting());
        assert!(scenes.playing.is_some() && SHOWN.get() == 1, "{:?}", scenes.notes);
    }

    /// The first frame not shown: the scene is made again on WARP, where its old pictures were another device's.
    #[test]
    fn a_scene_whose_first_frame_is_not_shown_plays_on_warp() {
        let _turn = one_at_a_time();
        for key in ["ice", "claw"] {
            let Some(mut scenes) = scenes() else { return };
            assert!(scenes.warm_ahead("lyre", stage(Target::Screen)));
            REFUSED.set(1);
            scenes.play(key, stage(Target::Screen));
            until(&mut scenes, |scenes| !scenes.waiting());
            assert_eq!(scenes.warp, Warp::Session, "the chip works and shows nothing: {:?}", scenes.notes);
            assert!(scenes.ahead.is_empty(), "made on the old device");
            let playing = scenes.playing.as_ref().expect("it plays on WARP");
            assert_eq!(playing.window.path(), Path::Layered);
            let before = FRAMES.get();
            scenes.tick();
            assert!(scenes.running() && FRAMES.get() == before + 1, "{:?}", scenes.notes);
            // WARP shows nothing either: not played, and not tried over and over.
            REFUSED.set(1);
            scenes.play("stars", stage(Target::Screen));
            assert!(!scenes.running() && REFUSED.get() == 0 && SHOWN.get() == 0);
        }
    }

    /// A panic of wgpu's (a lost device under a wait) is answered as a loss is.
    #[test]
    fn a_panic_under_a_scene_ends_it_and_not_the_app() {
        let _turn = one_at_a_time();
        let Some(mut scenes) = scenes() else { return };
        scenes.play("stars", stage(Target::Screen));
        scenes.safely(|_| panic!("Device::poll"));
        assert!(!scenes.running() && scenes.gpu.is_none() && SHOWN.get() == 0);
        scenes.play("stars", stage(Target::Screen));
        assert!(scenes.running());
    }

    /// wgpu panics as the last thing on a chip that was lost or hangs is dropped.
    #[test]
    fn a_panic_as_a_scene_is_let_go_of_never_closes_the_app() {
        let _turn = one_at_a_time();
        use super::super::super::super::scene_feed::PanicsDropped;
        let Some(mut scenes) = scenes() else { return };
        for target in [Target::Screen, Target::Stream] {
            scenes.install("stars", Box::new(PanicsDropped), stage(target)).expect("it plays");
            assert!(scenes.running());
            scenes.stop();
            assert!(!scenes.running() && SHOWN.get() == 0);
            scenes.install("stars", Box::new(PanicsDropped), stage(target)).expect("it plays");
            scenes.play("stars", stage(target));
            assert!(scenes.running(), "{:?}", scenes.notes);
        }
        scenes.ahead.push(Ahead { key: "claw".into(), stage: stage(Target::Screen), state: AheadState::Made(Box::new(PanicsDropped)) });
        scenes.drop_gpu();
        assert!(scenes.ahead.is_empty() && scenes.gpu.is_none());
    }
}
