//! Stage 5's landforms (docs/landforms.md), on the map: sites where the land explains them, still water held by its
//! rim, the forms kept clear of the streams, every family present, and something notable near any land.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{DRY, landform};

const SEED: i64 = 20261112;
const HALF: f64 = 4500.0;

fn sites() -> (std::sync::Arc<continents::World>, Vec<landform::Site>) {
    let world = continents::world(SEED);
    world.home();
    let sites = landform::sites(&world, -HALF, -HALF, HALF, HALF);
    (world, sites)
}

/// Each kind stands where its land is: stacks and skerries in the sea, still water and the dry land's forms on land,
/// and every site inside its own cell (so a column need ask only its own two cells).
#[test]
fn sites_follow_the_land() {
    let (world, sites) = sites();
    assert!(sites.len() > 200, "only {} sites", sites.len());
    for s in &sites {
        let c = world.base_at_map(s.x, s.z);
        match s.kind {
            landform::Kind::Stack | landform::Kind::Skerry | landform::Kind::Spit | landform::Kind::Fan => {
                assert!(c.ground < 63.0, "{:?} on land at {:.0} {:.0}", s.kind, s.x, s.z)
            }
            landform::Kind::Spring => {}
            _ => assert!(c.ground >= 63.0 && c.water == DRY, "{:?} off land at {:.0} {:.0}", s.kind, s.x, s.z),
        }
        let size = if s.landmark { landform::LANDMARK } else { landform::COMMON };
        let (cx, cz) = ((s.x / size).floor(), (s.z / size).floor());
        let (ix, iz) = (s.x - cx * size, s.z - cz * size);
        assert!(ix > 0.0 && ix < size && iz > 0.0 && iz < size, "{:?} at {:.0} {:.0} off its cell", s.kind, s.x, s.z);
    }
}

/// A pond, tarn, lake or hot pool: its water never stands over the ground at its rim, and no stream water lies in it
/// (the site keeps clear of the streams).
#[test]
fn still_water_is_held() {
    let (world, sites) = sites();
    let mut checked = 0;
    for s in sites.iter().filter(|s| matches!(s.kind, landform::Kind::Pond | landform::Kind::Tarn | landform::Kind::Lake | landform::Kind::HotPool)) {
        let (wx, wz) = world.unwarp(s.x, s.z);
        let c = world.column(wx.round() as i32, wz.round() as i32);
        assert!(c.water != DRY && c.channel == u32::MAX, "{:?} at {wx:.0} {wz:.0} holds no still water: {c:?}", s.kind);
        assert!((f64::from(c.water) - s.level).abs() < 0.01, "{:?} at {wx:.0} {wz:.0}: water {} not its level {}", s.kind, c.water, s.level);
        // walking out from the middle: the first dry column stands at the water's level or over it
        for k in 0..24 {
            let a = k as f64 * std::f64::consts::TAU / 24.0;
            for step in 1..120 {
                let r = step as f64 * 0.5;
                let (x, z) = world.unwarp(s.x + r * a.cos(), s.z + r * a.sin());
                let e = world.column(x.round() as i32, z.round() as i32);
                if e.water == DRY {
                    assert!(
                        f64::from(e.ground) >= s.level - 0.01,
                        "{:?} at {wx:.0} {wz:.0}: its rim at {x:.0} {z:.0} is {} under its level {}",
                        s.kind,
                        e.ground,
                        s.level
                    );
                    break;
                }
                assert!(e.channel == u32::MAX, "{:?} at {wx:.0} {wz:.0} runs into a stream at {x:.0} {z:.0}", s.kind);
            }
        }
        checked += 1;
    }
    assert!(checked >= 10, "only {checked} still waters");
}

/// Every family shows up, and from any land something notable is near (the brief: median under 200 blocks).
#[test]
fn every_family_and_something_near() {
    let (world, sites) = sites();
    for family in ["coast", "water", "rock", "cold"] {
        let n = sites.iter().filter(|s| s.kind.family() == family).count();
        assert!(n > 0, "no {family} landforms");
    }
    assert!(sites.iter().filter(|s| s.landmark).count() >= 5, "too few landmarks");
    let mut rng = continents::ops::Rng::new(7);
    let mut d = Vec::new();
    while d.len() < 400 {
        let (x, z) = (rng.uniform(-HALF * 0.8, HALF * 0.8), rng.uniform(-HALF * 0.8, HALF * 0.8));
        let c = world.base_at_map(x, z);
        if c.ground < 63.0 || c.water != DRY {
            continue;
        }
        d.push(sites.iter().map(|s| (s.x - x).hypot(s.z - z)).fold(f64::INFINITY, f64::min));
    }
    d.sort_by(f64::total_cmp);
    assert!(d[d.len() / 2] < 200.0, "median distance to a landform {:.0}", d[d.len() / 2]);
}

/// The same sites from a fresh read (a thread's cache gives what the land gives).
#[test]
fn sites_are_stable() {
    let world = continents::world(SEED);
    world.home();
    let a = landform::sites(&world, -2000.0, -2000.0, 2000.0, 2000.0);
    let b = std::thread::scope(|s| s.spawn(|| landform::sites(&world, -2000.0, -2000.0, 2000.0, 2000.0)).join().unwrap());
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert_eq!((x.kind, x.x.to_bits(), x.z.to_bits(), x.r.to_bits()), (y.kind, y.x.to_bits(), y.z.to_bits(), y.r.to_bits()));
    }
}

/// Stage 6: undercuts are cut under rock that stands over them (an alcove's or a sea cave's roof under its column's
/// ground), most of them open to the air at their own height, and the new kinds stand somewhere on the tile.
#[test]
fn undercuts_and_stage_6_kinds() {
    let (world, sites) = sites();
    for kind in [landform::Kind::Mesa, landform::Kind::Fan, landform::Kind::Outcrop] {
        assert!(sites.iter().any(|s| s.kind == kind), "no {kind:?}");
    }
    let (mut hollows, mut open) = (0, 0);
    let mut z = -3000;
    while z < 3000 {
        let mut x = -3000;
        while x < 3000 {
            let c = world.column(x, z);
            let [lo, hi] = c.hollow;
            if lo < hi {
                hollows += 1;
                assert!(hi - lo >= 3.0, "a hollow under 3 high at {x} {z}: {c:?}");
                assert!(c.ground >= hi + 2.0, "a hollow with no roof at {x} {z}: {c:?}");
                let out = (0..8).any(|k| {
                    let a = k as f64 * std::f64::consts::TAU / 8.0;
                    (1..=16).any(|s| {
                        let e = world.column(x + (a.cos() * s as f64).round() as i32, z + (a.sin() * s as f64).round() as i32);
                        e.ground < hi - 1.0
                    })
                });
                open += usize::from(out);
            }
            x += 8;
        }
        z += 8;
    }
    assert!(hollows > 100, "only {hollows} undercut columns");
    assert!(open * 10 >= hollows * 7, "{open} of {hollows} undercut columns open to the air");
}
