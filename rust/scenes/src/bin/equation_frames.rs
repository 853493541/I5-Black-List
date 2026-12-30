//! 数学公式's frames: drawn with wgpu at 1920x1080 over the sample lobby, and how long they take.
//!
//! Run from rust/: cargo run --release -p scenes --bin equation_frames [folder]
//! Writes still_t<t>.png (the arrangement posters use), seed7_t<t>.png and light_t<t>.png to the folder
//! (scenes/equation when none is given), then prints the making time and the frame times of both levels.

use std::path::{Path, PathBuf};
use std::time::Instant;

use image::RgbaImage;
use scenes::equation::gpu::Renderer;
use scenes::equation::text::Fonts;
use scenes::equation::{Equation, DURATION};
use scenes::play::{Level, Play, STILL};

const W: u32 = 1920;
const H: u32 = 1080;
const TIMES: [f64; 5] = [0.5, 1.5, 3.0, 3.9, 4.6];

fn main() -> Result<(), String> {
    let home = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::args().nth(1).map_or_else(|| home.join("equation"), PathBuf::from);
    let lobby = image::open(home.join("spike/lobby_1920.png")).map_err(|e| e.to_string())?.to_rgba8();
    let fonts = Fonts::load()?;
    let mut making = Vec::new();
    for _ in 0..7 {
        let start = Instant::now();
        std::hint::black_box(Equation::sample(f64::from(W), f64::from(H), &fonts));
        making.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let scene = Equation::sample(f64::from(W), f64::from(H), &fonts);
    let start = Instant::now();
    let gpu = Renderer::new(W, H, lobby.as_raw(), &scene.atlas)?;
    gpu.set_paper(&scene.paper());
    gpu.render(&scene.paint(0.0, STILL));
    let ready = start.elapsed().as_secs_f64() * 1000.0;
    println!("{}; atlas {}x{}", gpu.adapter, scene.atlas.width, scene.atlas.height);
    println!("made in {:.1} ms (median of 7), first frame {ready:.0} ms after that", median(&mut making));
    let light = Play { level: Level::Light, ..STILL };
    for (name, play) in [("still", STILL), ("seed7", Play { seed: 7, ..STILL }), ("light", light)] {
        for t in TIMES {
            gpu.render(&scene.paint(t, play));
            let frame = RgbaImage::from_raw(W, H, gpu.read()).ok_or("short read")?;
            frame.save(dir.join(format!("{name}_t{t:.1}.png"))).map_err(|e| e.to_string())?;
        }
    }
    for (name, play) in [("Full", STILL), ("Light", light)] {
        let mut spent = Vec::new();
        for i in 0..=(DURATION * 30.0) as u32 {
            let start = Instant::now();
            gpu.render(&scene.paint(f64::from(i) / 30.0, play));
            spent.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let mid = median(&mut spent);
        println!("{name}: median {mid:.1} ms, worst {:.1} ms at {W}x{H}", spent[spent.len() - 1]);
    }
    Ok(())
}

/// The middle value; leaves the list sorted.
fn median(list: &mut [f64]) -> f64 {
    list.sort_by(f64::total_cmp);
    list[list.len() / 2]
}
