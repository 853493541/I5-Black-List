//! 场景管理's 配乐 through the window, as the player clicks it, with no music to hear (tests stay silent): what the
//! store keeps, the files kept and gone, and the dialog's rows.

use super::*;
use crate::guests::GuestAction;
use std::path::Path;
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

/// 上传 with the file read by now.
fn upload(ui: &MainUi, key: &str, source: &Path) {
    let name = source.file_name().unwrap().to_string_lossy();
    ui.uploaded(0.0, key, &name, sound::decode(source));
}

/// The window's turns until the file being read is in, a few seconds at most.
fn wait_read(ui: &MainUi) {
    for _ in 0..500 {
        ui.scenes_tick();
        if ui.sound.reading.borrow().is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("still reading");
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
    upload(&ui, "ice", &upload_file(files.path(), 3.0));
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
    upload(&ui, "ice", &upload_file(files.path(), 2.0));
    assert_eq!(store.borrow().scene_songs("ice").len(), 2);
    step(&ui, UiEvent::Scenes(S::RemoveSong(1)));
    step(&ui, UiEvent::Scenes(S::RemoveSong(1)));
    assert_eq!(store.borrow().scene_songs("ice").len(), 1, "one ✕ of a double-click");
    assert!(!kept.exists(), "its file goes too");
    assert_eq!(rows(&ui).len(), 2);

    // A sound that cannot be read says why, in red, under the rows of the 场景 it was for.
    let broken = files.path().join("坏的.mp3");
    std::fs::write(&broken, b"not a sound").unwrap();
    upload(&ui, "ice", &broken);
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
    upload(&ui, "ice", &long);
    assert!(ui.sound.trim.borrow().is_some(), "选择片段 opens on a sound longer than 5 s");
    assert!(store.borrow().scene_songs("ice").is_empty(), "nothing kept yet");
    // Alt+F4, as ×, keeps nothing and leaves no folder behind.
    let folder = ui.sound.trim.borrow().as_ref().unwrap().trim.folder().to_path_buf();
    let window = ui.sound.trim.borrow().as_ref().unwrap().ui.clone_strong();
    window.window().dispatch_event(slint::platform::WindowEvent::CloseRequested);
    ui.pump();
    assert!(!window.window().is_visible() && crate::ui_dialogs::main_held(), "场景管理 is still over the main window");
    assert!(ui.sound.trim.borrow().is_none() && !folder.exists());
    assert!(store.borrow().scene_songs("ice").is_empty());
    assert_eq!(ui.about(), Some(About::Scenes), "场景管理 stays");

    // 微调 on by a second, then 确定: those 5 s are the 场景's song.
    upload(&ui, "ice", &long);
    step(&ui, UiEvent::Scenes(S::Trim(T::Nudge(10))));
    step(&ui, UiEvent::Scenes(S::Trim(T::Ok)));
    assert!(ui.sound.trim.borrow().is_none(), "确定 closes it");
    let songs = store.borrow().scene_songs("ice");
    assert_eq!(songs.len(), 1);
    assert_eq!((songs[0].start, songs[0].length), (Some(1.0), Some(5.0)));
    assert!(store.borrow().sound_dir().join(&songs[0].file).is_file());

    // 选择片段 open when 场景管理 closes goes with it.
    upload(&ui, "ice", &long);
    step(&ui, UiEvent::Scenes(S::Close));
    assert!(ui.sound.trim.borrow().is_none());
    let root = store.borrow().root.clone();
    let _ = std::fs::remove_dir_all(root);
}

fn key(ui: &MainUi, text: &str, ctrl: bool, alt: bool) {
    step(ui, UiEvent::Scenes(S::HotkeyKey { text: text.into(), ctrl, alt, shift: false, win: false }));
}

fn scene_box(ui: &MainUi) -> (String, String, bool) {
    let current = ui.current.borrow();
    let dialog = current.as_ref().and_then(|o| o.dialog::<SceneManagerDialog>()).expect("场景管理");
    (dialog.get_hotkey().to_string(), dialog.get_note().to_string(), dialog.get_hotkey_waiting())
}

/// The 场景 hotkey's box takes a key as it is pressed: a wrong one is said under it
/// and it keeps waiting, 检查's key is refused, a good one is saved, and Backspace leaves it 未设置.
#[test]
fn the_scene_hotkey_box_takes_a_key_and_backspace_clears_it() {
    let (ui, store) = opened();
    assert_eq!(scene_box(&ui).0, store.borrow().settings.effect_hotkey);
    step(&ui, UiEvent::Scenes(S::BeginHotkey));
    assert!(scene_box(&ui).2, "请按下快捷键");
    assert!(ui.hotkey_waiting(), "both hotkeys let go while it waits");
    key(&ui, "q", false, false);
    assert_eq!(scene_box(&ui).1, "加上 Ctrl 或 Alt，比如 Alt+1");
    assert!(scene_box(&ui).2, "still waiting");
    let check = store.borrow().settings.hotkey.clone();
    let (modifier, letter) = check.split_once('+').expect("检查 has a two-key hotkey");
    key(&ui, &letter.to_lowercase(), modifier == "Ctrl", modifier == "Alt");
    assert_eq!(scene_box(&ui).1, "这个键已经给检查用了，换一个");
    key(&ui, "7", true, false);
    assert_eq!(store.borrow().settings.effect_hotkey, "Ctrl+7");
    assert_eq!(scene_box(&ui), ("Ctrl+7".into(), String::new(), false));
    assert!(!ui.hotkey_waiting());
    step(&ui, UiEvent::Scenes(S::BeginHotkey));
    key(&ui, "\u{8}", false, false);
    assert_eq!(store.borrow().settings.effect_hotkey, "", "未设置");
    assert!(!scene_box(&ui).2);
    step(&ui, UiEvent::Scenes(S::BeginHotkey));
    key(&ui, "\u{1b}", false, false);
    assert!(!scene_box(&ui).2, "Escape ends the wait");
    assert_eq!(store.borrow().settings.effect_hotkey, "");
}

/// A key an earlier version took that is no hotkey now is said under its box from the start:
/// 检查's until its box waits for a key, 场景's in 场景管理.
#[test]
fn a_dropped_hotkey_is_said_under_its_box() {
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    {
        let settings = &mut store.borrow_mut().settings;
        settings.dropped_hotkey = "Shift+Q".into();
        settings.hotkey = "Alt+1".into();
        settings.dropped_effect_hotkey = "Ctrl+S".into();
        settings.effect_hotkey = "Alt+F12".into();
    }
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    assert_eq!(ui.window.get_hotkey_note(), "快捷键 Shift+Q 已不能用，换成了 Alt+1");
    step(&ui, UiEvent::Guests(GuestAction::ManageScenes));
    assert_eq!(scene_box(&ui).1, "场景快捷键 Ctrl+S 已不能用，换成了 Alt+F12");
    step(&ui, UiEvent::Shell(crate::shell::ShellAction::BeginHotkey));
    assert_eq!(ui.window.get_hotkey_note(), "", "the box waits: the old news goes");
}

/// 检查 on the 场景 hotkey's key, 场景 with none: 场景管理 says why, until 检查 moves.
#[test]
fn a_scene_hotkey_left_unset_by_the_check_key_says_why() {
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    {
        let settings = &mut store.borrow_mut().settings;
        settings.hotkey = "Alt+F12".into();
        settings.effect_hotkey = String::new();
    }
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    step(&ui, UiEvent::Guests(GuestAction::ManageScenes));
    assert_eq!(scene_box(&ui).1, "Alt+F12 已经给检查用了，场景快捷键要另设一个");
    assert_eq!(scene_box(&ui).0, "", "shown as 未设置");
}

/// Out of sight the preview rests: another program in front or the
/// window minimised holds it still; back in sight it plays again. One held by ⏸ stays held.
#[test]
fn the_preview_rests_while_out_of_sight() {
    let (ui, _store) = opened();
    step(&ui, UiEvent::Scenes(S::Show("ice".into())));
    let began = Instant::now();
    while !ui.preview.borrow_mut().ready() && began.elapsed().as_secs() < 20 {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(ui.preview.borrow().key().is_some(), "the scene plays in the preview");
    let sight = Rc::new(Cell::new(Sight::Seen));
    let s = sight.clone();
    *ui.sound.sight.borrow_mut() = Box::new(move |_| s.get());
    ui.pump();
    assert!(!ui.preview.borrow().held());
    sight.set(Sight::Behind);
    ui.pump();
    assert!(ui.preview.borrow().held(), "the game in front: it rests");
    sight.set(Sight::Seen);
    ui.pump();
    assert!(!ui.preview.borrow().held(), "back: it plays again");
    sight.set(Sight::Minimised);
    ui.pump();
    assert!(ui.preview.borrow().held(), "minimised: it rests");
    sight.set(Sight::Seen);
    ui.pump();
    assert!(!ui.preview.borrow().held());
    ui.preview.borrow_mut().hold();
    sight.set(Sight::Behind);
    ui.pump();
    sight.set(Sight::Seen);
    ui.pump();
    assert!(ui.preview.borrow().held(), "held by ⏸: it stays held");
}

#[test]
fn the_manager_opens_on_the_scene_shown_last_and_says_it_reads_an_upload() {
    let (ui, store) = opened();
    assert_eq!(ui.shown_scene(), crate::guestedit::shown(&store.borrow().settings.quick_scene), "first: the hotkey's");
    step(&ui, UiEvent::Scenes(S::Show("ice".into())));
    step(&ui, UiEvent::Scenes(S::Close));
    step(&ui, UiEvent::Guests(GuestAction::ManageScenes));
    assert_eq!(ui.shown_scene(), "ice", "reopened on the one shown last");
    // A wrong key said under the hotkey's box is old news once 场景管理 opens again.
    step(&ui, UiEvent::Scenes(S::BeginHotkey));
    key(&ui, "q", false, false);
    assert_eq!(scene_box(&ui).1, "加上 Ctrl 或 Alt，比如 Alt+1");
    step(&ui, UiEvent::Scenes(S::Close));
    step(&ui, UiEvent::Guests(GuestAction::ManageScenes));
    assert_eq!(scene_box(&ui).1, "", "the note of a key pressed before stays");
    assert!(!scene_box(&ui).2, "the box no longer waits");
    // After 清空数据 it opens on the hotkey's 场景 again.
    step(&ui, UiEvent::Scenes(S::Close));
    step(&ui, crate::ui_events::Yes::Reset.event().unwrap());
    step(&ui, UiEvent::Guests(GuestAction::ManageScenes));
    assert_eq!(ui.shown_scene(), crate::guestedit::shown(&store.borrow().settings.quick_scene), "after 清空数据");
    step(&ui, UiEvent::Scenes(S::Show("ice".into())));

    let files = tempfile::tempdir().unwrap();
    ui.read_soon("ice", upload_file(files.path(), 3.0));
    ui.refill_scenes();
    let note = |ui: &MainUi| {
        let current = ui.current.borrow();
        current.as_ref().and_then(|o| o.dialog::<SceneManagerDialog>()).map(|d| d.get_sound_note().to_string()).unwrap()
    };
    assert_eq!(note(&ui), "正在读取…", "said before the file is read");
    assert!(store.borrow().scene_songs("ice").is_empty());
    wait_read(&ui);
    assert_eq!(store.borrow().scene_songs("ice").len(), 1, "in once it is read");
    assert_eq!(note(&ui), "");
}

/// A long video takes seconds to read: the window goes on meanwhile, whatever the player does.
#[test]
fn the_window_goes_on_while_a_file_is_read() {
    let (ui, store) = opened();
    let files = tempfile::tempdir().unwrap();
    step(&ui, UiEvent::Scenes(S::Show("ice".into())));
    // A file whose sound comes when the test says so.
    let slow = |name: &str| {
        let (done, sound) = channel();
        *ui.sound.reading.borrow_mut() = Some(Reading { key: "ice".into(), file_name: name.into(), sound });
        done
    };
    let decoded = || sound::decode(&upload_file(files.path(), 3.0));
    let done = slow("甲.wav");
    ui.tell("ice", "正在读取…", false);
    ui.scenes_tick();
    ui.refill_scenes();
    assert_eq!(scene_note(&ui), "正在读取…", "still said, a turn later");
    // Another 场景 looked at meanwhile: the song is still for the one it was uploaded to.
    step(&ui, UiEvent::Scenes(S::Show("stars".into())));
    assert_eq!(scene_note(&ui), "");
    done.send(decoded()).unwrap();
    ui.scenes_tick();
    assert_eq!((store.borrow().scene_songs("ice").len(), store.borrow().scene_songs("stars").len()), (1, 0));

    // Another file picked meanwhile: only that one comes in.
    let first = slow("乙.wav");
    let second = slow("丙.wav");
    assert!(first.send(decoded()).is_err(), "nobody waits for the first any more");
    second.send(decoded()).unwrap();
    ui.scenes_tick();
    assert_eq!(store.borrow().scene_songs("ice").iter().map(|song| song.name.clone()).collect::<Vec<_>>(), ["甲.wav", "丙.wav"]);

    // A reader that died says so, for the 场景 it was for.
    drop(slow("丁.wav"));
    ui.scenes_tick();
    assert_eq!(*ui.sound.note.borrow(), ("这个文件放不了".to_string(), true, "ice".to_string()));

    // 场景管理 closed meanwhile: nothing comes in, now or as it opens again.
    let done = slow("戊.wav");
    step(&ui, UiEvent::Scenes(S::Close));
    assert!(done.send(decoded()).is_err());
    step(&ui, UiEvent::Guests(GuestAction::ManageScenes));
    ui.scenes_tick();
    assert_eq!(store.borrow().scene_songs("ice").len(), 2);
}

/// A video half downloaded makes the decoder panic: said in red under the 配乐, and not as 出了点问题 in the pill too.
#[test]
fn a_damaged_video_is_refused_and_the_next_file_comes_in() {
    use app::wiring::uncaught;
    let (ui, store) = opened();
    let files = tempfile::tempdir().unwrap();
    step(&ui, UiEvent::Scenes(S::Show("ice".into())));
    // As the app's own panic hook (main.rs log_panics), for the thread that reads alone: other tests run beside this.
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if std::thread::current().name() == Some("upload") {
            uncaught::note();
        }
        before(info);
    }));
    let cut = files.path().join("视频.webm");
    std::fs::write(&cut, &include_bytes!("../../sound/tests/fixtures/tone.webm")[..3775]).unwrap();
    uncaught::take();
    ui.read_soon("ice", cut);
    wait_read(&ui);
    assert!(!uncaught::take(), "answered here, not 出了点问题 in the pill");
    assert_eq!(*ui.sound.note.borrow(), ("这个视频里没有能放的声音".to_string(), true, "ice".to_string()));
    assert_eq!(scene_note(&ui), "这个视频里没有能放的声音");
    assert!(store.borrow().scene_songs("ice").is_empty());

    ui.read_soon("ice", upload_file(files.path(), 3.0));
    wait_read(&ui);
    assert_eq!((store.borrow().scene_songs("ice").len(), scene_note(&ui)), (1, String::new()));
}

fn scene_note(ui: &MainUi) -> String {
    let current = ui.current.borrow();
    current.as_ref().and_then(|o| o.dialog::<SceneManagerDialog>()).map(|d| d.get_sound_note().to_string()).unwrap()
}

/// A key another program holds is said under its own box: 检查's in the
/// panel, 场景's in 场景管理, each in v1.0.1's words.
#[test]
fn a_taken_key_is_said_under_its_own_box() {
    crate::shots::init();
    let store = Rc::new(RefCell::new(crate::list::render::seeded("normal")));
    let ui = MainUi::new(store.clone(), "1.2.0").unwrap();
    step(&ui, UiEvent::Guests(GuestAction::ManageScenes));
    let held = "这个键被别的程序占了，换一个";
    ui.set_hotkey_note("", held);
    assert_eq!(scene_box(&ui).1, held, "said in 场景管理 as it stands open");
    assert_eq!(ui.window.get_hotkey_note(), "", "not under 检查's box");
    ui.set_hotkey_note(held, "");
    assert_eq!(scene_box(&ui).1, "");
    assert_eq!(ui.window.get_hotkey_note(), held);
}
