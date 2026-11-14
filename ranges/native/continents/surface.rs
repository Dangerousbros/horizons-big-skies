//! What the ground is made of where the map shapes it, for Ranges' surface rule: three fields of the map that the
//! rule reads as noises (`ranges:continents/slope`, `/strata`, `/snow`; terrain.rs adds them and the rule, and a HEAD
//! on `NoiseStack::get3` answers them from here):
//!
//! - slope: how steep the map's ground is at a column (rise over run), so cliffs, risers and mountain faces are bare
//!   rock however they face (vanilla's `steep` sees only north and east faces of a few blocks);
//! - strata: the rock of a bed at a block, in beds a few blocks thick that keep their height across a whole range
//!   (warped gently, so they bend with it), of rocks that follow the climate: grey stone with andesite, tuff and
//!   calcite in temperate country, deepslate in the cold, sandstone in warm dry country, terracotta in the hottest;
//! - snow: how far a block stands above the snow line, which is low in the cold and high in the heat;
//! - cover: what grows on top of an arch: 1 moss, 2 turf (a sea arch's); what a bed under map water or a dry wash
//!   is made of: 3 gravel, 4 sand, 5 clay, 6 mud, 7 bare rock (the beds' own); else nothing.
//!
//! The fields read the world whose generator was built last (`set_current`): a game has one world open at a time.
use super::{DRY, World, ops};
use std::sync::{Arc, RwLock};

/// The fields, as the surface rule names them (`ranges:continents/<name>`), in the order of their ids.
pub const FIELDS: [&str; 4] = ["slope", "strata", "snow", "cover"];
/// A field's noise is defined with octave `FIELD_OCTAVE + id` and amplitude `MARK`: no vanilla noise is near either,
/// so the hook knows it by its first layer.
pub const FIELD_OCTAVE: i32 = -32;
pub const MARK: f64 = 500_000.0;
/// A first layer louder than this is one of Ranges' fields (MARK times the noise's normalisation, about 0.87).
pub const MARK_FLOOR: f32 = 100_000.0;

/// The rocks the strata are made of, by index (the surface rule's blocks; `strata` gives an index).
pub const ROCKS: [&str; 16] = [
    "minecraft:stone",
    "minecraft:andesite",
    "minecraft:tuff",
    "minecraft:calcite",
    "minecraft:diorite",
    "minecraft:granite",
    "minecraft:deepslate",
    "minecraft:sandstone",
    "minecraft:smooth_sandstone",
    "minecraft:terracotta",
    "minecraft:orange_terracotta",
    "minecraft:white_terracotta",
    "minecraft:brown_terracotta",
    "minecraft:yellow_terracotta",
    "minecraft:red_terracotta",
    "minecraft:light_gray_terracotta",
];
/// The beds' kinds: the common rock, its partner, a thin pale bed, a dark bed, a light bed, a second accent.
const KINDS: usize = 6;
/// Each climate's rock for each kind of bed (indices into ROCKS).
const TEMPERATE: [u8; KINDS] = [0, 1, 3, 2, 4, 1];
const COLD: [u8; KINDS] = [0, 1, 3, 6, 4, 2];
const HUMID_WARM: [u8; KINDS] = [0, 5, 3, 2, 4, 1];
const DRY_WARM: [u8; KINDS] = [7, 8, 11, 10, 13, 9];
const HOT: [u8; KINDS] = [9, 10, 11, 12, 13, 14];

/// How steep (rise over run, at the map's ground) ground is bare rock: the rule's threshold, for terrain.rs.
pub const STEEP: f64 = 1.0;
/// The snow line (absolute y) at temperature 0, and how far it moves for each unit of temperature.
const SNOW_LINE: f64 = 178.0;
const SNOW_LAPSE: f64 = 115.0;

/// Above this ground height (absolute y) the rock's climate cools by one unit of temperature for each ALPINE_LAPSE
/// blocks.
const ALPINE: f64 = 95.0;
const ALPINE_LAPSE: f64 = 200.0;

/// The beds from y -64 up: each y's kind, before the warp.
const BED_LOW: i32 = -64;
const BED_SPAN: usize = 512;

struct Current {
    world: Arc<World>,
    beds: Vec<u8>,
}

static CURRENT: RwLock<Option<Arc<Current>>> = RwLock::new(None);

/// The world whose generator is being built: the fields read it from now on.
pub fn set_current(seed: i64) {
    let world = super::world(seed);
    let current = Arc::new(Current { beds: beds(world.seed), world });
    if let Ok(mut c) = CURRENT.write() {
        *c = Some(current);
    }
}

/// The field with this id at a block (2D fields ignore y); what each reads with no Continents world: nothing steep,
/// no rock, no snow.
pub fn field(id: i32, x: f64, y: f64, z: f64) -> f32 {
    let current = CURRENT.read().ok().and_then(|c| c.clone());
    let Some(c) = current else {
        return if id == 2 { -1000.0 } else { -1.0 };
    };
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    match id {
        0 => {
            // an arch is bare rock, and the ground under a sea arch; a desert window's fin above its sill (no sand
            // left lying on its span, nor a patch of bare rock on the sand beside it)
            let arch = super::arch::near(&c.world, bx, bz).is_some_and(|a| {
                a.covers(x, z) && (a.kind == super::arch::Kind::Sea || ground(&c.world, bx, bz) > a.base + 1.0)
            });
            if arch { 10.0 } else { slope(&c.world, bx, bz) as f32 }
        }
        3 => match super::arch::near(&c.world, bx, bz) {
            // a sea arch's top grown over, in patches of moss and turf
            Some(a) if a.kind == super::arch::Kind::Sea && a.covers(x, z) => {
                if ops::perlin(c.world.seed ^ 0xC0BE, x / 6.0, z / 6.0) > -0.15 { 1.0 } else { 2.0 }
            }
            // the bed of map water (a lake, a river or a cirque's tarn), or of a desert wash: the water fills after
            // the trees are placed, so the bed is gravel, sand, clay or mud, where no sapling survives
            _ if submerged(&c.world, bx, bz) || bar_or_wash(&c.world, bx, bz) => bed(&c.world, bx, bz),
            _ => -1.0,
        },
        1 => strata(&c, bx, y, bz) as f32,
        2 => snow(&c.world, bx, y, bz) as f32,
        _ => -1.0,
    }
}

/// The field's id from its first layer's frequency (2^(FIELD_OCTAVE + id)).
pub fn field_id(frequency: f64) -> i32 {
    (frequency.log2() - FIELD_OCTAVE as f64).round() as i32
}

/// Whether map water stands over the ground at a column.
fn submerged(world: &Arc<World>, x: i32, z: i32) -> bool {
    let c = world.cached_column(x, z);
    c.water != DRY && (c.water as f64) > ground(world, x, z) + 0.5
}

/// A dry wash's bed, or a braided river's gravel bar standing out of its water.
fn bar_or_wash(world: &Arc<World>, x: i32, z: i32) -> bool {
    let c = world.cached_column(x, z);
    c.wash || (c.bed != 0 && c.water != DRY)
}

/// What the bed is made of at a column under map water or in a wash (a tarn's, with none given, gravel).
fn bed(world: &Arc<World>, x: i32, z: i32) -> f32 {
    match world.cached_column(x, z).bed {
        0 => super::GRAVEL as f32,
        b => b as f32,
    }
}

/// The ground as the world has it: down to a river's floor, up to its banks.
fn ground(world: &Arc<World>, x: i32, z: i32) -> f64 {
    let c = world.cached_column(x, z);
    let mut g = c.ground as f64;
    if c.floor < f32::MAX {
        g = g.min(c.floor as f64);
    }
    if c.bank != DRY {
        g = g.max(c.bank as f64);
    }
    g
}

/// Rise over run of the ground at a column, over 3 blocks either way.
pub fn slope(world: &Arc<World>, x: i32, z: i32) -> f64 {
    const D: i32 = 3;
    let gx = ground(world, x + D, z) - ground(world, x - D, z);
    let gz = ground(world, x, z + D) - ground(world, x, z - D);
    gx.hypot(gz) / (2 * D) as f64
}

/// The beds of a world: kinds and thicknesses drawn from its seed, the common rock thickest.
fn beds(seed: u64) -> Vec<u8> {
    let mut state = seed ^ 0x5EED_BED5_u64.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut out = Vec::with_capacity(BED_SPAN);
    while out.len() < BED_SPAN {
        let r = next();
        // kind: the common rock about 40% of beds, its partner a quarter, the contrasting thin beds the rest
        let kind = match r % 20 {
            0..=7 => 0,
            8..=12 => 1,
            13 | 14 => 2,
            15 | 16 => 3,
            17 | 18 => 4,
            _ => 5,
        };
        let thick = match kind {
            0 => 2 + (r >> 8) % 5,
            1 => 2 + (r >> 8) % 3,
            2 | 4 => 1 + (r >> 8) % 2,
            _ => 1 + (r >> 8) % 3,
        };
        for _ in 0..thick {
            out.push(kind as u8);
        }
    }
    out.truncate(BED_SPAN);
    out
}

/// The rock (index into ROCKS) of the bed at a block.
fn strata(c: &Current, x: i32, y: f64, z: i32) -> f64 {
    let s = c.world.seed;
    let (fx, fz) = (x as f64, z as f64);
    // the beds bend gently across a range, and dip a little one way
    let warp = 9.0 * ops::fbm(s ^ 0x57A7, fx, fz, 700.0, 2) + 3.0 * ops::fbm(s ^ 0x57A8, fx, fz, 160.0, 1);
    let y = (y + warp).floor() as i32 - BED_LOW;
    let kind = c.beds[y.clamp(0, BED_SPAN as i32 - 1) as usize] as usize;
    let col = c.world.cached_column(x, z);
    // the climate's edges interlock rather than run straight; high ground is colder (its rock grey and dark
    // whatever the lowland's climate below it)
    let t = col.temperature as f64 + 0.08 * ops::fbm(s ^ 0x57A9, fx, fz, 300.0, 2) - alpine_cooling(col.ground as f64);
    let h = col.humidity as f64;
    let palette = if t > 0.5 && h < 0.1 {
        &HOT
    } else if t > 0.2 && h < -0.1 {
        &DRY_WARM
    } else if t < -0.35 {
        &COLD
    } else if t > 0.2 {
        &HUMID_WARM
    } else {
        &TEMPERATE
    };
    palette[kind] as f64
}

/// How much colder the rock's climate is on ground this high (absolute y).
pub fn alpine_cooling(ground: f64) -> f64 {
    (ground - ALPINE).max(0.0) / ALPINE_LAPSE
}

/// The snow line (absolute y) where the climate's temperature is `t`, before its local wobble.
pub fn snow_line(t: f64) -> f64 {
    SNOW_LINE + SNOW_LAPSE * t.clamp(-0.8, 0.9)
}

/// How far a block stands above the snow line.
fn snow(world: &Arc<World>, x: i32, y: f64, z: i32) -> f64 {
    let s = world.seed;
    let col = world.cached_column(x, z);
    let line = snow_line(col.temperature as f64) + 10.0 * ops::fbm(s ^ 0x5A0E, x as f64, z as f64, 400.0, 2);
    y - line
}
