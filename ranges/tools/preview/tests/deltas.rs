//! River deltas on seed 20261112 (its playtest deltas near x 4449 z 33500 and x -94511 z -73995): each
//! distributary heads steadily out to sea and ends in it, each fan is within its size limits, and few of the
//! fan's columns are ponds cut off from the sea and the channels.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{
    DRY, delta,
    tile::{SIZE, Tile},
};
use std::collections::VecDeque;

const SEED: i64 = 20261112;

/// The fan of a delta at a world column (tile 0 0), with the column.
fn fan(world: &continents::World, t: &Tile, x: i32, z: i32) -> (f64, continents::Column) {
    let (px, pz) = world.map_point(x, z);
    assert!(px.abs() < SIZE / 2.0 && pz.abs() < SIZE / 2.0);
    let mask = delta::fan_at(t, SEED as u64, px, pz, [px, pz]).map_or(0.0, |f| f.mask);
    (mask, world.column(x, z))
}

/// How far a delta's fan reaches from its apex (blocks of the map), on a 10-block grid.
fn radius(t: &Tile, d: &delta::Delta) -> f64 {
    let apex = [f64::from(d.apex[0]), f64::from(d.apex[1])];
    let mut most: f64 = 0.0;
    let mut z = f64::from(d.lo[1]);
    while z <= f64::from(d.hi[1]) {
        let mut x = f64::from(d.lo[0]);
        while x <= f64::from(d.hi[0]) {
            if delta::fan_at(t, SEED as u64, x, z, [x, z]).is_some_and(|f| f.mask > 0.05) {
                most = most.max((x - apex[0]).hypot(z - apex[1]));
            }
            x += 10.0;
        }
        z += 10.0;
    }
    most
}

#[test]
fn playtest_deltas_are_found_and_in_size() {
    let world = continents::world(SEED);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    for (x, z) in [(4449, 33500), (-94511, -73995)] {
        let near = t.deltas.iter().find(|d| {
            let (wx, wz) = world.unwarp(f64::from(d.apex[0]), f64::from(d.apex[1]));
            (wx - f64::from(x)).hypot(wz - f64::from(z)) < 1500.0
        });
        let d = near.unwrap_or_else(|| panic!("no delta near the playtest's at {x} {z}"));
        let reach = f64::from(d.reach);
        assert!((delta::REACH_MIN..=delta::REACH_MAX).contains(&reach), "reach {reach}");
        // the fan: its reach inland, its distributaries' run out to open water, and its edge beyond them
        let r = radius(t, d);
        println!("delta near {x} {z}: reach {reach:.0}, fan radius {r:.0}, {} distributaries", d.links[1] - d.links[0]);
        assert!(r <= 2.5 * reach + 150.0, "fan radius {r:.0} for reach {reach:.0}");
        assert!(d.links[1] > d.links[0], "no distributaries");
    }
}

#[test]
fn distributaries_head_seaward_to_the_sea() {
    let world = continents::world(SEED);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let mut checked = 0;
    for d in &t.deltas {
        for l in &t.links[d.links[0] as usize..d.links[1] as usize] {
            let pieces = &t.segments[l.first as usize..l.last as usize];
            let u: Vec<f64> = pieces.iter().map(|s| d.seaward.at([f64::from(s.b[0]), f64::from(s.b[1])])).collect();
            // never back toward the land: further from it at every step
            for w in u.windows(2) {
                assert!(w[1] > w[0], "a distributary turns inland: seaward {:.1} then {:.1}", w[0], w[1]);
            }
            assert!(u[u.len() - 1] > 0.0, "a distributary ends inland of the coast");
            // and ends in the sea in the world
            let end = pieces[pieces.len() - 1].b;
            let (x, z) = world.unwarp(f64::from(end[0]), f64::from(end[1]));
            let c = world.column(x.round() as i32, z.round() as i32);
            let ground = c.ground.min(c.floor).max(c.bank);
            assert!(ground < 63.0 && (c.water == DRY || c.water >= 63.0), "a distributary ends on land: {c:?}");
            checked += 1;
        }
    }
    assert!(checked >= 2, "only {checked} distributaries");
}

#[test]
fn few_isolated_ponds_in_the_fans() {
    let world = continents::world(SEED);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    for d in &t.deltas {
        let (ax, az) = world.unwarp(f64::from(d.apex[0]), f64::from(d.apex[1]));
        let r = (radius(t, d) + 60.0) as i32;
        let (ax, az) = (ax.round() as i32, az.round() as i32);
        const STEP: i32 = 2;
        let side = (2 * r / STEP + 1) as usize;
        // each column: in the fan (mask), under water, and open (its water joined to the sea or a channel's)
        let mut mask = vec![0.0; side * side];
        let mut wet = vec![false; side * side];
        let mut open = vec![false; side * side];
        let mut queue = VecDeque::new();
        for i in 0..side {
            for j in 0..side {
                let (x, z) = (ax - r + j as i32 * STEP, az - r + i as i32 * STEP);
                let (m, c) = fan(&world, t, x, z);
                let ground = c.ground.min(c.floor).max(c.bank);
                let k = i * side + j;
                mask[k] = m;
                wet[k] = ground < 63.0 || (c.water != DRY && c.water > ground);
                // the water beyond the fan, at the window's edge, or a river's running water
                let edge = i == 0 || j == 0 || i == side - 1 || j == side - 1;
                if wet[k] && (m < 0.05 || edge || c.current != [0.0; 2]) {
                    open[k] = true;
                    queue.push_back(k);
                }
            }
        }
        while let Some(k) = queue.pop_front() {
            let (i, j) = (k / side, k % side);
            for (di, dj) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                let (a, b) = (i as i64 + di, j as i64 + dj);
                if a < 0 || b < 0 || a >= side as i64 || b >= side as i64 {
                    continue;
                }
                let n = a as usize * side + b as usize;
                if wet[n] && !open[n] {
                    open[n] = true;
                    queue.push_back(n);
                }
            }
        }
        let inside = mask.iter().filter(|&&m| m > 0.5).count();
        let ponds = (0..side * side).filter(|&k| mask[k] > 0.5 && wet[k] && !open[k]).count();
        let share = ponds as f64 / inside.max(1) as f64;
        println!("delta at {ax} {az}: {inside} fan columns, {:.2}% in isolated ponds", 100.0 * share);
        assert!(share < 0.02, "{:.1}% of the fan near {ax} {az} is isolated ponds", 100.0 * share);
    }
}
