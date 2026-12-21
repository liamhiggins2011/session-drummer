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
#[path = "../../src/listen/mod.rs"]
#[allow(dead_code)] // "Listen to a song" is standalone-only for now (phase 2 brings it here)
mod listen;
#[path = "../../src/ui.rs"]
#[allow(dead_code)]
mod ui;

mod engine;

use groove::PPQ;
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, resizable_window::ResizableWindow, EguiState};
use player::{Cue, Out, Player, Shared, CUE_HIGH, CUE_LOW};
use std::sync::{Arc, Mutex};

const CH10: u8 = 9;

const STEREO: NonZeroU32 = NonZeroU32::new(2).unwrap();
/// One stereo output per kit group (groove::GROUPS), dry, beside the full mix.
const STEMS: &[NonZeroU32] = &[STEREO; 6];
const STEM_NAMES: PortNames = PortNames {
    layout: Some("Multi-out (mix + 6 stems)"),
    main_input: None,
    main_output: Some("Mix"),
    aux_inputs: &[],
    aux_outputs: &["Kick", "Snare", "Toms", "Hi-hat", "Cymbals", "Percussion"],
};

const INSTRUMENT_LAYOUTS: &[AudioIOLayout] = &[
    // the first layout is what hosts get by default: the mix on outputs 1-2,
    // each drum group on its own stereo pair after it
    // (every layout has them: hosts such as REAPER switch to whichever
    // layout they like, and a stems-less one would leave those outputs silent)
    AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), aux_output_ports: STEMS, names: STEM_NAMES, ..AudioIOLayout::const_default() },
    AudioIOLayout { main_input_channels: NonZeroU32::new(2), main_output_channels: NonZeroU32::new(2), aux_output_ports: STEMS, names: STEM_NAMES, ..AudioIOLayout::const_default() },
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
}

impl<const KIND: u8> Default for SessionDrummer<KIND> {
    fn default() -> Self {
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

    fn task_executor(&mut self) -> TaskExecutor<Self> {
        Box::new(|task| match task {
            HostTask::SetTempo(bpm) => set_reaper_tempo(bpm),
        })
    }

    fn editor(&mut self, async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let app = self.app.clone();
        let params = self.params.clone();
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
                        if let Ok(json) = serde_json::to_string(&app.save()) {
                            let mut song = params.song.lock().unwrap();
                            if *song != json {
                                *song = json;
                            }
                        }
                    }
                    None => {
                        egui::CentralPanel::default().show(ctx, |ui| ui.label("Starting the drummer…"));
                    }
                }
            },
        )
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, _ctx: &mut impl InitContext<Self>) -> bool {
        self.sr = config.sample_rate;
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
                if let Ok(saved) = serde_json::from_str::<ui::Saved>(&song) {
                    app.restore(&saved);
                }
                self.restored = song;
            }
            app.refresh();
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
        let midi_on = {
            let shared = self.shared.clone();
            let mut sh = shared.lock().unwrap();
            if let Some((timing, note)) = cue {
                self.cue_note(&mut sh, &transport, timing, note);
            }
            self.follow_host(&mut sh, &transport);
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
