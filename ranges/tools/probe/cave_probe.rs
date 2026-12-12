//! The caves' check in the game's own generator (docs/caves-upper.md 7), seed 20261112, with no window and no saves:
//! chunks generated and decorated (a 3x3 region each, the middle counted) on a grid over the land and where the upper
//! tier's caves are (karst, the inland volcano's tubes, glacier caves, sea passages, halls), three ways:
//! - **on**: a Continents world with the caves;
//! - **off**: the same with `RANGES_CAVES=off` (this probe again, as a child process: the switch is read once);
//! - **vanilla**: vanilla's overworld at the same chunks.
//!
//! Counted per chunk: every ore (above and below y 8), the underground air and water above y 8, the openings to the
//! sky (dry columns whose generated top lies 6 or more under the map's ground, as pit_probe), the structures that
//! reach the chunk, and the time. With an output folder, sections of the real blocks through each kind of cave (PPM).
//!
//! cave_probe <client resource dir> [out dir]

use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::worldgen::generator::{GeneratorData, OverworldGenerator, ProtoChunk};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path, sync::Arc, time::Instant};

type Error = Box<dyn std::error::Error + Send + Sync>;

const SEED: i64 = 20261112;

#[derive(Default, Clone)]
struct Tally {
    chunks: usize,
    ms: f64,
    /// ore name -> (above y 8, under y 8)
    ores: BTreeMap<String, (usize, usize)>,
    cave_air: usize,
    cave_water: usize,
    cave_lava: usize,
    dry_columns: usize,
    open_columns: usize,
    openings: usize,
    large: usize,
    structures: BTreeMap<String, usize>,
    /// chunks by class: (class, count)
    classes: BTreeMap<String, usize>,
}

impl Tally {
    fn to_json(&self) -> Value {
        json!({"chunks": self.chunks, "ms": self.ms, "ores": self.ores, "cave_air": self.cave_air,
            "cave_water": self.cave_water, "cave_lava": self.cave_lava, "dry_columns": self.dry_columns,
            "open_columns": self.open_columns, "openings": self.openings, "large": self.large,
            "structures": self.structures, "classes": self.classes})
    }
    fn from_json(v: &Value) -> Tally {
        let n = |k: &str| v[k].as_u64().unwrap_or(0) as usize;
        Tally {
            chunks: n("chunks"),
            ms: v["ms"].as_f64().unwrap_or(0.0),
            ores: v["ores"].as_object().map(|o| o.iter().map(|(k, p)| (k.clone(), (p[0].as_u64().unwrap() as usize, p[1].as_u64().unwrap() as usize))).collect()).unwrap_or_default(),
            cave_air: n("cave_air"),
            cave_water: n("cave_water"),
            cave_lava: n("cave_lava"),
            dry_columns: n("dry_columns"),
            open_columns: n("open_columns"),
            openings: n("openings"),
            large: n("large"),
            structures: v["structures"].as_object().map(|o| o.iter().map(|(k, c)| (k.clone(), c.as_u64().unwrap() as usize)).collect()).unwrap_or_default(),
            classes: BTreeMap::new(),
        }
    }
}

fn ore(name: &str) -> bool {
    let n = name.trim_start_matches("minecraft:");
    n.ends_with("_ore") || (n.starts_with("raw_") && n.ends_with("_block"))
}

/// Open to the sky, as pit_probe reads it: air and the plants and thin things on the ground.
fn open(name: &str) -> bool {
    const OPEN: &[&str] = &[
        "minecraft:air", "minecraft:cave_air", "short_grass", "tall_grass", "fern", "flower", "tulip", "poppy",
        "dandelion", "orchid", "allium", "bluet", "daisy", "cornflower", "lily_of", "rose_bush", "peony", "lilac", "bush",
        "sapling", "vine", "mushroom", "sugar_cane", "berry", "carpet", "petals", "leaf_litter", "minecraft:snow",
        "dry_grass", "torchflower", "wildflowers", "lichen", "dripstone", "glow_berries", "spore_blossom",
        "hanging_roots", "moss_carpet", "azalea", "dripleaf", "leaves", "log",
    ];
    OPEN.iter().any(|p| name.contains(p)) && !name.ends_with("_block") && name != "minecraft:mushroom_stem" || name == "minecraft:lava"
}

/// The chunks the probe reads, by class.
fn chunks(map: &Arc<rc::World>) -> Vec<(&'static str, ChunkPos)> {
    use rc::caves::upper::{halls, ice, karst, sea, tubes};
    let mut out: Vec<(&'static str, ChunkPos)> = Vec::new();
    let mut push = |class: &'static str, x: i32, z: i32, out: &mut Vec<(&'static str, ChunkPos)>| {
        let p = ChunkPos::new(x >> 4, z >> 4);
        if !out.iter().any(|(_, q)| (q.x - p.x).abs() < 3 && (q.z - p.z).abs() < 3) {
            out.push((class, p));
        }
    };
    // the land, on a grid
    let mut grid = 0;
    'grid: for z in (-3840..3840).step_by(640) {
        for x in (-3840..3840).step_by(640) {
            let c = map.column(x, z);
            if c.ground >= 64.0 && c.water <= rc::DRY {
                push("land", x, z, &mut out);
                grid += 1;
                if grid >= 60 {
                    break 'grid;
                }
            }
        }
    }
    // karst country
    let mut n = 0;
    'karst: for z in (-4000..4000).step_by(160) {
        for x in (-4000..4000).step_by(160) {
            let c = map.cached_column(x, z);
            if karst::province(map, x, z, &c) > 0.6 {
                push("karst", x, z, &mut out);
                n += 1;
                if n >= 20 {
                    break 'karst;
                }
            }
        }
    }
    for j in -16..16 {
        for i in -16..16 {
            if let Some(s) = karst::sink_in(map, i, j) {
                push("sinkhole", s.x as i32, s.z as i32, &mut out);
            }
        }
    }
    // the inland volcano's tubes
    for t in tubes::tubes_near(map, 1057, 2601) {
        for p in t.pts.iter().step_by(7) {
            push("tube", p[0] as i32, p[1] as i32, &mut out);
        }
        for &(i, _) in &t.skylights {
            push("skylight", t.pts[i][0] as i32, t.pts[i][1] as i32, &mut out);
        }
    }
    // glacier caves
    let mut n = 0;
    'ice: for z in (-4000..4000).step_by(24) {
        for x in (-4000..4000).step_by(24) {
            if ice::tunnel(map, x, z).is_some() {
                push("glacier", x, z, &mut out);
                n += 1;
                if n >= 8 {
                    break 'ice;
                }
            }
        }
    }
    // sea passages and halls
    let mut sites = Vec::new();
    sea::sites_near(map, 0, 0, 4000, &mut sites);
    for s in sites.iter().take(10) {
        push("sea", (s.min[0] + s.max[0]) / 2, (s.min[2] + s.max[2]) / 2, &mut out);
    }
    let mut n = 0;
    for j in -30..30 {
        for i in -30..30 {
            if n < 10 && let Some(h) = halls::hall_in(map, i, j) {
                push("hall", h.x as i32, h.z as i32, &mut out);
                n += 1;
            }
        }
    }
    out
}

fn stem(settings: &str) -> Value {
    json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": settings, "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}})
}

fn decorated(g: &OverworldGenerator, worker: &mut horizon_world::worldgen::generator::GeneratorWorker, centre: ChunkPos) -> Result<[ProtoChunk; 9], Error> {
    let _ = g;
    let mut region: Vec<ProtoChunk> = Vec::new();
    for dz in -1..=1 {
        for dx in -1..=1 {
            region.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
        }
    }
    let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
    worker.decorate(&mut region)?;
    Ok(region)
}

fn measure(data: &Arc<GeneratorData>, settings: &str, list: &[(&'static str, ChunkPos)], continents: bool) -> Result<Tally, Error> {
    let registry = data.registry();
    let g = OverworldGenerator::for_world_with_settings(data.clone(), SEED, "minecraft:normal", "minecraft:overworld", false, Some(&stem(settings)))?;
    let mut worker = g.worker();
    let map = rc::world(SEED);
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let mut t = Tally::default();
    for (class, centre) in list {
        let start = Instant::now();
        let region = decorated(&g, &mut worker, *centre)?;
        t.ms += start.elapsed().as_secs_f64() * 1000.0;
        t.chunks += 1;
        *t.classes.entry(class.to_string()).or_default() += 1;
        let c = &region[4];
        for (name, ..) in c.structures() {
            *t.structures.entry(name.to_string()).or_default() += 1;
        }
        let (x0, z0) = (centre.x * 16, centre.z * 16);
        let mut opened = [[false; 16]; 16];
        for lz in 0..16 {
            for lx in 0..16 {
                let (x, z) = (x0 + lx, z0 + lz);
                // the generated ground's top (for vanilla, its own surface stands in for the map's)
                let mut top = 319;
                while top > -64 && open(name_of(c.terrain.block(lx, top, lz))) {
                    top -= 1;
                }
                let col = map.cached_column(x, z);
                let ground = if continents { col.ground.ceil() as i32 - 1 } else { c.surface_height(lx, lz) - 1 };
                for y in -63..=top {
                    let n = name_of(c.terrain.block(lx, y, lz));
                    if ore(n) {
                        let e = t.ores.entry(n.trim_start_matches("minecraft:").to_string()).or_default();
                        if y >= 8 { e.0 += 1 } else { e.1 += 1 }
                    } else if y >= 8 && y < ground - 4 {
                        match n {
                            "minecraft:air" | "minecraft:cave_air" => t.cave_air += 1,
                            "minecraft:water" => t.cave_water += 1,
                            "minecraft:lava" => t.cave_lava += 1,
                            _ => {}
                        }
                    }
                }
                // an opening: dry ground whose generated top lies 6 or more under the map's
                let dry = col.water <= rc::DRY && col.ground >= 63.0 && col.hollow[0] >= col.hollow[1] && rc::arch::near(&map, x, z).is_none();
                if continents && dry {
                    t.dry_columns += 1;
                    if top <= ground - 6 {
                        t.open_columns += 1;
                        opened[lz as usize][lx as usize] = true;
                    }
                }
            }
        }
        // openings: 4-joined groups of open columns, and the large (24+ columns)
        let mut seen = [[false; 16]; 16];
        for sz in 0..16 {
            for sx in 0..16 {
                if !opened[sz][sx] || seen[sz][sx] {
                    continue;
                }
                let mut stack = vec![(sx, sz)];
                seen[sz][sx] = true;
                let mut size = 0;
                while let Some((x, z)) = stack.pop() {
                    size += 1;
                    for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                        let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                        if (0..16).contains(&nx) && (0..16).contains(&nz) && opened[nz as usize][nx as usize] && !seen[nz as usize][nx as usize] {
                            seen[nz as usize][nx as usize] = true;
                            stack.push((nx as usize, nz as usize));
                        }
                    }
                }
                t.openings += 1;
                t.large += usize::from(size >= 24);
            }
        }
    }
    Ok(t)
}

/// A section of the real blocks along x (z fixed) from x0 to x1, y0 to y1, as a PPM, 3 pixels a block.
fn section(data: &Arc<GeneratorData>, out: &Path, name: &str, (x0, x1, z): (i32, i32, i32), (y0, y1): (i32, i32)) -> Result<(), Error> {
    let registry = data.registry();
    let g = OverworldGenerator::for_world_with_settings(data.clone(), SEED, "minecraft:normal", "minecraft:overworld", false, Some(&stem("ranges:continents")))?;
    let mut worker = g.worker();
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let (w, h, s) = ((x1 - x0) as usize, (y1 - y0) as usize, 3usize);
    let mut img = vec![0u8; w * h * s * s * 3];
    let mut cx = x0 >> 4;
    while cx * 16 < x1 {
        let region = decorated(&g, &mut worker, ChunkPos::new(cx, z >> 4))?;
        let c = &region[4];
        for lx in 0..16 {
            let x = cx * 16 + lx;
            if x < x0 || x >= x1 {
                continue;
            }
            let mut sky = true;
            for y in (y0..y1).rev() {
                let n = name_of(c.terrain.block(lx, y, z & 15)).trim_start_matches("minecraft:");
                let air = n == "air" || n == "cave_air";
                if !air && !n.contains("leaves") && !n.contains("log") && !n.contains("grass") {
                    sky = false;
                }
                let colour: [u8; 3] = match n {
                    _ if air && sky => [196, 222, 240],
                    _ if air => [255, 250, 225],
                    "water" => [51, 110, 190],
                    "lava" => [255, 120, 20],
                    "magma_block" => [200, 70, 20],
                    "basalt" | "smooth_basalt" => [70, 70, 76],
                    "blackstone" => [40, 36, 44],
                    "packed_ice" | "ice" => [150, 190, 235],
                    "blue_ice" => [90, 140, 230],
                    "snow_block" | "snow" | "powder_snow" => [245, 248, 250],
                    "calcite" => [230, 230, 220],
                    "dripstone_block" | "pointed_dripstone" => [160, 120, 90],
                    "deepslate" | "tuff" => [72, 72, 82],
                    "gravel" | "cobblestone" | "mossy_cobblestone" => [140, 135, 128],
                    "sand" => [220, 205, 150],
                    "grass_block" | "moss_block" => [90, 150, 60],
                    "dirt" | "coarse_dirt" | "rooted_dirt" | "podzol" => [130, 97, 70],
                    n if ore(n) => [220, 40, 60],
                    n if n.contains("leaves") || n.contains("grass") || n.contains("fern") => [60, 120, 50],
                    n if n.contains("log") => [100, 80, 50],
                    _ => [150, 150, 150],
                };
                let (px, py) = ((x - x0) as usize, (y1 - 1 - y) as usize);
                for dy in 0..s {
                    for dx in 0..s {
                        let o = ((py * s + dy) * w * s + px * s + dx) * 3;
                        img[o..o + 3].copy_from_slice(&colour);
                    }
                }
            }
        }
        cx += 1;
    }
    let mut file = format!("P6\n{} {}\n255\n", w * s, h * s).into_bytes();
    file.extend(img);
    std::fs::write(out.join(format!("{name}.ppm")), file)?;
    println!("section {name}: x {x0}..{x1} at z {z}, y {y0}..{y1}");
    Ok(())
}

fn per(n: usize, chunks: usize) -> f64 {
    n as f64 / chunks.max(1) as f64
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let registry = vanilla_hash_registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let map = rc::world(SEED);
    let list = chunks(&map);
    if std::env::var("CAVE_PROBE_CHILD").is_ok() {
        let t = measure(&data, "ranges:continents", &list, true)?;
        println!("RESULT {}", t.to_json());
        return Ok(());
    }
    println!("cave_probe: {} chunks, each decorated in its 3x3 region", list.len());
    let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
    for (c, _) in &list {
        *classes.entry(c).or_default() += 1;
    }
    println!("  {classes:?}");
    let on = measure(&data, "ranges:continents", &list, true)?;
    let child = std::process::Command::new(std::env::current_exe()?)
        .arg(resources)
        .env("RANGES_CAVES", "off")
        .env("CAVE_PROBE_CHILD", "1")
        .output()?;
    let text = String::from_utf8_lossy(&child.stdout);
    let line = text.lines().find_map(|l| l.strip_prefix("RESULT ")).ok_or("the caves-off run printed no result")?;
    let off = Tally::from_json(&serde_json::from_str(line)?);
    let vanilla = measure(&data, "minecraft:overworld", &list, false)?;
    let n = on.chunks;
    println!("\nper chunk                 vanilla        off         on     on/off");
    let row = |label: &str, v: usize, o: usize, c: usize| {
        let ratio = if o > 0 { format!("{:+.1}%", 100.0 * (c as f64 / o as f64 - 1.0)) } else { "-".into() };
        println!("{label:<22} {:>10.2} {:>10.2} {:>10.2} {:>10}", per(v, n), per(o, n), per(c, n), ratio);
    };
    let mut names: Vec<&String> = on.ores.keys().chain(off.ores.keys()).chain(vanilla.ores.keys()).collect();
    names.sort();
    names.dedup();
    for name in names {
        let get = |t: &Tally| t.ores.get(name).copied().unwrap_or_default();
        let (v, o, c) = (get(&vanilla), get(&off), get(&on));
        row(&format!("{name} >=8"), v.0, o.0, c.0);
        row(&format!("{name} <8"), v.1, o.1, c.1);
    }
    let total = |t: &Tally| t.ores.values().map(|p| p.0 + p.1).sum::<usize>();
    row("ores, all", total(&vanilla), total(&off), total(&on));
    row("cave air y>=8", vanilla.cave_air, off.cave_air, on.cave_air);
    row("cave water y>=8", vanilla.cave_water, off.cave_water, on.cave_water);
    row("cave lava y>=8", vanilla.cave_lava, off.cave_lava, on.cave_lava);
    println!("\nopenings (dry columns {} on, {} off): open columns {} on / {} off; openings {} / {}; large {} / {}",
        on.dry_columns, off.dry_columns, on.open_columns, off.open_columns, on.openings, off.openings, on.large, off.large);
    println!("structures reaching the chunks: on {:?}\n                                off {:?}\n                                vanilla {:?}", on.structures, off.structures, vanilla.structures);
    println!("structures {} (on and off)", if on.structures == off.structures { "the same" } else { "DIFFER" });
    println!("ms a decorated region: on {:.1}, off {:.1}, vanilla {:.1}", on.ms / n as f64, off.ms / n as f64, vanilla.ms / n as f64);
    if let Some(dir) = args.get(2) {
        let out = Path::new(dir);
        std::fs::create_dir_all(out)?;
        use rc::caves::upper::{halls, karst, tubes};
        if let Some(t) = tubes::tubes_near(&map, 1057, 2601).first() {
            let (i, _) = t.skylights[0];
            let p = t.pts[i];
            section(&data, out, "tube", (p[0] as i32 - 40, p[0] as i32 + 40, p[1] as i32), (p[2] as i32 - 16, p[2] as i32 + 30))?;
        }
        if let Some(s) = (-16..16).flat_map(|j| (-16..16).map(move |i| (i, j))).find_map(|(i, j)| karst::sink_in(&map, i, j)) {
            section(&data, out, "sinkhole", (s.x as i32 - 40, s.x as i32 + 40, s.z as i32), (s.chamber.floor as i32 - 30, s.ground as i32 + 12))?;
        }
        if let Some((_, p)) = list.iter().find(|(c, _)| *c == "glacier") {
            let (x, z) = (p.x * 16 + 8, p.z * 16 + 8);
            let g = map.cached_column(x, z).ground as i32;
            section(&data, out, "glacier", (x - 40, x + 40, z), (g - 30, g + 24))?;
        }
        if let Some(h) = (-30..30).flat_map(|j| (-30..30).map(move |i| (i, j))).find_map(|(i, j)| halls::hall_in(&map, i, j)) {
            section(&data, out, "hall", (h.x as i32 - 48, h.x as i32 + 48, h.z as i32), (h.floor as i32 - 10, h.floor as i32 + h.h as i32 + 40))?;
        }
        if let Some((_, p)) = list.iter().find(|(c, _)| *c == "sea") {
            let (x, z) = (p.x * 16 + 8, p.z * 16 + 8);
            section(&data, out, "sea", (x - 40, x + 40, z), (40, 100))?;
        }
        if let Some((_, p)) = list.iter().find(|(c, _)| *c == "karst") {
            let (x, z) = (p.x * 16 + 8, p.z * 16 + 8);
            let g = map.cached_column(x, z).ground as i32;
            section(&data, out, "karst", (x - 64, x + 64, z), (8, g + 10))?;
        }
    }
    Ok(())
}

fn vanilla_hash_registry(resources: &Path) -> Result<&'static horizon_world::registry::BlockRegistry, Error> {
    use horizon_world::{DATA_VERSION, nbt::Tag, registry::BlockRegistry};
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
