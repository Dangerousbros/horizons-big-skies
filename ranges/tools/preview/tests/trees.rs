//! Stage 3's trees (docs/trees.md), on the map: the library's tables against its data, and the stands' rule
//! (continents::ecology `stand`, `tree_chance`, `stock_chance`) against the land.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{
    DRY,
    ecology::{self, SEA},
    trees::{self, Kind},
};
use std::path::Path;

const SEED: i64 = 20261112;

/// Every form has its configured and placed feature in native/worldgen, every biome the tables name is the palette's,
/// and the library is the size the brief asks (60 to 80 trees and some).
#[test]
fn library_matches_its_data() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../native/worldgen");
    for (name, kind, _, count) in trees::FORMS {
        let path = name.trim_start_matches("ranges:");
        assert!(root.join("placed_feature").join(format!("{path}.json")).exists(), "no placed feature for {name}");
        if *kind != Kind::Mushroom {
            assert!(root.join("feature").join(format!("{path}.json")).exists(), "no feature for {name}");
        }
        assert!(*count > 0);
    }
    let trees = trees::FORMS.iter().filter(|f| f.1 != Kind::Mushroom && f.1 != Kind::Landmark).count();
    assert!((60..=90).contains(&trees), "{trees} trees");
    // the landmark species (continents::species): each a builder, a rule and a cell
    let landmarks: Vec<usize> = (0..trees::FORMS.len()).filter(|&i| trees::FORMS[i].1 == Kind::Landmark).collect();
    assert!((15..=24).contains(&landmarks.len()), "{} species", landmarks.len());
    for &i in &landmarks {
        let name = trees::FORMS[i].0;
        assert!(continents::species::is_species(name), "{name} has no builder");
        let (_, cell) = ecology::landmark(i).unwrap_or_else(|| panic!("{name} has no landmark rule"));
        assert!((128..=512).contains(&cell), "{name}: cell {cell}");
        // its patch: within 2 chunks of the middle, part of it kept, 1 to 3 trees a chunk
        let (radius, fill, per, _) = ecology::landmark_patch(i).unwrap_or_else(|| panic!("{name} has no patch"));
        assert!(radius <= 2 && (0.0..=1.0).contains(&fill) && (1..=3).contains(&per), "{name}: patch");
    }
    for (biome, _, forms) in trees::BIOMES {
        assert!(ecology::NAMES.contains(biome), "{biome} isn't the palette's");
        assert!(forms.iter().all(|(i, w)| (*i as usize) < trees::FORMS.len() && *w > 0.0));
    }
    // every wood has a shrub or young form, a mature one, a giant, and dead wood
    for (w, wood) in trees::WOODS.iter().enumerate() {
        if *wood == "mushroom" {
            continue;
        }
        let kinds: Vec<Kind> = trees::FORMS.iter().filter(|f| f.2 as usize == w).map(|f| f.1).collect();
        assert!(kinds.iter().any(|k| matches!(k, Kind::Shrub | Kind::Young | Kind::Krummholz)), "{wood}: no small form");
        assert!(kinds.iter().any(|k| matches!(k, Kind::Giant)), "{wood}: no giant");
        if *wood != "azalea" {
            assert!(kinds.iter().any(|k| matches!(k, Kind::Mature)), "{wood}: no mature form");
            assert!(kinds.iter().any(|k| matches!(k, Kind::Fallen)), "{wood}: no fallen log");
        }
    }
}

/// The stands on the land: groves cover some of the wooded land, far from all of it, and come in many separate
/// clumps; no tree but a shrub, krummholz or wind-cut form on stony ground; giants in old growth (sheltered, low,
/// in a grove), or as rare lone specimens on open ridges; krummholz thinning up the treeline; vanilla's trees only in the groves.
#[test]
fn stands_follow_the_land() {
    let world = continents::world(SEED);
    let step = 8;
    let side = 6000 / step * 2;
    let mut grove = vec![false; (side * side) as usize];
    let (mut land, mut in_grove, mut stony, mut giants, mut old_giants) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut krumm = [(0.0f64, 0usize); 3];
    for (j, z) in (-6000..6000).step_by(step as usize).enumerate() {
        for (i, x) in (-6000..6000).step_by(step as usize).enumerate() {
            let c = world.column(x, z);
            if c.ground < SEA || c.water > DRY {
                continue;
            }
            land += 1;
            let s = ecology::stand(&world, x, z);
            if s.grove > 0.5 {
                in_grove += 1;
                grove[j * side as usize + i] = true;
            }
            assert!(ecology::stock_chance(&s) <= s.grove + 1e-6);
            for (f, form) in trees::FORMS.iter().enumerate() {
                let p = ecology::tree_chance(f, &s);
                if p <= 0.0 {
                    continue;
                }
                if s.stony {
                    stony += 1;
                    // a hardy landmark (exposed or any ground: Monterey cypress, bristlecone, Joshua tree) may stand there
                    let hardy = form.1 == Kind::Landmark && ecology::landmark(f).is_some_and(|(h, _)| h >= 4);
                    assert!(matches!(form.1, Kind::Shrub | Kind::Krummholz | Kind::Windswept) || hardy, "{} on stony ground at {x} {z}", form.0);
                }
                if form.1 == Kind::Giant {
                    giants += 1;
                    old_giants += usize::from(s.old > 0.0);
                    // outside old growth, only a lone specimen on an open ridge, and rarely
                    assert!(s.old > 0.0 || (s.ridge > 0.0 && s.grove < 1.0), "a giant outside old growth or a ridge at {x} {z}");
                }
                if form.1 == Kind::Krummholz {
                    let band = if c.tier < 100.0 { 0 } else if c.tier < 160.0 { 1 } else { 2 };
                    krumm[band].0 += f64::from(p);
                    krumm[band].1 += 1;
                }
            }
        }
    }
    // clumps of grove on the grid
    let mut seen = vec![false; grove.len()];
    let mut sizes = Vec::new();
    for start in 0..grove.len() {
        if !grove[start] || seen[start] {
            continue;
        }
        let mut stack = vec![start];
        seen[start] = true;
        let mut n = 0usize;
        while let Some(k) = stack.pop() {
            n += 1;
            let (x, z) = ((k % side as usize) as i64, (k / side as usize) as i64);
            for (dx, dz) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= side as i64 || nz >= side as i64 {
                    continue;
                }
                let q = (nz * side as i64 + nx) as usize;
                if grove[q] && !seen[q] {
                    seen[q] = true;
                    stack.push(q);
                }
            }
        }
        sizes.push(n);
    }
    sizes.sort();
    let share = in_grove as f64 / land as f64;
    let mean = |b: (f64, usize)| b.0 / b.1.max(1) as f64;
    println!(
        "groves on {:.1}% of {land} land samples, {} clumps (median {} samples of {step}x{step} blocks, p90 {}, max {}); \
         stony samples with a form {stony}; giants {giants} ({old_giants} in old growth); krummholz chance by tier {:.3} {:.3} {:.3}",
        100.0 * share,
        sizes.len(),
        sizes[sizes.len() / 2],
        sizes[sizes.len() * 9 / 10],
        sizes[sizes.len() - 1],
        mean(krumm[0]),
        mean(krumm[1]),
        mean(krumm[2]),
    );
    assert!((0.04..0.35).contains(&share), "grove share {share}");
    assert!(sizes.len() > 500, "too few groves");
    // (jungle and dark forest are near-continuous groves now, as vanilla's are: James, after playtest 5; the largest
    // is one jungle, about 2% of the land, so the bound is 4%, not 2%)
    assert!(sizes[sizes.len() - 1] < land / 25, "one grove takes over");
    assert!(old_giants * 5 >= giants, "giants mostly outside old growth");
    assert!(mean(krumm[1]) > mean(krumm[2]), "krummholz doesn't thin upward");
}

/// Places for the screenshots (docs/trees.md): the first few of each scene near the middle of the map.
/// `cargo test --release --test trees -- --ignored --nocapture scenes`
#[test]
#[ignore]
fn scenes() {
    let world = continents::world(SEED);
    let mut found: Vec<(&str, Vec<(i32, i32, i32)>)> = ["streamside", "old growth", "edge", "treeline", "windswept coast", "lone", "three woods", "dead wood"]
        .iter()
        .map(|n| (*n, Vec::new()))
        .collect();
    for z in (-2500..2500).step_by(37) {
        for x in (-2500..2500).step_by(37) {
            let c = world.column(x, z);
            if c.ground < SEA + 1.0 || c.water > DRY {
                continue;
            }
            let s = ecology::stand(&world, x, z);
            let Some(b) = s.biome else { continue };
            let name = ecology::NAMES[b];
            let temperate = ["minecraft:forest", "ranges:riverwood", "minecraft:birch_forest", "minecraft:dark_forest", "minecraft:flower_forest"].contains(&name);
            let hits = [
                temperate && s.wet > 0.7 && s.grove > 0.5,
                s.old > 0.6,
                temperate && s.edge > 0.7,
                s.alpine > 0.6 && ["minecraft:grove", "minecraft:snowy_slopes", "minecraft:windswept_hills"].contains(&name),
                s.exposed > 0.8 && c.to_sea < 40.0 && !s.stony,
                s.grove == 0.0 && s.ridge > 0.6 && ["minecraft:plains", "minecraft:meadow", "minecraft:sunflower_plains"].contains(&name),
                name == "ranges:riverwood" && s.grove > 0.9,
                s.old > 0.5 && s.wet > 0.3,
            ];
            for (k, hit) in hits.iter().enumerate() {
                if *hit && found[k].1.len() < if k == 4 { 24 } else { 6 } {
                    found[k].1.push((x, c.ground as i32, z));
                }
            }
        }
    }
    for (n, v) in &found {
        println!("{n}: {v:?}");
    }
}
