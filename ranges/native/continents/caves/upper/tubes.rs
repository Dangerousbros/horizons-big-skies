//! Lava tubes (docs/caves-upper.md 3.2): from each volcano, two to four tubes down its flanks, following the fall of
//! the ground with a gentle meander, out past its foot. A tube keeps its roof ROOF blocks under the ground; its
//! floor is flat, its walls lined with basalt and blackstone, magma blocks in its floor. A small lava pool sunk in the
//! floor at its upper end (restrained, as at the craters), and one to three skylights where its roof fell in, a rubble
//! cone under each.

use super::super::super::{DRY, World, peaks};
use super::{AIR, FLOOR_MIN, LAVA, Mat, Mode, OVERCUT, Span, unit};
use super::super::{Kind, Sense, Site};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The tubes' paths: step (blocks).
const STEP: f64 = 3.0;
/// The roof's depth under the ground (blocks): from, to.
const ROOF: (f64, f64) = (6.0, 9.0);
/// A skylight's drop onto its rubble cone (blocks), at the least.
const DROP: f64 = 5.0;
/// The room over a rubble cone's top, under the tube's roof (blocks).
const HEADROOM: f64 = 2.5;

#[derive(Clone, Debug)]
pub struct Tube {
    /// Points along the axis: x, z, the axis' y.
    pub pts: Vec<[f64; 3]>,
    /// Half-width and half-height.
    pub a: f64,
    pub b: f64,
    /// Skylights: the index of the point each is over, and its radius.
    pub skylights: Vec<(usize, f64)>,
    pub min: [f64; 2],
    pub max: [f64; 2],
}

static TUBES: Mutex<Option<HashMap<(u64, i64, i64), Arc<Vec<Tube>>>>> = Mutex::new(None);

/// The volcanoes (world middle x z, cone radius) whose tubes could reach x z.
fn volcanoes(world: &Arc<World>, x: i32, z: i32) -> Vec<(f64, f64, peaks::Peak)> {
    let (px, pz) = world.map_point(x, z);
    // (its own cell's only: a volcano's tubes end at its cell's edge, and choosing far cells' sites builds far tiles)
    peaks::volcanoes_in_cell(world, px, pz)
        .into_iter()
        .map(|p| {
            let (wx, wz) = world.unwarp(p.x, p.z);
            (wx, wz, p)
        })
        .filter(|(wx, wz, p)| (wx - f64::from(x)).hypot(wz - f64::from(z)) <= 1.7 * p.reach + 40.0)
        .collect()
}

/// A volcano's tubes, made once.
fn tubes_of(world: &Arc<World>, wx: f64, wz: f64, p: &peaks::Peak) -> Arc<Vec<Tube>> {
    let key = (world.seed(), wx.round() as i64, wz.round() as i64);
    if let Some(t) = TUBES.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(&key).cloned())) {
        return t;
    }
    let made = Arc::new(make(world, wx, wz, p));
    if let Ok(mut m) = TUBES.lock() {
        m.get_or_insert_with(HashMap::new).insert(key, made.clone());
    }
    made
}

fn make(world: &Arc<World>, wx: f64, wz: f64, p: &peaks::Peak) -> Vec<Tube> {
    let s = world.seed();
    let (ki, kj) = (wx.round() as i64, wz.round() as i64);
    let n = 2 + (unit(s, ki, kj, 31) * 3.0) as usize;
    let turn = unit(s, ki, kj, 32) * std::f64::consts::TAU;
    let radius = p.reach;
    let mut out = Vec::new();
    for k in 0..n {
        let salt = 40 + 10 * k as u64;
        let angle = turn + std::f64::consts::TAU * (k as f64 + 0.3 * unit(s, ki, kj, salt)) / n as f64;
        let (mut dx, mut dz) = (angle.cos(), angle.sin());
        // from outside the crater down past the foot: inland from 0.45 of the cone's reach; on an island, whose dry
        // land is a ring from the crater (about 0.13 of the reach) to the shore (about 0.45), just past the crater
        let island = p.kind == peaks::Kind::Island;
        let r0 = if island { p.crater * 1.5 + 8.0 } else { (0.45 * radius).max(p.crater * 1.8 + 8.0) };
        let length = (1.2 + 0.4 * unit(s, ki, kj, salt + 1)) * radius;
        let (mut x, mut z) = (wx + dx * r0, wz + dz * r0);
        // (an island's cone is steeper than the tube may fall: it starts deeper, and falls faster)
        let (roof0, fall) = if island { (ROOF.1, 4.0) } else { (ROOF.0, 3.0) };
        let roof = roof0 + (ROOF.1 - ROOF.0) * unit(s, ki, kj, salt + 2);
        let a = 2.5 + 2.0 * unit(s, ki, kj, salt + 3);
        let b = 2.0 + 1.0 * unit(s, ki, kj, salt + 4);
        let mut pts: Vec<[f64; 3]> = Vec::new();
        let mut travelled = 0.0;
        while travelled < length - r0 {
            let (ix, iz) = (x.floor() as i32, z.floor() as i32);
            // (out of the volcano's own cell, the tube ends: chunks there never look for it)
            let (mx, mz) = world.map_point(ix, iz);
            if !peaks::volcanoes_in_cell(world, mx, mz).iter().any(|q| q.x == p.x && q.z == p.z) {
                break;
            }
            let c = world.cached_column(ix, iz);
            // (an island's tube runs on to just short of its shore, inland ones stop short of the sea)
            let (sea, low) = if island { (6.0, 64.0) } else { (14.0, 66.0) };
            if c.to_sea < sea || c.water > DRY || c.to_water < 6.0 || f64::from(c.ground) < low {
                break;
            }
            // under a crater (another's, or its own if the path bends back), no tube
            if c.peak == 2 && c.volcano.t < 0.2 {
                break;
            }
            // (the lowest ground over the tube's width, a flank falls across it too)
            let w = a * 1.15 + 1.0;
            let low = [(w, 0.0), (-w, 0.0), (0.0, w), (0.0, -w), (0.7 * w, 0.7 * w), (-0.7 * w, 0.7 * w), (0.7 * w, -0.7 * w), (-0.7 * w, -0.7 * w)]
                .iter()
                .map(|&(ox, oz)| world.cached_column((x + ox).floor() as i32, (z + oz).floor() as i32).ground)
                .fold(c.ground, f32::min);
            let ground = f64::from(low).floor();
            let axis = ground - roof - b;
            let y = match pts.last() {
                // never rising along the tube, and falling at most `fall` blocks a step (a lava fall)
                Some(l) => axis.min(l[2]).max(l[2] - fall),
                None => axis,
            };
            // (where the flank falls faster than that, the roof would thin: the tube ends there)
            if y + b > ground - ROOF.0 {
                break;
            }
            if y - 0.55 * b < FLOOR_MIN {
                break;
            }
            pts.push([x, z, y]);
            // on down the fall of the ground, held toward the way out, with a meander
            let (fx, fz) = (f64::from(c.aspect.cos()), f64::from(c.aspect.sin()));
            let (ox, oz) = ((x - wx) / (x - wx).hypot(z - wz), (z - wz) / (x - wx).hypot(z - wz));
            let wander = 0.35 * super::super::super::ops::perlin(s ^ (0x7B0E + k as u64), travelled / 40.0, ki as f64);
            let (mut nx, mut nz) = (0.5 * ox + 0.35 * fx + 0.6 * dx, 0.5 * oz + 0.35 * fz + 0.6 * dz);
            let (px, pz) = (-nz, nx);
            nx += wander * px;
            nz += wander * pz;
            let l = nx.hypot(nz).max(1e-6);
            (dx, dz) = (nx / l, nz / l);
            x += dx * STEP;
            z += dz * STEP;
            travelled += STEP;
        }
        if pts.len() < if island { 6 } else { 8 } {
            continue;
        }
        // skylights: one to three, on the middle of the run, where the roof is thinnest
        let count = 1 + (unit(s, ki, kj, salt + 5) * 3.0) as usize;
        let (from, to) = (pts.len() * 3 / 10, pts.len() * 85 / 100);
        let mut skylights = Vec::new();
        for m in 0..count {
            let i = from + ((to - from) as f64 * (m as f64 + 0.2 + 0.6 * unit(s, ki, kj, salt + 6 + m as u64)) / count as f64) as usize;
            skylights.push((i.min(pts.len() - 1), 1.8 + 0.8 * unit(s, ki, kj, salt + 9 + m as u64)));
        }
        let pad = a + 4.0;
        let min = [pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min) - pad, pts.iter().map(|p| p[1]).fold(f64::MAX, f64::min) - pad];
        let max = [pts.iter().map(|p| p[0]).fold(f64::MIN, f64::max) + pad, pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max) + pad];
        out.push(Tube { pts, a, b, skylights, min, max });
    }
    out
}

pub struct Near {
    pub tubes: Vec<Tube>,
}

/// The tubes that reach into the chunk at x0 z0.
pub fn near(world: &Arc<World>, x0: i32, z0: i32) -> Near {
    let mut tubes = Vec::new();
    for (wx, wz, p) in volcanoes(world, x0 + 8, z0 + 8) {
        for t in tubes_of(world, wx, wz, &p).iter() {
            if t.max[0] >= f64::from(x0) && t.min[0] <= f64::from(x0 + 16) && t.max[1] >= f64::from(z0) && t.min[1] <= f64::from(z0 + 16) {
                tubes.push(t.clone());
            }
        }
    }
    Near { tubes }
}

/// The nearest point of a tube's axis to x z: horizontal distance, the axis' y there, and the index along it.
fn nearest(t: &Tube, x: f64, z: f64) -> (f64, f64, f64) {
    let mut best = (f64::MAX, 0.0, 0.0);
    for (i, w) in t.pts.windows(2).enumerate() {
        let (ax, az, bx, bz) = (w[0][0], w[0][1], w[1][0], w[1][1]);
        let (vx, vz) = (bx - ax, bz - az);
        let len2 = (vx * vx + vz * vz).max(1e-9);
        let u = (((x - ax) * vx + (z - az) * vz) / len2).clamp(0.0, 1.0);
        let d = (x - ax - u * vx).hypot(z - az - u * vz);
        if d < best.0 {
            best = (d, w[0][2] + u * (w[1][2] - w[0][2]), i as f64 + u);
        }
    }
    best
}

/// How far column x z lies outside the nearest tube's wall (blocks past its half-width), and that tube's axis
/// height and half-height there: for the palette's fade into vanilla's caves (blend.rs).
pub fn beyond(near: &Near, x: i32, z: i32) -> Option<(f64, f64, f64)> {
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    near.tubes
        .iter()
        .filter(|t| fx >= t.min[0] - 16.0 && fx <= t.max[0] + 16.0 && fz >= t.min[1] - 16.0 && fz <= t.max[1] + 16.0)
        .map(|t| {
            let (h, yc, _) = nearest(t, fx, fz);
            (h - t.a, yc, t.b)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The tubes' spans in column x z.
pub fn column(world: &Arc<World>, near: &Near, x: i32, z: i32, c: &super::super::super::Column, out: &mut Vec<Span>) {
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    let ground = f64::from(c.ground);
    for t in &near.tubes {
        if fx < t.min[0] || fx > t.max[0] || fz < t.min[1] || fz > t.max[1] {
            continue;
        }
        let (h, yc, along) = nearest(t, fx, fz);
        // the section: a flattened ellipse, its floor flat
        let a = t.a * (1.0 + 0.12 * super::super::super::ops::perlin(world.seed() ^ 0x7B10, along / 5.0, 0.5));
        if h < a + 1.2 {
            let k = (1.0 - (h / a).powi(2)).max(0.0);
            let chord = t.b * k.sqrt();
            let floor = yc - chord.min(0.55 * t.b);
            let roof = yc + chord;
            let pool = along < 2.0 && h < a - 1.2;
            if h < a {
                out.extend(Span::new(floor - if pool { 1.0 } else { 0.0 }, roof, Mode::Cut, AIR, Kind::Tube));
                if pool {
                    out.extend(Span::new(floor - 1.0, floor, Mode::Fill, LAVA, Kind::Tube));
                    out.extend(Span::new(floor - 2.0, floor - 1.0, Mode::Line, Mat::TubeFloor, Kind::Tube));
                } else {
                    out.extend(Span::new(floor - 1.0, floor, Mode::Line, Mat::TubeFloor, Kind::Tube));
                }
            }
            // the lining: the whole height of the section and a block about it
            let (lo, hi) = (yc - 0.55 * t.b - 1.0, yc + t.b + 1.0);
            out.extend(Span::new(lo, hi, Mode::Line, Mat::TubeWall, Kind::Tube));
        }
        // the skylights: the roof fallen in to the sky, a rubble cone under
        for &(i, r) in &t.skylights {
            let p = t.pts[i];
            let d = (fx - p[0]).hypot(fz - p[1]);
            let rr = r * (1.0 + 0.25 * super::super::super::ops::perlin(world.seed() ^ 0x7B11, fx / 2.5, fz / 2.5));
            let floor = p[2] - 0.55 * t.b;
            if d < rr {
                out.extend(Span::new(p[2], ground + OVERCUT, Mode::Cut, AIR, Kind::Tube));
            }
            // (its top under the tube's roof, with room to walk off it along the tube: the skylight a way in)
            let cone = ((ground - DROP).min(p[2] + t.b - HEADROOM) - floor) - 1.3 * d;
            if cone > 0.0 && h < t.a {
                out.extend(Span::new(floor, floor + cone, Mode::Fill, Mat::TubeRubble, Kind::Tube));
            }
        }
    }
}

pub fn sites_near(world: &Arc<World>, x: i32, z: i32, r: i32, out: &mut Vec<Site>) {
    for (wx, wz, p) in volcanoes(world, x, z) {
        for t in tubes_of(world, wx, wz, &p).iter() {
            if t.max[0] >= f64::from(x - r) && t.min[0] <= f64::from(x + r) && t.max[1] >= f64::from(z - r) && t.min[1] <= f64::from(z + r) {
                let lo = t.pts.iter().map(|p| p[2]).fold(f64::MAX, f64::min) - t.b;
                let hi = t.pts.iter().map(|p| p[2]).fold(f64::MIN, f64::max) + t.b + 1.0;
                out.push(Site { kind: Kind::Tube, min: [t.min[0] as i32, lo as i32, t.min[1] as i32], max: [t.max[0] as i32, hi as i32, t.max[1] as i32] });
            }
        }
    }
}

pub fn sense(world: &Arc<World>, x: i32, z: i32, r: i32, sense: &mut Sense) {
    for (wx, wz, p) in volcanoes(world, x, z) {
        for t in tubes_of(world, wx, wz, &p).iter() {
            for &(i, rad) in &t.skylights {
                let q = t.pts[i];
                if (q[0] - f64::from(x)).hypot(q[1] - f64::from(z)) <= f64::from(r) {
                    let g = world.cached_column(q[0] as i32, q[1] as i32).ground;
                    sense.openings.push(([q[0] as f32, g, q[1] as f32], (2.0 * rad) as f32, [0.0, 1.0, 0.0]));
                }
            }
        }
    }
}

/// Every tube about x z within r (for the preview's tour and the tests).
pub fn tubes_near(world: &Arc<World>, x: i32, z: i32) -> Vec<Tube> {
    volcanoes(world, x, z).iter().flat_map(|(wx, wz, p)| tubes_of(world, *wx, *wz, p).iter().cloned().collect::<Vec<_>>()).collect()
}
