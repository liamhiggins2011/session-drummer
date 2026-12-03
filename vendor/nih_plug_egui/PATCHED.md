# Patched copy of nih_plug_egui

From https://github.com/robbert-vdh/nih-plug at de421011f41a6d10fc8c7a6084e4f4dee0143683
(ISC licence, see LICENSE). Two changes, both for Session Drummer's "UI size" setting:

1. `EguiState::set_requested_size` is public, so changing the UI size can resize the
   plug-in window to match.
2. `ResizableWindow` converts the dragged corner position from egui points to logical
   pixels (`* zoom_factor`). Without it, dragging the corner of a zoomed UI resizes
   the window to the wrong size.

The dependency on `nih_plug` points at the same git source instead of `..`.
Drop this folder and the `[patch]` in ../../Cargo.toml once upstream has both.
