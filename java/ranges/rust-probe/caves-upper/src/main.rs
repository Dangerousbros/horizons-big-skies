//! The caves-upper area's Rust probe: runs Ranges' own caves (the real ranges/native/continents, read-only, included
//! by its path: the game's map, the landforms on) over synthetic chunks and writes the golden the Java check
//! CavesUpperCheck compares against, hashes only. README.md has the commands.
#[path = "../../../../../ranges/native/continents/mod.rs"]
#[allow(dead_code, unused_imports, clippy::all)]
mod continents;

use continents::caves::{self, Cell, Chunk, Kind, biome, upper};
use continents::{Column, DRY, World, ops};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

const SEED: i64 = 20261112;
const MIN_Y: i32 = -64;
const MAX_Y: i32 = 320;
const S: u64 = 0x5EED_CA7E;

/// FNV-1a 64, the parity checks' hash (MapCheck).
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn bytes(&mut self, b: &[u8]) {
        for &x in b {
            self.0 ^= u64::from(x);
            self.0 = self.0.wrapping_mul(0x100_0000_01b3);
        }
    }
    fn i(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }
    fn f(&mut self, v: f32) {
        self.bytes(&v.to_bits().to_le_bytes());
    }
    fn d(&mut self, v: f64) {
        self.bytes(&v.to_bits().to_le_bytes());
    }
    fn s(&mut self, v: &str) {
        self.bytes(v.as_bytes());
        self.bytes(&[0xFF]);
    }
    fn kind(&mut self, k: Kind) {
        let (t, d) = match k {
            Kind::None => (0, 0),
            Kind::Vanilla => (1, 0),
            Kind::Karst => (2, 0),
            Kind::Tube => (3, 0),
            Kind::Ice => (4, 0),
            Kind::Sea => (5, 0),
            Kind::Hall => (6, 0),
            Kind::Table => (7, 0),
            Kind::Desert => (8, 0),
            Kind::Deep(n) => (9, i32::from(n)),
        };
        self.i(t);
        self.i(d);
    }
}

/// The synthetic ground (CavesUpperCheck.base the same): the column's ground in stone, deepslate under 0, grass on
/// top, ice on the high peaks, ore and vanilla-like pockets of air (water low down) by an integer hash, the column's
/// water over it.
fn base(c: &Column, x: i32, y: i32, z: i32) -> &'static str {
    let g = c.ground.floor() as i32;
    if y > g {
        return if c.water > DRY && (y as f32) < c.water { "minecraft:water" } else { "minecraft:air" };
    }
    let p = ops::mix(&[S, (x >> 2) as u64, (y >> 2) as u64, (z >> 2) as u64]);
    if y < g - 6 && p % 19 == 0 {
        return if y < 10 && p % 38 == 0 { "minecraft:water" } else { "minecraft:air" };
    }
    if g > 190 && y > g - 3 {
        return "minecraft:packed_ice";
    }
    let h = ops::mix(&[S ^ 1, x as u64, y as u64, z as u64]);
    if h % 61 == 0 {
        "minecraft:iron_ore"
    } else if y < 0 {
        "minecraft:deepslate"
    } else if y == g {
        "minecraft:grass_block"
    } else {
        "minecraft:stone"
    }
}

struct Blocks {
    world: Arc<World>,
    set: HashMap<(i32, i32, i32), &'static str>,
}

impl Blocks {
    fn at(&self, x: i32, y: i32, z: i32) -> Cell {
        if let Some(b) = self.set.get(&(x, y, z)) {
            return caves::cell(b);
        }
        caves::cell(base(&self.world.cached_column(x, z), x, y, z))
    }
}

struct Case {
    name: String,
    cx: i32,
    cz: i32,
    n: i32,
}

fn parse_case(s: &str) -> Case {
    let p: Vec<&str> = s.split(':').collect();
    Case { name: p[0].to_string(), cx: p[1].parse().unwrap(), cz: p[2].parse().unwrap(), n: p[3].parse().unwrap() }
}

/// The structure box the case's first chunk holds.
fn boxes(x0: i32, z0: i32, first: bool) -> Vec<([i32; 3], [i32; 3])> {
    if first { vec![([x0 + 4, 30, z0 + 4], [x0 + 9, 75, z0 + 9])] } else { Vec::new() }
}

/// Fills one chunk and hashes what it left: every block it set (the last name set there), by position, then every pour,
/// in order of position. The outcome, not the order of the calls: the deep tier settles its decoration in a HashMap's
/// order (deep/settle.rs), which changes from run to run in Rust itself.
fn fill(world: &Arc<World>, blocks: &RefCell<Blocks>, x0: i32, z0: i32, first: bool, h: &mut Fnv) -> (usize, usize) {
    let (mut sets, mut pours) = (0, 0);
    let bx = boxes(x0, z0, first);
    let left = RefCell::new(std::collections::BTreeMap::new());
    let poured = RefCell::new(Vec::new());
    {
        let mut look = |[x, y, z]: [i32; 3]| blocks.borrow().at(x, y, z);
        let mut set = |[x, y, z]: [i32; 3], b: &'static str| {
            left.borrow_mut().insert((x, y, z), b);
            blocks.borrow_mut().set.insert((x, y, z), b);
            sets += 1;
        };
        let mut pour = |[x, y, z]: [i32; 3]| {
            poured.borrow_mut().push((x, y, z));
            pours += 1;
        };
        let mut chunk = Chunk { x0, z0, min_y: MIN_Y, max_y: MAX_Y, look: &mut look, set: &mut set, pour: &mut pour, boxes: &bx };
        caves::fill_chunk(world, &mut chunk);
    }
    for ((x, y, z), b) in left.into_inner() {
        h.bytes(&[1]);
        h.i(x);
        h.i(y);
        h.i(z);
        h.s(b);
    }
    let mut poured = poured.into_inner();
    poured.sort();
    for (x, y, z) in poured {
        h.bytes(&[2]);
        h.i(x);
        h.i(y);
        h.i(z);
    }
    (sets, pours)
}

fn golden(out: &str, cases: &[String]) {
    let world = continents::world(SEED);
    let tiers = std::env::var("RANGES_CAVES").unwrap_or_default();
    let mut lines = vec![
        "# caves-upper: CavesUpperCheck compares against it (rust-probe/caves-upper/README.md)".to_string(),
        format!("caves {}", if tiers.trim().is_empty() { "all" } else { tiers.trim() }),
    ];
    for case in cases.iter().map(|s| parse_case(s)) {
        let blocks = RefCell::new(Blocks { world: world.clone(), set: HashMap::new() });
        lines.push(format!("case {} {} {} {}", case.name, case.cx, case.cz, case.n));
        let chunks: Vec<(i32, i32)> =
            (0..case.n).flat_map(|j| (0..case.n).map(move |i| ((case.cx + i) * 16, (case.cz + j) * 16))).collect();
        let t = Instant::now();
        for (k, &(x0, z0)) in chunks.iter().enumerate() {
            let mut h = Fnv::new();
            let (sets, pours) = fill(&world, &blocks, x0, z0, k == 0, &mut h);
            lines.push(format!("fill {x0} {z0} {sets} {pours} {:016x}", h.0));
        }
        let fill_ms = t.elapsed().as_secs_f64() * 1000.0;
        for &(x0, z0) in &chunks {
            let b = blocks.borrow();
            let plan = caves::decorate(&world, x0, z0, &mut |[x, y, z]| b.at(x, y, z));
            let mut h = Fnv::new();
            for ([x, y, z], name) in &plan {
                h.i(*x);
                h.i(*y);
                h.i(*z);
                h.s(name);
            }
            lines.push(format!("decorate {x0} {z0} {} {:016x}", plan.len(), h.0));
        }
        for &(x0, z0) in &chunks {
            let (mut hb, mut hv, mut he) = (Fnv::new(), Fnv::new(), Fnv::new());
            let mut held = 0;
            for dz in 0..16 {
                for dx in 0..16 {
                    let (x, z) = (x0 + dx, z0 + dz);
                    let c = world.cached_column(x, z);
                    let b = biome::bands(&world, x, z, &c);
                    hb.bytes(&[b.is_empty() as u8]);
                    for y in (MIN_Y..MAX_Y).step_by(2) {
                        match b.code(&c, y) {
                            Some(code) => {
                                held += 1;
                                hb.f(code)
                            }
                            None => hb.i(-1),
                        }
                    }
                    hv.d(upper::volcano_solid(&c));
                    he.bytes(&[upper::entrance(&world, x, z) as u8]);
                }
            }
            lines.push(format!("bands {x0} {z0} {held} {:016x}", hb.0));
            lines.push(format!("solid {x0} {z0} {:016x}", hv.0));
            lines.push(format!("entrance {x0} {z0} {:016x}", he.0));
            let mut hk = Fnv::new();
            let mut found = 0;
            for dz in (0..16).step_by(4) {
                for dx in (0..16).step_by(4) {
                    for y in (MIN_Y..MAX_Y).step_by(3) {
                        match caves::block(&world, x0 + dx, y, z0 + dz) {
                            Some((name, kind)) => {
                                found += 1;
                                hk.s(name);
                                hk.kind(kind);
                            }
                            None => hk.i(-1),
                        }
                    }
                }
            }
            lines.push(format!("block {x0} {z0} {found} {:016x}", hk.0));
            let sites = caves::sites_near(&world, x0 + 8, z0 + 8, 96);
            let mut hs = Fnv::new();
            for s in &sites {
                hs.kind(s.kind);
                s.min.iter().chain(&s.max).for_each(|&v| hs.i(v));
            }
            lines.push(format!("sites {x0} {z0} {} {:016x}", sites.len(), hs.0));
            let sense = caves::sense(&world, x0 + 8, z0 + 8);
            let mut hn = Fnv::new();
            for (p, r) in &sense.lakes {
                p.iter().for_each(|&v| hn.f(v));
                hn.f(*r);
            }
            hn.bytes(&[0xA1]);
            for (p, r) in &sense.falls {
                p.iter().for_each(|&v| hn.f(v));
                hn.f(*r);
            }
            hn.bytes(&[0xA2]);
            for (p, r, d) in &sense.openings {
                p.iter().for_each(|&v| hn.f(v));
                hn.f(*r);
                d.iter().for_each(|&v| hn.f(v));
            }
            hn.bytes(&[0xA3]);
            for (p, w, s) in &sense.rivers {
                p.iter().for_each(|&v| hn.f(v));
                hn.f(*w);
                hn.f(*s);
            }
            let n = sense.lakes.len() + sense.falls.len() + sense.openings.len() + sense.rivers.len();
            lines.push(format!("sense {x0} {z0} {n} {:016x}", hn.0));
        }
        // the property-like answers, once a case
        let mut hc = Fnv::new();
        for (name, code) in biome::cave_biomes() {
            hc.s(name);
            hc.f(code);
        }
        for y in -80..40 {
            let (u, d) = caves::tier_weight(f64::from(y));
            hc.d(u);
            hc.d(d);
        }
        lines.push(format!("table {:016x}", hc.0));
        eprintln!("{}: {} chunks, fill {:.2} ms a chunk (cold)", case.name, chunks.len(), fill_ms / chunks.len() as f64);
    }
    std::fs::write(format!("{out}/caves-upper.txt"), lines.join("\n") + "\n").unwrap();
}

/// Times fill_chunk over a case's chunks (warm: a first pass fills the caches), without recording.
fn bench(case: &str, rounds: usize) {
    let world = continents::world(SEED);
    let case = parse_case(case);
    let chunks: Vec<(i32, i32)> =
        (0..case.n).flat_map(|j| (0..case.n).map(move |i| ((case.cx + i) * 16, (case.cz + j) * 16))).collect();
    for round in 0..=rounds {
        let blocks = RefCell::new(Blocks { world: world.clone(), set: HashMap::new() });
        let t = Instant::now();
        for (k, &(x0, z0)) in chunks.iter().enumerate() {
            let mut h = Fnv::new();
            fill(&world, &blocks, x0, z0, k == 0, &mut h);
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / chunks.len() as f64;
        eprintln!("{} round {round}: fill {ms:.3} ms a chunk", case.name);
    }
}

/// Prints every block fill_chunk sets and pours in a case's chunks (to bisect a hash that differs: the Java check's
/// CavesUpperCheck.dump prints the same).
fn dump(case: &str) {
    let world = continents::world(SEED);
    let case = parse_case(case);
    let blocks = RefCell::new(Blocks { world: world.clone(), set: HashMap::new() });
    let mut k = 0;
    for j in 0..case.n {
        for i in 0..case.n {
            let (x0, z0) = ((case.cx + i) * 16, (case.cz + j) * 16);
            let bx = boxes(x0, z0, k == 0);
            let lines = RefCell::new(Vec::new());
            {
                let mut look = |[x, y, z]: [i32; 3]| blocks.borrow().at(x, y, z);
                let mut set = |[x, y, z]: [i32; 3], b: &'static str| {
                    lines.borrow_mut().push(format!("set {x} {y} {z} {b}"));
                    blocks.borrow_mut().set.insert((x, y, z), b);
                };
                let mut pour = |[x, y, z]: [i32; 3]| lines.borrow_mut().push(format!("pour {x} {y} {z}"));
                let mut chunk = Chunk { x0, z0, min_y: MIN_Y, max_y: MAX_Y, look: &mut look, set: &mut set, pour: &mut pour, boxes: &bx };
                caves::fill_chunk(&world, &mut chunk);
            }
            println!("chunk {x0} {z0}");
            for l in lines.into_inner() {
                println!("{l}");
            }
            k += 1;
        }
    }
}

/// The map's own blocks in the render box round x y z (192 wide, 128 tall: ranges-preview's `inside` volume
/// without the decoration), "x y z name" for every block but stone, as the Java render's engine dump.
fn map_box(x: i32, y: i32, z: i32) {
    // RANGES_SEED: another world's seed (a playtest's), else the goldens' SEED
    let seed = std::env::var("RANGES_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(SEED);
    let world = continents::world(seed);
    let (y0, y1) = (y - 48, y + 80);
    let mut out = String::new();
    for cz in z - 96..z + 96 {
        for cx in x - 96..x + 96 {
            let g = world.cached_column(cx, cz).ground;
            let b = upper::column_blocks(&world, cx, cz, y0, y1);
            for yy in y0..y1 {
                let name = match b.get((yy - y0) as usize) {
                    Some(Some((n, _))) => n,
                    _ if (yy as f32) < g => "minecraft:stone",
                    _ => "minecraft:air",
                };
                if name != "minecraft:stone" {
                    out.push_str(&format!("{cx} {yy} {cz} {name}\n"));
                }
            }
        }
    }
    print!("{out}");
}

/// The cave biome bands' codes in the render box round x y z, a quart each (x y z at the quart's low corner, as the
/// biome source samples them): "x y z code" where a band holds the quart (RANGES_SEED as `box`).
fn box_bands(x: i32, y: i32, z: i32) {
    let seed = std::env::var("RANGES_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(SEED);
    let world = continents::world(seed);
    let mut out = String::new();
    for cz in (z - 96..z + 96).step_by(4) {
        for cx in (x - 96..x + 96).step_by(4) {
            let c = world.cached_column(cx, cz);
            let b = biome::bands(&world, cx, cz, &c);
            for yy in (y - 48..y + 80).step_by(4) {
                if let Some(code) = b.code(&c, yy) {
                    out.push_str(&format!("{cx} {yy} {cz} {code}\n"));
                }
            }
        }
    }
    print!("{out}");
}

/// The upper tier's sites over a square, by kind (for choosing the cases).
fn find(x: i32, z: i32, r: i32, step: i32) {
    let seed = std::env::var("RANGES_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(SEED);
    let world = continents::world(seed);
    let mut seen = std::collections::BTreeSet::new();
    let mut zz = z - r;
    while zz <= z + r {
        let mut xx = x - r;
        while xx <= x + r {
            for s in caves::sites_near(&world, xx, zz, step) {
                let key = (format!("{:?}", s.kind), s.min, s.max);
                if seen.insert(key) {
                    let (cx, cz) = ((s.min[0] + s.max[0]) / 2, (s.min[2] + s.max[2]) / 2);
                    println!("{:?} min {:?} max {:?} middle chunk {} {}", s.kind, s.min, s.max, cx >> 4, cz >> 4);
                }
            }
            for o in upper::desert::oases_near(&world, xx, zz, step) {
                let key = ("Oasis".to_string(), [o.x as i32, 0, o.z as i32], [0; 3]);
                if seen.insert(key) {
                    println!("Oasis at {} {} chunk {} {}", o.x as i32, o.z as i32, (o.x as i32) >> 4, (o.z as i32) >> 4);
                }
            }
            xx += step;
        }
        zz += step;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["golden", out, cases @ ..] => golden(out, &cases.iter().map(|s| s.to_string()).collect::<Vec<_>>()),
        ["bench", case, rounds] => bench(case, rounds.parse().unwrap()),
        ["dump", case] => dump(case),
        ["box", x, y, z] => map_box(x.parse().unwrap(), y.parse().unwrap(), z.parse().unwrap()),
        ["bands", x, y, z] => box_bands(x.parse().unwrap(), y.parse().unwrap(), z.parse().unwrap()),
        ["find", x, z, r, step] => find(x.parse().unwrap(), z.parse().unwrap(), r.parse().unwrap(), step.parse().unwrap()),
        _ => eprintln!("usage: golden <dir> <name:cx:cz:n>... | bench <name:cx:cz:n> <rounds> | dump <name:cx:cz:n> | find <x> <z> <r> <step>"),
    }
}
