//! "Listen to a song": hear a recording's tempo, bars, form and energy, and
//! lay the drummer's song out to match. Pure Rust, offline, run on a worker
//! thread; see `docs/design/phase-1.md`.

pub mod beat;
#[allow(dead_code)] // used by the plug-in (phase 2), not the standalone app
pub mod live;
pub mod onset;
pub mod structure;

use crate::groove::{Meter, Perf, Section, Style};
use onset::FPS;
use std::path::{Path, PathBuf};

/// Frame position → time of the onset that frame reports (the flux peaks
/// when a hit is part-way into the analysis window). Measured by
/// `latency_is_calibrated`.
pub const LATENCY: f32 = -0.069;
/// Novelty a bar line needs to become a section boundary.
pub const LAMBDA: f32 = 0.12;
/// Waveform overview points kept for the timeline.
const PEAKS: usize = 1600;
/// How far the bass, rather than the accents of the whole band, decides the
/// kick; how strong a step must be against the bar's strongest; most kicks a bar.
const KICK_BASS: f32 = 0.65;
const KICK_REL: f32 = 0.45;
const KICK_MAX: usize = 5;
/// How far a step must stand out from its bar for the song to insist on a
/// kick there, and how little (of the strongest step) leaves it empty.
const NUDGE_ON: f32 = 0.4;
const NUDGE_OFF: f32 = 0.4;
/// A beat this far below its section (dB) is a stop.
const REST_DB: f32 = 20.0;

/// What was heard in a recording. Saved with the song, so the timeline can
/// show it and boundaries can be re-sliced after edits.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Heard {
    pub source: PathBuf,
    pub duration: f32,
    pub tempo: f32,
    /// Spread of the local tempo (0.02 = ±1%); above ~0.02 the song wasn't
    /// played to a click and the drummer only matches it on average.
    pub drift: f32,
    /// Twice or half the tempo, when the song could be heard that way too.
    #[serde(default)]
    pub alt_tempo: Option<f32>,
    pub beats_per_bar: u8,
    /// Start of each heard bar (seconds into the file), plus the end of the last.
    pub bar_times: Vec<f32>,
    /// The kick this song asks for, per heard bar (from its bass and accents):
    /// bit s = step s of the bar.
    pub follow: Vec<u32>,
    /// `Section::nudge` per heard bar; empty when the bars aren't in 4/4.
    #[serde(default)]
    pub nudge: Vec<[u16; 2]>,
    /// How much louder or softer each bar is than its section (dB).
    #[serde(default)]
    pub level: Vec<f32>,
    /// Beats where the band stops, per heard bar: bit b = beat b.
    #[serde(default)]
    pub rests: Vec<u8>,
    /// Bars that end a phrase inside a section (the drummer may fill there).
    pub phrase_end: Vec<bool>,
    pub sections: Vec<HeardSection>,
    /// Waveform overview: (min, max) per point across the whole file.
    pub peaks: Vec<(f32, f32)>,
    /// Learned in the plug-in from the Listen input (bar lines from the host),
    /// not from a file.
    #[serde(default)]
    pub live: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HeardSection {
    pub name: String,
    pub bars: u32,
    /// 0..1 across the song: how loud, and how many onsets per bar.
    pub energy: f32,
    pub density: f32,
    /// Strokes per bar that carry the part (4, 8 or 16); 0 = not measured.
    #[serde(default)]
    pub pulse: u8,
}

impl Heard {
    pub fn first_downbeat(&self) -> f32 {
        self.bar_times.first().copied().unwrap_or(0.0)
    }

    pub fn meter(&self) -> Meter {
        if self.beats_per_bar == 3 { Meter::Three } else { Meter::Four }
    }

    /// Evenly spaced bars (played to a click), so one tempo fits the song.
    pub fn steady(&self) -> bool {
        let n = self.bars();
        if n < 2 {
            return true;
        }
        let bar = (self.bar_times[n] - self.bar_times[0]) / n as f32;
        self.bar_times.iter().enumerate().all(|(i, t)| (t - self.bar_times[0] - i as f32 * bar).abs() < 0.015)
    }

    /// Bar line of every heard bar as (tick, seconds): the drummer's clock
    /// while playing along, so the drums stay with a band that drifts.
    pub fn grid(&self) -> Vec<(f64, f64)> {
        let bar = self.meter().bar_ticks() as f64;
        self.bar_times.iter().enumerate().map(|(i, &t)| (i as f64 * bar, t as f64)).collect()
    }

    /// The tempo of each bar (tick, bpm), for a MIDI file that lines up with
    /// the recording. Empty when one tempo fits, or when a DAW set the bars.
    pub fn tempo_map(&self) -> Vec<(u32, f32)> {
        if self.live || self.steady() {
            return Vec::new();
        }
        let m = self.meter();
        let quarters = m.bar_ticks() as f32 / crate::groove::PPQ as f32;
        self.bar_times.windows(2).enumerate().map(|(i, w)| (i as u32 * m.bar_ticks(), 60.0 * quarters / (w[1] - w[0]).max(0.05))).collect()
    }

    pub fn bars(&self) -> usize {
        self.bar_times.len().saturating_sub(1)
    }
}

/// Novelty used for section boundaries: 4 and 8 bars each side, averaged
/// (the 2-bar scale only marks phrases inside a section).
pub fn song_novelty(s: &[Vec<f32>]) -> Vec<f32> {
    let a = structure::novelty(s, 4);
    let b = structure::novelty(s, 8);
    a.iter().zip(&b).map(|(x, y)| 0.5 * (x + y)).collect()
}

fn spread(v: &[f32]) -> Vec<f32> {
    let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    v.iter().map(|&x| if hi - lo > 1e-6 { (x - lo) / (hi - lo) } else { 0.5 }).collect()
}

/// Read and analyse a file. `tempo` forces the tempo (the ½× / 2× buttons).
pub fn analyse(path: &Path, tempo: Option<f32>) -> Result<Heard, String> {
    let (stereo, sr) = crate::samples::decode_song(path, 15.0 * 60.0).ok_or("Couldn't read that file as audio")?;
    let mono = onset::to_mono(&stereo, sr);
    let mut h = analyse_mono(&mono, tempo)?;
    h.source = path.to_path_buf();
    Ok(h)
}

/// The whole pipeline on a mono signal at `onset::SR`.
pub fn analyse_mono(x: &[f32], tempo: Option<f32>) -> Result<Heard, String> {
    let fr = onset::frames(x);
    let env = onset::envelope(&fr.flux);
    let low = onset::envelope(&fr.flux_low);
    let b = beat::beats(&env, &onset::pulse(&fr), &fr.rms, tempo.map(|t| 60.0 * FPS / t.clamp(30.0, 300.0)));
    if b.frames.len() < 8 {
        return Err("Couldn't hear a steady beat in that file".into());
    }
    let (m, ph, late) = beat::meter_and_downbeat(&fr, &low, &b.frames);
    let beats = if late { b.frames.windows(2).map(|w| 0.5 * (w[0] + w[1])).collect() } else { b.frames };
    // bar lines on every m-th beat from the first downbeat; a last bar with
    // at least half its beats played is kept
    let mut edges: Vec<f32> = beats.iter().skip(ph).step_by(m).copied().collect();
    let period = 60.0 * FPS / b.tempo;
    let left = beats.len() - ph - (edges.len() - 1) * m;
    if left * 2 >= m || edges.len() < 2 {
        edges.push(edges.last().unwrap() + m as f32 * period);
    }
    if edges.len() < 3 {
        return Err("That recording is too short to hear any bars".into());
    }
    let mut h = analyse_bars(x, &fr, &edges, m)?;
    h.tempo = b.tempo;
    h.drift = b.drift;
    h.alt_tempo = b.alt_tempo;
    Ok(h)
}

/// Form, energy, bass-follow masks and phrase ends of `x`, given its bar
/// lines (`edges`, in analysis frames) and beats per bar `m`. Shared by the
/// file analysis (bar lines from the beat tracker) and the plug-in (bar
/// lines from the host). Tempo fields are left for the caller.
pub fn analyse_bars(x: &[f32], fr: &onset::Frames, edges: &[f32], m: usize) -> Result<Heard, String> {
    let nbars = edges.len() - 1;
    if nbars < 2 {
        return Err("That recording is too short to hear any bars".into());
    }
    let env = onset::envelope(&fr.flux);
    let low = onset::envelope(&fr.flux_low);
    let edges = edges.to_vec();

    // form
    let feats = structure::bar_features(fr, &edges);
    let sim = structure::similarity(&feats);
    let nov = song_novelty(&sim);
    let cuts = structure::boundaries(&nov, nbars, LAMBDA);
    if std::env::var("SD_LISTEN_DEBUG").is_ok() {
        let n4 = structure::novelty(&sim, 4);
        let n8 = structure::novelty(&sim, 8);
        for i in 1..nbars {
            eprintln!("{i:3} {:5.1}s  n2+4 {:5.2}  n4 {:5.2}  n8 {:5.2}{}", edges[i] / FPS - LATENCY, nov[i], n4[i], n8[i], if cuts.contains(&i) { "  <cut" } else { "" });
        }
    }
    let (segs, merged) = structure::merge_repeats(structure::group(&sim, &cuts, nbars));

    // loudness and busyness per bar, then per section
    let bar_db: Vec<f32> = (0..nbars)
        .map(|i| {
            let (a, z) = (edges[i] as usize, (edges[i + 1] as usize).min(fr.len()));
            let e = fr.rms[a.min(z)..z].iter().map(|r| r * r).sum::<f32>() / z.saturating_sub(a).max(1) as f32;
            10.0 * (e + 1e-10).log10()
        })
        .collect();
    let hits = onset::pick(&env, 0.3, 1.0);
    let bar_of = |t: f32| edges.partition_point(|&e| e <= t).checked_sub(1).filter(|&k| k < nbars);
    let mut bar_hits = vec![0u32; nbars];
    for &(t, _) in &hits {
        if let Some(k) = bar_of(t as f32) {
            bar_hits[k] += 1;
        }
    }
    let seg_mean = |v: &dyn Fn(usize) -> f32, s: &structure::Segment| (s.start..s.start + s.bars).map(v).sum::<f32>() / s.bars as f32;
    // averaged as energy: a silent bar (a stop) barely lowers its section
    let loud: Vec<f32> = segs.iter().map(|s| 10.0 * (seg_mean(&|i| 10f32.powf(bar_db[i] / 10.0), s) + 1e-10).log10()).collect();
    let busy: Vec<f32> = segs.iter().map(|s| seg_mean(&|i| bar_hits[i] as f32, s)).collect();
    let names = structure::names(&segs, &loud);
    // a song that hardly changes level keeps everything mid-way
    let loud_range = loud.iter().cloned().fold(f32::MIN, f32::max) - loud.iter().cloned().fold(f32::MAX, f32::min);
    let energy = if loud_range < 3.0 { vec![0.5; loud.len()] } else { spread(&loud) };
    // likewise one that is about as busy all through
    let (least, most) = busy.iter().fold((f32::MAX, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
    let density = if most - least < 0.25 * most { vec![0.5; busy.len()] } else { spread(&busy) };

    // the kick: bass onsets and accents on the step grid of each bar
    let steps = if m == 3 { Meter::Three.steps() } else { Meter::Four.steps() };
    let lows = onset::pick(&low, 0.5, 1.0);
    let (low_grid, full_grid) = (on_grid(&lows, &edges, steps), on_grid(&hits, &edges, steps));
    let vote = votes(&low_grid, &full_grid);
    let follow = kick_part(&vote, &segs, m);
    let nudge = if steps == 16 { nudges(&vote, &segs) } else { Vec::new() };
    // the pulse: does the band move in quarters, 8ths or 16ths?
    let pulse: Vec<u8> = segs
        .iter()
        .map(|s| {
            let per_bar = |on: &dyn Fn(usize) -> bool| {
                (s.start..s.start + s.bars).map(|b| (0..steps).filter(|&i| on(i) && full_grid[b][i] > 0.2).count()).sum::<usize>() as f32 / s.bars as f32
            };
            if m != 4 {
                0
            } else if per_bar(&|i| i % 2 == 1) >= 3.0 {
                16
            } else if per_bar(&|i| i % 4 == 2) >= 1.0 {
                8
            } else {
                4
            }
        })
        .collect();
    // each bar against its section, and the beats where the band drops out
    let mut level = vec![0.0f32; nbars];
    let mut rests = vec![0u8; nbars];
    for (s, &l) in segs.iter().zip(&loud) {
        for b in s.start..s.start + s.bars {
            level[b] = (bar_db[b] - l).clamp(-6.0, 6.0);
            for q in 0..m {
                let at = |q: usize| edges[b] + (edges[b + 1] - edges[b]) * q as f32 / m as f32;
                // frames wholly inside the beat (a frame is as long as WIN,
                // and an onset shows up LATENCY before its own frame)
                let late = -LATENCY * FPS;
                let (a, z) = ((at(q) + late).ceil() as usize + 1, (at(q + 1) + late - onset::WIN as f32 / onset::HOP as f32) as usize);
                let z = z.min(fr.len());
                if a < z {
                    let p = fr.rms[a..z].iter().map(|r| r * r).sum::<f32>() / (z - a) as f32;
                    if 10.0 * (p + 1e-10).log10() < l - REST_DB {
                        rests[b] |= 1 << q;
                    }
                }
            }
        }
    }

    // phrase ends: clear phrase-scale changes on 4-bar lines inside a section
    let nov2 = structure::novelty(&sim, 2);
    let mut phrase_end = vec![false; nbars];
    // where two takes of the same part were joined, a phrase ends
    for &m in &merged {
        phrase_end[m - 1] = true;
    }
    for s in &segs {
        for j in (4..s.bars.saturating_sub(1)).step_by(4) {
            if nov2[s.start + j] > 0.5 * LAMBDA {
                phrase_end[s.start + j - 1] = true;
            }
        }
    }

    let peaks: Vec<(f32, f32)> = {
        let per = (x.len() / PEAKS).max(1);
        x.chunks(per).map(|c| c.iter().fold((0.0f32, 0.0f32), |(lo, hi), &v| (lo.min(v), hi.max(v)))).collect()
    };
    let to_s = |f: f32| (f / FPS - LATENCY).max(0.0);
    Ok(Heard {
        source: PathBuf::new(),
        duration: x.len() as f32 / onset::SR,
        tempo: 0.0,
        drift: 0.0,
        alt_tempo: None,
        beats_per_bar: m as u8,
        bar_times: edges.iter().map(|&e| to_s(e)).collect(),
        follow,
        nudge,
        level,
        rests,
        phrase_end,
        sections: segs
            .iter()
            .zip(&names)
            .enumerate()
            .map(|(i, (s, n))| HeardSection { name: n.to_string(), bars: s.bars as u32, energy: energy[i], density: density[i], pulse: pulse[i] })
            .collect(),
        peaks,
        live: false,
    })
}

/// The hi-hat pattern of this drummer closest to the song's own pulse
/// (`pulse` strokes a bar), or `var` when it's as close as any.
fn hat_for(style: &Style, var: u8, pulse: u8) -> u8 {
    if pulse == 0 {
        return var;
    }
    let miss = |v: u8| {
        let n = style.hats[v as usize % 5].bytes().take(16).filter(|&c| c != b'.').count() as i32;
        (n - pulse as i32).abs()
    };
    (0..5).min_by_key(|&v| (miss(v), v != var, v)).filter(|&v| miss(v) < miss(var)).unwrap_or(var)
}

/// Each onset on its bar's step grid: [bar][step] = strength (0..1 against
/// the song's strong ones).
fn on_grid(onsets: &[(usize, f32)], edges: &[f32], steps: usize) -> Vec<Vec<f32>> {
    let nbars = edges.len() - 1;
    let mut v: Vec<f32> = onsets.iter().map(|o| o.1).collect();
    v.sort_by(f32::total_cmp);
    let top = v.get(v.len() * 9 / 10).copied().unwrap_or(1.0).max(1e-6);
    let mut g = vec![vec![0.0f32; steps]; nbars];
    for &(t, s) in onsets {
        let t = t as f32;
        // a hit a hair before the bar line is the next bar's downbeat
        let ahead = 0.5 * (edges[1] - edges[0]) / steps as f32;
        let Some(k) = edges.partition_point(|&e| e <= t + ahead).checked_sub(1).filter(|&k| k < nbars) else { continue };
        let pos = (t - edges[k]) / (edges[k + 1] - edges[k]) * steps as f32;
        let c = &mut g[k][(pos.round().max(0.0) as usize).min(steps - 1)];
        *c = c.max((s / top).min(1.0));
    }
    g
}

/// How much each step of each bar asks for a kick: its bass notes and accents.
fn votes(low: &[Vec<f32>], full: &[Vec<f32>]) -> Vec<Vec<f32>> {
    // no bass in the recording (a lone guitar or voice): go by the accents
    let sum = |g: &[Vec<f32>]| g.iter().flatten().filter(|v| **v > 0.4).count() as f32 / g.len().max(1) as f32;
    let wl = if sum(low) >= 1.0 { KICK_BASS } else { 0.3 };
    low.iter().zip(full).map(|(l, f)| l.iter().zip(f).map(|(l, f)| wl * l + (1.0 - wl) * f).collect()).collect()
}

/// Steps where a part clearly wants a kick, and steps it clearly leaves
/// empty, per bar: judged over its whole section, in two-bar figures.
fn nudges(vote: &[Vec<f32>], segs: &[structure::Segment]) -> Vec<[u16; 2]> {
    let mut out = vec![[0u16; 2]; vote.len()];
    for s in segs {
        let mean = |st: usize, half: Option<usize>| {
            let v: Vec<f32> = (0..s.bars).filter(|b| half.is_none_or(|h| b % 2 == h)).map(|b| vote[s.start + b][st]).collect();
            v.iter().sum::<f32>() / v.len().max(1) as f32
        };
        for half in 0..2.min(s.bars) {
            let home: [f32; 16] = std::array::from_fn(|st| 0.5 * mean(st, None) + 0.5 * mean(st, Some(half)));
            let avg = home.iter().sum::<f32>() / 16.0;
            let top = home.iter().cloned().fold(0.0, f32::max);
            let mut n = [0u16; 2];
            for (st, &h) in home.iter().enumerate() {
                // the backbeat is the snare's
                if h > avg + NUDGE_ON && st != 4 && st != 12 {
                    n[0] |= 1 << st;
                }
                if top > 0.5 && h < NUDGE_OFF * top {
                    n[1] |= 1 << st;
                }
            }
            (half..s.bars).step_by(2).for_each(|b| out[s.start + b] = n);
        }
    }
    out
}

/// The kick a drummer would play to this part. The song's bass notes and
/// accents vote for each step, helped by what the section keeps repeating (so
/// one stray onset doesn't move the beat); the backbeat is left to the snare
/// unless the band really leans on it.
fn kick_part(vote: &[Vec<f32>], segs: &[structure::Segment], m: usize) -> Vec<u32> {
    let steps = vote.first().map_or(16, |b| b.len());
    let mut out = vec![0u32; vote.len()];
    for s in segs {
        let bars = s.start..s.start + s.bars;
        let mean = |st: usize, odd: Option<usize>| {
            let v: Vec<f32> = bars.clone().filter(|b| odd.is_none_or(|o| (b - s.start) % 2 == o)).map(|b| vote[b][st]).collect();
            v.iter().sum::<f32>() / v.len().max(1) as f32
        };
        for b in bars.clone() {
            let score: Vec<f32> = (0..steps)
                .map(|st| {
                    // two-bar figures: this bar's half of the figure counts too
                    let home = 0.5 * mean(st, None) + 0.5 * mean(st, Some((b - s.start) % 2));
                    let backbeat = m == 4 && (st == 4 || st == 12);
                    0.45 * vote[b][st] + 0.55 * home + if st == 0 { 0.12 } else { 0.0 }
                        - if backbeat { 0.3 } else if st % 2 == 1 { 0.05 } else { 0.0 }
                })
                .collect();
            let top = score.iter().cloned().fold(0.0, f32::max);
            let mut order: Vec<usize> = (0..steps).filter(|&i| score[i] > (KICK_REL * top).max(0.15)).collect();
            order.sort_by(|&a, &b| score[b].total_cmp(&score[a]));
            for &i in order.iter().take(KICK_MAX) {
                out[b] |= 1 << i;
            }
        }
    }
    out
}

/// The drummer's song for what was heard: one section per heard part, with
/// the loudness and complexity it calls for.
pub fn to_sections(h: &Heard, style: &Style) -> Vec<Section> {
    let mut out: Vec<Section> = h
        .sections
        .iter()
        .enumerate()
        .map(|(i, hs)| {
            let mut perf = Perf::for_style(style);
            perf.loudness = 0.25 + 0.65 * hs.energy;
            perf.complexity = 0.3 + 0.4 * hs.density;
            perf.fills = 0.35 + 0.3 * hs.energy;
            if hs.name == "Chorus" {
                perf.cymbals.var = perf.cymbals.var.max(3);
                perf.perc.on = true;
            }
            perf.crash_entry = i > 0;
            // play to the song: its kick, its dynamics, its stops
            perf.follow_rhythm = true;
            perf.hihat.var = hat_for(style, perf.hihat.var, hs.pulse);
            Section {
                name: hs.name.clone(),
                bars: hs.bars.max(1),
                perf,
                seed: 1000 + 37 * i as u64,
                meter: h.meter(),
                edits: Vec::new(),
                follow: Vec::new(),
                nudge: Vec::new(),
                phrase_ends: Vec::new(),
                level: Vec::new(),
                rests: Vec::new(),
            }
        })
        .collect();
    reslice(h, &mut out);
    out
}

/// Hand each section the heard kick, dynamics, stops and phrase ends of the song bars
/// it covers. Run after the sections' lengths change (dragged boundaries).
pub fn reslice(h: &Heard, sections: &mut [Section]) {
    let mut at = 0usize;
    for s in sections.iter_mut() {
        let n = s.bars as usize;
        let range = at.min(h.follow.len())..(at + n).min(h.follow.len());
        s.follow = h.follow[range.clone()].to_vec();
        let part = |v: usize| range.start.min(v)..range.end.min(v);
        s.nudge = h.nudge[part(h.nudge.len())].to_vec();
        s.level = h.level[part(h.level.len())].to_vec();
        s.rests = h.rests[part(h.rests.len())].to_vec();
        s.phrase_ends = h.phrase_end[range].iter().enumerate().filter(|(_, e)| **e).map(|(j, _)| j as u32).collect();
        at += n;
    }
}

/// `--analyse` output: what was heard, for the evaluation harness.
pub fn summary(h: &Heard, secs: f32) -> serde_json::Value {
    let mut bar = 0usize;
    let sections: Vec<serde_json::Value> = h
        .sections
        .iter()
        .map(|s| {
            let start = h.bar_times.get(bar).copied().unwrap_or(0.0);
            let v = serde_json::json!({ "name": s.name, "bars": s.bars, "start_bar": bar + 1, "start_s": (start * 100.0).round() / 100.0, "energy": (s.energy * 100.0).round() / 100.0, "density": (s.density * 100.0).round() / 100.0 });
            bar += s.bars as usize;
            v
        })
        .collect();
    serde_json::json!({
        "file": h.source,
        "analysis_seconds": (secs * 100.0).round() / 100.0,
        "duration_s": h.duration.round(),
        "tempo": (h.tempo * 100.0).round() / 100.0,
        "drift": (h.drift * 1000.0).round() / 1000.0,
        "alt_tempo": h.alt_tempo.map(|t| (t * 100.0).round() / 100.0),
        "beats_per_bar": h.beats_per_bar,
        "first_downbeat_s": (h.first_downbeat() * 1000.0).round() / 1000.0,
        "bars": h.bars(),
        "sections": sections,
        "bass_onsets_per_bar": (h.follow.iter().map(|m| m.count_ones()).sum::<u32>() as f32 / h.follow.len().max(1) as f32 * 10.0).round() / 10.0,
    })
}

#[cfg(test)]
mod tests {
    use super::onset::{tests::hits, SR};
    use super::*;

    #[test]
    fn latency_is_calibrated() {
        let times: Vec<f32> = (0..24).map(|i| 0.71 + i as f32 * 0.41).collect();
        let x = hits(&times, 11.0, |_| 0.6, |_| 80.0);
        let fr = onset::frames(&x);
        let found = onset::pick(&onset::envelope(&fr.flux), 0.3, 1.0);
        let bias = times.iter().zip(&found).map(|(t, (f, _))| *f as f32 / FPS - LATENCY - t).sum::<f32>() / times.len() as f32;
        assert!(bias.abs() < 0.006, "onsets are {:.1} ms late; set LATENCY", bias * 1000.0);
    }

    /// A synthetic band: a bass note on chosen steps, a chord pad whose
    /// pitch and level change per part, hats on 8ths.
    pub(super) fn band(bpm: f32, parts: &[(usize, u32, f32)], bass_steps: &[usize]) -> Vec<f32> {
        let bar = 4.0 * 60.0 / bpm;
        let total: u32 = parts.iter().map(|p| p.1).sum();
        let len = 0.5 + total as f32 * bar + 1.0;
        let mut x = vec![0.0f32; (len * SR) as usize];
        let roots = [110.0, 146.8, 196.0, 130.8];
        // (time, gain, freq) of every bass note and hat
        let mut bass_hits: Vec<(f32, f32, f32)> = Vec::new();
        let mut hat_hits: Vec<(f32, f32, f32)> = Vec::new();
        let mut t0 = 0.5;
        for &(part, bars, level) in parts {
            let root = roots[part];
            for b in 0..bars {
                let bs = t0 + b as f32 * bar;
                bass_hits.extend(bass_steps.iter().map(|&s| (bs + s as f32 * bar / 16.0, 0.7 * level, root / 2.0)));
                hat_hits.extend((0..8).map(|e| (bs + e as f32 * bar / 8.0, 0.15 * level, 6000.0)));
                // a sustained chord across the bar
                let (a, z) = ((bs * SR) as usize, ((bs + bar) * SR) as usize);
                let z = z.min(x.len());
                for (k, o) in x[a..z].iter_mut().enumerate() {
                    let t = k as f32 / SR;
                    *o += 0.08 * level * [1.0, 1.26, 1.5].iter().map(|r| (std::f32::consts::TAU * root * 2.0 * r * t).sin()).sum::<f32>();
                }
            }
            t0 += bars as f32 * bar;
        }
        for layer in [&bass_hits, &hat_hits] {
            let times: Vec<f32> = layer.iter().map(|h| h.0).collect();
            let y = hits(&times, len, |i| layer[i].1, |i| layer[i].2);
            for (o, v) in x.iter_mut().zip(y) {
                *o += v;
            }
        }
        x
    }

    #[test]
    fn hears_a_whole_song() {
        let bpm = 112.0;
        let parts = [(0, 4, 0.5), (1, 8, 0.6), (2, 8, 1.0), (1, 8, 0.6), (2, 8, 1.0), (3, 4, 0.5)];
        let bass = [0, 6, 8, 10];
        let x = band(bpm, &parts, &bass);
        let h = analyse_mono(&x, None).unwrap();
        assert!((h.tempo - bpm).abs() < 1.0, "tempo {}", h.tempo);
        assert_eq!(h.beats_per_bar, 4);
        assert!((h.first_downbeat() - 0.5).abs() < 0.05, "first downbeat {}", h.first_downbeat());
        let bars: Vec<u32> = h.sections.iter().map(|s| s.bars).collect();
        assert_eq!(bars, vec![4, 8, 8, 8, 8, 4], "sections {:?}", h.sections);
        let names: Vec<&str> = h.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["Intro", "Verse", "Chorus", "Verse", "Chorus", "Outro"]);
        assert!(h.sections[2].energy > h.sections[1].energy);
        // the bass line comes back as the follow mask in most bars
        let want: u32 = bass.iter().map(|s| 1u32 << s).sum();
        let right = h.follow.iter().filter(|&&m| m == want).count();
        assert!(right * 10 >= h.follow.len() * 8, "{right}/{} bars match the bass ({:?})", h.follow.len(), &h.follow[..6]);
    }

    #[test]
    fn a_steady_song_stays_in_one_piece() {
        let x = band(120.0, &[(1, 16, 0.6)], &[0, 8]);
        let h = analyse_mono(&x, None).unwrap();
        assert_eq!(h.sections.len(), 1, "{:?}", h.sections);
        assert_eq!(h.sections[0].bars, 16, "{}", summary(&h, 0.0));
    }

    #[test]
    fn sections_follow_the_heard_bars() {
        let style = &crate::groove::STYLES[0];
        let h = Heard {
            source: PathBuf::new(),
            duration: 10.0,
            tempo: 100.0,
            drift: 0.0,
            alt_tempo: None,
            beats_per_bar: 4,
            bar_times: (0..=6).map(|i| i as f32).collect(),
            follow: vec![1, 2, 3, 4, 5, 6],
            nudge: Vec::new(),
            level: Vec::new(),
            rests: Vec::new(),
            phrase_end: vec![false, true, false, false, false, false],
            sections: vec![
                HeardSection { name: "Verse".into(), bars: 4, energy: 0.2, density: 0.5, pulse: 0 },
                HeardSection { name: "Chorus".into(), bars: 2, energy: 1.0, density: 0.5, pulse: 0 },
            ],
            peaks: Vec::new(),
            live: false,
        };
        let mut secs = to_sections(&h, style);
        assert_eq!(secs[0].follow, vec![1, 2, 3, 4]);
        assert_eq!(secs[0].phrase_ends, vec![1]);
        assert_eq!(secs[1].follow, vec![5, 6]);
        assert!(secs[1].perf.loudness > secs[0].perf.loudness);
        // drag the boundary one bar earlier
        secs[0].bars = 3;
        secs[1].bars = 3;
        reslice(&h, &mut secs);
        assert_eq!(secs[0].follow, vec![1, 2, 3]);
        assert_eq!(secs[1].follow, vec![4, 5, 6]);
    }

    /// A phone recording: hiss and handling noise before the band starts.
    #[test]
    fn noise_before_the_song_does_not_move_the_bar_lines() {
        let bpm = 122.0;
        let song = band(bpm, &[(1, 16, 0.6)], &[0, 6, 8]);
        let lead = (2.13 * SR) as usize;
        let mut seed = 9u32;
        let mut x: Vec<f32> = (0..lead)
            .map(|i| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let hiss = (seed >> 16) as f32 / 65536.0 - 0.5;
                // a few soft bumps, off the beat
                hiss * if i % 7000 < 900 { 0.014 } else { 0.002 }
            })
            .collect();
        x.extend_from_slice(&song);
        let h = analyse_mono(&x, None).unwrap();
        let bar = 240.0 / bpm;
        let first = 2.13 + 0.5;
        assert!((h.first_downbeat() - first).abs() < 0.05, "first bar at {:.2}, the band starts at {first:.2}", h.first_downbeat());
        for (i, t) in h.bar_times.iter().enumerate().take(16) {
            assert!((t - first - i as f32 * bar).abs() < 0.03, "bar {i} is {:.0} ms off", (t - first - i as f32 * bar) * 1000.0);
        }
    }

    /// Not played to a click: the bar lines follow the player.
    #[test]
    fn bar_lines_follow_a_player_who_speeds_up() {
        let (mut times, mut t) = (Vec::new(), 0.6f32);
        for i in 0..128 {
            times.push(t);
            t += 60.0 / (104.0 + 10.0 * i as f32 / 128.0);
        }
        let x = hits(&times, t + 1.0, |i| if i % 4 == 0 { 0.8 } else { 0.35 }, |i| if i % 4 == 0 { 60.0 } else { 900.0 });
        let h = analyse_mono(&x, None).unwrap();
        assert!(!h.steady());
        for k in 0..30 {
            let got = h.bar_times.iter().map(|b| (b - times[4 * k]).abs()).fold(9.0, f32::min);
            assert!(got < 0.035, "bar {k} is {:.0} ms off", got * 1000.0);
        }
    }

    /// The whole point: another song gives another drum part, and the kick
    /// lands with that song.
    #[test]
    fn the_drums_come_from_the_song() {
        use crate::groove::{render_song_at, Piece, PPQ, STYLES};
        let st = STYLES.iter().find(|s| s.drummer == "Iris").unwrap();
        let bar = 240.0 / 118.0;
        for bass in [vec![0usize, 6, 8], vec![0, 3, 10], vec![0, 7, 10, 14]] {
            let h = analyse_mono(&band(118.0, &[(1, 16, 0.6)], &bass), None).unwrap();
            let mut secs = to_sections(&h, st);
            secs.iter_mut().for_each(|s| s.perf.fills = 0.0);
            // in seconds, so it doesn't matter which beat it counts as one
            let kicks: Vec<f32> = render_song_at(st, &secs, h.tempo)
                .iter()
                .filter(|e| e.piece == Piece::Kick)
                .map(|e| h.first_downbeat() + e.tick as f32 / PPQ as f32 * 60.0 / h.tempo)
                .collect();
            let notes: Vec<f32> = (0..16).flat_map(|b| bass.iter().map(move |&s| 0.5 + (b as f32 + s as f32 / 16.0) * bar)).collect();
            let near = |t: f32, v: &[f32]| v.iter().any(|x| (x - t).abs() < 0.05);
            let with = kicks.iter().filter(|&&k| near(k, &notes)).count() as f32 / kicks.len() as f32;
            let caught = notes.iter().filter(|&&n| near(n, &kicks)).count() as f32 / notes.len() as f32;
            assert!(with > 0.85 && caught > 0.7, "bass {bass:?}: {with:.2} of the kicks are with the bass, {caught:.2} of its notes get one");
        }
    }

    /// Where the band stops, the drummer stops; where it digs in, so does he.
    #[test]
    fn the_drums_stop_and_swell_with_the_band() {
        use crate::groove::{render_song_at, STYLES};
        let bar = 240.0 / 120.0;
        let mut x = band(120.0, &[(1, 16, 0.6)], &[0, 6, 8]);
        // bar 7 (from 0) is silent, bars 10-13 are louder
        let at = |b: f32| ((0.5 + b * bar) * SR) as usize;
        x[at(7.0)..at(8.0)].iter_mut().for_each(|v| *v = 0.0);
        x[at(10.0)..at(14.0)].iter_mut().for_each(|v| *v *= 1.5);
        let h = analyse_mono(&x, None).unwrap();
        let st = &STYLES[0];
        let mut secs = to_sections(&h, st);
        secs.iter_mut().for_each(|s| s.perf.fills = 0.0);
        let evs = render_song_at(st, &secs, h.tempo);
        // hits well inside each bar of the band, in seconds
        let in_bar = |b: u32| {
            let (t0, t1) = (0.5 + b as f32 * bar + 0.08, 0.5 + (b + 1) as f32 * bar - 0.08);
            evs.iter()
                .filter(|e| (t0..t1).contains(&(h.first_downbeat() + e.tick as f32 / crate::groove::PPQ as f32 * 60.0 / h.tempo)))
                .collect::<Vec<_>>()
        };
        assert!(in_bar(6).len() > 6, "{} hits while the band plays", in_bar(6).len());
        assert!(in_bar(7).len() <= 1, "{} hits while the band is silent (rests {:?})", in_bar(7).len(), h.rests);
        // how hard the same beats are hit, whether the loud bars became a
        // section of their own or swell inside one
        let force = |r: std::ops::Range<u32>| {
            let hits: Vec<f32> = r.flat_map(in_bar).map(|e| e.vel as f32).collect();
            hits.iter().sum::<f32>() / hits.len() as f32
        };
        assert!(force(11..13) > force(1..5) * 1.06, "louder bars {:.0}, others {:.0}", force(11..13), force(1..5));
    }
}
