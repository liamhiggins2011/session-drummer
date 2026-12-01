SESSION DRUMMER for Mac (Intel + Apple Silicon)

INSTALL
1. Unzip this folder.
2. Right-click "install-mac.command" > Open > Open.
   (You have to right-click the first time because the file isn't from the App Store.
   On newer macOS, if there's no "Open" button: System Settings > Privacy & Security >
   scroll down > "Open Anyway".)
3. In Ableton Live: Settings > Plug-Ins > turn on "Use VST3 Plug-In System Folders" > Rescan.

USE IT
- Make a MIDI track and drag Plug-Ins > VST3 > Session Drummer onto it.
- Press play in Ableton. The drummer follows Ableton's tempo and position.
- Click the wrench icon on the device to open the drummer window. Pick a drummer,
  shape the song sections, and use the XY pad for simple/complex and soft/loud.
- "Save section as MIDI..." / "Save whole song as MIDI..." write a .mid file you can
  drag onto any drum rack.

DRUM SOUNDS
The real recorded drum kit is built in - nothing else to download. (Optional: use
"Choose sample folder..." in the plug-in window to play your own WAV/FLAC kit.)
Drum recordings: Salamander Drumkit by Alexander Holm, CC BY-SA 3.0 (see CREDITS.txt).

IF MAC SAYS IT'S "DAMAGED" OR WON'T LOAD IT
Open Terminal and run:
  xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/"Session Drummer.vst3"
  codesign --force --deep --sign - ~/Library/Audio/Plug-Ins/VST3/"Session Drummer.vst3"
Then rescan plug-ins in Ableton.
