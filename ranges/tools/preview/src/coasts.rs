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
    /// Grass or dirt (the biome's soil, kind "grass") within 3 blocks of the sea at this point, a cliff's aside.
    pub grassy: bool,
    /// A palm within 16 blocks (sand points on the warm and hot coasts only; false elsewhere).
    pub palmy: bool,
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
            // (grass or dirt touching the sea: any dry column within 3 blocks, sideways or diagonally; not at a cliff,
            // whose top may be grass)
            let grassy = kind != 0
                && (-3..=3).any(|oz: i32| {
                    (-3..=3).any(|ox: i32| {
                        let b = world.cached_column(x + ox, z + oz);
                        b.water == DRY
                            && b.ground >= 62.0
                            && top(world, x + ox, z + oz) == 5
                            && (-3..=3).any(|qz: i32| (-3..=3).any(|qx: i32| sea(x + ox + qx, z + oz + qz)))
                    })
                });
            let class = ecology::class(&c).min(4);
            let palmy = kind == 1
                && class >= 3
                && ((z - 16).div_euclid(10)..=(z + 16).div_euclid(10)).any(|j| {
                    ((x - 16).div_euclid(10)..=(x + 16).div_euclid(10)).any(|i| {
                        // (each 10-block palm cell's foot)
                        continents::shores::palm_foot(&world, i * 10, j * 10).is_some_and(|(px, pz)| {
                            (px - x).abs() <= 16 && (pz - z).abs() <= 16 && continents::shores::palm(world, px, pz).is_some()
                        })
                    })
                });
            out.push(Point { x, z, kind, class, relief, width, grassy, palmy });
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
        s += &format!("  | grass within 3 {:>4.1}%", 100.0 * v.iter().filter(|p| p.grassy).count() as f64 / t);
        let warm_sand = v.iter().filter(|p| p.kind == 1 && p.class >= 3).count();
        if warm_sand > 0 {
            s += &format!("  | palms by warm sand {:>4.1}%", 100.0 * v.iter().filter(|p| p.palmy).count() as f64 / warm_sand as f64);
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

/// Geysers whose sinter cone would spill far down: each Yellowstone site's geysers within R of the centre, and the
/// deepest drop of the ground under its level 6 to 60 blocks out (the white canyon slope of playtest 37).
pub fn geysers(seed: i64, r: i32) {
    use continents::geothermal;
    let world = continents::world(seed);
    let (cx, cz) = (0, 0);
    let n = r / geothermal::CELL + 1;
    for j in -n..=n {
        for i in -n..=n {
            let Some(s) = geothermal::site(&world, cx / geothermal::CELL + i, cz / geothermal::CELL + j) else { continue };
            println!("site {} {:.0} {:.0} r {:.0} ground {:.0}: {:?}", s.kind.name(), s.x, s.z, s.r, s.ground, s.kit);
            for p in s.pools.iter().filter(|p| p.form == geothermal::Form::Geyser) {
                let mut worst = (0, 0.0, 0, 0);
                for k in 0..32 {
                    let a = f64::from(k) * std::f64::consts::TAU / 32.0;
                    for d in (6..=60).step_by(3) {
                        let (x, z) = ((p.x + f64::from(d) * a.cos()) as i32, (p.z + f64::from(d) * a.sin()) as i32);
                        let g = world.cached_column(x, z).ground;
                        let drop = p.level - g.floor() as i32;
                        let cone = p.level + 1 - (f64::from(d) * 0.55).ceil() as i32;
                        let over = cone - g.floor() as i32;
                        if over > worst.0 {
                            worst = (over, f64::from(d), x, z);
                        }
                        let _ = drop;
                    }
                }
                println!("{} site {:.0} {:.0}  geyser {:.0} {} {:.0}: cone over ground by {} at {} out ({} {})", s.kind.name(), s.x, s.z, p.x, p.level, p.z, worst.0, worst.1, worst.2, worst.3);
            }
        }
    }
}

/// The rock pools' sites within r of 0 0 (each pool cell's centre, if a pool may lie there; its rim is judged on the
/// blocks): how many, and the densest 600-block squares (for `go.cmd rockpools`).
pub fn pools(seed: i64, r: i32) {
    use std::collections::HashMap;
    let world = continents::world(seed);
    let p = continents::shores::POOL.0;
    let mut n = 0;
    let mut squares: HashMap<(i32, i32), (usize, i32, i32)> = HashMap::new();
    for j in -r / p..=r / p {
        for i in -r / p..=r / p {
            // (only near a shore: the coarse distance to the sea first)
            let c = world.cached_column(i * p, j * p);
            if c.to_sea > 40.0 || c.ground > 80.0 {
                continue;
            }
            if let Some((x, z, ..)) = continents::shores::pool_at(&world, i, j) {
                n += 1;
                if std::env::var("POOL_LIST").is_ok() {
                    let c = world.cached_column(x, z);
                    println!("pool {x} {z} ground {:.1} cover {} slope {:.2}", c.ground, continents::surface::land_cover(&world, x, z), continents::surface::slope(&world, x, z));
                }
                let e = squares.entry((x.div_euclid(200), z.div_euclid(200))).or_insert((0, x, z));
                e.0 += 1;
            }
        }
    }
    println!("seed {seed}: {n} rock pool sites within {r}");
    if std::env::var("POOL_WHY").is_ok() {
        use continents::surface;
        let mut st = [0usize; 6];
        for j in -r / p..=r / p {
            for i in -r / p..=r / p {
                let (x, z) = (i * p + 3, j * p + 3);
                let c = world.cached_column(x, z);
                if c.water > continents::DRY || c.to_sea > 12.0 || c.isle || !(62.0..70.0).contains(&c.ground) {
                    continue;
                }
                st[0] += 1;
                if !surface::touches_sea(&world, x, z) { continue; }
                st[1] += 1;
                if c.ground >= 64.0 { st[5] += 1; continue; }
                st[2] += 1;
                let code = surface::land_cover(&world, x, z);
                let rocky = code == 7.0 || code == surface::COBBLESTONE || code == surface::MOSSY_COBBLESTONE
                    || continents::ecology::surface(&world, x, z, &c) == Some(continents::ecology::B::StonyShore as usize);
                if !rocky { continue; }
                st[3] += 1;
                if surface::slope(&world, x, z) < 0.45 { st[4] += 1; }
            }
        }
        println!("dry near sea {} touching {} (64+: {}) low {} rocky {} level {}", st[0], st[1], st[5], st[2], st[3], st[4]);
    }
    let mut v: Vec<_> = squares.into_iter().collect();
    v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
    for ((_, _), (k, x, z)) in v.iter().take(12) {
        let c = world.cached_column(*x, *z);
        println!("{k:>4} pools in the 200-square about {x} {z} (class {})", continents::ecology::class(&c));
    }
}

/// The biomes on deep gorges' floors within r of 0 0 (a column with ground 30 or more lower than three of the four
/// points 48 off): their count by biome, and a few places of each (playtest 37: a canyon's floor read as plains).
pub fn gorges(seed: i64, r: i32) {
    use std::collections::BTreeMap;
    let world = continents::world(seed);
    let mut by: BTreeMap<&str, (usize, Vec<(i32, i32)>)> = BTreeMap::new();
    let mut n = 0;
    for z in (-r..=r).step_by(16) {
        for x in (-r..=r).step_by(16) {
            let c = world.cached_column(x, z);
            if c.ground < 64.0 {
                continue;
            }
            let up = [(48, 0), (-48, 0), (0, 48), (0, -48)].iter().filter(|&&(dx, dz)| world.cached_column(x + dx, z + dz).ground > c.ground + 30.0).count();
            if up < 3 {
                continue;
            }
            n += 1;
            let b = ecology::surface(&world, x, z, &c).map_or("none", |b| ecology::NAMES[b]);
            let e = by.entry(b).or_insert((0, Vec::new()));
            e.0 += 1;
            if e.1.len() < 4 {
                e.1.push((x, z));
            }
        }
    }
    println!("seed {seed}: {n} gorge floor points within {r} (every 16 blocks)");
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
    for (b, (k, at)) in v {
        println!("{b:<28} {k:>6} {:>5.1}%  {:?}", 100.0 * k as f64 / n.max(1) as f64, at);
    }
}

/// `ranges-preview perched SEED X0 Z0 X1 Z1`: a stream's or pond's water standing over the land beside it (after
/// playtest 40, a river walled over lower ground): water columns, every 2 blocks, with dry ground 4 or more under
/// the water's level within 6 blocks on some side.
pub fn perched(seed: i64, x0: i32, z0: i32, x1: i32, z1: i32) {
    let world = continents::world(seed);
    let mut hits = Vec::new();
    for z in (z0..z1).step_by(2) {
        for x in (x0..x1).step_by(2) {
            let c = world.cached_column(x, z);
            if c.water <= DRY || c.water < 63.0 {
                continue;
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if let Some(k) = (2..=6).find(|&k| {
                    let q = world.cached_column(x + dx * k, z + dz * k);
                    q.water <= DRY && q.ground <= c.water - 4.0 && q.ground >= 62.0
                }) {
                    hits.push((x, z, c.water, k));
                    break;
                }
            }
        }
    }
    println!("seed {seed} {x0} {z0} .. {x1} {z1}: {} water columns over land 4+ lower within 6", hits.len());
    for (x, z, w, k) in hits.iter().step_by((hits.len() / 25).max(1)) {
        println!("  {x} {z} water {w:.1} drop within {k}");
    }
}

/// `ranges-preview peaks SEED R`: the peaks (horns, pyramids, volcanoes, volcanic islands) within R blocks of the
/// world's origin: where (world), their rise and the summit's height.
pub fn peaks(seed: i64, r: f64) {
    let world = continents::world(seed);
    let (ox, oz) = world.map_point(0, 0);
    let mut all = continents::peaks::all_near(&world, ox, oz, r * 1.1);
    all.sort_by(|a, b| format!("{:?}", a.kind).cmp(&format!("{:?}", b.kind)));
    let mut counts = std::collections::BTreeMap::new();
    for p in &all {
        let (wx, wz) = world.unwarp(p.x, p.z);
        if wx.hypot(wz) > r {
            continue;
        }
        *counts.entry(format!("{:?}", p.kind)).or_insert(0) += 1;
        let c = world.cached_column(wx.round() as i32, wz.round() as i32);
        println!("{:?} at {:.0} {:.0}: rise {:.0}, reach {:.0}, crater {:.0}, lava {:?}, summit ground {:.1}", p.kind, wx, wz, p.rise, p.reach, p.crater, p.lava, c.ground);
    }
    println!("seed {seed} within {r}: {counts:?}");
}

/// `ranges-preview mushrooms SEED R`: the mushroom islands within R of 0 0 (isles.rs `mushroom_cell`): how many, where,
/// and their land (mushroom fields columns on an 8-block grid about each).
pub fn mushrooms(seed: i64, r: i32) {
    let world = continents::world(seed);
    let found: Vec<_> = world.mushroom_isles(0.0, 0.0, f64::from(r)).into_iter().filter(|&(x, z)| x.abs() < f64::from(r) && z.abs() < f64::from(r)).collect();
    let km2 = (2.0 * f64::from(r)).powi(2) / 1e6;
    println!("seed {seed} R {r}: {} mushroom islands in {km2:.0} km2 ({:.2} per 100 km2)", found.len(), 100.0 * found.len() as f64 / km2);
    for (x, z) in found {
        let (mut land, mut fields) = (0, 0);
        for dz in (-160..=160).step_by(8) {
            for dx in (-160..=160).step_by(8) {
                let (bx, bz) = (x as i32 + dx, z as i32 + dz);
                let c = world.cached_column(bx, bz);
                if c.ground >= 62.0 && c.isle {
                    land += 1;
                    fields += i32::from(ecology::surface(&world, bx, bz, &c) == Some(ecology::B::MushroomFields as usize));
                }
            }
        }
        println!("  at {x:.0} {z:.0}: {} m2 of land, {fields} of {land} points mushroom fields", land * 64);
    }
}

/// `ranges-preview isle-count SEED R`: the islands within R of 0 0, counted as pieces of dry land off the mainland
/// (on an 8-block grid, joined side to side): how many, per 10 km² of warm sea, and their sizes.
pub fn isle_count(seed: i64, r: i32) {
    let world = continents::world(seed);
    let g = 8;
    let n = (2 * r / g + 1) as usize;
    let at = |i: usize, j: usize| (-r + i as i32 * g, -r + j as i32 * g);
    let mut land = vec![false; n * n];
    let mut warm_sea = 0usize;
    for j in 0..n {
        for i in 0..n {
            let (x, z) = at(i, j);
            let c = world.cached_column(x, z);
            if c.to_sea <= 0.0 && c.ground < 62.0 && ecology::class(&c) >= 3 {
                warm_sea += 1;
            }
            land[j * n + i] = c.isle && c.ground >= 62.0 && c.water == DRY;
        }
    }
    let mut seen = vec![false; n * n];
    let mut sizes = Vec::new();
    for s in 0..n * n {
        if !land[s] || seen[s] {
            continue;
        }
        let mut stack = vec![s];
        seen[s] = true;
        let mut k = 0;
        while let Some(p) = stack.pop() {
            k += 1;
            let (i, j) = (p % n, p / n);
            for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (i as i64 + di, j as i64 + dj);
                if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                    continue;
                }
                let q = b as usize * n + a as usize;
                if land[q] && !seen[q] {
                    seen[q] = true;
                    stack.push(q);
                }
            }
        }
        sizes.push(k * (g * g) as usize);
        if std::env::var("ISLE_LIST").is_ok() && k * (g * g) as usize >= 20_000 {
            let (x, z) = at(s % n, s / n);
            println!("island of {} m2 from {x} {z}", k * (g * g) as usize);
        }
    }
    sizes.sort();
    let km2 = warm_sea as f64 * (g * g) as f64 / 1e6;
    let big = sizes.iter().filter(|&&a| a >= 20_000).count();
    println!(
        "seed {seed} R {r}: {} islands ({} of 20000 m2 or more) in {km2:.1} km2 of warm sea: {:.1} per 10 km2; land median {} m2, largest {} m2",
        sizes.len(),
        big,
        10.0 * sizes.len() as f64 / km2.max(0.01),
        sizes.get(sizes.len() / 2).copied().unwrap_or(0),
        sizes.last().copied().unwrap_or(0)
    );
}

/// `ranges-preview rocks SEED R`: the sea rocks (stacks, arches, skerries, icebergs, rocky islets) within R of 0 0: how
/// many of each, and a few places of each (for the go places).
pub fn rocks(seed: i64, r: i32) {
    use std::collections::BTreeMap;
    let world = continents::world(seed);
    let p = continents::shores::ROCKS.0;
    let mut by: BTreeMap<String, Vec<(i32, i32, i32)>> = BTreeMap::new();
    for j in -r / p..=r / p {
        for i in -r / p..=r / p {
            let c = world.cached_column(i * p + p / 2, j * p + p / 2);
            if c.to_sea > 30.0 || c.ground < 40.0 {
                continue;
            }
            if let Some((x, z, kind, _, _, _, high)) = continents::shores::rock_at(&world, i, j) {
                by.entry(format!("{kind:?}")).or_default().push((x, z, high));
            }
        }
    }
    println!("seed {seed}: sea rocks within {r}");
    for (k, v) in &by {
        // (spread: one per 1000-block square)
        let mut seen = std::collections::HashSet::new();
        let at: Vec<String> = v.iter().filter(|(x, z, _)| seen.insert((x.div_euclid(1000), z.div_euclid(1000)))).take(6).map(|(x, z, h)| format!("{x} {z} (+{h})")).collect();
        println!("{k:<8} {:>5}  {}", v.len(), at.join(", "));
    }
}
