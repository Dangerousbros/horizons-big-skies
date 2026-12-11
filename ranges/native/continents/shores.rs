//! The shores' detail (the coasts pass), built with the rest of the small-scale detail (detail.rs):
//!
//! - palms: on the warm seas' beaches (the mainland's and the islands', isles.rs), spaced in groves with gaps between,
//!   palm trees of vanilla's jungle log and leaves: a tall thin trunk curving out over the sand toward the water,
//!   stepping over every two or three blocks, and a star of five to seven long fronds drooping from its top;
//! - shore ice: in the cold seas (where vanilla's sea, not frozen over, stays open water), the shallows along the
//!   shore iced over a few blocks out, raggedly, and the narrow inlets frozen across.
use super::{World, ecology, ops, smooth, surface};
use std::sync::Arc;

/// Palms: the cell (blocks) each may stand in, the share of cells with one where the grove noise is full, the grove
/// noise's period (blocks), and the reach of a palm (blocks from its foot: lean and fronds) a chunk looks out for.
const PALM: (i32, f64, f64, i32) = (10, 0.8, 70.0, 10);
/// Shore ice: how deep the shallows it covers (blocks of water at most, and the noise's swing), and how far across
/// (blocks) an inlet freezes over.
const ICE: (f32, f32, i32) = (2.5, 2.0, 14);

const LOG: &str = "minecraft:jungle_log[axis=y]";
const LEAVES: &str = "minecraft:jungle_leaves[persistent=true]";

fn unit(seed: u64, x: i32, z: i32, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0x9A1B, x as u64, z as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// Whether a palm may stand on the column: a warm sea's beach, its own sand, near the water.
fn palm_ground(world: &Arc<World>, x: i32, z: i32) -> bool {
    let c = world.cached_column(x, z);
    if c.water > super::DRY || c.ground < 62.5 || c.ground > 68.0 || c.to_sea > 18.0 || ecology::class(&c) < 3 {
        return false;
    }
    let beach = ecology::surface(world, x, z, &c) == Some(ecology::B::Beach as usize);
    // (none by a stream's water, whose banks it would stand over: the crown's reach clear of it)
    let stream = (-5..=5).step_by(2).any(|dz| (-5..=5).step_by(2).any(|dx| world.cached_column(x + dx, z + dz).water > super::DRY));
    beach && !stream && matches!(surface::land_cover(world, x, z), -1.0 | 4.0)
}

/// The foot of the palm cell holding x z (where a palm would stand in it, if one does).
pub fn palm_foot(world: &Arc<World>, x: i32, z: i32) -> Option<(i32, i32)> {
    let (i, j) = (x.div_euclid(PALM.0), z.div_euclid(PALM.0));
    Some((i * PALM.0 + (unit(world.seed, i, j, 1) * PALM.0 as f64) as i32, j * PALM.0 + (unit(world.seed, i, j, 2) * PALM.0 as f64) as i32))
}

/// A palm at the column x z, if one stands there: its blocks (positions and names), whole.
pub fn palm(world: &Arc<World>, x: i32, z: i32) -> Option<Vec<([i32; 3], &'static str)>> {
    let seed = world.seed;
    let (i, j) = (x.div_euclid(PALM.0), z.div_euclid(PALM.0));
    // (the cell's own foot: one place in it)
    let fx = i * PALM.0 + (unit(seed, i, j, 1) * PALM.0 as f64) as i32;
    let fz = j * PALM.0 + (unit(seed, i, j, 2) * PALM.0 as f64) as i32;
    if (fx, fz) != (x, z) {
        return None;
    }
    // (groves on most warm beaches, gaps between: after playtest 37, from smooth(-0.15, 0.3) and 0.45)
    let grove = smooth(-0.4, 0.05, ops::fbm(seed ^ 0x9A1C, f64::from(x), f64::from(z), PALM.2, 2));
    if unit(seed, i, j, 3) > PALM.1 * grove || !palm_ground(world, x, z) {
        return None;
    }
    let c = world.cached_column(x, z);
    let y0 = c.ground.ceil() as i32;
    let r = |k: u64| unit(seed, i, j, 10 + k);
    // a tall thin trunk, 9 to 13
    let h = 9 + (r(0) * 5.0) as i32;
    // its lean: out down the beach toward the water (its aspect), 2 to 4 blocks over its height, stepping over every 2
    // or 3 blocks and more often near the top (a curve); one in six nearly straight
    let a = c.aspect as f64 + (r(2) - 0.5) * 1.2;
    let lean = if r(3) < 0.17 { 1.5 } else { 2.5 + 2.0 * r(4) };
    let (ux, uz) = (a.cos(), a.sin());
    let mut v = Vec::new();
    let mut prev = (0, 0);
    let mut top = [x, y0, z];
    for k in 0..h {
        let f = (f64::from(k) / f64::from(h - 1)).powf(1.6);
        let off = ((lean * f * ux).round() as i32, (lean * f * uz).round() as i32);
        // (where it steps over, a log at the step too, so the trunk stays joined face to face)
        if off != prev {
            v.push(([x + prev.0, y0 + k, z + prev.1], LOG));
            if off.0 != prev.0 && off.1 != prev.1 {
                v.push(([x + off.0, y0 + k, z + prev.1], LOG));
            }
        }
        top = [x + off.0, y0 + k, z + off.1];
        v.push((top, LOG));
        prev = off;
    }
    // the crown: a leaf capping the trunk and five to seven long fronds out from it, star-like and open: each level
    // with the cap for two blocks, then drooping a block at a time to its tip, and a leaf hanging under the tip
    let [tx, ty, tz] = top;
    v.push(([tx, ty + 1, tz], LEAVES));
    let n = 5 + (r(5) * 3.0) as usize;
    let a0 = std::f64::consts::TAU * r(6);
    let len = 4 + i32::from(r(1) < 0.35 && h >= 11);
    let mut used = Vec::new();
    for k in 0..n {
        let ang = a0 + std::f64::consts::TAU * k as f64 / n as f64 + (r(20 + k as u64) - 0.5) * 0.4;
        let (dx, dz) = (ang.cos().round() as i32, ang.sin().round() as i32);
        if (dx, dz) == (0, 0) || used.contains(&(dx, dz)) {
            continue;
        }
        used.push((dx, dz));
        // (a diagonal frond a block shorter: its steps are longer)
        let l = if dx != 0 && dz != 0 { len - 1 } else { len };
        for s in 1..=l {
            let y = ty + 1 - (s - 2).max(0);
            v.push(([tx + dx * s, y, tz + dz * s], LEAVES));
            if s == l {
                v.push(([tx + dx * s, y - 1, tz + dz * s], LEAVES));
            }
        }
    }
    Some(v)
}

/// Whether a sea column is iced over at its top: a frozen sea's shallows along the shore, raggedly, or an inlet narrow
/// enough to freeze across. (After playtest 40: only where the land has its snow, the frozen class; a cold sea's had
/// frozen beside green taiga.)
fn iced(world: &Arc<World>, x: i32, z: i32) -> bool {
    let c = world.cached_column(x, z);
    if c.ground >= 62.0 || c.water > super::DRY || c.to_sea > 0.0 || ecology::class(&c) > 0 {
        return false;
    }
    let n = ops::fbm(world.seed ^ 0x1CE5, f64::from(x), f64::from(z), 16.0, 2) as f32;
    if 62.0 - c.ground <= ICE.0 + ICE.1 * n {
        return true;
    }
    // an inlet: land within ICE.2 on two opposite sides
    let land = |dx: i32, dz: i32| (1..=ICE.2 / 2).any(|k| world.cached_column(x + 2 * k * dx, z + 2 * k * dz).ground >= 62.0);
    (land(1, 0) && land(-1, 0)) || (land(0, 1) && land(0, -1)) || (land(1, 1) && land(-1, -1)) || (land(1, -1) && land(-1, 1))
}

/// Rock pools: the cell (blocks) each may lie in, the share of cells with one where the shore suits, and the most
/// a pool reaches from its middle (blocks), its rim a block further.
pub const POOL: (i32, f64, f64) = (6, 0.9, 3.2);

/// Whether a column is a rocky shore's platform by the water: dry rock or cobbles (or a stony shore's shingle) a
/// block or so over the water, near level, the sea within 10 blocks but not within 2.
fn platform(world: &Arc<World>, x: i32, z: i32) -> bool {
    let c = world.cached_column(x, z);
    if c.water > super::DRY || !(62.0..65.5).contains(&c.ground) || c.isle || c.to_sea > 14.0 || ecology::arid(&c) {
        return false;
    }
    let code = surface::land_cover(world, x, z);
    let stony = ecology::surface(world, x, z, &c) == Some(ecology::B::StonyShore as usize);
    let rocky = code == 7.0 || code == surface::COBBLESTONE || code == surface::MOSSY_COBBLESTONE || (stony && code == 3.0);
    rocky && surface::slope(world, x, z) < 0.6 && surface::sea_within(world, x, z, 10) && !surface::sea_within(world, x, z, 2)
}

/// The rock pool in pool cell i j, if one is there: its middle, its water's level (y), semi-axes, turn and depth.
pub fn pool_at(world: &Arc<World>, i: i32, j: i32) -> Option<(i32, i32, i32, f64, f64, f64, i32)> {
    let u = |k: u64| unit(world.seed, i, j, 300 + k);
    let cx = i * POOL.0 + (u(0) * f64::from(POOL.0)) as i32;
    let cz = j * POOL.0 + (u(1) * f64::from(POOL.0)) as i32;
    // (in clusters along the rocky shores: where a 60-block noise isn't low)
    let cluster = ops::fbm(world.seed ^ 0x9A1D, f64::from(cx), f64::from(cz), 60.0, 2);
    if u(2) > POOL.1 * smooth(-0.6, -0.2, cluster) || !platform(world, cx, cz) {
        return None;
    }
    let level = (world.cached_column(cx, cz).ground.floor() as i32).clamp(62, 64);
    let (a, b) = (1.0 + 2.2 * u(3), 1.0 + 2.2 * u(4));
    Some((cx, cz, level, a, b, std::f64::consts::PI * u(5), if u(6) < 0.5 { 2 } else { 1 }))
}

/// The rock pools in the chunk at x0 z0: hollows 2 to 6 across and 1 or 2 deep in a rocky shore's platform, in
/// clusters, water over a floor of gravel (cold) or sand, seagrass and kelp in them, and in the warm seas sea pickles
/// and a little coral; each with a rim of rock about it, raised where the ground about it lies lower or the sea
/// reaches it. Each chunk builds its own columns of a pool, from the map (its level the middle's ground), so a pool
/// is never cut at a chunk's edge.
fn rock_pools(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    block: &mut dyn FnMut([i32; 3]) -> u8,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    let seed = world.seed;
    let reach = POOL.2.ceil() as i32 + 2;
    // the top solid block of a column near y (None: the sea's water over it)
    let top = |x: i32, z: i32, y: i32, block: &mut dyn FnMut([i32; 3]) -> u8| -> Option<i32> {
        for t in (y - 5..=y + 4).rev() {
            match block([x, t, z]) {
                2 => return Some(t),
                1 => return None,
                _ => {}
            }
        }
        Some(y - 6)
    };
    for j in (z0 - reach).div_euclid(POOL.0)..=(z0 + 15 + reach).div_euclid(POOL.0) {
        for i in (x0 - reach).div_euclid(POOL.0)..=(x0 + 15 + reach).div_euclid(POOL.0) {
            let Some((cx, cz, level, a, b, turn, deep)) = pool_at(world, i, j) else { continue };
            if cx + reach < x0 || cx - reach > x0 + 15 || cz + reach < z0 || cz - reach > z0 + 15 {
                continue;
            }
            let (ca, sa) = (turn.cos(), turn.sin());
            let ellipse = |x: i32, z: i32, grow: f64| {
                let (dx, dz) = (f64::from(x - cx), f64::from(z - cz));
                let (p, q) = ((dx * ca + dz * sa) / (a + grow), (dz * ca - dx * sa) / (b + grow));
                p * p + q * q
            };
            let class = ecology::class(&world.cached_column(cx, cz));
            for z in (cz - reach).max(z0)..=(cz + reach).min(z0 + 15) {
                for x in (cx - reach).max(x0)..=(cx + reach).min(x0 + 15) {
                    let e = ellipse(x, z, 0.0);
                    if e <= 1.0 {
                        // the pool: cut down to its level (or filled up to its floor), water, its floor and growth
                        let t = top(x, z, level, block);
                        let d = if e < 0.45 { deep } else { 1 };
                        let floor = level - d;
                        if let Some(t) = t {
                            for y in level + 1..=t {
                                out.push(([x, y, z], "minecraft:air"));
                            }
                            for y in t + 1..floor {
                                out.push(([x, y, z], "minecraft:stone"));
                            }
                        } else {
                            for y in level - 6..floor {
                                if block([x, y, z]) != 2 {
                                    out.push(([x, y, z], "minecraft:stone"));
                                }
                            }
                        }
                        for k in 0..d {
                            out.push(([x, level - k, z], "minecraft:water"));
                        }
                        let v = unit(seed, x, z, 320);
                        out.push(([x, floor, z], if class <= 1 || v < 0.3 { "minecraft:gravel" } else { "minecraft:sand" }));
                        let w = unit(seed, x, z, 321);
                        let grow = if class >= 3 && w < 0.12 {
                            Some("minecraft:sea_pickle[pickles=2,waterlogged=true]")
                        } else if class >= 3 && w < 0.2 {
                            Some(["minecraft:brain_coral_fan[waterlogged=true]", "minecraft:tube_coral_fan[waterlogged=true]", "minecraft:horn_coral[waterlogged=true]"][(w * 100.0) as usize % 3])
                        } else if d == 2 && w < 0.32 {
                            // (kelp a block tall, its top under the water's surface)
                            Some("minecraft:kelp[age=25]")
                        } else if w < 0.45 {
                            Some("minecraft:seagrass")
                        } else {
                            None
                        };
                        if let Some(g) = grow {
                            out.push(([x, floor + 1, z], g));
                        }
                    } else if ellipse(x, z, 1.3) <= 1.0 {
                        // its rim: rock up to the pool's level where the ground lies lower or the sea is in
                        let t = top(x, z, level, block);
                        let from = t.map_or(level - 6, |t| t + 1);
                        for y in from..=level {
                            if block([x, y, z]) != 2 {
                                out.push(([x, y, z], if unit(seed, x, z, 322) < 0.3 { "minecraft:cobblestone" } else { "minecraft:stone" }));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Sea rocks: the cell (blocks) each may lie in, the share of cells with one where the coast suits, how far off the
/// land (blocks) one may stand, and the most it reaches from its middle (blocks).
pub const ROCKS: (i32, f64, i32, f64) = (36, 0.55, 30, 9.0);

/// A sea rock's kind: a stack (temperate: a tall pillar of rock off a headland, now and then an arch through it), a
/// skerry (cold: a low wide hump of bare rock), an iceberg (frozen: packed ice about a blue ice core) or a rocky islet
/// (warm: a low knoll of rock).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rock {
    Stack,
    Arch,
    Skerry,
    Iceberg,
    Islet,
}

/// The sea rock in rock cell i j, if one is there: its middle, kind, radii, turn and height over the water.
pub fn rock_at(world: &Arc<World>, i: i32, j: i32) -> Option<(i32, i32, Rock, f64, f64, f64, i32)> {
    let u = |k: u64| unit(world.seed, i, j, 400 + k);
    let cx = i * ROCKS.0 + (u(0) * f64::from(ROCKS.0)) as i32;
    let cz = j * ROCKS.0 + (u(1) * f64::from(ROCKS.0)) as i32;
    let cluster = ops::fbm(world.seed ^ 0x9A1E, f64::from(cx), f64::from(cz), 220.0, 2);
    // (the cold seas' skerries the commonest: after playtest 37 they had been too few to see)
    // (and the frozen seas' icebergs fewer, larger: after playtest 40 many small ragged ones had looked broken)
    let c0 = world.cached_column(cx, cz);
    let share = if ecology::class(&c0) == 0 { 0.6 } else if c0.temperature < -0.1 { 0.85 } else { ROCKS.1 };
    if u(2) > share * smooth(-0.35, 0.1, cluster) {
        return None;
    }
    let c = world.cached_column(cx, cz);
    let depth = 62.0 - c.ground;
    let class = ecology::class(&c);
    // (an iceberg drifts: anywhere on a frozen sea up to 30 deep; the rest stand in the shallows)
    if c.water > super::DRY || c.to_sea > 0.0 || c.isle || !(1.5..if class == 0 { 30.0 } else { 12.0 }).contains(&depth) {
        return None;
    }
    // the land near: within ROCKS.2 blocks on some ray, the mainland's (not an island's); and how high it stands
    let mut near: Option<f32> = None;
    for k in 0..8 {
        let a = std::f64::consts::TAU * f64::from(k) / 8.0;
        for d in (4..=ROCKS.2).step_by(4) {
            let q = world.cached_column(cx + (f64::from(d) * a.cos()) as i32, cz + (f64::from(d) * a.sin()) as i32);
            if q.ground >= 62.0 && !q.isle {
                let back = world.cached_column(cx + (f64::from(d + 12) * a.cos()) as i32, cz + (f64::from(d + 12) * a.sin()) as i32);
                near = Some(near.unwrap_or(0.0).max(back.ground.max(q.ground)));
                break;
            }
        }
    }
    let land = if class == 0 { near.unwrap_or(0.0) } else { near? };
    let turn = std::f64::consts::PI * u(3);
    match class {
        // (5 to 12 by 4 to 9 from its middle at the water, 6 to 18 high)
        0 => Some((cx, cz, Rock::Iceberg, 5.0 + 7.0 * u(4), 4.0 + 5.0 * u(5), turn, 6 + (u(6) * 12.0) as i32)),
        // (4 to 15 across, 1 to 4 over the water)
        1 => Some((cx, cz, Rock::Skerry, 2.5 + 5.0 * u(4), 2.0 + 4.0 * u(5), turn, 1 + (u(6) * 4.0) as i32)),
        2 => {
            // (off a headland or a rocky shore: high ground behind, or the rocky kinds of shore)
            let (px, pz) = world.map_point(cx, cz);
            let rocky = matches!(super::shore_kind(world.seed, px, pz, c.temperature), super::Shore::Rocky | super::Shore::Boulders);
            if land < 70.0 && !rocky {
                // (off a low temperate coast: a low rocky islet, a skerry, now and then)
                return (u(8) < 0.5).then(|| (cx, cz, Rock::Skerry, 2.5 + 4.0 * u(4), 2.0 + 3.0 * u(5), turn, 1 + (u(6) * 3.0) as i32));
            }
            let (a, b) = (2.0 + 2.8 * u(4), 2.0 + 2.0 * u(5));
            let arch = a.max(b) > 3.6 && u(7) < 0.45 && u(6) > 0.2;
            Some((cx, cz, if arch { Rock::Arch } else { Rock::Stack }, a, b, turn, 7 + (u(6) * 15.0) as i32))
        }
        _ => (u(7) < 0.5).then(|| (cx, cz, Rock::Islet, 3.0 + 4.0 * u(4), 2.5 + 3.0 * u(5), turn, 2 + (u(6) * 4.0) as i32)),
    }
}

/// The sea rocks' blocks in the chunk at x0 z0 (whole rocks across chunks: each chunk builds its own columns of them).
fn sea_rocks(world: &Arc<World>, x0: i32, z0: i32, block: &mut dyn FnMut([i32; 3]) -> u8, out: &mut Vec<([i32; 3], &'static str)>) {
    let seed = world.seed;
    // (an iceberg's skirt under the water reaches 1.35 of its size: 12 * 1.35)
    let reach = 17;
    for j in (z0 - reach).div_euclid(ROCKS.0)..=(z0 + 15 + reach).div_euclid(ROCKS.0) {
        for i in (x0 - reach).div_euclid(ROCKS.0)..=(x0 + 15 + reach).div_euclid(ROCKS.0) {
            let Some((cx, cz, kind, a, b, turn, high)) = rock_at(world, i, j) else { continue };
            if cx + reach < x0 || cx - reach > x0 + 15 || cz + reach < z0 || cz - reach > z0 + 15 {
                continue;
            }
            let (ca, sa) = (turn.cos(), turn.sin());
            for z in (cz - reach).max(z0)..=(cz + reach).min(z0 + 15) {
                for x in (cx - reach).max(x0)..=(cx + reach).min(x0 + 15) {
                    let (dx, dz) = (f64::from(x - cx), f64::from(z - cz));
                    let (p, q) = ((dx * ca + dz * sa) / a, (dz * ca - dx * sa) / b);
                    // (ragged: its outline wobbles a block or so)
                    let wob = 0.18 * ops::fbm(seed ^ 0x57AC, f64::from(x), f64::from(z), 5.0, 2);
                    let e = (p * p + q * q).sqrt() + wob;
                    if kind == Rock::Iceberg {
                        // one solid mass from the sea's floor: over the sea's ice as well as its water (it had stood
                        // only where the water was open, in thin legs and stalks), a skirt under the water about it
                        let col = world.cached_column(x, z);
                        if e > 1.35 || col.ground >= 62.0 || col.to_sea > 0.0 || !matches!(block([x, 62, z]), 1 | 2) {
                            continue;
                        }
                    } else if e > 1.0 || block([x, 62, z]) != 1 {
                        continue;
                    }
                    let h = f64::from(high);
                    let top = 62 + match kind {
                        // (sheer sides, a ragged top)
                        Rock::Stack | Rock::Arch => (h * (1.0 - 0.5 * ((e - 0.6) / 0.4).clamp(0.0, 1.0).powi(2)) - 1.5 * unit(seed, x, z, 401)).round() as i32,
                        // (a broad base tapering to two or three peaks; under the water past its edge)
                        Rock::Iceberg if e > 1.0 => -2 - (4.0 * (e - 1.0) / 0.35) as i32,
                        Rock::Iceberg => {
                            let peaks = 0.7 + 0.6 * (0.5 + ops::fbm(seed ^ 0x1CEB, f64::from(x), f64::from(z), a.max(b) * 0.7, 2)).clamp(0.0, 1.0);
                            (h * (1.0 - e).powf(1.4) * peaks + 1.0).round() as i32
                        }
                        Rock::Skerry | Rock::Islet => (h * (1.0 - e * e) + 0.6 * unit(seed, x, z, 401)).round().max(1.0) as i32,
                    };
                    // its foot: the sea's floor under the column
                    let mut floor = 61;
                    while floor > 30 && block([x, floor, z]) != 2 {
                        floor -= 1;
                    }
                    for y in floor + 1..=top {
                        // an arch: a tunnel through its middle along the short way, a few blocks over the water
                        if kind == Rock::Arch && top >= 70 && p.abs() < 0.42 && (62..=66).contains(&y) {
                            if y > 62 {
                                out.push(([x, y, z], "minecraft:air"));
                            }
                            continue;
                        }
                        let v = unit(seed, x, y.div_euclid(2) + 7 * z, 402);
                        let name = match kind {
                            Rock::Iceberg => if e < 0.45 && y < top - 1 { "minecraft:blue_ice" } else { "minecraft:packed_ice" },
                            Rock::Skerry => if y == top && v < 0.3 { "minecraft:cobblestone" } else if v < 0.15 { "minecraft:andesite" } else { "minecraft:stone" },
                            Rock::Islet => if y == top && v < 0.4 { "minecraft:gravel" } else { "minecraft:stone" },
                            Rock::Stack | Rock::Arch => {
                                // beds across it (the coast's own), a tuft of grass on a broad stack's top
                                if y == top && e < 0.5 && a.min(b) > 2.6 && top >= 72 {
                                    "minecraft:grass_block"
                                } else if (y + (2.0 * wob) as i32).rem_euclid(5) == 0 {
                                    "minecraft:andesite"
                                } else if v < 0.12 {
                                    "minecraft:tuff"
                                } else {
                                    "minecraft:stone"
                                }
                            }
                        };
                        out.push(([x, y, z], name));
                    }
                }
            }
        }
    }
}

/// The warm seas' reef flats and the cooler seas' kelp: on a shallow warm sea's floor (a block to five deep) about
/// the islands and along the coasts, patches of coral (blocks, fans, corals) and sea pickles; in the cold and
/// temperate seas' shallows, beds of tall kelp.
fn reefs(world: &Arc<World>, x0: i32, z0: i32, block: &mut dyn FnMut([i32; 3]) -> u8, out: &mut Vec<([i32; 3], &'static str)>) {
    const CORAL: [&str; 5] = ["tube", "brain", "bubble", "fire", "horn"];
    let seed = world.seed;
    for z in z0..z0 + 16 {
        for x in x0..x0 + 16 {
            let c = world.cached_column(x, z);
            let depth = 62.0 - c.ground;
            if c.water > super::DRY || c.to_sea > 0.0 || !(1.0..16.0).contains(&depth) || block([x, 62, z]) != 1 {
                continue;
            }
            let class = ecology::class(&c);
            let (fx, fz) = (f64::from(x), f64::from(z));
            let mut floor = 61;
            while floor > 44 && block([x, floor, z]) != 2 {
                floor -= 1;
            }
            if block([x, floor, z]) != 2 || floor > 60 {
                continue;
            }
            let v = unit(seed, x, z, 500);
            if class >= 3 && depth <= 6.0 {
                // (about the islands and atolls broadly; along the mainland's warm coasts in fewer patches)
                let patch = ops::fbm(seed ^ 0x2EEF, fx, fz, 18.0, 2);
                if patch < if c.isle { -0.1 } else { 0.3 } {
                    continue;
                }
                let kind = CORAL[((ops::fbm(seed ^ 0x2EF0, fx, fz, 9.0, 1) + 1.0) * 2.5).clamp(0.0, 4.99) as usize];
                out.push(([x, floor, z], match kind {
                    "tube" => "minecraft:tube_coral_block",
                    "brain" => "minecraft:brain_coral_block",
                    "bubble" => "minecraft:bubble_coral_block",
                    "fire" => "minecraft:fire_coral_block",
                    _ => "minecraft:horn_coral_block",
                }));
                // (a coral block a block higher now and then: the reef's knobs)
                let mut top = floor;
                if v < 0.18 && floor + 1 < 61 {
                    top += 1;
                    out.push(([x, top, z], "minecraft:brain_coral_block"));
                }
                if top + 1 < 62 {
                    let w = unit(seed, x, z, 501);
                    let grow = if w < 0.12 {
                        Some("minecraft:sea_pickle[pickles=3,waterlogged=true]")
                    } else if w < 0.4 {
                        Some(match kind {
                            "tube" => "minecraft:tube_coral[waterlogged=true]",
                            "brain" => "minecraft:brain_coral_fan[waterlogged=true]",
                            "bubble" => "minecraft:bubble_coral[waterlogged=true]",
                            "fire" => "minecraft:fire_coral_fan[waterlogged=true]",
                            _ => "minecraft:horn_coral[waterlogged=true]",
                        })
                    } else {
                        None
                    };
                    if let Some(g) = grow {
                        out.push(([x, top + 1, z], g));
                    }
                }
            } else if (1..=2).contains(&class) && depth >= 2.5 {
                // kelp: beds over tens of blocks in the shallows and out, each plant up to a block or two under the
                // water's surface
                if ops::fbm(seed ^ 0x2EF1, fx, fz, 26.0, 2) < -0.1 || v > 0.6 {
                    continue;
                }
                let top = (60 - (unit(seed, x, z, 502) * 4.0) as i32).min(60);
                if top <= floor + 1 {
                    continue;
                }
                for y in floor + 1..top {
                    out.push(([x, y, z], "minecraft:kelp_plant"));
                }
                out.push(([x, top, z], "minecraft:kelp[age=25]"));
            }
        }
    }
}

/// Tufts of dry grass on the dunes behind a sand beach (cold to warm), in patches.
fn dune_grass(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    ground: &mut dyn FnMut(i32, i32) -> Option<i32>,
    block: &mut dyn FnMut([i32; 3]) -> u8,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    let seed = world.seed;
    for z in z0..z0 + 16 {
        for x in x0..x0 + 16 {
            let c = world.cached_column(x, z);
            if c.water > super::DRY || c.isle || c.to_sea > 40.0 || !(63.0..76.0).contains(&c.ground) {
                continue;
            }
            let class = ecology::class(&c);
            if !(1..=3).contains(&class) || ecology::arid(&c) {
                continue;
            }
            let patch = ops::fbm(seed ^ 0xD0E5, f64::from(x), f64::from(z), 12.0, 2);
            let v = unit(seed, x, z, 600);
            if patch < -0.05 || v > 0.4 {
                continue;
            }
            if surface::land_cover(world, x, z) != 4.0 || surface::touches_sea(world, x, z) {
                continue;
            }
            let Some(t) = ground(x, z) else { continue };
            if block([x, t + 1, z]) != 0 || block([x, t + 2, z]) != 0 {
                continue;
            }
            out.push(([x, t + 1, z], if v < 0.12 { "minecraft:tall_dry_grass" } else { "minecraft:short_dry_grass" }));
        }
    }
}

/// Clears the trees off a rocky shore's low ground (a shelf's rock, shingle or cobbles, or a stony shore's, under
/// y 66; after playtest 40): a vanilla tree feature, which ecology's rule doesn't see, had stood on the rock pools'
/// shelf. Every log and leaf up to 16 over the ground goes, so a crown overhanging the shelf from the bank is
/// trimmed back to its edge (ecology's rule keeps trees 3 from it). Sand is left to that rule, for its palms. A block
/// is `3` here for wood.
fn clear_shelf_wood(world: &Arc<World>, x0: i32, z0: i32, block: &mut dyn FnMut([i32; 3]) -> u8, out: &mut Vec<([i32; 3], &'static str)>) {
    for z in z0..z0 + 16 {
        for x in x0..x0 + 16 {
            let c = world.cached_column(x, z);
            if c.ground >= 66.0 || c.ground < 61.0 || c.water > super::DRY || c.to_sea > 40.0 {
                continue;
            }
            let cover = super::surface::land_cover(world, x, z);
            let shelf = [3.0, 7.0, super::surface::COBBLESTONE, super::surface::MOSSY_COBBLESTONE].contains(&cover)
                || (cover != 4.0 && cover != 15.0 && ecology::surface(world, x, z, &c) == Some(ecology::B::StonyShore as usize));
            if !shelf {
                continue;
            }
            let g = c.ground.round() as i32;
            for y in g - 1..=g + 16 {
                if block([x, y, z]) == 3 {
                    out.push(([x, y, z], "minecraft:air"));
                }
            }
        }
    }
}

/// Clears the frozen seas of the game's own ice spires (its frozen-ocean surface pass, from vanilla's iceberg noise):
/// over Ranges' shallower sea they had stood as floating blocks, thin stalks and arches over the water (after
/// playtest 40). Every block over the water in a frozen sea's column goes (no land, island or rock of Ranges' stands
/// there: its own bergs are built after, `sea_rocks`); the ice the pass laid under the water stays.
fn clear_spires(world: &Arc<World>, x0: i32, z0: i32, block: &mut dyn FnMut([i32; 3]) -> u8, out: &mut Vec<([i32; 3], &'static str)>) {
    for z in z0..z0 + 16 {
        for x in x0..x0 + 16 {
            let c = world.cached_column(x, z);
            if c.ground >= 62.0 || c.to_sea > 0.0 || c.isle || c.water > super::DRY || ecology::class(&c) > 0 {
                continue;
            }
            for y in 63..=130 {
                if block([x, y, z]) != 0 {
                    out.push(([x, y, z], "minecraft:air"));
                }
            }
        }
    }
}

/// The shores' blocks in the chunk at x0 z0. `ground`: a column's top solid block; `block`: 0 air, 1 water, 2
/// anything else.
pub fn build(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    ground: &mut dyn FnMut(i32, i32) -> Option<i32>,
    block: &mut dyn FnMut([i32; 3]) -> u8,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    let mid = world.cached_column(x0 + 8, z0 + 8);
    // (nothing far from the sea: a chunk's columns all lie within 12 of its middle's distance)
    if mid.to_sea > 40.0 {
        return;
    }
    clear_shelf_wood(world, x0, z0, block, out);
    rock_pools(world, x0, z0, block, out);
    dune_grass(world, x0, z0, ground, block, out);
    clear_spires(world, x0, z0, block, out);
    sea_rocks(world, x0, z0, block, out);
    reefs(world, x0, z0, block, out);
    let inside = |p: [i32; 3]| (x0..x0 + 16).contains(&p[0]) && (z0..z0 + 16).contains(&p[2]);
    let class = ecology::class(&mid);
    if class >= 2 {
        let pad = PALM.3;
        for j in (z0 - pad).div_euclid(PALM.0)..=(z0 + 15 + pad).div_euclid(PALM.0) {
            for i in (x0 - pad).div_euclid(PALM.0)..=(x0 + 15 + pad).div_euclid(PALM.0) {
                let fx = i * PALM.0 + (unit(world.seed, i, j, 1) * PALM.0 as f64) as i32;
                let fz = j * PALM.0 + (unit(world.seed, i, j, 2) * PALM.0 as f64) as i32;
                if fx < x0 - pad || fx > x0 + 15 + pad || fz < z0 - pad || fz > z0 + 15 + pad {
                    continue;
                }
                let Some(v) = palm(world, fx, fz) else { continue };
                for (p, name) in v {
                    if inside(p) && block(p) == 0 {
                        out.push((p, name));
                    }
                }
            }
        }
    }
    if class <= 1 {
        for z in z0..z0 + 16 {
            for x in x0..x0 + 16 {
                if iced(world, x, z) && block([x, 62, z]) == 1 {
                    out.push(([x, 62, z], "minecraft:ice"));
                }
            }
        }
    }
}
