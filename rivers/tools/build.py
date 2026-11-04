"""Build Horizon Rivers (mod/, Rust built for WebAssembly by `cargo horizon-mod build`) into dist/rivers.

    python rivers/tools/build.py [--cargo-horizon-mod EXE]

Run it inside the Visual Studio build environment (tools\build.cmd sets it up) so cargo links.
"""
import argparse, shutil, subprocess, zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MOD = ROOT / "mod"
OUT = ROOT / "dist" / "rivers"

ap = argparse.ArgumentParser()
ap.add_argument("--cargo-horizon-mod", default=shutil.which("cargo-horizon-mod") or str(Path.home() / "horizon-orbital/target/release/cargo-horizon-mod.exe"))
args = ap.parse_args()

subprocess.run([args.cargo_horizon_mod, "horizon-mod", "build"], cwd=MOD, check=True)
hmod = MOD / "target" / "horizon-mod" / "rivers.hmod"
if OUT.exists():
    shutil.rmtree(OUT)
OUT.mkdir(parents=True)
with zipfile.ZipFile(hmod) as z:
    (OUT / "mod.wasm").write_bytes(z.read("mod.wasm"))
shutil.copy(MOD / "horizon-mod.toml", OUT / "horizon-mod.toml")
print(f"built {OUT} (mod.wasm {(OUT / 'mod.wasm').stat().st_size / 1e3:.0f} KB)")
