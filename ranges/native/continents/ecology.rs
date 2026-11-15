//! What grows where, chosen by Ranges from the map's own column rather than by vanilla's climate picker.
//!
//! Two kinds of choice, both read from `Column` (ground, climate, `to_water`, slope, stream data):
//!
//! - **Biomes** (`biome`): where a rule here holds, the column's biome is Ranges' own. The choice reaches the game
//!   through the map's temperature field: it reads a *code* (`BIOMES`, all above `CODE_FLOOR`, out of vanilla's
//!   -1..1 range) instead of the temperature, and the Continents biome source has one entry per code, at that
//!   temperature, so the multi-noise picker can only land on it there. Every biome lookup the game makes (chunk
//!   biomes, structures, `/locate`, the far terrain's colours) goes through that picker, so all of them agree.
//!   Only near the surface (`SURFACE_DEPTH`): below it the caves keep vanilla's biomes.
//! - **Placed features** (`placement`, `allows`): a Ranges placed feature named here passes its `minecraft:biome`
//!   filter only where its rule holds too (the native hook on the decoration's biome filter asks `allows`).
//!   Block-precise: it is asked at the feature's own position.

use super::{Column, DRY, World};
use std::sync::Arc;

/// Sea level (y): the water's surface is the top of the blocks under it.
pub const SEA: f32 = 63.0;
/// Ranges' own biomes and the temperature code that selects each. Each needs a biome definition with
/// `"chosen": "rule"` in native/worldgen/biome (build_native.py checks).
pub const BIOMES: &[(&str, f32)] = &[("ranges:riverwood", 3.0)];
/// Temperatures at or above this are codes, not temperatures.
pub const CODE_FLOOR: f32 = 2.0;
/// Ranges' biome reaches this far below the ground (blocks), so a cliff face's features still find it; below, the
/// caves' biomes are vanilla's.
pub const SURFACE_DEPTH: f32 = 16.0;

/// The riverwood: temperate ground within 40 blocks of water (a stream or the sea), from 3 to 60 above the sea.
pub fn riverwood(c: &Column) -> bool {
    let above = c.ground - SEA;
    c.to_water <= 40.0
        && (3.0..60.0).contains(&above)
        && (-0.15..0.55).contains(&c.temperature)
        && c.humidity > -0.35
}

/// Ranges' own biome at this column and block y (an index into `BIOMES`), or None for vanilla's choice.
pub fn biome(c: &Column, y: i32) -> Option<usize> {
    if (y as f32) < c.ground - SURFACE_DEPTH {
        return None;
    }
    riverwood(c).then_some(0)
}

/// What the map's temperature field reads at this column and y: the temperature, or Ranges' biome's code.
pub fn temperature_field(c: &Column, y: i32) -> f32 {
    biome(c, y).map_or(c.temperature, |i| BIOMES[i].1)
}

/// A placed feature's rule on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Dry ground within `STREAMSIDE` blocks of a stream's edge (not the sea's).
    Streamside,
    /// Ground at least `STEEP` steep (`ground_slope`, rise over run).
    Steep,
}
pub const STREAMSIDE: f32 = 5.0;
pub const STEEP: f32 = 1.0;

/// The rule of a Ranges placed feature, by its name; None for a feature with no rule of Ranges' own.
pub fn placement(name: &str) -> Option<Rule> {
    Some(match name {
        "ranges:streamside_azalea" => Rule::Streamside,
        "ranges:cliff_coal" | "ranges:cliff_iron" | "ranges:cliff_copper" => Rule::Steep,
        _ => return None,
    })
}

/// Whether the rule holds at block x z.
pub fn allows(rule: Rule, world: &Arc<World>, x: i32, z: i32) -> bool {
    let c = world.cached_column(x, z);
    match rule {
        Rule::Streamside => {
            c.water <= DRY && c.to_water > 0.0 && c.to_water <= STREAMSIDE && near_stream(world, x, z, c.to_water)
        }
        Rule::Steep => ground_slope(world, x, z) >= STEEP,
    }
}

/// The final ground's slope at x z (rise over run across 4 blocks): unlike `Column::slope`, the slope of the map's
/// coarse (32-block) height, this sees the strata's walls, the streams' cones and the fine detail.
pub fn ground_slope(world: &Arc<World>, x: i32, z: i32) -> f32 {
    let g = |dx: i32, dz: i32| world.cached_column(x + dx, z + dz).ground;
    let (gx, gz) = ((g(2, 0) - g(-2, 0)) / 4.0, (g(0, 2) - g(0, -2)) / 4.0);
    gx.hypot(gz)
}

/// Whether the water `to_water` blocks away is a stream's (it may be the sea's): a stream column within a block or
/// two past that distance, in any of 16 directions.
fn near_stream(world: &Arc<World>, x: i32, z: i32, to_water: f32) -> bool {
    let r = to_water.ceil() + 1.0;
    (0..16).any(|k| {
        let a = k as f32 * std::f32::consts::TAU / 16.0;
        let (px, pz) = (x + (r * a.cos()).round() as i32, z + (r * a.sin()).round() as i32);
        world.cached_column(px, pz).channel != u32::MAX
    })
}
