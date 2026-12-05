//! The server thread's tick while a new Continents world generates round spawn, with Big Skies' server half off,
//! as it was (`old`), and as it is (`new`): docs/modpack-synergy.md, section 9. Seed 20261112, spawn 56 102 (the
//! freeze run's, 2026-11-30). Each mode is a process of its own (nothing warm from another):
//! 1. the world opens: the server builds the map's first tile (its spawn search), as the game does before the join;
//! 2. worldgen: all cores but two generate the 2401 chunks round spawn (49 x 49), nearest first;
//! 3. the server thread ticks at 20 a second for SECONDS. From tick 100 (the window's first climate ask, 5 s after
//!    the join) Big Skies' climate read is served: the grid of 48 x 48 points 2 km apart round the player
//!    (skies/mod/src/lib.rs `ask_climate`), each the biome at sea level from the world's generator, as
//!    skies/native/glue.rs reads it:
//!    - `old`: the whole grid in one call, in one tick (the glue before: `terrain.noise_biomes(&quarts)`);
//!    - `new`: `climate_slices`: a point at a time through Ranges' `read_if_built` (the map read only where it is
//!      built), 400 us of the tick at most, and asked again 30 s after an answer with cells unread.
//!
//! server_tick <client resource dir> off|old|new [seconds] [x,z]
//!
//! `x,z`: generate round that block instead of spawn (a coast, say), the map's first tile there too.
//!
//! Staged and run by `python tools/build_modpack.py --probe` (beside features_probe, in horizon-world's examples).
use horizon_core::{position::ChunkPos, ranges_continents as rc};
use horizon_world::worldgen::generator::{GeneratorData, OverworldGenerator};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Error = Box<dyn std::error::Error + Send + Sync>;

const SEED: i64 = 20261112;
const SPAWN: (i32, i32) = (56, 102);
/// The chunks round spawn worldgen makes: 49 x 49.
const R: i32 = 24;
/// skies/mod/src/sim.rs: CLIMATE_N, CLIMATE_CELL.
const N: usize = 48;
const CELL: f64 = 2048.0;
/// skies/native/glue.rs: CLIMATE_BUDGET.
const BUDGET: Duration = Duration::from_micros(400);
const TICK: Duration = Duration::from_millis(50);

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().collect();
    let resources = Path::new(&args[1]);
    let mode = args.get(2).map_or("new", String::as_str).to_owned();
    let seconds: u64 = args.get(3).map_or(60, |s| s.parse().unwrap());
    let at: (i32, i32) = args.get(4).map_or(SPAWN, |s| {
        let (x, z) = s.split_once(',').expect("x,z");
        (x.trim().parse().unwrap(), z.trim().parse().unwrap())
    });
    let label = if at == SPAWN { mode.clone() } else { format!("{mode} at {} {}", at.0, at.1) };
    assert!(matches!(mode.as_str(), "off" | "old" | "new"), "mode: off, old or new");

    let registry = registry(resources)?;
    let data: Arc<GeneratorData> = GeneratorData::load(&resources.join("worldgen"), registry)?;
    let stem = json!({"type": "minecraft:overworld", "generator": {"type": "minecraft:noise",
        "settings": "ranges:continents", "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}});
    let cont = Arc::new(OverworldGenerator::for_world_with_settings(
        data.clone(), SEED, "minecraft:normal", "minecraft:overworld", false, Some(&stem))?);
    let map = rc::world(SEED);

    // 1. the world opens
    let t = Instant::now();
    map.column(at.0, at.1);
    println!("[{label}] the first tile (the server's spawn search): {:.2} s", t.elapsed().as_secs_f64());

    // 2. worldgen round spawn
    let mut order: Vec<(i32, i32)> = (-R..=R).flat_map(|j| (-R..=R).map(move |i| (i, j))).collect();
    order.sort_by_key(|&(i, j)| i * i + j * j);
    let order = Arc::new(order);
    let next = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(2).max(1);
    let (cx, cz) = (at.0 >> 4, at.1 >> 4);
    let started = Instant::now();
    let all_done = Arc::new(Mutex::new(None::<f64>));
    for _ in 0..threads {
        let (cont, order, next, done, stop, all_done) =
            (cont.clone(), order.clone(), next.clone(), done.clone(), stop.clone(), all_done.clone());
        std::thread::spawn(move || {
            let mut w = cont.worker();
            while !stop.load(Ordering::Relaxed) {
                let k = next.fetch_add(1, Ordering::Relaxed);
                let Some(&(i, j)) = order.get(k) else { return };
                let _ = w.generate_proto(ChunkPos::new(cx + i, cz + j));
                if done.fetch_add(1, Ordering::Relaxed) + 1 == order.len() {
                    *all_done.lock().unwrap() = Some(started.elapsed().as_secs_f64());
                }
            }
        });
    }

    // a watch on the server thread (the old read can hold it for minutes): what it has done, and an end
    let busy = Arc::new(Mutex::new(None::<Instant>));
    {
        let (busy, done, map, mode, label) = (busy.clone(), done.clone(), map.clone(), mode.clone(), label.clone());
        std::thread::spawn(move || {
            let deadline = Duration::from_secs(seconds + 5);
            loop {
                std::thread::sleep(Duration::from_secs(5));
                let held = busy.lock().unwrap().map(|b| b.elapsed());
                if let Some(h) = held.filter(|h| *h > Duration::from_secs(1)) {
                    println!(
                        "[{label}] {:>5.1} s: the server thread held {:.1} s in one tick; chunks {}; tiles built {}",
                        started.elapsed().as_secs_f64(), h.as_secs_f64(), done.load(Ordering::Relaxed), map.tiles_built()
                    );
                }
                if started.elapsed() > deadline {
                    println!("[{label}] END: the server thread still in one tick after {seconds} s (tiles built {})", map.tiles_built());
                    std::process::exit(0);
                }
            }
        });
    }

    // 3. the server thread
    let points: Vec<(i32, i32)> = {
        let (px, pz) = (f64::from(at.0), f64::from(at.1));
        let ox = (px / CELL).round() * CELL - CELL * N as f64 / 2.0;
        let oz = (pz / CELL).round() * CELL - CELL * N as f64 / 2.0;
        (0..N).flat_map(|j| (0..N).map(move |i| ((ox + (i as f64 + 0.5) * CELL) as i32, (oz + (j as f64 + 0.5) * CELL) as i32))).collect()
    };
    let quart = |(x, z): (i32, i32)| [x >> 2, 63 >> 2, z >> 2];
    let mut sw = cont.worker();
    let mut work = Vec::new(); // Skies' time in each tick
    let mut job: Option<Vec<Option<String>>> = None;
    let mut ask_at = 100u64;
    let mut answers = Vec::new(); // (second, cells known)
    let mut tick = 0u64;
    while started.elapsed() < Duration::from_secs(seconds) {
        let t0 = Instant::now();
        *busy.lock().unwrap() = Some(t0);
        if tick == ask_at && job.is_none() {
            job = Some(Vec::with_capacity(points.len()));
        }
        match (mode.as_str(), job.as_mut()) {
            ("old", Some(found)) => {
                let q: Vec<[i32; 3]> = points.iter().map(|&p| quart(p)).collect();
                *found = sw.noise_biomes(&q);
            }
            ("new", Some(found)) => {
                while found.len() < points.len() {
                    let p = points[found.len()];
                    let mut got = None;
                    let mine = map.read_if_built(p.0, p.1, || got = sw.noise_biomes(&[quart(p)]).pop().flatten());
                    found.push(got.filter(|_| mine));
                    if t0.elapsed() >= BUDGET {
                        break;
                    }
                }
            }
            _ => {}
        }
        if job.as_ref().is_some_and(|f| f.len() == points.len()) {
            let found = job.take().unwrap();
            let known = found.iter().filter(|b| b.is_some()).count();
            answers.push((started.elapsed().as_secs_f64(), known));
            // asked again in 30 s while cells are unread (the window, skies/mod/src/lib.rs), else in 150 s
            ask_at = tick + if known < points.len() { 600 } else { 3000 };
        }
        let spent = t0.elapsed();
        *busy.lock().unwrap() = None;
        work.push(spent);
        tick += 1;
        if let Some(rest) = TICK.checked_sub(spent) {
            std::thread::sleep(rest);
        }
    }
    stop.store(true, Ordering::Relaxed);

    let mut ms: Vec<f64> = work.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    let total: f64 = ms.iter().sum();
    ms.sort_by(f64::total_cmp);
    let pct = |p: f64| ms[((ms.len() - 1) as f64 * p) as usize];
    let over = ms.iter().filter(|&&m| m > 50.0).count();
    println!(
        "[{label}] {tick} ticks in {seconds} s; Skies' work a tick: max {:.3} ms, p99 {:.3} ms, mean {:.4} ms, total {:.1} ms; ticks over 50 ms: {over}",
        pct(1.0), pct(0.99), total / ms.len() as f64, total
    );
    println!(
        "[{label}] worldgen: {} of {} chunks{}; tiles built {}",
        done.load(Ordering::Relaxed),
        order.len(),
        all_done.lock().unwrap().map_or(String::new(), |s| format!(" (all in {s:.2} s)")),
        map.tiles_built()
    );
    for (s, known) in &answers {
        println!("[{label}] climate answered at {s:.1} s: {known} of {} cells", points.len());
    }
    Ok(())
}

/// The game's block registry (features_probe's).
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
