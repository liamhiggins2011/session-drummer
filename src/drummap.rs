//! Automatic MIDI remapping: read a drum plug-in's key map (a text file with one
//! `note name` per line, like "38 Snare Hit" or "48 Racktom 1 Hit") and work out
//! which note each of Session Drummer's drums should be sent on, from the names.

use crate::groove::{gm_map, DrumMap, Piece};

/// A key map read from a file, matched to our drums.
#[derive(Clone, Debug)]
pub struct AutoMap {
    pub name: String,
    pub map: DrumMap,
    /// Drums the file has no sound for; each was sent to its nearest relative
    /// (open hat on the half-open note, cowbell on the ride bell, ...).
    pub stand_ins: Vec<Piece>,
}

/// Words that mean "not a plain hit": chokes, rolls, controllers, loops, effects.
const SKIP: &[&str] = &[
    "choke", "cc", "fx", "roll", "flam", "ruff", "drag", "sweep", "crescendo", "cresc", "swell", "sequenced",
    "sequence", "seq", "groove", "count", "count-ins", "metronome", "mute", "muted", "{mute}", "brush", "brushfx",
    "position", "trigger", "ghost", "buzz", "scratch", "gliss", "swirl",
];
/// Words that say nothing about which sound it is.
const NEUTRAL: &[&str] = &["hit", "hits", "center", "cymbal", "drum", "head", "1", "open", "closed", "hi", "hat"];

fn num(words: &[&str]) -> Option<u32> {
    words.iter().find_map(|w| w.parse::<u32>().ok())
}

/// How far a name strays from the plain sound: one point for each extra word,
/// more for alternates and off-centre strikes.
fn extras(words: &[&str], core: &[&str]) -> f32 {
    let mut p = 0.0;
    for w in words {
        if core.contains(w) || NEUTRAL.contains(w) || w.parse::<u32>().is_ok() {
            continue;
        }
        p += match *w {
            "alternative" | "alt" | "alternate" => 3.0,
            // a plain "hit" beats the same cymbal's "bow" or "tip" line
            "tip" | "bow" => 0.1,
            "edge" | "shank" | "shaft" | "left" | "right" | "rim" | "rimshot" | "click" => 2.0,
            _ => 1.0,
        };
    }
    p
}

/// A tom's head hit: (is a floor tom, its number or position, how plain the name is).
#[derive(Clone, Copy)]
struct Tom {
    floor: bool,
    /// numbered "Tom 1".."Tom 4": kits count them either way, so order by pitch
    by_pitch: bool,
    rank: f32,
    note: u8,
    score: f32,
}

/// What one line of a key map can stand for, with a score (lower = better).
fn classify(words: &[&str], toms: &mut Vec<Tom>, note: u8) -> Vec<(Piece, f32)> {
    let has = |w: &str| words.contains(&w);
    if words.iter().any(|w| SKIP.contains(w)) {
        return vec![];
    }
    let n = num(words);
    let nth = |step: f32| n.map(|n| (n.max(1) - 1) as f32 * step).unwrap_or(0.0);
    let mut out = Vec::new();
    if has("hat") || has("hihat") || has("hi-hat") || has("hh") {
        if has("pedal") || has("foot") {
            if !has("splash") {
                out.push((Piece::HatPedal, extras(words, &["pedal", "foot"])));
            }
        } else if has("closed") || has("tight") {
            let t = if has("tight") { 0.5 } else { 0.0 };
            out.push((Piece::HatClosed, t + extras(words, &["closed", "tight"])));
        } else if has("half") || has("loose") || has("semi") {
            out.push((Piece::HatHalf, extras(words, &["half", "loose", "semi", "open"])));
        } else if has("open") {
            let e = extras(words, &["open"]);
            // a little open reads as half-open, a lot open as open
            let k = n.unwrap_or(2) as f32;
            out.push((Piece::HatHalf, 1.0 + (k - 1.0) * 0.5 + e));
            out.push((Piece::HatOpen, (k - 2.0).abs() * 0.4 + e));
        }
        return out;
    }
    if has("ride") {
        if has("bell") {
            out.push((Piece::RideBell, nth(0.6) + extras(words, &["ride", "bell"])));
        } else {
            out.push((Piece::Ride, nth(0.6) + extras(words, &["ride"])));
        }
        return out;
    }
    for (w, p) in [("crash", Piece::Crash), ("china", Piece::China)] {
        if has(w) {
            return vec![(p, nth(0.6) + extras(words, &[w]))];
        }
    }
    if has("splash") {
        return vec![(Piece::Splash, nth(0.6) + extras(words, &["splash"]))];
    }
    if has("kick") || (has("bass") && has("drum")) {
        return vec![(Piece::Kick, nth(1.0) + extras(words, &["kick", "bass"]))];
    }
    if has("sidestick") || has("sidestroke") || ((has("side") || has("cross")) && (has("stick") || has("sticks"))) {
        return vec![(Piece::SideStick, extras(words, &["snare", "sidestick", "sidestroke", "side", "cross", "stick", "sticks"]))];
    }
    if has("snare") {
        if !(has("rim") || has("rimshot") || has("click") || has("edge") || has("off") || has("wires") || has("snares")) {
            out.push((Piece::Snare, nth(1.0) + extras(words, &["snare"])));
        }
        return out;
    }
    if has("clap") || has("claps") || has("handclap") {
        return vec![(Piece::Clap, extras(words, &["clap", "claps", "handclap", "hand"]))];
    }
    if has("tambourine") || has("tamb") {
        return vec![(Piece::Tambourine, extras(words, &["tambourine", "tamb"]))];
    }
    if has("shaker") || has("maracas") || has("shake") {
        return vec![(Piece::Shaker, extras(words, &["shaker", "maracas", "shake"]))];
    }
    if has("cowbell") || (has("cow") && has("bell")) {
        return vec![(Piece::Cowbell, extras(words, &["cowbell", "cow", "bell"]))];
    }
    if has("conga") {
        let lo = has("low") || has("lo");
        let core = &["conga", "low", "lo", "high", "hi", "open", "slap"];
        return vec![(if lo { Piece::CongaLo } else { Piece::CongaHi }, extras(words, core))];
    }
    let floor = has("floortom") || has("floor");
    // "CHTom1" and the like: a numbered tom with no rack/floor word
    let chtom = words.iter().any(|w| w.starts_with("chtom") || w.starts_with("tom") && w[3..].parse::<u32>().is_ok());
    if floor || has("racktom") || has("rack") || has("tom") || has("toms") || chtom {
        if has("rim") || has("rimshot") || has("roto") || has("shell") {
            return out;
        }
        let mut by_pitch = false;
        let rank = if has("high") || has("hi") {
            1.0
        } else if has("mid") {
            2.0
        } else if has("low") {
            // a plain "low tom" sits under the racks
            toms.push(Tom { floor: true, by_pitch: false, rank: 1.0, note, score: extras(words, &["tom", "low"]) });
            return out;
        } else if floor || has("racktom") || has("rack") {
            n.unwrap_or(1) as f32
        } else {
            by_pitch = true;
            let glued = words.iter().find_map(|w| {
                let d = w.trim_start_matches(|c: char| !c.is_ascii_digit());
                (w.contains("tom") && !d.is_empty()).then(|| d.parse::<u32>().ok()).flatten()
            });
            n.or(glued).unwrap_or(1) as f32
        };
        let core = &["floortom", "floor", "racktom", "rack", "tom", "toms", "high", "mid"];
        let chcore: Vec<&str> = words.iter().copied().filter(|w| w.contains("tom")).collect();
        let score = extras(words, core) - if chcore.iter().any(|w| !core.contains(w)) { 1.0 } else { 0.0 };
        toms.push(Tom { floor, by_pitch, rank, note, score });
    }
    out
}

/// Read a key map. `None` if it doesn't look like a drum kit (no kick or snare).
pub fn parse(text: &str, fallback_name: &str) -> Option<AutoMap> {
    let mut name = fallback_name.to_string();
    let mut best: [Option<(f32, u8)>; crate::groove::NPIECE] = [None; crate::groove::NPIECE];
    let mut toms: Vec<Tom> = Vec::new();
    let gm = gm_map();
    let mut offer = |p: Piece, score: f32, note: u8| {
        let i = p.idx();
        // ties go to the General MIDI note, then to the first line
        let better = match best[i] {
            None => true,
            Some((s, n)) => score < s - 1e-4 || ((score - s).abs() < 1e-4 && note == gm[i] && n != gm[i]),
        };
        if better {
            best[i] = Some((score, note));
        }
    };
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if let Some(rest) = line.strip_prefix('#') {
            if let Some(n) = rest.trim().strip_prefix("name:") {
                if !n.trim().is_empty() {
                    name = n.trim().to_string();
                }
            }
            continue;
        }
        let Some((note, label)) = line.split_once(|c: char| c.is_whitespace() || c == '=' || c == ',' || c == '\t') else {
            continue;
        };
        let Ok(note) = note.trim().parse::<u8>() else { continue };
        if note > 127 {
            continue;
        }
        let lower = label.trim().to_lowercase().replace(['(', ')', '-', '_'], " ");
        let words: Vec<&str> = lower.split_whitespace().collect();
        for (p, s) in classify(&words, &mut toms, note) {
            offer(p, s, note);
        }
    }
    // toms: keep the plainest hit per drum, highest first
    let pick = |floor: bool| {
        let mut v: Vec<Tom> = Vec::new();
        for t in toms.iter().filter(|t| t.floor == floor) {
            match v.iter_mut().find(|o| o.rank == t.rank && o.by_pitch == t.by_pitch) {
                Some(o) if t.score < o.score || (t.score == o.score && gm.contains(&t.note) && !gm.contains(&o.note)) => *o = *t,
                Some(_) => {}
                None => v.push(*t),
            }
        }
        if v.iter().any(|t| t.by_pitch) {
            v.sort_by(|a, b| b.note.cmp(&a.note));
        } else {
            v.sort_by(|a, b| a.rank.total_cmp(&b.rank));
        }
        v.into_iter().map(|t| t.note).collect::<Vec<u8>>()
    };
    let racks = pick(false);
    let floors = pick(true);
    let mut set = |p: Piece, n: Option<&u8>| {
        if let Some(&n) = n {
            best[p.idx()] = Some((0.0, n));
        }
    };
    set(Piece::TomHigh, racks.first());
    match (racks.len(), floors.len()) {
        (0 | 1, f) if f >= 2 => {
            set(Piece::TomMid, floors.first());
            set(Piece::TomFloor, floors.get(1));
        }
        (r, 0) if r >= 3 => {
            set(Piece::TomMid, racks.get(r / 2));
            set(Piece::TomFloor, racks.last());
        }
        (r, _) => {
            set(Piece::TomMid, racks.get(r / 2).filter(|_| r >= 2));
            set(Piece::TomFloor, floors.first());
        }
    }
    best[Piece::Kick.idx()].or(best[Piece::Snare.idx()])?;
    // drums the kit lacks play on their nearest relative
    use Piece::*;
    let stand_in: &[(Piece, &[Piece])] = &[
        (Kick, &[]),
        (Snare, &[SideStick, Clap]),
        (HatClosed, &[HatHalf, HatPedal, Ride]),
        (HatHalf, &[HatOpen, HatClosed]),
        (HatOpen, &[HatHalf, HatClosed]),
        (HatPedal, &[HatClosed]),
        (Ride, &[Crash, HatClosed]),
        (RideBell, &[Ride]),
        (Crash, &[China, Ride]),
        (China, &[Crash]),
        (Splash, &[Crash]),
        (SideStick, &[Snare]),
        (Clap, &[Snare]),
        (TomHigh, &[TomMid, TomFloor]),
        (TomMid, &[TomHigh, TomFloor]),
        (TomFloor, &[TomMid, TomHigh]),
        (Cowbell, &[RideBell, Ride]),
        (Tambourine, &[Shaker, HatClosed]),
        (Shaker, &[Tambourine, HatClosed]),
        (CongaHi, &[TomHigh]),
        (CongaLo, &[TomMid, TomFloor]),
    ];
    let found = best;
    let mut map = gm;
    let mut stand_ins = Vec::new();
    for (p, alts) in stand_in {
        if let Some((_, n)) = found[p.idx()] {
            map[p.idx()] = n;
        } else if let Some((_, n)) = alts.iter().find_map(|a| found[a.idx()]) {
            map[p.idx()] = n;
            stand_ins.push(*p);
        } else {
            stand_ins.push(*p);
        }
    }
    Some(AutoMap { name, map, stand_ins })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GM: &str = "# name: General MIDI\n35 Kick 2\n36 Kick\n37 Snare Sidestick\n38 Snare Hit\n39 Clap\n40 Snare 2 Hit\n\
        41 Floortom 2 Hit\n42 Hi Hat Closed\n43 Floortom 1 Hit\n44 Hi Hat Pedal\n45 Racktom 4 Hit\n46 Hi Hat Open 1\n\
        47 Racktom 3 Hit\n48 Racktom 2 Hit\n49 Cymbal Crash 1 Hit\n50 Racktom 1 Hit\n51 Ride 1 Hit\n52 Cymbal China 1 Hit\n\
        53 Ride 1 Bell\n54 Tambourine\n55 Cymbal Splash 1 Hit\n56 Cowbell\n57 Cymbal Crash 2 Hit\n59 Ride 2 Hit\n\
        62 Conga High Mute\n63 Conga High Open\n64 Conga Low\n69 Cabasa\n70 Maracas\n";

    #[test]
    fn general_midi_file_gives_general_midi() {
        let m = parse(GM, "x").unwrap();
        assert_eq!(m.name, "General MIDI");
        assert_eq!(m.map, gm_map(), "stand-ins: {:?}", m.stand_ins);
        assert!(m.stand_ins.is_empty());
    }

    #[test]
    fn slate_style_map() {
        let t = "# name: SSD\n12 Floor Tom 2 Rim\n22 Hi Hat Closed Shank Alternative\n27 Cymbal Crash 3 Choke\n\
            28 Cymbal Crash 3 Hit\n35 Kick Left\n36 Kick\n37 Snare Sidestick\n38 Snare Hit\n41 Floor Tom 2 Hit\n\
            42 Hi Hat Closed Tip\n43 Floor Tom 1 Hit\n44 Hi Hat Pedal\n45 Rack Tom 3 Hit\n47 Rack Tom 2 Hit\n48 Rack Tom 1 Hit\n\
            51 Ride 1 Tip\n53 Ride 1 Bell\n54 Cymbal Crash 1 Choke\n55 Cymbal Crash 1 Hit\n61 Hi Hat Closed Shank\n\
            62 Hi Hat Loose Shank\n68 Hi Hat Loose Tip\n69 Hi Hat Open 1 Tip\n70 Hi Hat Open 2 Tip\n71 Hi Hat Open 3 Tip\n";
        let m = parse(t, "x").unwrap();
        let at = |p: Piece| m.map[p.idx()];
        assert_eq!(at(Piece::Kick), 36);
        assert_eq!(at(Piece::HatClosed), 42);
        assert_eq!(at(Piece::HatHalf), 68);
        assert_eq!(at(Piece::HatOpen), 70);
        assert_eq!(at(Piece::Crash), 55);
        assert_eq!((at(Piece::TomHigh), at(Piece::TomMid), at(Piece::TomFloor)), (48, 47, 43));
        assert!(m.stand_ins.contains(&Piece::Shaker));
    }

    #[test]
    fn not_a_drum_map() {
        assert!(parse("1 Note 1\n2 Note 2\n", "x").is_none());
    }
}

#[cfg(test)]
mod survey {
    /// `DRUMMAP_DIR=folder cargo test survey -- --ignored --nocapture` prints what each file maps to.
    #[test]
    #[ignore]
    fn survey() {
        let Ok(dir) = std::env::var("DRUMMAP_DIR") else { return };
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
        files.sort();
        for f in files {
            let t = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).into_owned();
            match super::parse(&t, "?") {
                None => println!("{:?}: NOT A KIT", f.file_name().unwrap()),
                Some(m) => {
                    let notes: Vec<String> = crate::groove::Piece::ALL.iter().map(|p| format!("{}={}", p.label(), m.map[p.idx()])).collect();
                    println!("{} | {} | stand-ins: {:?}", m.name, notes.join(" "), m.stand_ins);
                }
            }
        }
    }
}
