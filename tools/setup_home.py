"""Get the Horizons: Big Skies game home ready: run by play.cmd before every start.

    python tools/setup_home.py HOME [--from DIR]

The first time, HOME is made a Horizon Skies instance: your options, keys, name and servers copied from --from
(default %APPDATA%/horizon), vanilla clouds and the game's own fog and rain off (the weather mod draws its own), and
the far terrain on and smooth. After that your settings are left as you set them. Each time, the Skies and Rivers
mods in HOME are brought up to the builds in skies/dist/skies and rivers/dist/rivers, and each turned on unless you
turned it off in horizon-mods.txt.
"""
import argparse, filecmp, os, re, shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
# (id, name, build)
MODS = [
    ("skies", "Horizon Skies", HERE / "skies" / "dist" / "skies"),
    ("rivers", "Horizon Rivers", HERE / "rivers" / "dist" / "rivers"),
]

ap = argparse.ArgumentParser()
ap.add_argument("home")
ap.add_argument("--from", dest="source", default=str(Path(os.environ.get("APPDATA", Path.home())) / "horizon"))
args = ap.parse_args()
home, src = Path(args.home), Path(args.source)


def set_option(text, key, value):
    line = f"{key}:{value}"
    if re.search(rf"^{re.escape(key)}:.*$", text, re.M):
        return re.sub(rf"^{re.escape(key)}:.*$", line, text, flags=re.M)
    return text.rstrip("\n") + "\n" + line + "\n"


if not (home / "horizon-mods.txt").exists():
    home.mkdir(parents=True, exist_ok=True)
    for f in ("options.txt", "horizon-graphics.txt", "horizon-player.txt", "horizon-mod-keys.txt", "servers.dat"):
        if (src / f).exists() and not (home / f).exists():
            shutil.copy(src / f, home / f)
    opts = home / "options.txt"
    # the mod draws the clouds; vanilla's would float through them
    opts.write_text(set_option(opts.read_text(encoding="utf-8", errors="surrogateescape") if opts.exists() else "", "renderClouds", '"false"'), encoding="utf-8", errors="surrogateescape")
    gfx = home / "horizon-graphics.txt"
    text = gfx.read_text(encoding="utf-8", errors="surrogateescape") if gfx.exists() else ""
    m = re.search(r"^lodDistance:(\d+)", text, re.M)
    if not m or int(m.group(1)) < 512:
        text = set_option(text, "lodDistance", "512")
    text = set_option(text, "farTerrain", "smooth")
    # the mod hazes the distance and draws the rain and snow itself
    text = set_option(text, "fog", "false")
    text = set_option(text, "weather", "false")
    gfx.write_text(text, encoding="utf-8", errors="surrogateescape")
    # a clean instance runs the package's own mods alone
    (home / "horizon-mods.txt").write_text("mod.skies:true\nmod.rivers:true\n", encoding="utf-8")
    print(f"set up {home}")

for mod_id, name, build in MODS:
    if not (build / "mod.wasm").exists():
        raise SystemExit(f"{name} is not built yet ({build}): run tools\\build.cmd")
    dest = home / "horizon-mods" / mod_id
    files = [p.name for p in build.iterdir()]
    if not dest.exists() or filecmp.cmpfiles(build, dest, files, shallow=False)[1:] != ([], []):
        if dest.exists():
            shutil.rmtree(dest)
        shutil.copytree(build, dest)
        print(f"installed {name} into {dest}")
    lst = home / "horizon-mods.txt"
    lines = [l for l in lst.read_text(encoding="utf-8", errors="surrogateescape").splitlines() if l.strip()]
    if not any(l.startswith(f"mod.{mod_id}:") for l in lines):
        lst.write_text("\n".join(lines + [f"mod.{mod_id}:true"]) + "\n", encoding="utf-8", errors="surrogateescape")
