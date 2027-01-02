//! The one headless Slint platform every picture and render test uses: Slint's software renderer into a buffer, no
//! display. Slint takes one platform per thread (`set_platform` says AlreadySet after that), so the areas share this
//! one instead of installing their own: [`init`] installs it on the calling thread once, every component made after
//! gets a window of its own, and [`newest`] hands out the last one made, to draw.

// Some binaries and test runs reach only part of it.
#![allow(dead_code)]

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Clipboard, Platform, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalSize, PhysicalSize, Rgb8Pixel};

thread_local! {
    static CLIPBOARD: RefCell<String> = const { RefCell::new(String::new()) };
    static NEWEST: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
}

struct Headless;

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        NEWEST.with(|slot| *slot.borrow_mut() = Some(window.clone()));
        Ok(window)
    }

    fn set_clipboard_text(&self, text: &str, clipboard: Clipboard) {
        if matches!(clipboard, Clipboard::DefaultClipboard) {
            CLIPBOARD.with(|slot| *slot.borrow_mut() = text.into());
        }
    }

    fn clipboard_text(&self, clipboard: Clipboard) -> Option<String> {
        matches!(clipboard, Clipboard::DefaultClipboard).then(|| CLIPBOARD.with(|slot| slot.borrow().clone()))
    }
}

/// Installs the headless platform on this thread, once; later calls do nothing.
pub fn init() {
    match slint::platform::set_platform(Box::new(Headless)) {
        Ok(()) | Err(slint::platform::SetPlatformError::AlreadySet) => {}
        Err(error) => panic!("the headless platform: {error:?}"),
    }
}

/// The window of the component made last on this thread.
pub fn newest() -> Rc<MinimalSoftwareWindow> {
    NEWEST.with(|slot| slot.borrow().clone()).expect("a component was made after shots::init")
}

/// What the headless clipboard holds, and putting words there (each thread its own; Windows' is not touched).
#[cfg(test)]
pub fn clipboard() -> String {
    CLIPBOARD.with(|slot| slot.borrow().clone())
}

#[cfg(test)]
pub fn set_clipboard(text: &str) {
    CLIPBOARD.with(|slot| *slot.borrow_mut() = text.into());
}

/// A drawn window: physical pixels, RGB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

impl Picture {
    pub fn pixels(&self) -> Vec<Rgb8Pixel> {
        self.rgb.chunks(3).map(|c| Rgb8Pixel::new(c[0], c[1], c[2])).collect()
    }
}

/// Draws the component made last, `size` logical pixels at Windows scale `scale` (1.5 for 150 %).
pub fn draw(ui: &impl ComponentHandle, size: (f32, f32), scale: f32) -> Result<Picture, slint::PlatformError> {
    let window = newest();
    window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
    ui.window().set_size(LogicalSize::new(size.0, size.1));
    ui.show()?;
    let picture = draw_window(&window, (size.0 * scale).round() as u32, (size.1 * scale).round() as u32);
    ui.hide()?;
    Ok(picture)
}

/// Draws a window already shown at its physical size.
pub fn draw_window(window: &MinimalSoftwareWindow, width: u32, height: u32) -> Picture {
    window.set_size(PhysicalSize::new(width, height));
    window.request_redraw();
    let mut buffer = vec![Rgb8Pixel::new(0, 0, 0); (width * height) as usize];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut buffer, width as usize);
    });
    let rgb = buffer.iter().flat_map(|pixel| [pixel.r, pixel.g, pixel.b]).collect();
    Picture { width, height, rgb }
}

/// Saves RGB pixels as PNG.
pub fn save_rgb(path: &Path, rgb: &[u8], width: u32, height: u32) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgb)?;
    Ok(())
}

/// Saves a picture as PNG.
pub fn save(path: &Path, picture: &Picture) -> Result<(), Box<dyn std::error::Error>> {
    save_rgb(path, &picture.rgb, picture.width, picture.height)
}

/// Where two pictures of `width` (same size, RGB) first differ: the band of `rows` rows from the first changed one
/// (what is under it only moved down), and the columns changed in it.
#[cfg(test)]
pub fn changed_band(a: &[u8], b: &[u8], width: u32, rows: u32) -> Option<(u32, u32, u32, u32)> {
    let row = |y: u32| (y * width * 3) as usize..((y + 1) * width * 3) as usize;
    let height = u32::try_from(a.len() / (width as usize * 3)).ok()?;
    let first = (0..height).find(|&y| a[row(y)] != b[row(y)])?;
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in first..(first + rows).min(height) {
        for x in 0..width {
            let at = ((y * width + x) * 3) as usize;
            if a[at..at + 3] != b[at..at + 3] {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    (x1 >= x0).then_some((x0, y0, x1, y1))
}

/// v1.0.1's rowHint in its warn tone: a note in the muted grey, underlined, and nothing of it red.
#[cfg(test)]
pub fn a_muted_underlined_note(rgb: &[u8], width: u32, (x0, y0, x1, y1): (u32, u32, u32, u32), muted: [u8; 3]) {
    let near = |px: &[u8], to: [u8; 3]| px.iter().zip(to).all(|(a, b)| a.abs_diff(b) <= 24);
    let mut longest = 0;
    for y in y0..=y1 {
        let mut run = 0;
        for x in x0..=x1 {
            let at = ((y * width + x) * 3) as usize;
            let px = &rgb[at..at + 3];
            assert!(!(px[0] > px[1].saturating_add(60) && px[0] > px[2].saturating_add(60)), "a red pixel at ({x}, {y})");
            run = if near(px, muted) { run + 1 } else { 0 };
            longest = longest.max(run);
        }
    }
    assert!(longest >= 80, "no underline under the note: the longest muted line is {longest} px");
}
