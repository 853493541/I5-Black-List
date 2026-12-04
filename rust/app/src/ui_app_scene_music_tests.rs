//! 场景管理's 配乐 through the window, as the player clicks it, with no music to hear (tests stay silent): what the
//! store keeps, the files kept and gone, and the dialog's rows.

use super::*;
use crate::guests::GuestAction;
use std::rc::Rc;

fn opened() -> (MainUi, crate::ui_app::Shared) {
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    step(&ui, UiEvent::Guests(GuestAction::ManageScenes));
    assert_eq!(ui.about(), Some(About::Scenes));
    (ui, store)
}

fn step(ui: &MainUi, event: UiEvent) -> Vec<UiEvent> {
    ui.bus.send(event);
    ui.pump()
}

/// A loud tone `seconds` long, as a WAV the player could upload.
fn upload_file(dir: &Path, seconds: f64) -> PathBuf {
    let rate = sound::import::RATE;
    let samples: Vec<i16> = (0..(seconds * f64::from(rate)) as usize).map(|i| ((i as f64 * 0.05).sin() * 9000.0) as i16).collect();
    let path = dir.join(format!("心动音乐-{seconds}.wav"));
    sound::wav::write(&path, 1, rate, &samples).unwrap();
    path
}

fn rows(ui: &MainUi) -> Vec<String> {
    let current = ui.current.borrow();
    let dialog = current.as_ref().and_then(|o| o.dialog::<SceneManagerDialog>()).expect("场景管理");
    slint::Model::iter(&dialog.get_songs()).map(|song| song.name.to_string()).collect()
}

#[test]
fn songs_are_uploaded_chosen_deleted_and_the_hotkey_and_volume_saved() {
    let (ui, store) = opened();
    let files = tempfile::tempdir().unwrap();
    step(&ui, UiEvent::Scenes(S::Show("ice".into())));
    assert_eq!(ui.shown_scene(), "ice");
    assert!(step(&ui, UiEvent::Scenes(S::GiveHotkey("ice".into()))).is_empty());
    assert_eq!(store.borrow().settings.quick_scene, "ice", "the hotkey plays it from now on");
    step(&ui, UiEvent::Scenes(S::Volume("ice".into(), 40)));
    assert_eq!(store.borrow().scene_sound("ice").1, 40);

    // A short sound is kept whole at once: the 场景's song, the one it plays.
    ui.upload_from(0.0, "ice", &upload_file(files.path(), 3.0));
    let songs = store.borrow().scene_songs("ice");
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0].name, "心动音乐-3.wav");
    let kept = store.borrow().sound_dir().join(&songs[0].file);
    assert!(kept.is_file(), "its file is in custom_sounds");
    assert_eq!(store.borrow().scene_sound("ice").0, Some(kept.clone()), "chosen");
    assert_eq!(store.borrow().scene_sound("ice").1, 40, "its 音量 as it was");
    assert_eq!(rows(&ui).len(), 2, "默认 and the song: {:?}", rows(&ui));

    step(&ui, UiEvent::Scenes(S::ChooseSong(0)));
    assert_eq!(store.borrow().scene_sound("ice").0, None, "默认 again");
    step(&ui, UiEvent::Scenes(S::ChooseSong(1)));
    assert_eq!(store.borrow().scene_sound("ice").0, Some(kept.clone()));
    assert!(step(&ui, UiEvent::Scenes(S::Listen(1))).is_empty(), "▶ on a row is the dialog's, not the runner's");
    assert!(step(&ui, UiEvent::Scenes(S::Play)).is_empty());

    // ✕: the song and its file gone; a second ✕ at once (a double-click) deletes nothing more.
    ui.upload_from(0.0, "ice", &upload_file(files.path(), 2.0));
    assert_eq!(store.borrow().scene_songs("ice").len(), 2);
    step(&ui, UiEvent::Scenes(S::RemoveSong(1)));
    step(&ui, UiEvent::Scenes(S::RemoveSong(1)));
    assert_eq!(store.borrow().scene_songs("ice").len(), 1, "one ✕ of a double-click");
    assert!(!kept.exists(), "its file goes too");
    assert_eq!(rows(&ui).len(), 2);

    // A sound that cannot be read says why, in red, under the rows of the 场景 it was for.
    let broken = files.path().join("坏的.mp3");
    std::fs::write(&broken, b"not a sound").unwrap();
    ui.upload_from(0.0, "ice", &broken);
    assert!(!ui.sound.note.borrow().0.is_empty() && ui.sound.note.borrow().1);
    assert!(ui.manager_state().note_warn);
    step(&ui, UiEvent::Scenes(S::Show("stars".into())));
    assert!(ui.manager_state().note.is_empty(), "another 场景 shown: the note was about ice");

    step(&ui, UiEvent::Scenes(S::Close));
    assert_eq!(ui.about(), None);
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_long_sound_is_cut_in_the_trim_dialog_before_it_is_kept() {
    let (ui, store) = opened();
    let files = tempfile::tempdir().unwrap();
    let long = upload_file(files.path(), 12.0);
    ui.upload_from(0.0, "ice", &long);
    assert!(ui.sound.trim.borrow().is_some(), "选择片段 opens on a sound longer than 5 s");
    assert!(store.borrow().scene_songs("ice").is_empty(), "nothing kept yet");
    // × keeps nothing and leaves no folder behind.
    let folder = ui.sound.trim.borrow().as_ref().unwrap().trim.folder().to_path_buf();
    step(&ui, UiEvent::Scenes(S::Trim(T::Close)));
    assert!(ui.sound.trim.borrow().is_none() && !folder.exists());
    assert!(store.borrow().scene_songs("ice").is_empty());
    assert_eq!(ui.about(), Some(About::Scenes), "场景管理 stays");

    // 微调 on by a second, then 确定: those 5 s are the 场景's song.
    ui.upload_from(0.0, "ice", &long);
    step(&ui, UiEvent::Scenes(S::Trim(T::Nudge(10))));
    step(&ui, UiEvent::Scenes(S::Trim(T::Ok)));
    assert!(ui.sound.trim.borrow().is_none(), "确定 closes it");
    let songs = store.borrow().scene_songs("ice");
    assert_eq!(songs.len(), 1);
    assert_eq!((songs[0].start, songs[0].length), (Some(1.0), Some(5.0)));
    assert!(store.borrow().sound_dir().join(&songs[0].file).is_file());

    // 选择片段 open when 场景管理 closes goes with it.
    ui.upload_from(0.0, "ice", &long);
    step(&ui, UiEvent::Scenes(S::Close));
    assert!(ui.sound.trim.borrow().is_none());
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}
