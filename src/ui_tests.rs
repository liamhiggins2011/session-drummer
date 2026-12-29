//! Drives the real window without a screen: clicks its buttons and compares
//! pictures of it with the ones in `tests/snapshots`. See `tests/README.md`.

use crate::engine::{Engine, Shared};
use crate::groove::{Ending, STYLES};
use crate::softrender::Painter;
use crate::ui::{App, LoopMode, BASE_SIZE, MIN_SIZE};
use eframe::egui::{self, accesskit::Role, Key, Modifiers};
use egui_kittest::{Harness, TestRenderer, kittest::Queryable};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Pictures come from the app's own CPU painter, so no graphics card is
/// needed and every computer draws the same.
struct Cpu(Painter);

impl TestRenderer for Cpu {
    fn handle_delta(&mut self, delta: &egui::TexturesDelta) {
        self.0.textures(delta);
    }

    fn render(&mut self, ctx: &egui::Context, out: &egui::FullOutput) -> Result<image::RgbaImage, String> {
        let size = ctx.screen_rect().size() * out.pixels_per_point;
        let img = self.0.paint(size.x as usize, size.y as usize, ctx.tessellate(out.shapes.clone(), out.pixels_per_point));
        let pixels = img.pixels.iter().flat_map(|p| p.to_array()).collect();
        image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, pixels).ok_or_else(|| "wrong picture size".into())
    }
}

/// A home folder for the tests, so they never touch your settings or music.
fn home() -> &'static PathBuf {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("session-drummer-tests-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // SAFETY: only Rust code in this process reads the environment, through std's lock
        unsafe { std::env::set_var("HOME", &dir) };
        dir
    })
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < end, "gave up waiting: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

struct Window {
    h: Harness<'static, App>,
    shared: Arc<Mutex<Shared>>,
}

impl Window {
    fn open(size: (f32, f32)) -> Window {
        home();
        let engine = Engine::new(false);
        let shared = engine.shared.clone();
        // "screenshot" mode: no MIDI ports and no saved presets
        let app = App::new(engine, Some(String::new()));
        wait_until("the built-in kit", || {
            let sh = shared.lock().unwrap();
            sh.samples.is_some() && !sh.sound_on
        });
        let mut styled = false;
        let h = Harness::builder().with_size(size).renderer(Cpu(Painter::default())).build_state(
            move |ctx, app: &mut App| {
                if !std::mem::replace(&mut styled, true) {
                    crate::style(ctx);
                }
                app.draw(ctx);
            },
            app,
        );
        let mut w = Window { h, shared };
        w.h.run_steps(3);
        w
    }

    fn click(&mut self, label: &str) {
        let node = self.h.get_all_by_label(label).next().unwrap();
        assert!(!node.is_disabled(), "{label} is greyed out");
        node.simulate_click();
        self.h.run_steps(3);
    }

    fn app(&self) -> &App {
        self.h.state()
    }

    fn names(&self) -> Vec<String> {
        self.app().sections.iter().map(|s| s.name.clone()).collect()
    }

    fn playing(&self) -> bool {
        self.shared.lock().unwrap().playing
    }

    /// Labels of the buttons and checkboxes that can be pressed now.
    fn pressable(&self) -> Vec<String> {
        self.h
            .get_all_by(|n| matches!(n.role(), Role::Button | Role::CheckBox | Role::RadioButton) && !n.is_disabled())
            .filter_map(|n| n.label())
            .collect()
    }
}

#[test]
fn play_button_and_space_bar_start_and_stop() {
    let mut w = Window::open(BASE_SIZE);
    let start = w.shared.lock().unwrap().pos;
    w.click("▶  Play");
    assert!(w.playing());
    wait_until("the song to move", || w.shared.lock().unwrap().pos > start);
    w.click("■  Stop");
    assert!(!w.playing());
    w.h.press_key(Key::Space);
    w.h.run_steps(2);
    assert!(w.playing());
    w.h.press_key(Key::Space);
    w.h.run_steps(2);
    assert!(!w.playing());
}

#[test]
fn sections_can_be_added_moved_removed_and_undone() {
    let mut w = Window::open(BASE_SIZE);
    let before = w.names();
    w.click("+ Add section");
    let added = w.names();
    assert_eq!(added.len(), before.len() + 1);
    w.click("Undo");
    assert_eq!(w.names(), before);
    w.click("Redo");
    assert_eq!(w.names(), added);
    w.click("Undo");
    let sel = w.app().save().sel;
    let mut moved = before.clone();
    moved.swap(sel - 1, sel);
    w.click("◀ Move left");
    assert_eq!(w.names(), moved);
    w.click("Move right ▶");
    assert_eq!(w.names(), before);
    w.h.press_key_modifiers(Modifiers::COMMAND, Key::Z);
    w.h.run_steps(3);
    assert_ne!(w.names(), before, "Ctrl+Z undoes the last move");
}

#[test]
fn the_last_section_cannot_be_removed() {
    let mut w = Window::open(BASE_SIZE);
    for _ in 0..w.names().len() + 2 {
        w.click("Remove");
    }
    assert_eq!(w.names().len(), 1);
    assert!(!w.app().events.is_empty(), "the section left still plays");
}

#[test]
fn copied_settings_paste_onto_another_section() {
    let mut w = Window::open(BASE_SIZE);
    // the second section is selected at the start; adding one selects the new one
    w.click("Stop hit");
    w.click("Copy settings");
    let copied = w.app().sections[1].perf.clone();
    w.click("Move right ▶");
    w.click("Loud Chorus");
    assert_ne!(w.app().sections[2].perf, copied);
    w.click("Paste settings");
    let pasted = &w.app().sections[2].perf;
    assert_eq!((pasted.complexity, pasted.loudness), (copied.complexity, copied.loudness));
}

const NATURAL: &str = "Natural playing (whole song)";

/// One switch for the whole song, and one step to undo.
#[test]
fn natural_playing_is_one_switch_for_the_song() {
    let mut w = Window::open(BASE_SIZE);
    let is = |w: &Window, on: bool| w.app().sections.iter().all(|s| s.perf.natural == on) && w.shared.lock().unwrap().natural == on;
    assert!(is(&w, true), "new songs have it on");
    w.click("Copy settings");
    w.click(NATURAL);
    assert!(is(&w, false));
    w.click("Undo");
    assert!(is(&w, true));
    w.click("Redo");
    w.click("Paste settings");
    w.click("+ Add section");
    assert!(is(&w, false), "pasting or adding a section doesn't change it");
}

/// Songs saved before 0.11 don't have the setting: they open and save with it
/// off.
#[test]
fn old_songs_open_with_natural_playing_off() {
    let mut w = Window::open(BASE_SIZE);
    let mut old = serde_json::to_value(w.app().save()).unwrap();
    for s in old["sections"].as_array_mut().unwrap() {
        s["perf"].as_object_mut().unwrap().remove("natural");
    }
    w.h.state_mut().restore(&serde_json::from_value(old).unwrap());
    w.h.run_steps(3);
    assert!(!w.shared.lock().unwrap().natural);
    assert!(w.app().save().sections.iter().all(|s| !s.perf.natural));
}

/// Library presets change the selected section only, undo takes them back, and
/// "Surprise me" always brings something else.
#[test]
fn library_presets_play_on_the_selected_section() {
    let mut w = Window::open(MIN_SIZE);
    let before = w.app().save().sections;
    let sel = w.app().save().sel;
    w.click("More presets…");
    w.click("Tom Grooves");
    w.click("Ritual\nToms and congas, no snare or kick");
    let after = w.app().save().sections;
    for (i, (a, b)) in before.iter().zip(&after).enumerate() {
        assert_eq!(a.perf != b.perf, i == sel, "section {i}");
    }
    assert!(!after[sel].perf.kick_snare.on && after[sel].perf.perc.on);
    w.click("Undo");
    assert!(w.app().save().sections[sel].perf == before[sel].perf);
    for _ in 0..20 {
        let was = w.app().save().sections[sel].perf.clone();
        w.click("Surprise me");
        assert!(w.app().save().sections[sel].perf != was);
    }
}

const HATS_FILLS: &str = "New beats, hats and fills";

/// Songs from 0.11 have Natural playing but not the 0.12 hats and fills: they
/// open and save as they were, and one click brings them up to date.
#[test]
fn songs_from_0_11_open_with_their_own_hats_and_fills() {
    let mut w = Window::open(BASE_SIZE);
    assert!(w.app().sections.iter().all(|s| s.perf.new_hands()), "new songs have them");
    let mut old = serde_json::to_value(w.app().save()).unwrap();
    for s in old["sections"].as_array_mut().unwrap() {
        s["perf"].as_object_mut().unwrap().remove("hats_fills");
    }
    assert!(w.app().save().clear, "new songs have the clearer mix");
    assert!(w.app().save().studio, "and the Studio Kit");
    old.as_object_mut().unwrap().remove("clear");
    old.as_object_mut().unwrap().remove("studio");
    w.h.state_mut().restore(&serde_json::from_value(old).unwrap());
    w.h.run_steps(3);
    assert!(w.app().save().sections.iter().all(|s| s.perf.natural && !s.perf.hats_fills));
    assert!(!w.app().save().clear, "and the kit is mixed as it was");
    assert!(!w.app().save().studio, "and is the one the song was made with");
    w.click("+ Add section");
    assert!(w.app().sections.iter().all(|s| !s.perf.hats_fills), "adding a section doesn't change it");
    w.click(HATS_FILLS);
    assert!(w.app().sections.iter().all(|s| s.perf.new_hands()));
    w.click("Undo");
    assert!(w.app().sections.iter().all(|s| !s.perf.hats_fills));
}

#[test]
fn section_buttons_change_the_section() {
    let mut w = Window::open(BASE_SIZE);
    let hits = |w: &Window| w.app().events.iter().map(|e| (e.tick, e.piece.idx(), e.vel)).collect::<Vec<_>>();
    let (seed, before) = (w.app().sections[1].seed, hits(&w));
    w.click("🎲  New take");
    assert_ne!(w.app().sections[1].seed, seed);
    assert_ne!(hits(&w), before, "a new take plays differently");
    w.click("Stop hit");
    assert_eq!(w.app().sections[1].perf.ending, Ending::Stop);
    let count_in = w.app().sections[1].perf.count_in;
    w.click("Count-in");
    assert_eq!(w.app().sections[1].perf.count_in, !count_in);
    w.click("Whole song");
    assert!(w.app().save().loop_mode == LoopMode::Song);
}

#[test]
fn quick_save_writes_the_song_as_midi() {
    let mut w = Window::open(BASE_SIZE);
    w.click("Quick save to Music folder");
    let dir = home().join("Music").join("Session Drummer");
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path()).collect();
    let mid = files.iter().find(|f| f.extension().is_some_and(|e| e == "mid")).expect("no MIDI file");
    let bytes = std::fs::read(mid).unwrap();
    assert!(bytes.starts_with(b"MThd"));
    assert!(bytes.len() > 1000, "only {} bytes", bytes.len());
}

/// Every drummer's page draws, and the song it makes has hits.
#[test]
fn every_drummer_opens() {
    let mut w = Window::open(BASE_SIZE);
    let mut song = w.app().save();
    for s in STYLES.iter() {
        song.drummer = s.drummer.to_string();
        w.h.state_mut().restore(&song);
        w.h.run_steps(2);
        assert_eq!(w.app().save().drummer, s.drummer);
        assert!(!w.app().events.is_empty(), "{} plays nothing", s.drummer);
    }
}

/// The first screen has the few things a new user needs, they work, and the
/// rest is one click away without losing anything.
#[test]
fn simple_screen_has_the_steps_and_leads_to_the_rest() {
    let mut w = Window::open(MIN_SIZE);
    let all = w.pressable().len();
    w.click("Simple");
    let few = w.pressable().len();
    assert!(few * 3 < all * 2, "{few} of {all} controls are still there");
    assert!(w.h.query_by_label("Ghost notes").is_none());
    let (drummer, seed) = (w.app().save().drummer, w.app().sections[1].seed);
    w.click("Jazz");
    w.click("🎲  Play it differently");
    assert_ne!(w.app().sections[1].seed, seed);
    w.click("Loud Chorus");
    let song = w.app().sections.clone();
    w.click("More controls…");
    assert!(w.h.query_by_label("Ghost notes").is_some());
    assert!(w.app().sections == song && w.app().save().drummer == drummer);
}

/// Press everything, twice round, in each view. Nothing may crash.
#[test]
fn every_button_can_be_pressed() {
    // these open a system file window, or go online
    let skip = |l: &str| l.contains("MIDI…") || ["Listen to a song…", "Choose sample folder…", "Auto-map from kit file…", "Describe the sound…", "Choose a song…", "Simple", "All controls", "More controls…"].contains(&l);
    let mut pressed = std::collections::BTreeSet::new();
    for view in ["Kit", "Mixer", "Find by pattern…", "Drum map: General MIDI", "Simple"] {
        let mut w = Window::open(BASE_SIZE);
        w.click(view);
        for _ in 0..2 {
            for label in w.pressable() {
                // an earlier press may have taken it away
                let there = w.h.query_all_by_label(&label).next().is_some_and(|n| !n.is_disabled());
                if there && !skip(&label) {
                    w.click(&label);
                    pressed.insert(label);
                }
            }
        }
        assert!(!w.app().sections.is_empty());
        let _ = w.app().save();
    }
    assert!(pressed.len() > 60, "only pressed {}: {pressed:?}", pressed.len());
}

/// Nothing to press runs off the side of the window, even at its smallest.
#[test]
fn buttons_fit_across_the_window() {
    for size in [BASE_SIZE, MIN_SIZE] {
        for view in ["Kit", "Mixer", "Simple"] {
            let mut w = Window::open(size);
            w.click(view);
            for n in w.h.get_all_by(|n| matches!(n.role(), Role::Button | Role::CheckBox | Role::ComboBox | Role::Slider)) {
                let r = n.raw_bounds().unwrap();
                assert!(r.x0 >= 0.0 && r.x1 <= size.0 as f64, "{view} at {size:?}: {:?} spans {:.0}–{:.0}", n.label(), r.x0, r.x1);
            }
        }
    }
}

/// Meant to change the look? `UPDATE_SNAPSHOTS=1 cargo test pictures`, then
/// look at the new pictures before committing them.
#[test]
fn pictures_of_the_window_match() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (name, size, view) in [
        ("main", BASE_SIZE, "Kit"),
        ("smallest", MIN_SIZE, "Kit"),
        ("mixer", BASE_SIZE, "Mixer"),
        ("find-by-pattern", BASE_SIZE, "Find by pattern…"),
        ("drum-map", BASE_SIZE, "Drum map: General MIDI"),
        ("preset-library", MIN_SIZE, "More presets…"),
        ("simple", BASE_SIZE, "Simple"),
        ("simple-smallest", MIN_SIZE, "Simple"),
    ] {
        let mut w = Window::open(size);
        w.click(view);
        // move the mouse away, so nothing is lit up or showing a tip
        w.h.input_mut().events.push(egui::Event::PointerGone);
        w.h.run_steps(8);
        results.add(egui_kittest::try_image_snapshot(&w.h.render().unwrap(), name));
    }
    results.unwrap();
}
