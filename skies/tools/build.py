"""Build Big Skies (Horizon Skies) (mod/, Rust built for WebAssembly by `cargo horizon-mod build`) into dist/skies, and optionally
install it.

    python tools/build.py                       build dist/skies
    python tools/build.py --instance HOME       also make HOME a clean Horizon game home for the weather: the mod
                                                turned on, vanilla clouds off, LOD Distance 512; your keys, name and
                                                options copied from --from (default %APPDATA%/horizon) the first time
    python tools/build.py --install HOME        copy the mod into an existing game home and turn it on

Run it inside the Visual Studio build environment (tools\build.cmd sets it up) so cargo links. Install with the
game closed.
"""
import argparse, os, re, shutil, subprocess, sys, zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MOD = ROOT / "mod"
OUT = ROOT / "dist" / "skies"

ap = argparse.ArgumentParser()
ap.add_argument("--cargo-horizon-mod", default=shutil.which("cargo-horizon-mod") or str(Path.home() / "horizon-orbital/target/release/cargo-horizon-mod.exe"))
ap.add_argument("--install", help="an existing game home: copies the mod into horizon-mods/ and turns it on")
ap.add_argument("--instance", help="a game home to set up (or refresh) as a clean weather instance")
ap.add_argument("--from", dest="source", default=str(Path(os.environ.get("APPDATA", Path.home())) / "horizon"), help="the home to copy options from")
args = ap.parse_args()

subprocess.run([args.cargo_horizon_mod, "horizon-mod", "build"], cwd=MOD, check=True)
hmod = MOD / "target" / "horizon-mod" / "skies.hmod"
if OUT.exists():
    shutil.rmtree(OUT)
OUT.mkdir(parents=True)
with zipfile.ZipFile(hmod) as z:
    (OUT / "mod.wasm").write_bytes(z.read("mod.wasm"))
shutil.copy(MOD / "horizon-mod.toml", OUT / "horizon-mod.toml")
for f in ("README.md", "NOTICE"):
    if (ROOT / f).exists():
        shutil.copy(ROOT / f, OUT / f)
print(f"built {OUT} (mod.wasm {(OUT / 'mod.wasm').stat().st_size / 1e3:.0f} KB)")


def set_option(text, key, value):
    line = f"{key}:{value}"
    if re.search(rf"^{re.escape(key)}:.*$", text, re.M):
        return re.sub(rf"^{re.escape(key)}:.*$", line, text, flags=re.M)
    return text.rstrip("\n") + "\n" + line + "\n"


def install(home, only=False):
    dest = home / "horizon-mods" / "skies"
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(OUT, dest)
    lst = home / "horizon-mods.txt"
    lines = [l for l in (lst.read_text().splitlines() if lst.exists() else []) if l.strip()]
    if only:
        # a clean instance runs the weather alone
        lines = [re.sub(r":true$", ":false", l) for l in lines if not l.startswith("mod.skies:")]
    else:
        lines = [l for l in lines if not l.startswith("mod.skies:")]
    lines.append("mod.skies:true")
    lst.write_text("\n".join(lines) + "\n")
    print(f"installed into {dest}")


if args.instance:
    home = Path(args.instance)
    src = Path(args.source)
    home.mkdir(parents=True, exist_ok=True)
    for f in ("options.txt", "horizon-graphics.txt", "horizon-player.txt", "horizon-mod-keys.txt", "servers.dat"):
        if (src / f).exists() and not (home / f).exists():
            shutil.copy(src / f, home / f)
    opts = home / "options.txt"
    text = opts.read_text() if opts.exists() else ""
    # the mod draws the clouds; vanilla's would float through them
    text = set_option(text, "renderClouds", '"false"')
    opts.write_text(text)
    gfx = home / "horizon-graphics.txt"
    text = gfx.read_text() if gfx.exists() else ""
    # the distant terrain reaches to where the air hazes it into the sky
    m = re.search(r"^lodDistance:(\d+)", text, re.M)
    if not m or int(m.group(1)) < 512:
        text = set_option(text, "lodDistance", "512")
    # the mod hazes the distance itself (the game's fog would grey it twice), and draws the rain and snow close by
    # (the game's own streaks would stand in front of the mod's sky)
    text = set_option(text, "fog", "false")
    text = set_option(text, "weather", "false")
    gfx.write_text(text)
    install(home, only=True)
elif args.install:
    install(Path(args.install))
