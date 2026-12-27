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
    /// Bass onsets per heard bar: bit s = step s of the bar.
    pub follow: Vec<u32>,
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
}

impl Heard {
    pub fn first_downbeat(&self) -> f32 {
        self.bar_times.first().copied().unwrap_or(0.0)
    }

    pub fn meter(&self) -> Meter {
        if self.beats_per_bar == 3 { Meter::Three } else { Meter::Four }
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
    let b = beat::beats(&env, tempo.map(|t| 60.0 * FPS / t.clamp(30.0, 300.0)));
    if b.frames.len() < 8 {
        return Err("Couldn't hear a steady beat in that file".into());
    }
    let (m, ph) = beat::meter_and_downbeat(&fr, &low, &b.frames);
    // bar lines on every m-th beat from the first downbeat; a last bar with
    // at least half its beats played is kept
    let mut edges: Vec<f32> = b.frames.iter().skip(ph).step_by(m).copied().collect();
    let period = 60.0 * FPS / b.tempo;
    let left = b.frames.len() - ph - (edges.len() - 1) * m;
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
    let loud: Vec<f32> = segs.iter().map(|s| seg_mean(&|i| bar_db[i], s)).collect();
    let busy: Vec<f32> = segs.iter().map(|s| seg_mean(&|i| bar_hits[i] as f32, s)).collect();
    let names = structure::names(&segs, &loud);
    // a song that hardly changes level keeps everything mid-way
    let loud_range = loud.iter().cloned().fold(f32::MIN, f32::max) - loud.iter().cloned().fold(f32::MAX, f32::min);
    let energy = if loud_range < 3.0 { vec![0.5; loud.len()] } else { spread(&loud) };
    let density = spread(&busy);

    // bass onsets → the step grid of each bar
    let steps = if m == 3 { Meter::Three.steps() } else { Meter::Four.steps() };
    let lows = onset::pick(&low, 0.5, 1.0);
    let mut strengths: Vec<f32> = lows.iter().map(|o| o.1).collect();
    strengths.sort_by(f32::total_cmp);
    let floor = strengths.get(strengths.len() * 9 / 10).copied().unwrap_or(0.0) * 0.4;
    let mut follow = vec![0u32; nbars];
    for &(t, v) in &lows {
        if v < floor {
            continue;
        }
        let t = t as f32;
        // a hit a hair before the bar line is the next bar's downbeat
        let Some(k) = bar_of(t + 0.5 * (edges[1] - edges[0]) / steps as f32) else { continue };
        let pos = (t - edges[k]) / (edges[k + 1] - edges[k]) * steps as f32;
        let s = (pos.round().max(0.0) as usize).min(steps - 1);
        follow[k] |= 1 << s;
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
        phrase_end,
        sections: segs
            .iter()
            .zip(&names)
            .enumerate()
            .map(|(i, (s, n))| HeardSection { name: n.to_string(), bars: s.bars as u32, energy: energy[i], density: density[i] })
            .collect(),
        peaks,
        live: false,
    })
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
            Section {
                name: hs.name.clone(),
                bars: hs.bars.max(1),
                perf,
                seed: 1000 + 37 * i as u64,
                meter: h.meter(),
                edits: Vec::new(),
                follow: Vec::new(),
                phrase_ends: Vec::new(),
            }
        })
        .collect();
    reslice(h, &mut out);
    out
}

/// Hand each section the heard bass onsets and phrase ends of the song bars
/// it covers. Run after the sections' lengths change (dragged boundaries).
pub fn reslice(h: &Heard, sections: &mut [Section]) {
    let mut at = 0usize;
    for s in sections.iter_mut() {
        let n = s.bars as usize;
        let range = at.min(h.follow.len())..(at + n).min(h.follow.len());
        s.follow = h.follow[range.clone()].to_vec();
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
            phrase_end: vec![false, true, false, false, false, false],
            sections: vec![
                HeardSection { name: "Verse".into(), bars: 4, energy: 0.2, density: 0.5 },
                HeardSection { name: "Chorus".into(), bars: 2, energy: 1.0, density: 0.5 },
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
}
