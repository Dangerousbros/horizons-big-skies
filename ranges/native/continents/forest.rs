//! The forest floor (docs/small-scale.md item 5), built at decoration (detail.rs) before the trees: what lies under a
//! wood's trees. The trees themselves (species.rs, trees.rs) are untouched; the logs and stumps here are of the wood's
//! own species (its biome's log).
//!
//! - Fallen logs: in a LOG_CELL cell in a grove (more in old growth), a log LOG.0 to LOG.1 long lying along x or z on
//!   near-level ground, moss carpet on it where it is wet or old, its root end a torn-up root plate of rooted dirt, a
//!   few mushrooms by it in the shade.
//! - Stumps: a log a block or two high, here and there in the groves.
//! - The ground: patches of podzol (the conifer and old woods), coarse dirt and moss (the wet) on the grass.
//! - Mushroom clusters in the dark woods, and fewer in the conifers.
//! - Glades (ecology's holes in the groves): flowers of the wood's kind on their grass.
use super::{DRY, World, ecology, ops};
use std::sync::Arc;

const LOG_CELL: i32 = 12;
const LOG: (i32, i32) = (4, 7);
const MUSHROOM_CELL: i32 = 12;
/// The stand is sampled every STAND blocks (its fields are smooth): a chunk and 8 blocks about it.
const STAND: i32 = 4;

fn unit(seed: u64, x: i32, z: i32, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0xF0_4E57, x as u64, z as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// The wood's kind from its biome's name: its log, and whether it is a wood at all.
pub(super) fn wood(name: &str) -> Option<(&'static str, Kind)> {
    let n = name;
    if n.contains("mangrove") || n.contains("swamp") || n.contains("mushroom") {
        return None;
    }
    Some(if n.contains("dark_forest") {
        ("minecraft:dark_oak_log", Kind::Dark)
    } else if n.contains("pale_garden") {
        ("minecraft:pale_oak_log", Kind::Dark)
    } else if n.contains("birch") {
        ("minecraft:birch_log", Kind::Broad)
    } else if n.contains("taiga") || n.contains("grove") || n.contains("snowy") {
        ("minecraft:spruce_log", Kind::Conifer)
    } else if n.contains("jungle") {
        ("minecraft:jungle_log", Kind::Broad)
    } else if n.contains("cherry") {
        ("minecraft:cherry_log", Kind::Broad)
    } else if n.contains("forest") || n.contains("windswept") {
        ("minecraft:oak_log", Kind::Broad)
    } else {
        return None;
    })
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Broad,
    Conifer,
    Dark,
}

#[derive(Clone, Copy, Default)]
struct S {
    grove: f32,
    old: f32,
    wet: f32,
    wood: Option<(&'static str, Kind)>,
}

fn stand(world: &Arc<World>, x: i32, z: i32) -> S {
    // (no wood on a volcano's cone, peaks.rs: fallen logs had lain on its crater's lava, review of ff087c1)
    if world.cached_column(x, z).peak == 2 {
        return S::default();
    }
    let st = ecology::stand(world, x, z);
    let Some(b) = st.biome else { return S::default() };
    S { grove: st.grove, old: st.old, wet: st.wet, wood: wood(ecology::NAMES[b]) }
}

fn axis(log: &str, a: char) -> &'static str {
    // (the few logs this module lays, by name and axis)
    const LOGS: [&str; 7] = [
        "minecraft:oak_log", "minecraft:spruce_log", "minecraft:birch_log", "minecraft:dark_oak_log",
        "minecraft:jungle_log", "minecraft:cherry_log", "minecraft:pale_oak_log",
    ];
    const X: [&str; 7] = [
        "minecraft:oak_log[axis=x]", "minecraft:spruce_log[axis=x]", "minecraft:birch_log[axis=x]",
        "minecraft:dark_oak_log[axis=x]", "minecraft:jungle_log[axis=x]", "minecraft:cherry_log[axis=x]",
        "minecraft:pale_oak_log[axis=x]",
    ];
    const Z: [&str; 7] = [
        "minecraft:oak_log[axis=z]", "minecraft:spruce_log[axis=z]", "minecraft:birch_log[axis=z]",
        "minecraft:dark_oak_log[axis=z]", "minecraft:jungle_log[axis=z]", "minecraft:cherry_log[axis=z]",
        "minecraft:pale_oak_log[axis=z]",
    ];
    let i = LOGS.iter().position(|l| *l == log).unwrap_or(0);
    match a {
        'x' => X[i],
        'z' => Z[i],
        _ => LOGS[i],
    }
}

/// The forest floor's blocks in the chunk at x0 z0: `ground` (a column's ground's top block), `soil` (whether a block
/// is soil: grass, dirt and the like), `open` (air or a plant).
pub fn build(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    ground: &mut dyn FnMut(i32, i32) -> Option<i32>,
    soil: &mut dyn FnMut([i32; 3]) -> bool,
    open: &mut dyn FnMut([i32; 3]) -> bool,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    let seed = world.seed();
    // the stand on a grid over the chunk and 8 blocks about it
    const W: i32 = (16 + 16) / STAND + 1;
    let grid: Vec<S> = (0..W * W).map(|k| stand(world, x0 - 8 + (k % W) * STAND, z0 - 8 + (k / W) * STAND)).collect();
    if !grid.iter().any(|s| s.wood.is_some() && s.grove > 0.3) {
        return;
    }
    let at = |x: i32, z: i32| -> S {
        let (i, j) = (((x - x0 + 8 + STAND / 2) / STAND).clamp(0, W - 1), ((z - z0 + 8 + STAND / 2) / STAND).clamp(0, W - 1));
        grid[(j * W + i) as usize]
    };
    let inside = |x: i32, z: i32| (x0..x0 + 16).contains(&x) && (z0..z0 + 16).contains(&z);
    // the ground: podzol, coarse dirt and moss patches; glade flowers; stumps
    for lz in 0..16 {
        for lx in 0..16 {
            let (x, z) = (x0 + lx, z0 + lz);
            let s = at(x, z);
            let Some((log, kind)) = s.wood else { continue };
            let c = world.cached_column(x, z);
            if c.water > DRY || c.to_water < 1.5 || c.peak == 2 {
                continue;
            }
            let Some(g) = ground(x, z) else { continue };
            if !soil([x, g, z]) {
                continue;
            }
            let (fx, fz) = (f64::from(x), f64::from(z));
            if s.grove > 0.5 {
                let a = ops::fbm(seed ^ 0xF0D1, fx, fz, 16.0, 2);
                let b = ops::fbm(seed ^ 0xF0D2, fx, fz, 11.0, 2);
                let podzol = if kind == Kind::Conifer { 0.1 } else { 0.35 - 0.3 * f64::from(s.old) };
                if a > podzol {
                    out.push(([x, g, z], "minecraft:podzol"));
                } else if f64::from(s.wet) > 0.3 && b > 0.3 {
                    out.push(([x, g, z], "minecraft:moss_block"));
                } else if b < -0.45 {
                    out.push(([x, g, z], "minecraft:coarse_dirt"));
                }
                // a stump
                if unit(seed, x, z, 1) < 0.015 * f64::from(s.grove) && open([x, g + 1, z]) {
                    out.push(([x, g + 1, z], axis(log, 'y')));
                    if unit(seed, x, z, 2) < 0.35 && open([x, g + 2, z]) {
                        out.push(([x, g + 2, z], axis(log, 'y')));
                    } else if f64::from(s.wet.max(s.old)) > 0.3 && open([x, g + 2, z]) {
                        out.push(([x, g + 2, z], "minecraft:moss_carpet"));
                    }
                }
                continue;
            }
            // a glade in the wood: flowers on its grass
            if s.grove < 0.35 {
                let ring = [(10, 0), (-10, 0), (0, 10), (0, -10)].iter().filter(|&&(dx, dz)| at(x + dx, z + dz).grove > 0.5).count();
                if ring >= 3 && unit(seed, x, z, 3) < 0.14 && open([x, g + 1, z]) {
                    const BROAD: [&str; 6] = [
                        "minecraft:poppy", "minecraft:dandelion", "minecraft:oxeye_daisy", "minecraft:cornflower",
                        "minecraft:lily_of_the_valley", "minecraft:azure_bluet",
                    ];
                    const CONIFER: [&str; 3] = ["minecraft:fern", "minecraft:poppy", "minecraft:lily_of_the_valley"];
                    let pick = unit(seed, x, z, 4);
                    let f = match kind {
                        Kind::Conifer => CONIFER[(pick * 3.0) as usize % 3],
                        _ => BROAD[(pick * 6.0) as usize % 6],
                    };
                    out.push(([x, g + 1, z], f));
                }
            }
        }
    }
    // fallen logs (and their root mounds), from the cells about the chunk
    for j in (z0 - LOG.1 - 2).div_euclid(LOG_CELL)..=(z0 + 15 + LOG.1 + 2).div_euclid(LOG_CELL) {
        for i in (x0 - LOG.1 - 2).div_euclid(LOG_CELL)..=(x0 + 15 + LOG.1 + 2).div_euclid(LOG_CELL) {
            let x = i * LOG_CELL + (f64::from(LOG_CELL) * unit(seed, i, j, 10)) as i32;
            let z = j * LOG_CELL + (f64::from(LOG_CELL) * unit(seed, i, j, 11)) as i32;
            let s = stand(world, x, z);
            let Some((log, kind)) = s.wood else { continue };
            if s.grove < 0.45 || unit(seed, i, j, 12) > 0.5 + 0.4 * f64::from(s.old) {
                continue;
            }
            let len = LOG.0 + ((LOG.1 - LOG.0 + 1) as f64 * unit(seed, i, j, 13)) as i32;
            let (dx, dz, a) = if unit(seed, i, j, 14) < 0.5 { (1, 0, 'x') } else { (0, 1, 'z') };
            // level ground along it, dry, out of the streams
            let cols: Vec<_> = (-1..=len).map(|k| world.cached_column(x + k * dx, z + k * dz)).collect();
            let lo = cols.iter().map(|c| c.ground).fold(f32::INFINITY, f32::min);
            let hi = cols.iter().map(|c| c.ground).fold(f32::NEG_INFINITY, f32::max);
            if hi - lo > 2.0 || cols.iter().any(|c| c.water > DRY || c.to_water < 2.0 || c.slope > 0.5 || c.peak == 2) {
                continue;
            }
            let moss = f64::from(s.wet.max(s.old)) > 0.25 || kind == Kind::Dark;
            for k in 0..len {
                let (px, pz) = (x + k * dx, z + k * dz);
                if !inside(px, pz) {
                    continue;
                }
                let Some(g) = ground(px, pz) else { continue };
                if !open([px, g + 1, pz]) {
                    continue;
                }
                out.push(([px, g + 1, pz], axis(log, a)));
                if moss && unit(seed, px, pz, 15) < 0.55 && open([px, g + 2, pz]) {
                    out.push(([px, g + 2, pz], "minecraft:moss_carpet"));
                }
                // a mushroom beside it in the shade
                if (kind == Kind::Dark || s.old > 0.3) && unit(seed, px, pz, 16) < 0.25 {
                    let (sx, sz) = (px + dz, pz + dx);
                    if inside(sx, sz)
                        && let Some(gs) = ground(sx, sz)
                        && soil([sx, gs, sz])
                        && open([sx, gs + 1, sz])
                    {
                        let m = if unit(seed, px, pz, 17) < 0.7 { "minecraft:brown_mushroom" } else { "minecraft:red_mushroom" };
                        out.push(([sx, gs + 1, sz], m));
                    }
                }
            }
            // the root end: the torn-up root plate, a mound of rooted dirt three high in the middle, and its pit
            let (rx, rz) = (x - dx, z - dz);
            for (ox, oz, h) in [(0, 0, 3), (dz, dx, 2), (-dz, -dx, 2), (-dx, -dz, 1), (dz - dx, dx - dz, 1), (-dz - dx, -dx - dz, 1)] {
                let (px, pz) = (rx + ox, rz + oz);
                if !inside(px, pz) {
                    continue;
                }
                let Some(g) = ground(px, pz) else { continue };
                for y in g + 1..=g + h {
                    if open([px, y, pz]) {
                        out.push(([px, y, pz], "minecraft:rooted_dirt"));
                    }
                }
            }
        }
    }
    // mushroom clusters in the dark woods
    for j in z0.div_euclid(MUSHROOM_CELL) - 1..=(z0 + 15).div_euclid(MUSHROOM_CELL) + 1 {
        for i in x0.div_euclid(MUSHROOM_CELL) - 1..=(x0 + 15).div_euclid(MUSHROOM_CELL) + 1 {
            if unit(seed, i, j, 30) > 0.45 {
                continue;
            }
            let x = i * MUSHROOM_CELL + (f64::from(MUSHROOM_CELL) * unit(seed, i, j, 31)) as i32;
            let z = j * MUSHROOM_CELL + (f64::from(MUSHROOM_CELL) * unit(seed, i, j, 32)) as i32;
            // (the dark woods' clusters, and fewer in the conifers)
            match stand(world, x, z).wood {
                Some((_, Kind::Dark)) => {}
                Some((_, Kind::Conifer)) if unit(seed, i, j, 34) < 0.45 => {}
                _ => continue,
            }
            let red = unit(seed, i, j, 33) < 0.3;
            for k in 0..8u64 {
                let a = unit(seed, i, j, 40 + k) * std::f64::consts::TAU;
                let r = 3.0 * unit(seed, i, j, 50 + k);
                let (px, pz) = (x + (r * a.cos()).round() as i32, z + (r * a.sin()).round() as i32);
                if !inside(px, pz) {
                    continue;
                }
                let c = world.cached_column(px, pz);
                if c.water > DRY || c.peak == 2 {
                    continue;
                }
                let Some(g) = ground(px, pz) else { continue };
                if soil([px, g, pz]) && open([px, g + 1, pz]) {
                    out.push(([px, g + 1, pz], if red { "minecraft:red_mushroom" } else { "minecraft:brown_mushroom" }));
                }
            }
        }
    }
}
