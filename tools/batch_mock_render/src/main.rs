slint::include_modules!();
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel, LogicalSize};
use std::rc::Rc;
struct H(Rc<MinimalSoftwareWindow>);
impl Platform for H { fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> { Ok(self.0.clone()) } }
fn shoot(win: &MinimalSoftwareWindow, ui: &impl ComponentHandle, scale: f32, path: &str) {
    win.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
    ui.window().set_size(LogicalSize::new(900.0, 560.0));
    ui.show().unwrap();
    let (w, h) = ((900.0 * scale) as u32, (560.0 * scale) as u32);
    win.set_size(PhysicalSize::new(w, h));
    win.request_redraw();
    let mut buf = vec![Rgb8Pixel::new(0, 0, 0); (w * h) as usize];
    win.draw_if_needed(|r| { r.render(&mut buf, w as usize); });
    let f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut e = png::Encoder::new(f, w, h); e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
    let bytes: Vec<u8> = buf.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    e.write_header().unwrap().write_image_data(&bytes).unwrap();
    ui.hide().unwrap();
}
fn main() {
    let out = std::env::args().nth(1).unwrap();
    let scale: f32 = std::env::args().nth(2).map(|s| s.parse().unwrap()).unwrap_or(1.0);
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(H(win.clone()))).unwrap();
    let before = BatchAddDialog::new().unwrap();
    shoot(&win, &before, scale, &format!("{out}/0_before.png"));
    let m = BatchAddMock::new().unwrap();
    shoot(&win, &m, scale, &format!("{out}/1_empty.png"));
    drop(m);
    let m2 = BatchAddMock::new().unwrap();
    m2.set_filled(true);
    shoot(&win, &m2, scale, &format!("{out}/2_pasted.png"));
}
