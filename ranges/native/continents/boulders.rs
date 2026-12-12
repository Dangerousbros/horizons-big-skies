//! Boulders that read at walking scale (docs/small-scale.md, item 1), built at decoration (detail.rs). They replace
//! the landforms' three vanilla blobs a chunk (cobblestone lumps a block or two high, only inside a boulder field's
//! 10-18 blocks), which were too small, too few and all alike to be seen from where you stand.
//!
//! - Strews: on a BOULDER_CELL grid each cell holds a few boulders or none, by a strew field (clusters a couple of
//!   hundred blocks across), the country (open grass and cold ground most, woods less, jungles and deserts little, no
//!   wetlands nor shores) and the landforms' boulder fields, tors and erratics (`landform::scatter`) which gather more
//!   about them. Most are small, a block or two of a stone half sunk in the turf; a few stand 3-4.
//! - Erratics: on an ERRATIC_CELL grid, now and then a lone big boulder (4-7 blocks out of the ground) on open
//!   ground, of a rock foreign to the country about it (carried there by the ice), perched a little so its foot is
//!   undercut, moss on its top where the climate is wet enough.
//! - Each is a lumpy ellipsoid on a random heading, sunk into the ground; its rock by region and climate (stone,
//!   andesite, granite, diorite, tuff; deepslate in the cold; sandstone in the dry country; basalt and tuff in the
//!   volcanic), weathered to cobblestone in patches, mossy cobblestone and moss carpet on its wet (north) side and
//!   top where it is humid.
//!
//! Every boulder comes from the map alone (its cell, the map's columns, the stands), so each chunk builds the same
//! boulder's own part of it; the blocks fill from the generated ground up, never into water, and only through air
//! and plants.
use super::{Column, DRY, World, ecology, ops};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

/// The strews' grid and the erratics' (blocks).
pub const BOULDER_CELL: i32 = 20;
pub const ERRATIC_CELL: i32 = 64;
/// No boulder reaches further than this from its middle (blocks).
pub const MAX_REACH: f64 = 8.0;
/// Boulders a strew cell holds, expected: STREW.0 everywhere the country allows, up to STREW.0 + STREW.1 in a strew.
const STREW: (f64, f64) = (0.22, 1.7);
/// The strew field's period (blocks): the clusters' size.
const STREW_PERIOD: f64 = 230.0;
/// The share of erratic cells with an erratic, on open ground in full.
const ERRATIC_CHANCE: f64 = 0.6;

/// One boulder: its middle (x z), the map's ground there, its body's middle (y), its radii along and across its
/// heading and up, its heading, its rock and its weathered rock, how mossy it is, and whether it is an erratic.
#[derive(Clone, Debug)]
pub struct Boulder {
    pub x: f64,
    pub z: f64,
    pub base: f64,
    pub cy: f64,
    pub r: [f64; 3],
    pub dir: [f64; 2],
    pub seed: u64,
    pub rock: &'static str,
    pub weathered: &'static str,
    pub moss: f64,
    pub erratic: bool,
}

impl Boulder {
    /// How far its body reaches from its middle (blocks).
    pub fn reach(&self) -> f64 {
        self.r[0].max(self.r[1]) * 1.25
    }

    /// How high it stands over the map's ground at its middle (blocks).
    pub fn height(&self) -> f64 {
        self.cy + self.r[2] - self.base
    }

    /// Its body over block column x z: (bottom, top), absolute heights; None off it.
    pub fn span(&self, x: f64, z: f64) -> Option<(f64, f64)> {
        let (dx, dz) = (x - self.x, z - self.z);
        let (u, v) = (dx * self.dir[0] + dz * self.dir[1], -dx * self.dir[1] + dz * self.dir[0]);
        // lumps: the outline and the top bulge and dip by a noise on the boulder's own surface
        let lump = 0.22 * ops::perlin(self.seed, u / 1.9 + 7.3, v / 1.9 - 2.1);
        let d2 = (u / self.r[0]).powi(2) + (v / self.r[1]).powi(2);
        let k = 1.0 + lump;
        if d2 >= k * k {
            return None;
        }
        let h = self.r[2] * (1.0 - d2 / (k * k)).sqrt() * (1.0 + 0.5 * lump);
        // (a flatter underside: it rests on its broad side)
        Some((self.cy - 0.7 * h, self.cy + h))
    }

    /// The block at x y z of its body (on the column's top `top`, its highest block, and whether x z faces north).
    pub fn block(&self, x: i32, y: i32, z: i32, top: bool) -> &'static str {
        let (fx, fy, fz) = (f64::from(x), f64::from(y), f64::from(z));
        let patch = ops::perlin(self.seed ^ 0x5EED, fx / 2.6 + fy * 0.37, fz / 2.6 - fy * 0.29);
        // the wet side: north of its middle, and its top
        let north = (self.z - fz - 0.5) / self.r[1].max(self.r[0]);
        let wet = self.moss * (if top { 0.8 } else { 0.0 } + north.clamp(0.0, 1.0) + 0.15);
        if wet > 0.45 && patch > 0.35 - 0.5 * wet {
            return "minecraft:mossy_cobblestone";
        }
        if patch < -0.3 {
            return self.weathered;
        }
        self.rock
    }

    /// Whether moss carpet lies on its top at x z.
    pub fn carpet(&self, x: i32, z: i32) -> bool {
        self.moss > 0.55 && ops::perlin(self.seed ^ 0xCA4E, f64::from(x) / 2.2, f64::from(z) / 2.2) > 0.5 - 0.6 * self.moss
    }
}

/// A uniform 0..1 from the seed, a cell and a salt.
fn unit(seed: u64, i: i64, j: i64, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0xB0_1D_E5, i as u64, j as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// How much a biome holds boulders (0 none: wetlands, shores, the sea).
fn country(name: &str) -> f64 {
    let n = name.trim_start_matches("minecraft:").trim_start_matches("ranges:");
    if ["swamp", "mangrove", "beach", "river", "ocean", "mushroom", "shore"].iter().any(|w| n.contains(w)) {
        0.0
    } else if ["plains", "meadow", "grove", "snowy_slopes", "windswept", "tundra", "stony"].iter().any(|w| n.contains(w)) {
        1.0
    } else if n.contains("taiga") {
        0.8
    } else if n.contains("savanna") {
        0.5
    } else if n.contains("jungle") || n.contains("bamboo") {
        0.22
    } else if n.contains("desert") || n.contains("badlands") {
        0.28
    } else {
        // the woods (forest, birch, dark, cherry, pale garden) and the rest
        0.55
    }
}

/// The rock of the country at a map point (an index into a suite by a slow region field), and its weathered rock;
/// `foreign`: an erratic's, another of the suite.
pub fn rock(world: &World, c: &Column, px: f64, pz: f64, foreign: bool) -> (&'static str, &'static str) {
    const TEMPERATE: [(&str, &str); 5] = [
        ("minecraft:stone", "minecraft:cobblestone"),
        ("minecraft:andesite", "minecraft:cobblestone"),
        ("minecraft:granite", "minecraft:cobblestone"),
        ("minecraft:tuff", "minecraft:cobblestone"),
        ("minecraft:diorite", "minecraft:cobblestone"),
    ];
    const COLD: [(&str, &str); 5] = [
        ("minecraft:stone", "minecraft:cobblestone"),
        ("minecraft:andesite", "minecraft:cobblestone"),
        ("minecraft:deepslate", "minecraft:cobbled_deepslate"),
        ("minecraft:granite", "minecraft:cobblestone"),
        ("minecraft:diorite", "minecraft:cobblestone"),
    ];
    const DRY_ROCK: [(&str, &str); 3] = [
        ("minecraft:sandstone", "minecraft:smooth_sandstone"),
        ("minecraft:granite", "minecraft:cobblestone"),
        ("minecraft:sandstone", "minecraft:sandstone"),
    ];
    const VOLCANIC: [(&str, &str); 3] = [
        ("minecraft:basalt", "minecraft:smooth_basalt"),
        ("minecraft:tuff", "minecraft:cobbled_deepslate"),
        ("minecraft:smooth_basalt", "minecraft:basalt"),
    ];
    let suite: &[(&str, &str)] = if super::landform::volcanic(world.seed, px, pz, f64::from(c.temperature)) {
        &VOLCANIC
    } else if ecology::arid(c) {
        &DRY_ROCK
    } else if ecology::class(c) <= 1 {
        &COLD
    } else {
        &TEMPERATE
    };
    let region = 0.5 + 0.5 * ops::fbm(world.seed ^ 0xB0C4, px, pz, 1700.0, 2).clamp(-1.0, 1.0);
    let mut i = ((region * suite.len() as f64) as usize).min(suite.len() - 1);
    if foreign {
        i = (i + 1 + (ops::mix(&[world.seed, px as u64, pz as u64]) % (suite.len() as u64 - 1)) as usize) % suite.len();
    }
    suite[i]
}

/// Whether a boulder of this reach may lie at block x z, and the map's column there: dry land clear of the water and
/// the sea, not steep, its rim's ground within its reach of its middle's (not over a cliff's edge), off a geothermal
/// patch.
fn ground_ok(world: &Arc<World>, x: f64, z: f64, reach: f64, steep: f32) -> Option<Column> {
    let c = world.cached_column(x as i32, z as i32);
    let wet = |c: &Column| c.water > DRY || c.ground < ecology::SEA + 1.0;
    // (none on a tropical island: the hot country's boulders are terracotta, red lumps on the sand and grass)
    // (nor on a volcano's cone, peaks.rs)
    if wet(&c) || c.isle || c.peak == 2 || c.slope > steep || f64::from(c.to_water) < reach + 2.0 || f64::from(c.to_sea) < reach + 4.0 {
        return None;
    }
    for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let e = world.cached_column((x + dx * reach) as i32, (z + dz * reach) as i32);
        if wet(&e) || (e.ground - c.ground).abs() as f64 > reach.max(2.0) {
            return None;
        }
    }
    if super::detail::geo_near(world, x as i32, z as i32) && super::geothermal::at(world, x as i32, z as i32).is_some()
        || super::glaciers::ice(world, x as i32, z as i32).0 > 0.0
    {
        return None;
    }
    Some(c)
}

/// The boulders of strew cell i j (erratic: of erratic cell i j).
fn make(world: &Arc<World>, erratic: bool, i: i64, j: i64) -> Vec<Boulder> {
    let seed = world.seed;
    let size = f64::from(if erratic { ERRATIC_CELL } else { BOULDER_CELL });
    let salt = if erratic { 0xE4A7 } else { 0xB0 };
    let (cx, cz) = ((i as f64 + 0.5) * size, (j as f64 + 0.5) * size);
    let st = ecology::stand(world, cx as i32, cz as i32);
    let Some(b) = st.biome else { return Vec::new() };
    let w = country(ecology::NAMES[b]);
    if w <= 0.0 {
        return Vec::new();
    }
    let (px, pz) = world.map_point(cx as i32, cz as i32);
    let mut out = Vec::new();
    if erratic {
        // a lone big one, on open ground (out of the groves)
        let open = 1.0 - f64::from(st.grove);
        if unit(seed, i, j, salt) > ERRATIC_CHANCE * w * open {
            return out;
        }
        let x = (i as f64 + 0.2 + 0.6 * unit(seed, i, j, salt + 1)) * size;
        let z = (j as f64 + 0.2 + 0.6 * unit(seed, i, j, salt + 2)) * size;
        let ry = 3.0 + 1.8 * unit(seed, i, j, salt + 3);
        let rx = ry * (1.05 + 0.5 * unit(seed, i, j, salt + 4));
        let rz = rx * (0.65 + 0.3 * unit(seed, i, j, salt + 5));
        let reach = rx.max(rz) * 1.25;
        let Some(c) = ground_ok(world, x, z, reach, 0.45) else { return out };
        let (rock, weathered) = rock(world, &c, px, pz, true);
        out.push(boulder(world, &c, [x, z], [rx, rz, ry], 0.15 + 0.25 * unit(seed, i, j, salt + 6), rock, weathered, true, ops::mix(&[seed, i as u64, j as u64, salt])));
        return out;
    }
    // a strew: the field, the country, and more about the landforms' boulder fields, tors and erratics
    let strew = super::smooth(-0.12, 0.38, ops::fbm(seed ^ 0xB057, cx, cz, STREW_PERIOD, 2));
    let gather = f64::from(super::landform::scatter(world, px, pz));
    let cold = if st.snowy || ecology::class(&world.cached_column(cx as i32, cz as i32)) <= 1 { 1.25 } else { 1.0 };
    let expect = w * cold * (STREW.0 + STREW.1 * strew) * (1.0 + 2.0 * gather) * (1.0 - 0.45 * f64::from(st.grove));
    let n = (expect + unit(seed, i, j, salt)).floor() as i64;
    for k in 0..n.min(5) {
        let s = salt + 16 * (k as u64 + 1);
        let x = (i as f64 + unit(seed, i, j, s)) * size;
        let z = (j as f64 + unit(seed, i, j, s + 1)) * size;
        // most small, a few big: the vertical radius from 0.75 to 3.35
        let size_k = unit(seed, i, j, s + 2).powf(1.3);
        let ry = 0.75 + 2.6 * size_k;
        let rx = ry * (1.1 + 0.6 * unit(seed, i, j, s + 3));
        let rz = rx * (0.6 + 0.4 * unit(seed, i, j, s + 4));
        let reach = rx.max(rz) * 1.25;
        let Some(c) = ground_ok(world, x, z, reach, 0.65) else { continue };
        let (rock, weathered) = rock(world, &c, px, pz, false);
        // sunk: from half its height to nearly none (the big ones less), but standing a block and a bit out of the
        // ground
        let sink = ((-0.5 + 0.45 * unit(seed, i, j, s + 5)) * (1.0 - 0.5 * size_k)).max(1.3 / ry - 1.0);
        out.push(boulder(world, &c, [x, z], [rx, rz, ry], sink, rock, weathered, false, ops::mix(&[seed, i as u64, j as u64, s])));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn boulder(
    world: &Arc<World>,
    c: &Column,
    [x, z]: [f64; 2],
    r: [f64; 3],
    sink: f64,
    rock: &'static str,
    weathered: &'static str,
    erratic: bool,
    seed: u64,
) -> Boulder {
    let a = (seed >> 20) as f64 / (1u64 << 44) as f64 * std::f64::consts::TAU;
    let base = f64::from(c.ground);
    // moss: the wet and temperate (none in the dry nor the frozen), more in the woods
    let class = ecology::class(c);
    let moss = if ecology::arid(c) || class == 0 {
        0.0
    } else {
        super::smooth(-0.15, 0.35, f64::from(c.humidity)) * if class == 1 { 0.6 } else { 1.0 }
            + 0.25 * f64::from(ecology::stand(world, x as i32, z as i32).grove)
    };
    Boulder { x, z, base, cy: base + sink * r[2], r, dir: [a.cos(), a.sin()], seed, rock, weathered, moss, erratic }
}

type Cache = HashMap<(u64, bool, i64, i64), Rc<Vec<Boulder>>>;
thread_local! {
    static CELLS: RefCell<Cache> = RefCell::new(HashMap::new());
}

fn cell(world: &Arc<World>, erratic: bool, i: i64, j: i64) -> Rc<Vec<Boulder>> {
    let key = (world.seed, erratic, i, j);
    if let Some(v) = CELLS.with(|c| c.borrow().get(&key).cloned()) {
        return v;
    }
    let v = Rc::new(make(world, erratic, i, j));
    CELLS.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 20_000 {
            c.clear();
        }
        c.insert(key, v.clone());
    });
    v
}

/// The boulders reaching into the block square x0..=x1, z0..=z1.
pub fn near(world: &Arc<World>, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<Boulder> {
    let mut out = Vec::new();
    for (erratic, size) in [(false, BOULDER_CELL), (true, ERRATIC_CELL)] {
        let m = MAX_REACH as i32 + 1;
        for j in ((z0 - m).div_euclid(size))..=((z1 + m).div_euclid(size)) {
            for i in ((x0 - m).div_euclid(size))..=((x1 + m).div_euclid(size)) {
                for b in cell(world, erratic, i64::from(i), i64::from(j)).iter() {
                    let r = b.reach();
                    if b.x + r >= f64::from(x0) && b.x - r <= f64::from(x1 + 1) && b.z + r >= f64::from(z0) && b.z - r <= f64::from(z1 + 1) {
                        out.push(b.clone());
                    }
                }
            }
        }
    }
    out
}

/// The blocks of the boulders in the chunk whose corner is x0 z0, given each column's ground (the top solid block's
/// y; None where the column is water) and whether a block is open (air or a plant).
pub fn build(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    ground: &mut dyn FnMut(i32, i32) -> Option<i32>,
    open: &mut dyn FnMut([i32; 3]) -> bool,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    let boulders = near(world, x0, z0, x0 + 15, z0 + 15);
    if boulders.is_empty() {
        return;
    }
    for lz in 0..16 {
        for lx in 0..16 {
            let (x, z) = (x0 + lx, z0 + lz);
            let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            let spans: Vec<(&Boulder, f64)> =
                boulders.iter().filter_map(|b| b.span(fx, fz).map(|(_, t)| (b, t))).collect();
            if spans.is_empty() {
                continue;
            }
            let Some(g) = ground(x, z) else { continue };
            // the highest of the boulders over the column decides its blocks (where two meet, they merge)
            let (b, top) = spans.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            let hi = (top - 0.5).floor() as i32;
            if hi <= g {
                continue;
            }
            // an erratic perches: under its rim, where its underside stands clear of the ground, a gap (no gap under
            // a strew's stones, which sit in the turf)
            let bottom = b.span(fx, fz).map_or(f64::MIN, |s| s.0);
            let lo = if b.erratic && bottom > f64::from(g) + 1.5 { (bottom + 0.5).floor() as i32 } else { g + 1 };
            if lo > hi {
                continue;
            }
            for y in lo..=hi {
                if !open([x, y, z]) {
                    break;
                }
                out.push(([x, y, z], b.block(x, y, z, y == hi)));
            }
            if b.carpet(x, z) && open([x, hi + 1, z]) {
                out.push(([x, hi + 1, z], "minecraft:moss_carpet"));
            }
        }
    }
}
