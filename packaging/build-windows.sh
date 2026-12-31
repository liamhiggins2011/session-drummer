#!/usr/bin/env bash
# Cross-build Session Drummer for Windows (64-bit) from Linux, in a container:
#   standalone app (session-drummer.exe) + VST3 + CLAP plug-ins
# Output: dist/session-drummer-<ver>-windows-x64.zip
set -euo pipefail
cd "$(dirname "$0")/.."
podman run --rm \
  -v "$PWD":/src:Z -w /src \
  -v "$HOME/.cargo/registry":/usr/local/cargo/registry:Z \
  -v "$HOME/.cargo/git":/usr/local/cargo/git:Z \
  -e CARGO_TARGET_DIR=/src/target/windows \
  docker.io/library/rust:1-bookworm bash -c '
    set -e
    apt-get update -qq && apt-get install -y -qq --no-install-recommends gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 >/dev/null
    rustup target add x86_64-pc-windows-gnu >/dev/null
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
    cargo build --release -p session-drummer --target x86_64-pc-windows-gnu
    cargo xtask bundle session_drummer_plugin --release --target x86_64-pc-windows-gnu'
ver=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
pkg="dist/session-drummer-$ver-windows-x64"
rm -rf "$pkg" && mkdir -p "$pkg"
cp target/windows/x86_64-pc-windows-gnu/release/session-drummer.exe "$pkg/Session Drummer.exe"
cp -r "target/windows/bundled/Session Drummer.vst3" "target/windows/bundled/Session Drummer.clap" "$pkg/"
cp packaging/README-windows.txt assets/kit/CREDITS.txt assets/studio/CREDITS-studio-kit.txt assets/kit/LICENSE-CC-BY-SA-3.0.txt THIRD_PARTY_NOTICES.md LICENSE "$pkg/"
(cd dist && rm -f "$(basename "$pkg").zip" && python3 -m zipfile -c "$(basename "$pkg").zip" "$(basename "$pkg")")
echo "Windows package: $pkg.zip"
