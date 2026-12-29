//! Session Drummer as a VST3 / CLAP instrument.
//!
//! Same drummers, song sections and built-in kit as the standalone app. While the
//! host plays, the drummer follows its tempo and position; it outputs stereo audio
//! from the built-in kit and General MIDI drum notes (channel 10) that can drive any
//! other drum instrument.

pub use nih_plug_egui::egui;

#[path = "../../src/groove.rs"]
#[allow(dead_code)]
mod groove;
#[path = "../../src/drummap.rs"]
mod drummap;
#[path = "../../src/midifile.rs"]
mod midifile;
#[path = "../../src/player.rs"]
mod player;
#[path = "../../src/samples.rs"]
#[allow(dead_code)]
mod samples;
#[path = "../../src/synth.rs"]
#[allow(dead_code)]
mod synth;
#[path = "../../src/describe.rs"]
mod describe;
#[path = "../../src/dialog.rs"]
mod dialog;
#[path = "../../src/listen/mod.rs"]
#[allow(dead_code)] // the file analysis is standalone-only; the plug-in listens live
mod listen;
#[path = "../../src/ui.rs"]
#[allow(dead_code)]
mod ui;

mod engine;

use groove::PPQ;
use nih_plug::prelude::*;
use ui::ListenCmd;
use nih_plug_egui::{create_egui_editor, resizable_window::ResizableWindow, EguiState};
use listen::live::Capture;
use player::{Cue, Out, Player, Shared, CUE_HIGH, CUE_LOW};
use std::sync::{Arc, Mutex};

const CH10: u8 = 9;

const STEREO: NonZeroU32 = NonZeroU32::new(2).unwrap();
/// The Listen input: the band (or a bass/guitar track) for the drummer to learn.
const LISTEN_IN: &[NonZeroU32] = &[STEREO];
/// One stereo output per kit group (groove::GROUPS), dry, beside the full mix.
const STEMS: &[NonZeroU32] = &[STEREO; 6];
const STEM_NAMES: PortNames = PortNames {
    layout: Some("Multi-out (mix + 6 stems)"),
    main_input: None,
    main_output: Some("Mix"),
    aux_inputs: &["Listen"],
    aux_outputs: &["Kick", "Snare", "Toms", "Hi-hat", "Cymbals", "Percussion"],
};

const INSTRUMENT_LAYOUTS: &[AudioIOLayout] = &[
    // the first layout is what hosts get by default: the mix on outputs 1-2,
    // each drum group on its own stereo pair after it
    // (every layout has them: hosts such as REAPER switch to whichever
    // layout they like, and a stems-less one would leave those outputs silent)
    AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), aux_input_ports: LISTEN_IN, aux_output_ports: STEMS, names: STEM_NAMES, ..AudioIOLayout::const_default() },
    AudioIOLayout { main_input_channels: NonZeroU32::new(2), main_output_channels: NonZeroU32::new(2), aux_input_ports: LISTEN_IN, aux_output_ports: STEMS, names: STEM_NAMES, ..AudioIOLayout::const_default() },
];
/// The MIDI-only version has no audio at all (like a MIDI FX slot plug-in).
const MIDI_LAYOUTS: &[AudioIOLayout] = &[AudioIOLayout::const_default()];
const FX_LAYOUTS: &[AudioIOLayout] = &[
    AudioIOLayout { main_input_channels: NonZeroU32::new(2), main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() },
    AudioIOLayout { main_input_channels: NonZeroU32::new(1), main_output_channels: NonZeroU32::new(1), ..AudioIOLayout::const_default() },
];

#[derive(Params)]
struct DrummerParams {
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,
    /// The whole song (drummer, sections, kit…) as JSON, saved inside the DAW project.
    #[persist = "song"]
    song: Mutex<String>,
    /// Levels the host can automate, on top of the mixer in the window.
    #[id = "out"]
    output: FloatParam,
    #[id = "kick"]
    kick: FloatParam,
    #[id = "snare"]
    snare: FloatParam,
    #[id = "toms"]
    toms: FloatParam,
    #[id = "hats"]
    hats: FloatParam,
    #[id = "cymbals"]
    cymbals: FloatParam,
    #[id = "perc"]
    perc: FloatParam,
}

fn gain_param(name: &str) -> FloatParam {
    FloatParam::new(
        name,
        1.0,
        FloatRange::Skewed { min: util::db_to_gain(-60.0), max: util::db_to_gain(6.0), factor: FloatRange::gain_skew_factor(-60.0, 6.0) },
    )
    .with_smoother(SmoothingStyle::Logarithmic(30.0))
    .with_unit(" dB")
    .with_value_to_string(formatters::v2s_f32_gain_to_db(1))
    .with_string_to_value(formatters::s2v_f32_gain_to_db())
}

impl DrummerParams {
    fn new() -> DrummerParams {
        DrummerParams {
            editor_state: EguiState::from_size(ui::BASE_SIZE.0 as u32, ui::BASE_SIZE.1 as u32),
            song: Mutex::new(String::new()),
            output: gain_param("Output"),
            kick: gain_param("Kick"),
            snare: gain_param("Snare"),
            toms: gain_param("Toms"),
            hats: gain_param("Hi-hat"),
            cymbals: gain_param("Cymbals"),
            perc: gain_param("Percussion"),
        }
    }

    /// The group levels in mixer order (groove::GROUPS).
    fn levels(&self) -> [&FloatParam; 6] {
        [&self.kick, &self.snare, &self.toms, &self.hats, &self.cymbals, &self.perc]
    }
}

/// Length of one host bar in ticks (4/4 when the host doesn't say).
fn bar_ticks(t: &Transport) -> f64 {
    let num = t.time_sig_numerator.unwrap_or(4).max(1) as f64;
    let den = t.time_sig_denominator.unwrap_or(4).max(1) as f64;
    num * 4.0 / den * PPQ as f64
}

/// Which of the three plug-ins in the bundle.
const INSTRUMENT: u8 = 0;
/// The same drummer as an audio effect, for hosts that only take effects (like Pro
/// Wave); its drums are mixed on top of the track's audio.
const AUDIO_FX: u8 = 1;
/// MIDI FX / note effect: no sound, only notes for the instrument after it (Logic's
/// MIDI FX slot, Bitwig/REAPER note FX). Other notes on the track pass through.
const MIDI_FX: u8 = 2;

struct SessionDrummer<const KIND: u8> {
    params: Arc<DrummerParams>,
    shared: Arc<Mutex<Shared>>,
    app: Arc<Mutex<Option<ui::App>>>,
    restored: String,
    player: Player,
    sr: f32,
    scratch: Vec<f32>,
    hits: Vec<(u32, Out)>,
    out: Vec<(u32, bool, u8, u8)>,
    offs: Vec<(u32, u8)>,
    gate: u32,
    host_was_playing: bool,
    was_playing: bool,
    /// MIDI FX: notes to send this block (passed-through and the drummer's), by time.
    events: Vec<NoteEvent<()>>,
    /// What the Listen input heard (phase 2). The audio thread only `try_lock`s it.
    capture: Arc<Mutex<Capture>>,
    /// The layout in use has a main input (the FX's track audio).
    main_in: bool,
    listen_was_playing: bool,
}

/// Keep the plug-in's code in memory once it has been used. Our threads (loading a kit,
/// MIDI out) and nih_plug's hidden message window can outlive the last instance, and Windows
/// unloads a DLL under them: the host then crashes in code that is gone.
#[cfg(windows)]
fn stay_loaded() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleExW(flags: u32, address: *const std::ffi::c_void, module: *mut *mut std::ffi::c_void) -> i32;
    }
    const PIN: u32 = 1;
    const FROM_ADDRESS: u32 = 4;
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let mut module = std::ptr::null_mut();
        // SAFETY: the address is a function in this DLL, and `module` outlives the call
        let ok = unsafe { GetModuleHandleExW(PIN | FROM_ADDRESS, stay_loaded as *const std::ffi::c_void, &mut module) };
        debug_assert_ne!(ok, 0);
    });
}

impl<const KIND: u8> Default for SessionDrummer<KIND> {
    fn default() -> Self {
        #[cfg(windows)]
        stay_loaded();
        Self {
            params: Arc::new(DrummerParams::new()),
            shared: Arc::new(Mutex::new(Shared::new())),
            app: Arc::new(Mutex::new(None)),
            restored: String::new(),
            player: Player::new(),
            sr: 48000.0,
            scratch: Vec::new(),
            hits: Vec::with_capacity(256),
            out: Vec::with_capacity(512),
            offs: Vec::with_capacity(128),
            gate: 4320,
            host_was_playing: false,
            was_playing: false,
            events: Vec::with_capacity(512),
            capture: Arc::new(Mutex::new(Capture::new())),
            main_in: false,
            listen_was_playing: false,
        }
    }
}

impl<const KIND: u8> SessionDrummer<KIND> {
    const FX: bool = KIND == AUDIO_FX;

    /// Follow the host's play state, tempo and song position.
    fn follow_host(&mut self, sh: &mut Shared, t: &Transport) {
        if !sh.follow_host {
            sh.host_tempo = None;
            self.host_was_playing = false;
            return;
        }
        sh.host_tempo = t.tempo.map(|x| x as f32);
        if let Some(tp) = sh.host_tempo {
            sh.tempo = tp;
        }
        if t.playing {
            if let (Some(beats), Some(cue)) = (t.pos_beats(), sh.cue.as_mut()) {
                // a cued section loops, counted from the bar where its note began
                let ticks = beats * PPQ as f64;
                let bar = bar_ticks(t);
                let origin = *cue.origin.get_or_insert((ticks / bar).floor() * bar);
                let (a, b) = cue.range;
                let len = b.saturating_sub(a).max(1) as f64;
                let target = a as f64 + (ticks - origin).rem_euclid(len);
                if !sh.playing || (target - sh.pos).abs() > 4.0 {
                    sh.seek = None;
                    sh.pos = target;
                    self.player.resync(sh);
                }
                sh.playing = true;
                self.host_was_playing = true;
                return;
            }
            match t.pos_beats() {
                Some(beats) => {
                    let (a, b) = sh.range;
                    let len = b.saturating_sub(a).max(1) as f64;
                    let ticks = (beats * PPQ as f64).max(0.0);
                    if !sh.loop_on && ticks >= len {
                        // played through once; stay quiet until the host rewinds
                        sh.playing = false;
                    } else {
                        let target = a as f64 + if sh.loop_on { ticks.rem_euclid(len) } else { ticks };
                        if !sh.playing || (target - sh.pos).abs() > 4.0 {
                            sh.seek = None;
                            sh.pos = target;
                            self.player.resync(sh);
                        }
                        sh.playing = true;
                    }
                }
                None => {
                    if !self.host_was_playing {
                        sh.playing = true;
                    }
                }
            }
        } else if self.host_was_playing {
            sh.playing = false;
            // the next play starts from the song again, until a note says otherwise
            sh.cue = None;
        }
        self.host_was_playing = t.playing;
    }

    /// Store this block of the Listen input and the host's bar lines; when
    /// the host stops after enough new bars, ask for a learn. Real-time safe:
    /// never waits for the capture, never allocates.
    /// True = start a learn now.
    fn listen(&mut self, sh: &mut Shared, t: &Transport, buffer: &Buffer, aux: &AuxiliaryBuffers) -> bool {
        let Ok(mut cap) = self.capture.try_lock() else {
            // the analysis has it (only ever while stopped)
            return false;
        };
        let frames = buffer.samples();
        if sh.listen.on && t.playing && cap.ready() {
            if let (Some(secs), Some(beats), Some(bpm)) = (t.pos_seconds(), t.pos_beats(), t.tempo) {
                // the Listen port if the host feeds it, else the track's own input
                match aux.inputs.first() {
                    Some(b) if b.channels() > 0 && !(KIND == AUDIO_FX && self.main_in) => cap.write(b.as_slice_immutable(), self.sr, secs),
                    _ if self.main_in => cap.write(buffer.as_slice_immutable(), self.sr, secs),
                    _ => cap.level = 0.0,
                }
                let qpb = bar_ticks(t) / PPQ as f64;
                cap.quarters_per_bar = qpb;
                cap.beats_per_bar = t.time_sig_numerator.unwrap_or(4).clamp(1, 32) as u8;
                let bar_start = t.bar_start_pos_beats().unwrap_or((beats / qpb).floor() * qpb);
                let bar = t.bar_number().map(|b| b.max(0) as usize).unwrap_or((bar_start / qpb).round().max(0.0) as usize);
                let spb = 60.0 / bpm;
                cap.bar_line(bar, secs - (beats - bar_start) * spb, false);
                cap.cover(bar);
                // a bar line inside this block: its exact time
                let next = bar_start + qpb;
                let end = beats + frames as f64 / self.sr as f64 / spb;
                if next > beats && next <= end {
                    // (the next block covers bar + 1: a stop right on the line adds no bar)
                    cap.bar_line(bar + 1, secs + (next - beats) * spb, true);
                }
                sh.listen.bar = bar as u32;
            }
        } else {
            cap.level = 0.0;
        }
        let learn = !t.playing && self.listen_was_playing && sh.listen.on && cap.wants_learn() && !sh.listen.learning;
        if learn {
            sh.listen.learning = true;
        }
        self.listen_was_playing = t.playing;
        sh.listen.level = cap.level;
        sh.listen.new_bars = cap.new_bars;
        sh.listen.covered = cap.covered_bars();
        learn
    }

    /// A note-on from the host: C0…B0 cue a section (held notes are latched).
    fn cue_note(&self, sh: &mut Shared, t: &Transport, timing: u32, note: u8) {
        if !(CUE_LOW..=CUE_HIGH).contains(&note) {
            return;
        }
        let section = (note - CUE_LOW) as usize;
        let Some((range, events)) = sh.cue_tracks.get(section).cloned() else {
            return;
        };
        // where the note sits on the host timeline, snapped to the nearest bar
        // line (a note played a little late still starts the section's bar 1)
        let origin = match (t.playing, t.pos_beats(), t.tempo) {
            (true, Some(beats), Some(bpm)) => {
                let ticks = (beats + timing as f64 / self.sr as f64 * bpm / 60.0) * PPQ as f64;
                let bar = bar_ticks(t);
                Some((ticks / bar).round() * bar)
            }
            _ => None,
        };
        sh.cue = Some(Cue { section, events, range, origin });
    }

    /// Turn the player's hits into timed note on/off pairs for the host.
    fn schedule_midi(&mut self, frames: u32, midi_on: bool) {
        self.out.clear();
        for &(f, o) in &self.hits {
            match o {
                Out::Note(n, v) if midi_on => {
                    if let Some(i) = self.offs.iter().position(|&(_, m)| m == n) {
                        self.offs.swap_remove(i);
                        self.out.push((f, false, n, 0));
                    }
                    self.out.push((f, true, n, v));
                    self.offs.push((f + self.gate, n));
                }
                Out::Note(..) => {}
                Out::AllOff => {
                    for (_, n) in self.offs.drain(..) {
                        self.out.push((f, false, n, 0));
                    }
                }
            }
        }
        let out = &mut self.out;
        self.offs.retain_mut(|(t, n)| {
            if *t < frames {
                out.push((*t, false, *n, 0));
                false
            } else {
                *t -= frames;
                true
            }
        });
        // time order; at the same instant, note-offs before note-ons
        self.out.sort_by_key(|&(t, on, _, _)| (t, on));
    }
}

impl<const KIND: u8> Plugin for SessionDrummer<KIND> {
    const NAME: &'static str = match KIND {
        AUDIO_FX => "Session Drummer FX",
        MIDI_FX => "Session Drummer MIDI",
        _ => "Session Drummer",
    };
    const VENDOR: &'static str = "Session Drummer";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = match KIND {
        AUDIO_FX => FX_LAYOUTS,
        MIDI_FX => MIDI_LAYOUTS,
        _ => INSTRUMENT_LAYOUTS,
    };

    // notes C0–B0 on the instrument's track pick a section (see player::CUE_LOW)
    // (the MIDI FX also takes and passes on CCs: mod wheel, sustain... for the instrument after it)
    const MIDI_INPUT: MidiConfig = match KIND {
        AUDIO_FX => MidiConfig::None,
        MIDI_FX => MidiConfig::MidiCCs,
        _ => MidiConfig::Basic,
    };
    const MIDI_OUTPUT: MidiConfig = match KIND {
        AUDIO_FX => MidiConfig::None,
        MIDI_FX => MidiConfig::MidiCCs,
        _ => MidiConfig::Basic,
    };

    type SysExMessage = ();
    type BackgroundTask = HostTask;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn filter_state(state: &mut PluginState) {
        mark_untouched(state);
    }

    fn task_executor(&mut self) -> TaskExecutor<Self> {
        let (capture, app, params, shared) = (self.capture.clone(), self.app.clone(), self.params.clone(), self.shared.clone());
        Box::new(move |task| match task {
            HostTask::SetTempo(bpm) => set_reaper_tempo(bpm),
            HostTask::Learn => {
                // analysis runs here, off the audio thread, while the host is stopped
                let learned = capture.lock().unwrap().learn();
                // SESSION_DRUMMER_LISTEN_TEST=<file>: write what was learned (a real-host check)
                if let Some(out) = std::env::var_os("SESSION_DRUMMER_LISTEN_TEST") {
                    let report = match &learned {
                        Ok(h) => listen::summary(h, 0.0).to_string(),
                        Err(e) => serde_json::json!({ "error": e }).to_string(),
                    };
                    let _ = std::fs::write(out, report + "\n");
                }
                if let Some(app) = app.lock().unwrap().as_mut() {
                    match learned {
                        Ok(h) => app.apply_live(h),
                        Err(e) => app.set_status(e),
                    }
                    store_song(app, &params);
                }
                shared.lock().unwrap().listen.learning = false;
            }
        })
    }

    fn editor(&mut self, async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let app = self.app.clone();
        let params = self.params.clone();
        let (capture, shared) = (self.capture.clone(), self.shared.clone());
        create_egui_editor(
            self.params.editor_state.clone(),
            None::<f32>,
            |ctx, _| ui::style(ctx),
            move |ctx, _setter, shown_zoom| {
                let mut guard = app.lock().unwrap();
                match guard.as_mut() {
                    Some(app) => {
                        app.host_can_set_tempo = reaper_can_set_tempo();
                        // drag the bottom-right corner to resize the window
                        ResizableWindow::new("session-drummer")
                            .min_size(egui::Vec2::new(ui::MIN_SIZE.0, ui::MIN_SIZE.1))
                            .show(ctx, &params.editor_state, |ui| app.draw_in(ui));
                        // a new UI size: make the window fit it (not on opening,
                        // so a size the user dragged to is kept)
                        if shown_zoom.is_some_and(|z| (z - app.zoom).abs() > 1e-3) {
                            let (w, h) = ui::BASE_SIZE;
                            params.editor_state.set_requested_size(((w * app.zoom).round() as u32, (h * app.zoom).round() as u32));
                        }
                        *shown_zoom = Some(app.zoom);
                        // REAPER's API only runs on its main thread
                        if let Some(t) = app.host_tempo_request.take() {
                            async_executor.execute_gui(HostTask::SetTempo(t));
                        }
                        match app.listen_cmd.take() {
                            // the capture buffer is allocated here, never on the audio thread
                            Some(ListenCmd::Ready) => capture.lock().unwrap().ensure_buffer(),
                            Some(ListenCmd::Learn) => {
                                shared.lock().unwrap().listen.learning = true;
                                async_executor.execute_background(HostTask::Learn);
                            }
                            Some(ListenCmd::Forget) => capture.lock().unwrap().clear(),
                            None => {}
                        }
                        store_song(app, &params);
                    }
                    None => {
                        egui::CentralPanel::default().show(ctx, |ui| ui.label("Starting the drummer…"));
                    }
                }
            },
        )
    }

    fn initialize(&mut self, layout: &AudioIOLayout, config: &BufferConfig, ctx: &mut impl InitContext<Self>) -> bool {
        self.sr = config.sample_rate;
        self.main_in = layout.main_input_channels.is_some();
        self.gate = (0.09 * config.sample_rate) as u32;
        // SESSION_DRUMMER_REAPER_TEST=<file>: set REAPER's tempo to 123 and
        // write what REAPER reports back (a check that the REAPER API works)
        if let Some(out) = std::env::var_os("SESSION_DRUMMER_REAPER_TEST") {
            set_reaper_tempo(123.0);
            let got = nih_plug::wrapper::clap::reaper::func(c"Master_GetTempo").map(|f| {
                // SAFETY: double Master_GetTempo()
                let f: unsafe extern "C" fn() -> f64 = unsafe { std::mem::transmute(f) };
                unsafe { f() }
            });
            let _ = std::fs::write(out, format!("{got:?}\n"));
        }
        self.scratch = vec![0.0; config.max_buffer_size as usize * 2];
        let mut guard = self.app.lock().unwrap();
        if guard.is_none() {
            *guard = Some(ui::App::new(engine::Engine::with_shared(self.shared.clone()), None));
        }
        let song = self.params.song.lock().unwrap().clone();
        if let Some(app) = guard.as_mut() {
            if !song.is_empty() && song != self.restored {
                if song == UNTOUCHED_BEFORE_NATURAL {
                    app.set_natural(false);
                    app.set_hats_fills(false);
                    app.set_clear(false);
                    app.set_studio(false);
                } else if song == UNTOUCHED_BEFORE_HATS_FILLS {
                    app.set_hats_fills(false);
                    app.set_clear(false);
                    app.set_studio(false);
                } else if let Ok(saved) = serde_json::from_str::<ui::Saved>(&song) {
                    app.restore(&saved);
                }
                self.restored = song;
            }
            app.refresh();
        }
        drop(guard);
        let mut sh = self.shared.lock().unwrap();
        sh.listen.can = KIND != MIDI_FX;
        sh.listen.own_input = KIND == AUDIO_FX;
        sh.listen.vst3 = ctx.plugin_api() == PluginApi::Vst3;
        if KIND == MIDI_FX {
            sh.listen.on = false;
        } else if sh.listen.on || (KIND == INSTRUMENT && std::env::var_os("SESSION_DRUMMER_LISTEN_TEST").is_some()) {
            sh.listen.on = true;
            // a project saved with listening on: ready before playback starts
            self.capture.lock().unwrap().ensure_buffer();
        }
        true
    }

    fn reset(&mut self) {
        self.offs.clear();
        let shared = self.shared.clone();
        let sh = shared.lock().unwrap();
        self.player.resync(&sh);
    }

    fn process(&mut self, buffer: &mut Buffer, aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let frames = buffer.samples();
        if self.scratch.len() < frames * 2 {
            self.scratch.resize(frames * 2, 0.0);
        }
        // the last section note in this block wins; as a MIDI FX everything
        // else on the track (a keyboard part, CCs) goes on to the instrument
        let mut cue = None;
        self.events.clear();
        while let Some(ev) = context.next_event() {
            let is_cue = matches!(ev, NoteEvent::NoteOn { note, .. } | NoteEvent::NoteOff { note, .. } if (CUE_LOW..=CUE_HIGH).contains(&note));
            if let NoteEvent::NoteOn { timing, note, .. } = ev
                && is_cue
            {
                cue = Some((timing, note));
            }
            if KIND == MIDI_FX && !is_cue {
                self.events.push(ev);
            }
        }
        let transport = context.transport().clone();
        let mut learn = false;
        let midi_on = {
            let shared = self.shared.clone();
            let mut sh = shared.lock().unwrap();
            if let Some((timing, note)) = cue {
                self.cue_note(&mut sh, &transport, timing, note);
            }
            self.follow_host(&mut sh, &transport);
            if KIND != MIDI_FX {
                learn = self.listen(&mut sh, &transport, buffer, aux);
            }
            for (t, p) in sh.trim.iter_mut().zip(self.params.levels()) {
                *t = p.smoothed.next_step(frames as u32);
            }
            if KIND == MIDI_FX {
                // notes only: no drum sound to render, MIDI always on
                sh.sound_on = false;
                sh.midi_on = true;
            }
            self.player.want_stems = KIND == INSTRUMENT && aux.outputs.len() >= 6;
            self.hits.clear();
            let hits = &mut self.hits;
            self.player.process(&mut sh, self.sr, &mut self.scratch[..frames * 2], 2, &mut |f, o| hits.push((f as u32, o)));
            if self.was_playing && !sh.playing {
                self.hits.push((frames.saturating_sub(1) as u32, Out::AllOff));
            }
            self.was_playing = sh.playing;
            sh.midi_on
        };
        if learn {
            context.execute_background(HostTask::Learn);
        }
        self.schedule_midi(frames as u32, midi_on && !Self::FX);
        for &(timing, on, note, vel) in &self.out {
            self.events.push(if on {
                NoteEvent::NoteOn { timing, voice_id: None, channel: CH10, note, velocity: vel as f32 / 127.0 }
            } else {
                NoteEvent::NoteOff { timing, voice_id: None, channel: CH10, note, velocity: 0.0 }
            });
        }
        // hosts want output events in time order (stable: offs stay before ons)
        self.events.sort_by_key(|e| e.timing());
        for ev in self.events.drain(..) {
            context.send_event(ev);
        }
        let mut gain = [0f32; 8192];
        let gain = &mut gain[..frames.min(8192)];
        for g in gain.iter_mut() {
            *g = self.params.output.smoothed.next();
        }
        let gain_at = |i: usize| gain[i.min(gain.len() - 1)];
        let out = buffer.as_slice();
        let ch_mono = out.len() == 1;
        for (c, ch) in out.iter_mut().enumerate() {
            let side = c.min(1);
            for (i, s) in ch.iter_mut().enumerate() {
                let d = if ch_mono { 0.5 * (self.scratch[i * 2] + self.scratch[i * 2 + 1]) } else { self.scratch[i * 2 + side] };
                let d = d * gain_at(i);
                // the effect version keeps the track's own audio and adds the drums on top
                *s = if Self::FX { *s + d } else { d };
            }
        }
        if self.player.want_stems {
            for (k, buf) in aux.outputs.iter_mut().take(6).enumerate() {
                for (c, ch) in buf.as_slice().iter_mut().enumerate() {
                    let side = c.min(1);
                    for (i, s) in ch.iter_mut().enumerate() {
                        *s = self.player.stems.get(i * 12 + k * 2 + side).copied().unwrap_or(0.0) * gain_at(i);
                    }
                }
            }
        }
        ProcessStatus::KeepAlive
    }
}

impl<const KIND: u8> ClapPlugin for SessionDrummer<KIND> {
    const CLAP_ID: &'static str = match KIND {
        AUDIO_FX => "com.hirephaze.session-drummer-fx",
        MIDI_FX => "com.hirephaze.session-drummer-midi",
        _ => "com.hirephaze.session-drummer",
    };
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A virtual session drummer that follows your song");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    // the first feature decides the Audio Unit type: instrument = aumu,
    // audio-effect = aufx, note-effect = aumi (Logic's MIDI FX slot)
    const CLAP_FEATURES: &'static [ClapFeature] = match KIND {
        AUDIO_FX => &[ClapFeature::AudioEffect, ClapFeature::Drum, ClapFeature::Stereo, ClapFeature::Mono],
        MIDI_FX => &[ClapFeature::NoteEffect, ClapFeature::Drum, ClapFeature::Utility],
        _ => &[ClapFeature::Instrument, ClapFeature::Drum, ClapFeature::NoteEffect, ClapFeature::Stereo],
    };
}

impl<const KIND: u8> Vst3Plugin for SessionDrummer<KIND> {
    const VST3_CLASS_ID: [u8; 16] = match KIND {
        AUDIO_FX => *b"SessionDrumFX001",
        MIDI_FX => *b"SessionDrumMIDI1",
        _ => *b"SessionDrummer01",
    };
    // a MIDI-only VST3 is an "Instrument|Tools" event processor (as in NIH-plug's
    // MIDI examples), so hosts offer it on MIDI / instrument tracks
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = match KIND {
        AUDIO_FX => &[Vst3SubCategory::Fx, Vst3SubCategory::Stereo],
        MIDI_FX => &[Vst3SubCategory::Instrument, Vst3SubCategory::Tools],
        _ => &[Vst3SubCategory::Instrument, Vst3SubCategory::Drum],
    };
}

nih_export_clap!(SessionDrummer<INSTRUMENT>, SessionDrummer<AUDIO_FX>, SessionDrummer<MIDI_FX>);
nih_export_vst3!(SessionDrummer<INSTRUMENT>, SessionDrummer<AUDIO_FX>, SessionDrummer<MIDI_FX>);

/// Work the plug-in hands to the host's main thread.
#[derive(Debug, Clone, Copy)]
pub enum HostTask {
    /// Set the host's project tempo (REAPER only).
    SetTempo(f32),
    /// Learn the song from what the Listen input heard.
    Learn,
}

/// Stands in for the song of a project where the drummer was never touched
/// and that was saved before 0.11 (see `mark_untouched`).
const UNTOUCHED_BEFORE_NATURAL: &str = "untouched before 0.11";
/// The same for 0.11, before the 0.12 hi-hats and fills.
const UNTOUCHED_BEFORE_HATS_FILLS: &str = "untouched before 0.12";

/// A drummer nobody changed saves no song and opens with the starting one.
/// New songs start with "Natural playing" on, so in a project from before
/// 0.11 that would change how it sounds: mark it, to open with it off. The
/// 0.12 hi-hats and fills likewise.
fn mark_untouched(state: &mut PluginState) {
    let mut v = state.version.split('.').map(|n| n.parse::<u32>().unwrap_or(0));
    let mark = match (v.next().unwrap_or(0), v.next().unwrap_or(0)) {
        v if v < (0, 11) => UNTOUCHED_BEFORE_NATURAL,
        v if v < (0, 12) => UNTOUCHED_BEFORE_HATS_FILLS,
        _ => return,
    };
    if let Some(song) = state.fields.get_mut("song")
        && song == "\"\"" {
            *song = format!("\"{mark}\"");
        }
}

/// Keep the song saved in the DAW project in step with the window.
fn store_song(app: &ui::App, params: &DrummerParams) {
    if let Ok(json) = serde_json::to_string(&app.save()) {
        let mut song = params.song.lock().unwrap();
        if *song != json {
            *song = json;
        }
    }
}

/// REAPER's `SetCurrentBPM`, when running in REAPER as a CLAP plug-in.
fn reaper_set_bpm() -> Option<unsafe extern "C" fn(*mut std::ffi::c_void, f64, bool)> {
    let f = nih_plug::wrapper::clap::reaper::func(c"SetCurrentBPM")?;
    // SAFETY: reaper_plugin_functions.h: void SetCurrentBPM(ReaProject* __proj, double bpm, bool wantUndo)
    Some(unsafe { std::mem::transmute::<*mut std::ffi::c_void, unsafe extern "C" fn(*mut std::ffi::c_void, f64, bool)>(f) })
}

fn reaper_can_set_tempo() -> bool {
    reaper_set_bpm().is_some()
}

/// Change REAPER's tempo for the current project (as an undoable step).
/// Runs on the host's main thread.
fn set_reaper_tempo(bpm: f32) {
    if let Some(set) = reaper_set_bpm() {
        // SAFETY: called on REAPER's main thread; a null project is the current one
        unsafe { set(std::ptr::null_mut(), bpm.clamp(40.0, 240.0) as f64, true) };
    }
}

#[cfg(test)]
thread_local! {
    static REMOVED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
impl<const KIND: u8> Drop for SessionDrummer<KIND> {
    fn drop(&mut self) {
        REMOVED.with(|n| n.set(n.get() + 1));
    }
}

/// The editor used to keep its own instance alive, so a removed plug-in never
/// went away (and crashed Windows hosts).
#[test]
fn a_removed_plugin_is_gone() {
    use nih_plug::wrapper::{clap::Wrapper as Clap, vst3::Wrapper as Vst3};
    drop(Vst3::<SessionDrummer<INSTRUMENT>>::new());
    assert_eq!(REMOVED.with(|n| n.get()), 1, "VST3");

    unsafe extern "C" fn no_extension(_: *const nih_plug::wrapper::clap::clap_host, _: *const std::ffi::c_char) -> *const std::ffi::c_void {
        std::ptr::null()
    }
    unsafe extern "C" fn nothing(_: *const nih_plug::wrapper::clap::clap_host) {}
    let host = nih_plug::wrapper::clap::clap_host {
        clap_version: nih_plug::wrapper::clap::CLAP_VERSION,
        host_data: std::ptr::null_mut(),
        name: c"test".as_ptr(),
        vendor: c"".as_ptr(),
        url: c"".as_ptr(),
        version: c"".as_ptr(),
        get_extension: Some(no_extension),
        request_restart: Some(nothing),
        request_process: Some(nothing),
        request_callback: Some(nothing),
    };
    // SAFETY: `host` outlives the wrapper
    drop(unsafe { Clap::<SessionDrummer<INSTRUMENT>>::new(&host) });
    assert_eq!(REMOVED.with(|n| n.get()), 2, "CLAP");
}
