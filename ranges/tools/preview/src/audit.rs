//! Stage 6's variety audit (docs/status.md): a square of the world dumped for contact sheets (tools/audit.py): per
//! sample its ground, water, cover code, palette biome, grove share and undercut, as little-endian f32s after the
//! square's side in samples (an i32).
use crate::continents::{self, DRY, ecology, surface};
use std::{error::Error, fs::File, io::Write, path::Path};

pub fn dump(seed: i64, x0: i32, z0: i32, size: i32, step: i32, out: &Path) -> Result<(), Box<dyn Error>> {
    let world = continents::world(seed);
    let n = size / step;
    let mut buf = Vec::with_capacity((n * n * 6 * 4 + 4) as usize);
    buf.extend_from_slice(&n.to_le_bytes());
    for j in 0..n {
        for i in 0..n {
            let (x, z) = (x0 + i * step, z0 + j * step);
            let c = world.column(x, z);
            let land = c.water == DRY && c.ground >= 63.0;
            let cover = if land { surface::land_cover(&world, x, z) as f32 } else { -2.0 };
            let biome = ecology::surface(&world, x, z, &c).map_or(-1.0, |b| b as f32);
            let grove = if land { ecology::stand(&world, x, z).grove } else { 0.0 };
            let hollow = if c.hollow[0] < c.hollow[1] { 1.0f32 } else { 0.0 };
            for v in [c.ground, c.water, cover, biome, grove, hollow] {
                buf.extend_from_slice(&v.to_le_bytes());
            }
        }
    }
    File::create(out)?.write_all(&buf)?;
    Ok(())
}
