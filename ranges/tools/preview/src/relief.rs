//! `ranges-preview relief SEED [SEED ...]`: the land by slope class, over the middle 8 km of tile 0 0, every 8 blocks.
//! The slope is the ground's rise across 16 blocks (both ways), as an angle: flat (under 3°), rolling (3-15°), hilly
//! (15-30°) and steep (30° and over). Shown for all land, by height band, and as the share of 256-block windows that
//! mix the three kinds of ground (each of flat, rolling and hilly-or-steep 10% or more of the window's land).
use crate::continents::{DRY, World};

const R: i32 = 4000;
const STEP: i32 = 8;
const WINDOW: i32 = 256;
const EDGES: [f64; 3] = [3.0, 15.0, 30.0];
const BANDS: [(f32, f32, &str); 5] =
    [(63.0, 80.0, "63-80"), (80.0, 110.0, "80-110"), (110.0, 150.0, "110-150"), (150.0, 200.0, "150-200"), (200.0, 999.0, "200+")];

fn class(world: &World, x: i32, z: i32) -> Option<(usize, f32)> {
    let c = world.column(x, z);
    if c.water > DRY || c.ground < 63.5 {
        return None;
    }
    let g = |x: i32, z: i32| f64::from(world.column(x, z).ground);
    let (dx, dz) = ((g(x + 8, z) - g(x - 8, z)) / 16.0, (g(x, z + 8) - g(x, z - 8)) / 16.0);
    let deg = dx.hypot(dz).atan().to_degrees();
    Some((EDGES.iter().filter(|&&e| deg >= e).count(), c.ground))
}

pub fn run(seed: i64) {
    let world = crate::continents::world(seed);
    let n = (2 * R / STEP) as usize;
    let mut grid: Vec<Option<(usize, f32)>> = Vec::with_capacity(n * n);
    for j in 0..n {
        for i in 0..n {
            grid.push(class(&world, -R + i as i32 * STEP, -R + j as i32 * STEP));
        }
    }
    let mut all = [0usize; 4];
    let mut band = [[0usize; 4]; 5];
    for (k, g) in grid.iter().flatten().map(|&(k, g)| (k, g)) {
        all[k] += 1;
        if let Some(b) = BANDS.iter().position(|&(lo, hi, _)| g >= lo && g < hi) {
            band[b][k] += 1;
        }
    }
    let share = |c: &[usize; 4]| {
        let t = c.iter().sum::<usize>().max(1) as f64;
        c.map(|v| 100.0 * v as f64 / t)
    };
    let s = share(&all);
    println!("seed {seed}: land by slope over 16 blocks: flat {:.1}%, rolling {:.1}%, hilly {:.1}%, steep {:.1}%", s[0], s[1], s[2], s[3]);
    for (b, &(_, _, name)) in BANDS.iter().enumerate() {
        let s = share(&band[b]);
        let land = band[b].iter().sum::<usize>();
        println!("  {name:>8} ({:4.1}% of land): flat {:4.1}  rolling {:4.1}  hilly {:4.1}  steep {:4.1}",
            100.0 * land as f64 / all.iter().sum::<usize>().max(1) as f64, s[0], s[1], s[2], s[3]);
    }
    // the windows
    let w = (WINDOW / STEP) as usize;
    let (mut mixed, mut windows) = (0usize, 0usize);
    for wj in 0..n / w {
        for wi in 0..n / w {
            let mut c = [0usize; 4];
            for j in wj * w..(wj + 1) * w {
                for i in wi * w..(wi + 1) * w {
                    if let Some((k, _)) = grid[j * n + i] {
                        c[k] += 1;
                    }
                }
            }
            let land = c.iter().sum::<usize>();
            if land * 2 < w * w {
                continue;
            }
            windows += 1;
            let f = |v: usize| v * 10 >= land;
            if f(c[0]) && f(c[1]) && f(c[2] + c[3]) {
                mixed += 1;
            }
        }
    }
    println!("  256-block windows (half land or more) mixing flat, rolling and hilly/steep ground (10%+ each): {:.1}% of {windows}",
        100.0 * mixed as f64 / windows.max(1) as f64);
}
