![Session Drummer](promo/banner.png)

# Session Drummer

Session Drummer is a virtual drummer for any DAW. You pick a drummer and a style, lay out your song's sections, and it plays a human-sounding part that follows your DAW's tempo. Logic Pro has a feature like this. I wanted it everywhere else.

It runs as a VST3 or CLAP plug-in, as a standalone app, or as a MIDI file generator. A real recorded drum kit is built in, so there's nothing else to download.

![What it does](promo/features.png)

## What's in it

- 28 drummers across 17 styles, including grunge, post-punk, punk, rock, funk, R&B, jazz, reggae, country and hip hop. Each one has its own feel and presets. A library of 100 more presets works with all of them.
- An XY pad for simple to complex and soft to loud, plus knobs for fills and swing. Swing can sit on 8ths or 16ths, and the feel can be half time, normal, double time or Auto, which picks from the song's tempo.
- Per-section controls: fill complexity, push/pull, ghost notes, open or closed hi-hat, humanize, bar-to-bar variation and dynamics. There are also per-kit-piece pattern sliders. Copy one section's settings and paste them onto another.
- **Listen live** (plug-ins): turn on Listen, play the song through once in your DAW and stop. The drummer learns its sections, energy and bass rhythm and plays to them. Session Drummer hears whatever you send to its Listen sidechain input; Session Drummer FX hears the track it's on.
- **Listen to a song** (standalone app): pick a recording (a mix, a demo without drums, or a bass stem) and the drummer hears its tempo, bars, sections and how loud each part is, then lays the song out to match and plays along with it. Drag a section boundary on the waveform to fix it. **Play to the song** (on after listening) puts the kick with the song's bass and accents, and the drummer swells and stops with the band. Reads WAV, FLAC, AIFF, OGG, MP3 and M4A. Songs in 4/4 or 3/4, with or without a click; if it picks double or half time, click ½× or 2×. Everything runs on your computer.
- **Find by pattern:** click in the kick and snare you have in mind, and the closest drummers and beats are listed. Click one to use it.
- **Describe the sound** in your own words ("a laid-back 70s chorus with more ghost notes", "the whole song in 7/8, tight and machine-like") and the drummer's controls change to match. It works offline with built-in keyword matching, with a model running locally in [Ollama](https://ollama.com) (nothing leaves your computer), or with Claude using your own Anthropic API key or `ant auth login` sign-in. It only moves the controls, so the grooves are still the drummer's own, and Ctrl+Z undoes section changes.
- Edit the beat by hand in the pattern view, like Logic's Drummer: click a cell to go from nothing to a soft hit to a hard hit and back. Step through the bars of a section with ◀ ▶. The drummer still adds the feel, timing and fine dynamics.
- Song sections (intro, verse, chorus, bridge, outro) with crash on entry, count-in, fills into the next section and stop endings.
- The **Studio Kit**: a real kit recorded with close and room microphones, set up differently for every drummer, from dry and damped funk to a trashy live room. Velocity layers and alternate takes keep repeated hits from sounding identical. The Classic Kit from earlier versions is still there, and older songs open with it.
- A synth kit with a "sound era" picker from the 60s to the 20s that changes tuning, room, gated reverb and tape.
- Point it at your own drums if you'd rather use those: a [DrumGizmo](https://drumgizmo.org) kit (its multi-microphone recordings are mixed down to stereo), a [Hydrogen](http://hydrogen-music.org) kit, an SFZ kit, or any folder of WAV, FLAC, AIFF, OGG or MP3 drum samples named by drum.

![Works in any DAW](promo/daws.png)

## Getting it into your DAW

**As a plug-in.** Load "Session Drummer" on an instrument or MIDI track. It follows the host's tempo and play position, plays audio, and sends General MIDI drum notes on channel 10, so you can also drive any other drum plug-in with it. Some hosts only accept effects; for those, use "Session Drummer FX", which adds the drums on top of the track's audio.

- **Separate outputs.** Outputs 1–2 carry the full mix. The kick, snare, toms, hi-hat, cymbals and percussion each also come out dry on their own stereo pair (outputs 3–14), so you can process and mix them separately in your DAW.
- **Automation.** Output level and the level of each drum group can be automated from the host.
- **Resizing.** Drag the bottom-right corner of the plug-in window to resize it, or pick a smaller "UI size" (bottom right) to fit a laptop screen.
- **Steer it with MIDI notes.** Put notes on the drummer's own track: C0 plays the first song section, C#0 the second, and so on up to B0. The drummer loops that section from the bar the note starts on until the next section note, much like Drummer regions in Logic. With no notes it plays the song as laid out. (Logic and Ableton call MIDI note 24 "C0"; REAPER calls it C1. The note for each section is shown on the timeline.)
- **Audio Unit for Logic Pro and GarageBand.** The Mac download includes an AU (instrument and FX), with stereo and multi-output versions.
- **MIDI FX version.** "Session Drummer MIDI" makes no sound: it only sends the drummer's notes to the instrument after it on the same track. It comes as a Logic MIDI FX (AU MIDI processor), a CLAP note effect (Bitwig, REAPER, Studio One) and a VST3 event plug-in. Put your favourite drum instrument after it. In Logic you can even record its notes straight into the region. Other notes and CCs on the track pass through, and the C0–B0 section notes work as above.
- **Drum maps.** "Drum map" (bottom bar) sets the note each drum is sent on, for live MIDI and saved MIDI files. It starts on General MIDI, which suits Logic's Drum Kit Designer, Addictive Drums, EZdrummer, Superior Drummer and most others. Save your own maps by name for any other instrument. **Auto-map from kit file…** remaps automatically: pick a drum plug-in's key map (a `.txt` with one `note name` per line, such as `38 Snare Hit` or `48 Racktom 1 Hit`) and Session Drummer reads the names and sends each drum to the right note. Drums the kit doesn't have play on the nearest one it does. Pick many files at once, or run `session-drummer --import-drum-maps *.txt`, to add a whole collection to the Map list.

**As MIDI files.** Save one section or the whole song as a `.mid` file and drag it onto a track. This works in every DAW, Pro Tools and Logic included.

**Standalone (Windows and Linux).** Jam with it on its own, or on Linux use its live MIDI port ("Session Drummer Out") to feed another program.

## Download

Grab the zip for your system from the Releases page.

| System | What's in the download |
| --- | --- |
| macOS 13+ (Intel and Apple Silicon) | Audio Unit + VST3 + CLAP, double-click installer |
| Windows 10/11 (64-bit) | Standalone app + VST3 + CLAP |
| Linux (x86_64) | Standalone app + VST3 + CLAP |

### Mac install

1. Unzip, then right-click `install-mac.command` and choose Open. If macOS doesn't offer an Open button, go to System Settings > Privacy & Security and click Open Anyway.
2. **Logic Pro / GarageBand:** make a Software Instrument track and pick AU Instruments > Session Drummer > Session Drummer (Stereo, or Multi-Output for separate drums). If it isn't listed, open Logic Pro > Settings > Plug-in Manager and choose Reset & Rescan Selection.
3. **Ableton Live:** open Settings > Plug-Ins, turn on "Use VST3 Plug-In System Folders" (or "Use Audio Units") and press Rescan.

The plug-in isn't signed with an Apple developer account. The installer removes the quarantine flag and signs it locally so macOS will load it.

### Windows install

Copy `Session Drummer.vst3` to `C:\Program Files\Common Files\VST3\` and `Session Drummer.clap` to `C:\Program Files\Common Files\CLAP\`, then rescan plug-ins in your DAW. Windows may warn about an unknown publisher the first time you run the app. Click "More info", then "Run anyway".

### Linux install

Copy `Session Drummer.vst3` to `~/.vst3/` and `Session Drummer.clap` to `~/.clap/`. The standalone app runs from anywhere.

## Building from source

You need Rust (stable).

```sh
cargo run --release                                      # standalone app
cargo xtask bundle session_drummer_plugin --release      # VST3 + CLAP for this machine
packaging/install.sh                                     # Linux: build and install everything
packaging/build-windows.sh                               # Windows zip, cross-built in a container
packaging/build-mac.sh                                   # Mac zip, cross-built in a container
```

## How it was made

I built this with Claude, an AI coding assistant. I came up with the idea, the drummers and the sound I wanted, and tested it as I went. Claude wrote most of the code. The grooves are original and weren't copied from any other product; the way each hit leans ahead of or behind the beat is measured from real drummers in the Groove MIDI Dataset.

## Credits and license

- Studio Kit recordings: from [DRSKit](https://drumgizmo.org/wiki/doku.php?id=kits:drskit) by the DrumGizmo team, licensed CC BY 4.0, mixed down and trimmed (see `assets/studio/CREDITS-studio-kit.txt`).
- Classic Kit recordings: Salamander Drumkit by Alexander Holm, licensed CC BY-SA 3.0. The sample files stay under that license (see `assets/kit/CREDITS.txt`).
- Timing and accent feel: measured from the [Groove MIDI Dataset](https://magenta.tensorflow.org/datasets/groove) (Jon Gillick, Adam Roberts, Jesse Engel, Mohammad Norouzi, David Bamman; Google Magenta), licensed CC BY 4.0. `tools/gmd_pockets.py` turns it into `src/pocket.rs`.
- Drum-bus tape saturation: translated from [Airwindows](https://github.com/airwindows/airwindows) Tape by Chris Johnson, MIT (see `THIRD_PARTY_NOTICES.md`).
- Plug-in framework: [nih-plug](https://github.com/robbert-vdh/nih-plug). GUI: [egui](https://github.com/emilk/egui).
- Session Drummer is licensed GPL-3.0-or-later.
