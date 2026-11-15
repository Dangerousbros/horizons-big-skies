//! A headless check of the features proof (docs/features-proof.md) in the game's own generator, with no window and
//! no saves, seed 20261112 unless given:
//! 1. vanilla's overworld, chunks hashed (vanilla_hash.rs);
//! 2. a Continents overworld: any of Ranges' features the game can't run; where the riverwood is; chunks in it
//!    generated and decorated, timed, and what grew counted: great oaks (oak logs over 18 blocks above the ground),
//!    the clearings' podzol, coarse dirt, moss and boulders, the streamside azaleas (and how far each is from a
//!    stream), the cliff ores exposed to the air, the fossils' bone blocks;
//! 3. vanilla's overworld again, the same chunks hashed: the same as in 1?
//!
//! features_probe <client resource dir> [seed] [chunks]
//!
//! Copy this and vanilla_hash.rs to stage/crates/horizon-world/examples/, then (through vcvars)
//!   cargo build --offline --locked --profile fast -p horizon-world --example features_probe
//! `RANGES_OWN_BIOMES=off` in the environment runs it with Ranges' own biomes off (for the cost).
#[path = "vanilla_hash.rs"]
#[allow(dead_code)]
mod vanilla_hash;

use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::worldgen::generator::{GeneratorData, OverworldGenerator, ProtoChunk};
use serde_json::json;
use std::{collections::BTreeMap, path::Path, sync::Arc, time::Instant};

type Error = Box<dyn std::error::Error + Send + Sync>;

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args.get(2).map_or(20261112, |s| s.parse().unwrap());
    let wanted: usize = args.get(3).map_or(40, |s| s.parse().unwrap());
    let registry = vanilla_hash_registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    // a vanilla world's overworld as the game builds it: from the world's own saved stem (a generator built with no
    // stem, `for_dimension`, after a Continents world with the same seed is that world's: terrain::is_continents)
    let vanilla_stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "minecraft:overworld", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let vanilla = || OverworldGenerator::for_world_with_settings(
        data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&vanilla_stem));
    let hashes = |g: &OverworldGenerator| -> Result<Vec<(u64, u64)>, Error> {
        let mut w = g.worker();
        vanilla_hash::spots().into_iter().map(|p| vanilla_hash::chunk_hash(&mut w, &data, p)).collect()
    };

    // 1. vanilla first (twice: the generator is deterministic, and the second is warm)
    let v0 = vanilla()?;
    let baseline = hashes(&v0)?;
    let v1 = vanilla()?;
    let t = Instant::now();
    let before = hashes(&v1)?;
    let vanilla_ms = t.elapsed().as_secs_f64() * 1000.0 / before.len() as f64;
    let same = baseline.iter().zip(&before).filter(|(a, b)| a == b).count();
    println!("vanilla first: {} chunks hashed, {same} the same in two generators, {vanilla_ms:.1} ms a decorated chunk         (3x3 generated each)", before.len());
    for (p, (b, n)) in vanilla_hash::spots().iter().zip(&before) {
        println!("  {} {} {b:016x} {n:016x}", p.x, p.z);
    }

    // 2. Continents
    let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let cont = OverworldGenerator::for_world_with_settings(
        data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?;
    let unsupported: Vec<_> = cont.unsupported_features().into_iter().filter(|(f, _)| f.starts_with("ranges:")).collect();
    println!("Ranges features the game can't run: {}", unsupported.len());
    for (f, e) in &unsupported {
        println!("  {f}: {e}");
    }
    let map = rc::world(seed);
    let mut worker = cont.worker();
    // riverwood chunks: the biome at the surface of a chunk's centre, every 48 blocks out to 3 km
    let mut quarts = Vec::new();
    let mut spots = Vec::new();
    for z in (-3000..3000).step_by(48) {
        for x in (-3000..3000).step_by(48) {
            let g = map.column(x, z).ground as i32;
            quarts.push([x >> 2, g >> 2, z >> 2]);
            spots.push([x, z]);
        }
    }
    let names = worker.noise_biomes(&quarts);
    let mut census: BTreeMap<String, usize> = BTreeMap::new();
    for n in names.iter().flatten() {
        *census.entry(n.clone()).or_default() += 1;
    }
    let ranges: Vec<_> = census.iter().filter(|(k, _)| k.starts_with("ranges:")).collect();
    println!("surface biomes at {} points: {} kinds; Ranges' {:?}", names.len(), census.len(), ranges);
    // and the palette's choice by the map (continents::ecology): the picker should land on it exactly, on land
    let (mut agree, mut land) = (0usize, 0usize);
    let mut differ = Vec::new();
    for ([x, z], n) in spots.iter().zip(&names) {
        let c = map.column(*x, *z);
        let Some(i) = rc::ecology::surface(&map, *x, *z, &c) else { continue };
        land += 1;
        if n.as_deref() == Some(rc::ecology::NAMES[i]) {
            agree += 1;
        } else if differ.len() < 8 {
            differ.push(format!("{x} {z}: palette {} picker {n:?}", rc::ecology::NAMES[i]));
        }
    }
    println!("palette biomes at {land} land points; the picker agrees at {agree}");
    for d in &differ {
        println!("  {d}");
    }

    let chunks: Vec<ChunkPos> = spots
        .iter()
        .filter(|[x, z]| {
            // by the map's rule, not the picker: the same chunks with Ranges' own biomes off (RANGES_OWN_BIOMES)
            let c = map.column(*x, *z);
            rc::ecology::riverwood(&map, *x, *z, &c)
        })
        .map(|[x, z]| ChunkPos::new(x >> 4, z >> 4))
        .collect();
    // warm the worker (its caches, the map's tiles) on chunks not timed
    for p in vanilla_hash::spots().into_iter().take(4) {
        vanilla_hash::chunk_hash(&mut worker, &data, p)?;
    }
    let stride = chunks.len().div_ceil(wanted).max(1);
    let chunks: Vec<ChunkPos> = chunks.into_iter().step_by(stride).take(wanted).collect();
    let state = |name: &str| registry.default_state(name).ok_or_else(|| format!("no {name}"));
    let air = state("minecraft:air")?;
    let counted = [
        "minecraft:podzol", "minecraft:coarse_dirt", "minecraft:moss_block", "minecraft:andesite",
        "minecraft:mossy_cobblestone", "minecraft:azalea_leaves", "minecraft:flowering_azalea_leaves",
        "minecraft:coal_ore", "minecraft:iron_ore", "minecraft:copper_ore", "minecraft:bone_block",
    ];
    // by name: a tree's leaves carry their distance, a log its axis, so few are in their default state
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let mut totals = vec![0usize; counted.len()];
    let mut exposed = [0usize; 3];
    let (mut tall_oak, mut azalea_far, mut azalea_cols, mut placed, mut failed) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut gen_ms = 0.0;
    let mut streamside = 0usize;
    let (mut steep, mut faces) = (0usize, 0usize);
    let mut tops: BTreeMap<String, usize> = BTreeMap::new();
    let mut where_: BTreeMap<&str, Vec<[i32; 3]>> = BTreeMap::new();
    for centre in &chunks {
        let t = Instant::now();
        let mut region: Vec<ProtoChunk> = Vec::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                region.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
            }
        }
        let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
        let stats = worker.decorate(&mut region)?;
        gen_ms += t.elapsed().as_secs_f64() * 1000.0;
        placed += stats.placed;
        failed += stats.failed;
        let c = &region[4];
        let (x0, z0) = (centre.x * 16, centre.z * 16);
        for lz in 0..16 {
            for lx in 0..16 {
                let (x, z) = (x0 + lx, z0 + lz);
                let col = map.column(x, z);
                let g = col.ground as i32;
                let mut azalea_here = false;
                for y in (g - 24).max(-64)..(g + 40).min(319) {
                    let s = c.terrain.block(lx, y, lz);
                    if s == air {
                        continue;
                    }
                    let name = name_of(s);
                    if name == "minecraft:oak_log" && y > g + 18 {
                        tall_oak += 1;
                        where_.entry("great_oak").or_default().push([x, y, z]);
                    }
                    for (k, id) in counted.iter().enumerate() {
                        if name == *id && !((k == 3 || k == 4) && y < g) {
                            totals[k] += 1;
                            if k >= 7 && k <= 9 {
                                let open = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
                                    let (nx, nz) = (lx + dx, lz + dz);
                                    (0..16).contains(&nx) && (0..16).contains(&nz) && c.terrain.block(nx, y, nz) == air
                                });
                                if open && y > g - 20 {
                                    exposed[k - 7] += 1;
                                    where_.entry(counted[k]).or_default().push([x, y, z]);
                                }
                            }
                            if k == 5 || k == 6 {
                                azalea_here = true;
                            }
                            if k == 0 || k == 4 || k == 10 {
                                where_.entry(counted[k]).or_default().push([x, y, z]);
                            }
                        }
                    }
                }
                if rc::ecology::allows(rc::ecology::Rule::Steep, &map, x, z) {
                    steep += 1;
                    // a face: rock in this column with air beside it, within 12 above the ground beside
                    for y in (g - 16)..(g + 4) {
                        let s = c.terrain.block(lx, y, lz);
                        let rock = matches!(name_of(s), "minecraft:stone" | "minecraft:andesite" | "minecraft:diorite"
                            | "minecraft:granite" | "minecraft:tuff" | "minecraft:calcite" | "minecraft:deepslate");
                        let open = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
                            let (nx, nz) = (lx + dx, lz + dz);
                            (0..16).contains(&nx) && (0..16).contains(&nz) && c.terrain.block(nx, y, nz) == air
                        });
                        faces += usize::from(rock && open);
                    }
                }
                if rc::ecology::allows(rc::ecology::Rule::Streamside, &map, x, z) {
                    streamside += 1;
                    // the top block there
                    let top = ((g - 4)..(g + 12)).rev().map(|y| c.terrain.block(lx, y, lz)).find(|&s| s != air);
                    if let Some(top) = top {
                        *tops.entry(name_of(top).to_owned()).or_default() += 1;
                    }
                }
                if azalea_here {
                    azalea_cols += 1;
                    where_.entry("azalea").or_default().push([x, g, z]);
                    // a bush's leaves reach 2 blocks from its trunk
                    if col.to_water > rc::ecology::STREAMSIDE + 3.0 {
                        azalea_far += 1;
                    }
                }
            }
        }
    }
    let n = chunks.len().max(1) as f64;
    println!("riverwood chunks decorated: {} ({:.1} ms a decorated chunk; feature roots placed {placed}, failed {failed})",
        chunks.len(), gen_ms / n);
    println!("  great oak: {tall_oak} oak logs over 18 above the ground");
    for (k, name) in counted.iter().enumerate() {
        println!("  {name}: {}", totals[k]);
    }
    println!("  steep columns (rule holds): {steep}; exposed rock faces in them: {faces}");
    println!("  streamside columns (rule holds): {streamside}; their top blocks {tops:?}");
    println!("  ores exposed to the air (coal, iron, copper): {exposed:?}");
    println!("  azalea columns: {azalea_cols}, of which more than {} from water: {azalea_far}", rc::ecology::STREAMSIDE + 3.0);
    for (what, at) in &where_ {
        println!("  first {what}: {:?}", &at[..at.len().min(3)]);
    }
    // the same Continents chunks' cost against vanilla's, at vanilla's own spots
    let mut w = cont.worker();
    let t = Instant::now();
    for p in vanilla_hash::spots() {
        vanilla_hash::chunk_hash(&mut w, &data, p)?;
    }
    println!("continents at vanilla's spots: {:.1} ms a decorated chunk", t.elapsed().as_secs_f64() * 1000.0 / 24.0);

    // 3. vanilla again
    let v2 = vanilla()?;
    let after = hashes(&v2)?;
    let same = before.iter().zip(&after).filter(|(a, b)| a == b).count();
    println!("vanilla after Continents: {same} of {} chunks identical to vanilla first", before.len());
    for (p, (b, n)) in vanilla_hash::spots().iter().zip(&after) {
        println!("  {} {} {b:016x} {n:016x}", p.x, p.z);
    }
    Ok(())
}

fn vanilla_hash_registry(resources: &Path) -> Result<&'static horizon_world::registry::BlockRegistry, Error> {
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
