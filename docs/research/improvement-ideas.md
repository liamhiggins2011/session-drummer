# Session Drummer: improvement ideas

Research date: 2026-12-20. Baseline: v0.7.0 (`README.md`, `CHANGELOG.md`, `src/groove.rs`, `src/ui.rs`, `plugin/src/lib.rs`). No code was changed.

Effort: **S** = a day or two, **M** = about a week, **L** = several weeks or depends on upstream work.

## Licence first

The task brief describes Session Drummer as "MIT/Apache, never GPL". The repo says otherwise. `LICENSE` is GPL-3.0, `plugin/Cargo.toml` declares `license = "GPL-3.0-or-later"`, and the README's credits say "Session Drummer is licensed GPL-3.0-or-later". The cause is one dependency. `cargo metadata` shows `vst3-sys 0.1.0` (GPLv3) as the only GPL crate in the tree, and it comes in through nih-plug's default `vst3` feature. nih-plug's own README says code using `nih_export_vst3!()` falls under GPLv3 (`vendor/nih_plug/README.md`, around line 229).

That constraint has changed. Steinberg moved the VST 3 SDK to MIT in version 3.8 (October 2025) and dropped the GPLv3 and proprietary options ([Steinberg VST 3 licence page](https://steinbergmedia.github.io/vst3_dev_portal/pages/VST+3+Licensing/VST3+License); [press release, 2025-10-29](https://ocl-steinberg-live.steinberg.net/_storage/asset/819253/storage/master/Press%20Release%20-%202025-10-29%20-%20VST%203.8%20-%20EN.pdf)). If you want a permissive licence, there are two routes:

- **Route A (M):** build nih-plug without the `vst3` feature, so it exports CLAP only, then produce the VST3 with [clap-wrapper](https://github.com/free-audio/clap-wrapper) (MIT). `packaging/au/CMakeLists.txt` already pulls in clap-wrapper for the AU build, so most of the plumbing exists.
- **Route B (L):** port the VST3 export to the [`vst3` crate](https://github.com/coupler-rs/vst3-rs) (MIT OR Apache-2.0). That means writing a VST3 wrapper.

Either route also needs agreement from every copyright holder. The Salamander samples stay CC BY-SA 3.0 as a separate asset, which doesn't stop the code being permissive. In this document, "licence-clean" means compatible with the current GPL-3.0 and, where it matters, with a future MIT/Apache relicence.

## Summary: top recommendations, ranked by user impact against effort

1. **Tap-to-find / pattern search (S):** tap or paint a kick and snare rhythm and get the closest drummer, variation and preset. The patterns in `groove.rs` are already strings, so matching is cheap. EZdrummer (Tap2Find) and Addictive Drums 2 (Grid Search) both have this.
2. **Small Logic-parity controls (S):** a separate Fill Complexity knob, an 8th/16th swing switch per section, locks that keep settings when you change drummer or preset, copy/paste of section settings, and automatic half/double time. All of these are documented Logic Drummer controls.
3. **Follow the song (M for audio files, L for live sidechain):** analyse a bass or guitar track (dropped file or plug-in sidechain), detect onsets, and let the kick and snare follow them. This is the closest open equivalent of Logic's "Follow Rhythm Of", EZdrummer's Bandmate and SSD 5.5's Groove AI. It can be done with a spectral-flux onset detector on `realfft` (MIT), with no GPL code.
4. **Drag MIDI straight out of the window (M in the standalone app, L in the plug-in):** AD2, SSD 5.5 and Superior Drummer 3 all support it. In the standalone app the `drag` crate (MIT/Apache) covers macOS and Windows. In the plug-in it is blocked on baseview, where the drag-source PR is still open.
5. **Fill the sample gaps with CC0 recordings (S–M):** the built-in kit has no recorded tambourine, shaker, conga, clap, mid tom, China or splash. VCSL (CC0) has most of the percussion. Karoryfer's Swirly Drums (CC0) is a full brush kit and would allow brush drummers, which Logic has (Brush Sweep / Brush Taps).
6. **Better host integration (S–M):** CLAP note names so the host's piano roll labels C0–B0 with the section names, plus a few host-automatable performance macros (complexity, loudness, fills) exposed as CLAP remote-control pages. nih-plug supports remote controls today. Note names need a small patch to the vendored nih-plug.
7. **Feel refinements backed by research (S each):** extract a user "pocket" from any MIDI file (like Ableton's Extract Groove) into the same structure as `pocket.rs`, measure per-drummer pockets from GMD as well as per-genre ones, and make the slow timing drift long-range correlated (1/f). Also calibrate Humanize so its middle sits at measured human magnitudes, because exaggerated microtiming lowers groove ratings.
8. **Velocity/articulation grid editing (M):** more than 3 hit levels, 32nd and triplet resolution, and per-cell articulation (rimshot, sidestick, half-open hat). EZdrummer 3 and Superior Drummer 3 both highlight this.

---

## 1. Features competitors document that Session Drummer lacks

What Session Drummer already covers, so these aren't repeated below: XY complexity/loudness, fills and swing knobs, per-piece pattern variations, push/pull, ghost notes, humanize, "New take" (the equivalent of Logic's Regenerate), song sections with fills/crashes/count-in/stops, hand-edited 16th grid with 3 levels, drum maps, multi-out, section cue notes, MIDI export and the MIDI FX variant.

### 1.1 Follow the rhythm of another track or the song

- **What:** the kick and snare lock to the rhythm of a bass or guitar part.
- **Who does it:**
  - Logic Drummer: in the Kick and Snare Patterns dialog, "Under Follow Rhythm Of, choose a track from the Track pop-up menu", and there is also a Chords switch ([Apple: Follow rhythm of chords and other tracks](https://support.apple.com/guide/logicpro/follow-rhythm-of-chords-and-other-tracks-lgcpca8dca3d/mac)).
  - EZdrummer 3 Bandmate: "Just drag and drop your audio or MIDI and the Bandmate will come up with a suggestion on the fly" ([Toontrack EZdrummer 3 product page](https://www.toontrack.com/product/ezdrummer-3/)).
  - SSD 5.5 Groove AI: "analyzes your song, finds key transients" and takes dragged-in audio ([Steven Slate Drums SSD 5.5](https://stevenslatedrums.com/ssd5/)).
- **Fit:** see section 3 for the analysis. In the engine, add a per-section `follow: Option<Vec<u16>>` (a 16th-step onset mask per bar) to `Section` in `groove.rs`. In `groove_bar`, kick (and optionally snare-ghost) hits are then taken from the mask instead of `style.kicks[ki]`. This mirrors Logic, where following replaces the Kick & Snare variation slider ([Logic 10.2.1 help](https://help.apple.com/logicpro/mac/10.2.1/en.lproj/lgcp45310225.html)).
- **Licence:** your own code plus permissive crates. See section 3.
- **Effort:** M for MIDI and audio-file input; L for live sidechain.

### 1.2 Find a groove by tapping or painting it

- **Who does it:**
  - EZdrummer 3 Tap2Find: "Use the Tap2Find feature and let EZdrummer 3 list its best matches" ([Toontrack](https://www.toontrack.com/product/ezdrummer-3/)).
  - Addictive Drums 2 Grid Search: "The grid represents 1 bar of 16th notes — just 'paint' in the drum hits you'd like to search for". It also has a "Similar" button and a Replace mode that forces the painted lane onto the playing beat ([AD2 manual, Oct 2024, pp. 35–36](https://assets.xlnaudio.com/documents/addictive-drums-manual.pdf)).
- **Fit:** each `Style` holds `kicks`, `snares` and `hats` as five pattern strings (`groove.rs`, `struct Style`). Scoring a tapped 16-step kick/snare onset vector against all 28 drummers × 5 variations is a nested loop over string characters, for example with a weighted Hamming distance that rewards matching backbeats. Put a "Tap" pad in `ui.rs` `library()`: tap on the space bar or a key, quantise against the host or app tempo, and show the top 5 matches as clickable rows that call `set_style` and set the `kick_snare.var`. AD2's Replace mode maps onto the existing `HitEdit` overrides (paint a kick lane once and apply it to every bar of the section).
- **Licence:** none needed.
- **Effort:** S.

### 1.3 Separate fill complexity, 8th/16th swing, locks and copy/paste

These are documented Logic Session Player controls ([Apple: Edit a Session Player performance](https://support.apple.com/guide/logicpro/edit-a-session-player-performance-lgcp74b34026/mac)):

| Logic control (quoted) | Session Drummer today | Where it would go |
|---|---|---|
| Fill Amount **and** Fill Complexity knobs ("To decrease or increase the complexity of the fills") | one `fills` value. `fill_bar` derives busyness from `complexity` and `style.fill_busy` | add `Perf.fill_complexity`. Use it in `fill_bar` where `busy` is computed |
| Swing "8th or 16th button" | `style.swing16` fixed per drummer | move to `Perf`, defaulting from the style |
| Locks next to Fill and Swing, and "Keep Settings when Changing Style" | `set_style` resets `Perf` from the style | lock flags in `App`; `set_style` and `apply_preset` skip locked fields |
| Preset pop-up Copy / Paste between regions | only "Apply this section's settings to every section" | Copy/Paste buttons on the timeline in `ui.rs::timeline()` |
| Tempo pop-up with Automatic, which plays "in half-time or double-time when the project tempo differs greatly from the default tempo of the style" | `TimeFeel::{Half,Normal,Double}` chosen by hand | add an `Auto` variant that resolves from `style.tempo` against the host tempo in `render_song_at` |

- **Licence:** none.
- **Effort:** S overall.

### 1.4 Drag MIDI (and audio) out of the window

- **Who does it:**
  - Addictive Drums 2: "just drag'n'drop the file directly into your song/arrangement" (manual p. 34). Its Audio Recorder also lets you drag the last 15 s out as audio, creating the file only when the drag starts (p. 41) ([AD2 manual](https://assets.xlnaudio.com/documents/addictive-drums-manual.pdf)).
  - SSD 5.5's MIDI library supports "Drag & Drop" ([SSD5](https://stevenslatedrums.com/ssd5/)).
  - Superior Drummer 3 supports drag-and-drop MIDI export with the caveat that it "may not work in every host" ([Toontrack SD3](https://www.toontrack.com/product/superior-drummer-3/)). EZdrummer 3 has the same footnote ([Toontrack EZD3](https://www.toontrack.com/product/ezdrummer-3/)).
- **Fit:** `midifile.rs` already writes the file, and `ui.rs::daw_bar()` has the buttons. Add a drag handle that writes the section to a temp `.mid` and starts an OS drag.
  - **Standalone (eframe/winit):** the [`drag` crate](https://github.com/crabnebula-dev/drag-rs) (Apache-2.0 OR MIT) starts a file drag on macOS and Windows. On Linux it needs a GTK window, and its README says "winit currently cannot leverage this crate on Linux yet".
  - **Plug-in (nih_plug_egui → baseview):** baseview has no drag-source support. [PR #257 "Initiate Drag events"](https://github.com/RustAudio/baseview/pull/257) (Windows/macOS) has been open since 2026-05-23. [Issue #348](https://github.com/RustAudio/baseview/issues/348) says starting a DnD operation is unsupported and that fixing it properly needs breaking API changes. Doing this now means carrying a baseview fork next to the already vendored `nih_plug_egui`.
- **Licence:** `drag` and baseview are permissive.
- **Effort:** M for the standalone app on macOS/Windows; L for the plug-in.

### 1.5 Brush playing

- **Who does it:** Logic's brush Drummers have "Brush Sweep is a swirling, sweeping brush technique… Brush Taps is a gentle, tapping snare brush technique" ([Apple: Edit a Drummer performance](https://support.apple.com/guide/logicpro/edit-a-drummer-performance-lgcp08ff7ac2/mac)).
- **Fit:** this needs samples (Swirly Drums, see section 5), new `Piece` variants (`BrushSweep`/`BrushTap`, possibly a sustained stir) and a jazz/ballad brush style in `groove.rs`. Sweeps are long gestures rather than hits, so they need a "start + length" event, not a one-shot.
- **Licence:** Swirly Drums is CC0.
- **Effort:** M–L.

### 1.6 Richer grid editing

- **Who does it:**
  - EZdrummer 3 lists "MIDI grid editor", "Quantize MIDI grooves", "Swing quantize MIDI grooves" and "Advanced MIDI editing (nudge, random, ect)" ([Toontrack EZD3](https://www.toontrack.com/product/ezdrummer-3/)). A Toontrack forum answer points to the Grid Editor Resolution menu for a 1/16 triplet grid ([Toontrack forum, unverified as a statement of the manual](https://www.toontrack.com/forums/topic/exd3-bandmate-confusion/)).
  - Superior Drummer 3's Grid Editor has articulation drop-downs and several ways to manipulate velocity ([Toontrack SD3](https://www.toontrack.com/product/superior-drummer-3/)).
  - Logic's custom patterns can be longer than one bar, with pages and Copy/Paste Page ([Apple: Create a custom pattern](https://support.apple.com/guide/logicpro/create-a-custom-pattern-lgcp53c6779f/mac)).
- **Fit:** `HitEdit { bar, step, row, level }` only has 3 levels on a 16th grid (`PATTERN_ROWS`, `edit_vel`).
  - Turn `level` into a velocity (drag up/down on a cell).
  - Add an optional `sub: u8` (32nd or triplet offset) and an `art: Option<Piece>` (rimshot, sidestick, half-open), and draw sub-cells in `pattern_view`.
  - Copy/paste bar is a small extra.
- **Licence:** none.
- **Effort:** M.

### 1.7 Audio-to-MIDI (drum transcription)

- **Who does it:**
  - Superior Drummer 3 Tracker: "Drop your files and Tracker will convert them to MIDI", using supervised machine learning ([Toontrack SD3](https://www.toontrack.com/product/superior-drummer-3/)). EZdrummer 3's comparison table also lists "Audio to MIDI conversion (Tracker)", but the table's per-product checkmarks didn't survive the fetch, so whether it applies to EZD3 is unverified.
  - Ableton Live's Convert Drums to New MIDI Track "attempts to identify kick, snare and hihat sounds" and "works best with unaccompanied drum breaks" ([Ableton Live 12 manual, ch. 13](https://www.ableton.com/en/live-manual/12/converting-audio-to-midi/)).
- **Fit:** low priority for a drummer generator. Its main use here would be "play like this recorded loop", which section 2.3 (groove templates) covers more cheaply. E-GMD (444 h, 43 kits, CC BY 4.0) is the obvious permissively licensed training set if this is ever built ([Magenta E-GMD](https://magenta.tensorflow.org/datasets/e-gmd)).
- **Effort:** L.

### 1.8 Beat transform controls

- **Who does it:** AD2's Beat Transformer has velocity Range (compress/expand/shift), Accents, Random Timing/Velocity, per-piece level, Mute/Solo, Reassign (for example snare→sidestick), and Speed/Length ([AD2 manual p. 37](https://assets.xlnaudio.com/documents/addictive-drums-manual.pdf)).
- **Fit:** Session Drummer already has most of this (Dynamics, Humanize, per-group mixer, half/double feel). The missing pieces are **per-piece Reassign** (play the snare part on sidestick or the hats on ride, per section) and **per-piece velocity range**. Both are small mappings applied after `two_hands`/`dedupe` in `render_song_at`.
- **Effort:** S.

### 1.9 Smaller items (lower priority)

- **Tempo and time-signature changes inside the song**, and **multiple song versions** (EZD3 table: "Tempo & time signature change on Song Track", "Multiple song track versions" ([Toontrack EZD3](https://www.toontrack.com/product/ezdrummer-3/))). Session Drummer already has a meter per section. A tempo per section, used by the standalone app and by MIDI export, plus named song "versions" in `Saved`, would be S–M.
- **Convert to MIDI region, then replace with the drummer again** (Logic, [Apple](https://support.apple.com/guide/logicpro/convert-session-player-regions-midi-pattern-lgcpcde743bf/mac)). The MIDI FX variant plus recording covers this in Logic. In other hosts, drag-out (1.4) is the answer.
- **E-kit recording into the plug-in** (EZD3: "Record your takes straight into EZdrummer 3" ([Toontrack EZD3](https://www.toontrack.com/product/ezdrummer-3/))). Out of scope for a generator. Skip.

---

## 2. Groove generation and humanisation research

### 2.1 What Session Drummer does now (from `groove.rs`)

- Patterns are hand-written per-drummer strings with 5 variations per limb.
- `groove_bar` adds pickups, ghost notes and kick density from complexity.
- `fill_bar` walks snare→toms using fixed rhythm cells (`CELLS`, `CELLS6`).
- Timing in `render_song_at` has five layers:
  - swing;
  - push;
  - a genre lean;
  - per-genre, per-limb, per-16th offsets and spreads measured from GMD (`pocket.rs`);
  - a per-drummer fixed lean, a slow two-scale drift (`smooth(...,6.0)` + `smooth(...,40.0)`), and per-hit jitter (sum of three uniform hashes × the measured spread).
- Velocity gets the GMD accent shape for the stick hand.

### 2.2 Long-range correlated (1/f) drift

- **Evidence:** Hennig et al. (2011) found long-range correlated fluctuations in drummers' timing, and listeners "strongly preferred" them over uncorrelated humanisation ([PLoS ONE 6(10): e26457, PMC3202537](https://pmc.ncbi.nlm.nih.gov/articles/PMC3202537/)).
- **Fit:** Session Drummer's two smoothed value-noise layers are a coarse approximation. Replacing them with a Voss–McCartney pink-noise sum over octaves of periods (for example 2, 4 … 256 steps) in `smooth()`/the drift line is a few lines. It also keeps determinism, because everything is seeded hashes already.
- **Licence:** original code.
- **Effort:** S.

### 2.3 Calibrate Humanize to measured magnitudes

- **Evidence:**
  - Senn et al. (2016): "groove ratings were high for microtiming magnitudes equal or smaller than those originally performed", and they dropped when exaggerated ([Frontiers in Psychology 7:1487](https://www.frontiersin.org/journals/psychology/articles/10.3389/fpsyg.2016.01487/full)).
  - Davies, Madison, Silva and Gouyon (2013) found that quantized versions of jazz, funk and samba patterns were rated at least as groovy as microtimed ones ([Music Perception 30(5), INESC TEC repository](https://repositorio.inesctec.pt/items/38083482-243e-4090-bfa6-735d148ee1ff)).
- **Fit:** at Humanize = 1.0 the drift term alone can reach about 16 ticks (around 17 ms at 120 bpm), on top of the measured jitter. Make the default and the middle of the slider land on the GMD spread (`pk.sd_ms`), and treat the top of the slider as "sloppy". This is a tuning change in `render_song_at`. Whether 17 ms is audibly too much depends on genre; that is unverified here and needs listening tests.
- **Effort:** S.

### 2.4 Per-drummer pockets and user groove templates

- **Evidence:**
  - GMD has 10 drummers, about 13.6 h, 1,150 MIDI files, 503 beats and 647 fills, and is licensed CC BY 4.0 ([Magenta GMD](https://magenta.tensorflow.org/datasets/groove)).
  - Ableton's Extract Groove: "The timing and volume information from any audio or MIDI clip can be extracted to create a new groove" ([Ableton Live 12 manual, Using Grooves](https://www.ableton.com/en/live-manual/12/using-grooves/)).
- **Fit:**
  - `tools/gmd_pockets.py` currently reduces by genre. Grouping by GMD drummer as well gives 10 real "hands" that could be assigned to roster drummers. Per-drummer IDs come from the dataset's metadata file (field name not checked here: unverified).
  - Separately, "Use feel from MIDI file…" could compute the same `Pocket { off_ms, sd_ms, vel }` table from any user MIDI file (the user's own playing or a purchased groove). It would store it in the song, and `pocket_for` would prefer it. `midifile.rs` would need a reader as well as its writer.
- **Licence:** GMD statistics with attribution (already credited). User files are the user's.
- **Effort:** S (per-drummer), M (user templates).

### 2.5 Fills mined from GMD instead of fixed cells

- **Evidence:** GMD has 647 fill files across genres ([Magenta GMD](https://magenta.tensorflow.org/datasets/groove)). Dahale et al. generate fills with a BERT-style in-filling model on top of a seq2seq groove ([arXiv 2209.00291](https://arxiv.org/abs/2209.00291)). GrooVAE "learns to add or replace the part for one piece of the drum kit" (infilling) ([Magenta GrooVAE](https://magenta.tensorflow.org/groovae)).
- **Fit (cheap path):** extend `gmd_pockets.py` to build per-genre statistics of fill rhythm cells (onset density per beat, limb order, where the fill starts in the bar). `fill_bar` would then sample from those instead of `CELLS`/`CELLS6`.
- **Caveat:** the README says "The grooves are original and weren't copied from any other product". Statistics are fine under CC BY with attribution, but copying fill phrases verbatim would change that claim. Keep it to distributions.
- **Effort:** M.

### 2.6 A learned humanizer (GrooVAE-style)

- **Evidence:** Gillick et al., "Learning to Groove with Inverse Sequence Transformations", ICML 2019. The models are trained to undo quantisation (Humanize) and voice removal ([arXiv 1905.06118](https://arxiv.org/abs/1905.06118)). Tasks shown include Humanize, Tap2Drum ("Drumify"), infilling and groove transfer ([Magenta GrooVAE](https://magenta.tensorflow.org/groovae)).
- **Licence:**
  - [magenta/magenta](https://github.com/magenta/magenta) is Apache-2.0 but **archived**.
  - [magenta-js](https://github.com/magenta/magenta-js) and [magenta-studio](https://github.com/magenta/magenta-studio) are Apache-2.0.
  - GMD is CC BY 4.0.
  - Training your own small model and shipping its weights is licence-clean. The licence of Magenta's pretrained checkpoints wasn't checked: unverified.
  - Inference in Rust could use [tract-onnx](https://github.com/snipsco/tract) or [candle](https://github.com/huggingface/candle) (both MIT OR Apache-2.0).
- **Fit:** it would run in the offline `render_song_at` pass, not in audio callbacks. Expect L effort, and an uncertain gain over the measured-statistics approach in 2.2–2.4. **Tap2Drum is the more interesting part:** it turns the Tap-to-find idea (1.2) into generating a groove from a tapped rhythm.
- **Effort:** L.

---

## 3. Following the user's audio

### 3.1 Where audio can come from

1. **A dropped audio file (standalone and plug-in UI).** `symphonia` is already a dependency and decodes WAV/FLAC/AIFF/OGG/MP3. Analysis runs offline on a worker thread. This matches Bandmate ("drag and drop your audio or MIDI") and SSD 5.5 Groove AI. Effort M.
2. **A dropped or chosen MIDI file (bass part).** Onsets are free. Effort S once 1.1's `follow` mask exists.
3. **A live sidechain in the plug-in.** Add an aux input port to `INSTRUMENT_LAYOUTS` in `plugin/src/lib.rs` (`aux_inputs` is currently empty; nih-plug's `AudioIOLayout` supports `aux_input_ports`, see `vendor/nih_plug`). Because Session Drummer pre-renders the song, the workable model is "listen on one pass, play on the next": store onsets per host bar using `Transport` position, then re-render. Plug-ins can't read the host's track ahead of time, so true look-ahead following isn't possible here. Logic can do it because Drummer is part of the host. Effort L. Host sidechain routing for instruments varies (unverified per host).

### 3.2 Algorithms (all public)

- **Onset detection:** spectral flux with adaptive peak-picking, as surveyed in Bello et al. ([IEEE TSAP 13(5), 2005, doi:10.1109/TSA.2005.851998](https://doi.org/10.1109/TSA.2005.851998)). Implement it on [`realfft`](https://github.com/HEnquist/realfft) (MIT) / [`rustfft`](https://github.com/ejmahler/RustFFT) (MIT OR Apache-2.0). Quantise onsets to the 16th grid (or 12 per bar for compound meters) and keep strong onsets on the downbeat side. That gives the kick mask. A low-pass band (under about 150 Hz) of the same flux gives better bass-note onsets.
- **Tempo and beats (files with no host tempo):** Ellis's dynamic-programming beat tracker ([JNMR 36(1), 2007, doi:10.1080/09298210701653344](https://doi.org/10.1080/09298210701653344); [LabROSA page](https://www.ee.columbia.edu/~dpwe/LabROSA/projects/beattrack/)) is simple and well understood.
- **Downbeats:** Beat This! (Foscarin, Schlüter, Widmer, ISMIR 2024) is a transformer tracker with no DBN post-processing, which helps with metre changes ([arXiv 2407.21658](https://arxiv.org/abs/2407.21658)).

### 3.3 Libraries and licences

| Library | Licence | Notes |
|---|---|---|
| [aubio](https://github.com/aubio/aubio) / [aubio-rs](https://github.com/katyo/aubio-rs) | **GPL-3.0** | Avoid if relicensing |
| [BTrack](https://github.com/adamstark/BTrack) | **GPL-3.0** | Avoid |
| [Essentia](https://github.com/MTG/essentia) | **AGPL-3.0** | Avoid |
| [bliss-audio](https://github.com/Polochon-street/bliss-rs) | **GPL-3.0-only** | Avoid |
| [madmom](https://github.com/CPJKU/madmom) | code BSD-style; **models CC BY-NC-SA 4.0** | The models are non-commercial: don't ship them |
| [Beat This!](https://github.com/CPJKU/beat_this) | MIT (code and weights) | README: "some of the training files are fully copyrighted or under limited Creative Commons licenses, and it is up to the user to assess" |
| [beat-this-rs](https://github.com/danigb/beat-this-rs) (crate `beat-this` 1.1.0) | MIT | Pure-Rust `rten` backend, bundles a small ONNX model. Young third-party port, so vet it before depending on it |
| [beat-track-rs](https://github.com/mcfredrick/beat-track-rs) 0.1.2 | MIT OR Apache-2.0 | Ellis 2007 in Rust. Very young (136 downloads at time of checking) |
| [stratum-dsp](https://github.com/HLLMR-VENTURES/stratum-dsp) 2.2.0 | MIT OR Apache-2.0 | BPM/key/beat grid for DJ software. Not reviewed |
| [BeatNet](https://github.com/mjhydri/BeatNet) / beatnet-rs | CC-BY-4.0 | Streaming beat/downbeat. Attribution needed. Unusual licence for code |
| [librosa](https://github.com/librosa/librosa) | ISC | Python, but a good reference implementation for porting onset/beat code |

**Recommendation:** write the onset detector in-house (about 200 lines on `realfft`), use host tempo when it's available, and only consider `beat-this` for the standalone "drop a song" case.

---

## 4. Plug-in platform gaps

What nih-plug wires up today (from `vendor/nih_plug/src/wrapper/clap/wrapper.rs`): audio-ports, audio-ports-config, gui, latency, note-ports, params, remote-controls, render, state, tail, thread-check and voice-info. Session Drummer exposes only output level and six group levels as host parameters (`plugin/src/lib.rs`, `DrummerParams`), and implements no `remote_controls`.

### 4.1 CLAP note names for the section cue notes (S–M)

[`clap/ext/note-name.h`](https://github.com/free-audio/clap/blob/main/include/clap/ext/note-name.h) lets the plug-in return names per note and tell the host when they change. Session Drummer uses C0–B0 as section cues, and the README has to explain that REAPER and Logic number octaves differently. Returning "C0 → Verse 1" etc. (and GM drum names for pass-through notes) puts the names in the host's piano roll. nih-plug doesn't implement it. Because nih-plug is already vendored, adding the extension to the CLAP wrapper is contained work. Which hosts display CLAP note names is unverified (Bitwig and REAPER are the likely ones).

### 4.2 Automatable performance macros plus remote-control pages (M)

[`remote-controls.h`](https://github.com/free-audio/clap/blob/main/include/clap/ext/remote-controls.h) maps up to 8 params per page to hardware controllers, and nih-plug exposes `ClapPlugin::remote_controls`.

Add a few host params that act as **offsets** on the current section (Complexity, Loudness, Fills, Humanize, Push). That makes them automatable and MIDI-learnable without breaking per-section design. Re-render is already debounced in `ui.rs::sync()`, but the audio thread would need a cheap re-render trigger. Logic's Session Player doesn't offer host automation of these controls either, so this would be a differentiator, not catch-up.

### 4.3 State context, preset discovery, undo, track info (L, low value)

- [`state-context.h`](https://github.com/free-audio/clap/blob/main/include/clap/ext/state-context.h) distinguishes preset, duplicate and project saves. It could let "save as preset" skip the song layout.
- [`preset-discovery.h`](https://github.com/free-audio/clap/blob/main/include/clap/factory/preset-discovery.h) lets the host's browser index presets (factory, user, favourite flags). It could expose the 28 drummers × 6 presets plus user presets.
- The draft [`undo.h`](https://github.com/free-audio/clap/blob/main/include/clap/ext/draft/undo.h) merges plug-in undo into the host history. Session Drummer has its own Ctrl+Z.
- [`track-info.h`](https://github.com/free-audio/clap/blob/main/include/clap/ext/track-info.h) gives the track name and colour.

nih-plug implements none of these, and some are still drafts. They only matter in CLAP hosts that use them.

### 4.4 More formats through clap-wrapper

- [clap-wrapper](https://github.com/free-audio/clap-wrapper) (MIT) now projects a CLAP into VST3, AUv2, **AUv3 (macOS and iOS)**, **AAX** and a standalone.
- **iPad/iOS AUv3** (GarageBand and Logic for iPad) requires the CLAP to be "linked **statically** into the appex" and a GUI supporting `CLAP_WINDOW_API_UIKIT`. That means egui on UIKit inside a plug-in view. Effort L.
- **AAX (Pro Tools):** Avid's AAX SDK licensing is "commercial or open-source". Whether that open-source option is GPL-compatible, or allows an MIT plug-in, is unverified. Forum threads disagree, and Avid's own text wasn't reachable ([Avid developer site](https://developer.avid.com/aax/)). Pro Tools users already have MIDI-file export.

### 4.5 MIDI drag-and-drop

See 1.4. It is blocked on [baseview PR #257](https://github.com/RustAudio/baseview/pull/257) and [issue #348](https://github.com/RustAudio/baseview/issues/348) for the plug-in. [AlexCharlton/midi-m8](https://github.com/AlexCharlton/midi-m8) is cited in that PR as a working example of a Rust plug-in dragging MIDI into a DAW.

---

## 5. Free sample kits with permissive licences

What the built-in kit has (counted from `assets/kit/`, 22 MB): kick, two snares, sidestick, closed/semi/open/foot hats, hi and lo toms (**no mid tom**), two crashes, ride and bell, cowbell. China and splash are derived from the crash (CHANGELOG 0.7.0). Tambourine, shaker, congas and clap have no recordings, so they fall back to the synth kit.

| Kit | Licence | Size | Use for Session Drummer |
|---|---|---|---|
| [VCSL](https://github.com/sgossner/VCSL) (Versilian Community Sample Library) | **CC0-1.0** | large repo; take a subset | Has tambourines, shakers, congas, bongos, cajón, claps, cowbells, woodblock and cabasa (`Idiophones/Struck Idiophones`, `Membranophones/Struck Membranophones`). Trim to a few MB and add to `assets/kit` through `tools/make-builtin-kit.sh`. **S–M** |
| [Swirly Drums](https://github.com/sfzinstruments/karoryfer.swirly-drums) (Karoryfer) | **CC0** (repo `license` file is CC0 1.0) | ~840 MB repo | "A virtual drum kit played with brushes", with snare stirs (user guide v1.100 in the repo). Enables 1.5. Offer as an optional download, or trim into a small built-in brush kit. SFZ, which `kitformats.rs` already reads. **M** |
| [Big Rusty Drums](https://github.com/sfzinstruments/karoryfer.big-rusty-drums), [Unruly Drums](https://github.com/sfzinstruments/karoryfer.unruly-drums), Frankensnare (Karoryfer) | **CC0-1.0** | 2.3 GB / 2 GB / 900 MB ([SFZ Instruments catalog](https://sfzinstruments.github.io/drums)) | Alternative full kits with character (an oversized 80s kit; a kit with snare wires on every drum). Link them from a "Get more kits" menu. Too big to bundle |
| [DRSKit](https://drumgizmo.org/wiki/doku.php?id=kits:drskit), [CrocellKit](https://drumgizmo.org/wiki/doku.php?id=kits:crocellkit), [MuldjordKit](https://drumgizmo.org/wiki/doku.php?id=kits:muldjordkit) | **CC BY 4.0** | DRS 754 MB (SFZ port); Crocell 5.5 GB | Already loadable. Their pages require attribution "in any context in which other credits… are presented" when used in a composition, and Muldjord asks for album credits. Tell users this before they publish |
| [Naked Drums](https://github.com/sfzinstruments/WilkinsonAudio.NakedDrums) (Wilkinson Audio) | **CC BY 4.0** | 1.3 GB | Multi-mic, 10 round-robins, includes China and splashes |
| [SM Drums](https://sfzinstruments.github.io/drums) | Public domain (per catalog) | 2.2+ GB | Licence text not checked at source: unverified |
| Salamander (current) | CC BY-SA 3.0 | ~370 MB original | Keep. Share-alike covers the samples, not the user's music, per the [endolith mirror's notes](https://github.com/endolith/Salamander-Drumkit). That is a secondary source; the original licence text wasn't fetched |

**Recommendation:**

- Bundle a small CC0 percussion set from VCSL so every percussion piece is a recording.
- Fill the mid-tom gap by retuning `hiTom`/`loTom` (Hermite resampling already exists in `samples.rs`), or with VCSL `Tom 1`/`Tom 2`. Those are a different kit, so check that they match.
- Offer Swirly Drums as a one-click download, then write brush styles.

---

## Gaps and things not verified

- **Toontrack manuals are behind a login** ([toontrack.com/manual/ezdrummer-3](https://www.toontrack.com/manual/ezdrummer-3/)), so EZdrummer 3 and Superior Drummer 3 details come from the official product pages, not the manuals. The EZD3 product page's feature-comparison checkmarks didn't come through, so per-product rows such as "Audio to MIDI conversion (Tracker)" are unverified for EZD3.
- **Addictive Drums 2** has no Beat Transformer or Grid Search detail on its product page. Those details come from the official manual PDF (Oct 2024).
- **MT Power Drum Kit's** homepage gives no licence terms beyond "a free drum sampler" ([powerdrumkit.com](https://www.powerdrumkit.com/)). Not a useful comparison beyond its groove library.
- **Not checked at source:** host support for CLAP note names; host sidechain routing for instrument plug-ins; Magenta pretrained-checkpoint licences; AAX SDK licence compatibility; the SM Drums licence; the GMD per-drummer metadata field.
- **Third-party Rust ports:** the crates listed for beat tracking (beat-this-rs, beat-track-rs, stratum-dsp, beatnet-rs) are recent and lightly used. Their licences come from crates.io metadata; their quality wasn't reviewed.

## Sources

Competitors
- Apple, Logic Pro User Guide: [Edit a Drummer performance](https://support.apple.com/guide/logicpro/edit-a-drummer-performance-lgcp08ff7ac2/mac) · [Edit a Session Player performance](https://support.apple.com/guide/logicpro/edit-a-session-player-performance-lgcp74b34026/mac) · [Session Players overview](https://support.apple.com/guide/logicpro/session-players-overview-lgcpbf624405/mac) · [Follow rhythm of chords and other tracks](https://support.apple.com/guide/logicpro/follow-rhythm-of-chords-and-other-tracks-lgcpca8dca3d/mac) · [Create a custom pattern](https://support.apple.com/guide/logicpro/create-a-custom-pattern-lgcp53c6779f/mac) · [Regenerate a performance](https://support.apple.com/guide/logicpro/regenerate-a-session-player-performance-lgcp717c9b17/mac) · [Convert Session Player regions](https://support.apple.com/guide/logicpro/convert-session-player-regions-midi-pattern-lgcpcde743bf/mac) · [Logic 10.2.1 Drummer Editor help](https://help.apple.com/logicpro/mac/10.2.1/en.lproj/lgcp45310225.html)
- Toontrack: [EZdrummer 3 product page](https://www.toontrack.com/product/ezdrummer-3/) · [Superior Drummer 3 product page](https://www.toontrack.com/product/superior-drummer-3/) · [EZdrummer 3 release notes](https://www.toontrack.com/release-notes/ezdrummer-3/) · [Toontrack forum thread on Bandmate](https://www.toontrack.com/forums/topic/exd3-bandmate-confusion/)
- XLN Audio: [Addictive Drums 2 manual (PDF, Oct 28 2024)](https://assets.xlnaudio.com/documents/addictive-drums-manual.pdf) · [AD2 product page](https://www.xlnaudio.com/products/addictive_drums_2)
- Steven Slate Drums: [SSD 5.5](https://stevenslatedrums.com/ssd5/)
- MT Power Drum Kit: [powerdrumkit.com](https://www.powerdrumkit.com/)
- Ableton: [Live 12 manual: Converting Audio to MIDI](https://www.ableton.com/en/live-manual/12/converting-audio-to-midi/) · [Live 12 manual: Using Grooves](https://www.ableton.com/en/live-manual/12/using-grooves/)

Research and datasets
- Gillick, Roberts, Engel, Eck, Bamman, [Learning to Groove with Inverse Sequence Transformations, ICML 2019 (arXiv 1905.06118)](https://arxiv.org/abs/1905.06118)
- Magenta: [GrooVAE](https://magenta.tensorflow.org/groovae) · [Groove MIDI Dataset](https://magenta.tensorflow.org/datasets/groove) · [E-GMD](https://magenta.tensorflow.org/datasets/e-gmd) · [magenta](https://github.com/magenta/magenta) · [magenta-js](https://github.com/magenta/magenta-js) · [magenta-studio](https://github.com/magenta/magenta-studio)
- Hennig et al., [The Nature and Perception of Fluctuations in Human Musical Rhythms, PLoS ONE 2011](https://pmc.ncbi.nlm.nih.gov/articles/PMC3202537/)
- Senn et al., [The Effect of Expert Performance Microtiming on Listeners' Experience of Groove in Swing or Funk Music, Front. Psychol. 2016](https://www.frontiersin.org/journals/psychology/articles/10.3389/fpsyg.2016.01487/full)
- Davies, Madison, Silva, Gouyon, [The Effect of Microtiming Deviations on the Perception of Groove in Short Rhythms, Music Perception 2013](https://repositorio.inesctec.pt/items/38083482-243e-4090-bfa6-735d148ee1ff)
- Dahale et al., [Generating Coherent Drum Accompaniment With Fills And Improvisations (arXiv 2209.00291)](https://arxiv.org/abs/2209.00291)
- Bello et al., [A Tutorial on Onset Detection in Music Signals, IEEE TSAP 2005](https://doi.org/10.1109/TSA.2005.851998)
- Ellis, [Beat Tracking by Dynamic Programming, JNMR 2007](https://doi.org/10.1080/09298210701653344) · [LabROSA project page](https://www.ee.columbia.edu/~dpwe/LabROSA/projects/beattrack/)
- Foscarin, Schlüter, Widmer, [Beat This! (ISMIR 2024, arXiv 2407.21658)](https://arxiv.org/abs/2407.21658)

Libraries and platform
- [CPJKU/beat_this](https://github.com/CPJKU/beat_this) · [danigb/beat-this-rs](https://github.com/danigb/beat-this-rs) · [beat-track-rs](https://github.com/mcfredrick/beat-track-rs) · [stratum-dsp](https://github.com/HLLMR-VENTURES/stratum-dsp) · [BeatNet](https://github.com/mjhydri/BeatNet) · [madmom](https://github.com/CPJKU/madmom) · [aubio](https://github.com/aubio/aubio) · [aubio-rs](https://github.com/katyo/aubio-rs) · [BTrack](https://github.com/adamstark/BTrack) · [Essentia](https://github.com/MTG/essentia) · [bliss-rs](https://github.com/Polochon-street/bliss-rs) · [librosa](https://github.com/librosa/librosa) · [realfft](https://github.com/HEnquist/realfft) · [RustFFT](https://github.com/ejmahler/RustFFT) · [tract](https://github.com/snipsco/tract) · [candle](https://github.com/huggingface/candle)
- CLAP: [free-audio/clap headers](https://github.com/free-audio/clap/tree/main/include/clap) · [clap-wrapper README](https://github.com/free-audio/clap-wrapper)
- [nih-plug](https://github.com/robbert-vdh/nih-plug) · [baseview PR #257](https://github.com/RustAudio/baseview/pull/257) · [baseview issue #348](https://github.com/RustAudio/baseview/issues/348) · [drag-rs](https://github.com/crabnebula-dev/drag-rs) · [midi-m8](https://github.com/AlexCharlton/midi-m8) · [vst3-rs](https://github.com/coupler-rs/vst3-rs)
- Steinberg: [VST 3 licence](https://steinbergmedia.github.io/vst3_dev_portal/pages/VST+3+Licensing/VST3+License) · [VST 3.8 press release](https://ocl-steinberg-live.steinberg.net/_storage/asset/819253/storage/master/Press%20Release%20-%202025-10-29%20-%20VST%203.8%20-%20EN.pdf)
- Avid: [AAX developer page](https://developer.avid.com/aax/)

Sample kits
- [VCSL](https://github.com/sgossner/VCSL) · [SFZ Instruments drum catalog](https://sfzinstruments.github.io/drums) · [Swirly Drums](https://github.com/sfzinstruments/karoryfer.swirly-drums) · [Big Rusty Drums](https://github.com/sfzinstruments/karoryfer.big-rusty-drums) · [Unruly Drums](https://github.com/sfzinstruments/karoryfer.unruly-drums) · [Naked Drums](https://github.com/sfzinstruments/WilkinsonAudio.NakedDrums) · DrumGizmo [DRSKit](https://drumgizmo.org/wiki/doku.php?id=kits:drskit) / [CrocellKit](https://drumgizmo.org/wiki/doku.php?id=kits:crocellkit) / [MuldjordKit](https://drumgizmo.org/wiki/doku.php?id=kits:muldjordkit) · [Salamander mirror (endolith)](https://github.com/endolith/Salamander-Drumkit)
