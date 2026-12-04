//! The box the ring is drawn on (snap_button_box from the lobby's guess), against where 准备案件还原 is:
//! - on the reference lobby in git, from a guess that is off, it lands on the button;
//! - on the pale smoke the button fades in from, which spreads up toward 准备就绪, it keeps the guess instead of
//!   centering the ring on the smoke;
//! - with the lobby corpus (LOBBY_CORPUS, the tests/lobby_corpus folder of the data/lobby-corpus branch; skipped without
//!   it) every frame's ring box sits on the button: where it is drawn, as measured (lobby/tests/golden/buttons.json),
//!   and where it is not yet, under the 准备案件还原 words the reader read, as on the drawn frames.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lobby::anchor::{BUTTON_BOX, REF_H, REF_W};
use lobby::{find_anchor, OcrLine, PxBox};
use opencv::core::Mat;
use opencv::prelude::*;
use opencv::{imgcodecs, imgproc};
use pipeline::pixel::{snap_button_box, Pixels};
use serde_json::Value;

fn rgb(path: &Path) -> (Vec<u8>, usize, usize) {
    let bgr = imgcodecs::imread(path.to_str().unwrap(), imgcodecs::IMREAD_COLOR).unwrap();
    assert!(!bgr.empty(), "read {}", path.display());
    let mut out = Mat::default();
    imgproc::cvt_color_def(&bgr, &mut out, imgproc::COLOR_BGR2RGB).unwrap();
    (out.data_bytes().unwrap().to_vec(), out.cols() as usize, out.rows() as usize)
}

fn middle(b: &PxBox) -> (f64, f64) {
    ((b[0] + b[2]) as f64 / 2.0, (b[1] + b[3]) as f64 / 2.0)
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_reference_button_is_found_from_a_guess_that_is_off() {
    let (data, width, height) = rgb(&repo().join("tests/fixtures/reference-lobby.png"));
    let px = Pixels { data: &data, width, height };
    let guess = [
        (BUTTON_BOX[0] * REF_W).round() as i64,
        (BUTTON_BOX[1] * REF_H).round() as i64,
        (BUTTON_BOX[2] * REF_W).round() as i64,
        (BUTTON_BOX[3] * REF_H).round() as i64,
    ];
    let shifted = [guess[0] - 38, guess[1] - 34, guess[2] - 38, guess[3] - 34];
    for from in [guess, shifted] {
        let got = snap_button_box(&px, Some(from)).unwrap();
        for (g, want) in got.iter().zip([1498, 1518, 2010, 1667]) {
            assert!((g - want).abs() <= 2, "from {from:?}: {got:?}");
        }
    }
}

/// A dark frame with a pale patch at `patch`.
fn frame_with(patch: PxBox, width: usize, height: usize) -> Vec<u8> {
    let mut data = vec![30u8; width * height * 3];
    for y in patch[1]..patch[3] {
        for x in patch[0]..patch[2] {
            let i = (y as usize * width + x as usize) * 3;
            data[i..i + 3].copy_from_slice(&[170, 180, 190]);
        }
    }
    data
}

#[test]
fn smoke_bigger_than_the_button_keeps_the_guess() {
    let (width, height) = (600, 400);
    let guess = [200, 200, 400, 260];
    // The button as drawn, a few px off the guess: snapped onto.
    let drawn = [203, 202, 403, 262];
    let data = frame_with(drawn, width, height);
    let got = snap_button_box(&Pixels { data: &data, width, height }, Some(guess));
    assert_eq!(got, Some(drawn));
    // Smoke 10 % wider and 20 % taller, reaching up: the guess stays.
    let smoke = [190, 182, 410, 262];
    let data = frame_with(smoke, width, height);
    assert_eq!(snap_button_box(&Pixels { data: &data, width, height }, Some(guess)), Some(guess));
}

#[test]
fn every_corpus_ring_box_sits_on_the_button() {
    let Ok(corpus) = std::env::var("LOBBY_CORPUS") else {
        eprintln!("skipped: LOBBY_CORPUS is not set");
        return;
    };
    let corpus = PathBuf::from(corpus);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&corpus)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "jpg"))
        .collect();
    files.sort();
    let golden = repo().join("rust/lobby/tests/golden");
    let measured: BTreeMap<String, [i64; 4]> = serde_json::from_value(
        serde_json::from_str::<Value>(&std::fs::read_to_string(golden.join("buttons.json")).unwrap()).unwrap()["buttons"].clone(),
    )
    .unwrap();
    // How far the 准备案件还原 words' middle sits under the button's, in reference px, on the drawn frames.
    let mut drops = Vec::new();
    let mut rows = Vec::new();
    for entry in std::fs::read_dir(&golden).unwrap() {
        let path = entry.unwrap().path();
        if !path.file_name().unwrap().to_string_lossy().starts_with("frame_") {
            continue;
        }
        let frame: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let n = frame["frame"].as_u64().unwrap() as usize;
        let lines: Vec<OcrLine> = frame["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| {
                let b: Vec<f64> = l["box"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
                OcrLine::new(l["text"].as_str().unwrap().to_string(), l["confidence"].as_f64().unwrap(), [b[0], b[1], b[2], b[3]])
            })
            .collect();
        let anchor = find_anchor(&lines, frame["width"].as_i64().unwrap(), frame["height"].as_i64().unwrap());
        if !anchor.found {
            continue;
        }
        let (data, width, height) = rgb(&files[n - 1]);
        let ring = snap_button_box(&Pixels { data: &data, width, height }, anchor.button_box).unwrap();
        let words = lines.iter().find(|l| l.text.contains("案件还原")).map(|l| (l.bbox[1] + l.bbox[3]) / 2.0);
        if let Some(button) = measured.get(&n.to_string()) {
            let ((rx, ry), (bx, by)) = (middle(&ring), middle(button));
            assert!((rx - bx).abs() <= 2.0 && (ry - by).abs() <= 2.0, "frame {n}: ring {ring:?} button {button:?}");
            if let Some(w) = words {
                drops.push((w - by) / anchor.scale);
            }
        }
        rows.push((n, ring, words, anchor.scale));
    }
    assert!(rows.len() >= 70, "frames: {}", rows.len());
    drops.sort_by(f64::total_cmp);
    let drop = drops[drops.len() / 2];
    let mut checked = 0;
    for (n, ring, words, scale) in rows {
        if let Some(w) = words {
            let off = middle(&ring).1 - (w - drop * scale);
            assert!(off.abs() <= 2.5, "frame {n}: ring {ring:?} is {off:.1} px off the button the words put it at");
            checked += 1;
        }
    }
    assert!(checked >= 40, "frames with the words read: {checked}");
}
