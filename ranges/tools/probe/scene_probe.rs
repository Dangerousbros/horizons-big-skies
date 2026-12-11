//! The blocks of a square of a Continents world as the game generates and decorates them, for walking-scale views
//! (tools/scene.py draws them obliquely): every column's blocks from its top down to 4 solid blocks into its ground
//! (air left out; ice and snow blocks not counted as ground), seed 20261112 unless given.
//!
//! scene_probe <client resource dir> SEED X0 Z0 SIZE > scene.txt
//!
//! Output: a line `palette NAME NAME ...`, then for each column `x z y:i y:i ...` (x z from X0 Z0, top first; i an
//! index into the palette).
//!
//! Copy this to stage/crates/horizon-world/examples/, then (through vcvars)
//!   cargo build --offline --locked --profile fast -p horizon-world --example scene_probe
use horizon_core::position::ChunkPos;
use horizon_world::worldgen::generator::{GeneratorData, OverworldGenerator, ProtoChunk};
use serde_json::json;
use std::{collections::HashMap, fmt::Write as _, path::Path, sync::Arc, time::Instant};

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Not ground: what stands on the ground or over it (the dump goes on through these).
fn loose(b: &str) -> bool {
    b.ends_with("air")
        || b.ends_with("leaves")
        || b.ends_with("_log")
        || b.ends_with("_wood")
        || b.ends_with("water")
        || b.ends_with("lava")
        || b.contains("grass")
        || b.contains("fern")
        || b.contains("flower")
        || b.contains("bush")
        || b.contains("vine")
        || b.contains("roots")
        || b.contains("mushroom")
        || b.ends_with("snow")
        || b.ends_with("carpet")
        || b.ends_with("button")
        || b.contains("sapling")
        || b.contains("petals")
        || b.contains("propagule")
        || b.ends_with("cane")
        || b.ends_with("kelp")
        || b.ends_with("kelp_plant")
        || b.contains("seagrass")
        // (a glacier's ice and snow: the dump goes on down to the rock under them)
        || b.ends_with("ice")
        || b == "snow_block"
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let seed: i64 = args[2].parse()?;
    let (x0, z0, size): (i32, i32, i32) = (args[3].parse()?, args[4].parse()?, args[5].parse()?);
    let registry = load_registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let cont = OverworldGenerator::for_world_with_settings(
        data.clone(), seed, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?;
    let mut worker = cont.worker();
    let name_of = |s| registry.state(s).map_or("", |b| b.name.as_str());
    let t0 = Instant::now();
    let mut palette: Vec<String> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut body = String::new();
    let mut chunks = 0;
    // (SCENE_DEEP: every block down to y 56, so what lies under an overhang shows: an arch's tunnel)
    let deep = std::env::var("SCENE_DEEP").is_ok();
    for kz in (z0 >> 4)..=((z0 + size - 1) >> 4) {
        for kx in (x0 >> 4)..=((x0 + size - 1) >> 4) {
            let mut region: Vec<ProtoChunk> = Vec::new();
            for dz in -1..=1 {
                for dx in -1..=1 {
                    region.push(worker.generate_proto(ChunkPos::new(kx + dx, kz + dz))?);
                }
            }
            let mut region: [ProtoChunk; 9] = region.try_into().map_err(|_| "region")?;
            worker.decorate(&mut region)?;
            chunks += 1;
            let c = &region[4];
            for lz in 0..16 {
                for lx in 0..16 {
                    let (x, z) = (kx * 16 + lx, kz * 16 + lz);
                    if x < x0 || z < z0 || x >= x0 + size || z >= z0 + size {
                        continue;
                    }
                    let _ = write!(body, "{} {}", x - x0, z - z0);
                    let mut solid = 0;
                    let mut started = false;
                    for y in (-63..320).rev() {
                        let b = name_of(c.terrain.block(lx, y, lz)).trim_start_matches("minecraft:");
                        if b.ends_with("air") {
                            if started {
                                solid = 0;
                            }
                            continue;
                        }
                        started = true;
                        let i = *index.entry(b.to_string()).or_insert_with(|| {
                            palette.push(b.to_string());
                            palette.len() - 1
                        });
                        let _ = write!(body, " {y}:{i}");
                        if loose(b) {
                            solid = 0;
                        } else {
                            solid += 1;
                            if solid >= 4 && !(deep && y > 56) {
                                break;
                            }
                        }
                    }
                    body.push('\n');
                }
            }
        }
    }
    println!("palette {}", palette.join(" "));
    print!("{body}");
    eprintln!("{chunks} chunks decorated, {:.0} s", t0.elapsed().as_secs_f64());
    Ok(())
}

fn load_registry(resources: &Path) -> Result<&'static horizon_world::registry::BlockRegistry, Error> {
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
