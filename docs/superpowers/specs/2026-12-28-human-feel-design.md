# Session Drummer 0.11: more human playing, real percussion

Approved 2026-12-28.

## Why
The user wants the best drummer plug-in there is, and one that sounds like a
person, not a drum machine. All tests pass at 0.10.0, but measured against 359
4/4 performances in the Groove MIDI Dataset (GMD, CC BY 4.0), medians within
8-bar windows:

| | GMD | 0.10.0 |
|---|---|---|
| closed hi-hat velocity spread (SD) | 26.8 | 15.9 |
| ghost note / backbeat velocity | 0.30 | 0.45 |
| similarity of neighbouring bars (kick, snare, hats) | 0.67 | 0.83 |
| similarity of bars 4 apart | 0.73 | 0.87 |

GMD was played on an electronic kit: a guide, not exact targets.

## Goals
- Hi-hats: natural accents and lighter in-between strokes.
- Ghost notes well below the main hits.
- Each section keeps its main groove, with small changes that build over 4 and 8 bars.
- Clap, tambourine, shaker and congas are CC0 recordings.
- Tests hold every drummer to ranges taken from GMD.
- Old songs keep their current feel unless switched to the new one.

## Not in 0.11
More hi-hat recordings, a mid tom recording, host automation, finer pattern
editing, changes to timing/pocket.

## This would be a failure
- Random-sounding bars: variation must be a phrase, not noise.
- An old project sounding different when reopened (percussion sounds included).
- Shipping without the user preferring it in the unlabelled comparison.

## Approaches
1. Human playing first (picked, with percussion added): fixes every drummer.
2. Sounds first: clear upgrade, bigger download, flat playing still sounds flat.
3. Control first: useful, doesn't improve the sound.

## Checkpoint before release
Unlabelled before/after clips of Rhett (grunge), a post-punk drummer and Otis
(funk), with the key kept in a separate file. No release until the user has chosen.

## Left to the builder
How the feel version is stored, the exact variation rules, which recordings.
