"""Package Horizon Wilds as a native Horizon mod, for the Horizon launcher.

    python tools/build.py [--out dist/wilds.hnmod] [--bundles DIR] [--with-skies PATH]

Writes `dist/wilds.hnmod` (drop it in an instance's `horizon-native-mods/` from the launcher's Mods page, or publish
it) and the same files unpacked as `dist/bundles/wilds/`, which `horizon-launcher native-build dist/bundles` builds
straight from the folder. `--with-skies PATH` (a checkout of Horizons: Big Skies) also writes Big Skies' native bundle
beside it, so one build makes a game with both.

Nothing is compiled here: the launcher compiles the mod into the game. `tools/cargo.cmd check --manifest-path
dev/Cargo.toml` checks it against a local Horizon checkout first.
"""
import argparse, json, re, shutil, subprocess, sys, zipfile
from pathlib import Path

# The Horizon commit the mod was made and checked on (Nightly 2026-11-08, tag nightly-source/2026-11-08-fdc87ae), the
# hook points' version there (its NATIVE_HOOKS_API: the mod builds on that Horizon or any later one), and the
# horizon-mixins commit that Nightly's launcher builds with.
HORIZON = "fdc87aecdbd116bf1e08adcd062fcbaea8c2e2ca"
HOOKS = 411
MIXINS = "5a64af938ec86b00d53d16a408aabc0038fb3e57"
ID = "wilds"

HERE = Path(__file__).resolve().parent.parent
MOD = HERE / "mod"

ap = argparse.ArgumentParser()
ap.add_argument("--out", default=str(HERE / "dist" / f"{ID}.hnmod"))
ap.add_argument("--bundles", default=str(HERE / "dist" / "bundles"), help="where the unpacked bundle goes (as DIR/wilds/)")
ap.add_argument("--with-skies", metavar="PATH", help="a Horizons: Big Skies checkout: its native bundle is written beside this one")
args = ap.parse_args()

version = re.search(r'(?m)^version\s*=\s*"([^"]+)"', (MOD / "api" / "Cargo.toml").read_text(encoding="utf-8")).group(1)

# path in the bundle -> text (or bytes, for the recorded sounds). Only what a registry file may hold
# (docs/api/mod-files.md): .rs and .toml files, a crate's data/ folder, and its licence.
files = {
    "horizon-mixin.toml": (MOD / "horizon-mixin.toml").read_text(encoding="utf-8")
    .replace("@VERSION@", version).replace("@HORIZON@", HORIZON),
    "LICENSE": (HERE / "LICENSE").read_text(encoding="utf-8"),
    "api/Cargo.toml": (MOD / "api" / "Cargo.toml").read_text(encoding="utf-8"),
    "api/LICENSE": (HERE / "LICENSE").read_text(encoding="utf-8"),
}
for src in sorted((MOD / "api" / "src").glob("*.rs")):
    files[f"api/src/{src.name}"] = src.read_text(encoding="utf-8")
for data in sorted((MOD / "api" / "data").rglob("*")):
    if data.is_file():
        rel = data.relative_to(MOD).as_posix()
        # the sounds (OGG Vorbis, made by tools/sounds.py, with their NOTICE.md) as they are; the shaders as text
        files[rel] = data.read_bytes() if data.suffix == ".ogg" else data.read_text(encoding="utf-8")
if len(files) > 512:
    sys.exit(f"{len(files)} files: a registry file holds 512 at most")

manifest = {"schema": 1, "id": ID, "version": version, "game": "26.3", "horizon": HORIZON, "mixins": MIXINS, "hooks": HOOKS}

out = Path(args.out)
out.parent.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("horizon-native.json", json.dumps(manifest, indent=2) + "\n")
    for path, text in files.items():
        z.writestr(f"mixins/{ID}/{path}", text)
print(f"wrote {out} (Horizon Wilds {version}, {len(files)} files, hook points {HOOKS}, checked on Horizon {HORIZON[:9]})")

root = Path(args.bundles) / ID
if root.exists():
    shutil.rmtree(root)
for path, text in files.items():
    p = root / path
    p.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(text, bytes):
        p.write_bytes(text)
    else:
        p.write_text(text, encoding="utf-8", newline="\n")
print(f"wrote the bundle {root}")

if args.with_skies:
    script = Path(args.with_skies) / "skies" / "tools" / "build_native.py"
    if not script.is_file():
        sys.exit(f"no Big Skies checkout at {args.with_skies} (looked for {script})")
    # (its registry file goes beside this one's, not over the one in its own dist/, which may be signed)
    skies_out = out.resolve().parent / "big_skies.hnmod"
    subprocess.run(
        [sys.executable, str(script), "--out", str(skies_out), "--bundle", str(Path(args.bundles).resolve())], check=True
    )
    # (Big Skies' own registry manifest, written beside its bundle: a folder of bundles has none)
    (Path(args.bundles) / "horizon-native.json").unlink(missing_ok=True)
