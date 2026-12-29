#!/usr/bin/env bash
# Build Session Drummer in every form and install it for the current user:
#   standalone app  -> ~/.local/bin/session-drummer  (+ app-menu entry, desktop shortcut)
#   VST3 plug-in    -> ~/.vst3/Session Drummer.vst3
#   CLAP plug-in    -> ~/.clap/Session Drummer.clap
#   portable zip    -> dist/
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p session-drummer
# plug-ins are built against an old glibc so Flatpak hosts (SoundCraft) can load them
packaging/build-compat-plugin.sh

install -Dm755 target/release/session-drummer "$HOME/.local/bin/session-drummer"
install -Dm644 packaging/session-drummer.svg "$HOME/.local/share/icons/hicolor/scalable/apps/session-drummer.svg"
install -Dm644 packaging/session-drummer.desktop "$HOME/.local/share/applications/session-drummer.desktop"
sed -i "s|^Exec=.*|Exec=$HOME/.local/bin/session-drummer|" "$HOME/.local/share/applications/session-drummer.desktop"
if [ -d "$HOME/Desktop" ]; then
  install -Dm755 "$HOME/.local/share/applications/session-drummer.desktop" "$HOME/Desktop/session-drummer.desktop"
  gio set "$HOME/Desktop/session-drummer.desktop" metadata::trusted true 2>/dev/null || true
fi
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

mkdir -p "$HOME/.vst3" "$HOME/.clap"
rm -rf "$HOME/.vst3/Session Drummer.vst3"
cp -r "target/compat/bundled/Session Drummer.vst3" "$HOME/.vst3/"
install -m755 "target/compat/bundled/Session Drummer.clap" "$HOME/.clap/Session Drummer.clap"

ver=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
pkg="dist/session-drummer-$ver-linux-x86_64"
rm -rf "$pkg" && mkdir -p "$pkg"
# the portable app is the glibc-2.35 build from the container, like the plug-ins
cp target/compat/release/session-drummer packaging/session-drummer.svg packaging/session-drummer.desktop assets/kit/CREDITS.txt assets/studio/CREDITS-studio-kit.txt assets/kit/LICENSE-CC-BY-SA-3.0.txt THIRD_PARTY_NOTICES.md LICENSE "$pkg/"
cp -r "target/compat/bundled/Session Drummer.vst3" "target/compat/bundled/Session Drummer.clap" "$pkg/"
(cd dist && rm -f "$(basename "$pkg").tar.gz" && tar czf "$(basename "$pkg").tar.gz" "$(basename "$pkg")")
echo "Installed. Portable package: $pkg.tar.gz"
