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

/// Phase bins across one beat, for folding a song onto a click.
const FOLD: usize = 48;
/// Clicks a song may have been played to (bpm).
const CLICK_BPM: (f32, f32) = (60.0, 180.0);
/// Frames from half height to the peak of a sharp hit's onset strength.
const RISE: f64 = 0.75;
/// The furthest ahead of the peak a beat is placed (frames): past that it's
/// another note leading into the beat, not a slow attack.
const AHEAD: f64 = 1.5;

/// Onset strength against position in the beat, with every beat of `env`
/// (from frame `at`) laid on top of the others at period `p`.
fn fold(env: &[f32], at: usize, p: f64) -> [f32; FOLD] {
    let mut f = [0.0f32; FOLD];
    for (i, &v) in env.iter().enumerate() {
        let x = ((at + i) as f64 / p).fract() * FOLD as f64;
        let (k, w) = (x as usize % FOLD, x.fract() as f32);
        f[k] += v * (1.0 - w);
        f[(k + 1) % FOLD] += v * w;
    }
    f
}

/// Where the attack on the beat starts, given its strongest bin `top`, in
/// frames. Strummed chords and bass notes take a moment to speak, so their
/// onset strength peaks 10 to 30 ms after the player's beat, which is where
/// the drums belong. The rise to half height comes at the same moment for a
/// slow attack as for a sharp one, `RISE` frames before a sharp one's peak.
fn attack(f: &[f32; FOLD], top: usize, period: f64) -> f64 {
    let at = |i: i32| f[i.rem_euclid(FOLD as i32) as usize];
    let top = (top as i32 - 1..=top as i32 + 1).max_by(|&a, &b| at(a).total_cmp(&at(b))).unwrap();
    // the quietest point in the 8th before it
    let foot = (1..=FOLD as i32 / 4).map(|k| at(top - k)).fold(f32::MAX, f32::min);
    let half = 0.5 * (at(top) + foot);
    let k = (1..=FOLD as i32 / 4).find(|&k| at(top - k) <= half).unwrap_or(1);
    let (a, b) = (at(top - k), at(top - k + 1));
    let cross = (top - k) as f64 + ((half - a) / (b - a).max(1e-6)) as f64;
    if std::env::var("SD_LISTEN_DEBUG").is_ok() {
        eprintln!("attack: half height {:.2} frames before the peak", (top as f64 - cross) / FOLD as f64 * period);
    }
    let peak = top as f64 / FOLD as f64 * period;
    (cross / FOLD as f64 * period + RISE).clamp(peak - AHEAD, peak)
}

/// How far the band drifts around its click, beat by beat (frames): each
/// stretch of 16 beats is slid along the whole song's pattern to where it
/// fits best, and the steps between stretches are smoothed out.
fn lean(pulse: &[f32], period: f64, whole: &[f32; FOLD], nb: usize) -> Vec<f32> {
    let avg = whole.iter().sum::<f32>() / FOLD as f32;
    let reach = FOLD as i32 / 6;
    let at: Vec<(f32, f32, f32)> = (0..nb)
        .step_by(4)
        .map(|c| {
            let (a, z) = (((c as f64 - 8.0).max(0.0) * period) as usize, (((c + 8) as f64 * period) as usize).min(pulse.len()));
            let part = fold(&pulse[a..z], a, period);
            let like = |d: i32| (0..FOLD).map(|i| part[(i as i32 + d).rem_euclid(FOLD as i32) as usize] * (whole[i] - avg)).sum::<f32>();
            let d = (-reach..=reach).max_by(|&a, &b| like(a).total_cmp(&like(b))).unwrap();
            // between two bins
            let (l, m, h) = (like(d - 1), like(d), like(d + 1));
            let bend = l - 2.0 * m + h;
            let fine = if bend < 0.0 { (0.5 * (l - h) / bend).clamp(-0.5, 0.5) } else { 0.0 };
            // a fit at the very end of the reach is no fit
            (c as f32, (d as f32 + fine) / FOLD as f32 * period as f32, if d.abs() == reach { 0.0 } else { m.max(0.0) })
        })
        .collect();
    (0..nb + 1)
        .map(|b| {
            let (mut sum, mut w) = (0.0, 1e-6);
            for &(c, d, m) in &at {
                let k = m * (-0.5 * ((c - b as f32) / 8.0).powi(2)).exp();
                sum += k * d;
                w += k;
            }
            sum / w
        })
        .collect()
}

/// The click a song was played to, or `None` when no single one fits it all
/// through.
pub struct Click {
    /// Frames per beat, and the frame of the first beat.
    pub period: f64,
    pub start: f64,
    /// Double or half the tempo fits nearly as well.
    pub octave: bool,
    /// How far the band sits from the click (frames) at each beat: 0 all
    /// through when it stays put.
    pub lean: Vec<f32>,
}

/// Find the click under a whole song at once. Without drums the beats are too
/// faint for a tracker that steps from one to the next: it drifts off in a
/// held chord. The spectrum of the song's onset strength shows a click as
/// sharp lines at the beat, the 8ths and the 16ths, however quiet it is.
/// `near` (frames per beat) keeps to a tempo the user asked for.
pub fn click(pulse: &[f32], near: Option<f32>) -> Option<Click> {
    let n = pulse.len();
    if (n as f32) < 20.0 * FPS {
        return None;
    }
    // lines a sixth of a cycle per song apart: none falls between two
    let size = (6 * n).next_power_of_two();
    let mean = pulse.iter().sum::<f32>() / n as f32;
    let mut planner = realfft::RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(size);
    let (mut x, mut spec) = (fft.make_input_vec(), fft.make_output_vec());
    x.iter_mut().zip(pulse).for_each(|(x, v)| *x = v - mean);
    fft.process(&mut x, &mut spec).ok()?;
    let mag: Vec<f32> = spec.iter().map(|c| c.norm()).collect();
    let line = |f: f64| {
        let i = f as usize;
        mag.get(i + 1).map_or(0.0, |b| mag[i] + (b - mag[i]) * (f - i as f64) as f32)
    };
    // f = beats over the padded length
    let fit = |f: f64| line(f) + line(2.0 * f) + line(4.0 * f);
    let beats = |bpm: f32| bpm as f64 / 60.0 / FPS as f64 * size as f64;
    let best_in = |lo: f64, hi: f64| -> f64 {
        let k = ((hi - lo) * 4.0) as usize;
        (0..=k).map(|i| lo + i as f64 * 0.25).max_by(|a, b| fit(*a).total_cmp(&fit(*b))).unwrap_or(lo)
    };
    let f = match near {
        Some(p) => best_in(beats(60.0 * FPS / p * 0.96), beats(60.0 * FPS / p * 1.04)),
        None => best_in(beats(CLICK_BPM.0), beats(CLICK_BPM.1)),
    };
    let period = size as f64 / f;
    let octave = [f / 2.0, f * 2.0].iter().any(|g| {
        let bpm = (60.0 * FPS as f64 * g / size as f64) as f32;
        bpm >= CLICK_BPM.0 && bpm <= CLICK_BPM.1 && fit(best_in(g * 0.997, g * 1.003)) > 0.8 * fit(f)
    });

    // a real click holds all through: the 8ths of each 16 beats fall where the
    // song's do and add up; without one they cancel. Songs played to a click
    // hold 0.8 or more, with or without drums; a band speeding up by a tenth, 0.5.
    let whole = fold(pulse, 0, period);
    let w = (16.0 * period) as usize;
    let (mut re, mut im, mut all) = (0.0f32, 0.0f32, 0.0f32);
    for j in 0..n / w {
        let f = fold(&pulse[j * w..(j + 1) * w], j * w, period);
        let (a, b) = f.iter().enumerate().fold((0.0, 0.0), |(a, b), (i, v)| {
            let t = std::f32::consts::TAU * (2 * i) as f32 / FOLD as f32;
            (a + v * t.cos(), b + v * t.sin())
        });
        re += a;
        im += b;
        all += a.hypot(b);
    }
    let held = re.hypot(im) / all.max(1e-6);
    if std::env::var("SD_LISTEN_DEBUG").is_ok() {
        eprintln!("click {:.2} bpm, held {held:.2}", 60.0 * FPS as f64 / period);
    }
    if held < 0.7 {
        return None;
    }
    let near = |i: usize| (0..5).map(|j| [1.0, 2.0, 3.0, 2.0, 1.0][j] * whole[(i + FOLD + j - 2) % FOLD]).sum::<f32>();
    let ph = (0..FOLD).max_by(|&a, &b| near(a).total_cmp(&near(b)))?;
    let nb = (n as f64 / period) as usize;
    let mut lean = lean(pulse, period, &whole, nb);
    // within a hundredth of a second or so is the measuring, not the band
    if lean.iter().all(|l| l.abs() < 0.5) {
        lean.fill(0.0);
    }
    Some(Click { period, start: attack(&whole, ph, period), octave, lean })
}

/// Track the beats, keep the stretch where music is playing, and measure the
/// average tempo by least squares over all of them.
pub fn beats(env: &[f32], pulse: &[f32], rms: &[f32], force_period: Option<f32>) -> Beats {
    // only the music counts: noise before it would pull the first bars askew
    let (from, to) = music_range(rms);
    let env: Vec<f32> = env.iter().enumerate().map(|(t, &v)| if t >= from && t < to { v } else { 0.0 }).collect();
    let env = &env[..];
    let on_click = click(&pulse[from..to.min(pulse.len())], force_period);
    let (raw, p, alt) = match on_click {
        Some(c) => {
            let line = (0..).map(|i| (from as f64 + c.start + i as f64 * c.period) as f32 + c.lean.get(i).copied().unwrap_or(0.0)).take_while(|&b| b < env.len() as f32).collect();
            let p = c.period as f32;
            // of the two, the other one inside the usual range
            let alt = (c.octave && force_period.is_none()).then_some(if 60.0 * FPS / p > PRIOR_BPM { 2.0 * p } else { p / 2.0 });
            (line, p, alt)
        }
        None => {
            let (p, alt) = match force_period {
                Some(p) => (p, None),
                None => period_and_alt(env),
            };
            (track(env, p).into_iter().map(|b| b as f32).collect::<Vec<f32>>(), p, alt)
        }
    };
    // music runs from the first to the last clear onset
    let loud: Vec<usize> = (0..env.len()).filter(|&t| env[t] > 1.5).collect();
    let (first, last) = (loud.first().copied().unwrap_or(0) as f32, loud.last().copied().unwrap_or(env.len()) as f32);
    let kept: Vec<f32> = raw.into_iter().filter(|&b| b >= first - 0.5 * p && b <= last + 0.5 * p).collect();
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

/// How clearly the bar line has to be half a beat off before the beats move
/// there: a riff on one chord starts notes on the offbeat too.
const HALF_BEAT: f32 = 0.25;

/// How much the notes change across each of `at` (frames): the beat before it
/// against the beat after, 0..2 for the bass and the chords together.
fn changes(fr: &Frames, at: &[f32], beat: f32) -> Vec<f32> {
    fn turn<const N: usize>(v: &[[f32; N]], t: f32, beat: f32) -> f32 {
        // the held notes, clear of the attack that starts the next ones
        let mean = |a: f32, b: f32| {
            let mut m = [0.0f32; N];
            for f in &v[(a.max(0.0) as usize).min(v.len())..(b.max(0.0) as usize).min(v.len())] {
                m.iter_mut().zip(f).for_each(|(m, x)| *m += x);
            }
            m
        };
        let (a, b) = (mean(t - beat, t - 2.0), mean(t + 2.0, t + beat));
        let dot = |x: &[f32; N], y: &[f32; N]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f32>();
        let n = (dot(&a, &a) * dot(&b, &b)).sqrt();
        if n < 1e-9 { 0.0 } else { 1.0 - dot(&a, &b) / n }
    }
    at.iter().map(|&t| turn(&fr.chroma, t, beat) + turn(&fr.bass, t, beat)).collect()
}

/// Beats per bar (3 or 4), the index of the first downbeat, and whether the
/// beats belong half a beat later. New chords and bass notes start on the
/// bar line far more dependably than the loudest hits do: guitars and
/// basses push and anticipate, and a loud backbeat isn't a downbeat.
pub fn meter_and_downbeat(fr: &Frames, low_env: &[f32], beats: &[f32]) -> (usize, usize, bool) {
    let nb = beats.len();
    if nb < 8 {
        return (4, 0, false);
    }
    let beat = (beats[nb - 1] - beats[0]) / (nb - 1) as f32;
    // the beats and the points half-way between them
    let eighths: Vec<f32> = (0..2 * nb).map(|i| if i % 2 == 0 { beats[i / 2] } else { beats.get(i / 2 + 1).map_or(beats[i / 2] + beat / 2.0, |b| 0.5 * (beats[i / 2] + b)) }).collect();
    let low: Vec<f32> = eighths
        .iter()
        .map(|&b| {
            let c = b.round().max(0.0) as usize;
            low_env[c.saturating_sub(2).min(low_env.len())..(c + 3).min(low_env.len())].iter().cloned().fold(0.0, f32::max)
        })
        .collect();
    let z = |v: &[f32]| -> Vec<f32> {
        let m = v.iter().sum::<f32>() / v.len() as f32;
        let sd = (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32).sqrt().max(1e-9);
        v.iter().map(|x| (x - m) / sd).collect()
    };
    let turns = changes(fr, &eighths, beat);
    if std::env::var("SD_LISTEN_DEBUG").is_ok() {
        let m = turns.iter().sum::<f32>() / turns.len() as f32;
        eprintln!("note changes: mean {m:.3} sd {:.3}", (turns.iter().map(|t| (t - m) * (t - m)).sum::<f32>() / turns.len() as f32).sqrt());
    }
    let (zl, zc) = (z(&low), z(&turns));
    let s: Vec<f32> = zl.iter().zip(&zc).map(|(l, c)| 0.3 * l + c).collect();
    let best = |m: usize| -> (f32, usize) {
        let m = 2 * m;
        (0..m)
            .map(|ph| {
                let on: Vec<f32> = s.iter().skip(ph).step_by(m).copied().collect();
                let (sum, n) = (on.iter().sum::<f32>(), on.len());
                let off = (s.iter().sum::<f32>() - sum) / (s.len() - n).max(1) as f32;
                (sum / n.max(1) as f32 - off - if ph % 2 == 1 { HALF_BEAT } else { 0.0 }, ph)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    };
    let (s4, p4) = best(4);
    let (s3, p3) = best(3);
    // 4/4 is far more common: 3/4 has to win clearly
    let (m, ph) = if s3 > s4 * 1.25 + 0.1 { (3, p3) } else { (4, p4) };
    if std::env::var("SD_LISTEN_DEBUG").is_ok() {
        let by: Vec<String> = (0..8).map(|p| { let v: Vec<f32> = s.iter().skip(p).step_by(8).copied().collect(); format!("{:+.2}", v.iter().sum::<f32>() / v.len() as f32) }).collect();
        eprintln!("bar line: {m}/4 at 8th {ph} of [{}]; 3/4 {s3:.2}, 4/4 {s4:.2}", by.join(" "));
    }
    (m, ph / 2, ph % 2 == 1)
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
        let b = beats(&env, &onset::pulse(&fr), &fr.rms, None);
        let low = onset::envelope(&fr.flux_low);
        let (m, ph, late) = meter_and_downbeat(&fr, &low, &b.frames);
        assert!(!late);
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

    /// Soft notes at random 8ths, some a little early or late and most beats
    /// bare, as when a song has no drums: the whole song still shows its click.
    #[test]
    fn hears_the_click_without_drums() {
        for bpm in [74.0f32, 97.7, 148.0] {
            let mut seed = 5u32;
            let mut roll = || {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (seed >> 16) as f32 / 65536.0
            };
            let mut times = Vec::new();
            for i in 0..(120.0 * bpm / 30.0) as usize {
                if roll() < if i % 8 == 0 { 0.7 } else { 0.35 } {
                    times.push(0.8 + i as f32 * 30.0 / bpm + 0.03 * (roll() - 0.5));
                }
            }
            let x = hits(&times, 122.0, |i| 0.2 + 0.1 * (i % 3) as f32, |i| [110.0, 330.0, 196.0][i % 3]);
            let c = super::click(&onset::pulse(&onset::frames(&x)), None).expect("a click");
            let got = 60.0 * FPS as f64 / c.period;
            assert!([1.0, 2.0, 0.5].iter().any(|k| (got * k - bpm as f64).abs() < 0.1), "{bpm} bpm heard as {got:.2}");
        }
    }

    /// Loud backbeats and a pushed bass don't move the bar line: the chord does.
    #[test]
    fn a_new_chord_is_beat_one() {
        let (bpm, t0) = (100.0f32, 0.6);
        let beat = 60.0 / bpm;
        let notes: Vec<(f32, f32, f32)> = (0..24)
            .flat_map(|b| {
                let root = [110.0, 146.8, 164.8, 98.0][b % 4];
                let at = t0 + b as f32 * 4.0 * beat;
                (0..4).map(move |q| (at + q as f32 * beat, if q % 2 == 1 { 0.7 } else { 0.4 }, root * 2.0))
                    .chain([(at, 0.3, root), (at + 1.5 * beat, 0.6, root), (at + 2.5 * beat, 0.6, root)])
            })
            .collect();
        let x = hits(&notes.iter().map(|n| n.0).collect::<Vec<_>>(), t0 + 97.0 * beat, |i| notes[i].1, |i| notes[i].2);
        let (b, m, ph) = analyse(&x);
        let t = b.frames[ph] / FPS - super::super::LATENCY;
        let off = (t - t0) / (4.0 * beat);
        assert!(m == 4 && (off - off.round()).abs() < 0.03, "{m}/4, bar line {off:.2} bars in");
    }
}
