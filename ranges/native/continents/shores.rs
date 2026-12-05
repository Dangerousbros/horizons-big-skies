//! The shores' detail (the coasts pass), built with the rest of the small-scale detail (detail.rs):
//!
//! - palms: on the warm seas' beaches (the mainland's and the islands', isles.rs), in groves with gaps between, palm
//!   trees of vanilla's jungle wood: a trunk curving out over the sand toward the water, a crown of fronds drooping
//!   from its top; short and tall, straight and leaning;
//! - shore ice: in the cold seas (where vanilla's sea, not frozen over, stays open water), the shallows along the
//!   shore iced over a few blocks out, raggedly, and the narrow inlets frozen across.
use super::{World, ecology, ops, smooth, surface};
use std::sync::Arc;

/// Palms: the cell (blocks) each may stand in, the share of cells with one where the grove noise is full, the grove
/// noise's period (blocks), and the reach of a palm (blocks from its foot: lean and fronds) a chunk looks out for.
const PALM: (i32, f64, f64, i32) = (6, 0.55, 70.0, 8);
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
    // its size: a short one (5-6 tall) to a tall one (8-10, its fronds longer)
    let h = 5 + (r(0) * 6.0) as i32;
    let frond = 3 + i32::from(r(1) < 0.45 && h >= 8);
    // its lean: down the beach (toward the water) mostly, a block to three over its height, or straight up
    let a = c.aspect as f64 + (r(2) - 0.5) * 1.6;
    let lean = if r(3) < 0.2 { 0.0 } else { 1.0 + 2.2 * r(4) * (f64::from(h) / 10.0).min(1.0) };
    let mut v = Vec::new();
    let mut prev = (0, 0);
    let mut top = [x, y0, z];
    for k in 0..h {
        let f = (f64::from(k) / f64::from(h - 1)).powi(2);
        let off = ((lean * f * a.cos()).round() as i32, (lean * f * a.sin()).round() as i32);
        // (where the trunk steps over, a log at the step too, so it stays joined)
        if off != prev {
            if off.0 != prev.0 && off.1 != prev.1 {
                v.push(([x + off.0, y0 + k, z + prev.1], LOG));
            }
            v.push(([x + prev.0, y0 + k, z + prev.1], LOG));
        }
        top = [x + off.0, y0 + k, z + off.1];
        v.push((top, LOG));
        prev = off;
    }
    // the crown: a tuft on top, fronds out from it every way (one or two missing), rising a block, then drooping
    let [tx, ty, tz] = top;
    v.push(([tx, ty + 1, tz], LEAVES));
    let gone = [(r(5) * 8.0) as usize, if r(6) < 0.5 { (r(7) * 8.0) as usize } else { 9 }];
    let dirs = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    for (n, &(dx, dz)) in dirs.iter().enumerate() {
        if gone.contains(&n) {
            continue;
        }
        let len = if dx != 0 && dz != 0 { frond - 1 } else { frond };
        for k in 1..=len {
            // (up a block near the top, level, then down at the tip; a long frond's tip hangs a block lower again)
            let dy = if k <= (len + 1) / 2 { 1 } else if k < len { 0 } else { -1 + i32::from(len <= 2) };
            v.push(([tx + dx * k, ty + dy, tz + dz * k], LEAVES));
            if k == len && len >= 3 {
                v.push(([tx + dx * k, ty + dy - 1, tz + dz * k], LEAVES));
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
