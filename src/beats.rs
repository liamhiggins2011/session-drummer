//! Each drummer's own two-bar beats, from 0.12.
//!
//! The one-bar kicks in `STYLES` are so alike that drummers of different
//! styles often play the same beat: 0.83 alike on average, where real drummers
//! playing rock measure 0.67 (Groove MIDI Dataset, tools/gmd_fills.py's
//! source). A real beat is usually a two-bar figure, asked and answered. These
//! are written for each drummer, simple to busy, and are used in 4/4 when
//! `Perf::new_hands` is on. Other meters keep the one-bar patterns.

/// 16th steps of the kick over two bars (0..32), for Kick & Snare 1 to 5.
type Kicks = [&'static [u8]; 5];
/// The same for snare backbeats, where a drummer's differ from `STYLES`.
type Snares = [&'static [u8]; 5];

const BEATS: &[(&str, Kicks, Option<Snares>)] = &[
    ("Mason", [&[0, 8, 16, 24], &[0, 8, 10, 16, 24, 26], &[0, 7, 8, 16, 23, 24, 26], &[0, 8, 10, 16, 19, 24, 26], &[0, 3, 8, 10, 16, 22, 24, 26, 30]], None),
    ("Theo", [&[0, 10, 16, 26], &[0, 6, 10, 16, 18, 26], &[0, 2, 6, 10, 16, 18, 24, 26], &[0, 2, 6, 8, 10, 14, 16, 18, 22, 26, 30], &[0, 2, 3, 6, 8, 10, 14, 16, 18, 19, 22, 24, 26, 27, 30]], None),
    ("Iris", [&[0, 10, 16, 24], &[0, 6, 10, 16, 22, 24], &[0, 10, 14, 16, 22, 26], &[0, 3, 10, 16, 19, 22, 26], &[0, 3, 6, 10, 13, 16, 22, 26, 29]], None),
    ("Ruth", [&[0, 16, 24], &[0, 8, 16, 23, 24], &[0, 7, 16, 24, 26], &[0, 10, 16, 22, 26], &[0, 7, 10, 16, 19, 26, 30]], None),
    ("Dex", [&[0, 10, 16, 27], &[0, 6, 13, 19, 26], &[0, 3, 10, 18, 23, 26], &[0, 3, 7, 10, 19, 23, 26], &[0, 3, 6, 10, 13, 17, 23, 26, 29]], None),
    ("Nova", [&[0, 4, 8, 12, 16, 20, 24, 28], &[0, 4, 8, 12, 16, 20, 24, 28, 30], &[0, 4, 8, 12, 15, 16, 20, 24, 28], &[0, 4, 7, 8, 12, 16, 20, 23, 24, 28, 30], &[0, 4, 7, 8, 12, 14, 16, 20, 22, 24, 27, 28, 31]], None),
    ("Kito", [&[0, 11, 16, 26], &[0, 7, 11, 16, 18, 26], &[0, 3, 11, 16, 18, 27], &[0, 2, 7, 11, 16, 22, 26, 27], &[0, 2, 7, 10, 11, 16, 19, 23, 27]], None),
    ("Lena", [&[0, 6, 16, 22], &[0, 6, 12, 16, 22, 28], &[0, 6, 8, 14, 16, 22, 24, 30], &[0, 3, 6, 8, 14, 16, 19, 22, 24, 30], &[0, 3, 6, 10, 12, 16, 19, 22, 26, 30]], None),
    ("Rhett", [&[0, 9, 16, 24], &[0, 8, 9, 16, 23, 24], &[0, 7, 9, 10, 16, 24, 25], &[0, 3, 8, 9, 15, 16, 24, 25], &[0, 2, 3, 7, 8, 10, 16, 18, 19, 24, 29, 31]], None),
    ("Wren", [&[0, 16, 22], &[0, 7, 16, 26], &[0, 3, 10, 16, 23, 26], &[0, 3, 6, 10, 16, 19, 22], &[0, 1, 3, 6, 10, 16, 17, 22, 26, 27]], None),
    ("Ivo", [&[0, 2, 8, 16, 18, 24], &[0, 2, 6, 8, 10, 14, 16, 18, 22, 24, 26, 30], &[0, 2, 6, 8, 14, 16, 18, 22, 24, 26, 30], &[0, 2, 6, 7, 8, 10, 14, 16, 18, 22, 24, 26, 30, 31], &[0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30]], None),
    ("Sable", [&[0, 8, 14, 16, 24], &[0, 8, 11, 16, 24, 30], &[0, 5, 8, 11, 16, 24, 27], &[0, 3, 8, 11, 16, 19, 24, 27], &[0, 3, 6, 8, 11, 14, 16, 19, 22, 24, 27, 30]], None),
    ("Dee", [&[0, 6, 10, 16, 22, 26], &[0, 6, 10, 16, 18, 22, 26], &[0, 2, 6, 10, 14, 16, 18, 22, 26, 30], &[0, 1, 2, 6, 8, 9, 10, 14, 16, 17, 18, 22, 24, 25, 26, 30], &[0, 2, 3, 6, 8, 10, 11, 14, 16, 18, 19, 22, 24, 26, 27, 30]], None),
    ("Juno", [&[0, 7, 8, 16, 26], &[0, 8, 14, 16, 26], &[0, 8, 14, 16, 23, 26], &[0, 6, 7, 10, 16, 24, 27], &[0, 3, 7, 10, 14, 16, 22, 23, 26]], None),
    ("Otis", [&[0, 2, 10, 16, 18, 26], &[0, 2, 10, 13, 16, 18, 23, 26], &[0, 2, 6, 10, 13, 16, 19, 26, 29], &[0, 3, 7, 10, 13, 18, 23, 26], &[0, 2, 3, 6, 10, 13, 15, 16, 18, 22, 25, 29, 31]], None),
    ("Della", [&[0, 8, 15, 16, 24], &[0, 3, 8, 16, 19, 24], &[0, 3, 8, 11, 16, 19, 24, 30], &[0, 3, 6, 8, 11, 16, 22, 24, 27], &[0, 3, 6, 8, 11, 14, 16, 19, 22, 24, 27, 29]], None),
    ("Boone", [&[0, 16, 24], &[0, 8, 16, 24, 28], &[0, 8, 12, 16, 24, 30], &[0, 6, 8, 16, 20, 22, 24], &[0, 3, 6, 8, 10, 14, 16, 19, 22, 24, 27, 30]], None),
    ("Kofi", [&[8, 24], &[8, 24, 30], &[8, 11, 24], &[0, 8, 14, 16, 24], &[0, 4, 8, 12, 16, 20, 24, 28]], None),
    ("Ellis", [&[0], &[0, 8, 16, 30], &[0, 10, 22], &[3, 10, 16, 25], &[0, 6, 9, 13, 19, 26, 29]], None),
    ("Julius", [&[0, 2, 8, 16, 24, 26], &[0, 2, 3, 8, 16, 18, 24, 26], &[0, 2, 3, 8, 10, 16, 18, 24, 26, 27], &[0, 2, 3, 8, 10, 14, 16, 18, 19, 24, 26, 27], &[0, 2, 3, 6, 8, 10, 11, 14, 16, 18, 19, 24, 26, 27, 30]], None),
    (
        "Ansel",
        [&[0, 6, 16, 22], &[0, 3, 8, 16, 19, 22], &[0, 6, 10, 16, 22, 24], &[0, 3, 6, 10, 14, 16, 19, 24, 26], &[0, 3, 6, 8, 11, 14, 16, 19, 22, 26, 27, 30]],
        // the toms carry the beat; the snare only answers
        Some([&[12, 28], &[12, 28], &[4, 12, 28], &[4, 7, 12, 20, 28], &[4, 7, 10, 12, 20, 23, 28, 30]]),
    ),
    ("Oliver", [&[0, 7, 8, 16, 24], &[0, 7, 10, 16, 23, 24, 26], &[0, 2, 7, 8, 10, 16, 24, 30], &[0, 3, 6, 8, 10, 11, 14, 16, 23, 24, 26], &[0, 2, 3, 5, 6, 8, 10, 11, 13, 16, 18, 21, 23, 24, 29, 31]], None),
    ("Hollis", [&[0, 10, 16, 22, 24], &[0, 5, 10, 16, 24, 29], &[0, 2, 10, 16, 21, 26], &[0, 6, 8, 14, 18, 22, 26], &[0, 2, 5, 8, 11, 16, 18, 22, 26, 29]], None),
    ("Ezra", [&[0, 6, 16, 27], &[0, 5, 10, 16, 23, 25], &[0, 3, 9, 14, 16, 22, 27], &[0, 2, 5, 9, 14, 17, 22, 25, 29], &[0, 1, 4, 7, 9, 11, 14, 17, 19, 22, 25, 27, 30]], None),
    ("Rufus", [&[0, 6, 8, 16, 24], &[0, 6, 8, 16, 22, 30], &[0, 6, 8, 10, 16, 22, 30], &[0, 2, 8, 14, 16, 22, 24, 26], &[0, 2, 6, 8, 10, 14, 16, 18, 22, 24, 30]], None),
    (
        "Wade",
        [&[0, 8, 16, 24], &[0, 8, 10, 16, 24, 26], &[0, 6, 8, 10, 16, 22, 24, 26], &[0, 2, 8, 10, 14, 16, 18, 24, 26], &[0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30]],
        // the surf beat: bap, ba-bap
        Some([&[4, 12, 20, 28], &[4, 6, 12, 20, 22, 28], &[0, 4, 8, 12, 16, 20, 24, 28], &[4, 6, 12, 14, 20, 22, 28], &[2, 4, 6, 10, 12, 14, 18, 20, 22, 26, 28, 30]]),
    ),
    ("Clay", [&[0, 16, 26], &[0, 9, 16, 24, 27], &[0, 6, 9, 16, 22, 26], &[0, 3, 9, 10, 16, 22, 25, 26], &[0, 2, 3, 6, 9, 10, 16, 18, 19, 25, 26, 29]], None),
    ("Nell", [&[0, 10, 16, 23], &[0, 2, 7, 10, 19, 23, 26], &[0, 2, 10, 11, 18, 23, 27], &[0, 3, 7, 10, 17, 19, 25, 26], &[0, 2, 3, 7, 10, 13, 16, 18, 23, 25, 26, 31]], None),
];

fn written(steps: &[u8], half: usize, hit: u8) -> String {
    (0..16).map(|s| if steps.contains(&((half * 16 + s) as u8)) { hit as char } else { '.' }).collect()
}

/// This drummer's kick and snare for one bar of the two (`half` 0 or 1).
pub fn bar(style: &super::Style, ki: usize, kv: usize, half: usize) -> (String, String) {
    let Some((_, kicks, snares)) = BEATS.iter().find(|b| b.0 == style.drummer) else {
        return (style.kicks[kv].into(), style.snares[ki].into());
    };
    let kick = written(kicks[kv], half, b'x');
    let snare = snares.map_or_else(|| style.snares[ki].to_string(), |s| written(s[ki], half, b'X'));
    (kick, snare)
}

/// Where rock, punk, pop and country drummers most often add a kick to the ones
/// on 1 and 3 (Groove MIDI Dataset: each in about 15 to 30% of bars): the "a" of 1, the
/// "and" of 2, 3 and 4, the "a" of 3, and the backbeats of a four-on-the-floor.
const PICKUPS: u32 = 1 << 3 | 1 << 6 | 1 << 10 | 1 << 11 | 1 << 14 | 1 << 4 | 1 << 12;

/// The kick for one bar of a heard song (bit s = step s). A mix full of
/// guitars and bass says little about where a drummer would put the kick:
/// scored against the real drummers of five songs, copying its bass and
/// accents did worse than simply playing 1, 3 and the "and" of 3. So this
/// plays what drummers play, with the pickups from this drummer's own beat,
/// and gives way where the song is plain about it (`nudge`: [wants, leaves]).
pub fn with_song(style: &super::Style, level: usize, half: usize, nudge: [u16; 2]) -> u32 {
    let own = |half| bar(style, level, level, half).0.bytes().enumerate().filter(|(_, c)| *c != b'.').map(|(s, _)| 1u32 << s).sum::<u32>();
    // a one-drop has no kick on 1, and shouldn't get one
    let one = (own(0) | own(1)) & 1;
    let habit = one | 1 << 8 | own(half) & PICKUPS;
    (habit | nudge[0] as u32) & !(nudge[1] as u32)
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;

    #[test]
    fn everyone_has_five_beats_simple_to_busy() {
        for st in STYLES {
            let (_, k, _) = BEATS.iter().find(|b| b.0 == st.drummer).expect(st.drummer);
            for w in k.windows(2) {
                assert!(w[0] != w[1] && w[0].len() <= w[1].len() + 1, "{}: {w:?}", st.drummer);
            }
            assert!(k.iter().all(|p| p.is_sorted() && p.iter().all(|s| *s < 32)), "{}", st.drummer);
        }
        assert_eq!(BEATS.len(), STYLES.len());
    }

    /// Kick and strong snare hits per 16th over two bars, in a verse and a chorus.
    fn profile(st: &Style, new: bool) -> Vec<f32> {
        let mut out = vec![0.0; 64];
        for (i, seed) in [(0usize, 3u64), (1, 4), (0, 5), (1, 6)] {
            let mut perf = Perf::for_style(st);
            apply_preset(&mut perf, &st.presets[i]);
            perf.hats_fills = new;
            let s = Section { name: "Verse".into(), bars: 8, perf, seed, meter: Meter::Four, edits: Vec::new(), follow: Vec::new(), nudge: Vec::new(), phrase_ends: Vec::new(), level: Vec::new(), rests: Vec::new() };
            for e in render_song(st, &[s]) {
                let step = ((e.tick + 60) / 120) as usize;
                let lane = match e.piece {
                    Piece::Kick => 0,
                    Piece::Snare | Piece::SideStick | Piece::Clap if e.vel >= 55 => 1,
                    _ => continue,
                };
                if step < 7 * 16 {
                    out[lane * 32 + step % 32] += 1.0;
                }
            }
        }
        out
    }

    fn alike(new: bool) -> Vec<(f32, &'static str, &'static str)> {
        let p: Vec<_> = STYLES.iter().map(|s| (s.drummer, profile(s, new))).collect();
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
        let mut out = Vec::new();
        for (i, (a, x)) in p.iter().enumerate() {
            for (b, y) in &p[i + 1..] {
                out.push((dot(x, y) / (dot(x, x) * dot(y, y)).sqrt(), *a, *b));
            }
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        out
    }

    /// Drummers differ about as much as real ones playing one style do
    /// (median 0.67, 1.3% of pairs over 0.95).
    #[test]
    fn drummers_have_their_own_beats() {
        let (old, new) = (alike(false), alike(true));
        println!("alike: before {:.2}, now {:.2}; closest {:.2?}", old[old.len() / 2].0, new[new.len() / 2].0, &new[..14]);
        assert!(new[new.len() / 2].0 < 0.75, "median {}", new[new.len() / 2].0);
        assert!(new[0].0 < 0.96, "{:?}", new[0]);
    }

    /// To a heard song everyone plays 1 and 3 and their own pickups, and does
    /// what the song is plain about.
    #[test]
    fn plays_a_heard_song_like_a_drummer() {
        let st = |n: &str| STYLES.iter().find(|s| s.drummer == n).unwrap();
        assert_eq!(with_song(st("Mason"), 1, 0, [0, 0]), 1 | 1 << 8 | 1 << 10);
        assert_eq!(with_song(st("Mason"), 1, 0, [1 << 7, 1 << 8 | 1 << 10]), 1 | 1 << 7);
        assert_eq!(with_song(st("Kofi"), 0, 0, [0, 0]) & 1, 0, "a one-drop stays a one-drop");
        let parts: std::collections::HashSet<_> = STYLES.iter().map(|s| (with_song(s, 1, 0, [0, 0]), with_song(s, 1, 1, [0, 0]))).collect();
        assert!(parts.len() >= 14, "{} different beats", parts.len());
    }
}
