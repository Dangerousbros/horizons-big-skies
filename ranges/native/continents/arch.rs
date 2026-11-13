//! Natural arches: rings of rock standing on rugged ground and cliffed coasts, at most one in each SITE-block cell
//! of the world. terrain.rs reads them as two densities: `solid` (the ring, its legs down into the ground) and
//! `opening` (the hole under the ring, cut through whatever ground fills it). They are found from the map alone, so
//! every chunk agrees on them whichever is generated first.
use super::{DRY, World, ops};
use std::{cell::RefCell, collections::HashMap, f64::consts::PI, sync::Arc};

/// The cell each arch site belongs to, in blocks.
pub const SITE: i32 = 384;
/// The share of cells offered an arch (before the ground is checked).
const CHANCE: f64 = 0.4;
/// The largest reach of an arch from its centre: sites keep this far inside their cell, so a block only ever needs
/// its own cell's arch.
const REACH: f64 = 40.0;
/// Sea level: arches stand at least a block above it.
const SEA: f64 = 63.0;

/// One arch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arch {
    /// Its centre (x, z), and the direction its span runs (a unit vector).
    pub centre: [f64; 2],
    pub dir: [f64; 2],
    /// The height its ring stands on (the springing line): its legs meet the ground under it.
    pub base: f64,
    /// The ring's radius to the middle of its rock, the rock's thickness and the arch's breadth across its span.
    pub radius: f64,
    pub thick: f64,
    pub breadth: f64,
    /// Height over width: above 1 a tall arch, below a flat one.
    pub rise: f64,
    /// How far down the legs reach (absolute y): a few blocks into the lower foot's ground.
    pub floor: f64,
    seed: u64,
}

/// The arch of a site cell, if it has one.
pub fn site(world: &Arc<World>, cx: i32, cz: i32) -> Option<Arch> {
    let mut r = ops::Rng::new(ops::mix(&[world.seed, cx as i64 as u64, cz as i64 as u64, 0xA2C4]));
    if r.f64() >= CHANCE {
        return None;
    }
    let span = SITE as f64 - 2.0 * REACH;
    let centre = [
        (cx * SITE) as f64 + REACH + r.f64() * span,
        (cz * SITE) as f64 + REACH + r.f64() * span,
    ];
    let angle = r.f64() * PI;
    let dir = [angle.cos(), angle.sin()];
    let radius = r.uniform(9.0, 20.0);
    let thick = r.uniform(4.0, 2.0 + radius * 0.35);
    let breadth = r.uniform(5.0, 4.0 + radius * 0.5);
    let rise = r.uniform(0.8, 1.35);
    let seed = r.next_u64();

    let at = |dx: f64, dz: f64| world.cached_column((centre[0] + dx).floor() as i32, (centre[1] + dz).floor() as i32);
    // no river or lake under it: its water would be cut off by the legs
    let wet = |c: &super::Column| c.floor < f32::MAX || c.bank != DRY || (c.water != DRY && c.ground >= SEA as f32);
    let feet = [at(dir[0] * radius, dir[1] * radius), at(-dir[0] * radius, -dir[1] * radius)];
    let middle = at(0.0, 0.0);
    if feet.iter().chain([&middle]).any(wet) {
        return None;
    }
    let (g1, g2, gm) = (feet[0].ground as f64, feet[1].ground as f64, middle.ground as f64);
    // one foot at least on land, the two not a cliff's height apart, and not on a summit's snow
    if g1.max(g2) < SEA + 1.0 || (g1 - g2).abs() > radius * 0.8 || g1.max(g2) > 220.0 {
        return None;
    }
    // rugged ground or a coast: the relief around it
    let mut low = f64::MAX;
    let mut high = f64::MIN;
    for k in 0..8 {
        let a = k as f64 * PI / 4.0;
        let g = at(a.cos() * 36.0, a.sin() * 36.0).ground as f64;
        low = low.min(g);
        high = high.max(g);
    }
    let coast = low < SEA - 1.0;
    if high - low < 12.0 && !coast {
        return None;
    }
    let base = g1.max(g2).max(SEA + 1.0) + 1.0;
    // a ring buried more than half its height under the ground between its feet is a tunnel, not an arch
    if gm > base + radius * rise * 0.5 {
        return None;
    }
    Some(Arch { centre, dir, base, radius, thick, breadth, rise, floor: g1.min(g2).min(gm) - 6.0, seed })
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
    /// How far (blocks) a point lies inside the rock: positive in it.
    pub fn solid(&self, x: f64, y: f64, z: f64) -> f64 {
        let (u, v, h) = frame(self, x, y, z);
        if u.abs() > REACH || v.abs() > REACH || y < self.floor {
            return -REACH;
        }
        // the ring above the springing line, upright legs below it, thicker towards the ground
        let (r, theta) = if h >= 0.0 { (u.hypot(h), h.atan2(u.abs())) } else { (u.abs(), 0.0) };
        let lumpy = 1.0 + 0.18 * ops::perlin(self.seed, theta * 2.5, 0.37);
        let thick = self.thick * lumpy * (1.0 + 0.35 * (1.0 - theta / (PI / 2.0)) + 0.06 * (-h).max(0.0));
        let ring = thick / 2.0 - (r - self.radius).abs();
        // narrower at the crown than at the feet
        let breadth = self.breadth * (0.75 + 0.25 * theta.cos()) * (1.0 + 0.05 * (-h).max(0.0));
        let side = breadth / 2.0 - v.abs();
        let rough = 0.8 * ops::perlin(self.seed ^ 1, (u + v) * 0.25, y * 0.25);
        ring.min(side) + rough
    }

    /// How far (blocks) a point lies inside the hole under the ring: positive in it.
    pub fn opening(&self, x: f64, y: f64, z: f64) -> f64 {
        let (u, v, h) = frame(self, x, y, z);
        if h < 0.0 || u.abs() > REACH || v.abs() > REACH {
            return -REACH;
        }
        let inner = self.radius - self.thick * 0.5;
        (inner - u.hypot(h)).min(self.breadth / 2.0 + 2.0 - v.abs())
    }

    /// Whether a column is under the arch's rock (for bare rock there, not grass).
    pub fn covers(&self, x: f64, z: f64) -> bool {
        let (u, v, _) = frame(self, x, self.base, z);
        u.abs() <= self.radius + self.thick && v.abs() <= self.breadth / 2.0 + 1.0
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
