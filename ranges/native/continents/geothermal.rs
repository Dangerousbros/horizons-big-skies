//! Geothermal areas (docs/features-geothermal.md): rare, large patches of hot ground (radius 120 to 200), about one in
//! 20 to 25 km² where the land suits it, each put together from a kit of sub-features so no two look alike, built in
//! vanilla blocks by a decoration feature (ranges:ground/geothermal; terrain.rs `geothermal_plan`). By the climate:
//! - Yellowstone (temperate and warm): white sinter ground; 1 to 4 geysers, and some of: a prismatic spring with its
//!   runoff fanning down the slope, travertine terraces, magma-floored hot springs, mud pots, a fumarole field of steam
//!   vents on sulfur-yellow ground, hot pools;
//! - Iceland (frozen and cold): a lava field of basalt lifting and falling, its edge broken into outcrops, moss and
//!   gravel, dead snags about it; 1 to 3 geysers, and some of: moss blankets, black-sand flats, hot springs, a steam
//!   field, lava fissures, hot pools;
//! - Dead Sea (arid): a white salt flat, and some of: a salt lake with crust shelves, salt pillars, a dark mud shore,
//!   cracked polygon crust, brine pools.
//! Lone magma-floored hot springs lie between the areas in the temperate and cold country.
//!
//! A geyser is the game's own: potent sulfur with water over it and magma (erupting now and then) or lava (all the
//! time) under it (`PotentSulfurBlock.validBlockState`; block tags causes_periodic_geyser_eruptions and
//! causes_continuous_geyser_eruptions).
//! Vanilla's own surface lava is gone from a Continents world (terrain.rs `vanilla_fluid_allowed`): these fissures
//! (and the ruined portals') are the only lava under the sky.

use super::{DRY, World, ecology, ops};
use std::sync::Arc;

/// One site a cell of this many blocks, at most, kept a margin in from its edges.
pub const CELL: i32 = 2048;
const MARGIN: i32 = 280;
/// The share of cells that try for a site (the land must suit it too).
const KEEP: f64 = 0.85;
/// One lone hot spring a cell of this many blocks, at most.
pub const LONE_CELL: i32 = 640;
const LONE_KEEP: f64 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Iceland,
    Yellowstone,
    DeadSea,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Iceland => "iceland",
            Kind::Yellowstone => "yellowstone",
            Kind::DeadSea => "dead sea",
        }
    }
}

/// What a pool is, for its depth and colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A hot pool (bubbling over magma in its middle if hot) or a brine pool.
    Plain,
    /// Yellowstone's big spring: deep blue in the middle, a shallow light shelf about it, coloured runoff beyond.
    Prismatic,
    /// A travertine terrace's lobe: a block of water on calcite; a shelf's lobes run together into a scalloped edge.
    Terrace,
    /// A geyser: a basin on a sinter cone, the vent in its middle (lava or magma, potent sulfur, water).
    Geyser,
    /// A hot spring floored with magma: bubble columns all through it.
    Magma,
    /// A mud pot: mud, and a bubbling eye in its middle.
    MudPot,
    /// The Dead Sea's salt lake.
    Lake,
}

/// A pool: its middle, radius, depth and water level (absolute y of its top water block).
#[derive(Clone, Copy, Debug)]
pub struct Pool {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub depth: i32,
    pub level: i32,
    /// Hot: magma under its middle and bubbling water over it.
    pub hot: bool,
    pub form: Form,
    /// Pools of a group at the same level may run together (a terrace shelf's lobes); all others stay apart.
    pub group: u32,
    /// A geyser with lava under it: it erupts all the time (magma: now and then).
    pub continuous: bool,
}

/// A stretch of ground of its own in a patch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// Steam vents on sulfur-yellow ground (Iceland: tuff and sulfur).
    Fumaroles,
    /// Moss over the lava field.
    Moss,
    /// Black sand (black concrete powder and gravel).
    BlackSand,
    /// Salt crust cracked into polygons, the cracks raised ridges.
    Crust,
}

#[derive(Clone, Debug)]
pub struct Site {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub kind: Kind,
    /// The map's ground at the middle.
    pub ground: f64,
    /// A lone hot spring between the areas.
    pub lone: bool,
    pub pools: Vec<Pool>,
    /// Iceland's fissures: from, to, the lava's level.
    pub fissures: Vec<([f64; 2], [f64; 2], i32)>,
    /// Steam vents (a lit signal campfire buried under the ground's top block).
    pub steam: Vec<[f64; 2]>,
    /// The way the ground falls at the prismatic spring, and how strongly (0.3 to 1): its runoff fans that way.
    pub fan: [f64; 3],
    pub zones: Vec<([f64; 2], f64, Zone)>,
    /// Runoff channels from the geysers down the slope: coloured mats along the ground.
    pub channels: Vec<([f64; 2], [f64; 2])>,
    /// Salt pillars: middle, radius, height over the ground (or the lake's water).
    pub pillars: Vec<([f64; 2], f64, i32)>,
    /// Dead snags about an Iceland patch: where, height, log.
    pub snags: Vec<([f64; 2], i32, &'static str)>,
    /// A dark mud shore about the salt lake.
    pub mud_shore: bool,
    /// The sub-features' footprints (middle, radius): Yellowstone's sinter spreads from them.
    pub spots: Vec<([f64; 2], f64)>,
    /// The sub-features it was built from, for the measures.
    pub kit: Vec<&'static str>,
}

fn unit(seed: u64, a: i64, b: i64, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0x6E07_4E2A, a as u64, b as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Whether pool p keeps clear of the others: 3.2 blocks between their edges (room for both rims), 6 by the lake,
/// unless they are a group's at one level.
fn clear(pools: &[Pool], p: &Pool) -> bool {
    pools.iter().all(|q| {
        let gap = if q.form == Form::Lake || p.form == Form::Lake { 6.0 } else { 3.2 };
        (q.group == p.group && q.level == p.level) || (q.x - p.x).hypot(q.z - p.z) > q.r + p.r + gap
    })
}

/// How many spots a cell tries for its site.
const TRIES: u64 = 20;

/// Whether a patch of radius r suits the land about x z: dry land off the sea, the middle off the streams and fairly
/// level, and no ground about it far over or under the middle's.
fn suits(world: &Arc<World>, x: f64, z: f64, r: f64) -> bool {
    let c = world.column(x as i32, z as i32);
    let g = f64::from(c.ground);
    if c.water > DRY || !(66.0..200.0).contains(&g) || c.slope > 0.25 || f64::from(c.to_water) < 16.0 || f64::from(c.to_sea) < r + 30.0 {
        return false;
    }
    (0..16).all(|k| {
        let ang = f64::from(k) * std::f64::consts::TAU / 16.0;
        [0.4, 0.7, 0.95].iter().all(|f| {
            let q = world.column((x + r * f * ang.cos()) as i32, (z + r * f * ang.sin()) as i32);
            q.water <= DRY || f64::from(q.to_sea) > 8.0 && (f64::from(q.ground) - g).abs() < 0.12 * r * f + 6.0
        })
    })
}

thread_local! {
    static SITES: std::cell::RefCell<(u64, std::collections::HashMap<(i32, i32, bool), Option<Site>>)> =
        std::cell::RefCell::new((0, std::collections::HashMap::new()));
}

fn cached(world: &Arc<World>, key: (i32, i32, bool), make: impl FnOnce() -> Option<Site>) -> Option<Site> {
    if let Some(s) = SITES.with_borrow(|(seed, m)| if *seed == world.seed { m.get(&key).cloned() } else { None }) {
        return s;
    }
    let s = make();
    SITES.with_borrow_mut(|(seed, m)| {
        if *seed != world.seed || m.len() > 8192 {
            *seed = world.seed;
            m.clear();
        }
        m.insert(key, s.clone());
    });
    s
}

/// The site of cell (cx, cz), if it has one.
pub fn site(world: &Arc<World>, cx: i32, cz: i32) -> Option<Site> {
    cached(world, (cx, cz, false), || site_inner(world, cx, cz))
}

/// The lone hot spring of lone cell (cx, cz), if it has one.
pub fn lone(world: &Arc<World>, cx: i32, cz: i32) -> Option<Site> {
    cached(world, (cx, cz, true), || lone_inner(world, cx, cz))
}

fn kind_of(c: &super::Column) -> Kind {
    if ecology::arid(c) {
        Kind::DeadSea
    } else if ecology::class(c) <= 1 {
        Kind::Iceland
    } else {
        Kind::Yellowstone
    }
}

fn empty(x: f64, z: f64, r: f64, kind: Kind, ground: f64, lone: bool) -> Site {
    Site {
        x,
        z,
        r,
        kind,
        ground,
        lone,
        pools: Vec::new(),
        fissures: Vec::new(),
        steam: Vec::new(),
        fan: [1.0, 0.0, 0.3],
        zones: Vec::new(),
        channels: Vec::new(),
        pillars: Vec::new(),
        snags: Vec::new(),
        mud_shore: false,
        spots: Vec::new(),
        kit: Vec::new(),
    }
}

fn lone_inner(world: &Arc<World>, cx: i32, cz: i32) -> Option<Site> {
    let seed = world.seed;
    let (a, b) = (i64::from(cx), i64::from(cz));
    if unit(seed, a, b, 90_001) >= LONE_KEEP {
        return None;
    }
    let span = f64::from(LONE_CELL - 200);
    let x = f64::from(cx * LONE_CELL + 100) + span * unit(seed, a, b, 90_002);
    let z = f64::from(cz * LONE_CELL + 100) + span * unit(seed, a, b, 90_003);
    let c = world.column(x as i32, z as i32);
    let g = f64::from(c.ground);
    if c.water > DRY || c.slope > 0.3 || f64::from(c.to_water) < 10.0 || f64::from(c.to_sea) < 40.0 || !(64.0..220.0).contains(&g) {
        return None;
    }
    let kind = kind_of(&c);
    if kind == Kind::DeadSea {
        return None;
    }
    let level = |dx: f64, dz: f64| f64::from(world.column((x + dx) as i32, (z + dz) as i32).ground);
    if (0..8).any(|k| {
        let ang = f64::from(k) * std::f64::consts::TAU / 8.0;
        (level(7.0 * ang.cos(), 7.0 * ang.sin()) - g).abs() > 2.5
    }) {
        return None;
    }
    // (away from the big areas)
    let (bx, bz) = ((x as i32).div_euclid(CELL), (z as i32).div_euclid(CELL));
    for dz in -1..=1 {
        for dx in -1..=1 {
            if let Some(s) = site(world, bx + dx, bz + dz)
                && (s.x - x).hypot(s.z - z) < s.r * 1.4 + 60.0
            {
                return None;
            }
        }
    }
    let mut s = empty(x, z, 11.0, kind, g, true);
    let pr = 2.0 + 1.5 * unit(seed, a, b, 90_004);
    let depth = 1 + (unit(seed, a, b, 90_005) * 2.0) as i32;
    s.pools.push(Pool { x, z, r: pr, depth, level: c.ground.floor() as i32 - 1, hot: true, form: Form::Magma, group: 0, continuous: false });
    s.kit.push("lone hot spring");
    Some(s)
}

fn site_inner(world: &Arc<World>, cx: i32, cz: i32) -> Option<Site> {
    let seed = world.seed;
    let (a, b) = (i64::from(cx), i64::from(cz));
    if unit(seed, a, b, 1) >= KEEP {
        return None;
    }
    let span = f64::from(CELL - 2 * MARGIN);
    let r = 120.0 + 80.0 * unit(seed, a, b, 4);
    // (up to TRIES spots in the cell, the first that suits)
    let mut found = None;
    for t in 0..TRIES {
        let x = f64::from(cx * CELL + MARGIN) + span * unit(seed, a, b, 2 + 16 * t);
        let z = f64::from(cz * CELL + MARGIN) + span * unit(seed, a, b, 3 + 16 * t);
        if suits(world, x, z, r) {
            found = Some((x, z));
            break;
        }
    }
    let (x, z) = found?;
    let c = world.column(x as i32, z as i32);
    let mut s = empty(x, z, r, kind_of(&c), f64::from(c.ground), false);
    build(world, &mut s, a, b);
    Some(s)
}

/// Puts a site's sub-features together: what every patch of its kind has, then others from its kit in an order of
/// the site's own until it has 3 to 6 (each only where it fits: a terrace needs a slope, a lake level ground).
fn build(world: &Arc<World>, s: &mut Site, a: i64, b: i64) {
    let seed = world.seed;
    let (x, z, r) = (s.x, s.z, s.r);
    let u = |salt: u64| unit(seed, a, b, salt);
    let level_at = |px: f64, pz: f64| world.column(px as i32, pz as i32).ground.floor() as i32 - 1;
    // the way the ground falls about a point (over 16 blocks) and by how much; a random way on the level
    let grad = |px: f64, pz: f64| -> ([f64; 2], f64) {
        let h = |dx: f64, dz: f64| f64::from(world.column((px + dx) as i32, (pz + dz) as i32).ground);
        let (gx, gz) = (h(8.0, 0.0) - h(-8.0, 0.0), h(0.0, 8.0) - h(0.0, -8.0));
        let len = gx.hypot(gz);
        if len < 0.3 {
            let a0 = std::f64::consts::TAU * unit(seed, a, b, 8 + (px as i64 & 63) as u64);
            ([a0.cos(), a0.sin()], len)
        } else {
            ([-gx / len, -gz / len], len)
        }
    };
    let inside = |p: [f64; 2], pr: f64| dist(p, [x, z]) + pr < r * 0.75;
    // dry ground, off the map's streams and ponds
    let dry = |p: [f64; 2], pr: f64| {
        let c = world.column(p[0] as i32, p[1] as i32);
        c.water <= DRY && f64::from(c.to_water) >= pr + 6.0
    };
    // a spot for a sub-feature of footprint fr, clear of the others' footprints
    let mut spots: Vec<([f64; 2], f64)> = Vec::new();
    let mut salt = 10_000u64;
    let mut spot = |fr: f64, spots: &mut Vec<([f64; 2], f64)>| -> Option<[f64; 2]> {
        for _ in 0..40 {
            salt += 3;
            let ang = std::f64::consts::TAU * u(salt);
            let d = r * 0.68 * u(salt + 1).sqrt();
            let p = [x + d * ang.cos(), z + d * ang.sin()];
            if inside(p, fr * 0.5) && spots.iter().all(|(q, qr)| dist(p, *q) > fr + qr) && dry(p, fr * 0.3) {
                spots.push((p, fr));
                return Some(p);
            }
        }
        None
    };
    let add = |pools: &mut Vec<Pool>, group: &mut u32, mut p: Pool| -> bool {
        p.group = *group;
        if inside([p.x, p.z], p.r) && dry([p.x, p.z], p.r) && clear(pools, &p) {
            pools.push(p);
            *group += 1;
            true
        } else {
            false
        }
    };
    let pool = |x: f64, z: f64, r: f64, depth: i32, level: i32, hot: bool, form: Form| Pool {
        x,
        z,
        r,
        depth,
        level,
        hot,
        form,
        group: 0,
        continuous: false,
    };
    // a point for a stretch of ground
    let zone_at = |salt: u64| {
        let ang = std::f64::consts::TAU * u(salt);
        let d = r * 0.6 * u(salt + 1).sqrt();
        [x + d * ang.cos(), z + d * ang.sin()]
    };
    let (must, options): (&[&'static str], &[&'static str]) = match s.kind {
        Kind::Yellowstone => (&["geysers"], &["prismatic spring", "terraces", "hot springs", "mud pots", "fumaroles", "hot pools"]),
        Kind::Iceland => (&["lava field", "geysers"], &["moss blankets", "black sand", "hot springs", "steam field", "fissures", "hot pools"]),
        Kind::DeadSea => (&["salt flat"], &["salt lake", "salt pillars", "mud shore", "polygon crust", "brine pools"]),
    };
    let mut rest: Vec<&'static str> = options.to_vec();
    for i in (1..rest.len()).rev() {
        let j = (u(50 + i as u64) * (i + 1) as f64) as usize;
        rest.swap(i, j);
    }
    // (the ones picked, the big things first while there is room; the rest after them, in case some do not fit)
    let want = 3 + (u(49) * 4.0) as usize;
    let picked = want.saturating_sub(must.len()).min(rest.len());
    let mut chosen: Vec<&'static str> = rest[..picked].to_vec();
    chosen.sort_by_key(|k| match *k {
        "salt lake" | "prismatic spring" | "terraces" => 0,
        _ => 1,
    });
    let mut queue: Vec<&'static str> = must.to_vec();
    queue.extend(chosen);
    queue.extend(&rest[picked..]);
    let mut pools: Vec<Pool> = Vec::new();
    let mut group = 0u32;
    let mut kit: Vec<&'static str> = Vec::new();
    for name in queue {
        if kit.len() >= want && !must.contains(&name) {
            break;
        }
        if kit.contains(&name) {
            continue;
        }
        let placed = match name {
            "salt flat" | "lava field" => true,
            "salt lake" | "mud shore" => {
                if !pools.iter().any(|p| p.form == Form::Lake) {
                    // the lake about the middle, as large as the ground about it is level (within 4 blocks)
                    for t in 0..6u64 {
                        let c = if t == 0 { [x, z] } else { zone_at(9900 + 2 * t) };
                        let g0 = f64::from(world.column(c[0] as i32, c[1] as i32).ground);
                        let mut lr = r * (0.2 + 0.1 * u(60 + t)) * if t == 0 { 1.0 } else { 0.7 };
                        let level_ring = |lr: f64| {
                            (0..16).all(|k| {
                                let ang = f64::from(k) * std::f64::consts::TAU / 16.0;
                                [0.6, 1.0, 1.35].iter().all(|f| {
                                    let q = world.column((c[0] + lr * f * ang.cos()) as i32, (c[1] + lr * f * ang.sin()) as i32);
                                    (f64::from(q.ground) - g0).abs() <= 4.0 && q.water <= DRY
                                })
                            })
                        };
                        while lr > 10.0 && !level_ring(lr) {
                            lr *= 0.85;
                        }
                        if lr > 10.0 && inside(c, lr * 1.3) && spots.iter().all(|(q, qr)| dist(c, *q) > lr * 1.4 + qr) {
                            spots.push((c, lr * 1.4));
                            pools.push(Pool { group, ..pool(c[0], c[1], lr, 3, g0.floor() as i32 - 1, false, Form::Lake) });
                            group += 1;
                            break;
                        }
                    }
                }
                let lake = pools.iter().any(|p| p.form == Form::Lake);
                if name == "mud shore" && lake {
                    s.mud_shore = true;
                    if !kit.contains(&"salt lake") {
                        kit.push("salt lake");
                    }
                }
                lake
            }
            "prismatic spring" | "terraces" => {
                if !pools.iter().any(|p| p.form == Form::Prismatic) {
                    let sr = 6.0 + 3.0 * u(20);
                    if let Some(p) = spot(sr * 3.0, &mut spots) {
                        let (dir, len) = grad(p[0], p[1]);
                        s.fan = [dir[0], dir[1], (len / 3.0).clamp(0.3, 1.0)];
                        if add(&mut pools, &mut group, pool(p[0], p[1], sr, 3, level_at(p[0], p[1]), false, Form::Prismatic))
                            && name == "terraces"
                        {
                            kit.push("prismatic spring");
                        }
                    }
                }
                let spring = pools.iter().find(|p| p.form == Form::Prismatic).copied();
                match (name, spring) {
                    (_, None) => false,
                    ("prismatic spring", Some(_)) => true,
                    (_, Some(sp)) => {
                        // travertine terraces down the slope below the spring, where the ground falls 1.2 or more
                        // over 16 blocks: shelves of 2 to 4 lobes run together, each a block or more under the last
                        let dir = [s.fan[0], s.fan[1]];
                        let (mut tx, mut tz) = (sp.x + dir[0] * (sp.r * 1.1 + 7.0), sp.z + dir[1] * (sp.r * 1.1 + 7.0));
                        let (mut tdir, tlen) = grad(tx, tz);
                        let mut lobes = 0;
                        if tlen >= 1.2 {
                            let mut level = sp.level;
                            let mut prev_lr = 0.0;
                            for k in 0..5 + (u(21) * 5.0) as u64 {
                                let lr = 2.0 + 0.8 * u(1000 + k);
                                if k > 0 {
                                    let (gd, gl) = grad(tx, tz);
                                    if gl > 0.3 {
                                        let (mx, mz) = (0.6 * tdir[0] + 0.4 * gd[0], 0.6 * tdir[1] + 0.4 * gd[1]);
                                        let l = mx.hypot(mz).max(1e-6);
                                        tdir = [mx / l, mz / l];
                                    }
                                    let step = prev_lr + lr * 1.1 + 3.2;
                                    (tx, tz) = (tx + tdir[0] * step, tz + tdir[1] * step);
                                }
                                level = (level - 1).min(level_at(tx, tz) + 1);
                                let n = 2 + (u(1100 + k) * 3.0) as u64;
                                let mut placed = 0;
                                for i in 0..n {
                                    let lat = (i as f64 - (n - 1) as f64 / 2.0) * 1.5 * lr + 0.8 * (u(1200 + 8 * k + i) - 0.5);
                                    let (px, pz) = (tx - tdir[1] * lat, tz + tdir[0] * lat);
                                    let pr = lr * (0.85 + 0.25 * u(1300 + 8 * k + i));
                                    let t = Pool { group, ..pool(px, pz, pr, 0, level, false, Form::Terrace) };
                                    if inside([px, pz], pr) && dry([px, pz], pr) && clear(&pools, &t) {
                                        pools.push(t);
                                        placed += 1;
                                    }
                                }
                                group += 1;
                                if placed == 0 {
                                    break;
                                }
                                lobes += placed;
                                prev_lr = lr * 1.1;
                                spots.push(([tx, tz], lr * 2.0));
                            }
                        }
                        lobes > 0
                    }
                }
            }
            "geysers" => {
                let n = if s.kind == Kind::Iceland { 1 + (u(30) * 3.0) as u64 } else { 1 + (u(30) * 4.0) as u64 };
                let mut made = 0;
                for k in 0..n + 3 {
                    if made >= n {
                        break;
                    }
                    let Some(p) = spot(16.0, &mut spots) else { break };
                    let gr = 2.5 + 1.5 * u(3000 + k);
                    // (the basin on its cone, its water two blocks over the ground)
                    let gy = Pool { continuous: u(3100 + k) < 0.2, ..pool(p[0], p[1], gr, 1, level_at(p[0], p[1]) + 2, true, Form::Geyser) };
                    if add(&mut pools, &mut group, gy) {
                        made += 1;
                        let (dir, _) = grad(p[0], p[1]);
                        let len = 14.0 + 16.0 * u(3200 + k);
                        let p0 = [p[0] + dir[0] * (gr + 4.0), p[1] + dir[1] * (gr + 4.0)];
                        let bend = 0.5 * (u(3300 + k) - 0.5);
                        let d2 = [dir[0] * bend.cos() - dir[1] * bend.sin(), dir[0] * bend.sin() + dir[1] * bend.cos()];
                        s.channels.push((p0, [p0[0] + d2[0] * len, p0[1] + d2[1] * len]));
                    }
                }
                made > 0
            }
            "hot springs" => {
                let mut made = 0;
                for k in 0..2 + (u(31) * 3.0) as u64 {
                    let Some(p) = spot(9.0, &mut spots) else { break };
                    let hr = 2.0 + 2.5 * u(4000 + k).powf(1.3);
                    made += usize::from(add(&mut pools, &mut group, pool(p[0], p[1], hr, 1 + (u(4100 + k) * 2.0) as i32, level_at(p[0], p[1]), true, Form::Magma)));
                }
                made > 0
            }
            "mud pots" => {
                let mut made = 0;
                if let Some(p) = spot(12.0, &mut spots) {
                    for k in 0..4 + (u(32) * 4.0) as u64 {
                        let ang = std::f64::consts::TAU * u(5000 + k);
                        let d = 8.0 * u(5100 + k).sqrt();
                        let q = [p[0] + d * ang.cos(), p[1] + d * ang.sin()];
                        made += usize::from(add(&mut pools, &mut group, pool(q[0], q[1], 1.3 + 1.0 * u(5200 + k), 1, level_at(q[0], q[1]), true, Form::MudPot)));
                    }
                }
                made > 0
            }
            "fumaroles" | "steam field" => {
                let before = s.steam.len();
                if let Some(p) = spot(18.0, &mut spots) {
                    let fr = 10.0 + 7.0 * u(33);
                    s.zones.push((p, fr, Zone::Fumaroles));
                    for k in 0..3 + (u(34) * 4.0) as u64 {
                        let ang = std::f64::consts::TAU * u(6000 + k);
                        let d = fr * 0.75 * u(6100 + k).sqrt();
                        let v = [p[0] + d * ang.cos(), p[1] + d * ang.sin()];
                        if s.steam.iter().all(|w| dist(*w, v) > 3.0) && pools.iter().all(|q| dist([q.x, q.z], v) > q.r + 4.0) {
                            s.steam.push(v);
                        }
                    }
                }
                s.steam.len() > before
            }
            "hot pools" | "brine pools" => {
                let brine = s.kind == Kind::DeadSea;
                let mut made = 0;
                for k in 0..2 + (u(35) * 3.0) as u64 {
                    let Some(p) = spot(8.0, &mut spots) else { break };
                    let hr = 1.5 + 3.0 * u(7000 + k).powf(1.5);
                    let depth = if brine { 0 } else { 1 + (u(7100 + k) * 2.0) as i32 };
                    made += usize::from(add(&mut pools, &mut group, pool(p[0], p[1], hr, depth, level_at(p[0], p[1]), !brine && u(7200 + k) < 0.5, Form::Plain)));
                }
                made > 0
            }
            "moss blankets" => {
                for k in 0..1 + (u(36) * 3.0) as u64 {
                    s.zones.push((zone_at(8000 + 2 * k), 20.0 + 25.0 * u(8100 + k), Zone::Moss));
                }
                true
            }
            "black sand" => {
                for k in 0..1 + (u(37) * 2.0) as u64 {
                    s.zones.push((zone_at(8200 + 2 * k), 15.0 + 25.0 * u(8300 + k), Zone::BlackSand));
                }
                true
            }
            "polygon crust" => {
                for k in 0..2 + (u(38) * 4.0) as u64 {
                    s.zones.push((zone_at(8400 + 2 * k), 25.0 + 35.0 * u(8500 + k), Zone::Crust));
                }
                true
            }
            "salt pillars" => {
                let lake = pools.iter().find(|p| p.form == Form::Lake).copied();
                for k in 0..4 + (u(39) * 6.0) as u64 {
                    let p = match lake {
                        // about the lake's edge, in and out of the water
                        Some(l) if u(8600 + k) < 0.7 => {
                            let ang = std::f64::consts::TAU * u(8700 + k);
                            let d = l.r * (0.75 + 0.5 * u(8800 + k));
                            [l.x + d * ang.cos(), l.z + d * ang.sin()]
                        }
                        _ => zone_at(8900 + 2 * k),
                    };
                    let pr = 0.6 + 0.8 * u(9000 + k);
                    if inside(p, pr) && s.pillars.iter().all(|(q, qr, _)| dist(*q, p) > qr + pr + 2.0) {
                        s.pillars.push((p, pr, 2 + (u(9100 + k) * 5.0) as i32));
                    }
                }
                !s.pillars.is_empty()
            }
            "fissures" => {
                for k in 0..2 + (u(40) * 3.0) as u64 {
                    let p0 = zone_at(9200 + 2 * k);
                    let len = 8.0 + 12.0 * u(9300 + k);
                    let dir = std::f64::consts::TAU * u(9400 + k);
                    let p1 = [p0[0] + len * dir.cos(), p0[1] + len * dir.sin()];
                    // (clear of the pools, their rims and the steam)
                    let far = pools.iter().all(|q| line_dist([q.x, q.z], p0, p1) > q.r + 6.0) && s.steam.iter().all(|v| line_dist(*v, p0, p1) > 4.0);
                    if far && inside(p0, 2.0) && inside(p1, 2.0) && dry(p0, 2.0) && dry(p1, 2.0) {
                        s.fissures.push((p0, p1, level_at(p0[0], p0[1]).min(level_at(p1[0], p1[1]))));
                    }
                }
                !s.fissures.is_empty()
            }
            _ => false,
        };
        if placed && !kit.contains(&name) {
            kit.push(name);
        }
    }
    if s.kind == Kind::Iceland {
        // dead snags about the edge (stripped logs, no leaves)
        for k in 0..4 + (u(41) * 7.0) as u64 {
            let ang = std::f64::consts::TAU * u(9500 + k);
            let d = r * (0.8 + 0.12 * u(9600 + k));
            let p = [x + d * ang.cos(), z + d * ang.sin()];
            let log = if u(9700 + k) < 0.7 { "minecraft:stripped_spruce_log[axis=y]" } else { "minecraft:stripped_birch_log[axis=y]" };
            if dry(p, 1.0) {
                s.snags.push((p, 3 + (u(9800 + k) * 4.0) as i32, log));
            }
        }
    }
    s.pools = pools;
    s.kit = kit;
    s.spots = spots;
}

/// The sites whose patch may reach block x z.
pub fn sites_near(world: &Arc<World>, x: i32, z: i32) -> Vec<Site> {
    let mut v = Vec::new();
    for (cell, lone_cell) in [(CELL, false), (LONE_CELL, true)] {
        let (cx, cz) = (x.div_euclid(cell), z.div_euclid(cell));
        for dz in -1..=1 {
            for dx in -1..=1 {
                let s = if lone_cell { lone(world, cx + dx, cz + dz) } else { site(world, cx + dx, cz + dz) };
                if let Some(s) = s
                    && (s.x - f64::from(x)).hypot(s.z - f64::from(z)) < s.r * 1.4 + 32.0
                {
                    v.push(s);
                }
            }
        }
    }
    v
}

/// How far block x z is out in a site's patch: under 1 inside (its edge wobbles, Iceland's most).
pub fn reach(seed: u64, s: &Site, x: f64, z: f64) -> f64 {
    if s.lone {
        return (s.x - x).hypot(s.z - z) / s.r;
    }
    let w = if s.kind == Kind::Iceland { 0.3 } else { 0.22 };
    let wob = 1.0 + w * ops::fbm(seed ^ 0x6E08, x, z, 60.0, 2);
    (s.x - x).hypot(s.z - z) / (s.r * wob)
}

/// How many blocks block x z lies out past a site's wobbling edge (negative inside).
pub fn edge(seed: u64, s: &Site, x: f64, z: f64) -> f64 {
    let d = (s.x - x).hypot(s.z - z);
    if s.lone {
        return d - s.r;
    }
    let w = if s.kind == Kind::Iceland { 0.3 } else { 0.22 };
    d - s.r * (1.0 + w * ops::fbm(seed ^ 0x6E08, x, z, 60.0, 2))
}

/// The treeline about the patches: no tree from within 8 blocks of a patch's edge (a crown would reach it), then the
/// chance a tree is kept rising to all over the next 13 blocks, where that ramp starts 8 to 14 blocks out, wandering
/// along the edge, so the trees thin out towards the patch with no cleared ring. Whether a tree rooted at x z is kept.
pub fn tree_kept(world: &Arc<World>, x: i32, z: i32) -> bool {
    const CROWN: f64 = 8.0;
    const RAMP: f64 = 13.0;
    let (fx, fz) = (f64::from(x), f64::from(z));
    let Some(d) = sites_near(world, x, z).iter().map(|s| edge(world.seed, s, fx, fz)).min_by(f64::total_cmp) else {
        return true;
    };
    // 8 to 14 blocks out, wandering along the edge
    let start = CROWN + 3.0 * (1.0 + ops::fbm(world.seed ^ 0x7EE1, fx, fz, 24.0, 2).clamp(-1.0, 1.0));
    if d < start {
        return false;
    }
    let t = ((d - start) / RAMP).min(1.0);
    let chance = t * t * (3.0 - 2.0 * t);
    let u = (ops::mix(&[world.seed, 0x7EE3, x as u64, z as u64]) >> 11) as f64 / (1u64 << 53) as f64;
    u < chance
}

/// The patch's kind at block x z, if it is in one.
pub fn at(world: &Arc<World>, x: i32, z: i32) -> Option<Kind> {
    sites_near(world, x, z).into_iter().find(|s| reach(world.seed, s, f64::from(x), f64::from(z)) < 1.0).map(|s| s.kind)
}


fn line_dist(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / (dx * dx + dz * dz).max(1e-9)).clamp(0.0, 1.0);
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dz)
}

/// How far out a pool's edge column x z is (under 1 in its water); its edge wobbles (the lake a lot, the prismatic
/// spring least).
fn pool_e(seed: u64, p: &Pool, fx: f64, fz: f64) -> f64 {
    let (w, scale) = match p.form {
        Form::Lake => (0.3, p.r * 0.7),
        Form::Prismatic => (0.08, 6.0),
        Form::Geyser | Form::MudPot => (0.06, 3.0),
        _ => (0.12, 4.0),
    };
    let wob = 1.0 + w * ops::fbm(seed ^ 0x6E0B, fx, fz, scale, 2);
    (p.x - fx).hypot(p.z - fz) / (p.r * wob)
}

/// The rim band about a pool, past its edge (1).
fn rim_of(p: &Pool) -> f64 {
    // (the lake wobbles by 0.3 over about 0.7 of its radius, which can thin a 1.6-block band under a block where the
    // wobble falls fast: its rim is twice as wide)
    1.0 + if p.form == Form::Lake { 3.2 } else { 1.6 } / p.r
}

/// The highest the ground may stand at column x z about the pools: the pools' levels come from the map's ground, and
/// where the engine's ground stands higher than that a pool would sit at the foot of a shaft. So a rim is cut down to
/// a block over the highest water it holds, and past the rims the banks rise 3 blocks in 4 from there. None in a
/// pool's water (its own column cuts the air over it) or away from the pools.
fn bank(seed: u64, s: &Site, fx: f64, fz: f64) -> Option<i32> {
    let mut rim: Option<i32> = None;
    let mut cap: Option<i32> = None;
    for p in &s.pools {
        let e = pool_e(seed, p, fx, fz);
        if e < 1.0 {
            return None;
        }
        let r = rim_of(p);
        if e < r {
            rim = Some(rim.map_or(p.level + 1, |h| h.max(p.level + 1)));
        } else {
            let b = (e - r) * p.r;
            if b < 16.0 {
                let h = p.level + 1 + (0.75 * b).floor() as i32;
                cap = Some(cap.map_or(h, |c| c.min(h)));
            }
        }
    }
    rim.or(cap)
}

/// The blocks for column x z of a site's patch, whose ground's top block is at y `g`: (y, block), set in this order.
/// `sulfur`: sulfur caves lie under it (the rims and the ground take some sulfur). Where the ground stands over the
/// banks about the pools (`bank`), it is cut down to them first.
pub fn column(seed: u64, s: &Site, x: i32, z: i32, g: i32, sulfur: bool) -> Vec<(i32, &'static str)> {
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    if reach(seed, s, fx, fz) < 1.0
        && let Some(c) = bank(seed, s, fx, fz)
        && g > c
    {
        let mut out: Vec<(i32, &'static str)> = (c + 1..=g).rev().map(|y| (y, "minecraft:air")).collect();
        out.extend(column_on(seed, s, x, z, c, sulfur));
        return out;
    }
    column_on(seed, s, x, z, g, sulfur)
}

fn column_on(seed: u64, s: &Site, x: i32, z: i32, g: i32, sulfur: bool) -> Vec<(i32, &'static str)> {
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    let f = [fx, fz];
    let d = reach(seed, s, fx, fz);
    let mut out = Vec::new();
    if d >= 1.0 {
        return out;
    }
    let n = ops::fbm(seed ^ 0x6E09, fx, fz, 7.0, 2);
    let m = ops::fbm(seed ^ 0x6E0A, fx, fz, 19.0, 2);
    let speck = unit(seed, i64::from(x), i64::from(z), 11);
    // the patch's ragged edge: 0 inside it, rising to 1 at the very edge (the outer 15 to 25 blocks; a lone spring's
    // outer half)
    let feather = if s.lone {
        (d - 0.45) / 0.55
    } else {
        1.0 - (1.0 - d) * s.r / (15.0 + 10.0 * (0.5 + 0.5 * m).clamp(0.0, 1.0))
    };
    let sinter = if s.kind == Kind::Iceland { "minecraft:diorite" } else { "minecraft:calcite" };
    let under: &'static str = match s.kind {
        Kind::Iceland => "minecraft:tuff",
        Kind::Yellowstone => "minecraft:diorite",
        Kind::DeadSea => "minecraft:calcite",
    };
    let lake = s.pools.iter().find(|p| p.form == Form::Lake);
    // a salt pillar: calcite from under the lake's floor (or the ground) to its height, a quartz cap
    for (c, pr, h) in &s.pillars {
        if dist(f, *c) < *pr {
            let (base, top) = match lake {
                Some(l) if dist(f, [l.x, l.z]) < l.r * 1.5 => ((l.level - l.depth - 2).min(g - 1), g.max(l.level) + h),
                _ => (g - 1, g + h),
            };
            for y in base..top {
                out.push((y, "minecraft:calcite"));
            }
            out.push((top, "minecraft:smooth_quartz"));
            return out;
        }
    }
    // a pool, or a pool's rim
    let dp = |p: &Pool| pool_e(seed, p, fx, fz);
    if let Some((p, e)) = s.pools.iter().map(|p| (p, dp(p))).find(|(_, e)| *e < 1.0) {
        let mut depth = p.depth;
        let mut low = (p.level - p.depth - 2).min(g);
        match p.form {
            Form::Prismatic => {
                // deep in the middle, a shallow light shelf about it
                depth = if e < 0.5 {
                    3
                } else if e < 0.72 {
                    1
                } else {
                    0
                };
            }
            Form::Lake => {
                // white crust shelves stepping into the lake: flush with the water, a block of water over crust inside
                // them
                let sh = ops::fbm(seed ^ 0x6E0E, fx, fz, 6.0, 2);
                if e > 0.8 && sh > 0.15 {
                    for y in (p.level - 3).min(g)..p.level {
                        out.push((y, under));
                    }
                    out.push((p.level, if speck < 0.3 { "minecraft:smooth_quartz" } else { "minecraft:calcite" }));
                    for y in p.level + 1..=g.max(p.level + 1) + 2 {
                        out.push((y, "minecraft:air"));
                    }
                    return out;
                }
                if e > 0.62 && sh > -0.05 {
                    depth = 0;
                }
            }
            Form::Geyser => {
                low = (p.level - 7).min(g);
                if x == p.x.floor() as i32 && z == p.z.floor() as i32 {
                    // the vent: lava or magma, potent sulfur over it, three blocks of water over that
                    for y in low..p.level - 4 {
                        out.push((y, under));
                    }
                    out.push((p.level - 4, if p.continuous { "minecraft:lava" } else { "minecraft:magma_block" }));
                    out.push((
                        p.level - 3,
                        if p.continuous {
                            "minecraft:potent_sulfur[potent_sulfur_state=continuous]"
                        } else {
                            "minecraft:potent_sulfur[potent_sulfur_state=dormant]"
                        },
                    ));
                    for y in p.level - 2..=p.level {
                        out.push((y, "minecraft:water"));
                    }
                    for y in p.level + 1..=g.max(p.level + 1) + 2 {
                        out.push((y, "minecraft:air"));
                    }
                    return out;
                }
                depth = if e < 0.6 { 1 } else { 0 };
            }
            Form::MudPot => {
                // mud flush with the water's level, a bubbling eye in the middle
                for y in (p.level - 3).min(g)..p.level - 1 {
                    out.push((y, under));
                }
                if e < 0.35 {
                    out.push((p.level - 1, "minecraft:magma_block"));
                    out.push((p.level, "minecraft:bubble_column[drag=true]"));
                } else {
                    out.push((p.level - 1, "minecraft:mud"));
                    out.push((p.level, "minecraft:mud"));
                }
                for y in p.level + 1..=g.max(p.level + 1) + 2 {
                    out.push((y, "minecraft:air"));
                }
                return out;
            }
            _ => {}
        }
        let floor = p.level - depth;
        // (the ground under the water's floor up to it; the banks above the level cut away)
        for y in low.min(floor - 2)..floor {
            out.push((y, under));
        }
        let bed: &'static str = match (s.kind, p.form) {
            (_, Form::Magma) => "minecraft:magma_block",
            (_, Form::Geyser) => sinter,
            (Kind::DeadSea, _) => "minecraft:calcite",
            (Kind::Iceland, _) => "minecraft:tuff",
            (_, Form::Prismatic) => {
                if e < 0.5 {
                    "minecraft:light_blue_terracotta"
                } else if e < 0.72 {
                    "minecraft:diorite"
                } else {
                    "minecraft:calcite"
                }
            }
            (_, Form::Plain) if e < 0.5 => "minecraft:light_blue_terracotta",
            _ => "minecraft:calcite",
        };
        let bubbling = p.form == Form::Magma || (p.hot && p.form == Form::Plain && e < 0.45);
        out.push((floor - 1, if bubbling { "minecraft:magma_block" } else { bed }));
        for y in floor..=p.level {
            out.push((y, if bubbling { "minecraft:bubble_column[drag=true]" } else { "minecraft:water" }));
        }
        for y in p.level + 1..=g.max(p.level + 1) + 2 {
            out.push((y, "minecraft:air"));
        }
        return out;
    }
    // the rim: a block over the highest water it holds, wherever the ground is lower (no pool spills; where two
    // terraces' rims meet, the upper one's)
    let mut held: Option<(&Pool, f64)> = None;
    let mut low = i32::MAX;
    for p in &s.pools {
        let e = dp(p);
        let rim = rim_of(p);
        if e < rim {
            low = low.min(p.level - if p.form == Form::Geyser { 6 } else { 0 });
            if held.is_none_or(|(h, _)| p.level > h.level) {
                held = Some((p, (e - 1.0) / (rim - 1.0)));
            }
        }
    }
    if let Some((p, k)) = held {
        let colour: &'static str = match (s.kind, p.form) {
            (_, Form::MudPot) => "minecraft:mud",
            (Kind::Yellowstone, Form::Prismatic) => {
                if sulfur && n > 0.2 { "minecraft:sulfur" } else { "minecraft:yellow_terracotta" }
            }
            // travertine and sinter: the lip cream against the white ground, flecked orange
            (Kind::Yellowstone, Form::Terrace | Form::Geyser) => {
                if speck < 0.1 {
                    "minecraft:orange_terracotta"
                } else if k > 0.45 {
                    "minecraft:white_terracotta"
                } else {
                    "minecraft:calcite"
                }
            }
            (Kind::Iceland, Form::Geyser) => {
                if speck < 0.15 { "minecraft:yellow_terracotta" } else { "minecraft:diorite" }
            }
            (Kind::Yellowstone, _) => {
                if sulfur && n > 0.2 {
                    "minecraft:sulfur"
                } else if k < 0.4 {
                    "minecraft:orange_terracotta"
                } else if n > 0.0 {
                    "minecraft:yellow_terracotta"
                } else {
                    "minecraft:brown_terracotta"
                }
            }
            (Kind::Iceland, _) => "minecraft:smooth_basalt",
            (Kind::DeadSea, _) => {
                if speck < 0.3 { "minecraft:smooth_quartz" } else { "minecraft:calcite" }
            }
        };
        let to = (p.level + 1).max(g);
        for y in (g - 1).min(low)..to {
            out.push((y, under));
        }
        out.push((to, colour));
        for y in to + 1..=to + 3 {
            out.push((y, "minecraft:air"));
        }
        return out;
    }
    let in_zone = |zone: Zone| {
        s.zones.iter().any(|(c, zr, k)| *k == zone && dist(f, *c) / (zr * (1.0 + 0.25 * ops::fbm(seed ^ 0x6E11, fx, fz, 12.0, 2))) < 1.0)
    };
    // a steam vent: a lit signal fire (over hay, for the tall smoke) under the ground's top block, gravel about it
    let steam = s.steam.iter().map(|v| dist(*v, f)).fold(f64::MAX, f64::min);
    if steam < 0.75 {
        out.push((g - 3, under));
        out.push((g - 2, "minecraft:hay_block"));
        out.push((g - 1, "minecraft:campfire[lit=true,signal_fire=true]"));
        out.push((g, if s.kind == Kind::Iceland { "minecraft:tuff" } else { "minecraft:yellow_terracotta" }));
        return out;
    }
    // a fissure: lava a block under the ground, magma under it
    for (a, b, lvl) in &s.fissures {
        let dl = line_dist(f, *a, *b);
        if dl < 0.75 && g > *lvl {
            out.push((lvl - 1, "minecraft:magma_block"));
            out.push((*lvl, "minecraft:lava"));
            for y in lvl + 1..=g + 1 {
                out.push((y, "minecraft:air"));
            }
            return out;
        }
        if dl < 2.2 {
            // (its lips: solid at least a block over the lava, so it never runs out)
            let to = g.max(lvl + 1);
            for y in (g - 1).min(lvl - 1)..to {
                out.push((y, "minecraft:magma_block"));
            }
            out.push((to, if n > 0.0 { "minecraft:blackstone" } else { "minecraft:basalt" }));
            return out;
        }
    }
    // a dead snag
    for (c, h, log) in &s.snags {
        if x == c[0].floor() as i32 && z == c[1].floor() as i32 {
            for y in g + 1..=g + h {
                out.push((y, *log));
            }
            return out;
        }
    }
    // a geyser's sinter cone: up to a block over its water at the rim, falling away a block every two
    let mut cone = i32::MIN;
    for p in s.pools.iter().filter(|p| p.form == Form::Geyser) {
        let out_of = (p.x - fx).hypot(p.z - fz) - (p.r + 1.6);
        if out_of >= 0.0 {
            cone = cone.max(p.level + 1 - (out_of * 0.55).ceil() as i32);
        }
    }
    if cone > g {
        for y in g - 1..cone {
            out.push((y, sinter));
        }
        out.push((cone, if speck < 0.12 { "minecraft:orange_terracotta" } else { sinter }));
        return out;
    }
    // the ground
    let base: &'static str = match s.kind {
        Kind::Iceland => {
            if in_zone(Zone::Fumaroles) {
                if n > 0.3 || (sulfur && n > 0.1) {
                    "minecraft:sulfur"
                } else if steam < 2.5 || n < -0.2 {
                    "minecraft:gravel"
                } else {
                    "minecraft:tuff"
                }
            } else if in_zone(Zone::BlackSand) {
                if n > -0.25 { "minecraft:black_concrete_powder" } else { "minecraft:gravel" }
            } else if in_zone(Zone::Moss) && speck < 0.9 {
                "minecraft:moss_block"
            } else if sulfur && n > 0.4 && d < 0.6 {
                "minecraft:sulfur"
            } else if s.lone {
                if d < 0.5 { "minecraft:smooth_basalt" } else { "minecraft:tuff" }
            } else if n > 0.2 {
                "minecraft:basalt"
            } else if n > -0.1 {
                "minecraft:smooth_basalt"
            } else if m > 0.15 {
                "minecraft:blackstone"
            } else if d > 0.6 && m < -0.2 {
                "minecraft:moss_block"
            } else {
                "minecraft:tuff"
            }
        }
        Kind::Yellowstone => {
            if in_zone(Zone::Fumaroles) {
                if n > 0.1 || (sulfur && n > -0.1) {
                    "minecraft:sulfur"
                } else if steam < 2.5 || n > -0.2 {
                    "minecraft:yellow_terracotta"
                } else {
                    "minecraft:calcite"
                }
            } else if s.lone {
                if d < 0.5 { "minecraft:orange_terracotta" } else { "minecraft:calcite" }
            } else if n > 0.05 || speck < 0.3 {
                "minecraft:calcite"
            } else if n > -0.3 {
                "minecraft:diorite"
            } else if m > 0.0 {
                "minecraft:white_terracotta"
            } else {
                "minecraft:light_gray_terracotta"
            }
        }
        Kind::DeadSea => {
            if speck < 0.04 {
                "minecraft:smooth_quartz"
            } else if n > 0.0 {
                "minecraft:white_concrete_powder"
            } else {
                "minecraft:calcite"
            }
        }
    };
    let mut top = base;
    let mut h = 0;
    // coloured runoff: the prismatic spring's fan, the geysers' channels
    if let Some(p) = s.pools.iter().find(|p| p.form == Form::Prismatic) {
        let (vx, vz) = (fx - p.x, fz - p.z);
        let dd = vx.hypot(vz);
        let beyond = dd - (p.r + 1.6);
        if beyond >= 0.0 {
            let c = ((vx * s.fan[0] + vz * s.fan[1]) / dd.max(1e-6)).max(0.0);
            let ext = p.r * (0.5 + 2.5 * s.fan[2] * c.powf(1.5)) * (1.0 + 0.35 * ops::fbm(seed ^ 0x6E0F, fx, fz, 5.0, 2));
            let t = beyond / ext.max(0.5);
            if t < 1.0 && !(t > 0.7 && speck < (t - 0.7) / 0.3) {
                top = if t < 0.3 {
                    if sulfur && n > 0.2 { "minecraft:sulfur" } else { "minecraft:yellow_terracotta" }
                } else if t < 0.65 {
                    "minecraft:orange_terracotta"
                } else {
                    "minecraft:brown_terracotta"
                };
            }
        }
    }
    for (a, b) in &s.channels {
        let dl = line_dist(f, *a, *b);
        let wid = 1.0 + 0.6 * ops::fbm(seed ^ 0x6E12, fx, fz, 6.0, 2);
        if dl < wid {
            // (yellow by the geyser, orange, then brown down the channel)
            let t = dist(f, *a) / dist(*a, *b).max(1.0);
            top = if t < 0.25 {
                "minecraft:yellow_terracotta"
            } else if t < 0.65 {
                "minecraft:orange_terracotta"
            } else {
                "minecraft:brown_terracotta"
            };
        }
    }
    // the Dead Sea: its mud shore about the lake, its polygon crust (raised ridges where the cells meet)
    if s.kind == Kind::DeadSea {
        if s.mud_shore
            && let Some(l) = lake
        {
            let e = dp(l);
            let shore = 1.0 + (3.2 + 5.0 + 3.0 * ops::fbm(seed ^ 0x6E13, fx, fz, 9.0, 2)) / l.r;
            if e < shore {
                top = if speck < 0.15 { "minecraft:packed_mud" } else { "minecraft:mud" };
            }
        }
        if in_zone(Zone::Crust) && top == base {
            let cell = 7.0;
            let (gx, gz) = ((fx / cell).floor() as i64, (fz / cell).floor() as i64);
            let (mut d1, mut d2) = (f64::MAX, f64::MAX);
            for oz in -1..=1 {
                for ox in -1..=1 {
                    let (cx, cz) = (gx + ox, gz + oz);
                    let px = (cx as f64 + unit(seed, cx, cz, 77)) * cell;
                    let pz = (cz as f64 + unit(seed, cx, cz, 78)) * cell;
                    let dd = (px - fx).hypot(pz - fz);
                    if dd < d1 {
                        d2 = d1;
                        d1 = dd;
                    } else if dd < d2 {
                        d2 = dd;
                    }
                }
            }
            if d2 - d1 < 0.9 {
                top = if speck < 0.3 { "minecraft:smooth_quartz" } else { "minecraft:calcite" };
                h = 1;
            } else {
                top = "minecraft:white_concrete_powder";
            }
        }
    }
    // Yellowstone's sinter spreads from its features and thins out between them, the land showing through
    if s.kind == Kind::Yellowstone && !s.lone && top == base {
        let heat = s.spots.iter().map(|(c, fr)| 1.0 - dist(f, *c) / (fr + 28.0)).fold(0.0f64, f64::max);
        let edge = heat + 0.3 * ops::fbm(seed ^ 0x6E14, fx, fz, 14.0, 2);
        if edge < 0.12 {
            return out;
        }
        if edge < 0.25 {
            if speck > (edge - 0.12) / 0.13 {
                return out;
            }
            top = if m > 0.0 { "minecraft:coarse_dirt" } else { "minecraft:calcite" };
        }
    }
    // the edge breaking up into outcrops (some a block proud), the fringe, and the land about it showing through
    if feather > 0.0 {
        let o = ops::fbm(seed ^ 0x6E0D, fx, fz, 5.0, 2);
        let th = -0.25 + feather;
        if o > th {
            if o > th + 0.3 && s.kind != Kind::DeadSea && !s.lone {
                h = 1;
            }
            if s.kind == Kind::Yellowstone && top == base {
                top = "minecraft:calcite";
            }
        } else if ops::fbm(seed ^ 0x6E10, fx, fz, 9.0, 2) > -0.2 + 0.9 * feather || speck < 0.12 * (1.0 - feather) {
            top = match s.kind {
                Kind::Iceland => {
                    if m > 0.0 { "minecraft:moss_block" } else { "minecraft:gravel" }
                }
                Kind::Yellowstone => {
                    if m > 0.0 { "minecraft:coarse_dirt" } else { "minecraft:gravel" }
                }
                Kind::DeadSea => {
                    if m > 0.0 { "minecraft:sand" } else { "minecraft:sandstone" }
                }
            };
        } else {
            return out;
        }
    } else if s.kind == Kind::Iceland && !in_zone(Zone::BlackSand) {
        // the lava field lifting and falling a block or two
        h = (1.7 * ops::fbm(seed ^ 0x6E0C, fx, fz, 18.0, 2)).round() as i32;
    }
    if steam < 2.5 && s.kind == Kind::Iceland && top == base {
        top = if speck < 0.5 { "minecraft:gravel" } else { "minecraft:tuff" };
    }
    let gt = g + h;
    for y in g..gt {
        out.push((y, under));
    }
    out.push((gt - 1, under));
    out.push((gt, top));
    for y in gt + 1..=g {
        out.push((y, "minecraft:air"));
    }
    out
}
