//! Measures for the playtest-6 pass (cold valleys, deserts, coasts):
//!
//! - `ranges-preview glacial SEED`: tile 0 0's cold mountains on the map's 32-block cells. The cold high ground (100+
//!   blocks over the sea where the sea-level temperature is under COLD): its total and its largest connected piece
//!   (km²); deep valley floors (a stream's cell lying 60+ blocks under the highest ground within 512 blocks); and the
//!   cold mountain land (60+ over the sea) by its distance from the nearest deep floor (share within 750 blocks, 90th
//!   percentile and most).
//! - `ranges-preview deserts SEED`: the middle 14 km of tile 0 0 every 16 blocks, the palette's biomes. Desert's share
//!   of the land, its patches (4-connected) by size, and what its edge meets.
//! - `ranges-preview coast SEED`: the middle 14 km every 2 blocks along the shore: sea slots (water at the sea's level
//!   with land standing 5+ over the sea within 6 blocks on two opposite sides, as a square notch cut in a cliff) and
//!   eroded badlands by the sea (vanilla builds its hoodoos there).
use crate::continents::{self, DRY, World, ecology, tile};
use std::{collections::HashMap, sync::Arc, thread};

/// Cold: the map's temperature at the ground's own height under this (vanilla's cold and frozen bands).
const COLD: f64 = -0.15;
/// The high ground (blocks over the sea), mountain land, a deep floor's depth under the highest ground within
/// TOP_RING cells, and the reach counted (blocks).
const HIGH: f64 = 120.0;
const MOUNTAIN: f64 = 60.0;
const DEEP: f64 = 100.0;
const TOP_RING: i64 = 24;
const REACH: f64 = 750.0;
const LOW: f64 = 40.0;

pub fn glacial(seed: i64) {
    let world = continents::world(seed);
    let cell = world.tile(0, 0);
    let t = cell.get().expect("tile");
    let n = tile::N;
    let h: Vec<f64> = t.height.iter().map(|&v| f64::from(v)).collect();
    let cold: Vec<bool> = (0..n * n).map(|c| h[c] > 0.0 && f64::from(t.temperature[c]) < COLD).collect();
    let high: Vec<bool> = (0..n * n).map(|c| cold[c] && h[c] >= HIGH).collect();
    let mountain: Vec<bool> = (0..n * n).map(|c| cold[c] && h[c] >= MOUNTAIN).collect();
    let km2 = (tile::CELL / 1000.0).powi(2);
    // the largest connected piece of the high ground (8-connected)
    let mut seen = vec![false; n * n];
    let (mut largest, mut total, mut pieces) = (0usize, 0usize, 0usize);
    let mut where_largest = (0.0, 0.0);
    for s in 0..n * n {
        if !high[s] || seen[s] {
            continue;
        }
        pieces += 1;
        let mut stack = vec![s];
        seen[s] = true;
        let mut size = 0;
        let (mut si, mut sj) = (0.0, 0.0);
        while let Some(c) = stack.pop() {
            size += 1;
            let (i, j) = ((c / n) as i64, (c % n) as i64);
            (si, sj) = (si + i as f64, sj + j as f64);
            for di in -1..=1 {
                for dj in -1..=1 {
                    let (a, b) = (i + di, j + dj);
                    if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                        continue;
                    }
                    let o = a as usize * n + b as usize;
                    if high[o] && !seen[o] {
                        seen[o] = true;
                        stack.push(o);
                    }
                }
            }
        }
        total += size;
        if size > largest {
            let half = (n / 2) as f64;
            where_largest = world.unwarp((sj / size as f64 - half) * tile::CELL, (si / size as f64 - half) * tile::CELL);
        }
        largest = largest.max(size);
    }
    // the highest ground within 16 cells (a square max filter, separable)
    let r = TOP_RING;
    let mut tmp = vec![f64::MIN; n * n];
    for i in 0..n {
        for j in 0..n {
            let mut m = f64::MIN;
            for b in (j as i64 - r).max(0)..=(j as i64 + r).min(n as i64 - 1) {
                m = m.max(h[i * n + b as usize]);
            }
            tmp[i * n + j] = m;
        }
    }
    let mut top = vec![f64::MIN; n * n];
    for j in 0..n {
        for i in 0..n {
            let mut m = f64::MIN;
            for a in (i as i64 - r).max(0)..=(i as i64 + r).min(n as i64 - 1) {
                m = m.max(tmp[a as usize * n + j]);
            }
            top[i * n + j] = m;
        }
    }
    let floor: Vec<bool> = (0..n * n).map(|c| h[c] > 0.0 && t.link_of[c] != u32::MAX && top[c] - h[c] >= DEEP).collect();
    let not_floor: Vec<bool> = floor.iter().map(|f| !f).collect();
    let d = continents::ops::distance(&not_floor, n);
    let mut ds: Vec<f64> = (0..n * n).filter(|&c| mountain[c]).map(|c| d[c] * tile::CELL).collect();
    ds.sort_by(f64::total_cmp);
    let q = |p: f64| if ds.is_empty() { f64::NAN } else { ds[((ds.len() - 1) as f64 * p).round() as usize] };
    let within = ds.iter().filter(|&&v| v <= REACH).count() as f64 / ds.len().max(1) as f64;
    let floors_cold = (0..n * n).filter(|&c| floor[c] && cold[c]).count();
    println!(
        "seed {seed}: cold high ground ({HIGH}+, t < {COLD}): {:.1} km2 in {pieces} pieces, largest {:.1} km2 (about {:.0} {:.0})",
        total as f64 * km2,
        largest as f64 * km2,
        where_largest.0,
        where_largest.1
    );
    println!(
        "  cold mountain land ({MOUNTAIN}+): {:.1} km2; deep floor cells ({DEEP}+ under the top within {TOP_RING} cells) in the cold {floors_cold}; within {REACH} of one {:.1}%, p50 {:.0}, p90 {:.0}, max {:.0} blocks",
        ds.len() as f64 * km2,
        100.0 * within,
        q(0.5),
        q(0.9),
        q(1.0)
    );
    // low ground (LOW over the sea or under: valley floors near the sea's level, the lowland, the sea) reaching in among
    // the cold mountains
    let not_low: Vec<bool> = (0..n * n).map(|c| h[c] > LOW).collect();
    let d = continents::ops::distance(&not_low, n);
    let mut ds: Vec<f64> = (0..n * n).filter(|&c| mountain[c]).map(|c| d[c] * tile::CELL).collect();
    ds.sort_by(f64::total_cmp);
    let q = |p: f64| if ds.is_empty() { f64::NAN } else { ds[((ds.len() - 1) as f64 * p).round() as usize] };
    let within = ds.iter().filter(|&&v| v <= REACH).count() as f64 / ds.len().max(1) as f64;
    println!(
        "  cold mountain land by distance from low ground ({LOW} or under): within {REACH} {:.1}%, p50 {:.0}, p90 {:.0}, max {:.0} blocks",
        100.0 * within,
        q(0.5),
        q(0.9),
        q(1.0)
    );
    // fjords: sea cells reaching in among cold mountain land (sea with cold land 60+ within 8 cells on two opposite
    // sides)
    let sea = |c: usize| h[c] <= 0.0;
    let mut fjord = 0;
    for i in 8..n - 8 {
        for j in 8..n - 8 {
            let c = i * n + j;
            if !sea(c) {
                continue;
            }
            let side = |di: i64, dj: i64| (1..=8).any(|k| mountain[((i as i64 + di * k) as usize) * n + (j as i64 + dj * k) as usize]);
            if (side(1, 0) && side(-1, 0)) || (side(0, 1) && side(0, -1)) {
                fjord += 1;
            }
        }
    }
    let land = (0..n * n).filter(|&c| h[c] > 0.0).count();
    println!("  sea cells between cold mountain land on two sides (fjords): {fjord} ({:.2} km2); land {:.1} km2", fjord as f64 * km2, land as f64 * km2);
}

fn sample<T: Send>(points: &[(i32, i32)], f: impl Fn(i32, i32) -> T + Sync) -> Vec<T> {
    let threads = thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = points.len().div_ceil(threads).max(1);
    let f = &f;
    thread::scope(|s| {
        let parts: Vec<_> =
            points.chunks(chunk).map(|part| s.spawn(move || part.iter().map(|&(x, z)| f(x, z)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

fn centre(world: &World) -> (i32, i32) {
    let (x, z) = crate::measure::tile_centre(world);
    (x as i32, z as i32)
}

pub fn deserts(seed: i64) {
    let world: Arc<World> = continents::world(seed);
    let (cx, cz) = centre(&world);
    const R: i32 = 7000;
    const STEP: i32 = 16;
    let n = (2 * R / STEP) as usize;
    let points: Vec<(i32, i32)> = (0..n * n).map(|k| (cx - R + (k % n) as i32 * STEP, cz - R + (k / n) as i32 * STEP)).collect();
    let ids: Vec<Option<usize>> = sample(&points, |x, z| {
        let c = world.column(x, z);
        ecology::surface(&world, x, z, &c)
    });
    let name = |b: usize| ecology::NAMES[b].trim_start_matches("minecraft:");
    let desert = ecology::B::Desert as usize;
    let land = ids.iter().filter(|b| b.is_some()).count();
    let is_d: Vec<bool> = ids.iter().map(|&b| b == Some(desert)).collect();
    // (a river's own biome, a strip along its water, joins the desert on either bank: one patch, not two)
    let river = [ecology::B::River as usize, ecology::B::FrozenRiver as usize];
    let joins: Vec<bool> = ids.iter().map(|&b| b.is_some_and(|b| river.contains(&b))).collect();
    let mut seen = vec![false; n * n];
    let mut sizes = Vec::new();
    let mut label_of: Vec<(usize, usize)> = Vec::new();
    let mut edge: HashMap<&str, usize> = HashMap::new();
    for s in 0..n * n {
        if !is_d[s] || seen[s] {
            continue;
        }
        let mut stack = vec![s];
        seen[s] = true;
        let mut size = 0;
        while let Some(c) = stack.pop() {
            size += usize::from(is_d[c]);
            let (i, j) = ((c / n) as i64, (c % n) as i64);
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (a, b) = (i + di, j + dj);
                if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                    continue;
                }
                let o = a as usize * n + b as usize;
                if is_d[o] || (joins[o] && is_d[c]) {
                    if !seen[o] {
                        seen[o] = true;
                        stack.push(o);
                    }
                } else if let Some(b) = ids[o] {
                    *edge.entry(name(b)).or_default() += 1;
                }
            }
        }
        sizes.push(size);
        label_of.push((s, size));
    }
    if let Ok(out) = std::env::var("DESERT_PNG") {
        // each patch a colour by its size (bigger, redder), other land grey, rivers blue
        let mut rgb = vec![30u8; n * n * 3];
        let mut lab = vec![usize::MAX; n * n];
        for (k, &(s, _)) in label_of.iter().enumerate() {
            let mut stack = vec![s];
            lab[s] = k;
            while let Some(c) = stack.pop() {
                let (i, j) = ((c / n) as i64, (c % n) as i64);
                for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (a, b) = (i + di, j + dj);
                    if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                        continue;
                    }
                    let o = a as usize * n + b as usize;
                    if lab[o] == usize::MAX && (is_d[o] || (joins[o] && is_d[c])) {
                        lab[o] = k;
                        stack.push(o);
                    }
                }
            }
        }
        for c in 0..n * n {
            let px = if lab[c] != usize::MAX && is_d[c] {
                let size = label_of[lab[c]].1 as f64 * (STEP as f64 / 1000.0).powi(2);
                let h = (lab[c] as u32).wrapping_mul(2654435761);
                if size >= 1.0 { [255, (h >> 8) as u8 / 2, 0] } else { [255, 255, (h >> 16) as u8] }
            } else if joins[c] {
                [40, 80, 255]
            } else if ids[c].is_some() {
                [110, 110, 110]
            } else {
                [20, 20, 60]
            };
            rgb[3 * c..3 * c + 3].copy_from_slice(&px);
        }
        let _ = crate::render::write_png(std::path::Path::new(&out), n, n, &rgb);
    }
    let a = (STEP as f64 / 1000.0).powi(2);
    let total: usize = sizes.iter().sum();
    sizes.sort();
    let mut acc = 0;
    let mut weighted = 0;
    for &s in &sizes {
        acc += s;
        if acc * 2 >= total {
            weighted = s;
            break;
        }
    }
    let small: usize = sizes.iter().filter(|&&s| (s as f64) * a < 0.25).sum();
    println!("seed {seed}: the square {} {} to {} {}", cx - R, cz - R, cx + R, cz + R);
    println!(
        "seed {seed}: desert {:.1}% of land ({:.1} km2) in {} patches; area-weighted median {:.2} km2, largest {:.2} km2, {:.0}% of it in patches under 0.25 km2",
        100.0 * total as f64 / land.max(1) as f64,
        total as f64 * a,
        sizes.len(),
        weighted as f64 * a,
        sizes.last().copied().unwrap_or(0) as f64 * a,
        100.0 * small as f64 / total.max(1) as f64
    );
    let edges: usize = edge.values().sum();
    let mut e: Vec<_> = edge.into_iter().collect();
    e.sort_by(|a, b| b.1.cmp(&a.1));
    let list: Vec<String> = e.iter().take(8).map(|(k, v)| format!("{k} {:.0}%", 100.0 * *v as f64 / edges.max(1) as f64)).collect();
    println!("  its edge meets: {}", list.join(", "));
    // the dry country's biomes, their share of the land
    let mut count: HashMap<&str, usize> = HashMap::new();
    for b in ids.iter().flatten() {
        *count.entry(name(*b)).or_default() += 1;
    }
    let dry = ["desert", "badlands", "wooded_badlands", "eroded_badlands", "savanna", "savanna_plateau", "windswept_savanna"];
    let list: Vec<String> =
        dry.iter().map(|k| format!("{k} {:.1}%", 100.0 * *count.get(k).unwrap_or(&0) as f64 / land.max(1) as f64)).collect();
    println!("  dry biomes (share of land): {}", list.join(", "));
}

pub fn coast(seed: i64) {
    let world: Arc<World> = continents::world(seed);
    let (cx, cz) = centre(&world);
    const R: i32 = 7000;
    // the shore's map cells first (coarse), then every 2 blocks about them
    let coarse = 32;
    let m = (2 * R / coarse) as usize;
    let cpts: Vec<(i32, i32)> = (0..m * m).map(|k| (cx - R + (k % m) as i32 * coarse, cz - R + (k / m) as i32 * coarse)).collect();
    let g = sample(&cpts, |x, z| world.column(x, z).ground);
    let mut shore = Vec::new();
    for i in 1..m - 1 {
        for j in 1..m - 1 {
            let c = i * m + j;
            let lo = [c, c - 1, c + 1, c - m, c + m].iter().any(|&o| g[o] < 63.0);
            let hi = [c, c - 1, c + 1, c - m, c + m].iter().any(|&o| g[o] >= 63.0);
            if lo && hi {
                shore.push(cpts[c]);
            }
        }
    }
    let found = sample(&shore, |x0, z0| {
        let w = 32 / 2 + 8;
        let k = (2 * w) as usize + 1;
        let cols: Vec<continents::Column> =
            (0..k * k).map(|q| world.column(x0 - w + (q % k) as i32, z0 - w + (q / k) as i32)).collect();
        let at = |dx: i32, dz: i32| &cols[(dz + w) as usize * k + (dx + w) as usize];
        let mut slots = Vec::new();
        let mut pillars = Vec::new();
        let mut notch = 0;
        let mut hoodoo = 0;
        for dz in (-16..16).step_by(2) {
            for dx in (-16..16).step_by(2) {
                let c = at(dx, dz);
                if c.ground < 62.5 && c.water == DRY {
                    // (a wall: three columns running back from it all standing 5+ over the sea)
                    let side = |sx: i32, sz: i32| {
                        (1..=6).any(|s| (0..3).all(|k| at(dx + sx * (s + k), dz + sz * (s + k)).ground >= 68.0))
                    };
                    if (side(1, 0) && side(-1, 0)) || (side(0, 1) && side(0, -1)) {
                        slots.push((x0 + dx, z0 + dz));
                    }
                }
                // a tidal inlet's floor (cut to exactly y 61) against land 3+ over the sea within 2 blocks: a notch
                if c.ground == 61.0 && c.water == DRY {
                    let wall = (-2..=2).any(|a: i32| (-2..=2).any(|b: i32| at(dx + a, dz + b).ground >= 66.0));
                    if wall {
                        notch += 1;
                    }
                }
                // a thin pillar: land 3+ over the sea with the sea 3 blocks off on two opposite sides
                if c.ground >= 66.0 {
                    let sea = |sx: i32, sz: i32| at(dx + 3 * sx, dz + 3 * sz).ground < 62.5;
                    if (sea(1, 0) && sea(-1, 0)) || (sea(0, 1) && sea(0, -1)) {
                        pillars.push((x0 + dx, z0 + dz));
                    }
                }
                if c.ground >= 62.0 && c.ground < 72.0 && c.to_sea < 40.0 {
                    if ecology::surface(&world, x0 + dx, z0 + dz, c) == Some(ecology::B::ErodedBadlands as usize) {
                        hoodoo += 1;
                    }
                }
            }
        }
        (slots, hoodoo, pillars, notch)
    });
    let slots: Vec<(i32, i32)> = found.iter().flat_map(|f| f.0.iter().copied()).collect();
    let pillars: Vec<(i32, i32)> = found.iter().flat_map(|f| f.2.iter().copied()).collect();
    let hoodoo: usize = found.iter().map(|f| f.1).sum();
    let notch: usize = found.iter().map(|f| f.3).sum();
    println!("seed {seed}: inlet floor (y 61) against land 66+ within 2 blocks (2-block samples): {notch}");
    println!(
        "seed {seed}: {} shore cells; sea slots between walls (2-block samples) {}; thin pillars out of the sea {}; eroded badlands within 40 of the sea, 62-72 high: {hoodoo}",
        shore.len(),
        slots.len(),
        pillars.len()
    );
    let mut pg: Vec<((i32, i32), usize)> = Vec::new();
    for &(x, z) in &pillars {
        if let Some(g) = pg.iter_mut().find(|g| (g.0.0 - x).abs() < 48 && (g.0.1 - z).abs() < 48) {
            g.1 += 1;
        } else {
            pg.push(((x, z), 1));
        }
    }
    pg.sort_by(|a, b| b.1.cmp(&a.1));
    println!("  pillar clusters {}: {:?}", pg.len(), &pg[..pg.len().min(8)]);
    // the slots in clusters, a few listed
    let mut groups: Vec<((i32, i32), usize)> = Vec::new();
    for &(x, z) in &slots {
        if let Some(g) = groups.iter_mut().find(|g| (g.0.0 - x).abs() < 48 && (g.0.1 - z).abs() < 48) {
            g.1 += 1;
        } else {
            groups.push(((x, z), 1));
        }
    }
    groups.sort_by(|a, b| b.1.cmp(&a.1));
    println!("  slot clusters {}: {:?}", groups.len(), &groups[..groups.len().min(12)]);
}
