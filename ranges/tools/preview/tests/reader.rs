//! The pack's reader (ranges/native/api: Big Skies' climate and floors grids, the senses for Horizon Wilds) against
//! the game's world generation at the join, off the game: worldgen's threads build the map's first tile and the
//! chunks round spawn (each column of each chunk read, as the terrain is), while a reader asks what Big Skies asks.
//! Three runs, each in a process of its own (so each starts with no tile built):
//! - off: worldgen alone;
//! - on: worldgen with the reader as it is now (reading only tiles built, at low priority: `continents::read_only`);
//! - old: worldgen with the reader as it was (building every tile it reads: the 8 round the first, for the climate).
//!
//! It says how long the join's chunks took, worldgen's columns a second, how many tiles were built, and the reader's
//! own time on the processor; and checks that the reader builds nothing and slows worldgen by no more than noise.
//! Run with `--nocapture` to see the table.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::senses;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const SEED: i64 = 20261112;
/// The playtest's spawn (ranges-playtest-5).
const SPAWN: (i32, i32) = (48, 112);
/// The chunks round spawn worldgen makes: RADIUS a side of the spawn's chunk; the join waits for JOIN of them.
const RADIUS: i32 = 24;
const JOIN: i32 = 3;

#[derive(Default, Debug)]
struct Run {
    join_s: f64,
    all_s: f64,
    columns_per_s: f64,
    tiles: usize,
    /// Worldgen's own time on the processor (its threads' together), which other programs' load doesn't change.
    worldgen_cpu_s: f64,
    reader_cpu_s: f64,
    /// When the reader had its first answer (s from the join).
    answer_s: f64,
    reader_rounds: usize,
    reader_cells: usize,
    reader_misses: u64,
    senses_read: usize,
}

#[cfg(windows)]
fn thread_cpu() -> f64 {
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime(u32, u32);
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut core::ffi::c_void;
        fn GetThreadTimes(
            t: *mut core::ffi::c_void,
            c: *mut FileTime,
            e: *mut FileTime,
            k: *mut FileTime,
            u: *mut FileTime,
        ) -> i32;
    }
    let (mut c, mut e, mut k, mut u) = Default::default();
    // SAFETY: the calling thread's pseudo-handle and four out-parameters on the stack.
    unsafe { GetThreadTimes(GetCurrentThread(), &mut c, &mut e, &mut k, &mut u) };
    let s = |f: FileTime| (u64::from(f.1) << 32 | u64::from(f.0)) as f64 / 1.0e7;
    s(k) + s(u)
}

#[cfg(not(windows))]
fn thread_cpu() -> f64 {
    0.0
}

/// The reader's thread as the api sets it (lib.rs `low_priority`).
#[cfg(windows)]
fn low_priority() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut core::ffi::c_void;
        fn SetThreadPriority(thread: *mut core::ffi::c_void, priority: i32) -> i32;
    }
    // SAFETY: as in the api.
    unsafe { SetThreadPriority(GetCurrentThread(), -2) };
}

#[cfg(not(windows))]
fn low_priority() {}

/// One read of everything Big Skies asks round the player, as the api's worker reads it: the senses, the climate's
/// grid (48 cells of 2048 blocks, those within 14 km, a 4 x 4 lattice each) and the floors' (64 of 128, 3 x 3).
/// `only_built`: as now (cells on tiles not built left None); else as before (everything read, tiles built for it).
fn read_all(world: &Arc<continents::World>, only_built: bool) -> (usize, bool) {
    let (x, z) = SPAWN;
    let mut read = 0;
    let s = if only_built { senses::senses_if_built(world, x, z) } else { Some(senses::senses(world, x, z)) };
    let grids = [
        // corner, size, n, lattice, reach
        ((x - 24 * 2048, z - 24 * 2048), 2048, 48, 4, 14_000.0),
        ((((x - 4096) as f64 / 1024.0).round() as i32 * 1024, ((z - 4096) as f64 / 1024.0).round() as i32 * 1024), 128, 64, 3, 1.0e9),
    ];
    for ((cx, cz), size, n, lattice, reach) in grids {
        for j in 0..n {
            for i in 0..n {
                let (qx, qz) = (cx + i * size, cz + j * size);
                let mid = (f64::from(qx + size / 2), f64::from(qz + size / 2));
                if (mid.0 - f64::from(x)).hypot(mid.1 - f64::from(z)) > reach {
                    continue;
                }
                let c = if only_built {
                    senses::cell_if_built(world, qx, qz, size, lattice)
                } else {
                    Some(senses::cell(world, qx, qz, size, lattice))
                };
                read += usize::from(c.is_some());
            }
        }
    }
    (read, s.is_some())
}

fn scenario(kind: &str) -> Run {
    let world = continents::world(SEED);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let started = Instant::now();
    let done = Arc::new(AtomicBool::new(false));

    // the reader, from the join on
    let reader = (kind != "off").then(|| {
        let (world, done, kind) = (world.clone(), done.clone(), kind.to_owned());
        std::thread::Builder::new()
            .name("ranges senses".into())
            .spawn(move || {
                let mut run = Run::default();
                if kind == "on" {
                    continents::read_only();
                    low_priority();
                    // asked again and again while worldgen runs (the api asks when the place moves, or every 5 s while
                    // cells are left: this is far more often), and on after it until it has read the senses
                    while !done.load(Ordering::Relaxed) || run.senses_read == 0 {
                        let (cells, s) = read_all(&world, true);
                        run.reader_rounds += 1;
                        run.reader_cells = run.reader_cells.max(cells);
                        run.senses_read += usize::from(s);
                        if s && run.answer_s == 0.0 {
                            run.answer_s = started.elapsed().as_secs_f64();
                        }
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    run.reader_misses = continents::misses();
                } else {
                    let (cells, s) = read_all(&world, false);
                    run.answer_s = started.elapsed().as_secs_f64();
                    run.reader_rounds = 1;
                    run.reader_cells = cells;
                    run.senses_read = usize::from(s);
                }
                run.reader_cpu_s = thread_cpu();
                run
            })
            .unwrap()
    });

    // worldgen: the chunks round spawn, nearest first, on a pool of every core
    let mut chunks: Vec<(i32, i32)> =
        (-RADIUS..=RADIUS).flat_map(|j| (-RADIUS..=RADIUS).map(move |i| (i, j))).collect();
    chunks.sort_by_key(|&(i, j)| (i.abs().max(j.abs()), i, j));
    let join_count = ((2 * JOIN + 1) * (2 * JOIN + 1)) as usize;
    let (next, made) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let join_at = Arc::new(std::sync::OnceLock::<f64>::new());
    let chunks = Arc::new(chunks);
    let pool: Vec<_> = (0..threads)
        .map(|_| {
            let (world, next, made, chunks, join_at) =
                (world.clone(), next.clone(), made.clone(), chunks.clone(), join_at.clone());
            std::thread::spawn(move || {
                let (cx, cz) = (SPAWN.0.div_euclid(16), SPAWN.1.div_euclid(16));
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(i, j)) = chunks.get(k) else { break };
                    let mut sum = 0.0f32;
                    for dz in 0..16 {
                        for dx in 0..16 {
                            sum += world.cached_column((cx + i) * 16 + dx, (cz + j) * 16 + dz).ground;
                        }
                    }
                    std::hint::black_box(sum);
                    // (the join's chunks come first: when the last of them is done)
                    if k < join_count && made.fetch_add(1, Ordering::Relaxed) + 1 == join_count {
                        let _ = join_at.set(started.elapsed().as_secs_f64());
                    }
                }
                thread_cpu()
            })
        })
        .collect();
    let worldgen_cpu_s: f64 = pool.into_iter().map(|t| t.join().unwrap()).sum();
    let all_s = started.elapsed().as_secs_f64();
    done.store(true, Ordering::Relaxed);
    let mut run = reader.map(|r| r.join().unwrap()).unwrap_or_default();
    run.join_s = join_at.get().copied().unwrap_or(all_s);
    run.all_s = all_s;
    run.columns_per_s = (chunks.len() * 256) as f64 / all_s;
    run.tiles = world.tiles_built();
    run.worldgen_cpu_s = worldgen_cpu_s;
    run
}

/// One run in this process (started by `the_reader_never_competes_with_worldgen`).
#[test]
#[ignore]
fn one_run() {
    let Ok(kind) = std::env::var("RANGES_READER_RUN") else { return };
    let r = scenario(&kind);
    println!(
        "RUN {} {} {} {} {} {} {} {} {} {} {}",
        r.join_s,
        r.all_s,
        r.columns_per_s,
        r.tiles,
        r.worldgen_cpu_s,
        r.reader_cpu_s,
        r.reader_rounds,
        r.reader_cells,
        r.reader_misses,
        r.senses_read,
        r.answer_s
    );
}

fn run_apart(kind: &str) -> Run {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["one_run", "--exact", "--ignored", "--nocapture", "--test-threads", "1"])
        .env("RANGES_READER_RUN", kind)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find_map(|l| l.split_once("RUN ")).unwrap_or_else(|| panic!("no run: {text}")).1;
    let v: Vec<f64> = line.split_whitespace().map(|w| w.parse().unwrap()).collect();
    Run {
        join_s: v[0],
        all_s: v[1],
        columns_per_s: v[2],
        tiles: v[3] as usize,
        worldgen_cpu_s: v[4],
        reader_cpu_s: v[5],
        reader_rounds: v[6] as usize,
        reader_cells: v[7] as usize,
        reader_misses: v[8] as u64,
        senses_read: v[9] as usize,
        answer_s: v[10],
    }
}

#[test]
fn the_reader_never_competes_with_worldgen() {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    // off and on three times each, alternated, the best of each kept (other programs' load on the machine); old once
    let runs: Vec<(&str, Run)> =
        ["off", "on", "off", "on", "off", "on", "old"].iter().map(|k| (*k, run_apart(k))).collect();
    let best = |k: &str| {
        runs.iter().filter(|r| r.0 == k).map(|r| &r.1).min_by(|a, b| a.all_s.total_cmp(&b.all_s)).unwrap()
    };
    println!("worldgen: {} chunks round spawn {SPAWN:?} on {threads} threads; the join waits for the {} nearest", (2 * RADIUS + 1).pow(2), (2 * JOIN + 1).pow(2));
    println!("run   join (s)  all (s)  columns/s  tiles built  worldgen cpu (s)  reader cpu (s)  answer (s)  rounds  cells read  misses");
    for (k, r) in &runs {
        println!(
            "{k:<5} {:>8.2} {:>8.2} {:>10.0} {:>12} {:>17.2} {:>15.2} {:>11.2} {:>7} {:>11} {:>7}",
            r.join_s, r.all_s, r.columns_per_s, r.tiles, r.worldgen_cpu_s, r.reader_cpu_s, r.answer_s, r.reader_rounds, r.reader_cells, r.reader_misses
        );
    }
    let (off, on) = (best("off"), best("on"));
    assert_eq!(on.tiles, off.tiles, "the reader built a tile of its own");
    assert!(on.reader_rounds > 0 && on.senses_read > 0, "the reader read nothing once the first tile was built");
    let least = |k: &str| runs.iter().filter(|r| r.0 == k).map(|r| r.1.worldgen_cpu_s).fold(f64::MAX, f64::min);
    assert!(
        least("on") <= least("off") * 1.1,
        "worldgen did more work with the reader: {:.2} s on the processor against {:.2} s",
        least("on"),
        least("off")
    );
    assert!(on.join_s <= off.join_s * 1.15 + 0.1, "the join slower with the reader: {:.2} s against {:.2} s", on.join_s, off.join_s);
    assert!(
        on.columns_per_s >= off.columns_per_s * 0.85,
        "worldgen slower with the reader: {:.0} columns/s against {:.0}",
        on.columns_per_s,
        off.columns_per_s
    );
}
