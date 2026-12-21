# Session Drummer: make the drummer listen

You're working on Session Drummer (repo: `~/Documents/Craft Anything/make-a-clone-of-the/app`), a Rust/egui virtual drummer that ships as a standalone app plus VST3/CLAP/AU plug-ins, at v0.8.0. Today it plays *along* with a song without hearing it: the user lays out sections, tempo and loudness by hand. Your goal is to make it **listen**. Drop in a mix or a stem and the drummer works out the tempo, bars, sections and energy of the song. Then it plays to it, with the kick locked to the bass and fills where the song turns a corner. It should feel like a bandmate who heard the demo once.

Start by reading `README.md`, `CHANGELOG.md` and `docs/research/improvement-ideas.md` (sections 1.1 and 3 cover listening). Then read `src/groove.rs` (`Perf`, `Section`, `render_song_at`, `groove_bar`) and `src/ui.rs` closely enough to explain how a section becomes notes.

## Ground rules

- The licence is GPL-3.0. GPL dependencies are fine. Ship only models and data you can redistribute: check every licence at its source, and record each one in `THIRD_PARTY_NOTICES.md`.
- Analysis runs offline, in Rust, inside the app. Nothing is uploaded and there's no Python at runtime.
- The audio thread stays real-time safe. Heavy analysis runs on a worker thread, and the audio thread reads finished results.
- Every new `Perf`/`Section` field gets a serde default, so 0.8.0 songs and DAW projects load unchanged. Add a test that proves it, like `old_songs_load_without_the_new_settings`.
- The drummer's patterns stay its own. Listening changes *which* pattern, *where* fills land and *how hard* it plays. It never transcribes a recording.

## Phases

Build one phase per session. Each phase ends at a **checkpoint**: stop there and give the user something to listen to. The user judges by ear, and only their approval opens the next phase.

### Phase 1: Listen to a file (standalone app)
"Listen to a song…" takes a WAV/FLAC/MP3 (a full mix, or a bass/guitar stem) and builds the song from it:
1. **Tempo and downbeats:** find the bpm and the bar grid.
2. **Sections:** use self-similarity to find where verse, chorus and bridge change. Create one `Section` per part, with its bar count.
3. **Energy:** set each section's loudness and complexity from its measured energy, so quiet verses stay quiet and the last chorus is biggest.
4. **Follow rhythm:** add a per-section onset mask (`follow` in research section 1.1). When it's on, the kick takes its placements from the stem's onsets, like Logic's "Follow Rhythm Of".
5. **Fills:** place them on detected section boundaries and phrase ends.

Show the result on the timeline as a waveform under the sections, and let the user drag any boundary the analysis got wrong.

**Done when:**
- Analysis finishes in under ~10 s for a 4-minute song.
- On 5 songs with known bpm and form, tempo is within ±1 bpm, and section boundaries land within one bar of the truth on at least 4 of the 5.
- Unit tests cover onset detection, tempo and segmentation on synthetic audio with known answers.
- You've exported MIDI for 3 real songs, written down what the drummer did on each, and the user has listened and given a verdict.

### Phase 2: Listen live (plug-ins)
A sidechain input on the instrument and FX plug-ins. On the first pass through the song the drummer learns it (analysis keyed to host song position, cached in plug-in state). From then on it plays to what it learned. Keep the C0–B0 section cue notes working on top.

**Done when:**
- `clap-validator` and pluginval pass in CI.
- The macOS CI run passes, including auval.
- The learned map survives saving and reloading the DAW project.
- The user has tried it in REAPER and listened.

### Phase 3: Fills and grooves that answer the song
Use the analysis to drive the performance:
- **Crash on real accents:** hit the crash where the band hits together.
- **Drop out with the band:** play a stop where the band stops.
- **Lift into a chorus:** build fills when the energy rises into a chorus.
- **Thin out:** play less when the vocals or guitar get busy (density from the analysis).

Each of these is an `Auto` option next to the existing manual control, so the user's hand edits always win.

**Done when:**
- Every Auto behaviour has a test on synthetic audio.
- An A/B against v0.8.0 on 3 songs: the user listens blind and picks the version they prefer.

## How to work

- **Starting a phase:** write a short design note at `docs/design/phase-N.md` and agree it with the user before writing code. It covers:
  - the algorithms, each with a citation to its primary source;
  - the crates you'll use, with their licences;
  - the data structures you'll add;
  - the files you'll touch.
- **Testing:** `cargo test --release -p session-drummer` and `cargo build --release -p session_drummer_plugin` stay green after every change.
- **Seeing the UI:** check every screen you change with `session-drummer --screenshot out.png`, using an empty `HOME` for a clean state. Add an env hook like `SESSION_DRUMMER_FIND` for any new window.
- **Shipping:** open one PR per phase, squash-merged, with the new behaviour in `CHANGELOG.md`. A release follows the existing steps:
  - Linux tar.gz from `packaging/install.sh`;
  - Windows zip from `packaging/build-windows.sh`;
  - Mac zip from the `macos.yml` CI artifact.
- **When you're stuck:** if a "done when" target can't be met, report the numbers you got and stop. The user decides whether to adjust the target or the approach.
