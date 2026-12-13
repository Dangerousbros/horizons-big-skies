//! The water table under the land (docs/caves-upper.md 3.5): cave lakes level with the nearest river, lake or sea.
//!
//! The level is read on a grid of NODE blocks: each node takes the level of the water nearest it (searched out to
//! REACH), and every column in the node's square takes the node's level. So a lake's level is one height across its
//! square, and changes only where the nearest water does (a fall in the river, another river), a node's edge.
//! Beyond REACH of any water there is no table: the caves under the mountains stay dry.
//!
//! A cave fills only where its floor lies within LAKE_DEPTH under the level (a lake, not a flooded shaft), and not
//! where the water would stand beside open air in the chunk, but where it stands at most FALL_MOST over a lower lake
//! beside it: there it pours over, a fall, written settled (`fill`). Vanilla's aquifers' water is left as it is.
//! Springs out into the streams are built at decoration (springs.rs).

use super::super::super::{Column, DRY, World};
use super::{COVER, FLOOR_MIN};
use super::super::{Cell, Chunk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const NODE: i32 = 16;
/// How far a node looks for water (blocks), and its step.
pub const REACH: i32 = 128;
const STEP: i32 = 8;
/// A lake's greatest depth: a cave whose floor lies deeper under the level is left dry.
pub const LAKE_DEPTH: i32 = 6;
/// The karst drains: its table stands this much under the water's level.
pub const KARST_DROP: i32 = 3;
/// A fall's greatest drop, a lake's top over the lower lake's (blocks).
pub const FALL_MOST: i32 = 4;

static NODES: Mutex<Option<HashMap<(u64, i32, i32), Option<i16>>>> = Mutex::new(None);

/// The top water block's y of the water at a map column, if any: a stream's or pond's, or the sea's (62).
pub fn water_top(c: &Column) -> Option<i32> {
    if c.water > DRY && c.water > c.bottom {
        Some(c.water.ceil() as i32 - 1)
    } else if c.ground < 63.0 {
        Some(62)
    } else {
        None
    }
}

/// The level of the water nearest grid node i j (world i·NODE, j·NODE), searched in square rings out to REACH.
fn node(world: &Arc<World>, i: i32, j: i32) -> Option<i32> {
    let key = (world.seed(), i, j);
    if let Some(v) = NODES.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(&key).copied())) {
        return v.map(i32::from);
    }
    let (cx, cz) = (i * NODE, j * NODE);
    let mut found: Option<(i32, i32)> = None;
    'rings: for r in (0..=REACH).step_by(STEP as usize) {
        let mut ring = Vec::new();
        if r == 0 {
            ring.push((0, 0));
        } else {
            for k in (-r..r).step_by(STEP as usize) {
                ring.extend([(k, -r), (r, k), (-k, r), (-r, -k)]);
            }
        }
        for (dx, dz) in ring {
            let c = world.cached_column(cx + dx, cz + dz);
            if let Some(top) = water_top(&c) {
                let d = dx * dx + dz * dz;
                if found.is_none_or(|(fd, _)| d < fd) {
                    found = Some((d, top));
                }
            }
        }
        if found.is_some() {
            break 'rings;
        }
    }
    let v = found.map(|(_, top)| top);
    if let Ok(mut m) = NODES.lock() {
        let m = m.get_or_insert_with(HashMap::new);
        if m.len() > 400_000 {
            m.clear();
        }
        m.insert(key, v.map(|t| t as i16));
    }
    v
}

/// The lake level (the top water block's y) at column x z: its node's, a little lower in the karst. None where there
/// is no table.
pub fn lake_level(world: &Arc<World>, x: i32, z: i32) -> Option<i32> {
    let (i, j) = ((x as f64 / NODE as f64).round() as i32, (z as f64 / NODE as f64).round() as i32);
    let top = node(world, i, j)?;
    let c = world.cached_column(x, z);
    let karst = super::karst::province(world, x, z, &c) > 0.5;
    Some(top - if karst { KARST_DROP } else { 0 })
}

/// The table's height at column x z, smooth between the nodes (for shapes that follow it, the karst's levels); None
/// where no node about it has water.
pub fn smooth_level(world: &Arc<World>, x: i32, z: i32) -> Option<f64> {
    let (fx, fz) = (x as f64 / NODE as f64, z as f64 / NODE as f64);
    let (i, j) = (fx.floor() as i32, fz.floor() as i32);
    let (u, v) = (fx - i as f64, fz - j as f64);
    let mut acc = 0.0;
    let mut weight = 0.0;
    for (di, dj, w) in [(0, 0, (1.0 - u) * (1.0 - v)), (1, 0, u * (1.0 - v)), (0, 1, (1.0 - u) * v), (1, 1, u * v)] {
        if let Some(l) = node(world, i + di, j + dj) {
            acc += w * l as f64;
            weight += w;
        }
    }
    (weight > 0.0).then(|| acc / weight)
}

/// The cave lakes in a chunk: each column's open run at its lake level filled with water where the run's floor lies
/// within LAKE_DEPTH under it; then any column whose water would stand beside open air (in the chunk) left dry, and
/// again, till none does. `skip`: columns to leave (a lava tube's).
pub fn fill(world: &Arc<World>, chunk: &mut Chunk, skip: &[bool; 256]) {
    // (lo, hi): the water fills y in lo..=hi
    let mut runs: [Option<(i32, i32)>; 256] = [None; 256];
    let mut any = false;
    for dz in 0..16 {
        for dx in 0..16 {
            let k = (dz * 16 + dx) as usize;
            if skip[k] {
                continue;
            }
            let (x, z) = (chunk.x0 + dx, chunk.z0 + dz);
            let Some(level) = lake_level(world, x, z) else { continue };
            let c = world.cached_column(x, z);
            if (level as f64) < FLOOR_MIN || level as f64 > c.ground as f64 - COVER || level >= chunk.max_y {
                continue;
            }
            if (chunk.look)([x, level, z]) != Cell::Air {
                continue;
            }
            let mut f = level - 1;
            while f > level - LAKE_DEPTH - 1 && (chunk.look)([x, f, z]) == Cell::Air {
                f -= 1;
            }
            // the run's floor: ground (or water) within reach
            if f <= level - LAKE_DEPTH - 1 || !matches!((chunk.look)([x, f, z]), Cell::Solid | Cell::Ore | Cell::Water) {
                continue;
            }
            runs[k] = Some((f + 1, level));
            any = true;
        }
    }
    if !any {
        return;
    }
    // (none on the chunk's edge: the next chunk's air is out of sight, and its lake may not match)
    for d in 0..16 {
        for k in [d, 240 + d, d * 16, d * 16 + 15] {
            runs[k as usize] = None;
        }
    }
    // the falls (design 3.5): where a lake's edge stands over a lower lake beside it, at most FALL_MOST higher, the
    // water pours over: a lip (flowing, level 1) at the upper lake's top in the lower lake's column, and a falling
    // column under it down to the lower lake. Written as the water would settle, so nothing is scheduled: a lip whose
    // block under is water spreads no further, nor does falling water over water. Any other lake beside the chunk's
    // open air at its height is left dry, and again, till none is (and a fall whose lakes went goes with them).
    let mut falls: [Option<(i32, i32)>; 256] = [None; 256];
    let near = |dx: i32, dz: i32| {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(move |(ox, oz)| (dx + ox, dz + oz))
            .filter(|(nx, nz)| (0..16).contains(nx) && (0..16).contains(nz))
    };
    for _ in 0..256 {
        falls = [None; 256];
        for dz in 0..16i32 {
            for dx in 0..16i32 {
                let Some((_, hi)) = runs[(dz * 16 + dx) as usize] else { continue };
                for (nx, nz) in near(dx, dz) {
                    let n = (nz * 16 + nx) as usize;
                    let Some((_, low)) = runs[n] else { continue };
                    if falls[n].is_some() || low >= hi || hi - low > FALL_MOST {
                        continue;
                    }
                    let (x, z) = (chunk.x0 + nx, chunk.z0 + nz);
                    if (low + 1..=hi).all(|y| (chunk.look)([x, y, z]) == Cell::Air && !chunk.in_structure([x, y, z])) {
                        falls[n] = Some((low, hi));
                    }
                }
            }
        }
        let mut changed = false;
        for dz in 0..16i32 {
            for dx in 0..16i32 {
                let k = (dz * 16 + dx) as usize;
                let Some((lo, hi)) = runs[k] else { continue };
                let leaks = near(dx, dz).any(|(nx, nz)| {
                    let n = (nz * 16 + nx) as usize;
                    let (held, fall) = (runs[n], falls[n]);
                    (lo..=hi).any(|y| {
                        !held.is_some_and(|(l, h)| y >= l && y <= h)
                            && !fall.is_some_and(|(l, h)| y > l && y <= h)
                            && (chunk.look)([chunk.x0 + nx, y, chunk.z0 + nz]) == Cell::Air
                    })
                });
                if leaks {
                    runs[k] = None;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    for dz in 0..16 {
        for dx in 0..16 {
            let k = (dz * 16 + dx) as usize;
            let (x, z) = (chunk.x0 + dx, chunk.z0 + dz);
            if let Some((lo, hi)) = runs[k] {
                for y in lo..=hi {
                    if !chunk.in_structure([x, y, z]) {
                        (chunk.set)([x, y, z], "minecraft:water");
                    }
                }
            }
            if let Some((low, lip)) = falls[k] {
                for y in low + 1..lip {
                    (chunk.set)([x, y, z], "minecraft:water[level=8]");
                }
                (chunk.set)([x, lip, z], "minecraft:water[level=1]");
            }
        }
    }
}
