//! Standard MIDI File export (type 0, channel 10, General MIDI drum notes).

use crate::groove::{DrumMap, Ev, Meter, PPQ};

fn vlq(out: &mut Vec<u8>, mut v: u32) {
    let mut buf = [0u8; 5];
    let mut i = 4;
    buf[i] = (v & 0x7F) as u8;
    v >>= 7;
    while v > 0 {
        i -= 1;
        buf[i] = ((v & 0x7F) as u8) | 0x80;
        v >>= 7;
    }
    out.extend_from_slice(&buf[i..]);
}

pub fn write(events: &[Ev], range: (u32, u32), tempo: f32, name: &str, meters: &[(u32, Meter)], map: &DrumMap) -> Vec<u8> {
    // (tick, order, bytes)  order: time signatures, then note-offs, then note-ons at the same tick
    let mut msgs: Vec<(u32, u8, Vec<u8>)> = Vec::new();
    for &(t, m) in meters.iter().filter(|m| m.0 > 0) {
        let (num, den) = m.midi();
        msgs.push((t, 0, vec![0xFF, 0x58, 0x04, num, den, if m == Meter::SixEight { 36 } else { 24 }, 8]));
    }
    let inside: Vec<&Ev> = events.iter().filter(|e| e.tick >= range.0 && e.tick < range.1).collect();
    for (i, e) in inside.iter().enumerate() {
        let t = e.tick - range.0;
        let n = map[e.piece.idx()];
        // end each note before the next hit on the same drum (flams, rolls), so
        // notes never overlap: DAWs merge or drop overlapping same-pitch notes
        let next = inside[i + 1..].iter().find(|o| map[o.piece.idx()] == n).map(|o| o.tick - range.0);
        let off = next.map_or(t + PPQ / 8, |nx| (t + PPQ / 8).min(nx.max(t + 1)));
        msgs.push((t, 2, vec![0x99, n, e.vel]));
        msgs.push((off, 1, vec![0x89, n, 0]));
    }
    msgs.sort_by_key(|m| (m.0, m.1));

    let mut trk = Vec::new();
    // track name
    trk.extend_from_slice(&[0x00, 0xFF, 0x03]);
    vlq(&mut trk, name.len() as u32);
    trk.extend_from_slice(name.as_bytes());
    // tempo
    let us = (60_000_000.0 / tempo.max(1.0)) as u32;
    trk.extend_from_slice(&[0x00, 0xFF, 0x51, 0x03, (us >> 16) as u8, (us >> 8) as u8, us as u8]);
    // time signature at the start
    let m0 = meters.first().map(|m| m.1).unwrap_or_default();
    let (num, den) = m0.midi();
    trk.extend_from_slice(&[0x00, 0xFF, 0x58, 0x04, num, den, if m0 == Meter::SixEight { 36 } else { 24 }, 8]);
    let mut last = 0;
    for (t, _, b) in &msgs {
        vlq(&mut trk, t - last);
        last = *t;
        trk.extend_from_slice(b);
    }
    let end = range.1 - range.0;
    vlq(&mut trk, end.saturating_sub(last));
    trk.extend_from_slice(&[0xFF, 0x2F, 0x00]);

    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&(PPQ as u16).to_be_bytes());
    out.extend_from_slice(b"MTrk");
    out.extend_from_slice(&(trk.len() as u32).to_be_bytes());
    out.extend_from_slice(&trk);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::groove::Piece;

    /// A flam (grace note just before the main stroke) gives two separate notes.
    #[test]
    fn same_drum_notes_never_overlap() {
        let ev = |tick, vel| Ev { tick, piece: Piece::Snare, vel, sec: 0 };
        let evs = [ev(974, 40), ev(1000, 110), ev(1030, 90)];
        let bytes = write(&evs, (0, 1920), 120.0, "t", &[(0, Meter::Four)], &crate::groove::gm_map());
        // walk the track, tracking which notes are held
        let mut i = 22;
        let mut held = 0i32;
        let mut ons = 0;
        while i < bytes.len() {
            while bytes[i] & 0x80 != 0 { i += 1; }
            i += 1;
            match bytes[i] {
                0x99 => { held += 1; ons += 1; assert!(held <= 1, "overlap"); i += 3; }
                0x89 => { held -= 1; i += 3; }
                0xFF => { let len = bytes[i + 2] as usize; i += 3 + len; }
                _ => panic!("unexpected byte {:x}", bytes[i]),
            }
        }
        assert_eq!((ons, held), (3, 0));
    }

    /// A drum map moves the notes in the saved file too.
    #[test]
    fn drum_map_moves_notes() {
        let mut map = crate::groove::gm_map();
        map[Piece::Snare.idx()] = 40;
        let evs = [Ev { tick: 0, piece: Piece::Snare, vel: 100, sec: 0 }];
        let bytes = write(&evs, (0, 1920), 120.0, "t", &[(0, Meter::Four)], &map);
        assert!(bytes.windows(3).any(|w| w == [0x99, 40, 100]), "snare not on note 40");
        assert!(!bytes.windows(2).any(|w| w == [0x99, 38]), "still on 38");
    }
}
