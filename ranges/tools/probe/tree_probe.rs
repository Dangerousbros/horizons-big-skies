//! A headless measure of stage 3's trees (docs/trees.md) in the game's own generator, beside Eulyxian's figures:
//! 256-block squares of land on a grid across the map, every chunk generated and decorated (3x3 about it), seed
//! 20261112 unless given. For each land column, the canopy: the top block over the ground if it is leaves (its
//! species, its height over the ground). Then:
//! - canopy share of the land, overall and by biome family;
//! - canopy clumps (4-connected canopy columns): size percentiles (clumps cut by a square's edge counted as cut);
//! - leaf species per 64-block square that has trees (a species counts from 3 columns);
//! - canopy height over the ground, p10/p50/p90/p99, by leaf species;
//! - distinct tree forms per 256-block square (Ranges' forms and vanilla's stock features, as the rule kept them);
//! - fallen logs (lying logs at the ground) and stumps (a log 1-2 high, open above) per hectare;
//! - ms a decorated chunk (run again with RANGES_TREES=off, and with all of Ranges' stages off, for the cost).
//!
//! tree_probe <client resource dir> [seed] [squares]
//!
//! Copy this and vanilla_hash.rs to stage/crates/horizon-world/examples/, then (through vcvars)
//!   cargo build --offline --locked --profile fast -p horizon-world --example tree_probe
#[path = "vanilla_hash.rs"]
#[allow(dead_code)]
mod vanilla_hash;

use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::worldgen::{
    generator::{GeneratorData, OverworldGenerator, ProtoChunk},
    ranges_terrain,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
    time::Instant,
};

type Error = Box<dyn std::error::Error + Send + Sync>;

const SIDE: i32 = 256;

/// Looked through to the ground under: plants, leaves, logs, snow layers and the like.
fn above_ground(name: &str) -> bool {
    const PARTS: &[&str] = &[
        "leaves", "_log", "_wood", "short_grass", "tall_grass", "fern", "flower", "tulip", "poppy", "dandelion",
        "orchid", "allium", "bluet", "daisy", "cornflower", "lily", "rose", "peony", "lilac", "bush", "sapling", "vine",
        "mushroom", "cane", "bamboo", "berry", "carpet", "petals", "dripleaf", "azalea", "propagule", "cactus",
        "pumpkin", "melon", "eyeblossom", "lichen", "leaf_litter", "cocoa", "torchflower", "pitcher", "wildflowers",
        "hanging", "bee_nest", "pale_moss_carpet", "mangrove_roots", "snow", "sunflower", "grass", "creaking",
        "resin", "stem",
    ];
    name == "minecraft:air"
        || (PARTS.iter().any(|p| name.contains(p))
            && name != "minecraft:grass_block"
            && name != "minecraft:snow_block"
            && name != "minecraft:muddy_mangrove_roots")
}

/// A biome's family, for the canopy by family.
fn family(biome: &str) -> &'static str {
    let b = biome.trim_start_matches("minecraft:").trim_start_matches("ranges:");
    match b {
        "jungle" | "bamboo_jungle" => "jungle",
        "sparse_jungle" => "sparse jungle",
        "dark_forest" | "pale_garden" => "dark woods",
        "forest" | "flower_forest" | "birch_forest" | "old_growth_birch_forest" | "dappled_forest" | "riverwood" => {
            "temperate woods"
        }
        "taiga" | "snowy_taiga" | "old_growth_pine_taiga" | "old_growth_spruce_taiga" => "taiga",
        "savanna" | "savanna_plateau" | "windswept_savanna" => "savanna",
        "swamp" | "mangrove_swamp" => "swamp",
        "cherry_grove" | "meadow" => "meadow and cherry",
        "plains" | "sunflower_plains" | "snowy_plains" => "plains",
        "grove" | "snowy_slopes" | "windswept_hills" | "windswept_gravelly_hills" | "windswept_forest" => "upland",
        "desert" | "badlands" | "wooded_badlands" | "eroded_badlands" => "arid",
        _ => "other",
    }
}

fn percentile(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() - 1) as f64 * q).round() as usize]
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args.get(2).map_or(20261112, |s| s.parse().unwrap());
    let wanted: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(16);
    let registry = load_registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let cont = OverworldGenerator::for_world_with_settings(
        data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?;
    let map = rc::world(seed);
    let mut worker = cont.worker();
    // squares: mostly land, on a grid across the map's middle
    let mut squares = Vec::new();
    for z in (-6000..6000).step_by(700) {
        for x in (-6000..6000).step_by(700) {
            let (x, z) = (x & !15, z & !15);
            let land = (0..16)
                .filter(|k| {
                    let c = map.column(x + 32 + (k % 4) * 64, z + 32 + (k / 4) * 64);
                    c.ground > 64.0 && c.water <= rc::DRY
                })
                .count();
            if land >= 12 {
                squares.push([x, z]);
            }
        }
    }
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    // `tree_probe RES SEED at X Z`: one 128-block square there, and the trees the rule kept in it, with their stands
    let at: Option<[i32; 2]> = (args.get(3).map(String::as_str) == Some("at"))
        .then(|| [args[4].parse::<i32>().unwrap() & !15, args[5].parse::<i32>().unwrap() & !15]);
    if let Some([ax, az]) = at {
        let _ = ranges_terrain::tree_tally(true);
        let mut kept: BTreeMap<(i32, i32), ProtoChunk> = BTreeMap::new();
        for cz in -4..4 {
            for cx in -4..4 {
                let centre = ChunkPos::new((ax >> 4) + cx, (az >> 4) + cz);
                let mut region: Vec<ProtoChunk> = Vec::new();
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        region.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
                    }
                }
                let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
                worker.decorate(&mut region)?;
                let [_, _, _, _, centre_chunk, _, _, _, _] = region;
                kept.insert((centre.x, centre.z), centre_chunk);
            }
        }
        // grown: wood or leaves (or a mushroom's stem) at the candidate's column, just over the ground
        let mut grown: BTreeMap<String, (usize, usize, BTreeMap<String, usize>)> = BTreeMap::new();
        for (f, x, z) in ranges_terrain::tree_tally(false) {
            let Some(chunk) = kept.get(&(x >> 4, z >> 4)) else { continue };
            let (lx, lz) = (x & 15, z & 15);
            let g = map.column(x, z).ground as i32;
            // the real surface (the map's ground is near it, not always on it), and the trunk's base just over it
            let mut surface = None;
            for y in ((g - 24)..(g + 40)).rev() {
                let b = name_of(chunk.terrain.block(lx, y, lz));
                if !above_ground(b) {
                    surface = Some((y, b.trim_start_matches("minecraft:").to_string()));
                    break;
                }
            }
            let Some((sy, under)) = surface else { continue };
            let ok = (sy + 1..sy + 3).any(|y| {
                let b = name_of(chunk.terrain.block(lx, y, lz));
                b.ends_with("_log") || b.ends_with("_leaves") || b.contains("mushroom") || b.ends_with("_roots")
            }) || name_of(chunk.terrain.block(lx, sy, lz)).ends_with("_roots");
            let e = grown.entry(f.clone()).or_default();
            e.0 += 1;
            e.1 += usize::from(ok);
            if !ok {
                *e.2.entry(under.clone()).or_default() += 1;
            }
            if !ok && std::env::var("TREE_AT_COLUMN").is_ok() && f.contains("flower_forest") {
                let col: Vec<String> = (sy - 1..sy + 8)
                    .map(|y| name_of(chunk.terrain.block(lx, y, lz)).trim_start_matches("minecraft:").to_string())
                    .collect();
                let around: Vec<String> = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|(dx, dz)| {
                    let (nx, nz) = ((lx + dx).clamp(0, 15), (lz + dz).clamp(0, 15));
                    name_of(chunk.terrain.block(nx, sy + 1, nz)).trim_start_matches("minecraft:").to_string()
                }).collect();
                println!("{f} {x} {sy} {z}: {col:?} beside {around:?}");
            }
            if std::env::var("TREE_AT_LIST").is_ok() && f.starts_with("ranges:tree/") {
                let s = rc::ecology::stand(&map, x, z);
                println!("{f} {x} {sy} {z} grown {ok} on {under} grove {:.2} old {:.2} exposed {:.2} wet {:.2} burnt {}",
                    s.grove, s.old, s.exposed, s.wet, s.burnt);
            }
        }
        for (f, (n, ok, on)) in &grown {
            println!("{f:<40} kept {n:>4} grown {ok:>4}   not grown on {on:?}");
        }
        return Ok(());
    }
    // `tree_probe RES SEED dump X Z PART`: the blocks of a tree the rule kept in the chunk at X Z whose form's name holds
    // PART (the nearest to X Z that grew), as one JSON line: its tree blocks (wood, leaves, vines, roots and what grows
    // on them) joined to its trunk, and the ground's top under them, for docs/trees/new-forms.png (tools/tree_sheet.py)
    // (or several: TREE_DUMPS="x,z,part;x,z,part")
    if args.get(3).map(String::as_str) == Some("dump") {
        let mut targets: Vec<(i32, i32, String)> = Vec::new();
        if args.len() > 6 {
            targets.push((args[4].parse()?, args[5].parse()?, args[6].clone()));
        }
        if let Ok(list) = std::env::var("TREE_DUMPS") {
            for t in list.split(';') {
                let v: Vec<&str> = t.split(',').map(str::trim).collect();
                if v.len() == 3 {
                    targets.push((v[0].parse()?, v[1].parse()?, v[2].to_string()));
                }
            }
        }
        for (ax, az, part) in targets {
        let part = part.as_str();
        let centre = ChunkPos::new(ax >> 4, az >> 4);
        // a species: the same chunks decorated first without species, so its blocks are what differs (the
        // neighbouring trees its crown touches left out)
        let species = rc::species::NAMES.iter().any(|n| n.ends_with(part));
        let off: Option<[ProtoChunk; 9]> = if species {
            ranges_terrain::species_off(true);
            let mut r: Vec<ProtoChunk> = Vec::new();
            for dz in -1..=1 {
                for dx in -1..=1 {
                    r.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
                }
            }
            let mut r: [ProtoChunk; 9] = r.try_into().map_err(|_| "region")?;
            worker.decorate(&mut r)?;
            ranges_terrain::species_off(false);
            Some(r)
        } else {
            None
        };
        let _ = ranges_terrain::tree_tally(true);
        let _ = ranges_terrain::species_built();
        let mut region: Vec<ProtoChunk> = Vec::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                region.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
            }
        }
        let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
        worker.decorate(&mut region)?;
        let block = |x: i32, z: i32, y: i32| -> String {
            let (cx, cz) = ((x >> 4) - centre.x, (z >> 4) - centre.z);
            if !(-1..=1).contains(&cx) || !(-1..=1).contains(&cz) {
                return "minecraft:air".to_string();
            }
            name_of(region[((cz + 1) * 3 + cx + 1) as usize].terrain.block(x & 15, y, z & 15)).to_string()
        };
        let block_off = |x: i32, z: i32, y: i32| -> Option<String> {
            let r = off.as_ref()?;
            let (cx, cz) = ((x >> 4) - centre.x, (z >> 4) - centre.z);
            if !(-1..=1).contains(&cx) || !(-1..=1).contains(&cz) {
                return None;
            }
            Some(name_of(r[((cz + 1) * 3 + cx + 1) as usize].terrain.block(x & 15, y, z & 15)).to_string())
        };
        let tree_block = |b: &str| {
            ["_log", "_wood", "_leaves", "vine", "mangrove_roots", "hanging_roots", "cocoa", "bee_nest", "shelf",
             "moss_carpet", "mushroom"].iter().any(|p| b.contains(p))
        };
        let mut done = false;
        let mut tally: Vec<(String, i32, i32)> =
            ranges_terrain::tree_tally(false).into_iter().filter(|(f, _, _)| f.contains(part)).collect();
        // (a species stands at the spot its builder found in the chunk, not the placement's: where it was built)
        let built_at: Vec<(String, [i32; 3])> = ranges_terrain::species_built().into_iter().filter(|(f, _)| f.contains(part)).collect();
        let built: Vec<(String, i32, i32)> = built_at.iter().map(|(f, p)| (f.clone(), p[0], p[2])).collect();
        if species && !built.is_empty() {
            tally = built;
        }
        let kept: Vec<[i32; 2]> = tally.iter().map(|(_, x, z)| [*x, *z]).collect();
        tally.sort_by_key(|(_, x, z)| (x - ax).pow(2) + (z - az).pow(2));
        for (f, x, z) in tally {
            let g = map.column(x, z).ground as i32;
            // (a species: the ground under the origin its builder chose, even under an overhang)
            let at = built_at.iter().find(|(_, p)| p[0] == x && p[2] == z).map(|(_, p)| p[1] - 1);
            let Some(sy) = at.or_else(|| ((g - 24)..(g + 40)).rev().find(|&y| !above_ground(&block(x, z, y)))) else { continue };
            // its base: wood just over the ground at the spot, or (a species' hollow trunk or apart stems) within 2
            let mut base = None;
            'find: for r in 0..=2 {
                for dz in -r..=r {
                    for dx in -r..=r {
                        if let Some(y) = (sy - 1..sy + 5).find(|&y| {
                            let b = block(x + dx, z + dz, y);
                            b.ends_with("_log") || b.ends_with("_wood") || b.ends_with("_roots") || (r == 0 && tree_block(&b) && y > sy)
                        }) {
                            base = Some([x + dx, y, z + dz]);
                            break 'find;
                        }
                    }
                }
            }
            let Some(base) = base else { continue };
            // the tree: its blocks joined (26 ways) to its base, within 14 blocks across and 62 up
            let mut seen = BTreeSet::new();
            let mut todo = vec![base];
            seen.insert(base);
            while let Some([px, py, pz]) = todo.pop() {
                for dy in -1..=1 {
                    // (two across at the same height: a fallen log lies a block or two from its stump)
                    let r: i32 = if dy == 0 { 2 } else { 1 };
                    for dz in -r..=r {
                        for dx in -r..=r {
                            let q = [px + dx, py + dy, pz + dz];
                            if (q[0] - x).abs() > 14 || (q[2] - z).abs() > 14 || q[1] < sy - 5 || q[1] > sy + 62 {
                                continue;
                            }
                            if !seen.contains(&q) && tree_block(&block(q[0], q[2], q[1])) {
                                seen.insert(q);
                                todo.push(q);
                            }
                        }
                    }
                }
            }
            // (a species: every block that differs from the chunks decorated without it)
            if off.is_some() {
                seen.clear();
                for y in sy - 6..sy + 62 {
                    for dz in -14..=14 {
                        for dx in -14..=14 {
                            let (bx, bz) = (x + dx, z + dz);
                            let on = block(bx, bz, y);
                            if block_off(bx, bz, y).is_some_and(|o| o != on) && (tree_block(&on) || on.contains("hanging")) {
                                seen.insert([bx, y, bz]);
                            }
                        }
                    }
                }
            }
            // (built: a species counts only where it set wood of its own)
            if off.is_some() && seen.iter().filter(|&&[bx, by, bz]| { let b = block(bx, bz, by); b.ends_with("_log") || b.ends_with("_wood") || b.contains("roots") }).count() < 4 {
                continue;
            }
            let mut blocks: Vec<serde_json::Value> = seen
                .iter()
                .map(|&[bx, by, bz]| json!([bx - x, by - sy, bz - z, block(bx, bz, by).trim_start_matches("minecraft:")]))
                .collect();
            // the ground's top within 6 blocks, for a footing
            for dz in -6..=6 {
                for dx in -6..=6 {
                    if let Some(gy) = ((sy - 8)..(sy + 8)).rev().find(|&y| {
                        let b = block(x + dx, z + dz, y);
                        !above_ground(&b) || b.contains("water")
                    }) {
                        blocks.push(json!([dx, gy - sy, dz, block(x + dx, z + dz, gy).trim_start_matches("minecraft:"), "ground"]));
                    }
                }
            }
            let biome = rc::ecology::stand(&map, x, z).biome.map_or("", |b| rc::ecology::NAMES[b]);
            println!("{}", json!({"form": f, "at": [x, sy, z], "biome": biome, "blocks": blocks}));
            done = true;
            break;
        }
        if !done {
            // (where kept but not grown: the column there, from 4 under the map's ground)
            let cols: Vec<Vec<String>> = kept
                .iter()
                .map(|&[x, z]| {
                    let g = map.column(x, z).ground as i32;
                    (g - 4..g + 8).map(|y| block(x, z, y).trim_start_matches("minecraft:").to_string()).collect()
                })
                .collect();
            println!("{}", json!({"form": part, "missing": true, "chunk": [ax, az], "kept": kept, "columns": cols}));
        }
        }
        return Ok(());
    }
    // `tree_probe RES SEED grow`: how many of each species' chosen spots grow a tree. Its candidate chunks (one a cell,
    // in its biomes, nearest the middle first) are decorated with species on; where the rule kept the species (the
    // tally: it was chosen there), the same chunks are decorated again without species, and it grew where its own wood
    // or roots differ (4 blocks or more). Up to TREE_GROW_N (12) chosen spots a species, from TREE_GROW_TRY (60)
    // candidates; TREE_SPAN and TREE_ONLY as for `species`. A spot that didn't grow is printed with its ground: the
    // top block's kind, the water over it, the ground's rise across 7 blocks, and wood or leaves standing there.
    if args.get(3).map(String::as_str) == Some("grow") {
        let want: usize = std::env::var("TREE_GROW_N").ok().and_then(|v| v.parse().ok()).unwrap_or(12);
        let tries: usize = std::env::var("TREE_GROW_TRY").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
        let span: i32 = std::env::var("TREE_SPAN").ok().and_then(|v| v.parse().ok()).unwrap_or(6000);
        let mut decorate = |centre: ChunkPos| -> Result<[ProtoChunk; 9], Error> {
            let mut r: Vec<ProtoChunk> = Vec::new();
            for dz in -1..=1 {
                for dx in -1..=1 {
                    r.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
                }
            }
            let mut r: [ProtoChunk; 9] = r.try_into().map_err(|_| "region")?;
            worker.decorate(&mut r)?;
            Ok(r)
        };
        let t0 = Instant::now();
        for &(i, _, cell, radius, ..) in rc::trees::LANDMARKS {
            let i = usize::from(i);
            let name = rc::trees::FORMS[i].0;
            if std::env::var("TREE_ONLY").is_ok_and(|o| !o.split(',').any(|p| name.contains(p))) {
                continue;
            }
            let c = i32::from(cell);
            let r = i32::from(radius);
            let mut cand = Vec::new();
            for cz in (-span / c)..(span / c) {
                for cx in (-span / c)..(span / c) {
                    let (mx, mz) = rc::ecology::landmark_chunk(seed as u64, i, cell, cx * c, cz * c);
                    // (every chunk of the cell's patch)
                    for dz in -r..=r {
                        for dx in -r..=r {
                            if dx * dx + dz * dz > r * r + r {
                                continue;
                            }
                            let (kx, kz) = (mx + dx, mz + dz);
                            let st = rc::ecology::stand(&map, kx * 16 + 8, kz * 16 + 8);
                            let Some(b) = st.biome else { continue };
                            let has = rc::trees::BIOMES
                                .iter()
                                .any(|(n, _, f)| *n == rc::ecology::NAMES[b] && f.iter().any(|(k, _)| usize::from(*k) == i));
                            if has {
                                cand.push((kx, kz));
                            }
                        }
                    }
                }
            }
            cand.sort_by_key(|&(x, z)| (i64::from(x) * 16).pow(2) + (i64::from(z) * 16).pow(2));
            let (mut tried, mut chosen, mut grown, mut trees) = (0usize, 0usize, 0usize, 0usize);
            let mut fails = Vec::new();
            let mut spots = Vec::new();
            for &(kx, kz) in &cand {
                if chosen >= want || tried >= tries {
                    break;
                }
                tried += 1;
                let centre = ChunkPos::new(kx, kz);
                let _ = ranges_terrain::tree_tally(true);
                let _ = ranges_terrain::species_built();
                let on = decorate(centre)?;
                let built: Vec<[i32; 3]> =
                    ranges_terrain::species_built().into_iter().filter(|(f, _)| f == name).map(|(_, p)| p).collect();
                let kept: Vec<(i32, i32)> =
                    ranges_terrain::tree_tally(false).into_iter().filter(|(f, _, _)| f == name).map(|(_, x, z)| (x, z)).collect();
                let Some(&(x, z)) = kept.first() else { continue };
                chosen += 1;
                ranges_terrain::species_off(true);
                let off = decorate(centre);
                ranges_terrain::species_off(false);
                let off = off?;
                let at = |r: &[ProtoChunk; 9], x: i32, z: i32, y: i32| -> String {
                    let (cx, cz) = ((x >> 4) - centre.x, (z >> 4) - centre.z);
                    if !(-1..=1).contains(&cx) || !(-1..=1).contains(&cz) {
                        return String::new();
                    }
                    name_of(r[((cz + 1) * 3 + cx + 1) as usize].terrain.block(x & 15, y, z & 15)).to_string()
                };
                // its own wood: what differs, over the chunk and a margin
                let mut wood = 0;
                for bz in kz * 16 - 12..kz * 16 + 28 {
                    for bx in kx * 16 - 12..kx * 16 + 28 {
                        for y in 50..200 {
                            let b = at(&on, bx, bz, y);
                            if (b.ends_with("_log") || b.ends_with("_wood") || b.contains("roots")) && at(&off, bx, bz, y) != b {
                                wood += 1;
                            }
                        }
                    }
                }
                if wood >= 4 {
                    grown += 1;
                    trees += built.len();
                    if let Some(p) = built.first() {
                        spots.push(format!("{},{},{}", p[0], p[1], p[2]));
                    }
                    continue;
                }
                // why not: the ground at the kept spot, in the chunks without it
                let top = |x: i32, z: i32| (0..320).rev().find(|&y| { let b = at(&off, x, z, y); !above_ground(&b) && !b.contains("water") });
                let g = top(x, z).unwrap_or(0);
                let tb = at(&off, x, z, g).trim_start_matches("minecraft:").to_string();
                let water = (g + 1..g + 8).take_while(|&y| at(&off, x, z, y).contains("water")).count();
                let gs: Vec<i32> = (-3..=3).flat_map(|dz| (-3..=3).map(move |dx| (dx, dz))).filter_map(|(dx, dz)| top(x + dx, z + dz)).collect();
                let rise = gs.iter().max().unwrap_or(&g) - gs.iter().min().unwrap_or(&g);
                let over = (g + 1..g + 4).map(|y| at(&off, x, z, y)).find(|b| b.ends_with("_log") || b.ends_with("_leaves")).unwrap_or_default();
                fails.push(format!("{x},{g},{z}:{tb} water {water} rise {rise}{}", if over.is_empty() { String::new() } else { format!(" {}", over.trim_start_matches("minecraft:")) }));
            }
            println!("{name:<40} tried {tried:>3}  chosen {chosen:>3}  grown {grown:>3}  trees {trees:>3}   {}", fails.join("; "));
            println!("    grown at {}", spots.join(" "));
        }
        eprintln!("{:.0} s", t0.elapsed().as_secs_f64());
        return Ok(());
    }
    // `tree_probe RES SEED species`: each species (a landmark) over the map within 6000 blocks (TREE_SPAN): the cells whose
    // chosen chunk lies in one of its biomes, the trees the rule would keep (the sum of the chances, and a density per
    // square kilometre of those biomes), and its likeliest chunks (x z chance) to decorate with `dump`
    // `tree_probe RES SEED stands`: over TREE_SQUARES' 256-squares, every 4th block, by biome family: the share of the
    // land in a grove, stony (cover or steep: no grove), steep alone, and burnt
    if args.get(3).map(String::as_str) == Some("stands") {
        let list = std::env::var("TREE_SQUARES").unwrap_or_default();
        let mut by: BTreeMap<&str, [usize; 5]> = BTreeMap::new();
        for sq in list.split(';').filter(|t| !t.trim().is_empty()) {
            let v: Vec<i32> = sq.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            let (x0, z0) = (v[0], v[1]);
            for z in (z0..z0 + SIDE).step_by(4) {
                for x in (x0..x0 + SIDE).step_by(4) {
                    let st = rc::ecology::stand(&map, x, z);
                    let Some(b) = st.biome else { continue };
                    let e = by.entry(family(rc::ecology::NAMES[b])).or_default();
                    e[0] += 1;
                    e[1] += usize::from(st.grove > 0.5);
                    e[2] += usize::from(st.stony);
                    e[3] += usize::from(rc::ecology::ground_slope(&map, x, z) as f64 >= 1.0);
                    e[4] += usize::from(st.burnt);
                }
            }
        }
        for (f, e) in by {
            let pc = |k: usize| 100.0 * e[k] as f64 / e[0].max(1) as f64;
            println!("{f:<20} {:>7} samples  grove {:5.1}%  stony {:5.1}%  steep {:5.1}%  burnt {:5.1}%", e[0], pc(1), pc(2), pc(3), pc(4));
        }
        return Ok(());
    }
    if args.get(3).map(String::as_str) == Some("species") {
        // (TREE_SPAN: how far out, 6000 blocks unless given; every other chunk sampled)
        let span: i32 = std::env::var("TREE_SPAN").ok().and_then(|v| v.parse().ok()).unwrap_or(6000);
        let n = rc::trees::LANDMARKS.len();
        let (mut chunks, mut sum) = (vec![0usize; n], vec![0.0f64; n]);
        for kz in (-span / 16..span / 16).step_by(2) {
            for kx in (-span / 16..span / 16).step_by(2) {
                let st = rc::ecology::stand(&map, kx * 16 + 8, kz * 16 + 8);
                let Some(b) = st.biome else { continue };
                let Some((_, _, forms)) = rc::trees::BIOMES.iter().find(|(nm, _, _)| *nm == rc::ecology::NAMES[b]) else { continue };
                for (k, l) in rc::trees::LANDMARKS.iter().enumerate() {
                    if forms.iter().any(|(f, _)| *f == l.0) {
                        chunks[k] += 1;
                        sum[k] += f64::from(rc::ecology::tree_chance(usize::from(l.0), &st));
                    }
                }
            }
        }
        for (k, l) in rc::trees::LANDMARKS.iter().enumerate() {
            let name = rc::trees::FORMS[usize::from(l.0)].0;
            let km2 = chunks[k] as f64 * 4.0 * 256.0 / 1e6;
            println!("{name:<40} {km2:>7.1} km2 of its biomes   {:>6.1} trees / km2 expected", sum[k] * 4.0 / km2.max(1e-9));
        }
        return Ok(());
    }
    // TREE_FIND=biome,biome: list squares (on a 350-block grid) whose centre is in one of those palette biomes
    if let Ok(find) = std::env::var("TREE_FIND") {
        let want: Vec<&str> = find.split(',').collect();
        for z in (-8000..8000).step_by(350) {
            for x in (-8000..8000).step_by(350) {
                let (x, z) = (x & !15, z & !15);
                if let Some(b) = rc::ecology::stand(&map, x + 128, z + 128).biome {
                    if want.contains(&rc::ecology::NAMES[b]) {
                        println!("{} {x} {z}", rc::ecology::NAMES[b]);
                    }
                }
            }
        }
        return Ok(());
    }
    let stride = squares.len().div_ceil(wanted).max(1);
    let mut squares: Vec<[i32; 2]> = squares.into_iter().step_by(stride).take(wanted).collect();
    // TREE_SQUARES="x,z;x,z": measure these squares instead of the grid's
    if let Ok(list) = std::env::var("TREE_SQUARES") {
        squares = list
            .split(';')
            .filter_map(|p| {
                let (x, z) = p.split_once(',')?;
                Some([x.trim().parse::<i32>().ok()? & !15, z.trim().parse::<i32>().ok()? & !15])
            })
            .collect();
    }
    for p in vanilla_hash::spots().into_iter().take(2) {
        vanilla_hash::chunk_hash(&mut worker, &data, p)?;
    }
    let (mut land, mut canopy, mut chunks, mut gen_ms) = (0usize, 0usize, 0usize, 0.0f64);
    let mut by_family: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut heights: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let (mut clumps, mut cut) = (Vec::<f64>::new(), 0usize);
    let mut species_per: Vec<usize> = Vec::new();
    let mut forms_per: Vec<(usize, f64)> = Vec::new();
    let (mut logs, mut stumps) = (0usize, 0usize);
    let mut all_forms: BTreeMap<String, usize> = BTreeMap::new();
    let mut found: BTreeMap<&str, Vec<[i32; 3]>> = BTreeMap::new();
    // TREE_WHERE=part,part: where the forms whose names hold one of those grew (the first few of each)
    let where_parts: Vec<String> =
        std::env::var("TREE_WHERE").map_or(Vec::new(), |v| v.split(',').map(str::to_string).collect());
    let mut where_found: BTreeMap<String, Vec<[i32; 3]>> = BTreeMap::new();
    let n = SIDE as usize;
    for [sx, sz] in &squares {
        let _ = ranges_terrain::tree_tally(true);
        // per column: the canopy's species (index) and height, or none; land or not
        let mut top: Vec<Option<(usize, i32)>> = vec![None; n * n];
        let mut is_land = vec![false; n * n];
        let mut species: Vec<String> = Vec::new();
        let mut square_land = 0usize;
        let mut square_canopy = 0usize;
        let mut grown_here: Vec<(String, i32, i32)> = Vec::new();
        for cz in 0..SIDE / 16 {
            for cx in 0..SIDE / 16 {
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
                // the trees the rule kept in this chunk that grew (a trunk, leaves, roots or a stem just over the
                // real surface)
                for (f, x, z) in ranges_terrain::tree_tally(true) {
                    if x >> 4 != centre.x || z >> 4 != centre.z {
                        continue;
                    }
                    let (lx, lz) = (x & 15, z & 15);
                    let g = map.column(x, z).ground as i32;
                    let Some(sy) = ((g - 24)..(g + 40)).rev().find(|&y| !above_ground(name_of(c.terrain.block(lx, y, lz))))
                    else { continue };
                    let wood = |y: i32| {
                        let b = name_of(c.terrain.block(lx, y, lz));
                        b.ends_with("_log") || b.ends_with("_leaves") || b.contains("mushroom") || b.ends_with("_roots")
                    };
                    // (a species' trunk may be hollow, or its stems apart: wood within 2 blocks of the spot)
                    let near = rc::species::is_species(&f)
                        && (-2..=2).any(|dz: i32| {
                            (-2..=2).any(|dx: i32| {
                                let (qx, qz) = ((lx + dx).clamp(0, 15), (lz + dz).clamp(0, 15));
                                (sy - 1..sy + 5).any(|y| {
                                    let b = name_of(c.terrain.block(qx, y, qz));
                                    b.ends_with("_log") || b.ends_with("_wood") || b.ends_with("_roots")
                                })
                            })
                        });
                    if near || wood(sy + 1) || wood(sy + 2) || name_of(c.terrain.block(lx, sy, lz)).ends_with("_roots") {
                        grown_here.push((f, x, z));
                    }
                }
                for lz in 0..16 {
                    for lx in 0..16 {
                        let (x, z) = (x0 + lx, z0 + lz);
                        let col = map.column(x, z);
                        if col.ground < 63.0 || col.water > rc::DRY {
                            continue;
                        }
                        let g = col.ground as i32;
                        // down from high over the ground: the first block (the canopy, if leaves) and the ground
                        let mut first = None;
                        let mut ground = None;
                        for y in ((g - 30).max(-63)..(g + 64).min(319)).rev() {
                            let b = name_of(c.terrain.block(lx, y, lz));
                            if first.is_none() && b != "minecraft:air" && b != "minecraft:cave_air" && b != "minecraft:snow" {
                                first = Some((b, y));
                            }
                            if !above_ground(b) {
                                ground = Some((b, y));
                                break;
                            }
                        }
                        let Some((gb, gy)) = ground else { continue };
                        if gb.contains("water") || gb == "minecraft:ice" {
                            continue;
                        }
                        let i = ((z - sz) * SIDE + (x - sx)) as usize;
                        is_land[i] = true;
                        square_land += 1;
                        let biome = rc::ecology::surface(&map, x, z, &col).map_or("other", |b| rc::ecology::NAMES[b]);
                        let fam = by_family.entry(family(biome)).or_default();
                        fam.0 += 1;
                        if let Some((b, y)) = first
                            && b.ends_with("_leaves")
                        {
                            let sp = b.trim_start_matches("minecraft:").trim_end_matches("_leaves").replace("flowering_", "");
                            let k = species.iter().position(|s| *s == sp).unwrap_or_else(|| {
                                species.push(sp.clone());
                                species.len() - 1
                            });
                            top[i] = Some((k, y - gy));
                            heights.entry(sp).or_default().push(f64::from(y - gy));
                            square_canopy += 1;
                            fam.1 += 1;
                        }
                        // a lying log at the ground (its west or north end), or a stump
                        let at = |dy: i32| name_of(c.terrain.block(lx, gy + dy, lz));
                        let state = |dy: i32| registry.state(c.terrain.block(lx, gy + dy, lz));
                        let b1 = at(1);
                        if b1.ends_with("_log") {
                            let axis = state(1).and_then(|s| s.properties.get("axis").cloned()).unwrap_or_default();
                            if axis == "x" && (lx == 0 || name_of(c.terrain.block(lx - 1, gy + 1, lz)) != b1) {
                                logs += 1;
                                found.entry("fallen").or_default().push([x, gy + 1, z]);
                            } else if axis == "z" && (lz == 0 || name_of(c.terrain.block(lx, gy + 1, lz - 1)) != b1) {
                                logs += 1;
                                found.entry("fallen").or_default().push([x, gy + 1, z]);
                            } else if axis == "y" {
                                let h = if at(2) == b1 { 2 } else { 1 };
                                let over = at(h + 1);
                                if h <= 2 && (over == "minecraft:air" || !above_ground(over) || over.contains("carpet") || over.contains("mushroom"))
                                    && !over.ends_with("_log") && !over.ends_with("_leaves")
                                {
                                    stumps += 1;
                                    found.entry("stump").or_default().push([x, gy + 1, z]);
                                }
                            }
                        }
                    }
                }
            }
        }
        land += square_land;
        canopy += square_canopy;
        // clumps
        let mut seen = vec![false; n * n];
        for start in 0..n * n {
            if seen[start] || top[start].is_none() {
                continue;
            }
            let (mut size, mut edge) = (0usize, false);
            let mut stack = vec![start];
            seen[start] = true;
            while let Some(i) = stack.pop() {
                size += 1;
                let (x, z) = ((i % n) as i32, (i / n) as i32);
                if x == 0 || z == 0 || x == SIDE - 1 || z == SIDE - 1 {
                    edge = true;
                }
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx < 0 || nz < 0 || nx >= SIDE || nz >= SIDE {
                        continue;
                    }
                    let j = (nz * SIDE + nx) as usize;
                    if !seen[j] && top[j].is_some() {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
            clumps.push(size as f64);
            cut += usize::from(edge);
        }
        // species per 64-block square with trees
        for qz in 0..4 {
            for qx in 0..4 {
                let mut count = vec![0usize; species.len()];
                for z in qz * 64..qz * 64 + 64 {
                    for x in qx * 64..qx * 64 + 64 {
                        if let Some((k, _)) = top[z * n + x] {
                            count[k] += 1;
                        }
                    }
                }
                let s = count.iter().filter(|&&c| c >= 3).count();
                if s > 0 {
                    species_per.push(s);
                }
            }
        }
        // forms the rule kept in the square
        let _ = ranges_terrain::tree_tally(false);
        let tally = grown_here;
        let forms: BTreeSet<String> = tally
            .iter()
            .filter(|(_, x, z)| (sx..&(sx + SIDE)).contains(&x) && (sz..&(sz + SIDE)).contains(&z))
            .map(|(f, _, _)| f.clone())
            .collect();
        for (f, x, z) in &tally {
            *all_forms.entry(f.clone()).or_default() += 1;
            if where_parts.iter().any(|w| f.contains(w.as_str())) {
                let v = where_found.entry(f.clone()).or_default();
                if v.len() < 8 {
                    v.push([*x, map.column(*x, *z).ground as i32, *z]);
                }
            }
            if f.contains("/giant") && found.get("giant").is_none_or(|v| v.len() < 6) {
                found.entry("giant").or_default().push([*x, map.column(*x, *z).ground as i32, *z]);
            }
        }
        let share = square_canopy as f64 / square_land.max(1) as f64;
        forms_per.push((forms.len(), share));
        let c = map.column(sx + 128, sz + 128);
        let b = rc::ecology::surface(&map, sx + 128, sz + 128, &c).map_or("sea", |b| rc::ecology::NAMES[b]);
        println!(
            "square {sx} {sz} ({b}): land {square_land}, canopy {:.1}%, {} forms grown: {forms:?}",
            100.0 * share,
            forms.len()
        );
    }
    println!();
    println!("decorated chunks: {chunks}, {:.1} ms each (3x3 generated each)", gen_ms / chunks.max(1) as f64);
    if rc::ops::prof::on() {
        print!("profile (inclusive; generation and decoration of the measured chunks):
{}", rc::ops::prof::report());
    }
    println!("canopy: {:.1}% of {land} land columns   (Eulyxian ~9%)", 100.0 * canopy as f64 / land.max(1) as f64);
    for (f, (l, c)) in &by_family {
        println!("  {f:<18} {:5.1}% of {l}", 100.0 * *c as f64 / (*l).max(1) as f64);
    }
    let total = clumps.len();
    println!(
        "clumps: {total} ({cut} cut by a square's edge); size median {} p90 {} p99 {} max {}   (Eulyxian 6 / 56 / ~500)",
        percentile(&mut clumps, 0.5),
        percentile(&mut clumps, 0.9),
        percentile(&mut clumps, 0.99),
        percentile(&mut clumps, 1.0)
    );
    let sq = species_per.len().max(1) as f64;
    println!(
        "leaf species per 64-square with trees ({} squares): one {:.0}%, two {:.0}%, three+ {:.0}%   (Eulyxian 50 / 25 / 25)",
        species_per.len(),
        100.0 * species_per.iter().filter(|&&s| s == 1).count() as f64 / sq,
        100.0 * species_per.iter().filter(|&&s| s == 2).count() as f64 / sq,
        100.0 * species_per.iter().filter(|&&s| s >= 3).count() as f64 / sq
    );
    println!("canopy height over the ground, p10 / p50 / p90 / p99 (columns):");
    for (sp, h) in heights.iter_mut() {
        let len = h.len();
        println!(
            "  {sp:<16} {:>3} {:>3} {:>3} {:>3}   ({len})",
            percentile(h, 0.1),
            percentile(h, 0.5),
            percentile(h, 0.9),
            percentile(h, 0.99)
        );
    }
    println!(
        "forms grown per 256-square (canopy share): {:?}",
        forms_per.iter().map(|(f, s)| format!("{f} ({:.0}%)", 100.0 * s)).collect::<Vec<_>>()
    );
    let ha = land as f64 / 10_000.0;
    println!("fallen logs {:.1} / ha, stumps {:.1} / ha ({ha:.1} ha of land)", logs as f64 / ha, stumps as f64 / ha);
    println!("forms grown (all squares): {} distinct", all_forms.len());
    for (f, k) in &all_forms {
        println!("  {f:<40} {k}");
    }
    for (k, v) in &found {
        println!("  first {k}: {:?}", &v[..v.len().min(6)]);
    }
    for (k, v) in &where_found {
        println!("  where {k}: {v:?}");
    }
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
