//! Cirques: the bowls glaciers leave high on mountainsides, each a flat floor with a shallow hollow in it (where a
//! tarn will lie) under a steep headwall, open on its downhill side over a lip.
//!
//! They are sited one or none to a map cell, from the map alone, like arches: a point high on a mountain's flank
//! (y 150..235), on a steep slope with a tall wall of ground above it uphill, where glaciers would have lain: the
//! floor no more than a little under the snow line and the wall's top above it. The bowl is
//! cut into the slope there, its floor at the slope's height at that point, so the ground below stays as the lip.
//!
//! Where the bowl holds water, a tarn lies in its hollow: its level a block under the lowest point of a closed ring
//! of ground round the hollow (sampled from the world's own columns), so it never spills.

use super::{Column, DRY, World, ops, surface};
use std::{cell::RefCell, collections::HashMap};

/// The cells cirques are sited in (map blocks), and how likely a cell is to try for one.
const CELL: f64 = 420.0;
const CHANCE: f64 = 0.7;
const TRIES: usize = 8;
/// The heights a cirque's floor lies between (y).
const FLOOR: (f64, f64) = (150.0, 235.0);
/// Its radius (blocks), least and most, and its hollow's depth.
const RADIUS: (f64, f64) = (40.0, 80.0);
const HOLLOW: (f64, f64) = (5.0, 9.0);
/// The most a moraine stands above the slope it lies on (blocks), and the most a rock threshold may (the slope ahead
/// that far under the floor at most).
const LIP: f64 = 5.0;
const THRESHOLD: f64 = 12.0;
/// How far under the snow line a floor may lie (blocks): ice reached that far down.
const UNDER_SNOW: f64 = 25.0;

#[derive(Clone, Copy, Debug)]
pub struct Cirque {
    /// The bowl's centre (map coordinates) and its opening's direction (downhill, unit).
    pub centre: [f64; 2],
    pub dir: [f64; 2],
    pub radius: f64,
    /// The floor's height (y) at its rim, the hollow's depth below that, and how high the headwall stands.
    pub floor: f64,
    pub hollow: f64,
    pub wall: f64,
    /// Whether its mouth is a rock threshold (a convex shoulder level with the floor, falling away outside), which
    /// can hold a tarn, rather than a low moraine on a slope too steep for one.
    pub threshold: bool,
}

fn site(world: &World, ci: i64, cj: i64) -> Option<Cirque> {
    let mut rng = ops::Rng::new(ops::mix(&[world.seed, ci as u64, cj as u64, 0xC14C]));
    if rng.f64() > CHANCE {
        return None;
    }
    for _ in 0..TRIES {
        let p = [(ci as f64 + rng.uniform(0.15, 0.85)) * CELL, (cj as f64 + rng.uniform(0.15, 0.85)) * CELL];
        let radius = rng.uniform(RADIUS.0, RADIUS.1);
        let hollow = rng.uniform(HOLLOW.0, HOLLOW.1);
        let Some((y, t)) = world.raw(p[0], p[1]) else { continue };
        let line = surface::snow_line(t);
        if !(FLOOR.0..FLOOR.1).contains(&y) || y < line - UNDER_SNOW {
            continue;
        }
        let h = |dx: f64, dz: f64| world.raw(p[0] + dx, p[1] + dz).map(|(y, _)| y);
        // the slope over the bowl's own size, not the crags'
        let (Some(e), Some(w), Some(s), Some(n)) = (h(24.0, 0.0), h(-24.0, 0.0), h(0.0, 24.0), h(0.0, -24.0)) else {
            continue;
        };
        let (gx, gz) = ((e - w) / 48.0, (s - n) / 48.0);
        let slope = gx.hypot(gz);
        if !(0.5..1.6).contains(&slope) {
            continue;
        }
        let dir = [-gx / slope, -gz / slope];
        // a wall behind: the ground uphill stands well above the floor
        let Some(back) = h(-dir[0] * radius * 1.1, -dir[1] * radius * 1.1) else { continue };
        if back < y + 0.8 * radius || back < line {
            continue;
        }
        // the bowl cut into the slope behind the point, its floor level with the ground there: below, the slope
        // falls away from the lip
        // a threshold where the slope ahead lies no more than THRESHOLD under the floor across the mouth
        let mut ahead = f64::MAX;
        for k in -3..=3 {
            let a = k as f64 * 0.35;
            let (s, c) = a.sin_cos();
            let d = [dir[0] * c - dir[1] * s, dir[1] * c + dir[0] * s];
            ahead = ahead.min(h(d[0] * radius * 0.6, d[1] * radius * 0.6).unwrap_or(f64::MIN));
        }
        let threshold = y - 1.0 - ahead <= THRESHOLD;
        return Some(Cirque { centre: p, dir, radius, floor: y, hollow, wall: back - y, threshold });
    }
    None
}

/// The cirque sited in a cell, from a small per-thread cache.
fn cell(world: &World, ci: i64, cj: i64) -> Option<Cirque> {
    type Cache = HashMap<(usize, i64, i64), Option<Cirque>>;
    thread_local! {
        static CACHE: RefCell<Cache> = RefCell::new(HashMap::new());
    }
    let key = (world as *const World as usize, ci, cj);
    if let Some(c) = CACHE.with(|c| c.borrow().get(&key).copied()) {
        return c;
    }
    let c = site(world, ci, cj);
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 4096 {
            cache.clear();
        }
        cache.insert(key, c);
    });
    c
}

type Neighbourhood = ((usize, i64, i64), [Option<Cirque>; 9]);
thread_local! {
    static LAST: std::cell::Cell<Option<Neighbourhood>> = const { std::cell::Cell::new(None) };
}

fn cell_coords(px: f64, pz: f64) -> (i64, i64) {
    ((px / CELL).floor() as i64, (pz / CELL).floor() as i64)
}

/// The cirques whose cells lie about a map point, in their original carve order.
pub fn about(world: &World, px: f64, pz: f64) -> impl Iterator<Item = Cirque> {
    let (ci, cj) = cell_coords(px, pz);
    let key = (world as *const World as usize, ci, cj);
    let sites = LAST.with(|last| {
        if let Some((old_key, sites)) = last.get()
            && old_key == key
        {
            return sites;
        }
        let sites = std::array::from_fn(|index| cell(world, ci + index as i64 % 3 - 1, cj + index as i64 / 3 - 1));
        last.set(Some((key, sites)));
        sites
    });
    sites.into_iter().flatten()
}

impl Cirque {
    /// How far a map point is from the bowl's centre, in radii: the outline lobed, a little longer downhill.
    pub fn distance(&self, seed: u64, px: f64, pz: f64) -> f64 {
        let (dx, dz) = (px - self.centre[0], pz - self.centre[1]);
        let a = dx * self.dir[0] + dz * self.dir[1];
        let b = -dx * self.dir[1] + dz * self.dir[0];
        let a = if a > 0.0 { a * 0.8 } else { a };
        let lobes = 1.0 + 0.22 * ops::fbm(seed ^ 0xC14D, px, pz, self.radius * 0.7, 2);
        a.hypot(b) / self.radius * lobes
    }

    /// The height (y) the bowl cuts the ground down to at a map point: the hollow in the middle, the floor rising
    /// to its rim, then the headwall, steepening, to above the ground round it.
    pub fn cut(&self, seed: u64, px: f64, pz: f64) -> f64 {
        let d = self.distance(seed, px, pz);
        // the floor: hummocky (moraine) about the hollow in its middle, rising a little towards the headwall
        // (the hollow round, not lobed like the bowl, so the ring of floor round it stays whole)
        let radial = (px - self.centre[0]).hypot(pz - self.centre[1]) / self.radius;
        let hummocks = 1.5 * ops::fbm(seed ^ 0xC14E, px, pz, 14.0, 2) * ((radial - 0.3) / 0.2).clamp(0.0, 1.0);
        // its edge wavy, so a tarn's shore isn't a circle (but never out past the ring that holds it)
        let edge = HOLLOW_R * (1.0 + 0.15 * ops::fbm(seed ^ 0xC150, px, pz, self.radius * 0.35, 2));
        let floor = self.floor + hummocks - self.hollow * (1.0 - (radial / edge).powi(2)).max(0.0);
        let s = ((d - 0.4) / 0.75).clamp(0.0, 1.0);
        let cut = floor + 1.4 * self.wall * s.powf(1.8) + 200.0 * (d - 1.15).max(0.0);
        // open downhill: past the lip nothing is cut, the slope falls away on its own
        let ahead = ((px - self.centre[0]) * self.dir[0] + (pz - self.centre[1]) * self.dir[1]) / self.radius;
        cut + 120.0 * ((ahead - 0.2) / 0.7).clamp(0.0, 1.0).powi(2)
    }

    /// The moraine across the bowl's mouth at a map point, which holds the hollow's water in: the crest's height
    /// (y), a little under the floor's level and hummocky, and how much of its full height stands here (0..1), least
    /// at its edges and its ends, which die into the bowl's sides.
    pub fn lip(&self, seed: u64, px: f64, pz: f64) -> (f64, f64) {
        let (dx, dz) = (px - self.centre[0], pz - self.centre[1]);
        // an arc round the hollow's front, following the rim, dying out towards the sides
        let ahead = (dx * self.dir[0] + dz * self.dir[1]) / self.radius;
        let radial = dx.hypot(dz) / self.radius;
        let front = ahead / radial.max(1e-6);
        let u = (radial - 0.5) / 0.2;
        let hummocks = 1.0 * ops::fbm(seed ^ 0xC14F, px, pz, 9.0, 2);
        if self.threshold {
            // a shoulder: level a little under the floor for a few blocks at the mouth, falling outside at the
            // rock's angle of rest to meet the slope, and steeply inside into the hollow; across the whole front
            let out = (radial - 0.56) * self.radius;
            let inside = (HOLLOW_R + 0.02 - radial) * self.radius;
            let crest = self.floor - 1.0 + 0.5 * hummocks - 0.7 * out.max(0.0) - 1.5 * inside.max(0.0)
                - 12.0 * (0.25 - front).max(0.0);
            let body = ((front + 0.1) / 0.35).clamp(0.0, 1.0);
            return (crest, body * (THRESHOLD + 2.0) / LIP);
        }
        let crest = self.floor - 1.0 + hummocks - 4.0 * u * u - 12.0 * (0.55 - front).max(0.0);
        let body = (1.0 - u * u).max(0.0) * ((front - 0.2) / 0.4).clamp(0.0, 1.0);
        (crest, body)
    }
}

/// The ground (y) at a map point with any cirques cut into it, the cut's edge eased over a few blocks.
pub fn carve(world: &World, px: f64, pz: f64, ground: f64) -> f64 {
    const K: f64 = 4.0;
    let mut g = ground;
    for c in about(world, px, pz) {
        // a smooth minimum, so the headwall's top rounds into the slope above it
        let cut = c.cut(world.seed, px, pz);
        let h = (0.5 + 0.5 * (cut - g) / K).clamp(0.0, 1.0);
        g = cut + (g - cut) * h - K * h * (1.0 - h);
        // the moraine laid over the slope below the lip, a smooth maximum
        // (a moraine is a low ridge: on a steep slope it stands a few blocks proud and holds no water)
        let (crest, body) = c.lip(world.seed, px, pz);
        let lip = crest.min(g + LIP * body);
        let h = (0.5 + 0.5 * (g - lip) / 2.0).clamp(0.0, 1.0);
        g = lip + (g - lip) * h + 2.0 * h * (1.0 - h);
    }
    g
}

/// A tarn's water reaches out to this far from the bowl's centre (in radii, plain distance), and the ring of ground
/// that holds it in is sampled across this band just outside.
const TARN: f64 = 0.46;
const RING: [f64; 2] = [0.47, 0.52];
/// The hollow's radius (in radii).
const HOLLOW_R: f64 = 0.4;
/// The least depth of water a tarn has at the bowl's centre (blocks).
const TARN_DEPTH: f64 = 2.0;

thread_local! {
    /// Set while a tarn is planned: the columns read then are the ground without any tarn's water.
    static PLANNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TARNS: RefCell<HashMap<(usize, u64, u64), Option<f64>>> = RefCell::new(HashMap::new());
}

/// The column at a map point (through the warp to the world's block).
fn column_at(world: &World, px: f64, pz: f64) -> Column {
    let (x, z) = world.unwarp(px, pz);
    world.column(x.floor() as i32, z.floor() as i32)
}

/// Dry land, no river near: a column that can hold a tarn in.
fn dry(c: &Column) -> bool {
    c.water == DRY && c.bank == DRY && c.floor == f32::MAX
}

/// A cirque's tarn level (water fills blocks under it), if its hollow holds water.
fn plan(world: &World, c: &Cirque) -> Option<f64> {
    let centre = column_at(world, c.centre[0], c.centre[1]);
    if !dry(&centre) {
        return None;
    }
    // the ring: rays a block apart at its outside, two samples across it on each
    let rays = (std::f64::consts::TAU * RING[1] * c.radius).ceil() as usize;
    let mut low = f64::MAX;
    for k in 0..rays {
        let a = std::f64::consts::TAU * k as f64 / rays as f64;
        for r in RING {
            let p = column_at(world, c.centre[0] + a.cos() * r * c.radius, c.centre[1] + a.sin() * r * c.radius);
            if !dry(&p) {
                return None;
            }
            low = low.min(p.ground as f64);
        }
    }
    let level = low.floor() - 1.0;
    (level - centre.ground as f64 >= TARN_DEPTH).then_some(level)
}

/// A cirque's tarn level, from a small per-thread cache; none while another tarn is being planned.
pub fn tarn(world: &World, c: &Cirque) -> Option<f64> {
    if PLANNING.with(|p| p.get()) {
        return None;
    }
    let key = (world as *const World as usize, c.centre[0].to_bits(), c.centre[1].to_bits());
    if let Some(t) = TARNS.with(|m| m.borrow().get(&key).copied()) {
        return t;
    }
    PLANNING.with(|p| p.set(true));
    let t = plan(world, c);
    PLANNING.with(|p| p.set(false));
    TARNS.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 4096 {
            m.clear();
        }
        m.insert(key, t);
    });
    t
}

/// A tarn's water in a column at a map point, if one lies there: its level, over ground lower than it.
pub fn water(world: &World, px: f64, pz: f64, ground: f64) -> Option<f64> {
    if PLANNING.with(|p| p.get()) {
        return None;
    }
    // Every candidate centre is inset by at least 0.15 * CELL (63 blocks) and the
    // largest tarn radius is 0.46 * 80 (36.8 blocks). A neighbour's tarn cannot reach us.
    let (ci, cj) = cell_coords(px, pz);
    let key = (world as *const World as usize, ci, cj);
    let c = LAST.with(|last| {
        if let Some((old, sites)) = last.get()
            && old == key
        {
            return sites[4];
        }
        cell(world, ci, cj)
    })?;
    let near = (px - c.centre[0]).hypot(pz - c.centre[1]) < TARN * c.radius;
    if !near {
        return None;
    }
    tarn(world, &c).filter(|&level| ground < level)
}
