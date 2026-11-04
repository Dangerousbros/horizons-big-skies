//! Waterfalls round the player, found in the world's own blocks: water falling ten blocks or more through open air
//! into a pool at least two deep. Vanilla's falls (a spring on a cliff, water poured over an edge) and a generator's
//! alike. The shader draws mist and a spray rainbow over each pool; the mod adds spray, mist and bubbles as particles.
//!
//! The world round the player is read in tiles of 32 x 32 columns, one a tick, nearest first, from the ocean floor
//! heightmap (which looks through water) up: a fall's column is water from the pool's bed up to its lip.

use horizon_mod_sdk::world;
use std::collections::HashMap;

pub const TAG: u32 = 0x5_FA11;
const TILE: i32 = 32;
/// Tiles each way from the player's: 9 x 9, about 144 blocks round.
const REACH: i32 = 4;
/// Blocks read in each column: from 2 under its height (the pool's bed) to 62 over.
const BELOW: u32 = 2;
const ABOVE: u32 = 62;
/// The least drop that makes a waterfall, blocks.
pub const MIN_DROP: i32 = 10;
/// Falls handed to the shader, the nearest.
pub const MAX: usize = 8;
/// Words a fall takes in the shader's data, after a count and three spare words.
pub const FALL_WORDS: usize = 8;
pub const WORDS: usize = 4 + MAX * FALL_WORDS;

#[derive(Clone, Copy, Debug)]
pub struct Fall {
    /// The plunge point: the middle of the falling water, on the pool's surface (the top of its blocks).
    pub x: f32,
    pub z: f32,
    pub pool: f32,
    /// Blocks from the lip to the pool (at least, where the lip is higher than the tile was read).
    pub drop: f32,
    /// Falling columns.
    pub width: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum B {
    Water,
    Air,
    Solid,
}

#[derive(Default)]
pub struct Falls {
    tiles: HashMap<(i32, i32), Vec<Fall>>,
    /// The tile asked for, and the tick.
    asked: Option<((i32, i32), u64)>,
    next: usize,
    order: Vec<(i32, i32)>,
    /// The nearest falls, as the shader has them.
    pub near: Vec<Fall>,
}

impl Falls {
    /// One step a tick: takes in an answer, asks for the next tile, and keeps the nearest falls current.
    pub fn step(&mut self, answers: &[world::ColumnBlocks], player: (f64, f64, f64), tick: u64) -> bool {
        if self.order.is_empty() {
            let mut o: Vec<(i32, i32)> = (-REACH..=REACH).flat_map(|j| (-REACH..=REACH).map(move |i| (i, j))).collect();
            o.sort_by_key(|&(i, j)| i * i + j * j);
            self.order = o;
        }
        let (px, py, pz) = player;
        let here = ((px.floor() as i32).div_euclid(TILE), (pz.floor() as i32).div_euclid(TILE));
        let mut changed = false;
        for ans in answers.iter().filter(|a| a.tag == TAG) {
            let Some((tile, _)) = self.asked.take() else { continue };
            let found = read_tile(tile, ans);
            let old = self.tiles.insert(tile, found).unwrap_or_default();
            changed |= old.len() != self.tiles[&tile].len()
                || old.iter().zip(&self.tiles[&tile]).any(|(a, b)| (a.x - b.x).abs() + (a.z - b.z).abs() + (a.pool - b.pool).abs() > 0.1);
        }
        if self.asked.is_some_and(|(_, at)| tick.saturating_sub(at) > 40) {
            // never answered
            self.asked = None;
        }
        if self.asked.is_none() {
            let (di, dj) = self.order[self.next % self.order.len()];
            self.next = (self.next + 1) % self.order.len();
            let tile = (here.0 + di, here.1 + dj);
            let w = TILE + 2;
            let cols: Vec<(i32, i32)> =
                (0..w).flat_map(|j| (0..w).map(move |i| (tile.0 * TILE + i - 1, tile.1 * TILE + j - 1))).collect();
            world::read_columns(TAG, &cols, world::Heightmap::OceanFloor, BELOW, ABOVE);
            self.asked = Some((tile, tick));
        }
        let before = self.tiles.len();
        self.tiles.retain(|t, _| (t.0 - here.0).abs() <= REACH + 1 && (t.1 - here.1).abs() <= REACH + 1);
        changed |= before != self.tiles.len();
        if changed || tick % 20 == 0 {
            let mut all: Vec<Fall> = self.tiles.values().flatten().copied().collect();
            let dist = |f: &Fall| {
                let (dx, dy, dz) = (f.x as f64 - px, f.pool as f64 - py, f.z as f64 - pz);
                dx * dx + dy * dy + dz * dz
            };
            all.sort_by(|a, b| dist(a).total_cmp(&dist(b)));
            // a fall across a tile's edge is found in both halves: one mist
            let mut near: Vec<Fall> = Vec::new();
            for f in all {
                if let Some(g) = near.iter_mut().find(|g| (g.x - f.x).abs().max((g.z - f.z).abs()) < 3.5 && (g.pool - f.pool).abs() < 2.5) {
                    let n = g.width + f.width;
                    g.x = (g.x * g.width + f.x * f.width) / n;
                    g.z = (g.z * g.width + f.z * f.width) / n;
                    g.drop = g.drop.max(f.drop);
                    g.width = n;
                } else if near.len() < MAX {
                    near.push(f);
                }
            }
            let moved = near.len() != self.near.len()
                || near.iter().zip(&self.near).any(|(a, b)| (a.x - b.x).abs() + (a.z - b.z).abs() + (a.width - b.width).abs() > 0.05);
            self.near = near;
            return moved;
        }
        false
    }

    /// The falls for the shader: a count, three spare words, then for each the plunge point x, pool y, z, the drop,
    /// the width, the mist's strength and a seed.
    pub fn write(&self, out: &mut [u32]) {
        out.fill(0);
        out[0] = self.near.len() as u32;
        for (k, f) in self.near.iter().enumerate() {
            let power = (0.35 + 0.65 * ((f.drop - MIN_DROP as f32) / 30.0).clamp(0.0, 1.0)) * (0.6 + 0.4 * (f.width / 4.0).min(1.0));
            let seed = ((f.x.floor() as i32).wrapping_mul(73_856_093) ^ (f.z.floor() as i32).wrapping_mul(19_349_663)) as u32 % 1000;
            let v = [f.x, f.pool, f.z, f.drop, f.width, power, seed as f32, 0.0];
            for (i, x) in v.iter().enumerate() {
                out[4 + k * FALL_WORDS + i] = x.to_bits();
            }
        }
    }

    /// Spray, mist and bubbles at the pools near enough to see them (particles are sent within 32 blocks).
    pub fn particles(&self, player: (f64, f64, f64), tick: u64) -> Vec<String> {
        let (px, py, pz) = player;
        let mut cmds = Vec::new();
        for (k, f) in self.near.iter().enumerate() {
            let (dx, dy, dz) = (f.x as f64 - px, f.pool as f64 - py, f.z as f64 - pz);
            if dx * dx + dy * dy + dz * dz > 32.0 * 32.0 || (tick + k as u64) % 4 != 0 {
                continue;
            }
            let (x, y, z) = (f.x, f.pool, f.z);
            let r = 0.5 + 0.35 * f.width.min(8.0);
            let big = ((f.drop - MIN_DROP as f32) / 30.0).clamp(0.0, 1.0);
            let n = |a: f32| (a * (0.6 + 0.4 * f.width.min(6.0) / 3.0)).round().max(1.0) as u32;
            cmds.push(format!("particle minecraft:cloud {x:.2} {:.2} {z:.2} {:.2} 0.5 {:.2} 0.02 {}", y + 0.8, r + 0.8, r + 0.8, n(2.0 + 3.0 * big)));
            cmds.push(format!("particle minecraft:splash {x:.2} {:.2} {z:.2} {r:.2} 0.1 {r:.2} 0.2 {}", y + 0.15, n(8.0 + 10.0 * big)));
            cmds.push(format!("particle minecraft:bubble {x:.2} {:.2} {z:.2} {r:.2} 0.4 {r:.2} 0.05 {}", y - 0.9, n(4.0)));
            cmds.push(format!("particle minecraft:bubble_pop {x:.2} {:.2} {z:.2} {:.2} 0 {:.2} 0 {}", y + 0.05, r + 0.6, r + 0.6, n(3.0)));
        }
        cmds
    }
}

/// The falls in one tile's answer. Its columns are the tile's and a ring round it, 34 x 34, rows of x.
fn read_tile(tile: (i32, i32), ans: &world::ColumnBlocks) -> Vec<Fall> {
    let w = (TILE + 2) as usize;
    let n = (BELOW + ABOVE) as usize;
    if ans.bases.len() != w * w || ans.blocks.len() != w * w * n {
        return Vec::new();
    }
    let kind: Vec<B> = ans
        .palette
        .iter()
        .map(|s| {
            if s == "minecraft:water" || s == "minecraft:bubble_column" {
                B::Water
            } else if s.ends_with("air") {
                B::Air
            } else {
                B::Solid
            }
        })
        .collect();
    let at = |k: usize, y: i32| -> B {
        let Some(base) = ans.bases[k] else { return B::Solid };
        let lo = base - BELOW as i32;
        if y < lo || y >= lo + n as i32 {
            // (unread: a deep neighbour's water may go on up past what was read of it, so never open air)
            B::Solid
        } else {
            kind.get(ans.blocks[k * n + (y - lo) as usize] as usize).copied().unwrap_or(B::Solid)
        }
    };
    let mut cols: Vec<(i32, i32, i32, i32)> = Vec::new();
    for j in 1..w - 1 {
        for i in 1..w - 1 {
            let k = j * w + i;
            let Some(base) = ans.bases[k] else { continue };
            let top_read = base - BELOW as i32 + n as i32 - 1;
            let mut top = base;
            if at(k, base) != B::Water {
                continue;
            }
            while top < top_read && at(k, top + 1) == B::Water {
                top += 1;
            }
            if top - base + 1 < MIN_DROP + 2 {
                continue;
            }
            let side = [k - 1, k + 1, k - w, k + w];
            let open = |y: i32| side.iter().any(|&s| at(s, y) == B::Air);
            // the pool: water from the bed up with no air beside it, at least two deep and wider than the fall
            let mut pool = base;
            while pool < top && !open(pool + 1) {
                pool += 1;
            }
            let wet = side.iter().filter(|&&s| at(s, pool) == B::Water).count();
            if pool - base < 1 || wet < 2 || top - pool < MIN_DROP {
                continue;
            }
            // and over it, water falling through the open air
            let air = (pool + 1..=top).filter(|&y| open(y)).count() as i32;
            if air * 10 < (top - pool) * 6 {
                continue;
            }
            cols.push((tile.0 * TILE + i as i32 - 1, tile.1 * TILE + j as i32 - 1, pool, top));
        }
    }
    // the falling columns side by side, one fall
    let mut falls: Vec<(Fall, i32)> = Vec::new();
    for (x, z, pool, top) in cols {
        let (fx, fz) = (x as f32 + 0.5, z as f32 + 0.5);
        let surface = pool as f32 + 1.0;
        if let Some((f, n)) = falls.iter_mut().find(|(f, n)| {
            let r = 1.5 + (*n as f32).sqrt();
            (f.x - fx).abs().max((f.z - fz).abs()) <= r && (f.pool - surface).abs() <= 2.0
        }) {
            *n += 1;
            let k = *n as f32;
            f.x += (fx - f.x) / k;
            f.z += (fz - f.z) / k;
            f.pool = f.pool.max(surface);
            f.drop = f.drop.max((top - pool) as f32);
            f.width = k;
        } else {
            falls.push((Fall { x: fx, z: fz, pool: surface, drop: (top - pool) as f32, width: 1.0 }, 1));
        }
    }
    falls.into_iter().map(|(f, _)| f).collect()
}
