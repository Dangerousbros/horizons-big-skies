//! For the Java feasibility proof (java-proof/ranges-java): dumps of the map for parity, and a bench of the column
//! without the landforms (the subset the Java port covers). Not part of Ranges.
use crate::continents::{self, tile::N};
use std::{error::Error, hint::black_box, io::Write, time::Instant};

/// SEED X0 Z0 STEP NX NZ OUT: per world column (rows of z, then x), 14 little-endian f32s:
/// base (no landforms): ground water bottom temperature humidity continentalness erosion weirdness to_water to_sea
/// tier slope; full column(): ground water.
pub fn dump(seed: i64, x0: i32, z0: i32, step: i32, nx: i32, nz: i32, out: &str) -> Result<(), Box<dyn Error>> {
    let world = continents::world(seed);
    let [hx, hz] = world.home();
    println!("home {hx} {hz}");
    let mut buf = Vec::with_capacity((nx * nz * 14 * 4) as usize);
    for j in 0..nz {
        for i in 0..nx {
            let (x, z) = (x0 + i * step, z0 + j * step);
            let (px, pz) = world.map_point(x, z);
            let b = world.base_at_map(px, pz);
            let f = world.column(x, z);
            for v in [
                b.ground, b.water, b.bottom, b.temperature, b.humidity, b.continentalness, b.erosion, b.weirdness,
                b.to_water, b.to_sea, b.tier, b.slope, f.ground, f.water,
            ] {
                buf.extend_from_slice(&v.to_le_bytes());
            }
        }
    }
    std::fs::File::create(out)?.write_all(&buf)?;
    Ok(())
}

/// SEED TX TZ OUT: one tile's fields (f32 grids N x N): height eased calm trough temperature humidity
/// continentalness erosion weirdness to_sea area; then u32 piece and link counts and each piece's 10 f32s.
pub fn tile_dump(seed: i64, tx: i32, tz: i32, out: &str) -> Result<(), Box<dyn Error>> {
    let world = continents::world(seed);
    let t0 = Instant::now();
    let cell = world.tile(tx, tz);
    println!("tile {tx} {tz} built in {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
    let t = cell.get().ok_or("no tile")?;
    let mut buf = Vec::new();
    for g in [&t.height, &t.eased, &t.calm, &t.trough, &t.temperature, &t.humidity, &t.continentalness, &t.erosion, &t.weirdness, &t.to_sea, &t.area] {
        assert_eq!(g.len(), N * N);
        for v in g.iter() {
            buf.extend_from_slice(&v.to_le_bytes());
        }
    }
    buf.extend_from_slice(&(t.pieces.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(t.links.len() as u32).to_le_bytes());
    for p in &t.pieces {
        for v in [p.a[0], p.a[1], p.b[0], p.b[1], p.level, p.half, p.depth, p.step, p.wall, p.plain] {
            buf.extend_from_slice(&v.to_le_bytes());
        }
    }
    println!("pieces {} links {} falls {}", t.pieces.len(), t.links.len(), t.falls.len());
    std::fs::File::create(out)?.write_all(&buf)?;
    Ok(())
}

/// The bench's warm columns (bench.rs's points), timed for column() and for the column without the landforms.
pub fn bench_base(seed: i64, warm: usize, rounds: usize) -> Result<(), Box<dyn Error>> {
    let world = continents::world(seed);
    let t0 = Instant::now();
    world.home();
    println!("home tile: {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
    let points: Vec<_> = [(-15504, -1296), (14050, 1100), (10592, -19744)]
        .into_iter()
        .flat_map(|(x, z)| (-64..64).flat_map(move |i| (-64..64).map(move |j| (x + i * 4, z + j * 4))))
        .collect();
    let t0 = Instant::now();
    for &(x, z) in &points {
        black_box(world.column(x, z));
    }
    println!("first touch (builds the tiles): {:.0} ms, {} tiles", t0.elapsed().as_secs_f64() * 1e3, world.tiles_built());
    for r in 0..rounds {
        let start = Instant::now();
        for &(x, z) in points.iter().cycle().take(warm) {
            black_box(world.column(black_box(x), black_box(z)));
        }
        let full = start.elapsed().as_secs_f64() * 1e9 / warm as f64;
        let start = Instant::now();
        for &(x, z) in points.iter().cycle().take(warm) {
            let (px, pz) = world.map_point(black_box(x), black_box(z));
            black_box(world.base_at_map(px, pz));
        }
        let base = start.elapsed().as_secs_f64() * 1e9 / warm as f64;
        println!("round {r}: column {full:.1} ns, base (no landforms) {base:.1} ns");
    }
    if continents::ops::prof::on() {
        print!("{}", continents::ops::prof::report());
    }
    Ok(())
}

/// Spot values of the building blocks, to compare with the Java port's.
pub fn check() {
    use continents::ops;
    let s = 20261112u64;
    let m = ops::mix(&[s, 0, 0, 0x5EA_1A4D]);
    println!("mix {m}");
    let mut rng = ops::Rng::new(m);
    println!("rng {} {} {}", rng.next_u64(), rng.f64(), rng.normal());
    let mut rng = ops::Rng::new(m);
    let big = ops::smooth_noise(&mut rng, 512, 16.384, 2.5, 4, 0.55);
    println!("big {:?} {:?} {:?}", big[0], big[1000], big[200000]);
    println!("fbm {:?} {:?}", ops::fbm(s ^ 0x57A1, 123.5, -77.25, 600.0, 2), ops::perlin(7, -3.3, 9.9));
    let land: Vec<bool> = (0..512 * 512).map(|c| big[c] > 0.0).collect();
    let d = ops::distance(&land, 512);
    println!("dist {:?} {:?} {}", d[1000], d[200000], d.iter().sum::<f64>());
    let g = ops::gaussian(&big, 512, 7.0);
    println!("gauss {:?} {:?}", g[1000], g[200000]);
    let mut v = big.clone();
    println!("pct {:?}", ops::percentile(&mut v, 0.3));
}

/// Columns on `threads` threads at once (each its own share of the bench's points), and `threads` (at most 8) tiles
/// built at once on a fresh world.
pub fn bench_threads(seed: i64, warm: usize, threads: usize) -> Result<(), Box<dyn Error>> {
    let world = continents::world(seed);
    world.home();
    let points: Vec<_> = [(-15504, -1296), (14050, 1100), (10592, -19744)]
        .into_iter()
        .flat_map(|(x, z)| (-64..64).flat_map(move |i| (-64..64).map(move |j| (x + i * 4, z + j * 4))))
        .collect();
    for &(x, z) in &points {
        black_box(world.column(x, z));
    }
    for _ in 0..3 {
        let start = Instant::now();
        std::thread::scope(|s| {
            for t in 0..threads {
                let (world, points) = (&world, &points);
                s.spawn(move || {
                    for &(x, z) in points.iter().cycle().skip(t * 977).take(warm / threads) {
                        black_box(world.column(black_box(x), black_box(z)));
                    }
                });
            }
        });
        let secs = start.elapsed().as_secs_f64();
        let n = (warm / threads * threads) as f64;
        println!("{threads} threads: {:.1} ns/column wall ({:.0} columns/s)", secs * 1e9 / n, n / secs);
    }
    for _ in 0..3 {
        let start = Instant::now();
        std::thread::scope(|s| {
            for t in 0..threads {
                let (world, points) = (&world, &points);
                s.spawn(move || {
                    for &(x, z) in points.iter().cycle().skip(t * 977).take(warm / threads) {
                        let (px, pz) = world.map_point(black_box(x), black_box(z));
                        black_box(world.base_at_map(px, pz));
                    }
                });
            }
        });
        let secs = start.elapsed().as_secs_f64();
        let n = (warm / threads * threads) as f64;
        println!("{threads} threads, base: {:.1} ns/column wall ({:.0} columns/s)", secs * 1e9 / n, n / secs);
    }
    let fresh = continents::world(seed + 1);
    let n = threads.min(8);
    let start = Instant::now();
    std::thread::scope(|s| {
        for tz in 0..n {
            let fresh = &fresh;
            s.spawn(move || black_box(fresh.tile(5, tz as i32)));
        }
    });
    let ms = start.elapsed().as_secs_f64() * 1e3;
    println!("{n} tiles at once on {n} threads: {ms:.0} ms wall ({:.0} ms a tile)", ms / n as f64);
    Ok(())
}
