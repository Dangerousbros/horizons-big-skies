#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::ecology::{self, BIOMES, CODE_FLOOR, Rule, SEA, STREAMSIDE, SURFACE_DEPTH};
use continents::DRY;

const SEED: i64 = 20261112;

/// Ranges' own biome (the riverwood): where its rule holds, the temperature field reads its code from the surface
/// down to SURFACE_DEPTH under the ground and the column's temperature below (the caves' biomes stay vanilla's); the
/// codes are out of reach of any real temperature; and it covers some of the temperate lowland, not all of the land.
#[test]
fn riverwood_is_chosen_from_the_map() {
    let world = continents::world(SEED);
    for (_, code) in BIOMES {
        assert!(*code >= CODE_FLOOR);
    }
    let (mut land, mut ours) = (0usize, 0usize);
    for z in (-12_000..=12_000).step_by(97) {
        for x in (-12_000..=12_000).step_by(97) {
            let c = world.column(x, z);
            assert!(c.temperature < CODE_FLOOR - 0.5, "a real temperature near the codes at {x} {z}");
            if c.ground <= SEA {
                continue;
            }
            land += 1;
            let g = c.ground as i32;
            let on = ecology::riverwood(&c);
            ours += usize::from(on);
            assert_eq!(ecology::biome(&c, g + 40).is_some(), on);
            assert_eq!(ecology::biome(&c, g - SURFACE_DEPTH as i32 + 1).is_some(), on);
            assert_eq!(ecology::biome(&c, g - SURFACE_DEPTH as i32 - 4), None);
            let t = ecology::temperature_field(&c, g);
            if on {
                assert_eq!(t, BIOMES[0].1);
                assert!(c.to_water <= 40.0 && c.ground - SEA >= 3.0 && c.ground - SEA < 60.0);
            } else {
                assert_eq!(t, c.temperature);
            }
            assert_eq!(ecology::temperature_field(&c, g - 40), c.temperature);
        }
    }
    let share = ours as f64 / land as f64;
    println!("riverwood: {ours} of {land} land samples ({:.1}%)", 100.0 * share);
    assert!(share > 0.02 && share < 0.6, "riverwood share {share}");
}

/// The streamside rule: dry ground within STREAMSIDE blocks of a stream's water (never the sea's alone).
#[test]
fn streamside_is_beside_a_stream() {
    let world = continents::world(SEED);
    let (mut tried, mut held) = (0usize, 0usize);
    for z in (-3000..3000).step_by(7) {
        for x in (-3000..3000).step_by(7) {
            if !ecology::allows(Rule::Streamside, &world, x, z) {
                continue;
            }
            held += 1;
            let c = world.column(x, z);
            assert!(c.water <= DRY && c.to_water <= STREAMSIDE);
            // a stream's water within to_water + 2 blocks
            let r = c.to_water.ceil() as i32 + 2;
            let near = (-r..=r).any(|dz| (-r..=r).any(|dx| world.column(x + dx, z + dz).channel != u32::MAX));
            assert!(near, "streamside at {x} {z} with no stream within {r}");
            tried += 1;
        }
    }
    println!("streamside: {held} sample points");
    assert!(tried > 100, "too few streamside points ({tried})");
}

/// The steep rule reads the final ground (`ground_slope`), not the coarse map slope: it holds on some land (the
/// strata's walls, stream cones), on little of it, and where it holds the ground does rise at least STEEP across the
/// 4 blocks it measures.
#[test]
fn steep_sees_the_final_ground() {
    let world = continents::world(SEED);
    let (mut land, mut steep, mut coarse) = (0usize, 0usize, 0usize);
    for z in (-3000..3000).step_by(13) {
        for x in (-3000..3000).step_by(13) {
            let c = world.column(x, z);
            if c.ground <= SEA {
                continue;
            }
            land += 1;
            coarse += usize::from(c.slope >= ecology::STEEP);
            if ecology::allows(Rule::Steep, &world, x, z) {
                steep += 1;
                let g = |dx: i32, dz: i32| world.column(x + dx, z + dz).ground;
                let rise = (g(2, 0) - g(-2, 0)).abs().max((g(0, 2) - g(0, -2)).abs());
                assert!(rise >= ecology::STEEP * 4.0 / std::f32::consts::SQRT_2 - 0.01, "steep at {x} {z}, rise {rise}");
            }
        }
    }
    let share = steep as f64 / land as f64;
    println!("steep: {steep} of {land} land samples ({:.1}%); the coarse slope says {coarse}", 100.0 * share);
    assert!(share > 0.005 && share < 0.4, "steep share {share}");
}
