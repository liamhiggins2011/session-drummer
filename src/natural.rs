//! "Natural playing" (0.11): how a section's groove changes from bar to bar,
//! how the stick hand accents, and how soft ghost notes are. The amounts are
//! tuned against real drummers (Groove MIDI Dataset, CC BY 4.0); the tests
//! below hold them there. Songs from before 0.11 don't use any of this.

use super::{hash_pm, smooth, Bar, Meter, Perf, Piece, Rng, Style};

/// One stroke: step, drum, velocity, tick offset.
type Hit = (u8, Piece, f32, i16);

/// Bars a phrase apart (4) make the same choices, so a section keeps its groove.
pub fn phrase_rng(seed: u64, bar: u32) -> Rng {
    Rng::new(seed ^ 0x9a7u64 << 32 ^ ((bar % 4) as u64) << 20)
}

/// Small changes to the section's main groove. The first bar of each 4-bar
/// phrase states it, the next ones move away from it and the last moves
/// furthest; the second half of 8 bars adds a little more. The downbeat, the
/// backbeats and hits from `upto` (a fill) on are never touched, nor is the
/// kick when it follows the song's bass.
#[allow(clippy::too_many_arguments)]
pub fn vary_bar(style: &Style, perf: &Perf, meter: Meter, seed: u64, bar: u32, upto: usize, follow: bool, hits: &mut Vec<Hit>) {
    let amount = perf.variation * (0.7 + 0.6 * perf.complexity) * (0.6 + 0.8 * perf.humanize);
    if amount <= 0.0 {
        return;
    }
    let count = |rng: &mut Rng, mean: f32| (mean * amount * 2.0 + rng.f()) as usize;
    let n = upto.min(meter.steps());
    let mut home = phrase_rng(seed ^ 0xbeef, bar);
    let changes = count(&mut home, [0.0, 0.5, 0.3, 0.8][(bar % 4) as usize]);
    for _ in 0..changes {
        change(style, perf, meter, &mut home, n, follow, hits);
    }
    // what's new this time round
    let mut own = Rng::new(seed ^ 0xfeed ^ (bar as u64 + 1) << 24);
    let more = count(&mut own, if bar % 8 >= 4 { 2.7 } else { 1.5 });
    for _ in 0..more {
        change(style, perf, meter, &mut own, n, follow, hits);
    }
}

fn change(style: &Style, perf: &Perf, meter: Meter, rng: &mut Rng, n: usize, follow: bool, hits: &mut Vec<Hit>) {
    let g = meter.group();
    let back = meter.backbeats();
    let level = 0.5 + 0.55 * perf.loudness;
    let has = |hits: &[Hit], s: usize, f: fn(Piece) -> bool| hits.iter().any(|h| h.0 as usize == s && f(h.1));
    let is_kick = |p| p == Piece::Kick;
    let is_hat = |p| matches!(p, Piece::HatClosed | Piece::HatHalf);
    let is_snare = |p| matches!(p, Piece::Snare | Piece::SideStick | Piece::Clap);
    // simple players leave notes out, busy ones put notes in
    let add = rng.chance(0.3 + 0.5 * perf.complexity);
    let kind = rng.f();
    let free: Vec<usize> = (1..n).filter(|s| !back.contains(s)).collect();
    let mut pick = |ok: &dyn Fn(usize) -> bool| {
        let c: Vec<usize> = free.iter().copied().filter(|&s| ok(s)).collect();
        (!c.is_empty()).then(|| c[(rng.f() * c.len() as f32) as usize % c.len()])
    };
    if kind < 0.4 && perf.kick_snare.on && !follow {
        if add {
            // a pickup or an extra push, never three kicks in a row
            let ok = |s: usize| {
                let run = has(hits, s - 1, is_kick) || has(hits, s + 1, is_kick);
                !has(hits, s, is_kick) && !has(hits, s, is_snare) && !run && (s % 2 == 0 || perf.complexity > 0.35)
            };
            if let Some(s) = pick(&ok) {
                Bar { out: hits }.hit(s, Piece::Kick, 86.0 * level);
            }
        } else if let Some(s) = pick(&|s| has(hits, s, is_kick) && !has(hits, s, |p| matches!(p, Piece::Crash | Piece::China))) {
            hits.retain(|h| !(h.0 as usize == s && h.1 == Piece::Kick));
        }
    } else if kind < 0.65 && perf.kick_snare.on && perf.ghost > 0.05 && !style.clap_snare && !(style.soft_sidestick && perf.loudness < 0.3) {
        let ghost = |hits: &[Hit], s: usize| hits.iter().any(|h| h.0 as usize == s && h.1 == Piece::Snare && h.2 < 60.0 && h.3 == 0);
        if add {
            if let Some(s) = pick(&|s| s % 2 == 1 && !has(hits, s, is_snare) && !has(hits, s, is_kick)) {
                Bar { out: hits }.hit(s, Piece::Snare, 34.0 + 16.0 * perf.ghost);
            }
        } else if let Some(s) = pick(&|s| ghost(hits, s)) {
            hits.retain(|h| !(h.0 as usize == s && h.1 == Piece::Snare));
        }
    } else if perf.hihat.on {
        if add {
            // a quick extra stroke leading into the next one
            if let Some(s) = pick(&|s| s % 2 == 1 && !has(hits, s, is_hat) && has(hits, s - 1, is_hat)) {
                Bar { out: hits }.hit(s, Piece::HatClosed, 72.0 * level * 0.85);
            }
        } else if let Some(s) = pick(&|s| s % g != 0 && has(hits, s, is_hat)) {
            hits.retain(|h| !(h.0 as usize == s && matches!(h.1, Piece::HatClosed | Piece::HatHalf)));
        }
    }
}

/// How hard the stick hand plays this stroke compared with a flat pattern:
/// strong on the beat, lighter between, plus the drummer's own two-bar
/// accents and a touch that rises and falls over a few bars.
pub fn hand_accent(perf: &Perf, meter: Meter, who: u64, bar: u32, s: usize) -> f32 {
    let g = meter.group();
    let place: f32 = if s.is_multiple_of(g) {
        1.0
    } else if s.is_multiple_of(2) {
        0.98
    } else {
        0.6
    };
    let n = meter.steps() as u32;
    let own = 0.5 + 0.8 * perf.humanize;
    let motif = 0.32 * own * hash_pm(who ^ 0x91, ((bar % 2) * n) as i64 + s as i64);
    let touch = 0.24 * own * smooth(who ^ 0x92, (bar * n) as f32 + s as f32, 20.0);
    place.powf(0.5 + perf.dynamics) * (1.0 + (motif + touch) * (0.4 + 1.2 * perf.dynamics))
}

/// Ghost notes are felt more than heard: about a third of a backbeat.
pub const GHOST: f32 = 0.7;

#[cfg(test)]
mod tests {
    use super::super::*;

    fn eight_bars(st: &Style, f: impl Fn(&mut Perf)) -> Vec<Section> {
        let mut out = Vec::new();
        for (i, preset) in [0usize, 1, 2].into_iter().enumerate() {
            let mut perf = Perf::for_style(st);
            apply_preset(&mut perf, &st.presets[preset]);
            perf.swing = 0.0; // so every hit is read on the step it was written on
            f(&mut perf);
            out.push(Section { name: "Verse".into(), bars: 8, perf, seed: 40 + 7 * i as u64, meter: Meter::Four, edits: Vec::new(), follow: Vec::new(), nudge: Vec::new(), phrase_ends: Vec::new(), level: Vec::new(), rests: Vec::new() });
        }
        out
    }

    /// Kick, snare and hats per bar, on the 16th grid.
    fn bars(evs: &[Ev], sec: usize) -> Vec<Vec<(u32, u8)>> {
        let mut out = vec![Vec::new(); 8];
        for e in evs.iter().filter(|e| e.sec as usize == sec) {
            let g = match e.piece {
                Piece::Kick => 0,
                Piece::Snare | Piece::SideStick | Piece::Clap => 1,
                Piece::HatClosed | Piece::HatHalf | Piece::HatOpen | Piece::HatPedal => 2,
                _ => continue,
            };
            let step = (e.tick + STEP / 2) / STEP;
            let (b, s) = (step / 16, step % 16);
            if let Some(v) = out.get_mut((b as usize).wrapping_sub(sec * 8))
                && !v.contains(&(s, g)) {
                    v.push((s, g));
                }
        }
        out
    }

    fn alike(b: &[Vec<(u32, u8)>], lag: usize) -> f32 {
        // the first bar carries the section's crash and the last its fill
        let one = |x: &Vec<(u32, u8)>, y: &Vec<(u32, u8)>| {
            let both = x.iter().filter(|h| y.contains(h)).count();
            both as f32 / (x.len() + y.len() - both).max(1) as f32
        };
        let v: Vec<f32> = (1..7 - lag).map(|i| one(&b[i], &b[i + lag])).collect();
        v.iter().sum::<f32>() / v.len() as f32
    }

    fn median(mut v: Vec<f32>) -> f32 {
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    }

    fn spread(v: &[f32]) -> f32 {
        let m = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
    }

    /// The typical drummer sits where 359 real performances do: hi-hat spread
    /// 27, ghosts at 0.30 of a backbeat, neighbouring bars 0.67 alike and bars
    /// four apart a little more alike than that (0.73). Hats on the beat are
    /// 1.33 times as loud as the ones between: more than that marches.
    #[test]
    fn plays_like_real_drummers() {
        let (mut hats, mut ghosts, mut near, mut far, mut beat) = (vec![], vec![], vec![], vec![], vec![]);
        for st in STYLES {
            let secs = eight_bars(st, |_| {});
            let evs = render_song(st, &secs);
            for i in 0..secs.len() {
                let mine: Vec<&Ev> = evs.iter().filter(|e| e.sec as usize == i).collect();
                let vel = |f: &dyn Fn(&Ev) -> bool| mine.iter().filter(|e| f(e)).map(|e| e.vel as f32).collect::<Vec<_>>();
                let h = vel(&|e| e.piece == Piece::HatClosed);
                if h.len() >= 24 {
                    hats.push(spread(&h));
                    let at = |k: u32| vel(&|e| e.piece == Piece::HatClosed && (e.tick + STEP / 2) / STEP % 4 == k);
                    let (on, off) = (at(0), at(2));
                    if on.len() > 7 && off.len() > 7 {
                        beat.push(median(on) / median(off));
                    }
                }
                let (g, b) = (vel(&|e| e.piece == Piece::Snare && e.vel < 55), vel(&|e| e.piece == Piece::Snare && e.vel >= 70));
                if g.len() > 3 && b.len() > 3 {
                    ghosts.push(median(g) / median(b));
                }
                let b = bars(&evs, i);
                near.push(alike(&b, 1));
                far.push(alike(&b, 4));
            }
        }
        let (h, g, n, f) = (median(hats), median(ghosts), median(near), median(far));
        let on = median(beat);
        assert!((1.15..=1.55).contains(&on), "hats on the beat {on}");
        println!("beat {on:.2} hats {h:.1} ghosts {g:.2} near {n:.2} far {f:.2}");
        assert!((20.0..=32.0).contains(&h), "hi-hat spread {h}");
        assert!((0.25..=0.38).contains(&g), "ghosts {g}");
        assert!((0.60..=0.76).contains(&n), "neighbouring bars {n}");
        assert!((0.66..=0.85).contains(&f) && f > n, "bars a phrase apart {f}, neighbours {n}");
    }

    /// Whatever else changes, 1, the backbeats and the fill stay.
    #[test]
    fn the_backbone_never_moves() {
        for st in STYLES {
            for m in Meter::ALL {
                let mut perf = Perf::for_style(st);
                (perf.variation, perf.complexity, perf.humanize) = (1.0, 0.5, 1.0);
                for bar in 0..32 {
                    let mut hits = Vec::new();
                    let upto = m.steps() - m.group();
                    groove_bar(st, &perf, m, &mut Rng::new(bar as u64), bar, m.steps(), None, &mut Bar { out: &mut hits });
                    let keep = |h: &(u8, Piece, f32, i16)| h.0 == 0 || m.backbeats().contains(&(h.0 as usize)) || h.0 as usize >= upto;
                    let before: Vec<_> = hits.iter().copied().filter(keep).collect();
                    natural::vary_bar(st, &perf, m, 7, bar, upto, false, &mut hits);
                    let after: Vec<_> = hits.iter().copied().filter(keep).collect();
                    assert_eq!(before, after, "{} {m:?} bar {bar}", st.drummer);
                }
            }
        }
    }

    #[test]
    fn steady_means_steady() {
        for st in STYLES {
            let secs = eight_bars(st, |p| {
                p.variation = 0.0;
                p.fills = 0.0;
            });
            let b = bars(&render_song(st, &secs), 0);
            assert_eq!(alike(&b, 4), 1.0, "{}", st.drummer);
        }
    }

    #[test]
    fn the_kick_stays_on_the_bass() {
        for st in STYLES {
            let mut secs = eight_bars(st, |p| {
                p.follow_rhythm = true;
                p.variation = 1.0;
                p.fills = 0.0;
                p.cymbals.on = false;
                p.toms.on = false;
            });
            secs.truncate(1);
            secs[0].follow = vec![1 | 1 << 6 | 1 << 11];
            let evs = render_song(st, &secs);
            let kicks: std::collections::BTreeSet<u32> = evs.iter().filter(|e| e.piece == Piece::Kick).map(|e| (e.tick + STEP / 2) / STEP % 16).collect();
            assert_eq!(kicks.into_iter().collect::<Vec<_>>(), [0, 6, 11], "{}", st.drummer);
        }
    }

    /// Hits drawn or rubbed out by hand win over the drummer's own changes.
    #[test]
    fn hand_edits_win() {
        for st in STYLES {
            for step in [3u8, 7, 10] {
                for level in [0u8, 3] {
                    let mut secs = eight_bars(st, |p| {
                        p.variation = 1.0;
                        p.fills = 0.0;
                    });
                    let row = PATTERN_ROWS.iter().position(|r| r.1.contains(&Piece::Kick)).unwrap() as u8;
                    secs[0].edits = (0..8).map(|bar| HitEdit { bar, step, row, level }).collect();
                    let evs = render_song(st, &secs);
                    let hits = evs.iter().filter(|e| e.sec == 0 && e.piece == Piece::Kick && (e.tick + STEP / 2) / STEP % 16 == step as u32).count();
                    assert_eq!(hits, if level == 0 { 0 } else { 8 }, "{} step {step} level {level}", st.drummer);
                }
            }
        }
    }
}
