//! The caves-deep area's goldens for the Java port (java/ranges/src/headless/.../CavesDeep*Check.java): the deep tier
//! (ranges/native/continents/caves/deep) over a patch of seed 20261112 round home, written to
//! java/ranges/src/headless/resources/goldens/caves-deep-*.txt. See README.md.
#![allow(dead_code, unused_imports, unused_variables, unused_mut, unreachable_code, clippy::all)]

mod continents {
    include!(concat!(env!("OUT_DIR"), "/continents.rs"));
}

use continents::caves::deep::{self, Put, region};
use continents::caves::{Cell, Chunk, Sense};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Instant;

pub const SEED: i64 = 20261112;
/// The region and site cells probed (512-block cells): an 4 km square inland, rich in both (the probe's `scan`).
pub const I: (i64, i64) = (8, 15);
pub const J: (i64, i64) = (-16, -9);
/// The patch in blocks: x0 z0 x1 z1: the region cells' square (region cells start at 0).
pub const PATCH: [i32; 4] = [8 * 512, -16 * 512, 16 * 512 - 1, -8 * 512 - 1];
/// The site cells' square (site cells start half a tile off: deep::origin), where the rivers and rifts are.
pub const SPATCH: [i32; 4] = [8 * 512 - 8192, -16 * 512 - 8192, 16 * 512 - 8192 - 1, -8 * 512 - 8192 - 1];

// ---- hashing (as MapCheck: FNV-1a 64 over little-endian bytes) ----------------------------------------------------------

#[derive(Clone, Copy)]
struct H(u64);

impl H {
    fn new() -> H {
        H(0xcbf2_9ce4_8422_2325)
    }
    fn byte(&mut self, b: u8) {
        self.0 ^= u64::from(b);
        self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
    }
    fn i(&mut self, v: i32) {
        for b in v.to_le_bytes() {
            self.byte(b);
        }
    }
    fn s(&mut self, s: &str) {
        for &b in s.as_bytes() {
            self.byte(b);
        }
        self.byte(0xFF);
    }
    /// A float through libm: to 1/1024.
    fn q(&mut self, v: f64) {
        self.i(q(v));
    }
}

fn q(v: f64) -> i32 {
    (v * 1024.0).round() as i32
}

fn put_code(p: &Put) -> i32 {
    match p {
        Put::Set(_) => 0,
        Put::Seal(_) => 1,
        Put::Damp(_) => 2,
        Put::Coat(_) => 3,
    }
}

fn hash_puts(h: &mut H, x: i32, z: i32, out: &[(i32, Put)]) {
    if out.is_empty() {
        return;
    }
    h.i(x);
    h.i(z);
    h.i(out.len() as i32);
    for (y, p) in out {
        h.i(*y);
        h.i(put_code(p));
        h.s(p.block());
    }
}

// ---- the made-up vanilla caves ------------------------------------------------------------------------------------------

/// A made-up stand-in for vanilla's caves (integer arithmetic only, so Java gives the same): tunnels along x and z,
/// halls, a few flooded, lava at the bottom, ores in the rock. The same function is in CavesDeepChunksCheck.
pub fn base(x: i32, y: i32, z: i32) -> Cell {
    if y <= -63 {
        return Cell::Other;
    }
    let ty = (y + 64).rem_euclid(14);
    let a = x.rem_euclid(24) < 5 && ty < 5;
    let b = z.rem_euclid(28) < 4 && (2..7).contains(&ty);
    let (hx, hz) = (x.div_euclid(48), z.div_euclid(48));
    let c = (hx + hz).rem_euclid(3) == 0 && (8..40).contains(&x.rem_euclid(48)) && (8..40).contains(&z.rem_euclid(48)) && (-40..-24).contains(&y);
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (z as u32).wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    if a || b || c {
        if y < -54 {
            return Cell::Lava;
        }
        if (x.div_euclid(64) * 7 + z.div_euclid(64) * 3).rem_euclid(5) == 0 && y < -44 {
            return Cell::Water;
        }
        return Cell::Air;
    }
    if h % 61 == 0 { Cell::Ore } else { Cell::Solid }
}

/// A chunk filled over the made-up caves: the final blocks it set (last write wins) and the blocks it poured.
struct Filled {
    set: BTreeMap<[i32; 3], &'static str>,
    pours: Vec<[i32; 3]>,
    ms: f64,
}

/// The made-up caves' block names (for the settle faults: a block's name over the filled chunk).
fn base_name(x: i32, y: i32, z: i32) -> &'static str {
    match base(x, y, z) {
        Cell::Air => "minecraft:cave_air",
        Cell::Water => "minecraft:water",
        Cell::Lava => "minecraft:lava",
        Cell::Ore => "minecraft:deepslate_iron_ore",
        Cell::Other => "minecraft:bedrock",
        _ => "minecraft:deepslate",
    }
}

/// settle.rs `faults` over a filled chunk's deep band (x0..x0+15, FLOOR-6..TOP, z0..z0+15): bodies, floating blocks,
/// unsupported blocks, and a hash of the floating and unsupported counts by name.
fn faults(f: &Filled, x0: i32, z0: i32) -> (usize, usize, usize, u64) {
    let name = |p: [i32; 3]| Some(f.set.get(&p).map_or_else(|| base_name(p[0], p[1], p[2]).to_owned(), |b| (*b).to_owned()));
    let r = deep::settle::faults([x0, deep::FLOOR - 6, z0], [x0 + 15, deep::TOP, z0 + 15], &name);
    let mut h = H::new();
    for (n, c) in r.floating.iter().chain(r.unsupported.iter()) {
        h.s(n);
        h.i(*c as i32);
    }
    (r.bodies, r.floating_blocks(), r.unsupported_blocks(), h.0)
}

fn settling(on: bool) {
    // (deep::fill reads RANGES_SETTLE at every call; the probe is single-threaded)
    unsafe {
        if on {
            std::env::remove_var("RANGES_SETTLE");
        } else {
            std::env::set_var("RANGES_SETTLE", "off");
        }
    }
}

fn fill(world: &Arc<World>, x0: i32, z0: i32, boxes: &[([i32; 3], [i32; 3])]) -> Filled {
    let written: RefCell<HashMap<[i32; 3], &'static str>> = RefCell::new(HashMap::new());
    let mut pours = Vec::new();
    let mut look = |p: [i32; 3]| match written.borrow().get(&p) {
        Some(b) => continents::caves::cell(b),
        None => base(p[0], p[1], p[2]),
    };
    let mut set = |p: [i32; 3], b: &'static str| {
        written.borrow_mut().insert(p, b);
    };
    let mut pour = |p: [i32; 3]| pours.push(p);
    let t0 = Instant::now();
    {
        let mut chunk = Chunk { x0, z0, min_y: -64, max_y: 319, look: &mut look, set: &mut set, pour: &mut pour, boxes };
        deep::fill(world, &mut chunk);
    }
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let set = written.into_inner().into_iter().collect();
    pours.sort();
    Filled { set, pours, ms }
}

type World = continents::World;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "../../src/headless/resources/goldens".into());
    let world = continents::world(SEED);
    if dir == "scan" {
        // where the deep tier has room: the share of sites and regions found per 4 km square
        for j in -6..6 {
            let mut line = String::new();
            for i in -6..6 {
                let (mut s, mut r) = (0, 0);
                for b in 0..8 {
                    for a in 0..8 {
                        let (ci, cj) = (i64::from(i) * 8 + a, i64::from(j) * 8 + b);
                        s += usize::from(deep::why(&world, ci, cj).is_ok());
                        r += usize::from(region::region(&world, ci, cj).is_some_and(|r| r.heart.is_some()));
                    }
                }
                write!(line, "{s:2}/{r:2} ").unwrap();
            }
            println!("{line}");
        }
        return;
    }
    let t0 = Instant::now();
    world.home();
    println!("home {:?} ({:.0} ms)", world.home(), t0.elapsed().as_secs_f64() * 1e3);

    // ---- regions --------------------------------------------------------------------------------------------------
    let mut out = String::new();
    writeln!(out, "# caves/deep regions of seed {SEED}, cells i {I:?} j {J:?} (rust-probe/caves-deep; floats to 1/1024)").unwrap();
    writeln!(out, "# region i j style cx cz r | heart cx cz ax az yf lake bounds(6) columns-hash dark-share").unwrap();
    let t0 = Instant::now();
    let mut regions = Vec::new();
    for j in J.0..=J.1 {
        for i in I.0..=I.1 {
            regions.push((i, j, region::region(&world, i, j)));
        }
    }
    let region_ms = t0.elapsed().as_secs_f64() * 1e3 / regions.len() as f64;
    println!("regions: {} cells, {:.2} ms a cell (with the hearts)", regions.len(), region_ms);
    let t0 = Instant::now();
    for (i, j, r) in &regions {
        let Some(r) = r else {
            writeln!(out, "region {i} {j} -").unwrap();
            continue;
        };
        write!(out, "region {i} {j} {} {} {} {}", r.style.ty().name(), q(r.c[0]), q(r.c[1]), q(r.r)).unwrap();
        match &r.heart {
            None => writeln!(out, " | -").unwrap(),
            Some(h) => {
                let (a, b) = h.bounds();
                let mut hash = H::new();
                let mut puts = Vec::new();
                for z in (a[2]..=b[2]).step_by(3) {
                    for x in (a[0]..=b[0]).step_by(3) {
                        puts.clear();
                        h.column(x, z, &mut puts);
                        hash_puts(&mut hash, x, z, &puts);
                    }
                }
                writeln!(
                    out,
                    " | heart {} {} {} {} {} {} {} {} {} {} {} {} {:016x} {}",
                    q(h.c[0]),
                    q(h.c[1]),
                    q(h.a[0]),
                    q(h.a[1]),
                    h.yf,
                    h.lake.map_or("-".into(), |l| l.to_string()),
                    a[0],
                    a[1],
                    a[2],
                    b[0],
                    b[1],
                    b[2],
                    hash.0,
                    q(h.dark_share())
                )
                .unwrap();
            }
        }
    }
    println!("hearts' columns and dark shares: {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
    std::fs::write(format!("{dir}/caves-deep-regions.txt"), &out).unwrap();

    // ---- sites ----------------------------------------------------------------------------------------------------
    let mut out = String::new();
    writeln!(out, "# caves/deep sites of seed {SEED}, cells i {I:?} j {J:?} (rust-probe/caves-deep)").unwrap();
    writeln!(out, "# site i j type min(3) max(3) columns-hash (every 2nd column) | or: site i j ! why").unwrap();
    let t0 = Instant::now();
    let mut sites = Vec::new();
    for j in J.0..=J.1 {
        for i in I.0..=I.1 {
            sites.push((i, j, deep::why(&world, i, j)));
        }
    }
    println!("sites: {} cells, {:.2} ms a cell", sites.len(), t0.elapsed().as_secs_f64() * 1e3 / sites.len() as f64);
    // (warm: the same choice again, the map's tiles built)
    let t0 = Instant::now();
    for j in J.0..=J.1 {
        for i in I.0..=I.1 {
            let _ = deep::why(&world, i, j);
        }
    }
    println!("sites warm: {:.2} ms a cell", t0.elapsed().as_secs_f64() * 1e3 / sites.len() as f64);
    for (i, j, s) in &sites {
        match s {
            Err(e) => writeln!(out, "site {i} {j} ! {e}").unwrap(),
            Ok(s) => {
                let mut hash = H::new();
                let mut puts = Vec::new();
                for z in (s.min[2]..=s.max[2]).step_by(2) {
                    for x in (s.min[0]..=s.max[0]).step_by(2) {
                        puts.clear();
                        s.column(x, z, &mut puts);
                        hash_puts(&mut hash, x, z, &puts);
                    }
                }
                writeln!(
                    out,
                    "site {i} {j} {} {} {} {} {} {} {} {:016x}",
                    s.ty.name(),
                    s.min[0],
                    s.min[1],
                    s.min[2],
                    s.max[0],
                    s.max[1],
                    s.max[2],
                    hash.0
                )
                .unwrap();
            }
        }
    }
    std::fs::write(format!("{dir}/caves-deep-sites.txt"), &out).unwrap();

    // ---- chunks ---------------------------------------------------------------------------------------------------
    // the chunks: in every kind of region (at its heart and out in its tunnels), round trial chambers (copper), and in
    // every kind of site (at its middle, and on a river's channel)
    let mut chunks: Vec<(i32, i32, bool)> = Vec::new();
    let mut add = |x: f64, z: f64, boxed: bool, chunks: &mut Vec<(i32, i32, bool)>| {
        let (x0, z0) = ((x.floor() as i32).div_euclid(16) * 16, (z.floor() as i32).div_euclid(16) * 16);
        if !chunks.iter().any(|c| c.0 == x0 && c.1 == z0) {
            chunks.push((x0, z0, boxed));
        }
    };
    let mut per_style: HashMap<&str, usize> = HashMap::new();
    for (_, _, r) in &regions {
        let Some(r) = r else { continue };
        let n = per_style.entry(r.style.ty().name()).or_default();
        if *n >= 2 {
            continue;
        }
        *n += 1;
        add(r.c[0], r.c[1], false, &mut chunks);
        add(r.c[0] + 0.5 * r.r, r.c[1] + 8.0, false, &mut chunks);
        add(r.c[0] - 20.0, r.c[1] - 0.6 * r.r, false, &mut chunks);
    }
    let [px0, pz0, px1, pz1] = PATCH;
    let coppers: Vec<_> = region::regions_in(&world, px0, pz0, px1, pz1).into_iter().filter(|r| r.style == region::Style::Copper).take(3).collect();
    for (k, r) in coppers.iter().enumerate() {
        add(r.c[0] + 24.0, r.c[1] + 24.0, k == 0, &mut chunks);
        add(r.c[0] - 40.0, r.c[1] + 10.0, false, &mut chunks);
        add(r.c[0] + 90.0, r.c[1] - 60.0, false, &mut chunks);
    }
    let mut per_type: HashMap<&str, usize> = HashMap::new();
    for (_, _, s) in &sites {
        let Ok(s) = s else { continue };
        let n = per_type.entry(s.ty.name()).or_default();
        if *n >= 2 {
            continue;
        }
        *n += 1;
        add(f64::from(s.min[0] + s.max[0]) / 2.0, f64::from(s.min[2] + s.max[2]) / 2.0, false, &mut chunks);
        if let deep::Plan::River(p) = &s.plan {
            // its spring (the head's slot and first fall) and its first two cascades
            let pts = p.points();
            add(pts[0][0], pts[0][1], false, &mut chunks);
            for &(k, _) in p.cascades.iter().skip(1).take(2) {
                add(pts[k][0], pts[k][1], false, &mut chunks);
            }
        }
        if s.ty == deep::Type::River {
            let mut found = 0;
            'scan: for z0 in (s.min[2]..=s.max[2]).step_by(16) {
                for x0 in (s.min[0]..=s.max[0]).step_by(16) {
                    if deep::channel(&world, x0 + 8, z0 + 8).is_some() {
                        add(f64::from(x0 + 8), f64::from(z0 + 8), false, &mut chunks);
                        found += 1;
                        if found == 2 {
                            break 'scan;
                        }
                    }
                }
            }
        }
    }
    let mut out = String::new();
    writeln!(out, "# caves/deep chunks of seed {SEED} filled over the made-up caves (CavesDeepChunksCheck.base), settled").unwrap();
    writeln!(out, "# chunk x0 z0 boxed blocks-set set-hash pours pours-hash decorations decorate-hash").unwrap();
    writeln!(out, "#   | unsettled: blocks-set set-hash faults(bodies floating unsupported hash) | settled: faults(4)").unwrap();
    let mut total_ms = 0.0;
    let mut deco_ms = 0.0;
    for &(x0, z0, boxed) in &chunks {
        let boxes: Vec<([i32; 3], [i32; 3])> = if boxed { vec![([x0 + 2, -40, z0 + 3], [x0 + 9, -30, z0 + 12])] } else { Vec::new() };
        settling(false);
        let raw = fill(&world, x0, z0, &boxes);
        settling(true);
        let f = fill(&world, x0, z0, &boxes);
        total_ms += f.ms;
        let mut hr = H::new();
        for (p, b) in &raw.set {
            hr.i(p[0]);
            hr.i(p[1]);
            hr.i(p[2]);
            hr.s(b);
        }
        let (fa, fs) = (faults(&raw, x0, z0), faults(&f, x0, z0));
        let mut hs = H::new();
        for (p, b) in &f.set {
            hs.i(p[0]);
            hs.i(p[1]);
            hs.i(p[2]);
            hs.s(b);
        }
        let mut hp = H::new();
        for p in &f.pours {
            hp.i(p[0]);
            hp.i(p[1]);
            hp.i(p[2]);
        }
        // the decoration, over the filled chunk
        let mut look = |p: [i32; 3]| match f.set.get(&p) {
            Some(b) => continents::caves::cell(b),
            None => base(p[0], p[1], p[2]),
        };
        let mut plan = Vec::new();
        let t1 = Instant::now();
        deep::decorate(&world, x0, z0, &mut look, &mut plan);
        deco_ms += t1.elapsed().as_secs_f64() * 1e3;
        plan.sort();
        plan.dedup();
        let mut hd = H::new();
        for (p, b) in &plan {
            hd.i(p[0]);
            hd.i(p[1]);
            hd.i(p[2]);
            hd.s(b);
        }
        writeln!(
            out,
            "chunk {x0} {z0} {} {} {:016x} {} {:016x} {} {:016x} | {} {:016x} {} {} {} {:016x} | {} {} {} {:016x}",
            u8::from(boxed),
            f.set.len(),
            hs.0,
            f.pours.len(),
            hp.0,
            plan.len(),
            hd.0,
            raw.set.len(),
            hr.0,
            fa.0,
            fa.1,
            fa.2,
            fa.3,
            fs.0,
            fs.1,
            fs.2,
            fs.3
        )
        .unwrap();
    }
    println!("chunks: {} filled, {:.2} ms a chunk (fill, settled), decorate {:.2} ms a chunk", chunks.len(), total_ms / chunks.len() as f64, deco_ms / chunks.len() as f64);
    std::fs::write(format!("{dir}/caves-deep-chunks.txt"), &out).unwrap();
    // (warm: every chunk filled and decorated again)
    let (mut fill_ms, mut deco_ms) = (0.0, 0.0);
    for &(x0, z0, boxed) in &chunks {
        let boxes: Vec<([i32; 3], [i32; 3])> = if boxed { vec![([x0 + 2, -40, z0 + 3], [x0 + 9, -30, z0 + 12])] } else { Vec::new() };
        let f = fill(&world, x0, z0, &boxes);
        fill_ms += f.ms;
        let mut look = |p: [i32; 3]| match f.set.get(&p) {
            Some(b) => continents::caves::cell(b),
            None => base(p[0], p[1], p[2]),
        };
        let mut plan = Vec::new();
        let t1 = Instant::now();
        deep::decorate(&world, x0, z0, &mut look, &mut plan);
        deco_ms += t1.elapsed().as_secs_f64() * 1e3;
    }
    println!("chunks warm: {:.2} ms a chunk (fill, settled), decorate {:.2} ms a chunk", fill_ms / chunks.len() as f64, deco_ms / chunks.len() as f64);

    // ---- points ---------------------------------------------------------------------------------------------------
    // every 48th column over the regions' patch and over the sites' patch: the region there and its band, the planned
    // blocks, the river's channel and current, the volumes near; and the sense every 192nd. Then every 6th point of
    // each river's course (the block it falls in): the same, and the sense at each.
    let t0 = Instant::now();
    let mut out = String::new();
    writeln!(out, "# caves/deep at points of seed {SEED}, every 48th column over the patches (rust-probe/caves-deep)").unwrap();
    writeln!(out, "# row patch z: hash of (region at, biome band, block at 9 heights, channel, current, sites near) along x; sense every 4th;").unwrap();
    writeln!(out, "#   found: regions, blocks, channels, sense entries").unwrap();
    writeln!(out, "# course i j: every 6th point of the river's course, the same and the sense at each").unwrap();
    for (n, patch) in [PATCH, SPATCH].iter().enumerate() {
        let [px0, pz0, px1, pz1] = *patch;
        for z in (pz0..=pz1).step_by(48) {
            let mut h = H::new();
            let mut hs = H::new();
            let mut found = [0usize; 4];
            for x in (px0..=px1).step_by(48) {
                point(&world, x, z, &mut h, &mut found);
                if ((x - px0) / 48) % 4 == 0 && ((z - pz0) / 48) % 4 == 0 {
                    sense_hash(&world, x, z, &mut hs, &mut found);
                }
            }
            writeln!(out, "row {n} {z} {:016x} {:016x} {} {} {} {}", h.0, hs.0, found[0], found[1], found[2], found[3]).unwrap();
        }
    }
    for (i, j, s) in &sites {
        let Ok(s) = s else { continue };
        let deep::Plan::River(p) = &s.plan else { continue };
        let mut h = H::new();
        let mut hs = H::new();
        let mut found = [0usize; 4];
        for q in p.points().iter().step_by(6) {
            let (x, z) = (q[0].floor() as i32, q[1].floor() as i32);
            point(&world, x, z, &mut h, &mut found);
            sense_hash(&world, x, z, &mut hs, &mut found);
        }
        writeln!(out, "course {i} {j} {:016x} {:016x} {} {} {} {}", h.0, hs.0, found[0], found[1], found[2], found[3]).unwrap();
    }
    println!("points: {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
    std::fs::write(format!("{dir}/caves-deep-points.txt"), &out).unwrap();
}

/// One column of the points: the region at it and its band, the planned block at 9 heights, the channel and current,
/// the deep volumes near.
fn point(world: &Arc<World>, x: i32, z: i32, h: &mut H, found: &mut [usize; 4]) {
    let ys = [-60, -53, -48, -40, -32, -24, -18, -12, -10];
    match region::at(world, x, z) {
        Some((s, w)) => {
            h.s(s.ty().name());
            h.q(w);
            found[0] += 1;
        }
        None => h.i(-1),
    }
    match region::biome_band(world, x, z) {
        Some((s, lo, hi)) => {
            h.s(s.ty().name());
            h.i(lo);
            h.i(hi);
        }
        None => h.i(-1),
    }
    for y in ys {
        match deep::block(world, x, y, z) {
            Some((b, _)) => {
                h.s(b);
                found[1] += 1;
            }
            None => h.i(-1),
        }
    }
    match deep::channel(world, x, z) {
        Some((l, c)) => {
            h.i(l);
            h.q(f64::from(c[0]));
            h.q(f64::from(c[1]));
            found[2] += 1;
        }
        None => h.i(-1),
    }
    for y in [-40, -30, -20] {
        match deep::current(world, x, y, z) {
            Some(c) => {
                h.q(f64::from(c[0]));
                h.q(f64::from(c[1]));
            }
            None => h.i(-1),
        }
    }
    let near = deep::sites_near(world, x, z, 40);
    h.i(near.len() as i32);
    for s in &near {
        for v in s.min.iter().chain(s.max.iter()) {
            h.i(*v);
        }
    }
}

/// The deep tier's sense at a column, hashed.
fn sense_hash(world: &Arc<World>, x: i32, z: i32, hs: &mut H, found: &mut [usize; 4]) {
    let mut sense = Sense::default();
    deep::sense(world, x, z, &mut sense);
    hs.i(sense.lakes.len() as i32);
    for (p, r) in &sense.lakes {
        for v in p {
            hs.q(f64::from(*v));
        }
        hs.q(f64::from(*r));
    }
    hs.i(sense.falls.len() as i32);
    for (p, d) in &sense.falls {
        for v in p {
            hs.q(f64::from(*v));
        }
        hs.q(f64::from(*d));
    }
    hs.i(sense.rivers.len() as i32);
    for (p, w, s) in &sense.rivers {
        for v in p {
            hs.q(f64::from(*v));
        }
        hs.q(f64::from(*w));
        hs.q(f64::from(*s));
    }
    found[3] += sense.lakes.len() + sense.falls.len() + sense.rivers.len();
}
