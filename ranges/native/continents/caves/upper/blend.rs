//! Where the tier's caves meet vanilla's (docs/caves-upper.md 3.9): no sudden change of rock at the join.
//! - At the fill (`round`): after the tier's cuts, a fin of rock left between its cave and vanilla's (a block open on
//!   four of its six sides or more) is cut away, so the join is widened and rounded, not a thin wall or a flat cut.
//! - At decoration (`decorate`): the rock faces of any cave within FADE blocks past a lava tube's wall take the
//!   tube's palette (basalt, smooth basalt, blackstone), and within FADE past an ice cavern's the cavern's ice; less
//!   and less of them the further out, in broad patches (smooth noise), so the palette fades into vanilla's stone.

use super::super::super::{World, ops};
use super::super::{Cell, Chunk};
use super::{Mat, cavern, hash, tubes};
use std::sync::Arc;

/// How far past the tier's wall its palette fades out (blocks).
pub const FADE: f64 = 14.0;

/// Cuts the fins of rock at the joins in the chunk's columns that hold the tier's cuts (from `lo` to `hi`, each
/// column's), under the ground's cover.
pub fn round(
    chunk: &mut Chunk,
    cuts: &[(i32, i32, i32, i32)],
    wet: &std::collections::HashSet<(i32, i32)>,
    ground: impl Fn(i32, i32) -> i32,
) {
    let inside = |x: i32, z: i32| x >= chunk.x0 && x < chunk.x0 + 16 && z >= chunk.z0 && z < chunk.z0 + 16;
    let mut fins = Vec::new();
    for &(x, z, lo, hi) in cuts {
        if [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dz)| wet.contains(&(x + dx, z + dz))) {
            continue;
        }
        let top = ground(x, z) - super::COVER as i32 / 2;
        for y in (lo - 3).max(chunk.min_y + 1)..(hi + 3).min(top) {
            if (chunk.look)([x, y, z]) != Cell::Solid {
                continue;
            }
            let mut open = 0;
            let mut wet = false;
            for q in [[x + 1, y, z], [x - 1, y, z], [x, y + 1, z], [x, y - 1, z], [x, y, z + 1], [x, y, z - 1]] {
                if !inside(q[0], q[2]) {
                    continue;
                }
                match (chunk.look)(q) {
                    Cell::Air => open += 1,
                    Cell::Water | Cell::Lava => wet = true,
                    _ => {}
                }
            }
            if open >= 4 && !wet && !chunk.in_structure([x, y, z]) {
                fins.push([x, y, z]);
            }
        }
    }
    for p in fins {
        (chunk.set)(p, "minecraft:air");
    }
}

/// The palette's fade on the cave faces of the chunk at x0 z0.
pub fn decorate(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    look: &mut dyn FnMut([i32; 3]) -> Cell,
    plan: &mut Vec<([i32; 3], &'static str)>,
) {
    let seed = world.seed();
    let tn = tubes::near(world, x0, z0);
    let cn = cavern::near(world, x0, z0);
    if tn.tubes.is_empty() && cn.caverns.is_empty() {
        return;
    }
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx, z0 + dz);
            // (the nearer of a tube and a cavern: its palette, how far out, and the heights it reaches)
            let mut near: Option<(Mat, f64, f64, f64)> = None;
            if let Some((out, yc, b)) = tubes::beyond(&tn, x, z)
                && out > 0.5
                && out < FADE
            {
                near = Some((Mat::TubeWall, out, yc - b - 5.0, yc + b + 6.0));
            }
            if let Some((out, floor, h)) = cavern::beyond(&cn, x, z)
                && out > 2.0
                && out < FADE + 2.0
                && near.is_none_or(|n| out - 2.0 < n.1)
            {
                near = Some((Mat::IceWall, out - 2.0, floor - 6.0, floor + h + 4.0));
            }
            let Some((mat, out, lo, hi)) = near else { continue };
            let share = 1.0 - out / FADE;
            for y in lo as i32..hi as i32 {
                if look([x, y, z]) != Cell::Solid {
                    continue;
                }
                let face = [[x + 1, y, z], [x - 1, y, z], [x, y + 1, z], [x, y - 1, z], [x, y, z + 1], [x, y, z - 1]]
                    .iter()
                    .any(|&q| q[0] >> 4 == x0 >> 4 && q[2] >> 4 == z0 >> 4 && look(q) == Cell::Air);
                if !face {
                    continue;
                }
                // broad patches: smooth noise against the share, a little grain at the edge
                let (fx, fy, fz) = (f64::from(x), f64::from(y), f64::from(z));
                let n = 0.5 + 0.5 * ops::perlin(seed ^ 0xB1E0, fx / 6.0 + fy / 9.0, fz / 6.0 - fy / 11.0);
                if n + 0.08 * (hash(seed ^ 0xB1E1, x, y, z) - 0.5) < share {
                    plan.push(([x, y, z], mat.block(seed, x, y, z)));
                }
            }
        }
    }
}
