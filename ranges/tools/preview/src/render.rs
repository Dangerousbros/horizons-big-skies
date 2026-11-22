use crate::continents::{self, Column, DRY};
use std::{error::Error, fs::File, io::BufWriter, path::Path, str::FromStr};

#[derive(Clone, Copy)]
pub enum Mode {
    /// Hill shading coloured by height, sea blue and inland water cyan, as the Eulyxian renders
    /// (eulyxian-analysis/crop.py): comparable at a glance.
    Shade,
    Climate,
    Slope,
    Relief,
    /// Each stream's water by its level (light high, dark low), the land grey.
    Streams,
}

impl FromStr for Mode {
    type Err = ();

    fn from_str(mode: &str) -> Result<Self, Self::Err> {
        match mode {
            "shade" => Ok(Self::Shade),
            "climate" => Ok(Self::Climate),
            "slope" => Ok(Self::Slope),
            "relief" => Ok(Self::Relief),
            "streams" => Ok(Self::Streams),
            _ => Err(()),
        }
    }
}

/// The height of a column's surface as a heightmap gives it (the first y above its ground, after the stream's
/// channel is cut), and of its water's (the first y above it; 63 for the sea), as eulyxian-analysis/mca.py reads a
/// world: wet where water > ground.
pub fn heights(c: &Column) -> (f64, f64) {
    let g = if c.cut { f64::from(c.bottom).floor() } else { f64::from(c.ground).ceil() };
    let w = if c.water != DRY { f64::from(c.water) } else if g < 63.0 { 63.0 } else { f64::MIN };
    (g, w)
}

/// Columns over a square: n x n from (x0, z0) at `step`, sampled on all cores.
pub fn sample(world: &continents::World, x0: f64, z0: f64, n: usize, step: f64) -> Vec<Column> {
    let mut out = vec![Column::default(); n * n];
    let threads = std::thread::available_parallelism().map_or(4, |t| t.get());
    let rows = n.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (k, chunk) in out.chunks_mut(rows * n).enumerate() {
            scope.spawn(move || {
                for (i, c) in chunk.iter_mut().enumerate() {
                    let (row, col) = (k * rows + i / n, i % n);
                    let x = (x0 + col as f64 * step).floor() as i32;
                    let z = (z0 + row as f64 * step).floor() as i32;
                    *c = world.column(x, z);
                }
            });
        }
    });
    out
}

pub fn view(seed: i64, cx: f64, cz: f64, size: f64, step: f64, out: &Path, mode: Mode) -> Result<(), Box<dyn Error>> {
    let n = (size / step).floor();
    if step <= 0.0 || !(1.0..=8192.0).contains(&n) {
        return Err("view requires 1–8192 pixels per side at a positive step".into());
    }
    let n = n as usize;
    let world = continents::world(seed);
    let (x0, z0) = (cx - size / 2.0, cz - size / 2.0);
    let cols = sample(&world, x0, z0, n, step);
    let hw: Vec<(f64, f64)> = cols.iter().map(heights).collect();
    let mut rgb = vec![0u8; n * n * 3];
    for i in 0..n {
        for j in 0..n {
            let k = i * n + j;
            let c = &cols[k];
            let (g, w) = hw[k];
            let at = |a: usize, b: usize| hw[a.min(n - 1) * n + b.min(n - 1)].0;
            // numpy's gradient: central differences, per pixel, over the step
            let gx = (at(i, j + 1) - at(i, j.saturating_sub(1))) / (if j == 0 || j == n - 1 { 1.0 } else { 2.0 });
            let gz = (at(i + 1, j) - at(i.saturating_sub(1), j)) / (if i == 0 || i == n - 1 { 1.0 } else { 2.0 });
            let px: [f64; 3] = match mode {
                Mode::Shade => {
                    let (gx, gz) = (gx / step, gz / step);
                    let (sh, h) = if step <= 2.0 {
                        ((0.75 + 0.5 * (-gx - gz)).clamp(0.25, 1.4), ((g - 63.0) / 200.0).clamp(0.0, 1.0))
                    } else {
                        ((0.6 + 0.9 * (-gx - gz)).clamp(0.0, 1.3), ((g - 40.0) / 260.0).clamp(0.0, 1.0))
                    };
                    let mut p = if step <= 2.0 {
                        [110.0 + 140.0 * h, 150.0 + 70.0 * h - 60.0 * h * h, 90.0 + 130.0 * h]
                    } else {
                        [90.0 + 150.0 * h, 140.0 + 60.0 * h - 40.0 * h * h, 70.0 + 120.0 * h]
                    };
                    for v in &mut p {
                        *v *= sh;
                    }
                    // contours every 16 blocks, close up
                    if step <= 2.0 {
                        let band = |v: f64| (v / 16.0).floor();
                        if band(g) != band(at(i.saturating_sub(1), j)) || band(g) != band(at(i, j.saturating_sub(1))) {
                            for v in &mut p {
                                *v *= 0.8;
                            }
                        }
                    }
                    if w > g {
                        p = if w <= 64.0 { [45.0, 95.0, 200.0] } else { [0.0, 220.0, 255.0] };
                    }
                    p
                }
                Mode::Climate => {
                    let t = (f64::from(c.temperature) + 1.0) / 2.0;
                    let h = (f64::from(c.humidity) + 1.0) / 2.0;
                    if w > g { [30.0, 50.0, 110.0] } else { [255.0 * t, 90.0 + 120.0 * h, 255.0 * (1.0 - t)] }
                }
                // the relief measure's classes (relief.rs): the slope over 16 blocks, flat under 3° (pale), rolling to
                // 15° (green), hilly to 30° (orange), steep (red)
                Mode::Relief => {
                    let o = (8.0 / step).round().max(1.0) as usize;
                    let d = 2.0 * o as f64 * step;
                    let sx = (at(i, j + o) - at(i, j.saturating_sub(o))) / d;
                    let sz = (at(i + o, j) - at(i.saturating_sub(o), j)) / d;
                    let deg = sx.hypot(sz).atan().to_degrees();
                    if w > g { [40.0, 80.0, 180.0] } else if deg < 3.0 { [235.0, 225.0, 150.0] } else if deg < 15.0 { [110.0, 180.0, 90.0] } else if deg < 30.0 { [220.0, 140.0, 60.0] } else { [170.0, 40.0, 40.0] }
                }
                Mode::Slope => {
                    let s = (gx.hypot(gz) / step).min(2.0) / 2.0;
                    if w > g { [40.0, 80.0, 180.0] } else { [255.0 * s, 255.0 * (1.0 - s), 60.0] }
                }
                Mode::Streams => {
                    if c.cut {
                        let l = ((f64::from(c.water) - 63.0) / 220.0).clamp(0.0, 1.0);
                        [40.0 + 200.0 * l, 80.0 + 160.0 * l, 255.0]
                    } else if w > g {
                        [20.0, 40.0, 110.0]
                    } else {
                        let v = 60.0 + 120.0 * ((g - 63.0) / 250.0).clamp(0.0, 1.0);
                        [v, v, v]
                    }
                }
            };
            for (o, v) in rgb[k * 3..k * 3 + 3].iter_mut().zip(px) {
                *o = v.clamp(0.0, 255.0) as u8;
            }
        }
    }
    write_png(out, n, n, &rgb)
}

pub fn write_png(out: &Path, w: usize, h: usize, rgb: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(out)?), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgb)?;
    Ok(())
}
