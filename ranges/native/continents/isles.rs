//! Tropical islands (the coasts pass): in the warm seas, out on the open water, an island now and then: a single one
//! (a sand rim, a wooded hill or none inside), a small archipelago of islets, or an atoll (a ring of sand about a
//! shallow lagoon, a few islets on the ring). Each stands in its own shallows, a block to a few deep over sand, which
//! fall away to the sea's floor: the turquoise shelf a reef grows on (vanilla's coral, where its warm ocean lies).
//!
//! An island is the column's ground raised (mod.rs `column_map`): the land's biomes, beaches and trees come with it
//! (ecology.rs reads a sea column standing over the water as a shore, a beach, and its higher ground as the warm
//! country's jungle), and the palms (palms.rs) stand on its sand.
use super::{ops, smooth};

/// The islands' cells (map blocks), the share of cells with one, and how far in from a cell's edge its centre lies.
const CELL: f64 = 900.0;
const SHARE: f64 = 0.5;
const MARGIN: f64 = 300.0;
/// The warm seas: the sea-level temperature over which islands begin, and over which they all stand.
pub const WARM: (f64, f64) = (0.15, 0.3);
/// The open sea: the map's height (under the sea) under which they begin, and under which they stand in full.
pub const OPEN: (f64, f64) = (-3.0, -8.0);
/// The shallows about an island: how far out (blocks) they reach at a block or two deep, and how far before the sea's
/// floor.
const SHALLOWS: (f64, f64) = (28.0, 80.0);

#[derive(Clone, Copy)]
struct Islet {
    x: f64,
    z: f64,
    r: f64,
    hill: f64,
}

#[derive(Clone)]
pub struct Isle {
    islets: Vec<Islet>,
    /// An atoll's ring: its radius and half-width about the cell's centre.
    ring: Option<(f64, f64, f64, f64)>,
}

fn unit(seed: u64, i: i64, j: i64, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0x15E5, i as u64, j as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// The island in cell i j, if any, and its kind's name.
pub fn cell(seed: u64, i: i64, j: i64) -> Option<(Isle, &'static str)> {
    if unit(seed, i, j, 0) > SHARE {
        return None;
    }
    let (x0, z0) = (i as f64 * CELL, j as f64 * CELL);
    let cx = x0 + MARGIN + (CELL - 2.0 * MARGIN) * unit(seed, i, j, 1);
    let cz = z0 + MARGIN + (CELL - 2.0 * MARGIN) * unit(seed, i, j, 2);
    let kind = unit(seed, i, j, 3);
    let u = |k: u64| unit(seed, i, j, 10 + k);
    // (each islet over 14 across has one to three lobes off it, so no island is a round blob)
    let lobed = |v: Vec<Islet>| -> Vec<Islet> {
        let mut out = v.clone();
        for (n, s) in v.iter().enumerate().filter(|(_, s)| s.r > 14.0) {
            let w = |k: u64| unit(seed, i, j, 100 + 8 * n as u64 + k);
            for l in 0..1 + (w(0) * 3.0) as u64 {
                let a = std::f64::consts::TAU * w(1 + 2 * l);
                let d = s.r * (0.6 + 0.4 * w(2 + 2 * l));
                out.push(Islet { x: s.x + d * a.cos(), z: s.z + d * a.sin(), r: s.r * (0.5 + 0.4 * w(7)), hill: s.hill * 0.6 });
            }
        }
        out
    };
    Some(if kind < 0.4 {
        // a single island: 25 to 75 across the sand, a hill in it more often than not
        let r = 25.0 + 50.0 * u(0);
        let hill = if u(1) < 0.65 { 3.0 + 13.0 * u(2) * (r / 75.0) } else { 0.0 };
        (Isle { islets: lobed(vec![Islet { x: cx, z: cz, r, hill }]), ring: None }, "island")
    } else if kind < 0.75 {
        // an archipelago: three to six islets within 140 of its centre
        let n = 3 + (u(0) * 4.0) as usize;
        let islets = (0..n)
            .map(|k| {
                let a = std::f64::consts::TAU * u(1 + 4 * k as u64);
                let d = if k == 0 { 0.0 } else { 50.0 + 90.0 * u(2 + 4 * k as u64) };
                let r = 9.0 + 22.0 * u(3 + 4 * k as u64);
                let hill = if u(4 + 4 * k as u64) < 0.4 { 2.0 + 6.0 * (r / 31.0) } else { 0.0 };
                Islet { x: cx + d * a.cos(), z: cz + d * a.sin(), r, hill }
            })
            .collect();
        (Isle { islets: lobed(islets), ring: None }, "archipelago")
    } else {
        // an atoll: a ring 55 to 105 in radius, 5 to 9 half-wide, its motus a little higher here and there
        let radius = 55.0 + 50.0 * u(0);
        let half = 5.0 + 4.0 * u(1);
        let n = 2 + (u(2) * 3.0) as usize;
        let islets = (0..n)
            .map(|k| {
                let a = std::f64::consts::TAU * u(3 + 2 * k as u64);
                Islet { x: cx + radius * a.cos(), z: cz + radius * a.sin(), r: half * (1.6 + 0.8 * u(4 + 2 * k as u64)), hill: 1.5 }
            })
            .collect();
        (Isle { islets, ring: Some((cx, cz, radius, half)) }, "atoll")
    })
}

/// The ground (y) of a land profile at t (0 the middle, 1 the waterline, past 1 out into the shallows, `out` blocks
/// past it): a sand rim a block or so over the water, rising to the hill inside; shallows a block or two deep, then the
/// drop to the sea's floor.
fn profile(t: f64, out: f64, hill: f64) -> f64 {
    if t < 1.0 {
        63.3 + 1.4 * (1.0 - t).min(0.35) / 0.35 + hill * (1.0 - smooth(0.15, 0.8, t))
    } else {
        62.4 - 1.6 * smooth(0.0, SHALLOWS.0, out) - 14.0 * smooth(SHALLOWS.0, SHALLOWS.1, out)
    }
}

/// The islands' ground at map point px pz (y), where it stands over the sea's floor (None far from any).
pub fn ground(seed: u64, px: f64, pz: f64) -> Option<f64> {
    let (i, j) = ((px / CELL).floor() as i64, (pz / CELL).floor() as i64);
    let (isle, _) = cell(seed, i, j)?;
    // (the shoreline wobbles: points and bays a few blocks out and in)
    let wobble = |r: f64| 1.0 + 0.3 * ops::fbm(seed ^ 0x15E6, px, pz, 28.0 + r, 3);
    let mut best = f64::NEG_INFINITY;
    for s in &isle.islets {
        let d = (px - s.x).hypot(pz - s.z);
        if d > s.r * 1.4 + SHALLOWS.1 {
            continue;
        }
        let dw = d / wobble(s.r);
        best = best.max(profile(dw / s.r, (dw - s.r).max(0.0), s.hill));
    }
    if let Some((cx, cz, radius, half)) = isle.ring {
        let d = (px - cx).hypot(pz - cz);
        if d < radius + half * 1.3 + SHALLOWS.1 {
            // (the ring wanders in and out, thickens and thins, and is broken by a pass or two where it thins out)
            let radius = radius * (1.0 + 0.12 * ops::fbm(seed ^ 0x15E8, px, pz, 70.0, 2));
            let half = half * (0.35 + 1.3 * (0.5 + ops::fbm(seed ^ 0x15E9, px, pz, 55.0, 2)).clamp(0.0, 1.0));
            let off = (d - radius) / wobble(half);
            let rim = profile(off.abs() / half, (off.abs() - half).max(0.0), 0.0);
            best = best.max(rim);
            // the lagoon inside: a sandy floor two or three blocks down, never deeper
            if off < 0.0 {
                best = best.max(60.2 + 0.8 * ops::fbm(seed ^ 0x15E7, px, pz, 18.0, 2));
            }
        }
    }
    best.is_finite().then_some(best)
}

/// The islands within `r` blocks (map) of px pz: their centres and kinds, for the places list.
pub fn near(seed: u64, px: f64, pz: f64, r: f64) -> Vec<(f64, f64, &'static str)> {
    let mut v = Vec::new();
    let (i0, i1) = (((px - r) / CELL).floor() as i64, ((px + r) / CELL).floor() as i64);
    let (j0, j1) = (((pz - r) / CELL).floor() as i64, ((pz + r) / CELL).floor() as i64);
    for j in j0..=j1 {
        for i in i0..=i1 {
            if let Some((isle, kind)) = cell(seed, i, j) {
                let (x, z) = isle.ring.map_or((isle.islets[0].x, isle.islets[0].z), |r| (r.0, r.1));
                v.push((x, z, kind));
            }
        }
    }
    v
}
