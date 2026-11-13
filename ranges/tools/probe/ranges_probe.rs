//! A headless check of Ranges in the game's own generator, with no game window and no saves: builds a vanilla overworld generator, a Continents
//! one and a vanilla one again with the same seed in one process, and reports their biomes; then decorates chunks in
//! a Ranges forest and counts cherry logs.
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

/// Biome names on a grid (every 512 blocks over ±R) at y 64.
fn census(generator: &OverworldGenerator, radius: i32) -> (BTreeMap<String, usize>, Vec<[i32; 2]>) {
    let mut worker = generator.worker();
    let mut quarts = Vec::new();
    for z in (-radius..=radius).step_by(512) {
        for x in (-radius..=radius).step_by(512) {
            quarts.push([x >> 2, 16, z >> 2]);
        }
    }
    let names = worker.noise_biomes(&quarts);
    let mut counts = BTreeMap::new();
    let mut ours = Vec::new();
    for (q, name) in quarts.iter().zip(names) {
        let name = name.unwrap_or_else(|| "?".into());
        if name == "ranges:forest" {
            ours.push([q[0] << 2, q[2] << 2]);
        }
        *counts.entry(name).or_insert(0) += 1;
    }
    (counts, ours)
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
    let radius = 6000;

    let v1 = vanilla()?;
    let (counts, _) = census(&v1, radius);
    let ranges: usize = counts.iter().filter(|(k, _)| k.starts_with("ranges:")).map(|(_, n)| n).sum();
    println!("vanilla first: {} biomes sampled, {ranges} Ranges biomes, forest {:?}",
        counts.values().sum::<usize>(), counts.get("minecraft:forest"));

    let cont = OverworldGenerator::for_world_with_settings(
        data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?;
    for (feature, error) in cont.unsupported_features() {
        if feature.contains("ranges") || feature.contains("cherry") {
            println!("unsupported {feature}: {error}");
        }
    }
    let (counts, ours) = census(&cont, radius);
    println!("continents: ranges:forest {:?}, minecraft:forest {:?}, samples {}",
        counts.get("ranges:forest"), counts.get("minecraft:forest"), counts.values().sum::<usize>());

    let v2 = vanilla()?;
    let (counts, _) = census(&v2, radius);
    let ranges: usize = counts.iter().filter(|(k, _)| k.starts_with("ranges:")).map(|(_, n)| n).sum();
    println!("vanilla after: {ranges} Ranges biomes, forest {:?}", counts.get("minecraft:forest"));

    // decorate 3x3 regions in Ranges forests, counting cherry logs in each decorated centre chunk
    let cherry = registry.default_state("minecraft:cherry_log").ok_or("no cherry_log")?;
    let (mut logs, mut chunks, mut placed, mut failed) = (0usize, 0usize, 0usize, 0usize);
    let mut worker = cont.worker();
    for [x, z] in ours.iter().take(12) {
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
        let middle = &region[4];
        let t = &middle.terrain;
        let mut here = 0;
        for y in 60..200 {
            for lz in 0..16 {
                for lx in 0..16 {
                    if t.block(lx, y, lz) == cherry {
                        here += 1;
                    }
                }
            }
        }
        println!("chunk {:?} biome {} cherry logs {here}", centre, middle.biome_at(centre.x * 16 + 8, 70, centre.z * 16 + 8));
        logs += here;
        chunks += 1;
    }
    println!("decorated {chunks} Ranges forest chunks: {logs} cherry logs; feature roots placed {placed}, failed {failed}");
    Ok(())
}
