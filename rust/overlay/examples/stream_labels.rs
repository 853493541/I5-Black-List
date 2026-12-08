//! 直播模式's 黑名单 card, old against new, over the sample lobby: what the streamer sees on the screen (the names),
//! what viewers saw in 直播画面 up to now (the ring alone, as v1.0.1) and what they see now (玩家一, 玩家二 and the tags).
//! The app turns the names into 玩家一, 玩家二 in stream_marks::for_viewers; here the names are set the same way.
//!
//! cargo run -p overlay --example stream_labels -- <out folder>

use std::path::{Path, PathBuf};

use image::{imageops, Rgba, RgbaImage};
use overlay::layout::{plan, Placed};
use overlay::paint::py_round;
use overlay::text::Face;
use overlay::{look_for, CheckResult, Extras, Moment, Rect, Seat, SeatKind, Style};

const SCREEN: Rect = Rect { x: 0, y: 0, w: 1280, h: 720 };
const GAME: Rect = SCREEN;
/// ui_demo.BUTTON: 准备案件还原 on the sample lobby.
const BUTTON: [f32; 4] = [0.430, 0.776, 0.572, 0.846];

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("the folder to write to"));
    std::fs::create_dir_all(&out).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let face = Face::system().expect("a Chinese face");
    let lobby = image::open(root.join("../../blacklist_detect/assets/sample-lobby.jpg")).unwrap().to_rgba8();
    // ui_demo.sample_screen: the crop on a whole 16:9 screen (SCREEN_IN_CROP), the rest the game's edge color.
    let mut screen = RgbaImage::from_pixel(3600, 2025, Rgba([12, 16, 23, 255]));
    imageops::overlay(&mut screen, &lobby, 56, 52);
    let lobby = imageops::resize(&screen, GAME.w as u32, GAME.h as u32, imageops::FilterType::Triangle);
    let button = [0, 1, 2, 3].map(|i| py_round([GAME.x, GAME.y][i % 2] as f32 + BUTTON[i] * [GAME.w, GAME.h][i % 2] as f32));
    let hit = |name: &str, tags: &[&str]| Seat {
        name: name.into(),
        rect: [0; 4],
        kind: SeatKind::Blacklist { tags: tags.iter().map(|t| t.to_string()).collect() },
    };
    let names = CheckResult {
        seats: vec![hit("示例坏人", &["炸房", "挂机"]), hit("摸鱼大师", &["贴脸"])],
        button_box: Some(button),
        game_box: Some([GAME.x, GAME.y, GAME.x + GAME.w, GAME.y + GAME.h]),
    };
    let numbered = CheckResult { seats: vec![hit("玩家一", &["炸房", "挂机"]), hit("玩家二", &["贴脸"])], ..names.clone() };
    let look = look_for("lace");
    let style = Style { look: &look, face: Some(&face), at: Moment::default(), ratio: 1.0 };
    let marks = |result: &CheckResult, left_out: &[&str]| -> Vec<Placed> {
        plan(button, result, Extras::default(), SCREEN, &style).into_iter().filter(|m| !left_out.contains(&m.what)).collect()
    };
    let cases = [
        ("1-streamer-screen", marks(&names, &[])),
        ("2-viewers-old", marks(&names, &["hit_card"])),
        ("3-viewers-new", marks(&numbered, &[])),
    ];
    let mut pictures = Vec::new();
    for (name, placed) in cases {
        let mut picture = lobby.clone();
        for m in &placed {
            lay(&mut picture, m);
        }
        picture.save(out.join(format!("{name}.png"))).unwrap();
        pictures.push(picture);
    }
    // Old and new side by side, a white gap between.
    let mut side = RgbaImage::from_pixel(GAME.w as u32 * 2 + 12, GAME.h as u32, Rgba([255, 255, 255, 255]));
    imageops::overlay(&mut side, &pictures[1], 0, 0);
    imageops::overlay(&mut side, &pictures[2], GAME.w as i64 + 12, 0);
    side.save(out.join("old-vs-new.png")).unwrap();
}

/// A mark over the picture of the game, source over.
fn lay(picture: &mut RgbaImage, m: &Placed) {
    let p = &m.canvas.pixmap;
    for y in 0..p.height() {
        for x in 0..p.width() {
            let (gx, gy) = (m.at.x - GAME.x + x as i32, m.at.y - GAME.y + y as i32);
            if gx < 0 || gy < 0 || gx >= GAME.w || gy >= GAME.h {
                continue;
            }
            let s = p.pixel(x, y).unwrap();
            let d = picture.get_pixel_mut(gx as u32, gy as u32);
            let rest = 1.0 - s.alpha() as f32 / 255.0;
            for (c, v) in [s.red(), s.green(), s.blue()].into_iter().enumerate() {
                d[c] = (v as f32 + d[c] as f32 * rest).round().min(255.0) as u8;
            }
        }
    }
}
