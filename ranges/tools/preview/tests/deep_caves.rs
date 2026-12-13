//! The deep caves (continents::caves::deep, docs/caves.md): where they are, what they hold, and that what they write
//! stays put.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::caves::deep::{self, Deep, Plan, Put, Type};
use std::collections::HashMap;
use std::sync::Arc;

const SEEDS: [i64; 3] = [20261112, 7, 424242];
/// Half a tile about the origin.
const R: i32 = 8192;

fn sites(seed: i64) -> (Arc<continents::World>, Vec<Deep>) {
    let world = continents::world(seed);
    let sites = deep::sites_in(&world, -R, -R, R, R);
    (world, sites)
}

/// A site's blocks: what it leaves at each block (the last put at a height wins, as the fill does), the solid ones
/// it only seals or coats left out unless `all`.
fn blocks(s: &Deep, all: bool) -> HashMap<[i32; 3], &'static str> {
    let mut out = HashMap::new();
    let mut puts = Vec::new();
    for z in s.min[2]..=s.max[2] {
        for x in s.min[0]..=s.max[0] {
            puts.clear();
            s.column(x, z, &mut puts);
            for &(y, p) in &puts {
                if all || matches!(p, Put::Set(_) | Put::Seal(_)) {
                    out.insert([x, y, z], p.block());
                }
            }
        }
    }
    out
}

fn base(b: &str) -> &str {
    b.trim_start_matches("minecraft:").split('[').next().unwrap_or("")
}

/// Every kind turns up over three tiles, a tile has a fair number, and every block a site puts lies in its box, under
/// TOP, with its air and water over FLOOR (vanilla's lava aquifers are under it).
#[test]
fn deep_sites_are_found_and_kept_in_their_bounds() {
    let mut kinds: HashMap<Type, usize> = HashMap::new();
    for seed in SEEDS {
        let (_, sites) = sites(seed);
        println!("seed {seed}: {} deep sites", sites.len());
        assert!(sites.len() >= 20, "seed {seed}: only {} deep sites in a tile", sites.len());
        for s in &sites {
            *kinds.entry(s.ty).or_default() += 1;
            let mut puts = Vec::new();
            for z in s.min[2] - 2..=s.max[2] + 2 {
                for x in s.min[0] - 2..=s.max[0] + 2 {
                    puts.clear();
                    s.column(x, z, &mut puts);
                    let inside = x >= s.min[0] && x <= s.max[0] && z >= s.min[2] && z <= s.max[2];
                    for &(y, p) in &puts {
                        assert!(inside, "seed {seed} {}: a block at {x} {y} {z} outside its box", s.ty.name());
                        assert!(y <= deep::TOP || matches!(p, Put::Damp(_) | Put::Coat(_)) && y <= deep::TOP + 2,
                            "seed {seed} {}: {} at {x} {y} {z} over TOP", s.ty.name(), p.block());
                        let b = base(p.block());
                        if matches!(p, Put::Set(_)) && matches!(b, "air" | "water") {
                            assert!(y >= deep::FLOOR, "seed {seed} {}: {b} at {x} {y} {z} under FLOOR", s.ty.name());
                        }
                    }
                }
            }
        }
    }
    println!("{kinds:?}");
    // the grid keeps the rivers and the deep dark's rifts (the other kinds are regions: tests/deep_regions.rs)
    for t in [Type::River, Type::Dark] {
        assert!(kinds.get(&t).copied().unwrap_or(0) > 0, "no {} site over {} tiles", t.name(), SEEDS.len());
    }
}

/// A cell's site comes out the same however it is asked for (worked out afresh, or from the cache), and the fill a
/// chunk at a time writes the same blocks as the plan, whatever chunk a column lies in.
#[test]
fn deep_sites_are_the_same_every_time() {
    let world = continents::world(SEEDS[0]);
    let sites = deep::sites_in(&world, -R, -R, R, R);
    for s in sites.iter().take(8) {
        let i = ((f64::from(s.min[0]) + continents::tile::SIZE / 2.0) / deep::CELL).floor() as i64;
        let j = ((f64::from(s.min[2]) + continents::tile::SIZE / 2.0) / deep::CELL).floor() as i64;
        let again = deep::why(&world, i, j).expect("the site again");
        assert_eq!((again.min, again.max, again.ty), (s.min, s.max, s.ty));
        assert_eq!(blocks(&again, true), blocks(s, true), "{} at {:?}: its blocks differ", s.ty.name(), s.min);
        // the fill, chunk by chunk, into solid rock
        let want = blocks(s, false);
        let mut got: HashMap<[i32; 3], &'static str> = HashMap::new();
        for cz in s.min[2].div_euclid(16)..=s.max[2].div_euclid(16) {
            for cx in s.min[0].div_euclid(16)..=s.max[0].div_euclid(16) {
                let mut look = |_: [i32; 3]| continents::caves::Cell::Solid;
                let mut set = |p: [i32; 3], b: &'static str| {
                    got.insert(p, b);
                };
                let mut pour = |_: [i32; 3]| {};
                let mut chunk = continents::caves::Chunk {
                    x0: cx * 16,
                    z0: cz * 16,
                    min_y: -64,
                    max_y: 320,
                    look: &mut look,
                    set: &mut set,
                    pour: &mut pour,
                    boxes: &[],
                };
                deep::fill(&world, &mut chunk);
            }
        }
        // into solid rock a seal or a damp sets nothing: what the plan sets outright or coats, and nothing more
        let set_only: HashMap<[i32; 3], &'static str> = {
            let mut m = HashMap::new();
            let mut puts = Vec::new();
            for z in s.min[2]..=s.max[2] {
                for x in s.min[0]..=s.max[0] {
                    puts.clear();
                    s.column(x, z, &mut puts);
                    let mut last: HashMap<i32, Put> = HashMap::new();
                    for &(y, p) in &puts {
                        if matches!(p, Put::Set(_) | Put::Coat(_)) && y <= deep::TOP {
                            last.insert(y, p);
                        }
                    }
                    for (y, p) in last {
                        if y > -64 {
                            m.insert([x, y, z], p.block());
                        }
                    }
                }
            }
            m
        };
        let _ = want;
        let extra: Vec<_> = got.iter().filter(|(p, b)| !set_only.contains_key(*p) && !matches!(**b, "minecraft:cave_air" | "minecraft:water")).take(8).collect();
        assert!(extra.is_empty(), "{} at {:?}: the fill set blocks the plan doesn't: {extra:?}", s.ty.name(), s.min);
        // (the settling may clear what the plan leaves hanging, to air or water: deep::settle)
        let settled = |b: Option<&&str>| b.is_some_and(|b| matches!(*b, "minecraft:cave_air" | "minecraft:water"));
        let cleared = set_only.iter().filter(|(p, b)| got.get(*p) != Some(*b) && settled(got.get(*p))).count();
        let differ: Vec<_> = set_only.iter().filter(|(p, b)| got.get(*p) != Some(*b) && !settled(got.get(*p))).map(|(p, b)| (p, b, got.get(p))).take(12).collect();
        assert!(differ.is_empty(), "{} at {:?}: the fill and the plan differ: {differ:?}", s.ty.name(), s.min);
        assert!(cleared * 50 <= set_only.len(), "{} at {:?}: the settling cleared {cleared} of {}", s.ty.name(), s.min, set_only.len());
    }
}

/// What a river writes stays put once written (vanilla's fluid rules, simplified): a still source has no air beside
/// or under it; a cascade's lip (water level 1) is fed by a source beside it and falls into water; a falling column
/// stands on water and under water. So the game schedules no fluid tick for them, and nothing floods.
#[test]
fn deep_rivers_are_written_settled() {
    let mut n = 0;
    let mut cascades = 0;
    for seed in SEEDS {
        let (_, sites) = sites(seed);
        for s in &sites {
            let Plan::River(r) = &s.plan else { continue };
            n += 1;
            cascades += r.cascades.len();
            let b = blocks(s, false);
            // a block not planned is rock
            let at = |p: [i32; 3]| b.get(&p).copied().map_or("deepslate", base);
            let state = |p: [i32; 3]| b.get(&p).copied().unwrap_or("minecraft:deepslate");
            let water = |p: [i32; 3]| at(p) == "water";
            let source = |p: [i32; 3]| water(p) && !state(p).contains("level=") || state(p).contains("level=0]") || state(p).contains("level=0,");
            let side = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
            let add = |p: [i32; 3], d: [i32; 3]| [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
            for (&p, &blk) in &b {
                if base(blk) != "water" {
                    continue;
                }
                let below = add(p, [0, -1, 0]);
                assert!(at(below) != "air", "seed {seed}: water over air at {p:?} ({blk})");
                if source(p) {
                    for d in side {
                        assert!(at(add(p, d)) != "air", "seed {seed}: a source beside air at {p:?}");
                    }
                } else if blk.contains("level=8") {
                    // falling: water over it; on a source it stays (FlowingFluid.isWaterHole), on falling water it
                    // spreads aside only with three sources beside it
                    assert!(water(add(p, [0, 1, 0])), "seed {seed}: falling water with nothing over it at {p:?}");
                    assert!(water(below), "seed {seed}: falling water not on water at {p:?}");
                    if !source(below) {
                        assert!(side.iter().filter(|&&d| source(add(p, d))).count() < 3, "seed {seed}: falling water would spread at {p:?}");
                    }
                } else if blk.contains("level=1") {
                    // a lip: fed by a source beside it, over falling water (so it falls, and goes aside only with three
                    // sources beside it), and not turned to a source (that needs ground or a source under it)
                    let fed = side.iter().filter(|&&d| source(add(p, d))).count();
                    assert!(fed >= 1, "seed {seed}: a lip unfed at {p:?}");
                    assert!(fed < 3, "seed {seed}: a lip would spread aside at {p:?}");
                    assert!(water(below), "seed {seed}: a lip not over water at {p:?}");
                    // on a source (a step of one) it stays put (isWaterHole), but two sources beside it would make it
                    // a source (FlowingFluid.getNewLiquid), and a source spreads
                    assert!(!source(below) || fed < 2, "seed {seed}: a lip on a pool fed by {fed} sources at {p:?}");
                } else {
                    panic!("seed {seed}: water of an unplanned state at {p:?}: {blk}");
                }
            }
        }
    }
    println!("{n} rivers, {cascades} cascades");
    assert!(n > 0 && cascades > 0);
}

/// Every site keeps clear of the sea and of the trial chambers' and ancient cities' starts.
#[test]
fn deep_sites_keep_clear_of_the_sea_and_structures() {
    for seed in SEEDS {
        let (world, sites) = sites(seed);
        for s in &sites {
            for (x, z) in [(s.min[0], s.min[2]), (s.max[0], s.min[2]), (s.min[0], s.max[2]), (s.max[0], s.max[2])] {
                assert!(world.column(x, z).to_sea >= deep::SEA_CLEAR, "seed {seed} {}: a corner by the sea", s.ty.name());
            }
            let bbox = [f64::from(s.min[0]), f64::from(s.min[2]), f64::from(s.max[0]), f64::from(s.max[2])];
            let starts = deep::spread_starts(seed, deep::TRIAL_CHAMBERS, bbox, deep::TRIAL_CLEAR);
            if starts.is_empty() {
                continue;
            }
            let cols: std::collections::HashSet<(i32, i32)> = blocks(s, false).keys().map(|p| (p[0], p[2])).collect();
            for t in starts {
                let d = cols.iter().map(|&(x, z)| (f64::from(x) - t[0]).hypot(f64::from(z) - t[1])).fold(f64::MAX, f64::min);
                assert!(d >= deep::TRIAL_CLEAR - 8.0, "seed {seed} {}: a trial chamber starts {d:.0} from it at {t:?}", s.ty.name());
            }
        }
    }
}
