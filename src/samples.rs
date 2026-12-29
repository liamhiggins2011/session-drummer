//! Real recorded drums: loads a folder of WAV/FLAC hits (for example the
//! Salamander Drumkit), sorts them by drum, loudness layer and alternate take,
//! and plays them back with velocity layers and round robin.

use crate::groove::{Piece, NPIECE};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::io::Cursor;
use std::sync::{Arc, OnceLock};

pub struct Sample {
    pub data: Vec<i16>, // interleaved stereo
    /// The same hit in the room mics, as long as `data` (empty = not recorded).
    pub room: Vec<i16>,
    pub sr: f32,
    pub frames: usize,
}

pub struct Layer {
    pub level: f32, // 0..1, how hard the drum was hit
    pub trim: f32,  // turns down a soft layer that was recorded as loud as the hard ones
    pub takes: Vec<Arc<Sample>>,
}

pub struct SampleKit {
    /// A kit that comes with the program.
    pub builtin: bool,
    /// The Studio Kit: close and room mics, set up for each drummer (`synth::Sound`).
    pub studio: bool,
    pub name: String,
    pub folder: PathBuf,
    /// Velocity layers per piece, softest first.
    pub pieces: Vec<Vec<Layer>>,
    /// A second instrument for the same slot (another snare, another crash).
    pub alt: Vec<Vec<Layer>>,
    /// Pitch for pieces borrowed from a neighbour (mid tom from high tom).
    pub pitch: [f32; NPIECE],
    /// For pieces made from another cymbal: how fast they die away (0 = let
    /// the recording ring) and how hard they are driven into a trashy edge.
    pub decay: [f32; NPIECE],
    pub drive: [f32; NPIECE],
    pub drums: usize,
    pub files: usize,
    /// How much snare-wire buzz to add under kick and tom hits. The built-in
    /// kit is recorded from overheads, so its buzz is already in the recordings.
    pub buzz: f32,
}

impl SampleKit {
    pub fn has(&self, p: Piece) -> bool {
        !self.pieces[p.idx()].is_empty()
    }
}

fn dyn_level(tok: &str) -> Option<f32> {
    Some(match tok {
        "ghost" => 0.12,
        "ppp" => 0.1,
        "pp" => 0.22,
        "p" | "soft" => 0.35,
        "mp" | "med" | "medium" => 0.52,
        "mf" => 0.62,
        "f" | "hard" | "loud" => 0.78,
        "ff" => 0.95,
        "fff" => 1.0,
        _ => return None,
    })
}

fn classify(base: &str) -> Option<Piece> {
    let b = base.to_lowercase();
    let has = |s: &str| b.contains(s);
    if has("choke") || has("stomp") || has("snareoff") || has("snare2off") {
        return None;
    }
    Some(if has("china") {
        Piece::China
    } else if has("splash") {
        Piece::Splash
    } else if has("stick") || has("rim") {
        Piece::SideStick
    } else if has("snare") || has("sd_") || b.starts_with("sd") {
        Piece::Snare
    } else if has("kick") || has("bassdrum") || b.starts_with("bd") {
        Piece::Kick
    } else if has("hihat") || has("hh") || has("hat") {
        if has("semi") || has("half") {
            Piece::HatHalf
        } else if has("open") || has("ohh") {
            Piece::HatOpen
        } else if has("foot") || has("pedal") || has("phh") {
            Piece::HatPedal
        } else {
            Piece::HatClosed
        }
    } else if has("ride") {
        if has("crash") {
            return None;
        }
        if has("bell") {
            Piece::RideBell
        } else {
            Piece::Ride
        }
    } else if has("crash") {
        Piece::Crash
    } else if has("tom") {
        if has("floor") || has("lo") || has("3") {
            Piece::TomFloor
        } else if has("mid") || has("2") {
            Piece::TomMid
        } else {
            Piece::TomHigh
        }
    } else if has("tamb") {
        Piece::Tambourine
    } else if has("shak") {
        Piece::Shaker
    } else if has("clap") {
        Piece::Clap
    } else if has("cowbell") {
        Piece::Cowbell
    } else if has("conga") {
        if has("hi") { Piece::CongaHi } else { Piece::CongaLo }
    } else {
        return None;
    })
}

/// A decoded recording before the kit-wide level is applied: stereo, float.
struct Raw {
    data: Vec<f32>,
    sr: f32,
}

/// How a multi-microphone recording (DrumGizmo) is mixed down to stereo:
/// (channel index, left gain, right gain).
type Mix = Arc<Vec<(usize, f32, f32)>>;

/// Decode any WAV / FLAC / AIFF / OGG / MP3 with Symphonia, at most
/// `max_secs` long, to stereo (mixed down through `mix` if given).
fn decode_raw(src: Box<dyn symphonia::core::io::MediaSource>, ext: &str, mix: Option<&Mix>, max_secs: f32) -> Option<Raw> {
    use symphonia::core::{audio::SampleBuffer, codecs::DecoderOptions, formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint};
    let mss = MediaSourceStream::new(src, Default::default());
    let mut hint = Hint::new();
    hint.with_extension(ext);
    let probed = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default()).ok()?;
    let mut format = probed.format;
    let track = format.default_track()?;
    let tid = track.id;
    let mut sr = track.codec_params.sample_rate? as f32;
    let time_base = track.codec_params.time_base;
    let mut ticks = 0u64;
    let mut dec = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).ok()?;
    let max_frames = (max_secs * sr) as usize;
    let mut data: Vec<f32> = Vec::new();
    let mut buf: Option<SampleBuffer<f32>> = None;
    while data.len() / 2 < max_frames {
        let Ok(packet) = format.next_packet() else { break };
        if packet.track_id() != tid {
            continue;
        }
        let Ok(decoded) = dec.decode(&packet) else { continue };
        ticks += packet.dur();
        let spec = *decoded.spec();
        let ch = spec.channels.count().max(1);
        let b = buf.get_or_insert_with(|| SampleBuffer::new(decoded.capacity() as u64, spec));
        if b.capacity() < decoded.capacity() * ch {
            *b = SampleBuffer::new(decoded.capacity() as u64, spec);
        }
        b.copy_interleaved_ref(decoded);
        for f in b.samples().chunks(ch) {
            let (l, r) = match mix {
                Some(m) => m.iter().fold((0.0, 0.0), |(l, r), &(c, gl, gr)| {
                    let x = f.get(c).copied().unwrap_or(0.0);
                    (l + x * gl, r + x * gr)
                }),
                None if ch == 1 => (f[0], f[0]),
                None => (f[0], f[1]),
            };
            data.push(l);
            data.push(r);
        }
    }
    // HE-AAC (phone recordings): only the core is decoded, at half the rate the
    // file states. The packets' own lengths tell; believing the file would play
    // the song at double speed.
    if let Some(tb) = time_base {
        let secs = ticks as f64 * tb.numer as f64 / tb.denom as f64;
        let ratio = (data.len() / 2) as f64 / (secs * sr as f64).max(1.0);
        if (0.49..0.51).contains(&ratio) {
            sr *= 0.5;
        }
    }
    data.truncate(max_frames * 2);
    if data.is_empty() {
        return None;
    }
    Some(Raw { data, sr })
}

/// To 16-bit, scaled by the kit's level, with a short fade at the cut so a
/// trimmed tail doesn't click.
fn finish(raw: Raw, gain: f32) -> Sample {
    let mut data = to_16_bit(&raw.data, raw.sr, gain);
    let frames = data.len() / 2;
    data.truncate(frames * 2);
    Sample { data, room: Vec::new(), sr: raw.sr, frames }
}

fn to_16_bit(x: &[f32], sr: f32, gain: f32) -> Vec<i16> {
    let mut data: Vec<i16> = x.iter().map(|x| (x * gain * 32767.0).clamp(-32768.0, 32767.0) as i16).collect();
    let frames = data.len() / 2;
    let fade = (sr * 0.05) as usize;
    if frames > fade * 2 {
        for i in 0..fade {
            let g = i as f32 / fade as f32;
            let f = frames - 1 - i;
            data[f * 2] = (data[f * 2] as f32 * g) as i16;
            data[f * 2 + 1] = (data[f * 2 + 1] as f32 * g) as i16;
        }
    }
    data
}

fn decode(path: &Path, max_secs: f32) -> Option<Sample> {
    Src::File(path.to_path_buf()).decode(max_secs).map(|r| finish(r, 1.0))
}

/// A whole song for listening to: interleaved stereo float and its sample
/// rate, up to `max_secs` long.
pub fn decode_song(path: &Path, max_secs: f32) -> Option<(Vec<f32>, f32)> {
    Src::File(path.to_path_buf()).decode(max_secs).map(|r| (r.data, r.sr))
}

const AUDIO_EXT: [&str; 6] = ["wav", "flac", "aif", "aiff", "ogg", "mp3"];

fn collect(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 4 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out, depth + 1);
        } else if let Some(x) = p.extension().and_then(|x| x.to_str())
            && AUDIO_EXT.contains(&x.to_lowercase().as_str()) {
                out.push(p);
            }
    }
}

#[path = "builtin_kit.rs"]
mod builtin_kit;

#[path = "studio_kit.rs"]
mod studio_kit;

#[path = "kitformats.rs"]
mod kitformats;

/// Where one recording comes from: a file on disk, the kit built into the
/// program, or one multi-microphone file mixed down to stereo.
#[derive(Clone)]
enum Src {
    File(PathBuf),
    Mem(&'static str, &'static [u8]),
    Mix(PathBuf, Mix),
}

impl Src {
    fn stem(&self) -> String {
        match self {
            Src::File(f) | Src::Mix(f, _) => f.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string(),
            Src::Mem(n, _) => n.to_string(),
        }
    }
    fn decode(&self, max_secs: f32) -> Option<Raw> {
        let ext = |f: &Path| f.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
        match self {
            Src::File(f) => decode_raw(Box::new(std::fs::File::open(f).ok()?), &ext(f), None, max_secs),
            Src::Mix(f, m) => decode_raw(Box::new(std::fs::File::open(f).ok()?), &ext(f), Some(m), max_secs),
            Src::Mem(_, b) => decode_raw(Box::new(Cursor::new(*b)), kind(b), None, max_secs),
        }
    }
    /// The room mics of a Studio Kit hit (its channels 3 and 4).
    fn decode_room(&self, max_secs: f32) -> Vec<f32> {
        match self {
            Src::Mem(_, b) if kind(b) == "ogg" => {
                let room = Arc::new(vec![(2, 1.0, 0.0), (3, 0.0, 1.0)]);
                decode_raw(Box::new(Cursor::new(*b)), "ogg", Some(&room), max_secs).map(|r| r.data).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }
}

/// What an embedded recording is stored as.
fn kind(b: &[u8]) -> &'static str {
    if b.starts_with(b"OggS") { "ogg" } else { "flac" }
}

/// Names shown for the kits that come with Session Drummer: the one new songs
/// play, and the one songs from before 0.12 were made with.
pub const STUDIO_NAME: &str = "Studio Kit";
pub const BUILTIN_NAME: &str = "Classic Kit (Salamander Drumkit)";

/// The real drum kit compiled into the program (Salamander Drumkit by
/// Alexander Holm, CC BY-SA 3.0) — works with nothing installed.
pub fn load_builtin() -> Result<SampleKit, String> {
    let files = builtin_kit::FILES.iter().map(|(n, b)| Src::Mem(n, b)).collect();
    let kit = load_from(files, BUILTIN_NAME.to_string(), PathBuf::new())?;
    Ok(SampleKit { builtin: true, ..kit })
}

/// The Studio Kit (from DRSKit by the DrumGizmo team, CC BY 4.0), with the
/// Classic Kit's cowbell, which it doesn't have.
pub fn load_studio() -> Result<SampleKit, String> {
    let bell = builtin_kit::FILES.iter().filter(|f| f.0.starts_with("cowbell"));
    let files = studio_kit::FILES.iter().chain(bell).map(|(n, b)| Src::Mem(n, b)).collect();
    let kit = load_from(files, STUDIO_NAME.to_string(), PathBuf::new())?;
    // the overheads and bottom snare mic already hear the wires rattle
    Ok(SampleKit { builtin: true, studio: true, buzz: 0.0, ..kit })
}

/// The Studio Kit, decoded once and shared like `builtin()`.
pub fn studio() -> Result<Arc<SampleKit>, String> {
    static KIT: OnceLock<Arc<SampleKit>> = OnceLock::new();
    if let Some(k) = KIT.get() {
        return Ok(k.clone());
    }
    let k = Arc::new(load_studio()?);
    Ok(KIT.get_or_init(|| k).clone())
}

/// The built-in kit, decoded once and shared by every window and every
/// plug-in instance in the process (about 40 MB decoded).
pub fn builtin() -> Result<Arc<SampleKit>, String> {
    static KIT: OnceLock<Arc<SampleKit>> = OnceLock::new();
    if let Some(k) = KIT.get() {
        return Ok(k.clone());
    }
    let k = Arc::new(load_builtin()?);
    Ok(KIT.get_or_init(|| k).clone())
}

/// Load every usable drum hit under `folder`.
pub fn load(folder: &Path) -> Result<SampleKit, String> {
    // a kit made for another sampler: DrumGizmo, Hydrogen or SFZ
    if let Some(k) = kitformats::find(folder)? {
        return assemble_with(k.groups, k.name, folder.to_path_buf(), k.normalize);
    }
    let mut files = Vec::new();
    collect(folder, &mut files, 0);
    if files.is_empty() {
        return Err("no audio files (WAV, FLAC, AIFF, OGG, MP3) or kit (DrumGizmo, Hydrogen, SFZ) in that folder".into());
    }
    let name = std::fs::read_to_string(folder.join("README.md"))
        .ok()
        .and_then(|r| r.lines().find(|l| l.starts_with('#')).map(|l| l.trim_start_matches('#').trim().replace("Salmander", "Salamander")))
        .unwrap_or_else(|| folder.file_name().and_then(|n| n.to_str()).unwrap_or("Sample kit").to_string());
    load_from(files.into_iter().map(Src::File).collect(), name, folder.to_path_buf())
}

fn load_from(files: Vec<Src>, name: String, folder: PathBuf) -> Result<SampleKit, String> {
    // base name -> (piece, [(level, source)])
    let mut groups: HashMap<String, (Piece, Vec<(f32, Src)>)> = HashMap::new();
    for f in &files {
        let stem = f.stem();
        let mut level = None;
        let mut keep = Vec::new();
        for tok in stem.split(['_', '-', ' ', '.']) {
            let t = tok.to_lowercase();
            if t.is_empty() || t.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            if let Some(l) = dyn_level(&t) {
                level = Some(l);
                continue;
            }
            if let Some(n) = t.strip_prefix('v').and_then(|n| n.parse::<f32>().ok()) {
                level = Some((n / 16.0).clamp(0.05, 1.0));
                continue;
            }
            keep.push(tok.to_string());
        }
        let base = keep.join("_");
        let Some(piece) = classify(&base) else { continue };
        groups.entry(base).or_insert((piece, Vec::new())).1.push((level.unwrap_or(0.7), f.clone()));
    }
    assemble_with(groups, name, folder, false)
}

/// How loud a recording is: RMS over the 200 ms from where the hit starts.
fn hit_level(s: &Sample) -> f32 {
    let peak = s.data.iter().fold(0, |m, x| x.unsigned_abs().max(m));
    let Some(start) = s.data.iter().position(|x| x.unsigned_abs() > peak / 10) else { return 0.0 };
    let hit = &s.data[start..s.data.len().min(start + (s.sr * 0.2) as usize * 2)];
    (hit.iter().map(|x| (*x as f32 / 32768.0).powi(2)).sum::<f32>() / hit.len() as f32).sqrt()
}

/// How much louder a harder hit gets: gain = (how hard) ^ this.
const TOUCH: f32 = 0.7;

/// `layer_voice` expects a softly hit recording to be quieter than a hard one.
/// Many kits (the built-in one too) store every recording at full level, so
/// turn those soft layers down. Kits recorded with their real dynamics are
/// already at least this quiet and stay as they are.
fn balance(layers: &mut [Layer]) {
    let loud = |l: &Layer| l.takes.iter().map(|t| hit_level(t)).sum::<f32>() / l.takes.len().max(1) as f32;
    let Some((top, top_level)) = layers.last().map(|l| (loud(l), l.level.max(0.05))) else { return };
    for l in layers.iter_mut() {
        let want = top * (l.level.max(0.05) / top_level).powf(TOUCH);
        l.trim = (want / loud(l).max(1e-6)).min(1.0);
    }
    // keep a normal loud hit where it was, so the drums stay in balance with each other
    let normal = layers.iter().min_by(|a, b| (a.level - 0.78).abs().total_cmp(&(b.level - 0.78).abs())).map_or(1.0, |l| l.trim);
    let up = (1.0 / normal).min(1.5);
    layers.iter_mut().for_each(|l| l.trim *= up);
}

type Groups = HashMap<String, (Piece, Vec<(f32, Src)>)>;

/// Build a kit from named instruments (each a drum and its recordings at
/// their loudness levels). `normalize` scales the whole kit to a healthy
/// peak per instrument (for mixed-down multi-microphone kits), keeping its layers in proportion.
fn assemble_with(groups: Groups, name: String, folder: PathBuf, normalize: bool) -> Result<SampleKit, String> {
    // pick the fullest-sounding set for each drum (and keep the runner-up)
    let mut ranked: Vec<Vec<(i64, String, Vec<(f32, Src)>)>> = (0..NPIECE).map(|_| Vec::new()).collect();
    for (base, (piece, list)) in groups {
        let mut score = list.len() as i64 * 1000 - base.len() as i64;
        // multi-articulation kits (DrumGizmo): the plain stick-tip stroke is
        // the everyday sound; shanks, chains and extras are colour
        let lb = base.to_lowercase();
        if lb.contains("tip") {
            score += 50_000;
        }
        if ["shank", "chain", "xtra", "nopedal"].iter().any(|w| lb.contains(w)) {
            score -= 50_000;
        }
        // a medium half-open hat sounds most like a real drummer's wash
        if piece == Piece::HatHalf && (base.contains('3') || base.contains('4')) {
            score += 100_000 + if base.contains('4') { 10 } else { 0 };
        }
        ranked[piece.idx()].push((score, base, list));
    }
    let mut chosen: Vec<[Option<Vec<(f32, Src)>>; 2]> = Vec::new();
    for r in ranked.iter_mut() {
        r.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let first = r.first().map(|x| x.2.clone());
        // only keep a runner-up for drums a player really owns two of
        let second = r.get(1).map(|x| x.2.clone());
        chosen.push([first, second]);
    }
    // decode in parallel
    let mut jobs: Vec<(usize, usize, f32, Src, f32)> = Vec::new();
    for (pi, c) in chosen.iter().enumerate() {
        let piece = Piece::ALL[pi];
        let want_alt = matches!(piece, Piece::Snare | Piece::Crash);
        for (slot, list) in c.iter().enumerate() {
            if slot == 1 && !want_alt {
                continue;
            }
            if let Some(list) = list {
                // very deep multisampled kits: keep 40 hits spread across the dynamics
                let list: Vec<(f32, Src)> = if list.len() > 40 {
                    let mut l = list.clone();
                    l.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                    (0..40).map(|i| l[i * (l.len() - 1) / 39].clone()).collect()
                } else {
                    list.clone()
                };
                let list = &list;
                let max = match piece {
                    Piece::Crash | Piece::China | Piece::Ride | Piece::RideBell => 8.0,
                    Piece::Splash => 3.0,
                    Piece::HatOpen | Piece::HatHalf | Piece::TomFloor | Piece::TomMid | Piece::TomHigh => 2.5,
                    _ => 1.6,
                };
                for (lv, p) in list {
                    jobs.push((pi, slot, *lv, p.clone(), max));
                }
            }
        }
    }
    let nthreads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let jobs = Arc::new(jobs);
    let next = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut handles = Vec::new();
    for _ in 0..nthreads {
        let jobs = jobs.clone();
        let next = next.clone();
        handles.push(std::thread::spawn(move || {
            let mut out = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= jobs.len() {
                    break;
                }
                let (pi, slot, lv, p, max) = &jobs[i];
                if let Some(s) = p.decode(*max) {
                    out.push((i, (*pi, *slot, *lv, s, p.decode_room(*max))));
                }
            }
            out
        }));
    }
    let mut pieces: Vec<Vec<Layer>> = (0..NPIECE).map(|_| Vec::new()).collect();
    let mut alt: Vec<Vec<Layer>> = (0..NPIECE).map(|_| Vec::new()).collect();
    let mut count = 0;
    let mut decoded: Vec<(usize, (usize, usize, f32, Raw, Vec<f32>))> = handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect();
    // the threads finish in any order; a song must play the same recordings every time it's opened
    decoded.sort_by_key(|d| d.0);
    let decoded: Vec<(usize, usize, f32, Raw, Vec<f32>)> = decoded.into_iter().map(|d| d.1).collect();
    // level each instrument the way the built-in kit is levelled: its loudest
    // hit near full scale, its softer layers kept in proportion
    let mut peaks: HashMap<(usize, usize), f32> = HashMap::new();
    if normalize {
        for d in &decoded {
            let p = d.3.data.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let e = peaks.entry((d.0, d.1)).or_insert(0.0);
            *e = e.max(p);
        }
    }
    {
        for (pi, slot, lv, s, room) in decoded {
            let gain = peaks.get(&(pi, slot)).map(|p| if *p > 1e-6 { (0.89 / p).min(16.0) } else { 1.0 }).unwrap_or(1.0);
            let mut s = finish(s, gain);
            if room.len() == s.data.len() {
                s.room = to_16_bit(&room, s.sr, gain);
            }
            // a silent recording would drop hits
            if hit_level(&s) < 1e-4 {
                continue;
            }
            count += 1;
            let layers = if slot == 0 { &mut pieces[pi] } else { &mut alt[pi] };
            let s = Arc::new(s);
            match layers.iter_mut().find(|l| (l.level - lv).abs() < 1e-3) {
                Some(l) => l.takes.push(s),
                None => layers.push(Layer { level: lv, trim: 1.0, takes: vec![s] }),
            }
        }
    }
    for l in pieces.iter_mut().chain(alt.iter_mut()) {
        l.sort_by(|a, b| a.level.partial_cmp(&b.level).unwrap());
        balance(l);
    }
    // no half-open recordings: borrow the open hat (it gets cut short by the next hat)
    if pieces[Piece::HatHalf.idx()].is_empty() && !pieces[Piece::HatOpen.idx()].is_empty() {
        pieces[Piece::HatHalf.idx()] = share(&pieces[Piece::HatOpen.idx()]);
    }
    let mut pitch = [1.0f32; NPIECE];
    // Kits with only two toms: make a middle tom from the high one, tuned down.
    let (hi, mid, lo) = (Piece::TomHigh.idx(), Piece::TomMid.idx(), Piece::TomFloor.idx());
    if pieces[mid].is_empty() {
        if !pieces[hi].is_empty() {
            pieces[mid] = share(&pieces[hi]);
            pitch[mid] = 0.84;
        } else if !pieces[lo].is_empty() {
            pieces[mid] = share(&pieces[lo]);
            pitch[mid] = 1.18;
        }
    }
    if pieces[hi].is_empty() && !pieces[mid].is_empty() {
        pieces[hi] = share(&pieces[mid]);
        pitch[hi] = 1.17 * pitch[mid];
    }
    let drums = pieces.iter().filter(|p| !p.is_empty()).count();
    if drums == 0 {
        return Err("couldn't recognise any drums from the file names".into());
    }
    // overhead / room recordings (like Salamander) already carry the snare
    // buzzing under the kick; close-miked one-shots usually don't
    let buzz = if name.to_lowercase().contains("salamander") { 0.0 } else { 0.4 };
    // No China or splash recordings (the built-in kit has neither): make them
    // from a real crash, not from the synth. A China is darker, shorter and
    // trashier; a splash is a small, bright crash that's gone in a second.
    let (mut decay, mut drive) = ([0.0f32; NPIECE], [0.0f32; NPIECE]);
    let crash = Piece::Crash.idx();
    let donor = share(if !alt[crash].is_empty() { &alt[crash] } else { &pieces[crash] });
    if !donor.is_empty() {
        let (ch, sp) = (Piece::China.idx(), Piece::Splash.idx());
        if pieces[ch].is_empty() {
            pieces[ch] = share(&donor);
            pitch[ch] = 0.9;
            decay[ch] = 2.4;
            drive[ch] = 4.0;
        }
        if pieces[sp].is_empty() {
            pieces[sp] = share(&donor);
            pitch[sp] = 1.6;
            decay[sp] = 4.0;
        }
    }
    Ok(SampleKit { builtin: false, studio: false, name, folder, pieces, alt, pitch, decay, drive, drums, files: count, buzz })
}

fn share(layers: &[Layer]) -> Vec<Layer> {
    layers.iter().map(|l| Layer { level: l.level, trim: l.trim, takes: l.takes.clone() }).collect()
}

fn config_file() -> Option<PathBuf> {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok()?;
    Some(Path::new(&home).join(".config").join("session-drummer").join("sample-folder.txt"))
}

pub fn remember(folder: &Path) {
    if let Some(f) = config_file() {
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let _ = std::fs::write(f, folder.to_string_lossy().as_bytes());
    }
}

/// The folder chosen last time, or a drum library found in the usual places.
pub fn find_default() -> Option<PathBuf> {
    // only a folder the user picked; otherwise the built-in kit plays
    let f = config_file()?;
    let p = PathBuf::from(std::fs::read_to_string(f).ok()?.trim());
    p.is_dir().then_some(p)
}

/// Forget the chosen folder so the built-in kit is used again.
pub fn forget() {
    if let Some(f) = config_file() {
        let _ = std::fs::remove_file(f);
    }
}

/// Where the closed hi-hat sound comes from (`Shared::hat_mode`).
pub const HAT_KIT: u8 = 0;
pub const HAT_BUILTIN: u8 = 1;
pub const HAT_SYNTH: u8 = 2;
pub const HAT_CUSTOM: u8 = 3;
pub const HAT_SOURCES: [&str; 4] = ["Kit's own", "Built-in recording", "Synth", "Your own sample"];

/// Real closed hi-hat recordings built into the program (Salamander Drumkit,
/// CC BY-SA 3.0), so the hat sounds real even with no sample folder installed.
pub fn builtin_closed_hat() -> Arc<Vec<Layer>> {
    static HAT: OnceLock<Arc<Vec<Layer>>> = OnceLock::new();
    HAT.get_or_init(|| {
        let soft: [&'static [u8]; 6] = [
            include_bytes!("../assets/hihat-closed/soft_1.flac"),
            include_bytes!("../assets/hihat-closed/soft_2.flac"),
            include_bytes!("../assets/hihat-closed/soft_3.flac"),
            include_bytes!("../assets/hihat-closed/soft_4.flac"),
            include_bytes!("../assets/hihat-closed/soft_5.flac"),
            include_bytes!("../assets/hihat-closed/soft_6.flac"),
        ];
        let hard: [&'static [u8]; 6] = [
            include_bytes!("../assets/hihat-closed/hard_1.flac"),
            include_bytes!("../assets/hihat-closed/hard_2.flac"),
            include_bytes!("../assets/hihat-closed/hard_3.flac"),
            include_bytes!("../assets/hihat-closed/hard_4.flac"),
            include_bytes!("../assets/hihat-closed/hard_5.flac"),
            include_bytes!("../assets/hihat-closed/hard_6.flac"),
        ];
        let layer = |level: f32, files: &[&'static [u8]]| Layer {
            level,
            trim: 1.0,
            takes: files.iter().filter_map(|b| Src::Mem("hat", b).decode(2.0)).map(|r| Arc::new(finish(r, 1.0))).collect(),
        };
        let mut layers = vec![layer(0.35, &soft), layer(0.78, &hard)];
        balance(&mut layers);
        Arc::new(layers)
    })
    .clone()
}

/// Recorded clap, tambourine, shaker and congas (CC0, `tools/make-perc.py`).
/// Kept apart from the built-in kit so they also fill the gaps in a sample
/// folder of your own, and so songs from before 0.11 can go without them.
pub struct PercSet {
    pieces: Vec<(Piece, Vec<Layer>)>,
}

impl PercSet {
    pub fn get(&self, piece: Piece) -> &[Layer] {
        self.pieces.iter().find(|p| p.0 == piece).map_or(&[], |p| &p.1)
    }
}

/// Decoded once and shared, like `builtin()`. Call it off the audio thread.
pub fn builtin_perc() -> Arc<PercSet> {
    static PERC: OnceLock<Arc<PercSet>> = OnceLock::new();
    PERC.get_or_init(|| {
        let layer = |level: f32, files: &[&'static [u8]]| Layer {
            level,
            trim: 1.0,
            takes: files.iter().filter_map(|b| Src::Mem("perc", b).decode(2.0)).map(|r| Arc::new(finish(r, 1.0))).collect(),
        };
        let mut pieces = vec![
            (Piece::Clap, vec![
            layer(0.78, &[
                include_bytes!("../assets/perc/clap_F_1.flac"),
                include_bytes!("../assets/perc/clap_F_2.flac"),
                include_bytes!("../assets/perc/clap_F_3.flac"),
                include_bytes!("../assets/perc/clap_F_4.flac"),
                include_bytes!("../assets/perc/clap_F_5.flac"),
                include_bytes!("../assets/perc/clap_F_6.flac"),
            ]),
            ]),
            (Piece::Tambourine, vec![
            layer(0.78, &[
                include_bytes!("../assets/perc/tambourine_F_1.flac"),
                include_bytes!("../assets/perc/tambourine_F_2.flac"),
                include_bytes!("../assets/perc/tambourine_F_3.flac"),
                include_bytes!("../assets/perc/tambourine_F_4.flac"),
                include_bytes!("../assets/perc/tambourine_F_5.flac"),
                include_bytes!("../assets/perc/tambourine_F_6.flac"),
                include_bytes!("../assets/perc/tambourine_F_7.flac"),
                include_bytes!("../assets/perc/tambourine_F_8.flac"),
            ]),
            ]),
            (Piece::Shaker, vec![
            layer(0.78, &[
                include_bytes!("../assets/perc/shaker_F_1.flac"),
                include_bytes!("../assets/perc/shaker_F_2.flac"),
                include_bytes!("../assets/perc/shaker_F_3.flac"),
                include_bytes!("../assets/perc/shaker_F_4.flac"),
            ]),
            ]),
            (Piece::CongaHi, vec![
            layer(0.35, &[
                include_bytes!("../assets/perc/conga_hi_P_1.flac"),
                include_bytes!("../assets/perc/conga_hi_P_2.flac"),
            ]),
            layer(0.78, &[
                include_bytes!("../assets/perc/conga_hi_F_1.flac"),
                include_bytes!("../assets/perc/conga_hi_F_2.flac"),
            ]),
            ]),
            (Piece::CongaLo, vec![
            layer(0.35, &[
                include_bytes!("../assets/perc/conga_lo_P_1.flac"),
                include_bytes!("../assets/perc/conga_lo_P_2.flac"),
            ]),
            layer(0.78, &[
                include_bytes!("../assets/perc/conga_lo_F_1.flac"),
                include_bytes!("../assets/perc/conga_lo_F_2.flac"),
            ]),
            ]),
        ];
        for (piece, layers) in &mut pieces {
            balance(layers);
            // sit in the mix where the synthesized sound did
            let level = match piece {
                Piece::Clap => 2.4,
                Piece::Tambourine => 0.86,
                Piece::Shaker => 2.1,
                Piece::CongaHi => 1.05,
                _ => 1.2,
            };
            layers.iter_mut().for_each(|l| l.trim *= level);
        }
        Arc::new(PercSet { pieces })
    })
    .clone()
}

/// One WAV/FLAC file used as a single-sample closed hi-hat.
pub fn load_one_shot(path: &Path) -> Result<Arc<Vec<Layer>>, String> {
    let s = decode(path, 4.0).ok_or("not an audio file this can read (WAV, FLAC, AIFF, OGG, MP3)")?;
    if s.frames < 16 {
        return Err("the file is empty".into());
    }
    Ok(Arc::new(vec![Layer { level: 0.75, trim: 1.0, takes: vec![Arc::new(s)] }]))
}

/// One playing recorded hit.
pub struct SVoice {
    s: Arc<Sample>,
    pos: f64,
    rate: f64,
    gain: f32,
    pan: f32,
    send: f32,
    choke: f32,
    choke_rate: f32,
    pub open_hat: bool,
    pub group: u8,
    /// Which physical drum or cymbal this is (piece, and which of two crashes).
    pub kind: u16,
    /// Where the stick landed: below 0 nearer the centre (darker, fatter),
    /// above 0 nearer the edge or on the rim (brighter, more ring).
    tilt: f32,
    lp: [f32; 2],
    lp_a: f32,
    /// Overdrive into a trashy edge (0 = clean).
    drive: f32,
    /// How much of the room mics to mix in, for recordings that have them.
    room: f32,
}

impl SVoice {
    /// The foot closes the hat: gone in a few tens of milliseconds.
    pub fn choke(&mut self) {
        if self.choke == 0.0 || self.choke_rate < 40.0 {
            self.choke = self.choke.max(1.0);
            self.choke_rate = 40.0; // ~25 ms: the cymbals clamp shut, not a mute button
        }
    }
    /// The open hat is struck again: the old ring blends into the new one.
    pub fn choke_soft(&mut self) {
        self.choke_with(7.0);
    }
    /// The same cymbal is struck again: its old ring is absorbed into the new
    /// one instead of piling up on top of it.
    pub fn choke_with(&mut self, rate: f32) {
        if self.choke == 0.0 {
            self.choke = 1.0;
            self.choke_rate = rate;
        }
    }
    /// Set up for this drummer: the room around the drum, its tuning, and how
    /// quickly a damped head stops ringing.
    pub fn set_up(&mut self, room: f32, tune: f32, damp: f32) {
        self.room = room;
        self.rate *= tune as f64;
        if damp > 0.0 && self.choke == 0.0 {
            (self.choke, self.choke_rate) = (1.0, damp);
        }
    }
    pub fn done(&self) -> bool {
        self.pos as usize + 1 >= self.s.frames || (self.choke > 0.0 && self.choke * self.choke_rate > 180_000.0)
    }
    pub fn next(&mut self, out_sr: f32) -> (f32, f32, f32) {
        let i = self.pos as usize;
        if i + 1 >= self.s.frames {
            return (0.0, 0.0, 0.0);
        }
        let f = (self.pos - i as f64) as f32;
        let d = &self.s.data;
        let rm = if self.room > 0.0 && self.s.room.len() == d.len() { &self.s.room[..] } else { &[] };
        // 4-point Hermite: far fewer artefacts than a straight line when the
        // kit's rate differs from the host's or a drum is retuned
        let at = |k: usize, c: usize| {
            let k = k.min(self.s.frames - 1) * 2 + c;
            d[k] as f32 + rm.get(k).map_or(0.0, |x| *x as f32 * self.room)
        };
        let h = |c: usize| {
            let (y0, y1, y2, y3) = (at(i.saturating_sub(1), c), at(i, c), at(i + 1, c), at(i + 2, c));
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            ((c3 * f + c2) * f + c1) * f + y1
        };
        let (l, r) = (h(0), h(1));
        self.pos += self.rate * self.s.sr as f64 / out_sr as f64;
        let mut g = self.gain / 32768.0;
        if self.choke > 0.0 {
            self.choke += 1.0;
            g *= (-(self.choke / out_sr) * self.choke_rate).exp();
        }
        let (mut l, mut r) = (l * g, r * g);
        if self.tilt != 0.0 {
            if self.lp_a == 0.0 {
                self.lp_a = 1.0 - (-std::f32::consts::TAU * 1800.0 / out_sr).exp();
            }
            // tilt the tone around ~1.8 kHz: lows stay, highs rise or fall
            self.lp[0] += self.lp_a * (l - self.lp[0]);
            self.lp[1] += self.lp_a * (r - self.lp[1]);
            l += self.tilt * (l - self.lp[0]);
            r += self.tilt * (r - self.lp[1]);
        }
        if self.drive > 0.0 {
            // the upturned edge of a China: loud hits flatten into a roar
            let d = self.drive;
            l = (l * d).tanh() / d * 1.5;
            r = (r * d).tanh() / d * 1.5;
        }
        let l2 = l * (1.0 - self.pan).min(1.0);
        let r2 = r * (1.0 + self.pan).min(1.0);
        (l2, r2, (l + r) * 0.5 * self.send)
    }
}

/// Pick a layer and a take like a sampler does: the layer nearest to how hard
/// the hit is, a different take from last time, and a gain that blends layers.
#[allow(clippy::too_many_arguments)]
pub fn voice(kit: &SampleKit, piece: Piece, vel: u8, rnd: f32, last: &mut [usize; NPIECE], pitch: f32, width: f32, big: bool) -> Option<SVoice> {
    let alt = &kit.alt[piece.idx()];
    let use_alt = !alt.is_empty()
        && match piece {
            // heavy styles play the deeper, unmuffled snare
            Piece::Snare => big,
            // a real kit has two crashes; the drummer moves between them
            Piece::Crash => (rnd * 7919.0).fract().abs() < 0.4,
            _ => false,
        };
    let layers = if use_alt { alt } else { &kit.pieces[piece.idx()] };
    let mut sv = layer_voice(layers, piece, vel, rnd, last, kit.pitch[piece.idx()] * pitch, width)?;
    sv.kind += use_alt as u16;
    if kit.decay[piece.idx()] > 0.0 {
        sv.choke = 1.0;
        sv.choke_rate = kit.decay[piece.idx()];
    }
    sv.drive = kit.drive[piece.idx()];
    strike(&mut sv, piece, vel, rnd);
    Some(sv)
}

/// No two hits land in the same spot: shift the tone, pitch and level a little
/// per hit, the way the stick wanders across the head.
pub fn strike(sv: &mut SVoice, piece: Piece, vel: u8, rnd: f32) {
    // independent-looking numbers from the one random value
    let a = ((rnd * 104_729.0).fract().abs() * 2.0 - 1.0).clamp(-1.0, 1.0);
    let b = ((rnd * 7_368_787.0).fract().abs() * 2.0 - 1.0).clamp(-1.0, 1.0);
    let v = vel as f32 / 127.0;
    let (spread, hard) = match piece {
        // the snare shows it most; hard backbeats drift toward the rim
        Piece::Snare => (0.28, 0.35),
        Piece::TomHigh | Piece::TomMid | Piece::TomFloor => (0.2, 0.15),
        Piece::Kick => (0.1, 0.0),
        Piece::Ride | Piece::Crash | Piece::China | Piece::Splash => (0.15, 0.0),
        _ => return,
    };
    sv.tilt = (a * spread + (v - 0.75).max(0.0) * hard * 4.0 * spread).clamp(-0.4, 0.6);
    sv.rate *= 1.0 + 0.004 * b as f64;
    sv.gain *= 1.0 + 0.04 * a * b;
}

/// Play one hit from a set of velocity layers.
pub fn layer_voice(layers: &[Layer], piece: Piece, vel: u8, rnd: f32, last: &mut [usize; NPIECE], rate: f32, width: f32) -> Option<SVoice> {
    if layers.is_empty() || layers.iter().all(|l| l.takes.is_empty()) {
        return None;
    }
    let v = (vel as f32 / 127.0).clamp(0.02, 1.0);
    // small random nudge so neighbouring layers mix naturally
    let target = (v + rnd * 0.06).clamp(0.0, 1.0);
    let layer = layers
        .iter()
        .filter(|l| !l.takes.is_empty())
        .min_by(|a, b| (a.level - target).abs().partial_cmp(&(b.level - target).abs()).unwrap())
        .unwrap();
    let n = layer.takes.len();
    let mut k = ((rnd * 0.5 + 0.5) * n as f32) as usize % n.max(1);
    if n > 1 && k == last[piece.idx()] {
        k = (k + 1) % n;
    }
    last[piece.idx()] = k;
    let gain = layer.trim * ((v / layer.level.max(0.05)).powf(TOUCH)).clamp(0.35, 1.6) * v.powf(0.35);
    let pan = match piece {
        Piece::TomHigh => -0.12,
        Piece::TomFloor => 0.15,
        Piece::Tambourine => 0.35,
        Piece::Shaker => -0.35,
        Piece::China => 0.4,
        _ => 0.0,
    } * width;
    let send = match piece {
        Piece::Kick => 0.2,
        Piece::Snare | Piece::SideStick | Piece::Clap => 0.8,
        Piece::TomHigh | Piece::TomMid | Piece::TomFloor => 0.7,
        Piece::Crash | Piece::China | Piece::Splash | Piece::Ride | Piece::RideBell => 0.25,
        _ => 0.3,
    };
    Some(SVoice {
        s: layer.takes[k].clone(),
        pos: 0.0,
        rate: rate as f64,
        gain: gain * 0.55,
        pan,
        send,
        choke: 0.0,
        choke_rate: 90.0,
        open_hat: matches!(piece, Piece::HatOpen | Piece::HatHalf),
        group: piece.group() as u8,
        kind: piece.idx() as u16 * 2,
        tilt: 0.0,
        lp: [0.0; 2],
        lp_a: 0.0,
        drive: 0.0,
        room: 0.0,
    })
}

#[cfg(test)]
mod tests {
    /// How loud a hit comes out: the recording's level times the gain it's played at.
    fn hit_db(layers: &[super::Layer], piece: super::Piece, vel: u8) -> f32 {
        let mut last = [usize::MAX; super::NPIECE];
        let n = 24;
        let sum: f32 = (0..n)
            .map(|i| {
                let v = super::layer_voice(layers, piece, vel, i as f32 / n as f32 * 2.0 - 1.0, &mut last, 1.0, 1.0).unwrap();
                20.0 * (super::hit_level(&v.s) * v.gain).max(1e-6).log10()
            })
            .sum();
        sum / n as f32
    }

    #[test]
    fn harder_hits_are_louder() {
        for kit in [super::builtin().unwrap(), super::studio().unwrap()] {
            for piece in [Piece::Kick, Piece::Snare, Piece::TomHigh, Piece::TomFloor, Piece::Crash, Piece::HatClosed] {
                let sets = [&kit.pieces[piece.idx()], &kit.alt[piece.idx()]];
                for layers in sets.into_iter().filter(|l| !l.is_empty()) {
                    let (soft, mid, hard) = (hit_db(layers, piece, 35), hit_db(layers, piece, 75), hit_db(layers, piece, 118));
                    assert!(mid - soft > 3.0 && hard - mid > 2.0 && hard - soft < 20.0, "{piece:?}: {soft:.1} {mid:.1} {hard:.1} dB");
                }
            }
        }
    }

    #[test]
    fn no_recording_is_silent() {
        for kit in [super::builtin().unwrap(), super::studio().unwrap()] {
            for (i, layers) in kit.pieces.iter().chain(&kit.alt).enumerate() {
                for l in layers {
                    assert!(l.takes.iter().all(|t| super::hit_level(t) > 1e-3), "drum {i}, level {}", l.level);
                }
            }
        }
    }

    use super::*;

    /// The Studio Kit has every drum the Classic Kit has, with room mics on
    /// the drums, and every drummer has their own set-up of it.
    #[test]
    fn studio_kit_is_complete() {
        let (old, new) = (builtin().unwrap(), studio().unwrap());
        for p in Piece::ALL {
            assert!(new.has(p) || !old.has(p), "{p:?} is missing");
        }
        for p in [Piece::Kick, Piece::Snare, Piece::TomHigh, Piece::Crash] {
            assert!(new.pieces[p.idx()].iter().flat_map(|l| &l.takes).all(|t| t.room.len() == t.data.len()), "{p:?} has no room mics");
        }
        let mut sounds: Vec<_> = crate::groove::STYLES.iter().map(|s| format!("{:?}", crate::synth::sound_of(s.drummer))).collect();
        sounds.sort();
        sounds.dedup();
        assert_eq!(sounds.len(), crate::groove::STYLES.len());
    }

    #[test]
    fn builtin_kit_has_real_china_and_splash() {
        let k = load_builtin().unwrap();
        for p in [Piece::China, Piece::Splash] {
            assert!(!k.pieces[p.idx()].is_empty(), "{p:?} would fall back to the synth");
            assert!(k.decay[p.idx()] > 0.0);
        }
        assert!(k.drive[Piece::China.idx()] > 0.0);
    }
}
