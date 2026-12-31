//! The preset library: a hundred ways to play a section, for any drummer.
//!
//! A drummer's own six presets (`Style::presets`) set the main controls. These
//! set every control that shapes a section, so each is a complete way of
//! playing: hats or ride, how open the hats are, ghost notes, feel, push,
//! percussion. The notes still come from the drummer, so the same preset is a
//! different part with each of them.

use super::{Part, Perf, PercKind, Style, TimeFeel};
use PercKind::*;

pub struct Preset {
    pub name: &'static str,
    /// What you'll hear, in a few words.
    pub about: &'static str,
    complexity: f32,
    loudness: f32,
    fills: f32,
    fill_complexity: f32,
    // patterns 0..=4; None = not played
    kick_snare: Option<u8>,
    hat: Option<u8>,
    cymbals: Option<u8>,
    toms: Option<u8>,
    perc: Option<(PercKind, u8)>,
    hat_open: f32,
    ghost: f32,
    push: f32,
    variation: f32,
    dynamics: f32,
    feel: TimeFeel,
    /// None = the drummer's own.
    swing: Option<(f32, bool)>,
    humanize: Option<f32>,
}

/// Name, description, how complex, how loud, kick & snare pattern, hi-hat pattern.
const fn p(name: &'static str, about: &'static str, complexity: f32, loudness: f32, ks: u8, hat: u8) -> Preset {
    Preset {
        name,
        about,
        complexity,
        loudness,
        fills: 0.35,
        fill_complexity: 0.5,
        kick_snare: Some(ks),
        hat: Some(hat),
        cymbals: Some(1),
        toms: Some(1),
        perc: None,
        hat_open: 0.2,
        ghost: 0.35,
        push: 0.0,
        variation: 0.4,
        dynamics: 0.5,
        feel: TimeFeel::Normal,
        swing: None,
        humanize: None,
    }
}

impl Preset {
    /// How often fills come, and how busy they are.
    const fn fills(mut self, often: f32, busy: f32) -> Self {
        self.fills = often;
        self.fill_complexity = busy;
        self
    }
    const fn open(mut self, v: f32) -> Self {
        self.hat_open = v;
        self
    }
    const fn ghost(mut self, v: f32) -> Self {
        self.ghost = v;
        self
    }
    const fn push(mut self, v: f32) -> Self {
        self.push = v;
        self
    }
    /// How much bars differ, and how much strokes do.
    const fn life(mut self, variation: f32, dynamics: f32) -> Self {
        self.variation = variation;
        self.dynamics = dynamics;
        self
    }
    const fn cym(mut self, v: u8) -> Self {
        self.cymbals = Some(v);
        self
    }
    const fn no_cym(mut self) -> Self {
        self.cymbals = None;
        self
    }
    /// The right hand leaves the hats for the ride.
    const fn ride(mut self, v: u8) -> Self {
        self.hat = None;
        self.cymbals = Some(v);
        self
    }
    /// Neither hats nor cymbals.
    const fn bare(mut self) -> Self {
        self.hat = None;
        self.cymbals = None;
        self
    }
    const fn toms(mut self, v: u8) -> Self {
        self.toms = Some(v);
        self
    }
    const fn no_toms(mut self) -> Self {
        self.toms = None;
        self
    }
    const fn no_kick_snare(mut self) -> Self {
        self.kick_snare = None;
        self
    }
    const fn perc(mut self, kind: PercKind, v: u8) -> Self {
        self.perc = Some((kind, v));
        self
    }
    const fn half(mut self) -> Self {
        self.feel = TimeFeel::Half;
        self
    }
    const fn double(mut self) -> Self {
        self.feel = TimeFeel::Double;
        self
    }
    const fn swing8(mut self, v: f32) -> Self {
        self.swing = Some((v, false));
        self
    }
    const fn swing16(mut self, v: f32) -> Self {
        self.swing = Some((v, true));
        self
    }
    const fn human(mut self, v: f32) -> Self {
        self.humanize = Some(v);
        self
    }

    /// Play a section this way. How it starts and ends, a followed bass, and
    /// the whole song's switches stay as they are.
    pub fn apply(&self, perf: &mut Perf, style: &Style) {
        let part = |part: &mut Part, v: Option<u8>| {
            part.on = v.is_some();
            part.var = v.unwrap_or(part.var);
        };
        part(&mut perf.kick_snare, self.kick_snare);
        part(&mut perf.hihat, self.hat);
        part(&mut perf.cymbals, self.cymbals);
        part(&mut perf.toms, self.toms);
        part(&mut perf.perc, self.perc.map(|p| p.1));
        perf.perc_kind = self.perc.map_or(style.perc, |p| p.0);
        perf.complexity = self.complexity;
        perf.loudness = self.loudness;
        perf.fills = self.fills;
        perf.fill_complexity = self.fill_complexity;
        perf.hat_open = self.hat_open;
        perf.ghost = self.ghost;
        perf.push = self.push;
        perf.variation = self.variation;
        perf.dynamics = self.dynamics;
        perf.feel = self.feel;
        perf.swing = self.swing.map_or(style.swing, |s| s.0);
        perf.swing16 = self.swing.map(|s| s.1);
        perf.humanize = self.humanize.unwrap_or(style.humanize);
    }

    /// Is the section still played exactly this way?
    pub fn is_on(&self, perf: &Perf, style: &Style) -> bool {
        let mut p = perf.clone();
        self.apply(&mut p, style);
        p == *perf
    }

    /// Does it match what was typed? Every word has to be there somewhere.
    pub fn matches(&self, group: &str, typed: &str) -> bool {
        let text = format!("{} {} {group}", self.name, self.about).to_lowercase();
        typed.to_lowercase().split_whitespace().all(|w| text.contains(w))
    }
}

pub static LIBRARY: &[(&str, &[Preset])] = &[
    ("Verses", &[
        p("Closed & Close", "Tight hats, plain beat, nothing extra", 0.4, 0.46, 2, 1).open(0.0).fills(0.2, 0.3).ghost(0.1).life(0.15, 0.35),
        p("Quarter-Note Walk", "Hats only on the beat, lots of air", 0.2, 0.4, 0, 0).open(0.0).no_toms().fills(0.1, 0.2).ghost(0.0).life(0.0, 0.4),
        p("Whispered Sixteenths", "Soft, quick hats under a simple beat", 0.45, 0.26, 0, 3).open(0.0).ghost(0.4).life(0.3, 0.6),
        p("Breathing Hats", "Hats that open and close again", 0.42, 0.54, 1, 1).open(0.6).ghost(0.2).life(0.45, 0.65),
        p("Ghosted Verse", "Quiet snare notes murmuring in between", 0.6, 0.44, 3, 1).open(0.1).ghost(0.95).life(0.5, 0.7),
        p("Kick Does the Talking", "Restless kick, everything else holds still", 0.62, 0.5, 4, 1).open(0.05).ghost(0.1).life(0.6, 0.4).no_toms(),
        p("Lean Back", "Lazy, sparse and behind the beat", 0.2, 0.42, 1, 1).open(0.35).push(-0.9).ghost(0.3).life(0.35, 0.6),
        p("On Your Toes", "Ahead of the beat, quick hats", 0.62, 0.58, 2, 3).open(0.05).push(0.8).ghost(0.15).life(0.4, 0.5),
        p("Tambourine Verse", "Steady tambourine, hats on the beat", 0.42, 0.48, 1, 0).open(0.05).perc(Tambourine, 1).life(0.25, 0.45),
        p("Unsettled Verse", "No two bars alike", 0.68, 0.5, 3, 2).open(0.3).ghost(0.6).life(1.0, 0.8).fills(0.55, 0.6),
    ]),
    ("Builds", &[
        p("Lift", "Opening hats, a little louder", 0.42, 0.64, 1, 1).open(0.7).fills(0.5, 0.5).perc(Tambourine, 0),
        p("Sixteenth Climb", "Busy hats pushing forward", 0.55, 0.66, 2, 3).open(0.2).push(0.4).fills(0.65, 0.7),
        p("Floor Tom Rise", "Toms rumble up under a tambourine", 0.55, 0.66, 2, 1).open(0.3).toms(3).perc(Tambourine, 1).fills(0.6, 0.6),
        p("Clap Along", "Hand claps on the backbeat", 0.45, 0.6, 1, 1).open(0.25).perc(Clap, 1).fills(0.45, 0.4),
        p("Double Up", "Double time for the last push", 0.45, 0.68, 1, 1).open(0.3).double().fills(0.7, 0.7),
        p("Hold the Line", "Tense: quick tight hats over a plain beat", 0.4, 0.62, 0, 3).open(0.0).no_cym().no_toms().ghost(0.0).fills(0.05, 0.6).life(0.0, 0.15),
        p("Snare Storm", "Snare all over it, fills every chance", 0.8, 0.68, 4, 1).open(0.2).ghost(1.0).fills(0.95, 0.9).life(0.8, 0.8),
        p("Shaker Rush", "Shaker in sixteenths, hats on the beat", 0.5, 0.62, 2, 0).open(0.2).perc(Shaker, 4).push(0.4).fills(0.5, 0.5),
        p("Ride Up", "Off the hats, onto the ride, claps behind", 0.5, 0.63, 1, 0).ride(1).perc(Clap, 1).fills(0.55, 0.5),
        p("Boiling Over", "Washy hats and restless kicks", 0.72, 0.74, 3, 2).open(0.8).fills(0.75, 0.75).life(0.7, 0.8),
    ]),
    ("Choruses", &[
        p("Wide Open", "Big washy hats, simple beat", 0.45, 0.76, 1, 1).open(0.9).fills(0.4, 0.5).cym(1),
        p("Crash Rider", "Riding the crash, all out", 0.45, 0.96, 1, 0).ride(4).fills(0.5, 0.6).life(0.3, 0.6),
        p("Ride Chorus", "Ride instead of hats, open and smooth", 0.5, 0.74, 3, 0).ride(2).ghost(0.6).fills(0.45, 0.5),
        p("Bell Chorus", "Busy ride with the bell cutting through", 0.8, 0.74, 2, 0).ride(3).fills(0.5, 0.6),
        p("Tight Chorus", "Loud and solid, and the hats stay shut", 0.4, 0.8, 1, 1).open(0.0).cym(1).toms(2).fills(0.35, 0.5).ghost(0.0),
        p("Tambourine Chorus", "Driving tambourine over open hats", 0.5, 0.78, 2, 1).open(0.55).perc(Tambourine, 2).fills(0.45, 0.5),
        p("Stomp & Clap", "Heavy, simple and clapping", 0.25, 0.82, 1, 0).open(0.2).perc(Clap, 0).toms(2).fills(0.2, 0.3).life(0.1, 0.3),
        p("Runaway Chorus", "Pushed, busy, fills everywhere", 0.78, 0.86, 3, 2).open(0.6).push(0.8).fills(0.9, 0.9).life(0.8, 0.8),
        p("Half-Time Lift", "The beat halves and the room gets bigger", 0.5, 0.8, 1, 1).open(0.7).half().cym(1).fills(0.45, 0.6),
        p("Heavy & Late", "Loud and dragging behind", 0.4, 0.82, 0, 1).open(0.65).push(-0.9).cym(1).toms(2).fills(0.4, 0.4).life(0.3, 0.7),
    ]),
    ("Breakdowns", &[
        p("Just Kick & Snare", "No hats, no cymbals", 0.4, 0.6, 1, 0).bare().no_toms().ghost(0.0).fills(0.1, 0.3).life(0.2, 0.3),
        p("Heartbeat", "Little more than a soft pulse", 0.1, 0.28, 0, 0).bare().no_toms().ghost(0.0).fills(0.0, 0.0).life(0.0, 0.2),
        p("Hats Alone", "Only the hi-hat keeps time", 0.45, 0.4, 0, 2).no_kick_snare().no_cym().no_toms().open(0.3).fills(0.1, 0.3),
        p("Ride Alone", "Only the ride, shimmering", 0.4, 0.35, 0, 0).no_kick_snare().ride(2).no_toms().fills(0.0, 0.2),
        p("Shaker Break", "Shaker over a bare kick and snare", 0.35, 0.42, 1, 0).bare().perc(Shaker, 1).no_toms().fills(0.15, 0.3),
        p("Drop to Half", "Half time, dark and roomy", 0.35, 0.55, 1, 0).open(0.35).half().fills(0.2, 0.4).push(-0.3),
        p("Mosh Pit", "Half time, as heavy as it goes", 0.55, 0.98, 2, 0).half().cym(4).open(0.9).toms(2).fills(0.35, 0.5),
        p("Ghost Town Shuffle", "Soft swinging ghost notes", 0.7, 0.3, 3, 1).open(0.05).ghost(1.0).swing16(0.6).life(0.6, 0.8),
        p("Falling Apart", "Loose, uneven, unpredictable", 0.75, 0.5, 3, 2).open(0.5).human(1.0).life(1.0, 1.0).fills(0.7, 0.4),
        p("Machine Room", "Rigid, dry, no feel at all", 0.5, 0.55, 3, 1).open(0.0).human(0.0).life(0.0, 0.0).ghost(0.0).perc(Clap, 1).fills(0.05, 0.2).no_toms(),
    ]),
    ("Tom Grooves", &[
        p("Tom Pulse", "Toms carry it, no cymbals", 0.45, 0.55, 1, 0).bare().toms(3).fills(0.25, 0.5),
        p("Tom Thunder", "Full tom pattern, loud", 0.55, 0.82, 1, 0).bare().toms(4).fills(0.5, 0.7).life(0.5, 0.7),
        p("Distant Drums", "The toms from far away", 0.4, 0.24, 0, 0).bare().toms(3).fills(0.1, 0.3).life(0.2, 0.6),
        p("Toms & Tight Hats", "Tom pattern under closed hats", 0.5, 0.56, 1, 0).toms(3).open(0.0).no_cym(),
        p("Toms & Shaker", "Rolling toms with a shaker on top", 0.5, 0.66, 2, 0).bare().toms(4).perc(Shaker, 1).fills(0.4, 0.6),
        p("Ritual", "Toms and congas, no snare or kick", 0.55, 0.5, 0, 0).no_kick_snare().bare().toms(4).perc(Congas, 3).fills(0.2, 0.5),
        p("Slow March", "Half-time toms, heavy steps", 0.4, 0.7, 1, 0).bare().toms(4).half().push(-0.5).fills(0.2, 0.4),
        p("Chase", "Toms, pushed and busy", 0.75, 0.72, 3, 0).bare().toms(4).push(0.8).fills(0.8, 0.9).life(0.8, 0.7),
        p("Toms & Tambourine", "Tom beat with a jangle", 0.45, 0.6, 1, 0).bare().toms(3).perc(Tambourine, 2).fills(0.3, 0.5),
        p("Tumbling", "Swung toms that roll over themselves", 0.6, 0.6, 2, 0).bare().toms(4).swing8(0.65).fills(0.6, 0.7).life(0.7, 0.8),
    ]),
    ("Ride Beats", &[
        p("Ride & Breathe", "Slow ride, soft beat", 0.35, 0.36, 1, 0).ride(1).fills(0.2, 0.3),
        p("Long Road", "Steady ride that never lets up", 0.45, 0.58, 2, 0).ride(2).fills(0.15, 0.4).life(0.15, 0.4),
        p("Sparkle", "Busy, light ride with the bell", 0.8, 0.4, 1, 0).ride(4).ghost(0.7).fills(0.35, 0.5),
        p("Two-Note Ride", "Two strokes a bar, wide open space", 0.3, 0.5, 0, 0).ride(0).fills(0.2, 0.4).life(0.2, 0.5),
        p("Bell Tower", "Ride bell ringing on the beat", 0.92, 0.6, 1, 0).ride(1).ghost(0.3).fills(0.4, 0.6),
        p("Ride & Shaker", "Ride with a soft shaker", 0.45, 0.46, 1, 0).ride(2).perc(Shaker, 2).fills(0.25, 0.4),
        p("Late-Night Ride", "Swung ride, laid back", 0.5, 0.4, 3, 0).ride(3).swing8(0.6).push(-0.4).ghost(0.7).fills(0.35, 0.5),
        p("Ride Hard", "Loud ride, cowbell, driving kick", 0.68, 0.78, 4, 0).ride(2).perc(Cowbell, 1).push(0.3).fills(0.55, 0.6),
        p("Washed Out", "Nothing but cymbal and kick", 0.35, 0.74, 0, 0).ride(4).no_toms().fills(0.2, 0.4).life(0.3, 0.7),
        p("Half-Time Ride", "Half time with the ride floating over", 0.45, 0.54, 1, 0).ride(2).half().fills(0.3, 0.5),
    ]),
    ("Groove & Swing", &[
        p("Deep Pocket", "Laid back, ghosted, with a soft shaker", 0.6, 0.5, 1, 1).open(0.15).ghost(1.0).push(-0.5).perc(Shaker, 1).life(0.45, 0.7),
        p("Nod Along", "Swung sixteenths, behind the beat", 0.5, 0.54, 3, 1).open(0.1).swing16(0.6).push(-0.7).ghost(0.7).perc(Clap, 0).no_toms().fills(0.15, 0.4),
        p("Shuffle It", "Swung eighths, rolling kick", 0.5, 0.58, 3, 2).open(0.1).swing8(0.75).ghost(0.6),
        p("Half-Time Shuffle", "Swung, ghosted and slow-rolling", 0.6, 0.54, 2, 3).open(0.1).half().swing16(0.8).ghost(1.0).life(0.4, 0.75),
        p("Light Swing", "Just a touch of swing", 0.55, 0.5, 2, 1).open(0.3).swing8(0.35).ghost(0.6).life(0.4, 0.6),
        p("Funky Hats", "Hats that bark open between beats", 0.6, 0.6, 3, 4).open(0.6).ghost(0.7).life(0.55, 0.7),
        p("Greasy", "Loose, late and swinging hard", 0.6, 0.56, 3, 2).open(0.4).swing16(0.7).push(-1.0).human(0.85).ghost(0.8).life(0.7, 0.8),
        p("Clockwork Funk", "Busy but dead straight, with congas", 0.72, 0.56, 3, 3).open(0.0).swing16(0.0).human(0.05).ghost(0.6).perc(Congas, 1).life(0.1, 0.4),
        p("Bounce", "Swung, with shaker and kick play", 0.65, 0.58, 3, 1).open(0.2).swing16(0.7).perc(Shaker, 3).life(0.5, 0.6),
        p("Double-Time Swing", "Fast and swinging", 0.55, 0.58, 1, 1).open(0.15).double().swing8(0.5).ghost(0.6).fills(0.5, 0.6),
    ]),
    ("Percussion", &[
        p("Tambourine Sixteenths", "Non-stop tambourine", 0.45, 0.6, 1, 1).open(0.1).perc(Tambourine, 4),
        p("Beach Shaker", "Relaxed shaker, soft beat", 0.35, 0.36, 1, 0).open(0.1).perc(Shaker, 1).push(-0.3).fills(0.2, 0.3),
        p("Shaker Drive", "Shaker replaces the hats", 0.5, 0.58, 2, 0).bare().perc(Shaker, 4).push(0.2),
        p("Cowbell Quarters", "Cowbell on every beat", 0.5, 0.66, 2, 1).open(0.3).perc(Cowbell, 1),
        p("More Cowbell", "Cowbell out front, loud", 0.6, 0.78, 2, 1).open(0.5).perc(Cowbell, 4).fills(0.5, 0.6),
        p("Conga Bed", "Congas rolling under a soft beat", 0.45, 0.42, 1, 1).open(0.05).perc(Congas, 2).no_toms(),
        p("Conga Party", "Busy congas and moving hats", 0.65, 0.66, 3, 2).open(0.35).perc(Congas, 4).ghost(0.6).life(0.7, 0.7),
        p("Congas Alone", "Hand drums, nothing else", 0.55, 0.5, 0, 0).no_kick_snare().bare().no_toms().perc(Congas, 4).fills(0.0, 0.2),
        p("Clap Track", "Claps with extra ones thrown in", 0.45, 0.6, 2, 1).open(0.05).perc(Clap, 4).human(0.15).no_toms(),
        p("Ride & Tambourine", "Ride and tambourine together", 0.5, 0.7, 2, 0).ride(2).perc(Tambourine, 1).fills(0.4, 0.5),
    ]),
    ("Heavy", &[
        p("Slow Weight", "Half time, big, simple, toms on top", 0.3, 0.84, 1, 0).half().open(0.5).cym(1).toms(3).fills(0.25, 0.4).push(-0.4),
        p("Bulldozer", "Kick patterns that won't stop", 0.75, 0.86, 4, 1).open(0.4).cym(1).fills(0.4, 0.6).ghost(0.1),
        p("Chug", "Tight hats locked to a heavy kick", 0.6, 0.78, 3, 1).open(0.05).cym(0).ghost(0.0).fills(0.25, 0.5).life(0.2, 0.3),
        p("Sludge", "Slow, late and washed in cymbals", 0.4, 0.9, 0, 0).half().open(1.0).cym(3).push(-1.0).human(0.8).fills(0.3, 0.3),
        p("Blown Speakers", "Everything as loud as it gets", 0.8, 1.0, 3, 3).open(1.0).cym(4).fills(0.85, 0.85).life(0.7, 0.9),
        p("Double-Time Attack", "Fast, loud and pushed", 0.5, 0.86, 1, 1).double().open(0.5).push(0.6).fills(0.6, 0.8),
        p("Tom Avalanche", "Tom beat with crashes over it", 0.6, 0.94, 2, 0).toms(4).cym(4).open(0.8).fills(0.75, 0.85),
        p("Tension Riff", "Clenched half time, ready to blow", 0.72, 0.44, 4, 3).open(0.0).half().ghost(0.0).push(0.3).no_cym().no_toms().fills(0.05, 0.5).life(0.1, 0.3),
        p("Fill Monster", "A fill whenever there's room", 0.7, 0.82, 2, 2).open(0.5).fills(1.0, 1.0).life(0.7, 0.8),
        p("Garage Racket", "Loose, loud and sloppy", 0.55, 0.82, 2, 2).open(0.8).human(1.0).push(0.4).cym(3).fills(0.7, 0.5).life(0.8, 1.0),
    ]),
    ("Intros & Outros", &[
        p("Hats First", "Hats and a light kick, easing in", 0.15, 0.32, 0, 1).open(0.05).no_cym().no_toms().ghost(0.0).fills(0.1, 0.3),
        p("Shaker First", "Only a shaker", 0.3, 0.4, 0, 0).no_kick_snare().bare().no_toms().perc(Shaker, 3).fills(0.0, 0.2),
        p("Tom Intro", "Soft toms and nothing on top", 0.45, 0.4, 0, 0).no_kick_snare().bare().toms(3).fills(0.3, 0.5),
        p("Straight In", "The full beat from the first bar", 0.55, 0.72, 2, 2).open(0.35).fills(0.6, 0.6).push(0.2),
        p("Ride In", "Ride and soft kick, wide and calm", 0.25, 0.3, 0, 0).ride(1).no_toms().ghost(0.0).fills(0.1, 0.3),
        p("Winding Down", "Sparse, half time, letting go", 0.25, 0.3, 1, 0).open(0.4).half().push(-0.5).fills(0.2, 0.3),
        p("Last Hurrah", "Everything at once, big fills", 0.85, 0.95, 4, 0).ride(4).perc(Tambourine, 3).fills(0.95, 0.95).life(0.9, 0.9),
        p("Jam It Out", "Loose and getting busier", 0.8, 0.7, 3, 2).open(0.45).ghost(0.8).human(0.8).fills(0.8, 0.7).life(1.0, 0.8),
        p("Tambourine Goodbye", "Tambourine and a slow, gentle ride", 0.3, 0.38, 0, 0).ride(0).perc(Tambourine, 1).no_toms().fills(0.15, 0.3),
        p("Slow Fade Ride", "Half-time ride, drifting away", 0.45, 0.26, 2, 0).ride(2).half().no_toms().push(-0.3).fills(0.1, 0.2),
    ]),
];

#[cfg(test)]
mod tests {
    use super::super::{render_song, Ending, Ev, Meter, Piece, Section, STYLES};
    use super::*;
    use std::collections::{HashMap, HashSet};

    fn all() -> impl Iterator<Item = &'static Preset> {
        LIBRARY.iter().flat_map(|(_, l)| l.iter())
    }

    fn play(st: &Style, pr: &Preset) -> Vec<Ev> {
        let mut perf = Perf::for_style(st);
        pr.apply(&mut perf, st);
        let s = |seed| Section { name: "Verse".into(), bars: 8, perf: perf.clone(), seed, meter: Meter::Four, edits: Vec::new(), follow: Vec::new(), nudge: Vec::new(), phrase_ends: Vec::new(), level: Vec::new(), rests: Vec::new() };
        render_song(st, &[s(7)])
    }

    #[test]
    fn a_hundred_presets_with_their_own_names() {
        assert_eq!(all().count(), 100);
        let mut seen = HashSet::new();
        for pr in all() {
            assert!(seen.insert(pr.name.to_lowercase()), "{} is there twice", pr.name);
            assert!(!STYLES.iter().any(|s| s.presets.iter().any(|q| q.name == pr.name)), "{} is a drummer's own", pr.name);
            assert!(pr.name.len() <= 24 && pr.about.len() <= 44, "{} won't fit", pr.name);
            for v in [pr.complexity, pr.loudness, pr.fills, pr.fill_complexity, pr.hat_open, pr.ghost, pr.variation, pr.dynamics] {
                assert!((0.0..=1.0).contains(&v), "{}: {v}", pr.name);
            }
            assert!((-1.0..=1.0).contains(&pr.push));
            for v in [pr.kick_snare, pr.hat, pr.cymbals, pr.toms, pr.perc.map(|p| p.1)] {
                assert!(v.is_none_or(|v| v <= 4), "{}", pr.name);
            }
        }
    }

    /// Two presets are different parts: usually a quarter of the playing or more
    /// differs, and never less than a tenth, whoever the drummer is.
    #[test]
    fn every_preset_is_a_different_part() {
        let mut close: HashMap<(&str, &str), Vec<(f32, &str)>> = HashMap::new();
        for st in STYLES {
            let parts: Vec<(&Preset, HashMap<(u32, u8), (f32, u32)>)> = all()
                .map(|pr| (pr, play(st, pr).iter().map(|e| (((e.tick + 30) / 60, e.piece as u8), (e.vel as f32 / 127.0, e.tick))).collect()))
                .collect();
            for (i, (a, pa)) in parts.iter().enumerate() {
                assert!(!pa.is_empty(), "{} {} is silent", st.drummer, a.name);
                for (b, pb) in &parts[i + 1..] {
                    // how much of the two parts differs, 0 = nothing
                    let (mut diff, mut sum) = (0.0f32, 0.0f32);
                    for k in pa.keys().chain(pb.keys().filter(|k| !pa.contains_key(k))) {
                        let ((x, tx), (y, ty)) = (pa.get(k).copied().unwrap_or((0.0, 0)), pb.get(k).copied().unwrap_or((0.0, 0)));
                        // a stroke swung somewhere else is heard as another rhythm
                        diff += if tx.abs_diff(ty) >= 18 { x.max(y) } else { (x - y).abs() };
                        sum += x.max(y);
                    }
                    close.entry((a.name, b.name)).or_default().push((diff / sum, st.drummer));
                }
            }
        }
        let mut alike = 0;
        for (k, v) in close.iter_mut() {
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            // a couple of drummers have few patterns to choose from
            let (least, usual) = (v[0], v[v.len() / 2].0);
            if least.0 < 0.1 || usual < 0.25 {
                println!("CLOSE usual {usual:.2} least {:.2} ({}) {k:?}", least.0, least.1);
                alike += 1;
            }
        }
        assert_eq!(alike, 0, "pairs are too alike");
    }

    /// The descriptions are true.
    #[test]
    fn they_play_what_they_say() {
        let hat = |p: Piece| matches!(p, Piece::HatClosed | Piece::HatOpen | Piece::HatHalf);
        let ride = |p: Piece| matches!(p, Piece::Ride | Piece::RideBell);
        let tom = |p: Piece| matches!(p, Piece::TomHigh | Piece::TomMid | Piece::TomFloor);
        let find = |name: &str| all().find(|p| p.name == name).unwrap();
        for st in STYLES {
            let who = st.drummer;
            // the fill at the end may go anywhere, so look at the bars before it
            let count = |name: &str, f: &dyn Fn(Piece) -> bool| {
                play(st, find(name)).iter().filter(|e| e.tick >= 1920 && e.tick < 6 * 1920 && f(e.piece)).count()
            };
            for (_, list) in LIBRARY {
                for pr in list.iter() {
                    if pr.hat.is_some() && pr.loudness < 0.9 {
                        assert!(count(pr.name, &hat) >= 5, "{who} {}: no hats", pr.name);
                    }
                    if pr.hat.is_none() && pr.cymbals.is_some() && pr.loudness < 0.9 {
                        assert!(count(pr.name, &ride) >= 5, "{who} {}: no ride", pr.name);
                    }
                    if pr.toms.is_some_and(|t| t >= 3) {
                        assert!(count(pr.name, &tom) >= 5, "{who} {}: no toms", pr.name);
                    }
                }
            }
            assert_eq!(count("Closed & Close", &|p| matches!(p, Piece::HatHalf | Piece::HatOpen)), 0, "{who}");
            assert_eq!(count("Tight Chorus", &|p| matches!(p, Piece::HatHalf | Piece::HatOpen)), 0, "{who}");
            assert_eq!(count("Shaker First", &|p| p != Piece::Shaker), 0, "{who}");
            assert_eq!(count("Congas Alone", &|p| !matches!(p, Piece::CongaHi | Piece::CongaLo)), 0, "{who}");
            assert_eq!(count("Hats Alone", &|p| matches!(p, Piece::Kick | Piece::Snare)), 0, "{who}");
            assert!(count("Crash Rider", &|p| p == Piece::Crash) >= 15, "{who}");
        }
    }

    #[test]
    fn a_preset_leaves_the_rest_of_the_section_alone() {
        let st = &STYLES[0];
        let mut perf = Perf::for_style(st);
        (perf.crash_entry, perf.count_in, perf.ending, perf.follow_rhythm) = (false, true, Ending::Stop, true);
        (perf.natural, perf.hats_fills) = (true, false);
        let pr = &LIBRARY[0].1[0];
        assert!(!pr.is_on(&perf, st));
        pr.apply(&mut perf, st);
        assert!(pr.is_on(&perf, st));
        assert!(!perf.crash_entry && perf.count_in && perf.ending == Ending::Stop && perf.follow_rhythm);
        assert!(perf.natural && !perf.hats_fills);
        // coming from another preset leaves nothing of it behind
        let mut other = perf.clone();
        for p in all() {
            p.apply(&mut other, st);
        }
        pr.apply(&mut other, st);
        assert!(pr.is_on(&other, st) && other.perc.on == perf.perc.on && other.swing16 == perf.swing16);
    }
}
