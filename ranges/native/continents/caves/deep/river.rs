//! A deep river (docs/caves.md 2.3): a tunnel 200 to 700 blocks long with a channel down its middle and a walkway
//! ledge each side. Its water is still source blocks, level by level, drawn running and carrying the player as the
//! surface streams are (flow.rs, the glue's current, `current`); where its level steps down (a cascade, 1 to 4 blocks)
//! the water is vanilla's own flowing and falling water, written as the game would settle it, so no fluid tick is
//! ever scheduled:
//!
//! - the **lip**: each channel block downstream of the step that touches the upstream water's side holds flowing water
//!   one short of a source (`level=1`) at the upstream level, and under it falling water (`level=8`) down to the lower
//!   pool. A flowing block with a drop under it only falls (it spreads sideways only beside three sources), and falling
//!   water over water spreads no further (vanilla's `FlowingFluid.spread`, `isWaterHole`): settled.
//! - the ledges beside a step stand at the upper level, so the upper pool touches only rock or the lip.
//!
//! The river starts where water falls out of a slot in the rock into its first pool, and ends in a deep sump under a low
//! arch. Its tunnel is sealed below the walkway (no vanilla cave or aquifer meets its water); above the walkway vanilla's
//! caves may break into it, so it can be found. Where it passes under a geothermal site a stretch runs warm: magma in
//! the walls (never under water: no bubble column), calcite ledges.

use super::super::super::{World, geothermal, ops};
use super::super::Sense;
use super::{FLOOR, Put, no, TOP, Type, clear_of_structures, ground_suits, hash3, noise3};
use std::collections::HashMap;
use std::sync::Arc;

/// Blocks between the course's points.
const STEP: f64 = 4.0;
/// The walkway beside the channel (blocks), and the shell sealed round the tunnel.
const LEDGE: f64 = 2.5;
const SHELL: f64 = 2.0;
/// A course's length in points, least and most.
const POINTS: (i64, i64) = (70, 200);

pub struct River {
    seed: u64,
    pts: Vec<[f64; 2]>,
    dir: Vec<[f64; 2]>,
    level: Vec<i32>,
    half: Vec<f64>,
    depth: Vec<i32>,
    ledge: Vec<f64>,
    height: Vec<f64>,
    hot: Vec<bool>,
    /// (point index, drop): the cascades, the step lying between the point before and this one.
    pub cascades: Vec<(usize, i32)>,
    speed: f64,
    /// Segments by 16-block bucket (each segment k is points k, k+1).
    grid: HashMap<(i32, i32), Vec<usize>>,
}

/// Where a column lies on the course: the point it belongs to, its distance from the line and along-segment share.
#[derive(Clone, Copy)]
struct On {
    k: usize,
    d: f64,
}

impl River {
    fn near(&self, x: f64, z: f64) -> Option<On> {
        let (bx, bz) = ((x / 16.0).floor() as i32, (z / 16.0).floor() as i32);
        let mut best: Option<(f64, usize, f64)> = None;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let Some(segs) = self.grid.get(&(bx + dx, bz + dz)) else { continue };
                for &k in segs {
                    let (a, b) = (self.pts[k], self.pts[k + 1]);
                    let (vx, vz) = (b[0] - a[0], b[1] - a[1]);
                    let len2 = vx * vx + vz * vz;
                    let t = (((x - a[0]) * vx + (z - a[1]) * vz) / len2).clamp(0.0, 1.0);
                    let d = (x - a[0] - t * vx).hypot(z - a[1] - t * vz);
                    if best.is_none_or(|(bd, _, _)| d < bd) {
                        best = Some((d, k, t));
                    }
                }
            }
        }
        best.map(|(d, k, t)| On { k: if t < 0.5 { k } else { k + 1 }, d })
    }

    fn around(&self, k: usize) -> (i32, i32) {
        // (two points each way: beside a bend a block's nearest point can skip one)
        let lo = k.saturating_sub(2);
        let hi = (k + 2).min(self.level.len() - 1);
        let s = &self.level[lo..=hi];
        (*s.iter().min().unwrap_or(&self.level[k]), *s.iter().max().unwrap_or(&self.level[k]))
    }

    /// Whether column x z holds the channel's water, and at what level.
    fn wet(&self, x: i32, z: i32) -> Option<i32> {
        let on = self.near(f64::from(x) + 0.5, f64::from(z) + 0.5)?;
        (on.d <= self.half[on.k]).then_some(self.level[on.k])
    }

    pub fn column(&self, x: i32, z: i32, out: &mut Vec<(i32, Put)>) {
        let Some(on) = self.near(f64::from(x) + 0.5, f64::from(z) + 0.5) else { return };
        let k = on.k;
        let (half, ledge, depth) = (self.half[k], self.ledge[k], self.depth[k]);
        let tw = half + ledge;
        if on.d > tw + SHELL {
            return;
        }
        let level = self.level[k];
        let (lmin, lmax) = self.around(k);
        let hot = self.hot[k];
        let rock = if hot { "minecraft:calcite" } else { "minecraft:deepslate" };
        let base = lmin - depth - 2;
        let roof_h = self.height[k] * (1.0 - (on.d / (tw + 0.5)).powi(2)).max(0.0).sqrt();
        // under TOP, with its rock over it (a lip can stand over the walkway's level: the air over it kept under TOP too)
        let roof = (lmax + 1 + roof_h.floor() as i32).min(TOP - 1);
        let (fx, fz) = (f64::from(x), f64::from(z));
        if on.d <= half {
            // the channel: sealed under its bed, the bed, the water, a lip at a step, the tunnel's air
            for y in base..level - depth {
                out.push((y, Put::Seal("minecraft:deepslate")));
            }
            let bed = if noise3(self.seed ^ 0xBED, fx, 0.0, fz, 9.0) > 0.1 { "minecraft:sand" } else { "minecraft:gravel" };
            out.push((level - depth, Put::Set(bed)));
            for y in level - depth + 1..=level {
                out.push((y, Put::Set("minecraft:water")));
            }
            // the lip: upstream water at a side, higher
            let ups: Vec<i32> = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter_map(|(dx, dz)| self.wet(x + dx, z + dz)).collect();
            let up = ups.iter().copied().max();
            let mut top = level;
            if let Some(up) = up
                && up > level
            {
                // vanilla keeps a lip (water level 1) where it is fed by one or two sources over falling water, or by
                // one source on a pool: else it would turn to a source or spread aside, so there a sill of rock
                let fed = ups.iter().filter(|&&u| u == up).count();
                let settled = if up == level + 1 { fed < 2 } else { fed < 3 };
                for y in level + 1..up {
                    out.push((y, Put::Set(if settled { "minecraft:water[level=8]" } else { rock })));
                }
                out.push((up, Put::Set(if settled { "minecraft:water[level=1]" } else { rock })));
                top = up;
            }
            let roof = roof.max(top + 2).min(TOP);
            for y in top + 1..=roof {
                out.push((y, Put::Set("minecraft:air")));
            }
            for y in roof + 1..=roof + 2 {
                out.push((y, Put::Damp(rock)));
            }
        } else if on.d <= tw {
            // the walkway: solid up to the highest level about (so the upper pool beside a step touches rock), air over
            for y in base..=lmax {
                out.push((y, Put::Seal(rock)));
            }
            let roof = roof.max(lmax + 2).min(TOP);
            for y in lmax + 1..=roof {
                out.push((y, Put::Set("minecraft:air")));
            }
            for y in roof + 1..=roof + 2 {
                out.push((y, Put::Damp(rock)));
            }
        } else {
            // the shell: closed beside the walkway and the water, fluids kept out above
            for y in base..=lmax + 1 {
                out.push((y, Put::Seal(rock)));
            }
            for y in lmax + 2..=(lmax + 2 + self.height[k] as i32).min(TOP) {
                out.push((y, Put::Damp(rock)));
            }
            if hot && on.d <= tw + 1.0 && hash3(self.seed, x, lmax + 2, z, 0x3A6) < 0.35 {
                out.push((lmax + 2, Put::Set("minecraft:magma_block")));
            }
        }
    }

    /// The current at a block of the channel's still water (blocks a second, east and south).
    pub fn current(&self, x: i32, y: i32, z: i32) -> Option<[f32; 2]> {
        let on = self.near(f64::from(x) + 0.5, f64::from(z) + 0.5)?;
        let k = on.k;
        if on.d > self.half[k] || y > self.level[k] || y <= self.level[k] - self.depth[k] {
            return None;
        }
        let speed = self.speed_at(k);
        let d = self.dir[k];
        Some([(d[0] * speed) as f32, (d[1] * speed) as f32])
    }

    /// The channel's water level at column x z and its current there, if the channel holds the column.
    pub fn channel(&self, x: i32, z: i32) -> Option<(i32, [f32; 2])> {
        let on = self.near(f64::from(x) + 0.5, f64::from(z) + 0.5)?;
        let level = self.level[on.k];
        self.current(x, level, z).map(|c| (level, c))
    }

    /// The current's speed along the course at its point k (blocks a second): quicker below a cascade, slower in the
    /// sump.
    fn speed_at(&self, k: usize) -> f64 {
        let below = self.cascades.iter().any(|&(c, _)| k >= c && k < c + 3);
        let sump = k + 3 >= self.pts.len();
        self.speed * if below { 1.6 } else if sump { 0.3 } else { 1.0 }
    }

    /// The cascades (falls), the sump (a lake), and the channel's course every RIVER_STEP blocks (rivers), within r of
    /// x z.
    pub fn sense(&self, x: i32, z: i32, r: i32, sense: &mut Sense) {
        let r = f64::from(r);
        let (fx, fz) = (f64::from(x), f64::from(z));
        // the course: each stretch from point k to k + 1 walked in steps
        let mut carry = 0.0;
        for k in 0..self.pts.len().saturating_sub(1) {
            let (a, b) = (self.pts[k], self.pts[k + 1]);
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let mut t = carry;
            while t < len {
                let f = t / len;
                let p = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
                // (the level, width and speed of the course point nearest it, as `channel` gives them: a cascade's foot
                // takes the stretch below)
                if (p[0] - fx).hypot(p[1] - fz) <= r
                    && let Some(on) = self.near(p[0], p[1])
                {
                    let j = on.k;
                    sense.rivers.push(([p[0] as f32, self.level[j] as f32 + 1.0, p[1] as f32], (2.0 * self.half[j]) as f32, self.speed_at(j) as f32));
                }
                t += super::super::RIVER_STEP;
            }
            carry = t - len;
        }
        for &(k, drop) in &self.cascades {
            let p = self.pts[k];
            if (p[0] - fx).hypot(p[1] - fz) <= r {
                sense.falls.push(([p[0] as f32, self.level[k - 1] as f32 + 1.0, p[1] as f32], drop as f32));
            }
        }
        let last = self.pts.len() - 1;
        let p = self.pts[last];
        if (p[0] - fx).hypot(p[1] - fz) <= r {
            sense.lakes.push(([p[0] as f32, self.level[last] as f32 + 1.0, p[1] as f32], self.half[last] as f32 + 2.0));
        }
    }

    /// The course's points (for the preview's map).
    pub fn points(&self) -> &[[f64; 2]] {
        &self.pts
    }

    pub fn levels(&self) -> &[i32] {
        &self.level
    }
}

/// A river course in its cell (x0 z0 x1 z1) from about `at`, or None where the ground doesn't suit one.
pub fn plan(world: &Arc<World>, rng: &mut ops::Rng, at: [f64; 2], cell: [f64; 4]) -> Option<(River, ([i32; 3], [i32; 3]))> {
    let seed = ops::mix(&[world.seed(), rng.next_u64()]);
    let n = rng.int(POINTS.0, POINTS.1) as usize;
    // the course: a wandering walk, turned back toward the cell's middle near its edge
    let mid = [(cell[0] + cell[2]) / 2.0, (cell[1] + cell[3]) / 2.0];
    let mut a = rng.uniform(0.0, std::f64::consts::TAU);
    let mut pts = vec![at];
    for _ in 1..n {
        let p = *pts.last()?;
        let edge = (p[0] - cell[0]).min(cell[2] - p[0]).min(p[1] - cell[1]).min(cell[3] - p[1]);
        a += rng.normal() * 0.09;
        if edge < 110.0 {
            let home = (mid[1] - p[1]).atan2(mid[0] - p[0]);
            let mut turn = home - a;
            while turn > std::f64::consts::PI {
                turn -= std::f64::consts::TAU;
            }
            while turn < -std::f64::consts::PI {
                turn += std::f64::consts::TAU;
            }
            a += turn * 0.25;
        }
        pts.push([p[0] + STEP * a.cos(), p[1] + STEP * a.sin()]);
    }
    // never back within reach of itself (two stretches at their own levels side by side would open one's water on the
    // other's air): every pair of points apart along the course keeps two tunnels' widths and their shells apart
    let clear = 2.0 * (3.2 + LEDGE + SHELL) + 4.0;
    let skip = (2.0 * clear / STEP).ceil() as usize;
    for i in 0..n {
        for j in i + skip..n {
            if (pts[i][0] - pts[j][0]).hypot(pts[i][1] - pts[j][1]) < clear {
                return no("crosses itself");
            }
        }
    }
    let dir: Vec<[f64; 2]> = (0..n)
        .map(|k| {
            let (a, b) = (pts[k.saturating_sub(1)], pts[(k + 1).min(n - 1)]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dz).max(1e-9);
            [dx / l, dz / l]
        })
        .collect();
    // the cross-section along the course
    let half: Vec<f64> = (0..n).map(|k| if k < 2 { 0.75 } else { 1.6 + 1.6 * (0.5 + 0.5 * noise3(seed, k as f64, 0.0, 0.0, 30.0)) }).collect();
    let mut depth: Vec<i32> = (0..n).map(|k| if noise3(seed ^ 1, k as f64, 0.0, 0.0, 25.0) > 0.0 { 3 } else { 2 }).collect();
    let ledge: Vec<f64> = (0..n).map(|k| if k < 2 { 0.0 } else { LEDGE }).collect();
    for d in depth.iter_mut().skip(n - 3) {
        *d += 3;
    }
    // the levels: a slot 3 over the first pool, then cascades of 1 to 4 where the course runs straight
    let straight = |k: usize| {
        let (a, b) = (dir[k.saturating_sub(2)], dir[(k + 1).min(n - 1)]);
        a[0] * b[0] + a[1] * b[1] > 0.94
    };
    let l0 = rng.int(-27, -19) as i32;
    // the whole drop, the sump (its bed 6 under its water, and 4 of rock) kept over FLOOR
    let total = (rng.int(10, 27) as i32).min(l0 - FLOOR - 11);
    let mut drops = vec![0i32; n];
    drops[2] = 3;
    let mut left = total;
    let mut k = 6;
    while left > 0 && k + 6 < n {
        if straight(k) && rng.f64() < 0.28 {
            let d = (rng.int(1, 5) as i32).min(left);
            drops[k] = d;
            left -= d;
            k += 5;
        } else {
            k += 1;
        }
    }
    let mut level = Vec::with_capacity(n);
    let mut l = l0 + 3;
    for &d in &drops {
        l -= d;
        level.push(l);
    }
    if level[n - 1] - depth[n - 1] - 4 < FLOOR {
        return no("floor");
    }
    let cascades: Vec<(usize, i32)> = drops.iter().enumerate().filter(|(_, d)| **d > 0).map(|(k, d)| (k, *d)).collect();
    // the tunnel's height (6 to 10 over the walkway), low at the slot and the sump, and under TOP
    let height: Vec<f64> = (0..n)
        .map(|k| {
            let h = if k < 2 { 2.0 } else if k + 3 >= n { 3.0 } else { 6.0 + 4.0 * (0.5 + 0.5 * noise3(seed ^ 2, k as f64, 0.0, 0.0, 20.0)) };
            let lmax = level[k.saturating_sub(1)..=(k + 1).min(n - 1)].iter().copied().max().unwrap_or(level[k]);
            h.min(f64::from(TOP - 1 - (lmax + 1)))
        })
        .collect();
    if height.iter().skip(2).any(|&h| h < 3.0) {
        return no("height");
    }
    // the ground: land all along, none of vanilla's lush, dripstone, sulfur caves or deep dark about the water
    let lo = level[n - 1] - 8;
    let hi = l0 + 12;
    for k in (0..n).step_by(16).chain([n - 1]) {
        if !ground_suits(world, Type::River, pts[k], 10.0, lo, hi.min(TOP)) {
            return no("ground");
        }
    }
    let reach = 1.6 + 3.2 + LEDGE + SHELL + 1.0;
    let (mut x0, mut z0, mut x1, mut z1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in &pts {
        x0 = x0.min(p[0]);
        z0 = z0.min(p[1]);
        x1 = x1.max(p[0]);
        z1 = z1.max(p[1]);
    }
    if !clear_of_structures(world, [x0, z0, x1, z1], &pts, reach) {
        return no("structures");
    }
    // a warm stretch under a geothermal site
    let mut hot = vec![false; n];
    for k in (0..n).step_by(8) {
        let p = pts[k];
        if geothermal::sites_near(world, p[0] as i32, p[1] as i32).iter().any(|s| (s.x - p[0]).hypot(s.z - p[1]) < s.r + 90.0) {
            for h in hot.iter_mut().take((k + 8).min(n)).skip(k.saturating_sub(8)) {
                *h = true;
            }
        }
    }
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for k in 0..n - 1 {
        let (a, b) = (pts[k], pts[k + 1]);
        let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let key = ((m[0] / 16.0).floor() as i32, (m[1] / 16.0).floor() as i32);
        grid.entry(key).or_default().push(k);
    }
    // a segment's reach (under 12 blocks) is inside the 3x3 buckets round any column it touches
    let speed = rng.uniform(0.6, 1.1);
    let r = reach.ceil() as i32 + 1;
    let ymin = level[n - 1] - depth[n - 1] - 3;
    let ymax = TOP;
    let min = [x0.floor() as i32 - r, ymin, z0.floor() as i32 - r];
    let max = [x1.ceil() as i32 + r, ymax, z1.ceil() as i32 + r];
    let river = River { seed, pts, dir, level, half, depth, ledge, height, hot, cascades, speed, grid };
    Some((river, (min, max)))
}
