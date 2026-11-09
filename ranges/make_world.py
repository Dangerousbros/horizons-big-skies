"""Make a Horizon Ranges world: big terrain for far viewing.

    python ranges/make_world.py --world Ranges [--seed N] [--home DIR] [--resources DIR]
    python ranges/make_world.py --world Ranges --refresh     # rewrite an existing world's worldgen (new chunks only)
    python ranges/make_world.py --overlay-only DIR [--stretch F] [--jagged F] [--erosion-shift F] [--inland F]
                                                            # just the worldgen, for tuning (see README)
    python ranges/make_world.py --pack ranges.zip           # Ranges as a data pack, for upstream Horizon (below)
    python ranges/make_world.py --preset continents --world Isles [--seed N]
                                                            # a Continents world instead (ranges/continents/README.md)

Horizon Ranges is the vanilla overworld, rescaled:
  * landforms four times as wide: continents, erosion, temperature and vegetation from vanilla's Large Biomes noises,
    and the peaks-and-valleys (ridge) pattern twice as wide;
  * more of it mountainous: erosion lowered by EROSION_SHIFT and continentalness raised by INLAND, so ranges run
    on for thousands of blocks between broad valleys, with lowlands, lakes and coasts between them. Both shifts
    fade out at the ends of their ranges, so swamps, mangroves, the windswept biomes and mushroom fields stay as
    common as in Large Biomes;
  * mountains taller: height above the lowlands is raised by STRETCH, the jagged peaks are JAGGED times as tall and
    twice as broad, and the terrain's sky limit rises from 240-256 to TOP_SLIDE, so summits reach about y 300-315;
  * rivers that matter. Great rivers follow the zero line of a broad noise (great_river) for tens of kilometres:
    near it the peaks-and-valleys pattern is squeezed into one valley (so vanilla places river biomes and no
    jagged peaks there), and the ground is cut right down to a bed below sea level, with banks sloping up for
    hundreds of blocks either side, so a great river runs broad through the lowlands and carves a canyon through
    the ranges. Every other valley is cut a little deeper (RIVER_DEPTH), so its river runs wider and deeper;
  * the same biomes, caves, ores, structures and surface rules as vanilla, placed by the stretched climate.

The preset is made from the vanilla worldgen data Horizon prepared from your own Minecraft (the launcher's
.local/horizon-client/26.3/worldgen), so nothing of Mojang's is copied into this project. It is written into the
world's `horizon-worldgen` folder, with the world's `world_gen_settings` naming it; a Horizon build with
world-generator support (VanillaTerrain::for_level) generates it, far terrain included.

`--pack` writes the same worldgen as an ordinary data pack instead (a .zip, or a folder), for upstream Horizon, which
reads a world's data packs into its generator: add it on Create World > More > Data Packs and the world's overworld
is Ranges (its `dimension/overworld.json`). It is made from your own Minecraft's data in the same way, so keep it
for yourself rather than sharing it.
"""
import argparse, copy, gzip, io, json, os, random, struct, sys
from pathlib import Path

P = "horizon:ranges/"
SETTINGS = "horizon:ranges"
# Height above about y 83 (an offset of -0.35) is raised by this fraction.
STRETCH = 1.4
LOWLAND = 0.35
# The jagged peaks' height, times this.
JAGGED = 1.6
# Rivers: the bed (an offset; y = 128 + 128 * offset, so -0.58 is about y 54, nine blocks under sea level).
RIVER_BED = -0.58
# Every valley: the deepest cut (0.2 is about 26 blocks), and how much of it across the valley, by its
# peaks-and-valleys value (-1 the valley's line, 1 a ridge): the channel, then the banks.
RIVER_DEPTH = 0.2
RIVER_PROFILE = [(-1.0, 1.0), (-0.84, 0.9), (-0.64, 0.35), (-0.42, 0.0)]
# Great rivers: the noise (the ridge noise's octaves, GREAT_SCALE times as broad); the deepest cut (2.4: down to the
# bed from the highest summit); how much of it by the noise's distance from zero (the channel, then the banks); and
# out to where the peaks-and-valleys pattern is squeezed into the river's valley.
GREAT_SCALE = 4
GREAT_DEPTH = 2.4
GREAT_PROFILE = [(0.0, 1.0), (0.025, 0.97), (0.07, 0.5), (0.14, 0.12), (0.22, 0.0)]
GREAT_SQUEEZE = 0.12
# Erosion lowered (more of the land mountainous) and continentalness raised (more of it inland).
EROSION_SHIFT = 0.2
INLAND = 0.1
# ...but not at the ends of the range, so the biomes there stay as common as vanilla's: erosion isn't lowered at
# 0.45 and over (the flattest land: swamps, mangroves and the windswept biomes), easing in from 0.05; continentalness
# isn't raised at -1.05 and under (the remotest ocean: mushroom fields), easing in up to -0.75. (keep, ramp)
EROSION_KEEP = (0.45, -0.4)
INLAND_KEEP = (-1.05, 0.3)
# The terrain's top slide (vanilla 240..256): above it the ground gives way to air. A long one rounds the
# highest summits off below the build limit (320) instead of cutting them flat.
TOP_SLIDE = (264, 316)
# Soft biome edges (engine patch: `horizon:surface_edge_blend` in the noise settings): each column's surface rules read
# the biome up to this many blocks off along smooth noise, so sand, snow and gravel meet the next biome's ground in
# interlocking tongues instead of a straight line. 0 is vanilla's hard edge.
SURFACE_EDGE = 8
DATA_VERSION = 5023

ap = argparse.ArgumentParser()
ap.add_argument("--preset", choices=["ranges", "continents"], default="ranges",
                help="ranges (default), or continents: large continents made rivers first, with rivers, lakes and "
                     "waterfalls that run with water (needs a Horizon build with the horizon:continents density)")
ap.add_argument("--world", help="the world's folder name under saves/")
ap.add_argument("--seed", type=int)
ap.add_argument("--home", default=str(Path(os.environ.get("APPDATA", Path.home())) / "horizon-skies"),
                help="the game home (default: the Horizon Skies instance)")
ap.add_argument("--resources", help="prepared 26.3 resources (default: the newest the Horizon launcher prepared)")
ap.add_argument("--refresh", action="store_true", help="rewrite an existing world's horizon-worldgen")
ap.add_argument("--stretch", type=float, default=STRETCH, help=f"height above the lowlands raised by this fraction (default {STRETCH})")
ap.add_argument("--jagged", type=float, default=JAGGED, help=f"jagged peaks' height times this (default {JAGGED})")
ap.add_argument("--erosion-shift", type=float, default=EROSION_SHIFT, help=f"erosion lowered by this (default {EROSION_SHIFT})")
ap.add_argument("--inland", type=float, default=INLAND, help=f"continentalness raised by this (default {INLAND})")
ap.add_argument("--river-depth", type=float, default=RIVER_DEPTH,
                help=f"every valley's deepest cut, as an offset (default {RIVER_DEPTH}; 0 leaves them vanilla's)")
ap.add_argument("--great-depth", type=float, default=GREAT_DEPTH,
                help=f"the great rivers' deepest cut (default {GREAT_DEPTH}; 0 for none)")
ap.add_argument("--overlay-only", metavar="DIR", help="write just the horizon-worldgen bundles to DIR (for tuning)")
ap.add_argument("--pack", metavar="OUT", help="write Ranges as a data pack: OUT.zip, or a folder")
ap.add_argument("--print-resources", action="store_true", help="print the prepared resources folder used, and stop")
args = ap.parse_args()
if args.preset == "continents":
    P = "horizon:continents/"
    SETTINGS = "horizon:continents"
# Continents: the jagged peaks' height times this (the map already has its mountains; these are their crags).
CONTINENTS_JAGGED = 0.4


def resources():
    if args.resources:
        return Path(args.resources)
    versions = Path(os.environ.get("APPDATA", "")) / "horizon-launcher" / "versions"
    # the most recently prepared, and only folders the launcher finished preparing
    found = sorted(versions.glob("*/.local/horizon-client/26.3/horizon-resources.json"), key=lambda p: p.stat().st_mtime)
    if not found:
        sys.exit("No prepared 26.3 resources found: open the Horizon launcher once, or pass --resources")
    return found[-1].parent


if args.print_resources:
    print(resources())
    sys.exit(0)


def walk(node, fn):
    """Apply fn to every dict in a JSON tree (fn may edit it in place)."""
    if isinstance(node, dict):
        fn(node)
        for v in node.values():
            walk(v, fn)
    elif isinstance(node, list):
        for v in node:
            walk(v, fn)


def rename(text):
    return text.replace('"minecraft:overworld_large_biomes/', '"' + P).replace('"minecraft:overworld/', '"' + P)


def build(worldgen):
    bundle = lambda name: json.loads((worldgen / f"{name}.json").read_text(encoding="utf-8"))
    noises, densities, settings = bundle("noises"), bundle("densities"), bundle("settings")

    # Noises: the ridge pattern twice as wide (vanilla's large preset leaves it).
    ridge = json.loads(noises["minecraft:ridge"])
    ridge["base_octave"] -= 1
    great = dict(ridge, base_octave=ridge["base_octave"] - (GREAT_SCALE.bit_length() - 1))
    out_noises = {P + "ridge": ridge, P + "great_river": great}

    # Density functions: the overworld's, with the large-biomes versions where they exist, all renamed.
    source = {}
    for prefix in ("minecraft:overworld/", "minecraft:overworld_large_biomes/"):
        for key, text in densities.items():
            if key.startswith(prefix):
                source[key[len(prefix):]] = text
    out = {P + rest: json.loads(rename(text)) for rest, text in source.items()}

    def ridge_noise(d):
        if d.get("noise") == "minecraft:ridge":
            d["noise"] = P + "ridge"
    walk(out[P + "ridges"], ridge_noise)

    # More mountains, further inland: the climate shifted (biomes follow, as they read the same functions).
    # Each shift fades out towards one end of the range, so the biomes that live there keep vanilla's share:
    # the full shift `ramp` or more from `keep`, none past `keep`.
    def shifted(name, amount, keep, ramp):
        if amount:
            base = P + name + "_base"
            out[base] = out.pop(P + name)
            factor = {"type": "minecraft:clamp", "min": 0.0, "max": 1.0, "input": {
                "type": "minecraft:add", "left": {"type": "minecraft:mul", "left": base, "right": 1.0 / ramp},
                "right": -keep / ramp}}
            out[P + name] = {"type": "minecraft:cache", "input": {
                "type": "minecraft:add", "left": base,
                "right": {"type": "minecraft:mul", "left": factor, "right": amount}}}
    shifted("erosion", -args.erosion_shift, *EROSION_KEEP)
    shifted("continents", args.inland, *INLAND_KEEP)

    # Taller ranges: offset' = offset + STRETCH * max(offset + LOWLAND, 0).
    out[P + "offset_base"] = out.pop(P + "offset")
    base = P + "offset_base"
    out[P + "offset"] = {"type": "minecraft:cache", "input": {
        "type": "minecraft:add",
        "left": base,
        "right": {
            "type": "minecraft:mul",
            "left": args.stretch,
            "right": {"type": "minecraft:max", "left": {"type": "minecraft:add", "left": base, "right": LOWLAND},
                      "right": 0.0},
        },
    }}

    # Rivers: offset'' = offset' - max(every valley's cut, the great rivers' cut), each a profile times the height
    # over the bed (at most its depth).
    def spline(coordinate, points):
        return {"type": "minecraft:spline", "spline": {
            "coordinate": coordinate,
            "points": [{"location": at, "value": v, "derivative": 0.0} for at, v in points]}}
    cuts = []
    if args.great_depth > 0:
        # how far from a great river's line, in the noise
        out[P + "great_river"] = {"type": "minecraft:cache", "input": {"type": "minecraft:abs", "input": {
            "type": "minecraft:noise", "noise": P + "great_river", "shift_x": "minecraft:shift_x",
            "shift_z": "minecraft:shift_z", "xz_scale": 0.25, "y_scale": 0.0}}}
        # the peaks and valleys squeezed into the river's valley near it
        out[P + "ridges_base"] = out.pop(P + "ridges")
        out[P + "ridges"] = {"type": "minecraft:cache", "input": {
            "type": "minecraft:mul", "left": P + "ridges_base",
            "right": spline(P + "great_river", [(0.0, 0.0), (GREAT_SQUEEZE, 1.0)])}}
        cuts.append((spline(P + "great_river", GREAT_PROFILE), args.great_depth))
    if args.river_depth > 0:
        cuts.append((spline(P + "ridges_folded", RIVER_PROFILE), args.river_depth))
    if cuts:
        out[P + "offset_stretched"] = out.pop(P + "offset")
        high = P + "offset_stretched"
        above = {"type": "minecraft:max", "left": {"type": "minecraft:add", "left": high, "right": -RIVER_BED},
                 "right": 0.0}
        parts = [{"type": "minecraft:mul", "left": profile,
                  "right": {"type": "minecraft:min", "left": above, "right": depth}} for profile, depth in cuts]
        cut = parts[0] if len(parts) == 1 else {"type": "minecraft:max", "left": parts[0], "right": parts[1]}
        out[P + "offset"] = {"type": "minecraft:cache", "input": {
            "type": "minecraft:add", "left": high, "right": {"type": "minecraft:mul", "left": -1.0, "right": cut}}}

    # Taller peaks: jaggedness scaled.
    if args.jagged != 1.0:
        out[P + "jaggedness_base"] = out.pop(P + "jaggedness")
        out[P + "jaggedness"] = {"type": "minecraft:cache", "input": {
            "type": "minecraft:mul", "left": args.jagged, "right": P + "jaggedness_base"}}

    # Broader peaks: the jagged noise at half the frequency.
    def broad(d):
        if d.get("noise") == "minecraft:jagged" and "xz_scale" in d:
            d["xz_scale"] = d["xz_scale"] / 2
    walk(out[P + "sloped_cheese"], broad)

    # The top slide, raised.
    hits = []

    def slide(d):
        if d.get("type") == "minecraft:gradient" and d.get("from_coordinate") == 240 and d.get("to_coordinate") == 256:
            d["from_coordinate"], d["to_coordinate"] = TOP_SLIDE
            hits.append(d)
    walk(out[P + "final_density"], slide)
    if not hits:
        sys.exit("final_density has no 240..256 top slide: the prepared data changed; update make_world.py")

    # Noise settings: the large-biomes settings, routed to the renamed functions.
    noise_settings = json.loads(rename(settings["minecraft:large_biomes"]))
    noise_settings["horizon:surface_edge_blend"] = SURFACE_EDGE
    preset = {
        "dimensions": {
            "minecraft:overworld": {
                "type": "minecraft:overworld",
                "generator": {"type": "minecraft:noise", "settings": SETTINGS,
                              "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}},
            }
        }
    }
    return {
        "noises": out_noises,
        "densities": out,
        "settings": {SETTINGS: noise_settings},
        "world_presets": {"horizon:ranges": preset},
    }


def build_continents(worldgen):
    """Continents: vanilla's overworld with its terrain and climate read from the continents map (the engine's
    `horizon:continents` density): the ground's height (offset), continentalness, erosion, weirdness (ridges),
    temperature and humidity (vegetation), so vanilla's biomes, caves, ores and surface follow the map. The rivers'
    channels are cut into the final density to the block, their banks built up, and their water (and the lakes')
    named in `horizon:continents/water_level` and `water_bottom`, which the engine fills; their current in
    `current_x` and `current_z`."""
    bundle = lambda name: json.loads((worldgen / f"{name}.json").read_text(encoding="utf-8"))
    densities, settings = bundle("densities"), bundle("settings")
    prefix = "minecraft:overworld/"
    out = {P + key[len(prefix):]: json.loads(rename(text)) for key, text in densities.items() if key.startswith(prefix)}
    field = lambda name: {"type": "minecraft:cache", "input": {"type": "horizon:continents", "field": name}}
    for name, f in (("continents", "continentalness"), ("erosion", "erosion"), ("ridges", "weirdness"),
                    ("temperature", "temperature"), ("vegetation", "humidity"), ("offset", "offset")):
        out[P + name] = field(f)
    out[P + "jaggedness_base"] = out.pop(P + "jaggedness")
    out[P + "jaggedness"] = {"type": "minecraft:cache", "input": {
        "type": "minecraft:mul", "left": CONTINENTS_JAGGED, "right": P + "jaggedness_base"}}
    hits = []

    def slide(d):
        if d.get("type") == "minecraft:gradient" and d.get("from_coordinate") == 240 and d.get("to_coordinate") == 256:
            d["from_coordinate"], d["to_coordinate"] = TOP_SLIDE
            hits.append(d)
    walk(out[P + "final_density"], slide)
    if not hits:
        sys.exit("final_density has no 240..256 top slide: the prepared data changed; update make_world.py")
    # the channels cut (air above a river's bed and walls), then the banks built (ground up to them)
    out[P + "terrain"] = out.pop(P + "final_density")
    out[P + "final_density"] = {"type": "minecraft:max", "right": {"type": "horizon:continents", "field": "bank"},
                                "left": {"type": "minecraft:min", "left": P + "terrain",
                                         "right": {"type": "horizon:continents", "field": "carve"}}}
    # (the river current, blocks a second downstream, for the Rivers mod to read with world.read-density)
    for name in ("water_level", "water_bottom", "current_x", "current_z"):
        out[P + name] = {"type": "horizon:continents", "field": name}
    # 1 in a lake or river, 0 on dry land (water_level is -10000 where there is no water)
    out[P + "wet"] = {"type": "minecraft:clamp", "min": 0.0, "max": 1.0, "input": {
        "type": "minecraft:add", "left": P + "water_level", "right": 9000.0}}
    noise_settings = json.loads(rename(settings["minecraft:overworld"]))
    noise_settings["horizon:surface_edge_blend"] = SURFACE_EDGE
    # the spawn search: dry land only (lakes count as inland for the biomes, so climate alone would allow them)
    for point in noise_settings.get("spawn_target") or []:
        point[P + "wet"] = [0.0, 0.0]
    preset = {"dimensions": {"minecraft:overworld": {
        "type": "minecraft:overworld",
        "generator": {"type": "minecraft:noise", "settings": SETTINGS,
                      "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}}}}
    return {"noises": {}, "densities": out, "settings": {SETTINGS: noise_settings},
            "world_presets": {SETTINGS: preset}}


if args.preset == "continents":
    build = build_continents


# ---- NBT (big-endian, gzip), just the tags world_gen_settings uses ----

def nbt_string(s):
    b = s.encode("utf-8")
    return struct.pack(">H", len(b)) + b


def nbt_payload(tag):
    kind, value = tag
    if kind == 1:
        return struct.pack(">b", value)
    if kind == 3:
        return struct.pack(">i", value)
    if kind == 4:
        return struct.pack(">q", value)
    if kind == 8:
        return nbt_string(value)
    if kind == 10:
        out = b""
        for name, child in value.items():
            out += bytes([child[0]]) + nbt_string(name) + nbt_payload(child)
        return out + b"\x00"
    raise ValueError(kind)


def compound(**items):
    return (10, items)


def text(s):
    return (8, s)


def world_gen_settings(seed):
    def dimension(kind, settings, source):
        return compound(type=text(kind), generator=compound(
            type=text("minecraft:noise"), settings=text(settings), biome_source=source))

    def multi(preset):
        return compound(type=text("minecraft:multi_noise"), preset=text(preset))

    dims = {
        "minecraft:overworld": dimension("minecraft:overworld", SETTINGS, multi("minecraft:overworld")),
        "minecraft:the_nether": dimension("minecraft:the_nether", "minecraft:nether", multi("minecraft:nether")),
        "minecraft:the_end": dimension("minecraft:the_end", "minecraft:end", compound(type=text("minecraft:the_end"))),
    }
    data = compound(seed=(4, seed), generate_structures=(1, 1), bonus_chest=(1, 0), dimensions=(10, dims))
    root = compound(data=data, DataVersion=(3, DATA_VERSION))
    raw = bytes([10]) + nbt_string("") + nbt_payload(root)
    buf = io.BytesIO()
    with gzip.GzipFile(fileobj=buf, mode="wb", mtime=0) as z:
        z.write(raw)
    return buf.getvalue()


# ---- the data pack (--pack) ----

PACK_FORMAT = 121  # 26.3's data pack format (WorldVersion.packVersion(SERVER_DATA))
PACK_KINDS = {"noises": "worldgen/noise", "densities": "worldgen/density_function",
              "settings": "worldgen/noise_settings"}


def pack_files(gen):
    """The data pack's files, path -> JSON text: the worldgen entries under data/<ns>/<kind>/, and the overworld's
    level stem, so a world the pack is enabled in generates Ranges."""
    meta = {"pack": {"description": "Horizon Ranges: big terrain (made from your own Minecraft's worldgen)",
                     "min_format": PACK_FORMAT, "max_format": PACK_FORMAT}}
    files = {"pack.mcmeta": json.dumps(meta, indent=2)}
    for bundle, kind in PACK_KINDS.items():
        for key, value in gen[bundle].items():
            ns, path = key.split(":", 1)
            files[f"data/{ns}/{kind}/{path}.json"] = json.dumps(value, separators=(",", ":"))
    stem = next(iter(gen["world_presets"].values()))["dimensions"]["minecraft:overworld"]
    files["data/minecraft/dimension/overworld.json"] = json.dumps(stem, indent=2)
    return files


if args.pack:
    import shutil, zipfile
    files = pack_files(build(resources() / "worldgen"))
    out = Path(args.pack)
    if out.suffix.lower() == ".zip":
        out.parent.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
            for path, body in files.items():
                z.writestr(path, body)
    else:
        if (out / "pack.mcmeta").exists():
            shutil.rmtree(out)
        for path, body in files.items():
            p = out / path
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(body, encoding="utf-8")
    print(f"wrote the Ranges data pack {out} ({len(files)} files)")
    sys.exit(0)
if args.overlay_only:
    folder = Path(args.overlay_only)
    folder.mkdir(parents=True, exist_ok=True)
    for name, entries in build(resources() / "worldgen").items():
        (folder / f"{name}.json").write_text(json.dumps(entries, separators=(",", ":")), encoding="utf-8")
    sys.exit(0)
if not args.world:
    sys.exit("--world NAME is required")
world = Path(args.home) / "saves" / args.world
made = (world / "level.dat").exists() or (world / "data" / "minecraft" / "world_gen_settings.dat").exists()
if made and not args.refresh:
    sys.exit(f"{world} already exists: pass --refresh to rewrite its horizon-worldgen (only new chunks change)")
gen = build(resources() / "worldgen")
folder = world / "horizon-worldgen"
folder.mkdir(parents=True, exist_ok=True)
for name, entries in gen.items():
    (folder / f"{name}.json").write_text(json.dumps(entries, separators=(",", ":")), encoding="utf-8")
if not made:
    seed = args.seed if args.seed is not None else random.getrandbits(63) - (1 << 62)
    path = world / "data" / "minecraft" / "world_gen_settings.dat"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(world_gen_settings(seed))
    print(f"made {world} (Horizon {args.preset.title()}, seed {seed})")
else:
    print(f"refreshed {folder}")
