//! One tile of the Continents map: 16 km square, 512 x 512 cells of 32 blocks, ringed by sea so tiles join anywhere.
//! Each holds an archipelago of mountainous landmasses, made the way the land itself is made:
//!
//! - the land: noise thresholded to a share of the tile, with islets offshore, and sounds cut from the furthest
//!   inland point out to the sea until no land is more than WIDEST from it (fjords into the widest land);
//! - the rock: uplift rising inland from the coast, highest in massifs and along ridges that run with a strike (the
//!   country's grain), low along old troughs; hardness that varies (hard and soft regions, hard dykes, hard beds in
//!   layered country). The landforms come from here, before erosion, not from shapes laid over the map afterwards;
//! - uplift against river erosion (the stream-power law solved implicitly, Braun and Willett 2013) on the 32-block
//!   cells, with hillslope creep, from a surface rough at the scale of a cell so flow gathers into branching nets;
//!   hollows filled by priority flood (Barnes et al. 2014), so every cell drains to the sea;
//! - the sea then rises over the land's foot, drowning the lower valleys into inlets that reach inland;
//! - streams in every valley from small catchments: each channel's water level is the running minimum, downstream,
//!   of the ground about its line less the valley it cuts (deeper as it gathers water and the higher the country,
//!   none at the shore), in whole blocks; a tributary joins at the joined stream's level, and where one stream
//!   passes close by a lower one it comes down to where that one's valley side stands, so no water spills between
//!   them. So each descends in one-block steps and falls only where its own profile steps;
//! - in cold country, a strandflat: the low ground by the sea reshaped broader and gentler (before the drainage);
//! - temperature by latitude (continuous from tile to tile), the sea's moderation, districts and height, rain from a
//!   westerly wind (rain shadows), and vanilla's climate values from those.
//!
//! `World::column` (mod.rs) builds the ground at each block from this: the map's height, cut to each channel's level
//! plus a rise with distance from it.

use super::ops::{self, Rng};

pub const N: usize = 512;
pub const CELL: f64 = 32.0;
const KM: f64 = CELL / 1000.0;
const WORLD_KM: f64 = N as f64 * KM;
/// Blocks across a tile.
pub const SIZE: f64 = N as f64 * CELL;
/// No land nearer a tile's edge than this (blocks): the sea between tiles, at least twice it wide.
const MARGIN: f64 = 900.0;
/// The share of the tile's middle that is land (before the sea rises into the valleys).
const LAND: f64 = 0.7;
/// No land further than about this from the sea (blocks): wider land is cut by sounds.
const WIDEST: f64 = 1250.0;
/// The highest summit, blocks above sea level (each tile's a little more or less).
const PEAK: f64 = 205.0;
/// Erosion: steps, uplift a step at most (blocks), erodibility, the area exponent and hillslope creep (a step, in
/// cells squared).
const STEPS: usize = 80;
const UMAX: f64 = 6.0;
const K_ERODE: f64 = 0.115;
const M_EXP: f64 = 0.5;
const D_HILL: f64 = 0.12;
/// The sea's rise after erosion, as the share of the eroded land it covers: the valleys it reaches are inlets.
const DROWN: f64 = 0.2;
/// A channel holds a stream where this many cells (32 x 32 blocks each) drain through it.
pub const STREAM_CELLS: f32 = 14.0;
/// The deepest a stream cuts below the map's ground (blocks).
pub const INCISE: f64 = 34.0;
/// Channel samples, blocks apart along it.
const SAMPLE: f64 = 4.0;
/// How far a channel's cone (its level plus the rise out from it) reaches, blocks.
pub const REACH: f64 = 60.0;
/// A tributary meets the stream it joins at that stream's level, over this many blocks past its edge.
const JOIN: f64 = 5.0;
/// Waterfalls: drops of this many blocks or more.
pub const FALL: f32 = 4.0;
/// Cascades: a fall of this many blocks or more may come down in three steps; a big fall's plunge pool widens by a
/// block for each this many blocks of its drop (up to 3).
const CASCADE: (f64, f32) = (12.0, 6.0);

/// One piece of a channel: its centre line (blocks from the tile's centre, x and z), the water's surface (an absolute
/// y: water fills the blocks under it), its half width and depth, how far its water steps down at its start, and
/// how high the ground behind its start must stand over its water (the channel's own rise upstream within REACH).
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub level: f32,
    pub half: f32,
    pub depth: f32,
    pub step: f32,
    pub wall: f32,
    /// Below a fall: how high the wall it fell over stands over this piece's water, and how far upstream of this
    /// piece's start the fall is (blocks); 0 and infinity elsewhere.
    pub notch: f32,
    pub back: f32,
    /// A floodplain: how much wider than its own the flat floor beside the water runs (blocks), 0 for none.
    pub plain: f32,
}

/// A channel from one cell to the next downstream: its pieces[first..last], the box (blocks from the tile's centre)
/// out of which its cones reach nothing, the cell it starts in, the link its water goes on into (u32::MAX for the
/// sea), the area draining through it (km2), its current (blocks a second) and Strahler order.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub first: u32,
    pub last: u32,
    pub lo: [f32; 2],
    pub hi: [f32; 2],
    pub cell: u32,
    pub down: u32,
    pub area: f32,
    pub speed: f32,
    pub order: u8,
}

pub struct Tile {
    /// Blocks above sea level at each cell's centre (the sea's floor below 0).
    pub height: Vec<f32>,
    /// Blocks from the sea (0 in it), from cell centres.
    pub to_sea: Vec<f32>,
    /// The plains' ground (mod.rs, PLAINS): `height` eased down toward the valley floors where the plains lie, and
    /// then its hollows filled to their spill (the same as `height` elsewhere).
    pub eased: Vec<f32>,
    /// How much of a plain each cell is (0 to 1): its weight where the easing levelled the ground, 0 on a hill the
    /// plain left standing (PLAINS_DROP) and off the plains. The fine detail is damped by it (mod.rs).
    pub calm: Vec<f32>,
    /// How much of a glacial trough's floor each cell is (0 to 1, glacial_troughs): the strata fade out there (mod.rs).
    pub trough: Vec<f32>,
    pub temperature: Vec<f32>,
    pub humidity: Vec<f32>,
    pub continentalness: Vec<f32>,
    pub erosion: Vec<f32>,
    pub weirdness: Vec<f32>,
    /// Each cell's receiver (the cell its water runs to; itself in the sea) and the cells draining through it.
    pub receivers: Vec<u32>,
    pub area: Vec<f32>,
    /// The watershed: for each cell, the cell its water leaves the land from (itself in the sea).
    pub basin: Vec<u32>,
    pub pieces: Vec<Piece>,
    pub links: Vec<Link>,
    /// Each channel cell's link (u32::MAX where none).
    pub link_of: Vec<u32>,
    /// Links whose cones may reach each cell: index[start[c]..start[c + 1]].
    pub start: Vec<u32>,
    pub index: Vec<u32>,
    /// Each waterfall: its lip (x, z, blocks from the tile's centre), the pool above it (absolute y) and the drop,
    /// tallest first.
    pub falls: Vec<[f32; 4]>,
}

impl Tile {
    /// The links that may reach a point (blocks from the tile's centre) in cell `c`, with their index.
    pub fn near(&self, c: usize, x: f64, z: f64) -> impl Iterator<Item = (u32, &[Piece])> + '_ {
        let (x, z) = (x as f32, z as f32);
        self.index[self.start[c] as usize..self.start[c + 1] as usize].iter().filter_map(move |&k| {
            let l = &self.links[k as usize];
            if x < l.lo[0] || x > l.hi[0] || z < l.lo[1] || z > l.hi[1] {
                return None;
            }
            Some((k, &self.pieces[l.first as usize..l.last as usize]))
        })
    }

    /// The cell holding a point (blocks from the tile's centre), clamped to the tile.
    pub fn cell_at(x: f64, z: f64) -> usize {
        let at = |v: f64| (v / CELL + (N / 2) as f64).round().clamp(0.0, (N - 1) as f64) as usize;
        at(z) * N + at(x)
    }
}

/// The temperature by latitude at a map z (before the sea's moderation, the regional field and height): cold to
/// warm over LATITUDE.0 blocks and back over the next, evenly (a triangle, not a sine: a sine lingers at its extremes,
/// and left zones of one climate family many km across), running on unbroken from tile to tile. Warm to the south of
/// the origin, as before.
pub fn latitude(z: f64) -> f64 {
    let v = (z / (2.0 * LATITUDE.0) + 0.25).rem_euclid(1.0);
    LATITUDE.1 * (1.0 - 4.0 * (v - 0.5).abs())
}

/// The climate's fields (vanilla's temperature, about -1..1; its five bands are 0.3 to 0.55 wide):
/// - LATITUDE: the blocks from coldest to warmest (Eulyxian's cold to warm is about 12 km), and the swing either side
///   of temperate;
/// - COAST_MILD: how much nearer temperate the land by the sea is than inland (the sea's moderation), fading over
///   COAST_REACH blocks inland;
/// - REGION: a regional field (times noise of about -0.7..0.7) at REGION_PERIOD blocks, so each latitude's country
///   has its warmer and colder districts;
/// - LAPSE: blocks of height per unit of temperature (one of vanilla's bands each 60 blocks or so), and WARM_FOOT,
///   the warmth added to make up for the cooling of the land's typical height (so the classes stay about as common).
const LATITUDE: (f64, f64) = (12_000.0, 0.7);
const COAST_MILD: f64 = 0.35;
const COAST_REACH: f64 = 600.0;
const REGION: f64 = 0.38;
const REGION_PERIOD: f64 = 1800.0;
pub const LAPSE: f64 = 230.0;
const WARM_FOOT: f64 = 0.16;
/// The strandflat: in country whose sea-level temperature is under COLD (fading in from the first to the second), the
/// ground under STRANDFLAT.1 blocks over the sea is reshaped, its slope at the shore made STRANDFLAT.0 gentler and the
/// difference taken up before STRANDFLAT.1 (ground an h over the sea goes to h r + (1 - r) h^3 / k^2).
const COLD: (f64, f64) = (-0.05, -0.35);
const STRANDFLAT: (f64, f64) = (0.5, 75.0);

/// The flood only queues heights above the one it just popped. A radix queue exploits that monotonicity,
/// retaining a heap's total height order and the cell index tie break.
struct FloodQueue {
    last: u128,
    occupied: u128,
    buckets: [Vec<u128>; 97],
}

impl FloodQueue {
    fn new() -> Self {
        Self { last: 0, occupied: 0, buckets: std::array::from_fn(|_| Vec::new()) }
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
// Land keeps MARGIN from the edge, so no neighbour of a land cell is off the grid.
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
        const EPS: f64 = 1e-3;
        let mut filled = h.to_vec();
        let mut done: Vec<bool> = self.land.iter().map(|l| !l).collect();
        let mut heap = FloodQueue::new();
        for &c in &self.border {
            heap.push(h[c as usize], c);
        }
        let mut order = Vec::with_capacity(N * N / 2);
        while let Some((lvl, c)) = heap.pop() {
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

/// A Catmull-Rom curve's point between p1 and p2 (t 0 .. 1).
fn catmull(p: [[f64; 2]; 4], t: f64) -> [f64; 2] {
    let (t2, t3) = (t * t, t * t * t);
    let [p0, p1, p2, p3] = p;
    std::array::from_fn(|i| {
        0.5 * (2.0 * p1[i]
            + (p2[i] - p0[i]) * t
            + (2.0 * p0[i] - 5.0 * p1[i] + 4.0 * p2[i] - p3[i]) * t2
            + (3.0 * p1[i] - p0[i] - 3.0 * p2[i] + p3[i]) * t3)
    })
}

/// The half width of a channel draining `cells` cells (of 32 blocks square), blocks: a hierarchy by catchment, its
/// width growing with the log of the area drained: trickles a block wide (under about 25 cells, 0.03 km2), brooks 2
/// to 3 (to about 0.1 km2), streams 4 to 6 (to about 0.4 km2) and the few largest catchments small rivers 7 to 12.
pub fn half_width(cells: f32) -> f32 {
    0.5 * (1.0 + WIDEN * (cells / TRICKLE).max(1.0).ln()).min(12.0)
}

/// The depth of a channel `half` wide (blocks): a block for trickles and brooks, 2 for streams, 2 to 4 for rivers.
pub fn depth_of(half: f32) -> f32 {
    let w = 2.0 * half;
    if w < 3.5 {
        1.0
    } else if w < 6.5 {
        2.0
    } else {
        (2.0 + 0.5 * (w - 6.5)).clamp(2.0, 4.0).round()
    }
}

/// The hierarchy: the catchment (cells) under which a channel is a block wide, and how fast it widens with the log
/// of its catchment over that.
const TRICKLE: f32 = 25.0;
const WIDEN: f32 = 2.2;
/// Banks: where a channel passes near a lower one, the ground this far past its water's edge (blocks) must be the
/// land's own, at its level: so it comes down to the lower one's level (they join) where their valleys meet, rather
/// than running on above it on a fin of ground between the two. SIDE.0 for a stream of the same river close by
/// (downstream of it, or joining it, within RELATED pieces), SIDE.1 for another's: a wide margin there would bring
/// a river's every piece down to the next one's level in turn, and the whole river down to the sea.
const SIDE: (f64, f64) = (6.0, 16.0);
const RELATED: usize = 6;
/// Mouths: a channel reaching the sea runs on out into it (to where the sea floor is this far under sea level, or
/// MOUTH_RUN blocks at most), widening over its last stretch (an estuary for the larger).
const MOUTH_DEPTH: f64 = 4.0;
const MOUTH_RUN: f64 = 96.0;
/// Hanging mouths: a stream at most HANG.0 half wide, where the coast's cliff noise passes HANG.1, holds the level it
/// has HANG.2 blocks back from the coast out to it, when that stands HANG.3 or more over the sea, and falls.
const HANG: (f64, f64, f64, f64) = (1.6, 0.15, 24.0, 6.0);
/// ... and no higher than HANG_HIGH, the least sea cliff (mod.rs CLIFF.0), so a cliff stands under it (after playtest
/// 6: a fjord's wall falls steeply to the sea, and the level 24 blocks back stood up to 22 over it, over a cliff half
/// as tall, the stream on a fin of its own; such a stream now comes down to the sea as the map does, in cascades).
const HANG_HIGH: f64 = 8.0;

/// A fall of at least NOTCH.0 blocks is set back in a notch: the wall beside its pool NOTCH.1 blocks (and the
/// channel's half width) on downstream.
const NOTCH: (f32, f64) = (2.0, 4.0);

/// The rise of the ground over a channel's water `d` blocks from its centre line (`half` its half width): none in
/// it, a block over a narrow floor beside it, then a valley side.
pub fn rise(d: f64, half: f64) -> f64 {
    rise_over(d, half, 0.0)
}

/// Floodplains: the widest (blocks) a lowland river's flat floor runs on past its own, the river's half width over
/// which they come in, the height above the sea over which they fade out, and the share of the rivers with one (by
/// a broad noise: some lowlands are wide flat valleys, others hill country).
const PLAIN: (f64, (f64, f64), (f64, f64), (f64, f64)) = (64.0, (1.5, 4.5), (18.0, 60.0), (-0.35, 0.05));

/// A floodplain's width for a channel `half` wide whose water stands `level` over the sea, at x z (blocks).
fn plain_at(seed: u64, x: f64, z: f64, level: f64, half: f64) -> f64 {
    plain_low(plain_wide(seed, x, z, half), level)
}

/// A floodplain's width at x z for a channel `half` wide in the lowest country (its share by level: `plain_low`).
fn plain_wide(seed: u64, x: f64, z: f64, half: f64) -> f64 {
    let size = super::smooth(PLAIN.1.0, PLAIN.1.1, half);
    if size > 0.0 {
        PLAIN.0 * size * super::smooth(PLAIN.3.0, PLAIN.3.1, ops::fbm(seed ^ 0xF100D, x, z, 1800.0, 2))
    } else {
        0.0
    }
}

/// The valley floors' level a plain is eased toward (`Tile::eased`): the land's lowest within LOW.0 cells, smoothed
/// over LOW.1 cells (a gaussian's sigma).
const LOW: (usize, f64) = (4, 6.0);

/// The lowest within `reach` cells along each row.
fn min_filter(a: &[f64], n: usize, reach: usize) -> Vec<f64> {
    let mut out = vec![0.0; n * n];
    for z in 0..n {
        for x in 0..n {
            let (lo, hi) = (x.saturating_sub(reach), (x + reach).min(n - 1));
            out[z * n + x] = (lo..=hi).map(|i| a[z * n + i]).fold(f64::INFINITY, f64::min);
        }
    }
    out
}

/// The same along each column (transposed in and out).
fn min_filter_t(a: &[f64], n: usize, reach: usize) -> Vec<f64> {
    let t: Vec<f64> = (0..n * n).map(|c| a[(c % n) * n + c / n]).collect();
    let m = min_filter(&t, n, reach);
    (0..n * n).map(|c| m[(c % n) * n + c / n]).collect()
}

fn plain_low(wide: f64, level: f64) -> f64 {
    wide * (1.0 - super::smooth(PLAIN.2.0, PLAIN.2.1, level))
}

/// `rise` with a floor `plain` blocks wider (rising as gently, a block over its width).
pub fn rise_over(d: f64, half: f64, plain: f64) -> f64 {
    let floor = 2.0 + 1.5 * half + plain;
    if d <= half {
        0.0
    } else if d < half + floor {
        0.15 + 0.95 * (d - half) / floor
    } else {
        // steep low down, easing up the valley's side
        let x = d - half - floor;
        1.1 + 1.4 * x.min(8.0) + 0.8 * (x - 8.0).max(0.0)
    }
}

/// A channel piece's cone at a point (blocks from the tile's centre): its level plus the rise out from it, the
/// ground behind its start standing at least its `wall` over its water, and out past REACH nothing (+infinity).
/// Also the distance from its centre line and how far along it the point lies (0..1 beside it).
pub fn cone(p: &Piece, x: f64, z: f64) -> (f64, f64, f64) {
    let (ax, az) = (f64::from(p.a[0]), f64::from(p.a[1]));
    let (dx, dz) = (f64::from(p.b[0]) - ax, f64::from(p.b[1]) - az);
    let len2 = (dx * dx + dz * dz).max(1e-9);
    let along = ((x - ax) * dx + (z - az) * dz) / len2;
    let t = along.clamp(0.0, 1.0);
    let d = (x - ax - t * dx).hypot(z - az - t * dz);
    if d >= REACH {
        return (f64::INFINITY, d, along);
    }
    let half = f64::from(p.half);
    let mut v = f64::from(p.level) + rise_over(d, half, f64::from(p.plain));
    let ahead = along * len2.sqrt();
    let behind = if along < 0.0 { f64::from(p.wall) * (-ahead / 1.0).min(1.0) } else { 0.0 };
    // below a fall the wall it falls over runs on beside the pool at its foot: the fall set back in a notch, its lip
    // in the wall (not standing out over the lower valley)
    let notch = if p.notch >= NOTCH.0 && d > half {
        f64::from(p.notch) * (NOTCH.1 + half - ahead - f64::from(p.back)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    v += behind.max(notch);
    // fading out to nothing at REACH, so the envelope has no seam there
    (v + reach_fade(d), d, along)
}

/// What `cone` adds over its last FADE blocks out to REACH, so the envelope rises to nothing there with no seam.
pub fn reach_fade(d: f64) -> f64 {
    let fade = ((d - (REACH - FADE)) / FADE).clamp(0.0, 1.0);
    400.0 * fade * fade
}

/// The width (blocks) of the cone's fade out to REACH.
pub const FADE: f64 = 10.0;

/// Layered rock: the height a point's ground steps to (blocks above sea, about its own), the rock lying in beds, a hard bed
/// over soft ones wearing back into a wall over a broad bench below it. The beds dip gently one way and warp a little
/// across a region; each region's are 20 to 46 blocks thick (a wall of about two thirds of that over a bench that
/// keeps a third of it as a gentle slope); and some country is not layered at all (it keeps its
/// slopes). Near the sea the land keeps its ground. A map point (blocks: the tile's local x, z plus its offset).
pub fn strata(seed: u64, x: f64, z: f64, h: f64) -> f64 {
    strata_tier(seed, x, z, h).0
}

/// `strata`, and the point's *tier*: the height over the sea of the bed its ground lies in, the same all over a bench
/// and stepping halfway up each wall (so biomes chosen by height change at the walls); where the land isn't layered,
/// its height itself.
pub fn strata_tier(seed: u64, x: f64, z: f64, h: f64) -> (f64, f64) {
    let (stepped, tier, _) = strata_wall(seed, x, z, h);
    (stepped, tier)
}

/// A wall of the strata at a point: how far up its riser the point lies (0 at its foot, 1 at its top, in the land's
/// height as it was), the stepped height of its foot (blocks over the sea), the riser's rise in the land's height,
/// and the wall's height when stepped.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub u: f64,
    pub foot: f64,
    pub rise: f64,
    pub height: f64,
}

/// `strata_tier`, and the wall the point lies on (where it is layered, at least half way, and on a riser).
pub fn strata_wall(seed: u64, x: f64, z: f64, h: f64) -> (f64, f64, Option<Wall>) {
    match Beds::at(seed, x, z) {
        Some(b) => b.wall(h),
        None => (h, h, None),
    }
}

/// The beds at a point: how layered the country is, their tilt here and their thickness (what `strata_wall` steps
/// any height by), so one point's heights can be stepped more than once at the cost of one.
#[derive(Clone, Copy, Debug)]
pub struct Beds {
    layered: f64,
    tilt: f64,
    bed: f64,
    dip: f64,
    /// the share of a bed's rise its bench keeps as a slope (STRATA_BENCH by region), and the beds' fading out over
    /// the high summits, by region (SUMMIT_BEDS)
    bench: f64,
    summit: f64,
}

impl Beds {
    /// None where the country isn't layered.
    pub fn at(seed: u64, x: f64, z: f64) -> Option<Beds> {
        let layered = super::smooth(-0.5, -0.1, ops::fbm(seed ^ 0x57A7, x, z, 2600.0, 2));
        if layered <= 0.0 {
            return None;
        }
        let dip = std::f64::consts::PI * ops::fbm(seed ^ 0x57A8, x, z, 9000.0, 1);
        let bed =
            STRATA_BED.0 + (STRATA_BED.1 - STRATA_BED.0) * (0.5 + 0.7 * ops::fbm(seed ^ 0x57AA, x, z, 3000.0, 1)).clamp(0.0, 1.0);
        let bench = STRATA_BENCH.0
            + (STRATA_BENCH.1 - STRATA_BENCH.0) * super::smooth(-0.3, 0.3, ops::fbm(seed ^ 0x57AD, x, z, 1400.0, 2));
        let summit = super::smooth(SUMMIT_BEDS.2.0, SUMMIT_BEDS.2.1, ops::fbm(seed ^ 0x57AC, x, z, 1700.0, 2));
        Some(Beds { layered, tilt: Self::tilt_at(seed, dip, x, z), bed, dip, bench, summit })
    }

    /// The beds' tilt at a point: the regional dip, warped (stage 6's audit: on gentle ground the planar dip drew the
    /// walls as long straight lines; a finer warp bends them).
    fn tilt_at(seed: u64, dip: f64, x: f64, z: f64) -> f64 {
        STRATA_DIP * (x * dip.cos() + z * dip.sin())
            + 7.0 * ops::fbm(seed ^ 0x57A9, x, z, 500.0, 2)
            + 4.0 * ops::fbm(seed ^ 0x57AB, x, z, 150.0, 2)
    }

    /// Where a height h (over the sea) at x z lies in a bed lower than the beds all about it (the land as it was,
    /// carried on at its slope gx gz, blocks a block, 10 and 20 blocks off): the tilt's warp dipping a patch of nearly
    /// level ground under a bed's edge (six of the eight about it in higher beds), which the steps would make a
    /// sheer-walled pit with no way out. Then the height
    /// at the foot of the bed above (its bench), to step instead (after playtest 5).
    pub fn lift(&self, seed: u64, x: f64, z: f64, h: f64, gx: f64, gz: f64) -> Option<f64> {
        if h <= STRATA_SHORE.1 {
            return None;
        }
        let k = ((h + self.tilt) / self.bed).floor();
        const AROUND: [(f64, f64); 8] =
            [(10.0, 0.0), (-10.0, 0.0), (0.0, 10.0), (0.0, -10.0), (14.0, 14.0), (-14.0, 14.0), (14.0, -14.0), (-14.0, -14.0)];
        // (six of the eight: a pit opening by a narrow gap onto the bed below, or a notch of the bed below into the
        // bench, filled as well)
        let mut lower = 0;
        for (dx, dz) in AROUND {
            let hn = h + gx * dx + gz * dz;
            if ((hn + Self::tilt_at(seed, self.dip, x + dx, z + dz)) / self.bed).floor() <= k {
                lower += 1;
                if lower > 2 {
                    return None;
                }
            }
        }
        Some((k + 1.0) * self.bed - self.tilt + 0.01)
    }

    /// `strata_wall` at a height h (blocks over the sea).
    pub fn wall(&self, h: f64) -> (f64, f64, Option<Wall>) {
        let Beds { layered, tilt, bed, .. } = *self;
        if h <= STRATA_SHORE.0 {
            return (h, h, None);
        }
        self.wall_inner(layered, tilt, bed, h)
    }

    fn wall_inner(&self, layered: f64, tilt: f64, bed: f64, h: f64) -> (f64, f64, Option<Wall>) {
    let v = (h + tilt) / bed;
    let t = v - v.floor();
    // the bench, then the wall: the bench keeps BENCH of the bed's rise as a gentle slope, and the last RISER of the
    // bed's height (in the land as it was) rises the rest over a short run
    let (r, k) = (STRATA_RISER, self.bench);
    let u = ((t - (1.0 - r)) / r).clamp(0.0, 1.0);
    let f = k * (t / (1.0 - r)).min(1.0) + (1.0 - k) * u * u * (3.0 - 2.0 * u);
    // (raised so the steps stand about the ground rather than all under it: f's mean is short of t's by this)
    let stepped = (v.floor() + f) * bed - tilt + 0.5 * (1.0 - r - k) * bed;
    let weight = layered
        * super::smooth(STRATA_SHORE.0, STRATA_SHORE.1, h)
        * (1.0 - self.summit * super::smooth(SUMMIT_BEDS.0, SUMMIT_BEDS.1, h));
    let tier = (v.floor() + if u >= 0.5 { 1.0 } else { 0.0 }) * bed - tilt;
    let wall = (weight >= 0.5 && u > 0.0 && u < 1.0).then(|| Wall {
        u,
        foot: h + weight * ((v.floor() + k) * bed - tilt + 0.5 * (1.0 - r - k) * bed - h),
        rise: r * bed,
        height: weight * (1.0 - k) * bed,
    });
    (h + weight * (stepped - h), if weight >= 0.5 { tier } else { h }, wall)
    }
}

/// The strata: their thickness (blocks, least and most), their dip (blocks a block), the share of each bed (in the
/// land's height as it was) over which its wall rises, the share of its rise left to the bench below the wall, and the
/// heights over the sea over which they come in.
const STRATA_BED: (f64, f64) = (22.0, 54.0);
const STRATA_DIP: f64 = 0.012;
const STRATA_RISER: f64 = 0.12;
const STRATA_BENCH: (f64, f64) = (0.3, 0.6);
/// Over the high summits the beds fade out (from SUMMIT_BEDS.0 to SUMMIT_BEDS.1 over the sea) where a broad noise
/// passes SUMMIT_BEDS.2: peaks and rounded tops there, not every mountain a mesa (after playtest 5).
const SUMMIT_BEDS: (f64, f64, (f64, f64)) = (110.0, 190.0, (-0.25, 0.15));
const STRATA_SHORE: (f64, f64) = (3.0, 16.0);

/// Glacial troughs (after playtest 6): the cold ranges' main valleys worn into broad, deep troughs by the ice that once
/// filled them, so the high country is cut through by connected low ground every km or so and is no unbroken plateau.
/// - ICE: the ice's source, the land whose temperature at its own height is under ICE.0 (in full by ICE.1); MELT: each
///   cell keeps 1 - MELT.2 of the ice coming down to it where it is warmer than MELT.0 (in full by MELT.1), so a
///   glacier ends some way into warm country and the warm ranges keep their streams' own valleys.
/// - TROUGH: the trough's depth under the stream's valley (map blocks) as the ice coming down grows from TROUGH.1 to
///   TROUGH.2 cells of source; its floor's half width (blocks) from TROUGH.3 to TROUGH.4 as it grows to 4 x TROUGH.2;
///   its walls rising WALL.0 a block out from the floor and steepening by e^2 / WALL.1 (a U, not a V), up to the land
///   as it was.
/// - FJORD: a trough whose ice grew to FJORD.3 cells of source (in full by twice that) may come down to FJORD.0 under
///   the sea's level within FJORD.1 blocks of the sea (in full within half that): the sea comes in, a fjord. Every
///   other trough's floor stays FJORD.2 over the sea, a low valley floor out to the coast.
/// - TROUGH_FALL: the floor falls at least TROUGH_FALL.0 a block downstream and keeps TROUGH_FALL.1 a block of the way to the sea over its
///   lowest, so a trough runs on down to the lowland or the sea, past where its ice melted, with no dead-level reach
///   (whose ground the detail would break into dry hollows) and no dam where the ice ends.
const TROUGH_FALL: (f64, f64) = (0.004, 0.004);
/// A trough's floor, for the strata (Tile::trough): in full within its half width, out to FLOOR_FADE blocks up its walls.
const FLOOR_FADE: f64 = 64.0;
const ICE: (f64, f64) = (-0.2, -0.45);
const MELT: (f64, f64, f64) = (-0.1, 0.25, 0.06);
const TROUGH: (f64, f64, f64, f64, f64) = (100.0, 4.0, 60.0, 28.0, 80.0);
const WALL: (f64, f64) = (0.35, 80.0);
const FJORD: (f64, f64, f64, f64) = (-14.0, 1400.0, 30.0, 150.0);

fn glacial_troughs(hh: &mut [f64], land: &[bool], drain: &Drain, sea_t: &[f64], to_sea: &[f64]) -> Vec<f32> {
    let n = N;
    let (filled, order) = drain.flood(hh);
    let (rec, _) = drain.receivers(&filled);
    let t_at = |c: usize| sea_t[c] - filled[c].max(0.0) / LAPSE;
    // the ice coming down to each cell, melting away in the warm
    let mut q = vec![0.0f64; n * n];
    for &c in order.iter().rev() {
        let c = c as usize;
        let t = t_at(c);
        let source = super::smooth(ICE.0, ICE.1, t) * super::smooth(20.0, 60.0, filled[c]);
        q[c] = (q[c] + source) * (1.0 - MELT.2 * super::smooth(MELT.0, MELT.1, t));
        let r = rec[c] as usize;
        if r != c && land[r] {
            q[r] += q[c];
        }
    }
    // the floor: the valley's own less the trough's depth, never rising downstream
    let mut floor = vec![f64::INFINITY; n * n];
    for &c in order.iter().rev() {
        let c = c as usize;
        if q[c] >= TROUGH.1 {
            floor[c] = floor[c].min(filled[c] - TROUGH.0 * super::smooth(TROUGH.1, TROUGH.2, q[c]));
        }
        if !floor[c].is_finite() {
            continue;
        }
        // a trough runs on where its ice has melted, falling all the way (no dam where it ends, no dead-level floor)
        let fjord = super::smooth(FJORD.3, 2.0 * FJORD.3, q[c]) * (1.0 - super::smooth(0.5 * FJORD.1, FJORD.1, to_sea[c]));
        let lowest = FJORD.2 + (FJORD.0 - FJORD.2) * fjord + TROUGH_FALL.1 * to_sea[c];
        floor[c] = floor[c].max(lowest);
        let r = rec[c] as usize;
        if r != c && land[r] {
            floor[r] = floor[r].min(floor[c] - TROUGH_FALL.0 * CELL);
        }
    }
    // the U: each floor cell lowers the land about it to its walls
    let out = hh.to_vec();
    let mut cut = out.clone();
    let mut on_floor = vec![0.0f32; n * n];
    for c in 0..n * n {
        if !floor[c].is_finite() || floor[c] >= filled[c] {
            continue;
        }
        let half = TROUGH.3 + (TROUGH.4 - TROUGH.3) * super::smooth(TROUGH.1, 4.0 * TROUGH.2, q[c]);
        let reach = ((half + 160.0) / CELL).ceil() as i64;
        let (i, j) = ((c / n) as i64, (c % n) as i64);
        for di in -reach..=reach {
            for dj in -reach..=reach {
                let (a, b) = (i + di, j + dj);
                if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                    continue;
                }
                let o = a as usize * n + b as usize;
                if !land[o] {
                    continue;
                }
                let e = (CELL * ((di * di + dj * dj) as f64).sqrt() - half).max(0.0);
                // (the wall's straight rise eased in over a cell, e^2 / (e + CELL): a kink where it leaves the floor
                // left the columns' bicubic a gutter about 2 deep along its foot, with a channel on a crest beside it)
                let v = floor[c] + WALL.0 * e * e / (e + CELL) + e * e / WALL.1;
                if v < cut[o] {
                    cut[o] = v;
                    on_floor[o] = ((1.0 - super::smooth(0.0, FLOOR_FADE, e)) * super::smooth(2.0, 10.0, out[o] - v)) as f32;
                }
            }
        }
    }
    hh.copy_from_slice(&cut);
    on_floor
}

pub fn generate(world_seed: u64, tx: i32, tz: i32) -> Tile {
    let mut rng = Rng::new(ops::mix(&[world_seed, tx as i64 as u64, tz as i64 as u64, 0x5EA_1A4D]));
    let n = N;
    let noise =
        |rng: &mut Rng, period: f64, oct: u32, gain: f64| ops::smooth_noise(rng, n, WORLD_KM, period, oct, gain);
    // a cell's centre, blocks from the tile's corner
    let xc = |c: usize| ((c % n) as f64 + 0.5) * CELL;
    let zc = |c: usize| ((c / n) as f64 + 0.5) * CELL;

    // ---- the land: an archipelago shaped by noise, a share LAND of the tile's middle, fading out toward its edge,
    // with islets offshore
    let big = noise(&mut rng, 2.5, 4, 0.55);
    let mid = noise(&mut rng, 1.2, 3, 0.5);
    let fine = noise(&mut rng, 0.4, 2, 0.5);
    let isles = noise(&mut rng, 0.22, 2, 0.5);
    let edge_in = |c: usize| xc(c).min(zc(c)).min(SIZE - xc(c)).min(SIZE - zc(c));
    let fade = |c: usize| ((edge_in(c) - MARGIN) / 1600.0).clamp(0.0, 1.0);
    let raw: Vec<f64> = (0..n * n).map(|c| 0.62 * big[c] + 0.28 * mid[c] + 0.1 * fine[c]).collect();
    let mut inner: Vec<f64> = (0..n * n).filter(|&c| fade(c) >= 1.0).map(|c| raw[c]).collect();
    let threshold = ops::percentile(&mut inner, 1.0 - LAND);
    let potential: Vec<f64> = (0..n * n).map(|c| raw[c] - threshold - 0.6 * (1.0 - fade(c))).collect();
    let mut land: Vec<bool> = (0..n * n)
        .map(|c| edge_in(c) > MARGIN && (potential[c] > 0.0 || (isles[c] > 0.5 && potential[c] > -0.18)))
        .collect();
    land = ops::dilate(&ops::erode(&land, n), n);
    for c in 0..n * n {
        land[c] &= edge_in(c) > MARGIN;
    }
    // no land further than WIDEST from the sea: from the furthest point a sound runs out to the open sea along the
    // shortest way, wandering a little, until none is left so far
    for _ in 0..24 {
        let inland = ops::distance(&land, n);
        let far = (0..n * n).max_by(|&a, &b| inland[a].total_cmp(&inland[b])).unwrap();
        if inland[far] * CELL <= WIDEST {
            break;
        }
        let width = rng.uniform(1.6, 2.6);
        let mut c = far;
        for _ in 0..4 * n {
            let (i, j) = ((c / n) as i64, (c % n) as i64);
            let r = width.ceil() as i64;
            for di in -r..=r {
                for dj in -r..=r {
                    let (a, b) = (i + di, j + dj);
                    if a >= 0 && b >= 0 && a < n as i64 && b < n as i64 && ((di * di + dj * dj) as f64) <= width * width {
                        land[a as usize * n + b as usize] = false;
                    }
                }
            }
            if inland[c] <= 0.0 {
                break;
            }
            // downhill in the distance to the sea, with a little sideways wander
            let wander = rng.uniform(0.0, 0.9);
            let mut best = (f64::INFINITY, c);
            for (di, dj) in [(-1i64, -1i64), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)] {
                let (a, b) = (i + di, j + dj);
                if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                    continue;
                }
                let o = a as usize * n + b as usize;
                let v = inland[o] + wander * rng.uniform(0.0, 1.0);
                if v < best.0 {
                    best = (v, o);
                }
            }
            c = best.1;
        }
    }
    // (ops::distance gives each true cell its distance to the nearest false one: in cells, inland on land and
    // offshore at sea)
    let ocean: Vec<bool> = land.iter().map(|l| !l).collect();
    let inland_cells = ops::distance(&land, n);
    let offshore_cells = ops::distance(&ocean, n);

    // ---- the rock. Uplift rises inland from the coast, highest in the massifs and along ridges, and stays low along
    // old troughs (which erode into valleys that the sea later drowns) and in the middle of the widest land (an arm
    // of the sea). Hardness: soft and hard regions, hard dykes standing out as ridges, and in layered country hard
    // beds every so many blocks that erode into benches and cliffs.
    let massifs = noise(&mut rng, 2.2, 3, 0.5);
    // the grain of the country: ridges and valleys running along a strike, stretched that way
    let strike = rng.uniform(0.0, std::f64::consts::PI);
    let (ks, kc) = (strike.sin(), strike.cos());
    let grain_seed = rng.next_u64();
    let ridges: Vec<f64> = (0..n * n)
        .map(|c| {
            let (x, z) = (xc(c), zc(c));
            let (a, b) = (x * kc + z * ks, -x * ks + z * kc);
            ops::fbm(grain_seed, a / 2.6, b, 520.0, 3)
        })
        .collect();
    let troughs = noise(&mut rng, 2.6, 2, 0.5);
    let regions = noise(&mut rng, 2.2, 3, 0.5);
    let dykes = noise(&mut rng, 1.8, 2, 0.5);
    let layered = noise(&mut rng, 3.5, 2, 0.5);
    let bedding = noise(&mut rng, 1.5, 2, 0.5);
    let u: Vec<f64> = (0..n * n)
        .map(|c| {
            if !land[c] {
                return 0.0;
            }
            let inland = inland_cells[c] * CELL;
            let rise = super::smooth(20.0, 380.0, inland);
            let mass = (0.5 + 0.5 * massifs[c]).clamp(0.0, 1.0).powi(2);
            let ridge = (1.0 - 1.6 * ridges[c].abs()).max(0.0);
            let trough = (-(troughs[c] / 0.08).powi(2)).exp();
            (0.03 + 0.97 * rise) * (0.12 + 0.88 * mass) * (0.4 + 0.6 * ridge) * (1.0 - 0.8 * trough)
        })
        .collect();
    let soft: Vec<f64> = (0..n * n)
        .map(|c| {
            let region = (0.65 * regions[c]).exp2();
            let dyke = if dykes[c].abs() < 0.035 { 0.3 } else { 1.0 };
            region * dyke
        })
        .collect();
    // in layered country, hard beds of rock some blocks thick every so many
    let bed_soft = |c: usize, h: f64| -> f64 {
        let lay = ops::interp(layered[c], &[0.35, 0.55], &[0.0, 1.0]);
        if lay <= 0.0 || h < 6.0 {
            return 1.0;
        }
        let phase = (h / 34.0 + 0.6 * bedding[c]).rem_euclid(1.0);
        if phase < 0.28 { 1.0 - 0.8 * lay } else { 1.0 }
    };

    // ---- uplift against river erosion
    let border: Vec<u32> = {
        let d = ops::dilate(&land, n);
        (0..n * n).filter(|&c| d[c] && ocean[c]).map(|c| c as u32).collect()
    };
    let drain = Drain { land: land.clone(), border };
    let start = noise(&mut rng, 1.0, 3, 0.5);
    // roughness at the scale of a cell, so flow on an even slope gathers into a branching net, not a comb
    let jitter: Vec<f64> = (0..n * n).map(|_| rng.uniform(-6.0, 6.0)).collect();
    let mut h: Vec<f64> = (0..n * n)
        .map(|c| if land[c] { 0.04 * inland_cells[c] * CELL + 1.5 * (start[c] + 1.0) + jitter[c] } else { -6.0 - 0.06 * offshore_cells[c].min(40.0) * CELL })
        .collect();
    let area = CELL * CELL;
    for _ in 0..STEPS {
        let (filled, order) = drain.flood(&h);
        let (rec, dist) = drain.receivers(&filled);
        let q = accumulate(&rec, &order, &vec![area; n * n]);
        let mut hf = h.clone();
        for &c in &order {
            let c = c as usize;
            let up = u[c] * UMAX;
            let r = rec[c] as usize;
            // a hollow's floor rises with the crust and fills; its outlet carries on from its fill
            let base = if filled[r] > hf[r] { filled[r] } else { hf[r] };
            let k = K_ERODE * soft[c] * bed_soft(c, h[c]);
            let f = k * q[c].powf(M_EXP) / dist[c];
            hf[c] = (h[c] + up + f * base) / (1.0 + f);
        }
        let mut next = h.clone();
        ops::rows(&mut next, n, |start, strip| {
            for (c, value) in (start..).zip(strip) {
                if !land[c] {
                    continue;
                }
                let at = |i: usize| if land[i] { hf[i] } else { hf[c].min(0.0) };
                let lap = at(c - n) + at(c + n) + at(c - 1) + at(c + 1) - 4.0 * hf[c];
                *value = hf[c] + D_HILL * soft[c].sqrt() * lap;
            }
        });
        h = next;
    }

    // ---- the final heights: scaled to the tile's summit, the sea risen over the land's foot
    let mut heights: Vec<f64> = (0..n * n).filter(|&c| land[c]).map(|c| h[c]).collect();
    let drown = ops::percentile(&mut heights, DROWN);
    let top = ops::percentile(&mut heights, 0.999).max(drown + 1e-6);
    let peak = PEAK * rng.uniform(0.95, 1.03);
    let mut hh: Vec<f64> = (0..n * n)
        .map(|c| if land[c] { (h[c] - drown) / (top - drown) * peak } else { h[c] })
        .collect();
    // the cold ranges' troughs and fjords (TROUGH), from the land's sea-level temperature (its distance inland as the
    // land was before the sea rose over its foot)
    let mut trough = vec![0.0f32; n * n];
    if super::landform::on("troughs") {
        let (x0, z0) = (tx as f64 * SIZE - SIZE / 2.0, tz as f64 * SIZE - SIZE / 2.0);
        let inland: Vec<f64> = inland_cells.iter().map(|d| d * CELL).collect();
        let sea_t: Vec<f64> = (0..n * n)
            .map(|c| {
                let (x, z) = (x0 + xc(c), z0 + zc(c));
                let mild = 1.0 - COAST_MILD * (1.0 - super::smooth(0.0, COAST_REACH, inland[c]));
                latitude(z) * mild + WARM_FOOT + REGION * ops::fbm(world_seed ^ 0xC11A, x, z, REGION_PERIOD, 2)
            })
            .collect();
        trough = glacial_troughs(&mut hh, &land, &drain, &sea_t, &inland);
    }
    let land: Vec<bool> = (0..n * n).map(|c| land[c] && hh[c] > 0.0).collect();
    // the sea floor: drowned valleys keep their shape, the open sea shelves down
    let ocean: Vec<bool> = land.iter().map(|l| !l).collect();
    let sea_cells = ops::distance(&land, n);
    let shore_cells = ops::distance(&ocean, n);
    for c in 0..n * n {
        if !land[c] {
            let shelf = -2.0 - 22.0 * (1.0 - (-shore_cells[c] * CELL / 260.0).exp());
            hh[c] = (0.5 * hh[c] + 0.5 * shelf).min(-1.0);
        }
    }
    // the temperature at sea level (by latitude, the sea's moderation and the districts; before height)
    let (x0, z0) = (tx as f64 * SIZE - SIZE / 2.0, tz as f64 * SIZE - SIZE / 2.0);
    let sea_temperature = |c: usize| {
        let (x, z) = (x0 + xc(c), z0 + zc(c));
        let mild = 1.0 - COAST_MILD * (1.0 - super::smooth(0.0, COAST_REACH, sea_cells[c] * CELL));
        latitude(z) * mild + WARM_FOOT + REGION * ops::fbm(world_seed ^ 0xC11A, x, z, REGION_PERIOD, 2)
    };
    // the strandflat: in cold country the low ground by the sea is worn broader and gentler (a monotonic reshaping
    // of the heights under STRANDFLAT.1, so the summits, and the order of every slope, are kept)
    for c in 0..n * n {
        if land[c] && hh[c] < STRANDFLAT.1 {
            let cold = super::smooth(COLD.0, COLD.1, sea_temperature(c));
            if cold > 0.0 {
                let (h, k, r) = (hh[c], STRANDFLAT.1, 1.0 - STRANDFLAT.0 * cold);
                hh[c] = h * r + (1.0 - r) * h * h * h / (k * k);
            }
        }
    }
    // every land cell drains: hollows filled to their spill with a slight fall
    let border: Vec<u32> = {
        let d = ops::dilate(&land, n);
        (0..n * n).filter(|&c| d[c] && ocean[c]).map(|c| c as u32).collect()
    };
    let drain = Drain { land: land.clone(), border };
    let (filled, order) = drain.flood(&hh);
    for &c in &order {
        hh[c as usize] = filled[c as usize];
    }
    let (rec, _) = drain.receivers(&hh);
    let cells = accumulate(&rec, &order, &vec![1.0; n * n]);
    let height: Vec<f32> = hh.iter().map(|&v| v as f32).collect();
    let to_sea: Vec<f32> = sea_cells.iter().map(|d| (d * CELL) as f32).collect();

    // ---- climate: warmth by latitude and height, rain from the west
    let warm_noise = noise(&mut rng, 3.0, 3, 0.5);
    let rain_noise = noise(&mut rng, 2.5, 3, 0.5);
    let mut temperature = vec![0f32; n * n];
    for c in 0..n * n {
        // by latitude, milder by the sea, in districts, colder with height
        let t = sea_temperature(c) + 0.06 * warm_noise[c] - hh[c].max(0.0) / LAPSE;
        temperature[c] = t.clamp(-1.0, 1.0) as f32;
    }
    // (the rise of the ranges, not of each ridge and gorge: the land smoothed over a couple of hundred blocks)
    let hs = ops::gaussian(&hh.iter().map(|v| v.max(0.0)).collect::<Vec<_>>(), n, 7.0);
    // ---- the plains (mod.rs PLAINS): where the plains' field lies, the land's relief eased down toward a level a
    // little over the valley floors (the land's lowest within LOW.0 cells, smoothed over LOW.1, PLAINS.6 of the way
    // up to the broad rise); then the hollows filled to their spill as the map's own are, so a basin behind ground the
    // plains leave as it was (the coast, the high country) is a level plain at its rim, not a bowl
    let (eased, calm): (Vec<f32>, Vec<f32>) = {
        // (the land's alone: the sea's floor is no valley, and a plain near the coast is not drawn down to it)
        const NONE: f64 = 1e6;
        let ground: Vec<f64> = (0..n * n).map(|c| if land[c] { hh[c].max(0.0) } else { NONE }).collect();
        let lowest: Vec<f64> =
            min_filter(&min_filter_t(&ground, n, LOW.0), n, LOW.0).iter().map(|&v| if v >= NONE { 0.0 } else { v }).collect();
        let low = ops::gaussian(&lowest, n, LOW.1);
        let mut e = hh.clone();
        let mut calm = vec![0.0; n * n];
        for c in 0..n * n {
            if !land[c] {
                continue;
            }
            let plain = super::plains(world_seed, x0 + xc(c), z0 + zc(c), hs[c], sea_cells[c] * CELL);
            if plain > 0.0 {
                // (never lowered more than PLAINS_DROP: a hill over the plain stands out of it, its top as it was)
                let level = low[c] + super::PLAINS.6 * (hs[c] - low[c]);
                let levelled = level + (hh[c] - level) * (1.0 - super::PLAINS.1 * plain);
                let standing = hh[c] - super::PLAINS_DROP * plain;
                e[c] = hh[c].min(levelled.max(standing));
                calm[c] = plain * super::smooth(-6.0, 0.0, levelled - standing);
            }
        }
        // (and never eased under the streams: the ground no lower than each channel cell's height less PLAINS_FAN a
        // block out from it, so where a stream comes down onto a plain the plain rises to it as a gentle fan)
        let mut guard: Vec<f64> =
            (0..n * n).map(|c| if land[c] && cells[c] as f32 >= STREAM_CELLS { hh[c] - 1.0 } else { f64::NEG_INFINITY }).collect();
        let (step, diag) = (super::PLAINS_FAN * CELL, super::PLAINS_FAN * CELL * std::f64::consts::SQRT_2);
        for pass in 0..2 {
            let order: Box<dyn Iterator<Item = usize>> = if pass == 0 { Box::new(0..n * n) } else { Box::new((0..n * n).rev()) };
            for c in order {
                let (i, j) = ((c / n) as i64, (c % n) as i64);
                let s = if pass == 0 { -1 } else { 1 };
                for (di, dj, cost) in [(s, -1, diag), (s, 0, step), (s, 1, diag), (0, s, step)] {
                    let (a, b) = (i + di, j + dj);
                    if a >= 0 && b >= 0 && a < n as i64 && b < n as i64 {
                        guard[c] = guard[c].max(guard[a as usize * n + b as usize] - cost);
                    }
                }
            }
        }
        for c in 0..n * n {
            e[c] = e[c].max(guard[c].min(hh[c]));
        }
        let calm = ops::gaussian(&calm, n, 1.0);
        (drain.flood(&e).0.iter().map(|&v| v as f32).collect(), calm.iter().map(|&v| v as f32).collect())
    };
    let rain = {
        let mut m = vec![1.0; n];
        let mut rain = vec![0.0; n * n];
        let mut prev: Vec<f64> = (0..n).map(|z| hs[z * n]).collect();
        let refill = 1.0 - (-KM / 0.8).exp();
        for x in 0..n {
            for z in 0..n {
                let c = z * n + x;
                let rise = (hs[c] - prev[z]).max(0.0);
                let rate = if land[c] { (0.012 + 0.012 * rise).min(0.3) } else { 0.004 };
                let p = m[z] * rate;
                rain[c] = p;
                m[z] -= 0.7 * p;
                // (the air takes up its water over open sea: not over each sound and fjord it crosses)
                if !land[c] {
                    m[z] += refill * super::smooth(2.0, 10.0, shore_cells[c]) * (1.0 - m[z]);
                }
                m[z] = m[z].clamp(0.0, 1.0);
                prev[z] = hs[c];
            }
            m = ops::gaussian_line(&m, 4.0);
        }
        let mut rain = ops::gaussian(&rain, n, 4.0);
        for c in 0..n * n {
            rain[c] *= 1.0 + 0.4 * rain_noise[c];
        }
        rain
    };
    // land by its rank in rain (rain smoothed over a couple of hundred blocks: the shadows are the ranges', not
    // each ridge's), shared out so each of vanilla's five humidity bands has a fifth of the land
    let rain = ops::gaussian(&rain, n, 10.0);
    let mut by_rain: Vec<usize> = (0..n * n).filter(|&c| land[c]).collect();
    by_rain.sort_by(|&a, &b| rain[a].total_cmp(&rain[b]).then(a.cmp(&b)));
    let mut rank = vec![-1.0f64; n * n];
    let cnt = by_rain.len().max(2);
    for (k, &c) in by_rain.iter().enumerate() {
        rank[c] = k as f64 / (cnt - 1) as f64;
    }
    let mut humidity: Vec<f32> = (0..n * n)
        .map(|c| {
            if rank[c] >= 0.0 {
                ops::interp(rank[c], &[0.0, 0.2, 0.4, 0.6, 0.8, 1.0], &[-1.0, -0.35, -0.1, 0.1, 0.3, 1.0]) as f32
            } else {
                0.0
            }
        })
        .collect();
    super::climate::spread_to_sea(&mut humidity, &land, n, 12);
    // how far inland, in vanilla's bands: coast, near, middle and far inland within a km and a half of the sea
    let continentalness: Vec<f32> = (0..n * n)
        .map(|c| {
            if land[c] {
                ops::interp(sea_cells[c] * CELL, &[0.0, 60.0, 260.0, 650.0, 1300.0], &[-0.17, -0.1, 0.04, 0.32, 0.6])
                    as f32
            } else {
                ops::interp(shore_cells[c] * CELL, &[0.0, 200.0, 800.0, 2000.0], &[-0.2, -0.3, -0.5, -0.8]) as f32
            }
        })
        .collect();
    let hp: Vec<f64> = hh.iter().map(|v| v.max(0.0)).collect();
    let (gz, gx) = ops::gradient(&ops::box_mean(&hp, n, 5), n, CELL);
    let enoise = noise(&mut rng, 1.5, 3, 0.5);
    let erosion: Vec<f32> = (0..n * n)
        .map(|c| {
            let steep = gz[c].hypot(gx[c]);
            (0.45 - 1.4 * (hh[c] / 190.0).clamp(0.0, 1.0) - 1.2 * steep + 0.4 * enoise[c]).clamp(-1.0, 1.0) as f32
        })
        .collect();
    let w1 = noise(&mut rng, 1.6, 3, 0.5);
    let weirdness: Vec<f32> = w1
        .iter()
        .map(|&v| {
            let v = v.clamp(-1.0, 1.0);
            (v.signum() * v.abs().max(0.06)) as f32
        })
        .collect();

    // ---- the watershed
    let mut basin = vec![0u32; n * n];
    for c in 0..n * n {
        basin[c] = c as u32;
    }
    for &c in &order {
        let c = c as usize;
        let r = rec[c] as usize;
        basin[c] = if r == c || !land[r] { c as u32 } else { basin[r] };
    }

    // ---- the channels
    let chan: Vec<bool> = (0..n * n).map(|c| land[c] && cells[c] as f32 >= STREAM_CELLS).collect();
    // the main stream into each channel cell: the largest flowing in
    let mut up = vec![u32::MAX; n * n];
    let mut order_s = vec![0u8; n * n];
    let mut inflow = vec![(0u8, 0u8); n * n];
    for &c in order.iter().rev() {
        let c = c as usize;
        if !chan[c] {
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
        order_s[c] = o;
        let r = rec[c] as usize;
        if r != c && chan[r] {
            let t = &mut inflow[r];
            if o > t.0 {
                *t = (o, 1);
            } else if o == t.0 {
                t.1 = t.1.saturating_add(1);
            }
            if up[r] == u32::MAX || cells[c] > cells[up[r] as usize] {
                up[r] = c as u32;
            }
        }
    }
    // each cell's point: its centre, moved a little at random on land
    let point = |c: usize| -> [f64; 2] {
        let p = [((c % n) as f64 - (n / 2) as f64) * CELL, ((c / n) as f64 - (n / 2) as f64) * CELL];
        if !land[c] {
            return p;
        }
        let hsh = ops::mix(&[world_seed, tx as i64 as u64, tz as i64 as u64, c as u64, 0x7017]);
        let j = |s: u32| (((hsh >> s) & 0xffff) as f64 / 65535.0 - 0.5) * CELL * 0.56;
        [p[0] + j(0), p[1] + j(16)]
    };
    let half_at = |c: usize| f64::from(half_width(cells[c] as f32));
    let hs = |x: f64, z: f64| ops::bicubic(&height, n, z / CELL + (n / 2) as f64, x / CELL + (n / 2) as f64);
    // each channel's samples along its curve: points, and the lowest ground about each (on its line and to either
    // side), the level its water may reach
    struct Run {
        pts: Vec<[f64; 2]>,
        lev: Vec<f64>,
        /// each sample's floodplain in the lowest country (`plain_wide`); its width at a level is `plain_low`
        pl: Vec<f64>,
    }
    let mut runs: Vec<Option<Run>> = (0..n * n).map(|_| None).collect();
    let mut arrive = vec![f64::INFINITY; n * n];
    let mut channel_cells: Vec<usize> = Vec::new();
    for &c in order.iter().rev() {
        let c = c as usize;
        if !chan[c] {
            continue;
        }
        channel_cells.push(c);
        let r = rec[c] as usize;
        let (p1, p2) = (point(c), point(r));
        let p0 = if up[c] != u32::MAX { point(up[c] as usize) } else { [2.0 * p1[0] - p2[0], 2.0 * p1[1] - p2[1]] };
        let p3 = if chan[r] && rec[r] as usize != r {
            point(rec[r] as usize)
        } else {
            [2.0 * p2[0] - p1[0], 2.0 * p2[1] - p1[1]]
        };
        let len = (p2[0] - p1[0]).hypot(p2[1] - p1[1]);
        let k = ((len / SAMPLE).ceil() as usize).max(2);
        let mut pts: Vec<[f64; 2]> = (0..=k).map(|i| catmull([p0, p1, p2, p3], i as f64 / k as f64)).collect();
        // a mouth runs on out into the sea, until the sea floor is a few blocks down
        if !chan[r] {
            let (ux, uz) = ((p2[0] - p1[0]) / len.max(1e-9), (p2[1] - p1[1]) / len.max(1e-9));
            let mut run = 0.0;
            while run < MOUTH_RUN && hs(pts[pts.len() - 1][0], pts[pts.len() - 1][1]) > -MOUTH_DEPTH {
                let e = pts[pts.len() - 1];
                pts.push([e[0] + ux * SAMPLE, e[1] + uz * SAMPLE]);
                run += SAMPLE;
            }
            // and ends in the sea: where, once in it, the sea floor rises again (it would cross a bar or an inlet's
            // far shore onto land), it stops
            let mut deepest = f64::INFINITY;
            for i in 1..pts.len() {
                let h = hs(pts[i][0], pts[i][1]);
                if deepest < 0.0 && h > deepest + 0.3 {
                    pts.truncate(i.max(2));
                    break;
                }
                if h < 0.0 || deepest < 0.0 {
                    deepest = deepest.min(h);
                }
            }
        }
        let k = pts.len() - 1;
        let half = half_at(c);
        // the stream cuts its own valley below the map's ground (which at cells of 32 blocks is too smooth to
        // hold one): deeper as it gathers water and the higher the country, nothing at the shore
        let cut = |low: f64| {
            let a = f64::from(cells[c]) / f64::from(STREAM_CELLS);
            let grows = 2.0 + 2.5 * (1.0 + a).ln() + 0.16 * low;
            grows.min(INCISE) * super::smooth(0.0, 24.0, low) * (0.25 + 0.75 * super::smooth(1.0, 4.0, a))
        };
        let mut level = arrive[c];
        let mut lev = Vec::with_capacity(k + 1);
        for i in 0..=k {
            let p = pts[i];
            let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(k)]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dz).max(1e-9);
            let (nx, nz) = (-dz / l, dx / l);
            let mut low = hs(p[0], p[1]);
            for off in [half + 2.0, half + 7.0, half + 14.0] {
                low = low.min(hs(p[0] + nx * off, p[1] + nz * off)).min(hs(p[0] - nx * off, p[1] - nz * off));
            }
            // (the stream wears down through the strata as the ground beside it does: it crosses a wall as a fall)
            let (mx, mz) = (p[0] + f64::from(tx) * SIZE, p[1] + f64::from(tz) * SIZE);
            let floor = low - cut(low);
            level = level.min(strata(world_seed, mx, mz, floor).min(floor));
            lev.push(level);
        }
        if chan[r] {
            arrive[r] = arrive[r].min(level);
        }
        let pl = pts.iter().map(|p| plain_wide(world_seed, p[0] + f64::from(tx) * SIZE, p[1] + f64::from(tz) * SIZE, half)).collect();
        runs[c] = Some(Run { pts, lev, pl });
    }
    // a tributary meets the stream it joins at that stream's level, over the last stretch before it; and where one
    // stream passes close by a lower one (not one it runs into), it comes down to where the lower one's valley side
    // stands, so neither's water ever spills over into the other's valley (then each again falls only downstream)
    // (the samples on a grid, once: they never move; after the first pass only those near a sample whose level
    // changed in the last are looked at again)
    let g = 16.0;
    let reach_keys = (REACH / g).ceil() as i32;
    // (keys over the tile and a margin for the mouths run out past it)
    let span = ((SIZE + 2.0 * (MOUTH_RUN + REACH + g)) / g).ceil() as i32;
    let key = |p: [f64; 2]| {
        let k = |v: f64| (((v + SIZE / 2.0 + MOUTH_RUN + REACH + g) / g).floor() as i32).clamp(0, span - 1);
        (k(p[0]), k(p[1]))
    };
    let slot = |(kx, kz): (i32, i32)| (kz * span + kx) as usize;
    let mut start = vec![0u32; (span * span) as usize + 1];
    for &c in &channel_cells {
        for &p in &runs[c].as_ref().unwrap().pts {
            start[slot(key(p)) + 1] += 1;
        }
    }
    for i in 0..(span * span) as usize {
        start[i + 1] += start[i];
    }
    let mut fill = start.clone();
    let mut entries = vec![(0u32, 0u32); start[(span * span) as usize] as usize];
    for &c in &channel_cells {
        for (i, &p) in runs[c].as_ref().unwrap().pts.iter().enumerate() {
            let s = slot(key(p));
            entries[fill[s] as usize] = (c as u32, i as u32);
            fill[s] += 1;
        }
    }
    // each piece's next RELATED pieces downstream
    let down = |c: usize| {
        let mut d = [u32::MAX; RELATED];
        let mut at = c;
        for slot in d.iter_mut() {
            let r = rec[at] as usize;
            if r == at || !chan[r] {
                break;
            }
            *slot = r as u32;
            at = r;
        }
        d
    };
    let downs: std::collections::HashMap<usize, [u32; RELATED]> = channel_cells.iter().map(|&c| (c, down(c))).collect();
    let related = |a: usize, b: usize| {
        let (da, db) = (&downs[&a], &downs[&b]);
        da.contains(&(b as u32)) || db.contains(&(a as u32)) || da.iter().any(|&x| x != u32::MAX && db.contains(&x))
    };
    let mut active: Option<std::collections::HashSet<(i32, i32)>> = None;
    for pass in 0..200 {
    let before: Vec<Vec<f64>> = channel_cells.iter().map(|&c| runs[c].as_ref().unwrap().lev.clone()).collect();
    if pass > 0 {
        let mut found: Vec<Vec<(usize, usize, f64)>> = vec![Vec::new(); channel_cells.len()];
        {
            let runs = &runs;
            let active = &active;
            let (start, entries, channel_cells, related) = (&start, &entries, &channel_cells, &related);
            ops::rows(&mut found, 1, |first, out| {
                for (o, slot_out) in out.iter_mut().enumerate() {
                    let c = channel_cells[first + o];
                    let run = runs[c].as_ref().unwrap();
                    let hc = half_at(c);
                    for (i, &p) in run.pts.iter().enumerate() {
                        let (kx, kz) = key(p);
                        if active.as_ref().is_some_and(|a: &std::collections::HashSet<(i32, i32)>| !a.contains(&(kx, kz))) {
                            continue;
                        }
                        let mut best = run.lev[i];
                        for qz in (kz - reach_keys).max(0)..=(kz + reach_keys).min(span - 1) {
                            for qx in (kx - reach_keys).max(0)..=(kx + reach_keys).min(span - 1) {
                                let sl = slot((qx, qz));
                                for &(c2, j) in &entries[start[sl] as usize..start[sl + 1] as usize] {
                                    if c2 as usize == c {
                                        continue;
                                    }
                                    let other = runs[c2 as usize].as_ref().unwrap();
                                    let lq = other.lev[j as usize];
                                    if lq >= best {
                                        continue;
                                    }
                                    let q = other.pts[j as usize];
                                    let d = (p[0] - q[0]).hypot(p[1] - q[1]);
                                    if d > REACH {
                                        continue;
                                    }
                                    // (within a block of its water: at its level)
                                    let side = if related(c, c2 as usize) { SIDE.0 } else { SIDE.1 };
                                    let pl = plain_low(other.pl[j as usize], lq);
                                    let up = rise_over((d - hc - side).max(0.0), half_at(c2 as usize), pl);
                                    best = best.min(lq + if up < 1.0 { 0.0 } else { up });
                                }
                            }
                        }
                        if best < run.lev[i] {
                            slot_out.push((c, i, best));
                        }
                    }
                }
            });
        }
        let lower: Vec<(usize, usize, f64)> = found.into_iter().flatten().collect();
        if lower.is_empty() {
            break;
        }
        for (c, i, v) in lower {
            let l = &mut runs[c].as_mut().unwrap().lev[i];
            *l = l.min(v);
        }
        // downstream again: nothing below rises above what is above it
        let mut arrive = vec![f64::INFINITY; n * n];
        for &c in &channel_cells {
            let run = runs[c].as_mut().unwrap();
            let mut level = arrive[c];
            for v in run.lev.iter_mut() {
                level = level.min(*v);
                *v = level;
            }
            let r = rec[c] as usize;
            if chan[r] {
                arrive[r] = arrive[r].min(level);
            }
        }
    }
    for &c in &channel_cells {
        let r = rec[c] as usize;
        let joined = if chan[r] { runs[r].as_ref().map(|j| j.lev[0]) } else { Some(0.0) };
        let reach = if chan[r] { half_at(r) + half_at(c) + JOIN } else { 0.0 };
        let Some(j) = joined else { continue };
        let run = runs[c].as_mut().unwrap();
        let end = *run.pts.last().unwrap();
        for i in 0..run.pts.len() {
            let p = run.pts[i];
            if (p[0] - end[0]).hypot(p[1] - end[1]) <= reach || i + 1 == run.pts.len() {
                run.lev[i] = run.lev[i].min(j);
            }
        }
    }
    // what changed this pass: the next looks again only within REACH of it
    let mut next = std::collections::HashSet::new();
    for (k, &c) in channel_cells.iter().enumerate() {
        let run = runs[c].as_ref().unwrap();
        for (i, &p) in run.pts.iter().enumerate() {
            if run.lev[i] < before[k][i] {
                let (kx, kz) = key(p);
                for dz in -reach_keys..=reach_keys {
                    for dx in -reach_keys..=reach_keys {
                        next.insert((kx + dx, kz + dz));
                    }
                }
            }
        }
    }
    if pass > 0 && next.is_empty() {
        break;
    }
    active = if pass == 0 { None } else { Some(next) };
    }
    // the pieces: one between each two samples, its level the whole blocks under the lower (the second's); and the
    // wall behind each, the channel's own rise upstream within REACH (along the main stream in)
    // stepped cascades (stage 6): about half the big falls (CASCADE.0 blocks or more) come down in three steps over
    // the last stretches above the wall instead of one, the stream cutting a notch back into the bench above it
    for (c, run) in runs.iter_mut().enumerate() {
        let Some(run) = run.as_mut() else { continue };
        for j in 3..run.lev.len() {
            let (top, foot) = (run.lev[j - 1].floor(), run.lev[j].floor());
            let d = top - foot;
            if d >= CASCADE.0 && ops::mix(&[world_seed, tx as i64 as u64, tz as i64 as u64, c as u64, j as u64, 0xCA5C]) % 2 == 0 {
                run.lev[j - 1] = run.lev[j - 1].min(top - (d * 2.0 / 3.0).round());
                run.lev[j - 2] = run.lev[j - 2].min(top - (d / 3.0).round());
            }
        }
    }
    // hanging mouths (after playtest 5): a small stream reaching a cliffed coast keeps its level out to the cliff's
    // edge and falls into the sea, rather than cutting its valley down through the cliff
    for &c in &channel_cells {
        if chan[rec[c] as usize] || half_at(c) > HANG.0 {
            continue;
        }
        let run = runs[c].as_mut().unwrap();
        let Some(e) = (0..run.pts.len()).rev().find(|&i| hs(run.pts[i][0], run.pts[i][1]) > 0.0) else { continue };
        if e + 1 >= run.pts.len() {
            continue;
        }
        let p = run.pts[e];
        if ops::fbm(world_seed ^ 0xC058, p[0] + f64::from(tx) * SIZE, p[1] + f64::from(tz) * SIZE, 2000.0, 2) < HANG.1 {
            continue;
        }
        let (mut b, mut back) = (e, 0.0);
        while b > 0 && back < HANG.2 {
            back += (run.pts[b][0] - run.pts[b - 1][0]).hypot(run.pts[b][1] - run.pts[b - 1][1]);
            b -= 1;
        }
        let held = run.lev[b];
        if held < HANG.3 || held > HANG_HIGH || back < HANG.2 {
            continue;
        }
        for v in &mut run.lev[b..=e] {
            *v = held;
        }
    }
    let level_at = |run: &Run, i: usize| -> f64 { run.lev[i + 1].max(0.0).floor() };
    let mut pieces: Vec<Piece> = Vec::new();
    let mut raw_links: Vec<(u32, u32, usize)> = Vec::new();
    let mut link_of = vec![u32::MAX; n * n];
    let mut falls: Vec<[f32; 4]> = Vec::new();
    for &c in &channel_cells {
        let run = runs[c].as_ref().unwrap();
        let half = half_at(c) as f32;
        let depth = depth_of(half);
        let first = pieces.len() as u32;
        let k = run.pts.len() - 1;
        // a mouth widens over its last stretch (blocks from the run's end at each sample)
        let to_end: Vec<f64> = {
            let mut v = vec![0.0; k + 1];
            for i in (0..k).rev() {
                let (a, b) = (run.pts[i], run.pts[i + 1]);
                v[i] = v[i + 1] + (b[0] - a[0]).hypot(b[1] - a[1]);
            }
            v
        };
        let mouth = !chan[rec[c] as usize];
        // pieces left in the plunge pool under a fall, and how much deeper it is
        let (mut pool, mut pool_depth, mut pool_wide) = (0, 0.0f32, 1.0f32);
        // the last fall's top (blocks over the sea) and how far back it is
        let (mut fall_top, mut since) = (f64::NEG_INFINITY, f64::INFINITY);
        for i in 0..k {
            let level = level_at(run, i);
            let before = if i > 0 {
                level_at(run, i - 1)
            } else if up[c] != u32::MAX {
                let u = runs[up[c] as usize].as_ref().unwrap();
                level_at(u, u.pts.len() - 2)
            } else {
                level
            };
            // the level REACH upstream: back along this run, then the main stream in
            let mut wall_top = level;
            let mut back = 0.0;
            let (mut rr, mut j, mut cc) = (run, i, c);
            loop {
                if j == 0 {
                    if up[cc] == u32::MAX {
                        break;
                    }
                    cc = up[cc] as usize;
                    rr = runs[cc].as_ref().unwrap();
                    j = rr.pts.len() - 1;
                }
                let (a, b) = (rr.pts[j - 1], rr.pts[j]);
                back += (b[0] - a[0]).hypot(b[1] - a[1]);
                j -= 1;
                wall_top = wall_top.max(level_at(rr, j));
                if back > REACH {
                    break;
                }
            }
            let (a, b) = (run.pts[i], run.pts[i + 1]);
            let step = (before - level).max(0.0) as f32;
            if step >= FALL {
                falls.push([a[0] as f32, a[1] as f32, (63.0 + before) as f32, step]);
                // the water falls into a pool it has worn at the wall's foot, wider and deeper than its channel
                // (a big fall's pool longer and wider: CASCADE.1)
                pool = if step >= 8.0 { 4 } else { 3 };
                pool_depth = (0.3 * step).clamp(1.0, 3.0).round();
                pool_wide = if step >= 8.0 { (step / CASCADE.1).clamp(1.0, 3.0).round() } else { 1.0 };
            }
            let (mut h, mut dp) = (half, depth);
            if pool > 0 {
                pool -= 1;
                h += pool_wide;
                dp += pool_depth;
            } else if 2.0 * half >= 4.0
                && ops::mix(&[world_seed, tx as i64 as u64, tz as i64 as u64, c as u64, i as u64, 0x9001]) % 11 == 0
            {
                // now and then a pool in a stream's run
                dp += 1.0;
            }
            if mouth {
                // the mouth: wider toward the sea, an estuary for the larger
                let t = 1.0 - super::smooth(0.0, 24.0 + 6.0 * f64::from(half), to_end[i + 1]);
                h += ((1.0 + 1.5 * half).min(8.0) * t as f32).max(0.0);
            }
            if f64::from(step) >= f64::from(NOTCH.0) {
                (fall_top, since) = (before, 0.0);
            }
            let notched = since == 0.0;
            let plain = if mouth {
                0.0
            } else {
                let (mx, mz) = (0.5 * (a[0] + b[0]) + f64::from(tx) * SIZE, 0.5 * (a[1] + b[1]) + f64::from(tz) * SIZE);
                plain_at(world_seed, mx, mz, level, f64::from(half))
            };
            pieces.push(Piece {
                a: [a[0] as f32, a[1] as f32],
                b: [b[0] as f32, b[1] as f32],
                level: (63.0 + level) as f32,
                half: h,
                depth: dp,
                step,
                wall: (wall_top - level) as f32,
                notch: if notched { (fall_top - level) as f32 } else { 0.0 },
                back: if notched { since as f32 } else { f32::INFINITY },
                plain: plain as f32,
            });
            since += (b[0] - a[0]).hypot(b[1] - a[1]);
        }
        link_of[c] = raw_links.len() as u32;
        raw_links.push((first, pieces.len() as u32, c));
    }
    let mut lists: Vec<Vec<u32>> = vec![Vec::new(); n * n];
    let links: Vec<Link> = raw_links
        .iter()
        .enumerate()
        .map(|(k, &(first, last, c))| {
            let ps = &pieces[first as usize..last as usize];
            let reach = REACH as f32;
            let lo = [
                ps.iter().map(|s| s.a[0].min(s.b[0])).fold(f32::MAX, f32::min) - reach,
                ps.iter().map(|s| s.a[1].min(s.b[1])).fold(f32::MAX, f32::min) - reach,
            ];
            let hi = [
                ps.iter().map(|s| s.a[0].max(s.b[0])).fold(f32::MIN, f32::max) + reach,
                ps.iter().map(|s| s.a[1].max(s.b[1])).fold(f32::MIN, f32::max) + reach,
            ];
            let cell = |v: f32| (f64::from(v) / CELL + (n / 2) as f64).round() as i64;
            for i in cell(lo[1]).max(0)..=cell(hi[1]).min(n as i64 - 1) {
                for j in cell(lo[0]).max(0)..=cell(hi[0]).min(n as i64 - 1) {
                    lists[i as usize * n + j as usize].push(k as u32);
                }
            }
            let r = rec[c] as usize;
            let drop = f64::from(ps[0].level - ps[ps.len() - 1].level);
            let run = ps.iter().map(|s| (s.b[0] - s.a[0]).hypot(s.b[1] - s.a[1])).sum::<f32>().max(1.0);
            let a_km = cells[c] * CELL * CELL / 1e6;
            Link {
                first,
                last,
                lo,
                hi,
                cell: c as u32,
                down: if chan[r] { link_of[r] } else { u32::MAX },
                area: a_km as f32,
                speed: (0.4 + 0.25 * (a_km * 100.0).max(1.0).log10() + 3.0 * (drop / f64::from(run)).sqrt()).min(3.0)
                    as f32,
                order: order_s[c],
            }
        })
        .collect();
    let mut start = Vec::with_capacity(n * n + 1);
    let mut index = Vec::new();
    for l in &lists {
        start.push(index.len() as u32);
        index.extend_from_slice(l);
    }
    start.push(index.len() as u32);
    falls.sort_by(|a, b| b[3].total_cmp(&a[3]));

    Tile {
        height,
        to_sea,
        eased,
        calm,
        trough,
        temperature,
        humidity,
        continentalness,
        erosion,
        weirdness,
        receivers: rec,
        area: cells.iter().map(|&v| v as f32).collect(),
        basin,
        pieces,
        links,
        link_of,
        start,
        index,
        falls,
    }
}
