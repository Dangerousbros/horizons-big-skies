#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{Column, DRY, World, tile::SIZE};
use std::{sync::Barrier, thread};

const SEED: i64 = 20261112;

fn climate(c: Column) -> [f32; 5] {
    [c.temperature, c.humidity, c.continentalness, c.erosion, c.weirdness]
}

fn fields(c: Column) -> [f32; 12] {
    let [temperature, humidity, continentalness, erosion, weirdness] = climate(c);
    [
        c.ground,
        temperature,
        humidity,
        continentalness,
        erosion,
        weirdness,
        c.floor,
        c.bank,
        c.water,
        c.bottom,
        c.current[0],
        c.current[1],
    ]
}

fn columns(world: &World, points: &[(i32, i32)]) -> Vec<[u32; 12]> {
    points
        .iter()
        .map(|&(x, z)| fields(world.column(x, z)).map(f32::to_bits))
        .collect()
}

fn grid(cx: i32, cz: i32, radius: i32, step: usize) -> impl Iterator<Item = (i32, i32)> {
    (cz - radius..=cz + radius)
        .step_by(step)
        .flat_map(move |z| (cx - radius..=cx + radius).step_by(step).map(move |x| (x, z)))
}

#[test]
fn deterministic_across_world_calls() {
    let points: Vec<_> = grid(-10_000, 0, 10_000, 173).collect();
    assert_eq!(
        columns(&continents::world(SEED), &points),
        columns(&continents::world(SEED), &points)
    );
}

#[test]
fn deterministic_when_eight_threads_request_overlapping_tiles() {
    // Use a separate seed so no other test has populated the tiles before the barrier.
    let seed = SEED + 1;
    let points = [(0, 0), (SIZE as i32, 0), (25, 100), (SIZE as i32 + 25, 100)];
    let start = Barrier::new(8);
    let results = thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    let world = continents::world(seed);
                    start.wait();
                    columns(&world, &points)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect::<Vec<_>>()
    });
    let expected = columns(&continents::world(seed), &points);
    for actual in results {
        assert_eq!(actual, expected);
    }
}

#[test]
fn tile_borders_have_no_height_jump() {
    let world = continents::world(SEED);
    let tile_id = |p: f64| ((p + SIZE / 2.0) / SIZE).floor() as i32;
    let mut count = 0;
    let mut largest = 0.0_f32;
    for axis in 0..2 {
        for side in [-1.0, 1.0] {
            for i in -64..=64 {
                let along = SIZE * f64::from(i) / 128.0;
                let edge = side * SIZE / 2.0;
                let (mx, mz) = if axis == 0 { (edge, along) } else { (along, edge) };
                let (x, z) = world.unwarp(mx, mz);
                let (x, z) = (x.round() as i32, z.round() as i32);
                let mut crossed = false;
                for offset in -6..6 {
                    let (a, b) = if axis == 0 {
                        ((x + offset, z), (x + offset + 1, z))
                    } else {
                        ((x, z + offset), (x, z + offset + 1))
                    };
                    let (ax, az) = world.map_point(a.0, a.1);
                    let (bx, bz) = world.map_point(b.0, b.1);
                    let (p, q) = if axis == 0 { (ax, bx) } else { (az, bz) };
                    if tile_id(p) != tile_id(q) {
                        crossed = true;
                        count += 1;
                        let jump = (world.column(a.0, a.1).ground - world.column(b.0, b.1).ground).abs();
                        largest = largest.max(jump);
                        // The measured maximum is 0.0 blocks. Allow one block of vertical quantisation.
                        assert!(jump <= 1.0, "{jump} blocks between {a:?} and {b:?}");
                    }
                }
                assert!(crossed, "no adjacent columns crossed the map seam at ({mx}, {mz})");
            }
        }
    }
    println!("sampled {count} seam crossings, maximum ground jump {largest} blocks");
}

#[test]
fn ground_is_below_soft_cap_and_fields_are_finite() {
    let world = continents::world(SEED);
    for (x, z) in grid(-10_000, 0, 10_000, 47) {
        let c = world.column(x, z);
        assert!(
            fields(c).into_iter().all(f32::is_finite),
            "non-finite column at ({x}, {z}): {c:?}"
        );
        assert!(c.ground < 316.0, "ground {} at ({x}, {z})", c.ground);
    }
}

#[test]
fn offshore_columns_away_from_rivers_have_no_banks() {
    let world = continents::world(SEED);
    let mut checked = 0;
    for (x, z) in grid(14_050, 1_100, 10_000, 47) {
        let c = world.column(x, z);
        // Check for a river independently of the bank output. A reach past the segment end counts too.
        if c.ground >= 63.0 {
            continue;
        }
        let (mx, mz) = world.map_point(x, z);
        let (tx, tz) = (
            ((mx + SIZE / 2.0) / SIZE).floor() as i32,
            ((mz + SIZE / 2.0) / SIZE).floor() as i32,
        );
        let (lx, lz) = (mx - f64::from(tx) * SIZE, mz - f64::from(tz) * SIZE);
        let tile = world.tile(tx, tz);
        let tile = tile.get().unwrap();
        let n = continents::tile::N;
        let index = |p: f64| {
            (p / continents::tile::CELL + (n / 2) as f64)
                .round()
                .clamp(0.0, (n - 1) as f64) as usize
        };
        let i = index(lz) * n + index(lx);
        let near_river = tile.index[tile.start[i] as usize..tile.start[i + 1] as usize]
            .iter()
            .any(|&j| {
                let segment = tile.segments[j as usize];
                let [ax, az] = segment.a.map(f64::from);
                let [bx, bz] = segment.b.map(f64::from);
                let (dx, dz) = (bx - ax, bz - az);
                let length2 = dx * dx + dz * dz;
                let along = if length2 > 0.0 {
                    ((lx - ax) * dx + (lz - az) * dz) / length2
                } else {
                    0.0
                }
                .clamp(0.0, 1.0);
                (lx - ax - along * dx).hypot(lz - az - along * dz) <= f64::from(segment.half) + continents::REACH
            });
        if !near_river {
            checked += 1;
            assert_eq!(c.bank, DRY, "bank on the sea floor at ({x}, {z}): {c:?}");
        }
    }
    assert!(checked > 1_000, "only {checked} qualifying sea columns");
}

#[test]
fn climate_values_are_in_range() {
    let world = continents::world(SEED);
    let points = grid(0, 0, 10_000, 47)
        .chain(grid(10_592, -19_744, 4_000, 47))
        .chain([(-115_000, 9_898)]);
    for (x, z) in points {
        let c = world.column(x, z);
        for value in [c.temperature, c.humidity, c.erosion, c.weirdness] {
            assert!((-1.0..=1.0).contains(&value), "climate value {value} at ({x}, {z})");
        }
        // The engine permits deep-ocean continentalness below -1 for mushroom islands.
        let value = c.continentalness;
        assert!((-1.2..=1.0).contains(&value), "continentalness {value} at ({x}, {z})");
    }
}

#[test]
#[ignore = "samples over a million columns across the home continent"]
fn wide_ground_sweep() {
    let world = continents::world(SEED);
    for (x, z) in grid(0, 0, 55_000, 100) {
        let c = world.column(x, z);
        assert!(
            c.ground.is_finite() && c.ground < 316.0,
            "ground {} at ({x}, {z})",
            c.ground
        );
    }
}
