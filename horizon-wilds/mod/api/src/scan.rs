//! Reading the land: one pass down every column of a chunk finds where the undergrowth stands, where leaves hang
//! over open air, where water meets a bank, and how high the ground and the canopy are. It runs on a worker thread
//! over a snapshot of the client's chunks, so the game's own thread never waits for it.
//!
//! Nothing here touches the game: the world is a trait and the blocks are classes, so it is tested without it.
use crate::habitat::{self, Ground, Habitat, Tint};

/// What a block is, as far as the wilds care.
pub mod class {
    pub const AIR: u8 = 0;
    pub const WATER: u8 = 1;
    /// Water that runs (a brook, a fall).
    pub const FLOWING: u8 = 2;
    pub const LAVA: u8 = 3;
    /// Leaves tinted with the biome's foliage colour.
    pub const LEAVES: u8 = 4;
    pub const LEAVES_SPRUCE: u8 = 5;
    pub const LEAVES_BIRCH: u8 = 6;
    /// Leaves with a colour or particles of their own (cherry, azalea, pale oak).
    pub const LEAVES_OTHER: u8 = 7;
    pub const LOG: u8 = 8;
    /// Anything without collision that isn't a flower: grass, ferns, a layer of snow, torches.
    pub const PLANT: u8 = 9;
    pub const FLOWER: u8 = 10;
    pub const SOLID: u8 = 11;
    /// An aged (exposed, weathered or oxidized) waxed copper grate: with magma under it and air over it, a copper
    /// cave's steam vent (Ranges' deep caves, machine.rs; a trial chamber's grates are unaged, under tuff). Solid.
    pub const GRATE: u8 = 12;
    pub const MAGMA: u8 = 13;
    /// A ground a plant can stand on: `GROUND + Ground as u8`.
    pub const GROUND: u8 = 16;

    pub fn is_leaves(c: u8) -> bool {
        (LEAVES..=LEAVES_OTHER).contains(&c)
    }
    pub fn is_water(c: u8) -> bool {
        c == WATER || c == FLOWING
    }
    /// It holds the sky off: neither air nor something growing.
    pub fn is_ground(c: u8) -> bool {
        c >= SOLID || is_water(c) || c == LAVA
    }

    /// The class in words, for `/wilds waves status`.
    pub fn label(c: u8) -> String {
        match c {
            AIR => "air".to_owned(),
            WATER => "still water".to_owned(),
            FLOWING => "running water".to_owned(),
            LAVA => "lava".to_owned(),
            LEAVES..=LEAVES_OTHER => "leaves".to_owned(),
            LOG => "log".to_owned(),
            PLANT => "plant".to_owned(),
            FLOWER => "flower".to_owned(),
            SOLID => "solid".to_owned(),
            GRATE => "aged waxed copper grate".to_owned(),
            MAGMA => "magma".to_owned(),
            _ if c >= GROUND => format!("ground ({:?})", crate::habitat::Ground::from_index(c - GROUND)),
            _ => format!("class {c}"),
        }
    }
}

/// The class of a block state from what the game says of it: its name (`minecraft:oak_leaves`), whether it is air,
/// the water in it (`Some(true)` for a source), whether it is lava, and whether anything can collide with it.
pub fn classify(name: &str, air: bool, water: Option<bool>, lava: bool, collides: bool) -> u8 {
    classify_why(name, air, water, lava, collides).0
}

/// `classify`, and why the block has that class (for `/wilds waves status`).
pub fn classify_why(name: &str, air: bool, water: Option<bool>, lava: bool, collides: bool) -> (u8, &'static str) {
    use class::*;
    if air {
        return (AIR, "air");
    }
    let path = name.rsplit(':').next().unwrap_or(name);
    if lava {
        return (LAVA, "lava");
    }
    if let Some(source) = water {
        let class = if source { WATER } else { FLOWING };
        // Water itself, whatever the game says of its collision: a liquid's is contextual (a strider stands on lava,
        // a boat rests on water), so the game counts every water state as one that may collide.
        if matches!(path, "water" | "bubble_column") {
            return (class, "water itself");
        }
        // (seagrass and kelp are their water; so is a waterlogged stair, slab, fence or wreck's timber to the water:
        // the game draws its water's surface in it, level with the water round it. The soundscape hears a
        // waterlogged block as its own block: lib.rs `heard_classes_of`)
        if !collides {
            return (class, "water fills it and nothing collides with it (seagrass, kelp)");
        }
        return (class, "waterlogged: the game's water fills it");
    }
    if path.ends_with("_leaves") {
        let class = match path {
            "spruce_leaves" => LEAVES_SPRUCE,
            "birch_leaves" => LEAVES_BIRCH,
            "cherry_leaves" | "azalea_leaves" | "flowering_azalea_leaves" | "pale_oak_leaves" => LEAVES_OTHER,
            _ => LEAVES,
        };
        return (class, "named leaves");
    }
    if path.ends_with("_log") || path.ends_with("_wood") || path.ends_with("_stem") || path == "mangrove_roots" {
        return (LOG, "named a log, wood or stem");
    }
    if !collides {
        const FLOWERS: [&str; 17] = [
            "dandelion",
            "poppy",
            "blue_orchid",
            "allium",
            "azure_bluet",
            "oxeye_daisy",
            "cornflower",
            "lily_of_the_valley",
            "sunflower",
            "lilac",
            "rose_bush",
            "peony",
            "torchflower",
            "pink_petals",
            "wildflowers",
            "open_eyeblossom",
            "cactus_flower",
        ];
        return if FLOWERS.contains(&path) || path.ends_with("_tulip") {
            (FLOWER, "nothing collides with it, and it is a flower")
        } else {
            (PLANT, "nothing collides with it")
        };
    }
    if matches!(path, "waxed_exposed_copper_grate" | "waxed_weathered_copper_grate" | "waxed_oxidized_copper_grate") {
        return (GRATE, "an aged waxed copper grate (a steam vent's, over magma)");
    }
    if path == "magma_block" {
        return (MAGMA, "magma");
    }
    let ground = match path {
        "grass_block" => Ground::Grass,
        "dirt" | "coarse_dirt" | "rooted_dirt" => Ground::Dirt,
        "podzol" => Ground::Podzol,
        "sand" => Ground::Sand,
        "red_sand" => Ground::RedSand,
        "moss_block" => Ground::Moss,
        "mud" => Ground::Mud,
        "mycelium" => Ground::Mycelium,
        "snow_block" | "powder_snow" => Ground::Snow,
        "stone" | "andesite" | "diorite" | "granite" | "deepslate" | "tuff" | "calcite" => Ground::Stone,
        "gravel" => Ground::Gravel,
        _ => return (SOLID, "it may collide, and is none of the grounds"),
    };
    (GROUND + ground as u8, "a ground plants stand on")
}

/// The world a scan reads: a snapshot of the client's chunks.
pub trait World {
    /// The block state at `pos`, as an index into the classes.
    fn block(&self, pos: [i32; 3]) -> u32;
    fn biome(&self, pos: [i32; 3]) -> Option<u16>;
    /// One above the highest block of the column's chunk that may not be air.
    fn top(&self, column: [i32; 2]) -> i32;
    /// The world's lowest y.
    fn bottom(&self) -> i32;
}

/// One column as `scan_chunk` reads its ground: the top block that holds the sky off, and under water the bed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnRead {
    pub ground_top: i32,
    pub ground: u8,
    pub water: bool,
    pub flowing: bool,
    /// The first block under the water that is neither water nor air (None on land, or past the world's bottom),
    /// and its class.
    pub bed: Option<i32>,
    pub bed_ground: u8,
}

/// Column `[x, z]` read on its own, as `scan_chunk` reads it: None where its chunk is all air or isn't loaded (its
/// top is the world's bottom), or nothing in it holds the sky off.
pub fn column_at<W: World + ?Sized>(world: &W, classes: &[u8], [x, z]: [i32; 2]) -> Option<ColumnRead> {
    use class::*;
    let class_at = |y: i32| classes.get(world.block([x, y, z]) as usize).copied().unwrap_or(SOLID);
    let (bottom, top) = (world.bottom(), world.top([x, z]));
    let mut y = top - 1;
    while y >= bottom {
        let c = class_at(y);
        if is_ground(c) {
            let mut read = ColumnRead { ground_top: y, ground: c, water: is_water(c), flowing: c == FLOWING, bed: None, bed_ground: SOLID };
            if read.water {
                let mut below = y - 1;
                while below >= bottom {
                    let c = class_at(below);
                    if c != AIR && !is_water(c) {
                        read.bed = Some(below);
                        read.bed_ground = c;
                        break;
                    }
                    below -= 1;
                }
            }
            return Some(read);
        }
        y -= 1;
    }
    None
}

/// A biome as a scan needs it.
#[derive(Clone, Copy, Debug)]
pub struct BiomeFacts {
    pub habitat: Habitat,
    /// 0xRRGGBB, as the terrain is tinted there.
    pub grass: u32,
    pub foliage: u32,
}

/// A plant of the undergrowth, where the scan put it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flora {
    /// The block it stands in (the air above its ground).
    pub pos: [i32; 3],
    pub species: u8,
    pub ground: u8,
    /// Under a cave's roof.
    pub roofed: bool,
    /// The plant's own tint, and its ground's (white for ground that takes none), 0xRRGGBB.
    pub tint: u32,
    pub ground_tint: u32,
    /// Kept when `roll` is under the cover's density times the player's setting.
    pub roll: f32,
    pub density: f32,
    pub seed: u32,
}

pub const NO_Y: i16 = i16::MIN;
/// The column's ground is water.
pub const COLUMN_WATER: u8 = 1;
/// Leaves or branches hang over the column's ground.
pub const COLUMN_CANOPY: u8 = 2;
/// The column's water is running water (the game's flowing water, not a source).
pub const COLUMN_FLOWING: u8 = 4;

/// What one chunk holds for the wilds.
#[derive(Clone, Debug)]
pub struct ChunkInfo {
    pub pos: [i32; 2],
    /// Each column's highest block that isn't air (`NO_Y` for none), row by row (z then x).
    pub sky_top: [i16; 256],
    /// Each column's highest block that holds the sky off (not leaves, logs or plants): the ground, or water.
    pub ground_top: [i16; 256],
    /// The class of each column's ground.
    pub ground: [u8; 256],
    /// Under a column of water, the top of what its water stands on (`NO_Y` for none, or no water).
    pub bed: [i16; 256],
    pub flags: [u8; 256],
    pub flora: Vec<Flora>,
    /// Open air under leaves, with the leaves' colour: where a leaf lets go or a drop falls.
    pub leaves: Vec<([i32; 3], u32)>,
    /// The same for the wind (wind.rs), every kind of leaves: the open air under them, the leaf block's state, and the
    /// biome's foliage colour there.
    pub wind_leaves: Vec<([i32; 3], u32, u32)>,
    /// Water against a bank, and whether it runs.
    pub water_edges: Vec<([i32; 3], bool)>,
    pub flowers: Vec<[i32; 3]>,
    pub leaf_count: u32,
    /// Columns whose surface is water; of them, those where it runs; and water falling through the air.
    pub water_count: u32,
    pub flowing_count: u32,
    pub falling_count: u32,
    /// The game's own falling water, as the waves see it (`classes`, not `heard`): running water under running water
    /// in a column's top water, and the middle of it; and the tallest run of it in one column, blocks (the falls
    /// heard close by: rivers.rs `block_fall`).
    pub drop_count: u32,
    pub drop_center: [f32; 3],
    pub drop_tallest: u32,
    /// The mean position of the open water's surface, for where its sound comes from.
    pub water_center: [f32; 3],
    /// Water under a roof (a cave's): the columns whose water has air over it and rock over that, of them those where
    /// it runs, and the middle of it (the soundscape's river under the rock: lib.rs `sense`).
    pub cave_water_count: u32,
    pub cave_flowing_count: u32,
    pub cave_water_center: [f32; 3],
    /// Steam vents: an aged waxed copper grate with magma under it and air over it (`class::GRATE`), the grate's
    /// block, a few at most.
    pub vents: Vec<[i32; 3]>,
}

impl ChunkInfo {
    pub fn column(&self, x: i32, z: i32) -> usize {
        ((z & 15) * 16 + (x & 15)) as usize
    }
}

/// The most the density setting multiplies a cover's density by: plants past it aren't kept by the scan.
pub const MAX_DENSITY: f32 = 2.0;
const MAX_LEAVES: usize = 32;
const MAX_WIND_LEAVES: usize = 48;
const MAX_EDGES: usize = 24;
const MAX_VENTS: usize = 8;
const MAX_FLOWERS: usize = 16;
/// Open ground a column may have, one above another (the surface, then cave floors).
const MAX_SURFACES: u32 = 4;

pub fn hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = seed ^ 0x9E37_79B9;
    for v in [x as u32, y as u32, z as u32] {
        h ^= v.wrapping_mul(0x85EB_CA6B);
        h = h.rotate_left(13).wrapping_mul(0xC2B2_AE35);
    }
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth noise over the plane, 0 to 1, one feature every `scale` blocks.
pub fn field(x: i32, z: i32, scale: f32, seed: u32) -> f32 {
    let (fx, fz) = (x as f32 / scale, z as f32 / scale);
    let (x0, z0) = (fx.floor(), fz.floor());
    let (tx, tz) = (fx - x0, fz - z0);
    let (sx, sz) = (tx * tx * (3.0 - 2.0 * tx), tz * tz * (3.0 - 2.0 * tz));
    let at = |dx: i32, dz: i32| unit(hash3(x0 as i32 + dx, 0, z0 as i32 + dz, seed));
    let a = at(0, 0) + (at(1, 0) - at(0, 0)) * sx;
    let b = at(0, 1) + (at(1, 1) - at(0, 1)) * sx;
    a + (b - a) * sz
}

/// Scans chunk `chunk` of `world`. `classes` gives each block state's class and `biome` each biome's facts.
///
/// `heard` is the classes the soundscape hears the water by (`water_count` and the rest): the coast and the rivers
/// sound as they did before the waves, when the game's water was solid to the mod and only seagrass and kelp at the
/// surface were water. The scan's own tables are `classes`.
pub fn scan_chunk<W: World>(
    world: &W,
    classes: &[u8],
    heard: &[u8],
    chunk: [i32; 2],
    biome: &mut dyn FnMut(u16, [i32; 2]) -> BiomeFacts,
    seed: u32,
) -> ChunkInfo {
    use class::*;
    let class_at = |pos: [i32; 3]| classes.get(world.block(pos) as usize).copied().unwrap_or(SOLID);
    let mut info = ChunkInfo {
        pos: chunk,
        sky_top: [NO_Y; 256],
        ground_top: [NO_Y; 256],
        ground: [AIR; 256],
        bed: [NO_Y; 256],
        flags: [0; 256],
        flora: Vec::new(),
        leaves: Vec::new(),
        wind_leaves: Vec::new(),
        water_edges: Vec::new(),
        flowers: Vec::new(),
        leaf_count: 0,
        water_count: 0,
        flowing_count: 0,
        falling_count: 0,
        drop_count: 0,
        drop_center: [0.0; 3],
        drop_tallest: 0,
        water_center: [0.0; 3],
        cave_water_count: 0,
        cave_flowing_count: 0,
        cave_water_center: [0.0; 3],
        vents: Vec::new(),
    };
    let (x0, z0) = (chunk[0] * 16, chunk[1] * 16);
    let bottom = world.bottom();
    let top = world.top([x0, z0]);
    let (mut leaves_seen, mut edges_seen, mut flowers_seen) = (0u32, 0u32, 0u32);
    let mut wind_seen = 0u32;
    let mut water_sum = [0.0f64; 3];
    let mut drop_sum = [0.0f64; 3];
    let mut cave_sum = [0.0f64; 3];
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx, z0 + dz);
            let column = (dz * 16 + dx) as usize;
            // what is over the block being read: 0 open sky, 1 leaves or branches, 2 a roof
            let mut over = 0u8;
            let (mut above1, mut above2) = (AIR, AIR);
            let mut surfaces = 0u32;
            // (in the column's top water, from its surface down; and how far its water has fallen so far)
            let mut top_water = false;
            let mut falling = 0u32;
            for y in (bottom..top).rev() {
                let c = class_at([x, y, z]);
                if c == AIR {
                    if is_leaves(above1) && above1 != LEAVES_SPRUCE {
                        // (for the wind: the open air under any leaves that fall, a fair sample of them)
                        wind_seen += 1;
                        let h = hash3(x, y, z, seed ^ 0x3BD);
                        let k = if info.wind_leaves.len() < MAX_WIND_LEAVES { info.wind_leaves.len() } else { (h % wind_seen) as usize };
                        if k < MAX_WIND_LEAVES {
                            let foliage = world.biome([x, y, z]).map_or(0x48_B5_18, |b| biome(b, [x, z]).foliage);
                            let entry = ([x, y, z], world.block([x, y + 1, z]), foliage);
                            if k == info.wind_leaves.len() {
                                info.wind_leaves.push(entry);
                            } else {
                                info.wind_leaves[k] = entry;
                            }
                        }
                    }
                    if is_leaves(above1) && above1 != LEAVES_OTHER {
                        // (two more blocks of air under it: room to fall)
                        if class_at([x, y - 1, z]) == AIR && class_at([x, y - 2, z]) == AIR {
                            leaves_seen += 1;
                            let h = hash3(x, y, z, seed ^ 0x1EAF);
                            let slot = if info.leaves.len() < MAX_LEAVES {
                                info.leaves.push(([0; 3], 0));
                                Some(info.leaves.len() - 1)
                            } else {
                                // (a fair sample of all of them)
                                let k = (h % leaves_seen) as usize;
                                (k < MAX_LEAVES).then_some(k)
                            };
                            if let Some(slot) = slot {
                                let tint = match above1 {
                                    LEAVES_SPRUCE => 0x61_99_61,
                                    LEAVES_BIRCH => 0x80_A7_55,
                                    _ => world.biome([x, y, z]).map_or(0x48_B5_18, |b| biome(b, [x, z]).foliage),
                                };
                                info.leaves[slot] = ([x, y, z], tint);
                            }
                        }
                    }
                    (above2, above1) = (above1, c);
                    continue;
                }
                if info.sky_top[column] == NO_Y {
                    info.sky_top[column] = y as i16;
                }
                if is_leaves(c) {
                    info.leaf_count += 1;
                }
                if c == FLOWER {
                    flowers_seen += 1;
                    if info.flowers.len() < MAX_FLOWERS {
                        info.flowers.push([x, y, z]);
                    } else {
                        let k = (hash3(x, y, z, seed ^ 0xF10) % flowers_seen) as usize;
                        if k < MAX_FLOWERS {
                            info.flowers[k] = [x, y, z];
                        }
                    }
                }
                if !is_water(c) && info.flags[column] & COLUMN_WATER != 0 && info.bed[column] == NO_Y {
                    info.bed[column] = y as i16;
                }
                // (water under a roof, its surface: a cave's pool or river)
                if is_water(c) && above1 == AIR && over == 2 {
                    info.cave_water_count += 1;
                    info.cave_flowing_count += u32::from(c == FLOWING);
                    cave_sum[0] += f64::from(x) + 0.5;
                    cave_sum[1] += f64::from(y) + 1.0;
                    cave_sum[2] += f64::from(z) + 0.5;
                }
                // (a vent's top grate: over none to two more aged grates, its chimney (Ranges RC3, caves.md 11), over
                // magma; the steam rises from the top)
                if c == GRATE && above1 == AIR && info.vents.len() < MAX_VENTS {
                    let under = (1..=3).map(|d| class_at([x, y - d, z])).find(|&u| u != GRATE);
                    if under == Some(MAGMA) {
                        info.vents.push([x, y, z]);
                    }
                }
                if is_water(c) {
                    if top_water && c == FLOWING && above1 == FLOWING {
                        info.drop_count += 1;
                        drop_sum[0] += f64::from(x) + 0.5;
                        drop_sum[1] += f64::from(y) + 0.5;
                        drop_sum[2] += f64::from(z) + 0.5;
                        falling += 1;
                        info.drop_tallest = info.drop_tallest.max(falling);
                    } else {
                        falling = 0;
                    }
                } else {
                    top_water = false;
                    falling = 0;
                }
                if is_ground(c) && info.ground_top[column] == NO_Y {
                    info.ground_top[column] = y as i16;
                    info.ground[column] = c;
                    if is_water(c) {
                        info.flags[column] |= COLUMN_WATER;
                        top_water = true;
                    }
                    if c == FLOWING {
                        info.flags[column] |= COLUMN_FLOWING;
                    }
                    if over >= 1 {
                        info.flags[column] |= COLUMN_CANOPY;
                    }
                }
                if is_water(c) {
                    if above1 == AIR {
                        let bank = [[1, 0], [-1, 0], [0, 1], [0, -1]]
                            .iter()
                            .any(|d| class_at([x + d[0], y, z + d[1]]) >= SOLID);
                        if bank {
                            edges_seen += 1;
                            let edge = ([x, y, z], c == FLOWING);
                            if info.water_edges.len() < MAX_EDGES {
                                info.water_edges.push(edge);
                            } else {
                                let k = (hash3(x, y, z, seed ^ 0xED6E) % edges_seen) as usize;
                                if k < MAX_EDGES {
                                    info.water_edges[k] = edge;
                                }
                            }
                        }
                    }
                }
                if c >= GROUND && above1 == AIR && above2 == AIR && surfaces < MAX_SURFACES {
                    surfaces += 1;
                    let ground = Ground::from_index(c - GROUND);
                    if let Some(b) = world.biome([x, y + 1, z]) {
                        let facts = biome(b, [x, z]);
                        if let Some(mut flora) = grow(x, y + 1, z, ground, over == 2, &facts, seed) {
                            // (the grass colour blended over the blocks round it, as the game blends the grass
                            // beside it: the biome's own would stand out wherever two biomes meet)
                            if flora.tint == facts.grass || flora.ground_tint == facts.grass {
                                let mut sum = [0u32; 3];
                                for dz in [-2, 0, 2] {
                                    for dx in [-2, 0, 2] {
                                        let g = if dx == 0 && dz == 0 {
                                            facts.grass
                                        } else {
                                            world.biome([x + dx, y + 1, z + dz]).map_or(facts.grass, |b| biome(b, [x + dx, z + dz]).grass)
                                        };
                                        for (c, total) in sum.iter_mut().enumerate() {
                                            *total += (g >> (16 - 8 * c)) & 255;
                                        }
                                    }
                                }
                                let blended = ((sum[0] + 4) / 9) << 16 | ((sum[1] + 4) / 9) << 8 | (sum[2] + 4) / 9;
                                if flora.tint == facts.grass {
                                    flora.tint = blended;
                                }
                                if flora.ground_tint == facts.grass {
                                    flora.ground_tint = blended;
                                }
                            }
                            info.flora.push(flora);
                        }
                    }
                }
                over = over.max(if is_leaves(c) || c == LOG {
                    1
                } else if c == PLANT || c == FLOWER {
                    0
                } else {
                    2
                });
                (above2, above1) = (above1, c);
            }
            // the water the soundscape hears: the first water down from the sky (under nothing but leaves and
            // plants), as `heard` has it
            let heard_at = |y: i32| heard.get(world.block([x, y, z]) as usize).copied().unwrap_or(SOLID);
            let (mut over, mut above1) = (0u8, AIR);
            for y in (bottom..top).rev() {
                let c = heard_at(y);
                if c == AIR {
                    above1 = c;
                    continue;
                }
                if is_water(c) {
                    if above1 == AIR {
                        info.water_count += 1;
                        info.flowing_count += u32::from(c == FLOWING);
                        water_sum[0] += f64::from(x) + 0.5;
                        water_sum[1] += f64::from(y) + 1.0;
                        water_sum[2] += f64::from(z) + 0.5;
                    } else if c == FLOWING && above1 == FLOWING {
                        // (running water with running water over it and air beside it: a fall)
                        info.falling_count += 1;
                    }
                }
                over = over.max(if is_leaves(c) || c == LOG {
                    1
                } else if c == PLANT || c == FLOWER {
                    0
                } else {
                    2
                });
                if over == 2 {
                    break;
                }
                above1 = c;
            }
        }
    }
    if info.water_count > 0 {
        let n = f64::from(info.water_count);
        info.water_center = [(water_sum[0] / n) as f32, (water_sum[1] / n) as f32, (water_sum[2] / n) as f32];
    }
    if info.cave_water_count > 0 {
        let n = f64::from(info.cave_water_count);
        info.cave_water_center = [(cave_sum[0] / n) as f32, (cave_sum[1] / n) as f32, (cave_sum[2] / n) as f32];
    }
    if info.drop_count > 0 {
        let n = f64::from(info.drop_count);
        info.drop_center = [(drop_sum[0] / n) as f32, (drop_sum[1] / n) as f32, (drop_sum[2] / n) as f32];
    }
    info
}

/// The plant, if any, of the open ground under block `x, y, z`.
fn grow(x: i32, y: i32, z: i32, ground: Ground, roofed: bool, facts: &BiomeFacts, seed: u32) -> Option<Flora> {
    let cover = habitat::cover(facts.habitat.kind, ground, roofed);
    if cover.density <= 0.0 {
        return None;
    }
    // thick here and thin there, over a few dozen blocks
    let density = (cover.density * (0.45 + 1.1 * field(x, z, 23.0, seed ^ 0xD3))).min(0.95);
    let h = hash3(x, y, z, seed);
    let roll = unit(h);
    if roll >= density * MAX_DENSITY {
        return None;
    }
    let pick = unit(hash3(x, y, z, seed ^ 0x51EC));
    // flowers come in patches, each of one kind, with green between them
    let patch = field(x, z, 9.0, seed ^ 0xF107);
    let species = if !cover.patch.is_empty() && patch > 1.0 - cover.flowers * 0.9 && pick < 0.4 {
        let which = hash3(x.div_euclid(18), 0, z.div_euclid(18), seed ^ 0xBEE);
        cover.patch[which as usize % cover.patch.len()]
    } else {
        let total: f32 = cover.green.iter().map(|g| g.1).sum();
        let mut at = unit(hash3(x, y, z, seed ^ 0x6EE)) * total;
        let mut chosen = cover.green[0].0;
        for &(s, share) in cover.green {
            chosen = s;
            if at < share {
                break;
            }
            at -= share;
        }
        chosen
    };
    let grass_ground = ground == Ground::Grass;
    Some(Flora {
        pos: [x, y, z],
        species,
        ground: ground as u8,
        roofed,
        tint: match habitat::SPECIES[species as usize].tint {
            Tint::Grass => facts.grass,
            Tint::None => 0xFF_FF_FF,
        },
        ground_tint: if grass_ground { facts.grass } else { 0xFF_FF_FF },
        roll,
        density,
        seed: h,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A world of a few blocks over a flat floor.
    struct Flat {
        floor: u32,
        blocks: HashMap<[i32; 3], u32>,
    }
    impl World for Flat {
        fn block(&self, pos: [i32; 3]) -> u32 {
            if let Some(&b) = self.blocks.get(&pos) {
                return b;
            }
            if pos[1] <= 63 { self.floor } else { 0 }
        }
        fn biome(&self, _pos: [i32; 3]) -> Option<u16> {
            Some(0)
        }
        fn top(&self, _column: [i32; 2]) -> i32 {
            96
        }
        fn bottom(&self) -> i32 {
            48
        }
    }
    // block states: 0 air, 1 grass block, 2 water, 3 oak leaves, 4 stone, 5 poppy
    fn classes() -> Vec<u8> {
        vec![
            class::AIR,
            class::GROUND + Ground::Grass as u8,
            class::WATER,
            class::LEAVES,
            class::GROUND + Ground::Stone as u8,
            class::FLOWER,
        ]
    }
    fn plains(_: u16, _: [i32; 2]) -> BiomeFacts {
        BiomeFacts { habitat: habitat::habitat("minecraft:plains"), grass: 0x91_BD_59, foliage: 0x77_AB_2F }
    }

    /// Ranges' copper caves' steam vents (machine.rs): an aged waxed copper grate with magma under it and air over it.
    /// Only those: not a trial chamber's unaged grate over magma, not an aged grate under rock, not one over stone,
    /// not a waterlogged one.
    #[test]
    fn a_copper_caves_vents_are_found_and_nothing_else() {
        let class = |name: &str, water: Option<bool>| classify(&format!("minecraft:{name}"), false, water, false, true);
        for aged in ["waxed_exposed_copper_grate", "waxed_weathered_copper_grate", "waxed_oxidized_copper_grate"] {
            assert_eq!(class(aged, None), class::GRATE, "{aged}");
        }
        for not in ["copper_grate", "waxed_copper_grate", "exposed_copper_grate", "oxidized_copper_grate"] {
            assert_eq!(class(not, None), class::SOLID, "{not}");
        }
        assert_eq!(class("waxed_oxidized_copper_grate", Some(true)), class::WATER, "waterlogged: its water");
        assert_eq!(class("magma_block", None), class::MAGMA);
        // states: 0 air, 1 grass, 2 water, 3 leaves, 4 stone, 5 poppy, 6 aged grate, 7 magma, 8 an unaged grate
        let mut classes = classes();
        classes.extend([class::GRATE, class::MAGMA, class::SOLID]);
        let mut world = Flat { floor: 4, blocks: HashMap::new() };
        // a roof over the whole chunk at 70: a cave from 64 to 69
        for x in 0..16 {
            for z in 0..16 {
                world.blocks.insert([x, 70, z], 4);
            }
        }
        let mut put = |p: [i32; 3], grate: u32, under: u32| {
            world.blocks.insert(p, grate);
            world.blocks.insert([p[0], p[1] - 1, p[2]], under);
        };
        put([2, 63, 2], 6, 7); // a vent
        put([9, 63, 4], 6, 7); // another
        put([5, 63, 12], 8, 7); // a trial chamber's: unaged
        put([12, 63, 12], 6, 4); // an aged grate over stone
        put([7, 69, 7], 6, 7); // an aged grate over magma with the roof over it
        // chimneys (Ranges RC3): two and three grates tall, found at their tops; four tall is no vent
        put([4, 65, 8], 6, 6);
        put([4, 64, 8], 6, 7);
        put([11, 66, 9], 6, 6);
        put([11, 65, 9], 6, 6);
        put([11, 64, 9], 6, 7);
        put([13, 67, 2], 6, 6);
        put([13, 66, 2], 6, 6);
        put([13, 65, 2], 6, 6);
        put([13, 64, 2], 6, 7);
        let info = scan_chunk(&world, &classes, &classes, [0, 0], &mut plains, 7);
        let mut found = info.vents.clone();
        found.sort();
        assert_eq!(found, vec![[2, 63, 2], [4, 65, 8], [9, 63, 4], [11, 66, 9]]);
    }

    /// Water under a roof is a cave's (the soundscape's river under the rock), counted apart from the water under
    /// the sky, with how much of it runs; the sky's water is not a cave's.
    #[test]
    fn water_under_a_roof_is_a_caves() {
        // states: 0 air, 1 grass, 2 water, 3 leaves, 4 stone, 5 poppy, 6 running water
        let mut classes = classes();
        classes.push(class::FLOWING);
        let mut world = Flat { floor: 4, blocks: HashMap::new() };
        for x in 0..16 {
            for z in 0..16 {
                // a roof over the western half; a channel of water down the chunk at 63, running in the cave
                if x < 8 {
                    world.blocks.insert([x, 70, z], 4);
                }
            }
        }
        for z in 0..16 {
            for x in [3, 4, 11, 12] {
                world.blocks.insert([x, 63, z], if x < 8 && z < 10 { 6 } else { 2 });
            }
        }
        let info = scan_chunk(&world, &classes, &classes, [0, 0], &mut plains, 7);
        assert_eq!(info.cave_water_count, 32, "the western channel, under the roof");
        assert_eq!(info.cave_flowing_count, 20, "of it, the running stretch");
        assert!((info.cave_water_center[0] - 4.0).abs() < 0.01 && (info.cave_water_center[1] - 64.0).abs() < 0.01);
        assert_eq!(info.water_count, 32, "the sky's water: the eastern channel alone");
    }

    #[test]
    fn open_grass_grows_and_covered_grass_does_not() {
        let mut world = Flat { floor: 1, blocks: HashMap::new() };
        // a stone slab over the chunk's western half, right on the ground
        for x in 0..8 {
            for z in 0..16 {
                world.blocks.insert([x, 64, z], 4);
            }
        }
        let info = scan_chunk(&world, &classes(), &classes(), [0, 0], &mut plains, 7);
        assert!(!info.flora.is_empty());
        assert!(info.flora.iter().all(|f| f.pos[0] >= 8 && f.pos[1] == 64), "only on the open half");
        assert!(info.flora.iter().all(|f| f.ground == Ground::Grass as u8 && !f.roofed));
        assert_eq!(info.sky_top[info.column(0, 0)], 64);
        assert_eq!(info.sky_top[info.column(12, 3)], 63);
        // the same scan gives the same plants
        assert_eq!(info.flora, scan_chunk(&world, &classes(), &classes(), [0, 0], &mut plains, 7).flora);
    }

    #[test]
    fn leaves_water_and_flowers_are_found() {
        let mut world = Flat { floor: 1, blocks: HashMap::new() };
        world.blocks.insert([3, 70, 3], 3);
        world.blocks.insert([5, 63, 5], 2);
        world.blocks.insert([9, 64, 9], 5);
        let info = scan_chunk(&world, &classes(), &classes(), [0, 0], &mut plains, 7);
        assert_eq!(info.leaf_count, 1);
        assert_eq!(info.leaves, vec![([3, 69, 3], 0x77_AB_2F)]);
        assert_eq!(info.water_count, 1);
        assert_eq!(info.water_edges, vec![([5, 63, 5], false)]);
        assert_eq!(info.flowers, vec![[9, 64, 9]]);
        let c = info.column(3, 3);
        assert_eq!((info.sky_top[c], info.ground_top[c]), (70, 63));
        assert_eq!(info.flags[c] & COLUMN_CANOPY, COLUMN_CANOPY);
        assert_eq!(info.flags[info.column(5, 5)] & COLUMN_WATER, COLUMN_WATER);
        assert!(info.flora.iter().all(|f| f.pos != [5, 64, 5] && f.pos != [9, 64, 9]));
    }

    /// The game's falling water (running water under running water, from the column's top water down) is counted
    /// for the falls the blocks show, by the scan's own classes; the soundscape's own counts are untouched.
    #[test]
    fn the_game_s_falling_water_is_counted() {
        // block states as `classes()`, and 6 running water
        let mut with_running = classes();
        with_running.push(class::FLOWING);
        let mut world = Flat { floor: 4, blocks: HashMap::new() };
        // a fall 12 blocks high, 2 wide, down a cliff's face into a pool; a stream's running water lying flat
        for y in 64..76 {
            for z in [4, 5] {
                world.blocks.insert([6, y, z], 6);
                world.blocks.insert([7, y, z], 4);
            }
        }
        for x in 10..14 {
            world.blocks.insert([x, 63, 10], 6);
        }
        // (and running water under a roof: not the column's top water, not counted)
        world.blocks.insert([2, 70, 2], 4);
        world.blocks.insert([2, 66, 2], 6);
        world.blocks.insert([2, 65, 2], 6);
        let info = scan_chunk(&world, &with_running, &classes(), [0, 0], &mut plains, 7);
        assert_eq!(info.drop_count, 2 * 11, "the fall's columns, each its height but the top");
        assert_eq!(info.drop_tallest, 11);
        assert!((info.drop_center[1] - 69.5).abs() < 0.6 && (info.drop_center[0] - 6.5).abs() < 1e-3);
        assert_eq!(info.flags[info.column(11, 10)] & COLUMN_FLOWING, COLUMN_FLOWING);
        assert_eq!((info.water_count, info.falling_count), (0, 0), "the soundscape's own: it hears none of it");
    }

    #[test]
    fn names_classify() {
        assert_eq!(classify("minecraft:air", true, None, false, false), class::AIR);
        assert_eq!(classify("minecraft:water", false, Some(true), false, false), class::WATER);
        assert_eq!(classify("minecraft:seagrass", false, Some(true), false, false), class::WATER);
        assert_eq!(classify("minecraft:water", false, Some(false), false, false), class::FLOWING);
        // (as the game gives them: every water state may collide, its collision being contextual, as lava's is)
        assert_eq!(classify("minecraft:water", false, Some(true), false, true), class::WATER);
        assert_eq!(classify("minecraft:water", false, Some(false), false, true), class::FLOWING);
        assert_eq!(classify("minecraft:bubble_column", false, Some(true), false, true), class::WATER);
        assert_eq!(classify("minecraft:kelp_plant", false, Some(true), false, false), class::WATER);
        // (a waterlogged block: the game's water fills it, and it is water, a wreck's stairs and fences as kelp is)
        assert_eq!(classify("minecraft:oak_slab", false, Some(true), false, true), class::WATER);
        assert_eq!(classify("minecraft:oak_stairs", false, Some(true), false, true), class::WATER);
        assert_eq!(classify("minecraft:oak_stairs", false, None, false, true), class::SOLID);
        assert_eq!(classify("minecraft:spruce_leaves", false, None, false, true), class::LEAVES_SPRUCE);
        assert_eq!(classify("minecraft:short_grass", false, None, false, false), class::PLANT);
        assert_eq!(classify("minecraft:red_tulip", false, None, false, false), class::FLOWER);
        assert_eq!(classify("minecraft:grass_block", false, None, false, true), class::GROUND);
        assert_eq!(classify("minecraft:farmland", false, None, false, true), class::SOLID);
    }
}
