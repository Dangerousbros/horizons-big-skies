//! The deep regions (continents::caves::deep::region, docs/caves.md 9): how many, how far apart, their hearts, and
//! what the restyling does to a chunk of vanilla caves.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::caves::deep::cavern::Cavern;
use continents::caves::deep::region::{self, Style};
use continents::caves::deep::{self, Put};
use continents::caves::{Cell, Chunk};
use std::collections::HashMap;

const SEEDS: [i64; 3] = [20261112, 7, 424242];
/// Half a tile about the origin.
const R: i32 = 8192;
/// The census's half-width (blocks): 12.3 km across.
const CENSUS: i32 = 6144;

fn base(b: &str) -> &str {
    b.trim_start_matches("minecraft:").split('[').next().unwrap_or("")
}

/// The census: each kind's regions a km², the share of the deep tier's ground they hold, and how far a random point is
/// from the nearest region's strong part (weight over a half), over a tile of each seed.
#[test]
fn regions_are_common() {
    // one seed a run (a world's map is large): CENSUS_SEED picks another
    let seed: i64 = std::env::var("CENSUS_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(SEEDS[0]);
    {
        let world = continents::world(seed);
        let t = std::time::Instant::now();
        let regions = region::regions_in(&world, -CENSUS, -CENSUS, CENSUS, CENSUS);
        let took = t.elapsed();
        let mut count: HashMap<Style, usize> = HashMap::new();
        let mut hearts: HashMap<Style, usize> = HashMap::new();
        let c = f64::from(CENSUS);
        for r in regions.iter().filter(|r| r.c[0].abs() < c && r.c[1].abs() < c) {
            *count.entry(r.style).or_default() += 1;
            if r.heart.is_some() {
                *hearts.entry(r.style).or_default() += 1;
            }
        }
        // land points only (the regions keep off the sea)
        let mut rng = continents::ops::Rng::new(seed as u64);
        let (mut n, mut inside, mut sum, mut worst) = (0, 0, 0.0, 0.0f64);
        let mut by: HashMap<Style, f64> = HashMap::new();
        while n < 3000 {
            let (x, z) = (rng.uniform(-5000.0, 5000.0), rng.uniform(-5000.0, 5000.0));
            if world.cached_column(x as i32, z as i32).to_sea < 160.0 {
                continue;
            }
            n += 1;
            let mut near = f64::MAX;
            for r in &regions {
                let w = r.weight(x, z);
                if w > 0.5 {
                    *by.entry(r.style).or_default() += 1.0;
                }
                let d = ((r.c[0] - x).hypot(r.c[1] - z) - (r.r - region::BLEND * 0.5)).max(0.0);
                near = near.min(d);
            }
            if near == 0.0 {
                inside += 1;
            }
            sum += near;
            worst = worst.max(near);
        }
        let km2 = (2.0 * f64::from(CENSUS) / 1000.0).powi(2);
        println!("seed {seed}: {} regions in {took:.2?}; land points in one {:.0}%, mean distance to one {:.0} blocks (worst {:.0})", regions.len(), 100.0 * f64::from(inside) / f64::from(n), sum / f64::from(n), worst);
        for s in [Style::Lush, Style::Crystal, Style::Mushroom, Style::Copper] {
            let c = count.get(&s).copied().unwrap_or(0);
            println!(
                "  {s:?}: {c} ({:.2} a km², {} with a heart), holds {:.0}% of land",
                c as f64 / km2,
                hearts.get(&s).copied().unwrap_or(0),
                100.0 * by.get(&s).copied().unwrap_or(0.0) / f64::from(n)
            );
        }
        for s in [Style::Lush, Style::Crystal, Style::Mushroom, Style::Copper] {
            let c = count.get(&s).copied().unwrap_or(0);
            assert!(c as f64 / km2 > 0.05, "seed {seed}: {s:?} regions only {c}");
        }
        assert!(f64::from(inside) / f64::from(n) > 0.3, "seed {seed}: only {inside} of {n} land points in a region");
        assert!(sum / f64::from(n) < 150.0, "seed {seed}: regions too far apart");
        let with_heart: usize = hearts.values().sum();
        assert!(with_heart * 2 > count.iter().filter(|(s, _)| **s != Style::Copper).map(|(_, c)| c).sum::<usize>(), "seed {seed}: too few hearts");
    }
}

fn heart_blocks(h: &Cavern) -> HashMap<[i32; 3], &'static str> {
    let (a, b) = h.bounds();
    let mut out = HashMap::new();
    let mut puts = Vec::new();
    for z in a[2]..=b[2] {
        for x in a[0]..=b[0] {
            puts.clear();
            h.column(x, z, &mut puts);
            for &(y, p) in &puts {
                if matches!(p, Put::Set(_) | Put::Seal(_)) {
                    out.insert([x, y, z], p.block());
                }
            }
        }
    }
    out
}

/// Every heart keeps in its box, under TOP and over FLOOR; it is huge; the lush ones hold a lake, trees and suns; the
/// crystal ones are mostly glass, lit from within; the mushroom ones keep a share of floor dark; nothing is budding
/// amethyst, ore, a container or a spawner.
#[test]
fn hearts_are_huge_and_kept_in_bounds() {
    let world = continents::world(SEEDS[0]);
    let regions = region::regions_in(&world, -R / 2, -R / 2, R / 2, R / 2);
    let mut seen: HashMap<Style, usize> = HashMap::new();
    for r in &regions {
        let Some(h) = &r.heart else { continue };
        let n = seen.entry(r.style).or_default();
        if *n >= 2 {
            continue;
        }
        *n += 1;
        let (a, b) = h.bounds();
        let mut puts = Vec::new();
        for z in a[2] - 2..=b[2] + 2 {
            for x in a[0] - 2..=b[0] + 2 {
                puts.clear();
                h.column(x, z, &mut puts);
                let inside = x >= a[0] && x <= b[0] && z >= a[2] && z <= b[2];
                for &(y, p) in &puts {
                    assert!(inside, "{:?}: a block at {x} {y} {z} outside its box", r.style);
                    assert!(y <= deep::TOP, "{:?}: {} at {x} {y} {z} over TOP", r.style, p.block());
                    if matches!(p, Put::Set(_)) && matches!(base(p.block()), "air" | "water") {
                        assert!(y >= deep::FLOOR, "{:?}: {} at {x} {y} {z} under FLOOR", r.style, p.block());
                    }
                }
            }
        }
        let blocks = heart_blocks(h);
        let mut tally: HashMap<&str, usize> = HashMap::new();
        for b in blocks.values() {
            *tally.entry(base(b)).or_default() += 1;
        }
        let air = tally.get("air").copied().unwrap_or(0);
        let glass: usize = tally.iter().filter(|(k, _)| k.contains("glass")).map(|(_, v)| v).sum();
        let lights: usize = tally.iter().filter(|(k, _)| matches!(**k, "glowstone" | "shroomlight" | "sea_lantern") || k.contains("froglight")).map(|(_, v)| v).sum();
        println!("{:?} heart at {:.0} {:.0}: {:.0}x{:.0}, {air} air, {glass} glass, {lights} lights, dark {:.0}%", r.style, h.c[0], h.c[1], 2.0 * h.a[0], 2.0 * h.a[1], 100.0 * h.dark_share());
        assert!(air > 60_000, "{:?}: only {air} air", r.style);
        for k in tally.keys() {
            assert!(!k.ends_with("_ore") && *k != "budding_amethyst" && *k != "chest" && *k != "spawner", "{:?}: {k}", r.style);
        }
        match r.style {
            Style::Lush => {
                assert!(tally.get("water").copied().unwrap_or(0) > 500, "a lush heart with no lake");
                assert!(tally.get("jungle_log").copied().unwrap_or(0) + tally.get("mangrove_log").copied().unwrap_or(0) > 400, "a lush heart with no trees");
                assert!(tally.get("glowstone").copied().unwrap_or(0) > 100, "a lush heart with no sky");
            }
            Style::Crystal => {
                assert!(glass > 2_000, "a crystal heart with {glass} glass");
                assert!(glass > 3 * tally.get("amethyst_block").copied().unwrap_or(0), "a crystal heart more amethyst than glass");
                assert!(lights > 50, "a crystal heart with {lights} lights");
            }
            Style::Mushroom => {
                let caps = tally.get("red_mushroom_block").copied().unwrap_or(0) + tally.get("brown_mushroom_block").copied().unwrap_or(0);
                assert!(caps > 2_000, "a mushroom heart with {caps} cap blocks");
                assert!(h.dark_share() >= deep::cavern::MUSHROOM_DARK_FLOOR - 0.02, "a mushroom heart too bright");
            }
            Style::Copper => {}
        }
    }
    for s in [Style::Lush, Style::Crystal, Style::Mushroom] {
        assert!(seen.get(&s).copied().unwrap_or(0) > 0, "no {s:?} heart in half a tile");
    }
}

/// A made-up chunk of vanilla caves in the middle of a region of each kind: a tunnel through deepslate, a pocket of
/// aquifer water beside it, a vein of ore, and a structure piece's box. The restyling widens the tunnel and dresses
/// it, and leaves the ore, the water's walls and the structure (with its margin) alone, under the copper cap.
#[test]
fn restyling_keeps_off_structures_fluids_and_ore() {
    let world = continents::world(SEEDS[0]);
    let regions = region::regions_in(&world, -R / 2, -R / 2, R / 2, R / 2);
    let mut done: HashMap<Style, bool> = HashMap::new();
    for r in &regions {
        if done.contains_key(&r.style) {
            continue;
        }
        // a chunk in the region's strong part, away from its heart
        let (x0, z0) = (((r.c[0] + r.r * 0.55) as i32).div_euclid(16) * 16, (r.c[1] as i32).div_euclid(16) * 16);
        if region::at(&world, x0 + 8, z0 + 8).map(|a| a.0) != Some(r.style) {
            continue;
        }
        // (the made-up tunnel lies at y -34 to -30: the chunk's columns owned that low)
        if (0..16).any(|k| region::suits(&world, x0 + k, z0 + k).is_none_or(|lo| lo > -36)) {
            continue;
        }
        let mut blocks: HashMap<[i32; 3], Cell> = HashMap::new();
        let made = |x: i32, y: i32, z: i32| -> Cell {
            let (lx, lz) = (x - x0, z - z0);
            if (2..=4).contains(&lx) && (-30..=-27).contains(&y) {
                Cell::Water
            } else if (9..=12).contains(&lx) && (lz != 7) && (-34..=-30).contains(&y) {
                Cell::Air
            } else if (6..=8).contains(&lx) && (-28..=-26).contains(&y) {
                Cell::Ore
            } else {
                Cell::Solid
            }
        };
        let boxes = vec![([x0 + 9, -40, z0 + 12], [x0 + 15, -20, z0 + 15])];
        let mut writes: Vec<([i32; 3], &'static str)> = Vec::new();
        {
            let mut look = |p: [i32; 3]| *blocks.entry(p).or_insert_with(|| made(p[0], p[1], p[2]));
            let mut set = |p: [i32; 3], b: &'static str| writes.push((p, b));
            let mut pour = |_p: [i32; 3]| {};
            let mut chunk = Chunk { x0, z0, min_y: -64, max_y: 320, look: &mut look, set: &mut set, pour: &mut pour, boxes: &boxes };
            region::restyle(&world, &mut chunk);
        }
        let mut carved = 0;
        let mut copper = 0;
        let mut kinds: HashMap<&str, usize> = HashMap::new();
        for &([x, y, z], b) in &writes {
            let was = made(x, y, z);
            let m = region::STRUCTURE_MARGIN;
            let (a, c) = boxes[0];
            assert!(
                !(x >= a[0] - m && x <= c[0] + m && y >= a[1] - m && y <= c[1] + m && z >= a[2] - m && z <= c[2] + m),
                "{:?}: {b} at {x} {y} {z} by the structure",
                r.style
            );
            assert!(was != Cell::Ore && was != Cell::Water, "{:?}: {b} over {was:?} at {x} {y} {z}", r.style);
            assert!(y <= deep::TOP, "{:?}: {b} over TOP", r.style);
            if base(b) == "cave_air" {
                carved += 1;
                // no fluid within two blocks of a widened block
                for dy in -2i32..=2 {
                    for dz in -2i32..=2 {
                        for dx in -2i32..=2 {
                            if dx.abs() + dy.abs() + dz.abs() <= 2 {
                                assert!(made(x + dx, y + dy, z + dz) != Cell::Water, "{:?}: widened beside the water at {x} {y} {z}", r.style);
                            }
                        }
                    }
                }
            }
            if b.contains("copper") || b.contains("lightning_rod") {
                copper += 1;
            }
            *kinds.entry(base(b)).or_default() += 1;
        }
        println!("{:?} at {x0} {z0}: {} writes, {carved} widened, {copper} copper: {kinds:?}", r.style, writes.len());
        assert!(carved > 20, "{:?}: the tunnel not widened", r.style);
        assert!(writes.len() > carved + 50, "{:?}: the tunnel not dressed", r.style);
        // (the old machine in a copper region may add to the chunk's copper: deep/machine.rs)
        let cap = region::COPPER_PER_CHUNK + continents::caves::deep::machine::MACHINE_COPPER + continents::caves::deep::machine::MACHINE_NEAR;
        assert!(copper <= cap as usize, "{:?}: {copper} copper blocks", r.style);
        done.insert(r.style, true);
    }
    for s in [Style::Lush, Style::Crystal, Style::Mushroom, Style::Copper] {
        assert!(done.contains_key(&s), "no {s:?} chunk tried");
    }
}


/// A region owns its cells as a biome: over a grid of land, every column a region holds gives the region's code all
/// through its band (under the surface biome's reach), and none of those cells is one vanilla could make deep dark.
#[test]
fn regions_own_their_cells_clear_of_the_deep_dark() {
    use continents::caves::biome;
    let world = continents::world(SEEDS[0]);
    let (mut owned, mut cells) = (0, 0);
    let mut by: HashMap<Style, usize> = HashMap::new();
    for z in (-R / 2..R / 2).step_by(48) {
        for x in (-R / 2..R / 2).step_by(48) {
            let Some((style, lo, hi)) = region::biome_band(&world, x, z) else { continue };
            owned += 1;
            *by.entry(style).or_default() += 1;
            let c = world.cached_column(x, z);
            let bands = biome::bands(&world, x, z, &c);
            for y in lo..=hi {
                if y as f32 >= c.ground - continents::ecology::SURFACE_DEPTH {
                    break;
                }
                cells += 1;
                assert_ne!(deep::vanilla_under(&c, f64::from(y)), Some(deep::Under::DeepDark), "{style:?} owns deep dark at {x} {y} {z}");
                assert_eq!(bands.code(&c, y), Some(biome::deep_biome(style).1), "{style:?} at {x} {y} {z}: not its code");
            }
            // and under its band, nothing of the region's
            if lo > region::BAND_LO {
                assert_eq!(bands.code(&c, lo - 1), None, "{style:?} at {x} {} {z}: a code under the band", lo - 1);
            }
        }
    }
    println!("{owned} columns of a {}-block grid owned by a region ({cells} cells): {by:?}", 48);
    assert!(owned > 500, "only {owned} columns owned");
}

/// The settling: a cube of rock left floating, a cap with no stem, a blossom hanging from the cube and a mushroom on
/// it are cleared; a blossom under the vault and a mushroom on the floor stay; nothing is left hanging after.
#[test]
fn settling_clears_what_hangs() {
    use continents::caves::deep::settle;
    let (x0, z0) = (160, -320);
    let open = |x: i32, y: i32, z: i32| (1..=14).contains(&(x - x0)) && (1..=14).contains(&(z - z0)) && (-40..=-20).contains(&y);
    let cube = |x: i32, y: i32, z: i32| (5..=6).contains(&(x - x0)) && (5..=6).contains(&(z - z0)) && (-30..=-29).contains(&y);
    let mut blocks: HashMap<[i32; 3], &'static str> = HashMap::new();
    let mut written: HashMap<[i32; 3], &'static str> = HashMap::new();
    let mut put = |p: [i32; 3], b: &'static str, blocks: &mut HashMap<[i32; 3], &'static str>| {
        blocks.insert(p, b);
        written.insert(p, b);
    };
    // a cap of three by three, floating
    for dz in 0..3 {
        for dx in 0..3 {
            put([x0 + 9 + dx, -25, z0 + 9 + dz], "minecraft:brown_mushroom_block", &mut blocks);
        }
    }
    put([x0 + 5, -31, z0 + 5], "minecraft:spore_blossom", &mut blocks);
    put([x0 + 6, -28, z0 + 6], "minecraft:red_mushroom", &mut blocks);
    put([x0 + 3, -20, z0 + 3], "minecraft:spore_blossom", &mut blocks);
    put([x0 + 3, -40, z0 + 3], "minecraft:red_mushroom", &mut blocks);
    // tall plants on the floor: an upper half on its lower, a dripleaf on its stem
    put([x0 + 12, -40, z0 + 3], "minecraft:tall_grass[half=lower]", &mut blocks);
    put([x0 + 12, -39, z0 + 3], "minecraft:tall_grass[half=upper]", &mut blocks);
    put([x0 + 12, -40, z0 + 5], "minecraft:big_dripleaf_stem[facing=north,waterlogged=false]", &mut blocks);
    put([x0 + 12, -39, z0 + 5], "minecraft:big_dripleaf[facing=north,tilt=none,waterlogged=false]", &mut blocks);
    let name_at = |blocks: &HashMap<[i32; 3], &'static str>, [x, y, z]: [i32; 3]| -> &'static str {
        if let Some(b) = blocks.get(&[x, y, z]) {
            return b;
        }
        if open(x, y, z) && !cube(x, y, z) { "minecraft:cave_air" } else { "minecraft:stone" }
    };
    let mut sets: Vec<([i32; 3], &'static str)> = Vec::new();
    {
        let snapshot = blocks.clone();
        let mut look = |p: [i32; 3]| continents::caves::cell(name_at(&snapshot, p));
        let mut set = |p: [i32; 3], b: &'static str| sets.push((p, b));
        let mut pour = |_p: [i32; 3]| {};
        let boxes = Vec::new();
        let mut chunk = Chunk { x0, z0, min_y: -64, max_y: 320, look: &mut look, set: &mut set, pour: &mut pour, boxes: &boxes };
        let (cleared, dropped) = settle::settle(&mut chunk, &written, -50, -10);
        println!("settled: {cleared} cleared, {dropped} decorations dropped");
    }
    for &(p, b) in &sets {
        blocks.insert(p, b);
    }
    let gone = |p: [i32; 3]| sets.iter().any(|&(q, b)| q == p && base(b) == "cave_air");
    assert!(gone([x0 + 5, -30, z0 + 5]) && gone([x0 + 6, -29, z0 + 6]), "the floating cube stays");
    assert!(gone([x0 + 10, -25, z0 + 10]), "the floating cap stays");
    assert!(gone([x0 + 5, -31, z0 + 5]) && gone([x0 + 6, -28, z0 + 6]), "what hung on the cube stays");
    assert!(!gone([x0 + 3, -20, z0 + 3]) && !gone([x0 + 3, -40, z0 + 3]), "a held decoration cleared");
    assert!(!gone([x0 + 12, -39, z0 + 3]) && !gone([x0 + 12, -39, z0 + 5]), "a tall plant's top cleared");
    let f = settle::faults([x0, -50, z0], [x0 + 15, -10, z0 + 15], &|p| Some(name_at(&blocks, p).to_owned()));
    assert_eq!((f.floating_blocks(), f.unsupported_blocks()), (0, 0), "{f:?}");
}

/// The whole deep fill through the middle of a heart of each kind, on a made-up chunk of solid ground: after it,
/// nothing in the chunk floats and nothing is left without its support.
#[test]
fn hearts_leave_nothing_hanging() {
    use continents::caves::deep::settle;
    let world = continents::world(SEEDS[0]);
    let regions = region::regions_in(&world, -R / 2, -R / 2, R / 2, R / 2);
    let mut done: HashMap<Style, usize> = HashMap::new();
    for r in &regions {
        let Some(h) = &r.heart else { continue };
        if done.get(&r.style).copied().unwrap_or(0) >= 2 {
            continue;
        }
        *done.entry(r.style).or_default() += 1;
        let (x0, z0) = ((h.c[0] as i32).div_euclid(16) * 16, (h.c[1] as i32).div_euclid(16) * 16);
        let mut blocks: HashMap<[i32; 3], &'static str> = HashMap::new();
        let mut sets = 0;
        for (dx, dz) in [(0, 0), (16, 0), (0, 16), (-16, -16)] {
            let (cx, cz) = (x0 + dx, z0 + dz);
            let snapshot = std::cell::RefCell::new(&mut blocks);
            let mut look = |p: [i32; 3]| continents::caves::cell(snapshot.borrow().get(&p).copied().unwrap_or("minecraft:deepslate"));
            let mut set = |p: [i32; 3], b: &'static str| {
                snapshot.borrow_mut().insert(p, b);
                sets += 1;
            };
            let mut pour = |_p: [i32; 3]| {};
            let boxes = Vec::new();
            let mut chunk = Chunk { x0: cx, z0: cz, min_y: -64, max_y: 320, look: &mut look, set: &mut set, pour: &mut pour, boxes: &boxes };
            deep::fill(&world, &mut chunk);
        }
        // the first chunk, whole (its sides are held by the chunks round it)
        let f = settle::faults([x0, deep::FLOOR - 6, z0], [x0 + 15, deep::TOP, z0 + 15], &|p| {
            Some(blocks.get(&p).copied().unwrap_or("minecraft:deepslate").to_owned())
        });
        println!("{:?} heart at {x0} {z0}: {sets} writes; {} floating in {} bodies {:?}, {} unsupported {:?}", r.style, f.floating_blocks(), f.bodies, f.floating, f.unsupported_blocks(), f.unsupported);
        assert!(sets > 1000, "{:?}: the heart not filled", r.style);
        assert_eq!(f.floating_blocks(), 0, "{:?}: floating at {:?}", r.style, f.where_floating);
        assert_eq!(f.unsupported_blocks(), 0, "{:?}: unsupported at {:?}", r.style, f.where_unsupported);
    }
    assert!(done.len() >= 3, "hearts of only {:?}", done.keys());
}
