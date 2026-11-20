"""Ranges' plant library (stage 4, docs/plants.md): vanilla plants laid in drifts and communities by the land.

Writes, from the tables below:
- native/worldgen/feature/plant/NAME.json: a configured feature where vanilla has none to reuse (moss carpet, a single
  flower, seagrass in a stream...);
- native/worldgen/placed_feature/plant/NAME.json: each plant as a *patch*: a few patch centres a chunk (`count` or
  `rarity_filter`), the `biome` filter (where Ranges' rule decides from the land at the centre: continents::ecology
  `plant_chance`), then many tries scattered about the centre (`count` + `offset`), each kept only where the plant can
  stand. One kept centre is one drift: a single species, so flowers come in drifts rather than sprinkled;
- native/continents/plants.rs: the tables the rule and the biomes read (plants, their communities, each biome's
  palette).

Change this script, not its output. Run it from anywhere: python tools/plants.py
"""
import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FEATURES = ROOT / "native" / "worldgen" / "feature" / "plant"
PLACED = ROOT / "native" / "worldgen" / "placed_feature" / "plant"
TABLES = ROOT / "native" / "continents" / "plants.rs"


def block(name, **props):
    return {"id": f"minecraft:{name}", "properties": props} if props else {"id": f"minecraft:{name}"}


def simple(state):
    return {"type": "minecraft:simple_block", "to_place": state}


AIR = {"type": "minecraft:matching_block_tag", "tag": "minecraft:air"}


def survives(name):
    return {"type": "minecraft:would_survive", "state": f"minecraft:{name}"}


def by_water(offset_y=-1):
    return {"type": "minecraft:any_of", "predicates": [
        {"type": "minecraft:matching_fluids", "fluids": ["minecraft:water", "minecraft:flowing_water"],
         "offset": [dx, offset_y, dz]} for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))]}


def tri(r):
    return {"type": "minecraft:trapezoid", "max": r, "min": -r, "plateau": 0}


# ---- the plants ---------------------------------------------------------------------------------------------------
# (name, feature (a vanilla configured feature's name, or a feature written here), community, centres a chunk,
#  tries a centre, spread, survival check (a block name, or a predicate), heightmap)
#
# Communities (continents::ecology `plant_chance` says where each grows):
#   grass     the sward of open and lightly wooded ground
#   meadow    flowers in single-species drifts on sunny open ground; mixed meadows where drifts overlap
#   edge      tall plants at the edges of woods and in rough open ground
#   shade     under canopy and in shaded hollows: ferns, mushrooms, moss, leaf litter, berries
#   water     in and beside streams and pools (more by larger water)
#   cliff     on rock faces and under overhangs
#   dry       the dry grasses of savanna and badlands: open, sunny ground
#   arid      dry, sun-facing and desert ground
#   rare      pumpkins, melons
PLANTS = []


def plant(name, feature, community, centres, tries=32, spread=6, check=None, heightmap="MOTION_BLOCKING_NO_LEAVES",
          inline=None):
    PLANTS.append(dict(name=name, feature=feature, community=community, centres=centres, tries=tries, spread=spread,
                       check=check, heightmap=heightmap, inline=inline))


# the sward
plant("short_grass", "minecraft:grass", "grass", 17, 48, 7, "short_grass")
plant("taiga_grass", "minecraft:taiga_grass", "grass", 10, 40, 6, "fern")
plant("jungle_grass", "minecraft:grass_jungle", "grass", 7, 40, 6, "short_grass")
plant("dry_grass", "minecraft:dry_grass", "dry", 9, 40, 6, "short_dry_grass")
# flowers, one species a drift
for f in ["dandelion", "poppy", "cornflower", "oxeye_daisy", "azure_bluet", "allium", "red_tulip", "orange_tulip",
          "white_tulip", "pink_tulip", "blue_orchid", "lily_of_the_valley"]:
    plant(f, None, "shade" if f == "lily_of_the_valley" else "meadow", 7, 40, 4, f, inline=simple(block(f)))
plant("wildflowers", "minecraft:wildflower", "meadow", 4, 48, 5, "wildflowers")
plant("pink_petals", "minecraft:flower_cherry", "meadow", 4, 48, 5, "pink_petals")
# tall plants at wood edges and in rough ground
plant("tall_grass", "minecraft:tall_grass", "grass", 14, 32, 6, "tall_grass")
plant("large_fern", "minecraft:large_fern", "shade", 0.7, 20, 5, "large_fern")
for f in ["lilac", "rose_bush", "peony"]:
    plant(f, None, "edge", 0.6, 12, 4, f, inline=simple(block(f, half="lower")))
plant("sunflower", "minecraft:sunflower", "meadow", 0.6, 16, 4, "sunflower")
plant("bush", "minecraft:bush", "edge", 0.5, 10, 4, "bush")
# shade
plant("fern", None, "shade", 5, 24, 5, "fern", inline=simple(block("fern")))
plant("brown_mushroom", "minecraft:brown_mushroom", "shade", 0.4, 12, 4, "brown_mushroom")
plant("red_mushroom", "minecraft:red_mushroom", "shade", 0.2, 10, 4, "red_mushroom")
plant("moss_carpet", None, "shade", 1.5, 32, 4, "moss_carpet", inline=simple(block("moss_carpet")))
plant("leaf_litter", "minecraft:leaf_litter", "shade", 3.5, 32, 5, "leaf_litter")
plant("sweet_berry_bush", "minecraft:berry_bush", "shade", 0.15, 12, 4, "sweet_berry_bush")
# water
plant("sugar_cane", "minecraft:sugar_cane", "water", 2, 20, 4, {"type": "minecraft:all_of", "predicates": [
    AIR, survives("sugar_cane"), by_water()]})
plant("lily_pad", "minecraft:waterlily", "water", 1.5, 16, 5, "lily_pad", heightmap="WORLD_SURFACE_WG")
plant("small_dripleaf", "minecraft:dripleaf", "water", 0.6, 16, 4, "small_dripleaf")
plant("firefly_bush", "minecraft:firefly_bush", "water", 0.6, 10, 4, {"type": "minecraft:all_of", "predicates": [
    AIR, survives("firefly_bush"), by_water()]})
plant("seagrass", None, "water", 2, 24, 4, {"type": "minecraft:all_of", "predicates": [
    {"type": "minecraft:matching_blocks", "blocks": "minecraft:water"}, survives("seagrass")]},
    heightmap="OCEAN_FLOOR_WG", inline=simple(block("seagrass")))
# rock faces
plant("vines", "minecraft:vines", "cliff", 40, 0, 0, None)
plant("glow_lichen", "minecraft:glow_lichen", "cliff", 24, 0, 0, None)
# arid
plant("dead_bush", "minecraft:dead_bush", "arid", 3, 10, 6, "dead_bush")
plant("cactus", "minecraft:cactus", "arid", 0.4, 6, 5, "cactus")
# rare
plant("pumpkin", "minecraft:pumpkin", "rare", 0.05, 12, 4, {"type": "minecraft:all_of", "predicates": [
    AIR, {"type": "minecraft:matching_blocks", "offset": [0, -1, 0], "blocks": "minecraft:grass_block"}]})
plant("melon", "minecraft:melon", "rare", 0.05, 12, 4, {"type": "minecraft:all_of", "predicates": [
    AIR, {"type": "minecraft:matching_blocks", "offset": [0, -1, 0], "blocks": "minecraft:grass_block"}]})

# ---- each biome's palette: (plant, weight) ------------------------------------------------------------------------
TEMPERATE_MEADOW = {"short_grass": 1, "tall_grass": 1, "dandelion": 1, "poppy": 1, "oxeye_daisy": 0.7,
                    "azure_bluet": 0.7, "cornflower": 0.6, "wildflowers": 0.6, "bush": 0.6, "pumpkin": 1}
WOOD_FLOOR = {"fern": 1, "large_fern": 0.7, "brown_mushroom": 1, "red_mushroom": 1, "moss_carpet": 1,
              "leaf_litter": 1, "lily_of_the_valley": 0.5}
WATER = {"sugar_cane": 1, "lily_pad": 1, "small_dripleaf": 0.5, "firefly_bush": 0.8, "seagrass": 1}
CLIFF = {"vines": 1, "glow_lichen": 1}


def mix(*parts, **extra):
    out = {}
    for p in parts:
        out.update(p)
    out.update(extra)
    return out


BIOMES = {
    "minecraft:plains": mix(TEMPERATE_MEADOW, WATER, {"red_tulip": 0.4, "orange_tulip": 0.4, "white_tulip": 0.4,
                                                       "pink_tulip": 0.4, "sunflower": 0.3, "melon": 0.5}),
    "minecraft:sunflower_plains": mix(TEMPERATE_MEADOW, WATER, {"sunflower": 1.5}),
    "minecraft:meadow": mix({"short_grass": 1, "tall_grass": 1, "wildflowers": 1.2, "allium": 0.8,
                             "azure_bluet": 1, "cornflower": 1, "oxeye_daisy": 1, "dandelion": 0.7, "poppy": 0.6,
                             "pink_petals": 0.3}, CLIFF),
    "minecraft:forest": mix(WOOD_FLOOR, WATER, CLIFF, {"short_grass": 1, "tall_grass": 0.8, "lilac": 1,
                                                        "rose_bush": 1, "peony": 1, "dandelion": 0.5, "poppy": 0.5,
                                                        "bush": 0.6, "pumpkin": 0.5}),
    "minecraft:flower_forest": mix(WOOD_FLOOR, WATER, {"short_grass": 1, "lilac": 1, "rose_bush": 1, "peony": 1,
                                                        "allium": 1, "azure_bluet": 1, "red_tulip": 1,
                                                        "orange_tulip": 1, "white_tulip": 1, "pink_tulip": 1,
                                                        "oxeye_daisy": 1, "cornflower": 1, "lily_of_the_valley": 1}),
    "minecraft:birch_forest": mix(WOOD_FLOOR, WATER, CLIFF, {"short_grass": 1, "wildflowers": 1, "tall_grass": 0.6,
                                                              "lilac": 0.6, "peony": 0.6, "bush": 0.6}),
    "minecraft:old_growth_birch_forest": mix(WOOD_FLOOR, WATER, {"short_grass": 1, "wildflowers": 1,
                                                                 "tall_grass": 0.6}),
    "minecraft:dark_forest": mix(WOOD_FLOOR, WATER, CLIFF, {"short_grass": 0.6, "tall_grass": 0.4,
                                                             "brown_mushroom": 1.5, "red_mushroom": 1.5}),
    "minecraft:dappled_forest": mix(WOOD_FLOOR, WATER, {"short_grass": 1, "wildflowers": 1, "tall_grass": 0.8,
                                                         "bush": 0.8}),
    "minecraft:pale_garden": mix(WOOD_FLOOR, WATER, {"short_grass": 0.4}),
    "minecraft:cherry_grove": mix({"short_grass": 1, "tall_grass": 0.6, "pink_petals": 1.5, "allium": 0.4,
                                   "azure_bluet": 0.4, "lily_of_the_valley": 0.4, "fern": 0.5, "moss_carpet": 0.5},
                                  WATER, CLIFF),
    "minecraft:swamp": mix(WATER, {"short_grass": 1, "blue_orchid": 1.5, "fern": 1, "large_fern": 0.6,
                                   "brown_mushroom": 1, "red_mushroom": 0.6, "moss_carpet": 1, "tall_grass": 0.6},
                           sugar_cane=1.5, lily_pad=2),
    "minecraft:mangrove_swamp": mix(WATER, {"short_grass": 0.6, "moss_carpet": 1, "fern": 0.5, "blue_orchid": 0.6,
                                            "brown_mushroom": 0.6, "leaf_litter": 0.5}, lily_pad=2),
    "ranges:riverwood": mix(WOOD_FLOOR, WATER, CLIFF, {"short_grass": 1, "tall_grass": 0.8, "blue_orchid": 0.4,
                                                        "bush": 0.6}, sugar_cane=1.5, firefly_bush=1.2),
    "minecraft:taiga": mix(WOOD_FLOOR, WATER, CLIFF, {"taiga_grass": 1, "sweet_berry_bush": 1, "short_grass": 0.5,
                                                       "large_fern": 1.2}),
    "minecraft:old_growth_pine_taiga": mix(WOOD_FLOOR, WATER, {"taiga_grass": 1, "sweet_berry_bush": 1,
                                                                "large_fern": 1.2}),
    "minecraft:old_growth_spruce_taiga": mix(WOOD_FLOOR, WATER, {"taiga_grass": 1, "sweet_berry_bush": 1,
                                                                  "large_fern": 1.2}),
    "minecraft:snowy_taiga": mix({"taiga_grass": 1, "sweet_berry_bush": 0.6, "fern": 1, "large_fern": 0.6,
                                  "moss_carpet": 0.5, "brown_mushroom": 0.5}, CLIFF),
    "minecraft:snowy_plains": mix({"short_grass": 1, "taiga_grass": 0.6, "sweet_berry_bush": 0.3,
                                   "dead_bush": 0.3, "fern": 0.4, "bush": 0.3, "moss_carpet": 0.3}, CLIFF),
    "minecraft:grove": mix({"taiga_grass": 1, "fern": 0.6, "large_fern": 0.4, "sweet_berry_bush": 0.5,
                            "moss_carpet": 0.4, "brown_mushroom": 0.3}, CLIFF),
    "minecraft:snowy_slopes": {"taiga_grass": 0.5, "short_grass": 0.3, "dead_bush": 0.3, "fern": 0.3,
                               "moss_carpet": 0.3, "glow_lichen": 0.5, "vines": 0.3},
    "minecraft:windswept_hills": mix({"short_grass": 1, "taiga_grass": 0.6, "tall_grass": 0.5, "dandelion": 0.4,
                                      "azure_bluet": 0.4, "dead_bush": 0.3}, CLIFF),
    "minecraft:windswept_gravelly_hills": mix({"short_grass": 0.8, "dead_bush": 0.6, "taiga_grass": 0.5,
                                               "tall_grass": 0.4, "bush": 0.4, "azure_bluet": 0.3}, CLIFF),
    "minecraft:windswept_forest": mix(WOOD_FLOOR, CLIFF, {"taiga_grass": 1, "short_grass": 0.6}),
    "minecraft:savanna": {"short_grass": 1.2, "tall_grass": 1, "dry_grass": 1, "dead_bush": 0.4, "bush": 0.5,
                          "dandelion": 0.3, "orange_tulip": 0.3, "melon": 0.3, "sugar_cane": 1, "firefly_bush": 0.5},
    "minecraft:savanna_plateau": {"short_grass": 1.2, "tall_grass": 1, "dry_grass": 1, "dead_bush": 0.4,
                                  "bush": 0.4, "poppy": 0.3, "orange_tulip": 0.3, "vines": 0.5},
    "minecraft:windswept_savanna": {"short_grass": 1, "dry_grass": 1, "dead_bush": 0.6, "tall_grass": 0.5,
                                    "bush": 0.4, "dandelion": 0.3, "cactus": 0.2, "glow_lichen": 0.5},
    "minecraft:desert": {"dead_bush": 1, "cactus": 1, "dry_grass": 0.3, "bush": 0.3, "short_grass": 0.3,
                         "sugar_cane": 1, "firefly_bush": 0.5, "lily_pad": 0.4, "glow_lichen": 0.3},
    "minecraft:badlands": {"dead_bush": 1, "cactus": 0.7, "dry_grass": 1, "short_grass": 0.3, "bush": 0.3,
                           "sugar_cane": 0.8, "firefly_bush": 0.4, "glow_lichen": 0.3},
    "minecraft:wooded_badlands": {"dead_bush": 1, "dry_grass": 1, "short_grass": 0.8, "tall_grass": 0.4,
                                  "bush": 0.4, "cactus": 0.3, "sugar_cane": 0.8, "glow_lichen": 0.3},
    "minecraft:eroded_badlands": {"dead_bush": 1, "dry_grass": 0.8, "cactus": 0.4, "bush": 0.2,
                                  "sugar_cane": 0.6, "glow_lichen": 0.3},
    "minecraft:jungle": mix(WATER, CLIFF, {"jungle_grass": 1, "fern": 1, "large_fern": 1, "melon": 1,
                                           "brown_mushroom": 0.4, "bush": 0.6, "tall_grass": 0.6,
                                           "moss_carpet": 0.6, "leaf_litter": 0.5}, vines=2),
    "minecraft:sparse_jungle": mix(WATER, CLIFF, {"jungle_grass": 1, "fern": 1, "large_fern": 0.8, "melon": 1,
                                                  "tall_grass": 0.6, "bush": 0.6, "poppy": 0.3,
                                                  "dandelion": 0.3}),
    "minecraft:bamboo_jungle": mix(WATER, CLIFF, {"jungle_grass": 1, "fern": 1, "large_fern": 0.8, "melon": 0.6,
                                                  "moss_carpet": 0.6, "brown_mushroom": 0.4, "tall_grass": 0.4},
                                   vines=2),
    "minecraft:beach": {"short_grass": 0.3, "dry_grass": 0.4, "dead_bush": 0.3, "bush": 0.2, "sugar_cane": 1,
                        "seagrass": 1, "firefly_bush": 0.3, "glow_lichen": 0.3},
    "minecraft:stony_shore": {"glow_lichen": 0.5, "vines": 0.5, "short_grass": 0.3, "moss_carpet": 0.3,
                              "bush": 0.2, "dead_bush": 0.2, "seagrass": 1, "sugar_cane": 0.5},
}


def placed(p):
    feature = p["feature"] or f"ranges:plant/{p['name']}"
    centres = p["centres"]
    mods = []
    if p["community"] == "cliff":
        # cliff plants: tries through the air of the column, kept only where they find a face (their features' own
        # search); the rule keeps them to steep ground and overhangs
        mods += [{"type": "minecraft:count", "count": int(centres)}, {"type": "minecraft:in_square"},
                 {"type": "minecraft:height_range", "height": {"type": "minecraft:uniform",
                  "min_inclusive": {"absolute": 62}, "max_inclusive": {"absolute": 240}}},
                 {"type": "minecraft:biome"}]
        return {"feature": feature, "placement": mods}
    if centres >= 1:
        mods.append({"type": "minecraft:count", "count": int(centres)})
    else:
        mods.append({"type": "minecraft:rarity_filter", "chance": max(2, round(1 / centres))})
    mods += [{"type": "minecraft:in_square"}, {"type": "minecraft:heightmap", "heightmap": p["heightmap"]},
             {"type": "minecraft:biome"},
             {"type": "minecraft:count", "count": p["tries"]},
             {"type": "minecraft:offset", "x": tri(p["spread"]), "y": tri(2), "z": tri(p["spread"])}]
    check = p["check"]
    if isinstance(check, str):
        check = {"type": "minecraft:all_of", "predicates": [AIR, survives(check)]}
    if check:
        mods.append({"type": "minecraft:block_predicate_filter", "predicate": check})
    return {"feature": feature, "placement": mods}


def main():
    for d in (FEATURES, PLACED):
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True)
    names = [p["name"] for p in PLANTS]
    for p in PLANTS:
        if p["inline"]:
            (FEATURES / f"{p['name']}.json").write_text(json.dumps(p["inline"], indent=2) + "\n")
        (PLACED / f"{p['name']}.json").write_text(json.dumps(placed(p), indent=2) + "\n")
    communities = sorted({p["community"] for p in PLANTS})
    out = ["//! Ranges' plant library and palettes, as tables (docs/plants.md). Written by tools/plants.py: change that,",
           "//! not this.", "",
           "/// Where a plant grows (continents::ecology `plant_chance`).",
           "#[derive(Clone, Copy, Debug, PartialEq, Eq)]", "pub enum Community {"]
    out += [f"    {c.title()}," for c in communities]
    out += ["}", "", "/// Each plant: its placed feature (ranges:plant/NAME) and its community.",
            "pub const PLANTS: &[(&str, Community)] = &["]
    out += [f"    (\"ranges:plant/{p['name']}\", Community::{p['community'].title()})," for p in PLANTS]
    out += ["];", "", "/// Each biome's palette: (an index into PLANTS, its weight there).",
            "pub const BIOMES: &[(&str, &[(u16, f32)])] = &["]
    for biome, palette in BIOMES.items():
        body = ", ".join(f"({names.index(n)}, {float(w):.2f})" for n, w in palette.items())
        out.append(f"    ({json.dumps(biome)}, &[{body}]),")
    out += ["];", ""]
    TABLES.write_text("\n".join(out))
    sizes = [len(v) for v in BIOMES.values()]
    print(f"{len(PLANTS)} plants, {len(BIOMES)} biomes (palettes of {min(sizes)}-{max(sizes)} plants)")


if __name__ == "__main__":
    main()
