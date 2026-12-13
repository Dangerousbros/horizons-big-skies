//! What the deep tier's rooms share (docs/caves.md 9): the measured vanilla amounts the probes compare against, the
//! domed hall a deep dark rift ends in, and the dark-floor measure. (The old crystal geode, mushroom grove, copper
//! works and lush garden gave way to the regions: region.rs, cavern.rs.)

use super::super::super::ops;
use super::{Put, TOP};
use std::collections::HashMap;

/// An average vanilla geode's budding amethyst: caves_probe's count over vanilla geodes (seed 20261112, 256 chunks
/// decorated: 7 geodes, 8 to 51 each, mean 25.3). The deep caves add none.
pub const VANILLA_GEODE_BUDDING: f64 = 25.3;
/// Vanilla's copper ore in a chunk of these worlds: caves_probe's mean over 256 decorated chunks (seed 20261112).
/// The deep caves add none; their copper blocks are capped a chunk (region.rs `COPPER_PER_CHUNK`).
pub const VANILLA_COPPER_PER_CHUNK: f64 = 126.9;

fn bounds(c: [f64; 3], r: [f64; 3], pad: f64) -> ([i32; 3], [i32; 3]) {
    (
        [(c[0] - r[0] - pad).floor() as i32, (c[1] - r[1] - pad).floor() as i32, (c[2] - r[2] - pad).floor() as i32],
        [(c[0] + r[0] + pad).ceil() as i32, (c[1] + r[1] + pad).ceil() as i32, (c[2] + r[2] + pad).ceil() as i32],
    )
}

fn grow(a: ([i32; 3], [i32; 3]), b: ([i32; 3], [i32; 3])) -> ([i32; 3], [i32; 3]) {
    (
        [a.0[0].min(b.0[0]), a.0[1].min(b.0[1]), a.0[2].min(b.0[2])],
        [a.1[0].max(b.1[0]), a.1[1].max(b.1[1]), a.1[2].max(b.1[2])],
    )
}

/// A domed hall: a footprint (middle, radii), its floor's level, and its height.
#[derive(Clone, Copy, Debug)]
pub struct Dome {
    pub c: [f64; 2],
    pub r: [f64; 2],
    pub y0: i32,
    pub h: f64,
}

/// A set of domes (a hall and its grottos) with a terraced floor: the floor and roof over a column, if inside.
pub struct Domes {
    pub seed: u64,
    pub domes: Vec<Dome>,
}

impl Domes {
    /// How far out in the footprint a column is (under 1 inside), the dome that holds it most.
    pub fn reach(&self, x: f64, z: f64) -> Option<(f64, &Dome)> {
        let wob = 0.1 * ops::fbm(self.seed, x, z, 26.0, 2);
        self.domes
            .iter()
            .map(|d| ((((x - d.c[0]) / d.r[0]).powi(2) + ((z - d.c[1]) / d.r[1]).powi(2)).sqrt() + wob, d))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The terraces' step at a column (-2..2 blocks).
    pub fn terrace(&self, x: f64, z: f64) -> i32 {
        (2.4 * ops::fbm(self.seed ^ 0x7E2, x, z, 24.0, 2)).round() as i32
    }

    /// The floor (its top block) and roof (its highest air) over a column, if the hall covers it.
    pub fn span(&self, x: i32, z: i32) -> Option<(i32, i32)> {
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        let (r, d) = self.reach(fx, fz)?;
        if r >= 1.0 {
            return None;
        }
        let floor = d.y0 + self.terrace(fx, fz);
        let roof = d.y0 as f64 + d.h * (1.0 - r * r).sqrt().powf(0.8) + 2.0 * ops::fbm(self.seed ^ 0x500F, fx, fz, 14.0, 2);
        let roof = (roof.floor() as i32).min(TOP - 2);
        (roof - floor >= 3).then_some((floor, roof))
    }

    pub fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let mut b = ([i32::MAX; 3], [i32::MIN; 3]);
        for d in &self.domes {
            b = grow(b, bounds([d.c[0], f64::from(d.y0) + d.h / 2.0, d.c[1]], [d.r[0] * 1.15, d.h / 2.0 + 4.0, d.r[1] * 1.15], 4.0));
        }
        b
    }
}

/// The share of a site's floor (open blocks over a solid one) at block light 0, the light flooded from every source
/// the site's own columns put through their own open blocks. `light` tells a block: None solid, Some(0) open (light
/// passes, a floor may be under it), Some(level) a light source.
pub(crate) fn dark_floor((min, max): ([i32; 3], [i32; 3]), column: &dyn Fn(i32, i32, &mut Vec<(i32, Put)>), light: &dyn Fn(&str) -> Option<u8>) -> f64 {
    let n = [(max[0] - min[0] + 1) as usize, (max[1] - min[1] + 1) as usize, (max[2] - min[2] + 1) as usize];
    let idx = |x: i32, y: i32, z: i32| ((y - min[1]) as usize * n[2] + (z - min[2]) as usize) * n[0] + (x - min[0]) as usize;
    // 0 solid, 1 open, 2 a source (not a floor's air)
    let mut kind = vec![0u8; n[0] * n[1] * n[2]];
    let mut lit = vec![0u8; kind.len()];
    let mut queue = std::collections::VecDeque::new();
    let mut out = Vec::new();
    let mut last: HashMap<i32, &str> = HashMap::new();
    for z in min[2]..=max[2] {
        for x in min[0]..=max[0] {
            out.clear();
            last.clear();
            column(x, z, &mut out);
            for &(y, p) in &out {
                if (min[1]..=max[1]).contains(&y) && matches!(p, Put::Set(_) | Put::Seal(_)) {
                    last.insert(y, p.block());
                }
            }
            for (&y, &b) in &last {
                let i = idx(x, y, z);
                match light(b) {
                    None => kind[i] = 0,
                    Some(0) => kind[i] = 1,
                    Some(l) => {
                        kind[i] = 2;
                        lit[i] = l;
                        queue.push_back(i);
                    }
                }
            }
        }
    }
    let (sx, sz, sy) = (1, n[0], n[0] * n[2]);
    while let Some(i) = queue.pop_front() {
        let l = lit[i];
        if l <= 1 {
            continue;
        }
        let (x, rest) = (i % n[0], i / n[0]);
        let (z, y) = (rest % n[2], rest / n[2]);
        let mut go = |j: usize| {
            if kind[j] == 1 && lit[j] < l - 1 {
                lit[j] = l - 1;
                queue.push_back(j);
            }
        };
        if x > 0 { go(i - sx) }
        if x + 1 < n[0] { go(i + sx) }
        if z > 0 { go(i - sz) }
        if z + 1 < n[2] { go(i + sz) }
        if y > 0 { go(i - sy) }
        if y + 1 < n[1] { go(i + sy) }
    }
    let (mut floors, mut dark) = (0u32, 0u32);
    for i in sy..kind.len() {
        if kind[i] == 1 && kind[i - sy] == 0 {
            floors += 1;
            if lit[i] == 0 {
                dark += 1;
            }
        }
    }
    f64::from(dark) / f64::from(floors.max(1))
}
