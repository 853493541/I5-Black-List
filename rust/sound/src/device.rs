//! Windows' speakers through rodio. The stream lives on a thread of its own (rodio's stream cannot move between
//! threads); it is opened on the first sound heard, never at start, and never in tests (the Gate holds it back).
//! Each sound goes to the device Windows plays on now, as winsound's PlaySound does: headphones plugged in after
//! the first sound get the next one.

#[cfg(windows)]
use std::sync::mpsc::{channel, Sender};

#[cfg(windows)]
use crate::music::Output;
#[cfg(windows)]
use crate::tunes::Clip;

/// Whether the next sound needs the stream opened again: none is open, or Windows' default device is another one
/// than the open stream's (`None`: no default device, so nothing plays and the old stream is let go).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn reopen(open: Option<&str>, default: Option<&str>) -> bool {
    match (open, default) {
        (Some(open), Some(default)) => open != default,
        (None, None) => false,
        _ => true,
    }
}

#[cfg(windows)]
#[derive(Default)]
pub struct Speakers {
    tx: Option<Sender<Option<Clip>>>,
}

/// Windows' default output device and its name.
#[cfg(windows)]
fn default_device() -> Option<(rodio::Device, String)> {
    use rodio::cpal::traits::HostTrait as _;
    use rodio::DeviceTrait as _;
    let device = rodio::cpal::default_host().default_output_device()?;
    let name = device.name().ok()?;
    Some((device, name))
}

/// A stream on that device, or on any that opens when it will not (rodio's try_default).
#[cfg(windows)]
fn open_on(device: &rodio::Device) -> Option<(rodio::OutputStream, rodio::OutputStreamHandle)> {
    rodio::OutputStream::try_from_device(device).or_else(|_| rodio::OutputStream::try_default()).ok()
}

#[cfg(windows)]
impl Output for Speakers {
    fn play(&mut self, clip: Option<Clip>) {
        if self.tx.is_none() {
            let (tx, rx) = channel::<Option<Clip>>();
            let spawned = std::thread::Builder::new().name("sound".into()).spawn(move || {
                // The stream and the default device's name it was opened for. No speakers: the sound is dropped, as
                // winsound plays nothing there, and the next one looks again.
                let mut open: Option<(String, rodio::OutputStream, rodio::OutputStreamHandle)> = None;
                let mut current: Option<rodio::Sink> = None;
                while let Ok(next) = rx.recv() {
                    // A new sound stops the one playing, as winsound's SND_ASYNC does.
                    drop(current.take());
                    let Some(clip) = next else { continue };
                    let default = default_device();
                    if reopen(open.as_ref().map(|(name, ..)| name.as_str()), default.as_ref().map(|(_, name)| name.as_str())) {
                        // The old stream is closed before the new one opens.
                        drop(open.take());
                        open = default.and_then(|(device, name)| open_on(&device).map(|(stream, handle)| (name, stream, handle)));
                    }
                    if let Some((_, _, handle)) = &open {
                        if let Ok(sink) = rodio::Sink::try_new(handle) {
                            sink.append(rodio::buffer::SamplesBuffer::new(clip.channels, clip.rate, clip.samples));
                            current = Some(sink);
                        }
                    }
                }
            });
            if spawned.is_err() {
                return;
            }
            self.tx = Some(tx);
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(clip);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::reopen;

    #[test]
    fn the_stream_follows_the_default_device() {
        // The first sound opens one; the same speakers keep it.
        assert!(reopen(None, Some("Speakers")));
        assert!(!reopen(Some("Speakers"), Some("Speakers")));
        // Headphones plugged in later become the default: the next sound plays there.
        assert!(reopen(Some("Speakers"), Some("Headphones")));
        // Every device unplugged: the old stream is let go; with none open and none there, nothing is tried.
        assert!(reopen(Some("Headphones"), None));
        assert!(!reopen(None, None));
    }
}
