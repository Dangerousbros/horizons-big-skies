#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{
    World,
    arch::{self, SITE},
};
use std::{hint::black_box, sync::Arc, time::Instant};

fn measure(n: usize, mut sample: impl FnMut(usize)) -> f64 {
    let start = Instant::now();
    for i in 0..n {
        sample(i);
    }
    start.elapsed().as_secs_f64() * 1e9 / n as f64
}

fn field(world: &Arc<World>, x: i32, y: i32, z: i32, solid: bool) -> f32 {
    let Some(a) = arch::near(world, x, z) else {
        return if solid { -64.0 } else { 64.0 };
    };
    let (x, y, z) = (f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5);
    let density = if solid { a.solid(x, y, z) } else { -a.opening(x, y, z) };
    (density / 8.0).clamp(-64.0, 64.0) as f32
}

fn main() {
    for seed in [20261112_i64, 42, -7] {
        let world = continents::world(seed);
        world.home();
        let cells = 40;
        let site = measure((cells * cells) as usize, |i| {
            let x = i as i32 % cells - cells / 2;
            let z = i as i32 / cells - cells / 2;
            black_box(arch::site(&world, black_box(x), black_box(z)));
        });
        let a = arch::sites(&world, -20_000, -20_000, 20_000, 20_000)
            .into_iter()
            .min_by(|a, b| {
                a.centre[0]
                    .hypot(a.centre[1])
                    .total_cmp(&b.centre[0].hypot(b.centre[1]))
            })
            .expect("arch in the sampled area");
        let x = a.centre[0].floor() as i32;
        let z = a.centre[1].floor() as i32;
        let y = (a.base + a.radius * 0.5).floor() as i32;
        let (fx, fz) = (-20_000..20_000)
            .step_by(SITE as usize)
            .map(|x| (x, z))
            .find(|&(x, z)| arch::near(&world, x, z).is_none())
            .unwrap();
        black_box(arch::near(&world, x, z));
        let n = 1_000_000;
        let solid = measure(n, |i| {
            black_box(a.solid(black_box(f64::from(x)), f64::from(y + (i % 3) as i32), f64::from(z)));
        });
        let opening = measure(n, |i| {
            black_box(a.opening(black_box(f64::from(x)), f64::from(y + (i % 3) as i32), f64::from(z)));
        });
        let outside = measure(n, |i| {
            black_box(a.solid(
                black_box(f64::from(x + SITE)),
                f64::from(y + (i % 3) as i32),
                f64::from(z),
            ));
        });
        let outside_open = measure(n, |i| {
            black_box(a.opening(
                black_box(f64::from(x + SITE)),
                f64::from(y + (i % 3) as i32),
                f64::from(z),
            ));
        });
        println!("seed {seed} near {x} {z}, empty {fx} {fz}: site {site:.1} ns");
        println!("  direct: solid {solid:.1}, opening {opening:.1}; outside {outside:.1}, {outside_open:.1} ns");
        for (label, x, z) in [("near", x, z), ("empty", fx, fz)] {
            let solid = measure(n, |i| {
                black_box(field(&world, black_box(x), y + (i % 3) as i32, z, true));
            });
            let opening = measure(n, |i| {
                black_box(field(&world, black_box(x), y + (i % 3) as i32, z, false));
            });
            let column = measure(4000, |_| {
                for y in -64..320 {
                    black_box(field(&world, black_box(x), y, z, true));
                    black_box(field(&world, black_box(x), y, z, false));
                }
            });
            println!(
                "  {label}: solid {solid:.1} ns, opening {opening:.1} ns; 384 high {:.2} us",
                column / 1e3
            );
        }
    }
}
