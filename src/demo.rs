//! `--demo <dir> [name,name…]`: render each drummer's verse + chorus to a WAV
//! file with the built-in kit, for listening tests without a DAW.

use crate::groove::*;
use crate::ui::default_song;
use std::path::Path;
use std::sync::Arc;

/// The song the app starts with for this drummer, presets applied the same way.
pub fn song_for(st: &Style) -> Vec<Section> {
    let mut sections = default_song(st);
    for sec in sections.iter_mut() {
        let i = match sec.name.as_str() {
            "Intro" => 3,
            "Verse" => 0,
            "Chorus" => 1,
            "Bridge" => 2,
            _ => 5,
        };
        // the preset gives the drummer's character; the section keeps its own
        // level, so every demo has a quiet verse and a loud chorus
        let loud = sec.perf.loudness;
        apply_preset(&mut sec.perf, &st.presets[i]);
        let pl = sec.perf.loudness;
        sec.perf.loudness = match i {
            0 => loud.min(pl),
            1 => loud.max(pl),
            _ => loud,
        };
    }
    sections
}

pub fn run(dir: &Path, only: Option<&str>, meter: Meter) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // SESSION_DRUMMER_KIT=<folder> renders with that kit instead of the built-in one
    let kit = Arc::new(match std::env::var_os("SESSION_DRUMMER_KIT") {
        Some(d) => crate::samples::load(Path::new(&d))?,
        None => crate::samples::load_builtin()?,
    });
    let sr = 44100.0f32;
    for st in STYLES {
        if let Some(o) = only
            && !o.split(',').any(|n| n.eq_ignore_ascii_case(st.drummer)) {
                continue;
            }
        // verse, chorus, verse, then a one-bar band stop so the kit rings out
        let mut sections: Vec<Section> = song_for(st).into_iter().skip(1).take(3).collect();
        let mut end = sections[1].clone();
        end.name = "End".into();
        end.bars = 1;
        end.perf.ending = Ending::Stop;
        sections.push(end);
        for s in sections.iter_mut() {
            s.meter = meter;
        }
        let evs = render_song(st, &sections);
        let end = song_ticks(&sections);
        let tpsec = st.tempo as f64 / 60.0 * PPQ as f64; // ticks per second
        let total = ((end as f64 / tpsec) + 7.0) * sr as f64;
        let mut k = crate::synth::Kit::new();
        k.samples = Some(kit.clone());
        k.big = st.big_snare;
        let era = 3;
        let mut wav = hound::WavWriter::create(
            dir.join(format!("{:02}-{}-{}.wav", STYLES.iter().position(|s| s.drummer == st.drummer).unwrap_or(0) + 1, st.drummer, st.genre.replace(['&', ' '], ""))),
            hound::WavSpec { channels: 2, sample_rate: sr as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int },
        )
        .map_err(|e| e.to_string())?;
        let mut next = 0;
        for i in 0..total as usize {
            let tick = i as f64 / sr as f64 * tpsec;
            while next < evs.len() && (evs[next].tick as f64) <= tick {
                k.trigger(evs[next].piece, evs[next].vel, 0, era);
                next += 1;
            }
            let (l, r) = k.next(sr, era);
            wav.write_sample((l * 0.9).clamp(-1.0, 1.0).mul_add(32767.0, 0.0) as i16).ok();
            wav.write_sample((r * 0.9).clamp(-1.0, 1.0).mul_add(32767.0, 0.0) as i16).ok();
        }
        wav.finalize().map_err(|e| e.to_string())?;
        let mid = crate::midifile::write(&evs, (0, end), st.tempo, st.drummer, &meter_changes(&sections, (0, end)), &crate::groove::gm_map());
        std::fs::write(dir.join(format!("{}.mid", st.drummer)), mid).ok();
        println!("{} ({}): {} notes", st.drummer, st.genre, evs.len());
    }
    Ok(())
}

/// Every cymbal, soft then hard, two seconds apart: for judging how they sound.
pub fn cymbals(path: &Path) -> Result<(), String> {
    use crate::groove::Piece;
    let kit = Arc::new(crate::samples::load_builtin()?);
    let sr = 44100.0f32;
    let mut k = crate::synth::Kit::new();
    k.samples = Some(kit);
    let hits = [Piece::Crash, Piece::China, Piece::Splash, Piece::Ride, Piece::China, Piece::China];
    let mut wav = hound::WavWriter::create(path, hound::WavSpec { channels: 2, sample_rate: sr as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int })
        .map_err(|e| e.to_string())?;
    let gap = (2.0 * sr) as usize;
    let total = gap * (hits.len() * 2 + 1);
    for i in 0..total {
        if i % gap == 0 && i / gap < hits.len() * 2 {
            let n = i / gap;
            k.trigger(hits[n / 2], if n % 2 == 0 { 70 } else { 115 }, 0, 3);
        }
        let (l, r) = k.next(sr, 3);
        wav.write_sample((l * 0.9).clamp(-1.0, 1.0).mul_add(32767.0, 0.0) as i16).ok();
        wav.write_sample((r * 0.9).clamp(-1.0, 1.0).mul_add(32767.0, 0.0) as i16).ok();
    }
    wav.finalize().map_err(|e| e.to_string())
}
