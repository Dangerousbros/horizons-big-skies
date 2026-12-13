//! Springs and underground falls (docs/caves-upper.md 3.5), both built at decoration, on the chunk's finished blocks
//! (terrain.rs `fill_proto` makes the ground up beside the water after the caves, which would close a mouth cut
//! before it).
//!
//! - A **resurgence spring**: in a valley side over a stream, a short channel runs into the bank 2 blocks over the
//!   stream's water, full of still water, and pours out over a lip into the stream. Where it can be is the map's
//!   (`site`), so Wilds hears it from the map (`sense`); the blocks then decide whether it is built.
//! - An **underground fall**: in a cave (vanilla's or the tier's), water spouts from a notch in the wall 2 to 4 blocks
//!   over the floor and falls into a pit in the floor.
//!
//! Each step is FALL_MOST (4) blocks or less. The water is written as it would settle, so nothing is scheduled: the
//! sources stand in rock on rock (a channel or notch open only to air over it or its lip, a pit open only upward); the
//! lip is flowing water (level 1) beside its source with water under it, and the falling water under a lip stands on
//! water, so none of it spreads (FlowingFluid: water over water is a hole, and flows only down).

use super::super::super::World;
use super::super::{Cell, Sense};
use super::table::{self, FALL_MOST};
use std::sync::Arc;

/// How far a spring's channel runs into the bank (blocks).
const CHANNEL: i32 = 3;
/// How much of the chunks with room hold a spring, and a fall.
const SPRING_SHARE: f64 = 1.0;
const FALL_SHARE: f64 = 0.35;
/// A fall's cover: the ground at least this far over its lip.
const FALL_COVER: i32 = 10;

const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// A spring's place: the stream's column, the way into the bank, its water's top and the channel's level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub stream: [i32; 2],
    pub dir: (i32, i32),
    pub water: i32,
    pub level: i32,
}

impl Spring {
    fn channel(&self) -> impl Iterator<Item = [i32; 2]> + '_ {
        (1..=CHANNEL).map(|m| [self.stream[0] + self.dir.0 * m, self.stream[1] + self.dir.1 * m])
    }
}

/// The chunk at x0 z0's spring by the map alone, if it has room for one (at most one a chunk): a stream's column whose
/// bank rises at least 3 over the channel for its whole length, all in the chunk.
pub fn site(world: &Arc<World>, x0: i32, z0: i32) -> Option<Spring> {
    let seed = world.seed;
    if super::unit(seed, i64::from(x0 >> 4), i64::from(z0 >> 4), 0x5B12) >= SPRING_SHARE {
        return None;
    }
    // (begun at a place of the chunk's own, so the springs don't all sit at a chunk's corner)
    let s0 = (super::unit(seed, i64::from(x0 >> 4), i64::from(z0 >> 4), 0x5B13) * 256.0) as i32;
    for k in 0..256 {
        let i = (s0 + k) % 256;
        let (x, z) = (x0 + i % 16, z0 + i / 16);
        let c = world.cached_column(x, z);
        // a stream's water (not the sea's), well over the tier line
        if !(c.water > super::super::super::DRY && c.water > c.bottom && c.water >= c.ground + 0.5) {
            continue;
        }
        let Some(water) = table::water_top(&c) else { continue };
        let level = water + 2;
        if level < 16 {
            continue;
        }
        for dir in DIRS {
            let s = Spring { stream: [x, z], dir, water, level };
            if s.channel().all(|[bx, bz]| {
                bx >= x0 && bx < x0 + 16 && bz >= z0 && bz < z0 + 16 && {
                    let b = world.cached_column(bx, bz);
                    b.ground > b.water && f64::from(b.ground) >= f64::from(level) + 3.0
                }
            }) {
                return Some(s);
            }
        }
    }
    None
}

/// Whether the blocks let the spring stand: the stream's water under an open column, rock about the channel.
fn holds(s: &Spring, look: &mut dyn FnMut([i32; 3]) -> Cell) -> bool {
    let rock = |c: Cell| matches!(c, Cell::Solid | Cell::Ore);
    let [x, z] = s.stream;
    if look([x, s.water, z]) != Cell::Water || !(s.water + 1..=s.level + 1).all(|y| look([x, y, z]) == Cell::Air) {
        return false;
    }
    let (px, pz) = (s.dir.1, s.dir.0);
    let channel: Vec<[i32; 2]> = s.channel().collect();
    let back = [x + s.dir.0 * (CHANNEL + 1), z + s.dir.1 * (CHANNEL + 1)];
    rock(look([back[0], s.level, back[1]]))
        && channel.iter().all(|&[bx, bz]| {
            rock(look([bx, s.level - 1, bz]))
                && rock(look([bx, s.level + 2, bz]))
                && [(px, pz), (-px, -pz)].iter().all(|&(sx, sz)| rock(look([bx + sx, s.level, bz + sz])))
        })
}

/// An underground fall in the chunk at x0 z0, from its blocks: (the cave's column, the way to the wall, the floor's
/// height, the lip's height).
pub fn fall(world: &Arc<World>, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell) -> Option<([i32; 2], (i32, i32), i32, i32)> {
    let seed = world.seed;
    if super::unit(seed, i64::from(x0 >> 4), i64::from(z0 >> 4), 0xFA11) >= FALL_SHARE {
        return None;
    }
    let rock = |c: Cell| matches!(c, Cell::Solid | Cell::Ore);
    let s0 = (super::unit(seed, i64::from(x0 >> 4), i64::from(z0 >> 4), 0xFA12) * 196.0) as i32;
    for k in 0..196 {
        // (a column 1 or more in from the chunk's edge, so the pit's and notch's sides are in it)
        let i = (s0 + k) % 196;
        let (x, z) = (x0 + 1 + i % 14, z0 + 1 + i / 14);
        let ground = world.cached_column(x, z).ground.floor() as i32;
        let drop = 2 + (super::hash(seed, x, 11, z) * f64::from(FALL_MOST - 1)) as i32;
        // a cave's floor, from the tier line up to under its cover
        let mut y = 9;
        while y + drop + 1 + FALL_COVER <= ground {
            let floor = y;
            let lip = floor + drop - 1;
            y += 1;
            if !(rock(look([x, floor - 1, z])) && (floor..=lip + 1).all(|h| look([x, h, z]) == Cell::Air)) {
                continue;
            }
            // the pit: rock round it and under it
            if !(rock(look([x, floor - 2, z])) && DIRS.iter().all(|&(ox, oz)| rock(look([x + ox, floor - 1, z + oz])))) {
                continue;
            }
            for dir in DIRS {
                let (wx, wz) = (x + dir.0, z + dir.1);
                // the notch: rock under, over and either side of it and behind it
                let (px, pz) = (dir.1, dir.0);
                if (floor..=lip).all(|h| rock(look([wx, h, wz])))
                    && rock(look([wx, lip + 1, wz]))
                    && rock(look([wx + dir.0, lip, wz + dir.1]))
                    && rock(look([wx + px, lip, wz + pz]))
                    && rock(look([wx - px, lip, wz - pz]))
                {
                    return Some(([x, z], dir, floor, lip));
                }
            }
        }
    }
    None
}

/// The chunk's spring and fall, as blocks to set.
pub fn decorate(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    look: &mut dyn FnMut([i32; 3]) -> Cell,
    plan: &mut Vec<([i32; 3], &'static str)>,
) {
    if let Some(s) = site(world, x0, z0)
        && holds(&s, look)
    {
        for [bx, bz] in s.channel() {
            plan.push(([bx, s.level, bz], "minecraft:water"));
            plan.push(([bx, s.level + 1, bz], "minecraft:air"));
        }
        for y in s.water + 1..s.level {
            plan.push(([s.stream[0], y, s.stream[1]], "minecraft:water[level=8]"));
        }
        plan.push(([s.stream[0], s.level, s.stream[1]], "minecraft:water[level=1]"));
    }
    if let Some(([x, z], dir, floor, lip)) = fall(world, x0, z0, look) {
        plan.push(([x, floor - 1, z], "minecraft:water"));
        for y in floor..lip {
            plan.push(([x, y, z], "minecraft:water[level=8]"));
        }
        plan.push(([x, lip, z], "minecraft:water[level=1]"));
        plan.push(([x + dir.0, lip, z + dir.1], "minecraft:water"));
    }
}

/// The springs within `r` of x z, for Wilds: each one's lip (x y z) and drop.
pub fn sense(world: &Arc<World>, x: i32, z: i32, r: i32, sense: &mut Sense) {
    for cz in ((z - r) >> 4)..=((z + r) >> 4) {
        for cx in ((x - r) >> 4)..=((x + r) >> 4) {
            if let Some(s) = site(world, cx * 16, cz * 16) {
                sense.falls.push(([s.stream[0] as f32 + 0.5, s.level as f32, s.stream[1] as f32 + 0.5], (s.level - s.water) as f32));
            }
        }
    }
}
