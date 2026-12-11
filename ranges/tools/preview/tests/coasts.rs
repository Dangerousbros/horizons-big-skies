//! The coasts pass (docs/coasts.md): palms only in the warm.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{ecology, shores, trees};

const SEED: i64 = 20261112;

/// No palm stands where the climate is under the warm class (vanilla's warm band), whether the shores' palms or the
/// tree library's own palm form; and the warm coast has its palms.
#[test]
fn palms_only_in_the_warm() {
    let world = continents::world(SEED);
    // (a warm coast, a temperate one, a cold one and a frozen-edged one: 600-block squares about their shores)
    let squares = [(4500, 3350, true), (-4840, 110, false), (-5360, -4250, false), (-1000, -3500, false)];
    let mut warm_palms = 0;
    for (cx, cz, warm) in squares {
        for z in cz - 300..cz + 300 {
            for x in cx - 300..cx + 300 {
                if shores::palm(&world, x, z).is_some() {
                    let c = world.column(x, z);
                    assert!(ecology::class(&c) >= 3, "a palm at {x} {z} in class {}", ecology::class(&c));
                    if warm {
                        warm_palms += 1;
                    }
                }
            }
        }
    }
    assert!(warm_palms > 0, "no palms on the warm coast");
    // the library's palm form: never kept at a stand that isn't warm
    let palm_forms: Vec<usize> = (0..trees::FORMS.len()).filter(|&i| trees::FORMS[i].1 == trees::Kind::Palm).collect();
    for (x, z) in [(-5360, -4250), (-5330, -4240), (-4840, 110), (-1000, -3500)] {
        let s = ecology::stand(&world, x, z);
        if !s.warm {
            for &i in &palm_forms {
                assert_eq!(ecology::tree_chance(i, &s), 0.0, "palm form {} kept at {x} {z}", trees::FORMS[i].0);
            }
        }
    }
    // nor the palm-like coastal trees on a cold shore: the Monterey cypress (arched crown) and the jungle's wood
    let cypress = (0..trees::FORMS.len()).find(|&i| trees::FORMS[i].0 == "ranges:tree/spruce/monterey_cypress").unwrap();
    let mut cold = 0;
    for (x, z) in [(-5360, -4250), (-5335, -4235), (-5350, -4240), (-5330, -4240)] {
        let s = ecology::stand(&world, x, z);
        if s.cold {
            cold += 1;
            assert_eq!(ecology::tree_chance(cypress, &s), 0.0, "Monterey cypress kept on the cold shore at {x} {z}");
            for i in (0..trees::FORMS.len()).filter(|&i| trees::FORMS[i].2 == 5 && s.biome == Some(ecology::B::Beach as usize)) {
                assert_eq!(ecology::tree_chance(i, &s), 0.0, "jungle form {} on a cold beach at {x} {z}", trees::FORMS[i].0);
            }
        }
    }
    assert!(cold > 0, "the cold shore's stands aren't cold");
}

/// No grass or dirt within SEA_STRIP blocks of the sea's water (playtest 37: "stop dirt and grass generating directly
/// next to the ocean water blocks"): every dry, not steep column by the sea takes a shore cover (sand, gravel, rock,
/// cobble, red sand, terracotta, mud), not the biome's own ground or a soil; a cliff's face is the rock rule's.
#[test]
fn no_soil_by_the_sea() {
    use continents::surface;
    let world = continents::world(SEED);
    let soil = [1, 8, 9, 10, 11];
    let (mut seen, mut bad) = (0, Vec::new());
    for (cx, cz) in [(4500, 3350), (-4840, 110), (-5360, -4250), (-1000, -3500)] {
        for z in cz - 200..cz + 200 {
            for x in cx - 200..cx + 200 {
                let c = world.cached_column(x, z);
                if c.water > continents::DRY || c.ground < 62.0 || !surface::touches_sea(&world, x, z) {
                    continue;
                }
                if surface::slope(&world, x, z) >= surface::STEEP {
                    continue;
                }
                seen += 1;
                let code = surface::land_cover(&world, x, z);
                if code < 0.0 || soil.contains(&(code as i32)) {
                    bad.push((x, z, code));
                }
            }
        }
    }
    assert!(seen > 2000, "only {seen} columns by the sea");
    assert!(bad.len() * 200 <= seen, "{} of {seen} columns by the sea are soil, e.g. {:?}", bad.len(), &bad[..bad.len().min(8)]);
}

/// The senses report the nearest coast's shore and climate (for Horizon Wilds' beach detail): known for most points a
/// little inland, a warm coast's read warm (its sand among them), a cold coast's never warm.
#[test]
fn senses_know_the_shore() {
    use continents::senses::{self, Shore};
    let world = continents::world(SEED);
    for (cx, cz, warm) in [(4500, 3350, true), (-5360, -4250, false)] {
        let mut seen = Vec::new();
        'scan: for z in (cz - 300..cz + 300).step_by(9) {
            for x in (cx - 300..cx + 300).step_by(9) {
                let c = world.cached_column(x, z);
                if c.water > continents::DRY || !(8.0..30.0).contains(&c.to_sea) || c.ground > 75.0 {
                    continue;
                }
                let s = senses::senses(&world, x, z);
                seen.push((s.shore, s.shore_class));
                if seen.len() >= 40 {
                    break 'scan;
                }
            }
        }
        assert!(seen.len() >= 20, "only {} points near the coast at {cx} {cz}", seen.len());
        let known = seen.iter().filter(|s| s.0 != Shore::None).count();
        assert!(known * 10 >= seen.len() * 8, "the shore unknown at {cx} {cz}: {seen:?}");
        if warm {
            assert!(seen.iter().all(|s| s.1 >= 3), "a warm coast read cold at {cx} {cz}: {seen:?}");
            assert!(seen.iter().any(|s| s.0 == Shore::Sand), "no sand read on the warm coast at {cx} {cz}: {seen:?}");
        } else {
            assert!(seen.iter().all(|s| s.1 <= 2), "a cold coast read warm at {cx} {cz}: {seen:?}");
        }
    }
}
