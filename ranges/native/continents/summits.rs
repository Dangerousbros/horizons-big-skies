//! Shattered summits (docs/small-scale.md item 3), built at decoration (detail.rs): the flattish high tops (60+ over
//! the sea, within TOP.0 blocks of the highest ground about them, not steep) broken by the frost.
//!
//! - A blockfield: the top's ground turned to rubble (gravel, the country's rock and its cobble) and frost-split
//!   blocks lying on it, one or two high, thickest where a slow field (FIELD) runs high.
//! - Small tors: in a TOR_CELL cell, on a top, a stack of corestones TOR.0 to TOR.1 wide and TOR.2 to TOR.3 high, each
//!   layer narrower and shifted a little.
//! - Snow patches: snow blocks lying in the shaded patches of the tops near the snow line, after the snow has gone.
use super::{Column, DRY, World, boulders, ops, surface};
use std::sync::Arc;

/// A top: within TOP.0 blocks of the highest ground on rings TOP.1 and TOP.2 blocks round, slope under TOP.3.
const TOP: (f64, f64, f64, f32) = (3.0, 10.0, 22.0, 0.45);
/// The blockfield's slow field: its period, where it begins and where it is in full.
const FIELD: (f64, f64, f64) = (110.0, -0.35, 0.25);
const TOR_CELL: i32 = 40;
/// A tor: its radius from TOR.0 to TOR.1, its layers from TOR.2 to TOR.3.
const TOR: (f64, f64, i32, i32) = (2.2, 4.2, 3, 6);

/// How much a column is a high top (0 to 1; 0 for none).
pub fn top(world: &Arc<World>, x: i32, z: i32, c: &Column) -> f64 {
    // (nor a volcano's cone: its own rock, peaks.rs)
    if c.ground < super::ecology::SEA + 60.0 || c.water > DRY || c.peak == 2 || c.slope > TOP.3 {
        return 0.0;
    }
    let g = f64::from(c.ground);
    let mut hi = g;
    for r in [TOP.1, TOP.2] {
        for k in 0..8 {
            let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
            hi = hi.max(f64::from(world.cached_column(x + (r * a.cos()).round() as i32, z + (r * a.sin()).round() as i32).ground));
        }
        if hi - g > TOP.0 {
            return 0.0;
        }
    }
    super::smooth(TOP.0, 0.8, hi - g) * super::smooth(f64::from(TOP.3), 0.15, f64::from(c.slope))
}

/// The blockfield's strength at a column (0 to 1).
fn field(world: &World, x: i32, z: i32) -> f64 {
    super::smooth(FIELD.1, FIELD.2, ops::fbm(world.seed() ^ 0xF205, f64::from(x), f64::from(z), FIELD.0, 2))
}

fn hash(seed: u64, x: i32, z: i32, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0x5417, x as u64, z as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// A tor of cell i j: its middle, radius, layers and each layer's shift.
struct Tor {
    x: f64,
    z: f64,
    r: f64,
    layers: i32,
    seed: u64,
}

impl Tor {
    /// The layers standing over column x z.
    fn height(&self, x: i32, z: i32) -> i32 {
        let mut h = 0;
        for i in 0..self.layers {
            let s = ops::mix(&[self.seed, i as u64]);
            let (ox, oz) = (((s >> 8) % 3) as f64 - 1.0, ((s >> 16) % 3) as f64 - 1.0);
            let ri = self.r * (1.0 - 0.13 * f64::from(i)) * (0.85 + 0.3 * ((s >> 24) % 100) as f64 / 100.0);
            let d = (f64::from(x) + 0.5 - self.x - 0.5 * ox).hypot(f64::from(z) + 0.5 - self.z - 0.5 * oz);
            if d < ri {
                h = i + 1;
            } else {
                break;
            }
        }
        h
    }
}

fn tor(world: &Arc<World>, i: i32, j: i32) -> Option<Tor> {
    let seed = world.seed();
    if hash(seed, i, j, 1) > 0.55 {
        return None;
    }
    let x = f64::from(i * TOR_CELL) + f64::from(TOR_CELL) * (0.2 + 0.6 * hash(seed, i, j, 2));
    let z = f64::from(j * TOR_CELL) + f64::from(TOR_CELL) * (0.2 + 0.6 * hash(seed, i, j, 3));
    let c = world.cached_column(x as i32, z as i32);
    if top(world, x as i32, z as i32, &c) < 0.5 || field(world, x as i32, z as i32) < 0.2 {
        return None;
    }
    let r = TOR.0 + (TOR.1 - TOR.0) * hash(seed, i, j, 4);
    let layers = TOR.2 + ((TOR.3 - TOR.2 + 1) as f64 * hash(seed, i, j, 5)) as i32;
    Some(Tor { x, z, r, layers: layers.min(TOR.3), seed: ops::mix(&[seed, i as u64, j as u64, 0x704]) })
}

/// Whether a chunk may hold a top (its middle and corners well up).
fn maybe(world: &Arc<World>, x0: i32, z0: i32) -> bool {
    [(8, 8), (-8, -8), (24, -8), (-8, 24), (24, 24)]
        .iter()
        .any(|&(dx, dz)| world.cached_column(x0 + dx, z0 + dz).ground > super::ecology::SEA + 52.0)
}

/// The height the summit's detail adds over the ground at a column (for the measures).
pub fn height(world: &Arc<World>, x: i32, z: i32) -> f64 {
    let c = world.cached_column(x, z);
    let k = top(world, x, z, &c);
    if k <= 0.0 {
        return 0.0;
    }
    let (i, j) = (x.div_euclid(TOR_CELL), z.div_euclid(TOR_CELL));
    let mut h = 0;
    for b in j - 1..=j + 1 {
        for a in i - 1..=i + 1 {
            if let Some(t) = tor(world, a, b) {
                h = h.max(t.height(x, z));
            }
        }
    }
    let kf = k * field(world, x, z);
    let seed = world.seed();
    if h == 0 && hash(seed, x, z, 11) < 0.45 * kf {
        h = 1 + i32::from(hash(seed, x, z, 12) < 0.25);
    }
    f64::from(h)
}

/// The summits' blocks in the chunk at x0 z0: `ground` (a column's ground's top block), `open` (a block is air or a
/// plant).
pub fn build(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    ground: &mut dyn FnMut(i32, i32) -> Option<i32>,
    open: &mut dyn FnMut([i32; 3]) -> bool,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    if !maybe(world, x0, z0) {
        return;
    }
    let seed = world.seed();
    let (i0, j0) = ((x0 - 8).div_euclid(TOR_CELL), (z0 - 8).div_euclid(TOR_CELL));
    let (i1, j1) = ((x0 + 23).div_euclid(TOR_CELL), (z0 + 23).div_euclid(TOR_CELL));
    let tors: Vec<Tor> = (j0..=j1).flat_map(|j| (i0..=i1).map(move |i| (i, j))).filter_map(|(i, j)| tor(world, i, j)).collect();
    for lz in 0..16 {
        for lx in 0..16 {
            let (x, z) = (x0 + lx, z0 + lz);
            let c = world.cached_column(x, z);
            let k = top(world, x, z, &c);
            if k <= 0.0 {
                continue;
            }
            let Some(g) = ground(x, z) else { continue };
            let (px, pz) = world.map_point(x, z);
            let (rock, weathered) = boulders::rock(world, &c, px, pz, false);
            let kf = k * field(world, x, z);
            let th = tors.iter().map(|t| t.height(x, z)).max().unwrap_or(0);
            if th > 0 {
                for y in g + 1..=g + th {
                    if open([x, y, z]) {
                        let b = if hash(seed, x, z, 20 + y as u64) < 0.25 { weathered } else { rock };
                        out.push(([x, y, z], b));
                    }
                }
                continue;
            }
            // the rubble underfoot, and frost-split blocks on it
            let u = hash(seed, x, z, 10);
            if u < 0.75 * kf {
                out.push(([x, g, z], if u < 0.3 * kf { "minecraft:gravel" } else if u < 0.55 * kf { weathered } else { rock }));
            }
            if hash(seed, x, z, 11) < 0.45 * kf && open([x, g + 1, z]) {
                out.push(([x, g + 1, z], if hash(seed, x, z, 13) < 0.5 { rock } else { weathered }));
                if hash(seed, x, z, 12) < 0.25 && open([x, g + 2, z]) {
                    out.push(([x, g + 2, z], rock));
                }
                continue;
            }
            // a snow patch, lying late in the shade near the snow line
            let line = surface::snow_line(f64::from(c.temperature));
            let shade = (-f64::from(c.aspect.sin())).max(0.0) * f64::from(c.slope).min(0.4) / 0.4;
            if f64::from(c.ground) > line - 45.0
                && ops::fbm(seed ^ 0x5A7C, f64::from(x), f64::from(z), 18.0, 2) + 0.5 * shade > 0.35
                && open([x, g + 1, z])
            {
                out.push(([x, g + 1, z], "minecraft:snow_block"));
            }
        }
    }
}
