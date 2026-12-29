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
    /// Which MIDI note each drum is sent on (General MIDI unless changed).
    pub drum_map: crate::groove::DrumMap,
    pub last_hit: [f64; NPIECE], // seconds of engine time
    pub clock: f64,
    pub seek: Option<f64>,
    pub audition: Vec<(Piece, u8)>,
    /// The person's own electronic kit, played on this kit's sounds.
    pub pads: Pads,
    pub audio_ok: bool,
    pub level: f32,
    /// Plug-in only: tempo reported by the host while it is running.
    pub host_tempo: Option<f32>,
    /// Plug-in only: start/stop and position follow the host's transport.
    pub follow_host: bool,
    /// Play the Studio Kit (else the Classic Kit) when no sample folder is
    /// chosen, and how this drummer has it set up.
    pub studio: bool,
    pub sound: crate::synth::Sound,
    /// The clearer 0.12 mix of the Classic Kit (`Kit::clear`).
    pub clear: bool,
    /// Closed hi-hat source (samples::HAT_*) and its recordings for built-in / custom.
    pub hat_mode: u8,
    /// Recorded percussion, once decoded, and whether this song uses it (`Perf::natural`).
    pub perc: Option<Arc<crate::samples::PercSet>>,
    pub natural: bool,
    pub hat_layers: Option<Arc<Vec<crate::samples::Layer>>>,
    /// Mixer: level / pan / mute / solo per kit group (groove::GROUPS).
    pub mix: [crate::synth::Channel; 6],
    /// Plug-in only: per-group level automated by the host (1 = unchanged).
    pub trim: [f32; 6],
    /// Plug-in only: a section picked by a MIDI note on the drummer's track.
    /// While set, the player loops that section instead of the song.
    pub cue: Option<Cue>,
    /// Each section's range and hits, ready for a cue (built with the song).
    pub cue_tracks: Arc<Vec<((u32, u32), Arc<Vec<Ev>>)>>,
    /// The song the drummer listened to, played along under the drums.
    pub song: Option<Arc<SongAudio>>,
    pub song_on: bool,
    pub song_vol: f32,
    /// Plug-in only: listening to the song on the Listen input (phase 2).
    pub listen: ListenStatus,
}

/// Which electronic drum kit plays the app's sounds.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum PadChoice {
    /// The first connected device that looks like a drum kit.
    #[default]
    Auto,
    Off,
    Port(String),
}

/// An electronic drum kit connected over MIDI (standalone app only).
#[derive(Clone, Debug, Default)]
pub struct Pads {
    pub choice: PadChoice,
    /// MIDI inputs there are, and the one in use.
    pub inputs: Vec<String>,
    pub connected: Option<String>,
    /// Hits waiting to be played.
    pub hits: Vec<(Piece, u8)>,
    /// The last note that came in, for the window.
    pub last: Option<(u8, Option<Piece>)>,
}

impl Pads {
    /// A MIDI message from the kit.
    pub fn midi(&mut self, msg: &[u8]) {
        let &[status, note, vel, ..] = msg else { return };
        if status & 0xF0 != 0x90 || vel == 0 {
            return;
        }
        let piece = pad_piece(note);
        self.last = Some((note, piece));
        if let Some(p) = piece
            && self.hits.len() < 64
        {
            self.hits.push((p, vel));
        }
    }
}

/// The drum an electronic kit means by a note: General MIDI, plus the extra
/// notes Alesis and Roland kits send for rims and hi-hat positions.
pub fn pad_piece(note: u8) -> Option<Piece> {
    Some(match note {
        35 | 36 => Piece::Kick,
        37 => Piece::SideStick,
        38 | 40 => Piece::Snare,
        39 => Piece::Clap,
        41 | 43 | 58 => Piece::TomFloor,
        45 | 47 => Piece::TomMid,
        48 | 50 => Piece::TomHigh,
        22 | 42 => Piece::HatClosed,
        21 | 44 => Piece::HatPedal,
        23 | 24 => Piece::HatHalf,
        26 | 46 => Piece::HatOpen,
        49 | 57 => Piece::Crash,
        51 | 59 => Piece::Ride,
        53 => Piece::RideBell,
        52 => Piece::China,
        55 => Piece::Splash,
        54 => Piece::Tambourine,
        56 => Piece::Cowbell,
        63 => Piece::CongaHi,
        64 => Piece::CongaLo,
        70 => Piece::Shaker,
        _ => return None,
    })
}

/// What the plug-in's Listen input is doing, for the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ListenStatus {
    /// This plug-in has audio to listen to (not the MIDI-only one).
    pub can: bool,
    /// It listens to its own track (the FX), not a separate Listen input.
    pub own_input: bool,
    /// The user turned listening on.
    pub on: bool,
    /// Peak of the Listen input just now.
    pub level: f32,
    /// Host bar being heard (0 = the first).
    pub bar: u32,
    /// Bars heard since the last learn, and in all.
    pub new_bars: u32,
    pub covered: u32,
    /// Analysis running in the background.
    pub learning: bool,
    /// Loaded as VST3: REAPER feeds the Listen input from channels 1–2
    /// (CLAP: 3–4).
    pub vst3: bool,
}

/// A recording to play along with: 16-bit stereo, lined up by its bar lines.
/// The recording runs at its own speed and the drummer's clock follows it bar
/// by bar, so the drums stay with a band that wasn't playing to a click.
pub struct SongAudio {
    /// (tick, seconds) of each heard bar line, rising; at least two.
    grid: Vec<(f64, f64)>,
    pub data: Vec<i16>,
    pub sr: f32,
    pub tempo: f32,
}

impl SongAudio {
    pub fn new(stereo: &[f32], sr: f32, mut grid: Vec<(f64, f64)>, tempo: f32) -> SongAudio {
        // the audio thread divides by the bar lengths: a damaged saved song
        // falls back to an even beat
        let rising = grid.windows(2).all(|w| w[1].0 > w[0].0 && w[1].1 > w[0].1 + 0.05);
        if grid.len() < 2 || !rising {
            let start = grid.first().map_or(0.0, |g| g.1);
            grid = vec![(0.0, start), (PPQ as f64, start + 60.0 / tempo.max(1.0) as f64)];
        }
        SongAudio { data: stereo.iter().map(|x| (x * 32767.0).clamp(-32768.0, 32767.0) as i16).collect(), sr, tempo, grid }
    }

    /// The bar around `ticks`: its (tick, seconds) and seconds per tick. The
    /// first and last bars carry on outside the song.
    fn bar(&self, ticks: f64) -> ((f64, f64), f64) {
        let i = self.grid.partition_point(|g| g.0 <= ticks).clamp(1, self.grid.len() - 1);
        let (a, b) = (self.grid[i - 1], self.grid[i]);
        (a, (b.1 - a.1) / (b.0 - a.0))
    }

    /// Ticks per second at `ticks`, with the drummer set to `tempo` (the
    /// recording's own pace when that is the tempo it was heard at).
    pub fn pace(&self, ticks: f64, tempo: f32) -> f64 {
        tempo as f64 / self.tempo as f64 / self.bar(ticks).1
    }

    /// The moment of the recording (seconds) at `ticks`.
    pub fn secs(&self, ticks: f64) -> f64 {
        let (from, spt) = self.bar(ticks);
        from.1 + (ticks - from.0) * spt
    }

    /// The song at the drummer's position (ticks), linearly interpolated.
    /// At another tempo than the heard one it plays faster or slower.
    pub fn at(&self, ticks: f64) -> (f32, f32) {
        let x = self.secs(ticks) * self.sr as f64;
        if x < 0.0 {
            return (0.0, 0.0);
        }
        let i = x as usize;
        let fr = (x - i as f64) as f32;
        let get = |k: usize, c: usize| self.data.get(k * 2 + c).copied().unwrap_or(0) as f32 / 32768.0;
        let l = get(i, 0) + (get(i + 1, 0) - get(i, 0)) * fr;
        let r = get(i, 1) + (get(i + 1, 1) - get(i, 1)) * fr;
        (l, r)
    }
}

/// A section the DAW asked for with a MIDI note, like a Logic Drummer region.
#[derive(Clone)]
pub struct Cue {
    pub section: usize,
    pub events: Arc<Vec<Ev>>,
    pub range: (u32, u32),
    /// Host position (ticks) where the cued section's first bar falls; set
    /// when the host is next seen playing if the note came while stopped.
    pub origin: Option<f64>,
}

/// MIDI notes that pick a section: C0 (24) is the first section, C#0 the
/// second… up to B0 (35), the twelfth. (Logic / Ableton name 24 "C0";
/// REAPER and some others call it C1.)
pub const CUE_LOW: u8 = 24;
pub const CUE_HIGH: u8 = 35;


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
            clear: true,
            studio: true,
            sound: crate::synth::Sound::default(),
            sound_on: true,
            midi_on: true,
            drum_map: crate::groove::gm_map(),
            last_hit: [-10.0; NPIECE],
            clock: 0.0,
            seek: None,
            audition: Vec::new(),
            pads: Pads::default(),
            audio_ok: false,
            level: 0.0,
            host_tempo: None,
            follow_host: true,
            hat_mode: crate::samples::HAT_KIT,
            perc: None,
            natural: false,
            hat_layers: None,
            mix: [crate::synth::Channel::default(); 6],
            trim: [1.0; 6],
            cue: None,
            cue_tracks: Arc::new(Vec::new()),
            song: None,
            song_on: true,
            song_vol: 0.7,
            listen: ListenStatus::default(),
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
        self.cursor = Self::active(sh).0.partition_point(|e| (e.tick as f64) < sh.pos);
    }

    /// What is playing: a cued section (looped) or the app's song/section.
    fn active(sh: &Shared) -> (Arc<Vec<Ev>>, (u32, u32), bool) {
        match &sh.cue {
            Some(c) => (c.events.clone(), c.range, true),
            None => (sh.events.clone(), sh.range, sh.loop_on),
        }
    }

    pub fn process(&mut self, sh: &mut Shared, sr: f32, out: &mut [f32], channels: usize, emit: &mut dyn FnMut(usize, Out)) {
        let frames = out.len() / channels.max(1);
        let (events, range, looping) = Self::active(sh);
        let ptr = Arc::as_ptr(&events) as usize;
        if ptr != self.events_ptr {
            self.events_ptr = ptr;
            self.cursor = events.partition_point(|e| (e.tick as f64) < sh.pos);
        }
        if let Some(p) = sh.seek.take() {
            sh.pos = p;
            self.cursor = events.partition_point(|e| (e.tick as f64) < sh.pos);
        }
        // pads sound even with the drummer's own sound off, and are not sent on
        // as MIDI: the kit they came from may be what is listening
        for (piece, vel) in sh.pads.hits.drain(..) {
            self.kit.trigger(piece, vel, sh.kit, sh.era);
            sh.last_hit[piece.idx()] = sh.clock;
        }
        for (piece, vel) in std::mem::take(&mut sh.audition) {
            self.fire(sh, piece, vel, 0, emit);
        }
        if self.kit.samples.as_ref().map(Arc::as_ptr) != sh.samples.as_ref().map(Arc::as_ptr) {
            self.kit.samples = sh.samples.clone();
        }
        self.kit.big = sh.big;
        self.kit.clear = sh.clear && sh.kit == 0;
        self.kit.sound = sh.sound;
        self.kit.hat_mode = sh.hat_mode;
        let perc = sh.perc.as_ref().filter(|_| sh.natural);
        if self.kit.perc.as_ref().map(Arc::as_ptr) != perc.map(Arc::as_ptr) {
            self.kit.perc = perc.cloned();
        }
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
                let step = match &sh.song {
                    // playing along: keep the recording's time
                    Some(song) if sh.song_on && !sh.follow_host => song.pace(sh.pos, sh.tempo) / sr as f64,
                    _ => ticks_per_sample,
                };
                while self.cursor < events.len() && (events[self.cursor].tick as f64) <= sh.pos {
                    let e = events[self.cursor];
                    if e.tick >= range.0 {
                        self.fire(sh, e.piece, e.vel, f, emit);
                    }
                    self.cursor += 1;
                }
                sh.pos += step;
                if sh.pos >= range.1 as f64 {
                    if looping {
                        sh.pos = range.0 as f64;
                    } else {
                        sh.playing = false;
                        sh.pos = range.0 as f64;
                        emit(f, Out::AllOff);
                    }
                    self.cursor = events.partition_point(|e| (e.tick as f64) < sh.pos);
                }
            }
            let (l, r) = self.kit.next(sr, sh.era);
            let g = sh.volume * 0.55;
            let (mut l, mut r) = ((l * g).tanh(), (r * g).tanh());
            if sh.playing && sh.song_on
                && let Some(song) = &sh.song {
                    let (a, b) = song.at(sh.pos);
                    l += a * sh.song_vol;
                    r += b * sh.song_vol;
                }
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
            emit(frame, Out::Note(sh.drum_map[piece.idx()], vel));
        }
        sh.last_hit[piece.idx()] = sh.clock;
    }
}


#[cfg(test)]
mod song_tests {
    use super::*;

    #[test]
    fn song_lines_up_with_the_first_downbeat() {
        // one click per second at 60 bpm, the first downbeat 0.5 s in
        let sr = 1000.0;
        let mut st = vec![0.0f32; 2 * 4000];
        for k in 0..4 {
            let i = 500 + k * 1000;
            st[2 * i] = 0.5;
            st[2 * i + 1] = 0.5;
        }
        let song = SongAudio::new(&st, sr, vec![(0.0, 0.5), (4.0 * PPQ as f64, 4.5)], 60.0);
        for beat in 0..3 {
            let (l, _) = song.at((beat * PPQ) as f64);
            assert!((l - 0.5).abs() < 0.01, "beat {beat}: {l}");
        }
        assert_eq!(song.at(PPQ as f64 / 2.0).0, 0.0);
    }

    #[test]
    fn a_damaged_song_still_plays() {
        for grid in [vec![], vec![(0.0, 1.0)], vec![(0.0, 1.0), (1920.0, 1.0)], vec![(0.0, 1.0), (1920.0, f64::NAN)]] {
            let song = SongAudio::new(&[0.0; 8], 1000.0, grid, 120.0);
            assert!((song.pace(500.0, 120.0) - 2.0 * PPQ as f64).abs() < 1e-6);
        }
    }

    /// A band that speeds up: the drums land on its bar lines and the
    /// recording itself is never bent.
    #[test]
    fn drums_keep_up_with_a_band_that_speeds_up() {
        let sr = 48_000.0;
        let bars = [0.5, 2.5, 4.4, 6.2, 7.9];
        let bar = 4 * PPQ;
        let grid = bars.iter().enumerate().map(|(i, &t)| ((i as u32 * bar) as f64, t)).collect();
        // the recording is a ramp: its value says which moment is playing
        let n = (8.5 * sr) as usize;
        let st: Vec<f32> = (0..2 * n).map(|i| (i / 2) as f32 / n as f32).collect();
        let mut sh = Shared::new();
        sh.sound_on = false;
        sh.volume = 0.0;
        sh.song_vol = 1.0;
        sh.follow_host = false;
        sh.tempo = 126.0;
        sh.song = Some(Arc::new(SongAudio::new(&st, sr, grid, 126.0)));
        sh.events = Arc::new((0..4).map(|b| crate::groove::Ev { tick: b * bar, piece: crate::groove::Piece::Kick, vel: 100, sec: 0 }).collect());
        sh.range = (0, 4 * bar);
        sh.loop_on = false;
        sh.playing = true;
        let mut pl = Player::new();
        let mut hits = Vec::new();
        let mut buf = vec![0.0; 2 * 480];
        for block in 0..730 {
            pl.process(&mut sh, sr, &mut buf, 2, &mut |f, o| if let Out::Note(..) = o { hits.push(0.5 + (block * 480 + f) as f64 / sr as f64) });
            if block < 700 {
                let want = (0.5 + (block * 480) as f32 / sr) * sr / n as f32;
                assert!((buf[0] - want).abs() < 2e-3, "recording at {} instead of {want}", buf[0]);
            }
        }
        assert_eq!(hits.len(), 4, "{hits:?}");
        for (h, t) in hits.iter().zip(bars) {
            assert!((h - t).abs() < 0.002, "a kick at {h:.3} s, the bar at {t} s");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(tick: u32) -> Ev {
        Ev { tick, piece: Piece::Kick, vel: 100, sec: 0 }
    }

    /// A cued section loops on its own range and hits, whatever the song is set to.
    #[test]
    fn cue_loops_its_section() {
        let mut sh = Shared::new();
        sh.sound_on = false;
        sh.events = Arc::new(vec![ev(0), ev(5000)]);
        sh.range = (0, 10_000);
        sh.loop_on = false;
        sh.tempo = 120.0;
        sh.playing = true;
        // the cue: one hit per loop of 480 ticks starting at 2000
        sh.cue = Some(Cue { section: 1, events: Arc::new(vec![ev(2000)]), range: (2000, 2480), origin: Some(0.0) });
        sh.pos = 2000.0;
        let mut pl = Player::new();
        pl.resync(&sh);
        let mut hits = Vec::new();
        let mut buf = vec![0.0; 2 * 4800];
        // 2 s at 48 kHz and 120 bpm = 4 beats = 4 loops of the cued beat
        for _ in 0..20 {
            pl.process(&mut sh, 48_000.0, &mut buf, 2, &mut |_, o| hits.push(o));
        }
        let notes = hits.iter().filter(|o| matches!(o, Out::Note(36, _))).count();
        assert_eq!(notes, 4, "{hits:?}");
        assert!(sh.playing, "a cue never runs off the end");
        assert!((2000.0..2480.0).contains(&sh.pos));
    }

    /// Hitting a pad sounds, song stopped and drummer's sound off or not, and
    /// isn't echoed back to the kit.
    #[test]
    fn pads_play_the_kit() {
        let mut sh = Shared::new();
        sh.sound_on = false;
        sh.pads.midi(&[0x99, 38, 110]);
        sh.pads.midi(&[0x99, 38, 0]); // note-off
        sh.pads.midi(&[0xB9, 4, 90]); // hi-hat pedal position
        sh.pads.midi(&[0xFE]);
        assert_eq!(sh.pads.hits, [(Piece::Snare, 110)]);
        let mut buf = vec![0.0; 2 * 4800];
        let mut sent = 0;
        Player::new().process(&mut sh, 48_000.0, &mut buf, 2, &mut |_, _| sent += 1);
        assert!(buf.iter().any(|x| x.abs() > 0.01), "no sound");
        assert_eq!((sent, sh.pads.hits.len()), (0, 0));
    }

    /// Live MIDI out follows the drum map.
    #[test]
    fn midi_out_uses_drum_map() {
        let mut sh = Shared::new();
        sh.sound_on = false;
        sh.drum_map[Piece::Kick.idx()] = 35;
        sh.events = Arc::new(vec![ev(0)]);
        sh.range = (0, 10_000);
        sh.tempo = 120.0;
        sh.playing = true;
        let mut pl = Player::new();
        pl.resync(&sh);
        let mut hits = Vec::new();
        let mut buf = vec![0.0; 2 * 4800];
        pl.process(&mut sh, 48_000.0, &mut buf, 2, &mut |_, o| hits.push(o));
        assert!(hits.iter().any(|o| matches!(o, Out::Note(35, _))), "{hits:?}");
        assert!(!hits.iter().any(|o| matches!(o, Out::Note(36, _))), "{hits:?}");
    }
}
