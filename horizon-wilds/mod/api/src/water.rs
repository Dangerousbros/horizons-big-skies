//! The water round the player as the waves need it (render.rs, data/water.wgsl): a map of `SIDE` by `SIDE` columns,
//! made again when the land is read again or the player has gone a way, each column saying:
//!
//! - where its water's surface is (a column of land: the surface of the water nearest it), and how far it is from
//!   the shore (blocks, signed: out on the water above 0, up the land below 0);
//! - how deep its water is (a column of land: how far its top stands above that water), so the waves feel the bottom
//!   as it shallows, steepen and break, and the swash knows a beach it can run up from a bank it can't;
//! - how far the wind has blown over open water to reach it (the fetch: a pond's waves stay small);
//! - how far open water reaches from it (still water and the shore by it: the swell comes in only off wide water);
//! - how its water runs (a stream's current and roughness, Ranges' or the game's own), and what it is: still water
//!   (the sea, a lake), running water, a soft shore (sand, gravel, mud: the swash runs up it) or a hard one.
//!
//! Nothing here changes a block: it is what the picture is drawn from.
use crate::motes::{Terrain, current};

/// Columns across the map.
pub const SIDE: usize = 128;

pub mod kind {
    /// Unknown, or land away from the water.
    pub const NONE: f32 = 0.0;
    pub const STILL: f32 = 1.0;
    pub const RUNNING: f32 = 2.0;
    /// Land at the water's edge the swash runs up (sand, gravel, mud, low enough), and land it can't.
    pub const SOFT: f32 = 3.0;
    pub const HARD: f32 = 4.0;
}

/// How far the shore distance is worked out, either side of the edge, in blocks.
pub const SHORE_REACH: f32 = 32.0;
/// The longest fetch the map measures (past its edge the water is taken as open).
pub const FETCH_MAX: f32 = 96.0;

/// The map: column (i, j) is block `origin + (i, j)`, row by row (z then x).
#[derive(Clone, Debug, PartialEq)]
pub struct WaterMap {
    pub origin: [i32; 2],
    /// Surface y (the top of the water), shore distance, depth (land: its height over the water), fetch.
    pub a: Vec<[f32; 4]>,
    /// Current x and z (blocks a second), roughness (0 to 1), kind. For still water and the land by it instead: how
    /// far open water reaches (the longest run of water from it, in blocks, up to `FETCH_MAX`); how freely its waves
    /// may move (0 at a wall: rock, a bank too high for the swash, a column nothing is known of; 1 a few blocks off
    /// one, and on a beach); and how hard its shore is (1 rock, 0 a beach), blended over a few blocks.
    pub b: Vec<[f32; 4]>,
    /// Whether any water is on it.
    pub wet: bool,
}

/// What the surface of a source's water is above the block it fills (vanilla's 8/9).
pub const SURFACE: f32 = 8.0 / 9.0;

impl WaterMap {
    /// The map round block `centre`, the wind blowing `wind` (x, z).
    pub fn build(terrain: &dyn Terrain, centre: [i32; 2], wind: [f32; 2]) -> Self {
        let half = (SIDE / 2) as i32;
        let origin = [centre[0] - half, centre[1] - half];
        let n = SIDE * SIDE;
        let at = |i: usize, j: usize| j * SIDE + i;
        let block = |i: usize, j: usize| [origin[0] + i as i32, origin[1] + j as i32];
        // each column: water (and its surface), or land (and its top), or unknown
        let mut water = vec![false; n];
        let mut surface = vec![f32::NAN; n];
        let mut top = vec![f32::NAN; n];
        let mut soft = vec![false; n];
        let mut floor = vec![f32::NAN; n];
        let mut wet = false;
        for j in 0..SIDE {
            for i in 0..SIDE {
                let [x, z] = block(i, j);
                let Some(c) = terrain.column(x, z) else { continue };
                let k = at(i, j);
                if c.water {
                    water[k] = true;
                    wet = true;
                    surface[k] = c.ground_top as f32 + SURFACE;
                    floor[k] = terrain.bed(x, z).map_or(f32::NAN, |b| b as f32 + 1.0);
                } else {
                    top[k] = c.ground_top as f32 + 1.0;
                    use crate::habitat::Ground;
                    let g = c.ground.wrapping_sub(crate::scan::class::GROUND);
                    soft[k] = c.ground >= crate::scan::class::GROUND
                        && [Ground::Sand, Ground::RedSand, Ground::Gravel, Ground::Mud, Ground::Dirt, Ground::Grass, Ground::Snow]
                            .iter()
                            .any(|s| *s as u8 == g);
                }
            }
        }
        // the distance to the other side of the water's edge, either way (a chamfer pass down and back up)
        let (inside, outside) = (distance(&water, true), distance(&water, false));
        // the surface of the water nearest each column of land, carried out from the edge
        let level = nearest_level(&water, &surface);
        // how each column's water runs (still water: none)
        let mut runs = vec![None; n];
        for j in 0..SIDE {
            for i in 0..SIDE {
                if water[at(i, j)] {
                    let [x, z] = block(i, j);
                    runs[at(i, j)] = current(terrain, f64::from(x) + 0.5, f64::from(z) + 0.5).filter(|r| r[0].hypot(r[1]) > 0.05);
                }
            }
        }
        let still: Vec<bool> = (0..n).map(|k| water[k] && runs[k].is_none()).collect();
        // how far open water reaches from each column of still water, the longest of eight ways (the map's edge
        // counting as open water), carried out onto the land by it as its level is
        let mut reach = vec![f32::NAN; n];
        for j in 0..SIDE {
            for i in 0..SIDE {
                let k = at(i, j);
                if !still[k] {
                    continue;
                }
                let mut best = 0.0f32;
                for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7071, 0.7071), (-0.7071, 0.7071), (0.7071, -0.7071), (-0.7071, -0.7071)] {
                    let mut step = 1.0f32;
                    let mut run = FETCH_MAX;
                    while step < FETCH_MAX {
                        let (fi, fj) = (i as f32 + 0.5 + dx * step, j as f32 + 0.5 + dz * step);
                        if fi < 0.0 || fj < 0.0 || fi >= SIDE as f32 || fj >= SIDE as f32 {
                            break;
                        }
                        if !still[at(fi as usize, fj as usize)] {
                            run = step;
                            break;
                        }
                        step += 2.0;
                    }
                    best = best.max(run);
                    if best >= FETCH_MAX {
                        break;
                    }
                }
                reach[k] = best;
            }
        }
        let reach = nearest_level(&still, &reach);
        // walls: land the swash can't run up (rock, a high bank) and columns nothing is known of; the waves die away
        // toward them over a few blocks rather than ending in a face, and the hard shore's slam is blended the same
        let beach: Vec<bool> = (0..n).map(|k| !water[k] && soft[k] && !level[k].is_nan() && !top[k].is_nan() && top[k] - level[k] < 0.75).collect();
        let known: Vec<bool> = (0..n).map(|k| water[k] || !top[k].is_nan()).collect();
        let open: Vec<bool> = (0..n).map(|k| water[k] || beach[k]).collect();
        let from_wall = distance(&open, true);
        let rock: Vec<bool> = (0..n).map(|k| !water[k] && !beach[k] && known[k] && !level[k].is_nan()).collect();
        let not_rock: Vec<bool> = rock.iter().map(|r| !r).collect();
        let from_rock = distance(&not_rock, true);
        let smooth = crate::env::smoothstep;
        let mut a = vec![[0.0f32; 4]; n];
        let mut b = vec![[0.0f32; 4]; n];
        let (wx, wz) = (wind[0], wind[1]);
        let wind_len = wx.hypot(wz);
        for j in 0..SIDE {
            for i in 0..SIDE {
                let k = at(i, j);
                if water[k] {
                    let s = (inside[k] - 0.5).min(SHORE_REACH);
                    // (no bed known: the beach shelving as it goes, a block down for every two out)
                    let depth = if floor[k].is_nan() { (0.6 + 0.5 * s).min(12.0) } else { (surface[k] - floor[k]).max(0.1) };
                    let run = runs[k];
                    let running = run.is_some();
                    // over the water upwind: how far until land, the map's edge counting as open water
                    let mut fetch = 0.0f32;
                    if !running && wind_len > 0.01 {
                        let (ux, uz) = (-wx / wind_len, -wz / wind_len);
                        let mut step = 1.0f32;
                        fetch = FETCH_MAX;
                        while step < FETCH_MAX {
                            let (fi, fj) = (i as f32 + 0.5 + ux * step, j as f32 + 0.5 + uz * step);
                            if fi < 0.0 || fj < 0.0 || fi >= SIDE as f32 || fj >= SIDE as f32 {
                                break;
                            }
                            if !water[at(fi as usize, fj as usize)] {
                                fetch = step;
                                break;
                            }
                            step += 1.5;
                        }
                    } else if !running {
                        fetch = s.min(FETCH_MAX);
                    }
                    a[k] = [surface[k], s, depth, fetch];
                    let [cx, cz, rough] = run.unwrap_or([0.0; 3]);
                    let free = smooth(0.5, 5.0, from_wall[k]);
                    let hard = 1.0 - smooth(1.0, 6.0, from_rock[k]);
                    b[k] = if running { [cx, cz, rough, kind::RUNNING] } else { [reach[k], free, hard, kind::STILL] };
                } else if !level[k].is_nan() && !top[k].is_nan() {
                    let s = -(outside[k] - 0.5).min(SHORE_REACH);
                    let height = top[k] - level[k];
                    let what = if soft[k] && height < 0.75 { kind::SOFT } else if outside[k] < 2.0 { kind::HARD } else { kind::NONE };
                    a[k] = [level[k], s, height, 0.0];
                    let (free, hard) = if what == kind::SOFT { (1.0, 0.0) } else { (0.0, f32::from(u8::from(rock[k]))) };
                    b[k] = [if reach[k].is_nan() { 0.0 } else { reach[k] }, free, hard, what];
                } else {
                    a[k] = [-1.0e4, -SHORE_REACH, 0.0, 0.0];
                }
            }
        }
        Self { origin, a, b, wet }
    }

    /// Column `x z`'s entries, if it is on the map.
    /// How many columns of each kind (`kind::NONE` to `kind::HARD`) the map holds.
    pub fn columns(&self) -> [usize; 5] {
        let mut count = [0; 5];
        for b in &self.b {
            count[(b[3].round() as usize).min(4)] += 1;
        }
        count
    }

    pub fn at(&self, x: i32, z: i32) -> Option<([f32; 4], [f32; 4])> {
        let (i, j) = (x - self.origin[0], z - self.origin[1]);
        (0..SIDE as i32).contains(&i).then_some(())?;
        (0..SIDE as i32).contains(&j).then_some(())?;
        let k = j as usize * SIDE + i as usize;
        Some((self.a[k], self.b[k]))
    }
}

/// For each column, how far it is (centre to centre, in blocks) to the nearest column that is not `side`; 0 for
/// those that aren't `side`. Up to `SHORE_REACH` and a little over.
fn distance(water: &[bool], side: bool) -> Vec<f32> {
    let far = SHORE_REACH + 2.0;
    let mut d: Vec<f32> = water.iter().map(|w| if *w == side { far } else { 0.0 }).collect();
    let n = SIDE as i32;
    let diagonal = std::f32::consts::SQRT_2;
    let mut pass = |order: &mut dyn Iterator<Item = (i32, i32)>, steps: [(i32, i32, f32); 4]| {
        for (i, j) in order {
            let k = (j * n + i) as usize;
            if d[k] == 0.0 {
                continue;
            }
            for (di, dj, cost) in steps {
                let (a, b) = (i + di, j + dj);
                if (0..n).contains(&a) && (0..n).contains(&b) {
                    d[k] = d[k].min(d[(b * n + a) as usize] + cost);
                }
            }
        }
    };
    pass(&mut (0..n).flat_map(|j| (0..n).map(move |i| (i, j))), [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, diagonal), (1, -1, diagonal)]);
    pass(&mut (0..n).rev().flat_map(|j| (0..n).rev().map(move |i| (i, j))), [(1, 0, 1.0), (0, 1, 1.0), (1, 1, diagonal), (-1, 1, diagonal)]);
    d
}

/// For each column of land, `of` the water nearest it (the most of it, where several are as near; NaN past a few
/// blocks); the water's own for water.
fn nearest_level(water: &[bool], surface: &[f32]) -> Vec<f32> {
    let n = SIDE as i32;
    let mut level: Vec<f32> = (0..water.len()).map(|k| if water[k] { surface[k] } else { f32::NAN }).collect();
    // (spread a column at a time, four times over: as far as the swash and the shore's foam reach)
    for _ in 0..6 {
        let before = level.clone();
        for j in 0..n {
            for i in 0..n {
                let k = (j * n + i) as usize;
                if !before[k].is_nan() {
                    continue;
                }
                let mut best = f32::NAN;
                for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (a, b) = (i + di, j + dj);
                    if (0..n).contains(&a) && (0..n).contains(&b) {
                        let v = before[(b * n + a) as usize];
                        if !v.is_nan() && (best.is_nan() || v > best) {
                            best = v;
                        }
                    }
                }
                level[k] = best;
            }
        }
    }
    level
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motes::Column;
    use crate::scan::class;

    /// The sea north of z 10, its floor shelving a block for every three out; a sand beach south of it, its top level
    /// with the water; a stream running east across the sand at z -20 to -17; the wind blowing onshore (south).
    struct Coast;
    impl Terrain for Coast {
        fn column(&self, _x: i32, z: i32) -> Option<Column> {
            let sand = class::GROUND + crate::habitat::Ground::Sand as u8;
            Some(if z >= 10 || (-20..-17).contains(&z) {
                Column { ground_top: 62, ground: class::WATER, water: true, flowing: false }
            } else {
                Column { ground_top: 62, ground: sand, water: false, flowing: false }
            })
        }
        fn bed(&self, _x: i32, z: i32) -> Option<i32> {
            Some(if z >= 10 { 61 - (z - 10) / 3 } else { 60 })
        }
        fn flow(&self, _x: f64, z: f64) -> Option<[f32; 3]> {
            (-20.0..-17.0).contains(&z).then_some([1.2, 0.0, 0.1])
        }
    }

    #[test]
    fn the_map_knows_the_shore_the_depth_the_fetch_and_the_current() {
        let map = WaterMap::build(&Coast, [0, 0], [0.0, -1.0]);
        assert!(map.wet);
        let (a, b) = map.at(0, 10).unwrap();
        // (the first column of sea: on the edge, a block and a bit deep, the wind across the whole sea behind it)
        assert!((a[0] - (62.0 + SURFACE)).abs() < 1e-4 && a[1].abs() < 0.6 && (a[2] - (62.0 + SURFACE - 62.0)).abs() < 1e-4, "{a:?}");
        assert!(a[3] >= 50.0 && b[3] == kind::STILL && b[0] >= 50.0, "{a:?} {b:?}");
        let (a, _) = map.at(0, 30).unwrap();
        assert!(a[1] > 19.0 && a[2] > 6.0, "{a:?}");
        // (the beach: up the land, soft, level with the water; further up, nothing)
        let (a, b) = map.at(0, 8).unwrap();
        assert!(a[1] < -1.0 && a[1] > -2.0 && b[3] == kind::SOFT && (a[0] - (62.0 + SURFACE)).abs() < 1e-4, "{a:?} {b:?}");
        // (the sea reaching wide from it, as from the sea's own edge; a beach: the waves free up to it, no rock)
        assert!(b[0] >= 50.0 && b[1] == 1.0 && b[2] == 0.0, "{b:?}");
        // (out on the sea, far from any wall, the waves are free; by the beach as well)
        let (_, b) = map.at(0, 30).unwrap();
        assert!(b[1] > 0.99 && b[2] < 0.01, "{b:?}");
        let (_, b) = map.at(0, 10).unwrap();
        assert!(b[1] > 0.99, "{b:?}");
        let (_, b) = map.at(0, -5).unwrap();
        assert_eq!(b[3], kind::NONE);
        // (the stream: running, its current east)
        let (a, b) = map.at(0, -19).unwrap();
        assert!(b[3] == kind::RUNNING && (b[0] - 1.2).abs() < 0.01 && a[3] == 0.0, "{a:?} {b:?}");
        // (with the wind blowing along the shore the fetch at the edge is the sea's breadth still, but a column just
        // off the stream's bank has none of it)
        let along = WaterMap::build(&Coast, [0, 0], [1.0, 0.0]);
        assert!(along.at(0, 12).unwrap().0[3] > 50.0);
    }
}
