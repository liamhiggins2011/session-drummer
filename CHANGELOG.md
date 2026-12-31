# Changelog

## 0.12.0 — 2026-12-31

### New
- **The drummer plays to your song.** After listening, the kick follows the
  song's bass and accents, the hi-hat takes the song's pulse, and the drummer
  gets louder, softer and stops with the band. Before, only the tempo,
  sections and overall loudness came from the song; the beat itself was the
  same for any song unless "Follow rhythm" was ticked. That box is now
  "Play to the song" and starts ticked.
- **Hears songs that have no drums yet.** The tempo comes from the whole song at
  once, beat 1 from where the chords and bass notes change, and the drums land
  where a strum starts, not where it's loudest. Against the real drummers of
  five songs with their drums taken out, about twice as many snares land right.
- **A kick a drummer would play.** To a heard song each drummer plays 1 and 3
  and the pickups from their own beat, and moves only where the song is plain
  about it. Copying every bass note put kicks where nobody would play them.
- **A simple first screen.** Three steps: listen to a song, pick a drummer, make
  it yours. "All controls" at the top opens everything else, as before, and the
  app remembers which you use.
- **A new drum kit, the Studio Kit.** Recorded with close and room microphones
  (from DRSKit by the DrumGizmo team), and set up differently for each of the 28
  drummers: tuning, damping and how much room. Songs made before 0.12 open with
  the kit they were made with, now called the Classic Kit; switch under Drum
  sounds.
- **Play your own electronic drum kit** (standalone app). Plug it in and its
  pads play Session Drummer's drums, with or without a song running. "My kit"
  at the bottom of the window picks another one or turns it off.
- **Songs played without a click.** The drums follow the recording's tempo bar
  by bar, and a saved MIDI file carries the same tempo changes.
- **Listen to M4A files** (phone recordings), MP4 and AAC.
- **Preset library.** "More presets…" opens a hundred ways to play a section,
  in ten groups from verses to outros, with search and "Surprise me". They set
  every control, work with every drummer and can be tried while the song plays.
- **Hi-hats stay closed until the drummer opens them.** Verses used to play
  about two thirds of the hi-hat strokes open or half open; real drummers open
  about one or two in ten. Washy styles still wash, mostly in loud sections.
- **Every drummer has their own beats.** The kick now plays two-bar figures
  written for each of the 28 drummers; before, many shared the same bar.
- **A clearer kit.** Less rumble under the kick, more of what speakers can
  play, and wider cymbals. "Clearer low end, wider cymbals" under Sound era.
- **New fills.** They move back up the kit as well as down, use triplets and
  quick doubles, leave space, and put the kick between the hands. Styles in
  6/8, 9/8 and 12/8 keep their old fills for now.
- **Drum map: "Half-open hat plays as"** Open hat or Closed hat, for drum
  plug-ins without a half-open note.
- Songs made before 0.12 sound exactly as they did. "New beats, hats and
  fills" under Details turns the new playing on for the whole song.

### Fixed
- **Drums up to a quarter of a second late against some recordings.** Room
  noise before the band starts was counted as the first bar.
- **Tempo a few bpm off at quick tempos** (145 heard for 148).
- **Parts of an even song set to "very simple" and "very complex"** because of
  tiny differences between them.
- **Unreadable window when Windows or macOS is set to light mode.** The program
  mixed white buttons and near-black text into its dark window. It now stays dark.
- **Removing the plug-in could crash a Windows DAW.** Removed plug-ins also stayed
  in memory on every system; now they are really gone.

## 0.11.0 — 2026-12-28

### New
- **Natural playing.** Every drummer now accents, ghosts and varies the groove
  by amounts measured from 359 performances by real drummers: hi-hats have
  strong and light strokes, ghost notes sit well under the backbeat, and each
  section keeps its groove while small changes come and go over 4 and 8 bars.
- **Recorded clap, tambourine, shaker and congas** (public domain, from VCSL)
  replace the synthesized ones, also with a sample folder that lacks them.
- Songs made before 0.11 open with "Natural playing" off and sound exactly as
  they did. The switch is under Details and covers the whole song.

## 0.10.0 — 2026-12-27

### New
- **Listen live** (plug-ins). Turn on Listen, play your song through once in
  the DAW and stop: the drummer learns its sections, how loud and busy each
  is, and where the bass hits, then plays to it. The tempo and bar lines come
  from the DAW, so there's nothing to guess.
  - **Session Drummer** has a "Listen" sidechain input: send it the band, or
    just the bass. **Session Drummer FX** listens to the track it's on. The
    MIDI version has no audio, so it can't listen.
  - What it learned is saved in the project. Projects from 0.9 and before
    open with listening off.

### Fixed
- **Mac: saving MIDI could crash the DAW** (#7). The save window opened while
  the plug-in was still drawing, so moving the mouse over the plug-in crashed
  it. All file windows (save MIDI, sample folder, hi-hat sample, drum maps,
  song) now open separately, and the drummer keeps playing and drawing behind
  them. If no file window can be opened, the MIDI is saved to
  Music/Session Drummer.
- **A song now sounds the same every time it's opened.** The built-in kit's
  recordings loaded in a slightly different order on each start, so the same
  project could play different takes of a drum.
- **Soft hits are now soft.** The built-in kit's soft recordings are stored as
  loud as its hard ones, so ghost notes came out as loud as backbeats and the
  Loudness control barely moved the kick and snare. Quiet sections and ghost
  notes are now properly quieter, and loud sections stay about where they were.
  Your own sample folders get the same treatment if their soft hits are
  recorded too loud.
- **Quiet sections no longer drop kicks.** One of the six soft kick recordings
  was silent.
- **Mac: opening the plug-in window could crash the DAW** on a Mac without
  hardware OpenGL, such as a virtual machine. It now uses software drawing.

### Tests
- The window is now tested by clicking it and comparing pictures, and the
  finished plug-in by playing songs through it (`tests/README.md`).

## 0.9.0 — 2026-12-20

### New
- **Listen to a song** (standalone app). "Listen to a song…" on the song bar
  takes a WAV, FLAC, AIFF, OGG or MP3: a mix, a demo without drums, or a bass
  or guitar stem. In about a second the drummer hears its tempo and bar
  lines, finds its sections (Intro, Verse, Chorus, Bridge, Outro) and how
  loud and busy each is, and lays the song out to match. Fills land where
  the song's phrases end.
  - **Play with song** plays the recording under the drums, lined up on its
    first downbeat, with its own volume.
  - The waveform runs along the timeline; drag the line between two
    sections to move a boundary the analysis got wrong.
  - **Follow rhythm** (per section): the kick plays where the bass plays.
  - **½× / 2×** when it locked onto double or half time; "tempo drifts"
    warns when a song wasn't played to a click.
  - Analysis is all in Rust on your computer: spectral-flux onsets,
    Ellis's dynamic-programming beat tracker and Foote novelty for the form.
    Nothing is uploaded and there's no AI model.
- `session-drummer --analyse <song> [bpm]` prints what it hears as JSON, and
  `--play-along <song> <folder> [drummer] [follow|own] [bpm]` writes the song
  with the drummer mixed in, plus the drums as MIDI.

### Fixed
- In REAPER, the tempo couldn't be changed from the plug-in: a drummer's
  "Set tempo", the tempo box and Describe-the-sound were overridden by the
  DAW's tempo. Now they change REAPER's project tempo (CLAP, through
  REAPER's extension API) and the drummer follows it. In other DAWs the
  plug-in says to set the tempo there instead of silently ignoring it.

## 0.8.0 — 2026-12-20

### New
- **Find by pattern.** "Find by pattern…" above the drummers opens a grid:
  click the kick and snare of one bar and the closest drummers and beats
  are listed with how well they match. Click one to put that drummer and
  beat on the selected section. Ghost notes you don't draw don't count
  against a match.
- **Fill complexity.** A new slider sets how busy the fills are, apart from
  how often they come (the Fills knob).
- **Swing on 8ths or 16ths.** Each section can swing either grid; it starts
  on the drummer's own.
- **Auto feel.** Next to ½ / 1× / 2×: half time when the song is much faster
  than the drummer's style, double time when it's much slower. "Describe the
  sound" knows it as "auto".
- **Copy settings / Paste settings** on the song bar, to give one section
  another's feel, sliders and parts. Length, time signature and hand edits
  stay, and Ctrl+Z undoes it.
- **New icon:** two drumsticks on a drumhead, for the app, its window and
  the header logo.

### Notes
- Songs and DAW projects saved with 0.7.0 load unchanged.

## 0.7.0 — 2026-12-09

### New
- **Describe the sound.** A "Describe the sound…" button above the song opens
  a chat. Say what you want and the drummer's controls change to match:
  sections, feel, loudness, fills, ghost notes, hats, toms, percussion,
  time signature, tempo, sound era or even the drummer. Three brains:
  **Built-in** (offline keyword matching, no setup), **Local AI** (any model
  in Ollama on your computer), and **Claude** (Anthropic's API, using your
  own key or `ant auth login`, with the answer held to the controls' JSON
  schema). The API key is kept in `~/.config/session-drummer`, never in songs
  or DAW projects. Section changes go into the undo history.
- **Famous styles as references.** Ask for "verses like Bonham" or "a Nirvana
  chorus" and the closest drummer on the roster plays with that kind of feel
  (era, loudness, fills, push/pull, hats, looseness). Only the controls are
  set; the patterns stay the roster drummer's own, nothing is transcribed,
  and none of those musicians is connected with Session Drummer. The list is
  under "Famous styles it knows" in the Describe window.
- **Local AI is lighter.** Local models now only name which controls move and
  which way ("loudness: much more"), applied relative to each section, and
  the model is warmed up when the window opens.

- **Two new drummers.** **Julius** (Grunge, "Arena Grunge"): loud and tight,
  with driving eighth-note kicks and syncopated pushes, a roaring open hi-hat
  in the chorus, long sixteenth-note snare and tom fills, and a floor-tom
  verse. **Ansel** (Post-Punk, "Tribal Post-Punk"): cold and hypnotic, with a
  machine-steady kick, a dry cracking snare, sparse or disco-offbeat hats, and
  tribal floor-tom grooves that carry the song instead of the hi-hat. Both
  play original patterns written in the style of 90s grunge and late-70s
  post-punk, not transcriptions of any recording.
- **Oliver** in a new **Arena Rock** style ("Arena Rock Showman"): all energy and flash, with busy
  sixteenth-note hats and open-hat barks, a snappy ghost-note snare, disco
  hats in the build-ups and huge descending tom fills. Original patterns in
  that style, like Julius and Ansel. Arena Rock gets its own feel measured
  from the Groove MIDI Dataset (rock with a little pop and funk).
- **Six more drummers and two new styles**, all original patterns:
  **Hollis** (Indie Rock, lo-fi basement indie), **Ezra** (Indie Rock, math
  rock & Midwest emo, at home in 7/8 and 5/4), **Rufus** (Rock, 70s blues-rock
  shuffle), **Wade** (Rock, surf & garage stomp), **Clay** (Stoner & Doom,
  desert stoner groove) and **Nell** (Alternative, baggy Britpop). Indie Rock
  and Stoner & Doom get their own feel from the Groove MIDI Dataset.
- Drummers can now have their own tom grooves (the two highest Toms
  settings), their own default Humanize and their own hi-hat openness, so a post-punk drummer can sit
  almost machine-steady.
- **Six more time signatures:** 2/4, 5/4, 7/4, 7/8 (felt 2+2+3), 9/8 and
  12/8, alongside 4/4, 3/4 and 6/8. Each one uses the drummer's own grooves
  where it can (5/4 is their 4/4 bar plus a beat, 7/4 is a 4/4 bar plus a 3/4
  bar, 12/8 is their 6/8 feel twice), and has its own count-in, fills,
  backbeats and MIDI time signature. Hover a time signature in the menu to see
  what it's for. The pattern grid widens to show bars longer than 16 steps.

### Fixed
- The China and splash cymbals no longer use the synth when a kit has no
  recordings of them (the built-in kit has neither). They're now made from the
  kit's real crash: the China darker, shorter and driven into a trashy edge, the
  splash small, bright and quick.

## 0.6.0 — 2026-12-09

### New
- **Feel measured from real drummers.** Timing and accents now come from the
  Groove MIDI Dataset (Magenta, CC BY 4.0): for each genre, kit piece and 16th
  of the bar, how far real players sit ahead of or behind the beat, how their
  stick hand accents the hats and ride, and how much each hit wanders. This
  replaces hand-tuned guesses. `tools/gmd_pockets.py` regenerates `src/pocket.rs`.
- **More kits.** "Choose sample folder…" now also takes DrumGizmo kits
  (multi-microphone recordings mixed down to stereo, e.g. DRSKit, CrocellKit),
  Hydrogen kits (`drumkit.xml`) and SFZ kits, plus AIFF, OGG and MP3 samples.

### Better
- Drum bus ends in Airwindows Tape (saturation, head bump, soft clipping)
  instead of a plain soft limiter.
- Easier to read: hint and caption text is larger, drummers show their
  initial on their own colour, and vague buttons are now "Move left",
  "Move right", "Set tempo" and "How editing works"; the position readout
  says "Bar". At the smallest window size nothing is cut off any more: the
  pattern grid fits and the side panels scroll.
- Recorded drums play back with 4-point Hermite interpolation instead of
  linear, so there are fewer artefacts when the kit's sample rate differs from
  the host's or a tom is retuned.

### Fixed
- Loading a corrupt plug-in state no longer crashes the host (CLAP).
- After a project or preset loads, CLAP hosts are told to refresh the
  automatable levels, so they no longer show stale values.
- Both found by clap-validator, which now runs in CI with pluginval
  (strictness 10) on every push: `.github/workflows/validate.yml`.

## 0.5.0 — 2026-12-04

### New
- **Automatic MIDI remapping.** "Auto-map from kit file…" in the Drum map
  window reads a drum plug-in's key map (one `note name` line per note, e.g.
  `38 Snare Hit`) and works out the note for every drum from the names: plain
  hits over alternates, chokes, rims and CC lines; tip over edge for hats; toms
  ordered high to floor. Drums the kit lacks play on the nearest one it has.
  Several files at once, or `--import-drum-maps` on the command line, add a
  whole collection to the Map list.

## 0.4.0 — 2026-12-03

### New
- **Session Drummer MIDI**, a MIDI-only version: no sound, only the
  drummer's notes for the instrument after it on the same track. It's an AU
  MIDI processor for Logic's MIDI FX slot, a CLAP note effect and a VST3 event
  plug-in. Notes and CCs you play pass through; C0–B0 still pick sections.
- **Edit the pattern by hand.** In the pattern view, click a cell: nothing,
  then soft, then hard, then nothing. Edited cells are outlined, and "Clear bar
  edits" / "Clear section edits" undo them (so does Undo). The engine still
  shapes the timing and fine dynamics.
- **Bar navigation.** ◀ ▶ step through a section's bars in the pattern view;
  "Follow" shows the bar that's playing.
- **Drum maps.** Choose which MIDI note each drum is sent on. Starts on
  General MIDI; save and reuse your own maps. Live MIDI out and saved MIDI
  files both use it.

### Fixed
- **The Hi-hat Closed/Open slider barely did anything** until past halfway,
  and even then mostly loosened the hats slightly. It now works across its
  whole range: closed and tight, then more and more half-open, then washy
  open strokes on the beat.
- Help icons ("ⓘ") showed as an empty box.

## 0.3.0 — 2026-12-03

### Fixed
- **Looping a section lost its first downbeat.** Hits played a hair early on
  a section's first beat fell just before the loop and were skipped every time
  round, while the *next* section's early crash played at the end of the loop.
  This affected about three in four sections. Looped sections and "Save
  section as MIDI" now contain exactly that section's hits.
- Flams are now sized for the tempo you're actually playing at, not the
  drummer's suggested tempo.
- Exported MIDI no longer has overlapping notes on the same drum (flam grace
  notes and rolls), which some DAWs merge or drop on import.
- Pressing Space after clicking a button no longer also "clicks" that button
  again (e.g. Remove another section).
- The "+ Add section" button showed an empty box instead of a plus sign.

### Sound
- Every snare and tom hit lands in a slightly different spot: its tone shifts
  between darker (centre) and brighter (edge), with a hint of pitch and level
  change, and hard backbeats drift toward the rim.
- The snare wires buzz quietly when the kick and toms are hit (synth kit and
  close-miked sample folders; the built-in kit's overhead recordings already
  have it).
- The hi-hat foot moves: it eases looser and tighter over a few beats, so the
  hats sizzle open and close by degrees instead of switching between
  closed and half-open.

### Plug-in
- **Audio Unit for Logic Pro, GarageBand and MainStage** (Mac). Instrument and FX
  versions, stereo and multi-output. Built by wrapping the CLAP with
  [clap-wrapper](https://github.com/free-audio/clap-wrapper) and checked with
  Apple's `auval` on every build.
- **MIDI notes pick the song section.** C0 = first section, C#0 = second… up to
  B0. The drummer loops that section from the bar the note starts on until the
  next section note, much like Drummer regions in Logic. With no notes it plays
  the song as before. The timeline shows each section's note.
- Separate outputs: the full mix on 1–2, then kick, snare, toms, hi-hat,
  cymbals and percussion dry on their own stereo pairs (checked in REAPER).
- Output and per-drum levels can be automated from the DAW.
- The plug-in window can be resized from its bottom-right corner.

### New
- **China and splash cymbals.** Heavy drummers (grunge, punk, post-punk,
  alternative, big rock) put some chorus accents on a trashy china; quieter
  sections sometimes land a fill on a quick splash. They use the synth kit until
  a sample folder has them (files named "china" / "splash" are picked up).
- **My presets.** Save the selected section's settings under a name, apply them
  to any section later (right-click to delete). Shared by the app and the
  plug-in, kept in `~/.config/session-drummer/presets.json`.
- **UI size** (65%–150%, bottom right, or Ctrl +/-) so the window fits a small
  laptop screen. The plug-in window resizes to match.
- The standalone app remembers your song, drummer, tempo, kit and mixer
  between launches.
- Undo / redo for song edits (Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y, plus buttons
  above the timeline).

## 0.2.0 — 2026-12-01

A feel-and-sound release, driven by a blunt review (MIDI analysis plus a blind
listening test). In blind A/B tests against 0.1.0, 0.2.0 won every pair
(Wren 4→7, Ivo 2→8, Rhett 6→7.5, Theo 5→8, Sable 4→8.5, Mason 7→8 out of 10).

### Fixed
- **Double hits at section changes.** The groove, the fill and the section's
  entry crash could all strike the same drum on the same 16th, which came out
  as a flam or "machine gun" right on the chorus downbeat (115 of them across
  the demos). Each drum is now struck once per 16th; a test guards it.
- **Open hi-hats cut themselves off.** Every new open-hat stroke silenced the
  last one, so a grunge chorus never built any wash. Now only a closed hat or
  the pedal closes it, and re-struck open hats blend.
- **Cymbal tails were cut short.** The built-in crashes were trimmed to 4 s;
  they now ring for 7 s (ride 5 s, open hat 3 s). Re-striking the same cymbal
  absorbs its old ring instead of piling copies on top of each other.
- Hi-hat closes over ~25 ms instead of snapping shut.

### Groove
- Choruses get bigger: loud sections crash every bar or two, hi-hats open up
  as the section gets louder, and grunge and punk drummers ride the crash in
  their loudest sections.
- Fills know where they're going: into a bigger section they get longer,
  denser and crescendo with the kick underneath; back down into a quieter one
  they ease off. Fills now travel snare → high → mid → floor tom.
- Ghost notes are played loud enough to hear.
- Two-bar phrases end with an open-hat "bark" now and then, with a pedal
  "chick" as the hat closes.
- Hi-hat accents: downbeats strongest, upbeat 8ths lighter, in-between 16ths
  lighter still (16th-note hats no longer sound like a machine gun).
- Looser, genre-aware pocket: grunge drags the backbeat, punk pushes ahead,
  and the clock drifts a little more.
- Flams are a fixed ~28 ms wide at any tempo, with a softer grace note.

### Sound
- Kick and snare EQ (sub weight and beater click; snare body and crack).
- Glue compressor and soft ceiling on the whole kit: choruses now sit around
  −13 dB RMS instead of −18, while verses stay quieter.
- More recordings per velocity level in the built-in kit (kick 6, snare 8),
  so repeated hits vary more. The plug-ins are a little larger as a result.

### Packaging
- The portable Linux app is now built against glibc 2.35, like the plug-ins.
- `--demo` renders verse → chorus → verse → a band stop with a full ring-out.

## 0.1.0 — 2026-12-01

First release.
