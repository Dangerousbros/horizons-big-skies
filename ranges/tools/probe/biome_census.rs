//! Mushroom fields in a vanilla world and in a Continents world of the same seed (after playtest 40: Ranges' islands
//! had left none): the biome at the sea's surface every STEP blocks within R of 0 0, by the game's own generator; the
//! mushroom fields' points, their patches (points joined side by side or corner to corner) and the patches' size.
//!
//! biome_census <client resource dir> [seed] [R] [step]
//!
//! Copy this to stage/crates/horizon-world/examples/, then (through vcvars)
//!   cargo build --offline --locked --profile fast -p horizon-world --example biome_census
use horizon_world::worldgen::generator::{GeneratorData, OverworldGenerator};
use serde_json::json;
use std::{path::Path, sync::Arc};

type Error = Box<dyn std::error::Error + Send + Sync>;

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args.get(2).map_or(20261112, |s| s.parse().unwrap());
    let r: i32 = args.get(3).map_or(7000, |s| s.parse().unwrap());
    let step: i32 = args.get(4).map_or(32, |s| s.parse().unwrap());
    let registry = registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let n = (2 * r / step) as usize;
    for (name, settings) in [("vanilla", "minecraft:overworld"), ("Continents", "ranges:continents")] {
        let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
            "settings": settings, "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
        let g = OverworldGenerator::for_world_with_settings(data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?;
        let mut w = g.worker();
        let mut quarts = Vec::with_capacity(n * n);
        for j in 0..n {
            for i in 0..n {
                let (x, z) = (-r + i as i32 * step, -r + j as i32 * step);
                quarts.push([x >> 2, 64 >> 2, z >> 2]);
            }
        }
        let names = w.noise_biomes(&quarts);
        let hit: Vec<bool> = names.iter().map(|b| b.as_deref().is_some_and(|b| b.ends_with("mushroom_fields"))).collect();
        let points = hit.iter().filter(|&&h| h).count();
        let mut seen = vec![false; n * n];
        let mut patches = Vec::new();
        for s in 0..n * n {
            if !hit[s] || seen[s] {
                continue;
            }
            seen[s] = true;
            let mut stack = vec![s];
            let (mut k, mut sx, mut sz) = (0usize, 0i64, 0i64);
            while let Some(p) = stack.pop() {
                k += 1;
                let (i, j) = ((p % n) as i64, (p / n) as i64);
                sx += i;
                sz += j;
                for dj in -1..=1i64 {
                    for di in -1..=1i64 {
                        let (a, b) = (i + di, j + dj);
                        if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                            continue;
                        }
                        let q = b as usize * n + a as usize;
                        if hit[q] && !seen[q] {
                            seen[q] = true;
                            stack.push(q);
                        }
                    }
                }
            }
            let (cx, cz) = (-r as i64 + sx * step as i64 / k as i64, -r as i64 + sz * step as i64 / k as i64);
            patches.push((k * (step * step) as usize, cx, cz));
        }
        let km2 = (2.0 * r as f64).powi(2) / 1e6;
        println!(
            "{name}: {points} of {} points mushroom fields ({:.3}%), {} patches in {km2:.0} km2 ({:.2} per 100 km2)",
            n * n,
            100.0 * points as f64 / (n * n) as f64,
            patches.len(),
            100.0 * patches.len() as f64 / km2
        );
        for (a, x, z) in &patches {
            println!("  {a} m2 about {x} {z}");
        }
    }
    Ok(())
}

fn registry(resources: &Path) -> Result<&'static horizon_world::registry::BlockRegistry, Error> {
    use horizon_world::{DATA_VERSION, nbt::Tag, registry::BlockRegistry};
    use serde_json::Value;
    fn tag(v: &Value) -> Tag {
        match v {
            Value::String(s) => Tag::String(s.as_str().into()),
            Value::Number(n) => Tag::Int(n.as_i64().unwrap() as i32),
            Value::Array(a) => Tag::List(a.iter().map(tag).collect()),
            Value::Object(o) => Tag::Compound(o.iter().map(|(k, v)| (k.as_str().into(), tag(v))).collect()),
            _ => panic!("invalid registry metadata"),
        }
    }
    let facts: Value = serde_json::from_str(&std::fs::read_to_string(resources.join("facts.json"))?)?;
    let registry = BlockRegistry::from_nbt(&Tag::compound([
        ("DataVersion", Tag::Int(DATA_VERSION)),
        ("states", Tag::List(facts["states"].as_array().unwrap().iter().map(|v| tag(&v[4])).collect())),
        ("defaults", tag(&facts["defaults"])),
    ]))?;
    Ok(Box::leak(Box::new(registry)))
}
