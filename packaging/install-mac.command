#!/bin/bash
# Double-click to install Session Drummer for Logic Pro, GarageBand, Ableton Live
# and any other Mac DAW (Audio Unit + VST3 + CLAP).
cd "$(dirname "$0")"
PLUG="$HOME/Library/Audio/Plug-Ins"
mkdir -p "$PLUG/VST3" "$PLUG/CLAP" "$PLUG/Components"
for pair in "vst3:VST3" "clap:CLAP" "component:Components"; do
  ext="${pair%%:*}"; dir="$PLUG/${pair#*:}"
  [ -d "Session Drummer.$ext" ] || continue
  rm -rf "$dir/Session Drummer.$ext"
  cp -R "Session Drummer.$ext" "$dir/"
  # Not signed by an Apple developer account, so macOS quarantines it...
  xattr -dr com.apple.quarantine "$dir/Session Drummer.$ext" 2>/dev/null
  # ...and Apple Silicon needs it signed on this Mac (ad-hoc).
  codesign --force --deep --sign - "$dir/Session Drummer.$ext" 2>/dev/null
done
# Make macOS notice the new Audio Unit without a reboot.
killall -9 AudioComponentRegistrar 2>/dev/null
echo
echo "Installed Session Drummer (Audio Unit, VST3 and CLAP)."
echo
echo "Logic Pro / GarageBand: make a Software Instrument track, click the Instrument slot >"
echo "  AU Instruments > Session Drummer > Session Drummer (Stereo, or Multi-Output for separate drums)."
echo "  If it's missing: Logic Pro > Settings > Plug-in Manager > Reset & Rescan Selection."
echo "Ableton Live: Settings > Plug-Ins > turn on 'Use VST3 Plug-In System Folders' (or Audio Units) > Rescan."
echo
read -n 1 -s -r -p "Press any key to close."
