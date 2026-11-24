//! The foundation's drainage invariants and acceptance measurements, over the tile at the world's origin of the
//! playtest seed (as `ranges-preview check` and `ranges-preview measure`).
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;
#[path = "../src/render.rs"]
#[allow(dead_code)]
mod render;
#[path = "../src/measure.rs"]
#[allow(dead_code)]
mod measure;

use continents::tile::{FALL, INCISE, SIZE};

const SEED: i64 = 20261112;

/// Every channel falls (or keeps level) from its source to the sea, joins the stream it runs into at that stream's
/// level, and never runs along a crest or over a summit.
#[test]
fn channels_descend_and_never_cross_a_ridge() {
    let world = continents::world(SEED);
    world.home();
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let desc = measure::descents(t);
    assert!(desc.is_empty(), "{} channels rise downstream; first: {}", desc.len(), desc[0]);
    let (crests, _, checked) = measure::ridges(t, INCISE + 8.0);
    assert!(checked > 50_000, "only {checked} channel points");
    assert!(crests.is_empty(), "{} channel points along a crest, first {:?}", crests.len(), crests[0]);
}

/// Waterfalls only where a channel's own profile steps down, and the ground behind each step standing at least as
/// high as the step (the valley's walls step with it).
#[test]
fn falls_only_at_steps_with_walls() {
    let world = continents::world(SEED);
    world.home();
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    assert!(!t.falls.is_empty(), "no waterfalls at all");
    for f in &t.falls {
        assert!(f[3] >= FALL as f32, "a fall of {} under FALL", f[3]);
    }
    for (k, p) in t.pieces.iter().enumerate() {
        assert!(p.wall + 1e-3 >= p.step, "piece {k}: a step of {} under a wall of {}", p.step, p.wall);
    }
    for l in &t.links {
        let run = &t.pieces[l.first as usize..l.last as usize];
        for w in run.windows(2) {
            let drop = w[0].level - w[1].level;
            assert!(drop >= 0.0, "water rises downstream");
            assert!((w[1].step - drop).abs() < 1e-3, "a piece's step {} is not its fall {drop}", w[1].step);
        }
    }
}

/// No water stands above the natural ground beside it, and no stream's water lies beside another channel's lower
/// water unless it runs on into it, over land at full resolution and about the tallest falls.
#[test]
fn water_never_stands_over_its_banks() {
    let world = continents::world(SEED);
    world.home();
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let (cx, cz) = measure::tile_centre(&world);
    let mut windows: Vec<(i32, i32, usize)> =
        measure::land_windows(&world, cx, cz, 3, 384).into_iter().map(|(x, z)| (x as i32, z as i32, 384)).collect();
    for f in t.falls.iter().take(8) {
        let (x, z) = world.unwarp(f64::from(f[0]), f64::from(f[1]));
        windows.push((x as i32 - 32, z as i32 - 32, 64));
    }
    let mut checked = 0;
    for (x, z, size) in windows {
        let v = measure::banks(&world, x, z, size);
        checked += v.checked;
        assert!(v.banks.is_empty(), "{} columns of water above the ground beside them, first {:?}", v.banks.len(), v.banks[0]);
        assert!(v.spills.is_empty(), "{} spills into other channels, first {:?}", v.spills.len(), v.spills[0]);
    }
    assert!(checked > 2_000, "only {checked} stream columns");
}

/// The acceptance figures the foundation meets (taken coarsely: every 8 blocks, two windows for the slope); see
/// docs/foundation.md for the full measurement and those it misses.
#[test]
fn acceptance_measurements() {
    let world = continents::world(SEED);
    world.home();
    let (cx, cz) = measure::tile_centre(&world);
    let windows = measure::land_windows(&world, cx, cz, 2, 512);
    let step = 8.0;
    let n = (SIZE / step) as usize;
    let s = measure::measure(&world, cx - SIZE / 2.0, cz - SIZE / 2.0, n, step, &windows, 512);
    measure::print("seed 20261112", &s);
    assert!(s.to_sea[2] < 1500.0, "land {:.0} from the sea", s.to_sea[2]);
    assert!((30.0..=75.0).contains(&s.to_water[0]), "distance to water median {:.0}", s.to_water[0]);
    // (sampled every 8 blocks the slope comes in steps, 0.5 then 0.71: stage 6 sits at that step; the 4-block tile
    // measure gives 0.50 on all four seeds)
    assert!((0.35..=0.75).contains(&s.slope[0]), "slope median {:.2}", s.slope[0]);
    // (the glacial troughs after playtest 6 took the cold high ground down: 72 on c7adabb, 69 with them)
    assert!((65.0..=130.0).contains(&s.relief[0]), "relief median {:.0}", s.relief[0]);
    assert!((250.0..=320.0).contains(&(63.0 + s.height[3])), "summit at y {:.0}", 63.0 + s.height[3]);
    // the height curve, from 32 blocks from water on, within half again of Eulyxian's
    for (k, &e) in measure::EULYXIAN_CURVE.iter().enumerate().skip(3) {
        let v = s.curve[k];
        if v.is_finite() && s.curve_share[k] > 0.02 {
            assert!((v - e).abs() <= 0.5 * e, "height {v} at {:?} from water (Eulyxian {e})", measure::BANDS[k]);
        }
    }
}
