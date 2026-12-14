//! The deep lush regions' pools (docs/caves.md 11): deep round pools sunk in the caves' floors, with clay beds, for
//! the lush caves' own water mobs. The engine's rules (fdc87ae mobs/spawn_rules.rs `check_spawn_rules`):
//! - an axolotl spawns in water with clay under it (`axolotls_spawnable_on`) and no conductor over it;
//! - a glow squid in a water block at y 30 or under, with a raw brightness of 0: no block light at all.
//!
//! The regions' caves are lit by their glow berries and their vaults' glowstone, so only deep water is dark: light
//! falls by one a block, through water as through air, so a pool five to ten deep has dark water at its bottom
//! wherever its top is lit no more than its depth. The bed is clay, for the axolotls; its walls are left as the rock they are.
//!
//! A pool keeps its water in: every block round it and under it, to its brim, is rock; it is wholly inside its chunk
//! (two blocks from the sides at the least), so its water never meets a chunk the fill can't see; and none is near a
//! structure (the guard). The water is set as worldgen sets it: no fluid ticks.

use super::super::Cell;
use super::region::{Pen, Region, Style};
use super::hash3;

/// The pools' radius (to the brim's inner edge) and depth, at most.
const MAX_R: i32 = 4;
const MAX_DEPTH: i32 = 10;

/// Whether a cell holds water in: a rock or an ore, not a structure's.
fn holds(pen: &Pen, q: [i32; 3]) -> bool {
    matches!(pen.vol.at(q[0], q[1], q[2]), Cell::Solid | Cell::Ore) && !pen.vol.guard_at(q)
}

/// The pools of a chunk of a deep lush region: run before its surfaces are dressed (the dressing paints the floor
/// round them). `surfaces` are (local x y z, the way to the air).
pub(super) fn pools(
    pen: &mut Pen,
    regions: &[std::sync::Arc<Region>],
    seed: u64,
    surfaces: &[([i32; 3], [i32; 3])],
    strength: &dyn Fn(i32, i32, i32) -> Option<(usize, f64)>,
) -> usize {
    let (x0, z0) = (pen.chunk.x0, pen.chunk.z0);
    let floors: Vec<[i32; 3]> = surfaces
        .iter()
        .filter(|&&(p, d)| d == [0, 1, 0] && strength(p[0], p[1], p[2]).is_some_and(|(k, w)| regions[k].style == Style::Lush && w > 0.4))
        .map(|&(p, _)| p)
        .collect();
    if floors.is_empty() {
        return 0;
    }
    let roll = |salt: i32| hash3(seed, x0, salt, z0, 0xE000);
    // a pool in most chunks, now and then two
    let want = usize::from(roll(1) < 0.7) + usize::from(roll(2) < 0.25);
    let mut order: Vec<usize> = (0..floors.len()).collect();
    order.sort_by(|&a, &b| {
        let h = |i: usize| hash3(seed, x0 + floors[i][0], floors[i][1], z0 + floors[i][2], 0xE001);
        h(a).total_cmp(&h(b))
    });
    let mut made = 0;
    for &i in &order {
        if made >= want {
            break;
        }
        let p = floors[i];
        let (wx, wz) = (x0 + p[0], z0 + p[2]);
        let depth = (7 + (hash3(seed, wx, p[1], wz, 0xE003) * 4.0) as i32).min(MAX_DEPTH);
        // the biggest and deepest that fits there (5 deep at the least)
        if (5..=depth).rev().any(|d| (2..=MAX_R).rev().any(|r| pool(pen, p, r, d))) {
            made += 1;
        }
    }
    made
}

/// A pool of radius r and depth `depth` whose top water level is the floor block at local p's y. A dip in the floor
/// inside it (air at the top level over rock) fills with water too; where the floor round it falls a block, a lip of
/// clay is built up on the rock, so the water stays in.
fn pool(pen: &mut Pen, p: [i32; 3], r: i32, depth: i32) -> bool {
    let [px, yf, pz] = p;
    // wholly inside the chunk, its rim too, two blocks from the sides
    if px - r - 1 < 2 || px + r + 1 > 13 || pz - r - 1 < 2 || pz + r + 1 > 13 || r > MAX_R {
        return false;
    }
    let inside = |u: i32, v: i32| u * u + v * v <= r * r;
    let rim = |u: i32, v: i32| !inside(u, v) && u * u + v * v <= (r + 1) * (r + 1) + 1;
    let (mut cells, mut open) = (0, 0);
    let mut lip: Vec<[i32; 3]> = Vec::new();
    for v in -r - 1..=r + 1 {
        for u in -r - 1..=r + 1 {
            let (x, z) = (px + u, pz + v);
            if inside(u, v) {
                cells += 1;
                // the top: rock, or a dip (air over rock); rock from under it to under the bed
                let top = holds(pen, [x, yf, z]) || pen.vol.free(x, yf, z) && holds(pen, [x, yf - 1, z]);
                if !top || !(yf - depth..yf).all(|y| holds(pen, [x, y, z])) {
                    return false;
                }
                if pen.vol.air(x, yf + 1, z) {
                    open += 1;
                }
            } else if rim(u, v) {
                // rock all round under the top; at the top rock, or a lip to build on rock
                if !(yf - depth..yf).all(|y| holds(pen, [x, y, z])) {
                    return false;
                }
                if !holds(pen, [x, yf, z]) {
                    if !pen.vol.free(x, yf, z) {
                        return false;
                    }
                    lip.push([x, yf, z]);
                }
            }
        }
    }
    // a pool to see: half its top open to the cave at least, and not all lip
    if open * 2 < cells || lip.len() * 3 > cells {
        return false;
    }
    for q in lip {
        pen.put(q[0], q[1], q[2], "minecraft:clay", Cell::Solid);
    }
    for v in -r..=r {
        for u in -r..=r {
            if !inside(u, v) {
                continue;
            }
            let (x, z) = (px + u, pz + v);
            pen.put(x, yf - depth, z, "minecraft:clay", Cell::Solid);
            for y in yf - depth + 1..=yf {
                pen.put(x, y, z, "minecraft:water", Cell::Water);
            }
        }
    }
    true
}

/// An ancient plant for a moss floor of a deep lush region, by the floor's hash h (sparse: about one floor in sixty):
/// a torchflower, or a pitcher plant (two blocks tall: its lower half, the upper set over it).
pub(super) fn ancient(h: f64) -> Option<&'static str> {
    if (0.47..0.482).contains(&h) {
        Some("minecraft:torchflower")
    } else if (0.482..0.488).contains(&h) {
        Some("minecraft:pitcher_plant[half=lower]")
    } else {
        None
    }
}
