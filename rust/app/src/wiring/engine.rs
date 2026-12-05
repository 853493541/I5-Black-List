//! The real check (pipeline.py's check_frames and glance_title): the OCR models on ONNX Runtime, loaded on the
//! worker thread at the first check, reading the screen copies against the lists as they are when the check starts.
//! The pipeline matches the 嘉宾 itself, so the flow takes its `likes` as they are.

use super::stubs::{CheckError, CheckResult, Checker, Hit, MarkKind, Rect, SeatMark, Slot};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use win::frame::Frame;

/// The lists a check reads, copied from the store when a check is asked for (the worker cannot borrow it).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lists {
    pub blacklist: Vec<lobby::Entry>,
    pub likes: Vec<lobby::Entry>,
}

pub type SharedLists = Arc<Mutex<Lists>>;

impl Lists {
    pub fn of(store: &data::store::Store) -> Lists {
        let blacklist = store
            .entries
            .iter()
            .map(|entry| lobby::Entry {
                name: entry.name.clone(),
                reason: entry.reason.clone(),
                tags: entry.tags.clone(),
                ..lobby::Entry::default()
            })
            .collect();
        let likes = store
            .likes
            .iter()
            .map(|like| lobby::Entry { name: like.name.clone(), nickname: like.nickname.clone(), ..lobby::Entry::default() })
            .collect();
        Lists { blacklist, likes }
    }
}

/// Copies the store's lists into `shared`.
pub fn share(store: &data::store::Store, shared: &SharedLists) {
    *shared.lock().unwrap_or_else(PoisonError::into_inner) = Lists::of(store);
}

/// ONNX Runtime's library (rust-switchover.md): the release's blacklist_detect\onnxruntime.dll, else one beside the
/// exe, else the system's.
pub fn ort_library(install: Option<&Path>) -> PathBuf {
    let name = if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" };
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
    let ours = install.map(|root| root.join("blacklist_detect").join(name));
    choose_library(&[ours, beside.map(|dir| dir.join(name))], name, cfg!(windows))
}

/// The first of ours that is there. On Windows never a bare name: Windows ships an older onnxruntime.dll in System32
/// (Windows ML), which a search by name would load; ours missing is then 识别还没准备好 naming the path looked at.
pub fn choose_library(ours: &[Option<PathBuf>], name: &str, absolute_only: bool) -> PathBuf {
    let ours: Vec<&PathBuf> = ours.iter().flatten().collect();
    if let Some(found) = ours.iter().find(|path| path.is_file()) {
        return found.to_path_buf();
    }
    match ours.last() {
        Some(expected) if absolute_only => expected.to_path_buf(),
        _ => PathBuf::from(name),
    }
}

/// The pipeline's checker, made at the first check.
pub struct PipelineChecker {
    pub library: PathBuf,
    pub models: Option<pipeline::ModelDirs>,
    pub threads: usize,
    pub lists: SharedLists,
    /// Where the screen copy's (0, 0) is on the virtual desktop.
    pub origin: fn() -> (i32, i32),
    /// Hears the button's box as soon as a check finds the lobby, before it reads the names.
    pub placed: Option<std::sync::mpsc::Sender<Rect>>,
    loaded: Option<pipeline::Checker>,
    /// The last glance's band and what it saw: an unchanged screen keeps that answer without reading it again.
    last_glance: Option<(BandSignature, bool)>,
    /// No models because the zip was not unpacked (startup::unzip_first): checks say 请先把压缩包全部解压，再运行.
    pub unzip: bool,
}

impl PipelineChecker {
    pub fn new(library: PathBuf, models: Option<pipeline::ModelDirs>, threads: usize, lists: SharedLists) -> Self {
        PipelineChecker { library, models, threads, lists, origin: desktop_origin, placed: None, loaded: None, last_glance: None, unzip: false }
    }

    fn checker(&mut self) -> Result<&mut pipeline::Checker, CheckError> {
        if self.loaded.is_none() {
            let dirs = self.models.as_ref().ok_or_else(|| no_models_for(self.unzip))?;
            // ONNX Runtime's loader panics on a dll that will not load (a missing VC++ runtime, another version):
            // that is 识别还没准备好 too, with the reason in the log.
            let library = self.library.clone();
            let (threads, dirs) = (self.threads, dirs.clone());
            let loaded = super::uncaught::catching(move || -> Result<pipeline::Checker, String> {
                let env = pipeline::runtime(&library)
                    .map_err(|error| format!("ONNX Runtime from {}: {}", library.display(), source_text(&*error)))?;
                pipeline::Checker::new(env, &dirs, threads).map_err(|error| format!("the OCR models: {error}"))
            });
            let made = match loaded {
                Ok(Ok(made)) => made,
                Ok(Err(reason)) => return Err(because(reason)),
                Err(panic) => {
                    let text = super::worker::panic_text(&*panic);
                    return Err(because(format!("ONNX Runtime from {} panicked: {text}", self.library.display())));
                }
            };
            self.loaded = Some(made);
        }
        self.loaded.as_mut().ok_or_else(unavailable)
    }
}

#[cfg(windows)]
fn desktop_origin() -> (i32, i32) {
    win::capture::virtual_origin()
}

#[cfg(not(windows))]
fn desktop_origin() -> (i32, i32) {
    (0, 0)
}

/// OcrUnavailable: the models or the runtime would not load.
fn unavailable() -> CheckError {
    CheckError { message: pipeline::Unavailable.to_string(), models: true, plain: true, step: "OCR load", ..CheckError::default() }
}

/// No models folder at start (startup found none).
pub fn no_models() -> CheckError {
    because("no OCR models folder".into())
}

/// No models, and the zip looks not unpacked: the pill says what to do.
pub fn no_models_for(unzip: bool) -> CheckError {
    if unzip {
        CheckError { message: "请先把压缩包全部解压，再运行".into(), step: "unzip", ..no_models() }
    } else {
        no_models()
    }
}

/// OcrUnavailable, with why underneath for the log.
fn because(detail: String) -> CheckError {
    CheckError { detail, ..unavailable() }
}

/// An error and the errors under it, for the log.
fn source_text(error: &(dyn std::error::Error + 'static)) -> String {
    let mut text = error.to_string();
    let mut under = error.source();
    while let Some(cause) = under {
        text.push_str(&format!(": {cause}"));
        under = cause.source();
    }
    text
}

fn failed(error: pipeline::Error) -> CheckError {
    if error.downcast_ref::<pipeline::Unavailable>().is_some() {
        return unavailable();
    }
    CheckError { message: error.to_string(), step: "read", ..CheckError::default() }
}

fn mat(frame: &Frame) -> Result<opencv::core::Mat, CheckError> {
    pipeline::rgb_frame(frame.width as i32, frame.height as i32, &frame.rgb).map_err(failed)
}

impl PipelineChecker {
    /// The pipeline's own answer, its timings included, against no lists (环境测试).
    pub fn read_plain(&mut self, frames: &[Frame]) -> Result<pipeline::CheckResult, CheckError> {
        let mats = frames.iter().map(mat).collect::<Result<Vec<_>, _>>()?;
        self.checker()?.check(&mats, &[], &[], None).map_err(failed)
    }

    /// The models and the runtime loaded now (环境测试's 识别功能), or why they would not.
    pub fn warm(&mut self) -> Result<(), CheckError> {
        self.checker().map(drop)
    }

    /// The next check searches for the lobby again, as a first check does.
    pub fn forget_spot(&mut self) {
        if let Some(loaded) = self.loaded.as_mut() {
            loaded.spot = None;
        }
    }
}

impl Checker for PipelineChecker {
    fn warm(&mut self) -> Result<(), CheckError> {
        self.checker().map(drop)
    }

    fn check(&mut self, frame: &Frame) -> Result<CheckResult, CheckError> {
        self.check_frames(std::slice::from_ref(frame))
    }

    fn check_frames(&mut self, frames: &[Frame]) -> Result<CheckResult, CheckError> {
        let lists = self.lists.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let mats = frames.iter().map(mat).collect::<Result<Vec<_>, _>>()?;
        let origin = (self.origin)();
        let placed = self.placed.clone();
        let mut tell = move |button: lobby::PxBox| {
            if let Some(placed) = &placed {
                let _ = placed.send(desktop_rect(px(button), origin));
            }
        };
        let found = self.checker()?.check(&mats, &lists.blacklist, &lists.likes, Some(&mut tell)).map_err(failed)?;
        Ok(convert(&found, &lists, origin))
    }

    /// _glance_job: an unchanged top band keeps the last answer, so 自动检查 does not read the screen every 400 ms.
    fn glance(&mut self, band: &Frame) -> Result<bool, CheckError> {
        let signature = band_signature(band);
        if let Some((last, seen)) = &self.last_glance {
            if same_band(last, &signature) {
                return Ok(*seen);
            }
        }
        let seen = self.read_title(band)?;
        self.last_glance = Some((signature, seen));
        Ok(seen)
    }
}

impl PipelineChecker {
    fn read_title(&mut self, band: &Frame) -> Result<bool, CheckError> {
        let rgb = mat(band)?;
        let engine = &mut self.checker()?.engine;
        let (small, _) = pipeline::image::downscale(&rgb, 960).map_err(failed)?;
        let bgr = pipeline::image::to_bgr(&small).map_err(failed)?;
        let lines = engine.read_tallest_lines(&bgr, pipeline::engine::TITLE_CANDIDATES).map_err(failed)?;
        Ok(lobby::contains_title(&lines))
    }
}

/// A tiny gray copy of a band (pipeline.band_signature): every (height / 36)th row and (width / 160)th column, each
/// cell the mean of its three colours.
#[derive(Debug, Clone, PartialEq)]
pub struct BandSignature {
    pub rows: usize,
    pub cols: usize,
    pub cells: Vec<f32>,
}

pub fn band_signature(band: &Frame) -> BandSignature {
    let (step_y, step_x) = ((band.height / 36).max(1), (band.width / 160).max(1));
    let mut cells = Vec::new();
    let (mut rows, mut cols) = (0, 0);
    for y in (0..band.height).step_by(step_y) {
        rows += 1;
        cols = 0;
        for x in (0..band.width).step_by(step_x) {
            let at = (y * band.width + x) * 3;
            let Some(px) = band.rgb.get(at..at + 3) else { continue };
            cells.push(px.iter().map(|&v| f32::from(v)).sum::<f32>() / 3.0);
            cols += 1;
        }
    }
    BandSignature { rows, cols, cells }
}

/// pipeline.same_band: the band is unchanged (a mean difference under one gray level), so the last glance still
/// holds. A title appearing changes it a lot.
pub fn same_band(previous: &BandSignature, current: &BandSignature) -> bool {
    if (previous.rows, previous.cols) != (current.rows, current.cols) || current.cells.is_empty() || previous.cells.len() != current.cells.len() {
        return false;
    }
    let total: f32 = previous.cells.iter().zip(&current.cells).map(|(a, b)| (a - b).abs()).sum();
    total / (current.cells.len() as f32) < 1.0
}

/// A (left, top, right, bottom) box in the copy's pixels, on the virtual desktop.
pub fn desktop_rect(bbox: [f64; 4], (x, y): (i32, i32)) -> Rect {
    let [left, top, right, bottom] = bbox.map(|v| v.round() as i32);
    Rect { x: left + x, y: top + y, w: right - left, h: bottom - top }
}

fn px(bbox: lobby::PxBox) -> [f64; 4] {
    bbox.map(|v| v as f64)
}

/// The pipeline's answer in the flow's terms.
pub fn convert(found: &pipeline::CheckResult, lists: &Lists, origin: (i32, i32)) -> CheckResult {
    let names = found
        .names
        .iter()
        .map(|slot| Slot {
            index: slot.index,
            raw: slot.raw.clone(),
            visible: slot.visible.clone(),
            truncated: slot.truncated,
            unclear: slot.unclear,
        })
        .collect();
    let hits = found.hits.iter().map(|hit| Hit { index: hit.index, name: hit.entry_name.clone(), line: hit.line.clone() }).collect();
    let seats = found
        .seats()
        .into_iter()
        .map(|seat| {
            let (name, kind) = match seat.mark {
                pipeline::Mark::Blacklist(entry) => match lists.blacklist.get(entry) {
                    Some(listed) => (listed.name.clone(), MarkKind::Blacklist { tags: listed.tags.clone() }),
                    None => (seat.name.clone(), MarkKind::Blacklist { tags: Vec::new() }),
                },
                pipeline::Mark::Guest(entry) => match lists.likes.get(entry) {
                    Some(like) if !like.nickname.is_empty() => (like.nickname.clone(), MarkKind::Guest),
                    Some(like) => (like.name.clone(), MarkKind::Guest),
                    None => (seat.name.clone(), MarkKind::Guest),
                },
                pipeline::Mark::None => (seat.name.clone(), MarkKind::None),
            };
            SeatMark { name, rect: desktop_rect(px(seat.bbox), origin), kind }
        })
        .collect();
    let mut likes: Vec<String> = Vec::new();
    for &(_, entry) in &found.likes {
        if let Some(like) = lists.likes.get(entry) {
            if !likes.contains(&like.name) {
                likes.push(like.name.clone());
            }
        }
    }
    CheckResult {
        header_found: found.header_found,
        names,
        hits,
        button_box: found.button_box.map(|bbox| desktop_rect(px(bbox), origin)),
        game_box: found.game_box.map(|bbox| desktop_rect(bbox, origin)),
        game_area: None,
        window_frame: None,
        message: found.message.clone(),
        seats,
        likes,
    }
}

/// `check <image>` (pipeline.check_image): one picture read against the 黑名单, without the window. Err: the
/// message for stderr.
pub fn check_image(image: &Path, blacklist: &[lobby::Entry], install: Option<&Path>) -> Result<pipeline::CheckResult, String> {
    use opencv::prelude::*;
    // Read by Rust and decoded from memory: imread takes no path with Chinese in it on Windows.
    let bytes = std::fs::read(image).map_err(|e| format!("读不了这张图片：{}：{e}", image.display()))?;
    let bytes = opencv::core::Vector::<u8>::from_slice(&bytes);
    let bgr = opencv::imgcodecs::imdecode(&bytes, opencv::imgcodecs::IMREAD_COLOR).map_err(|e| e.to_string())?;
    if bgr.empty() {
        return Err(format!("读不了这张图片：{}", image.display()));
    }
    let mut rgb = opencv::core::Mat::default();
    opencv::imgproc::cvt_color_def(&bgr, &mut rgb, opencv::imgproc::COLOR_BGR2RGB).map_err(|e| e.to_string())?;
    let dirs = pipeline::ModelDirs::find(&super::startup::model_roots(install)).ok_or_else(|| unavailable().message)?;
    let env = pipeline::runtime(&ort_library(install)).map_err(|e| e.to_string())?;
    let mut checker = pipeline::Checker::new(env, &dirs, common::paths::ocr_threads()).map_err(|e| e.to_string())?;
    checker.check(&[rgb], blacklist, &[], None).map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
