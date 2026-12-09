#!/usr/bin/env python3
"""Measure real drummers' pocket from the Groove MIDI Dataset (GMD).

GMD: Magenta / Google, CC BY 4.0, https://magenta.tensorflow.org/datasets/groove
Download groove-v1.0.0-midionly.zip, unzip it, then:

    python3 -I tools/gmd_pockets.py path/to/groove > src/pocket.rs

For every 4/4 *beat* (not fill) in the dataset, each hit is snapped to the
nearest 16th of the metronome grid. Per genre, per kit-piece group and per
16th of the bar we keep:
  * the median timing offset from the grid, in milliseconds (after removing
    each take's own overall latency, so only the *relative* pocket is kept:
    hats ahead of the snare, the backbeat laid back, ...),
  * the mean velocity relative to that piece's average (the accent shape of
    a real stick hand),
and per genre / group the spread of timing (robust std-dev, ms).
Hits further than 35 ticks (at 480 PPQ) from a 16th - triplets, flams - are
left out. Sparse cells are shrunk toward the all-styles average.
No MIDI library needed: a tiny SMF parser is included.
"""
import csv
import os
import statistics
import struct
import sys

# Session Drummer genre -> weighted mix of GMD styles
GENRES = [
    ("Rock", {"rock": 1.0}),
    ("Arena Rock", {"rock": 1.0, "pop": 0.5, "funk": 0.3}),
    ("Grunge", {"rock": 1.0, "punk": 0.5}),
    ("Stoner & Doom", {"rock": 1.0, "blues": 0.8}),
    ("Post-Punk", {"rock": 1.0, "punk": 1.0}),
    ("Punk", {"punk": 1.0, "rock": 0.4}),
    ("Alternative", {"rock": 1.0, "pop": 0.6}),
    ("Indie Rock", {"rock": 1.0, "punk": 0.4, "pop": 0.4}),
    ("Songwriter", {"pop": 1.0, "soul": 0.6, "country": 1.0, "blues": 0.6}),
    ("R&B", {"soul": 1.0, "hiphop": 0.5}),
    ("Funk", {"funk": 1.0}),
    ("Country", {"country": 1.0, "blues": 0.6, "rock": 0.3}),
    ("Reggae", {"reggae": 1.0, "afrobeat": 0.3}),
    ("Jazz", {"jazz": 1.0, "neworleans": 0.5}),
    ("Electronic", {"dance": 1.0, "pop": 0.6, "hiphop": 0.4}),
    ("Hip Hop", {"hiphop": 1.0}),
    ("Percussion", {"latin": 1.0, "afrocuban": 1.0, "afrobeat": 1.0}),
]
GROUPS = ["kick", "snare", "hat", "ride", "tom", "crash"]
# Roland TD-11 note numbers used by GMD
NOTE_GROUP = {36: 0, 38: 1, 40: 1, 37: 1, 39: 1,
              42: 2, 22: 2, 44: 2, 46: 2, 26: 2,
              51: 3, 59: 3, 53: 3,
              48: 4, 50: 4, 45: 4, 47: 4, 43: 4, 58: 4,
              49: 5, 55: 5, 57: 5, 52: 5}
WINDOW = 35  # ticks at 480 PPQ
SHRINK = 12.0


def vlq(b, i):
    v = 0
    while True:
        c = b[i]
        i += 1
        v = (v << 7) | (c & 0x7F)
        if not c & 0x80:
            return v, i


def read_smf(path):
    """Return (ppq, [(tick, us_per_quarter)], [(tick, note, vel)])."""
    b = open(path, "rb").read()
    if b[:4] != b"MThd":
        raise ValueError("not a MIDI file")
    _, ntrk, ppq = struct.unpack(">HHH", b[8:14])
    i, notes, tempos = 14, [], []
    for _ in range(ntrk):
        assert b[i:i + 4] == b"MTrk"
        ln = struct.unpack(">I", b[i + 4:i + 8])[0]
        i += 8
        end, t, run = i + ln, 0, 0
        while i < end:
            d, i = vlq(b, i)
            t += d
            st = b[i]
            if st == 0xFF:
                typ = b[i + 1]
                ln2, j = vlq(b, i + 2)
                if typ == 0x51:
                    tempos.append((t, int.from_bytes(b[j:j + 3], "big")))
                i = j + ln2
                continue
            if st in (0xF0, 0xF7):
                ln2, j = vlq(b, i + 1)
                i = j + ln2
                continue
            if st & 0x80:
                run = st
                i += 1
            hi = run & 0xF0
            if hi in (0xC0, 0xD0):
                i += 1
                continue
            a, v = b[i], b[i + 1]
            i += 2
            if hi == 0x90 and v > 0:
                notes.append((t, a, v))
        i = end
    return ppq, sorted(tempos) or [(0, 500000)], notes


def takes(root):
    with open(os.path.join(root, "info.csv")) as f:
        for row in csv.DictReader(f):
            if row["beat_type"] == "beat" and row["time_signature"] == "4-4":
                yield row["style"].split("/")[0], os.path.join(root, row["midi_filename"])


def measure(path):
    ppq, tempos, notes = read_smf(path)
    if len(tempos) > 1 and len({u for _, u in tempos}) > 1:
        return []  # tempo changes: skip, keeps the grid honest
    ms_per_tick = tempos[0][1] / 1000.0 / ppq
    step = ppq // 4
    out = []
    for t, n, v in notes:
        g = NOTE_GROUP.get(n)
        if g is None:
            continue
        q = round(t / step)
        off = t - q * step
        if abs(off) * 480 / ppq > WINDOW:
            continue
        out.append((q, g, off * ms_per_tick, v))
    if len(out) < 16:
        return []
    # Remove the slow drift against the click (and the kit's latency): each
    # hit is measured against the median of everything played within a bar
    # around it. Session Drummer models that drift separately.
    out.sort()
    qs = [o[0] for o in out]
    res, lo, hi = [], 0, 0
    for q, g, o, v in out:
        while qs[lo] < q - 8:
            lo += 1
        while hi < len(qs) and qs[hi] <= q + 8:
            hi += 1
        local = statistics.median(x[2] for x in out[lo:hi])
        res.append((g, q % 16, o - local, v))
    return res


def wmedian(pairs):
    pairs = sorted(pairs)
    tot = sum(w for _, w in pairs)
    acc = 0.0
    for x, w in pairs:
        acc += w
        if acc >= tot / 2:
            return x
    return 0.0


def table(hits):
    """hits: [(group, pos, off_ms, vel, weight)] -> (off[6][16], vel[6][16], n[6][16], sd[6])"""
    off = [[0.0] * 16 for _ in GROUPS]
    vel = [[1.0] * 16 for _ in GROUPS]
    cnt = [[0.0] * 16 for _ in GROUPS]
    sd = [0.0] * len(GROUPS)
    for g in range(len(GROUPS)):
        gh = [h for h in hits if h[0] == g]
        if not gh:
            continue
        mean_v = sum(h[3] * h[4] for h in gh) / sum(h[4] for h in gh)
        devs = []
        for p in range(16):
            ph = [h for h in gh if h[1] == p]
            w = sum(h[4] for h in ph)
            cnt[g][p] = w
            if not ph:
                continue
            m = wmedian([(h[2], h[4]) for h in ph])
            off[g][p] = m
            vel[g][p] = sum(h[3] * h[4] for h in ph) / w / mean_v
            devs += [(abs(h[2] - m), h[4]) for h in ph]
        sd[g] = 1.4826 * wmedian(devs)  # MAD -> std-dev
    return off, vel, cnt, sd


def main(root):
    by_style = {}
    for style, path in takes(root):
        by_style.setdefault(style, []).extend(measure(path))
    allh = [(g, p, o, v, 1.0) for hs in by_style.values() for g, p, o, v in hs]
    p_off, p_vel, _, p_sd = table(allh)
    w = sys.stdout.write
    w("// GENERATED by tools/gmd_pockets.py from the Groove MIDI Dataset\n")
    w("// (Magenta / Google, CC BY 4.0, https://magenta.tensorflow.org/datasets/groove).\n")
    w("// Real drummers' pocket per genre: [group][16th] timing in ms, relative\n")
    w("// velocity, and per-group timing spread (ms). Groups: kick, snare, hat,\n")
    w("// ride, tom, crash. Do not edit by hand.\n\n")
    w("pub struct Pocket {\n    pub genre: &'static str,\n    pub off_ms: [[f32; 16]; 6],\n"
      "    pub vel: [[f32; 16]; 6],\n    pub sd_ms: [f32; 6],\n}\n\n")
    w("pub static POCKETS: &[Pocket] = &[\n")
    for name, mix in GENRES:
        hs = [(g, p, o, v, wt) for st, wt in mix.items() for g, p, o, v in by_style.get(st, [])]
        off, vel, cnt, sd = table(hs)
        n_hits = {g: sum(cnt[g]) for g in range(6)}
        for g in range(6):
            for p in range(16):
                c = cnt[g][p]
                off[g][p] = (off[g][p] * c + p_off[g][p] * SHRINK) / (c + SHRINK)
                vel[g][p] = (vel[g][p] * c + p_vel[g][p] * SHRINK) / (c + SHRINK)
            k = n_hits[g]
            sd[g] = (sd[g] * k + p_sd[g] * 4 * SHRINK) / (k + 4 * SHRINK)
        f = lambda xs: "[" + ", ".join(f"{x:.2f}" for x in xs) + "]"
        w(f"    Pocket {{\n        genre: {name!r},\n".replace("'", '"'))
        w("        off_ms: [\n" + "".join(f"            {f(r)},\n" for r in off) + "        ],\n")
        w("        vel: [\n" + "".join(f"            {f(r)},\n" for r in vel) + "        ],\n")
        w(f"        sd_ms: {f(sd)},\n    }},\n")
        print(f"{name:12s} hits={int(sum(n_hits.values()))} sd={[round(x, 1) for x in sd]}", file=sys.stderr)
    w("];\n")


if __name__ == "__main__":
    main(sys.argv[1])
