//! Are a Continents chunk's worldgen heightmaps true to its blocks once Ranges has filled it? (docs/ranges-release-fixes.md)
//!
//! The engine primes WORLD_SURFACE_WG and OCEAN_FLOOR_WG before Ranges' RETURN on `generate_proto` (terrain.rs
//! `fill_proto`) cuts the streams, raises their banks, lays the sea and opens the caves; from the Terrain stage on,
//! `set_block_worldgen` updates only the four final maps. Features and structure pieces read the Wg maps when the
//! chunk is decorated. Here, on seed 20261112, chunks on streams, at the coast, on dry land and over the caves are
//! generated (no decoration), and in each column the stored Wg heights are compared with the heights made again from
//! the chunk's own blocks (`prime_heightmaps`). Run twice: as is (fill_proto re-primes them), and in a child with
//! `RANGES_WG_HEIGHTMAPS=stale` (left as the engine primed them), so the count shows what the re-prime mends.
//!
//! heightmap_probe <client resource dir>
use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::heightmap::HeightmapType;
use horizon_world::worldgen::generator::{GeneratorData, OverworldGenerator, ProtoChunk};
use serde_json::json;
use std::{collections::BTreeMap, path::Path, sync::Arc};

type Error = Box<dyn std::error::Error + Send + Sync>;

const SEED: i64 = 20261112;
const KINDS: [HeightmapType; 2] = [HeightmapType::WorldSurfaceWg, HeightmapType::OceanFloorWg];

/// The chunks: up to PER of each class, found on a grid over the map's middle.
fn chunks(map: &Arc<rc::World>) -> Vec<(&'static str, ChunkPos)> {
    const PER: usize = 24;
    let mut out: Vec<(&'static str, ChunkPos)> = Vec::new();
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for z in (-6000..6000).step_by(48) {
        for x in (-6000..6000).step_by(48) {
            let c = map.column(x, z);
            let class = if c.water > rc::DRY && c.ground >= 63.0 {
                "stream"
            } else if c.ground < 63.0 && c.to_water < 1.0 && c.ground > 50.0 {
                "coast"
            } else if c.hollow[0] < c.hollow[1] {
                "hollow"
            } else if c.ground >= 66.0 && c.to_water > 40.0 {
                "dry"
            } else {
                continue;
            };
            let n = counts.entry(class).or_default();
            if *n >= PER {
                continue;
            }
            let p = ChunkPos::new(x >> 4, z >> 4);
            if out.iter().any(|(_, q)| (q.x - p.x).abs() < 4 && (q.z - p.z).abs() < 4) {
                continue;
            }
            *n += 1;
            out.push((class, p));
        }
    }
    out
}

/// Per class: (columns, columns where a Wg map differs from its blocks, the largest difference in blocks).
type Tally = BTreeMap<String, (usize, usize, i32)>;

fn stored(c: &ProtoChunk, kind: HeightmapType) -> Result<[[i32; 16]; 16], Error> {
    let map = c.terrain.heightmap(kind).ok_or("no heightmap")?;
    let mut out = [[0; 16]; 16];
    for z in 0..16 {
        for x in 0..16 {
            out[z][x] = map.first_available(x as i32, z as i32)?;
        }
    }
    Ok(out)
}

fn measure(data: &Arc<GeneratorData>, list: &[(&'static str, ChunkPos)]) -> Result<Tally, Error> {
    let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let g = OverworldGenerator::for_world_with_settings(data.clone(), SEED, "minecraft:normal", "minecraft:overworld", true, Some(&stem))?;
    let mut worker = g.worker();
    let mut t = Tally::new();
    for (class, p) in list {
        let mut c = worker.generate_proto(*p)?;
        let before: Vec<_> = KINDS.iter().map(|&k| stored(&c, k)).collect::<Result<_, _>>()?;
        c.terrain.prime_heightmaps(&KINDS)?;
        let after: Vec<_> = KINDS.iter().map(|&k| stored(&c, k)).collect::<Result<_, _>>()?;
        let e = t.entry(class.to_string()).or_default();
        for z in 0..16 {
            for x in 0..16 {
                e.0 += 1;
                let d = (0..KINDS.len()).map(|k| (before[k][z][x] - after[k][z][x]).abs()).max().unwrap_or(0);
                if d > 0 {
                    e.1 += 1;
                    e.2 = e.2.max(d);
                }
            }
        }
    }
    Ok(t)
}

fn show(name: &str, t: &Tally) -> usize {
    let mut wrong = 0;
    println!("{name}:");
    for (class, (n, bad, most)) in t {
        println!("  {class:7} {n:6} columns, {bad:5} with a Wg map off its blocks ({:.1}%), most {most} blocks", 100.0 * *bad as f64 / (*n).max(1) as f64);
        wrong += bad;
    }
    wrong
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let registry = vanilla_hash_registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let map = rc::world(SEED);
    let list = chunks(&map);
    if std::env::var("HEIGHTMAP_PROBE_CHILD").is_ok() {
        let t = measure(&data, &list)?;
        println!("RESULT {}", serde_json::to_string(&t)?);
        return Ok(());
    }
    let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
    for (c, _) in &list {
        *classes.entry(c).or_default() += 1;
    }
    println!("heightmap_probe: {} chunks generated (no decoration), seed {SEED}: {classes:?}", list.len());
    let child = std::process::Command::new(std::env::current_exe()?)
        .arg(resources)
        .env("RANGES_WG_HEIGHTMAPS", "stale")
        .env("HEIGHTMAP_PROBE_CHILD", "1")
        .output()?;
    let text = String::from_utf8_lossy(&child.stdout);
    let stale: Tally = text
        .lines()
        .find_map(|l| l.strip_prefix("RESULT "))
        .map(serde_json::from_str)
        .transpose()?
        .ok_or_else(|| format!("child gave no result: {}", String::from_utf8_lossy(&child.stderr)))?;
    show("before (RANGES_WG_HEIGHTMAPS=stale: as the engine primed them)", &stale);
    let now = measure(&data, &list)?;
    let wrong = show("now (re-primed after fill_proto)", &now);
    println!("HEIGHTMAPS {}", if wrong == 0 { "OK: every Wg map true to its blocks" } else { "STALE" });
    if wrong > 0 {
        std::process::exit(1);
    }
    Ok(())
}

fn vanilla_hash_registry(resources: &Path) -> Result<&'static horizon_world::registry::BlockRegistry, Error> {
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
