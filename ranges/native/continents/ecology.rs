//! What grows where, chosen by Ranges from the map's own column rather than by vanilla's climate picker.
//!
//! Two kinds of choice, both read from the map (`Column` and its neighbours):
//!
//! - **Biomes** (`surface`, the palette): every land column's surface biome is chosen here. The climate zone
//!   (temperature family x wet or dry) gives a palette; the column's place in the land picks a member of it: shore,
//!   stream, valley floor, lowland (open or wooded), upland, summit, and rarer specials. Height is read as the
//!   strata *tier* (`Column::tier`), so a biome changes at a wall, not halfway up a bench. The choice reaches the
//!   game through the map's temperature field: near the surface it reads a *code* (each biome's, in `BIOMES`, all
//!   at or above `CODE_FLOOR`, out of vanilla's -1..1 range) instead of the temperature, and the Continents biome
//!   source has one entry per code, at that temperature, so the multi-noise picker lands on it exactly there.
//!   Every biome lookup the game makes (chunk biomes, structures, the far terrain's colours) goes through that
//!   picker, so all of them agree. Below `SURFACE_DEPTH` the caves keep vanilla's biomes; the sea keeps vanilla's.
//! - **Placed features** (`placement`, `allows`): a Ranges placed feature named here passes its `minecraft:biome`
//!   filter only where its rule holds too (the native hook on the decoration's biome filter asks `allows`).

use super::{Column, DRY, World, ops};
use std::sync::Arc;

/// Sea level (y): the water's surface is the top of the blocks under it.
pub const SEA: f32 = 63.0;
/// Temperatures at or above this are codes, not temperatures.
pub const CODE_FLOOR: f32 = 2.0;
/// The codes' spacing (the picker's quantization is 1/10000, so far apart).
pub const CODE_STEP: f32 = 0.05;
/// The biome reaches this far below the ground (blocks), so a cliff face's features still find it; below, the
/// caves' biomes are vanilla's.
pub const SURFACE_DEPTH: f32 = 16.0;

macro_rules! biomes {
    ($($id:ident = $name:literal),* $(,)?) => {
        /// Every biome the palette names, in code order. Each `ranges:` one needs a biome definition with
        /// `"chosen": "rule"` in native/worldgen/biome (build_native.py checks).
        pub const NAMES: &[&str] = &[$($name),*];
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum B { $($id),* }
    };
}

biomes! {
    Plains = "minecraft:plains",
    SunflowerPlains = "minecraft:sunflower_plains",
    Forest = "minecraft:forest",
    FlowerForest = "minecraft:flower_forest",
    BirchForest = "minecraft:birch_forest",
    OldGrowthBirch = "minecraft:old_growth_birch_forest",
    DarkForest = "minecraft:dark_forest",
    DappledForest = "minecraft:dappled_forest",
    PaleGarden = "minecraft:pale_garden",
    Meadow = "minecraft:meadow",
    CherryGrove = "minecraft:cherry_grove",
    Swamp = "minecraft:swamp",
    MangroveSwamp = "minecraft:mangrove_swamp",
    River = "minecraft:river",
    FrozenRiver = "minecraft:frozen_river",
    Beach = "minecraft:beach",
    SnowyBeach = "minecraft:snowy_beach",
    StonyShore = "minecraft:stony_shore",
    MushroomFields = "minecraft:mushroom_fields",
    Taiga = "minecraft:taiga",
    OldGrowthPine = "minecraft:old_growth_pine_taiga",
    OldGrowthSpruce = "minecraft:old_growth_spruce_taiga",
    SnowyTaiga = "minecraft:snowy_taiga",
    SnowyPlains = "minecraft:snowy_plains",
    IceSpikes = "minecraft:ice_spikes",
    Grove = "minecraft:grove",
    SnowySlopes = "minecraft:snowy_slopes",
    FrozenPeaks = "minecraft:frozen_peaks",
    JaggedPeaks = "minecraft:jagged_peaks",
    StonyPeaks = "minecraft:stony_peaks",
    WindsweptHills = "minecraft:windswept_hills",
    WindsweptGravelly = "minecraft:windswept_gravelly_hills",
    WindsweptForest = "minecraft:windswept_forest",
    Savanna = "minecraft:savanna",
    SavannaPlateau = "minecraft:savanna_plateau",
    WindsweptSavanna = "minecraft:windswept_savanna",
    Desert = "minecraft:desert",
    Badlands = "minecraft:badlands",
    WoodedBadlands = "minecraft:wooded_badlands",
    ErodedBadlands = "minecraft:eroded_badlands",
    Jungle = "minecraft:jungle",
    SparseJungle = "minecraft:sparse_jungle",
    BambooJungle = "minecraft:bamboo_jungle",
    Riverwood = "ranges:riverwood",
}

/// Each palette biome's temperature code.
pub fn code(b: usize) -> f32 {
    CODE_FLOOR + CODE_STEP * (b as f32 + 1.0)
}

/// The biomes and their codes, for the biome source (terrain.rs `own_biomes`).
pub fn biomes() -> impl Iterator<Item = (&'static str, f32)> {
    NAMES.iter().enumerate().map(|(i, n)| (*n, code(i)))
}

/// Vanilla's temperature bands: frozen, cold, temperate, warm, hot.
const BANDS: [f32; 4] = [-0.45, -0.15, 0.2, 0.55];
/// The map's lapse: one unit of temperature per this many blocks of height (tile.rs). The zone is read at the tier's
/// height rather than the ground's, so a band changes at a wall.
const LAPSE: f32 = 230.0;

/// Shores: within this many blocks of the sea and at most this high over it.
const SHORE: (f32, f32) = (14.0, 5.0);
/// A stream's valley floor (blocks from the edge; the map's slope under
/// this; the tier under this).
const FLOOR: (f32, f32, f32) = (28.0, 0.22, 110.0);
/// Upland and summit tiers (blocks over the sea), by temperature family (cold, temperate, warm).
const UPLAND: [f32; 3] = [70.0, 95.0, 110.0];
const SUMMIT: [f32; 3] = [150.0, 175.0, 190.0];
/// Wooded rather than open: the map's slope over this (or shaded ground).
const WOODED: f32 = 0.16;
/// Steep enough for jagged peaks and stony shores (the final ground, rise over run).
const CRAG: f32 = 1.1;

/// The column's temperature class 0..4 (frozen, cold, temperate, warm, hot), read at its tier's height.
pub fn class(c: &Column) -> usize {
    let t = c.temperature + (c.ground - SEA - c.tier) / LAPSE;
    BANDS.iter().filter(|&&b| t >= b).count()
}

/// Arid land: hot and dry, or the hottest, driest of the warm. (Hot land is a small share of the map, so the arid
/// country reaches into the warm zone to stay a place.)
const ARID: (f32, f32) = (0.42, -0.12);
/// Badlands from this tier (blocks over the sea) in the arid country.
const ARID_HILL: f32 = 45.0;

/// Within the arid country, the mesa country (regions a km or two across): badlands down to the stream banks.
fn mesa_country(world: &Arc<World>, x: i32, z: i32) -> bool {
    ops::fbm(world.seed ^ 0xB110, f64::from(x), f64::from(z), 1400.0, 2) > 0.12
}

pub fn arid(c: &Column) -> bool {
    let t = c.temperature + (c.ground - SEA - c.tier) / LAPSE;
    c.humidity < 0.0 && (t >= BANDS[3] || (t >= ARID.0 && c.humidity < ARID.1))
}

/// What the palette knows of a column.
struct Site {
    /// Temperature class 0..4 (frozen..hot) and wet (humidity at or over 0).
    class: usize,
    wet: bool,
    humidity: f32,
    above: f32,
    slope: f32,
    crag: bool,
    /// The ground falls toward the south (the sun's side) or the north (shaded); toward the west near the sea
    /// (facing the westerly wind off it).
    sunny: bool,
    shaded: bool,
    exposed: bool,
    /// Variant (about 500 blocks) and special (about 900 blocks) noise, -1..1.
    v: f32,
    sp: f32,
}

/// The surface biome Ranges chooses at block x z (an index into `NAMES`), or None (the sea's, vanilla's).
pub fn surface(world: &Arc<World>, x: i32, z: i32, c: &Column) -> Option<usize> {
    if c.ground < SEA + 0.5 && c.to_sea <= 0.0 {
        return None;
    }
    let above = c.ground - SEA;
    let class = class(c);
    let s = world.seed;
    let (fx, fz) = (f64::from(x), f64::from(z));
    let (sin, cos) = (c.aspect.sin(), c.aspect.cos());
    let site = Site {
        class,
        wet: c.humidity >= 0.0,
        humidity: c.humidity,
        above,
        slope: c.slope,
        crag: ground_slope_wide(world, x, z) >= CRAG,
        sunny: c.slope > 0.06 && sin > 0.5,
        shaded: c.slope > 0.06 && sin < -0.5,
        exposed: (c.to_sea < 260.0 && c.slope > 0.06 && cos < -0.5) || (c.tier > 120.0 && c.slope > 0.35),
        v: ops::fbm(s ^ 0xB10E, fx, fz, 500.0, 2) as f32,
        sp: ops::fbm(s ^ 0xB10F, fx, fz, 900.0, 2) as f32,
    };
    let stream = c.to_water < c.to_sea - 1.0;
    let b = if above < SHORE.1 && c.to_sea < SHORE.0 {
        shore(&site, world, x, z, c)
    } else if c.water > DRY && wide_water(world, x, z) {
        if site.class == 0 { B::FrozenRiver } else { B::River }
    } else if arid(c) {
        // the arid country, one place: desert on the low ground, badlands on its hills and mesas
        if c.tier >= SUMMIT[2] || (site.crag && c.tier >= ARID_HILL) {
            B::ErodedBadlands
        } else if c.tier >= ARID_HILL || c.slope > 0.22 || mesa_country(world, x, z) && c.to_water > 12.0 {
            if site.sp > 0.25 { B::WoodedBadlands } else { B::Badlands }
        } else {
            B::Desert
        }
    } else if stream && c.to_water <= FLOOR.0 && c.slope < FLOOR.1 && c.tier < FLOOR.2 {
        valley(&site)
    } else {
        let family = [0, 0, 1, 2, 2][site.class];
        if c.tier >= SUMMIT[family] {
            summit(&site)
        } else if c.tier >= UPLAND[family] {
            upland(&site)
        } else if site.slope > WOODED || site.shaded {
            woodland(&site)
        } else {
            lowland(&site, world, x, z, c)
        }
    };
    Some(b as usize)
}

fn shore(s: &Site, world: &Arc<World>, x: i32, z: i32, c: &Column) -> B {
    if s.crag || (s.exposed && s.slope > 0.15) {
        return B::StonyShore;
    }
    match (s.class, s.wet) {
        (0, _) => B::SnowyBeach,
        (3 | 4, true) if s.sp > 0.1 && c.slope < 0.08 => B::MangroveSwamp,
        (2..=4, true) if islet(world, x, z, c, s) => B::MushroomFields,
        _ => B::Beach,
    }
}

/// A stream's valley floor.
fn valley(s: &Site) -> B {
    match (s.class, s.wet) {
        (0, _) => B::SnowyTaiga,
        (1, false) => B::Taiga,
        (1, true) => B::OldGrowthSpruce,
        (2, _) if s.humidity > 0.3 && s.slope < 0.06 && s.above < 20.0 => B::Swamp,
        (2, _) if s.humidity > -0.35 => B::Riverwood,
        (2, _) => B::Plains,
        (3, false) => B::Plains,
        (3, true) if s.slope < 0.06 && s.above < 20.0 => B::Swamp,
        (3, true) => B::SparseJungle,
        (_, false) => B::Savanna,
        (_, true) if s.above < 12.0 => B::MangroveSwamp,
        (_, true) => B::Jungle,
    }
}

fn lowland(s: &Site, world: &Arc<World>, x: i32, z: i32, c: &Column) -> B {
    match (s.class, s.wet) {
        (0, false) if s.slope < 0.08 && s.sp > 0.3 => B::IceSpikes,
        (0, false) => B::SnowyPlains,
        (0, true) => if s.v > 0.25 { B::SnowyPlains } else { B::SnowyTaiga },
        (1, false) => if s.v > 0.2 { B::OldGrowthPine } else { B::Taiga },
        (1, true) => B::Taiga,
        (2, false) => if s.v > 0.25 { B::SunflowerPlains } else { B::Plains },
        (2, true) => if s.v > 0.25 { B::FlowerForest } else { B::Forest },
        (3, false) if c.to_water > 90.0 && s.sp > 0.15 => B::Desert,
        (3, false) => B::Savanna,
        (3, true) => if s.v > 0.2 { B::Plains } else { B::SparseJungle },
        (_, false) => B::Desert,
        (_, true) => {
            let _ = (world, x, z);
            if s.v > 0.3 { B::SparseJungle } else { B::Jungle }
        }
    }
}

/// Slopes and shaded ground below the uplands.
fn woodland(s: &Site) -> B {
    match (s.class, s.wet) {
        (0, _) => B::SnowyTaiga,
        (1, false) => B::OldGrowthPine,
        (1, true) => B::OldGrowthSpruce,
        (2, false) => if s.v > 0.3 { B::OldGrowthBirch } else { B::BirchForest },
        (2, true) if s.shaded && s.sp < -0.4 => B::PaleGarden,
        (2, true) if s.shaded => B::DarkForest,
        (2, true) => if s.v > 0.15 { B::DappledForest } else { B::Forest },
        (3, false) if s.exposed => B::WindsweptSavanna,
        (3, false) => B::Savanna,
        (3, true) => if s.sp > 0.35 { B::BambooJungle } else { B::Jungle },
        (_, false) => if s.v > 0.2 { B::WoodedBadlands } else { B::Badlands },
        (_, true) => if s.sp > 0.2 { B::BambooJungle } else { B::Jungle },
    }
}

fn upland(s: &Site) -> B {
    match (s.class, s.wet) {
        (0, false) => B::SnowySlopes,
        (0, true) => B::Grove,
        (1, _) if s.sunny && s.slope < 0.25 => B::Meadow,
        (1, false) => B::WindsweptGravelly,
        (1, true) => B::WindsweptForest,
        (2, _) if s.sunny && s.sp > 0.25 => B::CherryGrove,
        (2, _) if s.exposed => B::WindsweptHills,
        (2, false) => B::Meadow,
        (2, true) => if s.v > 0.0 { B::Meadow } else { B::Taiga },
        (3, false) => B::SavannaPlateau,
        (3, true) => B::Forest,
        (_, false) if s.slope > 0.35 => B::ErodedBadlands,
        (_, false) => B::WoodedBadlands,
        (_, true) => B::SparseJungle,
    }
}

fn summit(s: &Site) -> B {
    match s.class {
        0 if s.crag => B::JaggedPeaks,
        0 => B::FrozenPeaks,
        1 if s.crag => B::JaggedPeaks,
        1 => B::SnowySlopes,
        4 if !s.wet => B::ErodedBadlands,
        _ => B::StonyPeaks,
    }
}

/// Water across: the columns 4 blocks off on all four sides are water too (a river, not a small stream, whose
/// water takes its banks' biome).
fn wide_water(world: &Arc<World>, x: i32, z: i32) -> bool {
    [(4, 0), (-4, 0), (0, 4), (0, -4)].iter().all(|(dx, dz)| world.cached_column(x + dx, z + dz).water > DRY)
}

/// A small island: land near the sea with the sea all round it, 90 blocks off in four directions.
fn islet(world: &Arc<World>, x: i32, z: i32, c: &Column, s: &Site) -> bool {
    if c.to_sea > 40.0 || s.sp < 0.2 {
        return false;
    }
    [(90, 0), (-90, 0), (0, 90), (0, -90)].iter().all(|(dx, dz)| world.cached_column(x + dx, z + dz).ground < SEA)
}

/// Ranges' biome at this column and block y (an index into `NAMES`), or None for vanilla's choice.
pub fn biome(world: &Arc<World>, x: i32, z: i32, c: &Column, y: i32) -> Option<usize> {
    if (y as f32) < c.ground - SURFACE_DEPTH {
        return None;
    }
    surface(world, x, z, c)
}

/// What the map's temperature field reads at this column and y: the temperature, or the biome's code.
pub fn temperature_field(world: &Arc<World>, x: i32, z: i32, c: &Column, y: i32) -> f32 {
    biome(world, x, z, c, y).map_or(c.temperature, code)
}

/// The same, given the column's surface choice (`surface`), for a whole column of y.
pub fn field_value(c: &Column, chosen: Option<usize>, y: i32) -> f32 {
    match chosen {
        Some(b) if (y as f32) >= c.ground - SURFACE_DEPTH => code(b),
        _ => c.temperature,
    }
}

/// The riverwood (kept for the features proof's tests): the temperate valley floor.
pub fn riverwood(world: &Arc<World>, x: i32, z: i32, c: &Column) -> bool {
    surface(world, x, z, c) == Some(B::Riverwood as usize)
}

/// A placed feature's rule on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Dry ground within `STREAMSIDE` blocks of a stream's edge (not the sea's).
    Streamside,
    /// Ground at least `STEEP` steep (`ground_slope`, rise over run). (No feature uses it now.)
    #[allow(dead_code)]
    Steep,
}
pub const STREAMSIDE: f32 = 5.0;
pub const STEEP: f32 = 1.0;

/// The rule of a Ranges placed feature, by its name; None for a feature with no rule of Ranges' own.
pub fn placement(name: &str) -> Option<Rule> {
    Some(match name {
        "ranges:streamside_azalea" => Rule::Streamside,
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

/// The same across 8 blocks: its neighbours are the biome lattice's own points (every 4 blocks), so the biome
/// lookups that ask it mostly find them cached.
fn ground_slope_wide(world: &Arc<World>, x: i32, z: i32) -> f32 {
    let g = |dx: i32, dz: i32| world.cached_column(x + dx, z + dz).ground;
    let (gx, gz) = ((g(4, 0) - g(-4, 0)) / 8.0, (g(0, 4) - g(0, -4)) / 8.0);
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
