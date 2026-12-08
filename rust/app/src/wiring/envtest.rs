//! 环境测试 (diagnostics.run_flow_test): the screen copied as a check copies it, the sample lobby laid in its
//! middle at a game window's size, then 自动检查 (a glance, then a check) and the hotkey three times, timed.

use super::engine::PipelineChecker;
use super::stubs::Checker;
use super::worker::Screen;
use super::setup::Step;
use data::diag::{FlowTest, LOBBY_SHARE, SAMPLE_NAMES};
use opencv::core::{Mat, Rect as CvRect, Size};
use opencv::prelude::*;
use std::path::Path;
use std::time::Instant;
use win::frame::Frame;

/// The sample lobby, built into the exe: the 2.0 package ships no assets folder, so without it 环境测试 never ran
/// (on Windows 10 the log said "sample lobby not found" and 设置's 开始 did nothing).
pub const SAMPLE_LOBBY: &[u8] = include_bytes!("../../../../blacklist_detect/assets/sample-lobby.jpg");

/// The sample lobby (assets/sample-lobby.jpg where the folder has it, else the copy built in) as an RGB frame.
pub fn sample(assets: &Path) -> Option<Frame> {
    let bytes = std::fs::read(assets.join("sample-lobby.jpg")).unwrap_or_else(|_| SAMPLE_LOBBY.to_vec());
    let bgr = opencv::imgcodecs::imdecode(&opencv::core::Vector::<u8>::from_slice(&bytes), opencv::imgcodecs::IMREAD_COLOR).ok()?;
    let mut rgb = Mat::default();
    opencv::imgproc::cvt_color_def(&bgr, &mut rgb, opencv::imgproc::COLOR_BGR2RGB).ok()?;
    Some(Frame { width: rgb.cols() as usize, height: rgb.rows() as usize, rgb: pipeline::image::pixels(&rgb).ok()? })
}

/// `lobby` scaled to LOBBY_SHARE of `screen` (Lanczos, as PIL) and pasted in its middle.
pub fn lay_in(screen: &Frame, lobby: &Frame) -> opencv::Result<Frame> {
    let mut out = pipeline::rgb_frame(screen.width as i32, screen.height as i32, &screen.rgb).map_err(cv)?;
    let small = pipeline::rgb_frame(lobby.width as i32, lobby.height as i32, &lobby.rgb).map_err(cv)?;
    let (w, h) = (screen.width as f64, screen.height as f64);
    let scale = (w * LOBBY_SHARE / lobby.width as f64).min(h * LOBBY_SHARE / lobby.height as f64);
    let size = Size::new((lobby.width as f64 * scale).round() as i32, (lobby.height as f64 * scale).round() as i32);
    let mut resized = Mat::default();
    opencv::imgproc::resize(&small, &mut resized, size, 0.0, 0.0, opencv::imgproc::INTER_LANCZOS4)?;
    let at = CvRect::new((screen.width as i32 - size.width) / 2, (screen.height as i32 - size.height) / 2, size.width, size.height);
    let mut target = Mat::roi_mut(&mut out, at)?;
    resized.copy_to(&mut target)?;
    Ok(Frame { width: screen.width, height: screen.height, rgb: pipeline::image::pixels(&out).map_err(cv)? })
}

fn cv(error: pipeline::Error) -> opencv::Error {
    opencv::Error::new(opencv::core::StsError, error.to_string())
}

fn timings(found: &pipeline::CheckResult) -> Vec<(String, f64)> {
    vec![("find".into(), found.timings.find), ("read".into(), found.timings.read)]
}

/// What the card shows as the test goes (ui._env_capture, _env_models_ready, _on_env_sample, _on_flow_test): a step
/// running or passed with its note, the sample read well enough (env_checked is then this version), or the step that
/// failed and why.
#[derive(Clone, Debug, PartialEq)]
pub enum EnvNews {
    Step(usize, Step, String),
    Passed(u32),
    Failed(usize, String),
}

/// The steps (settings::setup::STEPS).
pub const CAPTURE: usize = 0;
pub const MODELS: usize = 1;
pub const SAMPLE: usize = 2;
pub const AUTO: usize = 3;
pub const HOTKEY: usize = 4;
/// The sample's names read right for the test to pass (ui._on_env_sample).
pub const RIGHT_ENOUGH: u32 = 10;

/// Runs the test (on a thread of its own: it takes seconds), saying each step to `say` as v1.0.1's card shows it:
/// 屏幕截图, 识别功能 (the models load), 识别测试 (the full-size sample, 10 of 12 names right or it fails), then
/// 自动检查 and 手动检查 timed on the sample laid in the screen. A failed step ends it.
pub fn run(checker: &mut PipelineChecker, screen: &mut dyn Screen, lobby: &Frame, rounds: usize, say: &mut dyn FnMut(EnvNews)) -> FlowTest {
    fn fail(say: &mut dyn FnMut(EnvNews), index: usize, test: FlowTest) -> FlowTest {
        say(EnvNews::Failed(index, test.error.clone()));
        test
    }
    let mut test = FlowTest::default();
    say(EnvNews::Step(CAPTURE, Step::Run, String::new()));
    let started = Instant::now();
    let frames = match screen.displays() {
        Ok(frames) if !frames.is_empty() => frames,
        Ok(_) => return fail(say, CAPTURE, FlowTest { error: "无法截屏：没有屏幕".into(), ..test }),
        Err(error) => return fail(say, CAPTURE, FlowTest { error: format!("无法截屏：{}", error.message), ..test }),
    };
    test.capture = started.elapsed().as_secs_f64();
    test.screens = frames.len() as u32;
    test.size = (frames[0].width as u32, frames[0].height as u32);
    say(EnvNews::Step(CAPTURE, Step::Ok, String::new()));
    say(EnvNews::Step(MODELS, Step::Run, String::new()));
    if let Err(error) = checker.warm() {
        return fail(say, MODELS, FlowTest { error: error.message, ..test });
    }
    say(EnvNews::Step(MODELS, Step::Ok, String::new()));
    say(EnvNews::Step(SAMPLE, Step::Run, String::new()));
    // How well names are read is the full-size sample's count: the timed runs use it shrunk to a window's size, and
    // shrinking a picture blurs its letters as a game's own window does not.
    checker.forget_spot();
    let sample = match checker.read_plain(std::slice::from_ref(lobby)) {
        Ok(sample) => sample,
        Err(error) => return fail(say, SAMPLE, FlowTest { error: format!("无法识别：{}", error.message), ..test }),
    };
    test.right = right(&sample);
    if !sample.header_found || test.right < RIGHT_ENOUGH {
        let error = format!("示例图只读对 {} 个名字，可能不准", test.right);
        return fail(say, SAMPLE, FlowTest { error, ..test });
    }
    say(EnvNews::Step(SAMPLE, Step::Ok, format!("{}/12", test.right)));
    say(EnvNews::Passed(test.right));
    say(EnvNews::Step(AUTO, Step::Run, String::new()));
    let laid = match lay_in(&frames[0], lobby) {
        Ok(laid) => laid,
        Err(error) => return fail(say, AUTO, FlowTest { error: format!("无法识别：{error}"), ..test }),
    };
    let band_height = ((laid.height as f64 * win::frame::TITLE_BAND_FRACTION) as usize).max(1);
    let band = Frame { width: laid.width, height: band_height, rgb: laid.rgb[..laid.width * band_height * 3].to_vec() };
    checker.forget_spot();
    let started = Instant::now();
    match checker.glance(&band) {
        Ok(found) => test.glance_found = found,
        Err(error) => return fail(say, AUTO, FlowTest { error: format!("无法识别：{}", error.message), ..test }),
    }
    test.glance = started.elapsed().as_secs_f64();
    let frame = std::slice::from_ref(&laid);
    let outcome = (|| {
        test.auto = timings(&checker.read_plain(frame)?);
        checker.forget_spot();
        for _ in 0..rounds {
            let started = Instant::now();
            let _ = screen.displays();
            let copy = started.elapsed().as_secs_f64();
            let found = checker.read_plain(frame)?;
            let mut run = vec![("capture".to_string(), copy)];
            run.extend(timings(&found));
            test.runs.push(run);
        }
        Ok::<(), super::stubs::CheckError>(())
    })();
    checker.forget_spot();
    if let Err(error) = outcome {
        test.error = format!("无法识别：{}", error.message);
        return fail(say, AUTO, test);
    }
    say(EnvNews::Step(AUTO, Step::Ok, format!("{:.1} 秒", test.auto_total())));
    say(EnvNews::Step(HOTKEY, Step::Ok, format!("{:.1} 秒", test.hotkey_total())));
    test
}

/// The sample's names read right, seat by seat (an unclear one is not).
pub fn right(found: &pipeline::CheckResult) -> u32 {
    let read = |slot: &&pipeline::NameSlot| !slot.unclear && SAMPLE_NAMES.get(slot.index).is_some_and(|name| slot.visible == *name);
    found.names.iter().filter(read).count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_lies_in_the_middle_at_the_lobbys_share() {
        let screen = Frame { width: 100, height: 50, rgb: vec![0; 100 * 50 * 3] };
        let lobby = Frame { width: 10, height: 10, rgb: vec![255; 10 * 10 * 3] };
        let laid = lay_in(&screen, &lobby).unwrap();
        let at = |x: usize, y: usize| laid.rgb[(y * 100 + x) * 3];
        // 0.64 of 50 high: 32 x 32, from (34, 9).
        assert_eq!((at(50, 25), at(34, 9), at(65, 40)), (255, 255, 255));
        assert_eq!((at(33, 25), at(66, 25), at(50, 8), at(50, 41)), (0, 0, 0, 0));
    }

    #[test]
    fn no_screen_copy_is_said_in_the_report() {
        struct Blind;
        impl Screen for Blind {
            fn displays(&mut self) -> Result<Vec<Frame>, super::super::stubs::CheckError> {
                Err(super::super::stubs::CheckError { message: "没有权限".into(), plain: true, ..Default::default() })
            }
            fn top_band(&mut self) -> Result<Frame, super::super::stubs::CheckError> {
                self.displays().map(|mut frames| frames.remove(0))
            }
        }
        let mut checker = PipelineChecker::new("missing.dll".into(), None, 1, Default::default());
        let lobby = Frame { width: 1, height: 1, rgb: vec![0; 3] };
        let mut said = Vec::new();
        let test = run(&mut checker, &mut Blind, &lobby, 3, &mut |news| said.push(news));
        assert_eq!(test.error, "无法截屏：没有权限");
        assert_eq!(said, [EnvNews::Step(CAPTURE, Step::Run, String::new()), EnvNews::Failed(CAPTURE, "无法截屏：没有权限".into())]);
    }
}

#[cfg(test)]
mod tests {
    /// The 2.0 package has no assets folder: 环境测试 still has its sample lobby, so 设置's 开始 runs it.
    #[test]
    fn the_sample_lobby_is_there_without_an_assets_folder() {
        let nowhere = std::env::temp_dir().join("blacklist-detect-no-assets-here");
        let frame = super::sample(&nowhere).expect("the sample lobby built into the exe");
        assert!(frame.width > 1000 && frame.height > 500 && frame.rgb.len() == frame.width * frame.height * 3);
    }
}
