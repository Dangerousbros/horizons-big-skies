//! A headless check for playtest 5's pits and shafts, in the game's own generator (noise, aquifers, surface,
//! carvers and Ranges' fill_proto; no decoration), on chunks across the map's middle: half on a plain grid, half
//! where a stream runs. Per column, the generated ground's top (the highest solid block, water and plants left
//! out) against the map's:
//! - **deep openings**: dry columns (no map water, no undercut, no arch) whose generated top lies 6 or more blocks
//!   under the map's ground: a cave or a ravine open to the sky. Counted as columns, as openings (4-joined groups of
//!   such columns in a chunk) and as large openings (24+ columns or 16+ deep);
//! - **open shafts**: of those, the ones 24+ deep;
//! - **streams over a gap**: stream columns with air (or loose water) within 8 blocks under the water's floor, and
//!   stream water standing over air (the water falling in).
//! - **dry walled basins**: dry hollows the map has 3+ deep, by the generated ground (the map pits' check is
//!   `ranges-preview terrain`).
//!
//! pit_probe <client resource dir> [seed] [chunks]
//! (DUMP=x,z prints that column's blocks; AT=1 lists examples)
#[path = "vanilla_hash.rs"]
#[allow(dead_code)]
mod vanilla_hash;

use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::worldgen::generator::{GeneratorData, OverworldGenerator};
use serde_json::json;
use std::{collections::BTreeSet, path::Path, sync::Arc, time::Instant};

type Error = Box<dyn std::error::Error + Send + Sync>;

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
    if name == "minecraft:lava" {
        return K::Open;
    }
    const OPEN: &[&str] = &[
        "minecraft:air", "minecraft:cave_air", "minecraft:void_air", "short_grass", "tall_grass", "fern", "flower",
        "tulip", "poppy", "dandelion", "orchid", "allium", "bluet", "daisy", "cornflower", "lily_of", "rose_bush",
        "peony", "lilac", "bush", "sapling", "vine", "mushroom", "sugar_cane", "berry", "carpet", "petals",
        "leaf_litter", "minecraft:snow", "dry_grass", "torchflower", "wildflowers", "lichen", "dripstone",
        "glow_berries", "spore_blossom", "hanging_roots", "moss_carpet", "azalea", "dripleaf",
    ];
    if OPEN.iter().any(|p| name.contains(p)) && !name.ends_with("_block") && name != "minecraft:mushroom_stem" {
        K::Open
    } else {
        K::Solid
    }
}

#[derive(Default)]
struct Tally {
    chunks: usize,
    columns: usize,
    dry_columns: usize,
    open_cols: usize,
    openings: usize,
    large: usize,
    /// large openings by where: [flat far from water, flat near water (under 24), slope (map ground 6+ apart over 8 blocks)]
    large_at: [usize; 3],
    /// lids: a solid block 1-12 over the map's ground (or water) with air or water under it, in a column with no
    /// undercut or arch: over water / over dry ground
    lid_water: usize,
    lid_dry: usize,
    at_lid: Vec<[i32; 3]>,
    shafts: usize,
    deepest: i32,
    stream_cols: usize,
    stream_gap: usize,
    stream_over_air: usize,
    bank_cols: usize,
    bank_high: usize,
    bank_low: usize,
    bank_sum: f64,
    at_bank: Vec<[i32; 4]>,
    /// the generated top against the map's on dry land by distance to water: 0-2, 2-6, 6-12, 12-24, 24-48, 48+
    /// (columns, sum of the difference, under by 2+)
    by_dist: [(usize, f64, usize); 6],
    ms: f64,
    at_open: Vec<[i32; 4]>,
    at_gap: Vec<[i32; 3]>,
}

fn note<const N: usize>(v: &mut Vec<[i32; N]>, p: [i32; N]) {
    if v.len() < 12 && v.iter().all(|q| (q[0] - p[0]).abs() + (q[2] - p[2]).abs() > 64) {
        v.push(p);
    }
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args.get(2).map_or(20261112, |s| s.parse().unwrap());
    let wanted: usize = args.get(3).map_or(800, |s| s.parse().unwrap());
    let registry = load_registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let cont = OverworldGenerator::for_world_with_settings(
        data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?;
    let map = rc::world(seed);
    let mut worker = cont.worker();
    // chunks: a grid on land, and stream chunks
    let (mut grid, mut river) = (BTreeSet::new(), BTreeSet::new());
    for z in (-4000..4000).step_by(48) {
        for x in (-4000..4000).step_by(48) {
            let c = map.column(x, z);
            let key = (x >> 4, z >> 4);
            if c.channel != u32::MAX && c.water > rc::DRY && c.water > 66.0 {
                river.insert(key);
            } else if c.ground >= 64.0 && c.water <= rc::DRY {
                grid.insert(key);
            }
        }
    }
    let pick = |s: &BTreeSet<(i32, i32)>, n: usize| -> Vec<(i32, i32)> {
        let stride = s.len().div_ceil(n).max(1);
        s.iter().copied().step_by(stride).take(n).collect()
    };
    let mut chunks = pick(&grid, wanted / 2);
    chunks.extend(pick(&river, wanted / 2));
    let dump: Option<(i32, i32)> = std::env::var("DUMP").ok().map(|v| {
        let p: Vec<i32> = v.split(',').map(|s| s.trim().parse().unwrap()).collect();
        (p[0], p[1])
    });
    if let Some((x, z)) = dump {
        chunks = vec![(x >> 4, z >> 4)];
    }
    println!("seed {seed}: {} chunks ({} grid, {} stream candidates)", chunks.len(), grid.len(), river.len());
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let mut t = Tally::default();
    for (cx, cz) in chunks {
        let start = Instant::now();
        let chunk = worker.generate_proto(ChunkPos::new(cx, cz))?;
        t.ms += start.elapsed().as_secs_f64() * 1000.0;
        t.chunks += 1;
        let (x0, z0) = (cx * 16, cz * 16);
        let get = |x: i32, y: i32, z: i32| name_of(chunk.terrain.block(x & 15, y.clamp(-64, 319), z & 15));
        if let Some((x, z)) = dump {
            let c = map.cached_column(x, z);
            println!("{x} {z}: ground {:.1} water {:.1} bottom {:.1} channel {} hollow {:?} to_water {:.0}", c.ground, c.water, c.bottom, c.channel != u32::MAX, c.hollow, c.to_water);
            let lo: i32 = std::env::var("DUMPLO").ok().map_or(c.ground as i32 - 40, |v| v.parse().unwrap());
            for y in (lo..=lo + 50).rev() {
                let row: Vec<String> = (-3..=3).map(|d| {
                    let n = get(x + d, y, z);
                    let n = n.trim_start_matches("minecraft:");
                    format!("{:>12}", &n[..n.len().min(11)])
                }).collect();
                println!("{y:4} {}", row.join(""));
            }
            return Ok(());
        }
        // each column: (map top, generated top, open)
        let mut open = [[0i32; 16]; 16];
        for lz in 0..16 {
            for lx in 0..16 {
                let (x, z) = (x0 + lx, z0 + lz);
                let c = map.cached_column(x, z);
                t.columns += 1;
                if c.hollow[0] >= c.hollow[1] && c.ground >= 63.0 && rc::arch::near(&map, x, z).is_none() {
                    let base = c.ground.max(c.water).ceil() as i32;
                    if let Some(y) = (base + 1..base + 12).find(|&y| kind(get(x, y, z)) == K::Solid && kind(get(x, y - 1, z)) != K::Solid) {
                        if c.water > rc::DRY { t.lid_water += 1 } else { t.lid_dry += 1 }
                        if t.at_lid.len() < 12 { t.at_lid.push([x, y, z]) }
                    }
                }
                let stream = c.channel != u32::MAX && c.water > rc::DRY;
                if stream && c.water > 64.0 {
                    t.stream_cols += 1;
                    let top = c.water.ceil() as i32 - 1;
                    // the floor: the first non-water block under the water's surface
                    let floor = (top - 70..=top).rev().find(|&y| kind(get(x, y, z)) != K::Water);
                    match floor {
                        Some(f) if kind(get(x, f, z)) == K::Open => {
                            t.stream_over_air += 1;
                            note(&mut t.at_gap, [x, f, z]);
                        }
                        Some(f) => {
                            if (f - 8..f).any(|y| kind(get(x, y, z)) != K::Solid) {
                                t.stream_gap += 1;
                                note(&mut t.at_gap, [x, f, z]);
                            }
                        }
                        None => {}
                    }
                    continue;
                }
                if c.water > rc::DRY || c.ground < 63.0 || c.hollow[0] < c.hollow[1] {
                    continue;
                }
                if rc::arch::near(&map, x, z).is_some() {
                    continue;
                }
                t.dry_columns += 1;
                let map_top = c.ground.ceil() as i32 - 1;
                let gen_top = (-63..=map_top + 30).rev().find(|&y| kind(get(x, y, z)) == K::Solid).unwrap_or(-64);
                {
                    let d = gen_top - map_top;
                    let k = [2.0, 6.0, 12.0, 24.0, 48.0].iter().position(|&e| c.to_water < e).unwrap_or(5);
                    if d > -6 {
                        let b = &mut t.by_dist[k];
                        b.0 += 1;
                        b.1 += f64::from(d);
                        b.2 += usize::from(d <= -2);
                    }
                }
                // the banks: dry ground 2..12 blocks from a stream, the generated top against the map's
                if c.to_water >= 2.0 && c.to_water <= 12.0 && c.to_sea > 48.0 {
                    let d = gen_top - map_top;
                    t.bank_cols += 1;
                    t.bank_sum += f64::from(d);
                    if d >= 2 {
                        t.bank_high += 1;
                        note(&mut t.at_bank, [x, map_top, z, d]);
                    } else if d <= -2 {
                        t.bank_low += 1;
                    }
                }
                let d = map_top - gen_top;
                if d >= 6 {
                    open[lz as usize][lx as usize] = d;
                    t.open_cols += 1;
                }
            }
        }
        // openings: 4-joined groups in the chunk
        let mut seen = [[false; 16]; 16];
        for lz in 0..16 {
            for lx in 0..16 {
                if open[lz][lx] == 0 || seen[lz][lx] {
                    continue;
                }
                let (mut stack, mut n, mut deep, mut at) = (vec![(lx, lz)], 0, 0, (lx, lz));
                seen[lz][lx] = true;
                while let Some((a, b)) = stack.pop() {
                    n += 1;
                    if open[b][a] > deep {
                        deep = open[b][a];
                        at = (a, b);
                    }
                    for (da, db) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                        let (na, nb) = (a as i32 + da, b as i32 + db);
                        if !(0..16).contains(&na) || !(0..16).contains(&nb) {
                            continue;
                        }
                        let (na, nb) = (na as usize, nb as usize);
                        if open[nb][na] > 0 && !seen[nb][na] {
                            seen[nb][na] = true;
                            stack.push((na, nb));
                        }
                    }
                }
                t.openings += 1;
                t.deepest = t.deepest.max(deep);
                if n >= 24 || deep >= 16 {
                    t.large += 1;
                    let (x, z) = (x0 + at.0 as i32, z0 + at.1 as i32);
                    let mc = map.cached_column(x, z);
                    let g = mc.ground as i32;
                    let hs: Vec<f32> = [(4, 0), (-4, 0), (0, 4), (0, -4)].iter().map(|&(dx, dz)| map.cached_column(x + dx, z + dz).ground).collect();
                    let span = hs.iter().cloned().fold(f32::MIN, f32::max) - hs.iter().cloned().fold(f32::MAX, f32::min);
                    t.large_at[if span >= 6.0 { 2 } else if mc.to_water < 24.0 { 1 } else { 0 }] += 1;
                    note(&mut t.at_open, [x, g, z, deep]);
                }
                if deep >= 24 {
                    t.shafts += 1;
                }
            }
        }
    }
    let n = t.chunks.max(1) as f64;
    println!("proto chunks: {}, {:.1} ms each", t.chunks, t.ms / n);
    println!("deep openings (generated top 6+ under the map's, dry, no undercut): {} columns of {} dry ({:.3}%), {} openings, {} large (24+ columns or 16+ deep), {} 24+ deep, deepest {}",
        t.open_cols, t.dry_columns, 100.0 * t.open_cols as f64 / t.dry_columns.max(1) as f64, t.openings, t.large, t.shafts, t.deepest);
    println!("  large by place: flat far from water {}, flat near water {}, on a slope {}", t.large_at[0], t.large_at[1], t.large_at[2]);
    println!("  large e.g. (x, ground, z, depth) {:?}", t.at_open);
    println!("lids (solid 1-12 over the map's ground or water, air or water under it): over water {}, over dry ground {}, of {} columns   e.g. {:?}",
        t.lid_water, t.lid_dry, t.columns, t.at_lid);
    println!("streams over a gap: {} with air within 8 under the floor, {} standing over air, of {} stream columns   e.g. {:?}",
        t.stream_gap, t.stream_over_air, t.stream_cols, t.at_gap);
    println!("banks (dry, 2-12 from a stream): generated top over the map's by 2+: {} ({:.2}%), under by 2+: {} ({:.2}%), mean {:+.2}, of {}   e.g. (x, map top, z, over) {:?}",
        t.bank_high, 100.0 * t.bank_high as f64 / t.bank_cols.max(1) as f64, t.bank_low, 100.0 * t.bank_low as f64 / t.bank_cols.max(1) as f64,
        t.bank_sum / t.bank_cols.max(1) as f64, t.bank_cols, t.at_bank);
    let names = ["0-2", "2-6", "6-12", "12-24", "24-48", "48+"];
    println!("dry land by distance to water (openings 6+ left out): generated top against the map's, mean / under by 2+: {}",
        (0..6).map(|k| { let b = t.by_dist[k]; format!("{} {:+.2} / {:.0}%", names[k], b.1 / b.0.max(1) as f64, 100.0 * b.2 as f64 / b.0.max(1) as f64) }).collect::<Vec<_>>().join(", "));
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
