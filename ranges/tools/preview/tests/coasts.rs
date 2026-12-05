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
}
