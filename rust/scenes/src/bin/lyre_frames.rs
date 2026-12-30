//! 竖琴清风's frames drawn with wgpu at 1920x1080 over the sample lobby (spike/lobby_1920.png, made-up names).
//!
//! Run from rust/: cargo run --release -p scenes --bin lyre_frames [folder [seconds ...]]
//! Writes still_t<t>.png (the scene as its pictures show it), seed_t<t>.png (another play) and light_t<t>.png (for a PC
//! that cannot keep up) into the folder (lyre/ when none is given), and prints how long the pictures took to make and
//! the median frame over the whole scene, Full and Light.

use std::path::{Path, PathBuf};
use std::time::Instant;

use image::RgbaImage;
use scenes::lyre::art::Art;
use scenes::lyre::gpu::Renderer;
use scenes::lyre::paint::paint;
use scenes::lyre::{Geo, DURATION};
use scenes::play::{Level, Play, STILL};

const W: u32 = 1920;
const H: u32 = 1080;
const TIMES: [f64; 5] = [0.5, 1.5, 2.7, 4.05, 4.7];

fn main() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::args().nth(1).map_or_else(|| root.join("lyre"), PathBuf::from);
    let lobby = image::open(root.join("spike/lobby_1920.png")).map_err(|e| e.to_string())?.to_rgba8();
    let start = Instant::now();
    let art = Art::new(Geo::sample(f64::from(W), f64::from(H)), 1.0)?;
    println!("pictures made in {:.0} ms", start.elapsed().as_secs_f64() * 1000.0);
    let gpu = Renderer::new(W, H, lobby.as_raw(), &art)?;
    println!("adapter: {}", gpu.adapter);
    let light = Play { level: Level::Light, ..STILL };
    let other = Play { seed: 20_261_230, ..STILL };
    let asked: Vec<f64> = std::env::args().skip(2).filter_map(|a| a.parse().ok()).collect();
    let times = if asked.is_empty() { TIMES.to_vec() } else { asked };
    for (name, play) in [("still", STILL), ("seed", other), ("light", light)] {
        for &t in &times {
            gpu.render(&paint(&art, t, play));
            let shot = RgbaImage::from_raw(W, H, gpu.read()).ok_or("short read")?;
            shot.save(dir.join(format!("{name}_t{t}.png"))).map_err(|e| e.to_string())?;
        }
    }
    for (name, play) in [("Full", STILL), ("Light", light)] {
        let mut spent: Vec<f64> = (0..=(DURATION * 30.0) as u32)
            .map(|i| {
                let start = Instant::now();
                gpu.render(&paint(&art, f64::from(i) / 30.0, play));
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        spent.sort_by(f64::total_cmp);
        println!(
            "{name} frame (build + draw + wait): median {:.1} ms, worst {:.1} ms",
            spent[spent.len() / 2],
            spent[spent.len() - 1]
        );
    }
    Ok(())
}
