# Tests

| What | Where | Run it |
|---|---|---|
| Grooves, listening, file formats | next to the code in `src/` | `cargo test` |
| The window: buttons, undo, pictures | `src/ui_tests.rs` | `cargo test ui_tests` |
| The sound of the finished plug-in | `tests/sound/` | below |

GitHub runs all of them on every push.

## The window

[egui_kittest](https://github.com/emilk/egui/tree/main/crates/egui_kittest)
clicks the real window without a screen. It's then painted by our own CPU
painter (`src/softrender.rs`) and compared with the pictures in
`tests/snapshots/`. A difference fails the test and leaves a `.diff.png` there.

If you meant to change the look, store new pictures and check them before
committing:

    UPDATE_SNAPSHOTS=1 cargo test pictures

## The sound

[DawDreamer](https://github.com/DBraun/DawDreamer) loads the built VST3 and
plays songs through it, much faster than real time.

    cargo xtask bundle session_drummer_plugin --release
    uv run --no-project -p 3.13 --with-requirements tests/sound/requirements.txt python -m pytest -n 4 tests/sound

It checks every drummer for silence, clipping and gaps; the snare against the
DAW's beat at several tempos, sample rates and buffer sizes; mutes; endings; and
three songs against stored levels (`reference.json`, within 1 dB).

If you meant to change the sound, listen to it first, then store the new levels:

    UPDATE_REFERENCE=1 uv run --no-project -p 3.13 --with-requirements tests/sound/requirements.txt python -m pytest tests/sound -k reference -n 0

A test marked `xfail` is a known problem. When it's fixed, that test starts
failing to tell you to remove the mark.

Neither suite touches your own settings or music: both use a temporary home folder.
