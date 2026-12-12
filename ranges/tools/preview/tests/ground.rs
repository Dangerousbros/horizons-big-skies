//! Stage 2's ground (docs/palette-ground.md), on the map: what `surface::land_cover` lays on dry land, and the seams.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{DRY, ecology::SEA, surface};

const SEED: i64 = 20261112;

/// The dry land's cover: some of the land, far from all of it (the biomes' own grass, sand and snow are the rest);
/// several kinds, none taking over; never on ground steep enough for the rock rule; scree only under a wall or on
/// steepish ground.
#[test]
fn land_cover_follows_the_land() {
    let world = continents::world(SEED);
    let mut kinds = [0usize; 27];
    let (mut land, mut covered) = (0usize, 0usize);
    for z in (-6000..6000).step_by(23) {
        for x in (-6000..6000).step_by(23) {
            let c = world.column(x, z);
            if c.ground < SEA || c.water > DRY {
                continue;
            }
            land += 1;
            let k = surface::land_cover(&world, x, z);
            let s = surface::slope(&world, x, z);
            // (a landform's rock runs down its steep sides, and a volcano's down its cone: continents::peaks)
            if s >= surface::STEEP && k != surface::FORM_ROCK && k != surface::FORM_BASALT && world.column(x, z).peak != 2 {
                assert_eq!(k, -1.0, "cover on steep ground at {x} {z}");
            }
            if k < 0.0 {
                continue;
            }
            covered += 1;
            kinds[k as usize] += 1;
            if k == surface::COBBLESTONE || k == surface::MOSSY_COBBLESTONE {
                let g = c.ground;
                let high = [(5, 0), (-5, 0), (0, 5), (0, -5)]
                    .iter()
                    .map(|(dx, dz)| world.column(x + dx, z + dz).ground)
                    .fold(g, f32::max);
                // (or a boulder shore's cobbles, by the sea)
                let shore = c.to_sea < 16.0 && g - SEA < 5.0;
                assert!(high - g > 6.0 || s > 0.7 || shore, "scree on open ground at {x} {z}");
            }
        }
    }
    let share = covered as f64 / land as f64;
    let shares: Vec<String> = kinds.iter().enumerate().filter(|(_, n)| **n > 0)
        .map(|(k, n)| format!("{k}: {:.1}%", 100.0 * *n as f64 / land as f64)).collect();
    println!("cover on {:.1}% of {land} land samples; by code {}", 100.0 * share, shares.join(", "));
    assert!((0.15..0.65).contains(&share), "cover share {share}");
    assert!(kinds.iter().filter(|&&n| n as f64 > 0.01 * land as f64).count() >= 6, "too few kinds");
    assert!(kinds.iter().all(|&n| (n as f64) < 0.25 * land as f64), "one kind takes over");
}

/// Seams: an ore only in a face (a steep column, open to the air beside), and few of them.
#[test]
fn seams_are_few_and_in_faces() {
    surface::set_current(SEED);
    let world = continents::world(SEED);
    let (mut faces, mut ores) = (0usize, 0usize);
    for z in (-3000..3000).step_by(5) {
        for x in (-3000..3000).step_by(5) {
            if surface::slope(&world, x, z) < surface::STEEP {
                continue;
            }
            let g = world.column(x, z).ground as i32;
            for y in (g - 24)..=g {
                let r = surface::field(1, f64::from(x), f64::from(y), f64::from(z));
                let open = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dz)| world.column(x + dx, z + dz).ground < y as f32);
                faces += usize::from(open);
                if r >= 16.5 {
                    ores += 1;
                    assert!(open, "a seam in the rock, not a face, at {x} {y} {z}");
                    assert!(surface::ROCKS[r as usize].ends_with("_ore"));
                }
            }
        }
    }
    let share = ores as f64 / faces.max(1) as f64;
    println!("seams: {ores} ore blocks in {faces} face blocks ({:.2}%)", 100.0 * share);
    assert!(ores > 0 && share < 0.02, "seam share {share}");
}

