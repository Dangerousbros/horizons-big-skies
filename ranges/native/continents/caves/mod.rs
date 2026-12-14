//! The caves Ranges adds under its land, in two tiers (docs/caves-upper.md, and the deep tier's own doc):
//! - the **upper** tier (`upper/`): natural caves shaped by the land over them (karst, lava tubes, ice caves, sea
//!   caves, halls, a water table), from the surface down to `UPPER_FULL`;
//! - the **deep** tier (`deep.rs`, or a `deep/` folder with its own mod.rs): the fantasy caves, at full strength under `DEEP_FULL`.
//!
//! Between the two a smoothstep hands over (`tier_weight`). This file is the one registration point both tiers share:
//! the chunk fill (`fill_chunk`, from terrain.rs `fill_proto`, after vanilla's noise, aquifers, surface and carvers and
//! before any feature), the decoration pass (`decorate`, the placed feature `ranges:ground/caves`), what each tier
//! occupies (`sites_near`), the preview's view of a block (`block`), and what Horizon Wilds hears and sees (`sense`).
//! Each tier's own code lives in its own files.

pub mod biome;
pub mod deep;
pub mod upper;

use super::World;
use std::sync::{Arc, OnceLock};

/// The upper tier is at full strength at and above this y; the deep tier at and below `DEEP_FULL`.
pub const UPPER_FULL: f64 = 8.0;
pub const DEEP_FULL: f64 = -8.0;

/// How much each tier holds at height y: (upper, deep), summing to 1, a smoothstep across UPPER_FULL..DEEP_FULL.
/// (The same everywhere: the deepslate line stays vanilla's y 0..8.)
pub fn tier_weight(y: f64) -> (f64, f64) {
    let upper = super::smooth(DEEP_FULL, UPPER_FULL, y);
    (upper, 1.0 - upper)
}

/// `RANGES_CAVES=off` (both tiers), `upper` or `deep` (that tier alone): for the measures.
pub fn on(tier: &str) -> bool {
    static OFF: OnceLock<String> = OnceLock::new();
    let off = OFF.get_or_init(|| std::env::var("RANGES_CAVES").unwrap_or_default().trim().to_owned());
    !(off == "off" || off.split(',').any(|t| t.trim() == tier))
}

/// What a cave is, for the preview's colours and for Wilds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    None,
    /// Vanilla's own caves (lidded, flooded or dried, iced).
    Vanilla,
    Karst,
    Tube,
    Ice,
    Sea,
    Hall,
    /// Water the water table set (upper tier).
    Table,
    /// The upper tier's desert caves: sandy galleries, dune chambers, cactus pits, oases.
    Desert,
    /// The deep tier's own kinds (its numbering).
    Deep(u8),
}

/// What a block in the chunk is, as far as the caves care.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Air,
    Water,
    Lava,
    /// Stone, deepslate and the other ground blocks a cave may cut, or line.
    Solid,
    /// An ore (or a vein's raw block): a cave may cut it, but never lines it over.
    Ore,
    /// Ice, packed ice, blue ice, snow blocks (a glacier's).
    Ice,
    /// Anything else (a structure's block, a plant): left as it is.
    Other,
}

/// What a block's name is to the caves.
pub fn cell(name: &str) -> Cell {
    match name.trim_start_matches("minecraft:") {
        "air" | "cave_air" | "void_air" | "" => Cell::Air,
        "water" | "bubble_column" => Cell::Water,
        "lava" => Cell::Lava,
        "ice" | "packed_ice" | "blue_ice" | "snow_block" => Cell::Ice,
        n if n.ends_with("_ore") || n.starts_with("raw_") && n.ends_with("_block") => Cell::Ore,
        n if matches!(
            n,
            "stone" | "deepslate" | "granite" | "diorite" | "andesite" | "tuff" | "calcite" | "dirt" | "gravel" | "sand"
                | "sandstone" | "clay" | "coarse_dirt" | "grass_block" | "podzol" | "mud" | "basalt" | "smooth_basalt"
                | "blackstone" | "terracotta" | "red_sand" | "red_sandstone" | "dripstone_block" | "moss_block"
                | "rooted_dirt" | "smooth_sandstone" | "cobbled_deepslate"
        ) || n.ends_with("_terracotta") =>
        {
            Cell::Solid
        }
        _ => Cell::Other,
    }
}

/// One chunk being generated, as the caves see it: its blocks to read and set, and what they must leave alone.
pub struct Chunk<'a> {
    pub x0: i32,
    pub z0: i32,
    pub min_y: i32,
    pub max_y: i32,
    pub look: &'a mut dyn FnMut([i32; 3]) -> Cell,
    /// Sets a block (a vanilla block state, `name[prop=value,...]`).
    pub set: &'a mut dyn FnMut([i32; 3], &'static str),
    /// Marks a fluid block for an update once the chunk is in place (water that should pour: a spring, a fall).
    pub pour: &'a mut dyn FnMut([i32; 3]),
    /// The structures reaching into the chunk (inclusive boxes): no cave cuts into them.
    pub boxes: &'a [([i32; 3], [i32; 3])],
}

impl Chunk<'_> {
    /// Whether a block lies in a structure's box.
    pub fn in_structure(&self, [x, y, z]: [i32; 3]) -> bool {
        self.boxes.iter().any(|(a, b)| x >= a[0] && x <= b[0] && y >= a[1] && y <= b[1] && z >= a[2] && z <= b[2])
    }
}

/// The caves' blocks in a chunk as it is generated (terrain.rs `fill_proto`): the upper tier, then the deep.
pub fn fill_chunk(world: &Arc<World>, chunk: &mut Chunk) {
    if on("upper") {
        upper::fill(world, chunk);
    }
    if on("deep") {
        deep::fill(world, chunk);
    }
}

/// The caves' decoration in the chunk at x0 z0, once the chunk's terrain is finished (the placed feature
/// `ranges:ground/caves`, in the underground decoration step): things that sit on finished walls.
pub fn decorate(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    look: &mut dyn FnMut([i32; 3]) -> Cell,
) -> Vec<([i32; 3], &'static str)> {
    let mut plan = Vec::new();
    if on("upper") {
        upper::decorate(world, x0, z0, look, &mut plan);
    }
    if on("deep") {
        deep::decorate(world, x0, z0, look, &mut plan);
    }
    plan
}

/// A volume a tier's cave occupies (inclusive box), so the other tier (or another mod) can keep out of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub kind: Kind,
    pub min: [i32; 3],
    pub max: [i32; 3],
}

/// Both tiers' cave volumes within r blocks of x z.
pub fn sites_near(world: &Arc<World>, x: i32, z: i32, r: i32) -> Vec<Site> {
    let mut out = upper::sites_near(world, x, z, r);
    out.extend(deep::sites_near(world, x, z, r));
    out
}

/// What the caves make of block x y z in solid ground, for the preview (no engine: the caves on the map's own ground,
/// without vanilla's): the block and its kind, None where the caves leave the ground as it is.
pub fn block(world: &Arc<World>, x: i32, y: i32, z: i32) -> Option<(&'static str, Kind)> {
    let (u, d) = tier_weight(f64::from(y));
    let upper = if u > 0.0 && on("upper") { upper::block(world, x, y, z) } else { None };
    upper.or_else(|| if d > 0.0 && on("deep") { deep::block(world, x, y, z) } else { None })
}

/// What Horizon Wilds needs of the caves about a place (senses.rs `Senses::cave`), from either tier, at every depth
/// (the place is a column; Wilds picks by the player's height, and asks `sites_near` what kind of cave it is in).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sense {
    /// Still cave water near the place: its middle (x y z: y the water's top) and reach (blocks).
    pub lakes: Vec<([f32; 3], f32)>,
    /// Water pouring underground (a spring, a fall in the water table): its top (x y z) and drop (blocks).
    pub falls: Vec<([f32; 3], f32)>,
    /// Openings to the sky (a cave mouth, a skylight, a glacier portal): middle (x y z), size (blocks) and the way it
    /// faces (unit x y z: up for a skylight).
    pub openings: Vec<([f32; 3], f32, [f32; 3])>,
    /// Running cave water (a deep river's channel): points along its course every RIVER_STEP blocks, each the middle of
    /// the water's top (x y z), the channel's width and the current's speed there (blocks a second).
    pub rivers: Vec<([f32; 3], f32, f32)>,
}

/// How far apart `Sense::rivers` gives a river's course points (blocks).
pub const RIVER_STEP: f64 = 4.0;

/// How far round a column `sense` looks (blocks).
pub const SENSE_REACH: i32 = 48;

/// The caves' sense about column x z.
pub fn sense(world: &Arc<World>, x: i32, z: i32) -> Sense {
    let mut s = Sense::default();
    if on("upper") {
        upper::sense(world, x, z, &mut s);
    }
    if on("deep") {
        deep::sense(world, x, z, &mut s);
    }
    s
}
