"""Read the features proof back from a running game (docs/features-proof.md): the blocks about each place, through
horizon-ctl's `blocks` (tiled under its 32768-block limit), with the counts that show each proof item.

    python ranges/tools/features_ingame.py CTL [--control PATH] [--out report.json] [--shots DIR]

CTL is the playtest's horizon-ctl.exe; --control its HORIZON_CONTROL file (the playtest's home\\control.json), so another
game's socket is never used. Each place is teleported to (spectator, the camera's pose), waited for, read and, with
--shots, screenshotted. The places are the ones in ranges-playtest-3-features/go.ps1.
"""
import argparse, collections, json, os, subprocess, sys, time
from pathlib import Path

# name: (camera x y z yaw pitch, box x1 y1 z1 x2 y2 z2 to read, blocks to count)
PLACES = {
    "oak": ("-2852 96 -382 -129 12", (-2834, 60, -416, -2814, 110, -396), ["minecraft:oak_log", "minecraft:vine"]),
    "azalea": ("-2856 76 -455 135 45", (-2880, 60, -480, -2850, 80, -450),
               ["minecraft:azalea_leaves", "minecraft:flowering_azalea_leaves", "minecraft:water"]),
    "clearing": ("648 118 -592 180 72", (636, 90, -612, 662, 115, -588),
                 ["minecraft:podzol", "minecraft:coarse_dirt", "minecraft:moss_block", "minecraft:andesite",
                  "minecraft:mossy_cobblestone"]),
    "fossil": ("-2292 98 -108 180 45", (-2310, 70, -140, -2275, 100, -105), ["minecraft:bone_block"]),
    "cliffore": ("-2228 88 -158 135 25", (-2245, 65, -175, -2225, 100, -155),
                 ["minecraft:coal_ore", "minecraft:iron_ore", "minecraft:copper_ore"]),
}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("ctl")
    ap.add_argument("--control")
    ap.add_argument("--out")
    ap.add_argument("--shots")
    ap.add_argument("--only", nargs="*")
    args = ap.parse_args()
    env = dict(os.environ)
    if args.control:
        env["HORIZON_CONTROL"] = args.control

    def ctl(*a, timeout=60):
        r = subprocess.run([args.ctl, "--timeout", str(timeout - 5), *map(str, a)], capture_output=True, text=True,
                           env=env, timeout=timeout)
        return json.loads(r.stdout) if r.stdout.strip().startswith("{") else {"raw": r.stdout + r.stderr}

    def box(x1, y1, z1, x2, y2, z2):
        out = []
        step = 16
        for x in range(x1, x2 + 1, step):
            for z in range(z1, z2 + 1, step):
                xa, za = min(x + step - 1, x2), min(z + step - 1, z2)
                ys = max(1, 32768 // ((xa - x + 1) * (za - z + 1)))
                for y in range(y1, y2 + 1, ys):
                    r = ctl("blocks", x, y, z, xa, min(y + ys - 1, y2), za)
                    # names carry their state ("minecraft:oak_log[axis=y]"): the block's name alone
                    out += [[x_, y_, z_, s.split("[")[0]] for x_, y_, z_, s in r.get("blocks", [])]
        return out

    report = {}
    for name, (pose, area, wanted) in PLACES.items():
        if args.only and name not in args.only:
            continue
        ctl("command", f"tp @s {pose}")
        ctl("wait-ready", 180, timeout=200)
        time.sleep(2)
        blocks = box(*area)
        counts = collections.Counter(b[3] for b in blocks)
        found = {w: counts.get(w, 0) for w in wanted}
        entry = {"pose": pose, "box": area, "counts": found}
        if name == "oak":
            logs = [b for b in blocks if b[3] == "minecraft:oak_log"]
            cols = collections.Counter((b[0], b[2]) for b in logs)
            tall = {f"{x} {z}": n for (x, z), n in cols.items() if n >= 15}
            entry["tall_log_columns"] = tall
            entry["highest_log"] = max((b[1] for b in logs), default=None)
        if args.shots:
            Path(args.shots).mkdir(parents=True, exist_ok=True)
            time.sleep(3)
            ctl("screenshot", str(Path(args.shots, f"{name}.png").resolve()), timeout=90)
        report[name] = entry
        print(name, json.dumps(entry))
    if args.out:
        Path(args.out).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main())
