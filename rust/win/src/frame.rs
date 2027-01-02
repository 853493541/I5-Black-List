//! Frame geometry and pixels for the desktop copy, pure so it is tested everywhere.

/// The match-found title sits in the upper part of the lobby; the watch copies only that band of each screen.
pub const TITLE_BAND_FRACTION: f64 = 0.40;

/// The virtual screen (every monitor's union, GetSystemMetrics 76-79) or one monitor, in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VirtualScreen {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl VirtualScreen {
    /// The rows a copy of `fraction` of the desktop takes, rounded half to even; None for an empty screen.
    pub fn band_height(&self, fraction: f64) -> Option<i32> {
        if self.width <= 0 || self.height <= 0 {
            return None;
        }
        let fraction = if fraction.is_nan() { 1.0 } else { fraction.clamp(0.05, 1.0) };
        let rows = round_half_even(f64::from(self.height) * fraction) as i32;
        Some(rows.max(1).min(self.height))
    }

    /// Whether a screen point is on it.
    pub fn holds(&self, (x, y): (i32, i32)) -> bool {
        (self.left..self.left + self.width).contains(&x) && (self.top..self.top + self.height).contains(&y)
    }

    /// A screen point in the frame's own pixels (the frame starts at the virtual screen's top-left).
    pub fn to_frame(&self, x: i32, y: i32) -> (i32, i32) {
        (x - self.left, y - self.top)
    }
}

/// One screen's part of a glance: the rows copied off the desktop, and how far right they go in the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub from: VirtualScreen,
    pub x: i32,
}

/// What a glance copies, side by side in one picture (black under the shorter pieces): the top of each screen, since
/// 推演成功 is near the top of the game and the game on any of them, one under another too. While marks are up, only
/// the screen `game` is on, and as far down as the title of a game in a low window. None with no screen.
pub fn glance_pieces(screens: &[VirtualScreen], game: Option<VirtualScreen>) -> Option<(i32, i32, Vec<Piece>)> {
    let middle = |rect: VirtualScreen| (rect.left + rect.width / 2, rect.top + rect.height / 2);
    let on = game.and_then(|game| screens.iter().position(|screen| screen.holds(middle(game))));
    let (mut width, mut height, mut pieces) = (0, 0, Vec::new());
    // A game whose middle is on the screen has its title there too, however low: the rows stay on it.
    for (_, &screen) in screens.iter().enumerate().filter(|&(index, _)| on.is_none_or(|on| on == index)) {
        let Some(mut rows) = screen.band_height(TITLE_BAND_FRACTION) else { continue };
        if let Some(low) = game.filter(|_| on.is_some()).and_then(|game| Some(game.top + game.band_height(TITLE_BAND_FRACTION)?)) {
            rows = rows.max(low - screen.top);
        }
        pieces.push(Piece { from: VirtualScreen { height: rows, ..screen }, x: width });
        width += screen.width;
        height = height.max(rows);
    }
    (!pieces.is_empty()).then_some((width, height, pieces))
}

/// Where the screen the pointer is on lies in a copy of the desktop (`band` false) or of every screen's top (`band`
/// true, `glance_pieces`), in the copy's own pixels.
pub fn part_under(pointer: (i32, i32), screens: &[VirtualScreen], band: bool) -> Option<VirtualScreen> {
    let used = *screens.iter().find(|screen| screen.holds(pointer))?;
    if band {
        let (_, _, pieces) = glance_pieces(screens, None)?;
        let piece = pieces.into_iter().find(|piece| piece.from.holds((used.left, used.top)))?;
        return Some(VirtualScreen { left: piece.x, top: 0, ..piece.from });
    }
    let (left, top) = (screens.iter().map(|s| s.left).min()?, screens.iter().map(|s| s.top).min()?);
    Some(VirtualScreen { left: used.left - left, top: used.top - top, ..used })
}

/// Rounds to a whole number; halves go to the even neighbour.
pub fn round_half_even(value: f64) -> f64 {
    let rounded = value.round();
    if (value - value.trunc()).abs() == 0.5 && rounded % 2.0 != 0.0 {
        rounded - value.signum()
    } else {
        rounded
    }
}

/// One RGB copy of the desktop, row by row, 3 bytes a pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

impl Frame {
    /// A frame from GDI's top-down 32-bit BGRA rows.
    pub fn from_bgra(width: usize, height: usize, bgra: &[u8]) -> Frame {
        let rgb = bgra.as_chunks::<4>().0.iter().take(width * height).flat_map(|p| [p[2], p[1], p[0]]).collect();
        Frame { width, height, rgb }
    }

    /// Whether `part` (in the frame's own pixels) is black all over; false when it is not all in the frame.
    pub fn black(&self, part: VirtualScreen) -> bool {
        let VirtualScreen { left, top, width, height } = part;
        if left < 0 || top < 0 || width <= 0 || height <= 0 {
            return false;
        }
        let [left, top, width, height] = [left, top, width, height].map(|v| v as usize);
        left + width <= self.width
            && top + height <= self.height
            && (top..top + height).all(|y| self.rgb[(y * self.width + left) * 3..][..width * 3].iter().all(|&v| v == 0))
    }

    pub fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        let at = (y * self.width + x) * 3;
        [self.rgb[at], self.rgb[at + 1], self.rgb[at + 2]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn top_band_is_the_upper_part_of_the_desktop() {
        let screen = VirtualScreen { left: -1920, top: 0, width: 3840, height: 1080 };
        assert_eq!(screen.band_height(TITLE_BAND_FRACTION), Some(432));
        assert_eq!(screen.band_height(1.0), Some(1080));
        assert_eq!(screen.band_height(0.0), Some(54));
        assert_eq!(screen.band_height(7.0), Some(1080));
        assert_eq!(VirtualScreen { width: 0, ..screen }.band_height(0.4), None);
        assert_eq!(screen.to_frame(-1920, 5), (0, 5));
    }

    const fn at(left: i32, top: i32, width: i32, height: i32) -> VirtualScreen {
        VirtualScreen { left, top, width, height }
    }

    /// Whether the glance copies 推演成功 (7.4 to 18.7 % of the game's height) of `game`, all of it.
    fn sees(screens: &[VirtualScreen], marks_up: bool, game: VirtualScreen) -> bool {
        let (_, _, pieces) = glance_pieces(screens, marks_up.then_some(game)).unwrap();
        let row = |part: f64| game.top + (f64::from(game.height) * part) as i32;
        let x = game.left + game.width / 2;
        pieces.iter().any(|piece| piece.from.holds((x, row(0.074))) && piece.from.holds((x, row(0.187))))
    }

    #[test]
    fn a_glance_sees_the_title_on_every_screen_however_they_stand() {
        let full = at(0, 0, 1920, 1080);
        let layouts = [
            ("one screen", vec![full]),
            ("one under another", vec![full, at(0, 1080, 1920, 1080)]),
            ("a laptop under a 1440p", vec![at(0, 0, 2560, 1440), at(320, 1440, 1920, 1080)]),
            ("bottom-aligned beside a 4K", vec![at(0, 0, 3840, 2160), at(3840, 1080, 1920, 1080)]),
            ("bottom-aligned beside a portrait one", vec![at(0, 0, 1080, 1920), at(1080, 840, 1920, 1080)]),
            ("bottom-aligned beside a 1440p", vec![at(0, 0, 2560, 1440), at(2560, 360, 1920, 1080)]),
            ("left of and above the main one", vec![full, at(-2560, -1440, 2560, 1440), at(0, -1080, 1920, 1080)]),
        ];
        for (name, screens) in layouts {
            for &game in &screens {
                assert!(sees(&screens, false, game), "{name}: a game on {game:?}, no marks up");
                assert!(sees(&screens, true, game), "{name}: a game on {game:?}, its marks up");
                assert_eq!(glance_pieces(&screens, Some(game)).unwrap().2.len(), 1, "{name}: only its own screen then");
            }
        }
    }

    #[test]
    fn a_game_in_a_window_is_seen_and_a_low_one_while_its_marks_are_up() {
        let screens = [at(0, 0, 1920, 1080), at(-1920, 200, 1920, 1080)];
        assert!(sees(&screens, false, at(-1800, 260, 1280, 720)));
        // Low on its screen: its title is under the screen's top 40 %, and still in the glance once a check found it.
        let low = at(-1800, 540, 1280, 720);
        assert!(sees(&screens, true, low));
        let (_, height, pieces) = glance_pieces(&screens, Some(low)).unwrap();
        assert_eq!((pieces[0].from.left, height), (-1920, 628));
        // Partly off its screen: its rows stay on the screen. Off them all (a screen unplugged): every screen.
        assert_eq!(glance_pieces(&screens, Some(at(100, 700, 1280, 720))).unwrap().1, 988);
        assert_eq!(glance_pieces(&screens, Some(at(9000, 0, 1920, 1080))).unwrap().2.len(), 2);
    }

    /// One screen costs what it did; two of a size the same pixels, however they stand.
    #[test]
    fn a_glance_copies_no_more_than_the_top_of_each_screen() {
        let pixels = |screens: &[VirtualScreen]| glance_pieces(screens, None).map(|(width, height, _)| width * height);
        let one = at(0, 0, 1920, 1080);
        assert_eq!(pixels(&[one]), Some(1920 * 432));
        assert_eq!(glance_pieces(&[one], None).unwrap().2, [Piece { from: at(0, 0, 1920, 432), x: 0 }]);
        assert_eq!(pixels(&[one, at(1920, 0, 1920, 1080)]), Some(3840 * 432));
        assert_eq!(pixels(&[one, at(0, 1080, 1920, 1080)]), Some(3840 * 432));
        assert_eq!(pixels(&[at(0, 0, 3840, 2160), at(3840, 1080, 1920, 1080)]), Some(5760 * 864));
        assert_eq!(glance_pieces(&[], None), None);
        assert_eq!(glance_pieces(&[at(0, 0, 0, 0)], None), None);
    }

    #[test]
    fn the_pointers_screen_is_found_in_either_copy() {
        let screens = [at(0, 0, 1920, 1080), at(-2560, -360, 2560, 1440)];
        assert_eq!(part_under((5, 5), &screens, false), Some(at(2560, 360, 1920, 1080)));
        assert_eq!(part_under((-5, -5), &screens, false), Some(at(0, 0, 2560, 1440)));
        assert_eq!(part_under((5, 5), &screens, true), Some(at(0, 0, 1920, 432)));
        assert_eq!(part_under((-5, -5), &screens, true), Some(at(1920, 0, 2560, 576)));
        assert_eq!(part_under((9000, 0), &screens, true), None);
    }

    #[test]
    fn a_part_is_black_only_when_all_of_it_is() {
        let mut frame = Frame { width: 4, height: 2, rgb: vec![0; 24] };
        assert!(frame.black(at(0, 0, 4, 2)));
        frame.rgb[3 * 5] = 1;
        assert!(!frame.black(at(0, 0, 4, 2)));
        assert!(frame.black(at(2, 0, 2, 2)), "the other screen's part");
        assert!(!frame.black(at(2, 0, 3, 2)) && !frame.black(at(-1, 0, 2, 2)) && !frame.black(at(0, 0, 0, 2)), "not in the frame");
    }

    #[test]
    fn rounding_matches_python() {
        // round(2.5) == 2, round(3.5) == 4, round(0.5) == 0.
        assert_eq!((round_half_even(2.5), round_half_even(3.5), round_half_even(0.5), round_half_even(2.4)), (2.0, 4.0, 0.0, 2.0));
        // 1.25 rows of 0.05: round(25 * 0.05) == 1.
        let small = VirtualScreen { left: 0, top: 0, width: 4, height: 25 };
        assert_eq!(small.band_height(0.05), Some(1));
    }

    #[test]
    fn bgra_becomes_rgb() {
        let frame = Frame::from_bgra(2, 1, &[1, 2, 3, 255, 10, 20, 30, 0]);
        assert_eq!(frame.rgb, vec![3, 2, 1, 30, 20, 10]);
        assert_eq!(frame.pixel(1, 0), [30, 20, 10]);
    }

    proptest! {
        #[test]
        fn band_stays_inside_the_screen(height in 1i32..10_000, fraction in -2.0f64..3.0) {
            let screen = VirtualScreen { left: 0, top: 0, width: 10, height };
            let rows = screen.band_height(fraction).unwrap();
            prop_assert!(rows >= 1 && rows <= height);
        }

        #[test]
        fn bgra_keeps_every_pixel(width in 1usize..16, height in 1usize..16, seed in any::<u8>()) {
            let bgra: Vec<u8> = (0..width * height * 4).map(|i| (i as u8).wrapping_mul(seed)).collect();
            let frame = Frame::from_bgra(width, height, &bgra);
            prop_assert_eq!(frame.rgb.len(), width * height * 3);
            let last = width * height - 1;
            prop_assert_eq!(frame.pixel(last % width, last / width), [bgra[last * 4 + 2], bgra[last * 4 + 1], bgra[last * 4]]);
        }
    }
}
