"""Ranges' tree library and stands (stage 3, docs/trees.md), written as data.

Run it from anywhere (python ranges/tools/trees.py); it rewrites:
- native/worldgen/feature/tree/WOOD/FORM.json: the configured trees (vanilla's formats: `minecraft:tree`,
  `minecraft:fallen_tree`, `minecraft:block_column`), ranges:tree/WOOD/FORM;
- native/worldgen/placed_feature/tree/WOOD/FORM.json: each placed with a count of candidates a chunk, which Ranges'
  rule thins (continents::ecology `tree_allows`), so every tree is placed by the land it stands on;
- native/continents/trees.rs: the tables the rule, the biomes and the far terrain read (forms, their kinds and woods,
  each biome's forms and weights, vanilla's tree features that Ranges thins).
The form names are the measure's too (tools/probe/tree_probe.rs counts forms by them).
"""
import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FEATURES = ROOT / "native" / "worldgen" / "feature" / "tree"
PLACED = ROOT / "native" / "worldgen" / "placed_feature" / "tree"
TABLES = ROOT / "native" / "continents" / "trees.rs"


# ---- blocks ------------------------------------------------------------------------------------------------------

def leaves(wood):
    if wood == "azalea":
        return {"type": "minecraft:weighted", "entries": [
            {"data": "minecraft:azalea_leaves", "weight": 3}, {"data": "minecraft:flowering_azalea_leaves", "weight": 1}]}
    return {"id": f"minecraft:{wood}_leaves", "properties": {"distance": "7", "persistent": "false", "waterlogged": "false"}}


def log(wood, stripped=False):
    w = "oak" if wood == "azalea" else wood
    return {"id": f"minecraft:{'stripped_' if stripped else ''}{w}_log", "properties": {"axis": "y"}}


def uniform(a, b):
    return {"type": "minecraft:uniform", "min_inclusive": a, "max_inclusive": b}


def size(lower=1, upper=1, limit=1):
    return {"type": "minecraft:two_layers_feature_size", "limit": limit, "lower_size": lower, "upper_size": upper}


def trunk(kind, base, a=0, b=0, **extra):
    return {"type": f"minecraft:{kind}_trunk_placer", "base_height": base, "height_rand_a": a, "height_rand_b": b, **extra}


def blob(radius, height=3, offset=0):
    return {"type": "minecraft:blob_foliage_placer", "radius": radius, "offset": offset, "height": height}


def tree(wood, trunk_placer, foliage, decorators=(), minimum=None, leaves_of=None, below="minecraft:soil_beneath_tree",
         stripped=False, roots=None, vines=True):
    t = {
        "type": "minecraft:tree",
        "below_trunk_provider": below,
        "decorators": list(decorators),
        "foliage_placer": foliage,
        "foliage_provider": leaves(leaves_of or wood),
        "ignore_vines": vines,
        "minimum_size": minimum or size(),
        "trunk_placer": trunk_placer,
        "trunk_provider": log(wood, stripped),
    }
    if roots:
        t["root_placer"] = roots
    return t


VINES = [{"type": "minecraft:trunk_vine"}, {"type": "minecraft:leave_vine", "probability": 0.25}]
BEES = lambda p: {"type": "minecraft:beehive", "probability": p}  # noqa: E731
COCOA = {"type": "minecraft:cocoa", "probability": 0.2}
PODZOL = {"type": "minecraft:alter_ground", "provider": "minecraft:podzol_beneath_tree"}
MOSS_GROUND = {"type": "minecraft:alter_ground", "provider": {"id": "minecraft:moss_block"}}
HANGING_ROOTS = {"type": "minecraft:attached_to_leaves", "block_provider": {"id": "minecraft:hanging_roots",
                 "properties": {"waterlogged": "false"}}, "directions": ["down"], "exclusion_radius_xz": 1,
                 "exclusion_radius_y": 0, "probability": 0.12, "required_empty_blocks": 1}
PALE_MOSS = {"type": "minecraft:pale_moss", "ground_probability": 0.8, "leaves_probability": 0.2, "trunk_probability": 0.5}
SHELF = {"type": "minecraft:shelf_mushroom", "probability": 0.6}


def mushrooms_on_logs(p=0.12):
    return {"type": "minecraft:attached_to_logs", "block_provider": {"type": "minecraft:weighted", "entries": [
        {"data": "minecraft:red_mushroom", "weight": 2}, {"data": "minecraft:brown_mushroom", "weight": 1}]},
        "directions": ["up"], "probability": p}


MOSS_ON_LOGS = {"type": "minecraft:attached_to_logs", "block_provider": {"id": "minecraft:moss_carpet"},
                "directions": ["up"], "probability": 0.4}


def snag(wood, base, a, b, stripped=False, decorators=()):
    """A dead standing trunk: a straight trunk under a single dead tuft (blob radius 0: one leaf block on the top),
    with what lives on dead wood."""
    return tree(wood, trunk("straight", base, a, b), blob(0, 1, 0), [*decorators], size(0, 0, 0), stripped=stripped)


def fallen(wood, low, high, decorators, stripped=False):
    return {"type": "minecraft:fallen_tree", "log_decorators": decorators, "log_length": uniform(low, high),
            "stump_decorators": [{"type": "minecraft:trunk_vine"}] if wood in ("oak", "jungle", "dark_oak") and not stripped
            else [], "trunk_provider": log(wood, stripped)}


def stump(wood, high=2):
    return {"type": "minecraft:block_column", "allowed_placement": {"type": "minecraft:matching_block_tag",
            "tag": "minecraft:air"}, "direction": "up", "prioritize_tip": False,
            "layers": [{"height": {"type": "minecraft:biased_to_bottom", "min_inclusive": 1, "max_inclusive": high},
                        "provider": log(wood)}]}


def bush(wood, radius=2, height=2, leaves_of=None):
    return tree(wood, trunk("straight", 1), {"type": "minecraft:bush_foliage_placer", "radius": radius, "offset": 1,
                "height": height}, minimum=size(0, 0, 0), leaves_of=leaves_of)


def bending(wood, base, a, bend, foliage, decorators=(), leaves_of=None, below="minecraft:soil_beneath_tree"):
    return tree(wood, trunk("bending", base, a, 0, bend_length=uniform(*bend), min_height_for_leaves=3), foliage,
                decorators, size(1, 1, 1), leaves_of=leaves_of, below=below)


def spread(radius, height, attempts):
    return {"type": "minecraft:random_spread_foliage_placer", "radius": radius, "offset": 0, "foliage_height": height,
            "leaf_placement_attempts": attempts}


def mangrove_roots(provider_wood="mangrove"):
    return {"type": "minecraft:mangrove_root_placer",
            "above_root_placement": {"above_root_placement_chance": 0.5, "above_root_provider": {"id": "minecraft:moss_carpet"}},
            "mangrove_root_placement": {"can_grow_through": "#minecraft:mangrove_roots_can_grow_through",
                                        "max_root_length": 15, "max_root_width": 8,
                                        "muddy_roots_in": ["minecraft:mud", "minecraft:muddy_mangrove_roots"],
                                        "muddy_roots_provider": {"id": "minecraft:muddy_mangrove_roots", "properties": {"axis": "y"}},
                                        "random_skew_chance": 0.2},
            "root_provider": {"id": "minecraft:mangrove_roots", "properties": {"waterlogged": "false"}},
            "trunk_offset_y": uniform(1, 3)}


def upwards(base, a, b, steps, length, p):
    return trunk("upwards_branching", base, a, b, can_grow_through="#minecraft:mangrove_logs_can_grow_through",
                 extra_branch_length=uniform(0, length), extra_branch_steps=uniform(1, steps),
                 place_branch_per_log_probability=p)


def cherry_trunk(base, a, branches, reach):
    return trunk("cherry", base, a, 0, branch_count={"type": "minecraft:weighted_list", "distribution": [
        {"data": n, "weight": 1} for n in branches]},
        branch_end_offset_from_top=uniform(-1, 0), branch_horizontal_length=uniform(*reach),
        branch_start_offset_from_top={"min_inclusive": -4, "max_inclusive": -3})


def cherry_crown(radius, height):
    return {"type": "minecraft:cherry_foliage_placer", "radius": radius, "offset": 0, "height": height,
            "corner_hole_chance": 0.25, "hanging_leaves_chance": 0.16666667, "hanging_leaves_extension_chance": 0.33333334,
            "wide_bottom_layer_hole_chance": 0.25}


DARK_CROWN = {"type": "minecraft:dark_oak_foliage_placer", "offset": 0, "radius": 0}
THREE = {"type": "minecraft:three_layers_feature_size", "upper_size": 2}


# ---- the library -------------------------------------------------------------------------------------------------
#
# (wood, form, kind, config). Kinds say where the rule lets a form grow (continents::ecology `TreeKind`):
#   shrub, young, mature, giant, snag, fallen, stump: every wood's;
#   windswept (exposed coasts and ridges), krummholz (the treeline), tallpine (bare-trunked pines in old pine woods),
#   swamp (roots in water), palm (warm beaches), thicket (leaves only, at edges), broken (pollarded or broken tops),
#   streamside (by streams), mushroom (giant mushrooms in dark old growth).

LIB = []


def add(wood, form, kind, config, sapling=None, weight=1.0, biomes=None):
    """`weight`: the form's share among its wood's forms of the kind (1 for the common ones; a rare form less);
    `biomes`: only these biomes have it (None: every biome with its wood and kind)."""
    LIB.append((wood, form, kind, config, sapling, weight, biomes))


# oak: Eulyxian p10/50/90/99 = 2 / 7 / 11 / 15
add("oak", "shrub", "shrub", bush("oak", 1, 2))
add("oak", "young", "young", tree("oak", trunk("straight", 3, 2), blob(2, 2)))
add("oak", "round", "mature", tree("oak", trunk("straight", 4, 2), blob(2, 3), [BEES(0.02)]))
add("oak", "broad", "mature", tree("oak", trunk("straight", 5, 2, 1), blob(3, 3), [BEES(0.02)], size(1, 2, 1)))
add("oak", "fancy", "mature", tree("oak", trunk("fancy", 4, 7), {"type": "minecraft:fancy_foliage_placer", "radius": 2,
    "offset": 4, "height": 4}, [BEES(0.05)], {"type": "minecraft:two_layers_feature_size", "limit": 0,
    "min_clipped_height": 4, "upper_size": 0}))
add("oak", "giant", "giant", tree("oak", trunk("giant", 9, 3, 2), blob(4, 4), [*VINES, BEES(0.3)], size(1, 2, 1),
                                  vines=False))
add("oak", "snag", "snag", snag("oak", 5, 3, 1, decorators=[{"type": "minecraft:trunk_vine"}, SHELF]))
add("oak", "fallen", "fallen", fallen("oak", 4, 8, [mushrooms_on_logs(), MOSS_ON_LOGS]))
add("oak", "stump", "stump", stump("oak"))
add("oak", "pollard", "broken", tree("oak", trunk("straight", 3, 1), blob(2, 1, 0), [{"type": "minecraft:trunk_vine"}]))
add("oak", "windswept", "windswept", bending("oak", 3, 2, (2, 3), spread(2, 2, 30)))
add("oak", "thicket", "thicket", bush("oak", 3, 2))
add("oak", "swamp", "swamp", tree("oak", trunk("straight", 4, 2), blob(3, 3), [{"type": "minecraft:leave_vine",
    "probability": 0.35}, HANGING_ROOTS], size(1, 1, 1), roots=mangrove_roots(), vines=False))
add("oak", "willow", "streamside", tree("oak", trunk("straight", 4, 2), blob(3, 2, 0),
                                       [{"type": "minecraft:leave_vine", "probability": 0.5}], vines=False))

# birch: 3 / 7 / 14 / 16
add("birch", "shrub", "shrub", bush("birch", 1, 2))
add("birch", "young", "young", tree("birch", trunk("straight", 3, 2), blob(1, 2)))
add("birch", "slim", "mature", tree("birch", trunk("straight", 5, 2), blob(2, 3), [BEES(0.01)]))
add("birch", "tall", "mature", tree("birch", trunk("straight", 9, 4, 3), blob(2, 3), [BEES(0.02)]))
add("birch", "giant", "giant", tree("birch", trunk("straight", 11, 2, 1), blob(3, 3), [BEES(0.5)], size(1, 2, 1)))
add("birch", "snag", "snag", snag("birch", 4, 4, 0, decorators=[SHELF]))
add("birch", "fallen", "fallen", fallen("birch", 4, 7, [mushrooms_on_logs(0.1), SHELF]))
add("birch", "stump", "stump", stump("birch"))
add("birch", "broken", "broken", tree("birch", trunk("straight", 4, 2), blob(1, 1, 0)))
add("birch", "windswept", "windswept", bending("birch", 3, 2, (1, 3), spread(2, 2, 25)))
add("birch", "streamside", "streamside", tree("birch", trunk("straight", 3, 2), blob(2, 2)))

# spruce: 1 / 3 / 16 / 31
add("spruce", "shrub", "shrub", bush("spruce", 1, 1))
add("spruce", "creeping", "krummholz", bush("spruce", 2, 1))
add("spruce", "young", "young", tree("spruce", trunk("straight", 2, 1), {"type": "minecraft:spruce_foliage_placer",
    "radius": 1, "offset": 0, "trunk_height": 1}, minimum=size(1, 1, 1)))
add("spruce", "cone", "mature", tree("spruce", trunk("straight", 5, 3, 1), {"type": "minecraft:spruce_foliage_placer",
    "radius": uniform(2, 3), "offset": uniform(0, 2), "trunk_height": uniform(1, 2)}, minimum=size(1, 2, 2)))
add("spruce", "pine", "mature", tree("spruce", trunk("straight", 7, 4), {"type": "minecraft:pine_foliage_placer",
    "radius": 1, "offset": 1, "height": uniform(3, 4)}, minimum=size(1, 2, 2)))
add("spruce", "bare_pine", "tallpine", tree("spruce", trunk("straight", 14, 4, 2), {"type": "minecraft:pine_foliage_placer",
    "radius": 1, "offset": 1, "height": uniform(2, 4)}, minimum=size(1, 2, 2)))
add("spruce", "giant", "giant", tree("spruce", trunk("giant", 15, 4, 10), {"type": "minecraft:mega_pine_foliage_placer",
    "radius": 0, "offset": 0, "crown_height": uniform(10, 16)}, [PODZOL], size(1, 2, 1), vines=False))
add("spruce", "snag", "snag", snag("spruce", 6, 6, 2, decorators=[SHELF]))
add("spruce", "fallen", "fallen", fallen("spruce", 5, 9, [MOSS_ON_LOGS, mushrooms_on_logs(0.08)]))
add("spruce", "stump", "stump", stump("spruce"))
add("spruce", "windswept", "windswept", bending("spruce", 3, 2, (1, 2), {"type": "minecraft:spruce_foliage_placer",
    "radius": 1, "offset": 0, "trunk_height": 1}))
add("spruce", "stunted", "krummholz", tree("spruce", trunk("straight", 2, 2), {"type": "minecraft:pine_foliage_placer",
    "radius": 1, "offset": 0, "height": uniform(2, 3)}, minimum=size(0, 1, 1)))

# dark oak: 3 / 8 / 12 / 17
add("dark_oak", "shrub", "shrub", bush("dark_oak", 1, 2))
add("dark_oak", "young", "young", tree("dark_oak", trunk("straight", 3, 1), blob(2, 2)))
add("dark_oak", "low", "mature", tree("dark_oak", trunk("dark_oak", 5, 2, 1), DARK_CROWN, minimum=THREE))
add("dark_oak", "high", "mature", tree("dark_oak", trunk("dark_oak", 7, 2, 2), DARK_CROWN, [BEES(0.01)], THREE))
add("dark_oak", "giant", "giant", tree("dark_oak", trunk("dark_oak", 11, 3, 2), DARK_CROWN, [*VINES, MOSS_GROUND], THREE,
                                       vines=False))
add("dark_oak", "snag", "snag", snag("dark_oak", 4, 3, 1, decorators=[{"type": "minecraft:trunk_vine"}, SHELF]))
add("dark_oak", "fallen", "fallen", fallen("dark_oak", 4, 7, [MOSS_ON_LOGS, mushrooms_on_logs(0.2)]))
add("dark_oak", "stump", "stump", stump("dark_oak"))

# jungle: 3 / 8 / 25 / 40
add("jungle", "bush", "shrub", bush("jungle", 2, 2))
add("jungle", "young", "young", tree("jungle", trunk("straight", 4, 3), blob(2, 3), [COCOA]))
add("jungle", "tree", "mature", tree("jungle", trunk("straight", 5, 8), blob(2, 3), [COCOA, *VINES], vines=False))
add("jungle", "tall", "mature", tree("jungle", trunk("mega_jungle", 10, 2, 12), {"type": "minecraft:jungle_foliage_placer",
    "radius": 2, "offset": 0, "height": 2}, VINES, size(1, 2, 1), vines=False))
add("jungle", "giant", "giant", tree("jungle", trunk("mega_jungle", 22, 6, 10), {"type": "minecraft:jungle_foliage_placer",
    "radius": 3, "offset": 0, "height": 3}, [*VINES, COCOA], size(1, 2, 1), vines=False))
add("jungle", "snag", "snag", snag("jungle", 6, 6, 2, decorators=VINES[:1]))
add("jungle", "fallen", "fallen", fallen("jungle", 5, 9, [MOSS_ON_LOGS, mushrooms_on_logs(0.1)]))
add("jungle", "stump", "stump", stump("jungle"))
add("jungle", "palm", "palm", bending("jungle", 5, 3, (1, 2), {"type": "minecraft:acacia_foliage_placer", "radius": 2,
    "offset": 0}, [COCOA], below={"id": "minecraft:sand"}), sapling="sand")

# acacia: 1 / 4 / 12 / 23
add("acacia", "shrub", "shrub", bush("acacia", 1, 1))
add("acacia", "young", "young", tree("acacia", trunk("forking", 2, 1, 1), {"type": "minecraft:acacia_foliage_placer",
    "radius": 1, "offset": 0}))
add("acacia", "fork", "mature", tree("acacia", trunk("forking", 5, 2, 2), {"type": "minecraft:acacia_foliage_placer",
    "radius": 2, "offset": 0}, minimum=size(1, 2, 1)))
add("acacia", "parasol", "mature", tree("acacia", trunk("forking", 7, 2, 2), {"type": "minecraft:acacia_foliage_placer",
    "radius": 3, "offset": 0}, minimum=size(1, 2, 1)))
add("acacia", "giant", "giant", tree("acacia", upwards(9, 4, 6, 3, 2, 0.35), {"type": "minecraft:acacia_foliage_placer",
    "radius": 3, "offset": 0}, [BEES(0.05)], size(1, 2, 2)))
add("acacia", "snag", "snag", snag("acacia", 3, 3, 0, stripped=True))
add("acacia", "fallen", "fallen", fallen("acacia", 3, 6, []))
add("acacia", "stump", "stump", stump("acacia"))
add("acacia", "windswept", "windswept", bending("acacia", 3, 2, (2, 3), {"type": "minecraft:acacia_foliage_placer",
    "radius": 2, "offset": 0}))

# cherry: 7 / 14 / 19 / 22
add("cherry", "shrub", "shrub", tree("cherry", cherry_trunk(4, 1, [1], (2, 3)), cherry_crown(2, 3)))
add("cherry", "young", "young", tree("cherry", cherry_trunk(8, 2, [1, 2], (2, 3)), cherry_crown(3, 4)))
add("cherry", "tree", "mature", tree("cherry", cherry_trunk(11, 3, [1, 2, 3], (2, 4)), cherry_crown(4, 5)))
add("cherry", "tall", "mature", tree("cherry", cherry_trunk(14, 3, [2, 3], (2, 4)), cherry_crown(4, 5), [BEES(0.05)]))
add("cherry", "giant", "giant", tree("cherry", cherry_trunk(16, 4, [3], (3, 5)), cherry_crown(5, 5), [BEES(0.3)],
                                     size(1, 2, 2)))
add("cherry", "fallen", "fallen", fallen("cherry", 3, 6, [MOSS_ON_LOGS]))
add("cherry", "stump", "stump", stump("cherry"))

# mangrove: 2 / 21 / 35 / 48
add("mangrove", "shrub", "shrub", tree("mangrove", trunk("straight", 1), {"type": "minecraft:bush_foliage_placer",
    "radius": 2, "offset": 1, "height": 2}, minimum=size(0, 0, 0), roots=mangrove_roots()))
add("mangrove", "young", "young", tree("mangrove", upwards(3, 2, 2, 2, 1, 0.3), spread(2, 2, 40),
    [{"type": "minecraft:leave_vine", "probability": 0.1}], size(1, 1, 1), roots=mangrove_roots()))
add("mangrove", "tree", "mature", tree("mangrove", upwards(14, 4, 6, 4, 1, 0.5), spread(3, 2, 70),
    [{"type": "minecraft:leave_vine", "probability": 0.125}, BEES(0.01)], size(2, 2, 2), roots=mangrove_roots()))
add("mangrove", "giant", "giant", tree("mangrove", upwards(22, 8, 12, 5, 2, 0.5), spread(4, 3, 110),
    [{"type": "minecraft:leave_vine", "probability": 0.2}, HANGING_ROOTS], size(2, 2, 2), roots=mangrove_roots()))
add("mangrove", "snag", "snag", snag("mangrove", 6, 6, 3))
add("mangrove", "fallen", "fallen", fallen("mangrove", 4, 8, [MOSS_ON_LOGS]))

# pale oak: 6 / 8 / 10 / 16
add("pale_oak", "young", "young", tree("pale_oak", trunk("straight", 4, 2), blob(2, 3), [PALE_MOSS]))
add("pale_oak", "tree", "mature", tree("pale_oak", trunk("dark_oak", 6, 2, 1), DARK_CROWN, [PALE_MOSS], THREE))
add("pale_oak", "giant", "giant", tree("pale_oak", trunk("dark_oak", 10, 3, 2), DARK_CROWN,
    [PALE_MOSS, {"type": "minecraft:pale_hanging_moss", "probability": 0.5}] if False else [PALE_MOSS], THREE))
add("pale_oak", "snag", "snag", snag("pale_oak", 5, 3, 1, decorators=[PALE_MOSS]))
add("pale_oak", "fallen", "fallen", fallen("pale_oak", 4, 7, [MOSS_ON_LOGS]))
add("pale_oak", "stump", "stump", stump("pale_oak"))

# azalea: 1 / 3 / 5 / 18
add("azalea", "bush", "shrub", bush("azalea", 2, 2), sapling="azalea")
add("azalea", "tree", "streamside", bending("azalea", 3, 2, (1, 2), spread(3, 2, 50), [HANGING_ROOTS],
    below={"id": "minecraft:rooted_dirt"}), sapling="azalea")
add("azalea", "old", "giant", bending("azalea", 9, 4, (2, 3), spread(4, 3, 90), [HANGING_ROOTS, {"type": "minecraft:trunk_vine"}],
    below={"id": "minecraft:rooted_dirt"}), sapling="azalea")

# ---- species (after playtest 5): real trees' shapes, built in vanilla blocks by Ranges' own code -----------------
#
# Each is a landmark (kind `landmark`): one candidate a chunk, of which the rule keeps a patch of chunks in a cell of
# CELL blocks (continents::ecology `landmark_allows`; `PATCH` below), and there only where the habitat suits it; so
# tens to a square kilometre of its biomes, in groves, rows and scatters. The configured feature is a no_op: continents::species builds the tree where the rule keeps
# it (hooks/feature_terrain.rs), at the best spot in that chunk where it finds footing (ranges_terrain `species_plan`).
# (name, wood, biomes, habitat, cell, water depth it may stand in (the builder's own check), far shape)
#   habitats: open (lone, out of the groves), grove, old (old growth), wet (by water, in the swamps), exposed (the coast:
#   sea cliffs and headlands within about 100 blocks of the sea, below y 120), any.
HABITATS = ["open", "grove", "old", "wet", "exposed", "any"]
SAVANNAS = ["minecraft:savanna", "minecraft:savanna_plateau", "minecraft:windswept_savanna"]
JUNGLES = ["minecraft:jungle", "minecraft:sparse_jungle", "minecraft:bamboo_jungle"]
SPECIES = [
    ("baobab", "acacia", ["minecraft:savanna", "minecraft:savanna_plateau"], "open", 288, 0,
     ("minecraft:acacia_log", "minecraft:acacia_leaves", 12, 4, 4)),
    ("umbrella_thorn", "acacia", SAVANNAS, "open", 256, 0, ("minecraft:acacia_log", "minecraft:acacia_leaves", 8, 2, 6)),
    ("kapok", "jungle", JUNGLES, "grove", 192, 0, ("minecraft:jungle_log", "minecraft:jungle_leaves", 38, 8, 6)),
    # (in the grove: the jungle is grove nearly throughout now, so in the open it would almost never stand)
    ("banyan", "jungle", ["minecraft:jungle", "minecraft:sparse_jungle"], "grove", 288, 0,
     ("minecraft:jungle_log", "minecraft:jungle_leaves", 11, 3, 7)),
    ("bald_cypress", "spruce", ["minecraft:swamp"], "wet", 192, 3, ("minecraft:spruce_log", "minecraft:jungle_leaves", 21, 3, 3)),
    ("weeping_willow", "oak", ["minecraft:swamp", "ranges:riverwood", "minecraft:forest"], "wet", 256, 0,
     ("minecraft:oak_log", "minecraft:oak_leaves", 8, 2, 6)),
    ("red_mangrove", "mangrove", ["minecraft:mangrove_swamp"], "any", 256, 3,
     ("minecraft:mangrove_log", "minecraft:mangrove_leaves", 11, 2, 5)),
    ("english_oak", "oak", ["minecraft:plains", "minecraft:sunflower_plains", "minecraft:meadow"], "open", 288, 0,
     ("minecraft:oak_log", "minecraft:oak_leaves", 8, 2, 7)),
    ("lombardy_poplar", "oak", ["minecraft:plains", "minecraft:sunflower_plains", "minecraft:meadow", "ranges:riverwood"],
     "wet", 288, 0, ("minecraft:oak_log", "minecraft:birch_leaves", 14, 4, 1)),
    ("beech", "pale_oak", ["minecraft:forest", "minecraft:flower_forest", "minecraft:dappled_forest"], "grove", 192, 0,
     ("minecraft:pale_oak_log", "minecraft:oak_leaves", 11, 2, 6)),
    ("paper_birch", "birch", ["minecraft:birch_forest", "minecraft:old_growth_birch_forest"], "grove", 192, 0,
     ("minecraft:birch_log", "minecraft:birch_leaves", 11, 4, 3)),
    ("yew", "dark_oak", ["minecraft:dark_forest"], "old", 160, 0, ("minecraft:dark_oak_log", "minecraft:spruce_leaves", 8, 2, 6)),
    ("sequoia", "spruce", ["minecraft:old_growth_spruce_taiga", "minecraft:old_growth_pine_taiga"], "grove", 256, 0,
     ("minecraft:mangrove_log", "minecraft:spruce_leaves", 48, 12, 5)),
    ("scots_pine", "spruce", ["minecraft:taiga", "minecraft:snowy_taiga", "minecraft:old_growth_pine_taiga"], "open", 256, 0,
     ("minecraft:spruce_log", "minecraft:spruce_leaves", 16, 4, 3)),
    ("monterey_cypress", "spruce", ["minecraft:stony_shore", "minecraft:beach", "minecraft:windswept_hills",
                                    "minecraft:windswept_gravelly_hills"], "exposed", 128, 0,
     ("minecraft:spruce_log", "minecraft:spruce_leaves", 8, 2, 6)),
    ("bristlecone", "spruce", ["minecraft:wooded_badlands", "minecraft:badlands", "minecraft:eroded_badlands",
                               "minecraft:windswept_gravelly_hills"], "any", 288, 0,
     ("minecraft:spruce_log", "minecraft:spruce_leaves", 7, 2, 4)),
    ("joshua", "jungle", ["minecraft:desert"], "any", 256, 0, ("minecraft:spruce_log", "minecraft:jungle_leaves", 7, 2, 3)),
    ("weeping_cherry", "cherry", ["minecraft:cherry_grove"], "open", 160, 0,
     ("minecraft:cherry_log", "minecraft:cherry_leaves", 6, 2, 5)),
]
# Patches (after James's playtest of the species: "I basically only saw them when teleporting to them"): a species
# now grows in a patch about its cell's chosen chunk, the chunks within RADIUS of it (0: that chunk; 1: 3x3; 2: 5x5
# less its corners), the chosen chunk by its habitat's chance and each other by FILL of that; and up to PER trees
# in a chunk, SPACING apart (a grove). (radius, fill, trees a chunk, spacing): groves of several (sequoia, bald
# cypress, mangrove, paper birch, beech), rows repeated (poplar: each tree is a row), loose scatters (baobab,
# umbrella thorn, Joshua tree, bristlecone, Scots pine, willow along the streams), emergents repeated through the
# jungle (kapok); the giants (sequoia, kapok, baobab) kept the rarest for their size.
PATCH = {
    "baobab": (2, 0.08, 1, 0), "umbrella_thorn": (2, 0.15, 1, 0), "kapok": (1, 0.2, 1, 0), "banyan": (1, 0.3, 1, 0),
    "bald_cypress": (1, 0.3, 2, 8), "weeping_willow": (2, 0.2, 1, 0), "red_mangrove": (1, 0.3, 2, 6),
    "english_oak": (1, 0.3, 1, 0), "lombardy_poplar": (1, 0.35, 1, 0), "beech": (1, 0.35, 2, 12),
    "paper_birch": (1, 0.3, 2, 7), "yew": (1, 0.3, 1, 0), "sequoia": (1, 0.3, 2, 12), "scots_pine": (2, 0.15, 1, 0),
    "monterey_cypress": (1, 0.5, 1, 0), "bristlecone": (2, 0.15, 1, 0), "joshua": (2, 0.15, 1, 0),
    "weeping_cherry": (1, 0.3, 1, 0),
}
LANDMARK = {}  # placed name: (habitat index, cell, water depth, far shape, patch)
for name, wood, biomes, habitat, cell, depth, far in SPECIES:
    add(wood, name, "landmark", {"type": "minecraft:no_op"}, biomes=set(biomes))
    LANDMARK[f"ranges:tree/{wood}/{name}"] = (HABITATS.index(habitat), cell, depth, far, PATCH[name])

# giant mushrooms (dark old growth): vanilla's own, placed by the rule
MUSHROOMS = ["huge_red_mushroom", "huge_brown_mushroom"]

# Candidates a chunk for each form of a kind (the rule keeps a share).
COUNT = {"shrub": 6, "young": 4, "mature": 6, "giant": 2, "snag": 3, "fallen": 4, "stump": 3, "windswept": 4,
         "krummholz": 6, "tallpine": 3, "swamp": 4, "palm": 3, "thicket": 3, "broken": 2, "streamside": 4, "mushroom": 2, "landmark": 1}

# ---- biomes ------------------------------------------------------------------------------------------------------
#
# Each palette biome: the grove bias (how wooded its land is: continents::ecology `grove`), its woods and their
# weights, and the extra kinds it has beside the common ones. Vanilla's own trees (`STOCK`) stay, inside the groves.

COMMON = {"shrub", "young", "mature", "giant", "snag", "fallen", "stump", "broken", "windswept", "landmark"}
BIOMES = {
    "minecraft:plains": (-0.35, {"oak": 1.0, "birch": 0.2}, {"thicket"}),
    "minecraft:sunflower_plains": (-0.4, {"oak": 1.0}, {"thicket"}),
    "minecraft:forest": (0.12, {"oak": 1.0, "birch": 0.5}, {"thicket", "streamside"}),
    "minecraft:flower_forest": (0.0, {"oak": 1.0, "birch": 0.6, "azalea": 0.4}, {"thicket"}),
    "minecraft:birch_forest": (0.1, {"birch": 1.0, "oak": 0.15}, {"streamside"}),
    "minecraft:old_growth_birch_forest": (0.2, {"birch": 1.0}, set()),
    # (the jungle and the dark woods: their canopy is the point, so they are grove nearly throughout, as in vanilla;
    # after James's playtest: "jungle and dark forests where the tree cover is a lot of the gimic")
    "minecraft:dark_forest": (0.75, {"dark_oak": 1.0, "oak": 0.3, "birch": 0.1}, {"mushroom"}),
    "minecraft:dappled_forest": (0.1, {"oak": 0.6, "birch": 0.6}, {"thicket"}),
    "minecraft:pale_garden": (0.45, {"pale_oak": 1.0, "dark_oak": 0.15}, set()),
    "minecraft:meadow": (-0.45, {"oak": 0.6, "birch": 0.5, "spruce": 0.3}, set()),
    "minecraft:cherry_grove": (-0.05, {"cherry": 1.0, "birch": 0.1}, set()),
    "minecraft:swamp": (0.1, {"oak": 1.0}, {"swamp", "streamside"}),
    "minecraft:mangrove_swamp": (0.12, {"mangrove": 1.0}, {"palm"}),
    "minecraft:beach": (-0.6, {"jungle": 1.0, "oak": 0.4}, {"palm", "windswept"}),
    "minecraft:snowy_beach": (-0.6, {"spruce": 1.0}, {"windswept"}),
    "minecraft:stony_shore": (-0.6, {"spruce": 0.7, "oak": 0.5}, {"windswept"}),
    "minecraft:taiga": (0.05, {"spruce": 1.0, "birch": 0.1}, {"tallpine", "krummholz"}),
    "minecraft:old_growth_pine_taiga": (0.05, {"spruce": 1.0}, {"tallpine"}),
    "minecraft:old_growth_spruce_taiga": (0.07, {"spruce": 1.0}, {"tallpine"}),
    "minecraft:snowy_taiga": (0.0, {"spruce": 1.0}, {"krummholz"}),
    "minecraft:snowy_plains": (-0.45, {"spruce": 0.5}, {"krummholz"}),
    "minecraft:grove": (-0.05, {"spruce": 1.0}, {"krummholz", "windswept"}),
    "minecraft:snowy_slopes": (-0.7, {"spruce": 0.6}, {"krummholz"}),
    "minecraft:stony_peaks": (-0.8, {"spruce": 0.3}, {"krummholz"}),
    "minecraft:windswept_hills": (-0.2, {"spruce": 1.0, "oak": 0.6}, {"windswept", "krummholz"}),
    "minecraft:windswept_gravelly_hills": (-0.35, {"spruce": 0.6, "oak": 0.3}, {"windswept", "krummholz"}),
    "minecraft:windswept_forest": (0.0, {"spruce": 1.0, "oak": 0.5}, {"windswept", "krummholz"}),
    "minecraft:savanna": (-0.25, {"acacia": 1.0, "oak": 0.2}, {"palm"}),
    "minecraft:savanna_plateau": (-0.2, {"acacia": 1.0}, set()),
    "minecraft:windswept_savanna": (-0.3, {"acacia": 1.0}, {"windswept"}),
    "minecraft:wooded_badlands": (-0.2, {"oak": 0.6, "acacia": 0.3}, set()),
    "minecraft:jungle": (0.8, {"jungle": 1.0, "oak": 0.2}, {"palm"}),
    "minecraft:sparse_jungle": (-0.08, {"jungle": 1.0, "oak": 0.3}, {"palm"}),
    "minecraft:bamboo_jungle": (0.5, {"jungle": 1.0}, {"palm"}),
    # (bare but for a species: no grove, no wood of their own)
    "minecraft:desert": (-1.0, {}, set()),
    "minecraft:badlands": (-1.0, {}, set()),
    "minecraft:eroded_badlands": (-1.0, {}, set()),
    "ranges:riverwood": (0.15, {"oak": 0.8, "birch": 0.6, "dark_oak": 0.2, "azalea": 0.5, "spruce": 0.1}, {"streamside"}),
}
# Biomes with no trees of Ranges' own (and none of vanilla's to thin): water, sand, ice, rock, mushroom islands.
BARE = ["minecraft:river", "minecraft:frozen_river", "minecraft:mushroom_fields", "minecraft:ice_spikes",
        "minecraft:frozen_peaks", "minecraft:jagged_peaks"]

# Vanilla's tree features in the palette's biomes (its vegetal step's features that place a tree or a fallen tree):
# in a Continents world each is copied as ranges:stock/NAME and placed only in the groves.
STOCK = ["bamboo_vegetation", "birch_tall", "dark_forest_vegetation", "pale_garden_vegetation", "trees_badlands",
         "trees_birch", "trees_birch_and_oak_leaf_litter", "trees_cherry", "trees_dappled_forest",
         "trees_flower_forest", "trees_grove", "trees_jungle", "trees_mangrove", "trees_meadow",
         "trees_old_growth_pine_taiga", "trees_old_growth_spruce_taiga", "trees_plains", "trees_savanna",
         "trees_snowy", "trees_sparse_jungle", "trees_swamp", "trees_taiga", "trees_water",
         "trees_windswept_forest", "trees_windswept_hills", "trees_windswept_savanna"]

SAPLING = {"oak": "oak_sapling", "birch": "birch_sapling", "spruce": "spruce_sapling", "dark_oak": "dark_oak_sapling",
           "jungle": "jungle_sapling", "acacia": "acacia_sapling", "cherry": "cherry_sapling",
           "mangrove": "mangrove_propagule", "pale_oak": "pale_oak_sapling", "azalea": "azalea"}


def placed(feature, kind, sapling, depth=0):
    if kind == "landmark":
        return {"feature": feature, "placement": [{"type": "minecraft:count", "count": COUNT[kind]},
                {"type": "minecraft:in_square"}, {"type": "minecraft:heightmap", "heightmap": "OCEAN_FLOOR"},
                {"type": "minecraft:biome"}]}
    mods = [{"type": "minecraft:count", "count": COUNT[kind]}, {"type": "minecraft:in_square"},
            {"type": "minecraft:surface_water_depth_filter", "max_water_depth": 2 if kind == "swamp" else 0},
            {"type": "minecraft:heightmap", "heightmap": "OCEAN_FLOOR"}, {"type": "minecraft:biome"}]
    if sapling == "sand":
        mods.append({"type": "minecraft:block_predicate_filter", "predicate": {"type": "minecraft:matching_blocks",
                     "offset": [0, -1, 0], "blocks": ["minecraft:sand"]}})
    elif kind == "windswept":
        # wind-cut trees hold on where the coast and ridges are sand, gravel, thin soil or bare rock
        mods.append({"type": "minecraft:block_predicate_filter", "predicate": {"type": "minecraft:any_of", "predicates": [
            {"type": "minecraft:would_survive", "state": f"minecraft:{sapling}"},
            {"type": "minecraft:matching_blocks", "offset": [0, -1, 0],
             "blocks": ["minecraft:sand", "minecraft:gravel", "minecraft:coarse_dirt", "minecraft:stone",
                        "minecraft:sandstone", "minecraft:andesite", "minecraft:diorite", "minecraft:granite",
                        "minecraft:tuff", "minecraft:calcite", "minecraft:cobblestone", "minecraft:mossy_cobblestone",
                        "minecraft:red_sand", "minecraft:terracotta", "minecraft:snow_block"]}]}})
    elif kind != "swamp":
        mods.append({"type": "minecraft:block_predicate_filter", "predicate": {"type": "minecraft:would_survive",
                     "state": f"minecraft:{sapling}"}})
    return {"feature": feature, "placement": mods}


def main():
    for d in (FEATURES, PLACED):
        if d.exists():
            shutil.rmtree(d)
    forms = []  # (placed name, kind, wood)
    weights = {}  # placed name: (weight, biomes)
    for wood, form, kind, config, sapling, weight, only in LIB:
        name = f"tree/{wood}/{form}"
        sapling = sapling or SAPLING[wood]
        if sapling == "azalea":
            sapling = "azalea"
        for path, body in ((FEATURES / wood / f"{form}.json", config),
                           (PLACED / wood / f"{form}.json", placed(f"ranges:{name}", kind, sapling,
                                                                   LANDMARK.get(f"ranges:{name}", (0, 0, 0))[2]))):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(body, indent=2) + "\n")
        forms.append((f"ranges:{name}", kind, wood))
        weights[f"ranges:{name}"] = (weight, only)
    for m in MUSHROOMS:
        path = PLACED / "mushroom" / f"{m.split('_')[1]}.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        body = placed(f"minecraft:{m}", "mushroom", "dark_oak_sapling")
        body["placement"][-1] = {"type": "minecraft:block_predicate_filter", "predicate": {"type": "minecraft:would_survive",
                                 "state": "minecraft:brown_mushroom"}} if False else body["placement"][-1]
        path.write_text(json.dumps(body, indent=2) + "\n")
        forms.append((f"ranges:tree/mushroom/{m.split('_')[1]}", "mushroom", "mushroom"))
    # each biome's forms and their weights: the wood's weight, shared among that wood's forms of a kind that the
    # biome has, by each form's own weight
    def has(biome, name):
        only = weights.get(name, (1.0, None))[1]
        return only is None or biome in only
    for name, (_, only) in weights.items():
        assert only is None or all(b in BIOMES for b in only), (name, only)
    rows = []
    for biome, (bias, woods, extra) in BIOMES.items():
        kinds = COMMON | extra
        entries = []
        for i, (name, kind, wood) in enumerate(forms):
            if kind not in kinds or not has(biome, name):
                continue
            if kind == "landmark":
                entries.append((i, 1.0))
                continue
            w = woods.get(wood, 1.0 if wood == "mushroom" else 0.0)
            if w <= 0:
                continue
            share = sum(weights.get(n, (1.0, None))[0] for (n, k, wd) in forms
                        if k == kind and wd == wood and has(biome, n))
            entries.append((i, w * weights.get(name, (1.0, None))[0] / share))
        rows.append((biome, bias, entries))
    woods = sorted({w for _, _, w in forms})
    kinds = sorted(COUNT)
    out = ["//! Ranges' tree library and stands, as tables (docs/trees.md). Written by tools/trees.py: change that, not this.",
           "",
           "/// What a form is, which says where the rule lets it grow (ecology::tree_chance).",
           "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
           "pub enum Kind {"]
    out += [f"    {k.title()}," for k in kinds]
    out += ["}", "", "/// The woods (and giant mushrooms), by their leaves.",
            f"pub const WOODS: [&str; {len(woods)}] = [{', '.join(json.dumps(w) for w in woods)}];", "",
            "/// Each form: its placed feature, its kind, its wood (an index into WOODS), its candidates a chunk.",
            "pub const FORMS: &[(&str, Kind, u8, u8)] = &["]
    out += [f"    ({json.dumps(n)}, Kind::{k.title()}, {woods.index(w)}, {COUNT[k]})," for n, k, w in forms]
    out += ["];", "",
            "/// Each biome's grove bias and forms (an index into FORMS, the weight there).",
            "pub const BIOMES: &[(&str, f32, &[(u16, f32)])] = &["]
    for biome, bias, entries in rows:
        body = ", ".join(f"({i}, {w:.4})" for i, w in entries)
        out.append(f"    ({json.dumps(biome)}, {bias:.2}, &[{body}]),")
    out += ["];", "",
            "/// Each form as the far terrain draws it (as its own `lod::vegetation` reads vanilla's trees): log, leaves,",
            "/// height, height variation, crown radius. A radius of 0 is not drawn (fallen logs, stumps, mushrooms).",
            "pub const FAR: &[(&str, &str, u8, u8, u8)] = &["]
    configs = {f"ranges:tree/{w}/{f}": c for w, f, _, c, *_ in LIB}
    for n, _, _ in forms:
        if n in LANDMARK:
            f = LANDMARK[n][3]
            out.append(f"    ({json.dumps(f[0])}, {json.dumps(f[1])}, {f[2]}, {f[3]}, {f[4]}),")
            continue
        out.append("    " + far_shape(configs.get(n)) + ",")
    out += ["];", "", "/// The species (landmarks, continents::species): their form (an index into FORMS), habitat (0 open, 1 grove,",
            "/// 2 old growth, 3 wet, 4 exposed, 5 any), cell (blocks: one patch a cell), and patch: its radius (chunks about",
            "/// the cell's chosen chunk), the share of the patch's other chunks kept, trees a chunk, and their spacing (blocks).",
            "pub const LANDMARKS: &[(u16, u8, u16, u8, f32, u8, u8)] = &["]
    out += [f"    ({i}, {LANDMARK[n][0]}, {LANDMARK[n][1]}, {LANDMARK[n][4][0]}, {LANDMARK[n][4][1]}, {LANDMARK[n][4][2]}, {LANDMARK[n][4][3]})," for i, (n, _, _) in enumerate(forms) if n in LANDMARK]
    out += ["];", "", "/// Vanilla's tree features (placed) that Ranges places only in the groves, as ranges:stock/NAME.",
            "pub const STOCK: &[&str] = &["]
    out += [f"    \"minecraft:{s}\"," for s in STOCK]
    out += ["];", ""]
    TABLES.write_text("\n".join(out))
    print(f"{len(LIB)} trees ({len(forms)} placed forms with the mushrooms), {len(rows)} biomes, {len(STOCK)} stock features")


def far_shape(c):
    """A form's far shape (log, leaves, height, variation, radius), as the far terrain reads a tree feature."""
    def mean(v):
        if isinstance(v, (int, float)):
            return v
        if isinstance(v, dict) and "min_inclusive" in v:
            return (v["min_inclusive"] + v["max_inclusive"]) / 2
        return 0
    def state(p):
        if "entries" in p:
            p = p["entries"][0]["data"]
        return p if isinstance(p, str) else p["id"]
    if not c or c.get("type") != "minecraft:tree":
        return '("", "", 0, 0, 0)'
    t, f = c["trunk_placer"], c["foliage_placer"]
    radius = max(1, min(6, round(mean(f.get("radius", 2)))))
    return (f'({json.dumps(state(c["trunk_provider"]))}, {json.dumps(state(c["foliage_provider"]))}, {t["base_height"]}, '
            f'{t.get("height_rand_a", 0) + t.get("height_rand_b", 0)}, {radius})')


if __name__ == "__main__":
    main()
