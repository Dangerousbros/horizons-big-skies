//! River deltas. Where a big river reaches a low coast it splits, a little way inland, into distributaries that
//! branch off it and off each other on toward the sea, each narrower than the channel it left, over a plain of low
//! levees, marsh and shallow bays built out a little into the water.
//!
//! - The way out to sea is the gradient of a smoothed signed distance to the coast (`Grid`, positive at sea, in
//!   blocks), worked out about each river's mouth from the map's cells. Every distributary has to gain distance
//!   from the land with each step it takes and end in open water; one that would turn along the coast or inland, cut
//!   through higher ground, a lake or another channel is aimed straighter, and failing that left out.
//! - The fan reaches 150 to 600 blocks inland of the coast, more for bigger rivers (`reach`).
//! - The plain's height comes from the channels: how far seaward a place is, how far from the nearest channel and
//!   how far between two of them. Low levees run beside each channel, marsh and shallow bays lie between them, open
//!   to the sea, and the front shelves gently into the water. Its edge is a smooth blend into the ground about it.
//!   No delta is made where ground inside its fan stands well above the plain.
//! - In the fan the climate is made wet, flat and valley-like, so vanilla picks a swamp or (warm) a mangrove swamp,
//!   and the beds of its water are mud and clay.
use super::{
    CLAY, MUD, ops, smooth,
    tile::{CELL, OCEAN_SCALE, Segment, Tile},
};
use std::collections::HashMap;

/// A delta's fan reaches this far inland of the coast (blocks), from a river of FLOW rain-km2 to the very largest.
pub const REACH_MIN: f64 = 150.0;
pub const REACH_MAX: f64 = 600.0;
const FLOW: f64 = 100.0;
/// A distributary is laid out in steps this long (blocks), turning at most TURN radians a step.
const STEP: f64 = 16.0;
const TURN: f64 = 0.14;
/// Each step must take a distributary at least this share of a step further from the land.
const SEAWARD: f64 = 0.2;
/// The coast's distance field is worked out over this many cells to each side of a river's mouth.
const RADIUS: i64 = 8;
/// A distributary crosses no ground the map has higher than this (blocks above the sea).
const LOW: f64 = 5.0;
/// No delta where ground under its fan stands this high on the map.
const HIGH: f64 = 8.0;
/// The plain: how far it rises from the front to the apex, its levees, and its bays' depth near the front (blocks).
const RISE: f64 = 2.2;
const LEVEE: f64 = 0.9;
const BAY: f64 = 2.0;
/// The plain's surface lies 0.6 blocks over the sea at the coast; the plain is dug no lower than this to make bays.
const DIG: f64 = 61.0;

/// Values on a window of the map's cells, Catmull-Rom between them.
pub struct Grid {
    origin: [f64; 2],
    m: usize,
    v: Vec<f32>,
}

impl Grid {
    pub fn at(&self, p: [f64; 2]) -> f64 {
        ops::bicubic(&self.v, self.m, (p[1] - self.origin[1]) / CELL, (p[0] - self.origin[0]) / CELL)
    }

    fn gradient(&self, p: [f64; 2]) -> [f64; 2] {
        let e = 0.5 * CELL;
        [
            (self.at([p[0] + e, p[1]]) - self.at([p[0] - e, p[1]])) / (2.0 * e),
            (self.at([p[0], p[1] + e]) - self.at([p[0], p[1] - e])) / (2.0 * e),
        ]
    }
}

/// One channel of a delta: its centre line from where it leaves its parent to open water, and its half width.
pub struct Branch {
    pub points: Vec<[f32; 2]>,
    pub half: f32,
}

/// A river's delta: its apex on the river, the way out to sea at its mouth, how far it reaches inland of the coast
/// (blocks), its distributaries (`links`, a range of the tile's links), and for the plain: its channels (the
/// river itself from the apex first), the coast's distance field about it and the box out of which it touches
/// nothing.
pub struct Delta {
    pub apex: [f32; 2],
    pub dir: [f32; 2],
    pub reach: f32,
    pub links: [u32; 2],
    pub branches: Vec<Branch>,
    pub seaward: Grid,
    pub lo: [f32; 2],
    pub hi: [f32; 2],
}

/// A place in a delta's fan: how far in it is (0 at its edge .. 1), and the plain's height there.
#[derive(Clone, Copy, Debug)]
pub struct Fan {
    pub mask: f64,
    pub plain: f64,
}

impl Fan {
    /// The ground, made the plain: built up where the plain is higher (out over the sea's floor), brought down
    /// where it is lower (but dug no deeper than DIG), blended into the ground about the fan at its edge.
    pub fn level(&self, ground: f64) -> f64 {
        let to = self.plain.max(ground.min(DIG));
        ground + (to - ground) * self.mask
    }
}

fn distance(p: [f64; 2], a: [f32; 2], b: [f32; 2]) -> f64 {
    let (ax, az) = (f64::from(a[0]), f64::from(a[1]));
    let (dx, dz) = (f64::from(b[0]) - ax, f64::from(b[1]) - az);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 { (((p[0] - ax) * dx + (p[1] - az) * dz) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - ax - t * dx).hypot(p[1] - az - t * dz)
}

fn to_line(p: [f64; 2], line: &[[f32; 2]]) -> f64 {
    line.windows(2).map(|w| distance(p, w[0], w[1])).fold(f64::MAX, f64::min)
}

fn to_line64(p: [f64; 2], line: &[[f64; 2]]) -> f64 {
    line.windows(2)
        .map(|w| distance(p, w[0].map(|v| v as f32), w[1].map(|v| v as f32)))
        .fold(f64::MAX, f64::min)
}

impl Delta {
    /// The fan at a point (blocks from the tile's centre): how far in, how far seaward (blocks past the coast),
    /// how far from the nearest channel's edge and the next's (blocks), and the nearest one's half width.
    fn place(&self, p: [f64; 2]) -> Option<(f64, f64, f64, f64, f64)> {
        let (x, z) = (p[0] as f32, p[1] as f32);
        if x < self.lo[0] || x > self.hi[0] || z < self.lo[1] || z > self.hi[1] {
            return None;
        }
        let (mut n1, mut n2, mut half) = (f64::MAX, f64::MAX, 0.0);
        for b in &self.branches {
            let d = to_line(p, &b.points) - f64::from(b.half);
            if d < n1 {
                (n2, n1, half) = (n1, d, f64::from(b.half));
            } else if d < n2 {
                n2 = d;
            }
        }
        let u = self.seaward.at(p);
        let reach = f64::from(self.reach);
        // narrow about the river at the apex, opening out toward the coast
        let out = 25.0 + (0.25 * reach + 10.0) * smooth(-reach, -0.3 * reach, u);
        let mask = 1.0 - smooth(0.5 * out, out, n1);
        (mask > 0.0).then_some((mask, u, n1.max(0.0), n2.max(0.0), half))
    }

    /// The fan at a point of the map (`px pz`, for the noise) that is `p` blocks from the tile's centre.
    pub fn fan(&self, seed: u64, px: f64, pz: f64, p: [f64; 2]) -> Option<Fan> {
        let (mask, u, n1, n2, half) = self.place(p)?;
        let reach = f64::from(self.reach);
        let inland = smooth(0.0, reach, -u);
        // rising gently back toward the apex
        let base = 63.6 + RISE * inland;
        // low levees beside the channels, lower toward the front
        let levee = LEVEE * (0.45 + 0.55 * inland) * (1.0 - smooth(2.0, 10.0 + 0.5 * half, n1));
        // between two channels (0 at one .. 1 midway): shallow bays near the front, open to the sea, marsh inland
        let mid = (n1 / (0.5 * (n1 + n2)).max(1.0)).clamp(0.0, 1.0);
        let bay = BAY * smooth(0.3, 0.9, mid) * (1.0 - smooth(0.0, 0.55 * reach, -u));
        // the front: built furthest out along the channels (their mouth bars), shelving gently into the sea
        let lobe = (0.12 * reach + 16.0) * (1.0 - smooth(0.15, 0.7, mid)) - 6.0;
        let front = 0.1 * (u - lobe).max(0.0);
        // tussocks on the marsh: only up, so they make no ponds
        let tussock = 0.35 * ops::fbm(seed ^ 0xDE17, px, pz, 45.0, 2).max(0.0);
        Some(Fan { mask, plain: base + levee - bay - front + tussock })
    }
}

/// The fan of any delta at a point of tile `tile` (`p` blocks from its centre, the map point `px pz`).
pub fn fan_at(tile: &Tile, seed: u64, px: f64, pz: f64, p: [f64; 2]) -> Option<Fan> {
    tile.deltas
        .iter()
        .filter_map(|d| d.fan(seed, px, pz, p))
        .max_by(|a, b| a.mask.total_cmp(&b.mask))
}

/// A delta's climate (vanilla's swamp or, warm, mangrove swamp: continentalness -0.11 or more, erosion 0.55 or
/// more, weirdness within 0.4 of the valley's) and its water's bed. `k` is how far into the fan (0 .. 1).
pub fn climate(c: &mut super::Column, mask: f64) {
    let k = smooth(0.2, 0.7, mask) as f32;
    if k <= 0.0 {
        return;
    }
    let to = |a: f32, b: f32| a + (b - a) * k;
    c.humidity = to(c.humidity, c.humidity.max(0.35));
    c.erosion = to(c.erosion, c.erosion.max(0.7));
    c.continentalness = to(c.continentalness, c.continentalness.max(-0.08));
    c.weirdness = to(c.weirdness, c.weirdness.clamp(-0.38, 0.38));
}

/// What the bed of a delta's water is made of: mud where it is warm (with some clay), clay where cool.
pub fn bed(temperature: f64, noise: f64) -> u8 {
    if (temperature >= 0.2 && noise < 0.45) || (temperature < 0.2 && noise < -0.3) { MUD } else { CLAY }
}

/// Where a river may build a delta: the land cell it leaves the land from, its flow (rain-km2) and its stretch
/// from there (an index into the links).
pub(super) struct Site {
    pub c: usize,
    pub q: f64,
    pub main: usize,
}

/// The map, for laying out deltas.
pub(super) struct Map<'a> {
    pub n: usize,
    /// Blocks above the sea (below it, unscaled), whether land, whether lake, by cell.
    pub h: &'a [f64],
    pub land: &'a [bool],
    pub lake: &'a [bool],
    /// Where each cell's water goes (itself in the sea).
    pub rec: &'a [u32],
    /// Where a river reaches the shore (the sea, or land under tile's DELTA_SHORE).
    pub shore: &'a dyn Fn(usize) -> bool,
    pub chance: &'a dyn Fn(usize, u64) -> f64,
}

impl Map<'_> {
    /// Under the sea in the world: the open sea, or the map's land drowned under it.
    fn wet(&self, c: usize) -> bool {
        !self.land[c] || self.h[c] < 0.0
    }

    fn cell(&self, p: [f64; 2]) -> usize {
        let n = self.n;
        let i = (p[1] / CELL + (n / 2) as f64).round().clamp(0.0, (n - 1) as f64) as usize;
        let j = (p[0] / CELL + (n / 2) as f64).round().clamp(0.0, (n - 1) as f64) as usize;
        i * n + j
    }

    /// The window of cells about cell c, each cell's value from `f`.
    fn grid(&self, c: usize, f: impl Fn(usize) -> f64) -> Grid {
        let n = self.n as i64;
        let (ci, cj) = ((c / self.n) as i64, (c % self.n) as i64);
        let m = (2 * RADIUS + 1) as usize;
        let mut v = Vec::with_capacity(m * m);
        for i in ci - RADIUS..=ci + RADIUS {
            for j in cj - RADIUS..=cj + RADIUS {
                v.push(f((i.clamp(0, n - 1) * n + j.clamp(0, n - 1)) as usize) as f32);
            }
        }
        let origin = [((cj - RADIUS) - n / 2) as f64 * CELL, ((ci - RADIUS) - n / 2) as f64 * CELL];
        Grid { origin, m, v }
    }

    /// How far seaward each cell about cell c is (blocks, from `mouth`, on the way the river's water goes): on
    /// land, how much shorter its water's way to the open sea is (down the drainage, which runs on down drowned
    /// valleys under the sea), at sea how far beyond that it is from land. Smoothed, so it turns gently. A coast
    /// here is often the head of a drowned valley, a narrow inlet: its way out to sea is down the valley.
    fn coast(&self, c: usize, mouth: f64) -> Grid {
        let n = self.n as i64;
        let (ci, cj) = ((c / self.n) as i64, (c % self.n) as i64);
        let at = |i: i64, j: i64| (i.clamp(0, n - 1) * n + j.clamp(0, n - 1)) as usize;
        let centre = |c: usize| [(c % self.n) as f64 * CELL, (c / self.n) as f64 * CELL];
        let mut way: HashMap<usize, f64> = HashMap::new();
        let down = |c: usize, way: &mut HashMap<usize, f64>| -> f64 {
            let mut path = vec![];
            let mut e = c;
            let mut base = loop {
                if let Some(&v) = way.get(&e) {
                    break v;
                }
                let r = self.rec[e] as usize;
                if !self.land[e] || r == e || path.len() > 4 * self.n {
                    break 0.0;
                }
                path.push(e);
                e = r;
            };
            while let Some(e) = path.pop() {
                let (p, q) = (centre(e), centre(self.rec[e] as usize));
                base += (p[0] - q[0]).hypot(p[1] - q[1]);
                way.insert(e, base);
            }
            way.get(&c).copied().unwrap_or(base)
        };
        let reference = down(c, &mut way) - mouth;
        let mut grid = self.grid(c, |_| 0.0);
        let m = grid.m;
        let far = 2 * RADIUS;
        for a in 0..m as i64 {
            for b in 0..m as i64 {
                let (i, j) = (ci - RADIUS + a, cj - RADIUS + b);
                let e = at(i, j);
                let v = if self.land[e] {
                    reference - down(e, &mut way)
                } else {
                    let mut best = (far * far) as f64;
                    for di in -far..=far {
                        for dj in -far..=far {
                            let d2 = (di * di + dj * dj) as f64;
                            if d2 < best && self.land[at(i + di, j + dj)] {
                                best = d2;
                            }
                        }
                    }
                    reference + best.sqrt() * CELL - 0.5 * CELL
                };
                grid.v[(a * m as i64 + b) as usize] = v as f32;
            }
        }
        // smoothed (1 2 1 each way, twice), so the way to the sea turns gently
        for _ in 0..2 {
            let old = grid.v.clone();
            let g = |i: usize, j: usize| f64::from(old[i.min(m - 1) * m + j.min(m - 1)]);
            for i in 0..m {
                for j in 0..m {
                    let mut s = 0.0;
                    for (di, wi) in [(i.wrapping_sub(1).min(i), 1.0), (i, 2.0), (i + 1, 1.0)] {
                        for (dj, wj) in [(j.wrapping_sub(1).min(j), 1.0), (j, 2.0), (j + 1, 1.0)] {
                            s += wi * wj * g(di, dj);
                        }
                    }
                    grid.v[i * m + j] = (s / 16.0) as f32;
                }
            }
        }
        grid
    }
}

/// A channel being laid out: its points (blocks from the tile's centre), half width and its points' shares of
/// its flow at the start (falling where a branch leaves it).
struct Channel {
    points: Vec<[f64; 2]>,
    half: f64,
    share: Vec<f64>,
}

fn angle_of(v: [f64; 2]) -> f64 {
    v[1].atan2(v[0])
}

fn wrap(a: f64) -> f64 {
    (a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}

/// Everything one delta's distributaries are laid out against.
struct Ground<'a> {
    map: &'a Map<'a>,
    seaward: &'a Grid,
    height: &'a Grid,
    reach: f64,
    /// How far out past the coast a distributary runs before it may end (in open water).
    out: f64,
}

impl Ground<'_> {
    /// A distributary from `start`, leaving at `heading` and turning toward `target` (radians), winding a little;
    /// none if it fails to gain distance from the land at every step, crosses higher ground or a lake, comes near
    /// another channel, or never reaches open water.
    fn grow(&self, start: [f64; 2], heading: f64, target: f64, half: f64, free: usize, phase: f64, avoid: &[Channel])
        -> Option<Vec<[f64; 2]>> {
        let steps = ((3.0 * self.reach + 400.0) / STEP) as usize;
        let (mut p, mut th) = (start, heading);
        let mut u0 = self.seaward.at(p);
        let mut points = vec![p];
        for i in 0..steps {
            let wind = 0.22 * (i as f64 * STEP / 110.0 * std::f64::consts::TAU + phase).sin();
            th += wrap(target + wind - th).clamp(-TURN, TURN);
            p = [p[0] + STEP * th.cos(), p[1] + STEP * th.sin()];
            points.push(p);
            let u = self.seaward.at(p);
            // always seaward, and steadily so once clear of the channel it left
            if u - u0 < if i >= free { SEAWARD * STEP } else { 0.0 } {
                eprintln!("DBG grow: not seaward at {i} u {u:.0} du {:.1} h {:.1}", u - u0, self.height.at(p));
                return None;
            }
            u0 = u;
            if u < 0.0 && (self.height.at(p) > LOW || self.map.lake[self.map.cell(p)]) {
                eprintln!("DBG grow: high at {i} u {u:.0} h {:.1}", self.height.at(p));
                return None;
            }
            if u > self.out + self.reach {
                eprintln!("DBG grow: too far at {i} u {u:.0} h {:.1}", self.height.at(p));
                return None;
            }
            if i >= free {
                for other in avoid {
                    if to_line64(p, &other.points) < half + other.half + 10.0 {
                        eprintln!("DBG grow: near at {i} u {u:.0}");
                        return None;
                    }
                }
            }
            if u >= self.out && self.height.at(p) < -0.3 {
                return Some(points);
            }
        }
        eprintln!("DBG grow: no open water, u {u0:.0} h {:.1}", self.height.at(p));
        None
    }
}

/// How far a delta reaches inland (blocks) for a river of `q` rain-km2.
pub fn reach_for(q: f64) -> f64 {
    (REACH_MIN + 110.0 * (q / FLOW).max(1.0).log2()).clamp(REACH_MIN, REACH_MAX)
}

/// Lays out each site's delta (the biggest rivers first; none overlapping another), adding its distributaries to
/// the segments and links, and narrowing the river below each place one leaves it.
pub(super) fn lay_out(map: &Map, sites: &mut [Site], segments: &mut Vec<Segment>, links: &mut Vec<[u32; 2]>)
    -> Vec<Delta> {
    // the stretches' ends, to follow a river from one to the next
    let key = |p: [f32; 2]| (p[0].round() as i32, p[1].round() as i32);
    let mut starts: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let mut ends: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (k, l) in links.iter().enumerate() {
        let (first, last) = (&segments[l[0] as usize], &segments[l[1] as usize - 1]);
        if first.level != 63.0 || first.still || first.dry {
            continue;
        }
        starts.entry(key(first.a)).or_default().push(k);
        ends.entry(key(last.b)).or_default().push(k);
    }
    let near = |segments: &[Segment], links: &[[u32; 2]], index: &HashMap<(i32, i32), Vec<usize>>, p: [f32; 2], end: bool| {
        let (x, z) = key(p);
        let mut best: Option<usize> = None;
        for dx in -1..=1 {
            for dz in -1..=1 {
                for &k in index.get(&(x + dx, z + dz)).into_iter().flatten() {
                    let s = if end { &segments[links[k][1] as usize - 1] } else { &segments[links[k][0] as usize] };
                    let q = if end { s.b } else { s.a };
                    if (q[0] - p[0]).hypot(q[1] - p[1]) <= 1.0
                        && best.is_none_or(|b| s.flow > segments[links[b][0] as usize].flow)
                    {
                        best = Some(k);
                    }
                }
            }
        }
        best
    };
    sites.sort_by(|a, b| b.q.total_cmp(&a.q).then(a.c.cmp(&b.c)));
    let mut deltas: Vec<Delta> = Vec::new();
    let mut why = [0usize; 8];
    for site in sites.iter() {
        let main = links[site.main];
        if segments[main[0] as usize].level != 63.0 {
            why[0] += 1;
            continue;
        }
        // the river: up a little way and down to its end, its pieces (each a segment index)
        let mut chain = vec![site.main];
        let mut length = 0.0;
        while length < 1.5 * REACH_MAX && chain.len() < 12 {
            let a = segments[links[chain[0]][0] as usize].a;
            let Some(k) = near(segments, links, &ends, a, true).filter(|k| !chain.contains(k)) else { break };
            length += (links[k][0]..links[k][1])
                .map(|i| f64::from((segments[i as usize].b[0] - segments[i as usize].a[0]).hypot(segments[i as usize].b[1] - segments[i as usize].a[1])))
                .sum::<f64>();
            chain.insert(0, k);
        }
        while chain.len() < 24 {
            let b = segments[links[chain[chain.len() - 1]][1] as usize - 1].b;
            let Some(k) = near(segments, links, &starts, b, false).filter(|k| !chain.contains(k)) else { break };
            chain.push(k);
        }
        let pieces: Vec<usize> = chain.iter().flat_map(|&k| links[k][0] as usize..links[k][1] as usize).collect();
        let mut points: Vec<[f64; 2]> = vec![segments[pieces[0]].a.map(f64::from)];
        points.extend(pieces.iter().map(|&i| segments[i].b.map(f64::from)));
        let r = map.rec[site.c] as usize;
        let (pc, pr) = ([(site.c % map.n) as f64, (site.c / map.n) as f64], [(r % map.n) as f64, (r / map.n) as f64]);
        let seaward = map.coast(site.c, 0.5 * CELL * (pc[0] - pr[0]).hypot(pc[1] - pr[1]));
        {
            let n = map.n as i64;
            let (ci, cj) = ((site.c / map.n) as i64, (site.c % map.n) as i64);
            eprintln!("DBG site cell {ci} {cj} q {:.0}", site.q);
            for i in ci - 10..=ci + 10 {
                let row: String = (cj - 10..=cj + 10).map(|j| {
                    let c = (i * n + j) as usize;
                    let ch = if !map.land[c] { '~' } else if map.h[c] < 0.0 { '-' } else if map.h[c] < 0.5 { '_' } else if map.h[c] < 3.0 { '.' } else if map.h[c] < 8.0 { 'o' } else { '#' };
                    if i == ci && j == cj { '@' } else { ch }
                }).collect();
                let urow: String = (cj - 10..=cj + 10).map(|j| {
                    let p = [((j - n / 2) as f64) * CELL, ((i - n / 2) as f64) * CELL];
                    let v = seaward.at(p);
                    if v > 300.0 { 'S' } else if v > 0.0 { 's' } else if v > -300.0 { 'l' } else { 'L' }
                }).collect();
                eprintln!("DBG {row}   {urow}");
            }
        }
        let height = map.grid(site.c, |c| if map.land[c] { map.h[c] } else { map.h[c] * OCEAN_SCALE });
        // where it crosses the coast
        let u: Vec<f64> = points.iter().map(|&p| seaward.at(p)).collect();
        let mut along = vec![0.0];
        for w in points.windows(2) {
            along.push(along[along.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        // (or where it ends, on the low shore land short of the open sea)
        let Some(mouth) = u.iter().position(|&v| v >= 0.0).or_else(|| (u[u.len() - 1] > -1.5 * CELL).then(|| u.len() - 1))
        else {
            eprintln!("DBG no mouth: last u {:.0}", u[u.len() - 1]);
            why[1] += 1;
            continue;
        };
        if mouth == 0 {
            why[2] += 1;
            continue;
        }
        // the apex: back up the river until it is the fan's reach inland (or has run half as far again along a river
        // that hugs the coast), but not onto higher ground or a lake
        let want = reach_for(site.q);
        let mut apex = mouth;
        while apex > 0 && along[mouth] - along[apex - 1] <= 1.5 * want && -u[apex] < want {
            apex -= 1;
        }
        while apex < mouth && (height.at(points[apex]) > HIGH || map.lake[map.cell(points[apex])]) {
            apex += 1;
        }
        let reach = want;
        if along[mouth] - along[apex] < 0.5 * REACH_MIN || mouth - apex < 4 {
            why[3] += 1;
            eprintln!("DBG short: reach {reach:.0} mouth {mouth} apex {apex} u {:?}", &u[..u.len().min(40)].iter().map(|v| *v as i32).collect::<Vec<_>>());
            continue;
        }
        // the way out to sea at the mouth, across the coast
        let g = seaward.gradient(points[mouth]);
        eprintln!("DBG mouth u {:.0} grad {:.2} {:.2}", u[mouth], g[0], g[1]);
        let normal = if g[0].hypot(g[1]) > 0.2 {
            angle_of(g)
        } else {
            angle_of([points[mouth][0] - points[mouth - 1][0], points[mouth][1] - points[mouth - 1][1]])
        };
        let ground = Ground { map, seaward: &seaward, height: &height, reach, out: 30.0 + 0.15 * reach };
        // the river from the apex, then its distributaries: leaving it one after another, each with a share of
        // its flow, wider spread the further up they leave it
        let half = f64::from(segments[pieces[apex.min(pieces.len() - 1)]].half);
        let depth = f64::from(segments[pieces[apex.min(pieces.len() - 1)]].depth);
        let mut channels = vec![Channel {
            points: points[apex..].to_vec(),
            half,
            share: vec![1.0; points.len() - apex],
        }];
        // each channel's parent, where it leaves it, and the side it went
        let mut tree: Vec<(usize, usize, f64, f64)> = vec![(0, 0, 0.0, 0.0)];
        let scale = (site.q / FLOW).max(1.0).log2();
        let splits = (2.0 + scale.round()).clamp(2.0, 4.0) as usize;
        let mut side = if (map.chance)(site.c, 0xDE20) < 0.5 { 1.0 } else { -1.0 };
        let mut planned: Vec<(usize, f64)> = (0..splits)
            .map(|i| {
                let f = 0.1 + 0.65 * (i as f64 + 0.3 + 0.4 * (map.chance)(site.c, 0xDE21 + i as u64)) / splits as f64;
                (((mouth - apex) as f64 * f).round() as usize, f)
            })
            .collect();
        planned.dedup_by_key(|s| s.0);
        let try_branch = |channels: &[Channel], parent: usize, at: usize, side: f64, offset: f64, salt: u64| {
            let line = &channels[parent].points;
            let at = at.clamp(1, line.len() - 2);
            let tangent = angle_of([line[at + 1][0] - line[at - 1][0], line[at + 1][1] - line[at - 1][1]]);
            let share = 0.3 + 0.15 * (map.chance)(site.c, salt);
            let flow = channels[parent].share[at] * share;
            let half = (half * flow.sqrt()).max(2.5);
            let free = 5 + (2.0 * channels[parent].half / STEP).ceil() as usize;
            let phase = std::f64::consts::TAU * (map.chance)(site.c, salt + 1);
            // aimed as planned, else straighter out to sea
            for aim in [1.0, 0.6, 0.3] {
                let target = normal + offset * aim;
                let heading = tangent + wrap(target - tangent).clamp(-0.8, 0.8);
                if let Some(points) = ground.grow(line[at], heading, target, half, free, phase, channels) {
                    return Some((at, share, flow, half, points, target));
                }
            }
            None
        };
        for (i, &(at, f)) in planned.iter().enumerate() {
            let spread = (0.3 + 0.55 * (1.0 - f)) * (0.85 + 0.3 * (map.chance)(site.c, 0xDE30 + i as u64));
            let made = try_branch(&channels, 0, at, side, side * spread, 0xDE40 + 2 * i as u64);
            if let Some((at, share, flow, h, pts, target)) = made {
                for s in &mut channels[0].share[at..] {
                    *s *= 1.0 - share;
                }
                let n = pts.len();
                channels.push(Channel { points: pts, half: h, share: vec![flow; n] });
                tree.push((0, at, side, target));
            }
            side = -side;
        }
        // big rivers' distributaries split again, about halfway to the coast
        if site.q >= 250.0 {
            for k in 1..channels.len() {
                let (_, _, pside, target) = tree[k];
                let line = &channels[k].points;
                let Some(coast) = line.iter().position(|&p| seaward.at(p) >= 0.0) else { continue };
                if coast < 8 {
                    continue;
                }
                let at = coast / 2;
                // to the outside, wider, or the inside, straighter
                let outer = (map.chance)(site.c, 0xDE50 + k as u64) < 0.5;
                let side = if outer { pside } else { -pside };
                let offset = target - normal + side * 0.35;
                let made = try_branch(&channels, k, at, side, offset, 0xDE60 + 2 * k as u64);
                if let Some((at, share, flow, h, pts, target)) = made {
                    for s in &mut channels[k].share[at..] {
                        *s *= 1.0 - share;
                    }
                    let n = pts.len();
                    channels.push(Channel { points: pts, half: h, share: vec![flow; n] });
                    tree.push((k, at, side, target));
                }
            }
        }
        if channels.len() < 2 {
            why[4] += 1;
            continue;
        }
        // its box: the channels', and the fan's widest reach beyond them
        let margin = (35.0 + 0.25 * reach + half) as f32;
        let all = channels.iter().flat_map(|ch| ch.points.iter());
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in all {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i] as f32 - margin);
                hi[i] = hi[i].max(p[i] as f32 + margin);
            }
        }
        if deltas.iter().any(|d| lo[0] < d.hi[0] && hi[0] > d.lo[0] && lo[1] < d.hi[1] && hi[1] > d.lo[1]) {
            why[5] += 1;
            continue;
        }
        let mut delta = Delta {
            apex: points[apex].map(|v| v as f32),
            dir: [normal.cos() as f32, normal.sin() as f32],
            reach: reach as f32,
            links: [0, 0],
            branches: channels
                .iter()
                .map(|ch| Branch { points: ch.points.iter().map(|p| p.map(|v| v as f32)).collect(), half: ch.half as f32 })
                .collect(),
            seaward,
            lo,
            hi,
        };
        // no delta where ground in its fan stands well above its plain, or over a lake
        let mut ok = true;
        let mut z = f64::from(lo[1]);
        while ok && z <= f64::from(hi[1]) {
            let mut x = f64::from(lo[0]);
            while x <= f64::from(hi[0]) {
                if let Some((mask, u, ..)) = delta.place([x, z]) {
                    let c = map.cell([x, z]);
                    if mask > 0.5 && ((u < 0.0 && height.at([x, z]) > HIGH) || map.lake[c]) {
                        ok = false;
                        break;
                    }
                }
                x += 40.0;
            }
            z += 40.0;
        }
        if !ok {
            why[6] += 1;
            continue;
        }
        // the river narrows below each distributary leaving it
        for (j, &i) in pieces.iter().enumerate().skip(apex) {
            let share = channels[0].share[j - apex];
            if share < 1.0 {
                segments[i].half = (half * share.sqrt()).max(3.0) as f32;
                segments[i].depth = (depth * share.powf(0.3)).max(2.0) as f32;
            }
        }
        let first = links.len() as u32;
        for k in 1..channels.len() {
            let (parent, at, ..) = tree[k];
            let like = segments[if parent == 0 { pieces[(apex + at).min(pieces.len() - 1)] } else { pieces[apex] }];
            let ch = &channels[k];
            let start = segments.len() as u32;
            for (j, w) in ch.points.windows(2).enumerate() {
                let share = ch.share[j];
                let half = (ch.half * (share / ch.share[0]).sqrt()).max(2.5);
                segments.push(Segment {
                    a: w[0].map(|v| v as f32),
                    b: w[1].map(|v| v as f32),
                    level: 63.0,
                    half: half as f32,
                    depth: (depth * share.powf(0.3)).max(2.0) as f32,
                    speed: 0.6,
                    flow: like.flow * share as f32,
                    drop: 0.0,
                    pool: 0.0,
                    wall: like.wall.max(1.0),
                    braid: 0.0,
                    still: false,
                    dry: false,
                    ..like
                });
            }
            links.push([start, segments.len() as u32]);
        }
        delta.links = [first, links.len() as u32];
        deltas.push(delta);
    }
    eprintln!("DBG sites {} why {why:?}", sites.len());
    deltas
}
