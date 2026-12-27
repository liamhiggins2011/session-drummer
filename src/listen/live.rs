//! Phase 2: listen live inside the plug-in. See `docs/design/phase-2.md`.
//!
//! While the host plays, `Capture::write` stores what comes in on the Listen
//! input, mono at `onset::SR`, at the host's position in seconds, and
//! `Capture::bar_line` records where each host bar starts. When the
//! transport stops, `Capture::learn` runs Phase 1's form analysis on those
//! exact bar lines (no beat tracking: the host knows the beat).
//!
//! Real-time rules: the buffer is allocated by `ensure_buffer` (never on the
//! audio thread); `write`, `bar_line` and `cover` never allocate. The plug-in
//! keeps the capture behind a `Mutex` that the audio thread only `try_lock`s.

use super::{onset, Heard, LATENCY};
use onset::{FPS, SR};
use std::path::PathBuf;

/// Longest song the capture holds (10 minutes ≈ 26 MB).
pub const MAX_SECS: f64 = 600.0;
/// Most host bars it keeps track of.
pub const MAX_BARS: usize = 1024;
/// Bars that must be newly heard before stopping starts a learn.
pub const MIN_NEW_BARS: u32 = 8;
/// Below this peak (-80 dB) the Listen input counts as silent.
const SILENT: f32 = 1e-4;
/// Anti-alias low-pass before decimating to `SR` (two one-pole stages).
const LOWPASS_HZ: f32 = 8_000.0;

pub struct Capture {
    /// Mono at `SR`, indexed by host seconds. Empty until `ensure_buffer`.
    buf: Vec<i16>,
    /// Start of each host bar (seconds); NaN = not seen yet.
    bar_start: Vec<f64>,
    /// Bars that were played through with listening on.
    covered: Vec<u64>,
    /// Bars covered since the last learn.
    pub new_bars: u32,
    /// Quarter notes per bar and the bar's top number, as the host said last.
    pub quarters_per_bar: f64,
    pub beats_per_bar: u8,
    /// Any sound arrived since the last learn.
    pub heard_sound: bool,
    /// Peak of the last block (for the input meter).
    pub level: f32,
    /// Last sample index written and its value (fills gaps when the host
    /// rate is below `SR`).
    last: Option<(usize, f32)>,
    lp: [f32; 2],
}

impl Default for Capture {
    fn default() -> Self {
        Self::new()
    }
}

impl Capture {
    /// No audio buffer yet: that comes from `ensure_buffer`, off the audio thread.
    pub fn new() -> Capture {
        Capture {
            buf: Vec::new(),
            bar_start: vec![f64::NAN; MAX_BARS + 1],
            covered: vec![0; MAX_BARS.div_ceil(64)],
            new_bars: 0,
            quarters_per_bar: 4.0,
            beats_per_bar: 4,
            heard_sound: false,
            level: 0.0,
            last: None,
            lp: [0.0; 2],
        }
    }

    /// Allocate the audio buffer (call from `initialize` or the GUI thread).
    pub fn ensure_buffer(&mut self) {
        if self.buf.is_empty() {
            self.buf = vec![0; (MAX_SECS * SR as f64) as usize];
        }
    }

    pub fn ready(&self) -> bool {
        !self.buf.is_empty()
    }

    /// Forget everything heard (the buffer stays allocated).
    pub fn clear(&mut self) {
        self.buf.fill(0);
        self.bar_start.fill(f64::NAN);
        self.covered.fill(0);
        self.new_bars = 0;
        self.heard_sound = false;
        self.last = None;
        self.lp = [0.0; 2];
    }

    /// Store one block of the Listen input (1 or more channels at `sr`), whose
    /// first sample is at `secs` on the host timeline.
    pub fn write<S: AsRef<[f32]>>(&mut self, chans: &[S], sr: f32, secs: f64) {
        let n = chans.first().map_or(0, |c| c.as_ref().len());
        if self.buf.is_empty() || n == 0 || sr <= 0.0 {
            return;
        }
        let a = 1.0 - (-std::f32::consts::TAU * LOWPASS_HZ.min(0.45 * sr) / sr).exp();
        let scale = 1.0 / chans.len() as f32;
        let mut peak = 0.0f32;
        let j0 = (secs * sr as f64).round() as i64;
        let ratio = SR as f64 / sr as f64;
        for i in 0..n {
            let x = chans.iter().map(|c| c.as_ref()[i]).sum::<f32>() * scale;
            peak = peak.max(x.abs());
            self.lp[0] += a * (x - self.lp[0]);
            self.lp[1] += a * (self.lp[0] - self.lp[1]);
            let y = self.lp[1];
            // by the host's sample number, so where a block starts can't move
            // a sample to the next slot
            let j = j0 + i as i64;
            if j < 0 {
                continue;
            }
            let idx = (j as f64 * ratio) as usize;
            if idx >= self.buf.len() {
                break;
            }
            // the host runs slower than SR: join the samples in between
            if let Some((p, v)) = self.last
                && idx > p + 1
                && idx - p <= 8
            {
                for k in p + 1..idx {
                    let f = (k - p) as f32 / (idx - p) as f32;
                    self.buf[k] = to_i16(v + (y - v) * f);
                }
            }
            self.buf[idx] = to_i16(y);
            self.last = Some((idx, y));
        }
        self.level = peak;
        if peak > SILENT {
            self.heard_sound = true;
        }
    }

    /// Host bar `bar` (0 = the first) starts at `secs`. `exact` = the bar line
    /// fell inside a block; otherwise it was worked back from the middle of the
    /// bar, and only fills a bar line not seen yet.
    pub fn bar_line(&mut self, bar: usize, secs: f64, exact: bool) {
        if let Some(b) = self.bar_start.get_mut(bar)
            && (exact || b.is_nan())
        {
            *b = secs;
        }
    }

    /// Host bar `bar` was played with listening on.
    pub fn cover(&mut self, bar: usize) {
        if bar >= MAX_BARS {
            return;
        }
        let (w, bit) = (bar / 64, 1u64 << (bar % 64));
        if self.covered[w] & bit == 0 {
            self.covered[w] |= bit;
            self.new_bars += 1;
        }
    }

    pub fn is_covered(&self, bar: usize) -> bool {
        bar < MAX_BARS && self.covered[bar / 64] & (1 << (bar % 64)) != 0
    }

    pub fn covered_bars(&self) -> u32 {
        self.covered.iter().map(|w| w.count_ones()).sum()
    }

    /// Worth learning now: enough new bars, with sound in them.
    pub fn wants_learn(&self) -> bool {
        self.ready() && self.heard_sound && self.new_bars >= MIN_NEW_BARS
    }

    /// Bar lines from the first host bar to the end of the last covered one,
    /// in seconds. Unseen bar lines are filled in from their neighbours.
    pub fn bar_times(&self) -> Option<Vec<f64>> {
        let last = (0..MAX_BARS).rev().find(|&b| self.is_covered(b))?;
        let mut t: Vec<f64> = self.bar_start[..=last + 1].to_vec();
        let known: Vec<usize> = (0..t.len()).filter(|&i| !t[i].is_nan()).collect();
        match known.len() {
            0 => return None,
            1 => {
                // one bar line and no tempo: can't place the others
                return None;
            }
            _ => {}
        }
        // between two known bar lines: evenly spaced
        for w in known.windows(2) {
            let (i, j) = (w[0], w[1]);
            for k in i + 1..j {
                t[k] = t[i] + (t[j] - t[i]) * (k - i) as f64 / (j - i) as f64;
            }
        }
        // before the first and after the last known: the nearest bar's length
        let (f, f2) = (known[0], known[1]);
        let len = (t[f2] - t[f]) / (f2 - f) as f64;
        for k in (0..f).rev() {
            t[k] = t[k + 1] - len;
        }
        let (l, l2) = (known[known.len() - 1], known[known.len() - 2]);
        let len = (t[l] - t[l2]) / (l - l2) as f64;
        for k in l + 1..t.len() {
            t[k] = t[k - 1] + len;
        }
        Some(t)
    }

    /// Loudest sample heard between two times (seconds).
    fn peak(&self, from: f64, to: f64) -> f32 {
        let i = |s: f64| ((s.max(0.0) * SR as f64) as usize).min(self.buf.len());
        self.buf[i(from)..i(to).max(i(from))].iter().map(|&s| s.unsigned_abs()).max().unwrap_or(0) as f32 / 32767.0
    }

    /// Work out the song's form from what was heard (runs off the audio thread).
    pub fn learn(&mut self) -> Result<Heard, String> {
        if !self.heard_sound && self.covered_bars() == 0 {
            return Err("Nothing heard yet: play the song with sound on the Listen input".into());
        }
        let mut bars = self.bar_times().ok_or("Play at least two bars through so the drummer can hear the bar lines")?;
        // silence after the song (the host played on past its end) isn't part
        // of it; the last note may ring on into the bar's first beat
        while let [.., a, b] = bars[..]
            && bars.len() > 2
            && self.peak(a + (b - a) / self.beats_per_bar.max(1) as f64, b) < TAIL_SILENT
        {
            bars.pop();
        }
        let end = ((bars[bars.len() - 1].max(0.0) * SR as f64) as usize).min(self.buf.len());
        let x: Vec<f32> = self.buf[..end].iter().map(|&s| s as f32 / 32767.0).collect();
        let fr = onset::frames(&x);
        // bar lines → analysis frames (inverse of the `to_s` in `analyse_bars`)
        let mut edges: Vec<f32> = bars.iter().map(|&s| ((s as f32 + LATENCY) * FPS).max(0.0)).collect();
        while edges.len() > 2 && edges[edges.len() - 2] >= fr.len() as f32 - 1.0 {
            edges.pop();
        }
        if edges.len() < 3 {
            return Err("That was too short to hear: play a few more bars".into());
        }
        let m = self.beats_per_bar.max(1) as usize;
        let mut h = super::analyse_bars(&x, &fr, &edges, m)?;
        let dur = (bars[edges.len() - 1] - bars[0]) / (edges.len() - 1) as f64;
        h.source = PathBuf::from(LIVE_SOURCE);
        h.live = true;
        h.tempo = (60.0 * self.quarters_per_bar / dur.max(1e-3)) as f32;
        // the host's bar lines are exact, so bar 1 starts at the song's start
        h.bar_times = bars[..edges.len()].iter().map(|&s| s as f32).collect();
        self.new_bars = 0;
        self.heard_sound = false;
        Ok(h)
    }
}

/// Below this (-60 dB) a bar at the end counts as silence after the song.
const TAIL_SILENT: f32 = 1e-3;

/// `Heard::source` for a song learned from the Listen input.
pub const LIVE_SOURCE: &str = "Listen input";

fn to_i16(x: f32) -> i16 {
    (x * 32767.0).clamp(-32768.0, 32767.0) as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listen::tests::band;
    use std::cell::Cell;

    const HOST_SR: f32 = 48_000.0;
    const BLOCK: usize = 512;

    /// `x` at `SR` → `HOST_SR` (linear; test signal only).
    fn upsample(x: &[f32]) -> Vec<f32> {
        let n = (x.len() as f64 * HOST_SR as f64 / SR as f64) as usize;
        (0..n)
            .map(|i| {
                let p = i as f64 * SR as f64 / HOST_SR as f64;
                let (k, f) = (p as usize, (p.fract()) as f32);
                let a = x[k.min(x.len() - 1)];
                let b = x[(k + 1).min(x.len() - 1)];
                a + (b - a) * f
            })
            .collect()
    }

    /// Play `audio` (at HOST_SR) from host second `from` to `to`, telling the
    /// capture each block and each bar line, as the plug-in does.
    fn play(cap: &mut Capture, audio: &[f32], from: f64, to: f64, bar_times: &[f64]) {
        let mut s = (from * HOST_SR as f64) as usize;
        let stop = ((to * HOST_SR as f64) as usize).min(audio.len());
        while s < stop {
            let n = BLOCK.min(stop - s);
            let secs = s as f64 / HOST_SR as f64;
            let end = secs + n as f64 / HOST_SR as f64;
            cap.write(&[&audio[s..s + n]], HOST_SR, secs);
            let bar = bar_times.partition_point(|&b| b <= secs).saturating_sub(1);
            cap.bar_line(bar, bar_times[bar], false);
            cap.cover(bar);
            if let Some(&next) = bar_times.get(bar + 1)
                && next < end
            {
                cap.bar_line(bar + 1, next, true);
            }
            s += n;
        }
    }

    fn even_bars(bpm: f64, n: usize) -> Vec<f64> {
        (0..=n).map(|i| i as f64 * 4.0 * 60.0 / bpm).collect()
    }

    fn noise(len: usize) -> Vec<f32> {
        let mut r = 12345u32;
        (0..len)
            .map(|_| {
                r ^= r << 13;
                r ^= r >> 17;
                r ^= r << 5;
                (r as f32 / u32::MAX as f32 - 0.5) * 0.5
            })
            .collect()
    }

    #[test]
    fn capture_survives_loops_and_jumps() {
        let audio = noise((12.0 * HOST_SR) as usize);
        let bars = even_bars(120.0, 6);
        let mut straight = Capture::new();
        straight.ensure_buffer();
        play(&mut straight, &audio, 0.0, 12.0, &bars);
        // loop back once, then jump forward over a stretch and back to fill it
        let mut jumpy = Capture::new();
        jumpy.ensure_buffer();
        play(&mut jumpy, &audio, 0.0, 6.0, &bars);
        play(&mut jumpy, &audio, 2.0, 6.0, &bars);
        play(&mut jumpy, &audio, 9.0, 12.0, &bars);
        play(&mut jumpy, &audio, 6.0, 9.0, &bars);
        let n = (12.0 * SR) as usize - 1;
        // the low-pass restarts at a jump, so allow a few ms there
        let near_jump = |i: usize| [2.0f32, 6.0, 9.0].iter().any(|&j| (i as f32 / SR - j).abs() < 0.004);
        let worst = (0..n).filter(|&i| !near_jump(i)).map(|i| (straight.buf[i] as i32 - jumpy.buf[i] as i32).abs()).max().unwrap();
        let at = (0..n).filter(|&i| !near_jump(i)).find(|&i| (straight.buf[i] as i32 - jumpy.buf[i] as i32).abs() > 2);
        assert!(worst <= 2, "buffers differ by {worst}, first at {:?} s", at.map(|i| i as f32 / SR));
        assert_eq!(straight.covered_bars(), 6);
        assert_eq!(jumpy.covered_bars(), 6);
        // the second pass over bars 1-2 isn't new
        assert_eq!(jumpy.new_bars, 6);
        assert_eq!(jumpy.bar_times().unwrap(), bars);
    }

    #[test]
    fn unseen_bar_lines_are_filled_in() {
        let mut c = Capture::new();
        c.bar_line(2, 4.0, true);
        c.bar_line(5, 10.0, true);
        c.cover(5);
        let t = c.bar_times().unwrap();
        assert_eq!(t, vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0]);
    }

    /// The Phase 1 test band without its 0.5 s lead-in and 1 s tail, so
    /// bar 1 is at 0 s as on a host timeline.
    fn trimmed_band(bpm: f32, parts: &[(usize, u32, f32)], bass: &[usize]) -> Vec<f32> {
        let x = band(bpm, parts, bass);
        let bars: u32 = parts.iter().map(|p| p.1).sum();
        let a = (0.5 * SR) as usize;
        let z = a + (bars as f32 * 4.0 * 60.0 / bpm * SR) as usize;
        x[a..z].to_vec()
    }

    fn check_learned(h: &Heard, bass: &[usize]) {
        let bars: Vec<u32> = h.sections.iter().map(|s| s.bars).collect();
        assert_eq!(bars, vec![4, 8, 8, 8, 8, 4], "sections {:?}", h.sections);
        let names: Vec<&str> = h.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["Intro", "Verse", "Chorus", "Verse", "Chorus", "Outro"]);
        let want: u32 = bass.iter().map(|s| 1u32 << s).sum();
        let right = h.follow.iter().filter(|&&m| m == want).count();
        assert!(right * 10 >= h.follow.len() * 8, "{right}/{} bars match the bass ({:?})", h.follow.len(), &h.follow[..6]);
    }

    const PARTS: [(usize, u32, f32); 6] = [(0, 4, 0.5), (1, 8, 0.6), (2, 8, 1.0), (1, 8, 0.6), (2, 8, 1.0), (3, 4, 0.5)];
    const BASS: [usize; 4] = [0, 6, 8, 10];

    #[test]
    fn silence_after_the_song_is_not_an_outro() {
        // the host plays on past the song's end (REAPER does, by a block)
        let bpm = 112.0;
        let mut x = upsample(&trimmed_band(bpm, &PARTS, &BASS));
        x.resize(x.len() + (2.5 * 4.0 * 60.0 / bpm as f64 * HOST_SR as f64) as usize, 0.0);
        let bars = even_bars(bpm as f64, 43);
        let mut cap = Capture::new();
        cap.ensure_buffer();
        play(&mut cap, &x, 0.0, 1e9, &bars);
        check_learned(&cap.learn().unwrap(), &BASS);
    }

    #[test]
    fn learns_a_song_from_the_host_bars() {
        let bpm = 112.0;
        let x = upsample(&trimmed_band(bpm, &PARTS, &BASS));
        let bars = even_bars(bpm as f64, 40);
        let mut cap = Capture::new();
        cap.ensure_buffer();
        play(&mut cap, &x, 0.0, 1e9, &bars);
        assert!(cap.wants_learn());
        let h = cap.learn().unwrap();
        assert!(h.live);
        assert!((h.tempo - bpm).abs() < 0.01, "tempo {}", h.tempo);
        check_learned(&h, &BASS);
        assert!(!cap.wants_learn(), "learning resets the new-bar count");
    }

    #[test]
    fn learns_across_a_tempo_change() {
        // the first half at 112 bpm, the second at 124: bar lines from the host
        let a = trimmed_band(112.0, &PARTS[..3], &BASS);
        let b = trimmed_band(124.0, &PARTS[3..], &BASS);
        let x = upsample(&[a, b].concat());
        let mut bars = even_bars(112.0, 20);
        let t20 = bars[20];
        bars.extend((1..=20).map(|i| t20 + i as f64 * 4.0 * 60.0 / 124.0));
        let mut cap = Capture::new();
        cap.ensure_buffer();
        play(&mut cap, &x, 0.0, 1e9, &bars);
        let h = cap.learn().unwrap();
        check_learned(&h, &BASS);
    }

    #[test]
    fn saved_learned_song_loads_back() {
        let x = upsample(&trimmed_band(120.0, &PARTS, &BASS));
        let mut cap = Capture::new();
        cap.ensure_buffer();
        play(&mut cap, &x, 0.0, 1e9, &even_bars(120.0, 40));
        let h = cap.learn().unwrap();
        let json = serde_json::to_string(&h).unwrap();
        let back: Heard = serde_json::from_str(&json).unwrap();
        assert_eq!(back, h);
        // a 0.9.0 song (no `live` field) is a file-heard song
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v.as_object_mut().unwrap().remove("live");
        let old: Heard = serde_json::from_value(v).unwrap();
        assert!(!old.live);
    }

    /// `SD_BAND_WAV=band.wav cargo test --release write_test_band -- --ignored`
    /// writes the test band (112 bpm, Intro 4 · Verse 8 · Chorus 8 · Verse 8 ·
    /// Chorus 8 · Outro 4 bars) as a 48 kHz mono WAV, for trying the plug-in
    /// in a real DAW.
    #[test]
    #[ignore]
    fn write_test_band() {
        let path = std::env::var("SD_BAND_WAV").expect("set SD_BAND_WAV");
        let x = upsample(&trimmed_band(112.0, &PARTS, &BASS));
        let data: Vec<u8> = x.iter().flat_map(|&v| to_i16(0.8 * v).to_le_bytes()).collect();
        let mut w = Vec::with_capacity(44 + data.len());
        w.extend(b"RIFF");
        w.extend((36 + data.len() as u32).to_le_bytes());
        w.extend(b"WAVEfmt ");
        w.extend(16u32.to_le_bytes());
        w.extend(1u16.to_le_bytes()); // PCM
        w.extend(1u16.to_le_bytes()); // mono
        w.extend((HOST_SR as u32).to_le_bytes());
        w.extend((HOST_SR as u32 * 2).to_le_bytes());
        w.extend(2u16.to_le_bytes());
        w.extend(16u16.to_le_bytes());
        w.extend(b"data");
        w.extend((data.len() as u32).to_le_bytes());
        w.extend(data);
        std::fs::write(path, w).unwrap();
    }

    // ---- no allocations on the audio thread ----

    thread_local! {
        static COUNTING: Cell<bool> = const { Cell::new(false) };
        static ALLOCS: Cell<usize> = const { Cell::new(0) };
    }

    struct Counting;
    // SAFETY: forwards to the system allocator; only counts on armed threads
    unsafe impl std::alloc::GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
            if COUNTING.try_with(|c| c.get()).unwrap_or(false) {
                let _ = ALLOCS.try_with(|a| a.set(a.get() + 1));
            }
            unsafe { std::alloc::System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
            unsafe { std::alloc::System.dealloc(p, l) }
        }
    }

    #[global_allocator]
    static GLOBAL: Counting = Counting;

    #[test]
    fn audio_thread_path_never_allocates() {
        let audio = noise((4.0 * HOST_SR) as usize);
        let bars = even_bars(120.0, 2);
        let mut cap = Capture::new();
        cap.ensure_buffer();
        COUNTING.with(|c| c.set(true));
        play(&mut cap, &audio, 0.0, 4.0, &bars);
        // a stereo block too
        cap.write(&[&audio[..BLOCK], &audio[BLOCK..2 * BLOCK]], HOST_SR, 0.5);
        COUNTING.with(|c| c.set(false));
        assert_eq!(ALLOCS.with(|a| a.get()), 0);
    }
}
