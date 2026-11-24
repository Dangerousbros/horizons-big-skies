//! Geothermal areas (docs/features-geothermal.md): small, rare patches of hot ground, a few hundred blocks across, one
//! a cell of CELL blocks where the land suits it, built in vanilla blocks by a decoration feature
//! (ranges:ground/geothermal; terrain.rs `geothermal_plan`). By the climate:
//! - Iceland (frozen and cold): basalt, tuff and blackstone ground, steaming hot pools (water over magma, bubbling), a
//!   little lava in fissures, moss and snow about the rim;
//! - Yellowstone (temperate and warm): white calcite and diorite, clear pools stepping down in rimmed terraces, the rims
//!   coloured (orange, yellow and brown terracotta, and sulfur where sulfur caves lie under it), a geyser's vent;
//! - Dead Sea (arid): a white salt flat (calcite, white concrete powder, now and then smooth quartz) about a still
//!   lake, crusted at its edge.
//! Vanilla's own surface lava is gone from a Continents world (terrain.rs `vanilla_fluid_allowed`): these fissures
//! (and the ruined portals') are the only lava under the sky.

use super::{DRY, World, ecology, ops};
use std::sync::Arc;

/// One site a cell of this many blocks, at most, kept a margin in from its edges.
pub const CELL: i32 = 1024;
const MARGIN: i32 = 180;
/// The share of cells that try for a site (the land must suit it too).
const KEEP: f64 = 0.9;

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
}

#[derive(Clone, Debug)]
pub struct Site {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub kind: Kind,
    /// The map's ground at the middle.
    pub ground: f64,
    pub pools: Vec<Pool>,
    /// Iceland's fissures: from, to, the lava's level.
    pub fissures: Vec<([f64; 2], [f64; 2], i32)>,
}

fn unit(seed: u64, a: i64, b: i64, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0x6E07_4E2A, a as u64, b as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// How many spots a cell tries for its site.
const TRIES: u64 = 12;

/// Whether a patch of radius r suits the land about x z: dry land off the sea, the middle off the streams and fairly
/// level, and no ground about it far over or under the middle's (the pools and the lake need level ground).
fn suits(world: &Arc<World>, x: f64, z: f64, r: f64) -> bool {
    let c = world.column(x as i32, z as i32);
    let g = f64::from(c.ground);
    if c.water > DRY || !(66.0..200.0).contains(&g) || c.slope > 0.25 || f64::from(c.to_water) < 16.0 || f64::from(c.to_sea) < r + 30.0 {
        return false;
    }
    (0..12).all(|k| {
        let ang = f64::from(k) * std::f64::consts::TAU / 12.0;
        [0.5, 0.9].iter().all(|f| {
            let q = world.column((x + r * f * ang.cos()) as i32, (z + r * f * ang.sin()) as i32);
            (f64::from(q.ground) - g).abs() < 14.0 * f + 4.0
        })
    })
}

/// The site of cell (cx, cz), if it has one.
pub fn site(world: &Arc<World>, cx: i32, cz: i32) -> Option<Site> {
    use std::{cell::RefCell, collections::HashMap};
    thread_local! {
        static SITES: RefCell<(u64, HashMap<(i32, i32), Option<Site>>)> = RefCell::new((0, HashMap::new()));
    }
    if let Some(s) = SITES.with_borrow(|(seed, m)| if *seed == world.seed { m.get(&(cx, cz)).cloned() } else { None }) {
        return s;
    }
    let s = site_inner(world, cx, cz);
    SITES.with_borrow_mut(|(seed, m)| {
        if *seed != world.seed || m.len() > 4096 {
            *seed = world.seed;
            m.clear();
        }
        m.insert((cx, cz), s.clone());
    });
    s
}

fn site_inner(world: &Arc<World>, cx: i32, cz: i32) -> Option<Site> {
    let seed = world.seed;
    let (a, b) = (i64::from(cx), i64::from(cz));
    if unit(seed, a, b, 1) >= KEEP {
        return None;
    }
    let span = f64::from(CELL - 2 * MARGIN);
    let r = 55.0 + 40.0 * unit(seed, a, b, 4);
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
    let g = f64::from(c.ground);
    let kind = if ecology::arid(&c) {
        Kind::DeadSea
    } else if ecology::class(&c) <= 1 {
        Kind::Iceland
    } else {
        Kind::Yellowstone
    };
    let level_at = |px: f64, pz: f64| world.column(px as i32, pz as i32).ground.floor() as i32 - 1;
    let mut pools = Vec::new();
    let mut fissures = Vec::new();
    match kind {
        Kind::DeadSea => {
            // one still lake in the middle, the level at the middle's ground
            let lr = r * (0.35 + 0.15 * unit(seed, a, b, 5));
            pools.push(Pool { x, z, r: lr, depth: 3, level: level_at(x, z), hot: false });
        }
        Kind::Iceland | Kind::Yellowstone => {
            let n = if kind == Kind::Iceland { 5 + (unit(seed, a, b, 6) * 5.0) as i64 } else { 7 + (unit(seed, a, b, 6) * 6.0) as i64 };
            for k in 0..n {
                let ang = std::f64::consts::TAU * unit(seed, a, b, 100 + k as u64);
                let d = r * 0.72 * unit(seed, a, b, 200 + k as u64).sqrt();
                let pr = 2.5 + 2.5 * unit(seed, a, b, 300 + k as u64);
                let (px, pz) = (x + d * ang.cos(), z + d * ang.sin());
                // (apart from the pools before it)
                if pools.iter().any(|p: &Pool| (p.x - px).hypot(p.z - pz) < p.r + pr + 3.0) {
                    continue;
                }
                let hot = kind == Kind::Iceland || unit(seed, a, b, 400 + k as u64) < 0.5;
                pools.push(Pool { x: px, z: pz, r: pr, depth: 1 + (unit(seed, a, b, 500 + k as u64) * 2.0) as i32, level: level_at(px, pz), hot });
            }
            if kind == Kind::Yellowstone {
                // the terraces: a chain of pools stepping down from the vent, rim to rim, each a block or more under
                // the one above it, the way the ground falls (the map's slope across 8 blocks)
                let fall = |px: f64, pz: f64| {
                    let h = |dx: f64, dz: f64| f64::from(world.column((px + dx) as i32, (pz + dz) as i32).ground);
                    let (gx, gz) = (h(8.0, 0.0) - h(-8.0, 0.0), h(0.0, 8.0) - h(0.0, -8.0));
                    let len = gx.hypot(gz);
                    if len < 0.3 { None } else { Some((-gx / len, -gz / len)) }
                };
                let a0 = std::f64::consts::TAU * unit(seed, a, b, 8);
                let (mut dx, mut dz) = fall(x, z).unwrap_or((a0.cos(), a0.sin()));
                let (mut px, mut pz, mut pr) = (x, z, 1.2);
                // (built up over the ground at the top, as travertine is, and into it lower down)
                let mut level = level_at(x, z) + 2;
                let mut chain: Vec<Pool> = Vec::new();
                for k in 0..6 + (unit(seed, a, b, 9) * 5.0) as u64 {
                    let nr = 2.5 + 1.8 * unit(seed, a, b, 1000 + k);
                    // (bending a little each step, and with the ground where it turns)
                    let bend = 0.7 * (unit(seed, a, b, 1100 + k) - 0.5);
                    let (fx, fz) = fall(px, pz).unwrap_or((dx, dz));
                    let (mx, mz) = (0.6 * dx + 0.4 * fx, 0.6 * dz + 0.4 * fz);
                    let (c, s) = (bend.cos(), bend.sin());
                    (dx, dz) = (mx * c - mz * s, mx * s + mz * c);
                    let len = dx.hypot(dz).max(1e-6);
                    (dx, dz) = (dx / len, dz / len);
                    let step = pr + nr + 2.6;
                    let (nx, nz) = (px + dx * step, pz + dz * step);
                    // (within the patch, and clear of the vent and of every pool before it but the last)
                    let crowds = chain.iter().rev().skip(1).any(|q| (q.x - nx).hypot(q.z - nz) < q.r + nr + 3.0)
                        || (!chain.is_empty() && (nx - x).hypot(nz - z) < 1.2 + nr + 3.0);
                    if (nx - x).hypot(nz - z) > r * 0.85 || crowds {
                        break;
                    }
                    level = (level - 1).min(level_at(nx, nz) + 2);
                    chain.push(Pool { x: nx, z: nz, r: nr, depth: 1, level, hot: unit(seed, a, b, 1200 + k) < 0.3 });
                    (px, pz, pr) = (nx, nz, nr);
                }
                // the other pools keep clear of the chain
                pools.retain(|p: &Pool| chain.iter().all(|q| (p.x - q.x).hypot(p.z - q.z) > p.r + q.r + 3.0) && (p.x - x).hypot(p.z - z) > p.r + 5.0);
                pools.splice(0..0, chain);
                // the geyser's vent in the middle: a low cone, its pool over the ground
                pools.insert(0, Pool { x, z, r: 1.2, depth: 4, level: level_at(x, z) + 2, hot: true });
            } else {
                for k in 0..2 + (unit(seed, a, b, 7) * 2.0) as i64 {
                    let ang = std::f64::consts::TAU * unit(seed, a, b, 600 + k as u64);
                    let d = r * 0.6 * unit(seed, a, b, 700 + k as u64).sqrt();
                    let len = 8.0 + 10.0 * unit(seed, a, b, 800 + k as u64);
                    let dir = std::f64::consts::TAU * unit(seed, a, b, 900 + k as u64);
                    let p0 = [x + d * ang.cos(), z + d * ang.sin()];
                    let p1 = [p0[0] + len * dir.cos(), p0[1] + len * dir.sin()];
                    let lvl = level_at(p0[0], p0[1]).min(level_at(p1[0], p1[1]));
                    fissures.push((p0, p1, lvl));
                }
            }
        }
    }
    Some(Site { x, z, r, kind, ground: g, pools, fissures })
}

/// The sites whose patch may reach block x z.
pub fn sites_near(world: &Arc<World>, x: i32, z: i32) -> Vec<Site> {
    let (cx, cz) = (x.div_euclid(CELL), z.div_euclid(CELL));
    let mut v = Vec::new();
    for dz in -1..=1 {
        for dx in -1..=1 {
            if let Some(s) = site(world, cx + dx, cz + dz)
                && (s.x - f64::from(x)).hypot(s.z - f64::from(z)) < s.r * 1.3 + 4.0
            {
                v.push(s);
            }
        }
    }
    v
}

/// How far block x z is out in a site's patch: under 1 inside (its edge wobbles).
pub fn reach(seed: u64, s: &Site, x: f64, z: f64) -> f64 {
    let wob = 1.0 + 0.22 * ops::fbm(seed ^ 0x6E08, x, z, 40.0, 2);
    (s.x - x).hypot(s.z - z) / (s.r * wob)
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

/// The blocks for column x z of a site's patch, whose ground's top block is at y `g`: (y, block), set in this order.
/// `sulfur`: sulfur caves lie under it (the rims and the ground take some sulfur).
pub fn column(seed: u64, s: &Site, x: i32, z: i32, g: i32, sulfur: bool) -> Vec<(i32, &'static str)> {
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    let d = reach(seed, s, fx, fz);
    let mut out = Vec::new();
    if d >= 1.0 {
        return out;
    }
    let n = ops::fbm(seed ^ 0x6E09, fx, fz, 7.0, 2);
    let m = ops::fbm(seed ^ 0x6E0A, fx, fz, 19.0, 2);
    let speck = unit(seed, i64::from(x), i64::from(z), 11);
    // the ground: blended into the land about it over the outer fifth (a ragged edge)
    let inner = d < 0.8 || speck > (d - 0.8) / 0.2;
    let top: &'static str = match s.kind {
        Kind::Iceland => {
            if !inner {
                if m > 0.1 { "minecraft:moss_block" } else { "minecraft:gravel" }
            } else if sulfur && n > 0.35 && d < 0.6 {
                "minecraft:sulfur"
            } else if n > 0.2 {
                "minecraft:basalt"
            } else if n > -0.1 {
                "minecraft:smooth_basalt"
            } else if m > 0.15 {
                "minecraft:blackstone"
            } else if d > 0.7 && m < -0.2 {
                "minecraft:moss_block"
            } else {
                "minecraft:tuff"
            }
        }
        Kind::Yellowstone => {
            if !inner {
                if m > 0.0 { "minecraft:coarse_dirt" } else { "minecraft:gravel" }
            } else if d < 0.55 || n > 0.15 {
                "minecraft:calcite"
            } else if n > -0.15 {
                "minecraft:diorite"
            } else {
                "minecraft:white_terracotta"
            }
        }
        Kind::DeadSea => {
            if !inner {
                if m > 0.0 { "minecraft:sand" } else { "minecraft:sandstone" }
            } else if speck < 0.04 {
                "minecraft:smooth_quartz"
            } else if n > 0.0 {
                "minecraft:white_concrete_powder"
            } else {
                "minecraft:calcite"
            }
        }
    };
    let under: &'static str = match s.kind {
        Kind::Iceland => "minecraft:tuff",
        Kind::Yellowstone => "minecraft:diorite",
        Kind::DeadSea => "minecraft:calcite",
    };
    // a pool, or a pool's rim; a pool's edge wobbles (the Dead Sea's lake a lot, a terrace's pool a little)
    let dp = |p: &Pool| {
        let (w, scale) = if s.kind == Kind::DeadSea { (0.3, p.r * 0.7) } else { (0.12, 4.0) };
        let wob = 1.0 + w * ops::fbm(seed ^ 0x6E0B, fx, fz, scale, 2);
        (p.x - fx).hypot(p.z - fz) / (p.r * wob)
    };
    if let Some((p, e)) = s.pools.iter().map(|p| (p, dp(p))).find(|(_, e)| *e < 1.0) {
        let floor = p.level - p.depth;
        // (the ground under the water's floor up to it; the banks above the level cut away)
        for y in (floor - 2).min(g)..floor {
            out.push((y, under));
        }
        let bed: &'static str = match s.kind {
            Kind::DeadSea => "minecraft:calcite",
            Kind::Yellowstone => {
                if e < 0.5 { "minecraft:light_blue_terracotta" } else { "minecraft:calcite" }
            }
            Kind::Iceland => "minecraft:tuff",
        };
        let hot_middle = p.hot && e < 0.45;
        out.push((floor - 1, if hot_middle { "minecraft:magma_block" } else { bed }));
        for y in floor..=p.level {
            out.push((y, if hot_middle { "minecraft:bubble_column[drag=true]" } else { "minecraft:water" }));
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
        let rim = 1.0 + 1.6 / p.r;
        if e < rim {
            low = low.min(p.level);
            if held.is_none_or(|(h, _)| p.level > h.level) {
                held = Some((p, (e - 1.0) / (rim - 1.0)));
            }
        }
    }
    if let Some((p, k)) = held {
        let colour: &'static str = match s.kind {
            Kind::Yellowstone => {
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
            Kind::Iceland => "minecraft:smooth_basalt",
            Kind::DeadSea => {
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
    // a fissure: lava a block under the ground, magma under it
    for (a, b, lvl) in &s.fissures {
        let dl = line_dist([fx, fz], *a, *b);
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
    out.push((g - 1, under));
    out.push((g, top));
    // snow about an Iceland patch's rim
    if s.kind == Kind::Iceland && d > 0.75 && m < -0.1 {
        out.push((g + 1, "minecraft:snow"));
    }
    out
}
