//! Standalone app: sound card output and the live MIDI port.

/// The UI shows host-sync controls only inside the plug-in.
pub const PLUGIN: bool = false;

pub use crate::player::Shared;
use crate::player::{Out, Player};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Debug)]
pub enum PortChoice {
    Off,
    Virtual,
    Port(String),
}

pub enum MidiMsg {
    Note(u8, u8),
    AllOff,
    SetPort(PortChoice),
}

pub struct Engine {
    pub shared: Arc<Mutex<Shared>>,
    pub midi: Sender<MidiMsg>,
    pub midi_status: Arc<Mutex<String>>,
    _stream: Option<cpal::Stream>,
}

impl Engine {
    pub fn new(with_audio: bool) -> Engine {
        let shared = Arc::new(Mutex::new(Shared::new()));
        let (tx, rx) = channel();
        let midi_status = Arc::new(Mutex::new("MIDI out: off".to_string()));
        {
            let st = midi_status.clone();
            std::thread::spawn(move || midi_thread(rx, st));
        }
        let mut stream = None;
        if with_audio {
            stream = start_audio(shared.clone(), tx.clone());
        }
        if stream.is_none() {
            // No sound card: keep the clock running so live MIDI still works.
            let sh = shared.clone();
            let tx2 = tx.clone();
            std::thread::spawn(move || {
                let mut p = Player::new();
                let mut buf = vec![0f32; 240 * 2];
                loop {
                    std::thread::sleep(Duration::from_millis(5));
                    let mut g = sh.lock().unwrap();
                    g.sound_on = false;
                    p.process(&mut g, 48000.0, &mut buf, 2, &mut |_, o| send(&tx2, o));
                }
            });
        } else {
            shared.lock().unwrap().audio_ok = true;
            let sh = shared.clone();
            std::thread::spawn(move || pads_thread(sh));
        }
        Engine { shared, midi: tx, midi_status, _stream: stream }
    }
}

fn start_audio(shared: Arc<Mutex<Shared>>, midi: Sender<MidiMsg>) -> Option<cpal::Stream> {
    let host = cpal::default_host();
    let device = host.default_output_device()?;
    let def = device.default_output_config().ok()?;
    let mut config: cpal::StreamConfig = def.into();
    config.buffer_size = cpal::BufferSize::Fixed(512);
    let sr = config.sample_rate as f32;
    let channels = config.channels as usize;
    let mut player = Player::new();
    let build = |config: cpal::StreamConfig, mut player: Player, shared: Arc<Mutex<Shared>>, midi: Sender<MidiMsg>| {
        device.build_output_stream(
            config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                if let Ok(mut g) = shared.lock() {
                    player.process(&mut g, sr, data, channels, &mut |_, o| send(&midi, o));
                } else {
                    data.fill(0.0);
                }
            },
            |e| eprintln!("audio: {e}"),
            None,
        )
    };
    let stream = match build(config, player, shared.clone(), midi.clone()) {
        Ok(s) => s,
        Err(_) => {
            config.buffer_size = cpal::BufferSize::Default;
            player = Player::new();
            build(config, player, shared, midi).ok()?
        }
    };
    stream.play().ok()?;
    Some(stream)
}

fn send(tx: &Sender<MidiMsg>, o: Out) {
    let _ = tx.send(match o {
        Out::Note(n, v) => MidiMsg::Note(n, v),
        Out::AllOff => MidiMsg::AllOff,
    });
}

/// Does this MIDI input look like an electronic drum kit?
fn is_drum_kit(name: &str) -> bool {
    let n = name.to_lowercase();
    ["alesis", "nitro", "drum", "roland td", "td-", "dtx", "millenium", "simmons", "mps-", "strata"].iter().any(|k| n.contains(k))
}

/// Keeps the chosen electronic kit connected, also when it's plugged in late
/// or unplugged and back.
fn pads_thread(shared: Arc<Mutex<Shared>>) {
    use crate::player::PadChoice;
    let mut conn: Option<(String, midir::MidiInputConnection<()>)> = None;
    loop {
        if let Ok(mut input) = midir::MidiInput::new("Session Drummer pads") {
            input.ignore(midir::Ignore::All);
            let ports: Vec<_> = input
                .ports()
                .into_iter()
                .filter_map(|p| input.port_name(&p).ok().map(|n| (n, p)))
                .filter(|(n, _)| !n.contains("Session Drummer") && !n.contains("Midi Through"))
                .collect();
            let choice = {
                let mut sh = shared.lock().unwrap();
                sh.pads.inputs = ports.iter().map(|p| p.0.clone()).collect();
                sh.pads.choice.clone()
            };
            let want = match &choice {
                PadChoice::Off => None,
                PadChoice::Auto => ports.iter().find(|p| is_drum_kit(&p.0)),
                PadChoice::Port(n) => ports.iter().find(|p| &p.0 == n),
            };
            if conn.as_ref().map(|c| &c.0) != want.map(|w| &w.0) {
                conn = None; // closes the old one first
                if let Some((name, port)) = want {
                    let sh = shared.clone();
                    let play = move |_: u64, msg: &[u8], _: &mut ()| {
                        if let Ok(mut sh) = sh.lock() {
                            sh.pads.midi(msg);
                        }
                    };
                    match input.connect(port, "Session Drummer pads in", play, ()) {
                        Ok(c) => conn = Some((name.clone(), c)),
                        Err(e) => eprintln!("pads: {name}: {e}"),
                    }
                }
                shared.lock().unwrap().pads.connected = conn.as_ref().map(|c| c.0.clone());
            }
        }
        std::thread::sleep(Duration::from_millis(1000));
    }
}

pub fn list_ports() -> Vec<String> {
    match midir::MidiOutput::new("Session Drummer list") {
        Ok(out) => out
            .ports()
            .iter()
            .filter_map(|p| out.port_name(p).ok())
            .filter(|n| !n.contains("Session Drummer"))
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn open(choice: &PortChoice) -> Result<Option<midir::MidiOutputConnection>, String> {
    match choice {
        PortChoice::Off => Ok(None),
        PortChoice::Virtual => {
            #[cfg(unix)]
            {
                use midir::os::unix::VirtualOutput;
                let out = midir::MidiOutput::new("Session Drummer").map_err(|e| e.to_string())?;
                out.create_virtual("Session Drummer Out").map(Some).map_err(|e| e.to_string())
            }
            #[cfg(not(unix))]
            {
                Err("Virtual ports need loopMIDI on Windows; pick its port instead".into())
            }
        }
        PortChoice::Port(name) => {
            let out = midir::MidiOutput::new("Session Drummer").map_err(|e| e.to_string())?;
            let port = out
                .ports()
                .into_iter()
                .find(|p| out.port_name(p).map(|n| &n == name).unwrap_or(false))
                .ok_or("port not found")?;
            out.connect(&port, "Session Drummer Out").map(Some).map_err(|e| e.to_string())
        }
    }
}

fn midi_thread(rx: Receiver<MidiMsg>, status: Arc<Mutex<String>>) {
    let mut conn: Option<midir::MidiOutputConnection> = None;
    let mut offs: Vec<(Instant, u8)> = Vec::new();
    loop {
        let wait = offs
            .iter()
            .map(|(t, _)| t.saturating_duration_since(Instant::now()))
            .min()
            .unwrap_or(Duration::from_millis(200));
        match rx.recv_timeout(wait) {
            Ok(MidiMsg::Note(n, v)) => {
                if let Some(c) = conn.as_mut() {
                    let _ = c.send(&[0x99, n, v]);
                    offs.push((Instant::now() + Duration::from_millis(90), n));
                }
            }
            Ok(MidiMsg::AllOff) => {
                if let Some(c) = conn.as_mut() {
                    for (_, n) in offs.drain(..) {
                        let _ = c.send(&[0x89, n, 0]);
                    }
                    let _ = c.send(&[0xB9, 123, 0]);
                }
            }
            Ok(MidiMsg::SetPort(choice)) => {
                conn = None;
                offs.clear();
                let msg = match open(&choice) {
                    Ok(Some(c)) => {
                        conn = Some(c);
                        match &choice {
                            PortChoice::Virtual => "MIDI out: \"Session Drummer Out\" is ready — pick it as a MIDI input in your DAW".to_string(),
                            PortChoice::Port(n) => format!("MIDI out: sending to {n}"),
                            PortChoice::Off => String::new(),
                        }
                    }
                    Ok(None) => "MIDI out: off".to_string(),
                    Err(e) => format!("MIDI out failed: {e}"),
                };
                *status.lock().unwrap() = msg;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let now = Instant::now();
        if let Some(c) = conn.as_mut() {
            offs.retain(|(t, n)| {
                if *t <= now {
                    let _ = c.send(&[0x89, *n, 0]);
                    false
                } else {
                    true
                }
            });
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A real MIDI connection, from a made-up kit to the drums. Needs the
    /// system's MIDI service, so it's run by hand (`--ignored`).
    #[test]
    #[ignore]
    fn a_connected_kit_reaches_the_drums() {
        use midir::os::unix::VirtualOutput;
        let mut kit = midir::MidiOutput::new("Fake Kit").unwrap().create_virtual("Fake Kit").unwrap();
        let shared = Arc::new(Mutex::new(Shared::new()));
        let sh = shared.clone();
        std::thread::sleep(Duration::from_millis(200));
        let name = {
            let i = midir::MidiInput::new("Session Drummer test").unwrap();
            i.ports().iter().filter_map(|p| i.port_name(p).ok()).find(|n| n.contains("Fake Kit")).unwrap()
        };
        shared.lock().unwrap().pads.choice = crate::player::PadChoice::Port(name.clone());
        std::thread::spawn(move || pads_thread(sh));
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(shared.lock().unwrap().pads.connected, Some(name));
        kit.send(&[0x99, 36, 101]).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(shared.lock().unwrap().pads.hits, [(crate::groove::Piece::Kick, 101)]);
    }
}
