//! What the scene must and must not do, looked for in its real frames. Skipped without an adapter or the fonts.

use super::gpu::Renderer;
use super::play_times::CLIMAX;
use super::text::Fonts;
use super::*;
use crate::draw::{ease_in, ease_out, hex};
use crate::play::STILL;

struct Rig {
    scene: Equation,
    gpu: Renderer,
    lobby: Vec<u8>,
    w: usize,
    /// Let go of after the device (crate::render::one_at_a_time).
    _turn: std::sync::MutexGuard<'static, ()>,
}

const LIGHT_STILL: Play = Play { level: Level::Light, ..STILL };

impl Rig {
    fn over(w: u32, h: u32, lobby: Vec<u8>) -> Option<Self> {
        let scene = Equation::sample(f64::from(w), f64::from(h), &Fonts::load().ok()?);
        let turn = crate::render::one_at_a_time();
        let gpu = Renderer::new(w, h, &lobby, &scene.atlas).ok()?;
        gpu.set_paper(&scene.paper());
        Some(Self { scene, gpu, lobby, w: w as usize, _turn: turn })
    }

    /// Over nothing, as the app's window is.
    fn clear(w: u32, h: u32) -> Option<Self> {
        Self::over(w, h, vec![0; (w * h * 4) as usize])
    }

    /// Over the sample lobby, 1920x1080.
    fn lobby() -> Option<Self> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("spike/lobby_1920.png");
        Self::over(1920, 1080, image::open(path).expect("the sample lobby").to_rgba8().into_raw())
    }

    fn frame(&self, t: f64, play: Play) -> Vec<u8> {
        self.gpu.render(&self.scene.paint(t, play));
        self.gpu.read()
    }
}

/// Eight seeds, both levels by turns.
fn plays() -> impl Iterator<Item = Play> {
    [0, 1, 7, 42, 1000, 65_537, 0x1234_5678, u32::MAX].into_iter().enumerate().flat_map(|(i, seed)| {
        let levels = if i < 2 { vec![Level::Full, Level::Light] } else { vec![[Level::Full, Level::Light][i % 2]] };
        levels.into_iter().map(move |level| Play { seed, level })
    })
}

#[test]
fn the_button_stays_clear() {
    let Some(rig) = Rig::lobby() else { return };
    let gap = rig.scene.gap;
    for play in plays() {
        for t in [0.5, 1.7, 3.0, 3.9, 4.5] {
            let frame = rig.frame(t, play);
            for y in gap[1].ceil() as usize..1080 {
                let row = (y * rig.w + gap[0].ceil() as usize) * 4..(y * rig.w + (gap[0] + gap[2]) as usize) * 4;
                assert!(frame[row.clone()] == rig.lobby[row], "{play:?} at {t} s, row {y}");
            }
        }
    }
}

/// The wash that lay over the lobby before the scene was reworked, at a pixel of 1920x1080: straight from the old code.
fn old_wash(x: f64, y: f64) -> [f64; 4] {
    let (w, h, u) = (1920.0, 1080.0, 1920.0 / DESIGN[0]);
    let mut out = [0.0f64; 4];
    let mut over = |color: [f64; 4]| out = std::array::from_fn(|i| color[i] + out[i] * (1.0 - color[3]));
    let tint = |c: &str, a: f64| hex(c).map(f64::from).iter().map(|v| v * a).chain([a]).collect::<Vec<_>>();
    let ramp = |k: f64, a: f64, at: f64, b: f64| -> [f64; 4] {
        let (deep, navy, k) = (tint(DEEP, a), tint(NAVY, b), k.clamp(0.0, 1.0));
        std::array::from_fn(|i| {
            if k < at {
                deep[i] + (navy[i] - deep[i]) * k / at
            } else {
                navy[i] * (1.0 - (k - at) / (1.0 - at))
            }
        })
    };
    let side = 215.0 * u;
    over(ramp(y / (h * 0.34), 0.84, 0.5, 0.42));
    for far in [x / side, (w - x) / side, (h - y) / (side * 0.8)] {
        over(ramp(far, 0.78, 0.45, 0.4));
    }
    let oval = 1.0 - ((1.0 - ((x / w - 0.535) / 0.6).hypot((y / h - 0.565) / 0.5)) / 0.38).clamp(0.0, 1.0);
    for at in [x, y] {
        let n = (at / (22.0 * u)).round();
        let (alpha, half) = if n % 5.0 == 0.0 { (0.2, 0.55 * u) } else { (0.085, 0.4 * u) };
        let d = (at - n * 22.0 * u).abs();
        let cover = if half < 0.5 { (1.0 - d).clamp(0.0, 1.0) * half * 2.0 } else { (half + 0.5 - d).clamp(0.0, 1.0) };
        let line = tint(CHALK, alpha * cover * oval);
        over(std::array::from_fn(|i| line[i]));
    }
    for (cx, cy, r) in [(0.873, 0.17, 300.0), (0.1, 0.14, 240.0)] {
        let d = (x - w * cx).hypot(y - h * cy) / (r * u);
        let a = if d < 0.35 { 0.32 * (1.0 - 0.65 * d / 0.35) } else { 0.112 * ((1.0 - d) / 0.65).max(0.0) };
        let blue = tint("#2d6fa8", a);
        over(std::array::from_fn(|i| blue[i]));
    }
    out
}

#[test]
fn the_names_pictures_and_title_are_covered_no_more_than_before() {
    let Some(rig) = Rig::lobby() else { return };
    // The twelve seats of the sample lobby, from the first picture's frame to the last name's plate, and the title's lines.
    let areas = [(268..1792usize, 322..880usize), (770..1275, 85..322)];
    let pixels: Vec<(usize, usize)> =
        areas.into_iter().flat_map(|(xs, ys)| ys.flat_map(move |y| xs.clone().map(move |x| (x, y)))).collect();
    let wash: Vec<[f64; 4]> = pixels.iter().map(|&(x, y)| old_wash(x as f64 + 0.5, y as f64 + 0.5)).collect();
    for play in plays() {
        for t in [0.3, 1.1, 2.4, 3.9, 4.6] {
            let frame = rig.frame(t, play);
            let k = win(t, 0.0, 0.3) * ease_out(win(t, 0.0, 0.8)) * (1.0 - ease_in(win(t, 4.3, 5.0)));
            for (&(x, y), old) in pixels.iter().zip(&wash) {
                let at = (y * rig.w + x) * 4;
                for c in 0..3 {
                    let was = f64::from(rig.lobby[at + c]);
                    let before = (old[c] * k * 255.0 - was * old[3] * k).abs();
                    let now = (f64::from(frame[at + c]) - was).abs();
                    assert!(now <= before + 2.5, "{play:?} at {t} s, pixel {x}, {y}: {now} over {before}");
                }
            }
        }
    }
}

#[test]
fn every_play_is_its_own_and_a_seed_repeats() {
    let Some(rig) = Rig::clear(1280, 720) else { return };
    for t in [1.8, 3.0] {
        let play = Play { seed: 7, ..STILL };
        let (still, seven) = (rig.frame(t, STILL), rig.frame(t, play));
        let changed = still.chunks(4).zip(seven.chunks(4)).filter(|(a, b)| (0..4).any(|c| a[c].abs_diff(b[c]) > 12)).count();
        assert!(changed > 1500, "{changed} pixels differ at {t} s");
        assert!(seven == rig.frame(t, play), "seed 7 came out differently at {t} s");
    }
    // A new scene, as the app makes one for every play, draws the same.
    let first = rig.frame(3.0, STILL);
    drop(rig);
    let Some(again) = Rig::clear(1280, 720) else { return };
    assert!(first == again.frame(3.0, STILL));
}

#[test]
fn it_is_brightest_at_the_climax_and_gone_at_the_end() {
    let Some(rig) = Rig::clear(1280, 720) else { return };
    // The heart's corner of the screen.
    let corner =
        |f: Vec<u8>| (0..220 * 380).map(move |i| (i / 380 * 1280 + 900 + i % 380) * 4).map(move |i| [f[i], f[i + 1], f[i + 2]]);
    for play in [STILL, LIGHT_STILL, Play { seed: 42, ..STILL }] {
        let light = |t: f64| corner(rig.frame(t, play)).map(|p| p.iter().map(|&v| u64::from(v)).sum::<u64>()).sum::<u64>();
        let bright: Vec<u64> = (0..50).map(|i| light(f64::from(i) * 0.1)).collect();
        let top = (0..50).max_by_key(|&i| bright[i]).unwrap_or(0) as f64 * 0.1;
        assert!((top - CLIMAX).abs() < 0.11, "{play:?}: brightest at {top:.1} s, {bright:?}");
        // A real peak: well over the tracing before it and the crumbling after it.
        for (i, over) in [(15, 1.35), (30, 1.25), (35, 1.2), (44, 1.2)] {
            assert!(bright[39] as f64 > bright[i] as f64 * over, "{play:?}: no peak over {:.1} s, {bright:?}", i as f64 * 0.1);
        }
        assert!(rig.frame(5.0, play).iter().all(|&v| v == 0), "{play:?}: something left at 5 s");
        let last = rig.frame(4.99, play).into_iter().max();
        assert!(last <= Some(16), "{play:?}: cut off at the end, {last:?}");
    }
}

/// What the scene adds to the old wash without its drawings (paper, light, haze), as means
/// over 26 px blocks of a 1920x1080 frame.
fn extras(rig: &Rig, old: &[f64], t: f64, play: Play) -> Vec<f64> {
    let mut frame = rig.scene.paint(t, play);
    frame.prims.retain(|p| p.kind[0] == LIGHT || p.kind[0] == HAZE);
    rig.gpu.render(&frame);
    let light: Vec<f64> = rig.gpu.read().chunks(4).map(|p| p[..3].iter().map(|&v| f64::from(v)).sum::<f64>() / 3.0).collect();
    blocks(&light).iter().zip(old).map(|(new, old)| new - old * play_times::paper(t)).collect()
}

fn blocks(light: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; 73 * 41];
    for (i, v) in light.iter().enumerate().filter(|(i, _)| i % 1920 < 73 * 26 && i / 1920 < 41 * 26) {
        out[i / 1920 / 26 * 73 + i % 1920 / 26] += v / 676.0;
    }
    out
}

#[test]
fn no_edge_shows_where_the_light_and_haze_stop() {
    let Some(rig) = Rig::clear(1920, 1080) else { return };
    let wash = |i: usize| old_wash((i % 1920) as f64 + 0.5, (i / 1920) as f64 + 0.5)[..3].iter().sum::<f64>() * 85.0;
    let old = blocks(&(0..1920 * 1080).map(wash).collect::<Vec<_>>());
    let gap = rig.scene.gap;
    for seed in [0, 7, 42] {
        for t in [1.5, CLIMAX] {
            let e = extras(&rig, &old, t, Play { seed, ..STILL });
            // Across every row and column of blocks, five of them side by side, so the sheet's own grain evens out.
            for (across, along) in [(1usize, 73usize), (73, 1)] {
                for (x, y) in (1..72).flat_map(|x| (1..40).map(move |y| (x, y))) {
                    let i = y * 73 + x;
                    let end = if along == 1 { x + 4 < 72 } else { y + 4 < 40 };
                    // The hole over the button always had its own soft edge; the heart covers the middle of its light.
                    let [px, py] = [x as f64 * 26.0 + 13.0, y as f64 * 26.0 + 13.0];
                    let hole = px + 180.0 > gap[0] && px - 80.0 < gap[0] + gap[2] && py + 180.0 > gap[1];
                    let heart = (px - rig.scene.heart.middle[0]).abs() < 170.0 && py < 250.0;
                    if !end || hole || heart {
                        continue;
                    }
                    // How far the slope turns within a block: a soft fade hardly, an edge by its whole height.
                    let turn =
                        (0..5).map(|k| i + k * along).map(|i| e[i + across] - 2.0 * e[i] + e[i - across]).sum::<f64>() / 5.0;
                    assert!(turn.abs() < 10.0, "seed {seed} at {t} s: the light turns by {turn:.1}/255 at {px}, {py}");
                }
            }
        }
    }
}

/// The largest change of any 40x40 block's mean from one 33 ms frame to the next.
fn largest_jump(rig: &Rig, play: Play) -> (f64, f64) {
    let h = rig.lobby.len() / 4 / rig.w;
    let blocks = |frame: Vec<u8>| {
        let mut out = vec![0.0; (rig.w / 40) * (h / 40)];
        for (i, p) in frame.chunks(4).enumerate() {
            out[(i / rig.w / 40) * (rig.w / 40) + i % rig.w / 40] += p[..3].iter().map(|&v| f64::from(v)).sum::<f64>() / 4800.0;
        }
        out
    };
    let mut last = blocks(rig.frame(0.0, play));
    let mut most = (0.0, 0.0);
    for i in 1..=152 {
        let t = f64::from(i) * 0.033;
        let now = blocks(rig.frame(t, play));
        let jump = last.iter().zip(&now).map(|(a, b): (&f64, &f64)| (a - b).abs()).fold(0.0, f64::max);
        if jump > most.0 {
            most = (jump, t);
        }
        last = now;
    }
    most
}

#[test]
fn nothing_pops_in_or_out() {
    let Some(rig) = Rig::clear(1280, 720) else { return };
    for play in [STILL, Play { seed: 9, level: Level::Light }] {
        let (jump, t) = largest_jump(&rig, play);
        assert!(jump < 32.0, "{play:?}: a block changes by {jump:.1}/255 at {t:.2} s");
    }
}

#[test]
fn light_draws_less_and_is_still_all_there() {
    let Ok(fonts) = Fonts::load() else { return };
    let scene = Equation::sample(1920.0, 1080.0, &fonts);
    let area = |f: &Frame| f.prims.iter().map(|p| f64::from((p.bbox[2] - p.bbox[0]) * (p.bbox[3] - p.bbox[1]))).sum::<f64>();
    let count = |f: &Frame, kind: u32| f.prims.iter().filter(|p| p.kind[0] == kind).count();
    for t in [1.0, 2.0, 3.0, 3.9, 4.4] {
        let (full, light) = (scene.paint(t, STILL), scene.paint(t, LIGHT_STILL));
        assert!(light.prims.len() * 10 < full.prims.len() * 8, "{t} s: {} of {} shapes", light.prims.len(), full.prims.len());
        assert!(area(&light) < area(&full) * 0.7, "{t} s: {} of {} pixels", area(&light), area(&full));
        for kind in [prim::WRITE, prim::TRACE, prim::GLASS] {
            assert_eq!(count(&light, kind), count(&full, kind), "{t} s: the drawings themselves stay");
        }
        assert!(count(&light, HAZE) + count(&light, LIGHT) == 0 && count(&light, prim::SYMBOL) > 0);
    }
}

#[test]
fn other_screens_draw_it_too() {
    for (w, h) in [(2560, 1440), (1366, 768)] {
        let Some(rig) = Rig::clear(w, h) else { return };
        let frame = rig.frame(CLIMAX, STILL);
        let at = |x: f64, y: f64| (y as usize * rig.w + x as usize) * 4;
        let [x, y] = rig.scene.heart.middle;
        assert!(frame[at(x, y)] > 200, "the heart is lit at {w}x{h}");
        let gap = rig.scene.gap;
        assert!(frame[at(gap[0] + gap[2] / 2.0, gap[1] + gap[3] / 2.0)..][..4].iter().all(|&v| v == 0));
        let lit = frame.chunks(4).filter(|p| p[2] > 40).count();
        assert!(lit > frame.len() / 4 / 20, "{lit} pixels lit at {w}x{h}");
    }
    let Ok(fonts) = Fonts::load() else { return };
    let big = Equation::sample(3840.0, 2160.0, &fonts).atlas;
    assert!(big.width <= 2048 && big.height <= 2048, "{}x{}", big.width, big.height);
}

#[test]
fn the_readout_is_gone_before_the_climax() {
    let Ok(fonts) = Fonts::load() else { return };
    let scene = Equation::sample(1920.0, 1080.0, &fonts);
    let [x, y, w, h] = scene.readout.name.bbox;
    for play in plays() {
        let near = |p: &prim::Prim| {
            let [px, py] = [f64::from(p.bbox[0] + p.bbox[2]) / 2.0, f64::from(p.bbox[1] + p.bbox[3]) / 2.0];
            p.kind[0] == prim::WRITE && px > x && px < x + w * 4.0 && py > y - h && py < y + 2.0 * h
        };
        assert!(scene.paint(3.0, play).prims.iter().any(near), "{play:?}: t = is there while the heart is traced");
        assert!(!scene.paint(3.75, play).prims.iter().any(near), "{play:?}: t = is still there");
        assert!(times(play.seed)[NAME].3 < 3.75, "{play:?}: its dust is still there");
    }
}
