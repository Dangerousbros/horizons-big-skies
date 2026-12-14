//! The upper (natural) tier of the caves (docs/caves-upper.md): caves shaped by the land over them, from the surface
//! down to the tier line (caves/mod.rs `UPPER_FULL`).
//! - karst under the humid calcite country (`karst.rs`): passages on the bedding, chambers, sinkholes;
//! - lava tubes down the volcanoes' flanks (`tubes.rs`), with skylights;
//! - ice: glacier caves and the cold country's iced caves (`ice.rs`, at decoration: the glaciers are built
//!   then);
//! - sea caves carried on inland (`sea.rs`);
//! - halls under high relief (`halls.rs`);
//! - the water table (`table.rs`): cave lakes level with the nearest river or sea.
//!
//! Every shape is a function of the map alone, worked out a column at a time as spans of blocks (`Span`), so the
//! chunk fill, the preview and the tests agree.

use super::super::{Column, World, ops};
use super::{Cell, Chunk, Kind, Sense, Site};

pub mod blend;
pub mod cavern;
pub mod desert;
pub mod halls;
pub mod ice;
pub mod karst;
pub mod sea;
pub mod springs;
pub mod support;
pub mod table;
pub mod tubes;
use std::sync::Arc;

/// No cave of this tier (but an entrance) comes within this many blocks of the map's ground: terrain.rs's COVER.
pub const COVER: f64 = 12.0;
/// The lowest floor this tier cuts (a little over the tier line: the band under it is the deep tier's to share).
pub const FLOOR_MIN: f64 = super::UPPER_FULL + 2.0;

/// How a span changes the blocks it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Ground (and ore) cut to the material (air, or a fluid); air and fluids left as they are.
    Cut,
    /// Air filled with the material (rubble, a fluid): what a cut left open.
    Fill,
    /// Ground (not ore) lined with the material: a tube's basalt, a funnel's turf.
    Line,
    /// Air walled with the material: around a flooded passage, so its water stays in.
    Seal,
}

/// What a span is made of: a block, or a mix chosen block by block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mat {
    Block(&'static str),
    /// A lava tube's wall: basalt, smooth basalt, blackstone.
    TubeWall,
    /// A lava tube's floor: basalt with magma blocks.
    TubeFloor,
    /// A collapse's rubble: basalt and tuff (a tube's), or the country's stone and gravel (a hall's or a sinkhole's).
    TubeRubble,
    Rubble,
    /// A great ice cavern's sheath: packed ice and blue ice in level bands and broad masses, its rock showing here
    /// and there.
    IceWall,
    /// Its pillars and icicles: packed ice banded with blue ice.
    IcePillar,
    /// Its frozen falls: packed ice and blue ice in long vertical runs down the wall.
    FrozenFall,
    /// A desert cave's walls and roof: sandstone in level bands, smooth and cut, a chiseled block here and there.
    SandWall,
    /// The same under badlands: red sandstone and the terracotta's bands, as the mesas' faces have them.
    RedWall,
    /// An oasis pool's bed: sand, clay and mud.
    PoolBed,
}

impl Mat {
    pub fn block(self, seed: u64, x: i32, y: i32, z: i32) -> &'static str {
        let u = || hash(seed, x, y, z);
        match self {
            Mat::Block(b) => b,
            Mat::TubeWall => match u() {
                v if v < 0.55 => "minecraft:basalt",
                v if v < 0.85 => "minecraft:smooth_basalt",
                _ => "minecraft:blackstone",
            },
            Mat::TubeFloor => match u() {
                v if v < 0.12 => "minecraft:magma_block",
                v if v < 0.2 => "minecraft:blackstone",
                _ => "minecraft:basalt",
            },
            Mat::TubeRubble => match u() {
                v if v < 0.5 => "minecraft:basalt",
                v if v < 0.8 => "minecraft:tuff",
                _ => "minecraft:blackstone",
            },
            Mat::IceWall => {
                let (fx, fy, fz) = (f64::from(x), f64::from(y), f64::from(z));
                let mass = ops::perlin(seed ^ 0x1CE6, fx / 15.0 + fy / 31.0, fz / 15.0 - fy / 27.0);
                if mass < -0.42 {
                    return "minecraft:stone";
                }
                let band = (fy / 2.6 + 2.4 * ops::perlin(seed ^ 0x1CE7, fx / 23.0, fz / 23.0)).sin();
                // (packed ice and blue ice only: plain ice melts by the light of a torch)
                if band > 0.5 { "minecraft:blue_ice" } else { "minecraft:packed_ice" }
            }
            Mat::IcePillar => {
                let band = (f64::from(y) / 3.1 + 1.5 * ops::perlin(seed ^ 0x1CE8, f64::from(x) / 9.0, f64::from(z) / 9.0)).sin();
                if band > 0.55 { "minecraft:blue_ice" } else { "minecraft:packed_ice" }
            }
            Mat::FrozenFall => {
                let run = ops::perlin(seed ^ 0x1CE9, (f64::from(x) + f64::from(z)) / 2.5, f64::from(y) / 18.0);
                if run > 0.25 { "minecraft:blue_ice" } else { "minecraft:packed_ice" }
            }
            Mat::SandWall => {
                let band = (f64::from(y) / 1.7 + 1.8 * ops::perlin(seed ^ 0xDE01, f64::from(x) / 31.0, f64::from(z) / 31.0)).sin();
                match u() {
                    v if v < 0.004 => "minecraft:chiseled_sandstone",
                    _ if band > 0.55 => "minecraft:smooth_sandstone",
                    _ if band < -0.85 => "minecraft:cut_sandstone",
                    _ => "minecraft:sandstone",
                }
            }
            Mat::RedWall => {
                const BANDS: [&str; 8] = [
                    "minecraft:terracotta",
                    "minecraft:orange_terracotta",
                    "minecraft:red_sandstone",
                    "minecraft:yellow_terracotta",
                    "minecraft:brown_terracotta",
                    "minecraft:red_terracotta",
                    "minecraft:white_terracotta",
                    "minecraft:light_gray_terracotta",
                ];
                let warp = 2.5 * ops::perlin(seed ^ 0xDE02, f64::from(x) / 47.0, f64::from(z) / 47.0);
                let i = ((f64::from(y) + warp) / 2.0).floor() as i64;
                BANDS[(unit(seed, i, 0, 0xDE03) * BANDS.len() as f64) as usize]
            }
            Mat::PoolBed => match u() {
                v if v < 0.5 => "minecraft:sand",
                v if v < 0.8 => "minecraft:clay",
                _ => "minecraft:mud",
            },
            Mat::Rubble => match u() {
                v if v < 0.45 => "minecraft:cobblestone",
                v if v < 0.75 => "minecraft:gravel",
                v if v < 0.9 => "minecraft:andesite",
                _ => "minecraft:mossy_cobblestone",
            },
        }
    }
}

/// A run of blocks in one column: y from `lo` up to under `hi`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub lo: i32,
    pub hi: i32,
    pub mode: Mode,
    pub mat: Mat,
    pub kind: Kind,
}

pub const AIR: Mat = Mat::Block("minecraft:air");
pub const WATER: Mat = Mat::Block("minecraft:water");
pub const LAVA: Mat = Mat::Block("minecraft:lava");
pub const STONE: Mat = Mat::Block("minecraft:stone");

impl Span {
    pub fn new(lo: f64, hi: f64, mode: Mode, mat: Mat, kind: Kind) -> Option<Self> {
        let (lo, hi) = (lo.round() as i32, hi.floor() as i32);
        (hi > lo).then_some(Span { lo, hi, mode, mat, kind })
    }
}

/// How far over the map's ground a way in from the sky (a skylight, a sinkhole) is cut (blocks): the engine's
/// surface is interpolated from a 4-block lattice, and on a steep cone stands up to 8 over the map's ground. (A cut
/// takes only solid blocks, so it stops at the sky.)
pub const OVERCUT: f64 = 12.0;

/// A uniform 0..1 from the seed, a block and nothing else.
pub fn hash(seed: u64, x: i32, y: i32, z: i32) -> f64 {
    (ops::mix(&[seed ^ 0xCA7E_5000, x as u64, y as u64, z as u64]) >> 11) as f64 / (1u64 << 53) as f64
}

/// A uniform 0..1 from the seed, a cell and a salt.
pub fn unit(seed: u64, i: i64, j: i64, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0xCA7E_5001, i as u64, j as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// The temperature code (the biome source reads it as a biome, as it does Ranges' own: ecology.rs `code`, terrain.rs
/// `own_biomes`) that selects the sulfur caves: past every palette code, inside the field's range.
pub const SULFUR_CODE: f32 = 7.5;

/// The cave biomes the tier chooses, and their codes.
pub fn cave_biomes() -> impl Iterator<Item = (&'static str, f32)> {
    super::on("upper").then_some(("minecraft:sulfur_caves", SULFUR_CODE)).into_iter()
}

/// The heights an ice cavern holds in column x z (its air and a few blocks of its shell), if one is there: the cells
/// the deep tier's biome pass (caves/biome.rs) makes ranges:ice_caves. Cached a chunk at a time; off when the tier is.
pub fn ice_cavern_band(world: &Arc<World>, x: i32, z: i32, _c: &Column) -> Option<(i32, i32)> {
    if !super::on("upper") || super::super::reading_only() {
        return None;
    }
    cavern::band(world, x, z)
}

/// The cave biome under column x z (`c`), if the tier chooses one: the sulfur caves under a geothermal site's patch
/// (features-geothermal.md's "prefer sites over sulfur caves"), from the tier line up to 20 under the ground. The
/// code, and the y it holds from and to.
pub fn cave_biome(world: &Arc<World>, x: i32, z: i32, c: &Column) -> Option<(f32, i32, i32)> {
    // (not on the pack's reader, World::read_if_built: Big Skies' climate read wants the land's climate, as before the
    // caves, and on a cold thread the sites' choice would cost a tick)
    if !super::on("upper") || super::super::reading_only() {
        return None;
    }
    // under a volcano's cone, no cave biome at all (no lush or dripstone caves in it): plains' code, a biome with
    // vanilla's plain ores and no cave decoration, from the tier line up under the surface's biome
    if volcano_solid(c) > 0.25 {
        let plains = super::super::ecology::code(super::super::ecology::B::Plains as usize);
        return Some((plains, super::UPPER_FULL as i32 - 8, c.ground as i32 - super::super::ecology::SURFACE_DEPTH as i32));
    }
    let seed = world.seed();
    // (a chunk at a time: whether any site's patch could reach it at all)
    thread_local! {
        static NEAR: std::cell::Cell<(u64, i32, i32, bool)> = const { std::cell::Cell::new((0, i32::MIN, 0, false)) };
    }
    let key = (seed, x >> 4, z >> 4);
    let (s0, i0, j0, near) = NEAR.get();
    let near = if (s0, i0, j0) == key {
        near
    } else {
        let near = !super::super::geothermal::sites_near(world, (x & !15) + 8, (z & !15) + 8).is_empty();
        NEAR.set((key.0, key.1, key.2, near));
        near
    };
    if !near {
        return None;
    }
    let (fx, fz) = (f64::from(x), f64::from(z));
    super::super::geothermal::sites_near(world, x, z)
        .iter()
        .any(|s| super::super::geothermal::reach(seed, s, fx, fz) < 1.15)
        .then(|| (SULFUR_CODE, super::UPPER_FULL as i32 - 8, c.ground as i32 - 20))
}

/// How much a column lies in a volcano's cone, for vanilla's caves (terrain.rs `Field::Cover`, `Throat`, `Solid`): 1
/// over the cone, faded out over its foot (0.72 to 0.97 of its reach), 0 off it or with the tier off. Vanilla's big,
/// noodle and entrance caves are shut where it is 1, and its carvers' tunnels filled in the cone's core (`fill`).
pub fn volcano_solid(c: &Column) -> f64 {
    if c.peak != 2 || !super::on("upper") {
        return 0.0;
    }
    1.0 - super::super::smooth(0.72, 0.97, f64::from(c.volcano.t))
}

/// The shapes about one chunk (and the margin they reach in from), worked out once.
pub struct Prep {
    pub tubes: tubes::Near,
    pub sea: sea::Near,
    pub halls: halls::Near,
    pub karst: karst::Near,
    pub caverns: cavern::Near,
    pub desert: desert::Near,
}

impl Prep {
    pub fn new(world: &Arc<World>, x0: i32, z0: i32) -> Self {
        Prep {
            tubes: tubes::near(world, x0, z0),
            sea: sea::near(world, x0, z0),
            halls: halls::near(world, x0, z0),
            karst: karst::near(world, x0, z0),
            caverns: cavern::near(world, x0, z0),
            desert: desert::near(world, x0, z0),
        }
    }

    /// The spans of column x z (`c` its map column), in the order they apply.
    pub fn column(&self, world: &Arc<World>, x: i32, z: i32, c: &Column, out: &mut Vec<Span>) {
        karst::column(world, &self.karst, x, z, c, out);
        halls::column(world, &self.halls, x, z, c, out);
        tubes::column(world, &self.tubes, x, z, c, out);
        sea::column(world, &self.sea, x, z, c, out);
        cavern::column(world, &self.caverns, x, z, c, out);
        desert::column(world, &self.desert, x, z, c, out);
    }
}

thread_local! {
    /// The preview's preps, a chunk each (a section or a slice asks the same chunks column after column).
    static PREPS: std::cell::RefCell<Vec<((u64, i32, i32), Arc<Prep>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn prep_for(world: &Arc<World>, x: i32, z: i32) -> Arc<Prep> {
    let key = (world.seed(), x & !15, z & !15);
    if let Some(p) = PREPS.with_borrow(|v| v.iter().find(|(k, _)| *k == key).map(|(_, p)| p.clone())) {
        return p;
    }
    let p = Arc::new(Prep::new(world, key.1, key.2));
    PREPS.with_borrow_mut(|v| {
        if v.len() >= 64 {
            v.remove(0);
        }
        v.push((key, p.clone()));
    });
    p
}

/// The spans of column x z, for the preview and the tests (the chunk fill works them out a chunk at a time).
pub fn column(world: &Arc<World>, x: i32, z: i32) -> Vec<Span> {
    let c = world.cached_column(x, z);
    let mut out = Vec::new();
    prep_for(world, x, z).column(world, x, z, &c, &mut out);
    out
}

/// Whether column x z is one of the tier's ways in from the sky (a skylight, a sinkhole's throat): its cut air reaches
/// the ground. Ranges' detail leaves these open (detail.rs `plug_shafts` fills vanilla's narrow deep shafts).
pub fn entrance(world: &Arc<World>, x: i32, z: i32) -> bool {
    if !super::on("upper") {
        return false;
    }
    let top = world.cached_column(x, z).ground.ceil() as i32 - 1;
    column(world, x, z).iter().any(|s| s.mode == Mode::Cut && s.hi >= top)
}

/// What the tier makes of the blocks of column x z from y0 up to under y1, in solid ground (the preview: no vanilla
/// caves), and their kinds: as the fill applies the spans (cuts, fills, linings; seals change only air, which solid
/// ground isn't), and the tier's own air under the lake's level water.
pub fn column_blocks(world: &Arc<World>, x: i32, z: i32, y0: i32, y1: i32) -> Vec<Option<(&'static str, Kind)>> {
    let spans = column(world, x, z);
    let mut got: Vec<Option<(&'static str, Kind)>> = vec![None; (y1 - y0).max(0) as usize];
    if spans.is_empty() {
        return got;
    }
    let seed = world.seed();
    for mode in [Mode::Cut, Mode::Fill, Mode::Line] {
        for s in spans.iter().filter(|s| s.mode == mode) {
            for y in s.lo.max(y0)..s.hi.min(y1) {
                let g = &mut got[(y - y0) as usize];
                let open = g.is_some_and(|(b, _)| b == "minecraft:air");
                let here = match mode {
                    Mode::Cut => g.is_none(),
                    Mode::Fill => open,
                    Mode::Line => g.is_none(),
                    Mode::Seal => false,
                };
                if here {
                    *g = Some((s.mat.block(seed, x, y, z), s.kind));
                }
            }
        }
    }
    // the water table, as the fill has it: the run of the tier's own air at the lake's level, if its floor lies within
    // LAKE_DEPTH under it
    if let Some(level) = table::lake_level(world, x, z)
        && level >= y0
        && level < y1
    {
        let open = |g: &Option<(&'static str, Kind)>| g.is_some_and(|(b, k)| b == "minecraft:air" && k != Kind::Tube);
        let at = (level - y0) as usize;
        if open(&got[at]) {
            let mut f = at;
            while f > 0 && open(&got[f - 1]) {
                f -= 1;
            }
            if f > 0 && level - (y0 + f as i32) < table::LAKE_DEPTH && (y0 + f as i32) as f64 >= FLOOR_MIN {
                for g in &mut got[f..=at] {
                    *g = Some(("minecraft:water", Kind::Table));
                }
            }
        }
    }
    got
}

/// What the tier makes of block x y z in solid ground (the preview: no vanilla caves), and its kind.
pub fn block(world: &Arc<World>, x: i32, y: i32, z: i32) -> Option<(&'static str, Kind)> {
    column_blocks(world, x, z, y, y + 1)[0]
}

/// The tier's blocks in a chunk as it is generated.
pub fn fill(world: &Arc<World>, chunk: &mut Chunk) {
    let seed = world.seed();
    let prep = Prep::new(world, chunk.x0, chunk.z0);
    solidify_cones(world, chunk);
    let mut columns: Vec<(i32, i32, Vec<Span>)> = Vec::new();
    // which columns hold a tube (the water table keeps out of them: no water by a tube's lava)
    let mut tube = [false; 256];
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (chunk.x0 + dx, chunk.z0 + dz);
            let c = world.cached_column(x, z);
            let mut spans = Vec::new();
            prep.column(world, x, z, &c, &mut spans);
            if spans.is_empty() {
                continue;
            }
            tube[(dz * 16 + dx) as usize] = spans.iter().any(|s| s.kind == Kind::Tube);
            columns.push((x, z, spans));
        }
    }
    // every cut first, against the chunk's own water (so a cut never opens beside the aquifers' water or lava, and
    // the tier's own water, set after, doesn't stop its cuts); then the fills, linings and seals
    for (x, z, spans) in &columns {
        apply(seed, chunk, *x, *z, spans, &[Mode::Cut]);
    }
    // the joins with vanilla's caves rounded (blend.rs)
    let cuts: Vec<(i32, i32, i32, i32)> = columns
        .iter()
        .filter_map(|(x, z, spans)| {
            let c: Vec<&Span> = spans.iter().filter(|s| s.mode == Mode::Cut).collect();
            (!c.is_empty()).then(|| (*x, *z, c.iter().map(|s| s.lo).min().unwrap(), c.iter().map(|s| s.hi).max().unwrap()))
        })
        .collect();
    // (not by a column the tier fills with water or lava, or seals: its fluid comes after)
    let wet: std::collections::HashSet<(i32, i32)> = columns
        .iter()
        .filter(|(_, _, spans)| spans.iter().any(|s| s.mode == Mode::Seal || (s.mode == Mode::Fill && (s.mat == WATER || s.mat == LAVA))))
        .map(|(x, z, _)| (*x, *z))
        .collect();
    blend::round(chunk, &cuts, &wet, |x, z| world.cached_column(x, z).ground as i32);
    for (x, z, spans) in &columns {
        apply(seed, chunk, *x, *z, spans, &[Mode::Fill, Mode::Line, Mode::Seal]);
    }
    table::fill(world, chunk, &tube);
}

/// Vanilla's carver tunnels in a volcano's core (its noise caves are shut there by the density): filled with the
/// country rock from its surface's top 4 down to y 1, so the cone is solid but for the tier's tubes, cut after.
fn solidify_cones(world: &Arc<World>, chunk: &mut Chunk) {
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (chunk.x0 + dx, chunk.z0 + dz);
            let c = world.cached_column(x, z);
            // (not under the sea or a stream: their water is the surface there)
            if volcano_solid(&c) < 0.97 || c.volcano.crater || c.water > super::super::DRY || c.ground < 66.0 {
                continue;
            }
            // the engine's own surface: the first block down that isn't open
            let mut top = c.ground.ceil() as i32 + OVERCUT as i32;
            while top > 1 && matches!((chunk.look)([x, top, z]), Cell::Air | Cell::Other) {
                top -= 1;
            }
            for y in 1..top - 4 {
                let p = [x, y, z];
                if matches!((chunk.look)(p), Cell::Air | Cell::Water | Cell::Lava) && !chunk.in_structure(p) {
                    (chunk.set)(p, if y < 4 { "minecraft:deepslate" } else { "minecraft:stone" });
                }
            }
        }
    }
}

/// Applies a column's spans of the given modes, in that order. A cut leaves a block whose side (in the chunk) or top
/// touches water or lava: it would open the fluid to the air.
pub fn apply(seed: u64, chunk: &mut Chunk, x: i32, z: i32, spans: &[Span], modes: &[Mode]) {
    let inside = |cx: i32, cz: i32| cx >= chunk.x0 && cx < chunk.x0 + 16 && cz >= chunk.z0 && cz < chunk.z0 + 16;
    for &mode in modes {
        for s in spans.iter().filter(|s| s.mode == mode) {
            for y in s.lo.max(chunk.min_y + 1)..s.hi.min(chunk.max_y) {
                let p = [x, y, z];
                let cell = (chunk.look)(p);
                let change = match mode {
                    Mode::Cut => {
                        // (and the surface's snow and ice over a sinkhole's throat or a skylight on a snowy peak: the
                        // glaciers come later, at decoration)
                        (matches!(cell, Cell::Solid | Cell::Ore) || (cell == Cell::Ice && matches!(s.kind, Kind::Karst | Kind::Tube)))
                            && ![[x + 1, y, z], [x - 1, y, z], [x, y, z + 1], [x, y, z - 1], [x, y + 1, z]]
                                .iter()
                                .any(|&q| inside(q[0], q[2]) && matches!((chunk.look)(q), Cell::Water | Cell::Lava))
                    }
                    Mode::Fill | Mode::Seal => cell == Cell::Air,
                    Mode::Line => cell == Cell::Solid,
                };
                if change && !chunk.in_structure(p) {
                    (chunk.set)(p, s.mat.block(seed, x, y, z));
                }
            }
        }
    }
}

/// The tier's decoration in the chunk at x0 z0: the glacier caves and the cold country's ice (the glaciers are built
/// at the local step, before this), the karst's dripstone and flowstone, and the palettes' fade into vanilla's caves.
pub fn decorate(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    look: &mut dyn FnMut([i32; 3]) -> Cell,
    plan: &mut Vec<([i32; 3], &'static str)>,
) {
    springs::decorate(world, x0, z0, look, plan);
    ice::decorate(world, x0, z0, look, plan);
    karst::decorate(world, x0, z0, look, plan);
    cavern::decorate(world, x0, z0, look, plan);
    desert::decorate(world, x0, z0, look, plan);
    blend::decorate(world, x0, z0, look, plan);
    support::decorate(world, x0, z0, look, plan);
}

/// The tier's cave volumes within r blocks of x z.
pub fn sites_near(world: &Arc<World>, x: i32, z: i32, r: i32) -> Vec<Site> {
    let mut out = Vec::new();
    tubes::sites_near(world, x, z, r, &mut out);
    halls::sites_near(world, x, z, r, &mut out);
    karst::sites_near(world, x, z, r, &mut out);
    sea::sites_near(world, x, z, r, &mut out);
    cavern::sites_near(world, x, z, r, &mut out);
    desert::sites_near(world, x, z, r, &mut out);
    out
}

/// The tier's lakes, falls and openings about column x z.
pub fn sense(world: &Arc<World>, x: i32, z: i32, sense: &mut Sense) {
    let r = super::SENSE_REACH;
    tubes::sense(world, x, z, r, sense);
    karst::sense(world, x, z, r, sense);
    sea::sense(world, x, z, r, sense);
    springs::sense(world, x, z, r, sense);
    cavern::sense(world, x, z, r, sense);
    desert::sense(world, x, z, r, sense);
}
