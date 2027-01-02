//! The timer a 嘉宾 scene is drawn on: 33 ms, about 30 pictures a second, and only while one plays or is being made. On the
//! window's 50 ms timer a scene had 16 to 20. winit waits on a high-resolution timer (Windows 10 1803 and later), so the
//! 33 ms are kept without raising the system's timer resolution; an older Windows gives 47.

use std::rc::{Rc, Weak};
use std::time::Duration;

#[derive(Default)]
pub struct SceneTimer {
    timer: Rc<slint::Timer>,
}

impl SceneTimer {
    /// Runs `turn` every tick until it says there is nothing more to draw; nothing when it runs already.
    pub fn run(&self, mut turn: impl FnMut() -> bool + 'static) {
        if self.timer.running() {
            return;
        }
        let timer: Weak<slint::Timer> = Rc::downgrade(&self.timer);
        self.timer.start(slint::TimerMode::Repeated, Duration::from_millis(stage::clock::TICK_MS), move || {
            if !turn() {
                if let Some(timer) = timer.upgrade() {
                    timer.stop();
                }
            }
        });
    }

    pub fn running(&self) -> bool {
        self.timer.running()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Clock(Rc<Cell<u64>>);

    impl slint::platform::Platform for Clock {
        fn create_window_adapter(&self) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
            Err(slint::PlatformError::NoPlatform)
        }
        fn duration_since_start(&self) -> Duration {
            Duration::from_millis(self.0.get())
        }
    }

    #[test]
    fn a_scene_gets_30_turns_a_second_while_it_runs_and_none_after() {
        let clock = Rc::new(Cell::new(0));
        slint::platform::set_platform(Box::new(Clock(clock.clone()))).expect("a thread of its own");
        let (timer, turns) = (SceneTimer::default(), Rc::new(Cell::new(0)));
        assert!(!timer.running(), "nothing while no scene plays");
        for second in 1..=2 {
            // Played for a second, asked to run again on every turn of the window's 50 ms timer.
            let (counted, end) = (turns.clone(), clock.get() + 1000);
            let turn = {
                let clock = clock.clone();
                move || {
                    counted.set(counted.get() + 1);
                    clock.get() < end
                }
            };
            for _ in 0..1500 {
                if clock.get() < end && clock.get().is_multiple_of(50) {
                    timer.run(turn.clone());
                }
                clock.set(clock.get() + 1);
                slint::platform::update_timers_and_animations();
            }
            assert!((29..=32).contains(&(turns.get() / second)), "{} turns", turns.get());
            assert!(!timer.running(), "the scene ended: the timer rests");
        }
    }
}
