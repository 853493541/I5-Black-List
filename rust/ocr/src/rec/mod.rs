//! Text recognition as PaddleOCR does it, and the name strips made ready for it, read, and the surer of two reads kept.
//! The tests compare with golden data recorded from the old Python app (tools/rust_golden_rec.py).

pub mod ctc;
pub mod names;
pub mod prepare;
mod recognizer;

pub use names::{choose_name_read, read_names};
pub use prepare::{prepare_name_line, prepare_name_line_plain};
pub use recognizer::{ocr_threads, Recognizer};

/// Every error of the recognition path: ONNX Runtime, OpenCV, the model's inference.yml or a file.
pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

/// One read: the text and its mean character probability (numpy's float32 mean, widened to f64).
pub type Read = (String, f64);
