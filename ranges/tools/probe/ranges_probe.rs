//! A headless check of Ranges in the game's own generator, with no game window and no saves: builds a vanilla overworld generator, a Continents
//! one and a vanilla one again with the same seed in one process, and reports their biomes; then decorates chunks in
//! each Ranges biome and counts cherry and spruce logs.
//!
//! ranges_probe <client resource dir> [seed]
//!
//! Run from a staged Horizon with Ranges applied (horizon-mixins apply ... --out stage):
//!   copy this file to stage/crates/horizon-world/examples/ranges_probe.rs, then (through vcvars)
//!   cargo build --locked --profile fast -p horizon-world --example ranges_probe
//!   stage/target/fast/examples/ranges_probe.exe "<python ranges/make_world.py --print-resources>" 
use horizon_core::position::ChunkPos;
use horizon_world::{
    DATA_VERSION,
    nbt::Tag,
    registry::BlockRegistry,
    worldgen::generator::{GeneratorData, OverworldGenerator, ProtoChunk},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path, sync::Arc};

type Error = Box<dyn std::error::Error + Send + Sync>;

fn tag(v: &Value) -> Tag {
    match v {
        Value::String(s) => Tag::String(s.as_str().into()),
        Value::Number(n) => Tag::Int(n.as_i64().unwrap() as i32),
        Value::Array(a) => Tag::List(a.iter().map(tag).collect()),
        Value::Object(o) => Tag::Compound(o.iter().map(|(k, v)| (k.as_str().into(), tag(v))).collect()),
        _ => panic!("invalid registry metadata"),
    }
}
fn registry(resources: &Path) -> Result<&'static BlockRegistry, Error> {
    let facts: Value = serde_json::from_str(&fs::read_to_string(resources.join("facts.json"))?)?;
    let registry = BlockRegistry::from_nbt(&Tag::compound([
        ("DataVersion", Tag::Int(DATA_VERSION)),
        ("states", Tag::List(facts["states"].as_array().unwrap().iter().map(|v| tag(&v[4])).collect())),
        ("defaults", tag(&facts["defaults"])),
    ]))?;
    Ok(Box::leak(Box::new(registry)))
}

/// Biome names on a grid (every 256 blocks over ±R) at y 64, and where Ranges' own biomes are.
fn census(generator: &OverworldGenerator, radius: i32) -> (BTreeMap<String, usize>, Vec<(String, [i32; 2])>) {
    let mut worker = generator.worker();
    let mut quarts = Vec::new();
    for z in (-radius..=radius).step_by(256) {
        for x in (-radius..=radius).step_by(256) {
            quarts.push([x >> 2, 16, z >> 2]);
        }
    }
    let names = worker.noise_biomes(&quarts);
    let mut counts = BTreeMap::new();
    let mut ours = Vec::new();
    for (q, name) in quarts.iter().zip(names) {
        let name = name.unwrap_or_else(|| "?".into());
        if name.starts_with("ranges:") {
            ours.push((name.clone(), [q[0] << 2, q[2] << 2]));
        }
        *counts.entry(name).or_insert(0) += 1;
    }
    (counts, ours)
}

fn ranges_total(counts: &BTreeMap<String, usize>) -> usize {
    counts.iter().filter(|(k, _)| k.starts_with("ranges:")).map(|(_, n)| n).sum()
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args.get(2).map_or(20261112, |s| s.parse().unwrap());
    let registry = registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let vanilla = || OverworldGenerator::for_dimension(data.clone(), seed, "minecraft:normal", "minecraft:overworld");
    let radius = 8000;
    let cloned = ["forest", "flower_forest", "old_growth_birch_forest", "meadow"];

    let v1 = vanilla()?;
    let (counts, _) = census(&v1, radius);
    println!("vanilla first: {} biomes sampled, {} Ranges biomes", counts.values().sum::<usize>(), ranges_total(&counts));
    for b in cloned {
        println!("  minecraft:{b} {:?}", counts.get(&format!("minecraft:{b}")));
    }

    let cont = OverworldGenerator::for_world_with_settings(
        data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?;
    for (feature, error) in cont.unsupported_features() {
        if feature.contains("ranges") || feature.contains("cherry") || feature.contains("spruce") {
            println!("unsupported {feature}: {error}");
        }
    }
    let (counts, ours) = census(&cont, radius);
    println!("continents: {} samples", counts.values().sum::<usize>());
    if std::env::var_os("RANGES_PROBE_ALL").is_some() {
        let mut all: Vec<_> = counts.iter().collect();
        all.sort_by(|a, b| b.1.cmp(a.1));
        for (name, n) in all {
            println!("    {name} {n}");
        }
    }
    for b in cloned {
        println!("  ranges:{b} {:?}, minecraft:{b} {:?}",
            counts.get(&format!("ranges:{b}")), counts.get(&format!("minecraft:{b}")));
    }

    let v2 = vanilla()?;
    let (counts, _) = census(&v2, radius);
    println!("vanilla after: {} Ranges biomes", ranges_total(&counts));

    // decorate 3x3 regions in each Ranges biome, counting cherry and spruce logs in the decorated centre chunk
    let cherry = registry.default_state("minecraft:cherry_log").ok_or("no cherry_log")?;
    let spruce = registry.default_state("minecraft:spruce_log").ok_or("no spruce_log")?;
    let (mut placed, mut failed) = (0usize, 0usize);
    let mut worker = cont.worker();
    for b in cloned {
        let name = format!("ranges:{b}");
        let (mut chunks, mut cherries, mut spruces) = (0usize, 0usize, 0usize);
        // up to 20 places spread over the whole census, not one strip of it
        let here: Vec<[i32; 2]> = ours.iter().filter(|(n, _)| *n == name).map(|(_, p)| *p).collect();
        let stride = here.len().div_ceil(20).max(1);
        for [x, z] in here.iter().step_by(stride) {
            let centre = ChunkPos::new(x >> 4, z >> 4);
            let mut region: Vec<ProtoChunk> = Vec::new();
            for dz in -1..=1 {
                for dx in -1..=1 {
                    region.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
                }
            }
            let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
            let stats = worker.decorate(&mut region)?;
            placed += stats.placed;
            failed += stats.failed;
            let t = &region[4].terrain;
            for y in 50..250 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let s = t.block(lx, y, lz);
                        cherries += usize::from(s == cherry);
                        spruces += usize::from(s == spruce);
                    }
                }
            }
            chunks += 1;
        }
        println!("{name}: {chunks} chunks decorated, cherry logs {cherries}, spruce logs {spruces}");
    }
    println!("feature roots placed {placed}, failed {failed}");
    Ok(())
}
