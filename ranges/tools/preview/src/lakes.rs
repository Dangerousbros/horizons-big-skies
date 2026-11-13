use crate::continents::{
    Column, DRY, World, ops,
    tile::{CELL, N},
};
use std::collections::VecDeque;

pub const SITE: i32 = 384;
const DIRECTIONS: [(f64, f64); 8] = [
    (1.0, 0.0),
    (std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2),
    (0.0, 1.0),
    (-std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2),
    (-1.0, 0.0),
    (-std::f64::consts::FRAC_1_SQRT_2, -std::f64::consts::FRAC_1_SQRT_2),
    (0.0, -1.0),
    (std::f64::consts::FRAC_1_SQRT_2, -std::f64::consts::FRAC_1_SQRT_2),
];

#[derive(Clone, Copy, Debug)]
pub struct Tarn {
    pub x: i32,
    pub z: i32,
    pub radius: f64,
    pub level: f64,
    pub depth: f64,
}

fn clear(c: Column) -> bool {
    c.water == DRY && c.floor == f32::MAX && c.bank == DRY
}

pub fn site(seed: i64, cx: i32, cz: i32, column: impl Fn(i32, i32) -> Column) -> Option<Tarn> {
    let mut rng = ops::Rng::new(ops::mix(&[seed as u64, cx as u64, cz as u64, 0x5441524e]));
    for _ in 0..12 {
        // Leave room for the wet footprint, the enclosing lip and the blend to the original ground.
        let x = cx
            .checked_mul(SITE)?
            .checked_add(rng.int(96, i64::from(SITE - 96)) as i32)?;
        let z = cz
            .checked_mul(SITE)?
            .checked_add(rng.int(96, i64::from(SITE - 96)) as i32)?;
        let c = column(x, z);
        if !(150.0..=228.0).contains(&c.ground) || !clear(c) {
            continue;
        }
        let radius = rng.uniform(20.0, 75.0);
        let at = |dx: f64, dz: f64, r: f64| column(x + (dx * r).round() as i32, z + (dz * r).round() as i32);
        let rim = DIRECTIONS.map(|(dx, dz)| at(dx, dz, radius));
        if !rim.iter().copied().all(clear) {
            continue;
        }
        let lowest = rim.iter().map(|c| f64::from(c.ground)).fold(f64::INFINITY, f64::min);
        let high = rim
            .iter()
            .map(|c| f64::from(c.ground))
            .fold(f64::NEG_INFINITY, f64::max);
        let centre = f64::from(c.ground);
        if lowest < centre - 10.0 || lowest > centre + 14.0 || high < centre + 19.0 || high - lowest < 19.0 {
            continue;
        }
        let level = (lowest.min(centre + 3.0) - 1.0).floor();
        if !(150.0..=230.0).contains(&level) {
            continue;
        }
        // Avoid filling over a mapped stream or lake, even where the centre and rim are dry.
        let reach = (radius + 12.0).ceil() as i32;
        if (-reach..=reach).any(|dz| {
            (-reach..=reach)
                .any(|dx| f64::from(dx).hypot(f64::from(dz)) <= radius + 12.0 && !clear(column(x + dx, z + dz)))
        }) {
            continue;
        }
        return Some(Tarn {
            x,
            z,
            radius,
            level,
            depth: rng.uniform(4.0, 11.0),
        });
    }
    None
}

impl Tarn {
    pub fn apply(self, x: i32, z: i32, c: &mut Column) {
        let r = (f64::from(x) - f64::from(self.x)).hypot(f64::from(z) - f64::from(self.z));
        if !clear(*c) || r >= self.radius + 12.0 {
            return;
        }
        if r < self.radius {
            let t = r / self.radius;
            let bed = self.level - self.depth * (1.0 - t * t).max(0.01);
            c.ground = c.ground.min(bed as f32);
            c.water = self.level as f32;
            c.bottom = c.ground.floor();
        } else {
            // The dry rim closes the basin even between the sampled rim points.
            let t = (r - self.radius) / 12.0;
            let w = 1.0 - t * t * (3.0 - 2.0 * t);
            let ground = f64::from(c.ground);
            c.ground = (ground + (self.level + 1.0 - ground).max(0.0) * w) as f32;
        }
    }
}

pub fn sites(seed: i64, world: &World, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<Tarn> {
    let mut out = Vec::new();
    for cz in z0.div_euclid(SITE)..=z1.div_euclid(SITE) {
        for cx in x0.div_euclid(SITE)..=x1.div_euclid(SITE) {
            out.extend(site(seed, cx, cz, |x, z| world.column(x, z)));
        }
    }
    out
}

pub fn report(seed: i64) {
    let world = crate::continents::world(seed);
    // The home tile covers the entire 30 km circle, including its home shift and warp.
    let tile = world.tile(0, 0);
    let tile = tile.get().unwrap();
    let mut seen = vec![false; N * N];
    let mut bands = [0; 6];
    let mut highest = None;
    for i in 0..N * N {
        if seen[i] || tile.lake[i] == i16::MIN {
            continue;
        }
        seen[i] = true;
        let mut queue = VecDeque::from([i]);
        let mut high = None;
        while let Some(c) = queue.pop_front() {
            let (x, z) = (c % N, c / N);
            let map = |i| (i as f64 - N as f64 / 2.0) * CELL;
            let (wx, wz) = world.unwarp(map(x), map(z));
            if wx.hypot(wz) <= 30_000.0 {
                let level = i32::from(tile.lake[c]) + 63;
                high = Some(high.map_or(level, |h: i32| h.max(level)));
            }
            for next in [
                x.checked_sub(1).map(|_| c - 1),
                (x + 1 < N).then_some(c + 1),
                z.checked_sub(1).map(|_| c - N),
                (z + 1 < N).then_some(c + N),
            ]
            .into_iter()
            .flatten()
            {
                if !seen[next] && tile.lake[next] != i16::MIN {
                    seen[next] = true;
                    queue.push_back(next);
                }
            }
        }
        if let Some(y) = high {
            let band = [80, 100, 120, 150, 151].iter().filter(|&&edge| y >= edge).count();
            bands[band] += 1;
            highest = Some(highest.map_or(y, |h: i32| h.max(y)));
        }
    }
    let proposed: Vec<_> = sites(seed, &world, -30_000, -30_000, 30_000, 30_000)
        .into_iter()
        .filter(|t| f64::from(t.x).hypot(f64::from(t.z)) <= 30_000.0)
        .collect();
    println!("seed {seed}: <80, 80-99, 100-119, 120-149, 150, >150: {bands:?}; highest {highest:?}");
    println!("{} proposed tarns; first: {:?}", proposed.len(), proposed.first());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tarn_sets_a_level_bed_and_blends_a_dry_rim() {
        let tarn = Tarn { x: -100, z: 100, radius: 40.0, level: 180.0, depth: 10.0 };
        let mut c = Column { ground: 180.0, floor: f32::MAX, water: DRY, bank: DRY, ..Column::default() };
        tarn.apply(-100, 100, &mut c);
        assert_eq!((c.ground, c.bottom, c.water), (170.0, 170.0, 180.0));
        let mut rim = Column { ground: 178.0, floor: f32::MAX, water: DRY, bank: DRY, ..Column::default() };
        tarn.apply(-60, 100, &mut rim);
        assert_eq!((rim.ground, rim.water), (181.0, DRY));
        let mut outside = Column { ground: 178.0, ..rim };
        tarn.apply(-48, 100, &mut outside);
        assert_eq!((outside.ground, outside.water), (178.0, DRY));
    }
}
