//! Cirques: the bowls glaciers leave high on mountainsides, each a flat floor with a shallow hollow in it (where a
//! tarn will lie) under a steep headwall, open on its downhill side over a lip.
//!
//! They are sited one or none to a map cell, from the map alone, like arches: a point high on a mountain's flank
//! (y 150..235), on a steady slope with a wall of ground well above it uphill, out of the hot country. The bowl is
//! cut into the slope there, its floor at the slope's height at that point, so the ground below stays as the lip.

use super::{World, ops};
use std::{cell::RefCell, collections::HashMap};

/// The cells cirques are sited in (map blocks), and how likely a cell is to try for one.
const CELL: f64 = 420.0;
const CHANCE: f64 = 0.7;
const TRIES: usize = 8;
/// The heights a cirque's floor lies between (y).
const FLOOR: (f64, f64) = (150.0, 235.0);
/// Its radius (blocks), least and most, and its hollow's depth.
const RADIUS: (f64, f64) = (40.0, 80.0);
const HOLLOW: (f64, f64) = (3.0, 7.0);
/// No glaciers in the hot band.
const HOT: f64 = 0.55;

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
        if !(FLOOR.0..FLOOR.1).contains(&y) || t > HOT {
            continue;
        }
        let h = |dx: f64, dz: f64| world.raw(p[0] + dx, p[1] + dz).map(|(y, _)| y);
        // the slope over the bowl's own size, not the crags'
        let (Some(e), Some(w), Some(s), Some(n)) = (h(24.0, 0.0), h(-24.0, 0.0), h(0.0, 24.0), h(0.0, -24.0)) else {
            continue;
        };
        let (gx, gz) = ((e - w) / 48.0, (s - n) / 48.0);
        let slope = gx.hypot(gz);
        if !(0.35..1.6).contains(&slope) {
            continue;
        }
        let dir = [-gx / slope, -gz / slope];
        // a wall behind: the ground uphill stands well above the floor
        let Some(back) = h(-dir[0] * radius * 1.1, -dir[1] * radius * 1.1) else { continue };
        if back < y + 0.5 * radius {
            continue;
        }
        // the bowl cut into the slope behind the point, its floor level with the ground there: below, the slope
        // falls away from the lip
        return Some(Cirque { centre: p, dir, radius, floor: y, hollow, wall: back - y });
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

/// The cirques whose cells lie about a map point.
pub fn about(world: &World, px: f64, pz: f64) -> impl Iterator<Item = Cirque> + '_ {
    let (ci, cj) = ((px / CELL).floor() as i64, (pz / CELL).floor() as i64);
    (-1..=1).flat_map(move |dj| (-1..=1).filter_map(move |di| cell(world, ci + di, cj + dj)))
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
        // the floor: hummocky (moraine), with the hollow in its middle, rising a little towards the headwall
        let hummocks = 1.5 * ops::fbm(seed ^ 0xC14E, px, pz, 14.0, 2);
        let floor = self.floor + hummocks - self.hollow * (1.0 - (d / 0.55).powi(2)).max(0.0);
        let s = ((d - 0.4) / 0.75).clamp(0.0, 1.0);
        let cut = floor + 1.4 * self.wall * s.powf(1.8) + 200.0 * (d - 1.15).max(0.0);
        // open downhill: past the lip nothing is cut, the slope falls away on its own
        let ahead = ((px - self.centre[0]) * self.dir[0] + (pz - self.centre[1]) * self.dir[1]) / self.radius;
        cut + 300.0 * ((ahead - 0.1) / 0.4).clamp(0.0, 1.0).powi(2)
    }

    /// The moraine across the bowl's mouth at a map point (its crest's height, y), which holds the hollow's water
    /// in: a low ridge just below the floor's level, hummocky, its ends dying into the bowl's sides.
    pub fn lip(&self, seed: u64, px: f64, pz: f64) -> f64 {
        let (dx, dz) = (px - self.centre[0], pz - self.centre[1]);
        let ahead = (dx * self.dir[0] + dz * self.dir[1]) / self.radius;
        let across = (-dx * self.dir[1] + dz * self.dir[0]).abs() / self.radius;
        let u = (ahead - 0.42) / 0.16;
        let hummocks = 1.0 * ops::fbm(seed ^ 0xC14F, px, pz, 9.0, 2);
        self.floor - 0.5 + hummocks - 4.0 * u * u - 40.0 * (across - 0.55).max(0.0)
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
        let lip = c.lip(world.seed, px, pz);
        let h = (0.5 + 0.5 * (g - lip) / 2.0).clamp(0.0, 1.0);
        g = lip + (g - lip) * h + 2.0 * h * (1.0 - h);
    }
    g
}
