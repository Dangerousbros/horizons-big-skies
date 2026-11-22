#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::DRY;

const SEED: i64 = 20261112;

/// Vanilla's river biome (weirdness within 0.05 of 0, its valley slice) only on water and a few blocks about it: never
/// a strip across dry land (as where the map's weirdness changed sign between two cells, read through 0).
#[test]
fn dry_land_is_never_a_river_valley() {
    let world = continents::world(SEED);
    let (mut land, mut valleys) = (0, 0);
    for z in (-24_000..=24_000).step_by(61) {
        for x in (-24_000..=24_000).step_by(61) {
            let c = world.column(x, z);
            if c.continentalness < -0.11 || c.weirdness.abs() >= 0.05 {
                land += usize::from(c.continentalness >= -0.11);
                continue;
            }
            land += 1;
            valleys += 1;
            let wet = (-12..=12).step_by(2).any(|dz| {
                (-12..=12).step_by(2).any(|dx| world.column(x + dx, z + dz).water > DRY)
            });
            assert!(wet, "river biome on dry land at {x} {z}: {c:?}");
        }
    }
    assert!(land > 100_000, "only {land} land columns sampled");
    println!("{valleys} of {land} land columns in the valley slice, all by water");
}

/// The mosaic: the climate changes within a zone, a few hundred blocks apart, by a good share of one of vanilla's
/// bands, yet the zones hold together at continent scale (over 10 km the change is mostly the map's).
#[test]
fn climate_has_a_mosaic_within_its_zones() {
    let world = continents::world(SEED);
    let (mut near, mut n) = (0.0f64, 0.0f64);
    for z in (-20_000..=20_000).step_by(499) {
        for x in (-20_000..=20_000).step_by(499) {
            let (a, b) = (world.column(x, z), world.column(x + 400, z));
            // (inland: by the shore the sea's humidity spreads in)
            if a.ground < 64.0 || b.ground < 64.0 || a.continentalness < -0.1 || b.continentalness < -0.1 {
                continue;
            }
            near += f64::from((a.temperature - b.temperature).abs() + (a.humidity - b.humidity).abs());
            n += 1.0;
        }
    }
    let near = near / n;
    assert!(n > 500.0, "only {n} land pairs");
    assert!(near > 0.06, "temperature and humidity barely change over 400 blocks: {near:.3}");
    // (0.42: the wider floodplains after playtest 5 lower some ground under 64 and so drop some pairs from the
    // sample; the mean went from under 0.4 to 0.402 with the climate itself unchanged)
    assert!(near < 0.42, "temperature and humidity are noise over 400 blocks: {near:.3}");
}
