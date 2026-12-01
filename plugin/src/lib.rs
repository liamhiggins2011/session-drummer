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
#[path = "../../src/ui.rs"]
#[allow(dead_code)]
mod ui;

mod engine;

use groove::PPQ;
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, EguiState};
use player::{Out, Player, Shared};
use std::sync::{Arc, Mutex};

const WIDTH: u32 = 1320;
const HEIGHT: u32 = 840;
const CH10: u8 = 9;

const INSTRUMENT_LAYOUTS: &[AudioIOLayout] = &[
    AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() },
    AudioIOLayout { main_input_channels: NonZeroU32::new(2), main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() },
];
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
}

/// `FX = false`: instrument. `FX = true`: the same drummer as an audio effect, for hosts
/// that only take effects (like Pro Wave); its drums are mixed on top of the track's audio.
struct SessionDrummer<const FX: bool> {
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
}

impl<const FX: bool> Default for SessionDrummer<FX> {
    fn default() -> Self {
        Self {
            params: Arc::new(DrummerParams {
                editor_state: EguiState::from_size(WIDTH, HEIGHT),
                song: Mutex::new(String::new()),
            }),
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
        }
    }
}

impl<const FX: bool> SessionDrummer<FX> {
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
        }
        self.host_was_playing = t.playing;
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

impl<const FX: bool> Plugin for SessionDrummer<FX> {
    const NAME: &'static str = if FX { "Session Drummer FX" } else { "Session Drummer" };
    const VENDOR: &'static str = "Session Drummer";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = if FX { FX_LAYOUTS } else { INSTRUMENT_LAYOUTS };

    const MIDI_INPUT: MidiConfig = MidiConfig::None;
    const MIDI_OUTPUT: MidiConfig = if FX { MidiConfig::None } else { MidiConfig::Basic };

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let app = self.app.clone();
        let params = self.params.clone();
        create_egui_editor(
            self.params.editor_state.clone(),
            (),
            |ctx, _| ui::style(ctx),
            move |ctx, _setter, _| {
                let mut guard = app.lock().unwrap();
                match guard.as_mut() {
                    Some(app) => {
                        app.draw(ctx);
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

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let frames = buffer.samples();
        if self.scratch.len() < frames * 2 {
            self.scratch.resize(frames * 2, 0.0);
        }
        let transport = context.transport().clone();
        let midi_on = {
            let shared = self.shared.clone();
            let mut sh = shared.lock().unwrap();
            self.follow_host(&mut sh, &transport);
            self.hits.clear();
            let hits = &mut self.hits;
            self.player.process(&mut sh, self.sr, &mut self.scratch[..frames * 2], 2, &mut |f, o| hits.push((f as u32, o)));
            if self.was_playing && !sh.playing {
                self.hits.push((frames.saturating_sub(1) as u32, Out::AllOff));
            }
            self.was_playing = sh.playing;
            sh.midi_on
        };
        self.schedule_midi(frames as u32, midi_on && !FX);
        for &(timing, on, note, vel) in &self.out {
            if on {
                context.send_event(NoteEvent::NoteOn { timing, voice_id: None, channel: CH10, note, velocity: vel as f32 / 127.0 });
            } else {
                context.send_event(NoteEvent::NoteOff { timing, voice_id: None, channel: CH10, note, velocity: 0.0 });
            }
        }
        let out = buffer.as_slice();
        let ch_mono = out.len() == 1;
        for (c, ch) in out.iter_mut().enumerate() {
            let side = c.min(1);
            for (i, s) in ch.iter_mut().enumerate() {
                let d = if ch_mono { 0.5 * (self.scratch[i * 2] + self.scratch[i * 2 + 1]) } else { self.scratch[i * 2 + side] };
                // the effect version keeps the track's own audio and adds the drums on top
                *s = if FX { *s + d } else { d };
            }
        }
        ProcessStatus::KeepAlive
    }
}

impl<const FX: bool> ClapPlugin for SessionDrummer<FX> {
    const CLAP_ID: &'static str = if FX { "com.hirephaze.session-drummer-fx" } else { "com.hirephaze.session-drummer" };
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A virtual session drummer that follows your song");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = if FX {
        &[ClapFeature::AudioEffect, ClapFeature::Drum, ClapFeature::Stereo, ClapFeature::Mono]
    } else {
        &[ClapFeature::Instrument, ClapFeature::Drum, ClapFeature::NoteEffect, ClapFeature::Stereo]
    };
}

impl<const FX: bool> Vst3Plugin for SessionDrummer<FX> {
    const VST3_CLASS_ID: [u8; 16] = if FX { *b"SessionDrumFX001" } else { *b"SessionDrummer01" };
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        if FX { &[Vst3SubCategory::Fx, Vst3SubCategory::Stereo] } else { &[Vst3SubCategory::Instrument, Vst3SubCategory::Drum] };
}

nih_export_clap!(SessionDrummer<false>, SessionDrummer<true>);
nih_export_vst3!(SessionDrummer<false>, SessionDrummer<true>);
