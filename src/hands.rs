//! Hi-hats and fills (0.12): how far the foot lets the hats open, and what the
//! drummer plays at the end of a phrase. The amounts are measured from real
//! drummers (Groove MIDI Dataset, CC BY 4.0, `tools/gmd_fills.py`); the tests
//! below hold them there. Only songs with `Perf::hats_fills` use this.

use super::{hash_pm, smooth, Bar, Meter, Perf, Piece, Rng, Style};

/// Share of hat strokes real drummers play open or half open, by genre. The
/// heavy genres aren't in the dataset; they wash by pattern ('H') instead.
fn real_open(genre: &str) -> f32 {
    match genre {
        "R&B" => 0.08,
        "Songwriter" | "Country" | "Percussion" => 0.11,
        "Funk" => 0.14,
        "Hip Hop" | "Electronic" => 0.16,
        _ => 0.20,
    }
}

/// Which hi-hat stroke to play for pattern letter `c`. The choice comes from
/// where the stroke sits in a two-bar figure, so the same strokes open each
/// time round, the way a drummer repeats a part, and the figure changes every
/// 8 bars.
#[allow(clippy::too_many_arguments)]
pub fn hat(style: &Style, perf: &Perf, meter: Meter, who: u64, bar: u32, s: usize, c: u8) -> Piece {
    let n = meter.steps();
    let loud = perf.loudness;
    let open = (perf.hat_open + (loud - 0.6).max(0.0) * 0.5).min(1.0);
    let drift = 0.1 * perf.humanize.max(0.3) * smooth(who ^ 0x0f00, (bar as usize * n + s) as f32, 7.0);
    let foot = (open + drift).clamp(0.0, 1.0);
    let roll = 0.5 + 0.5 * hash_pm(who ^ 0xa7 ^ ((bar as u64 / 8) << 8), ((bar as usize % 2) * n + s) as i64);
    // all the way closed is closed, however loud; the foot lifts from there
    let lifted = (perf.hat_open * 8.0).min(1.0);
    if c == b'o' && roll < (0.1 + 1.1 * open) * lifted {
        return Piece::HatOpen;
    }
    let loose = if matches!(c, b'H' | b'h') {
        // written to wash: held tighter in a quiet section, let go in a loud one
        (foot + (loud - 0.6) * 1.2 - 0.15) / 0.6
    } else {
        // the middle of the slider plays the measured amount; fully open is open
        let place = [1.0, 0.65, 1.15, 0.95][s % 4];
        let p = foot.powf(real_open(style.genre).ln() / 0.4f32.ln());
        p * (place + (1.0 - place) * p)
    };
    if roll >= loose * lifted {
        Piece::HatClosed
    } else if foot > 0.75 && s.is_multiple_of(4) && roll < (foot - 0.75) * 2.4 {
        Piece::HatOpen
    } else {
        Piece::HatHalf
    }
}

/// One-beat fill rhythms in 24ths of a beat, and how often real fills use them (%).
type Cell = (&'static [u8], f32);
const STRAIGHT: [Cell; 12] = [
    (&[0, 6, 12, 18], 14.4),
    (&[0], 9.1),
    (&[0, 12], 9.1),
    (&[0, 6, 12], 6.3),
    (&[12], 4.7),
    (&[0, 12, 18], 4.5),
    (&[0, 6], 2.8),
    (&[6, 12], 2.6),
    (&[12, 18], 2.3),
    (&[0, 6, 18], 1.7),
    (&[6, 12, 18], 1.6),
    (&[0, 18], 1.4),
];
const TRIPLET: [Cell; 4] = [(&[0, 8, 16], 3.2), (&[0, 16], 1.9), (&[0, 8], 1.5), (&[8, 16], 1.1)];
const SEXTUPLET: [Cell; 2] = [(&[0, 4, 8, 12, 16, 20], 3.0), (&[0, 16, 20], 2.0)];
const THIRTYSECOND: [Cell; 5] = [
    (&[0, 3, 6, 12, 18], 6.0),
    (&[0, 6, 12, 18, 21], 6.0),
    (&[0, 3, 6, 12, 15, 18], 4.0),
    (&[0, 6, 12, 15, 18, 21], 4.0),
    (&[0, 3, 6, 9, 12, 15, 18, 21], 3.0),
];
/// Strokes a second two hands can keep clean on drums.
const FASTEST: f32 = 15.0;

/// How one beat's strokes are spread over the kit.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// All on the drum the hands are already at.
    Stay,
    /// One drum further down.
    Down,
    /// Back up to the snare.
    Snare,
    /// Half on the snare, half on a tom.
    Split,
    /// An accent on the snare, answered on a tom.
    Answer,
    /// Back and forth between the snare and a tom.
    Weave,
    /// Down the kit within the beat.
    Run,
}

/// Saying a beat again from down the kit: start over from the snare, keeping
/// the figure if it already begins there.
fn again_up(shape: Shape) -> Shape {
    if matches!(shape, Shape::Split | Shape::Answer | Shape::Weave) { shape } else { Shape::Snare }
}

fn pick<T: Copy>(rng: &mut Rng, of: &[(T, f32)]) -> T {
    let mut r = rng.f() * of.iter().map(|x| x.1).sum::<f32>();
    for &(x, w) in of {
        r -= w;
        if r < 0.0 {
            return x;
        }
    }
    of[of.len() - 1].0
}

fn pick_cell(style: &Style, perf: &Perf, meter: Meter, rng: &mut Rng, tempo: f32, busy: f32, first: bool, last: bool, build: bool) -> &'static [u8] {
    let heavy = style.big_snare && perf.loudness > 0.7;
    let swung = perf.swing > 0.3 && !meter.compound();
    let want = 1.0 + 4.0 * busy;
    let mut of: Vec<(&'static [u8], f32)> = Vec::new();
    let mut add = |cells: &[Cell], scale: f32| {
        for &(c, w) in cells {
            let gap = c.windows(2).map(|p| p[1] - p[0]).min().unwrap_or(24) as f32;
            let clean = tempo / 60.0 * 24.0 / gap <= FASTEST;
            // a fill announces itself, and one building up never thins out
            let ok = clean && !(first && last && c.len() < 2) && !(last && build && c.len() < 3);
            if ok {
                let far = c.len() as f32 - want;
                of.push((c, w * scale * (-0.35 * far * far).exp()));
            }
        }
    };
    add(&STRAIGHT, if swung { 0.5 } else { 1.0 });
    // pounding heavy fills stay straight
    let fancy = if heavy { 0.35 } else { 1.0 };
    add(&TRIPLET, fancy * if swung { 5.0 } else { 1.0 });
    add(&SEXTUPLET, fancy);
    add(&THIRTYSECOND, fancy * if swung { 0.1 } else { 1.0 });
    pick(rng, &of)
}

/// A fill from step `from` to the end of the bar.
#[allow(clippy::too_many_arguments)]
pub fn fill_bar(style: &Style, perf: &Perf, meter: Meter, rng: &mut Rng, from: usize, trend: f32, tempo: f32, b: &mut Bar) {
    const KIT: [Piece; 4] = [Piece::Snare, Piece::TomHigh, Piece::TomMid, Piece::TomFloor];
    let (n, g) = (meter.steps(), 4);
    let cx = perf.complexity;
    let loud = perf.loudness;
    let loud_scale = 0.55 + 0.5 * loud;
    let toms = perf.toms.on && perf.toms.var > 0;
    let heavy = style.big_snare && loud > 0.7;
    let (build, release) = (trend > 0.15, trend < -0.15);
    let fc = perf.fill_complexity - 0.5;
    let mut busy = 0.2 + 0.45 * cx + 0.25 * style.fill_busy + 0.8 * fc;
    if build {
        busy += 0.2;
    }
    if release {
        busy *= 0.6;
    }
    let busy = busy.clamp(0.0, 1.0);
    let lead = from % g; // a fill may start inside a beat (7/8)
    let beats = (n - from + lead).div_ceil(g).max(1);
    let breathe = !build && beats > 1 && rng.chance(0.3 + 0.2 * (1.0 - cx));
    // where the hands are (index into KIT): one fill in four starts on a tom
    let mut at = if rng.chance(0.25) { if rng.chance(0.4) { 3 } else { 1 } } else { 0 };
    let mut before: Option<(&'static [u8], Shape)> = None;
    for bi in 0..beats {
        let start = from - lead + bi * g;
        let (first, last) = (bi == 0, bi + 1 == beats);
        let pos = bi as f32 / beats as f32;
        // drummers often say the same thing twice, moved to another drum
        let (cell, shape) = match before {
            Some((c, again)) if rng.chance(0.35) && !(last && build && c.len() < 3) => (c, if at == 3 || again != Shape::Down && at > 0 { again_up(again) } else { Shape::Down }),
            _ => {
                let c = pick_cell(style, perf, meter, rng, tempo, busy, first, last, build);
                let many = c.len() > 2;
                let shape = pick(
                    rng,
                    &[
                        (Shape::Stay, if first { 0.5 } else { 0.25 }),
                        (Shape::Down, 0.18 + 0.12 * pos),
                        (Shape::Snare, if at > 0 { 0.6 } else { 0.0 }),
                        (Shape::Split, if many { 0.28 } else { 0.1 }),
                        (Shape::Answer, if c.len() > 1 { 0.28 } else { 0.0 }),
                        (Shape::Weave, if many { 0.3 } else { 0.0 }),
                        (Shape::Run, if many { 0.06 + 0.1 * pos } else { 0.0 }),
                    ],
                );
                (c, shape)
            }
        };
        before = Some((cell, shape));
        let down = |at: usize, rng: &mut Rng| (at + if rng.chance(0.3) { 2 } else { 1 }).min(3);
        let tom = if at == 0 { if rng.chance(0.45) { 3 } else { 1 } } else { at };
        let from_drum = at;
        match shape {
            Shape::Down => at = down(at, rng),
            Shape::Snare => at = 0,
            _ => {}
        }
        // triplets and sextuplets don't sit on the 16ths
        let off_grid = cell.iter().any(|p| p % 3 != 0);
        let len = cell.len();
        for (i, &p) in cell.iter().enumerate() {
            let tick = p as usize * 20;
            // (written as "late from the 16th before", so swing leaves them alone)
            let (k, off) = if off_grid && tick > 0 { ((tick - 1) / 120, (tick - 1) % 120 + 1) } else { (tick / 120, tick % 120) };
            let s = start + k;
            // inside the fill, and leaving a breath before the crash
            if s < from || start * 120 + tick >= n * 120 || (breathe && last && p >= 18) {
                continue;
            }
            let drum = match shape {
                Shape::Split => if i * 2 < len { 0 } else { tom },
                Shape::Answer => if i == 0 { 0 } else { tom },
                Shape::Weave => if i % 2 == 0 { 0 } else { tom },
                Shape::Run => (from_drum + i * (4 - from_drum) / len).min(3),
                _ => at,
            };
            at = drum;
            let piece = if toms { KIT[drum] } else { Piece::Snare };
            let through = (s - from) as f32 / (n - from).max(1) as f32;
            // crescendo into a bigger section, ease off into a smaller one
            let level = if build {
                66.0 + 56.0 * through
            } else if release {
                98.0 - 22.0 * through
            } else {
                82.0 + 30.0 * through
            };
            // the hand that leads the beat hits hardest
            let accent = match p {
                0 => 1.08,
                12 => 0.98,
                _ if p % 6 == 0 => 0.9,
                _ => 0.78,
            };
            let mut v = level * accent * loud_scale;
            // inner snare strokes drop to ghosts between the accents
            let inner = p != 0 && i + 1 < len && piece == Piece::Snare;
            if inner && !heavy && !build && rng.chance(0.15 + 0.5 * perf.ghost) {
                v *= 0.5;
            }
            if p == 0 && rng.chance((0.06 + 0.2 * cx * style.fill_busy + 0.2 * fc).max(0.0)) {
                b.flam(s, piece, v);
            } else {
                b.hit_off(s, piece, v, off as i16);
            }
            if heavy && piece == Piece::Snare && p % 12 == 0 && toms && rng.chance(0.5) {
                b.hit(s, Piece::TomFloor, v * 0.9); // snare and floor tom together
            }
        }
        // the foot answers in the gaps the hands leave, more than under them
        let gaps: Vec<usize> = [6u8, 12, 18].into_iter().filter(|p| !off_grid && !cell.contains(p)).map(|p| start + p as usize / 6).filter(|&s| s >= from && s < n && !(breathe && last && s + 1 == n)).collect();
        if !gaps.is_empty() && rng.chance(0.3 + 0.3 * busy) {
            let s = gaps[(rng.f() * gaps.len() as f32) as usize % gaps.len()];
            b.hit(s, Piece::Kick, 92.0 * loud_scale);
        }
        let under = if heavy { 0.7 } else if build { 0.55 } else { 0.2 };
        if start >= from && (!cell.contains(&0) || rng.chance(under)) {
            b.hit(start, Piece::Kick, (86.0 + 16.0 * pos) * loud_scale);
        }
    }
    if lead > 0 {
        b.hit(from, Piece::Snare, 84.0 * loud_scale);
    }
    if perf.hihat.on && from > 0 && from.is_multiple_of(g) {
        b.hit(from, Piece::HatPedal, 50.0);
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    /// A verse and a chorus of each drummer, on their own first two presets.
    fn song(st: &Style, f: impl Fn(&mut Perf)) -> Vec<Section> {
        [(0usize, 0.45f32), (1, 0.85)]
            .into_iter()
            .map(|(i, loud)| {
                let mut perf = Perf::for_style(st);
                apply_preset(&mut perf, &st.presets[i]);
                perf.loudness = if i == 0 { perf.loudness.min(loud) } else { perf.loudness.max(loud) };
                f(&mut perf);
                Section { name: "Verse".into(), bars: 8, perf, seed: 11 + i as u64, meter: Meter::Four, edits: Vec::new(), follow: Vec::new(), nudge: Vec::new(), phrase_ends: Vec::new(), level: Vec::new(), rests: Vec::new() }
            })
            .collect()
    }

    fn open_share(evs: &[Ev], sec: u16) -> Option<f32> {
        let count = |f: fn(Piece) -> bool| evs.iter().filter(|e| e.sec == sec && f(e.piece)).count() as f32;
        let (c, o) = (count(|p| p == Piece::HatClosed), count(|p| matches!(p, Piece::HatHalf | Piece::HatOpen)));
        (c + o > 24.0).then(|| o / (c + o))
    }

    fn median(mut v: Vec<f32>) -> f32 {
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    }

    /// Real drummers open a tenth to a fifth of their hat strokes; 0.11 opened
    /// two thirds of a verse. Choruses open up, but only washy styles wash.
    #[test]
    fn hats_are_mostly_closed() {
        let (mut verse, mut chorus) = (vec![], vec![]);
        for st in STYLES {
            let evs = render_song(st, &song(st, |_| {}));
            let (v, c) = (open_share(&evs, 0), open_share(&evs, 1));
            println!("{:8} {:12} verse {v:.2?} chorus {c:.2?}", st.drummer, st.genre);
            verse.extend(v);
            chorus.extend(c);
        }
        let (v, c) = (median(verse), median(chorus));
        println!("median verse {v:.2} chorus {c:.2}");
        assert!((0.05..=0.25).contains(&v), "verse {v}");
        assert!((0.15..=0.45).contains(&c) && c > v, "chorus {c}");
    }

    /// Fully closed means closed.
    #[test]
    fn a_closed_hat_is_closed() {
        for st in STYLES.iter().filter(|s| !s.hats.concat().contains('o')) {
            let evs = render_song(st, &song(st, |p| (p.hat_open, p.loudness, p.variation) = (0.0, 0.5, 0.0)));
            assert_eq!(open_share(&evs, 0).unwrap_or(0.0), 0.0, "{}", st.drummer);
        }
    }

    /// Every fill of every drummer: (step, tick offset, drum 0..=3 or None for the kick).
    type Stroke = (usize, i16, Option<usize>);
    fn fills(tempo: Option<f32>, f: impl Fn(&mut Perf)) -> Vec<Vec<Stroke>> {
        let mut out = Vec::new();
        for st in STYLES {
            for seed in 0..40 {
                let mut perf = Perf::for_style(st);
                f(&mut perf);
                let mut hits = Vec::new();
                hands::fill_bar(st, &perf, Meter::Four, &mut Rng::new(seed), 8, 0.0, tempo.unwrap_or(st.tempo), &mut Bar { out: &mut hits });
                let mut v: Vec<Stroke> = hits
                    .iter()
                    .filter(|h| h.3 >= 0 && h.1 != Piece::HatPedal)
                    .map(|h| (h.0 as usize, h.3, [Piece::Snare, Piece::TomHigh, Piece::TomMid, Piece::TomFloor].iter().position(|p| *p == h.1)))
                    .collect();
                v.sort();
                out.push(v);
            }
        }
        out
    }

    /// Real fills go back up the kit in a third of their moves, leave the
    /// 16ths in four beats out of ten, and put most kicks between the hands.
    #[test]
    fn fills_move_like_real_ones() {
        let all = fills(None, |_| {});
        let (mut moves, mut up, mut hits, mut kicks, mut under, mut fancy, mut beats) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for f in &all {
            let hands: Vec<_> = f.iter().filter_map(|h| h.2.map(|d| (h.0, h.1, d))).collect();
            assert!(hands.len() > 1, "an empty fill");
            hits += hands.len() as f32;
            for w in hands.windows(2).filter(|w| w[0].2 != w[1].2) {
                moves += 1.0;
                up += (w[1].2 < w[0].2) as u8 as f32;
            }
            for k in f.iter().filter(|h| h.2.is_none()) {
                kicks += 1.0;
                under += hands.iter().any(|h| (h.0, h.1) == (k.0, k.1)) as u8 as f32;
            }
            for b in [8, 12] {
                beats += 1.0;
                fancy += hands.iter().any(|h| h.0 / 4 * 4 == b && h.1 > 0) as u8 as f32;
            }
        }
        println!("moves/hit {:.2} up {:.2} kicks/hit {:.2} under {:.2} off-16th beats {:.2} hits/fill {:.1}", moves / hits, up / moves, kicks / hits, under / kicks, fancy / beats, hits / all.len() as f32);
        assert!((0.2..=0.45).contains(&(moves / hits)), "moves {}", moves / hits);
        assert!((0.22..=0.45).contains(&(up / moves)), "up {}", up / moves);
        assert!((0.1..=0.35).contains(&(kicks / hits)), "kicks {}", kicks / hits);
        assert!(under / kicks < 0.5, "kicks under the hands {}", under / kicks);
        assert!((0.2..=0.45).contains(&(fancy / beats)), "off the 16ths {}", fancy / beats);
    }

    /// The same in whole songs, where most fills are short and lead into
    /// something bigger or smaller.
    #[test]
    fn fills_in_songs_turn_back_up_too() {
        let drum = |p: Piece| [Piece::Snare, Piece::TomHigh, Piece::TomMid, Piece::TomFloor].iter().position(|x| *x == p);
        let (mut moves, mut up) = (0.0f32, 0.0f32);
        for st in STYLES {
            for seed in 0..12 {
                let mut secs = song(st, |p| p.toms = Part { on: true, var: 1 });
                secs.iter_mut().for_each(|s| s.seed += 100 * seed);
                let evs = render_song(st, &secs);
                for bar in [7u32, 15] {
                    let (a, b) = (bar * 1920 + 930, bar * 1920 + 1900);
                    let d: Vec<usize> = evs.iter().filter(|e| e.tick >= a && e.tick < b).filter_map(|e| drum(e.piece)).collect();
                    for w in d.windows(2).filter(|w| w[0] != w[1]) {
                        moves += 1.0;
                        up += (w[1] < w[0]) as u8 as f32;
                    }
                }
            }
        }
        println!("in songs: up {:.2}", up / moves);
        assert!((0.22..=0.45).contains(&(up / moves)), "up {}", up / moves);
    }

    /// No drummer plays faster than two hands can.
    #[test]
    fn fills_can_be_played() {
        for tempo in [70.0f32, 120.0, 180.0, 240.0] {
            for f in fills(Some(tempo), |p| (p.complexity, p.fill_complexity) = (1.0, 1.0)) {
                let mut t: Vec<f32> = f.iter().filter(|h| h.2.is_some()).map(|h| (h.0 as f32 * 120.0 + h.1 as f32) / 480.0 * 60.0 / tempo).collect();
                t.dedup(); // two drums at once
                for w in t.windows(2) {
                    assert!(w[1] - w[0] > 0.95 / hands::FASTEST.max(tempo / 15.0), "{} s apart at {tempo}", w[1] - w[0]);
                }
            }
        }
    }

    #[test]
    fn fill_controls_still_work() {
        let len = |f: &dyn Fn(&mut Perf)| fills(Some(100.0), f).iter().map(|x| x.len()).sum::<usize>();
        assert!(len(&|p| p.fill_complexity = 1.0) > len(&|p| p.fill_complexity = 0.0) * 5 / 4);
        assert!(fills(None, |p| p.toms.on = false).iter().flatten().all(|h| h.2.unwrap_or(0) == 0), "toms are off");
    }
}
