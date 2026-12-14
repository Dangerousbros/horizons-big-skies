//! The upper tier of the caves (docs/caves-upper.md), on the map alone: its shapes keep the rules the design sets.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::caves::upper::{self, COVER, FLOOR_MIN, Mode, karst, table, tubes};
use continents::caves::{self, Kind};
use continents::DRY;

const SEED: i64 = 20261112;

/// Every column of a window, a chunk at a time (the spans' preparation is kept a chunk).
fn each(x0: i32, z0: i32, size: i32, step: i32, mut f: impl FnMut(i32, i32)) {
    for cz in (z0..z0 + size).step_by(16) {
        for cx in (x0..x0 + size).step_by(16) {
            for dz in (0..16).step_by(step as usize) {
                for dx in (0..16).step_by(step as usize) {
                    f(cx + dx, cz + dz);
                }
            }
        }
    }
}

#[test]
fn tiers_hand_over_smoothly() {
    assert_eq!(caves::tier_weight(40.0), (1.0, 0.0));
    assert_eq!(caves::tier_weight(-30.0), (0.0, 1.0));
    let (u, d) = caves::tier_weight(0.0);
    assert!((u - 0.5).abs() < 1e-9 && (d - 0.5).abs() < 1e-9);
    let mut last = 0.0;
    for y in -12..=12 {
        let (u, d) = caves::tier_weight(f64::from(y));
        assert!((u + d - 1.0).abs() < 1e-9 && u >= last);
        last = u;
    }
}

/// The windows the tests read: the inland volcano's tubes, karst country about a sinkhole, a coast with sea caves.
const WINDOWS: [(i32, i32, i32); 3] = [(860, 2380, 448), (1700, 1420, 512), (-2700, -3950, 384)];

#[test]
fn caves_keep_their_cover_but_at_their_entrances() {
    let world = continents::world(SEED);
    let mut checked = 0;
    for (x0, z0, size) in WINDOWS {
        each(x0, z0, size, 2, |x, z| {
            let c = world.cached_column(x, z);
            let ground = f64::from(c.ground);
            for s in upper::column(&world, x, z) {
                if s.mode != Mode::Cut || s.hi as f64 <= ground - COVER {
                    continue;
                }
                checked += 1;
                // over COVER: an entrance (a sinkhole, a skylight), a tube under its shallow roof, or a sea passage
                let ok = match s.kind {
                    Kind::Karst => karst::near(&world, x & !15, z & !15).sinks.iter().any(|k| (k.x - f64::from(x)).hypot(k.z - f64::from(z)) < k.r + 1.5),
                    Kind::Tube => true,
                    Kind::Sea => true,
                    Kind::Desert => desert_entrance(&world, x, z),
                    _ => false,
                };
                assert!(ok, "{:?} cut to y {} at {x} {z}, ground {ground:.1}", s.kind, s.hi);
            }
        });
    }
    assert!(checked > 0, "no entrance or tube in the windows");
}

/// Whether x z is in a desert cave's entrance: a cactus pit (out to its softened rim) or an oasis's skylight (out to
/// its funnel).
fn desert_entrance(world: &std::sync::Arc<continents::World>, x: i32, z: i32) -> bool {
    use continents::caves::upper::desert;
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    desert::pits_near(world, x, z, 40).iter().any(|p| (fx - p.x).hypot(fz - p.z) < (p.r + 2.0) / 0.85 + 0.5)
        || desert::oases_near(world, x, z, 60).iter().any(|o| (fx - o.sky[0]).hypot(fz - o.sky[1]) < (o.sky[2] + 3.0) / 0.85 + 0.5)
}

#[test]
fn tubes_keep_their_roof_but_at_skylights() {
    let world = continents::world(SEED);
    // the inland volcano, and a volcanic island
    for (vx, vz, least) in [(1057, 2601, 2), (814, -9725, 1)] {
        let all = tubes::tubes_near(&world, vx, vz);
        assert!(all.len() >= least, "the volcano at {vx} {vz} has {} tubes", all.len());
        for t in &all {
            assert!((1..=3).contains(&t.skylights.len()));
            for p in &t.pts {
                assert!(p[2] - 0.55 * t.b >= FLOOR_MIN - 0.5);
            }
            // every column the tube cuts: its air's top 6 or more under the ground, but at a skylight
            for z in t.min[1] as i32..=t.max[1] as i32 {
                for x in t.min[0] as i32..=t.max[0] as i32 {
                    let skylit = t.skylights.iter().any(|&(i, r)| (t.pts[i][0] - f64::from(x)).hypot(t.pts[i][1] - f64::from(z)) < r * 1.25 + 1.0);
                    if skylit {
                        continue;
                    }
                    let g = world.cached_column(x, z).ground;
                    for s in upper::column(&world, x, z) {
                        if s.kind == Kind::Tube && s.mode == Mode::Cut {
                            // (the ground block y is solid where y < ground: ceil(ground) - hi roof blocks)
                            assert!(g.ceil() as i32 - s.hi >= 6, "tube air up to {} under ground {g:.2} at {x} {z}", s.hi);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn no_cave_under_a_stream_or_under_the_tier_line() {
    let world = continents::world(SEED);
    for (x0, z0, size) in WINDOWS {
        each(x0, z0, size, 2, |x, z| {
            let c = world.cached_column(x, z);
            let stream = c.water > DRY && c.water > c.bottom;
            for s in upper::column(&world, x, z) {
                if s.mode == Mode::Cut {
                    assert!(s.lo as f64 >= FLOOR_MIN - 2.0, "{:?} cut down to {} at {x} {z}", s.kind, s.lo);
                    if stream {
                        assert!(s.kind == Kind::Sea || (s.hi as f64) <= c.bottom as f64 - 6.0, "{:?} under the stream at {x} {z}", s.kind);
                    }
                }
            }
        });
    }
}

#[test]
fn sinkholes_are_rare_and_on_gentle_ground() {
    let world = continents::world(SEED);
    let (mut sinks, mut karst_cells) = (0, 0);
    for j in -16..16 {
        for i in -16..16 {
            let (x, z) = (i * karst::SINK_CELL + 128, j * karst::SINK_CELL + 128);
            let c = world.cached_column(x, z);
            karst_cells += usize::from(karst::province(&world, x, z, &c) > 0.5);
            if let Some(s) = karst::sink_in(&world, i, j) {
                sinks += 1;
                let c = world.cached_column(s.x as i32, s.z as i32);
                assert!(c.slope < 0.3 && c.to_water >= 16.0, "sinkhole at {:.0} {:.0} on slope {:.2}", s.x, s.z, c.slope);
                assert!(s.r * 2.0 <= 14.5 && s.depth <= 5.0);
            }
        }
    }
    // at most one a karst cell
    assert!(sinks <= karst_cells.max(1), "{sinks} sinkholes in {karst_cells} karst cells");
}

#[test]
fn the_table_follows_the_nearest_water() {
    let world = continents::world(SEED);
    let mut found = 0;
    each(860, 2380, 448, 8, |x, z| {
        if let Some(l) = table::lake_level(&world, x, z) {
            found += 1;
            // a level is some water's: the sea's (62, or under it in karst) or a stream's, never above 320
            assert!((40..320).contains(&l), "lake level {l} at {x} {z}");
        }
    });
    assert!(found > 0);
}

#[test]
fn the_preview_block_agrees_with_the_spans() {
    let world = continents::world(SEED);
    // a skylight's column: open from its tube up to the sky
    let t = &tubes::tubes_near(&world, 1057, 2601)[0];
    let (i, _) = t.skylights[0];
    let p = t.pts[i];
    let (x, z) = (p[0] as i32, p[1] as i32);
    let g = world.cached_column(x, z).ground as i32;
    assert_eq!(caves::block(&world, x, g - 1, z).map(|b| b.0), Some("minecraft:air"));
    assert_eq!(caves::block(&world, x, p[2] as i32, z).map(|b| b.1), Some(Kind::Tube));
}

/// The chunk fill on the map's own ground (no vanilla caves): every block of water it writes stands as it would settle,
/// so none needs a tick. Still water only beside rock or water and on them; a fall's lip and its falling water on
/// water; no fall over FALL_MOST.
#[test]
fn the_water_settles() {
    use std::cell::RefCell;
    use std::collections::HashMap;
    let world = continents::world(SEED);
    let (mut lakes, mut falls) = (0, 0);
    for (x0, z0, size) in WINDOWS {
    for cz in (z0..z0 + size).step_by(16) {
        for cx in (x0..x0 + size).step_by(16) {
            let (cx, cz) = (cx & !15, cz & !15);
            let set: RefCell<HashMap<[i32; 3], &'static str>> = RefCell::new(HashMap::new());
            let base = |[x, y, z]: [i32; 3]| {
                if f64::from(y) + 0.5 < f64::from(world.cached_column(x, z).ground) { "minecraft:stone" } else { "minecraft:air" }
            };
            let block = |p: [i32; 3]| set.borrow().get(&p).copied().unwrap_or_else(|| base(p));
            {
                let mut look = |p: [i32; 3]| caves::cell(block(p).split('[').next().unwrap());
                let mut put = |p: [i32; 3], b: &'static str| {
                    set.borrow_mut().insert(p, b);
                };
                let mut pour = |_p: [i32; 3]| panic!("a block marked to pour at {_p:?}");
                let mut chunk = caves::Chunk { x0: cx, z0: cz, min_y: -64, max_y: 319, look: &mut look, set: &mut put, pour: &mut pour, boxes: &[] };
                upper::fill(&world, &mut chunk);
            }
            let inside = |[x, _, z]: [i32; 3]| x >= cx && x < cx + 16 && z >= cz && z < cz + 16;
            let wet = |p: [i32; 3]| block(p).starts_with("minecraft:water");
            let air = |p: [i32; 3]| block(p) == "minecraft:air";
            let placed: Vec<([i32; 3], &'static str)> = set.borrow().iter().map(|(p, b)| (*p, *b)).collect();
            for (p, b) in placed {
                let [x, y, z] = p;
                let under = [x, y - 1, z];
                match b {
                    "minecraft:water" => {
                        lakes += 1;
                        assert!(!air(under), "still water over air at {p:?}");
                        for n in [[x + 1, y, z], [x - 1, y, z], [x, y, z + 1], [x, y, z - 1]] {
                            assert!(!inside(n) || !air(n), "still water beside air at {p:?}");
                        }
                    }
                    "minecraft:water[level=1]" => {
                        falls += 1;
                        assert!(wet(under), "a lip over no water at {p:?}");
                        let drop = (1..=table::FALL_MOST + 1).take_while(|&d| block([x, y - d, z]) == "minecraft:water[level=8]").count() as i32;
                        assert!(drop < table::FALL_MOST, "a fall of {} at {p:?}", drop + 1);
                    }
                    "minecraft:water[level=8]" => assert!(wet(under), "falling water over no water at {p:?}"),
                    _ => {}
                }
            }
        }
    }
    println!("window {x0} {z0}: {lakes} blocks of lake, {falls} lips so far");
    }
    assert!(lakes > 0);
}

/// A cave across a step of the table (two node squares whose lakes stand 2 to FALL_MOST apart): the upper lake pours
/// into the lower over a lip, and every block of it stands settled.
#[test]
fn a_fall_pours_settled() {
    use std::cell::RefCell;
    use std::collections::HashMap;
    let world = continents::world(SEED);
    // a chunk whose west half takes node i's level and east half node i+1's (rows z0+2..z0+6 all node j's)
    let mut found = None;
    'search: for j in -60..60 {
        for i in -60..60 {
            let (x0, z0) = (i * table::NODE, j * table::NODE);
            let level = |x: i32| table::lake_level(&world, x, z0 + 4);
            let (Some(a), Some(b)) = (level(x0 + 3), level(x0 + 12)) else { continue };
            let even = |xs: std::ops::Range<i32>, l: i32| {
                xs.clone().all(|x| (2..7).all(|dz| table::lake_level(&world, x, z0 + dz) == Some(l)))
                    && xs.clone().all(|x| (2..7).all(|dz| f64::from(world.cached_column(x, z0 + dz).ground) - COVER >= f64::from(a.max(b)) + 4.0))
            };
            if (2..=table::FALL_MOST).contains(&(a - b).abs()) && f64::from(a.min(b)) - 4.0 >= FLOOR_MIN && even(x0 + 3..x0 + 8, a) && even(x0 + 8..x0 + 13, b) {
                found = Some((x0, z0, a, b));
                break 'search;
            }
        }
    }
    let (x0, z0, a, b) = found.expect("a step of the table under high enough ground");
    let (hi, lo) = (a.max(b), a.min(b));
    // the cave: x0+3..x0+13 by z0+2..z0+7, each half floored 3 under its own level, roofed 3 over the higher
    let level_at = |x: i32| if x < x0 + 8 { a } else { b };
    let cave = |[x, y, z]: [i32; 3]| (x0 + 3..x0 + 13).contains(&x) && (z0 + 2..z0 + 7).contains(&z) && y > level_at(x) - 3 && y <= hi + 3;
    let set: RefCell<HashMap<[i32; 3], &'static str>> = RefCell::new(HashMap::new());
    let block = |p: [i32; 3]| set.borrow().get(&p).copied().unwrap_or(if cave(p) { "minecraft:air" } else { "minecraft:stone" });
    {
        let mut look = |p: [i32; 3]| caves::cell(block(p).split('[').next().unwrap());
        let mut put = |p: [i32; 3], b: &'static str| {
            set.borrow_mut().insert(p, b);
        };
        let mut pour = |p: [i32; 3]| panic!("a block marked to pour at {p:?}");
        let mut chunk = caves::Chunk { x0, z0, min_y: -64, max_y: 319, look: &mut look, set: &mut put, pour: &mut pour, boxes: &[] };
        table::fill(&world, &mut chunk, &[false; 256]);
    }
    let air = |p: [i32; 3]| block(p) == "minecraft:air";
    let wet = |p: [i32; 3]| block(p).starts_with("minecraft:water");
    let (mut lips, mut still) = (0, 0);
    for (p, b) in set.borrow().iter() {
        let [x, y, z] = *p;
        match *b {
            "minecraft:water" => {
                still += 1;
                assert!(!air([x, y - 1, z]), "still water over air at {p:?}");
                for n in [[x + 1, y, z], [x - 1, y, z], [x, y, z + 1], [x, y, z - 1]] {
                    assert!(!air(n), "still water beside air at {p:?}");
                }
            }
            "minecraft:water[level=1]" => {
                lips += 1;
                assert_eq!(y, hi, "a lip off the upper lake's top at {p:?}");
                assert!(wet([x, y - 1, z]), "a lip over no water at {p:?}");
            }
            "minecraft:water[level=8]" => assert!(wet([x, y - 1, z]) && y > lo && y < hi, "falling water out of place at {p:?}"),
            other => panic!("{other} set at {p:?}"),
        }
    }
    println!("a step of {} at {x0} {z0} (levels {a} and {b}): {still} blocks of lake, {lips} lips", hi - lo);
    let falling = set.borrow().values().filter(|b| **b == "minecraft:water[level=8]").count();
    assert!(lips >= 5, "the step's edge pours along its width: {lips} lips");
    assert!(falling >= lips, "each lip falls to the lower lake: {falling} falling blocks under {lips} lips");
}

/// A census of the falls and springs over a wide square of karst and hills (the map's model: stone under the ground,
/// the streams' water, the tier's cuts and its water table): how many chunks get each. Run by hand (`--ignored`).
#[test]
#[ignore]
fn falls_and_springs_census() {
    use std::cell::RefCell;
    use std::collections::HashMap;
    let world = continents::world(SEED);
    let (mut chunks, mut fall_chunks, mut lips, mut spring_chunks, mut lake_chunks) = (0, 0, 0, 0, 0);
    let mut seen = Vec::new();
    let mut sites = 0;
    for (x0, z0, size, stride) in [(1200, 1000, 1536, 16), (-2900, -4200, 1024, 16), (-8000, -8000, 16000, 96)] {
        for cz in (z0..z0 + size).step_by(stride) {
            for cx in (x0..x0 + size).step_by(stride) {
                let (cx, cz) = (cx & !15, cz & !15);
                chunks += 1;
                let set: RefCell<HashMap<[i32; 3], &'static str>> = RefCell::new(HashMap::new());
                let base = |[x, y, z]: [i32; 3]| {
                    let c = world.cached_column(x, z);
                    let y = f64::from(y) + 0.5;
                    if y < f64::from(c.ground) { "minecraft:stone" } else if c.water > DRY && y < f64::from(c.water) { "minecraft:water" } else { "minecraft:air" }
                };
                let block = |p: [i32; 3]| set.borrow().get(&p).copied().unwrap_or_else(|| base(p));
                {
                    let mut look = |p: [i32; 3]| caves::cell(block(p).split('[').next().unwrap());
                    let mut put = |p: [i32; 3], b: &'static str| {
                        set.borrow_mut().insert(p, b);
                    };
                    let mut pour = |_p: [i32; 3]| {};
                    let mut chunk = caves::Chunk { x0: cx, z0: cz, min_y: -64, max_y: 319, look: &mut look, set: &mut put, pour: &mut pour, boxes: &[] };
                    upper::fill(&world, &mut chunk);
                }
                let n = set.borrow().values().filter(|b| **b == "minecraft:water[level=1]").count();
                if set.borrow().values().any(|b| *b == "minecraft:water") {
                    lake_chunks += 1;
                }
                if n > 0 {
                    fall_chunks += 1;
                    lips += n;
                    seen.push(("fall", cx, cz));
                }
                if let Some(sp) = upper::springs::site(&world, cx, cz) {
                    sites += 1;
                    if sites <= 3 {
                        let [x, z] = sp.stream;
                        let col: Vec<&str> = (sp.water - 1..=sp.level + 2).map(|y| block([x, y, z])).collect();
                        println!("  site {sp:?}: stream column {col:?}");
                    }
                }
                let mut plan = Vec::new();
                let mut look = |p: [i32; 3]| caves::cell(block(p).split('[').next().unwrap());
                upper::springs::decorate(&world, cx, cz, &mut look, &mut plan);
                for (p, b) in &plan {
                    set.borrow_mut().insert(*p, *b);
                }
                // settled: still water never beside or over air, flowing and falling water always over water
                let air = |p: [i32; 3]| block(p) == "minecraft:air";
                let wet = |p: [i32; 3]| block(p).starts_with("minecraft:water");
                for (p, b) in &plan {
                    let [x, y, z] = *p;
                    match *b {
                        "minecraft:water" => {
                            assert!(!air([x, y - 1, z]), "still water over air at {p:?}");
                            for n in [[x + 1, y, z], [x - 1, y, z], [x, y, z + 1], [x, y, z - 1]] {
                                assert!(!air(n), "still water beside air at {p:?}");
                            }
                        }
                        "minecraft:water[level=1]" | "minecraft:water[level=8]" => assert!(wet([x, y - 1, z]), "{b} over no water at {p:?}"),
                        _ => {}
                    }
                }
                let lips = plan.iter().filter(|(_, b)| *b == "minecraft:water[level=1]").count();
                if lips > 0 {
                    let channel = plan.iter().any(|(_, b)| *b == "minecraft:air");
                    if channel { spring_chunks += 1; seen.push(("spring", cx, cz)); }
                    if lips > usize::from(channel) { fall_chunks += 1; seen.push(("cave fall", cx, cz)); }
                }
            }
        }
    }
    println!("{sites} spring sites by the map");
    println!("{chunks} chunks: {lake_chunks} with a cave lake, {fall_chunks} with a fall ({lips} lips), {spring_chunks} with a spring");
    for s in seen.iter().take(12) {
        println!("  {s:?}");
    }
}

/// Every skylight is a way in: open from the sky down into its tube, its rubble cone under the tube's roof with room
/// to walk off it along the tube.
#[test]
fn skylights_open_into_their_tubes() {
    let world = continents::world(SEED);
    let (mut open, mut all) = (0, 0);
    let mut plugged = Vec::new();
    for (vx, vz) in [(1057, 2601), (814, -9725), (-2163, -7690), (5137, 6896)] {
        for t in tubes::tubes_near(&world, vx, vz) {
            for &(i, _) in &t.skylights {
                all += 1;
                let p = t.pts[i];
                let (x, z) = (p[0].floor() as i32, p[1].floor() as i32);
                let g = world.cached_column(x, z).ground.ceil() as i32;
                let air = |y: i32| upper::block(&world, x, y, z).is_some_and(|(b, _)| b == "minecraft:air");
                // from the sky down to two blocks over the cone's top, all air, and the cone's top in the tube
                let top = (p[2] - 0.55 * t.b).floor() as i32 - 1;
                let cone = (top..g).rev().find(|&y| !air(y)).unwrap_or(top);
                let roof = (p[2] + t.b).floor() as i32;
                if cone + 2 <= roof {
                    open += 1;
                } else {
                    plugged.push((x, z, g, cone, roof));
                }
            }
        }
    }
    println!("skylights open into their tubes: {open} of {all}; plugged (x z ground cone-top roof): {plugged:?}");
    assert!(all >= 4 && plugged.is_empty());
}

/// The great ice caverns: where they are, how long, and that each is a walk of a few hundred blocks.
#[test]
fn ice_caverns_are_destinations() {
    use continents::caves::upper::cavern;
    let world = continents::world(SEED);
    let all = cavern::caverns_near(&world, 0, 0, 8000);
    for c in &all {
        let len: f64 = c.pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        let p = c.pts[0];
        let m = c.pts.iter().copied().max_by(|a, b| a[5].total_cmp(&b[5])).unwrap();
        let narrow = c.pts.iter().map(|p| p[4]).fold(f64::MAX, f64::min);
        println!("cavern from {:.0} {:.0} (floor {:.0}): {} steps, {len:.0} blocks; chamber at {:.0} {:.0} floor {:.0}, {:.0} tall, {:.0} wide; narrowest {:.0} wide; {} chasms (galleries at {:?}), {} grottos, {} crevasses, {} shafts {:?} (chasms lit {}/{}, grottos lit {}/{})",
            p[0], p[1], p[2], c.pts.len(), m[0], m[1], m[2], m[3], 2.0 * m[4], 2.0 * narrow, c.chasms.len(),
            c.chasms.iter().map(|ch| ch.bottom).collect::<Vec<_>>(), c.grottos.len(), c.crevasses.len(), c.shafts.len(),
            c.shafts.iter().map(|s| (s[0] as i32, s[1] as i32, s[2] as i32)).collect::<Vec<_>>(),
            c.chasms.iter().filter(|ch| c.shafts.iter().any(|s| s[3] == ch.bottom)).count(), c.chasms.len(),
            c.grottos.iter().filter(|g| c.shafts.iter().any(|s| s[0] == g[0] && s[1] == g[1])).count(), c.grottos.len());
        assert!(len >= 160.0);
        // (a chasm in every one, but where the deep dark lies close under the chamber or the halls beside it, where
        // its galleries would run: the cavern keeps over it, and there's no room for one)
        let mut dark = f64::MIN;
        for dz in (-48..=48).step_by(8) {
            for dx in (-48..=48).step_by(8) {
                dark = dark.max(cavern::dark_top(&world.cached_column(m[0] as i32 + dx, m[1] as i32 + dz)));
            }
        }
        // (a chamber 45 tall, or 38 where the deep dark under it raised its floor)
        assert!((m[3] >= 45.0 || m[2] - dark < 30.0 && m[3] >= 38.0) && m[4] >= 28.0, "no great chamber");
        assert!(!c.chasms.is_empty() || m[2] - dark < 30.0, "no chasm, and the deep dark {:.0} under the chamber", m[2] - dark);
        assert!(c.grottos.len() >= 2);
        // (daylight: at least one shaft into its chamber, the chasm or a grotto; no lanterns)
        assert!(!c.shafts.is_empty(), "a cavern with no daylight shaft");
    }
    println!("{} caverns within 8 km", all.len());
    assert!(!all.is_empty());
}

/// No ice that melts in the caves (James: lit caves turned their plain ice to water): across four seeds, every block
/// the tier puts in the ice caverns' chunks (their spans and their decoration: the cavern's dripstone, the cold
/// country's sheath, the palette's fade) and in the cold country's caves is packed ice, blue ice or not ice at all;
/// never plain ice or frosted ice. And the sheath's palette, over a field of points, never gives plain ice.
#[test]
fn no_ice_that_melts() {
    use std::collections::HashMap;
    let melts = |b: &str| {
        let base = b.split('[').next().unwrap_or(b);
        base == "minecraft:ice" || base == "minecraft:frosted_ice"
    };
    for seed in [SEED, 777, 4242, -90210] {
        let world = continents::world(seed);
        let s = world.seed();
        // the sheath's palette everywhere
        for i in 0..20_000 {
            let p = [(i * 37) % 900 - 450, (i * 11) % 200 + 20, (i * 53) % 900 - 450];
            if let Some(b) = upper::ice::sheath(s, p, i % 40) {
                assert!(!melts(b), "the sheath gives {b} at {p:?}");
            }
        }
        let caverns = upper::cavern::caverns_near(&world, 0, 0, 6000);
        let (mut chunks, mut blocks, mut shafts) = (0, 0usize, 0);
        for c in caverns.iter().take(3) {
            shafts += c.shafts.len();
            // every chunk the cavern's points, grottos and shafts touch, and those round them
            let mut want: Vec<(i32, i32)> = Vec::new();
            for p in c.pts.iter().map(|p| [p[0], p[1]]).chain(c.grottos.iter().map(|g| [g[0], g[1]])).chain(c.shafts.iter().map(|q| [q[0], q[1]])) {
                for (di, dj) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let k = ((p[0] as i32 >> 4) + di, (p[1] as i32 >> 4) + dj);
                    if !want.contains(&k) {
                        want.push(k);
                    }
                }
            }
            let (lo, hi) = (FLOOR_MIN as i32 - 8, 320);
            let mut cols: HashMap<(i32, i32), Vec<Option<(&'static str, Kind)>>> = HashMap::new();
            for &(ci, cj) in &want {
                chunks += 1;
                for z in cj * 16 - 1..cj * 16 + 17 {
                    for x in ci * 16 - 1..ci * 16 + 17 {
                        cols.entry((x, z)).or_insert_with(|| upper::column_blocks(&world, x, z, lo, hi));
                    }
                }
            }
            for v in cols.values() {
                for (b, _) in v.iter().flatten() {
                    blocks += 1;
                    assert!(!melts(b), "the cavern's spans give {b}");
                }
            }
            for &(ci, cj) in &want {
                let mut look = |p: [i32; 3]| {
                    let g = world.cached_column(p[0], p[2]).ground;
                    match cols.get(&(p[0], p[2])).and_then(|v| v.get((p[1] - lo) as usize).copied().flatten()) {
                        Some((b, _)) => caves::cell(b.split('[').next().unwrap_or("")),
                        None if (p[1] as f32) < g => caves::Cell::Solid,
                        None => caves::Cell::Air,
                    }
                };
                let mut plan = Vec::new();
                upper::decorate(&world, ci * 16, cj * 16, &mut look, &mut plan);
                for (p, b) in plan {
                    blocks += 1;
                    assert!(!melts(b), "the decoration gives {b} at {p:?}");
                }
            }
        }
        println!("seed {seed}: {} caverns, {chunks} chunks, {blocks} blocks the tier placed, {shafts} shafts: no ice that melts", caverns.len().min(3));
        assert!(!caverns.is_empty(), "seed {seed} has no ice cavern within 6 km");
    }
}

/// No ice cavern reaches vanilla's deep dark (the deep caves session: the cave biomes never take a deep-dark cell, so
/// a cavern in one would keep the deep dark's biome, and sculk would grow in its ice): across four seeds, in every
/// column of the caverns' boxes, the band the cave biome gives (floor - 2 up) is over the deep dark's top there.
#[test]
fn ice_caverns_keep_over_the_deep_dark() {
    for seed in [SEED, 777, 4242, -90210] {
        let world = continents::world(seed);
        let caverns = upper::cavern::caverns_near(&world, 0, 0, 6000);
        let (mut cols, mut least) = (0, i32::MAX);
        for c in &caverns {
            for z in (c.min[1] as i32..c.max[1] as i32).step_by(2) {
                for x in (c.min[0] as i32..c.max[0] as i32).step_by(2) {
                    if let Some((lo, hi)) = upper::cavern::band(&world, x, z) {
                        // (and the tier cuts no air of the cavern's at the deep dark's top or under it)
                        let dk = upper::cavern::dark_top(&world.cached_column(x, z)) as i32;
                        let blocks = upper::column_blocks(&world, x, z, dk - 40, dk + 3);
                        if let Some(i) = blocks.iter().position(|b| matches!(b, Some(("minecraft:air", Kind::Ice)))) {
                            panic!("seed {seed}: the cavern cuts air at {x} {} {z}, the deep dark's top {dk}", dk - 40 + i as i32);
                        }
                        let _ = hi;
                        let dark = upper::cavern::dark_top(&world.cached_column(x, z)) as i32;
                        cols += 1;
                        least = least.min(lo - dark);
                        assert!(lo > dark, "seed {seed}: the cavern's band at {x} {z} starts at {lo}, the deep dark's top {dark}");
                    }
                }
            }
        }
        println!("seed {seed}: {} caverns, {cols} columns, the band at least {least} over the deep dark", caverns.len());
        assert!(!caverns.is_empty());
    }
}

/// The desert caves (James: "sandy caves with dry winds and cacti pits. Underground oasis' and such also"): on four
/// seeds, how much of the arid country they lie under, their dune chambers, cactus pits and oases; and, in the
/// blocks the tier makes about each oasis, pit and a run of galleries, no sand or gravel over air and no water open
/// beside air (the pool sealed and still).
#[test]
fn desert_caves_hold_their_sand_and_water() {
    use continents::caves::upper::desert;
    let falls = |b: &str| matches!(b.split('[').next().unwrap_or(b), "minecraft:sand" | "minecraft:red_sand" | "minecraft:gravel");
    for seed in [SEED, 777, 4242, -90210] {
        let world = continents::world(seed);
        // the province's share of the arid country, on a grid
        let (mut arid, mut under) = (0, 0);
        for j in -60..60 {
            for i in -60..60 {
                let (x, z) = (i * 64, j * 64);
                let c = world.cached_column(x, z);
                if continents::ecology::arid(&c) && c.water <= DRY {
                    arid += 1;
                    under += usize::from(desert::province(&world, x, z, &c) > 0.5);
                }
            }
        }
        let oases = desert::oases_near(&world, 0, 0, 4000);
        let pits = desert::pits_near(&world, 0, 0, 4000);
        let mut chambers = 0;
        for j in -50..50 {
            for i in -50..50 {
                chambers += usize::from(desert::chamber_in(&world, i, j).is_some());
            }
        }
        println!("seed {seed}: arid columns {arid}, under the desert caves {under}; within 4 km: {} oases, {} pits, {chambers} dune chambers",
            oases.len(), pits.len());
        // the blocks about each oasis and pit (and a gallery run beside them)
        let mut places: Vec<(i32, i32, i32)> = oases.iter().take(3).map(|o| (o.x as i32, o.z as i32, o.r as i32 + 8)).collect();
        places.extend(pits.iter().take(4).map(|p| (p.x as i32, p.z as i32, p.r as i32 + 4)));
        let (mut blocks, mut sand, mut water) = (0usize, 0usize, 0usize);
        for &(cx, cz, r) in &places {
            let (lo, hi) = (0, 200);
            let mut cols = std::collections::HashMap::new();
            for z in cz - r - 1..=cz + r + 1 {
                for x in cx - r - 1..=cx + r + 1 {
                    cols.insert((x, z), upper::column_blocks(&world, x, z, lo, hi));
                }
            }
            // (a block the tier leaves alone is the ground's: solid under the map's ground, air over it)
            let at = |x: i32, y: i32, z: i32| -> &'static str {
                let g = world.cached_column(x, z).ground;
                match cols.get(&(x, z)).and_then(|v| v.get((y - lo) as usize).copied().flatten()) {
                    Some((b, _)) => b,
                    None if (y as f32) < g => "minecraft:stone",
                    None => "minecraft:air",
                }
            };
            for z in cz - r..=cz + r {
                for x in cx - r..=cx + r {
                    let g = f64::from(world.cached_column(x, z).ground);
                    for s in upper::column(&world, x, z) {
                        if s.kind == Kind::Desert && s.mode == Mode::Cut && f64::from(s.hi) > g - COVER {
                            assert!(desert_entrance(&world, x, z), "seed {seed}: the desert cave cut to {} at {x} {z}, ground {g:.1}", s.hi);
                        }
                    }
                    for y in lo + 1..hi - 1 {
                        let Some(Some((b, Kind::Desert))) = cols[&(x, z)].get((y - lo) as usize).copied() else { continue };
                        blocks += 1;
                        if falls(b) {
                            sand += 1;
                            assert!(at(x, y - 1, z) != "minecraft:air", "seed {seed}: {b} over air at {x} {y} {z}");
                        }
                        if b == "minecraft:water" {
                            water += 1;
                            for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)] {
                                let n = at(x + dx, y + dy, z + dz);
                                assert!(n != "minecraft:air" && !falls(n) || n == "minecraft:sand" && dy == -1,
                                    "seed {seed}: the oasis's water at {x} {y} {z} beside {n} ({dx} {dy} {dz})");
                            }
                        }
                    }
                }
            }
        }
        println!("  {blocks} blocks of the desert caves checked: {sand} sand and gravel all resting on ground, {water} water all held");
        assert!(under > 0 && !pits.is_empty(), "seed {seed}: no desert caves");
    }
}
