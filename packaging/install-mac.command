#!/bin/bash
# Double-click to install Session Drummer for Ableton Live (and any other Mac DAW).
cd "$(dirname "$0")"
VST3="$HOME/Library/Audio/Plug-Ins/VST3"
CLAP="$HOME/Library/Audio/Plug-Ins/CLAP"
mkdir -p "$VST3" "$CLAP"
rm -rf "$VST3/Session Drummer.vst3" "$CLAP/Session Drummer.clap"
cp -R "Session Drummer.vst3" "$VST3/"
cp -R "Session Drummer.clap" "$CLAP/"
# The plug-in isn't signed by an Apple developer account, so macOS quarantines it.
xattr -dr com.apple.quarantine "$VST3/Session Drummer.vst3" "$CLAP/Session Drummer.clap" 2>/dev/null
# Sign it on this Mac (ad-hoc) so Apple Silicon and Ableton accept it.
codesign --force --deep --sign - "$VST3/Session Drummer.vst3" 2>/dev/null
codesign --force --deep --sign - "$CLAP/Session Drummer.clap" 2>/dev/null
echo
echo "Installed Session Drummer."
echo "In Ableton: Settings > Plug-Ins > turn on 'Use VST3 Plug-In System Folders', then press Rescan."
echo "It shows up under Plug-Ins > VST3 > Session Drummer. Drag it onto a MIDI track and press play."
echo
read -n 1 -s -r -p "Press any key to close."
