//! WAV in and out: integer PCM only (a float WAV is for the decoder).

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

/// A WAV's integer samples, interleaved, as read (8-bit made signed, as hound does: the byte less 128).
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    pub channels: u16,
    pub rate: u32,
    /// Bytes per sample: 1 to 4.
    pub width: u16,
    /// Frames the file holds: what its header says, but never more than its size has room for.
    pub frames: u64,
    pub samples: Vec<i32>,
}

#[derive(Debug)]
pub enum WavError {
    /// Not a WAV `wave` reads: float samples, a broken header. The decoder may still read it.
    Format(String),
    /// The file cannot be opened.
    Io(std::io::Error),
}

/// What a WAV's header says of its samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    pub channels: u16,
    pub rate: u32,
    pub width: u16,
    pub frames: u64,
}

/// Frames read at a time.
const BLOCK: usize = 65536;

/// Read an integer PCM WAV, at most `max_seconds` of it; a file shorter than its header says gives what it has.
pub fn read(path: &Path, max_seconds: Option<u32>) -> Result<Pcm, WavError> {
    let mut samples = Vec::new();
    let Head { channels, rate, width, frames } = read_blocks(path, max_seconds, |_, block| samples.extend_from_slice(block))?;
    Ok(Pcm { channels, rate, width, frames, samples })
}

/// As [`read`], the samples given to `each` a block of whole frames at a time, so a long file is never all in memory.
pub fn read_blocks(path: &Path, max_seconds: Option<u32>, mut each: impl FnMut(&Head, &[i32])) -> Result<Head, WavError> {
    let file = File::open(path).map_err(WavError::Io)?;
    let size = file.metadata().map_err(WavError::Io)?.len();
    let reader = hound::WavReader::new(BufReader::new(file)).map_err(|e| match e {
        hound::Error::IoError(io) if io.kind() != std::io::ErrorKind::UnexpectedEof => WavError::Io(io),
        other => WavError::Format(other.to_string()),
    })?;
    let spec = reader.spec();
    if spec.sample_format != hound::SampleFormat::Int {
        return Err(WavError::Format("float samples".into()));
    }
    let width = spec.bits_per_sample.div_ceil(8);
    let channels = usize::from(spec.channels.max(1));
    // A WAV written to a pipe says 4 GB, as its length was not known yet: the header is never believed past the file.
    let room = size / (u64::from(width.max(1)) * channels as u64);
    let head = Head { channels: spec.channels, rate: spec.sample_rate, width, frames: u64::from(reader.duration()).min(room) };
    let mut left = max_seconds.map_or(head.frames, |s| head.frames.min(u64::from(s) * u64::from(head.rate)));
    let mut samples = reader.into_samples::<i32>().map_while(Result::ok);
    let mut block = Vec::with_capacity(BLOCK.min(left as usize) * channels);
    while left > 0 {
        let frames = left.min(BLOCK as u64) as usize;
        block.clear();
        block.extend(samples.by_ref().take(frames * channels));
        let whole = block.len() / channels;
        each(&head, &block[..whole * channels]);
        if whole < frames {
            break;
        }
        left -= frames as u64;
    }
    Ok(head)
}

/// Write 16-bit samples, interleaved, as a PCM WAV.
pub fn write(path: &Path, channels: u16, rate: u32, samples: &[i16]) -> std::io::Result<()> {
    let spec = hound::WavSpec { channels, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let to_io = |e: hound::Error| match e {
        hound::Error::IoError(io) => io,
        other => std::io::Error::other(other.to_string()),
    };
    let mut writer = hound::WavWriter::create(path, spec).map_err(to_io)?;
    let mut fast = writer.get_i16_writer(samples.len() as u32);
    for &s in samples {
        fast.write_sample(s);
    }
    fast.flush().map_err(to_io)?;
    writer.finalize().map_err(to_io)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mono 8-bit WAV of `data` whose header says it holds `says` bytes.
    fn u8_wav(rate: u32, says: u32, data: &[u8]) -> Vec<u8> {
        let mut wav = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        wav.extend([rate.to_le_bytes(), rate.to_le_bytes(), [1, 0, 8, 0], *b"data", says.to_le_bytes()].concat());
        wav.extend(data);
        wav
    }

    /// ffmpeg's 8-bit WAV into a pipe: a length of 0xFFFFFFFF asked for 17 GB, and the app was gone.
    #[test]
    fn a_header_that_says_4_gb_asks_for_no_more_than_the_file() {
        let path = std::env::temp_dir().join(format!("sound-piped-{}.wav", std::process::id()));
        std::fs::write(&path, u8_wav(8000, u32::MAX, &[200; 16000])).unwrap();
        let (pcm, decoded) = (read(&path, None).unwrap(), crate::decode(&path).unwrap());
        std::fs::remove_file(&path).unwrap();
        assert_eq!((pcm.samples.len(), pcm.samples[0]), (16000, 72));
        assert!(pcm.frames < 17000 && pcm.samples.capacity() < 1 << 20, "{} frames, {}", pcm.frames, pcm.samples.capacity());
        assert_eq!((decoded.seconds, decoded.cut), (2.0, false), "heard whole");
    }

    /// Two hours to keep ten minutes took 3 GB.
    #[test]
    fn a_long_file_is_read_no_further_than_what_is_kept() {
        let path = std::env::temp_dir().join(format!("sound-long-{}.wav", std::process::id()));
        std::fs::write(&path, u8_wav(1000, 7_200_000, &vec![200; 7_200_000])).unwrap();
        let (mut read, mut biggest) = (0, 0);
        let head = read_blocks(&path, Some(600), |_, block| {
            read += block.len();
            biggest = biggest.max(block.len());
        });
        let decoded = crate::decode(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!((head.unwrap().frames, read), (7_200_000, 600_000));
        assert!(biggest <= BLOCK, "a block at a time: {biggest}");
        assert_eq!((decoded.seconds, decoded.cut), (600.0, true));
    }
}
