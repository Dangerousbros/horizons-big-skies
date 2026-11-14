//! The river network: its stretches join up, its watershed is whole, and in the world its oxbow lakes hold water,
//! its washes are dry and its deltas' distributaries reach the sea.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{
    DRY,
    tile::{Segment, N, SIZE},
};

const SEED: i64 = 20261112;

fn mid(s: &Segment) -> [f64; 2] {
    [f64::from(s.a[0] + s.b[0]) / 2.0, f64::from(s.a[1] + s.b[1]) / 2.0]
}

/// The world column over a point of tile 0 0's map.
fn column_at(world: &continents::World, p: [f64; 2]) -> continents::Column {
    let (x, z) = world.unwarp(p[0], p[1]);
    world.column(x.round() as i32, z.round() as i32)
}

#[test]
fn pieces_join_and_watershed_is_whole() {
    let world = continents::world(SEED);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    for l in &t.links {
        let pieces = &t.segments[l.first as usize..l.last as usize];
        assert!(!pieces.is_empty());
        for w in pieces.windows(2) {
            assert_eq!(w[0].b, w[1].a, "a stretch's pieces must join");
        }
        for s in pieces {
            assert!(s.half > 0.0 && s.depth > 0.0 && s.wall > 0.0, "bad piece {s:?}");
            assert!(!(s.dry && s.still), "a wash is never still water: {s:?}");
        }
    }
    // every basin is a cell whose water leaves the land (its own basin), and order is set on water only
    for (c, &b) in t.basin.iter().enumerate() {
        assert_eq!(t.basin[b as usize], b, "basin of {c} is not a mouth");
    }
    assert!(t.stream_order.iter().any(|&o| o >= 3), "no stream of order 3 or more");
    assert!(t.oxbows > 0 && !t.deltas.is_empty(), "oxbows {}, deltas {}", t.oxbows, t.deltas.len());
    assert!(SIZE > 0.0 && t.basin.len() == N * N);
}

#[test]
fn oxbows_hold_still_water() {
    let world = continents::world(SEED);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let (mut checked, mut wet) = (0, 0);
    for l in &t.links {
        let s = &t.segments[(l.first as usize + l.last as usize) / 2];
        if !(s.still && s.order == 0) {
            continue;
        }
        let c = column_at(&world, mid(s));
        checked += 1;
        if c.water != DRY && c.water >= s.level && c.current == [0.0; 2] {
            wet += 1;
        }
    }
    assert!(checked > 0);
    // the warp's inverse is approximate, so a few columns land on an oxbow's edge
    assert!(wet * 10 >= checked * 8, "{wet} of {checked} oxbows hold still water");
}

#[test]
fn washes_are_dry() {
    let world = continents::world(SEED);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let (mut checked, mut dry) = (0, 0);
    for l in t.links.iter().filter(|l| t.segments[l.first as usize].dry).take(200) {
        let s = &t.segments[(l.first as usize + l.last as usize) / 2];
        let c = column_at(&world, mid(s));
        checked += 1;
        if c.wash && (c.water == DRY || c.water <= c.floor) {
            dry += 1;
        }
    }
    assert!(checked > 0);
    assert!(dry * 10 >= checked * 8, "{dry} of {checked} washes are dry washes");
}

#[test]
fn distributaries_reach_the_sea() {
    let world = continents::world(SEED);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let mut ends = 0;
    for l in &t.links {
        let last = &t.segments[l.last as usize - 1];
        let first = &t.segments[l.first as usize];
        // a distributary: level with the sea, running from a delta's apex
        if last.level != 63.0 || last.still || !t.deltas.iter().any(|d| d.apex == first.a) {
            continue;
        }
        let c = column_at(&world, [f64::from(last.b[0]), f64::from(last.b[1])]);
        let ground = c.ground.min(c.floor).max(c.bank);
        assert!(ground < 63.0 || c.water >= 63.0, "a distributary ends on dry land: {c:?}");
        ends += 1;
    }
    assert!(ends >= 2, "only {ends} distributaries");
}
