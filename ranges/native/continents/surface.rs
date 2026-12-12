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
//!   is made of: 3 gravel, 4 sand, 5 clay, 6 mud, 7 bare rock (the beds' own), 8 dirt, 9 coarse dirt; and on dry
//!   land (`land_cover`), from the lie of the land: scree (gravel, cobblestone, mossy cobblestone: 3, 12, 13) at a
//!   wall's foot and on steep ground, bare rock (7) where it is exposed, and patches of moss (1), podzol (10), rooted
//!   dirt (11), coarse dirt (9), mud (6), clay (5), sand (4) and gravel (3) by wetness, slope, shade and the water;
//!   else nothing (the biome's own ground: grass, sand, snow...).
//!
//! The fields read the world whose generator was built last (`set_current`): a game has one world open at a time.
use super::{DRY, World, ops};
use std::{
    cell::{Cell, RefCell},
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, Ordering},
    },
};

/// The fields, as the surface rule names them (`ranges:continents/<name>`), in the order of their ids.
pub const FIELDS: [&str; 4] = ["slope", "strata", "snow", "cover"];
/// A field's noise is defined with octave `FIELD_OCTAVE + id` and amplitude `MARK`: no vanilla noise is near either,
/// so the hook knows it by its first layer.
pub const FIELD_OCTAVE: i32 = -32;
pub const MARK: f64 = 500_000.0;
/// A first layer louder than this is one of Ranges' fields (MARK times the noise's normalisation, about 0.87).
pub const MARK_FLOOR: f32 = 100_000.0;

/// The rocks the strata are made of, by index (the surface rule's blocks; `strata` gives an index). The last three
/// are the ores of the small seams exposed in faces (`seam`).
pub const ROCKS: [&str; 20] = [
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
    "minecraft:basalt",
    "minecraft:coal_ore",
    "minecraft:iron_ore",
    "minecraft:copper_ore",
];
const BASALT: u8 = 16;
const COAL: u8 = 17;
const IRON: u8 = 18;
const COPPER: u8 = 19;
/// The beds' kinds: the common rock, its partner, a thin pale bed, a dark bed, a light bed, a second accent.
const KINDS: usize = 6;
/// Each climate's rock for each kind of bed (indices into ROCKS).
const TEMPERATE: [u8; KINDS] = [0, 1, 3, 2, 4, 1];
const COLD: [u8; KINDS] = [0, 1, 3, 6, 4, 2];
const HUMID_WARM: [u8; KINDS] = [0, 5, 3, 2, 4, 1];
/// Each of those has a second suite, by region (some km across), so one range's walls are not banded like the
/// next's: a granite and diorite country, a dark volcanic one (deepslate, basalt, tuff), a red granite and andesite one.
const TEMPERATE_B: [u8; KINDS] = [0, 4, 3, 5, 4, 1];
const COLD_B: [u8; KINDS] = [6, 0, 3, BASALT, 2, BASALT];
const HUMID_WARM_B: [u8; KINDS] = [1, 5, 3, 6, 5, 0];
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
    EPOCH.fetch_add(1, Ordering::Relaxed);
}

/// The field with this id at a block (2D fields ignore y); what each reads with no Continents world: nothing steep,
/// no rock, no snow.
pub fn field(id: i32, x: f64, y: f64, z: f64) -> f32 {
    ops::prof::time(1 + (id.clamp(0, 3) as usize), || field_inner(id, x, y, z))
}

fn field_inner(id: i32, x: f64, y: f64, z: f64) -> f32 {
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
            // the bed of a stream: the water fills after the trees are placed, so the bed is gravel, sand, clay, mud,
            // rock, dirt or coarse dirt, where no sapling survives
            _ if submerged(&c.world, bx, bz) || bar_or_wash(&c.world, bx, bz) => bed(&c.world, bx, bz),
            _ if !ground_on() => -1.0,
            _ => land_memo(bx, bz, || land_cover(&c.world, bx, bz)) as f32,
        },
        1 => memo(&STRATA, (bx, y.floor() as i32, bz), || strata(&c, bx, y, bz)) as f32,
        2 => snow(&c.world, bx, y, bz) as f32,
        _ => -1.0,
    }
}

type Memo = Cell<((i32, i32, i32), u64, f32)>;

thread_local! {
    /// The last block each field was asked at, and its answer: the surface rule asks a field once for each of its
    /// conditions (one per rock, one per cover), at the same block.
    static WOODED: Memo = const { Cell::new(((0, i32::MIN, 0), 0, 0.0)) };
    static STRATA: Memo = const { Cell::new(((0, i32::MIN, 0), 0, 0.0)) };
}

/// Whether the dry land's cover and the seams are on: `RANGES_GROUND=off` turns them off for the whole game, to
/// measure what they cost (docs/palette-ground.md).
pub fn ground_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("RANGES_GROUND").map_or(true, |v| v.trim() != "off"))
}

/// Bumped with each `set_current`, so a memo of another world's is not read.
static EPOCH: AtomicU64 = AtomicU64::new(1);

fn memo(cell: &'static std::thread::LocalKey<Memo>, at: (i32, i32, i32), f: impl FnOnce() -> f64) -> f64 {
    let epoch = EPOCH.load(Ordering::Relaxed);
    cell.with(|m| {
        let (k, e, v) = m.get();
        if k == at && e == epoch {
            return f64::from(v);
        }
        let v = f();
        m.set((at, epoch, v as f32));
        v
    })
}

/// The land's cover by column, kept for the last thousand or so columns: the surface rule asks it once for each
/// cover's condition, and not always at the same column twice running (a one-entry memo missed six times in seven).
fn land_memo(x: i32, z: i32, f: impl FnOnce() -> f64) -> f64 {
    const SLOTS: usize = 1024;
    thread_local! {
        static LANDS: RefCell<Vec<(u64, i32, i32, f32)>> = const { RefCell::new(Vec::new()) };
    }
    let epoch = EPOCH.load(Ordering::Relaxed);
    let slot = (((x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77)) >> 22) as usize % SLOTS;
    if let Some(v) = LANDS.with_borrow(|t| t.get(slot).filter(|e| e.0 == epoch && e.1 == x && e.2 == z).map(|e| e.3)) {
        return f64::from(v);
    }
    let v = f();
    LANDS.with_borrow_mut(|t| {
        if t.is_empty() {
            t.resize(SLOTS, (0, 0, i32::MIN, 0.0));
        }
        t[slot] = (epoch, x, z, v as f32);
    });
    v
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

/// A stream's channel, cut into the ground as the chunk is made: its bed laid under where the water will be.
fn bar_or_wash(world: &Arc<World>, x: i32, z: i32) -> bool {
    let c = world.cached_column(x, z);
    c.bed != 0 && c.water != DRY
}

/// What the bed is made of at a stream's column (with none given, gravel).
fn bed(world: &Arc<World>, x: i32, z: i32) -> f32 {
    match world.cached_column(x, z).bed {
        0 => super::GRAVEL as f32,
        b => b as f32,
    }
}

/// The ground's height at a column.
fn ground(world: &Arc<World>, x: i32, z: i32) -> f64 {
    world.cached_column(x, z).ground as f64
}

/// Rise over run of the ground at a column, over 3 blocks either way.
pub fn slope(world: &Arc<World>, x: i32, z: i32) -> f64 {
    const D: i32 = 3;
    let gx = ground(world, x + D, z) - ground(world, x - D, z);
    let gz = ground(world, x, z + D) - ground(world, x, z - D);
    let s = gx.hypot(gz) / (2 * D) as f64;
    // (a tropical island is sand and soil, never a bare face: its rim's step into the water had shown the hot
    // country's terracotta beds as red strips)
    if world.cached_column(x, z).isle { s.min(0.6) } else { s }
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
    // and are ragged at a face: a wall's beds step and sag over tens of blocks and a few (after playtest 37, a canyon
    // wall's bands had run dead level, its faces in plain vertical stripes)
    let warp = warp
        + 6.0 * ops::perlin(s ^ 0x57AB, fx / 45.0, fz / 45.0)
        + 2.2 * ops::perlin(s ^ 0x57AC, fx / 9.0, fz / 9.0)
        + 0.9 * ops::perlin(s ^ 0x57AE, fx / 3.0, fz / 3.0);
    let block_y = y;
    let y = (y + warp).floor() as i32 - BED_LOW;
    let at = |y: i32| c.beds[y.clamp(0, BED_SPAN as i32 - 1) as usize] as usize;
    // lenses: a bed pinches out here and there, the one over it taking its place
    let lens = ops::perlin(s ^ 0x57AD, fx / 30.0 + block_y / 9.0, fz / 30.0 - block_y / 11.0);
    let kind = if lens > 0.3 { at(y + 3) } else if lens < -0.45 { at(y - 2) } else { at(y) };
    let col = c.world.cached_column(x, z);
    // the climate's edges interlock rather than run straight; high ground is colder (its rock grey and dark
    // whatever the lowland's climate below it)
    let t = col.temperature as f64 + 0.08 * ops::fbm(s ^ 0x57A9, fx, fz, 300.0, 2) - alpine_cooling(col.ground as f64);
    let h = col.humidity as f64;
    let region = ops::fbm(s ^ 0x57AA, fx, fz, 2500.0, 2) > 0.1;
    let (palette, soft) = if t > 0.5 && h < 0.1 {
        (&HOT, true)
    } else if t > 0.2 && h < -0.1 {
        (&DRY_WARM, true)
    } else if t < -0.35 {
        (if region { &COLD_B } else { &COLD }, false)
    } else if t > 0.2 {
        (if region { &HUMID_WARM_B } else { &HUMID_WARM }, false)
    } else {
        (if region { &TEMPERATE_B } else { &TEMPERATE }, false)
    };
    // a small seam of ore in a dark bed, where a face exposes it (not in the desert's and badlands' soft rock)
    if kind == 3 && !soft && ground_on() {
        if let Some(ore) = seam(c, x, block_y, z, t) {
            return f64::from(ore);
        }
    }
    f64::from(palette[kind])
}

/// Seams: lenses of ore a few blocks long in a dark bed, this share of it, only in a face (a steep column, the block
/// open to the air beside it). Coal in the cold and temperate country, iron here and there, copper in the warm.
pub const SEAM_SHARE: f64 = 0.3;

fn seam(c: &Current, x: i32, y: f64, z: i32, t: f64) -> Option<u8> {
    let s = c.world.seed;
    // lenses: cells 3 blocks along, a block high
    let h = ops::mix(&[s ^ 0x5EA3, x.div_euclid(3) as u64, y.floor() as i64 as u64, z.div_euclid(3) as u64]);
    let u = (h >> 11) as f64 / (1u64 << 53) as f64;
    if u >= SEAM_SHARE || slope(&c.world, x, z) < STEEP {
        return None;
    }
    if ![(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| ground(&c.world, x + dx, z + dz) < y) {
        return None;
    }
    Some(match (t > 0.2, (h >> 3) % 8) {
        (false, 0..=4) => COAL,
        (false, _) => IRON,
        (true, 0..=3) => COPPER,
        (true, 4 | 5) => IRON,
        (true, _) => COAL,
    })
}

/// Podzol, rooted dirt, cobblestone and mossy cobblestone: cover codes past the beds'.
pub const PODZOL: f64 = 10.0;
pub const ROOTED_DIRT: f64 = 11.0;
pub const COBBLESTONE: f64 = 12.0;
pub const MOSSY_COBBLESTONE: f64 = 13.0;
/// Stage 4's breaks in the snowfields and deserts: packed ice, red sand, sandstone, terracotta and plain stone (a
/// snowfield's outcrop, as one rock, not the strata's beds).
pub const PACKED_ICE: f64 = 14.0;
pub const RED_SAND: f64 = 15.0;
pub const SANDSTONE: f64 = 16.0;
pub const TERRACOTTA: f64 = 17.0;
pub const OUTCROP: f64 = 18.0;
/// How exposed snowfield ground must be (its convexity, patch and the wind's side) to be blown bare (stage 6).
const SCOUR: f64 = 0.55;
/// Stage 5's landforms (continents::landform): a hot pool's bed, a basalt crag's top, a glacier tongue's blue ice.
pub const MAGMA: f64 = 19.0;
pub const BASALT_TOP: f64 = 20.0;
pub const BLUE_ICE: f64 = 21.0;
/// A landform's rock all down its sides (strata rock; basalt).
pub const FORM_ROCK: f64 = 22.0;
pub const FORM_BASALT: f64 = 23.0;
/// A volcano's rock all down its sides (peaks.rs): ash-grey tuff and andesite on its cone, blackstone in its crater.
pub const TUFF: f64 = 24.0;
pub const BLACKSTONE: f64 = 25.0;
pub const ANDESITE: f64 = 26.0;
const MOSS: f64 = 1.0;
const ROCK: f64 = 7.0;

/// Whether a cover code is stony ground no tree roots in (gravel, bare rock, scree): stage 3's trees keep off it,
/// but for shrubs and the treeline's krummholz (continents::ecology `tree_chance`).
pub fn stony(code: f64) -> bool {
    code == 3.0
        || code == ROCK
        || code == COBBLESTONE
        || code == MOSSY_COBBLESTONE
        || code == PACKED_ICE
        || code == SANDSTONE
        || code == TERRACOTTA
        || code == OUTCROP
        || code == BASALT_TOP
        || code == BLUE_ICE
        || code == FORM_ROCK
        || code == FORM_BASALT
}

/// How far from the sea's water (blocks, sideways or diagonally) the shore's strip reaches: no soil in it.
pub const SEA_STRIP: i32 = 3;
/// How far in (blocks) a rocky shore's bare rock shelf reaches from the sea's water.
pub const SHELF: i32 = 9;

/// Whether the sea's water lies within SEA_STRIP blocks of the column: a column under the sea's level on the sea's
/// side of the map (not a stream's or a lake's water).
pub fn touches_sea(world: &Arc<World>, x: i32, z: i32) -> bool {
    sea_within(world, x, z, SEA_STRIP)
}

/// Whether the sea's water lies within `r` blocks of the column, sideways or diagonally.
pub fn sea_within(world: &Arc<World>, x: i32, z: i32, r: i32) -> bool {
    let sea = |dx: i32, dz: i32| {
        let c = world.cached_column(x + dx, z + dz);
        c.ground < 62.0 && c.water <= DRY && c.to_sea <= 0.0
    };
    // (nearest ring first: most shore columns find the sea a block or two off)
    (1..=r).any(|k| {
        (-k..=k).any(|d| sea(d, -k) || sea(d, k) || (d != -k && d != k && (sea(-k, d) || sea(k, d))))
    })
}

/// The shore strip's cover at a column by the sea: the shore kind's (sand, shingle, rock, boulders), red sand on an
/// arid coast, shingle in the cold, mud on a mangrove's.
fn sea_strip(world: &Arc<World>, x: i32, z: i32, c: &super::Column, s: f64) -> f64 {
    use super::ecology;
    let (px, pz) = world.map_point(x, z);
    let class = ecology::class(c);
    let k = ops::perlin(world.seed ^ 0xC0A1, f64::from(x) / 14.0, f64::from(z) / 14.0);
    if ecology::surface(world, x, z, c) == Some(ecology::B::MangroveSwamp as usize) {
        return f64::from(super::MUD);
    }
    if c.isle {
        return f64::from(super::SAND);
    }
    // (a steepish bank: bare rock and its scree, the face and foot of a bluff)
    if s > 0.7 {
        return if k > 0.2 { ROCK } else { f64::from(super::GRAVEL) };
    }
    if ecology::arid(c) {
        return if s > 0.35 { TERRACOTTA } else { RED_SAND };
    }
    if class == 0 || ecology::spruce_shore(world, x, z, c) {
        return f64::from(super::GRAVEL);
    }
    // (an exposed stony shore: bare rock, its shingle between)
    if ecology::surface(world, x, z, c) == Some(ecology::B::StonyShore as usize) {
        return if k > -0.4 { ROCK } else { f64::from(super::GRAVEL) };
    }
    match super::shore_kind(world.seed, px, pz, c.temperature) {
        super::Shore::Boulders => if k > 0.25 { COBBLESTONE } else { f64::from(super::GRAVEL) },
        super::Shore::Shingle => f64::from(super::GRAVEL),
        // (a rocky shore's shelf mostly bare rock, a little shingle: its rock pools stand in it, shores.rs)
        super::Shore::Rocky => if k > -0.6 { ROCK } else { f64::from(super::GRAVEL) },
        super::Shore::Sand | super::Shore::Cove => if class <= 1 && k > 0.4 { f64::from(super::GRAVEL) } else { f64::from(super::SAND) },
    }
}

/// A volcano's cover: magma under its crater's lava, blackstone in the crater, basalt and blackstone about the rim,
/// and down the cone ash-grey tuff with andesite and gravel in streaks down it.
fn volcano_cover(seed: u64, x: i32, z: i32, c: &super::Column) -> f64 {
    let v = c.volcano;
    if v.lava.is_some() {
        return MAGMA;
    }
    let (fx, fz) = (f64::from(x), f64::from(z));
    let patch = ops::perlin(seed ^ 0xA5A1, fx / 9.0, fz / 9.0);
    if v.crater {
        return if patch > 0.35 { FORM_BASALT } else { BLACKSTONE };
    }
    if v.t < 0.2 {
        return if patch > -0.1 { FORM_BASALT } else { BLACKSTONE };
    }
    // (streaks running down the cone: the noise stretched along the way down)
    let streak = ops::perlin(seed ^ 0xA5A2, fx / 7.0, fz / 7.0) + 0.6 * patch;
    if streak > 0.55 {
        f64::from(super::GRAVEL)
    } else if streak < -0.45 {
        ANDESITE
    } else {
        TUFF
    }
}

/// What covers dry land at a column (a cover code), or -1 for the biome's own ground. Steep ground is left to the
/// rock rule, and frozen and arid country mostly to its biomes (snow; sand and terracotta).
pub fn land_cover(world: &Arc<World>, x: i32, z: i32) -> f64 {
    ops::prof::time(7, || land_cover_inner(world, x, z))
}

fn land_cover_inner(world: &Arc<World>, x: i32, z: i32) -> f64 {
    use super::ecology;
    let c = world.cached_column(x, z);
    // (a block flush with the sea's water, ground 62 to 63, is dry land: the shore's, the coasts pass)
    if c.water > DRY {
        return -1.0;
    }
    // a volcano's cone (peaks.rs), steep or not
    if c.peak == 2 && c.volcano.t < 0.8 {
        return volcano_cover(world.seed, x, z, &c);
    }
    // a tropical island: sand on its shallows and rim (the lagoon's floor too, where vanilla's ocean would lay
    // gravel), the biome's own ground inside; none of the mainland coast's shore kinds (a rocky shore's bare rock, in
    // the hot country terracotta, had lain in red strips along its sand)
    if c.isle {
        return if c.to_sea < 9.0 || touches_sea(world, x, z) { f64::from(super::SAND) } else { -1.0 };
    }
    if c.ground < ecology::SEA - 1.0 {
        // a warm sea's shallows, a few blocks deep: sand (the turquoise water over it; stone and dirt had shown
        // through in patches, in an atoll's lagoon where the map's own floor stood as high as the island's)
        if c.ground >= ecology::SEA - 5.0 && c.to_sea <= 0.0 && ecology::class(&c) >= 3 {
            return f64::from(super::SAND);
        }
        return -1.0;
    }
    let g = c.ground as f64;
    // a landform's own cover: a tor's rock (on its steep sides too), a basalt crag, an ice tongue, a salt marsh, a
    // spring's wet ground
    let (px, pz) = world.map_point(x, z);
    // (none on a tropical island: a tor's or butte's rock had stood as red lumps of the hot country's terracotta)
    let form = if c.isle { None } else { super::landform::cover(world, px, pz, g) };
    if let Some(code) = form.filter(|&c| c == FORM_ROCK || c == FORM_BASALT) {
        return code;
    }
    let s = slope(world, x, z);
    if s >= STEEP {
        return -1.0;
    }
    if let Some(code) = form {
        return code;
    }
    // the sea's shore strip: no soil within SEA_STRIP blocks of the sea's water, sideways or diagonally (after playtest
    // 37: "stop dirt and grass generating directly next to the ocean water blocks"); a mangrove's mud stays, and a
    // cliff's face is the rock rule's (steep, above)
    if c.to_sea < 40.0 && c.ground < 90.0 && touches_sea(world, x, z) {
        return sea_strip(world, x, z, &c, s);
    }
    // a rocky shore's wave-cut shelf: bare rock (a little shingle) a few blocks further in, low and level, where its
    // rock pools lie (shores.rs)
    if c.to_sea < 14.0 && c.ground < 65.0 && s < 0.6 && ecology::class(&c) >= 1 && !ecology::arid(&c) {
        let (px, pz) = world.map_point(x, z);
        let rocky = super::shore_kind(world.seed, px, pz, c.temperature) == super::Shore::Rocky
            || ecology::surface(world, x, z, &c) == Some(ecology::B::StonyShore as usize);
        if rocky && sea_within(world, x, z, SHELF) {
            let k = ops::perlin(world.seed ^ 0xC0A1, f64::from(x) / 14.0, f64::from(z) / 14.0);
            return if k > -0.4 { ROCK } else { f64::from(super::GRAVEL) };
        }
    }
    let seed = world.seed;
    let (fx, fz) = (x as f64, z as f64);
    // patches: ragged blobs a dozen blocks across; and a slower field that tips each place one way or the other
    let patch = ops::perlin(seed ^ 0xC0A1, fx / 14.0, fz / 14.0) + 0.45 * ops::perlin(seed ^ 0xC0A2, fx / 5.0, fz / 5.0);
    let region = ops::perlin(seed ^ 0xC0A3, fx / 70.0, fz / 70.0);
    let class = ecology::class(&c);
    let wet = c.humidity as f64;
    let (sin, cos) = (c.aspect.sin() as f64, c.aspect.cos() as f64);
    // a wall above: the ground 5 blocks off stands well over this
    let around: [f64; 4] = [(5, 0), (-5, 0), (0, 5), (0, -5)].map(|(dx, dz)| ground(world, x + dx, z + dz));
    let high = around.iter().copied().fold(g, f64::max) - g;
    // how far the ground stands over (convex: a ridge, a knoll) or under (a hollow) the ground about it
    let convex = g - around.iter().sum::<f64>() / 4.0;
    // scree at a wall's foot and on ground nearly steep enough to be bare
    if (high > 6.0 || s > 0.7) && patch > -0.45 {
        return if class >= 2 && wet > 0.1 && patch > 0.45 {
            MOSSY_COBBLESTONE
        } else if patch > 0.2 {
            COBBLESTONE
        } else {
            f64::from(super::GRAVEL)
        };
    }
    // bare rock where the ground is exposed: high and steepish, or a slope facing the wind off the sea
    let exposed = (c.tier > 95.0 && s > 0.4) || (c.to_sea < 220.0 && s > 0.45 && cos < -0.5);
    if exposed && patch > -0.35 {
        return ROCK;
    }
    if class == 0 || g > snow_line(c.temperature as f64) {
        return snowfield(world, x, z, &c, s, patch, region, convex);
    }
    // mid slopes: bare rock and gravel among the turf
    if s > 0.38 && patch > 0.42 {
        return ROCK;
    }
    if s > 0.3 && patch < -0.62 {
        return f64::from(super::GRAVEL);
    }
    if g - 63.0 < 5.0 && c.to_sea < 11.0 {
        // the shore, by its kind (after playtest 5: every beach had been sand with a little shingle)
        let k = patch + 0.4 * region;
        let gravel = f64::from(super::GRAVEL);
        // a cold shore with the spruce down to it: shingle at the waterline only, the wood's ground behind
        if ecology::spruce_shore(world, x, z, &c) {
            return if g < 64.0 && k > -0.5 { gravel } else { -1.0 };
        }
        // (fewer patches of shingle on a warm sea's sand)
        let warm = if class >= 3 { 0.5 } else { 0.3 };
        return match super::shore_kind(seed, px, pz, c.temperature) {
            // a cove between cliffs: a pocket of sand
            super::Shore::Cove => if k > 0.7 { gravel } else { -1.0 },
            // boulders: cobbles, mossy where it's wet, bare rock and shingle between
            super::Shore::Boulders => {
                if k > 0.25 {
                    if wet > 0.0 && k > 0.6 { MOSSY_COBBLESTONE } else { COBBLESTONE }
                } else if k < -0.35 {
                    ROCK
                } else {
                    gravel
                }
            }
            super::Shore::Shingle => if k > -0.45 { gravel } else { -1.0 },
            // a low rocky shore: the bare rock running into the sea, shingle in its hollows
            super::Shore::Rocky => if convex > -0.3 && k > -0.5 { ROCK } else { gravel },
            super::Shore::Sand => if k > 0.35 + warm { gravel } else { -1.0 },
        };
    }
    if ecology::arid(&c) {
        return desert(seed, x, z, &c, s, patch, region);
    }
    // a stream's mouth: mud and clay where it meets the sea
    if c.to_sea < 45.0 && c.to_water < 10.0 && c.to_water < c.to_sea - 1.0 {
        let k = patch + 0.4 * region;
        if k > 0.15 {
            return f64::from(super::MUD);
        }
        if k < -0.45 {
            return f64::from(super::CLAY);
        }
    }
    // a stream's banks: gravel bars, sand, mud in the warm wet country, clay, moss
    if c.to_water < c.to_sea - 1.0 && c.to_water <= 3.0 {
        let k = patch + 0.5 * region;
        return if k > 0.5 {
            f64::from(super::GRAVEL)
        } else if k > 0.2 {
            if class >= 3 && wet > 0.0 { f64::from(super::MUD) } else { f64::from(super::SAND) }
        } else if k < -0.55 {
            f64::from(super::CLAY)
        } else if k < -0.3 && wet > 0.0 {
            MOSS
        } else {
            -1.0
        };
    }
    // wet flats near water: mud in the warm, moss and clay in the temperate and cold
    if wet > 0.05 && c.slope < 0.1 && c.to_water < 60.0 {
        if class >= 3 && patch > -0.1 {
            return f64::from(super::MUD);
        }
        if class == 2 && patch < -0.35 && c.to_water < 25.0 {
            return f64::from(super::MUD);
        }
        if patch > 0.15 {
            return MOSS;
        }
        if patch < -0.6 {
            return f64::from(super::CLAY);
        }
    }
    // shaded slopes: moss, podzol, rooted dirt under the trees
    if c.slope > 0.05 && sin < -0.4 && wet > -0.15 {
        if patch > 0.25 {
            return MOSS;
        }
        if patch < -0.35 {
            return if class <= 1 { PODZOL } else { ROOTED_DIRT };
        }
    }
    // dry, sunny or steepish ground: coarse dirt, gravel
    if (wet < -0.1 || (sin > 0.4 && c.slope > 0.08)) && s > 0.15 {
        if patch > 0.1 {
            return f64::from(super::COARSE_DIRT);
        }
        if patch < -0.5 {
            return f64::from(super::GRAVEL);
        }
    }
    // and everywhere a little: the cold's podzol and coarse dirt, elsewhere coarse and rooted dirt
    let k = patch + 0.35 * region;
    match class {
        1 if k > 0.45 => PODZOL,
        1 if k < -0.5 => f64::from(super::COARSE_DIRT),
        _ if k > 0.6 => f64::from(super::COARSE_DIRT),
        _ if k < -0.65 => ROOTED_DIRT,
        _ => -1.0,
    }
}

/// A snowfield's ground (frozen country, or above the snow line): mostly snow, broken by rock outcrops on the
/// steepish and on knolls, wind-scoured patches of gravel and bare rock where the snow lies only in drift lines (long
/// stripes across the wind), and packed ice in the flat hollows.
#[allow(clippy::too_many_arguments)]
fn snowfield(world: &Arc<World>, x: i32, z: i32, c: &super::Column, s: f64, patch: f64, region: f64, convex: f64) -> f64 {
    let seed = world.seed;
    let (fx, fz) = (x as f64, z as f64);
    let g = c.ground as f64;
    // stage 6: the snow kept in the hollows and on the lee slopes; the ridges, knolls and windward slopes blown bare
    // (gravel, stone, frozen ground), and the rock's bands showing through on steep ground
    let lee = (c.aspect as f64).cos() > 0.35 && c.slope > 0.1;
    let hollow = convex < -0.7;
    if s > 0.45 && !hollow {
        let band = ((g + 3.0 * ops::perlin(seed ^ 0xC0B5, fx / 24.0, fz / 24.0)) / 5.0).rem_euclid(2.0);
        if band < 1.1 {
            return ROCK;
        }
    }
    let windward = (c.aspect as f64).cos() < -0.3 && c.slope > 0.08;
    let blown = convex + 0.8 * patch + if windward { 0.7 } else { 0.0 } - if lee { 0.8 } else { 0.0 };
    if !hollow && blown > SCOUR {
        // (the snow still in a few drift lines across it)
        let line = (fx * 0.6 - fz * 0.8 + 5.0 * ops::perlin(seed ^ 0xC0B6, fx / 18.0, fz / 18.0)) / 4.0;
        if line.sin() > 0.75 {
            return -1.0;
        }
        let k = patch + 0.5 * region;
        return if k > 0.35 {
            OUTCROP
        } else if k > -0.1 {
            f64::from(super::GRAVEL)
        } else if k > -0.45 {
            f64::from(super::COARSE_DIRT)
        } else {
            PACKED_ICE
        };
    }
    // (not `wooded`: the stand reads the cover, so it can't be asked here)
    // outcrops: steepish ground and knolls
    let knoll = ops::perlin(seed ^ 0xC0B1, fx / 9.0, fz / 9.0);
    if (s > 0.3 && patch > 0.15) || knoll > 0.55 {
        return OUTCROP;
    }
    // wind-scoured ground, the snow in drift lines across it
    let scoured = region + 0.35 * ops::perlin(seed ^ 0xC0B2, fx / 30.0, fz / 30.0);
    if scoured > 0.35 {
        let line = (fx * 0.8 + fz * 0.6 + 6.0 * ops::perlin(seed ^ 0xC0B3, fx / 20.0, fz / 20.0)) / 5.0;
        // (vanilla's freeze lays a snow layer over these; terrain.rs lifts it off again: `ranges:ground/thaw`)
        if line.sin() > 0.1 {
            return -1.0;
        }
        return if patch > 0.2 {
            OUTCROP
        } else if patch < -0.3 {
            PACKED_ICE
        } else {
            f64::from(super::GRAVEL)
        };
    }
    // ice in the flat hollows
    if c.slope < 0.08 && patch < -0.4 {
        return PACKED_ICE;
    }
    -1.0
}

/// A desert's ground: mostly sand, with rock on the slopes, gravel pans on the flats, sandstone pavement, drifts of
/// red sand (terracotta on the slopes), coarse scrub ground, and the dry washes' floors.
/// (After playtest 6: the red sand had come in thin streaks stretched along x, every one parallel across the whole
/// desert; now ragged drifts, warped so no two run alike.)
fn desert(seed: u64, x: i32, z: i32, c: &super::Column, s: f64, patch: f64, region: f64) -> f64 {
    let (fx, fz) = (x as f64, z as f64);
    if s > 0.35 && patch > 0.15 {
        return ROCK;
    }
    // drifts: ragged patches some tens of blocks across
    let (wx, wz) = (fx + 30.0 * ops::fbm(seed ^ 0xC0B5, fx, fz, 80.0, 2), fz + 30.0 * ops::fbm(seed ^ 0xC0B6, fx, fz, 80.0, 2));
    if ops::fbm(seed ^ 0xC0B4, wx, wz, 40.0, 2) > 0.45 {
        return if s > 0.15 || region > 0.2 { TERRACOTTA } else { RED_SAND };
    }
    if c.slope < 0.05 && patch < -0.45 {
        return f64::from(super::GRAVEL);
    }
    if region > 0.25 && patch > 0.35 {
        return SANDSTONE;
    }
    if c.to_water < 6.0 && c.to_water < c.to_sea - 1.0 {
        return f64::from(super::COARSE_DIRT);
    }
    if patch + 0.4 * region < -0.6 {
        return f64::from(super::COARSE_DIRT);
    }
    -1.0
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
    let over = y - line;
    // stage 3's trees root in soil, not in a snow block: under a grove, its edge and the treeline's patches of
    // krummholz the ground is the biome's own (grass, with vanilla's snow layer over it in the cold)
    if over > 0.0 && super::ecology::trees_on() && memo(&WOODED, (x, 0, z), || f64::from(wooded(world, x, z))) > 0.0 {
        return -1.0;
    }
    over
}

/// Whether trees stand at x z (stage 3's stands): a grove or its edge, or a patch in the treeline's band.
fn wooded(world: &Arc<World>, x: i32, z: i32) -> u8 {
    let s = super::ecology::stand(world, x, z);
    let patch = s.alpine > 0.2 && ops::fbm(world.seed ^ 0x5A0F, f64::from(x), f64::from(z), 12.0, 2) > 0.05;
    u8::from(s.grove > 0.5 || s.edge > 0.3 || patch)
}
