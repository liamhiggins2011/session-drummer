# Phase 1 design: listen to a file

Status: **shipped in 0.9.0** (design approved 2026-12-20; the user said to carry on past the checkpoint before giving a listening verdict or the answer key, so the 4-of-5 score is still open; results at the end). Brief: `docs/prompts/listen.md`. Background: `docs/research/improvement-ideas.md` §1.1 and §3.

## What the user gets

1. **Listen to a song…** (song bar, standalone app). Pick a WAV, FLAC, AIFF, OGG or MP3: a full mix, a demo without drums, or a bass or guitar stem.
2. A few seconds later the song is rebuilt from what was heard:
   - the tempo, shown as `74.0 bpm (heard)` with **½×** and **2×** buttons in case it locked onto half or double;
   - one section per part (Intro, Verse, Chorus, Bridge, Outro), each with the right number of bars;
   - each section's loudness and complexity, taken from how loud and busy that part is;
   - fills at section changes and phrase ends;
   - optionally, **Follow rhythm**: the kick plays where the bass plays.
3. **The timeline** shows the song's waveform under the sections. Drag any boundary between two sections to fix it; it snaps to bars.
4. **Play with song**: the standalone player plays the song along with the drummer, lined up on the first downbeat, with its own volume slider. This is how the user checks the result by ear.
5. **MIDI export** starts on the song's first downbeat, at the heard tempo, so the file lines up when dropped at the song's first bar in a DAW.

**Scope limit:** Phase 1 handles songs played to a steady tempo, in 4/4 or 3/4. If the tempo drifts more than about 2% (a song played without a click), the app says so and still uses the average tempo. Following tempo changes belongs with Phase 2's host tempo.

## Pipeline

All of it runs on a worker thread. The UI shows progress and can cancel.

| Step | Method | Source |
|---|---|---|
| 1. Decode | Reuse `samples::decode_raw` (symphonia), up to 15 min. Mix to mono and resample to 22,050 Hz. | (existing code) |
| 2. Onsets | STFT (2048-sample window, 512 hop, ≈23 ms) on `realfft`. Log-compressed magnitude, then half-wave-rectified spectral flux in two bands: full range, and low (< 150 Hz) for bass notes. Peaks picked against a moving median plus a threshold. | Bello et al., "A Tutorial on Onset Detection in Music Signals", IEEE TSAP 13(5), 2005, [doi:10.1109/TSA.2005.851998](https://doi.org/10.1109/TSA.2005.851998) |
| 3. Tempo | Autocorrelation of the onset-strength envelope, weighted by a log-Gaussian tempo prior, then refined to 0.1 bpm. | Ellis, "Beat Tracking by Dynamic Programming", JNMR 36(1), 2007, [doi:10.1080/09298210701653344](https://doi.org/10.1080/09298210701653344) |
| 4. Beats | Ellis's dynamic-programming beat tracker (onset strength plus a "tightness" penalty for straying from the tempo). Its spread gives the tempo-drift warning. | Ellis 2007 (above) |
| 5. Metre and downbeat | For each beat, low-band onset strength plus harmonic change (chroma distance from the previous beat). Score 3 vs 4 beats per bar and each phase, and take the best. | Chroma: Müller, *Fundamentals of Music Processing*, 2nd ed., Springer 2021, ch. 3, [doi:10.1007/978-3-030-69808-9](https://doi.org/10.1007/978-3-030-69808-9) |
| 6. Sections | One feature vector per bar (12 chroma + 20 log-mel band energies + RMS), then a bar-by-bar self-similarity matrix. Boundaries are peaks of a Foote checkerboard novelty curve, preferring lengths of 4 and 8 bars. | Foote, "Automatic Audio Segmentation Using a Measure of Audio Novelty", ICME 2000, [doi:10.1109/ICME.2000.869637](https://doi.org/10.1109/ICME.2000.869637) |
| 7. Labels | Group segments by similarity. The loudest repeated group is Chorus, the other repeated group is Verse, a one-off in the middle is Bridge, and the ends are Intro and Outro. | Serrà et al., "Unsupervised Music Structure Annotation by Time Series Structure Features and Segment Similarity", IEEE TMM 16(5), 2014, [doi:10.1109/TMM.2014.2310701](https://doi.org/10.1109/TMM.2014.2310701) |
| 8. Energy | Per section: mean RMS, normalised across the song, mapped to loudness 0.25–0.9. Onset density mapped to complexity. | (own heuristic) |
| 9. Follow mask | Per bar: low-band onsets quantised to the bar's step grid, keeping only clear ones (strength above that bar's median). | Bello 2005 (as step 2) |
| 10. Phrase fills | Weaker novelty peaks inside a section mark phrase ends. The drummer fills there instead of on its fixed every-4-bars chance. | Foote 2000 (as step 6) |

The performance target of under ~10 s for 4 minutes looks easy: about 10,000 FFT frames of 2048 points, plus a self-similarity matrix of at most a few hundred bars squared.

## Crates

| Crate | Licence | Why |
|---|---|---|
| `realfft` 3.5.1 (pulls in `rustfft`) | MIT; `rustfft` MIT OR Apache-2.0 | STFT |
| `symphonia` | MPL-2.0 (already a dependency) | decoding |

Nothing else: no ML model, no Python. If the dynamic-programming tracker can't meet the ±1 bpm or downbeat targets, the fallback is the `beat-this` crate (MIT, bundled ONNX model), after vetting it and the training-data caveat in research §3.3. If that happens I'll stop and ask first.

## Data added

```rust
// groove.rs
struct Section {
    // ...existing fields...
    /// Bass onsets heard in each bar: bit s = step s (meters up to 32 steps).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub follow: Vec<u32>,
    /// Bars (within the section) the song's phrases end on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phrase_ends: Vec<u32>,
}
struct Perf {
    // ...existing fields...
    #[serde(default)]
    pub follow_rhythm: bool, // kick takes its placements from `follow`
}

// listen.rs
pub struct Heard {               // the analysis result, saved with the song
    pub source: PathBuf,
    pub tempo: f32,
    pub drift: f32,              // spread of beat lengths, for the warning
    pub meter: Meter,            // Three or Four
    pub first_downbeat: f64,     // seconds into the file
    pub beats: Vec<f64>,         // seconds
    pub peaks: Vec<(f32, f32)>,  // waveform overview for the timeline
    pub sections: Vec<HeardSection>, // bars, label, energy, density, follow, phrase_ends
}
```

The song audio itself lives in `Shared` as an `Arc` with a start offset, so the audio thread only reads a buffer that's already loaded.

## Files

| File | Change |
|---|---|
| `Cargo.toml` | add `realfft` |
| `src/listen/mod.rs` *(new)* | `analyse(path, progress) -> Heard`, `Heard -> Vec<Section>` |
| `src/listen/onset.rs` *(new)* | STFT, band flux, peak picking |
| `src/listen/beat.rs` *(new)* | tempo, DP beat tracking, metre and downbeat |
| `src/listen/structure.rs` *(new)* | bar features, self-similarity, novelty, labels |
| `src/samples.rs` | expose a full-length decode |
| `src/groove.rs` | `follow`, `phrase_ends`, `follow_rhythm`; use them in `groove_bar` and the fill decision in `render_song_at` |
| `src/player.rs` | mix the song in (Play with song, volume, offset) |
| `src/ui.rs` | Listen button and progress, heard-tempo readout with ½×/2×, waveform strip, draggable boundaries, Follow rhythm toggle |
| `src/midifile.rs` / `ui.rs` export | MIDI starts at the first downbeat, at the heard tempo |
| `src/main.rs` | `--analyse <file>` prints the analysis as JSON (evaluation harness); `SESSION_DRUMMER_LISTEN=<file>` for screenshots |
| `tools/eval-listen.py` *(new)* | compare `--analyse` output with `docs/design/listen-truth.json` |
| `README.md`, `CHANGELOG.md`, `THIRD_PARTY_NOTICES.md` | document it; add the realfft/rustfft licences |

## Tests

- **Synthetic audio with known answers** (generated in the tests, no files):
  - clicks at 70, 96, 120 and 174 bpm with accented downbeats;
  - 3/4 vs 4/4;
  - a "song" of blocks with different timbre and loudness (noise vs. chords, 8 + 8 + 4 bars).

  These check onset precision and recall (±1 frame), tempo (±0.5 bpm), downbeat phase, and boundaries (±1 bar).
- **Follow mask:** a bass line placed at known 16ths comes back as the right bits, and `follow_rhythm` puts kicks on exactly those steps.
- **Old songs:** 0.8.0 songs load without the new fields.
- **Real songs:** the evaluation harness checks the 5 songs below.

## Evaluation songs: needs you

The "done when" target needs 5 songs with known tempo and song form. Candidates found on this machine:

| Song | File | Tempo truth | Form truth |
|---|---|---|---|
| OLD SONG V4 | `~/Downloads/OLD SONG_V4.wav` (+ stems, incl. a metronome stem) | 74 bpm (the metronome stem gives every beat) | **need from you** |
| You Win Some You Lose More | `~/Downloads/You Win Some You Lose More MASTER_v1.wav` | **need** | **need** |
| Donny | `~/Donny/export/Donny.wav` | from the Ardour session? | **need** |
| Lemonade | `~/Downloads/Lemonade_Master C.wav` | **need** | **need** |
| one more of your choice | | | |

For each one: the tempo, and the sections in order with their bar counts (for example "Intro 4, Verse 8, Chorus 8, …") or their start times. I'll test against the mixes and, for OLD SONG, against the bass stem too.

## Checkpoint at the end of Phase 1

You get:
- the evaluation numbers;
- MIDI files for 3 of the songs, with notes on what the drummer did in each;
- the app, built so you can drop a song in and play along.

Phase 2 starts only after you've listened and said yes.

## Results (2026-12-20)

**Built as designed**, with these changes found while building:

- **Latency:** onsets are reported 69 ms early (a hit registers once it enters the 93 ms window). This is `listen::LATENCY`, checked by `latency_is_calibrated`.
- **Smoothing:** the onset envelope is smoothed before autocorrelation, as Ellis does. Without it, 120 bpm was heard as 80, because its period falls half a frame between two lags.
- **Boundaries:** these use the 4- and 8-bar novelty. The 2-bar scale only marks phrase ends. A boundary must be a peak of the curve. Sections longer than 16 bars cost a little extra. Neighbouring parts that sound the same are merged, and the join becomes a phrase end.
- **Octave ambiguity:** when double or half the tempo scores at least 80% as well, `Heard::alt_tempo` is set and the app offers "or N bpm?".
- **New tools:** `--play-along` writes the song with the drummer mixed in, for listening. The screenshot fallback renderer now honours the `SESSION_DRUMMER_*` hooks.

**Against the targets:**

| Target | Result |
|---|---|
| Analysis under ~10 s for a 4-minute song | **0.4–1.0 s** for the 2.5–4.5 minute test songs |
| Unit tests on synthetic audio | **Pass.** Covers onsets (±1 frame), bass band, tempo (±0.5 bpm at 72/96/120/150), beat placement (±30 ms), metre and downbeat in 4/4 and 3/4, a 6-part song (boundaries exact, names right, chorus louder), a steady song staying in one piece, the follow mask, and old songs loading. 48 tests in all. |
| Beat grid vs. ground truth | OLD SONG's metronome stem: 74.11 bpm, first downbeat 1.067 s. The mix forced to 74: 74.02 bpm, 1.044 s (within one frame). Mixing the drums in leaves the heard grid unchanged on both songs checked, so the drummer is locked to the song. |
| Tempo ±1 bpm, boundaries ±1 bar on 4 of 5 songs | **Not scored yet:** needs the answer key in `docs/design/listen-truth.json`. OLD SONG (the one known tempo) is heard at 148.2, an octave error, but the app flags it as ambiguous and offers "or 74 bpm?". |
| MIDI for 3 real songs, with notes; the user's verdict | Written to `~/Music/Session Drummer demos/listen-phase1/`: Lemonade (Hollis, own kick and following the bass), OLD SONG at 74 (Rhett), Donny (Wren). Each comes with a WAV mix, a MIDI file and a notes file. **Waiting for the user's verdict.** |

**Known weak spots:**
- **Section labels:** names are guesses. On loud, dense masters (Donny, You Win Some) most parts sound alike and come out as "Verse".
- **Odd lengths:** some boundaries land at odd lengths, such as 13 or 17 bars.
- **Quiet endings:** Donny's last minute is quiet and gets a very soft drummer.

Tuning these needs the answer key.
