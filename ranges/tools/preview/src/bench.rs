use crate::continents::{self, tile::SIZE};
use std::{error::Error, hint::black_box, time::Instant};

pub fn run(seed: i64, warm_columns: usize, cold_tiles: usize) -> Result<(), Box<dyn Error>> {
    if (warm_columns == 0 && cold_tiles == 0) || cold_tiles > 8 {
        return Err("request at least one warm column or cold tile, and at most eight cold tiles".into());
    }
    let world = continents::world(seed);
    println!("warming home tile");
    world.home();
    if warm_columns > 0 {
        let points: Vec<_> = [(-15504, -1296), (14050, 1100), (10592, -19744)]
            .into_iter()
            .flat_map(|(x, z)| (-64..64).flat_map(move |i| (-64..64).map(move |j| (x + i * 4, z + j * 4))))
            .collect();
        // Touch every position once so time spent building a tile is never counted as warm.
        for &(x, z) in &points {
            black_box(world.column(x, z));
        }
        println!("measuring warm columns");
        let start = Instant::now();
        for &(x, z) in points.iter().cycle().take(warm_columns) {
            black_box(world.column(black_box(x), black_box(z)));
        }
        let elapsed = start.elapsed().as_secs_f64();
        println!(
            "warm: {:.1} ns/column over {warm_columns} columns ({elapsed:.3} s)",
            elapsed * 1e9 / warm_columns as f64
        );
    }
    if cold_tiles > 0 {
        println!("measuring cold columns");
        let mut cold = Vec::new();
        for tx in 1..=cold_tiles {
            let (x, z) = world.unwarp(tx as f64 * SIZE, 0.0);
            let start = Instant::now();
            black_box(world.column(x.round() as i32, z.round() as i32));
            cold.push(start.elapsed().as_secs_f64() * 1e9);
        }
        stats("cold", "ns/column", &mut cold);
        println!("measuring direct tile generation");
        let mut tiles = Vec::new();
        for tz in 1..=cold_tiles {
            let start = Instant::now();
            black_box(world.tile(0, tz as i32));
            tiles.push(start.elapsed().as_secs_f64() * 1e3);
        }
        stats("tile", "ms/tile", &mut tiles);
    }
    Ok(())
}

fn stats(label: &str, unit: &str, samples: &mut [f64]) {
    samples.sort_unstable_by(f64::total_cmp);
    let n = samples.len();
    let median = (samples[(n - 1) / 2] + samples[n / 2]) / 2.0;
    println!(
        "{label}: {median:.1} {unit} median over {n} samples ({:.1}..{:.1})",
        samples[0],
        samples[n - 1]
    );
}
