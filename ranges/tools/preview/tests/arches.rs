#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

/// Every arch near the origin has rock at its crown and both legs, and a hole under its crown with no rock in it.
#[test]
fn arches_have_a_crown_legs_and_a_hole() {
    let mut total = 0;
    for seed in [20261112_i64, 42, -7] {
        let world = continents::world(seed);
        // arches stand only on rugged ground and coasts: a flat home country may have none
        let arches = continents::arch::sites(&world, -6000, -6000, 6000, 6000);
        total += arches.len();
        for a in arches {
            let [cx, cz] = a.centre;
            let at = |along: f64, y: f64| (cx + a.dir[0] * along, y, cz + a.dir[1] * along);
            let crown = at(0.0, a.base + a.radius * a.rise);
            let hole = at(0.0, a.base + 1.0);
            let legs = [at(a.radius, a.base - 1.0), at(-a.radius, a.base - 1.0)];
            assert!(a.solid(crown.0, crown.1, crown.2) > 0.0, "seed {seed}: no crown {a:?}");
            for l in legs {
                assert!(a.solid(l.0, l.1, l.2) > 0.0, "seed {seed}: no leg {a:?}");
            }
            assert!(a.opening(hole.0, hole.1, hole.2) > 0.0, "seed {seed}: no hole {a:?}");
            assert!(a.solid(hole.0, hole.1, hole.2) < 0.0, "seed {seed}: rock in the hole {a:?}");
        }
    }
    assert!(total > 20, "only {total} arches");
}
