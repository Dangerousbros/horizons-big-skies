//! Karst (docs/caves-upper.md 3.1): solution caves in the humid country's limestone. Its beds carry calcite
//! everywhere the climate is wet enough (surface.rs: the thin pale bed of every suite but the dry and hot); karst is a
//! slow regional share of that country, away from the sea, the cold peaks and the low ground.
//! - Passages on LEVELS bedding planes, stepping down from the water table (smooth between its nodes) as real cave
//!   levels follow their valley: a maze where a slow noise runs near zero, 4 to 6 wide, 2 to 6 high.
//! - Chambers where the cells pick them, with a flat floor on a level.
//! - Sinkholes: one cell in SINK_CELL at most; a funnel in the turf and a short throat onto a rubble cone in a chamber.
//! - At decoration, dripstone hanging from the karst's ceilings and standing on its floors, and calcite flowstone.

use super::super::super::{Column, DRY, World, ops, smooth};
use super::{AIR, COVER, FLOOR_MIN, Mat, Mode, Span, hash, unit};
use super::super::{Cell, Kind, Sense, Site};
use super::table;
use std::sync::Arc;

/// The passages' levels: how many, and how far apart (blocks).
const LEVELS: usize = 5;
/// The levels start this many under the table's (the lowest dry under it: phreatic passages, left dry where they lie
/// deeper than a lake's reach under its level).
const UNDER: f64 = 2.0;
const LEVEL_GAP: f64 = 14.0;
/// A passage's half-width in the network noise.
const NET: f64 = 0.055;
/// The chambers' cells (blocks) and the share that hold one.
pub const CHAMBER_CELL: i32 = 48;
const CHAMBER_SHARE: f64 = 0.4;
/// The sinkholes' cells (blocks) and the share of suitable ones that hold one.
pub const SINK_CELL: i32 = 256;
const SINK_SHARE: f64 = 0.6;

/// How much of karst country a column is in (0 to 1; over 0.5 it is karst).
pub fn province(world: &World, x: i32, z: i32, c: &Column) -> f64 {
    let (t, h) = (f64::from(c.temperature), f64::from(c.humidity));
    if c.ground < 72.0 || c.to_sea < 48.0 || (t > 0.5 && h < 0.1) || (t > 0.2 && h < -0.1) || t < -0.45 {
        return 0.0;
    }
    let r = ops::fbm(world.seed() ^ 0xCA51, f64::from(x), f64::from(z), 2400.0, 2);
    smooth(0.0, 0.1, r) * smooth(-0.25, -0.05, h) * smooth(72.0, 84.0, f64::from(c.ground))
}

/// A chamber: middle, radii, floor.
#[derive(Clone, Copy, Debug)]
pub struct Chamber {
    pub x: f64,
    pub z: f64,
    pub rx: f64,
    pub ry: f64,
    pub floor: f64,
}

/// A sinkhole: its middle, funnel radius and depth, the ground at its middle, and its chamber under it.
#[derive(Clone, Copy, Debug)]
pub struct Sink {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub depth: f64,
    pub ground: f64,
    pub chamber: Chamber,
}

pub struct Near {
    pub chambers: Vec<Chamber>,
    pub sinks: Vec<Sink>,
    /// Whether any karst lies about the chunk at all.
    pub any: bool,
}

/// The level of passage `n` at column x z (its floor's y), or None where there is no table about it.
fn level(world: &Arc<World>, x: i32, z: i32, n: usize, base: Option<f64>, ground: f64) -> f64 {
    let base = base.unwrap_or(ground - 70.0);
    let wobble = 3.0 * ops::fbm(world.seed() ^ (0xCA70 + n as u64), f64::from(x), f64::from(z), 220.0, 2);
    base - 1.0 + LEVEL_GAP * (n as f64 - UNDER) + wobble
}

pub fn chamber_in(world: &Arc<World>, i: i32, j: i32) -> Option<Chamber> {
    let s = world.seed();
    if unit(s, i.into(), j.into(), 1) > CHAMBER_SHARE {
        return None;
    }
    let x = (i * CHAMBER_CELL) as f64 + 10.0 + unit(s, i.into(), j.into(), 2) * (CHAMBER_CELL - 20) as f64;
    let z = (j * CHAMBER_CELL) as f64 + 10.0 + unit(s, i.into(), j.into(), 3) * (CHAMBER_CELL - 20) as f64;
    let (bx, bz) = (x as i32, z as i32);
    let c = world.cached_column(bx, bz);
    if province(world, bx, bz, &c) < 0.5 {
        return None;
    }
    let u = unit(s, i.into(), j.into(), 4);
    let (rx, ry) = (6.0 + 4.0 * u, 3.5 + 3.0 * u);
    let base = table::smooth_level(world, bx, bz);
    let ground = f64::from(c.ground);
    // on the highest level whose roof keeps COVER under the ground (and the lowest ground about it)
    let low = [(0, 0), (8, 0), (-8, 0), (0, 8), (0, -8)]
        .iter()
        .map(|&(dx, dz)| f64::from(world.cached_column(bx + dx, bz + dz).ground))
        .fold(ground, f64::min);
    let pick = (unit(s, i.into(), j.into(), 5) * LEVELS as f64) as usize;
    (0..=pick).rev().map(|n| level(world, bx, bz, n, base, ground)).find_map(|floor| {
        (floor >= FLOOR_MIN && floor + 1.6 * ry <= low - COVER).then_some(Chamber { x, z, rx, ry, floor })
    })
}

pub fn sink_in(world: &Arc<World>, i: i32, j: i32) -> Option<Sink> {
    let s = world.seed();
    if unit(s, i.into(), j.into(), 11) > SINK_SHARE {
        return None;
    }
    let x = (i * SINK_CELL) as f64 + 40.0 + unit(s, i.into(), j.into(), 12) * (SINK_CELL - 80) as f64;
    let z = (j * SINK_CELL) as f64 + 40.0 + unit(s, i.into(), j.into(), 13) * (SINK_CELL - 80) as f64;
    let (bx, bz) = (x as i32, z as i32);
    let c = world.cached_column(bx, bz);
    if province(world, bx, bz, &c) < 0.6 || c.to_water < 16.0 || c.water > DRY {
        return None;
    }
    let u = unit(s, i.into(), j.into(), 14);
    let (r, depth) = (5.0 + 2.0 * u, 3.0 + 2.0 * unit(s, i.into(), j.into(), 15));
    // gentle ground all over the funnel
    for (dx, dz) in [(0, 0), (6, 0), (-6, 0), (0, 6), (0, -6), (10, 10), (-10, -10), (10, -10), (-10, 10)] {
        let n = world.cached_column(bx + dx, bz + dz);
        if n.slope > 0.3 || n.to_water < 10.0 || (f64::from(n.ground) - f64::from(c.ground)).abs() > 4.0 {
            return None;
        }
    }
    let ground = f64::from(c.ground);
    // the chamber under it: the throat's foot 10 blocks over a 5-high rubble cone on its floor
    let floor = ground - depth - 15.0;
    if floor < FLOOR_MIN {
        return None;
    }
    let chamber = Chamber { x, z, rx: 7.0 + 2.0 * u, ry: 5.0, floor };
    Some(Sink { x, z, r, depth, ground, chamber })
}

/// The chambers and sinkholes that reach into the chunk at x0 z0.
pub fn near(world: &Arc<World>, x0: i32, z0: i32) -> Near {
    let any = [(0, 0), (15, 0), (0, 15), (15, 15), (8, 8), (-24, 8), (40, 8), (8, -24), (8, 40)]
        .iter()
        .any(|&(dx, dz)| province(world, x0 + dx, z0 + dz, &world.cached_column(x0 + dx, z0 + dz)) > 0.3);
    let mut chambers = Vec::new();
    let mut sinks = Vec::new();
    if any {
        let reach = 16;
        let (i0, i1) = ((x0 - reach).div_euclid(CHAMBER_CELL), (x0 + 16 + reach).div_euclid(CHAMBER_CELL));
        let (j0, j1) = ((z0 - reach).div_euclid(CHAMBER_CELL), (z0 + 16 + reach).div_euclid(CHAMBER_CELL));
        for j in j0..=j1 {
            for i in i0..=i1 {
                chambers.extend(chamber_in(world, i, j));
            }
        }
        let (i0, i1) = ((x0 - reach).div_euclid(SINK_CELL), (x0 + 16 + reach).div_euclid(SINK_CELL));
        let (j0, j1) = ((z0 - reach).div_euclid(SINK_CELL), (z0 + 16 + reach).div_euclid(SINK_CELL));
        for j in j0..=j1 {
            for i in i0..=i1 {
                if let Some(s) = sink_in(world, i, j) {
                    chambers.push(s.chamber);
                    sinks.push(s);
                }
            }
        }
    }
    Near { chambers, sinks, any }
}

/// A chamber's span in column x z.
fn chamber_span(world: &Arc<World>, ch: &Chamber, x: i32, z: i32) -> Option<(f64, f64)> {
    let (dx, dz) = (f64::from(x) + 0.5 - ch.x, f64::from(z) + 0.5 - ch.z);
    let wobble = 1.0 + 0.18 * ops::perlin(world.seed() ^ 0xCA75, f64::from(x) / 7.0, f64::from(z) / 7.0);
    let d = dx.hypot(dz) / (ch.rx * wobble);
    if d >= 1.0 {
        return None;
    }
    let roof = ch.floor + 1.6 * ch.ry * (1.0 - d * d).sqrt();
    (roof > ch.floor + 1.0).then_some((ch.floor, roof))
}

/// The karst's spans in column x z.
pub fn column(world: &Arc<World>, near: &Near, x: i32, z: i32, c: &Column, out: &mut Vec<Span>) {
    if !near.any {
        return;
    }
    let ground = f64::from(c.ground);
    let p = province(world, x, z, c);
    let seed = world.seed();
    let (fx, fz) = (f64::from(x), f64::from(z));
    // the passages
    if p > 0.5 {
        let base = table::smooth_level(world, x, z);
        for n in 0..LEVELS {
            let s = seed ^ (0xCA80 + n as u64);
            let warp = 30.0 * ops::fbm(s ^ 0x11, fx, fz, 160.0, 1);
            let net = ops::fbm(s, fx + warp, fz - warp, 70.0, 2).abs();
            if net >= NET || ops::fbm(s ^ 0x22, fx, fz, 260.0, 1) < -0.15 {
                continue;
            }
            let q = 1.0 - net / NET;
            let floor = level(world, x, z, n, base, ground);
            let roof = floor + 1.5 + 4.5 * q.sqrt();
            if floor < FLOOR_MIN || roof > ground - COVER {
                continue;
            }
            out.extend(Span::new(floor, roof, Mode::Cut, AIR, Kind::Karst));
        }
    }
    // the chambers
    for ch in &near.chambers {
        if let Some((lo, hi)) = chamber_span(world, ch, x, z) {
            out.extend(Span::new(lo, hi.min(ground - COVER), Mode::Cut, AIR, Kind::Karst));
        }
    }
    // the sinkholes: the funnel, the throat, the rubble cone
    for s in &near.sinks {
        let (dx, dz) = (fx + 0.5 - s.x, fz + 0.5 - s.z);
        let rim = s.r * (1.0 + 0.15 * ops::perlin(seed ^ 0xCA76, fx / 4.0, fz / 4.0));
        let d = dx.hypot(dz);
        if d >= rim + 1.0 {
            continue;
        }
        let throat = 1.8 + 0.5 * ops::perlin(seed ^ 0xCA77, fx / 3.0, fz / 3.0);
        let ch = &s.chamber;
        let roof = ch.floor + 1.6 * ch.ry;
        if d < throat {
            out.extend(Span::new(roof - 1.0, ground + 2.0, Mode::Cut, AIR, Kind::Karst));
        } else if d < rim {
            // the funnel: its turf down to the throat's lip, the soil's own slope
            let t = d / rim;
            let sag = s.depth * (1.0 - t * t);
            let top = (s.ground - sag).min(ground);
            out.extend(Span::new(top, ground + 2.0, Mode::Cut, AIR, Kind::Karst));
            let turf = if t < 0.45 { "minecraft:coarse_dirt" } else if hash(seed, x, 0, z) < 0.3 { "minecraft:moss_block" } else { "minecraft:grass_block" };
            out.extend(Span::new(top - 1.0, top, Mode::Line, Mat::Block(turf), Kind::Karst));
        }
        // the rubble cone under the throat, on the chamber's floor
        let cone = 5.0 - 1.1 * d;
        if cone > 0.0 {
            out.extend(Span::new(ch.floor, ch.floor + cone, Mode::Fill, Mat::Rubble, Kind::Karst));
        }
    }
}

/// The karst's dripstone and flowstone in the chunk at x0 z0, on finished walls (any cave in karst country, under
/// COVER).
pub fn decorate(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    look: &mut dyn FnMut([i32; 3]) -> Cell,
    plan: &mut Vec<([i32; 3], &'static str)>,
) {
    if !near(world, x0, z0).any {
        return;
    }
    let seed = world.seed();
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx, z0 + dz);
            let c = world.cached_column(x, z);
            if province(world, x, z, &c) < 0.5 {
                continue;
            }
            let top = (f64::from(c.ground) - COVER) as i32;
            let mut above = look([x, top, z]);
            for y in (FLOOR_MIN as i32..top).rev() {
                let here = look([x, y, z]);
                let u = hash(seed ^ 0xD819, x, y, z);
                if here == Cell::Air && above == Cell::Solid {
                    // a ceiling: a stalactite, now and then two long
                    if u < 0.07 {
                        if u < 0.025 && look([x, y - 1, z]) == Cell::Air && look([x, y - 2, z]) == Cell::Air {
                            plan.push(([x, y, z], "minecraft:pointed_dripstone[vertical_direction=down,thickness=frustum]"));
                            plan.push(([x, y - 1, z], "minecraft:pointed_dripstone[vertical_direction=down,thickness=tip]"));
                        } else {
                            plan.push(([x, y, z], "minecraft:pointed_dripstone[vertical_direction=down,thickness=tip]"));
                        }
                        plan.push(([x, y + 1, z], "minecraft:dripstone_block"));
                    }
                } else if here == Cell::Solid && above == Cell::Air {
                    // a floor: flowstone in patches, a stalagmite here and there
                    if ops::perlin(seed ^ 0xD81A, f64::from(x) / 5.0, f64::from(z) / 5.0 + f64::from(y)) > 0.15 {
                        plan.push(([x, y, z], "minecraft:calcite"));
                    }
                    if u > 0.96 && look([x, y + 2, z]) == Cell::Air {
                        plan.push(([x, y, z], "minecraft:dripstone_block"));
                        plan.push(([x, y + 1, z], "minecraft:pointed_dripstone[vertical_direction=up,thickness=tip]"));
                    }
                }
                above = here;
            }
        }
    }
}

pub fn sites_near(world: &Arc<World>, x: i32, z: i32, r: i32, out: &mut Vec<Site>) {
    let n = near(world, x - r, z - r);
    let _ = n;
    // the chambers and sinkholes within r (a grid of near() calls over the square)
    let mut seen = Vec::new();
    for gz in ((z - r)..=(z + r)).step_by(16) {
        for gx in ((x - r)..=(x + r)).step_by(16) {
            for ch in near(world, gx & !15, gz & !15).chambers {
                let key = (ch.x as i32, ch.z as i32);
                if !seen.contains(&key) && (ch.x - f64::from(x)).hypot(ch.z - f64::from(z)) <= f64::from(r) + ch.rx {
                    seen.push(key);
                    out.push(Site {
                        kind: Kind::Karst,
                        min: [(ch.x - ch.rx) as i32, ch.floor as i32, (ch.z - ch.rx) as i32],
                        max: [(ch.x + ch.rx) as i32, (ch.floor + 1.6 * ch.ry) as i32 + 1, (ch.z + ch.rx) as i32],
                    });
                }
            }
        }
    }
}

pub fn sense(world: &Arc<World>, x: i32, z: i32, r: i32, sense: &mut Sense) {
    let (i0, i1) = ((x - r).div_euclid(SINK_CELL), (x + r).div_euclid(SINK_CELL));
    let (j0, j1) = ((z - r).div_euclid(SINK_CELL), (z + r).div_euclid(SINK_CELL));
    for j in j0..=j1 {
        for i in i0..=i1 {
            if let Some(s) = sink_in(world, i, j)
                && (s.x - f64::from(x)).hypot(s.z - f64::from(z)) <= f64::from(r)
            {
                sense.openings.push(([s.x as f32, (s.ground - s.depth) as f32, s.z as f32], 3.6, [0.0, 1.0, 0.0]));
            }
        }
    }
    // the chambers under the table's level: lakes
    let mut sites = Vec::new();
    sites_near(world, x, z, r, &mut sites);
    for s in sites {
        let (cx, cz) = ((s.min[0] + s.max[0]) / 2, (s.min[2] + s.max[2]) / 2);
        if let Some(l) = table::lake_level(world, cx, cz)
            && l > s.min[1]
            && l < s.max[1]
        {
            sense.lakes.push(([cx as f32, l as f32 + 1.0, cz as f32], ((s.max[0] - s.min[0]) / 2) as f32));
        }
        // a chamber across a step of the table (its lake higher on one side, by 1 to FALL_MOST): a fall where the
        // levels meet (the map's estimate: the chunk fill makes the falls themselves, in any cave)
        let probes = [(cx, cz), (s.min[0], cz), (s.max[0], cz), (cx, s.min[2]), (cx, s.max[2])];
        let levels: Vec<([i32; 2], i32)> =
            probes.iter().filter_map(|&(px, pz)| table::lake_level(world, px, pz).map(|l| ([px, pz], l))).collect();
        if let (Some(hi), Some(lo)) = (levels.iter().max_by_key(|p| p.1), levels.iter().min_by_key(|p| p.1))
            && (1..=table::FALL_MOST).contains(&(hi.1 - lo.1))
            && lo.1 > s.min[1]
            && hi.1 < s.max[1]
        {
            let (mx, mz) = ((hi.0[0] + lo.0[0]) as f32 / 2.0, (hi.0[1] + lo.0[1]) as f32 / 2.0);
            sense.falls.push(([mx, hi.1 as f32 + 1.0, mz], (hi.1 - lo.1) as f32));
        }
    }
}
