//! The 准备案件还原 guess against the button measured on real captures (golden/buttons.json, from
//! tools/rust_golden_buttons.py): the ring is drawn on this guess whenever the snap has no drawn button to hold on to
//! (while it fades in), so it must sit on the button, not above it. The lines are the ones the Python reader read on
//! each lobby-corpus frame (golden/frame_*.json), so this runs without the pictures.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use lobby::{find_anchor, OcrLine};
use serde::Deserialize;

#[derive(Deserialize)]
struct Line {
    text: String,
    confidence: f64,
    #[serde(rename = "box")]
    bbox: [f64; 4],
}

#[derive(Deserialize)]
struct Frame {
    frame: u32,
    width: i64,
    height: i64,
    lines: Vec<Line>,
}

#[derive(Deserialize)]
struct Buttons {
    buttons: BTreeMap<String, [i64; 4]>,
}

fn golden() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn middle(b: &[i64; 4]) -> (f64, f64) {
    ((b[0] + b[2]) as f64 / 2.0, (b[1] + b[3]) as f64 / 2.0)
}

#[test]
fn the_guess_sits_on_the_drawn_button() {
    let text = fs::read_to_string(golden().join("buttons.json")).expect("buttons.json");
    let measured: Buttons = serde_json::from_str(&text).expect("parse");
    assert!(measured.buttons.len() >= 40, "measured buttons: {}", measured.buttons.len());
    let mut lows = Vec::new();
    for (number, button) in &measured.buttons {
        let path = golden().join(format!("frame_{:03}.json", number.parse::<u32>().unwrap()));
        let frame: Frame = serde_json::from_str(&fs::read_to_string(&path).expect("frame")).expect("parse");
        let lines: Vec<OcrLine> =
            frame.lines.iter().map(|l| OcrLine::new(l.text.clone(), l.confidence, l.bbox)).collect();
        let anchor = find_anchor(&lines, frame.width, frame.height);
        let guess = anchor.button_box.unwrap_or_else(|| panic!("frame {} has no button guess", frame.frame));
        let ((gx, gy), (bx, by)) = (middle(&guess), middle(button));
        let n = frame.frame;
        assert!((gx - bx).abs() <= 4.0, "frame {n}: guess {guess:?} button {button:?} across");
        assert!((gy - by).abs() <= 4.0, "frame {n}: guess {guess:?} button {button:?} down");
        let (gw, gh, bw, bh) = (guess[2] - guess[0], guess[3] - guess[1], button[2] - button[0], button[3] - button[1]);
        assert!((gw - bw).abs() <= 3 && (gh - bh).abs() <= 3, "frame {n}: guess {guess:?} button {button:?} size");
        lows.push(gy - by);
    }
    // The old guess sat 5.5 px above the button's middle on these 1080p frames (the ring drawn high); now none.
    lows.sort_by(f64::total_cmp);
    let median = lows[lows.len() / 2];
    assert!(median.abs() <= 1.0, "the guess's middle is {median} px off the button's on the median frame");
}
