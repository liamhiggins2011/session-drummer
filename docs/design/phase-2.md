# Phase 2: Listen live (plug-ins)

Status: **built on branch `listen-phase-2` (2026-12-21), checked in REAPER; waiting for the user's listen-through.**

Goal (from `docs/prompts/listen.md`): give the instrument and FX plug-ins a
sidechain input. On the first pass through the song the drummer learns it,
keyed to the host's song position and cached in the plug-in's state. From
then on it plays to what it learned. The C0–B0 section cues keep working on
top.

## The key simplification: the DAW already knows the beat

In a DAW, the tempo, bar lines and song position come from the host. Phase
1's hardest and least reliable part, beat tracking, is therefore not needed.
That includes the 148-vs-74 octave problem.

The plug-in only has to hear, **for each host bar**:
- how loud it is;
- what it sounds like (timbre and harmony, for the form);
- where the bass hits.

The form, the names, the energy and the Follow-rhythm masks then come from
Phase 1's code (`structure.rs`, `to_sections`), fed with bar lines that are
exact.

## How it works

| Step | Thread | What |
|---|---|---|
| 1. Capture | audio (real-time safe) | While the host plays, sidechain audio is mixed to mono and decimated to 22,050 Hz. It is written into a preallocated i16 buffer **at the host's position in seconds**: 10 min ≈ 26 MB, allocated in `initialize`, never in `process`. Looping, or replaying a passage, overwrites it in place, so the buffer always holds the song as last heard. A per-bar "heard" bitmap records coverage. No locks are held in `process`: the buffer is behind an `AtomicBool` handshake, and the analysis copies it out only while the transport is stopped. |
| 2. Tempo map | audio | Each block records the host's tempo and time signature into a small preallocated list of changes. Bar lines are rebuilt from this list, not guessed. |
| 3. Learn | background (`AsyncExecutor::execute_background`) | Runs when the transport **stops** after at least 8 newly heard bars, or on "Learn now". Steps: Phase 1's `onset::frames` on the buffer, then bar features from the host bar lines, then `structure.rs` (novelty, boundaries, grouping, names), plus energy, density and follow masks. Takes well under a second; nothing runs while playing. |
| 4. Apply | GUI | The learned map becomes the song's sections through the same `to_sections`/`reslice` as Phase 1. Anything the user changed by hand is kept: a section whose settings were edited keeps them, and only its length and position follow the song. |
| 5. Persist | — | The learned map is a `Heard` (Phase 1's struct, with `source = "sidechain"`), inside the song JSON the plug-in already saves in the project (`#[persist = "song"]`). The captured audio is **not** saved: it is only needed until the map is learned. |

Algorithms are Phase 1's, with the same sources: spectral-flux onsets (Bello
et al. 2005, doi:10.1109/TSA.2005.851998), checkerboard novelty (Foote 2000,
doi:10.1109/ICME.2000.869637), bar-level self-similarity (Müller, FMP 2021,
doi:10.1007/978-3-030-69808-9). The only new part is placing samples by host
position. **No new crates.**

## Where the sound comes from

- **Instrument** (Session Drummer): a new stereo **aux input port named "Listen"** on every layout. In REAPER you send the band, or a bass/guitar track, to channels 3–4 of the drummer's track. The existing optional main input is left alone.
- **FX** (Session Drummer FX): it already sits on an audio track, so it listens to its own input. No routing needed.
- **MIDI FX:** has no audio, so it can't listen. The UI says so.

## UI (plug-in window)

The Phase 1 HEARD row appears in the plug-in with a status:
- **Waiting:** "Waiting for sound on the Listen input (send a track to channels 3–4)", with a live input meter so routing can be checked.
- **Hearing:** "Hearing… bar 23, 18 bars new". It learns when you stop.
- **Learned:** "Learned 64 bars · 5 sections", with **Learn again** and **Forget** buttons, plus the existing Follow rhythm per section.
- **Listen on/off** switch. It is off by default for old projects, so a 0.9 project doesn't change until you ask.

The waveform on the timeline and dragging boundaries work as in the app.

## Data structures

- `listen::Capture` (plug-in only): `buf: Box<[i16]>`, `heard_bars: BitVec as Vec<u64>`, `tempo_map: ArrayVec<(f64 /*sec*/, f32 /*bpm*/, u8, u8), 64>`, `dirty_bars: u32`.
- `Heard` (from Phase 1) gains `source: String = "sidechain"`. No new saved fields beyond that, so old songs still load (already tested).
- `Perf.follow_rhythm`, `Section.follow` and `Section.phrase_ends` are reused unchanged.
- New saved flag: `Saved.listen_live: bool`, serde default false.

## Files

- `src/listen/live.rs` (new): `Capture`, `Capture::write(block, host_secs)`, `bar_lines(tempo_map, len)` and `learn(capture) -> Heard`.
- `src/listen/mod.rs`: `analyse_bars(x, bar_times, m)` is split out of `analyse_mono` so both paths share it.
- `plugin/src/lib.rs`: the aux input port; capture in `process`; a `HostTask::Learn` background task; status shared with the UI.
- `src/ui.rs`: the HEARD row in the plug-in, the listen switch, status and meter.
- `.github/workflows/*`: unchanged. clap-validator, pluginval and auval already run on every push.

## Tests

- **Capture:** synthetic blocks at host positions, including a loop back and a jump forward. The buffer ends up identical to the straight-through audio, and the coverage bitmap is right.
- **Learn:** Phase 1's synthetic band fed through capture with a known host tempo. Boundaries are exact, names are right, and the follow mask is at least 80% correct. This must still hold when the tempo map has a change mid-song.
- **State:** a learned song saves and loads with sections and masks unchanged; 0.9.0 state loads with listening off.
- **Real-time safety:** a test runs `process`-path code under a counting allocator and requires zero allocations.
- **Hosts:** clap-validator, pluginval (strictness 10) and auval in CI. Then a real REAPER run, as for the tempo fix (portable REAPER, project with a sidechain send, play, stop, check the learned sections), before you try it.

## Done when (from the brief)

- clap-validator and pluginval pass in CI.
- The macOS CI run passes, including auval.
- The learned map survives saving and reloading a DAW project.
- You have tried it in REAPER and listened.

## Risks

- **AU sidechain:** AU sidechain buses through clap-wrapper need checking. If auval rejects the aux input, Logic's AU ships without listening (the instrument only) and I report it.
- **Time stretching:** a song whose tempo map is wrong, such as an unclicked recording dropped into REAPER at 120, gets wrong bar lines. Phase 1's "tempo drifts" warning carries over. The fix is the DAW's own tempo mapping, or the standalone app's Listen.

## Found while building (2026-12-21)

- **REAPER routes the Listen input differently per format.** CLAP: the
  instrument shows 4 inputs, and the Listen port is track channels 3–4.
  VST3: it shows 2 inputs (`2->14ch`), and the Listen port is channels 1–2.
  The window's waiting message names the right pair (`ListenStatus::vst3`).
- **Real-host check.** A Lua script in headless REAPER (Dummy Audio, under
  Xvfb) plays a synthetic 40-bar, 112 bpm band into the drummer, stops, and
  reads `SESSION_DRUMMER_LISTEN_TEST`. Both formats learn
  4-8-8-8-8-4 (Intro/Verse/Chorus/Verse/Chorus/Outro) at 112 bpm.
- **REAPER plays one block past the project's end** before it stops, so the
  first version learned a 5-bar Outro. `learn()` now drops trailing bars that
  are silent after their first beat (below -60 dB). Test:
  `silence_after_the_song_is_not_an_outro`.
- The audio thread hands off through `Mutex::try_lock`, not a hand-made
  atomic handshake (an existing lock primitive is safer), and the
  `audio_thread_path_never_allocates` test checks that it never allocates.
