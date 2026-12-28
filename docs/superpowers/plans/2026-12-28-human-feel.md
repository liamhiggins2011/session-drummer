# Human feel (0.11) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Drummers accent, ghost and vary like measured real players, percussion is recorded, and old songs don't change.

**Architecture:** A saved per-section flag `Perf::natural` (absent in old songs = off) selects the new playing in `render_song_at`. The new code lives in `src/natural.rs`. Percussion recordings are a separate set beside the kit, so they also fill gaps in the user's own sample folders; they're used only when the song is natural.

**Tech Stack:** Rust, existing crates only; ffmpeg for the one-off sample preparation.

**Spec:** docs/superpowers/specs/2026-12-28-human-feel-design.md

## Global Constraints
- With `natural` off, every event is identical to 0.10.0.
- Percussion sources are CC0-1.0 (VCSL).
- No release before the user has chosen in the unlabelled comparison.

## Review Focus
- Old song with percussion on: still the old synth percussion -> Task 3 test.
- Applying a saved 0.10 preset to a new song: must not switch the feel off -> Task 4 test.
- Follow rhythm on: variation must not move the kick off the bass -> Task 2 test.
- Hand-drawn edits: still win over variation -> Task 2 test.
- Bar variation at 0: bars stay steady -> Task 2 test.

### Task 1: Pin 0.10.0's playing
- [ ] Test `groove::tests::old_songs_play_exactly_as_before`: FNV hash of (tick, piece, vel) over every drummer x meter x 3 settings equals a constant recorded from the unmodified code. Commit.

### Task 2: Natural playing (`src/natural.rs`, `src/groove.rs`)
**Produces:** `Perf::natural: bool` (`#[serde(default)]`, true in `for_style`); hats shaping, ghost level, phrase-based variation.
- [ ] Failing tests, all drummers in 4/4: median closed-hat SD 20..=32; ghost/backbeat 0.25..=0.38; neighbouring-bar similarity 0.60..=0.76; bars 4 apart more alike than neighbours; plus the Review Focus tests; downbeat kick and backbeats never removed.
- [ ] Implement until they pass; Task 1's test still passes. Commit.

### Task 3: Recorded percussion (`assets/perc/`, `tools/make-perc.sh`, `src/samples.rs`, `src/synth.rs`, `src/player.rs`)
**Produces:** `samples::builtin_perc() -> Arc<PercSet>`; `Kit::perc`, `Shared::perc: Option<Arc<PercSet>>` (None = synth, as before).
- [ ] Failing tests: five pieces have recordings, start within 15 ms, loudness within 3 dB of the synth sound they replace; `perc: None` still plays the synth; a kit's own percussion wins.
- [ ] Implement, decode off the audio thread. Credits in THIRD_PARTY_NOTICES.md. Commit.

### Task 4: The switch (`src/ui.rs`)
- [ ] Failing tests: an old saved song opens with it off and saves off; new songs have it on; the switch changes every section and undoes in one step; a preset or paste never changes it.
- [ ] Implement as one song-wide "Natural playing" switch. Update pictures after looking at them. Commit.

### Task 5: Comparison clips
- [ ] Render Rhett, a post-punk drummer and Otis old and new, loudness-matched, unlabelled, key in a separate file. STOP for the user.
