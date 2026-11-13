//! Continents: a world of large continents in an ocean, made rivers first, for Ranges' `ranges:continents` density
//! function. The map is laid out in tiles 256 km square (tile.rs), each the same wherever generation starts, made on
//! first use and shared by every thread. At each column it gives the terrain's height and vanilla's five climate
//! values, and the rivers' channels, banks and water, to the block.

pub mod arch;
pub mod cirque;
pub mod landform;
pub mod ops;
pub mod surface;
pub mod tile;

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};
use tile::{N, SIZE, Tile};

/// How far past a river's water its walls, banks and quiet ground (no landforms laid over the map) reach, blocks.
pub const REACH: f64 = 160.0;
/// The ground stays the map's within QUIET.0 blocks of a river's water, its landforms in full past QUIET.1.
const QUIET: (f64, f64) = (14.0, 150.0);
/// Where tiles join, the map is open ocean: these values over the last EDGE blocks of each tile, easing in over BLEND.
const EDGE: f64 = 3000.0;
const BLEND: f64 = 6000.0;
const EDGE_HEIGHT: f64 = -148.0 * tile::OCEAN_SCALE;
/// A river's walls rise one block for every WALL blocks out from its water (steep: gorges stay gorges).
const WALL: f64 = 0.8;
/// The domain warp that hides the map's cells: blocks, and its features' size.
const WARP: f64 = 90.0;
const WARP_PERIOD: f64 = 1400.0;
/// Lakes: the shore where this share of the four cells about a column are lake (give or take SHORE_NOISE, for a
/// natural line); the bed LAKE_SHELF under the water at the shore, LAKE_SLOPE more where all four are lake; the rim
/// LAKE_RIM over the water from the shore out to RIM short of it, falling RIM_DROP to where no cell is lake.
const SHORE: f64 = 0.5;
const SHORE_NOISE: f64 = 0.25;
const LAKE_SHELF: f64 = 2.0;
const LAKE_SLOPE: f64 = 8.0;
const LAKE_RIM: f64 = 3.0;
const RIM: f64 = 0.15;
const RIM_DROP: f64 = 14.0;
/// A river's current at its banks, as a share less than at its middle.
const CURRENT_EDGE: f32 = 0.6;
/// No water, as a level.
pub const DRY: f32 = -10000.0;

/// What one column of the world is, from the map.
#[derive(Clone, Copy, Debug, Default)]
pub struct Column {
    /// The ground's height (an absolute y, before the river's channel), with fine detail.
    pub ground: f32,
    pub temperature: f32,
    pub humidity: f32,
    pub continentalness: f32,
    pub erosion: f32,
    pub weirdness: f32,
    /// Air above this height where a river cuts its channel and walls (f32::MAX where none).
    pub floor: f32,
    /// Ground up to this height beside a river, its banks (DRY where none).
    pub bank: f32,
    /// Water fills air under this height (blocks y < water), down to `bottom` (DRY where none).
    pub water: f32,
    pub bottom: f32,
    /// The river's current at the surface, blocks a second east (x) and south (z): downstream along its channel at
    /// the river's speed, slower toward its banks; nothing in a lake or out of the water.
    pub current: [f32; 2],
}

pub struct World {
    seed: u64,
    tiles: Mutex<HashMap<(i32, i32), Arc<OnceLock<Tile>>>>,
    home: OnceLock<[f64; 2]>,
}

static WORLDS: OnceLock<Mutex<HashMap<i64, Arc<World>>>> = OnceLock::new();

/// The continents of a world seed (one map a seed, kept while the program runs).
pub fn world(seed: i64) -> Arc<World> {
    let mut all = WORLDS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    let new = || Arc::new(World { seed: seed as u64, tiles: Mutex::new(HashMap::new()), home: OnceLock::new() });
    all.entry(seed).or_insert_with(new).clone()
}

/// The home continent's best place to start, as a point of tile 0 0: the cell nearest its centre that is inland
/// (about 4 km or more from the sea), lowland, temperate, and dry, with no lake within HOME_CLEAR cells. Failing
/// that, the nearest such cell of any temperature; failing that, the centre.
fn find_home(t: &Tile) -> [f64; 2] {
    const HOME_CLEAR: i64 = 8;
    let n = N as i64;
    let lake_near = |i: i64, j: i64| {
        (i - HOME_CLEAR..=i + HOME_CLEAR).any(|a| {
            (j - HOME_CLEAR..=j + HOME_CLEAR)
                .any(|b| a >= 0 && b >= 0 && a < n && b < n && t.lake[(a * n + b) as usize] != i16::MIN)
        })
    };
    // the nearest temperate one, and the nearest of any temperature
    let (mut temperate, mut any) = ((i64::MAX, 0i64, 0i64), (i64::MAX, 0i64, 0i64));
    for i in 0..n {
        for j in 0..n {
            let c = (i * n + j) as usize;
            let d2 = (i - n / 2).pow(2) + (j - n / 2).pow(2);
            if d2 >= temperate.0 || !(3.0..60.0).contains(&t.height[c]) || t.continentalness[c] < 0.03 {
                continue;
            }
            let mild = (-0.45..0.55).contains(&t.temperature[c]);
            if (!mild && d2 >= any.0) || t.lake[c] != i16::MIN || lake_near(i, j) {
                continue;
            }
            if mild {
                temperate = (d2, i, j);
            }
            if d2 < any.0 {
                any = (d2, i, j);
            }
        }
    }
    match [temperate, any].into_iter().find(|b| b.0 < i64::MAX) {
        Some((_, i, j)) => [(j - n / 2) as f64 * tile::CELL, (i - n / 2) as f64 * tile::CELL],
        None => [0.0, 0.0],
    }
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A bounded meander in the existing map coordinates. It rejoins both segment endpoints.
fn channel_distance(p: [f64; 2], a: [f32; 2], b: [f32; 2], half: f64) -> (f64, f64) {
    let (d, along) = to_segment(p, a, b);
    if !(0.0..1.0).contains(&along) {
        return (d, along);
    }
    let (dx, dz) = (f64::from(b[0]) - f64::from(a[0]), f64::from(b[1]) - f64::from(a[1]));
    let len = dx.hypot(dz);
    let (nx, nz) = (-dz / len, dx / len);
    let bend = (half * 0.2).min(3.0) * (std::f64::consts::TAU * along).sin()
        * (std::f64::consts::PI * along).sin().powi(2);
    let side = (p[0] - f64::from(a[0])) * nx + (p[1] - f64::from(a[1])) * nz;
    ((side - bend).abs(), along)
}

/// A river's bed `distance` from its middle: a V across a stream, a U across a river (`flow` from tile::RIVER up),
/// never steeper across than about a block a block, and kept fractional for the density to smooth.
fn channel_bed(level: f64, depth: f64, half: f64, flow: f32, distance: f64) -> f64 {
    let t = (distance / half).clamp(0.0, 1.0);
    let power = if flow < tile::RIVER as f32 { 1 } else { 2 };
    let depth = depth.min(1.2 * half / f64::from(power));
    level - depth * (1.0 - t.powi(power))
}

/// Distance from p to the segment a-b, and how far along it p lies (0..1 beside it, under 0 before its start).
fn to_segment(p: [f64; 2], a: [f32; 2], b: [f32; 2]) -> (f64, f64) {
    let (ax, az, bx, bz) = (a[0] as f64, a[1] as f64, b[0] as f64, b[1] as f64);
    let (dx, dz) = (bx - ax, bz - az);
    let len2 = dx * dx + dz * dz;
    let along = if len2 > 0.0 { ((p[0] - ax) * dx + (p[1] - az) * dz) / len2 } else { 0.0 };
    let t = along.clamp(0.0, 1.0);
    (((p[0] - ax - t * dx).powi(2) + (p[1] - az - t * dz).powi(2)).sqrt(), along)
}

impl World {
    /// The tile at (tx, tz), made the first time any thread asks (the others wait for it).
    pub fn tile(&self, tx: i32, tz: i32) -> Arc<OnceLock<Tile>> {
        let cell = self.tiles.lock().unwrap_or_else(|e| e.into_inner()).entry((tx, tz)).or_default().clone();
        cell.get_or_init(|| tile::generate(self.seed, tx, tz));
        cell
    }

    /// The open ocean where tiles join.
    fn edge_column(&self, z: f64) -> Column {
        let t = ((tile::ocean_warmth(z) - 0.5) * 2.3).clamp(-1.0, 1.0) as f32;
        Column {
            ground: (63.0 + EDGE_HEIGHT) as f32,
            temperature: t,
            humidity: 0.0,
            continentalness: -1.0,
            erosion: 0.0,
            weirdness: 0.3,
            floor: f32::MAX,
            bank: DRY,
            water: DRY,
            bottom: DRY,
            current: [0.0; 2],
        }
    }

    /// Where in the world a point of the map is: the block position the domain warp moves onto it.
    pub fn unwarp(&self, mx: f64, mz: f64) -> (f64, f64) {
        let (mut x, mut z) = (mx, mz);
        for _ in 0..8 {
            x = mx - WARP * ops::fbm(self.seed ^ 0x57A1, x, z, WARP_PERIOD, 2);
            z = mz - WARP * ops::fbm(self.seed ^ 0x57A2, x, z, WARP_PERIOD, 2);
        }
        let [hx, hz] = self.home();
        (x - hx, z - hz)
    }

    /// The point of the map at the world's origin: the home continent's best place to start (see `find_home`), so
    /// vanilla's spawn search, which starts at 0 0, starts there.
    pub fn home(&self) -> [f64; 2] {
        *self.home.get_or_init(|| find_home(self.tile(0, 0).get().expect("tile 0 0")))
    }

    /// A map direction `v` at the world point `x z` (home added), turned into the world's: the warp bends the map's
    /// straight river segments into the channels cut in the world, so a current along a segment is carried through
    /// the inverse of the warp's local Jacobian to run along the channel. Its length (the river's speed) is kept.
    fn unwarp_direction(&self, x: f64, z: f64, v: [f32; 2]) -> [f32; 2] {
        let speed = v[0].hypot(v[1]);
        if speed == 0.0 {
            return v;
        }
        const H: f64 = 2.0;
        let s = self.seed;
        let w = |x: f64, z: f64| {
            [WARP * ops::fbm(s ^ 0x57A1, x, z, WARP_PERIOD, 2), WARP * ops::fbm(s ^ 0x57A2, x, z, WARP_PERIOD, 2)]
        };
        let (ex, wx) = (w(x + H, z), w(x - H, z));
        let (ez, wz) = (w(x, z + H), w(x, z - H));
        // J = d(map)/d(world) = I + dW
        let a = 1.0 + (ex[0] - wx[0]) / (2.0 * H);
        let b = (ez[0] - wz[0]) / (2.0 * H);
        let c = (ex[1] - wx[1]) / (2.0 * H);
        let d = 1.0 + (ez[1] - wz[1]) / (2.0 * H);
        let det = a * d - b * c;
        if det.abs() < 1e-6 {
            return v;
        }
        let (vx, vz) = (v[0] as f64, v[1] as f64);
        let (ux, uz) = ((d * vx - b * vz) / det, (a * vz - c * vx) / det);
        let len = ux.hypot(uz).max(1e-9);
        [(ux / len) as f32 * speed, (uz / len) as f32 * speed]
    }

    /// The map point of the world column x z: the world's position from the home point, warped.
    pub fn map_point(&self, x: i32, z: i32) -> (f64, f64) {
        let [hx, hz] = self.home();
        let (x, z) = (x as f64 + hx, z as f64 + hz);
        let s = self.seed;
        (x + WARP * ops::fbm(s ^ 0x57A1, x, z, WARP_PERIOD, 2), z + WARP * ops::fbm(s ^ 0x57A2, x, z, WARP_PERIOD, 2))
    }

    /// The ground (y) and temperature at a map point, roughly: the map's height with its fine detail and landforms
    /// as if no river or lake were near, for siting features (cirques) from the map alone. None near a tile's edge.
    fn raw(&self, px: f64, pz: f64) -> Option<(f64, f64)> {
        let s = self.seed;
        let tx = ((px + SIZE / 2.0) / SIZE).floor();
        let tz = ((pz + SIZE / 2.0) / SIZE).floor();
        let (lx, lz) = (px - tx * SIZE, pz - tz * SIZE);
        if SIZE / 2.0 - lx.abs().max(lz.abs()) < EDGE + BLEND {
            return None;
        }
        let cell = self.tile(tx as i32, tz as i32);
        let tile = cell.get()?;
        let half = (N / 2) as f64;
        let (mi, mj) = (lz / tile::CELL + half, lx / tile::CELL + half);
        let lin = |g: &[f32]| ops::bilinear(g, N, mi, mj);
        let (t, h) = (lin(&tile.temperature), lin(&tile.humidity));
        let mut height = ops::bicubic(&tile.height, N, mi, mj);
        height += lin(&tile.rough) * ops::fbm(s ^ 0xF1E1, px, pz, 320.0, 4);
        Some((63.0 + landform::shape(s, px, pz, height, 1.0, t, h), t))
    }

    pub fn column(&self, x: i32, z: i32) -> Column {
        let [hx, hz] = self.home();
        let (x, z) = (x as f64 + hx, z as f64 + hz);
        let s = self.seed;
        let px = x + WARP * ops::fbm(s ^ 0x57A1, x, z, WARP_PERIOD, 2);
        let pz = z + WARP * ops::fbm(s ^ 0x57A2, x, z, WARP_PERIOD, 2);
        let tx = ((px + SIZE / 2.0) / SIZE).floor();
        let tz = ((pz + SIZE / 2.0) / SIZE).floor();
        let (lx, lz) = (px - tx * SIZE, pz - tz * SIZE);
        let in_from_edge = SIZE / 2.0 - lx.abs().max(lz.abs());
        let edge = self.edge_column(pz);
        if in_from_edge < EDGE {
            return edge;
        }
        let t = smooth(EDGE, EDGE + BLEND, in_from_edge);
        let cell = self.tile(tx as i32, tz as i32);
        let Some(tile) = cell.get() else { return edge };
        let half = (N / 2) as f64;
        let (mi, mj) = (lz / tile::CELL + half, lx / tile::CELL + half);
        let lin = |g: &[f32]| ops::bilinear(g, N, mi, mj);
        let mut c = Column {
            ground: 0.0,
            temperature: lin(&tile.temperature) as f32,
            humidity: lin(&tile.humidity) as f32,
            continentalness: lin(&tile.continentalness) as f32,
            erosion: lin(&tile.erosion) as f32,
            weirdness: lin(&tile.weirdness) as f32,
            floor: f32::MAX,
            bank: DRY,
            water: DRY,
            bottom: DRY,
            current: [0.0; 2],
        };
        let mut height = ops::bicubic(&tile.height, N, mi, mj);
        // a lake round the four cells about this column: how much of it is lake, and the lake's level
        let (i0, j0) = (mi.floor().clamp(0.0, (N - 2) as f64) as usize, mj.floor().clamp(0.0, (N - 2) as f64) as usize);
        let mut lakeness = 0.0;
        let mut lake_level = f64::MIN;
        let (fi, fj) = (mi - i0 as f64, mj - j0 as f64);
        for (di, dj, wgt) in
            [(0, 0, (1.0 - fi) * (1.0 - fj)), (0, 1, (1.0 - fi) * fj), (1, 0, fi * (1.0 - fj)), (1, 1, fi * fj)]
        {
            let l = tile.lake[(i0 + di) * N + j0 + dj];
            if l != i16::MIN {
                lakeness += wgt;
                lake_level = lake_level.max(63.0 + l as f64);
            }
        }
        // its shore, a noisy line through its cells: water inside, a rim outside it to hold the water in
        let shore = if lakeness > 0.0 { SHORE + SHORE_NOISE * ops::fbm(s ^ 0x1A4E, px, pz, 240.0, 3) } else { 1.0 };
        if lakeness >= shore {
            c.water = lake_level as f32;
            c.bottom = (lake_level - 48.0) as f32;
        }
        // the rivers near: their water, their channel and walls, their banks
        let p = [lx, lz];
        let (ci, cj) = (mi.round().clamp(0.0, (N - 1) as f64) as usize, mj.round().clamp(0.0, (N - 1) as f64) as usize);
        let cidx = ci * N + cj;
        let (a, b) = (tile.start[cidx] as usize, tile.start[cidx + 1] as usize);
        let mut detail = 1.0 - lakeness;
        let mut quiet = (1.0 - lakeness).powi(2);
        let mut valley = 0.0f64;
        let mut wet: Option<(f32, f32, [f32; 2])> = None; // (level, bed, current) of the highest water here
        let mut walls = f64::MAX;
        let mut bank = DRY as f64;
        for &k in &tile.index[a..b] {
            let sg = &tile.segments[k as usize];
            let half = sg.half as f64;
            let (d, along) = channel_distance(p, sg.a, sg.b, half);
            let level = sg.level as f64;
            if d < half {
                let bed = channel_bed(level, f64::from(sg.depth), half, sg.flow, d);
                if wet.is_none_or(|(l, _, _)| sg.level > l) {
                    let (dx, dz) = (sg.b[0] - sg.a[0], sg.b[1] - sg.a[1]);
                    let len = dx.hypot(dz).max(1e-3);
                    let speed = sg.speed * (1.0 - CURRENT_EDGE * (d / half).powi(2) as f32);
                    wet = Some((sg.level, bed as f32, [dx / len * speed, dz / len * speed]));
                }
            } else {
                // below a fall the gorge ends in a headwall under the lip: no cut behind the segment's start
                if sg.drop <= 0.0 || along >= 0.0 {
                    walls = walls.min(level + (d - half) / WALL);
                }
                // banks on land only: out in the sea a river's bank would stand as a wall on the sea floor
                if d < half + 6.0 && height > -1.0 {
                    let offset = d - half;
                    let height = (63.0 + height).max(level).min(level + 3.0);
                    let ramp = smooth(0.0, 3.0, offset) * (1.0 - smooth(3.0, 6.0, offset));
                    if ramp > 0.0 {
                        bank = bank.max(level + (height - level) * ramp);
                    }
                }
            }
            if sg.flow as f64 >= tile::RIVER {
                valley = valley.max(1.0 - smooth(half + 4.0, half + 28.0, d));
            }
            detail = detail.min(smooth(half + 8.0, half + 70.0, d));
            quiet = quiet.min(smooth(half + QUIET.0, half + QUIET.1, d));
        }
        match wet {
            Some((level, bed, current)) => {
                c.floor = bed;
                if level > c.water {
                    c.water = level;
                    c.bottom = bed;
                    c.current = self.unwarp_direction(x, z, current);
                }
            }
            None => {
                // no banks in a lake (where a river leaves it, its channel starts under the water)
                if lakeness >= shore {
                    bank = DRY as f64;
                }
                // never cut under a bank, which would leave the river beside it on a ridge
                if walls < f64::MAX {
                    c.floor = walls.max(bank) as f32;
                }
                c.bank = bank as f32;
            }
        }
        c.weirdness = (c.weirdness as f64 * (1.0 - valley)) as f32;
        // fine detail: hills and knolls the map's cells are too coarse for, none near the water
        let rough = lin(&tile.rough);
        let fine = ops::fbm(s ^ 0xF1E1, px, pz, 320.0, 4);
        height += rough * fine * detail.max(0.0);
        // landforms: mountains, plateaus, coasts
        height = landform::shape(s, px, pz, height, quiet, c.temperature as f64, c.humidity as f64);
        let mut ground = 63.0 + height;
        // cirques high on the mountains, none by the water
        if quiet > 0.0 {
            ground += (cirque::carve(self, px, pz, ground) - ground) * quiet;
        }
        if lakeness > 0.0 {
            if lakeness >= shore {
                // the lake's bed: under its water, deepening away from the shore
                ground =
                    ground.min(lake_level - LAKE_SHELF - LAKE_SLOPE * (lakeness - shore) / (1.0 - shore).max(0.05));
            } else {
                // the rim: above the water at the shore, easing down to the land round it
                let ease = (lakeness / (shore - RIM).max(0.05)).min(1.0);
                ground = ground.max(lake_level + LAKE_RIM - RIM_DROP * (1.0 - ease));
            }
        }
        c.ground = ground as f32;
        // a tarn in a cirque's hollow, away from rivers and lakes
        if quiet > 0.5 && c.water == DRY && c.bank == DRY && c.floor == f32::MAX {
            if let Some(level) = cirque::water(self, px, pz, ground) {
                c.water = level as f32;
                c.bottom = (ground - 1.0).floor() as f32;
            }
        }
        if t < 1.0 {
            let mix = |a: f32, b: f32| (a as f64 + (b as f64 - a as f64) * t) as f32;
            c.ground = mix(edge.ground, c.ground);
            c.temperature = mix(edge.temperature, c.temperature);
            c.humidity = mix(edge.humidity, c.humidity);
            c.continentalness = mix(edge.continentalness, c.continentalness);
            c.erosion = mix(edge.erosion, c.erosion);
            c.weirdness = mix(edge.weirdness, c.weirdness);
        }
        c
    }

    /// The column at (x, z), from a small per-thread cache: generation asks for each column's values many times.
    pub fn cached_column(self: &Arc<Self>, x: i32, z: i32) -> Column {
        const SLOTS: usize = 4096;
        thread_local! {
            static CACHE: RefCell<Vec<(usize, i32, i32, Column)>> = const { RefCell::new(Vec::new()) };
        }
        let id = Arc::as_ptr(self) as usize;
        let slot =
            (((x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77)) >> 20) as usize % SLOTS;
        CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.is_empty() {
                cache.resize(SLOTS, (0, 0, 0, Column::default()));
            }
            let e = &cache[slot];
            if e.0 == id && e.1 == x && e.2 == z {
                return e.3;
            }
            let col = self.column(x, z);
            cache[slot] = (id, x, z, col);
            col
        })
    }
}
