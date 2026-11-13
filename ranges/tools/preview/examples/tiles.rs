#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::tile::generate;
use std::{hint::black_box, thread, time::Instant};

fn main() {
    let parallelism = thread::available_parallelism().map_or(1, |n| n.get());
    println!("available logical CPUs: {parallelism}");
    let cases = [(20261112, 0, 0), (42, 1, -1), (-7_i64 as u64, -2, 3)];
    let start = Instant::now();
    for (seed, x, z) in cases {
        let now = Instant::now();
        black_box(generate(seed, x, z));
        println!("tile {x:2} {z:2}: {:.3} s", now.elapsed().as_secs_f64());
    }
    println!("sequential: {:.3} s", start.elapsed().as_secs_f64());
    let start = Instant::now();
    thread::scope(|scope| {
        for (seed, x, z) in cases {
            scope.spawn(move || {
                black_box(generate(seed, x, z));
            });
        }
    });
    println!("concurrent: {:.3} s", start.elapsed().as_secs_f64());
}
