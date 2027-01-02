//! Windows' speakers through rodio. A stream is opened for each sound, on the device Windows plays on then (as
//! winsound's PlaySound does), and closed once the sound has played: a stream kept open goes silent for good when its
//! headphones are unplugged and come back, and keeps the PC from going to sleep by itself. It lives on a thread of its
//! own (rodio's stream cannot move between threads), and never opens in tests (the Gate holds it back).
#![cfg_attr(not(windows), allow(dead_code))]

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use crate::tunes::Clip;

/// How long the stream stays open after the sound's last sample was due: what Windows still holds is heard to its end.
const TAIL: Duration = Duration::from_millis(500);

/// Where a sound is played: a stream opened for it, silent as soon as it is dropped. None: no speakers, nothing plays.
trait Line {
    type Playing;
    fn open(&mut self, clip: Clip) -> Option<Self::Playing>;
}

/// The sound thread: a clip plays, None stops the one playing, until the sender is gone.
fn serve<L: Line>(asked: &Receiver<Option<Clip>>, line: &mut L, tail: Duration) {
    let mut playing: Option<(L::Playing, Instant)> = None;
    loop {
        let mut next = match &playing {
            Some((_, until)) => asked.recv_timeout(until.saturating_duration_since(Instant::now())),
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        // Asked again meanwhile: only the newest is heard, so only it is opened.
        while let Ok(newer) = asked.try_recv() {
            next = Ok(newer);
        }
        // A new sound stops the one playing, as winsound's SND_ASYNC does; one that has played is closed.
        drop(playing.take());
        match next {
            Ok(Some(clip)) => {
                let length = Duration::try_from_secs_f64(clip.seconds()).unwrap_or_default();
                playing = line.open(clip).map(|stream| (stream, Instant::now() + length + tail));
            }
            Ok(None) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// `clip` to the sound thread, started with the first sound, and anew if the last one died (its speakers' driver
/// panicked as they were unplugged, say): a dead one would leave every later sound silent.
fn ask(thread: &mut Option<Sender<Option<Clip>>>, clip: Option<Clip>, start: impl FnOnce() -> Option<Sender<Option<Clip>>>) {
    let unheard = match thread {
        Some(tx) => match tx.send(clip) {
            Ok(()) => return,
            Err(unheard) => unheard.0,
        },
        None => clip,
    };
    *thread = start();
    if let Some(tx) = thread {
        let _ = tx.send(unheard);
    }
}

#[cfg(windows)]
pub use self::speakers::Speakers;

#[cfg(windows)]
mod speakers {
    use super::{ask, serve, Clip, Line, TAIL};
    use crate::music::Output;
    use std::sync::mpsc::{channel, Sender};

    #[derive(Default)]
    pub struct Speakers {
        tx: Option<Sender<Option<Clip>>>,
    }

    /// Windows' default output device now, or any that opens when it will not.
    struct Windows;

    impl Line for Windows {
        /// The sink first: dropped before its stream, it stops at once.
        type Playing = (rodio::Sink, rodio::OutputStream);

        fn open(&mut self, clip: Clip) -> Option<Self::Playing> {
            let (stream, handle) = rodio::OutputStream::try_default().ok()?;
            let sink = rodio::Sink::try_new(&handle).ok()?;
            sink.append(rodio::buffer::SamplesBuffer::new(clip.channels, clip.rate, clip.samples));
            Some((sink, stream))
        }
    }

    impl Output for Speakers {
        fn play(&mut self, clip: Option<Clip>) {
            ask(&mut self.tx, clip, || {
                let (tx, rx) = channel::<Option<Clip>>();
                let sounds = move || serve(&rx, &mut Windows, TAIL);
                std::thread::Builder::new().name("sound".into()).spawn(sounds).ok().map(|_| tx)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::channel;
    use std::sync::Arc;

    /// Speakers that note each stream opened and closed, by the clip's first sample.
    struct Fake(Sender<(&'static str, i16)>, Arc<AtomicBool>);

    struct Open(Sender<(&'static str, i16)>, i16);

    impl Drop for Open {
        fn drop(&mut self) {
            let _ = self.0.send(("closed", self.1));
        }
    }

    impl Line for Fake {
        type Playing = Open;
        fn open(&mut self, clip: Clip) -> Option<Open> {
            if !self.1.load(Ordering::SeqCst) {
                return None;
            }
            let _ = self.0.send(("open", clip.samples[0]));
            Some(Open(self.0.clone(), clip.samples[0]))
        }
    }

    /// A clip `ms` long whose samples say `which`.
    fn clip(which: i16, ms: usize) -> Option<Clip> {
        Some(Clip { channels: 1, rate: 1000, samples: vec![which; ms] })
    }

    struct Rig {
        ask: Sender<Option<Clip>>,
        said: Receiver<(&'static str, i16)>,
        plugged: Arc<AtomicBool>,
    }

    fn rig(tail: u64) -> Rig {
        let ((ask, asked), (note, said)) = (channel(), channel());
        let plugged = Arc::new(AtomicBool::new(true));
        let mut line = Fake(note, plugged.clone());
        std::thread::spawn(move || serve(&asked, &mut line, Duration::from_millis(tail)));
        Rig { ask, said, plugged }
    }

    impl Rig {
        fn next(&self) -> (&'static str, i16) {
            self.said.recv_timeout(Duration::from_secs(5)).expect("the sound thread did something")
        }
    }

    #[test]
    fn a_stream_closes_once_its_sound_has_played_and_not_before() {
        let rig = rig(100);
        let started = Instant::now();
        rig.ask.send(clip(1, 200)).unwrap();
        assert_eq!(rig.next(), ("open", 1));
        assert_eq!(rig.next(), ("closed", 1), "nothing keeps the PC awake after it");
        assert!(started.elapsed() >= Duration::from_millis(300), "to its last sample and the tail: {:?}", started.elapsed());
    }

    /// The headphones were unplugged and are back, the same name as before: a sound never goes into the old stream.
    #[test]
    fn each_sound_gets_a_stream_of_its_own() {
        let rig = rig(0);
        rig.ask.send(clip(1, 20)).unwrap();
        assert_eq!((rig.next(), rig.next()), (("open", 1), ("closed", 1)));
        rig.plugged.store(false, Ordering::SeqCst);
        rig.ask.send(clip(2, 20)).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        rig.plugged.store(true, Ordering::SeqCst);
        rig.ask.send(clip(3, 20)).unwrap();
        assert_eq!(rig.next(), ("open", 3), "none plays with nothing plugged in, and the next one does");
    }

    #[test]
    fn a_second_sound_takes_over_and_plays_to_its_own_end() {
        let rig = rig(0);
        rig.ask.send(clip(1, 400)).unwrap();
        assert_eq!(rig.next(), ("open", 1));
        std::thread::sleep(Duration::from_millis(200));
        let second = Instant::now();
        rig.ask.send(clip(2, 400)).unwrap();
        assert_eq!((rig.next(), rig.next()), (("closed", 1), ("open", 2)));
        assert_eq!(rig.next(), ("closed", 2));
        assert!(second.elapsed() >= Duration::from_millis(400), "not cut when the first would have ended: {:?}", second.elapsed());
    }

    #[test]
    fn a_stop_closes_it_at_once() {
        let rig = rig(500);
        rig.ask.send(clip(1, 60_000)).unwrap();
        assert_eq!(rig.next(), ("open", 1));
        let stopped = Instant::now();
        rig.ask.send(None).unwrap();
        assert_eq!(rig.next(), ("closed", 1));
        assert!(stopped.elapsed() < Duration::from_secs(1), "{:?}", stopped.elapsed());
    }

    #[test]
    fn a_sound_thread_that_died_is_started_again() {
        let (mut thread, mut heard) = (None, Vec::new());
        for which in 1..=3 {
            let mut started = None;
            ask(&mut thread, clip(which, 1), || {
                let (tx, rx) = channel();
                started = Some(rx);
                Some(tx)
            });
            // Its receiver is gone by the next sound: the thread died.
            heard.push(started.and_then(|rx| rx.recv().unwrap()).map(|clip| clip.samples[0]));
        }
        assert_eq!(heard, [Some(1), Some(2), Some(3)]);
    }
}
