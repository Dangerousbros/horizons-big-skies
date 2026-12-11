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
/// (After playtest 37, "a bit restrained": from 900 and a half, about twice the islands now.)
const CELL: f64 = 800.0;
const SHARE: f64 = 0.75;
const MARGIN: f64 = 320.0;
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
    ring: Option<(f64, f64, f64, f64, [f64; 2])>,
    /// Its middle (map).
    centre: (f64, f64),
    /// A mushroom island's (`mushroom_cell`).
    pub mushroom: bool,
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
    Some(if kind < 0.14 {
        // a high island: 90 to 120 across its sand from the middle, a tall wooded hill (the warm country's jungle)
        // inside, and its lobes
        let r = 90.0 + 30.0 * u(0);
        let hill = 16.0 + 14.0 * u(2);
        (Isle { islets: lobed(vec![Islet { x: cx, z: cz, r, hill }]), ring: None, centre: (cx, cz), mushroom: false }, "high island")
    } else if kind < 0.42 {
        // a single island: 25 to 75 across the sand, a hill in it more often than not
        let r = 25.0 + 50.0 * u(0);
        // (higher ground inside, more for a bigger one: never a flat of sand)
        let hill = 2.5 + (3.0 + 11.0 * u(2)) * (r / 75.0) * if u(1) < 0.65 { 1.0 } else { 0.4 };
        (Isle { islets: lobed(vec![Islet { x: cx, z: cz, r, hill }]), ring: None, centre: (cx, cz), mushroom: false }, "island")
    } else if kind < 0.76 {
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
        (Isle { islets: lobed(islets), ring: None, centre: (cx, cz), mushroom: false }, "archipelago")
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
        // (its passes: one, or two apart)
        let g0 = std::f64::consts::TAU * u(9);
        let g1 = if u(8) < 0.5 { g0 + 2.0 + 2.0 * u(7) } else { g0 };
        (Isle { islets, ring: Some((cx, cz, radius, half, [g0, g1])), centre: (cx, cz), mushroom: false }, "atoll")
    })
}

/// Mushroom islands (after playtest 40: Ranges' islands and coasts had left vanilla's none): cells this size (map
/// blocks), the share of them with one, how far in from the cell's edge its middle lies; it stands only far out on
/// the deep open sea (`deep_sea`), temperate to warm.
const MUSHROOM: (f64, f64, f64) = (2000.0, 0.8, 600.0);

/// The mushroom island in mushroom cell i j, if any: an island 55 to 100 from its middle to its rim, lobed, a low
/// rolling hill on it (vanilla's are 20 000 to 90 000 m2).
pub fn mushroom_cell(seed: u64, i: i64, j: i64) -> Option<Isle> {
    let u = |k: u64| unit(seed ^ 0x3D5A, i, j, k);
    if u(0) > MUSHROOM.1 {
        return None;
    }
    let (x0, z0) = (i as f64 * MUSHROOM.0, j as f64 * MUSHROOM.0);
    let cx = x0 + MUSHROOM.2 + (MUSHROOM.0 - 2.0 * MUSHROOM.2) * u(1);
    let cz = z0 + MUSHROOM.2 + (MUSHROOM.0 - 2.0 * MUSHROOM.2) * u(2);
    let r = 55.0 + 45.0 * u(3);
    let mut islets = vec![Islet { x: cx, z: cz, r, hill: 5.0 + 9.0 * u(4) }];
    for l in 0..2 + (u(5) * 2.0) as u64 {
        let a = std::f64::consts::TAU * u(6 + 2 * l);
        let d = r * (0.55 + 0.35 * u(7 + 2 * l));
        islets.push(Islet { x: cx + d * a.cos(), z: cz + d * a.sin(), r: r * (0.45 + 0.3 * u(20 + l)), hill: 3.0 + 4.0 * u(30 + l) });
    }
    Some(Isle { islets, ring: None, centre: (cx, cz), mushroom: true })
}

/// The mushroom islands within `r` blocks (map) of px pz whose middle `deep_sea` takes: their centres.
pub fn mushrooms_near(seed: u64, px: f64, pz: f64, r: f64, deep_sea: &dyn Fn(f64, f64) -> bool) -> Vec<(f64, f64)> {
    let m = MUSHROOM.0;
    let mut out = Vec::new();
    for j in ((pz - r) / m).floor() as i64..=((pz + r) / m).floor() as i64 {
        for i in ((px - r) / m).floor() as i64..=((px + r) / m).floor() as i64 {
            if let Some(isle) = mushroom_cell(seed, i, j)
                && deep_sea(isle.centre.0, isle.centre.1)
            {
                out.push(isle.centre);
            }
        }
    }
    out
}

/// The ground (y) of a land profile `din` blocks in from its waterline (or `out` blocks out past it, din 0): a sand
/// rim flush with the water at the line, a block over it by 6 in, flat (two steps, no contour rings on the sand);
/// behind it the hill rising smoothly on the grass, in full `top` blocks in; shallows a block or two deep, then the
/// drop to the sea's floor.
fn profile(din: f64, out: f64, top: f64, hill: f64) -> f64 {
    if din > 0.0 {
        62.0 + 1.6 * smooth(0.0, 6.0, din) + hill * smooth(8.0, top.max(14.0), din)
    } else {
        // (wet from the waterline out: no dry speck flush with the water in the shallows; a block deep a few blocks
        // out, then two, each level flat over a block's middle, not hovering about a block's edge, where the floor
        // had dithered between one deep and two in specks)
        61.5 - smooth(4.0, 9.0, out) - 14.5 * smooth(SHALLOWS.0, SHALLOWS.1, out)
    }
}

/// The islands' ground at map point px pz (y), where it stands over the sea's floor (None far from any), and how far in
/// from its waterline it lies (blocks; 0 off the land).
/// (After playtest 37: the cell and its neighbours, since a high island's lobes and shallows reach past its cell's
/// edge; read from its own cell alone, one had ended in a straight cut there.)
/// `suits`: whether an island may stand with its middle at a map point (the warm open sea: it stands whole or not at
/// all, since blended in part at the warm sea's edges its ground had stood between its own and the sea floor's).
/// `deep_sea`: whether a mushroom island may stand with its middle there. The third value: a mushroom island's land.
pub fn ground(
    seed: u64,
    px: f64,
    pz: f64,
    suits: &dyn Fn(f64, f64) -> bool,
    deep_sea: &dyn Fn(f64, f64) -> bool,
) -> Option<(f64, f64, bool)> {
    // a mushroom island first (alone out on the deep sea: no warm island reaches it)
    let (mi, mj) = ((px / MUSHROOM.0).floor() as i64, (pz / MUSHROOM.0).floor() as i64);
    if let Some(isle) = mushroom_cell(seed, mi, mj)
        && (px - isle.centre.0).hypot(pz - isle.centre.1) < 340.0
        && deep_sea(isle.centre.0, isle.centre.1)
        && let Some((g, inland)) = isle_ground(seed, &isle, px, pz)
    {
        return Some((g, inland, true));
    }
    let (i, j) = ((px / CELL).floor() as i64, (pz / CELL).floor() as i64);
    let (fx, fz) = (px / CELL - i as f64, pz / CELL - j as f64);
    // (a neighbour only where the point lies within its reach of the shared edge: 460 blocks)
    let near = 460.0 / CELL;
    let mut out: Option<(f64, f64)> = None;
    for dj in -1..=1i64 {
        for di in -1..=1i64 {
            let close = |f: f64, d: i64| d == 0 || (d < 0 && f < near) || (d > 0 && 1.0 - f < near);
            if !close(fx, di) || !close(fz, dj) {
                continue;
            }
            let Some((isle, _)) = cell(seed, i + di, j + dj) else { continue };
            if !suits(isle.centre.0, isle.centre.1) {
                continue;
            }
            if let Some((g, inland)) = isle_ground(seed, &isle, px, pz) {
                out = Some(out.map_or((g, inland), |(b, k)| (b.max(g), k.max(inland))));
            }
        }
    }
    out.map(|(g, k)| (g, k, false))
}

fn isle_ground(seed: u64, isle: &Isle, px: f64, pz: f64) -> Option<(f64, f64)> {
    // (the shoreline wobbles: points and bays a few blocks out and in)
    let wobble = |r: f64| 1.0 + 0.3 * ops::fbm(seed ^ 0x15E6, px, pz, 28.0 + r, 3);
    let mut best = f64::NEG_INFINITY;
    let mut inland: f64 = 0.0;
    for s in &isle.islets {
        let d = (px - s.x).hypot(pz - s.z);
        if d > s.r * 1.4 + SHALLOWS.1 {
            continue;
        }
        let dw = d / wobble(s.r);
        best = best.max(profile(s.r - dw, (dw - s.r).max(0.0), 0.8 * s.r, s.hill));
        inland = inland.max(s.r - dw);
    }
    if let Some((cx, cz, radius, half, gaps)) = isle.ring {
        let d = (px - cx).hypot(pz - cz);
        if d < radius + half * 1.3 + SHALLOWS.1 {
            // (the ring wanders in and out, thickens and thins, and is broken by a pass or two where it thins out)
            let radius = radius * (1.0 + 0.12 * ops::fbm(seed ^ 0x15E8, px, pz, 70.0, 2));
            let half = half * (0.35 + 1.3 * (0.5 + ops::fbm(seed ^ 0x15E9, px, pz, 55.0, 2)).clamp(0.0, 1.0));
            let off = (d - radius) / wobble(half);
            // (a pass or two through the ring, out from the lagoon to the sea: the reef's gaps)
            let ang = (pz - cz).atan2(px - cx);
            let pass = gaps.iter().any(|&g| {
                let da = (ang - g + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
                (da * radius).abs() < 5.0
            });
            let rim = if pass { 58.5 } else { profile(half - off.abs(), (off.abs() - half).max(0.0), half, 0.0) };
            best = best.max(rim);
            if !pass {
                inland = inland.max(half - off.abs());
            }
            // the lagoon inside: a level sandy floor two blocks down (it had dipped in blotches, deep blue pits in it)
            if off < 0.0 {
                best = best.max(60.5 + 0.3 * ops::fbm(seed ^ 0x15E7, px, pz, 40.0, 2));
            }
        }
    }
    best.is_finite().then_some((best, inland.max(0.0)))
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
