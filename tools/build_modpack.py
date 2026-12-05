"""Build the pack's combined game: Ranges (terrain), Big Skies (weather) and Horizon Wilds (ambience) on official
Horizon Nightly fdc87ae, as the Horizon launcher would build it from the three bundles (docs/modpack-synergy.md).

    python tools/build_modpack.py [--without wilds,big_skies,ranges] [--probe] [--server-tick [SECONDS]] [--test] [--frames DIR]
                                  [--install DIR] [--session NAME]

Steps, the launcher's own (launcher/src/native_mods.rs and native_mods/api.rs of the pinned source):
1. each mod's bundle (its tools/build*.py) into a scratch folder;
2. horizon-mixins applies the bundles with injections (their launcher-only [api] and [dependencies] tables taken
   out) to the pinned source, into the shared stage `horizon-native-work/stage-features`; Wilds has no injections;
3. the trait mods' [api] packages staged as `native-api/<id>`, their horizon-client dependency pointed at the stage
   and their optional dependencies on each other turned into Cargo features named after the mod; the generated
   game package `crates/native-game` lists them in order;
4. cargo builds it (profile `fast`, the launcher's) into the shared cache `stage-features-target`.

The stage and its cache are shared with the terrain sessions: the build takes `horizon-native-work/stage.lock` (a line
with the session's name and the time) and waits if another session holds a lock younger than two hours. It never
deletes a lock it doesn't hold. The pinned source is only read.

--probe also builds and runs Ranges' features_probe (vanilla worlds unchanged: 24 of 24) in the same stage.
--server-tick also builds and runs tools/modpack/probe/server_tick.rs in the same stage: the server thread's tick
while a new Continents world generates round spawn, with Big Skies' server half off, as it was and as it is (each
a process of its own, SECONDS each, 60 by default; docs/modpack-synergy.md section 9). --tick-at X,Z (again for
more) also runs it, as it is, generating round that block instead of spawn: a coast, say.
--water-probe also builds and runs Ranges' water_probe (ranges/tools/probe/water_probe.rs: loose water, channels not
full, stream beds at sea...) in the same stage.
--test runs the pack's own tests (tools/modpack/tests, staged into crates/native-game/tests) in the same crates the game
links: the land, the weather and a geyser's eruption are one for all three mods.
--frames DIR draws Big Skies' pass offscreen over stand-in scenes of Ranges' ground (tools/modpack/examples/skies_frames.rs):
valley fog in a trough, with Ranges and without, a geyser's steam and the desert's haze, as PNGs into DIR.
--install DIR copies the game into DIR/bin, or DIR/pending while that folder's game is running.
"""
import argparse, datetime, os, re, shutil, subprocess, sys, tempfile, time, tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
WORK = Path(os.environ.get("HORIZON_NATIVE_WORK", HERE.parents[0] / "horizon-native-work"))
if not (WORK / "src-fdc87ae").is_dir():
    # (from a worktree under .claude/worktrees, the shared folder is beside the main checkout)
    for up in HERE.parents:
        if (up / "horizon-native-work" / "src-fdc87ae").is_dir():
            WORK = up / "horizon-native-work"
            break
SOURCE = WORK / "src-fdc87ae"
STAGE = WORK / "stage-features"
TARGET = WORK / "stage-features-target"
LOCK = WORK / "stage.lock"
MIXINS = WORK / "mixins" / "target" / "release" / "horizon-mixins.exe"
CARGO = HERE / "horizon-wilds" / "tools" / "cargo.cmd"
RESOURCES = Path(os.environ["APPDATA"]) / "horizon-launcher" / "versions" / "nightly-2026-11-08-fdc87ae" / ".local" / "horizon-client" / "26.3"

# In the launcher's order: a mod after those it depends on.
MODS = [
    ("ranges", [sys.executable, str(HERE / "ranges" / "tools" / "build_native.py"), "--bundle"]),
    ("big_skies", [sys.executable, str(HERE / "skies" / "tools" / "build_native.py"), "--bundle"]),
    ("wilds", [sys.executable, str(HERE / "horizon-wilds" / "tools" / "build.py"), "--bundles"]),
]

ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
ap.add_argument("--without", default="", help="mods to leave out, by id (comma-separated)")
ap.add_argument("--probe", action="store_true", help="also run Ranges' features_probe (vanilla unchanged)")
ap.add_argument("--server-tick", nargs="?", const=60, type=int, metavar="SECONDS",
                help="also run the server-tick probe (Big Skies' server half off, old, new)")
ap.add_argument("--tick-at", action="append", default=[], metavar="X,Z",
                help="with --server-tick: also run it (new) generating round block X,Z instead of spawn")
ap.add_argument("--water-probe", action="store_true", help="also run Ranges' water_probe")
ap.add_argument("--test", action="store_true", help="also run the pack's tests (tools/modpack/tests) in the combined build")
ap.add_argument("--frames", metavar="DIR", help="also draw Big Skies' pass offscreen into DIR (PNGs)")
ap.add_argument("--install", metavar="DIR", help="copy the game into DIR/bin (DIR/pending while its game runs)")
ap.add_argument("--session", default="modpack-synergy (combined client)", help="the name written in stage.lock")
ap.add_argument("--wait", type=float, default=0.0, help="minutes to wait for another session's lock (default: none)")
args = ap.parse_args()
left_out = {m for m in args.without.split(",") if m}
mods = [(i, c) for i, c in MODS if i not in left_out]


def say(text):
    print(f"[modpack] {text}", flush=True)


def run(cmd, **kw):
    say(" ".join(str(c) for c in cmd))
    r = subprocess.run([str(c) for c in cmd], **kw)
    if r.returncode:
        sys.exit(f"failed ({r.returncode}): {cmd[0]}")
    return r


def cargo(*cargs, env=None):
    e = dict(os.environ, CARGO_TARGET_DIR=str(TARGET), **(env or {}))
    run(["cmd", "/c", str(CARGO), *cargs], env=e, cwd=STAGE)


# ---- the lock ----
def lock_holder():
    try:
        return LOCK.read_text(encoding="utf-8").strip(), time.time() - LOCK.stat().st_mtime
    except FileNotFoundError:
        return None, 0.0


def take_lock():
    deadline = time.time() + args.wait * 60
    while True:
        text, age = lock_holder()
        if text is None or text.startswith(args.session):
            break
        if age >= 7200:
            sys.exit(f"stage.lock is held by another session and is {age / 3600:.1f} h old: {text!r}. Ask that session; "
                     "this script never deletes a lock it doesn't hold.")
        if time.time() > deadline:
            sys.exit(f"stage.lock is held: {text!r} ({age / 60:.0f} min old). Try again later, or --wait MINUTES.")
        time.sleep(30)
    LOCK.write_text(f"{args.session} {datetime.datetime.now():%Y-%m-%d %H:%M}\n", encoding="utf-8")
    say(f"took {LOCK}")


def release_lock():
    text, _ = lock_holder()
    if text is not None and text.startswith(args.session):
        LOCK.unlink()
        say("released stage.lock")


# ---- manifests (as text: the files are small and plain) ----
def strip_tables(text, names):
    """The manifest without the top-level tables `names` (each from its header to the next header)."""
    out, skip = [], False
    for line in text.splitlines(keepends=True):
        m = re.match(r"\s*\[\[?([^\]]+)\]\]?\s*(#.*)?$", line)
        if m:
            skip = m.group(1).strip() in names and not line.lstrip().startswith("[[")
        if not skip:
            out.append(line)
    return "".join(out)


def stage_api(bundles, staged):
    """The trait mods' packages into the stage, and the game package listing them (api.rs `stage`)."""
    api_root = STAGE / "native-api"
    if api_root.exists():
        shutil.rmtree(api_root)
    packages, deps = {}, {}
    for mod_id in staged:
        manifest = tomllib.loads((bundles / mod_id / "horizon-mixin.toml").read_text(encoding="utf-8"))
        api = manifest.get("api", {}).get("path")
        if not api:
            continue
        pkg = tomllib.loads((bundles / mod_id / api / "Cargo.toml").read_text(encoding="utf-8"))["package"]["name"]
        packages[mod_id] = (api, pkg)
        deps[mod_id] = manifest.get("dependencies", {})
    order = [m for m in staged if m in packages]
    entries = []
    for i, mod_id in enumerate(order):
        api, pkg = packages[mod_id]
        dest = api_root / mod_id
        shutil.copytree(bundles / mod_id / api, dest)
        path = dest / "Cargo.toml"
        text = path.read_text(encoding="utf-8")
        table = tomllib.loads(text)
        if "features" in table:
            sys.exit(f"{mod_id}: its package declares [features]; the launcher adds them (update this script)")
        new = 'horizon-client = { path = "../../crates/horizon-client", default-features = false }'
        text, n = re.subn(r'(?m)^horizon-client\s*=\s*\{[^}\n]*\}\s*$', new, text)
        if n != 1:
            sys.exit(f"{mod_id}: no one-line horizon-client dependency in {path}")
        enabled, extra, features = [], [], []
        for dep, spec in deps[mod_id].items():
            optional = isinstance(spec, dict) and spec.get("optional", False)
            if dep not in packages:
                if not optional:
                    sys.exit(f"{mod_id} requires {dep}, which isn't in this build")
                features.append(f"{dep} = []")
                continue
            line = f'{dep} = {{ path = "../{dep}", package = "{packages[dep][1]}"' + (", optional = true }" if optional else " }")
            extra.append(line)
            if optional:
                features.append(f'{dep} = ["dep:{dep}"]')
                enabled.append(dep)
        text = text.replace(new, new + "".join("\n" + l for l in extra), 1)
        if features:
            text = text.rstrip() + "\n\n[features]\n" + "\n".join(features) + "\n"
        path.write_text(text, encoding="utf-8", newline="\n")
        feats = f", features = [{', '.join(repr(f).replace(chr(39), chr(34)) for f in enabled)}]" if enabled else ""
        entries.append(f'mod_{i} = {{ path = "../../native-api/{mod_id}", package = "{pkg}"{feats} }}')
        say(f"staged {mod_id}'s package {pkg}" + (f" (with {', '.join(enabled)})" if enabled else ""))
    game = STAGE / "crates" / "native-game"
    if game.exists():
        shutil.rmtree(game)
    if not order:
        return []
    (game / "src").mkdir(parents=True)
    client = (STAGE / "crates" / "horizon-client" / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r"(?ms)^\[build-dependencies\]\n(.*?)(?=^\[)", client)
    build_deps = "".join(l + "\n" for l in (m.group(1) if m else "").splitlines() if l.strip() and not l.lstrip().startswith("#") and not l.startswith("winresource"))
    (game / "Cargo.toml").write_text(
        '[package]\nname = "horizon-native-game"\nversion = "0.1.0"\nedition = "2024"\npublish = false\n'
        'build = "../horizon-client/build.rs"\n\n'
        '[[bin]]\nname = "horizon-client"\npath = "src/main.rs"\n\n'
        '[dependencies]\n'
        'horizon-client = { path = "../horizon-client", default-features = false }\n'
        'horizon-threads = { path = "../horizon-threads" }\nhorizon-mods = { path = "../horizon-mods" }\n'
        + "".join(e + "\n" for e in entries)
        + '\n[features]\ndefault = ["horizon-client/default"]\n\n[build-dependencies]\n' + build_deps
        + '\n[target."cfg(windows)".build-dependencies]\nwinresource = "0.1"\n'
        # (the pack's tests and frames, tools/modpack: crates the game already builds, with the features it builds them with)
        + '\n[dev-dependencies]\nhorizon-client-render = { path = "../horizon-client-render" }\n'
        + ('horizon-skies = { path = "../../native-crates/big_skies/engine" }\n' if "big_skies" in order else "")
        + 'glam = "0.30"\npng = "0.18"\npollster = "0.4"\nbytemuck = "1"\n',
        encoding="utf-8", newline="\n")
    named = "pub fn name_mods(" in (STAGE / "crates" / "horizon-client" / "src" / "mod_api.rs").read_text(encoding="utf-8")
    hooks = "".join(f"        mod_{i}::hooks(),\n" for i in range(len(order)))
    naming = f"    horizon_client::mod_api::name_mods(&{order!r});\n".replace("'", '"') if named else ""
    (game / "src" / "main.rs").write_text(
        "//! Generated by tools/build_modpack.py, as the launcher generates it.\n#![forbid(unsafe_code)]\n\n"
        "#[global_allocator]\nstatic ALLOCATOR: horizon_threads::Allocator = horizon_threads::ALLOCATOR;\n\n"
        "static MOD_API_LEVEL: [u8; horizon_mods::api_level::MARK.len()] = horizon_mods::api_level::MARK;\n\n"
        "fn main() {\n    std::hint::black_box(&MOD_API_LEVEL);\n    let mods: horizon_client::mod_api::Mods = vec![\n"
        f"{hooks}    ].into();\n{naming}    horizon_client::entry::main_with(mods);\n}}\n",
        encoding="utf-8", newline="\n")
    # the workspace's members
    root = STAGE / "Cargo.toml"
    text = root.read_text(encoding="utf-8")
    members = [f"native-api/{m}" for m in order] + ["crates/native-game"]
    add = "".join(f'    "{m}",\n' for m in members if f'"{m}"' not in text)
    text = text.replace("members = [\n", "members = [\n" + add, 1)
    root.write_text(text, encoding="utf-8", newline="\n")
    return order


def sync(src, dest):
    """`dest` made the same as `src`, touching only the files that differ (their times are what cargo goes by)."""
    import filecmp
    changed = removed = 0
    seen = set()
    for root, dirs, files in os.walk(src):
        rel = Path(root).relative_to(src)
        (dest / rel).mkdir(parents=True, exist_ok=True)
        for f in files:
            a, b = Path(root) / f, dest / rel / f
            seen.add(b)
            if not b.is_file() or a.stat().st_size != b.stat().st_size or not filecmp.cmp(a, b, shallow=False):
                shutil.copy2(a, b)
                changed += 1
    for root, dirs, files in os.walk(dest, topdown=False):
        for f in files:
            b = Path(root) / f
            if b not in seen:
                b.unlink()
                removed += 1
        if not any(Path(root).iterdir()) and Path(root) != dest:
            Path(root).rmdir()
    say(f"stage: {changed} files changed, {removed} removed")


def game_running(folder):
    exe = str((folder / "bin" / "horizon-client.exe").resolve()).lower()
    r = subprocess.run(["powershell", "-NoProfile", "-Command",
                        "Get-Process horizon-client -ErrorAction SilentlyContinue | ForEach-Object { $_.Path }"],
                       capture_output=True, text=True)
    return any(line.strip().lower() == exe for line in r.stdout.splitlines())


def main():
    for p in (SOURCE, MIXINS, CARGO):
        if not p.exists():
            sys.exit(f"missing {p}")
    scratch = Path(tempfile.mkdtemp(prefix="horizons-modpack-"))
    bundles = scratch / "bundles"
    for mod_id, cmd in mods:
        run([*cmd, str(bundles), "--out", str(scratch / f"{mod_id}.hnmod")])
    # the bundles with injections, as horizon-mixins reads them
    mixins = scratch / "mixins"
    with_injections = []
    for mod_id, _ in mods:
        src = bundles / mod_id
        text = (src / "horizon-mixin.toml").read_text(encoding="utf-8")
        if "[[injection]]" not in text and "[[module]]" not in text and "[[crate]]" not in text:
            continue
        shutil.copytree(src, mixins / mod_id)
        (mixins / mod_id / "horizon-mixin.toml").write_text(strip_tables(text, {"api", "dependencies"}), encoding="utf-8", newline="\n")
        with_injections.append(mod_id)
    take_lock()
    try:
        say(f"mixins: {', '.join(with_injections) or 'none'}")
        if with_injections:
            # (horizon-mixins writes only a fresh folder on Windows: into the scratch one, then the changed files
            # into the stage, so the cache's unchanged crates stay built)
            fresh = scratch / "stage"
            run([MIXINS, "apply", "--workspace", SOURCE, "--mods", mixins, "--out", fresh])
            sync(fresh, STAGE)
        else:
            sys.exit("no mod with injections: nothing for horizon-mixins (build vanilla another way)")
        order = stage_api(bundles, [m for m, _ in mods])
        if order:
            # (cargo adds the new members to Cargo.lock itself, offline; anything else it changed is said below)
            before = set(re.findall(r'(?m)^name = "([^"]+)"\nversion = "([^"]+)"', (STAGE / "Cargo.lock").read_text(encoding="utf-8")))
            cargo("build", "--offline", "--profile", "fast", "-p", "horizon-native-game", "-p", "horizon-client-lib",
                  "--bin", "horizon-client", "--bin", "horizon-ctl")
            after = set(re.findall(r'(?m)^name = "([^"]+)"\nversion = "([^"]+)"', (STAGE / "Cargo.lock").read_text(encoding="utf-8")))
            say(f"Cargo.lock: added {sorted(after - before)}, removed {sorted(before - after)}")
        else:
            cargo("build", "--offline", "--locked", "--profile", "fast", "-p", "horizon-client", "-p", "horizon-client-lib",
                  "--bin", "horizon-client", "--bin", "horizon-ctl")
        exe = TARGET / "fast" / "horizon-client.exe"
        say(f"built {exe} ({exe.stat().st_size / 1e6:.1f} MB) with {', '.join(m for m, _ in mods)}")
        if args.probe:
            examples = STAGE / "crates" / "horizon-world" / "examples"
            examples.mkdir(exist_ok=True)
            for f in ("features_probe.rs", "vanilla_hash.rs"):
                shutil.copy(HERE / "ranges" / "tools" / "probe" / f, examples / f)
            cargo("build", "--offline", "--profile", "fast", "-p", "horizon-world", "--example", "features_probe")
            run([TARGET / "fast" / "examples" / "features_probe.exe", RESOURCES], cwd=STAGE)
        if args.server_tick:
            examples = STAGE / "crates" / "horizon-world" / "examples"
            examples.mkdir(exist_ok=True)
            shutil.copy(HERE / "tools" / "modpack" / "probe" / "server_tick.rs", examples / "server_tick.rs")
            cargo("build", "--offline", "--profile", "fast", "-p", "horizon-world", "--example", "server_tick")
            for mode in ("off", "old", "new"):
                run([TARGET / "fast" / "examples" / "server_tick.exe", RESOURCES, mode, str(args.server_tick)], cwd=STAGE)
            for at in args.tick_at:
                run([TARGET / "fast" / "examples" / "server_tick.exe", RESOURCES, "new", str(args.server_tick), at], cwd=STAGE)
        if args.water_probe:
            examples = STAGE / "crates" / "horizon-world" / "examples"
            examples.mkdir(exist_ok=True)
            for f in ("water_probe.rs", "vanilla_hash.rs"):
                shutil.copy(HERE / "ranges" / "tools" / "probe" / f, examples / f)
            cargo("build", "--offline", "--profile", "fast", "-p", "horizon-world", "--example", "water_probe")
            run([TARGET / "fast" / "examples" / "water_probe.exe", RESOURCES], cwd=STAGE)
        if args.test and order:
            tests = STAGE / "crates" / "native-game" / "tests"
            tests.mkdir(exist_ok=True)
            names = []
            for f in sorted((HERE / "tools" / "modpack" / "tests").glob("*.rs")):
                shutil.copy(f, tests / f.name)
                names += ["--test", f.stem]
            # (with the build's own packages, so cargo unifies the same features and reuses what it built)
            cargo("test", "--offline", "--profile", "fast", "-p", "horizon-native-game", "-p", "horizon-client-lib", *names,
                  "--", "--nocapture")
        if args.frames and {"ranges", "big_skies"} <= set(order):
            examples = STAGE / "crates" / "native-game" / "examples"
            examples.mkdir(exist_ok=True)
            shutil.copy(HERE / "tools" / "modpack" / "examples" / "skies_frames.rs", examples / "skies_frames.rs")
            cargo("build", "--offline", "--profile", "fast", "-p", "horizon-native-game", "-p", "horizon-client-lib",
                  "--example", "skies_frames")
            run([TARGET / "fast" / "examples" / "skies_frames.exe", Path(args.frames).resolve()], cwd=STAGE)
        if args.install:
            folder = Path(args.install)
            dest = folder / ("pending" if game_running(folder) else "bin")
            dest.mkdir(parents=True, exist_ok=True)
            for f in ("horizon-client.exe", "horizon-ctl.exe"):
                shutil.copy2(TARGET / "fast" / f, dest / f)
            say(f"installed into {dest}")
    finally:
        release_lock()
        shutil.rmtree(scratch, ignore_errors=True)


main()
