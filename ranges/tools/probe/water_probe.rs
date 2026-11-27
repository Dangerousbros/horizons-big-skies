//! A headless check of the water in decorated chunks (playtest 5's water bugs), in the game's own generator, with no
//! window and no saves: chunks on coasts, at stream mouths and along rivers, each generated and decorated with its
//! neighbours (3x3), then counted:
//! - loose water: a water block with air (or a plant, or anything else neither solid nor water) beside or under it,
//!   sea and streams apart; a stream's water over a lower stream column beside it (a fall's lip) is left out;
//! - water standing over dry ground: the top water block with an open block level with it in a dry column beside it;
//! - channels not full: a stream column whose water's surface (ice on it counted as its surface) lies 2 or more blocks under the top of the dry ground
//!   beside it (columns at a step in the stream left out);
//! - wood, leaves and plants in a stream's water or on its bed (water plants left out);
//! - stream beds out at sea: sea columns on a stream's line with a gravel, sand, clay or mud floor; and water over the
//!   sea's level in the sea;
//! - thin sea floor: sea columns with air within SEA_FLOOR blocks under their floor (a cave open under the sea).
//!
//! water_probe <client resource dir> [seed] [chunks]
//!
//! Copy this and vanilla_hash.rs to stage/crates/horizon-world/examples/, then (through vcvars)
//!   cargo build --offline --locked --profile fast -p horizon-world --example water_probe
#[path = "vanilla_hash.rs"]
#[allow(dead_code)]
mod vanilla_hash;

use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::worldgen::generator::{GeneratorData, OverworldGenerator, ProtoChunk};
use serde_json::json;
use std::{collections::BTreeSet, path::Path, sync::Arc, time::Instant};

type Error = Box<dyn std::error::Error + Send + Sync>;

const SEA_FLOOR: i32 = 6;

#[derive(Clone, Copy, PartialEq)]
enum K {
    Solid,
    Water,
    Open,
}

fn kind(name: &str) -> K {
    if name == "minecraft:water" || name == "minecraft:bubble_column" || name.contains("seagrass") || name.contains("kelp") {
        return K::Water;
    }
    const OPEN: &[&str] = &[
        "minecraft:air", "minecraft:cave_air", "minecraft:void_air", "short_grass", "tall_grass", "fern", "flower",
        "tulip", "poppy", "dandelion", "orchid", "allium", "bluet", "daisy", "cornflower", "lily_of", "rose_bush",
        "peony", "lilac", "bush", "sapling", "vine", "mushroom", "sugar_cane", "berry", "carpet", "petals",
        "leaf_litter", "minecraft:snow", "dry_grass", "torchflower", "wildflowers", "lichen",
    ];
    if OPEN.iter().any(|p| name.contains(p)) && !name.ends_with("_block") && name != "minecraft:mushroom_stem" {
        K::Open
    } else {
        K::Solid
    }
}

/// Grown things that never belong in a stream's water or on its bed.
fn grown(name: &str) -> Option<&'static str> {
    if name.ends_with("_log") || name.ends_with("_wood") || name.contains("mangrove_roots") || name.contains("hanging_roots") {
        Some("wood")
    } else if name.contains("leaves") {
        Some("leaves")
    } else if kind(name) == K::Open && !name.contains("air") && name != "minecraft:snow" {
        Some("plants")
    } else {
        None
    }
}

#[derive(Default)]
struct Tally {
    chunks: usize,
    sea_water: usize,
    loose_sea: usize,
    stream_water: usize,
    loose_stream: usize,
    over_dry: usize,
    stream_cols: usize,
    not_full: usize,
    map_high: usize,
    strip_cols: usize,
    strip_chunks: usize,
    mouths: usize,
    blocked: usize,
    wood: usize,
    leaves: usize,
    plants: usize,
    sea_line_cols: usize,
    bed_at_sea: usize,
    over_sea_level: usize,
    sea_cols: usize,
    thin_floor: usize,
    ms: f64,
    at: [Vec<[i32; 3]>; 10],
}

fn note(v: &mut Vec<[i32; 3]>, p: [i32; 3]) {
    if v.len() < 6 && v.iter().all(|q| (q[0] - p[0]).abs() + (q[2] - p[2]).abs() > 24) {
        v.push(p);
    }
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args.get(2).map_or(20261112, |s| s.parse().unwrap());
    let wanted: usize = args.get(3).map_or(1000, |s| s.parse().unwrap());
    let registry = load_registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let cont = OverworldGenerator::for_world_with_settings(
        data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?;
    let map = rc::world(seed);
    // SCAN=1: map columns raised over the sea's level by a stream's lip clamp from ground under it, and stream
    // columns over the sea's floor (every 2 blocks across the middle 12000), and nothing else
    if std::env::var("SCAN").is_ok() {
        let (mut raised, mut wet_sea, mut at) = (0usize, 0usize, Vec::new());
        for z in (-4000..4000).step_by(4) {
            for x in (-4000..4000).step_by(4) {
                let c = map.column(x, z);
                // (land a block or so over the sea, with the sea's ground 2 blocks off on both sides across it)
                let sea_g = |dx: i32, dz: i32| map.column(x + dx, z + dz).ground < 63.0;
                if c.water <= rc::DRY
                    && (63.0..65.0).contains(&c.ground)
                    && ((sea_g(2, 0) && sea_g(-2, 0)) || (sea_g(0, 2) && sea_g(0, -2)))
                    && (sea_g(4, 0) || sea_g(-4, 0)) && (sea_g(0, 4) || sea_g(0, -4))
                {
                    raised += 1;
                    if at.len() < 12 && at.iter().all(|&(px, pz): &(i32, i32)| (px - x).abs() + (pz - z).abs() > 200) {
                        at.push((x, z));
                    }
                }
                if c.channel != u32::MAX && c.water > rc::DRY && c.ground < 63.0 && c.water <= 64.5 {
                    wet_sea += 1;
                }
            }
        }
        println!("narrow land strips in the sea (map): {raised} columns (of every 16th, x and z within 4000), e.g. {at:?}");
        println!("a mouth's stream water over the sea's floor: {wet_sea} columns");
        return Ok(());
    }
    // MAP=x,z,r: the map round x z (one character a column: ~ sea, w a stream's water, # land; the stream's
    // level and to_sea along the middle row), and nothing else
    if let Ok(v) = std::env::var("MAP") {
        let p: Vec<i32> = v.split(',').map(|s| s.trim().parse().unwrap()).collect();
        let (mx, mz, r) = (p[0], p[1], p[2]);
        for z in mz - r..=mz + r {
            let row: String = (mx - r..=mx + r).map(|x| {
                let c = map.column(x, z);
                if c.channel != u32::MAX && c.water > rc::DRY { 'w' } else if c.ground < 63.0 { '~' } else if c.raised > 0.0 { 'r' } else { '#' }
            }).collect();
            println!("{z:6} {row}");
        }
        for x in mx - r..=mx + r {
            let c = map.column(x, mz);
            println!("{x} {mz}: ground {:.1} water {:.1} channel {} to_sea {:.1} raised {:.1}", c.ground, c.water, c.channel != u32::MAX, c.to_sea, c.raised);
        }
        return Ok(());
    }
    let mut worker = cont.worker();
    // the chunks: coasts, mouths and rivers, on a grid across the map's middle
    let (mut coast, mut mouth, mut river) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for z in (-6000..6000).step_by(40) {
        for x in (-6000..6000).step_by(40) {
            let c = map.column(x, z);
            let key = (x >> 4, z >> 4);
            if c.channel != u32::MAX && c.water > rc::DRY {
                if c.water <= 66.0 { mouth.insert(key) } else { river.insert(key) };
            } else if c.channel == u32::MAX && (58.0..68.0).contains(&c.ground) && c.to_sea < 24.0 {
                coast.insert(key);
            }
        }
    }
    // mouths on a finer grid: a stream within 1.5 of the sea's level, with the map's sea 8 blocks off
    for z in (-6000..6000).step_by(16) {
        for x in (-6000..6000).step_by(16) {
            let c = map.column(x, z);
            if c.channel != u32::MAX && c.water > rc::DRY && c.water <= 64.5 {
                let sea = [(8, 0), (-8, 0), (0, 8), (0, -8)].iter().any(|&(dx, dz)| {
                    let o = map.column(x + dx, z + dz);
                    o.ground < 63.0 && (o.water <= rc::DRY || o.water <= o.bottom)
                });
                if sea {
                    mouth.insert((x >> 4, z >> 4));
                }
            }
        }
    }
    let pick = |s: &BTreeSet<(i32, i32)>, n: usize| -> Vec<(i32, i32)> {
        let stride = s.len().div_ceil(n).max(1);
        s.iter().copied().step_by(stride).take(n).collect()
    };
    let mut chunks = pick(&coast, wanted * 45 / 100);
    chunks.extend(pick(&mouth, wanted * 20 / 100));
    chunks.extend(pick(&river, wanted * 35 / 100));
    println!("seed {seed}: {} chunks (of {} coast, {} mouth, {} river candidates)", chunks.len(), coast.len(), mouth.len(), river.len());
    for p in vanilla_hash::spots().into_iter().take(2) {
        vanilla_hash::chunk_hash(&mut worker, &data, p)?;
    }
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let mut t = Tally::default();
    // DUMP=x,z: that column's blocks and map column, and nothing else
    let dump: Option<(i32, i32)> = std::env::var("DUMP").ok().map(|v| {
        let p: Vec<i32> = v.split(',').map(|s| s.trim().parse().unwrap()).collect();
        (p[0], p[1])
    });
    // ONLY=x,z: the whole count, on that block's chunk alone
    let only: Option<(i32, i32)> = std::env::var("ONLY").ok().map(|v| {
        let p: Vec<i32> = v.split(',').map(|s| s.trim().parse().unwrap()).collect();
        (p[0] >> 4, p[1] >> 4)
    });
    let chunks = match (dump, only) {
        (Some((x, z)), _) => vec![(x >> 4, z >> 4)],
        (None, Some(c)) => vec![c],
        _ => chunks,
    };
    for (cx, cz) in chunks {
        let start = Instant::now();
        let mut region: Vec<ProtoChunk> = Vec::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                region.push(worker.generate_proto(ChunkPos::new(cx + dx, cz + dz))?);
            }
        }
        let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
        worker.decorate(&mut region)?;
        t.ms += start.elapsed().as_secs_f64() * 1000.0;
        t.chunks += 1;
        let (x0, z0) = (cx * 16, cz * 16);
        let block = |x: i32, y: i32, z: i32| {
            let (i, j) = ((x >> 4) - cx + 1, (z >> 4) - cz + 1);
            let c = &region[(j * 3 + i) as usize];
            c.terrain.block(x & 15, y.clamp(-64, 319), z & 15)
        };
        let get = |x: i32, y: i32, z: i32| name_of(block(x, y, z));
        // ORES=1 with DUMP: the ores in the whole chunk (all 256 columns, every height), and nothing else
        if let (Some(_), Ok(_)) = (dump, std::env::var("ORES")) {
            let mut n: std::collections::BTreeMap<&str, usize> = Default::default();
            for lz in 0..16 {
                for lx in 0..16 {
                    for y in -64..320 {
                        let b = get(x0 + lx, y, z0 + lz);
                        if b.ends_with("_ore") {
                            *n.entry(b).or_default() += 1;
                        }
                    }
                }
            }
            println!("chunk {cx} {cz} ores: {n:?} (total {})", n.values().sum::<usize>());
            return Ok(());
        }
        if let Some((x, z)) = dump {
            for (dx, dz) in [(-1, 0), (0, 0), (1, 0), (0, -1), (0, 1)] {
                {
                    let c = map.cached_column(x + dx, z + dz);
                    println!("{} {}: ground {:.1} water {:.1} bottom {:.1} channel {} bed {} to_sea {:.0} hollow {:?}", x + dx, z + dz,
                        c.ground, c.water, c.bottom, c.channel != u32::MAX, c.bed, c.to_sea, c.hollow);
                }
            }
            let lo: i32 = std::env::var("DUMPLO").ok().map_or(30, |v| v.parse().unwrap());
            for (ax, az) in [(1, 0), (0, 1)] {
                println!("along {}", if ax == 1 { "x" } else { "z" });
                for y in (lo..=lo + 50).rev() {
                    let row: Vec<String> = (-3..=3).map(|d| {
                        let (bx, bz) = (x + d * ax, z + d * az);
                        let n = get(bx, y, bz);
                        let n = n.trim_start_matches("minecraft:");
                        let lv = registry.state(block(bx, y, bz)).and_then(|b| b.properties.get("level").map(|l| l.to_string()));
                        format!("{:>16}", format!("{}{}", &n[..n.len().min(12)], lv.map_or(String::new(), |l| format!(":{l}"))))
                    }).collect();
                    println!("{y:4} {}", row.join(""));
                }
            }
            return Ok(());
        }
        // the ground's top: solid, and not a feature's block (a tree, a boulder, a mushroom)
        let feature = |n: &str| {
            grown(n).is_some() || n.contains("cobblestone") || n.contains("mushroom_block") || n.contains("bee_nest")
                || n.contains("azalea") || n.contains("moss_carpet")
        };
        let top_solid = |x: i32, z: i32, from: i32| {
            (from - 40..=from).rev().find(|&y| kind(get(x, y, z)) == K::Solid && !feature(get(x, y, z)))
        };
        for lz in 0..16 {
            for lx in 0..16 {
                let (x, z) = (x0 + lx, z0 + lz);
                let c = map.cached_column(x, z);
                let span = rc_span(&c);
                let stream = c.channel != u32::MAX && c.water > rc::DRY;
                let sea = !stream && c.ground < 63.0;
                // water, top down from well over the ground
                let hi = (c.ground.max(c.water) as i32 + 6).clamp(-60, 318);
                let mut water_top: Option<i32> = None;
                for y in (-63..=hi).rev() {
                    let b = block(x, y, z);
                    // ice on a stream (vanilla's freeze, the margin ice of continents::rivers) is its water's surface
                    if stream && water_top.is_none() && name_of(b) == "minecraft:ice" {
                        water_top = Some(y);
                        continue;
                    }
                    if kind(name_of(b)) != K::Water {
                        // the surface water only: the first run of water down from the top (not flooded caves deep
                        // under it, which are the aquifer's)
                        if water_top.is_some() {
                            break;
                        }
                        continue;
                    }
                    // the aquifer's water deep under land and sea is vanilla's, not counted
                    if y < 50 && !stream {
                        break;
                    }
                    // under dry land, only water near the surface (deeper, a cave's, is the aquifer's)
                    if !stream && !sea && (y as f32) < c.ground - 3.0 {
                        break;
                    }
                    water_top.get_or_insert(y);
                    let is_sea = y <= 62 && (sea || c.to_sea <= 0.0);
                    if is_sea { t.sea_water += 1 } else { t.stream_water += 1 }
                    let mut loose = false;
                    for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)] {
                        if kind(get(x + dx, y + dy, z + dz)) != K::Open {
                            continue;
                        }
                        // a fall's lip: the stream beside lies lower
                        if dy == 0 {
                            let n = map.cached_column(x + dx, z + dz);
                            if n.water > rc::DRY && n.water < c.water - 0.5 {
                                continue;
                            }
                        }
                        loose = true;
                    }
                    if loose {
                        if is_sea {
                            t.loose_sea += 1;
                            note(&mut t.at[0], [x, y, z]);
                        } else {
                            t.loose_stream += 1;
                            note(&mut t.at[1], [x, y, z]);
                        }
                    }
                }
                // water over dry ground: the top water block, an open block level with it in a dry column beside it
                if let Some(wt) = water_top {
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let n = map.cached_column(x + dx, z + dz);
                        if rc_span(&n).is_none() && kind(get(x + dx, wt, z + dz)) == K::Open && n.ground >= 63.0 {
                            if !(n.water > rc::DRY && n.water < c.water - 0.5) {
                                t.over_dry += 1;
                                note(&mut t.at[2], [x, wt, z]);
                                break;
                            }
                        }
                    }
                }
                if stream && c.water > 64.0 {
                    t.stream_cols += 1;
                    let Some((top, bottom)) = span else { continue };
                    // channel full: the dry ground beside no more than a block over the water's surface
                    let step = [(1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0), (0, 2), (0, -2)].iter().any(|&(dx, dz)| {
                        let n = map.cached_column(x + dx, z + dz);
                        n.water > rc::DRY && n.channel != u32::MAX && (n.water - c.water).abs() > 0.5
                    });
                    if !step {
                        let wt = water_top.unwrap_or(top);
                        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let n = map.cached_column(x + dx, z + dz);
                            if rc_span(&n).is_some() {
                                continue;
                            }
                            if let Some(g) = top_solid(x + dx, z + dz, wt + 12) {
                                if g >= wt + 2 {
                                    // the map's own high bank (a gorge's wall, a valley side), or the blocks' over it
                                    if n.ground.ceil() as i32 - 1 >= wt + 2 {
                                        t.map_high += 1;
                                        note(&mut t.at[7], [x, wt, z]);
                                    } else {
                                        t.not_full += 1;
                                        note(&mut t.at[3], [x, wt, z]);
                                    }
                                    break;
                                }
                            }
                        }
                    }
                    // grown things in the water or on the bed
                    for y in bottom - 1..=top {
                        let n = get(x, y, z);
                        if n.contains("seagrass") || n.contains("kelp") || n.contains("lily_pad") || n.contains("dripleaf") {
                            continue;
                        }
                        match grown(n) {
                            Some("wood") => {
                                t.wood += 1;
                                note(&mut t.at[4], [x, y, z]);
                            }
                            Some("leaves") => t.leaves += 1,
                            Some(_) => t.plants += 1,
                            None => {}
                        }
                    }
                }
                if c.ground < 63.0 && c.to_sea <= 0.0 && kind(get(x, 63, z)) == K::Water {
                    t.over_sea_level += 1;
                }
                if sea {
                    t.sea_cols += 1;
                    // the floor: the first non-water block under the sea's surface
                    let floor = |x: i32, z: i32| (-63..=62).rev().find(|&y| kind(get(x, y, z)) != K::Water);
                    if let Some(f) = floor(x, z) {
                        if c.channel != u32::MAX {
                            t.sea_line_cols += 1;
                            // a strip: the stream's bed block, where the sea floor off the stream's line is other
                            let n = get(x, f, z);
                            if ["gravel", "sand", "clay", "mud"].iter().any(|b| n == format!("minecraft:{b}")) {
                                let mut off = 0;
                                let mut same = 0;
                                for (dx, dz) in [(6, 0), (-6, 0), (0, 6), (0, -6), (5, 5), (-5, -5), (5, -5), (-5, 5)] {
                                    let o = map.cached_column(x + dx, z + dz);
                                    if o.channel == u32::MAX && o.ground < 63.0 && o.water <= rc::DRY {
                                        if let Some(g) = floor(x + dx, z + dz) {
                                            off += 1;
                                            same += usize::from(get(x + dx, g, z + dz) == n);
                                        }
                                    }
                                }
                                if off >= 2 && same == 0 {
                                    t.bed_at_sea += 1;
                                    note(&mut t.at[5], [x, f, z]);
                                }
                            }
                        }
                        if (f - SEA_FLOOR..f).any(|y| y > -63 && kind(get(x, y, z)) == K::Open)
                            || kind(get(x, f, z)) == K::Open
                        {
                            t.thin_floor += 1;
                            note(&mut t.at[6], [x, f, z]);
                        }
                    }
                }
            }
        }
        // land strips in the sea along a stream's line: ground standing at the sea's surface or over it (a solid
        // block at y 62)
        // with water on both sides across it within 2 blocks, the sea's on one side at least, a stream's map line
        // within 3 blocks
        // (the sea's surface: water at 62 with air over it, where the map has the sea: its ground under the sea's
        // level, no stream's or pond's water)
        let sea_at = |x: i32, z: i32| {
            let c = map.cached_column(x, z);
            c.ground < 63.0 && (c.water <= rc::DRY || c.water <= c.bottom) && kind(get(x, 62, z)) == K::Water
                && kind(get(x, 63, z)) == K::Open
        };
        let mut strip_here = 0;
        for lz in 0..16 {
            for lx in 0..16 {
                let (x, z) = (x0 + lx, z0 + lz);
                // (dry at the sea's surface or over it: a solid block at y 62, where the sea has water)
                let b = get(x, 62, z);
                if kind(b) != K::Solid || feature(b) {
                    continue;
                }
                let across = [
                    ((1, 0), (-1, 0)), ((2, 0), (-2, 0)), ((0, 1), (0, -1)), ((0, 2), (0, -2)),
                    ((1, 1), (-1, -1)), ((1, -1), (-1, 1)), ((2, 2), (-2, -2)), ((2, -2), (-2, 2)),
                ];
                // (water on both sides across it, the sea's on one at least: between two such strips lies the
                // stream's own water, standing out over the sea)
                let water_at = |x: i32, z: i32| kind(get(x, 62, z)) == K::Water && kind(get(x, 63, z)) != K::Solid;
                let both = |(ax, az): (i32, i32), (bx, bz): (i32, i32)| {
                    water_at(x + ax, z + az) && water_at(x + bx, z + bz) && (sea_at(x + ax, z + az) || sea_at(x + bx, z + bz))
                };
                if !across.iter().any(|&(a, b)| both(a, b)) {
                    continue;
                }
                if !(-3..=3).any(|dz| (-3..=3).any(|dx| map.cached_column(x + dx, z + dz).channel != u32::MAX)) {
                    continue;
                }
                strip_here += 1;
                t.strip_cols += 1;
                note(&mut t.at[8], [x, 62, z]);
            }
        }
        if strip_here > 0 {
            t.strip_chunks += 1;
        }
        // blocked mouths: each body of a stream's water at a mouth (a stream column of the map in this chunk, its
        // level within 1.5 of the sea's), followed through the generated surface water (a water block at y 61..=66
        // with nothing solid over it) across the 3x3 chunks: it must reach the open sea (a column the map has as
        // sea, under y 62, with the sea's water in the blocks)
        const W: i32 = 48;
        let (rx, rz) = (x0 - 16, z0 - 16);
        let surf = |x: i32, z: i32| {
            (61..=66).rev().find(|&y| kind(get(x, y, z)) == K::Water).filter(|&y| kind(get(x, y + 1, z)) != K::Solid)
        };
        let open_sea = |x: i32, z: i32| {
            let c = map.cached_column(x, z);
            c.ground < 63.0 && sea_at(x, z)
        };
        let mut seen = vec![false; (W * W) as usize];
        for lz in 0..16 {
            for lx in 0..16 {
                let (x, z) = (x0 + lx, z0 + lz);
                let c = map.cached_column(x, z);
                // (a mouth's water: within a block and a half of the sea's level)
                if c.channel == u32::MAX || c.water <= rc::DRY || c.water > 64.5 {
                    continue;
                }
                // (and the map's sea within 12 blocks: a mouth, not a low stream on a coastal plain)
                let sea_near = (1..=3).any(|r| {
                    (0..16).any(|k| {
                        let a = k as f64 * std::f64::consts::TAU / 16.0;
                        let (sx, sz) = (x + (4.0 * r as f64 * a.cos()).round() as i32, z + (4.0 * r as f64 * a.sin()).round() as i32);
                        let o = map.cached_column(sx, sz);
                        o.ground < 63.0 && (o.water <= rc::DRY || o.water <= o.bottom)
                    })
                });
                if !sea_near {
                    continue;
                }
                let i = ((z - rz) * W + (x - rx)) as usize;
                if seen[i] || surf(x, z).is_none() {
                    continue;
                }
                t.mouths += 1;
                let mut open = false;
                let mut stack = vec![(x, z)];
                seen[i] = true;
                while let Some((qx, qz)) = stack.pop() {
                    // (on through the whole body, so a second start in it isn't counted as another mouth)
                    open |= open_sea(qx, qz);
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let (nx, nz) = (qx + dx, qz + dz);
                        if nx < rx || nz < rz || nx >= rx + W || nz >= rz + W {
                            continue;
                        }
                        let j = ((nz - rz) * W + (nx - rx)) as usize;
                        if !seen[j] && surf(nx, nz).is_some() {
                            seen[j] = true;
                            stack.push((nx, nz));
                        }
                    }
                }
                if !open {
                    t.blocked += 1;
                    note(&mut t.at[9], [x, surf(x, z).unwrap_or(63), z]);
                }
            }
        }
    }
    let n = t.chunks.max(1) as f64;
    println!("decorated chunks: {}, {:.1} ms each (3x3 generated each)", t.chunks, t.ms / n);
    println!("loose sea water: {} of {} sea water blocks   e.g. {:?}", t.loose_sea, t.sea_water, t.at[0]);
    println!("loose stream water: {} of {} stream water blocks (falls' lips left out)   e.g. {:?}", t.loose_stream, t.stream_water, t.at[1]);
    println!("water's surface over dry ground beside it: {} columns   e.g. {:?}", t.over_dry, t.at[2]);
    println!("channels not full (bank 2+ over the water, where the map has it 1 or less): {} of {} stream columns   e.g. {:?}", t.not_full, t.stream_cols, t.at[3]);
    println!("  (and where the map's own bank stands 2+ over the water: {} columns, gorges and valley sides)   e.g. {:?}", t.map_high, t.at[7]);
    println!("in a stream's water or on its bed: wood {}, leaves {}, plants {}   wood e.g. {:?}", t.wood, t.leaves, t.plants, t.at[4]);
    println!("stream bed strip out at sea (a bed block the sea floor beside lacks): {} of {} sea columns on a stream's line   e.g. {:?}", t.bed_at_sea, t.sea_line_cols, t.at[5]);
    println!("water at y 63 over ground under the sea's level, at sea: {} columns", t.over_sea_level);
    println!("land strips in the sea on a stream's line: {} columns in {} chunks   e.g. {:?}", t.strip_cols, t.strip_chunks, t.at[8]);
    println!("blocked mouths (a stream's water near the sea not joined to the open sea through water): {} of {}   e.g. {:?}", t.blocked, t.mouths, t.at[9]);
    println!("thin sea floor (air within {SEA_FLOOR} under it): {} of {} sea columns   e.g. {:?}", t.thin_floor, t.sea_cols, t.at[6]);
    Ok(())
}

/// The map's water span at a column (as terrain.rs `water_span`): top and bottom y, or None.
fn rc_span(c: &rc::Column) -> Option<(i32, i32)> {
    if c.water <= rc::DRY || c.water <= c.bottom {
        let g = f64::from(c.ground);
        return (g < 63.0 && g >= 50.0).then(|| (62, g.floor() as i32 + 1)).filter(|&(t, b)| b <= t);
    }
    let top = c.water.ceil() as i32 - 1;
    let bottom = (c.bottom.floor() as i32).max(top - 64);
    (bottom <= top).then_some((top, bottom))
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
