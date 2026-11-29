"""Package Horizon Rivers as a native Horizon mod (`.hnmod`), for upstream Horizon's launcher.

    python rivers/tools/build_native.py [--out rivers/dist/rivers.hnmod] [--bundle DIR]

The mod's own code (rivers/mod/src) goes in unchanged, on the native build of the mod SDK that Horizon Skies' native
build has (skies/native/engine/horizon_sdk.rs), driven by the glue in rivers/native through Horizon's native hooks:
Skies' method, which is Orbital Laser's (github.com/Stink-O/orbital-laser, MIT License). `--bundle DIR` also writes
the unpacked bundle (`DIR/rivers/`), for `horizon-mixins apply --mods DIR` or the launcher's `native-build DIR`.

The river water is drawn running by the game's own fluid mesher (flow.rs, through two mixins), with or without a
shader. Continents worlds are the fork's: on upstream Horizon Rivers finds every world's rivers by the sea.

The bundle pins the upstream Horizon commit Skies' native build pins (skies/tools/build_native.py, HORIZON and
MIXINS): both use the game's own internals, not only the stable hook points.
"""
import argparse, json, re, shutil, sys, zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
MOD = HERE / "mod"
NATIVE = HERE / "native"
SKIES = HERE.parent / "skies"

pins = (SKIES / "tools" / "build_native.py").read_text(encoding="utf-8")
HORIZON = re.search(r'(?m)^HORIZON = "([0-9a-f]{40})"', pins).group(1)
MIXINS = re.search(r'(?m)^MIXINS = "([0-9a-f]{40})"', pins).group(1)

ap = argparse.ArgumentParser()
ap.add_argument("--out", default=str(HERE / "dist" / "rivers.hnmod"))
ap.add_argument("--bundle", help="also write the unpacked bundle into this folder (as DIR/rivers/)")
args = ap.parse_args()

version = re.search(r'(?m)^version\s*=\s*"([^"]+)"', (MOD / "Cargo.toml").read_text(encoding="utf-8")).group(1)

# The engine crate's lib.rs: the mod's own, with the native SDK standing in for the WebAssembly one.
lib = (MOD / "src" / "lib.rs").read_text(encoding="utf-8")
docs = re.match(r"(?:\s*//![^\n]*\n)*", lib).group(0)
SDK = """#![allow(dead_code, hidden_glob_reexports, clippy::all)]
// The native build (rivers/tools/build_native.py): this crate is its own `horizon_mod_sdk`, the SDK's modules and
// types from horizon_sdk.rs, so the mod's code below builds unchanged.
extern crate self as horizon_mod_sdk;
pub mod horizon_sdk;
pub use horizon_sdk::*;

"""
if "export_mod!" not in lib:
    sys.exit("lib.rs no longer exports the mod: update build_native.py")
lib = docs + SDK + lib[len(docs):]

CARGO = f"""[package]
name = "horizon-rivers"
version = "{version}"
edition = "2024"
description = "Horizon Rivers for the native build: the mod's code, unchanged, on a native Horizon mod SDK."
license = "MIT"

[dependencies]
log = "0.4"
"""

NOTICE = """Horizon Rivers (Horizons: Big Skies), native build.

The native method, and the glue (glue.rs) and the native mod SDK (engine/src/horizon_sdk.rs) this bundle starts
from, are Orbital Laser's native build, as Horizon Skies' native build adapts them:
https://github.com/Stink-O/orbital-laser, MIT License, Copyright (c) 2026 Stink-O.
"""

# path in the bundle -> text
files = {
    "horizon-mixin.toml": (NATIVE / "horizon-mixin.toml").read_text(encoding="utf-8")
    .replace("@VERSION@", version).replace("@HORIZON@", HORIZON),
    "glue.rs": (NATIVE / "glue.rs").read_text(encoding="utf-8").replace("@VERSION@", version),
    "flow.rs": (NATIVE / "flow.rs").read_text(encoding="utf-8"),
    "commands.rs": (NATIVE / "commands.rs").read_text(encoding="utf-8"),
    "NOTICE": NOTICE,
    "engine/Cargo.toml": CARGO,
    "engine/NOTICE": NOTICE,
    "engine/src/lib.rs": lib,
    "engine/src/horizon_sdk.rs": (SKIES / "native" / "engine" / "horizon_sdk.rs").read_text(encoding="utf-8"),
}
for helper in sorted((NATIVE / "hooks").glob("*.rs")):
    files[helper.name] = helper.read_text(encoding="utf-8")
for src in sorted((MOD / "src").glob("*.rs")):
    if src.name != "lib.rs":
        files[f"engine/src/{src.name}"] = src.read_text(encoding="utf-8")

manifest = {"schema": 1, "id": "rivers", "version": version, "game": "26.3", "horizon": HORIZON, "mixins": MIXINS}

out = Path(args.out)
out.parent.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("horizon-native.json", json.dumps(manifest, indent=2) + "\n")
    for path, text in files.items():
        z.writestr(f"mixins/rivers/{path}", text)
print(f"wrote {out} (Horizon Rivers {version}, native, {len(files)} files, for Horizon {HORIZON[:9]})")

if args.bundle:
    root = Path(args.bundle) / "rivers"
    if root.exists():
        shutil.rmtree(root)
    for path, text in files.items():
        p = root / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8")
    (Path(args.bundle) / "horizon-native.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(f"wrote the bundle {root}")
