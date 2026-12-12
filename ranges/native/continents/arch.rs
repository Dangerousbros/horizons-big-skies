//! Natural arches, where erosion makes them: at most one in each SITE-block cell of the world.
//!
//! - Sea arches: on cliffed coasts, a headland's arch, the span out from the cliff into the sea with the sea through
//!   the hole, rising to about the cliff's top, its top grown over with turf and moss (surface.rs).
//! - Desert arches: in the hot country's fin districts, a window worn through a fin, its crest left as the span.
//! - Natural bridges (stage 6): over a stream in a walled gorge, a span of rock from wall to wall, the stream running
//!   under it, where neither of the others stands (rare: a landmark).
//!
//! terrain.rs reads them as two densities: `solid` (a sea arch's ring and the rock round its feet; a desert arch adds
//! none) and `opening` (the hole under the ring, cut through whatever ground fills it). They are found from the map
//! alone, so every chunk agrees on them whichever is generated first.
use super::{DRY, World, ops, smooth};
use std::{cell::RefCell, collections::HashMap, f64::consts::PI, sync::Arc};

/// The cell each arch site belongs to, in blocks.
pub const SITE: i32 = 384;
/// The share of cells searched for an arch: on a cliffed coast, and in dry country.
const SEA_CHANCE: f64 = 0.45;
const DESERT_CHANCE: f64 = 0.8;
const BRIDGE_CHANCE: f64 = 0.8;
/// The largest reach of an arch from its centre: sites keep this far inside their cell, so a block only ever needs
/// its own cell's arch.
const REACH: f64 = 40.0;
/// Sea level, and a sea arch's springing line (a block under it, so the sea runs through).
const SEA: f64 = 63.0;
const SEA_BASE: f64 = 61.0;
/// Candidate points searched in a cell (a square grid of this many a side).
const SEARCH: usize = 7;
/// How far either side of a fin's crest its feet are looked for, and a desert window's breadth: through the fin
/// (3 to 9 blocks thick) and short of the next fin over (the joints are 26 apart).
const FIN_SIDE: f64 = 8.0;
const FIN_WINDOW: f64 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sea,
    Desert,
    Bridge,
}

/// One arch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arch {
    pub kind: Kind,
    /// Its centre (x, z), and the direction its span runs (a unit vector).
    pub centre: [f64; 2],
    pub dir: [f64; 2],
    /// The height its ring stands on (the springing line): below it, legs (and a desert arch's fin) to the ground.
    pub base: f64,
    /// The ring's radius to the middle of its rock, the rock's thickness and the arch's breadth across its span.
    pub radius: f64,
    pub thick: f64,
    pub breadth: f64,
    /// Height over width: above 1 a tall arch, below a flat one.
    pub rise: f64,
    /// The ring's squareness: 2 round, higher flatter at the crown and straighter in the legs.
    pub square: f64,
    /// The ground at its two feet (+dir, -dir), and how far down its rock reaches (absolute y).
    pub feet: [f64; 2],
    pub floor: f64,
    seed: u64,
}

/// The arch of a site cell, if it has one.
pub fn site(world: &Arc<World>, cx: i32, cz: i32) -> Option<Arch> {
    let mut r = ops::Rng::new(ops::mix(&[world.seed, cx as i64 as u64, cz as i64 as u64, 0xA2C5]));
    let (roll, seed) = (r.f64(), r.next_u64());
    if roll >= SEA_CHANCE.max(DESERT_CHANCE) {
        return None;
    }
    let span = SITE as f64 - 2.0 * REACH;
    // the candidates in a shuffled order
    let mut order: Vec<usize> = (0..SEARCH * SEARCH).collect();
    for i in (1..order.len()).rev() {
        order.swap(i, r.int(0, i as i64 + 1) as usize);
    }
    for k in order {
        let (i, j) = (k % SEARCH, k / SEARCH);
        let p = [
            (cx * SITE) as f64 + REACH + span * (i as f64 + r.f64()) / SEARCH as f64,
            (cz * SITE) as f64 + REACH + span * (j as f64 + r.f64()) / SEARCH as f64,
        ];
        let found = if roll < SEA_CHANCE { sea(world, p, seed) } else { None }
            .or_else(|| if roll < DESERT_CHANCE { desert(world, p, seed) } else { None })
            .or_else(|| if roll < BRIDGE_CHANCE { bridge(world, p, seed) } else { None });
        if found.is_some() {
            return found;
        }
    }
    None
}

fn column(world: &Arc<World>, p: [f64; 2]) -> super::Column {
    world.cached_column(p[0].floor() as i32, p[1].floor() as i32)
}

fn ground(world: &Arc<World>, p: [f64; 2]) -> f64 {
    column(world, p).ground as f64
}

/// A stream at a point (an arch's legs would cut its water off).
fn wet(world: &Arc<World>, p: [f64; 2]) -> bool {
    let c = column(world, p);
    c.water != DRY
}

/// The direction the ground rises at a point, over `d` blocks either way (None where it's level).
fn uphill(world: &Arc<World>, p: [f64; 2], d: f64) -> Option<[f64; 2]> {
    let gx = ground(world, [p[0] + d, p[1]]) - ground(world, [p[0] - d, p[1]]);
    let gz = ground(world, [p[0], p[1] + d]) - ground(world, [p[0], p[1] - d]);
    let len = gx.hypot(gz);
    (len > 1.0).then(|| [gx / len, gz / len])
}

fn at(p: [f64; 2], dir: [f64; 2], along: f64) -> [f64; 2] {
    [p[0] + dir[0] * along, p[1] + dir[1] * along]
}

/// A sea arch at a waterline point of a cliffed coast.
fn sea(world: &Arc<World>, p: [f64; 2], seed: u64) -> Option<Arch> {
    let g = ground(world, p);
    if !(SEA - 5.0..=SEA).contains(&g) {
        return None;
    }
    let (mx, mz) = world.map_point(p[0].floor() as i32, p[1].floor() as i32);
    if cliffed(world.seed, mx, mz) < 0.6 {
        return None;
    }
    // (none on a volcano's cone, peaks.rs: its shore isn't a cliffed coast; one had stood out from an island's flank
    // as a turfed block)
    if column(world, p).peak == 2 || super::peaks::near(world, mx, mz).any(|v| matches!(v.kind, super::peaks::Kind::Volcano | super::peaks::Kind::Island)) {
        return None;
    }
    let inland = uphill(world, p, 8.0)?;
    // up the shallows to the waterline itself
    let mut p = p;
    for _ in 0..24 {
        if ground(world, at(p, inland, 2.0)) >= SEA {
            break;
        }
        p = at(p, inland, 2.0);
    }
    if ground(world, at(p, inland, 2.0)) < SEA {
        return None;
    }
    // the cliff's top within a few tens of blocks of the waterline
    let top = ground(world, at(p, inland, 18.0)).max(ground(world, at(p, inland, 32.0)));
    // cliffs inland; sea off it (under sea level, and not a lake, which has a water level of its own), even over a
    // shallow shelf
    let sea_off = |d: f64| {
        let c = column(world, at(p, inland, -d));
        (c.ground as f64) < SEA - 1.0 && c.water == DRY
    };
    // (far enough out that a basin under sea level inland, which fills like a lake, isn't taken for the sea)
    if top < SEA + 9.0 || ![22.0, 40.0, 64.0, 96.0].into_iter().all(sea_off) {
        return None;
    }
    if [0.0, 10.0, 20.0].iter().any(|&d| wet(world, at(p, inland, d))) {
        return None;
    }
    let mut r = ops::Rng::new(seed);
    // a headland's arch: the span out from the cliff, one leg in its foot and one in the sea, the crown about the
    // cliff's top (along the shore it would stand against the cliff's face and not be seen)
    let dir = inland;
    let rise = r.uniform(0.85, 1.3);
    let thick = r.uniform(4.0, 7.0);
    let radius = ((top - SEA_BASE) / rise - thick / 2.0).clamp(7.0, 18.0);
    let centre = at(p, inland, -radius * r.uniform(0.3, 0.6));
    let breadth = r.uniform(5.0, 4.0 + radius * 0.5);
    let feet = [ground(world, at(centre, dir, radius)), ground(world, at(centre, dir, -radius))];
    // (both feet under the ring's crown: not one up on the cliff's top)
    if feet.iter().any(|&f| f > SEA_BASE + radius * rise - thick) {
        return None;
    }
    Some(Arch {
        kind: Kind::Sea,
        centre,
        dir,
        base: SEA_BASE,
        radius,
        thick,
        breadth,
        rise,
        square: r.uniform(2.0, 2.8),
        floor: feet[0].min(feet[1]).min(ground(world, centre)) - 6.0,
        feet,
        seed: r.next_u64(),
    })
}

/// A desert arch: a window worn through a fin of the hot country's rock, the fin's crest left as its
/// span. Nothing is added: the window is only cut, so the arch is the fin's own rock, and it stands only where the
/// fin runs on solid either side of it.
fn desert(world: &Arc<World>, p: [f64; 2], seed: u64) -> Option<Arch> {
    let c = column(world, p);
    if arid(c.temperature as f64) < 0.5 {
        return None;
    }
    // onto the highest ground across the joints within half their spacing: a fin's crest, if one is there
    let a = joint_angle(world.seed);
    let normal = [-a.sin(), a.cos()];
    let p = (-13..=13)
        .map(|s| at(p, normal, s as f64))
        .max_by(|x, y| ground(world, *x).total_cmp(&ground(world, *y)))
        .unwrap_or(p);
    let crest = ground(world, p);
    if crest < SEA + 8.0 || wet(world, p) {
        return None;
    }
    // a fin: the ground falls away across the joints on both sides, by a fin's height (not a mountain ridge's)
    let across = normal;
    let drop = (crest - ground(world, at(p, across, FIN_SIDE))).min(crest - ground(world, at(p, across, -FIN_SIDE)));
    let rise_over = crest - ground(world, at(p, across, FIN_SIDE)).min(ground(world, at(p, across, -FIN_SIDE)));
    if drop < 9.0 || rise_over > 26.0 {
        return None;
    }
    let dir = [a.cos(), a.sin()];
    let mut r = ops::Rng::new(seed);
    // the window's sill a little above the fin's feet, its top a few blocks under the crest
    let foot = ground(world, at(p, across, FIN_SIDE)).max(ground(world, at(p, across, -FIN_SIDE)));
    let base = foot + r.uniform(1.0, 3.0);
    let crown = r.uniform(2.5, 4.5);
    let rise = r.uniform(0.55, 1.0);
    let inner = ((crest - crown - base) / rise).min(r.uniform(5.0, 11.0));
    if inner < 4.0 {
        return None;
    }
    // the fin runs on, as high, past both ends of the window
    for s in [inner * 0.5, inner, inner + 4.0] {
        for side in [1.0, -1.0] {
            if ground(world, at(p, dir, s * side)) < crest - 3.0 {
                return None;
            }
        }
    }
    let thick = 2.0;
    // and at its legs stands over the window's top
    for side in [1.0, -1.0] {
        if ground(world, at(p, dir, (inner + thick / 2.0) * side)) <= base + inner * rise {
            return None;
        }
    }
    Some(Arch {
        kind: Kind::Desert,
        centre: p,
        dir,
        base,
        radius: inner + thick / 2.0,
        thick,
        breadth: FIN_WINDOW,
        rise,
        square: r.uniform(2.0, 2.6),
        floor: foot - 6.0,
        feet: [foot, foot],
        seed: r.next_u64(),
    })
}

/// A natural bridge: over a stream in a gorge, from wall to wall, its springing line a few blocks over the water
/// and its crown under the walls' tops.
fn bridge(world: &Arc<World>, p: [f64; 2], seed: u64) -> Option<Arch> {
    // onto the nearest stream, if one is near: down the distance to the water
    let mut p = p;
    for _ in 0..4 {
        let d = column(world, p).to_water as f64;
        if d <= 0.0 {
            break;
        }
        if d > 24.0 {
            return None;
        }
        let gx = column(world, [p[0] + 2.0, p[1]]).to_water as f64 - column(world, [p[0] - 2.0, p[1]]).to_water as f64;
        let gz = column(world, [p[0], p[1] + 2.0]).to_water as f64 - column(world, [p[0], p[1] - 2.0]).to_water as f64;
        let len = gx.hypot(gz);
        if len < 0.5 {
            return None;
        }
        p = at(p, [-gx / len, -gz / len], d + 1.0);
    }
    let c = column(world, p);
    if c.water == DRY || c.channel == u32::MAX || (c.water as f64) < SEA + 8.0 {
        return None;
    }
    let level = c.water as f64;
    let across = uphill(world, p, 6.0)?;
    let base = level + 3.0;
    // out to each wall: the first ground standing over the springing line
    let wall = |side: f64| (1..=14).map(|s| s as f64).find(|&s| ground(world, at(p, across, s * side)) >= base + 1.0);
    let (a1, a2) = (wall(1.0)?, wall(-1.0)?);
    let centre = at(p, across, (a1 - a2) / 2.0);
    let inner = (a1 + a2) / 2.0;
    let mut r = ops::Rng::new(seed);
    let thick = r.uniform(3.0, 5.0);
    let radius = inner + thick / 2.0;
    if !(3.5..=13.0).contains(&inner) {
        return None;
    }
    // walled: both sides stand well over the water past its legs, and the crown fits under the lower of them
    let top = ground(world, at(centre, across, radius + 4.0)).min(ground(world, at(centre, across, -radius - 4.0)));
    if top < base + 10.0 {
        return None;
    }
    // sheer: each wall stands most of the way to its top within a few blocks of the span's foot (a gorge, not a
    // valley the legs would stand free in)
    for (a, side) in [(a1, 1.0), (a2, -1.0)] {
        if ground(world, at(p, across, (a + 3.0) * side)) < base + 0.6 * (top - base) {
            return None;
        }
    }
    let rise = ((top - base - thick) / radius).clamp(0.5, 1.2);
    if base + radius * rise + thick / 2.0 > top + 1.0 {
        return None;
    }
    // the stream runs on under it (the span's breadth along the stream)
    let along = [-across[1], across[0]];
    let breadth = r.uniform(4.0, 8.0);
    if [-breadth, breadth].iter().any(|&b| !wet(world, at(p, along, b))) {
        return None;
    }
    Some(Arch {
        kind: Kind::Bridge,
        centre,
        dir: across,
        base,
        radius,
        thick,
        breadth,
        rise,
        square: r.uniform(2.2, 3.0),
        floor: level - 4.0,
        // (the gorge's walls are its legs: no flared feet standing up the walls)
        feet: [base, base],
        seed: r.next_u64(),
    })
}

/// The arch whose cell holds a block column, from a small per-thread cache (most samples ask the same few cells).
pub fn near(world: &Arc<World>, x: i32, z: i32) -> Option<Arch> {
    type Cache = HashMap<(usize, i32, i32), Option<Arch>>;
    thread_local! {
        static CACHE: RefCell<Cache> = RefCell::new(HashMap::new());
    }
    let (cx, cz) = (x.div_euclid(SITE), z.div_euclid(SITE));
    let key = (Arc::as_ptr(world) as usize, cx, cz);
    if let Some(a) = CACHE.with(|c| c.borrow().get(&key).copied()) {
        return a;
    }
    let a = site(world, cx, cz);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 4096 {
            c.clear();
        }
        c.insert(key, a);
    });
    a
}

/// A block in an arch's frame: along its span, across it, and up from its springing line in units of its rise.
fn frame(a: &Arch, x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let (dx, dz) = (x - a.centre[0], z - a.centre[1]);
    (dx * a.dir[0] + dz * a.dir[1], -dx * a.dir[1] + dz * a.dir[0], (y - a.base) / a.rise)
}

impl Arch {
    /// The ring's "radius" at a point of its plane: a superellipse's, square-ish as `square` rises.
    fn ring_r(&self, u: f64, h: f64) -> f64 {
        (u.abs().powf(self.square) + h.abs().powf(self.square)).powf(1.0 / self.square)
    }

    /// How far (blocks) a point lies inside the rock: positive in it.
    pub fn solid(&self, x: f64, y: f64, z: f64) -> f64 {
        let (u, v, h) = frame(self, x, y, z);
        if self.kind == Kind::Desert || u.abs() > REACH || v.abs() > REACH || y < self.floor {
            return -REACH;
        }
        // the ring above the springing line, upright legs below it; thickness wandering along it
        let (r, theta) = if h >= 0.0 { (self.ring_r(u, h), h.atan2(u.abs())) } else { (u.abs(), 0.0) };
        let side = if u >= 0.0 { 0.0 } else { 7.0 };
        let lumpy = 1.0 + 0.3 * ops::perlin(self.seed, theta * 1.7 + side, 0.37);
        let thick = self.thick * lumpy * (1.0 + 0.25 * (1.0 - theta / (PI / 2.0)));
        let ring = thick / 2.0 - (r - self.radius).abs();
        let breadth =
            self.breadth * (0.8 + 0.2 * theta.cos()) * (1.0 + 0.2 * ops::perlin(self.seed ^ 2, theta * 2.0, 1.3));
        let mut rock = ring.min(breadth / 2.0 - v.abs());
        // rock round each foot, flaring out at the ground
        for (k, foot) in [self.radius, -self.radius].into_iter().enumerate() {
            let d = (u - foot).hypot(v * 0.8);
            let above = y - self.feet[k];
            if above > 7.0 {
                continue;
            }
            let flare = (1.0 - above / 7.0).min(1.0);
            // (never into the hole: at most most of the way in from the foot), ending 7 blocks over the ground
            rock = rock.max(((self.thick * 0.6 + 3.5 * flare).min(self.radius * 0.6) - d).min(7.0 - above));
        }
        let rough = 0.8 * ops::perlin(self.seed ^ 1, (u + v) * 0.25, y * 0.25);
        rock + rough
    }

    /// How far (blocks) a point lies inside the hole under the ring: positive in it.
    pub fn opening(&self, x: f64, y: f64, z: f64) -> f64 {
        let (u, v, h) = frame(self, x, y, z);
        if h < 0.0 || u.abs() > REACH || v.abs() > REACH {
            return -REACH;
        }
        let inner = self.radius - self.thick * 0.5;
        (inner - self.ring_r(u, h)).min(self.breadth / 2.0 + 1.0 - v.abs())
    }

    /// Whether a column is under the arch's rock (for bare rock there, not grass or sand).
    pub fn covers(&self, x: f64, z: f64) -> bool {
        let (u, v, _) = frame(self, x, self.base, z);
        u.abs() <= self.radius + self.thick + 3.0 && v.abs() <= self.breadth / 2.0 + 3.0
    }
}

/// The arches with their cells inside a square, for the preview and tests.
pub fn sites(world: &Arc<World>, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<Arch> {
    let mut out = Vec::new();
    for cz in z0.div_euclid(SITE)..=z1.div_euclid(SITE) {
        for cx in x0.div_euclid(SITE)..=x1.div_euclid(SITE) {
            out.extend(site(world, cx, cz));
        }
    }
    out
}

/// How cliffed the coast is at a map point (0 a beach, 1 cliffs): the same as mod.rs's sea cliffs.
fn cliffed(seed: u64, x: f64, z: f64) -> f64 {
    smooth(0.0, 0.35, ops::fbm(seed ^ 0xC058, x, z, 2000.0, 2))
}

/// How much a climate is hot country (the game's hot band, desert and badlands, from 0.55), 0..1.
fn arid(temperature: f64) -> f64 {
    smooth(0.48, 0.6, temperature)
}

/// The direction fins run in (radians from the map's x axis): one joint set for the world.
fn joint_angle(seed: u64) -> f64 {
    PI * (ops::mix(&[seed, 0xA29]) >> 11) as f64 / (1u64 << 53) as f64
}
