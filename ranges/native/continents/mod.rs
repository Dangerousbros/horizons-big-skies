//! Continents: a world of large continents in an ocean, made rivers first, for Ranges' `ranges:continents` density
//! function. The map is laid out in tiles 256 km square (tile.rs), each the same wherever generation starts, made on
//! first use and shared by every thread. At each column it gives the terrain's height and vanilla's five climate
//! values, and the rivers' channels, banks and water, to the block.

pub mod arch;
pub mod cirque;
pub mod climate;
pub mod landform;
pub mod ops;
pub mod surface;
pub mod tile;
pub mod valley;

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};
use tile::{N, SIZE, Tile};

/// How far past a river's water its walls, banks and quiet ground (no landforms laid over the map) reach, blocks.
pub const REACH: f64 = 160.0;
/// The ground stays the map's within QUIET blocks of a river's water, its landforms in full past the river's `open`.
const QUIET: f64 = 14.0;
/// Where tiles join, the map is open ocean: these values over the last EDGE blocks of each tile, easing in over BLEND.
const EDGE: f64 = 3000.0;
const BLEND: f64 = 6000.0;
const EDGE_HEIGHT: f64 = -148.0 * tile::OCEAN_SCALE;
/// A plunge pool is scoured this share of its fall deeper than the river (1.5 to 8 blocks).
const POOL_DEEPEN: f64 = 0.35;
/// A delta's plain is levelled where the ground is under this many blocks above the sea.
const DELTA_HIGH: f64 = 14.0;
/// How far a delta's plain rises from the sea to its apex, blocks.
const DELTA_RISE: f64 = 4.0;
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
/// What a river's or lake's bed is made of (the surface rule's `cover` values).
pub const GRAVEL: u8 = 3;
pub const SAND: u8 = 4;
pub const CLAY: u8 = 5;
pub const MUD: u8 = 6;
/// Bare rock among boulders, on a steep river's bed (the surface rule lays the rock of the beds about it).
pub const STONE: u8 = 7;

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
    /// What the bed of the water (or of a dry wash) here is made of: GRAVEL, SAND, CLAY, MUD or STONE (0 for no
    /// bed).
    pub bed: u8,
    /// A desert wash's dry bed.
    pub wash: bool,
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

/// How dry a climate is (0 .. 1): warm deserts most, cool dry country much less (washes and sandy beds).
fn arid(temperature: f64, humidity: f64) -> f64 {
    smooth(-0.15, -0.55, humidity) * (0.35 + 0.65 * smooth(0.0, 0.45, temperature))
}

/// A river's bed `distance` from its middle: a V across a stream, a U across a river (`flow` from tile::RIVER up),
/// never steeper across than about a block a block, and kept fractional for the density to smooth.
fn channel_bed(level: f64, depth: f64, half: f64, flow: f32, distance: f64) -> f64 {
    let t = (distance / half).clamp(0.0, 1.0);
    let power = if flow < tile::RIVER as f32 { 1 } else { 2 };
    let depth = depth.min(1.2 * half / f64::from(power));
    // deep enough at the lattice's points in the water to stay open once the engine interpolates them against the
    // banks about it (valley.rs: MIN_DEPTH), shallowing only near the edge
    let floor = valley::MIN_DEPTH * (1.0 - t.powi(4));
    level - (depth * (1.0 - t.powi(power))).max(floor)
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
            bed: 0,
            wash: false,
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
        // the map's climate without the mosaic (climate.rs): cirques are sited on the mountains, where the landforms
        // that read the climate (arid tables, savanna domes) are not, and this is called many times a column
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
        let [temperature, humidity, weirdness, erosion] = climate::mosaic(s, tile, px, pz, mi, mj);
        let mut c = Column {
            ground: 0.0,
            temperature: temperature as f32,
            humidity: humidity as f32,
            continentalness: lin(&tile.continentalness) as f32,
            erosion: erosion as f32,
            weirdness: weirdness as f32,
            floor: f32::MAX,
            bank: DRY,
            water: DRY,
            bottom: DRY,
            current: [0.0; 2],
            bed: 0,
            wash: false,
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
        let mut detail = 1.0 - lakeness;
        let mut quiet = (1.0 - lakeness).powi(2);
        let (mut valley, mut riparian) = (0.0f64, 0.0f64);
        // the highest water here: its level, bed, current and what its bed is made of
        let mut wet: Option<(f32, f32, [f32; 2], u8)> = None;
        // the bed of a dry wash here
        let mut wash = f64::MAX;
        let mut walls = f64::MAX;
        let mut bank = DRY as f64;
        let (temperature, humidity) = (c.temperature as f64, c.humidity as f64);
        // the falls near, and the valleys the ground is brought down into
        let mut lips = valley::Lips::default();
        for pieces in tile.near(cidx, lx, lz) {
            lips.add(pieces);
        }
        if lips.any() {
            for pieces in tile.near(cidx, lx, lz) {
                lips.widen(pieces);
            }
        }
        let mut vale = valley::Vale::default();
        let mut bumps = None;
        for pieces in tile.near(cidx, lx, lz) {
            // past the lip of a fall it pours over, a stretch has no say: the fall and the valley below shape it
            if lips.beyond(pieces, p) {
                continue;
            }
            // the nearest piece of the stretch
            let (mut d, mut k) = (f64::MAX, 0);
            for (i, sg) in pieces.iter().enumerate() {
                let (di, _) = to_segment(p, sg.a, sg.b);
                if di < d {
                    (d, k) = (di, i);
                }
            }
            let sg = &pieces[k];
            let first = &pieces[0];
            let (_, along) = to_segment(p, first.a, first.b);
            let half = (sg.half as f64).max(valley::MIN_HALF);
            let level = sg.level as f64;
            // behind a fall's lip the stretch below cuts nothing: the headwall stands square across under the lip
            let behind = k == 0 && lips.behind(pieces, p).unwrap_or(first.drop > 0.0 && along < 0.0);
            // how far out from its water (under 0 in it), and its bed there
            let mut off = d - half;
            let mut bed = (d < half && !behind).then(|| channel_bed(level, f64::from(sg.depth), half, sg.flow, d));
            // the plunge pool under a fall, scoured just below the lip
            if first.pool > 0.0 && along >= 0.0 {
                let (dx, dz) = (f64::from(first.b[0] - first.a[0]), f64::from(first.b[1] - first.a[1]));
                let len = dx.hypot(dz).max(1e-3);
                let r = f64::from(first.pool);
                let o = [f64::from(first.a[0]) + dx / len * 0.6 * r, f64::from(first.a[1]) + dz / len * 0.6 * r];
                let dp = (p[0] - o[0]).hypot(p[1] - o[1]);
                if dp < r {
                    let extra = (f64::from(first.drop) * POOL_DEEPEN).clamp(1.5, 8.0);
                    let deep = level - (f64::from(first.depth) + extra) * (1.0 - (dp / r).powi(2));
                    bed = Some(bed.map_or(deep, |b| b.min(deep)));
                }
                off = off.min(dp - r);
            }
            let mut bar = false;
            if let Some(b) = bed.as_mut() {
                // a braided river's gravel bars, long in the way it runs, just above its water
                if sg.braid > 0.0 && d < 0.85 * half {
                    let last = &pieces[pieces.len() - 1];
                    let (dx, dz) = (f64::from(last.b[0] - first.a[0]), f64::from(last.b[1] - first.a[1]));
                    let len = dx.hypot(dz).max(1e-3);
                    let (u, v) = ((p[0] * dx + p[1] * dz) / len, (p[1] * dx - p[0] * dz) / len);
                    let n = ops::fbm(s ^ 0xB4A1, u * 0.3, v, 22.0, 2);
                    let at = 0.5 - 0.4 * f64::from(sg.braid);
                    let ramp = smooth(at, at + 0.2, n) * smooth(0.0, 2.0, half - d);
                    let top = level + 0.8 - 3.0 * (1.0 - ramp);
                    if top > *b {
                        *b = top;
                        bar = ramp > 0.5;
                    }
                }
            }
            match bed {
                // a wash: its bed carved, shallow, and dry
                Some(b) if sg.dry => wash = wash.min(level - 0.5 * (level - b)),
                Some(b) => {
                    let better = wet.is_none_or(|(l, wb, _, _)| sg.level > l || (sg.level == l && (b as f32) < wb));
                    if better {
                        let current = if sg.still {
                            [0.0; 2]
                        } else {
                            let (dx, dz) = (sg.b[0] - sg.a[0], sg.b[1] - sg.a[1]);
                            let len = dx.hypot(dz).max(1e-3);
                            let speed = sg.speed * (1.0 - CURRENT_EDGE * (d / half).min(1.0).powi(2) as f32);
                            [dx / len * speed, dz / len * speed]
                        };
                        let noise = ops::fbm(s ^ 0xBED5, px, pz, 18.0, 2);
                        let kind = valley::bed(pieces, k, p, d, half, bar, temperature, humidity, noise);
                        wet = Some((sg.level, b as f32, current, kind));
                    }
                }
                None => {
                    // below a fall the gorge ends in a headwall under the lip: no cut behind the stretch's start
                    if !behind {
                        walls = walls.min(level + off / f64::from(sg.wall));
                    }
                    // banks on land only: out in the sea a river's bank would stand as a wall on the sea floor
                    if off < 6.0 && height > -1.0 {
                        let height = (63.0 + height).max(level).min(level + 3.0);
                        let ramp = smooth(0.0, 3.0, off) * (1.0 - smooth(3.0, 6.0, off));
                        if ramp > 0.0 {
                            bank = bank.max(level + (height - level) * ramp);
                        }
                    }
                }
            }
            if !behind && !sg.dry {
                vale.add(sg, off, || *bumps.get_or_insert_with(|| ops::fbm(s ^ 0xF10D, px, pz, 90.0, 2)));
            }
            if sg.flow as f64 >= tile::RIVER && !sg.dry {
                valley = valley.max(climate::valley(off));
                riparian = riparian.max(climate::riparian(s, px, pz, off, sg.flow));
            }
            detail = detail.min(smooth(8.0, 70.0, off));
            quiet = quiet.min(smooth(QUIET, f64::from(sg.open).max(QUIET + 20.0), off));
        }
        match wet {
            Some((level, bed, current, kind)) => {
                c.floor = bed;
                if level > c.water {
                    c.water = level;
                    c.bottom = bed;
                    c.current = self.unwarp_direction(x, z, current);
                }
                c.bed = kind;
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
                if wash < f64::MAX {
                    c.floor = c.floor.min(wash as f32);
                    c.wash = true;
                    c.bed = if temperature < -0.3 { GRAVEL } else { SAND };
                }
                c.bank = bank as f32;
                if lakeness >= shore {
                    let deep = (lakeness - shore) / (1.0 - shore).max(0.05);
                    let noise = ops::fbm(s ^ 0xBED5, px, pz, 18.0, 2);
                    c.bed = valley::lake_bed(deep, temperature, humidity, noise);
                }
            }
        }
        // a waterfall's curtain against its headwall: open from the pool below, water up to the pool above
        if let Some((high, low)) = lips.curtain(p) {
            let bottom = wet.map_or(low - 1.0, |w| f64::from(w.1)).min(low - 1.0) as f32;
            c.floor = c.floor.min(bottom);
            c.bank = DRY;
            c.wash = false;
            c.water = c.water.max(high as f32);
            c.bottom = bottom;
            c.bed = STONE;
        }
        // within a delta's fan: how far (0 .. 1), and no landforms there
        let (mut fan, mut rise) = (0.0f64, 0.0f64);
        if height < DELTA_HIGH {
            for dl in &tile.deltas {
                let (vx, vz) = (lx - f64::from(dl.apex[0]), lz - f64::from(dl.apex[1]));
                let (ux, uz) = (f64::from(dl.dir[0]), f64::from(dl.dir[1]));
                let along = vx * ux + vz * uz;
                let reach = f64::from(dl.reach);
                if along <= 0.0 || along > 1.6 * reach + 150.0 {
                    continue;
                }
                // lobed: its edges wander
                let lobe = 0.3 * ops::fbm(s ^ 0xDE15, px, pz, 500.0, 2);
                let angle = (vz * ux - vx * uz).abs().atan2(along) + lobe;
                let spread = f64::from(dl.spread);
                let reach = reach * (1.0 + 0.6 * lobe);
                let inside = (1.0 - smooth(0.7 * spread, spread + 0.2, angle))
                    * smooth(0.0, 400.0, along)
                    * (1.0 - smooth(0.8 * reach, reach + 150.0, along));
                if inside > fan {
                    (fan, rise) = (inside, 1.0 - (along / reach).clamp(0.0, 1.0));
                }
            }
            quiet = quiet.min(1.0 - fan);
            detail = detail.min(1.0 - fan);
        }
        climate::rivers(&mut c, valley, riparian);
        climate::lake(&mut c, lakeness, shore);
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
        // the rivers' valleys: their floodplains and sides, eased into the land
        ground = vale.apply(ground);
        // a delta's plain: low islands among its distributaries, built out into the sea
        if fan > 0.0 && ground < 63.0 + DELTA_HIGH {
            // rising gently back toward its apex, with lagoons and channels among its islands
            let plain = 63.0 + 0.4 + DELTA_RISE * rise + 1.6 * ops::fbm(s ^ 0xDE17, px, pz, 70.0, 3);
            // built up out of shallow water only, and the land about it brought down to the water
            let build = if ground < 63.0 { smooth(63.0 - 7.0, 63.0 - 2.0, ground) } else { 1.0 };
            let fade = 1.0 - smooth(63.0 + DELTA_HIGH - 6.0, 63.0 + DELTA_HIGH, ground);
            ground += (plain - ground) * fan * build * fade;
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

    /// The watershed at the world column x z, for `/ranges river`: a line on the river basin the column drains to
    /// (its mouth, as a world block, and its area), the stream order there and the nearest stretch's character.
    pub fn watershed(&self, x: i32, z: i32) -> String {
        let (px, pz) = self.map_point(x, z);
        let (tx, tz) = (((px + SIZE / 2.0) / SIZE).floor(), ((pz + SIZE / 2.0) / SIZE).floor());
        let (lx, lz) = (px - tx * SIZE, pz - tz * SIZE);
        let cell = self.tile(tx as i32, tz as i32);
        let Some(tile) = cell.get() else { return "no map here".into() };
        let at = |v: f64| (v / tile::CELL + (N / 2) as f64).round().clamp(0.0, (N - 1) as f64) as usize;
        let c = at(lz) * N + at(lx);
        if tile.height[c] <= 0.0 && tile.basin[c] as usize == c {
            return "the sea".into();
        }
        let b = tile.basin[c] as usize;
        let area = tile.basin.iter().filter(|&&m| m as usize == b).count() as f64 * (tile::CELL / 1000.0).powi(2);
        let mouth = |c: usize| {
            let (cx, cz) = ((c % N) as f64 - (N / 2) as f64, (c / N) as f64 - (N / 2) as f64);
            let (x, z) = self.unwarp(cx * tile::CELL + tx * SIZE, cz * tile::CELL + tz * SIZE);
            format!("{:.0} {:.0}", x, z)
        };
        let mut line = format!("basin {area:.0} km2, reaching the sea near {}", mouth(b));
        // the nearest stretch: how far, and what it is
        let mut best: Option<(f64, &tile::Segment)> = None;
        for pieces in tile.near(c, lx, lz) {
            for sg in pieces {
                let d = to_segment([lx, lz], sg.a, sg.b).0 - f64::from(sg.half);
                if best.is_none_or(|(e, _)| d < e) {
                    best = Some((d, sg));
                }
            }
        }
        if let Some((d, sg)) = best {
            let kind = if sg.still && sg.order == 0 {
                "an oxbow lake".to_string()
            } else if sg.dry {
                "a dry wash".to_string()
            } else if sg.still {
                "a lake's outflow".to_string()
            } else {
                let size = if f64::from(sg.flow) >= tile::RIVER { "river" } else { "stream" };
                let braid = if sg.braid > 0.3 { ", braided" } else { "" };
                let walls = if sg.wall < tile::CANYON_WALL { ", in a canyon" } else { "" };
                format!("a {size} of order {}{braid}{walls}, {:.1} blocks a second", sg.order, sg.speed)
            };
            line += &format!("; {} {:.0} blocks away", kind, d.max(0.0));
        }
        line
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
