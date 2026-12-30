//! What the light over 数学公式's and 竖琴清风's marks must keep to, each mark drawn with it and without.

use overlay::canvas::Canvas;
use overlay::paint::RectF;
use overlay::{CheckResult, Extras, Look, MarkHook, Moment, Seat, SeatKind, Style};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use super::{luminance, Passes};
use crate::draw::hex;

const FRAME: f64 = 0.033;
const RATIO: f64 = 1.5;
const COVER: RectF = RectF { x: 9.0, y: 9.0, w: 206.0, h: 57.0 };
const BADGE: RectF = RectF { x: 9.0, y: 9.0, w: 40.0, h: 40.0 };

/// A scene's marks as the overlay gets them (`lit`), the same without the light (`bare`), its passes, and the
/// room round the card's names.
pub struct Marks {
    pub lit: Look,
    pub bare: Look,
    pub passes: Passes,
    pub pad: [f64; 4],
}

fn hook(look: &Look) -> &dyn MarkHook {
    look.marks.as_deref().expect("the scene draws its marks")
}

fn card_rect(look: &Look) -> RectF {
    RectF::new(0.0, 0.0, 170.0, 57.0 + hook(look).card_top().unwrap_or(0) as f32)
}

fn draw(look: &Look, what: &str, t: f64) -> Canvas {
    let (hook, t) = (hook(look), t as f32);
    let (mut c, drawn);
    match what {
        "ring" => {
            c = Canvas::new(224, 75, RATIO as f32);
            drawn = hook.ring(&mut c, COVER, t);
        }
        "badge" => {
            c = Canvas::new(58, 58, RATIO as f32);
            drawn = hook.badge(&mut c, BADGE, t);
        }
        _ => {
            let r = card_rect(look);
            c = Canvas::new(r.w as i32, r.h as i32, RATIO as f32);
            drawn = hook.card(&mut c, r, t);
        }
    }
    assert!(drawn);
    c
}

const ALL: [&str; 3] = ["ring", "badge", "card"];

impl Marks {
    /// The first pass and a calm one, frame by frame.
    fn frames(&self) -> Vec<f64> {
        let first = self.passes.beats[0];
        let calm = self.passes.beats[self.passes.beats.len() - 1] + self.passes.every;
        let run = |from: f64, take: f64| (0..(take / FRAME) as usize + 3).map(move |i| from - FRAME + i as f64 * FRAME);
        run(first, self.passes.take).chain(run(calm, self.passes.calm)).collect()
    }

    fn lit_at(&self, what: &str, t: f64) -> bool {
        draw(&self.lit, what, t).pixmap.data() != draw(&self.bare, what, t).pixmap.data()
    }

    pub fn passes_on_time(&self) {
        let Passes { beats, take, calm, every } = self.passes;
        let last = beats[beats.len() - 1];
        // Each start, and how long its light is there; the last one after ten minutes.
        let starts = beats.iter().map(|&b| (b, take)).chain([1.0, 2.0, 100.0].map(|k| (last + k * every, calm)));
        for (start, long) in starts {
            for what in ALL {
                assert!(!self.lit_at(what, start - 0.03), "{what}: still before {start}");
                assert!(self.lit_at(what, start + 0.2), "{what}: the light comes at {start}");
                assert!(!self.lit_at(what, start + long + 0.01), "{what}: still again after {start}");
            }
        }
        assert!(ALL.iter().all(|what| !self.lit_at(what, 0.0) && !self.lit_at(what, last + every - 1.0)));
    }

    pub fn runs_across(&self) {
        for what in ALL {
            let middle = |t: f64| {
                let (lit, bare) = (draw(&self.lit, what, t).pixmap, draw(&self.bare, what, t).pixmap);
                let (mut sum, mut at) = (0.0, 0.0);
                for (i, (a, b)) in lit.pixels().iter().zip(bare.pixels()).enumerate() {
                    let more = f64::from(a.green()) - f64::from(b.green());
                    sum += more.abs();
                    at += more.abs() * (i as u32 % lit.width()) as f64;
                }
                assert!(sum > 0.0, "{what}: no light at {t}");
                at / sum / f64::from(lit.width())
            };
            let (start, take) = (self.passes.beats[0], self.passes.take);
            let places = [0.2, 0.4, 0.6].map(|k| middle(start + take * k));
            assert!(places[0] + 0.08 < places[1] && places[1] + 0.08 < places[2], "{what}: {places:?}");
        }
    }

    pub fn stays_inside(&self) {
        for t in self.frames().into_iter().step_by(3) {
            for what in ALL {
                let (lit, bare) = (draw(&self.lit, what, t).pixmap, draw(&self.bare, what, t).pixmap);
                let out = lit.pixels().iter().zip(bare.pixels()).filter(|(a, b)| a.alpha() > 0 && b.alpha() == 0).count();
                assert_eq!(out, 0, "{what} at {t}: light off the mark");
            }
        }
    }

    /// Every pixel where a name can be, over a black game and a bright one.
    pub fn names_stay_readable(&self) {
        let (r, ink) = (card_rect(&self.lit), luminance(hex(self.lit.ink).map(f64::from)));
        let top = f64::from(hook(&self.lit).card_top().unwrap_or(0));
        let [left, up, right, down] = self.pad;
        let px = |v: f64| (v * RATIO).round() as u32;
        let (xs, ys) = (px(left)..px(f64::from(r.w) - right), px(top + up)..px(f64::from(r.h) - down));
        let contrast = |pm: &Pixmap, x: u32, y: u32, game: f64| {
            let p = pm.pixel(x, y).expect("on the card");
            let under = game * (1.0 - f64::from(p.alpha()) / 255.0);
            (ink + 0.05) / (luminance([p.red(), p.green(), p.blue()].map(|v| f64::from(v) / 255.0 + under)) + 0.05)
        };
        let mut worst = f64::INFINITY;
        for t in self.frames().into_iter().step_by(3) {
            let (lit, bare) = (draw(&self.lit, "card", t).pixmap, draw(&self.bare, "card", t).pixmap);
            for (x, y) in ys.clone().flat_map(|y| xs.clone().map(move |x| (x, y))) {
                for game in [0.0, 0.6] {
                    worst = worst.min(contrast(&lit, x, y, game) / contrast(&bare, x, y, game));
                }
            }
        }
        println!("worst contrast {worst:.3} of today's");
        assert!(worst >= 0.95, "{worst:.3} of today's contrast");
    }

    /// A pixel nothing else of the mark moves over changes little from one frame to the next.
    pub fn never_jumps(&self) {
        for what in ALL {
            let mut worst = 0;
            let mut before: Option<[Vec<u8>; 2]> = None;
            for t in self.frames() {
                let [next, bare_next] = [&self.lit, &self.bare].map(|look| draw(look, what, t).pixmap.take());
                let Some([lit, bare]) = before.replace([next.clone(), bare_next.clone()]) else { continue };
                for i in 0..lit.len() {
                    if bare[i].abs_diff(bare_next[i]) <= 6 {
                        worst = worst.max(lit[i].abs_diff(next[i]));
                    }
                }
            }
            println!("{what}: a pixel changes by at most {worst} of 255 a frame");
            assert!(worst <= 45, "{what}: {worst} of 255 in one frame");
        }
    }

    /// Microseconds a redraw at 150 %: today's, and with the light over a whole pass (the mean, the worst moment).
    pub fn cost(&self) {
        let start = self.passes.beats[0];
        let times: Vec<f64> = (1..20).map(|k| start + self.passes.take * f64::from(k) / 20.0).collect();
        for what in ALL {
            // The least of many, the two looks in turn: the machine is shared.
            let mut least = vec![[f64::INFINITY; 2]; times.len()];
            for _ in 0..150 {
                for (t, least) in times.iter().zip(&mut least) {
                    for (look, least) in [&self.bare, &self.lit].into_iter().zip(least) {
                        let r = card_rect(look);
                        let (mut c, t) = (Canvas::new(230, 80, RATIO as f32), *t as f32);
                        let from = std::time::Instant::now();
                        match what {
                            "ring" => hook(look).ring(&mut c, COVER, t),
                            "badge" => hook(look).badge(&mut c, BADGE, t),
                            _ => hook(look).card(&mut c, r, t),
                        };
                        *least = least.min(from.elapsed().as_secs_f64() * 1e6);
                    }
                }
            }
            let mean = |k: usize| least.iter().map(|v| v[k]).sum::<f64>() / least.len() as f64;
            let worst = least.iter().map(|v| v[1] / v[0]).fold(0.0, f64::max);
            let more = [mean(1) / mean(0), worst].map(|k| (k - 1.0) * 100.0);
            println!("{what}: {:.0} us, {:.0} us in a pass", mean(0), mean(1));
            println!("    {:+.0} %, at the worst moment {:+.0} %", more[0], more[1]);
        }
    }

    /// The marks over the sample lobby at 150 %, enlarged: without the light, then five moments of the first pass.
    pub fn shots(&self, name: &str) {
        let Some(dir) = std::env::var_os("BLACKLIST_SHOTS") else { return };
        let lobby = Pixmap::load_png(concat!(env!("CARGO_MANIFEST_DIR"), "/spike/lobby_1920.png")).expect("the sample lobby");
        let seats = ["心动小鹿", "心动星星"].map(|n| Seat { name: n.into(), rect: [0; 4], kind: SeatKind::Guest });
        let area = [0, 0, 1920, 1080];
        let result = CheckResult { seats: seats.into(), button_box: Some([880, 970, 1180, 1046]), game_box: Some(area) };
        let face = overlay::text::Face::system();
        let (wide, high, zoom) = (580.0, 128.0, 2.5);
        let mut sheet = Pixmap::new((wide * zoom) as u32, (high * zoom * 6.0) as u32).expect("a sheet");
        let (start, take) = (self.passes.beats[0], self.passes.take);
        for (row, k) in [0.45, 0.15, 0.3, 0.45, 0.6, 0.75].into_iter().enumerate() {
            let look = if row == 0 { &self.bare } else { &self.lit };
            let at = Moment::after((start + take * k) as f32);
            let style = Style { look, face: face.as_ref(), at, ratio: 1.5 };
            let frame = overlay::render(&result, Extras::default(), area, &style).expect("marks");
            let mut screen = lobby.clone();
            screen.draw_pixmap(frame.x, frame.y, frame.pixmap.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            let crop = tiny_skia::IntRect::from_xywh(695, 944, wide as u32, high as u32).expect("a crop");
            let part = screen.clone_rect(crop).expect("in the lobby");
            let to = Transform::from_scale(zoom, zoom).post_translate(0.0, row as f32 * high * zoom);
            sheet.draw_pixmap(0, 0, part.as_ref(), &PixmapPaint::default(), to, None);
        }
        sheet.save_png(std::path::Path::new(&dir).join(format!("{name}_pass.png"))).expect("written");
    }
}
