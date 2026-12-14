//! The water round the player as the waves need it (render.rs, data/water.wgsl): a map of `SIDE` by `SIDE` columns,
//! read straight from the client's loaded chunks (`Read`, column by column, so it never waits on the undergrowth's
//! scan) and made again when those chunks change or the player has gone a way, each column saying:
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
    /// A column nothing was read of (its chunk not loaded), taken for the open sea at the level most of the map's
    /// water stands at: still water to the shaders, but drawn only where the game's own water is found at that level.
    pub const GUESSED: f32 = 1.25;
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
    /// The water's tint (the biome's, 0 to 1) and how light its bed is (0 mud to 1 sand); on land, the nearest
    /// water's.
    pub c: Vec<[f32; 4]>,
    /// Falls (the game's falling water: a column of it standing a block and a half or more over water a block or more
    /// lower beside it): how churned the water is where one lands, 0 to 1, spreading out over its pool and fading;
    /// whether the column is a fall's (1: its top is the lip the water pours over; 0.5 the water just above, running
    /// to it); and how far the fall here or the one landing here drops, in blocks. 0 elsewhere.
    pub d: Vec<[f32; 4]>,
    /// The falls on it, a group of falling columns side by side each: where the water lands, how far it drops and
    /// how wide it is (for the spray and the mist at its foot).
    pub falls: Vec<MapFall>,
    /// Whether any water is on it.
    pub wet: bool,
    /// Whether any of its land's ground is known (`cave::pack_ground`): the look tones the water deep in a cave
    /// under it by that, though the map has no water of its own.
    pub caved: bool,
    /// The tint of its water on average, and the level of its still water most of it lies at (for the water past
    /// the map), if it has any.
    pub tint: [f32; 3],
    pub sea: Option<f32>,
    /// What the sea has left on its beaches (beach.rs).
    pub finds: Vec<crate::beach::Find>,
}

/// A fall on the water map (`WaterMap::falls`): the middle of where its water lands (x, the level it lands at, z),
/// how far it drops and how many columns wide it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapFall {
    pub foot: [f32; 3],
    pub drop: f32,
    pub width: f32,
}

/// Vanilla's water tint (`0x3F76E4`), where no biome's is known.
pub const PLAIN_TINT: [f32; 3] = [0x3F as f32 / 255.0, 0x76 as f32 / 255.0, 0xE4 as f32 / 255.0];

/// How light a bed of `ground` (a class) is, 0 dark mud to 1 pale sand.
pub fn bed_light_of(ground: u8) -> f32 {
    use crate::habitat::Ground;
    let g = ground.wrapping_sub(crate::scan::class::GROUND);
    if ground < crate::scan::class::GROUND {
        0.4
    } else if g == Ground::Sand as u8 || g == Ground::Snow as u8 {
        0.95
    } else if g == Ground::RedSand as u8 {
        0.75
    } else if g == Ground::Gravel as u8 {
        0.55
    } else if g == Ground::Mud as u8 {
        0.12
    } else if g == Ground::Dirt as u8 || g == Ground::Podzol as u8 || g == Ground::Grass as u8 {
        0.3
    } else {
        0.42
    }
}

/// The map's columns by what they are (`WaterMap::columns`). Land away from the water and columns nothing was read
/// of look alike to the shaders (`unknown` holds both where no level reaches); `Read::coverage` tells them apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Columns {
    pub still: usize,
    pub running: usize,
    pub soft: usize,
    pub hard: usize,
    pub land: usize,
    pub guessed: usize,
    pub unknown: usize,
}

/// How much of the map's square was read: columns, and chunks loaded with something in them, of all there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Coverage {
    pub read: usize,
    pub columns: usize,
    pub chunks_read: usize,
    pub chunks: usize,
}

/// The land under a map round `centre`, read straight from the client's chunks (each column's ground and bed, as
/// the scan reads them), with a margin of a few columns past its edge for the questions asked across it: so the
/// map never waits on the undergrowth's scan, which reads only so far and so many chunks at a time.
pub struct Read {
    origin: [i32; 2],
    side: usize,
    columns: Vec<Option<crate::scan::ColumnRead>>,
    covered: Vec<Option<crate::motes::Covered>>,
    coverage: Coverage,
}

/// How far under the top of a column water is looked for (an overhang's underside, a lily pad's water): a cliff's
/// ledge over the sea may be a score of blocks thick.
const COVER_DEPTH: i32 = 24;

/// The water under the top of column `x z` (read as `read`, not water), if any: straight under a block lying on it (a
/// lily pad), or under an overhang with air between; its top, bed and whether it runs. Water sealed in the rock with
/// no air over it (a spring's source in a cave's roof) is looked past, to the water under air below it.
pub fn covered_at<W: crate::scan::World + ?Sized>(world: &W, classes: &[u8], [x, z]: [i32; 2], read: &crate::scan::ColumnRead) -> Option<crate::motes::Covered> {
    use crate::scan::class::*;
    let class_at = |y: i32| classes.get(world.block([x, y, z]) as usize).copied().unwrap_or(SOLID);
    let bottom = world.bottom();
    // (the block over the one looked at is open: air, a plant; the water must have that over it, or be straight under
    // the top. Ground again under a gap is looked under too: a cliff's ledge may have a hollow in it over the water,
    // and the water under both is the sea's still; a pool in a cave under the land is told from it by whether it
    // reaches open water at its level, `WaterMap::build` and `FarMap::build` alike)
    let mut open = false;
    let mut y = read.ground_top - 1;
    while y >= bottom.max(read.ground_top - COVER_DEPTH) {
        let c = class_at(y);
        if is_water(c) {
            if !open && y != read.ground_top - 1 {
                // (sealed in the rock: past it)
                while y >= bottom && is_water(class_at(y)) {
                    y -= 1;
                }
                open = false;
                continue;
            }
            let mut below = y - 1;
            while below >= bottom && is_water(class_at(below)) {
                below -= 1;
            }
            let bed_class = if below >= bottom { class_at(below) } else { SOLID };
            let bed = (below >= bottom && bed_class != AIR).then_some(below);
            return Some(crate::motes::Covered { top: y, bed, bed_light: bed.map_or(0.45, |_| bed_light_of(bed_class)), flowing: c == FLOWING });
        }
        open = !is_ground(c);
        y -= 1;
    }
    None
}

const MARGIN: i32 = 3;

impl Read {
    pub fn new<W: crate::scan::World + ?Sized>(world: &W, classes: &[u8], centre: [i32; 2]) -> Self {
        let half = (SIDE / 2) as i32;
        let origin = [centre[0] - half - MARGIN, centre[1] - half - MARGIN];
        let side = SIDE + 2 * MARGIN as usize;
        let mut columns = Vec::with_capacity(side * side);
        let mut covered = Vec::with_capacity(side * side);
        for j in 0..side as i32 {
            for i in 0..side as i32 {
                let at = [origin[0] + i, origin[1] + j];
                let read = crate::scan::column_at(world, classes, at);
                covered.push(read.filter(|r| !r.water).and_then(|r| covered_at(world, classes, at, &r)));
                columns.push(read);
            }
        }
        // (over the map itself)
        let (lo, hi) = ([centre[0] - half, centre[1] - half], [centre[0] + half - 1, centre[1] + half - 1]);
        let mut coverage = Coverage { columns: SIDE * SIDE, ..Coverage::default() };
        for j in 0..SIDE {
            for i in 0..SIDE {
                coverage.read += usize::from(columns[(j + MARGIN as usize) * side + i + MARGIN as usize].is_some());
            }
        }
        for cz in lo[1] >> 4..=hi[1] >> 4 {
            for cx in lo[0] >> 4..=hi[0] >> 4 {
                coverage.chunks += 1;
                coverage.chunks_read += usize::from(world.top([cx * 16, cz * 16]) > world.bottom());
            }
        }
        Self { origin, side, columns, covered, coverage }
    }

    pub fn coverage(&self) -> Coverage {
        self.coverage
    }

    fn index(&self, x: i32, z: i32) -> Option<usize> {
        let (i, j) = (x - self.origin[0], z - self.origin[1]);
        let side = self.side as i32;
        ((0..side).contains(&i) && (0..side).contains(&j)).then_some((j * side + i) as usize)
    }
    fn get(&self, x: i32, z: i32) -> Option<&crate::scan::ColumnRead> {
        self.columns[self.index(x, z)?].as_ref()
    }
}

impl Terrain for Read {
    fn column(&self, x: i32, z: i32) -> Option<crate::motes::Column> {
        self.get(x, z).map(|c| crate::motes::Column { ground_top: c.ground_top, ground: c.ground, water: c.water, flowing: c.flowing })
    }
    fn bed(&self, x: i32, z: i32) -> Option<i32> {
        self.get(x, z)?.bed
    }
    fn bed_light(&self, x: i32, z: i32) -> Option<f32> {
        let c = self.get(x, z)?;
        c.bed.map(|_| bed_light_of(c.bed_ground))
    }
    fn covered(&self, x: i32, z: i32) -> Option<crate::motes::Covered> {
        self.covered[self.index(x, z)?]
    }
}

/// What the surface of a source's water is above the block it fills (vanilla's 8/9).
pub const SURFACE: f32 = 8.0 / 9.0;

/// How far in under the land each column's water is (`cave::cave`, packed into `d`'s fourth, `cave::pack`): at its
/// surface, and at its foot where it stands a block and a half over what is beside it (a fall's face, look.wgsl,
/// between the two: the game's falling water down a shaft, whether or not it lands in water the map has). Land takes
/// the most of the water beside it, so the shaders, reading it between the columns' middles, never fade a cave's pool
/// toward the open sky at its edge; unless it has water of its own under it in a cave (a pool or a stream under the
/// rock, not the map's water: `covered_at`), which takes its own, and its block's y with it (`cave::pack_pool`), so
/// the shaders can tone the game's own water there as the cave's.
///
/// Land with no pool under it takes its ground's y (`cave::pack_ground`), for water far under it, deep in a cave the
/// map knows nothing of. Whether any land took it.
fn caves(d: &mut [[f32; 4]], terrain: &dyn Terrain, water: &[bool], surface: &[f32], a: &[[f32; 4]], under: &[Option<crate::motes::Covered>], block: &dyn Fn(usize, usize) -> [i32; 2]) -> bool {
    let top = |x: i32, z: i32| terrain.column(x, z).map(|c| c.ground_top as f32 + 1.0);
    let mut cave = vec![0.0f32; SIDE * SIDE];
    let mut caved = false;
    for k in (0..SIDE * SIDE).filter(|k| water[*k] && surface[*k].is_finite()) {
        let [x, z] = block(k % SIDE, k / SIDE);
        let at = |y: f32| [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
        let here = crate::cave::cave(&top, at(surface[k]));
        // (its foot, where it stands a block and a half or more over what is beside it, a face of it showing: where
        // that face ends, on what is lowest beside it or a block over its bed)
        let (i, j) = ((k % SIDE) as i32, (k / SIDE) as i32);
        let lowest = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .filter_map(|(di, dj)| {
                let (ni, nj) = (i + di, j + dj);
                if !(0..SIDE as i32).contains(&ni) || !(0..SIDE as i32).contains(&nj) {
                    return None;
                }
                let n = nj as usize * SIDE + ni as usize;
                if water[n] { Some(surface[n]) } else { top(x + di, z + dj) }
            })
            .fold(f32::INFINITY, f32::min);
        let foot = if lowest < surface[k] - 1.5 { crate::cave::cave(&top, at(lowest.max(surface[k] - a[k][2] + 1.0))) } else { here };
        cave[k] = here;
        d[k][3] = crate::cave::pack(here, foot);
    }
    for k in (0..SIDE * SIDE).filter(|k| !water[*k]) {
        if let Some(pool) = under[k] {
            let [x, z] = block(k % SIDE, k / SIDE);
            let here = crate::cave::cave(&top, [f64::from(x) + 0.5, f64::from(pool.top as f32 + SURFACE), f64::from(z) + 0.5]);
            if here > 0.0 {
                d[k][3] = crate::cave::pack_pool(here, pool.top);
                continue;
            }
        }
        let (i, j) = ((k % SIDE) as i32, (k / SIDE) as i32);
        let mut most = 0.0f32;
        for (di, dj) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            let (ni, nj) = (i + di, j + dj);
            if (0..SIDE as i32).contains(&ni) && (0..SIDE as i32).contains(&nj) {
                let n = nj as usize * SIDE + ni as usize;
                if water[n] {
                    most = most.max(cave[n]);
                }
            }
        }
        let [x, z] = block(k % SIDE, k / SIDE);
        d[k][3] = match terrain.column(x, z) {
            Some(c) => {
                caved = true;
                crate::cave::pack_ground(most, c.ground_top + 1)
            }
            None => crate::cave::pack(most, most),
        };
    }
    caved
}

/// The falls on a map (`WaterMap::d` and `falls`), from its columns: which hold water (`water`), the game's running
/// water (`flowing`), their water's surface and their entries `a` (the depth third).
fn falls_of(origin: [i32; 2], water: &[bool], flowing: &[bool], surface: &[f32], a: &[[f32; 4]]) -> (Vec<[f32; 4]>, Vec<MapFall>) {
    let side = SIDE as i32;
    let n = water.len();
    let at = |i: i32, j: i32| (j * side + i) as usize;
    let inside = |i: i32, j: i32| (0..side).contains(&i) && (0..side).contains(&j);
    const ROUND: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let mut d = vec![[0.0f32; 4]; n];
    // the falling columns: the game's running water standing a block and a half or more, beside water a block or
    // more lower (its water pours over to it); how far it drops, and the level its water lands at (the lowest beside)
    let mut fall = vec![None::<(f32, f32)>; n];
    for j in 0..side {
        for i in 0..side {
            let k = at(i, j);
            let depth = a[k][2];
            if !water[k] || !flowing[k] || depth < 1.5 {
                continue;
            }
            let lowest = ROUND
                .iter()
                .filter(|(di, dj)| inside(i + di, j + dj) && water[at(i + di, j + dj)])
                .map(|(di, dj)| surface[at(i + di, j + dj)])
                .fold(f32::INFINITY, f32::min);
            if surface[k] - lowest >= 1.0 {
                fall[k] = Some((surface[k] - lowest, lowest));
            }
        }
    }
    // where each lands: the water beside it at about its bed's level, churned, the churn spreading over that water
    // and fading, the further the bigger the fall; a fall's own column a lip, the water just above running to it
    let mut sources: Vec<(i32, i32, f32, f32)> = Vec::new();
    for j in 0..side {
        for i in 0..side {
            let k = at(i, j);
            let Some((drop, landing)) = fall[k] else { continue };
            d[k][1] = 1.0;
            d[k][2] = d[k][2].max(drop);
            for (di, dj) in ROUND {
                let (ni, nj) = (i + di, j + dj);
                if !inside(ni, nj) {
                    continue;
                }
                let k2 = at(ni, nj);
                if !water[k2] {
                    continue;
                }
                // (a cascade's next fall may be what it lands on: its top churned white, not a still step)
                if fall[k2].is_none() && (surface[k2] - surface[k]).abs() < 0.5 {
                    d[k2][1] = d[k2][1].max(0.5);
                } else if surface[k2] < landing + 0.6 {
                    sources.push((ni, nj, drop, surface[k2]));
                }
            }
        }
    }
    for &(si, sj, drop, level) in &sources {
        let strength = 0.6 + 0.4 * crate::env::smoothstep(1.0, 10.0, drop);
        let r = (1.5 + 0.35 * drop).min(6.0);
        let reach = r.ceil() as i32 + 1;
        for dj in -reach..=reach {
            for di in -reach..=reach {
                let (i, j) = (si + di, sj + dj);
                if !inside(i, j) {
                    continue;
                }
                let k = at(i, j);
                if !water[k] || (surface[k] - level).abs() > 1.2 {
                    continue;
                }
                let churn = strength * (-((di * di + dj * dj) as f32) / (r * r)).exp();
                if churn > d[k][0] {
                    d[k][0] = churn;
                    d[k][2] = d[k][2].max(drop);
                }
            }
        }
    }
    // the falls one by one: the falling columns side by side (any way round) as one, landing where its columns do
    let mut falls = Vec::new();
    let mut seen = vec![false; n];
    for start in 0..n {
        if fall[start].is_none() || seen[start] {
            continue;
        }
        let (mut sum, mut count, mut drop) = ([0.0f32; 3], 0.0f32, 0.0f32);
        let mut group = vec![start];
        seen[start] = true;
        while let Some(k) = group.pop() {
            let (i, j) = ((k % SIDE) as i32, (k / SIDE) as i32);
            let (h, landing) = fall[k].unwrap_or((0.0, 0.0));
            sum = [sum[0] + i as f32 + 0.5, sum[1] + landing, sum[2] + j as f32 + 0.5];
            count += 1.0;
            drop = drop.max(h);
            for dj in -1..=1 {
                for di in -1..=1 {
                    let (ni, nj) = (i + di, j + dj);
                    if inside(ni, nj) && fall[at(ni, nj)].is_some() && !seen[at(ni, nj)] {
                        seen[at(ni, nj)] = true;
                        group.push(at(ni, nj));
                    }
                }
            }
        }
        falls.push(MapFall {
            foot: [origin[0] as f32 + sum[0] / count, sum[1] / count, origin[1] as f32 + sum[2] / count],
            drop,
            width: count,
        });
    }
    (d, falls)
}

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
        let mut unread = vec![false; n];
        let mut flowing = vec![false; n];
        let mut under: Vec<Option<crate::motes::Covered>> = vec![None; n];
        let mut tints = vec![[PLAIN_TINT[0], PLAIN_TINT[1], PLAIN_TINT[2], 0.45]; n];
        let (mut tint_sum, mut tinted) = ([0.0f32; 3], 0usize);
        for j in 0..SIDE {
            for i in 0..SIDE {
                let [x, z] = block(i, j);
                let k = at(i, j);
                let Some(c) = terrain.column(x, z) else {
                    unread[k] = true;
                    continue;
                };
                if c.water {
                    water[k] = true;
                    flowing[k] = c.flowing;
                    wet = true;
                    surface[k] = c.ground_top as f32 + SURFACE;
                    floor[k] = terrain.bed(x, z).map_or(f32::NAN, |b| b as f32 + 1.0);
                    let tint = terrain.water_tint(x, z).unwrap_or(PLAIN_TINT);
                    tints[k] = [tint[0], tint[1], tint[2], terrain.bed_light(x, z).unwrap_or(0.45)];
                    (0..3).for_each(|i| tint_sum[i] += tint[i]);
                    tinted += 1;
                } else {
                    under[k] = terrain.covered(x, z);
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
        // water under something (a lily pad, an overhang): water still, where it reaches open water at its level
        // through more water under something (the sea under a ledge, however far in among its pillars; not a pool in
        // a cave under the land), and never shore
        let mut reached: std::collections::VecDeque<usize> = (0..n).filter(|k| water[*k]).collect();
        while let Some(k) = reached.pop_front() {
            let (i, j) = ((k % SIDE) as i32, (k / SIDE) as i32);
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (ni, nj) = (i + di, j + dj);
                if !(0..SIDE as i32).contains(&ni) || !(0..SIDE as i32).contains(&nj) {
                    continue;
                }
                let k2 = at(ni as usize, nj as usize);
                let Some(cover) = under[k2].filter(|_| !water[k2]) else { continue };
                let level = cover.top as f32 + SURFACE;
                if (surface[k] - level).abs() >= 0.05 {
                    continue;
                }
                let [x, z] = block(ni as usize, nj as usize);
                water[k2] = true;
                flowing[k2] = cover.flowing;
                surface[k2] = level;
                top[k2] = f32::NAN;
                soft[k2] = false;
                floor[k2] = cover.bed.map_or(f32::NAN, |b| b as f32 + 1.0);
                let tint = terrain.water_tint(x, z).unwrap_or(PLAIN_TINT);
                tints[k2] = [tint[0], tint[1], tint[2], cover.bed_light];
                (0..3).for_each(|i| tint_sum[i] += tint[i]);
                tinted += 1;
                reached.push_back(k2);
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
        // (the game's flowing water with no current known for it: running downhill, toward its lowest neighbour, and
        // rough, as a cascade's steps are; on the flat, barely)
        for j in 0..SIDE {
            for i in 0..SIDE {
                let k = at(i, j);
                if !water[k] || !flowing[k] || runs[k].is_some() {
                    continue;
                }
                let (mut way, mut drop) = ([0.0f32; 2], 0.0f32);
                for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                    let (ni, nj) = (i as i32 + di, j as i32 + dj);
                    if (0..SIDE as i32).contains(&ni) && (0..SIDE as i32).contains(&nj) {
                        let k2 = at(ni as usize, nj as usize);
                        let fall = if water[k2] { surface[k] - surface[k2] } else { 0.0 };
                        if fall > drop + 0.01 {
                            let len = ((di * di + dj * dj) as f32).sqrt();
                            (way, drop) = ([di as f32 / len, dj as f32 / len], fall);
                        }
                    }
                }
                runs[k] = Some(if drop > 0.0 { [way[0] * 1.8, way[1] * 1.8, 0.8] } else { [0.1, 0.0, 0.3] });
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
        // running water's breadth (in place of the fetch it has no use for): twice the furthest it lies from a bank
        // anywhere within a dozen blocks, so a river forty blocks across looks a river, and a brook a brook
        {
            const R: i32 = 12;
            let half: Vec<f32> = (0..n).map(|k| if water[k] && runs[k].is_some() { a[k][1].max(0.0) } else { 0.0 }).collect();
            let n_side = SIDE as i32;
            let mut rows = vec![0.0f32; n];
            for j in 0..n_side {
                for i in 0..n_side {
                    let mut m = 0.0f32;
                    for d in (i - R).max(0)..=(i + R).min(n_side - 1) {
                        m = m.max(half[(j * n_side + d) as usize]);
                    }
                    rows[(j * n_side + i) as usize] = m;
                }
            }
            for j in 0..n_side {
                for i in 0..n_side {
                    let k = (j * n_side + i) as usize;
                    if water[k] && runs[k].is_some() {
                        let mut m = 0.0f32;
                        for d in (j - R).max(0)..=(j + R).min(n_side - 1) {
                            m = m.max(rows[(d * n_side + i) as usize]);
                        }
                        a[k][3] = 2.0 * m;
                    }
                }
            }
        }
        // the columns nothing was read of, where the map has still water: the open sea at its commonest level (the
        // shaders draw it only over the game's own water at that level, so an unread bit of land stays as it is)
        let mut levels: Vec<(i32, usize)> = Vec::new();
        for k in 0..n {
            if still[k] {
                let y = (surface[k] * 9.0).round() as i32;
                match levels.iter_mut().find(|(l, _)| *l == y) {
                    Some((_, count)) => *count += 1,
                    None => levels.push((y, 1)),
                }
            }
        }
        let commonest = levels.iter().max_by_key(|(_, count)| *count).map(|&(sea, _)| sea as f32 / 9.0);
        if let Some(sea) = commonest {
            for k in 0..n {
                if unread[k] {
                    a[k] = [sea, SHORE_REACH, 12.0, FETCH_MAX];
                    b[k] = [FETCH_MAX, 1.0, 0.0, kind::GUESSED];
                }
            }
        }
        let tint = if tinted == 0 { PLAIN_TINT } else { tint_sum.map(|t| t / tinted as f32) };
        // (the land carrying its nearest water's tint and bed out a couple of columns, so the shaders' blend has no
        // seam at the water's edge)
        let mut filled = water.clone();
        for _ in 0..2 {
            let before = (tints.clone(), filled.clone());
            for j in 0..SIDE {
                for i in 0..SIDE {
                    let k = at(i, j);
                    if before.1[k] {
                        continue;
                    }
                    for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                        let (ni, nj) = (i as i32 + di, j as i32 + dj);
                        if (0..SIDE as i32).contains(&ni) && (0..SIDE as i32).contains(&nj) && before.1[at(ni as usize, nj as usize)] {
                            tints[k] = before.0[at(ni as usize, nj as usize)];
                            filled[k] = true;
                            break;
                        }
                    }
                }
            }
        }
        for k in 0..n {
            if unread[k] {
                tints[k] = [tint[0], tint[1], tint[2], 0.45];
            }
        }
        let (mut d, falls) = falls_of(origin, &water, &flowing, &surface, &a);
        let caved = caves(&mut d, terrain, &water, &surface, &a, &under, &block);
        let mut map = Self { origin, a, b, c: tints, d, falls, wet, caved, tint, sea: commonest, finds: Vec::new() };
        map.finds = crate::beach::finds(&map, terrain);
        map
    }

    /// Column `x z`'s entries, if it is on the map.
    /// How many columns the map holds of still water, running water, soft and hard shore, land away from the water,
    /// unread columns taken for the open sea, and unknown (nothing read, no sea to take it for).
    pub fn columns(&self) -> Columns {
        let mut c = Columns::default();
        for (a, b) in self.a.iter().zip(&self.b) {
            let kind = b[3];
            if kind == kind::GUESSED {
                c.guessed += 1;
            } else if kind == kind::STILL {
                c.still += 1;
            } else if kind == kind::RUNNING {
                c.running += 1;
            } else if kind == kind::SOFT {
                c.soft += 1;
            } else if kind == kind::HARD {
                c.hard += 1;
            } else if a[0] > -1000.0 {
                c.land += 1;
            } else {
                c.unknown += 1;
            }
        }
        c
    }

    /// What the map holds at column `[x, z]`, in words (none off the map), as `columns` counts it.
    pub fn describe(&self, x: i32, z: i32) -> Option<&'static str> {
        let (a, b) = self.at(x, z)?;
        let kind = b[3];
        Some(if kind == kind::GUESSED {
            "nothing read, taken for open sea"
        } else if kind == kind::STILL {
            "still water"
        } else if kind == kind::RUNNING {
            "running water"
        } else if kind == kind::SOFT {
            "soft shore"
        } else if kind == kind::HARD {
            "hard shore"
        } else if a[0] > -1000.0 {
            "land near water"
        } else {
            "far from water or unread"
        })
    }

    pub fn at(&self, x: i32, z: i32) -> Option<([f32; 4], [f32; 4])> {
        let (i, j) = (x - self.origin[0], z - self.origin[1]);
        (0..SIDE as i32).contains(&i).then_some(())?;
        (0..SIDE as i32).contains(&j).then_some(())?;
        let k = j as usize * SIDE + i as usize;
        Some((self.a[k], self.b[k]))
    }

    /// Column `x z`'s tint and bed (`c`), if it is on the map.
    pub fn tint_at(&self, x: i32, z: i32) -> Option<[f32; 4]> {
        let (i, j) = (x - self.origin[0], z - self.origin[1]);
        (0..SIDE as i32).contains(&i).then_some(())?;
        (0..SIDE as i32).contains(&j).then_some(())?;
        Some(self.c[j as usize * SIDE + i as usize])
    }
}

/// Cells across the far map (`FarMap`), and blocks to a cell's side: 1024 blocks across, out past the render
/// distance most play at.
pub const FAR_SIDE: usize = 256;
pub const FAR_CELL: i32 = 4;
/// The far map is made round the player's block snapped to this many blocks: its cells keep their place in the world
/// as it is made again, so nothing drawn from them shifts as the player goes.
pub const FAR_SNAP: i32 = 64;

pub mod far_kind {
    /// Nothing read (no chunk loaded there).
    pub const UNKNOWN: f32 = 0.0;
    pub const LAND: f32 = 1.0;
    pub const STILL: f32 = 2.0;
    pub const RUNNING: f32 = 3.0;
}

/// The water out to the render distance, coarsely, for the water's look past the map (`WaterMap`): one column read
/// a cell, each saying its water's surface, how deep it is, its tint and bed, and whether it runs. So the water far
/// off is drawn as the water near is (dark out at sea, clear only where it is shallow), with no edge where the map
/// ends.
#[derive(Clone, Debug, PartialEq)]
pub struct FarMap {
    /// The block at the corner of cell (0, 0), row by row (z then x).
    pub origin: [i32; 2],
    /// Surface y (the top of the water; land: its top, -1e4 nothing read), depth, the tint packed
    /// (`r << 16 | g << 8 | b`, each 0 to 255, as an exact f32), and `drop * 256 + kind * 16 + bed lightness * 15`
    /// (`drop`: for running water, how many blocks it falls to its lowest wet neighbour, 0 to 15).
    pub cells: Vec<[f32; 4]>,
    /// Cells of water on it.
    pub water: usize,
}

impl FarMap {
    /// The corner of the far map made round block `centre`.
    pub fn origin_for(centre: [i32; 2]) -> [i32; 2] {
        let half = FAR_SIDE as i32 * FAR_CELL / 2;
        let snap = |v: i32| v.div_euclid(FAR_SNAP) * FAR_SNAP;
        [snap(centre[0]) - half, snap(centre[1]) - half]
    }

    /// The far map round block `centre`, from the world's loaded chunks (`tint`: the biome's water tint at a block).
    pub fn build<W: crate::scan::World + ?Sized>(world: &W, classes: &[u8], centre: [i32; 2], tint: &dyn Fn([i32; 3]) -> Option<[f32; 3]>) -> Self {
        let origin = Self::origin_for(centre);
        let mut cells = vec![[-1.0e4, 0.0, 0.0, far_kind::UNKNOWN * 16.0]; FAR_SIDE * FAR_SIDE];
        // (cells whose water is under something, and their land as it would be without it)
        let mut under: Vec<Option<[f32; 4]>> = vec![None; FAR_SIDE * FAR_SIDE];
        let mut wet = 0;
        let pack = |rgb: [f32; 3]| {
            let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
            (c(rgb[0]) << 16 | c(rgb[1]) << 8 | c(rgb[2])) as f32
        };
        // (the water a column holds: its own, or under a lily pad or a ledge)
        let water_of = |[x, z]: [i32; 2]| -> Option<(crate::scan::ColumnRead, Option<(i32, Option<i32>, f32, bool)>)> {
            if world.top([x, z]) <= world.bottom() {
                return None;
            }
            let read = crate::scan::column_at(world, classes, [x, z])?;
            let water = if read.water {
                Some((read.ground_top, read.bed, if read.bed.is_some() { bed_light_of(read.bed_ground) } else { 0.45 }, read.flowing))
            } else {
                covered_at(world, classes, [x, z], &read).map(|c| (c.top, c.bed, c.bed_light, c.flowing))
            };
            Some((read, water))
        };
        for j in 0..FAR_SIDE {
            for i in 0..FAR_SIDE {
                let corner = [origin[0] + i as i32 * FAR_CELL, origin[1] + j as i32 * FAR_CELL];
                let middle = [corner[0] + FAR_CELL / 2, corner[1] + FAR_CELL / 2];
                let Some((read, mut water)) = water_of(middle) else { continue };
                // (dry in its middle: the rest of the cell, two blocks apart, so a stream two blocks wide anywhere in
                // it is found)
                let mut at = middle;
                if water.is_none() {
                    for off in [[0, 0], [FAR_CELL / 2, 0], [0, FAR_CELL / 2]] {
                        let there = [corner[0] + off[0], corner[1] + off[1]];
                        if let Some((_, Some(w))) = water_of(there) {
                            (water, at) = (Some(w), there);
                            break;
                        }
                    }
                }
                let [x, z] = at;
                let k = j * FAR_SIDE + i;
                if water.is_some() {
                    let here = if at == middle { Some(read) } else { crate::scan::column_at(world, classes, at) };
                    if let Some(r) = here.filter(|r| !r.water) {
                        under[k] = Some([r.ground_top as f32 + 1.0, 0.0, 0.0, far_kind::LAND * 16.0]);
                    }
                }
                cells[k] = match water {
                    Some((top, bed, light, flowing)) => {
                        wet += 1;
                        let surface = top as f32 + SURFACE;
                        let depth = bed.map_or(24.0, |b| (surface - (b + 1) as f32).max(0.1));
                        let kind = if flowing { far_kind::RUNNING } else { far_kind::STILL };
                        [surface, depth, pack(tint([x, top, z]).unwrap_or(PLAIN_TINT)), kind * 16.0 + (light * 15.0).round()]
                    }
                    None => [read.ground_top as f32 + 1.0, 0.0, 0.0, far_kind::LAND * 16.0],
                };
            }
        }
        // (water under something is water only where it reaches open water at its level through more water under
        // something, as in `WaterMap::build`: the sea under a ledge, not a pool in a cave under the land)
        let mut reached = vec![false; cells.len()];
        let mut queue: std::collections::VecDeque<usize> = (0..cells.len()).filter(|k| under[*k].is_none() && cells[*k][3] >= far_kind::STILL * 16.0).collect();
        queue.iter().for_each(|k| reached[*k] = true);
        while let Some(k) = queue.pop_front() {
            let (i, j) = ((k % FAR_SIDE) as i32, (k / FAR_SIDE) as i32);
            for (di, dj) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (ni, nj) = (i + di, j + dj);
                let side = 0..FAR_SIDE as i32;
                if !side.contains(&ni) || !side.contains(&nj) {
                    continue;
                }
                let n = nj as usize * FAR_SIDE + ni as usize;
                if !reached[n] && under[n].is_some() && (cells[n][0] - cells[k][0]).abs() < 0.05 {
                    reached[n] = true;
                    queue.push_back(n);
                }
            }
        }
        for k in 0..cells.len() {
            if let Some(land) = under[k].filter(|_| !reached[k]) {
                cells[k] = land;
                wet -= 1;
            }
        }
        // (running water falls across its cells, a stream down a mountain a block or more a block: how far each
        // falls to its lowest neighbour of running or still water, so its surface is known anywhere between)
        let level = |i: i32, j: i32| -> Option<f32> {
            let side = 0..FAR_SIDE as i32;
            if !side.contains(&i) || !side.contains(&j) {
                return None;
            }
            let c = cells[j as usize * FAR_SIDE + i as usize];
            (c[3] >= far_kind::STILL * 16.0).then_some(c[0])
        };
        let mut drops = vec![0.0f32; cells.len()];
        for j in 0..FAR_SIDE as i32 {
            for i in 0..FAR_SIDE as i32 {
                let k = j as usize * FAR_SIDE + i as usize;
                if (cells[k][3] / 16.0).floor() != far_kind::RUNNING {
                    continue;
                }
                let mut low = cells[k][0];
                for (di, dj) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    if let Some(l) = level(i + di, j + dj) {
                        low = low.min(l);
                    }
                }
                drops[k] = (cells[k][0] - low).ceil().clamp(0.0, 15.0);
            }
        }
        for (c, drop) in cells.iter_mut().zip(drops) {
            c[3] += drop * 256.0;
        }
        Self { origin, cells, water: wet }
    }

    /// Cell `[i, j]`'s surface, depth, tint (0 to 1), kind and bed lightness, if it is on the map.
    #[cfg(test)]
    pub fn cell(&self, [i, j]: [usize; 2]) -> Option<(f32, f32, [f32; 3], f32, f32)> {
        let c = self.cells.get(j * FAR_SIDE + i).filter(|_| i < FAR_SIDE)?;
        let rgb = c[2] as u32;
        let packed = c[3] as u32;
        let kind = (packed >> 4 & 15) as f32;
        Some((c[0], c[1], [(rgb >> 16 & 0xFF) as f32 / 255.0, (rgb >> 8 & 0xFF) as f32 / 255.0, (rgb & 0xFF) as f32 / 255.0], kind, (packed & 15) as f32 / 15.0))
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

    /// Stone to y 60 everywhere; a stream two blocks wide (x 0 and 1 of every 64, the side of its cells away from
    /// their middle columns) with its water at 61; a pond at x 32 to 40, z 0 to 8, with a lily pad on it at x 34 z 2.
    struct Brook;
    impl crate::scan::World for Brook {
        fn block(&self, [x, y, z]: [i32; 3]) -> u32 {
            let stream = x.rem_euclid(64) < 2;
            let pond = (32..40).contains(&x) && (0..8).contains(&z);
            match y {
                ..=60 => 1,
                61 if stream || pond => 2,
                62 if x == 34 && z == 2 => 3,
                _ => 0,
            }
        }
        fn biome(&self, _: [i32; 3]) -> Option<u16> {
            None
        }
        fn top(&self, _: [i32; 2]) -> i32 {
            64
        }
        fn bottom(&self) -> i32 {
            0
        }
    }

    /// The far map finds water anywhere two blocks wide in a cell, not only in its middle column, and under a lily pad.
    #[test]
    fn the_far_map_finds_a_narrow_stream() {
        let classes = [class::AIR, class::GROUND + crate::habitat::Ground::Stone as u8, class::WATER, class::SOLID];
        let far = FarMap::build(&Brook, &classes, [0, 0], &|_| None);
        let cell = |x: i32, z: i32| far.cell([((x - far.origin[0]) / FAR_CELL) as usize, ((z - far.origin[1]) / FAR_CELL) as usize]).unwrap();
        for z in [-100, 0, 37, 200] {
            let (surface, depth, _, kind, _) = cell(0, z);
            assert_eq!(kind, far_kind::STILL, "the stream at z {z}");
            assert!((surface - (61.0 + SURFACE)).abs() < 1e-4 && (depth - SURFACE).abs() < 1e-3, "{surface} {depth}");
            assert_eq!(cell(8, z).3, far_kind::LAND);
        }
        assert_eq!(cell(32, 0).3, far_kind::STILL);
        assert_eq!(cell(36, 4).3, far_kind::STILL);
        // (the lily pad's cell, its middle column the pad's own: the water under it)
        assert_eq!(cell(34, 2).3, far_kind::STILL);
    }

    /// The sea (water from y 50 to 62 on stone) with a ledge over it at x 10 to 19: air at 63 and 64, rock from 65
    /// to 81 (as thick as one of James's cliffs over the sea).
    struct Ledge;
    impl crate::scan::World for Ledge {
        fn block(&self, [x, y, z]: [i32; 3]) -> u32 {
            let ledge = (10..20).contains(&x) && (0..8).contains(&z);
            match y {
                ..=49 => 1,
                50..=62 => 2,
                65..=81 if ledge => 1,
                _ => 0,
            }
        }
        fn biome(&self, _: [i32; 3]) -> Option<u16> {
            None
        }
        fn top(&self, _: [i32; 2]) -> i32 {
            90
        }
        fn bottom(&self) -> i32 {
            0
        }
    }

    /// The sea under a thick ledge is water at the sea's level, to the water map and the far map.
    #[test]
    fn the_sea_under_a_thick_ledge_is_water() {
        let classes = [class::AIR, class::GROUND + crate::habitat::Ground::Stone as u8, class::WATER];
        let read = crate::scan::column_at(&Ledge, &classes, [15, 4]).expect("a loaded column");
        assert!(!read.water && read.ground_top == 81, "{read:?}");
        let under = covered_at(&Ledge, &classes, [15, 4], &read).expect("the sea under the ledge");
        assert_eq!(under.top, 62);
        let far = FarMap::build(&Ledge, &classes, [0, 0], &|_| None);
        let cell = far.cell([((14 - far.origin[0]) / FAR_CELL) as usize, ((2 - far.origin[1]) / FAR_CELL) as usize]).unwrap();
        assert_eq!(cell.3, far_kind::STILL);
        assert!((cell.0 - (62.0 + SURFACE)).abs() < 1e-4, "{cell:?}");
    }

    /// James's cliff over the sea: the sea west of x 10 (water 50 to 62 on stone); from x 10 to 39 a ledge over it
    /// (air at 63 and 64, rock 65 to 81), hollow inside (air at 72 to 74, x 12 to 37), on pillars two blocks square
    /// every eight; east of x 40 the land, solid to 81, with a pool in a cave under it at the sea's level (x 60 to 63,
    /// z 0 to 3: water at 62, air 63 to 65).
    struct Hollow;
    impl crate::scan::World for Hollow {
        fn block(&self, [x, y, z]: [i32; 3]) -> u32 {
            let pillar = (10..40).contains(&x) && x.rem_euclid(8) < 2 && z.rem_euclid(8) < 2;
            let pool = (60..64).contains(&x) && (0..4).contains(&z);
            match () {
                _ if y <= 49 => 1,
                _ if x < 10 => u32::from(y <= 62) * 2,
                _ if x < 40 && !pillar => match y {
                    ..=62 => 2,
                    63 | 64 | 72..=74 if (y < 72 || (12..38).contains(&x)) => 0,
                    65..=81 => 1,
                    _ => 0,
                },
                _ if x < 40 => u32::from(y <= 81),
                _ if pool && y == 62 => 2,
                _ if pool && (63..=65).contains(&y) => 0,
                _ => u32::from(y <= 81),
            }
        }
        fn biome(&self, _: [i32; 3]) -> Option<u16> {
            None
        }
        fn top(&self, _: [i32; 2]) -> i32 {
            90
        }
        fn bottom(&self) -> i32 {
            0
        }
    }

    /// James's cave spring (1957 1680): a source sealed in the cave's roof, and under the rock below it, with air over
    /// it, the stream it feeds. The stream is the column's water under cover, not nothing.
    #[test]
    fn the_water_under_a_spring_sealed_in_the_rock_is_found() {
        struct Spring;
        impl crate::scan::World for Spring {
            fn block(&self, [_x, y, _z]: [i32; 3]) -> u32 {
                match y {
                    62 | 63 | 73 => 2,
                    64..=66 | 76.. => 0,
                    _ => 1,
                }
            }
            fn biome(&self, _: [i32; 3]) -> Option<u16> {
                None
            }
            fn top(&self, _: [i32; 2]) -> i32 {
                90
            }
            fn bottom(&self) -> i32 {
                0
            }
        }
        let classes = [class::AIR, class::GROUND + crate::habitat::Ground::Stone as u8, class::WATER];
        let read = crate::scan::column_at(&Spring, &classes, [0, 0]).expect("a loaded column");
        assert!(!read.water && read.ground_top == 75, "{read:?}");
        let under = covered_at(&Spring, &classes, [0, 0], &read).expect("the stream under the rock");
        assert_eq!((under.top, under.bed), (63, Some(61)));
    }

    /// Under a hollow ledge, in among its pillars twenty blocks and more from the open sea, the water is the sea's,
    /// to the water map and the far map alike, with no shore (no foam) where it goes under; the pool in the cave
    /// under the land is not.
    #[test]
    fn the_sea_under_a_hollow_ledge_among_pillars_is_water_and_a_cave_pool_is_not() {
        let classes = [class::AIR, class::GROUND + crate::habitat::Ground::Stone as u8, class::WATER];
        let read = crate::scan::column_at(&Hollow, &classes, [30, 4]).expect("a loaded column");
        assert!(!read.water && read.ground_top == 81, "{read:?}");
        assert_eq!(covered_at(&Hollow, &classes, [30, 4], &read).expect("the sea under the hollow ledge").top, 62);
        let map = WaterMap::build(&Read::new(&Hollow, &classes, [30, 4]), [30, 4], [1.0, 0.0]);
        for x in [10, 20, 30, 37] {
            let (a, b) = map.at(x, 4).unwrap();
            assert_eq!(b[3], kind::STILL, "{x}: {a:?} {b:?}");
            assert!((a[0] - (62.0 + SURFACE)).abs() < 1e-4, "{x}: {a:?}");
        }
        // (no shore where the sea goes under the ledge: well out from any, but by the pillars and the land)
        assert!(map.at(9, 4).unwrap().0[1] > 1.5 && map.at(10, 4).unwrap().0[1] > 1.5, "{:?} {:?}", map.at(9, 4), map.at(10, 4));
        // (the cave's pool: land)
        assert_ne!(map.at(61, 1).unwrap().1[3], kind::STILL);
        let far = FarMap::build(&Hollow, &classes, [30, 4], &|_| None);
        let cell = |x: i32, z: i32| far.cell([((x - far.origin[0]) / FAR_CELL) as usize, ((z - far.origin[1]) / FAR_CELL) as usize]).unwrap();
        for x in [12, 22, 30, 36] {
            assert_eq!(cell(x, 4).3, far_kind::STILL, "{x}: {:?}", cell(x, 4));
        }
        assert_eq!(cell(60, 0).3, far_kind::LAND, "{:?}", cell(60, 0));
    }

    /// A stream running down a slope a block a block (x 0 to 63, z 0 to 7), each column's running water on stone.
    struct Steep;
    impl crate::scan::World for Steep {
        fn block(&self, [x, y, z]: [i32; 3]) -> u32 {
            let top = 100 - x.clamp(0, 63);
            let stream = (0..64).contains(&x) && (0..8).contains(&z);
            if y < top || (y == top && !stream) {
                1
            } else if y == top {
                2
            } else {
                0
            }
        }
        fn biome(&self, _: [i32; 3]) -> Option<u16> {
            None
        }
        fn top(&self, _: [i32; 2]) -> i32 {
            110
        }
        fn bottom(&self) -> i32 {
            0
        }
    }

    /// Running water down a slope keeps how far it falls across its cells, so its surface is known between them.
    #[test]
    fn the_far_map_knows_how_far_a_stream_falls() {
        let classes = [class::AIR, class::GROUND + crate::habitat::Ground::Stone as u8, class::FLOWING];
        let far = FarMap::build(&Steep, &classes, [0, 0], &|_| None);
        let i = ((20 - far.origin[0]) / FAR_CELL) as usize;
        let j = ((4 - far.origin[1]) / FAR_CELL) as usize;
        let (surface, _, _, kind, _) = far.cell([i, j]).unwrap();
        assert_eq!(kind, far_kind::RUNNING);
        assert!((surface - (78.0 + SURFACE)).abs() < 1e-4, "{surface}");
        let drop = (far.cells[j * FAR_SIDE + i][3] as u32 >> 8) as f32;
        assert!((4.0..=5.0).contains(&drop), "the stream falls four blocks a cell: {drop}");
        // (still water and land keep none)
        assert_eq!(far.cells[j * FAR_SIDE + i + 30][3] as u32 >> 8, 0);
    }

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
        // (the stream: running, its current east; three blocks across, its breadth where the sea's fetch would be)
        let (a, b) = map.at(0, -19).unwrap();
        assert!(b[3] == kind::RUNNING && (b[0] - 1.2).abs() < 0.01 && (a[3] - 3.0).abs() < 0.01, "{a:?} {b:?}");
        // (with the wind blowing along the shore the fetch at the edge is the sea's breadth still, but a column just
        // off the stream's bank has none of it)
        let along = WaterMap::build(&Coast, [0, 0], [1.0, 0.0]);
        assert!(along.at(0, 12).unwrap().0[3] > 50.0);
    }

    /// The coast of `Coast` (sea, beach, the stream), as blocks in chunks: what the client holds after a teleport,
    /// every chunk loaded and none of it read by the scan yet. Kelp on the sea's floor, grass tufts on the sand.
    struct Blocks {
        /// Chunks loaded (none: all of them).
        loaded: Option<Vec<[i32; 2]>>,
    }
    // block states: 0 air, 1 water, 2 sand, 3 stone, 4 kelp (water to the classes), 5 a grass tuft
    fn classes() -> Vec<u8> {
        vec![class::AIR, class::WATER, class::GROUND + crate::habitat::Ground::Sand as u8, class::SOLID, class::WATER, class::PLANT]
    }
    impl crate::scan::World for Blocks {
        fn block(&self, [x, y, z]: [i32; 3]) -> u32 {
            if !self.is_loaded([x, z]) {
                return 0;
            }
            let water = z >= 10 || (-20..-17).contains(&z);
            let bed = Coast.bed(x, z).unwrap();
            if y <= bed - 1 {
                3
            } else if y == bed {
                2
            } else if water && y <= 62 {
                if y == bed + 1 && x % 3 == 0 { 4 } else { 1 }
            } else if !water && y == 61 {
                2
            } else if !water && y == 62 {
                // (the sand's top at 62, a tuft on every fourth column)
                2
            } else if !water && y == 63 && x % 4 == 0 {
                5
            } else {
                0
            }
        }
        fn biome(&self, _pos: [i32; 3]) -> Option<u16> {
            Some(0)
        }
        fn top(&self, column: [i32; 2]) -> i32 {
            if self.is_loaded(column) { 80 } else { self.bottom() }
        }
        fn bottom(&self) -> i32 {
            0
        }
    }
    impl Blocks {
        fn is_loaded(&self, [x, z]: [i32; 2]) -> bool {
            self.loaded.as_ref().is_none_or(|l| l.contains(&[x >> 4, z >> 4]))
        }
    }

    /// A column read on its own is the column the scan reads.
    #[test]
    fn a_column_read_on_its_own_is_the_scans() {
        let world = Blocks { loaded: None };
        for chunk in [[0, 0], [0, -2], [-1, 1], [3, 4]] {
            let info = crate::scan::scan_chunk(&world, &classes(), &classes(), chunk, &mut |_, _| crate::scan::BiomeFacts {
                habitat: crate::habitat::habitat("minecraft:beach"),
                grass: 0,
                foliage: 0,
            }, 7);
            for dz in 0..16 {
                for dx in 0..16 {
                    let (x, z) = (chunk[0] * 16 + dx, chunk[1] * 16 + dz);
                    let c = info.column(x, z);
                    let read = crate::scan::column_at(&world, &classes(), [x, z]).expect("a loaded column");
                    assert_eq!(read.ground_top, i32::from(info.ground_top[c]), "{x} {z}");
                    assert_eq!(read.ground, info.ground[c], "{x} {z}");
                    assert_eq!(read.water, info.flags[c] & crate::scan::COLUMN_WATER != 0, "{x} {z}");
                    assert_eq!(read.flowing, info.flags[c] & crate::scan::COLUMN_FLOWING != 0, "{x} {z}");
                    let bed = (info.bed[c] != crate::scan::NO_Y).then(|| i32::from(info.bed[c]));
                    assert_eq!(read.bed, bed, "{x} {z}");
                }
            }
        }
        assert_eq!(crate::scan::column_at(&Blocks { loaded: Some(Vec::new()) }, &classes(), [0, 0]), None);
    }

    /// Arriving at a coast, every chunk loaded and none of it scanned (a teleport): the first map made reads all of
    /// it, and is the map the coast makes.
    #[test]
    fn a_map_made_on_arriving_reads_the_whole_coast() {
        let world = Blocks { loaded: None };
        let read = Read::new(&world, &classes(), [0, 0]);
        let coverage = read.coverage();
        assert_eq!(coverage.read, coverage.columns, "{coverage:?}");
        assert_eq!(coverage.chunks_read, coverage.chunks, "{coverage:?}");
        assert_eq!(coverage.chunks, 64);
        let map = WaterMap::build(&read, [0, 0], [0.0, -1.0]);
        let columns = map.columns();
        // (sand far from the water carries no level: "unknown" to the shaders, though it was read)
        assert!(columns.still > 7000 && columns.guessed == 0, "{columns:?}");
        // (Coast with no current on its stream, which the blocks don't carry: the same map, column for column)
        assert_eq!(map, WaterMap::build(&NoCurrent, [0, 0], [0.0, -1.0]), "the map read from the blocks is the coast's own");
    }

    /// `Coast` without Ranges' current.
    struct NoCurrent;
    impl Terrain for NoCurrent {
        fn column(&self, x: i32, z: i32) -> Option<Column> {
            Coast.column(x, z)
        }
        fn bed(&self, x: i32, z: i32) -> Option<i32> {
            Coast.bed(x, z)
        }
        // (its bed sand, as the blocks have it)
        fn bed_light(&self, x: i32, z: i32) -> Option<f32> {
            self.column(x, z).filter(|c| c.water).map(|_| bed_light_of(class::GROUND + crate::habitat::Ground::Sand as u8))
        }
    }

    /// Half the chunks not loaded yet: the map says how much it read, and the unread columns where the sea is are
    /// taken for open sea at its level (for the shaders to draw only over the game's own water there).
    #[test]
    fn unread_columns_are_counted_and_taken_for_the_open_sea() {
        let loaded: Vec<[i32; 2]> = (-4..4).flat_map(|cz| (-4..0).map(move |cx| [cx, cz])).collect();
        let world = Blocks { loaded: Some(loaded) };
        let read = Read::new(&world, &classes(), [0, 0]);
        let coverage = read.coverage();
        assert_eq!((coverage.read, coverage.chunks_read, coverage.chunks), (coverage.columns / 2, 32, 64), "{coverage:?}");
        let map = WaterMap::build(&read, [0, 0], [0.0, -1.0]);
        let columns = map.columns();
        assert_eq!(columns.guessed, coverage.columns / 2, "{columns:?}");
        let (a, b) = map.at(20, 30).unwrap();
        assert_eq!(b[3], kind::GUESSED);
        assert!((a[0] - (62.0 + SURFACE)).abs() < 1e-4, "{a:?}");
        // (read columns are as they were)
        assert_eq!(map.at(-20, 30).unwrap().1[3], kind::STILL);
        // (and with no water read at all, nothing is taken for sea)
        let dry = WaterMap::build(&Read::new(&Blocks { loaded: Some(Vec::new()) }, &classes(), [0, 0]), [0, 0], [0.0, -1.0]);
        assert_eq!(dry.columns().guessed, 0);
        assert!(!dry.wet);
    }

    /// A river twenty blocks wide winding east (its middle at `bend_middle`), its water at 59 to 62 over a sand bed
    /// that deepens to the middle; stone land to 63 either side. Only the chunks in `loaded` are there.
    struct Bend {
        loaded: std::collections::HashSet<[i32; 2]>,
    }
    fn bend_middle(x: f64) -> f64 {
        10.0 * (x / 37.0).sin() + 3.0 * (x / 13.0).sin()
    }
    /// How far a column is off the river's middle, 0 to 1 at its banks (more off it).
    fn bend_off(x: i32, z: i32) -> f64 {
        (f64::from(z) + 0.5 - bend_middle(f64::from(x) + 0.5)).abs() / 10.0
    }
    /// Ranges' current at a column of the river: along it, fastest in the middle, rougher here and there.
    fn bend_flow(x: i32, z: i32) -> Option<[f32; 3]> {
        let off = bend_off(x, z);
        (off < 1.0).then(|| {
            let x = f64::from(x) + 0.5;
            let slope = 10.0 / 37.0 * (x / 37.0).cos() + 3.0 / 13.0 * (x / 13.0).cos();
            let len = slope.hypot(1.0);
            let speed = 0.3 + 1.6 * (1.0 - off * off);
            [(speed / len) as f32, (speed * slope / len) as f32, (0.2 + 0.3 * (x / 9.0).sin().powi(2)) as f32]
        })
    }
    impl crate::scan::World for Bend {
        fn block(&self, [x, y, z]: [i32; 3]) -> u32 {
            if !self.loaded.contains(&[x >> 4, z >> 4]) {
                return 0;
            }
            let off = bend_off(x, z);
            if off < 1.0 {
                let bed = 61 - (4.0 * (1.0 - off * off)).floor() as i32;
                match y {
                    _ if y < bed => 3,
                    _ if y == bed => 2,
                    ..=62 => 1,
                    _ => 0,
                }
            } else if y <= 63 {
                3
            } else {
                0
            }
        }
        fn biome(&self, _pos: [i32; 3]) -> Option<u16> {
            Some(0)
        }
        fn top(&self, [x, z]: [i32; 2]) -> i32 {
            if self.loaded.contains(&[x >> 4, z >> 4]) { 80 } else { self.bottom() }
        }
        fn bottom(&self) -> i32 {
            0
        }
    }
    /// The map's land as the mod reads it (lib.rs's `Shore`): the columns read, and the current as `flow` has it.
    struct Heard<'a> {
        read: &'a Read,
        flow: &'a dyn Fn(f64, f64) -> Option<[f32; 3]>,
    }
    impl Terrain for Heard<'_> {
        fn column(&self, x: i32, z: i32) -> Option<crate::motes::Column> {
            self.read.column(x, z)
        }
        fn bed(&self, x: i32, z: i32) -> Option<i32> {
            self.read.bed(x, z)
        }
        fn bed_light(&self, x: i32, z: i32) -> Option<f32> {
            self.read.bed_light(x, z)
        }
        fn covered(&self, x: i32, z: i32) -> Option<crate::motes::Covered> {
            self.read.covered(x, z)
        }
        fn flow(&self, x: f64, z: f64) -> Option<[f32; 3]> {
            (self.flow)(x, z)
        }
    }

    /// James found a river's look start again as he went along it. Walking fifty blocks up `Bend`, chunks loading
    /// round him as he goes, Ranges asked again every ten blocks (and by Big Skies every seven, where he stands
    /// then), the map made again every four blocks (as often as it may be, the chunks changing): every column of the
    /// river the first map had, and every map after, holds the same in all of them, so the shaders (which read the
    /// world's columns and the time, nothing of where the map lies) draw it the same, only the time moving it. Read
    /// as it was (the point nearest of the lattice heard last), the current at those columns changed from map to map.
    #[test]
    fn a_river_reads_the_same_however_often_the_map_is_made_round_the_player_walking_along_it() {
        use std::collections::{HashMap, HashSet};
        const STEP: i32 = 4;
        const N: usize = 21;
        let lattice = |at: [i32; 2]| {
            let corner = [at[0] - 40, at[1] - 40];
            let points: Vec<_> = (0..N * N).map(|k| bend_flow(corner[0] + (k % N) as i32 * STEP, corner[1] + (k / N) as i32 * STEP)).collect();
            (corner, points)
        };
        let mut currents = crate::motes::Currents::default();
        let mut last: Option<([i32; 2], Vec<Option<[f32; 3]>>)> = None;
        let mut loaded = HashSet::new();
        let (mut asked, mut built) = (None::<[i32; 2]>, None::<[i32; 2]>);
        let mut maps = 0;
        let mut first: HashMap<[i32; 2], ([f32; 4], [f32; 4])> = HashMap::new();
        let mut first_then: HashMap<[i32; 2], [f32; 4]> = HashMap::new();
        let mut changed_then: HashSet<[i32; 2]> = HashSet::new();
        for step in 0..=52 {
            let here = [step, bend_middle(f64::from(step) + 0.5).floor() as i32 + 3];
            for cz in (here[1] >> 4) - 4..=(here[1] >> 4) + 4 {
                for cx in (here[0] >> 4) - 4..=(here[0] >> 4) + 4 {
                    loaded.insert([cx, cz]);
                }
            }
            let far = |a: Option<[i32; 2]>, d: i32| a.is_none_or(|a| (a[0] - here[0]).abs().max((a[1] - here[1]).abs()) >= d);
            let mut ask = |at: [i32; 2]| {
                let (corner, points) = lattice(at);
                currents.hear(corner, STEP, N, &points);
                last = Some((corner, points));
            };
            if far(asked, 10) {
                ask(here);
                asked = Some(here);
            } else if step % 7 == 0 {
                ask(here);
            }
            if !(far(built, 4)) {
                continue;
            }
            built = Some(here);
            maps += 1;
            let world = Bend { loaded: loaded.clone() };
            let read = Read::new(&world, &classes(), here);
            let now = WaterMap::build(&Heard { read: &read, flow: &|x, z| currents.at(x, z) }, here, [0.0, -1.0]);
            let (corner, points) = last.clone().unwrap();
            let nearest = move |x: f64, z: f64| {
                let (i, j) = (((x - f64::from(corner[0])) / f64::from(STEP)).round(), ((z - f64::from(corner[1])) / f64::from(STEP)).round());
                ((0.0..N as f64).contains(&i) && (0.0..N as f64).contains(&j)).then(|| points[j as usize * N + i as usize]).flatten()
            };
            let then = WaterMap::build(&Heard { read: &read, flow: &nearest }, here, [0.0, -1.0]);
            for x in -10..=36 {
                for z in -20..=20 {
                    if bend_off(x, z) >= 1.0 {
                        continue;
                    }
                    let (a, b) = now.at(x, z).unwrap();
                    assert_eq!(b[3], kind::RUNNING, "{x} {z}: {a:?} {b:?}");
                    let was = *first.entry([x, z]).or_insert((a, b));
                    // (all of it the same; but the breadth, within two dozen blocks of the map's edge, sees less of the
                    // river there, and may come out a little less)
                    let edge = (x - now.origin[0]).min(z - now.origin[1]).min(now.origin[0] + SIDE as i32 - 1 - x).min(now.origin[1] + SIDE as i32 - 1 - z);
                    let ([a0, a1, a2, breadth], [w0, w1, w2, was_breadth]) = (a, was.0);
                    assert_eq!(([a0, a1, a2], b), ([w0, w1, w2], was.1), "the river at {x} {z} changed when the map was made round {here:?}");
                    assert!(breadth == was_breadth || edge < 24 && (breadth - was_breadth).abs() < 0.5, "{x} {z} {here:?}: {breadth} {was_breadth}");
                    let (_, b) = then.at(x, z).unwrap();
                    let was = *first_then.entry([x, z]).or_insert(b);
                    if (0..3).any(|i| (was[i] - b[i]).abs() > 0.05) || was[3] != b[3] {
                        changed_then.insert([x, z]);
                    }
                }
            }
        }
        assert!(maps >= 12, "{maps}");
        assert!(first.len() > 800, "{}", first.len());
        // (as it was, a good part of them changed as the map was made again)
        assert!(changed_then.len() * 4 > first.len(), "{} of {}", changed_then.len(), first.len());
    }

    /// A fall: the game's falling water a block wide, seven blocks over its pool: its column a lip, the water above
    /// running to it, the pool churned where it lands and less further off, nothing churned away from it.
    #[test]
    fn a_fall_is_known_where_it_pours_over_and_where_it_lands() {
        struct Drop;
        impl Terrain for Drop {
            fn column(&self, x: i32, z: i32) -> Option<Column> {
                let water = |top, flowing| Some(Column { ground_top: top, ground: class::WATER, water: true, flowing });
                let land = |top| Some(Column { ground_top: top, ground: class::GROUND, water: false, flowing: false });
                match (x, z) {
                    (..=-1, 0) => water(70, true),
                    (..=-1, _) => land(72),
                    (0, 0) => water(70, true),
                    (0..=12, -5..=5) => water(63, false),
                    _ => land(66),
                }
            }
            fn bed(&self, x: i32, _z: i32) -> Option<i32> {
                Some(if x < 0 { 69 } else { 59 })
            }
        }
        let map = WaterMap::build(&Drop, [0, 0], [0.0, 0.0]);
        let d = |x: i32, z: i32| map.d[((z - map.origin[1]) as usize) * SIDE + (x - map.origin[0]) as usize];
        assert_eq!(d(0, 0)[1], 1.0, "the falling column is a lip");
        assert!((d(0, 0)[2] - 7.0).abs() < 0.01, "it drops seven blocks: {:?}", d(0, 0));
        assert_eq!(d(-1, 0)[1], 0.5, "the water above runs to it");
        assert!(d(1, 0)[0] > 0.8, "churned where it lands: {:?}", d(1, 0));
        assert!(d(3, 0)[0] > 0.05 && d(3, 0)[0] < d(1, 0)[0], "less further off: {:?}", d(3, 0));
        assert_eq!(d(11, 4)[0], 0.0, "none across the pool");
        assert_eq!(map.falls.len(), 1);
        let f = map.falls[0];
        assert!((f.foot[0] - 0.5).abs() < 0.01 && (f.foot[1] - (63.0 + SURFACE)).abs() < 0.01 && f.width == 1.0, "{f:?}");
        // (all of it under the open sky: lit as now, `caves`)
        assert!(map.d.iter().all(|d| crate::cave::unpack(d[3]) == (0.0, 0.0)), "under the sky");
    }

    /// James's cave fall (1957 1679, the caves' playtest): the game's falling water ten blocks down a shaft three wide
    /// into a cave, its pool running off under the rock (not on the map). Its lip is under the sky; its foot, a block
    /// over its bed, in a cave (the shaders shade its face between the two); the land beside it as its water's top.
    #[test]
    fn water_down_a_shaft_is_in_a_cave_at_its_foot() {
        struct Shaft;
        impl Terrain for Shaft {
            fn column(&self, x: i32, z: i32) -> Option<Column> {
                let land = |top| Some(Column { ground_top: top, ground: class::GROUND, water: false, flowing: false });
                match (x, z) {
                    (0, 0) => Some(Column { ground_top: 73, ground: class::FLOWING, water: true, flowing: true }),
                    (-1..=1, -3..=0) => land(62),
                    _ => land(75),
                }
            }
            fn bed(&self, _x: i32, _z: i32) -> Option<i32> {
                Some(62)
            }
            // (its water running off under the rock, a block down)
            fn covered(&self, x: i32, z: i32) -> Option<crate::motes::Covered> {
                ((0..=1).contains(&x) && (1..=4).contains(&z)).then_some(crate::motes::Covered { top: 61, bed: Some(60), bed_light: 0.4, flowing: true })
            }
        }
        let map = WaterMap::build(&Shaft, [0, 0], [0.0, 0.0]);
        let cave = |x: i32, z: i32| crate::cave::unpack(map.d[((z - map.origin[1]) as usize) * SIDE + (x - map.origin[0]) as usize][3]);
        let (lip, foot) = cave(0, 0);
        assert!(lip < 0.05 && foot > 0.95, "{lip} {foot}");
        assert_eq!(cave(0, -1).0, lip);
        assert_eq!(cave(9, 9), (0.0, 0.0), "away from the water");
        // the water under the rock: in a cave, at its own level
        let v = |x: i32, z: i32| map.d[((z - map.origin[1]) as usize) * SIDE + (x - map.origin[0]) as usize][3];
        assert_eq!(crate::cave::pool(v(1, 3)), Some(61));
        assert_eq!(cave(1, 3), (1.0, 1.0));
        assert_eq!(crate::cave::pool(v(0, 0)), None);
        // the land: its ground's y (the water far under it is a cave's), none on the water's own column
        assert_eq!((crate::cave::ground(v(9, 9)), crate::cave::ground(v(0, -1)), crate::cave::ground(v(0, 0))), (Some(76), Some(63), None));
        assert!(map.caved);
    }

}
