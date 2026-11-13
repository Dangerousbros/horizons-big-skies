#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use std::collections::{HashSet, VecDeque};

/// Every cirque tarn near spawn holds its water: flooding out from its centre over ground under its level reaches
/// only columns that have that water, all within the bowl, and the water is at least two blocks deep at the centre.
#[test]
fn tarns_hold_their_water() {
    let mut total = 0;
    for seed in [20261112_i64, 42, -7] {
        let world = continents::world(seed);
        let [hx, hz] = world.home();
        let mut seen_cirques = HashSet::new();
        let (mut cirques, mut tarns) = (0, 0);
        for j in (-48..48).step_by(3) {
            for i in (-48..48).step_by(3) {
                for c in continents::cirque::about(&world, hx + i as f64 * 420.0, hz + j as f64 * 420.0) {
                    if !seen_cirques.insert((c.centre[0].to_bits(), c.centre[1].to_bits())) {
                        continue;
                    }
                    cirques += 1;
                    let Some(level) = continents::cirque::tarn(&world, &c) else { continue };
                    tarns += 1;
                    let (wx, wz) = world.unwarp(c.centre[0], c.centre[1]);
                    let start = (wx.floor() as i32, wz.floor() as i32);
                    let col = world.column(start.0, start.1);
                    assert_eq!(col.water as f64, level, "seed {seed}: no water at the tarn's centre {c:?}");
                    assert!(level - col.ground as f64 >= 2.0, "seed {seed}: a shallow tarn {c:?}");
                    let mut seen = HashSet::from([start]);
                    let mut todo = VecDeque::from([start]);
                    while let Some((x, z)) = todo.pop_front() {
                        let reach = ((x - start.0) as f64).hypot((z - start.1) as f64);
                        assert!(reach < c.radius, "seed {seed}: water runs out of the bowl at {x} {z} {c:?}");
                        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                            let p = (x + dx, z + dz);
                            if !seen.insert(p) {
                                continue;
                            }
                            let n = world.column(p.0, p.1);
                            if (n.ground as f64) < level {
                                assert_eq!(n.water as f64, level, "seed {seed}: the tarn leaks at {p:?} {c:?}");
                                todo.push_back(p);
                            }
                        }
                    }
                }
            }
        }
        println!("seed {seed}: {cirques} cirques, {tarns} tarns within 20 km");
        total += tarns;
    }
    assert!(total > 5, "only {total} tarns");
}
