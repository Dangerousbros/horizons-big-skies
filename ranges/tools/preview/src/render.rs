use crate::continents::{self, Column, DRY};
use std::{error::Error, fs::File, io::BufWriter, path::Path, str::FromStr};

#[derive(Clone, Copy)]
pub enum Mode {
    Shade,
    Climate,
    Slope,
    Contours,
}

impl FromStr for Mode {
    type Err = ();

    fn from_str(mode: &str) -> Result<Self, Self::Err> {
        match mode {
            "shade" => Ok(Self::Shade),
            "climate" => Ok(Self::Climate),
            "slope" => Ok(Self::Slope),
            "contours" => Ok(Self::Contours),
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
    let cols: Vec<_> = (0..n * n)
        .map(|k| world.column((x0 + (k % n) as f64 * step) as i32, (z0 + (k / n) as f64 * step) as i32))
        .collect();
    let heights: Vec<_> = cols.iter().copied().map(ground).collect();
    let at = |i: usize, j: usize| heights[i.min(n - 1) * n + j.min(n - 1)];
    let mut img = Vec::with_capacity(n * n * 3);
    let (mut slope1, mut slope2) = (0, 0);
    for i in 0..n {
        for j in 0..n {
            let g = at(i, j);
            let c = cols[i * n + j];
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
            let rgb = if g < 63.0 || water {
                let depth = if water { f64::from(c.water) - g } else { 63.0 - g };
                let t = 1.0 - (depth / 40.0).min(1.0);
                [40.0 + 40.0 * t, 110.0 + 80.0 * t, 170.0 + 50.0 * t]
            } else {
                match mode {
                    Mode::Shade => land(g, steep).map(|v| v * light),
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
