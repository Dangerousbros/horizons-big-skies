"""Prepare Horizon Wilds' recorded sounds: the sources (horizon-wilds/sounds/src beside this checkout, CC0, see their
NOTICE.md) cut, mixed down to mono, resampled to 44.1 kHz, normalised and encoded as OGG Vorbis into the folder the
mod ships (mod/api/data/sounds), with NOTICE.md beside them, and the table the mod builds them in with
(mod/api/src/bank_files.rs). The sources themselves are never shipped.

    python tools/sounds.py [--src DIR]

Needs ffmpeg (with libvorbis) on the PATH, numpy and scipy.

Beds are normalised to one loudness (RMS -24 dBFS, peaks kept under -1 dBFS); one-shots to a peak of -1 dBFS. The mix's
balance is the mod's (synth.rs `GAIN`), checked by the preview's loudness test.
"""
import argparse, json, shutil, subprocess, sys, tempfile
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent.parent
OUT = HERE / "mod" / "api" / "data" / "sounds"
TABLE = HERE / "mod" / "api" / "src" / "bank_files.rs"
RATE = 44100


def find_src():
    for up in [HERE, *HERE.parents]:
        cand = up / "horizon-wilds" / "sounds" / "src"
        if cand.is_dir():
            return cand
    return None


# name, source (under src), start s, length s (None: to the end), crossfade s. A bed loops by crossfading its ends.
BEDS = [
    ("wind_alpine", "wind/454092_612689-hq.ogg", 30.0, 45.0, 3.0),
    ("snow_blizzard", "ice-snow/720876_15615043-hq.ogg", 2.0, 35.0, 3.0),
    ("river_big", "water/516298_8992398-hq.ogg", 2.0, 44.0, 3.0),
    ("falls_near", "water/690224_9250976-hq.ogg", 0.0, None, 1.5),
    ("falls_far", "water/507710_7207544-hq.ogg", 1.0, 33.0, 3.0),
    ("surf_rocky", "water/510896_4539960-hq.ogg", 60.0, 50.0, 4.0),
    ("rain_leaves", "rain/454147_612689-hq.ogg", 3.0, 50.0, 3.0),
    # (rain on bare rock: no CC0 recording of it; BigSoundBank's rain on concrete wasn't downloadable by script, so a
    # heavy rain on open country stands in)
    ("rain_rock", "rain/200272_2322692-hq.ogg", 5.0, 45.0, 3.0),
    ("spring_hiss", "geothermal/829623_9250976-hq.ogg", 0.0, None, 2.0),
    ("spring_bubbles", "geothermal/343744_2978883-hq.ogg", 2.0, 32.0, 3.0),
    ("mud_bubbles", "geothermal/456806_9159316-hq.ogg", 0.0, None, 2.0),
    ("geyser_roar", "geothermal/441152_7522579-hq.ogg", 30.0, 22.0, 3.0),
    ("crickets", "insects/crickets.mp3", 0.0, None, 0.8),
    ("frogs_marsh", "insects/447819_1224849-hq.ogg", 20.0, 50.0, 4.0),
    # (the recording has distant voices now and then: 80-130 s has the least in the speech band, by a scan, unheard)
    ("jungle_day", "room-tones/450535_612689-hq.ogg", 80.0, 50.0, 4.0),
    ("jungle_night", "room-tones/450537_612689-hq.ogg", 60.0, 50.0, 4.0),
    ("taiga_quiet", "room-tones/776095_10924423-hq.ogg", 2.0, 36.0, 4.0),
    ("steppe_quiet", "room-tones/718301_1315742-hq.ogg", 20.0, 50.0, 4.0),
    ("birds_ambient", "birds/birds-isaiah658.ogg", 0.0, None, 2.0),
    ("ice_fractures", "ice-snow/737896_13973196-hq.ogg", 0.0, None, 3.0),
]

# name, source, how: ("whole",) the file; ("peaks", n, before, after) its n loudest moments, cut round each.
SHOTS = [
    ("calving", "ice-snow/271008_4119059-hq.ogg", ("peaks", 5, 0.25, 2.6)),
    ("blowhole", "water/222642_1431924-hq.ogg", ("peaks", 2, 0.4, 5.5)),
    ("woodpecker_a", "birds/187861_93137-hq.ogg", ("whole",)),
    ("woodpecker_b", "birds/187862_93137-hq.ogg", ("whole",)),
    ("crow", "birds/250095_2708556-hq.ogg", ("whole",)),
    ("egret", "birds/541377_12021741-hq.ogg", ("peaks", 2, 0.3, 2.2)),
    *[(f"gull_{i}", f"birds/Seagull Ambient {i}.wav", ("whole",)) for i in range(1, 8)],
    ("gull_big_1", "birds/Seagull Big Ambient.wav", ("whole",)),
    ("gull_big_2", "birds/Seagull Big Ambient 2.wav", ("whole",)),
]


def decode(path, start=0.0, length=None):
    cmd = ["ffmpeg", "-v", "error", "-ss", str(start), "-i", str(path)]
    if length:
        cmd += ["-t", str(length)]
    cmd += ["-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"]
    raw = subprocess.run(cmd, capture_output=True, check=True).stdout
    return np.frombuffer(raw, dtype=np.float32).astype(np.float64)


def highpass(x, hz=25.0):
    # a gentle one-pole high-pass: the rumble and DC a field recorder leaves
    from scipy.signal import lfilter
    a = np.exp(-2 * np.pi * hz / RATE)
    return lfilter([a, -a], [1.0, -a], x)


def edges(x, ms=8.0):
    n = min(len(x) // 4, int(RATE * ms / 1000))
    if n:
        ramp = np.linspace(0.0, 1.0, n)
        x[:n] *= ramp
        x[-n:] *= ramp[::-1]
    return x


def peaks(x, n, before, after):
    win = int(0.05 * RATE)
    env = np.sqrt(np.convolve(x * x, np.ones(win) / win, mode="same"))
    order = np.argsort(env)[::-1]
    chosen = []
    gap = int((before + after) * RATE)
    for i in order:
        if all(abs(i - c) > gap for c in chosen):
            chosen.append(i)
        if len(chosen) == n:
            break
    cuts = []
    for c in sorted(chosen):
        a, b = max(0, c - int(before * RATE)), min(len(x), c + int(after * RATE))
        cuts.append(x[a:b].copy())
    return cuts


def encode(x, out):
    with tempfile.TemporaryDirectory() as tmp:
        raw = Path(tmp) / "x.f32"
        raw.write_bytes(x.astype(np.float32).tobytes())
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", str(raw),
                        "-c:a", "libvorbis", "-q:a", "4", str(out)], check=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", help="the sources (default: horizon-wilds/sounds/src beside this checkout)")
    args = ap.parse_args()
    src = Path(args.src) if args.src else find_src()
    if not src or not src.is_dir():
        sys.exit("no sources: give --src (horizon-wilds/sounds/src)")
    if shutil.which("ffmpeg") is None:
        sys.exit("ffmpeg is needed")
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    rows = []  # (name, kind, fade, seconds, size, source)
    for name, path, start, length, fade in BEDS:
        x = highpass(decode(src / path, start, length))
        rms = np.sqrt(np.mean(x * x))
        x *= 10 ** (-24 / 20) / max(rms, 1e-9)
        if np.max(np.abs(x)) > 0.89:
            x *= 0.89 / np.max(np.abs(x))
        out = OUT / f"{name}.ogg"
        encode(x, out)
        rows.append((name, "bed", fade, len(x) / RATE, out.stat().st_size, path))
    for name, path, how in SHOTS:
        x = highpass(decode(src / path))
        cuts = [x] if how[0] == "whole" else peaks(x, *how[1:])
        for i, c in enumerate(cuts):
            c = edges(c)
            c *= 0.89 / max(np.max(np.abs(c)), 1e-9)
            n = name if len(cuts) == 1 else f"{name}_{i + 1}"
            out = OUT / f"{n}.ogg"
            encode(c, out)
            rows.append((n, "shot", 0.0, len(c) / RATE, out.stat().st_size, path))
    # the credits beside what ships: the sources' own NOTICE, and which shipped file came from which source
    notice = (src.parent / "NOTICE.md").read_text(encoding="utf-8")
    lines = ["# Horizon Wilds: shipped sounds", "",
             "Every file here was cut from a CC0 source listed in the sources' notice (below), mixed down to mono, resampled",
             "to 44.1 kHz, filtered (a 25 Hz high-pass), normalised and encoded as OGG Vorbis (q4) by `tools/sounds.py`.", "",
             "| Shipped file | Kind | Seconds | From (source file) |", "|---|---|---|---|"]
    lines += [f"| `{n}.ogg` | {k} | {s:.1f} | `{p}` |" for n, k, _, s, _, p in rows]
    lines += ["", "---", "", notice]
    (OUT / "NOTICE.md").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    # the table the mod builds the files in with
    rs = ["// Generated by tools/sounds.py: the recorded sounds the mod ships (data/sounds, NOTICE.md there). Don't edit.",
          "", "pub struct File {", "    pub name: &'static str,", "    pub ogg: &'static [u8],",
          "    /// A one-shot (played once a time), else a bed (looped by crossfading its ends over `fade` seconds).",
          "    pub shot: bool,", "    pub fade: f32,", "}", "", "pub const FILES: &[File] = &["]
    for n, k, fade, _, _, _ in rows:
        rs.append(f'    File {{ name: "{n}", ogg: include_bytes!("../data/sounds/{n}.ogg"), shot: {str(k == "shot").lower()}, fade: {fade:.1f} }},')
    rs.append("];")
    TABLE.write_text("\n".join(rs) + "\n", encoding="utf-8", newline="\n")
    total = sum(r[4] for r in rows)
    print(json.dumps({"files": len(rows), "bytes": total, "seconds": round(sum(r[3] for r in rows), 1)}))
    for n, k, _, s, size, _ in rows:
        print(f"  {n:18} {k:4} {s:6.1f} s {size / 1024:7.0f} KiB")


main()
