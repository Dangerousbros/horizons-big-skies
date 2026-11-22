//! Tree species (after playtest 5, docs/trees.md "Species"): real trees' shapes that vanilla's tree placers can't
//! make (a baobab's bottle trunk, a kapok's plank buttresses, a mangrove's arched prop roots, a cypress's knees, a
//! willow's curtain), built here in vanilla blocks. Each is a landmark, a few to a square kilometre of its biomes
//! (continents::ecology `landmark_allows`); the decoration hook (hooks/feature_terrain.rs) asks for a species' plan
//! where its placed feature (ranges:tree/WOOD/NAME, a no_op) is kept, and writes it with the world's own set_block.
//!
//! A plan reads only the blocks about it (through `look`) and a random stream seeded by the world's seed, its block
//! and its name, so a tree is the same whichever chunk is decorated first. It stays within 12 blocks of its origin
//! (inside the decoration's 3x3 chunks). Nothing is placed unless the ground under it holds and its trunk is clear.

use std::collections::HashMap;

/// What a block is, to a tree being built over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Air,
    /// Plants, snow layers, vines: a tree grows through them.
    Plant,
    Water,
    Leaves,
    Log,
    /// Dirt, grass, podzol, mud, moss: roots and flares may go into it.
    Soil,
    Sand,
    /// Stone, gravel, terracotta, snow blocks: only the hardy species root on it.
    Stone,
    Other,
}

/// What a block's name is to a tree.
pub fn cell(name: &str) -> Cell {
    let n = name.trim_start_matches("minecraft:");
    match n {
        "air" | "cave_air" | "void_air" | "" => return Cell::Air,
        "water" | "bubble_column" => return Cell::Water,
        "grass_block" | "dirt" | "coarse_dirt" | "podzol" | "rooted_dirt" | "mud" | "moss_block" | "mycelium"
        | "farmland" | "muddy_mangrove_roots" | "pale_moss_block" | "dirt_path" | "clay" => return Cell::Soil,
        "sand" | "red_sand" | "suspicious_sand" => return Cell::Sand,
        "snow" | "vine" | "short_grass" | "tall_grass" | "fern" | "large_fern" | "dead_bush" | "bush" | "short_dry_grass"
        | "tall_dry_grass" | "leaf_litter" | "moss_carpet" | "pale_moss_carpet" | "pink_petals" | "wildflowers"
        | "sweet_berry_bush" | "firefly_bush" | "seagrass" | "tall_seagrass" | "lily_pad" | "glow_lichen" => {
            return Cell::Plant;
        }
        _ => {}
    }
    if n.ends_with("_leaves") {
        Cell::Leaves
    } else if n.ends_with("_log") || n.ends_with("_wood") || n.ends_with("_stem") || n.ends_with("mangrove_roots") {
        Cell::Log
    } else if n.contains("flower") || n.contains("tulip") || n.ends_with("_sapling") || n.contains("mushroom")
        || n.contains("orchid") || n.contains("allium") || n.contains("bluet") || n.contains("daisy")
        || n == "poppy" || n == "dandelion" || n == "cornflower" || n.contains("lily") || n.contains("rose")
        || n == "peony" || n == "lilac" || n == "sunflower" || n.contains("eyeblossom") || n.contains("cactus_flower")
    {
        Cell::Plant
    } else if n.contains("stone") || n == "gravel" || n.contains("terracotta") || n == "snow_block" || n == "andesite"
        || n == "diorite" || n == "granite" || n == "tuff" || n == "calcite" || n.contains("sandstone") || n == "deepslate"
        || n == "packed_ice" || n == "ice"
    {
        Cell::Stone
    } else {
        Cell::Other
    }
}

/// The species, by their placed features' names (the wood is the folder; the far shape is trees::FAR's).
pub const NAMES: [&str; 18] = [
    "ranges:tree/acacia/baobab",
    "ranges:tree/acacia/umbrella_thorn",
    "ranges:tree/jungle/kapok",
    "ranges:tree/jungle/banyan",
    "ranges:tree/spruce/bald_cypress",
    "ranges:tree/oak/weeping_willow",
    "ranges:tree/mangrove/red_mangrove",
    "ranges:tree/oak/english_oak",
    "ranges:tree/oak/lombardy_poplar",
    "ranges:tree/pale_oak/beech",
    "ranges:tree/birch/paper_birch",
    "ranges:tree/dark_oak/yew",
    "ranges:tree/spruce/sequoia",
    "ranges:tree/spruce/scots_pine",
    "ranges:tree/spruce/monterey_cypress",
    "ranges:tree/spruce/bristlecone",
    "ranges:tree/jungle/joshua",
    "ranges:tree/cherry/weeping_cherry",
];

/// Whether a placed feature is a species (built here).
pub fn is_species(name: &str) -> bool {
    NAMES.contains(&name)
}

// ---- the canvas: blocks planned, logs over leaves ------------------------------------------------------------

struct Canvas<'a> {
    look: &'a mut dyn FnMut([i32; 3]) -> Cell,
    seen: HashMap<[i32; 3], Cell>,
    /// planned blocks: (block, is wood)
    plan: HashMap<[i32; 3], (&'static str, bool)>,
    rng: u64,
}

impl Canvas<'_> {
    fn at(&mut self, p: [i32; 3]) -> Cell {
        if let Some(c) = self.seen.get(&p) {
            return *c;
        }
        let c = (self.look)(p);
        self.seen.insert(p, c);
        c
    }
    fn next(&mut self) -> u64 {
        // splitmix64
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// 0..1
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
    fn int(&mut self, a: i32, b: i32) -> i32 {
        a + (self.next() % (b - a + 1) as u64) as i32
    }
    fn chance(&mut self, p: f64) -> bool {
        self.f() < p
    }
    /// Wood (a log with its axis, or a bark-all-round wood block): over air, plants, leaves and water, and into the
    /// ground when `ground`.
    fn wood(&mut self, p: [i32; 3], block: &'static str, ground: bool) {
        if let Some((_, true)) = self.plan.get(&p) {
            return;
        }
        let ok = match self.at(p) {
            Cell::Air | Cell::Plant | Cell::Leaves | Cell::Water => true,
            Cell::Soil | Cell::Sand => ground,
            _ => false,
        };
        if ok {
            self.plan.insert(p, (block, true));
        }
    }
    /// Leaves (or a hanging block): only over air and plants, never over planned wood.
    fn leaf(&mut self, p: [i32; 3], block: &'static str) {
        if self.plan.contains_key(&p) {
            return;
        }
        if matches!(self.at(p), Cell::Air | Cell::Plant) {
            self.plan.insert(p, (block, false));
        }
    }
    /// A log line from a to b (centres), its axis by its main direction.
    fn line(&mut self, a: [f64; 3], b: [f64; 3], wood: &'static str) {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let n = d[0].abs().max(d[1].abs()).max(d[2].abs()).ceil().max(1.0) as i32;
        let axis = if d[1].abs() >= d[0].abs().max(d[2].abs()) {
            "y"
        } else if d[0].abs() >= d[2].abs() {
            "x"
        } else {
            "z"
        };
        let block = log(wood, axis);
        for k in 0..=n {
            let t = f64::from(k) / f64::from(n);
            let p = [(a[0] + d[0] * t).floor() as i32, (a[1] + d[1] * t).floor() as i32, (a[2] + d[2] * t).floor() as i32];
            self.wood(p, block, false);
        }
    }
    /// An ellipsoid of leaves about c, its edge ragged.
    fn blob(&mut self, c: [f64; 3], rx: f64, ry: f64, rz: f64, block: &'static str, ragged: f64) {
        let (x0, x1) = ((c[0] - rx).floor() as i32, (c[0] + rx).ceil() as i32);
        let (y0, y1) = ((c[1] - ry).floor() as i32, (c[1] + ry).ceil() as i32);
        let (z0, z1) = ((c[2] - rz).floor() as i32, (c[2] + rz).ceil() as i32);
        for y in y0..=y1 {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let (dx, dy, dz) = ((f64::from(x) + 0.5 - c[0]) / rx, (f64::from(y) + 0.5 - c[1]) / ry, (f64::from(z) + 0.5 - c[2]) / rz);
                    let r = dx * dx + dy * dy + dz * dz;
                    if r <= 1.0 && !(r > 0.6 && self.chance(ragged)) {
                        self.leaf([x, y, z], block);
                    }
                }
            }
        }
    }
    /// A flat tier of leaves about (cx, cz) at y, radius r, its rim ragged, with a cap one higher over its middle.
    fn tier(&mut self, cx: f64, y: i32, cz: f64, r: f64, block: &'static str, ragged: f64) {
        let n = r.ceil() as i32 + 1;
        for dz in -n..=n {
            for dx in -n..=n {
                let (x, z) = (cx.floor() as i32 + dx, cz.floor() as i32 + dz);
                let (ex, ez) = (f64::from(x) + 0.5 - cx, f64::from(z) + 0.5 - cz);
                let d = (ex * ex + ez * ez).sqrt() / r;
                if d > 1.0 || (d > 0.75 && self.chance(ragged)) {
                    continue;
                }
                self.leaf([x, y, z], block);
                if d < 0.55 {
                    self.leaf([x, y + 1, z], block);
                }
            }
        }
    }
    /// A disc of wood (a trunk's slice) of radius r about (cx, cz) at y.
    fn disc(&mut self, cx: f64, y: i32, cz: f64, r: f64, block: &'static str, ground: bool) {
        let n = r.ceil() as i32 + 1;
        for dz in -n..=n {
            for dx in -n..=n {
                let (x, z) = (cx.floor() as i32 + dx, cz.floor() as i32 + dz);
                let (ex, ez) = (f64::from(x) + 0.5 - cx, f64::from(z) + 0.5 - cz);
                if ex * ex + ez * ez <= r * r + 0.25 {
                    self.wood([x, y, z], block, ground);
                }
            }
        }
    }
    /// The ground's top under column x z, looking from y down (at most `depth`): its y and kind.
    fn ground(&mut self, x: i32, y: i32, z: i32, depth: i32) -> Option<(i32, Cell)> {
        for k in 0..depth {
            let c = self.at([x, y - k, z]);
            if matches!(c, Cell::Soil | Cell::Sand | Cell::Stone | Cell::Other | Cell::Log) {
                return Some((y - k, c));
            }
        }
        None
    }
    /// The water's top over (x, floor, z) if water stands there.
    fn water_top(&mut self, x: i32, floor: i32, z: i32) -> Option<i32> {
        let mut top = None;
        for y in floor + 1..floor + 6 {
            if self.at([x, y, z]) == Cell::Water {
                top = Some(y);
            } else {
                break;
            }
        }
        top
    }
    /// A hanging strand from p down, `len` blocks at most, stopping over anything but air.
    fn strand(&mut self, p: [i32; 3], len: i32, block: &'static str) {
        for k in 0..len {
            let q = [p[0], p[1] - k, p[2]];
            if !matches!(self.at(q), Cell::Air | Cell::Plant) || self.plan.contains_key(&q) {
                break;
            }
            // (a block of air left under the strand's end)
            if !matches!(self.at([q[0], q[1] - 1, q[2]]), Cell::Air | Cell::Plant) {
                break;
            }
            self.leaf(q, block);
        }
    }
}

fn log(wood: &'static str, axis: &str) -> &'static str {
    // a small fixed table, so the plan holds &'static strs
    macro_rules! axes {
        ($($w:literal),*) => {
            match (wood, axis) {
                $(($w, "x") => concat!($w, "[axis=x]"), ($w, "z") => concat!($w, "[axis=z]"),)*
                _ => wood,
            }
        };
    }
    axes!("minecraft:oak_log", "minecraft:birch_log", "minecraft:spruce_log", "minecraft:dark_oak_log",
          "minecraft:jungle_log", "minecraft:acacia_log", "minecraft:cherry_log", "minecraft:mangrove_log",
          "minecraft:pale_oak_log", "minecraft:stripped_spruce_log", "minecraft:stripped_oak_log",
          "minecraft:stripped_acacia_log", "minecraft:stripped_birch_log")
}

const L_ACACIA: &str = "minecraft:acacia_leaves[persistent=true]";
const L_JUNGLE: &str = "minecraft:jungle_leaves[persistent=true]";
const L_OAK: &str = "minecraft:oak_leaves[persistent=true]";
const L_BIRCH: &str = "minecraft:birch_leaves[persistent=true]";
const L_SPRUCE: &str = "minecraft:spruce_leaves[persistent=true]";
const L_MANGROVE: &str = "minecraft:mangrove_leaves[persistent=true]";
const L_CHERRY: &str = "minecraft:cherry_leaves[persistent=true]";

/// A species' plan at origin (the air block over the ground, or the floor under shallow water): the blocks to set,
/// as `name[prop=value,...]`, or None where it can't stand.
pub fn plan(name: &str, seed: u64, origin: [i32; 3], look: &mut dyn FnMut([i32; 3]) -> Cell) -> Option<Vec<([i32; 3], &'static str)>> {
    let salt = NAMES.iter().position(|n| *n == name)? as u64;
    let rng = super::ops::mix(&[seed ^ 0x5BEC_1E5, origin[0] as u64, origin[2] as u64, salt]);
    let mut c = Canvas { look, seen: HashMap::new(), plan: HashMap::new(), rng };
    // the real ground: the placement's heightmap stops on another tree's crown (leaves block motion), so look down
    // through leaves, plants and air to it
    let mut origin = origin;
    for _ in 0..48 {
        match c.at([origin[0], origin[1] - 1, origin[2]]) {
            Cell::Air | Cell::Plant | Cell::Leaves => origin[1] -= 1,
            _ => break,
        }
    }
    let ok = match salt {
        0 => baobab(&mut c, origin),
        1 => umbrella_thorn(&mut c, origin),
        2 => kapok(&mut c, origin),
        3 => banyan(&mut c, origin),
        4 => bald_cypress(&mut c, origin),
        5 => weeping_willow(&mut c, origin),
        6 => red_mangrove(&mut c, origin),
        7 => english_oak(&mut c, origin),
        8 => lombardy_poplars(&mut c, origin),
        9 => beech(&mut c, origin),
        10 => paper_birch(&mut c, origin),
        11 => yew(&mut c, origin),
        12 => sequoia(&mut c, origin),
        13 => scots_pine(&mut c, origin),
        14 => monterey_cypress(&mut c, origin),
        15 => bristlecone(&mut c, origin),
        16 => joshua(&mut c, origin),
        17 => weeping_cherry(&mut c, origin),
        _ => false,
    };
    if !ok || c.plan.is_empty() {
        return None;
    }
    let mut out: Vec<([i32; 3], &'static str)> = c.plan.into_iter().map(|(p, (b, _))| (p, b)).collect();
    // (logs before leaves before what hangs; then by place, so the order is the same every time)
    out.sort_by_key(|(p, b)| (!b.contains("_log") && !b.contains("_wood"), b.contains("hanging"), p[1], p[0], p[2]));
    Some(out)
}

// ---- footing -------------------------------------------------------------------------------------------------

/// The ground under a trunk of radius r at origin is `kinds`, within `slack` blocks of the origin's ground, and the
/// trunk's first `clear` blocks are open: then the trunk's foot y (the origin's), with the footprint's columns
/// filled down to their ground later by `foot`.
fn footing(c: &mut Canvas, o: [i32; 3], r: f64, kinds: &[Cell], slack: i32, clear: i32) -> bool {
    let Some((g, k)) = c.ground(o[0], o[1] - 1, o[2], 3) else { return false };
    if !kinds.contains(&k) || g != o[1] - 1 {
        return false;
    }
    let n = r.ceil() as i32;
    for dz in -n..=n {
        for dx in -n..=n {
            if f64::from(dx * dx + dz * dz) > r * r + 0.25 {
                continue;
            }
            match c.ground(o[0] + dx, o[1] + slack, o[2] + dz, 2 * slack + 2) {
                Some((gy, k)) if kinds.contains(&k) && (gy - g).abs() <= slack => {}
                // (another tree's trunk in the footprint: the trunks grow together)
                Some((_, Cell::Log)) => {}
                _ => return false,
            }
        }
    }
    (0..clear).all(|k| matches!(c.at([o[0], o[1] + k, o[2]]), Cell::Air | Cell::Plant | Cell::Leaves))
}

/// Fill a trunk's footprint (radius r) down from y to the ground, so it stands on uneven ground.
fn foot(c: &mut Canvas, o: [i32; 3], r: f64, block: &'static str) {
    let n = r.ceil() as i32 + 1;
    for dz in -n..=n {
        for dx in -n..=n {
            let (ex, ez) = (f64::from(dx), f64::from(dz));
            if ex * ex + ez * ez > r * r + 0.25 {
                continue;
            }
            for k in 1..=4 {
                let p = [o[0] + dx, o[1] - k, o[2] + dz];
                if matches!(c.at(p), Cell::Air | Cell::Plant | Cell::Water) {
                    c.wood(p, block, false);
                } else {
                    break;
                }
            }
        }
    }
}

const SOIL: &[Cell] = &[Cell::Soil];
const SOIL_SAND: &[Cell] = &[Cell::Soil, Cell::Sand];
const HARDY: &[Cell] = &[Cell::Soil, Cell::Sand, Cell::Stone];

fn centre(o: [i32; 3]) -> (f64, f64) {
    (f64::from(o[0]) + 0.5, f64::from(o[2]) + 0.5)
}

fn polar(a: f64, r: f64) -> (f64, f64) {
    (a.cos() * r, a.sin() * r)
}

// ---- savanna ---------------------------------------------------------------------------------------------------

/// Baobab: a fat bottle trunk (bark all round, 5-7 across), swollen above its foot and tapering, short stubby
/// branches from its top, each with a small flat tuft.
fn baobab(c: &mut Canvas, o: [i32; 3]) -> bool {
    let h = c.int(10, 14);
    let base = c.range(2.0, 2.6);
    if !footing(c, o, base, SOIL_SAND, 1, 6) {
        return false;
    }
    let (cx, cz) = centre(o);
    let wood = "minecraft:acacia_wood";
    foot(c, o, base, wood);
    for k in 0..h {
        let t = f64::from(k) / f64::from(h);
        // the bottle: swelling to 1.15 of the base by a third up, then tapering to a neck
        let r = if t < 0.35 { base * (1.0 + 0.45 * t) } else { base * 1.16 * (1.0 - 0.62 * ((t - 0.35) / 0.65).powf(1.3)) };
        c.disc(cx, o[1] + k, cz, r.max(1.0), wood, k == 0);
    }
    let top = f64::from(o[1] + h);
    let n = c.int(6, 8);
    let a0 = c.range(0.0, 6.283);
    for i in 0..n {
        let a = a0 + f64::from(i) * 6.283 / f64::from(n) + c.range(-0.3, 0.3);
        let len = c.range(2.5, 4.5);
        let rise = c.range(1.0, 2.5);
        let (sx, sz) = polar(a, 0.8);
        let (ex, ez) = polar(a, len + 1.0);
        let start = [cx + sx, top - 1.0, cz + sz];
        let end = [cx + ex, top - 1.0 + rise, cz + ez];
        c.line(start, end, "minecraft:acacia_log");
        // a twig up and the tuft
        c.wood([end[0].floor() as i32, end[1] as i32 + 1, end[2].floor() as i32], "minecraft:acacia_log", false);
        c.blob([end[0], end[1] + 2.0, end[2]], 2.2, 0.9, 2.2, L_ACACIA, 0.35);
    }
    c.blob([cx, top + 1.0, cz], 1.8, 0.8, 1.8, L_ACACIA, 0.4);
    true
}

/// Umbrella thorn acacia: one or two leaning stems forking low, a very wide flat crown in two layers.
fn umbrella_thorn(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 0.0, SOIL_SAND, 1, 3) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(7, 9);
    let fork = c.int(2, 3);
    let stem = "minecraft:acacia_log";
    c.line([cx, f64::from(o[1]), cz], [cx, f64::from(o[1] + fork), cz], stem);
    let top = f64::from(o[1] + h);
    let n = c.int(3, 4);
    let a0 = c.range(0.0, 6.283);
    for i in 0..n {
        let a = a0 + f64::from(i) * 6.283 / f64::from(n) + c.range(-0.4, 0.4);
        let (ex, ez) = polar(a, c.range(3.5, 5.0));
        let end = [cx + ex, top - c.range(0.0, 1.5), cz + ez];
        c.line([cx, f64::from(o[1] + fork), cz], end, stem);
        // the lower layer under the limb's end
        c.blob([end[0], end[1], end[2]], 3.8, 0.7, 3.8, L_ACACIA, 0.3);
    }
    // the upper, widest layer: a flat disc
    let r = c.range(7.0, 8.5);
    let rz = r * c.range(0.8, 1.0);
    c.blob([cx, top + 1.0, cz], r, 0.75, rz, L_ACACIA, 0.25);
    true
}

// ---- jungle ---------------------------------------------------------------------------------------------------

/// Kapok: an emergent, its bare trunk rising 35-45 blocks through the canopy from wall-like plank buttresses, a wide
/// umbrella crown on a few great limbs.
fn kapok(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 1.5, SOIL, 2, 10) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(34, 42);
    let bark = "minecraft:jungle_wood";
    foot(c, o, 1.5, bark);
    for k in 0..h {
        let r = if k < h - 6 { 1.5 } else { 1.0 };
        c.disc(cx, o[1] + k, cz, r, if k < 3 { bark } else { "minecraft:jungle_log" }, k == 0);
    }
    // the buttresses: thin walls out from the trunk, high at it and falling to the ground
    let n = c.int(4, 6);
    let a0 = c.range(0.0, 6.283);
    for i in 0..n {
        let a = a0 + f64::from(i) * 6.283 / f64::from(n) + c.range(-0.25, 0.25);
        let len = c.range(4.0, 6.5);
        let high = c.range(6.0, 9.0);
        let steps = (len * 2.0) as i32;
        for s in 0..=steps {
            let d = 1.5 + f64::from(s) / 2.0;
            if d > len + 1.5 {
                break;
            }
            let (dx, dz) = polar(a, d);
            let (x, z) = ((cx + dx).floor() as i32, (cz + dz).floor() as i32);
            let top = (high * (1.0 - (d - 1.5) / len).powf(1.4)).round() as i32;
            let Some((g, _)) = c.ground(x, o[1] + 2, z, 6) else { continue };
            for y in g..=(o[1] + top.max(0)) {
                c.wood([x, y, z], bark, y <= g);
            }
        }
    }
    // the crown: great limbs up and out, each ending in a flat spread of leaves, and one over the top
    let top = f64::from(o[1] + h);
    let limbs = c.int(4, 6);
    let a0 = c.range(0.0, 6.283);
    for i in 0..limbs {
        let a = a0 + f64::from(i) * 6.283 / f64::from(limbs) + c.range(-0.3, 0.3);
        let (ex, ez) = polar(a, c.range(5.0, 7.5));
        let start = [cx, top - c.range(4.0, 7.0), cz];
        let end = [cx + ex, top + c.range(0.0, 2.0), cz + ez];
        c.line(start, end, "minecraft:jungle_log");
        c.blob([end[0], end[1] + 1.0, end[2]], 3.6, 1.6, 3.6, L_JUNGLE, 0.3);
    }
    c.blob([cx, top + 1.5, cz], 4.5, 1.8, 4.5, L_JUNGLE, 0.3);
    // vines down the trunk's upper part
    for _ in 0..c.int(3, 6) {
        let a = c.range(0.0, 6.283);
        let (dx, dz) = polar(a, 2.6);
        let (x, z) = ((cx + dx).floor() as i32, (cz + dz).floor() as i32);
        let y0 = o[1] + h - c.int(6, 14);
        let face = if dx.abs() > dz.abs() { if dx > 0.0 { "west" } else { "east" } } else if dz > 0.0 { "north" } else { "south" };
        let v = match face {
            "west" => "minecraft:vine[west=true]",
            "east" => "minecraft:vine[east=true]",
            "north" => "minecraft:vine[north=true]",
            _ => "minecraft:vine[south=true]",
        };
        for k in 0..c.int(3, 7) {
            c.leaf([x, y0 - k, z], v);
        }
    }
    true
}

/// Banyan (a strangler fig grown out): a short thick trunk, a very wide low crown, and curtains of aerial roots let
/// down from it, some grown thick into props.
fn banyan(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 1.0, SOIL, 2, 6) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(10, 13);
    let bark = "minecraft:jungle_wood";
    foot(c, o, 1.0, bark);
    for k in 0..h {
        c.disc(cx, o[1] + k, cz, 1.0, bark, k == 0);
    }
    let top = f64::from(o[1] + h);
    // limbs out level under the crown
    for i in 0..5 {
        let a = f64::from(i) * 1.2566 + c.range(-0.3, 0.3);
        let (ex, ez) = polar(a, c.range(4.0, 6.0));
        c.line([cx, top - 2.0, cz], [cx + ex, top - 1.0, cz + ez], "minecraft:jungle_log");
    }
    let r = c.range(6.5, 8.0);
    let rz = r * c.range(0.8, 1.0);
    c.blob([cx, top + 0.5, cz], r, 2.6, rz, L_JUNGLE, 0.25);
    // the aerial roots: from the crown's underside down to the ground (props: wood; curtains: mangrove roots, ending
    // in hanging roots short of the ground)
    let n = c.int(12, 18);
    for _ in 0..n {
        let a = c.range(0.0, 6.283);
        let (dx, dz) = polar(a, c.range(2.0, r - 1.0));
        let (x, z) = ((cx + dx).floor() as i32, (cz + dz).floor() as i32);
        let from = top as i32 - 1;
        let Some((g, k)) = c.ground(x, from, z, 20) else { continue };
        if !matches!(k, Cell::Soil | Cell::Sand) {
            continue;
        }
        let prop = c.chance(0.35);
        let stop = if prop { g + 1 } else { g + c.int(1, 4) };
        for y in (stop..=from).rev() {
            if prop {
                c.wood([x, y, z], "minecraft:jungle_log", false);
            } else {
                c.wood([x, y, z], "minecraft:mangrove_roots", false);
            }
        }
        if !prop {
            c.leaf([x, stop - 1, z], "minecraft:hanging_roots");
        }
    }
    true
}

// ---- swamps ---------------------------------------------------------------------------------------------------

/// Bald cypress: a broad flared foot (5-7 across at the water line, with buttress ribs) standing in still water or
/// mud, narrowing over 5 blocks to a straight single trunk 18-24 high; knees (stumps of the same wood) rising out of
/// the water about it; a narrow crown of flat tiers near the top, each hung with short strands of moss.
fn bald_cypress(c: &mut Canvas, o: [i32; 3]) -> bool {
    // origin: the floor under water at most 3 deep, or wet ground
    let Some((g, k)) = c.ground(o[0], o[1] - 1, o[2], 3) else { return false };
    if !matches!(k, Cell::Soil | Cell::Sand) || g != o[1] - 1 {
        return false;
    }
    let water = c.water_top(o[0], g, o[2]);
    if water.is_some_and(|w| w - g > 3) {
        return false;
    }
    // (the trunk's column clear over the water)
    let surface = water.map_or(o[1], |w| w + 1);
    if !(0..6).all(|k| matches!(c.at([o[0], surface + k, o[2]]), Cell::Air | Cell::Plant | Cell::Leaves)) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(18, 24);
    let bark = "minecraft:spruce_wood";
    // the flare: from the floor to a block or two over the water, then narrowing to the trunk
    let flare_top = surface + c.int(1, 2);
    let base_r = c.range(2.2, 2.8);
    foot(c, o, base_r, bark);
    let narrow = 5;
    for y in o[1]..o[1] + h {
        let r = if y <= flare_top {
            base_r
        } else {
            let t = f64::from(y - flare_top) / f64::from(narrow);
            if t >= 1.0 { 0.0 } else { 0.5 + (base_r - 0.5) * (1.0 - t).powf(1.6) }
        };
        if r < 0.6 {
            c.wood([o[0], y, o[2]], "minecraft:spruce_log", false);
        } else {
            c.disc(cx, y, cz, r, bark, y == o[1]);
        }
    }
    // buttress ribs: four to six fins out from the flare, falling to the floor
    let ribs = c.int(4, 6);
    let a0 = c.range(0.0, 6.283);
    for i in 0..ribs {
        let a = a0 + f64::from(i) * 6.283 / f64::from(ribs) + c.range(-0.25, 0.25);
        let len = c.range(1.5, 2.5);
        for s in 0..=(len * 2.0) as i32 {
            let d = base_r + f64::from(s) * 0.5;
            let (dx, dz) = polar(a, d);
            let (x, z) = ((cx + dx).floor() as i32, (cz + dz).floor() as i32);
            let top = flare_top - (f64::from(s) * 0.9) as i32;
            let Some((fg, _)) = c.ground(x, surface + 1, z, 8) else { continue };
            for y in fg + 1..=top.max(fg + 1) {
                c.wood([x, y, z], bark, false);
            }
        }
    }
    // knees: stumps of the trunk's wood, 1-3 over the water (or the mud)
    for _ in 0..c.int(7, 12) {
        let a = c.range(0.0, 6.283);
        let (dx, dz) = polar(a, c.range(base_r + 1.5, 6.5));
        let (x, z) = ((cx + dx).floor() as i32, (cz + dz).floor() as i32);
        let Some((kg, kk)) = c.ground(x, surface + 1, z, 8) else { continue };
        if !matches!(kk, Cell::Soil | Cell::Sand) || surface - kg > 4 {
            continue;
        }
        let up = surface.max(kg + 1) + c.int(0, 2);
        for y in kg + 1..=up {
            c.wood([x, y, z], bark, false);
        }
    }
    // the crown: three or four flat tiers in the top third, narrowing upwards, each on short level branches
    let top = o[1] + h;
    let tiers = c.int(3, 4);
    let first = o[1] + (f64::from(h) * 0.6) as i32;
    let step = ((top - first) / tiers).max(2);
    for t in 0..tiers {
        let y = first + t * step;
        let r = 4.2 - 0.7 * f64::from(t) + c.range(-0.3, 0.3);
        for b in 0..3 {
            let a = c.range(0.0, 6.283) + f64::from(b) * 2.1;
            let (ex, ez) = polar(a, r - 0.5);
            c.line([cx, f64::from(y), cz], [cx + ex, f64::from(y), cz + ez], "minecraft:spruce_log");
        }
        c.tier(cx, y + 1, cz, r, L_JUNGLE, 0.3);
        // moss: short strands under the tier's rim
        for _ in 0..c.int(7, 11) {
            let a = c.range(0.0, 6.283);
            let (dx, dz) = polar(a, c.range(r * 0.65, r - 0.2));
            let (x, z) = ((cx + dx).floor() as i32, (cz + dz).floor() as i32);
            let len = c.int(2, 4);
            moss(c, [x, y, z], len);
        }
    }
    c.blob([cx, f64::from(top) + 0.5, cz], 1.4, 1.5, 1.4, L_JUNGLE, 0.2);
    true
}

/// Pale hanging moss let down from under the crown at p's column (its last block the tip).
fn moss(c: &mut Canvas, p: [i32; 3], len: i32) {
    // the first open block under the leaves or wood about p: from 2 over it down, past the crown's own blocks
    let held = |c: &mut Canvas, q: [i32; 3]| c.plan.contains_key(&q) || matches!(c.at(q), Cell::Leaves | Cell::Log);
    let mut p = [p[0], p[1] + 2, p[2]];
    let mut under = false;
    for _ in 0..6 {
        if held(c, p) {
            under = true;
        } else if under {
            break;
        }
        p[1] -= 1;
    }
    if !under || held(c, p) {
        return;
    }
    let mut n = 0;
    while n < len && matches!(c.at([p[0], p[1] - n, p[2]]), Cell::Air) && !c.plan.contains_key(&[p[0], p[1] - n, p[2]]) {
        n += 1;
    }
    for k in 0..n {
        let b = if k == n - 1 { "minecraft:pale_hanging_moss[tip=true]" } else { "minecraft:pale_hanging_moss[tip=false]" };
        c.leaf([p[0], p[1] - k, p[2]], b);
    }
}

/// The way to the nearest open water within `r` blocks of o, about its ground's level (an angle), if any.
fn towards_water(c: &mut Canvas, o: [i32; 3], r: i32) -> Option<f64> {
    for d in 2..=r {
        for k in 0..16 {
            let a = f64::from(k) * std::f64::consts::TAU / 16.0;
            let (dx, dz) = polar(a, f64::from(d));
            let (x, z) = (o[0] + dx.round() as i32, o[2] + dz.round() as i32);
            if (-2..=1).any(|dy| c.at([x, o[1] + dy, z]) == Cell::Water) {
                return Some(a);
            }
        }
    }
    None
}

/// Weeping willow: a short stout trunk leaning toward the water, arching limbs under a broad low dome 9-13 across,
/// and long curtains of leaves falling 4-7 blocks all round its rim, nearly to the ground.
fn weeping_willow(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 0.5, SOIL_SAND, 1, 4) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(6, 8);
    let lean = match towards_water(c, o, 10) {
        Some(a) => a,
        None => c.range(0.0, 6.283),
    };
    let (lx, lz) = polar(lean, c.range(1.0, 2.0));
    let top = [cx + lx, f64::from(o[1] + h), cz + lz];
    let knee = [cx + lx * 0.4, f64::from(o[1] + 2), cz + lz * 0.4];
    c.line([cx, f64::from(o[1]), cz], knee, "minecraft:oak_wood");
    c.line(knee, top, "minecraft:oak_log");
    let r = c.range(5.4, 6.6);
    // limbs arching up and out towards the dome's rim
    let n = c.int(5, 7);
    let a0 = c.range(0.0, 6.283);
    for i in 0..n {
        let a = a0 + f64::from(i) * 6.283 / f64::from(n) + c.range(-0.3, 0.3);
        let (mx, mz) = polar(a, r * 0.45);
        let (ex, ez) = polar(a, r * 0.8);
        let mid = [top[0] + mx, top[1] + 1.5, top[2] + mz];
        c.line([top[0], top[1] - 1.0, top[2]], mid, "minecraft:oak_log");
        c.line(mid, [top[0] + ex, top[1] + 0.5, top[2] + ez], "minecraft:oak_log");
    }
    // the dome: low and broad
    c.blob([top[0], top[1] + 1.5, top[2]], r, 2.8, r, L_OAK, 0.12);
    // the curtains: from the dome's underside about its rim, down to a block or two over the ground
    let m = r.ceil() as i32 + 1;
    let (tx, tz) = (top[0].floor() as i32, top[2].floor() as i32);
    for dz in -m..=m {
        for dx in -m..=m {
            let d = f64::from(dx * dx + dz * dz).sqrt();
            if d < r - 2.6 || d > r + 0.4 || !c.chance(0.9) {
                continue;
            }
            let (x, z) = (tx + dx, tz + dz);
            // the dome's lowest leaf in this column
            let mut y = top[1] as i32 + 4;
            while y > o[1] - 2 && !c.plan.contains_key(&[x, y, z]) {
                y -= 1;
            }
            if y <= o[1] - 2 {
                continue;
            }
            let Some((gy, _)) = c.ground(x, y - 1, z, 16) else { continue };
            let room = y - 1 - gy - 1;
            if room < 2 {
                continue;
            }
            let len = c.int(4, 7).min(room - c.int(0, 1)).max(1);
            c.strand([x, y - 1, z], len, L_OAK);
        }
    }
    true
}

/// Red mangrove: a trunk raised 3-5 blocks over the water on a skirt of 10-14 arching prop roots, spreading out wider
/// than its modest round crown, their feet in the mud.
fn red_mangrove(c: &mut Canvas, o: [i32; 3]) -> bool {
    let Some((g, k)) = c.ground(o[0], o[1] - 1, o[2], 3) else { return false };
    if !matches!(k, Cell::Soil | Cell::Sand) || g != o[1] - 1 {
        return false;
    }
    let water = c.water_top(o[0], g, o[2]);
    if water.is_some_and(|w| w - g > 4) {
        return false;
    }
    let surface = water.unwrap_or(g);
    let base = surface + c.int(3, 5);
    if !(base..base + 4).all(|y| matches!(c.at([o[0], y, o[2]]), Cell::Air | Cell::Plant | Cell::Leaves)) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(5, 7);
    for y in base..=base + h {
        c.wood([o[0], y, o[2]], "minecraft:mangrove_log", false);
    }
    let root = |c: &mut Canvas, p: [i32; 3]| {
        let b = if c.at(p) == Cell::Water { "minecraft:mangrove_roots[waterlogged=true]" } else { "minecraft:mangrove_roots" };
        c.wood(p, b, false);
    };
    // the props: arcs out from the trunk, rising a little and then falling ever more steeply into the mud, reaching
    // out past the crown
    let n = c.int(10, 14);
    let a0 = c.range(0.0, 6.283);
    for i in 0..n {
        let a = a0 + f64::from(i) * 6.283 / f64::from(n) + c.range(-0.2, 0.2);
        let reach = c.range(4.5, 6.5);
        let start = f64::from(base + c.int(0, 2));
        let steps = (reach * 3.0) as i32;
        let mut last: Option<[i32; 3]> = None;
        for s in 0..=steps {
            let t = f64::from(s) / f64::from(steps);
            let (dx, dz) = polar(a, 0.6 + reach * t);
            let y = start + 1.2 * (std::f64::consts::PI * t).sin() - (start - f64::from(g)) * t.powf(2.2);
            let p = [(cx + dx).floor() as i32, y.floor() as i32, (cz + dz).floor() as i32];
            if last == Some(p) {
                continue;
            }
            // (no gaps where the arc drops more than a block between steps)
            if let Some(l) = last {
                for yy in p[1] + 1..l[1] {
                    root(c, [p[0], yy, p[2]]);
                }
            }
            last = Some(p);
            root(c, p);
        }
        // its foot: down into the mud
        if let Some(p) = last {
            if let Some((fg, _)) = c.ground(p[0], p[1] - 1, p[2], 6) {
                for y in fg + 1..p[1] {
                    root(c, [p[0], y, p[2]]);
                }
            }
        }
    }
    let top = [cx, f64::from(base + h), cz];
    for _ in 0..3 {
        let a = c.range(0.0, 6.283);
        let (ex, ez) = polar(a, 2.5);
        c.line([cx, top[1] - 2.0, cz], [cx + ex, top[1] - 0.5, cz + ez], "minecraft:mangrove_log");
    }
    c.blob([top[0], top[1] + 0.8, top[2]], 3.3, 2.1, 3.3, L_MANGROVE, 0.2);
    true
}

// ---- open temperate country -------------------------------------------------------------------------------------

/// English oak, the field's lone giant: a short massive bole, heavy limbs out nearly level, a dome 15-18 across.
fn english_oak(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 1.0, SOIL, 1, 5) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(5, 7);
    foot(c, o, 1.0, "minecraft:oak_wood");
    for k in 0..h {
        c.disc(cx, o[1] + k, cz, 1.0, if k < 2 { "minecraft:oak_wood" } else { "minecraft:oak_log" }, k == 0);
    }
    let n = c.int(5, 7);
    let a0 = c.range(0.0, 6.283);
    for i in 0..n {
        let a = a0 + f64::from(i) * 6.283 / f64::from(n) + c.range(-0.3, 0.3);
        let len = c.range(5.0, 7.5);
        let (ex, ez) = polar(a, len);
        let y0 = f64::from(o[1] + h) - c.range(0.0, 2.0);
        let end = [cx + ex, y0 + len * c.range(0.25, 0.55), cz + ez];
        c.line([cx, y0, cz], end, "minecraft:oak_log");
        c.blob([end[0], end[1] + 1.0, end[2]], 3.4, 2.2, 3.4, L_OAK, 0.3);
    }
    c.blob([cx, f64::from(o[1] + h) + 3.0, cz], 5.0, 3.0, 5.0, L_OAK, 0.25);
    true
}

/// Lombardy poplars: a row of four to six narrow columns, 12-16 blocks high, along a field's edge or a stream, with
/// a clear gap of air between each column's leaves (trunks 4 apart; a column's leaves reach 1 out).
fn lombardy_poplars(c: &mut Canvas, o: [i32; 3]) -> bool {
    let n = c.int(4, 6);
    let dir = [[1, 0], [0, 1], [1, 1], [1, -1]][c.int(0, 3) as usize];
    let gap = 4;
    let mut grown = 0;
    for i in 0..n {
        let off = (i - n / 2) * gap;
        let (x, z) = (o[0] + dir[0] * off, o[2] + dir[1] * off);
        let Some((g, k)) = c.ground(x, o[1] + 2, z, 6) else { continue };
        if !matches!(k, Cell::Soil | Cell::Sand) {
            continue;
        }
        let p = [x, g + 1, z];
        if !matches!(c.at(p), Cell::Air | Cell::Plant) || !matches!(c.at([x, g + 3, z]), Cell::Air | Cell::Plant) {
            continue;
        }
        let h = c.int(12, 16);
        for k in 0..h {
            c.wood([x, g + 1 + k, z], "minecraft:oak_log", false);
        }
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        for k in 3..=h + 1 {
            let t = f64::from(k) / f64::from(h);
            let r = if (0.25..0.8).contains(&t) { 1.45 } else { 1.0 };
            c.blob([fx, f64::from(g + 1 + k) + 0.5, fz], r, 0.6, r, L_BIRCH, 0.15);
        }
        c.leaf([x, g + h + 3, z], L_BIRCH);
        grown += 1;
    }
    grown >= 2
}

/// European beech: a smooth grey bole (pale oak's bark), forking into a few upswept limbs under a great dome.
fn beech(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 1.0, SOIL, 2, 6) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(7, 9);
    foot(c, o, 1.0, "minecraft:pale_oak_wood");
    for k in 0..h {
        c.disc(cx, o[1] + k, cz, if k < 2 { 1.0 } else { 0.7 }, if k < 1 { "minecraft:pale_oak_wood" } else { "minecraft:pale_oak_log" }, k == 0);
    }
    let top = f64::from(o[1] + h);
    for i in 0..c.int(4, 5) {
        let a = f64::from(i) * 1.4 + c.range(0.0, 0.8);
        let (ex, ez) = polar(a, c.range(3.0, 4.5));
        let end = [cx + ex, top + c.range(3.0, 5.0), cz + ez];
        c.line([cx, top - 1.0, cz], end, "minecraft:pale_oak_log");
        c.blob(end, 3.0, 2.2, 3.0, L_OAK, 0.25);
    }
    let r = c.range(6.0, 7.0);
    c.blob([cx, top + 4.0, cz], r, 4.0, r, L_OAK, 0.2);
    true
}

/// Paper birch clump: three to five white stems from one foot, leaning apart, each with a narrow crown.
fn paper_birch(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 0.5, SOIL, 1, 4) {
        return false;
    }
    let (cx, cz) = centre(o);
    let n = c.int(3, 5);
    let a0 = c.range(0.0, 6.283);
    for i in 0..n {
        let a = a0 + f64::from(i) * 6.283 / f64::from(n) + c.range(-0.3, 0.3);
        let (bx, bz) = polar(a, 0.8);
        let (tx, tz) = polar(a, c.range(1.8, 3.0));
        let h = c.range(12.0, 16.0);
        let foot_p = [cx + bx, f64::from(o[1]), cz + bz];
        let Some((g, _)) = c.ground(foot_p[0].floor() as i32, o[1] + 1, foot_p[2].floor() as i32, 4) else { continue };
        let top = [cx + tx, f64::from(o[1]) + h, cz + tz];
        c.line([foot_p[0], f64::from(g + 1), foot_p[2]], top, "minecraft:birch_log");
        c.blob([top[0], top[1] - 1.0, top[2]], 2.3, 4.0, 2.3, L_BIRCH, 0.25);
    }
    true
}

// ---- dark woods, old growth ---------------------------------------------------------------------------------------

/// Ancient yew: a hollow, split bole (dark oak's bark), gnarled limbs twisting out low, a dense dark dome.
fn yew(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 2.0, SOIL, 2, 3) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(5, 7);
    let bark = "minecraft:dark_oak_wood";
    foot(c, o, 2.0, bark);
    let gap = c.range(0.0, 6.283);
    for k in 0..h {
        let r = 2.2 - 0.15 * f64::from(k);
        let n = r.ceil() as i32 + 1;
        for dz in -n..=n {
            for dx in -n..=n {
                let (ex, ez) = (f64::from(dx), f64::from(dz));
                let d = (ex * ex + ez * ez).sqrt();
                // the shell, hollow inside, split open on one side at the foot
                let split = k < 3 && ((ez.atan2(ex) - gap).rem_euclid(6.283) < 0.7);
                if d <= r + 0.5 && (d >= r - 0.9 || k >= h - 1) && !split {
                    c.wood([o[0] + dx, o[1] + k, o[2] + dz], bark, k == 0);
                }
            }
        }
    }
    let top = f64::from(o[1] + h);
    for i in 0..c.int(5, 6) {
        let a = f64::from(i) * 1.15 + c.range(0.0, 0.6);
        // a gnarled limb: out, kinking up and down
        let mut p = [cx, top - c.range(0.0, 2.0), cz];
        for _ in 0..3 {
            let (dx, dz) = polar(a + c.range(-0.5, 0.5), c.range(1.6, 2.6));
            let q = [p[0] + dx, p[1] + c.range(-0.5, 1.5), p[2] + dz];
            c.line(p, q, "minecraft:dark_oak_log");
            p = q;
        }
        c.blob([p[0], p[1] + 1.0, p[2]], 3.0, 2.0, 3.0, L_SPRUCE, 0.2);
    }
    c.blob([cx, top + 2.0, cz], 5.0, 3.0, 5.0, L_SPRUCE, 0.15);
    true
}

/// Giant sequoia: a vast red bole 7 across at its flared foot, bare for half its 42-54 blocks, then a narrow crown
/// of short branches.
fn sequoia(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 3.0, HARDY, 3, 6) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(42, 54);
    let bark = "minecraft:mangrove_wood";
    foot(c, o, 3.4, bark);
    for k in 0..h {
        let t = f64::from(k) / f64::from(h);
        let r = if k < 2 { 3.4 - 0.3 * f64::from(k) } else { 3.0 - 2.0 * t };
        c.disc(cx, o[1] + k, cz, r.max(0.6), bark, k == 0);
    }
    let bare = o[1] + (f64::from(h) * 0.5) as i32;
    let top = o[1] + h;
    let mut y = bare;
    while y < top {
        let t = f64::from(y - bare) / f64::from(top - bare);
        let reach = (1.0 - t) * 3.5 + 2.0;
        let r_trunk = 3.0 - 2.0 * f64::from(y - o[1]) / f64::from(h);
        for _ in 0..c.int(2, 3) {
            let a = c.range(0.0, 6.283);
            let (sx, sz) = polar(a, r_trunk);
            let (ex, ez) = polar(a, r_trunk + reach);
            let end = [cx + ex, f64::from(y) + c.range(-1.0, 1.0), cz + ez];
            c.line([cx + sx, f64::from(y), cz + sz], end, "minecraft:spruce_log");
            c.blob([end[0], end[1] + 0.5, end[2]], 2.2, 1.4, 2.2, L_SPRUCE, 0.25);
        }
        y += c.int(2, 3);
    }
    c.blob([cx, f64::from(top) + 1.0, cz], 2.0, 3.0, 2.0, L_SPRUCE, 0.2);
    true
}

/// Scots pine: a long bare trunk, its upper part the orange of stripped spruce, a flat-topped broken crown.
fn scots_pine(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 0.0, SOIL, 1, 8) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(14, 18);
    let lean = c.range(0.0, 6.283);
    let (lx, lz) = polar(lean, c.range(0.5, 2.0));
    let mid = [cx + lx * 0.3, f64::from(o[1]) + f64::from(h) * 0.55, cz + lz * 0.3];
    let top = [cx + lx, f64::from(o[1] + h), cz + lz];
    c.line([cx, f64::from(o[1]), cz], mid, "minecraft:spruce_log");
    c.line(mid, top, "minecraft:stripped_spruce_log");
    for i in 0..c.int(2, 4) {
        let a = f64::from(i) * 2.1 + c.range(0.0, 1.0);
        let (ex, ez) = polar(a, c.range(1.5, 3.0));
        let end = [top[0] + ex, top[1] - c.range(0.0, 3.0), top[2] + ez];
        c.line([top[0], end[1] - 1.0, top[2]], end, "minecraft:stripped_spruce_log");
        let (rx, rz) = (c.range(2.5, 3.5), c.range(2.5, 3.5));
        c.blob([end[0], end[1] + 0.5, end[2]], rx, 1.1, rz, L_SPRUCE, 0.3);
    }
    c.blob([top[0], top[1] + 0.8, top[2]], 3.0, 1.2, 3.0, L_SPRUCE, 0.3);
    true
}

// ---- exposed country -----------------------------------------------------------------------------------------------

/// The way the wind blows at o (an angle): away from the nearest open water within 16 blocks (off the sea), else
/// the tree's own.
fn downwind(c: &mut Canvas, o: [i32; 3]) -> f64 {
    match towards_water(c, o, 16) {
        Some(a) => a + std::f64::consts::PI,
        None => c.range(0.0, 6.283),
    }
}

/// Monterey cypress: a gnarled trunk, two across at its foot, leaning off the sea wind and splitting into several
/// limbs thrown downwind, under a flat table crown in two or three layers, sheared off upwind and streaming away from
/// the sea: wider than tall, and plainly one-sided.
fn monterey_cypress(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 0.5, HARDY, 1, 3) {
        return false;
    }
    let (cx, cz) = centre(o);
    let wind = downwind(c, o);
    let (wx, wz) = polar(wind, 1.0);
    let bark = "minecraft:spruce_wood";
    // the foot: two across, two high
    for k in 0..2 {
        c.wood([o[0], o[1] + k, o[2]], bark, false);
        c.wood([o[0] + wx.round() as i32, o[1] + k, o[2] + wz.round() as i32], bark, false);
    }
    // the trunk: a kinked lean downwind
    let h = f64::from(c.int(4, 5));
    let knee = [cx + wx - wz * 0.8, f64::from(o[1]) + h * 0.5, cz + wz + wx * 0.8];
    let fork = [cx + wx * 2.2, f64::from(o[1]) + h, cz + wz * 2.2];
    c.line([cx, f64::from(o[1]) + 1.0, cz], knee, bark);
    c.line(knee, fork, bark);
    // the limbs: out downwind and to the sides, nearly level
    let n = c.int(4, 5);
    let mut ends = Vec::new();
    for i in 0..n {
        let side = (f64::from(i) / f64::from(n - 1) - 0.5) * 2.4;
        let a = wind + side + c.range(-0.2, 0.2);
        let (ex, ez) = polar(a, c.range(3.0, 5.0));
        let end = [fork[0] + ex, fork[1] + c.range(0.5, 2.0), fork[2] + ez];
        c.line(fork, end, "minecraft:spruce_log");
        ends.push(end);
    }
    // the table: layers of flat foliage, each an ellipse thrown downwind and cut short on its windward side
    let top = fork[1] + 2.0;
    let layers = c.int(2, 3);
    for l in 0..layers {
        let y = top as i32 - 1 + l * 2 - (layers - 2);
        let len = c.range(6.5, 7.5) - f64::from(l) * 1.2;
        let wide = c.range(4.5, 5.5) - f64::from(l) * 0.9;
        let off = 3.0 + f64::from(l) * 1.0;
        let mid = [fork[0] + wx * off, fork[2] + wz * off];
        let m = len.ceil() as i32 + 1;
        for dz in -m..=m {
            for dx in -m..=m {
                let (x, z) = (mid[0].floor() as i32 + dx, mid[1].floor() as i32 + dz);
                let (ex, ez) = (f64::from(x) + 0.5 - mid[0], f64::from(z) + 0.5 - mid[1]);
                let along = ex * wx + ez * wz;
                let across = -ex * wz + ez * wx;
                let la = if along < 0.0 { len * 0.45 } else { len };
                let r = (along / la).powi(2) + (across / wide).powi(2);
                if r > 1.0 {
                    continue;
                }
                // (two thick, the layers stacked with no gap between: one solid table; only its rim ragged)
                if r > 0.8 && c.chance(0.3) {
                    c.leaf([x, y, z], L_SPRUCE);
                    continue;
                }
                c.leaf([x, y, z], L_SPRUCE);
                c.leaf([x, y + 1, z], L_SPRUCE);
            }
        }
    }
    for e in ends {
        c.blob([e[0], e[1] + 0.5, e[2]], 1.6, 0.7, 1.6, L_SPRUCE, 0.2);
    }
    true
}

/// Bristlecone pine: squat and gnarled, about as wide as tall. A twisted 2x2 trunk, its dead half bleached white
/// (stripped birch wood) the whole way up; a living leader and one living limb on the other side, each under a dense tuft; a
/// big bleached dead limb ending in a spike, and a dead spike from the crown. Every part a clear mass, all joined.
fn bristlecone(c: &mut Canvas, o: [i32; 3]) -> bool {
    // (fairly flat ground: no footing hung down a ledge)
    if !footing(c, o, 1.0, HARDY, 1, 3) {
        return false;
    }

    let live = c.range(0.0, 6.283);
    let (lx, lz) = polar(live, 1.0);
    let bark = "minecraft:spruce_wood";
    let bone = "minecraft:stripped_birch_wood";
    // the trunk: 2x2, stepping one block aside once (the twist); the two columns away from the living side bleached
    let h = c.int(5, 6);
    let step = c.int(2, h - 2);
    let (sx, sz) = (if lx > 0.0 { -1 } else { 1 }, if lz > 0.0 { 1 } else { -1 });
    let mut base = [o[0], o[2]];
    for k in 0..h {
        if k == step {
            base = [base[0] + sx, base[1] + sz];
        }
        for (ox, oz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (x, z) = (base[0] + ox, base[1] + oz);
            let side = (f64::from(x) + 0.5 - (f64::from(base[0]) + 1.0)) * lx + (f64::from(z) + 0.5 - (f64::from(base[1]) + 1.0)) * lz;
            let b = if side < 0.0 && k >= 1 { bone } else { bark };
            c.wood([x, o[1] + k, z], b, k == 0);
            // (its foot on uneven ground: down at most 2)
            if k == 0 {
                for d in 1..=2 {
                    if matches!(c.at([x, o[1] - d, z]), Cell::Air | Cell::Plant | Cell::Water) {
                        c.wood([x, o[1] - d, z], bark, false);
                    } else {
                        break;
                    }
                }
            }
        }
    }
    let top = [f64::from(base[0]) + 1.0, f64::from(o[1] + h) - 0.5, f64::from(base[1]) + 1.0];
    // the living leader, up and a little to the living side, under its tuft
    let leader = [top[0] + lx * 1.5, top[1] + f64::from(c.int(2, 3)), top[2] + lz * 1.5];
    c.line([top[0] + lx * 0.5, top[1] - 1.0, top[2] + lz * 0.5], leader, "minecraft:spruce_log");
    c.blob([leader[0], leader[1] + 0.8, leader[2]], 2.6, 1.2, 2.6, L_SPRUCE, 0.1);
    // a living limb out low on the living side, under a smaller tuft
    let a = live + c.range(-0.7, 0.7);
    let (ex, ez) = polar(a, c.range(3.5, 4.5));
    let limb = [top[0] + ex, top[1] - 1.0 + c.range(0.5, 1.5), top[2] + ez];
    c.line([top[0], top[1] - 2.0, top[2]], limb, "minecraft:spruce_log");
    c.blob([limb[0], limb[1] + 0.8, limb[2]], 2.2, 1.1, 2.2, L_SPRUCE, 0.1);
    // the dead limb: bleached, out the other way and up, ending in a spike
    let a = live + std::f64::consts::PI + c.range(-0.6, 0.6);
    let (ex, ez) = polar(a, c.range(3.0, 4.0));
    let end = [top[0] + ex, top[1] + c.range(1.0, 2.0), top[2] + ez];
    c.line([top[0], top[1] - 1.5, top[2]], end, bone);
    // (thick: a second course under it)
    c.line([top[0], top[1] - 2.5, top[2]], [end[0], end[1] - 1.0, end[2]], bone);
    let up = c.range(1.5, 2.5);
    c.line(end, [end[0] + ex * 0.1, end[1] + up, end[2] + ez * 0.1], "minecraft:stripped_birch_log");
    // a dead spike from the crown, on the dead side
    let (dx, dz) = polar(live + std::f64::consts::PI, 0.8);
    let up = c.range(2.0, 3.0);
    c.line([top[0] + dx, top[1], top[2] + dz], [top[0] + dx * 1.5, top[1] + up, top[2] + dz * 1.5], "minecraft:stripped_birch_log");
    true
}

/// A Joshua tree's tuft on an arm's tip t: small, so the wood shows. A plus of leaves just over the tip, and now
/// and then a leaf on a diagonal.
fn spiky(c: &mut Canvas, t: [i32; 3]) {
    let (x, y, z) = (t[0], t[1] + 1, t[2]);
    for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
        c.leaf([x + dx, y, z + dz], L_JUNGLE);
    }
    for (dx, dz) in [(1, 1), (-1, -1), (1, -1), (-1, 1)] {
        if c.chance(0.15) {
            c.leaf([x + dx, y, z + dz], L_JUNGLE);
        }
    }
}

/// A bare log arm's blocks from a to b: a staircase out and up (one over, one up) until it is over b, then
/// straight up to it.
fn arm(a: [i32; 3], b: [i32; 3], out: &mut Vec<[i32; 3]>) {
    let mut p = a;
    while p[0] != b[0] || p[2] != b[2] {
        if p[0] != b[0] && (p[2] == b[2] || (b[0] - p[0]).abs() >= (b[2] - p[2]).abs()) {
            p[0] += (b[0] - p[0]).signum();
        } else {
            p[2] += (b[2] - p[2]).signum();
        }
        out.push(p);
        if p[1] < b[1] {
            p[1] += 1;
            out.push(p);
        }
    }
    while p[1] < b[1] {
        p[1] += 1;
        out.push(p);
    }
}

/// Joshua tree: a candelabra on the sand. A bare upright trunk of 4 forks into 2 (sometimes 3) bare log arms, each
/// out 2 and up 1; most fork once more into two arms that step out and rise 3, the last of it straight up (an arm
/// that doesn't fork goes straight up 2). Each tip carries a small tuft, a plus of leaves. 9 high every
/// time, its crown about as wide as it is tall. Its whole frame must be clear (no arm cut by a dune), or it isn't
/// built here.
fn joshua(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 0.0, HARDY, 1, 5) {
        return false;
    }
    let t = 4;
    let top = [o[0], o[1] + t - 1, o[2]];
    // each first arm climbs 1 to its fork, each fork arm 3 more (the last 1 or 2 straight up), the tuft one over
    // that: 9 high to the tufts
    let mid_y = top[1] + 1;
    let tip_y = mid_y + 3;
    let n = if c.chance(0.2) { 3 } else { 2 };
    let a0 = c.range(0.0, 6.283);
    let mut frame: Vec<[i32; 3]> = Vec::new();
    let mut tips: Vec<[i32; 3]> = Vec::new();
    for i in 0..n {
        let a = a0 + f64::from(i) * 6.283 / f64::from(n) + c.range(-0.25, 0.25);
        // the first arm: out 2 and up 1
        let (dx, dz) = polar(a, 2.0);
        let q = [top[0] + dx.round() as i32, mid_y, top[2] + dz.round() as i32];
        arm(top, q, &mut frame);
        let left = n - i - 1;
        let fork = c.chance(if n == 3 { 0.35 } else { 0.9 }) || tips.len() + 1 + 2 * left as usize <= 3;
        if fork {
            for s in [-1.0, 1.0] {
                let (ex, ez) = polar(a + s, 2.0);
                let r = [q[0] + ex.round() as i32, tip_y, q[2] + ez.round() as i32];
                arm(q, r, &mut frame);
                tips.push(r);
            }
        } else {
            let r = [q[0], tip_y - 1, q[2]];
            arm(q, r, &mut frame);
            tips.push(r);
        }
    }
    for p in &frame {
        if !matches!(c.at(*p), Cell::Air | Cell::Plant | Cell::Leaves) {
            return false;
        }
    }
    for k in 0..t {
        c.wood([o[0], o[1] + k, o[2]], "minecraft:spruce_wood", false);
    }
    for p in frame {
        c.wood(p, "minecraft:spruce_log", false);
    }
    for p in &tips {
        spiky(c, *p);
    }
    true
}

// ---- cherry ---------------------------------------------------------------------------------------------------

/// Weeping cherry: a short trunk, arching branches, a pink dome trailing curtains of blossom to the ground.
fn weeping_cherry(c: &mut Canvas, o: [i32; 3]) -> bool {
    if !footing(c, o, 0.5, SOIL, 1, 4) {
        return false;
    }
    let (cx, cz) = centre(o);
    let h = c.int(4, 5);
    let top = [cx, f64::from(o[1] + h), cz];
    c.line([cx, f64::from(o[1]), cz], top, "minecraft:cherry_log");
    let n = c.int(4, 6);
    let a0 = c.range(0.0, 6.283);
    let mut ends = Vec::new();
    for i in 0..n {
        let a = a0 + f64::from(i) * 6.283 / f64::from(n);
        let (mx, mz) = polar(a, c.range(2.0, 2.8));
        let (ex, ez) = polar(a, c.range(3.5, 4.5));
        let mid = [cx + mx, top[1] + 1.5, cz + mz];
        let end = [cx + ex, top[1] + 0.5, cz + ez];
        c.line([cx, top[1] - 1.0, cz], mid, "minecraft:cherry_log");
        c.line(mid, end, "minecraft:cherry_log");
        ends.push(end);
    }
    c.blob([cx, top[1] + 1.5, cz], 4.5, 2.0, 4.5, L_CHERRY, 0.2);
    for end in ends {
        c.blob([end[0], end[1] + 0.5, end[2]], 2.0, 1.2, 2.0, L_CHERRY, 0.25);
    }
    // the curtains of blossom
    let n = 6;
    for dz in -n..=n {
        for dx in -n..=n {
            let d = f64::from(dx * dx + dz * dz).sqrt();
            if !(3.2..=5.6).contains(&d) || !c.chance(0.65) {
                continue;
            }
            let (x, z) = (o[0] + dx, o[2] + dz);
            let mut y = top[1] as i32 + 3;
            while y > o[1] && !c.plan.contains_key(&[x, y, z]) {
                y -= 1;
            }
            if y <= o[1] {
                continue;
            }
            let len = c.int(2, (y - o[1]).max(2));
            c.strand([x, y - 1, z], len, L_CHERRY);
        }
    }
    true
}
