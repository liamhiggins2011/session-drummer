//! The sequencer clock and built-in kit, shared by the standalone app and the plug-in.

use crate::groove::{Ev, Piece, NPIECE, PPQ};
use crate::synth::Kit;
use std::sync::Arc;

pub struct Shared {
    pub events: Arc<Vec<Ev>>,
    pub playing: bool,
    pub pos: f64, // in ticks
    pub tempo: f32,
    pub loop_on: bool,
    pub range: (u32, u32),
    pub volume: f32,
    pub kit: usize,
    pub era: usize,
    pub samples: Option<Arc<crate::samples::SampleKit>>,
    pub big: bool,
    pub sound_on: bool,
    pub midi_on: bool,
    pub last_hit: [f64; NPIECE], // seconds of engine time
    pub clock: f64,
    pub seek: Option<f64>,
    pub audition: Vec<(Piece, u8)>,
    pub audio_ok: bool,
    pub level: f32,
    /// Plug-in only: tempo reported by the host while it is running.
    pub host_tempo: Option<f32>,
    /// Plug-in only: start/stop and position follow the host's transport.
    pub follow_host: bool,
    /// Closed hi-hat source (samples::HAT_*) and its recordings for built-in / custom.
    pub hat_mode: u8,
    pub hat_layers: Option<Arc<Vec<crate::samples::Layer>>>,
    /// Mixer: level / pan / mute / solo per kit group (groove::GROUPS).
    pub mix: [crate::synth::Channel; 6],
    /// Plug-in only: per-group level automated by the host (1 = unchanged).
    pub trim: [f32; 6],
}


impl Shared {
    pub fn new() -> Shared {
        Shared {
            events: Arc::new(Vec::new()),
            playing: false,
            pos: 0.0,
            tempo: 110.0,
            loop_on: true,
            range: (0, 1),
            volume: 0.8,
            kit: 0,
            era: 3,
            samples: None,
            big: false,
            sound_on: true,
            midi_on: true,
            last_hit: [-10.0; NPIECE],
            clock: 0.0,
            seek: None,
            audition: Vec::new(),
            audio_ok: false,
            level: 0.0,
            host_tempo: None,
            follow_host: true,
            hat_mode: crate::samples::HAT_KIT,
            hat_layers: None,
            mix: [crate::synth::Channel::default(); 6],
            trim: [1.0; 6],
        }
    }
}

pub struct Player {
    pub kit: Kit,
    cursor: usize,
    events_ptr: usize,
    /// When set, `process` also fills `stems`: each kit group (groove::GROUPS)
    /// dry and in stereo, 12 interleaved channels per frame.
    pub want_stems: bool,
    pub stems: Vec<f32>,
}

/// What the player wants sent out as MIDI, tagged with the frame it happens on.
#[derive(Clone, Copy, Debug)]
pub enum Out {
    Note(u8, u8),
    AllOff,
}


impl Player {
    pub fn new() -> Player {
        Player { kit: Kit::new(), cursor: 0, events_ptr: 0, want_stems: false, stems: Vec::new() }
    }

    /// Re-find the next event after an outside position change.
    pub fn resync(&mut self, sh: &Shared) {
        self.cursor = sh.events.partition_point(|e| (e.tick as f64) < sh.pos);
    }

    pub fn process(&mut self, sh: &mut Shared, sr: f32, out: &mut [f32], channels: usize, emit: &mut dyn FnMut(usize, Out)) {
        let frames = out.len() / channels.max(1);
        let events = sh.events.clone();
        let ptr = Arc::as_ptr(&events) as usize;
        if ptr != self.events_ptr {
            self.events_ptr = ptr;
            self.cursor = events.partition_point(|e| (e.tick as f64) < sh.pos);
        }
        if let Some(p) = sh.seek.take() {
            sh.pos = p;
            self.cursor = events.partition_point(|e| (e.tick as f64) < sh.pos);
        }
        for (piece, vel) in std::mem::take(&mut sh.audition) {
            self.fire(sh, piece, vel, 0, emit);
        }
        if self.kit.samples.as_ref().map(Arc::as_ptr) != sh.samples.as_ref().map(Arc::as_ptr) {
            self.kit.samples = sh.samples.clone();
        }
        self.kit.big = sh.big;
        self.kit.hat_mode = sh.hat_mode;
        self.kit.mix = sh.mix;
        self.kit.trim = sh.trim;
        if self.want_stems {
            self.stems.clear();
            self.stems.resize(frames * 12, 0.0);
        }
        if self.kit.hat_layers.as_ref().map(Arc::as_ptr) != sh.hat_layers.as_ref().map(Arc::as_ptr) {
            self.kit.hat_layers = sh.hat_layers.clone();
        }
        let ticks_per_sample = sh.tempo as f64 / 60.0 * PPQ as f64 / sr as f64;
        let mut peak = 0f32;
        for f in 0..frames {
            if sh.playing {
                while self.cursor < events.len() && (events[self.cursor].tick as f64) <= sh.pos {
                    let e = events[self.cursor];
                    if e.tick >= sh.range.0 {
                        self.fire(sh, e.piece, e.vel, f, emit);
                    }
                    self.cursor += 1;
                }
                sh.pos += ticks_per_sample;
                if sh.pos >= sh.range.1 as f64 {
                    if sh.loop_on {
                        sh.pos = sh.range.0 as f64;
                    } else {
                        sh.playing = false;
                        sh.pos = sh.range.0 as f64;
                        emit(f, Out::AllOff);
                    }
                    self.cursor = events.partition_point(|e| (e.tick as f64) < sh.pos);
                }
            }
            let (l, r) = self.kit.next(sr, sh.era);
            let g = sh.volume * 0.55;
            let (l, r) = ((l * g).tanh(), (r * g).tanh());
            if self.want_stems {
                for (k, (a, b)) in self.kit.stems.iter().enumerate() {
                    self.stems[f * 12 + k * 2] = (a * g).tanh();
                    self.stems[f * 12 + k * 2 + 1] = (b * g).tanh();
                }
            }
            peak = peak.max(l.abs()).max(r.abs());
            let base = f * channels;
            if channels >= 2 {
                out[base] = l;
                out[base + 1] = r;
                for c in 2..channels {
                    out[base + c] = 0.0;
                }
            } else if channels == 1 {
                out[base] = (l + r) * 0.5;
            }
        }
        sh.clock += frames as f64 / sr as f64;
        sh.level = sh.level * 0.8 + peak * 0.2;
    }

    fn fire(&mut self, sh: &mut Shared, piece: Piece, vel: u8, frame: usize, emit: &mut dyn FnMut(usize, Out)) {
        if sh.sound_on {
            self.kit.trigger(piece, vel, sh.kit, sh.era);
        }
        if sh.midi_on {
            emit(frame, Out::Note(piece.note(), vel));
        }
        sh.last_hit[piece.idx()] = sh.clock;
    }
}

