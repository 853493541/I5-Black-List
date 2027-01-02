//! 竖琴清风's own checks: the timing curves, a sprite, the marks, and what matters of whole frames drawn on the chip.

use super::acts::flight;
use super::art::Art;
use super::drift::{Kind, SLOTS};
use super::gpu::Renderer;
use super::paint::{paint, Item};
use super::score::{strum, PEAK};
use super::{sprites, Geo, FLY};
use crate::play::{Level, Play, STILL};
use std::collections::HashMap;

#[test]
fn strings_ring_in_turn_and_the_flyer_lands() {
    let s = strum(1.2);
    assert!(s[0] < s[4] && s[0] > 0.0 && s[6] > 0.0, "{s:?}");
    let s = strum(0.92);
    assert!(s[0] > 0.3 && s[2] == 0.0, "{s:?}");
    assert_eq!(flight(FLY.1 + 0.5).0, 1.0);
    let (way, wings, _) = flight(0.8);
    assert!(way > 0.0 && way < 1.0 && wings.down >= 0.0);
}

#[test]
fn a_maple_leaf_is_red_with_a_pine_shadow() {
    let leaf = sprites::maple(20.0, 30.0, 1.0, false, 7, 2.0);
    let mid = leaf.px[leaf.h / 2 * leaf.w + leaf.w / 2];
    assert!(mid[3] == 255 && mid[0] > 2 * mid[1], "{mid:?}");
}

/// Frames drawn on the chip over nothing, as over a game; None without an adapter.
struct Shot {
    art: Art,
    gpu: Renderer,
    w: usize,
    /// Let go of after the device (crate::render::one_at_a_time).
    _turn: std::sync::MutexGuard<'static, ()>,
}

/// A part of the sample lobby (1920 pixels wide): left, top, right, bottom.
type Part = [usize; 4];
/// The twelve players' pictures and names, the title, the lines under it, and the button with the room round it.
const NAMES: Part = [262, 325, 1786, 876];
const TITLE: Part = [835, 86, 1216, 200];
const LINES: Part = [765, 212, 1262, 322];
const BUTTON: Part = [614, 846, 1328, 1080];

impl Shot {
    fn new(w: u32, h: u32) -> Option<Self> {
        let turn = crate::render::one_at_a_time();
        let chip = crate::render::open().ok()?;
        let art = Art::new(Geo::sample(f64::from(w), f64::from(h)), 1.0).expect("pictures");
        let gpu = Renderer::on(&chip, w, h, &vec![0; (w * h * 4) as usize], &art).expect("renderer");
        Some(Self { art, gpu, w: w as usize, _turn: turn })
    }

    fn at(&self, t: f64, play: Play) -> Vec<u8> {
        self.gpu.render(&paint(&self.art, t, play));
        self.gpu.read()
    }

    /// The most that shows anywhere in a part, 0..255, and where in the lobby.
    fn most_in(&self, shot: &[u8], part: Part) -> (u8, usize, usize) {
        let [x0, y0, x1, y1] = part.map(|v| v * self.w / 1920);
        let row = |y: usize| {
            shot[(y * self.w + x0) * 4..(y * self.w + x1) * 4].iter().enumerate().map(move |(i, b)| (*b, x0 + i / 4, y))
        };
        let (most, x, y) = (y0..y1).flat_map(row).max().unwrap_or_default();
        (most, x * 1920 / self.w, y * 1920 / self.w)
    }
}

/// The light behind the lyre has faded out where the part of the screen it is drawn in ends, left of the first player.
#[test]
fn the_lyres_light_ends_without_an_edge() {
    let Some(shot) = Shot::new(1920, 1080) else { return };
    let part = super::flow::air_parts(&shot.art.g)[1];
    let (edge, top) = (part[2].ceil() as usize, (part[1] + 90.0 * shot.art.g.u) as usize);
    for t in [1.5, 2.7, 4.06] {
        let frame = shot.at(t, STILL);
        let light = |x: usize| {
            let at = |y: usize| u32::from(frame[(y * shot.w + x) * 4 + 1]);
            f64::from((top..top + 60).map(at).sum::<u32>()) / 60.0
        };
        let step = light(edge - 2) - light(edge + 1);
        assert!(step.abs() < 1.0, "{t}: the light drops by {step:.1} of 255 at x {edge}");
    }
}

/// How much light a frame has, 0..255 a pixel and channel.
fn light_of(shot: &[u8]) -> f64 {
    shot.chunks(4).map(|p| f64::from(u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]))).sum::<f64>()
        / (shot.len() / 4 * 3) as f64
}

/// The mean of every 240-pixel square, big enough that what only moves hardly changes it: channel by channel.
fn squares(shot: &[u8], w: usize) -> Vec<f64> {
    let across = w.div_ceil(240);
    let mut out = vec![0.0; across * (shot.len() / 4 / w).div_ceil(240) * 4];
    for (i, p) in shot.chunks(4).enumerate() {
        let k = (i / w / 240 * across + i % w / 240) * 4;
        for c in 0..4 {
            out[k + c] += f64::from(p[c]) / 57_600.0;
        }
    }
    out
}

fn play(seed: u32, level: Level) -> Play {
    Play { seed, level }
}

const SEEDS: [u32; 9] = [0, 1, 2, 77, 4242, 90_001, 20_261_230, 3_000_000_019, u32::MAX];

#[test]
fn names_title_and_button_stay_clear_at_every_size() {
    let mut wrong = Vec::new();
    for (w, h, seeds, times) in [(1920, 1080, &SEEDS[..], 8), (2560, 1440, &SEEDS[..2], 5), (1366, 768, &SEEDS[2..4], 5)] {
        let Some(shot) = Shot::new(w, h) else { return };
        for (i, &seed) in seeds.iter().enumerate() {
            for level in [Level::Full, Level::Light] {
                for k in 0..times {
                    // Other times for every seed, the climax and the moment after it always.
                    let t = match k {
                        0 => 4.06,
                        1 => 4.3,
                        _ => (f64::from(k) + 0.1 * i as f64) * 5.0 / f64::from(times),
                    };
                    let frame = shot.at(t, play(seed, level));
                    assert!(light_of(&frame) > 0.5 || t > 4.8 || t < 0.1, "{w}: nothing drawn at {t}");
                    for (what, part) in [("names", NAMES), ("title", TITLE), ("lines", LINES), ("button", BUTTON)] {
                        let most = shot.most_in(&frame, part);
                        if most.0 > 2 {
                            wrong.push(format!("{w}, seed {seed}, {level:?}, {t:.2} s: {most:?} over the {what}"));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn every_seed_is_another_play_and_the_same_one_every_time() {
    let Some(shot) = Shot::new(1920, 1080) else { return };
    for t in [1.6, 2.7, 4.2] {
        let one = shot.at(t, play(5, Level::Full));
        assert!(one == shot.at(t, play(5, Level::Full)), "seed 5 repeats at {t}");
        let two = shot.at(t, play(6, Level::Full));
        let apart = one.chunks(4).zip(two.chunks(4)).filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 24)).count();
        assert!(apart > 20_000, "seeds 5 and 6 differ in {apart} pixels at {t}");
    }
}

#[test]
fn nothing_jumps_it_peaks_with_the_tune_and_all_is_gone_at_the_end() {
    let Some(shot) = Shot::new(1920, 1080) else { return };
    for level in [Level::Full, Level::Light] {
        let mut best = (0.0, 0.0);
        let mut seen: Vec<Vec<f64>> = Vec::new();
        for i in 0..=151 {
            let t = f64::from(i) * 0.033;
            let frame = shot.at(t, play(0, level));
            let light = light_of(&frame);
            if light > best.0 {
                best = (light, t);
            }
            seen.push(squares(&frame, 1920));
        }
        let steps: Vec<Vec<f64>> =
            seen.windows(2).map(|w| w[0].iter().zip(&w[1]).map(|(a, b)| (a - b).abs()).collect()).collect();
        // A thing that pops in or out changes its square once, much more than the frames before and after do.
        let (mut most, mut pop) = ((0.0, 0.0), (0.0, 0.0));
        for (i, s) in steps.windows(3).enumerate() {
            let t = (i + 1) as f64 * 0.033;
            // The current draws itself in with one fast stroke, and the climax's gust runs round as fast.
            if (0.2..1.05).contains(&t) || (PEAK - 0.08..PEAK + 0.42).contains(&t) {
                continue;
            }
            for k in 0..s[1].len() {
                most = if s[1][k] > most.0 { (s[1][k], t) } else { most };
                let alone = s[1][k] - s[0][k].max(s[2][k]);
                pop = if alone > pop.0 { (alone, t) } else { pop };
            }
        }
        println!("{level:?}: brightest {best:?}, biggest step {most:?}, biggest pop {pop:?}");
        assert!((PEAK..PEAK + 0.3).contains(&best.1), "{level:?}: brightest at {:.2} s", best.1);
        assert!(most.0 < 24.0, "{level:?}: a square changed by {:.1} at {:.2} s", most.0, most.1);
        assert!(pop.0 < 4.0, "{level:?}: something popped, {:.1} at {:.2} s", pop.0, pop.1);
        assert!(shot.at(5.0, play(0, level)).iter().all(|b| *b == 0), "{level:?}: something left at the end");
    }
}

/// The pictures of a frame: which (and the how-manieth of it), how much shows (a leaf seen from its edge: little), and
/// where its middle is.
fn shown(art: &Art, t: f64, play: Play) -> HashMap<(usize, usize), (f64, f64, f64)> {
    let mut out = HashMap::new();
    for item in paint(art, t, play).items {
        let (Item::Pic { id, m, alpha } | Item::Lit { id, m, alpha, .. } | Item::Bird { id, m, alpha, .. }) = item else {
            continue;
        };
        let (w, h) = (art.store[id].w as f64 / 2.0, art.store[id].h as f64 / 2.0);
        // The seeds adrift share one picture: which is which cannot be told.
        if art.slots.iter().zip(&SLOTS).any(|(ids, s)| s.kind == Kind::Seed && ids[0] == id) {
            continue;
        }
        // A leaf is one thing, whichever side it shows.
        let id =
            art.hero.iter().chain(&art.slots).chain([&art.released_leaf]).find(|ids| ids[1] == id).map_or(id, |ids| ids[0]);
        let nth = (0..).find(|n| !out.contains_key(&(id, *n))).unwrap_or(0);
        let thin = m[2].hypot(m[3]) / m[0].hypot(m[1]).max(1e-9);
        out.insert((id, nth), (alpha * thin.min(1.0), m[0] * w + m[2] * h + m[4], m[1] * w + m[3] * h + m[5]));
    }
    out
}

/// Whatever the seed, every leaf, feather and bird comes and goes softly and moves without a leap.
#[test]
fn nothing_pops_in_or_out_or_leaps() {
    let art = Art::new(Geo::sample(960.0, 540.0), 1.0).expect("pictures");
    let none = (0.0, f64::NAN, f64::NAN);
    for (seed, level) in SEEDS.iter().flat_map(|s| [(*s, Level::Full), (*s, Level::Light)]) {
        let mut last = shown(&art, 0.0, play(seed, level));
        for i in 1..=152 {
            let t = f64::from(i) * 0.033;
            let now = shown(&art, t, play(seed, level));
            for key in now.keys().chain(last.keys()) {
                let (a, b) = (last.get(key).unwrap_or(&none), now.get(key).unwrap_or(&none));
                // A string sounds at once and an eye shuts at once: no pops.
                let quick = [art.string, art.aura, art.birds[1], art.birds[4], art.birds[6]].contains(&key.0);
                assert!(quick || (a.0 - b.0).abs() < 0.5, "seed {seed}, {t:.2} s: {key:?} from {a:?} to {b:?}");
                let went = (a.1 - b.1).hypot(a.2 - b.2);
                assert!(went.is_nan() || went < 24.0, "seed {seed}, {t:.2} s: {key:?} went {went:.0} from {a:?} to {b:?}");
            }
            last = now;
        }
    }
}

#[test]
fn light_draws_less_of_the_same_picture() {
    let Some(shot) = Shot::new(1920, 1080) else { return };
    for t in [1.5, 2.7, 4.1] {
        let (full, light) = (paint(&shot.art, t, STILL), paint(&shot.art, t, play(0, Level::Light)));
        assert!(light.items.len() * 3 < full.items.len() * 2, "{} of {} at {t}", light.items.len(), full.items.len());
        assert!(!full.air.light && light.air.light);
        let (a, b) = (light_of(&shot.at(t, STILL)), light_of(&shot.at(t, play(0, Level::Light))));
        assert!((b / a - 1.0).abs() < 0.25, "as bright, near enough: {a:.1} and {b:.1} at {t}");
    }
}

#[test]
fn no_picture_is_too_big_for_any_chip() {
    let art = Art::new(Geo::sample(3840.0, 2160.0), 1.0).expect("pictures");
    let biggest = art.store.iter().chain(art.beside.iter().flatten()).chain([&art.noise]).map(|p| p.w.max(p.h)).max();
    assert!(biggest <= Some(2048), "{biggest:?}");
}

/// PSNR of a picture against Python's (its PNG straight, premultiplied here), over RGBA; sizes must match.
fn psnr_vs(ours: &super::img::Pic, name: &str) -> f64 {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("lyre/mark_{name}.png"));
    let theirs = image::open(path).expect("python mark").to_rgba8();
    assert_eq!((theirs.width() as usize, theirs.height() as usize), (ours.w, ours.h), "{name}");
    let mut sq = 0f64;
    for (a, b) in ours.px.iter().zip(theirs.pixels()) {
        let alpha = f64::from(b[3]) / 255.0;
        for c in 0..4 {
            let want = if c == 3 { f64::from(b[3]) } else { (f64::from(b[c]) * alpha).round() };
            sq += (f64::from(a[c]) - want).powi(2);
        }
    }
    10.0 * (255.0f64.powi(2) / (sq / (ours.px.len() * 4) as f64).max(1e-9)).log10()
}

#[test]
fn marks_match_python() {
    use super::marks::{badge_art, card_art, lead, ring_art};
    let found = [
        ("card", psnr_vs(&card_art([100.0, 200.0, 150.0, 40.0], 1.0), "card")),
        ("ring", psnr_vs(&ring_art([500.0, 600.0, 300.0, 64.0], 1.0).1, "ring")),
        ("badge", psnr_vs(&badge_art(64.0, 64.0, 1.0), "badge")),
        ("lead0", psnr_vs(&lead(18.0, 0), "lead0")),
        ("lead1", psnr_vs(&lead(18.0, 1), "lead1")),
    ];
    for (name, psnr) in found {
        assert!(psnr >= 42.0, "{name}: {psnr:.1} dB");
    }
}
