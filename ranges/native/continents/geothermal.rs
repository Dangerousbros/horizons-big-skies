//! Geothermal areas (docs/features-geothermal.md): small, rare patches of hot ground, a few hundred blocks across, one
//! a cell of CELL blocks where the land suits it, built in vanilla blocks by a decoration feature
//! (ranges:ground/geothermal; terrain.rs `geothermal_plan`). By the climate:
//! - Iceland (frozen and cold): basalt, tuff and blackstone ground lifting and falling a block or two, breaking up at
//!   its edge into outcrops, moss and gravel; steaming hot pools (water over magma, bubbling), a little lava in
//!   fissures, a steam vent or two (a signal campfire buried under the ground);
//! - Yellowstone (temperate and warm): white calcite and diorite about one big prismatic spring (deep blue in the
//!   middle, a shallow light shelf, yellow, orange and brown runoff fanning down the slope), travertine terraces below
//!   it where the ground falls (scalloped shelves of shallow pools), a geyser's vent or two and a few smaller pools;
//!   sulfur in the colours where sulfur caves lie under it;
//! - Dead Sea (arid): a white salt flat (calcite, white concrete powder, now and then smooth quartz) about a still
//!   lake, white crust shelves stepping into its edge.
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

/// What a pool is, for its depth and colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Plain,
    /// Yellowstone's big spring: deep blue in the middle, a shallow light shelf about it, coloured runoff beyond.
    Prismatic,
    /// A travertine terrace's lobe: a block of water on calcite; a shelf's lobes run together into a scalloped edge.
    Terrace,
    /// A geyser's vent: a small cone, its water over the ground, bubbling.
    Vent,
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
    /// Iceland's steam vents (a lit signal campfire buried under the ground's top block).
    pub steam: Vec<[f64; 2]>,
    /// The way the ground falls at the prismatic spring, and how strongly (0.3 to 1): its runoff fans that way.
    pub fan: [f64; 3],
}

fn unit(seed: u64, a: i64, b: i64, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0x6E07_4E2A, a as u64, b as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// Whether pool p keeps clear of the others: 3.2 blocks between their edges (room for both rims), unless they are a
/// group's at one level.
fn clear(pools: &[Pool], p: &Pool) -> bool {
    pools.iter().all(|q| (q.group == p.group && q.level == p.level) || (q.x - p.x).hypot(q.z - p.z) > q.r + p.r + 3.2)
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
    // the way the ground falls about a point (over 16 blocks) and by how much; a random way on the level
    let grad = |px: f64, pz: f64| -> ([f64; 2], f64) {
        let h = |dx: f64, dz: f64| f64::from(world.column((px + dx) as i32, (pz + dz) as i32).ground);
        let (gx, gz) = (h(8.0, 0.0) - h(-8.0, 0.0), h(0.0, 8.0) - h(0.0, -8.0));
        let len = gx.hypot(gz);
        if len < 0.3 {
            let a0 = std::f64::consts::TAU * unit(seed, a, b, 8);
            ([a0.cos(), a0.sin()], len)
        } else {
            ([-gx / len, -gz / len], len)
        }
    };
    let inside = |px: f64, pz: f64, pr: f64| (px - x).hypot(pz - z) + pr < r * 0.8;
    // n pools (up to 4n tries) about the patch, radius rmin to rmax (most of them small)
    #[allow(clippy::too_many_arguments)]
    let scatter = |pools: &mut Vec<Pool>, group: &mut u32, n: u64, salt: u64, rmin: f64, rmax: f64, hot: f64, form: Form| {
        let mut placed = 0;
        for k in 0..4 * n {
            if placed >= n {
                break;
            }
            let ang = std::f64::consts::TAU * unit(seed, a, b, salt + k);
            let d = r * 0.72 * unit(seed, a, b, salt + 100 + k).sqrt();
            let pr = rmin + (rmax - rmin) * unit(seed, a, b, salt + 200 + k).powf(1.5);
            let (px, pz) = (x + d * ang.cos(), z + d * ang.sin());
            if !inside(px, pz, pr) {
                continue;
            }
            let (level, depth) = if form == Form::Vent {
                (level_at(px, pz) + 2, 4)
            } else {
                (level_at(px, pz), 1 + (unit(seed, a, b, salt + 300 + k) * 2.0) as i32)
            };
            let p = Pool { x: px, z: pz, r: pr, depth, level, hot: unit(seed, a, b, salt + 400 + k) < hot, form, group: *group };
            if clear(pools, &p) {
                pools.push(p);
                *group += 1;
                placed += 1;
            }
        }
    };
    let mut pools: Vec<Pool> = Vec::new();
    let mut group = 0u32;
    let mut fissures = Vec::new();
    let mut steam = Vec::new();
    let mut fan = [1.0, 0.0, 0.3];
    match kind {
        Kind::DeadSea => {
            // one still lake in the middle, the level at the middle's ground
            let lr = r * (0.35 + 0.15 * unit(seed, a, b, 5));
            pools.push(Pool { x, z, r: lr, depth: 3, level: level_at(x, z), hot: false, form: Form::Plain, group });
        }
        Kind::Yellowstone => {
            // the signature: one big prismatic spring a little up the slope from the middle
            let (dir, len) = grad(x, z);
            let sr = 4.5 + 3.0 * unit(seed, a, b, 20);
            let (sx, sz) = (x - dir[0] * r * 0.15, z - dir[1] * r * 0.15);
            fan = [dir[0], dir[1], (len / 3.0).clamp(0.3, 1.0)];
            let spring_level = level_at(sx, sz);
            pools.push(Pool { x: sx, z: sz, r: sr, depth: 3, level: spring_level, hot: false, form: Form::Prismatic, group });
            group += 1;
            // travertine terraces down the slope below it, where the ground falls 1.5 or more over 16 blocks: shelves
            // of 2 to 4 lobes run together, each shelf a block or more under the one above
            let (mut tx, mut tz) = (sx + dir[0] * (sr * 1.1 + 7.0), sz + dir[1] * (sr * 1.1 + 7.0));
            let (mut tdir, tlen) = grad(tx, tz);
            if tlen >= 1.5 {
                let mut level = spring_level;
                let mut prev_lr = 0.0;
                for k in 0..4 + (unit(seed, a, b, 21) * 4.0) as u64 {
                    let lr = 2.0 + 0.6 * unit(seed, a, b, 1000 + k);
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
                    let n = 2 + (unit(seed, a, b, 1100 + k) * 3.0) as u64;
                    let mut placed = 0;
                    for i in 0..n {
                        let lat = (i as f64 - (n - 1) as f64 / 2.0) * 1.5 * lr + 0.8 * (unit(seed, a, b, 1200 + 8 * k + i) - 0.5);
                        let (px, pz) = (tx - tdir[1] * lat, tz + tdir[0] * lat);
                        let pr = lr * (0.85 + 0.25 * unit(seed, a, b, 1300 + 8 * k + i));
                        // (in the patch, and off the map's streams)
                        if !inside(px, pz, pr) || f64::from(world.column(px as i32, pz as i32).to_water) < pr + 6.0 {
                            continue;
                        }
                        let p = Pool { x: px, z: pz, r: pr, depth: 0, level, hot: false, form: Form::Terrace, group };
                        if clear(&pools, &p) {
                            pools.push(p);
                            placed += 1;
                        }
                    }
                    group += 1;
                    if placed == 0 {
                        break;
                    }
                    prev_lr = lr * 1.1;
                }
            }
            // a geyser's vent or two, and 2 to 5 smaller pools of all sizes
            scatter(&mut pools, &mut group, 1 + (unit(seed, a, b, 22) * 2.0) as u64, 3000, 1.3, 1.6, 1.0, Form::Vent);
            scatter(&mut pools, &mut group, 2 + (unit(seed, a, b, 23) * 4.0) as u64, 4000, 1.5, 4.5, 0.5, Form::Plain);
        }
        Kind::Iceland => {
            scatter(&mut pools, &mut group, 3 + (unit(seed, a, b, 6) * 4.0) as u64, 5000, 1.5, 4.5, 1.0, Form::Plain);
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
            // a steam vent or two, clear of the pools and fissures
            let want = 1 + (unit(seed, a, b, 24) * 2.0) as usize;
            for k in 0..8u64 {
                if steam.len() >= want {
                    break;
                }
                let ang = std::f64::consts::TAU * unit(seed, a, b, 6000 + k);
                let d = r * 0.6 * unit(seed, a, b, 6100 + k).sqrt();
                let v = [x + d * ang.cos(), z + d * ang.sin()];
                if pools.iter().all(|p| (p.x - v[0]).hypot(p.z - v[1]) > p.r + 5.0)
                    && fissures.iter().all(|(p0, p1, _)| line_dist(v, *p0, *p1) > 5.0)
                {
                    steam.push(v);
                }
            }
        }
    }
    Some(Site { x, z, r, kind, ground: g, pools, fissures, steam, fan })
}

/// The sites whose patch may reach block x z.
pub fn sites_near(world: &Arc<World>, x: i32, z: i32) -> Vec<Site> {
    let (cx, cz) = (x.div_euclid(CELL), z.div_euclid(CELL));
    let mut v = Vec::new();
    for dz in -1..=1 {
        for dx in -1..=1 {
            if let Some(s) = site(world, cx + dx, cz + dz)
                && (s.x - f64::from(x)).hypot(s.z - f64::from(z)) < s.r * 1.4 + 4.0
            {
                v.push(s);
            }
        }
    }
    v
}

/// How far block x z is out in a site's patch: under 1 inside (its edge wobbles, Iceland's most).
pub fn reach(seed: u64, s: &Site, x: f64, z: f64) -> f64 {
    let w = if s.kind == Kind::Iceland { 0.3 } else { 0.22 };
    let wob = 1.0 + w * ops::fbm(seed ^ 0x6E08, x, z, 40.0, 2);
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
    // the patch's ragged edge: 0 inside it, rising to 1 at the very edge (Iceland's the outer 15 to 25 blocks, the
    // others' the outer fifth)
    let feather = if s.kind == Kind::Iceland {
        1.0 - (1.0 - d) * s.r / (15.0 + 10.0 * (0.5 + 0.5 * m).clamp(0.0, 1.0))
    } else {
        (d - 0.8) / 0.2
    };
    let inner = feather <= 0.0 || speck > feather;
    let top: &'static str = match s.kind {
        Kind::Iceland => {
            if sulfur && n > 0.35 && d < 0.6 {
                "minecraft:sulfur"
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
    // a pool, or a pool's rim; a pool's edge wobbles (the Dead Sea's lake a lot, the prismatic spring least)
    let dp = |p: &Pool| {
        let (w, scale) = match (s.kind, p.form) {
            (Kind::DeadSea, _) => (0.3, p.r * 0.7),
            (_, Form::Prismatic) => (0.08, 6.0),
            _ => (0.12, 4.0),
        };
        let wob = 1.0 + w * ops::fbm(seed ^ 0x6E0B, fx, fz, scale, 2);
        (p.x - fx).hypot(p.z - fz) / (p.r * wob)
    };
    if let Some((p, e)) = s.pools.iter().map(|p| (p, dp(p))).find(|(_, e)| *e < 1.0) {
        let mut depth = p.depth;
        if p.form == Form::Prismatic {
            // deep in the middle, a shallow light shelf about it
            depth = if e < 0.5 {
                3
            } else if e < 0.72 {
                1
            } else {
                0
            };
        }
        if s.kind == Kind::DeadSea {
            // white crust shelves stepping into the lake: flush with the water, a block of water over crust inside them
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
        let floor = p.level - depth;
        // (the ground under the water's floor up to it; the banks above the level cut away)
        for y in (floor - 2).min(g)..floor {
            out.push((y, under));
        }
        let bed: &'static str = match (s.kind, p.form) {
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
        // (the Dead Sea's lake wobbles by 0.3 over about 0.7 of its radius, which can thin a 1.6-block band under a
        // block where the wobble falls fast: its water then stepped past the rim, at 3435 96 5445 on 20261112)
        let rim = 1.0 + if s.kind == Kind::DeadSea { 3.2 } else { 1.6 } / p.r;
        if e < rim {
            low = low.min(p.level);
            if held.is_none_or(|(h, _)| p.level > h.level) {
                held = Some((p, (e - 1.0) / (rim - 1.0)));
            }
        }
    }
    if let Some((p, k)) = held {
        let colour: &'static str = match s.kind {
            Kind::Yellowstone => match p.form {
                Form::Prismatic => {
                    if sulfur && n > 0.2 { "minecraft:sulfur" } else { "minecraft:yellow_terracotta" }
                }
                // travertine: the shelf's lip cream against the white ground, flecked orange
                Form::Terrace | Form::Vent => {
                    if speck < 0.1 {
                        "minecraft:orange_terracotta"
                    } else if k > 0.45 {
                        "minecraft:white_terracotta"
                    } else {
                        "minecraft:calcite"
                    }
                }
                Form::Plain => {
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
            },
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
    // a steam vent: a lit signal fire (over hay, for the tall smoke) under the ground's top block, gravel about it
    let steam = s.steam.iter().map(|v| (v[0] - fx).hypot(v[1] - fz)).fold(f64::MAX, f64::min);
    if steam < 0.75 {
        out.push((g - 3, under));
        out.push((g - 2, "minecraft:hay_block"));
        out.push((g - 1, "minecraft:campfire[lit=true,signal_fire=true]"));
        out.push((g, "minecraft:tuff"));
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
    // the prismatic spring's runoff: yellow, orange and brown bands out from its rim, fanning down the slope
    if s.kind == Kind::Yellowstone
        && let Some(p) = s.pools.iter().find(|p| p.form == Form::Prismatic)
    {
        let (vx, vz) = (fx - p.x, fz - p.z);
        let dist = vx.hypot(vz);
        let beyond = dist - (p.r + 1.6);
        if beyond >= 0.0 {
            let c = ((vx * s.fan[0] + vz * s.fan[1]) / dist.max(1e-6)).max(0.0);
            let ext = p.r * (0.5 + 2.5 * s.fan[2] * c.powf(1.5)) * (1.0 + 0.35 * ops::fbm(seed ^ 0x6E0F, fx, fz, 5.0, 2));
            let t = beyond / ext.max(0.5);
            if t < 1.0 && !(t > 0.7 && speck < (t - 0.7) / 0.3) {
                let band = if t < 0.3 {
                    if sulfur && n > 0.2 { "minecraft:sulfur" } else { "minecraft:yellow_terracotta" }
                } else if t < 0.65 {
                    "minecraft:orange_terracotta"
                } else {
                    "minecraft:brown_terracotta"
                };
                out.push((g - 1, under));
                out.push((g, band));
                return out;
            }
        }
    }
    // the ground; Iceland's lifting or falling a block or two, and breaking up at its edge into outcrops of its rock
    // (some a block proud), moss and gravel, and the land about it
    let mut top = top;
    let mut h = 0;
    if s.kind == Kind::Iceland {
        if feather > 0.0 {
            let o = ops::fbm(seed ^ 0x6E0D, fx, fz, 5.0, 2);
            let th = -0.25 + feather;
            if o > th {
                if o > th + 0.3 {
                    h = 1;
                }
            } else if ops::fbm(seed ^ 0x6E10, fx, fz, 9.0, 2) > -0.2 + 0.9 * feather || speck < 0.12 * (1.0 - feather) {
                top = if m > 0.0 { "minecraft:moss_block" } else { "minecraft:gravel" };
            } else {
                return out;
            }
        } else {
            h = (1.7 * ops::fbm(seed ^ 0x6E0C, fx, fz, 18.0, 2)).round() as i32;
        }
        if steam < 2.5 {
            top = if speck < 0.5 { "minecraft:gravel" } else { "minecraft:tuff" };
        }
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
