"""Get the Horizons: Big Skies game home ready: run by play.cmd before every start.

    python tools/setup_home.py HOME [--from DIR] [--mods skies=on,rivers=on] [--aurora off|low|medium|high]

The first time, HOME is made a Big Skies instance: your options, keys, name and servers copied from --from (default
%APPDATA%/horizon), and the far terrain on and smooth. After that your settings are left as you set them.

Each time, the pack's mods in HOME are brought up to their builds (skies/dist/skies, rivers/dist/rivers) and turned
on or off as --mods says (settings.txt's skies and rivers). Other mods in horizon-mods.txt are left alone. Skies
draws its own clouds, haze and rain, so when it is turned on vanilla's clouds, fog and weather are turned off, and
when it is turned off they are turned back on; only when that setting changes, so your own choices in Options stand
in between.

Soft biome edges (grass, leaves and water changing colour over about 30 blocks at a biome's edge: softBiomes in
horizon-graphics.txt) are turned on once, the first start that knows them; after that the line is yours.

--aurora (settings.txt's aurora and aurora_quality) is written to horizon-graphics.txt each time: Aurora, the game's
own shader, has no switch in Options yet, so settings.txt is where it is chosen.
"""
import argparse, filecmp, os, re, shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
# (id, name, build, how to get the build)
MODS = [
    ("skies", "Horizon Skies", HERE / "skies" / "dist" / "skies", "run tools\\build.cmd"),
    ("rivers", "Horizon Rivers", HERE / "rivers" / "dist" / "rivers", "run tools\\build.cmd"),
]

ap = argparse.ArgumentParser()
ap.add_argument("home")
ap.add_argument("--from", dest="source", default=str(Path(os.environ.get("APPDATA", Path.home())) / "horizon"))
ap.add_argument("--mods", default="", help="id=on|off,... for the pack's mods (default: all on)")
ap.add_argument("--aurora", choices=("off", "low", "medium", "high"), help="Aurora's quality (default: left as it is)")
args = ap.parse_args()
home, src = Path(args.home), Path(args.source)
wanted = {m[0]: True for m in MODS}
for item in filter(None, args.mods.split(",")):
    key, _, value = item.partition("=")
    if key not in wanted or value not in ("on", "off"):
        raise SystemExit(f"--mods: {item!r} is not one of {', '.join(wanted)} =on or =off")
    wanted[key] = value == "on"


def read(path):
    return path.read_text(encoding="utf-8", errors="surrogateescape") if path.exists() else ""


def write(path, text):
    path.write_text(text, encoding="utf-8", errors="surrogateescape")


def set_option(text, key, value):
    line = f"{key}:{value}"
    if re.search(rf"^{re.escape(key)}:.*$", text, re.M):
        return re.sub(rf"^{re.escape(key)}:.*$", line, text, flags=re.M)
    return text.rstrip("\n") + "\n" + line + "\n"


def same_tree(a, b):
    """Whether folder b holds exactly a's files, byte for byte."""
    if not b.is_dir():
        return False
    cmp = filecmp.dircmp(a, b)
    if cmp.left_only or cmp.right_only or cmp.funny_files:
        return False
    if filecmp.cmpfiles(a, b, cmp.common_files, shallow=False)[1:] != ([], []):
        return False
    return all(same_tree(a / d, b / d) for d in cmp.common_dirs)


if not (home / "horizon-mods.txt").exists():
    home.mkdir(parents=True, exist_ok=True)
    for f in ("options.txt", "horizon-graphics.txt", "horizon-player.txt", "horizon-mod-keys.txt", "servers.dat"):
        if (src / f).exists() and not (home / f).exists():
            shutil.copy(src / f, home / f)
    gfx = home / "horizon-graphics.txt"
    text = read(gfx)
    m = re.search(r"^lodDistance:(\d+)", text, re.M)
    if not m or int(m.group(1)) < 512:
        text = set_option(text, "lodDistance", "512")
    write(gfx, set_option(text, "farTerrain", "smooth"))
    # a clean instance runs the pack's own mods alone
    write(home / "horizon-mods.txt", "")
    print(f"set up {home}")

# vanilla's clouds, fog and rain: off under Skies (it draws its own), back on without it, when that changes
state = home / "big-skies-state.txt"
was = dict(l.split("=", 1) for l in read(state).splitlines() if "=" in l)
skies = "on" if wanted["skies"] else "off"
if was.get("skies") != skies:
    vanilla = '"false"' if wanted["skies"] else '"true"'
    opts = home / "options.txt"
    write(opts, set_option(read(opts), "renderClouds", vanilla))
    gfx = home / "horizon-graphics.txt"
    flag = "false" if wanted["skies"] else "true"
    write(gfx, set_option(set_option(read(gfx), "fog", flag), "weather", flag))
    if "skies" in was:
        print(f"vanilla clouds, fog and weather {'off (Skies draws its own)' if wanted['skies'] else 'back on'}")
    was["skies"] = skies
    write(state, "".join(f"{k}={v}\n" for k, v in was.items()))

if was.get("soft_biomes") != "set":
    gfx = home / "horizon-graphics.txt"
    write(gfx, set_option(read(gfx), "softBiomes", "true"))
    was["soft_biomes"] = "set"
    write(state, "".join(f"{k}={v}\n" for k, v in was.items()))
    print("soft biome edges on (softBiomes:false in horizon-graphics.txt turns them off)")

if args.aurora:
    gfx = home / "horizon-graphics.txt"
    text = read(gfx)
    if not re.search(rf"^aurora:{args.aurora}$", text, re.M):
        write(gfx, set_option(text, "aurora", args.aurora))

lst = home / "horizon-mods.txt"
lines = [l for l in read(lst).splitlines() if l.strip()]
for mod_id, name, build, how in MODS:
    lines = [l for l in lines if not l.startswith(f"mod.{mod_id}:")]
    on = wanted[mod_id]
    if on and not (build / "mod.wasm").exists():
        raise SystemExit(f"{name} is not built yet ({build}): {how}, or turn it off ({mod_id}=off in settings.txt)")
    if (build / "mod.wasm").exists():
        dest = home / "horizon-mods" / mod_id
        if not same_tree(build, dest):
            if dest.exists():
                shutil.rmtree(dest)
            shutil.copytree(build, dest)
            print(f"installed {name} into {dest}")
    lines.append(f"mod.{mod_id}:{'true' if on else 'false'}")
write(lst, "\n".join(lines) + "\n")
