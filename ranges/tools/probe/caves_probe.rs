//! A headless check of the deep caves (docs/caves.md) in the game's own generator, with no window and no saves:
//! 1. vanilla's own amounts, in a vanilla world: the budding amethyst in a geode, and the copper ore a chunk's
//!    decoration places (rooms.rs `VANILLA_GEODE_BUDDING`, `VANILLA_COPPER_PER_CHUNK`; set from its numbers);
//! 2. the copper ore in chunks of copper caves, with the deep caves off and on (a child run of this probe with
//!    RANGES_CAVES=deep: `caves::on` is read once a process);
//!    The same child runs count the copper regions' old machine (deep/machine.rs) in their showcase chunks, with the
//!    block ticks and post-processing marks the game holds there.
//! 3. the fluid ticks and post-processing marks the game holds after generation on the water the deep rivers write
//!    (none wanted: the rivers are written settled);
//! 4. the structures starting in or reaching the chunks about deep sites, caves off and on, over 20 seeds (the same
//!    wanted);
//! 5. with CAVES_DUMP=DIR, a volume of blocks about a river and about the heart of a region of each kind (a copper
//!    region's trial chamber), generated and decorated, written to DIR/<kind>.txt as lines "x y z name" (deepslate
//!    and stone left out), for `ranges-preview deep view-dump`; and a wide map of each region (DIR/<kind>-level.txt,
//!    lines "x z y name" at a few heights), for the cutaways;
//! 6. the time a chunk takes to generate about the regions' middles, deep caves off and on.
//!
//! caves_probe <client resource dir> [seed]
//!
//! Built by tools/build_modpack.py --caves-probe.
use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::{
    registry::BlockStateId,
    worldgen::generator::{GeneratorData, GeneratorWorker, OverworldGenerator, ProtoChunk},
};
use rc::caves::deep::region::{self, Region, Style};
use rc::caves::deep::{self, Deep, Plan, Put, Type};
use serde_json::json;
use std::{
    collections::{BTreeMap, HashMap},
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
        OverworldGenerator::for_world_with_settings(data.clone(), seed, "minecraft:normal", "minecraft:overworld", true, Some(&stem))
    };

    // the child: caves off; the ores about the regions, and the structures about the sites and regions, as lines
    if args.get(3).map(String::as_str) == Some("time") {
        println!("TIME {}", chunk_time(&continents(seed)?, seed)?);
        return Ok(());
    }
    if args.get(3).map(String::as_str) == Some("starts") {
        for s in [seed, 7, 424242] {
            trial_chambers(&continents(s)?, s)?;
        }
        return Ok(());
    }
    if args.get(3).map(String::as_str) == Some("sblk") {
        for (k, v) in structure_blocks(&continents(seed)?, seed, &state_of)? {
            println!("SBLK {k} {v}");
        }
        return Ok(());
    }
    if args.get(3).map(String::as_str) == Some("child") {
        let ore = copper_ore(&continents(seed)?, seed, &name_of)?;
        for (k, n) in ore {
            println!("ORE {k} {n}");
        }
        for (k, v) in hanging(&continents(seed)?, seed, &state_of)? {
            println!("FAULT {k} {v}");
        }
        for (k, v) in machine(&continents(seed)?, seed, &state_of)? {
            println!("MACH {k} {v}");
        }
        for s in 0..20 {
            for (k, v) in structures(&continents(seed + s)?, seed + s)? {
                println!("STRUCT {k} {v}");
            }
            if s < 4 {
                for (k, v) in structure_blocks(&continents(seed + s)?, seed + s, &state_of)? {
                    println!("SBLK {k} {v}");
                }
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
    let mut vanilla_biomes: BTreeMap<String, usize> = BTreeMap::new();
    for gz in 0..16 {
        for gx in 0..16 {
            let c = ChunkPos::new(gx * 5 - 40, gz * 5 - 40);
            let region = decorated(&mut w, c)?;
            chunks += 1;
            // the biomes a vanilla world chooses: never one of Ranges'
            for y in (-64..320).step_by(4) {
                for q in (0..16).step_by(4) {
                    *vanilla_biomes.entry(region[4].biome_at(q, y, q).to_owned()).or_default() += 1;
                }
            }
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
    let ranges_in_vanilla: Vec<_> = vanilla_biomes.iter().filter(|(n, _)| n.starts_with("ranges:")).collect();
    println!(
        "  biomes in the vanilla world: {} kinds, Ranges' among them: {ranges_in_vanilla:?} (cave biomes seen: {:?})",
        vanilla_biomes.len(),
        vanilla_biomes.iter().filter(|(n, _)| n.contains("cave") || n.contains("deep_dark")).collect::<Vec<_>>()
    );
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
    let text = String::from_utf8_lossy(&child.stdout).into_owned();
    // the caves-on side in a child of its own too (each seed's map is kept a process: 20 of them in this one would not
    // fit beside the dumps)
    let child_on = std::process::Command::new(std::env::current_exe()?).arg(&args[1]).arg(seed.to_string()).arg("child").output()?;
    if !child_on.status.success() {
        return Err(format!("the caves-on child run failed: {}", String::from_utf8_lossy(&child_on.stderr)).into());
    }
    let text_on = String::from_utf8_lossy(&child_on.stdout).into_owned();
    let ores = |t: &str| -> BTreeMap<String, usize> {
        t.lines().filter_map(|l| l.strip_prefix("ORE ")).filter_map(|l| l.rsplit_once(' ')).map(|(k, n)| (k.to_owned(), n.parse().unwrap())).collect()
    };
    let structs = |t: &str| -> BTreeMap<String, String> {
        t.lines().filter_map(|l| l.strip_prefix("STRUCT ")).filter_map(|l| l.split_once(' ')).map(|(k, v)| (k.to_owned(), v.to_owned())).collect()
    };
    let (off_ore, on_ore, off_struct, on_struct) = (ores(&text), ores(&text_on), structs(&text), structs(&text_on));
    // what hangs in the air, caves off and on
    {
        let faults = |t: &str| -> BTreeMap<String, (usize, usize, String)> {
            t.lines()
                .filter_map(|l| l.strip_prefix("FAULT "))
                .filter_map(|l| {
                    let mut it = l.splitn(4, ' ');
                    Some((it.next()?.to_owned(), (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next().unwrap_or("").to_owned())))
                })
                .collect()
        };
        let (off, on) = (faults(&text), faults(&text_on));
        let sum = |m: &BTreeMap<String, (usize, usize, String)>| m.values().fold((0, 0), |a, v| (a.0 + v.0, a.1 + v.1));
        let ((fo, uo), (fn_, un)) = (sum(&off), sum(&on));
        println!("hanging blocks in {} decorated chunks of the regions and hearts (y {} to {}), caves off / on: floating {fo} / {fn_}, unsupported {uo} / {un}", on.len(), deep::FLOOR - 6, deep::TOP);
        for (k, v) in &on {
            if v.0 + v.1 > 0 {
                println!("  {k}: {} floating, {} unsupported: {}", v.0, v.1, v.2);
            }
        }
    }
    // the copper regions' old machine: its blocks, and the ticks and updates the game holds on them, caves off and on
    {
        let mach = |t: &str| -> BTreeMap<String, Vec<usize>> {
            t.lines()
                .filter_map(|l| l.strip_prefix("MACH "))
                .filter_map(|l| l.split_once(' '))
                .map(|(k, v)| (k.to_owned(), v.split(' ').filter_map(|n| n.parse().ok()).collect()))
                .collect()
        };
        let (off, on) = (mach(&text), mach(&text_on));
        let sum = |m: &BTreeMap<String, Vec<usize>>| m.values().fold(vec![0usize; 16], |mut a, v| {
            for (k, n) in v.iter().enumerate() {
                a[k] += n;
            }
            a
        });
        let (o, n) = (sum(&off), sum(&on));
        println!(
            "the copper regions' old machine in {} decorated chunks (9 a region): gears' cut copper {}, bulbs {}, grates {}, rods {}, vents {}, \
             redstone blocks {}, dust {}, repeaters {}, torches {}; within {} of a power source: {} (off {}); block ticks {} (off {}), \
             post-processing marks {} (off {}); slag streams' lava {} (off {}), lava beside or over air or water {} (off {}), raw blocks {} \
             (off {}), fluid ticks {} (off {})",
            on.len(), n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8], deep::machine::QUIET, n[9], o[9], n[10], o[10], n[11], o[11],
            n[12], o[12], n[15], o[15], n[13], o[13], n[14], o[14]
        );
    }
    // the structures' own blocks, decorated, caves off and on
    {
        let blocks = |t: &str| -> BTreeMap<String, String> {
            t.lines().filter_map(|l| l.strip_prefix("SBLK ")).filter_map(|l| l.split_once(' ')).map(|(k, v)| (k.to_owned(), v.to_owned())).collect()
        };
        let (mut off, mut on) = (blocks(&text), blocks(&text_on));
        // the strongholds found (one a seed): where, how many chunks, and their portal rooms' frames
        let starts: Vec<(String, String, Option<String>)> = on
            .iter()
            .filter(|(k, _)| k.ends_with("|stronghold-start"))
            .map(|(k, v)| (k.clone(), v.replace('_', " "), off.get(k).map(|o| o.replace('_', " "))))
            .collect();
        on.retain(|k, _| !k.ends_with("|stronghold-start"));
        off.retain(|k, _| !k.ends_with("|stronghold-start"));
        let held: Vec<&String> = on.keys().filter(|k| k.contains("stronghold")).collect();
        let held_differ = held.iter().filter(|k| off.get(**k) != on.get(**k)).count();
        println!("strongholds (the nearest the origin, 4 seeds): {starts:?}; {} chunks with a stronghold's pieces, {held_differ} differ caves off and on", held.len());
        let n: usize = on.values().filter_map(|v| v.split_once(' ')).map(|(_, n)| n.parse::<usize>().unwrap_or(0)).sum();
        let differ: Vec<&String> = on.iter().filter(|(k, v)| off.get(*k) != Some(*v)).map(|(k, _)| k).collect();
        let names: std::collections::BTreeSet<&str> = on.keys().filter_map(|k| k.split('|').nth(1)).collect();
        println!(
            "structures' own blocks (decorated chunks round two trial chambers, three river crossings of a structure and a stronghold, and the starts in them, 4 seeds): {} chunks, {n} blocks inside their pieces, {} chunks differ caves off and on {differ:?}; structures {names:?}",
            on.len(),
            differ.len()
        );
    }
    let cont = continents(seed)?;
    println!("ore in the regions' chunks (each chunk decorated, its 3x3 generated), deep caves off / on:");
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
    for (k, v) in &on_struct {
        if off_struct.get(k) == Some(v) {
            same += 1;
        } else {
            differ.push(k.clone());
        }
    }
    println!("structures about the deep sites, the regions' hearts and the copper regions' trial chambers over 20 seeds: {same} chunks the same caves off and on, {} differ {:?} ({:.0} s)",
        differ.len(), &differ[..differ.len().min(8)], t.elapsed().as_secs_f64());

    trial_chambers(&cont, seed)?;

    // the nearest ice cavern's biome: the engine's against the upper tier's band
    {
        let map = rc::world(seed);
        let mut w = cont.worker();
        let mut near = rc::caves::upper::cavern::caverns_near(&map, 0, 0, 6000);
        near.sort_by(|a, b| a.min[0].hypot(a.min[1]).total_cmp(&b.min[0].hypot(b.min[1])));
        match near.first() {
            None => println!("ice caverns: none within 6000 blocks"),
            Some(cav) => {
                let t = Instant::now();
                let (mut owned, mut wrong, mut leak) = (0usize, 0usize, 0usize);
                let mut seen: BTreeMap<String, usize> = BTreeMap::new();
                let mut lines = String::new();
                let (c0, c1) = (((cav.min[0] as i32) >> 4).max(((cav.max[0] as i32) >> 4) - 24), (cav.max[0] as i32) >> 4);
                let (d0, d1) = (((cav.min[1] as i32) >> 4).max(((cav.max[1] as i32) >> 4) - 24), (cav.max[1] as i32) >> 4);
                for qz in d0..=d1 {
                    for qx in c0..=c1 {
                        let p = w.generate_proto(ChunkPos::new(qx, qz))?;
                        for lz in (0..16i32).step_by(4) {
                            for lx in (0..16i32).step_by(4) {
                                let (x, z) = (qx * 16 + lx, qz * 16 + lz);
                                let c = map.cached_column(x, z);
                                let band = rc::caves::upper::ice_cavern_band(&map, x, z, &c);
                                for y in (-64..320).step_by(4) {
                                    if y as f32 >= c.ground - rc::ecology::SURFACE_DEPTH {
                                        break;
                                    }
                                    let name = p.biome_at(lx, y, lz).to_owned();
                                    let inside = band.is_some_and(|(lo, hi)| y >= lo && y <= hi);
                                    if inside {
                                        owned += 1;
                                        wrong += usize::from(name != "ranges:ice_caves");
                                    } else if name == "ranges:ice_caves" {
                                        leak += 1;
                                    }
                                    if y % 16 == 0 {
                                        *seen.entry(name.clone()).or_default() += 1;
                                        lines.push_str(&format!("{x} {z} {y} {name}\n"));
                                    }
                                }
                            }
                        }
                    }
                }
                println!(
                    "ice cavern at {:.0} {:.0}..{:.0} {:.0}: {owned} quarts in its band, {wrong} not ranges:ice_caves, {leak} ranges:ice_caves outside it ({:.0} s); seen {seen:?}",
                    cav.min[0], cav.min[1], cav.max[0], cav.max[1], t.elapsed().as_secs_f64()
                );
                if let Ok(dir) = std::env::var("CAVES_DUMP") {
                    std::fs::create_dir_all(&dir)?;
                    std::fs::write(Path::new(&dir).join("ice-biome.txt"), lines)?;
                }
            }
        }
    }

    // the nearest oasis's and its desert caves' biomes: the engine's against the upper tier's bands
    {
        use rc::caves::upper::desert;
        let map = rc::world(seed);
        let mut w = cont.worker();
        let mut near = desert::oases_near(&map, 0, 0, 6000);
        near.sort_by(|a, b| a.x.hypot(a.z).total_cmp(&b.x.hypot(b.z)));
        match near.first() {
            None => println!("oases: none within 6000 blocks"),
            Some(o) => {
                let t = Instant::now();
                // (oasis, desert caves): quarts in the band, not its biome; and each biome's quarts outside its band
                let (mut owned, mut wrong, mut leak) = ([0usize; 2], [0usize; 2], [0usize; 2]);
                let mut seen: BTreeMap<String, usize> = BTreeMap::new();
                let mut lines = String::new();
                let reach = (o.r as i32 + 96) >> 4;
                let (cx, cz) = ((o.x as i32) >> 4, (o.z as i32) >> 4);
                for qz in cz - reach..=cz + reach {
                    for qx in cx - reach..=cx + reach {
                        let p = w.generate_proto(ChunkPos::new(qx, qz))?;
                        for lz in (0..16i32).step_by(4) {
                            for lx in (0..16i32).step_by(4) {
                                let (x, z) = (qx * 16 + lx, qz * 16 + lz);
                                let c = map.cached_column(x, z);
                                let (oasis, dry) = desert::bands(&map, x, z, &c);
                                let ice = rc::caves::upper::ice_cavern_band(&map, x, z, &c);
                                for y in (-64..320).step_by(4) {
                                    if y as f32 >= c.ground - rc::ecology::SURFACE_DEPTH {
                                        break;
                                    }
                                    let name = p.biome_at(lx, y, lz).to_owned();
                                    let within = |b: Option<(i32, i32)>| b.is_some_and(|(lo, hi)| y >= lo && y <= hi);
                                    let k = if within(ice) {
                                        None
                                    } else if within(oasis) {
                                        Some(0)
                                    } else if within(dry) {
                                        Some(1)
                                    } else {
                                        None
                                    };
                                    let ids = ["ranges:oasis_caves", "ranges:desert_caves"];
                                    if let Some(k) = k {
                                        owned[k] += 1;
                                        wrong[k] += usize::from(name != ids[k]);
                                    }
                                    for (j, id) in ids.iter().enumerate() {
                                        leak[j] += usize::from(name == *id && k != Some(j));
                                    }
                                    if y % 8 == 0 {
                                        *seen.entry(name.clone()).or_default() += 1;
                                        lines.push_str(&format!("{x} {z} {y} {name}\n"));
                                    }
                                }
                            }
                        }
                    }
                }
                println!(
                    "oasis at {:.0} {:.0}: {} quarts in its band, {} not ranges:oasis_caves, {} ranges:oasis_caves outside it; desert caves about it: {} quarts in their band, {} not ranges:desert_caves, {} ranges:desert_caves outside it ({:.0} s); seen {seen:?}",
                    o.x, o.z, owned[0], wrong[0], leak[0], owned[1], wrong[1], leak[1], t.elapsed().as_secs_f64()
                );
                if let Ok(dir) = std::env::var("CAVES_DUMP") {
                    std::fs::create_dir_all(&dir)?;
                    std::fs::write(Path::new(&dir).join("desert-biome.txt"), lines)?;
                }
            }
        }
    }

    // 3. the rivers' water after generation
    let map = rc::world(seed);
    let sites = deep::sites_in(&map, -8192, -8192, 8192, 8192);
    let mut w = cont.worker();
    let (mut water, mut ticks, mut marks, mut wrong, mut tick_any, mut mark_any) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut rivers = 0;
    let (mut in_piece, mut by_piece) = (0usize, 0usize);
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
            // the structure pieces about the chunk (the water is kept DRY_OF_STRUCTURES off them, and nothing is cut in them)
            let mut pieces = Vec::new();
            for (_, at, _, _) in p.structures() {
                for st in w.structure_starts(at) {
                    for piece in &st.pieces {
                        pieces.push(piece.bounding_box());
                    }
                }
            }
            let off_pieces = |q: [i32; 3]| {
                pieces.iter().map(|b| (0..3).map(|i| (b.min[i] - q[i]).max(q[i] - b.max[i]).max(0)).max().unwrap_or(0)).min().unwrap_or(i32::MAX)
            };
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
                if got != want_state {
                    wrong += 1;
                    let d = off_pieces([x, y, z]);
                    if d == 0 {
                        in_piece += 1;
                    } else if d <= deep::DRY_OF_STRUCTURES {
                        by_piece += 1;
                    }
                    if wrong <= 5 {
                        println!("  at {x} {y} {z}: {got}, planned {want_state}");
                    }
                }
            }
        }
    }
    println!("deep rivers ({rivers}, the chunks at their cascades): {water} planned water blocks; {wrong} not as planned \
              ({in_piece} inside a structure piece, {by_piece} within {} of one); \
              {ticks} fluid ticks and {marks} post-processing marks on them ({tick_any} fluid ticks, {mark_any} marks in those chunks in all)", deep::DRY_OF_STRUCTURES);

    // 5. the volumes
    if let Ok(dir) = std::env::var("CAVES_DUMP") {
        let dir = Path::new(&dir);
        std::fs::create_dir_all(dir)?;
        // a river, and each kind of region's heart (a copper region's chamber)
        let mut places: Vec<(String, i32, i32, i32)> = Vec::new();
        if let Some(s) = sites.iter().find(|s| s.ty == Type::River) {
            places.push(("river".into(), (s.min[0] + s.max[0]) / 2, (s.min[2] + s.max[2]) / 2, 96));
        }
        for (style, r) in showcase(&map) {
            let (cx, cz) = match &r.heart {
                Some(h) => (h.c[0] as i32, h.c[1] as i32),
                None => (r.c[0] as i32, r.c[1] as i32),
            };
            places.push((style_name(style).into(), cx, cz, 160));
        }
        for (name, cx, cz, half) in places {
            let t = Instant::now();
            let (x0, z0) = (cx - half / 2, cz - half / 2);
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
            let file = dir.join(format!("{name}.txt"));
            std::fs::write(&file, out)?;
            println!("dumped {name} at {cx} {cz} to {} ({:.0} s)", file.display(), t.elapsed().as_secs_f64());
        }
        // the wide maps: each region and round it, generated (the fill is the generation's), at a few heights
        for (style, r) in showcase(&map) {
            let t = Instant::now();
            let half = (r.reach() as i32 + 48) & !15;
            let (cx, cz) = ((r.c[0] as i32) >> 4, (r.c[1] as i32) >> 4);
            let n = half >> 4;
            let mut out = String::new();
            let mut biomes = String::new();
            let (mut owned, mut wrong, mut vanilla_in) = (0usize, 0usize, 0usize);
            let mut seen: BTreeMap<String, usize> = BTreeMap::new();
            for qz in cz - n..=cz + n {
                for qx in cx - n..=cx + n {
                    let p = w.generate_proto(ChunkPos::new(qx, qz))?;
                    // the engine's biomes, a quart at a time (sampled at the quart's corner), against the regions' bands
                    for y in [-16, -24, -32, -40, -48] {
                        for lz in (0..16i32).step_by(4) {
                            for lx in (0..16i32).step_by(4) {
                                let (x, z) = (qx * 16 + lx, qz * 16 + lz);
                                let name = p.biome_at(lx, y, lz).to_owned();
                                biomes.push_str(&format!("{x} {z} {y} {name}\n"));
                                *seen.entry(name.clone()).or_default() += 1;
                                let c = map.cached_column(x, z);
                                if let Some((s, lo, hi)) = region::biome_band(&map, x, z)
                                    && y >= lo
                                    && y <= hi
                                    && (y as f32) < c.ground - rc::ecology::SURFACE_DEPTH
                                {
                                    owned += 1;
                                    if name != rc::caves::biome::deep_biome(s).0 {
                                        wrong += 1;
                                        if matches!(name.as_str(), "minecraft:lush_caves" | "minecraft:dripstone_caves" | "minecraft:deep_dark") {
                                            vanilla_in += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    for y in [-16, -24, -32, -40, -48] {
                        for lz in 0..16i32 {
                            for lx in 0..16 {
                                let b = p.terrain.block(lx, y, lz);
                                let nm = name_of(b);
                                if nm != "minecraft:deepslate" && nm != "minecraft:stone" {
                                    out.push_str(&format!("{} {} {y} {}\n", qx * 16 + lx, qz * 16 + lz, nm));
                                }
                            }
                        }
                    }
                }
            }
            let file = dir.join(format!("{}-level.txt", style_name(style)));
            std::fs::write(&file, out)?;
            std::fs::write(dir.join(format!("{}-biome.txt", style_name(style))), biomes)?;
            println!(
                "biomes about the {} region: {owned} quarts it owns, {wrong} not its biome ({vanilla_in} of them vanilla's lush, dripstone or deep dark caves); all seen: {seen:?}",
                style_name(style)
            );
            println!("mapped the {} region at {:.0} {:.0} (radius {:.0}) to {} ({:.0} s)", style_name(style), r.c[0], r.c[1], r.r, file.display(), t.elapsed().as_secs_f64());
        }
    }

    // 6. the time a chunk takes, off (a child run) and on
    let child = std::process::Command::new(std::env::current_exe()?)
        .arg(&args[1])
        .arg(seed.to_string())
        .arg("time")
        .env("RANGES_CAVES", "deep")
        .output()?;
    let off: f64 = String::from_utf8_lossy(&child.stdout).lines().find_map(|l| l.strip_prefix("TIME ")).and_then(|t| t.trim().parse().ok()).unwrap_or(f64::NAN);
    let on = chunk_time(&cont, seed)?;
    println!("a chunk's generation about the regions' hearts and chambers (4 kinds x 49 chunks): {off:.2} ms off, {on:.2} ms on");
    Ok(())
}

fn style_name(s: Style) -> &'static str {
    s.ty().name()
}

/// A region of each kind near the origin (a heart's, for the three with hearts), nearest first.
fn showcase(map: &Arc<rc::World>) -> Vec<(Style, Arc<Region>)> {
    let mut all = region::regions_in(map, -3072, -3072, 3072, 3072);
    all.sort_by(|a, b| a.c[0].hypot(a.c[1]).total_cmp(&b.c[0].hypot(b.c[1])));
    let mut out = Vec::new();
    for style in [Style::Lush, Style::Crystal, Style::Mushroom, Style::Copper] {
        if let Some(r) = all.iter().find(|r| r.style == style && (style == Style::Copper || r.heart.is_some())) {
            out.push((style, r.clone()));
        }
    }
    out
}

/// The mean time (ms) a chunk takes to generate (its proto: noise, carvers, the fill) in 7x7 chunks about each
/// showcase region's middle, after a first pass to warm the caches.
fn chunk_time(g: &OverworldGenerator, seed: i64) -> Result<f64, Error> {
    let map = rc::world(seed);
    let mut w = g.worker();
    let places: Vec<(i32, i32)> = showcase(&map).iter().map(|(_, r)| ((r.c[0] as i32) >> 4, (r.c[1] as i32) >> 4)).collect();
    for &(cx, cz) in &places {
        w.generate_proto(ChunkPos::new(cx + 20, cz))?;
    }
    let t = Instant::now();
    let mut n = 0;
    for &(cx, cz) in &places {
        for dz in -3..=3 {
            for dx in -3..=3 {
                w.generate_proto(ChunkPos::new(cx + dx, cz + dz))?;
                n += 1;
            }
        }
    }
    Ok(t.elapsed().as_secs_f64() * 1000.0 / f64::from(n.max(1)))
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

/// The ore (every kind) in the centre chunk of six chunks in the strong part of each showcase region, decorated:
/// "kind:x,z" and the count.
fn copper_ore(g: &OverworldGenerator, seed: i64, name_of: &dyn Fn(BlockStateId) -> &'static str) -> Result<Vec<(String, usize)>, Error> {
    let map = rc::world(seed);
    let mut w = g.worker();
    let mut out = Vec::new();
    for (style, r) in showcase(&map) {
        for k in 0..6 {
            let a = f64::from(k) * std::f64::consts::TAU / 6.0;
            let (x, z) = (r.c[0] + 0.5 * r.r * a.cos(), r.c[1] + 0.5 * r.r * a.sin());
            let (cx, cz) = ((x as i32) >> 4, (z as i32) >> 4);
            let region = decorated(&mut w, ChunkPos::new(cx, cz))?;
            let p = &region[4];
            let mut n = 0;
            for y in -64..320 {
                for lz in 0..16 {
                    for lx in 0..16i32 {
                        if name_of(p.terrain.block(lx, y, lz)).ends_with("_ore") {
                            n += 1;
                        }
                    }
                }
            }
            out.push((format!("{}:{},{}", style_name(style), cx * 16, cz * 16), n));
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
    let mut places: Vec<(i32, i32)> = found.iter().map(|s| (((s.min[0] + s.max[0]) / 2) >> 4, ((s.min[2] + s.max[2]) / 2) >> 4)).collect();
    // and two regions' hearts, and two copper regions' trial chambers
    let mut all = region::regions_in(&map, -2048, -2048, 2048, 2048);
    all.sort_by(|a, b| a.c[0].hypot(a.c[1]).total_cmp(&b.c[0].hypot(b.c[1])));
    places.extend(all.iter().filter_map(|r| r.heart.as_ref()).take(2).map(|h| ((h.c[0] as i32) >> 4, (h.c[1] as i32) >> 4)));
    places.extend(all.iter().filter(|r| r.style == Style::Copper).take(2).map(|r| ((r.c[0] as i32) >> 4, (r.c[1] as i32) >> 4)));
    let mut out = Vec::new();
    for (cx, cz) in places {
        for dz in -1..=1 {
            for dx in -1..=1 {
                let pos = ChunkPos::new(cx + dx, cz + dz);
                let p = w.generate_proto(pos)?;
                let mut list: Vec<String> = p.structures().into_iter().map(|(n, c, a, b)| format!("{n}@{},{}:{a:?}..{b:?}", c.x, c.z)).collect();
                // and the starts the chunk owns (the reference list can be empty in a lone proto)
                list.extend(w.structure_starts(pos).iter().map(|s| format!("start {}@{},{}", s.name, s.chunk.x, s.chunk.z)));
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

/// The trial chambers' starts as worked out from the seed, against the engine's own: every copper region
/// should sit on a chamber the engine really builds.
fn trial_chambers(cont: &OverworldGenerator, seed: i64) -> Result<(), Error> {
    let map = rc::world(seed);
    let mut w = cont.worker();
    let (mut predicted, mut found, mut kept, mut kept_found) = (0, 0, 0, 0);
    let starts = deep::spread_starts(seed, deep::TRIAL_CHAMBERS, [-4096.0, -4096.0, 4096.0, 4096.0], 0.0);
    for s in starts.iter().take(120) {
        let pos = ChunkPos::new((s[0] as i32) >> 4, (s[1] as i32) >> 4);
        let here = w.structure_starts(pos).iter().any(|st| st.name.contains("trial_chambers"));
        let ours = region::regions_in(&map, s[0] as i32, s[1] as i32, s[0] as i32, s[1] as i32)
            .iter()
            .any(|r| r.style == Style::Copper && (r.c[0] - s[0]).hypot(r.c[1] - s[1]) < 1.0);
        predicted += 1;
        found += usize::from(here);
        kept += usize::from(ours);
        kept_found += usize::from(ours && here);
        if ours && !here {
            println!("  copper region at {:.0} {:.0} with no chamber built there", s[0], s[1]);
        }
    }
    println!("trial chambers, seed {seed}: {predicted} starts worked out, {found} started by the engine; {kept} copper regions, {kept_found} of them on a real chamber");
    Ok(())
}

/// The blocks inside structures' pieces in the decorated chunks round the two nearest copper regions' trial chambers:
/// a hash and a count a chunk, to compare caves off and on. Keys are "seed:cx,cz|structure names".
fn structure_blocks(g: &OverworldGenerator, seed: i64, state_of: &dyn Fn(BlockStateId) -> String) -> Result<Vec<(String, String)>, Error> {
    let map = rc::world(seed);
    let mut w = g.worker();
    let mut all = region::regions_in(&map, -3072, -3072, 3072, 3072);
    all.sort_by(|a, b| a.c[0].hypot(a.c[1]).total_cmp(&b.c[0].hypot(b.c[1])));
    let mut chambers = Vec::new();
    for r in all.iter().filter(|r| r.style == Style::Copper) {
        let pos = ChunkPos::new((r.c[0] as i32) >> 4, (r.c[1] as i32) >> 4);
        if w.structure_starts(pos).iter().any(|s| s.name.contains("trial_chambers")) {
            chambers.push(pos);
            if chambers.len() == 2 {
                break;
            }
        }
    }
    // and round the deep rivers where they come by a structure (the rivers keep off its pieces only, not its whole box)
    let mut by_rivers = 0;
    'rivers: for site in deep::sites_in(&map, -8192, -8192, 8192, 8192).iter().filter(|s| s.ty == Type::River) {
        for cz in site.min[2] >> 4..=site.max[2] >> 4 {
            for cx in site.min[0] >> 4..=site.max[0] >> 4 {
                let pos = ChunkPos::new(cx, cz);
                if !w.generate_proto(pos)?.structures().is_empty() {
                    chambers.push(pos);
                    by_rivers += 1;
                    if by_rivers == 3 {
                        break 'rivers;
                    }
                    continue 'rivers;
                }
            }
        }
    }
    let mut out = Vec::new();
    for c in chambers {
        let mut done = 0;
        'chunks: for ring in 0..=4i32 {
            for dz in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs().max(dz.abs()) != ring {
                        continue;
                    }
                    if let Some((k, v, _)) = piece_blocks(&mut w, seed, ChunkPos::new(c.x + dx, c.z + dz), state_of)? {
                        out.push((k, v));
                        done += 1;
                        if done == 12 {
                            break 'chunks;
                        }
                    }
                }
            }
        }
    }
    // the stronghold nearest the origin: every chunk its pieces meet (its portal room must be untouched)
    let mut rings = w.ring_positions("minecraft:strongholds").unwrap_or_default();
    rings.sort_by_key(|c| i64::from(c.x) * i64::from(c.x) + i64::from(c.z) * i64::from(c.z));
    let mut found = false;
    for c in rings.into_iter().take(6) {
        let Some(st) = w.structure_starts(c).into_iter().find(|s| s.name.contains("stronghold")) else { continue };
        let mut chunks: std::collections::BTreeSet<(i32, i32)> = std::collections::BTreeSet::new();
        for piece in &st.pieces {
            let b = piece.bounding_box();
            for cz in b.min[2] >> 4..=b.max[2] >> 4 {
                for cx in b.min[0] >> 4..=b.max[0] >> 4 {
                    chunks.insert((cx, cz));
                }
            }
        }
        let mut frames = 0;
        for (cx, cz) in &chunks {
            if let Some((k, v, f)) = piece_blocks(&mut w, seed, ChunkPos::new(*cx, *cz), state_of)? {
                out.push((k, v));
                frames += f;
            }
        }
        out.push((format!("{seed}:{},{}|stronghold-start", c.x, c.z), format!("{} chunks, {frames} end portal frames", chunks.len()).replace(' ', "_")));
        found = true;
        break;
    }
    if !found {
        out.push((format!("{seed}:none|stronghold-start"), "not_found".to_owned()));
    }
    Ok(out)
}

/// The blocks inside the structure pieces that meet the chunk at pos, decorated: a hash of them and how many, keyed
/// "seed:x,z|names"; and the end portal frames among them. None where no piece meets the chunk.
fn piece_blocks(w: &mut GeneratorWorker, seed: i64, pos: ChunkPos, state_of: &dyn Fn(BlockStateId) -> String) -> Result<Option<(String, String, usize)>, Error> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let (x0, z0) = (pos.x * 16, pos.z * 16);
    // every piece, of every start this chunk references, that meets the chunk
    let refs = w.generate_proto(pos)?.structures().into_iter().map(|(n, c, _, _)| (n.to_owned(), c)).collect::<Vec<_>>();
    let mut boxes = Vec::new();
    let mut names = Vec::new();
    for (name, at) in refs {
        for st in w.structure_starts(at) {
            for piece in &st.pieces {
                let b = piece.bounding_box();
                if b.max[0] >= x0 && b.min[0] < x0 + 16 && b.max[2] >= z0 && b.min[2] < z0 + 16 {
                    boxes.push(b);
                }
            }
        }
        names.push(name.rsplit(':').next().unwrap_or("").to_owned());
    }
    if boxes.is_empty() {
        return Ok(None);
    }
    names.sort();
    names.dedup();
    let region = decorated(w, pos)?;
    let p = &region[4];
    let (mut h, mut n, mut frames) = (DefaultHasher::new(), 0usize, 0usize);
    // (SBLK_DUMP=DIR: the blocks too, to DIR/<seed>_<x>_<z>_<caves>.txt, to see what differs)
    let mut dump = std::env::var("SBLK_DUMP").ok().map(|d| (d, String::new()));
    for lx in 0..16i32 {
        for lz in 0..16i32 {
            for y in -64..320 {
                let (x, z) = (x0 + lx, z0 + lz);
                if boxes.iter().any(|b| (b.min[0]..=b.max[0]).contains(&x) && (b.min[1]..=b.max[1]).contains(&y) && (b.min[2]..=b.max[2]).contains(&z)) {
                    let id = p.terrain.block(lx, y, lz);
                    (lx, y, lz, format!("{id:?}")).hash(&mut h);
                    n += 1;
                    let name = state_of(id);
                    if name.starts_with("minecraft:end_portal_frame") {
                        frames += 1;
                    }
                    if let Some((_, text)) = &mut dump {
                        text.push_str(&format!("{x} {y} {z} {name}\n"));
                    }
                }
            }
        }
    }
    if let Some((dir, text)) = dump {
        let caves = std::env::var("RANGES_CAVES").unwrap_or_else(|_| "on".into());
        std::fs::create_dir_all(&dir)?;
        std::fs::write(Path::new(&dir).join(format!("{seed}_{}_{}_{caves}.txt", pos.x, pos.z)), text)?;
    }
    Ok(Some((format!("{seed}:{},{}|{}", pos.x, pos.z, names.join("+")), format!("{:x} {n}", h.finish()), frames)))
}

/// The old machine in each copper region's showcase chunks (the same as `hanging`'s), decorated: the counts of its
/// blocks (cut copper, bulbs, grates, lightning rods, vents, redstone blocks, dust, repeaters, redstone torches), the
/// blocks that change when powered lying within QUIET of one that powers, and the block ticks and post-processing
/// marks the chunk holds.
fn machine(g: &OverworldGenerator, seed: i64, state_of: &dyn Fn(BlockStateId) -> String) -> Result<Vec<(String, String)>, Error> {
    let map = rc::world(seed);
    let mut w = g.worker();
    let mut out = Vec::new();
    let base = |b: &str| b.trim_start_matches("minecraft:").split('[').next().unwrap_or("").to_owned();
    for (style, r) in showcase(&map) {
        if style != Style::Copper {
            continue;
        }
        let mut at: Vec<(f64, f64)> = vec![(r.c[0], r.c[1]), (r.c[0] + 24.0, r.c[1]), (r.c[0], r.c[1] - 24.0)];
        for k in 0..6 {
            let a = f64::from(k) * std::f64::consts::TAU / 6.0 + 0.4;
            at.push((r.c[0] + 0.6 * r.r * a.cos(), r.c[1] + 0.6 * r.r * a.sin()));
        }
        for (x, z) in at {
            let (cx, cz) = ((x as i32) >> 4, (z as i32) >> 4);
            let region = decorated(&mut w, ChunkPos::new(cx, cz))?;
            let p = &region[4];
            let (x0, z0) = (cx * 16, cz * 16);
            let mut n = [0usize; 16];
            let mut names: std::collections::HashMap<[i32; 3], String> = std::collections::HashMap::new();
            for y in deep::FLOOR - 6..=deep::TOP {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let b = base(&state_of(p.terrain.block(lx, y, lz)));
                        let k = match b.as_str() {
                            _ if b.ends_with("cut_copper") => 0,
                            _ if b.ends_with("copper_bulb") => 1,
                            _ if b.ends_with("copper_grate") => 2,
                            _ if b.ends_with("lightning_rod") => 3,
                            "redstone_block" => 5,
                            "redstone_wire" => 6,
                            "repeater" | "comparator" => 7,
                            "redstone_torch" | "redstone_wall_torch" => 8,
                            _ => usize::MAX,
                        };
                        if k == 2 && y > -64 && base(&state_of(p.terrain.block(lx, y - 1, lz))) == "magma_block" {
                            n[4] += 1;
                        }
                        // the slag streams: their lava, the raw blocks at their ends, and lava that could flow (air or
                        // water beside or under it, inside the chunk)
                        if b == "lava" {
                            n[12] += 1;
                            for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0]] {
                                let (qx, qy, qz) = (lx + d[0], y + d[1], lz + d[2]);
                                if (0..16).contains(&qx) && (0..16).contains(&qz) {
                                    let o = base(&state_of(p.terrain.block(qx, qy, qz)));
                                    if matches!(o.as_str(), "air" | "cave_air" | "water") {
                                        n[15] += 1;
                                    }
                                }
                            }
                        }
                        if b == "raw_copper_block" || b == "raw_iron_block" {
                            n[13] += 1;
                        }
                        if k != usize::MAX {
                            n[k] += 1;
                            names.insert([lx, y, lz], b);
                        }
                    }
                }
            }
            let source = |b: &str| matches!(b, "redstone_block" | "redstone_torch" | "redstone_wall_torch");
            let sensitive = |b: &str| b == "redstone_wire" || b == "repeater" || b == "comparator" || b.ends_with("copper_bulb");
            let q = deep::machine::QUIET;
            for (pos, b) in &names {
                if !source(b) {
                    continue;
                }
                for (o, c) in &names {
                    if sensitive(c) && (0..3).all(|i| (o[i] - pos[i]).abs() <= q) {
                        n[9] += 1;
                    }
                }
            }
            n[10] = p.terrain.block_ticks().pack(0).len();
            n[11] = p.terrain.postprocessing().iter().map(|l| l.len()).sum();
            n[14] = p.terrain.fluid_ticks().pack(0).len();
            out.push((format!("copper:{x0},{z0}"), n.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" ")));
        }
    }
    Ok(out)
}

/// What hangs in the air (continents::caves::deep::settle `faults`) in decorated chunks of each showcase region: three
/// at its heart (or chamber) and six about its middle. Lines "kind:x,z floating unsupported what".
fn hanging(g: &OverworldGenerator, seed: i64, state_of: &dyn Fn(BlockStateId) -> String) -> Result<Vec<(String, String)>, Error> {
    use rc::caves::deep::settle;
    let map = rc::world(seed);
    let mut w = g.worker();
    let mut out = Vec::new();
    for (style, r) in showcase(&map) {
        let (hx, hz) = r.heart.as_ref().map_or((r.c[0], r.c[1]), |h| (h.c[0], h.c[1]));
        let mut at: Vec<(f64, f64)> = vec![(hx, hz), (hx + 24.0, hz), (hx, hz - 24.0)];
        for k in 0..6 {
            let a = f64::from(k) * std::f64::consts::TAU / 6.0 + 0.4;
            at.push((r.c[0] + 0.6 * r.r * a.cos(), r.c[1] + 0.6 * r.r * a.sin()));
        }
        for (x, z) in at {
            let (cx, cz) = ((x as i32) >> 4, (z as i32) >> 4);
            let region = decorated(&mut w, ChunkPos::new(cx, cz))?;
            let p = &region[4];
            let (x0, z0) = (cx * 16, cz * 16);
            let f = settle::faults([x0, deep::FLOOR - 6, z0], [x0 + 15, deep::TOP, z0 + 15], &|q| Some(state_of(p.terrain.block(q[0] - x0, q[1], q[2] - z0))));
            let what = format!("{:?} {:?} at {:?} {:?}", f.floating, f.unsupported, f.where_floating.first(), f.where_unsupported.first()).replace(' ', "_");
            out.push((format!("{}:{x0},{z0}", style_name(style)), format!("{} {} {what}", f.floating_blocks(), f.unsupported_blocks())));
        }
    }
    Ok(out)
}
