//! Where the marks go (ui.py _show_panel_at, _place_beside, _show_like_card) and what each case shows.

use overlay::canvas::Canvas;
use overlay::cards::{like_card, Person};
use overlay::layout::{plan, Placed};
use overlay::paint::RectF;
use overlay::text::Face;
use overlay::{look_for, render, render_without, CheckResult, Extras, Look, MarkHook, Moment, Rect, Seat, SeatKind, Style};
use std::sync::Arc;

const SCREEN: Rect = Rect { x: 0, y: 0, w: 1920, h: 1040 };
const BUTTON: [i32; 4] = [880, 970, 1180, 1046];

fn seat(name: &str, kind: SeatKind) -> Seat {
    Seat { name: name.into(), rect: [0; 4], kind }
}

fn bad(name: &str) -> Seat {
    seat(name, SeatKind::Blacklist { tags: vec!["炸房".into()] })
}

fn result(seats: Vec<Seat>, button: [i32; 4]) -> CheckResult {
    CheckResult { seats, button_box: Some(button), game_box: Some([0, 0, 1920, 1080]) }
}

fn marks(r: &CheckResult, extras: Extras, area: Rect, look: &Look, face: &Face) -> Vec<Placed> {
    plan(r.button_box.unwrap(), r, extras, area, &Style { look, face: Some(face), at: Moment::default(), ratio: 1.0 })
}

fn find<'a>(marks: &'a [Placed], what: &str) -> &'a Placed {
    marks.iter().find(|m| m.what == what).unwrap_or_else(|| panic!("no {what}"))
}

fn face() -> Option<Face> {
    Face::system()
}

#[test]
fn hit_and_guest_ring_cards_beside() {
    let Some(face) = face() else { return };
    let look = look_for("lace");
    let r = result(vec![bad("示例坏人"), seat("心动小鹿", SeatKind::Guest)], [880, 950, 1180, 1026]);
    let m = marks(&r, Extras::default(), SCREEN, &look, &face);
    let names: Vec<&str> = m.iter().map(|p| p.what).collect();
    assert_eq!(names, ["cover", "hit_card", "like_card"]);
    // The cover reaches 3 px past the button, and its window GLOW (9) further.
    let cover = Rect { x: 877, y: 947, w: 306, h: 82 };
    assert_eq!(find(&m, "cover").at, Rect { x: cover.x - 9, y: cover.y - 9, w: cover.w + 18, h: cover.h + 18 });
    let hit = find(&m, "hit_card").at;
    assert_eq!(hit.x, cover.x + cover.w + 16);
    assert_eq!(hit.y, cover.y + (cover.h - hit.h) / 2);
    let like = find(&m, "like_card").at;
    assert_eq!((like.x + like.w, like.y, like.h), (cover.x - 16, cover.y - 12, cover.h + 12));
}

#[test]
fn clear_badge_lines_up_by_what_it_draws() {
    let Some(face) = face() else { return };
    let r = result(vec![seat("路过的猫", SeatKind::None)], [880, 950, 1180, 1026]);
    let m = marks(&r, Extras::default(), SCREEN, &look_for("lace"), &face);
    assert_eq!(m.len(), 2);
    let badge = find(&m, "badge").at;
    assert_eq!((badge.x, badge.w), (877 + 306 + 16 - 9, 57 + 18));
}

#[test]
fn no_room_on_the_right_card_goes_left_and_like_card_under_it() {
    let Some(face) = face() else { return };
    let r = result(vec![bad("示例坏人"), seat("心动小鹿", SeatKind::Guest)], [40, 500, 340, 576]);
    let m = marks(&r, Extras::default(), Rect { x: 0, y: 0, w: 600, h: 1040 }, &look_for("lace"), &face);
    let hit = find(&m, "hit_card").at;
    assert!(hit.x + hit.w <= 600 - 8, "{hit:?}");
    let like = find(&m, "like_card").at;
    assert_eq!((like.x, like.y), (hit.x, hit.y + hit.h + 8));
}

#[test]
fn checking_is_the_cover_alone_and_no_button_no_marks() {
    let Some(face) = face() else { return };
    let r = result(vec![bad("示例坏人")], BUTTON);
    let m = marks(&r, Extras { checking: Some("检查中"), mine: false }, SCREEN, &look_for("lace"), &face);
    assert_eq!(m.iter().map(|p| p.what).collect::<Vec<_>>(), ["cover"]);
    let style = Style { look: &look_for("lace"), face: Some(&face), at: Moment::default(), ratio: 1.0 };
    assert!(render(&CheckResult::default(), Extras::default(), [0, 0, 1920, 1080], &style).is_none());
}

#[test]
fn the_same_person_twice_is_one_row() {
    let Some(face) = face() else { return };
    let once = marks(&result(vec![bad("示例坏人")], BUTTON), Extras::default(), SCREEN, &look_for("lace"), &face);
    let twice = marks(&result(vec![bad("示例坏人"), bad("示例坏人")], BUTTON), Extras::default(), SCREEN, &look_for("lace"), &face);
    assert_eq!(find(&once, "hit_card").at, find(&twice, "hit_card").at);
}

#[test]
fn at_150_percent_the_frame_is_drawn_in_device_pixels() {
    let Some(face) = face() else { return };
    let look = look_for("ice");
    let r = result(vec![seat("心动小鹿", SeatKind::Guest)], [1320, 1155, 1770, 1269]);
    let one = render(&r, Extras::default(), [0, 0, 2880, 1560], &Style { look: &look, face: Some(&face), at: Moment::default(), ratio: 1.0 }).unwrap();
    let big = render(&r, Extras::default(), [0, 0, 2880, 1560], &Style { look: &look, face: Some(&face), at: Moment::default(), ratio: 1.5 }).unwrap();
    // 150 %: the button is 300 x 76 logical, the cover 82 high, the frame from the like card's top (12 above the
    // cover) to the glow's bottom (9 below): 103 logical pixels, 155 device ones.
    assert_eq!(big.pixmap.height(), 155);
    assert_eq!(one.pixmap.height(), 120 + 12 + 9);
    assert!(big.x > 0 && big.y > 0 && big.y < 1155);
    let opaque = big.pixmap.pixels().iter().filter(|p| p.alpha() == 255).count();
    assert!(opaque > 1000);
}

/// 125 % (a 1920 x 1080 monitor at 120 dpi, the player's PC): the check finds 准备案件还原 in the capture's device
/// pixels (a full-screen 16:9 game: 549, 749, 556 x 94), and the marks' frame, laid out in logical pixels at
/// 1.25, comes back in the same device pixels around it, never at the logical place (1.25 times too near the top left).
#[test]
fn at_125_percent_the_marks_sit_on_the_button_the_capture_found() {
    let Some(face) = face() else { return };
    let look = look_for("lace");
    let button = [549, 749, 1105, 843];
    let r = result(vec![seat("心动小鹿", SeatKind::Guest)], button);
    let work = [0, 0, 1920, 1032];
    let style = |ratio| Style { look: &look, face: Some(&face), at: Moment::default(), ratio };
    let one = render(&r, Extras::default(), work, &style(1.0)).unwrap();
    let scaled = render(&r, Extras::default(), work, &style(1.25)).unwrap();
    let (w, h) = (scaled.pixmap.width() as i32, scaled.pixmap.height() as i32);
    assert!(scaled.x <= button[0] && scaled.x + w >= button[2], "x {} w {w} around {button:?}", scaled.x);
    assert!(scaled.y <= button[1] && scaled.y + h >= button[3], "y {} h {h} around {button:?}", scaled.y);
    // Laid out in logical pixels and placed by 1.25: the button's place inside the frame is 1.25 times its place at
    // 100 %, to a pixel or two of rounding, so the frame sits on the capture's button and nowhere else.
    for (axis, at_one, at_scaled) in [("x", one.x, scaled.x), ("y", one.y, scaled.y)] {
        let edge = if axis == "x" { button[0] } else { button[1] };
        let expected = f64::from(edge - at_one) * 1.25;
        assert!((f64::from(edge - at_scaled) - expected).abs() <= 3.0, "{axis}: {} inside, expected {expected}", edge - at_scaled);
    }
}

#[test]
fn like_card_is_as_tall_as_the_cover_with_many_names() {
    let Some(face) = face() else { return };
    let people: Vec<Person> = ["心动小鹿", "心动星星", "柠檬汽水", "棉花糖"].iter().map(|n| Person { name: n.to_string(), tags: vec![] }).collect();
    for h in [51, 82] {
        let card = like_card(&face, &look_for("stars"), &people, h, 0.0, 1.0);
        assert_eq!(card.pixmap.height() as i32, h + 12);
    }
}

/// A scene that draws its own ring and card, as 演说家遇袭 and 竖琴清风 do.
struct Claw;

impl MarkHook for Claw {
    fn ring(&self, canvas: &mut Canvas, cover: RectF, _t: f32) -> bool {
        let p = overlay::paint::rrect(cover, 0.0).unwrap();
        canvas.fill(&p, tiny_skia::Shader::SolidColor(tiny_skia::Color::from_rgba8(0, 255, 0, 255)));
        true
    }
    fn draws_card(&self) -> bool {
        true
    }
    fn card(&self, _canvas: &mut Canvas, _rect: RectF, _t: f32) -> bool {
        true
    }
    fn card_top(&self) -> Option<i32> {
        Some(30)
    }
}

#[test]
fn a_scene_draws_its_own_marks_through_the_hook() {
    let Some(face) = face() else { return };
    let look = Look { marks: Some(Arc::new(Claw)), ..look_for("lace") };
    let r = result(vec![seat("心动小鹿", SeatKind::Guest)], BUTTON);
    let m = marks(&r, Extras::default(), SCREEN, &look, &face);
    let cover = &find(&m, "cover").canvas.pixmap;
    let mid = cover.pixel(cover.width() / 2, cover.height() / 2).unwrap();
    assert_eq!((mid.red(), mid.green(), mid.alpha()), (0, 255, 255));
    let like = find(&m, "like_card");
    assert_eq!(like.at.h, 82 + 30);
    // No plain card face and no knot: the top-left corner stays clear.
    assert_eq!(like.canvas.pixmap.pixel(1, 40).unwrap().alpha(), 0);
}

#[test]
fn the_stream_picture_leaves_out_the_card_with_the_names() {
    let Some(face) = face() else { return };
    let look = look_for("lace");
    let style = Style { look: &look, face: Some(&face), at: Moment::default(), ratio: 1.0 };
    let r = result(vec![bad("示例坏人")], BUTTON);
    let all = render(&r, Extras::default(), [0, 0, 1920, 1080], &style).unwrap();
    let stream = render_without(&r, Extras::default(), [0, 0, 1920, 1080], &style, &["hit_card"]).unwrap();
    assert!(stream.pixmap.width() < all.pixmap.width() || stream.pixmap.height() < all.pixmap.height());
    let same = render_without(&r, Extras::default(), [0, 0, 1920, 1080], &style, &[]).unwrap();
    assert_eq!(same.pixmap.data(), all.pixmap.data());
}

/// A scene whose ring moves (MARKS_ANIMATED): its color follows the clock.
struct Pulse;

impl MarkHook for Pulse {
    fn ring(&self, canvas: &mut Canvas, cover: RectF, t: f32) -> bool {
        let p = overlay::paint::rrect(cover, 0.0).unwrap();
        let level = ((t * 100.0) as u32 % 255) as u8;
        canvas.fill(&p, tiny_skia::Shader::SolidColor(tiny_skia::Color::from_rgba8(level, 255, 0, 255)));
        true
    }
    fn animated(&self) -> bool {
        true
    }
}

fn pulse() -> Look {
    Look { marks: Some(Arc::new(Pulse)), ..look_for("lace") }
}

#[test]
fn the_glint_loops_every_1_6_seconds_and_the_scene_clock_runs_on() {
    let at = Moment::after(0.4);
    assert!((at.phase - 0.25).abs() < 1e-4 && (at.t - 0.4).abs() < 1e-6);
    let again = Moment::after(2.0);
    assert!((again.phase - 0.25).abs() < 1e-3, "{}", again.phase);
    assert!((again.t - 2.0).abs() < 1e-6);
}

#[test]
fn checking_and_a_moving_scenes_ring_badge_and_card_move_and_the_rest_stay() {
    use overlay::layout::moves;
    let (lace, pulse) = (look_for("lace"), pulse());
    let checking = Extras { checking: Some("检查中"), mine: false };
    let nobody = result(vec![seat("路过的猫", SeatKind::None)], BUTTON);
    let guest = result(vec![seat("心动小鹿", SeatKind::Guest)], BUTTON);
    let hit = result(vec![bad("示例坏人")], BUTTON);
    let both = result(vec![bad("示例坏人"), seat("心动小鹿", SeatKind::Guest)], BUTTON);
    assert!(moves(&nobody, checking, &lace), "the 检查中 glint");
    assert!(!moves(&guest, Extras::default(), &lace), "the rose look stands still");
    assert!(moves(&guest, Extras::default(), &pulse), "the ring, the heart and the card");
    assert!(moves(&nobody, Extras { checking: None, mine: true }, &pulse), "我's ring and heart");
    assert!(!moves(&nobody, Extras::default(), &pulse), "the green ring is the app's own");
    assert!(!moves(&hit, Extras::default(), &pulse), "the red ring is the app's own");
    assert!(moves(&both, Extras::default(), &pulse), "the 嘉宾 card moves beside the red ring");
}

#[test]
fn the_glint_crosses_the_gold_block_and_a_moving_ring_changes() {
    let Some(face) = face() else { return };
    let area = [0, 0, 1920, 1040];
    let draw = |r: &CheckResult, extras: Extras, look: &Look, secs: f32| {
        let style = Style { look, face: Some(&face), at: Moment::after(secs), ratio: 1.0 };
        render(r, extras, area, &style).unwrap().pixmap.data().to_vec()
    };
    let nobody = result(vec![seat("路过的猫", SeatKind::None)], BUTTON);
    let checking = Extras { checking: Some("检查中"), mine: false };
    let lace = look_for("lace");
    // 0.2 s in the glint is on its way across; at 1.4 s it rests until the next turn.
    assert_ne!(draw(&nobody, checking, &lace, 0.2), draw(&nobody, checking, &lace, 1.4));
    assert_eq!(draw(&nobody, checking, &lace, 1.2), draw(&nobody, checking, &lace, 1.4), "resting");
    let guest = result(vec![seat("心动小鹿", SeatKind::Guest)], BUTTON);
    let pulse = pulse();
    assert_ne!(draw(&guest, Extras::default(), &pulse, 0.0), draw(&guest, Extras::default(), &pulse, 1.0));
}

#[test]
fn every_shown_row_of_the_hit_card_has_an_info_spot_inside_the_picture() {
    let Some(face) = face() else { return };
    let look = look_for("lace");
    let style = Style { look: &look, face: Some(&face), at: Moment::default(), ratio: 1.5 };
    let r = result(vec![bad("示例坏人"), bad("心动星星"), bad("路过的猫"), bad("第四个人")], BUTTON);
    let frame = render(&r, Extras::default(), [0, 0, 2880, 1560], &style).unwrap();
    let names: Vec<&str> = frame.spots.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["示例坏人", "心动星星", "路过的猫"], "only the three rows the card shows");
    let (w, h) = (frame.pixmap.width() as i32, frame.pixmap.height() as i32);
    for (name, [x, y, sw, sh]) in &frame.spots {
        assert!(*x >= 0 && *y >= 0 && x + sw <= w && y + sh <= h, "{name}'s ⓘ at {x},{y} {sw}x{sh} in {w}x{h}");
        // The ⓘ is drawn where its spot is: its middle is not clear.
        let middle = frame.pixmap.pixel((x + sw / 2) as u32, (y + sh / 2) as u32).unwrap();
        assert!(middle.alpha() > 200, "{name}'s ⓘ is drawn");
    }
    let rows: Vec<i32> = frame.spots.iter().map(|(_, [_, y, _, _])| *y).collect();
    assert!(rows.windows(2).all(|pair| pair[0] < pair[1]), "one ⓘ per row, top to bottom: {rows:?}");
    // 直播画面 leaves the card out, and so its ⓘ.
    let stream = render_without(&r, Extras::default(), [0, 0, 2880, 1560], &style, &["hit_card"]).unwrap();
    assert!(stream.spots.is_empty());
    // A lobby with no 黑名单 player has none.
    let clear = render(&result(vec![seat("心动小鹿", SeatKind::Guest)], BUTTON), Extras::default(), [0, 0, 2880, 1560], &style).unwrap();
    assert!(clear.spots.is_empty());
}

/// The names on the cards and the words on the button are bold, as v1.0.1 had them; the tags are not.
#[test]
fn names_and_the_buttons_words_are_bold() {
    let Some(face) = face() else { return };
    if std::ptr::eq(face.bold(), &face) {
        return; // No bold face on this PC.
    }
    let ink = |face: &Face| {
        let mut canvas = Canvas::new(200, 40, 2.0);
        face.draw(&mut canvas, "心动小鹿", 4.0, 28.0, 24.0, tiny_skia::Color::WHITE);
        canvas.pixmap.pixels().iter().map(|p| u32::from(p.alpha())).sum::<u32>()
    };
    assert!(ink(face.bold()) * 10 > ink(&face) * 12, "{} against {}", ink(face.bold()), ink(&face));
    // The 黑名单 card's light names against the same card with the regular face alone.
    let (path, index) = overlay::text::SYSTEM_FACES.iter().find(|(path, _)| std::path::Path::new(path).is_file()).unwrap();
    let plain = Face::from_bytes(std::fs::read(path).unwrap(), *index).unwrap();
    let people = [Person { name: "心动小鹿".into(), tags: vec![] }];
    let light = |face: &Face| {
        let card = overlay::cards::hit_card(face, &people, 74, 2.0);
        card.pixmap.pixels().iter().filter(|p| p.red() > 200 && p.green() > 200 && p.blue() > 200).count()
    };
    assert!(light(&face) * 10 > light(&plain) * 12, "{} bright pixels against {}", light(&face), light(&plain));
}
