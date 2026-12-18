//! Goldens for the Java port of Ranges' small-scale detail (detail.rs and its eight modules). See README.md.
include!(concat!(env!("OUT_DIR"), "/continents_mod.rs"));

use continents::{DRY, World, boulders, detail, glaciers, ops, rivers, scree, shores, species::Cell, summits};
use std::{fmt::Write as _, sync::Arc, time::Instant};

const SEED: i64 = 20261112;

/// The chunks the plan golden covers (corners), by what they hold (found by `scan` and `more`).
pub const CHUNKS: &[(&str, i32, i32)] = &include!("chunks.in");

/// A made-up world for `look`, the same in the Java check: the map's ground solid (its top soil, sand, stone or
/// other by a hash; one column in 150 a shaft open 30 blocks down from it), water in the column's water and the
/// sea under 63, now and then a plant, leaves or a log just over the ground, air above.
pub fn fake(world: &Arc<World>, [x, y, z]: [i32; 3]) -> Cell {
    let c = world.cached_column(x, z);
    let g = c.ground.floor() as i32;
    let h = ops::mix(&[0xDE7A11, x as u64, z as u64]);
    if y <= g {
        if h % 150 == 0 && y > g - 30 {
            return Cell::Air;
        }
        if y == g {
            return match (h >> 8) % 8 {
                0..=4 => Cell::Soil,
                5 => Cell::Sand,
                6 => Cell::Stone,
                _ => Cell::Other,
            };
        }
        return Cell::Stone;
    }
    if c.water > DRY && (y as f32) < c.water {
        return Cell::Water;
    }
    if c.ground < 62.0 && c.to_sea <= 0.0 && y < 63 {
        return Cell::Water;
    }
    if y == g + 1 {
        return match (h >> 16) % 10 {
            0..=2 => Cell::Plant,
            3 => Cell::Leaves,
            _ => Cell::Air,
        };
    }
    if y == g + 2 && (h >> 24) % 25 == 0 {
        return Cell::Log;
    }
    Cell::Air
}

const P: u64 = 0x0100_0000_01b3;

fn fnv_i(mut h: u64, v: i32) -> u64 {
    for b in v.to_le_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(P);
    }
    h
}

fn fnv_s(mut h: u64, s: &str) -> u64 {
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(P);
    }
    h ^= 0xff;
    h.wrapping_mul(P)
}

fn fnv_l(mut h: u64, v: u64) -> u64 {
    for b in v.to_le_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(P);
    }
    h
}

const FNV0: u64 = 0xcbf2_9ce4_8422_2325;

fn plan_hash(plan: &[([i32; 3], &str)]) -> u64 {
    let mut h = FNV0;
    for (p, b) in plan {
        h = fnv_s(fnv_i(fnv_i(fnv_i(h, p[0]), p[1]), p[2]), b);
    }
    h
}

fn plan(world: &Arc<World>, x0: i32, z0: i32) -> Vec<([i32; 3], &'static str)> {
    let w = world.clone();
    let mut look = move |p: [i32; 3]| fake(&w, p);
    detail::plan(world, x0, z0, &mut look)
}

/// The module grids: a hash of each module's own functions over its area.
fn grids(world: &Arc<World>, out: &mut String) {
    let ch = |name: &str| CHUNKS.iter().find(|c| c.0 == name).map(|c| (c.1, c.2)).unwrap();
    // glaciers: ice and valley over 64x64 about the glacier's chunk, every 2 blocks; in_lake
    let (gx, gz) = ch("glacier");
    let mut h = FNV0;
    for z in (gz - 24..gz + 40).step_by(2) {
        for x in (gx - 24..gx + 40).step_by(2) {
            let (t, v) = glaciers::ice(world, x, z);
            // (quantised: through perlin's sin and cos)
            let q = |v: f64| (v * 1024.0).round() as i32;
            h = fnv_i(fnv_i(fnv_i(h, q(t)), i32::from(v)), q(glaciers::valley(world, x, z)));
        }
    }
    writeln!(out, "glaciers.ice {h:016x}").unwrap();
    let (gx, gz) = ch("lake");
    let mut h = FNV0;
    let lakes = glaciers::lakes_near(world, gx - 32, gz - 32, gx + 48, gz + 48);
    for l in &lakes {
        h = fnv_i(fnv_l(fnv_l(fnv_l(fnv_l(h, l.x.to_bits()), l.z.to_bits()), l.r.to_bits()), 0), l.level);
    }
    for z in gz - 16..gz + 32 {
        for x in gx - 16..gx + 32 {
            h = fnv_i(h, i32::from(glaciers::in_lake(world, x, z)));
        }
    }
    writeln!(out, "glaciers.lakes {} {h:016x}", lakes.len()).unwrap();
    // summits: height and top
    let (sx, sz) = ch("summit");
    let mut h = FNV0;
    for z in sz - 24..sz + 40 {
        for x in sx - 24..sx + 40 {
            let c = world.cached_column(x, z);
            h = fnv_l(fnv_l(h, summits::height(world, x, z).to_bits()), summits::top(world, x, z, &c).to_bits());
        }
    }
    writeln!(out, "summits.height {h:016x}").unwrap();
    // scree: the cones in 256x256 about the scree chunk
    let (cx, cz) = ch("scree");
    let cones = scree::cones_in(world, cx - 128, cz - 128, cx + 128, cz + 128);
    let mut h = FNV0;
    for c in &cones {
        for v in [c.0, c.1, c.2, c.3, c.4, c.5] {
            h = fnv_l(h, v.to_bits());
        }
    }
    writeln!(out, "scree.cones {} {h:016x}", cones.len()).unwrap();
    // rivers: site over 96x96 about the river chunk; the jams in 5x5 cells
    let (rx, rz) = ch("river");
    let mut h = FNV0;
    let mut n = 0;
    for z in rz - 40..rz + 56 {
        for x in rx - 40..rx + 56 {
            let s = rivers::site(world, x, z);
            n += usize::from(s.is_some());
            h = fnv_s(h, s.unwrap_or("-"));
        }
    }
    writeln!(out, "rivers.site {n} {h:016x}").unwrap();
    let (jx, jz) = ch("jam");
    let jams = rivers::jams_in(world, jx.div_euclid(96) - 2, jz.div_euclid(96) - 2, jx.div_euclid(96) + 3, jz.div_euclid(96) + 3);
    let mut h = FNV0;
    for (x, z) in &jams {
        h = fnv_i(fnv_i(h, *x), *z);
    }
    writeln!(out, "rivers.jams {} {h:016x}", jams.len()).unwrap();
    // shores: palms over 200x200 on the warm coast (coasts.rs's square), their blocks; pools and rocks in cells
    let (px, pz) = ch("palm");
    let mut h = FNV0;
    let mut n = 0;
    for z in pz - 100..pz + 100 {
        for x in px - 100..px + 100 {
            if let Some((fx, fz)) = shores::palm_foot(world, x, z)
                && (fx, fz) == (x, z)
                && let Some(v) = shores::palm(world, x, z)
            {
                n += 1;
                for (p, b) in v {
                    h = fnv_s(fnv_i(fnv_i(fnv_i(h, p[0]), p[1]), p[2]), b);
                }
            }
        }
    }
    writeln!(out, "shores.palm {n} {h:016x}").unwrap();
    for (name, cell, f) in [("pool", shores::POOL.0, 0), ("stack", shores::ROCKS.0, 1), ("iceberg", shores::ROCKS.0, 1)] {
        let (x, z) = ch(name);
        let (i0, j0) = (x.div_euclid(cell) - 6, z.div_euclid(cell) - 6);
        let mut h = FNV0;
        let mut n = 0;
        for j in j0..j0 + 13 {
            for i in i0..i0 + 13 {
                if f == 0 {
                    if let Some((a, b, c, d, e, g, k)) = shores::pool_at(world, i, j) {
                        n += 1;
                        h = fnv_i(fnv_l(fnv_l(fnv_l(fnv_i(fnv_i(fnv_i(h, a), b), c), d.to_bits()), e.to_bits()), g.to_bits()), k);
                    }
                } else if let Some((a, b, kind, d, e, g, k)) = shores::rock_at(world, i, j) {
                    n += 1;
                    h = fnv_i(fnv_l(fnv_l(fnv_l(fnv_s(fnv_i(fnv_i(h, a), b), &format!("{kind:?}")), d.to_bits()), e.to_bits()), g.to_bits()), k);
                }
            }
        }
        writeln!(out, "shores.{name} {n} {h:016x}").unwrap();
    }
    // boulders: those reaching into 128x128 about the boulder chunk, and their spans and blocks over it
    let (bx, bz) = ch("boulders");
    let bs = boulders::near(world, bx - 56, bz - 56, bx + 71, bz + 71);
    let mut h = FNV0;
    for b in &bs {
        for v in [b.x, b.z, b.base, b.cy, b.r[0], b.r[1], b.r[2], b.dir[0], b.dir[1], b.moss] {
            h = fnv_l(h, v.to_bits());
        }
        h = fnv_s(fnv_s(fnv_l(fnv_i(h, i32::from(b.erratic)), b.seed), b.rock), b.weathered);
    }
    for z in bz - 56..bz + 72 {
        for x in bx - 56..bx + 72 {
            let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            for b in &bs {
                if let Some((lo, hi)) = b.span(fx, fz) {
                    // (quantised: through perlin's sin and cos)
                    h = fnv_i(fnv_i(h, (lo * 1024.0).round() as i32), (hi * 1024.0).round() as i32);
                    h = fnv_s(h, b.block(x, hi as i32, z, true));
                    h = fnv_i(h, i32::from(b.carpet(x, z)));
                }
            }
        }
    }
    writeln!(out, "boulders.near {} {h:016x}", bs.len()).unwrap();
}

fn golden(dir: &str) {
    let world = continents::world(SEED);
    let mut out = String::new();
    writeln!(out, "# detail::plan with the probe's made-up look, seed {SEED}, landforms on: name x0 z0 blocks fnv").unwrap();
    for &(name, x0, z0) in CHUNKS {
        let t = Instant::now();
        let p = plan(&world, x0, z0);
        writeln!(out, "{name} {x0} {z0} {} {:016x}", p.len(), plan_hash(&p)).unwrap();
        eprintln!("{name} {x0} {z0}: {} blocks, {:.1} ms", p.len(), t.elapsed().as_secs_f64() * 1e3);
    }
    std::fs::write(format!("{dir}/detail-plan.txt"), out).unwrap();
    let mut out = String::new();
    writeln!(out, "# the detail modules' own functions over their areas, seed {SEED}").unwrap();
    grids(&world, &mut out);
    print!("{out}");
    std::fs::write(format!("{dir}/detail-grids.txt"), out).unwrap();
}

/// What a chunk holds, by its plan's blocks and the modules' own tests, for picking the golden's chunks.
fn scan(x0: i32, z0: i32, x1: i32, z1: i32, step: i32) {
    let world = continents::world(SEED);
    let mut seen: std::collections::BTreeMap<&str, Vec<(i32, i32, usize)>> = Default::default();
    for cz in (z0..z1).step_by(step as usize) {
        for cx in (x0..x1).step_by(step as usize) {
            let (cx, cz) = (cx & !15, cz & !15);
            let p = plan(&world, cx, cz);
            if p.is_empty() {
                continue;
            }
            let has = |n: &str| p.iter().any(|(_, b)| b.contains(n));
            let mut tags = Vec::new();
            if has("packed_ice") {
                tags.push(if glaciers::valley(&world, cx + 8, cz + 8) > 0.0 { "glacier" } else { "cirque" });
            }
            if has("clay") {
                tags.push("lake");
            }
            if summits::height(&world, cx + 8, cz + 8) > 0.0 {
                tags.push("summit");
            }
            if !scree::cones_in(&world, cx - 8, cz - 8, cx + 24, cz + 24).is_empty() {
                tags.push("scree");
            }
            if has("podzol") || has("rooted_dirt") {
                tags.push("forest");
            }
            if (0..16).any(|k| rivers::site(&world, cx + k, cz + k).is_some_and(|s| s == "bar" || s == "riffle")) {
                tags.push("river");
            }
            if (0..16).any(|k| rivers::site(&world, cx + k, cz + k) == Some("ice")) {
                tags.push("rivice");
            }
            if !rivers::jams_in(&world, cx.div_euclid(96), cz.div_euclid(96), cx.div_euclid(96) + 1, cz.div_euclid(96) + 1)
                .into_iter()
                .filter(|(x, z)| (cx..cx + 16).contains(x) && (cz..cz + 16).contains(z))
                .collect::<Vec<_>>()
                .is_empty()
            {
                tags.push("jam");
            }
            if has("jungle_log") {
                tags.push("palm");
            }
            if has("minecraft:ice") && !has("packed") {
                tags.push("seaice");
            }
            if has("sea_pickle") || has("coral_block") {
                tags.push("reef");
            }
            if has("kelp_plant") {
                tags.push("kelp");
            }
            if has("dry_grass") {
                tags.push("dune");
            }
            if has("minecraft:water") && has("minecraft:sand") || has("seagrass") {
                tags.push("pool");
            }
            if has("tuff") && p.iter().any(|(q, _)| q[1] > 70) && p.iter().filter(|(q, _)| q[1] < 62).count() > 4 {
                tags.push("rock");
            }
            if has("blue_ice") && p.iter().any(|(q, _)| q[1] < 62) {
                tags.push("iceberg");
            }
            if !boulders::near(&world, cx, cz, cx + 15, cz + 15).is_empty() {
                tags.push(if boulders::near(&world, cx, cz, cx + 15, cz + 15).iter().any(|b| b.erratic) { "erratic" } else { "boulders" });
            }
            for t in tags {
                seen.entry(t).or_default().push((cx, cz, p.len()));
            }
        }
    }
    for (t, v) in &seen {
        let list: Vec<String> = v.iter().take(6).map(|(x, z, n)| format!("{x},{z}:{n}")).collect();
        println!("{t} ({}): {}", v.len(), list.join(" "));
    }
}

fn dump(x0: i32, z0: i32, file: &str) {
    let world = continents::world(std::env::var("RANGES_PROBE_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(SEED));
    let p = plan(&world, x0, z0);
    let mut s = String::new();
    for (q, b) in &p {
        writeln!(s, "{} {} {} {b}", q[0], q[1], q[2]).unwrap();
    }
    std::fs::write(file, s).unwrap();
    println!("{} blocks", p.len());
}

fn time(rounds: usize) {
    let world = continents::world(SEED);
    // (warm: the tiles built and the caches as they run in a world)
    for &(_, x0, z0) in CHUNKS {
        plan(&world, x0, z0);
    }
    let t = Instant::now();
    let mut n = 0;
    for r in 0..rounds {
        for &(_, x0, z0) in CHUNKS {
            // (a fresh chunk each round: the caches warm, the columns new)
            n += plan(&world, x0 + 16 * 40 * (r as i32 + 1), z0).len();
        }
    }
    let ms = t.elapsed().as_secs_f64() * 1e3 / (rounds * CHUNKS.len()) as f64;
    println!("{:.3} ms a chunk over {} chunks ({n} blocks)", ms, rounds * CHUNKS.len());
}

/// Lakes and log jams in a square (their middles), for picking chunks.
fn find(x0: i32, z0: i32, x1: i32, z1: i32) {
    let world = continents::world(SEED);
    let lakes = glaciers::lakes_near(&world, x0, z0, x1, z1);
    for l in lakes.iter().take(8) {
        println!("lake {:.1} {:.1} r {:.1} level {}", l.x, l.z, l.r, l.level);
    }
    println!("{} lakes", lakes.len());
    let jams = rivers::jams_in(&world, x0.div_euclid(96), z0.div_euclid(96), x1.div_euclid(96), z1.div_euclid(96));
    for j in jams.iter().take(8) {
        println!("jam {} {}", j.0, j.1);
    }
    println!("{} jams", jams.len());
    let mut palms = 0;
    for z in (z0..z1).step_by(2) {
        for x in (x0..x1).step_by(2) {
            if shores::palm_foot(&world, x, z) == Some((x, z)) && shores::palm(&world, x, z).is_some() {
                palms += 1;
                if palms <= 4 {
                    println!("palm {x} {z}");
                }
            }
        }
    }
    println!("{palms} palms (even feet)");
    let mut kinds: std::collections::BTreeMap<String, Vec<(i32, i32)>> = Default::default();
    for j in z0.div_euclid(36)..z1.div_euclid(36) {
        for i in x0.div_euclid(36)..x1.div_euclid(36) {
            if let Some((x, z, k, ..)) = shores::rock_at(&world, i, j) {
                kinds.entry(format!("{k:?}")).or_default().push((x, z));
            }
        }
    }
    for (k, v) in kinds {
        println!("rock {k} {}: {:?}", v.len(), &v[..v.len().min(4)]);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<i32>().unwrap();
    match a.first().map(String::as_str) {
        Some("golden") => golden(&a[1]),
        Some("scan") => scan(n(1), n(2), n(3), n(4), n(5)),
        Some("dump") => dump(n(1), n(2), &a[3]),
        Some("ice") => {
            let world = continents::world(SEED);
            let (gx, gz) = (n(1), n(2));
            for z in (gz - 24..gz + 40).step_by(2) {
                for x in (gx - 24..gx + 40).step_by(2) {
                    let (t, v) = glaciers::ice(&world, x, z);
                    println!("{x} {z} {:016x} {} {:016x}", t.to_bits(), u8::from(v), glaciers::valley(&world, x, z).to_bits());
                }
            }
        }
        Some("more") => {
            // cave entrances, geothermal chunks and dune grass's columns in a square, for picking chunks
            use continents::{caves, ecology, geothermal, surface};
            let world = continents::world(SEED);
            let (x0, z0, x1, z1) = (n(1), n(2), n(3), n(4));
            let (mut caves_n, mut geo_n, mut dune_n) = (0, 0, 0);
            for z in (z0..z1).step_by(4) {
                for x in (x0..x1).step_by(4) {
                    if caves_n < 4 && caves::upper::entrance(&world, x, z) {
                        caves_n += 1;
                        println!("entrance {x} {z}");
                    }
                    if geo_n < 4 && x % 16 == 0 && z % 16 == 0 && detail::geo_near(&world, x, z) && geothermal::at(&world, x + 8, z + 8).is_some() {
                        geo_n += 1;
                        println!("geothermal {x} {z}");
                    }
                    let c = world.cached_column(x, z);
                    if dune_n < 4 && c.water <= DRY && !c.isle && c.to_sea <= 40.0 && (63.0..76.0).contains(&c.ground)
                        && (1..=3).contains(&ecology::class(&c)) && !ecology::arid(&c)
                        && surface::land_cover(&world, x, z) == 4.0 && !surface::touches_sea(&world, x, z)
                    {
                        dune_n += 1;
                        println!("dune {x} {z}");
                    }
                }
            }
        }
        Some("cones") => {
            // the scree cones in a square, their fields' bits (for bisecting the grid's scree.cones)
            let world = continents::world(SEED);
            for c in scree::cones_in(&world, n(1), n(2), n(3), n(4)) {
                let v: Vec<String> = [c.0, c.1, c.2, c.3, c.4, c.5].iter().map(|v| format!("{:016x}", v.to_bits())).collect();
                println!("{}", v.join(" "));
            }
        }
        Some("sweep") => {
            // every STEP blocks a chunk's plan: its block count and hash, as the golden's lines (to sweep the Java over);
            // RANGES_PROBE_SEED sweeps another seed's world
            let seed = std::env::var("RANGES_PROBE_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(SEED);
            let world = continents::world(seed);
            for cz in (n(2)..n(4)).step_by(n(5) as usize) {
                for cx in (n(1)..n(3)).step_by(n(5) as usize) {
                    let (cx, cz) = (cx & !15, cz & !15);
                    let p = plan(&world, cx, cz);
                    println!("{cx} {cz} {} {:016x}", p.len(), plan_hash(&p));
                }
            }
        }
        Some("find") => find(n(1), n(2), n(3), n(4)),
        Some("time") => time(n(1) as usize),
        _ => eprintln!("usage: golden DIR | scan X0 Z0 X1 Z1 STEP | sweep X0 Z0 X1 Z1 STEP | more X0 Z0 X1 Z1 | cones X0 Z0 X1 Z1 | find X0 Z0 X1 Z1 | dump X0 Z0 FILE | time ROUNDS"),
    }
}
