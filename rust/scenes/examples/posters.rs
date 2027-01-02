//! The posters of the scenes drawn anew for 2.0 (数学公式, 竖琴清风): each at its best moment over the sample lobby
//! (made-up names), with the app's 嘉宾 marks in its look. The other scenes are still as v1.0.1 drew them, and so are
//! their posters (build/theme_posters.py).
//!
//! Run from rust/: cargo run --release -p scenes --example posters
//! Writes blacklist_detect/assets/posters/equation.jpg and lyre.jpg, 960 pixels wide.

use std::path::Path;

use image::{codecs::jpeg::JpegEncoder, imageops, DynamicImage, RgbaImage};
use overlay::text::Face;
use overlay::{CheckResult, Extras, Moment, Seat, SeatKind, Style};
use scenes::play::STILL;
use scenes::{equation, lyre};

/// The size the scenes are designed at, the crop of a lobby, and theme_posters.py's width and JPEG quality.
const W: u32 = 1635;
const H: u32 = 848;
const WIDTH: u32 = 960;
const QUALITY: u8 = 88;
/// 准备案件还原 on the sample lobby (ui_love_pick.SampleMarks), and how long after the scene the marks come up.
const BUTTON: [i32; 4] = [749, 759, 749 + 256, 759 + 74];
const MARKS_AT: f64 = 0.2;

fn main() -> Result<(), String> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../blacklist_detect/assets");
    let lobby = image::open(assets.join("sample-lobby.jpg")).map_err(|e| e.to_string())?.to_rgba8();
    let lobby = imageops::resize(&lobby, W, H, imageops::FilterType::Lanczos3);
    let (width, height) = (f64::from(W), f64::from(H));

    let t = 3.5;
    let fonts = equation::text::Fonts::load()?;
    let scene = equation::Equation::sample(width, height, &fonts);
    let gpu = equation::gpu::Renderer::new(W, H, lobby.as_raw(), &scene.atlas)?;
    gpu.set_paper(&scene.paper());
    gpu.render(&scene.paint(t, STILL));
    save("equation", t, gpu.read(), &assets)?;

    let t = 2.95;
    let art = lyre::art::Art::new(lyre::Geo::sample(width, height), 1.0)?;
    let gpu = lyre::gpu::Renderer::new(W, H, lobby.as_raw(), &art)?;
    gpu.render(&lyre::paint::paint(&art, t, STILL));
    save("lyre", t, gpu.read(), &assets)
}

/// The scene's frame with the marks on it, as the poster.
fn save(key: &str, t: f64, frame: Vec<u8>, assets: &Path) -> Result<(), String> {
    let mut frame = RgbaImage::from_raw(W, H, frame).ok_or("short read")?;
    let seat = |name: &str| Seat { name: name.into(), rect: [0; 4], kind: SeatKind::Guest };
    let result = CheckResult {
        seats: vec![seat("心动小鹿"), seat("心动星星")],
        button_box: Some(BUTTON),
        game_box: Some([0, 0, W as i32, H as i32]),
    };
    let (look, face) = (scenes::look(key, assets), Face::system());
    let style = Style { look: &look, face: face.as_ref(), at: Moment::after((t - MARKS_AT) as f32), ratio: 1.0 };
    let marks = overlay::render(&result, Extras::default(), [0, 0, W as i32, H as i32], &style).ok_or("no marks")?;
    for (i, pixel) in marks.pixmap.pixels().iter().enumerate() {
        let x = marks.x + (i as u32 % marks.pixmap.width()) as i32;
        let y = marks.y + (i as u32 / marks.pixmap.width()) as i32;
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
            continue;
        }
        let under = frame.get_pixel_mut(x as u32, y as u32);
        let rest = 1.0 - f32::from(pixel.alpha()) / 255.0;
        for (c, v) in [pixel.red(), pixel.green(), pixel.blue()].into_iter().enumerate() {
            under[c] = (f32::from(v) + f32::from(under[c]) * rest).round().min(255.0) as u8;
        }
    }
    let height = (f64::from(WIDTH) * f64::from(H) / f64::from(W)).round() as u32;
    let small = DynamicImage::from(imageops::resize(&frame, WIDTH, height, imageops::FilterType::Lanczos3)).to_rgb8();
    let path = assets.join("posters").join(format!("{key}.jpg"));
    let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    JpegEncoder::new_with_quality(file, QUALITY).encode_image(&small).map_err(|e| e.to_string())?;
    println!("{key} at {t} s: {}", path.display());
    Ok(())
}
