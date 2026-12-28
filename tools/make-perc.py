#!/usr/bin/env python3
"""Builds assets/perc/: the clap, tambourine, shaker and conga recordings.

They come from the Versilian Community Sample Library (CC0-1.0),
https://github.com/sgossner/VCSL. Each is cut to its start, cleaned of rumble,
set to one level per loudness, faded and saved as 44.1 kHz / 16-bit mono FLAC.

Usage: uv run --no-project --with numpy python tools/make-perc.py [cache folder]
"""

import subprocess
import sys
import tempfile
import urllib.parse
import urllib.request
from pathlib import Path

import numpy as np

SR = 44100
URL = "https://raw.githubusercontent.com/sgossner/VCSL/master/"
IDIO = "Idiophones/Struck Idiophones/"
CONGA = "Membranophones/Struck Membranophones/Conga/"
OUT = Path(__file__).resolve().parents[1] / "assets/perc"

# name, source, takes, high-pass Hz, seconds, share of the peak that counts as the start
SETS = [
    ("clap_F", IDIO + "Claps/Clap_rr{}.wav", range(1, 7), 150, 0.5, 0.1),
    ("tambourine_F", IDIO + "Tambourine 5 - Legacy/tamb3_rr{}.wav", range(1, 9), 400, 0.33, 0.1),
    ("shaker_F", IDIO + "Shaker, Small/Mid_Shaker{}.wav", ["HighFaster_Up_rr1", "HighFaster_Up_rr2", "LowFaster_Up_rr1", "LowFaster_Up_rr2"], 1500, 0.14, 0.3),
    ("conga_hi_P", CONGA + "Quinto_HitN_v2_rr{}_Sum.wav", [1, 2], 80, 0.8, 0.1),
    ("conga_hi_F", CONGA + "Quinto_HitN_v3_rr{}_Sum.wav", [1, 2], 80, 0.8, 0.1),
    ("conga_lo_P", CONGA + "Tumba_HitN_v3_rr{}_Sum.wav", [1, 2], 60, 0.8, 0.1),
    ("conga_lo_F", CONGA + "Tumba_HitN_v4_rr{}_Sum.wav", [1, 2], 60, 0.8, 0.1),
]


def read(path, hp):
    cmd = ["ffmpeg", "-v", "error", "-i", str(path), "-af", f"highpass=f={hp},highpass=f={hp}", "-ac", "1", "-ar", str(SR), "-f", "f32le", "-"]
    return np.frombuffer(subprocess.run(cmd, capture_output=True, check=True).stdout, "<f4").copy()


def main():
    cache = Path(sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp())
    OUT.mkdir(parents=True, exist_ok=True)
    for name, source, takes, hp, secs, start in SETS:
        cut = []
        for t in takes:
            src = source.format(t)
            f = cache / src.replace("/", "_")
            if not f.exists():
                urllib.request.urlretrieve(URL + urllib.parse.quote(src), f)
            a = read(f, hp)
            on = max(int(np.argmax(np.abs(a) > start * np.abs(a).max())) - SR // 1000, 0)
            a = a[on : on + int(secs * SR)]
            a[: SR // 2000] *= np.linspace(0, 1, SR // 2000)
            tail = int(len(a) * 0.3)
            a[-tail:] *= np.linspace(1, 0, tail)
            cut.append(a / np.sqrt(np.mean(a[: SR // 5] ** 2)))
        top = max(np.abs(a).max() for a in cut)
        for i, a in enumerate(cut, 1):
            cmd = ["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(SR), "-ac", "1", "-i", "-", "-sample_fmt", "s16", "-compression_level", "8", "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", str(OUT / f"{name}_{i}.flac")]
            subprocess.run(cmd, input=(a * 0.9 / top).astype("<f4").tobytes(), check=True)


main()
