//! Temporary: how often 数学公式's paper comes out empty on this Windows, and after what.
use std::time::Instant;

use scenes::equation::{self, gpu::Renderer};
use scenes::play::STILL;
use scenes::{button, render};

fn main() -> Result<(), String> {
    let rounds: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(8);
    println!("processors {:?}", std::thread::available_parallelism());
    let fonts = equation::text::Fonts::load()?;
    let kept = render::open()?;
    println!("adapter {} {:?} {:?} driver {}", kept.info.name, kept.info.backend, kept.info.device_type, kept.info.driver_info);
    for (size, name) in [((1920u32, 1080u32), "1920"), ((1769, 995), "1769"), ((640, 360), "640")] {
        let s = f64::from(size.0) / 1769.3;
        let [x, y, bw, bh] = button::sample(s);
        let at = [x + 11.0 * s, y + 25.1 * s, bw, bh];
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        let gap = [at[0] - 28.0, at[1] - 30.0, at[2] + 56.0, h - at[1] + 30.0];
        let scene = equation::Equation::new(w, h, gap, at, &fonts);
        let lobby = vec![20u8; (size.0 * size.1 * 4) as usize];
        for how in ["as is", "red", "one device", "uploads first", "wait after", "both waits", "twice", "pause"] {
            if size.0 == 640 && !["as is", "red"].contains(&how) {
                continue;
            }
            if how == "red" { std::env::set_var("PROBE_RED", "1") } else { std::env::remove_var("PROBE_RED") }
            let (mut told, mut empty) = (Vec::new(), 0);
            for _ in 0..rounds {
                let chip = if how == "one device" { kept.clone() } else { render::open()? };
                chip.device.on_uncaptured_error(Box::new(|e| println!("  device error: {e}")));
                chip.device.set_device_lost_callback(|why, words| println!("  device lost: {why:?} {words}"));
                let gpu = Renderer::on(&chip, size.0, size.1, &lobby, &scene.atlas)?;
                let wait = || drop(gpu.device.poll(wgpu::PollType::Wait));
                if ["uploads first", "both waits"].contains(&how) {
                    gpu.queue.submit([]);
                    wait();
                }
                let began = Instant::now();
                gpu.set_paper(&scene.paper());
                if ["wait after", "both waits"].contains(&how) {
                    wait();
                }
                if how == "twice" {
                    gpu.set_paper(&scene.paper());
                }
                if how == "pause" {
                    std::thread::sleep(std::time::Duration::from_millis(400));
                }
                gpu.render(&scene.paint(3.9, STILL));
                let ms = began.elapsed().as_millis();
                let paper = render::read(&gpu.device, &gpu.queue, &gpu.paper);
                let n = (size.0 * size.1) as usize;
                let none = paper.chunks(4).filter(|p| p[3] == 0).count() * 100 / n;
                let red = paper.chunks(4).filter(|p| p[0] == 255 && p[1] == 0).count() * 100 / n;
                let i = ((size.1 as usize / 2) * size.0 as usize + 4) * 4;
                empty += usize::from(none > 50 || red > 50);
                told.push(format!("{none}%/{red}%r {:?} {ms}ms", &paper[i..i + 4]));
            }
            println!("{name} {how:14} empty {empty} of {rounds}: {}", told.join(" | "));
        }
    }
    Ok(())
}
