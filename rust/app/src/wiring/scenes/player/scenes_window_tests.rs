//! The scene's window (stage::window) off Windows, for tests: frames drawn offscreen, and the windows in view counted.

use scenes::prim::Frame;
use stage::paint::{Gpu, Offscreen, Painter};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Path {
    Composition,
    Layered,
}

thread_local! {
    /// How many windows are over the game.
    pub static SHOWN: Cell<i32> = const { Cell::new(0) };
    /// The next this many frames are not shown, as when a swap chain times out.
    pub static REFUSED: Cell<u32> = const { Cell::new(0) };
    pub static FRAMES: Cell<u32> = const { Cell::new(0) };
}

pub fn forced_path() -> Option<Path> {
    None
}

pub fn display_ids() -> Vec<(u32, u32)> {
    Vec::new()
}

pub fn capture(_area: [i32; 4]) -> Result<Vec<u8>, String> {
    Err("no desktop".into())
}

pub struct Overlay {
    area: [i32; 4],
    path: Path,
    painter: Painter,
    off: Offscreen,
    shown: Cell<bool>,
    pub tried: Vec<String>,
}

impl Overlay {
    pub fn open(gpu: &Gpu, area: [i32; 4], prefer: Option<Path>) -> Result<Self, String> {
        let (w, h, format) = (area[2] as u32, area[3] as u32, wgpu::TextureFormat::Bgra8Unorm);
        let painter = Painter::new(gpu, w, h, format, None);
        let off = Offscreen::new(gpu, w, h, format);
        Ok(Self { area, path: prefer.unwrap_or(Path::Composition), painter, off, shown: Cell::new(false), tried: Vec::new() })
    }

    pub fn path(&self) -> Path {
        self.path
    }

    pub fn set_still(&self, gpu: &Gpu, frame: &Frame) {
        self.painter.set_still(gpu, frame);
    }

    pub fn still_texture(&self) -> &wgpu::Texture {
        self.painter.still_texture()
    }

    pub fn set_still_pixels(&self, gpu: &Gpu, rgba: &[u8]) {
        self.painter.set_still_pixels(gpu, rgba);
    }

    pub fn show(&self) -> Result<(), String> {
        if !self.shown.replace(true) {
            SHOWN.set(SHOWN.get() + 1);
        }
        Ok(())
    }

    pub fn hide(&self) {
        if self.shown.replace(false) {
            SHOWN.set(SHOWN.get() - 1);
        }
    }

    pub fn area(&self) -> [i32; 4] {
        self.area
    }

    pub fn pump_own(&self) {}

    pub fn present(&mut self, gpu: &Gpu, frame: &Frame) -> Result<(), String> {
        if REFUSED.get() > 0 {
            REFUSED.set(REFUSED.get() - 1);
            return Err("Timeout".into());
        }
        self.painter.render(gpu, frame, &self.off.view);
        FRAMES.set(FRAMES.get() + 1);
        Ok(())
    }

    pub fn read_back_bgra(&self, gpu: &Gpu, _frame: &Frame) -> Result<Vec<u8>, String> {
        self.off.read(gpu)
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.hide();
    }
}
