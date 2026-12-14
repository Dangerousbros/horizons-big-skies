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
    /// flowing water (level 1 to 7) and falling water (level 8 and over), anywhere in the chunk
    flowing: usize,
    falling: usize,
    /// still water underground beside air at its height in the chunk, or over air: it would move if updated
    unsettled: usize,
    /// fluid ticks scheduled in the chunk, and blocks marked for postprocessing (each a tick once it is live)
    fluid_ticks: usize,
    marks: usize,
    /// blocks inside the structures' boxes (in the chunk): (not air, air)
    boxed: (usize, usize),
    /// the open blocks in the structures' boxes, as "x y z" (to find where on and off differ)
    boxed_open: Vec<String>,
    /// chunks by class: (class, count)
    classes: BTreeMap<String, usize>,
    /// by class: sand, red sand, gravel and concrete powder over air or a fluid (it falls once updated), and plants
    /// that can't stand where they are (a cactus beside a block or off sand, sugar cane with no water by its ground)
    floating: BTreeMap<String, usize>,
    unrooted: BTreeMap<String, usize>,
    /// the floating blocks, as "class x y z name" (to find those on only)
    floating_at: Vec<String>,
}

impl Tally {
    fn to_json(&self) -> Value {
        json!({"chunks": self.chunks, "ms": self.ms, "ores": self.ores, "cave_air": self.cave_air,
            "cave_water": self.cave_water, "cave_lava": self.cave_lava, "dry_columns": self.dry_columns,
            "open_columns": self.open_columns, "openings": self.openings, "large": self.large,
            "structures": self.structures, "classes": self.classes, "flowing": self.flowing, "falling": self.falling,
            "unsettled": self.unsettled, "fluid_ticks": self.fluid_ticks, "marks": self.marks, "boxed": [self.boxed.0, self.boxed.1], "boxed_open": self.boxed_open,
            "floating": self.floating, "unrooted": self.unrooted, "floating_at": self.floating_at})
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
            floating: serde_json::from_value(v["floating"].clone()).unwrap_or_default(),
            unrooted: serde_json::from_value(v["unrooted"].clone()).unwrap_or_default(),
            floating_at: serde_json::from_value(v["floating_at"].clone()).unwrap_or_default(),
            flowing: n("flowing"),
            falling: n("falling"),
            unsettled: n("unsettled"),
            fluid_ticks: n("fluid_ticks"),
            marks: n("marks"),
            boxed: (v["boxed"][0].as_u64().unwrap_or(0) as usize, v["boxed"][1].as_u64().unwrap_or(0) as usize),
            boxed_open: v["boxed_open"].as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default(),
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
    use rc::caves::upper::{desert, halls, ice, karst, sea, tubes};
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
    // steps of the water table (two node squares' lakes 2 to 4 apart) under high ground: where a fall can be
    {
        use rc::caves::upper::table;
        let mut n = 0;
        'steps: for j in (-120..120).step_by(3) {
            for i in (-120..120).step_by(3) {
                let (x0, z0) = (i * table::NODE, j * table::NODE);
                let (Some(a), Some(b)) = (table::lake_level(map, x0 + 3, z0 + 4), table::lake_level(map, x0 + 12, z0 + 4)) else { continue };
                let g = f64::from(map.cached_column(x0 + 8, z0 + 4).ground);
                if (2..=table::FALL_MOST).contains(&(a - b).abs()) && g >= f64::from(a.max(b)) + 16.0 && f64::from(a.min(b)) >= 14.0 {
                    push("table step", x0 + 8, z0 + 4, &mut out);
                    n += 1;
                    if n >= 10 {
                        break 'steps;
                    }
                }
            }
        }
    }
    // springs: chunks the map gives a spring
    {
        use rc::caves::upper::springs;
        let mut n = 0;
        'springs: for j in (-250..250).step_by(2) {
            for i in (-250..250).step_by(2) {
                if let Some(s) = springs::site(map, i * 16, j * 16) {
                    push("spring", s.stream[0], s.stream[1], &mut out);
                    n += 1;
                    if n >= 10 {
                        break 'springs;
                    }
                }
            }
        }
    }
    // volcanoes' cones (where vanilla's caves are shut now): a grid over each cone
    for (vx, vz) in VOLCANOES {
        for p in rc::peaks::volcanoes_in_cell(map, f64::from(vx), f64::from(vz)) {
            for (i, j) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)] {
                let r = 0.35 * p.reach;
                push("volcano", (p.x + f64::from(i) * r) as i32, (p.z + f64::from(j) * r) as i32, &mut out);
            }
        }
    }
    // the great ice caverns: every eighth point of three
    for c in rc::caves::upper::cavern::caverns_near(map, 0, 0, 5000).iter().take(3) {
        for p in c.pts.iter().step_by(8) {
            push("cavern", p[0] as i32, p[1] as i32, &mut out);
        }
    }
    // an island's tubes
    for t in tubes::tubes_near(map, 814, -9725) {
        for p in t.pts.iter().step_by(5) {
            push("island tube", p[0] as i32, p[1] as i32, &mut out);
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
    // the desert caves: the oases (their pools and their domes' far sides), cactus pits, dune chambers and galleries
    let mut oases = desert::oases_near(map, 0, 0, 6000);
    oases.sort_by(|a, b| a.x.hypot(a.z).total_cmp(&b.x.hypot(b.z)));
    for o in oases.iter().take(3) {
        push("oasis", o.pool[0] as i32, o.pool[1] as i32, &mut out);
        push("oasis", (2.0 * o.x - o.pool[0]) as i32, (2.0 * o.z - o.pool[1]) as i32, &mut out);
    }
    let mut pits = desert::pits_near(map, 0, 0, 6000);
    pits.sort_by(|a, b| a.x.hypot(a.z).total_cmp(&b.x.hypot(b.z)));
    for p in pits.iter().take(5) {
        push("cactus pit", p.x as i32, p.z as i32, &mut out);
    }
    let (mut dunes, mut galleries) = (0, 0);
    'dunes: for r in 0..60i32 {
        for j in -r..=r {
            for i in -r..=r {
                if i.abs().max(j.abs()) != r {
                    continue;
                }
                if let Some(ch) = desert::chamber_in(map, i, j) {
                    if dunes < 5 {
                        push("dunes", ch.x as i32, ch.z as i32, &mut out);
                        dunes += 1;
                    }
                    // a gallery near it: a column whose desert cut stands on the galleries' level
                    for (dx, dz) in [(40, 0), (-40, 0), (0, 40), (0, -40), (60, 30), (-60, -30)] {
                        let (x, z) = (ch.x as i32 + dx, ch.z as i32 + dz);
                        let lvl = desert::level(map, x, z) as i32;
                        if galleries < 5
                            && rc::caves::upper::column(map, x, z).iter().any(|s| s.kind == rc::caves::Kind::Desert && s.lo == lvl)
                        {
                            push("gallery", x, z, &mut out);
                            galleries += 1;
                            break;
                        }
                    }
                }
                if dunes >= 5 && galleries >= 5 {
                    break 'dunes;
                }
            }
        }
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

/// Chunks that hold a structure's start, on the Continents world (the same whether the caves are on or off: starts don't
/// read the caves): up to 3 of each kind, searched over 128 x 128 chunks about the middle.
fn structure_chunks(data: &Arc<GeneratorData>) -> Result<Vec<(&'static str, ChunkPos)>, Error> {
    let g = OverworldGenerator::for_world_with_settings(data.clone(), SEED, "minecraft:normal", "minecraft:overworld", true, Some(&stem("ranges:continents")))?;
    let mut worker = g.worker();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for cz in -64..64 {
        for cx in -64..64 {
            for start in worker.structure_starts(ChunkPos::new(cx, cz)) {
                let k = kinds.entry(start.name.clone()).or_default();
                if *k < 3 && out.len() < 16 {
                    *k += 1;
                    out.push(("structure", start.chunk));
                }
            }
        }
    }
    Ok(out)
}

/// Chunks that hold a desert pyramid's, trail ruins' (or any desert structure's) start within 12 chunks of the desert
/// caves' chunks: up to 4 of each kind. (A desert well is a feature, not a structure: the decorated chunks hold any.)
fn desert_structure_chunks(data: &Arc<GeneratorData>, list: &[(&'static str, ChunkPos)]) -> Result<Vec<(&'static str, ChunkPos)>, Error> {
    let g = OverworldGenerator::for_world_with_settings(data.clone(), SEED, "minecraft:normal", "minecraft:overworld", true, Some(&stem("ranges:continents")))?;
    let mut worker = g.worker();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut out: Vec<(&'static str, ChunkPos)> = Vec::new();
    let mut done = std::collections::BTreeSet::new();
    for (_, c) in list.iter().filter(|(k, _)| matches!(*k, "oasis" | "cactus pit" | "dunes" | "gallery")) {
        for cz in c.z - 12..=c.z + 12 {
            for cx in c.x - 12..=c.x + 12 {
                if !done.insert((cx, cz)) {
                    continue;
                }
                for start in worker.structure_starts(ChunkPos::new(cx, cz)) {
                    let n = start.name.as_str();
                    if !(n.contains("desert") || n.contains("trail_ruins") || n.contains("village_desert")) {
                        continue;
                    }
                    let k = kinds.entry(start.name.clone()).or_default();
                    if *k < 4 && !out.iter().any(|(_, q)| *q == start.chunk) {
                        *k += 1;
                        out.push(("desert structure", start.chunk));
                    }
                }
            }
        }
    }
    println!("desert structures within 12 chunks of the desert caves: {kinds:?}");
    Ok(out)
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
    let g = OverworldGenerator::for_world_with_settings(data.clone(), SEED, "minecraft:normal", "minecraft:overworld", true, Some(&stem(settings)))?;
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
        let (x0, z0) = (centre.x * 16, centre.z * 16);
        for (name, _, min, max) in c.structures() {
            *t.structures.entry(name.to_string()).or_default() += 1;
            for y in min[1].max(-64)..=max[1].min(319) {
                for z in min[2].max(z0)..=max[2].min(z0 + 15) {
                    for x in min[0].max(x0)..=max[0].min(x0 + 15) {
                        if open(name_of(c.terrain.block(x & 15, y, z & 15))) {
                            t.boxed.1 += 1;
                            t.boxed_open.push(format!("{x} {y} {z}"));
                        } else {
                            t.boxed.0 += 1
                        }
                    }
                }
            }
        }
        t.fluid_ticks += c.terrain.fluid_ticks().pack(0).len();
        t.marks += c.terrain.postprocessing().iter().map(|s| s.len()).sum::<usize>();
        let level_of = |id| registry.state(id).and_then(|b| b.properties.get("level").and_then(|l| l.parse::<u8>().ok()));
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
                    let id = c.terrain.block(lx, y, lz);
                    let n = name_of(id);
                    let below = || name_of(c.terrain.block(lx, y - 1, lz));
                    let fluid_or_air = |b: &str| open(b) || b == "minecraft:water" || b == "minecraft:lava";
                    if matches!(n, "minecraft:sand" | "minecraft:red_sand" | "minecraft:gravel" | "minecraft:suspicious_sand" | "minecraft:suspicious_gravel")
                        || n.ends_with("_concrete_powder")
                    {
                        let b = below();
                        if fluid_or_air(b) && !b.contains("snow") {
                            *t.floating.entry(class.to_string()).or_default() += 1;
                            t.floating_at.push(format!("{class} {x} {y} {z} {n}"));
                        }
                    } else if n == "minecraft:cactus" || n == "minecraft:sugar_cane" {
                        // (inside the chunk only: its edge's neighbours are in the next chunk's)
                        let side = |dx: i32, dz: i32| {
                            let (ax, az) = (lx + dx, lz + dz);
                            ((0..16).contains(&ax) && (0..16).contains(&az)).then(|| name_of(c.terrain.block(ax, y, az)))
                        };
                        let ways = [(1, 0), (-1, 0), (0, 1), (0, -1)];
                        let b = below();
                        let bad = if n == "minecraft:cactus" {
                            !matches!(b, "minecraft:sand" | "minecraft:red_sand" | "minecraft:cactus")
                                || ways.iter().any(|&(dx, dz)| side(dx, dz).is_some_and(|s| !open(s) && s != "minecraft:water"))
                        } else {
                            b != "minecraft:sugar_cane"
                                && !ways.iter().any(|&(dx, dz)| {
                                    let (ax, az) = (lx + dx, lz + dz);
                                    !((0..16).contains(&ax) && (0..16).contains(&az))
                                        || matches!(name_of(c.terrain.block(ax, y - 1, az)), "minecraft:water" | "minecraft:frosted_ice")
                                })
                        };
                        if bad {
                            *t.unrooted.entry(class.to_string()).or_default() += 1;
                        }
                    }
                    if n == "minecraft:water" {
                        match level_of(id) {
                            Some(1..=7) => t.flowing += 1,
                            Some(8..) => t.falling += 1,
                            _ => {
                                if y >= 8 && y < ground - 4 {
                                    let air = |dx: i32, dy: i32, dz: i32| {
                                        let (ax, az) = (lx + dx, lz + dz);
                                        (0..16).contains(&ax) && (0..16).contains(&az) && open(name_of(c.terrain.block(ax, y + dy, az)))
                                    };
                                    if air(1, 0, 0) || air(-1, 0, 0) || air(0, 0, 1) || air(0, 0, -1) || air(0, -1, 0) {
                                        t.unsettled += 1;
                                    }
                                }
                            }
                        }
                    }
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

/// A section of the real blocks along the line from `from` to `to` (x z), y0 to y1, as a PPM, 3 pixels a block (a
/// column a block along the line).
/// Every skylight of the tubes at the probe's volcanoes, in the engine's decorated blocks: open from the sky down to a
/// rubble cone's top that lies 2 or more under the tube's roof (a way in), or plugged.
fn skylights(data: &Arc<GeneratorData>, map: &Arc<rc::World>) -> Result<(), Error> {
    use rc::caves::upper::tubes;
    let registry = data.registry();
    let g = OverworldGenerator::for_world_with_settings(data.clone(), SEED, "minecraft:normal", "minecraft:overworld", true, Some(&stem("ranges:continents")))?;
    let mut worker = g.worker();
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let (mut ok, mut all) = (0, 0);
    for (vx, vz) in [(1057, 2601), (814, -9725), (-2163, -7690), (5137, 6896)] {
        for t in tubes::tubes_near(map, vx, vz) {
            for &(i, _) in &t.skylights {
                all += 1;
                let p = t.pts[i];
                let (x, z) = (p[0].floor() as i32, p[1].floor() as i32);
                let region = decorated(&g, &mut worker, ChunkPos::new(x >> 4, z >> 4))?;
                let c = &region[4];
                let block = |y: i32| name_of(c.terrain.block(x & 15, y, z & 15));
                let floor = (p[2] - 0.55 * t.b).floor() as i32 - 1;
                let roof = (p[2] + t.b).floor() as i32;
                let ground = map.cached_column(x, z).ground.ceil() as i32;
                // down from the sky: the first block that isn't open is the cone's top (or the floor)
                let top = (floor..ground + 24).rev().find(|&y| !open(block(y))).unwrap_or(floor);
                let way_in = top + 2 <= roof;
                if way_in {
                    ok += 1;
                }
                println!("  skylight {x} {z}: ground {ground}, roof {roof}, rubble top {top} ({}): {}", block(top),
                    if way_in { "open into the tube" } else { "PLUGGED" });
            }
        }
    }
    println!("skylights open from the sky into their tubes: {ok} of {all}");
    // the sinkholes: open from the sky down the throat to the rubble cone in the chamber
    let (mut ok, mut all) = (0, 0);
    for j in -16..16 {
        for i in -16..16 {
            let Some(s) = rc::caves::upper::karst::sink_in(map, i, j) else { continue };
            all += 1;
            let (x, z) = (s.x.floor() as i32, s.z.floor() as i32);
            let region = decorated(&g, &mut worker, ChunkPos::new(x >> 4, z >> 4))?;
            let c = &region[4];
            let block = |y: i32| name_of(c.terrain.block(x & 15, y, z & 15));
            let ground = map.cached_column(x, z).ground.ceil() as i32;
            let floor = s.chamber.floor as i32;
            let top = (floor - 1..ground + 24).rev().find(|&y| !open(block(y))).unwrap_or(floor);
            // open down past the throat's foot into the chamber (within 8 of its floor)
            let way_in = top <= floor + 8;
            if way_in {
                ok += 1;
            }
            println!("  sinkhole {x} {z}: ground {ground}, chamber floor {floor}, first solid {top} ({}): {}", block(top),
                if way_in { "open into the chamber" } else { "PLUGGED" });
        }
    }
    println!("sinkholes open from the sky into their chambers: {ok} of {all}");
    Ok(())
}

/// The probe's volcanoes (a point in each one's cell).
const VOLCANOES: [(i32, i32); 4] = [(1057, 2601), (814, -9725), (-2163, -7690), (5137, 6896)];

/// The new sections (the volcano, the ice cavern, a join), with `tag` after their names ("-before" with the caves off).
fn new_sections(data: &Arc<GeneratorData>, map: &Arc<rc::World>, out: &Path, tag: &str) -> Result<(), Error> {
    // the inland volcano, across its cone through James's view (1141 2481) and its middle
    if let Some(p) = rc::peaks::volcanoes_in_cell(map, 1141.0, 2481.0).first() {
        let top = map.cached_column(p.x as i32, p.z as i32).ground as i32;
        let r = (p.reach * 0.8) as i32;
        section(data, out, &format!("volcano{tag}"), (p.x as i32 - r, 2481), (p.x as i32 + r, 2481), (20, top + 12))?;
        slice(data, out, &format!("volcano-slice{tag}"), (p.x as i32 - r, p.z as i32 - r), (p.x as i32 + r, p.z as i32 + r), 70)?;
    }
    // an ice cavern: across its middle, along a stretch, and a slice at its floor (with the joins to vanilla's caves)
    if let Some(c) = rc::caves::upper::cavern::caverns_near(map, -380, -3658, 600).iter().max_by_key(|c| c.pts.len()) {
        let m = c.pts.len() / 2;
        let (a, b) = (c.pts[m], c.pts[m + 1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dz).max(1e-9);
        let (nx, nz) = (-dz / l, dx / l);
        let half = a[4] + 14.0;
        section(data, out, &format!("cavern-across{tag}"), ((a[0] - nx * half) as i32, (a[1] - nz * half) as i32),
            ((a[0] + nx * half) as i32, (a[1] + nz * half) as i32), (a[2] as i32 - 24, (a[2] + a[3]) as i32 + 24))?;
        let (p, q) = (c.pts[m - 6], c.pts[m + 6]);
        section(data, out, &format!("cavern-along{tag}"), (p[0] as i32, p[1] as i32), (q[0] as i32, q[1] as i32),
            (a[2] as i32 - 24, (a[2] + a[3]) as i32 + 24))?;
        let (x0, z0, x1, z1) = c.pts[m - 8..m + 8].iter().fold((i32::MAX, i32::MAX, i32::MIN, i32::MIN), |b, p| {
            (b.0.min(p[0] as i32 - 30), b.1.min(p[1] as i32 - 30), b.2.max(p[0] as i32 + 30), b.3.max(p[1] as i32 + 30))
        });
        slice(data, out, &format!("cavern-slice{tag}"), (x0, z0), (x1, z1), a[2] as i32 + 4)?;
        println!("  cavern at {:.0} {:.0}: floor {:.0}, height {:.0}, half-width {:.0}; way in from {:.0} {:.0}",
            a[0], a[1], a[2], a[3], a[4], c.pts[0][0] + c.adit.0[0] * c.adit.1, c.pts[0][1] + c.adit.0[1] * c.adit.1);
    }
    Ok(())
}

/// The engine's blocks from lo to hi (inclusive), as "x y z name" lines, stone and deepslate left out.
fn dump(data: &Arc<GeneratorData>, out: &Path, lo: [i32; 3], hi: [i32; 3]) -> Result<(), Error> {
    let registry = data.registry();
    let g = OverworldGenerator::for_world_with_settings(data.clone(), SEED, "minecraft:normal", "minecraft:overworld", true, Some(&stem("ranges:continents")))?;
    let mut worker = g.worker();
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let mut text = String::new();
    for cz in lo[2] >> 4..=hi[2] >> 4 {
        for cx in lo[0] >> 4..=hi[0] >> 4 {
            let r = decorated(&g, &mut worker, ChunkPos::new(cx, cz))?;
            let c = &r[4];
            for z in (cz * 16).max(lo[2])..=(cz * 16 + 15).min(hi[2]) {
                for x in (cx * 16).max(lo[0])..=(cx * 16 + 15).min(hi[0]) {
                    for y in lo[1]..=hi[1] {
                        let n = name_of(c.terrain.block(x & 15, y, z & 15));
                        if n != "minecraft:stone" && n != "minecraft:deepslate" {
                            text.push_str(&format!("{x} {y} {z} {n}\n"));
                        }
                    }
                }
            }
        }
    }
    // (a corner of stone marked, so the dump's box is whole even where its edge is all rock)
    text.push_str(&format!("{} {} {} minecraft:stone\n{} {} {} minecraft:stone\n", lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]));
    std::fs::write(out, text)?;
    println!("dump: {} {} {} to {} {} {} into {}", lo[0], lo[1], lo[2], hi[0], hi[1], hi[2], out.display());
    Ok(())
}

/// A flat slice at height y over from .. to, each block 2 pixels: air under the map's ground is cave air.
fn slice(data: &Arc<GeneratorData>, out: &Path, name: &str, from: (i32, i32), to: (i32, i32), y: i32) -> Result<(), Error> {
    let registry = data.registry();
    let g = OverworldGenerator::for_world_with_settings(data.clone(), SEED, "minecraft:normal", "minecraft:overworld", true, Some(&stem("ranges:continents")))?;
    let mut worker = g.worker();
    let map = rc::world(SEED);
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let (w, h, s) = ((to.0 - from.0) as usize, (to.1 - from.1) as usize, 2usize);
    let mut img = vec![0u8; w * h * s * s * 3];
    let mut regions: BTreeMap<(i32, i32), [ProtoChunk; 9]> = BTreeMap::new();
    for z in from.1..to.1 {
        for x in from.0..to.0 {
            let key = (x >> 4, z >> 4);
            if !regions.contains_key(&key) {
                let r = decorated(&g, &mut worker, ChunkPos::new(key.0, key.1))?;
                regions.insert(key, r);
            }
            let c = &regions[&key][4];
            let n = name_of(c.terrain.block(x & 15, y, z & 15)).trim_start_matches("minecraft:");
            let air = n == "air" || n == "cave_air";
            let sky = f64::from(y) > f64::from(map.cached_column(x, z).ground) - 2.0;
            let colour = engine_colour(n, air, sky);
            let (px, py) = ((x - from.0) as usize, (z - from.1) as usize);
            for dy in 0..s {
                for dx in 0..s {
                    let o = ((py * s + dy) * w * s + px * s + dx) * 3;
                    img[o..o + 3].copy_from_slice(&colour);
                }
            }
        }
        // (a region per chunk row is enough: the slice runs row by row)
        regions.retain(|k, _| k.1 >= (z >> 4));
    }
    let mut file = format!("P6\n{} {}\n255\n", w * s, h * s).into_bytes();
    file.extend(img);
    std::fs::write(out.join(format!("{name}.ppm")), file)?;
    println!("slice {name}: {} {} to {} {}, y {y}", from.0, from.1, to.0, to.1);
    Ok(())
}

fn section(data: &Arc<GeneratorData>, out: &Path, name: &str, from: (i32, i32), to: (i32, i32), (y0, y1): (i32, i32)) -> Result<(), Error> {
    let registry = data.registry();
    let g = OverworldGenerator::for_world_with_settings(data.clone(), SEED, "minecraft:normal", "minecraft:overworld", true, Some(&stem("ranges:continents")))?;
    let mut worker = g.worker();
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let len = f64::from(to.0 - from.0).hypot(f64::from(to.1 - from.1)).round().max(1.0) as usize;
    let (w, h, s) = (len, (y1 - y0) as usize, 3usize);
    let mut img = vec![0u8; w * h * s * s * 3];
    let mut regions: BTreeMap<(i32, i32), [ProtoChunk; 9]> = BTreeMap::new();
    for i in 0..len {
        let f = i as f64 / len as f64;
        let x = (f64::from(from.0) + f * f64::from(to.0 - from.0)).round() as i32;
        let z = (f64::from(from.1) + f * f64::from(to.1 - from.1)).round() as i32;
        let key = (x >> 4, z >> 4);
        if !regions.contains_key(&key) {
            let r = decorated(&g, &mut worker, ChunkPos::new(key.0, key.1))?;
            regions.insert(key, r);
        }
        let c = &regions[&key][4];
        let mut sky = true;
        for y in (y0..y1).rev() {
            let n = name_of(c.terrain.block(x & 15, y, z & 15)).trim_start_matches("minecraft:");
            let air = n == "air" || n == "cave_air";
            if !air && !n.contains("leaves") && !n.contains("log") && !n.contains("grass") {
                sky = false;
            }
            let colour = engine_colour(n, air, sky);
            let (px, py) = (i, (y1 - 1 - y) as usize);
            for dy in 0..s {
                for dx in 0..s {
                    let o = ((py * s + dy) * w * s + px * s + dx) * 3;
                    img[o..o + 3].copy_from_slice(&colour);
                }
            }
        }
    }
    let mut file = format!("P6\n{} {}\n255\n", w * s, h * s).into_bytes();
    file.extend(img);
    std::fs::write(out.join(format!("{name}.ppm")), file)?;
    println!("section {name}: {} {} to {} {}, y {y0}..{y1}", from.0, from.1, to.0, to.1);
    Ok(())
}

/// The sections' colours (docs/caves-upper.md 7 has the key).
fn engine_colour(n: &str, air: bool, sky: bool) -> [u8; 3] {
    match n {
        _ if air && sky => [196, 222, 240],
        _ if air => [255, 250, 225],
        "water" => [51, 110, 190],
        "lava" => [255, 120, 20],
        "magma_block" => [200, 70, 20],
        "basalt" | "smooth_basalt" => [70, 70, 76],
        "blackstone" => [40, 36, 44],
        "ice" => [195, 228, 250],
        "packed_ice" => [150, 190, 235],
        "sea_lantern" => [255, 245, 150],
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
    }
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
    // a dump of the engine's blocks in a box, for `ranges-preview inside dump` (run by hand): CAVE_PROBE_DUMP is
    // "x,y,z,r,h"; the box is x ± r, y ± h, z ± r; stone and deepslate are left out
    if let Ok(spec) = std::env::var("CAVE_PROBE_DUMP") {
        let v: Vec<i32> = spec.split(',').map(|t| t.trim().parse().unwrap_or(0)).collect();
        let [x, y, z, r, h] = [v[0], v[1], v[2], v[3], v[4]];
        return dump(&data, Path::new(&args[2]), [x - r, y - h, z - r], [x + r, y + h, z + r]);
    }
    // the sections only (run by hand, with RANGES_CAVES=off for the "before")
    if std::env::var("CAVE_PROBE_SECTIONS").is_ok() {
        let out = Path::new(&args[2]);
        std::fs::create_dir_all(out)?;
        let tag = if std::env::var("RANGES_CAVES").is_ok_and(|v| v.trim() == "off") { "-before" } else { "" };
        return new_sections(&data, &map, out, tag);
    }
    let mut list = chunks(&map);
    list.extend(structure_chunks(&data)?);
    let desert = desert_structure_chunks(&data, &list)?;
    list.extend(desert);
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
    println!("\nwater, whole chunks: flowing {} on / {} off; falling {} / {}; still water underground by air {} / {}",
        on.flowing, off.flowing, on.falling, off.falling, on.unsettled, off.unsettled);
    println!("fluid ticks scheduled {} on / {} off; postprocessing marks {} / {}", on.fluid_ticks, off.fluid_ticks, on.marks, off.marks);
    println!("blocks in the structures' boxes: on {} solid {} open; off {} solid {} open; {}", on.boxed.0, on.boxed.1, off.boxed.0, off.boxed.1,
        if on.boxed == off.boxed { "the same" } else { "DIFFER" });
    {
        let (a, b): (std::collections::BTreeSet<&String>, std::collections::BTreeSet<&String>) =
            (on.boxed_open.iter().collect(), off.boxed_open.iter().collect());
        for p in a.symmetric_difference(&b).take(8) {
            println!("  open {} at {p}", if a.contains(p) { "on only" } else { "off only" });
        }
    }
    println!("structures reaching the chunks: on {:?}\n                                off {:?}\n                                vanilla {:?}", on.structures, off.structures, vanilla.structures);
    println!("structures {} (on and off)", if on.structures == off.structures { "the same" } else { "DIFFER" });
    println!("sand and gravel over air or a fluid, by class: on {:?}\n                                          off {:?}", on.floating, off.floating);
    println!("cacti and sugar cane that can't stand, by class: on {:?}\n                                          off {:?}", on.unrooted, off.unrooted);
    {
        let (a, b): (std::collections::BTreeSet<&String>, std::collections::BTreeSet<&String>) =
            (on.floating_at.iter().collect(), off.floating_at.iter().collect());
        let only: Vec<&&String> = a.difference(&b).collect();
        println!("floating blocks with the caves on only: {} (off only: {})", only.len(), b.difference(&a).count());
        for p in only.iter().take(40) {
            println!("  on only: {p}");
        }
    }
    println!("ms a decorated region: on {:.1}, off {:.1}, vanilla {:.1}", on.ms / n as f64, off.ms / n as f64, vanilla.ms / n as f64);
    skylights(&data, &map)?;
    if let Some(dir) = args.get(2) {
        let out = Path::new(dir);
        std::fs::create_dir_all(out)?;
        new_sections(&data, &map, out, "")?;
        use rc::caves::upper::{halls, karst, tubes};
        if let Some(t) = tubes::tubes_near(&map, 1057, 2601).first() {
            let (i, _) = t.skylights[0];
            let p = t.pts[i];
            section(&data, out, "tube", (p[0] as i32 - 40, p[1] as i32), (p[0] as i32 + 40, p[1] as i32), (p[2] as i32 - 16, p[2] as i32 + 30))?;
        }
        if let Some(s) = (-16..16).flat_map(|j| (-16..16).map(move |i| (i, j))).find_map(|(i, j)| karst::sink_in(&map, i, j)) {
            section(&data, out, "sinkhole", (s.x as i32 - 40, s.z as i32), (s.x as i32 + 40, s.z as i32), (s.chamber.floor as i32 - 30, s.ground as i32 + 12))?;
        }
        // the glacier tunnel: along it from its lower end up the glacier, and across it (the longest found)
        if let Some((sx, sz, ax, az)) = glacier_run(&map) {
            let g = map.cached_column(sx, sz).ground as i32;
            let (ux, uz) = (sx - (ax * 90.0) as i32, sz - (az * 90.0) as i32);
            section(&data, out, "glacier", (sx + (ax * 20.0) as i32, sz + (az * 20.0) as i32), (ux, uz), (g - 12, g + 34))?;
            let (mx, mz) = (sx - (ax * 30.0) as i32, sz - (az * 30.0) as i32);
            let gm = map.cached_column(mx, mz).ground as i32;
            section(&data, out, "glacier-across", (mx - (az * 30.0) as i32, mz + (ax * 30.0) as i32), (mx + (az * 30.0) as i32, mz - (ax * 30.0) as i32), (gm - 12, gm + 28))?;
        }
        if let Some(h) = (-30..30).flat_map(|j| (-30..30).map(move |i| (i, j))).find_map(|(i, j)| halls::hall_in(&map, i, j)) {
            section(&data, out, "hall", (h.x as i32 - 48, h.z as i32), (h.x as i32 + 48, h.z as i32), (h.floor as i32 - 10, h.floor as i32 + h.h as i32 + 40))?;
        }
        // a sea passage: along it, from the sea in to its end
        if let Some(pts) = rc::caves::upper::sea::passages_near(&map, 0, 0, 4000).into_iter().max_by_key(|p| p.len()) {
            let (a, b) = (pts[0], pts[pts.len() - 1]);
            let (dx, dz) = ((b[0] - a[0]).signum() as i32 * 8, (b[1] - a[1]).signum() as i32 * 8);
            section(&data, out, "sea", (a[0] as i32 - dx, a[1] as i32 - dz), (b[0] as i32 + dx, b[1] as i32 + dz), (40, 100))?;
        }
        if let Some((_, p)) = list.iter().find(|(c, _)| *c == "karst") {
            let (x, z) = (p.x * 16 + 8, p.z * 16 + 8);
            let g = map.cached_column(x, z).ground as i32;
            section(&data, out, "karst", (x - 64, z), (x + 64, z), (8, g + 10))?;
        }
    }
    Ok(())
}

/// The longest glacier tunnel found (on a 24-block grid): its lower end (x z) and the way the ice flows (unit x z).
fn glacier_run(map: &Arc<rc::World>) -> Option<(i32, i32, f64, f64)> {
    use rc::caves::upper::ice;
    let on = |x: f64, z: f64| ice::tunnel(map, x as i32, z as i32).is_some();
    let mut best: Option<(i32, i32, i32, f64, f64)> = None;
    for z in (-4000..4000).step_by(24) {
        for x in (-4000..4000).step_by(24) {
            if ice::tunnel(map, x, z).is_none() {
                continue;
            }
            let c = map.cached_column(x, z);
            let (ax, az) = (f64::from(c.aspect.cos()), f64::from(c.aspect.sin()));
            let down = (1..200).take_while(|&k| on(x as f64 + ax * k as f64, z as f64 + az * k as f64)).count() as i32;
            let up = (1..200).take_while(|&k| on(x as f64 - ax * k as f64, z as f64 - az * k as f64)).count() as i32;
            if best.is_none_or(|b| up + down > b.0) {
                best = Some((up + down, x + (ax * f64::from(down)) as i32, z + (az * f64::from(down)) as i32, ax, az));
            }
        }
    }
    best.map(|(_, x, z, ax, az)| (x, z, ax, az))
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
