//! Drum kits in other samplers' formats: DrumGizmo (multi-microphone XML
//! kits), Hydrogen (`drumkit.xml`) and SFZ. Each becomes named instruments
//! with their recordings and loudness levels; `samples` builds the kit.

use super::{classify, Groups, Mix, Src, AUDIO_EXT};
use crate::groove::Piece;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A kit found in `folder`: its instruments, its name, and whether its
/// recordings are mixed down from many microphones (so need levelling).
pub(super) struct Found {
    pub groups: Groups,
    pub name: String,
    pub normalize: bool,
}

/// Look for a kit description in `folder` (or one level below it).
pub(super) fn find(folder: &Path) -> Result<Option<Found>, String> {
    let mut dirs = vec![folder.to_path_buf()];
    if let Ok(rd) = std::fs::read_dir(folder) {
        let mut sub: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        sub.sort();
        dirs.extend(sub);
    }
    for d in &dirs {
        if let Some(f) = drumgizmo_file(d) {
            return drumgizmo(&f).map(Some);
        }
        let h = d.join("drumkit.xml");
        if h.is_file() && read(&h).map(|t| t.contains("<drumkit_info")).unwrap_or(false) {
            return hydrogen(&h).map(Some);
        }
        if let Some(f) = files_with_ext(d, "sfz").into_iter().next() {
            return sfz(&f).map(Some);
        }
    }
    Ok(None)
}

fn read(p: &Path) -> Result<String, String> {
    std::fs::read_to_string(p).map_err(|e| format!("can't read {}: {e}", p.display()))
}

fn files_with_ext(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case(ext))).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn push(groups: &mut Groups, base: &str, piece: Piece, level: f32, src: Src) {
    groups.entry(base.to_string()).or_insert((piece, Vec::new())).1.push((level.clamp(0.02, 1.0), src));
}

/// The name a kit's own instrument goes by, made friendly for `classify`.
fn piece_for(name: &str) -> Option<Piece> {
    let l = name.to_lowercase();
    // brushes, hand-muted and stopped cymbals, rim-shots: not the everyday stroke
    if ["whisker", "brush", "rest", "stopped", "rimshot", "mute"].iter().any(|w| l.contains(w)) {
        return None;
    }
    let l = l.replace("kdrum", "kick").replace("ftom", "floortom");
    classify(&l)
}

// ---------------------------------------------------------------- DrumGizmo

/// The kit XML in a DrumGizmo kit folder: the "full" or "default" variant
/// if there are several (DRSKit_full.xml, CrocellKit_default.xml, ...).
fn drumgizmo_file(dir: &Path) -> Option<PathBuf> {
    let kits: Vec<PathBuf> = files_with_ext(dir, "xml")
        .into_iter()
        .filter(|p| std::fs::read_to_string(p).map(|t| t.contains("<drumkit") && !t.contains("<drumkit_info")).unwrap_or(false))
        .collect();
    let named = |w: &str| kits.iter().find(|p| p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.to_lowercase().contains(w))).cloned();
    named("full").or_else(|| named("default")).or_else(|| kits.first().cloned())
}

/// Where a microphone sits in the stereo picture: overheads and room mics
/// left/right by their name, close mics in the middle.
fn mic_gains(ch: &str) -> (f32, f32) {
    let l = ch.to_lowercase();
    let room = l.starts_with("amb") || l.starts_with("oh") || l.contains("room") || l.contains("overhead");
    let left = ch.ends_with('L') || l.ends_with("left") || l.ends_with("_l");
    let right = ch.ends_with('R') || l.ends_with("right") || l.ends_with("_r");
    let g = if room { 1.0 } else { 0.6 };
    if left {
        (g, g * 0.15)
    } else if right {
        (g * 0.15, g)
    } else {
        (g * 0.7, g * 0.7)
    }
}

fn drumgizmo(kit: &Path) -> Result<Found, String> {
    let dir = kit.parent().unwrap_or(Path::new("."));
    let text = read(kit)?;
    let doc = roxmltree::Document::parse(&text).map_err(|e| format!("{}: {e}", kit.display()))?;
    let root = doc.root_element();
    let mut name = root.attribute("name").unwrap_or("DrumGizmo kit").to_string();
    if let Some(d) = root.attribute("description") && !d.is_empty() && d != name && d.len() <= 40 {
        name = d.to_string();
    }
    let mut groups = Groups::new();
    for inst in root.descendants().filter(|n| n.has_tag_name("instrument")) {
        let (Some(iname), Some(file)) = (inst.attribute("name"), inst.attribute("file")) else { continue };
        let Some(piece) = piece_for(iname) else { continue };
        let ipath = dir.join(file);
        let Ok(itext) = std::fs::read_to_string(&ipath) else { continue };
        let Ok(idoc) = roxmltree::Document::parse(&itext) else { continue };
        let idir = ipath.parent().unwrap_or(dir);
        let mut hits: Vec<(f32, PathBuf, Mix)> = Vec::new();
        for smp in idoc.descendants().filter(|n| n.has_tag_name("sample")) {
            let power: f32 = smp.attribute("power").and_then(|p| p.parse().ok()).unwrap_or(1.0);
            let mut file: Option<PathBuf> = None;
            let mut mix = Vec::new();
            for af in smp.children().filter(|n| n.has_tag_name("audiofile")) {
                let (Some(f), Some(ch)) = (af.attribute("file"), af.attribute("channel")) else { continue };
                let fc: usize = af.attribute("filechannel").and_then(|c| c.parse().ok()).unwrap_or(1);
                let p = idir.join(f);
                // one hit = one multichannel file in every DrumGizmo kit seen;
                // a hit spread over several files keeps the first file's mics
                if file.as_ref().is_some_and(|x| *x != p) {
                    continue;
                }
                file = Some(p);
                let (gl, gr) = mic_gains(ch);
                mix.push((fc.saturating_sub(1), gl, gr));
            }
            if let Some(f) = file {
                hits.push((power, f, Arc::new(mix)));
            }
        }
        let maxp = hits.iter().map(|h| h.0).fold(0.0f32, f32::max).max(1e-9);
        for (power, f, mix) in hits {
            // power is energy: the level is its square root, loudest = 1
            push(&mut groups, iname, piece, (power / maxp).sqrt(), Src::Mix(f, mix));
        }
    }
    if groups.is_empty() {
        return Err(format!("{}: no drums this can use", kit.display()));
    }
    Ok(Found { groups, name, normalize: true })
}

// ----------------------------------------------------------------- Hydrogen

fn hydrogen(xml: &Path) -> Result<Found, String> {
    let dir = xml.parent().unwrap_or(Path::new("."));
    let text = read(xml)?;
    let doc = roxmltree::Document::parse(&text).map_err(|e| format!("{}: {e}", xml.display()))?;
    let root = doc.root_element();
    let child_text = |n: roxmltree::Node, tag: &str| n.children().find(|c| c.has_tag_name(tag)).and_then(|c| c.text()).map(|t| t.trim().to_string());
    let name = child_text(root, "name").unwrap_or_else(|| "Hydrogen kit".into());
    let mut groups = Groups::new();
    for inst in root.descendants().filter(|n| n.has_tag_name("instrument")) {
        let Some(iname) = child_text(inst, "name") else { continue };
        let Some(piece) = piece_for(&iname) else { continue };
        let mut any = false;
        for layer in inst.descendants().filter(|n| n.has_tag_name("layer")) {
            let Some(f) = child_text(layer, "filename") else { continue };
            let lo: f32 = child_text(layer, "min").and_then(|v| v.parse().ok()).unwrap_or(0.0);
            let hi: f32 = child_text(layer, "max").and_then(|v| v.parse().ok()).unwrap_or(1.0);
            push(&mut groups, &iname, piece, (lo + hi) / 2.0, Src::File(dir.join(f)));
            any = true;
        }
        // old Hydrogen kits: one file per instrument, no layers
        if !any && let Some(f) = child_text(inst, "filename") {
            push(&mut groups, &iname, piece, 0.7, Src::File(dir.join(f)));
        }
    }
    if groups.is_empty() {
        return Err(format!("{}: no drums this can use", xml.display()));
    }
    Ok(Found { groups, name, normalize: false })
}

// ---------------------------------------------------------------------- SFZ

/// The drum a General MIDI note plays (with GM's second kick, second snare
/// and extra toms and cymbals folded onto Session Drummer's pieces).
pub fn gm_piece(note: u8) -> Option<Piece> {
    Some(match note {
        35 => Piece::Kick,
        40 => Piece::Snare,
        41 => Piece::TomFloor,
        45 => Piece::TomMid,
        48 => Piece::TomHigh,
        57 => Piece::Crash,
        59 => Piece::Ride,
        46 => Piece::HatOpen,
        n => return Piece::ALL.iter().copied().find(|p| p.note() == n && *p != Piece::HatHalf),
    })
}

/// "c4" / "C#3" / "60" -> MIDI note (SFZ: middle C, c4, is 60).
fn note_num(v: &str) -> Option<u8> {
    if let Ok(n) = v.parse::<i32>() {
        return u8::try_from(n).ok();
    }
    let b = v.to_lowercase();
    let mut c = b.chars();
    let base = match c.next()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let rest: String = c.collect();
    let (acc, oct) = if let Some(r) = rest.strip_prefix('#') {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('b') {
        (-1, r)
    } else {
        (0, rest.as_str())
    };
    let oct: i32 = oct.parse().ok()?;
    u8::try_from((oct + 1) * 12 + base + acc).ok()
}

/// Expand `#include` and `#define`, drop comments.
fn sfz_text(path: &Path, defs: &mut Vec<(String, String)>, depth: u32) -> String {
    let Ok(raw) = std::fs::read_to_string(path) else { return String::new() };
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut out = String::new();
    for line in raw.lines() {
        let line = match line.find("//") {
            Some(i) => &line[..i],
            None => line,
        };
        let t = line.trim();
        if let Some(r) = t.strip_prefix("#define") {
            let mut it = r.split_whitespace();
            if let (Some(k), Some(v)) = (it.next(), it.next()) {
                defs.push((k.to_string(), v.to_string()));
                defs.sort_by_key(|d| std::cmp::Reverse(d.0.len())); // $LONG before $L
            }
            continue;
        }
        let mut line = line.to_string();
        for (k, v) in defs.iter() {
            line = line.replace(k.as_str(), v);
        }
        if let Some(r) = line.trim().strip_prefix("#include") {
            let f = r.trim().trim_matches('"');
            if depth < 6 {
                out += &sfz_text(&dir.join(f), defs, depth + 1);
            }
            continue;
        }
        out += &line;
        out.push('\n');
    }
    out
}

/// Split SFZ text into headers and their opcodes. Values may hold spaces
/// (sample=My Kit/Snare 1.wav) and run until the next `name=` or header.
fn sfz_parse(text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find('<') {
        let Some(j) = rest[i..].find('>') else { break };
        let header = rest[i + 1..i + j].trim().to_lowercase();
        let after = &rest[i + j + 1..];
        let end = after.find('<').unwrap_or(after.len());
        let body = &after[..end];
        let mut ops = Vec::new();
        // positions of `name=` at the start or after whitespace
        let bytes = body.as_bytes();
        let mut starts = Vec::new();
        let mut k = 0;
        while k < bytes.len() {
            if (k == 0 || bytes[k - 1].is_ascii_whitespace()) && (bytes[k].is_ascii_alphanumeric() || bytes[k] == b'_') {
                let mut e = k;
                while e < bytes.len() && (bytes[e].is_ascii_alphanumeric() || bytes[e] == b'_') {
                    e += 1;
                }
                if e < bytes.len() && bytes[e] == b'=' {
                    starts.push((k, e));
                    k = e + 1;
                    continue;
                }
            }
            k += 1;
        }
        for (n, &(a, e)) in starts.iter().enumerate() {
            let vend = starts.get(n + 1).map(|s| s.0).unwrap_or(body.len());
            ops.push((body[a..e].to_lowercase(), body[e + 1..vend].trim().to_string()));
        }
        out.push((header, ops));
        rest = &after[end..];
    }
    out
}

fn sfz(path: &Path) -> Result<Found, String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut defs = Vec::new();
    let text = sfz_text(path, &mut defs, 0);
    let mut control: Vec<(String, String)> = Vec::new();
    let mut global: Vec<(String, String)> = Vec::new();
    let mut master: Vec<(String, String)> = Vec::new();
    let mut group: Vec<(String, String)> = Vec::new();
    let mut groups = Groups::new();
    for (h, ops) in sfz_parse(&text) {
        match h.as_str() {
            "control" => control.extend(ops),
            "global" => {
                global = ops;
                master.clear();
                group.clear();
            }
            "master" => {
                master = ops;
                group.clear();
            }
            "group" => group = ops,
            "region" => {
                let get = |k: &str| {
                    ops.iter().chain(&group).chain(&master).chain(&global).chain(&control).find(|o| o.0 == k).map(|o| o.1.as_str())
                };
                if get("trigger").is_some_and(|t| t != "attack" && t != "first" && t != "legato") {
                    continue;
                }
                let Some(sample) = get("sample") else { continue };
                if sample.starts_with('*') {
                    continue; // built-in oscillators
                }
                let default_path = get("default_path").unwrap_or("");
                let rel = format!("{default_path}{sample}").replace('\\', "/");
                let file = dir.join(&rel);
                let ok_ext = file.extension().and_then(|x| x.to_str()).is_some_and(|x| AUDIO_EXT.contains(&x.to_lowercase().as_str()));
                if !ok_ext {
                    continue;
                }
                let key = get("key").or_else(|| get("pitch_keycenter")).or_else(|| get("lokey")).and_then(note_num);
                let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                let piece = key.and_then(gm_piece).or_else(|| piece_for(stem)).or_else(|| piece_for(&rel));
                let Some(piece) = piece else { continue };
                let lo: f32 = get("lovel").and_then(|v| v.parse().ok()).unwrap_or(1.0);
                let hi: f32 = get("hivel").and_then(|v| v.parse().ok()).unwrap_or(127.0);
                let base = match key {
                    Some(k) => format!("note {k}"),
                    None => stem.to_string(),
                };
                push(&mut groups, &base, piece, (lo + hi) / 2.0 / 127.0, Src::File(file));
            }
            _ => {}
        }
    }
    if groups.is_empty() {
        return Err(format!("{}: no drums this can use", path.display()));
    }
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("SFZ kit").replace(['_', '-'], " ");
    Ok(Found { groups, name, normalize: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sfz_notes_and_values_with_spaces() {
        assert_eq!(note_num("c4"), Some(60));
        assert_eq!(note_num("C#2"), Some(37));
        assert_eq!(note_num("36"), Some(36));
        let p = sfz_parse("<group> lovel=1 hivel=64 <region> sample=My Kit/Snare 1.wav key=38\n<region>sample=k.wav key=c2");
        assert_eq!(p.len(), 3);
        assert_eq!(p[1].1[0], ("sample".into(), "My Kit/Snare 1.wav".into()));
        assert_eq!(p[2].1[1], ("key".into(), "c2".into()));
        assert_eq!(gm_piece(36), Some(Piece::Kick));
        assert_eq!(gm_piece(46), Some(Piece::HatOpen));
    }

    /// A tiny mono 16-bit WAV: a decaying 200 Hz tone at `amp`.
    fn wav(path: &Path, amp: f32) {
        let n = 4410u32;
        let mut b = Vec::new();
        b.extend(b"RIFF");
        b.extend((36 + n * 2).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(44100u32.to_le_bytes());
        b.extend((44100u32 * 2).to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend((n * 2).to_le_bytes());
        for i in 0..n {
            let t = i as f32 / 44100.0;
            let x = amp * (t * 200.0 * std::f32::consts::TAU).sin() * (-t * 30.0).exp();
            b.extend(((x * 32767.0) as i16).to_le_bytes());
        }
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b).unwrap();
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sd-kit-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn loads_an_sfz_kit() {
        let d = tmp("sfz");
        wav(&d.join("Samples/kick.wav"), 0.9);
        wav(&d.join("Samples/sn soft.wav"), 0.3);
        wav(&d.join("Samples/sn hard.wav"), 0.9);
        wav(&d.join("Samples/hat.wav"), 0.5);
        std::fs::write(d.join("Samples/hat.sfz"), "<region> sample=hat.wav key=42\n").unwrap();
        std::fs::write(
            d.join("My_Kit.sfz"),
            "// test kit\n#define $SN 38\n<control> default_path=Samples/\n<region> sample=kick.wav key=c2\n\
             <group> key=$SN <region> sample=sn soft.wav lovel=1 hivel=64 <region> sample=sn hard.wav lovel=65 hivel=127\n\
             <region> sample=sn hard.wav key=38 trigger=release\n",
        )
        .unwrap();
        let k = crate::samples::load(&d).unwrap();
        assert_eq!(k.name, "My Kit");
        assert!(k.has(Piece::Kick) && k.has(Piece::Snare));
        assert_eq!(k.pieces[Piece::Snare.idx()].len(), 2, "two velocity layers");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn loads_a_hydrogen_kit() {
        let d = tmp("h2");
        wav(&d.join("kick.wav"), 0.9);
        wav(&d.join("snare_1.wav"), 0.4);
        wav(&d.join("snare_2.wav"), 0.9);
        wav(&d.join("hh.flac.wav"), 0.5);
        std::fs::write(
            d.join("drumkit.xml"),
            r#"<?xml version="1.0"?><drumkit_info xmlns="http://www.hydrogen-music.org/drumkit"><name>Test Kit</name><instrumentList>
            <instrument><id>0</id><name>Kick</name><instrumentComponent><layer><filename>kick.wav</filename><min>0</min><max>1</max></layer></instrumentComponent></instrument>
            <instrument><id>1</id><name>Snare Jazz</name><instrumentComponent>
              <layer><filename>snare_1.wav</filename><min>0</min><max>0.5</max></layer>
              <layer><filename>snare_2.wav</filename><min>0.5</min><max>1</max></layer></instrumentComponent></instrument>
            <instrument><id>2</id><name>Hat Closed</name><filename>hh.flac.wav</filename></instrument>
            </instrumentList></drumkit_info>"#,
        )
        .unwrap();
        let k = crate::samples::load(&d).unwrap();
        assert_eq!(k.name, "Test Kit");
        assert_eq!(k.pieces[Piece::Snare.idx()].len(), 2);
        assert!(k.has(Piece::Kick) && k.has(Piece::HatClosed));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn drumgizmo_names() {
        assert_eq!(piece_for("Kdrum_with_contact"), Some(Piece::Kick));
        assert_eq!(piece_for("FTom1"), Some(Piece::TomFloor));
        assert_eq!(piece_for("Tom1"), Some(Piece::TomHigh));
        assert_eq!(piece_for("Hihat_semi_open"), Some(Piece::HatHalf));
        assert_eq!(piece_for("Snare_whisker"), None);
        assert_eq!(piece_for("CrashLStopped"), None);
        assert_eq!(mic_gains("AmbL").0 > mic_gains("AmbL").1, true);
        assert_eq!(mic_gains("OHRight").1 > mic_gains("OHRight").0, true);
    }
}
