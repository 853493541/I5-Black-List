//! What the scene must and must not do, looked for in its real frames. Skipped without an adapter or the fonts.

use super::gpu::Renderer;
use super::play_times::CLIMAX;
use super::text::Fonts;
use super::*;
use crate::button;
use crate::draw::{ease_in, ease_out, hex};
use crate::play::STILL;

struct Rig {
    scene: Equation,
    /// Where the sample lobby lies on it: its corner, and how large one of its own points is.
    lies: ([f64; 2], f64),
    gpu: Renderer,
    lobby: Vec<u8>,
    w: usize,
    /// Let go of after the device (crate::render::one_at_a_time).
    _turn: std::sync::MutexGuard<'static, ()>,
}

const LIGHT_STILL: Play = Play { level: Level::Light, ..STILL };

/// A whole 16:9 game screen as 85 real ones have it, or the previews' crop of its lobby, which ends just under the button.
#[derive(Clone, Copy, Debug)]
enum Stage {
    Screen,
    Crop,
}

impl Rig {
    fn over(scene: Equation, lies: ([f64; 2], f64), w: u32, h: u32, lobby: Vec<u8>) -> Option<Self> {
        let turn = crate::render::one_at_a_time();
        let gpu = Renderer::new(w, h, &lobby, &scene.atlas).ok()?;
        gpu.set_paper(&scene.paper());
        Some(Self { scene, lies, gpu, lobby, w: w as usize, _turn: turn })
    }

    /// Over nothing, as the app's window is.
    fn clear(w: u32, h: u32) -> Option<Self> {
        let scene = Equation::sample(f64::from(w), f64::from(h), &Fonts::load().ok()?);
        Self::over(scene, ([0.0, 0.0], f64::from(w) / 1635.0), w, h, vec![0; (w * h * 4) as usize])
    }

    /// The sample lobby as the player has it, `w` wide, or nothing in its place.
    fn stage(stage: Stage, w: u32, bare: bool) -> Option<Self> {
        // In the crop's own points: how large the stage is and where the crop lies on it.
        let (size, at) = match stage {
            Stage::Screen => ((1769.3, 995.2), [11.0, 25.1]),
            Stage::Crop => ((1635.0, 848.0), [0.0, 0.0]),
        };
        let s = f64::from(w) / size.0;
        let h = (size.1 * s).round() as u32;
        let mut lobby = image::RgbaImage::from_pixel(w, h, image::Rgba([12, 16, 23, 255]));
        if bare {
            lobby.fill(0);
        } else {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../blacklist_detect/assets/sample-lobby.jpg");
            let crop = image::open(path).expect("the sample lobby").to_rgba8();
            let (cw, ch) = ((1635.0 * s).round() as u32, (848.0 * s).round() as u32);
            let crop = image::imageops::resize(&crop, cw, ch, image::imageops::FilterType::Triangle);
            image::imageops::replace(&mut lobby, &crop, (at[0] * s).round() as i64, (at[1] * s).round() as i64);
        }
        let [x, y, bw, bh] = button::sample(s);
        let button = [x + at[0] * s, y + at[1] * s, bw, bh];
        // As the app leaves it: on the previews the gap is round the marks too (stage::geom).
        let keep = if matches!(stage, Stage::Screen) { button } else { [549.0 * s, 749.0 * s, 556.0 * s, 94.0 * s] };
        let gap = [keep[0] - 28.0, keep[1] - 30.0, keep[2] + 56.0, f64::from(h) - keep[1] + 30.0];
        let scene = Equation::new(f64::from(w), f64::from(h), gap, button, &Fonts::load().ok()?);
        Self::over(scene, (at.map(|v| v * s), s), w, h, lobby.into_raw())
    }

    /// A box given in the sample lobby's own points, on this stage.
    fn lobby(&self, [x, y, w, h]: Rect) -> Rect {
        let ([ox, oy], s) = self.lies;
        [ox + x * s, oy + y * s, w * s, h * s]
    }

    fn frame(&self, t: f64, play: Play) -> Vec<u8> {
        self.gpu.render(&self.scene.paint(t, play));
        self.gpu.read()
    }

    fn height(&self) -> usize {
        self.lobby.len() / 4 / self.w
    }
}

const STAGES: [(Stage, u32); 2] = [(Stage::Screen, 1920), (Stage::Crop, 1635)];

/// In the sample lobby's points: the twelve seats, from the first picture's frame to the last name's plate, and the
/// title's lines.
const NAMES: Rect = [228.0, 253.0, 1298.0, 438.0];
const TITLE: Rect = [656.0, 67.0, 430.0, 186.0];

/// The whole pixels of a box, left to right and top to bottom.
fn pixels([x, y, w, h]: Rect) -> impl Iterator<Item = (usize, usize)> + Clone {
    let xs = x.ceil() as usize..(x + w) as usize;
    (y.ceil() as usize..(y + h) as usize).flat_map(move |y| xs.clone().map(move |x| (x, y)))
}

/// Eight seeds, both levels by turns.
fn plays() -> impl Iterator<Item = Play> {
    [0, 1, 7, 42, 1000, 65_537, 0x1234_5678, u32::MAX].into_iter().enumerate().flat_map(|(i, seed)| {
        let levels = if i < 2 { vec![Level::Full, Level::Light] } else { vec![[Level::Full, Level::Light][i % 2]] };
        levels.into_iter().map(move |level| Play { seed, level })
    })
}

#[test]
fn the_buttons_face_stays_clear() {
    for (stage, w) in STAGES {
        let Some(rig) = Rig::stage(stage, w, false) else { return };
        for play in plays() {
            for t in [0.5, 1.0, 1.7, 3.0, 3.9, 4.1, 4.5] {
                let frame = rig.frame(t, play);
                for (x, y) in pixels(rig.scene.button) {
                    let at = (y * rig.w + x) * 4;
                    assert!(frame[at..at + 4] == rig.lobby[at..at + 4], "{stage:?}, {play:?} at {t} s, pixel {x}, {y}");
                }
            }
        }
    }
}

/// How far the letters of 准备就绪 stand out from what is round them.
fn contrast(frame: &[u8], w: usize, ready: Rect) -> f64 {
    let mut light: Vec<f64> = pixels(ready)
        .map(|(x, y)| frame[(y * w + x) * 4..][..3].iter().zip([0.3, 0.59, 0.11]).map(|(&v, k)| f64::from(v) * k).sum())
        .collect();
    light.sort_by(f64::total_cmp);
    let mean = |part: &[f64]| part.iter().sum::<f64>() / part.len() as f64;
    mean(&light[light.len() * 93 / 100..]) - mean(&light[..light.len() / 2])
}

#[test]
fn the_words_over_the_button_stay_readable() {
    for (stage, w) in STAGES {
        let Some(rig) = Rig::stage(stage, w, false) else { return };
        let ready = button::ready_line(rig.scene.button);
        let bare = contrast(&rig.lobby, rig.w, ready);
        for play in plays() {
            for t in [0.6, 1.2, 2.0, 3.0, 3.9, 4.05, 4.2, 4.5] {
                let now = contrast(&rig.frame(t, play), rig.w, ready);
                assert!(now > bare * 0.9, "{stage:?}, {play:?} at {t} s: {now:.1} of {bare:.1}");
            }
        }
    }
}

/// The sheet once had a hole round the button. Now it runs on under it and beside it, as even as elsewhere at its height.
#[test]
fn the_sheet_covers_the_whole_bottom() {
    for (stage, w) in STAGES {
        let Some(rig) = Rig::stage(stage, w, true) else { return };
        let (u, h, [bx, by, bw, bh]) = (rig.scene.u, rig.height(), rig.scene.button);
        for play in plays() {
            for t in [0.8, 1.5, 3.0, 3.9, 4.2] {
                let frame = rig.frame(t, play);
                // How much of the lobby the sheet hides, and how much light is on it, in a column of a strip.
                let mean = |x: f64, top: f64, low: f64, c: fn(&[u8]) -> f64| {
                    let all: Vec<f64> =
                        pixels([x, top, 24.0 * u, low - top]).map(|(x, y)| c(&frame[(y * rig.w + x) * 4..][..4])).collect();
                    all.iter().sum::<f64>() / all.len() as f64
                };
                let cover: fn(&[u8]) -> f64 = |p| f64::from(p[3]);
                let light: fn(&[u8]) -> f64 = |p| f64::from(p[1]) + f64::from(p[2]);
                let columns: Vec<f64> =
                    (0..).map(|i| f64::from(i) * 24.0 * u).take_while(|x| x + 24.0 * u < f64::from(w)).collect();
                // Under the button from left to right, then beside it at its own height, up to its edge.
                let under = (by + bh + 4.0 * u, h as f64);
                let clear = |x: &&f64| **x + 24.0 * u < bx - 4.0 * u || **x > bx + bw + 4.0 * u;
                let near = |x: &&f64| **x > bx - 260.0 * u && **x < bx + bw + 260.0 * u;
                let beside: Vec<f64> = columns.iter().filter(clear).filter(near).copied().collect();
                for (what, xs, (top, low)) in [("under", &columns, under), ("beside", &beside, (by + 0.3 * bh, by + bh))] {
                    for (kind, of, least) in [("cover", cover, 0.8), ("light", light, 0.45)] {
                        let all: Vec<f64> = xs.iter().map(|&x| mean(x, top, low, of)).collect();
                        let mut sorted = all.clone();
                        sorted.sort_by(f64::total_cmp);
                        let (dark, middle) = (sorted[0], sorted[sorted.len() / 2]);
                        let at = xs[all.iter().position(|&v| v == dark).unwrap_or(0)];
                        assert!(
                            dark > middle * least && middle > 3.0,
                            "{stage:?}, {play:?} at {t} s, {what} the button: {kind} {dark:.0} of {middle:.0} at x {at:.0}"
                        );
                    }
                }
            }
        }
    }
}

/// The wash that lay over the lobby before the scene was reworked, at a pixel of w x h, its graph lines on whole pixels:
/// otherwise straight from the old code. Its strong ones were two pixels wide on a player's screen.
fn old_wash([x, y]: [f64; 2], (w, h): (f64, f64)) -> [f64; 4] {
    let u = (w / DESIGN[0]).min(h / DESIGN[1]);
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
        let (alpha, wide) = if n % 5.0 == 0.0 { (0.2, (1.1 * u).ceil()) } else { (0.085, 0.8 * u) };
        let solid = wide.round().max(1.0);
        let middle = (n * 22.0 * u - solid / 2.0 + 0.5).floor() + solid / 2.0;
        let cover = if (at - middle).abs() < solid / 2.0 { wide / solid } else { 0.0 };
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
    for (stage, w) in STAGES {
        let Some(rig) = Rig::stage(stage, w, false) else { return };
        let size = (f64::from(w), rig.height() as f64);
        // On a whole screen the scene has always kept off from a little under the first pictures' upper edge.
        let top = 0.297 * size.1;
        let spots: Vec<(usize, usize)> = [NAMES, TITLE]
            .map(|r| rig.lobby(r))
            .into_iter()
            .flat_map(pixels)
            .filter(|&(x, y)| (x as f64) < 0.668 * size.0 || y as f64 > top)
            .collect();
        let wash: Vec<[f64; 4]> = spots.iter().map(|&(x, y)| old_wash([x as f64 + 0.5, y as f64 + 0.5], size)).collect();
        for play in plays() {
            for t in [0.3, 1.1, 2.4, 3.9, 4.1, 4.6] {
                let frame = rig.frame(t, play);
                let k = win(t, 0.0, 0.3) * ease_out(win(t, 0.0, 0.8)) * (1.0 - ease_in(win(t, 4.3, 5.0)));
                for (&(x, y), old) in spots.iter().zip(&wash) {
                    let at = (y * rig.w + x) * 4;
                    for c in 0..3 {
                        let was = f64::from(rig.lobby[at + c]);
                        let before = (old[c] * k * 255.0 - was * old[3] * k).abs();
                        let now = (f64::from(frame[at + c]) - was).abs();
                        assert!(now <= before + 2.5, "{stage:?}, {play:?} at {t} s, pixel {x}, {y}: {now} over {before}");
                    }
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
        // The scene is a calm one: a soft peak, over the writing before it and the crumbling after it.
        for (i, over) in [(15, 1.1), (30, 1.02), (44, 1.02)] {
            assert!(bright[39] as f64 > bright[i] as f64 * over, "{play:?}: no peak over {:.1} s, {bright:?}", i as f64 * 0.1);
        }
        assert!(rig.frame(5.0, play).iter().all(|&v| v == 0), "{play:?}: something left at 5 s");
        let last = rig.frame(4.99, play).into_iter().max();
        assert!(last <= Some(16), "{play:?}: cut off at the end, {last:?}");
    }
}

/// The scene without its drawings (the sheet and the light on it), as means over blocks of 26 px.
fn bare_sheet(rig: &Rig, t: f64, play: Play) -> (Vec<f64>, usize, usize) {
    let mut frame = rig.scene.paint(t, play);
    frame.prims.retain(|p| p.kind[0] == prim::LIGHT);
    rig.gpu.render(&frame);
    let (across, down) = (rig.w / 26, rig.height() / 26);
    let mut out = vec![0.0; across * down];
    for (i, p) in rig.gpu.read().chunks(4).enumerate().filter(|(i, _)| i % rig.w < across * 26 && i / rig.w < down * 26) {
        out[i / rig.w / 26 * across + i % rig.w / 26] += p[..3].iter().map(|&v| f64::from(v)).sum::<f64>() / 3.0 / 676.0;
    }
    (out, across, down)
}

#[test]
fn no_edge_shows_where_the_sheet_and_its_light_stop() {
    for (stage, w) in STAGES {
        let Some(rig) = Rig::stage(stage, w, true) else { return };
        let [bx, by, bw, bh] = rig.scene.button;
        for seed in [0, 7, 42] {
            for t in [0.8, 1.5, CLIMAX, 4.15] {
                let play = Play { seed, ..STILL };
                let (e, across, down) = bare_sheet(&rig, t, play);
                // Over every row and column of blocks, five of them side by side, so the sheet's own grain and lines even out.
                for (step, along) in [(1, across), (across, 1)] {
                    for (x, y) in (1..across - 1).flat_map(|x| (1..down - 1).map(move |y| (x, y))) {
                        let i = y * across + x;
                        let end = if along == 1 { x + 4 < across - 1 } else { y + 4 < down - 1 };
                        // The button's own edge shows, and is meant to.
                        let [px, py] = [x as f64 * 26.0 + 13.0, y as f64 * 26.0 + 13.0];
                        let far = if along == 1 { [130.0, 26.0] } else { [26.0, 130.0] };
                        let across_it = px + far[0] > bx - 30.0 && px < bx + bw + 30.0;
                        let button = across_it && py + far[1] > by - 30.0 && py < by + bh + 30.0;
                        if !end || button {
                            continue;
                        }
                        // How far the slope turns within a block: a soft fade hardly, an edge by its whole height.
                        let turn =
                            (0..5).map(|k| i + k * along).map(|i| e[i + step] - 2.0 * e[i] + e[i - step]).sum::<f64>() / 5.0;
                        assert!(turn.abs() < 10.0, "{stage:?}, seed {seed} at {t} s: it turns by {turn:.1}/255 at {px}, {py}");
                    }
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

/// A letter's box, symbol or formula, and whether two of them touch.
type Box4 = [f64; 4];

fn touch(a: Box4, b: Box4) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

#[test]
fn the_symbols_never_come_over_each_other_or_a_formula() {
    let Ok(fonts) = Fonts::load() else { return };
    for (w, h) in [(1920.0, 1080.0), (1635.0, 848.0), (1366.0, 768.0)] {
        let scene = Equation::sample(w, h, &fonts);
        let formulas: Vec<Box4> = scene.formulas.iter().chain([&scene.readout.name]).map(|f| f.bbox).collect();
        let formulas: Vec<Box4> = formulas.iter().map(|b| [b[0], b[1], b[0] + b[2], b[1] + b[3]]).collect();
        for seed in (0..400).chain([0x1234_5678, u32::MAX]) {
            let mut most = 0;
            for i in 2..50 {
                let t = f64::from(i) * 0.1;
                let frame = scene.paint(t, Play { seed, ..STILL });
                let symbols: Vec<Box4> = (frame.prims.iter())
                    .filter(|p| p.kind[0] == prim::SYMBOL)
                    .map(|p| {
                        let picture = scene.symbols.iter().find(|s| [s.tile.x as f32, s.tile.y as f32] == [p.s1[0], p.s1[1]]);
                        let half = picture.expect("one of the nine").half.map(|h| h * f64::from(p.s0[2] / p.s1[2]));
                        let middle = [0, 1].map(|i| f64::from(p.s0[i] + p.s0[i + 2] / 2.0));
                        [middle[0] - half[0], middle[1] - half[1], middle[0] + half[0], middle[1] + half[1]]
                    })
                    .collect();
                most = most.max(symbols.len());
                for (i, &a) in symbols.iter().enumerate() {
                    assert!(!symbols[..i].iter().any(|&b| touch(a, b)), "{w}x{h}, seed {seed} at {t:.1} s: two symbols at {a:?}");
                    assert!(!formulas.iter().any(|&b| touch(a, b)), "{w}x{h}, seed {seed} at {t:.1} s: on a formula at {a:?}");
                }
            }
            assert!(most >= 10, "{w}x{h}, seed {seed}: only {most} symbols at once");
        }
    }
}

#[test]
fn light_draws_less_and_is_still_all_there() {
    let Ok(fonts) = Fonts::load() else { return };
    let scene = Equation::sample(1920.0, 1080.0, &fonts);
    let area = |f: &Frame| f.prims.iter().map(|p| f64::from((p.bbox[2] - p.bbox[0]) * (p.bbox[3] - p.bbox[1]))).sum::<f64>();
    let count = |f: &Frame, kind: u32| f.prims.iter().filter(|p| p.kind[0] == kind).count();
    // While the heart is traced Light leaves out only dust and symbols (it filled 0.974 and 0.968 of Full's pixels when this
    // was written), then the heart's light on the paper too (0.687, 0.684 and 0.684).
    for (t, most) in [(1.0, 0.985), (2.0, 0.985), (3.0, 0.72), (3.9, 0.72), (4.4, 0.72)] {
        let (full, light) = (scene.paint(t, STILL), scene.paint(t, LIGHT_STILL));
        assert!(light.prims.len() * 10 < full.prims.len() * 8, "{t} s: {} of {} shapes", light.prims.len(), full.prims.len());
        let share = area(&light) / area(&full);
        assert!(share < most, "{t} s: it fills {share:.3} of Full's pixels");
        for kind in [prim::WRITE, prim::TRACE, prim::GLASS] {
            assert_eq!(count(&light, kind), count(&full, kind), "{t} s: the drawings themselves stay");
        }
        assert!(count(&light, prim::LIGHT) == 0 && count(&light, prim::SYMBOL) > 0);
    }
}

#[test]
fn other_screens_draw_it_too() {
    for (w, h) in [(2560, 1440), (1366, 768)] {
        let Some(rig) = Rig::clear(w, h) else { return };
        let frame = rig.frame(CLIMAX, STILL);
        let at = |x: f64, y: f64| (y as usize * rig.w + x as usize) * 4;
        let [x, y] = rig.scene.heart.middle;
        assert!(frame[at(x, y)] > 50, "the heart is filled at {w}x{h}: {}", frame[at(x, y)]);
        let b = rig.scene.button;
        assert!(frame[at(b[0] + b[2] / 2.0, b[1] + b[3] / 2.0)..][..4].iter().all(|&v| v == 0));
        let lit = frame.chunks(4).filter(|p| p[2] > 40).count();
        assert!(lit > frame.len() / 4 / 20, "{lit} pixels lit at {w}x{h}");
    }
    let Ok(fonts) = Fonts::load() else { return };
    let big = Equation::sample(3840.0, 2160.0, &fonts).atlas;
    assert!(big.width <= 2048 && big.height <= 2048, "{}x{}", big.width, big.height);
}

#[test]
fn the_readout_goes_with_the_circles() {
    let Ok(fonts) = Fonts::load() else { return };
    let scene = Equation::sample(1920.0, 1080.0, &fonts);
    let [x, y, w, h] = scene.readout.name.bbox;
    for play in plays() {
        let near = |p: &prim::Prim| {
            let [px, py] = [f64::from(p.bbox[0] + p.bbox[2]) / 2.0, f64::from(p.bbox[1] + p.bbox[3]) / 2.0];
            p.kind[0] == prim::WRITE && px > x && px < x + w * 4.0 && py > y - h && py < y + 2.0 * h
        };
        assert!(scene.paint(2.2, play).prims.iter().any(near), "{play:?}: t = is there while the heart is traced");
        assert!(!scene.paint(3.0, play).prims.iter().any(near), "{play:?}: t = is still there");
        assert!(times(play.seed)[NAME].3 < 3.0, "{play:?}: its dust is still there");
    }
}
