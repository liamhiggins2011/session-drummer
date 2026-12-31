//! A synthesized drum kit, voiced by recording era, with a room, tape and
//! gated-reverb stage so grooves can be heard without a DAW.

use crate::groove::{Piece, NPIECE};
use crate::samples::{Layer, SVoice, SampleKit, HAT_BUILTIN, HAT_CUSTOM, HAT_SYNTH};
use std::sync::Arc;
use std::f32::consts::TAU;

pub const KITS: [&str; 3] = ["Recorded Kit", "Synth Kit", "Electronic Kit"];

/// How drums were tuned, damped, recorded and mixed in each decade.
#[derive(Clone, Copy)]
pub struct Era {
    pub name: &'static str,
    pub blurb: &'static str,
    kick_f0: f32,
    kick_f1: f32,
    kick_decay: f32,
    kick_click: f32,
    snare_tune: f32,
    snare_decay: f32,
    snare_wires: f32,
    snare_body: f32,
    tom_tune: f32,
    tom_decay: f32,
    hat_bright: f32,
    cym_decay: f32,
    room: f32,
    room_size: f32,
    gated: bool,
    drive: f32,
    lp_hz: f32,
    width: f32,
    variation: f32,
}

pub const ERAS: [Era; 7] = [
    Era {
        name: "60s",
        blurb: "Small room, few mics, tape. Warm, dark and a little narrow.",
        kick_f0: 95.0, kick_f1: 58.0, kick_decay: 7.0, kick_click: 0.15,
        snare_tune: 205.0, snare_decay: 9.0, snare_wires: 0.95, snare_body: 0.45,
        tom_tune: 1.08, tom_decay: 6.5, hat_bright: 0.7, cym_decay: 1.0,
        room: 0.34, room_size: 0.62, gated: false, drive: 0.55, lp_hz: 6500.0, width: 0.35, variation: 0.035,
    },
    Era {
        name: "70s",
        blurb: "Dead, dry and fat. Muffled kick, deep toms, close mics.",
        kick_f0: 105.0, kick_f1: 50.0, kick_decay: 15.0, kick_click: 0.3,
        snare_tune: 170.0, snare_decay: 15.0, snare_wires: 0.75, snare_body: 0.75,
        tom_tune: 0.82, tom_decay: 7.0, hat_bright: 0.85, cym_decay: 1.3,
        room: 0.08, room_size: 0.35, gated: false, drive: 0.35, lp_hz: 9500.0, width: 0.8, variation: 0.03,
    },
    Era {
        name: "80s",
        blurb: "Huge gated-reverb snare and toms, bright and punchy.",
        kick_f0: 145.0, kick_f1: 55.0, kick_decay: 7.5, kick_click: 0.6,
        snare_tune: 200.0, snare_decay: 11.0, snare_wires: 1.0, snare_body: 0.55,
        tom_tune: 1.0, tom_decay: 6.0, hat_bright: 1.1, cym_decay: 1.5,
        room: 0.6, room_size: 0.8, gated: true, drive: 0.1, lp_hz: 16000.0, width: 1.0, variation: 0.01,
    },
    Era {
        name: "90s",
        blurb: "Natural rock room, punchy kick, crack of a real snare.",
        kick_f0: 130.0, kick_f1: 52.0, kick_decay: 9.0, kick_click: 0.5,
        snare_tune: 190.0, snare_decay: 13.0, snare_wires: 1.0, snare_body: 0.55,
        tom_tune: 0.95, tom_decay: 8.0, hat_bright: 1.0, cym_decay: 1.6,
        room: 0.3, room_size: 0.58, gated: false, drive: 0.2, lp_hz: 14000.0, width: 0.9, variation: 0.025,
    },
    Era {
        name: "00s",
        blurb: "Tight, bright and compressed. Clicky kick, loud snare.",
        kick_f0: 165.0, kick_f1: 50.0, kick_decay: 10.0, kick_click: 0.9,
        snare_tune: 215.0, snare_decay: 16.0, snare_wires: 1.05, snare_body: 0.5,
        tom_tune: 1.0, tom_decay: 9.0, hat_bright: 1.2, cym_decay: 1.8,
        room: 0.12, room_size: 0.4, gated: false, drive: 0.45, lp_hz: 18000.0, width: 1.0, variation: 0.015,
    },
    Era {
        name: "10s",
        blurb: "Polished, sample-tight, deep low end and a wide image.",
        kick_f0: 150.0, kick_f1: 45.0, kick_decay: 6.0, kick_click: 0.7,
        snare_tune: 195.0, snare_decay: 11.0, snare_wires: 0.95, snare_body: 0.6,
        tom_tune: 0.92, tom_decay: 7.0, hat_bright: 1.15, cym_decay: 1.5,
        room: 0.22, room_size: 0.62, gated: false, drive: 0.25, lp_hz: 17000.0, width: 1.0, variation: 0.01,
    },
    Era {
        name: "20s",
        blurb: "Warm, roomy and human. Felt-damped kick, loose snare.",
        kick_f0: 120.0, kick_f1: 50.0, kick_decay: 8.0, kick_click: 0.35,
        snare_tune: 185.0, snare_decay: 11.0, snare_wires: 0.9, snare_body: 0.6,
        tom_tune: 0.9, tom_decay: 7.0, hat_bright: 0.9, cym_decay: 1.2,
        room: 0.3, room_size: 0.66, gated: false, drive: 0.3, lp_hz: 12000.0, width: 0.85, variation: 0.045,
    },
];

pub struct Voice {
    piece: Piece,
    t: f32,
    vel: f32,
    ph: [f32; 6],
    lp1: f32,
    lp2: f32,
    lp3: f32,
    choke: f32,
    pan: f32,
    kit: usize,
    e: Era,
    jit: f32, // this hit's small tuning difference
    send: f32,
}

const METAL: [f32; 6] = [263.0, 400.0, 421.0, 474.0, 587.0, 845.0];

impl Voice {
    pub fn new(piece: Piece, vel: u8, kit: usize, e: Era, rnd: f32) -> Voice {
        let pan = match piece {
            Piece::HatClosed | Piece::HatOpen | Piece::HatHalf | Piece::HatPedal => -0.3,
            Piece::Ride | Piece::RideBell => 0.35,
            Piece::Crash => -0.2,
            Piece::Splash => -0.05,
            Piece::China => 0.5,
            Piece::TomHigh => -0.15,
            Piece::TomMid => 0.1,
            Piece::TomFloor => 0.3,
            Piece::Tambourine => 0.4,
            Piece::Shaker => -0.4,
            Piece::Cowbell => 0.25,
            Piece::CongaHi => -0.25,
            Piece::CongaLo => 0.25,
            _ => 0.0,
        } * e.width;
        let send = match piece {
            Piece::Kick => 0.25,
            Piece::Snare | Piece::SideStick | Piece::Clap => 1.0,
            Piece::TomHigh | Piece::TomMid | Piece::TomFloor => 0.9,
            Piece::HatClosed | Piece::HatPedal | Piece::HatOpen | Piece::HatHalf => 0.3,
            Piece::Ride | Piece::RideBell | Piece::Crash | Piece::China | Piece::Splash => 0.45,
            _ => 0.6,
        };
        Voice {
            piece,
            t: 0.0,
            vel: (vel as f32 / 127.0).powf(1.3),
            ph: [0.0; 6],
            lp1: 0.0,
            lp2: 0.0,
            lp3: 0.0,
            choke: 0.0,
            pan,
            kit,
            e,
            jit: 1.0 + rnd * e.variation,
            send,
        }
    }
    pub fn is_open_hat(&self) -> bool {
        matches!(self.piece, Piece::HatOpen | Piece::HatHalf)
    }
    pub fn choke(&mut self) {
        self.choke = 1.0;
    }
    pub fn done(&self) -> bool {
        self.t > 4.0
    }
    pub fn gates(&self) -> bool {
        matches!(self.piece, Piece::Snare | Piece::Clap | Piece::TomHigh | Piece::TomMid | Piece::TomFloor)
    }

    fn metal(&mut self, sr: f32, scale: f32) -> f32 {
        let mut s = 0.0;
        for i in 0..6 {
            self.ph[i] = (self.ph[i] + METAL[i] * scale * self.jit / sr).fract();
            s += if self.ph[i] < 0.5 { 1.0 } else { -1.0 };
        }
        s / 6.0
    }

    /// Next sample: (left, right, reverb send).
    pub fn next(&mut self, sr: f32, noise: f32) -> (f32, f32, f32) {
        let t = self.t;
        self.t += 1.0 / sr;
        let k = self.kit;
        let e = self.e;
        let j = self.jit;
        // harder hits sound brighter, like real drums
        let bright = 0.55 + 0.45 * self.vel;
        let a = |hz: f32| 1.0 - (-TAU * hz.min(sr * 0.45) / sr).exp();
        let out = match self.piece {
            Piece::Kick => {
                let (f0, f1, pd, d, click) = match k {
                    2 => (110.0, 46.0, 18.0, 2.6, 0.3),
                    1 => (e.kick_f0 * 0.9, e.kick_f1 * 1.05, 22.0, e.kick_decay * 1.15, e.kick_click * 0.7),
                    _ => (e.kick_f0, e.kick_f1, 28.0, e.kick_decay, e.kick_click),
                };
                let f = (f1 + (f0 - f1) * (-t * pd).exp()) * j;
                self.ph[0] = (self.ph[0] + f / sr).fract();
                let body = (self.ph[0] * TAU).sin() * (-t * d).exp();
                // beater: short filtered noise
                self.lp1 += a(3500.0 * bright) * (noise - self.lp1);
                let beater = self.lp1 * click * (-t * 300.0).exp() * 2.5;
                // shell/head resonance
                self.ph[1] = (self.ph[1] + f1 * 2.3 * j / sr).fract();
                let shell = (self.ph[1] * TAU).sin() * 0.08 * (-t * d * 1.6).exp();
                (body * 1.05 + beater + shell).tanh() * 1.1
            }
            Piece::Snare if k == 2 => {
                self.ph[0] = (self.ph[0] + 200.0 / sr).fract();
                let tone = (self.ph[0] * TAU).sin() * (-t * 30.0).exp() * 0.5;
                self.lp1 += a(1500.0) * (noise - self.lp1);
                tone + (noise - self.lp1) * (-t * 16.0).exp() * 0.9
            }
            Piece::Snare => {
                let ft = e.snare_tune * j * if k == 1 { 0.93 } else { 1.0 };
                let f = ft * (1.0 + 0.3 * (-t * 60.0).exp());
                self.ph[0] = (self.ph[0] + f / sr).fract();
                self.ph[1] = (self.ph[1] + f * 1.59 / sr).fract();
                let tone = ((self.ph[0] * TAU).sin() + 0.4 * (self.ph[1] * TAU).sin()) * (-t * 20.0).exp() * e.snare_body;
                self.lp1 += a(9000.0 * bright) * (noise - self.lp1);
                self.lp2 += a(650.0) * (self.lp1 - self.lp2);
                let wires = (self.lp1 - self.lp2) * (-t * e.snare_decay).exp() * e.snare_wires;
                let stick = noise * 0.4 * (-t * 500.0).exp();
                tone + wires * 1.1 + stick
            }
            Piece::SideStick => {
                self.ph[0] = (self.ph[0] + 1650.0 * j / sr).fract();
                self.lp1 += a(3000.0) * (noise - self.lp1);
                let c = (self.ph[0] * TAU).sin() * 0.6 + (noise - self.lp1) * 0.6;
                c * (-t * 70.0).exp()
            }
            Piece::HatClosed | Piece::HatPedal | Piece::HatOpen | Piece::HatHalf => {
                let scale = if k == 2 { 1.25 } else { 1.0 };
                let m = self.metal(sr, scale * 4.0) * 0.6 + noise * 0.5;
                self.lp1 += a(6500.0 / e.hat_bright) * (m - self.lp1);
                let h1 = m - self.lp1;
                self.lp2 += a(7000.0) * (h1 - self.lp2);
                let h = h1 - self.lp2 * (1.0 - 0.5 * bright);
                let d = match self.piece {
                    Piece::HatClosed => 42.0,
                    Piece::HatPedal => 55.0,
                    Piece::HatHalf => 13.0,
                    _ => if k == 1 { 4.5 } else { 5.5 },
                };
                let mut env = (-t * d).exp();
                if self.choke > 0.0 {
                    self.choke += 1.0;
                    env *= (-(self.choke / sr) * 120.0).exp();
                    if self.choke > sr * 0.05 {
                        self.t = 10.0;
                    }
                }
                h * env * if self.piece == Piece::HatPedal { 0.6 } else { 0.85 }
            }
            Piece::Ride | Piece::RideBell => {
                let bell = self.piece == Piece::RideBell;
                let m = self.metal(sr, if bell { 1.6 } else { 2.3 });
                self.lp1 += a(4000.0 / e.hat_bright) * (m - self.lp1);
                let h = m - self.lp1;
                let n = noise * 0.15 * (-t * 20.0).exp();
                let bellt = if bell {
                    self.ph[5] = (self.ph[5] + 720.0 / sr).fract();
                    (self.ph[5] * TAU).sin() * 0.4 * (-t * 3.0).exp()
                } else {
                    0.0
                };
                (h * 0.5 + n) * (-t * 2.2 / e.cym_decay).exp() * (0.6 + 0.4 * (-t * 30.0).exp()) + bellt
            }
            Piece::Crash => {
                let m = self.metal(sr, 3.1) * 0.5 + noise * 0.7;
                self.lp1 += a(3500.0 / e.hat_bright) * (m - self.lp1);
                let h = m - self.lp1;
                h * (-t * 1.5 / e.cym_decay).exp() * (0.55 + 0.45 * (-t * 12.0).exp()) * 0.95
            }
            Piece::Splash => {
                // small and bright: a quick "tsh" that's gone in a second
                let m = self.metal(sr, 4.4) * 0.5 + noise * 0.6;
                self.lp1 += a(5200.0 / e.hat_bright) * (m - self.lp1);
                let h = m - self.lp1;
                h * (-t * 5.0 / e.cym_decay).exp() * (0.5 + 0.5 * (-t * 25.0).exp()) * 0.85
            }
            Piece::China => {
                // upturned edge: lower, darker partials, saturated into a trashy roar
                let m = self.metal(sr, 2.3) * 0.7 + noise * 0.55;
                self.lp1 += a(1800.0 / e.hat_bright) * (m - self.lp1);
                let h = m - self.lp1;
                let trash = (h * 3.5).tanh() * 0.45 + h * 0.35;
                trash * (-t * 2.6 / e.cym_decay).exp() * (0.5 + 0.5 * (-t * 9.0).exp())
            }
            Piece::TomHigh | Piece::TomMid | Piece::TomFloor => {
                let base = match self.piece {
                    Piece::TomHigh => 210.0,
                    Piece::TomMid => 155.0,
                    _ => 105.0,
                } * if k == 2 { 0.8 } else { e.tom_tune } * j;
                let f = base * (1.0 + 0.45 * (-t * 25.0).exp());
                self.ph[0] = (self.ph[0] + f / sr).fract();
                self.ph[1] = (self.ph[1] + f * 1.5 / sr).fract();
                let d = if k == 2 { 5.0 } else { e.tom_decay };
                let body = ((self.ph[0] * TAU).sin() + 0.2 * (self.ph[1] * TAU).sin()) * (-t * d).exp();
                self.lp1 += a(2000.0 * bright) * (noise - self.lp1);
                body * 0.9 + self.lp1 * 0.4 * (-t * 40.0).exp()
            }
            Piece::Clap => {
                self.lp1 += a(2500.0) * (noise - self.lp1);
                self.lp2 += a(800.0) * (self.lp1 - self.lp2);
                let n = self.lp1 - self.lp2;
                let burst = |o: f32| if t >= o { (-(t - o) * 140.0).exp() } else { 0.0 };
                let env = burst(0.0) * 0.8 + burst(0.011) * 0.8 + burst(0.022) * 0.9 + if t > 0.03 { (-(t - 0.03) * 14.0).exp() * 0.7 } else { 0.0 };
                n * env * 2.2
            }
            Piece::Tambourine => {
                let m = self.metal(sr, 9.0) * 0.5 + noise * 0.5;
                self.lp1 += a(6000.0) * (m - self.lp1);
                let h = m - self.lp1;
                h * (-t * 16.0).exp() * (0.7 + 0.3 * (t * 90.0 * TAU).sin().abs()) * 0.9
            }
            Piece::Shaker => {
                self.lp1 += a(5000.0) * (noise - self.lp1);
                let env = if t < 0.012 { t / 0.012 } else { (-(t - 0.012) * 28.0).exp() };
                (noise - self.lp1) * env * 0.55
            }
            Piece::Cowbell => {
                self.ph[0] = (self.ph[0] + 545.0 / sr).fract();
                self.ph[1] = (self.ph[1] + 815.0 / sr).fract();
                let s = (if self.ph[0] < 0.5 { 1.0 } else { -1.0 }) + (if self.ph[1] < 0.5 { 1.0 } else { -1.0 });
                self.lp1 += a(2500.0) * (s - self.lp1);
                self.lp2 += a(400.0) * (self.lp1 - self.lp2);
                (self.lp1 - self.lp2) * 0.45 * ((-t * 9.0).exp() * 0.7 + (-t * 40.0).exp() * 0.3)
            }
            Piece::CongaHi | Piece::CongaLo => {
                let base = if self.piece == Piece::CongaHi { 330.0 } else { 220.0 } * j;
                let f = base * (1.0 + 0.12 * (-t * 40.0).exp());
                self.ph[0] = (self.ph[0] + f / sr).fract();
                self.lp3 += a(3000.0) * (noise - self.lp3);
                (self.ph[0] * TAU).sin() * (-t * 13.0).exp() * 0.8 + self.lp3 * 0.3 * (-t * 80.0).exp()
            }
        };
        let s = out * self.vel;
        let l = s * (1.0 - self.pan).min(1.0);
        let r = s * (1.0 + self.pan).min(1.0);
        (l, r, s * self.send)
    }
}

/// Simple stereo room (comb + allpass network).
struct Room {
    combs: Vec<(Vec<f32>, usize, f32)>, // buffer, index, filter state
    aps: Vec<(Vec<f32>, usize)>,
    sr: f32,
}

impl Room {
    fn new(sr: f32) -> Room {
        let s = sr / 44100.0;
        let lens = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        let combs = lens.iter().map(|l| (vec![0.0; (*l as f32 * s) as usize + 23], 0, 0.0)).collect();
        let aps = [556, 441, 341, 225].iter().map(|l| (vec![0.0; (*l as f32 * s) as usize + 1], 0)).collect();
        Room { combs, aps, sr }
    }
    fn process(&mut self, x: f32, size: f32) -> (f32, f32) {
        let fb = 0.7 + 0.27 * size;
        let damp = 0.3;
        let mut l = 0.0;
        let mut r = 0.0;
        for (i, (buf, idx, st)) in self.combs.iter_mut().enumerate() {
            // shorter delays for small rooms
            let len = ((buf.len() as f32) * (0.45 + 0.55 * size)) as usize;
            let len = len.max(8).min(buf.len());
            if *idx >= len {
                *idx = 0;
            }
            let y = buf[*idx];
            *st = y * (1.0 - damp) + *st * damp;
            buf[*idx] = x + *st * fb;
            *idx += 1;
            if i % 2 == 0 { l += y } else { r += y }
        }
        let mut out = [l * 0.12, r * 0.12];
        for (i, (buf, idx)) in self.aps.iter_mut().enumerate() {
            let ch = i % 2;
            let b = buf[*idx];
            let y = -out[ch] + b;
            buf[*idx] = out[ch] + b * 0.5;
            *idx = (*idx + 1) % buf.len();
            out[ch] = y;
        }
        let _ = self.sr;
        (out[0], out[1])
    }
}

/// One mixer channel: level, pan and mute for a group of kit pieces.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Channel {
    pub vol: f32, // 0 .. 1.5, 1 = as recorded
    pub pan: f32, // -1 left .. +1 right
    pub mute: bool,
    #[serde(default)]
    pub solo: bool,
}

impl Default for Channel {
    fn default() -> Channel {
        Channel { vol: 1.0, pan: 0.0, mute: false, solo: false }
    }
}

/// How a drummer has the Studio Kit set up and recorded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    /// Room mics against the close ones: 0.5 dry, 2 a studio, 5 a trashy live room.
    pub room: f32,
    /// Tuning of the kick, snare and toms (1 = as recorded).
    pub tune: [f32; 3],
    /// Tape and cloth on the snare and toms: how fast they stop ringing (0 = wide open).
    pub damp: f32,
}

impl Default for Sound {
    fn default() -> Sound {
        Sound { room: 2.0, tune: [1.0; 3], damp: 0.0 }
    }
}

/// Every drummer's own set-up of the Studio Kit.
pub fn sound_of(drummer: &str) -> Sound {
    let (room, kick, snare, toms, damp) = match drummer {
        "Mason" => (2.8, 1.0, 1.0, 1.0, 0.0),     // arena rock
        "Theo" => (3.0, 1.05, 1.07, 1.06, 3.0),   // garage punk
        "Iris" => (1.6, 1.03, 1.05, 1.04, 5.0),   // indie pop
        "Ruth" => (1.4, 0.97, 0.95, 0.96, 6.0),   // acoustic ballad
        "Dex" => (0.6, 0.96, 0.98, 0.95, 11.0),   // neo soul
        "Nova" => (0.5, 1.04, 1.08, 1.0, 12.0),   // house
        "Kito" => (0.9, 0.95, 0.97, 0.94, 10.0),  // boom bap
        "Lena" => (1.8, 1.05, 1.1, 1.1, 0.0),     // latin
        "Rhett" => (3.4, 0.95, 0.93, 0.93, 0.0),  // heavy grunge
        "Wren" => (4.2, 0.9, 0.88, 0.88, 0.0),    // sludge
        "Ivo" => (1.0, 1.03, 1.05, 1.0, 9.0),     // post-punk
        "Sable" => (4.5, 0.96, 0.95, 0.95, 0.0),  // goth
        "Dee" => (2.2, 1.08, 1.1, 1.06, 5.0),     // hardcore
        "Juno" => (5.0, 0.97, 0.97, 0.97, 0.0),   // shoegaze
        "Otis" => (0.7, 1.03, 1.09, 1.04, 9.0),   // funk
        "Della" => (2.0, 1.0, 1.03, 1.0, 7.0),    // 60s soul
        "Boone" => (1.3, 1.0, 1.02, 1.0, 6.0),    // country
        "Kofi" => (1.1, 0.94, 1.12, 1.08, 6.0),   // reggae
        "Ellis" => (2.2, 1.12, 1.08, 1.12, 0.0),  // jazz
        "Julius" => (3.8, 0.97, 0.96, 0.95, 0.0), // arena grunge
        "Ansel" => (3.2, 0.97, 0.98, 0.92, 3.0),  // tribal post-punk
        "Oliver" => (4.0, 0.98, 0.96, 0.97, 0.0), // arena showman
        "Hollis" => (3.6, 1.0, 0.94, 0.95, 8.0),  // lo-fi basement
        "Ezra" => (1.9, 1.05, 1.08, 1.08, 2.0),   // math rock
        "Rufus" => (2.6, 0.97, 1.0, 0.97, 3.0),   // 70s shuffle
        "Wade" => (3.4, 1.02, 1.04, 1.02, 4.0),   // surf and garage
        "Clay" => (3.0, 0.92, 0.9, 0.9, 2.0),     // desert stoner
        "Nell" => (2.4, 1.0, 1.02, 1.0, 5.0),     // britpop
        _ => return Sound::default(),
    };
    Sound { room, tune: [kick, snare, toms], damp }
}

pub struct Kit {
    /// The drummer's set-up of the Studio Kit; other kits ignore it.
    pub sound: Sound,
    pub mix: [Channel; 6],
    pub voices: Vec<Voice>,
    pub samples: Option<Arc<SampleKit>>,
    pub big: bool,
    /// Clearer low end and wider overheads for the built-in kit; off in songs
    /// from before 0.12.
    pub clear: bool,
    /// Where the closed hi-hat comes from, and its recordings for built-in / custom.
    pub hat_mode: u8,
    /// Recorded percussion for what the kit doesn't have; None = the synth.
    pub perc: Option<std::sync::Arc<crate::samples::PercSet>>,
    pub hat_layers: Option<Arc<Vec<Layer>>>,
    svoices: Vec<SVoice>,
    last: [usize; NPIECE],
    seed: u32,
    room: Option<Room>,
    gate: f32,
    tone_l: [f32; 2],
    tone_r: [f32; 2],
    bus: Bus,
    /// Snare wires rattling in sympathy with the kick and toms.
    buzz: f32,
    buzz_f: [f32; 2],
    /// Per-group level from the DAW (automatable trims) and the dry signal of
    /// each group for separate outputs.
    pub trim: [f32; 6],
    pub stems: [(f32, f32); 6],
}

/// RBJ biquad, stereo.
#[derive(Clone, Copy, Default)]
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [[f32; 2]; 2],
}

impl Biquad {
    const FLAT: Biquad = Biquad { b: [1.0, 0.0, 0.0], a: [0.0; 2], z: [[0.0; 2]; 2] };
    fn shelf(sr: f32, f: f32, db: f32, high: bool) -> Biquad {
        let a = 10f32.powf(db / 40.0);
        let w = TAU * f / sr;
        let (sn, cs) = w.sin_cos();
        let al = sn / 2.0 * 2f32.sqrt();
        let sa = 2.0 * a.sqrt() * al;
        let (b0, b1, b2, a0, a1, a2) = if high {
            (a * ((a + 1.0) + (a - 1.0) * cs + sa), -2.0 * a * ((a - 1.0) + (a + 1.0) * cs), a * ((a + 1.0) + (a - 1.0) * cs - sa), (a + 1.0) - (a - 1.0) * cs + sa, 2.0 * ((a - 1.0) - (a + 1.0) * cs), (a + 1.0) - (a - 1.0) * cs - sa)
        } else {
            (a * ((a + 1.0) - (a - 1.0) * cs + sa), 2.0 * a * ((a - 1.0) - (a + 1.0) * cs), a * ((a + 1.0) - (a - 1.0) * cs - sa), (a + 1.0) + (a - 1.0) * cs + sa, -2.0 * ((a - 1.0) + (a + 1.0) * cs), (a + 1.0) + (a - 1.0) * cs - sa)
        };
        Biquad { b: [b0 / a0, b1 / a0, b2 / a0], a: [a1 / a0, a2 / a0], z: [[0.0; 2]; 2] }
    }
    /// 12 dB per octave, Butterworth.
    fn highpass(sr: f32, f: f32) -> Biquad {
        let (sn, cs) = (TAU * f / sr).sin_cos();
        let al = sn / 2f32.sqrt();
        let a0 = 1.0 + al;
        let b = (1.0 + cs) / 2.0 / a0;
        Biquad { b: [b, -2.0 * b, b], a: [-2.0 * cs / a0, (1.0 - al) / a0], z: [[0.0; 2]; 2] }
    }
    fn peak(sr: f32, f: f32, db: f32, q: f32) -> Biquad {
        let a = 10f32.powf(db / 40.0);
        let w = TAU * f / sr;
        let (sn, cs) = w.sin_cos();
        let al = sn / (2.0 * q);
        let a0 = 1.0 + al / a;
        Biquad { b: [(1.0 + al * a) / a0, -2.0 * cs / a0, (1.0 - al * a) / a0], a: [-2.0 * cs / a0, (1.0 - al / a) / a0], z: [[0.0; 2]; 2] }
    }
    fn run(&mut self, ch: usize, x: f32) -> f32 {
        let z = &mut self.z[ch];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

#[path = "airwindows.rs"]
mod airwindows;

/// Which EQ the kick and snare get.
#[derive(Clone, Copy, Default, PartialEq)]
enum Mixed {
    #[default]
    Old,
    /// The 0.12 mix of the Classic Kit (`Kit::clear`).
    Clear,
    Studio,
}

/// The mix engineer's part: kick and snare EQ, then a glue compressor and
/// Airwindows Tape (saturation, head bump, soft clip) on the whole kit so it
/// sits at a record-like level.
#[derive(Default)]
struct Bus {
    sr: f32,
    tape: [airwindows::TapeChannel; 2],
    kick: [Biquad; 3],
    snare: [Biquad; 2],
    env: f32,
    gain: f32,
    mixed: Mixed,
    rumble: Biquad,
}

impl Bus {
    fn prepare(&mut self, sr: f32, mixed: Mixed) {
        if self.mixed != mixed {
            (self.mixed, self.sr) = (mixed, 0.0);
        }
        if self.sr != sr {
            self.sr = sr;
            // kick: weight in the sub, a little beater click
            self.kick = [Biquad::shelf(sr, 70.0, 5.0, false), Biquad::peak(sr, 3500.0, 2.5, 1.2), Biquad::FLAT];
            // snare: body and crack
            self.snare = [Biquad::peak(sr, 210.0, 3.0, 1.0), Biquad::shelf(sr, 5000.0, 3.5, true)];
            if mixed == Mixed::Studio {
                // The close mics hear the kick's box (180 Hz) more than its
                // weight. Set against the drums on real rock recordings.
                self.rumble = Biquad::highpass(sr, 32.0);
                self.kick = [Biquad::peak(sr, 58.0, 9.0, 0.9), Biquad::peak(sr, 190.0, -8.0, 0.8), Biquad::peak(sr, 3500.0, 7.0, 0.9)];
                self.snare = [Biquad::peak(sr, 205.0, -2.5, 1.0), Biquad::shelf(sr, 5000.0, 4.0, true)];
            }
            if mixed == Mixed::Clear {
                // The kick recordings peak at 42 Hz, below most speakers, and
                // the boost above made over half of the whole kit's energy sub
                // bass. Take the rumble out and put the weight where it's heard.
                self.rumble = Biquad::highpass(sr, 54.0);
                self.kick = [Biquad::peak(sr, 85.0, 5.5, 0.9), Biquad::peak(sr, 3500.0, 6.0, 1.0), Biquad::FLAT];
            }
            self.gain = 1.0;
            self.tape = [airwindows::TapeChannel::new(sr); 2];
        }
    }
    fn group(&mut self, g: usize, ch: usize, x: f32) -> f32 {
        match g {
            0 => {
                let x = if self.mixed != Mixed::Old { self.rumble.run(ch, x) } else { x };
                let y = self.kick[0].run(ch, x);
                let y = self.kick[1].run(ch, y);
                if self.mixed == Mixed::Studio { self.kick[2].run(ch, y) } else { y }
            }
            1 => {
                let y = self.snare[0].run(ch, x);
                self.snare[1].run(ch, y)
            }
            _ => x,
        }
    }
    /// Glue compression (4:1 above about -20 dBFS, quick attack, slow
    /// release), make-up gain, then tape saturation and soft clipping.
    fn master(&mut self, l: f32, r: f32) -> (f32, f32) {
        let x = l.abs().max(r.abs());
        let att = 1.0 - (-1.0 / (0.004 * self.sr)).exp();
        let rel = 1.0 - (-1.0 / (0.16 * self.sr)).exp();
        self.env += (x - self.env) * if x > self.env { att } else { rel };
        let thr = 0.1;
        let target = if self.env > thr { (thr * (self.env / thr).powf(1.0 / 4.0)) / self.env } else { 1.0 };
        self.gain += (target - self.gain) * 0.02;
        let make_up = 3.6;
        // the tape machine rounds off the peaks the compressor lets through
        let out = 0.95;
        (self.tape[0].process(l * self.gain * make_up) * out, self.tape[1].process(r * self.gain * make_up) * out)
    }
}

impl Kit {
    pub fn new() -> Kit {
        Kit { sound: Sound::default(), mix: [Channel::default(); 6], voices: Vec::with_capacity(64), samples: None, big: false, clear: false, hat_mode: 0, perc: None, hat_layers: None, svoices: Vec::with_capacity(64), last: [usize::MAX; NPIECE], seed: 0x1234_5678, room: None, gate: 0.0, tone_l: [0.0; 2], tone_r: [0.0; 2], bus: Bus::default(), buzz: 0.0, buzz_f: [0.0; 2], trim: [1.0; 6], stems: [(0.0, 0.0); 6] }
    }
    pub fn trigger(&mut self, piece: Piece, vel: u8, kit: usize, era: usize) {
        if matches!(piece, Piece::HatClosed | Piece::HatPedal) {
            // the hat closes: open ringing stops
            for v in self.voices.iter_mut().filter(|v| v.is_open_hat()) {
                v.choke();
            }
            for v in self.svoices.iter_mut().filter(|v| v.open_hat) {
                v.choke();
            }
        } else if matches!(piece, Piece::HatHalf | Piece::HatOpen) {
            // struck open again: the wash keeps going, the old ring fades into the new
            for v in self.svoices.iter_mut().filter(|v| v.open_hat) {
                v.choke_soft();
            }
        }
        if self.voices.len() >= 64 {
            self.voices.remove(0);
        }
        // the snare wires answer the kick and toms (how much depends on the kit)
        let wires = match piece {
            Piece::Kick => 0.55,
            Piece::TomHigh | Piece::TomMid => 1.0,
            Piece::TomFloor => 0.8,
            _ => 0.0,
        };
        if wires > 0.0 {
            let amount = match kit {
                0 => self.samples.as_ref().map_or(1.0, |s| s.buzz),
                1 => 1.0,
                _ => 0.0,
            };
            self.buzz = self.buzz.max(wires * amount * (vel as f32 / 127.0).powf(1.5));
        }
        let rnd = self.noise();
        let e = ERAS[era.min(ERAS.len() - 1)];
        if piece == Piece::HatClosed && (self.hat_mode == HAT_BUILTIN || self.hat_mode == HAT_CUSTOM)
            && let Some(layers) = self.hat_layers.clone()
                && let Some(sv) = crate::samples::layer_voice(&layers, piece, vel, rnd, &mut self.last, 1.0, e.width) {
                    if self.svoices.len() >= 64 {
                        self.svoices.remove(0);
                    }
                    self.svoices.push(sv);
                    return;
                }
        let synth_hat = piece == Piece::HatClosed && self.hat_mode == HAT_SYNTH;
        if kit == 0 && !synth_hat
            && let Some(sk) = self.samples.clone() {
                // gently retune the real drums toward the chosen era
                let pitch = match piece {
                    Piece::Kick => e.kick_f1 / 52.0,
                    Piece::Snare => e.snare_tune / 190.0,
                    Piece::TomHigh | Piece::TomMid | Piece::TomFloor => e.tom_tune,
                    _ => 1.0,
                }
                .clamp(0.88, 1.1);
                if let Some(mut sv) = crate::samples::voice(&sk, piece, vel, rnd, &mut self.last, pitch, e.width, self.big) {
                    if sk.studio {
                        let s = self.sound;
                        let (tune, damp) = match piece {
                            // a blanket in the kick, a felt on the heads
                            Piece::Kick => (s.tune[0], s.damp * 0.5),
                            Piece::Snare => (s.tune[1], s.damp),
                            Piece::TomHigh | Piece::TomMid | Piece::TomFloor => (s.tune[2], s.damp * 0.5),
                            _ => (1.0, 0.0),
                        };
                        sv.set_up(s.room, tune, damp);
                    }
                    if matches!(piece, Piece::Crash | Piece::China | Piece::Splash | Piece::Ride | Piece::RideBell) {
                        // re-striking a ringing cymbal: one wash, not a growing pile of copies
                        let crashy = matches!(piece, Piece::Crash | Piece::China | Piece::Splash);
                        let rate = if crashy { 3.0 } else { 5.0 };
                        for v in self.svoices.iter_mut().filter(|v| v.kind == sv.kind || (!crashy && v.kind / 2 == sv.kind / 2)) {
                            v.choke_with(rate);
                        }
                    }
                    if matches!(piece, Piece::Snare | Piece::TomHigh | Piece::TomMid | Piece::TomFloor) {
                        self.gate = 1.0;
                    }
                    if self.svoices.len() >= 64 {
                        self.svoices.remove(0);
                    }
                    self.svoices.push(sv);
                    return;
                }
            }
        if kit == 0 && piece == Piece::HatClosed && !synth_hat {
            // recorded kit without closed hats of its own: use the built-in recordings
            let layers = crate::samples::builtin_closed_hat();
            if let Some(sv) = crate::samples::layer_voice(&layers, piece, vel, rnd, &mut self.last, 1.0, e.width) {
                if self.svoices.len() >= 64 {
                    self.svoices.remove(0);
                }
                self.svoices.push(sv);
                return;
            }
        }
        if kit == 0
            && let Some(perc) = &self.perc
                && let Some(mut sv) = crate::samples::layer_voice(perc.get(piece), piece, vel, rnd, &mut self.last, 1.0, e.width) {
                    crate::samples::strike(&mut sv, piece, vel, rnd);
                    if self.svoices.len() >= 64 {
                        self.svoices.remove(0);
                    }
                    self.svoices.push(sv);
                    return;
                }
        let v = Voice::new(piece, vel, if kit == 0 { 0 } else if kit == 1 { 1 } else { 2 }, e, rnd);
        if v.gates() {
            self.gate = 1.0;
        }
        self.voices.push(v);
    }
    fn noise(&mut self) -> f32 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
    pub fn next(&mut self, sr: f32, era: usize) -> (f32, f32) {
        let e = ERAS[era.min(ERAS.len() - 1)];
        let n = self.noise();
        // the Studio Kit brings its own mix; "clear" repairs the Classic Kit's
        let studio = self.samples.as_ref().is_some_and(|s| s.studio);
        let clear = self.clear && !studio && self.samples.as_ref().is_some_and(|s| s.builtin);
        self.bus.prepare(sr, if studio { Mixed::Studio } else if clear { Mixed::Clear } else { Mixed::Old });
        let mut l = 0.0;
        let mut r = 0.0;
        let mut send = 0.0;
        // per-channel gains (left, right, room send) from the mixer
        let any_solo = self.mix.iter().any(|c| c.solo);
        let mut gains = [(1.0f32, 1.0f32, 1.0f32); 6];
        for ((g, c), t) in gains.iter_mut().zip(self.mix.iter()).zip(self.trim) {
            let on = !c.mute && (!any_solo || c.solo);
            let v = if on { c.vol * c.vol * t } else { 0.0 }; // slider feels even in loudness
            let p = c.pan.clamp(-1.0, 1.0);
            *g = (v * (1.0 - p).min(1.0), v * (1.0 + p).min(1.0), v);
        }
        // every voice into its group's channel
        let mut grp = [(0.0f32, 0.0f32); 6];
        for v in self.voices.iter_mut() {
            let (a, b, s) = v.next(sr, n);
            let gi = v.piece.group();
            let g = gains[gi];
            grp[gi].0 += a * g.0;
            grp[gi].1 += b * g.1;
            send += s * g.2;
        }
        self.voices.retain(|v| !v.done());
        for v in self.svoices.iter_mut() {
            let (a, b, s) = v.next(sr);
            let gi = v.group as usize;
            let g = gains[gi];
            grp[gi].0 += a * g.0;
            grp[gi].1 += b * g.1;
            send += s * g.2;
        }
        self.svoices.retain(|v| !v.done());
        if self.buzz > 1e-4 {
            // band of noise around 3-7 kHz, gone in ~70 ms
            self.buzz_f[0] += 0.55 * (n - self.buzz_f[0]);
            self.buzz_f[1] += 0.2 * (self.buzz_f[0] - self.buzz_f[1]);
            let w = (self.buzz_f[0] - self.buzz_f[1]) * self.buzz * 0.022;
            self.buzz *= (-1.0 / (0.07 * sr)).exp();
            let g = gains[1];
            grp[1].0 += w * g.0;
            grp[1].1 += w * g.1;
        }
        // kick and snare through their own EQ, once per sample; the result per
        // group is also kept dry (before the room) for separate outputs
        for (gi, (a, b)) in grp.into_iter().enumerate() {
            let (a, b) = if gi < 2 { (self.bus.group(gi, 0, a), self.bus.group(gi, 1, b)) } else { (a, b) };
            self.stems[gi] = (a, b);
            l += a;
            r += b;
        }
        // room / gated reverb
        let room = self.room.get_or_insert_with(|| Room::new(sr));
        let (mut rl, mut rr) = room.process(send * 0.5, e.room_size);
        if e.gated {
            // classic gate: open ~280 ms after a snare/tom, then slam shut
            let hold = (self.gate > 0.0) as u8 as f32;
            self.gate -= 1.0 / (0.28 * sr);
            let g = if hold > 0.0 { 1.0 } else { 0.0 };
            rl *= g * 1.6;
            rr *= g * 1.6;
        }
        l += rl * e.room;
        r += rr * e.room;
        // stereo width
        let mid = (l + r) * 0.5;
        let side = (l - r) * 0.5 * e.width * if clear { 1.45 } else { 1.0 };
        let (mut l, mut r) = (mid + side, mid - side);
        // tape / console warmth
        if e.drive > 0.0 {
            let d = 1.0 + e.drive * 2.5;
            l = (l * d).tanh() / d.sqrt();
            r = (r * d).tanh() / d.sqrt();
        }
        // era tone (two-pole low-pass)
        let a = 1.0 - (-TAU * e.lp_hz.min(sr * 0.45) / sr).exp();
        self.tone_l[0] += a * (l - self.tone_l[0]);
        self.tone_l[1] += a * (self.tone_l[0] - self.tone_l[1]);
        self.tone_r[0] += a * (r - self.tone_r[0]);
        self.tone_r[1] += a * (self.tone_r[0] - self.tone_r[1]);
        self.bus.master(self.tone_l[1], self.tone_r[1])
    }
}

#[cfg(test)]
mod perc_tests {
    use super::*;

    const PERC: [Piece; 5] = [Piece::Clap, Piece::Tambourine, Piece::Shaker, Piece::CongaHi, Piece::CongaLo];

    /// A few hits of one drum: their loudness (RMS over 200 ms, dB) and when the first reaches a third of its peak (s).
    fn hit(piece: Piece, perc: bool) -> (f32, f32) {
        let mut k = Kit::new();
        k.samples = Some(crate::samples::builtin().unwrap());
        k.perc = perc.then(crate::samples::builtin_perc);
        let (sr, mut e, mut start) = (44100.0, 0.0, 0.0);
        for i in 0..8 {
            k.trigger(piece, 100, 0, 3);
            let x: Vec<f32> = (0..22050).map(|_| k.next(sr, 3)).map(|(l, r)| (l * l + r * r) / 2.0).collect();
            if i == 0 {
                let top = x.iter().copied().fold(0.0, f32::max);
                start = x.iter().position(|v| *v > top / 9.0).unwrap() as f32 / sr;
            }
            e += x[..8820].iter().sum::<f32>() / 8820.0;
        }
        (10.0 * (e / 8.0).log10(), start)
    }

    /// The recordings replace the synth sounds without upsetting the mix or the timing.
    #[test]
    fn recorded_percussion_sits_where_the_synth_did() {
        let mut off = Vec::new();
        for p in PERC {
            assert!(!crate::samples::builtin_perc().get(p).is_empty(), "{p:?}");
            let ((synth, _), (real, start)) = (hit(p, false), hit(p, true));
            println!("{p:?}: synth {synth:.1} dB, recorded {real:.1} dB, starts at {:.1} ms", start * 1000.0);
            if (synth - real).abs() > 3.0 || start > 0.015 {
                off.push(p);
            }
        }
        assert!(off.is_empty(), "{off:?}");
    }

    /// Songs from before 0.11 keep the synth; so do the synth kits.
    #[test]
    fn without_the_recordings_the_synth_plays() {
        for p in PERC {
            for (perc, kit, recorded) in [(false, 0, false), (true, 0, true), (true, 1, false)] {
                let mut k = Kit::new();
                k.samples = Some(crate::samples::builtin().unwrap());
                k.perc = perc.then(crate::samples::builtin_perc);
                k.trigger(p, 100, kit, 3);
                assert_eq!((k.svoices.len(), k.voices.len()), if recorded { (1, 0) } else { (0, 1) }, "{p:?} kit {kit}");
            }
        }
    }
}
