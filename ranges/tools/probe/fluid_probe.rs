//! A headless measure of the falls and the surface lava in a Continents world (docs/features-geothermal.md): 256-block
//! squares in the steepest country on a grid across the map (where vanilla's springs come out of the cliffs), every
//! chunk generated and decorated (3x3 about it), seed 20261112 unless given. For each column, the top block under
//! the sky:
//! - a spring out of a cliff: a water or lava source in the rock, no like fluid beside it, a side open to the sky (the
//!   column beside it lower); at generation a spring is that one block, and it becomes a fall when the game runs its
//!   fluid (water only counted on dry land, away from the map's streams, ponds and sea);
//! - surface lava: a column whose top block is lava, outside a geothermal patch (continents ranges_terrain `geothermal_at`);
//! - the geothermal patches' blocks, by kind.
//! Then each per km², and ms a decorated chunk.
//!
//! fluid_probe <client resource dir> [seed] [squares]   (FLUID_SQUARES=x,z;x,z... to give the squares)
//!
//! Copy this to stage/crates/horizon-world/examples/, then (through vcvars)
//!   cargo build --offline --locked --profile fast -p horizon-world --example fluid_probe
use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::worldgen::{
    generator::{GeneratorData, OverworldGenerator, ProtoChunk},
    ranges_terrain,
};
use serde_json::json;
use std::{collections::BTreeMap, path::Path, sync::Arc, time::Instant};

type Error = Box<dyn std::error::Error + Send + Sync>;

const SIDE: i32 = 256;

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args.get(2).map_or(20261112, |s| s.parse().unwrap());
    let wanted: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(12);
    let registry = load_registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let cont = OverworldGenerator::for_world_with_settings(
        data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?;
    let map = rc::world(seed);
    let mut worker = cont.worker();
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let level_of = |s| {
        registry.state(s).and_then(|b| b.properties.get("level").and_then(|l| l.parse::<u8>().ok())).unwrap_or(0)
    };
    // FLUID_SITES=x0,z0,x1,z1: the geothermal sites in that square, and nothing else
    if let Ok(v) = std::env::var("FLUID_SITES") {
        let b: Vec<i32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
        for (p, k) in ranges_terrain::geothermal_sites(seed, b[0], b[1], b[2], b[3]) {
            let (kit, pools) = ranges_terrain::geothermal_kit(seed, p[0], p[2]);
            println!("site {} {} {} {k}: {kit:?}", p[0], p[1], p[2]);
            for (form, q) in pools {
                println!("  {form} {} {} {}", q[0], q[1], q[2]);
            }
        }
        for (p, k) in ranges_terrain::geothermal_lone(seed, b[0], b[1], b[2], b[3]) {
            println!("lone {} {} {} {k}", p[0], p[1], p[2]);
        }
        return Ok(());
    }
    // FLUID_SULFUR=x0,z0,x1,z1: how often sulfur caves lie under the geothermal sites in that square, against chunks on
    // a 512-block grid across it (sulfur blocks in the chunk's ground, undecorated)
    if let Ok(v) = std::env::var("FLUID_SULFUR") {
        let b: Vec<i32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
        let mut sulfur_in = |kx: i32, kz: i32| -> Result<usize, Error> {
            let c = worker.generate_proto(ChunkPos::new(kx, kz))?;
            let mut n = 0;
            for y in -63..64 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        if name_of(c.terrain.block(lx, y, lz)).ends_with("sulfur") {
                            n += 1;
                        }
                    }
                }
            }
            Ok(n)
        };
        let (mut sites, mut with) = (0, 0);
        for (p, k) in ranges_terrain::geothermal_sites(seed, b[0], b[1], b[2], b[3]) {
            // (the site's chunk and the four about it, 48 blocks out)
            let mut n = 0;
            for (dx, dz) in [(0, 0), (48, 0), (-48, 0), (0, 48), (0, -48)] {
                n += sulfur_in((p[0] + dx) >> 4, (p[2] + dz) >> 4)?;
            }
            sites += 1;
            with += usize::from(n > 0);
            println!("site {} {} {k}: sulfur blocks under it {n}", p[0], p[2]);
        }
        let (mut chunks, mut cwith) = (0, 0);
        for z in (b[1]..b[3]).step_by(512) {
            for x in (b[0]..b[2]).step_by(512) {
                chunks += 1;
                cwith += usize::from(sulfur_in(x >> 4, z >> 4)? > 0);
            }
        }
        println!("sites with sulfur under them {with} of {sites}; grid chunks with sulfur {cwith} of {chunks}");
        return Ok(());
    }
    // `fluid_probe RES SEED stack X Z [X Z ...]`: each column's blocks (with their properties) from 4 over its top down
    // 10, decorated: a geyser's vent as the engine holds it
    if args.get(3).map(String::as_str) == Some("stack") {
        let xs: Vec<i32> = args[4..].iter().filter_map(|a| a.parse().ok()).collect();
        for p in xs.chunks(2) {
            let (x, z) = (p[0], p[1]);
            let centre = ChunkPos::new(x >> 4, z >> 4);
            let mut region: Vec<ProtoChunk> = Vec::new();
            for dz in -1..=1 {
                for dx in -1..=1 {
                    region.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
                }
            }
            let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
            worker.decorate(&mut region)?;
            let c = &region[4];
            let (lx, lz) = (x & 15, z & 15);
            let top = (-63..320).rev().find(|&y| {
                let b = name_of(c.terrain.block(lx, y, lz));
                b != "minecraft:air" && b != "minecraft:cave_air" && b != "minecraft:void_air"
            });
            println!("column {x} {z}:");
            if let Some(t) = top {
                for y in (t - 10..=t + 4).rev() {
                    let id = c.terrain.block(lx, y, lz);
                    let props = registry.state(id).map(|s| {
                        let mut v: Vec<String> = s.properties.iter().map(|(k, v)| format!("{k}={v}")).collect();
                        v.sort();
                        v.join(",")
                    });
                    println!("  y {y}: {} [{}]", name_of(id), props.unwrap_or_default());
                }
            }
        }
        return Ok(());
    }
    // `fluid_probe RES SEED dump X Z R`: the top block of every column within R of x z (decorated), as JSON on stdout
    if args.get(3).map(String::as_str) == Some("dump") {
        let (ax, az, r): (i32, i32, i32) = (args[4].parse()?, args[5].parse()?, args[6].parse()?);
        let mut top = Vec::new();
        for kz in ((az - r) >> 4)..=((az + r) >> 4) {
            for kx in ((ax - r) >> 4)..=((ax + r) >> 4) {
                let centre = ChunkPos::new(kx, kz);
                let mut region: Vec<ProtoChunk> = Vec::new();
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        region.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
                    }
                }
                let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
                worker.decorate(&mut region)?;
                let c = &region[4];
                for lz in 0..16 {
                    for lx in 0..16 {
                        let (x, z) = (kx * 16 + lx, kz * 16 + lz);
                        if (x - ax).pow(2) + (z - az).pow(2) > r * r {
                            continue;
                        }
                        if let Some((y, id)) = (-63..320).rev().map(|y| (y, c.terrain.block(lx, y, lz))).find(|&(_, id)| {
                            let b = name_of(id);
                            b != "minecraft:air" && b != "minecraft:cave_air" && b != "minecraft:void_air"
                        }) {
                            // (and under a snow layer or a plant, the block it lies on)
                            let b = name_of(id).trim_start_matches("minecraft:").to_string();
                            let under = name_of(c.terrain.block(lx, y - 1, lz)).trim_start_matches("minecraft:").to_string();
                            top.push(json!([x - ax, z - az, y, b, under]));
                        }
                    }
                }
            }
        }
        let kind = ranges_terrain::geothermal_at(seed, ax, az).unwrap_or("none");
        println!("{}", json!({"at": [ax, map.column(ax, az).ground as i32, az], "kind": kind, "r": r, "top": top}));
        eprintln!("geothermal chunks built {}, with sulfur caves under them {}",
            ranges_terrain::GEOTHERMAL_CHUNKS.load(std::sync::atomic::Ordering::Relaxed),
            ranges_terrain::GEOTHERMAL_SULFUR.load(std::sync::atomic::Ordering::Relaxed));
        return Ok(());
    }
    let _ = ranges_terrain::fluid_tally(true);
    // the steepest squares of land on a 700-block grid (their mean slope over 16 points), unless given
    let mut squares: Vec<[i32; 2]> = Vec::new();
    if let Ok(list) = std::env::var("FLUID_SQUARES") {
        squares = list
            .split(';')
            .filter_map(|p| {
                let (x, z) = p.split_once(',')?;
                Some([x.trim().parse::<i32>().ok()? & !15, z.trim().parse::<i32>().ok()? & !15])
            })
            .collect();
    } else {
        let mut ranked = Vec::new();
        for z in (-6000..6000).step_by(700) {
            for x in (-6000..6000).step_by(700) {
                let (x, z) = (x & !15, z & !15);
                let cols: Vec<_> = (0..16).map(|k| map.column(x + 32 + (k % 4) * 64, z + 32 + (k / 4) * 64)).collect();
                let land = cols.iter().filter(|c| c.ground > 64.0 && c.water <= rc::DRY).count();
                if land >= 12 {
                    let slope = cols.iter().map(|c| f64::from(c.slope)).sum::<f64>() / 16.0;
                    ranked.push((slope, [x, z]));
                }
            }
        }
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        squares = ranked.into_iter().take(wanted).map(|r| r.1).collect();
    }
    let sq: Vec<String> = squares.iter().map(|[x, z]| format!("{x},{z}")).collect();
    println!("squares: {}", sq.join(";"));
    let (mut chunks, mut ms, mut land) = (0usize, 0.0f64, 0usize);
    let (mut falls, mut lava_springs, mut lava, mut lava_geo) = (0usize, 0usize, 0usize, 0usize);
    let mut geo: BTreeMap<String, usize> = BTreeMap::new();
    let mut lava_at: Vec<[i32; 3]> = Vec::new();
    let mut falls_at: Vec<[i32; 3]> = Vec::new();
    for [sx, sz] in &squares {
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
                ms += t.elapsed().as_secs_f64() * 1000.0;
                chunks += 1;
                let c = &region[4];
                let air = |id| {
                    let b = name_of(id);
                    b == "minecraft:air" || b == "minecraft:cave_air" || b == "minecraft:void_air"
                };
                // each column's top block under the sky
                let mut tops = [[-64i32; 16]; 16];
                for lz in 0..16 {
                    for lx in 0..16 {
                        tops[lz as usize][lx as usize] =
                            (-63..320).rev().find(|&y| !air(c.terrain.block(lx, y, lz))).unwrap_or(-64);
                    }
                }
                for lz in 0..16i32 {
                    for lx in 0..16i32 {
                        let (x, z) = (centre.x * 16 + lx, centre.z * 16 + lz);
                        let col = map.column(x, z);
                        if col.ground > 63.0 && col.water <= rc::DRY {
                            land += 1;
                        }
                        let top = tops[lz as usize][lx as usize];
                        let geo_here = ranges_terrain::geothermal_at(seed, x, z);
                        if let Some(kind) = geo_here {
                            *geo.entry(kind.to_string()).or_default() += 1;
                        }
                        // lava under the open sky
                        if name_of(c.terrain.block(lx, top, lz)) == "minecraft:lava" {
                            if geo_here.is_some() {
                                lava_geo += 1;
                            } else {
                                lava += 1;
                                if lava_at.len() < 40 {
                                    lava_at.push([x, top, z]);
                                }
                            }
                        }
                        // a spring in a cliff face: a fluid's source in the rock with no water beside it and a side
                        // open to the sky (the column beside it lower than it), on dry land
                        let dry = col.water <= rc::DRY && col.to_water > 3.0 && col.to_sea > 3.0;
                        for y in ((top - 120).max(-63)..=top).rev() {
                            let id = c.terrain.block(lx, y, lz);
                            let b = name_of(id);
                            let water = b == "minecraft:water";
                            if !(water || b == "minecraft:lava") || level_of(id) != 0 {
                                continue;
                            }
                            let mut open = false;
                            let mut wet = 0;
                            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                                let (nx, nz) = (lx + dx, lz + dz);
                                if !(0..16).contains(&nx) || !(0..16).contains(&nz) {
                                    continue;
                                }
                                let nb = c.terrain.block(nx, y, nz);
                                if name_of(nb) == b {
                                    wet += 1;
                                }
                                if air(nb) && tops[nz as usize][nx as usize] < y {
                                    open = true;
                                }
                            }
                            if open && wet == 0 && (dry || !water) && geo_here.is_none() {
                                if water {
                                    falls += 1;
                                    if falls_at.len() < 40 {
                                        falls_at.push([x, y, z]);
                                    }
                                } else {
                                    lava_springs += 1;
                                    if lava_at.len() < 40 {
                                        lava_at.push([x, y, z]);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let km2 = squares.len() as f64 * f64::from(SIDE * SIDE) / 1e6;
    println!("{} squares, {km2:.2} km2 ({land} land columns); {chunks} chunks, {:.1} ms a decorated chunk", squares.len(), ms / chunks.max(1) as f64);
    println!("springs out of the cliffs (sources open to the sky beside them; each a fall in game): water {falls} ({:.1} per km2), lava {lava_springs} ({:.1} per km2)", falls as f64 / km2, lava_springs as f64 / km2);
    println!("surface lava: {lava} columns ({:.1} per km2) outside geothermal patches; {lava_geo} in them", lava as f64 / km2);
    for (k, v) in &geo {
        println!("geothermal {k}: {v} columns");
    }
    for (k, (asked, kept)) in ranges_terrain::fluid_tally(false) {
        println!("{k}: {kept} of {asked} candidates kept");
    }
    println!("geothermal chunks built {}, with sulfur caves under them {}",
        ranges_terrain::GEOTHERMAL_CHUNKS.load(std::sync::atomic::Ordering::Relaxed),
        ranges_terrain::GEOTHERMAL_SULFUR.load(std::sync::atomic::Ordering::Relaxed));
    let fmt = |v: &[[i32; 3]]| v.iter().map(|p| format!("{} {} {}", p[0], p[1], p[2])).collect::<Vec<_>>().join(", ");
    println!("water springs at: {}", fmt(&falls_at));
    println!("lava at: {}", fmt(&lava_at));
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
