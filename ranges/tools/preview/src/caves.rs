//! The caves offscreen (docs/caves-upper.md 7): sections and slices of the map's ground with the caves Ranges cuts in
//! it (continents::caves; the upper tier's spans, the deep tier's blocks), and a census of the upper tier's caves.
//! Vanilla's own caves are the engine's (its noise), so they are not drawn here: `cave_probe` sections the engine's
//! real chunks.

use crate::continents::{self, DRY, World, caves};
use crate::continents::caves::Kind;
use crate::continents::caves::upper::{halls, ice, karst, sea, table, tubes};
use std::{error::Error, fs::File, io::BufWriter, path::Path, sync::Arc};

const SKY: [u8; 3] = [196, 222, 240];
const WATER: [u8; 3] = [51, 110, 190];
const LAKE: [u8; 3] = [30, 150, 210];
const LAVA: [u8; 3] = [255, 120, 20];
const ICE: [u8; 3] = [170, 210, 240];

/// The colour of a block the caves made, by its kind and block.
fn cave_colour(block: &str, kind: Kind) -> [u8; 3] {
    let b = block.trim_start_matches("minecraft:");
    let b = b.split('[').next().unwrap_or(b);
    match b {
        "ice" => [195, 228, 250],
        "packed_ice" => [150, 190, 235],
        "blue_ice" => [90, 140, 230],
        "snow_block" | "snow" => [250, 250, 252],
        "sea_lantern" => [255, 245, 150],
        "air" => match kind {
            Kind::Karst => [250, 236, 160],
            Kind::Tube => [255, 170, 110],
            Kind::Hall => [205, 160, 240],
            Kind::Sea => [130, 230, 220],
            Kind::Ice => [235, 250, 255],
            Kind::Deep(_) => [140, 255, 140],
            _ => [255, 255, 255],
        },
        "water" => if kind == Kind::Table { LAKE } else { WATER },
        "lava" => LAVA,
        "magma_block" => [200, 70, 20],
        "basalt" | "smooth_basalt" => [70, 70, 76],
        "blackstone" => [40, 36, 44],
        "tuff" => [110, 112, 100],
        "grass_block" | "moss_block" => [90, 150, 60],
        "coarse_dirt" => [120, 90, 60],
        "sand" => [220, 205, 150],
        "gravel" | "cobblestone" | "andesite" | "mossy_cobblestone" => [140, 135, 128],
        "stone" => [118, 118, 118],
        _ => [160, 120, 200],
    }
}

/// The ground's colour at depth d under the map's surface.
fn ground_colour(y: i32, d: f64) -> [u8; 3] {
    if y < 4 {
        [72, 72, 82]
    } else if d < 4.0 {
        [130, 97, 70]
    } else {
        [150, 150, 150]
    }
}

/// One column's colours from y0 up to under y1 (index 0 is y0).
fn column(world: &Arc<World>, x: i32, z: i32, y0: i32, y1: i32) -> Vec<[u8; 3]> {
    let c = world.cached_column(x, z);
    let ground = f64::from(c.ground);
    let upper = caves::upper::column_blocks(world, x, z, y0, y1);
    let tunnel = ice::tunnel(world, x, z);
    let glacier = continents::glaciers::ice(world, x, z).0;
    (y0..y1)
        .map(|y| {
            let i = (y - y0) as usize;
            let by = f64::from(y) + 0.5;
            if let Some((b, k)) = upper[i] {
                return cave_colour(b, k);
            }
            if let Some((b, k)) = caves::block(world, x, y, z).filter(|_| y < 8) {
                return cave_colour(b, k);
            }
            if by < ground {
                return ground_colour(y, ground - by);
            }
            // the glacier, and its tunnel at its bed
            if glacier > 0.0 && by < ground + 1.0 + glacier {
                return if tunnel.is_some_and(|h| by < ground + 1.0 + h) { cave_colour("air", Kind::Ice) } else { ICE };
            }
            if (c.water != DRY && y >= c.bottom.floor() as i32 && y < c.water.ceil() as i32) || (by < 63.0 && c.ground < 63.0) {
                return WATER;
            }
            SKY
        })
        .collect()
}

fn write(out: &Path, width: usize, height: usize, image: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(out)?), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(image)?;
    Ok(())
}

/// A vertical section along the line from `from` to `to`, y0 up to y1, each block `scale` pixels.
pub fn section(world: &Arc<World>, from: [f64; 2], to: [f64; 2], (y0, y1): (i32, i32), scale: usize, out: &Path) -> Result<(), Box<dyn Error>> {
    let delta = [to[0] - from[0], to[1] - from[1]];
    let length = delta[0].hypot(delta[1]);
    if !(1.0..=4096.0).contains(&length) || y1 <= y0 {
        return Err("a caves section needs a 1–4,096 block line and y0 < y1".into());
    }
    let cols = length.floor() as usize + 1;
    let rows = (y1 - y0) as usize;
    let (w, h) = (cols * scale, rows * scale);
    let mut image = vec![0; w * h * 3];
    for i in 0..cols {
        let t = i as f64 / length;
        let (x, z) = ((from[0] + delta[0] * t).floor() as i32, (from[1] + delta[1] * t).floor() as i32);
        for (k, colour) in column(world, x, z, y0, y1).into_iter().enumerate() {
            let row = rows - 1 - k;
            for sy in 0..scale {
                for sx in 0..scale {
                    let o = ((row * scale + sy) * w + i * scale + sx) * 3;
                    image[o..o + 3].copy_from_slice(&colour);
                }
            }
        }
    }
    write(out, w, h, &image)
}

/// A horizontal slice at height y over x0 z0 .. x1 z1, each block `scale` pixels.
pub fn slice(world: &Arc<World>, y: i32, [x0, z0, x1, z1]: [i32; 4], scale: usize, out: &Path) -> Result<(), Box<dyn Error>> {
    if x1 <= x0 || z1 <= z0 || (x1 - x0) > 4096 || (z1 - z0) > 4096 {
        return Err("a slice needs x0 < x1, z0 < z1, at most 4,096 across".into());
    }
    let (cols, rows) = ((x1 - x0) as usize, (z1 - z0) as usize);
    let (w, h) = (cols * scale, rows * scale);
    let mut image = vec![0; w * h * 3];
    for j in 0..rows {
        for i in 0..cols {
            let colour = column(world, x0 + i as i32, z0 + j as i32, y, y + 1)[0];
            for sy in 0..scale {
                for sx in 0..scale {
                    let o = ((j * scale + sy) * w + i * scale + sx) * 3;
                    image[o..o + 3].copy_from_slice(&colour);
                }
            }
        }
    }
    write(out, w, h, &image)
}

/// The upper tier's caves over a square of the map, counted.
#[derive(Debug, Default)]
pub struct Census {
    pub area_km2: f64,
    /// The share of the land (ground over 64) in karst country.
    pub karst_share: f64,
    pub sinkholes: usize,
    pub karst_chambers: usize,
    pub tubes: usize,
    pub skylights: usize,
    pub halls: usize,
    pub sea_passages: usize,
    /// The share of the land with a lake level (some water within the table's reach).
    pub table_share: f64,
    /// Sinkholes' middles, tubes' starts and skylights, halls, sea passages' starts (for tours).
    pub places: Vec<(&'static str, i32, i32, i32)>,
}

pub fn census(world: &Arc<World>, [x0, z0, x1, z1]: [i32; 4]) -> Census {
    let mut c = Census { area_km2: f64::from(x1 - x0) * f64::from(z1 - z0) / 1e6, ..Default::default() };
    // karst and table share on a 32-block grid
    let (mut land, mut karst, mut tabled) = (0usize, 0usize, 0usize);
    for z in (z0..z1).step_by(32) {
        for x in (x0..x1).step_by(32) {
            let col = world.cached_column(x, z);
            if col.ground < 64.0 {
                continue;
            }
            land += 1;
            karst += usize::from(karst::province(world, x, z, &col) > 0.5);
            tabled += usize::from(table::lake_level(world, x, z).is_some());
        }
    }
    c.karst_share = karst as f64 / land.max(1) as f64;
    c.table_share = tabled as f64 / land.max(1) as f64;
    // sinkholes and chambers: their cells
    let near = |cell: i32, f: &mut dyn FnMut(i32, i32)| {
        for j in z0.div_euclid(cell)..=(z1 - 1).div_euclid(cell) {
            for i in x0.div_euclid(cell)..=(x1 - 1).div_euclid(cell) {
                f(i, j);
            }
        }
    };
    let (mx, mz, r) = ((x0 + x1) / 2, (z0 + z1) / 2, (x1 - x0).max(z1 - z0) / 2);
    near(karst::CHAMBER_CELL, &mut |i, j| c.karst_chambers += usize::from(karst::chamber_in(world, i, j).is_some()));
    near(karst::SINK_CELL, &mut |i, j| {
        if let Some(s) = karst::sink_in(world, i, j) {
            c.sinkholes += 1;
            c.places.push(("sinkhole", s.x as i32, s.ground as i32, s.z as i32));
        }
    });
    // tubes: every volcano's whose start lies in the square
    let mut seen = Vec::new();
    for z in (z0..z1).step_by(256) {
        for x in (x0..x1).step_by(256) {
            for t in tubes::tubes_near(world, x, z) {
                let p = t.pts[0];
                let key = (p[0] as i32, p[1] as i32);
                if seen.contains(&key) || p[0] < f64::from(x0) || p[0] >= f64::from(x1) || p[1] < f64::from(z0) || p[1] >= f64::from(z1) {
                    continue;
                }
                seen.push(key);
                c.tubes += 1;
                c.skylights += t.skylights.len();
                c.places.push(("tube", p[0] as i32, p[2] as i32, p[1] as i32));
                for &(i, _) in &t.skylights {
                    let q = t.pts[i];
                    c.places.push(("skylight", q[0] as i32, q[2] as i32, q[1] as i32));
                }
            }
        }
    }
    near(halls::CELL, &mut |i, j| {
        if let Some(h) = halls::hall_in(world, i, j) {
            c.halls += 1;
            c.places.push(("hall", h.x as i32, h.floor as i32, h.z as i32));
        }
    });
    // glacier caves: a 24-block grid, the first few
    let mut glaciers = 0;
    'ice: for z in (z0..z1).step_by(24) {
        for x in (x0..x1).step_by(24) {
            if ice::tunnel(world, x, z).is_some() {
                c.places.push(("glacier", x, world.cached_column(x, z).ground as i32, z));
                glaciers += 1;
                if glaciers >= 12 {
                    break 'ice;
                }
            }
        }
    }
    let mut sea_sites = Vec::new();
    sea::sites_near(world, mx, mz, r, &mut sea_sites);
    for s in &sea_sites {
        if s.min[0] >= x0 && s.min[0] < x1 && s.min[2] >= z0 && s.min[2] < z1 {
            c.sea_passages += 1;
            c.places.push(("sea", (s.min[0] + s.max[0]) / 2, 60, (s.min[2] + s.max[2]) / 2));
        }
    }
    c
}
