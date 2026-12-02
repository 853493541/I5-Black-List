//! The main window's place as v1.0.1 kept it in settings.json's `window_geometry`: Qt's QWidget::saveGeometry record,
//! base64. Read so a player coming from v1.0.1 keeps their spot, and written in the same form (version 3.0, Qt 6.7+,
//! what v1.0.1's PySide6 >= 6.7 writes) so a player who goes back to v1.0.1 keeps it too.
//!
//! The record (QDataStream, big-endian): magic 0x1D9D0CB (u32), major and minor version (u16 each), frameGeometry and
//! normalGeometry (QRect: left, top, right, bottom as i32, right and bottom inclusive), the screen's number (i32), the
//! maximised and full-screen states (u8 each), the screen's width (i32, from version 2) and geometry() (QRect, from
//! version 3). Every rect is in Qt's device-independent pixels.

use base64::Engine as _;

const MAGIC: u32 = 0x1D9D0CB;
/// Qt::WindowMaximized and Qt::WindowFullScreen, as the record keeps `windowState() & flag`.
const MAXIMIZED: u8 = 0x2;
const FULL_SCREEN: u8 = 0x4;

/// A QRect: left and top, right and bottom inclusive (a 900 wide rect at 0 has right 899).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl QRect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> QRect {
        QRect { left: x, top: y, right: x + width - 1, bottom: y + height - 1 }
    }

    pub fn width(&self) -> i32 {
        self.right - self.left + 1
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top + 1
    }
}

/// One saveGeometry record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Geometry {
    /// frameGeometry: the window with its title bar and border; its corner is where the window goes.
    pub frame: QRect,
    /// normalGeometry: the client area when neither maximised nor full screen.
    pub normal: QRect,
    /// The screen's place in QGuiApplication::screens() (the primary first).
    pub screen: i32,
    pub maximized: bool,
    pub full_screen: bool,
    /// The screen's width; Qt does not restore the record when the screen's width changed a lot (0: not kept).
    pub screen_width: i32,
    /// geometry(): the client area now (normalGeometry in a record older than version 3).
    pub client: QRect,
}

/// The record in settings.json's text; None for an empty, broken or unknown one.
pub fn decode(text: &str) -> Option<Geometry> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(text.trim()).ok()?;
    let mut read = Reader(&bytes);
    if read.u32()? != MAGIC {
        return None;
    }
    let major = read.u16()?;
    let _minor = read.u16()?;
    // Qt 6.7 reads versions 1 to 3 (every minor version).
    if !(1..=3).contains(&major) {
        return None;
    }
    let frame = read.rect()?;
    let normal = read.rect()?;
    let screen = read.i32()?;
    let maximized = read.u8()? != 0;
    let full_screen = read.u8()? != 0;
    let screen_width = if major >= 2 { read.i32()? } else { 0 };
    let client = if major >= 3 { read.rect()? } else { normal };
    Some(Geometry { frame, normal, screen, maximized, full_screen, screen_width, client })
}

/// The record as v1.0.1 writes it: version 3.0, base64.
pub fn encode(geometry: &Geometry) -> String {
    let mut out = Vec::with_capacity(66);
    out.extend_from_slice(&MAGIC.to_be_bytes());
    out.extend_from_slice(&3u16.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    for rect in [geometry.frame, geometry.normal] {
        push_rect(&mut out, rect);
    }
    out.extend_from_slice(&geometry.screen.to_be_bytes());
    out.push(if geometry.maximized { MAXIMIZED } else { 0 });
    out.push(if geometry.full_screen { FULL_SCREEN } else { 0 });
    out.extend_from_slice(&geometry.screen_width.to_be_bytes());
    push_rect(&mut out, geometry.client);
    base64::engine::general_purpose::STANDARD.encode(out)
}

fn push_rect(out: &mut Vec<u8>, rect: QRect) {
    for value in [rect.left, rect.top, rect.right, rect.bottom] {
        out.extend_from_slice(&value.to_be_bytes());
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|[b]| b)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_be_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_be_bytes)
    }

    fn i32(&mut self) -> Option<i32> {
        self.take().map(i32::from_be_bytes)
    }

    fn rect(&mut self) -> Option<QRect> {
        Some(QRect { left: self.i32()?, top: self.i32()?, right: self.i32()?, bottom: self.i32()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record laid out by hand the way Qt 6.7's saveGeometry writes it: a 900 x 560 window at (200, 150) on the
    /// primary 1920 wide screen, its title bar 31 high and its border 8 wide.
    fn qt_record(major: u16, maximized: u8) -> String {
        let mut out = Vec::new();
        out.extend_from_slice(&0x1D9D0CBu32.to_be_bytes());
        out.extend_from_slice(&major.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        for v in [192, 119, 1107, 718, 200, 150, 1099, 709, 0] {
            out.extend_from_slice(&i32::to_be_bytes(v));
        }
        out.extend_from_slice(&[maximized, 0]);
        if major >= 2 {
            out.extend_from_slice(&1920i32.to_be_bytes());
        }
        if major >= 3 {
            for v in [200, 150, 1099, 709] {
                out.extend_from_slice(&i32::to_be_bytes(v));
            }
        }
        base64::engine::general_purpose::STANDARD.encode(out)
    }

    #[test]
    fn reads_what_qt_wrote() {
        let geometry = decode(&qt_record(3, 0)).unwrap();
        assert_eq!(geometry.frame, QRect::new(192, 119, 916, 600));
        assert_eq!((geometry.normal.width(), geometry.normal.height()), (900, 560));
        assert_eq!(geometry.client, QRect::new(200, 150, 900, 560));
        assert_eq!((geometry.screen, geometry.screen_width, geometry.maximized), (0, 1920, false));
        assert!(decode(&qt_record(3, 2)).unwrap().maximized);
    }

    #[test]
    fn writes_what_qt_wrote() {
        let text = qt_record(3, 2);
        assert_eq!(encode(&decode(&text).unwrap()), text);
        assert_eq!(base64::engine::general_purpose::STANDARD.decode(encode(&Geometry::default())).unwrap().len(), 66);
    }

    #[test]
    fn reads_older_versions() {
        let one = decode(&qt_record(1, 0)).unwrap();
        assert_eq!((one.screen_width, one.client), (0, one.normal));
        assert_eq!(decode(&qt_record(2, 0)).unwrap().screen_width, 1920);
    }

    #[test]
    fn broken_records_read_as_none() {
        assert_eq!(decode(""), None);
        assert_eq!(decode("not base64!"), None);
        let full = base64::engine::general_purpose::STANDARD.decode(qt_record(3, 0)).unwrap();
        assert_eq!(decode(&base64::engine::general_purpose::STANDARD.encode(&full[..40])), None);
        let mut other = full.clone();
        other[0] = 0;
        assert_eq!(decode(&base64::engine::general_purpose::STANDARD.encode(&other)), None);
        let mut newer = full;
        newer[5] = 4;
        assert_eq!(decode(&base64::engine::general_purpose::STANDARD.encode(&newer)), None);
    }
}
