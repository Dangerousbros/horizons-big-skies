//! The deep tier: the fantasy caves (docs/caves.md), under the hand-over band (caves/mod.rs `tier_weight`), every
//! block of them between FLOOR and TOP. Each is a site on a grid of CELL-block cells, chosen once from the map over it
//! (its ground, climate and water) and kept, and wholly inside its own cell, so a chunk asks only the cells it lies in.
//!
//! - **Rivers** (`river.rs`): a tunnel with a channel of still water drawn running (flow.rs) and real flowing water at
//!   its cascades, written settled; a spring out of the rock at its head, a sump at its foot.
//! - **Regions** (`region.rs`): lush, crystal and mushroom cave biomes hundreds of blocks across, and copper works round
//!   every trial chamber, restyling vanilla's own caves in them, each (but copper) with a colossal cavern at its heart
//!   (`cavern.rs`). They are not sites on the cell grid; the grid keeps the rivers and the rifts.
//! - **Deep dark rifts** (`variants.rs`): only where vanilla's own deep dark lies.
//!
//! Everything is vanilla blocks; no biome changes (so no spawn list changes), no container, spawner, golem, shrieker or
//! catalyst; copper ore only in copper caves, at most the vanilla copper about it; budding amethyst capped; ancient
//! cities and trial chambers kept clear (their starts worked out from the seed as vanilla places them), and every
//! structure piece's box kept out, with water kept 3 blocks off it (so no structure's corridor opens on a river).

pub mod cavern;
pub mod machine;
pub mod pools;
pub mod region;
pub mod river;
pub mod rooms;
pub mod settle;
pub mod slag;
pub mod variants;

use super::super::{World, ops};
use super::{Cell, Chunk, Kind, Sense, Site};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The cells the sites are chosen on (blocks; a tile's 16,384 is a whole number of them).
pub const CELL: f64 = 512.0;
/// The share of cells that hold a site (before the map turns some down).
pub const SHARE: f64 = 1.0;
/// The highest block a deep site sets (under the band's foot, y -8, with a block of rock between).
pub const TOP: i32 = -10;
/// The lowest air or water a deep site makes: vanilla's aquifers hold lava under y -54.
pub const FLOOR: i32 = -53;
/// How far (blocks) every column a site reaches keeps from the sea (fill_proto floods and walls the caves beside it).
pub const SEA_CLEAR: f32 = 48.0;
/// How far a site keeps from a trial chamber's start (blocks, besides its own reach), and from an ancient city's.
pub const TRIAL_CLEAR: f64 = 100.0;
pub const CITY_CLEAR: f64 = 64.0 + 128.0;
/// Water is kept this many blocks off any structure piece's box (it is rock there instead): a mineshaft's piece is not
/// built where liquid touches the block round its box, so one block of rock between is enough, and this keeps two.
pub const DRY_OF_STRUCTURES: i32 = 2;

/// The deep tier's kinds (caves/mod.rs `Kind::Deep(n)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    River = 1,
    Crystal = 2,
    Mushroom = 3,
    Copper = 4,
    Lush = 5,
    Dark = 6,
}

impl Type {
    pub fn kind(self) -> Kind {
        Kind::Deep(self as u8)
    }
    pub fn name(self) -> &'static str {
        match self {
            Type::River => "river",
            Type::Crystal => "crystal",
            Type::Mushroom => "mushroom",
            Type::Copper => "copper",
            Type::Lush => "lush",
            Type::Dark => "dark",
        }
    }
    pub const ALL: [Type; 6] = [Type::River, Type::Crystal, Type::Mushroom, Type::Copper, Type::Lush, Type::Dark];
}

/// What a site puts at a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Put {
    /// This block, whatever is there.
    Set(&'static str),
    /// This block where there is air or a fluid (a wall closed, a fluid kept out); the ground left as it is.
    Seal(&'static str),
    /// This block where there is a fluid only (no vanilla water or lava runs into the cave).
    Damp(&'static str),
    /// This block where there is solid ground only (a wall's face lined, a vanilla cave left open).
    Coat(&'static str),
}

impl Put {
    pub fn block(self) -> &'static str {
        match self {
            Put::Set(b) | Put::Seal(b) | Put::Damp(b) | Put::Coat(b) => b,
        }
    }
}

/// A site's plan.
#[derive(Clone)]
pub enum Plan {
    River(Arc<river::River>),
    Dark(Arc<variants::Rift>),
}

/// A deep site: its kind, its box (inclusive), and its plan.
#[derive(Clone)]
pub struct Deep {
    pub ty: Type,
    pub min: [i32; 3],
    pub max: [i32; 3],
    pub plan: Plan,
}

impl Deep {
    /// What the site puts in column x z (y and what), in any order.
    pub fn column(&self, x: i32, z: i32, out: &mut Vec<(i32, Put)>) {
        match &self.plan {
            Plan::River(p) => p.column(x, z, out),
            Plan::Dark(p) => p.column(x, z, out),
        }
    }

    fn covers(&self, x: i32, z: i32) -> bool {
        x >= self.min[0] && x <= self.max[0] && z >= self.min[2] && z <= self.max[2]
    }

    pub fn site(&self) -> Site {
        Site { kind: self.ty.kind(), min: self.min, max: self.max }
    }
}

// ---- small tools ----------------------------------------------------------------------------------------------------

pub(crate) fn unit(seed: u64, i: i64, j: i64, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0xDEE9_CA7E, i as u64, j as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// A hash of a block in [0, 1).
pub(crate) fn hash3(seed: u64, x: i32, y: i32, z: i32, salt: u64) -> f64 {
    let h = ops::mix(&[seed ^ 0xB10C, x as u64, y as u64, z as u64, salt]);
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth 3-D value noise (about -1..1), features about `period` blocks across.
pub(crate) fn noise3(seed: u64, x: f64, y: f64, z: f64, period: f64) -> f64 {
    let (x, y, z) = (x / period, y / period, z / period);
    let (xf, yf, zf) = (x.floor(), y.floor(), z.floor());
    let (xi, yi, zi) = (xf as i64, yf as i64, zf as i64);
    let fade = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v, w) = (fade(x - xf), fade(y - yf), fade(z - zf));
    let at = |i: i64, j: i64, k: i64| {
        (ops::mix(&[seed ^ 0x3D_0153, i as u64, j as u64, k as u64]) >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    };
    let lerp = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let x00 = lerp(at(xi, yi, zi), at(xi + 1, yi, zi), u);
    let x10 = lerp(at(xi, yi + 1, zi), at(xi + 1, yi + 1, zi), u);
    let x01 = lerp(at(xi, yi, zi + 1), at(xi + 1, yi, zi + 1), u);
    let x11 = lerp(at(xi, yi + 1, zi + 1), at(xi + 1, yi + 1, zi + 1), u);
    lerp(lerp(x00, x10, v), lerp(x01, x11, v), w)
}

/// Two octaves of `noise3`.
pub(crate) fn fbm3(seed: u64, x: f64, y: f64, z: f64, period: f64) -> f64 {
    (noise3(seed, x, y, z, period) * 2.0 + noise3(seed ^ 0x55, x, y, z, period * 0.5)) / 3.0
}

/// A block state's name made once and kept (a site's few states with properties).
pub(crate) fn state(s: String) -> &'static str {
    static KEPT: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = kept.get_or_insert_with(HashMap::new);
    if let Some(s) = kept.get(&s) {
        return s;
    }
    let leaked: &'static str = Box::leak(s.clone().into_boxed_str());
    kept.insert(s, leaked);
    leaked
}

/// The copper stages, unwaxed (`waxed` false) or waxed, as a block name's prefix ("", "exposed_", ...).
pub(crate) const STAGES: [&str; 4] = ["", "exposed_", "weathered_", "oxidized_"];

/// A copper block's name at a stage (0..4), waxed or not: `copper("cut_copper", 2, true)` is
/// "minecraft:waxed_weathered_cut_copper". (Names whose unoxidized form starts "copper_" or is "lightning_rod" take the
/// stage before them the same way.)
pub(crate) fn copper(base: &str, stage: usize, waxed: bool) -> &'static str {
    let w = if waxed { "waxed_" } else { "" };
    state(format!("minecraft:{w}{}{base}", STAGES[stage.min(3)]))
}

/// A site's planned blocks about a chunk (its columns and a ring of `pad` round them), for the decoration: what the
/// site put at a block (the last put at a height, as the fill does).
pub(crate) struct Planned {
    cols: HashMap<(i32, i32), Vec<(i32, Put)>>,
}

impl Planned {
    pub(crate) fn new(site: &Deep, x0: i32, z0: i32, pad: i32) -> Self {
        let mut cols = HashMap::new();
        for z in (z0 - pad).max(site.min[2])..=(z0 + 15 + pad).min(site.max[2]) {
            for x in (x0 - pad).max(site.min[0])..=(x0 + 15 + pad).min(site.max[0]) {
                let mut out = Vec::new();
                site.column(x, z, &mut out);
                if !out.is_empty() {
                    cols.insert((x, z), out);
                }
            }
        }
        Planned { cols }
    }

    pub(crate) fn at(&self, [x, y, z]: [i32; 3]) -> Option<&'static str> {
        self.cols.get(&(x, z))?.iter().rev().find(|(py, _)| *py == y).map(|(_, p)| p.block())
    }

    /// The columns planned in the chunk at x0 z0 (and their puts).
    pub(crate) fn in_chunk(&self, x0: i32, z0: i32) -> impl Iterator<Item = (i32, i32, &Vec<(i32, Put)>)> {
        self.cols.iter().filter(move |((x, z), _)| *x >= x0 && *x < x0 + 16 && *z >= z0 && *z < z0 + 16).map(|((x, z), v)| (*x, *z, v))
    }
}

/// The six neighbours: offset and the facing of a thing set on the far side of that neighbour (from it toward the
/// block): the neighbour under a block is what a thing facing up stands on.
pub(crate) const SIDES: [([i32; 3], &str); 6] = [
    ([0, -1, 0], "up"),
    ([0, 1, 0], "down"),
    ([1, 0, 0], "west"),
    ([-1, 0, 0], "east"),
    ([0, 0, 1], "north"),
    ([0, 0, -1], "south"),
];

thread_local! {
    static WHY: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
}

/// A plan turned down, and why (the census reads it).
pub(crate) fn no<T>(why: &'static str) -> Option<T> {
    WHY.set(why);
    None
}

pub(crate) fn add(p: [i32; 3], d: [i32; 3]) -> [i32; 3] {
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

// ---- what vanilla puts under a column (its cave biomes, its structures) -------------------------------------------

/// Vanilla's cave biome at height y under a column of the map (biome_parameters/overworld.json, 26.3: the depth is
/// (ground - y) / 128 on the map, its offset being the ground's), or None for the column's own surface biome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    Lush,
    Dripstone,
    Sulfur,
    DeepDark,
}

pub fn vanilla_under(c: &super::super::Column, y: f64) -> Option<Under> {
    let depth = (f64::from(c.ground) - y) / 128.0;
    let (cont, ero, weird, hum) = (c.continentalness, c.erosion, c.weirdness, c.humidity);
    // (the deep dark beats the surface entries, depth 1, past depth 1.05 + 5e², e the erosion over -0.375)
    let e = (f64::from(ero) + 0.375).max(0.0);
    if depth > 1.05 + 5.0 * e * e {
        return Some(Under::DeepDark);
    }
    if !(0.2..=0.9).contains(&depth) {
        return None;
    }
    if (-0.19..=0.55).contains(&cont) && ero >= 0.45 && (-1.1..=-0.85).contains(&weird) {
        return Some(Under::Sulfur);
    }
    if cont >= 0.8 {
        return Some(Under::Dripstone);
    }
    if hum >= 0.7 {
        return Some(Under::Lush);
    }
    None
}

/// Java's `Random`, for working out where vanilla's random-spread structures start.
struct JavaRandom(u64);

impl JavaRandom {
    const MASK: u64 = (1 << 48) - 1;
    fn new(seed: i64) -> Self {
        JavaRandom((seed as u64 ^ 0x5DEE_CE66D) & Self::MASK)
    }
    fn next(&mut self, bits: u32) -> i32 {
        self.0 = (self.0.wrapping_mul(0x5DEE_CE66D).wrapping_add(0xB)) & Self::MASK;
        (self.0 >> (48 - bits)) as i64 as i32
    }
    fn next_int(&mut self, bound: i32) -> i32 {
        if bound & bound.wrapping_neg() == bound {
            return ((i64::from(bound) * i64::from(self.next(31))) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let val = bits % bound;
            if bits.wrapping_sub(val).wrapping_add(bound - 1) >= 0 {
                return val;
            }
        }
    }
}

/// The chunk a random-spread structure set may start in, in region (rx, rz) (`RandomSpreadStructurePlacement`,
/// linear spread): vanilla's own sum, so the answer is the game's.
pub fn spread_start(seed: i64, spacing: i32, separation: i32, salt: i32, rx: i32, rz: i32) -> (i32, i32) {
    let s = i64::from(rx)
        .wrapping_mul(341_873_128_712)
        .wrapping_add(i64::from(rz).wrapping_mul(132_897_987_541))
        .wrapping_add(seed)
        .wrapping_add(i64::from(salt));
    let mut r = JavaRandom::new(s);
    let limit = spacing - separation;
    let ox = r.next_int(limit);
    let oz = r.next_int(limit);
    (rx * spacing + ox, rz * spacing + oz)
}

/// The middles (block x z) of every start of a random-spread set within `r` of a box (x0 z0 .. x1 z1).
pub fn spread_starts(seed: i64, (spacing, separation, salt): (i32, i32, i32), [x0, z0, x1, z1]: [f64; 4], r: f64) -> Vec<[f64; 2]> {
    let span = f64::from(spacing * 16);
    let (rx0, rx1) = (((x0 - r) / span).floor() as i32 - 1, ((x1 + r) / span).floor() as i32 + 1);
    let (rz0, rz1) = (((z0 - r) / span).floor() as i32 - 1, ((z1 + r) / span).floor() as i32 + 1);
    let mut out = Vec::new();
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            let (cx, cz) = spread_start(seed, spacing, separation, salt, rx, rz);
            let (x, z) = (f64::from(cx * 16 + 8), f64::from(cz * 16 + 8));
            if x >= x0 - r && x <= x1 + r && z >= z0 - r && z <= z1 + r {
                out.push([x, z]);
            }
        }
    }
    out
}

/// Trial chambers (structure_sets.json): spacing, separation, salt. Every overworld biome but the deep dark has them.
pub const TRIAL_CHAMBERS: (i32, i32, i32) = (34, 12, 94_251_327);
/// Ancient cities: only where the deep dark lies under the start (`has_structure/ancient_city`).
pub const ANCIENT_CITIES: (i32, i32, i32) = (24, 8, 20_083_232);

/// Whether a site whose columns lie in `bbox` (x0 z0 x1 z1), each within `reach` of a point of `points`, keeps clear of
/// the trial chambers and the ancient cities.
pub fn clear_of_structures(world: &Arc<World>, bbox: [f64; 4], points: &[[f64; 2]], reach: f64) -> bool {
    let seed = world.seed() as i64;
    let near = |starts: Vec<[f64; 2]>, clear: f64| {
        starts.iter().any(|s| points.iter().any(|p| (p[0] - s[0]).hypot(p[1] - s[1]) < clear + reach))
    };
    if near(spread_starts(seed, TRIAL_CHAMBERS, bbox, TRIAL_CLEAR + reach), TRIAL_CLEAR) {
        return false;
    }
    // an ancient city only where the deep dark lies under its start (y -27, with a margin): a deep, low-erosion column
    let cities: Vec<[f64; 2]> = spread_starts(seed, ANCIENT_CITIES, bbox, CITY_CLEAR + reach)
        .into_iter()
        .filter(|s| {
            let c = world.cached_column(s[0] as i32, s[1] as i32);
            c.erosion <= -0.3 && f64::from(c.ground) >= 100.0
        })
        .collect();
    !near(cities, CITY_CLEAR)
}

// ---- the sites ------------------------------------------------------------------------------------------------------

const HALF: f64 = super::super::tile::SIZE / 2.0;

fn cell_index(p: f64) -> i64 {
    ((p + HALF) / CELL).floor() as i64
}

/// A cell's corner (block x or z).
pub fn origin(i: i64) -> f64 {
    i as f64 * CELL - HALF
}

type Cache = HashMap<(u64, i64, i64), Option<Deep>>;
thread_local! {
    static SITES: RefCell<Cache> = RefCell::new(HashMap::new());
}
static SHARED: Mutex<Option<Cache>> = Mutex::new(None);

/// The site of cell (i, j), chosen once (kept a thread, and shared).
pub fn site(world: &Arc<World>, i: i64, j: i64) -> Option<Deep> {
    let key = (world.seed(), i, j);
    if let Some(s) = SITES.with_borrow(|m| m.get(&key).cloned()) {
        return s;
    }
    let shared = SHARED.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(&key).cloned()));
    let s = match shared {
        Some(s) => s,
        None if super::super::reading_only() => return None,
        None => {
            let missed = super::super::misses();
            let s = choose(world, i, j);
            if super::super::misses() != missed {
                return s;
            }
            if let Ok(mut m) = SHARED.lock() {
                let m = m.get_or_insert_with(HashMap::new);
                if m.len() > 20_000 {
                    m.clear();
                }
                m.insert(key, s.clone());
            }
            s
        }
    };
    SITES.with_borrow_mut(|m| {
        if m.len() > 4_000 {
            m.clear();
        }
        m.insert(key, s.clone());
    });
    s
}

/// The sites whose box meets the box x0 z0 .. x1 z1.
pub fn sites_in(world: &Arc<World>, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<Deep> {
    let mut out = Vec::new();
    for j in cell_index(f64::from(z0))..=cell_index(f64::from(z1)) {
        for i in cell_index(f64::from(x0))..=cell_index(f64::from(x1)) {
            if let Some(s) = site(world, i, j)
                && s.max[0] >= x0
                && s.min[0] <= x1
                && s.max[2] >= z0
                && s.min[2] <= z1
            {
                out.push(s);
            }
        }
    }
    out
}

/// How suited the ground over a point is to each kind (copper under high country, mushrooms under wet, crystals
/// under the high rock and the volcanic country), and the kind a cell takes.
fn choose(world: &Arc<World>, i: i64, j: i64) -> Option<Deep> {
    why(world, i, j).ok()
}

/// A cell's site, or why it has none (the preview's census): up to TRIES places in the cell, each with its own kind,
/// the first whose plan suits the ground there.
pub fn why(world: &Arc<World>, i: i64, j: i64) -> Result<Deep, String> {
    let seed = world.seed();
    if unit(seed, i, j, 0) > SHARE {
        return Err("share".into());
    }
    let mut last = String::new();
    for t in 0..TRIES {
        match attempt(world, i, j, t) {
            Ok(d) => return Ok(d),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// How many places in a cell are tried for its site.
pub const TRIES: u64 = 10;

fn attempt(world: &Arc<World>, i: i64, j: i64, t: u64) -> Result<Deep, String> {
    let seed = world.seed();
    let (ox, oz) = (origin(i), origin(j));
    let (x, z) = (ox + CELL * (0.25 + 0.5 * unit(seed, i, j, 1 + 2 * t)), oz + CELL * (0.25 + 0.5 * unit(seed, i, j, 2 + 2 * t)));
    let c = world.cached_column(x as i32, z as i32);
    if c.to_sea < 120.0 || c.ground < 40.0 {
        return Err("sea".into());
    }
    let g = f64::from(c.ground);
    let mut rng = ops::Rng::new(ops::mix(&[seed, i as u64, j as u64, 0xCA7E, t]));
    // vanilla's own deep dark or lush caves under the point: their variants
    let dark = (FLOOR + 6..=-24).step_by(6).any(|y| vanilla_under(&c, f64::from(y)) == Some(Under::DeepDark));
    let lush = (-40..=-16).step_by(6).filter(|&y| vanilla_under(&c, f64::from(y)) == Some(Under::Lush)).count() >= 2;
    let volcanic = super::super::geothermal::sites_near(world, x as i32, z as i32).iter().any(|s| (s.x - x).hypot(s.z - z) < 400.0)
        || matches!(c.peak, 2);
    // the crystal, mushroom, copper and lush caves are regions now (region.rs); the grid keeps the rivers, and the
    // deep dark's rifts
    let _ = (lush, volcanic, g);
    let weights: Vec<(Type, f64)> = if dark && rng.f64() < 0.8 { vec![(Type::Dark, 1.0)] } else { vec![(Type::River, 1.0)] };
    let total: f64 = weights.iter().map(|w| w.1).sum();
    let mut pick = rng.f64() * total;
    let ty = weights.iter().find(|w| {
        pick -= w.1;
        pick <= 0.0
    }).ok_or("pick")?.0;
    let cell = [ox, oz, ox + CELL, oz + CELL];
    WHY.set("");
    let site = match ty {
        Type::River => river::plan(world, &mut rng, [x, z], cell).map(|p| (Plan::River(Arc::new(p.0)), p.1)),
        Type::Crystal | Type::Mushroom | Type::Copper | Type::Lush => return Err(format!("{} is a region", ty.name())),
        Type::Dark => variants::rift(world, &mut rng, [x, z], cell).map(|p| (Plan::Dark(Arc::new(p.0)), p.1)),
    };
    let (plan, (min, max)) = site.ok_or_else(|| format!("{} plan: {}", ty.name(), WHY.replace("")))?;
    // the whole box inside the cell (so a chunk need ask only its own cells), clear of the sea
    if f64::from(min[0]) < ox + 2.0 || f64::from(max[0]) > ox + CELL - 2.0 || f64::from(min[2]) < oz + 2.0 || f64::from(max[2]) > oz + CELL - 2.0 {
        return Err(format!("{} outside cell", ty.name()));
    }
    for (px, pz) in [(min[0], min[2]), (max[0], min[2]), (min[0], max[2]), (max[0], max[2])] {
        if world.cached_column(px, pz).to_sea < SEA_CLEAR {
            return Err(format!("{} corner sea", ty.name()));
        }
    }
    // clear of every region's heart (a river may run through a region's caves, not through its cavern)
    for r in region::regions_in(world, min[0], min[2], max[0], max[2]) {
        if let Some(h) = &r.heart {
            let (a, b) = h.bounds();
            if a[0] <= max[0] + 8 && b[0] >= min[0] - 8 && a[2] <= max[2] + 8 && b[2] >= min[2] - 8 {
                return Err(format!("{} heart", ty.name()));
            }
        }
    }
    Ok(Deep { ty, min, max, plan })
}

/// Whether every column round a point (a ring of `r`) is land clear of the sea, and none of vanilla's cave biomes that
/// would clash with `ty` lies under it between y `lo` and `hi`.
pub(crate) fn ground_suits(world: &Arc<World>, ty: Type, [x, z]: [f64; 2], r: f64, lo: i32, hi: i32) -> bool {
    for k in 0..9 {
        let (px, pz) = if k == 0 {
            (x, z)
        } else {
            let a = f64::from(k) * std::f64::consts::TAU / 8.0;
            (x + r * a.cos(), z + r * a.sin())
        };
        let c = world.cached_column(px as i32, pz as i32);
        if c.to_sea < SEA_CLEAR || c.ground < 30.0 {
            return false;
        }
        for y in (lo..=hi).step_by(4) {
            let under = vanilla_under(&c, f64::from(y));
            let clash = match ty {
                Type::Lush => under != Some(Under::Lush) && k == 0,
                Type::Dark => false,
                Type::Copper | Type::Crystal => matches!(under, Some(Under::Lush | Under::DeepDark | Under::Sulfur)),
                Type::Mushroom | Type::River => {
                    matches!(under, Some(Under::Lush | Under::DeepDark | Under::Sulfur | Under::Dripstone))
                }
            };
            if clash {
                return false;
            }
        }
    }
    true
}

// ---- the fill, the decoration, and what the tier tells others ------------------------------------------------------

thread_local! {
    static PIECES: std::cell::RefCell<Option<Vec<([i32; 3], [i32; 3])>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` with the structure pieces' own boxes about the chunk given: the deep rivers' water keeps off those (and
/// is turned to rock DRY_OF_STRUCTURES off them), where all else keeps off the chunk's `boxes`, the structures' whole
/// boxes: a mineshaft's posts, planks and rails take their shape from the rock about its pieces. Without it (the
/// preview's tests) the rivers' water keeps off `boxes` too.
pub fn with_pieces<T>(pieces: Vec<([i32; 3], [i32; 3])>, f: impl FnOnce() -> T) -> T {
    PIECES.with_borrow_mut(|p| *p = Some(pieces));
    let out = f();
    PIECES.with_borrow_mut(|p| *p = None);
    out
}

/// The deep tier's blocks in a chunk as it is generated.
pub fn fill(world: &Arc<World>, chunk: &mut Chunk) {
    // every block the tier writes is noted, so the settling after can clear what it left hanging
    let mut written: HashMap<[i32; 3], &'static str> = HashMap::new();
    {
        let set = &mut *chunk.set;
        let mut note = |p: [i32; 3], b: &'static str| {
            written.insert(p, b);
            set(p, b);
        };
        let mut inner = Chunk {
            x0: chunk.x0,
            z0: chunk.z0,
            min_y: chunk.min_y,
            max_y: chunk.max_y,
            look: &mut *chunk.look,
            set: &mut note,
            pour: &mut *chunk.pour,
            boxes: chunk.boxes,
        };
        fill_unsettled(world, &mut inner);
    }
    // (RANGES_SETTLE=off leaves it unsettled: the faults' baseline, for the probe and the tests)
    if std::env::var("RANGES_SETTLE").map_or(true, |v| v.trim() != "off") {
        settle::settle(chunk, &written, (chunk.min_y + 1).max(FLOOR - 6), TOP);
    }
}

fn fill_unsettled(world: &Arc<World>, chunk: &mut Chunk) {
    let (x0, z0) = (chunk.x0, chunk.z0);
    // the regions' restyling of vanilla's caves first, then the hearts and the sites over it
    region::restyle(world, chunk);
    let hearts: Vec<Arc<cavern::Cavern>> = region::regions_in(world, x0, z0, x0 + 15, z0 + 15)
        .iter()
        .filter_map(|r| r.heart.clone())
        .filter(|h| {
            let (a, b) = h.bounds();
            a[0] <= x0 + 15 && b[0] >= x0 && a[2] <= z0 + 15 && b[2] >= z0
        })
        .collect();
    let sites = sites_in(world, x0, z0, x0 + 15, z0 + 15);
    if sites.is_empty() && hearts.is_empty() {
        return;
    }
    // the rivers' structure boxes (the pieces', where given: `with_pieces`), and those grown by DRY_OF_STRUCTURES for
    // their water; the rest keep off the structures' whole boxes
    let pieces: Vec<([i32; 3], [i32; 3])> = PIECES.with_borrow(|p| p.clone()).unwrap_or_else(|| chunk.boxes.to_vec());
    let in_piece = |[x, y, z]: [i32; 3]| pieces.iter().any(|(a, b)| x >= a[0] && x <= b[0] && y >= a[1] && y <= b[1] && z >= a[2] && z <= b[2]);
    let grow = |list: &[([i32; 3], [i32; 3])]| -> Vec<([i32; 3], [i32; 3])> {
        let d = DRY_OF_STRUCTURES;
        list.iter().map(|(a, b)| ([a[0] - d, a[1] - d, a[2] - d], [b[0] + d, b[1] + d, b[2] + d])).collect()
    };
    let (wet_pieces, wet_boxes) = (grow(&pieces), grow(chunk.boxes));
    let near_structure = |[x, y, z]: [i32; 3], river: bool| {
        (if river { &wet_pieces } else { &wet_boxes }).iter().any(|(a, b)| x >= a[0] && x <= b[0] && y >= a[1] && y <= b[1] && z >= a[2] && z <= b[2])
    };
    let mut out = Vec::new();
    let columns = hearts
        .iter()
        .map(|h| {
            let (a, b) = h.bounds();
            (a, b, Box::new(move |x, z, out: &mut Vec<(i32, Put)>| h.column(x, z, out)) as Box<dyn Fn(i32, i32, &mut Vec<(i32, Put)>) + '_>)
        })
        .map(|(a, b, c)| (a, b, false, c))
        .chain(sites.iter().map(|s| (s.min, s.max, s.ty == Type::River, Box::new(move |x, z, out: &mut Vec<(i32, Put)>| s.column(x, z, out)) as Box<dyn Fn(i32, i32, &mut Vec<(i32, Put)>) + '_>)))
        .collect::<Vec<_>>();
    for (min, max, river, column) in &columns {
        for z in z0.max(min[2])..=(z0 + 15).min(max[2]) {
            for x in x0.max(min[0])..=(x0 + 15).min(max[0]) {
                out.clear();
                column(x, z, &mut out);
                for &(y, put) in &out {
                    // a river's water keeps off the pieces only; all else, its air and bed too, off the whole boxes,
                    // for a mineshaft's posts, planks and rails take their shape from the rock just outside its pieces
                    let water = put.block().starts_with("minecraft:water");
                    let kept_off = if *river && water { in_piece([x, y, z]) } else { chunk.in_structure([x, y, z]) };
                    if y < chunk.min_y + 1 || y > chunk.max_y || y > TOP || kept_off {
                        continue;
                    }
                    let mut put = put;
                    if water && near_structure([x, y, z], *river) {
                        put = Put::Set("minecraft:deepslate");
                    }
                    match put {
                        Put::Set(b) => (chunk.set)([x, y, z], b),
                        Put::Seal(b) => {
                            if matches!((chunk.look)([x, y, z]), Cell::Air | Cell::Water | Cell::Lava) {
                                (chunk.set)([x, y, z], b);
                            }
                        }
                        Put::Damp(b) => {
                            if matches!((chunk.look)([x, y, z]), Cell::Water | Cell::Lava) {
                                (chunk.set)([x, y, z], b);
                            }
                        }
                        Put::Coat(b) => {
                            if (chunk.look)([x, y, z]) == Cell::Solid {
                                (chunk.set)([x, y, z], b);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The deep tier's decoration in the chunk at x0 z0: what sits on its finished walls.
pub fn decorate(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    look: &mut dyn FnMut([i32; 3]) -> Cell,
    plan: &mut Vec<([i32; 3], &'static str)>,
) {
    for s in sites_in(world, x0, z0, x0 + 15, z0 + 15) {
        match &s.plan {
            Plan::River(_) => {}
            Plan::Dark(p) => p.decorate(&s, x0, z0, look, plan),
        }
    }
    variants::fringe(world, x0, z0, look, plan);
}

/// The deep tier's volumes within r of x z.
pub fn sites_near(world: &Arc<World>, x: i32, z: i32, r: i32) -> Vec<Site> {
    let mut out: Vec<Site> = sites_in(world, x - r, z - r, x + r, z + r).iter().map(Deep::site).collect();
    for g in region::regions_in(world, x - r, z - r, x + r, z + r) {
        let e = g.reach();
        out.push(Site {
            kind: g.style.ty().kind(),
            min: [(g.c[0] - e).floor() as i32, FLOOR, (g.c[1] - e).floor() as i32],
            max: [(g.c[0] + e).ceil() as i32, TOP, (g.c[1] + e).ceil() as i32],
        });
    }
    out
}

/// The planned block at x y z (the preview's: no vanilla caves, and a seal shown as the block it would set).
pub fn block(world: &Arc<World>, x: i32, y: i32, z: i32) -> Option<(&'static str, Kind)> {
    if y > TOP {
        return None;
    }
    let mut out = Vec::new();
    for r in region::regions_in(world, x, z, x, z) {
        let Some(h) = &r.heart else { continue };
        let (a, b) = h.bounds();
        if x < a[0] || x > b[0] || z < a[2] || z > b[2] || y < a[1] || y > b[1] {
            continue;
        }
        out.clear();
        h.column(x, z, &mut out);
        if let Some(&(_, put)) = out.iter().rev().find(|(py, _)| *py == y) {
            return Some((put.block(), r.style.ty().kind()));
        }
    }
    for s in sites_in(world, x, z, x, z) {
        if y < s.min[1] || y > s.max[1] || !s.covers(x, z) {
            continue;
        }
        out.clear();
        s.column(x, z, &mut out);
        // the last put at a height wins, as in the fill
        if let Some(&(_, put)) = out.iter().rev().find(|(py, _)| *py == y) {
            return Some((put.block(), s.ty.kind()));
        }
    }
    None
}

/// The deep tier's sense about column x z: the rivers' cascades (falls), their pools (lakes).
pub fn sense(world: &Arc<World>, x: i32, z: i32, sense: &mut Sense) {
    let r = super::SENSE_REACH;
    for s in sites_in(world, x - r, z - r, x + r, z + r) {
        if let Plan::River(p) = &s.plan {
            p.sense(x, z, r, sense);
        }
    }
    // a heart's lake
    for g in region::regions_in(world, x - r, z - r, x + r, z + r) {
        if let Some(h) = &g.heart
            && let Some(l) = h.lake
        {
            let reach = 0.6 * h.a[0].min(h.a[1]);
            if (h.c[0] - f64::from(x)).hypot(h.c[1] - f64::from(z)) < reach + f64::from(r) {
                sense.lakes.push(([h.c[0] as f32, l as f32 + 1.0, h.c[1] as f32], reach as f32));
            }
        }
    }
}

/// The deep river's channel at column x z, if one holds it: its water level and current (the window's push and the
/// drawn current, banded under the hand-over band so a river over it never runs it).
pub fn channel(world: &Arc<World>, x: i32, z: i32) -> Option<(i32, [f32; 2])> {
    sites_in(world, x, z, x, z).iter().find_map(|s| match &s.plan {
        Plan::River(p) if s.covers(x, z) => p.channel(x, z),
        _ => None,
    })
}

/// Whether a deep river runs anywhere in the box x0 z0 .. x1 z1.
pub fn rivers_in(world: &Arc<World>, x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
    sites_in(world, x0, z0, x1, z1).iter().any(|s| s.ty == Type::River)
}

/// The running water's current at block x y z (blocks a second, east and south), if a deep river's channel holds it.
pub fn current(world: &Arc<World>, x: i32, y: i32, z: i32) -> Option<[f32; 2]> {
    if y > TOP {
        return None;
    }
    sites_in(world, x, z, x, z).iter().find_map(|s| match &s.plan {
        Plan::River(p) if s.covers(x, z) => p.current(x, y, z),
        _ => None,
    })
}
