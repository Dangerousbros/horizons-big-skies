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
const STREAM: f64 = 4.0;
pub const RIVER: f64 = 25.0;
const BROOK: f64 = 1.0;
/// Drops under RAPID blocks are rapids, under FALL cascades, else waterfalls.
pub const FALL: i32 = 10;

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
    /// Segments near each cell: index[start[c]..start[c + 1]].
    pub start: Vec<u32>,
    pub index: Vec<u32>,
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
    let humidity: Vec<f32> = (0..n * n)
        .map(|c| {
            if rank[c] >= 0.0 {
                let q = (rank[c] + 0.08 * hnoise[c] + PATCH_HUMIDITY * hpatch[c]).clamp(0.0, 1.0);
                ops::interp(q, &HUMIDITY_SHARES, &HUMIDITY_BANDS) as f32
            } else {
                (humid[c] + 0.12 * hnoise[c]).clamp(-1.0, 1.0) as f32
            }
        })
        .collect();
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
        let step = if slope[c] > 1.0 / 50.0 {
            (10.0 + 25.0 * rock[c]).round() as i32
        } else if slope[c] > 1.0 / 170.0 {
            (3.0 + 5.0 * rock[c]).round() as i32
        } else {
            1
        };
        let ground = h[c].max(0.0).floor() as i32;
        surface[c] = if ground - below >= step { ground } else { below };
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
        [(p[0] + j[0]) as f32, (p[1] + j[1]) as f32]
    };
    let mut segments = Vec::new();
    let mut waterfalls = 0;
    let mut falls: Vec<[f32; 4]> = Vec::new();
    for c in 0..n * n {
        if !water[c] {
            continue;
        }
        let r = rec[c] as usize;
        if r == c || (lake[c] && lake[r]) {
            continue;
        }
        let down = if land[r] { surface[r] } else { 0 };
        if surface[c] - down >= FALL {
            waterfalls += 1;
            let p = point(c);
            falls.push([p[0], p[1], (63 + surface[c]) as f32, (surface[c] - down) as f32]);
        }
        let q = flow[c].max(1e-3);
        let width = (2.5 * q.powf(0.45)).clamp(3.0, 80.0);
        let depth = (1.0 + 0.8 * q.powf(0.3)).clamp(2.0, 12.0);
        let speed = if lake[c] {
            0.3
        } else {
            (0.6 + 0.35 * q.log10() + 30.0 * slope[c].sqrt()).clamp(0.5, 4.0)
        };
        let (pa, pb) = (point(c), point(r));
        // a spring's stream starts where the ground, falling toward the water below, is a few blocks above it
        let rise = h[c] - down as f64;
        let t0 = if fed[c] || lake[c] || rise <= 4.0 {
            0.0
        } else {
            (1.0 - 4.0 / rise).min(0.85) as f32
        };
        segments.push(Segment {
            a: [pa[0] + (pb[0] - pa[0]) * t0, pa[1] + (pb[1] - pa[1]) * t0],
            b: pb,
            level: (63 + down) as f32,
            half: (width / 2.0) as f32,
            depth: depth as f32,
            speed: speed as f32,
            flow: q as f32,
            drop: if fed[c] && !lake[c] {
                (surface[c] - down).max(0) as f32
            } else {
                0.0
            },
        });
    }
    // which segments reach each cell (out to the channel's walls and banks)
    let mut lists: Vec<Vec<u32>> = vec![Vec::new(); n * n];
    for (k, s) in segments.iter().enumerate() {
        let reach = s.half as f64 + super::REACH;
        let lo_x = s.a[0].min(s.b[0]) as f64 - reach;
        let hi_x = s.a[0].max(s.b[0]) as f64 + reach;
        let lo_z = s.a[1].min(s.b[1]) as f64 - reach;
        let hi_z = s.a[1].max(s.b[1]) as f64 + reach;
        let cell = |v: f64| (v / CELL + (n / 2) as f64).round() as i64;
        for i in cell(lo_z).max(0)..=cell(hi_z).min(n as i64 - 1) {
            for j in cell(lo_x).max(0)..=cell(hi_x).min(n as i64 - 1) {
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
        start,
        index,
        waterfalls,
        falls: {
            falls.sort_by(|a, b| b[3].total_cmp(&a[3]));
            falls
        },
    }
}
