//! Tempo, beats, metre and downbeats.
//!
//! Tempo and beats follow Ellis, "Beat Tracking by Dynamic Programming",
//! JNMR 36(1), 2007: the tempo comes from the autocorrelation of the onset
//! envelope weighted by a log-Gaussian tempo prior, and the beats from a
//! dynamic programme that trades onset strength against keeping that tempo.
//! The metre and downbeat are picked by which beat of 3 or 4 carries the most
//! bass onsets and chord changes.

// DSP over frames and bins reads most clearly as index loops
#![allow(clippy::needless_range_loop)]

use super::onset::{Frames, FPS};

/// Centre of the tempo prior (bpm) and its width in octaves.
const PRIOR_BPM: f32 = 110.0;
const PRIOR_OCT: f32 = 1.0;
/// How strongly the beat tracker sticks to the tempo (Ellis's alpha).
const TIGHTNESS: f32 = 100.0;

pub struct Beats {
    /// Beat times in frames (may be fractional after refinement).
    pub frames: Vec<f32>,
    pub tempo: f32,
    /// Spread of the local tempo across the song, as a fraction of it.
    pub drift: f32,
    /// Double or half the tempo, when the song sounds nearly as much like that.
    pub alt_tempo: Option<f32>,
    /// Played to a click: the beats are evenly spaced all through.
    pub steady: bool,
}

fn autocorr(env: &[f32], lag: usize) -> f32 {
    if lag >= env.len() {
        return 0.0;
    }
    let n = env.len() - lag;
    (0..n).map(|t| env[t] * env[t + lag]).sum::<f32>() / n as f32
}

/// The beat period in frames, from the weighted autocorrelation.
pub fn period(env: &[f32]) -> f32 {
    period_and_alt(env).0
}

/// The beat period, and the octave alternative (double or half the period)
/// when it scores nearly as well: a song that could be heard either way.
pub fn period_and_alt(env: &[f32]) -> (f32, Option<f32>) {
    let lag_of = |bpm: f32| 60.0 * FPS / bpm;
    let (lo, hi) = (lag_of(240.0).floor() as usize, lag_of(40.0).ceil() as usize);
    let l0 = lag_of(PRIOR_BPM);
    // smooth first (as Ellis does), so a beat period that falls between two
    // whole frames still lines up with itself
    let k = [1.0, 4.0, 6.0, 4.0, 1.0];
    let sm: Vec<f32> = (0..env.len())
        .map(|t| (0..5).map(|j| k[j] * env.get((t + j).wrapping_sub(2)).copied().unwrap_or(0.0)).sum::<f32>() / 16.0)
        .collect();
    let r: Vec<f32> = (0..=(2 * hi + 2).max(9 * hi / 2)).map(|l| autocorr(&sm, l)).collect();
    let score = |l: usize| -> f32 {
        let w = (-0.5 * ((l as f32 / l0).log2() / PRIOR_OCT).powi(2)).exp();
        // the beat and its double both line up on a real tempo
        w * (r[l] + 0.5 * r[2 * l] + 0.25 * (r[2 * l - 1] + r[2 * l + 1]))
    };
    let best = (lo..=hi).max_by(|&a, &b| score(a).total_cmp(&score(b))).unwrap_or(l0 as usize);
    // the octave neighbours: the best lag near half and near double
    let near = |c: f32| -> Option<usize> {
        let (a, b) = (((c * 0.94) as usize).max(lo), ((c * 1.06).ceil() as usize).min(hi));
        (a <= b).then(|| (a..=b).max_by(|&x, &y| score(x).total_cmp(&score(y))).unwrap())
    };
    let alt = [near(best as f32 * 2.0), near(best as f32 / 2.0)]
        .into_iter()
        .flatten()
        .filter(|&l| score(l) >= 0.8 * score(best))
        .max_by(|&a, &b| score(a).total_cmp(&score(b)));
    if std::env::var("SD_LISTEN_DEBUG").is_ok() {
        eprintln!("tempo {:.1} (score {:.3}); half/double: {:?}", 60.0 * FPS / best as f32, score(best),
            [near(best as f32 * 2.0), near(best as f32 / 2.0)].map(|l| l.map(|l| (60.0 * FPS / l as f32, score(l)))));
    }
    // whole frames are far apart at quick tempos (144 or 152 bpm): the beat's
    // multiples, up to two bars on, tell the tempo in between
    let at = |l: f32| {
        let i = l as usize;
        r.get(i + 1).map_or(0.0, |b| r[i] + (b - r[i]) * (l - i as f32))
    };
    let fine = |p: f32| [1.0f32, 2.0, 3.0, 4.0, 8.0].iter().map(|k| at(k * p)).sum::<f32>();
    let near_best = (-60..=60).map(|i| best as f32 * (1.0 + i as f32 * 0.001)).max_by(|a, b| fine(*a).total_cmp(&fine(*b))).unwrap();
    // parabolic refinement of the peak
    let mut p = best as f32;
    if best > lo && best < hi {
        let (a, b, c) = (score(best - 1), score(best), score(best + 1));
        let d = a - 2.0 * b + c;
        if d < 0.0 {
            p = best as f32 + 0.5 * (a - c) / d;
        }
    }
    if fine(near_best) > fine(p) {
        p = near_best;
    }
    (p, alt.map(|l| l as f32))
}

/// Ellis's dynamic-programming beat tracker at a fixed period (frames).
pub fn track(env: &[f32], p: f32) -> Vec<usize> {
    let n = env.len();
    if n == 0 || p < 2.0 {
        return Vec::new();
    }
    let mut score = vec![0.0f32; n];
    let mut back = vec![usize::MAX; n];
    let (near, far) = ((p / 2.0).round() as usize, (2.0 * p).round() as usize);
    for t in 0..n {
        let mut best = f32::NEG_INFINITY;
        let mut arg = usize::MAX;
        if t >= near {
            for tau in t.saturating_sub(far)..=t - near {
                let gap = (t - tau) as f32 / p;
                let v = score[tau] - TIGHTNESS * gap.ln().powi(2);
                if v > best {
                    best = v;
                    arg = tau;
                }
            }
        }
        if arg != usize::MAX && best > 0.0 {
            score[t] = env[t] + best;
            back[t] = arg;
        } else {
            score[t] = env[t];
        }
    }
    // end on the best-scoring frame in the last period
    let tail = n.saturating_sub(p.ceil() as usize);
    let mut t = (tail..n).max_by(|&a, &b| score[a].total_cmp(&score[b])).unwrap_or(n - 1);
    let mut beats = vec![t];
    while back[t] != usize::MAX {
        t = back[t];
        beats.push(t);
    }
    beats.reverse();
    beats
}

/// The stretch of frames where the band plays: from the first to the last
/// second with sound within 30 dB of the song's own level for a quarter of it.
/// Hiss, bumps and count-off chatter around a phone recording fall outside.
pub fn music_range(rms: &[f32]) -> (usize, usize) {
    let w = FPS as usize;
    if rms.len() <= w {
        return (0, rms.len());
    }
    let mut sorted = rms.to_vec();
    sorted.sort_by(f32::total_cmp);
    let gate = sorted[(sorted.len() - 1) * 3 / 4] * 0.0316;
    let on = |i: usize| rms[i..i + w].iter().filter(|&&r| r > gate).count() * 4 >= w;
    let last = rms.len() - w;
    let (Some(a), Some(z)) = ((0..=last).find(|&i| on(i)), (0..=last).rev().find(|&i| on(i))) else {
        return (0, rms.len());
    };
    let first = (a..a + w).find(|&t| rms[t] > gate).unwrap_or(a);
    let end = (z..z + w).rev().find(|&t| rms[t] > gate).map_or(z + w, |t| t + 1);
    (first, end)
}

/// Beats without the tracker's frame-to-frame wobble. Played to a click they
/// lie on one straight line; otherwise each beat is read off a line through
/// its neighbours, which follows a player who speeds up or slows down.
fn smooth_beats(b: &[f32]) -> (Vec<f32>, bool) {
    let fit = |i0: f32, sigma: f32| -> f32 {
        let (mut sw, mut sx, mut sy, mut sxx, mut sxy) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for (i, &y) in b.iter().enumerate() {
            let x = i as f64 - i0 as f64;
            let w = (-0.5 * (x / sigma as f64).powi(2)).exp();
            if w < 1e-4 {
                continue;
            }
            let y = y as f64;
            sw += w;
            sx += w * x;
            sy += w * y;
            sxx += w * x * x;
            sxy += w * x * y;
        }
        let d = sw * sxx - sx * sx;
        if d.abs() < 1e-9 { b[i0 as usize] } else { ((sxx * sy - sx * sxy) / d) as f32 }
    };
    let line: Vec<f32> = (0..b.len()).map(|i| fit(i as f32, 1e6)).collect();
    let mut off: Vec<f32> = b.iter().zip(&line).map(|(a, l)| (a - l).abs()).collect();
    off.sort_by(f32::total_cmp);
    // 9 of 10 beats within a frame and a half (35 ms) of the line: a click
    if off.get(off.len() * 9 / 10).copied().unwrap_or(0.0) < 1.5 {
        return (line, true);
    }
    ((0..b.len()).map(|i| fit(i as f32, 3.0)).collect(), false)
}

/// Track the beats, keep the stretch where music is playing, and measure the
/// average tempo by least squares over all of them.
pub fn beats(env: &[f32], rms: &[f32], force_period: Option<f32>) -> Beats {
    // only the music counts: noise before it would pull the first bars askew
    let (from, to) = music_range(rms);
    let env: Vec<f32> = env.iter().enumerate().map(|(t, &v)| if t >= from && t < to { v } else { 0.0 }).collect();
    let env = &env[..];
    let (p, alt) = match force_period {
        Some(p) => (p, None),
        None => period_and_alt(env),
    };
    let raw = track(env, p);
    // music runs from the first to the last clear onset
    let loud: Vec<usize> = (0..env.len()).filter(|&t| env[t] > 1.5).collect();
    let (first, last) = (loud.first().copied().unwrap_or(0) as f32, loud.last().copied().unwrap_or(env.len()) as f32);
    let kept: Vec<f32> = raw.into_iter().map(|b| b as f32).filter(|&b| b >= first - 0.5 * p && b <= last + 0.5 * p).collect();
    let (mut tempo, mut drift) = (60.0 * FPS / p, 0.0);
    if kept.len() >= 4 {
        // slope of beat time against beat number
        let n = kept.len() as f32;
        let mx = (n - 1.0) / 2.0;
        let my = kept.iter().sum::<f32>() / n;
        let (mut sxy, mut sxx) = (0.0, 0.0);
        for (i, &y) in kept.iter().enumerate() {
            let dx = i as f32 - mx;
            sxy += dx * (y - my);
            sxx += dx * dx;
        }
        let slope = sxy / sxx;
        tempo = 60.0 * FPS / slope;
        // local tempo over 8-beat windows
        let mut local: Vec<f32> = kept.windows(9).map(|w| (w[8] - w[0]) / 8.0).collect();
        if local.len() >= 3 {
            local.sort_by(f32::total_cmp);
            let q = |f: f32| local[((local.len() - 1) as f32 * f) as usize];
            drift = (q(0.9) - q(0.1)) / q(0.5);
        }
    }
    // the alternative is an exact octave of the measured tempo
    let alt_tempo = alt.map(|a| if a > p { tempo / 2.0 } else { tempo * 2.0 });
    let (frames, steady) = if kept.len() >= 8 { smooth_beats(&kept) } else { (kept, true) };
    Beats { frames, tempo, drift, alt_tempo, steady }
}

/// Beats per bar (3 or 4) and the index of the first downbeat.
pub fn meter_and_downbeat(fr: &Frames, low_env: &[f32], beats: &[f32]) -> (usize, usize) {
    let nb = beats.len();
    if nb < 8 {
        return (4, 0);
    }
    let at = |b: f32| b.round() as usize;
    let low: Vec<f32> = beats
        .iter()
        .map(|&b| {
            let c = at(b);
            low_env[c.saturating_sub(2)..(c + 3).min(low_env.len())].iter().cloned().fold(0.0, f32::max)
        })
        .collect();
    // chord change into each beat: chroma over the beat vs the one before
    let chroma: Vec<[f32; 12]> = (0..nb)
        .map(|i| {
            let (a, b) = (at(beats[i]), if i + 1 < nb { at(beats[i + 1]) } else { at(beats[i]) + 4 });
            let mut c = [0.0f32; 12];
            for t in a..b.min(fr.chroma.len()) {
                for k in 0..12 {
                    c[k] += fr.chroma[t][k];
                }
            }
            let n = c.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
            c.map(|v| v / n)
        })
        .collect();
    let change: Vec<f32> = (0..nb).map(|i| if i == 0 { 0.0 } else { 1.0 - (0..12).map(|k| chroma[i][k] * chroma[i - 1][k]).sum::<f32>() }).collect();
    let z = |v: &[f32]| -> Vec<f32> {
        let m = v.iter().sum::<f32>() / v.len() as f32;
        let sd = (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32).sqrt().max(1e-9);
        v.iter().map(|x| (x - m) / sd).collect()
    };
    let (zl, zc) = (z(&low), z(&change));
    let s: Vec<f32> = (0..nb).map(|i| zl[i] + zc[i]).collect();
    let best = |m: usize| -> (f32, usize) {
        (0..m)
            .map(|ph| {
                let (mut on, mut non, mut off, mut noff) = (0.0, 0, 0.0, 0);
                for (i, v) in s.iter().enumerate() {
                    if i % m == ph {
                        on += v;
                        non += 1;
                    } else {
                        off += v;
                        noff += 1;
                    }
                }
                (on / non.max(1) as f32 - off / noff.max(1) as f32, ph)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    };
    let (s4, p4) = best(4);
    let (s3, p3) = best(3);
    // 4/4 is far more common: 3/4 has to win clearly
    if s3 > s4 * 1.25 + 0.1 { (3, p3) } else { (4, p4) }
}

#[cfg(test)]
mod tests {
    use super::super::onset::{self, tests::hits};
    use super::*;

    /// Room noise around a take (-34 dB, as on a real phone recording) is not music.
    #[test]
    fn noise_around_the_song_is_not_music() {
        let mut rms = vec![0.0025f32; 100];
        rms.extend(vec![0.12; 400]);
        rms.extend(vec![0.0025; 60]);
        // the phone is bumped before the band starts
        rms[30..36].fill(0.012);
        let (a, z) = music_range(&rms);
        assert!((98..=102).contains(&a) && (498..=522).contains(&z), "{a}..{z}");
        // a quiet verse still is
        rms.splice(100..200, vec![0.012; 100]);
        assert!((98..=102).contains(&music_range(&rms).0));
    }

    fn click(bpm: f32, beats_per_bar: usize, bars: usize, start: f32) -> Vec<f32> {
        let n = beats_per_bar * bars;
        let times: Vec<f32> = (0..n).map(|i| start + i as f32 * 60.0 / bpm).collect();
        let len = start + n as f32 * 60.0 / bpm + 1.0;
        // downbeats loud and low, other beats quieter and higher
        hits(&times, len, |i| if i % beats_per_bar == 0 { 0.8 } else { 0.35 }, |i| if i % beats_per_bar == 0 { 60.0 } else { 900.0 })
    }

    fn analyse(x: &[f32]) -> (Beats, usize, usize) {
        let fr = onset::frames(x);
        let env = onset::envelope(&fr.flux);
        let b = beats(&env, &fr.rms, None);
        let low = onset::envelope(&fr.flux_low);
        let (m, ph) = meter_and_downbeat(&fr, &low, &b.frames);
        (b, m, ph)
    }

    #[test]
    fn tempo_within_half_a_bpm() {
        for bpm in [72.0, 96.0, 120.0, 150.0] {
            let (b, _, _) = analyse(&click(bpm, 4, 24, 1.3));
            let t = b.tempo;
            // a click alone can't tell 72 from 144: allow the octave, not the error
            let err = [t, t * 2.0, t / 2.0].iter().map(|x| (x - bpm).abs()).fold(f32::MAX, f32::min);
            assert!(err < 0.5, "{bpm} bpm heard as {t}");
            assert!(b.drift < 0.02, "steady click shows drift {}", b.drift);
        }
    }

    #[test]
    fn beats_land_on_the_clicks() {
        let bpm = 100.0;
        let start = 0.9;
        let (b, _, _) = analyse(&click(bpm, 4, 16, start));
        assert!((b.tempo - bpm).abs() < 0.5, "tempo {}", b.tempo);
        for (i, f) in b.frames.iter().enumerate().skip(1).take(40) {
            let t = f / FPS - super::super::LATENCY;
            let k = ((t - start) * bpm / 60.0).round();
            let want = start + k * 60.0 / bpm;
            assert!((t - want).abs() < 0.03, "beat {i} at {t}, click at {want}");
        }
    }

    #[test]
    fn finds_the_downbeat_and_the_metre() {
        for (m, start) in [(4usize, 1.0f32), (3, 0.7)] {
            // start the song on a pickup beat so the phase isn't trivially 0
            let bpm = 110.0;
            let mut x = click(bpm, m, 16, start + 60.0 / bpm);
            let pick = hits(&[start], 0.5, |_| 0.35, |_| 900.0);
            for (o, v) in x.iter_mut().zip(pick) {
                *o += v;
            }
            let (b, meter, ph) = analyse(&x);
            assert_eq!(meter, m, "metre");
            let t = b.frames[ph] / FPS - super::super::LATENCY;
            let first_down = start + 60.0 / bpm;
            let bar = m as f32 * 60.0 / bpm;
            let off = ((t - first_down) / bar).round() * bar + first_down;
            assert!((t - off).abs() < 0.05, "{m}/4 downbeat at {t}, expected a bar line near {off}");
        }
    }
}
