//! Resurgence springs (docs/caves-upper.md 3.5): where a cave lake of the water table stands a little over a stream
//! in a valley side, a small mouth opens in the bank and its water pours over into the stream.
//!
//! Built at decoration, once the streams' banks are finished (terrain.rs `fill_proto` makes the ground up beside the
//! water after the caves, which would close a mouth cut before it). The water is written as it would settle, so
//! nothing is scheduled: the channel's sources lie in rock on a rock bed; the lip over the stream is flowing water
//! (level 1) with water under it, and the falling water under the lip stands on the stream's own, so neither spreads.

use super::super::super::World;
use super::super::Cell;
use super::table::{self, FALL_MOST};
use std::sync::Arc;

/// How wide a bank a spring's channel may cross (blocks).
const BANK: i32 = 3;

/// A spring found in a chunk: the lake's column, the bank's columns, the stream's column, the lake's level and the
/// stream's top.
pub struct Spring {
    pub lake: [i32; 2],
    pub bank: Vec<[i32; 2]>,
    pub stream: [i32; 2],
    pub level: i32,
    pub water: i32,
}

/// The first spring in the chunk at x0 z0 (at most one a chunk), on its finished blocks.
pub fn find(world: &Arc<World>, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell) -> Option<Spring> {
    let rock = |c: Cell| matches!(c, Cell::Solid | Cell::Ore);
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx, z0 + dz);
            let c = world.cached_column(x, z);
            // a stream's water (not the sea's)
            if !(c.water > super::super::super::DRY && c.water > c.bottom) {
                continue;
            }
            let Some(water) = table::water_top(&c) else { continue };
            if look([x, water, z]) != Cell::Water {
                continue;
            }
            for (ox, oz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                for m in 1..=BANK {
                    let bank: Vec<[i32; 2]> = (1..=m).map(|i| [x + ox * i, z + oz * i]).collect();
                    // (the channel and the lip in this chunk; the lake may lie in the next)
                    if bank.iter().any(|b| b[0] < x0 || b[0] >= x0 + 16 || b[1] < z0 || b[1] >= z0 + 16) {
                        break;
                    }
                    let lake = [x + ox * (m + 1), z + oz * (m + 1)];
                    let Some(level) = table::lake_level(world, lake[0], lake[1]) else { break };
                    if level - water < 1 || level - water > FALL_MOST {
                        break;
                    }
                    // the lake: still water at the level, air over it
                    if look([lake[0], level, lake[1]]) != Cell::Water || look([lake[0], level + 1, lake[1]]) != Cell::Air {
                        continue;
                    }
                    // the stream's column open from over its water up past the mouth
                    if !(water + 1..=level + 1).all(|y| look([x, y, z]) == Cell::Air) {
                        break;
                    }
                    // the bank: rock at the level, under it and over the mouth, and rock (or water) either side of the
                    // channel, so its water stands
                    let (px, pz) = (oz, ox);
                    let holds = bank.iter().all(|b| {
                        rock(look([b[0], level, b[1]]))
                            && rock(look([b[0], level - 1, b[1]]))
                            && rock(look([b[0], level + 2, b[1]]))
                            && matches!(look([b[0], level + 1, b[1]]), Cell::Solid | Cell::Ore | Cell::Air)
                            && [(px, pz), (-px, -pz)].iter().all(|&(sx, sz)| {
                                matches!(look([b[0] + sx, level, b[1] + sz]), Cell::Solid | Cell::Ore | Cell::Water)
                            })
                            && f64::from(world.cached_column(b[0], b[1]).ground) >= f64::from(level) + 3.0
                    });
                    if holds {
                        return Some(Spring { lake, bank, stream: [x, z], level, water });
                    }
                }
            }
        }
    }
    None
}

/// The spring's blocks in the chunk at x0 z0.
pub fn decorate(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    look: &mut dyn FnMut([i32; 3]) -> Cell,
    plan: &mut Vec<([i32; 3], &'static str)>,
) {
    let Some(s) = find(world, x0, z0, look) else { return };
    for b in &s.bank {
        plan.push(([b[0], s.level, b[1]], "minecraft:water"));
        plan.push(([b[0], s.level + 1, b[1]], "minecraft:air"));
    }
    for y in s.water + 1..s.level {
        plan.push(([s.stream[0], y, s.stream[1]], "minecraft:water[level=8]"));
    }
    plan.push(([s.stream[0], s.level, s.stream[1]], "minecraft:water[level=1]"));
}
