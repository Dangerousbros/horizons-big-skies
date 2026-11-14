//! One tile of the continents map: 256 km square, 1024 x 1024 cells of 250 blocks, ringed by ocean so tiles join
//! anywhere. Each holds a few large continents, made rivers first (Big Skies' Ranges Continents prototype, ported):
//!
//! - continents: stretched ellipses with lobes, warped coasts, a few islands; the first at the tile's centre;
//! - uplift: a main mountain spine near each continent's west coast, a lesser range inland, hill country, basins;
//! - uplift against river erosion (the stream-power law solved implicitly, Braun and Willett 2013), hollows filled by
//!   priority flood (Barnes et al. 2014), so every river runs downhill to the sea or a lake and rivers join;
//! - rain from a westerly wind (rain shadows), warmth cold north to hot south on each continent and falling with
//!   height;
//! - vanilla's six climate values from those (so vanilla's own biome list picks the biome);
//! - the rivers designed for Minecraft water: level pools a whole block or more apart, the drops gathered into
//!   rapids, cascades and waterfalls of 10 to 35 blocks where the land is steep.

use super::ops::{self, Rng};

pub const N: usize = 1024;
pub const CELL: f64 = 250.0;
const KM: f64 = CELL / 1000.0;
const WORLD_KM: f64 = N as f64 * KM;
/// Blocks across a tile.
pub const SIZE: f64 = N as f64 * CELL;
const CONTINENTS: usize = 6;
const STEPS: usize = 60;
/// The highest summit, blocks above sea level.
const PEAK: f64 = 245.0;
/// Land's humidity by its rank in rain: the ranks at vanilla's humidity band edges (-0.35, -0.1, 0.1, 0.3), a fifth of
/// the land in each band.
const HUMIDITY_SHARES: [f64; 6] = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0];
const HUMIDITY_BANDS: [f64; 6] = [-1.0, -0.35, -0.1, 0.1, 0.3, 1.0];
/// Climate patches: their size (km), and how far they move temperature and land's humidity rank.
const PATCH_KM: f64 = 6.0;
const PATCH_TEMPERATURE: f64 = 0.6;
const PATCH_HUMIDITY: f64 = 0.35;
/// Ocean depths are this share of the map's (vanilla's oceans are shallower than real ones).
pub const OCEAN_SCALE: f64 = 0.3;
/// Streams from this much rain-km2, rivers (and vanilla's river biome) from RIVER.
const STREAM: f64 = 2.5;
pub const RIVER: f64 = 25.0;
const BROOK: f64 = 1.0;
/// Drops under RAPID blocks are rapids, under FALL cascades, else waterfalls.
pub const FALL: i32 = 10;
/// In a desert, streams under this much rain-km2 (with none that lasts flowing in) are washes: dry beds.
const WASH_FLOW: f64 = 25.0;
/// Rivers from this much rain-km2 may braid, in dry or cold country.
const BRAID_FLOW: f64 = 10.0;
/// A meander's wavelength, in channel widths (about 11 in nature; longer, as a block river is wide for its flow),
/// and its greatest swing to either side, blocks.
const MEANDER_WAVE: f64 = 12.0;
const MEANDER_MAX: f64 = 90.0;
/// The chance a strongly meandering stretch has a cut-off bend (an oxbow lake) beside it.
const OXBOW: f64 = 0.5;
/// An oxbow lake's banks (run over rise, as `Segment::wall`: about three blocks up for each block out).
const OXBOW_WALL: f64 = 0.35;
/// Walls this steep or steeper (`Segment::wall` under it) make a canyon.
pub const CANYON_WALL: f32 = 0.6;
/// Rivers from this much rain-km2 build a delta where they reach a low coast; its distributaries run this far out
/// to sea past the river's mouth (blocks).
const DELTA_FLOW: f64 = 100.0;
const DELTA_SEAWARD: f64 = 150.0;
/// A delta's fan reaches at most this far from its apex (blocks), and opens this wide to either side (radians).
const DELTA_REACH: f64 = 1200.0;
const DELTA_SPREAD: f64 = 0.55;
/// The map's height (blocks) under which a river has reached the shore, for its delta.
const DELTA_SHORE: f64 = 0.5;
/// How far from a channel's edge the landforms are quieted (blocks), in soft rock: hard rock keeps more of them.
const QUIET_OPEN: f64 = 150.0;

/// A river's stretch from one cell to the next downstream: its centre line (blocks from the tile's centre, x and z),
/// the water's surface (an absolute height: water fills the blocks under it), its half width and depth, its current
/// (blocks a second) and the rain it carries (rain-km2).
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub level: f32,
    pub half: f32,
    pub depth: f32,
    pub speed: f32,
    pub flow: f32,
    /// How far the water falls at its start (a waterfall, cascade or rapid there; 0 for none): its gorge ends in a
    /// headwall under the lip rather than cutting round it.
    pub drop: f32,
    /// The radius of the plunge pool scoured at its start, under a fall (0 for none).
    pub pool: f32,
    /// How gentle its walls are (run over rise: the bank climbs one block for each `wall` blocks out): small in hard
    /// rock and dry country (canyons, under CANYON_WALL), large in soft.
    pub wall: f32,
    /// How far from its edge the landforms about it are quieted (blocks).
    pub open: f32,
    /// How braided it is (0 .. 1): many threads among gravel bars.
    pub braid: f32,
    /// Its Strahler order (0 for an oxbow lake).
    pub order: u8,
    /// Still water: a lake's or an oxbow's.
    pub still: bool,
    /// A desert wash: a dry bed.
    pub dry: bool,
}

/// A stretch from one cell to the next (or an oxbow lake, or a delta's distributary): its pieces
/// segments[first..last], and the box (blocks from the tile's centre) out of which it touches nothing.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub first: u32,
    pub last: u32,
    pub lo: [f32; 2],
    pub hi: [f32; 2],
}

/// A river's delta: its apex, the way it opens to the sea, how far it reaches past the apex and how wide it fans
/// (radians to either side).
#[derive(Clone, Copy, Debug)]
pub struct Delta {
    pub apex: [f32; 2],
    pub dir: [f32; 2],
    pub reach: f32,
    pub spread: f32,
}

/// One stretch's character while the rivers are laid out.
struct Plan {
    c: u32,
    width: f64,
    depth: f64,
    speed: f64,
    wall: f64,
    braid: f64,
    meander: f64,
    /// half-waves along it, its swing to either side and their wavelength
    k: u32,
    amp: f64,
    wave: f64,
    /// which side the first bend swings to
    sign: f64,
    dry: bool,
}

fn plans_at(plan_of: &[u32], c: usize) -> Option<usize> {
    match plan_of[c] {
        u32::MAX => None,
        i => Some(i as usize),
    }
}

/// A Catmull-Rom curve's point between p1 and p2 (t 0 .. 1), and its direction there.
fn catmull(p0: [f64; 2], p1: [f64; 2], p2: [f64; 2], p3: [f64; 2], t: f64) -> ([f64; 2], [f64; 2]) {
    let (t2, t3) = (t * t, t * t * t);
    let mut p = [0.0; 2];
    let mut d = [0.0; 2];
    for i in 0..2 {
        p[i] = 0.5
            * (2.0 * p1[i]
                + (p2[i] - p0[i]) * t
                + (2.0 * p0[i] - 5.0 * p1[i] + 4.0 * p2[i] - p3[i]) * t2
                + (3.0 * p1[i] - p0[i] - 3.0 * p2[i] + p3[i]) * t3);
        d[i] = 0.5
            * ((p2[i] - p0[i])
                + 2.0 * (2.0 * p0[i] - 5.0 * p1[i] + 4.0 * p2[i] - p3[i]) * t
                + 3.0 * (3.0 * p1[i] - p0[i] - 3.0 * p2[i] + p3[i]) * t2);
    }
    (p, d)
}

pub struct Tile {
    /// Blocks above sea level (the ocean's scaled by OCEAN_SCALE), at each cell's centre.
    pub height: Vec<f32>,
    pub temperature: Vec<f32>,
    pub humidity: Vec<f32>,
    pub continentalness: Vec<f32>,
    pub erosion: Vec<f32>,
    pub weirdness: Vec<f32>,
    /// How rugged the fine detail laid over the map is, blocks.
    pub rough: Vec<f32>,
    /// A lake's surface, blocks above sea level, or i16::MIN.
    pub lake: Vec<i16>,
    #[cfg(test)]
    pub receivers: Vec<u32>,
    pub segments: Vec<Segment>,
    pub links: Vec<Link>,
    /// Links near each cell: index[start[c]..start[c + 1]].
    pub start: Vec<u32>,
    pub index: Vec<u32>,
    /// The watershed: for each cell, the cell its water leaves the land from (itself for the sea).
    pub basin: Vec<u32>,
    /// Each water cell's Strahler order (0 for dry land).
    pub stream_order: Vec<u8>,
    pub deltas: Vec<Delta>,
    pub oxbows: usize,
    pub waterfalls: usize,
    /// Each waterfall: its lip (x, z, blocks from the tile's centre), the pool above it (an absolute height: its
    /// water's surface) and the drop, tallest first.
    pub falls: Vec<[f32; 4]>,
}

/// The warmth (0 freezing .. 1 tropical) of the open ocean at a world z: the same from tile to tile, so the oceans
/// join; within the tile at the origin, cold in the north and warm in the south.
pub fn ocean_warmth(z: f64) -> f64 {
    0.5 + 0.35 * (std::f64::consts::PI * z / SIZE).sin()
}

/// The flood only queues heights above the one it just popped. A radix queue exploits that monotonicity,
/// retaining the old heap's total height order and the cell index tie break.
struct FloodQueue {
    last: u128,
    occupied: u128,
    buckets: [Vec<u128>; 97],
}

impl Tile {
    /// The stretches that may touch a point (blocks from the tile's centre) in cell `c`: each one's pieces.
    pub fn near(&self, c: usize, x: f64, z: f64) -> impl Iterator<Item = &[Segment]> + '_ {
        let (x, z) = (x as f32, z as f32);
        self.index[self.start[c] as usize..self.start[c + 1] as usize].iter().filter_map(move |&k| {
            let l = &self.links[k as usize];
            if x < l.lo[0] || x > l.hi[0] || z < l.lo[1] || z > l.hi[1] {
                return None;
            }
            Some(&self.segments[l.first as usize..l.last as usize])
        })
    }
}

impl FloodQueue {
    fn new() -> Self {
        Self {
            last: 0,
            occupied: 0,
            buckets: std::array::from_fn(|_| Vec::new()),
        }
    }

    fn bucket(&self, key: u128) -> usize {
        (u128::BITS - (self.last ^ key).leading_zeros()) as usize
    }

    fn push(&mut self, height: f64, cell: u32) {
        let bits = height.to_bits();
        let ordered = bits ^ if bits >> 63 == 0 { 1 << 63 } else { u64::MAX };
        let key = (u128::from(ordered) << 32) | u128::from(cell);
        debug_assert!(key >= self.last);
        let i = self.bucket(key);
        self.buckets[i].push(key);
        self.occupied |= 1 << i;
    }

    fn pop(&mut self) -> Option<(f64, u32)> {
        if self.buckets[0].is_empty() {
            if self.occupied == 0 {
                return None;
            }
            let i = self.occupied.trailing_zeros() as usize;
            self.occupied &= !(1 << i);
            self.last = *self.buckets[i].iter().min().unwrap();
            let mut pending = std::mem::take(&mut self.buckets[i]);
            for key in pending.drain(..) {
                let i = self.bucket(key);
                self.buckets[i].push(key);
                self.occupied |= 1 << i;
            }
            self.buckets[i] = pending;
        }
        let key = self.buckets[0].pop().unwrap();
        if self.buckets[0].is_empty() {
            self.occupied &= !1;
        }
        let ordered = (key >> 32) as u64;
        let bits = ordered ^ if ordered >> 63 == 0 { u64::MAX } else { 1 << 63 };
        Some((f64::from_bits(bits), key as u32))
    }
}

const NB: [(i64, i64); 8] = [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)];

// Land is inset by three percent, so neither it nor the ocean border can touch a grid edge.
const NB_OFFSET: [isize; 8] = [
    -(N as isize) - 1,
    -(N as isize),
    -(N as isize) + 1,
    -1,
    1,
    N as isize - 1,
    N as isize,
    N as isize + 1,
];

struct Drain {
    land: Vec<bool>,
    border: Vec<u32>,
}
impl Drain {
    /// Hollows filled to their spill point with a tiny slope, so every land cell drains; and the land cells in the
    /// order they were reached, lowest first (each after the cell it drains to).
    fn flood(&self, h: &[f64]) -> (Vec<f64>, Vec<u32>) {
        const EPS: f64 = 1e-4;
        let mut filled = h.to_vec();
        let mut done: Vec<bool> = self.land.iter().map(|l| !l).collect();
        let mut heap = FloodQueue::new();
        for &c in &self.border {
            heap.push(h[c as usize], c);
        }
        let mut order = Vec::with_capacity(N * N / 3);
        while let Some((lvl, c)) = heap.pop() {
            // in the order they leave the heap, lowest first: a cell's steepest way down is always lower, so earlier
            if self.land[c as usize] {
                order.push(c);
            }
            for offset in NB_OFFSET {
                let i = (c as isize + offset) as usize;
                if !done[i] {
                    done[i] = true;
                    let v = if h[i] > lvl + EPS { h[i] } else { lvl + EPS };
                    filled[i] = v;
                    heap.push(v, i as u32);
                }
            }
        }
        (filled, order)
    }

    /// Each cell's steepest-descent neighbour on the filled surface (itself at sea), and the distance to it.
    fn receivers(&self, f: &[f64]) -> (Vec<u32>, Vec<f64>) {
        let mut output = vec![(0, CELL); N * N];
        let neighbours = NB.map(|(dz, dx)| CELL * ((dz * dz + dx * dx) as f64).sqrt());
        ops::rows(&mut output, N, |start, strip| {
            for (c, out) in (start..).zip(strip) {
                *out = (c as u32, CELL);
                if !self.land[c] {
                    continue;
                }
                let mut best = 0.0;
                for (offset, d) in NB_OFFSET.into_iter().zip(neighbours) {
                    let i = (c as isize + offset) as usize;
                    let s = (f[c] - f[i]) / d;
                    if s > best {
                        best = s;
                        *out = (i as u32, d);
                    }
                }
            }
        });
        output.into_iter().unzip()
    }
}

fn accumulate(rec: &[u32], order: &[u32], weight: &[f64]) -> Vec<f64> {
    let mut q = weight.to_vec();
    for &c in order.iter().rev() {
        let r = rec[c as usize] as usize;
        if r != c as usize {
            q[r] += q[c as usize];
        }
    }
    q
}

struct Continent {
    c: [f64; 2],
    r: f64,
    aspect: f64,
    angle: f64,
    lobes: Vec<[f64; 5]>,
}

pub fn generate(world_seed: u64, tx: i32, tz: i32) -> Tile {
    let mut rng = Rng::new(ops::mix(&[
        world_seed,
        tx as i64 as u64,
        tz as i64 as u64,
        0xC0_17_1E_17,
    ]));
    let n = N;
    let noise =
        |rng: &mut Rng, period: f64, oct: u32, gain: f64| ops::smooth_noise(rng, n, WORLD_KM, period, oct, gain);
    let zc = |c: usize| (c / n) as f64 * KM;
    let xc = |c: usize| (c % n) as f64 * KM;
    let w = WORLD_KM;

    // ---- continents
    let mut seeds: Vec<Continent> = Vec::new();
    let margin = w * 0.1;
    for _ in 0..20000 {
        if seeds.len() == CONTINENTS {
            break;
        }
        let (p, r, asp) = if seeds.is_empty() {
            // the first at the tile's centre (at the world's origin, where the spawn is sought)
            ([w / 2.0, w / 2.0], rng.uniform(0.15, 0.16) * w, rng.uniform(1.4, 1.9))
        } else {
            (
                [rng.uniform(margin, w - margin), rng.uniform(margin, w - margin)],
                rng.uniform(0.085, 0.16) * w,
                rng.uniform(1.4, 2.4),
            )
        };
        let ok = seeds
            .iter()
            .all(|s| ((p[0] - s.c[0]).powi(2) + (p[1] - s.c[1]).powi(2)).sqrt() > 1.25 * (r + s.r));
        let angle = rng.uniform(-35.0, 35.0).to_radians();
        let k = rng.int(2, 5);
        let lobes = (0..k)
            .map(|_| {
                [
                    rng.uniform(-0.75, 0.75),
                    rng.uniform(-0.9, 0.9),
                    rng.uniform(0.3, 0.6),
                    rng.uniform(1.0, 2.5),
                    rng.uniform(0.0, std::f64::consts::PI),
                ]
            })
            .collect();
        if ok {
            seeds.push(Continent {
                c: p,
                r,
                aspect: asp,
                angle,
                lobes,
            });
        }
    }
    let wx0 = noise(&mut rng, w / 5.0, 4, 0.5);
    let wz0 = noise(&mut rng, w / 5.0, 4, 0.5);
    let fx = noise(&mut rng, w / 30.0, 3, 0.5);
    let fz = noise(&mut rng, w / 30.0, 3, 0.5);
    let warp_x: Vec<f64> = (0..n * n).map(|c| wx0[c] * w * 0.07 + fx[c] * w * 0.012).collect();
    let warp_z: Vec<f64> = (0..n * n).map(|c| wz0[c] * w * 0.07 + fz[c] * w * 0.012).collect();
    let mid = n / 2 * n + n / 2;
    seeds[0].c[0] += warp_z[mid];
    seeds[0].c[1] += warp_x[mid];
    let c1 = noise(&mut rng, w / 12.0, 7, 0.62);
    let c2 = noise(&mut rng, w / 45.0, 5, 0.6);
    let mut best = vec![-9.0f64; n * n];
    let mut owner = vec![0u8; n * n];
    let mut along = vec![vec![0f32; n * n]; seeds.len()];
    for (i, s) in seeds.iter().enumerate() {
        let (ca, sa) = (s.angle.cos(), s.angle.sin());
        let (hl, hw) = (s.r * s.aspect.sqrt(), s.r / s.aspect.sqrt());
        let lobes: Vec<_> = s
            .lobes
            .iter()
            .map(|l| (l, l[4].cos(), l[4].sin(), l[3].sqrt()))
            .collect();
        let mut shape = vec![0.0; n * n];
        ops::rows(&mut shape, n, |start, strip| {
            for (c, value) in (start..).zip(strip) {
                let dz = zc(c) + warp_z[c] - s.c[0];
                let dx = xc(c) + warp_x[c] - s.c[1];
                let an = (dz * ca + dx * sa) / hl;
                let bn = (-dz * sa + dx * ca) / hw;
                let mut sh = 1.0 - (an * an + bn * bn).sqrt();
                for &(l, cl, sl, aspect) in &lobes {
                    let (pa, pb) = ((an - l[0]) / l[2], (bn - l[1]) / l[2]);
                    let (u, v) = (pa * cl + pb * sl, -pa * sl + pb * cl);
                    sh = sh.max((1.0 - ((u / aspect).powi(2) + (v * aspect).powi(2)).sqrt()) * l[2]);
                }
                *value = sh + 0.3 * (c1[c] + 0.6 * c2[c]);
            }
        });
        ops::rows(&mut along[i], n, |start, strip| {
            for (c, value) in (start..).zip(strip) {
                let dz = zc(c) + warp_z[c] - s.c[0];
                let dx = xc(c) + warp_x[c] - s.c[1];
                *value = ((dz * ca + dx * sa) / hl) as f32;
            }
        });
        for (c, sh) in shape.into_iter().enumerate() {
            if sh > best[c] {
                best[c] = sh;
                owner[c] = i as u8;
            }
        }
    }
    let isles = noise(&mut rng, w / 40.0, 4, 0.5);
    let mut land: Vec<bool> = (0..n * n)
        .map(|c| {
            let edge = zc(c).min(xc(c)).min(w - zc(c)).min(w - xc(c)) < w * 0.03;
            (best[c] > 0.0 || (isles[c] > 0.62 && best[c] > -0.35)) && !edge
        })
        .collect();
    land = ops::dilate(&ops::erode(&land, n), n);
    let ocean: Vec<bool> = land.iter().map(|l| !l).collect();
    let coast_km: Vec<f64> = ops::distance(&land, n).iter().map(|d| d * KM).collect();
    let sea_km: Vec<f64> = ops::distance(&ocean, n).iter().map(|d| d * KM).collect();
    // across-axis values, again per continent, for the mountain belts
    let across_of = |s: &Continent, c: usize| {
        let (ca, sa) = (s.angle.cos(), s.angle.sin());
        let hw = s.r / s.aspect.sqrt();
        let dz = zc(c) + warp_z[c] - s.c[0];
        let dx = xc(c) + warp_x[c] - s.c[1];
        (-dz * sa + dx * ca) / hw
    };

    // ---- uplift
    let mut u = vec![0.0f64; n * n];
    let ridges: Vec<f64> = noise(&mut rng, w / 30.0, 4, 0.5)
        .iter()
        .map(|v| 1.0 - v.abs())
        .collect();
    let hills = noise(&mut rng, w / 25.0, 5, 0.55);
    for (i, s) in seeds.iter().enumerate() {
        let bend = noise(&mut rng, w / 8.0, 2, 0.5);
        let width = rng.uniform(0.13, 0.2);
        let ang = rng.uniform(-0.9, 0.9);
        let off = rng.uniform(0.15, 0.55);
        let second_k = rng.uniform(0.35, 0.6);
        let basins: Vec<[f64; 3]> = (0..rng.int(2, 6))
            .map(|_| {
                [
                    rng.uniform(-0.75, 0.75),
                    rng.uniform(-0.6, 0.7),
                    rng.uniform(0.07, 0.15),
                ]
            })
            .collect();
        ops::rows(&mut u, n, |start, strip| {
            for (c, value) in (start..).zip(strip) {
                if owner[c] as usize != i || !land[c] {
                    continue;
                }
                let a = along[i][c] as f64;
                let b = across_of(s, c);
                let spine_at = -0.42 + 0.2 * bend[c];
                let spine = (-((b - spine_at) / width).powi(2)).exp() * (1.2 - a.abs()).clamp(0.0, 1.0).sqrt();
                let second =
                    (-(((b - off) - ang * a) / (width * 1.4)).powi(2)).exp() * (0.95 - a.abs()).clamp(0.0, 1.0).sqrt();
                let belt = (spine * (0.7 + 0.3 * ridges[c])).max(second_k * second * (0.55 + 0.45 * ridges[c]));
                let base = (0.03 + 0.06 * (coast_km[c] / 15.0).clamp(0.0, 1.0)) * (0.4 + 0.9 * (hills[c] + 1.0) / 2.0);
                let mut v = base + belt;
                for bs in &basins {
                    v -= 0.45 * (-(((a - bs[0]) / (bs[2] * 1.6)).powi(2) + ((b - bs[1]) / bs[2]).powi(2))).exp();
                }
                *value = v * (coast_km[c] / 2.0).clamp(0.0, 1.0).powf(0.7);
            }
        });
    }

    // ---- climate
    let warm_noise = noise(&mut rng, w / 10.0, 4, 0.5);
    let rain_noise = noise(&mut rng, w / 9.0, 4, 0.5);
    let z0 = tz as f64 * SIZE - SIZE / 2.0;
    let warmth_of = |h: &[f64]| -> Vec<f64> {
        let mut wv = vec![0.5; n * n];
        for c in 0..n * n {
            wv[c] = if ocean[c] {
                ocean_warmth(z0 + (c / n) as f64 * CELL)
            } else {
                let s = &seeds[owner[c] as usize];
                let lat = if s.angle.cos() > 0.0 {
                    along[owner[c] as usize][c] as f64
                } else {
                    -(along[owner[c] as usize][c] as f64)
                };
                0.5 + 0.46 * lat.clamp(-1.1, 1.1)
            };
        }
        let mut g = ops::gaussian(&wv, n, 2.0 / KM);
        for c in 0..n * n {
            g[c] += 0.07 * warm_noise[c];
            g[c] += (0.5 - g[c]) * 0.2 * (-coast_km[c] / 8.0).exp();
            g[c] -= h[c].max(0.0) / 600.0;
        }
        g
    };
    let rainfall = |h: &[f64], warm: &[f64]| -> Vec<f64> {
        let hp: Vec<f64> = h.iter().map(|v| v.max(0.0)).collect();
        let hs = ops::gaussian(&hp, n, 1.0 / KM);
        let mut m = vec![1.0; n];
        let mut rain = vec![0.0; n * n];
        let mut prev: Vec<f64> = (0..n).map(|z| hs[z * n]).collect();
        let refill = 1.0 - (-KM / 5.0).exp();
        for x in 0..n {
            for z in 0..n {
                let c = z * n + x;
                let cap = 0.5 + 0.8 * warm[c].clamp(0.0, 1.2);
                let rise = (hs[c] - prev[z]).max(0.0);
                let rate = if ocean[c] {
                    0.02 * KM
                } else {
                    (0.05 * KM + 0.01 * rise).min(0.35)
                };
                let p = m[z] * cap * rate;
                rain[c] = p / KM;
                m[z] -= 0.6 * p / cap;
                if ocean[c] {
                    m[z] += refill * (1.0 - m[z]);
                }
                m[z] = m[z].clamp(0.0, 1.0);
                prev[z] = hs[c];
            }
            m = ops::gaussian_line(&m, 3.0 / KM);
        }
        let mut rain = ops::gaussian(&rain, n, 1.5 / KM);
        for c in 0..n * n {
            rain[c] *= 1.0 + 0.35 * rain_noise[c];
        }
        let mut on_land: Vec<f64> = (0..n * n).filter(|&c| land[c]).map(|c| rain[c]).collect();
        let p95 = ops::percentile(&mut on_land, 0.95).max(1e-9);
        for v in &mut rain {
            *v /= p95;
        }
        rain
    };

    // ---- uplift against river erosion
    let border: Vec<u32> = {
        let d = ops::dilate(&land, n);
        (0..n * n).filter(|&c| d[c] && ocean[c]).map(|c| c as u32).collect()
    };
    let drain = Drain {
        land: land.clone(),
        border,
    };
    let hn = noise(&mut rng, w / 20.0, 5, 0.5);
    let mut h: Vec<f64> = (0..n * n)
        .map(|c| {
            if land[c] {
                2.0 + 3.0 * (hn[c] + 1.0)
            } else {
                -40.0 - 0.6 * sea_km[c].min(120.0) * 1.5
            }
        })
        .collect();
    const K: f64 = 0.08;
    const M_EXP: f64 = 0.5;
    const D_HILL: f64 = 0.18;
    const UMAX: f64 = 10.0;
    let area = CELL * CELL / 1e6;
    let mut warm = warmth_of(&h);
    let mut rain = rainfall(&h, &warm);
    for step in 0..STEPS {
        let (filled, order) = drain.flood(&h);
        let (rec, dist) = drain.receivers(&filled);
        if step % 10 == 0 && step > 0 {
            warm = warmth_of(&h);
            rain = rainfall(&h, &warm);
        }
        let weight: Vec<f64> = rain.iter().map(|r| area * (0.25 + r)).collect();
        let q = accumulate(&rec, &order, &weight);
        let mut hf = h.clone();
        for &c in &order {
            let c = c as usize;
            let up = u[c] * UMAX;
            if filled[c] > h[c] + 0.5 {
                // under a lake: it only rises or sinks with the crust
                hf[c] = h[c] + up;
                continue;
            }
            let r = rec[c] as usize;
            let base = if filled[r] > h[r] + 0.5 { filled[r] } else { hf[r] };
            let f = K * (q[c] * 1e6).powf(M_EXP) / dist[c];
            hf[c] = (h[c] + up + f * base) / (1.0 + f);
        }
        // hillslope creep rounds the ridges
        let mut next = h.clone();
        ops::rows(&mut next, n, |start, strip| {
            for (c, value) in (start..).zip(strip) {
                if !land[c] {
                    continue;
                }
                let (i, j) = ((c / n) as i64, (c % n) as i64);
                let at = |i: i64, j: i64| hf[i.clamp(0, n as i64 - 1) as usize * n + j.clamp(0, n as i64 - 1) as usize];
                let lap = at(i - 1, j) + at(i + 1, j) + at(i, j - 1) + at(i, j + 1) - 4.0 * hf[c];
                *value = hf[c] + D_HILL * lap;
            }
        });
        h = next;
    }

    // ---- the final world
    let top = (0..n * n)
        .filter(|&c| land[c])
        .map(|c| h[c].max(0.0))
        .fold(1e-9, f64::max);
    let h: Vec<f64> = (0..n * n)
        .map(|c| {
            if !land[c] {
                h[c]
            } else if h[c] > 0.0 {
                PEAK * (h[c] / top).powf(1.15) + 1.0
            } else {
                1.0 + h[c] * PEAK / top
            }
        })
        .collect();
    let (filled, order) = drain.flood(&h);
    let (rec, dist) = drain.receivers(&filled);
    let warm = warmth_of(&h);
    let rain = rainfall(&h, &warm);
    let weight: Vec<f64> = rain.iter().map(|r| area * r).collect();
    let flow = accumulate(&rec, &order, &weight);
    let lake: Vec<bool> = (0..n * n).map(|c| land[c] && filled[c] - h[c] > 0.5).collect();

    // ---- vanilla's climate values
    let dry: Vec<bool> = (0..n * n).map(|c| land[c] && !lake[c]).collect();
    let wet: Vec<bool> = dry.iter().map(|d| !d).collect();
    let coast2: Vec<f64> = ops::distance(&dry, n).iter().map(|d| d * KM).collect();
    let sea2: Vec<f64> = ops::distance(&wet, n).iter().map(|d| d * KM).collect();
    // climate patches a few km across within the zones, from their own random stream so the terrain (whose rain
    // and uplift read the warmth) stays as it was
    let mut crng = Rng::new(ops::mix(&[world_seed, tx as i64 as u64, tz as i64 as u64, 0xC11_7A7C]));
    let tpatch = noise(&mut crng, PATCH_KM, 3, 0.5);
    let hpatch = noise(&mut crng, PATCH_KM * 0.8, 3, 0.5);
    let mut temperature = vec![0f32; n * n];
    for c in 0..n * n {
        let t = (warm[c] + h[c].max(0.0) / 600.0 - 0.5) * 2.3 + PATCH_TEMPERATURE * tpatch[c];
        temperature[c] = t.clamp(-1.0, 1.0) as f32;
    }
    let mut land_idx: Vec<usize> = (0..n * n).filter(|&c| land[c]).collect();
    land_idx.sort_by(|&a, &b| rain[a].total_cmp(&rain[b]).then(a.cmp(&b)));
    let rmax = rain.iter().cloned().fold(1e-9, f64::max);
    let mut humid = vec![0.0f64; n * n];
    for c in 0..n * n {
        humid[c] = (rain[c] / rmax * 2.0 - 1.0).clamp(-1.0, 1.0);
    }
    // land by its rank in rain (0 driest .. 1 wettest), shared out so each of vanilla's five humidity bands gets a
    // fifth of the land: its bands are uneven (the driest a third of the range), so an even spread of ranks would put
    // most land in the driest and wettest bands, and a whole region in one of them
    let mut rank = vec![-1.0f64; n * n];
    let cnt = land_idx.len().max(2);
    for (k, &c) in land_idx.iter().enumerate() {
        rank[c] = k as f64 / (cnt - 1) as f64;
    }
    let hnoise = noise(&mut rng, 20.0, 3, 0.5);
    let mut humidity: Vec<f32> = (0..n * n)
        .map(|c| {
            if rank[c] >= 0.0 {
                let q = (rank[c] + 0.08 * hnoise[c] + PATCH_HUMIDITY * hpatch[c]).clamp(0.0, 1.0);
                ops::interp(q, &HUMIDITY_SHARES, &HUMIDITY_BANDS) as f32
            } else {
                (humid[c] + 0.12 * hnoise[c]).clamp(-1.0, 1.0) as f32
            }
        })
        .collect();
    // the land's humidity out over the sea near it, for the warped lookup at the coast (see climate::spread_to_sea)
    super::climate::spread_to_sea(&mut humidity, &land, n, 8);
    let mush = noise(&mut rng, 25.0, 3, 0.5);
    let inner = |c: usize| zc(c).min(xc(c)).min(w - zc(c)).min(w - xc(c)) > 12.0;
    let remotest = (0..n * n)
        .filter(|&c| inner(c) && wet[c] && !land[c])
        .map(|c| sea2[c])
        .fold(0.0, f64::max);
    let continentalness: Vec<f32> = (0..n * n)
        .map(|c| {
            let inland = |d: f64| {
                ops::interp(
                    d,
                    &[0.0, 0.4, 1.2, 4.0, 12.0, 30.0],
                    &[-0.18, -0.16, -0.11, 0.03, 0.3, 0.9],
                )
            };
            if dry[c] {
                inland(coast2[c]) as f32
            } else if land[c] {
                // a lake: inland, as far as it is from the sea (its weirdness is a valley's, so vanilla gives it its
                // river biome, or a swamp, not an ocean's coral, wrecks and monuments)
                inland(coast_km[c]).max(-0.1) as f32
            } else {
                let mut v = ops::interp(sea2[c], &[0.0, 3.0, 12.0, 40.0], &[-0.2, -0.4, -0.6, -1.0]);
                // mushroom islands: rare patches of the remotest ocean, and always the remotest place itself
                if !land[c] && inner(c) && ((sea2[c] > 35.0 && mush[c] > 0.55) || sea2[c] >= (0.9 * remotest).max(15.0))
                {
                    v = -1.1;
                }
                v as f32
            }
        })
        .collect();
    let hp: Vec<f64> = h.iter().map(|v| v.max(0.0)).collect();
    let (gz, gx) = ops::gradient(&hp, n, CELL);
    let steep: Vec<f64> = (0..n * n).map(|c| gz[c].hypot(gx[c])).collect();
    let enoise = noise(&mut rng, 15.0, 4, 0.5);
    let mut ero: Vec<f64> = (0..n * n)
        .map(|c| (0.4 - 1.5 * (h[c] / 200.0).clamp(0.0, 1.0) - 8.0 * steep[c] + 0.5 * enoise[c]).clamp(-1.0, 1.0))
        .collect();
    let masked: Vec<f64> = (0..n * n).map(|c| if dry[c] { ero[c] } else { 1.0 }).collect();
    let behind = ops::box_min(&masked, n, ((4.0 / KM).round() as usize | 1).max(3));
    for c in 0..n * n {
        if dry[c] && coast2[c] < 1.5 {
            ero[c] = ero[c].min(behind[c] + 0.15);
        }
    }
    let erosion: Vec<f32> = ero.iter().map(|&v| v as f32).collect();
    let w1 = noise(&mut rng, 12.0, 4, 0.5);
    let w2 = noise(&mut rng, 4.0, 3, 0.5);
    let weirdness: Vec<f32> = (0..n * n)
        .map(|c| {
            if lake[c] {
                return 0.0;
            }
            let v = (w1[c] + 0.7 * w2[c] * (h[c] / 150.0).clamp(0.0, 1.0)).clamp(-1.0, 1.0);
            (v.signum() * v.abs().max(0.06)) as f32
        })
        .collect();
    let rough: Vec<f32> = (0..n * n)
        .map(|c| {
            if land[c] {
                (2.0 + 0.05 * h[c].max(0.0) + 40.0 * steep[c]).clamp(2.0, 16.0) as f32
            } else {
                1.0
            }
        })
        .collect();

    // ---- the rivers, designed for Minecraft water
    let sm = ops::box_mean(&hp, n, ((1000.0 / CELL).round() as usize | 1).max(3));
    let (sz, sx) = ops::gradient(&sm, n, CELL);
    let mut water: Vec<bool> = (0..n * n)
        .map(|c| land[c] && (flow[c] >= STREAM || lake[c] || (flow[c] >= BROOK && sz[c].hypot(sx[c]) > 1.0 / 50.0)))
        .collect();
    // everything downstream of water is water (upstream cells first)
    for &c in order.iter().rev() {
        let c = c as usize;
        let r = rec[c] as usize;
        if water[c] && land[r] {
            water[r] = true;
        }
    }
    let wf: Vec<f64> = water.iter().map(|&v| if v { 1.0 } else { 0.0 }).collect();
    let grad: Vec<f64> = (0..n * n)
        .map(|c| {
            if !water[c] {
                return 0.0;
            }
            let r = rec[c] as usize;
            let below = if land[r] { h[r] } else { 0.0 };
            (h[c] - below).max(0.0) / dist[c].max(1.0)
        })
        .collect();
    let k = ((2000.0 / CELL).round() as usize | 1).max(3);
    let gw: Vec<f64> = (0..n * n).map(|c| grad[c] * wf[c]).collect();
    let (num, den) = (ops::box_mean(&gw, n, k), ops::box_mean(&wf, n, k));
    let slope: Vec<f64> = (0..n * n).map(|c| (num[c] / den[c].max(1e-6)).max(0.0)).collect();
    let rock = {
        let cells = ((n as f64 * CELL / 3000.0) as usize).max(2) + 3;
        let lattice: Vec<f32> = (0..cells * cells).map(|_| rng.f64() as f32).collect();
        let at = |i: usize| 1.0 + i as f64 * (cells as f64 - 3.0) / (n as f64 - 1.0);
        let v: Vec<f64> = (0..n * n)
            .map(|c| ops::bicubic(&lattice, cells, at(c / n), at(c % n)))
            .collect();
        let (lo, hi) = v.iter().fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
        v.iter()
            .map(|x| ((x - lo) / (hi - lo + 1e-9)).clamp(0.0, 1.0))
            .collect::<Vec<f64>>()
    };
    // which water cells have water flowing in (the others are springs, where a stream starts)
    let mut fed = vec![false; n * n];
    for c in 0..n * n {
        let r = rec[c] as usize;
        if water[c] && r != c {
            fed[r] = true;
        }
    }
    let mut surface = vec![0i32; n * n];
    let mut lake_level = vec![i16::MIN; n * n];
    for &c in &order {
        let c = c as usize;
        if !water[c] {
            continue;
        }
        let r = rec[c] as usize;
        let below = if !land[r] || r == c { 0 } else { surface[r] };
        if lake[c] {
            surface[c] = below.max((filled[c] - 0.3).floor() as i32).max(0);
            lake_level[c] = surface[c].clamp(-32000, 32000) as i16;
            continue;
        }
        if !fed[c] {
            // a spring: its stream starts on the level of the water below
            surface[c] = below;
            continue;
        }
        // a fall no taller than the land falls over a cell or few (more in hard rock), so the gorge it leaves
        // below as it holds the water down is short
        let step = if slope[c] > 1.0 / 50.0 {
            ((1.0 + 1.5 * rock[c]) * slope[c] * CELL).clamp(6.0, 10.0 + 25.0 * rock[c]).round() as i32
        } else if slope[c] > 1.0 / 170.0 {
            (3.0 + 5.0 * rock[c]).round() as i32
        } else {
            1
        };
        let ground = h[c].max(0.0).floor() as i32;
        surface[c] = if ground - below >= step { ground } else { below };
    }
    // ---- the watershed: the cell each cell's water leaves the land from (its basin), and each stream's order
    // (Strahler: 1 for a stream with none flowing in, one more where two of the same order meet)
    let mut basin = vec![u32::MAX; n * n];
    for &c in &order {
        let c = c as usize;
        let r = rec[c] as usize;
        basin[c] = if r == c || !land[r] { c as u32 } else { basin[r] };
    }
    let mut strahler = vec![0u8; n * n];
    let mut inflow = vec![(0u8, 0u8); n * n];
    // the main stream into each water cell: the largest flowing in
    let mut up = vec![u32::MAX; n * n];
    for &c in order.iter().rev() {
        let c = c as usize;
        if !water[c] {
            continue;
        }
        let (m, k) = inflow[c];
        let o = if m == 0 {
            1
        } else if k >= 2 {
            m.saturating_add(1)
        } else {
            m
        };
        strahler[c] = o;
        let r = rec[c] as usize;
        if r != c && water[r] {
            let t = &mut inflow[r];
            if o > t.0 {
                *t = (o, 1);
            } else if o == t.0 {
                t.1 = t.1.saturating_add(1);
            }
            if up[r] == u32::MAX || flow[c] > flow[up[r] as usize] {
                up[r] = c as u32;
            }
        }
    }
    // how dry (warm deserts; cool dry country much less) and how cold each cell is (0 .. 1)
    let arid = |c: usize| super::arid(temperature[c] as f64, humidity[c] as f64);
    let cold = |c: usize| super::smooth(-0.3, -0.6, temperature[c] as f64);
    // desert streams too small to last the dry season are washes, dry beds, unless one that lasts runs into them
    let mut lasting = vec![false; n * n];
    for &c in order.iter().rev() {
        let c = c as usize;
        if !water[c] {
            continue;
        }
        lasting[c] |= lake[c] || flow[c] >= WASH_FLOW || arid(c) < 0.5;
        let r = rec[c] as usize;
        if r != c && water[r] {
            lasting[r] |= lasting[c];
        }
    }

    let centre = |c: usize| {
        [
            ((c % n) as f64 - (n / 2) as f64) * CELL,
            ((c / n) as f64 - (n / 2) as f64) * CELL,
        ]
    };
    let jitter = |c: usize| {
        let hsh = ops::mix(&[world_seed, tx as i64 as u64, tz as i64 as u64, c as u64]);
        let a = ((hsh & 0xffff) as f64 / 65535.0 - 0.5) * CELL * 0.5;
        let b = (((hsh >> 16) & 0xffff) as f64 / 65535.0 - 0.5) * CELL * 0.5;
        [a, b]
    };
    let point = |c: usize| {
        let p = centre(c);
        let j = if land[c] { jitter(c) } else { [0.0, 0.0] };
        [p[0] + j[0], p[1] + j[1]]
    };
    // a cell's own random numbers (0 .. 1), apart from the terrain's
    let chance = |c: usize, salt: u64| {
        (ops::mix(&[world_seed, tx as i64 as u64, tz as i64 as u64, c as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
    };
    let cell_of = |p: [f64; 2]| {
        let i = (p[1] / CELL + (n / 2) as f64).round().clamp(0.0, (n - 1) as f64) as usize;
        let j = (p[0] / CELL + (n / 2) as f64).round().clamp(0.0, (n - 1) as f64) as usize;
        i * n + j
    };

    // ---- each stretch's character, from its climate, its rock and its gradient
    let mut plan_of = vec![u32::MAX; n * n];
    let mut plans: Vec<Plan> = Vec::new();
    for c in 0..n * n {
        if !water[c] {
            continue;
        }
        let r = rec[c] as usize;
        if r == c || (lake[c] && lake[r]) {
            continue;
        }
        let q = flow[c].max(1e-3);
        let (dry, cold, hard) = (arid(c), cold(c), rock[c]);
        let s = slope[c];
        // lowland: meanders where the gradient is gentle
        let low = 1.0 - super::smooth(1.0 / 900.0, 1.0 / 150.0, s);
        // braided: many threads between gravel bars, in dry or cold country on a middling gradient
        let braid = if q >= BRAID_FLOW && !lake[c] {
            super::smooth(0.35, 0.75, dry.max(cold)) * super::smooth(1.0 / 2500.0, 1.0 / 900.0, s)
                * (1.0 - super::smooth(1.0 / 120.0, 1.0 / 60.0, s))
        } else {
            0.0
        };
        let wet = 1.0 - dry;
        // (a wash's floods run straight down its fan: barely winding)
        let meander = if lake[c] {
            0.0
        } else {
            low * (1.0 - 0.75 * hard) * (1.0 - braid) * (0.45 + 0.55 * wet) * if lasting[c] { 1.0 } else { 0.25 }
        };
        let mut width = (2.5 * q.powf(0.45)).clamp(3.0, 80.0);
        let mut depth = (1.0 + 0.8 * q.powf(0.3)).clamp(2.0, 12.0);
        width *= 1.0 + 0.9 * braid;
        depth *= 1.0 - 0.5 * braid;
        // a wash: broad and flat-floored, cut by flash floods
        if !lasting[c] {
            width *= 1.8;
            depth *= 0.7;
        }
        let speed = if lake[c] { 0.3 } else { (0.6 + 0.35 * q.log10() + 30.0 * s.sqrt()).clamp(0.5, 4.0) };
        // the walls: steep in hard rock and dry country (canyons), gentle in soft rock
        let wall = (1.35 - 1.0 * hard) * (1.0 - 0.3 * dry);
        let (pa, pb) = (point(c), point(r));
        let len = (pb[0] - pa[0]).hypot(pb[1] - pa[1]).max(1.0);
        let wave = (MEANDER_WAVE * width).clamp(120.0, 1400.0);
        let k = ((2.0 * len / wave).round() as u32).max(1);
        let wave = 2.0 * len / k as f64;
        let mut amp = (meander * 0.3 * wave).min(0.3 * len).min(MEANDER_MAX);
        if q < STREAM * 2.0 {
            amp *= 0.5;
        }
        plan_of[c] = plans.len() as u32;
        plans.push(Plan {
            c: c as u32,
            width,
            depth,
            speed,
            wall: wall.max(0.25),
            braid,
            meander,
            k,
            amp,
            wave,
            sign: 1.0,
            dry: !lasting[c],
        });
    }
    // the meanders' sides: down the main stream each bend carries on from the one below (so it curves on smoothly
    // through each cell's point), elsewhere at random
    for &c in &order {
        let c = c as usize;
        let Some(i) = plans_at(&plan_of, c) else { continue };
        let r = rec[c] as usize;
        let sign = match plans_at(&plan_of, r) {
            Some(j) if up[r] == c as u32 => plans[j].sign * if plans[i].k % 2 == 1 { -1.0 } else { 1.0 },
            _ => {
                if chance(c, 0x5161) < 0.5 {
                    -1.0
                } else {
                    1.0
                }
            }
        };
        plans[i].sign = sign;
    }

    let mut segments: Vec<Segment> = Vec::new();
    let mut links: Vec<[u32; 2]> = Vec::new();
    let mut deltas: Vec<Delta> = Vec::new();
    let mut waterfalls = 0;
    let mut oxbows = 0;
    let mut falls: Vec<[f32; 4]> = Vec::new();
    for plan in &plans {
        let c = plan.c as usize;
        let r = rec[c] as usize;
        let down = if land[r] { surface[r] } else { 0 };
        let level = (63 + down) as f32;
        let drop = if fed[c] && !lake[c] { (surface[c] - down).max(0) } else { 0 };
        if surface[c] - down >= FALL {
            waterfalls += 1;
            let p = point(c);
            falls.push([p[0] as f32, p[1] as f32, (63 + surface[c]) as f32, (surface[c] - down) as f32]);
        }
        // the centre line: a smooth curve through the cells' points (the main stream in above, the water below),
        // swung from side to side in its bends
        let p1 = point(c);
        let p2 = point(r);
        let p0 = if up[c] != u32::MAX { point(up[c] as usize) } else { [2.0 * p1[0] - p2[0], 2.0 * p1[1] - p2[1]] };
        let p3 = if land[r] && water[r] && rec[r] as usize != r {
            point(rec[r] as usize)
        } else {
            [2.0 * p2[0] - p1[0], 2.0 * p2[1] - p1[1]]
        };
        let base = |t: f64| catmull(p0, p1, p2, p3, t);
        let (k, amp, sign) = (plan.k as f64, plan.amp, plan.sign);
        let (phase, skew) = (chance(c, 0x5EA), 0.3 * (chance(c, 0x5EB) - 0.5));
        let at = |t: f64| {
            let (p, d) = base(t);
            let l = d[0].hypot(d[1]).max(1e-9);
            // each bend its own size, and leaning downstream
            let th = std::f64::consts::PI * k * t;
            let size = 1.0 + 0.35 * (std::f64::consts::TAU * (0.7 * t + phase)).sin();
            let o = amp * sign * size * (th.sin() + skew * (2.0 * th).sin()) / (1.0 + skew.abs() * 0.5);
            [p[0] - d[1] / l * o, p[1] + d[0] / l * o]
        };
        // a spring's stream starts where the ground, falling toward the water below, is a few blocks above it
        let rise = h[c] - down as f64;
        let t0 = if fed[c] || lake[c] || rise <= 4.0 { 0.0 } else { (1.0 - 4.0 / rise).min(0.85) };
        let len = (p2[0] - p1[0]).hypot(p2[1] - p1[1]) * (1.0 - t0);
        let piece = if amp < 2.0 { 64.0 } else { (plan.wave / 10.0).clamp(14.0, 60.0) };
        let pieces = ((len / piece).ceil() as usize).clamp(1, 32);
        let half = (plan.width / 2.0) as f32;
        let q = flow[c].max(1e-3);
        let first = segments.len() as u32;
        let mut last = at(t0);
        for i in 1..=pieces {
            let t = t0 + (1.0 - t0) * i as f64 / pieces as f64;
            let next = at(t);
            segments.push(Segment {
                a: [last[0] as f32, last[1] as f32],
                b: [next[0] as f32, next[1] as f32],
                level,
                half,
                depth: plan.depth as f32,
                speed: plan.speed as f32,
                flow: q as f32,
                drop: if i == 1 { drop as f32 } else { 0.0 },
                // a plunge pool at the foot of a fall or a cascade
                pool: if i == 1 && drop >= 3 {
                    (1.4 * plan.width / 2.0 + 0.25 * drop as f64).clamp(3.0, 14.0) as f32
                } else {
                    0.0
                },
                wall: plan.wall as f32,
                open: (QUIET_OPEN * (plan.wall / 1.35).clamp(0.25, 1.0)) as f32,
                braid: plan.braid as f32,
                order: strahler[c],
                still: lake[c],
                dry: plan.dry,
            });
            last = next;
        }
        links.push([first, segments.len() as u32]);

        // an oxbow lake: a bend of the river cut off on its floodplain, beyond a strong bend's crest
        if plan.meander > 0.4 && plan.width >= 6.0 && amp >= 0.12 * plan.wave && !plan.dry && chance(c, 0x0B0) < OXBOW {
            let j = (chance(c, 0x0B1) * k).floor().min(k - 1.0);
            let tc = (j + 0.5) / k;
            if tc > t0 {
                let crest = at(tc);
                let (_, d) = base(tc);
                let l = d[0].hypot(d[1]).max(1e-9);
                let side = sign * (std::f64::consts::PI * k * tc).sin().signum();
                let out = [-d[1] / l * side, d[0] / l * side];
                let radius = (0.22 * plan.wave).clamp(20.0, 70.0);
                let ox_half = (0.2 * plan.width).clamp(2.5, 7.0);
                let gap = plan.width / 2.0 + ox_half + 8.0 + 0.15 * radius;
                let o = [crest[0] + out[0] * (radius + gap), crest[1] + out[1] * (radius + gap)];
                let oc = cell_of(o);
                // on the river's own floodplain, a little above its water, with no other water near
                let inside = (1..n - 1).contains(&(oc % n)) && (1..n - 1).contains(&(oc / n));
                let above = h[oc] - f64::from(down);
                let plain = inside && land[oc] && !water[oc] && (-1.0..5.0).contains(&above) && h[oc] > 1.5;
                let clear = plain && NB.iter().all(|&(dz, dx)| {
                    let i = (oc as i64 + dz * n as i64 + dx) as usize;
                    !water[i] || i == c || i == r || i as u32 == up[c]
                });
                if clear {
                    let first = segments.len() as u32;
                    let axis = (out[1]).atan2(out[0]);
                    let sweep = 2.0;
                    let arc = |u: f64| {
                        let a = axis - sweep + 2.0 * sweep * u;
                        [o[0] + radius * a.cos(), o[1] + radius * a.sin()]
                    };
                    const PIECES: usize = 14;
                    for i in 0..PIECES {
                        let (u0, u1) = (i as f64 / PIECES as f64, (i + 1) as f64 / PIECES as f64);
                        let (a, b) = (arc(u0), arc(u1));
                        let taper = 0.45 + 0.55 * (std::f64::consts::PI * (u0 + u1) / 2.0).sin();
                        segments.push(Segment {
                            a: [a[0] as f32, a[1] as f32],
                            b: [b[0] as f32, b[1] as f32],
                            level,
                            half: (ox_half * taper) as f32,
                            depth: (0.6 * plan.depth).max(2.0) as f32,
                            speed: 0.0,
                            flow: q as f32,
                            drop: 0.0,
                            pool: 0.0,
                            // a floodplain's shallow hollow, not a trench
                            wall: OXBOW_WALL as f32,
                            open: QUIET_OPEN as f32,
                            braid: 0.0,
                            order: 0,
                            still: true,
                            dry: false,
                        });
                    }
                    links.push([first, segments.len() as u32]);
                    oxbows += 1;
                }
            }
        }

        // a delta: a big river reaching a low coast (where it crosses the shore: the map's land runs on under the
        // sea in drowned valleys) spreads into distributaries over a plain of low islands
        let shore = |c: usize| !land[c] || h[c] < DELTA_SHORE;
        if !shore(c) && shore(r) && q >= DELTA_FLOW && h[c] < 6.0 && !plan.dry && !lake[c] {
            let mut apex = c;
            for _ in 0..2 {
                let u = up[apex];
                if u == u32::MAX || lake[u as usize] || surface[u as usize] != 0 || h[u as usize] > 8.0 {
                    break;
                }
                apex = u as usize;
            }
            // the way out to sea: a few cells on down the water
            let mut e = r;
            for _ in 0..4 {
                let next = rec[e] as usize;
                if next == e {
                    break;
                }
                e = next;
            }
            let a = point(apex);
            let e = point(e);
            let reach = (e[0] - a[0]).hypot(e[1] - a[1]).max(CELL);
            let dir = [(e[0] - a[0]) / reach, (e[1] - a[1]) / reach];
            let reach = reach.min(DELTA_REACH);
            let extra = ((q / DELTA_FLOW).sqrt() * 1.5).round().clamp(2.0, 4.0) as usize;
            let spread = DELTA_SPREAD;
            let mut made = 0;
            for j in 0..extra {
                // fanned to both sides, at random within its share
                let side = if j % 2 == 0 { 1.0 } else { -1.0 };
                let share = (j / 2 + 1) as f64 / ((extra + 1) / 2) as f64;
                let angle = side * spread * (0.35 + 0.65 * share) * (0.8 + 0.4 * chance(c, 0xDE1 + j as u64));
                let (ca, sa) = (angle.cos(), angle.sin());
                let d = [dir[0] * ca - dir[1] * sa, dir[0] * sa + dir[1] * ca];
                let long = reach * (1.0 + 0.3 * chance(c, 0xDE2 + j as u64)) + DELTA_SEAWARD;
                // winding: through two points swung to either side of the straight line
                let swing = (0.12 + 0.08 * chance(c, 0xDE3 + j as u64)) * long;
                let turn = if chance(c, 0xDE4 + j as u64) < 0.5 { 1.0 } else { -1.0 };
                let at = |f: f64, side: f64| {
                    [a[0] + d[0] * long * f - d[1] * side * swing, a[1] + d[1] * long * f + d[0] * side * swing]
                };
                let (m1, m2) = (at(0.33, turn), at(0.67, -0.8 * turn));
                let end = [a[0] + d[0] * long, a[1] + d[1] * long];
                let before = [a[0] - dir[0] * 200.0, a[1] - dir[1] * 200.0];
                let after = [end[0] + d[0] * 200.0, end[1] + d[1] * 200.0];
                let mut path = vec![a];
                for (q0, q1, q2, q3) in [(before, a, m1, m2), (a, m1, m2, end), (m1, m2, end, after)] {
                    let span = (q2[0] - q1[0]).hypot(q2[1] - q1[1]);
                    let pieces = ((span / 30.0).ceil() as usize).clamp(2, 24);
                    for i in 1..=pieces {
                        path.push(catmull(q0, q1, q2, q3, i as f64 / pieces as f64).0);
                    }
                }
                // across low ground to the sea, and a little way out: no distributary cuts a gorge through a hill
                // or ends on dry land
                let Some(sea) = path.iter().position(|&pp| shore(cell_of(pp))) else { continue };
                if path[..sea].iter().any(|&pp| h[cell_of(pp)] >= 8.0) {
                    continue;
                }
                let mut out = 0.0;
                let mut keep = sea;
                while keep + 1 < path.len() && out < DELTA_SEAWARD {
                    out += (path[keep + 1][0] - path[keep][0]).hypot(path[keep + 1][1] - path[keep][1]);
                    keep += 1;
                }
                let first = segments.len() as u32;
                for w in path[..=keep].windows(2) {
                    let (last, next) = (w[0], w[1]);
                    segments.push(Segment {
                        a: [last[0] as f32, last[1] as f32],
                        b: [next[0] as f32, next[1] as f32],
                        level: 63.0,
                        half: (0.6 * plan.width / 2.0).max(2.5) as f32,
                        depth: (0.6 * plan.depth).max(2.0) as f32,
                        speed: 0.6,
                        flow: (q / (extra + 1) as f64) as f32,
                        drop: 0.0,
                        pool: 0.0,
                        wall: plan.wall.max(1.0) as f32,
                        open: QUIET_OPEN as f32,
                        braid: 0.0,
                        order: strahler[c],
                        still: false,
                        dry: false,
                    });
                }
                links.push([first, segments.len() as u32]);
                made += 1;
            }
            if made > 0 {
                deltas.push(Delta {
                    apex: [a[0] as f32, a[1] as f32],
                    dir: [dir[0] as f32, dir[1] as f32],
                    reach: (reach + DELTA_SEAWARD) as f32,
                    spread: spread as f32,
                });
            }
        }
    }
    // which stretches reach each cell (out to the channel's walls and banks)
    let mut lists: Vec<Vec<u32>> = vec![Vec::new(); n * n];
    let links: Vec<Link> = links
        .iter()
        .map(|l| {
            let pieces = &segments[l[0] as usize..l[1] as usize];
            let reach = pieces.iter().map(|s| s.half.max(s.pool)).fold(0.0f32, f32::max)
                + pieces.iter().map(|s| super::valley::reach(s) as f32).fold(0.0f32, f32::max);
            Link {
                first: l[0],
                last: l[1],
                lo: [
                    pieces.iter().map(|s| s.a[0].min(s.b[0])).fold(f32::MAX, f32::min) - reach,
                    pieces.iter().map(|s| s.a[1].min(s.b[1])).fold(f32::MAX, f32::min) - reach,
                ],
                hi: [
                    pieces.iter().map(|s| s.a[0].max(s.b[0])).fold(f32::MIN, f32::max) + reach,
                    pieces.iter().map(|s| s.a[1].max(s.b[1])).fold(f32::MIN, f32::max) + reach,
                ],
            }
        })
        .collect();
    for (k, l) in links.iter().enumerate() {
        let cell = |v: f32| (v as f64 / CELL + (n / 2) as f64).round() as i64;
        for i in cell(l.lo[1]).max(0)..=cell(l.hi[1]).min(n as i64 - 1) {
            for j in cell(l.lo[0]).max(0)..=cell(l.hi[0]).min(n as i64 - 1) {
                lists[i as usize * n + j as usize].push(k as u32);
            }
        }
    }
    let mut start = Vec::with_capacity(n * n + 1);
    let mut index = Vec::new();
    for l in &lists {
        start.push(index.len() as u32);
        index.extend_from_slice(l);
    }
    start.push(index.len() as u32);

    let height: Vec<f32> = (0..n * n)
        .map(|c| {
            if land[c] {
                h[c] as f32
            } else {
                (h[c] * OCEAN_SCALE) as f32
            }
        })
        .collect();
    Tile {
        height,
        temperature,
        humidity,
        continentalness,
        erosion,
        weirdness,
        rough,
        lake: lake_level,
        #[cfg(test)]
        receivers: rec,
        segments,
        links,
        start,
        index,
        basin: basin.iter().enumerate().map(|(c, &b)| if b == u32::MAX { c as u32 } else { b }).collect(),
        stream_order: strahler,
        deltas,
        oxbows,
        waterfalls,
        falls: {
            falls.sort_by(|a, b| b[3].total_cmp(&a[3]));
            falls
        },
    }
}
