//! A headless check of the deep caves (docs/caves.md) in the game's own generator, with no window and no saves:
//! 1. vanilla's own amounts, in a vanilla world: the budding amethyst in a geode, and the copper ore a chunk's
//!    decoration places (rooms.rs `VANILLA_GEODE_BUDDING`, `VANILLA_COPPER_PER_CHUNK`; set from its numbers);
//! 2. the copper ore in chunks of copper caves, with the deep caves off and on (a child run of this probe with
//!    RANGES_CAVES=deep: `caves::on` is read once a process);
//! 3. the fluid ticks and post-processing marks the game holds after generation on the water the deep rivers write
//!    (none wanted: the rivers are written settled);
//! 4. the structures starting in or reaching the chunks about deep sites, caves off and on, over 20 seeds (the same
//!    wanted);
//! 5. with CAVES_DUMP=DIR, a volume of blocks about a site of each kind, generated and decorated, written to
//!    DIR/<kind>.txt as lines "x y z name" (deepslate and stone left out), for `ranges-preview deep view-dump`.
//!
//! caves_probe <client resource dir> [seed]
//!
//! Built by tools/build_modpack.py --caves-probe.
use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::{
    registry::BlockStateId,
    worldgen::generator::{GeneratorData, GeneratorWorker, OverworldGenerator, ProtoChunk},
};
use rc::caves::deep::{self, Deep, Plan, Put, Type};
use serde_json::json;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
    sync::Arc,
    time::Instant,
};

type Error = Box<dyn std::error::Error + Send + Sync>;

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20261112);
    let registry = load_registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let name_of = move |s: BlockStateId| -> &'static str { registry.state(s).map_or("", |b| b.name.as_str()) };
    let state_of = move |s: BlockStateId| -> String {
        registry.state(s).map_or(String::new(), |b| {
            let mut props: Vec<String> = b.properties.iter().map(|(k, v)| format!("{k}={v}")).collect();
            props.sort();
            if props.is_empty() { b.name.to_string() } else { format!("{}[{}]", b.name, props.join(",")) }
        })
    };
    let continents = |seed: i64| {
        let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
            "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
        OverworldGenerator::for_world_with_settings(data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))
    };

    // the child: caves off; the copper ore about the copper caves, and the structures about the sites, as lines
    if args.get(3).map(String::as_str) == Some("child") {
        let ore = copper_ore(&continents(seed)?, seed, &name_of)?;
        for (k, n) in ore {
            println!("ORE {k} {n}");
        }
        for s in 0..20 {
            for (k, v) in structures(&continents(seed + s)?, seed + s)? {
                println!("STRUCT {k} {v}");
            }
        }
        return Ok(());
    }

    // 1. vanilla's own amounts
    let t = Instant::now();
    let vanilla_stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "minecraft:overworld", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let vanilla = OverworldGenerator::for_world_with_settings(data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&vanilla_stem))?;
    let mut w = vanilla.worker();
    let (mut chunks, mut copper, mut geodes) = (0usize, 0usize, Vec::new());
    for gz in 0..16 {
        for gx in 0..16 {
            let c = ChunkPos::new(gx * 5 - 40, gz * 5 - 40);
            let region = decorated(&mut w, c)?;
            chunks += 1;
            // everything here came of the centre's decoration (its neighbours are only generated)
            let mut budding = Vec::new();
            for p in &region {
                let (x0, z0) = (p.position().x * 16, p.position().z * 16);
                for y in -64..320 {
                    for lz in 0..16 {
                        for lx in 0..16 {
                            let n = name_of(p.terrain.block(lx, y, lz));
                            if n == "minecraft:copper_ore" || n == "minecraft:deepslate_copper_ore" {
                                copper += 1;
                            } else if n == "minecraft:budding_amethyst" {
                                budding.push([x0 + lx, y, z0 + lz]);
                            }
                        }
                    }
                }
            }
            // a chunk's geode: its budding blocks, if it holds any (a geode at most a chunk, rarity 1 in 24)
            if !budding.is_empty() {
                geodes.push(budding.len());
            }
        }
    }
    let mean = geodes.iter().sum::<usize>() as f64 / geodes.len().max(1) as f64;
    println!("vanilla (seed {seed}, {chunks} chunks decorated, {:.0} s):", t.elapsed().as_secs_f64());
    println!("  copper ore a chunk: {:.1}", copper as f64 / chunks as f64);
    println!("  geodes: {}; budding amethyst a geode: mean {mean:.1}, {:?}", geodes.len(), {
        let mut g = geodes.clone();
        g.sort();
        g
    });

    // 2 and 4: the child with the deep caves off, this run with them on
    let t = Instant::now();
    let child = std::process::Command::new(std::env::current_exe()?)
        .arg(&args[1])
        .arg(seed.to_string())
        .arg("child")
        .env("RANGES_CAVES", "deep")
        .output()?;
    if !child.status.success() {
        return Err(format!("the child run failed: {}", String::from_utf8_lossy(&child.stderr)).into());
    }
    let text = String::from_utf8_lossy(&child.stdout);
    let off_ore: BTreeMap<String, usize> =
        text.lines().filter_map(|l| l.strip_prefix("ORE ")).filter_map(|l| l.rsplit_once(' ')).map(|(k, n)| (k.to_owned(), n.parse().unwrap())).collect();
    let off_struct: BTreeMap<String, String> =
        text.lines().filter_map(|l| l.strip_prefix("STRUCT ")).filter_map(|l| l.split_once(' ')).map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
    let cont = continents(seed)?;
    let on_ore = copper_ore(&cont, seed, &name_of)?;
    println!("copper ore in copper caves' chunks (each chunk decorated, its 3x3 generated), deep caves off / on:");
    let (mut off_sum, mut on_sum) = (0, 0);
    for (k, on) in &on_ore {
        let off = off_ore.get(k).copied().unwrap_or(0);
        off_sum += off;
        on_sum += on;
        println!("  {k}: {off} / {on}");
    }
    println!("  all: {off_sum} / {on_sum} ({} chunks)", on_ore.len());
    let mut same = 0;
    let mut differ = Vec::new();
    for s in 0..20 {
        let g = if s == 0 { cont.clone() } else { continents(seed + s)? };
        for (k, v) in structures(&g, seed + s)? {
            if off_struct.get(&k) == Some(&v) {
                same += 1;
            } else {
                differ.push(k);
            }
        }
    }
    println!("structures about the deep sites over 20 seeds: {same} chunks the same caves off and on, {} differ {:?} ({:.0} s)",
        differ.len(), &differ[..differ.len().min(8)], t.elapsed().as_secs_f64());

    // 3. the rivers' water after generation
    let map = rc::world(seed);
    let sites = deep::sites_in(&map, -8192, -8192, 8192, 8192);
    let mut w = cont.worker();
    let (mut water, mut ticks, mut marks, mut wrong, mut tick_any, mut mark_any) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut rivers = 0;
    for s in sites.iter().filter(|s| s.ty == Type::River).take(4) {
        let Plan::River(r) = &s.plan else { continue };
        rivers += 1;
        let want = planned(s);
        // the chunks at its cascades
        let mut cs: Vec<(i32, i32)> = r.cascades.iter().map(|&(k, _)| {
            let p = r.points()[k];
            ((p[0] as i32) >> 4, (p[1] as i32) >> 4)
        }).collect();
        cs.sort();
        cs.dedup();
        for (cx, cz) in cs.into_iter().take(6) {
            let region = decorated(&mut w, ChunkPos::new(cx, cz))?;
            let p = &region[4];
            let (x0, z0) = (cx * 16, cz * 16);
            for t in p.terrain.fluid_ticks().pack(0) {
                tick_any += 1;
                if want.get(&[t.pos.x, t.pos.y, t.pos.z]).is_some_and(|b| b.starts_with("minecraft:water")) {
                    ticks += 1;
                }
            }
            for (sec, list) in p.terrain.postprocessing().iter().enumerate() {
                for &packed in list {
                    let (lx, ly, lz) = (i32::from(packed & 15), i32::from((packed >> 4) & 15), i32::from((packed >> 8) & 15));
                    let at = [x0 + lx, -64 + sec as i32 * 16 + ly, z0 + lz];
                    mark_any += 1;
                    if want.get(&at).is_some_and(|b| b.starts_with("minecraft:water")) {
                        marks += 1;
                    }
                }
            }
            for (&[x, y, z], &b) in &want {
                if x >> 4 != cx || z >> 4 != cz || !b.starts_with("minecraft:water") || y > deep::TOP {
                    continue;
                }
                water += 1;
                let got = state_of(p.terrain.block(x & 15, y, z & 15));
                let want_state = if b.contains('[') { b.to_owned() } else { format!("{b}[level=0]") };
                if got != want_state && !(got == "minecraft:deepslate" || got == "minecraft:calcite") {
                    wrong += 1;
                    if wrong <= 5 {
                        println!("  at {x} {y} {z}: {got}, planned {want_state}");
                    }
                }
            }
        }
    }
    println!("deep rivers ({rivers}, the chunks at their cascades): {water} planned water blocks; {wrong} not as planned; \
              {ticks} fluid ticks and {marks} post-processing marks on them ({tick_any} fluid ticks, {mark_any} marks in those chunks in all)");

    // 5. the volumes
    if let Ok(dir) = std::env::var("CAVES_DUMP") {
        let dir = Path::new(&dir);
        std::fs::create_dir_all(dir)?;
        let mut done = HashSet::new();
        for s in &sites {
            if !done.insert(s.ty) {
                continue;
            }
            let t = Instant::now();
            let (cx, cz) = ((s.min[0] + s.max[0]) / 2, (s.min[2] + s.max[2]) / 2);
            let (x0, z0, half) = (cx - 48, cz - 48, 96);
            let mut grid: HashMap<(i32, i32), ProtoChunk> = HashMap::new();
            let (c0, c1) = ((x0 >> 4) - 1, ((x0 + half) >> 4) + 1);
            let (d0, d1) = ((z0 >> 4) - 1, ((z0 + half) >> 4) + 1);
            for cz in d0..=d1 {
                for cx in c0..=c1 {
                    grid.insert((cx, cz), w.generate_proto(ChunkPos::new(cx, cz))?);
                }
            }
            for cz in d0 + 1..d1 {
                for cx in c0 + 1..c1 {
                    let mut taken = Vec::new();
                    for dz in -1..=1 {
                        for dx in -1..=1 {
                            taken.push(grid.remove(&(cx + dx, cz + dz)).ok_or("chunk")?);
                        }
                    }
                    let mut region: [ProtoChunk; 9] = taken.try_into().map_err(|_| "region")?;
                    w.decorate(&mut region)?;
                    for (k, p) in region.into_iter().enumerate() {
                        grid.insert((cx + k as i32 % 3 - 1, cz + k as i32 / 3 - 1), p);
                    }
                }
            }
            let mut out = String::new();
            for y in -64..=0 {
                for z in z0..z0 + half {
                    for x in x0..x0 + half {
                        let p = &grid[&(x >> 4, z >> 4)];
                        let b = p.terrain.block(x & 15, y, z & 15);
                        let n = name_of(b);
                        if n != "minecraft:deepslate" && n != "minecraft:stone" {
                            out.push_str(&format!("{x} {y} {z} {}\n", state_of(b)));
                        }
                    }
                }
            }
            let file = dir.join(format!("{}.txt", s.ty.name()));
            std::fs::write(&file, out)?;
            println!("dumped {} at {cx} {cz} ({:?} .. {:?}) to {} ({:.0} s)", s.ty.name(), s.min, s.max, file.display(), t.elapsed().as_secs_f64());
        }
    }
    Ok(())
}

/// The 3x3 region about a chunk, generated, and the chunk decorated.
fn decorated(w: &mut GeneratorWorker, c: ChunkPos) -> Result<[ProtoChunk; 9], Error> {
    let mut region = Vec::new();
    for dz in -1..=1 {
        for dx in -1..=1 {
            region.push(w.generate_proto(ChunkPos::new(c.x + dx, c.z + dz))?);
        }
    }
    let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
    w.decorate(&mut region)?;
    Ok(region)
}

/// What a site leaves at each block (the last put at a height), with seals and coats.
fn planned(s: &Deep) -> HashMap<[i32; 3], &'static str> {
    let mut out = HashMap::new();
    let mut puts = Vec::new();
    for z in s.min[2]..=s.max[2] {
        for x in s.min[0]..=s.max[0] {
            puts.clear();
            s.column(x, z, &mut puts);
            for &(y, p) in &puts {
                if matches!(p, Put::Set(_) | Put::Seal(_)) {
                    out.insert([x, y, z], p.block());
                }
            }
        }
    }
    out
}

/// The copper ore in the centre chunk of each of up to 8 chunks a copper cave holds ore in, for its first three
/// caves: "x,z" and the count.
fn copper_ore(g: &OverworldGenerator, seed: i64, name_of: &dyn Fn(BlockStateId) -> &'static str) -> Result<Vec<(String, usize)>, Error> {
    let map = rc::world(seed);
    let mut w = g.worker();
    let mut out = Vec::new();
    for s in deep::sites_in(&map, -8192, -8192, 8192, 8192).iter().filter(|s| s.ty == Type::Copper).take(3) {
        let mut per: BTreeMap<(i32, i32), usize> = BTreeMap::new();
        for (p, b) in planned(s) {
            if b.contains("copper_ore") {
                *per.entry((p[0] >> 4, p[2] >> 4)).or_default() += 1;
            }
        }
        let mut most: Vec<((i32, i32), usize)> = per.into_iter().collect();
        most.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        for ((cx, cz), _) in most.into_iter().take(8) {
            let region = decorated(&mut w, ChunkPos::new(cx, cz))?;
            let p = &region[4];
            let mut n = 0;
            for y in -64..320 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let b = name_of(p.terrain.block(lx, y, lz));
                        if b == "minecraft:copper_ore" || b == "minecraft:deepslate_copper_ore" {
                            n += 1;
                        }
                    }
                }
            }
            out.push((format!("{},{}", cx * 16, cz * 16), n));
        }
    }
    Ok(out)
}

/// The structures (name, start chunk, box) reaching the 3x3 chunks at the middles of the first two deep sites near
/// the origin, generated: "seed:x,z" and the list.
fn structures(g: &OverworldGenerator, seed: i64) -> Result<Vec<(String, String)>, Error> {
    let map = rc::world(seed);
    let mut w = g.worker();
    let mut found: Vec<Deep> = Vec::new();
    'cells: for ring in 0..6i64 {
        for j in 8 - ring..=8 + ring {
            for i in 8 - ring..=8 + ring {
                if (i - 8).abs().max((j - 8).abs()) != ring {
                    continue;
                }
                if let Some(s) = deep::site(&map, i, j) {
                    found.push(s);
                    if found.len() == 2 {
                        break 'cells;
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    for s in found {
        let (cx, cz) = (((s.min[0] + s.max[0]) / 2) >> 4, ((s.min[2] + s.max[2]) / 2) >> 4);
        for dz in -1..=1 {
            for dx in -1..=1 {
                let p = w.generate_proto(ChunkPos::new(cx + dx, cz + dz))?;
                let mut list: Vec<String> = p.structures().into_iter().map(|(n, c, a, b)| format!("{n}@{},{}:{a:?}..{b:?}", c.x, c.z)).collect();
                list.sort();
                out.push((format!("{seed}:{},{}", cx + dx, cz + dz), format!("[{}]", list.join(";"))));
            }
        }
    }
    Ok(out)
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
