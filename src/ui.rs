//! The Session Drummer window, shared by the standalone app and the plug-in editor.

use crate::engine::{self, Engine, MidiMsg, PortChoice};
use crate::groove::*;
use crate::dialog::{Answer, Ask, Dialog};
use crate::{describe, drummap, listen, midifile, samples, synth};
use crate::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::sync::Arc;
use std::time::Duration;

const BG: Color32 = Color32::from_rgb(0x26, 0x26, 0x29);
const PANEL: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x21);
const CARD: Color32 = Color32::from_rgb(0x32, 0x32, 0x36);
const LINE: Color32 = Color32::from_rgb(0x44, 0x44, 0x4a);
const TEXT: Color32 = Color32::from_rgb(0xe8, 0xe8, 0xea);
const DIM: Color32 = Color32::from_rgb(0x98, 0x98, 0xa0);
const ACCENT: Color32 = Color32::from_rgb(0xf2, 0xc1, 0x3d);

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LoopMode {
    Section,
    Song,
}

const SECTION_NAMES: [&str; 8] = ["Intro", "Verse", "Pre-Chorus", "Chorus", "Bridge", "Breakdown", "Solo", "Outro"];

pub struct App {
    pub engine: Engine,
    style: usize,
    genre: usize,
    pub sections: Vec<Section>,
    rendered_for: Option<(usize, Vec<Section>, u32)>,
    pub events: Arc<Vec<Ev>>,
    /// What the player loops: the whole song, or one section's hits on their own.
    play_events: Arc<Vec<Ev>>,
    play_for: Option<(usize, LoopMode, usize)>,
    sel: usize,
    pub tempo: f32,
    loop_mode: LoopMode,
    ports: Vec<String>,
    port: PortChoice,
    status: String,
    /// Plug-in only: the host lets us set its tempo (REAPER).
    pub host_can_set_tempo: bool,
    /// Plug-in only: a tempo for the host to take on, picked up by the plug-in.
    pub host_tempo_request: Option<f32>,
    /// Plug-in only: something for the Listen input, picked up by the plug-in.
    pub listen_cmd: Option<ListenCmd>,
    /// A tempo just asked of the host, shown until the host reports it.
    tempo_hold: Option<(f32, std::time::Instant)>,
    /// A file window that's open (its answer comes on a later frame).
    dialog: Option<Dialog>,
    pub shot: Option<String>,
    sample_status: std::sync::Arc<std::sync::Mutex<String>>,
    hat_file: Option<std::path::PathBuf>,
    pub frames: u32,
    pub shot_sent: bool,
    mixer_view: bool,
    /// The first screen: listen, pick a drummer, shape it. Off: every control.
    simple: bool,
    /// "Listen to a song": what was heard, the analysis in flight, the
    /// section lengths last sliced from it, and a boundary being dragged.
    heard: Option<listen::Heard>,
    listen_job: Option<ListenJob>,
    listen_layout: Vec<u32>,
    drag_edge: Option<usize>,
    /// Section settings copied with "Copy settings", for "Paste settings".
    clip: Option<Perf>,
    /// "Find by pattern": the window and the kick and snare drawn in it.
    find_open: bool,
    find_kick: [bool; 16],
    find_snare: [bool; 16],
    /// The preset library: the window, the group shown and what was typed.
    presets_open: bool,
    presets_group: usize,
    presets_search: String,
    /// Undo / redo of song edits (the section list as it was before each change).
    undo: Vec<Vec<Section>>,
    redo: Vec<Vec<Section>>,
    committed: Vec<Section>,
    /// Your own presets (shared by the app and the plug-in) and the name box.
    user_presets: Vec<UserPreset>,
    preset_name: String,
    /// Size of the whole UI (1 = normal); smaller fits small laptop screens.
    pub zoom: f32,
    applied_zoom: Option<f32>,
    /// Pattern view: which bar of the selected section is shown, and whether it
    /// follows the playhead.
    pat_bar: u32,
    pat_follow: bool,
    pat_sel: usize,
    /// Drum map editor window, your saved maps, and the name box.
    map_open: bool,
    drum_maps: Vec<DrumMapPreset>,
    map_name: String,
    /// What the last auto-map did, shown next to its button.
    map_note: String,
    /// "Describe the sound": the window, which brain answers, the chat so
    /// far, and a request in flight.
    desc_open: bool,
    desc: describe::Settings,
    desc_conv: Arc<std::sync::Mutex<describe::Conversation>>,
    desc_log: Vec<(bool, String)>,
    desc_input: String,
    desc_pending: Option<describe::Pending>,
    desc_key: String,
    desc_models: Option<Arc<std::sync::Mutex<Option<Result<Vec<String>, String>>>>>,
    /// Which local model and drummer were last warmed up.
    desc_warm: Option<(String, usize)>,
}

/// Choices for the UI size setting.
const ZOOMS: [f32; 7] = [0.65, 0.75, 0.85, 1.0, 1.1, 1.25, 1.5];
/// Window size at UI size 100% (logical pixels), and the smallest it can be.
pub const BASE_SIZE: (f32, f32) = (1320.0, 840.0);
pub const MIN_SIZE: (f32, f32) = (1180.0, 760.0);

/// A section's performance settings saved under a name.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct UserPreset {
    pub name: String,
    /// The drummer it was made with (shown as a hint; it works with any).
    pub drummer: String,
    pub perf: Perf,
}

fn presets_file() -> Option<std::path::PathBuf> {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok()?;
    Some(std::path::Path::new(&home).join(".config").join("session-drummer").join("presets.json"))
}

/// There once the full set of controls was asked for, so it opens again next time.
fn all_controls_file() -> Option<std::path::PathBuf> {
    presets_file().map(|f| f.with_file_name("all-controls"))
}

/// A named drum map you saved (the note for each drum, in `Piece` order).
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct DrumMapPreset {
    pub name: String,
    pub notes: Vec<u8>,
}

fn drum_maps_file() -> Option<std::path::PathBuf> {
    presets_file().map(|f| f.with_file_name("drum-maps.json"))
}

pub fn load_drum_maps() -> Vec<DrumMapPreset> {
    drum_maps_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

fn store_drum_maps(list: &[DrumMapPreset]) -> Result<(), String> {
    let f = drum_maps_file().ok_or("no home folder")?;
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&f, serde_json::to_string_pretty(list).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Automatic remapping: read drum plug-in key maps (`note name` per line), match
/// the names to our drums and save each as a named map. Returns the maps read, the
/// files that weren't drum kits, and whether saving worked.
pub fn add_kit_maps(files: &[std::path::PathBuf]) -> (Vec<drummap::AutoMap>, Vec<String>, Result<(), String>) {
    let mut list = load_drum_maps();
    let mut maps = Vec::new();
    let mut skipped = Vec::new();
    for f in files {
        let stem = f.file_stem().map(|s| s.to_string_lossy().replace('-', " ")).unwrap_or_default();
        let parsed = std::fs::read(f).ok().map(|b| String::from_utf8_lossy(&b).into_owned()).and_then(|t| drummap::parse(&t, &stem));
        let Some(m) = parsed else {
            skipped.push(f.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
            continue;
        };
        list.retain(|p| p.name != m.name);
        list.push(DrumMapPreset { name: m.name.clone(), notes: m.map.to_vec() });
        maps.push(m);
    }
    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let saved = if maps.is_empty() { Ok(()) } else { store_drum_maps(&list) };
    (maps, skipped, saved)
}

fn map_from(notes: &[u8]) -> DrumMap {
    let mut m = gm_map();
    for (d, n) in m.iter_mut().zip(notes) {
        *d = (*n).min(127);
    }
    m
}

pub fn load_user_presets() -> Vec<UserPreset> {
    presets_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

fn store_user_presets(list: &[UserPreset]) -> Result<(), String> {
    let f = presets_file().ok_or("no home folder")?;
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(&f, json).map_err(|e| e.to_string())
}

/// Use a saved preset on a section, keeping how that section starts and ends
/// and the song's "Natural playing" switch.
pub fn apply_user_preset(perf: &mut Perf, pr: &UserPreset) {
    let was = perf.clone();
    *perf = pr.perf.clone();
    (perf.crash_entry, perf.count_in, perf.ending) = (was.crash_entry, was.count_in, was.ending);
    perf.play_as(&was);
}

const UNDO_DEPTH: usize = 200;

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Saved {
    pub drummer: String,
    pub sections: Vec<Section>,
    pub sel: usize,
    pub tempo: f32,
    pub loop_mode: LoopMode,
    pub loop_on: bool,
    pub kit: usize,
    pub era: usize,
    pub volume: f32,
    pub sound_on: bool,
    pub midi_on: bool,
    pub follow_host: bool,
    #[serde(default)]
    pub hat_mode: u8,
    #[serde(default)]
    pub hat_file: Option<String>,
    #[serde(default)]
    pub mix: Option<[synth::Channel; 6]>,
    #[serde(default)]
    pub zoom: Option<f32>,
    /// MIDI note per drum (Piece order); absent = General MIDI.
    #[serde(default)]
    pub drum_map: Option<Vec<u8>>,
    /// What "Listen to a song" heard, if the song came from a recording.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<listen::Heard>,
    /// Plug-in: listening to the Listen input (off for songs from 0.9 and before).
    #[serde(default)]
    pub listen_live: bool,
    /// Plays the Studio Kit; songs from before 0.12 were made with the Classic Kit.
    #[serde(default)]
    pub studio: bool,
    /// The clearer mix of the Classic Kit (off for songs from before 0.12).
    #[serde(default)]
    pub clear: bool,
}

/// Plug-in only: what the window asks of the Listen input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ListenCmd {
    /// Listening was turned on: get the capture buffer ready.
    Ready,
    /// Learn the song from what was heard so far.
    Learn,
    /// Forget what was heard.
    Forget,
}

type ListenJob = Arc<std::sync::Mutex<Option<Result<(listen::Heard, Vec<f32>, f32), String>>>>;

pub fn default_song(style: &Style) -> Vec<Section> {
    let mk = |name: &str, bars: u32, x: f32, y: f32, fills: f32, cym: u8, seed: u64, f: &dyn Fn(&mut Perf)| {
        let mut perf = Perf::for_style(style);
        perf.complexity = x;
        perf.loudness = y;
        perf.fills = fills;
        perf.cymbals.var = cym.max(perf.cymbals.var);
        f(&mut perf);
        Section { name: name.into(), bars, perf, seed, meter: Meter::Four, edits: Vec::new(), follow: Vec::new(), nudge: Vec::new(), phrase_ends: Vec::new(), level: Vec::new(), rests: Vec::new() }
    };
    vec![
        mk("Intro", 4, 0.3, 0.4, 0.3, 0, 11, &|_| {}),
        mk("Verse", 8, 0.45, 0.5, 0.4, 1, 22, &|_| {}),
        mk("Chorus", 8, 0.6, 0.85, 0.55, 3, 33, &|p| p.perc.on = true),
        mk("Verse", 8, 0.5, 0.55, 0.45, 1, 44, &|_| {}),
        mk("Chorus", 8, 0.65, 0.9, 0.6, 3, 55, &|p| p.perc.on = true),
        mk("Bridge", 4, 0.35, 0.45, 0.5, 1, 66, &|p| p.feel = TimeFeel::Half),
        mk("Outro", 4, 0.7, 0.95, 0.95, 4, 77, &|_| {}),
    ]
}

impl App {
    pub fn new(engine: Engine, shot: Option<String>) -> App {
        // decode the built-in hi-hat now, not on the audio thread
        let _ = samples::builtin_closed_hat();
        // start with the heavy grunge drummer and a quiet-verse / loud-chorus song
        let style = STYLES.iter().position(|s| s.drummer == "Rhett").unwrap_or(0);
        let mut sections = default_song(&STYLES[style]);
        let pr = &STYLES[style].presets;
        for sec in sections.iter_mut() {
            let i = match sec.name.as_str() {
                "Intro" => 3,
                "Verse" => 0,
                "Chorus" => 1,
                "Bridge" => 2,
                _ => 5,
            };
            apply_preset(&mut sec.perf, &pr[i]);
            if sec.name == "Outro" {
                sec.perf.ending = Ending::Stop;
            }
        }
        let port = if shot.is_none() && cfg!(unix) && !engine::PLUGIN { PortChoice::Virtual } else { PortChoice::Off };
        let user_presets = if shot.is_none() { load_user_presets() } else { Vec::new() };
        if !engine::PLUGIN {
            let _ = engine.midi.send(MidiMsg::SetPort(port.clone()));
        }
        let mut app = App {
            engine,
            style,
            genre: GENRES.iter().position(|g| *g == STYLES[style].genre).unwrap_or(0),
            sections,
            rendered_for: None,
            events: Arc::new(Vec::new()),
            play_events: Arc::new(Vec::new()),
            play_for: None,
            sel: 1,
            tempo: STYLES[style].tempo,
            loop_mode: LoopMode::Section,
            ports: if shot.is_none() && !engine::PLUGIN { engine::list_ports() } else { Vec::new() },
            port,
            status: String::new(),
            host_can_set_tempo: false,
            host_tempo_request: None,
            listen_cmd: None,
            tempo_hold: None,
            dialog: None,
            shot,
            sample_status: std::sync::Arc::new(std::sync::Mutex::new(String::new())),
            hat_file: None,
            frames: 0,
            shot_sent: false,
            mixer_view: false,
            simple: false,
            heard: None,
            listen_job: None,
            listen_layout: Vec::new(),
            drag_edge: None,
            clip: None,
            find_open: false,
            presets_open: false,
            presets_group: 0,
            presets_search: String::new(),
            find_kick: [false; 16],
            find_snare: [false; 16],
            undo: Vec::new(),
            redo: Vec::new(),
            committed: Vec::new(),
            user_presets,
            preset_name: String::new(),
            zoom: 1.0,
            applied_zoom: None,
            pat_bar: 0,
            pat_follow: true,
            pat_sel: 0,
            map_open: false,
            drum_maps: load_drum_maps(),
            map_name: String::new(),
            map_note: String::new(),
            desc_open: false,
            desc: describe::Settings::load(),
            desc_conv: Arc::new(std::sync::Mutex::new(describe::Conversation::default())),
            desc_log: Vec::new(),
            desc_input: String::new(),
            desc_pending: None,
            desc_key: String::new(),
            desc_models: None,
            desc_warm: None,
        };
        // screenshots of the mixer page (`SESSION_DRUMMER_VIEW=mixer --screenshot …`)
        app.mixer_view = app.shot.is_some() && std::env::var("SESSION_DRUMMER_VIEW").map(|v| v == "mixer").unwrap_or(false);
        app.map_open = app.shot.is_some() && std::env::var("SESSION_DRUMMER_VIEW").map(|v| v == "drummap").unwrap_or(false);
        app.desc_open = app.shot.is_some() && std::env::var("SESSION_DRUMMER_VIEW").map(|v| v == "describe").unwrap_or(false);
        app.simple = match app.shot {
            Some(_) => std::env::var("SESSION_DRUMMER_VIEW").is_ok_and(|v| v == "simple"),
            None => !all_controls_file().is_some_and(|f| f.exists()),
        };
        // …and at another UI size (`SESSION_DRUMMER_ZOOM=0.75`)
        if let Some(z) = app.shot.as_ref().and_then(|_| std::env::var("SESSION_DRUMMER_ZOOM").ok()).and_then(|z| z.parse::<f32>().ok()) {
            app.zoom = z;
        }
        if engine::PLUGIN {
            // inside a DAW the drummer plays the arrangement along with the
            // timeline, once through, instead of looping one section
            app.loop_mode = LoopMode::Song;
            app.engine.shared.lock().unwrap().loop_on = false;
        }
        // screenshots of a heard song (`SESSION_DRUMMER_LISTEN=song.wav --screenshot …`)
        if app.shot.is_some()
            && let Ok(p) = std::env::var("SESSION_DRUMMER_LISTEN") {
                let p = std::path::PathBuf::from(p);
                match (listen::analyse(&p, None), samples::decode_song(&p, 900.0)) {
                    (Ok(h), Some((st, sr))) => {
                        app.apply_heard(h, &st, sr);
                        app.sel = 1.min(app.sections.len() - 1);
                    }
                    (r, _) => eprintln!("SESSION_DRUMMER_LISTEN: {:?}", r.err()),
                }
            }
        // screenshots of the pattern search (`SESSION_DRUMMER_FIND=1 --screenshot …`)
        if app.shot.is_some() && std::env::var("SESSION_DRUMMER_FIND").is_ok() {
            app.find_open = true;
            for i in [0, 7, 8, 10] {
                app.find_kick[i] = true;
            }
            for i in [4, 12] {
                app.find_snare[i] = true;
            }
        }
        app.committed = app.sections.clone();
        app.sync();
        // the folder the user chose last time, otherwise the kit built into the program
        app.load_samples(samples::find_default());
        app
    }

    /// Everything needed to bring the drummer back exactly as it was (saved in DAW projects).
    pub fn save(&self) -> Saved {
        let sh = self.engine.shared.lock().unwrap();
        Saved {
            drummer: self.st().drummer.to_string(),
            sections: self.sections.clone(),
            sel: self.sel,
            tempo: self.tempo,
            loop_mode: self.loop_mode,
            loop_on: sh.loop_on,
            kit: sh.kit,
            era: sh.era,
            volume: sh.volume,
            sound_on: sh.sound_on,
            midi_on: sh.midi_on,
            follow_host: sh.follow_host,
            hat_mode: sh.hat_mode,
            hat_file: self.hat_file.as_ref().map(|p| p.display().to_string()),
            mix: Some(sh.mix),
            zoom: Some(self.zoom),
            drum_map: (sh.drum_map != gm_map()).then(|| sh.drum_map.to_vec()),
            heard: self.heard.clone(),
            listen_live: sh.listen.on,
            clear: sh.clear,
            studio: sh.studio,
        }
    }

    pub fn restore(&mut self, s: &Saved) {
        if s.sections.is_empty() {
            return;
        }
        if let Some(i) = STYLES.iter().position(|st| st.drummer == s.drummer) {
            self.style = i;
            self.genre = GENRES.iter().position(|g| *g == STYLES[i].genre).unwrap_or(0);
        }
        self.set_studio(s.studio);
        self.sections = s.sections.clone();
        self.committed = self.sections.clone();
        self.undo.clear();
        self.redo.clear();
        self.sel = s.sel.min(self.sections.len() - 1);
        self.tempo = s.tempo;
        self.loop_mode = s.loop_mode;
        {
            let mut sh = self.engine.shared.lock().unwrap();
            sh.loop_on = s.loop_on;
            sh.kit = s.kit.min(synth::KITS.len() - 1);
            sh.era = s.era.min(synth::ERAS.len() - 1);
            sh.volume = s.volume;
            sh.clear = s.clear;
            sh.sound_on = s.sound_on;
            sh.midi_on = s.midi_on;
            sh.follow_host = s.follow_host;
            if let Some(m) = s.mix {
                sh.mix = m;
            }
            sh.drum_map = gm_map();
            if let Some(m) = &s.drum_map {
                for (d, n) in sh.drum_map.iter_mut().zip(m) {
                    *d = (*n).min(127);
                }
            }
        }
        if let Some(z) = s.zoom {
            self.zoom = z.clamp(ZOOMS[0], ZOOMS[ZOOMS.len() - 1]);
        }
        let file = s.hat_file.as_ref().map(std::path::PathBuf::from);
        self.set_hat(s.hat_mode, file);
        self.heard = s.heard.clone();
        self.listen_layout = self.sections.iter().map(|s| s.bars).collect();
        self.engine.shared.lock().unwrap().listen.on = s.listen_live;
        self.load_song_audio();
        self.sync();
    }

    /// Put the heard recording back under the drums (after a restart).
    fn load_song_audio(&self) {
        let shared = self.engine.shared.clone();
        let Some(h) = self.heard.clone().filter(|h| !h.live) else {
            shared.lock().unwrap().song = None;
            return;
        };
        std::thread::spawn(move || {
            if let Some((st, sr)) = samples::decode_song(&h.source, 15.0 * 60.0) {
                shared.lock().unwrap().song = Some(Arc::new(crate::player::SongAudio::new(&st, sr, h.grid(), h.tempo)));
            }
        });
    }

    /// Analyse a recording on a worker thread (`tempo` forces the tempo).
    fn start_listen(&mut self, path: std::path::PathBuf, tempo: Option<f32>) {
        let job: ListenJob = Arc::new(std::sync::Mutex::new(None));
        let out = job.clone();
        std::thread::spawn(move || {
            let r = listen::analyse(&path, tempo).and_then(|h| {
                let (st, sr) = samples::decode_song(&path, 15.0 * 60.0).ok_or("Couldn't read that file as audio")?;
                Ok((h, st, sr))
            });
            *out.lock().unwrap() = Some(r.map_err(|e| e.to_string()));
        });
        self.listen_job = Some(job);
        self.status = "Listening…".into();
    }

    /// Lay the song out from what was heard and play the recording along.
    fn apply_heard(&mut self, h: listen::Heard, stereo: &[f32], sr: f32) {
        self.sections = self.listened_sections(&h);
        self.listen_layout = self.sections.iter().map(|s| s.bars).collect();
        self.sel = 0;
        self.tempo = h.tempo;
        {
            let mut sh = self.engine.shared.lock().unwrap();
            sh.song = Some(Arc::new(crate::player::SongAudio::new(stereo, sr, h.grid(), h.tempo)));
            sh.song_on = true;
            sh.follow_host = false;
            sh.seek = Some(0.0);
        }
        self.loop_mode = LoopMode::Song;
        let name = h.source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.status = format!("Heard {name}: {:.1} bpm, {} bars, {} sections. Drag a boundary on the song to fix it.", h.tempo, h.bars(), h.sections.len());
        self.heard = Some(h);
    }

    /// Show a message in the status line.
    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
    }

    /// Plug-in: lay the song out from what the Listen input heard. Bar 1 is
    /// the host's bar 1 and the tempo stays the host's. Learning again keeps
    /// the settings of every section that is still there under the same name;
    /// only its length and heard bars follow the song.
    pub fn apply_live(&mut self, h: listen::Heard) {
        let mut sections = self.listened_sections(&h);
        if self.heard.as_ref().is_some_and(|o| o.live) {
            for (i, s) in sections.iter_mut().enumerate() {
                if let Some(old) = self.sections.get(i).filter(|o| o.name == s.name) {
                    s.perf = old.perf.clone();
                    s.seed = old.seed;
                    s.edits = old.edits.clone();
                    s.meter = old.meter;
                }
            }
        }
        self.sections = sections;
        listen::reslice(&h, &mut self.sections);
        self.listen_layout = self.sections.iter().map(|s| s.bars).collect();
        self.sel = self.sel.min(self.sections.len() - 1);
        self.loop_mode = LoopMode::Song;
        self.status = format!("Learned the song: {} bars, {} sections. Drag a boundary on the song to fix it.", h.bars(), h.sections.len());
        self.heard = Some(h);
        self.sync();
    }

    /// Plug-in: the LISTEN row (the Listen input's state and controls).
    fn listen_row(&mut self, ui: &mut egui::Ui) {
        let (st, playing) = {
            let sh = self.engine.shared.lock().unwrap();
            (sh.listen, sh.playing)
        };
        let learned = self.heard.as_ref().filter(|h| h.live).map(|h| (h.bars(), h.sections.len()));
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("LISTEN").small().strong().color(DIM));
            if !st.can {
                ui.label(egui::RichText::new("The MIDI version has no audio to listen to: use Session Drummer or Session Drummer FX for that").small().color(DIM));
                return;
            }
            let mut on = st.on;
            let tip = if st.own_input {
                "Listen to this track as the DAW plays it, and lay the song's sections out to match"
            } else {
                "Listen to the band on the Listen input as the DAW plays, and lay the song's sections out to match"
            };
            if ui.checkbox(&mut on, egui::RichText::new("Listen to the song").small()).on_hover_text(tip).changed() {
                self.engine.shared.lock().unwrap().listen.on = on;
                if on {
                    self.listen_cmd = Some(ListenCmd::Ready);
                }
            }
            if on {
                // input meter: -60..0 dB
                let (r, _) = ui.allocate_exact_size(Vec2::new(46.0, 6.0), Sense::hover());
                let db = 20.0 * st.level.max(1e-6).log10();
                let f = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
                ui.painter().rect_filled(r, 2.0, CARD);
                ui.painter().rect_filled(egui::Rect::from_min_size(r.min, Vec2::new(r.width() * f, r.height())), 2.0, ACCENT);
            }
            let msg = if !on {
                learned.map(|(b, n)| format!("Learned {b} bars · {n} sections")).unwrap_or_default()
            } else if st.learning {
                "Learning…".to_string()
            } else if st.covered == 0 || (playing && st.level < 1e-4 && st.new_bars == 0) {
                if st.own_input {
                    "Waiting for sound: play the DAW and the drummer listens to this track".to_string()
                } else {
                    format!(
                        "Waiting for sound on the Listen input (in REAPER, send the band to channels {} of this track)",
                        if st.vst3 { "1–2" } else { "3–4" }
                    )
                }
            } else if playing {
                format!("Hearing… bar {}, {} bars new. It learns when you stop.", st.bar + 1, st.new_bars)
            } else if let Some((b, n)) = learned {
                format!("Learned {b} bars · {n} sections")
            } else {
                format!("Heard {} bars. Play at least {} for it to learn.", st.covered, listen::live::MIN_NEW_BARS)
            };
            ui.label(egui::RichText::new(msg).small().color(DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if (learned.is_some() || st.covered > 0)
                    && ui.small_button("Forget").on_hover_text("Forget what was heard; the sections stay as they are").clicked()
                {
                    self.listen_cmd = Some(ListenCmd::Forget);
                    if learned.is_some() {
                        self.forget_heard();
                    }
                }
                if on {
                    let label = if learned.is_some() { "Learn again" } else { "Learn now" };
                    if ui.add_enabled(st.covered >= 2 && !st.learning, egui::Button::new(label).small()).on_hover_text("Work out the song's sections from what was heard so far").clicked() {
                        self.listen_cmd = Some(ListenCmd::Learn);
                    }
                }
            });
        });
    }

    /// The heard song's tempo, bar by bar, at the speed set now (empty = one
    /// tempo): a saved MIDI file then lines up with the recording.
    fn tempo_map(&self) -> Vec<(u32, f32)> {
        let Some(h) = &self.heard else { return Vec::new() };
        h.tempo_map().into_iter().map(|(t, bpm)| (t, bpm * self.tempo / h.tempo)).collect()
    }

    /// Standalone app: which electronic kit plays the drum sounds.
    fn pads_menu(&mut self, ui: &mut egui::Ui) {
        use crate::player::PadChoice;
        let short = |n: &str| n.split(':').next().unwrap_or(n).to_string();
        let mut sh = self.engine.shared.lock().unwrap();
        let pads = &mut sh.pads;
        ui.label(egui::RichText::new("My kit").color(DIM)).on_hover_text("Play an electronic drum kit, plugged in by USB or MIDI, on these drum sounds");
        let label = match (&pads.connected, &pads.choice) {
            (Some(n), _) => short(n),
            (None, PadChoice::Off) => "Off".into(),
            _ => "None found".into(),
        };
        let inputs = pads.inputs.clone();
        egui::ComboBox::from_id_salt("pads").width(110.0).truncate().selected_text(label).show_ui(ui, |ui| {
            ui.selectable_value(&mut pads.choice, PadChoice::Auto, "Find it for me");
            ui.selectable_value(&mut pads.choice, PadChoice::Off, "Off");
            for n in inputs {
                let text = short(&n);
                ui.selectable_value(&mut pads.choice, PadChoice::Port(n), text);
            }
        });
    }

    /// Stop using what was heard; the sections stay as they are.
    fn forget_heard(&mut self) {
        self.heard = None;
        for s in self.sections.iter_mut() {
            s.follow.clear();
            s.nudge.clear();
            s.phrase_ends.clear();
            s.level.clear();
            s.rests.clear();
            s.perf.follow_rhythm = false;
        }
        self.engine.shared.lock().unwrap().song = None;
    }

    /// Finished analysis, and keeping each section's heard bars in step
    /// with its length.
    fn listen_poll(&mut self) {
        let done = self.listen_job.as_ref().and_then(|j| j.lock().unwrap().take());
        if let Some(r) = done {
            self.listen_job = None;
            match r {
                Ok((h, st, sr)) => self.apply_heard(h, &st, sr),
                Err(e) => self.status = e,
            }
        }
        if let Some(h) = &self.heard {
            let layout: Vec<u32> = self.sections.iter().map(|s| s.bars).collect();
            if layout != self.listen_layout {
                listen::reslice(h, &mut self.sections);
                self.listen_layout = layout;
            }
        }
    }

    /// The row under the timeline once a song has been heard.
    fn heard_row(&mut self, ui: &mut egui::Ui) {
        if engine::PLUGIN {
            self.listen_row(ui);
        }
        let Some(h) = self.heard.clone().filter(|h| !h.live) else { return };
        ui.horizontal(|ui| {
            let name = h.source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            ui.label(egui::RichText::new("HEARD").small().strong().color(DIM));
            ui.label(egui::RichText::new(&name).small().color(TEXT)).on_hover_text(h.source.display().to_string());
            ui.label(egui::RichText::new(format!("{:.1} bpm · {}/4", h.tempo, h.beats_per_bar)).small().color(DIM));
            let busy = self.listen_job.is_some();
            if let Some(alt) = h.alt_tempo {
                let b = egui::Button::new(egui::RichText::new(format!("or {alt:.0} bpm?")).small().color(Color32::BLACK)).fill(ACCENT);
                if ui.add_enabled(!busy, b).on_hover_text(format!("This song could be counted at {:.0} or {alt:.0} bpm. Click to use {alt:.0}.", h.tempo)).clicked() {
                    self.start_listen(h.source.clone(), Some(alt));
                }
            }
            if ui.add_enabled(!busy, egui::Button::new("½×").small()).on_hover_text("It locked onto double time: listen again at half this tempo").clicked() {
                self.start_listen(h.source.clone(), Some(h.tempo / 2.0));
            }
            if ui.add_enabled(!busy, egui::Button::new("2×").small()).on_hover_text("It locked onto half time: listen again at twice this tempo").clicked() {
                self.start_listen(h.source.clone(), Some(h.tempo * 2.0));
            }
            if !h.steady() {
                ui.label(egui::RichText::new("free tempo").small().color(Color32::from_rgb(230, 160, 90)))
                    .on_hover_text("This wasn't played to a click, so the drummer follows its tempo bar by bar. A saved MIDI file carries those tempo changes too: let your DAW import them to line it up with the recording");
            }
            ui.add_space(8.0);
            let mut sh = self.engine.shared.lock().unwrap();
            ui.checkbox(&mut sh.song_on, egui::RichText::new("Play with song").small()).on_hover_text("Play the recording under the drums");
            ui.add(egui::Slider::new(&mut sh.song_vol, 0.0..=1.0).show_value(false)).on_hover_text("Song volume");
            drop(sh);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Forget").on_hover_text("Stop using this recording; the sections stay as they are").clicked() {
                    self.forget_heard();
                }
            });
        });
    }

    /// Re-render notes and push them to the player (used when no window is open).
    pub fn refresh(&mut self) {
        self.sync();
    }

    /// Choose where the closed hi-hat sound comes from.
    fn set_hat(&mut self, mode: u8, file: Option<std::path::PathBuf>) {
        let mut mode = mode.min(samples::HAT_CUSTOM);
        let layers = match mode {
            samples::HAT_BUILTIN => Some(samples::builtin_closed_hat()),
            samples::HAT_CUSTOM => match file.as_deref().map(samples::load_one_shot) {
                Some(Ok(l)) => {
                    self.hat_file = file;
                    Some(l)
                }
                Some(Err(e)) => {
                    self.status = format!("Couldn't use that hi-hat sample: {e}");
                    mode = self.engine.shared.lock().unwrap().hat_mode;
                    return self.set_hat(if mode == samples::HAT_CUSTOM { samples::HAT_KIT } else { mode }, None);
                }
                None => return,
            },
            _ => None,
        };
        let mut sh = self.engine.shared.lock().unwrap();
        sh.hat_mode = mode;
        sh.hat_layers = layers;
    }

    /// Load a folder of drum recordings, or the built-in kit with `None`.
    fn load_samples(&mut self, folder: Option<std::path::PathBuf>) {
        let status = self.sample_status.clone();
        let shared = self.engine.shared.clone();
        *status.lock().unwrap() = match &folder {
            Some(f) => format!("Loading drum recordings from {}…", f.display()),
            None => "Loading the built-in kit…".into(),
        };
        std::thread::spawn(move || {
            let own = || {
                let studio = shared.lock().unwrap().studio;
                if studio { samples::studio() } else { samples::builtin() }
            };
            let perc = samples::builtin_perc();
            shared.lock().unwrap().perc = Some(perc);
            let res = match &folder {
                Some(f) => samples::load(f).map(Arc::new),
                None => own(),
            };
            match res {
                Ok(kit) => {
                    *status.lock().unwrap() = format!("{} · {} drums · {} recordings", kit.name, kit.drums, kit.files);
                    match &folder {
                        Some(f) => samples::remember(f),
                        None => samples::forget(),
                    }
                    let mut sh = shared.lock().unwrap();
                    // a song that wants the other kit may have been opened meanwhile
                    if !kit.builtin || kit.studio == sh.studio {
                        sh.samples = Some(kit);
                    }
                }
                Err(e) => {
                    let what = folder.as_ref().map(|f| f.display().to_string()).unwrap_or_else(|| "the built-in kit".into());
                    *status.lock().unwrap() = format!("Couldn't use {what}: {e}");
                    // a broken folder: fall back to the kit that always works
                    if folder.is_some()
                        && let Ok(kit) = own() {
                            shared.lock().unwrap().samples = Some(kit);
                        }
                }
            }
        });
    }

    /// Is the song played the 0.11 way (`Perf::natural`)? Every section agrees.
    fn natural(&self) -> bool {
        self.sections.first().is_none_or(|s| s.perf.natural)
    }

    /// Turn "Natural playing" on or off for the whole song.
    pub fn set_natural(&mut self, on: bool) {
        for s in self.sections.iter_mut().filter(|s| s.perf.natural != on) {
            s.perf.natural = on;
        }
    }

    /// Does the song use the 0.12 hi-hats and fills? Every section agrees.
    fn hats_fills(&self) -> bool {
        self.sections.first().is_none_or(|s| s.perf.hats_fills)
    }

    /// Turn the 0.12 hi-hats and fills on or off for the whole song.
    pub fn set_hats_fills(&mut self, on: bool) {
        for s in self.sections.iter_mut().filter(|s| s.perf.hats_fills != on) {
            s.perf.hats_fills = on;
        }
    }

    /// Switch between the simple first screen and every control, and remember it.
    pub fn set_simple(&mut self, on: bool) {
        self.simple = on;
        if self.shot.is_none()
            && let Some(f) = all_controls_file() {
                if on {
                    let _ = std::fs::remove_file(f);
                } else {
                    let _ = f.parent().map(std::fs::create_dir_all);
                    let _ = std::fs::write(f, "");
                }
            }
    }

    /// Which kit plays when no sample folder is chosen: the Studio or the Classic Kit.
    pub fn set_studio(&mut self, on: bool) {
        let was = std::mem::replace(&mut self.engine.shared.lock().unwrap().studio, on);
        if was != on && samples::find_default().is_none() {
            self.load_samples(None);
        }
    }

    /// Use the clearer 0.12 mix of the Classic Kit?
    #[allow(dead_code)] // the plug-in needs it
    pub fn set_clear(&mut self, on: bool) {
        self.engine.shared.lock().unwrap().clear = on;
    }

    /// The song laid out from what was heard; the whole-song switches stay as they were.
    fn listened_sections(&self, h: &listen::Heard) -> Vec<Section> {
        let mut sections = listen::to_sections(h, self.st());
        if let Some(was) = self.sections.first() {
            sections.iter_mut().for_each(|s| s.perf.play_as(&was.perf));
        }
        sections
    }

    fn st(&self) -> &'static Style {
        &STYLES[self.style]
    }

    /// Change the song's tempo. Following a DAW, the DAW's tempo is changed
    /// instead when it allows it (REAPER); otherwise says to change it there.
    /// False when the tempo couldn't be changed.
    fn set_tempo(&mut self, t: f32) -> bool {
        let t = t.clamp(40.0, 240.0);
        let following = { let sh = self.engine.shared.lock().unwrap(); sh.follow_host && sh.host_tempo.is_some() };
        if following {
            if !self.host_can_set_tempo {
                self.status = format!("Set your DAW's tempo to {t:.0} bpm: the drummer follows it (or untick Follow host transport)");
                return false;
            }
            self.host_tempo_request = Some(t);
            self.tempo_hold = Some((t, std::time::Instant::now()));
        }
        self.tempo = t;
        true
    }

    fn range(&self) -> (u32, u32) {
        match self.loop_mode {
            LoopMode::Section => section_range(&self.sections, self.sel),
            LoopMode::Song => (0, song_ticks(&self.sections)),
        }
    }

    /// Re-render notes when anything changed, and push settings to the engine.
    fn sync(&mut self) {
        // flams depend on the tempo; re-render per whole bpm, not every drag pixel
        let bpm = self.tempo.round() as u32;
        let key = (self.style, self.sections.clone(), bpm);
        if self.rendered_for.as_ref() != Some(&key) {
            self.events = Arc::new(render_song_at(self.st(), &self.sections, bpm as f32));
            self.rendered_for = Some(key);
        }
        let play_key = (Arc::as_ptr(&self.events) as usize, self.loop_mode, self.sel);
        if self.play_for.map(|k| k.0) != Some(play_key.0) {
            // every section on its own, for MIDI cues from the DAW
            let tracks: Vec<_> = (0..self.sections.len())
                .map(|i| (section_range(&self.sections, i), Arc::new(section_events(&self.events, &self.sections, i))))
                .collect();
            let tracks = Arc::new(tracks);
            let mut sh = self.engine.shared.lock().unwrap();
            if let Some(c) = sh.cue.as_mut() {
                match tracks.get(c.section) {
                    Some((range, ev)) => {
                        c.range = *range;
                        c.events = ev.clone();
                    }
                    None => sh.cue = None,
                }
            }
            sh.cue_tracks = tracks;
        }
        if self.play_for != Some(play_key) {
            self.play_events = match self.loop_mode {
                LoopMode::Song => self.events.clone(),
                LoopMode::Section => Arc::new(section_events(&self.events, &self.sections, self.sel)),
            };
            self.play_for = Some(play_key);
        }
        let range = self.range();
        let mut sh = self.engine.shared.lock().unwrap();
        if let (true, Some(t)) = (sh.follow_host, sh.host_tempo) {
            // keep showing a tempo we just asked the host for until it arrives
            match self.tempo_hold {
                Some((want, at)) if (want - t).abs() > 0.01 && at.elapsed() < Duration::from_millis(1500) => self.tempo = want,
                _ => {
                    self.tempo_hold = None;
                    self.tempo = t;
                }
            }
        }
        if !Arc::ptr_eq(&sh.events, &self.play_events) {
            sh.events = self.play_events.clone();
        }
        sh.tempo = self.tempo;
        sh.big = self.st().big_snare;
        sh.sound = synth::sound_of(self.st().drummer);
        sh.natural = self.natural();
        if sh.range != range {
            sh.range = range;
            if sh.pos < range.0 as f64 || sh.pos >= range.1 as f64 {
                sh.seek = Some(range.0 as f64);
            }
        }
    }

    fn undo_edit(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.sections, prev));
            self.after_history();
        }
    }

    fn redo_edit(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.sections, next));
            self.after_history();
        }
    }

    fn after_history(&mut self) {
        self.committed = self.sections.clone();
        self.sel = self.sel.min(self.sections.len() - 1);
        self.status = format!("Undo: {} step(s) · Redo: {}", self.undo.len(), self.redo.len());
    }

    fn set_style(&mut self, i: usize) {
        self.style = i;
        let s = &STYLES[i];
        for sec in self.sections.iter_mut() {
            sec.perf.swing = s.swing;
            sec.perf.perc_kind = s.perc;
            sec.perf.hihat.on = !s.ride_default;
            if s.ride_default {
                sec.perf.cymbals.on = true;
            }
        }
        self.engine.shared.lock().unwrap().kit = s.kit;
    }

    fn toggle_play(&mut self) {
        let range = self.range();
        let mut sh = self.engine.shared.lock().unwrap();
        sh.playing = !sh.playing;
        if sh.playing {
            if sh.pos < range.0 as f64 || sh.pos >= range.1 as f64 {
                sh.seek = Some(range.0 as f64);
            }
        } else {
            let _ = self.engine.midi.send(MidiMsg::AllOff);
        }
    }

    fn export(&mut self, ctx: &egui::Context, whole: bool, quick: bool) {
        let range = if whole { (0, song_ticks(&self.sections)) } else { section_range(&self.sections, self.sel) };
        let what = if whole { "Song".to_string() } else { self.sections[self.sel].name.clone() };
        let name = format!("{} - {} - {} bpm.mid", self.st().drummer, what, self.tempo.round());
        let clip;
        let evs: &[Ev] = if whole {
            &self.events
        } else {
            clip = section_events(&self.events, &self.sections, self.sel);
            &clip
        };
        let map = self.engine.shared.lock().unwrap().drum_map;
        let bytes = midifile::write(evs, range, self.tempo, &format!("{} drums", self.st().drummer), &meter_changes(&self.sections, range), &map, &self.tempo_map());
        if quick {
            self.quick_save(&name, &bytes);
        } else {
            self.ask_file(ctx, Ask::SaveMidi(name, bytes));
        }
    }

    /// Save into Music/Session Drummer without asking where.
    fn quick_save(&mut self, name: &str, bytes: &[u8]) {
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_else(|_| ".".into());
        let dir = std::path::Path::new(&home).join("Music").join("Session Drummer");
        let _ = std::fs::create_dir_all(&dir);
        self.save_midi(&dir.join(name), bytes);
    }

    fn save_midi(&mut self, p: &std::path::Path, bytes: &[u8]) {
        self.status = match std::fs::write(p, bytes) {
            Ok(_) => format!("Saved {} — drag it onto a drum track in your DAW", p.display()),
            Err(e) => format!("Couldn't save: {e}"),
        };
    }

    /// Open a file window (one at a time); `dialog_poll` acts on the answer.
    fn ask_file(&mut self, ctx: &egui::Context, ask: Ask) {
        if self.dialog.is_some() {
            self.status = "A file window is already open".into();
            return;
        }
        let ctx = ctx.clone();
        self.dialog = Some(Dialog::open(ask, move || ctx.request_repaint()));
    }

    fn dialog_poll(&mut self) {
        let Some(answer) = self.dialog.as_mut().and_then(|d| d.poll()) else { return };
        self.dialog = None;
        let (ask, mut files) = match answer {
            Answer::Cancelled => return,
            Answer::Failed(Ask::SaveMidi(name, bytes)) => return self.quick_save(&name, &bytes),
            Answer::Failed(_) => {
                self.status = "Couldn't open a file window here".into();
                return;
            }
            Answer::Files(ask, files) => (ask, files),
        };
        match ask {
            Ask::SaveMidi(_, bytes) => self.save_midi(&files[0], &bytes),
            Ask::Song => self.start_listen(files.remove(0), None),
            Ask::SampleFolder => {
                self.load_samples(Some(files.remove(0)));
                self.engine.shared.lock().unwrap().kit = 0;
            }
            Ask::Hat => {
                self.set_hat(samples::HAT_CUSTOM, Some(files.remove(0)));
                self.engine.shared.lock().unwrap().audition.push((Piece::HatClosed, 100));
            }
            Ask::DrumMaps => {
                if let Some(m) = self.import_kit_maps(&files) {
                    self.engine.shared.lock().unwrap().drum_map = m;
                }
            }
        }
    }

    pub fn draw(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| self.draw_in(ui));
    }

    /// The whole window inside `ui` (the plug-in wraps it in a resizable frame).
    pub fn draw_in(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        self.apply_zoom(ctx);
        self.dialog_poll();
        self.drum_map_window(ctx);
        self.describe_window(ctx);
        self.find_window(ctx);
        self.presets_window(ctx);
        self.listen_poll();
        if !ctx.wants_keyboard_input() {
            // take the key so a focused button doesn't also get "clicked" by it
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                self.toggle_play();
            }
            let redo = ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z) || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
            });
            if redo {
                self.redo_edit();
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                self.undo_edit();
            }
        }
        let (playing, pos, clock, last_hit, audio_ok, level) = {
            let sh = self.engine.shared.lock().unwrap();
            (sh.playing, sh.pos, sh.clock, sh.last_hit, sh.audio_ok, sh.level)
        };

        // ---------- transport ----------
        egui::TopBottomPanel::top("transport")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(14, 10)))
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                    logo(ui.painter(), r);
                    ui.label(egui::RichText::new("Session Drummer").size(19.0).strong().color(TEXT));
                    ui.add_space(10.0);
                    let mut simple = self.simple;
                    ui.selectable_value(&mut simple, true, "Simple").on_hover_text("Just the steps: listen to a song, pick a drummer, make it yours");
                    ui.selectable_value(&mut simple, false, "All controls").on_hover_text("Every slider, the beat grid, drum sounds and the mixer");
                    if simple != self.simple {
                        self.set_simple(simple);
                    }
                    ui.add_space(10.0);
                    let label = if playing { "■  Stop" } else { "▶  Play" };
                    let b = egui::Button::new(egui::RichText::new(label).size(15.0).strong().color(if playing { Color32::BLACK } else { TEXT }))
                        .fill(if playing { ACCENT } else { CARD })
                        .min_size(Vec2::new(96.0, 30.0));
                    if ui.add(b).on_hover_text("Space bar also works").clicked() {
                        self.toggle_play();
                    }
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Loop").color(DIM));
                    ui.selectable_value(&mut self.loop_mode, LoopMode::Section, "Section");
                    ui.selectable_value(&mut self.loop_mode, LoopMode::Song, "Whole song");
                    let mut loop_on = self.engine.shared.lock().unwrap().loop_on;
                    if !self.simple && ui.checkbox(&mut loop_on, "Repeat").changed() {
                        self.engine.shared.lock().unwrap().loop_on = loop_on;
                    }
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Tempo").color(DIM));
                    let host = { let sh = self.engine.shared.lock().unwrap(); sh.follow_host && sh.host_tempo.is_some() };
                    if host && self.host_can_set_tempo {
                        // changes REAPER's tempo; the drummer follows it back
                        let mut t = self.tempo;
                        let r = ui
                            .add(egui::DragValue::new(&mut t).range(40.0..=240.0).speed(0.5).suffix(" bpm").fixed_decimals(0))
                            .on_hover_text("Following the host's tempo. Changing it here changes the project tempo.");
                        if r.dragged() && r.changed() {
                            // show it while dragging; one tempo change (and undo step) when let go
                            self.tempo_hold = Some((t, std::time::Instant::now()));
                            self.tempo = t;
                        } else if r.drag_stopped() || (r.changed() && !r.dragged()) {
                            self.set_tempo(t);
                        }
                    } else if host {
                        ui.label(egui::RichText::new(format!("{:.0} bpm", self.tempo)).color(TEXT))
                            .on_hover_text("Following the host's tempo: change it in your DAW, or untick Follow host transport");
                    } else {
                        ui.add(egui::DragValue::new(&mut self.tempo).range(40.0..=240.0).speed(0.5).suffix(" bpm").fixed_decimals(0));
                    }
                    // bar.beat, counting through sections of any time signature
                    let (si, sbar, bstart, m) = locate(&self.sections, pos as u32);
                    let bar = self.sections[..si].iter().map(|s| s.bars).sum::<u32>() + sbar + 1;
                    let beat_len = if m.eighths() { PPQ / 2 } else { PPQ };
                    let beat = ((pos - bstart as f64).max(0.0) / beat_len as f64) as u32 + 1;
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Bar").color(DIM));
                    ui.label(egui::RichText::new(format!("{bar}.{beat}")).monospace().size(16.0).color(ACCENT))
                        .on_hover_text("Song position: bar.beat");
                    let cue = self.engine.shared.lock().unwrap().cue.as_ref().map(|c| c.section);
                    if let Some(s) = cue.and_then(|i| self.sections.get(i)) {
                        ui.label(egui::RichText::new(format!("MIDI → {}", s.name)).strong().color(ACCENT))
                            .on_hover_text("A note on this track picked this section. It loops until the next section note, or until you stop the DAW.");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut sh = self.engine.shared.lock().unwrap();
                        meter(ui, level);
                        ui.add(egui::Slider::new(&mut sh.volume, 0.0..=1.5).show_value(false)).on_hover_text("Volume of the built-in kit");
                        ui.checkbox(&mut sh.sound_on, "Built-in sound")
                            .on_hover_text("Play the drums here. Turn off to send only MIDI to another drum plug-in.");
                        if !self.simple {
                            let mut kit = sh.kit;
                            egui::ComboBox::from_id_salt("kit").selected_text(synth::KITS[kit]).show_ui(ui, |ui| {
                                for (i, k) in synth::KITS.iter().enumerate() {
                                    ui.selectable_value(&mut kit, i, *k);
                                }
                            });
                            sh.kit = kit;
                        }
                        if !audio_ok && self.shot.is_none() {
                            ui.label(egui::RichText::new("no sound card").color(Color32::from_rgb(230, 120, 90)));
                        }
                    });
                });
            });

        // ---------- song timeline ----------
        egui::TopBottomPanel::top("timeline")
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(14, 8)))
            .show_inside(ui, |ui| {
                self.timeline(ui, pos, playing);
                if !self.simple {
                    self.heard_row(ui);
                }
            });

        // ---------- bottom: getting it into a DAW ----------
        egui::TopBottomPanel::bottom("daw")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(14, 9)))
            .show_inside(ui, |ui| self.daw_bar(ui));

        if self.simple {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(14)))
                .show_inside(ui, |ui| egui::ScrollArea::vertical().id_salt("simple-scroll").show(ui, |ui| self.simple_screen(ui)));
        } else {
            self.all_controls(ui, pos, playing, clock, &last_hit);
        }

        // one undo step per finished gesture, not one per pixel of a drag
        if self.sections != self.committed && !ctx.input(|i| i.pointer.any_down()) {
            let before = std::mem::replace(&mut self.committed, self.sections.clone());
            self.undo.push(before);
            if self.undo.len() > UNDO_DEPTH {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        self.sync();
        ctx.request_repaint_after(Duration::from_millis(16));
    }

    /// Drummers on the left, the selected section in the middle, drum sounds on the right.
    fn all_controls(&mut self, ui: &mut egui::Ui, pos: f64, playing: bool, clock: f64, last_hit: &[f64; NPIECE]) {
        // ---------- library ----------
        egui::SidePanel::left("library")
            .exact_width(290.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::same(12)))
            .show_inside(ui, |ui| egui::ScrollArea::vertical().id_salt("library-scroll").show(ui, |ui| self.library(ui)));

        // ---------- kit ----------
        egui::SidePanel::right("kit")
            .exact_width(392.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::same(12)))
            .show_inside(ui, |ui| egui::ScrollArea::vertical().id_salt("kit-scroll").show(ui, |ui| self.kit_panel(ui, clock, last_hit)));

        // ---------- performance editor ----------
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(14)))
            .show_inside(ui, |ui| egui::ScrollArea::vertical().id_salt("editor-scroll").show(ui, |ui| self.editor(ui, pos, playing)));
    }

    /// The first screen: what a new user needs, in the order they need it.
    fn simple_screen(&mut self, ui: &mut egui::Ui) {
        let card = || egui::Frame::new().fill(PANEL).corner_radius(10.0).inner_margin(egui::Margin::same(16));
        let step = |ui: &mut egui::Ui, n: &str, title: &str, hint: &str| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 13.0, ACCENT);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, n, FontId::proportional(15.0), Color32::BLACK);
            ui.label(egui::RichText::new(title).size(17.0).strong().color(TEXT));
            ui.label(egui::RichText::new(hint).color(DIM));
        };
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                step(ui, "1", "Listen to a song", if engine::PLUGIN { "Play your song through once and the drummer learns it." } else { "Your own recording, with or without drums. The drummer finds the tempo and the parts." });
                if !engine::PLUGIN {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let busy = self.listen_job.is_some();
                        let label = if busy { "Listening…" } else if self.heard.is_some() { "Another song…" } else { "Choose a song…" };
                        let b = egui::Button::new(egui::RichText::new(label).size(15.0).strong().color(Color32::BLACK)).fill(ACCENT).min_size(Vec2::new(170.0, 34.0));
                        if ui.add_enabled(!busy, b).clicked() {
                            self.ask_file(ui.ctx(), Ask::Song);
                        }
                    });
                }
            });
            if engine::PLUGIN || self.heard.is_some() {
                ui.add_space(6.0);
                self.heard_row(ui);
            } else {
                ui.label(egui::RichText::new("No recording? Skip this: there's a song laid out above, ready to play.").small().color(DIM));
            }
        });
        ui.add_space(10.0);
        let gap = 10.0;
        let (all, tall) = (ui.available_width(), (ui.available_height() - 34.0).max(380.0));
        let right = 520.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            card().show(ui, |ui| {
                ui.set_width(all - right - gap - 64.0);
                ui.set_min_height(tall);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| step(ui, "2", "Pick a drummer", "Each has their own beats, feel and drum kit."));
                    ui.add_space(8.0);
                    self.genres(ui);
                    ui.add_space(8.0);
                    let genre = GENRES[self.genre];
                    for (i, _) in STYLES.iter().enumerate().filter(|(_, s)| s.genre == genre) {
                        self.drummer_card(ui, i);
                    }
                    self.about_drummer(ui);
                });
            });
            card().show(ui, |ui| {
                ui.set_width(right);
                ui.set_min_height(tall);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| step(ui, "3", "Make it yours", "Click a part of the song above, then:"));
                    ui.add_space(8.0);
                    let sel = self.sel;
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(format!("How the {} is played", self.sections[sel].name)).color(DIM));
                            let perf = &mut self.sections[sel].perf;
                            xy_pad(ui, 210.0, &mut perf.complexity, &mut perf.loudness);
                        });
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new("Or pick a ready-made one").color(DIM));
                            self.quick_presets(ui);
                            ui.add_space(8.0);
                            let new = egui::Button::new(egui::RichText::new("🎲  Play it differently").size(14.0)).min_size(Vec2::new(260.0, 34.0)).fill(CARD);
                            if ui.add(new).on_hover_text("Same settings, a fresh performance").clicked() {
                                self.new_take();
                            }
                        });
                    });
                    ui.add_space(12.0);
                    if ui.button("More controls…").on_hover_text("Every slider, the beat grid, drum sounds and the mixer").clicked() {
                        self.set_simple(false);
                    }
                });
            });
        });
    }

    /// The selected section again with the same settings, played afresh.
    fn new_take(&mut self) {
        let sec = &mut self.sections[self.sel];
        sec.seed = sec.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    }

    /// Scale the whole UI. Ctrl +/- (egui's own zoom keys) change the setting too.
    fn apply_zoom(&mut self, ctx: &egui::Context) {
        if let Some(a) = self.applied_zoom
            && (ctx.zoom_factor() - a).abs() > 1e-3
        {
            self.zoom = ctx.zoom_factor();
            self.applied_zoom = Some(self.zoom);
            return;
        }
        if self.applied_zoom.is_some_and(|a| (a - self.zoom).abs() < 1e-3) {
            return;
        }
        ctx.set_zoom_factor(self.zoom);
        self.applied_zoom = Some(self.zoom);
        if !engine::PLUGIN && self.shot.is_none() {
            // sizes are in points, which already include the zoom
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(MIN_SIZE.0, MIN_SIZE.1)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(BASE_SIZE.0, BASE_SIZE.1)));
        }
    }

    fn timeline(&mut self, ui: &mut egui::Ui, pos: f64, playing: bool) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("SONG").small().strong().color(DIM));
            ui.label(egui::RichText::new(format!("{} bars", self.sections.iter().map(|s| s.bars).sum::<u32>())).small().color(DIM));
            ui.add_space(10.0);
            if self.simple {
                ui.label(egui::RichText::new("click a part to work on it").small().color(DIM));
            } else {
                let b = egui::Button::new(egui::RichText::new("Describe the sound…").small().color(if self.desc_open { Color32::BLACK } else { TEXT }))
                    .fill(if self.desc_open { ACCENT } else { CARD });
                if ui.add(b).on_hover_text("Say what you want in your own words (\"a laid-back 70s chorus with more ghost notes\") and the drummer's controls change to match").clicked() {
                    self.desc_open = !self.desc_open;
                }
                if !engine::PLUGIN {
                    if self.listen_job.is_some() {
                        ui.add(egui::Spinner::new().size(12.0));
                        ui.label(egui::RichText::new("Listening…").small().color(DIM));
                    } else if ui
                        .add(egui::Button::new(egui::RichText::new("Listen to a song…").small().color(TEXT)).fill(CARD))
                        .on_hover_text("Pick a recording (a mix, a demo without drums, or a bass stem). The drummer hears its tempo, sections and energy, and lays the song out to match.")
                        .clicked()
                    {
                        self.ask_file(ui.ctx(), Ask::Song);
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!self.redo.is_empty(), egui::Button::new("Redo").small()).on_hover_text("Ctrl+Shift+Z").clicked() {
                    self.redo_edit();
                }
                if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("Undo").small()).on_hover_text("Ctrl+Z").clicked() {
                    self.undo_edit();
                }
                ui.add_space(8.0);
                if ui.small_button("Remove").clicked() && self.sections.len() > 1 {
                    self.sections.remove(self.sel);
                    self.sel = self.sel.min(self.sections.len() - 1);
                }
                if !self.simple {
                    if ui.small_button("Move right ▶").on_hover_text("Move the selected section later in the song").clicked() && self.sel + 1 < self.sections.len() {
                        self.sections.swap(self.sel, self.sel + 1);
                        self.sel += 1;
                    }
                    if ui.small_button("◀ Move left").on_hover_text("Move the selected section earlier in the song").clicked() && self.sel > 0 {
                        self.sections.swap(self.sel, self.sel - 1);
                        self.sel -= 1;
                    }
                    let paste = egui::Button::new("Paste settings").small();
                    if ui.add_enabled(self.clip.is_some(), paste)
                        .on_hover_text("Give the selected section the copied settings (feel, fills, sliders, parts). Its length, time signature and hand edits stay.")
                        .clicked()
                        && let Some(p) = &self.clip {
                            let mut p = p.clone();
                            p.play_as(&self.sections[self.sel].perf);
                            self.sections[self.sel].perf = p;
                        }
                    if ui.small_button("Copy settings").on_hover_text("Copy the selected section's settings, to paste onto another section").clicked() {
                        self.clip = Some(self.sections[self.sel].perf.clone());
                        self.status = format!("Copied the {} settings", self.sections[self.sel].name);
                    }
                }
                ui.add_space(8.0);
                if ui.small_button("+ Add section").clicked() {
                    let mut s = self.sections[self.sel].clone();
                    s.seed = s.seed.wrapping_mul(31).wrapping_add(7);
                    self.sections.insert(self.sel + 1, s);
                    self.sel += 1;
                }
            });
        });
        let total = song_ticks(&self.sections).max(1) as f32;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 6.0, PANEL);
        // section lines (x) and a boundary being dragged
        let total_f = song_ticks(&self.sections).max(1) as f64;
        let mut edges_x = Vec::new();
        {
            let mut t = 0u32;
            for sec in &self.sections[..self.sections.len() - 1] {
                t += sec.ticks();
                edges_x.push(rect.left() + rect.width() * (t as f64 / total_f) as f32);
            }
        }
        let near = resp.hover_pos().and_then(|mp| edges_x.iter().position(|&x| (x - mp.x).abs() < 5.0));
        if self.heard.is_some() && (near.is_some() || self.drag_edge.is_some()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if resp.drag_started() && self.heard.is_some() {
            self.drag_edge = resp.interact_pointer_pos().and_then(|mp| edges_x.iter().position(|&x| (x - mp.x).abs() < 5.0));
        }
        if let (Some(e), Some(mp)) = (self.drag_edge, resp.interact_pointer_pos()) {
            // move the line between sections e and e+1, a whole bar at a time
            let start: u32 = self.sections[..e].iter().map(|s| s.ticks()).sum();
            let tick = ((mp.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64 * total_f;
            let (a, b) = (&self.sections[e], &self.sections[e + 1]);
            let pair = a.bars + b.bars;
            let bar = a.meter.bar_ticks() as f64;
            let want = ((tick - start as f64) / bar).round().clamp(1.0, (pair - 1) as f64) as u32;
            if want != a.bars && a.meter == b.meter {
                self.sections[e].bars = want;
                self.sections[e + 1].bars = pair - want;
            }
        }
        if resp.drag_stopped() {
            self.drag_edge = None;
        }
        let c = self.st().color;
        let col = Color32::from_rgb(c[0], c[1], c[2]);
        let mut x = rect.left();
        for (i, s) in self.sections.iter().enumerate() {
            let w = rect.width() * s.ticks() as f32 / total;
            let r = Rect::from_min_size(Pos2::new(x + 1.5, rect.top() + 3.0), Vec2::new(w - 3.0, rect.height() - 6.0));
            let selected = i == self.sel;
            let fill = if selected { col } else { col.gamma_multiply(0.45) };
            p.rect_filled(r, 5.0, fill);
            if selected {
                p.rect_stroke(r, 5.0, Stroke::new(2.0_f32, Color32::WHITE), StrokeKind::Inside);
            }
            // little energy curve: loudness
            let h = (r.height() - 22.0) * s.perf.loudness;
            p.rect_filled(Rect::from_min_size(Pos2::new(r.left() + 6.0, r.bottom() - 5.0 - h.max(2.0)), Vec2::new(4.0, h.max(2.0))), 1.0, Color32::from_black_alpha(90));
            let tc = if selected { Color32::BLACK } else { TEXT };
            p.text(Pos2::new(r.left() + 14.0, r.top() + 10.0), Align2::LEFT_CENTER, &s.name, FontId::proportional(13.0), tc);
            p.text(Pos2::new(r.left() + 14.0, r.top() + 27.0), Align2::LEFT_CENTER, format!("{} bars", s.bars), FontId::proportional(11.0), tc.gamma_multiply(0.8));
            if engine::PLUGIN && i < cue_notes() && w > 70.0 {
                // the MIDI note that cues this section from the DAW
                p.text(Pos2::new(r.right() - 6.0, r.top() + 10.0), Align2::RIGHT_CENTER, cue_note_name(i), FontId::monospace(10.5), tc.gamma_multiply(0.7));
            }
            if resp.clicked() && self.drag_edge.is_none()
                && let Some(mp) = resp.interact_pointer_pos()
                    && r.contains(mp) {
                        self.sel = i;
                        if !playing {
                            let (a, _) = section_range(&self.sections, i);
                            self.engine.shared.lock().unwrap().seek = Some(a as f64);
                        }
                    }
            x += w;
        }
        // the heard recording's waveform across the song
        if let Some(h) = &self.heard
            && !h.peaks.is_empty() {
                let secs_per_tick = 60.0 / (h.tempo as f64 * PPQ as f64);
                // a low strip under the section names, faint enough to read through
                let mid = rect.bottom() - 7.0;
                let col = Color32::from_white_alpha(45);
                let mut x = rect.left();
                while x < rect.right() {
                    let tick = (x - rect.left()) as f64 / rect.width() as f64 * total_f;
                    let t = h.first_downbeat() as f64 + tick * secs_per_tick;
                    let i = (t / h.duration.max(0.01) as f64 * h.peaks.len() as f64) as usize;
                    if let Some(&(lo, hi)) = h.peaks.get(i) {
                        p.line_segment([Pos2::new(x, mid - hi.abs() * 4.5 - 0.5), Pos2::new(x, mid + lo.abs() * 4.5 + 0.5)], Stroke::new(1.0_f32, col));
                    }
                    x += 2.0;
                }
            }
        let px = rect.left() + rect.width() * pos as f32 / total;
        p.line_segment([Pos2::new(px, rect.top()), Pos2::new(px, rect.bottom())], Stroke::new(2.0_f32, ACCENT));
    }

    fn library(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("DRUMMERS").small().strong().color(DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let b = egui::Button::new(egui::RichText::new("Find by pattern…").small().color(if self.find_open { Color32::BLACK } else { TEXT }))
                    .fill(if self.find_open { ACCENT } else { CARD });
                if ui.add(b).on_hover_text("Draw a kick and snare beat and see which drummers play closest to it").clicked() {
                    self.find_open = !self.find_open;
                }
            });
        });
        self.genres(ui);
        ui.add_space(4.0);
        let genre = GENRES[self.genre];
        for (i, _) in STYLES.iter().enumerate().filter(|(_, s)| s.genre == genre) {
            self.drummer_card(ui, i);
        }
        self.about_drummer(ui);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("PRESETS").small().strong().color(DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let on = self.presets_open;
                let b = egui::Button::new(egui::RichText::new("More presets…").small().color(if on { Color32::BLACK } else { TEXT })).fill(if on { ACCENT } else { CARD });
                if ui.add(b).on_hover_text("A hundred ways to play the selected section, with any drummer").clicked() {
                    self.presets_open = !on;
                }
            });
        });
        ui.add_space(4.0);
        self.quick_presets(ui);
        self.my_presets(ui);
        ui.add_space(10.0);
        if ui.button("Apply this section's settings to every section").clicked() {
            let perf = self.sections[self.sel].perf.clone();
            for s in self.sections.iter_mut() {
                s.perf = perf.clone();
            }
        }
    }

    fn genres(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, g) in GENRES.iter().enumerate() {
                if ui.selectable_label(self.genre == i, *g).clicked() {
                    self.genre = i;
                }
            }
        });
    }

    /// One drummer to click on.
    fn drummer_card(&mut self, ui: &mut egui::Ui, i: usize) {
        let (s, selected) = (&STYLES[i], i == self.style);
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(r, 8.0, if selected { CARD } else if resp.hovered() { Color32::from_rgb(0x2a, 0x2a, 0x2e) } else { PANEL });
        if selected {
            p.rect_stroke(r, 8.0, Stroke::new(1.5_f32, ACCENT), StrokeKind::Inside);
        }
        avatar(p, Pos2::new(r.left() + 30.0, r.center().y), 21.0, s);
        p.text(Pos2::new(r.left() + 60.0, r.top() + 19.0), Align2::LEFT_CENTER, s.drummer, FontId::proportional(16.0), TEXT);
        p.text(Pos2::new(r.left() + 60.0, r.top() + 39.0), Align2::LEFT_CENTER, s.tag, FontId::proportional(12.0), DIM);
        ui.add_space(4.0);
        if resp.clicked() {
            self.set_style(i);
        }
    }

    fn about_drummer(&mut self, ui: &mut egui::Ui) {
        let s = self.st();
        ui.add_space(6.0);
        egui::Frame::new().fill(CARD).corner_radius(8.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(s.drummer).strong().color(TEXT));
                ui.label(egui::RichText::new(format!("· {}", s.genre)).color(DIM));
            });
            ui.label(egui::RichText::new(s.blurb).color(DIM).size(12.5));
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("Plays best around {} bpm", s.tempo)).small().color(DIM));
                if ui.small_button("Set tempo").on_hover_text(format!("Set the song to {} bpm", s.tempo)).clicked() {
                    self.set_tempo(s.tempo);
                }
            });
        });
    }

    /// The drummer's six presets, for the selected section.
    fn quick_presets(&mut self, ui: &mut egui::Ui) {
        let mut apply = None;
        egui::Grid::new("presets").num_columns(2).spacing([6.0, 6.0]).show(ui, |ui| {
            for (i, pr) in self.st().presets.iter().enumerate() {
                let b = egui::Button::new(egui::RichText::new(pr.name).size(12.5)).min_size(Vec2::new(127.0, 30.0)).fill(CARD);
                if ui.add(b).clicked() {
                    apply = Some(*pr);
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        if let Some(pr) = apply {
            apply_preset(&mut self.sections[self.sel].perf, &pr);
        }
    }

    /// Presets you saved yourself: click to use, right-click to delete.
    fn my_presets(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.label(egui::RichText::new("MY PRESETS").small().strong().color(DIM));
        ui.add_space(4.0);
        let mut apply = None;
        let mut delete = None;
        if self.user_presets.is_empty() {
            ui.label(egui::RichText::new("Shape a section you like, name it and save it here.").small().color(DIM));
        } else {
            egui::ScrollArea::vertical().id_salt("my_presets").max_height(110.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                    for (i, pr) in self.user_presets.iter().enumerate() {
                        let b = egui::Button::new(egui::RichText::new(&pr.name).size(12.5)).min_size(Vec2::new(0.0, 26.0)).fill(CARD);
                        let r = ui.add(b).on_hover_text(format!("Made with {}. Right-click to delete.", pr.drummer));
                        if r.clicked() {
                            apply = Some(i);
                        }
                        r.context_menu(|ui| {
                            if ui.button(format!("Delete \"{}\"", pr.name)).clicked() {
                                delete = Some(i);
                                ui.close_menu();
                            }
                        });
                    }
                });
            });
        }
        ui.horizontal(|ui| {
            let te = egui::TextEdit::singleline(&mut self.preset_name).hint_text("Name").desired_width(150.0);
            let r = ui.add(te);
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let name = self.preset_name.trim().to_string();
            let save = ui.add_enabled(!name.is_empty(), egui::Button::new("Save section")).on_hover_text("Save the selected section's settings as a preset");
            if (save.clicked() || enter) && !name.is_empty() {
                let pr = UserPreset { name: name.clone(), drummer: self.st().drummer.to_string(), perf: self.sections[self.sel].perf.clone() };
                self.edit_presets(format!("Saved preset \"{name}\""), |list| match list.iter().position(|p| p.name == pr.name) {
                    Some(i) => list[i] = pr,
                    None => list.push(pr),
                });
                self.preset_name.clear();
            }
        });
        if let Some(i) = apply {
            let pr = self.user_presets[i].clone();
            apply_user_preset(&mut self.sections[self.sel].perf, &pr);
        }
        if let Some(i) = delete {
            let name = self.user_presets[i].name.clone();
            self.edit_presets(format!("Deleted preset \"{name}\""), |list| list.retain(|p| p.name != name));
        }
    }

    /// Change the preset file. It's re-read first: another window (the app or
    /// another plug-in) may have saved presets since this one loaded them.
    fn edit_presets(&mut self, done: String, f: impl FnOnce(&mut Vec<UserPreset>)) {
        let mut list = load_user_presets();
        f(&mut list);
        self.status = match store_user_presets(&list) {
            Ok(()) => done,
            Err(e) => format!("Couldn't save presets: {e}"),
        };
        self.user_presets = list;
    }

    fn editor(&mut self, ui: &mut egui::Ui, pos: f64, playing: bool) {
        let sel = self.sel;
        ui.horizontal(|ui| {
            let sec = &mut self.sections[sel];
            egui::ComboBox::from_id_salt("secname").selected_text(egui::RichText::new(&sec.name).size(17.0).strong()).show_ui(ui, |ui| {
                for n in SECTION_NAMES {
                    if ui.selectable_label(sec.name == n, n).clicked() {
                        sec.name = n.to_string();
                    }
                }
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Length").color(DIM));
            ui.add(egui::DragValue::new(&mut sec.bars).range(1..=64).suffix(" bars"));
            ui.add_space(6.0);
            egui::ComboBox::from_id_salt("meter")
                .width(54.0)
                .selected_text(sec.meter.label())
                .show_ui(ui, |ui| {
                    for m in Meter::ALL {
                        ui.selectable_value(&mut sec.meter, m, m.label()).on_hover_text(m.hint());
                    }
                })
                .response
                .on_hover_text("Time signature of this section");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("🎲  New take").on_hover_text("Same settings, a fresh performance").clicked() {
                    self.new_take();
                }
            });
        });
        ui.horizontal(|ui| {
            let perf = &mut self.sections[sel].perf;
            ui.checkbox(&mut perf.crash_entry, "Crash on entry").on_hover_text("Hit a crash and kick on the first beat of this section");
            ui.checkbox(&mut perf.count_in, "Count-in").on_hover_text("The first bar is four stick clicks");
            if !self.sections[sel].follow.is_empty() {
                let perf = &mut self.sections[sel].perf;
                ui.checkbox(&mut perf.follow_rhythm, "Play to the song").on_hover_text("The kick follows the bass and accents of the song you listened to, and the drummer gets louder, softer and stops along with it. Off: the drummer's own patterns");
            }
            let perf = &mut self.sections[sel].perf;
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Ending").color(DIM));
            ui.selectable_value(&mut perf.ending, Ending::Fill, "Fill into next");
            ui.selectable_value(&mut perf.ending, Ending::Stop, "Stop hit");
        });
        ui.add_space(10.0);

        let avail = ui.available_size();
        let pad = (avail.y - 200.0).min(avail.x - 330.0).clamp(220.0, 380.0);
        let (style_swing16, style_tempo, song_tempo) = (self.st().swing16, self.st().tempo, self.tempo);
        let mut natural = self.natural();
        let mut hats_fills = self.hats_fills();
        ui.horizontal(|ui| {
            let perf = &mut self.sections[sel].perf;
            xy_pad(ui, pad, &mut perf.complexity, &mut perf.loudness);
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                knob(ui, &mut perf.fills, "Fills", 74.0);
                ui.add_space(12.0);
                knob(ui, &mut perf.swing, "Swing", 74.0);
                ui.horizontal(|ui| {
                    let s16 = perf.swing16.unwrap_or(style_swing16);
                    if ui.selectable_label(!s16, "8ths").on_hover_text("Swing the 8th notes").clicked() {
                        perf.swing16 = Some(false);
                    }
                    if ui.selectable_label(s16, "16ths").on_hover_text("Swing the 16th notes").clicked() {
                        perf.swing16 = Some(true);
                    }
                });
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Feel").small().color(DIM));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut perf.feel, TimeFeel::Half, "½").on_hover_text("Half time");
                    ui.selectable_value(&mut perf.feel, TimeFeel::Normal, "1×").on_hover_text("Normal");
                    ui.selectable_value(&mut perf.feel, TimeFeel::Double, "2×").on_hover_text("Double time");
                });
                let auto = egui::RichText::new("Auto");
                let tip = match TimeFeel::Auto.resolve(style_tempo, song_tempo) {
                    TimeFeel::Half => "Picks the feel from the tempo: half time at this tempo",
                    TimeFeel::Double => "Picks the feel from the tempo: double time at this tempo",
                    _ => "Picks the feel from the tempo: half time when the song is much faster than the drummer's style, double time when it's much slower. Normal at this tempo",
                };
                ui.selectable_value(&mut perf.feel, TimeFeel::Auto, auto).on_hover_text(tip);
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("DETAILS").small().strong().color(DIM));
                ui.add_space(4.0);
                slider_row(ui, "Fill complexity", &mut perf.fill_complexity, 0.0..=1.0, "Simple", "Busy");
                slider_row(ui, "Push / Pull", &mut perf.push, -1.0..=1.0, "Laid back", "Pushed");
                slider_row(ui, "Ghost notes", &mut perf.ghost, 0.0..=1.0, "Few", "Many");
                slider_row(ui, "Hi-hat", &mut perf.hat_open, 0.0..=1.0, "Closed", "Open");
                slider_row(ui, "Humanize", &mut perf.humanize, 0.0..=1.0, "Tight", "Loose");
                slider_row(ui, "Bar variation", &mut perf.variation, 0.0..=1.0, "Steady", "Restless");
                slider_row(ui, "Dynamics", &mut perf.dynamics, 0.0..=1.0, "Even", "Wild");
                ui.add_space(1.0);
                ui.checkbox(&mut natural, "Natural playing (whole song)").on_hover_text(
                    "Accents, ghost notes and small changes from bar to bar like a real drummer's, and recorded claps, tambourine, shaker and congas. Songs made before version 0.11 open with this off, so they sound as they did",
                );
                ui.add_enabled_ui(natural, |ui| {
                    ui.checkbox(&mut hats_fills, "New beats, hats and fills").on_hover_text(
                        "For the whole song. Hi-hats stay mostly closed and open where a drummer would open them, and fills move around the kit with triplets, quick doubles and space. Works with Natural playing. Songs made before version 0.12 open with this off, so they sound as they did",
                    );
                });
            });
        });
        self.set_natural(natural);
        self.set_hats_fills(hats_fills);
        ui.add_space(4.0);
        // pattern view: the bar under the playhead (Follow), or any bar you step to
        let (a, b) = section_range(&self.sections, sel);
        let meter = self.sections[sel].meter;
        let bl = meter.bar_ticks();
        let bars = self.sections[sel].bars.max(1);
        if self.pat_sel != sel {
            self.pat_sel = sel;
            self.pat_bar = 0;
        }
        let in_section = playing && pos >= a as f64 && pos < b as f64;
        if self.pat_follow && in_section {
            self.pat_bar = (pos as u32 - a) / bl;
        }
        self.pat_bar = self.pat_bar.min(bars - 1);
        let bar = self.pat_bar;
        let bar_start = a + bar * bl;
        let n_edits = self.sections[sel].edits.len();
        let bar_edits = self.sections[sel].edits.iter().filter(|e| e.bar == bar).count();
        // wraps in a narrow window instead of widening the editor past the screen
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("PATTERN — {}", self.sections[sel].name)).small().strong().color(DIM));
            ui.add_space(6.0);
            if ui.add_enabled(bar > 0, egui::Button::new("◀").small()).on_hover_text("Previous bar").clicked() {
                self.pat_bar -= 1;
                self.pat_follow = false;
            }
            ui.label(egui::RichText::new(format!("Bar {} / {}", bar + 1, bars)).small().strong());
            if ui.add_enabled(bar + 1 < bars, egui::Button::new("▶").small()).on_hover_text("Next bar").clicked() {
                self.pat_bar += 1;
                self.pat_follow = false;
            }
            ui.toggle_value(&mut self.pat_follow, egui::RichText::new("Follow").small())
                .on_hover_text("Show the bar that's playing. Stepping with ◀ ▶ turns this off.");
            ui.add_space(8.0);
            if ui.add_enabled(bar_edits > 0, egui::Button::new("Clear bar edits").small()).clicked() {
                self.sections[sel].edits.retain(|e| e.bar != bar);
            }
            if ui.add_enabled(n_edits > 0, egui::Button::new("Clear section edits").small()).clicked() {
                self.sections[sel].edits.clear();
            }
            ui.label(egui::RichText::new("How editing works").small().underline().color(DIM)).on_hover_text(
                "Click a cell: nothing → soft → hard → nothing.\nThe drummer still adds the feel, timing and\nfine dynamics; outlined cells are your edits.",
            );
        });
        ui.add_space(3.0);
        let edits: Vec<HitEdit> = self.sections[sel].edits.iter().filter(|e| e.bar == bar).copied().collect();
        if let Some((row, step, shown)) = pattern_view(ui, &self.events, bar_start, meter, if in_section { Some(pos) } else { None }, &edits) {
            let cur = edits.iter().find(|e| e.row == row && e.step == step).map(|e| e.level).unwrap_or(shown);
            let level = (cur + 1) % 3;
            let ed = &mut self.sections[sel].edits;
            ed.retain(|e| !(e.bar == bar && e.row == row && e.step == step));
            ed.push(HitEdit { bar, step, row, level });
            ed.sort_by_key(|e| (e.bar, e.step, e.row));
        }
    }

    fn kit_panel(&mut self, ui: &mut egui::Ui, clock: f64, last_hit: &[f64; NPIECE]) {
        ui.label(egui::RichText::new("DRUM SOUNDS").small().strong().color(DIM));
        ui.add_space(3.0);
        {
            let (kit, loaded, builtin, studio) = {
                let sh = self.engine.shared.lock().unwrap();
                (sh.kit, sh.samples.as_ref().map(|k| k.name.clone()), sh.samples.as_ref().is_some_and(|k| k.builtin), sh.studio)
            };
            let status = self.sample_status.lock().unwrap().clone();
            ui.horizontal(|ui| {
                let dot = if loaded.is_some() { Color32::from_rgb(110, 210, 120) } else { Color32::from_rgb(230, 170, 70) };
                let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 4.5, dot);
                ui.add(egui::Label::new(egui::RichText::new(status).small().color(TEXT)).truncate());
            });
            ui.horizontal(|ui| {
                if ui.button("Choose sample folder…").on_hover_text("A DrumGizmo, Hydrogen or SFZ kit folder, or any folder of drum samples (WAV, FLAC, AIFF, OGG, MP3) named by drum").clicked()
                {
                    self.ask_file(ui.ctx(), Ask::SampleFolder);
                }
                if loaded.is_some() && !builtin && ui.button("Use built-in kit").on_hover_text("The real drum kit that comes with Session Drummer").clicked() {
                    self.load_samples(None);
                    self.engine.shared.lock().unwrap().kit = 0;
                }
                if loaded.is_some() && kit != 0 && ui.button("Use recorded kit").clicked() {
                    self.engine.shared.lock().unwrap().kit = 0;
                }
            });
            if builtin {
                let mut pick = studio;
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut pick, true, samples::STUDIO_NAME).on_hover_text("Close and room microphones, set up and tuned differently for every drummer");
                    ui.selectable_value(&mut pick, false, "Classic Kit").on_hover_text("The kit from before 0.12, recorded from above. Older songs open with it.");
                });
                if pick != studio {
                    self.set_studio(pick);
                }
            }
            if loaded.as_deref() == Some(samples::STUDIO_NAME) {
                ui.label(egui::RichText::new("Made from DRSKit by the DrumGizmo team (CC BY 4.0)").small().color(DIM));
            }
            if loaded.as_deref().map(|n| n.contains("Salamander")).unwrap_or(false) {
                let from = if builtin { "built in" } else { "from your sample folder" };
                ui.label(egui::RichText::new(format!("Salamander Drumkit by Alexander Holm (CC BY-SA 3.0), {from}")).small().color(DIM));
            }
            // closed hi-hat source
            let mode = self.engine.shared.lock().unwrap().hat_mode;
            let mut pick = mode;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Closed hi-hat").color(TEXT));
                let shown = if mode == samples::HAT_CUSTOM {
                    self.hat_file.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| samples::HAT_SOURCES[3].into())
                } else {
                    samples::HAT_SOURCES[mode as usize].to_string()
                };
                egui::ComboBox::from_id_salt("hat_src").width(170.0).selected_text(shown).show_ui(ui, |ui| {
                    for (i, n) in samples::HAT_SOURCES.iter().enumerate() {
                        let label = if i == 3 { "Your own sample…" } else { n };
                        ui.selectable_value(&mut pick, i as u8, label);
                    }
                })
                .response
                .on_hover_text("Kit's own: the hats in your sample folder. Built-in recording: real closed hats that come with Session Drummer (Salamander Drumkit by Alexander Holm, CC BY-SA 3.0). Synth: the synthesized hat. Your own sample: any WAV, FLAC, AIFF, OGG or MP3 file.");
                if ui.small_button("▶").on_hover_text("Hear the closed hi-hat").clicked() {
                    self.engine.shared.lock().unwrap().audition.push((Piece::HatClosed, 100));
                }
            });
            if pick != mode {
                if pick == samples::HAT_CUSTOM {
                    self.ask_file(ui.ctx(), Ask::Hat);
                } else {
                    self.set_hat(pick, None);
                    self.engine.shared.lock().unwrap().audition.push((Piece::HatClosed, 100));
                }
            }
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("SOUND ERA — how the built-in kit is tuned, recorded and mixed").small().strong().color(DIM));
        ui.add_space(3.0);
        {
            let mut sh = self.engine.shared.lock().unwrap();
            let mut era = sh.era;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (i, e) in synth::ERAS.iter().enumerate() {
                    let on = era == i;
                    let b = egui::Button::new(egui::RichText::new(e.name).strong().color(if on { Color32::BLACK } else { TEXT }))
                        .fill(if on { ACCENT } else { CARD })
                        .min_size(Vec2::new(48.0, 26.0));
                    if ui.add(b).on_hover_text(e.blurb).clicked() {
                        era = i;
                        sh.audition.push((Piece::Snare, 110));
                    }
                }
            });
            ui.label(egui::RichText::new(synth::ERAS[era].blurb).small().color(DIM));
            sh.era = era;
            let classic = sh.kit == 0 && sh.samples.as_ref().is_some_and(|s| s.builtin && !s.studio);
            let mut clear = sh.clear;
            ui.add_enabled(classic, egui::Checkbox::new(&mut clear, "Clearer low end, wider cymbals"))
                .on_hover_text("Less rumble under the kick and more of what speakers can play. For the Classic Kit; songs from before 0.12 open with it off.");
            sh.clear = clear;
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let t = if self.mixer_view { "MIXER — level, pan, mute and solo per drum" } else { "KIT — click a drum to turn it on or off" };
            ui.label(egui::RichText::new(t).small().strong().color(DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (label, on) in [("Mixer", true), ("Kit", false)] {
                    let sel = self.mixer_view == on;
                    let b = egui::Button::new(egui::RichText::new(label).small().strong().color(if sel { Color32::BLACK } else { TEXT })).fill(if sel { ACCENT } else { CARD });
                    if ui.add(b).clicked() {
                        self.mixer_view = on;
                    }
                }
            });
        });
        ui.add_space(4.0);
        if self.mixer_view {
            self.mixer(ui);
            return;
        }
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 196.0), Sense::click());
        let perf_snapshot = self.sections[self.sel].perf.clone();
        let clicked = draw_kit(ui.painter(), rect, &perf_snapshot, clock, last_hit, resp.interact_pointer_pos().filter(|_| resp.clicked()));
        if let Some(group) = clicked {
            let perf = &mut self.sections[self.sel].perf;
            let (part, piece) = match group {
                0 => (&mut perf.kick_snare, Piece::Snare),
                1 => (&mut perf.hihat, Piece::HatClosed),
                2 => (&mut perf.cymbals, Piece::Crash),
                3 => (&mut perf.toms, Piece::TomMid),
                _ => (&mut perf.perc, Piece::Tambourine),
            };
            part.on = !part.on;
            if part.on {
                let piece = if group == 4 {
                    match perf.perc_kind {
                        PercKind::Tambourine => Piece::Tambourine,
                        PercKind::Shaker => Piece::Shaker,
                        PercKind::Clap => Piece::Clap,
                        PercKind::Cowbell => Piece::Cowbell,
                        PercKind::Congas => Piece::CongaHi,
                    }
                } else {
                    piece
                };
                self.engine.shared.lock().unwrap().audition.push((piece, 100));
            }
        }
        ui.add_space(10.0);
        let perf = &mut self.sections[self.sel].perf;
        egui::Frame::new().fill(CARD).corner_radius(8.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            part_row(ui, "Percussion", &mut perf.perc, |_| {});
            ui.horizontal(|ui| {
                ui.add_space(44.0);
                ui.label(egui::RichText::new("plays").small().color(DIM));
                egui::ComboBox::from_id_salt("perc").width(110.0).selected_text(perf.perc_kind.label()).show_ui(ui, |ui| {
                    for k in PercKind::ALL {
                        ui.selectable_value(&mut perf.perc_kind, k, k.label());
                    }
                });
            });
            ui.add_space(4.0);
            part_row(ui, if perf.hihat.on { "Cymbals" } else { "Cymbals / Ride" }, &mut perf.cymbals, |_| {});
            part_row(ui, "Toms", &mut perf.toms, |_| {});
            part_row(ui, "Hi-Hat", &mut perf.hihat, |_| {});
            part_row(ui, "Kick & Snare", &mut perf.kick_snare, |_| {});
        });
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new("Each slider picks a pattern from simple (left) to busy (right). Turn the hi-hat off and the drummer keeps time on the ride.")
                .small()
                .color(DIM),
        );
    }

    fn mixer(&mut self, ui: &mut egui::Ui) {
        // work on a copy so the audio thread never waits for the drawing
        let mut mix = self.engine.shared.lock().unwrap().mix;
        let mut audition_now = None;
        let audition = [Piece::Kick, Piece::Snare, Piece::TomMid, Piece::HatClosed, Piece::Crash, Piece::Tambourine];
        egui::Frame::new().fill(CARD).corner_radius(8.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (i, name) in GROUPS.iter().enumerate() {
                let mut ch = mix[i];
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let r = ui.allocate_ui_with_layout(Vec2::new(78.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(78.0);
                        ui.add(egui::Label::new(egui::RichText::new(*name).color(TEXT)).sense(Sense::click()))
                    });
                    if r.inner.on_hover_text("Click to hear it").clicked() {
                        audition_now = Some(audition[i]);
                    }
                    for (label, flag, col) in [("M", &mut ch.mute, Color32::from_rgb(230, 110, 90)), ("S", &mut ch.solo, ACCENT)] {
                        let b = egui::Button::new(egui::RichText::new(label).small().strong().color(if *flag { Color32::BLACK } else { DIM }))
                            .fill(if *flag { col } else { BG })
                            .min_size(Vec2::new(22.0, 20.0));
                        if ui.add(b).on_hover_text(if label == "M" { "Mute" } else { "Solo: hear only soloed drums" }).clicked() {
                            *flag = !*flag;
                        }
                    }
                    ui.spacing_mut().slider_width = 118.0;
                    ui.add(egui::Slider::new(&mut ch.vol, 0.0..=1.5).show_value(false)).on_hover_text(format!("Level {:+.1} dB", 20.0 * (ch.vol * ch.vol).max(1e-4).log10()));
                    ui.spacing_mut().slider_width = 64.0;
                    ui.add(egui::Slider::new(&mut ch.pan, -1.0..=1.0).show_value(false)).on_hover_text("Pan: left / right");
                    let p = ch.pan;
                    let txt = if p.abs() < 0.05 { "C".to_string() } else if p < 0.0 { format!("L{:.0}", -p * 100.0) } else { format!("R{:.0}", p * 100.0) };
                    ui.label(egui::RichText::new(txt).small().color(DIM));
                });
                mix[i] = ch;
                ui.add_space(2.0);
            }
            ui.add_space(4.0);
            if ui.button("Reset mixer").clicked() {
                mix = [synth::Channel::default(); 6];
            }
        });
        {
            let mut sh = self.engine.shared.lock().unwrap();
            sh.mix = mix;
            if let Some(p) = audition_now {
                sh.audition.push((p, 105));
            }
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("The mixer changes the sound only. MIDI out stays the same, so another drum plug-in gets the full performance.").small().color(DIM));
    }

    /// "General MIDI", the name of a saved map that matches, or "Custom".
    fn map_label(&self, map: &DrumMap) -> String {
        if *map == gm_map() {
            return "General MIDI".into();
        }
        self.drum_maps.iter().find(|p| map_from(&p.notes) == *map).map(|p| p.name.clone()).unwrap_or_else(|| "Custom".into())
    }

    /// Read kit key maps, save each as a named map, and return the first one.
    fn import_kit_maps(&mut self, files: &[std::path::PathBuf]) -> Option<DrumMap> {
        let (maps, skipped, saved) = add_kit_maps(files);
        let added = maps.len();
        let first = maps.into_iter().next();
        self.drum_maps = load_drum_maps();
        let mut note = match (&first, added) {
            (None, _) => "No drum names found in that file.".to_string(),
            (Some(m), 1) if m.stand_ins.is_empty() => format!("Mapped to {}: every drum found.", m.name),
            (Some(m), 1) => format!(
                "Mapped to {}. Not in this kit, so played on the nearest drum: {}.",
                m.name,
                m.stand_ins.iter().map(|p| p.label()).collect::<Vec<_>>().join(", ")
            ),
            (Some(m), n) => format!("Added {n} maps; now using {}.", m.name),
        };
        if !skipped.is_empty() {
            note += &format!(" Skipped (no kick or snare): {}.", skipped.join(", "));
        }
        if let Err(e) = saved {
            note += &format!(" Couldn't save the maps: {e}");
        }
        self.status = note.clone();
        self.map_note = note;
        first.map(|m| m.map)
    }

    /// Edit the note each drum is sent on; save and recall named maps.
    fn describe_state(&self) -> describe::State {
        describe::State {
            drummer: self.st().drummer,
            tempo: self.tempo,
            era: synth::ERAS[self.engine.shared.lock().unwrap().era.min(synth::ERAS.len() - 1)].name.to_string(),
            selected: self.sel,
            sections: self.sections.iter().map(|s| (s.name.clone(), s.bars, s.meter, s.perf.clone())).collect(),
        }
    }

    /// Turn the brain's answer into real control changes; returns what changed.
    /// Section changes land in the undo history like any edit.
    fn apply_changes(&mut self, c: &describe::Changes) -> Vec<String> {
        let mut notes = Vec::new();
        if let Some(d) = &c.drummer
            && let Some(i) = STYLES.iter().position(|s| s.drummer.eq_ignore_ascii_case(d))
            && i != self.style {
                self.set_style(i);
                self.genre = GENRES.iter().position(|g| *g == STYLES[i].genre).unwrap_or(0);
                notes.push(format!("Drummer: {} ({})", STYLES[i].drummer, STYLES[i].tag));
            }
        if let Some(t) = c.tempo
            && t.is_finite()
            && (t.clamp(40.0, 240.0).round() - self.tempo.round()).abs() >= 1.0
        {
            let t = t.clamp(40.0, 240.0).round();
            if self.set_tempo(t) {
                notes.push(format!("Tempo: {t:.0} bpm"));
            } else {
                notes.push(format!("Tempo: set your DAW to {t:.0} bpm (the drummer follows the DAW's tempo)"));
            }
        }
        if let Some(e) = &c.era
            && let Some(i) = synth::ERAS.iter().position(|x| x.name.eq_ignore_ascii_case(e)) {
                let mut sh = self.engine.shared.lock().unwrap();
                if sh.era != i {
                    sh.era = i;
                    notes.push(format!("Sound era: {}", synth::ERAS[i].name));
                }
            }
        // which sections
        let all = c.sections.iter().any(|n| n.eq_ignore_ascii_case("all"));
        let mut targets: Vec<usize> = if all {
            (0..self.sections.len()).collect()
        } else {
            (0..self.sections.len()).filter(|&i| c.sections.iter().any(|n| n.trim().eq_ignore_ascii_case(self.sections[i].name.trim()))).collect()
        };
        if targets.is_empty() {
            targets.push(self.sel);
        }
        let st = self.st();
        let mut changed: Vec<&str> = Vec::new();
        let unit = |v: Option<f32>| v.filter(|x| x.is_finite()).map(|x| x.clamp(0.0, 1.0));
        let part = |p: &mut Part, v: Option<i32>| {
            if let Some(v) = v {
                if v < 0 {
                    p.on = false;
                } else {
                    p.on = true;
                    p.var = v.min(4) as u8;
                }
            }
        };
        for &i in &targets {
            let (before, meter_before) = (self.sections[i].perf.clone(), self.sections[i].meter);
            let perf = &mut self.sections[i].perf;
            if let Some(name) = &c.preset
                && let Some(pr) = st.presets.iter().find(|p| p.name.eq_ignore_ascii_case(name.trim())) {
                    apply_preset(perf, pr);
                }
            for (v, f) in [
                (c.complexity, &mut perf.complexity),
                (c.loudness, &mut perf.loudness),
                (c.fills, &mut perf.fills),
                (c.swing, &mut perf.swing),
                (c.ghost_notes, &mut perf.ghost),
                (c.hat_open, &mut perf.hat_open),
                (c.humanize, &mut perf.humanize),
                (c.bar_variation, &mut perf.variation),
                (c.dynamics, &mut perf.dynamics),
            ] {
                if let Some(x) = unit(v) {
                    *f = x;
                }
            }
            describe::apply_moves(perf, &c.moves);
            if let Some(x) = c.push_pull.filter(|x| x.is_finite()) {
                perf.push = x.clamp(-1.0, 1.0);
            }
            if let Some(f) = &c.feel {
                perf.feel = match f.as_str() {
                    "half" => TimeFeel::Half,
                    "double" => TimeFeel::Double,
                    "auto" => TimeFeel::Auto,
                    _ => TimeFeel::Normal,
                };
            }
            part(&mut perf.kick_snare, c.kick_snare);
            part(&mut perf.hihat, c.hihat);
            part(&mut perf.cymbals, c.cymbals);
            part(&mut perf.toms, c.toms);
            part(&mut perf.perc, c.percussion);
            if let Some(k) = c.percussion_sound.as_ref().and_then(|n| PercKind::ALL.iter().find(|p| p.label().eq_ignore_ascii_case(n))) {
                perf.perc_kind = *k;
            }
            if let Some(b) = c.crash_on_entry {
                perf.crash_entry = b;
            }
            if let Some(b) = c.count_in {
                perf.count_in = b;
            }
            if let Some(e) = &c.ending {
                perf.ending = if e == "stop" { Ending::Stop } else { Ending::Fill };
            }
            if let Some(m) = c.meter.as_ref().and_then(|l| Meter::ALL.iter().find(|m| m.label() == l.trim())) {
                self.sections[i].meter = *m;
            }
            let after = &self.sections[i].perf;
            if self.sections[i].meter != meter_before {
                changed.push("time signature");
            }
            changed.extend(perf_diff(&before, after));
        }
        changed.sort_unstable();
        changed.dedup();
        if notes.is_empty() && changed.is_empty() {
            notes.push("Nothing needed changing".into());
        }
        if !changed.is_empty() {
            let names: Vec<&str> = if all { vec!["every section"] } else { targets.iter().map(|&i| self.sections[i].name.as_str()).collect() };
            let mut uniq: Vec<&str> = Vec::new();
            for n in names {
                if !uniq.contains(&n) {
                    uniq.push(n);
                }
            }
            notes.push(format!("{}: {}", uniq.join(", "), changed.join(", ")));
        }
        notes
    }

    fn describe_window(&mut self, ctx: &egui::Context) {
        // an answer arrived
        let done = self.desc_pending.as_ref().and_then(|p| p.lock().unwrap().take());
        if let Some(r) = done {
            self.desc_pending = None;
            match r {
                Ok(c) => {
                    let notes = self.apply_changes(&c);
                    let mut msg = c.reply.trim().to_string();
                    for n in notes {
                        msg.push_str(&format!("\n• {n}"));
                    }
                    self.desc_log.push((false, msg));
                }
                Err(e) => self.desc_log.push((false, format!("⚠ {e}"))),
            }
        }
        if !self.desc_open {
            return;
        }
        let mut open = true;
        let mut send: Option<String> = None;
        // screenshots of an answered request (`SESSION_DRUMMER_ASK="…" --screenshot …`)
        if self.shot.is_some() && self.desc_log.is_empty() && self.desc_pending.is_none()
            && let Ok(q) = std::env::var("SESSION_DRUMMER_ASK") {
                send = Some(q);
            }
        let busy = self.desc_pending.is_some();
        let before = (self.desc.brain, self.desc.ollama_model.clone(), self.desc.ollama_url.clone(), self.desc.claude_model.clone());
        egui::Window::new("Describe the sound")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(Vec2::new(440.0, 460.0))
            .default_pos(ctx.screen_rect().center() - Vec2::new(220.0, 230.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Brain").color(DIM));
                    for b in [describe::Brain::BuiltIn, describe::Brain::Local, describe::Brain::Claude] {
                        ui.selectable_value(&mut self.desc.brain, b, b.label()).on_hover_text(b.hint());
                    }
                });
                match self.desc.brain {
                    describe::Brain::BuiltIn => {}
                    describe::Brain::Local => {
                        if self.desc_models.is_none() {
                            let slot = Arc::new(std::sync::Mutex::new(None));
                            let (out, url, c) = (slot.clone(), self.desc.ollama_url.clone(), ctx.clone());
                            std::thread::spawn(move || {
                                *out.lock().unwrap() = Some(describe::ollama_models(&url));
                                c.request_repaint();
                            });
                            self.desc_models = Some(slot);
                        }
                        let models = self.desc_models.as_ref().and_then(|m| m.lock().unwrap().clone());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Model").color(DIM));
                            match &models {
                                Some(Ok(list)) if !list.is_empty() => {
                                    if self.desc.ollama_model.is_empty() || !list.contains(&self.desc.ollama_model) {
                                        self.desc.ollama_model = list.iter().find(|m| m.starts_with("qwen3:8")).or(list.first()).cloned().unwrap_or_default();
                                    }
                                    egui::ComboBox::from_id_salt("ollama-model").selected_text(self.desc.ollama_model.clone()).show_ui(ui, |ui| {
                                        for m in list {
                                            ui.selectable_value(&mut self.desc.ollama_model, m.clone(), m);
                                        }
                                    });
                                }
                                Some(Ok(_)) => {
                                    ui.label(egui::RichText::new("Ollama has no models. Run `ollama pull qwen3:8b`.").color(DIM));
                                }
                                Some(Err(_)) => {
                                    ui.label(egui::RichText::new("Ollama isn't running on this computer.").color(DIM));
                                }
                                None => {
                                    ui.label(egui::RichText::new("Looking for Ollama…").color(DIM));
                                }
                            }
                            if ui.small_button("Refresh").clicked() {
                                self.desc_models = None;
                            }
                        });
                    }
                    describe::Brain::Claude => {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Model").color(DIM));
                            ui.add(egui::TextEdit::singleline(&mut self.desc.claude_model).desired_width(150.0));
                            let ready = describe::claude_ready();
                            ui.label(egui::RichText::new(if ready { "API key found" } else { "No API key yet" }).small().color(if ready { ACCENT } else { DIM }));
                        });
                        if !describe::claude_ready() {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("API key").color(DIM));
                                ui.add(egui::TextEdit::singleline(&mut self.desc_key).password(true).desired_width(220.0).hint_text("sk-ant-…"));
                                if ui.add_enabled(!self.desc_key.trim().is_empty(), egui::Button::new("Save")).clicked() {
                                    let r = describe::store_key(&self.desc_key);
                                    self.desc_key.clear();
                                    if let Err(e) = r {
                                        self.desc_log.push((false, format!("⚠ Couldn't save the key: {e}")));
                                    }
                                }
                            });
                            ui.label(egui::RichText::new("Or sign in with `ant auth login` in a terminal. A saved key stays on this computer (~/.config/session-drummer), never in songs or DAW projects. Requests are billed to your Anthropic account.").small().color(DIM));
                        }
                    }
                }
                ui.label(egui::RichText::new(self.desc.brain.hint()).small().color(DIM));
                egui::CollapsingHeader::new(egui::RichText::new(format!("Famous styles it knows ({})", describe::influences::INFLUENCES.len())).small().color(DIM))
                    .id_salt("desc-styles")
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Name one (\"verses like Bonham\", \"a Nirvana chorus\") and the closest drummer here plays with that kind of feel. These are style references only: the patterns are the drummers' own, not copied from any recording, and none of these musicians is connected with Session Drummer. Claude knows many more.").small().color(DIM));
                        egui::ScrollArea::vertical().max_height(110.0).id_salt("desc-styles-list").show(ui, |ui| {
                            for inf in describe::influences::INFLUENCES {
                                ui.label(egui::RichText::new(format!("{}: {} ({}, {})", inf.who, inf.sound, inf.drummer, inf.era)).small());
                            }
                        });
                    });
                ui.separator();
                let h = (ui.available_height() - 64.0).max(120.0);
                egui::ScrollArea::vertical().max_height(h).stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    if self.desc_log.is_empty() {
                        ui.label(egui::RichText::new("Describe the drums you hear in your head. Changes go to the selected section unless you name others (\"the choruses\", \"the whole song\"). Ctrl+Z undoes section changes.").color(DIM));
                        ui.add_space(6.0);
                        for ex in [
                            "Make the chorus huge and trashy, with bigger fills",
                            "Laid-back 70s feel with more ghost notes at 96 bpm",
                            "Play the choruses like Dave Grohl",
                            "Sparse, hypnotic verse on the floor toms",
                            "Whole song in 7/8, tight and machine-like",
                        ] {
                            if ui.add_enabled(!busy, egui::Button::new(egui::RichText::new(ex).small()).fill(CARD)).clicked() {
                                send = Some(ex.to_string());
                            }
                        }
                    }
                    for (me, text) in &self.desc_log {
                        let (fill, col, align) = if *me { (CARD, TEXT, egui::Align::Max) } else { (PANEL, TEXT, egui::Align::Min) };
                        ui.with_layout(egui::Layout::top_down(align), |ui| {
                            egui::Frame::new().fill(fill).corner_radius(6.0).inner_margin(egui::Margin::symmetric(9, 6)).show(ui, |ui| {
                                ui.set_max_width(340.0);
                                ui.label(egui::RichText::new(text).color(col));
                            });
                        });
                        ui.add_space(4.0);
                    }
                    if busy {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(egui::RichText::new("Listening…").color(DIM));
                        });
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let te = ui.add_enabled(
                        !busy,
                        egui::TextEdit::singleline(&mut self.desc_input).desired_width(ui.available_width() - 120.0).hint_text("e.g. heavier chorus, open hats, half time"),
                    );
                    let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.add_enabled(!busy && !self.desc_input.trim().is_empty(), egui::Button::new("Send")).clicked() || enter) && !self.desc_input.trim().is_empty() {
                        send = Some(std::mem::take(&mut self.desc_input));
                        te.request_focus();
                    }
                    if ui.add_enabled(!busy && !self.desc_log.is_empty(), egui::Button::new("New chat")).on_hover_text("Forget this conversation").clicked() {
                        self.desc_log.clear();
                        self.desc_conv.lock().unwrap().clear();
                    }
                });
            });
        self.desc_open = open;
        // the local prompt names the drummer, so warm up again when that changes
        let warm = (self.desc.ollama_model.clone(), self.style);
        if open && self.desc.brain == describe::Brain::Local && !self.desc.ollama_model.is_empty() && !busy && self.desc_warm.as_ref() != Some(&warm) {
            describe::warm_up(&self.desc, &self.describe_state());
            self.desc_warm = Some(warm);
        }
        if before != (self.desc.brain, self.desc.ollama_model.clone(), self.desc.ollama_url.clone(), self.desc.claude_model.clone()) {
            self.desc.store();
            if before.0 != self.desc.brain {
                self.desc_conv.lock().unwrap().clear();
            }
        }
        if let Some(text) = send {
            let text = text.trim().to_string();
            self.desc_log.push((true, text.clone()));
            let c = ctx.clone();
            self.desc_pending = Some(describe::ask(&self.desc, self.desc_conv.clone(), self.describe_state(), text, move || c.request_repaint()));
        }
    }

    /// "Find by pattern" (like EZdrummer's Tap2Find or Addictive Drums' Grid
    /// Search): draw a bar of kick and snare, get the closest drummers.
    /// The preset library. It stays open while the song plays, to try one
    /// preset after another on the selected section.
    fn presets_window(&mut self, ctx: &egui::Context) {
        if !self.presets_open {
            return;
        }
        let mut open = true;
        let mut pick: Option<&'static library::Preset> = None;
        let st = self.st();
        let section = self.sections[self.sel].name.clone();
        egui::Window::new("Preset library")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(ctx.screen_rect().center() - Vec2::new(300.0, 240.0))
            .show(ctx, |ui| {
                ui.set_width(600.0);
                ui.label(egui::RichText::new(format!("Click one to play the selected {section} that way, with {}. Undo takes it back.", st.drummer)).color(DIM).size(12.5));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.presets_search).hint_text("Search: shaker, half time, soft…").desired_width(230.0));
                    if !self.presets_search.is_empty() && ui.small_button("Clear").clicked() {
                        self.presets_search.clear();
                    }
                    if ui.button("Surprise me").on_hover_text("Pick any preset from the whole library").clicked() {
                        let all: Vec<_> = library::LIBRARY.iter().enumerate().flat_map(|(g, (_, l))| l.iter().map(move |p| (g, p))).collect();
                        let perf = &self.sections[self.sel].perf;
                        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
                        let mut i = (Rng::new(seed).next() % all.len() as u64) as usize;
                        if all[i].1.is_on(perf, st) {
                            i = (i + 1) % all.len(); // something new every time
                        }
                        self.presets_group = all[i].0;
                        self.presets_search.clear();
                        pick = Some(all[i].1);
                    }
                });
                ui.add_space(4.0);
                let typed = self.presets_search.trim().to_string();
                ui.horizontal_wrapped(|ui| {
                    for (i, (name, _)) in library::LIBRARY.iter().enumerate() {
                        if ui.selectable_label(typed.is_empty() && self.presets_group == i, *name).clicked() {
                            self.presets_group = i;
                            self.presets_search.clear();
                        }
                    }
                });
                ui.add_space(6.0);
                let shown: Vec<&'static library::Preset> = if typed.is_empty() {
                    library::LIBRARY[self.presets_group].1.iter().collect()
                } else {
                    library::LIBRARY.iter().flat_map(|(g, l)| l.iter().filter(|p| p.matches(g, &typed))).collect()
                };
                if shown.is_empty() {
                    ui.label(egui::RichText::new("Nothing matches. Try a drum, a feel or a part of the song.").color(DIM));
                }
                let perf = &self.sections[self.sel].perf;
                egui::ScrollArea::vertical().id_salt("preset_library").auto_shrink([false, false]).max_height(270.0).min_scrolled_height(270.0).show(ui, |ui| {
                    egui::Grid::new("preset_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                        for (i, pr) in shown.iter().enumerate() {
                            let on = pr.is_on(perf, st);
                            let mut text = egui::text::LayoutJob::default();
                            text.append(pr.name, 0.0, egui::TextFormat::simple(FontId::proportional(14.0), if on { ACCENT } else { TEXT }));
                            text.append(&format!("\n{}", pr.about), 0.0, egui::TextFormat::simple(FontId::proportional(11.5), DIM));
                            let stroke = if on { Stroke::new(1.5_f32, ACCENT) } else { Stroke::NONE };
                            let b = egui::Button::new(text).min_size(Vec2::new(288.0, 46.0)).fill(CARD).stroke(stroke);
                            // names line up on the left
                            let left = egui::Layout::top_down(egui::Align::Min);
                            if ui.allocate_ui_with_layout(Vec2::new(288.0, 46.0), left, |ui| {
                                ui.spacing_mut().button_padding.x = 12.0;
                                ui.add(b)
                            }).inner.clicked() {
                                pick = Some(pr);
                            }
                            if i % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
                });
            });
        if let Some(pr) = pick {
            pr.apply(&mut self.sections[self.sel].perf, st);
            self.status = format!("{} on the {section}", pr.name);
        }
        self.presets_open = open;
    }

    fn find_window(&mut self, ctx: &egui::Context) {
        if !self.find_open {
            return;
        }
        let mut open = true;
        let mut pick: Option<GrooveMatch> = None;
        egui::Window::new("Find by pattern")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(ctx.screen_rect().center() - Vec2::new(250.0, 220.0))
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Click the steps your kick and snare play in one bar of 4/4. The closest drummers show up below; click one to use their beat on the selected section.").color(DIM).size(12.5));
                ui.add_space(8.0);
                let mut beat_x = Vec::new();
                for (name, lane) in [("Kick", &mut self.find_kick), ("Snare", &mut self.find_snare)] {
                    ui.horizontal(|ui| {
                        ui.add_sized([46.0, 24.0], egui::Label::new(egui::RichText::new(name).color(TEXT)));
                        for (i, on) in lane.iter_mut().enumerate() {
                            if i % 4 == 0 && i > 0 {
                                ui.add_space(4.0);
                            }
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(22.0, 24.0), Sense::click());
                            if i % 4 == 0 && beat_x.len() < 4 {
                                beat_x.push(r.center().x);
                            }
                            let fill = if *on { ACCENT } else if i % 4 == 0 { LINE } else { CARD };
                            ui.painter().rect_filled(r.shrink(1.5), 3.0, fill);
                            if resp.clicked() {
                                *on = !*on;
                            }
                        }
                    });
                }
                let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 14.0), Sense::hover());
                for (b, x) in beat_x.iter().enumerate() {
                    ui.painter().text(Pos2::new(*x, row.center().y), Align2::CENTER_CENTER, (b + 1).to_string(), FontId::proportional(11.0), DIM);
                }
                ui.horizontal(|ui| {
                    if ui.small_button("Clear").clicked() {
                        self.find_kick = [false; 16];
                        self.find_snare = [false; 16];
                    }
                    if ui.small_button("Backbeat").on_hover_text("Start from a plain rock beat").clicked() {
                        self.find_kick = std::array::from_fn(|i| i == 0 || i == 8);
                        self.find_snare = std::array::from_fn(|i| i == 4 || i == 12);
                    }
                });
                ui.add_space(8.0);
                let found = find_grooves(&self.find_kick, &self.find_snare, 6);
                if found.is_empty() {
                    ui.label(egui::RichText::new("Nothing drawn yet.").color(DIM));
                }
                for m in found {
                    let s = &STYLES[m.style];
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(420.0), 40.0), Sense::click());
                    let p = ui.painter();
                    p.rect_filled(r, 6.0, if resp.hovered() { CARD } else { PANEL });
                    avatar(p, Pos2::new(r.left() + 20.0, r.center().y), 14.0, s);
                    p.text(Pos2::new(r.left() + 42.0, r.top() + 13.0), Align2::LEFT_CENTER, s.drummer, FontId::proportional(14.0), TEXT);
                    p.text(Pos2::new(r.left() + 42.0, r.top() + 29.0), Align2::LEFT_CENTER, format!("{} · beat {}", s.genre, m.pattern + 1), FontId::proportional(11.0), DIM);
                    // the beat itself, kick under snare
                    let x0 = r.left() + 190.0;
                    for (row, pat) in [s.snares[m.pattern], s.kicks[m.pattern]].iter().enumerate() {
                        for (i, c) in pat.bytes().take(16).enumerate() {
                            let cell = Rect::from_min_size(Pos2::new(x0 + i as f32 * 10.0 + (i / 4) as f32 * 3.0, r.top() + 9.0 + row as f32 * 12.0), Vec2::new(8.0, 9.0));
                            let col = match c {
                                b'X' | b'x' => ACCENT,
                                b'g' => ACCENT.gamma_multiply(0.4),
                                _ => LINE,
                            };
                            p.rect_filled(cell, 1.5, col);
                        }
                    }
                    p.text(Pos2::new(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, format!("{:.0}%", m.score * 100.0), FontId::proportional(13.0), if m.score > 0.8 { ACCENT } else { DIM });
                    if resp.on_hover_text(format!("Use {}'s beat {} on the {}", s.drummer, m.pattern + 1, self.sections[self.sel].name)).clicked() {
                        pick = Some(m);
                    }
                    ui.add_space(2.0);
                }
            });
        if let Some(m) = pick {
            if m.style != self.style {
                self.set_style(m.style);
            }
            self.genre = GENRES.iter().position(|g| *g == STYLES[m.style].genre).unwrap_or(self.genre);
            let perf = &mut self.sections[self.sel].perf;
            let (var, cx) = var_for_pattern(m.pattern, perf.complexity);
            perf.kick_snare.on = true;
            perf.kick_snare.var = var;
            perf.complexity = cx;
            self.status = format!("{} · beat {} on the {}", STYLES[m.style].drummer, m.pattern + 1, self.sections[self.sel].name);
        }
        self.find_open = open;
    }

    fn drum_map_window(&mut self, ctx: &egui::Context) {
        if !self.map_open {
            return;
        }
        let mut open = true;
        let mut map = self.engine.shared.lock().unwrap().drum_map;
        let before = map;
        egui::Window::new("Drum map")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(ctx.screen_rect().center() - Vec2::new(260.0, 260.0))
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(
                        "The MIDI note each drum is sent on. General MIDI suits Logic's Drum Kit Designer / Drummer, \
                         Addictive Drums, EZdrummer, Superior Drummer and most drum plug-ins. For anything else, use \
                         Auto-map with the kit's key map file, or set the notes by hand and save them as a map.",
                    )
                    .small()
                    .color(DIM),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Map");
                    egui::ComboBox::from_id_salt("drum-map").width(240.0).height(420.0).selected_text(self.map_label(&map)).show_ui(ui, |ui| {
                        if ui.selectable_label(map == gm_map(), "General MIDI").clicked() {
                            map = gm_map();
                        }
                        for p in &self.drum_maps {
                            let m = map_from(&p.notes);
                            if ui.selectable_label(map == m, &p.name).clicked() {
                                map = m;
                            }
                        }
                    });
                    if ui.button("Reset to General MIDI").clicked() {
                        map = gm_map();
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .button("Auto-map from kit file…")
                        .on_hover_text(
                            "Pick your drum plug-in's key map (a .txt with one \"note name\" per line, e.g. \"38 Snare Hit\"). \
                             Session Drummer reads the names and sends every drum to the right note. Pick several \
                             files to add them all to the Map list.",
                        )
                        .clicked()
                    {
                        self.ask_file(ui.ctx(), Ask::DrumMaps);
                    }
                });
                if !self.map_note.is_empty() {
                    ui.label(egui::RichText::new(&self.map_note).small().color(DIM));
                }
                ui.add_space(6.0);
                // General MIDI has no half-open hat, so let people choose what it becomes
                ui.horizontal(|ui| {
                    ui.label("Half-open hat plays as");
                    for (as_piece, name) in [(Piece::HatOpen, "Open hat"), (Piece::HatClosed, "Closed hat")] {
                        let note = map[as_piece.idx()];
                        if ui
                            .selectable_label(map[Piece::HatHalf.idx()] == note, name)
                            .on_hover_text("General MIDI has no half-open hi-hat. If another drum plug-in sounds too washy, choose Closed hat; if yours has a half-open note, set it below")
                            .clicked()
                        {
                            map[Piece::HatHalf.idx()] = note;
                        }
                    }
                });
                ui.add_space(6.0);
                egui::Grid::new("map-grid").num_columns(4).spacing([18.0, 4.0]).show(ui, |ui| {
                    for (i, p) in Piece::ALL.iter().enumerate() {
                        ui.label(p.label());
                        let n = &mut map[p.idx()];
                        ui.add(egui::DragValue::new(n).range(0..=127).custom_formatter(|v, _| note_name(v as u8)).speed(0.15));
                        if i % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.map_name).hint_text("Name, e.g. My e-kit").desired_width(180.0));
                    let name = self.map_name.trim().to_string();
                    if ui.add_enabled(!name.is_empty(), egui::Button::new("Save map")).clicked() {
                        let mut list = load_drum_maps();
                        list.retain(|p| p.name != name);
                        list.push(DrumMapPreset { name: name.clone(), notes: map.to_vec() });
                        list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                        self.status = match store_drum_maps(&list) {
                            Ok(()) => format!("Saved drum map \"{name}\""),
                            Err(e) => format!("Couldn't save the drum map: {e}"),
                        };
                        self.drum_maps = list;
                        self.map_name.clear();
                    }
                    let current = self.drum_maps.iter().find(|p| map_from(&p.notes) == map).map(|p| p.name.clone());
                    if let Some(cur) = current
                        && ui.button(format!("Delete \"{cur}\"")).clicked()
                    {
                        let mut list = load_drum_maps();
                        list.retain(|p| p.name != cur);
                        let _ = store_drum_maps(&list);
                        self.drum_maps = list;
                    }
                });
                // two drums on one note is fine (e.g. half-open on the open note), but say so
                let mut dup = Vec::new();
                for a in Piece::ALL {
                    for b in Piece::ALL {
                        if a.idx() < b.idx() && map[a.idx()] == map[b.idx()] && !matches!((a, b), (Piece::HatOpen | Piece::HatClosed, Piece::HatHalf)) {
                            dup.push(format!("{} + {}", a.label(), b.label()));
                        }
                    }
                }
                if !dup.is_empty() {
                    ui.label(egui::RichText::new(format!("Same note: {}", dup.join(", "))).small().color(ACCENT));
                }
            });
        if map != before {
            self.engine.shared.lock().unwrap().drum_map = map;
        }
        self.map_open = open;
    }

    fn zoom_box(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let pct = |z: f32| format!("{:.0}%", z * 100.0);
            egui::ComboBox::from_id_salt("zoom").width(64.0).selected_text(pct(self.zoom)).show_ui(ui, |ui| {
                for z in ZOOMS {
                    ui.selectable_value(&mut self.zoom, z, pct(z));
                }
            })
            .response
            .on_hover_text("Make everything smaller to fit a laptop screen, or bigger. Ctrl + and Ctrl - work too.");
            ui.label(egui::RichText::new("UI size").color(DIM));
        });
    }

    fn daw_bar(&mut self, ui: &mut egui::Ui) {
        if self.simple {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("DONE?").small().strong().color(ACCENT));
                if ui.button("Save whole song as MIDI…").on_hover_text("Opens in any music program, with any drum sounds").clicked() {
                    self.export(ui.ctx(), true, false);
                }
                ui.label(egui::RichText::new(&self.status).small().color(DIM));
                self.zoom_box(ui);
            });
            return;
        }
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("USE IN ANY DAW").small().strong().color(ACCENT));
            ui.add_space(6.0);
            if ui.button("Save section as MIDI…").clicked() {
                self.export(ui.ctx(), false, false);
            }
            if ui.button("Save whole song as MIDI…").clicked() {
                self.export(ui.ctx(), true, false);
            }
            if ui.button("Quick save to Music folder").on_hover_text("Saves the whole song to Music / Session Drummer").clicked() {
                self.export(ui.ctx(), true, true);
            }
            let map = self.engine.shared.lock().unwrap().drum_map;
            if ui
                .selectable_label(self.map_open, format!("Drum map: {}", self.map_label(&map)))
                .on_hover_text("Which MIDI note each drum is sent on (MIDI out and saved MIDI files)")
                .clicked()
            {
                self.map_open = !self.map_open;
            }
            ui.separator();
            if engine::PLUGIN {
                let mut sh = self.engine.shared.lock().unwrap();
                ui.checkbox(&mut sh.follow_host, "Follow host transport")
                    .on_hover_text("Play/stop, position and tempo come from your DAW. Untick to jam on your own.");
                ui.checkbox(&mut sh.midi_on, "Send MIDI to host")
                    .on_hover_text("Route this plug-in's MIDI output to any drum instrument");
                ui.label(egui::RichText::new("(?) Section notes").color(DIM)).on_hover_text(
                    "Steer the drummer from your DAW: put MIDI notes on this track. C0 plays the first section, C#0 the second, \
                     and so on up to B0 (the note is shown on each section above). The drummer loops that section from the bar \
                     the note starts on, until the next section note. Stop the DAW and it goes back to the song. \
                     (Logic and Ableton call MIDI note 24 \"C0\"; REAPER calls it C1.)",
                );
            } else {
                self.pads_menu(ui);
                ui.label(egui::RichText::new("MIDI out").color(DIM));
                let label = match &self.port {
                    PortChoice::Off => "Off".to_string(),
                    PortChoice::Virtual => "Session Drummer Out (virtual)".to_string(),
                    PortChoice::Port(n) => n.clone(),
                };
                let mut choice = self.port.clone();
                let r = egui::ComboBox::from_id_salt("port").width(90.0).truncate().selected_text(label).show_ui(ui, |ui| {
                    ui.selectable_value(&mut choice, PortChoice::Off, "Off");
                    if cfg!(unix) {
                        ui.selectable_value(&mut choice, PortChoice::Virtual, "Session Drummer Out (virtual)");
                    }
                    for p in &self.ports {
                        ui.selectable_value(&mut choice, PortChoice::Port(p.clone()), p);
                    }
                });
                if r.response.clicked() {
                    self.ports = engine::list_ports();
                }
                if choice != self.port {
                    self.port = choice.clone();
                    let _ = self.engine.midi.send(MidiMsg::SetPort(choice));
                }
}
            self.zoom_box(ui);
        });
        let midi = if engine::PLUGIN {
            "MIDI out: to the host (channel 10)".to_string()
        } else {
            self.engine.midi_status.lock().unwrap().clone()
        };
        // the pads: which kit is connected and what it last played
        let midi = {
            let sh = self.engine.shared.lock().unwrap();
            match (&sh.pads.connected, sh.pads.last) {
                (Some(n), last) => {
                    // show hits as they come, also while the song is stopped
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
                    let n = n.split(':').next().unwrap_or(n);
                    let hit = match last {
                        Some((_, Some(p))) => format!("last pad: {}", p.label()),
                        Some((note, None)) => format!("last pad sent note {note}, which has no drum here"),
                        None => "hit a pad to play".into(),
                    };
                    format!("{n} connected, {hit}    ·    {midi}")
                }
                _ => midi,
            }
        };
        let msg = if self.status.is_empty() { midi } else { format!("{}    ·    {}", self.status, midi) };
        ui.label(egui::RichText::new(msg).small().color(DIM));
        let gm = self.engine.shared.lock().unwrap().drum_map == gm_map();
        let txt = if gm {
            "Notes use the General MIDI drum layout (kick 36, snare 38, hi-hat 42…) on channel 10, so any drum plug-in plays them. Change it under Drum map."
        } else {
            "Notes use your drum map (see Drum map), on channel 10."
        };
        ui.label(egui::RichText::new(txt).small().color(DIM));
    }
}


// ---------------- widgets ----------------

/// The names of the controls that differ between two section settings.
fn perf_diff(a: &Perf, b: &Perf) -> Vec<&'static str> {
    let mut v = Vec::new();
    let near = |x: f32, y: f32| (x - y).abs() < 0.005;
    for (x, y, n) in [
        (a.complexity, b.complexity, "complexity"),
        (a.loudness, b.loudness, "loudness"),
        (a.fills, b.fills, "fills"),
        (a.swing, b.swing, "swing"),
        (a.ghost, b.ghost, "ghost notes"),
        (a.push, b.push, "push/pull"),
        (a.hat_open, b.hat_open, "hi-hat openness"),
        (a.humanize, b.humanize, "humanize"),
        (a.variation, b.variation, "bar variation"),
        (a.dynamics, b.dynamics, "dynamics"),
    ] {
        if !near(x, y) {
            v.push(n);
        }
    }
    for (x, y, n) in [(a.kick_snare, b.kick_snare, "kick & snare"), (a.hihat, b.hihat, "hi-hat"), (a.cymbals, b.cymbals, "cymbals"), (a.toms, b.toms, "toms"), (a.perc, b.perc, "percussion")] {
        if x != y {
            v.push(n);
        }
    }
    if a.perc_kind != b.perc_kind && b.perc.on {
        v.push("percussion sound");
    }
    if a.feel != b.feel {
        v.push("feel");
    }
    if a.crash_entry != b.crash_entry {
        v.push("crash on entry");
    }
    if a.count_in != b.count_in {
        v.push("count-in");
    }
    if a.ending != b.ending {
        v.push("ending");
    }
    v
}

/// Two sticks striking a drumhead, seen from above. Same geometry as
/// packaging/session-drummer.svg (drawn there on a disc of radius 46).
fn logo(p: &egui::Painter, r: Rect) {
    let c = r.center();
    let k = r.width() / 2.0 / 46.0;
    // Below ~40 px the rim ring crowds the disc, so the small master drops it
    // and draws heavier sticks.
    let small = r.width() < 40.0;
    p.circle_filled(c, 46.0 * k, ACCENT);
    if !small {
        p.circle_stroke(c, 38.0 * k, Stroke::new(3.5 * k, PANEL));
    }
    let heft = if small { 1.35 } else { 1.0 };
    for side in [-1.0_f32, 1.0] {
        let butt = c + Vec2::new(24.0 * side, -28.0) * k;
        let spread = 8.0;
        let tip = c + Vec2::new(-spread * side, 16.0) * k;
        let n = (tip - butt).normalized().rot90();
        let (w0, w1) = (4.0 * k * heft, 2.0 * k * heft);
        p.add(egui::Shape::convex_polygon(
            vec![butt + n * w0, tip + n * w1, tip - n * w1, butt - n * w0],
            PANEL,
            Stroke::NONE,
        ));
        p.circle_filled(tip, if small { 6.0 * k } else { 5.2 * k }, PANEL);
    }
}

fn meter(ui: &mut egui::Ui, level: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 26.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 2.0, CARD);
    let h = r.height() * level.clamp(0.0, 1.0);
    p.rect_filled(Rect::from_min_max(Pos2::new(r.left(), r.bottom() - h), r.max), 2.0, Color32::from_rgb(110, 210, 120));
}

fn avatar(p: &egui::Painter, c: Pos2, r: f32, s: &Style) {
    // the drummer's initial on their own colour, like a name on a kick-drum head
    let col = Color32::from_rgb(s.color[0], s.color[1], s.color[2]);
    p.circle_filled(c, r, col.gamma_multiply(0.45).to_opaque());
    p.circle_stroke(c, r - 1.0, Stroke::new(2.0_f32, col));
    p.text(c, Align2::CENTER_CENTER, &s.drummer[..1], FontId::proportional(r * 0.95), TEXT);
}

fn xy_pad(ui: &mut egui::Ui, size: f32, x: &mut f32, y: &mut f32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    if let Some(mp) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on()) {
            *x = ((mp.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            *y = (1.0 - (mp.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        }
    let p = ui.painter_at(rect);
    // warm gradient: brighter toward loud + complex
    let n = 12;
    for i in 0..n {
        for j in 0..n {
            let fx = (i as f32 + 0.5) / n as f32;
            let fy = 1.0 - (j as f32 + 0.5) / n as f32;
            let t = (fx * 0.5 + fy * 0.5).clamp(0.0, 1.0);
            let c = Color32::from_rgb((0x2e as f32 + t * 70.0) as u8, (0x2e as f32 + t * 46.0) as u8, (0x34 as f32 - t * 10.0) as u8);
            let w = rect.width() / n as f32;
            p.rect_filled(Rect::from_min_size(rect.min + Vec2::new(i as f32 * w, j as f32 * w), Vec2::splat(w + 0.5)), 0.0, c);
        }
    }
    for k in 1..4 {
        let f = k as f32 / 4.0;
        let s = Stroke::new(1.0_f32, Color32::from_white_alpha(14));
        p.line_segment([Pos2::new(rect.left() + rect.width() * f, rect.top()), Pos2::new(rect.left() + rect.width() * f, rect.bottom())], s);
        p.line_segment([Pos2::new(rect.left(), rect.top() + rect.height() * f), Pos2::new(rect.right(), rect.top() + rect.height() * f)], s);
    }
    p.rect_stroke(rect, 10.0, Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
    let f = FontId::proportional(13.0);
    p.text(Pos2::new(rect.center().x, rect.top() + 14.0), Align2::CENTER_CENTER, "Loud", f.clone(), TEXT);
    p.text(Pos2::new(rect.center().x, rect.bottom() - 14.0), Align2::CENTER_CENTER, "Soft", f.clone(), TEXT);
    p.text(Pos2::new(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, "Simple", f.clone(), TEXT);
    p.text(Pos2::new(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, "Complex", f, TEXT);
    let c = Pos2::new(rect.left() + *x * rect.width(), rect.top() + (1.0 - *y) * rect.height());
    p.line_segment([Pos2::new(c.x, rect.top()), Pos2::new(c.x, rect.bottom())], Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.35)));
    p.line_segment([Pos2::new(rect.left(), c.y), Pos2::new(rect.right(), c.y)], Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.35)));
    p.circle_filled(c, 15.0, ACCENT.gamma_multiply(0.25));
    p.circle_filled(c, 9.0, ACCENT);
    p.circle_stroke(c, 9.0, Stroke::new(2.0_f32, Color32::WHITE));
}

fn knob(ui: &mut egui::Ui, v: &mut f32, label: &str, size: f32) {
    ui.vertical(|ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
        if resp.dragged() {
            let d = resp.drag_delta();
            *v = (*v + (d.x - d.y) * 0.006).clamp(0.0, 1.0);
        }
        if resp.double_clicked() {
            *v = 0.5;
        }
        let p = ui.painter();
        let c = rect.center();
        let r = size / 2.0 - 4.0;
        p.circle_filled(c, r, CARD);
        let arc = |from: f32, to: f32| {
            let n = 40;
            (0..=n)
                .map(|i| {
                    let t = from + (to - from) * i as f32 / n as f32;
                    let a = std::f32::consts::PI * (0.75 + 1.5 * t);
                    c + Vec2::new(a.cos(), a.sin()) * (r + 1.0)
                })
                .collect::<Vec<_>>()
        };
        p.add(egui::Shape::line(arc(0.0, 1.0), Stroke::new(4.0_f32, LINE)));
        p.add(egui::Shape::line(arc(0.0, *v), Stroke::new(4.0_f32, ACCENT)));
        let a = std::f32::consts::PI * (0.75 + 1.5 * *v);
        p.line_segment([c + Vec2::new(a.cos(), a.sin()) * (r * 0.3), c + Vec2::new(a.cos(), a.sin()) * (r * 0.8)], Stroke::new(3.0_f32, TEXT));
        p.text(c + Vec2::new(0.0, r * 0.55), Align2::CENTER_CENTER, format!("{:.0}", *v * 100.0), FontId::proportional(10.0), DIM);
        ui.allocate_ui(Vec2::new(size, 16.0), |ui| {
            ui.centered_and_justified(|ui| ui.label(egui::RichText::new(label).color(TEXT)));
        });
    });
}

fn slider_row(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, lo: &str, hi: &str) {
    ui.label(egui::RichText::new(label).color(TEXT));
    ui.horizontal(|ui| {
        // the slider takes what its two end labels leave, so a narrow window
        // doesn't push the whole editor (and the pattern grid) off screen
        let font = egui::TextStyle::Small.resolve(ui.style());
        let tw = |t: &str| ui.fonts(|f| f.layout_no_wrap(t.to_string(), font.clone(), DIM).size().x);
        let room = ui.available_width() - tw(lo) - tw(hi) - 2.0 * ui.spacing().item_spacing.x - 2.0;
        ui.spacing_mut().slider_width = room.clamp(40.0, 100.0);
        ui.label(egui::RichText::new(lo).small().color(DIM));
        ui.add(egui::Slider::new(v, range).show_value(false));
        ui.label(egui::RichText::new(hi).small().color(DIM));
    });
    ui.add_space(1.0);
}

fn part_row(ui: &mut egui::Ui, label: &str, part: &mut Part, extra: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let (r, resp) = ui.allocate_exact_size(Vec2::new(34.0, 18.0), Sense::click());
        if resp.clicked() {
            part.on = !part.on;
        }
        let p = ui.painter();
        p.rect_filled(r, 9.0, if part.on { ACCENT } else { LINE });
        let kx = if part.on { r.right() - 9.0 } else { r.left() + 9.0 };
        p.circle_filled(Pos2::new(kx, r.center().y), 7.0, Color32::WHITE);
        ui.add_sized([96.0, 20.0], egui::Label::new(egui::RichText::new(label).color(if part.on { TEXT } else { DIM })));
        // pattern stepper
        for i in 0..5u8 {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(22.0, 18.0), Sense::click());
            if resp.clicked() {
                part.var = i;
                part.on = true;
            }
            let active = i <= part.var;
            let col = if !part.on {
                CARD.gamma_multiply(1.4)
            } else if active {
                ACCENT.gamma_multiply(0.55 + 0.45 * (i as f32 / 4.0))
            } else {
                LINE
            };
            ui.painter().rect_filled(r.shrink2(Vec2::new(2.0, 0.0)), 3.0, col);
        }
        ui.add_space(4.0);
        extra(ui);
    });
    ui.add_space(3.0);
}

/// Draws the kit; returns the group clicked (0 kick&snare, 1 hats, 2 cymbals, 3 toms, 4 perc).
fn draw_kit(p: &egui::Painter, rect: Rect, perf: &Perf, clock: f64, last: &[f64; NPIECE], click: Option<Pos2>) -> Option<usize> {
    let at = |fx: f32, fy: f32| Pos2::new(rect.left() + rect.width() * fx, rect.top() + rect.height() * fy);
    p.rect_filled(rect, 10.0, Color32::from_rgb(0x17, 0x17, 0x1a));
    // rug
    p.add(egui::Shape::ellipse_filled(at(0.5, 0.62), Vec2::new(rect.width() * 0.47, rect.height() * 0.36), Color32::from_rgb(0x2c, 0x22, 0x24)));
    let glow = |pieces: &[Piece]| -> f32 {
        pieces
            .iter()
            .map(|pc| (-(clock - last[pc.idx()]).max(0.0) * 9.0).exp() as f32)
            .fold(0.0, f32::max)
    };
    let brass = Color32::from_rgb(200, 160, 70);
    let shell = Color32::from_rgb(150, 40, 50);
    let head = Color32::from_rgb(230, 226, 214);
    struct D {
        c: Pos2,
        r: f32,
        group: usize,
        cymbal: bool,
        pieces: Vec<Piece>,
        on: bool,
        label: &'static str,
    }
    let perc_piece = match perf.perc_kind {
        PercKind::Tambourine => vec![Piece::Tambourine],
        PercKind::Shaker => vec![Piece::Shaker],
        PercKind::Clap => vec![Piece::Clap],
        PercKind::Cowbell => vec![Piece::Cowbell],
        PercKind::Congas => vec![Piece::CongaHi, Piece::CongaLo],
    };
    let ks = perf.kick_snare.on;
    let drums = vec![
        D { c: at(0.5, 0.66), r: 46.0, group: 0, cymbal: false, pieces: vec![Piece::Kick], on: ks, label: "Kick" },
        D { c: at(0.3, 0.6), r: 27.0, group: 0, cymbal: false, pieces: vec![Piece::Snare, Piece::SideStick, Piece::Clap], on: ks, label: "Snare" },
        D { c: at(0.39, 0.3), r: 21.0, group: 3, cymbal: false, pieces: vec![Piece::TomHigh], on: perf.toms.on, label: "" },
        D { c: at(0.6, 0.3), r: 23.0, group: 3, cymbal: false, pieces: vec![Piece::TomMid], on: perf.toms.on, label: "Toms" },
        D { c: at(0.74, 0.66), r: 31.0, group: 3, cymbal: false, pieces: vec![Piece::TomFloor], on: perf.toms.on, label: "" },
        D { c: at(0.12, 0.48), r: 26.0, group: 1, cymbal: true, pieces: vec![Piece::HatClosed, Piece::HatOpen, Piece::HatHalf, Piece::HatPedal], on: perf.hihat.on, label: "Hi-hat" },
        D { c: at(0.2, 0.17), r: 33.0, group: 2, cymbal: true, pieces: vec![Piece::Crash], on: perf.cymbals.on, label: "Crash" },
        D { c: at(0.86, 0.27), r: 38.0, group: 2, cymbal: true, pieces: vec![Piece::Ride, Piece::RideBell], on: perf.cymbals.on, label: "Ride" },
        D { c: at(0.48, 0.1), r: 14.0, group: 2, cymbal: true, pieces: vec![Piece::Splash], on: perf.cymbals.on, label: "" },
        D { c: at(0.67, 0.12), r: 22.0, group: 2, cymbal: true, pieces: vec![Piece::China], on: perf.cymbals.on, label: "" },
        D { c: at(0.91, 0.82), r: 17.0, group: 4, cymbal: false, pieces: perc_piece, on: perf.perc.on, label: "Perc" },
    ];
    let mut hit = None;
    for d in &drums {
        let g = glow(&d.pieces);
        let dim = if d.on { 1.0 } else { 0.3 };
        if d.cymbal {
            // a china is darker, with an upturned edge
            let china = d.pieces[0] == Piece::China;
            let col = if china { Color32::from_rgb(160, 110, 50) } else { brass }.gamma_multiply(dim);
            p.circle_filled(d.c, d.r, col);
            if china {
                p.circle_stroke(d.c, d.r - 2.0, Stroke::new(3.0_f32, Color32::from_rgb(110, 75, 30).gamma_multiply(dim)));
            }
            for k in 1..4 {
                p.circle_stroke(d.c, d.r * k as f32 / 4.0, Stroke::new(1.0_f32, Color32::from_black_alpha(50)));
            }
            p.circle_filled(d.c, 4.0, Color32::from_rgb(90, 70, 30));
        } else if d.group == 4 {
            p.circle_filled(d.c, d.r, Color32::from_rgb(120, 80, 50).gamma_multiply(dim));
            p.circle_stroke(d.c, d.r - 3.0, Stroke::new(3.0_f32, Color32::from_rgb(210, 200, 170).gamma_multiply(dim)));
        } else {
            p.circle_filled(d.c, d.r, shell.gamma_multiply(dim));
            p.circle_filled(d.c, d.r - 5.0, head.gamma_multiply(dim * 0.95));
            if d.group == 0 && d.r > 40.0 {
                p.circle_stroke(d.c, d.r - 14.0, Stroke::new(1.0_f32, Color32::from_black_alpha(40)));
            }
        }
        if g > 0.02 {
            p.circle_stroke(d.c, d.r + 2.0, Stroke::new(3.0_f32, ACCENT.gamma_multiply(g)));
            p.circle_filled(d.c, d.r, ACCENT.gamma_multiply(g * 0.35));
        }
        if !d.label.is_empty() {
            p.text(d.c + Vec2::new(0.0, d.r + 9.0), Align2::CENTER_CENTER, d.label, FontId::proportional(11.0), if d.on { TEXT } else { DIM });
        }
        if let Some(mp) = click
            && mp.distance(d.c) <= d.r {
                hit = Some(d.group);
            }
    }
    hit
}

/// Draws one bar. A click returns (row, step, the level shown there: 0 none,
/// 1 soft, 2 hard) so the caller can cycle it.
fn pattern_view(ui: &mut egui::Ui, events: &[Ev], bar_start: u32, meter: Meter, playhead: Option<f64>, edits: &[HitEdit]) -> Option<(u8, u8, u8)> {
    let n = meter.steps();
    let rows = &PATTERN_ROWS;
    let h = (ui.available_height() - 4.0).clamp(90.0, 170.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 8.0, PANEL);
    let lw = 66.0;
    // same cell size in every meter up to 16 steps; longer bars (5/4, 7/4,
    // 9/8, 12/8) squeeze their cells to fit the same width
    let gw = (rect.width() - lw - 8.0) / n.max(16) as f32;
    let rh = (rect.height() - 8.0) / rows.len() as f32;
    let mut cells = vec![vec![0u8; n]; rows.len()];
    let pulses = meter.pulses();
    for e in events.iter().filter(|e| e.tick + STEP / 2 >= bar_start && e.tick < bar_start + meter.bar_ticks() - STEP / 2) {
        let step = ((e.tick + STEP / 2).saturating_sub(bar_start) / STEP) as usize;
        if step >= n {
            continue;
        }
        for (ri, (_, ps)) in rows.iter().enumerate() {
            if ps.contains(&e.piece) {
                cells[ri][step] = cells[ri][step].max(e.vel);
            }
        }
    }
    let hover = resp.hover_pos();
    let mut clicked = None;
    let play_step = playhead.map(|ph| ((ph - bar_start as f64) / STEP as f64) as usize);
    for (ri, (name, _)) in rows.iter().enumerate() {
        let y = rect.top() + 4.0 + ri as f32 * rh;
        p.text(Pos2::new(rect.left() + 10.0, y + rh / 2.0), Align2::LEFT_CENTER, *name, FontId::proportional(11.5), DIM);
        for s in 0..n {
            let cell = Rect::from_min_size(Pos2::new(rect.left() + lw + s as f32 * gw, y), Vec2::new(gw, rh));
            let r = cell.shrink(1.5);
            let beat = pulses.contains(&s);
            let mut bg = if beat { Color32::from_rgb(0x30, 0x30, 0x35) } else { Color32::from_rgb(0x29, 0x29, 0x2d) };
            if play_step == Some(s) {
                bg = Color32::from_rgb(0x44, 0x40, 0x30);
            }
            let hovered = hover.is_some_and(|h| cell.contains(h));
            if hovered {
                bg = bg.gamma_multiply(1.5);
            }
            p.rect_filled(r, 3.0, bg);
            let v = cells[ri][s];
            if v > 0 {
                let a = 0.25 + 0.75 * (v as f32 / 127.0);
                p.rect_filled(r.shrink(2.0), 2.0, ACCENT.gamma_multiply(a));
            }
            if edits.iter().any(|e| e.row as usize == ri && e.step as usize == s) {
                p.rect_stroke(r, 3.0, Stroke::new(1.5_f32, TEXT), egui::StrokeKind::Inside);
            }
            if hovered && resp.clicked() {
                let shown = if v == 0 { 0 } else if v < 85 { 1 } else { 2 };
                clicked = Some((ri as u8, s as u8, shown));
            }
        }
    }
    if hover.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    clicked
}

/// How many sections can be cued by a MIDI note.
fn cue_notes() -> usize {
    (crate::player::CUE_HIGH - crate::player::CUE_LOW + 1) as usize
}

/// "C0", "C#0"… for section `i`'s cue note.
fn cue_note_name(i: usize) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let note = crate::player::CUE_LOW as usize + i;
    format!("{}{}", N[note % 12], note / 12 - 2)
}

pub fn style(ctx: &egui::Context) {
    // or egui swaps in its own light look when the desktop is set to light
    ctx.set_theme(egui::Theme::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(0x18, 0x18, 0x1b);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.8);
    v.selection.stroke = Stroke::new(1.0_f32, Color32::BLACK);
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.bg_fill = CARD;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x3c, 0x3c, 0x42);
    v.widgets.active.weak_bg_fill = ACCENT.gamma_multiply(0.6);
    v.slider_trailing_fill = true;
    v.override_text_color = None;
    ctx.set_visuals(v);
    // egui's "small" text is 9 px: too small for the hints, captions and
    // section headers that use it
    ctx.style_mut(|s| {
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(10.5));
    });
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Windows and macOS report their own light or dark setting after the
    /// window opens; the program is drawn for dark only.
    #[test]
    fn stays_dark_on_a_light_desktop() {
        let ctx = egui::Context::default();
        style(&ctx);
        let light = egui::RawInput { system_theme: Some(egui::Theme::Light), ..Default::default() };
        let _ = ctx.run(light, |ctx| {
            assert!(ctx.style().visuals.dark_mode);
            assert_eq!(ctx.style().visuals.panel_fill, BG);
        });
    }

    #[test]
    fn cue_note_names() {
        assert_eq!(cue_note_name(0), "C0");
        assert_eq!(cue_note_name(1), "C#0");
        assert_eq!(cue_note_name(11), "B0");
        assert_eq!(cue_notes(), 12);
    }

    /// A preset changes how a section plays, not how it starts or ends.
    #[test]
    fn user_preset_keeps_section_edges() {
        let st = &STYLES[0];
        let mut src = Perf::for_style(st);
        src.complexity = 0.9;
        src.count_in = true;
        src.ending = Ending::Stop;
        src.crash_entry = false;
        src.natural = false; // saved before 0.11
        let pr = UserPreset { name: "x".into(), drummer: st.drummer.into(), perf: src };
        let mut perf = Perf::for_style(st);
        perf.complexity = 0.1;
        apply_user_preset(&mut perf, &pr);
        assert_eq!(perf.complexity, 0.9);
        assert!(!perf.count_in);
        assert_eq!(perf.ending, Ending::Fill);
        assert!(perf.crash_entry);
        assert!(perf.natural);
    }
}
