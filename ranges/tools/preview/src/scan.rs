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
    // each sample's biome, and its climate's place: 0 sea, 1 arid, 2 the dry fringe, 3 other land
    let both: Vec<(Option<usize>, u8)> = sample(&points, |x, z| {
        let c = world.column(x, z);
        let b = ecology::surface(&world, x, z, &c);
        let state = if b.is_none() {
            0
        } else if ecology::arid(&c) {
            1
        } else if ecology::in_fringe(&world, x, z, &c) {
            2
        } else {
            3
        };
        (b, state)
    });
    let ids: Vec<Option<usize>> = both.iter().map(|p| p.0).collect();
    let state: Vec<u8> = both.iter().map(|p| p.1).collect();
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
    // the dry fringe's width: from the arid country out through the fringe (4-connected steps of STEP blocks), read
    // where the fringe ends against other land (0 where the arid country meets it directly) and against the sea
    let mut dist = vec![u32::MAX; n * n];
    let mut queue = std::collections::VecDeque::new();
    for c in 0..n * n {
        if state[c] == 1 {
            dist[c] = 0;
            queue.push_back(c);
        }
    }
    let near = |c: usize| {
        let (i, j) = ((c / n) as i64, (c % n) as i64);
        [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().filter_map(move |(di, dj)| {
            let (a, b) = (i + di, j + dj);
            (a >= 0 && b >= 0 && a < n as i64 && b < n as i64).then(|| a as usize * n + b as usize)
        })
    };
    while let Some(c) = queue.pop_front() {
        for o in near(c) {
            if state[o] == 2 && dist[o] == u32::MAX {
                dist[o] = dist[c] + 1;
                queue.push_back(o);
            }
        }
    }
    let (mut green, mut sea) = (Vec::new(), Vec::new());
    for c in 0..n * n {
        match state[c] {
            3 => {
                if let Some(d) = near(c).filter(|&o| state[o] == 1 || state[o] == 2).map(|o| dist[o]).filter(|&d| d != u32::MAX).min() {
                    green.push(d as f64 * STEP as f64);
                }
            }
            1 | 2 if dist[c] != u32::MAX && near(c).any(|o| state[o] == 0) => sea.push(dist[c] as f64 * STEP as f64),
            _ => {}
        }
    }
    let spread = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let q = |p: f64| v.get(((v.len() as f64 - 1.0) * p).round() as usize).copied().unwrap_or(f64::NAN);
        let none = v.iter().filter(|&&d| d == 0.0).count();
        format!(
            "p10 {:.0}, p50 {:.0}, p90 {:.0} blocks, none {:.0}% (of {})",
            q(0.1),
            q(0.5),
            q(0.9),
            100.0 * none as f64 / v.len().max(1) as f64,
            v.len()
        )
    };
    println!("  dry fringe width where the arid country meets other land: {}", spread(&mut green));
    println!("  dry fringe width where the arid country reaches the sea: {}", spread(&mut sea));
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

/// `ranges-preview arcs SEED`: biome edges that run as near-perfect arcs of a circle (a radial field or a distance's
/// contour showing through). Every 16 blocks over the middle 14 km: at each 4th point on the edge between two biomes,
/// a circle is fitted to the same edge within ARC_WINDOW blocks (900); an arc is a fit within ARC_RMS blocks (5) over
/// ARC_DEG degrees (60) or more of it, its radius 150 to 3000 (a straight edge is no arc).
pub fn arcs(seed: i64) {
    const R: i32 = 7000;
    const STEP: i32 = 16;
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    #[allow(non_snake_case)]
    let (WINDOW, ARC_RMS, ARC_DEG) = (env("ARC_WINDOW", 900.0), env("ARC_RMS", 5.0), env("ARC_DEG", 60.0));
    let world: Arc<World> = continents::world(seed);
    let (cx, cz) = centre(&world);
    let n = (2 * R / STEP) as usize;
    let points: Vec<(i32, i32)> = (0..n * n).map(|k| (cx - R + (k % n) as i32 * STEP, cz - R + (k / n) as i32 * STEP)).collect();
    // each sample's biome, and its climate's place (1 arid, 2 the dry fringe, 3 other land)
    let both: Vec<(Option<usize>, u8)> = sample(&points, |x, z| {
        let c = world.column(x, z);
        let b = ecology::surface(&world, x, z, &c);
        let state = if b.is_none() {
            0
        } else if ecology::arid(&c) {
            1
        } else if ecology::in_fringe(&world, x, z, &c) {
            2
        } else {
            3
        };
        (b, state)
    });
    let name = |b: usize| ecology::NAMES[b].trim_start_matches("minecraft:").to_string();
    // edge points: between a sample and its right or lower neighbour, both land, of different biomes; and the
    // climate's own edges (the dry country against other land, the arid country against its fringe), whatever the
    // biomes either side
    let mut edge: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
    for c in 0..n * n {
        let (i, j) = (c / n, c % n);
        for o in [(i + 1 < n).then(|| c + n), (j + 1 < n).then(|| c + 1)].into_iter().flatten() {
            let ((Some(a), sa), (Some(b), sb)) = (both[c], both[o]) else { continue };
            let (pa, pb) = (points[c], points[o]);
            let at = (f64::from(pa.0 + pb.0) / 2.0, f64::from(pa.1 + pb.1) / 2.0);
            if a != b {
                let (a, b) = (a.min(b), a.max(b));
                edge.entry(format!("{} | {}", name(a), name(b))).or_default().push(at);
            }
            if (sa == 3) != (sb == 3) {
                edge.entry("dry country | other land".into()).or_default().push(at);
            }
            if (sa == 1) != (sb == 1) && sa != 3 && sb != 3 {
                edge.entry("arid | dry fringe".into()).or_default().push(at);
            }
        }
    }
    let mut found: Vec<(f64, f64, f64, f64, f64, String)> = Vec::new();
    for (label, pts) in &edge {
        if pts.len() < 40 {
            continue;
        }
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        let key = |x: f64, z: f64| ((x / WINDOW).floor() as i32, (z / WINDOW).floor() as i32);
        for (k, &(x, z)) in pts.iter().enumerate() {
            grid.entry(key(x, z)).or_default().push(k);
        }
        // (ARC_AT="x,z": the fit at the edge point of each kind nearest there, printed)
        let probe: Option<(f64, f64)> = std::env::var("ARC_AT").ok().and_then(|v| {
            let p: Vec<f64> = v.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            (p.len() == 2).then(|| (p[0], p[1]))
        });
        let probe_k = probe.and_then(|(qx, qz)| {
            pts.iter().enumerate().min_by(|a, b| (a.1.0 - qx).hypot(a.1.1 - qz).total_cmp(&(b.1.0 - qx).hypot(b.1.1 - qz))).filter(|(_, p)| (p.0 - qx).hypot(p.1 - qz) < 100.0).map(|(k, _)| k)
        });
        for (k, &(x, z)) in pts.iter().enumerate().filter(|(k, _)| k % 4 == 0 || Some(*k) == probe_k) {
            let (gx, gz) = key(x, z);
            // the edge's points within the window joined to this one along the edge (each within 1.6 samples of the
            // next): one curve, not every stretch of the same kind of edge nearby
            let mut cand: Vec<usize> = Vec::new();
            for dz in -1..=1 {
                for dx in -1..=1 {
                    for &m in grid.get(&(gx + dx, gz + dz)).map_or(&[][..], |v| &v[..]) {
                        let (px, pz) = pts[m];
                        if (px - x).hypot(pz - z) <= WINDOW {
                            cand.push(m);
                        }
                    }
                }
            }
            let link = 1.6 * f64::from(STEP);
            let mut joined = vec![false; cand.len()];
            let Some(start) = cand.iter().position(|&m| m == k) else { continue };
            joined[start] = true;
            let mut stack = vec![start];
            while let Some(a) = stack.pop() {
                let (ax, az) = pts[cand[a]];
                for b in 0..cand.len() {
                    if !joined[b] && (pts[cand[b]].0 - ax).hypot(pts[cand[b]].1 - az) <= link {
                        joined[b] = true;
                        stack.push(b);
                    }
                }
            }
            let near: Vec<(f64, f64)> =
                cand.iter().zip(&joined).filter(|(_, j)| **j).map(|(&m, _)| (pts[m].0 - x, pts[m].1 - z)).collect();
            if near.len() < 30 {
                continue;
            }
            // Kasa's fit: x^2 + z^2 + D x + E z + F = 0, least squares
            let (mut m, mut v) = ([[0.0f64; 3]; 3], [0.0f64; 3]);
            for &(px, pz) in &near {
                let row = [px, pz, 1.0];
                let rhs = -(px * px + pz * pz);
                for r in 0..3 {
                    for c in 0..3 {
                        m[r][c] += row[r] * row[c];
                    }
                    v[r] += row[r] * rhs;
                }
            }
            let Some([d, e, f]) = solve3(m, v) else { continue };
            let (ox, oz) = (-d / 2.0, -e / 2.0);
            let r2 = ox * ox + oz * oz - f;
            if r2 <= 0.0 {
                continue;
            }
            let radius = r2.sqrt();
            if !(150.0..=3000.0).contains(&radius) {
                continue;
            }
            let rms = (near.iter().map(|&(px, pz)| ((px - ox).hypot(pz - oz) - radius).powi(2)).sum::<f64>() / near.len() as f64).sqrt();
            // the angle the window's points cover about the centre
            let mut ang: Vec<f64> = near.iter().map(|&(px, pz)| (pz - oz).atan2(px - ox)).collect();
            ang.sort_by(f64::total_cmp);
            let gap = ang.windows(2).map(|w| w[1] - w[0]).fold(ang[0] + std::f64::consts::TAU - ang[ang.len() - 1], f64::max);
            let covered = (std::f64::consts::TAU - gap).to_degrees();
            if Some(k) == probe_k {
                println!("  at {x:.0} {z:.0} ({label}): radius {radius:.0}, rms {rms:.1}, {covered:.0} degrees, {} points", near.len());
            }
            if rms <= ARC_RMS && covered >= ARC_DEG {
                let _ = k;
                found.push((x, z, radius, rms, covered, label.clone()));
            }
        }
    }
    // one line per place (within 600 blocks of an earlier one, the same arc)
    found.sort_by(|p, q| p.3.total_cmp(&q.3));
    let mut places: Vec<(f64, f64, f64, f64, f64, String, usize)> = Vec::new();
    for f in found {
        if let Some(p) = places.iter_mut().find(|p| (p.0 - f.0).hypot(p.1 - f.1) < 600.0) {
            p.6 += 1;
        } else {
            places.push((f.0, f.1, f.2, f.3, f.4, f.5, 1));
        }
    }
    println!("seed {seed}: biome edges fitting a circle within {ARC_RMS} blocks over {ARC_DEG}+ degrees ({WINDOW}-block windows): {} places", places.len());
    for p in places.iter().take(20) {
        println!("  {:.0} {:.0}: radius {:.0}, rms {:.1}, {:.0} degrees, {} ({} windows)", p.0, p.1, p.2, p.3, p.4, p.5, p.6);
    }
}

fn solve3(m: [[f64; 3]; 3], v: [f64; 3]) -> Option<[f64; 3]> {
    let det = |a: [[f64; 3]; 3]| {
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    };
    let d = det(m);
    if d.abs() < 1e-9 {
        return None;
    }
    let mut out = [0.0; 3];
    for k in 0..3 {
        let mut a = m;
        for r in 0..3 {
            a[r][k] = v[r];
        }
        out[k] = det(a) / d;
    }
    Some(out)
}

/// Boulders (continents::boulders, docs/small-scale.md item 1): on 64 squares of 192 blocks on a 1600-block grid over
/// the middle 12 km, the share of open ground (dry land out of the groves, not steep, off the shore) with a boulder
/// standing 2+ blocks out of the ground within 40 blocks, by country; and the boulders a km² by height.
pub fn boulders(seed: i64) {
    use continents::boulders;
    let world: Arc<World> = continents::world(seed);
    let (cx, cz) = centre(&world);
    const SQ: i32 = 192;
    const NEAR: f64 = 40.0;
    let squares: Vec<(i32, i32)> =
        (0..64).map(|k| (cx - 6000 + (k % 8) * 1600 + 700, cz - 6000 + (k / 8) * 1600 + 700)).collect();
    // per square: open columns by country [grass, cold, woods' edges, dry] (all, near), boulders by height, erratics
    type Tally = ([(u32, u32); 4], [u32; 5], u32, u32);
    let tallies: Vec<Tally> = sample(&squares, |x0, z0| {
        let bs = boulders::near(&world, x0 - 48, z0 - 48, x0 + SQ + 48, z0 + SQ + 48);
        let mut t: Tally = ([(0, 0); 4], [0; 5], 0, 0);
        for b in &bs {
            if b.x >= f64::from(x0) && b.x < f64::from(x0 + SQ) && b.z >= f64::from(z0) && b.z < f64::from(z0 + SQ) {
                let h = b.height();
                let k = if h < 2.0 { 0 } else if h < 3.0 { 1 } else if h < 4.0 { 2 } else if h < 5.0 { 3 } else { 4 };
                t.1[k] += 1;
                t.2 += u32::from(b.erratic);
            }
        }
        let big: Vec<&boulders::Boulder> = bs.iter().filter(|b| b.height() >= 2.0).collect();
        for z in (z0..z0 + SQ).step_by(4) {
            for x in (x0..x0 + SQ).step_by(4) {
                let c = world.cached_column(x, z);
                if c.water > DRY || c.ground < ecology::SEA + 1.0 || c.slope > 0.7 || c.to_sea < 8.0 {
                    continue;
                }
                let st = ecology::stand(&world, x, z);
                if st.grove > 0.5 {
                    continue;
                }
                t.3 += 1;
                let Some(bi) = st.biome else { continue };
                let n = ecology::NAMES[bi];
                let k = if ecology::arid(&c) || n.contains("savanna") || n.contains("badlands") || n.contains("desert") {
                    3
                } else if st.snowy || ecology::class(&c) <= 1 {
                    1
                } else if n.contains("plains") || n.contains("meadow") {
                    0
                } else {
                    2
                };
                let (fx, fz) = (f64::from(x), f64::from(z));
                let near = big.iter().any(|b| (b.x - fx).hypot(b.z - fz) <= NEAR);
                t.0[k].0 += 1;
                t.0[k].1 += u32::from(near);
            }
        }
        t
    });
    let mut open = [(0u32, 0u32); 4];
    let mut by_h = [0u32; 5];
    let (mut erratics, mut land) = (0u32, 0u32);
    for t in &tallies {
        for k in 0..4 {
            open[k].0 += t.0[k].0;
            open[k].1 += t.0[k].1;
        }
        for k in 0..5 {
            by_h[k] += t.1[k];
        }
        erratics += t.2;
        land += t.3;
    }
    let all: (u32, u32) = open.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let pc = |p: (u32, u32)| 100.0 * f64::from(p.1) / f64::from(p.0.max(1));
    println!(
        "seed {seed}: open ground with a boulder 2+ high within {NEAR:.0} blocks: {:.0}% (grass {:.0}%, cold {:.0}%, woods' open ground {:.0}%, dry {:.0}%; of {} samples)",
        pc(all), pc(open[0]), pc(open[1]), pc(open[2]), pc(open[3]), all.0
    );
    let km2 = 64.0 * f64::from(SQ * SQ) / 1e6;
    let total: u32 = by_h.iter().sum();
    println!(
        "  boulders a km2 (all ground): {:.0}; standing under 2 / 2-3 / 3-4 / 4-5 / 5+ blocks: {:.0} / {:.0} / {:.0} / {:.0} / {:.0}; erratics {:.1}",
        f64::from(total) / km2,
        f64::from(by_h[0]) / km2, f64::from(by_h[1]) / km2, f64::from(by_h[2]) / km2, f64::from(by_h[3]) / km2, f64::from(by_h[4]) / km2,
        f64::from(erratics) / km2
    );
    let _ = land;
    // a few erratics and big strew boulders to look at
    let mut shown = 0;
    for (i, &(x0, z0)) in squares.iter().enumerate().step_by(3) {
        let bs = boulders::near(&world, x0, z0, x0 + SQ, z0 + SQ);
        let open = |b: &&boulders::Boulder| {
            let st = ecology::stand(&world, b.x as i32, b.z as i32);
            let n = st.biome.map_or("", |i| ecology::NAMES[i]);
            world.cached_column(b.x as i32, b.z as i32).slope < 0.25 && ["plains", "meadow", "taiga", "tundra", "snowy_plains"].iter().any(|w| n.contains(w))
        };
        if let Some(b) = bs.iter().filter(open).find(|b| b.erratic).or_else(|| bs.iter().filter(open).max_by(|a, b| a.height().total_cmp(&b.height()))) {
            print!("{} [{:.0} {:.0} h{:.1}{}]", if shown == 0 { "  to look at:" } else { "" }, b.x, b.z, b.height(), if b.erratic { " erratic" } else { "" });
            shown += 1;
        }
        if shown >= 8 || i > 60 {
            break;
        }
    }
    println!();
}

/// Glaciers (continents::glaciers, docs/small-scale.md item 2): over the middle 12 km on an 8-block grid, the valley
/// and cirque glaciers (8-connected patches of ice), their area, the proglacial lakes; and a few of each to look at.
pub fn glaciers(seed: i64) {
    use continents::glaciers;
    let world: Arc<World> = continents::world(seed);
    let (cx, cz) = centre(&world);
    const STEP: i32 = 8;
    const HALF: i32 = 6000;
    let n = (2 * HALF / STEP) as usize;
    let rows: Vec<(i32, i32)> = (0..n as i32).map(|j| (cx - HALF, cz - HALF + j * STEP)).collect();
    // per sample: 0 none, 1 valley ice, 2 cirque ice; and 4 a trough's stream in the cold high country (within 6
    // blocks of it: its length), 8 cold high ground (the cold country within 40 blocks under the snow line or over)
    let both: Vec<Vec<(u8, u8)>> = sample(&rows, |x0, z| {
        (0..n as i32)
            .map(|i| {
                let x = x0 + i * STEP;
                let (t, v) = glaciers::ice(&world, x, z);
                let c = world.cached_column(x, z);
                let cold = c.ground >= 100.0
                    && continents::ecology::class(&c) <= 1
                    && f64::from(c.ground) > continents::surface::snow_line(f64::from(c.temperature)) - 40.0;
                let trough = c.to_sea > 64.0 && continents::ecology::class(&c) <= 1 && c.trough >= 0.8 && c.ground > 64.0;
                let floor = trough && c.to_water < 6.0;
                let k = if t <= 0.0 { 0 } else if v { 1 } else { 2 };
                (k, u8::from(floor) * 4 + u8::from(cold) * 8 + u8::from(trough) * 16)
            })
            .collect()
    });
    let grid: Vec<Vec<u8>> = both.iter().map(|r| r.iter().map(|p| p.0).collect()).collect();
    let (mut cold, mut iced, mut floor, mut floor_iced) = (0usize, 0usize, 0usize, 0usize);
    let (mut troughs, mut troughs_iced) = (0usize, 0usize);
    for r in &both {
        for &(k, f) in r {
            troughs += usize::from(f & 16 != 0);
            troughs_iced += usize::from(f & 16 != 0 && k == 1);
            cold += usize::from(f & 8 != 0);
            iced += usize::from(k != 0);
            floor += usize::from(f & 4 != 0);
            floor_iced += usize::from(f & 4 != 0 && k == 1);
        }
    }
    let a = f64::from(STEP * STEP);
    // (a stream's band 12 blocks wide: its length is the band's area over 12)
    println!(
        "seed {seed}: cold high ground {:.2} km2, under ice {:.2} km2 ({:.0}%); the cold troughs' streams {:.1} km long, {:.1} km of them under ice ({:.0}%); their floors {:.2} km2, {:.0}% under ice",
        cold as f64 * a / 1e6,
        iced as f64 * a / 1e6,
        100.0 * iced as f64 / cold.max(1) as f64,
        floor as f64 * a / 12.0 / 1e3,
        floor_iced as f64 * a / 12.0 / 1e3,
        100.0 * floor_iced as f64 / floor.max(1) as f64,
        troughs as f64 * a / 1e6,
        100.0 * troughs_iced as f64 / troughs.max(1) as f64
    );
    let mut seen = vec![false; n * n];
    let mut patches: Vec<(u8, usize, i32, i32)> = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let k = grid[j][i];
            if k == 0 || seen[j * n + i] {
                continue;
            }
            let mut stack = vec![(i, j)];
            seen[j * n + i] = true;
            let mut size = 0;
            while let Some((a, b)) = stack.pop() {
                size += 1;
                for db in -1i64..=1 {
                    for da in -1i64..=1 {
                        let (p, q) = (a as i64 + da, b as i64 + db);
                        if p < 0 || q < 0 || p >= n as i64 || q >= n as i64 {
                            continue;
                        }
                        let (p, q) = (p as usize, q as usize);
                        if grid[q][p] == k && !seen[q * n + p] {
                            seen[q * n + p] = true;
                            stack.push((p, q));
                        }
                    }
                }
            }
            patches.push((k, size, cx - HALF + i as i32 * STEP, cz - HALF + j as i32 * STEP));
        }
    }
    let cell = f64::from(STEP * STEP);
    for (k, name) in [(1u8, "valley"), (2, "cirque")] {
        let mut ps: Vec<&(u8, usize, i32, i32)> = patches.iter().filter(|p| p.0 == k && p.1 >= 2).collect();
        ps.sort_by_key(|p| std::cmp::Reverse(p.1));
        let area: f64 = ps.iter().map(|p| p.1 as f64 * cell).sum();
        println!(
            "seed {seed}: {name} glaciers {} ({:.2} km2; largest {:.3} km2){}",
            ps.len(),
            area / 1e6,
            ps.first().map_or(0.0, |p| p.1 as f64 * cell / 1e6),
            ps.iter().take(4).map(|p| format!(" [{} {}]", p.2, p.3)).collect::<String>()
        );
    }
    let lakes = glaciers::lakes_near(&world, cx - HALF, cz - HALF, cx + HALF, cz + HALF);
    let cells: Vec<usize> = lakes
        .iter()
        .map(|l| {
            let r = l.r as i32 + 4;
            let mut k = 0;
            for z in (l.z as i32 - r)..=(l.z as i32 + r) {
                for x in (l.x as i32 - r)..=(l.x as i32 + r) {
                    k += usize::from(glaciers::in_lake(&world, x, z));
                }
            }
            k
        })
        .collect();
    println!(
        "  proglacial lakes {} (of 40+ blocks: {}; median {} blocks){}",
        lakes.len(),
        cells.iter().filter(|&&k| k >= 40).count(),
        { let mut c = cells.clone(); c.sort(); c.get(c.len() / 2).copied().unwrap_or(0) },
        lakes.iter().take(5).map(|l| format!(" [{:.0} {:.0} r{:.0} L{}]", l.x, l.z, l.r, l.level)).collect::<String>()
    );
}

/// A map of the glaciers about x z (size blocks, a pixel each 2 blocks) to a PPM: ground shaded by height, the trough's
/// floor greened, streams dark blue, valley ice white-blue, cirque ice cyan, lakes light blue; and the profile.
pub fn glacier_map(seed: i64, x0: i32, z0: i32, size: i32, out: &str) {
    use continents::glaciers;
    let world: Arc<World> = continents::world(seed);
    let px = size / 2;
    let rows: Vec<(i32, i32)> = (0..px).map(|j| (x0, z0 + 2 * j)).collect();
    let img: Vec<Vec<[u8; 3]>> = sample(&rows, |x0, z| {
        (0..px)
            .map(|i| {
                let x = x0 + 2 * i;
                let c = world.cached_column(x, z);
                let (t, v) = glaciers::ice(&world, x, z);
                if glaciers::in_lake(&world, x, z) {
                    return [150, 200, 255];
                }
                if t > 0.0 {
                    let k = (200.0 + 3.0 * t).min(255.0) as u8;
                    return if v { [k, k, 255] } else { [80, 230, 230] };
                }
                if c.water > DRY {
                    return if c.to_sea <= 0.0 { [20, 40, 120] } else { [20, 60, 200] };
                }
                let g = ((c.ground - 60.0) * 0.8).clamp(0.0, 200.0) as u8;
                let tr = (c.trough * 60.0) as u8;
                let e = glaciers::ela(&world, x, z, &c);
                let red = if f64::from(c.ground) > e { 40 } else { 0 };
                [g.saturating_add(red), g.saturating_add(tr), g]
            })
            .collect()
    });
    let mut s = format!("P6 {px} {px} 255\n").into_bytes();
    for r in &img {
        for p in r {
            s.extend_from_slice(p);
        }
    }
    std::fs::write(out, s).unwrap();
}

/// Places to look at the small-scale detail (docs/small-scale.md): woods' groves by kind, wide streams in the temperate
/// and cold country, scree cones, high cirques.
pub fn detail_sites(seed: i64) {
    use continents::{glaciers, scree};
    let world: Arc<World> = continents::world(seed);
    let (cx, cz) = centre(&world);
    let mut found: HashMap<&str, Vec<(i32, i32)>> = HashMap::new();
    for k in 0..4096 {
        let (x, z) = (cx - 6000 + (k % 64) * 190 + 37, cz - 6000 + (k / 64) * 190 + 53);
        let c = world.cached_column(x, z);
        let st = ecology::stand(&world, x, z);
        let n = st.biome.map_or("", |b| ecology::NAMES[b]);
        let mut put = |name: &'static str| {
            let v = found.entry(name).or_default();
            if v.len() < 4 && v.iter().all(|p| (p.0 - x).abs() + (p.1 - z).abs() > 1500) {
                v.push((x, z));
            }
        };
        // (a level grove all about: the same wood 24 blocks round, away from the water)
        let level = [(16, 0), (-16, 0), (0, 16), (0, -16)].iter().filter(|&&(dx, dz)| {
            let e = world.cached_column(x + dx, z + dz);
            let s = ecology::stand(&world, x + dx, z + dz);
            e.water <= DRY && e.slope < 0.35 && s.grove > 0.5 && (e.ground - c.ground).abs() < 5.0
        }).count() >= 3;
        if c.water <= DRY && st.grove > 0.8 && c.slope < 0.3 && c.to_water > 16.0 && level {
            if n.contains("dark_forest") {
                put("dark forest");
            } else if n.contains("taiga") {
                put("taiga");
            } else if n.contains("birch") || n.ends_with("forest") {
                put("forest");
            }
        }
        if c.water > DRY && c.channel != u32::MAX && c.to_sea > 200.0 && c.current[0].hypot(c.current[1]) > 0.05 {
            put(if ecology::class(&c) <= 1 { "cold stream" } else if ecology::arid(&c) { "dry-country stream" } else { "stream" });
        }
        if glaciers::ice(&world, x, z).0 > 0.0 && !glaciers::ice(&world, x, z).1 {
            put("cirque");
        }
    }
    let mut cones = scree::cones_in(&world, cx - 6000, cz - 6000, cx + 6000, cz - 2000);
    // (cones with open level ground past their toe, to be seen from there)
    cones.retain(|c| {
        let (tx, tz) = ((c.0 + c.4 * c.3 * 1.3) as i32, (c.1 + c.5 * c.3 * 1.3) as i32);
        let e = world.cached_column(tx, tz);
        e.slope < 0.3 && e.water <= DRY && c.2 >= 7.0
    });
    cones.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut names: Vec<_> = found.into_iter().collect();
    names.sort();
    for (k, v) in names {
        println!("  {k}: {v:?}");
    }
    println!(
        "  scree cones (high, open toes; seen from): {:?}",
        cones
            .iter()
            .take(6)
            .map(|c| (
                (c.0 + c.4 * c.3 * 0.5) as i32,
                (c.1 + c.5 * c.3 * 0.5) as i32,
                c.2.round() as i32,
                match (c.4 > 0.0, c.5 > 0.0) { (true, true) => "se", (false, true) => "sw", (true, false) => "ne", _ => "nw" }
            ))
            .collect::<Vec<_>>()
    );
    // the river detail: windows about the coarse points near a stream
    let mut river: HashMap<&str, Vec<(i32, i32)>> = HashMap::new();
    for k in 0..4096 {
        let (x, z) = (cx - 6000 + (k % 64) * 190 + 37, cz - 6000 + (k / 64) * 190 + 53);
        if world.cached_column(x, z).to_water > 40.0 {
            continue;
        }
        for dz in (-32..32).step_by(2) {
            for dx in (-32..32).step_by(2) {
                if let Some(kind) = continents::rivers::site(&world, x + dx, z + dz) {
                    let v = river.entry(kind).or_default();
                    if v.len() < 6 && v.iter().all(|p| (p.0 - x - dx).abs() + (p.1 - z - dz).abs() > 400) {
                        v.push((x + dx, z + dz));
                    }
                }
            }
        }
        if river.len() == 4 && river.values().all(|v| v.len() >= 6) {
            break;
        }
    }
    let mut names: Vec<_> = river.into_iter().collect();
    names.sort();
    for (k, v) in names {
        println!("  river {k}: {v:?}");
    }
}
