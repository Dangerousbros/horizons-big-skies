"""Build the pack's combined game: Ranges (terrain), Big Skies (weather) and Horizon Wilds (ambience) on official
Horizon Nightly fdc87ae, as the Horizon launcher would build it from the three bundles (docs/modpack-synergy.md).

    python tools/build_modpack.py [--without wilds,big_skies,ranges] [--probe] [--server-tick [SECONDS]] [--test] [--frames DIR]
                                  [--install DIR] [--session NAME] [--wait MINUTES]

Steps, the launcher's own (launcher/src/native_mods.rs and native_mods/api.rs of the pinned source):
1. each mod's bundle (its tools/build*.py) into a scratch folder;
2. horizon-mixins applies the bundles with injections (their launcher-only [api] and [dependencies] tables taken
   out) to the pinned source, into a scratch stage, then the changed files into the shared stage
   `horizon-native-work/stage-features`; Wilds has no injections;
3. the trait mods' [api] packages staged as `native-api/<id>`, their horizon-client dependency pointed at the stage
   and their optional dependencies on each other turned into Cargo features named after the mod; the generated
   game package `crates/native-game` lists them in order;
4. cargo builds it (profile `fast`, the launcher's) into the shared cache `stage-features-target`.

The stage and its cache are shared with the terrain sessions: the build takes `horizon-native-work/stage.lock` (a line
with the session's name and the time) and waits if another session holds a lock younger than two hours. It never
deletes a lock it doesn't hold. The pinned source is only read.

What keeps a build quick (docs/build-speed.md):
- horizon-mixins runs before the lock is taken, and not at all when its inputs (its exe, the pinned source's revision,
  the bundles with injections) are the ones the stage was last built from and the stage is as that build left it
  (`stage-features/.modpack-stage.json` records both);
- a file in the stage is written only when its bytes change, the generated packages included, and the stage's
  Cargo.lock is kept while it is horizon-mixins' own plus the packages cargo added (cargo goes by files' times:
  horizon-world's build script reran on every new Cargo.lock time, and everything after horizon-world with it);
- the probes are the generated package `crates/native-probes` (normal dependencies only). The game is built first in
  its own cargo call, exactly as the script always built it, then the probes in a second call with the game's packages, so cargo
  unifies the same features and builds horizon-world once (the probes never decide a feature of the game);
- the lock is released once everything is built: the probes, the server-tick runs, the frames and the install run
  from copies in the scratch folder. (--test still runs under the lock: cargo test builds and runs in one.)

What keeps a build right (cargo rebuilds a file only if its time is newer than the crate's last compile):
- every file written into the stage gets the time it is written, under the lock (horizon-mixins runs before the lock,
  and a copy that kept its scratch time could be older than another session's compile during the wait: built stale);
- `stage-features/.modpack-compiled.json` records the tree (a hash of every stage file) the game was last compiled
  from. Before cargo, every file whose hash differs from it is touched, whatever the stage's record says;
- after the game's cargo call, every crate that cargo reports as fresh is checked against its dep-info: one that
  lists a file that changed since the recorded compile was not rebuilt, and the build stops ("stale build").

--probe also builds and runs Ranges' features_probe (vanilla worlds unchanged: 24 of 24).
--server-tick also builds and runs tools/modpack/probe/server_tick.rs: the server thread's tick while a new Continents
world generates round spawn, with Big Skies' server half off, as it was and as it is (each a process of its own,
SECONDS each, 60 by default; docs/modpack-synergy.md section 9). --tick-at X,Z (again for more) also runs it, as it is,
generating round that block instead of spawn: a coast, say.
--water-probe also builds and runs Ranges' water_probe (ranges/tools/probe/water_probe.rs: loose water, channels not
full, stream beds at sea...).
--test runs the pack's own tests (tools/modpack/tests, staged into crates/native-game/tests) in the same crates the game
links: the land, the weather and a geyser's eruption are one for all three mods.
--frames DIR draws Big Skies' pass offscreen over stand-in scenes of Ranges' ground (tools/modpack/examples/skies_frames.rs):
valley fog in a trough, with Ranges and without, a geyser's steam and the desert's haze, as PNGs into DIR.
--install DIR copies the game into DIR/bin, or DIR/pending while that folder's game is running.
"""
import argparse, datetime, hashlib, json, os, re, shutil, subprocess, sys, tempfile, time, tomllib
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

# What the stage was last built from, and how it was left (see `stage_unchanged`).
RECORD = STAGE / ".modpack-stage.json"
RECORD_VERSION = 2
# The tree (stage path: SHA-1) the game was last compiled from: what cargo's artifacts hold, not what was synced.
# Kept apart from RECORD (which a build drops while it changes the stage) and deleted by older scripts' syncs, so a
# stage built by anything else counts as compiled from nothing.
COMPILED = STAGE / ".modpack-compiled.json"
SELF = (RECORD.name, RECORD.with_suffix(".tmp").name, COMPILED.name)
# The stage's folders this script generates (not horizon-mixins): a sync from horizon-mixins' output leaves them be.
GENERATED = ("native-api/", "crates/native-game/", "crates/native-probes/")
# (the root manifest and lock are horizon-mixins' with the generated members added: written here, not synced)
ROOT_FILES = ("Cargo.toml", "Cargo.lock")

# In the launcher's order: a mod after those it depends on.
MODS = [
    ("ranges", [sys.executable, str(HERE / "ranges" / "tools" / "build_native.py"), "--bundle"]),
    ("big_skies", [sys.executable, str(HERE / "skies" / "tools" / "build_native.py"), "--bundle"]),
    ("wilds", [sys.executable, str(HERE / "horizon-wilds" / "tools" / "build.py"), "--bundles"]),
]

# The probes: crates/native-probes' binaries, each from its source (ranges/tools/probe, tools/modpack/probe).
PROBES = {
    "features_probe": HERE / "ranges" / "tools" / "probe" / "features_probe.rs",
    "water_probe": HERE / "ranges" / "tools" / "probe" / "water_probe.rs",
    "caves_probe": HERE / "ranges" / "tools" / "probe" / "caves_probe.rs",
    "server_tick": HERE / "tools" / "modpack" / "probe" / "server_tick.rs",
    "cave_probe": HERE / "ranges" / "tools" / "probe" / "cave_probe.rs",
    "heightmap_probe": HERE / "ranges" / "tools" / "probe" / "heightmap_probe.rs",
}
PROBE_MODULES = [HERE / "ranges" / "tools" / "probe" / "vanilla_hash.rs"]
TESTS = HERE / "tools" / "modpack" / "tests"
FRAMES = HERE / "tools" / "modpack" / "examples" / "skies_frames.rs"
# The worktree's files the generated packages copy, read with the bundles before the lock: a build that waits for the
# lock still builds the tree it started from, whatever happens in the worktree meanwhile.
HERE_FILES = {}


def read_here_files():
    for p in [*PROBES.values(), *PROBE_MODULES, *sorted(TESTS.glob("*.rs")), FRAMES]:
        if p.is_file():
            HERE_FILES[p] = p.read_bytes()

ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
ap.add_argument("--without", default="", help="mods to leave out, by id (comma-separated)")
ap.add_argument("--probe", action="store_true", help="also run Ranges' features_probe (vanilla unchanged)")
ap.add_argument("--server-tick", nargs="?", const=60, type=int, metavar="SECONDS",
                help="also run the server-tick probe (Big Skies' server half off, old, new)")
ap.add_argument("--tick-at", action="append", default=[], metavar="X,Z",
                help="with --server-tick: also run it (new) generating round block X,Z instead of spawn")
ap.add_argument("--water-probe", action="store_true", help="also run Ranges' water_probe")
ap.add_argument("--heightmap-probe", action="store_true",
                help="also run Ranges' heightmap_probe (worldgen heightmaps true to the blocks after fill_proto)")
ap.add_argument("--cave-probe", nargs="?", const="", metavar="DIR",
                help="also run Ranges' cave_probe (caves on, off and vanilla; sections into DIR if given)")
ap.add_argument("--caves-probe", action="store_true", help="also run Ranges' caves_probe (CAVES_DUMP=DIR for volumes)")
ap.add_argument("--test", action="store_true", help="also run the pack's tests (tools/modpack/tests) in the combined build")
ap.add_argument("--frames", metavar="DIR", help="also draw Big Skies' pass offscreen into DIR (PNGs)")
ap.add_argument("--install", metavar="DIR", help="copy the game into DIR/bin (DIR/pending while its game runs)")
ap.add_argument("--session", default="modpack-synergy (combined client)", help="the name written in stage.lock")
ap.add_argument("--wait", type=float, default=0.0, help="minutes to wait for another session's lock (default: none)")
ap.add_argument("--cargo-timings", action="store_true", help="pass --timings to cargo's builds (reports in the cache)")
args = None
mods = []
START = time.time()


def say(text):
    print(f"[modpack +{time.time() - START:6.1f}s] {text}", flush=True)


def run(cmd, **kw):
    say(" ".join(str(c) for c in cmd))
    r = subprocess.run([str(c) for c in cmd], **kw)
    if r.returncode:
        sys.exit(f"failed ({r.returncode}): {cmd[0]}")
    return r


def cargo(command, *cargs, env=None):
    e = dict(os.environ, CARGO_TARGET_DIR=str(TARGET), **(env or {}))
    timings = ["--timings"] if args.cargo_timings and command == "build" else []
    run(["cmd", "/c", str(CARGO), command, *timings, *cargs], env=e, cwd=STAGE)


def cargo_artifacts(*cargs):
    """`cargo build` with JSON messages: its compiler-artifact messages (one per unit, each saying if it was fresh).
    Diagnostics and progress still go to the console as usual."""
    e = dict(os.environ, CARGO_TARGET_DIR=str(TARGET))
    timings = ["--timings"] if args.cargo_timings else []
    cmd = ["cmd", "/c", str(CARGO), "build", *timings, "--message-format=json-render-diagnostics", *cargs]
    say(" ".join(cmd))
    out = []
    with subprocess.Popen(cmd, env=e, cwd=STAGE, stdout=subprocess.PIPE, text=True, encoding="utf-8",
                          errors="replace") as p:
        for line in p.stdout:
            try:
                msg = json.loads(line)
            except ValueError:
                print(line, end="", flush=True)
                continue
            if msg.get("reason") == "compiler-artifact":
                out.append(msg)
    if p.returncode:
        sys.exit(f"failed ({p.returncode}): cargo build")
    return out


# ---- the lock ----
lock_taken = None


def lock_holder():
    try:
        return LOCK.read_text(encoding="utf-8").strip(), time.time() - LOCK.stat().st_mtime
    except FileNotFoundError:
        return None, 0.0


def lock_is_ours(text):
    """Whether the lock's line names exactly this session. The line is "<session> YYYY-MM-DD HH:MM"; the name is matched
    whole, never as a prefix (a session "ranges-caves" once took and then deleted "ranges-caves-upper"'s lock)."""
    m = re.fullmatch(r"(.*) \d{4}-\d{2}-\d{2} \d{2}:\d{2}", text)
    return (m.group(1) if m else text) == args.session


def take_lock():
    global lock_taken
    deadline = time.time() + args.wait * 60
    while True:
        text, age = lock_holder()
        line = f"{args.session} {datetime.datetime.now():%Y-%m-%d %H:%M}\n"
        if text is None:
            # created only if absent, so two builds starting together can't both take it
            try:
                fd = os.open(LOCK, os.O_WRONLY | os.O_CREAT | os.O_EXCL)
            except FileExistsError:
                continue
            with os.fdopen(fd, "w", encoding="utf-8") as f:
                f.write(line)
            break
        if lock_is_ours(text):
            LOCK.write_text(line, encoding="utf-8")
            break
        if age >= 7200:
            sys.exit(f"stage.lock is held by another session and is {age / 3600:.1f} h old: {text!r}. Ask that session; "
                     "this script never deletes a lock it doesn't hold.")
        if time.time() > deadline:
            sys.exit(f"stage.lock is held: {text!r} ({age / 60:.0f} min old). Try again later, or --wait MINUTES.")
        time.sleep(30)
    lock_taken = time.time()
    say(f"took {LOCK}")


def release_lock():
    global lock_taken
    text, _ = lock_holder()
    if text is not None and lock_is_ours(text):
        LOCK.unlink()
        say(f"released stage.lock (held {time.time() - lock_taken:.0f} s)" if lock_taken else "released stage.lock")
    lock_taken = None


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


def lock_entries(text):
    return text.replace("\r\n", "\n").strip().split("\n\n")


def lock_name(entry):
    m = re.match(r'\[\[package\]\]\nname = "([^"]+)"\n', entry)
    return m.group(1) if m else None


def lock_as_base(current, base):
    """`current` (the stage's Cargo.lock) without the path packages `base` (horizon-mixins' lock) doesn't have: the
    entries cargo added for the generated members. Equal to `base` while nothing else has changed."""
    names = {lock_name(e) for e in lock_entries(base)}
    keep = [e for e in lock_entries(current) if lock_name(e) in names or lock_name(e) is None or "\nsource = " in e]
    return "\n\n".join(keep)


# ---- horizon-mixins' inputs, and the stage's record ----
def mixin_key(mixins):
    """A hash of what horizon-mixins' output depends on: its exe, the pinned source's revision, the bundles it reads."""
    h = hashlib.sha256()
    st = MIXINS.stat()
    h.update(f"exe {st.st_size} {st.st_mtime_ns}\n".encode())
    for git in (["rev-parse", "HEAD"], ["status", "--porcelain", "--untracked-files=no"]):
        r = subprocess.run(["git", "-C", str(SOURCE), *git], capture_output=True)
        if r.returncode:
            return None  # (no revision to go by: always apply)
        h.update(r.stdout)
    for p in sorted(mixins.rglob("*")):
        if p.is_file():
            data = p.read_bytes()
            h.update(f"file {p.relative_to(mixins).as_posix()} {len(data)}\n".encode())
            h.update(data)
    return h.hexdigest()


def listing():
    """Every file in the stage (but this script's records) with its size and time: what cargo would see."""
    out = {}
    for root, _, files in os.walk(STAGE):
        for f in files:
            p = Path(root) / f
            if root == str(STAGE) and f in SELF:
                continue
            st = p.stat()
            out[p.relative_to(STAGE).as_posix()] = [st.st_size, st.st_mtime_ns]
    return out


def read_record():
    try:
        rec = json.loads(RECORD.read_text(encoding="utf-8"))
        return rec if rec.get("version") == RECORD_VERSION else None
    except (FileNotFoundError, ValueError):
        return None


def write_record(key, base, hashes):
    if key is None:
        return
    tmp = RECORD.with_suffix(".tmp")
    tmp.write_text(json.dumps({"version": RECORD_VERSION, "key": key, "base": base, "hashes": hashes, "files": listing()}),
                   encoding="utf-8")
    os.replace(tmp, RECORD)


def drop_record():
    RECORD.unlink(missing_ok=True)


def untouched_record():
    """The stage's record, if nobody has touched the stage since this script wrote it (else None)."""
    rec = read_record()
    return rec if rec is not None and rec.get("files") == listing() else None


def hashes_of(fresh):
    """horizon-mixins' output files (but the ones this script writes itself), each with a hash of its bytes."""
    out = {}
    for root, _, files in os.walk(fresh):
        for f in files:
            p = Path(root) / f
            rel = p.relative_to(fresh).as_posix()
            if not ours(rel):
                out[rel] = hashlib.sha1(p.read_bytes()).hexdigest()
    return out


def sha1(data):
    return hashlib.sha1(data).hexdigest()


def tree_of(hashes, files):
    """The stage's tree as cargo will build it: horizon-mixins' files (their hashes), the generated packages and the
    root manifest and lock (as they stand in the stage), each with a SHA-1."""
    tree = dict(hashes)
    tree.update((rel, sha1(data)) for rel, data in files.items())
    for n in ROOT_FILES:
        if (STAGE / n).is_file():
            tree[n] = sha1((STAGE / n).read_bytes())
    return tree


def read_compiled():
    try:
        return json.loads(COMPILED.read_text(encoding="utf-8")).get("tree", {})
    except (FileNotFoundError, ValueError):
        return {}


def write_compiled(tree):
    tmp = COMPILED.with_suffix(".tmp")
    tmp.write_text(json.dumps({"session": args.session, "time": f"{datetime.datetime.now():%Y-%m-%d %H:%M:%S}",
                               "tree": tree}), encoding="utf-8")
    os.replace(tmp, COMPILED)


def touch_uncompiled(tree, compiled):
    """Every stage file whose bytes the last compile didn't have, given the time now: cargo goes by times, and a file
    can hold new bytes under an old time (a copy that kept its time, a build stopped before its compile)."""
    changed = sorted(rel for rel, h in tree.items() if compiled.get(rel) != h)
    for rel in changed:
        if (STAGE / rel).is_file():
            os.utime(STAGE / rel)
    say(f"tree: {len(changed)} of {len(tree)} files differ from the last compiled tree"
        + (" (none recorded: all)" if not compiled else "") + (", touched" if changed else ""))
    return set(changed)


def dep_info_sources(unit):
    """The stage files (as tree paths) a compiled unit was built from, from rustc's dep-info beside its output."""
    for name in unit.get("filenames", []):
        out = Path(name)
        if out.parent.name != "deps":
            continue
        for stem in (out.stem, out.stem.removeprefix("lib")):
            d = out.with_name(stem + ".d")
            if d.is_file():
                first = d.read_text(encoding="utf-8", errors="replace").splitlines()[0]
                paths = [s.replace("\\ ", " ") for s in re.split(r"(?<!\\) ", first.split(": ", 1)[1]) if s]
                rels = []
                for s in paths:
                    p = Path(s)
                    if p.is_absolute():
                        try:
                            p = p.relative_to(STAGE)
                        except ValueError:
                            continue
                    rels.append(p.as_posix())
                return rels
    return None


def stale_units(units, changed):
    """The units cargo called fresh although a stage file they were built from has changed since the last compile."""
    stale = []
    for unit in units:
        if not unit.get("fresh") or not changed:
            continue
        sources = dep_info_sources(unit)
        hit = sorted(set(sources or ()) & changed)
        if hit:
            stale.append((unit["target"]["name"], hit))
    return stale


def apply_mixins(mixins, fresh):
    # (horizon-mixins writes only a fresh folder on Windows: into the scratch one, then the changed files into the stage)
    run([MIXINS, "apply", "--workspace", SOURCE, "--mods", mixins, "--out", fresh])


def write_if_changed(path, data):
    """`path` holding `data`, written only if its bytes differ (its time is what cargo goes by). True if written."""
    try:
        if path.read_bytes() == data:
            return False
    except FileNotFoundError:
        path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return True


def ours(rel):
    return rel.startswith(GENERATED) or rel in ROOT_FILES or rel in SELF


def sync(src, dest, hashes, known):
    """`dest` made the same as `src`, touching only the files that differ (their times are what cargo goes by). The
    generated packages, the root manifest and lock and the record are left to the rest of this script. `known`: the
    stage's untouched record, whose hashes say which files are already right without reading them."""
    import filecmp
    same = (known or {}).get("hashes", {})
    changed = removed = 0
    seen = set()
    for root, dirs, files in os.walk(src):
        rel = Path(root).relative_to(src)
        (dest / rel).mkdir(parents=True, exist_ok=True)
        for f in files:
            a, b = Path(root) / f, dest / rel / f
            if ours((rel / f).as_posix()):
                continue
            seen.add(b)
            r = (rel / f).as_posix()
            if r in same and same[r] == hashes.get(r):
                continue
            if not b.is_file() or a.stat().st_size != b.stat().st_size or not filecmp.cmp(a, b, shallow=False):
                # (copyfile, not copy2: the copy gets the time now. horizon-mixins wrote `a` before the lock, and
                # another session may have compiled since: an older time would leave its crate unbuilt)
                shutil.copyfile(a, b)
                changed += 1
    for root, dirs, files in os.walk(dest, topdown=False):
        for f in files:
            b = Path(root) / f
            if b not in seen and not ours(b.relative_to(dest).as_posix()):
                b.unlink()
                removed += 1
        if not any(Path(root).iterdir()) and Path(root) != dest:
            Path(root).rmdir()
    say(f"stage: {changed} files changed, {removed} removed" + (" (the rest known from the record)" if same else ""))


# ---- the generated packages ----
def generated_files(bundles, staged):
    """The trait mods' packages, the game package listing them and the probes' package, as {stage path: bytes}
    (api.rs `stage`), with the workspace members they need."""
    files = {}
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
        src = bundles / mod_id / api
        for p in sorted(src.rglob("*")):
            if p.is_file() and p.name != "Cargo.toml":
                files[f"native-api/{mod_id}/{p.relative_to(src).as_posix()}"] = p.read_bytes()
        text = (src / "Cargo.toml").read_text(encoding="utf-8")
        table = tomllib.loads(text)
        if "features" in table:
            sys.exit(f"{mod_id}: its package declares [features]; the launcher adds them (update this script)")
        new = 'horizon-client = { path = "../../crates/horizon-client", default-features = false }'
        text, n = re.subn(r'(?m)^horizon-client\s*=\s*\{[^}\n]*\}\s*$', new, text)
        if n != 1:
            sys.exit(f"{mod_id}: no one-line horizon-client dependency in {src / 'Cargo.toml'}")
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
        files[f"native-api/{mod_id}/Cargo.toml"] = text.replace("\r\n", "\n").encode()
        feats = f", features = [{', '.join(repr(f).replace(chr(39), chr(34)) for f in enabled)}]" if enabled else ""
        entries.append(f'mod_{i} = {{ path = "../../native-api/{mod_id}", package = "{pkg}"{feats} }}')
        say(f"staged {mod_id}'s package {pkg}" + (f" (with {', '.join(enabled)})" if enabled else ""))
    members = []
    if order:
        client = (STAGE / "crates" / "horizon-client" / "Cargo.toml").read_text(encoding="utf-8")
        m = re.search(r"(?ms)^\[build-dependencies\]\n(.*?)(?=^\[)", client)
        build_deps = "".join(l + "\n" for l in (m.group(1) if m else "").splitlines() if l.strip() and not l.lstrip().startswith("#") and not l.startswith("winresource"))
        files["crates/native-game/Cargo.toml"] = (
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
            + 'glam = "0.30"\npng = "0.18"\npollster = "0.4"\nbytemuck = "1"\n').encode()
        named = "pub fn name_mods(" in (STAGE / "crates" / "horizon-client" / "src" / "mod_api.rs").read_text(encoding="utf-8")
        hooks = "".join(f"        mod_{i}::hooks(),\n" for i in range(len(order)))
        naming = f"    horizon_client::mod_api::name_mods(&{order!r});\n".replace("'", '"') if named else ""
        files["crates/native-game/src/main.rs"] = (
            "//! Generated by tools/build_modpack.py, as the launcher generates it.\n#![forbid(unsafe_code)]\n\n"
            "#[global_allocator]\nstatic ALLOCATOR: horizon_threads::Allocator = horizon_threads::ALLOCATOR;\n\n"
            "static MOD_API_LEVEL: [u8; horizon_mods::api_level::MARK.len()] = horizon_mods::api_level::MARK;\n\n"
            "fn main() {\n    std::hint::black_box(&MOD_API_LEVEL);\n    let mods: horizon_client::mod_api::Mods = vec![\n"
            f"{hooks}    ].into();\n{naming}    horizon_client::entry::main_with(mods);\n}}\n").encode()
        # (staged whether or not this build runs them: cargo only builds them when asked, and kept, they stay built)
        for f in sorted(p for p in HERE_FILES if p.parent == TESTS):
            files[f"crates/native-game/tests/{f.name}"] = HERE_FILES[f]
        if {"ranges", "big_skies"} <= set(order):
            files[f"crates/native-game/examples/{FRAMES.name}"] = HERE_FILES[FRAMES]
        members += [f"native-api/{m}" for m in order] + ["crates/native-game"]
    if "ranges" in staged:
        # (normal dependencies only, on crates the game builds with these features: built in the game's own cargo call,
        # they share its horizon-world; as horizon-world's examples they built it again with its dev-dependencies.
        # Staged whether or not this build runs a probe, so the workspace and Cargo.lock stay as they are.)
        files["crates/native-probes/Cargo.toml"] = (
            '# Generated by tools/build_modpack.py: the pack\'s probes, built with the game.\n'
            '[package]\nname = "horizon-native-probes"\nversion = "0.1.0"\nedition = "2024"\npublish = false\n'
            'autobins = false\n\n'
            + "".join(f'[[bin]]\nname = "{n}"\npath = "src/{n}.rs"\n\n' for n in PROBES)
            + '[dependencies]\nhorizon-core = { path = "../horizon-core" }\nhorizon-world = { path = "../horizon-world" }\n'
            'serde_json = { version = "1.0.151", features = ["raw_value"] }\n').encode()
        for n, f in PROBES.items():
            files[f"crates/native-probes/src/{n}.rs"] = HERE_FILES[f]
        for f in PROBE_MODULES:
            files[f"crates/native-probes/src/{f.name}"] = HERE_FILES[f]
        members.append("crates/native-probes")
    return order, files, members


def stage_generated(files):
    """The generated packages into the stage: changed files written, files no longer generated removed."""
    written = sum(write_if_changed(STAGE / rel, data) for rel, data in files.items())
    removed = 0
    for top in GENERATED:
        root = STAGE / top
        if not root.exists():
            continue
        for p in sorted(root.rglob("*"), reverse=True):
            rel = p.relative_to(STAGE).as_posix()
            if p.is_file() and rel not in files:
                p.unlink()
                removed += 1
            elif p.is_dir() and not any(p.iterdir()):
                p.rmdir()
        if not any(root.iterdir()):
            root.rmdir()
    say(f"generated packages: {written} files written, {removed} removed, {len(files) - written} unchanged")


def stage_root(base, members):
    """The workspace's manifest (horizon-mixins' with the generated members) and lock (the stage's, kept while it is
    horizon-mixins' own plus what cargo added for the generated members: cargo goes by its time)."""
    text = base["Cargo.toml"]
    add = "".join(f'    "{m}",\n' for m in members if f'"{m}"' not in text)
    text = text.replace("members = [\n", "members = [\n" + add, 1)
    wrote = write_if_changed(STAGE / "Cargo.toml", text.encode())
    lock = STAGE / "Cargo.lock"
    current = lock.read_text(encoding="utf-8") if lock.exists() else ""
    if lock_as_base(current, base["Cargo.lock"]) == "\n\n".join(lock_entries(base["Cargo.lock"])):
        say("Cargo.lock: kept" + ("; Cargo.toml: members written" if wrote else ""))
    else:
        lock.write_text(base["Cargo.lock"], encoding="utf-8", newline="")
        say("Cargo.lock: horizon-mixins' written (cargo adds the generated members)" + ("; Cargo.toml: members written" if wrote else ""))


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
    try:
        for mod_id, cmd in mods:
            run([*cmd, str(bundles), "--out", str(scratch / f"{mod_id}.hnmod")])
        read_here_files()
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
        if not with_injections:
            sys.exit("no mod with injections: nothing for horizon-mixins (build vanilla another way)")
        say(f"mixins: {', '.join(with_injections)}")
        key = mixin_key(mixins)
        fresh = scratch / "stage"
        applied = False
        rec = read_record()
        hashes = None
        if key is None or rec is None or rec.get("key") != key:
            # (before the lock: it only reads the pinned source and writes the scratch folder)
            apply_mixins(mixins, fresh)
            applied = True
            hashes = hashes_of(fresh)
        probes = [n for n, wanted in (("features_probe", args.probe), ("server_tick", args.server_tick),
                                      ("water_probe", args.water_probe), ("caves_probe", args.caves_probe),
                                      ("cave_probe", args.cave_probe is not None),
                                      ("heightmap_probe", args.heightmap_probe)) if wanted]
        exes = {}
        take_lock()
        try:
            known = untouched_record()
            reuse = key is not None and known is not None and known.get("key") == key
            if reuse:
                base, hashes = known["base"], known["hashes"]
                say("stage: as this script's last build of these inputs left it; horizon-mixins and the sync skipped")
            else:
                if not applied:
                    say("stage: changed since its record; applying horizon-mixins after all")
                    apply_mixins(mixins, fresh)
                    hashes = hashes_of(fresh)
                base = {n: (fresh / n).read_text(encoding="utf-8") for n in ROOT_FILES}
            drop_record()  # (from here until the next record, a stopped build leaves no record to trust)
            if not reuse:
                sync(fresh, STAGE, hashes, known)
            order, files, members = generated_files(bundles, [m for m, _ in mods])
            stage_generated(files)
            stage_root(base, members)
            write_record(key, base, hashes)
            # Whatever the record says, a file the last compile didn't have gets the time now, so cargo rebuilds it.
            compiled = read_compiled()
            changed = touch_uncompiled(tree_of(hashes, files), compiled)
            game = (["-p", "horizon-native-game"] if order else ["--locked", "-p", "horizon-client"]) + ["-p", "horizon-client-lib"]
            # The game alone, in the same cargo call as ever: features are unified over the packages a call builds, so
            # nothing the probes ask for can reach the game.
            units = cargo_artifacts("--offline", "--profile", "fast", *game, "--bin", "horizon-client", "--bin", "horizon-ctl")
            stale = stale_units(units, changed)
            if stale:
                COMPILED.unlink(missing_ok=True)  # (the next build touches every file)
                sys.exit("stale build: cargo kept these crates although files they are built from changed since the "
                         "last compile:\n" + "\n".join(f"  {n}: {', '.join(h[:3])}{' ...' if len(h) > 3 else ''}"
                                                       for n, h in stale))
            write_compiled(tree_of(hashes, files))  # (with Cargo.lock as cargo left it)
            say(f"checked: {sum(not u.get('fresh') for u in units)} units rebuilt, {sum(bool(u.get('fresh')) for u in units)} fresh, "
                f"none fresh with a changed source")
            exe = TARGET / "fast" / "horizon-client.exe"
            say(f"built {exe} ({exe.stat().st_size:,} bytes) with {', '.join(m for m, _ in mods)}")
            runs = scratch / "run"
            runs.mkdir()
            if args.install:
                for n in ("horizon-client", "horizon-ctl"):
                    exes[n] = runs / f"{n}.exe"
                    shutil.copy2(TARGET / "fast" / f"{n}.exe", exes[n])
            if probes:
                # The probes, with the game's packages in the same call: the probes' package asks for nothing the game
                # doesn't (horizon-core, horizon-world, serde_json as horizon-world has it), so cargo unifies the same
                # features, finds the game's crates built and only compiles the probes. Were a probe ever to ask for
                # more, this call would build those crates again in a configuration of their own: slower, the game
                # unchanged (it is built and copied above).
                cargo("build", "--offline", "--profile", "fast", *game, "-p", "horizon-native-probes",
                      *[a for n in probes for a in ("--bin", n)])
            if args.test and order:
                names = [a for f in sorted(p for p in HERE_FILES if p.parent == TESTS) for a in ("--test", f.stem)]
                # (with the build's own packages, so cargo unifies the same features and reuses what it built)
                cargo("test", "--offline", "--profile", "fast", "-p", "horizon-native-game", "-p", "horizon-client-lib", *names,
                      "--", "--nocapture")
            frames = bool(args.frames) and {"ranges", "big_skies"} <= set(order)
            if frames:
                cargo("build", "--offline", "--profile", "fast", "-p", "horizon-native-game", "-p", "horizon-client-lib",
                      "--example", "skies_frames")
            write_record(key, base, hashes)  # (cargo may have added the members to Cargo.lock)
            # what runs after the lock, copied out of the shared cache
            for n in probes:
                exes[n] = runs / f"{n}.exe"
                shutil.copy2(TARGET / "fast" / f"{n}.exe", exes[n])
            if frames:
                exes["skies_frames"] = runs / "skies_frames.exe"
                shutil.copy2(TARGET / "fast" / "examples" / "skies_frames.exe", exes["skies_frames"])
        finally:
            release_lock()
        # ---- with the lock released: everything below runs from the scratch copies ----
        if args.probe:
            run([exes["features_probe"], RESOURCES], cwd=scratch)
        if args.server_tick:
            for mode in ("off", "old", "new"):
                run([exes["server_tick"], RESOURCES, mode, str(args.server_tick)], cwd=scratch)
            for at in args.tick_at:
                run([exes["server_tick"], RESOURCES, "new", str(args.server_tick), at], cwd=scratch)
        if args.water_probe:
            run([exes["water_probe"], RESOURCES], cwd=scratch)
        if args.cave_probe is not None:
            out = [str(Path(args.cave_probe).resolve())] if args.cave_probe else []
            run([exes["cave_probe"], RESOURCES, *out], cwd=scratch)
        if args.caves_probe:
            run([exes["caves_probe"], RESOURCES], cwd=scratch)
        if args.heightmap_probe:
            run([exes["heightmap_probe"], RESOURCES], cwd=scratch)
        if "skies_frames" in exes:
            run([exes["skies_frames"], Path(args.frames).resolve()], cwd=scratch)
        if args.install:
            folder = Path(args.install)
            dest = folder / ("pending" if game_running(folder) else "bin")
            dest.mkdir(parents=True, exist_ok=True)
            for n in ("horizon-client", "horizon-ctl"):
                shutil.copy2(exes[n], dest / f"{n}.exe")
            say(f"installed into {dest}")
        say("done")
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


if __name__ == "__main__":
    args = ap.parse_args()
    left_out = {m for m in args.without.split(",") if m}
    mods = [(i, c) for i, c in MODS if i not in left_out]
    main()
