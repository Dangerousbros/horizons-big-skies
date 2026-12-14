//! Release checks over many seeds (docs/ranges-release-fixes.md): a player may pick any seed, and the other tests
//! read only a few.
//! - Spawn: vanilla's spawn search starts at world 0 0, which Ranges moves onto its chosen land (`find_home`). Over 50
//!   seeds, 0 0 and the columns round it must be dry land above the sea, off any stream, not in a cave or a pit.
//! - Seeds: over 30 more, the map is built and read across tile 0 0 (the ground, the streams and both tiers of caves)
//!   without a panic.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{DRY, caves};

/// `n` seeds from a fixed generator, spread over the whole range a player can type (and the negatives), after the
/// ones given.
fn seeds(first: &[i64], n: usize, mut state: u64) -> Vec<i64> {
    let mut out = first.to_vec();
    while out.len() < n {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let v = (state >> 1) as i64;
        // (every third a short seed, as a typed word or number makes)
        out.push(if out.len() % 3 == 0 { v % 1_000_000_007 } else { v ^ (state as i64) << 63 });
    }
    out
}

/// `check` on every seed, four at a time, each on a thread of its own and its map let go after: the failures.
fn over(seeds: &[i64], check: impl Fn(i64) -> Result<(), String> + Sync) -> Vec<String> {
    let mut failed = Vec::new();
    for batch in seeds.chunks(4) {
        std::thread::scope(|s| {
            let handles: Vec<_> = batch
                .iter()
                .map(|&seed| {
                    let check = &check;
                    s.spawn(move || {
                        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(seed)));
                        continents::forget(seed);
                        match r {
                            Ok(Ok(())) => None,
                            Ok(Err(e)) => Some(format!("seed {seed}: {e}")),
                            Err(p) => Some(format!(
                                "seed {seed}: panicked: {}",
                                p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
                            )),
                        }
                    })
                })
                .collect();
            failed.extend(handles.into_iter().filter_map(|h| h.join().ok().flatten()));
        });
    }
    failed
}

/// Dry land above the sea, off a stream, some way from water, and solid under it (no cave, sinkhole or pit) in the
/// 3x3 columns round 0 0.
fn spawn_ok(seed: i64) -> Result<(), String> {
    let world = continents::world(seed);
    let c = world.column(0, 0);
    if c.water > DRY {
        return Err(format!("water at 0 0 (level {:.1})", c.water));
    }
    if c.channel != u32::MAX {
        return Err("on a stream's channel".into());
    }
    // (the sea's water stands to y 62: ground of 63 or more is a dry top block; a few seeds start a block above it, on
    // low land well back from the water, which vanilla's spawn search takes)
    if c.ground < 63.0 {
        return Err(format!("ground {:.1}, under the sea's surface", c.ground));
    }
    if c.to_water < 10.0 {
        return Err(format!("{:.0} blocks from water", c.to_water));
    }
    for dz in -1..=1 {
        for dx in -1..=1 {
            let c = world.column(dx, dz);
            if c.hollow[0] < c.hollow[1] {
                return Err(format!("a hollow at {dx} {dz}"));
            }
            let g = c.ground.ceil() as i32 - 1;
            for y in g - 4..=g {
                if let Some((name, kind)) = caves::block(&world, dx, y, dz) {
                    if name == "minecraft:air" || name.ends_with("water") || name.ends_with("lava") {
                        return Err(format!("{kind:?} cave open at {dx} {y} {dz} (ground {g})"));
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "heavy: 50 maps (run by the full suite, --include-ignored)"]
fn spawn_is_dry_land_over_50_seeds() {
    // the release-gaps report's twelve, then more
    let list = seeds(&[1, 2, 3, 7, 42, 99, 777, 1234, 31337, 20261112, -5, 987654321], 50, 0x5EED_5A1E);
    let failed = over(&list, spawn_ok);
    assert!(failed.is_empty(), "{} of {} seeds spawn badly:\n{}", failed.len(), list.len(), failed.join("\n"));
}

/// The map built and read over tile 0 0: every column on a grid (the ground, the streams' water, the landforms), and
/// the caves of both tiers down every fourth of them.
fn reads_ok(seed: i64) -> Result<(), String> {
    let world = continents::world(seed);
    for z in (-7936..8192).step_by(512) {
        for x in (-7936..8192).step_by(512) {
            let c = world.column(x, z);
            if !c.ground.is_finite() || !c.water.is_finite() {
                return Err(format!("not a number at {x} {z}"));
            }
            if (x / 512 + z / 512) % 4 == 0 {
                let g = c.ground as i32;
                for y in (-60..g).step_by(6) {
                    let _ = caves::block(&world, x, y, z);
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "heavy: 30 maps (run by the full suite, --include-ignored)"]
fn thirty_more_seeds_build_without_a_panic() {
    let list = seeds(&[], 30, 0xA11_5EED5);
    let failed = over(&list, reads_ok);
    assert!(failed.is_empty(), "{} of {} seeds failed:\n{}", failed.len(), list.len(), failed.join("\n"));
}
