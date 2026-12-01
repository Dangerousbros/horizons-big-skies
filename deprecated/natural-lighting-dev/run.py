"""Builds and runs Natural Lighting's off-game drawing (natural-lighting-dev/src/main.rs) on this machine's GPU.

    python deprecated/natural-lighting-dev/run.py [label] [pack folder]

The crate is built in horizon-wilds/dev's target (Horizons/horizon-wilds/dev/target), which already holds wgpu and
Horizon's shader API: no build cache of its own. Its Cargo.toml names Horizon's source relative to the main
checkout; this writes a copy with the paths resolved (into that target) so it runs from a worktree too. The PNGs
and the composed WGSL land in that target's natural-lighting-dev/out.
"""
import os
import shutil
import subprocess
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
horizons = next(p for p in here.parents if (p / "horizon-native-work").is_dir())
target = horizons / "horizon-wilds" / "dev" / "target"
crate = target / "natural-lighting-dev"
(crate / "src").mkdir(parents=True, exist_ok=True)
engine = (horizons / "horizon-native-work").as_posix()
toml = (here / "Cargo.toml").read_text(encoding="utf-8").replace("../../horizon-native-work", engine)
(crate / "Cargo.toml").write_text(toml, encoding="utf-8")
shutil.copy(here / "src" / "main.rs", crate / "src" / "main.rs")
if not (crate / "Cargo.lock").exists():
    # the versions horizon-wilds/dev's target was built with
    shutil.copy(horizons / "horizon-wilds" / "dev" / "Cargo.lock", crate / "Cargo.lock")
label = sys.argv[1] if len(sys.argv) > 1 else "run"
pack = Path(sys.argv[2]) if len(sys.argv) > 2 else here.parent / "natural-lighting"
# (the paths go by the environment: cmd /c mangles quoted arguments with spaces in them)
env = dict(os.environ, CARGO_TARGET_DIR=str(target), NL_PACK=str(pack), NL_OUT=str(crate / "out"), NL_LABEL=label)
sys.exit(subprocess.call(
    # (horizon-wilds/tools/cargo.cmd: cargo with the MSVC build tools' environment)
    ["cmd", "/c", str(here.parent.parent / "horizon-wilds" / "tools" / "cargo.cmd"), "run", "--offline", "--quiet"],
    cwd=crate, env=env))
