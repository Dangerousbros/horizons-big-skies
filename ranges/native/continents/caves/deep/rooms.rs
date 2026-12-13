//! The deep tier's great rooms (docs/caves.md 2.1, 2.2, 2.4): the crystal geode, the mushroom grove and the copper
//! works. Each is laid out once (its shapes and set pieces), then answered column by column.

use super::super::super::{World, ops};
use super::super::Cell;
use super::{
    no,
    Deep, FLOOR, Planned, Put, SIDES, TOP, Type, add, clear_of_structures, copper, fbm3, ground_suits, hash3, noise3,
    state,
};
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::Arc;

/// Budding amethyst a crystal cave holds at most: twice an average vanilla geode's (`amethyst_geode`, measured by
/// the engine probe: docs/caves.md *Counts*).
pub const BUDDING_CAP: f64 = 2.0 * VANILLA_GEODE_BUDDING;
/// An average vanilla geode's budding amethyst: caves_probe's count over vanilla geodes (seed 20261112, 256 chunks
/// decorated: 7 geodes, 8 to 51 each, mean 25.3).
pub const VANILLA_GEODE_BUDDING: f64 = 25.3;
/// Copper-family blocks a copper cave may hold at most (cut, chiseled, grates, bars, chain, bulbs, lanterns, rods),
/// and lit bulbs.
pub const COPPER_CAP: usize = 1200;
/// Vanilla's copper ore in a chunk of these worlds: caves_probe's mean over 256 decorated chunks (seed 20261112) is
/// 126.9, and about 100 in the copper caves' own chunks with the deep caves off.
pub const VANILLA_COPPER_PER_CHUNK: f64 = 126.9;
/// A copper cave's own ore, at most this a chunk over the chunks it spans: under a third of the vanilla amount, so the
/// chunks keep well within vanilla's spread (the probe: about 100 a chunk off, 130 on).
pub const COPPER_ORE_PER_CHUNK: f64 = 40.0;
/// Lit copper bulbs a copper cave holds at most (its gear hubs: about nine a gear).
pub const BULB_CAP: usize = 60;

fn bounds(c: [f64; 3], r: [f64; 3], pad: f64) -> ([i32; 3], [i32; 3]) {
    (
        [(c[0] - r[0] - pad).floor() as i32, (c[1] - r[1] - pad).floor() as i32, (c[2] - r[2] - pad).floor() as i32],
        [(c[0] + r[0] + pad).ceil() as i32, (c[1] + r[1] + pad).ceil() as i32, (c[2] + r[2] + pad).ceil() as i32],
    )
}

fn grow(a: ([i32; 3], [i32; 3]), b: ([i32; 3], [i32; 3])) -> ([i32; 3], [i32; 3]) {
    (
        [a.0[0].min(b.0[0]), a.0[1].min(b.0[1]), a.0[2].min(b.0[2])],
        [a.1[0].max(b.1[0]), a.1[1].max(b.1[1]), a.1[2].max(b.1[2])],
    )
}

/// The distance from p to segment a b, and how far along it (0..1).
fn seg(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> (f64, f64) {
    let v = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let w = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let l2 = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).max(1e-9);
    let t = ((w[0] * v[0] + w[1] * v[1] + w[2] * v[2]) / l2).clamp(0.0, 1.0);
    let d = [w[0] - t * v[0], w[1] - t * v[1], w[2] - t * v[2]];
    ((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(), t)
}

/// A tunnel out of a room into the rock round it (where vanilla's caves will most likely cross it).
#[derive(Clone, Copy, Debug)]
pub struct Tunnel {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub r: f64,
}

impl Tunnel {
    /// The tunnel's air at a block (a flat-floored tube), its sealed ring (fluids kept out), or neither.
    fn at(&self, p: [f64; 3]) -> Option<bool> {
        let (d, t) = seg(p, self.a, self.b);
        let floor = self.a[1] + (self.b[1] - self.a[1]) * t - self.r * 0.55;
        if d < self.r && p[1] > floor {
            Some(true)
        } else if d < self.r + 1.5 {
            Some(false)
        } else {
            None
        }
    }
}

fn tunnels(rng: &mut ops::Rng, from: [f64; 3], reach: f64, count: usize, r: (f64, f64)) -> Vec<Tunnel> {
    (0..count)
        .map(|k| {
            let a = rng.uniform(0.0, TAU) + k as f64 * TAU / count as f64;
            let len = reach + rng.uniform(30.0, 55.0);
            let rise = rng.uniform(-6.0, 6.0);
            let b = [from[0] + len * a.cos(), (from[1] + rise).clamp(f64::from(FLOOR) + 3.0, f64::from(TOP) - 4.0), from[2] + len * a.sin()];
            Tunnel { a: from, b, r: rng.uniform(r.0, r.1) }
        })
        .collect()
}

// ---- the crystal geode -----------------------------------------------------------------------------------------------

/// A crystal spire: its foot (in the shell), the way it leans, its length and its radius at the foot.
#[derive(Clone, Copy, Debug)]
struct Spire {
    a: [f64; 3],
    d: [f64; 3],
    len: f64,
    r: f64,
    /// All tinted glass (dark against the violet walls), else amethyst with a glass tip.
    glass: bool,
}

pub struct Geode {
    seed: u64,
    c: [f64; 3],
    r: [f64; 3],
    floor: i32,
    pool: ([f64; 2], f64),
    spires: Vec<Spire>,
    tunnels: Vec<Tunnel>,
    budding: f64,
}

/// The geode's layers outward from its hollow (blocks): amethyst, calcite, smooth basalt.
const INNER: f64 = 1.5;
const MIDDLE: f64 = 3.0;
const OUTER: f64 = 5.5;

impl Geode {
    /// How far a block lies outside the hollow's surface (blocks; under 0 inside).
    fn depth(&self, p: [f64; 3]) -> f64 {
        let q = [(p[0] - self.c[0]) / self.r[0], (p[1] - self.c[1]) / self.r[1], (p[2] - self.c[2]) / self.r[2]];
        let d = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt().max(1e-6);
        let g = ((q[0] / self.r[0]).powi(2) + (q[1] / self.r[1]).powi(2) + (q[2] / self.r[2]).powi(2)).sqrt() / d;
        let lumps = 0.08 * fbm3(self.seed, p[0], p[1], p[2], 11.0);
        (d + lumps - 1.0) / g.max(1e-6)
    }

    fn spire(&self, p: [f64; 3]) -> Option<&'static str> {
        for s in &self.spires {
            let b = [s.a[0] + s.d[0] * s.len, s.a[1] + s.d[1] * s.len, s.a[2] + s.d[2] * s.len];
            let (d, t) = seg(p, s.a, b);
            let r = s.r * (1.0 - 0.7 * t);
            if d <= r {
                let glass = s.glass || t > 0.75;
                return Some(if glass { "minecraft:tinted_glass" } else { "minecraft:amethyst_block" });
            }
        }
        None
    }

    pub fn column(&self, x: i32, z: i32, out: &mut Vec<(i32, Put)>) {
        let lo = (self.c[1] - self.r[1] - OUTER - 1.0).floor() as i32;
        let hi = (self.c[1] + self.r[1] + OUTER + 1.0).ceil() as i32;
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        let in_pool = (fx - self.pool.0[0]).hypot(fz - self.pool.0[1]) < self.pool.1 + 1.5 * noise3(self.seed ^ 7, fx, 0.0, fz, 5.0);
        for y in lo..=hi.min(TOP) {
            let p = [fx, f64::from(y) + 0.5, fz];
            let t = self.depth(p);
            let tunnel = self.tunnels.iter().find_map(|tn| tn.at(p));
            let put = if let Some(b) = self.spire(p).filter(|_| t < OUTER) {
                Some(Put::Set(b))
            } else if t <= 0.0 {
                if y < self.floor {
                    Some(Put::Set("minecraft:calcite"))
                } else if y == self.floor {
                    Some(if in_pool {
                        Put::Set("minecraft:water")
                    } else if hash3(self.seed, x, y, z, 3) < 0.55 {
                        Put::Set("minecraft:amethyst_block")
                    } else {
                        Put::Set("minecraft:calcite")
                    })
                } else if y == self.floor - 1 && in_pool {
                    Some(Put::Set("minecraft:water"))
                } else {
                    Some(Put::Set("minecraft:air"))
                }
            } else if tunnel == Some(true) {
                Some(Put::Set("minecraft:air"))
            } else if t < INNER {
                Some(Put::Set(if hash3(self.seed, x, y, z, 1) < self.budding {
                    "minecraft:budding_amethyst"
                } else {
                    "minecraft:amethyst_block"
                }))
            } else if t < MIDDLE {
                Some(Put::Set("minecraft:calcite"))
            } else if t < OUTER {
                Some(Put::Set("minecraft:smooth_basalt"))
            } else if tunnel == Some(false) {
                Some(Put::Damp("minecraft:deepslate"))
            } else {
                None
            };
            // a pool block next to the floor's edge stays water only inside the floor (the floor itself holds it)
            if let Some(put) = put {
                out.push((y, put));
            }
        }
    }

    pub fn decorate(&self, site: &Deep, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell, plan: &mut Vec<([i32; 3], &'static str)>) {
        let planned = Planned::new(site, x0, z0, 1);
        let amethyst = |b: Option<&str>| matches!(b, Some("minecraft:amethyst_block" | "minecraft:budding_amethyst"));
        for (x, z, puts) in planned.in_chunk(x0, z0) {
            for &(y, put) in puts {
                if put != Put::Set("minecraft:air") {
                    continue;
                }
                let p = [x, y, z];
                for (d, facing) in SIDES {
                    let n = add(p, d);
                    if !amethyst(planned.at(n)) || look(n) == Cell::Air || look(p) != Cell::Air {
                        continue;
                    }
                    let h = hash3(self.seed, x, y, z, 0xB0D);
                    // clusters and buds on about a third of the inner faces: the cave lit violet by its own crystal
                    let bud = if h < 0.12 {
                        "amethyst_cluster"
                    } else if h < 0.21 {
                        "large_amethyst_bud"
                    } else if h < 0.27 {
                        "medium_amethyst_bud"
                    } else if h < 0.32 {
                        "small_amethyst_bud"
                    } else {
                        break;
                    };
                    plan.push((p, state(format!("minecraft:{bud}[facing={facing},waterlogged=false]"))));
                    break;
                }
            }
        }
    }

    /// Where to stand to see the chamber across its pool: by the far wall from it, looking over the pool.
    pub fn showpiece(&self) -> ([f64; 3], f64, f64) {
        let (dx, dz) = (self.pool.0[0] - self.c[0], self.pool.0[1] - self.c[2]);
        let l = dx.hypot(dz).max(1e-6);
        let (ux, uz) = (dx / l, dz / l);
        let y = f64::from(self.floor) + 3.6;
        let target = [self.pool.0[0], y - 2.0, self.pool.0[1]];
        // the first place back from the far wall, a little aside if need be, whose sight of the pool no spire crosses
        let clear = |e: [f64; 3]| {
            // a fan of sight: to the pool's middle, and to either side of it
            [-9.0, 0.0, 9.0].iter().all(|&side| {
                let t0 = [target[0] - side * uz, target[1], target[2] + side * ux];
                let d = (t0[0] - e[0]).hypot(t0[2] - e[2]);
                (0..d.ceil() as i32).all(|k| {
                    let t = f64::from(k) / d.max(1.0);
                    let p = [e[0] + (t0[0] - e[0]) * t, e[1] + (t0[1] - e[1]) * t, e[2] + (t0[2] - e[2]) * t];
                    self.spire(p).is_none() && self.spire([p[0], p[1] + 1.5, p[2]]).is_none()
                })
            })
        };
        let mut eye = [self.c[0] - 0.55 * self.r[0] * ux, y, self.c[2] - 0.55 * self.r[2] * uz];
        'find: for back in [0.55, 0.45, 0.35, 0.25, 0.15] {
            for aside in [0.0, 0.2, -0.2, 0.4, -0.4] {
                let e = [self.c[0] - back * self.r[0] * ux - aside * self.r[0] * uz, y, self.c[2] - back * self.r[2] * uz + aside * self.r[2] * ux];
                if clear(e) {
                    eye = e;
                    break 'find;
                }
            }
        }
        let yaw = (target[2] - eye[2]).atan2(target[0] - eye[0]).to_degrees();
        (eye, yaw, -8.0)
    }

    /// The blocks named `name` the geode leaves over its box (the last put at a height, as the fill does).
    fn count(&self, (min, max): ([i32; 3], [i32; 3]), name: &str) -> usize {
        let mut n = 0;
        let mut out = Vec::new();
        let mut last: std::collections::HashMap<i32, &str> = std::collections::HashMap::new();
        for z in min[2]..=max[2] {
            for x in min[0]..=max[0] {
                out.clear();
                last.clear();
                self.column(x, z, &mut out);
                for &(y, p) in &out {
                    last.insert(y, p.block());
                }
                n += last.values().filter(|b| **b == name).count();
            }
        }
        n
    }

    /// The share of the amethyst layer that buds.
    pub fn budding_share(&self) -> f64 {
        self.budding
    }
}

pub fn geode(world: &Arc<World>, rng: &mut ops::Rng, at: [f64; 2]) -> Option<(Geode, ([i32; 3], [i32; 3]))> {
    let seed = ops::mix(&[world.seed(), rng.next_u64()]);
    let r = [rng.uniform(15.0, 30.0), rng.uniform(10.0, 16.0), rng.uniform(15.0, 30.0)];
    let lo = f64::from(FLOOR) + 0.55 * r[1] + 2.0;
    let hi = f64::from(TOP) - r[1] - OUTER - 1.0;
    if lo > hi {
        return no("floor");
    }
    let c = [at[0], rng.uniform(lo, hi).floor(), at[1]];
    let floor = (c[1] - 0.55 * r[1]).round() as i32;
    let reach = r[0].max(r[2]) + OUTER;
    if !ground_suits(world, Type::Crystal, at, reach, (c[1] - r[1]) as i32, (c[1] + r[1]) as i32) {
        return no("ground");
    }
    // spires from the floor up and the roof down, leaning in
    // few and slender, so the chamber's own volume reads
    let n = rng.int(5, 9) as usize;
    let mut spires = Vec::with_capacity(n);
    for _ in 0..n {
        let a = rng.uniform(0.0, TAU);
        let up = rng.f64() < 0.6;
        let el: f64 = if up { rng.uniform(-1.0, -0.25) } else { rng.uniform(0.3, 0.9) };
        let u = [a.cos() * (1.0 - el * el).sqrt(), el, a.sin() * (1.0 - el * el).sqrt()];
        let foot = [c[0] + r[0] * u[0] * 0.95, (c[1] + r[1] * u[1] * 0.95).max(f64::from(floor) - 1.0), c[2] + r[2] * u[2] * 0.95];
        let mut d = [-u[0] + rng.normal() * 0.35, -u[1] * 1.3 + rng.normal() * 0.2, -u[2] + rng.normal() * 0.35];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
        d = [d[0] / l, d[1] / l, d[2] / l];
        let len = rng.uniform(7.0, (1.1 * r[0].min(r[2])).min(22.0).max(8.0));
        spires.push(Spire { a: foot, d, len, r: rng.uniform(1.3, 2.1), glass: rng.f64() < 0.4 });
    }
    let pa = rng.uniform(0.0, TAU);
    let pool = ([c[0] + 0.35 * r[0] * pa.cos(), c[2] + 0.35 * r[2] * pa.sin()], rng.uniform(3.5, 7.0));
    let tunnels = tunnels(rng, [c[0], f64::from(floor) + 2.5, c[2]], reach, 2, (2.0, 2.7));
    let mut b = bounds(c, r, OUTER + 1.0);
    for t in &tunnels {
        b = grow(b, bounds([(t.a[0] + t.b[0]) / 2.0, (t.a[1] + t.b[1]) / 2.0, (t.a[2] + t.b[2]) / 2.0],
            [(t.b[0] - t.a[0]).abs() / 2.0, (t.b[1] - t.a[1]).abs() / 2.0, (t.b[2] - t.a[2]).abs() / 2.0], t.r + 2.0));
    }
    let pts: Vec<[f64; 2]> = vec![at];
    if !clear_of_structures(world, [f64::from(b.0[0]), f64::from(b.0[2]), f64::from(b.1[0]), f64::from(b.1[2])], &pts, reach + 60.0) {
        return no("structures");
    }
    b.1[1] = b.1[1].min(TOP);
    // the budding share: from the amethyst layer's own blocks, to come under the cap
    let mut g = Geode { seed, c, r, floor, pool, spires, tunnels, budding: 1.0 };
    let layer = g.count(b, "minecraft:budding_amethyst").max(1);
    g.budding = 0.9 * BUDDING_CAP / layer as f64;
    while g.count(b, "minecraft:budding_amethyst") as f64 > BUDDING_CAP {
        g.budding *= 0.85;
    }
    Some((g, b))
}

// ---- the mushroom grove ----------------------------------------------------------------------------------------------

/// A domed hall: a footprint (middle, radii), its floor's level, and its height.
#[derive(Clone, Copy, Debug)]
pub struct Dome {
    pub c: [f64; 2],
    pub r: [f64; 2],
    pub y0: i32,
    pub h: f64,
}

/// A set of domes (a hall and its grottos) with a terraced floor: the floor and roof over a column, if inside.
pub struct Domes {
    pub seed: u64,
    pub domes: Vec<Dome>,
}

impl Domes {
    /// How far out in the footprint a column is (under 1 inside), the dome that holds it most.
    pub fn reach(&self, x: f64, z: f64) -> Option<(f64, &Dome)> {
        let wob = 0.1 * ops::fbm(self.seed, x, z, 26.0, 2);
        self.domes
            .iter()
            .map(|d| ((((x - d.c[0]) / d.r[0]).powi(2) + ((z - d.c[1]) / d.r[1]).powi(2)).sqrt() + wob, d))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The terraces' step at a column (-2..2 blocks).
    pub fn terrace(&self, x: f64, z: f64) -> i32 {
        (2.4 * ops::fbm(self.seed ^ 0x7E2, x, z, 24.0, 2)).round() as i32
    }

    /// The floor (its top block) and roof (its highest air) over a column, if the hall covers it.
    pub fn span(&self, x: i32, z: i32) -> Option<(i32, i32)> {
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        let (r, d) = self.reach(fx, fz)?;
        if r >= 1.0 {
            return None;
        }
        let floor = d.y0 + self.terrace(fx, fz);
        let roof = d.y0 as f64 + d.h * (1.0 - r * r).sqrt().powf(0.8) + 2.0 * ops::fbm(self.seed ^ 0x500F, fx, fz, 14.0, 2);
        let roof = (roof.floor() as i32).min(TOP - 2);
        (roof - floor >= 3).then_some((floor, roof))
    }

    pub fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let mut b = ([i32::MAX; 3], [i32::MIN; 3]);
        for d in &self.domes {
            b = grow(b, bounds([d.c[0], f64::from(d.y0) + d.h / 2.0, d.c[1]], [d.r[0] * 1.15, d.h / 2.0 + 4.0, d.r[1] * 1.15], 4.0));
        }
        b
    }
}

/// A giant mushroom: its stem's foot, height, thickness, cap's radius, and red (a dome) or brown (a flat cap).
#[derive(Clone, Copy, Debug)]
struct Shroom {
    x: f64,
    z: f64,
    base: i32,
    h: i32,
    stem: f64,
    cap: f64,
    red: bool,
    /// How much of its cap is shroomlight (1 the full share; the grove turns it down to keep its floor dark).
    glow: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Stem,
    Cap,
    Light,
}

impl Shroom {
    fn top(&self) -> i32 {
        self.base + self.h
    }

    fn part(&self, seed: u64, x: i32, y: i32, z: i32) -> Option<Part> {
        let (dx, dz) = (f64::from(x) + 0.5 - self.x, f64::from(z) + 0.5 - self.z);
        let rho = dx.hypot(dz);
        let top = self.top();
        if self.red {
            let cy = f64::from(top) - 0.35 * self.cap;
            let d = rho.hypot(f64::from(y) + 0.5 - cy);
            if d <= self.cap && d > self.cap - 1.25 && f64::from(y) + 0.5 >= cy - 0.55 * self.cap {
                let low = f64::from(y) + 0.5 < cy - 0.25 * self.cap;
                return Some(if (low && hash3(seed, x, y, z, 0x611) < 0.08 * self.glow) || hash3(seed, x, y, z, 0x612) < 0.01 * self.glow {
                    Part::Light
                } else {
                    Part::Cap
                });
            }
        } else {
            if y == top && rho <= self.cap {
                return Some(Part::Cap);
            }
            if y == top - 1 && rho <= self.cap && rho > self.cap - 1.2 {
                return Some(Part::Cap);
            }
            if y == top - 1 && rho > self.stem + 0.4 && rho < self.stem + 2.6 && hash3(seed, x, y, z, 0x613) < 0.12 * self.glow {
                return Some(Part::Light);
            }
        }
        (y >= self.base && y < top && rho <= self.stem).then_some(Part::Stem)
    }

    fn block(&self, seed: u64, x: i32, y: i32, z: i32) -> Option<&'static str> {
        let part = self.part(seed, x, y, z)?;
        let name = match part {
            Part::Light => return Some("minecraft:shroomlight"),
            Part::Stem => "mushroom_stem",
            Part::Cap if self.red => "red_mushroom_block",
            Part::Cap => "brown_mushroom_block",
        };
        // a face shows its skin unless the same mushroom's block is beside it (vanilla's huge mushrooms)
        let mut faces = String::new();
        for (d, f) in [([0, -1, 0], "down"), ([1, 0, 0], "east"), ([0, 0, -1], "north"), ([0, 0, 1], "south"), ([0, 1, 0], "up"), ([-1, 0, 0], "west")] {
            let n = self.part(seed, x + d[0], y + d[1], z + d[2]);
            let skin = match part {
                Part::Stem => d[1] == 0 && n.is_none(),
                _ => !matches!(n, Some(Part::Cap | Part::Light)),
            };
            if !faces.is_empty() {
                faces.push(',');
            }
            faces.push_str(&format!("{f}={skin}"));
        }
        Some(state(format!("minecraft:{name}[{faces}]")))
    }
}

pub struct Grove {
    seed: u64,
    pub domes: Domes,
    shrooms: Vec<Shroom>,
    /// How much shroomlight hangs from the roof (1 the full share).
    glow: f64,
}

/// The share of a site's floor (open blocks over a solid one) at block light 0, the light flooded from every source
/// the site's own columns put through their own open blocks. `light` tells a block: None solid, Some(0) open (light
/// passes, a floor may be under it), Some(level) a light source.
fn dark_floor((min, max): ([i32; 3], [i32; 3]), column: &dyn Fn(i32, i32, &mut Vec<(i32, Put)>), light: &dyn Fn(&str) -> Option<u8>) -> f64 {
    let n = [(max[0] - min[0] + 1) as usize, (max[1] - min[1] + 1) as usize, (max[2] - min[2] + 1) as usize];
    let idx = |x: i32, y: i32, z: i32| ((y - min[1]) as usize * n[2] + (z - min[2]) as usize) * n[0] + (x - min[0]) as usize;
    // 0 solid, 1 open, 2 a source (not a floor's air)
    let mut kind = vec![0u8; n[0] * n[1] * n[2]];
    let mut lit = vec![0u8; kind.len()];
    let mut queue = std::collections::VecDeque::new();
    let mut out = Vec::new();
    let mut last: HashMap<i32, &str> = HashMap::new();
    for z in min[2]..=max[2] {
        for x in min[0]..=max[0] {
            out.clear();
            last.clear();
            column(x, z, &mut out);
            for &(y, p) in &out {
                if (min[1]..=max[1]).contains(&y) && matches!(p, Put::Set(_) | Put::Seal(_)) {
                    last.insert(y, p.block());
                }
            }
            for (&y, &b) in &last {
                let i = idx(x, y, z);
                match light(b) {
                    None => kind[i] = 0,
                    Some(0) => kind[i] = 1,
                    Some(l) => {
                        kind[i] = 2;
                        lit[i] = l;
                        queue.push_back(i);
                    }
                }
            }
        }
    }
    let (sx, sz, sy) = (1, n[0], n[0] * n[2]);
    while let Some(i) = queue.pop_front() {
        let l = lit[i];
        if l <= 1 {
            continue;
        }
        let (x, rest) = (i % n[0], i / n[0]);
        let (z, y) = (rest % n[2], rest / n[2]);
        let mut go = |j: usize| {
            if kind[j] == 1 && lit[j] < l - 1 {
                lit[j] = l - 1;
                queue.push_back(j);
            }
        };
        if x > 0 { go(i - sx) }
        if x + 1 < n[0] { go(i + sx) }
        if z > 0 { go(i - sz) }
        if z + 1 < n[2] { go(i + sz) }
        if y > 0 { go(i - sy) }
        if y + 1 < n[1] { go(i + sy) }
    }
    let (mut floors, mut dark) = (0u32, 0u32);
    for i in sy..kind.len() {
        if kind[i] == 1 && kind[i - sy] == 0 {
            floors += 1;
            if lit[i] == 0 {
                dark += 1;
            }
        }
    }
    f64::from(dark) / f64::from(floors.max(1))
}

/// The share of a mushroom cave's floor left dark (block light 0: vanilla's monsters spawn there) at least.
pub const DARK_FLOOR: f64 = 0.5;

impl Grove {
    /// The share of the floor (air over ground) at block light 0, the light spread from each shroomlight through the
    /// cave's own air and water.
    fn dark_share(&self, b: ([i32; 3], [i32; 3])) -> f64 {
        dark_floor(b, &|x, z, out| self.column(x, z, out), &|name| match name {
            "minecraft:air" | "minecraft:water" => Some(0),
            "minecraft:shroomlight" => Some(15),
            _ => None,
        })
    }

    pub fn column(&self, x: i32, z: i32, out: &mut Vec<(i32, Put)>) {
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        if let Some((floor, roof)) = self.domes.span(x, z) {
            let hollow = self.domes.terrace(fx, fz) <= -1 && noise3(self.seed ^ 0x3D, fx, 0.0, fz, 7.0) > -0.1;
            for y in floor - 6..floor - 3 {
                out.push((y, Put::Seal("minecraft:deepslate")));
            }
            for y in floor - 3..floor {
                out.push((y, Put::Set(if hollow { "minecraft:mud" } else { "minecraft:dirt" })));
            }
            let n = noise3(self.seed ^ 0x9D, fx, 0.0, fz, 11.0);
            let top = if hollow {
                "minecraft:mud"
            } else if n > 0.45 {
                "minecraft:podzol"
            } else if n < -0.6 {
                "minecraft:rooted_dirt"
            } else {
                "minecraft:mycelium"
            };
            out.push((floor, Put::Set(top)));
            for y in floor + 1..=roof {
                out.push((y, Put::Set("minecraft:air")));
            }
            for y in roof + 1..=roof + 2 {
                out.push((y, Put::Damp("minecraft:deepslate")));
            }
            // shroomlight hanging from the roof in small clusters
            if roof - floor > 9 {
                let (gx, gz) = (x.div_euclid(7), z.div_euclid(7));
                if hash3(self.seed, gx, 0, gz, 0x5A) < 0.1 * self.glow {
                    let (cx, cz) = (gx * 7 + 3, gz * 7 + 3);
                    let d = (x - cx).abs() + (z - cz).abs();
                    let len = 1 + (hash3(self.seed, gx, 1, gz, 0x5B) * 3.0) as i32;
                    for k in 0..(len - d).max(0) {
                        out.push((roof - k, Put::Set("minecraft:shroomlight")));
                    }
                }
            }
        } else if let Some((r, d)) = self.domes.reach(fx, fz)
            && r < 1.15
        {
            for y in d.y0 - 4..=(d.y0 + d.h as i32 + 3).min(TOP) {
                out.push((y, Put::Damp("minecraft:deepslate")));
            }
        }
        for s in &self.shrooms {
            if (fx - s.x).hypot(fz - s.z) > s.cap + 1.5 {
                continue;
            }
            for y in s.base..=s.top() + 1 {
                if let Some(b) = s.block(self.seed, x, y, z) {
                    out.push((y, Put::Set(b)));
                }
            }
        }
    }

    pub fn decorate(&self, site: &Deep, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell, plan: &mut Vec<([i32; 3], &'static str)>) {
        let planned = Planned::new(site, x0, z0, 1);
        for z in z0..z0 + 16 {
            for x in x0..x0 + 16 {
                let Some((floor, roof)) = self.domes.span(x, z) else { continue };
                for y in floor + 1..=roof {
                    let p = [x, y, z];
                    if look(p) != Cell::Air || planned.at(p) != Some("minecraft:air") {
                        continue;
                    }
                    let h = hash3(self.seed, x, y, z, 0xDEC);
                    // on the floor: small mushrooms on the mycelium
                    if y == floor + 1 && planned.at([x, floor, z]) == Some("minecraft:mycelium") {
                        if h < 0.05 {
                            plan.push((p, if h < 0.025 { "minecraft:red_mushroom" } else { "minecraft:brown_mushroom" }));
                        }
                        continue;
                    }
                    // shelf mushrooms on the stems
                    let stem = SIDES[2..].iter().find(|(d, _)| planned.at(add(p, *d)).is_some_and(|b| b.starts_with("minecraft:mushroom_stem")));
                    if let Some((_, facing)) = stem {
                        if h < 0.2 {
                            plan.push((p, state(format!("minecraft:shelf_mushroom[age=1,facing={facing}]"))));
                        }
                        continue;
                    }
                    // under the roof: a few spore blossoms (vanilla's own falling spores)
                    let above = add(p, [0, 1, 0]);
                    if look(above) == Cell::Solid && h < 0.008 {
                        plan.push((p, "minecraft:spore_blossom"));
                        continue;
                    }
                    // glow lichen in patches on the rock
                    if noise3(self.seed ^ 0x11C, f64::from(x), f64::from(y), f64::from(z), 6.0) < 0.15 {
                        continue;
                    }
                    let mut faces = Vec::new();
                    for (d, f) in [([0, -1, 0], "down"), ([0, 1, 0], "up"), ([1, 0, 0], "east"), ([-1, 0, 0], "west"), ([0, 0, 1], "south"), ([0, 0, -1], "north")] {
                        if look(add(p, d)) == Cell::Solid {
                            faces.push(f);
                        }
                    }
                    if !faces.is_empty() && faces != ["down"] && h < 0.6 {
                        let mut s = String::from("minecraft:glow_lichen[");
                        for f in ["down", "east", "north", "south", "up", "west"] {
                            s.push_str(&format!("{f}={},", faces.contains(&f)));
                        }
                        s.push_str("waterlogged=false]");
                        plan.push((p, state(s)));
                    }
                }
            }
        }
    }
}

pub fn grove(world: &Arc<World>, rng: &mut ops::Rng, at: [f64; 2]) -> Option<(Grove, ([i32; 3], [i32; 3]))> {
    let seed = ops::mix(&[world.seed(), rng.next_u64()]);
    let r = [rng.uniform(26.0, 52.0), rng.uniform(26.0, 52.0)];
    let h = rng.uniform(18.0, 30.0);
    let y0 = rng.int(i64::from(FLOOR) + 4, i64::from(TOP) - h as i64 - 3) as i32;
    let mut domes = vec![Dome { c: at, r, y0, h }];
    for _ in 0..rng.int(2, 5) {
        let a = rng.uniform(0.0, TAU);
        let gr = rng.uniform(8.0, 15.0);
        let c = [at[0] + (r[0] + gr * 0.4) * a.cos(), at[1] + (r[1] + gr * 0.4) * a.sin()];
        domes.push(Dome { c, r: [gr, gr * rng.uniform(0.8, 1.2)], y0: y0 + rng.int(-2, 3) as i32, h: rng.uniform(8.0, 12.0) });
    }
    let domes = Domes { seed, domes };
    let reach = r[0].max(r[1]) + 20.0;
    if !ground_suits(world, Type::Mushroom, at, reach, y0 - 4, y0 + h as i32) {
        return no("ground");
    }
    // giant mushrooms, spaced
    let mut shrooms: Vec<Shroom> = Vec::new();
    let want = rng.int(4, 13) as usize;
    for _ in 0..want * 6 {
        if shrooms.len() >= want {
            break;
        }
        let a = rng.uniform(0.0, TAU);
        let k = rng.f64().sqrt() * 0.72;
        let (x, z) = (at[0] + r[0] * k * a.cos(), at[1] + r[1] * k * a.sin());
        let red = rng.f64() < 0.55;
        let cap = if red { rng.uniform(3.5, 8.5) } else { rng.uniform(4.0, 8.5) };
        if shrooms.iter().any(|s| (s.x - x).hypot(s.z - z) < s.cap + cap * 0.8) {
            continue;
        }
        let Some((floor, roof)) = domes.span(x as i32, z as i32) else { continue };
        let room = roof - floor - 2 - (cap * 0.6) as i32;
        if room < 7 {
            continue;
        }
        let h = rng.int(7, i64::from(room.min(22)) + 1) as i32;
        shrooms.push(Shroom { x: x.floor() + 0.5, z: z.floor() + 0.5, base: floor + 1, h, stem: rng.uniform(0.8, 1.6), cap, red, glow: 1.0 });
    }
    let b = domes.bounds();
    if !clear_of_structures(world, [f64::from(b.0[0]), f64::from(b.0[2]), f64::from(b.1[0]), f64::from(b.1[2])], &[at], reach + 40.0) {
        return no("structures");
    }
    let mut b = b;
    b.1[1] = b.1[1].min(TOP);
    // dark enough: the lights turned down till DARK_FLOOR of the floor is dark
    let mut g = Grove { seed, domes, shrooms, glow: 1.0 };
    for _ in 0..6 {
        if g.dark_share(b) >= DARK_FLOOR {
            break;
        }
        g.glow *= 0.6;
        for s in &mut g.shrooms {
            s.glow = g.glow;
        }
    }
    Some((g, b))
}

// ---- the copper works ------------------------------------------------------------------------------------------------

/// A worked chamber: its middle, half-extents (x, z), floor, height, and whether it is the gear hall.
#[derive(Clone, Copy, Debug)]
struct Room {
    c: [f64; 2],
    w: [f64; 2],
    floor: i32,
    h: f64,
    hall: bool,
}

impl Room {
    /// How far out in the room's footprint a column is (a squared-off superellipse; under 1 inside), grown by `grow`.
    fn reach(&self, x: f64, z: f64, grow: f64) -> f64 {
        ((x - self.c[0]).abs() / (self.w[0] + grow)).powi(6) + ((z - self.c[1]).abs() / (self.w[1] + grow)).powi(6)
    }

    /// The vault's highest air over a column with footprint reach v (in whole steps of 2: a worked look).
    fn roof(&self, v: f64) -> i32 {
        // the gear hall stands near upright to three quarters of its height (its gears are in its long wall)
        let r = self.h * (1.0 - v.min(1.0)).max(0.0).powf(if self.hall { 0.03 } else { 0.25 });
        self.floor + 2 * (r / 2.0).floor() as i32
    }

    /// The long axis (0 x, 1 z).
    fn axis(&self) -> usize {
        usize::from(self.w[1] > self.w[0])
    }
}

/// A passage: from, to (x z), its floors at each end, half-width and height.
#[derive(Clone, Copy, Debug)]
struct Passage {
    a: [f64; 2],
    b: [f64; 2],
    fa: i32,
    fb: i32,
    half: f64,
    h: i32,
}

/// A gear wheel: in the plane of `axis`'s normal at `plane` (0: the plane z = plane, its face x-y; 1: x = plane, face
/// z-y), its middle (along, y), radius, teeth and turn, copper stage, waxed, and whether its hub's bulb and axle show
/// (toward `out`, +1 or -1 along the normal).
#[derive(Clone, Copy, Debug)]
struct Gear {
    axis: usize,
    plane: i32,
    c: [f64; 2],
    r: f64,
    teeth: usize,
    phase: f64,
    spokes: usize,
    stage: usize,
    waxed: bool,
    out: i32,
}

/// A gear's `out` when it stands on its edge in the floor, clear of any wall (no axle, no well behind it).
const STANDING: i32 = 99;

impl Gear {
    fn at(&self, x: i32, y: i32, z: i32) -> Option<&'static str> {
        let (n, a) = if self.axis == 0 { (z, x) } else { (x, z) };
        let (fa, fy) = (f64::from(a) + 0.5 - self.c[0], f64::from(y) + 0.5 - self.c[1]);
        let rho = fa.hypot(fy);
        let ang = fy.atan2(fa);
        let wall = self.out != STANDING;
        if wall && n == self.plane + self.out && rho < 0.75 {
            // the axle, standing out of the hub
            let axis = if self.axis == 0 { "z" } else { "x" };
            return Some(state(format!("{}[axis={axis},waterlogged=false]", copper("copper_chain", self.stage, self.waxed))));
        }
        if wall && n == self.plane - self.out && rho <= self.r + 2.0 {
            // a dark well in the wall behind the wheel, so its rim, teeth and spokes stand out against it
            return Some(if rho <= self.r + 1.0 { "minecraft:polished_deepslate" } else { "minecraft:deepslate_tiles" });
        }
        if n != self.plane {
            return None;
        }
        let (s, w) = (self.stage, self.waxed);
        if rho < 1.75 {
            // the hub: lit bulbs, kept bright (unweathered, waxed), the hall's own light
            return Some(state(format!("{}[lit=true,powered=false]", copper("copper_bulb", self.stage.min(1), true))));
        }
        if rho <= 2.75 {
            return Some(copper("chiseled_copper", s, w));
        }
        // the rim and its teeth, kept bright (waxed at its first stages); the spokes weathered darker: the wheel's
        // round reads against its spokes, and both against the dark well
        let rim = copper("cut_copper", 0, true);
        if rho > self.r - 2.0 && rho <= self.r {
            return Some(rim);
        }
        if rho > self.r && rho <= self.r + 1.6 {
            let f = (ang / TAU * self.teeth as f64 + self.phase).rem_euclid(1.0);
            return (f < 0.5).then_some(rim);
        }
        // the spokes, solid (the wheel's web between them open on the dark well)
        let spoke = (ang / TAU * self.spokes as f64).rem_euclid(1.0);
        let off = (spoke.min(1.0 - spoke) * TAU / self.spokes as f64) * rho;
        (off < 0.75).then(|| copper("cut_copper", s.max(2), w))
    }

    fn reach(&self) -> f64 {
        self.r + 2.1
    }
}

pub struct Works {
    seed: u64,
    rooms: Vec<Room>,
    passages: Vec<Passage>,
    gears: Vec<Gear>,
    /// The share of a wall's ore band that is copper ore.
    ore: f64,
    /// The share of the gear hall's wall face plated with cut copper.
    plates: f64,
    /// The share of the lantern grid hung (turned down till the floor is dark enough).
    lamps: f64,
}

/// The share of a copper cave's floor left dark (for vanilla's monsters) at least.
pub const WORKS_DARK_FLOOR: f64 = 0.4;

impl Works {
    fn passage(&self, x: f64, z: f64) -> Option<(f64, i32, &Passage)> {
        self.passages
            .iter()
            .filter_map(|p| {
                let (d, t) = seg([x, 0.0, z], [p.a[0], 0.0, p.a[1]], [p.b[0], 0.0, p.b[1]]);
                let floor = (f64::from(p.fa) + f64::from(p.fb - p.fa) * t).round() as i32;
                (d <= p.half + 2.0).then_some((d, floor, p))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The copper stage of the wall about a block: oxidized low and damp, exposed high and dry.
    fn stage(&self, x: i32, y: i32, z: i32, floor: i32) -> usize {
        let damp = noise3(self.seed ^ 0xDA, f64::from(x), f64::from(y), f64::from(z), 16.0) - f64::from(y - floor) * 0.06;
        if damp > 0.25 {
            3
        } else if damp > -0.05 {
            2
        } else {
            1
        }
    }

    fn wall(&self, x: i32, y: i32, z: i32, room: &Room, layer: u8) -> &'static str {
        // a band of copper ore in the rock (deepslate ore: this is the deepslate world)
        let band = (f64::from(y) * 0.45 + 2.5 * noise3(self.seed ^ 0x0E, f64::from(x), 0.0, f64::from(z), 30.0)).sin();
        if band > 0.82 && hash3(self.seed, x, y, z, 0x0E) < self.ore {
            return "minecraft:deepslate_copper_ore";
        }
        if layer == 1 && room.hall && y > room.floor && y <= room.floor + 6 {
            let (along, k) = if room.axis() == 0 { (x, 0) } else { (z, 1) };
            let cell = hash3(self.seed, along.div_euclid(3), (y - room.floor).div_euclid(3), k, 0x91A);
            if cell < self.plates {
                let s = self.stage(x, y, z, room.floor);
                return copper("cut_copper", s, cell < self.plates / 3.0);
            }
        }
        let h = hash3(self.seed, x, y, z, 0x7F);
        if layer == 1 && h < 0.25 {
            "minecraft:tuff_bricks"
        } else if h < 0.12 {
            "minecraft:polished_tuff"
        } else {
            "minecraft:tuff"
        }
    }

    /// The height of a lantern hung over column x z of a room, if one hangs there: a row along the gear train, a few
    /// blocks out from it and over the wheels (lighting their faces), and a loose grid in every room.
    fn lantern(&self, x: i32, z: i32, room: &Room, roof: i32) -> Option<i32> {
        if roof - room.floor <= 7 {
            return None;
        }
        if room.hall {
            for g in self.gears.iter().filter(|g| g.out != STANDING) {
                let (n, a) = if g.axis == 0 { (z, x) } else { (x, z) };
                if n == g.plane + 4 * g.out && (f64::from(a) + 0.5 - g.c[0]).abs() <= g.r && (a - g.c[0].floor() as i32).rem_euclid(5) == 0 {
                    let low = (g.c[1] + g.r + 1.0).ceil() as i32;
                    return (low < roof - 1).then_some(low);
                }
            }
        }
        if x.rem_euclid(9) == 4 && z.rem_euclid(9) == 4 && hash3(self.seed, x, 0, z, 0x1A7) < 0.6 * self.lamps {
            let len = 1 + (hash3(self.seed, x, 1, z, 0x1A8) * 3.0) as i32;
            return Some(roof - len);
        }
        None
    }

    /// The share of the works' floor at block light 0.
    fn dark_share(&self, b: ([i32; 3], [i32; 3])) -> f64 {
        dark_floor(b, &|x, z, out| self.column(x, z, out), &|name| {
            if name == "minecraft:air" || name == "minecraft:water" || name.contains("copper_chain") || name.contains("copper_grate") {
                Some(0)
            } else if name.contains("copper_lantern") {
                Some(15)
            } else if name.contains("copper_bulb") && name.contains("lit=true") {
                // a bulb's light drops as it weathers
                Some(if name.contains("oxidized") { 4 } else if name.contains("weathered") { 8 } else if name.contains("exposed") { 12 } else { 15 })
            } else {
                None
            }
        })
    }

    /// Where to stand to see the gear train whole: across the hall from it, a little up, looking at it (eye, yaw
    /// degrees from +x toward +z, pitch degrees up).
    pub fn showpiece(&self) -> Option<([f64; 3], f64, f64)> {
        let hall = self.rooms.iter().find(|r| r.hall)?;
        let train: Vec<&Gear> = self.gears.iter().filter(|g| g.out != STANDING).collect();
        let g0 = train.first()?;
        let along = train.iter().map(|g| g.c[0]).sum::<f64>() / train.len() as f64;
        let cy = train.iter().map(|g| g.c[1]).sum::<f64>() / train.len() as f64;
        let across = 2.0 * hall.w[1 - g0.axis] - 3.0;
        let n = f64::from(g0.plane) + 0.5 + f64::from(g0.out) * across;
        let eye_y = f64::from(hall.floor) + 4.6;
        let eye = if g0.axis == 0 { [along, eye_y, n] } else { [n, eye_y, along] };
        let yaw = match (g0.axis, -g0.out) {
            (0, 1) => 90.0,
            (0, _) => 270.0,
            (_, 1) => 0.0,
            _ => 180.0,
        };
        Some((eye, yaw, (cy - eye_y).atan2(across).to_degrees()))
    }

    /// The share of the works' floor left dark, over its box (the tests and the counts).
    pub fn dark(&self, min: [i32; 3], max: [i32; 3]) -> f64 {
        self.dark_share((min, max))
    }

    pub fn column(&self, x: i32, z: i32, out: &mut Vec<(i32, Put)>) {
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        let mut inside = false;
        for room in &self.rooms {
            let v = room.reach(fx, fz, 0.0);
            if v < 1.0 {
                inside = true;
                let roof = room.roof(v).min(TOP - 2);
                let fl = room.floor;
                // the hall's pit, crossed by a grate bridge
                let (along, across) = if room.axis() == 0 { (fx - room.c[0], fz - room.c[1]) } else { (fz - room.c[1], fx - room.c[0]) };
                let pit = room.hall && across.abs() <= 2.0 && along.abs() <= 0.45 * room.w[room.axis()];
                let bridge = pit && along.abs() <= 1.5;
                for y in fl - 6..fl - 1 {
                    out.push((y, Put::Seal("minecraft:deepslate")));
                }
                if pit {
                    out.push((fl - 5, Put::Set("minecraft:tuff")));
                    for y in fl - 4..fl {
                        out.push((y, Put::Set("minecraft:air")));
                    }
                    let s = self.stage(x, fl, z, fl);
                    out.push((fl, if bridge { Put::Set(copper("copper_grate", s, true)) } else { Put::Set("minecraft:air") }));
                } else {
                    out.push((fl - 1, Put::Set("minecraft:tuff")));
                    out.push((fl, Put::Set(if hash3(self.seed, x, fl, z, 5) < 0.3 { "minecraft:tuff_bricks" } else { "minecraft:polished_tuff" })));
                }
                for y in fl + 1..=roof {
                    out.push((y, Put::Set("minecraft:air")));
                }
                // copper lanterns hung on chain from the vault
                if let Some(low) = self.lantern(x, z, room, roof) {
                    let s = self.stage(x, roof, z, fl);
                    for y in low + 1..=roof {
                        out.push((y, Put::Set(state(format!("{}[axis=y,waterlogged=false]", copper("copper_chain", s, true))))));
                    }
                    out.push((low, Put::Set(state(format!("{}[hanging=true,waterlogged=false]", copper("copper_lantern", s, true))))));
                }
                out.push((roof + 1, Put::Set(self.wall(x, roof + 1, z, room, 1))));
                out.push((roof + 2, Put::Damp("minecraft:deepslate")));
                break;
            }
        }
        if !inside {
            // the walls: two layers round each room, its first the worked face
            for room in &self.rooms {
                let v1 = room.reach(fx, fz, 1.0);
                let v2 = room.reach(fx, fz, 2.0);
                if v2 < 1.0 {
                    let layer = if v1 < 1.0 { 1 } else { 2 };
                    let top = room.roof(room.reach(fx, fz, -1.0)) + 2;
                    for y in room.floor - 1..=top.min(TOP) {
                        out.push((y, Put::Set(self.wall(x, y, z, room, layer))));
                    }
                    break;
                }
            }
        }
        // the passages (after the rooms: they open through the walls)
        if let Some((d, floor, p)) = self.passage(fx, fz) {
            if d <= p.half {
                out.push((floor - 1, Put::Seal("minecraft:tuff")));
                out.push((floor, Put::Set("minecraft:polished_tuff")));
                for y in floor + 1..=(floor + p.h).min(TOP - 2) {
                    out.push((y, Put::Set("minecraft:air")));
                }
                out.push(((floor + p.h + 1).min(TOP), Put::Damp("minecraft:deepslate")));
            } else if !inside {
                for y in floor..=(floor + p.h + 1).min(TOP) {
                    out.push((y, Put::Damp("minecraft:deepslate")));
                }
            }
        }
        // the gears, last: sunk in the walls and floor
        for g in &self.gears {
            let (n, a) = if g.axis == 0 { (z, fx) } else { (x, fz) };
            if (n - g.plane).abs() > 1 || (a - g.c[0]).abs() > g.reach() + 1.0 {
                continue;
            }
            let lo = (g.c[1] - g.reach()).floor() as i32;
            let hi = (g.c[1] + g.reach()).ceil() as i32;
            for y in lo..=hi.min(TOP) {
                if let Some(b) = g.at(x, y, z) {
                    out.push((y, Put::Set(b)));
                }
            }
        }
    }

    /// Nothing: the works' lights hang in their own columns (so the dark floor is measured with them).
    pub fn decorate(&self, _site: &Deep, _x0: i32, _z0: i32, _look: &mut dyn FnMut([i32; 3]) -> Cell, _plan: &mut Vec<([i32; 3], &'static str)>) {}

    /// The copper-family blocks and lit bulbs the works hold, and their copper ore, counted over every column (for the
    /// tests and the counts).
    pub fn counts(&self, min: [i32; 3], max: [i32; 3]) -> (usize, usize, usize) {
        let (mut copper, mut bulbs, mut ore) = (0, 0, 0);
        let mut out = Vec::new();
        for z in min[2]..=max[2] {
            for x in min[0]..=max[0] {
                out.clear();
                self.column(x, z, &mut out);
                let mut last: std::collections::HashMap<i32, Put> = std::collections::HashMap::new();
                for &(y, p) in &out {
                    last.insert(y, p);
                }
                for p in last.values() {
                    let b = p.block();
                    if b.contains("deepslate_copper_ore") {
                        ore += 1;
                    } else if b.contains("copper") || b.contains("lightning_rod") {
                        copper += 1;
                        if b.contains("copper_bulb") {
                            bulbs += 1;
                        }
                    }
                }
            }
        }
        (copper, bulbs, ore)
    }
}

pub fn works(world: &Arc<World>, rng: &mut ops::Rng, at: [f64; 2], cell: [f64; 4]) -> Option<(Works, ([i32; 3], [i32; 3]))> {
    let seed = ops::mix(&[world.seed(), rng.next_u64()]);
    let n = rng.int(2, 5) as usize;
    let floor0 = rng.int(i64::from(FLOOR) + 6, -32) as i32;
    let mut rooms: Vec<Room> = Vec::new();
    let mut a = rng.uniform(0.0, TAU);
    let mut c = at;
    for k in 0..n {
        let hall = k == 0;
        let (w, h) = if hall {
            let long = rng.uniform(22.0, 30.0);
            let short = rng.uniform(11.0, 15.0);
            (if rng.f64() < 0.5 { [long, short] } else { [short, long] }, rng.uniform(20.0, 26.0))
        } else {
            ([rng.uniform(10.0, 20.0), rng.uniform(10.0, 20.0)], rng.uniform(10.0, 16.0))
        };
        // (the hall's pit goes 4 under its floor, all of it over FLOOR)
        let floor = (floor0 + rng.int(-3, 4) as i32).min(TOP - h as i32 - 4).max(FLOOR + 4);
        if k > 0 {
            let prev = rooms[k - 1];
            let gap = prev.w[0].max(prev.w[1]) + w[0].max(w[1]) + rng.uniform(10.0, 22.0);
            a += rng.normal() * 0.7;
            c = [prev.c[0] + gap * a.cos(), prev.c[1] + gap * a.sin()];
        }
        rooms.push(Room { c, w, floor, h, hall });
    }
    let mut passages = Vec::new();
    for k in 1..n {
        let (p, q) = (rooms[k - 1], rooms[k]);
        passages.push(Passage { a: p.c, b: q.c, fa: p.floor, fb: q.floor, half: rng.uniform(2.0, 3.2), h: rng.int(4, 6) as i32 });
    }
    // two ways out, into the rock (where vanilla's caves cross them)
    for room in [rooms[0], rooms[n - 1]] {
        let a = rng.uniform(0.0, TAU);
        let len = room.w[0].max(room.w[1]) + rng.uniform(35.0, 60.0);
        let fb = (room.floor + rng.int(-6, 7) as i32).clamp(FLOOR + 2, TOP - 8);
        passages.push(Passage { a: room.c, b: [room.c[0] + len * a.cos(), room.c[1] + len * a.sin()], fa: room.floor, fb, half: 2.0, h: 4 });
    }
    // the gears: a train of two or three in one long wall of the hall, face on, sunk flush; and one stood on edge,
    // half sunk in the floor
    let hall = rooms[0];
    let ax = hall.axis();
    let side = if rng.f64() < 0.5 { 1.0 } else { -1.0 };
    // the wheels in the hall's last air before its long wall (the wall itself their dark well)
    let out = -(side as i32);
    let wall = (hall.c[1 - ax] + side * (hall.w[1 - ax] + 0.5)).floor() as i32 + out;
    let mut gears = Vec::new();
    let mut along = hall.c[ax] - hall.w[ax] * 0.75;
    let mut phase = rng.f64();
    let top = f64::from(hall.roof(0.99)) - 1.0;
    for k in 0..rng.int(2, 4) {
        let r = rng.uniform(5.5, 8.5).min((top - f64::from(hall.floor) - 4.0) / 2.0);
        if r < 4.5 {
            break;
        }
        // meshed: the next's teeth in the last's gaps
        along += if k > 0 { r + 0.2 } else { r };
        // clear of the floor, teeth and all (a wheel to be seen whole)
        let cy = f64::from(hall.floor) + r + 2.5 + rng.uniform(0.0, (top - f64::from(hall.floor) - 2.0 * r - 4.0).max(0.0));
        if along + r + 1.5 > hall.c[ax] + hall.w[ax] * 0.85 {
            break;
        }
        let teeth = ((TAU * r) / 4.4).round() as usize;
        gears.push(Gear { axis: ax, plane: wall, c: [along, cy], r, teeth, phase, spokes: if r > 6.5 { 6 } else { 4 }, stage: rng.int(1, 4) as usize, waxed: rng.f64() < 0.34, out });
        along += r + 1.5;
        phase = 0.5 - phase;
    }
    let fin_r = rng.uniform(4.5, 7.5).min(hall.w[1 - ax] * 0.6);
    let fin_at = (hall.c[ax] + hall.w[ax] * 0.45 * if rng.f64() < 0.5 { 1.0 } else { -1.0 }).floor() as i32;
    gears.push(Gear {
        axis: 1 - ax,
        plane: fin_at,
        c: [hall.c[1 - ax] + rng.uniform(-2.0, 2.0), f64::from(hall.floor) + 0.2 * fin_r],
        r: fin_r,
        teeth: ((TAU * fin_r) / 4.4).round() as usize,
        phase: rng.f64(),
        spokes: 4,
        stage: 3,
        waxed: false,
        out: STANDING,
    });
    let mut works = Works { seed, rooms: rooms.clone(), passages, gears, ore: 0.35, plates: 0.2, lamps: 1.0 };
    let _ = &rooms;
    // the box
    let mut b = ([i32::MAX; 3], [i32::MIN; 3]);
    for r in &rooms {
        b = grow(b, bounds([r.c[0], f64::from(r.floor) + r.h / 2.0, r.c[1]], [r.w[0], r.h / 2.0 + 6.0, r.w[1]], 4.0));
    }
    for p in &works.passages {
        let lo = p.fa.min(p.fb) - 3;
        b = grow(b, ([p.a[0].min(p.b[0]).floor() as i32 - 4, lo, p.a[1].min(p.b[1]).floor() as i32 - 4], [p.a[0].max(p.b[0]).ceil() as i32 + 4, p.fa.max(p.fb) + p.h + 2, p.a[1].max(p.b[1]).ceil() as i32 + 4]));
    }
    b.1[1] = b.1[1].min(TOP);
    if f64::from(b.0[0]) < cell[0] + 4.0 || f64::from(b.1[0]) > cell[2] - 4.0 || f64::from(b.0[2]) < cell[1] + 4.0 || f64::from(b.1[2]) > cell[3] - 4.0 {
        return no("cell edge");
    }
    let reach = rooms.iter().map(|r| (r.c[0] - at[0]).hypot(r.c[1] - at[1]) + r.w[0].max(r.w[1])).fold(0.0, f64::max);
    if !ground_suits(world, Type::Copper, at, reach, floor0 - 6, floor0 + 22) {
        return no("ground");
    }
    // the rooms' middles and every few blocks of every passage, each with the widest room's reach
    let mut pts: Vec<[f64; 2]> = rooms.iter().map(|r| r.c).collect();
    for p in &works.passages {
        let n = ((p.b[0] - p.a[0]).hypot(p.b[1] - p.a[1]) / 6.0).ceil() as usize;
        pts.extend((0..=n).map(|k| {
            let t = k as f64 / n.max(1) as f64;
            [p.a[0] + (p.b[0] - p.a[0]) * t, p.a[1] + (p.b[1] - p.a[1]) * t]
        }));
    }
    let wide = rooms.iter().map(|r| r.w[0].max(r.w[1])).fold(0.0, f64::max) + 6.0;
    if !clear_of_structures(world, [f64::from(b.0[0]), f64::from(b.0[2]), f64::from(b.1[0]), f64::from(b.1[2])], &pts, wide) {
        return no("structures");
    }
    // within the caps: without the plates if need be, else none
    let (cu, bulbs, _) = works.counts(b.0, b.1);
    if bulbs > BULB_CAP {
        return no("bulbs");
    }
    if cu > COPPER_CAP {
        works.plates = 0.0;
        if works.counts(b.0, b.1).0 > COPPER_CAP {
            return no("copper cap");
        }
    }
    // dark enough: the lantern grid thinned till WORKS_DARK_FLOOR of the floor is dark (the gear train's own lights kept)
    for _ in 0..6 {
        if works.dark_share(b) >= WORKS_DARK_FLOOR {
            break;
        }
        works.lamps *= 0.5;
    }
    if works.dark_share(b) < WORKS_DARK_FLOOR {
        return no("too bright");
    }
    Some((works, b))
}
