//! Plug-in stand-in for the standalone engine: no sound card, no MIDI ports.
//! The host drives the clock and receives the MIDI directly.

pub use crate::player::Shared;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

pub const PLUGIN: bool = true;

#[derive(Clone, PartialEq, Debug)]
#[allow(dead_code)]
pub enum PortChoice {
    Off,
    Virtual,
    Port(String),
}

#[allow(dead_code)]
pub enum MidiMsg {
    Note(u8, u8),
    AllOff,
    SetPort(PortChoice),
}

pub struct Engine {
    pub shared: Arc<Mutex<Shared>>,
    pub midi: Sender<MidiMsg>,
    pub midi_status: Arc<Mutex<String>>,
}

impl Engine {
    pub fn with_shared(shared: Arc<Mutex<Shared>>) -> Engine {
        // Nothing listens: the plug-in sends notes to the host from its process callback.
        let (midi, _) = channel();
        shared.lock().unwrap().audio_ok = true;
        Engine { shared, midi, midi_status: Arc::new(Mutex::new(String::new())) }
    }
}

pub fn list_ports() -> Vec<String> {
    Vec::new()
}
