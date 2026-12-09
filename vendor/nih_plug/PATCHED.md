# Patched copy of nih_plug

From https://github.com/robbert-vdh/nih-plug at de421011f41a6d10fc8c7a6084e4f4dee0143683
(ISC licence, see LICENSE). Only `src/`, `nih_plug_derive/` and a trimmed
`Cargo.toml` (no workspace, profiles or dev-dependencies) are kept. Two changes,
both in `src/wrapper/clap/wrapper.rs`, both found by clap-validator:

1. `ext_state_load` refuses a state whose length prefix is over 256 MiB instead of
   allocating it. A corrupt or foreign state blob used to abort the host
   ("memory allocation of 1025222176999353387 bytes failed", test
   `state-invalid-random`).
2. `set_state_inner` asks the host to rescan parameter values after loading a
   state (`CLAP_PARAM_RESCAN_VALUES`), so CLAP hosts don't keep showing the old
   automation values (tests `state-reproducibility-*`).

Drop this folder and its line in the `[patch]` in ../../Cargo.toml once upstream
has both.
