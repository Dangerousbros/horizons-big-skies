//! A headless measure of stages 1 and 2 (docs/palette-ground.md) in the game's own generator, with no window and no
//! saves, seed 20261112 unless given:
//! - the ground: 64-block squares of land across the map, every chunk generated and decorated (3x3 about it), the
//!   ground block of each land column (the top block under any plant, leaf, log or snow layer; a snow layer counts as
//!   snow): its share of the land, and how many blocks cover over 3% of each square (Eulyxian's measures);
//! - surface ore: per chunk, Ranges' seams (ore where the strata field gives an ore) against all the ore in the chunk
//!   (vanilla's own, underground);
//! - cost: ms a decorated chunk (run it again with `RANGES_OWN_BIOMES=off RANGES_GROUND=off` for the stages off);
//! - the palette in the game: the picker's biome at each square's centre against the palette's.
//!
//! ground_probe <client resource dir> [seed] [squares]
//!
//! Copy this and vanilla_hash.rs to stage/crates/horizon-world/examples/, then (through vcvars)
//!   cargo build --offline --locked --profile fast -p horizon-world --example ground_probe
#[path = "vanilla_hash.rs"]
#[allow(dead_code)]
mod vanilla_hash;

use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::worldgen::generator::{GeneratorData, OverworldGenerator, ProtoChunk};
use serde_json::json;
use std::{collections::BTreeMap, path::Path, sync::Arc, time::Instant};

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Not ground: plants, leaves, logs, and the like, looked through to the block under them.
fn see_through(name: &str) -> bool {
    const PARTS: &[&str] = &[
        "leaves", "_log", "_wood", "short_grass", "tall_grass", "fern", "flower", "tulip", "poppy", "dandelion",
        "orchid", "allium", "bluet", "daisy", "cornflower", "lily", "rose", "peony", "lilac", "bush", "sapling", "vine",
        "mushroom", "cane", "bamboo", "berry", "carpet", "petals", "dripleaf", "azalea", "propagule", "cactus",
        "pumpkin", "melon", "eyeblossom", "lichen", "leaf_litter", "cocoa", "torchflower", "pitcher", "wildflowers",
        "hanging", "bee_nest", "pale_moss_carpet", "mangrove_roots", "snow", "sunflower", "grass", "creaking",
    ];
    name == "minecraft:air" || (PARTS.iter().any(|p| name.contains(p)) && name != "minecraft:grass_block"
        && name != "minecraft:snow_block" && name != "minecraft:mushroom_stem" && !name.ends_with("mushroom_block"))
}

/// A plant: what tops a column that is not ground, leaves, wood, snow or air (Eulyxian's "topped by a plant").
fn plant(name: &str) -> bool {
    see_through(name)
        && name != "minecraft:air"
        && name != "minecraft:snow"
        && name != "minecraft:powder_snow"
        && !name.contains("leaves")
        && !name.ends_with("_log")
        && !name.ends_with("_wood")
        && !name.contains("bee_nest")
        && !name.contains("creaking")
        && !name.contains("mangrove_roots")
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args.get(2).map_or(20261112, |s| s.parse().unwrap());
    let wanted: usize = args.get(3).map_or(24, |s| s.parse().unwrap());
    let registry = load_registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let cont = OverworldGenerator::for_world_with_settings(
        data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?;
    let map = rc::world(seed);
    let mut worker = cont.worker();
    // squares: land at the centre, on a grid across the map's middle
    let mut squares = Vec::new();
    for z in (-6000..6000).step_by(700) {
        for x in (-6000..6000).step_by(700) {
            let (x, z) = (x & !63, z & !63);
            let c = map.column(x + 32, z + 32);
            if c.ground > 66.0 && c.water <= rc::DRY {
                squares.push([x, z]);
            }
        }
    }
    let stride = squares.len().div_ceil(wanted).max(1);
    let squares: Vec<[i32; 2]> = squares.into_iter().step_by(stride).take(wanted).collect();
    // the palette in the game: the picker's biome at each square's centre
    let quarts: Vec<[i32; 3]> = squares
        .iter()
        .map(|[x, z]| [(x + 32) >> 2, (map.column(x + 32, z + 32).ground as i32) >> 2, (z + 32) >> 2])
        .collect();
    let names = worker.noise_biomes(&quarts);
    let mut agree = 0;
    for ([x, z], n) in squares.iter().zip(&names) {
        let (x, z) = (x + 32, z + 32);
        let c = map.column(x, z);
        let palette = rc::ecology::surface(&map, x, z, &c).map(|i| rc::ecology::NAMES[i]);
        agree += usize::from(palette.is_some() && palette == n.as_deref());
    }
    println!("squares: {}; the picker's biome is the palette's at {agree} of their centres", squares.len());
    // warm the worker on chunks not timed
    for p in vanilla_hash::spots().into_iter().take(4) {
        vanilla_hash::chunk_hash(&mut worker, &data, p)?;
    }
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let mut ground: BTreeMap<String, usize> = BTreeMap::new();
    let mut per_square: Vec<usize> = Vec::new();
    let (mut land, mut chunks, mut gen_ms) = (0usize, 0usize, 0.0f64);
    let ores = ["coal", "iron", "copper"];
    let (mut seams, mut all_ore) = ([0usize; 3], [0usize; 3]);
    let mut seam_at: Vec<[i32; 3]> = Vec::new();
    let (mut scree_at, mut banded_at): (Vec<[i32; 3]>, Vec<[i32; 3]>) = (Vec::new(), Vec::new());
    let mut biomes_seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut plants: BTreeMap<String, usize> = BTreeMap::new();
    let (mut topped, mut plants_per): (usize, Vec<usize>) = (0, Vec::new());
    let (mut dry_land, mut dry_n) = (0usize, 0usize);
    let mut plant_at: BTreeMap<String, [i32; 3]> = BTreeMap::new();
    for [sx, sz] in &squares {
        let mut here: BTreeMap<String, usize> = BTreeMap::new();
        let mut kinds_here: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut square_land = 0usize;
        let mut topped_here = 0usize;
        let mut dry_here = 0usize;
        for cz in 0..4 {
            for cx in 0..4 {
                let centre = ChunkPos::new((sx >> 4) + cx, (sz >> 4) + cz);
                let t = Instant::now();
                let mut region: Vec<ProtoChunk> = Vec::new();
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        region.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
                    }
                }
                let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
                worker.decorate(&mut region)?;
                gen_ms += t.elapsed().as_secs_f64() * 1000.0;
                chunks += 1;
                let c = &region[4];
                let (x0, z0) = (centre.x * 16, centre.z * 16);
                for lz in 0..16 {
                    for lx in 0..16 {
                        let (x, z) = (x0 + lx, z0 + lz);
                        let col = map.column(x, z);
                        let g = col.ground as i32;
                        // the ground block: down from well over the ground, through plants and snow layers
                        let mut snow = false;
                        let mut found = None;
                        let mut top: Option<(&str, i32)> = None;
                        for y in ((g - 30).max(-63)..(g + 48).min(319)).rev() {
                            let n = name_of(c.terrain.block(lx, y, lz));
                            if top.is_none() && n != "minecraft:air" {
                                top = Some((n, y));
                            }
                            if n == "minecraft:snow" {
                                snow = true;
                            }
                            if !see_through(n) {
                                found = Some(n);
                                break;
                            }
                        }
                        let Some(n) = found else { continue };
                        if n.contains("water") || n == "minecraft:ice" && col.water > rc::DRY || col.ground < 63.0 {
                            continue;
                        }
                        let key = if snow || n == "minecraft:snow_block" || n == "minecraft:powder_snow" {
                            "snow".to_string()
                        } else {
                            n.trim_start_matches("minecraft:").to_string()
                        };
                        if (n == "minecraft:cobblestone" || n == "minecraft:mossy_cobblestone") && scree_at.len() < 8 {
                            scree_at.push([x, g, z]);
                        }
                        // a banded face: 4 or more kinds of rock down the column's top 16 blocks
                        if banded_at.len() < 8 && rc::surface::slope(&map, x, z) >= 1.5 {
                            let mut kinds: Vec<&str> = (g - 16..=g).map(|y| name_of(c.terrain.block(lx, y, lz))).collect();
                            kinds.sort();
                            kinds.dedup();
                            if kinds.len() >= 4 {
                                banded_at.push([x, g, z]);
                            }
                        }
                        *here.entry(key).or_default() += 1;
                        square_land += 1;
                        if let Some((t, ty)) = top.filter(|(t, _)| plant(t)) {
                            let k = t.trim_start_matches("minecraft:").to_string();
                            topped += 1;
                            topped_here += 1;
                            if k.contains("dry_grass") {
                                dry_here += 1;
                            }
                            kinds_here.insert(k.clone());
                            plant_at.entry(k.clone()).or_insert([x, ty, z]);
                            *plants.entry(k).or_default() += 1;
                        }
                    }
                }
                // ore in the chunk: all of it, and Ranges' seams (where the strata field gives an ore, in a face)
                for y in -64..320 {
                    for lz in 0..16 {
                        for lx in 0..16 {
                            let n = name_of(c.terrain.block(lx, y, lz));
                            let Some(k) = ores.iter().position(|o| n.ends_with(&format!("{o}_ore"))) else { continue };
                            all_ore[k] += 1;
                            let (x, z) = (x0 + lx, z0 + lz);
                            let f = rc::surface::field(1, f64::from(x), f64::from(y), f64::from(z));
                            if f >= 16.5 && n == format!("minecraft:{}_ore", ores[k]) {
                                seams[k] += 1;
                                if seam_at.len() < 12 {
                                    seam_at.push([x, y, z]);
                                }
                            }
                        }
                    }
                }
            }
        }
        let c = map.column(sx + 32, sz + 32);
        let c_biome = rc::ecology::surface(&map, sx + 32, sz + 32, &c).map(|b| rc::ecology::NAMES[b]);
        if let Some(b) = rc::ecology::surface(&map, sx + 32, sz + 32, &c) {
            *biomes_seen.entry(rc::ecology::NAMES[b].to_string()).or_default() += 1;
        }
        // each square: its biome, plant-topped share, its commonest ground, and the rule's mean grass chance and
        // lushness over it (on stderr)
        {
            let (sx, sz) = (*sx, *sz);
            let (mut chance, mut lush, mut n) = (0.0f32, 0.0f32, 0.0f32);
            for z in (sz..sz + 64).step_by(4) {
                for x in (sx..sx + 64).step_by(4) {
                    chance += rc::ecology::plant_chance(&map, 0, x, z);
                    lush += rc::ecology::plant_site(&map, x, z).lush;
                    n += 1.0;
                }
            }
            let top = here.iter().max_by_key(|(_, v)| **v).map(|(k, v)| format!("{k} {:.0}%", 100.0 * *v as f64 / square_land.max(1) as f64));
            let b = rc::ecology::surface(&map, sx + 32, sz + 32, &map.column(sx + 32, sz + 32)).map(|b| rc::ecology::NAMES[b]);
            eprintln!(
                "square {sx} {sz} {:?}: plants {:.1}%, {} kinds; ground {:?}; grass chance {:.2}, lush {:.2}",
                b, 100.0 * topped_here as f64 / square_land.max(1) as f64, kinds_here.len(), top, chance / n, lush / n
            );
        }
        if c_biome.is_some_and(|b| b.contains("savanna") || b.contains("badlands")) {
            dry_land += square_land;
            dry_n += dry_here;
        }
        if square_land >= 64 * 64 / 2 {
            plants_per.push(kinds_here.len());
            per_square.push(here.values().filter(|&&v| v as f64 > 0.03 * square_land as f64).count());
        }
        land += square_land;
        for (k, v) in here {
            *ground.entry(k).or_default() += v;
        }
    }
    println!("decorated chunks: {chunks}, {:.1} ms each (3x3 generated each)", gen_ms / chunks.max(1) as f64);
    let mut order: Vec<(&String, &usize)> = ground.iter().collect();
    order.sort_by(|a, b| b.1.cmp(a.1));
    println!("ground blocks on land ({land} columns):");
    for (n, v) in order.iter().take(24) {
        println!("  {n:<24} {:5.1}%", 100.0 * **v as f64 / land.max(1) as f64);
    }
    per_square.sort();
    println!(
        "blocks over 3% of a 64-block square: median {} (of {} squares mostly land; each: {:?})",
        per_square.get(per_square.len() / 2).copied().unwrap_or(0),
        per_square.len(),
        per_square
    );
    println!("plant-topped land columns: {:.1}%   (Eulyxian 23%)", 100.0 * topped as f64 / land.max(1) as f64);
    let mut order: Vec<(&String, &usize)> = plants.iter().collect();
    order.sort_by(|a, b| b.1.cmp(a.1));
    for (n, v) in order.iter().take(40) {
        println!("  {n:<28} {:6.2}%   first at {:?}", 100.0 * **v as f64 / land.max(1) as f64, plant_at[*n]);
    }
    println!("  dry grasses in savanna and badlands squares: {:.2}% of their land", 100.0 * dry_n as f64 / dry_land.max(1) as f64);
    plants_per.sort();
    let q = |f: f64| plants_per.get(((plants_per.len() as f64 - 1.0) * f).round() as usize).copied().unwrap_or(0);
    println!(
        "distinct plant blocks per 64-block square: p10 {} median {} p90 {}   (Eulyxian 3 / 10 / 19); {} kinds in all",
        q(0.1), q(0.5), q(0.9), plants.len()
    );
    let n = chunks.max(1) as f64;
    for (k, o) in ores.iter().enumerate() {
        println!("  {o}: Ranges' seams {:.2} a chunk; all {o} ore in the chunk {:.1} a chunk", seams[k] as f64 / n, all_ore[k] as f64 / n);
    }
    println!("  first seams: {seam_at:?}");
    println!("  first scree (cobblestone ground): {scree_at:?}");
    println!("  first banded faces: {banded_at:?}");
    println!("  biomes at the squares' centres: {biomes_seen:?}");
    Ok(())
}
fn load_registry(resources: &Path) -> Result<&'static horizon_world::registry::BlockRegistry, Error> {
    use horizon_world::{DATA_VERSION, nbt::Tag, registry::BlockRegistry};
    use serde_json::Value;
    fn tag(v: &Value) -> Tag {
        match v {
            Value::String(s) => Tag::String(s.as_str().into()),
            Value::Number(n) => Tag::Int(n.as_i64().unwrap() as i32),
            Value::Array(a) => Tag::List(a.iter().map(tag).collect()),
            Value::Object(o) => Tag::Compound(o.iter().map(|(k, v)| (k.as_str().into(), tag(v))).collect()),
            _ => panic!("invalid registry metadata"),
        }
    }
    let facts: Value = serde_json::from_str(&std::fs::read_to_string(resources.join("facts.json"))?)?;
    let registry = BlockRegistry::from_nbt(&Tag::compound([
        ("DataVersion", Tag::Int(DATA_VERSION)),
        ("states", Tag::List(facts["states"].as_array().unwrap().iter().map(|v| tag(&v[4])).collect())),
        ("defaults", tag(&facts["defaults"])),
    ]))?;
    Ok(Box::leak(Box::new(registry)))
}
