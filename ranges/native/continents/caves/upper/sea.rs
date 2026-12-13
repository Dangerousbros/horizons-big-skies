//! Sea caves carried on inland (docs/caves-upper.md 3.4). The coast's sea caves (carve.rs: the undercut at a cliffed
//! headland's waterline, 6 to 16 deep) stay as they are; on about a third of them a passage carries on from the
//! cave's back for 20 to 48 blocks, 4 to 7 wide, its floor rising from under the sea to a little beach of sand and
//! gravel at its end, its roof falling from 6–9 to 3. The sea fills it to its level (and stone walls it where it
//! would meet a dry cave), so it is lit from its mouth alone. It stops where the headland would hold less than ROOF
//! blocks over it, and at any stream.

use super::super::super::{Column, DRY, World, ops};
use super::{AIR, Mat, Mode, STONE, Span, WATER, unit};
use super::super::{Kind, Sense, Site};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const CELL: i32 = 64;
const SHARE: f64 = 0.35;
const LENGTH: (f64, f64) = (20.0, 48.0);
/// The least rock over the passage's roof.
const ROOF: f64 = 5.0;
/// The sea's top water block.
const SEA: f64 = 62.0;

#[derive(Clone, Debug)]
pub struct Passage {
    /// Points along it: x, z, floor y, roof y, half-width.
    pub pts: Vec<[f64; 5]>,
    pub min: [f64; 2],
    pub max: [f64; 2],
}

static PASSAGES: Mutex<Option<HashMap<(u64, i32, i32), Option<Arc<Passage>>>>> = Mutex::new(None);

fn sea_cave(c: &Column) -> bool {
    c.hollow[0] < c.hollow[1] && c.hollow[0] < 63.0
}

fn passage_in(world: &Arc<World>, i: i32, j: i32) -> Option<Arc<Passage>> {
    let key = (world.seed(), i, j);
    if let Some(p) = PASSAGES.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(&key).cloned())) {
        return p;
    }
    let made = make(world, i, j).map(Arc::new);
    if let Ok(mut m) = PASSAGES.lock() {
        let m = m.get_or_insert_with(HashMap::new);
        if m.len() > 200_000 {
            m.clear();
        }
        m.insert(key, made.clone());
    }
    made
}

fn make(world: &Arc<World>, i: i32, j: i32) -> Option<Passage> {
    let s = world.seed();
    let (x0, z0) = (i * CELL, j * CELL);
    if world.cached_column(x0 + CELL / 2, z0 + CELL / 2).to_sea > 60.0 || unit(s, i.into(), j.into(), 71) > SHARE {
        return None;
    }
    // the cave's back: its column furthest from the sea in the cell
    let mut back: Option<(f32, i32, i32)> = None;
    for dz in (0..CELL).step_by(3) {
        for dx in (0..CELL).step_by(3) {
            let c = world.cached_column(x0 + dx, z0 + dz);
            if sea_cave(&c) && back.is_none_or(|b| c.to_sea > b.0) {
                back = Some((c.to_sea, x0 + dx, z0 + dz));
            }
        }
    }
    let (_, bx, bz) = back?;
    let length = LENGTH.0 + (LENGTH.1 - LENGTH.0) * unit(s, i.into(), j.into(), 72);
    let width = 2.0 + 1.5 * unit(s, i.into(), j.into(), 73);
    let (mut x, mut z) = (f64::from(bx) + 0.5, f64::from(bz) + 0.5);
    let mut pts = Vec::new();
    let mut travelled = 0.0;
    while travelled <= length {
        // inland: up the distance to the sea, with a little wander
        let sea = |dx: f64, dz: f64| f64::from(world.cached_column((x + dx) as i32, (z + dz) as i32).to_sea);
        let (gx, gz) = (sea(3.0, 0.0) - sea(-3.0, 0.0), sea(0.0, 3.0) - sea(0.0, -3.0));
        let l = gx.hypot(gz);
        if l < 1e-3 {
            break;
        }
        let w = 0.4 * ops::perlin(s ^ 0x5EA1, travelled / 12.0, f64::from(i * 31 + j));
        let (dx, dz) = (gx / l - w * gz / l, gz / l + w * gx / l);
        let t = travelled / length;
        let floor = 58.0 + 5.5 * t;
        let roof = floor + 9.0 - 6.0 * t;
        let c = world.cached_column(x as i32, z as i32);
        if (c.water > DRY && c.water > c.bottom) || f64::from(c.ground) - roof < ROOF {
            break;
        }
        pts.push([x, z, floor, roof, width * (1.0 - 0.3 * t)]);
        let n = dx.hypot(dz);
        x += 1.5 * dx / n;
        z += 1.5 * dz / n;
        travelled += 1.5;
    }
    if pts.len() < 8 {
        return None;
    }
    let pad = width + 3.0;
    let min = [pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min) - pad, pts.iter().map(|p| p[1]).fold(f64::MAX, f64::min) - pad];
    let max = [pts.iter().map(|p| p[0]).fold(f64::MIN, f64::max) + pad, pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max) + pad];
    Some(Passage { pts, min, max })
}

pub struct Near {
    pub passages: Vec<Arc<Passage>>,
}

pub fn near(world: &Arc<World>, x0: i32, z0: i32) -> Near {
    let mut passages = Vec::new();
    if world.cached_column(x0 + 8, z0 + 8).to_sea > 120.0 {
        return Near { passages };
    }
    let reach = 56;
    let (i0, i1) = ((x0 - reach).div_euclid(CELL), (x0 + 16 + reach).div_euclid(CELL));
    let (j0, j1) = ((z0 - reach).div_euclid(CELL), (z0 + 16 + reach).div_euclid(CELL));
    for j in j0..=j1 {
        for i in i0..=i1 {
            if let Some(p) = passage_in(world, i, j)
                && p.max[0] >= f64::from(x0)
                && p.min[0] <= f64::from(x0 + 16)
                && p.max[1] >= f64::from(z0)
                && p.min[1] <= f64::from(z0 + 16)
            {
                passages.push(p);
            }
        }
    }
    Near { passages }
}

pub fn column(_world: &Arc<World>, near: &Near, x: i32, z: i32, _c: &Column, out: &mut Vec<Span>) {
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    for p in &near.passages {
        if fx < p.min[0] || fx > p.max[0] || fz < p.min[1] || fz > p.max[1] {
            continue;
        }
        // the nearest point along it
        let mut best = (f64::MAX, [0.0; 5], 0.0);
        for (k, w) in p.pts.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let (vx, vz) = (b[0] - a[0], b[1] - a[1]);
            let u = (((fx - a[0]) * vx + (fz - a[1]) * vz) / (vx * vx + vz * vz).max(1e-9)).clamp(0.0, 1.0);
            let d = (fx - a[0] - u * vx).hypot(fz - a[1] - u * vz);
            if d < best.0 {
                let mut q = [0.0; 5];
                for n in 0..5 {
                    q[n] = a[n] + u * (b[n] - a[n]);
                }
                best = (d, q, (k as f64 + u) / (p.pts.len() - 1) as f64);
            }
        }
        let (d, q, t) = best;
        let [_, _, floor, roof, half] = q;
        if d < half {
            let k = (1.0 - (d / half).powi(2)).sqrt();
            let top = floor + (roof - floor) * (0.4 + 0.6 * k);
            out.extend(Span::new(floor, top, Mode::Cut, AIR, Kind::Sea));
            // the sea in it, to its level
            out.extend(Span::new(floor, top.min(SEA + 1.0), Mode::Fill, WATER, Kind::Sea));
            // its floor: sand and gravel at the back, a beach over the water
            let bed = if t > 0.6 { if (fx + fz) as i32 % 3 == 0 { "minecraft:gravel" } else { "minecraft:sand" } } else { "minecraft:gravel" };
            out.extend(Span::new(floor - 1.0, floor, Mode::Line, Mat::Block(bed), Kind::Sea));
            // under the sea's level, no dry cave beneath its floor
            if floor < SEA + 1.0 {
                out.extend(Span::new(floor - 3.0, floor, Mode::Seal, STONE, Kind::Sea));
            }
        } else if d < half + 1.5 && floor < SEA + 1.0 {
            // walled where the sea in it would meet a dry cave
            out.extend(Span::new(floor - 1.0, SEA + 1.0, Mode::Seal, STONE, Kind::Sea));
        }
    }
}

pub fn sites_near(world: &Arc<World>, x: i32, z: i32, r: i32, out: &mut Vec<Site>) {
    let (i0, i1) = ((x - r - 56).div_euclid(CELL), (x + r + 56).div_euclid(CELL));
    let (j0, j1) = ((z - r - 56).div_euclid(CELL), (z + r + 56).div_euclid(CELL));
    for j in j0..=j1 {
        for i in i0..=i1 {
            if let Some(p) = passage_in(world, i, j)
                && p.max[0] >= f64::from(x - r)
                && p.min[0] <= f64::from(x + r)
                && p.max[1] >= f64::from(z - r)
                && p.min[1] <= f64::from(z + r)
            {
                out.push(Site { kind: Kind::Sea, min: [p.min[0] as i32, 57, p.min[1] as i32], max: [p.max[0] as i32, 68, p.max[1] as i32] });
            }
        }
    }
}

/// The sea passages within r blocks of x z: their points (x, z, floor y, roof y, half-width), from the sea inward.
pub fn passages_near(world: &Arc<World>, x: i32, z: i32, r: i32) -> Vec<Vec<[f64; 5]>> {
    let (i0, i1) = ((x - r).div_euclid(CELL), (x + r).div_euclid(CELL));
    let (j0, j1) = ((z - r).div_euclid(CELL), (z + r).div_euclid(CELL));
    (j0..=j1).flat_map(|j| (i0..=i1).map(move |i| (i, j))).filter_map(|(i, j)| passage_in(world, i, j)).map(|p| p.pts.clone()).collect()
}

pub fn sense(world: &Arc<World>, x: i32, z: i32, r: i32, sense: &mut Sense) {
    let mut sites = Vec::new();
    if world.cached_column(x, z).to_sea > 200.0 {
        return;
    }
    sites_near(world, x, z, r, &mut sites);
    for s in sites {
        let (cx, cz) = ((s.min[0] + s.max[0]) as f32 / 2.0, (s.min[2] + s.max[2]) as f32 / 2.0);
        sense.lakes.push(([cx, SEA as f32 + 1.0, cz], ((s.max[0] - s.min[0]) / 2) as f32));
    }
}
