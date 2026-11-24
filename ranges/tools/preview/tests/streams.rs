//! The streams' form (src/streams.rs) over the tile at the origin: every channel in ground the land itself holds at
//! its level on both sides (no fins, no banks raised to it), no two channels close alongside at different levels,
//! every mouth open to the sea, and widths by catchment.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;
#[path = "../src/streams.rs"]
#[allow(dead_code)]
mod streams;

const SEED: i64 = 20261112;

#[test]
fn streams_lie_in_their_valleys_and_reach_the_sea() {
    let world = continents::world(SEED);
    let r = streams::report(&world, 2);
    streams::print(SEED, &r);
    // (after playtest 5's terrain pass a channel starts at 14 cells, not 9: about 38% fewer stream heads)
    assert!(r.pieces > 35_000, "only {} pieces checked", r.pieces);
    // land under the water within BANK of it on both sides: a fin (an aqueduct): none
    assert_eq!(r.fins, 0, "fins: {:?}", r.examples);
    // on one side: a few at most (where a lattice-scale wobble of the warp crosses a bank)
    assert!(r.sides * 20_000 <= r.pieces, "{} pieces with land under their water beside them: {:?}", r.sides, r.examples);
    // the lip clamp (ground made up to the water beside it) never more than a block
    assert_eq!(r.raised, 0, "bank columns raised more than a block");
    // single columns standing over the ground on both sides across a bank (a rock bench's edge, or the wall beside a
    // fall's lip where the valley below opens out): rare
    assert!(r.ridges * 1_000 <= r.banks_checked, "{} ridges in {} bank columns", r.ridges, r.banks_checked);
    assert_eq!(r.close, 0, "channels close alongside at different levels: {:?}", r.close_examples);
    assert_eq!(r.blocked, 0, "mouths with no sea-level water path to the open sea: {:?}", r.blocked_examples);
    // the hierarchy: trickles, brooks, streams and a few small rivers, by length
    let total: f64 = r.widths.iter().sum();
    let share = |k: usize| r.widths[k] / total;
    // (trickles were over 35% of the length; after playtest 5's cut in stream heads about a third)
    assert!(share(0) > 0.3, "trickles {:.2}", share(0));
    assert!(share(1) + share(2) > 0.2, "brooks {:.2}", share(1) + share(2));
    assert!(share(3) > 0.1, "streams {:.2}", share(3));
    assert!((0.01..0.1).contains(&share(4)), "small rivers {:.2}", share(4));
    // (after playtest 6 the fjords take the sea up the big rivers' lowest reaches, 3 deep: 4000 blocks of them at the
    // coast became 1340, while the 1-deep widened mouths of small streams in that width grew 2170 -> 2430; 2.2 -> 1.97)
    assert!(r.depth[4] >= 1.9, "rivers {:.2} deep", r.depth[4]);
}
