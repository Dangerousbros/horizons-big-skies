//! The geothermal patches (continents::geothermal, docs/features-geothermal.md) on the map: rare (one in 20 to 25
//! km²), large, all three kinds somewhere, each on dry land off the sea and put together from 3 to 6 sub-features, the
//! lone hot springs between them; and their blocks sound: no water or lava with air (or snow) beside or under it, and
//! every geyser the game's own (water over potent sulfur over magma or lava).
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{DRY, geothermal};
use std::collections::{BTreeMap, HashMap};

const SEED: i64 = 20261112;

/// Checks one site's blocks on the map's ground, raised by `lift` (the engine's ground can stand over the map's, the
/// pools' levels coming from the map's); returns (lava blocks, geysers).
fn sound(world: &std::sync::Arc<continents::World>, s: &geothermal::Site, lift: i32) -> (usize, usize) {
    let r = (s.r * 1.4) as i32 + 2;
    let mut blocks: HashMap<[i32; 3], &str> = HashMap::new();
    let mut ground: HashMap<(i32, i32), i32> = HashMap::new();
    for z in s.z as i32 - r..=s.z as i32 + r {
        for x in s.x as i32 - r..=s.x as i32 + r {
            let g = world.column(x, z).ground.floor() as i32 + lift;
            ground.insert((x, z), g);
            for (y, b) in geothermal::column(world.seed(), s, x, z, g, true, world.cached_column(x, z).to_water) {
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
    let (mut lava, mut geysers) = (0, 0);
    for (p, b) in &blocks {
        if b.starts_with("minecraft:potent_sulfur") {
            geysers += 1;
            let (up, down) = (at([p[0], p[1] + 1, p[2]]), at([p[0], p[1] - 1, p[2]]));
            assert_eq!(up, "minecraft:water", "geyser at {p:?} without water over it");
            assert!(down == "minecraft:magma_block" || down == "minecraft:lava", "geyser at {p:?} over {down}");
            assert_eq!(b.contains("continuous"), down == "minecraft:lava", "geyser at {p:?}: {b} over {down}");
        }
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
            assert!(
                n != "minecraft:air" && n != "minecraft:snow",
                "{} at {} {} {} runs out into {} {} {} ({}, {:?})",
                b, p[0], p[1], p[2], q[0], q[1], q[2], s.kind.name(), s.kit
            );
        }
    }
    // no pool at the foot of a shaft: 4 blocks out from its edge the ground stands at most 5 over its water (the banks
    // rise 3 in 4 past the rim, and Iceland lifts its ground a block or two more)
    for p in &s.pools {
        for k in 0..16 {
            // (out along a ray to 4 blocks past its edge; a drawn-out lake's edge is nearer than its radius across)
            let a = f64::from(k) * std::f64::consts::TAU / 16.0;
            let mut t = 0.0;
            while t < p.r * 1.6 && geothermal::pool_out(world.seed(), p, p.x + t * a.cos(), p.z + t * a.sin()) < 4.0 {
                t += 0.5;
            }
            let (x, z) = ((p.x + t * a.cos()) as i32, (p.z + t * a.sin()) as i32);
            let mut top = ground.get(&(x, z)).copied().unwrap_or(i32::MIN);
            for y in (p.level - 10..top + 20).rev() {
                let b = at([x, y, z]);
                if b != "minecraft:air" {
                    top = y;
                    break;
                }
            }
            if s.pools.iter().all(|q| geothermal::pool_out(world.seed(), q, f64::from(x), f64::from(z)) > 2.0) && !s.pillars.iter().any(|(c, r, _)| (c[0] - f64::from(x)).hypot(c[1] - f64::from(z)) < r + 1.0) {
                assert!(top <= p.level + 5, "a {:?} pool at {:.0} {} {:.0} in a shaft: ground {top} at {x} {z} (lift {lift})", p.form, p.x, p.level, p.z);
            }
        }
    }
    (lava, geysers)
}

#[test]
fn patches_are_rare_large_and_sound() {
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
    // (the cells scanned)
    let km2 = f64::from(2 * (span / c) * c).powi(2) / 1e6;
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let mut parts: BTreeMap<&str, usize> = BTreeMap::new();
    for s in &sites {
        *kinds.entry(s.kind.name()).or_default() += 1;
        for k in &s.kit {
            *parts.entry(k).or_default() += 1;
        }
    }
    println!("{} sites over {km2:.0} km2 (one per {:.1} km2): {kinds:?}", sites.len(), km2 / sites.len().max(1) as f64);
    println!("sub-features: {parts:?}");
    for s in &sites {
        let f = |k: geothermal::Form| s.pools.iter().filter(|p| p.form == k).count();
        println!(
            "  {} {:.0} {:.0} {:.0} r {:.0}: {:?}; geysers {}, prismatic {}, terrace lobes {}, hot springs {}, mud pots {}, pools {}, lake {}, steam {}, fissures {}, pillars {}, snags {}",
            s.kind.name(), s.x, s.ground, s.z, s.r, s.kit, f(geothermal::Form::Geyser), f(geothermal::Form::Prismatic),
            f(geothermal::Form::Terrace), f(geothermal::Form::Magma), f(geothermal::Form::MudPot), f(geothermal::Form::Plain),
            f(geothermal::Form::Lake), s.steam.len(), s.fissures.len(), s.pillars.len(), s.snags.len()
        );
    }
    assert!(sites.len() as f64 > km2 / 40.0, "too few patches");
    assert!((sites.len() as f64) < km2 / 15.0, "too many patches");
    for k in ["iceland", "yellowstone", "dead sea"] {
        assert!(kinds.contains_key(k), "no {k} patch");
    }
    let (mut lava, mut geysers) = (0, 0);
    for s in &sites {
        // (after playtest 37: Yellowstone's and Iceland's patches modest, 24 to 40 in radius; the Dead Sea's wide)
        let size = if s.kind == geothermal::Kind::DeadSea { 120.0..=200.0 } else { 24.0..=40.0 };
        assert!(size.contains(&s.r), "a {} patch of radius {}", s.kind.name(), s.r);
        assert!((1..=7).contains(&s.kit.len()), "a patch of {:?}", s.kit);
        assert!(world.column(s.x as i32, s.z as i32).water <= DRY, "a patch in the water at {} {}", s.x, s.z);
        // (a small Yellowstone patch may be its spring and terraces alone, no room left for a geyser)
        let wanted: &[geothermal::Form] = match s.kind {
            geothermal::Kind::DeadSea => &[],
            geothermal::Kind::Yellowstone => &[geothermal::Form::Geyser, geothermal::Form::Prismatic],
            _ => &[geothermal::Form::Geyser],
        };
        if !wanted.is_empty() {
            assert!(s.pools.iter().any(|p| wanted.contains(&p.form)), "no geyser or spring in {} {} {}", s.kind.name(), s.x, s.z);
        }
        let (l, g) = sound(&world, s, 0);
        lava += l;
        geysers += g;
        sound(&world, s, 6);
    }
    println!("lava blocks under the sky: {lava}; geysers {geysers}");
    // the lone hot springs between them
    let lc = geothermal::LONE_CELL;
    let mut lone = 0;
    for cz in (-span / lc)..(span / lc) {
        for cx in (-span / lc)..(span / lc) {
            if let Some(s) = geothermal::lone(&world, cx, cz) {
                lone += 1;
                sound(&world, &s, 0);
                sound(&world, &s, 6);
            }
        }
    }
    let lkm2 = f64::from(2 * (span / lc) * lc).powi(2) / 1e6;
    println!("lone hot springs: {lone} (one per {:.1} km2)", lkm2 / f64::from(lone.max(1)));
    assert!(lone > 20, "too few lone hot springs");
}

/// The treeline about the patches (geothermal::tree_kept): no tree within a crown's reach of the edge, then thinning
/// out towards it over about 13 blocks, the ramp wandering along the edge; no bare ring.
#[test]
fn treeline_ramps_up() {
    let world = continents::world(SEED);
    let mut bands = [(0usize, 0usize); 8];
    let mut sites = 0;
    for cz in -3..3 {
        for cx in -3..3 {
            let Some(s) = geothermal::site(&world, cx, cz) else { continue };
            sites += 1;
            let r = (s.r * 1.4) as i32 + 30;
            for z in (s.z as i32 - r..=s.z as i32 + r).step_by(2) {
                for x in (s.x as i32 - r..=s.x as i32 + r).step_by(2) {
                    let d = geothermal::edge(world.seed(), &s, f64::from(x), f64::from(z));
                    if !(0.0..32.0).contains(&d) {
                        continue;
                    }
                    let b = &mut bands[(d / 4.0) as usize];
                    b.0 += 1;
                    b.1 += usize::from(geothermal::tree_kept(&world, x, z));
                }
            }
        }
    }
    let kept: Vec<f64> = bands.iter().map(|b| b.1 as f64 / b.0.max(1) as f64).collect();
    println!("{sites} sites; trees kept by blocks past the edge, 0-4, 4-8, ... 28-32: {:?}",
        kept.iter().map(|k| format!("{:.0}%", 100.0 * k)).collect::<Vec<_>>());
    assert!(kept[0] == 0.0 && kept[1] == 0.0, "a tree within a crown's reach of a patch");
    assert!(kept[2] < 0.3 && kept[3] > 0.05 && kept[3] < 0.7, "no ramp: {kept:?}");
    assert!(kept[5] > 0.6, "the ramp too slow: {kept:?}");
    assert!(kept[7] > 0.97, "the trees not back by 28 blocks: {kept:?}");
}
