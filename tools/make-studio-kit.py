#!/usr/bin/env python3
"""Build assets/studio/ (the Studio Kit compiled into Session Drummer) from
DRSKit 2.1 (DrumGizmo team, CC BY 4.0), and src/studio_kit.rs listing it.

Each hit becomes one 4-channel Ogg Vorbis file: the close and overhead mics
mixed to stereo (channels 1-2) and the two room mics (3-4). The program blends
the pairs to taste, so each drummer can have a dry, roomy or trashy kit.

    uv run --no-project --with numpy,scipy,soundfile python -I tools/make-studio-kit.py ~/DRSKit
"""
import os, shutil, subprocess, sys, tempfile
import xml.etree.ElementTree as ET
from concurrent.futures import ThreadPoolExecutor
import numpy as np, soundfile as sf
from scipy.signal import butter, sosfilt

SRC = os.path.expanduser(sys.argv[1] if len(sys.argv) > 1 else "~/DRSKit")
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "studio")
SR = 44100
# close mics as {channel: (gain, pan -1..1)}; overheads on top at the given gain
K, S, H = {"Kdrum_front": (1.0, 0), "Kdrum_back": (0.7, 0)}, {"Snare_top": (1.0, 0), "Snare_bottom": (0.45, 0)}, {"Hihat": (0.7, -0.35)}
# name, DRSKit instrument, close mics, overheads, seconds, hardnesses (0..1), takes of
# each, and the level of the hardest hit (dB RMS over 200 ms, above 60 Hz)
KIT = [
    ("kick", "Kdrum_with_contact", K, 0.25, 0.9, (0.2, 0.4, 0.6, 0.8, 1), 3, -13.5),
    ("snare", "Snare", S, 0.6, 1.2, (0.06, 0.15, 0.3, 0.45, 0.6, 0.8, 1), 3, -14.5),
    ("snare_stick", "Snare_rim", S, 0.8, 0.3, (0.35, 0.7, 1), 3, -22),
    ("hihat", "Hihat_closed", H, 0.8, 0.4, (0.1, 0.25, 0.45, 0.7, 1), 4, -21.5),
    ("hihat_semi", "Hihat_semi_open", H, 0.8, 2.2, (0.3, 0.6, 1), 3, -18),
    ("hihat_open", "Hihat_open", H, 0.8, 3.0, (0.3, 0.6, 1), 3, -17),
    ("hihat_foot", "Hihat_foot", H, 0.8, 0.4, (0.5, 1), 3, -23),
    ("tom1", "Tom1", {"Tom1": (1.0, -0.2)}, 0.5, 2.0, (0.2, 0.45, 0.7, 1), 3, -14),
    ("tom2", "Tom2", {"Tom2": (1.0, 0.2)}, 0.5, 2.2, (0.2, 0.45, 0.7, 1), 3, -14),
    ("tom3", "Tom3", {"Tom3": (1.0, 0.45)}, 0.5, 2.4, (0.2, 0.45, 0.7, 1), 3, -14),
    ("ride", "Ride_tip", {"Ride": (0.5, 0.3)}, 1.0, 5.0, (0.15, 0.4, 0.7, 1), 3, -23),
    ("ride_bell", "Ride_shank_bell", {"Ride": (0.5, 0.3)}, 1.0, 3.5, (0.4, 0.7, 1), 2, -20),
    ("crash_left", "Crash_left_shank", {}, 1.0, 6.0, (0.3, 0.6, 1), 2, -16.5),
    ("crash_right", "Crash_right_shank", {}, 1.0, 6.0, (0.3, 0.6, 1), 2, -16.5),
]
low = butter(2, [40, 400], "band", fs=SR, output="sos")
hp = butter(2, 60, "high", fs=SR, output="sos")


def flips(x, mics):
    """Two mics on either side of a drum head hear it upside down of each other."""
    first = None
    out = {}
    for m in mics:
        y = sosfilt(low, x[m][: SR // 10])
        if first is None:
            first = y
        out[m] = -1.0 if np.dot(first, y) < 0 else 1.0
    return out


def level(y):
    z = sosfilt(hp, y[:, :2], axis=0)[: SR // 5]
    return 20 * np.log10(np.sqrt((z**2).mean()) + 1e-9)


def build(spec):
    name, inst, close, oh, secs, hard, takes, want = spec
    d = os.path.join(SRC, inst)
    hits = []
    for s in ET.parse(os.path.join(d, inst + ".xml")).iter("sample"):
        a = s.findall("audiofile")
        hits.append((float(s.get("power")) ** 0.5, a[0].get("file"), {f.get("channel"): int(f.get("filechannel")) - 1 for f in a}))
    top = max(h[0] for h in hits)
    sign = None
    used, picked = set(), []
    for want_hard in sorted(hard, reverse=True):
        order = sorted((h for h in hits if h[1] not in used), key=lambda h: abs(h[0] / top - want_hard))[:takes]
        for i, h in enumerate(order):
            used.add(h[1])
            picked.append((want_hard, i + 1, h))
    mixed = []
    for want_hard, take, (_, f, ch) in picked:
        raw, sr = sf.read(os.path.join(d, f), always_2d=True)
        assert sr == SR
        x = {c: raw[: int(secs * SR), i] for c, i in ch.items()}
        if sign is None:
            sign = flips(x, close)
        y = np.zeros((len(raw[: int(secs * SR)]), 4))
        for m, (g, pan) in close.items():
            y[:, 0] += x[m] * sign[m] * g * min(1, 1 - pan)
            y[:, 1] += x[m] * sign[m] * g * min(1, 1 + pan)
        y[:, 0] += x["OHL"] * oh
        y[:, 1] += x["OHR"] * oh
        y[:, 2], y[:, 3] = x["AmbL"], x["AmbR"]
        n = min(len(y), int(secs * 0.3 * SR))
        y[len(y) - n :] *= np.linspace(1, 0, n)[:, None] ** 1.5
        mixed.append((want_hard, take, y))
    gain = 10 ** ((want - max(level(y) for h, _, y in mixed if h == max(hard))) / 20)
    # keep the drum's own dynamics; never clip
    gain = min(gain, 0.95 / max(np.abs(y).max() for *_, y in mixed))
    files = []
    for h, take, y in mixed:
        fn = f"{name}_v{max(1, round(h * 16))}_{take}"
        with tempfile.TemporaryDirectory() as t:
            w = os.path.join(t, "x.wav")
            sf.write(w, y * gain, SR, subtype="PCM_24")
            subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-channel_layout", "quad", "-i", w, "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", "6", os.path.join(OUT, fn + ".ogg")], check=True)
        files.append(fn)
    print(f"{name:12} {len(files):3} hits, gain {20 * np.log10(gain):+.1f} dB, flipped {[m for m, s in (sign or {}).items() if s < 0]}, loudest {max(level(y * gain) for *_, y in mixed):.1f} dB")
    return files


shutil.rmtree(OUT, ignore_errors=True)
os.makedirs(OUT)
with ThreadPoolExecutor(6) as ex:
    names = [f for fs in ex.map(build, KIT) for f in fs]
with open(os.path.join(OUT, "CREDITS-studio-kit.txt"), "w") as f:
    f.write("""Studio Kit: recordings from DRSKit 2.1, played and recorded by Deva and Lars
Muldjord of the DrumGizmo team (www.drumgizmo.org) on drums lent by Jes Eiler of
DRSDrums (www.drsdrums.dk). Licensed under the Creative Commons Attribution 4.0
International license: https://creativecommons.org/licenses/by/4.0/

Changed for Session Drummer: some of the hits were picked, their 13 microphones
mixed down to a close and a room pair, levelled, trimmed, faded and converted to
Ogg Vorbis (tools/make-studio-kit.py).
""")
with open(os.path.join(ROOT, "src", "studio_kit.rs"), "w") as f:
    f.write("// Generated by tools/make-studio-kit.py — do not edit.\npub static FILES: &[(&str, &[u8])] = &[\n")
    f.writelines(f'    ("{n}", include_bytes!("../assets/studio/{n}.ogg")),\n' for n in names)
    f.write("];\n")
print(len(names), "files,", round(sum(os.path.getsize(os.path.join(OUT, n + ".ogg")) for n in names) / 1e6, 1), "MB")
