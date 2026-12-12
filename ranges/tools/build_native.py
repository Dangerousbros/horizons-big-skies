"""Package Ranges as a native Horizon mod (`.hnmod`), for upstream Horizon's launcher.

    python ranges/tools/build_native.py [--out ranges/dist/ranges.hnmod] [--bundle DIR]

The bundle is ranges/native: the Continents map (continents/, joined here into one module, continents.rs), the world
type (terrain.rs), the game glue (glue.rs), the hooks, and the `[api]` package other mods read the map through (api/). It carries no data of the game's: Continents worlds are made
from the game's own vanilla data as it loads. `--bundle DIR` also writes the unpacked bundle (`DIR/ranges/`), for
`horizon-mixins apply --mods DIR` or the launcher's `native-build DIR`.

The bundle pins the upstream Horizon commit it was built and tested on (HORIZON below): it reaches into the world
generator's internals (the density loader, the generator's settings), not only the stable hook points.
"""
import argparse, json, re, shutil, sys, zipfile
from pathlib import Path

# The upstream Horizon commit the bundle is made for (Nightly 2026-11-08, tag nightly-source/2026-11-08-fdc87ae) and
# the horizon-mixins commit that Nightly's launcher builds with (its native_mods::MIXINS_REV).
HORIZON = "fdc87aecdbd116bf1e08adcd062fcbaea8c2e2ca"
MIXINS = "5a64af938ec86b00d53d16a408aabc0038fb3e57"
DEFAULT_VERSION = "0.1.0"

HERE = Path(__file__).resolve().parent.parent
NATIVE = HERE / "native"
ID = "ranges"

ap = argparse.ArgumentParser()
ap.add_argument("--out", default=str(HERE / "dist" / f"{ID}.hnmod"))
ap.add_argument("--version", default=DEFAULT_VERSION, help="version written into the manifest and mod")
ap.add_argument("--bundle", help="also write the unpacked bundle into this folder (as DIR/ranges/)")
args = ap.parse_args()
VERSION = args.version


def read(p: Path) -> str:
    return p.read_text(encoding="utf-8")


def continents(folder: Path = NATIVE / "continents") -> str:
    """continents/mod.rs with each of its `pub mod NAME;` (continents/NAME.rs, or a folder continents/NAME/ with its
    own mod.rs, joined the same way) written inline."""
    text = read(folder / "mod.rs")
    names = re.findall(r"(?m)^pub mod (\w+);", text)
    on_disk = sorted([p.stem for p in folder.glob("*.rs") if p.stem != "mod"]
                     + [p.name for p in folder.iterdir() if p.is_dir() and (p / "mod.rs").is_file()])
    if sorted(names) != on_disk:
        sys.exit(f"{folder.name}/mod.rs declares {sorted(names)} but {folder.name}/ holds {on_disk}")
    for name in names:
        decl = f"pub mod {name};"
        body = continents(folder / name) if (folder / name).is_dir() else read(folder / f"{name}.rs")
        inner = "".join(f"    {line}" if line.strip() else "\n" for line in body.splitlines(keepends=True))
        text = text.replace(decl, f"pub mod {name} {{\n{inner}}}")
    return text


def worldgen() -> str:
    """native/worldgen (feature/, placed_feature/, biome/: KIND/PATH.json is ranges:PATH) as terrain.rs's WORLDGEN."""
    root = NATIVE / "worldgen"
    entries = []
    for kind in ("feature", "placed_feature", "biome"):
        for p in sorted((root / kind).rglob("*.json")):
            name = f"{ID}:" + p.relative_to(root / kind).with_suffix("").as_posix()
            text = json.dumps(json.loads(read(p)), separators=(",", ":"))
            if '"##' in text:
                sys.exit(f"{p}: a raw-string delimiter clash")
            entries.append((kind, name, text))
    rules = {n for k, n, t in entries if k == "biome" and json.loads(t).get("chosen") == "rule"}
    ecology = read(NATIVE / "continents" / "ecology.rs")
    chosen = set(re.findall(r'= "(ranges:[\w/]+)"', ecology.split("biomes! {", 1)[1].split("}", 1)[0]))
    if chosen != rules:
        sys.exit(f"continents/ecology.rs BIOMES {sorted(chosen)} but native/worldgen/biome has rule biomes {sorted(rules)}")
    body = "".join(f'    ("{k}", "{n}", r##"{t}"##),\n' for k, n, t in entries)
    return ("\n// Ranges' worldgen data, joined in by build_native.py from native/worldgen: (kind, name, JSON).\n"
            f"pub const WORLDGEN: &[(&str, &str, &str)] = &[\n{body}];\n")


files = {
    "horizon-mixin.toml": read(NATIVE / "horizon-mixin.toml").replace("@VERSION@", VERSION).replace("@HORIZON@", HORIZON),
    "continents.rs": continents(),
    "terrain.rs": read(NATIVE / "terrain.rs") + worldgen(),
    "glue.rs": read(NATIVE / "glue.rs").replace("@VERSION@", VERSION),
    "flow.rs": read(NATIVE / "flow.rs"),
    "commands.rs": read(NATIVE / "commands.rs"),
}
for helper in sorted((NATIVE / "hooks").glob("*.rs")):
    files[helper.name] = read(helper)
# The face Ranges shows the other mods of the pack (api/: its `[api]` package, docs/modpack-synergy.md).
files["api/Cargo.toml"] = read(NATIVE / "api" / "Cargo.toml")
for src in sorted((NATIVE / "api" / "src").glob("*.rs")):
    files[f"api/src/{src.name}"] = read(src)
# A support module can't carry inner attributes or docs (`//!`): they become plain comments.
for path in ("continents.rs", "terrain.rs", "glue.rs", "flow.rs", "commands.rs"):
    files[path] = re.sub(r"(?m)^([ \t]*)//!", r"\1//", files[path])
for path, text in files.items():
    if "@VERSION@" in text or "@HORIZON@" in text:
        sys.exit(f"{path} still has a placeholder")

manifest = {"schema": 1, "id": ID, "version": VERSION, "game": "26.3", "horizon": HORIZON, "mixins": MIXINS}

out = Path(args.out)
out.parent.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("horizon-native.json", json.dumps(manifest, indent=2) + "\n")
    for path, text in files.items():
        z.writestr(f"mixins/{ID}/{path}", text)
print(f"wrote {out} (Ranges {VERSION}, native, {len(files)} files, for Horizon {HORIZON[:9]})")

if args.bundle:
    root = Path(args.bundle) / ID
    if root.exists():
        shutil.rmtree(root)
    for path, text in files.items():
        p = root / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8")
    (Path(args.bundle) / "horizon-native.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(f"wrote the bundle {root}")
