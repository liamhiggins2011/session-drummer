#!/usr/bin/env bash
# Cross-build the Mac VST3 + CLAP plug-ins (universal: Intel + Apple Silicon) from Linux
# with cargo-zigbuild (its container ships the macOS SDK). No Mac needed.
# Output: dist/Session-Drummer-Mac.zip  (double-click installer inside)
set -euo pipefail
cd "$(dirname "$0")/.."
podman run --rm \
  -v "$PWD":/src:Z -w /src \
  -v "$HOME/.cargo/registry":/usr/local/cargo/registry:Z \
  -v "$HOME/.cargo/git":/usr/local/cargo/git:Z \
  -e CARGO_TARGET_DIR=/src/target/mac \
  ghcr.io/rust-cross/cargo-zigbuild:latest bash -c '
    set -e
    rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null 2>&1
    cargo zigbuild --release -p session_drummer_plugin --target universal2-apple-darwin'
lib=target/mac/universal2-apple-darwin/release/libsession_drummer_plugin.dylib
out="dist/mac/Session Drummer for Mac"
rm -rf dist/mac && mkdir -p "$out"
for ext in vst3 clap; do
  b="$out/Session Drummer.$ext/Contents"
  mkdir -p "$b/MacOS"
  cp "$lib" "$b/MacOS/Session Drummer"
  printf 'BNDL????' > "$b/PkgInfo"
  cat > "$b/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
  <dict>
    <key>CFBundleExecutable</key><string>Session Drummer</string>
    <key>CFBundleIdentifier</key><string>com.sessiondrummer.plugin.$ext</string>
    <key>CFBundleName</key><string>Session Drummer</string>
    <key>CFBundleDisplayName</key><string>Session Drummer</string>
    <key>CFBundlePackageType</key><string>BNDL</string>
    <key>CFBundleSignature</key><string>????</string>
    <key>CFBundleShortVersionString</key><string>0.12.0</string>
    <key>CFBundleVersion</key><string>0.12.0</string>
    <key>LSMinimumSystemVersion</key><string>13.0</string>
    <key>NSHighResolutionCapable</key><true/>
  </dict>
</plist>
PLIST
done
cp packaging/install-mac.command packaging/README-mac.txt assets/kit/CREDITS.txt assets/studio/CREDITS-studio-kit.txt assets/kit/LICENSE-CC-BY-SA-3.0.txt THIRD_PARTY_NOTICES.md LICENSE "$out/"
chmod +x "$out/install-mac.command"
(cd dist/mac && rm -f ../Session-Drummer-Mac.zip && zip -qry ../Session-Drummer-Mac.zip "Session Drummer for Mac")
rm -rf dist/mac
echo "Mac package: dist/Session-Drummer-Mac.zip"
