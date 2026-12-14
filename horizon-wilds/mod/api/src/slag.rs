//! Slag: the lava in the overworld's deep copper caves (Ranges' `ranges:copper_caves`) drawn as molten metal (slag.wgsl):
//! a dark crust drifting slowly along its channel, bright seams glowing between the plates, the air over it shimmering.
//! James (1.0): "lava (slag metal) streams ... Use the same shader tech for the water on the lava". Like the water's
//! look, a pass over the game's own picture (no shaders needed), from a map of the slag round the player: which columns
//! hold it, its surface, the way it runs and how far in from its banks. Only that lava: the overworld's lava anywhere
//! else, and the Nether's, are left exactly as the game draws them (nothing in this map, nothing drawn).

use crate::scan::{World, class};

/// The map's side, blocks, round the player.
pub const SIDE: usize = 64;
/// How far up and down from the head the slag is looked for, blocks.
const ABOVE: i32 = 10;
const BELOW: i32 = 28;
/// A column without slag.
pub const NONE: f32 = -1.0e4;
/// The four sides of a column.
const SIDES: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
/// The biome whose lava is slag.
pub const BIOME: &str = "ranges:copper_caves";

/// The slag round the player: `SIDE` x `SIDE` columns from `origin` (x, z), each `[surface, way x, way z, heat]`:
/// the surface's height (y, `NONE` for none), the way the crust drifts (a unit vector, along the channel and down
/// it), and how far in from the banks (1 in the middle of a channel three or more wide, less at its edge).
#[derive(Clone, Debug, PartialEq)]
pub struct SlagMap {
    pub origin: [i32; 2],
    pub cells: Vec<[f32; 4]>,
    /// How many columns hold slag.
    pub count: u32,
    /// The middle of the slag (x, y, z) and how many columns of it are within earshot of `centre`: for its sound.
    pub middle: [f32; 3],
}

impl SlagMap {
    pub fn empty(origin: [i32; 2]) -> Self {
        SlagMap { origin, cells: vec![[NONE, 0.0, 0.0, 0.0]; SIDE * SIDE], count: 0, middle: [0.0; 3] }
    }

    /// The column at (x, z), if it is in the map.
    pub fn at(&self, x: i32, z: i32) -> Option<[f32; 4]> {
        let (i, j) = (x - self.origin[0], z - self.origin[1]);
        (0..SIDE as i32).contains(&i).then_some(())?;
        (0..SIDE as i32).contains(&j).then_some(())?;
        Some(self.cells[j as usize * SIDE + i as usize])
    }

    /// The corner for a map round `centre` (x, z).
    pub fn origin_for(centre: [i32; 2]) -> [i32; 2] {
        [centre[0] - SIDE as i32 / 2, centre[1] - SIDE as i32 / 2]
    }

    /// The slag round `centre` (the head, a block) in `world`: lava (`classes`) with no lava over it, in a column
    /// whose block there is in a slag biome (`slag_biome`, by the world's biome id), its height by how full it is
    /// (`amount`: a block state's lava, 8 a source, 1 to 7 running, as the game fills it: its top that many ninths
    /// up). Only Ranges' slag streams (caves.md 11): lava banked by their rim (`rim`: smooth basalt, blackstone)
    /// beside it, or with the stream's head (the magma fissure in the floor) beside it, and the lava joined to
    /// either (a pool's middle, a stretch banked by tuff where the rim fell away); the crust drifting away from the
    /// head toward the pool.
    pub fn build<W: World + ?Sized>(
        world: &W,
        classes: &[u8],
        amount: &dyn Fn(u32) -> u8,
        rim: &dyn Fn(u32) -> bool,
        slag_biome: &dyn Fn(u16) -> bool,
        centre: [i32; 3],
    ) -> Self {
        let origin = Self::origin_for([centre[0], centre[2]]);
        let mut map = Self::empty(origin);
        let class_of = |id: u32| classes.get(id as usize).copied().unwrap_or(class::SOLID);
        let mut level = vec![NONE; SIDE * SIDE];
        // (each slag column's: banked by a rim beside it; a stream's head, the fissure beside it)
        let mut banked = vec![false; SIDE * SIDE];
        let mut head = vec![false; SIDE * SIDE];
        for j in 0..SIDE {
            for i in 0..SIDE {
                let (x, z) = (origin[0] + i as i32, origin[1] + j as i32);
                let top = (centre[1] + ABOVE).min(world.top([x, z]));
                let mut y = top;
                let mut above_lava = false;
                while y > centre[1] - BELOW {
                    let id = world.block([x, y, z]);
                    let lava = class_of(id) == class::LAVA;
                    if lava && !above_lava {
                        // the top of this lava: slag if its biome is a copper cave's
                        if world.biome([x, y, z]).is_some_and(slag_biome) {
                            let full = f32::from(amount(id).clamp(1, 8));
                            level[j * SIDE + i] = y as f32 + full / 9.0;
                            for [dx, dz] in SIDES {
                                let beside = world.block([x + dx, y, z + dz]);
                                banked[j * SIDE + i] |= rim(beside);
                                head[j * SIDE + i] |= class_of(beside) == class::MAGMA;
                            }
                        }
                        break;
                    }
                    above_lava = lava;
                    y -= 1;
                }
            }
        }
        // only the streams: the banked lava and the lava at a fissure, and the lava joined to them (across, a step up
        // or down at most)
        let mut kept = vec![false; SIDE * SIDE];
        let mut queue: std::collections::VecDeque<usize> =
            (0..SIDE * SIDE).filter(|&c| (banked[c] || head[c]) && level[c] > NONE).collect();
        for &c in &queue {
            kept[c] = true;
        }
        fn joined(c: usize, level: &[f32]) -> Vec<usize> {
            let (i, j) = ((c % SIDE) as i32, (c / SIDE) as i32);
            SIDES
                .into_iter()
                .filter_map(|[di, dj]| {
                    let (ni, nj) = (i + di, j + dj);
                    ((0..SIDE as i32).contains(&ni) && (0..SIDE as i32).contains(&nj)).then(|| nj as usize * SIDE + ni as usize)
                })
                .filter(|&n| level[n] > NONE && (level[n] - level[c]).abs() <= 1.0)
                .collect()
        }
        while let Some(c) = queue.pop_front() {
            for n in joined(c, &level) {
                if !kept[n] {
                    kept[n] = true;
                    queue.push_back(n);
                }
            }
        }
        for c in 0..SIDE * SIDE {
            if !kept[c] {
                level[c] = NONE;
            }
        }
        // (how far along its stream from the head, columns: the crust drifts away from it)
        let mut along = vec![u32::MAX; SIDE * SIDE];
        let mut queue: std::collections::VecDeque<usize> = (0..SIDE * SIDE).filter(|&c| head[c] && level[c] > NONE).collect();
        for &c in &queue {
            along[c] = 0;
        }
        while let Some(c) = queue.pop_front() {
            for n in joined(c, &level) {
                if along[n] == u32::MAX {
                    along[n] = along[c] + 1;
                    queue.push_back(n);
                }
            }
        }
        let slag = |i: i32, j: i32| -> Option<f32> {
            ((0..SIDE as i32).contains(&i) && (0..SIDE as i32).contains(&j)).then(|| level[j as usize * SIDE + i as usize]).filter(|l| *l > NONE)
        };
        let (mut sum, mut n) = ([0.0f64; 3], 0u32);
        for j in 0..SIDE as i32 {
            for i in 0..SIDE as i32 {
                let Some(here) = slag(i, j) else { continue };
                // the channel's way: the long axis of the slag round it (its spread's main axis), down its slope
                let (mut xx, mut xz, mut zz) = (0.0f32, 0.0f32, 0.0f32);
                let (mut gx, mut gz) = (0.0f32, 0.0f32);
                let (mut hx, mut hz) = (0.0f32, 0.0f32);
                let from_head = along[j as usize * SIDE + i as usize];
                let mut near = 0u32;
                for dj in -3..=3 {
                    for di in -3..=3 {
                        let Some(there) = slag(i + di, j + dj) else { continue };
                        let (fx, fz) = (di as f32, dj as f32);
                        xx += fx * fx;
                        xz += fx * fz;
                        zz += fz * fz;
                        gx += fx * (there - here);
                        gz += fz * (there - here);
                        let far = along[(j + dj) as usize * SIDE + (i + di) as usize];
                        if from_head != u32::MAX && far != u32::MAX {
                            let d = far as f32 - from_head as f32;
                            hx += fx * d;
                            hz += fz * d;
                        }
                        if di.abs() <= 1 && dj.abs() <= 1 {
                            near += 1;
                        }
                    }
                }
                // (the main axis of [[xx, xz], [xz, zz]])
                let angle = 0.5 * (2.0 * xz).atan2(xx - zz);
                let (mut wx, mut wz) = (angle.cos(), angle.sin());
                // (away from the stream's head; or down the slope where it has one; else one way for every channel, so
                // its crust drifts all one way)
                let onward = wx * hx + wz * hz;
                let slope = wx * gx + wz * gz;
                let back = if onward.abs() > 0.05 {
                    onward < 0.0
                } else {
                    slope > 0.05 || slope.abs() <= 0.05 && wx * 1.0 + wz * 0.37 < 0.0
                };
                if back {
                    (wx, wz) = (-wx, -wz);
                }
                let heat = ((near as f32 - 3.0) / 6.0).clamp(0.0, 1.0);
                map.cells[j as usize * SIDE + i as usize] = [here, wx, wz, heat];
                map.count += 1;
                sum[0] += f64::from(origin[0] + i) + 0.5;
                sum[1] += f64::from(here);
                sum[2] += f64::from(origin[1] + j) + 0.5;
                n += 1;
            }
        }
        if n > 0 {
            map.middle = [(sum[0] / f64::from(n)) as f32, (sum[1] / f64::from(n)) as f32, (sum[2] / f64::from(n)) as f32];
        }
        map
    }

    /// The slag heard from `eye`: how much (0 to 1, a channel at hand about 1) and the way to it (x, z, a unit
    /// vector or none).
    pub fn heard(&self, eye: [f64; 3]) -> (f32, [f32; 2]) {
        let (mut amount, mut toward) = (0.0f32, [0.0f32; 2]);
        for j in 0..SIDE {
            for i in 0..SIDE {
                let c = self.cells[j * SIDE + i];
                if c[0] <= NONE {
                    continue;
                }
                let from = [
                    (f64::from(self.origin[0] + i as i32) + 0.5 - eye[0]) as f32,
                    (f64::from(c[0]) - eye[1]) as f32,
                    (f64::from(self.origin[1] + j as i32) + 0.5 - eye[2]) as f32,
                ];
                let d = (from[0] * from[0] + from[1] * from[1] + from[2] * from[2]).sqrt();
                let heard = 1.0 / (1.0 + (d / 6.0).powi(2));
                amount += heard;
                let flat = (from[0] * from[0] + from[2] * from[2]).sqrt().max(1e-3);
                toward[0] += from[0] / flat * heard;
                toward[1] += from[2] / flat * heard;
            }
        }
        let pull = (toward[0] * toward[0] + toward[1] * toward[1]).sqrt();
        let way = if pull > 1e-3 { [toward[0] / amount.max(pull), toward[1] / amount.max(pull)] } else { [0.0, 0.0] };
        // (a channel three wide running past at hand is some fifteen columns heard nearly in full)
        ((amount / 12.0).min(1.0), way)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Rock up to y 60, and `lava` (a block with its amount) where given, in biome 1 (`copper`) or 0.
    pub(crate) struct Cave {
        pub lava: HashMap<[i32; 3], u32>,
        pub copper: bool,
    }
    const ROCK: u32 = 1;
    const AIR: u32 = 0;
    impl World for Cave {
        fn block(&self, pos: [i32; 3]) -> u32 {
            if let Some(id) = self.lava.get(&pos) {
                return *id;
            }
            if pos[1] < 60 { ROCK } else { AIR }
        }
        fn biome(&self, _: [i32; 3]) -> Option<u16> {
            Some(u16::from(self.copper))
        }
        fn top(&self, _: [i32; 2]) -> i32 {
            80
        }
        fn bottom(&self) -> i32 {
            -64
        }
    }
    // the states: 0 air, 1 rock, 2 a lava source, 3 lava running (amount 6), 4 smooth basalt (a rim), 5 magma
    fn classes() -> Vec<u8> {
        vec![class::AIR, class::GROUND, class::LAVA, class::LAVA, class::SOLID, class::MAGMA]
    }
    fn rim(id: u32) -> bool {
        id == 4
    }
    fn amount(id: u32) -> u8 {
        match id {
            2 => 8,
            3 => 6,
            _ => 0,
        }
    }

    /// A slag stream (Ranges' caves.md 11) three wide running east along z 0..3, its surface at y 59 (sunk a block
    /// into the rock), two deep, its rim smooth basalt either side, welling up at a fissure (magma) at its west end.
    pub(crate) fn channel(copper: bool) -> Cave {
        let mut lava = HashMap::new();
        for x in -20..20 {
            for z in 0..3 {
                lava.insert([x, 59, z], 2);
                lava.insert([x, 58, z], 2);
            }
            lava.insert([x, 59, -1], 4);
            lava.insert([x, 59, 3], 4);
        }
        lava.insert([-21, 59, 1], 5);
        Cave { lava, copper }
    }

    #[test]
    fn a_copper_caves_lava_is_slag() {
        let map = SlagMap::build(&channel(true), &classes(), &amount, &rim, &|b| b == 1, [0, 61, 0]);
        // (sixty-four columns of the channel's forty in the map, three wide)
        assert_eq!(map.count, 40 * 3);
        let mid = map.at(0, 1).unwrap();
        assert!((mid[0] - (59.0 + 8.0 / 9.0)).abs() < 1e-4, "its top 8/9 up: {mid:?}");
        // (along the channel, east or west, all one way; hottest in its middle row)
        assert!(mid[1].abs() > 0.95 && mid[2].abs() < 0.3, "{mid:?}");
        // (east: away from the fissure at its west end, all along it)
        let ways: Vec<f32> = (-15..15).map(|x| map.at(x, 1).unwrap()[1]).collect();
        assert!(ways.iter().all(|w| *w > 0.9), "{ways:?}");
        assert!(mid[3] > map.at(0, 0).unwrap()[3]);
        assert_eq!(map.at(0, 5).unwrap()[0], NONE);
        // heard: a channel at hand
        let (amount, _) = map.heard([0.5, 61.6, 4.5]);
        assert!(amount > 0.6, "{amount}");
    }

    #[test]
    fn lava_anywhere_else_is_left_alone() {
        // the same channel outside a copper cave: no slag, nothing heard
        let map = SlagMap::build(&channel(false), &classes(), &amount, &rim, &|b| b == 1, [0, 61, 0]);
        assert_eq!(map.count, 0);
        assert!(map.cells.iter().all(|c| c[0] == NONE));
        assert_eq!(map.heard([0.5, 61.6, 4.5]).0, 0.0);
    }

    #[test]
    fn lava_without_a_slag_rim_is_left_alone() {
        // a copper cave's lava pool in the bare rock (no basalt, no blackstone beside it): the game's own lava
        let mut cave = channel(true);
        cave.lava.retain(|_, id| *id == 2);
        let map = SlagMap::build(&cave, &classes(), &amount, &rim, &|b| b == 1, [0, 61, 0]);
        assert_eq!(map.count, 0);
        // (and a stream's pool: lava with lava either side, joined to its banked lava, is slag too)
        let mut cave = channel(true);
        for x in 10..14 {
            cave.lava.insert([x, 59, -1], 2);
            cave.lava.insert([x, 59, -2], 4);
        }
        let map = SlagMap::build(&cave, &classes(), &amount, &rim, &|b| b == 1, [0, 61, 0]);
        assert_eq!(map.count, 40 * 3 + 4);
    }

    /// A stream whose rim is tuff where it was cut (no smooth basalt, no blackstone beside it: two of the 34 in the
    /// RC3 cross-check): found by its fissure. Lava with neither a rim nor a fissure: left alone.
    #[test]
    fn a_tuff_banked_stream_is_found_by_its_fissure() {
        let mut cave = channel(true);
        for (_, id) in cave.lava.iter_mut() {
            if *id == 4 {
                *id = 1;
            }
        }
        let map = SlagMap::build(&cave, &classes(), &amount, &rim, &|b| b == 1, [0, 61, 0]);
        assert_eq!(map.count, 40 * 3, "the whole stream, from its fissure");
        assert!((-15..15).all(|x| map.at(x, 1).unwrap()[1] > 0.9), "drifting away from the fissure");
        cave.lava.remove(&[-21, 59, 1]);
        let map = SlagMap::build(&cave, &classes(), &amount, &rim, &|b| b == 1, [0, 61, 0]);
        assert_eq!(map.count, 0, "no rim, no fissure: the game's own lava");
    }

    #[test]
    fn running_slag_drifts_downhill() {
        // a channel stepping down eastward: its running lava lower each way east
        let mut cave = channel(true);
        for x in 0..20 {
            for z in 0..3 {
                cave.lava.insert([x, 59, z], 3);
            }
        }
        let map = SlagMap::build(&cave, &classes(), &amount, &rim, &|b| b == 1, [0, 61, 0]);
        let at = map.at(0, 1).unwrap();
        assert!(at[1] > 0.9, "east, down the step: {at:?}");
        assert!((map.at(5, 1).unwrap()[0] - (59.0 + 6.0 / 9.0)).abs() < 1e-4);
    }
}
