//! Hashes of vanilla overworld chunks, generated and decorated by the game's own generator with no window and no
//! saves, to compare a Ranges build against the unmodded pinned build (docs/features-proof.md).
//!
//! vanilla_hash <client resource dir> [seed]
//!
//! Build it in a staged Horizon (with or without Ranges applied), as tools/probe/ranges_probe.rs says:
//!   copy this file to stage/crates/horizon-world/examples/vanilla_hash.rs, then (through vcvars)
//!   cargo build --offline --locked --profile fast -p horizon-world --example vanilla_hash
//! Each line is a chunk: its position, the hash of its blocks (every y) and the hash of its biomes' names, after the
//! 3x3 region about it was generated and the chunk decorated.
use horizon_core::position::ChunkPos;
use horizon_world::{
    DATA_VERSION,
    nbt::Tag,
    registry::BlockRegistry,
    worldgen::generator::{GeneratorData, GeneratorWorker, OverworldGenerator, ProtoChunk},
};
use serde_json::Value;
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    sync::Arc,
};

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

/// The chunks compared: spread over 8 km about the origin, land and sea.
pub fn spots() -> Vec<ChunkPos> {
    (0..24).map(|k: i32| ChunkPos::new((k * 977 % 500) - 250, (k * 613 % 500) - 250)).collect()
}

/// The decorated chunk at `centre`: its blocks' hash and its biomes' hash.
pub fn chunk_hash(worker: &mut GeneratorWorker, data: &GeneratorData, centre: ChunkPos) -> Result<(u64, u64), Error> {
    let mut region: Vec<ProtoChunk> = Vec::new();
    for dz in -1..=1 {
        for dx in -1..=1 {
            region.push(worker.generate_proto(ChunkPos::new(centre.x + dx, centre.z + dz))?);
        }
    }
    let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
    worker.decorate(&mut region)?;
    let c = &region[4];
    let (min, height) = (c.terrain.min_y(), c.terrain.height());
    let mut blocks = DefaultHasher::new();
    for y in min..min + height {
        for z in 0..16 {
            for x in 0..16 {
                c.terrain.block(x, y, z).0.hash(&mut blocks);
            }
        }
    }
    let mut biomes = DefaultHasher::new();
    let names = data.biome_names();
    let (q0, q1) = c.biomes().quart_range();
    for qy in q0..=q1 {
        for qz in 0..4 {
            for qx in 0..4 {
                let id = c.biomes().noise_biome([centre.x * 4 + qx, qy, centre.z * 4 + qz]);
                names[id.0 as usize].hash(&mut biomes);
            }
        }
    }
    Ok((blocks.finish(), biomes.finish()))
}

#[allow(dead_code)]
fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args.get(2).map_or(20261112, |s| s.parse().unwrap());
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry(resources)?)?;
    let generator = OverworldGenerator::for_dimension(data.clone(), seed, "minecraft:normal", "minecraft:overworld")?;
    let mut worker = generator.worker();
    for pos in spots() {
        let (b, n) = chunk_hash(&mut worker, &data, pos)?;
        println!("{} {} {b:016x} {n:016x}", pos.x, pos.z);
    }
    Ok(())
}
