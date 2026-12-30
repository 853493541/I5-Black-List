//! Every dialog drawn without a display, with made-up data at its tallest: each must draw, and each card must fit
//! 672 px of usable height (1080p at 150 %) with its buttons in view.
//! With DIALOG_SHOTS=<dir> the pictures are saved there at scale 1.5 (rust/app/shots/dialogs).

use std::path::Path;

use data::import::{ImportRow, Status, TagSuggestion};
use slint::platform::{WindowAdapter, WindowEvent};
use slint::{ComponentHandle, ModelRc, PhysicalSize, Rgb8Pixel, VecModel};

use super::models::{self, NAME_TAG_ROOM};
use super::trim::{self, Strip};
use crate::*;

/// The room Windows leaves on 1080p at 150 %, and the card's shadow above and below it (Modal's margins).
const SHORT: f32 = 672.0;
const SHADOW: f32 = 44.0;
const SCALE: f32 = 1.5;

/// Draw the dialog's window at 900 x 560 logical (taller if its card needs it), save it when asked, and return
/// its card's height with the shadow.
fn draw(ui: &impl ComponentHandle, card: f32, name: &str) -> f32 {
    let (buffer, size) = paint(ui, card, name);
    if let Ok(dir) = std::env::var("DIALOG_SHOTS") {
        save(&Path::new(&dir).join(format!("{name}.png")), &buffer, size).expect("saved");
    }
    card + SHADOW
}

/// The dialog's window as pixels.
fn paint(ui: &impl ComponentHandle, card: f32, name: &str) -> (Vec<Rgb8Pixel>, PhysicalSize) {
    let window = crate::shots::newest();
    window.dispatch_event(WindowEvent::ScaleFactorChanged {
        scale_factor: SCALE,
    });
    let tall = 560.0f32.max(card + SHADOW);
    let size = PhysicalSize::new((900.0 * SCALE) as u32, (tall * SCALE).round() as u32);
    window.set_size(size);
    ui.show().expect("shown");
    let mut buffer = vec![Rgb8Pixel::new(0, 0, 0); (size.width * size.height) as usize];
    window.request_redraw();
    let drawn = window.draw_if_needed(|renderer| {
        renderer.render(&mut buffer, size.width as usize);
    });
    assert!(drawn, "{name} drew nothing");
    assert!(
        buffer.iter().any(|pixel| *pixel != buffer[0]),
        "{name} is blank"
    );
    ui.hide().expect("hidden");
    (buffer, size)
}

fn save(
    path: &Path,
    buffer: &[Rgb8Pixel],
    size: PhysicalSize,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(path.parent().expect("a folder"))?;
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, size.width, size.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let bytes: Vec<u8> = buffer
        .iter()
        .flat_map(|pixel| [pixel.r, pixel.g, pixel.b])
        .collect();
    encoder.write_header()?.write_image_data(&bytes)?;
    Ok(())
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn row(name: &str, tags: &[&str], reason: &str, status: Status) -> ImportRow {
    let checked = !matches!(status, Status::Same | Status::Odd | Status::Elsewhere);
    ImportRow {
        name: name.into(),
        tags: strings(tags),
        reason: reason.into(),
        status,
        target: -1,
        checked,
    }
}

fn add_name(edit: bool, tall: bool) -> f32 {
    let ui = AddNameDialog::new().expect("built");
    let mut catalog = strings(&["炸房", "贴脸", "挂机", "场外", "不尊重底牌", "送人头"]);
    if tall {
        catalog.extend(strings(&[
            "开局就退",
            "骂人",
            "演员",
            "秒倒",
            "不救人",
            "乱标点",
            "卡模型",
            "挂机很久",
        ]));
        ui.set_name_error("已经在黑名单里了".into());
    }
    let tags = if edit {
        strings(&["挂机", "场外"])
    } else {
        Vec::new()
    };
    ui.set_tag_lines(models::tag_lines(
        &models::name_chips(&catalog, &tags),
        NAME_TAG_ROOM,
    ));
    if edit {
        ui.set_heading("编辑".into());
        ui.set_allow_delete(true);
        ui.set_name("路过的捣蛋鬼".into());
        ui.set_detail("场外报点，还在频道里骂人".into());
    }
    let name = match (edit, tall) {
        (_, true) => "add-tall",
        (true, _) => "edit",
        _ => "add",
    };
    draw(&ui, ui.get_card_height(), name)
}

fn batch(text: &str, rows: &[ImportRow], name: &str, dark: bool) -> f32 {
    let ui = BatchAddDialog::new().expect("built");
    ui.global::<Modal>().set_dark(dark);
    ui.set_text(text.into());
    models::fill_batch(&ui, rows);
    if rows.is_empty() && !text.is_empty() {
        ui.set_error("没有读到名字".into());
    }
    let name = if dark { format!("{name}-dark") } else { name.to_string() };
    // Shown once first: the parts under `if` count in the card's height only once they are made.
    ui.show().expect("shown");
    let card = ui.get_card_height();
    ui.hide().expect("hidden");
    draw(&ui, card, &name)
}

/// 批量导入 in every look, light and dark: empty, a list pasted, a long one, and one with no names in it.
fn batches() -> Vec<(&'static str, f32)> {
    let some = [
        row("示例坏人", &["开挂"], "第三局开挂", Status::New),
        row("路过的猫", &["骂人", "挂机"], "公屏骂人", Status::New),
        row("摸鱼大师", &["挂机"], "整局挂机", Status::Merge),
        row("一只团子", &[], "送人头", Status::New),
        row("柠檬汽水", &[], "", Status::New),
        row("夏天的风", &["开挂"], "开挂", Status::Same),
        row("20261016", &[], "", Status::Odd),
        row("心动小鹿", &[], "", Status::Elsewhere),
    ];
    let pasted = "示例坏人（第三局开挂）\n路过的猫（公屏骂人，挂机）\n摸鱼大师（整局挂机）\n一只团子（送人头）\n柠檬汽水\n\
        夏天的风（开挂）\n20261016\n心动小鹿";
    let kinds = [Status::New, Status::Merge, Status::Same, Status::Odd, Status::Elsewhere];
    let many: Vec<ImportRow> = (0..3000)
        .map(|n| row(&format!("名字很长的示例坏人{n}"), &["不尊重底牌", "挂机", "场外"], "很长很长很长的一段原因", kinds[n % 5]))
        .collect();
    let long: String = many.iter().map(|row| format!("{}（{}）\n", row.name, row.reason)).collect();
    [false, true]
        .into_iter()
        .flat_map(|dark| {
            [
                ("batch-empty", batch("", &[], "batch-empty", dark)),
                ("batch", batch(pasted, &some, "batch", dark)),
                ("batch-tall", batch(&long, &many, "batch-tall", dark)),
                ("batch-error", batch("？？？", &[], "batch-error", dark)),
            ]
        })
        .collect()
}

fn suggest(people: usize) -> f32 {
    let ui = TagSuggestDialog::new().expect("built");
    let suggestions = vec![
        TagSuggestion {
            tag: "开局就退".into(),
            existing: false,
            rows: vec![0, 1],
        },
        TagSuggestion {
            tag: "炸房".into(),
            existing: true,
            rows: vec![0],
        },
    ];
    let names = [
        "示例坏人",
        "路过的捣蛋鬼",
        "心动小鹿",
        "心动星星",
        "一起开黑的朋友",
        "柠檬汽水",
        "夏天的风",
        "一只团子",
    ];
    let records: Vec<data::import::Record> = names[..people]
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let reason = if index == 1 {
                "开局就退，场外"
            } else {
                "开局就退"
            };
            (
                name.to_string(),
                if index == 0 {
                    strings(&["炸房"])
                } else {
                    Vec::new()
                },
                reason.into(),
                -1,
            )
        })
        .collect();
    let on = strings(&["开局就退", "炸房"]);
    ui.set_new_tags(models::suggestion_lines(&suggestions, &on, false));
    ui.set_old_tags(models::suggestion_lines(&suggestions, &on, true));
    ui.set_people(models::people_rows(&records, &suggestions, &on));
    draw(
        &ui,
        ui.get_card_height(),
        if people > 6 {
            "suggest-tall"
        } else {
            "suggest"
        },
    )
}

/// 游戏词 with none, a few, or the most words at the longest (the pills scroll in their room).
fn game_words(count: usize, name: &str) -> f32 {
    let ui = GameWordsDialog::new().expect("built");
    let words: Vec<String> = (0..count).map(|n| format!("很长的游戏词{n:02}")).collect();
    let chips: Vec<(String, bool)> = words.iter().map(|w| (w.clone(), true)).collect();
    ui.set_word_lines(models::tag_lines(&chips, crate::ui_dialogs::GAME_WORD_ROOM));
    ui.set_count(count as i32);
    if count >= data::import::MAX_WORDS {
        ui.set_error("最多加 60 个".into());
        ui.set_text("刷分狗".into());
    }
    // Shown once first: the parts under `if` count in the card's height only once they are made.
    ui.show().expect("shown");
    let card = ui.get_card_height();
    ui.hide().expect("hidden");
    draw(&ui, card, name)
}

fn flow(tall: bool) -> f32 {
    let ui = FlowReportDialog::new().expect("built");
    let step = |key: &str, words: &str, seconds: f64| (key.to_string(), words.to_string(), seconds);
    let hotkey = [
        step("capture", "截屏", 0.07),
        step("find", "找名单", 0.04),
        step("read", "读名字", 0.06),
    ];
    let auto = [
        step("glance", "发现大厅", 0.12),
        step("capture", "截屏", 0.08),
        step("find", "找名单", 0.05),
        step("read", "读名字", 0.07),
    ];
    let bars = vec![
        models::flow_bar("手动检查（快捷键）", &hotkey, 0.32),
        models::flow_bar("自动检查", &auto, 0.32),
    ];
    ui.set_headline("检查一次约 0.2 秒，正常".into());
    ui.set_bars(ModelRc::new(VecModel::from(bars)));
    if !tall {
        return draw(&ui, ui.get_card_height(), "flow");
    }
    ui.set_facts("识别用 显卡 · 屏幕 3840×2160 · CPU 21%（本工具 4%） · 示例名字读对 11/12".into());
    ui.set_causes("· 屏幕很大，截屏和找名单要多花时间\n· 别的程序占用了不少 CPU".into());
    draw(&ui, ui.get_card_height(), "flow-tall")
}

fn sound_trim() -> f32 {
    let ui = SoundTrimDialog::new().expect("built");
    let samples: Vec<i16> = (0..20 * 44100)
        .map(|i| {
            let t = i as f64 / 44100.0;
            ((t * 2.0 * std::f64::consts::PI * 3.0).sin()
                * (t * 2.0 * std::f64::consts::PI * 440.0).sin()
                * 12000.0) as i16
        })
        .collect();
    let strip = Strip::new(20.0, trim::LIMIT_S);
    let found = trim::scaled(&trim::peaks(
        &samples,
        (trim::W - 2.0 * trim::INSET) as usize,
    ));
    ui.set_file_name("心动音乐.mp3".into());
    ui.set_peaks(ModelRc::new(VecModel::from(found)));
    ui.set_duration(strip.duration as f32);
    ui.set_start(strip.start as f32);
    ui.set_length(strip.length as f32);
    ui.set_playhead(0.2);
    ui.set_running(true);
    ui.set_where(format!("{} / {}", trim::clock(0.2), trim::clock(strip.duration)).into());
    draw(&ui, ui.get_card_height(), "trim")
}

#[test]
fn every_dialog_draws_and_fits_a_short_screen_with_its_buttons() {
    crate::shots::init();
    let mut heights: Vec<(&str, f32)> = vec![
        ("add", add_name(false, false)),
        ("edit", add_name(true, false)),
        ("add-tall", add_name(false, true)),
    ];
    heights.extend(batches());
    heights.push(("suggest", suggest(2)));
    heights.push(("suggest-tall", suggest(8)));
    let confirm = ConfirmDialog::new().expect("built");
    confirm.set_heading("清空黑名单".into());
    confirm.set_body("黑名单里的 3 人都会删掉。可以在 设置 › 恢复备份 里找回。".into());
    confirm.set_confirm("清空".into());
    heights.push((
        "confirm",
        draw(&confirm, confirm.get_card_height(), "confirm"),
    ));
    let disclaimer = DisclaimerDialog::new().expect("built");
    heights.push((
        "disclaimer",
        draw(&disclaimer, disclaimer.get_card_height(), "disclaimer"),
    ));
    let guide = GuideDialog::new().expect("built");
    guide.set_how("在「推演成功」大厅按 Alt+1 检查".into());
    heights.push(("guide", draw(&guide, guide.get_card_height(), "guide")));
    for which in ["display", "stream"] {
        let pictures = PictureGuideDialog::new().expect("built");
        pictures.set_which(which.into());
        heights.push((which, draw(&pictures, pictures.get_card_height(), which)));
    }
    heights.push(("game-words", game_words(0, "game-words")));
    heights.push(("game-words-some", game_words(7, "game-words-some")));
    heights.push(("game-words-full", game_words(data::import::MAX_WORDS, "game-words-full")));
    heights.push(("flow", flow(false)));
    heights.push(("flow-tall", flow(true)));
    heights.push(("trim", sound_trim()));
    let wave = SoundWaveView::new().expect("built");
    draw(&wave, 0.0, "soundwave");
    for (name, height) in heights {
        // A card is at least its title and its footer; all of it, buttons included, within the screen.
        assert!(height > SHADOW + 100.0, "{name} has no card: {height}");
        assert!(
            height <= SHORT - 8.0,
            "{name} is {height} px tall with its shadow, past {}",
            SHORT - 8.0
        );
    }
}

/// 选择片段 by keyboard and held buttons, as v1.0.1's: Tab or a press reaches the strip, and ← → nudge
/// it; ◀ ▶ held click again after 300 ms and every 100 ms after, and a quick click
/// is one nudge.
#[test]
fn the_trim_strip_takes_the_arrow_keys_and_a_held_nudge_repeats() {
    use slint::platform::{Key, PointerEventButton};
    use slint::LogicalPosition;
    use std::cell::RefCell;
    use std::rc::Rc;
    crate::shots::init();
    let open = || {
        let ui = SoundTrimDialog::new().expect("built");
        let strip = Strip::new(20.0, trim::LIMIT_S);
        ui.set_peaks(ModelRc::new(VecModel::from(vec![0.5f32; 200])));
        ui.set_duration(strip.duration as f32);
        ui.set_start(strip.start as f32);
        ui.set_length(strip.length as f32);
        let nudges = Rc::new(RefCell::new(Vec::new()));
        let seen = nudges.clone();
        ui.on_nudge(move |by| seen.borrow_mut().push(by));
        draw(&ui, ui.get_card_height(), "trim-keys");
        (ui, nudges)
    };
    let press = |ui: &SoundTrimDialog, key: Key| {
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        ui.window().dispatch_event(WindowEvent::KeyReleased { text: key.into() });
    };
    // Tab until → nudges.
    let (ui, nudges) = (1..20)
        .find_map(|tabs| {
            let (ui, nudges) = open();
            (0..tabs).for_each(|_| press(&ui, Key::Tab));
            press(&ui, Key::RightArrow);
            let hit = *nudges.borrow() == [1];
            hit.then_some((ui, nudges))
        })
        .expect("Tab reaches the strip, and → nudges it on");
    press(&ui, Key::LeftArrow);
    assert_eq!(*nudges.borrow(), [1, -1]);
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
    press(&ui, Key::LeftArrow);
    ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
    assert_eq!(*nudges.borrow(), [1, -1], "with Ctrl held it is not a nudge");

    // A press on the strip gives it the keys too.
    let (ui, nudges) = open();
    let click = |ui: &SoundTrimDialog, x: f32, y: f32| {
        let position = LogicalPosition::new(x, y);
        ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    };
    // ◀: the spot whose click nudges back, found by clicking down the card.
    let back = (0..560 / 6)
        .flat_map(|row| (0..900 / 8).map(move |column| (column as f32 * 8.0 + 4.0, row as f32 * 6.0 + 3.0)))
        .find(|&(x, y)| {
            nudges.borrow_mut().clear();
            click(&ui, x, y);
            *nudges.borrow() == [-1]
        })
        .expect("◀ on the card");
    // The strip sits above the buttons: a press somewhere over it takes the keys.
    let strip = (1..40)
        .map(|up| (back.0 + 40.0, back.1 - up as f32 * 4.0))
        .find(|&(x, y)| {
            click(&ui, x, y);
            nudges.borrow_mut().clear();
            press(&ui, Key::LeftArrow);
            *nudges.borrow() == [-1]
        });
    assert!(strip.is_some(), "a press on the strip gives it ← →");

    // Held: one at 300 ms, then one every 100 ms, and one more as it is let go.
    nudges.borrow_mut().clear();
    let position = LogicalPosition::new(back.0, back.1);
    ui.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    let held = std::time::Instant::now();
    let mut at_250 = None;
    while held.elapsed() < std::time::Duration::from_millis(800) {
        std::thread::sleep(std::time::Duration::from_millis(10));
        slint::platform::update_timers_and_animations();
        if at_250.is_none() && held.elapsed() >= std::time::Duration::from_millis(250) {
            at_250 = Some(nudges.borrow().len());
        }
    }
    let during = nudges.borrow().len();
    ui.window().dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    assert_eq!(at_250, Some(0), "nothing before 300 ms");
    assert!((3..=8).contains(&during), "{during} repeats in 800 ms held");
    assert_eq!(nudges.borrow().len(), during + 1, "and one as it is let go");
    assert!(nudges.borrow().iter().all(|by| *by == -1));
    // Let go, it stops.
    std::thread::sleep(std::time::Duration::from_millis(250));
    slint::platform::update_timers_and_animations();
    assert_eq!(nudges.borrow().len(), during + 1);
}

/// 添加 / 编辑 keep their size however many 标签 the list has: past three lines the pills scroll in place, so 原因
/// keeps its room (the player saw 标签 take most of the card and 原因 squeezed under it).
#[test]
fn many_tags_scroll_in_place_and_leave_the_reason_its_room() {
    crate::shots::init();
    let height = |count: usize| {
        let ui = AddNameDialog::new().expect("built");
        let catalog: Vec<String> = (0..count).map(|n| format!("标签{n}")).collect();
        ui.set_tag_lines(models::tag_lines(&models::name_chips(&catalog, &[]), NAME_TAG_ROOM));
        ui.get_card_height()
    };
    assert_eq!(height(30), height(120), "more 标签 scroll, the card stays");
    assert!(height(120) - height(0) <= 3.0 * 28.0 + 2.0 * 8.0 + 40.0, "{} vs {}", height(120), height(0));
}

/// 批量导入 keeps its size whatever is pasted, so its card and buttons never move.
#[test]
fn batch_import_keeps_its_size_in_every_look() {
    crate::shots::init();
    let heights: Vec<f32> = batches().into_iter().map(|(_, height)| height).collect();
    assert!(heights.iter().all(|height| *height == heights[0]), "{heights:?}");
    assert!(heights[0] <= 560.0, "within the main window at its smallest: {}", heights[0]);
}

/// A row of 批量导入 shows the 标签 there is room for and counts the rest; a very long one is shortened.
#[test]
fn a_row_shows_the_tags_that_fit_and_counts_the_rest() {
    let shown = |tags: &[&str]| models::row_chips(&strings(tags));
    let on = |tag: &str| (tag.to_string(), true);
    let more = |tag: &str| (tag.to_string(), false);
    assert_eq!(shown(&[]), []);
    assert_eq!(shown(&["挂机", "场外"]), [on("挂机"), on("场外")]);
    assert_eq!(shown(&["挂机", "场外", "骂人"]), [on("挂机"), more("+2")]);
    assert_eq!(shown(&["一个特别特别长的标签"]), [on("一个特别…")]);
    assert_eq!(shown(&["不尊重底牌", "挂机"]), [on("不尊重…"), more("+1")]);
}

/// A long list's scrollbar can be seen in both themes, whatever theme Windows is in.
#[test]
fn the_scrollbar_stands_out_in_both_themes() {
    crate::shots::init();
    for dark in [false, true] {
        let ui = BatchAddDialog::new().expect("built");
        ui.global::<Modal>().set_dark(dark);
        ui.set_text("示例坏人".into());
        let rows: Vec<ImportRow> = (0..300).map(|n| row(&format!("示例坏人{n}"), &[], "", Status::New)).collect();
        models::fill_batch(&ui, &rows);
        ui.show().expect("shown");
        let (buffer, size) = paint(&ui, ui.get_card_height(), "scrollbar");
        // The table's last 14 px, right of the results, from under its header to its foot.
        let light = |x: f32, y: u32| {
            let pixel = buffer[(y * size.width) as usize + (x * SCALE) as usize];
            u32::from(pixel.r) + u32::from(pixel.g) + u32::from(pixel.b)
        };
        let (top, foot) = ((200.0 * SCALE) as u32, (430.0 * SCALE) as u32);
        let most = (0..12).map(|i| 792.0 + i as f32).map(|x| {
            let column: Vec<u32> = (top..foot).map(|y| light(x, y)).collect();
            column.iter().max().unwrap() - column.iter().min().unwrap()
        });
        let most = most.max().unwrap();
        assert!(most > 150, "dark {dark}: the bar differs from the rows by only {most} of 765");
    }
}
