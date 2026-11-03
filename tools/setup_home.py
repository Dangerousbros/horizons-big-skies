"""Get the Horizons: Big Skies game home ready: run by play.cmd before every start.

    python tools/setup_home.py HOME [--from DIR]

The first time, HOME is made a Horizon Skies instance: your options, keys, name and servers copied from --from
(default %APPDATA%/horizon), vanilla clouds and the game's own fog and rain off (the weather mod draws its own), and
the far terrain on and smooth. After that your settings are left as you set them. Each time, the Skies mod in HOME
is brought up to the build in skies/dist/skies, and turned on unless you turned it off in horizon-mods.txt.
"""
import argparse, filecmp, os, re, shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
MOD = HERE / "skies" / "dist" / "skies"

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
    # a clean instance runs the weather alone
    (home / "horizon-mods.txt").write_text("mod.skies:true\n", encoding="utf-8")
    print(f"set up {home}")

if not (MOD / "mod.wasm").exists():
    raise SystemExit(f"Horizon Skies is not built yet ({MOD}): run tools\\build.cmd")
dest = home / "horizon-mods" / "skies"
files = [p.name for p in MOD.iterdir()]
if not dest.exists() or filecmp.cmpfiles(MOD, dest, files, shallow=False)[1:] != ([], []):
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(MOD, dest)
    print(f"installed Horizon Skies into {dest}")
lst = home / "horizon-mods.txt"
lines = [l for l in lst.read_text(encoding="utf-8", errors="surrogateescape").splitlines() if l.strip()]
if not any(l.startswith("mod.skies:") for l in lines):
    lst.write_text("\n".join(lines + ["mod.skies:true"]) + "\n", encoding="utf-8", errors="surrogateescape")
