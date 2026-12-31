"""What the finished plug-in actually sounds like. See tests/README.md."""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

import numpy as np
import pytest
from drummer import MIX, ROOT, STEMS, bands_db, db, onsets, play, rms_db, section, song, stem

DRUMMERS = list(dict.fromkeys(re.findall(r'drummer: "([^"]+)"', (ROOT / "src/groove.rs").read_text())))
REFERENCE = Path(__file__).with_name("reference.json")
SR = 48000


def test_drummers_were_found():
    assert len(DRUMMERS) >= 28


@pytest.mark.parametrize(
    ("natural", "hats_fills"), [(False, False), (True, False), (True, True)], ids=["as-before", "natural", "hats-fills"]
)
@pytest.mark.parametrize("name", DRUMMERS)
def test_every_drummer_plays_cleanly(name, natural, hats_fills):
    """Flat out: there is sound, on the kick and snare too, and it never clips."""
    a = play(song(name, [section(bars=8, loudness=1.0, complexity=0.8, crash_entry=True, natural=natural, hats_fills=hats_fills)], clear=hats_fills), 20)
    assert np.isfinite(a).all()
    assert db(np.abs(a[MIX]).max()) < -0.1, "clips"
    assert -30 < rms_db(a[MIX]) < -12, "far too quiet or too loud"
    assert abs(a[MIX].mean()) < 0.002, "DC offset"
    for drum in ["kick", "snare"]:
        assert rms_db(stem(a, drum)) > -50, f"no {drum}"
    # no holes: every bar has sound
    bar = int(2.4 * SR)
    for i in range(8):
        assert rms_db(a[MIX][:, i * bar : (i + 1) * bar]) > -40, f"bar {i + 1} is silent"


def backbeats(bpm, bars):
    beat = 60 / bpm
    return np.array([(4 * b + k) * beat for b in range(bars) for k in (1, 3)])


@pytest.mark.parametrize("bpm", [70, 116, 180])
@pytest.mark.parametrize("sr,block", [(44100, 64), (48000, 512), (96000, 2048)])
def test_snare_lands_on_the_beat(bpm, sr, block):
    """In time with the DAW at any tempo, sample rate and buffer size."""
    bars = 4
    straight = section(bars=bars + 1, fills=0.0, ghost=0.0, variation=0.0, complexity=0.2)
    a = play(song("Rhett", [straight]), bars * 240 / bpm, bpm=bpm, sr=sr, block=block)
    hits = onsets(stem(a, "snare"), sr)
    want = backbeats(bpm, bars)
    late = np.array([hits[np.abs(hits - t).argmin()] - t for t in want])
    assert np.abs(late).max() < 0.02, f"off by (ms): {np.round(late * 1000)}"


def soft_then_loud(name):
    quiet, loud = section("Verse", 4, loudness=0.15, fills=0.0), section("Chorus", 4, loudness=1.0, fills=0.0)
    a = stem(play(song(sections=[quiet, loud]), 19.2), name)
    half = a.shape[1] // 2
    return rms_db(a[:, half:]) - rms_db(a[:, :half])


def test_hats_get_louder_with_the_section():
    assert soft_then_loud("hats") > 3


@pytest.mark.parametrize("name", ["kick", "snare"])
def test_kick_and_snare_get_louder_with_the_section(name):
    assert 4 < soft_then_loud(name) < 12


def test_stops_after_the_last_bar():
    a = play(song(sections=[section(bars=2, ending="Stop")]), 16)
    assert rms_db(a[MIX][:, : 4 * SR]) > -40
    assert rms_db(a[MIX][:, 12 * SR :]) < -80, "still sounding 7 seconds after the end"


@pytest.mark.parametrize("group", range(6))
def test_mute_silences_only_its_own_drums(group):
    part = {"on": True, "var": 3}
    s = [section(bars=4, complexity=0.9, loudness=0.9, fills=1.0, crash_entry=True, toms=part, perc=part)]
    mix = [{"vol": 1.0, "pan": 0.0, "mute": i == group, "solo": False} for i in range(6)]
    a = play(song(sections=s, mix=mix), 9.6)
    for i, name in enumerate(STEMS):
        level = rms_db(stem(a, name))
        assert level < -100 if i == group else level > -70, f"{name}: {level:.0f} dB"


def test_a_song_plays_the_same_every_time_the_plugin_loads():
    """Each new process decodes the kit again; the recordings must land in the same order."""
    code = (
        "import hashlib; from drummer import *;"
        "a = play(song(sections=[section(bars=2, humanize=0.5)]), 5);"
        "print(hashlib.sha256(a.tobytes()).hexdigest())"
    )
    runs = [subprocess.run([sys.executable, "-c", code], cwd=Path(__file__).parent, capture_output=True, text=True, check=True).stdout for _ in range(3)]
    assert len(set(runs)) == 1


@pytest.mark.parametrize("kind", ["Clap", "Tambourine", "Shaker", "Congas"])
def test_recorded_percussion_replaces_the_synth(kind):
    """Different sound, same place in the mix; songs from before 0.11 keep the synth."""
    part = {"on": True, "var": 2}
    out = "snare" if kind == "Clap" else "perc"  # claps share the snare's fader
    # nothing else on that fader plays, so only the percussion can differ
    quiet = {} if out == "perc" else {"kick_snare": {"on": False, "var": 0}, "fills": 0.0}
    old, new = (stem(play(song(sections=[section(bars=2, perc=part, perc_kind=kind, natural=n, **quiet)]), 4.8), out) for n in (False, True))
    assert rms_db(old) > -60
    assert not np.array_equal(old, new)
    assert abs(rms_db(old) - rms_db(new)) < 4


def test_untouched_projects_from_before_natural_playing_sound_as_they_did():
    """A drummer nobody changed saves no song, only the version it was saved with."""
    old, older, natural, new = (play(None, 10, version=v) for v in ("0.10.0", "0.9.0", "0.11.0", "0.12.0"))
    assert rms_db(old[MIX]) > -40
    assert np.array_equal(old, older)
    assert not np.array_equal(old, natural)
    assert not np.array_equal(natural, new)


def rumble(x):
    """Share of the energy below 60 Hz, under what most speakers play."""
    p = np.abs(np.fft.rfft(x.mean(axis=0))) ** 2
    return p[np.fft.rfftfreq(x.shape[1], 1 / SR) < 60].sum() / p.sum()


@pytest.mark.parametrize("name", ["Rhett", "Iris", "Nova"])
def test_clearer_kit_has_less_rumble_at_the_same_loudness(name):
    """And folding the wider cymbals down to mono doesn't lose them."""
    part = section(bars=4, natural=True, hats_fills=True)
    old, new = (play(song(name, [part], clear=c), 9.6)[MIX] for c in (False, True))
    assert rumble(new) < 0.7 * rumble(old), f"{rumble(old):.2f} -> {rumble(new):.2f}"
    assert abs(rms_db(new) - rms_db(old)) < 3
    assert rms_db(new.mean(axis=0)) > rms_db(new) - 2, "thin in mono"


# ---- has the sound changed? ----

REFERENCE_SONGS = {
    "grunge chorus": ("Rhett", dict(loudness=0.9, complexity=0.6, crash_entry=True)),
    "quiet verse": ("Iris", dict(loudness=0.3, complexity=0.3)),
    "electronic": ("Nova", dict(loudness=0.7, complexity=0.5)),
    "natural verse": ("Rhett", dict(loudness=0.6, complexity=0.5, natural=True, perc={"on": True, "var": 1})),
    "0.12 chorus": ("Rhett", dict(loudness=0.8, complexity=0.6, natural=True, hats_fills=True)),
}


def fingerprint(name):
    drummer, perf = REFERENCE_SONGS[name]
    a = play(song(drummer, [section(bars=8, **perf)], clear=perf.get("hats_fills", False)), 19.2)
    levels = [rms_db(stem(a, s)) for s in STEMS]
    bands = bands_db(a[MIX], SR)
    out = {s: round(float(v), 2) for s, v in zip(STEMS, levels) if v > -80}
    out |= {b: round(float(v), 2) for b, v in zip(["low", "low-mid", "high-mid", "high"], bands)}
    return out


@pytest.mark.parametrize("name", REFERENCE_SONGS)
def test_sound_matches_the_reference(name):
    """Fails when levels or tone move by more than 1 dB.

    Meant to change the sound? Listen first, then store the new one:
    UPDATE_REFERENCE=1 pytest tests/sound -k reference -n 0
    """
    got = fingerprint(name)
    if os.environ.get("UPDATE_REFERENCE"):
        ref = json.loads(REFERENCE.read_text()) if REFERENCE.exists() else {}
        REFERENCE.write_text(json.dumps(ref | {name: got}, indent=2) + "\n")
        return
    want = json.loads(REFERENCE.read_text())[name]
    assert got.keys() == want.keys(), "different drums are playing"
    moved = {k: f"{want[k]:.1f} -> {got[k]:.1f} dB" for k in want if abs(got[k] - want[k]) > 1.0}
    assert not moved, moved
