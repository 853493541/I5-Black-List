//! Files cut short or damaged, as 上传 may be given: each is read or refused in the player's words, and none closes
//! the app.

use std::path::{Path, PathBuf};

use sound::decode;

/// A 1.2 s tone, made by ffmpeg (Vorbis, as a downloaded video's sound).
const WEBM: &[u8] = include_bytes!("fixtures/tone.webm");

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sound-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        std::fs::write(self.0.join(name), bytes).unwrap();
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn refusal(path: &Path) -> String {
    decode(path).expect_err("refused").message().to_string()
}

/// A download not finished: symphonia panics at most lengths.
#[test]
fn a_webm_cut_anywhere_is_read_or_refused() {
    let folder = Folder::new("cut");
    let whole = decode(&folder.file("whole.webm", WEBM)).unwrap();
    assert!((whole.seconds - 1.2).abs() < 0.05, "{} s", whole.seconds);
    for length in (1..WEBM.len()).step_by(7) {
        match decode(&folder.file("cut.webm", &WEBM[..length])) {
            Ok(read) => assert!(read.seconds <= whole.seconds, "{length}: {} s", read.seconds),
            Err(error) => assert_eq!(error.message(), "这个视频里没有能放的声音", "{length}"),
        }
    }
    assert_eq!(refusal(&folder.file("cut.mkv", &WEBM[..3775])), "这个视频里没有能放的声音");
}

#[test]
fn a_wav_of_0_hz_or_no_channels_is_refused() {
    let folder = Folder::new("zero");
    let wav = |channels: u16, rate: u32| {
        let head = [*b"RIFF", 4036u32.to_le_bytes(), *b"WAVE", *b"fmt ", 16u32.to_le_bytes()].concat();
        let format = [[1, 0], channels.to_le_bytes()].concat();
        let rest = [rate.to_le_bytes(), (rate * 2).to_le_bytes(), [2, 0, 16, 0], *b"data", 4000u32.to_le_bytes()].concat();
        [head, format, rest, vec![9; 4000]].concat()
    };
    for (channels, rate) in [(1, 0), (0, 44100), (0, 0)] {
        assert_eq!(refusal(&folder.file("zero.wav", &wav(channels, rate))), "这个文件放不了", "{channels} channels, {rate} Hz");
    }
}
