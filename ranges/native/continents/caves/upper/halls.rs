//! Halls under high relief (docs/caves-upper.md 3.6): where the land about a cell rises and falls by RELIEF or more
//! within 128 blocks, now and then a great chamber deep under it, the bigger the higher the relief. Its floor is flat,
//! strewn with fallen blocks; a passage climbs from it up toward the lower ground (stopping COVER under the surface),
//! so vanilla's caves and the hall meet more often than not.

use super::super::super::{Column, World, ops};
use super::{AIR, COVER, FLOOR_MIN, Mat, Mode, Span, hash, unit};
use super::super::{Kind, Site};
use std::sync::Arc;

pub const CELL: i32 = 128;
/// The relief (blocks, max − min of the ground within 128) a hall needs, and where it is as big as it gets.
pub const RELIEF: (f64, f64) = (80.0, 220.0);
const SHARE: f64 = 0.35;
/// The roof's least depth under the lowest ground over the hall.
const DEPTH: f64 = 30.0;

#[derive(Clone, Copy, Debug)]
pub struct Hall {
    pub x: f64,
    pub z: f64,
    /// Half-lengths along and across (turned by `turn`), and its height.
    pub ra: f64,
    pub rb: f64,
    pub turn: f64,
    pub h: f64,
    pub floor: f64,
    /// The passage out: from the hall's edge, its way (unit x z), length and rise a block.
    pub out: [f64; 2],
    pub out_len: f64,
}

/// The relief about x z: the ground's range over a ring of 128 and its middle.
pub fn relief(world: &Arc<World>, x: i32, z: i32) -> f64 {
    let mut lo = f64::MAX;
    let mut hi = f64::MIN;
    for k in 0..16 {
        let a = k as f64 * std::f64::consts::TAU / 16.0;
        for r in [0.0, 64.0, 128.0] {
            let g = f64::from(world.cached_column(x + (r * a.cos()) as i32, z + (r * a.sin()) as i32).ground);
            lo = lo.min(g);
            hi = hi.max(g);
        }
    }
    hi - lo
}

pub fn hall_in(world: &Arc<World>, i: i32, j: i32) -> Option<Hall> {
    let s = world.seed();
    if unit(s, i.into(), j.into(), 61) > SHARE {
        return None;
    }
    let x = (i * CELL) as f64 + 28.0 + unit(s, i.into(), j.into(), 62) * (CELL - 56) as f64;
    let z = (j * CELL) as f64 + 28.0 + unit(s, i.into(), j.into(), 63) * (CELL - 56) as f64;
    let (bx, bz) = (x as i32, z as i32);
    let c = world.cached_column(bx, bz);
    if c.to_sea < 64.0 || c.ground < 90.0 || c.peak == 2 {
        return None;
    }
    let rel = relief(world, bx, bz);
    if rel < RELIEF.0 {
        return None;
    }
    let size = ((rel - RELIEF.0) / (RELIEF.1 - RELIEF.0)).clamp(0.0, 1.0);
    let ra = 9.0 + 11.0 * size * (0.8 + 0.4 * unit(s, i.into(), j.into(), 64));
    let rb = ra * (0.6 + 0.3 * unit(s, i.into(), j.into(), 65));
    let h = 12.0 + 18.0 * size * (0.7 + 0.3 * unit(s, i.into(), j.into(), 66));
    let turn = unit(s, i.into(), j.into(), 67) * std::f64::consts::PI;
    // the lowest ground over it
    let mut low = f64::from(c.ground);
    for k in 0..8 {
        let a = k as f64 * std::f64::consts::TAU / 8.0;
        let g = world.cached_column(bx + (ra * a.cos()) as i32, bz + (ra * a.sin()) as i32).ground;
        low = low.min(f64::from(g));
    }
    let floor = (low - DEPTH - h - 10.0 * unit(s, i.into(), j.into(), 68)).floor();
    if floor < FLOOR_MIN + 10.0 {
        return None;
    }
    // the passage out, toward the lower ground (the way the ground falls at the middle)
    let (ox, oz) = (f64::from(c.aspect.cos()), f64::from(c.aspect.sin()));
    Some(Hall { x, z, ra, rb, turn, h, floor, out: [ox, oz], out_len: 50.0 })
}

pub struct Near {
    pub halls: Vec<Hall>,
}

pub fn near(world: &Arc<World>, x0: i32, z0: i32) -> Near {
    let reach = 80;
    let (i0, i1) = ((x0 - reach).div_euclid(CELL), (x0 + 16 + reach).div_euclid(CELL));
    let (j0, j1) = ((z0 - reach).div_euclid(CELL), (z0 + 16 + reach).div_euclid(CELL));
    let mut halls = Vec::new();
    for j in j0..=j1 {
        for i in i0..=i1 {
            halls.extend(hall_in(world, i, j));
        }
    }
    Near { halls }
}

pub fn column(world: &Arc<World>, near: &Near, x: i32, z: i32, c: &Column, out: &mut Vec<Span>) {
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    let seed = world.seed();
    for h in &near.halls {
        let (dx, dz) = (fx - h.x, fz - h.z);
        let (ct, st) = (h.turn.cos(), h.turn.sin());
        let (u, v) = (dx * ct + dz * st, -dx * st + dz * ct);
        let wobble = 1.0 + 0.14 * ops::perlin(seed ^ 0x4A11, fx / 9.0, fz / 9.0);
        let d = ((u / h.ra).powi(2) + (v / h.rb).powi(2)).sqrt() / wobble;
        if d < 1.0 {
            // a dome over a flat floor
            let roof = h.floor + h.h * (1.0 - d * d).sqrt();
            out.extend(Span::new(h.floor, roof, Mode::Cut, AIR, Kind::Hall));
            // the breakdown: blocks fallen from the roof, in heaps a few blocks across
            let (bi, bj) = ((fx / 3.0).floor() as i32, (fz / 3.0).floor() as i32);
            let k = hash(seed ^ 0x4A12, bi, 0, bj);
            if d < 0.85 && k < 0.22 {
                let heap = 1.0 + (k / 0.22 * 2.5).floor();
                out.extend(Span::new(h.floor, h.floor + heap, Mode::Fill, Mat::Rubble, Kind::Hall));
            }
        }
        // the passage out, from the middle out past the edge, climbing a block in two
        let (along, across) = (dx * h.out[0] + dz * h.out[1], (-dx * h.out[1] + dz * h.out[0]).abs());
        let start = 0.5 * h.ra.min(h.rb);
        if along > start && along < start + h.out_len && across < 2.2 {
            let floor = h.floor + 0.5 * (along - start);
            let roof = floor + 3.5 - 0.3 * across;
            if roof < f64::from(c.ground) - COVER {
                out.extend(Span::new(floor, roof, Mode::Cut, AIR, Kind::Hall));
            }
        }
    }
}

pub fn sites_near(world: &Arc<World>, x: i32, z: i32, r: i32, out: &mut Vec<Site>) {
    let (i0, i1) = ((x - r).div_euclid(CELL), (x + r).div_euclid(CELL));
    let (j0, j1) = ((z - r).div_euclid(CELL), (z + r).div_euclid(CELL));
    for j in j0..=j1 {
        for i in i0..=i1 {
            if let Some(h) = hall_in(world, i, j) {
                let m = h.ra.max(h.rb);
                out.push(Site {
                    kind: Kind::Hall,
                    min: [(h.x - m) as i32, h.floor as i32, (h.z - m) as i32],
                    max: [(h.x + m) as i32, (h.floor + h.h) as i32 + 1, (h.z + m) as i32],
                });
            }
        }
    }
}
