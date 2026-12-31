//! File windows (save / choose) that never open inside the UI's own drawing.
//!
//! A blocking file window opened from a button runs the system's event loop
//! while the UI is still in the middle of a frame. In a Mac plug-in, the next
//! mouse move then reaches the plug-in window while it's already in use, which
//! panics and takes the DAW down. So a worker thread asks for the window, and
//! the UI picks up the answer on a later frame.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

const AUDIO: &[&str] = &["wav", "flac", "aif", "aiff", "ogg", "mp3", "m4a", "mp4", "aac"];

/// What a file window is for, and what to do with its answer.
pub enum Ask {
    /// Save this MIDI file (suggested name, contents).
    SaveMidi(String, Vec<u8>),
    /// A recording for "Listen to a song".
    Song,
    /// A folder of drum samples.
    SampleFolder,
    /// A closed hi-hat sample.
    Hat,
    /// Drum plug-in key maps.
    DrumMaps,
}

pub enum Answer {
    Files(Ask, Vec<PathBuf>),
    Cancelled,
    /// The system couldn't open a file window.
    Failed(Ask),
}

/// A file window that's open now.
pub struct Dialog {
    ask: Option<Ask>,
    rx: Receiver<Option<Vec<PathBuf>>>,
}

impl Dialog {
    /// Open the window; `wake` is called when it closes.
    pub fn open(ask: Ask, wake: impl Fn() + Send + 'static) -> Dialog {
        let kind = match &ask {
            Ask::SaveMidi(name, _) => Kind::Save(name.clone()),
            Ask::Song | Ask::Hat => Kind::Audio,
            Ask::SampleFolder => Kind::Folder,
            Ask::DrumMaps => Kind::Maps,
        };
        Dialog::with(ask, wake, move || show(kind))
    }

    fn with(ask: Ask, wake: impl Fn() + Send + 'static, show: impl FnOnce() -> Option<Vec<PathBuf>> + Send + 'static) -> Dialog {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            // if `show` panics, `tx` is dropped unsent and poll() reports Failed
            let _tx_dropped_on_panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let _ = tx.send(show());
            }));
            wake();
        });
        Dialog { ask: Some(ask), rx }
    }

    /// The answer, once the window has closed (given once).
    pub fn poll(&mut self) -> Option<Answer> {
        let got = match self.rx.try_recv() {
            Ok(files) => files,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => return self.ask.take().map(Answer::Failed),
        };
        let ask = self.ask.take()?;
        Some(match got {
            Some(files) if !files.is_empty() => Answer::Files(ask, files),
            _ => Answer::Cancelled,
        })
    }
}

#[derive(Clone)]
enum Kind {
    Save(String),
    Audio,
    Folder,
    Maps,
}

/// Runs on the worker thread; waits there until the window closes.
fn show(kind: Kind) -> Option<Vec<PathBuf>> {
    // On a Mac the async window is a sheet that doesn't nest an event loop.
    // rfd panics when the host isn't a normal app (some hosts run plug-ins in a
    // helper process); the plain window still works there.
    let k = kind.clone();
    std::panic::catch_unwind(move || show_async(k)).unwrap_or_else(|_| show_blocking(kind))
}

fn show_async(kind: Kind) -> Option<Vec<PathBuf>> {
    let d = rfd::AsyncFileDialog::new();
    let one = |f: Option<rfd::FileHandle>| f.map(|f| vec![f.path().to_path_buf()]);
    match kind {
        Kind::Save(name) => one(pollster::block_on(d.set_file_name(name).add_filter("MIDI file", &["mid"]).save_file())),
        Kind::Audio => one(pollster::block_on(d.add_filter("Audio", AUDIO).pick_file())),
        Kind::Folder => one(pollster::block_on(d.pick_folder())),
        Kind::Maps => pollster::block_on(d.add_filter("Drum key map", &["txt"]).pick_files())
            .map(|v| v.iter().map(|f| f.path().to_path_buf()).collect()),
    }
}

fn show_blocking(kind: Kind) -> Option<Vec<PathBuf>> {
    let d = rfd::FileDialog::new();
    match kind {
        Kind::Save(name) => d.set_file_name(name).add_filter("MIDI file", &["mid"]).save_file().map(|f| vec![f]),
        Kind::Audio => d.add_filter("Audio", AUDIO).pick_file().map(|f| vec![f]),
        Kind::Folder => d.pick_folder().map(|f| vec![f]),
        Kind::Maps => d.add_filter("Drum key map", &["txt"]).pick_files(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(d: &mut Dialog) -> Answer {
        for _ in 0..500 {
            if let Some(a) = d.poll() {
                return a;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("no answer");
    }

    /// The UI keeps drawing while the window is open, and gets the answer once.
    #[test]
    fn answers_later_and_only_once() {
        let (go, wait_for) = channel::<()>();
        let mut d = Dialog::with(Ask::Song, || (), move || {
            wait_for.recv().unwrap();
            Some(vec!["song.wav".into()])
        });
        assert!(d.poll().is_none(), "still open");
        go.send(()).unwrap();
        assert!(matches!(wait(&mut d), Answer::Files(Ask::Song, f) if f == [PathBuf::from("song.wav")]));
        assert!(d.poll().is_none());
    }

    #[test]
    fn cancel_and_failure_are_told_apart() {
        assert!(matches!(wait(&mut Dialog::with(Ask::Hat, || (), || None)), Answer::Cancelled));
        // a failed save hands the MIDI back, so it can be saved elsewhere
        let mut d = Dialog::with(Ask::SaveMidi("a.mid".into(), vec![1]), || (), || panic!("no window here (expected in this test)"));
        assert!(matches!(wait(&mut d), Answer::Failed(Ask::SaveMidi(n, b)) if n == "a.mid" && b == [1]));
    }
}
