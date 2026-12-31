//! The groove maker: turns a drummer style + performance settings into notes.

pub const PPQ: u32 = 480;
pub const STEP: u32 = PPQ / 4; // one 16th note

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    Kick,
    Snare,
    SideStick,
    HatClosed,
    HatPedal,
    HatOpen,
    HatHalf,
    Ride,
    RideBell,
    Crash,
    TomHigh,
    TomMid,
    TomFloor,
    Clap,
    Tambourine,
    Shaker,
    Cowbell,
    CongaHi,
    CongaLo,
    China,
    Splash,
}

pub const NPIECE: usize = 21;

/// Mixer channels the kit pieces are grouped into.
pub const GROUPS: [&str; 6] = ["Kick", "Snare", "Toms", "Hi-hat", "Cymbals", "Percussion"];

impl Piece {
    /// Which mixer channel (index into `GROUPS`) this piece plays through.
    pub fn group(self) -> usize {
        match self {
            Piece::Kick => 0,
            Piece::Snare | Piece::SideStick | Piece::Clap => 1,
            Piece::TomHigh | Piece::TomMid | Piece::TomFloor => 2,
            Piece::HatClosed | Piece::HatPedal | Piece::HatOpen | Piece::HatHalf => 3,
            Piece::Ride | Piece::RideBell | Piece::Crash | Piece::China | Piece::Splash => 4,
            _ => 5,
        }
    }

    pub const ALL: [Piece; NPIECE] = [
        Piece::Kick,
        Piece::Snare,
        Piece::SideStick,
        Piece::HatClosed,
        Piece::HatPedal,
        Piece::HatOpen,
        Piece::HatHalf,
        Piece::Ride,
        Piece::RideBell,
        Piece::Crash,
        Piece::TomHigh,
        Piece::TomMid,
        Piece::TomFloor,
        Piece::Clap,
        Piece::Tambourine,
        Piece::Shaker,
        Piece::Cowbell,
        Piece::CongaHi,
        Piece::CongaLo,
        Piece::China,
        Piece::Splash,
    ];
    pub fn idx(self) -> usize {
        Piece::ALL.iter().position(|p| *p == self).unwrap()
    }
    /// General MIDI drum note, so any drum sampler in any DAW plays it.
    pub fn note(self) -> u8 {
        match self {
            Piece::Kick => 36,
            Piece::SideStick => 37,
            Piece::Snare => 38,
            Piece::Clap => 39,
            Piece::HatClosed => 42,
            Piece::TomFloor => 43,
            Piece::HatPedal => 44,
            Piece::HatOpen | Piece::HatHalf => 46,
            Piece::TomMid => 47,
            Piece::Crash => 49,
            Piece::TomHigh => 50,
            Piece::Ride => 51,
            Piece::China => 52,
            Piece::Splash => 55,
            Piece::RideBell => 53,
            Piece::Tambourine => 54,
            Piece::Cowbell => 56,
            Piece::CongaHi => 63,
            Piece::CongaLo => 64,
            Piece::Shaker => 70,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Piece::Kick => "Kick",
            Piece::Snare => "Snare",
            Piece::SideStick => "Side stick",
            Piece::HatClosed => "Hi-hat",
            Piece::HatPedal => "Hat pedal",
            Piece::HatOpen => "Open hat",
            Piece::HatHalf => "Half-open hat",
            Piece::Ride => "Ride",
            Piece::RideBell => "Ride bell",
            Piece::Crash => "Crash",
            Piece::TomHigh => "High tom",
            Piece::TomMid => "Mid tom",
            Piece::TomFloor => "Floor tom",
            Piece::Clap => "Clap",
            Piece::Tambourine => "Tambourine",
            Piece::Shaker => "Shaker",
            Piece::Cowbell => "Cowbell",
            Piece::CongaHi => "Conga high",
            Piece::CongaLo => "Conga low",
            Piece::China => "China",
            Piece::Splash => "Splash",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ev {
    pub tick: u32,
    pub piece: Piece,
    pub vel: u8,
    /// The song section this hit belongs to. A downbeat played a hair early
    /// lands before its section's first tick, so the tick alone can't say.
    pub sec: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum PercKind {
    Tambourine,
    Shaker,
    Clap,
    Cowbell,
    Congas,
}
impl PercKind {
    pub const ALL: [PercKind; 5] =
        [PercKind::Tambourine, PercKind::Shaker, PercKind::Clap, PercKind::Cowbell, PercKind::Congas];
    pub fn label(self) -> &'static str {
        match self {
            PercKind::Tambourine => "Tambourine",
            PercKind::Shaker => "Shaker",
            PercKind::Clap => "Handclap",
            PercKind::Cowbell => "Cowbell",
            PercKind::Congas => "Congas",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum TimeFeel {
    Half,
    Normal,
    Double,
    /// Like Logic's "Automatic": half time or double time when the song's
    /// tempo is far from the tempo the drummer's style is played at.
    Auto,
}

impl TimeFeel {
    /// What `Auto` plays at `tempo` for a style written around `style_tempo`.
    pub fn resolve(self, style_tempo: f32, tempo: f32) -> TimeFeel {
        if self != TimeFeel::Auto {
            return self;
        }
        let ratio = tempo / style_tempo.max(1.0);
        if ratio > 1.6 {
            TimeFeel::Half
        } else if ratio < 0.62 {
            TimeFeel::Double
        } else {
            TimeFeel::Normal
        }
    }
}

fn half() -> f32 {
    0.5
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Ending {
    Fill,
    Stop,
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Part {
    pub on: bool,
    pub var: u8, // 0..=4
}

/// Everything the person sets for one song section (like a Drummer region).
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Perf {
    pub complexity: f32, // x: simple .. complex
    pub loudness: f32,   // y: soft .. loud
    pub fills: f32,
    pub swing: f32,
    pub kick_snare: Part,
    pub hihat: Part,
    pub cymbals: Part,
    pub toms: Part,
    pub perc: Part,
    pub perc_kind: PercKind,
    pub feel: TimeFeel,
    pub humanize: f32,
    pub ghost: f32,
    pub push: f32, // -1 laid back .. +1 pushed
    pub hat_open: f32,
    pub variation: f32,
    pub dynamics: f32,
    pub crash_entry: bool,
    pub count_in: bool,
    pub ending: Ending,
    /// How busy the fills are, apart from how often they come (`fills`).
    #[serde(default = "half")]
    pub fill_complexity: f32,
    /// Swing on 16ths (true) or 8ths (false); None = the drummer's own.
    #[serde(default)]
    pub swing16: Option<bool>,
    /// Kick plays where the heard bass plays (`Section::follow`), like
    /// Logic's "Follow Rhythm Of".
    #[serde(default)]
    pub follow_rhythm: bool,
    /// Play like measured real drummers (`natural.rs`), with recorded
    /// percussion. One switch for the whole song; absent (off) in songs from
    /// before 0.11, which keep playing exactly as they did.
    #[serde(default)]
    pub natural: bool,
    /// Hi-hats, fills and beats played the 0.12 way (`hands.rs`,
    /// `beats.rs`), on top of `natural`. For the whole song; absent (off) in songs from before 0.12.
    #[serde(default)]
    pub hats_fills: bool,
}

impl Perf {
    /// Take over how another section's song is played: the switches that hold
    /// for a whole song rather than one section.
    pub fn play_as(&mut self, other: &Perf) {
        (self.natural, self.hats_fills) = (other.natural, other.hats_fills);
    }
    /// Are the 0.12 hi-hats and fills in use?
    pub fn new_hands(&self) -> bool {
        self.natural && self.hats_fills
    }
    pub fn for_style(s: &Style) -> Perf {
        Perf {
            complexity: 0.45,
            loudness: 0.55,
            fills: 0.45,
            swing: s.swing,
            kick_snare: Part { on: true, var: 1 },
            hihat: Part { on: !s.ride_default, var: 1 },
            cymbals: Part { on: true, var: if s.ride_default { 2 } else { 1 } },
            toms: Part { on: true, var: 1 },
            perc: Part { on: s.perc_default, var: 1 },
            perc_kind: s.perc,
            feel: TimeFeel::Normal,
            humanize: s.humanize,
            ghost: 0.5,
            push: 0.0,
            hat_open: s.hat_open,
            variation: 0.5,
            dynamics: 0.5,
            crash_entry: true,
            count_in: false,
            ending: Ending::Fill,
            fill_complexity: 0.5,
            swing16: None,
            follow_rhythm: false,
            natural: true,
            hats_fills: true,
        }
    }
}

pub struct Style {
    pub genre: &'static str,
    pub drummer: &'static str,
    pub tag: &'static str,
    pub blurb: &'static str,
    pub tempo: f32,
    pub swing: f32,
    pub swing16: bool,
    pub kicks: [&'static str; 5],
    pub snares: [&'static str; 5],
    pub hats: [&'static str; 5],
    /// The drummer's own tom grooves for the two highest Toms settings
    /// (F/f floor tom, M/m mid, T/t high; capital = accent). "" = the shared one.
    pub toms: [&'static str; 2],
    pub perc: PercKind,
    pub perc_default: bool,
    pub ride_default: bool,
    pub clap_snare: bool,
    pub soft_sidestick: bool,
    pub fill_busy: f32,
    /// Where Humanize starts: lower is steadier, more machine-like.
    pub humanize: f32,
    /// Where the Hi-hat (open) slider starts: how loose the foot sits.
    pub hat_open: f32,
    pub kit: usize,
    pub big_snare: bool,
    pub color: [u8; 3],
    pub presets: [Preset; 6],
}

#[derive(Clone, Copy)]
pub struct Preset {
    pub name: &'static str,
    pub x: f32,
    pub y: f32,
    pub fills: f32,
    pub ks: u8,
    pub hat: u8,
    pub cym: u8,
    pub perc: bool,
    pub toms: Option<u8>,
}

const fn p(name: &'static str, x: f32, y: f32, fills: f32, ks: u8, hat: u8, cym: u8, perc: bool) -> Preset {
    Preset { name, x, y, fills, ks, hat, cym, perc, toms: None }
}

#[allow(clippy::too_many_arguments)]
const fn pt(name: &'static str, x: f32, y: f32, fills: f32, ks: u8, hat: u8, cym: u8, perc: bool, toms: Option<u8>) -> Preset {
    Preset { name, x, y, fills, ks, hat, cym, perc, toms }
}

pub const GENRES: [&str; 17] = [
    "Rock", "Arena Rock", "Grunge", "Stoner & Doom", "Post-Punk", "Punk", "Alternative", "Indie Rock", "Songwriter", "R&B", "Funk", "Country", "Reggae", "Jazz", "Electronic", "Hip Hop", "Percussion",
];

// Pattern letters: X accent, x normal, g ghost, o open hat, H/h half-open hat, . rest
pub static STYLES: &[Style] = &[
    Style {
        genre: "Rock",
        drummer: "Mason",
        tag: "Arena Rock",
        blurb: "Big, steady backbeat with crashing choruses and roomy tom fills.",
        tempo: 118.0,
        swing: 0.0,
        swing16: false,
        kicks: ["x.......x.......", "x.......x.x.....", "x......xx.x.....", "x..x....x.x.....", "x..x..x.x.x...x."],
        snares: ["....X.......X...", "....X.......X...", "....X.......X..g", "....X..g....X...", "....X..g.g..X.g."],
        hats: ["X...x...X...x...", "X.x.X.x.X.x.X.x.", "X.x.X.x.X.x.X.o.", "XxxxXxxxXxxxXxxx", "XxxoXxxxXxxoXxox"],
        toms: ["", ""],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.6,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [214, 96, 64],
        presets: [
            p("Anthem", 0.45, 0.8, 0.5, 1, 1, 2, false),
            p("Heartland", 0.35, 0.55, 0.35, 1, 1, 1, true),
            p("Stadium Chorus", 0.6, 0.95, 0.7, 2, 3, 4, true),
            p("Half-Time Verse", 0.3, 0.45, 0.25, 0, 1, 1, false),
            p("Driving Eighths", 0.55, 0.7, 0.45, 3, 1, 2, false),
            p("Big Finish", 0.85, 1.0, 0.95, 4, 3, 4, true),
        ],
    },
    Style {
        genre: "Punk",
        drummer: "Theo",
        tag: "Garage Punk",
        blurb: "Fast, loose and loud. Lots of open hats and snare rolls.",
        tempo: 158.0,
        swing: 0.0,
        swing16: false,
        kicks: ["x.......x.......", "x...x...x...x...", "x.x...x.x.x...x.", "x.x.x.x.x.x.x.x.", "x.xx..x.x.xx..x."],
        snares: ["....X.......X...", "....X.......X...", "....X..g....X...", "..X...X...X...X.", "..X.g.X...X.g.X."],
        hats: ["X...X...X...X...", "XxXxXxXxXxXxXxXx", "XoXoXoXoXoXoXoXo", "XxXxXxXxXxXxXxXo", "oooooooooooooooo"],
        toms: ["", ""],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.8,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [230, 60, 90],
        presets: [
            p("Basement Show", 0.5, 0.85, 0.5, 1, 1, 2, false),
            p("Skate Beat", 0.6, 0.9, 0.6, 3, 2, 3, false),
            p("Sloppy Verse", 0.4, 0.6, 0.3, 1, 1, 1, false),
            p("Pogo", 0.7, 1.0, 0.7, 4, 4, 4, false),
            p("Floor Tom Chug", 0.35, 0.7, 0.3, 2, 0, 2, false),
            p("Last Song", 0.9, 1.0, 1.0, 4, 3, 4, false),
        ],
    },
    Style {
        genre: "Alternative",
        drummer: "Iris",
        tag: "Indie Pop",
        blurb: "Bouncy, melodic grooves with tambourine and tasteful ghost notes.",
        tempo: 112.0,
        swing: 0.08,
        swing16: true,
        kicks: ["x.......x.......", "x.....x.x.......", "x.....x...x.....", "x..x..x...x..x..", "x..x..x.x.x..x.x"],
        snares: ["....X.......X...", "....X.......X...", "....X..g....X..g", ".g..X..g.g..X...", ".g..X.gg.g..X.g."],
        hats: ["x...x...x...x...", "X.x.X.x.X.x.X.x.", "X.xoX.x.X.xoX.x.", "XxgxXxgxXxgxXxgx", "XxgoXxgxXxgoXxgx"],
        toms: ["", ""],
        perc: PercKind::Tambourine,
        perc_default: true,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.5,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [120, 180, 90],
        presets: [
            p("Summer Bounce", 0.5, 0.6, 0.4, 2, 1, 1, true),
            p("Bedroom Pop", 0.35, 0.35, 0.25, 1, 0, 1, false),
            p("Festival", 0.65, 0.85, 0.6, 3, 3, 3, true),
            p("Dreamy", 0.25, 0.3, 0.15, 0, 0, 2, false),
            p("Shuffle Strut", 0.55, 0.55, 0.45, 2, 3, 1, true),
            p("Crescendo", 0.8, 0.95, 0.9, 4, 4, 4, true),
        ],
    },
    Style {
        genre: "Songwriter",
        drummer: "Ruth",
        tag: "Acoustic Ballad",
        blurb: "Gentle, supportive playing. Side stick when soft, ride swells when loud.",
        tempo: 76.0,
        swing: 0.12,
        swing16: true,
        kicks: ["x.......x.......", "x.......x.....x.", "x......x..x.....", "x.....x...x...x.", "x..x..x...x..x.."],
        snares: ["....x.......x...", "....x.......x...", "....x.......x..g", "....x..g....x...", ".g..x..g.g..x.g."],
        hats: ["x...x...x...x...", "x.x.x.x.x.x.x.x.", "x.g.x.g.x.g.x.o.", "xgggxgggxgggxggg", "xggoxgggxggoxggg"],
        toms: ["", ""],
        perc: PercKind::Shaker,
        perc_default: true,
        ride_default: true,
        clap_snare: false,
        soft_sidestick: true,
        fill_busy: 0.35,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [200, 160, 90],
        presets: [
            p("Campfire", 0.3, 0.3, 0.2, 0, 1, 2, true),
            p("Front Porch", 0.4, 0.45, 0.3, 1, 1, 2, true),
            p("Chapel", 0.15, 0.2, 0.1, 0, 0, 1, false),
            p("Coffeehouse", 0.5, 0.4, 0.35, 2, 3, 2, true),
            p("Swelling Bridge", 0.55, 0.75, 0.6, 2, 1, 3, true),
            p("Full Band", 0.6, 0.85, 0.55, 3, 1, 3, true),
        ],
    },
    Style {
        genre: "R&B",
        drummer: "Dex",
        tag: "Neo Soul",
        blurb: "Deep pocket, lazy swing, ghost notes everywhere.",
        tempo: 86.0,
        swing: 0.42,
        swing16: true,
        kicks: ["x.........x.....", "x.....x...x.....", "x..x......x..x..", "x..x..x...x..x..", "xx.x..x..xx..x.."],
        snares: ["....X.......X...", "....X..g....X...", ".g..X..g.g..X..g", ".g..X.gg.g..X.gg", "gg.gXg.ggg.gX.gg"],
        hats: ["x.x.x.x.x.x.x.x.", "XxXxXxXxXxXxXxXx", "XgxgXgxgXgxgXgxo", "XgxgXgxgXgxgXgxg", "XgxoXgxgXgxoXgxg"],
        toms: ["", ""],
        perc: PercKind::Shaker,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: true,
        fill_busy: 0.45,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [170, 110, 200],
        presets: [
            p("Late Night", 0.5, 0.35, 0.3, 2, 2, 1, false),
            p("Slow Jam", 0.4, 0.45, 0.25, 1, 1, 1, true),
            p("Pocket Queen", 0.65, 0.55, 0.45, 3, 3, 1, false),
            p("Velvet", 0.3, 0.25, 0.15, 0, 1, 1, false),
            p("Sunday Gospel", 0.75, 0.8, 0.7, 4, 3, 3, true),
            p("Groove Loop", 0.55, 0.6, 0.0, 2, 2, 1, false),
        ],
    },
    Style {
        genre: "Electronic",
        drummer: "Nova",
        tag: "House & Dance",
        blurb: "Four on the floor, offbeat hats, claps on two and four.",
        tempo: 124.0,
        swing: 0.1,
        swing16: true,
        kicks: ["x...x...x...x...", "x...x...x...x...", "x...x...x...x..x", "x...x..xx...x...", "x...x..xx...x.xx"],
        snares: ["....X.......X...", "....X.......X...", "....X.......X..g", "....X..g....X...", "....X..g..g.X.g."],
        hats: ["..o...o...o...o.", "..o...o...o...o.", "x.o.x.o.x.o.x.o.", "xxoxxxoxxxoxxxox", "xxoxxxoxxxoxxxxo"],
        toms: ["", ""],
        perc: PercKind::Shaker,
        perc_default: true,
        ride_default: false,
        clap_snare: true,
        soft_sidestick: false,
        fill_busy: 0.4,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 2,
        big_snare: false,
        color: [60, 170, 230],
        presets: [
            p("Warehouse", 0.5, 0.75, 0.3, 1, 1, 1, true),
            p("Deep House", 0.35, 0.5, 0.15, 0, 1, 1, true),
            p("Peak Time", 0.7, 0.95, 0.5, 3, 3, 3, true),
            p("Breakdown", 0.15, 0.3, 0.1, 0, 0, 1, false),
            p("Build Up", 0.8, 0.85, 0.9, 4, 4, 2, true),
            p("Minimal", 0.25, 0.55, 0.0, 0, 0, 0, false),
        ],
    },
    Style {
        genre: "Hip Hop",
        drummer: "Kito",
        tag: "Boom Bap",
        blurb: "Dusty swung beats with lazy kicks and rolling hats.",
        tempo: 90.0,
        swing: 0.5,
        swing16: true,
        kicks: ["x.........x.....", "x.......x.x.....", "x..x......x.....", "x..x....x.x..x..", "xx.x....x.xx.x.."],
        snares: ["....X.......X...", "....X.......X...", "....X.......X..g", "....X..g....X...", ".g..X..g....X.g."],
        hats: ["x.x.x.x.x.x.x.x.", "X.x.X.x.X.x.X.x.", "XxXxXxXxXxXxXxXx", "XxXxXxXxXxXxXxxx", "XxxxXxXxXxxxXxox"],
        toms: ["", ""],
        perc: PercKind::Clap,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.3,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [240, 180, 50],
        presets: [
            p("Golden Era", 0.5, 0.6, 0.2, 1, 1, 0, false),
            p("Lo-Fi Study", 0.3, 0.3, 0.1, 0, 1, 0, false),
            p("Cypher", 0.65, 0.75, 0.3, 3, 2, 1, true),
            p("Trap Hats", 0.85, 0.7, 0.2, 2, 4, 0, false),
            p("Head Nod", 0.45, 0.5, 0.15, 2, 1, 0, false),
            p("Block Party", 0.7, 0.9, 0.45, 4, 3, 2, true),
        ],
    },
    Style {
        genre: "Percussion",
        drummer: "Lena",
        tag: "Latin Percussion",
        blurb: "Congas, shaker and cowbell over a light kick. Great under acoustic songs.",
        tempo: 100.0,
        swing: 0.15,
        swing16: true,
        kicks: ["x.......x.......", "x.....x.x.......", "x..x....x..x....", "x..x..x.x..x..x.", "x..x..x.x..x.xx."],
        snares: ["................", "............x...", "....x.......x...", "....x..g....x...", ".g..x..g.g..x.g."],
        hats: ["x...x...x...x...", "x.x.x.x.x.x.x.x.", "x.x.x.x.x.x.x.o.", "xgxgxgxgxgxgxgxg", "xgxoxgxgxgxoxgxg"],
        toms: ["", ""],
        perc: PercKind::Congas,
        perc_default: true,
        ride_default: true,
        clap_snare: false,
        soft_sidestick: true,
        fill_busy: 0.4,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [230, 130, 50],
        presets: [
            p("Bossa Breeze", 0.4, 0.35, 0.2, 1, 1, 1, true),
            p("Street Fiesta", 0.7, 0.8, 0.5, 3, 3, 2, true),
            p("Shaker Only", 0.3, 0.3, 0.0, 0, 0, 0, true),
            p("Rumba Night", 0.6, 0.55, 0.35, 2, 1, 1, true),
            p("Carnival", 0.9, 0.95, 0.7, 4, 3, 3, true),
            p("Sunset", 0.25, 0.25, 0.15, 0, 1, 1, true),
        ],
    },
    Style {
        genre: "Grunge",
        drummer: "Rhett",
        tag: "Heavy Grunge",
        blurb: "Hard-hitting and loose. Washy half-open hats, a huge open snare, quiet verses that explode into loud choruses.",
        tempo: 116.0,
        swing: 0.0,
        swing16: false,
        kicks: ["x.......x.......", "x.......xx......", "x......xx.x.....", "x..x....x.x....x", "x.xx...xx.x..x.x"],
        snares: ["....X.......X...", "....X.......X...", "....X.......X.X.", "....X..g....X.X.", ".g..X..g.g..X.XX"],
        hats: ["X.x.X.x.X.x.X.x.", "H.h.H.h.H.h.H.h.", "H.h.H.h.H.h.H.o.", "H.H.H.H.H.H.H.H.", "H.o.H.o.H.o.H.o."],
        toms: ["", ""],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.75,
        humanize: 0.5,
        hat_open: 0.65,
        kit: 0,
        big_snare: true,
        color: [150, 140, 80],
        presets: [
            pt("Quiet Verse", 0.3, 0.3, 0.3, 0, 0, 1, false, Some(1)),
            pt("Loud Chorus", 0.55, 0.95, 0.6, 2, 3, 4, false, Some(2)),
            pt("Pre-Chorus Build", 0.5, 0.7, 0.8, 1, 1, 2, false, Some(1)),
            pt("Floor Tom Verse", 0.35, 0.55, 0.3, 0, 1, 1, false, Some(3)),
            pt("Riot Chorus", 0.7, 1.0, 0.75, 4, 4, 4, false, Some(2)),
            pt("Feedback Outro", 0.85, 1.0, 1.0, 4, 4, 4, false, Some(4)),
        ],
    },
    Style {
        genre: "Grunge",
        drummer: "Wren",
        tag: "Sludge & Slow Grunge",
        blurb: "Slow, crushing half-time weight. Big cymbal swells and lazy, heavy fills.",
        tempo: 78.0,
        swing: 0.05,
        swing16: false,
        kicks: ["x.......x.......", "x......xx.......", "x..x....x.......", "x..x..x.x.......", "xx.x..x.xx.x...."],
        snares: ["........X.......", "........X.......", "........X......g", "....g...X.......", "..g.g...X...g..g"],
        hats: ["X...x...X...x...", "H...h...H...h...", "H.h.H.h.H.h.H.h.", "H.H.H.H.H.H.H.H.", "o...o...o...o..."],
        toms: ["", ""],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.55,
        humanize: 0.5,
        hat_open: 0.65,
        kit: 0,
        big_snare: true,
        color: [110, 100, 70],
        presets: [
            pt("Doom Verse", 0.25, 0.5, 0.3, 0, 1, 1, false, Some(1)),
            pt("Crushing Chorus", 0.5, 0.95, 0.5, 2, 2, 4, false, Some(2)),
            pt("Sludge Crawl", 0.3, 0.75, 0.2, 1, 1, 3, false, Some(3)),
            pt("Quiet Dread", 0.15, 0.2, 0.1, 0, 0, 0, false, None),
            pt("Heavy Swing", 0.55, 0.85, 0.45, 3, 3, 3, false, Some(2)),
            pt("Collapse", 0.85, 1.0, 1.0, 4, 4, 4, false, Some(4)),
        ],
    },
    Style {
        genre: "Post-Punk",
        drummer: "Ivo",
        tag: "Post-Punk",
        blurb: "Driving and tense. Tight sixteenth hats, cold dry snare and floor-tom grooves.",
        tempo: 140.0,
        swing: 0.0,
        swing16: true,
        kicks: ["x.......x.......", "x...x...x...x...", "x.x...x.x.x...x.", "x...x.x.x...x.x.", "x.x.x.x.x.x.x.x."],
        snares: ["....X.......X...", "....X.......X...", "....X.......X...", "....X..g....X...", "..g.X.....g.X..g"],
        hats: ["X.x.X.x.X.x.X.x.", "XxxxXxxxXxxxXxxx", "XxXxXxXxXxXxXxXx", "XxxoXxxxXxxoXxxx", "XxxxXxxoXxxxXxxo"],
        toms: ["", ""],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.5,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [90, 110, 150],
        presets: [
            pt("Cold Wave", 0.35, 0.5, 0.25, 1, 1, 0, false, Some(3)),
            pt("Tribal Toms", 0.5, 0.75, 0.4, 1, 1, 1, false, Some(4)),
            pt("Motorik", 0.3, 0.6, 0.1, 1, 1, 0, false, Some(0)),
            pt("Disco Punk", 0.6, 0.8, 0.4, 3, 3, 1, false, Some(1)),
            pt("Dance Floor Gloom", 0.45, 0.65, 0.3, 1, 2, 1, false, Some(1)),
            pt("Big Room Finale", 0.8, 1.0, 0.9, 4, 4, 4, false, Some(4)),
        ],
    },
    Style {
        genre: "Post-Punk",
        drummer: "Sable",
        tag: "Goth & Darkwave",
        blurb: "Hypnotic, tom-heavy rituals and a steady pulse with lots of space.",
        tempo: 124.0,
        swing: 0.0,
        swing16: true,
        kicks: ["x.......x.......", "x...x...x...x...", "x.....x.x.......", "x..x..x.x..x..x.", "x.xx..x.x.xx..x."],
        snares: ["....X.......X...", "....X.......X...", "....X.......X..g", "....X..g....X...", "....X.g.....X.g."],
        hats: ["x...x...x...x...", "X.x.X.x.X.x.X.x.", "XxxxXxxxXxxxXxxx", "X.o.X.o.X.o.X.o.", "XxoxXxoxXxoxXxox"],
        toms: ["", ""],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.45,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [140, 80, 140],
        presets: [
            pt("Candlelit", 0.3, 0.35, 0.2, 0, 0, 1, false, Some(3)),
            pt("Tom Ritual", 0.5, 0.7, 0.4, 1, 0, 1, false, Some(4)),
            pt("Darkwave Drive", 0.45, 0.65, 0.3, 1, 2, 1, false, Some(1)),
            pt("Cathedral", 0.6, 0.9, 0.6, 2, 3, 3, false, Some(2)),
            pt("Gloom Pulse", 0.25, 0.5, 0.1, 1, 1, 0, false, None),
            pt("Eclipse", 0.85, 1.0, 0.9, 4, 4, 4, false, Some(4)),
        ],
    },
    Style {
        genre: "Punk",
        drummer: "Dee",
        tag: "Hardcore & D-Beat",
        blurb: "Relentless, fast and raw. Washy hats, galloping kicks and short, violent fills.",
        tempo: 176.0,
        swing: 0.0,
        swing16: false,
        kicks: ["x.x...x.x.x...x.", "x.x...x.x.x...x.", "x.x.x.x.x.x.x.x.", "xxx.x.xxxxx.x.xx", "x.xxx.x.x.xxx.x."],
        snares: ["....X.......X...", "....X.......X...", "....X..X....X...", "....X..X....X..X", "..X.X..X..X.X..X"],
        hats: ["X.X.X.X.X.X.X.X.", "o.o.o.o.o.o.o.o.", "XxXxXxXxXxXxXxXx", "H.H.H.H.H.H.H.H.", "o.o.o.o.o.o.o.o."],
        toms: ["", ""],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.85,
        humanize: 0.5,
        hat_open: 0.65,
        kit: 0,
        big_snare: true,
        color: [220, 40, 40],
        presets: [
            pt("Basement", 0.4, 0.85, 0.4, 1, 1, 2, false, Some(1)),
            pt("D-Beat", 0.6, 0.95, 0.5, 3, 3, 3, false, Some(1)),
            pt("Full Speed", 0.85, 1.0, 0.6, 4, 4, 4, false, Some(2)),
            pt("Mosh Breakdown", 0.2, 0.9, 0.3, 0, 3, 4, false, Some(3)),
            pt("Skank Beat", 0.5, 0.8, 0.4, 2, 2, 2, false, Some(1)),
            pt("Feedback End", 0.9, 1.0, 1.0, 4, 4, 4, false, Some(4)),
        ],
    },
    Style {
        genre: "Alternative",
        drummer: "Juno",
        tag: "Shoegaze & Dream Pop",
        blurb: "A wall of cymbal wash, floor tom pulses and a big roomy snare under the noise.",
        tempo: 104.0,
        swing: 0.05,
        swing16: true,
        kicks: ["x.......x.......", "x......xx.......", "x.....x.x.......", "x..x..x.x..x....", "x..x..x.x..x..x."],
        snares: ["....X.......X...", "....X.......X...", "....X.......X..g", "....X..g....X...", "..g.X..g..g.X.g."],
        hats: ["x.x.x.x.x.x.x.x.", "H.h.H.h.H.h.H.h.", "XxxxXxxxXxxxXxxx", "o.o.o.o.o.o.o.o.", "HhhhHhhhHhhhHhhh"],
        toms: ["", ""],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.45,
        humanize: 0.5,
        hat_open: 0.65,
        kit: 0,
        big_snare: true,
        color: [180, 150, 210],
        presets: [
            pt("Wall of Sound", 0.5, 0.85, 0.4, 1, 3, 4, false, Some(2)),
            pt("Dream Verse", 0.3, 0.35, 0.2, 0, 1, 1, false, Some(1)),
            pt("Floor Tom Haze", 0.35, 0.55, 0.2, 0, 1, 1, false, Some(3)),
            pt("Swirl", 0.6, 0.7, 0.5, 2, 4, 2, false, Some(2)),
            pt("Glide", 0.4, 0.5, 0.3, 1, 2, 1, false, None),
            pt("Overdrive Fade", 0.8, 1.0, 0.9, 4, 4, 4, false, Some(4)),
        ],
    },
    Style {
        genre: "Funk",
        drummer: "Otis",
        tag: "Funk",
        blurb: "Syncopated kicks, busy ghost notes and a sixteenth-note hi-hat that never lets go.",
        tempo: 100.0,
        swing: 0.1,
        swing16: true,
        kicks: ["x.........x.....", "x.....x...x.....", "x..x......x..x..", "x..x..x...x..x..", "x.xx..x..xx..x.x"],
        snares: [".g..X..g.g..X..g", ".g..X..g.g..X..g", "gg.gX..g.g.gX..g", ".g.gX.gg.g.gX.gg", "ggggXgggggggXggg"],
        hats: ["X.x.X.x.X.x.X.x.", "XxxxXxxxXxxxXxxx", "XxxxXxxoXxxxXxxo", "XxXxXxXxXxXxXxXo", "XxxoXxxxXxxoXxxx"],
        toms: ["", ""],
        perc: PercKind::Cowbell,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.55,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [230, 110, 40],
        presets: [
            pt("Tight Pocket", 0.55, 0.55, 0.25, 1, 1, 0, false, None),
            pt("Breakbeat", 0.7, 0.75, 0.4, 3, 2, 1, false, None),
            pt("Ghost Town", 0.6, 0.4, 0.2, 2, 1, 0, false, None),
            pt("Street Strut", 0.65, 0.7, 0.45, 2, 3, 1, true, None),
            pt("Chicken Scratch", 0.75, 0.65, 0.3, 3, 4, 1, false, None),
            pt("Jam Out", 0.9, 0.9, 0.7, 4, 4, 3, true, Some(2)),
        ],
    },
    Style {
        genre: "R&B",
        drummer: "Della",
        tag: "60s Soul",
        blurb: "Snare on every beat, tambourine riding along and a bouncing kick: classic soul.",
        tempo: 112.0,
        swing: 0.05,
        swing16: false,
        kicks: ["x.......x.......", "x.....x.x.......", "x..x..x.x.......", "x..x..x.x..x....", "x..x..x.x..x..x."],
        snares: ["....X.......X...", "X...X...X...X...", "X...X...X...X...", "X...X...X...X..g", "X..gX...X..gX..g"],
        hats: ["x.x.x.x.x.x.x.x.", "X.x.X.x.X.x.X.x.", "X.x.X.x.X.x.X.o.", "XxxxXxxxXxxxXxxx", "X.o.X.o.X.o.X.o."],
        toms: ["", ""],
        perc: PercKind::Tambourine,
        perc_default: true,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.4,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [200, 90, 120],
        presets: [
            pt("Hit Factory", 0.45, 0.7, 0.3, 1, 1, 1, true, None),
            pt("Four on the Snare", 0.5, 0.75, 0.3, 2, 1, 1, true, None),
            pt("Soul Ballad", 0.3, 0.35, 0.2, 0, 0, 1, true, None),
            pt("Dance Party", 0.6, 0.85, 0.4, 3, 2, 2, true, Some(1)),
            pt("Sweet Sway", 0.4, 0.6, 0.25, 1, 1, 1, true, None),
            pt("Big Finale", 0.8, 0.95, 0.8, 4, 3, 3, true, Some(2)),
        ],
    },
    Style {
        genre: "Country",
        drummer: "Boone",
        tag: "Train Beat Country",
        blurb: "Chugging snare train beats, two-step kicks and side stick when it's quiet.",
        tempo: 140.0,
        swing: 0.08,
        swing16: true,
        kicks: ["x.......x.......", "x...x...x...x...", "x.....x.x.......", "x..x....x..x....", "x.xx..x.x.xx..x."],
        snares: ["....X.......X...", "g.g.X.g.g.g.X.g.", "ggggXgggggggXggg", "gggXXgggggggXggX", "ggXgXggXggXgXggX"],
        hats: ["x...x...x...x...", "x.x.x.x.x.x.x.x.", "X.x.X.x.X.x.X.x.", "XxxxXxxxXxxxXxxx", "X.o.X.o.X.o.X.o."],
        toms: ["", ""],
        perc: PercKind::Shaker,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: true,
        fill_busy: 0.4,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [190, 140, 80],
        presets: [
            pt("Two-Step", 0.35, 0.5, 0.25, 0, 1, 1, false, None),
            pt("Train Beat", 0.6, 0.65, 0.3, 2, 1, 1, false, None),
            pt("Honky Tonk", 0.5, 0.7, 0.35, 1, 2, 2, true, None),
            pt("Campfire Ballad", 0.25, 0.3, 0.15, 0, 0, 1, true, None),
            pt("Freight Train", 0.75, 0.85, 0.5, 3, 1, 2, false, Some(1)),
            pt("Barn Burner", 0.9, 1.0, 0.8, 4, 3, 4, true, Some(2)),
        ],
    },
    Style {
        genre: "Reggae",
        drummer: "Kofi",
        tag: "One Drop Reggae",
        blurb: "Kick and snare together on beat three, lazy swung hats, lots of space.",
        tempo: 76.0,
        swing: 0.25,
        swing16: true,
        kicks: ["........x.......", "........x.......", "........x.......", "x.......x.......", "x...x...x...x..."],
        snares: ["........X.......", "........X.......", "........X......g", "....g...X.....g.", "..g.g...X.g...g."],
        hats: ["..x...x...x...x.", "x.x.x.x.x.x.x.x.", "X.x.X.x.X.x.X.x.", "XxXxXxXxXxXxXxXx", "x.o.x.o.x.o.x.o."],
        toms: ["", ""],
        perc: PercKind::Shaker,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: true,
        fill_busy: 0.35,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [80, 170, 80],
        presets: [
            pt("One Drop", 0.4, 0.45, 0.25, 1, 1, 0, false, None),
            pt("Rockers", 0.55, 0.6, 0.3, 3, 2, 1, false, None),
            pt("Steppers", 0.5, 0.7, 0.3, 4, 1, 1, false, None),
            pt("Dub Space", 0.3, 0.35, 0.15, 0, 0, 1, false, None),
            pt("Roots", 0.45, 0.5, 0.25, 2, 1, 0, true, None),
            pt("Riddim Fill", 0.7, 0.7, 0.7, 2, 3, 2, false, Some(2)),
        ],
    },
    Style {
        genre: "Jazz",
        drummer: "Ellis",
        tag: "Swing Jazz",
        blurb: "Swinging ride pattern, feathered kick, hat on two and four, conversational snare comping.",
        tempo: 140.0,
        swing: 0.65,
        swing16: false,
        kicks: ["x...............", "x.......x.......", "x.........x.....", "x..x......x.....", "x.....x..x...x.."],
        snares: ["................", "..........g.....", "...g......g..g..", ".g....g...g..g..", "...gx.g..g.gx..g"],
        hats: ["....x.......x...", "....x.......x...", "....x.......x...", "x...x...x...x...", "x...x...x...x..."],
        toms: ["", ""],
        perc: PercKind::Shaker,
        perc_default: false,
        ride_default: true,
        clap_snare: false,
        soft_sidestick: true,
        fill_busy: 0.5,
        humanize: 0.5,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [100, 140, 200],
        presets: [
            pt("Medium Swing", 0.5, 0.45, 0.3, 1, 1, 3, false, None),
            pt("Ballad", 0.3, 0.25, 0.15, 0, 1, 2, false, None),
            pt("Up Tempo", 0.7, 0.7, 0.4, 2, 1, 4, false, None),
            pt("Bebop Comping", 0.8, 0.55, 0.5, 4, 1, 3, false, None),
            pt("Two Feel", 0.35, 0.4, 0.2, 0, 1, 2, false, None),
            pt("Trading Fours", 0.85, 0.75, 0.9, 3, 1, 4, false, Some(2)),
        ],
    },
    Style {
        genre: "Grunge",
        drummer: "Julius",
        tag: "Arena Grunge",
        blurb: "Loud, tight and relentless. Driving eighth-note kicks, a roaring open hi-hat in the chorus, and long sixteenth-note snare and tom fills.",
        tempo: 124.0,
        swing: 0.0,
        swing16: false,
        kicks: ["x.......x.x.....", "x.....x.x.x.....", "x.x.....x.x...x.", "x..x..x.x.x..x..", "x.xx..x.x.xx..x."],
        snares: ["....X.......X...", "....X.......X...", "....X.......X..x", "....X..g....X.g.", "..g.X..g.g..X.XX"],
        hats: ["X.x.X.x.X.x.X.x.", "X.x.X.x.X.x.X.x.", "H.h.H.h.H.h.H.h.", "H.H.H.H.H.H.H.H.", "o.h.o.h.o.h.o.h."],
        toms: ["F.f.F.f.F.f.F.f.", "F.FfF.FfF.FfF.Ff"],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.95,
        humanize: 0.42,
        hat_open: 0.65,
        kit: 0,
        big_snare: true,
        color: [176, 118, 58],
        presets: [
            pt("Quiet-Loud Verse", 0.3, 0.35, 0.3, 0, 0, 1, false, Some(1)),
            pt("Arena Chorus", 0.6, 0.95, 0.6, 2, 3, 4, false, Some(2)),
            pt("Snare Roll Build", 0.55, 0.75, 0.95, 1, 1, 2, false, Some(1)),
            pt("Tom Thunder Verse", 0.4, 0.6, 0.4, 1, 0, 1, false, Some(3)),
            pt("Driving Bridge", 0.75, 0.85, 0.6, 3, 2, 3, false, Some(4)),
            pt("All-Out Outro", 0.9, 1.0, 1.0, 4, 4, 4, false, Some(2)),
        ],
    },
    Style {
        genre: "Post-Punk",
        drummer: "Ansel",
        tag: "Tribal Post-Punk",
        blurb: "Cold and hypnotic. A machine-steady kick, sparse hats and a dry, cracking snare, with tribal floor-tom patterns that carry the song instead of the hi-hat.",
        tempo: 132.0,
        swing: 0.0,
        swing16: false,
        kicks: ["x.......x.......", "x...x...x...x...", "x.....x.x.......", "x..x..x.x...x...", "x..x..x.x.x.x..x"],
        snares: ["....X.......X...", "....X.......X...", "....X.......X...", "....X..x....X...", "..x.X..x..x.X.x."],
        hats: ["x...x...x...x...", "X.x.X.x.X.x.X.x.", "x.x.x.x.x.x.x.x.", "x.o.x.o.x.o.x.o.", "XxxxXxxxXxxxXxxx"],
        toms: ["F..fF..fF..fF..f", "T.tFf.F.T.tFf.F."],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.35,
        humanize: 0.28,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [104, 140, 128],
        presets: [
            pt("Tribal Verse", 0.4, 0.55, 0.25, 0, 0, 1, false, Some(3)),
            pt("Disco-Hat Chorus", 0.55, 0.8, 0.35, 2, 3, 1, false, Some(1)),
            pt("Cold Verse", 0.25, 0.4, 0.15, 0, 2, 0, false, Some(0)),
            pt("Motorik", 0.3, 0.55, 0.1, 1, 1, 0, false, Some(0)),
            pt("Tom Storm Bridge", 0.6, 0.85, 0.5, 3, 1, 2, false, Some(4)),
            pt("Wall of Noise", 0.8, 1.0, 0.7, 4, 4, 3, false, Some(4)),
        ],
    },
    Style {
        genre: "Arena Rock",
        drummer: "Oliver",
        tag: "Arena Rock Showman",
        blurb: "All energy and all flash. Busy sixteenth-note hats with open-hat barks, a snappy snare full of ghost notes, disco hats in the build-ups, and huge descending tom fills.",
        tempo: 138.0,
        swing: 0.0,
        swing16: false,
        kicks: ["x.......x.......", "x......xx.x.....", "x.x...x.x.x.....", "x..x..x.x.xx..x.", "x.xx.xx.x.xx.x.x"],
        snares: ["....X.......X...", "....X..g....X...", "....X..g.g..X..g", ".g..X..g.g..X.gX", ".g..X.gg.g..X.gX"],
        hats: ["X.x.X.x.X.x.X.x.", "XxxxXxxxXxxxXxxx", "x.o.x.o.x.o.x.o.", "XxxoXxxxXxxoXxxx", "XxoxXxoxXxoxXxox"],
        toms: ["T.t.M.m.F.f.F.f.", "F.FfT.MmF.FfT.Mm"],
        perc: PercKind::Cowbell,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 1.0,
        humanize: 0.45,
        hat_open: 0.15,
        kit: 0,
        big_snare: false,
        color: [204, 92, 70],
        presets: [
            pt("Hi-Hat Verse", 0.45, 0.5, 0.4, 1, 1, 1, false, Some(1)),
            pt("Stadium Chorus", 0.65, 0.95, 0.7, 2, 3, 4, false, Some(2)),
            pt("Disco Pre-Chorus", 0.55, 0.7, 0.6, 2, 2, 2, false, Some(1)),
            pt("Tom Cascade", 0.6, 0.75, 0.8, 1, 1, 2, false, Some(3)),
            pt("Showboat Bridge", 0.85, 0.9, 0.95, 3, 3, 3, false, Some(4)),
            pt("Everything Outro", 0.95, 1.0, 1.0, 4, 4, 4, true, Some(4)),
        ],
    },
    Style {
        genre: "Indie Rock",
        drummer: "Hollis",
        tag: "Lo-Fi Basement Indie",
        blurb: "Recorded-in-the-basement loose. Simple, swinging-on-the-edge beats, a bashed tambourine, and fills that nearly fall apart but never quite do. Two-minute songs, all hooks.",
        tempo: 126.0,
        swing: 0.0,
        swing16: false,
        kicks: ["x.......x.......", "x.......x.x.....", "x.x.....x.x.....", "x..x..x.x.......", "x.x..x..x.x..x.."],
        snares: ["....X.......X...", "....X.......X...", "....X.......X..x", "....X..x....X...", ".x..X.x.....X.xx"],
        hats: ["x.x.x.x.x.x.x.x.", "X.x.X.x.X.x.X.x.", "H.h.H.h.H.h.H.h.", "XxxxXxxxXxxxXxxx", "o.x.o.x.o.x.o.x."],
        toms: ["F.f.F.f.F.f.F.f.", "F.FfF.F.F.FfF.F."],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.45,
        humanize: 0.72,
        hat_open: 0.5,
        kit: 0,
        big_snare: false,
        color: [170, 150, 110],
        presets: [
            pt("Basement Verse", 0.3, 0.4, 0.3, 0, 0, 1, false, None),
            pt("Fuzz Chorus", 0.5, 0.85, 0.5, 2, 2, 3, false, None),
            pt("Two-Minute Anthem", 0.55, 0.9, 0.55, 1, 3, 4, true, None),
            pt("Tambourine Bridge", 0.35, 0.55, 0.3, 1, 1, 1, true, None),
            pt("Floor Tom Ramble", 0.45, 0.6, 0.5, 1, 0, 1, false, Some(3)),
            pt("Cassette Outro", 0.7, 1.0, 0.9, 4, 4, 4, true, Some(4)),
        ],
    },
    Style {
        genre: "Indie Rock",
        drummer: "Ezra",
        tag: "Math Rock & Midwest Emo",
        blurb: "Twisting and precise. Syncopated kicks that follow the guitar riff, accents in odd places, tom spirals, and huge cathartic swells. Great in 7/8 and 5/4.",
        tempo: 150.0,
        swing: 0.0,
        swing16: false,
        kicks: ["x.......x.......", "x.....x...x.....", "x..x....x.x..x..", "x.x..x...xx..x..", "xx..x.x..x.xx.x."],
        snares: ["....X.......X...", "....X.....X.....", "...X....X...X...", "..g.X..g..gX..g.", "g.X.g.XgX.g.X.gX"],
        hats: ["x.x.x.x.x.x.x.x.", "X.x.X.x.X.x.X.x.", "X.xxX.x.XxX.x.xX", "XxxxXxxxXxxxXxxx", "X.o.X.x.o.X.x.o."],
        toms: ["T.m.F.T.m.F.T.m.", "TtMmFfTtMmFfTtMm"],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.85,
        humanize: 0.35,
        hat_open: 0.3,
        kit: 0,
        big_snare: false,
        color: [96, 150, 190],
        presets: [
            pt("Twinkly Verse", 0.35, 0.4, 0.35, 0, 1, 1, false, None),
            pt("Big Emo Chorus", 0.6, 0.95, 0.6, 2, 3, 4, false, Some(2)),
            pt("Odd-Accent Riff", 0.65, 0.7, 0.5, 3, 2, 2, false, Some(1)),
            pt("Tom Spiral", 0.6, 0.75, 0.7, 2, 1, 2, false, Some(3)),
            pt("Math Breakdown", 0.85, 0.85, 0.8, 4, 4, 3, false, Some(4)),
            pt("Cathartic Outro", 0.9, 1.0, 1.0, 4, 3, 4, false, Some(4)),
        ],
    },
    Style {
        genre: "Rock",
        drummer: "Rufus",
        tag: "70s Blues-Rock Shuffle",
        blurb: "Big, heavy and swinging. A rolling triplet shuffle, a fat backbeat, cowbell when the riff calls for it, and long tom-thunder fills between the verses.",
        tempo: 108.0,
        swing: 0.55,
        swing16: false,
        kicks: ["x.......x.......", "x.....x.x.......", "x.....x.x.x.....", "x..x..x.x.....x.", "x.xx..x.x.xx..x."],
        snares: ["....X.......X...", "....X.......X...", "....X..g....X...", "..g.X..g..g.X...", "..g.X.gg..g.X.gX"],
        hats: ["x.x.x.x.x.x.x.x.", "X.x.X.x.X.x.X.x.", "H.h.H.h.H.h.H.h.", "X.o.X.o.X.o.X.o.", "o.o.o.o.o.o.o.o."],
        toms: ["F.f.F.fFF.f.F.f.", "F.FfM.MmF.FfT.Tt"],
        perc: PercKind::Cowbell,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.7,
        humanize: 0.5,
        hat_open: 0.5,
        kit: 0,
        big_snare: true,
        color: [186, 120, 90],
        presets: [
            pt("Shuffle Verse", 0.35, 0.5, 0.35, 0, 1, 1, false, None),
            pt("Big Riff Chorus", 0.6, 0.9, 0.6, 2, 3, 4, false, None),
            pt("Half-Time Blues", 0.3, 0.6, 0.4, 0, 2, 2, false, Some(1)),
            pt("Cowbell Boogie", 0.55, 0.75, 0.5, 2, 1, 2, true, None),
            pt("Tom Thunder Solo", 0.8, 0.9, 0.95, 3, 2, 3, false, Some(4)),
            pt("Jam Outro", 0.85, 1.0, 1.0, 4, 4, 4, true, Some(4)),
        ],
    },
    Style {
        genre: "Rock",
        drummer: "Wade",
        tag: "Surf & Garage Stomp",
        blurb: "Reverb-drenched and wild. Rumbling floor-tom surf beats, four-on-the-snare stomps, tambourine on everything, and frantic garage freakouts.",
        tempo: 160.0,
        swing: 0.0,
        swing16: false,
        kicks: ["x.......x.......", "x...x...x...x...", "x.x.x...x.x.x...", "x...x.x.x...x.x.", "x.x.x.x.x.x.x.x."],
        snares: ["....X.......X...", "X...X...X...X...", "....X..x....X..x", "..x.X.....x.X...", "x.x.X.x.x.x.X.x."],
        hats: ["x.x.x.x.x.x.x.x.", "X.x.X.x.X.x.X.x.", "XxxxXxxxXxxxXxxx", "x.o.x.o.x.o.x.o.", "o.o.o.o.o.o.o.o."],
        toms: ["F.f.F.fFF.f.F.fF", "FfFfTtTtFfFfMmMm"],
        perc: PercKind::Tambourine,
        perc_default: true,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.6,
        humanize: 0.55,
        hat_open: 0.4,
        kit: 0,
        big_snare: false,
        color: [80, 170, 170],
        presets: [
            pt("Surf Verse", 0.4, 0.55, 0.4, 0, 1, 1, true, Some(3)),
            pt("Tom Rumble Chorus", 0.6, 0.85, 0.6, 2, 2, 3, true, Some(4)),
            pt("Stomp Verse", 0.3, 0.6, 0.3, 1, 0, 1, true, None),
            pt("Go-Go Pre-Chorus", 0.55, 0.7, 0.5, 2, 3, 2, true, None),
            pt("Wipeout Bridge", 0.75, 0.9, 0.9, 3, 2, 3, false, Some(4)),
            pt("Garage Freakout", 0.9, 1.0, 1.0, 4, 4, 4, true, Some(4)),
        ],
    },
    Style {
        genre: "Stoner & Doom",
        drummer: "Clay",
        tag: "Desert Stoner Groove",
        blurb: "Slow, fuzzed-out and enormous. Half-time crawls, washy open hats and ride, floor-tom rituals, and heavy grooves that lock onto the riff and never let go.",
        tempo: 92.0,
        swing: 0.08,
        swing16: false,
        kicks: ["x...............", "x.......x.......", "x.....x.x.......", "x..x..x...x.....", "x.xx..x.x..x.x.."],
        snares: ["........X.......", "....X.......X...", "....X.......X...", "....X......gX...", "..g.X..g....X.gX"],
        hats: ["o...o...o...o...", "H.h.H.h.H.h.H.h.", "o.h.o.h.o.h.o.h.", "H.H.H.H.H.H.H.H.", "o.o.o.o.o.o.o.o."],
        toms: ["F.......F...F...", "F.F.FfF.F.FfF.Ff"],
        perc: PercKind::Tambourine,
        perc_default: false,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.6,
        humanize: 0.55,
        hat_open: 0.7,
        kit: 0,
        big_snare: true,
        color: [150, 110, 70],
        presets: [
            pt("Doom Crawl", 0.2, 0.6, 0.3, 0, 0, 2, false, None),
            pt("Fuzz Riff Groove", 0.5, 0.85, 0.5, 2, 2, 3, false, None),
            pt("Desert Highway", 0.45, 0.7, 0.4, 1, 1, 2, false, Some(1)),
            pt("Floor Tom Ritual", 0.4, 0.7, 0.4, 0, 0, 1, false, Some(3)),
            pt("Heavy Jam", 0.75, 0.95, 0.8, 3, 4, 4, false, Some(4)),
            pt("Stoned Outro", 0.85, 1.0, 1.0, 4, 4, 4, false, Some(2)),
        ],
    },
    Style {
        genre: "Alternative",
        drummer: "Nell",
        tag: "Baggy Britpop",
        blurb: "Swaggering and danceable. A shuffling sixteenth-note baggy groove with a shaker on top, open-hat lifts into the chorus, and big sing-along anthem beats.",
        tempo: 104.0,
        swing: 0.3,
        swing16: true,
        kicks: ["x.......x.......", "x......xx.......", "x..x...xx.x.....", "x..x..x.x..x....", "x.xx..xxx..x..x."],
        snares: ["....X.......X...", "....X.......X...", "....X..g....X.g.", "..g.X..g.g..X.g.", "g.g.X.gg.g.gX.gg"],
        hats: ["x.x.x.x.x.x.x.x.", "XxxxXxxxXxxxXxxx", "XxoxXxoxXxoxXxox", "x.o.x.o.x.o.x.o.", "XxxoXxxoXxxoXxxo"],
        toms: ["", ""],
        perc: PercKind::Shaker,
        perc_default: true,
        ride_default: false,
        clap_snare: false,
        soft_sidestick: false,
        fill_busy: 0.45,
        humanize: 0.45,
        hat_open: 0.45,
        kit: 0,
        big_snare: false,
        color: [200, 150, 180],
        presets: [
            pt("Baggy Verse", 0.45, 0.5, 0.3, 1, 1, 1, true, None),
            pt("Anthem Chorus", 0.55, 0.9, 0.55, 2, 3, 4, true, None),
            pt("Shaker Groove", 0.35, 0.45, 0.25, 1, 2, 0, true, None),
            pt("Indie Disco", 0.6, 0.75, 0.4, 2, 3, 2, true, None),
            pt("Big Britpop Bridge", 0.65, 0.85, 0.7, 3, 3, 3, false, Some(2)),
            pt("Sing-Along Outro", 0.8, 1.0, 0.9, 4, 4, 4, true, Some(2)),
        ],
    },
];

pub fn apply_preset(perf: &mut Perf, pr: &Preset) {
    perf.complexity = pr.x;
    perf.loudness = pr.y;
    perf.fills = pr.fills;
    perf.kick_snare.var = pr.ks;
    perf.hihat.var = pr.hat;
    perf.cymbals.var = pr.cym;
    perf.perc.on = pr.perc;
    if let Some(t) = pr.toms {
        perf.toms.on = true;
        perf.toms.var = t;
    }
}

pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03);
        r.next();
        r
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pm(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Section {
    pub name: String,
    pub bars: u32,
    pub perf: Perf,
    pub seed: u64,
    #[serde(default)]
    pub meter: Meter,
    /// Hits drawn in by hand in the pattern view (Logic Drummer style). They
    /// override what the drummer would play in that cell; the engine still
    /// adds the feel, timing and fine dynamics.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<HitEdit>,
    /// Bass onsets heard in each bar of this section ("Listen to a song"):
    /// bit s = step s. Used when `Perf::follow_rhythm` is on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub follow: Vec<u32>,
    /// For each heard bar, the steps where the song clearly wants a kick and
    /// the steps it clearly leaves empty (bit s = step s). When there, the
    /// kick is `beats::with_song` instead of `follow`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nudge: Vec<[u16; 2]>,
    /// Bars (0-based, within the section) where the heard song ends a
    /// phrase; the drummer's mid-section fills go there instead of every 4.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phrase_ends: Vec<u32>,
    /// How much louder or softer than the section each heard bar is (dB), and
    /// the beats where the band stops (bit b = beat b). With
    /// `Perf::follow_rhythm` the drummer swells and stops along.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub level: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rests: Vec<u8>,
}

/// The MIDI note each drum is sent on (index = `Piece::idx`).
pub type DrumMap = [u8; NPIECE];

/// General MIDI drum notes: what Logic's Drum Kit Designer / Drummer (GM mode),
/// Addictive Drums, EZdrummer and most drum plug-ins expect by default.
pub fn gm_map() -> DrumMap {
    let mut m = [0u8; NPIECE];
    for p in Piece::ALL {
        m[p.idx()] = p.note();
    }
    m
}

/// "C1 (36)": a note as DAWs that call note 60 "C3" (Logic, Cubase, Ableton) name it.
pub fn note_name(n: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{} ({n})", N[n as usize % 12], n as i32 / 12 - 2)
}

/// One hand-edited cell of the pattern view: bar (from 0 in its section), 16th
/// step, row of `PATTERN_ROWS`, and level (0 = nothing, 1 = soft, 2 = hard).
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct HitEdit {
    pub bar: u32,
    pub step: u8,
    pub row: u8,
    pub level: u8,
}

/// The rows of the pattern view, top to bottom, and the pieces each one shows.
pub const PATTERN_ROWS: [(&str, &[Piece]); 6] = [
    ("Cymbals", &[Piece::Crash, Piece::China, Piece::Splash, Piece::Ride, Piece::RideBell]),
    ("Hi-hat", &[Piece::HatClosed, Piece::HatOpen, Piece::HatHalf, Piece::HatPedal]),
    ("Toms", &[Piece::TomHigh, Piece::TomMid, Piece::TomFloor]),
    ("Snare", &[Piece::Snare, Piece::SideStick, Piece::Clap]),
    ("Kick", &[Piece::Kick]),
    ("Perc", &[Piece::Tambourine, Piece::Shaker, Piece::Cowbell, Piece::CongaHi, Piece::CongaLo]),
];

/// Velocity of a hand-drawn soft / hard hit before the engine's dynamics.
pub fn edit_vel(level: u8, loud_scale: f32) -> f32 {
    if level >= 2 { 112.0 * loud_scale.max(0.85) } else { 60.0 * loud_scale.max(0.85) }
}

/// Put the hand-drawn cells of one bar into its hits.
fn apply_edits(hits: &mut Vec<(u8, Piece, f32, i16)>, edits: &[HitEdit], bar: u32, n: usize, loud_scale: f32) {
    for e in edits.iter().filter(|e| e.bar == bar && (e.step as usize) < n) {
        let Some((_, pieces)) = PATTERN_ROWS.get(e.row as usize) else { continue };
        // play it on whatever the drummer uses in that row this bar (ride or
        // crash, closed or half-open hat...), the most common one
        let mut count = [0u32; NPIECE];
        for h in hits.iter().filter(|h| pieces.contains(&h.1) && h.1 != Piece::HatPedal) {
            count[h.1.idx()] += 1;
        }
        let piece = pieces
            .iter()
            .copied()
            .filter(|p| *p != Piece::HatPedal)
            .max_by_key(|p| (count[p.idx()], match *p {
                // otherwise the everyday choice for that row
                Piece::Crash | Piece::HatClosed | Piece::TomMid | Piece::Snare | Piece::Kick | Piece::Tambourine => 1,
                _ => 0,
            }))
            .unwrap_or(pieces[0]);
        hits.retain(|h| !(h.0 == e.step && pieces.contains(&h.1)));
        if e.level > 0 {
            hits.push((e.step, piece, edit_vel(e.level, loud_scale), 0));
        }
    }
}

/// Time signature of a section.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Meter {
    #[default]
    Four,
    Three,
    SixEight,
    // added in 0.7 (after the first three, so saved songs still load)
    Two,
    FiveFour,
    SevenFour,
    SevenEight,
    NineEight,
    TwelveEight,
}

impl Meter {
    pub const ALL: [Meter; 9] = [
        Meter::Four,
        Meter::Three,
        Meter::Two,
        Meter::FiveFour,
        Meter::SevenFour,
        Meter::SixEight,
        Meter::SevenEight,
        Meter::NineEight,
        Meter::TwelveEight,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Meter::Four => "4/4",
            Meter::Three => "3/4",
            Meter::SixEight => "6/8",
            Meter::Two => "2/4",
            Meter::FiveFour => "5/4",
            Meter::SevenFour => "7/4",
            Meter::SevenEight => "7/8",
            Meter::NineEight => "9/8",
            Meter::TwelveEight => "12/8",
        }
    }
    /// What the meter is for, shown when picking one.
    pub fn hint(self) -> &'static str {
        match self {
            Meter::Four => "Most rock, pop, funk and hip hop",
            Meter::Three => "Waltzes and 3/4 ballads",
            Meter::Two => "Marches, polka, fast two-beat country",
            Meter::FiveFour => "Odd-time: a 4/4 bar plus one beat",
            Meter::SevenFour => "Odd-time: a 4/4 bar plus a 3/4 bar",
            Meter::SixEight => "Two lilting pulses of three",
            Meter::SevenEight => "Odd-time, felt 2+2+3",
            Meter::NineEight => "Three lilting pulses of three",
            Meter::TwelveEight => "Slow blues, soul ballads, shuffles",
        }
    }
    /// 16th notes per bar.
    pub fn steps(self) -> usize {
        match self {
            Meter::Two => 8,
            Meter::Three | Meter::SixEight => 12,
            Meter::SevenEight => 14,
            Meter::Four => 16,
            Meter::NineEight => 18,
            Meter::FiveFour => 20,
            Meter::TwelveEight => 24,
            Meter::SevenFour => 28,
        }
    }
    pub fn bar_ticks(self) -> u32 {
        self.steps() as u32 * STEP
    }
    /// Counted in eighth notes (and felt in dotted quarters): 6/8, 9/8, 12/8.
    pub fn compound(self) -> bool {
        matches!(self, Meter::SixEight | Meter::NineEight | Meter::TwelveEight)
    }
    /// The bottom number is 8: the beat counter counts eighths.
    pub fn eighths(self) -> bool {
        self.compound() || self == Meter::SevenEight
    }
    /// 16ths per felt beat: a quarter note, or a dotted quarter in 6/8.
    pub fn group(self) -> usize {
        if self.compound() { 6 } else { 4 }
    }
    /// Where each felt beat starts (7/8's last beat is a long one: 2+2+3).
    pub fn pulses(self) -> Vec<usize> {
        if self == Meter::SevenEight {
            return vec![0, 4, 8];
        }
        (0..self.steps()).step_by(self.group()).collect()
    }
    /// Where the backbeat (snare) lands.
    pub fn backbeats(self) -> &'static [usize] {
        match self {
            Meter::Four => &[4, 12],
            Meter::Three => &[8],
            Meter::SixEight => &[6],
            Meter::Two => &[4],
            Meter::FiveFour => &[4, 12],
            Meter::SevenFour => &[4, 12, 24],
            Meter::SevenEight => &[4, 12],
            Meter::NineEight => &[6],
            Meter::TwelveEight => &[6, 18],
        }
    }
    /// Steps a count-in click lands on: every beat, every eighth in 6/8 and
    /// 7/8, the dotted-quarter pulses in the longer compound bars.
    pub fn clicks(self) -> Vec<usize> {
        match self {
            Meter::SixEight | Meter::SevenEight => (0..self.steps()).step_by(2).collect(),
            _ => self.pulses(),
        }
    }
    /// MIDI time-signature numerator and denominator power of two.
    pub fn midi(self) -> (u8, u8) {
        match self {
            Meter::Four => (4, 2),
            Meter::Three => (3, 2),
            Meter::SixEight => (6, 3),
            Meter::Two => (2, 2),
            Meter::FiveFour => (5, 2),
            Meter::SevenFour => (7, 2),
            Meter::SevenEight => (7, 3),
            Meter::NineEight => (9, 3),
            Meter::TwelveEight => (12, 3),
        }
    }
    /// MIDI clocks per metronome click: a quarter, or a dotted quarter.
    pub fn midi_click(self) -> u8 {
        if self.compound() { 36 } else { 24 }
    }
}

/// A pattern string of `n` steps with these letters at these steps.
fn pat(n: usize, hits: &[(usize, u8)]) -> String {
    let mut v = vec![b'.'; n];
    for &(i, c) in hits {
        if i < n {
            v[i] = c;
        }
    }
    String::from_utf8(v).unwrap()
}

/// Kick, snare and hi-hat patterns for one bar in this meter. 4/4 uses the
/// drummer's own patterns; 3/4 and 6/8 are adapted from them.
fn meter_patterns(style: &Style, meter: Meter, ki: usize, kv: usize, hi: usize) -> (String, String, String) {
    match meter {
        Meter::Four => (style.kicks[kv].to_string(), style.snares[ki].to_string(), style.hats[hi].to_string()),
        Meter::Three => {
            // the first two beats of their groove, then a backbeat on 3
            let waltz = matches!(style.genre, "Country" | "Jazz" | "Songwriter" | "Reggae");
            let k4 = style.kicks[kv].as_bytes();
            let s4 = style.snares[ki].as_bytes();
            let mut k: Vec<u8> = k4[..8].to_vec();
            k.extend_from_slice(b"....");
            if ki >= 3 && k4[10] != b'.' {
                k[10] = b'x';
            }
            let mut sn: Vec<u8> = vec![b'.'; 12];
            for i in 0..12 {
                if s4[i] == b'g' && i != 4 && i != 8 {
                    sn[i] = b'g';
                }
            }
            sn[8] = b'X';
            if waltz {
                sn[4] = b'x';
                k[4] = b'.';
            } else {
                sn[4] = if s4[4] == b'X' && ki >= 2 { b'g' } else { sn[4] };
            }
            let h = style.hats[hi][..12].to_string();
            (String::from_utf8(k).unwrap(), String::from_utf8(sn).unwrap(), h)
        }
        Meter::SixEight => {
            // two dotted-quarter pulses: kick on 1, snare on 4
            let k = ["x...........", "x.........x.", "x...x.......", "x...x.....x.", "x.x.x.....x."][kv.min(4)];
            let sn = ["......X.....", "......X.....", "......X...g.", "..g...X...g.", "..g...X.g.g."][ki.min(4)];
            let h = ["X.x.x.X.x.x.", "X.x.x.X.x.x.", "X.x.x.X.x.o.", "X.xxx.X.xxx.", "XxxxxxXxxxxo"][hi.min(4)];
            (k.into(), sn.into(), h.into())
        }
        Meter::Two => {
            // the first half of their 4/4 groove: kick on 1, snare on 2
            let (k, sn, h) = meter_patterns(style, Meter::Four, ki, kv, hi);
            (k[..8].to_string(), sn[..8].to_string(), h[..8].to_string())
        }
        Meter::FiveFour => {
            // their 4/4 bar, then a fifth beat: a kick (busier players add a
            // pickup into the next bar) and the hats keep going
            let (k, sn, h) = meter_patterns(style, Meter::Four, ki, kv, hi);
            let k5 = ["....", "x...", "x...", "x.x.", "x.xx"][kv.min(4)];
            let s5 = ["....", "....", "..g.", "..g.", ".g.g"][ki.min(4)];
            (k + k5, sn + s5, h.clone() + &h[..4])
        }
        Meter::SevenFour => {
            // a 4/4 bar and a 3/4 bar back to back
            let (k4, s4, h4) = meter_patterns(style, Meter::Four, ki, kv, hi);
            let (k3, s3, h3) = meter_patterns(style, Meter::Three, ki, kv, hi);
            (k4 + &k3, s4 + &s3, h4 + &h3)
        }
        Meter::SevenEight => {
            // 2+2+3: kick on the first and third pulse, snare on the second
            // and on the last eighth of the long pulse
            let k = [
                pat(14, &[(0, b'x'), (8, b'x')]),
                pat(14, &[(0, b'x'), (8, b'x'), (10, b'x')]),
                pat(14, &[(0, b'x'), (6, b'x'), (8, b'x')]),
                pat(14, &[(0, b'x'), (2, b'x'), (8, b'x'), (10, b'x')]),
                pat(14, &[(0, b'x'), (2, b'x'), (6, b'x'), (8, b'x'), (10, b'x')]),
            ][kv.min(4)]
            .clone();
            let mut sn = vec![(4, b'X'), (12, b'X')];
            if ki >= 2 {
                sn.push((7, b'g'));
            }
            if ki >= 3 {
                sn.extend([(2, b'g'), (10, b'g')]);
            }
            let h = match hi {
                0 | 1 => pat(14, &[(0, b'X'), (2, b'x'), (4, b'X'), (6, b'x'), (8, b'X'), (10, b'x'), (12, b'x')]),
                2 => pat(14, &[(0, b'X'), (2, b'x'), (4, b'X'), (6, b'x'), (8, b'X'), (10, b'x'), (12, b'o')]),
                _ => (0..14).map(|i| if [0, 4, 8].contains(&i) { 'X' } else { 'x' }).collect(),
            };
            (k, pat(14, &sn), h)
        }
        Meter::NineEight => {
            // three dotted-quarter pulses: kick, snare, kick
            let mut k = vec![(0, b'x'), (12, b'x')];
            if kv >= 2 {
                k.push((16, b'x'));
            }
            if kv >= 3 {
                k.push((4, b'x'));
            }
            let mut sn = vec![(6, b'X')];
            if ki >= 2 {
                sn.push((10, b'g'));
            }
            if ki >= 3 {
                sn.extend([(2, b'g'), (16, b'g')]);
            }
            let h: String = (0..18)
                .map(|i| match (i % 6, hi) {
                    (0, _) => 'X',
                    (_, 4) => 'x',
                    (o, 3) if o % 2 == 0 || o == 3 => 'x',
                    (o, _) if o % 2 == 0 => 'x',
                    _ => '.',
                })
                .collect();
            (pat(18, &k), pat(18, &sn), h)
        }
        Meter::TwelveEight => {
            // four dotted-quarter pulses, the backbeat on 2 and 4: their 6/8
            // groove twice, the second time with a pickup into the next bar
            let (k, sn, h) = meter_patterns(style, Meter::SixEight, ki, kv, hi);
            let mut k2 = k.clone().into_bytes();
            if kv >= 1 {
                k2[10] = b'x';
            }
            (k.clone() + std::str::from_utf8(&k2).unwrap(), sn.clone() + &sn, h.clone() + &h)
        }
    }
}

fn ch(pat: &str, i: usize) -> u8 {
    let b = pat.as_bytes();
    b[i % b.len()]
}

fn base_vel(c: u8) -> f32 {
    match c {
        b'X' => 116.0,
        b'x' | b'o' => 92.0,
        b'H' => 112.0,
        b'h' => 86.0,
        b'g' => 44.0,
        _ => 0.0,
    }
}

struct Bar<'a> {
    out: &'a mut Vec<(u8, Piece, f32, i16)>, // step, piece, velocity, tick offset
}
impl Bar<'_> {
    fn hit(&mut self, step: usize, piece: Piece, vel: f32) {
        self.hit_off(step, piece, vel, 0);
    }
    fn hit_off(&mut self, step: usize, piece: Piece, vel: f32, off: i16) {
        if vel > 0.0 {
            self.out.push((step as u8, piece, vel, off));
        }
    }
    /// A flam: a soft grace stroke just before the main one.
    fn flam(&mut self, step: usize, piece: Piece, vel: f32) {
        self.hit_off(step, piece, vel * 0.32, -26);
        self.hit(step, piece, vel);
    }
}

fn vary(var: u8, complexity: f32) -> usize {
    let shift = ((complexity - 0.5) * 2.2).round() as i32;
    (var as i32 + shift).clamp(0, 4) as usize
}

fn feel_pattern(pat: &str, feel: TimeFeel, bar: u32, step: usize) -> u8 {
    let n = pat.len();
    match feel {
        TimeFeel::Normal | TimeFeel::Auto => ch(pat, step),
        TimeFeel::Double => ch(pat, step * 2),
        TimeFeel::Half => {
            if step % 2 == 1 {
                b'.'
            } else {
                ch(pat, (step + n * (bar as usize % 2)) / 2)
            }
        }
    }
}

/// One bar's groove (no fill). `fill_from` = step where a fill takes over.
/// `follow`: the heard bass onsets for this bar, which the kick plays instead
/// of the drummer's own kick pattern.
#[allow(clippy::too_many_arguments)]
fn groove_bar(style: &Style, perf: &Perf, meter: Meter, rng: &mut Rng, bar: u32, fill_from: usize, follow: Option<u32>, b: &mut Bar) {
    let n = meter.steps();
    let bb = meter.backbeats();
    let cx = perf.complexity;
    let loud = perf.loudness;
    let loud_scale = 0.5 + 0.55 * loud;

    // Kick & snare
    if perf.kick_snare.on {
        let ki = vary(perf.kick_snare.var, cx);
        // Real drummers rarely play the same bar twice: odd bars borrow a
        // neighbouring kick figure, more often the more restless they are.
        // Two-bar beats already do, so those borrow less.
        let borrow = if perf.new_hands() && meter == Meter::Four { 0.35 } else { 0.8 };
        let kv = if bar % 2 == 1 && rng.chance(perf.variation * borrow) {
            if ki < 4 && (ki == 0 || rng.chance(0.5)) { ki + 1 } else { ki - 1 }
        } else {
            ki
        };
        let hv = (perf.hihat.var as usize + if cx > 0.8 { 1 } else { 0 }).min(4);
        let (kick, snare) = if perf.new_hands() && meter == Meter::Four {
            // two bars asked and answered; in half time each takes two bars
            let half = if perf.feel == TimeFeel::Half { bar / 2 } else { bar } % 2;
            beats::bar(style, ki, kv, half as usize)
        } else {
            let (kick, snare, _) = meter_patterns(style, meter, ki, kv, hv);
            (kick, snare)
        };
        let (kick, snare) = (kick.as_str(), snare.as_str());
        // end-of-phrase pickup into the next bar
        if follow.is_none() && fill_from == n && bar % 4 == 3 && rng.chance(perf.variation * (0.3 + 0.5 * loud)) {
            if rng.chance(0.5) {
                b.hit(n - 1, Piece::Kick, 92.0 * loud_scale);
            } else {
                b.hit(n - 2, Piece::Snare, 70.0 * loud_scale);
                b.hit(n - 1, Piece::Snare, 84.0 * loud_scale);
            }
        }
        let use_stick = style.soft_sidestick && loud < 0.3;
        for s in 0..n {
            let k = match follow {
                // the bass's rhythm is in real steps, whatever the feel
                Some(mask) if mask >> s & 1 == 1 => if s == 0 { b'X' } else { b'x' },
                Some(_) => b'.',
                None => feel_pattern(kick, perf.feel, bar, s),
            };
            let sn = if perf.feel == TimeFeel::Half {
                // half time: one backbeat on 3
                if s == n / 2 { b'X' } else if ch(snare, s) == b'g' { b'g' } else { b'.' }
            } else {
                feel_pattern(snare, perf.feel, bar, s)
            };
            if s > fill_from {
                if k != b'.' && s % 4 == 0 {
                    b.hit(s, Piece::Kick, 90.0 * loud_scale);
                }
                continue;
            }
            if k != b'.' {
                b.hit(s, Piece::Kick, (base_vel(k).max(96.0)) * loud_scale);
            } else if follow.is_none() && s % 4 != 0 && sn == b'.' && rng.chance(cx * cx * 0.18) {
                b.hit(s, Piece::Kick, 70.0 * loud_scale);
            }
            match sn {
                b'X' | b'x' => {
                    let v = base_vel(sn) * loud_scale;
                    if use_stick {
                        b.hit(s, Piece::SideStick, v);
                    } else if style.clap_snare {
                        b.hit(s, Piece::Clap, v);
                        if loud > 0.6 {
                            b.hit(s, Piece::Snare, v * 0.7);
                        }
                    } else {
                        b.hit(s, Piece::Snare, v);
                    }
                }
                b'g' => {
                    if rng.chance(0.35 + perf.ghost * 0.65) && !use_stick {
                        b.hit(s, Piece::Snare, 38.0 + 16.0 * perf.ghost);
                    }
                }
                _ => {
                    // ghost notes cluster around the backbeat: the 16th just
                    // before it is the favourite spot, then the "a" before 1 and 3
                    let w = if meter != Meter::Four {
                        if bb.iter().any(|&x| s + 1 == x || s == x + 2) { 0.9 } else if s % 2 == 1 { 0.4 } else { 0.15 }
                    } else {
                        match s {
                            3 | 11 => 1.0,
                            7 | 15 => 0.8,
                            9 => 0.6,
                            6 | 14 => 0.45,
                            5 | 13 => 0.25,
                            _ => 0.1,
                        }
                    };
                    if !use_stick && !style.clap_snare && k == b'.' && rng.chance(perf.ghost * cx * 0.4 * w) {
                        b.hit(s, Piece::Snare, 34.0 + 16.0 * perf.ghost + rng.pm() * 5.0);
                    }
                }
            }
        }
    }

    // Time keeping: hi-hat, or ride when the hi-hat is off
    let stop = fill_from;
    if perf.hihat.on {
        let hi = (perf.hihat.var as usize + if cx > 0.8 { 1 } else { 0 }).min(4);
        let (_, _, pat) = meter_patterns(style, meter, 0, 0, hi);
        let pat = pat.as_str();
        // big loud choruses: grunge and punk drummers ride the crash instead of the hats
        let crash_ride = perf.cymbals.on && loud > 0.82 && perf.cymbals.var >= 2 && (style.big_snare || style.genre == "Punk");
        // the end of a two-bar phrase gets an open-hat "bark" on the last off-beat
        let bark = bar % 2 == 1 && perf.hat_open > 0.2 && rng.chance(perf.variation * 0.7);
        let mut was_open = false;
        for s in 0..stop.min(n) {
            let c = feel_pattern(pat, if perf.feel == TimeFeel::Half { TimeFeel::Normal } else { perf.feel }, bar, s);
            let mut v = base_vel(c) * loud_scale * 0.85;
            if v <= 0.0 {
                continue;
            }
            v += rng.pm() * 6.0 * perf.humanize;
            if crash_ride {
                if s % 2 == 0 {
                    b.hit(s, Piece::Crash, if s % 4 == 0 { v * 0.95 } else { v * 0.7 });
                }
                continue;
            }
            if bark && s == n - 2 && s % 2 == 0 {
                b.hit(s, Piece::HatOpen, v * 1.05);
                was_open = true;
                continue;
            }
            if was_open {
                // the foot closes the hat: a soft "chick" under the next stroke
                b.hit(s, Piece::HatPedal, 46.0 + 14.0 * loud);
                was_open = false;
            }
            if perf.new_hands() {
                let who = style.drummer.bytes().fold(0x0f007u64, |h, c| h.wrapping_mul(31).wrapping_add(c as u64));
                let piece = hands::hat(style, perf, meter, who, bar, s, c);
                was_open = piece == Piece::HatOpen;
                b.hit(s, piece, v);
                continue;
            }
            let hat_open = (perf.hat_open + (loud - 0.6).max(0.0) * 0.8).min(1.0);
            // The foot on the pedal never holds perfectly still: it eases looser
            // and tighter over a few beats and sinks a little into the
            // downbeats, so the hats open and close by degrees, not like a switch.
            let foot_seed = style.drummer.bytes().fold(0x0f007u64, |h, c| h.wrapping_mul(31).wrapping_add(c as u64));
            let foot = (hat_open
                + 0.22 * perf.humanize.max(0.3) * smooth(foot_seed, (bar as usize * n + s) as f32, 7.0)
                + if s % 4 == 0 { 0.06 * loud } else { 0.0 })
            .clamp(0.0, 1.0);
            let open_wanted = c == b'o' && rng.chance(0.25 + hat_open * 0.75);
            let washy = loud > 0.8 && hat_open > 0.6 && s % 2 == 0 && rng.chance(0.2 + 0.4 * (loud - 0.8) / 0.2);
            if c == b'H' || c == b'h' {
                // loose, washy half-open hats; tighten them when the hat slider is closed
                if foot < 0.15 {
                    b.hit(s, Piece::HatClosed, v);
                } else if foot > 0.85 && c == b'H' && rng.chance(0.3) {
                    b.hit(s, Piece::HatOpen, v);
                } else {
                    b.hit(s, Piece::HatHalf, v);
                }
            } else if washy && style.big_snare {
                b.hit(s, Piece::HatHalf, v);
            } else if open_wanted || washy {
                b.hit(s, Piece::HatOpen, v);
                was_open = !washy;
            } else if foot > 0.75 && s % 4 == 0 && rng.chance((foot - 0.75) * 2.4) {
                // foot right off the pedal: big washy strokes on the beat
                b.hit(s, Piece::HatOpen, v * 0.95);
            } else if rng.chance(((foot - 0.12) / 0.5).clamp(0.0, 1.0)) {
                // the foot has eased off: a looser, sizzling stroke. The whole
                // slider range counts: a quarter of the way already loosens a few.
                b.hit(s, Piece::HatHalf, v * 0.95);
            } else {
                b.hit(s, Piece::HatClosed, v);
            }
            // hip-hop style rolls at high complexity
            if hi == 4 && style.genre == "Hip Hop" && s % 4 == 3 && rng.chance(0.5) {
                b.hit(s, Piece::HatClosed, v * 0.6); // doubled = 32nd feel via swing offset
            }
        }
        if loud < 0.35 && !perf.cymbals.on {
            for &s in bb {
                if s < stop {
                    b.hit(s, Piece::HatPedal, 60.0);
                }
            }
        }
    } else if perf.cymbals.on {
        let v = perf.cymbals.var;
        for s in 0..stop.min(n) {
            let on = match v {
                0 => s % 8 == 0,
                1 => s % 4 == 0,
                2 => s % 2 == 0,
                3 => s % 2 == 0 || (s % 4 == 3 && style.swing > 0.2),
                _ => s % 2 == 0 || s % 4 == 3,
            };
            if on {
                let acc = if s % 4 == 0 { 100.0 } else { 78.0 };
                if v >= 4 && loud > 0.75 && s % 4 == 0 {
                    b.hit(s, Piece::Crash, acc * loud_scale * 0.8);
                } else if cx > 0.75 && s % 4 == 0 && rng.chance(0.4) {
                    b.hit(s, Piece::RideBell, acc * loud_scale * 0.85);
                } else {
                    b.hit(s, Piece::Ride, acc * loud_scale);
                }
            }
        }
        if loud > 0.3 {
            for &s in bb {
                if s < stop {
                    b.hit(s, Piece::HatPedal, 55.0 + 20.0 * loud);
                }
            }
        }
    }

    // Accent crashes inside the section
    // loud sections crash every bar or two, like a drummer leaning into a chorus
    let cv = perf.cymbals.var;
    let every = if loud > 0.8 {
        if cv >= 2 { 1 } else { 2 }
    } else if loud > 0.65 {
        if cv >= 1 { 2 } else { 4 }
    } else if cv >= 4 {
        2
    } else if cv >= 3 {
        4
    } else {
        0
    };
    if perf.cymbals.on && perf.hihat.on && every > 0 && bar.is_multiple_of(every) && bar > 0 && fill_from > 0 {
        // heavy drummers swap some accents onto a trashy china
        let cym = if china_style(style) && cv >= 3 && rng.chance(0.4) { Piece::China } else { Piece::Crash };
        b.hit(0, cym, (96.0 + rng.pm() * 6.0) * loud_scale);
        if perf.kick_snare.on {
            b.hit(0, Piece::Kick, 100.0 * loud_scale);
        }
    }

    // Toms groove (higher settings)
    let own_toms = if perf.toms.on && perf.toms.var >= 3 { style.toms[(perf.toms.var as usize - 3).min(1)] } else { "" };
    if !own_toms.is_empty() {
        for s in 0..stop.min(n) {
            let c = ch(own_toms, s);
            let piece = match c.to_ascii_lowercase() {
                b'f' => Piece::TomFloor,
                b'm' => Piece::TomMid,
                b't' => Piece::TomHigh,
                _ => continue,
            };
            let v = if c.is_ascii_uppercase() { 104.0 } else { 78.0 };
            b.hit(s, piece, (v + rng.pm() * 5.0) * loud_scale);
        }
    } else if perf.toms.on && perf.toms.var >= 3 {
        for s in 0..stop.min(n) {
            let on = if perf.toms.var == 3 { s % 4 == 2 } else { s % 2 == 0 && s % 4 != 0 };
            if on && rng.chance(0.4 + cx * 0.5) {
                b.hit(s, Piece::TomFloor, 80.0 * loud_scale);
            }
        }
    } else if perf.toms.on && perf.toms.var == 2 && loud > 0.75 {
        for s in [0usize, n / 2] {
            if s < stop {
                b.hit(s, Piece::TomFloor, 85.0 * loud_scale);
            }
        }
    }

    // Percussion
    if perf.perc.on {
        let pv = perf.perc.var;
        let back = |s: usize| bb.contains(&s);
        for s in 0..n {
            match perf.perc_kind {
                PercKind::Tambourine => {
                    let on = match pv {
                        0 => back(s),
                        1 => s % 4 == 0 || back(s),
                        2 => s % 2 == 0,
                        3 => s % 2 == 0 || (s % 4 == 3 && rng.chance(0.5)),
                        _ => true,
                    };
                    if on {
                        let acc = if back(s) { 100.0 } else if s % 2 == 0 { 72.0 } else { 48.0 };
                        b.hit(s, Piece::Tambourine, acc * loud_scale);
                    }
                }
                PercKind::Shaker => {
                    let on = match pv {
                        0 => s % 4 == 2,
                        1 | 2 => s % 2 == 0,
                        _ => true,
                    };
                    if on {
                        let acc = if s % 4 == 2 { 90.0 } else if s % 2 == 0 { 70.0 } else { 50.0 };
                        b.hit(s, Piece::Shaker, acc * loud_scale);
                    }
                }
                PercKind::Clap => {
                    let on = match pv {
                        0 | 1 => back(s),
                        2 => back(s) || s == n - 1,
                        _ => back(s) || s == n - 1 || s == n / 2 - 1,
                    };
                    if on {
                        b.hit(s, Piece::Clap, 95.0 * loud_scale);
                    }
                }
                PercKind::Cowbell => {
                    let on = match pv {
                        0 => s % 8 == 0,
                        1 => s % 4 == 0,
                        2 => s % 2 == 0,
                        _ => s % 2 == 0 || s == 3 || s == 11,
                    };
                    if on {
                        b.hit(s, Piece::Cowbell, if s % 4 == 0 { 96.0 } else { 70.0 } * loud_scale);
                    }
                }
                PercKind::Congas => {
                    // tumbao-like
                    let pat_hi = ["......x.......x.", "...x..x....x..x.", "..xx..x...xx..x.", "x.xx.xx.x.xx.xx.", "xxxx.xxxxxxx.xxx"][pv.min(4) as usize];
                    let pat_lo = "..............x.";
                    if ch(pat_hi, s) != b'.' {
                        b.hit(s, Piece::CongaHi, if s % 4 == 2 { 98.0 } else { 70.0 } * loud_scale);
                    }
                    if ch(pat_lo, s) != b'.' || (pv >= 3 && s == 7) {
                        b.hit(s, Piece::CongaLo, 96.0 * loud_scale);
                    }
                }
            }
        }
    }
}

/// Rhythm cells a drummer builds fills from, one beat (four 16ths) each,
/// and their 6/8 versions (one dotted quarter, six 16ths).
const CELLS: [[bool; 4]; 6] = [
    [true, false, false, false], // quarter
    [true, false, true, false],  // 8ths
    [true, false, false, true],  // dotted
    [true, false, true, true],   // gallop
    [true, true, false, true],   // reverse gallop
    [true, true, true, true],    // 16ths
];
const CELLS6: [[bool; 6]; 6] = [
    [true, false, false, false, false, false],
    [true, false, true, false, true, false],
    [true, false, false, false, true, false],
    [true, false, true, false, true, true],
    [true, true, true, false, true, false],
    [true, true, true, true, true, true],
];

/// A fill from step `from` to the end of the bar, played the way drummers
/// phrase them: one rhythm cell per beat, travelling down the kit (snare,
/// high, mid, floor tom), accents on the beat. `trend` is how much louder
/// (+) or softer (-) the next section is: fills into a bigger section build
/// hard, fills back down into a quiet one ease off.
fn fill_bar(style: &Style, perf: &Perf, meter: Meter, rng: &mut Rng, from: usize, trend: f32, b: &mut Bar) {
    let n = meter.steps();
    let g = meter.group();
    let cx = perf.complexity;
    let loud = perf.loudness;
    let loud_scale = 0.55 + 0.5 * loud;
    let use_toms = perf.toms.on && perf.toms.var > 0;
    let heavy = style.big_snare && loud > 0.7;
    let build = trend > 0.15;
    let release = trend < -0.15;
    let beats = (n - from).div_ceil(g).max(1);
    // where the fill travels: snare first, then down the toms across the whole fill
    let kit = [Piece::Snare, Piece::TomHigh, Piece::TomMid, Piece::TomFloor];
    let start_at = if !use_toms { 0 } else if rng.chance(0.3) { 1 } else { 0 };
    let drum_at = |pos: f32| -> Piece {
        if !use_toms {
            Piece::Snare
        } else {
            kit[(start_at + (pos * (4 - start_at) as f32) as usize).min(3)]
        }
    };
    // busier players and busier settings reach for denser cells
    let fc = perf.fill_complexity - 0.5;
    let mut busy = (0.25 + 0.55 * cx + 0.3 * style.fill_busy + 0.8 * fc).clamp(0.0, 1.0);
    if build {
        busy = (busy + 0.25).min(1.0);
    }
    if release {
        busy *= 0.6;
    }
    let leave_space = !build && rng.chance(0.25 + 0.2 * (1.0 - cx));
    for bi in 0..beats {
        let beat_start = from - from % g + bi * g;
        let pick = if heavy && !build {
            // big grunge fills: straight, pounding 8ths or quarters
            if rng.chance(0.65) { 1 } else { 0 }
        } else {
            let r = (busy * 5.0 + rng.pm() * 1.4).round().clamp(0.0, 5.0) as usize;
            // the last beat builds: never sparser than the one before
            if bi + 1 == beats { if build { r.max(3) } else { r.max(1) } } else { r }
        };
        let cell: Vec<bool> = if g == 6 { CELLS6[pick].to_vec() } else { CELLS[pick].to_vec() };
        for (j, on) in cell.iter().enumerate() {
            let s = beat_start + j;
            if !(*on || s == from) || s < from || s >= n {
                continue;
            }
            if leave_space && s == n - 1 && beats > 1 {
                continue; // a breath before the crash
            }
            let pos = (s - from) as f32 / (n - from).max(1) as f32;
            let accent = if j == 0 { 1.0 } else { 0.84 };
            // crescendo into a bigger section, ease off into a smaller one
            let shape = if build {
                62.0 + 58.0 * pos
            } else if release {
                98.0 - 22.0 * pos
            } else {
                78.0 + 36.0 * pos
            };
            let v = shape * accent * loud_scale;
            let piece = drum_at(pos);
            if j == 0 && rng.chance((0.12 + 0.35 * cx * style.fill_busy + 0.3 * fc).max(0.0)) {
                b.flam(s, piece, v);
            } else {
                b.hit(s, piece, v);
            }
            if heavy && piece == Piece::Snare && perf.toms.on && rng.chance(0.5) {
                b.hit(s, Piece::TomFloor, v * 0.9); // snare and floor tom together
            }
            if j == 0 || (heavy && j == g / 2) || (build && pos > 0.5 && j % 2 == 0) {
                b.hit(s, Piece::Kick, (82.0 + 20.0 * pos) * loud_scale);
            }
        }
    }
    if perf.hihat.on && from > 0 && from.is_multiple_of(g) {
        b.hit(from, Piece::HatPedal, 50.0);
    }
}

/// Merge doubled hits: two parts of the engine (the groove, a fill, a section
/// crash) may ask for the same drum on the same 16th. A drummer plays it once,
/// so keep the loudest. Flam grace notes (negative offset) are kept.
fn dedupe(hits: &mut Vec<(u8, Piece, f32, i16)>) {
    hits.sort_by(|a, b| (a.0, a.1.idx(), a.3 < 0, a.3.max(0)).cmp(&(b.0, b.1.idx(), b.3 < 0, b.3.max(0))).then(b.2.partial_cmp(&a.2).unwrap()));
    hits.dedup_by(|later, first| later.0 == first.0 && later.1 == first.1 && (later.3 == first.3 || later.3 < 0 && first.3 < 0));
}

/// Deterministic hash of an integer to -1..1.
fn hash_pm(seed: u64, i: i64) -> f32 {
    let mut x = seed ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^= x >> 33;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// Smooth noise over time (in 16th steps): a knot every `period` steps,
/// eased in between. A drummer's timing and touch drift like this; they
/// don't jump around at random from note to note.
fn smooth(seed: u64, pos: f32, period: f32) -> f32 {
    let x = pos / period;
    let i = x.floor();
    let f = x - i;
    let f = f * f * (3.0 - 2.0 * f);
    let a = hash_pm(seed, i as i64);
    let b = hash_pm(seed, i as i64 + 1);
    a + (b - a) * f
}

/// Drummers who reach for a china cymbal on big accents.
fn china_style(style: &Style) -> bool {
    matches!(style.genre, "Grunge" | "Punk" | "Post-Punk" | "Alternative" | "Arena Rock") || (style.genre == "Rock" && style.big_snare)
}

/// Which hand a piece needs (None = a foot, or an overdubbed percussion part).
#[path = "pocket.rs"]
mod pocket;
#[path = "natural.rs"]
mod natural;
#[path = "hands.rs"]
mod hands;
#[path = "library.rs"]
pub mod library;
#[path = "beats.rs"]
mod beats;

fn pocket_for(genre: &str) -> &'static pocket::Pocket {
    pocket::POCKETS.iter().find(|p| p.genre == genre).unwrap_or(&pocket::POCKETS[0])
}

/// Which measured limb a piece is played like.
fn pocket_group(p: Piece) -> Option<usize> {
    Some(match p {
        Piece::Kick => 0,
        Piece::Snare | Piece::SideStick | Piece::Clap => 1,
        Piece::HatClosed | Piece::HatOpen | Piece::HatHalf | Piece::HatPedal => 2,
        Piece::Ride | Piece::RideBell => 3,
        Piece::TomHigh | Piece::TomMid | Piece::TomFloor => 4,
        Piece::Crash | Piece::China | Piece::Splash => 5,
        _ => return None,
    })
}

/// The 16th of a 4/4 bar whose measured pocket a step uses. Other meters
/// borrow beat two's subdivisions (a backbeat with its "e & a").
fn pocket_pos(meter: Meter, s: usize) -> usize {
    match meter {
        // bars built from 4/4 bars keep the 4/4 pocket
        Meter::Four | Meter::Two | Meter::FiveFour | Meter::SevenFour => s % 16,
        _ if s % 4 == 0 => if s == 0 { 0 } else { 4 },
        _ => 4 + s % 4,
    }
}

fn hand(p: Piece) -> Option<u8> {
    Some(match p {
        Piece::Crash | Piece::China | Piece::Splash => 0,
        Piece::Snare | Piece::SideStick => 1,
        Piece::TomHigh | Piece::TomMid | Piece::TomFloor => 2,
        Piece::Ride | Piece::RideBell => 3,
        Piece::HatClosed | Piece::HatOpen | Piece::HatHalf => 4,
        _ => return None,
    })
}

/// A drummer has two hands: when a bar asks for more than two drums or
/// cymbals at once, keep the two that matter most (crash, then snare, toms,
/// ride, hi-hat). A crash on the downbeat takes the hi-hat hand's place.
fn two_hands(hits: &mut Vec<(u8, Piece, f32, i16)>) {
    let steps: Vec<u8> = {
        let mut v: Vec<u8> = hits.iter().map(|h| h.0).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    for st in steps {
        // the crash is struck with the hand that was keeping time
        if hits.iter().any(|h| h.0 == st && matches!(h.1, Piece::Crash | Piece::China | Piece::Splash)) {
            hits.retain(|h| h.0 != st || !matches!(h.1, Piece::HatClosed | Piece::HatOpen | Piece::HatHalf | Piece::Ride | Piece::RideBell));
        }
        let mut ranks: Vec<u8> = hits.iter().filter(|h| h.0 == st && h.3 >= 0).filter_map(|h| hand(h.1)).collect();
        ranks.sort_unstable();
        ranks.dedup();
        if ranks.len() > 2 {
            let keep = [ranks[0], ranks[1]];
            hits.retain(|h| h.0 != st || hand(h.1).map(|r| keep.contains(&r)).unwrap_or(true));
        }
    }
}

/// Render the whole song (all sections) into time-sorted notes.
/// A kick and snare figure found by `find_grooves`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrooveMatch {
    pub style: usize,
    /// Index into the style's `kicks`/`snares` (the Kick & Snare pattern).
    pub pattern: usize,
    /// 0..=1, how closely it matches what was drawn.
    pub score: f32,
}

/// Search every drummer's 4/4 kick and snare patterns for the one closest to
/// a drawn 16th-note bar (like Tap2Find / Grid Search). A drawn hit on a
/// ghost note counts as half a match, ghost notes left undrawn don't count
/// against it, and a match on the beat counts more than one off it.
pub fn find_grooves(kick: &[bool; 16], snare: &[bool; 16], max: usize) -> Vec<GrooveMatch> {
    let hit = |c: u8| -> f32 {
        match c {
            b'X' | b'x' => 1.0,
            b'g' => 0.5,
            _ => 0.0,
        }
    };
    let lane = |drawn: &[bool; 16], pat: &str| -> (f32, f32) {
        let (mut both, mut any) = (0.0, 0.0);
        for (i, &d) in drawn.iter().enumerate() {
            let w = if i % 4 == 0 { 1.5 } else { 1.0 };
            let c = ch(pat, i);
            if c == b'g' && !d {
                // ghost notes are decoration you can't draw: no penalty
                continue;
            }
            let h = hit(c);
            let d = if d { 1.0 } else { 0.0 };
            both += w * f32::min(d, h);
            any += w * f32::max(d, h);
        }
        (both, any)
    };
    let mut out = Vec::new();
    if !kick.iter().chain(snare).any(|&b| b) {
        return out;
    }
    for (si, st) in STYLES.iter().enumerate() {
        let mut best: Option<GrooveMatch> = None;
        for v in 0..5 {
            let (kb, ka) = lane(kick, st.kicks[v]);
            let (sb, sa) = lane(snare, st.snares[v]);
            let score = if ka + sa > 0.0 { (kb + sb) / (ka + sa) } else { 0.0 };
            if best.is_none_or(|b| score > b.score) {
                best = Some(GrooveMatch { style: si, pattern: v, score });
            }
        }
        out.extend(best);
    }
    // one row per drummer, best first; ties keep roster order
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(max);
    out
}

/// The Kick & Snare slider value that plays `pattern` at this complexity,
/// and the complexity to use if the slider alone can't reach it.
pub fn var_for_pattern(pattern: usize, complexity: f32) -> (u8, f32) {
    let shift = ((complexity - 0.5) * 2.2).round() as i32;
    let v = pattern as i32 - shift;
    if (0..=4).contains(&v) {
        (v as u8, complexity)
    } else {
        (pattern as u8, 0.5)
    }
}

pub fn render_song(style: &Style, sections: &[Section]) -> Vec<Ev> {
    render_song_at(style, sections, style.tempo)
}

/// The performance at the tempo it will actually be played at (flams are a
/// fixed width in time, so their width in ticks depends on the tempo).
pub fn render_song_at(style: &Style, sections: &[Section], tempo: f32) -> Vec<Ev> {
    let tempo = tempo.clamp(30.0, 300.0);
    let mut evs = Vec::new();
    let mut start = 0u32;
    let pk = pocket_for(style.genre);
    let ms_ticks = tempo * PPQ as f32 / 60_000.0;
    // the drummer's identity seeds their personal pocket and drift
    let who = style.drummer.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    for (si, sec) in sections.iter().enumerate() {
        let resolved;
        let perf = if sec.perf.feel == TimeFeel::Auto {
            resolved = Perf { feel: sec.perf.feel.resolve(style.tempo, tempo), ..sec.perf.clone() };
            &resolved
        } else {
            &sec.perf
        };
        let swing16 = perf.swing16.unwrap_or(style.swing16);
        let meter = sec.meter;
        let n = meter.steps();
        let g = meter.group();
        let bar_len = meter.bar_ticks();
        let mut prev_fill = false;
        // how much bigger (+) or smaller (-) the next and previous sections are
        let trend = sections.get(si + 1).map(|nx| nx.perf.loudness - perf.loudness).unwrap_or(0.0);
        let came_down = si > 0 && sections[si - 1].perf.loudness - perf.loudness > 0.15;
        for bar in 0..sec.bars {
            let mut rng = Rng::new(sec.seed ^ ((bar as u64) << 20) ^ ((style.drummer.len() as u64) << 40));
            let last = bar + 1 == sec.bars;
            // phrases end every 4 bars, or where the heard song ends them
            let phrase_end = if sec.phrase_ends.is_empty() { (bar + 1) % 4 == 0 } else { sec.phrase_ends.contains(&bar) };
            let follow = (perf.follow_rhythm && !sec.follow.is_empty()).then(|| sec.follow[bar as usize % sec.follow.len()]).filter(|&m| m != 0);
            let follow = if perf.follow_rhythm && meter == Meter::Four && !sec.nudge.is_empty() {
                let level = vary(perf.kick_snare.var, perf.complexity);
                Some(beats::with_song(style, level, bar as usize % 2, sec.nudge[bar as usize % sec.nudge.len()]))
            } else {
                follow
            };
            // fill decision
            let mut fill_from = n;
            if last && perf.fills > 0.12 {
                fill_from = if perf.fills < 0.4 {
                    n - g
                } else if perf.fills < 0.7 {
                    n.saturating_sub(2 * g)
                } else if perf.fills < 0.88 {
                    n.saturating_sub(3 * g)
                } else {
                    0
                };
                // into a much bigger section, even a sparse drummer plays at least two beats
                if trend > 0.25 && fill_from > n - 2 * g {
                    fill_from = n.saturating_sub(2 * g);
                }
            } else if !last && phrase_end && perf.fills > 0.5 && rng.chance((perf.fills - 0.5) * 1.6) {
                fill_from = if perf.fills > 0.8 { n / 2 } else { n - g };
            } else if !last && sec.phrase_ends.is_empty() && (bar + 1) % 2 == 0 && perf.fills > 0.85 && rng.chance(0.4) {
                fill_from = n - 2;
            }
            let mut hits: Vec<(u8, Piece, f32, i16)> = Vec::new();
            let loud_scale = 0.55 + 0.5 * perf.loudness;
            {
                let mut b = Bar { out: &mut hits };
                if bar == 0 && perf.count_in {
                    // four stick clicks before the band comes in
                    let pulses = meter.pulses();
                    for s in meter.clicks() {
                        b.hit(s, Piece::SideStick, if pulses.contains(&s) { 100.0 } else { 80.0 });
                    }
                } else if last && perf.ending == Ending::Stop {
                    // band stop: one big hit on the downbeat, then silence
                    b.hit(0, Piece::Kick, 120.0 * loud_scale);
                    if perf.cymbals.on {
                        b.hit(0, Piece::Crash, 122.0 * loud_scale);
                    }
                    if perf.toms.on {
                        b.hit(0, Piece::TomFloor, 105.0 * loud_scale);
                    }
                    b.hit(0, Piece::Snare, 110.0 * loud_scale);
                } else {
                    if perf.natural {
                        let mut phrase = natural::phrase_rng(sec.seed, bar);
                        groove_bar(style, perf, meter, &mut phrase, bar, fill_from, follow, &mut b);
                        natural::vary_bar(style, perf, meter, sec.seed, bar, fill_from, follow.is_some(), b.out);
                    } else {
                        groove_bar(style, perf, meter, &mut rng, bar, fill_from, follow, &mut b);
                    }
                    if fill_from < n {
                        let trend = if last { trend } else { 0.0 };
                        // 6/8 and friends fill in their own threes
                        if perf.new_hands() && g == 4 {
                            hands::fill_bar(style, perf, meter, &mut rng, fill_from, trend, tempo, &mut b);
                        } else {
                            fill_bar(style, perf, meter, &mut rng, fill_from, trend, &mut b);
                        }
                    }
                    // crash at the start of a new section
                    if bar == 0 && si > 0 && perf.cymbals.on && perf.crash_entry {
                        b.hit(0, Piece::Crash, 112.0 * loud_scale);
                        b.hit(0, Piece::Kick, 112.0 * loud_scale);
                    } else if prev_fill && perf.cymbals.on && rng.chance(0.75) {
                        // land the fill on a crash like a drummer would; in a
                        // quieter section, sometimes a quick splash instead
                        if perf.loudness < 0.6 && rng.chance(0.3) {
                            b.hit(0, Piece::Splash, 96.0 * loud_scale);
                        } else {
                            b.hit(0, Piece::Crash, 104.0 * loud_scale);
                        }
                    }
                }
            }
            two_hands(&mut hits);
            dedupe(&mut hits);
            if perf.follow_rhythm && let Some(&r) = sec.rests.get(bar as usize).filter(|&&r| r != 0) {
                hits.retain(|h| r >> (h.0 as usize / g).min(7) & 1 == 0);
            }
            let swell = if perf.follow_rhythm { sec.level.get(bar as usize).map_or(1.0, |db| 1.0 + 0.03 * db) } else { 1.0 };
            apply_edits(&mut hits, &sec.edits, bar, n, loud_scale);
            prev_fill = fill_from < n;
            let bar_tick = start + bar * bar_len;
            for (step, piece, vel, off) in hits {
                let s = step as u32;
                // grace notes sit a fixed ~28 ms ahead whatever the tempo
                let off = if off < 0 { off as f32 * tempo / 116.0 } else { off as f32 };
                let mut t = (bar_tick + s * STEP) as f32 + off;
                // 6/8 already lilts in threes; swing only straight meters
                let swung = !meter.compound() && if swing16 { s % 2 == 1 } else { s % 4 == 2 };
                // (strokes between the 16ths, like a triplet fill, are placed already)
                if swung && off <= 0.0 {
                    t += perf.swing * if swing16 { 40.0 } else { 80.0 };
                }
                t += perf.push * 10.0;
                // genre pocket: grunge and sludge drag the backbeat for weight,
                // punk leans ahead; elsewhere loud sections rush a hair
                let feel0 = perf.humanize.max(0.15);
                t += match style.genre {
                    "Grunge" => {
                        if matches!(piece, Piece::Snare) && s.is_multiple_of(4) { 9.0 } else { 3.0 }
                    }
                    "Punk" => -5.0,
                    _ => (perf.loudness - 0.5) * 8.0,
                } * feel0;
                // A real drummer's pocket, measured from the Groove MIDI
                // Dataset: where each limb sits against the grid on each 16th
                // of the bar (hats a touch ahead, backbeat behind, ...).
                let feel = perf.humanize.max(0.15);
                let pg = pocket_group(piece);
                let pos = pocket_pos(meter, s as usize);
                if let Some(g) = pg {
                    t += pk.off_ms[g][pos] * ms_ticks * (feel * 2.0).min(1.5);
                }
                // Each drummer's own pocket: the same small lean on each 16th
                // of the beat, bar after bar (that's what a groove is).
                let gpos = (bar_tick / STEP + s) as f32;
                if hand(piece).is_some() {
                    t += hash_pm(who, (s % 4) as i64 + 10 * hand(piece).unwrap_or(0) as i64) * 3.0 * feel;
                }
                // The internal clock drifts slowly ahead and behind and all
                // four limbs move with it; then each hit is a hair off.
                t += (smooth(who, gpos, 6.0) * 0.6 + smooth(who ^ 0xA5, gpos, 40.0)) * 16.0 * perf.humanize;
                // ...then each hit is a hair off, by as much as real players
                // in this genre are (their measured hit-to-hit spread).
                let spread = pg.map(|g| pk.sd_ms[g]).unwrap_or(9.0) * ms_ticks;
                // (seeded by the stroke, so a flam's grace note moves with its main note)
                let key = gpos as i64 * 32 + piece.idx() as i64;
                let jit = hash_pm(sec.seed ^ 0x51, key) + hash_pm(sec.seed ^ 0x52, key) + hash_pm(sec.seed ^ 0x53, key);
                t += jit * spread * 0.7 * (0.15 + 0.85 * perf.humanize);
                // dynamics: hats breathe across the bar, phrases lean into the
                // downbeat, and the last bar builds toward the next section
                let mut v = vel * swell;
                let dynr = 0.4 + 1.2 * perf.dynamics;
                if matches!(piece, Piece::HatClosed | Piece::HatOpen | Piece::HatHalf | Piece::Ride) {
                    // a steady stick pattern: the same accent shape each beat,
                    // with the overall touch rising and falling over a few bars
                    v *= 1.0 + 0.05 * dynr * hash_pm(who ^ 7, (s % 4) as i64);
                    v *= 1.0 + 0.08 * dynr * smooth(who ^ 0x33, gpos, 24.0);
                    // the accent shape real stick hands play across the bar
                    // (Groove MIDI Dataset): lighter "e"s and "a"s, a lean on 1 and 3
                    let g = pg.unwrap_or(2);
                    v *= 1.0 + (pk.vel[g][pos] - 1.0) * (0.85 * dynr).min(1.2);
                    if perf.natural {
                        v *= natural::hand_accent(perf, meter, who, bar, s as usize);
                    }
                }
                if perf.natural && piece == Piece::Snare && off == 0.0 && vel < 60.0 {
                    v *= natural::GHOST;
                }
                if piece == Piece::Kick && !(s as usize).is_multiple_of(g) {
                    // syncopated kicks are lighter than the ones on the beat
                    v *= if s.is_multiple_of(2) { 0.92 } else { 0.84 };
                }
                if matches!(piece, Piece::Snare | Piece::SideStick) && meter.backbeats().contains(&(s as usize)) && vel > 60.0 {
                    // most drummers lean a little harder on one of the backbeats
                    v *= 1.0 + (0.04 + 0.05 * perf.loudness) * hash_pm(who ^ 0x77, (s / 8) as i64);
                }
                if s == 0 && bar % 4 == 0 {
                    v *= 1.06;
                }
                if meter.compound() && matches!(piece, Piece::HatClosed | Piece::HatHalf | Piece::Ride) && !s.is_multiple_of(6) {
                    v *= 0.86; // lean on the two big pulses of the bar
                }
                let half = (n / 2) as u32;
                if last && s >= half {
                    let k = (s - half) as f32 / half as f32;
                    // the groove under the fill leans toward the next section's level
                    v *= 1.0 + (0.04 + 0.25 * trend.clamp(-0.6, 0.6)) * k;
                }
                if bar == 0 && came_down && (s as usize) < g {
                    // the first beat after a big section still carries some of its weight
                    v *= 1.12;
                }
                let v = 70.0 + (v - 70.0) * (0.8 + 0.4 * perf.dynamics);
                let v = v + (rng.pm() + rng.pm()) * 0.5 * perf.humanize * 7.0 * dynr;
                evs.push(Ev {
                    tick: t.max(0.0) as u32,
                    piece,
                    vel: v.clamp(1.0, 127.0) as u8,
                    sec: si as u16,
                });
            }
        }
        start += sec.bars * bar_len;
    }
    evs.sort_by_key(|e| e.tick);
    evs
}

impl Section {
    pub fn ticks(&self) -> u32 {
        self.bars * self.meter.bar_ticks()
    }
}

pub fn song_ticks(sections: &[Section]) -> u32 {
    sections.iter().map(Section::ticks).sum()
}

pub fn section_range(sections: &[Section], i: usize) -> (u32, u32) {
    let start: u32 = sections[..i].iter().map(Section::ticks).sum();
    (start, start + sections[i].ticks())
}

/// Where a tick falls: (section index, bar within it from 0, that bar's
/// start tick, the section's meter).
pub fn locate(sections: &[Section], tick: u32) -> (usize, u32, u32, Meter) {
    let mut start = 0;
    for (i, s) in sections.iter().enumerate() {
        let end = start + s.ticks();
        if tick < end || i + 1 == sections.len() {
            let bl = s.meter.bar_ticks();
            let bar = (tick.saturating_sub(start) / bl).min(s.bars.saturating_sub(1));
            return (i, bar, start + bar * bl, s.meter);
        }
        start = end;
    }
    (0, 0, 0, Meter::Four)
}

/// One section's hits on their own, for looping it or saving it as a clip.
/// Hits played a hair early or late (humanized past the section's edges) are
/// pulled just inside it, so a looped verse keeps its own downbeat and never
/// plays the chorus's early crash at its end.
pub fn section_events(evs: &[Ev], sections: &[Section], i: usize) -> Vec<Ev> {
    let (a, b) = section_range(sections, i);
    let mut out: Vec<Ev> = evs
        .iter()
        .filter(|e| e.sec as usize == i)
        .map(|e| Ev { tick: e.tick.clamp(a, b.saturating_sub(1).max(a)), ..*e })
        .collect();
    out.sort_by_key(|e| e.tick);
    out
}

/// Time-signature changes inside `range`, relative to its start (for MIDI files).
pub fn meter_changes(sections: &[Section], range: (u32, u32)) -> Vec<(u32, Meter)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut last = None;
    for s in sections {
        let end = start + s.ticks();
        if end > range.0 && start < range.1 && last != Some(s.meter) {
            out.push((start.saturating_sub(range.0), s.meter));
            last = Some(s.meter);
        }
        start = end;
    }
    if out.is_empty() {
        out.push((0, Meter::Four));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn song(st: &Style, meter: Meter, f: impl Fn(&mut Perf)) -> Vec<Section> {
        let names = ["Intro", "Verse", "Chorus", "Bridge", "Outro"];
        names
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let mut perf = Perf::for_style(st);
                apply_preset(&mut perf, &st.presets[i % 6]);
                f(&mut perf);
                if i == 0 {
                    perf.count_in = true;
                }
                if i == 4 {
                    perf.ending = Ending::Stop;
                }
                Section { name: n.to_string(), bars: 4 + i as u32, perf, seed: 100 + i as u64, meter, edits: Vec::new(), follow: Vec::new(), nudge: Vec::new(), phrase_ends: Vec::new(), level: Vec::new(), rests: Vec::new() }
            })
            .collect()
    }

    /// Every drummer, meter and a sweep of settings: no panics, notes stay
    /// inside the song, and nobody plays more than two hand drums at once.
    #[test]
    fn every_drummer_every_meter() {
        for st in STYLES {
            for meter in Meter::ALL {
                for (x, y, fills) in [(0.0, 0.0, 0.0), (0.5, 0.5, 0.5), (1.0, 1.0, 1.0), (0.9, 0.2, 0.95), (0.1, 0.95, 0.3)] {
                    for feel in [TimeFeel::Normal, TimeFeel::Half, TimeFeel::Double] {
                        let secs = song(st, meter, |p| {
                            p.complexity = x;
                            p.loudness = y;
                            p.fills = fills;
                            p.feel = feel;
                            p.toms.on = true;
                            p.toms.var = 4;
                            p.perc.on = true;
                        });
                        let evs = render_song(st, &secs);
                        let end = song_ticks(&secs);
                        assert!(!evs.is_empty(), "{} {:?} silent", st.drummer, meter);
                        assert!(evs.windows(2).all(|w| w[0].tick <= w[1].tick));
                        assert!(evs.iter().all(|e| e.tick < end + STEP), "{} {:?}: note past the end", st.drummer, meter);
                        assert!(evs.iter().all(|e| e.vel >= 1 && e.vel <= 127));
                        // hands: distinct hand pieces struck within 30 ticks of each other
                        let hs: Vec<(u32, u8)> = evs.iter().filter_map(|e| hand(e.piece).map(|h| (e.tick, h))).collect();
                        let mut worst = 0;
                        for (i, &(t0, _)) in hs.iter().enumerate() {
                            let mut v: Vec<u8> = hs[i..].iter().take_while(|x| x.0 <= t0 + 30).map(|x| x.1).collect();
                            v.sort_unstable();
                            v.dedup();
                            worst = worst.max(v.len());
                        }
                        assert!(worst <= 2, "{} {:?} x={x} y={y}: {worst} hands at once", st.drummer, meter);
                        // no drum is struck twice at (almost) the same moment
                        for (i, e) in evs.iter().enumerate() {
                            let twin = evs[i + 1..].iter().take_while(|o| o.tick <= e.tick + 6).any(|o| o.piece == e.piece);
                            assert!(!twin, "{} {:?}: {:?} doubled at tick {}", st.drummer, meter, e.piece, e.tick);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn meter_lengths_and_locate() {
        let st = &STYLES[0];
        let mut secs = song(st, Meter::Four, |_| {});
        secs[1].meter = Meter::Three;
        secs[2].meter = Meter::SixEight;
        let (a, b) = section_range(&secs, 2);
        assert_eq!(b - a, secs[2].bars * 12 * STEP);
        let (i, bar, start, m) = locate(&secs, a + 13 * STEP);
        assert_eq!((i, bar, start, m), (2, 1, a + 12 * STEP, Meter::SixEight));
        let ch = meter_changes(&secs, (0, song_ticks(&secs)));
        assert_eq!(ch.iter().map(|c| c.1).collect::<Vec<_>>(), vec![Meter::Four, Meter::Three, Meter::SixEight, Meter::Four]);
    }

    /// A section on its own keeps every one of its hits (including a downbeat
    /// played early) and none of the next section's.
    #[test]
    fn section_loop_keeps_its_own_downbeat() {
        for st in STYLES {
            let secs = song(st, Meter::Four, |p| p.cymbals.on = true);
            let evs = render_song(st, &secs);
            for i in 0..secs.len() {
                let (a, b) = section_range(&secs, i);
                let own = evs.iter().filter(|e| e.sec as usize == i).count();
                let clip = section_events(&evs, &secs, i);
                assert_eq!(clip.len(), own, "{} section {i}", st.drummer);
                assert!(clip.iter().all(|e| e.tick >= a && e.tick < b && e.sec as usize == i));
                assert!(clip.iter().any(|e| e.tick < a + STEP / 2), "{} section {i}: no downbeat", st.drummer);
            }
        }
    }

    /// Songs saved before 0.11 have no "natural" setting, and must keep
    /// playing exactly what they always played, note for note.
    #[test]
    fn old_songs_play_exactly_as_before() {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |x: u32| h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
        for st in STYLES {
            for m in Meter::ALL {
                for (cx, loud, fills, var) in [(0.2, 0.3, 0.3, 0.2), (0.5, 0.6, 0.6, 0.5), (0.95, 0.95, 0.95, 1.0)] {
                    let secs = song(st, m, |p| {
                        (p.complexity, p.loudness, p.fills, p.variation) = (cx, loud, fills, var);
                        p.perc.on = true;
                    });
                    // as an old file: the setting isn't there
                    let secs: Vec<Section> = secs
                        .iter()
                        .map(|s| {
                            let mut j = serde_json::to_value(s).unwrap();
                            j["perf"].as_object_mut().unwrap().remove("natural");
                            serde_json::from_value(j).unwrap()
                        })
                        .collect();
                    for e in render_song_at(st, &secs, st.tempo) {
                        eat(e.tick);
                        eat(e.piece.idx() as u32);
                        eat(e.vel as u32);
                    }
                }
            }
        }
        assert_eq!(h, 0xd64f_3dd0_397d_625c, "{h:#x}");
    }

    /// Songs made in 0.11 have "Natural playing" but not the newer hats and
    /// fills, and must keep playing what they played, note for note.
    #[test]
    fn songs_from_0_11_play_exactly_as_before() {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |x: u32| h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
        for st in STYLES {
            for m in Meter::ALL {
                for (cx, loud, fills, var) in [(0.2, 0.3, 0.3, 0.2), (0.5, 0.6, 0.6, 0.5), (0.95, 0.95, 0.95, 1.0)] {
                    let secs = song(st, m, |p| {
                        (p.complexity, p.loudness, p.fills, p.variation) = (cx, loud, fills, var);
                        p.perc.on = true;
                    });
                    let secs: Vec<Section> = secs
                        .iter()
                        .map(|s| {
                            let mut j = serde_json::to_value(s).unwrap();
                            j["perf"].as_object_mut().unwrap().remove("hats_fills");
                            serde_json::from_value(j).unwrap()
                        })
                        .collect();
                    assert!(secs.iter().all(|s| s.perf.natural));
                    for e in render_song_at(st, &secs, st.tempo) {
                        eat(e.tick);
                        eat(e.piece.idx() as u32);
                        eat(e.vel as u32);
                    }
                }
            }
        }
        assert_eq!(h, 0x1431_13a8_9e2f_4bf3, "{h:#x}");
    }

    /// Same settings give the same performance (DAW projects reload identically).
    #[test]
    fn deterministic() {
        let st = &STYLES[8];
        let secs = song(st, Meter::Four, |_| {});
        let a: Vec<(u32, u8)> = render_song(st, &secs).iter().map(|e| (e.tick, e.vel)).collect();
        let b: Vec<(u32, u8)> = render_song(st, &secs).iter().map(|e| (e.tick, e.vel)).collect();
        assert_eq!(a, b);
    }

    /// Chinas only from the heavy drummers; splashes only land fills in quieter sections.
    #[test]
    fn every_meter_pattern_is_one_bar_long() {
        for st in STYLES {
            for m in Meter::ALL {
                for v in 0..5 {
                    let (k, sn, h) = meter_patterns(st, m, v, v, v);
                    for (what, p) in [("kick", &k), ("snare", &sn), ("hat", &h)] {
                        assert_eq!(p.len(), m.steps(), "{} {} {what} v{v}: {p}", st.drummer, m.label());
                    }
                    // meters built from the drummer's own 4/4 bar keep its
                    // snare wherever they put it (punk on the "&"s, ...)
                    let own = matches!(m, Meter::Four | Meter::Two | Meter::FiveFour | Meter::SevenFour | Meter::Three);
                    for &b in m.backbeats().iter().filter(|_| !own) {
                        assert!(b < m.steps() && sn.as_bytes()[b] == b'X', "{} {} v{v}: no backbeat at {b} in {sn}", st.drummer, m.label());
                    }
                }
            }
            assert!(m_pulses_ok());
        }
        fn m_pulses_ok() -> bool {
            Meter::ALL.iter().all(|m| m.pulses().iter().all(|&p| p < m.steps()) && m.clicks().iter().all(|&c| c < m.steps()))
        }
    }

    #[test]
    fn own_tom_grooves_are_one_bar() {
        for st in STYLES {
            for t in st.toms.iter().filter(|t| !t.is_empty()) {
                assert_eq!(t.len(), 16, "{} toms {t}", st.drummer);
                assert!(t.bytes().all(|c| b"FfMmTt.".contains(&c)), "{} toms {t}", st.drummer);
            }
        }
        assert!(STYLES.iter().any(|s| s.drummer == "Julius" && s.genre == "Grunge"));
        assert!(STYLES.iter().any(|s| s.drummer == "Ansel" && s.genre == "Post-Punk"));
        assert!(STYLES.iter().any(|s| s.drummer == "Oliver" && s.genre == "Arena Rock"));
        for g in GENRES {
            assert!(STYLES.iter().any(|s| s.genre == g), "no drummer plays {g}");
        }
        for (i, a) in STYLES.iter().enumerate() {
            assert!(STYLES[..i].iter().all(|b| b.drummer != a.drummer), "two drummers called {}", a.drummer);
        }
    }

    #[test]
    fn every_genre_has_a_measured_pocket() {
        for g in GENRES {
            assert!(pocket::POCKETS.iter().any(|p| p.genre == g), "{g} has no pocket");
        }
        // what the recordings say about a rock drummer: the hats lead the
        // snare's backbeat, and the "e" of a beat is lighter than the beat
        let rock = pocket_for("Rock");
        assert!(rock.off_ms[2][4] < rock.off_ms[1][4]);
        assert!(rock.vel[2][1] < rock.vel[2][0]);
    }

    #[test]
    fn china_and_splash() {
        let mut chinas = 0;
        let mut splashes = 0;
        for st in STYLES {
            for loud in [0.3, 0.95] {
                let secs = song(st, Meter::Four, |p| {
                    p.loudness = loud;
                    p.fills = 0.9;
                    p.cymbals.on = true;
                    p.cymbals.var = 4;
                });
                for e in render_song(st, &secs) {
                    match e.piece {
                        Piece::China => {
                            assert!(china_style(st), "{} played a china", st.drummer);
                            chinas += 1;
                        }
                        Piece::Splash => splashes += 1,
                        _ => {}
                    }
                }
            }
        }
        assert!(chinas > 0, "no drummer ever played the china");
        assert!(splashes > 0, "no drummer ever played the splash");
    }
}

#[cfg(test)]
mod hat_slider {
    use super::*;
    /// The Hi-hat Closed/Open slider must audibly open the hats across its whole range.
    #[test]
    fn hat_slider_opens_the_hats() {
        for st in STYLES {
            let mut prev = -1i32;
            for ho in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                let secs = tests::song(st, Meter::Four, |p| { p.hat_open = ho; p.loudness = 0.6; });
                let (mut closed, mut loose) = (0i32, 0i32);
                for e in render_song(st, &secs) {
                    match e.piece {
                        Piece::HatClosed => closed += 1,
                        Piece::HatHalf => loose += 1,
                        Piece::HatOpen => loose += 2, // open counts double: wider than half-open
                        _ => {}
                    }
                }
                if closed + loose < 50 {
                    break; // a ride player
                }
                assert!(loose > prev, "{}: hats didn't open further at {ho} ({loose} loose vs {prev})", st.drummer);
                prev = loose;
            }
        }
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;
    /// Clicking cells in the pattern view adds and removes hits in that bar only.
    #[test]
    fn hand_edits_add_and_remove_hits() {
        let st = &STYLES[0];
        let mut secs = tests::song(st, Meter::Four, |p| { p.fills = 0.0; p.count_in = false; });
        secs.truncate(1);
        let bar_len = Meter::Four.bar_ticks();
        let at = |evs: &[Ev], bar: u32, step: u32, ps: &[Piece]| {
            evs.iter().any(|e| ps.contains(&e.piece) && ((e.tick + STEP / 2) / STEP) == bar * 16 + step && e.tick < (bar + 1) * bar_len)
        };
        let kick: &[Piece] = &[Piece::Kick];
        let snare: &[Piece] = PATTERN_ROWS[3].1;
        let before = render_song(st, &secs);
        assert!(at(&before, 1, 4, snare), "expected a backbeat snare to remove");
        let step = (0..16).find(|s| !at(&before, 1, *s, kick)).unwrap();
        secs[0].edits = vec![
            HitEdit { bar: 1, step: step as u8, row: 4, level: 2 },
            HitEdit { bar: 1, step: 4, row: 3, level: 0 },
        ];
        let after = render_song(st, &secs);
        assert!(at(&after, 1, step, kick), "hard kick wasn't added");
        assert!(!at(&after, 1, 4, snare), "snare wasn't removed");
        assert!(at(&after, 2, 4, snare) == at(&before, 2, 4, snare), "edit leaked into the next bar");
        // soft is softer than hard
        let vel = |secs: &[Section]| render_song(st, secs).iter().find(|e| e.piece == Piece::Kick && (e.tick + STEP / 2) / STEP == 16 + step).map(|e| e.vel).unwrap();
        let hard = vel(&secs);
        secs[0].edits[0].level = 1;
        assert!(vel(&secs) + 20 < hard, "soft hit isn't softer");
    }

    #[test]
    fn auto_feel_follows_the_tempo() {
        assert_eq!(TimeFeel::Auto.resolve(100.0, 100.0), TimeFeel::Normal);
        assert_eq!(TimeFeel::Auto.resolve(90.0, 180.0), TimeFeel::Half);
        assert_eq!(TimeFeel::Auto.resolve(140.0, 70.0), TimeFeel::Double);
        assert_eq!(TimeFeel::Half.resolve(100.0, 100.0), TimeFeel::Half);
        let st = &STYLES[0];
        let fast = st.tempo * 2.0;
        let auto = render_song_at(st, &tests::song(st, Meter::Four, |p| p.feel = TimeFeel::Auto), fast);
        let half = render_song_at(st, &tests::song(st, Meter::Four, |p| p.feel = TimeFeel::Half), fast);
        assert_eq!(format!("{auto:?}"), format!("{half:?}"));
        let normal = render_song_at(st, &tests::song(st, Meter::Four, |p| p.feel = TimeFeel::Normal), st.tempo);
        let auto = render_song_at(st, &tests::song(st, Meter::Four, |p| p.feel = TimeFeel::Auto), st.tempo);
        assert_eq!(format!("{auto:?}"), format!("{normal:?}"));
    }

    #[test]
    fn pattern_search_finds_each_drummers_own_beat() {
        for (si, st) in STYLES.iter().enumerate() {
            for v in 0..5 {
                let on = |pat: &str| -> [bool; 16] { std::array::from_fn(|i| matches!(ch(pat, i), b'X' | b'x')) };
                let found = find_grooves(&on(st.kicks[v]), &on(st.snares[v]), STYLES.len());
                let top = found[0].score;
                let mine = found.iter().find(|m| m.style == si).expect("every drummer is ranked");
                assert!(mine.score >= top - 1e-6, "{} beat {v}: {} < top {}", st.drummer, mine.score, top);
            }
        }
        assert!(find_grooves(&[false; 16], &[false; 16], 5).is_empty());
        assert_eq!(find_grooves(&[true; 16], &[true; 16], 3).len(), 3);
    }

    #[test]
    fn pattern_choice_survives_the_complexity_shift() {
        for pattern in 0..5 {
            for cx in [0.0, 0.2, 0.45, 0.5, 0.7, 1.0] {
                let (var, c) = var_for_pattern(pattern, cx);
                assert!(var <= 4);
                assert_eq!(vary(var, c), pattern, "pattern {pattern} at complexity {cx}");
            }
        }
    }

    #[test]
    fn old_songs_load_without_the_new_settings() {
        let mut v = serde_json::to_value(Perf::for_style(&STYLES[0])).unwrap();
        let m = v.as_object_mut().unwrap();
        m.remove("fill_complexity");
        m.remove("swing16");
        m.remove("follow_rhythm");
        let p: Perf = serde_json::from_value(v).unwrap();
        assert_eq!(p.fill_complexity, 0.5);
        assert_eq!(p.swing16, None);
        assert!(!p.follow_rhythm);
        // a 0.8.0 section has no heard bars
        let sec: Section = serde_json::from_str(&format!(
            r#"{{"name":"Verse","bars":8,"seed":1,"perf":{}}}"#,
            serde_json::to_string(&p).unwrap()
        ))
        .unwrap();
        assert!(sec.follow.is_empty() && sec.phrase_ends.is_empty());
    }

    #[test]
    fn swing_grid_and_fill_complexity_change_the_part() {
        let st = STYLES.iter().find(|s| !s.swing16).unwrap();
        let r = |f: &dyn Fn(&mut Perf)| format!("{:?}", render_song(st, &tests::song(st, Meter::Four, |p| { p.swing = 0.8; f(p) })));
        assert_eq!(r(&|_| {}), r(&|p| p.swing16 = Some(false)), "None should mean the drummer's own grid");
        assert_ne!(r(&|p| p.swing16 = Some(false)), r(&|p| p.swing16 = Some(true)));
        let busy = |fc: f32| render_song(st, &tests::song(st, Meter::Four, |p| { p.fills = 1.0; p.fill_complexity = fc })).len();
        assert!(busy(1.0) > busy(0.0), "busy fills {} vs simple {}", busy(1.0), busy(0.0));
    }

    #[test]
    fn kick_follows_the_heard_bass() {
        let st = &STYLES[0];
        let mut secs = tests::song(st, Meter::Four, |p| { p.fills = 0.0; p.count_in = false; p.crash_entry = false; p.follow_rhythm = true; });
        secs.truncate(1);
        secs[0].bars = 4;
        secs[0].perf.count_in = false;
        let mask: u32 = (1 << 0) | (1 << 3) | (1 << 6) | (1 << 11);
        secs[0].follow = vec![mask, mask, 0, mask];
        let evs = render_song(st, &secs);
        let kicks = |bar: u32| -> Vec<u32> {
            let mut v: Vec<u32> = evs.iter().filter(|e| e.piece == Piece::Kick && e.tick >= bar * 1920 && e.tick < (bar + 1) * 1920).map(|e| ((e.tick + STEP / 2) / STEP) % 16).collect();
            v.dedup();
            v
        };
        assert_eq!(kicks(0), vec![0, 3, 6, 11]);
        assert_eq!(kicks(1), vec![0, 3, 6, 11]);
        // a bar where the bass rests keeps the drummer's own kick
        let own = render_song(st, &{ let mut s = secs.clone(); s[0].perf.follow_rhythm = false; s });
        let own2: Vec<u32> = own.iter().filter(|e| e.piece == Piece::Kick && e.tick >= 2 * 1920 && e.tick < 3 * 1920).map(|e| e.tick).collect();
        let fol2: Vec<u32> = evs.iter().filter(|e| e.piece == Piece::Kick && e.tick >= 2 * 1920 && e.tick < 3 * 1920).map(|e| e.tick).collect();
        assert_eq!(own2, fol2);
    }
}
