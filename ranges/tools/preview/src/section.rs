use crate::continents::{self, DRY, arch};
use std::{error::Error, fs::File, io::BufWriter, path::Path, sync::Arc};

const MIN_Y: i32 = -64;
const MAX_Y: i32 = 319;
const COLORS: [[u8; 3]; 4] = [[180, 211, 236], [130, 97, 70], [51, 127, 188], [217, 176, 121]];

pub fn render(
    world: &Arc<continents::World>,
    from: [f64; 2],
    to: [f64; 2],
    out: &Path,
    arches: bool,
) -> Result<(), Box<dyn Error>> {
    let delta = [to[0] - from[0], to[1] - from[1]];
    let length = delta[0].hypot(delta[1]);
    let valid = |p| (-30_000_000.0..=30_000_000.0).contains(&p);
    if !(1.0..=16_383.0).contains(&length) || !from.into_iter().chain(to).all(valid) {
        return Err("section needs a 1–16,383 block line within the world border".into());
    }
    let width = length.floor() as usize + 1;
    let height = (MAX_Y - MIN_Y + 1) as usize;
    let mut image = vec![0; width * height * 3];
    for i in 0..width {
        let t = i as f64 / length;
        let (x, z) = (from[0] + delta[0] * t, from[1] + delta[1] * t);
        let (bx, bz) = (x.floor() as i32, z.floor() as i32);
        let c = world.column(bx, bz);
        let a = arches.then(|| arch::near(world, bx, bz)).flatten();
        for y in MIN_Y..=MAX_Y {
            let by = f64::from(y) + 0.5;
            let (rock, opening) = a.map_or((false, false), |a| {
                (a.solid(x, by, z) > 0.0, a.opening(x, by, z) > 0.0)
            });
            // (and the column's undercut, carve.rs)
            let opening = opening || (by > f64::from(c.hollow[0]) && by < f64::from(c.hollow[1]));
            let color = if rock {
                3
            } else if by < f64::from(c.ground) && !opening {
                1
            } else if (c.water != DRY && y >= c.bottom.floor() as i32 && y < c.water.ceil() as i32)
                || (by < 63.0 && (c.ground < 63.0 || opening && (c.hollow[0] < 63.0 || a.is_some_and(|a| a.kind == arch::Kind::Sea))))
            {
                2
            } else {
                0
            };
            let offset = ((MAX_Y - y) as usize * width + i) * 3;
            image[offset..offset + 3].copy_from_slice(&COLORS[color]);
        }
    }
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(out)?), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&image)?;
    Ok(())
}

/// Search outwards until the current winner is closer than any centre outside the searched square.
pub fn nearest(world: &Arc<continents::World>, x: i32, z: i32) -> Option<arch::Arch> {
    if x.unsigned_abs() > 29_900_000 || z.unsigned_abs() > 29_900_000 {
        return None;
    }
    for r in [768, 1536, 3072, 6144, 12_288, 24_576, 49_152] {
        let dist = |a: &arch::Arch| (a.centre[0] - f64::from(x)).hypot(a.centre[1] - f64::from(z));
        let winner = arch::sites(world, x - r, z - r, x + r, z + r)
            .into_iter()
            .min_by(|a, b| dist(a).total_cmp(&dist(b)));
        if winner.is_some_and(|a| dist(&a) < f64::from(r)) {
            return winner;
        }
    }
    None
}

pub fn arch_line(a: arch::Arch) -> [[f64; 2]; 2] {
    let reach = (a.radius + a.thick + 24.0).ceil();
    [-reach, reach].map(|d| [a.centre[0] + d * a.dir[0], a.centre[1] + d * a.dir[1]])
}
