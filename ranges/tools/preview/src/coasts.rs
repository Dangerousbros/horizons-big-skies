//! `ranges-preview coast-mix SEED [R [X Z]]`: what the coast is made of, along every waterline in the middle 2R blocks
//! (R 7000 by default) of tile 0 0, or about X Z. Waterline points are dry land at or over the sea's level beside the open sea, every
//! 4 blocks over the shore's map cells; each is read inland, away from its sea side:
//!
//! (Dry: the ground at 62 or over, its top block at y 62 flush with the water or higher; the sea: under 62.)
//! - cliff: the land 8+ over the sea within 6 blocks (a sea cliff, a fjord wall, a bluff);
//! - else by the top block at the waterline: sand, gravel (shingle), stone (bare rock, cobbles, stony shore), snow
//!   (a snowy beach or snow on the ground), grass (grass, dirt, podzol, moss: land running down to the sea with no
//!   shore of its own), mud (mud, clay, a mangrove's), other.
//!
//! By climate (the waterline's temperature class) and by relief (the land 32-64 blocks inland: low under 8 over the
//! sea, middle under 30, high). A sand beach's width is the run of sand from the waterline inland. A few places of
//! each kind are listed, for views.
use crate::continents::{self, DRY, World, ecology, surface};
use std::{collections::HashMap, sync::Arc, thread};

const KINDS: [&str; 7] = ["cliff", "sand", "gravel", "stone", "snow", "grass", "mud"];
const CLASSES: [&str; 5] = ["frozen", "cold", "temperate", "warm", "hot"];
const RELIEF: [&str; 3] = ["low", "middle", "high"];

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

/// The kind of top block at a dry column (an index into KINDS, never 0).
pub fn top(world: &Arc<World>, x: i32, z: i32) -> usize {
    top_why(world, x, z).0
}

/// The kind of top block and why: 0 steep, 1 a cover code, 2 the biome's own ground; and the code or biome.
pub fn top_why(world: &Arc<World>, x: i32, z: i32) -> (usize, usize, i32) {
    let c = world.cached_column(x, z);
    if surface::slope(world, x, z) >= surface::STEEP {
        return (3, 0, 0);
    }
    let code = surface::land_cover(world, x, z);
    // (snow lies on a snowy biome's shore whatever its ground)
    let snowy = ecology::surface(world, x, z, &c).is_some_and(|b| {
        [ecology::B::SnowyBeach, ecology::B::SnowyTaiga, ecology::B::SnowyPlains].iter().any(|&v| v as usize == b)
    });
    if snowy {
        return (4, 1, code as i32);
    }
    if code >= 0.0 {
        return (match code as i32 {
            3 => 2,
            4 | 15 | 16 => 1,
            5 | 6 => 6,
            14 | 21 => 4,
            1 | 8 | 9 | 10 | 11 => 5,
            _ => 3,
        }, 1, code as i32);
    }
    use ecology::B;
    let Some(bi) = ecology::surface(world, x, z, &c) else { return (3, 2, -1) };
    let b = ecology::NAMES[bi];
    let is = |v: B| b == ecology::NAMES[v as usize];
    (if is(B::Beach) || is(B::Desert) {
        1
    } else if is(B::StonyShore) || is(B::StonyPeaks) || is(B::JaggedPeaks) {
        3
    } else if is(B::SnowyBeach) || is(B::SnowyPlains) || is(B::SnowyTaiga) || is(B::SnowySlopes) || is(B::IceSpikes) || is(B::FrozenPeaks) || is(B::Grove) {
        4
    } else if is(B::MangroveSwamp) || is(B::Swamp) || is(B::MushroomFields) {
        6
    } else if is(B::Badlands) || is(B::WoodedBadlands) || is(B::ErodedBadlands) {
        3
    } else {
        5
    }, 2, bi as i32)
}

pub struct Point {
    pub x: i32,
    pub z: i32,
    pub kind: usize,
    pub class: usize,
    pub relief: usize,
    pub width: i32,
}

/// The waterline points about one shore cell (its corner x0 z0, `cell` blocks across), every `step` blocks.
pub fn waterline(world: &Arc<World>, x0: i32, z0: i32, cell: i32, step: i32) -> Vec<Point> {
    let mut out = Vec::new();
    let sea = |x: i32, z: i32| {
        let c = world.cached_column(x, z);
        c.ground < 62.0 && c.water == DRY && c.to_sea <= 0.0
    };
    for z in (z0..z0 + cell).step_by(step as usize) {
        for x in (x0..x0 + cell).step_by(step as usize) {
            let c = world.cached_column(x, z);
            if c.ground < 62.0 || c.water != DRY {
                continue;
            }
            let Some(&(dx, dz)) = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().find(|&&(dx, dz)| sea(x + dx, z + dz)) else { continue };
            let (ix, iz) = (-dx, -dz);
            let g = |k: i32| world.cached_column(x + ix * k, z + iz * k).ground;
            let rise = (1..=6).map(g).fold(f32::MIN, f32::max) - 63.0;
            let back = (32..=64).step_by(8).map(g).fold(f32::MIN, f32::max) - 63.0;
            let relief = if back < 8.0 { 0 } else if back < 30.0 { 1 } else { 2 };
            let kind = if rise >= 8.0 { 0 } else { top(world, x, z) };
            let width = if kind == 1 {
                (0..24).take_while(|&k| {
                    let (bx, bz) = (x + ix * k, z + iz * k);
                    let b = world.cached_column(bx, bz);
                    b.water == DRY && b.ground >= 62.0 && top(world, bx, bz) == 1
                })
                .count() as i32
            } else {
                0
            };
            if std::env::var("COAST_WHY").is_ok() && kind != 0 {
                let (_, why, what) = top_why(world, x, z);
                let what = if why == 2 && what >= 0 { ecology::NAMES[what as usize].to_string() } else { what.to_string() };
                println!("why {x} {z} kind {} relief {relief} rise {rise:.1} slope {:.2} why {why} {what}", KINDS[kind], surface::slope(world, x, z));
            }
            out.push(Point { x, z, kind, class: ecology::class(&c).min(4), relief, width });
        }
    }
    out
}

pub fn mix(seed: i64, r: i32, at: Option<(i32, i32)>) {
    let world: Arc<World> = continents::world(seed);
    let (cx, cz) = at.unwrap_or_else(|| {
        let (x, z) = crate::measure::tile_centre(&world);
        (x as i32, z as i32)
    });
    // the shore's map cells (coarse), then every 2 blocks over them
    let coarse = 32;
    let m = (2 * r / coarse) as usize;
    let cpts: Vec<(i32, i32)> = (0..m * m).map(|k| (cx - r + (k % m) as i32 * coarse, cz - r + (k / m) as i32 * coarse)).collect();
    let g = sample(&cpts, |x, z| world.column(x, z).ground);
    let mut shore = Vec::new();
    for i in 1..m - 1 {
        for j in 1..m - 1 {
            let c = i * m + j;
            let near = [c, c - 1, c + 1, c - m, c + m, c - m - 1, c - m + 1, c + m - 1, c + m + 1];
            if near.iter().any(|&o| g[o] < 63.0) && near.iter().any(|&o| g[o] >= 63.0) {
                shore.push(cpts[c]);
            }
        }
    }
    let pts: Vec<Point> = sample(&shore, |x, z| waterline(&world, x, z, coarse, 2)).into_iter().flatten().collect();
    let n = pts.len().max(1) as f64;
    println!("seed {seed}: {} waterline points (every 2 blocks over {} shore cells, R {r} about {cx} {cz})", pts.len(), shore.len());
    let row = |name: &str, sel: &dyn Fn(&Point) -> bool| {
        let v: Vec<&Point> = pts.iter().filter(|p| sel(p)).collect();
        let t = v.len().max(1) as f64;
        let mut s = format!("{name:<16} {:>6} ({:>4.1}%)", v.len(), 100.0 * v.len() as f64 / n);
        for k in 0..KINDS.len() {
            s += &format!("  {} {:>4.1}", KINDS[k], 100.0 * v.iter().filter(|p| p.kind == k).count() as f64 / t);
        }
        let sand: Vec<i32> = v.iter().filter(|p| p.kind == 1).map(|p| p.width).collect();
        if !sand.is_empty() {
            let mut w = sand.clone();
            w.sort();
            s += &format!("  | sand width median {} mean {:.1}", w[w.len() / 2], w.iter().sum::<i32>() as f64 / w.len() as f64);
        }
        println!("{s}");
    };
    row("all", &|_| true);
    for (k, name) in CLASSES.iter().enumerate() {
        row(name, &|p| p.class == k);
    }
    for (k, name) in RELIEF.iter().enumerate() {
        row(&format!("relief {name}"), &|p| p.relief == k);
    }
    for (k, name) in CLASSES.iter().enumerate() {
        for (j, rn) in RELIEF.iter().enumerate() {
            row(&format!("{name}/{rn}"), &|p| p.class == k && p.relief == j);
        }
    }
    // a few places of each kind in each climate (spread out: one per 1500-block square)
    let mut seen: HashMap<(usize, usize, i32, i32), (i32, i32)> = HashMap::new();
    for p in &pts {
        seen.entry((p.class, p.kind, p.x.div_euclid(1500), p.z.div_euclid(1500))).or_insert((p.x, p.z));
    }
    for (c, cn) in CLASSES.iter().enumerate() {
        for (k, kn) in KINDS.iter().enumerate() {
            let mut v: Vec<(i32, i32)> = seen.iter().filter(|(q, _)| q.0 == c && q.1 == k).map(|(_, &p)| p).collect();
            v.sort();
            if !v.is_empty() {
                let list: Vec<String> = v.iter().take(4).map(|(x, z)| format!("{x} {z}")).collect();
                println!("places {cn} {kn}: {}", list.join(", "));
            }
        }
    }
}

/// `ranges-preview isles SEED X Z R`: the tropical islands within R blocks of X Z (world blocks), with their kind and
/// whether they stand (warm open sea: the ground there over the sea).
pub fn isles(seed: i64, x: i32, z: i32, r: i32) {
    let world: Arc<World> = continents::world(seed);
    let (px, pz) = world.map_point(x, z);
    for (ix, iz, kind) in continents::isles::near(world.seed(), px, pz, f64::from(r)) {
        // (back to the world: the map point's offset from px pz, as near as the warp allows)
        let (wx, wz) = (x + (ix - px).round() as i32, z + (iz - pz).round() as i32);
        let c = world.column(wx, wz);
        // (only those out on the sea's side of the map)
        if c.to_sea > 0.0 {
            continue;
        }
        let stands = c.ground >= 62.0;
        println!("{kind} at {wx} {wz}: ground {:.1} temperature {:.2}{}", c.ground, c.temperature, if stands { "" } else { " (not standing)" });
    }
}

/// `ranges-preview palms SEED X0 Z0 X1 Z1`: the palms in a box: how many, their heights, and a few places.
pub fn palms(seed: i64, x0: i32, z0: i32, x1: i32, z1: i32) {
    let world: Arc<World> = continents::world(seed);
    let rows: Vec<(i32, i32)> = (z0..=z1).map(|z| (x0, z)).collect();
    let found: Vec<(i32, i32, usize)> = sample(&rows, |_, z| {
        (x0..=x1).filter_map(|x| continents::shores::palm(&world, x, z).map(|v| (x, z, v.len()))).collect::<Vec<_>>()
    })
    .into_iter()
    .flatten()
    .collect();
    println!("{} palms in {}x{} blocks", found.len(), x1 - x0 + 1, z1 - z0 + 1);
    for (x, z, n) in found.iter().take(12) {
        println!("palm at {x} {z} ({n} blocks)");
    }
}
