//! Peaks (after playtest 41: "most summits are flat-topped cliffs; there are no true sharp peaks"): a few landmark
//! summits raised over the ranges, and volcanoes.
//!
//! - Horns: a steep pointed summit of three or four faces, sharp ridges (aretes) running down from the point, over a
//!   high massif (the highest ground of its cell, HORN.1 or more over the sea). Bare rock on the faces (the rock
//!   rule's: they're steep), the faces stepped in ledges a few blocks high where the snow lies.
//! - Pyramids: the greatest of them, over the highest massifs (PYRAMID.1), clearly above its neighbours: a broad
//!   four-ridged pyramid with long ridges and a snowy summit.
//! - Volcanoes: a cone with a summit crater, inland on open ground clear of the streams (VOLCANO) or out on the deep
//!   sea as an island (ISLAND). Ash-grey slopes (tuff and andesite with gravel), basalt and blackstone in the crater;
//!   an active one has a small pool of lava in the crater's floor, held in by the crater (none on its sides); a dormant
//!   one none, and the high cold ones are snow-capped. Each crater is told to the other mods (senses.rs `volcanoes`).
//!
//! Sites sit on cells of the map, each cell's chosen once a thread from the land without landforms (the map's height
//! and climate, `World::sea_climate`) and kept. A peak is laid on the column after everything else (mod.rs), never
//! on a stream's ground nor a still water's (it fades out toward them), and its summit stays under TOP.

use std::cell::RefCell;
use std::collections::HashMap;

use std::sync::Arc;

use super::{ops, smooth, World};

/// Horns: the cell (blocks), the least map height (over the sea) of the cell's highest ground, the share of cells
/// that may hold one, the rise (blocks, least and most), a face's reach and a ridge's (blocks).
pub const HORN: (f64, f64, f64, (f64, f64), f64, f64) = (2048.0, 108.0, 0.6, (55.0, 80.0), 52.0, 150.0);
/// Pyramids: as HORN, on a coarser grid.
pub const PYRAMID: (f64, f64, f64, (f64, f64), f64, f64) = (4096.0, 124.0, 0.9, (75.0, 105.0), 105.0, 270.0);
/// Inland volcanoes: the cell, the map height range of the site, the share of cells, the rise, the cone's reach.
pub const VOLCANO: (f64, (f64, f64), f64, (f64, f64), (f64, f64)) = (4096.0, (20.0, 130.0), 0.75, (105.0, 140.0), (170.0, 220.0));
/// Volcanic islands: the cell, the greatest map height (the deep sea), the share of cells, the summit (over the sea),
/// the cone's reach.
pub const ISLAND: (f64, f64, f64, (f64, f64), (f64, f64)) = (4096.0, -12.0, 0.45, (85.0, 115.0), (150.0, 185.0));
/// The highest a summit stands (y): world height 320, a few blocks of air over it.
pub const TOP: f64 = 312.0;
/// How deep a crater's lava pool stands over its floor's lowest block (blocks).
const LAVA_DEEP: f64 = 3.0;
/// How flat a crater's floor is: its bowl's power (the floor wide and level, the walls steep about it).
const BOWL: i32 = 4;
/// How far over its rim a crater's air is cleared, block-exact (the density's lattice had left spires in it).
const CLEAR: i32 = 16;
/// How far a horn's massif falls away about it, at the least (blocks; see find_summit).
const HORN_FALL: f64 = 50.0;
/// How far a horn's point and its massif's fall together stand, at the least (blocks).
const HORN_SHOW: f64 = 110.0;

/// The cells lie on the tiles' grid (their sizes divide a tile's), and each site and its reach stay inside its own
/// cell: a column asks only its own cell of each grid, and choosing a site reads only its own tile (after the first
/// tick runs: a site chosen across a tile's edge had built the next tile, seconds, on the weather's thread).
const HALF: f64 = super::tile::SIZE / 2.0;

fn cell_index(p: f64, cell: f64) -> i64 {
    ((p + HALF) / cell).floor() as i64
}

fn origin(i: i64, cell: f64) -> f64 {
    i as f64 * cell - HALF
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Horn,
    Pyramid,
    Volcano,
    Island,
}

/// A peak: its kind, its middle (map), its rise (blocks over the ground, or for a volcano its summit's y), its reach,
/// and its shape.
#[derive(Clone, Copy, Debug)]
pub struct Peak {
    pub kind: Kind,
    pub x: f64,
    pub z: f64,
    pub rise: f64,
    pub reach: f64,
    /// A horn's or pyramid's faces and how they're turned; a ridge's reach (blocks).
    pub faces: u8,
    pub turn: f64,
    pub ridge: f64,
    /// A volcano's foot (y: the ground about it, or the sea's floor), its crater (radius, depth) and the lava's level in
    /// it (y), if active.
    pub foot: f64,
    pub crater: f64,
    pub depth: f64,
    pub lava: Option<f64>,
}

fn unit(seed: u64, i: i64, j: i64, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0x9EA5, i as u64, j as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

type Cache = HashMap<(u64, u8, i64, i64), Option<Peak>>;
thread_local! {
    static SITES: RefCell<Cache> = RefCell::new(HashMap::new());
}

/// Every thread's sites, shared: a site is chosen once in the game, so a thread that first reads a peak's columns
/// (the weather's, on the server's tick) finds it made by the world's generation (a site's choice reads the map
/// about it and the geothermal sites, tens of milliseconds).
static SHARED: std::sync::Mutex<Option<Cache>> = std::sync::Mutex::new(None);

/// The peak of a cell of a grid (0 horns, 1 pyramids, 2 volcanoes, 3 islands), chosen once (kept a thread, and
/// shared).
fn site(world: &World, grid: u8, i: i64, j: i64) -> Option<Peak> {
    let key = (world.seed(), grid, i, j);
    if let Some(p) = SITES.with_borrow(|m| m.get(&key).copied()) {
        return p;
    }
    let shared = SHARED.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(&key).copied()));
    let p = match shared {
        Some(p) => p,
        // (the pack's reader reads only built tiles: it never chooses a site, only finds one made)
        None if super::reading_only() => return None,
        None => {
            let missed = super::misses();
            let p = choose(world, grid, i, j);
            // (a site read past an unbuilt tile, on the pack's reader, isn't the map's: not kept)
            if super::misses() != missed {
                return p;
            }
            if let Ok(mut m) = SHARED.lock() {
                let m = m.get_or_insert_with(HashMap::new);
                if m.len() > 50_000 {
                    m.clear();
                }
                m.insert(key, p);
            }
            p
        }
    };
    SITES.with_borrow_mut(|m| {
        if m.len() > 20_000 {
            m.clear();
        }
        m.insert(key, p);
    });
    p
}

fn choose(world: &World, grid: u8, i: i64, j: i64) -> Option<Peak> {
    match grid {
        0 | 1 => find_summit(world, grid, i, j),
        2 => find_volcano(world, i, j),
        _ => find_island(world, i, j),
    }
}

/// The map height (over the sea) and temperature at a map point.
fn land(world: &World, x: f64, z: f64) -> Option<(f64, f64)> {
    world.sea_climate(x, z).map(|(t, hs)| (hs, t))
}

/// The highest ground of a cell's middle part: a coarse search, then a climb.
fn highest(world: &World, cell: f64, i: i64, j: i64) -> Option<(f64, f64, f64)> {
    let (x0, z0) = (origin(i, cell), origin(j, cell));
    let mut best: Option<(f64, f64, f64)> = None;
    for b in 0..7 {
        for a in 0..7 {
            let (x, z) = (x0 + cell * (0.15 + 0.7 * a as f64 / 6.0), z0 + cell * (0.15 + 0.7 * b as f64 / 6.0));
            if let Some((h, _)) = land(world, x, z)
                && best.is_none_or(|(_, _, bh)| h > bh)
            {
                best = Some((x, z, h));
            }
        }
    }
    let (mut x, mut z, mut h) = best?;
    let mut step = cell / 14.0;
    while step > 8.0 {
        let mut moved = false;
        for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7)] {
            let (nx, nz) = (x + dx * step, z + dz * step);
            let inside = (x0 + 0.1 * cell..x0 + 0.9 * cell).contains(&nx) && (z0 + 0.1 * cell..z0 + 0.9 * cell).contains(&nz);
            if inside && let Some((nh, _)) = land(world, nx, nz) && nh > h {
                (x, z, h) = (nx, nz, nh);
                moved = true;
            }
        }
        if !moved {
            step *= 0.5;
        }
    }
    Some((x, z, h))
}

fn find_summit(world: &World, grid: u8, i: i64, j: i64) -> Option<Peak> {
    let seed = world.seed();
    let (cell, least, share, rise, face, ridge) = if grid == 0 { HORN } else { PYRAMID };
    if unit(seed, i, j, u64::from(grid) * 16) > share {
        return None;
    }
    let (x, z, h) = highest(world, cell, i, j)?;
    if h < least {
        return None;
    }
    // (a pyramid stands clear above its neighbours: nothing within 1.5 reaches of a ridge stands near it)
    if grid == 1 {
        for k in 0..12 {
            let a = std::f64::consts::TAU * f64::from(k) / 12.0;
            let (hx, _) = land(world, x + 1.4 * ridge * a.cos(), z + 1.4 * ridge * a.sin())?;
            if hx > h - 10.0 {
                return None;
            }
        }
    }
    // (review of 2c76a12: a horn on a broad dome read as a small spire on it) a horn's massif falls away about it: the
    // land 1.2 ridges out stands on average HORN_FALL under its top
    let mut fall = f64::INFINITY;
    if grid == 0 {
        // (and most of the way round, not by a gorge or two cut in a plateau: one had stood on a tableland)
        // (measured on the ground as laid, strata and tablelands in it, not the map's smooth height)
        let h = f64::from(world.base_at_map(x, z).ground);
        let (mut sum, mut low) = (0.0, 0);
        for k in 0..12 {
            let a = std::f64::consts::TAU * f64::from(k) / 12.0;
            let hx = f64::from(world.base_at_map(x + 1.2 * ridge * a.cos(), z + 1.2 * ridge * a.sin()).ground);
            sum += hx;
            low += usize::from(h - hx >= 0.7 * HORN_FALL);
        }
        if h - sum / 12.0 < HORN_FALL || low < 9 {
            return None;
        }
        fall = h - sum / 12.0;
    }
    // (and no horn in a pyramid's cell: the pyramid is the summit there; a horn's cell lies in one)
    if grid == 0 && site(world, 1, cell_index(x, PYRAMID.0), cell_index(z, PYRAMID.0)).is_some() {
        return None;
    }
    let ground = world.base_at_map(x, z).ground as f64;
    let u = |k: u64| unit(seed, i, j, u64::from(grid) * 16 + k);
    let want = rise.0 + (rise.1 - rise.0) * u(1);
    // (its point under the soft top's easing, mod.rs, so it stays a point; on the highest massifs a shorter point,
    // its faces cut as deep as a full one's, so the shape is made by the faces falling away)
    let rise = want.min(TOP - 9.0 - ground);
    // (and a short point only over a massif that falls far: the point and the fall together HORN_SHOW at the least)
    if rise < 0.35 * want || rise + fall < HORN_SHOW {
        return None;
    }
    let faces = if grid == 1 { 4 } else if u(2) < 0.5 { 3 } else { 4 };
    Some(Peak {
        kind: if grid == 0 { Kind::Horn } else { Kind::Pyramid },
        x,
        z,
        rise,
        reach: face * (0.9 + 0.25 * u(3)),
        faces,
        turn: std::f64::consts::TAU * u(4),
        ridge: ridge * (0.85 + 0.3 * u(5)),
        foot: ground,
        crater: 0.0,
        // (for a horn or a pyramid: how deep its faces cut into the massif between its ridges)
        depth: want * if grid == 1 { 0.42 } else { 0.5 },
        lava: None,
    })
}

fn find_volcano(world: &World, i: i64, j: i64) -> Option<Peak> {
    let seed = world.seed();
    let (cell, (lo, hi), share, rise, reach) = VOLCANO;
    let u = |k: u64| unit(seed, i, j, 40 + k);
    if u(0) > share {
        return None;
    }
    let r = reach.0 + (reach.1 - reach.0) * u(1);
    // a few tries in the cell's middle for open ground clear of the streams, the land about it even enough
    for t in 0..10u64 {
        let x = origin(i, cell) + (0.2 + 0.6 * unit(seed, i, j, 60 + 2 * t)) * cell;
        let z = origin(j, cell) + (0.2 + 0.6 * unit(seed, i, j, 61 + 2 * t)) * cell;
        let c = world.base_at_map(x, z);
        let h = c.ground as f64 - 63.0;
        if !(lo..hi).contains(&h) || c.water > super::DRY || c.to_water < (r * 0.9) as f32 || c.to_sea < (r * 1.3) as f32 {
            continue;
        }
        let mut ring = Vec::with_capacity(12);
        for k in 0..12 {
            let a = std::f64::consts::TAU * f64::from(k) / 12.0;
            let q = world.base_at_map(x + r * a.cos(), z + r * a.sin());
            if q.water > super::DRY {
                break;
            }
            ring.push(q.ground as f64);
        }
        if ring.len() < 12 {
            continue;
        }
        let (min, max) = ring.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &g| (a.min(g), b.max(g)));
        if max - min > 60.0 || near_hot(world, x, z, r) {
            continue;
        }
        let foot = ring.iter().sum::<f64>() / 12.0;
        let summit = (foot + rise.0 + (rise.1 - rise.0) * u(2)).min(TOP - 4.0);
        return Some(volcano(seed, Kind::Volcano, i, j, x, z, summit, r, foot, c.temperature as f64));
    }
    None
}

fn find_island(world: &World, i: i64, j: i64) -> Option<Peak> {
    let seed = world.seed();
    let (cell, deep, share, rise, reach) = ISLAND;
    let u = |k: u64| unit(seed, i, j, 80 + k);
    if u(0) > share {
        return None;
    }
    let r = reach.0 + (reach.1 - reach.0) * u(1);
    for t in 0..8u64 {
        let x = origin(i, cell) + (0.2 + 0.6 * unit(seed, i, j, 90 + 2 * t)) * cell;
        let z = origin(j, cell) + (0.2 + 0.6 * unit(seed, i, j, 91 + 2 * t)) * cell;
        let Some((h, temp)) = land(world, x, z) else { continue };
        if h > deep {
            continue;
        }
        // (open sea all about it, past its foot)
        let open = (0..8).all(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 8.0;
            land(world, x + 2.0 * r * a.cos(), z + 2.0 * r * a.sin()).is_some_and(|(h, _)| h < deep * 0.5)
        });
        if !open {
            continue;
        }
        let summit = 63.0 + rise.0 + (rise.1 - rise.0) * u(2);
        let foot = (63.0 + h).clamp(20.0, 50.0);
        return Some(volcano(seed, Kind::Island, i, j, x, z, summit, r, foot, temp));
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn volcano(seed: u64, kind: Kind, i: i64, j: i64, x: f64, z: f64, summit: f64, r: f64, foot: f64, temp: f64) -> Peak {
    let u = |k: u64| unit(seed, i, j, 120 + k);
    let crater = r * (0.11 + 0.04 * u(0));
    let depth = 13.0 + 8.0 * u(1);
    // active (a small lava pool in the crater's floor) or dormant: the high cold ones dormant, under snow
    let active = u(2) < if temp < -0.3 { 0.25 } else { 0.7 };
    let floor = rim(summit, r, foot, crater) - depth;
    // (review of ff087c1: the pool fills the basin's floor, its level LAVA_DEEP over the floor's lowest block; it had
    // been a blob a block deep in the bowl's very bottom, or none where the floor stood higher)
    Peak {
        kind,
        x,
        z,
        rise: summit,
        reach: r,
        faces: 0,
        turn: std::f64::consts::TAU * u(3),
        ridge: 0.0,
        foot,
        crater,
        depth,
        lava: active.then_some(floor.ceil() + LAVA_DEEP),
    }
}

/// A volcano's cone at a distance d from its middle (y), without the crater: steep near its top, easing to its foot.
fn cone(summit: f64, r: f64, foot: f64, d: f64) -> f64 {
    let t = (d / r).clamp(0.0, 1.0);
    foot + (summit - foot) * (1.0 - t).powf(1.8)
}

/// A volcano's crater rim (y).
pub fn rim_of(p: &Peak) -> f64 {
    rim(p.rise, p.reach, p.foot, p.crater)
}

/// The crater's rim (y).
fn rim(summit: f64, r: f64, foot: f64, crater: f64) -> f64 {
    cone(summit, r, foot, crater)
}

thread_local! {
    static WITHOUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` on the land without the peaks (the geothermal sites are found so, and the peaks keep clear of them).
pub fn without<R>(f: impl FnOnce() -> R) -> R {
    let was = WITHOUT.with(|w| w.replace(true));
    let r = f();
    WITHOUT.with(|w| w.set(was));
    r
}

/// Whether a geothermal site lies within `reach` of map point x z (its own radius added). (A lone hot spring, a
/// pool a few blocks across, isn't looked for.)
fn near_hot(world: &World, x: f64, z: f64, reach: f64) -> bool {
    use super::geothermal::{self, CELL};
    let (wx, wz) = world.unwarp(x, z);
    let cell = f64::from(CELL);
    let n = ((reach + 200.0) / cell).ceil() as i32;
    let (ci, cj) = ((wx / cell).floor() as i32, (wz / cell).floor() as i32);
    for j in cj - n..=cj + n {
        for i in ci - n..=ci + n {
            if geothermal::site(world, i, j).is_some_and(|s| (s.x - wx).hypot(s.z - wz) < reach + s.r * 1.4 + 40.0) {
                return true;
            }
        }
    }
    false
}

/// Whether the peaks are on: `RANGES_PEAKS=off` turns them off (to measure them, or to see the land without them).
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("RANGES_PEAKS").map_or(true, |v| v.trim() != "off"))
}

/// The peaks whose reach may touch map point px pz: each grid's own cell's.
pub fn near(world: &World, px: f64, pz: f64) -> impl Iterator<Item = Peak> {
    let mut out: Vec<Peak> = Vec::new();
    for (grid, cell) in [(0u8, HORN.0), (1, PYRAMID.0), (2, VOLCANO.0), (3, ISLAND.0)] {
        if let Some(p) = site(world, grid, cell_index(px, cell), cell_index(pz, cell))
            && (p.x - px).hypot(p.z - pz) < p.reach.max(p.ridge) * 1.15
        {
            out.push(p);
        }
    }
    out.into_iter()
}

/// What a peak does to a column: horns and pyramids raise the ground by `add`; a volcano sets it to `set` (blended
/// with the land at its foot by `w`), and tells where in it the column lies.
pub struct Shape {
    pub add: f64,
    pub set: Option<(f64, f64)>,
    pub volcano: Option<At>,
}

/// Where in a volcano a column lies: how far out on its cone (0 its middle, 1 its foot), in its crater, and the lava's
/// level over it (y), if any.
#[derive(Clone, Copy, Debug, Default)]
pub struct At {
    pub t: f32,
    pub crater: bool,
    pub lava: Option<f32>,
}

/// A horn's or a pyramid's rise at map point px pz: its faces' height, its ridges reaching further, ledges stepped in
/// it.
fn summit_rise(seed: u64, p: &Peak, px: f64, pz: f64) -> f64 {
    let (dx, dz) = (px - p.x, pz - p.z);
    let d = dx.hypot(dz);
    let n = f64::from(p.faces);
    // the angle to the nearest ridge
    let a = dz.atan2(dx) - p.turn;
    let sector = std::f64::consts::TAU / n;
    let off = (a.rem_euclid(sector) - sector / 2.0).abs();
    let off = sector / 2.0 - off;
    // (a ridge sharp near the summit, broadening down: its spread grows with the distance)
    let width = 0.16 + 0.12 * (d / p.ridge).min(1.0);
    let q = (-(off / width).powi(2)).exp();
    let reach = p.reach + (p.ridge - p.reach) * q;
    let t = (d / reach).min(1.0);
    if d >= p.ridge {
        return 0.0;
    }
    let power = if p.kind == Kind::Pyramid { 1.45 } else { 1.7 };
    let mut h = p.rise * (1.0 - t).powf(power);
    // (review of 2c76a12: on broad high ground a summit had read as a small point on a dome) the faces cut down into
    // the massif between the ridges, so the ridges stand out from far down and the faces fall steep from the point
    let t2 = d / p.ridge;
    let cut = p.depth;
    let face = (1.0 - q) * smooth(0.04, 0.3, t2) * (1.0 - smooth(0.55, 1.0, t2));
    h -= cut * face;
    // ledges on the faces: steps a few blocks high, ragged, where the snow lies
    let n2 = ops::fbm(seed ^ 0x1ED6, px, pz, 9.0, 2);
    let step = 4.0 + 1.5 * n2;
    let frac = (h / step).fract();
    h -= step * 0.45 * smooth(0.55, 0.95, frac) * (1.0 - q) * smooth(0.0, 0.25, t);
    // (a little roughness, none at the point)
    h += 1.2 * ops::fbm(seed ^ 0x1ED7, px, pz, 6.0, 2) * smooth(0.02, 0.2, t);
    h
}

/// The peaks' shape at map point px pz.
pub fn shape(world: &World, px: f64, pz: f64) -> Option<Shape> {
    if !on() || WITHOUT.with(std::cell::Cell::get) {
        return None;
    }
    let seed = world.seed();
    let mut out = Shape { add: 0.0, set: None, volcano: None };
    let mut any = false;
    for p in near(world, px, pz) {
        match p.kind {
            Kind::Horn | Kind::Pyramid => {
                let h = summit_rise(seed, &p, px, pz);
                if h != 0.0 {
                    out.add += h;
                    any = true;
                }
            }
            Kind::Island => {}
            Kind::Volcano => {
                let d = (px - p.x).hypot(pz - p.z);
                if d >= p.reach {
                    continue;
                }
                let (y, at) = volcano_at(seed, &p, px, pz, d);
                // (the foot blended into the land about it)
                out.set = Some((y, 1.0 - smooth(0.82, 1.0, d / p.reach)));
                out.volcano = Some(at);
                any = true;
            }
        }
    }
    any.then_some(out)
}

/// A volcano's ground at map point px pz, d from its middle (inside its reach), and where in it that is.
///
/// (after the first renders, review of 2c76a12: a cone true to its formula read as machine-made, a perfect circle with
/// its block steps as even rings like contour lines) The cone is uneven, all inside its reach:
/// - lopsided: its reach and its profile vary round it, so one side runs out long and gentle and another short and
///   steep;
/// - on some, an old collapse scar: a broad hollow down one flank, under the rim;
/// - gullies and the ridges between them down the flanks, wandering and of varied depth;
/// - lumps over it, and at the sea's level coves and spurs (an island's uneven shore).
/// About the crater it stays the true cone, so the rim and the crater's bowl (and the lava held in it) are as before.
fn volcano_at(seed: u64, p: &Peak, px: f64, pz: f64, d: f64) -> (f64, At) {
    use std::f64::consts::{PI, TAU};
    let rim_y = rim(p.rise, p.reach, p.foot, p.crater);
    let crater = d < p.crater;
    let t = d / p.reach;
    let v = |k: u64| (ops::mix(&[seed, p.x.to_bits(), p.z.to_bits(), 0x7015 + k]) >> 11) as f64 / (1u64 << 53) as f64;
    let ks = ops::mix(&[seed, p.x.to_bits(), p.z.to_bits(), 0x7016]);
    let a = (pz - p.z).atan2(px - p.x);
    // (noise round the circle: the angle as a point on a ring, so it joins up)
    let round = |salt: u64, k: f64, oct: u32| ops::fbm(ks ^ salt, k * a.cos(), k * a.sin(), 1.0, oct);
    // lopsided: the reach and the profile's power by direction
    let lean = (a - TAU * v(0)).cos();
    let r_eff = p.reach * (0.84 + 0.08 * lean + 0.08 * round(1, 1.6, 2)).clamp(0.68, 1.0);
    let power = 1.8 + 0.35 * round(2, 1.3, 2) - 0.15 * lean;
    let te = d / r_eff;
    let mut y = if te >= 1.0 { p.foot } else { p.foot + (p.rise - p.foot) * (1.0 - te).powf(power) };
    let h = p.rise - p.foot;
    // a collapse scar on some: a hollow a sector wide down one flank, under the rim, its edges stepped
    if v(1) < 0.6 {
        let off = ((a - TAU * v(2) + PI).rem_euclid(TAU) - PI).abs();
        let half = 0.32 + 0.12 * v(3);
        let across = 1.0 - smooth(half * 0.6, half, off);
        let down = smooth(0.17, 0.3, te) * (1.0 - smooth(0.55, 0.85, te));
        y -= h * (0.08 + 0.06 * v(4)) * across * down;
    }
    // gullies and ridges: narrow cuts and broad spurs between, their line wandering
    let n = (9.0 + 6.0 * v(5)).floor();
    let wander = 2.2 * ops::fbm(ks ^ 3, px, pz, 70.0, 2);
    let g = 0.5 + 0.5 * (a * n + wander).cos();
    let flank = smooth(0.2, 0.36, te) * (1.0 - smooth(0.82, 0.98, te));
    let deep = 2.5 + 3.5 * (0.5 + 0.5 * ops::fbm(ks ^ 4, px, pz, 45.0, 2));
    y -= deep * g.powi(4) * flank;
    y += 1.6 * (1.0 - g).powi(3) * flank;
    // lumps, so the block steps no longer lie as even rings
    let lumps = smooth(0.24, 0.4, te);
    y += lumps * (2.4 * ops::fbm(ks ^ 5, px, pz, 22.0, 3) + 3.5 * ops::fbm(ks ^ 6, px, pz, 60.0, 2));
    // coves and spurs where the cone meets the sea
    let shore = 1.0 - smooth(3.0, 11.0, (y - 63.0).abs());
    y += shore * 6.5 * ops::fbm(ks ^ 7, px, pz, 18.0, 2);
    // (about the crater the true cone: the rim whole, the bowl as before)
    let near = cone(p.rise, p.reach, p.foot, d);
    let keep = 1.0 - smooth(p.crater * 1.25, p.crater * 2.4, d);
    y += (near - y) * keep;
    if crater {
        y = rim_y - p.depth * (1.0 - (d / p.crater).powi(BOWL));
    }
    // (lava over a column whose top block, ceil(y) - 1, stands under the lava's top block, l - 1)
    let lava = p.lava.filter(|&l| crater && y.ceil() < l).map(|l| l as f32);
    (y, At { t: t as f32, crater, lava })
}

/// A crater's column, block-exact: terrain.rs `fill_proto` cuts every crater column to it. (Review of ff087c1: the
/// density's 4-block lattice smooths a small bowl, and had filled the island's crater floor over its lava's level, so
/// no lava stood there in the game; and it had left steps and spires in the inland one, its pool a blob.)
///
/// From the rim down to the pool: blackstone and basalt walls; a broken zone of netherrack with patches of sulfur (and
/// a little cinnabar by the pool); a ring of magma blocks; the lava. Every lava block has lava or solid ground on its
/// four sides and solid ground under it: a column holds lava only where its floor stands under the lava's top, and
/// every column about it is cut to its own floor, as high or higher. A dormant crater has no lava, magma or sulfur.
pub struct CraterColumn {
    /// The top solid block (y).
    pub floor: i32,
    /// The lava's top block (y), over the floor; None where the column holds none.
    pub lava_top: Option<i32>,
    /// The top block and the block under it (to `DEPTH` down), by name.
    pub top: &'static str,
    pub under: &'static str,
    /// Air from over the floor (or the lava) up to here.
    pub clear_to: i32,
}

impl CraterColumn {
    /// How deep the crater's blocks go under its floor (and how far a gap under it is filled).
    pub const DEPTH: i32 = 4;
    pub const SEAL: i32 = 10;
}

pub fn crater_column(world: &Arc<World>, x: i32, z: i32) -> Option<CraterColumn> {
    if !on() {
        return None;
    }
    let c = world.cached_column(x, z);
    if c.peak != 2 || !c.volcano.crater {
        return None;
    }
    let floor = c.ground.ceil() as i32 - 1;
    let (mx, mz) = world.map_point(x, z);
    let p = near(world, mx, mz).find(|p| matches!(p.kind, Kind::Volcano | Kind::Island))?;
    let rim_y = rim_of(&p).ceil() as i32;
    let level = p.lava.map(|l| l as i32);
    let lava_top = level.map(|l| l - 1).filter(|&top| floor < top);
    let seed = world.seed();
    let (fx, fz) = (f64::from(x), f64::from(z));
    let patch = ops::perlin(seed ^ 0xC2A7, fx / 5.0, fz / 5.0);
    let fine = ops::perlin(seed ^ 0xC2A8, fx / 2.3, fz / 2.3);
    let wall = if patch > 0.1 { "minecraft:basalt" } else { "minecraft:blackstone" };
    let (top, under) = match level {
        // a dormant crater: its walls and floor of cold rock
        None => (wall, wall),
        Some(l) => {
            let over = floor - (l - 1);
            if lava_top.is_some() || over <= 1 {
                ("minecraft:magma_block", "minecraft:magma_block")
            } else if over <= 5 {
                let b = if over <= 3 && fine > 0.55 {
                    "minecraft:cinnabar"
                } else if patch + 0.5 * fine > 0.25 {
                    "minecraft:sulfur"
                } else {
                    "minecraft:netherrack"
                };
                (b, "minecraft:netherrack")
            } else if over <= 7 && patch + fine > 0.6 {
                ("minecraft:netherrack", wall)
            } else {
                (wall, wall)
            }
        }
    };
    Some(CraterColumn { floor, lava_top, top, under, clear_to: rim_y + CLEAR })
}

/// A volcanic island's ground at map point px pz (its cone out of the sea's floor), how far in from its waterline
/// that is, and where in it; None off every island's cone.
pub fn island(world: &World, px: f64, pz: f64) -> Option<(f64, f64, At)> {
    if !on() || WITHOUT.with(std::cell::Cell::get) {
        return None;
    }
    let seed = world.seed();
    let cell = ISLAND.0;
    let p = site(world, 3, cell_index(px, cell), cell_index(pz, cell))?;
    let d = (px - p.x).hypot(pz - p.z);
    if d >= p.reach {
        return None;
    }
    let (y, at) = volcano_at(seed, &p, px, pz, d);
    // (how far in from its waterline: by its height over the sea, the flank about two blocks out for each up)
    Some((y, ((y - 62.5) * 2.0).max(0.0), at))
}

/// The volcanoes whose middles lie within `reach` of map point px pz.
pub fn volcanoes_near(world: &World, px: f64, pz: f64, reach: f64) -> Vec<Peak> {
    let mut out = Vec::new();
    for (grid, cell) in [(2u8, VOLCANO.0), (3, ISLAND.0)] {
        let r = (reach / cell).ceil() as i64 + 1;
        let (ci, cj) = (cell_index(px, cell), cell_index(pz, cell));
        for j in cj - r..=cj + r {
            for i in ci - r..=ci + r {
                if let Some(p) = site(world, grid, i, j)
                    && (p.x - px).hypot(p.z - pz) <= reach
                {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// The volcanoes (and volcanic islands) of the cells that hold map point px pz: a peak's own cell is all the land it
/// shapes, so nothing further off is chosen (caves/upper/tubes.rs).
pub fn volcanoes_in_cell(world: &World, px: f64, pz: f64) -> Vec<Peak> {
    [(2u8, VOLCANO.0), (3, ISLAND.0)]
        .iter()
        .filter_map(|&(grid, cell)| site(world, grid, cell_index(px, cell), cell_index(pz, cell)))
        .collect()
}

/// Every peak whose middle lies within `reach` of map point px pz (for the preview's count).
pub fn all_near(world: &World, px: f64, pz: f64, reach: f64) -> Vec<Peak> {
    let mut out = Vec::new();
    for (grid, cell) in [(0u8, HORN.0), (1, PYRAMID.0), (2, VOLCANO.0), (3, ISLAND.0)] {
        let r = (reach / cell).ceil() as i64 + 1;
        let (ci, cj) = (cell_index(px, cell), cell_index(pz, cell));
        for j in cj - r..=cj + r {
            for i in ci - r..=ci + r {
                if let Some(p) = site(world, grid, i, j)
                    && (p.x - px).hypot(p.z - pz) <= reach
                {
                    out.push(p);
                }
            }
        }
    }
    out
}
