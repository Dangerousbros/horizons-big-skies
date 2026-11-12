//! Ranges' map, previewed without the game: the ground the Continents map gives a stretch of world, hillshaded, with
//! its water, as a PPM image; or the places worth looking at.
//!
//!     ranges-preview view SEED X Z SIZE STEP OUT.ppm     (X Z: the centre, world blocks; one pixel a STEP blocks)
//!     ranges-preview find SEED RADIUS                      (highest ground, coasts with cliffs, near the origin)
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize| a[i].parse::<f64>().expect("a number");
    match a.get(1).map(String::as_str) {
        Some("view") => view(num(2) as i64, num(3), num(4), num(5), num(6), &a[7]),
        Some("find") => find(num(2) as i64, num(3)),
        Some("col") => {
            let world = continents::world(num(2) as i64);
            for k in (3..a.len()).step_by(2) {
                let c = world.column(num(k) as i32, num(k + 1) as i32);
                println!("{} {} ground {:.1} water {:.1} t {:.2} h {:.2}", a[k], a[k + 1], c.ground, c.water, c.temperature, c.humidity);
            }
        }
        _ => eprintln!("ranges-preview view SEED X Z SIZE STEP OUT.ppm | find SEED RADIUS"),
    }
}

fn view(seed: i64, cx: f64, cz: f64, size: f64, step: f64, out: &str) {
    let world = continents::world(seed);
    let n = (size / step) as usize;
    let x0 = cx - size / 2.0;
    let z0 = cz - size / 2.0;
    let cols: Vec<continents::Column> = (0..n * n)
        .map(|k| world.column((x0 + (k % n) as f64 * step) as i32, (z0 + (k / n) as f64 * step) as i32))
        .collect();
    // the ground as the world will have it: cut down to a river's floor, built up to its banks
    let ground: Vec<f64> = cols
        .iter()
        .map(|c| {
            let mut g = c.ground as f64;
            if c.floor < f32::MAX {
                g = g.min(c.floor as f64);
            }
            g.max(c.bank as f64)
        })
        .collect();
    let at = |i: usize, j: usize| ground[i.min(n - 1) * n + j.min(n - 1)];
    let mut img = Vec::with_capacity(n * n * 3);
    for i in 0..n {
        for j in 0..n {
            let g = at(i, j);
            let c = &cols[i * n + j];
            let (dx, dz) = ((at(i, j + 1) - at(i, j.saturating_sub(1))) / (2.0 * step), (at(i + 1, j) - at(i.saturating_sub(1), j)) / (2.0 * step));
            // light from the north-west, high
            let (nx, ny, nz) = (-dx, 1.0, -dz);
            let len = (nx * nx + ny * ny + nz * nz).sqrt();
            let shade = ((nx * -0.5 + ny * 0.75 + nz * -0.5) / len).clamp(0.0, 1.0);
            let water = c.water > continents::DRY && (c.water as f64) > g;
            let rgb: [f64; 3] = if g < 63.0 || water {
                let depth = if water { c.water as f64 - g } else { 63.0 - g };
                let t = (depth / 40.0).min(1.0);
                [40.0 + 40.0 * (1.0 - t), 110.0 + 80.0 * (1.0 - t), 170.0 + 50.0 * (1.0 - t)]
            } else {
                let h = g - 63.0;
                let steep = dx.hypot(dz);
                let base = if h > 190.0 {
                    [245.0, 245.0, 250.0]
                } else if steep > 1.0 {
                    [130.0, 125.0, 120.0]
                } else if h > 120.0 {
                    [140.0, 130.0, 115.0]
                } else if h < 3.0 {
                    [220.0, 205.0, 150.0]
                } else {
                    let t = h / 120.0;
                    [80.0 + 60.0 * t, 140.0 - 10.0 * t, 70.0 + 30.0 * t]
                };
                let s = 0.35 + 0.85 * shade;
                [base[0] * s, base[1] * s, base[2] * s]
            };
            img.extend(rgb.iter().map(|v| v.clamp(0.0, 255.0) as u8));
        }
    }
    let mut f = std::fs::File::create(out).expect("create");
    write!(f, "P6\n{n} {n}\n255\n").unwrap();
    f.write_all(&img).unwrap();
    let hi = ground.iter().cloned().fold(f64::MIN, f64::max);
    let lo = ground.iter().cloned().fold(f64::MAX, f64::min);
    let steep = (0..n * n)
        .filter(|&k| {
            let (i, j) = (k / n, k % n);
            (at(i, j + 1) - at(i, j)).abs().max((at(i + 1, j) - at(i, j)).abs()) / step > 1.5
        })
        .count();
    let slope1 = (0..n * n)
        .filter(|&k| {
            let (i, j) = (k / n, k % n);
            (at(i, j + 1) - at(i, j)).abs().max((at(i + 1, j) - at(i, j)).abs()) / step > 0.8
        })
        .count();
    let pc = |c: usize| 100.0 * c as f64 / (n * n) as f64;
    println!("wrote {out}: {n}x{n}, ground y {lo:.0}..{hi:.0}, steeper than 0.8: {:.1}%, than 1.5: {:.1}%", pc(slope1), pc(steep));
}

fn find(seed: i64, radius: f64) {
    let world = continents::world(seed);
    let step = 64.0;
    let n = (2.0 * radius / step) as i64;
    let mut high = (f32::MIN, 0, 0);
    let mut coasts = Vec::new();
    let mut plateaus = Vec::new();
    let mut peaks = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let (x, z) = ((-radius + j as f64 * step) as i32, (-radius + i as f64 * step) as i32);
            let c = world.column(x, z);
            if c.ground > high.0 {
                high = (c.ground, x, z);
            }
            let (mx, mz) = world.map_point(x, z);
            if continents::landform::plateau_region(seed as u64, mx, mz) > 0.8
                && (100.0..220.0).contains(&c.ground)
                && (-0.3..0.35).contains(&c.temperature)
                && plateaus.len() < 400
            {
                plateaus.push((x, z));
            }
            let mild = (-0.3..0.35).contains(&c.temperature) && c.humidity < 0.3;
            if c.ground > 230.0 && mild && peaks.len() < 400 {
                peaks.push((x, z, c.ground as i32));
            }
            if mild && (75.0..95.0).contains(&c.ground) && world.column(x + 40, z).ground < 62.0 && coasts.len() < 400 {
                coasts.push((x, z));
            }
        }
    }
    println!("highest ground y {:.0} at {} {}", high.0, high.1, high.2);
    let pick: Vec<_> = coasts.iter().step_by((coasts.len() / 6).max(1)).collect();
    println!("coast points: {pick:?}");
    let pick: Vec<_> = plateaus.iter().step_by((plateaus.len() / 6).max(1)).collect();
    println!("plateau points: {pick:?}");
    let pick: Vec<_> = peaks.iter().step_by((peaks.len() / 6).max(1)).collect();
    println!("mild peaks: {pick:?}");
}
