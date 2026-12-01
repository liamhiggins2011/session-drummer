#!/usr/bin/env bash
# Build the VST3/CLAP plug-in against an old glibc (Debian 12, 2.36) so it also loads in
# Flatpak hosts like SoundCraft, whose runtime glibc is older than Fedora's.
# Output: target/compat/bundled/
set -euo pipefail
cd "$(dirname "$0")/.."
podman run --rm \
  -v "$PWD":/src:Z -w /src \
  -v "$HOME/.cargo/registry":/usr/local/cargo/registry:Z \
  -v "$HOME/.cargo/git":/usr/local/cargo/git:Z \
  -e CARGO_TARGET_DIR=/src/target/compat \
  docker.io/library/rust:1-bookworm bash -c '
    apt-get update -qq && apt-get install -y -qq --no-install-recommends \
      pkg-config libx11-dev libxcursor-dev libxcb1-dev libxcb-icccm4-dev libx11-xcb-dev \
      libxcb-dri2-0-dev libgl-dev libxrandr-dev libxi-dev libwayland-dev libxkbcommon-dev libasound2-dev >/dev/null
    cargo xtask bundle session_drummer_plugin --release && cargo build --release -p session-drummer'
