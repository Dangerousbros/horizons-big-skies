use crate::continents::{self, Column, DRY};
use std::{error::Error, fs::File, io::BufWriter, path::Path, str::FromStr};

#[derive(Clone, Copy)]
pub enum Mode {
    Shade,
    Climate,
    Slope,
    Contours,
    Lakes,
    /// The rivers' beds by what they are made of, and the washes.
    Rivers,
    /// Each river basin in its own colour, the water over it.
    Basins,
}

impl FromStr for Mode {
    type Err = ();

    fn from_str(mode: &str) -> Result<Self, Self::Err> {
        match mode {
            "shade" => Ok(Self::Shade),
            "climate" => Ok(Self::Climate),
            "slope" => Ok(Self::Slope),
            "contours" => Ok(Self::Contours),
            "lakes" => Ok(Self::Lakes),
            "rivers" => Ok(Self::Rivers),
            "basins" => Ok(Self::Basins),
            _ => Err(()),
        }
    }
}

pub fn ground(c: Column) -> f64 {
    f64::from(c.ground.min(c.floor).max(c.bank))
}

pub fn surface(c: Column) -> f64 {
    ground(c).max(63.0).max(f64::from(c.water))
}

pub fn view(seed: i64, cx: f64, cz: f64, size: f64, step: f64, out: &Path, mode: Mode) -> Result<(), Box<dyn Error>> {
    let n = (size / step).floor();
    let (x0, z0) = (cx - size / 2.0, cz - size / 2.0);
    let (x1, z1) = (x0 + (n - 1.0) * step, z0 + (n - 1.0) * step);
    let valid_coord = |p: f64| (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&p);
    if step <= 0.0 || !(1.0..=4096.0).contains(&n) || ![x0, z0, x1, z1].into_iter().all(valid_coord) {
        return Err("view requires valid coordinates and 1–4096 pixels per side at a positive step".into());
    }
    let world = continents::world(seed);
    let n = n as usize;
    let tarns = if matches!(mode, Mode::Lakes) {
        crate::lakes::sites(
            seed,
            &world,
            x0.floor() as i32,
            z0.floor() as i32,
            x1.ceil() as i32,
            z1.ceil() as i32,
        )
        .into_iter()
        .map(|t| {
            (
                (t.x.div_euclid(crate::lakes::SITE), t.z.div_euclid(crate::lakes::SITE)),
                t,
            )
        })
        .collect::<std::collections::HashMap<_, _>>()
    } else {
        Default::default()
    };
    let cols: Vec<_> = (0..n * n)
        .map(|k| {
            let x = (x0 + (k % n) as f64 * step) as i32;
            let z = (z0 + (k / n) as f64 * step) as i32;
            let mut c = world.column(x, z);
            let existing_lake = c.water > DRY && c.bottom == c.water - 48.0;
            let old_water = c.water;
            if let Some(tarn) = tarns.get(&(x.div_euclid(crate::lakes::SITE), z.div_euclid(crate::lakes::SITE))) {
                tarn.apply(x, z, &mut c);
            }
            (c, existing_lake, c.water != old_water)
        })
        .collect();
    // each column's basin (its mouth's cell, with the tile), for the basins view
    let basins: Vec<u64> = if matches!(mode, Mode::Basins) {
        (0..n * n)
            .map(|k| {
                let x = (x0 + (k % n) as f64 * step) as i32;
                let z = (z0 + (k / n) as f64 * step) as i32;
                let (mx, mz) = world.map_point(x, z);
                let size = continents::tile::SIZE;
                let (tx, tz) = (((mx + size / 2.0) / size).floor(), ((mz + size / 2.0) / size).floor());
                let cell = world.tile(tx as i32, tz as i32);
                let Some(tile) = cell.get() else { return 0 };
                let nn = continents::tile::N;
                let at = |v: f64| (v / continents::tile::CELL + (nn / 2) as f64).round().clamp(0.0, (nn - 1) as f64) as usize;
                let c = at(mz - tz * size) * nn + at(mx - tx * size);
                (u64::from(tile.basin[c]) << 16) ^ ((tx as i64 as u64) << 8) ^ (tz as i64 as u64)
            })
            .collect()
    } else {
        Vec::new()
    };
    let heights: Vec<_> = cols.iter().map(|&(c, _, _)| ground(c)).collect();
    let at = |i: usize, j: usize| heights[i.min(n - 1) * n + j.min(n - 1)];
    let mut img = Vec::with_capacity(n * n * 3);
    let (mut slope1, mut slope2) = (0, 0);
    for i in 0..n {
        for j in 0..n {
            let g = at(i, j);
            let (c, existing_lake, proposed_lake) = cols[i * n + j];
            let (right, left) = (at(i, j + 1), at(i, j.saturating_sub(1)));
            let (down, up) = (at(i + 1, j), at(i.saturating_sub(1), j));
            let (dx, dz) = ((right - left) / (2.0 * step), (down - up) / (2.0 * step));
            let steep = dx.hypot(dz);
            let rise = (right - g).abs().max((down - g).abs()) / step;
            slope1 += usize::from(rise > 0.8);
            slope2 += usize::from(rise > 1.5);
            // Light from the north-west, high.
            let shade = ((dx * 0.5 + 0.75 + dz * 0.5) / (1.0 + steep * steep).sqrt()).clamp(0.0, 1.0);
            let light = 0.35 + 0.85 * shade;
            let water = c.water > DRY && f64::from(c.water) > g;
            let rgb = if matches!(mode, Mode::Rivers) && water && c.bed != 0 && c.bottom != c.water - 48.0 {
                match c.bed {
                    continents::GRAVEL => [95.0, 120.0, 150.0],
                    continents::SAND => [90.0, 175.0, 190.0],
                    continents::CLAY => [130.0, 150.0, 200.0],
                    _ => [60.0, 85.0, 95.0],
                }
            } else if matches!(mode, Mode::Rivers) && c.wash {
                [230.0, 120.0, 40.0]
            } else if matches!(mode, Mode::Basins) && !water && g >= 63.0 {
                let h = basins[i * n + j].wrapping_mul(0x9E37_79B9_7F4A_7C15);
                // a hue of its own, fairly strong
                let hue = ((h >> 40) & 0xffff) as f64 / 65536.0 * 6.0;
                let x = 1.0 - (hue % 2.0 - 1.0).abs();
                let [r, g, b] = match hue as u32 {
                    0 => [1.0, x, 0.0],
                    1 => [x, 1.0, 0.0],
                    2 => [0.0, 1.0, x],
                    3 => [0.0, x, 1.0],
                    4 => [x, 0.0, 1.0],
                    _ => [1.0, 0.0, x],
                };
                [r, g, b].map(|v| (70.0 + 150.0 * v) * light)
            } else if proposed_lake {
                [213.0, 155.0, 64.0]
            } else if matches!(mode, Mode::Lakes) && water && existing_lake {
                [30.0, 225.0, 221.0]
            } else if g < 63.0 || water {
                let depth = if water { f64::from(c.water) - g } else { 63.0 - g };
                let t = 1.0 - (depth / 40.0).min(1.0);
                [40.0 + 40.0 * t, 110.0 + 80.0 * t, 170.0 + 50.0 * t]
            } else {
                match mode {
                    Mode::Shade | Mode::Lakes | Mode::Rivers | Mode::Basins => land(g, steep).map(|v| v * light),
                    Mode::Climate => {
                        let t = (f64::from(c.temperature) + 1.0) / 2.0;
                        let h = (f64::from(c.humidity) + 1.0) / 2.0;
                        [80.0 + 145.0 * t - 65.0 * h, 80.0 + 115.0 * h, 70.0 + 120.0 * (1.0 - t)].map(|v| v * light)
                    }
                    Mode::Slope => {
                        let t = (steep / 1.5).clamp(0.0, 1.0);
                        [45.0 + 210.0 * t, 145.0 - 95.0 * t, 100.0 - 70.0 * t]
                    }
                    Mode::Contours => {
                        let band = (g / 16.0).floor();
                        if [right, down].into_iter().any(|h| (h / 16.0).floor() != band) {
                            [49.0, 42.0, 33.0]
                        } else {
                            land(g, steep).map(|v| v * light * 0.65 + 57.0)
                        }
                    }
                }
            };
            img.extend(rgb.map(|v| v.clamp(0.0, 255.0) as u8));
        }
    }

    if matches!(mode, Mode::Lakes) {
        let mut tarns: Vec<_> = tarns.values().collect();
        tarns.sort_unstable_by_key(|tarn| (tarn.z, tarn.x));
        for tarn in tarns {
            let x = ((f64::from(tarn.x) - x0) / step).round() as i32;
            let z = ((f64::from(tarn.z) - z0) / step).round() as i32;
            if !(0..n as i32).contains(&x) || !(0..n as i32).contains(&z) {
                continue;
            }
            println!(
                "proposed tarn at {} {}: y {:.0}, diameter {:.0}",
                tarn.x,
                tarn.z,
                tarn.level,
                tarn.radius * 2.0
            );
            for dz in -3_i32..=3 {
                for dx in -3_i32..=3 {
                    let (x, z) = (x + dx, z + dz);
                    if dx.abs() + dz.abs() <= 3 && (0..n as i32).contains(&x) && (0..n as i32).contains(&z) {
                        let i = (z as usize * n + x as usize) * 3;
                        img[i..i + 3].copy_from_slice(&[255, 185, 53]);
                    }
                }
            }
        }
    }

    let mut png = png::Encoder::new(BufWriter::new(File::create(out)?), n as u32, n as u32);
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Eight);
    let mut writer = png.write_header()?;
    writer.write_image_data(&img)?;
    writer.finish()?;
    let lo = heights.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let pc = |c: usize| 100.0 * c as f64 / (n * n) as f64;
    println!(
        "wrote {}: {n}x{n}, ground y {lo:.0}..{hi:.0}, steeper than 0.8: {:.1}%, than 1.5: {:.1}%",
        out.display(),
        pc(slope1),
        pc(slope2)
    );
    Ok(())
}

fn land(g: f64, steep: f64) -> [f64; 3] {
    let h = g - 63.0;
    if h > 190.0 {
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
    }
}
