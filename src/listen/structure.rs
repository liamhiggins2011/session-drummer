//! Song form from bar-synchronous features.
//!
//! Each bar gets a vector of timbre (log-mel), harmony (chroma) and loudness.
//! Bar-by-bar self-similarity gives a novelty curve with Foote's checkerboard
//! kernel (Foote, "Automatic Audio Segmentation Using a Measure of Audio
//! Novelty", ICME 2000). Boundaries are chosen by a dynamic programme that
//! prefers 4- and 8-bar sections, and segments are grouped by similarity into
//! repeated parts (as in Serrà et al., IEEE TMM 16(5), 2014) and named.

// DSP over frames and bins reads most clearly as index loops
#![allow(clippy::needless_range_loop)]

use super::onset::{Frames, NMEL};

#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub start: usize, // bar index
    pub bars: usize,
    pub group: usize,
}

/// One feature vector per bar; `edges` are the nbars + 1 bar lines in frames.
pub fn bar_features(fr: &Frames, edges: &[f32]) -> Vec<Vec<f32>> {
    let nb = edges.len().saturating_sub(1);
    let mut raw: Vec<Vec<f32>> = (0..nb)
        .map(|i| {
            let (a, b) = (edges[i].round() as usize, (edges[i + 1].round() as usize).min(fr.len()));
            let n = b.saturating_sub(a).max(1) as f32;
            let mut v = vec![0.0f32; NMEL + 13];
            for t in a..b {
                for k in 0..NMEL {
                    v[k] += fr.mel[t][k] / n;
                }
                for k in 0..12 {
                    v[NMEL + k] += fr.chroma[t][k];
                }
                v[NMEL + 12] += fr.rms[t] * fr.rms[t] / n;
            }
            let cn = v[NMEL..NMEL + 12].iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
            for k in 0..12 {
                v[NMEL + k] /= cn;
            }
            v[NMEL + 12] = 10.0 * (v[NMEL + 12] + 1e-10).log10();
            v
        })
        .collect();
    // z-score each dimension, then weight the three groups equally
    let dims = NMEL + 13;
    for d in 0..dims {
        let m = raw.iter().map(|v| v[d]).sum::<f32>() / nb.max(1) as f32;
        let sd = (raw.iter().map(|v| (v[d] - m).powi(2)).sum::<f32>() / nb.max(1) as f32).sqrt().max(1e-6);
        let w = if d < NMEL { (1.0 / NMEL as f32).sqrt() } else if d < NMEL + 12 { (1.0 / 12.0f32).sqrt() } else { 0.7 };
        for v in raw.iter_mut() {
            v[d] = (v[d] - m) / sd * w;
        }
    }
    raw
}

fn dist2(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

/// Bar-by-bar similarity in 0..1 (Gaussian of distance, median scale).
pub fn similarity(feats: &[Vec<f32>]) -> Vec<Vec<f32>> {
    let n = feats.len();
    let mut d: Vec<f32> = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            d.push(dist2(&feats[i], &feats[j]));
        }
    }
    d.sort_by(f32::total_cmp);
    let scale = d.get(d.len() / 2).copied().unwrap_or(1.0).max(1e-6);
    (0..n).map(|i| (0..n).map(|j| (-dist2(&feats[i], &feats[j]) / scale).exp()).collect()).collect()
}

/// Foote novelty at each bar line (index i = the line before bar i), from a
/// tapered checkerboard kernel `k` bars wide on each side.
pub fn novelty(s: &[Vec<f32>], k: usize) -> Vec<f32> {
    let n = s.len();
    let mut out = vec![0.0f32; n + 1];
    let sig = k as f32 / 2.0;
    for (i, o) in out.iter_mut().enumerate().take(n).skip(1) {
        let (mut acc, mut wsum) = (0.0, 0.0);
        for a in -(k as i32)..k as i32 {
            for b in -(k as i32)..k as i32 {
                let (x, y) = (i as i32 + a, i as i32 + b);
                if x < 0 || y < 0 || x >= n as i32 || y >= n as i32 {
                    continue;
                }
                let same = (a < 0) == (b < 0);
                let (fa, fb) = (a as f32 + 0.5, b as f32 + 0.5);
                let w = (-(fa * fa + fb * fb) / (2.0 * sig * sig)).exp();
                let sign = if same { 1.0 } else { -1.0 };
                acc += sign * w * s[x as usize][y as usize];
                wsum += w;
            }
        }
        // positive when the two sides are alike inside and unlike across
        *o = if wsum > 0.0 { acc / wsum } else { 0.0 };
    }
    out
}

fn len_cost(len: usize) -> f32 {
    // sections are rarely longer than 16 bars: past that, a weak boundary
    // is better than none
    let long = if len > 16 { 0.15 * (len - 16) as f32 / 4.0 } else { 0.0 };
    long + match len {
        0 | 1 => 10.0,
        l if l % 4 == 0 => 0.0,
        l if l % 2 == 0 => 0.12,
        _ => 0.3,
    }
}

/// Section boundaries: a dynamic programme over bar lines that pays
/// `novelty - lambda` per boundary and a cost for odd section lengths.
/// Novelty is absolute (similarities are 0..1), so a steady song has none.
pub fn boundaries(nov: &[f32], nbars: usize, lambda: f32) -> Vec<usize> {
    if nbars < 4 {
        return Vec::new();
    }
    // only peaks of the curve can be boundaries, not their shoulders
    let peak = |i: usize| nov[i] >= nov[i - 1] && nov[i] >= nov.get(i + 1).copied().unwrap_or(0.0);
    let gain = |i: usize| if peak(i) { nov[i] - lambda } else { f32::NEG_INFINITY };
    let mut best = vec![f32::NEG_INFINITY; nbars + 1];
    let mut from = vec![0usize; nbars + 1];
    best[0] = 0.0;
    for j in 1..=nbars {
        for i in 0..j {
            if best[i] == f32::NEG_INFINITY {
                continue;
            }
            let g = if i == 0 { 0.0 } else { gain(i) };
            let v = best[i] + g - len_cost(j - i);
            if v > best[j] {
                best[j] = v;
                from[j] = i;
            }
        }
    }
    let mut cuts = Vec::new();
    let mut j = nbars;
    while j > 0 {
        let i = from[j];
        if i > 0 {
            cuts.push(i);
        }
        j = i;
    }
    cuts.reverse();
    cuts
}

/// Group segments that sound alike (mean similarity between their bars,
/// relative to how alike each is inside itself).
pub fn group(s: &[Vec<f32>], cuts: &[usize], nbars: usize) -> Vec<Segment> {
    let mut edges = vec![0];
    edges.extend_from_slice(cuts);
    edges.push(nbars);
    let segs: Vec<(usize, usize)> = edges.windows(2).map(|w| (w[0], w[1])).collect();
    let block = |(a0, a1): (usize, usize), (b0, b1): (usize, usize)| -> f32 {
        let mut t = 0.0;
        for i in a0..a1 {
            for j in b0..b1 {
                t += s[i][j];
            }
        }
        t / ((a1 - a0) * (b1 - b0)).max(1) as f32
    };
    let mut groups: Vec<usize> = Vec::new(); // representative segment index per group
    let mut out = Vec::new();
    for (k, &sg) in segs.iter().enumerate() {
        let selfsim = block(sg, sg);
        let mut g = None;
        let mut best = 0.0;
        for (gi, &rep) in groups.iter().enumerate() {
            let r = segs[rep];
            let norm = block(sg, r) / (selfsim * block(r, r)).sqrt().max(1e-9);
            if norm > 0.7 && norm > best {
                best = norm;
                g = Some(gi);
            }
        }
        let g = g.unwrap_or_else(|| {
            groups.push(k);
            groups.len() - 1
        });
        out.push(Segment { start: sg.0, bars: sg.1 - sg.0, group: g });
    }
    out
}

/// Join neighbouring segments of the same group (one part played twice is
/// one section); returns the joined segments and the bar lines that joined.
pub fn merge_repeats(segs: Vec<Segment>) -> (Vec<Segment>, Vec<usize>) {
    let mut out: Vec<Segment> = Vec::new();
    let mut joins = Vec::new();
    for s in segs {
        match out.last_mut() {
            Some(p) if p.group == s.group && p.bars + s.bars <= 16 => {
                joins.push(s.start);
                p.bars += s.bars;
            }
            _ => out.push(s),
        }
    }
    (out, joins)
}

/// Names for the segments: the loudest repeated part is the chorus, the
/// other repeated part the verse; one-offs are intro, outro or bridge.
pub fn names(segs: &[Segment], loud: &[f32]) -> Vec<&'static str> {
    let ng = segs.iter().map(|s| s.group).max().map(|g| g + 1).unwrap_or(0);
    let count = |g: usize| segs.iter().filter(|s| s.group == g).count();
    let gl = |g: usize| {
        let v: Vec<f32> = segs.iter().zip(loud).filter(|(s, _)| s.group == g).map(|(_, l)| *l).collect();
        v.iter().sum::<f32>() / v.len().max(1) as f32
    };
    let mut repeated: Vec<usize> = (0..ng).filter(|&g| count(g) > 1).collect();
    repeated.sort_by(|&a, &b| gl(b).total_cmp(&gl(a)));
    let label = |g: usize| -> Option<&'static str> {
        match repeated.iter().position(|&r| r == g) {
            Some(0) if repeated.len() == 1 => Some("Verse"),
            Some(0) => Some("Chorus"),
            Some(1) => Some("Verse"),
            Some(2) => Some("Pre-Chorus"),
            Some(_) => Some("Bridge"),
            None => None,
        }
    };
    let last = segs.len().saturating_sub(1);
    segs.iter()
        .enumerate()
        .map(|(i, s)| match label(s.group) {
            Some(n) => n,
            // a long part isn't an intro or an outro
            None if i == 0 && s.bars > 8 => "Verse",
            None if i == 0 => "Intro",
            None if i == last && s.bars <= 8 => "Outro",
            None => "Bridge",
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bars of a made-up song: each part has its own vector, with a little
    /// bar-to-bar wobble.
    fn song(parts: &[(usize, usize)]) -> (Vec<Vec<f32>>, Vec<usize>) {
        let protos: Vec<Vec<f32>> = (0..4).map(|p| (0..8).map(|d| if d == p * 2 || d == p * 2 + 1 { 1.0 } else { 0.0 }).collect()).collect();
        let mut feats = Vec::new();
        let mut cuts = Vec::new();
        let mut seed = 7u32;
        for (k, &(p, bars)) in parts.iter().enumerate() {
            if k > 0 {
                cuts.push(feats.len());
            }
            for _ in 0..bars {
                feats.push(
                    protos[p]
                        .iter()
                        .map(|v| {
                            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                            v + (seed >> 16) as f32 / 65536.0 * 0.2
                        })
                        .collect(),
                );
            }
        }
        (feats, cuts)
    }

    #[test]
    fn finds_section_changes_and_repeats() {
        // intro, verse, chorus, verse, chorus, outro(= intro sound)
        let parts = [(0, 4), (1, 8), (2, 8), (1, 8), (2, 8), (3, 4)];
        let (feats, truth) = song(&parts);
        let s = similarity(&feats);
        let nov = super::super::song_novelty(&s);
        let cuts = boundaries(&nov, feats.len(), super::super::LAMBDA);
        assert_eq!(cuts, truth);
        let segs = group(&s, &cuts, feats.len());
        let groups: Vec<usize> = segs.iter().map(|s| s.group).collect();
        assert_eq!(groups, vec![0, 1, 2, 1, 2, 3]);
        let loud = [0.3, 0.5, 0.9, 0.5, 0.9, 0.4];
        assert_eq!(names(&segs, &loud), vec!["Intro", "Verse", "Chorus", "Verse", "Chorus", "Outro"]);
    }

}
