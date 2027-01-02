//! One play of a scene: its seed, so no two plays are quite the same, and how much of it this PC is asked to draw.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// How much of a scene is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Everything, as designed.
    Full,
    /// The same picture without its costliest extras, for a PC that cannot draw Full in time.
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Play {
    /// 0 is the scene as its pictures show it (posters, tests); any other number moves the small things about.
    pub seed: u32,
    pub level: Level,
}

/// The play the pictures are taken of.
pub const STILL: Play = Play { seed: 0, level: Level::Full };

/// A frame this long after the one before it came late. In time is 33 ms (the scenes' tick), 47 where Windows' timers
/// keep to its 15.6 ms steps (before 10 1803), and 33 and 67 in turn for 直播画面 alone, which skips a tick now and then.
const LATE_S: f64 = 0.07;
/// This long without a frame is a pause, not a slow PC.
const PAUSE_S: f64 = 1.0;
/// So many more late frames than frames in time, and the rest is drawn Light.
const TOO_LATE: u32 = 8;

/// A real play found this PC too slow for Full: the next ones start Light, until the app is started again.
static SLOW: AtomicBool = AtomicBool::new(false);
static PLAYS: AtomicU32 = AtomicU32::new(0);

/// The play of each frame of a scene that is made once and may be played many times.
pub struct Turn {
    play: Play,
    /// A fixed play, for tests: neither seed nor level changes.
    fixed: bool,
    /// Whether a slow play here says anything about the next (a small preview does not).
    counts: bool,
    last_t: f64,
    last_now: Option<f64>,
    late: u32,
}

impl Turn {
    /// `cpu`: the scene is drawn without a graphics chip, never fast enough for Full. `counts`: it covers a game's screen.
    pub fn new(cpu: bool, counts: bool) -> Self {
        let slow = cpu || (counts && SLOW.load(Ordering::Relaxed));
        let level = if slow { Level::Light } else { Level::Full };
        Self { play: Play { seed: fresh_seed(), level }, fixed: false, counts, last_t: 0.0, last_now: None, late: 0 }
    }

    pub fn fixed(play: Play) -> Self {
        Self { play, fixed: true, counts: false, last_t: 0.0, last_now: None, late: 0 }
    }

    /// The play to draw t seconds in, `now` being the wall clock in seconds.
    pub fn at(&mut self, t: f64, now: f64) -> Play {
        if self.fixed {
            return self.play;
        }
        if t < self.last_t {
            // Played again from the start.
            self.play.seed = fresh_seed();
            self.last_now = None;
        }
        self.last_t = t;
        let since = self.last_now.replace(now).map_or(0.0, |last| now - last);
        if since > LATE_S && since < PAUSE_S {
            self.late += 1;
        } else {
            self.late = self.late.saturating_sub(1);
        }
        if self.late >= TOO_LATE && self.play.level == Level::Full {
            self.play.level = Level::Light;
            if self.counts {
                SLOW.store(true, Ordering::Relaxed);
            }
        }
        self.play
    }
}

/// Another number for every play, from the clock; never 0.
fn fresh_seed() -> u32 {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
    (nanos ^ PLAYS.fetch_add(0x9E37_79B9, Ordering::Relaxed)).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays 5 s with a frame every `step` seconds; the level at the end.
    fn played(turn: &mut Turn, step: f64) -> Level {
        let frames = (5.0 / step) as u32;
        (0..frames).map(|i| f64::from(i) * step).fold(Level::Full, |_, t| turn.at(t, 100.0 + t).level)
    }

    #[test]
    fn a_pc_that_keeps_up_is_drawn_everything() {
        // The 33 ms tick as it comes, and on a Windows whose timers keep to 15.6 ms steps, a step late too.
        for step in [0.033, 0.035, 0.047, 0.0625] {
            assert_eq!(played(&mut Turn::new(false, false), step), Level::Full, "{step}");
        }
    }

    #[test]
    fn a_slow_pc_gets_the_light_level_within_a_second_and_keeps_it() {
        for step in [0.072, 0.08, 0.1] {
            let mut turn = Turn::new(false, false);
            let first = (0..60).map(|i| f64::from(i) * step).find(|&t| turn.at(t, t).level == Level::Light);
            assert!(first.is_some_and(|t| t < 1.0), "{step}: {first:?}");
        }
        let mut turn = Turn::new(false, false);
        assert_eq!(played(&mut turn, 0.08), Level::Light);
        assert_eq!(played(&mut turn, 0.033), Level::Light, "no going back and forth");
    }

    #[test]
    fn a_few_late_frames_or_a_pause_change_nothing() {
        let mut turn = Turn::new(false, false);
        let mut now = 0.0;
        for i in 0..150 {
            now += match i % 10 {
                0..3 => 0.09,
                9 => 1.5,
                _ => 0.033,
            };
            assert_eq!(turn.at(f64::from(i) * 0.033, now).level, Level::Full, "{i}");
        }
    }

    #[test]
    fn without_a_graphics_chip_it_is_light_from_the_start() {
        assert_eq!(Turn::new(true, false).at(0.0, 0.0).level, Level::Light);
    }

    #[test]
    fn each_play_has_its_own_seed_and_keeps_it_to_the_end() {
        let mut turn = Turn::new(false, false);
        let first = turn.at(0.0, 0.0).seed;
        assert_eq!(turn.at(4.9, 4.9).seed, first);
        let second = turn.at(0.0, 9.0).seed;
        assert!(first != 0 && second != 0 && first != second);
        assert_eq!(Turn::fixed(STILL).at(1.0, 1.0), STILL);
    }
}
