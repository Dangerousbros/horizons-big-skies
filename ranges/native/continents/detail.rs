//! Small-scale detail (docs/small-scale.md), built once a chunk at decoration through one placed feature
//! (ranges:ground/detail; terrain.rs `detail_plan`), before the trees and plants: the map's terrain has a 4-block
//! lattice, too coarse for a boulder or a crevasse, so these are blocks set on the generated ground.
//!
//! - glaciers: valley and cirque glaciers, their crevasses, moraines and proglacial lakes (glaciers.rs);
//! - summits: blockfields, small tors and snow patches on the flattish high tops (summits.rs);
//! - scree: cones at the feet of the walls (scree.rs);
//! - forest: the forest floor's logs, stumps, root mounds, ground patches, mushrooms and glade flowers (forest.rs);
//! - rivers: gravel bars, riffles, driftwood and margin ice (rivers.rs);
//! - boulders: strews and erratics (boulders.rs).
use super::{World, species::Cell};
use std::sync::Arc;

/// `RANGES_DETAIL=off` (or a list of parts to leave out, e.g. `boulders`): for the measures.
pub fn on(part: &str) -> bool {
    static OFF: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let off = OFF.get_or_init(|| std::env::var("RANGES_DETAIL").unwrap_or_default());
    !(off.trim() == "off" || off.split(',').any(|p| p.trim() == part))
}

/// The blocks of the chunk whose corner is x0 z0 (in the order to set them), from `look` (what a block is).
pub fn plan(world: &Arc<World>, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell) -> Vec<([i32; 3], &'static str)> {
    let mut out = Vec::new();
    if !on("all") {
        return out;
    }
    // each column's ground: the top solid block, found down from a little over the map's ground (None: water on top)
    let mut tops: [Option<Option<i32>>; 256] = [None; 256];
    let look = std::cell::RefCell::new(look);
    let mut ground = |x: i32, z: i32| -> Option<i32> {
        let (lx, lz) = (x - x0, z - z0);
        if !(0..16).contains(&lx) || !(0..16).contains(&lz) {
            return None;
        }
        let k = (lz * 16 + lx) as usize;
        if let Some(g) = tops[k] {
            return g;
        }
        let start = world.cached_column(x, z).ground.floor() as i32 + 4;
        let mut found = None;
        let mut look = look.borrow_mut();
        for y in (start - 14..=start).rev() {
            match (*look)([x, y, z]) {
                Cell::Air | Cell::Plant => {}
                Cell::Water => break,
                Cell::Leaves | Cell::Log => {}
                _ => {
                    found = Some(y);
                    break;
                }
            }
        }
        tops[k] = Some(found);
        found
    };
    let mut block = |p: [i32; 3]| match (*look.borrow_mut())(p) {
        Cell::Air | Cell::Plant => 0u8,
        Cell::Water => 1,
        _ => 2,
    };
    if on("glaciers") {
        super::glaciers::build(world, x0, z0, &mut ground, &mut block, &mut out);
    }
    if on("rivers") {
        super::rivers::build(world, x0, z0, &mut ground, &mut block, &mut out);
    }
    let mut open = |p: [i32; 3]| matches!((*look.borrow_mut())(p), Cell::Air | Cell::Plant);
    if on("summits") {
        super::summits::build(world, x0, z0, &mut ground, &mut open, &mut out);
    }
    if on("scree") {
        super::scree::build(world, x0, z0, &mut ground, &mut open, &mut out);
    }
    if on("forest") {
        let mut soil = |p: [i32; 3]| matches!((*look.borrow_mut())(p), Cell::Soil);
        super::forest::build(world, x0, z0, &mut ground, &mut soil, &mut open, &mut out);
    }
    if on("boulders") {
        super::boulders::build(world, x0, z0, &mut ground, &mut open, &mut out);
    }
    out
}
