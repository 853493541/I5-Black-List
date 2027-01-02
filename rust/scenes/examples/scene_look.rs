//! 数学公式 and 竖琴清风 as a player sees them, with the app's 嘉宾 marks: on a whole 16:9 game screen and on the
//! previews' crop of a lobby (made-up names).
//!
//! Run from rust/: cargo run -p scenes --example scene_look -- <equation|lyre> <folder> <screen|crop> [seed=N] [light]
//! [width=N] [on=<picture>] [seconds ... | frames]
//! Writes t<seconds>.png for each time, or all of them at 30 a second (000.png on) for a video.

use std::path::Path;

use image::{imageops, Rgba, RgbaImage};
use overlay::text::Face;
use overlay::{CheckResult, Extras, Moment, Seat, SeatKind, Style};
use scenes::play::{Level, STILL};
use scenes::{button, equation, lyre};

const CROP: (f64, f64) = (1635.0, 848.0);
/// A whole game screen in the design's points and where the crop lies on it, as measured on 85 real 1920x1080 frames
/// (the button ends at 86.2 % of the height, and the room goes on under it). `on=<picture>` is that whole screen; without
/// it the rest is a plain dark edge, which no player sees.
const SCREEN: (f64, f64) = (1769.3, 995.2);
const CROP_AT: (f64, f64) = (11.0, 25.1);
const EDGE: Rgba<u8> = Rgba([12, 16, 23, 255]);
const MARKS_AT: f64 = 0.2;

fn main() -> Result<(), String> {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let [key, out, place, rest @ ..] = &asked[..] else { return Err("<equation|lyre> <folder> <screen|crop> ...".into()) };
    let number = |name: &str| rest.iter().find_map(|a| a.strip_prefix(name)?.parse::<u32>().ok());
    let whole = place == "screen";
    let (size, at) = if whole { (SCREEN, CROP_AT) } else { (CROP, (0.0, 0.0)) };
    let w = number("width=").unwrap_or(if whole { 1920 } else { 1635 });
    let s = f64::from(w) / size.0;
    let h = (size.1 * s).round() as u32;

    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../blacklist_detect/assets");
    let crop = image::open(assets.join("sample-lobby.jpg")).map_err(|e| e.to_string())?.to_rgba8();
    let crop = imageops::resize(&crop, (CROP.0 * s).round() as u32, (CROP.1 * s).round() as u32, imageops::FilterType::Triangle);
    let mut lobby = RgbaImage::from_pixel(w, h, EDGE);
    if let Some(picture) = rest.iter().find_map(|a| a.strip_prefix("on=")) {
        let picture = image::open(picture).map_err(|e| e.to_string())?.to_rgba8();
        lobby = imageops::resize(&picture, w, h, imageops::FilterType::Triangle);
    } else {
        imageops::replace(&mut lobby, &crop, (at.0 * s).round() as i64, (at.1 * s).round() as i64);
    }

    let [x, y, bw, bh] = button::sample(s);
    let button = [x + at.0 * s, y + at.1 * s, bw, bh];
    let (width, height) = (f64::from(w), f64::from(h));
    // As the app leaves it: on the previews the gap is round the marks too (stage::geom).
    let keep = if whole { button } else { [549.0 * s, 749.0 * s, 556.0 * s, 94.0 * s] };
    let gap = [keep[0] - 28.0, keep[1] - 30.0, keep[2] + 56.0, height - keep[1] + 30.0];

    let level = if rest.iter().any(|a| a == "light") { Level::Light } else { Level::Full };
    let play = scenes::play::Play { seed: number("seed=").unwrap_or(STILL.seed), level };
    let mut draw: Box<dyn FnMut(f64) -> Vec<u8>> = if key == "equation" {
        let scene = equation::Equation::new(width, height, gap, button, &equation::text::Fonts::load()?);
        let gpu = equation::gpu::Renderer::new(w, h, lobby.as_raw(), &scene.atlas)?;
        gpu.set_paper(&scene.paper());
        Box::new(move |t| {
            gpu.render(&scene.paint(t, play));
            gpu.read()
        })
    } else {
        let art = lyre::art::Art::new(lyre::Geo::new(width, height, gap, button), 1.0)?;
        let gpu = lyre::gpu::Renderer::new(w, h, lobby.as_raw(), &art)?;
        Box::new(move |t| {
            gpu.render(&lyre::paint::paint(&art, t, play));
            gpu.read()
        })
    };
    let marks = Marks { key: key.clone(), look: scenes::look(key, &assets), face: Face::system(), button, size: (w, h) };
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let times: Vec<(String, f64)> = if rest.iter().any(|a| a == "frames") {
        (0..156).map(|i| (format!("{i:03}"), f64::from(i) / 30.0)).collect()
    } else {
        rest.iter().filter_map(|a| a.parse().ok()).map(|t: f64| (format!("t{t}"), t)).collect()
    };
    for (name, t) in times {
        let mut frame = RgbaImage::from_raw(w, h, draw(t)).ok_or("short read")?;
        marks.put(&mut frame, t)?;
        frame.save(Path::new(out).join(format!("{name}.png"))).map_err(|e| e.to_string())?;
    }
    Ok(())
}

struct Marks {
    key: String,
    look: overlay::Look,
    face: Option<Face>,
    button: button::Rect,
    size: (u32, u32),
}

impl Marks {
    /// The marks over the scene, as they lie in the game: the cover's ring, the 嘉宾 card and the badge.
    fn put(&self, frame: &mut RgbaImage, t: f64) -> Result<(), String> {
        if t < MARKS_AT {
            return Ok(());
        }
        let (w, h) = (self.size.0 as i32, self.size.1 as i32);
        let [x, y, bw, bh] = self.button.map(|v| v.round() as i32);
        let seat = |name: &str| Seat { name: name.into(), rect: [0; 4], kind: SeatKind::Guest };
        let result = CheckResult {
            seats: vec![seat("心动小鹿"), seat("心动星星")],
            button_box: Some([x, y, x + bw, y + bh]),
            game_box: Some([0, 0, w, h]),
        };
        let style = Style { look: &self.look, face: self.face.as_ref(), at: Moment::after((t - MARKS_AT) as f32), ratio: 1.0 };
        let marks = overlay::render(&result, Extras::default(), [0, 0, w, h], &style).ok_or(format!("{}: no marks", self.key))?;
        for (i, pixel) in marks.pixmap.pixels().iter().enumerate() {
            let x = marks.x + (i as u32 % marks.pixmap.width()) as i32;
            let y = marks.y + (i as u32 / marks.pixmap.width()) as i32;
            if x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            let under = frame.get_pixel_mut(x as u32, y as u32);
            let rest = 1.0 - f32::from(pixel.alpha()) / 255.0;
            for (c, v) in [pixel.red(), pixel.green(), pixel.blue()].into_iter().enumerate() {
                under[c] = (f32::from(v) + f32::from(under[c]) * rest).round().min(255.0) as u8;
            }
        }
        Ok(())
    }
}
