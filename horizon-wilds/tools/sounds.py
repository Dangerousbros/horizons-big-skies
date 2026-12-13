"""Prepare Horizon Wilds' recorded sounds: the sources (horizon-wilds/sounds/src beside this checkout, CC0, see their
NOTICE.md) cut, mixed down to mono, resampled to 44.1 kHz, normalised and encoded as OGG Vorbis into the folder the
mod ships (mod/api/data/sounds), with NOTICE.md beside them, and the table the mod builds them in with
(mod/api/src/bank_files.rs). The sources themselves are never shipped.

    python tools/sounds.py [--src DIR]

Needs ffmpeg (with libvorbis) on the PATH, numpy and scipy.

Beds are normalised to one loudness (RMS -24 dBFS, peaks limited under -1 dBFS by at most 12 dB; a file with rarer,
louder moments than that comes out quieter); one-shots to a peak of -1 dBFS. The mix's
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


# name, source (under src), start s, length s (None: to the end), crossfade s, [high-pass Hz, default 25]. A bed loops
# by crossfading its ends, so a bed with voices in it (birds, insects) is at least 45 s long: anything shorter is
# heard to repeat (the old cicadas and open-country birds were, at 30-43 s). Insects are one-shots (SHOTS), never a
# bed, save the crickets' night chorus in temperate country.
BEDS = [
    ("wind_alpine", "wind/454092_612689-hq.ogg", 30.0, 45.0, 3.0),
    # (leaves in a breeze, and the gusts through them; the high-pass keeps the leaves off the wind's own roar)
    ("leaves_wind", "wind/523389_2010973-hq.ogg", 10.0, 50.0, 3.0, 120.0),
    ("gusts_trees", "wind/573207_97550-hq.ogg", 20.0, 50.0, 3.0, 60.0),
    ("cave_air", "room-tones/164785_2104797-hq.ogg", 5.0, 50.0, 4.0),
    ("brook", "water/345104_1256155-hq.ogg", 1.0, 48.0, 3.0),
    # (as long as the recording goes: the longer 401129 is far duller)
    ("mountain_stream", "water/376192_3874114-hq.ogg", 0.5, 40.8, 3.0),
    ("shore_lapping", "water/484489_10119507-hq.ogg", 2.0, 50.0, 4.0),
    ("snow_blizzard", "ice-snow/720876_15615043-hq.ogg", 0.5, 38.5, 3.0),
    ("falls_near", "water/690224_9250976-hq.ogg", 0.0, None, 1.5),
    ("falls_far", "water/507710_7207544-hq.ogg", 0.5, 34.2, 3.0),
    ("surf_rocky", "water/510896_4539960-hq.ogg", 60.0, 50.0, 4.0),
    ("rain_leaves", "rain/454147_612689-hq.ogg", 3.0, 50.0, 3.0),
    ("rain_rock", "rain/399279_3958938-hq.ogg", 3.0, 50.0, 3.0),
    ("spring_hiss", "geothermal/829623_9250976-hq.ogg", 0.0, None, 2.0),
    ("spring_bubbles", "geothermal/343744_2978883-hq.ogg", 0.5, 35.2, 3.0),
    ("mud_bubbles", "geothermal/456806_9159316-hq.ogg", 0.0, None, 2.0),
    ("geyser_roar", "geothermal/441152_7522579-hq.ogg", 30.0, 22.0, 3.0),
    ("crickets", "insects/571206_97550-hq.ogg", 10.0, 50.0, 3.0),
    ("frogs_marsh", "insects/447819_1224849-hq.ogg", 20.0, 50.0, 4.0),
    # (the recording has distant voices now and then: 80-130 s has the least in the speech band, by a scan, unheard)
    ("jungle_day", "room-tones/450535_612689-hq.ogg", 80.0, 50.0, 4.0),
    ("jungle_night", "room-tones/450537_612689-hq.ogg", 60.0, 50.0, 4.0),
    ("taiga_quiet", "room-tones/776095_10924423-hq.ogg", 0.5, 39.5, 4.0),
    ("steppe_quiet", "room-tones/718301_1315742-hq.ogg", 20.0, 50.0, 4.0),
    ("songbirds", "birds/794578_15082088-hq.ogg", 5.0, 60.0, 4.0),
    ("dawn_chorus", "birds/611453_13531950-hq.ogg", 5.0, 60.0, 4.0),
    ("ice_fractures", "ice-snow/737896_13973196-hq.ogg", 0.0, None, 3.0),
    # the desert: its still air (the rumble cut: what is left is the faint air of an empty place), and sand hissing
    # over the dunes in the wind
    ("desert_still", "desert/23143_85523-hq.ogg", 10.0, 60.0, 4.0, 120.0),
    ("sand_hiss", "desert/825860_13973196-hq.ogg", 66.0, 56.0, 4.0, 150.0),
    # the savanna: wind through its dry grass, its day (a watering hole in Kruger: birds far and near), and its
    # dawn and dusk (Tarangire at first light)
    ("savanna_grass", "savanna/666175_1661766-hq.ogg", 55.0, 60.0, 4.0, 80.0),
    ("savanna_day", "savanna/70308_177850-hq.ogg", 28.0, 66.0, 4.0, 60.0),
    ("savanna_dusk", "savanna/718412_6315426-hq.ogg", 33.0, 52.0, 4.0, 80.0),
    # the sea in a storm (the Atlantic breaking on a beach in a gale), under the coast bed. Its 2:08 has a fade at each
    # end, a hot, bright first half-minute and a duller end, so the whole of it loops with a colour change at the seam
    # (6 dB at the top, measured); 25-105 s has its two ends within 1 dB of each other in every third-octave band and
    # in level, so the 5 s crossfade into its first third is unheard
    ("surf_storm", "water/544119_11519060-hq.ogg", 25.0, 80.0, 5.0),
    # the streams by their width (rivers.rs; James: every river sounded like "water from a fountain flowing into a
    # pond", 2026-12-05), each a recording of its own, picked by a scan for birds (narrow-band bursts over 1.8 kHz
    # standing 15 dB over the bin's usual) and for an even level and colour. A small stream babbling: a creek's
    # first two minutes (Kervijen; after 2:30 it thins and brightens). A mid river rushing: 1:00-3:05 of gchase's
    # morning river (birds at 0:20-0:35 and from 3:10 on, none between). A big river's roar: HenKonen's rapids, the
    # whole minute (no birds, level within 0.6 dB throughout), looped over 8 s. A big waterfall: 75 s of
    # Tom_Kaszuba's, as steady (within 0.2 dB) and heavy in the lows.
    ("river_babble", "water/690325_11519060-hq.ogg", 5.0, 120.0, 4.0),
    ("river_rush", "water/126014_430339-hq.ogg", 60.0, 125.0, 4.0),
    ("river_roar", "water/682204_10938187-hq.ogg", 0.3, 58.4, 8.0),
    ("falls_big", "water/656632_11673893-hq.ogg", 1.0, 75.0, 4.0),
    # the caves (James: "each cave biome needs its own soundscape", 2026-12-13). Drips all round in a big karst cave
    # (Ojo Guareña: 3-43 s, past its fades, within 1.4 dB); drips on wet leaves for a lush cave (its steadiest 40 s);
    # soft drips for the giant mushrooms (the steadiest 50 s of a very quiet recording, within 0.5 dB); water running
    # into an underground sinkhole, the rumble of its chamber under it, for a river through a cave (all 22 s of it)
    ("cave_drips", "caves/609161_938246-hq.ogg", 3.0, 40.0, 4.0),
    ("lush_drips", "caves/452297_612689-hq.ogg", 5.0, 40.0, 3.0),
    ("soft_drips", "caves/459983_6253486-hq.ogg", 166.0, 50.0, 4.0),
    ("cave_river", "caves/552485_9847211-hq.ogg", 0.0, 22.0, 3.0),
]

# name, source, how, [fade s, default 0.008]: ("whole",) the file; ("peaks", n, before, after) its n loudest moments, cut
# round each; ("chunks", n, seconds) n cuts spread evenly through a steady file. A longer fade swells a burst in and out.
SHOTS = [
    ("calving", "ice-snow/271008_4119059-hq.ogg", ("peaks", 5, 0.25, 2.6)),
    ("blowhole", "water/222642_1431924-hq.ogg", ("peaks", 2, 0.4, 5.5)),
    ("woodpecker_a", "birds/187861_93137-hq.ogg", ("whole",)),
    ("woodpecker_b", "birds/187862_93137-hq.ogg", ("whole",)),
    ("crow", "birds/250095_2708556-hq.ogg", ("whole",)),
    ("crow_call", "birds/181088_3373128-hq.ogg", ("peaks", 3, 0.2, 1.6)),
    ("duck", "birds/179344_544580-hq.ogg", ("peaks", 3, 0.2, 1.5)),
    ("owl_a", "birds/450214_9336600-hq.ogg", ("whole",)),
    ("owl_b", "birds/558397_556505-hq.ogg", ("whole",)),
    # (single drops cut from a cave's drips, and ice cracking close by)
    ("drip_a", "water/876690_14047045-hq.ogg", ("peaks", 8, 0.03, 0.9)),
    ("drip_b", "water/402929_270868-hq.ogg", ("peaks", 6, 0.03, 0.9)),
    ("crack_a", "ice-snow/262633_3175560-hq.ogg", ("whole",)),
    ("crack_b", "ice-snow/342546_3562222-hq.ogg", ("peaks", 3, 0.1, 1.4)),
    ("egret", "birds/541377_12021741-hq.ogg", ("peaks", 2, 0.3, 2.2)),
    *[(f"gull_{i}", f"birds/Seagull Ambient {i}.wav", ("whole",)) for i in range(1, 8)],
    ("gull_big_1", "birds/Seagull Big Ambient.wav", ("whole",)),
    ("gull_big_2", "birds/Seagull Big Ambient 2.wav", ("whole",)),
    # (a harbour's gulls, once a bed of 24 s: now calls among the others)
    ("gull_harbour", "birds/748894_12852457-hq.ogg", ("peaks", 4, 0.3, 2.5), 0.05),
    # open country's birds (once a bed of 31 s, heard to repeat): calls cut from it
    ("lark", "birds/birds-isaiah658.ogg", ("peaks", 8, 0.3, 2.2), 0.05),
    # the desert: a hawk far off, a few birds at first light
    ("hawk", "desert/875513_16682330-hq.ogg", ("peaks", 3, 0.2, 2.5), 0.05),
    ("desert_bird", "desert/732076_13034863-hq.ogg", ("peaks", 3, 0.3, 2.5), 0.08),
    # the savanna's birds
    ("hornbill", "savanna/113120_1909897-hq.ogg", ("peaks", 2, 0.5, 3.0), 0.08),
    ("hornbill_b", "savanna/875887_15895934-hq.ogg", ("whole",), 0.05),
    ("guineafowl", "savanna/386985_2291325-hq.ogg", ("peaks", 3, 0.3, 3.0), 0.05),
    ("spurfowl", "savanna/867600_15895934-hq.ogg", ("whole",), 0.05),
    ("weaver", "savanna/535814_9159316-hq.ogg", ("peaks", 4, 0.5, 3.5), 0.4),
    # insects, in bursts with gaps: cicadas swelling and dying away in the heat, a cricket's chirping at night, a
    # katydid's rattle, and now and then a whole night on the Serengeti (an elephant's rumble in it)
    ("cicada", "insects/493059_2058051-hq.ogg", ("peaks", 4, 1.5, 4.0), 0.7),
    ("cicada_b", "insects/542230_9837480-hq.ogg", ("peaks", 2, 1.5, 3.5), 0.7),
    ("chirp", "insects/328966_850678-hq.ogg", ("chunks", 4, 2.6), 0.2),
    ("katydid", "insects/637065_6922646-hq.ogg", ("whole",), 0.2),
    ("serengeti", "savanna/818986_676927-hq.ogg", ("whole",), 2.0),
    # the caves': a crystal ringing (a wine glass struck, and one sung by a wet finger, swelling in), metal groaning
    # (two creaks, each whole) and dripping on thin metal (single drops) round the copper
    ("crystal_a", "caves/716907_13167176-hq.ogg", ("peaks", 1, 0.1, 3.4)),
    ("crystal_b", "caves/447799_5923045-hq.ogg", ("peaks", 1, 1.2, 3.0), 0.4),
    ("metal_creak_a", "caves/119468_1819253-hq.ogg", ("whole",), 0.02),
    ("metal_creak_b", "caves/238289_1554038-hq.ogg", ("whole",), 0.02),
    ("metal_drip", "caves/683778_14876768-hq.ogg", ("peaks", 6, 0.03, 0.5)),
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
        # (a raised cosine: a long fade swells rather than ramps)
        ramp = np.sin(np.linspace(0.0, np.pi / 2, n)) ** 2
        x[:n] *= ramp
        x[-n:] *= ramp[::-1]
    return x


def limit(x, ceiling=0.89, most_db=12.0):
    """Brings a bed to RMS -24 dBFS, its rare loud moments (a wave's slap, a bird close by, a drop) held under
    `ceiling` by a limiter (5 ms look-ahead, 150 ms release) doing at most `most_db` of reduction; a file that would
    need more is left quieter (the mix's gain makes up the rest)."""
    from scipy.ndimage import maximum_filter1d, minimum_filter1d
    from scipy.signal import lfilter
    rms = np.sqrt(np.mean(x * x))
    x = x * 10 ** (-24 / 20) / max(rms, 1e-9)
    most = 10 ** (most_db / 20)
    if np.max(np.abs(x)) > ceiling * most:
        x *= ceiling * most / np.max(np.abs(x))
    env = maximum_filter1d(np.abs(x), size=int(0.005 * RATE) * 2 + 1)
    g = np.minimum(1.0, ceiling / np.maximum(env, 1e-9))
    held = minimum_filter1d(g, size=int(0.15 * RATE))
    a = np.exp(-1.0 / (0.02 * RATE))
    smooth = lfilter([1 - a], [1.0, -a], held, zi=[held[0] * a])[0]
    return np.clip(x * np.minimum(g, smooth), -ceiling, ceiling)


def chunks(x, n, seconds):
    m = int(seconds * RATE)
    if len(x) <= m:
        return [x.copy()]
    return [x[a: a + m].copy() for a in np.linspace(0, len(x) - m, n).astype(int)]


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


def bed(src, name, path, start, length, fade, *hp):
    x = limit(highpass(decode(src / path, start, length), *hp))
    out = OUT / f"{name}.ogg"
    encode(x, out)
    return (name, "bed", fade, len(x) / RATE, out.stat().st_size, path)


def notice_row(r):
    n, k, _, s, _, p = r
    return f"| `{n}.ogg` | {k} | {s:.1f} | `{p}` |"


def table_row(r):
    n, k, fade = r[:3]
    return (f'    File {{ name: "{n}", ogg: include_bytes!("../data/sounds/{n}.ogg"), '
            f'shot: {str(k == "shot").lower()}, fade: {fade:.1f} }},')


def put(lines, row, key, is_bed):
    """Replaces the line holding `key` with `row`, or puts `row` after the last bed's line (the beds come first)."""
    for i, l in enumerate(lines):
        if key in l:
            lines[i] = row
            return
    last = max(i for i, l in enumerate(lines) if is_bed(l))
    lines.insert(last + 1, row)


def only(src, names):
    """Encodes just the beds `names`, and puts their rows in NOTICE.md and the table, every other file untouched (a
    re-encode changes every file's bytes, so the whole set is made again only when it must be)."""
    beds = {b[0]: b for b in BEDS}
    unknown = [n for n in names if n not in beds]
    if unknown:
        sys.exit(f"no such bed: {', '.join(unknown)}")
    rows = [bed(src, *beds[n]) for n in names]
    nl = "\n"
    notice = (OUT / "NOTICE.md").read_text(encoding="utf-8").replace("\r\n", nl).split(nl)
    head = notice[:notice.index("---")]
    for r in rows:
        put(head, notice_row(r), f"| `{r[0]}.ogg` |", lambda l: l.startswith("| `") and "| bed |" in l)
    # (the sources' notice after the rule, read again: it credits the new source; as main() writes it)
    sources = (src.parent / "NOTICE.md").read_text(encoding="utf-8").replace("\r\n", nl)
    text = nl.join(head + ["---", "", sources])
    (OUT / "NOTICE.md").write_text(text + nl, encoding="utf-8", newline=nl)
    table = TABLE.read_text(encoding="utf-8").replace("\r\n", nl).split(nl)
    for r in rows:
        put(table, table_row(r), f'name: "{r[0]}"', lambda l: "shot: false" in l)
    TABLE.write_text(nl.join(table), encoding="utf-8", newline=nl)
    for n, k, _, s, size, _ in rows:
        print(f"  {n:18} {k:4} {s:6.1f} s {size / 1024:7.0f} KiB")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", help="the sources (default: horizon-wilds/sounds/src beside this checkout)")
    ap.add_argument("--only", action="append", metavar="BED",
                    help="encode just this bed (again), leaving every other shipped file as it is; repeatable")
    args = ap.parse_args()
    src = Path(args.src) if args.src else find_src()
    if not src or not src.is_dir():
        sys.exit("no sources: give --src (horizon-wilds/sounds/src)")
    if shutil.which("ffmpeg") is None:
        sys.exit("ffmpeg is needed")
    if args.only:
        return only(src, args.only)
    # (emptied, not removed: a shell or player may have the folder open)
    OUT.mkdir(parents=True, exist_ok=True)
    for old in OUT.iterdir():
        old.unlink()
    rows = []  # (name, kind, fade, seconds, size, source)
    for b in BEDS:
        rows.append(bed(src, *b))
    for name, path, how, *fade in SHOTS:
        x = highpass(decode(src / path))
        cuts = [x] if how[0] == "whole" else peaks(x, *how[1:]) if how[0] == "peaks" else chunks(x, *how[1:])
        for i, c in enumerate(cuts):
            c = edges(c, 1000.0 * (fade[0] if fade else 0.008))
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
    lines += [notice_row(r) for r in rows]
    lines += ["", "---", "", notice]
    (OUT / "NOTICE.md").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    # the table the mod builds the files in with
    rs = ["// Generated by tools/sounds.py: the recorded sounds the mod ships (data/sounds, NOTICE.md there). Don't edit.",
          "", "pub struct File {", "    pub name: &'static str,", "    pub ogg: &'static [u8],",
          "    /// A one-shot (played once a time), else a bed (looped by crossfading its ends over `fade` seconds).",
          "    pub shot: bool,", "    pub fade: f32,", "}", "", "pub const FILES: &[File] = &["]
    rs += [table_row(r) for r in rows]
    rs.append("];")
    TABLE.write_text("\n".join(rs) + "\n", encoding="utf-8", newline="\n")
    total = sum(r[4] for r in rows)
    print(json.dumps({"files": len(rows), "bytes": total, "seconds": round(sum(r[3] for r in rows), 1)}))
    for n, k, _, s, size, _ in rows:
        print(f"  {n:18} {k:4} {s:6.1f} s {size / 1024:7.0f} KiB")


if __name__ == "__main__":
    main()
