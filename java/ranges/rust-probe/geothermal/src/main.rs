//! The geothermal area's goldens for the Java port (java/ranges/PORTING.md "Parity with Rust"): the Rust map's own
//! answers, written as text for the Java checks in java/ranges/src/headless/java/horizons/ranges/headless/checks/.
//! Floats are written as their bits in hex (f64 16 digits, f32 8), so the Java compares exactly.
//!
//! Commands (SEED first):
//! - `sites SEED CELLS OUT`: every site of the cells listed (lines `site CX CZ` or `lone CX CZ`), whole.
//! - `plans SEED CELLS OUT`: per site, a hash of `geothermal::column` over its square on a made-up ground (the same
//!   formula in Java), so the blocks are checked without the landforms' ground.
//! - `places SEED CELLS OUT`: per site, `at`, `reach`, `edge`, `tree_kept`, `pool_out` on a lattice round it, hashed,
//!   and `vents_near` from beside it.
//! - `columns SEED POINTS OUT`: the map's columns (read as the sites read them: `peaks::without(world.column)`) at
//!   the points listed (`X Z` a line), with what senses.rs makes of each (wetness, sea level...).
//! - `pure OUT`: senses.rs's pure functions (vanilla_temperature, geyser, Geysers).
#[path = "../../../../../ranges/native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{geothermal, senses};
use std::fmt::Write as _;
use std::sync::Arc;

fn f64h(v: f64) -> String {
    format!("{:016x}", v.to_bits())
}

fn f32h(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn fnv(h: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *h ^= u64::from(*b);
        *h = h.wrapping_mul(0x0100_0000_01b3);
    }
}

const FNV0: u64 = 0xcbf2_9ce4_8422_2325;

/// A distance quantised to 1/1024 (PORTING.md: it passes through hypot and the noise's sin and cos, whose last bit
/// may differ between Rust and Java).
fn q(v: f64) -> i64 {
    (v * 1024.0).round() as i64
}

/// The cells listed: (lone, cx, cz).
fn cells(path: &str) -> Vec<(bool, i32, i32)> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            (w[0] == "lone", w[1].parse().unwrap(), w[2].parse().unwrap())
        })
        .collect()
}

fn site_of(world: &Arc<continents::World>, lone: bool, cx: i32, cz: i32) -> Option<geothermal::Site> {
    if lone { geothermal::lone(world, cx, cz) } else { geothermal::site(world, cx, cz) }
}

fn dump_site(o: &mut String, s: &geothermal::Site) {
    writeln!(
        o,
        "at {} {} {} {} {} {} {} {} {} {} {} {} {}",
        s.kind.name().replace(' ', "_"),
        f64h(s.x),
        f64h(s.z),
        f64h(s.r),
        f64h(s.ground),
        s.lone,
        s.mud_shore,
        f64h(s.axis[0]),
        f64h(s.axis[1]),
        f64h(s.stretch),
        f64h(s.fan[0]),
        f64h(s.fan[1]),
        f64h(s.fan[2])
    )
    .unwrap();
    writeln!(o, "kit {}", s.kit.iter().map(|k| k.replace(' ', "_")).collect::<Vec<_>>().join(" ")).unwrap();
    for p in &s.pools {
        writeln!(
            o,
            "pool {} {} {} {} {} {} {:?} {} {} {} {} {}",
            f64h(p.x),
            f64h(p.z),
            f64h(p.r),
            p.depth,
            p.level,
            p.hot,
            p.form,
            p.group,
            p.continuous,
            f64h(p.axis[0]),
            f64h(p.axis[1]),
            f64h(p.stretch)
        )
        .unwrap();
    }
    for (a, b, l) in &s.fissures {
        writeln!(o, "fissure {} {} {} {} {l}", f64h(a[0]), f64h(a[1]), f64h(b[0]), f64h(b[1])).unwrap();
    }
    for v in &s.steam {
        writeln!(o, "steam {} {}", f64h(v[0]), f64h(v[1])).unwrap();
    }
    for (c, r, k) in &s.zones {
        writeln!(o, "zone {} {} {} {k:?}", f64h(c[0]), f64h(c[1]), f64h(*r)).unwrap();
    }
    for (a, b) in &s.channels {
        writeln!(o, "channel {} {} {} {}", f64h(a[0]), f64h(a[1]), f64h(b[0]), f64h(b[1])).unwrap();
    }
    for (c, r, h) in &s.pillars {
        writeln!(o, "pillar {} {} {} {h}", f64h(c[0]), f64h(c[1]), f64h(*r)).unwrap();
    }
    for (c, h, log) in &s.snags {
        writeln!(o, "snag {} {} {h} {log}", f64h(c[0]), f64h(c[1])).unwrap();
    }
    for (c, r) in &s.spots {
        writeln!(o, "spot {} {} {}", f64h(c[0]), f64h(c[1]), f64h(*r)).unwrap();
    }
}

/// The made-up ground for the plans (the Java uses the same): a column's top block, its distance to water, sulfur.
fn ground_at(base: i32, x: i32, z: i32) -> (i32, f32, bool) {
    let k = ((i64::from(x).wrapping_mul(73_856_093)) ^ (i64::from(z).wrapping_mul(19_349_663))) as u64;
    let k = k ^ (k >> 29);
    let h = (k % 9) as i32 - 4;
    let to_water = ((k >> 8) % 40) as f32 + 0.5;
    let sulfur = (k >> 16) & 3 == 0;
    (base + h, to_water, sulfur)
}

fn plan_hash(seed: u64, s: &geothermal::Site) -> (u64, usize) {
    let r = (s.r * 1.4) as i32 + 2;
    let base = s.ground.floor() as i32;
    let (mut h, mut n) = (FNV0, 0usize);
    for z in s.z as i32 - r..=s.z as i32 + r {
        for x in s.x as i32 - r..=s.x as i32 + r {
            let (g, to_water, sulfur) = ground_at(base, x, z);
            let plan = geothermal::column(seed, s, x, z, g, sulfur, to_water);
            fnv(&mut h, &(plan.len() as i32).to_le_bytes());
            for (y, b) in plan {
                fnv(&mut h, &y.to_le_bytes());
                fnv(&mut h, b.as_bytes());
                fnv(&mut h, &[0]);
                n += 1;
            }
        }
    }
    (h, n)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut o = String::new();
    match args[1].as_str() {
        "pure" => {
            for i in -110..=110 {
                let t = i as f32 / 100.0;
                writeln!(o, "vt {} {}", f32h(t), f32h(senses::vanilla_temperature(t))).unwrap();
            }
            for b in [0.0, 3.0] {
                for e in [None, Some(1.0), Some(2.5), Some(7.0)] {
                    let mut now = -1.0;
                    while now < 40.0 {
                        let er = senses::Eruption { began: b, ended: e.map(|v: f64| b + v) };
                        writeln!(o, "geyser {} {} {} {}", f64h(b), e.map_or("none".into(), |v: f64| f64h(b + v)), f64h(now), f32h(senses::geyser(Some(er), now))).unwrap();
                        now += 0.37;
                    }
                }
            }
            // the Rust test's play (tests/senses.rs a_geyser_plays_as_its_block_erupts), each answer
            let v = senses::Hot { x: 1234.6, y: 101.0, z: -567.2, vent: senses::Vent::Geyser, size: 6.0, site: 0, steady: false };
            let sulfur = [1234, 97, -568];
            let state = std::cell::RefCell::new(Some("dormant"));
            let read = |p: [i32; 3]| (p == sulfur).then(|| state.borrow().map(str::to_string)).flatten();
            let mut g = senses::Geysers::default();
            let script: &[(Option<&str>, f64)] = &[
                (Some("dormant"), 10.0),
                (Some("erupting"), 20.0),
                (Some("erupting"), 20.75),
                (Some("erupting"), 21.5),
                (Some("erupting"), 23.0),
                (Some("erupting"), 23.0),
                (Some("dormant"), 24.0),
                (Some("dormant"), 26.0),
                (Some("dormant"), 28.0),
                (Some("dormant"), 38.0),
                (Some("dormant"), 60.0),
                (None, 70.0),
                (Some("erupting"), 80.0),
                (Some("erupting"), 82.0),
                (Some("dormant"), 5.0),
            ];
            for (st, t) in script {
                *state.borrow_mut() = *st;
                writeln!(o, "see {} {} {}", st.unwrap_or("none"), f64h(*t), f32h(g.see(&v, *t, &read))).unwrap();
            }
        }
        cmd => {
            let seed: i64 = args[2].parse().unwrap();
            let world = continents::world(seed);
            let ws = world.seed();
            match cmd {
                "list" => {
                    let r: i32 = args[3].parse().unwrap();
                    for cz in -r..r {
                        for cx in -r..r {
                            if let Some(s) = geothermal::site(&world, cx, cz) {
                                println!("site {cx} {cz} {} {:.0} {:.0} r {:.0} {:?}", s.kind.name(), s.x, s.z, s.r, s.kit);
                            }
                        }
                    }
                    return;
                }
                "sites" => {
                    for (lone, cx, cz) in cells(&args[3]) {
                        writeln!(o, "{} {cx} {cz}", if lone { "lone" } else { "site" }).unwrap();
                        match site_of(&world, lone, cx, cz) {
                            Some(s) => dump_site(&mut o, &s),
                            None => writeln!(o, "none").unwrap(),
                        }
                        writeln!(o, "end").unwrap();
                    }
                }
                "plans" => {
                    for (lone, cx, cz) in cells(&args[3]) {
                        if let Some(s) = site_of(&world, lone, cx, cz) {
                            let (h, n) = plan_hash(ws, &s);
                            writeln!(o, "{} {cx} {cz} {h:016x} {n}", if lone { "lone" } else { "site" }).unwrap();
                        }
                    }
                }
                "plan" => {
                    // one site's blocks, for finding a difference
                    let (lone, cx, cz) = (args[3] == "lone", args[4].parse().unwrap(), args[5].parse().unwrap());
                    let s = site_of(&world, lone, cx, cz).unwrap();
                    let r = (s.r * 1.4) as i32 + 2;
                    let base = s.ground.floor() as i32;
                    for z in s.z as i32 - r..=s.z as i32 + r {
                        for x in s.x as i32 - r..=s.x as i32 + r {
                            let (g, to_water, sulfur) = ground_at(base, x, z);
                            for (y, b) in geothermal::column(ws, &s, x, z, g, sulfur, to_water) {
                                writeln!(o, "{x} {y} {z} {b}").unwrap();
                            }
                        }
                    }
                }
                "places" => {
                    for (lone, cx, cz) in cells(&args[3]) {
                        let Some(s) = site_of(&world, lone, cx, cz) else { continue };
                        let r = (s.r * 1.4) as i32 + 30;
                        let mut h = FNV0;
                        let mut kept = 0;
                        for z in (s.z as i32 - r..=s.z as i32 + r).step_by(3) {
                            for x in (s.x as i32 - r..=s.x as i32 + r).step_by(3) {
                                let (fx, fz) = (f64::from(x), f64::from(z));
                                let at = geothermal::at(&world, x, z).map_or("none", |k| k.name());
                                fnv(&mut h, at.as_bytes());
                                fnv(&mut h, &q(geothermal::reach(ws, &s, fx, fz)).to_le_bytes());
                                fnv(&mut h, &q(geothermal::edge(ws, &s, fx, fz)).to_le_bytes());
                                let t = geothermal::tree_kept(&world, x, z);
                                kept += usize::from(t);
                                fnv(&mut h, &[u8::from(t)]);
                                for p in &s.pools {
                                    fnv(&mut h, &q(geothermal::pool_out(ws, p, fx, fz)).to_le_bytes());
                                }
                            }
                        }
                        writeln!(o, "{} {cx} {cz} {h:016x} {kept}", if lone { "lone" } else { "site" }).unwrap();
                        if lone {
                            continue;
                        }
                        for (dx, reach) in [(200, 1000.0), (0, 600.0)] {
                            for v in senses::vents_near(&world, s.x as i32 + dx, s.z as i32, reach) {
                                // (a steam vent's y is the full column's ground, with the landforms: not compared yet)
                                writeln!(
                                    o,
                                    "vent {dx} {} {} {} {:?} {} {} {}",
                                    f32h(v.x),
                                    f32h(v.y),
                                    f32h(v.z),
                                    v.vent,
                                    f32h(v.size),
                                    v.site,
                                    v.steady
                                )
                                .unwrap();
                            }
                        }
                    }
                }
                "columns" => {
                    let text = std::fs::read_to_string(&args[3]).unwrap();
                    for l in text.lines().filter(|l| !l.trim().is_empty()) {
                        let w: Vec<i32> = l.split_whitespace().map(|v| v.parse().unwrap()).collect();
                        let (x, z) = (w[0], w[1]);
                        let c = continents::peaks::without(|| world.column(x, z));
                        let sl = senses::sea_level(&c);
                        writeln!(
                            o,
                            "{x} {z} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                            f32h(c.ground),
                            f32h(c.water),
                            f32h(c.slope),
                            f32h(c.to_water),
                            f32h(c.to_sea),
                            f32h(c.temperature),
                            f32h(c.humidity),
                            f32h(c.tier),
                            f32h(c.dry[0]),
                            f32h(c.dry[1]),
                            c.isle,
                            f32h(continents::ecology::aridity(&c)),
                            continents::ecology::class(&c),
                            f32h(senses::wetness(&c)),
                            f32h(sl),
                            f32h(senses::vanilla_temperature(sl)),
                            f32h(continents::surface::snow_line(f64::from(c.temperature)) as f32)
                        )
                        .unwrap();
                    }
                }
                _ => panic!("unknown command {cmd}"),
            }
        }
    }
    std::fs::write(args.last().unwrap(), o).unwrap();
}
