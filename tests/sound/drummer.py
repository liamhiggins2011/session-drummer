"""Load the built Session Drummer VST3 in DawDreamer and play songs through it."""

import json
import os
import tempfile
import time
from pathlib import Path

import dawdreamer
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
PLUGIN = Path(os.environ.get("SESSION_DRUMMER_VST3", ROOT / "target/bundled/Session Drummer.vst3"))

# never read or write the real settings: the plug-in keeps them under HOME
os.environ["HOME"] = tempfile.mkdtemp(prefix="session-drummer-sound-")

STEMS = ["kick", "snare", "toms", "hats", "cymbals", "perc"]
MIX = slice(0, 2)


def stem(audio, name):
    i = 2 + 2 * STEMS.index(name)
    return audio[i : i + 2]


# ---- the state a DAW hands the plug-in: JSON in JUCE's own base64 in XML ----

_ABC = ".ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+"


def _juce64(data):
    bits = int.from_bytes(data, "little")
    n = (len(data) * 8 + 5) // 6
    return f"{len(data)}." + "".join(_ABC[(bits >> (6 * i)) & 63] for i in range(n))


def _state(song, version):
    params = {k: {"f32": 1.0} for k in ["out", "kick", "snare", "toms", "hats", "cymbals", "perc"]}
    state = {
        "version": version,
        "params": params,
        "fields": {"editor-state": '{"size":[1320,840]}', "song": json.dumps(json.dumps(song) if song else "")},
    }
    xml = (
        '<?xml version="1.0" encoding="UTF-8"?> <VST3PluginState><IComponent>'
        + _juce64(json.dumps(state).encode())
        + "</IComponent><IEditController>0.</IEditController></VST3PluginState>"
    ).encode()
    return b"VC2!" + len(xml).to_bytes(4, "little") + xml + b"\0"


# ---- songs ----


def section(name="Verse", bars=4, seed=1, meter="Four", **perf):
    part = {"on": True, "var": 0}
    p = {
        "complexity": 0.5, "loudness": 0.6, "fills": 0.3, "swing": 0.0,
        "kick_snare": part, "hihat": part, "cymbals": part, "toms": part,
        "perc": {"on": False, "var": 0}, "perc_kind": "Tambourine", "feel": "Normal",
        "humanize": 0.0, "ghost": 0.3, "push": 0.0, "hat_open": 0.0, "variation": 0.3,
        "dynamics": 0.5, "crash_entry": False, "count_in": False, "ending": "Fill",
        "fill_complexity": 0.5, "swing16": None, "follow_rhythm": False,
        "natural": False,  # as in songs from before 0.11
        "hats_fills": False,  # as in songs from before 0.12
    }  # fmt: skip
    unknown = set(perf) - set(p)
    assert not unknown, f"no such setting: {unknown}"
    p.update(perf)
    return {"name": name, "bars": bars, "perf": p, "seed": seed, "meter": meter}


def song(drummer="Rhett", sections=None, **over):
    s = {
        "drummer": drummer, "sections": sections or [section()], "sel": 0, "tempo": 100.0,
        "loop_mode": "Song", "loop_on": False, "kit": 0, "era": 3, "volume": 1.0,
        "sound_on": True, "midi_on": False, "follow_host": True,
    }  # fmt: skip
    s.update(over)
    return s


# ---- playing ----


def _settle():
    """Wait until the kit is decoded: a background thread that keeps the CPU busy."""
    quiet = 0
    end = time.monotonic() + 60
    while quiet < 3:
        assert time.monotonic() < end, "the kit never finished loading"
        before = time.process_time()
        time.sleep(0.05)
        quiet = quiet + 1 if time.process_time() - before < 0.01 else 0


def play(song, seconds, bpm=100.0, sr=48000, block=512, version="0.11.0"):
    """The song's first `seconds`, as (14, samples): the mix, then a pair per stem.

    `song` None: a project where the drummer was added and never touched.
    `version`: the Session Drummer that saved it.
    """
    engine = dawdreamer.RenderEngine(sr, block)
    engine.set_bpm(float(bpm))
    plug = engine.make_plugin_processor("drummer", str(PLUGIN))
    with tempfile.NamedTemporaryFile(suffix=".state") as f:
        f.write(_state(song, version))
        f.flush()
        plug.load_state(f.name)
    engine.load_graph([(plug, [])])
    # a hit played before the kit is ready would change which recordings follow it
    _settle()
    engine.render(seconds)
    return plug.get_audio()


# ---- measuring ----


def db(x):
    return 20 * np.log10(max(float(x), 1e-9))


def rms_db(x):
    return db(np.sqrt(np.mean(np.square(x))))


def onsets(x, sr, gap=0.08):
    """Times (s) where a stem goes from quiet to a hit, to about 5 ms."""
    m = np.abs(x).max(axis=0)
    # 1 ms steps, rounded one by one: 44.1 kHz has no whole number per ms
    env = np.maximum.reduceat(m, np.arange(0, len(m) * 1000 // sr) * sr // 1000)
    env = np.concatenate([np.zeros(30), env])
    floor = 0.15 * env.max()
    hits, last = [], -1.0
    for i in range(30, len(env)):
        t = (i - 30) / 1000
        if env[i] > floor and env[i] > 2.0 * env[i - 25 : i - 8].max() and t - last >= gap:
            hits.append(t)
            last = t
    return np.array(hits)


def bands_db(x, sr):
    """Level in low, low-mid, high-mid and high bands."""
    mono = x.mean(axis=0)
    p = np.abs(np.fft.rfft(mono)) ** 2 / len(mono) ** 2
    f = np.fft.rfftfreq(len(mono), 1 / sr)
    edges = [30, 150, 1000, 5000, 16000]
    return [10 * np.log10(p[(f >= a) & (f < b)].sum() + 1e-18) for a, b in zip(edges, edges[1:])]
