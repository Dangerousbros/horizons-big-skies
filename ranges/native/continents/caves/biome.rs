//! The caves' biomes: the cells each cave region and cavern owns, as the biome source sees them.
//!
//! James, after playing 84daa99: "The vanilla cave biomes are just that (biomes) they actually show as biomes in the
//! f3 and that lets the game control what mobs spawn, what the water looks like and other things. Ours aren't which I
//! think is allowing vanilla cave biomes to overlap." So every cave region is a biome in its own cells. The map's
//! temperature field reads a *code* there (as for Ranges' surface biomes, continents::ecology), and the Continents
//! biome source has an entry at each code (terrain.rs `own_biomes`): every lookup the game makes (the chunk's biomes,
//! F3, the mob spawns, the water's colour, the structures' biome checks, the decoration's biome filter) lands on it.
//! Vanilla's lush, dripstone and deep dark caves can't lie in a cell a region owns, nor can their decoration start in
//! one.
//!
//! The biomes:
//! - deep lush regions: vanilla's own `minecraft:lush_caves` (its mobs, its water, its decoration, all fitting);
//! - deep crystal, mushroom and copper regions, and the upper tier's ice caverns: `ranges:crystal_caves`,
//!   `ranges:mushroom_caves`, `ranges:copper_caves` and `ranges:ice_caves` (native/worldgen/biome). Each is a copy of
//!   vanilla's dripstone caves (its cave mob list and its ores, the same as vanilla's own cave biome gives) without the
//!   dripstone, with its own water colour. No vanilla biome fits them: lush caves' decoration would cover the crystal
//!   and copper with moss, dripstone caves' with dripstone, and the mushroom fields spawn no monsters at all.
//!
//! - the upper tier's desert caves and oases: `ranges:desert_caves` and `ranges:oasis_caves`, copies of the
//!   dripstone caves too (their cave mobs, no husks), dry and sandy in their colours, the oasis's water green.
//!
//! The bands come in an order, the first holding a y winning: the upper tier's ice caverns, its oases and desert
//! caves, its sulfur caves (and the plain band under a volcano's cone), then the deep regions.

use super::super::{Column, World};
use super::deep::region::{self, Style};
use std::sync::Arc;

/// The biomes' codes: past every palette code and the sulfur caves' (7.5), inside the field's range (to 8).
pub const ICE_CODE: f32 = 7.55;
pub const LUSH_CODE: f32 = 7.6;
pub const CRYSTAL_CODE: f32 = 7.65;
pub const MUSHROOM_CODE: f32 = 7.7;
pub const COPPER_CODE: f32 = 7.75;
/// The upper tier's desert caves and oases (upper/desert.rs).
pub const DESERT_CODE: f32 = 7.8;
pub const OASIS_CODE: f32 = 7.85;

/// The deep regions' biomes, by kind.
pub fn deep_biome(style: Style) -> (&'static str, f32) {
    match style {
        Style::Lush => ("minecraft:lush_caves", LUSH_CODE),
        Style::Crystal => ("ranges:crystal_caves", CRYSTAL_CODE),
        Style::Mushroom => ("ranges:mushroom_caves", MUSHROOM_CODE),
        Style::Copper => ("ranges:copper_caves", COPPER_CODE),
    }
}

/// The upper tier's ice caverns' biome.
pub const ICE: (&str, f32) = ("ranges:ice_caves", ICE_CODE);
/// The upper tier's desert caves' biomes: its galleries' and dune chambers' level under the province, and its oases.
pub const DESERT: (&str, f32) = ("ranges:desert_caves", DESERT_CODE);
pub const OASIS: (&str, f32) = ("ranges:oasis_caves", OASIS_CODE);

/// The cave biomes the caves choose, and their codes (for the biome source: terrain.rs `own_biomes`).
pub fn cave_biomes() -> impl Iterator<Item = (&'static str, f32)> {
    let deep = super::on("deep").then(|| [Style::Lush, Style::Crystal, Style::Mushroom, Style::Copper].map(deep_biome)).into_iter().flatten();
    let upper = super::on("upper").then_some([ICE, DESERT, OASIS]).into_iter().flatten();
    super::upper::cave_biomes().chain(upper).chain(deep)
}

/// A column's cave biome bands: (code, lowest y, highest y), the first holding a y winning.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bands {
    n: usize,
    b: [(f32, i32, i32); 4],
}

impl Bands {
    fn push(&mut self, band: (f32, i32, i32)) {
        if self.n < self.b.len() && band.1 <= band.2 {
            self.b[self.n] = band;
            self.n += 1;
        }
    }

    /// The code at block y of column `c`, if a band holds it (never within the surface biome's reach).
    pub fn code(&self, c: &Column, y: i32) -> Option<f32> {
        if y as f32 >= c.ground - super::super::ecology::SURFACE_DEPTH {
            return None;
        }
        self.b[..self.n].iter().find(|(_, lo, hi)| y >= *lo && y <= *hi).map(|b| b.0)
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
}

/// The cave biome bands under column x z (`c`). Kept for the last column asked: the biome source asks a column's ys
/// one at a time.
pub fn bands(world: &Arc<World>, x: i32, z: i32, c: &Column) -> Bands {
    // (not on the pack's reader, World::read_if_built: Big Skies' climate read wants the land's climate, and on a cold
    // thread the regions' choice would cost a tick)
    if super::super::reading_only() {
        return Bands::default();
    }
    thread_local! {
        static LAST: std::cell::Cell<(u64, i32, i32, Bands)> = std::cell::Cell::new((u64::MAX, 0, 0, Bands::default()));
    }
    let seed = world.seed();
    let (s0, x1, z1, last) = LAST.get();
    if (s0, x1, z1) == (seed, x, z) {
        return last;
    }
    let mut out = Bands::default();
    if super::on("upper") {
        if let Some((lo, hi)) = ice_band(world, x, z, c) {
            out.push((ICE_CODE, lo, hi));
        }
        let (oasis, desert) = super::upper::desert::bands(world, x, z, c);
        if let Some((lo, hi)) = oasis {
            out.push((OASIS_CODE, lo, hi));
        }
        if let Some((lo, hi)) = desert {
            out.push((DESERT_CODE, lo, hi));
        }
        if let Some(band) = super::upper::cave_biome(world, x, z, c) {
            out.push(band);
        }
    }
    if super::on("deep")
        && let Some((style, lo, hi)) = region::biome_band(world, x, z)
    {
        out.push((deep_biome(style).1, lo, hi));
    }
    LAST.set((seed, x, z, out));
    out
}

/// The ice caverns' band under a column (the upper tier's: its floor less 2 up to its roof and 3 over).
fn ice_band(world: &Arc<World>, x: i32, z: i32, c: &Column) -> Option<(i32, i32)> {
    super::upper::ice_cavern_band(world, x, z, c)
}
