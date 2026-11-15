//! The foundation's reports: the acceptance measurements, the drainage invariants and places worth visiting, each
//! over the tile at the world's origin.
use crate::continents::{self, World, tile::SIZE};
use crate::measure;
use std::time::Instant;

/// The tile at the origin, built now (its build time, ms) unless already built.
fn home_tile(world: &World) -> f64 {
    let t = Instant::now();
    world.home();
    t.elapsed().as_secs_f64() * 1e3
}

pub fn measure(seed: i64) {
    let world = continents::world(seed);
    let build = home_tile(&world);
    let t = Instant::now();
    world.tile(0, 1);
    let build2 = t.elapsed().as_secs_f64() * 1e3;
    let (cx, cz) = measure::tile_centre(&world);
    // QUICK in the environment: a coarser sample for tuning (streams a block wide are missed more often)
    let quick = std::env::var_os("QUICK").is_some();
    let windows = measure::land_windows(&world, cx, cz, if quick { 2 } else { 6 }, 512);
    let step = if quick { 8.0 } else { 4.0 };
    let n = (SIZE / step) as usize;
    let t = Instant::now();
    let s = measure::measure(&world, cx - SIZE / 2.0, cz - SIZE / 2.0, n, step, &windows, 512);
    let secs = t.elapsed().as_secs_f64();
    let threads = std::thread::available_parallelism().map_or(1, |t| t.get());
    let samples = n * n + windows.len() * 512 * 512;
    measure::print(&format!("seed {seed}: tile 0 0 (centre {cx:.0} {cz:.0}), {n} x {n} at {step} blocks"), &s);
    println!(
        "  tile build: {build:.0} ms (tile 0 0), {build2:.0} ms (tile 0 1); columns: {:.2} us each on {threads} threads ({:.2} us of one thread's time)",
        secs * 1e6 / samples as f64,
        secs * 1e6 * threads as f64 / samples as f64
    );
    // the climate over a square three tiles across (latitude runs over tiles), every 32 blocks
    let c = measure::climate(&world, cx, cz, 3.0 * SIZE, 32.0);
    measure::print_climate(&c);
    let misses = measure::misses(&s);
    if misses.is_empty() {
        println!("  meets every target");
    } else {
        println!("  misses: {}", misses.join("; "));
    }
}

pub fn check(seed: i64) {
    let world = continents::world(seed);
    home_tile(&world);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let desc = measure::descents(t);
    println!("seed {seed}: {} channels ({} pieces), {} waterfalls", t.links.len(), t.pieces.len(), t.falls.len());
    println!("  descents: {} problems{}", desc.len(), desc.first().map(|d| format!(" (first: {d})")).unwrap_or_default());
    let deep = continents::tile::INCISE + 8.0;
    let (r, cuts, checked) = measure::ridges(t, deep);
    let first = |v: &[(f32, f32, f64, f64)]| {
        v.first().map(|p| format!(" (first at map {:.0} {:.0}: ground {:.1}, water {:.1})", p.0, p.1, p.2, p.3)).unwrap_or_default()
    };
    println!("  channels along a crest or over a summit: {} of {checked} channel points{}", r.len(), first(&r));
    println!("  cut more than {deep:.0} below the map's ground: {}{}", cuts.len(), first(&cuts));
    let (len, at) = measure::longest(t);
    println!("  longest source to sea: {len:.0} blocks (from map {:.0} {:.0})", at[0], at[1]);
    let (cx, cz) = measure::tile_centre(&world);
    let mut windows = measure::land_windows(&world, cx, cz, 6, 512);
    for f in t.falls.iter().take(6) {
        let (x, z) = world.unwarp(f64::from(f[0]), f64::from(f[1]));
        windows.push((x - 64.0, z - 64.0));
    }
    let (mut banks, mut spills, mut checked) = (Vec::new(), Vec::new(), 0);
    for &(x, z) in &windows {
        let size = if banks.len() + spills.len() > 1000 { 128 } else { 512 };
        let v = measure::banks(&world, x as i32, z as i32, size.min(if checked > 0 { 512 } else { 512 }));
        checked += v.checked;
        banks.extend(v.banks);
        spills.extend(v.spills);
    }
    println!("  stream columns checked: {checked}; water over the ground beside it: {}; spills into other channels: {}",
        banks.len(), spills.len());
    for b in banks.iter().take(5) {
        println!("    bank at {} {}: water {} ground {:.2}", b.0, b.1, b.2, b.3);
    }
    for b in spills.iter().take(5) {
        println!("    spill at {} {}: water {} next {}", b.0, b.1, b.2, b.3);
    }
}

pub fn places(seed: i64) {
    let world = continents::world(seed);
    home_tile(&world);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let at = |mx: f64, mz: f64| -> (i32, i32, i32) {
        let (x, z) = world.unwarp(mx, mz);
        let (x, z) = (x.round() as i32, z.round() as i32);
        let c = world.column(x, z);
        (x, c.ground.ceil() as i32 + 2, z)
    };
    println!("spawn: 0 {} 0", world.column(0, 0).ground.ceil() as i32 + 2);
    // the summit: the highest ground about the highest cell
    let n = continents::tile::N;
    let top = (0..n * n).max_by(|&a, &b| t.height[a].total_cmp(&t.height[b])).unwrap();
    let cell_point = |c: usize| {
        (((c % n) as f64 - (n / 2) as f64) * continents::tile::CELL, ((c / n) as f64 - (n / 2) as f64) * continents::tile::CELL)
    };
    let (mx, mz) = cell_point(top);
    let (x0, _, z0) = at(mx, mz);
    let mut best = (x0, z0, f32::MIN);
    for dz in (-40..=40).step_by(2) {
        for dx in (-40..=40).step_by(2) {
            let g = world.column(x0 + dx, z0 + dz).ground;
            if g > best.2 {
                best = (x0 + dx, z0 + dz, g);
            }
        }
    }
    println!("summit: {} {} {}  (ground y {:.0})", best.0, best.2.ceil() as i32 + 2, best.1, best.2);
    // the inlet head: where the stream draining most reaches the sea
    let mouth = t.links.iter().filter(|l| l.down == u32::MAX).max_by(|a, b| a.area.total_cmp(&b.area)).unwrap();
    let p = t.pieces[mouth.last as usize - 1].b;
    let (x, y, z) = at(f64::from(p[0]), f64::from(p[1]));
    println!("inlet head: {x} {y} {z}  (the mouth of a stream draining {:.2} km2)", mouth.area);
    // a stream source to sea: the longest
    let (len, a) = measure::longest(t);
    let (x, y, z) = at(f64::from(a[0]), f64::from(a[1]));
    let mut k = t.link_of[continents::tile::Tile::cell_at(f64::from(a[0]), f64::from(a[1]))];
    let mut end = a;
    while k != u32::MAX {
        end = t.pieces[t.links[k as usize].last as usize - 1].b;
        k = t.links[k as usize].down;
    }
    let (ex, ey, ez) = at(f64::from(end[0]), f64::from(end[1]));
    println!("stream source: {x} {y} {z}  ({len:.0} blocks to the sea at {ex} {ey} {ez})");
    // a cold coast (the strandflat) and a desert's edge, nearest the origin: searched every 32 blocks
    let near = |want: &dyn Fn(i32, i32, &continents::Column) -> bool| {
        let mut best: Option<(i64, i32, i32)> = None;
        for z in (-8000..=8000).step_by(32) {
            for x in (-8000..=8000).step_by(32) {
                let d = i64::from(x).pow(2) + i64::from(z).pow(2);
                if best.is_some_and(|b| b.0 <= d) {
                    continue;
                }
                let c = world.column(x, z);
                if want(x, z, &c) {
                    best = Some((d, x, z));
                }
            }
        }
        best.map(|(_, x, z)| (x, world.column(x, z).ground.ceil() as i32 + 2, z))
    };
    let cold_coast = near(&|x, z, c| {
        c.temperature < -0.3
            && c.water == continents::DRY
            && (64.0..80.0).contains(&c.ground)
            && c.slope < 0.3
            && [(-48, 0), (48, 0), (0, -48), (0, 48)].iter().any(|&(dx, dz)| world.column(x + dx, z + dz).ground < 62.0)
    });
    if let Some((x, y, z)) = cold_coast {
        println!("cold coast: {x} {y} {z}  (low gentle ground by the sea in cold country: the strandflat)");
    }
    let desert = |c: &continents::Column| c.temperature >= 0.55 && c.ground >= 64.0 && c.water == continents::DRY;
    let desert_edge = near(&|x, z, c| {
        desert(c)
            && [(-250, 0), (250, 0), (0, -250), (0, 250), (-180, -180), (180, 180), (-180, 180), (180, -180)].iter().any(|&(dx, dz)| {
                let o = world.column(x + dx, z + dz);
                o.ground >= 64.0 && o.temperature < 0.2
            })
    });
    if let Some((x, y, z)) = desert_edge {
        println!("desert edge: {x} {y} {z}  (hot land, desert in vanilla's table, within 250 blocks of temperate or colder land)");
    }
    // the tallest falls
    let mut falls: Vec<&[f32; 4]> = t.falls.iter().collect();
    falls.sort_by(|a, b| b[3].total_cmp(&a[3]));
    for (i, f) in falls.iter().take(3).enumerate() {
        let (x, y, z) = at(f64::from(f[0]), f64::from(f[1]));
        println!("fall {}: {x} {y} {z}  (its lip: the water drops {:.0} from y {:.0})", i + 1, f[3], f[2]);
    }
}
