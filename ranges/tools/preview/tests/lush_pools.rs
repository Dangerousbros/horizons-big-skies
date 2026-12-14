//! The deep lush regions' pools and ancient plants (continents::caves::deep::pools, docs/caves.md 11), on made-up
//! halls in solid ground: pools are made, their water stays in (rock or water beside and under every water block),
//! their beds are clay (the axolotls' rule), they are deep (the glow squid want dark water, and light falls a block a
//! block), torchflowers and pitcher plants grow on the moss, and after the deep fill and its settling nothing floats
//! or hangs. Spawn-valid positions are counted by the engine's rules (fdc87ae mobs/spawn_rules.rs).
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::caves::Chunk;
use continents::caves::deep::region::{self, Style};
use continents::caves::deep::{self, settle};
use std::collections::HashMap;

const SEEDS: [i64; 2] = [20261112, 7];

fn base(b: &str) -> &str {
    b.trim_start_matches("minecraft:").split('[').next().unwrap_or("")
}

/// A hall in the chunk at x0 z0: 14 by 14 and 14 high, its floor at y -38.
fn hall(x0: i32, z0: i32) -> impl Fn([i32; 3]) -> &'static str {
    move |[x, y, z]| {
        let (lx, lz) = (x - x0, z - z0);
        let open = (1..=14).contains(&lx) && (1..=14).contains(&lz) && (-37..=-24).contains(&y);
        if open { "minecraft:cave_air" } else { "minecraft:deepslate" }
    }
}

#[derive(Default, Debug)]
struct Tally {
    chunks: usize,
    with_pool: usize,
    water: usize,
    /// water with clay under it and no full block over it: an axolotl may spawn there
    axolotl: usize,
    /// water six or more blocks under the pool's top: dark wherever the top is lit 6 or less
    deep_water: usize,
    /// air with two more over it, on a 3 x 3 of moss, clay or dirt with its feet and head clear: a sniffer's spot
    sniffer: usize,
    torchflowers: usize,
    pitcher_plants: usize,
}

#[test]
fn lush_regions_have_deep_clay_pools_and_ancient_plants() {
    let mut t = Tally::default();
    for seed in SEEDS {
        let world = continents::world(seed);
        let regions: Vec<_> = region::regions_in(&world, -4096, -4096, 4096, 4096).into_iter().filter(|r| r.style == Style::Lush).take(6).collect();
        assert!(!regions.is_empty(), "no lush region on seed {seed}");
        for r in &regions {
            for dist in [30.0f64, 60.0, 90.0] {
                for ang in [0.3f64, 2.0, 4.1] {
                    let (wx, wz) = (r.c[0] + dist * ang.cos(), r.c[1] + dist * ang.sin());
                    let (x0, z0) = ((wx as i32).div_euclid(16) * 16, (wz as i32).div_euclid(16) * 16);
                    if (0..16).any(|k| region::at(&world, x0 + k, z0 + k).is_none_or(|a| a.0 != Style::Lush || a.1 < 0.6))
                        || (0..16).any(|k| region::suits(&world, x0 + k, z0 + 15 - k).is_none_or(|lo| lo > -50))
                    {
                        continue;
                    }
                    let made = hall(x0, z0);
                    let mut blocks: HashMap<[i32; 3], &'static str> = HashMap::new();
                    {
                        let cell = std::cell::RefCell::new(&mut blocks);
                        let mut look = |p: [i32; 3]| continents::caves::cell(cell.borrow().get(&p).copied().unwrap_or_else(|| made(p)));
                        let mut set = |p: [i32; 3], b: &'static str| {
                            cell.borrow_mut().insert(p, b);
                        };
                        let mut pour = |_p: [i32; 3]| {};
                        let boxes = Vec::new();
                        let mut chunk = Chunk { x0, z0, min_y: -64, max_y: 320, look: &mut look, set: &mut set, pour: &mut pour, boxes: &boxes };
                        deep::fill(&world, &mut chunk);
                    }
                    let at = |p: [i32; 3]| blocks.get(&p).copied().unwrap_or_else(|| made(p));
                    t.chunks += 1;
                    let mut water = 0;
                    for y in -50..=-24 {
                        for z in z0..z0 + 16 {
                            for x in x0..x0 + 16 {
                                let b = at([x, y, z]);
                                let n = base(b);
                                match n {
                                    "torchflower" => t.torchflowers += 1,
                                    "pitcher_plant" if b.contains("half=lower") => {
                                        t.pitcher_plants += 1;
                                        assert!(at([x, y + 1, z]).contains("half=upper"), "a pitcher plant without its top at {x} {y} {z}");
                                    }
                                    _ => {}
                                }
                                if n == "water" && y < -38 {
                                    water += 1;
                                    // the pool keeps its water: water or a full block beside and under it
                                    for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0]] {
                                        let o = at([x + d[0], y + d[1], z + d[2]]);
                                        let wet = base(o) == "water" || o.contains("waterlogged=true") || matches!(base(o), "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant");
                                        assert!(wet || settle::hold(o) == settle::Hold::Full && !matches!(base(o), "air" | "cave_air"),
                                            "the pool's water at {x} {y} {z} could flow into {o} at {d:?}");
                                    }
                                    let under = base(at([x, y - 1, z]));
                                    let over = at([x, y + 1, z]);
                                    if under == "clay" && (base(over) == "water" || settle::hold(over) != settle::Hold::Full) {
                                        t.axolotl += 1;
                                    }
                                    if (1..=6).all(|k| base(at([x, y + k, z])) == "water") {
                                        t.deep_water += 1;
                                    }
                                }
                                // a sniffer's spot: as Ranges' spawn hook asks it
                                let floor = |q: [i32; 3]| matches!(base(at(q)), "moss_block" | "clay" | "rooted_dirt" | "dirt" | "grass_block");
                                let clear = |q: [i32; 3]| matches!(base(at(q)), "air" | "cave_air" | "moss_carpet" | "short_grass" | "fern");
                                if matches!(n, "air" | "cave_air") && (1..=14).contains(&(x - x0)) && (1..=14).contains(&(z - z0))
                                    && (-1..=1).all(|a| (-1..=1).all(|c| floor([x + a, y - 1, z + c]) && clear([x + a, y, z + c]) && clear([x + a, y + 1, z + c])))
                                    && matches!(base(at([x, y + 2, z])), "air" | "cave_air")
                                {
                                    t.sniffer += 1;
                                }
                            }
                        }
                    }
                    t.water += water;
                    t.with_pool += usize::from(water > 0);
                    let f = settle::faults([x0, -50, z0], [x0 + 15, -20, z0 + 15], &|p| Some(at(p).to_owned()));
                    assert_eq!(f.floating_blocks(), 0, "floating at {:?}", f.where_floating);
                    assert_eq!(f.unsupported_blocks(), 0, "unsupported at {:?}", f.where_unsupported);
                }
            }
        }
    }
    println!("{t:?}");
    assert!(t.chunks >= 8, "too few chunks: {}", t.chunks);
    assert!(t.with_pool * 4 >= t.chunks, "a pool in only {} of {} chunks", t.with_pool, t.chunks);
    assert!(t.axolotl > 0 && t.deep_water > 0, "no axolotl spots or no deep water: {t:?}");
    assert!(t.torchflowers + t.pitcher_plants > 0, "no ancient plants: {t:?}");
}
