"""Runs the command and settings tests of Ranges, Big Skies and Rivers, without the game and without a cargo cache:

    python tools/commands/run_tests.py [--keep]

1. command_trees.rs: each mod's native/commands.rs (plain std) checked as the engine would build the command tree
   (usages, completions, the buttons' labels and clicks).
2. engine_settings.rs: the real engine crates of Big Skies and Rivers (what build_native.py writes into a bundle's
   engine/: the mod's own code on the native SDK) compiled with rustc beside a stand-in for `log`, and driven through
   `command` as the glue does: every setting is set by its command and by its button, read back, saved, and read
   again by a mod started afresh in the same data folder.

rustc is run in the Visual Studio C++ environment (found with vswhere), into a scratch folder that is removed at the end.
"""
import argparse, os, shutil, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent.parent
ap = argparse.ArgumentParser()
ap.add_argument("--keep", action="store_true", help="leave the scratch folder (it is named at the end)")
args = ap.parse_args()

LOG = """// a stand-in for the `log` crate: what the mods' SDK calls, doing nothing
#[derive(Clone, Copy, Debug)]
pub enum Level { Error, Warn, Info, Debug, Trace }
#[macro_export]
macro_rules! log { (target: $t:expr, $l:expr, $($a:tt)+) => {{ let _ = ($t, $l); let _ = format_args!($($a)+); }}; ($l:expr, $($a:tt)+) => {{ let _ = $l; let _ = format_args!($($a)+); }}; }
#[macro_export] macro_rules! warn { ($($a:tt)+) => {{ let _ = format_args!($($a)+); }}; }
#[macro_export] macro_rules! info { ($($a:tt)+) => {{ let _ = format_args!($($a)+); }}; }
#[macro_export] macro_rules! debug { ($($a:tt)+) => {{ let _ = format_args!($($a)+); }}; }
#[macro_export] macro_rules! error { ($($a:tt)+) => {{ let _ = format_args!($($a)+); }}; }
#[macro_export] macro_rules! trace { ($($a:tt)+) => {{ let _ = format_args!($($a)+); }}; }
"""


def vcvars():
    vswhere = Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / "Microsoft Visual Studio" / "Installer" / "vswhere.exe"
    if not vswhere.exists():
        return None
    found = subprocess.run([str(vswhere), "-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                            "-property", "installationPath"], capture_output=True, text=True).stdout.strip()
    bat = Path(found) / "VC" / "Auxiliary" / "Build" / "vcvars64.bat"
    return bat if found and bat.exists() else None


VC = vcvars()


def build_env():
    """The environment rustc links in: this one, with Visual Studio's (what vcvars64.bat sets) when it is found."""
    env = dict(os.environ)
    if VC:
        # (cmd's own quoting: the whole command in one more pair of quotes)
        text = subprocess.run(f'cmd /s /c ""{VC}" >nul && set"', capture_output=True, text=True, shell=True).stdout
        env.update(line.split("=", 1) for line in text.splitlines() if "=" in line)
    cargo_bin = Path.home() / ".cargo" / "bin"
    env["PATH"] = f"{env.get('PATH', '')};{cargo_bin}"
    return env


ENV = build_env()


def rustc(*a, env=None):
    r = subprocess.run(["rustc", *map(str, a)], env={**ENV, **(env or {})})
    if r.returncode:
        sys.exit(f"rustc failed: {' '.join(map(str, a))}")


def run(exe, env=None):
    r = subprocess.run([str(exe)], env=env)
    if r.returncode:
        sys.exit(f"{exe.name} failed")


scratch = Path(tempfile.mkdtemp(prefix="horizons-command-tests-"))
try:
    out = scratch / "bin"
    out.mkdir()
    (scratch / "log.rs").write_text(LOG, encoding="utf-8")
    rustc("--edition", "2021", "--crate-type", "rlib", "--crate-name", "log", scratch / "log.rs", "-o", out / "liblog.rlib")
    # the engine crates, as the bundles carry them
    env = ENV
    for mod, build, bundle, crate in (("skies", "skies", "big_skies", "horizon_skies"), ("rivers", "rivers", "rivers", "horizon_rivers")):
        subprocess.run([sys.executable, str(HERE / build / "tools" / "build_native.py"), "--bundle", str(scratch / "bundles"),
                        "--out", str(scratch / f"{mod}.hnmod")], check=True, stdout=subprocess.DEVNULL)
        engine = scratch / "bundles" / bundle / "engine"
        e = dict(env, CARGO_MANIFEST_DIR=str(engine))
        flags = ["--cfg", 'feature="native"'] if mod == "skies" else []
        rustc("--edition", "2024", "--crate-type", "rlib", "--crate-name", crate, "-C", "opt-level=1", "--extern", f"log={out / 'liblog.rlib'}", *flags,
              "-A", "warnings", engine / "src" / "lib.rs", "-o", out / f"lib{crate}.rlib", env=e)
    os.chdir(HERE)
    rustc("--edition", "2021", "--test", HERE / "tools" / "commands" / "command_trees.rs", "-o", out / "command_trees.exe")
    run(out / "command_trees.exe")
    rustc("--edition", "2024", "--test", HERE / "tools" / "commands" / "engine_settings.rs", "-L", out, "--extern", f"log={out / 'liblog.rlib'}",
          "--extern", f"horizon_skies={out / 'libhorizon_skies.rlib'}", "--extern", f"horizon_rivers={out / 'libhorizon_rivers.rlib'}",
          "-o", out / "engine_settings.exe")
    run(out / "engine_settings.exe", env={**env, "RUST_TEST_THREADS": "1"})
finally:
    if args.keep:
        print(f"scratch folder kept: {scratch}")
    else:
        shutil.rmtree(scratch, ignore_errors=True)
