SESSION DRUMMER for Mac (Intel + Apple Silicon)
Audio Unit (Logic Pro, GarageBand, MainStage), VST3 and CLAP

INSTALL
1. Unzip this folder.
2. Right-click "install-mac.command" > Open > Open.
   (You have to right-click the first time because the file isn't from the App Store.
   On newer macOS, if there's no "Open" button: System Settings > Privacy & Security >
   scroll down > "Open Anyway".)

LOGIC PRO / GARAGEBAND
- New track > Software Instrument. Click the Instrument slot >
  AU Instruments > Session Drummer > Session Drummer.
    Stereo        = the whole kit on one channel.
    Multi-Output  = full mix on 1-2, then kick, snare, toms, hi-hat, cymbals and
                    percussion on their own pairs. Click the "+" on the channel
                    strip to add a fader for each.
- Press play. The drummer follows Logic's tempo and playhead.
- Double-click the plug-in slot to open the drummer window.
- Prefer a MIDI file? "Save section as MIDI..." / "Save whole song as MIDI..."
  write a .mid file - drag it onto a Drum Kit Designer or Drum Machine Designer track.
- Or use Logic's own drums, live: put Drum Kit Designer (or any drum instrument) in
  the Instrument slot, then click the MIDI FX slot above it > Audio Units >
  Session Drummer > Session Drummer MIDI. It sends only notes, no sound. Like any
  MIDI FX, Logic can record the notes it sends into a region on that track.
- "Session Drummer FX" is under Audio FX > Audio Units > Session Drummer: it plays
  the drums on top of whatever audio track you put it on.
- Not in the list? Logic Pro > Settings > Plug-in Manager, select Session Drummer,
  "Reset & Rescan Selection".

ABLETON LIVE
Settings > Plug-Ins > turn on "Use Audio Units" or "Use VST3 Plug-In System Folders" >
Rescan. Drag Session Drummer onto a MIDI track and press play.

DRUM SOUNDS
The real recorded drum kit is built in - nothing else to download. (Optional: use
"Choose sample folder..." in the plug-in window to play your own WAV/FLAC kit.)
Drum recordings: DRSKit by the DrumGizmo team, CC BY 4.0, and Salamander Drumkit by
Alexander Holm, CC BY-SA 3.0 (see CREDITS.txt).

IF MAC SAYS IT'S "DAMAGED" OR WON'T LOAD IT
Open Terminal and run (for the Audio Unit; swap Components/...component for
VST3/...vst3 if it's the VST3):
  xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/Components/"Session Drummer.component"
  codesign --force --deep --sign - ~/Library/Audio/Plug-Ins/Components/"Session Drummer.component"
  killall -9 AudioComponentRegistrar
Then rescan plug-ins in your DAW.
