//! Frame features of a song: spectral-flux onset strength (full range and the
//! bass band), loudness, a coarse timbre (log-mel bands) and chroma.
//!
//! Onset strength is half-wave-rectified spectral flux on log-compressed
//! magnitudes, as surveyed in Bello et al., "A Tutorial on Onset Detection in
//! Music Signals", IEEE TSAP 13(5), 2005. Peaks are picked against a moving
//! median plus a threshold (same paper, section III-C).

// DSP over frames and bins reads most clearly as index loops
#![allow(clippy::needless_range_loop)]

use realfft::RealFftPlanner;

/// Analysis sample rate: plenty for rhythm and harmony, half the work of 44.1k.
pub const SR: f32 = 22_050.0;
pub const WIN: usize = 2048;
pub const HOP: usize = 512;
/// Frames per second.
pub const FPS: f32 = SR / HOP as f32;
pub const NMEL: usize = 20;
pub const NBASS: usize = 20;
const BASS_LO: usize = 4;
/// Upper edge of the bass band used for the kick-following onsets.
const BASS_HZ: f32 = 150.0;
const MID_HZ: f32 = 2000.0;

pub struct Frames {
    /// Onset strength, full range and bass band (one value per frame).
    pub flux: Vec<f32>,
    pub flux_low: Vec<f32>,
    /// The same between the bass band and MID_HZ, and above it.
    pub flux_mid: Vec<f32>,
    pub flux_high: Vec<f32>,
    /// RMS of each frame's samples.
    pub rms: Vec<f32>,
    /// Log energy in NMEL mel-spaced bands, 30 Hz to 8 kHz.
    pub mel: Vec<[f32; NMEL]>,
    /// Energy per pitch class (C = 0), not normalised.
    pub chroma: Vec<[f32; 12]>,
    /// Magnitudes of the bins from BASS_LO up (about 40 to 250 Hz): which
    /// bass note is held.
    pub bass: Vec<[f32; NBASS]>,
}

impl Frames {
    pub fn len(&self) -> usize {
        self.flux.len()
    }
}

/// Interleaved stereo at `sr` → mono at `SR`. A box filter as wide as the
/// step keeps the worst aliasing out before linear interpolation.
pub fn to_mono(stereo: &[f32], sr: f32) -> Vec<f32> {
    let frames = stereo.len() / 2;
    let mono: Vec<f32> = (0..frames).map(|i| 0.5 * (stereo[2 * i] + stereo[2 * i + 1])).collect();
    resample(&mono, sr)
}

pub fn resample(mono: &[f32], sr: f32) -> Vec<f32> {
    if (sr - SR).abs() < 1.0 {
        return mono.to_vec();
    }
    let step = sr / SR;
    let width = step.floor().max(1.0) as usize;
    let smooth: Vec<f32> = if width > 1 {
        let mut acc = 0.0;
        let mut out = Vec::with_capacity(mono.len());
        for i in 0..mono.len() {
            acc += mono[i];
            if i >= width {
                acc -= mono[i - width];
            }
            out.push(acc / width.min(i + 1) as f32);
        }
        out
    } else {
        mono.to_vec()
    };
    let n = (mono.len() as f32 / step) as usize;
    (0..n)
        .map(|j| {
            let x = j as f32 * step;
            let i = x as usize;
            let f = x - i as f32;
            let a = smooth[i.min(smooth.len() - 1)];
            let b = smooth[(i + 1).min(smooth.len() - 1)];
            a + (b - a) * f
        })
        .collect()
}

fn hz_to_mel(f: f32) -> f32 {
    2595.0 * (1.0 + f / 700.0).log10()
}

fn mel_to_hz(m: f32) -> f32 {
    700.0 * (10f32.powf(m / 2595.0) - 1.0)
}

/// Compute every frame feature of a mono signal at `SR`.
pub fn frames(x: &[f32]) -> Frames {
    let nbins = WIN / 2 + 1;
    let bin_hz = SR / WIN as f32;
    let n = if x.len() >= WIN { (x.len() - WIN) / HOP + 1 } else { 1 };
    let window: Vec<f32> = (0..WIN).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WIN as f32).cos()).collect();
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(WIN);
    let mut input = fft.make_input_vec();
    let mut spec = fft.make_output_vec();

    // triangular mel filters as (bin, weight) lists
    let (lo, hi) = (hz_to_mel(30.0), hz_to_mel(8000.0));
    let edges: Vec<f32> = (0..NMEL + 2).map(|i| mel_to_hz(lo + (hi - lo) * i as f32 / (NMEL + 1) as f32)).collect();
    let filters: Vec<Vec<(usize, f32)>> = (0..NMEL)
        .map(|m| {
            let (a, c, b) = (edges[m], edges[m + 1], edges[m + 2]);
            (0..nbins)
                .filter_map(|k| {
                    let f = k as f32 * bin_hz;
                    let w = if f > a && f <= c { (f - a) / (c - a) } else if f > c && f < b { (b - f) / (b - c) } else { 0.0 };
                    (w > 0.0).then_some((k, w))
                })
                .collect()
        })
        .collect();
    // pitch class of each bin from 55 Hz to 5 kHz
    let pc: Vec<Option<usize>> = (0..nbins)
        .map(|k| {
            let f = k as f32 * bin_hz;
            (55.0..5000.0).contains(&f).then(|| ((12.0 * (f / 440.0).log2() + 69.0).round() as i32).rem_euclid(12) as usize)
        })
        .collect();
    let low_top = ((BASS_HZ / bin_hz).ceil() as usize).max(2);
    let mid_top = (MID_HZ / bin_hz) as usize;

    let mut out = Frames { flux: Vec::with_capacity(n), flux_low: Vec::with_capacity(n), flux_mid: Vec::with_capacity(n), flux_high: Vec::with_capacity(n), rms: Vec::with_capacity(n), mel: Vec::with_capacity(n), chroma: Vec::with_capacity(n), bass: Vec::with_capacity(n) };
    let mut prev = vec![0.0f32; nbins];
    let mut cur = vec![0.0f32; nbins];
    for t in 0..n {
        let start = t * HOP;
        let mut e = 0.0;
        for i in 0..WIN {
            let v = x.get(start + i).copied().unwrap_or(0.0);
            e += v * v;
            input[i] = v * window[i];
        }
        out.rms.push((e / WIN as f32).sqrt());
        let _ = fft.process(&mut input, &mut spec);
        for (k, c) in spec.iter().enumerate() {
            cur[k] = c.norm();
        }
        // log compression (Klapuri-style) before the difference
        let (mut fl, mut fll, mut flm) = (0.0, 0.0, 0.0);
        for k in 1..nbins {
            let l = (1.0 + 100.0 * cur[k]).ln();
            let d = l - prev[k];
            if d > 0.0 {
                fl += d;
                if k <= low_top {
                    fll += d;
                } else if k <= mid_top {
                    flm += d;
                }
            }
            prev[k] = l;
        }
        if t == 0 {
            fl = 0.0;
            fll = 0.0;
            flm = 0.0;
        }
        out.flux.push(fl);
        out.flux_low.push(fll);
        out.flux_mid.push(flm);
        out.flux_high.push(fl - fll - flm);
        let mut mel = [0.0; NMEL];
        for (m, f) in filters.iter().enumerate() {
            let s: f32 = f.iter().map(|&(k, w)| w * cur[k] * cur[k]).sum();
            mel[m] = (1e-6 + s).ln();
        }
        out.mel.push(mel);
        let mut ch = [0.0; 12];
        for (k, p) in pc.iter().enumerate() {
            if let Some(p) = p {
                ch[*p] += cur[k];
            }
        }
        out.chroma.push(ch);
        out.bass.push(std::array::from_fn(|i| cur[BASS_LO + i]));
    }
    out
}

/// Onset strength ready for tempo work: high-passed (minus a ~1 s moving
/// mean), half-wave rectified and scaled to unit standard deviation.
pub fn envelope(flux: &[f32]) -> Vec<f32> {
    let w = FPS as usize;
    let mut out = Vec::with_capacity(flux.len());
    let mut acc = 0.0;
    for i in 0..flux.len() {
        acc += flux[i];
        if i >= w {
            acc -= flux[i - w];
        }
        let mean = acc / w.min(i + 1) as f32;
        out.push((flux[i] - mean).max(0.0));
    }
    let m = out.iter().sum::<f32>() / out.len().max(1) as f32;
    let sd = (out.iter().map(|v| (v - m) * (v - m)).sum::<f32>() / out.len().max(1) as f32).sqrt();
    if sd > 0.0 {
        for v in &mut out {
            *v /= sd;
        }
    }
    out
}

/// Onset strength for finding a song's click: bass, middle and treble count
/// the same, so a quiet bass line is heard under loud guitars, and no single
/// loud hit decides.
pub fn pulse(fr: &Frames) -> Vec<f32> {
    let bands = [&fr.flux, &fr.flux_low, &fr.flux_mid, &fr.flux_high].map(|f| envelope(f));
    (0..fr.len()).map(|t| bands.iter().map(|b| b[t].min(4.0)).sum()).collect()
}

/// Peak-picked onsets: (frame, strength). A frame is an onset if it is the
/// largest within ±3 frames (~70 ms) and beats `delta + lambda * median` of
/// the surrounding ~0.5 s.
pub fn pick(env: &[f32], delta: f32, lambda: f32) -> Vec<(usize, f32)> {
    let half = (FPS * 0.25) as usize;
    let mut out = Vec::new();
    let mut buf = Vec::with_capacity(2 * half + 1);
    for t in 0..env.len() {
        let v = env[t];
        if v <= 0.0 {
            continue;
        }
        let (a, b) = (t.saturating_sub(3), (t + 4).min(env.len()));
        if env[a..b].iter().any(|&u| u > v) || (a..t).any(|i| env[i] == v) {
            continue;
        }
        buf.clear();
        buf.extend_from_slice(&env[t.saturating_sub(half)..(t + half + 1).min(env.len())]);
        buf.sort_by(f32::total_cmp);
        let med = buf[buf.len() / 2];
        if v > delta + lambda * med {
            out.push((t, v));
        }
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A short decaying noise-and-thump hit at each time (seconds), at `SR`.
    pub fn hits(times: &[f32], len_s: f32, gain: impl Fn(usize) -> f32, freq: impl Fn(usize) -> f32) -> Vec<f32> {
        let mut x = vec![0.0f32; (len_s * SR) as usize];
        let mut seed = 0x1234_5678u32;
        for (i, &t) in times.iter().enumerate() {
            let s0 = (t * SR) as usize;
            let (g, f) = (gain(i), freq(i));
            for j in 0..(0.12 * SR) as usize {
                let Some(o) = x.get_mut(s0 + j) else { break };
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let noise = (seed as f32 / u32::MAX as f32 - 0.5) * 0.3;
                let env = (-(j as f32) / (0.03 * SR)).exp();
                *o += g * env * ((std::f32::consts::TAU * f * j as f32 / SR).sin() + noise);
            }
        }
        x
    }

    #[test]
    fn finds_hits_within_a_frame() {
        let times: Vec<f32> = (0..20).map(|i| 0.5 + i as f32 * 0.37).collect();
        let x = hits(&times, 8.5, |_| 0.6, |_| 80.0);
        let f = frames(&x);
        let found = pick(&envelope(&f.flux), 0.3, 1.0);
        assert_eq!(found.len(), times.len(), "found {:?}", found.iter().map(|o| o.0).collect::<Vec<_>>());
        for (t, (fr, _)) in times.iter().zip(&found) {
            let ft = *fr as f32 / FPS - super::super::LATENCY;
            assert!((ft - t).abs() < 1.5 / FPS + 0.03, "hit at {t}, onset at {ft}");
        }
    }

    #[test]
    fn bass_band_hears_low_notes_only() {
        // low thumps on even hits, high ticks on odd ones
        let times: Vec<f32> = (0..16).map(|i| 0.5 + i as f32 * 0.4).collect();
        let x = hits(&times, 7.5, |_| 0.6, |i| if i % 2 == 0 { 60.0 } else { 3000.0 });
        // the noise in the test hit is broadband; take the clean low tone
        let f = frames(&x);
        let low = envelope(&f.flux_low);
        let at = |t: f32| {
            let c = (t * FPS) as usize;
            low[c.saturating_sub(2)..(c + 3).min(low.len())].iter().cloned().fold(0.0, f32::max)
        };
        let even: f32 = times.iter().step_by(2).map(|&t| at(t)).sum::<f32>() / 8.0;
        let odd: f32 = times.iter().skip(1).step_by(2).map(|&t| at(t)).sum::<f32>() / 8.0;
        // the test hits carry broadband noise, so the high ones leak a little
        assert!(even > 1.5 * odd, "low hits {even} vs high hits {odd}");
    }

    #[test]
    fn resample_keeps_length_and_tone() {
        let sr = 44_100.0;
        let x: Vec<f32> = (0..44_100).map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / sr).sin()).collect();
        let y = resample(&x, sr);
        assert!((y.len() as f32 - SR).abs() < 2.0);
        let rms = (y.iter().map(|v| v * v).sum::<f32>() / y.len() as f32).sqrt();
        assert!((rms - 0.707).abs() < 0.05, "rms {rms}");
    }
}
