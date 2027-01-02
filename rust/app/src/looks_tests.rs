//! What a player must be able to see: words that stand out from what they lie on, parts that do not lie over each other,
//! and the same thing drawn the same way on every page. All measured on the pictures, at Windows' 150 %.

use slint::{ComponentHandle, Global, ModelRc, VecModel};

use crate::guestedit::dialogs::{self, GuestFields, ManagerState};
use crate::shots::{self, Picture};
use crate::*;

const SCALE: f32 = 1.5;
/// What WCAG asks of small words.
const READABLE: f64 = 4.5;
type Px = [u8; 3];

fn px(color: slint::Color) -> Px {
    [color.red(), color.green(), color.blue()]
}

/// The palette of an accent, from the app's own theme.
fn palette(accent: &str, dark: bool) -> Palette {
    shots::init();
    Theme::get(&KitGallery::new().unwrap()).invoke_palette(accent.into(), dark)
}

fn light(color: Px) -> f64 {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(color[0]) + 0.7152 * part(color[1]) + 0.0722 * part(color[2])
}

fn contrast(a: Px, b: Px) -> f64 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Picture {
    fn at(&self, x: u32, y: u32) -> Px {
        let i = ((y * self.width + x) * 3) as usize;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    /// Where two pictures of the same size differ: (x0, y0, x1, y1), and the best contrast with `on` a changed pixel
    /// of this one has.
    fn changed(&self, other: &Picture, on: Px) -> ((u32, u32, u32, u32), f64) {
        assert_eq!((self.width, self.height), (other.width, other.height));
        let band = shots::changed_band(&self.rgb, &other.rgb, self.width, self.height).expect("something changed");
        let mut best = 1.0f64;
        for y in band.1..=band.3 {
            for x in band.0..=band.2 {
                if self.at(x, y) != other.at(x, y) {
                    best = best.max(contrast(self.at(x, y), on));
                }
            }
        }
        (band, best)
    }

    /// The tallest block filled with `fill` (a main button): its box, and the best contrast of what is written in it.
    fn button(&self, fill: Px) -> ((u32, u32, u32, u32), f64) {
        let run = |y: u32| {
            let (mut best, mut from) = ((0, 0), None);
            for x in 0..=self.width {
                if x < self.width && self.at(x, y) == fill {
                    from.get_or_insert(x);
                } else if let Some(start) = from.take() {
                    if x - start > best.1 - best.0 {
                        best = (start, x);
                    }
                }
            }
            (best.1 - best.0 >= 12).then_some(best)
        };
        let (mut best, mut now): ((u32, u32, u32, u32), Option<(u32, u32, u32, u32)>) = ((0, 0, 0, 0), None);
        for y in 0..self.height {
            now = run(y).map(|(x0, x1)| match now {
                Some((a, top, b, _)) => (a.min(x0), top, b.max(x1), y + 1),
                None => (x0, y, x1, y + 1),
            });
            if let Some(found) = now {
                if found.3 - found.1 > best.3 - best.1 {
                    best = found;
                }
            }
        }
        let mut words = 1.0f64;
        for y in best.1 + 8..best.3.saturating_sub(8) {
            for x in best.0 + 8..best.2 - 8 {
                words = words.max(contrast(self.at(x, y), fill));
            }
        }
        (best, words)
    }

    /// The box of what is not `ground` between these corners.
    fn drawn(&self, (x0, y0, x1, y1): (u32, u32, u32, u32), ground: Px) -> (u32, u32, u32, u32) {
        let mut found = (u32::MAX, u32::MAX, 0, 0);
        for y in y0..y1 {
            for x in x0..x1 {
                if self.at(x, y) != ground {
                    found = (found.0.min(x), found.1.min(y), found.2.max(x), found.3.max(y));
                }
            }
        }
        assert!(found.2 > 0, "nothing drawn between ({x0}, {y0}) and ({x1}, {y1})");
        found
    }
}

/// Drawn twice: the parts under `if` count in a card's height only once they are made.
fn draw(ui: &impl ComponentHandle, size: (f32, f32)) -> Picture {
    shots::draw(ui, size, SCALE).unwrap();
    shots::draw(ui, size, SCALE).unwrap()
}

fn phys(logical: f32) -> u32 {
    (logical * SCALE).round() as u32
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

#[test]
fn main_button_words_read_on_every_accent() {
    for accent in ["蓝色", "棕色", "紫色", "绿色", "红色"] {
        for dark in [false, true] {
            let p = palette(accent, dark);
            for fill in [p.accent, p.accent_hover] {
                let got = contrast(px(p.on_accent), px(fill));
                assert!(got >= READABLE, "{accent}, dark {dark}: {got:.2} on {fill:?}");
            }
        }
    }
}

#[test]
fn main_buttons_and_chosen_segments_read_on_every_page() {
    for dark in [false, true] {
        let p = palette("蓝色", dark);
        let mut seen: Vec<(&str, Picture)> = Vec::new();
        let list = ListWindow::new().unwrap();
        list.set_dark(dark);
        seen.push(("黑名单 添加", draw(&list, (900.0, 501.0))));
        let guests = GuestsPreview::new().unwrap();
        guests.set_dark(dark);
        guests.set_empty_buttons(true);
        seen.push(("嘉宾 添加嘉宾", draw(&guests, (900.0, 560.0))));
        let update = UpdateDialogWindow::new().unwrap();
        update.set_dark(dark);
        update.set_band_visible(true);
        seen.push(("更新 重试", draw(&update, (900.0, 560.0))));
        let setup = SetupWindow::new().unwrap();
        setup.set_dark(dark);
        setup.set_state("failed".into());
        seen.push(("环境测试 重试", draw(&setup, (900.0, 560.0))));
        let panel = StreamPanelShot::new().unwrap();
        panel.set_dark(dark);
        seen.push(("直播模式 开启", draw(&panel, (444.0, 56.0))));
        for (name, picture) in seen {
            let ((x0, y0, x1, y1), words) = picture.button(px(p.accent));
            assert!(y1 - y0 >= 40 && x1 - x0 >= 40, "{name}, dark {dark}: no button found");
            assert!(words >= READABLE, "{name}, dark {dark}: {words:.2}");
        }
    }
}

/// 直播姬's state in the 检查 panel: readable in both themes, and never cut.
#[test]
fn the_stream_state_reads_and_shows_whole() {
    shots::init();
    use crate::stream::{row_status, LivehimeState, SceneIssue, Tone};
    for dark in [false, true] {
        for state in [
            LivehimeState::Capturing,
            LivehimeState::NotFound,
            LivehimeState::Found(SceneIssue::Missing),
            LivehimeState::Found(SceneIssue::Hidden),
            LivehimeState::Found(SceneIssue::Behind),
        ] {
            let shot = |words: &str, ok: bool| {
                let ui = StreamPanelShot::new().unwrap();
                ui.set_dark(dark);
                ui.set_status(words.into());
                ui.set_tone_ok(ok);
                let picture = draw(&ui, (444.0, 56.0));
                (picture, ui.get_status_whole())
            };
            let (words, tone) = row_status(true, &state).unwrap();
            let (said, whole) = shot(&words, tone == Tone::Ok);
            let (_, read) = said.changed(&shot("", false).0, px(palette("蓝色", dark).surface));
            assert!(whole, "{words} is cut");
            assert!(read >= READABLE, "{words}, dark {dark}: {read:.2}");
        }
    }
}

/// 选择片段: the strip is 104 px high and nothing lies under it: the song's name above, 播放 and the time below.
#[test]
fn the_sound_strip_lies_over_nothing() {
    shots::init();
    let shot = |name: &str, time: &str, loud: f32| {
        let ui = SoundTrimDialog::new().unwrap();
        ui.set_file_name(name.into());
        ui.set_where(time.into());
        ui.set_duration(20.0);
        ui.set_length(5.0);
        ui.set_peaks(model(vec![loud; 544]));
        draw(&ui, (900.0, 560.0))
    };
    let plain = shot("心动音乐.mp3", "0:00.2 / 0:20.0", 1.0);
    let ground = [0xff; 3];
    let (strip, _) = plain.changed(&shot("心动音乐.mp3", "0:00.2 / 0:20.0", 0.1), ground);
    let half = phys(52.0);
    let middle = (strip.1 + strip.3) / 2;
    let (name, _) = plain.changed(&shot("别的歌.wav", "0:00.2 / 0:20.0", 1.0), ground);
    assert!(name.3 < middle - half, "the name ends at {}, the strip starts at {}", name.3, middle - half);
    let (time, _) = plain.changed(&shot("心动音乐.mp3", "8:88.8 / 8:88.8", 1.0), ground);
    assert!(time.1 > middle + half, "the time starts at {}, the strip ends at {}", time.1, middle + half);
}

/// Buttons with only a sign on them say what they do to a screen reader.
#[test]
fn the_nudge_buttons_have_names() {
    let sound = include_str!("../ui/dialogs/sound.slint");
    let bare: Vec<&str> = sound.lines().filter(|l| l.contains("DialogButton { glyph:")).collect();
    assert_eq!(bare.len(), 2);
    assert!(bare.iter().all(|line| line.contains("accessible-name: \"")), "{bare:?}");
}

/// 批量导入: the 原因 of a row not ticked is what the player decides by.
#[test]
fn an_unticked_rows_reason_reads() {
    shots::init();
    for dark in [false, true] {
        let shot = |reason: &str| {
            let ui = BatchAddDialog::new().unwrap();
            ui.global::<Modal>().set_dark(dark);
            ui.set_text("示例坏人".into());
            ui.set_rows(model(vec![PreviewRow { name: "示例坏人".into(), reason: reason.into(), status: "无变化".into(), ..Default::default() }]));
            draw(&ui, (900.0, 604.0))
        };
        let (_, read) = shot("第三局开挂").changed(&shot(""), px(palette("蓝色", dark).surface));
        assert!(read >= READABLE, "dark {dark}: {read:.2}");
    }
}

#[test]
fn the_count_of_the_chosen_tag_reads() {
    shots::init();
    for dark in [false, true] {
        let shot = |count: i32| {
            let ui = ListWindow::new().unwrap();
            ui.set_dark(dark);
            ListData::get(&ui).set_tags(model(vec![TagRow { tag: "".into(), count }]));
            draw(&ui, (900.0, 501.0))
        };
        let (_, read) = shot(5).changed(&shot(0), px(palette("蓝色", dark).selected));
        assert!(read >= READABLE, "dark {dark}: {read:.2}");
    }
}

/// 播放场景 is on one line with the label beside it.
#[test]
fn the_scene_pane_starts_level_with_the_fields() {
    let p = palette("蓝色", false);
    let ui = dialogs::guest(GuestFields::default(), |_| {}).unwrap();
    let picture = draw(&ui, (ui.get_natural_width(), ui.get_natural_height()));
    // The first line under the title, over the pane (its words, past the box) and over 名字.
    let line = |x: f32, wide: f32| {
        let (x0, x1) = (phys(x), phys(x + wide));
        let bare = |y: u32| (x0..x1).all(|x| picture.at(x, y) == px(p.surface));
        let top = (phys(76.0)..).find(|&y| !bare(y)).unwrap();
        (top + (top..).find(|&y| bare(y)).unwrap()) / 2
    };
    let (label, pane) = (line(22.0 + 24.0, 28.0), line(22.0 + 24.0 + 448.0 + 24.0 + 30.0, 56.0));
    assert!(label.abs_diff(pane) <= 2, "名字 at {label}, 播放场景 at {pane}");
}

/// 场景管理: every song's ✕ is under the one above it.
#[test]
fn the_songs_crosses_line_up() {
    let p = palette("蓝色", false);
    let songs = vec!["短.mp3".into(), "一首名字长一些的歌.mp3".into(), "一个名字很长很长很长很长很长很长很长很长很长的心动音乐.mp3".into()];
    let ui = dialogs::scene_manager(&ManagerState { shown: "classic".into(), songs, ..ManagerState::default() }, |_| {}).unwrap();
    let (wide, high) = (ui.get_natural_width(), ui.get_natural_height());
    let picture = draw(&ui, (wide, high));
    let (left, right) = (phys(wide - 22.0 - 24.0 - 448.0), phys(wide - 22.0 - 2.0));
    // From the preview's foot: 配乐's row, then a row every 38 px, 默认 first.
    let first = 22.0 + 62.0 + 448.0 * 848.0 / 1635.0 + 16.0 + 32.0 + 16.0;
    let ends: Vec<u32> = (1..4)
        .map(|row| first + 38.0 * row as f32 + 17.0)
        .map(|middle| picture.drawn((left, phys(middle - 4.0), right, phys(middle + 4.0)), px(p.surface)).2)
        .collect();
    assert!(ends.iter().all(|x| x.abs_diff(ends[0]) <= 1), "{ends:?}");
}

/// Every dialog's × is one size and as far from the card's corner, and their buttons one height.
#[test]
fn the_dialogs_share_one_cross_and_one_button() {
    let p = palette("蓝色", false);
    let cross = |picture: &Picture, right: f32, top: f32| {
        let (right, top) = (phys(right), phys(top));
        let found = picture.drawn((right - phys(44.0), top + phys(14.0), right - phys(8.0), top + phys(52.0)), px(p.surface));
        (right - found.2, found.1 - top, found.2 - found.0)
    };
    let near = |a: (u32, u32, u32), b: (u32, u32, u32)| a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1 && a.2.abs_diff(b.2) <= 1;
    let add = AddNameDialog::new().unwrap();
    let picture = draw(&add, (900.0, 560.0));
    let one = cross(&picture, 670.0, (560.0 - add.get_card_height()) / 2.0);
    let (button, _) = picture.button(px(p.accent));
    let guest = dialogs::guest(GuestFields::default(), |_| {}).unwrap();
    let picture = draw(&guest, (guest.get_natural_width(), guest.get_natural_height()));
    let two = cross(&picture, guest.get_natural_width() - 22.0, 22.0);
    assert!(near(one, two), "添加 {one:?}, 添加嘉宾 {two:?}");
    // The scene chosen may be the taller block of accent, so only the foot is looked at.
    let foot = phys(guest.get_natural_height() - 22.0 - 58.0);
    let from = (foot * picture.width * 3) as usize;
    let foot = Picture { width: picture.width, height: picture.height - foot, rgb: picture.rgb[from..].to_vec() };
    let (other, _) = foot.button(px(p.accent));
    assert!((button.3 - button.1).abs_diff(other.3 - other.1) <= 1, "添加 {button:?}, 添加嘉宾 {other:?}");
    let update = UpdateDialogWindow::new().unwrap();
    update.set_close_visible(true);
    update.set_title_text("更新失败".into());
    let picture = draw(&update, (900.0, 560.0));
    let three = cross(&picture, 680.0, (560.0 - update.get_card_height()) / 2.0 - 6.0);
    assert!(near(one, three), "添加 {one:?}, 更新 {three:?}");
}

/// 黑名单 and 嘉宾: one height of header, so nothing jumps on a tab switch.
#[test]
fn the_two_lists_have_one_header_height() {
    let p = palette("蓝色", false);
    let high = |picture: &Picture, x: f32| (0..picture.height).filter(|&y| picture.at(phys(x), y) == px(p.hover)).count();
    let list = ListWindow::new().unwrap();
    let data = ListData::get(&list);
    data.set_count(1);
    data.set_rows(model(vec![ListRow { name: "示例坏人".into(), ..Default::default() }]));
    let guests = GuestsPreview::new().unwrap();
    guests.set_show_table(true);
    let guests = high(&draw(&guests, (900.0, 560.0)), 150.0);
    let list = ListWindow::new().unwrap();
    let data = ListData::get(&list);
    data.set_count(1);
    data.set_rows(model(vec![ListRow { name: "示例坏人".into(), ..Default::default() }]));
    let list = high(&draw(&list, (900.0, 501.0)), 330.0);
    assert_eq!((list, guests), (57, 57));
}

/// 设置: the lines between the settings are all as thick at 150 %.
#[test]
fn the_lines_between_settings_are_even() {
    let p = palette("蓝色", false);
    let page = SettingsPreview::new().unwrap();
    let rows = (0..5).map(|n| RowData { first: n == 0, name: "一项设置".into(), kind: "button".into(), label: "打开".into(), enabled: true, ..Default::default() });
    page.set_sections(model(vec![SectionData { key: "general".into(), title: "常规".into(), icon: "settings".into() }; 3]));
    page.set_general_rows(model(rows.collect()));
    let picture = draw(&page, (900.0, 560.0));
    let mut thick = Vec::new();
    for y in phys(80.0)..picture.height {
        let on = |y: u32| picture.at(phys(500.0), y) == px(p.border);
        if on(y) && !on(y - 1) {
            thick.push((y..).take_while(|&y| on(y)).count());
        }
    }
    assert_eq!(thick, [1; 4]);
}

/// 环境测试: as much room under the last step as at the card's sides.
#[test]
fn the_setup_card_has_room_at_its_foot() {
    let p = palette("蓝色", false);
    let card = SetupWindow::new().unwrap();
    card.set_heading("正在测试".into());
    let step = StepData { name: "截屏".into(), state: "ok".into(), note: "".into() };
    card.set_steps(model(vec![step; 5]));
    let picture = draw(&card, (900.0, 560.0));
    let foot = phys((560.0 + card.get_card_height()) / 2.0);
    let last = picture.drawn((phys(254.0), phys(200.0), phys(600.0), foot - 4), px(p.surface)).3;
    assert!(foot - last >= phys(24.0), "{} px under the last step", foot - last);
}

/// 游戏词 with more than fit: a mark at the side says so.
#[test]
fn a_full_list_of_game_words_shows_there_is_more() {
    let p = palette("蓝色", false);
    let ui = GameWordsDialog::new().unwrap();
    ui.set_count(60);
    ui.set_word_lines(model(vec![TagLine { chips: model(vec![TagChip { text: "游戏词".into(), active: true }]) }; 20]));
    let picture = draw(&ui, (900.0, 560.0));
    let marked = (0..picture.height).filter(|&y| picture.at(phys(661.0), y) == px(p.muted)).count();
    assert!(marked >= 24, "no mark: {marked} px");
}

/// 确认导入's header is tinted, as 批量导入's.
#[test]
fn the_import_previews_header_is_tinted() {
    let p = palette("蓝色", false);
    let ui = TagSuggestDialog::new().unwrap();
    ui.set_people(model(vec![PreviewRow { name: "示例坏人".into(), checked: true, ..Default::default() }]));
    let picture = draw(&ui, (900.0, 560.0));
    // Left of the foot's buttons, which would hide its tint.
    let tinted = (0..picture.height).filter(|&y| picture.at(phys(600.0), y) == px(p.bg)).count() as u32;
    assert!(tinted >= phys(60.0 + 26.0), "only the foot is tinted: {tinted} px");
}

/// 使用声明: every point's words start at the same place, whatever the width of its number.
#[test]
fn the_disclaimers_points_start_level() {
    shots::init();
    let shot = |points: [&str; 2]| {
        let ui = DisclaimerDialog::new().unwrap();
        ui.set_points(model(points.map(Into::into).to_vec()));
        draw(&ui, (900.0, 560.0))
    };
    let bare = shot(["", ""]);
    let start = |points| shot(points).changed(&bare, [0xff; 3]).0 .0;
    assert_eq!(start(["国", ""]), start(["", "国"]));
}

/// The seats of 记录 with one of the player's own.
fn history_with_me(name: &str) -> Picture {
    let p = palette("蓝色", false);
    let ui = HistoryWindow::new().unwrap();
    ui.set_p(p);
    let data = HistoryData::get(&ui);
    data.set_empty(false);
    data.set_seats(model(vec![HistorySeat { name: name.into(), tone: "me".into(), ..Default::default() }]));
    draw(&ui, (900.0, 560.0))
}

/// 记录: the player's own seat is marked as on the 嘉宾 page, a 我 on a white chip before the name.
#[test]
fn the_players_own_mark_is_green_before_the_name() {
    let p = palette("蓝色", false);
    let picture = history_with_me("心动小鹿");
    let (name, _) = picture.changed(&history_with_me("心动星星"), px(p.green_wash));
    let (x0, x1) = (phys(24.0 + 168.0 + 12.0 + 1.0 + 6.0 + 2.0), phys(24.0 + 168.0 + 12.0 + 1.0 + 6.0 + 12.0 + 20.0));
    let row = |x: u32| (name.1..name.3).any(|y| picture.at(x, y) == px(p.surface));
    assert!(x1 < name.0 && (x0..x1).any(row), "no white chip before the name at {}", name.0);
}

/// 更多: the same three dots on 黑名单, 嘉宾 and 记录.
#[test]
fn the_three_pages_share_one_more_sign() {
    let p = palette("蓝色", false);
    let dots = |picture: &Picture, middle: (f32, f32), ground: Px| {
        let (x, y) = middle;
        let found = picture.drawn((phys(x - 12.0), phys(y - 12.0), phys(x + 12.0), phys(y + 12.0)), ground);
        (found.2 - found.0, found.3 - found.1)
    };
    let list = ListWindow::new().unwrap();
    ListData::get(&list).set_count(1);
    let list = dots(&draw(&list, (900.0, 501.0)), (860.0, 28.0), px(p.bg));
    let guests = GuestsPreview::new().unwrap();
    guests.set_show_more(true);
    let guests = dots(&draw(&guests, (900.0, 560.0)), (860.0, 88.0), px(p.bg));
    let history = dots(&history_with_me("心动小鹿"), (846.0, 98.0), px(p.surface_alt));
    let near = |a: (u32, u32), b: (u32, u32)| a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1;
    assert!(near(list, guests) && near(list, history), "黑名单 {list:?}, 嘉宾 {guests:?}, 记录 {history:?}");
}

/// 黑名单 and 嘉宾: the names start as far into the table, and 最近遇到 is the same grey.
#[test]
fn the_two_lists_rows_look_alike() {
    let p = palette("蓝色", false);
    let surface = px(p.surface);
    let start = |picture: &Picture, table: f32, y: f32| {
        picture.drawn((phys(table + 2.0), phys(y - 12.0), phys(table + 96.0), phys(y + 12.0)), surface).0 - phys(table)
    };
    let list = |met: &str| {
        let ui = ListWindow::new().unwrap();
        let data = ListData::get(&ui);
        data.set_count(1);
        data.set_rows(model(vec![ListRow { name: "示例坏人".into(), met: met.into(), met_known: true, ..Default::default() }]));
        draw(&ui, (900.0, 501.0))
    };
    let guests = |met: &str| {
        let ui = GuestsPreview::new().unwrap();
        ui.set_show_table(true);
        ui.set_rows(model(vec![GuestRow { kind: 2, name: "示例坏人".into(), met: met.into(), ..Default::default() }]));
        draw(&ui, (900.0, 560.0))
    };
    let row = 56.0 + 39.0 + 20.0;
    let names = (start(&list("今天"), 204.0, row), start(&guests("今天"), 24.0, 60.0 + row));
    assert!(names.0.abs_diff(names.1) <= 1, "黑名单 and 嘉宾: {names:?}");
    let met = (list("今天").changed(&list(""), surface).1, guests("今天").changed(&guests(""), surface).1);
    assert!((met.0 - met.1).abs() < 0.3, "最近遇到: {met:?}");
}
