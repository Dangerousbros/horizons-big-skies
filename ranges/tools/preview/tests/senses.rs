//! What the map tells the other mods of the pack (continents::senses, docs/modpack-synergy.md): the arid country reads
//! dry, the geothermal sites' vents and the map's falls are found where they are, streams are told by size, and a cell
//! sums up its ground.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{DRY, ecology, geothermal, senses};

const SEED: i64 = 20261112;

#[test]
fn vanilla_temperatures_follow_the_bands() {
    let t = senses::vanilla_temperature;
    let mut last = f32::MIN;
    for i in -100..=100 {
        let v = t(i as f32 / 100.0);
        assert!(v >= last, "not rising at {i}");
        last = v;
    }
    assert!(t(-0.6) < 0.15, "frozen snows");
    assert!((0.6..0.9).contains(&t(0.0)), "temperate is plains-like: {}", t(0.0));
    assert!(t(0.9) >= 1.9, "hot is desert-hot");
}

#[test]
fn the_arid_country_reads_dry_and_the_wet_reads_wet() {
    let world = continents::world(SEED);
    let (mut driest, mut wettest) = (None::<(f32, i32, i32)>, None::<(f32, i32, i32)>);
    for j in -24..24 {
        for i in -24..24 {
            let (x, z) = (i * 300, j * 300);
            let c = world.cached_column(x, z);
            if c.to_sea <= 0.0 {
                continue;
            }
            let a = ecology::aridity(&c);
            if driest.is_none_or(|d| a > d.0) {
                driest = Some((a, x, z));
            }
            if wettest.is_none_or(|w| c.humidity > w.0) {
                wettest = Some((c.humidity, x, z));
            }
        }
    }
    let (a, x, z) = driest.expect("land");
    assert!(a > 0.0, "an arid country within 7 km");
    let s = senses::senses(&world, x, z);
    assert!(s.aridity > 0.0 && s.wetness < 0.12, "desert at {x} {z}: aridity {} wetness {}", s.aridity, s.wetness);
    assert!(s.temperature > 0.9, "desert air warm: {}", s.temperature);
    let (_, x, z) = wettest.unwrap();
    let w = senses::senses(&world, x, z);
    assert!(w.wetness > s.wetness + 0.4, "wettest {} vs desert {}", w.wetness, s.wetness);
}

#[test]
fn vents_falls_and_streams_are_found() {
    let world = continents::world(SEED);
    // a geothermal site, and the vents round it
    let c = geothermal::CELL;
    // (the first hot one: a Dead Sea site has no vents)
    let (site, vents) = (-16..16)
        .flat_map(|j| (-16..16).map(move |i| (i, j)))
        .filter_map(|(i, j)| geothermal::site(&world, i, j))
        .map(|site| {
            let vents = senses::vents_near(&world, site.x as i32 + 200, site.z as i32, 1000.0);
            (site, vents)
        })
        .find(|(_, v)| !v.is_empty())
        .expect("a hot geothermal site within 16 km");
    for v in &vents {
        assert!((f64::from(v.x) - site.x).hypot(f64::from(v.z) - site.z) < site.r * 1.6 + f64::from(c), "{v:?}");
        assert!(v.y > 40.0 && v.y < 260.0);
    }
    // the falls: each told one is a drop of 10 or more, its foot under its lip's water
    let mut found = None;
    for j in -6..6 {
        for i in -6..6 {
            let f = senses::falls_near(&world, i * 1500, j * 1500, 1500.0);
            if let Some(first) = f.first() {
                found = Some((i * 1500, j * 1500, *first));
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let (fx, fz, fall) = found.expect("a waterfall within 9 km");
    assert!(fall.drop >= 10.0 && fall.width >= 1.5, "{fall:?}");
    let near = senses::falls_near(&world, fall.x as i32 + 20, fall.z as i32, 200.0);
    assert!(near.iter().any(|f| (f.x - fall.x).hypot(f.z - fall.z) < 1.0), "the fall found from {fx} {fz} again close by");
    // streams: along lines across the map, the biggest told drains far more than a brook
    let mut best = None::<(f32, i32, i32)>;
    let (mut seen, mut small, mut last) = (0, f32::MAX, i32::MIN);
    'lines: for i in -4..4 {
        let x = i * 900 + 150;
        for z in (-5000..5000).step_by(3) {
            if z - last < 150 {
                continue;
            }
            let q = world.cached_column(x, z);
            if q.water > DRY && q.channel != u32::MAX && q.current[0].hypot(q.current[1]) > 0.05 && q.to_sea > 0.0 {
                last = z;
                let s = senses::senses(&world, x + 30, z);
                small = s.streams.iter().map(|s| s.area).fold(small, f32::min);
                if let Some(big) = s.streams.iter().map(|s| s.area).reduce(f32::max)
                    && best.is_none_or(|b| big > b.0)
                {
                    best = Some((big, x, z));
                }
                seen += 1;
                if seen > 120 {
                    break 'lines;
                }
            }
        }
    }
    let (area, x, z) = best.expect("a stream sampled");
    assert!(area > 0.1 && area > 8.0 * small, "a river of some size near {x} {z}: {area} km2 (the least {small})");
}

#[test]
fn a_cell_sums_its_ground() {
    let world = continents::world(SEED);
    for (x, z) in [(0, 0), (1300, -2170), (3000, 5450), (-2618, -3866)] {
        let c = senses::cell(&world, x - 64, z - 64, 128, 4);
        assert!(c.low <= c.mean && c.mean <= c.high, "{x} {z}: {c:?}");
        assert!((0.0..=1.0).contains(&c.sea) && (0.0..=1.0).contains(&c.wetness) && (0.0..=1.0).contains(&c.arid));
        assert!(c.snow_line > 60.0 && c.snow_line < 400.0);
    }
}

#[test]
fn a_geyser_keeps_its_beat() {
    let (x, z) = (1234.0, -567.0);
    let at = |t: f64| senses::geyser(t, x, z);
    let samples: Vec<f32> = (0..7200).map(|i| at(f64::from(i) * 0.25)).collect();
    assert!(samples.iter().all(|v| (0.0..=1.0).contains(v)));
    // it erupts, and spends most of its time quiet
    let high = samples.iter().filter(|v| **v > 0.8).count() as f32 / samples.len() as f32;
    let quiet = samples.iter().filter(|v| **v < 0.05).count() as f32 / samples.len() as f32;
    assert!(high > 0.005 && high < 0.15, "erupting {high}");
    assert!(quiet > 0.5, "quiet {quiet}");
    // the same time, the same answer; another geyser keeps another beat
    assert_eq!(at(321.5), at(321.5));
    let other: Vec<f32> = (0..7200).map(|i| senses::geyser(f64::from(i) * 0.25, -4000.0, 2500.0)).collect();
    assert!(samples.iter().zip(&other).any(|(a, b)| (a - b).abs() > 0.5));
}
