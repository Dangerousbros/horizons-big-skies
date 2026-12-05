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
const PALM: (i32, f64, f64, i32) = (10, 0.45, 70.0, 10);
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
    let grove = smooth(-0.15, 0.3, ops::fbm(seed ^ 0x9A1C, f64::from(x), f64::from(z), PALM.2, 2));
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

/// Whether a sea column is iced over at its top: a cold sea's (not the frozen, which vanilla freezes), its shallows
/// along the shore, raggedly, or an inlet narrow enough to freeze across.
fn iced(world: &Arc<World>, x: i32, z: i32) -> bool {
    let c = world.cached_column(x, z);
    if c.ground >= 62.0 || c.water > super::DRY || c.to_sea > 0.0 || ecology::class(&c) > 1 {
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

/// The shores' blocks in the chunk at x0 z0. `block`: 0 air, 1 water, 2 anything else.
pub fn build(world: &Arc<World>, x0: i32, z0: i32, block: &mut dyn FnMut([i32; 3]) -> u8, out: &mut Vec<([i32; 3], &'static str)>) {
    let mid = world.cached_column(x0 + 8, z0 + 8);
    // (nothing far from the sea: a chunk's columns all lie within 12 of its middle's distance)
    if mid.to_sea > 40.0 {
        return;
    }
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
