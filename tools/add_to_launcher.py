"""Add Horizons: Big Skies to the Horizon launcher, as an instance of its own: run by add-to-launcher.cmd.

    python tools/add_to_launcher.py [--launcher EXE] [--name NAME] [--version TAG]

1. Imports bin/launcher/horizon-client.exe (the small program that starts the Big Skies game, built by
   tools\\build.cmd) as a version of its own (`horizon-launcher import-build`), on the game files of your selected
   release or Nightly. Nothing signed it, so the launcher asks you to trust it: this script passes --trust-unsigned,
   which is why you run it yourself.
2. Puts the launcher's selected version back to what it was (an import selects itself).
3. Makes the instance NAME (default "Big Skies") if it isn't there yet and keeps it on that version.

Run it again after tools\\build.cmd changed the program in bin\\launcher (rare: rebuilding the game itself doesn't
need it). The version an earlier run imported is removed once the instance has moved off it.
"""
import argparse, json, os, shutil, subprocess, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
PROGRAM = HERE / "bin" / "launcher" / "horizon-client.exe"
# The version the last run imported, so the next one can tidy it away.
STATE = HERE / "bin" / "launcher" / "imported.txt"
ICON = "#5aa9e6"

ap = argparse.ArgumentParser()
ap.add_argument("--launcher", help="horizon-launcher.exe (default: on the PATH, then your Desktop, Downloads and the "
                                   "launcher's install folder)")
ap.add_argument("--name", default="Big Skies", help="the instance's name (default: Big Skies)")
ap.add_argument("--version", help="the installed release or Nightly whose game files it plays with (default: the "
                                  "selected one, else the newest)")
args = ap.parse_args()


def find_launcher():
    if args.launcher:
        return Path(args.launcher)
    found = shutil.which("horizon-launcher")
    if found:
        return Path(found)
    home = Path.home()
    local = Path(os.environ.get("LOCALAPPDATA", home / "AppData" / "Local"))
    for p in (home / "Desktop" / "horizon-launcher.exe", home / "OneDrive" / "Desktop" / "horizon-launcher.exe",
              home / "Downloads" / "horizon-launcher.exe",
              local / "Programs" / "Horizon Launcher" / "horizon-launcher.exe",
              local / "Programs" / "horizon-launcher" / "horizon-launcher.exe"):
        if p.is_file():
            return p
    raise SystemExit("Could not find horizon-launcher.exe: give it with --launcher PATH.")


LAUNCHER = find_launcher()


def launcher(*words, check=True):
    r = subprocess.run([str(LAUNCHER), *words], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if check and r.returncode != 0:
        raise SystemExit(f"horizon-launcher {' '.join(words)}: {(r.stderr or r.stdout).strip()}")
    return r


def launcher_json(*words):
    out = launcher(*words, "--json").stdout
    return json.loads(out) if out.strip() else None


if not PROGRAM.is_file():
    raise SystemExit(f"{PROGRAM} is not built yet: run tools\\build.cmd.")

before = (launcher_json("settings") or {}).get("selected_version")
words = ["import-build", str(PROGRAM), "--trust-unsigned"]
if args.version:
    words += ["--version", args.version]
tag = launcher_json(*words)["imported"]
print(f"Imported the Big Skies starter as {tag}.")
if before and before != tag:
    launcher("settings", "selected-version", before)

instances = launcher_json("instance", "list") or []
mine = next((i for i in instances if i["name"].lower() == args.name.lower()), None)
if mine is None:
    mine = launcher_json("instance", "create", args.name)
    print(f"Made the instance \"{mine['name']}\" in {mine['home']}.")
launcher("instance", "version", mine["id"], tag)
if not mine.get("icon"):
    launcher("instance", "icon", mine["id"], ICON, check=False)

# The version an earlier run imported, unless something still plays it.
previous = STATE.read_text().strip() if STATE.is_file() else ""
STATE.write_text(tag + "\n")
if previous and previous != tag:
    in_use = any(i.get("version") == previous for i in launcher_json("instance", "list") or [])
    selected = (launcher_json("settings") or {}).get("selected_version")
    if not in_use and selected != previous:
        if launcher("remove", previous, check=False).returncode == 0:
            print(f"Removed {previous}, the starter an earlier run imported.")

print(f"\"{mine['name']}\" plays Horizons: Big Skies: pick it in the launcher's sidebar and press Play.")
print(f"Its game folder (worlds, options) is {mine['home']}; settings.txt here still sets what's on.")
