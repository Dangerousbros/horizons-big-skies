//! The upper tier of the caves (docs/caves-upper.md), on the map alone: its shapes keep the rules the design sets.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::caves::upper::{self, COVER, FLOOR_MIN, Mode, karst, table, tubes};
use continents::caves::{self, Kind};
use continents::DRY;

const SEED: i64 = 20261112;

/// Every column of a window, a chunk at a time (the spans' preparation is kept a chunk).
fn each(x0: i32, z0: i32, size: i32, step: i32, mut f: impl FnMut(i32, i32)) {
    for cz in (z0..z0 + size).step_by(16) {
        for cx in (x0..x0 + size).step_by(16) {
            for dz in (0..16).step_by(step as usize) {
                for dx in (0..16).step_by(step as usize) {
                    f(cx + dx, cz + dz);
                }
            }
        }
    }
}

#[test]
fn tiers_hand_over_smoothly() {
    assert_eq!(caves::tier_weight(40.0), (1.0, 0.0));
    assert_eq!(caves::tier_weight(-30.0), (0.0, 1.0));
    let (u, d) = caves::tier_weight(0.0);
    assert!((u - 0.5).abs() < 1e-9 && (d - 0.5).abs() < 1e-9);
    let mut last = 0.0;
    for y in -12..=12 {
        let (u, d) = caves::tier_weight(f64::from(y));
        assert!((u + d - 1.0).abs() < 1e-9 && u >= last);
        last = u;
    }
}

/// The windows the tests read: the inland volcano's tubes, karst country about a sinkhole, a coast with sea caves.
const WINDOWS: [(i32, i32, i32); 3] = [(860, 2380, 448), (1700, 1420, 512), (-2700, -3950, 384)];

#[test]
fn caves_keep_their_cover_but_at_their_entrances() {
    let world = continents::world(SEED);
    let mut checked = 0;
    for (x0, z0, size) in WINDOWS {
        each(x0, z0, size, 2, |x, z| {
            let c = world.cached_column(x, z);
            let ground = f64::from(c.ground);
            for s in upper::column(&world, x, z) {
                if s.mode != Mode::Cut || s.hi as f64 <= ground - COVER {
                    continue;
                }
                checked += 1;
                // over COVER: an entrance (a sinkhole, a skylight), a tube under its shallow roof, or a sea passage
                let ok = match s.kind {
                    Kind::Karst => karst::near(&world, x & !15, z & !15).sinks.iter().any(|k| (k.x - f64::from(x)).hypot(k.z - f64::from(z)) < k.r + 1.5),
                    Kind::Tube => true,
                    Kind::Sea => true,
                    _ => false,
                };
                assert!(ok, "{:?} cut to y {} at {x} {z}, ground {ground:.1}", s.kind, s.hi);
            }
        });
    }
    assert!(checked > 0, "no entrance or tube in the windows");
}

#[test]
fn tubes_keep_their_roof_but_at_skylights() {
    let world = continents::world(SEED);
    let all = tubes::tubes_near(&world, 1057, 2601);
    assert!(all.len() >= 2, "the inland volcano has {} tubes", all.len());
    for t in &all {
        assert!((1..=3).contains(&t.skylights.len()));
        for p in &t.pts {
            let g = f64::from(world.cached_column(p[0] as i32, p[1] as i32).ground);
            let skylit = t.skylights.iter().any(|&(i, r)| (t.pts[i][0] - p[0]).hypot(t.pts[i][1] - p[1]) < r + 3.0);
            // the axis' roof (axis + b) at least 4 under the ground, or a skylight
            assert!(skylit || p[2] + t.b <= g - 4.0, "tube roof {:.1} under ground {g:.1} at {:.0} {:.0}", p[2] + t.b, p[0], p[1]);
            assert!(p[2] - 0.55 * t.b >= FLOOR_MIN - 0.5);
        }
    }
}

#[test]
fn no_cave_under_a_stream_or_under_the_tier_line() {
    let world = continents::world(SEED);
    for (x0, z0, size) in WINDOWS {
        each(x0, z0, size, 2, |x, z| {
            let c = world.cached_column(x, z);
            let stream = c.water > DRY && c.water > c.bottom;
            for s in upper::column(&world, x, z) {
                if s.mode == Mode::Cut {
                    assert!(s.lo as f64 >= FLOOR_MIN - 2.0, "{:?} cut down to {} at {x} {z}", s.kind, s.lo);
                    if stream {
                        assert!(s.kind == Kind::Sea || (s.hi as f64) <= c.bottom as f64 - 6.0, "{:?} under the stream at {x} {z}", s.kind);
                    }
                }
            }
        });
    }
}

#[test]
fn sinkholes_are_rare_and_on_gentle_ground() {
    let world = continents::world(SEED);
    let (mut sinks, mut karst_cells) = (0, 0);
    for j in -16..16 {
        for i in -16..16 {
            let (x, z) = (i * karst::SINK_CELL + 128, j * karst::SINK_CELL + 128);
            let c = world.cached_column(x, z);
            karst_cells += usize::from(karst::province(&world, x, z, &c) > 0.5);
            if let Some(s) = karst::sink_in(&world, i, j) {
                sinks += 1;
                let c = world.cached_column(s.x as i32, s.z as i32);
                assert!(c.slope < 0.3 && c.to_water >= 16.0, "sinkhole at {:.0} {:.0} on slope {:.2}", s.x, s.z, c.slope);
                assert!(s.r * 2.0 <= 14.5 && s.depth <= 5.0);
            }
        }
    }
    // at most one a karst cell
    assert!(sinks <= karst_cells.max(1), "{sinks} sinkholes in {karst_cells} karst cells");
}

#[test]
fn the_table_follows_the_nearest_water() {
    let world = continents::world(SEED);
    let mut found = 0;
    each(860, 2380, 448, 8, |x, z| {
        if let Some(l) = table::lake_level(&world, x, z) {
            found += 1;
            // a level is some water's: the sea's (62, or under it in karst) or a stream's, never above 320
            assert!((40..320).contains(&l), "lake level {l} at {x} {z}");
        }
    });
    assert!(found > 0);
}

#[test]
fn the_preview_block_agrees_with_the_spans() {
    let world = continents::world(SEED);
    // a skylight's column: open from its tube up to the sky
    let t = &tubes::tubes_near(&world, 1057, 2601)[0];
    let (i, _) = t.skylights[0];
    let p = t.pts[i];
    let (x, z) = (p[0] as i32, p[1] as i32);
    let g = world.cached_column(x, z).ground as i32;
    assert_eq!(caves::block(&world, x, g - 1, z).map(|b| b.0), Some("minecraft:air"));
    assert_eq!(caves::block(&world, x, p[2] as i32, z).map(|b| b.1), Some(Kind::Tube));
}
