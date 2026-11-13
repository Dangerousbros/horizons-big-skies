//! Run the pinned Horizon generator's exact far-grid path against a prepared resource directory.
use horizon_core::ranges_continents;
use horizon_world::worldgen::generator::{GeneratorData, OverworldGenerator};
use serde_json::json;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    time::Instant,
};

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut args = std::env::args_os().skip(1);
    let resources = PathBuf::from(args.next().ok_or("usage: ranges_lod <prepared resources> [warm|cold]")?);
    let warm = args.next().is_some_and(|x| x == "warm");
    let seed = 20261112;
    let registry = Box::leak(Box::new(horizon_world::level::data::load_registry(&resources)?));
    let data = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let stem = json!({"type":"minecraft:overworld","generator":{"type":"minecraft:noise",
        "settings":"ranges:continents","biome_source":{"type":"minecraft:multi_noise","preset":"minecraft:overworld"}}});
    let generator = OverworldGenerator::for_world_with_settings(
        data, seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem),
    )?;
    ranges_continents::world(seed).home();
    let mut worker = generator.worker();
    for (name, x, z, width, approximate) in [
        ("home", 0, 0, 4, false),
        ("mountain", -21999, -13745, 8, false),
        ("mountain-wide", -21999, -13745, 32, true),
        ("hot", -4772, 24306, 16, false),
        ("savanna", 21739, 9675, 16, false),
        ("sea", 14353, 545, 16, false),
    ] {
        let mut hash = DefaultHasher::new();
        let mut elapsed = 0.0;
        for dz in -1..2 {
            for dx in -1..2 {
                let (px, pz) = (x + dx * 16 * width, z + dz * 16 * width);
                if warm {
                    worker.lod_grid(px, pz, width, 16, approximate)?;
                }
                let start = Instant::now();
                let grid = worker.lod_grid(px, pz, width, 16, approximate)?;
                elapsed += start.elapsed().as_secs_f64();
                format!("{grid:?}").hash(&mut hash);
            }
        }
        println!("{name} {:.3} ms/grid hash {:016x}", elapsed * 1000.0 / 9.0, hash.finish());
    }
    Ok(())
}
