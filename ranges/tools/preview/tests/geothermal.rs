//! The geothermal patches (continents::geothermal, docs/features-geothermal.md) on the map: rare (one every few km),
//! all three kinds somewhere, each on dry land off the sea, and its blocks sound: every lava block in a fissure walled
//! in (no lava runs out of a patch), and every pool's water held by its rim.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{DRY, geothermal};
use std::collections::{BTreeMap, HashMap};

const SEED: i64 = 20261112;

#[test]
fn patches_are_rare_and_sound() {
    let world = continents::world(SEED);
    let span = 12_000;
    let c = geothermal::CELL;
    let mut sites = Vec::new();
    for cz in (-span / c)..(span / c) {
        for cx in (-span / c)..(span / c) {
            if let Some(s) = geothermal::site(&world, cx, cz) {
                sites.push(s);
            }
        }
    }
    let km2 = f64::from(2 * span).powi(2) / 1e6;
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for s in &sites {
        *kinds.entry(s.kind.name()).or_default() += 1;
    }
    println!("{} sites over {km2:.0} km2 (one per {:.1} km2): {kinds:?}", sites.len(), km2 / sites.len().max(1) as f64);
    for s in sites.iter().take(40) {
        let f = |k: geothermal::Form| s.pools.iter().filter(|p| p.form == k).count();
        println!("  {} {:.0} {:.0} {:.0} r {:.0}: prismatic {}, terrace lobes {}, vents {}, pools {}, fissures {}, steam {}", s.kind.name(), s.x, s.ground, s.z, s.r,
            f(geothermal::Form::Prismatic), f(geothermal::Form::Terrace), f(geothermal::Form::Vent), f(geothermal::Form::Plain), s.fissures.len(), s.steam.len());
    }
    for s in &sites {
        if s.kind == geothermal::Kind::Yellowstone {
            assert_eq!(s.pools.iter().filter(|p| p.form == geothermal::Form::Prismatic).count(), 1, "a Yellowstone without its spring");
        }
    }
    let terraced = sites.iter().filter(|s| s.pools.iter().any(|p| p.form == geothermal::Form::Terrace)).count();
    println!("Yellowstone patches with terraces: {terraced}");
    assert!(sites.len() as f64 > km2 / 20.0, "too few patches");
    assert!((sites.len() as f64) < km2 / 2.0, "too many patches");
    // every patch's blocks, on the map's ground (the ground's top block at the column's floor)
    let mut lava = 0;
    for s in &sites {
        let col = world.column(s.x as i32, s.z as i32);
        assert!(col.water <= DRY, "a patch in the water at {} {}", s.x, s.z);
        let r = (s.r * 1.4) as i32 + 2;
        let mut blocks: HashMap<[i32; 3], &str> = HashMap::new();
        let mut ground: HashMap<(i32, i32), i32> = HashMap::new();
        for z in s.z as i32 - r..=s.z as i32 + r {
            for x in s.x as i32 - r..=s.x as i32 + r {
                let g = world.column(x, z).ground.floor() as i32;
                ground.insert((x, z), g);
                for (y, b) in geothermal::column(world.seed(), s, x, z, g, true) {
                    blocks.insert([x, y, z], b);
                }
            }
        }
        // what is at a block: the patch's own, else the map's ground (solid at and under its top block)
        let at = |p: [i32; 3]| -> &str {
            if let Some(b) = blocks.get(&p) {
                return b;
            }
            match ground.get(&(p[0], p[2])) {
                Some(&g) if p[1] <= g => "ground",
                Some(_) => "minecraft:air",
                None => "ground",
            }
        };
        for (p, b) in &blocks {
            let fluid = *b == "minecraft:lava" || *b == "minecraft:water" || b.starts_with("minecraft:bubble_column");
            if !fluid {
                continue;
            }
            if *b == "minecraft:lava" {
                lava += 1;
            }
            // nothing beside or under a fluid that it could run into
            for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0]] {
                let q = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
                let n = at(q);
                if n == "minecraft:air" || n == "minecraft:snow" {
                    for pl in &s.pools {
                        let d = (pl.x - f64::from(p[0]) - 0.5).hypot(pl.z - f64::from(p[2]) - 0.5);
                        if d < pl.r + 8.0 {
                            eprintln!("pool {:.1} {:.1} r {:.1} level {} depth {} d {:.1}", pl.x, pl.z, pl.r, pl.level, pl.depth, d);
                        }
                    }
                    eprintln!("ground here {:?} there {:?}; there: {:?}", ground.get(&(p[0], p[2])), ground.get(&(q[0], q[2])),
                        geothermal::column(world.seed(), s, q[0], q[2], ground[&(q[0], q[2])], true));
                }
                assert!(
                    n != "minecraft:air" && n != "minecraft:snow",
                    "{} at {} {} {} runs out into {} {} {} ({})",
                    b, p[0], p[1], p[2], q[0], q[1], q[2], s.kind.name()
                );
            }
        }
    }
    println!("lava blocks in the fissures: {lava}");
    for k in ["iceland", "yellowstone", "dead sea"] {
        assert!(kinds.contains_key(k), "no {k} patch");
    }
}
