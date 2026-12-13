//! Small-scale detail (docs/small-scale.md), built once a chunk at decoration through one placed feature
//! (ranges:ground/detail; terrain.rs `detail_plan`), before the trees and plants: the map's terrain has a 4-block
//! lattice, too coarse for a boulder or a crevasse, so these are blocks set on the generated ground.
//!
//! - glaciers: valley and cirque glaciers, their crevasses, moraines and proglacial lakes (glaciers.rs);
//! - summits: blockfields, small tors and snow patches on the flattish high tops (summits.rs);
//! - scree: cones at the feet of the walls (scree.rs);
//! - forest: the forest floor's logs, stumps, root mounds, ground patches, mushrooms and glade flowers (forest.rs);
//! - rivers: gravel bars, riffles, driftwood and margin ice (rivers.rs);
//! - boulders: strews and erratics (boulders.rs);
//! - shores: palms on the warm seas' beaches, ice along the cold seas' shores (shores.rs);
//! - shafts: a vanilla cave entrance that opened as a narrow shaft far down from open ground (a block or three wide,
//!   SHAFT.0 deep or more) is filled to the ground about it: a mouth in a hollow or a hillside stays, a trap does not.
//!
//! Nothing but the shafts' fill is built in a geothermal area or within GEO_CLEAR blocks of one: its kit is built there.
use super::{World, species::Cell};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// `RANGES_DETAIL=off` (or a list of parts to leave out, e.g. `boulders`): for the measures.
pub fn on(part: &str) -> bool {
    static OFF: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let off = OFF.get_or_init(|| std::env::var("RANGES_DETAIL").unwrap_or_default());
    !(off.trim() == "off" || off.split(',').any(|p| p.trim() == part))
}

/// Whether the chunk holding block x z may lie in a geothermal site's reach (geothermal::sites_near is empty all over
/// it otherwise): once a chunk, kept, so the many asking far from any site (the trees' treeline, the boulders, the
/// scree) skip the sites' lookup. (A chunk lies in one geothermal cell and one lone cell: both are multiples of 16; the
/// reach is sites_near's, widened by a chunk's half-diagonal.)
pub fn geo_near(world: &Arc<World>, x: i32, z: i32) -> bool {
    use super::geothermal as geo;
    thread_local! {
        static NEAR: RefCell<HashMap<(u64, i32, i32), bool>> = RefCell::new(HashMap::new());
    }
    let key = (world.seed(), x.div_euclid(16), z.div_euclid(16));
    if let Some(b) = NEAR.with_borrow(|m| m.get(&key).copied()) {
        return b;
    }
    let (x0, z0) = (key.1 * 16, key.2 * 16);
    let (mx, mz) = (f64::from(x0) + 7.5, f64::from(z0) + 7.5);
    let near = [(geo::CELL, false), (geo::LONE_CELL, true)].iter().any(|&(cell, lone)| {
        let (cx, cz) = (x0.div_euclid(cell), z0.div_euclid(cell));
        (-1..=1).any(|dz| {
            (-1..=1).any(|dx| {
                let s = if lone { geo::lone(world, cx + dx, cz + dz) } else { geo::site(world, cx + dx, cz + dz) };
                s.is_some_and(|s| (s.x - mx).hypot(s.z - mz) < s.r * 1.4 + 32.0 + 11.0)
            })
        })
    });
    NEAR.with_borrow_mut(|m| {
        if m.len() > 50_000 {
            m.clear();
        }
        m.insert(key, near);
    });
    near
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
    if on("shafts") {
        let mut look = |p: [i32; 3]| (*look.borrow_mut())(p);
        plug_shafts(world, x0, z0, &mut ground, &mut look, &mut out);
    }
    let shafts = out.len();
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
    if on("shores") {
        // (wood apart from rock: a pool mustn't take a trunk for the shelf, and the shelf's own wood is cleared)
        let mut shore_block = |p: [i32; 3]| match (*look.borrow_mut())(p) {
            Cell::Air | Cell::Plant => 0u8,
            Cell::Water => 1,
            Cell::Leaves | Cell::Log => 3,
            _ => 2,
        };
        super::shores::build(world, x0, z0, &mut ground, &mut shore_block, &mut out);
    }
    // none of it in a cave tier's way in from the sky (a skylight, a sinkhole's throat): a snow patch or a boulder
    // would cap it
    if super::caves::on("upper") {
        let mut entrance: HashMap<(i32, i32), bool> = HashMap::new();
        let tail: Vec<_> = out
            .drain(shafts..)
            .filter(|(p, _)| !*entrance.entry((p[0], p[2])).or_insert_with(|| super::caves::upper::entrance(world, p[0], p[2])))
            .collect();
        out.extend(tail);
    }
    // none of it in a geothermal area or within GEO_CLEAR blocks of one (its kit is built there; geothermal.rs)
    if geo_near(world, x0, z0) && !super::geothermal::sites_near(world, x0 + 8, z0 + 8).is_empty() {
        let mut near: HashMap<(i32, i32), bool> = HashMap::new();
        let mut keep = |x: i32, z: i32| {
            !*near.entry((x, z)).or_insert_with(|| {
                [(0, 0), (GEO_CLEAR, 0), (-GEO_CLEAR, 0), (0, GEO_CLEAR), (0, -GEO_CLEAR)]
                    .iter()
                    .any(|&(dx, dz)| super::geothermal::at(world, x + dx, z + dz).is_some())
            })
        };
        let tail: Vec<_> = out.drain(shafts..).filter(|(p, _)| keep(p[0], p[2])).collect();
        out.extend(tail);
    }
    out
}

/// How far (blocks) the detail keeps from a geothermal area's edge.
const GEO_CLEAR: i32 = 3;

/// A shaft: how deep (blocks under the ground about it) before it is filled, and how deep a fill goes at most.
const SHAFT: (i32, i32) = (12, 140);

/// Fills the chunk's narrow deep shafts: a column with no ground near the map's ground, open (no water) down SHAFT.0
/// blocks, where at least 6 of the 8 columns two blocks round have their ground; filled from the rock under it to
/// the ground about it, its top the country's (sand, soil or rock, by the columns about it).
fn plug_shafts(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    ground: &mut dyn FnMut(i32, i32) -> Option<i32>,
    look: &mut dyn FnMut([i32; 3]) -> Cell,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    for lz in 0..16 {
        for lx in 0..16 {
            let (x, z) = (x0 + lx, z0 + lz);
            if ground(x, z).is_some() {
                continue;
            }
            let c = world.cached_column(x, z);
            if c.water > super::DRY {
                continue;
            }
            // (a cave tier's own way in, a skylight or a sinkhole's throat, stays open)
            if super::caves::upper::entrance(world, x, z) {
                continue;
            }
            // the ground about it (in the chunk: a shaft on its edge is judged by the side it has)
            let mut tops = Vec::new();
            let mut seen = 0;
            let mut wet = 0;
            for (dx, dz) in [(2, 0), (-2, 0), (0, 2), (0, -2), (2, 2), (-2, 2), (2, -2), (-2, -2)] {
                if !(0..16).contains(&(lx + dx)) || !(0..16).contains(&(lz + dz)) {
                    continue;
                }
                seen += 1;
                if let Some(g) = ground(x + dx, z + dz) {
                    tops.push((g, look([x + dx, g, z + dz])));
                } else if world.cached_column(x + dx, z + dz).water > super::DRY {
                    // (a stream or the sea beside it: its surface is there, at the water)
                    wet += 1;
                }
            }
            if seen < 4 || tops.is_empty() || (tops.len() + wet) * 4 < seen * 3 {
                continue;
            }
            tops.sort_by_key(|t| t.0);
            let level = tops[tops.len() / 2].0;
            // down the shaft to its floor (rock), open all the way
            let mut y = level;
            let floor = loop {
                match look([x, y, z]) {
                    Cell::Air | Cell::Plant | Cell::Leaves | Cell::Log => {}
                    Cell::Water => break None,
                    _ => break Some(y),
                }
                y -= 1;
                if y < level - SHAFT.1 || y < -60 {
                    break None;
                }
            };
            let Some(floor) = floor else { continue };
            if level - floor < SHAFT.0 {
                continue;
            }
            let sandy = tops.iter().filter(|t| t.1 == Cell::Sand).count() * 2 > tops.len();
            let soil = tops.iter().filter(|t| t.1 == Cell::Soil).count() * 2 > tops.len();
            for y in floor + 1..=level {
                let b = if y == level {
                    if sandy { "minecraft:sand" } else if soil { "minecraft:grass_block" } else { "minecraft:stone" }
                } else if y >= level - 3 {
                    if sandy { "minecraft:sandstone" } else if soil { "minecraft:dirt" } else { "minecraft:stone" }
                } else if y < 0 {
                    "minecraft:deepslate"
                } else {
                    "minecraft:stone"
                };
                out.push(([x, y, z], b));
            }
        }
    }
}
