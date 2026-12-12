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
const SHORE: (f32, f32) = (10.0, 5.0);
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
/// country reaches into the warm zone to stay a place.) Read from the arid country's own climate (`Column::dry`, after
/// playtest 6: the mosaic's noise had broken it into patches with savanna between), and with a dry fringe about it,
/// ARID_FRINGE further out by the same measure: badlands on its hills, savanna plateau on its tablelands, windswept
/// savanna and savanna on its low ground, and no green valley floors.
const ARID: (f32, f32) = (0.36, -0.06);
const ARID_FRINGE: f32 = 0.08;
const FRINGE_GAIN: f32 = 4.5;
const FRINGE_WIDE: f32 = 3.0;
const FRINGE_PERIOD: f64 = 420.0;
/// Badlands from this tier (blocks over the sea) in the arid country, or this steep (the map's slope); desert below.
/// (After playtest 6: from 45 and 0.22, which broke the desert into pieces between its low hills.)
const ARID_HILL: f32 = 70.0;
const ARID_HILL_WOBBLE: (f32, f32) = (26.0, 14.0);
const HILL_PERIOD: (f64, f64) = (260.0, 70.0);
const ARID_STEEP: f32 = 0.32;
/// Both steepness tests (ARID_STEEP, and the fringe's 0.22) wander by this much at STEEP_PERIOD: at one slope
/// everywhere they drew a smooth hillside's badlands as an oval.
const STEEP_WOBBLE: f32 = 0.20;
const STEEP_PERIOD: f64 = 90.0;

/// Within the arid country, the mesa country (regions a km or two across): badlands down to the streams, their banks
/// too (after playtest 6: a strip of desert had run along each stream through it).
/// (Its edge warped by MESA_WARP blocks and broken by a finer noise: the two slow octaves alone drew each region as a
/// smooth oval of badlands in the desert.)
fn mesa_country(world: &Arc<World>, x: i32, z: i32) -> bool {
    let (fx, fz) = (f64::from(x), f64::from(z));
    let s = world.seed;
    let (wx, wz) = (fx + MESA_WARP * ops::fbm(s ^ 0xB112, fx, fz, 900.0, 3), fz + MESA_WARP * ops::fbm(s ^ 0xB113, fx, fz, 900.0, 3));
    ops::fbm(s ^ 0xB110, wx, wz, 1400.0, 2) + 0.16 * ops::fbm(s ^ 0xB114, fx, fz, 260.0, 3)
        + 0.07 * ops::fbm(s ^ 0xB116, fx, fz, 90.0, 2) > 0.12
}
const MESA_WARP: f64 = 320.0;

pub fn arid(c: &Column) -> bool {
    aridity(c) >= 0.0
}

/// How far into the arid country a column lies, by its climate (ARID): 0 at the edge, negative outside it.
pub fn aridity(c: &Column) -> f32 {
    // (a tropical island is never the arid country's: its desert and badlands had laid terracotta along its rim)
    if c.isle {
        return -1.0;
    }
    let t = c.dry[0] + (c.ground - SEA - c.tier) / LAPSE;
    let h = c.dry[1];
    (-h).min(t - BANDS[3]).max((ARID.1 - h).min(t - ARID.0))
}

/// How far out the dry fringe reaches at x z, by aridity (ARID_FRINGE).
/// (After playtest 6, the fringe had stood as an even band about every desert and along every dry coast: its reach
/// now runs from nothing, the arid country meeting the land beyond directly, to FRINGE_WIDE times ARID_FRINGE in wide
/// tongues, by a noise at FRINGE_PERIOD blocks.)
pub fn fringe_reach(seed: u64, x: i32, z: i32) -> f32 {
    let n = ops::fbm(seed ^ 0xF41D, f64::from(x), f64::from(z), FRINGE_PERIOD, 3) as f32;
    ARID_FRINGE * (1.0 + FRINGE_GAIN * n).clamp(0.0, FRINGE_WIDE)
}

/// The wander of the steepness tests (STEEP_WOBBLE).
fn steep_wobble(seed: u64, x: i32, z: i32) -> f32 {
    STEEP_WOBBLE * ops::fbm(seed ^ 0xB117, f64::from(x), f64::from(z), STEEP_PERIOD, 3) as f32
}

/// The tier from which the arid country's hills are badlands (ARID_HILL), wandering by ARID_HILL_WOBBLE blocks at
/// HILL_PERIOD (a broad and a fine wander): at one height everywhere it drew each lone hill's badlands as the
/// hill's contour, a smooth oval.
fn arid_hill(seed: u64, x: i32, z: i32) -> f32 {
    let (fx, fz) = (f64::from(x), f64::from(z));
    ARID_HILL + ARID_HILL_WOBBLE.0 * ops::fbm(seed ^ 0xB111, fx, fz, HILL_PERIOD.0, 3) as f32
        + ARID_HILL_WOBBLE.1 * ops::fbm(seed ^ 0xB115, fx, fz, HILL_PERIOD.1, 2) as f32
}

/// Whether a column's climate puts it in the dry fringe (not arid, within its reach), for the scans.
pub fn in_fringe(world: &Arc<World>, x: i32, z: i32, c: &Column) -> bool {
    let a = aridity(c);
    a < 0.0 && a >= -fringe_reach(world.seed, x, z)
}

/// The dry fringe about the arid country (ARID_FRINGE).
fn dry_fringe(s: &Site, c: &Column, hill: f32, steep: f32) -> B {
    if c.tier >= hill || c.slope > 0.22 + steep {
        if s.sp > 0.25 { B::WoodedBadlands } else { B::Badlands }
    } else if c.tier >= 28.0 && c.slope < 0.12 {
        B::SavannaPlateau
    } else if s.v > -0.25 {
        B::WindsweptSavanna
    } else {
        B::Savanna
    }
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
    /// Under the snow: the ground within CHERRY_SNOW of the local snow line or over it (whose line wobbles about
    /// 10 either way), so no cherry grove stands where its trees would find snow.
    snowbound: bool,
}

/// How far under the snow line a cherry grove keeps: a high meadow below the snows, as vanilla's are.
const CHERRY_SNOW: f64 = 12.0;
/// The lowest tier a cherry grove comes down to on a sunny mid-slope, under the temperate uplands (UPLAND[1]):
/// the uplands mostly lie within CHERRY_SNOW of the snow line, so the groves live on the slopes below them.
const CHERRY_LOW: f32 = 55.0;

/// A cherry grove's ground: temperate, sunny, in its special regions, under the snows.
fn cherry(s: &Site) -> bool {
    s.class == 2 && s.sunny && s.sp > 0.25 && !s.snowbound
}

/// The surface biome Ranges chooses at block x z (an index into `NAMES`), or None (the sea's, vanilla's).
pub fn surface(world: &Arc<World>, x: i32, z: i32, c: &Column) -> Option<usize> {
    ops::prof::time(5, || surface_inner(world, x, z, c))
}

fn surface_inner(world: &Arc<World>, x: i32, z: i32, c: &Column) -> Option<usize> {
    // (the sea's floor, under its water: ground under SEA - 1 is under the sea's top block; the coasts pass: a block
    // flush with the water, or just over it, on the sea's side of the map is the shore's, as a beach's sand)
    if c.ground < SEA - 1.0 && c.to_sea <= 0.0 {
        return None;
    }
    // a mushroom island's land (isles.rs): mushroom fields all over, to its rim
    if c.mushroom && c.ground >= SEA {
        return Some(B::MushroomFields as usize);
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
        snowbound: f64::from(c.ground) > super::surface::snow_line(f64::from(c.temperature)) - CHERRY_SNOW,
    };
    let stream = c.to_water < c.to_sea - 1.0;
    let b = if above < SHORE.1 && c.to_sea < SHORE.0 {
        shore(&site, world, x, z, c)
    } else if c.water > DRY && wide_water(world, x, z) {
        if site.class == 0 { B::FrozenRiver } else { B::River }
    } else if arid(c) {
        // the arid country, one place: desert on the low ground, badlands on its hills and mesas
        let hill = arid_hill(world.seed, x, z);
        let steep = steep_wobble(world.seed, x, z);
        if c.tier >= SUMMIT[2] || (site.crag && c.tier >= hill) {
            B::ErodedBadlands
        } else if c.tier >= hill || c.slope > ARID_STEEP + steep || mesa_country(world, x, z) {
            if site.sp > 0.25 { B::WoodedBadlands } else { B::Badlands }
        } else {
            B::Desert
        }
    } else if aridity(c) >= -fringe_reach(world.seed, x, z) {
        dry_fringe(&site, c, arid_hill(world.seed, x, z), steep_wobble(world.seed, x, z))
    } else if c.tier < UPLAND[[0, 0, 1, 2, 2][site.class]] && gorge(world, x, z, c) {
        // a gorge: its floor and walls take the country's woods and stony uplands, not the open lowland's (after
        // playtest 37, a deep mountain canyon's floor had read as plains)
        if c.slope > GORGE.2 { upland(&site) } else { woodland(&site) }
    } else if stream && c.to_water <= FLOOR.0 && c.slope < FLOOR.1 && c.tier < FLOOR.2 {
        valley(&site)
    } else {
        let family = [0, 0, 1, 2, 2][site.class];
        if c.tier >= SUMMIT[family] {
            summit(&site)
        } else if c.tier >= UPLAND[family] {
            upland(&site)
        } else if c.tier >= CHERRY_LOW && cherry(&site) {
            B::CherryGrove
        } else if site.slope > WOODED || site.shaded {
            woodland(&site)
        } else {
            lowland(&site, world, x, z, c)
        }
    };
    Some(b as usize)
}

/// The cold coasts (the coasts pass): over the variant noise (`Site::v`) past COLD_SHORE.0, on gentle ground (the map's
/// slope under COLD_SHORE.2), the spruce wood comes down to the shore (a strip of shingle at the waterline, surface.rs,
/// and the wood's own ground behind it); over the special noise past COLD_SHORE.1, a snowy beach.
const COLD_SHORE: (f32, f32, f32) = (0.2, 0.3, 0.2);

/// Whether a cold shore column is one where the spruce come down to the water.
pub fn spruce_shore(world: &Arc<World>, x: i32, z: i32, c: &Column) -> bool {
    class(c) == 1
        && c.slope < COLD_SHORE.2
        && ops::fbm(world.seed ^ 0xB10E, f64::from(x), f64::from(z), 500.0, 2) as f32 > COLD_SHORE.0
}

fn shore(s: &Site, world: &Arc<World>, x: i32, z: i32, c: &Column) -> B {
    if s.crag || (s.exposed && s.slope > 0.15) {
        return B::StonyShore;
    }
    match (s.class, s.wet) {
        (0, _) => B::SnowyBeach,
        (1, _) if s.v > COLD_SHORE.0 && c.slope < COLD_SHORE.2 => if s.sp < -0.3 { B::SnowyTaiga } else { B::Taiga },
        (1, _) if s.sp > COLD_SHORE.1 => B::SnowyBeach,
        // (after playtest 37: from sp > 0.1 and slope < 0.08, mangroves a rarity)
        (3 | 4, true) if s.sp > -0.1 && c.slope < 0.1 => B::MangroveSwamp,
        // (a temperate islet's mushroom fields: the warm seas' islands are beaches and jungle, the coasts pass)
        (2, true) if islet(world, x, z, c, s) => B::MushroomFields,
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

fn lowland(s: &Site, world: &Arc<World>, x: i32, z: i32, _c: &Column) -> B {
    match (s.class, s.wet) {
        (0, false) if s.slope < 0.08 && s.sp > 0.3 => B::IceSpikes,
        (0, false) => B::SnowyPlains,
        (0, true) => if s.v > 0.25 { B::SnowyPlains } else { B::SnowyTaiga },
        (1, false) => if s.v > 0.2 { B::OldGrowthPine } else { B::Taiga },
        (1, true) => B::Taiga,
        (2, false) => if s.v > 0.25 { B::SunflowerPlains } else { B::Plains },
        (2, true) => if s.v > 0.25 { B::FlowerForest } else { B::Forest },
        (3, false) => B::Savanna,
        (3, true) => if s.v > 0.2 { B::Plains } else { B::SparseJungle },
        (_, false) => B::Savanna,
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
        (2, _) if cherry(s) => B::CherryGrove,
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

/// A gorge: the ground GORGE.0 blocks off stands GORGE.1 or more over this column's on three sides or four; and the
/// slope over which its walls count as walls.
const GORGE: (i32, f32, f32) = (48, 30.0, 0.6);
/// Under a wall: on some side the ground GORGE.0 blocks off stands GORGE.1 over this column's and twice as far off
/// WALL over it (a bench or a valley side at a canyon wall's foot; playtest 37's "plains" stood on one).
const WALL: f32 = 80.0;

fn gorge(world: &Arc<World>, x: i32, z: i32, c: &Column) -> bool {
    let d = GORGE.0;
    let over = |dx: i32, dz: i32, by: f32| world.cached_column(x + dx, z + dz).ground > c.ground + by;
    let sides = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    sides.iter().filter(|&&(dx, dz)| over(dx * d, dz * d, GORGE.1)).count() >= 3
        || sides.iter().any(|&(dx, dz)| over(dx * d, dz * d, GORGE.1) && over(dx * 2 * d, dz * 2 * d, WALL))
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
    #[allow(dead_code)]
    Streamside,
    /// Ground at least `STEEP` steep (`ground_slope`, rise over run). (No feature uses it now.)
    #[allow(dead_code)]
    Steep,
    /// One of the tree library's forms (an index into `trees::FORMS`): kept where `tree_chance` says, by its kind,
    /// the land and the biome's weight for it.
    Tree(u16),
    /// Vanilla's own trees (`trees::STOCK`, copied as ranges:stock/NAME): only in the groves.
    Stock,
    /// One of the plant library's patches (an index into `plants::PLANTS`): kept where `plant_chance` says.
    Plant(u16),
    /// A boulder (stage 5's landforms, an index into `ROCKS`): kept in a boulder field, about a tor, an erratic's
    /// apron (continents::landform `scatter`).
    Rock(u16),
}

/// The landforms' boulders (ranges:rock/NAME): plain, mossy (in the wet), andesite.
pub const ROCKS: [&str; 3] = ["ranges:rock/boulder", "ranges:rock/mossy_boulder", "ranges:rock/stone_boulder"];
pub const STREAMSIDE: f32 = 5.0;
pub const STEEP: f32 = 1.0;

/// The rule of a Ranges placed feature, by its name; None for a feature with no rule of Ranges' own.
pub fn placement(name: &str) -> Option<Rule> {
    if name.starts_with("ranges:stock/") {
        return Some(Rule::Stock);
    }
    if name.starts_with("ranges:tree/") {
        return form_index(name).map(Rule::Tree);
    }
    if name.starts_with("ranges:plant/") {
        return plants::PLANTS.iter().position(|p| p.0 == name).map(|i| Rule::Plant(i as u16));
    }
    if name.starts_with("ranges:rock/") {
        return ROCKS.iter().position(|r| *r == name).map(|i| Rule::Rock(i as u16));
    }
    None
}

/// Whether x z is a shore's low bare ground by the sea: a beach's sand, red sand or shingle, a rock shelf, cobbles
/// (after playtest 40: spruce and oak had stood on the sand and the rock pools' shelves; only palms stand there,
/// shores.rs, and a cliff's top keeps its trees).
/// (And beside it: a tree on the bank's grass within 3 blocks of the shelf's edge had hung its crown out over it.)
pub fn shore_ground(world: &Arc<World>, x: i32, z: i32) -> bool {
    let c = world.cached_column(x, z);
    if c.to_sea > 40.0 || c.ground >= 72.0 || c.water > DRY {
        return false;
    }
    let bare = |x: i32, z: i32| {
        let q = world.cached_column(x, z);
        q.water <= DRY
            && q.ground < 72.0
            && ([3.0, 4.0, 7.0, 15.0, super::surface::COBBLESTONE, super::surface::MOSSY_COBBLESTONE]
                .contains(&super::surface::land_cover(world, x, z))
                // (or a shore's biome whatever its cover: a spruce had stood on a stony shore's outcrop)
                || [B::Beach as usize, B::SnowyBeach as usize, B::StonyShore as usize]
                    .iter()
                    .any(|&b| surface(world, x, z, &q) == Some(b)))
    };
    bare(x, z) || [(3, 0), (-3, 0), (0, 3), (0, -3), (2, 2), (-2, 2), (2, -2), (-2, -2)].iter().any(|&(dx, dz)| bare(x + dx, z + dz))
}

/// Whether the rule holds at block x z.
pub fn allows(rule: Rule, world: &Arc<World>, x: i32, z: i32) -> bool {
    let k = match rule {
        Rule::Tree(_) => 8,
        Rule::Stock => 9,
        Rule::Plant(_) => 10,
        _ => 8,
    };
    ops::prof::time(k, || allows_inner(rule, world, x, z))
}

/// Whether x z lies on a volcano's bare cone (peaks.rs): no tree, plant or boulder there.
pub fn on_cone(world: &Arc<World>, x: i32, z: i32) -> bool {
    let c = world.cached_column(x, z);
    c.peak == 2 && c.volcano.t < 0.8
}

fn allows_inner(rule: Rule, world: &Arc<World>, x: i32, z: i32) -> bool {
    if matches!(rule, Rule::Tree(_) | Rule::Stock | Rule::Plant(_) | Rule::Rock(_)) && on_cone(world, x, z) {
        return false;
    }
    // (and no tree on a horn's or pyramid's raised summit)
    if matches!(rule, Rule::Tree(_) | Rule::Stock) && world.cached_column(x, z).peak == 1 {
        return false;
    }
    match rule {
        Rule::Streamside => {
            let c = world.cached_column(x, z);
            c.water <= DRY && c.to_water > 0.0 && c.to_water <= STREAMSIDE && near_stream(world, x, z, c.to_water)
        }
        Rule::Steep => ground_slope(world, x, z) >= STEEP,
        // (a palm may stand there)
        Rule::Tree(i) if trees::FORMS[i as usize].1 != Kind::Palm && shore_ground(world, x, z) => false,
        Rule::Stock if shore_ground(world, x, z) => false,
        Rule::Tree(i) if trees::FORMS[i as usize].1 == Kind::Landmark => landmark_allows(world, i as usize, x, z),
        Rule::Tree(i) => {
            let s = stand(world, x, z);
            let p = tree_chance(i as usize, &s);
            p > 0.0 && unit(world.seed, x, z, u64::from(i) + 1) < p
        }
        Rule::Stock => {
            let s = stand(world, x, z);
            unit(world.seed, x, z, 0) < stock_chance(&s)
        }
        Rule::Plant(i) => {
            let p = plant_chance(world, i as usize, x, z);
            p > 0.0 && unit(world.seed, x, z, 0x9A00 + u64::from(i)) < p
        }
        Rule::Rock(i) => {
            let (px, pz) = world.map_point(x, z);
            let p = super::landform::scatter(world, px, pz);
            if p <= 0.0 || unit(world.seed, x, z, 0x20C0 + u64::from(i)) >= p {
                return false;
            }
            // the kind by the place: mossy in the wet, andesite in the dry and the cold, plain cobble otherwise
            let c = world.cached_column(x, z);
            let want = if c.humidity > 0.15 && c.temperature > -0.3 {
                1
            } else if c.humidity < -0.2 || c.temperature < -0.3 {
                2
            } else {
                0
            };
            i == want
        }
    }
}

// ---- stands (stage 3, docs/trees.md) -----------------------------------------------------------------------------
//
// Every tree Ranges places is a candidate (a placed feature's count) kept or dropped here, by what the land is like
// where it would stand: the *grove* field (low-frequency noise, raised by the biome's bias, wet ground and shelter,
// lowered by exposure and steepness) makes woods in clumps with edges and glades; old growth (giants, snags, fallen
// logs) is in sheltered low ground inside the groves; streamside forms follow the streams; wind-cut forms the exposed
// coasts and ridges; krummholz thins up the treeline; lone specimens stand in the open, more on hilltops; now and
// then a burnt patch holds only dead wood. No tree but a shrub or krummholz roots in stony ground (scree, gravel,
// bare rock). Vanilla's own trees for the biome stay too, but only in the groves (`stock_chance`).

use super::trees::{self, Kind};

/// What the stands know of a place.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stand {
    /// The palette's biome (an index into NAMES), if land.
    pub biome: Option<usize>,
    /// 0..1: in a grove (a sharp edge: mostly 0 or 1).
    pub grove: f32,
    /// 0..1: on a grove's outer edge (just outside it).
    pub edge: f32,
    /// 0..1: old growth (sheltered low ground in a grove).
    pub old: f32,
    /// 0..1: by a stream.
    pub wet: f32,
    /// 0..1: exposed (a ridge, a headland, a high bare slope).
    pub exposed: f32,
    /// 0..1: on a hilltop (over the ground about it).
    pub ridge: f32,
    /// 0..1: the treeline's band (krummholz), thinning upward.
    pub alpine: f32,
    /// Warm (temperature class warm or hot).
    pub warm: bool,
    /// Cold (temperature class cold or frozen).
    pub cold: bool,
    /// Stony ground (scree, gravel, bare rock) or steep.
    pub stony: bool,
    /// In a burnt patch.
    pub burnt: bool,
    /// 0..1: which of the biome's secondary woods grow here (a 90-block field; `secondary`).
    pub patch: f32,
    /// 0..1: on the coast proper, within about 100 blocks of the sea and below y 120 (the coastal species).
    pub sea: f32,
    /// Well above the snow line (snowfield ground, where no species roots).
    pub snowy: bool,
}

/// The grove field's threshold (fbm about -0.6..0.6) and the width of a grove's edge band below it.
const GROVE_AT: f32 = 0.2;
const GROVE_SOFT: f32 = 0.03;
const EDGE_BAND: f32 = 0.1;
/// A biome whose grove bias is this or more is a dense wood (the jungle, the dark woods): grove nearly throughout,
/// on steep ground too, its own trees in the grove DENSE_TREES times as many (after James's playtest: "jungle and dark
/// forests where the tree cover is a lot of the gimic").
const DENSE: f32 = 0.3;
const DENSE_TREES: f32 = 1.6;
/// The grove noise's scale (blocks), and the glades' (holes inside groves).
const GROVE_SCALE: f64 = 48.0;
const GLADE_SCALE: f64 = 24.0;
/// Shelter: the ground against the mean of a ring this far about.
const RING: f32 = 28.0;

/// A uniform 0..1 from a world seed, a block and a salt.
fn unit(seed: u64, x: i32, z: i32, salt: u64) -> f32 {
    (ops::mix(&[seed ^ 0x7EE5_7EE5, x as u64, z as u64, salt]) >> 40) as f32 / (1u64 << 24) as f32
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The grove bias of each palette biome (trees::BIOMES), and each biome's weight for each form, by palette index.
fn biome_tables() -> &'static (Vec<Option<f32>>, Vec<Vec<f32>>) {
    static T: std::sync::OnceLock<(Vec<Option<f32>>, Vec<Vec<f32>>)> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut bias = vec![None; NAMES.len()];
        let mut weights = vec![vec![0.0; trees::FORMS.len()]; NAMES.len()];
        for (name, b, forms) in trees::BIOMES {
            let Some(i) = NAMES.iter().position(|n| n == name) else { continue };
            bias[i] = Some(*b);
            for (f, w) in forms.iter() {
                weights[i][*f as usize] = *w;
            }
        }
        (bias, weights)
    })
}

/// Each palette biome's main wood (an index into trees::WOODS): the wood with the most weight among its forms.
fn main_wood(b: usize) -> Option<u8> {
    static T: std::sync::OnceLock<Vec<Option<u8>>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        biome_tables()
            .1
            .iter()
            .map(|w| {
                let mut by = [0.0f32; trees::WOODS.len()];
                for (i, f) in trees::FORMS.iter().enumerate() {
                    // (a species is a landmark, not the biome's wood)
                    if f.1 != Kind::Landmark {
                        by[f.2 as usize] += w[i];
                    }
                }
                let best = (0..by.len()).max_by(|&a, &b| by[a].total_cmp(&by[b]))?;
                (by[best] > 0.0).then_some(best as u8)
            })
            .collect()
    })[b]
}

/// How much of a biome's secondary wood grows at a stand: each secondary wood has its own band of the patch field
/// (about a third of it), so a wood's secondary trees come in patches of their own rather than mixed through every
/// grove, and most squares hold one wood or two.
fn secondary(wood: u8, patch: f32) -> f32 {
    let centre = (f32::from(wood) * 0.618_034).fract();
    let d = (patch - centre).abs();
    let d = d.min(1.0 - d);
    // (stage 6: narrower bands, so more squares hold their biome's one wood)
    1.0 - smooth(SECONDARY.0, SECONDARY.1, d)
}

/// A secondary wood's band of the patch field (where it grows in full, and where it is gone), and the old growth's
/// share over which every secondary wood grows in it (the mixed woods: three species and more).
const SECONDARY: (f32, f32) = (0.05, 0.1);
const MIXED_OLD: (f32, f32) = (0.6, 0.9);
/// Spruce's mature and tall forms kept at this share (its sizes ran tall); acacia's giants this many times as often
/// (its tall tail).
const SPRUCE_TALL: f32 = 0.55;
const ACACIA_GIANT: f32 = 3.0;

/// A form's index in trees::FORMS, by its placed feature's name.
fn form_index(name: &str) -> Option<u16> {
    static BY_NAME: std::sync::OnceLock<std::collections::HashMap<&'static str, u16>> = std::sync::OnceLock::new();
    BY_NAME
        .get_or_init(|| trees::FORMS.iter().enumerate().map(|(i, f)| (f.0, i as u16)).collect())
        .get(name)
        .copied()
}

/// The grove field at x z before the biome's bias and the land's (about -0.6..0.6).
fn grove_noise(seed: u64, x: i32, z: i32) -> f32 {
    let (fx, fz) = (f64::from(x), f64::from(z));
    // (stage 6's audit: one grove size everywhere read as an even leopard-spotting, so a slow field sets each region's
    // grove size, from small copses to broad woods)
    let w = smooth(-0.3, 0.3, ops::fbm(seed ^ 0x6A12, fx, fz, 700.0, 1) as f32);
    let small = ops::fbm(seed ^ 0x6A0E, fx, fz, GROVE_SCALE * 0.6, 3) as f32;
    let broad = ops::fbm(seed ^ 0x6A13, fx, fz, GROVE_SCALE * 1.8, 3) as f32;
    let n = ((1.0 - w) * small + w * broad) / ((1.0 - w).powi(2) + w * w).sqrt();
    let glade = ops::fbm(seed ^ 0x6A0F, fx, fz, GLADE_SCALE, 2) as f32;
    n + 0.12 * glade.min(0.0)
}

/// What the stands know of block x z.
pub fn stand(world: &Arc<World>, x: i32, z: i32) -> Stand {
    // (one stand per 4-block cell, read at its centre and kept per thread: every tree form's patch centres, the snow
    // rule's woods and the far trees ask for it, and the ring and the cover behind it are dear)
    use std::{cell::RefCell, collections::HashMap};
    thread_local! {
        static STANDS: RefCell<(u64, HashMap<(i32, i32), Stand>)> = RefCell::new((0, HashMap::new()));
    }
    let key = (x.div_euclid(4), z.div_euclid(4));
    if let Some(s) = STANDS.with_borrow(|(seed, m)| if *seed == world.seed { m.get(&key).copied() } else { None }) {
        return s;
    }
    let s = ops::prof::time(6, || stand_at(world, key.0 * 4 + 2, key.1 * 4 + 2));
    STANDS.with_borrow_mut(|(seed, m)| {
        if *seed != world.seed || m.len() > 200_000 {
            *seed = world.seed;
            m.clear();
        }
        m.insert(key, s);
    });
    s
}

fn stand_at(world: &Arc<World>, x: i32, z: i32) -> Stand {
    let c = world.cached_column(x, z);
    let Some(biome) = surface(world, x, z, &c) else { return Stand::default() };
    if c.water > DRY {
        return Stand { biome: Some(biome), ..Stand::default() };
    }
    let (bias, _) = biome_tables();
    let seed = world.seed;
    let g = c.ground;
    // shelter: the ground against a ring about it
    let ring = (0..8)
        .map(|k| {
            let a = k as f32 * std::f32::consts::TAU / 8.0;
            world.cached_column(x + (RING * a.cos()) as i32, z + (RING * a.sin()) as i32).ground
        })
        .sum::<f32>()
        / 8.0;
    let hollow = smooth(0.0, 8.0, ring - g);
    let ridge = smooth(2.0, 12.0, g - ring);
    let stream = c.to_water < c.to_sea - 1.0;
    let wet = if stream { 1.0 - smooth(2.0, 14.0, c.to_water) } else { 0.0 };
    let slope = ground_slope(world, x, z);
    let coast = 1.0 - smooth(10.0, 50.0, c.to_sea);
    let sea = (1.0 - smooth(60.0, 110.0, c.to_sea)) * (1.0 - smooth(105.0, 120.0, g));
    // (the line wobbles about 6 either way, and a grove lifts the snow off its own ground: well over it, then)
    let snowy = f64::from(g) > super::surface::snow_line(f64::from(c.temperature)) + 8.0;
    let high = smooth(110.0, 170.0, c.tier);
    let exposed = ridge.max(coast * smooth(0.0, 0.2, c.slope + 0.1)).max(high * smooth(0.2, 0.5, slope));
    let cover = super::surface::land_cover(world, x, z);
    // (a dense wood, the jungle and the dark woods, holds on steep ground too, as vanilla's do: only rock stops it)
    let dense = bias[biome].unwrap_or(-1.0) >= DENSE;
    let stony = super::surface::stony(cover) || (!dense && f64::from(slope) >= super::surface::STEEP);
    let raw = grove_noise(seed, x, z) + bias[biome].unwrap_or(-1.0) + 0.25 * wet + 0.12 * hollow
        - 0.2 * exposed
        - 0.25 * smooth(0.5, 1.0, slope);
    let grove = if stony { 0.0 } else { smooth(GROVE_AT - GROVE_SOFT, GROVE_AT + GROVE_SOFT, raw) };
    let edge = if grove > 0.5 { 0.0 } else { smooth(GROVE_AT - EDGE_BAND, GROVE_AT - GROVE_SOFT, raw) };
    let old = grove * smooth(0.2, 0.7, hollow.max(wet * 0.8)) * (1.0 - smooth(0.4, 0.8, slope)) * (1.0 - high);
    let alpine = smooth(50.0, 90.0, c.tier) * (1.0 - smooth(150.0, 230.0, c.tier));
    let burnt = ops::fbm(seed ^ 0x6A10, f64::from(x), f64::from(z), 260.0, 2) > 0.5;
    let patch = (0.5 + ops::fbm(seed ^ 0x6A11, f64::from(x), f64::from(z), 90.0, 2) as f32).clamp(0.0, 1.0);
    Stand { biome: Some(biome), grove, edge, old, wet, exposed, ridge, alpine, warm: class(&c) >= 3, cold: class(&c) <= 1, stony, burnt, patch, sea, snowy }
}

/// The share of vanilla's own tree candidates kept at a stand: all of them in a grove, none outside.
pub fn stock_chance(s: &Stand) -> f32 {
    if s.burnt || s.stony { 0.0 } else { s.grove }
}

/// The share of form `i`'s candidates kept at a stand: its kind's chance there times the biome's weight for it.
/// The jungle's wood (an index into trees::WOODS).
const JUNGLE: u8 = 5;
const MONTEREY: &str = "ranges:tree/spruce/monterey_cypress";

pub fn tree_chance(i: usize, s: &Stand) -> f32 {
    let Some(b) = s.biome else { return 0.0 };
    let w = biome_tables().1[b][i];
    if w <= 0.0 {
        return 0.0;
    }
    let (open, g) = (1.0 - s.grove, s.grove);
    let kind = trees::FORMS[i].1;
    // a beach (the coasts pass): a warm one's trees are its palms alone (shores.rs), whose silhouettes the beach's
    // oaks and jungle bushes had hidden; and no jungle wood (its bushes and old palm form) on a cooler one
    if b == B::Beach as usize && (s.warm || trees::FORMS[i].2 == JUNGLE) {
        return 0.0;
    }
    // the Monterey cypress, a mild coast's tree: none on a cold or snowy one (its arched crown had read as a palm by
    // the ice)
    if s.cold && trees::FORMS[i].0 == MONTEREY {
        return 0.0;
    }
    let hardy = kind == Kind::Landmark && landmark(i).is_some_and(|(h, _)| h >= 4);
    if s.stony && !hardy && !matches!(kind, Kind::Shrub | Kind::Krummholz | Kind::Windswept) {
        return 0.0;
    }
    let dead = if s.burnt { 1.0 } else { 0.0 };
    let live = 1.0 - dead;
    let p = match kind {
        Kind::Mature => live * (0.3 * g + open * (0.012 + 0.05 * s.ridge)),
        Kind::Young => live * (0.12 * g + 0.4 * s.edge + 0.03 * open),
        Kind::Shrub => live * (0.4 * s.edge + 0.1 * open),
        Kind::Thicket => live * 0.3 * s.edge,
        Kind::Broken => live * (0.04 * g + 0.06 * s.exposed * open),
        Kind::Giant => live * (0.35 * s.old + 0.015 * open * s.ridge),
        Kind::Tallpine => live * 0.2 * g,
        Kind::Snag => 0.05 * g + 0.3 * s.old + 0.1 * s.wet + 0.35 * dead,
        Kind::Fallen => 0.12 * g + 0.4 * s.old + 0.15 * s.wet + 0.02 * open + 0.3 * dead,
        Kind::Stump => 0.08 * g + 0.1 * s.edge + 0.12 * s.old + 0.01 * open + 0.3 * dead,
        Kind::Windswept => live * 0.35 * s.exposed * (1.0 - 0.5 * g),
        Kind::Krummholz => live * 0.4 * s.alpine * (1.0 - 0.5 * g),
        Kind::Streamside => live * 0.5 * s.wet,
        Kind::Swamp => live * (0.25 * g + 0.3 * s.wet),
        Kind::Palm => if s.warm { live * 0.3 } else { 0.0 },
        Kind::Mushroom => live * (0.12 * s.old + 0.015 * g),
        // a species: its habitat's share, times its expected trees a chunk (a patch a cell: `landmark_allows`)
        Kind::Landmark => {
            let Some((habitat, _)) = landmark(i) else { return 0.0 };
            // (no species on snowfield ground: it would find snow, ice or bare rock where it roots)
            if s.snowy {
                return 0.0;
            }
            let fit = match habitat {
                0 => open,
                1 => g,
                2 => (s.old + 0.25 * g).min(1.0),
                3 => 0.35 + 0.65 * s.wet,
                // (exposed coast: the sea cliffs and headlands, not inland ridges)
                4 => s.sea * (0.25 + 0.75 * s.exposed),
                _ => 1.0,
            };
            live * fit * landmark_density(i)
        }
    };
    let wood = trees::FORMS[i].2;
    let mix = if matches!(kind, Kind::Mushroom | Kind::Landmark) || main_wood(b) == Some(wood) {
        1.0
    } else {
        secondary(wood, s.patch).max(smooth(MIXED_OLD.0, MIXED_OLD.1, s.old))
    };
    let dense = if biome_tables().0[b].unwrap_or(-1.0) >= DENSE && matches!(kind, Kind::Young | Kind::Mature | Kind::Tallpine | Kind::Giant) {
        DENSE_TREES
    } else {
        1.0
    };
    let size = match (trees::WOODS[usize::from(wood)], kind) {
        ("spruce", Kind::Mature | Kind::Tallpine | Kind::Giant) => SPRUCE_TALL,
        ("acacia", Kind::Giant) => ACACIA_GIANT,
        _ => 1.0,
    };
    (p * w * mix * size * dense).min(1.0)
}

/// A species' habitat (0 open, 1 grove, 2 old growth, 3 wet, 4 exposed coast, 5 any) and cell (blocks), by its form.
pub fn landmark(i: usize) -> Option<(u8, u16)> {
    trees::LANDMARKS.iter().find(|l| usize::from(l.0) == i).map(|l| (l.1, l.2))
}

/// A species' patch, by its form: its radius (chunks about the cell's chosen chunk), the share of the patch's other
/// chunks kept, its trees a chunk, and their spacing (blocks).
pub fn landmark_patch(i: usize) -> Option<(u8, f32, u8, u8)> {
    trees::LANDMARKS.iter().find(|l| usize::from(l.0) == i).map(|l| (l.3, l.4, l.5, l.6))
}

/// Whether chunk offset (dx, dz) from a patch's middle is in a patch of this radius: 0 the middle; 1 the 3x3;
/// 2 the 5x5 less its corners.
fn in_patch(radius: u8, dx: i32, dz: i32) -> bool {
    let r = i32::from(radius);
    dx * dx + dz * dz <= r * r + r
}

/// A species' expected trees a chunk where its habitat suits it fully: a patch's chunks over the cell's, times its
/// trees a chunk (a second and third tree stand in about 4 chunks in 5 that have room: 0.8).
fn landmark_density(i: usize) -> f32 {
    let (Some((_, cell)), Some((radius, fill, per, _))) = (landmark(i), landmark_patch(i)) else { return 0.0 };
    let r = i32::from(radius);
    let chunks = (-r..=r).flat_map(|dz| (-r..=r).map(move |dx| (dx, dz))).filter(|&(dx, dz)| in_patch(radius, dx, dz)).count();
    let trees = if per <= 1 { 1.0 } else { 1.0 + 0.8 * f32::from(per - 1) };
    (1.0 + fill * (chunks as f32 - 1.0)) * trees * 256.0 / f32::from(cell).powi(2)
}

/// The middle chunk of a species' patch in its cell (chunk x, z), for the cell holding block x z: kept a radius in
/// from the cell's edges, so a patch never crosses into the next cell.
pub fn landmark_chunk(seed: u64, i: usize, cell: u16, x: i32, z: i32) -> (i32, i32) {
    let cell = i32::from(cell);
    let r = landmark_patch(i).map_or(0, |p| i32::from(p.0));
    let (cx, cz) = (x.div_euclid(cell), z.div_euclid(cell));
    let n = ((cell / 16) - 2 * r).max(1) as u64;
    let h = ops::mix(&[seed ^ 0x1A4D_3A2C, cx as u64, cz as u64, i as u64]);
    ((cx * cell >> 4) + r + (h % n) as i32, (cz * cell >> 4) + r + ((h >> 24) % n) as i32)
}

/// Whether a species (a landmark) stands in the chunk holding block x z: only in its cell's patch, about the cell's
/// chosen chunk (`landmark_chunk`), and there by its habitat's share over the chunk's spots (the mean of
/// `landmark_spots`), the patch's other chunks by its fill of that. The chunk decides, not the placement's spot in
/// it: the builder then stands its trees on the best spots that hold them (terrain `species_plan`), so a kept chunk
/// nearly always grows its tree.
fn landmark_allows(world: &Arc<World>, i: usize, x: i32, z: i32) -> bool {
    let (Some((_, cell)), Some((radius, fill, _, _))) = (landmark(i), landmark_patch(i)) else { return false };
    let (kx, kz) = (x >> 4, z >> 4);
    let (mx, mz) = landmark_chunk(world.seed, i, cell, x, z);
    if !in_patch(radius, kx - mx, kz - mz) {
        return false;
    }
    let spots = landmark_spots(world, i, kx, kz);
    let fit = spots.iter().map(|s| f64::from(s.2)).sum::<f64>() / 16.0 / f64::from(landmark_density(i)).max(1e-9);
    let p = if (kx, kz) == (mx, mz) { fit } else { fit * f64::from(fill) };
    p > 0.0 && f64::from(unit(world.seed, kx * 16, kz * 16, 0x1A4D + i as u64)) < p
}

/// A species' spots in chunk (kx, kz), on a 4-block lattice (16 of them, 2 in from each edge), where its chance
/// (tree_chance) is above nothing, likeliest first: (x, z, chance). Its builder tries them in this order.
pub fn landmark_spots(world: &Arc<World>, i: usize, kx: i32, kz: i32) -> Vec<(i32, i32, f32)> {
    let mut v: Vec<(i32, i32, f32)> = (0..16)
        .filter_map(|k| {
            let (x, z) = (kx * 16 + 2 + (k % 4) * 4, kz * 16 + 2 + (k / 4) * 4);
            let p = tree_chance(i, &stand(world, x, z));
            (p > 0.0).then_some((x, z, p))
        })
        .collect();
    v.sort_by(|a, b| b.2.total_cmp(&a.2).then((a.0, a.1).cmp(&(b.0, b.1))));
    v
}

/// Whether Ranges plants its trees (stage 3). `RANGES_TREES=off` turns it off for the whole game, to measure what
/// it costs: the biomes' decoration is then vanilla's, and the snow lies over the woods' ground too.
pub fn trees_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("RANGES_TREES").map_or(true, |v| v.trim() != "off"))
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

// ---- plants (stage 4, docs/plants.md) ----------------------------------------------------------------------------
//
// Each plant is a patch (a centre, then many tries about it: tools/plants.py); the rule keeps or drops the centre, so
// a kept patch is a drift of one species. Whether it is kept: the plant's community against the land there (open sunny
// ground, a wood's edge, the shade under canopy, by water, a rock face, dry ground), a slow lushness field with the
// wet and the humid (so bare, sparse and lush ground alternate), each plant's own drift field, and the biome's weight.

use super::plants::{self, Community};

/// Whether Ranges plants its plant library (stage 4). `RANGES_PLANTS=off` turns it off for the whole game.
pub fn plants_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("RANGES_PLANTS").map_or(true, |v| v.trim() != "off"))
}

/// What the plants know of a 4-block cell.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlantSite {
    pub biome: Option<usize>,
    /// The stand's fields (0..1).
    pub grove: f32,
    pub edge: f32,
    pub wet: f32,
    /// Facing the sun (south) on a slope: -1 shaded .. 1 sunny.
    pub sun: f32,
    /// A rock face.
    pub steep: bool,
    pub stony: bool,
    pub arid: bool,
    /// A river (water across), not a rill.
    pub river: bool,
    /// 0..1.3: how lush the ground is.
    pub lush: f32,
}

/// The plant site at the 4-block cell holding block x z, cached per thread.
pub fn plant_site(world: &Arc<World>, x: i32, z: i32) -> PlantSite {
    use std::{cell::RefCell, collections::HashMap};
    thread_local! {
        static SITES: RefCell<(u64, HashMap<(i32, i32), PlantSite>)> = RefCell::new((0, HashMap::new()));
    }
    let key = (x.div_euclid(4), z.div_euclid(4));
    SITES.with_borrow_mut(|(seed, sites)| {
        if *seed != world.seed || sites.len() > 100_000 {
            *seed = world.seed;
            sites.clear();
        }
        *sites.entry(key).or_insert_with(|| site_at(world, key.0 * 4 + 2, key.1 * 4 + 2))
    })
}

fn site_at(world: &Arc<World>, x: i32, z: i32) -> PlantSite {
    let c = world.cached_column(x, z);
    let s = stand(world, x, z);
    let seed = world.seed;
    let (fx, fz) = (f64::from(x), f64::from(z));
    let stream = c.water > DRY && c.to_sea > 2.0;
    let river = stream && wide_water(world, x, z);
    let steep = ground_slope(world, x, z) >= 0.9;
    let sun = c.aspect.sin() * smooth(0.03, 0.25, c.slope);
    let wet = if stream { 1.0 } else { s.wet };
    let lush = (0.75 + ops::fbm(seed ^ 0x9A01, fx, fz, 150.0, 2) as f32 * 1.2 + 0.25 * wet + 0.15 * c.humidity)
        .clamp(0.0, 1.3);
    PlantSite { biome: s.biome, grove: s.grove, edge: s.edge, wet, sun, steep, stony: s.stony, arid: arid(&c), river, lush }
}

/// Each palette biome's weight for each plant.
fn plant_tables() -> &'static Vec<Vec<f32>> {
    static T: std::sync::OnceLock<Vec<Vec<f32>>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut w = vec![vec![0.0; plants::PLANTS.len()]; NAMES.len()];
        for (name, palette) in plants::BIOMES {
            let Some(i) = NAMES.iter().position(|n| n == name) else { continue };
            for (p, v) in palette.iter() {
                w[i][*p as usize] = *v;
            }
        }
        w
    })
}

/// A plant's own drift field at x z (0..1): its patches of ground, some 30 blocks across.
fn drift(seed: u64, i: usize, x: i32, z: i32) -> f32 {
    smooth(-0.16, 0.04, ops::fbm(seed ^ (0x9B00 + i as u64), f64::from(x), f64::from(z), 30.0, 2) as f32)
}

/// Meadow flowers: one shared field whose bands each flower takes, so neighbouring drifts are of different flowers
/// and each drift is of one; where a second, slower field is high, the drifts run together into mixed meadow.
fn meadow_band(seed: u64, i: usize, x: i32, z: i32) -> f32 {
    let (fx, fz) = (f64::from(x), f64::from(z));
    // (the field's value wrapped round several times, so each band is as common as the next: a field read straight
    // gathers about its middle, and the flower whose band sat there took most meadows)
    let f = (3.0 * ops::fbm(seed ^ 0x9A02, fx, fz, 110.0, 2) as f32).rem_euclid(1.0);
    let centre = (i as f32 * 0.618_034).fract();
    let d = (f - centre).abs();
    let d = d.min(1.0 - d);
    let band = 1.0 - smooth(0.12, 0.2, d);
    let mixed = smooth(0.25, 0.4, ops::fbm(seed ^ 0x9A03, fx, fz, 70.0, 2) as f32);
    band.max(0.6 * mixed)
}

/// The share of plant `i`'s patch centres kept at block x z.
pub fn plant_chance(world: &Arc<World>, i: usize, x: i32, z: i32) -> f32 {
    let s = plant_site(world, x, z);
    let Some(b) = s.biome else { return 0.0 };
    let w = plant_tables()[b][i];
    if w <= 0.0 {
        return 0.0;
    }
    let seed = world.seed;
    let open = 1.0 - s.grove;
    let shady = (-s.sun).max(0.0);
    let soil = if s.stony { 0.25 } else { 1.0 };
    let dry = if s.arid { 1.0 } else { 0.0 };
    let p = match plants::PLANTS[i].1 {
        Community::Grass => s.lush * soil * (1.0 - 0.7 * dry) * (0.85 * open + 0.4 * s.edge + 0.55 * s.grove),
        Community::Meadow => {
            s.lush * soil * (1.0 - dry) * open * (1.0 - 0.7 * s.edge) * (0.5 + 0.5 * s.sun.max(0.0))
                * meadow_band(seed, i, x, z)
        }
        Community::Edge => (0.4 + 0.6 * s.lush) * soil * (0.9 * s.edge + 0.12 * open) * drift(seed, i, x, z),
        Community::Shade => {
            (0.5 + 0.5 * s.lush) * soil * (0.9 * s.grove + 0.35 * s.edge + 0.3 * shady) * drift(seed, i, x, z)
        }
        Community::Water => 0.9 * s.wet * if s.river { 1.6 } else { 1.0 },
        Community::Cliff => {
            if s.steep {
                0.8
            } else {
                0.0
            }
        }
        Community::Dry => (0.5 + 0.5 * s.sun.max(0.0)) * soil * (0.55 + 0.45 * dry) * (0.85 * open + 0.4 * s.edge),
        Community::Arid => (0.9 * dry + 0.2 * s.sun.max(0.0) * (1.0 - s.wet)) * (0.5 + 0.5 * drift(seed, i, x, z)),
        Community::Rare => 0.5 * open * s.lush * soil,
    };
    (p * w).clamp(0.0, 1.0)
}
