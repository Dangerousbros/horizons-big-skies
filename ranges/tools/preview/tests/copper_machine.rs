//! The old machine in the copper regions (continents::caves::deep::machine, docs/caves.md 9), on made-up halls in
//! solid ground near and far from the trial chambers: there is plenty of it near a chamber, little far out; it is all
//! waxed; nothing in it can power anything; and after the deep fill and its settling nothing floats or hangs.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::caves::Chunk;
use continents::caves::deep::region::{self, Style};
use continents::caves::deep::{self, machine, settle};
use std::collections::HashMap;

const SEEDS: [i64; 2] = [20261112, 7];

fn base(b: &str) -> &str {
    b.trim_start_matches("minecraft:").split('[').next().unwrap_or("")
}

fn source(b: &str) -> bool {
    matches!(base(b), "redstone_block" | "redstone_torch" | "redstone_wall_torch")
}

fn sensitive(b: &str) -> bool {
    let b = base(b);
    b == "redstone_wire" || b == "repeater" || b == "comparator" || b.ends_with("copper_bulb")
}

/// A hall in the chunk at x0 z0: 14 by 14 and 15 high, its floor at y -38, a pillar in its middle.
fn hall(x0: i32, z0: i32) -> impl Fn([i32; 3]) -> &'static str {
    move |[x, y, z]| {
        let (lx, lz) = (x - x0, z - z0);
        let open = (1..=14).contains(&lx) && (1..=14).contains(&lz) && (-37..=-24).contains(&y);
        let pillar = (7..=8).contains(&lx) && (7..=8).contains(&lz);
        if open && !pillar { "minecraft:cave_air" } else { "minecraft:deepslate" }
    }
}

#[derive(Default, Debug)]
struct Tally {
    chunks: usize,
    gears: usize,
    conduits: usize,
    bulbs: usize,
    vents: usize,
    redstone_blocks: usize,
    dust: usize,
    repeaters: usize,
    torches: usize,
    copper: usize,
    lava: usize,
    raw_ends: usize,
    chimneys: usize,
    magma_beds: usize,
}

#[test]
fn copper_caves_have_their_old_machine() {
    let (mut near, mut far) = (Tally::default(), Tally::default());
    let mut dumped = 0;
    for seed in SEEDS {
        let world = continents::world(seed);
        let regions: Vec<_> = region::regions_in(&world, -4096, -4096, 4096, 4096).into_iter().filter(|r| r.style == Style::Copper).take(6).collect();
        assert!(!regions.is_empty(), "no copper region on seed {seed}");
        for r in &regions {
            for dist in [40.0f64, 60.0, 125.0] {
                for ang in [0.3f64, 2.0, 4.1] {
                    let (wx, wz) = (r.c[0] + dist * ang.cos(), r.c[1] + dist * ang.sin());
                    let (x0, z0) = ((wx as i32).div_euclid(16) * 16, (wz as i32).div_euclid(16) * 16);
                    // the chunk wholly the region's and owned down past the hall's floor
                    if (0..16).any(|k| region::at(&world, x0 + k, z0 + k).is_none_or(|a| a.0 != Style::Copper || a.1 < 0.6))
                        || (0..16).any(|k| region::suits(&world, x0 + k, z0 + 15 - k).is_none_or(|lo| lo > -40))
                    {
                        continue;
                    }
                    let made = hall(x0, z0);
                    let mut blocks: HashMap<[i32; 3], &'static str> = HashMap::new();
                    let mut writes: Vec<([i32; 3], &'static str)> = Vec::new();
                    {
                        let cell = std::cell::RefCell::new((&mut blocks, &mut writes));
                        let mut look = |p: [i32; 3]| continents::caves::cell(cell.borrow().0.get(&p).copied().unwrap_or_else(|| made(p)));
                        let mut set = |p: [i32; 3], b: &'static str| {
                            let mut c = cell.borrow_mut();
                            c.0.insert(p, b);
                            c.1.push((p, b));
                        };
                        let mut pour = |_p: [i32; 3]| {};
                        let boxes = Vec::new();
                        let mut chunk = Chunk { x0, z0, min_y: -64, max_y: 320, look: &mut look, set: &mut set, pour: &mut pour, boxes: &boxes };
                        deep::fill(&world, &mut chunk);
                    }
                    let at = |p: [i32; 3]| blocks.get(&p).copied().unwrap_or_else(|| made(p));
                    let tally = if dist < 100.0 { &mut near } else { &mut far };
                    tally.chunks += 1;
                    let mut copper = 0;
                    let mut cut = 0;
                    for (&p, &b) in &blocks {
                        let n = base(b);
                        // everything copper is waxed
                        if (n.contains("copper") || n.contains("lightning_rod")) && !n.starts_with("raw_") {
                            assert!(n.starts_with("waxed_"), "{b} at {p:?} is not waxed");
                            copper += 1;
                        }
                        // nothing that changes when powered lies within QUIET of what powers
                        if source(b) {
                            let q = machine::QUIET;
                            for dy in -q..=q {
                                for dz in -q..=q {
                                    for dx in -q..=q {
                                        let o = at([p[0] + dx, p[1] + dy, p[2] + dz]);
                                        assert!(!sensitive(o), "{o} beside {b} at {p:?}");
                                    }
                                }
                            }
                        }
                        match n {
                            "redstone_block" => tally.redstone_blocks += 1,
                            "redstone_wire" => tally.dust += 1,
                            "repeater" => tally.repeaters += 1,
                            "redstone_torch" | "redstone_wall_torch" => tally.torches += 1,
                            _ => {}
                        }
                        if n.ends_with("cut_copper") {
                            cut += 1;
                        }
                        if n.ends_with("copper_bulb") && made(p) != "minecraft:cave_air" {
                            tally.bulbs += 1;
                        }
                        if n.ends_with("copper_grate") && base(at([p[0], p[1] - 1, p[2]])) == "magma_block" {
                            tally.vents += 1;
                        }
                        if n.ends_with("copper_grate") && base(at([p[0], p[1] - 1, p[2]])).ends_with("copper_grate") {
                            tally.chimneys += 1;
                        }
                        if n == "magma_block" && !base(at([p[0], p[1] + 1, p[2]])).ends_with("copper_grate") {
                            tally.magma_beds += 1;
                        }
                        if n == "raw_copper_block" || n == "raw_iron_block" {
                            tally.raw_ends += 1;
                        }
                        // the slag streams' lava stays where it is: rock or lava beside and under it, air or rock over
                        // it, no water near it
                        if n == "lava" {
                            tally.lava += 1;
                            for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0], [0, 1, 0]] {
                                let o = at([p[0] + d[0], p[1] + d[1], p[2] + d[2]]);
                                let ob = base(o);
                                assert!(ob != "water" && !o.contains("waterlogged=true"), "water {o} by the lava at {p:?}");
                                let holds = ob == "lava" || settle::hold(o) == settle::Hold::Full && !matches!(ob, "air" | "cave_air");
                                if d[1] == 1 {
                                    assert!(holds || matches!(ob, "air" | "cave_air"), "{o} over the lava at {p:?}");
                                } else {
                                    assert!(holds, "the lava at {p:?} could flow into {o} at {d:?}");
                                }
                            }
                        }
                        if n.ends_with("lightning_rod") && b.contains("facing=up") && base(at([p[0], p[1] - 1, p[2]])) == "deepslate" {
                            tally.conduits += 1;
                        }
                    }
                    tally.gears += usize::from(cut >= 16);
                    // (MACHINE_DUMP=DIR: the first few halls with a gear, as DIR/hall-N.txt for `ranges-preview deep view-dump`)
                    if let Ok(dir) = std::env::var("MACHINE_DUMP") {
                        if cut >= 16 && dist < 100.0 && dumped < 4 {
                            let mut text = String::new();
                            for y in -40..=-20 {
                                for z in z0 - 1..=z0 + 16 {
                                    for x in x0 - 1..=x0 + 16 {
                                        let b = at([x, y, z]);
                                        if b != "minecraft:deepslate" {
                                            text.push_str(&format!("{x} {y} {z} {b}\n"));
                                        }
                                    }
                                }
                            }
                            std::fs::write(format!("{dir}/hall-{dumped}.txt"), text).unwrap();
                            println!("hall-{dumped}: chunk at {x0} {z0}, seed {seed}");
                            dumped += 1;
                        }
                    }
                    tally.copper += copper;
                    let cap = region::COPPER_PER_CHUNK + machine::MACHINE_COPPER + machine::MACHINE_NEAR;
                    assert!(copper as u32 <= cap, "{copper} copper blocks in the chunk at {x0} {z0}");
                    // nothing floats, nothing hangs
                    let f = settle::faults([x0, -44, z0], [x0 + 15, -18, z0 + 15], &|p| Some(at(p).to_owned()));
                    assert_eq!(f.floating_blocks(), 0, "floating at {:?}", f.where_floating);
                    assert_eq!(f.unsupported_blocks(), 0, "unsupported at {:?}", f.where_unsupported);
                }
            }
        }
    }
    println!("near the chambers: {near:?}");
    println!("far out: {far:?}");
    assert!(near.chunks >= 8 && far.chunks >= 4, "too few chunks: {} near, {} far", near.chunks, far.chunks);
    let per = |a: usize, t: &Tally| a as f64 / t.chunks as f64;
    assert!(per(near.gears, &near) >= 0.5, "a gear in only {} of {} chunks near a chamber", near.gears, near.chunks);
    assert!(per(near.gears, &near) > per(far.gears, &far), "no denser near the chamber");
    assert!(near.redstone_blocks > 0 && near.dust + near.torches > 0 && near.vents > 0 && near.conduits > 0, "{near:?}");
    assert!(near.lava > 0 && near.raw_ends > 0 && near.chimneys > 0 && near.magma_beds > 0, "no slag streams, raw ends, chimneys or magma beds: {near:?}");
}
