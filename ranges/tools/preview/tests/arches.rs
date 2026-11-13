#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

/// Every arch near the origin has rock at its crown and both legs, and a hole under its crown with no rock in it (a
/// desert window: its fin's ground over it and on past both ends).
#[test]
fn arches_have_a_crown_legs_and_a_hole() {
    let mut total = 0;
    for seed in [20261112_i64, 42, -7] {
        let world = continents::world(seed);
        // arches stand only on cliffed coasts and in dry country: a home country may have none near
        let arches = continents::arch::sites(&world, -20000, -20000, 20000, 20000);
        total += arches.len();
        let desert = arches.iter().filter(|a| a.kind == continents::arch::Kind::Desert).count();
        println!("seed {seed}: {} arches, {desert} desert windows", arches.len());
        for a in arches {
            let [cx, cz] = a.centre;
            let at = |along: f64, y: f64| (cx + a.dir[0] * along, y, cz + a.dir[1] * along);
            let crown = at(0.0, a.base + a.radius * a.rise);
            let hole = at(0.0, a.base + 1.0);
            let legs = [at(a.radius, a.base - 1.0), at(-a.radius, a.base - 1.0)];
            if a.kind == continents::arch::Kind::Desert {
                // a window worn through a fin: the fin's own ground stands over the window and runs on past it
                let ground = |p: (f64, f64, f64)| world.column(p.0.floor() as i32, p.2.floor() as i32).ground as f64;
                let top = a.base + (a.radius - a.thick / 2.0) * a.rise;
                assert!(ground(crown) > top + 1.0, "seed {seed}: no rock over the window {a:?}");
                for l in legs {
                    assert!(ground(l) > top, "seed {seed}: the fin doesn't run on past the window {a:?}");
                }
                assert!(a.solid(crown.0, crown.1, crown.2) < 0.0, "seed {seed}: a desert window adds rock {a:?}");
                assert!(a.opening(hole.0, hole.1, hole.2) > 0.0, "seed {seed}: no hole {a:?}");
                continue;
            }
            assert!(a.solid(crown.0, crown.1, crown.2) > 0.0, "seed {seed}: no crown {a:?}");
            for l in legs {
                assert!(a.solid(l.0, l.1, l.2) > 0.0, "seed {seed}: no leg {a:?}");
            }
            assert!(a.opening(hole.0, hole.1, hole.2) > 0.0, "seed {seed}: no hole {a:?}");
            assert!(a.solid(hole.0, hole.1, hole.2) < 0.0, "seed {seed}: rock in the hole {a:?}");
            // nothing of it far above its crown (no pillar up from its feet)
            let top = a.base + (a.radius + a.thick) * a.rise + 12.0;
            for along in [-a.radius - 3.0, -a.radius, 0.0, a.radius, a.radius + 3.0] {
                let p = at(along, top);
                assert!(a.solid(p.0, p.1, p.2) < 0.0, "seed {seed}: rock far above the crown {a:?}");
            }
        }
    }
    assert!(total > 10, "only {total} arches");
}
