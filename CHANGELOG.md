# Changelog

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
