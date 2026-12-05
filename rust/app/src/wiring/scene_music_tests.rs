//! 场景管理's ▶s and 选择片段 against a recorder in place of the speakers: what plays, from where, and when it stops.

use super::*;
use sound::music::SoundsOf;
use sound::Recorder;
use std::sync::{Arc, Mutex};

const RATE_HZ: u32 = 44100;

/// A tone `seconds` long, loud enough to keep.
fn tone(seconds: f64) -> Vec<i16> {
    (0..(seconds * f64::from(RATE_HZ)) as usize).map(|i| ((i as f64 * 0.05).sin() * 9000.0) as i16).collect()
}

struct Rig {
    music: ThemeMusic,
    heard: Arc<Mutex<Vec<Option<Clip>>>>,
    _dir: tempfile::TempDir,
    song: PathBuf,
}

/// The music with ice's own tune (4 s) in its assets and one song of the player's (2 s), every 场景 at `volume`.
fn rig(volume: i32) -> Rig {
    let dir = tempfile::tempdir().expect("temp");
    sound::wav::write(&dir.path().join("theme-ice.wav"), 1, RATE_HZ, &tone(4.0)).expect("tune");
    let song = dir.path().join("ice-1.wav");
    sound::wav::write(&song, 1, RATE_HZ, &tone(2.0)).expect("song");
    let recorder = Recorder::default();
    let heard = recorder.0.clone();
    let sounds: SoundsOf = Box::new(move |_key: &str| (None, volume));
    let music = ThemeMusic::new(Box::new(recorder), Box::new(|| 0.0), dir.path().to_path_buf(), Some(sounds));
    Rig { music, heard, _dir: dir, song }
}

impl Rig {
    /// The seconds of each sound asked for since the last look, None for a stop.
    fn took(&self) -> Vec<Option<f64>> {
        let mut heard = self.heard.lock().expect("heard");
        heard.drain(..).map(|clip| clip.map(|c| (c.seconds() * 10.0).round() / 10.0)).collect()
    }
}

#[test]
fn play_starts_the_scene_then_its_music_and_pauses_and_goes_on_with_both() {
    let mut rig = rig(100);
    let mut play = ScenePlay::default();
    assert_eq!(play.play(0.0, "ice", Some(&mut rig.music)), vec![Preview::Start]);
    assert!(play.starting() && !play.scene_playing(), "the music waits for the scene");
    assert!(rig.took().is_empty());
    play.scene_started(0.5, "ice", 3.0, Some(&mut rig.music));
    assert!(play.scene_playing());
    assert_eq!(rig.took(), vec![Some(4.0)], "ice's own tune, whole");
    assert_eq!(play.toggle(1.5, "ice", Some(&mut rig.music)), vec![Preview::Hold]);
    assert!(!play.scene_playing() && play.busy());
    assert_eq!(rig.took(), vec![None], "暂停 stops the music");
    assert_eq!(play.play(9.0, "ice", Some(&mut rig.music)), vec![Preview::Go], "▶ again goes on");
    assert_eq!(rig.took(), vec![Some(3.0)], "from the second it was paused at");
    // The longer of scene (3 s) and music (4 s): 4 s after it began, counting the pause out.
    assert!(play.tick(11.9, Some(&mut rig.music)).is_empty() && play.scene_playing());
    assert!(play.tick(12.1, Some(&mut rig.music)).is_empty());
    assert!(!play.busy(), "ended by itself");
    assert!(rig.took().is_empty(), "an end by itself stops nothing");
}

#[test]
fn a_row_plays_whole_pauses_goes_on_and_gives_way_to_another() {
    let mut rig = rig(50);
    let mut play = ScenePlay::default();
    let song = rig.song.clone();
    play.listen(0.0, "ice", 0, None, Some(&mut rig.music));
    assert_eq!(play.row(), Some((0, false)));
    assert_eq!(rig.took(), vec![Some(4.0)], "默认: the scene's own tune");
    play.listen(1.0, "ice", 0, None, Some(&mut rig.music));
    assert_eq!(play.row(), Some((0, true)), "the same ▶ pauses");
    assert_eq!(rig.took(), vec![None]);
    play.listen(2.0, "ice", 1, Some(song.clone()), Some(&mut rig.music));
    assert_eq!(play.row(), Some((1, false)), "another row's ▶ takes over");
    assert_eq!(rig.took(), vec![Some(2.0)], "the player's song, whole");
    assert!(play.tick(3.9, Some(&mut rig.music)).is_empty() && play.row().is_some());
    play.tick(4.1, Some(&mut rig.music));
    assert_eq!(play.row(), None, "done after its 2 s");
    play.listen(5.0, "ice", 1, Some(song), Some(&mut rig.music));
    assert!(play.settle(true, Some(&mut rig.music)).is_empty());
    assert_eq!(rig.took(), vec![Some(2.0), None], "another 场景 shown, or the dialog closed, stops it");
}

#[test]
fn nothing_plays_muted_at_zero_or_without_music() {
    let mut rig = rig(0);
    let mut play = ScenePlay::default();
    play.listen(0.0, "ice", 0, None, Some(&mut rig.music));
    assert_eq!(play.row(), None, "音量 0%: nothing to pause");
    let mut rig = rig_muted();
    play.listen(0.0, "ice", 0, None, Some(&mut rig.music));
    assert_eq!(play.row(), None, "静音");
    play.listen(0.0, "ice", 0, None, None);
    assert_eq!(play.row(), None, "no music");
    // ▶ 播放 still plays the scene, quietly, for its own length.
    play.play(0.0, "ice", None);
    play.scene_started(0.0, "ice", 3.0, None);
    assert!(play.scene_playing());
    play.tick(3.0, None);
    assert!(!play.busy());
}

fn rig_muted() -> Rig {
    let mut rig = rig(100);
    rig.music.muted = true;
    rig
}

#[test]
fn with_music_lends_the_port_or_none() {
    assert!(with_music(None, |music| music.is_none()));
    let mut rig = rig(100);
    let shared = Rc::new(std::cell::RefCell::new(std::mem::replace(
        &mut rig.music,
        ThemeMusic::new(Box::new(sound::NullSink), Box::new(|| 0.0), PathBuf::new(), None),
    )));
    let lent = shared.clone();
    let port: MusicPort = Rc::new(move |f| f(&mut lent.borrow_mut()));
    assert!(with_music(Some(&port), |music| music.is_some()));
    let none: MusicPort = Rc::new(|_f| {});
    assert!(with_music(Some(&none), |music| music.is_none()), "a port with no music to lend");
}

fn trimming(seconds: f64) -> Trimming {
    let decoded = Decoded { samples: tone(seconds), seconds, name: "心动音乐.mp3".into(), cut: false };
    Trimming::new("ice", "心动音乐.mp3", decoded, trial_folder(), false)
}

#[test]
fn trim_plays_from_the_playhead_cuts_what_was_heard_and_tries_the_part() {
    let mut rig = rig(100);
    let mut trim = trimming(12.0);
    assert_eq!(trim.strip.selection(), (0.0, 5.0));
    trim.start_song(0.0, Some(&mut rig.music));
    assert!(trim.running);
    assert_eq!(rig.took(), vec![None, Some(12.0)], "the whole sound from its start");
    assert!((trim.head(8.0) - 8.0).abs() < 1e-9);
    trim.cut(8.0, Some(&mut rig.music));
    assert_eq!(trim.strip.selection(), (3.0, 5.0), "the 5 s just heard");
    trim.toggle_preview(8.0, Some(&mut rig.music));
    assert!(trim.playing && !trim.running, "试听 pauses the sound");
    let took = rig.took();
    assert_eq!(took.last(), Some(&Some(5.0)), "the part, as it will be kept: {took:?}");
    assert!(trim.folder().join("trial.wav").is_file());
    assert_eq!(trim.trial(9.0), Some(4.0));
    trim.advance(13.1);
    assert!(!trim.playing, "done after its 5 s");
    // A press on the playhead's ground moves it; the sound goes on from where it is let go.
    trim.start_song(20.0, Some(&mut rig.music));
    let x = trim.strip.x_of(10.0);
    trim.press(21.0, x, Some(&mut rig.music));
    assert!(!trim.running, "held");
    trim.release(21.5, x, Some(&mut rig.music));
    assert!(trim.running && (trim.head(21.5) - 10.0).abs() < 0.01);
    assert_eq!(trim.accept(22.0, Some(&mut rig.music)), Some((3.0, 5.0)));
    assert!(!trim.running && !trim.playing, "确定 leaves nothing playing");
    let folder = trim.folder().to_path_buf();
    drop(trim);
    assert!(!folder.exists(), "its folder goes with it");
}

#[test]
fn trim_says_why_a_silent_part_cannot_be_kept_and_stays_quiet_when_muted() {
    let rig = rig(100);
    let mut samples = tone(12.0);
    samples[..5 * RATE_HZ as usize].fill(0);
    let decoded = Decoded { samples, seconds: 12.0, name: "a.mp3".into(), cut: false };
    let mut trim = Trimming::new("ice", "a.mp3", decoded, trial_folder(), true);
    trim.start_song(0.0, None);
    assert!(!trim.running, "静音: 播放 cannot be pressed");
    assert_eq!(trim.accept(0.0, None), None);
    assert!(!trim.why.is_empty(), "the silent start is refused with a reason");
    trim.nudge(5.0, None);
    assert!(trim.why.is_empty(), "moved, the reason goes");
    assert_eq!(trim.accept(0.0, None), Some((5.0, 5.0)));
    drop(rig);
}

#[test]
fn music_that_became_another_s_is_left_on_and_every_play_button_is_play_again() {
    let mut rig = rig(100);
    let mut play = ScenePlay::default();
    play.listen(0.0, "ice", 0, None, Some(&mut rig.music));
    assert_eq!(play.row(), Some((0, false)));
    rig.took();
    // The 场景 hotkey (or a lobby) plays its music: the row's ▶ is ▶ again, and closing 场景管理 leaves that music on.
    rig.music.preview("ice", 0.0);
    rig.took();
    assert!(play.tick(0.5, Some(&mut rig.music)).is_empty());
    assert_eq!(play.row(), None);
    play.settle(true, Some(&mut rig.music));
    assert!(rig.took().is_empty(), "not stopped: it is the hotkey's");
    // A row's ⏸ stops only the music it started.
    play.listen(1.0, "ice", 0, None, Some(&mut rig.music));
    rig.music.preview("ice", 0.0);
    rig.took();
    play.toggle(1.5, "ice", Some(&mut rig.music));
    assert!(rig.took().is_empty());
}
