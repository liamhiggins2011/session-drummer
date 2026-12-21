#!/usr/bin/env python3
"""Score "Listen to a song" against known answers (docs/design/listen-truth.json).

For each song: tempo within ±1 bpm, and every true section boundary within one
bar of a heard one (and no extra heard boundaries). The phase-1 target is
4 of 5 songs passing both.

    python3 tools/eval-listen.py [path/to/session-drummer]
"""
import json, os, subprocess, sys

here = os.path.dirname(os.path.abspath(__file__))
root = os.path.dirname(here)
binary = sys.argv[1] if len(sys.argv) > 1 else os.path.join(root, "target", "release", "session-drummer")
truth = json.load(open(os.path.join(root, "docs", "design", "listen-truth.json")))["songs"]


def bars_to_lines(sections):
    lines, at = [], 0
    for _, bars in sections[:-1]:
        at += bars
        lines.append(at)
    return lines


passed = scored = 0
for song in truth:
    if not song.get("file"):
        continue
    path = os.path.expanduser(song["file"])
    out = subprocess.run([binary, "--analyse", path], capture_output=True, text=True)
    if out.returncode:
        print(f"{os.path.basename(path)}: couldn't analyse: {out.stderr.strip()}")
        continue
    heard = json.loads(out.stdout)
    name = os.path.basename(path)
    ok = True
    if song.get("tempo"):
        err = abs(heard["tempo"] - song["tempo"])
        octave = min(abs(heard["tempo"] / 2 - song["tempo"]), abs(heard["tempo"] * 2 - song["tempo"]))
        t_ok = err <= 1.0
        ok &= t_ok
        alt = heard.get("alt_tempo")
        offered = alt is not None and abs(alt - song["tempo"]) <= 1.0
        note = "" if t_ok else (" (octave error; the app offers it: 'or %.0f bpm?')" % alt if offered else " (octave: ½×/2× fixes it)" if octave <= 1.0 else "")
        print(f"{name}: tempo {heard['tempo']:.2f} vs {song['tempo']}  {'PASS' if t_ok else 'FAIL'}{note}")
    if song.get("sections"):
        true_lines = bars_to_lines(song["sections"])
        heard_lines = bars_to_lines([(s["name"], s["bars"]) for s in heard["sections"]])
        missed = [b for b in true_lines if not any(abs(b - h) <= 1 for h in heard_lines)]
        extra = [h for h in heard_lines if not any(abs(b - h) <= 1 for b in true_lines)]
        s_ok = not missed and not extra
        ok &= s_ok
        print(f"{name}: boundaries {'PASS' if s_ok else 'FAIL'}  missed bar lines {missed}  extra {extra}")
    if song.get("tempo") or song.get("sections"):
        scored += 1
        passed += ok
print(f"\n{passed}/{scored} songs pass (target: 4 of 5)")
