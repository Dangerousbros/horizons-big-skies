//! James's own world drawn off the game: a piece of his save (tools/save_scene.py) made into the stand-in world, block
//! by block near the camera and four blocks a cell out to the far map's reach, its water map and far map made from
//! the same blocks as the game's chunks would give them, and the mod's passes drawn over it from the places named in
//! a views file. Skipped unless both are given:
//!
//!   WILDS_SAVED_SCENE=<a file from tools/save_scene.py> WILDS_SAVED_VIEWS=<views file> cargo test ... saved_places
//!
//! A views file has a line a picture: `name eye_x eye_y eye_z look_x look_y look_z [seconds]`. Names starting `walk`
//! are one walk: their water map is made again only once the camera is 12 blocks from where it was last made, as the
//! game's is. The pictures go to `target/scenes/saved-<name>.png` (and the walk's side by side, `saved-walk.png`).
//!
//! What it isn't: there is no Ranges here (no current but the water's own downhill run, no falls but those found in
//! the blocks), no plants but blocks, and the game's fog is left out.
use super::*;
use crate::scan::{self, World};
use crate::water::Read;

mod more_kind {
    pub const SNOW: f32 = 10.0;
    pub const LILY: f32 = 11.0;
}

/// A column of the save: its water's tint (the biome's) and its blocks from `y0` up, palette ids.
struct Col {
    tint: [f32; 3],
    blocks: Vec<u16>,
}

struct Saved {
    near: [i32; 3],
    far: [i32; 4],
    y0: i32,
    names: Vec<String>,
    classes: Vec<u8>,
    near_cols: Vec<Option<Col>>,
    far_cols: Vec<Option<Col>>,
    /// How each state is drawn: the kind of its top and of its sides (None: not a block drawn), its water's height
    /// over its block (None: no water), and whether it is a full block light can't pass.
    looks: Vec<Look>,
    /// Whether the near square is drawn all the way down (WILDS_SAVED_DEEP: the caves under it, however deep), not
    /// only as deep as the land round a column shows.
    deep: bool,
}

/// The light a block gives, as the game's are (0 none): lava, a torch, glowstone, a lantern and the like.
fn glow_of(state: &str) -> u8 {
    let name = state.split('[').next().unwrap_or(state).trim_start_matches("minecraft:");
    match name {
        "lava" | "glowstone" | "lantern" | "sea_lantern" | "shroomlight" | "jack_o_lantern" | "campfire" | "fire" | "beacon" | "froglight" | "ochre_froglight" | "verdant_froglight" | "pearlescent_froglight" | "redstone_lamp" => 15,
        "torch" | "wall_torch" | "end_rod" => 14,
        "soul_torch" | "soul_wall_torch" | "soul_lantern" | "soul_campfire" | "soul_fire" => 10,
        "glow_lichen" => 7,
        "magma_block" => 3,
        _ => 0,
    }
}

/// The light through a saved world's near square (`Saved::sky_light`), 0 to 15 a block.
struct SkyLight {
    origin: [i32; 3],
    side: i32,
    height: i32,
    levels: Vec<u8>,
}

impl SkyLight {
    /// How far out of the light a face toward block `p` is drawn: by the game's light curve at full day (a level's
    /// share of the light, `f / (4 - 3f)`) over a dark cave's least; 0 past the square, and over it.
    fn dark(&self, [x, y, z]: [i32; 3]) -> f32 {
        let (i, b, j) = (x - self.origin[0], y - self.origin[1], z - self.origin[2]);
        if !(0..self.side).contains(&i) || !(0..self.side).contains(&j) || b >= self.height {
            return 0.0;
        }
        let level = if b < 0 { 0 } else { self.levels[((b * self.side + j) * self.side + i) as usize] };
        let f = f32::from(level) / 15.0;
        1.0 - (0.03 + 0.97 * f / (4.0 - 3.0 * f))
    }
}

#[derive(Clone, Copy)]
struct Look {
    top: Option<f32>,
    side: f32,
    water: Option<f32>,
    /// The water's amount is a source's (it weighs more in its corners' height, as the game's does).
    source: bool,
    opaque: bool,
    leaves: bool,
    lily: bool,
    /// A waterlogged block's own shape in its water (its corners in the block, 0 to 1, and its kind), roughly.
    inner: Option<([f32; 3], [f32; 3], f32)>,
}

/// What nothing collides with, by name (the game's facts aren't here): plants, a thin snow, torches.
const NO_COLLISION: [&str; 46] = [
    "short_grass", "tall_grass", "fern", "large_fern", "dead_bush", "seagrass", "tall_seagrass", "kelp", "kelp_plant",
    "vine", "glow_lichen", "torch", "wall_torch", "sugar_cane", "sweet_berry_bush", "brown_mushroom", "red_mushroom",
    "hanging_roots", "cave_vines", "cave_vines_plant", "pink_petals", "leaf_litter", "wildflowers", "bush",
    "firefly_bush", "short_dry_grass", "tall_dry_grass", "dandelion", "poppy", "blue_orchid", "allium", "azure_bluet",
    "oxeye_daisy", "cornflower", "lily_of_the_valley", "sunflower", "lilac", "rose_bush", "peony", "torchflower",
    "open_eyeblossom", "closed_eyeblossom", "cactus_flower", "small_dripleaf", "spore_blossom", "rail",
];

/// A state's class, as the game's facts would give it (`scan::classify`), from its text alone.
fn class_of(state: &str) -> u8 {
    let (name, props) = state.split_once('[').map_or((state, ""), |(n, p)| (n, p.trim_end_matches(']')));
    let path = name.rsplit(':').next().unwrap_or(name);
    let prop = |k: &str| props.split(',').find_map(|kv| kv.strip_prefix(k)?.strip_prefix('='));
    let air = matches!(path, "air" | "cave_air" | "void_air");
    let water = match path {
        "water" => Some(prop("level").is_none_or(|l| l == "0")),
        "bubble_column" | "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant" => Some(true),
        _ if prop("waterlogged") == Some("true") => Some(true),
        _ => None,
    };
    let thin_snow = path == "snow" && prop("layers").is_none_or(|l| l == "1");
    let collides = !(NO_COLLISION.contains(&path) || path.ends_with("_tulip") || path.ends_with("_sapling") || thin_snow);
    scan::classify(name, air, water, path == "lava", collides)
}

fn look_of(state: &str, class: u8) -> Look {
    let (name, props) = state.split_once('[').map_or((state, ""), |(n, p)| (n, p.trim_end_matches(']')));
    let path = name.rsplit(':').next().unwrap_or(name);
    let level = props.split(',').find_map(|kv| kv.strip_prefix("level=")).and_then(|l| l.parse::<u32>().ok());
    let none = Look { top: None, side: kind::ROCK, water: None, source: false, opaque: false, leaves: false, lily: false, inner: None };
    if scan::class::is_water(class) {
        // (the game's: a source's or a falling column's water 8/9 of its block, a running one's less as it spreads)
        let amount = match (path, level) {
            ("water", Some(l)) if l > 0 && l < 8 => 8 - l,
            _ => 8,
        };
        let solid = !matches!(path, "water" | "bubble_column" | "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant");
        if solid {
            // (a waterlogged block: a source's water, as the game draws it, and the block in it, roughly its shape)
            let prop = |k: &str| props.split(',').find_map(|kv| kv.strip_prefix(k)?.strip_prefix('='));
            let wood = ["oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "cherry", "pale_oak", "bamboo", "crimson", "warped"]
                .iter()
                .any(|w| path.starts_with(w));
            let k = if wood { kind::DIRT } else { kind::ROCK };
            let shape = if path.ends_with("_slab") {
                if prop("type") == Some("top") { ([0.0, 0.5, 0.0], [1.0, 1.0, 1.0]) } else { ([0.0, 0.0, 0.0], [1.0, 0.5, 1.0]) }
            } else if path.ends_with("_stairs") {
                if prop("half") == Some("top") { ([0.0, 0.5, 0.0], [1.0, 1.0, 1.0]) } else { ([0.0, 0.0, 0.0], [1.0, 0.5, 1.0]) }
            } else if path.ends_with("_trapdoor") {
                if prop("half") == Some("top") { ([0.0, 0.8125, 0.0], [1.0, 1.0, 1.0]) } else { ([0.0, 0.0, 0.0], [1.0, 0.1875, 1.0]) }
            } else if path.ends_with("_fence") || path.ends_with("_wall") || path.ends_with("_pane") || path.ends_with("_bars") || path == "chain" {
                ([0.375, 0.0, 0.375], [0.625, 1.0, 0.625])
            } else if path.contains("chest") {
                ([0.0625, 0.0, 0.0625], [0.9375, 0.875, 0.9375])
            } else {
                ([0.3, 0.0, 0.3], [0.7, 0.5, 0.7])
            };
            return Look { water: Some(8.0 / 9.0), source: true, inner: Some((shape.0, shape.1, k)), ..none };
        }
        return Look { water: Some(amount as f32 / 9.0), source: amount == 8 && level.is_none_or(|l| l == 0), ..none };
    }
    if class == scan::class::AIR || class == scan::class::PLANT || class == scan::class::FLOWER {
        return none;
    }
    if path == "lily_pad" {
        return Look { top: Some(more_kind::LILY), lily: true, ..none };
    }
    if scan::class::is_leaves(class) {
        return Look { top: Some(kind::LEAVES), side: kind::LEAVES, leaves: true, ..none };
    }
    let k = match path {
        "grass_block" | "moss_block" => kind::LAWN,
        "dirt" | "coarse_dirt" | "rooted_dirt" | "podzol" | "farmland" | "dirt_path" | "mycelium" => kind::DIRT,
        p if p.contains("sand") => kind::SAND,
        "mud" | "clay" | "mangrove_roots" | "muddy_mangrove_roots" => kind::MUD,
        "snow_block" | "snow" | "powder_snow" | "ice" | "packed_ice" | "blue_ice" => more_kind::SNOW,
        p if p.ends_with("_log") || p.ends_with("_wood") => kind::DIRT,
        _ => kind::ROCK,
    };
    let side = if k == kind::LAWN { kind::DIRT } else { k };
    let thin = path == "snow";
    Look { top: Some(k), side, opaque: !thin, ..none }
}

impl Saved {
    fn load(path: &str) -> Self {
        let text = std::fs::read_to_string(path).unwrap();
        let mut lines = text.lines();
        let head: Vec<i32> = lines.next().unwrap().split(' ').skip(1).map(|v| v.parse().unwrap()).collect();
        let count: usize = lines.next().unwrap().strip_prefix("palette ").unwrap().parse().unwrap();
        let names: Vec<String> = (0..count).map(|_| lines.next().unwrap().to_owned()).collect();
        let classes: Vec<u8> = names.iter().map(|n| class_of(n)).collect();
        let looks = names.iter().zip(&classes).map(|(n, c)| look_of(n, *c)).collect();
        let col = |l: &str| -> Option<Col> {
            if l == "-" {
                return None;
            }
            let mut parts = l.split(' ');
            let rgb = u32::from_str_radix(parts.next().unwrap(), 16).unwrap();
            let tint = [(rgb >> 16 & 0xFF) as f32 / 255.0, (rgb >> 8 & 0xFF) as f32 / 255.0, (rgb & 0xFF) as f32 / 255.0];
            let mut blocks = Vec::new();
            for run in parts {
                let (id, n) = run.split_once('*').map_or((run, 1), |(id, n)| (id, n.parse().unwrap()));
                let id: u16 = id.parse().unwrap();
                blocks.extend(std::iter::repeat_n(id, n));
            }
            Some(Col { tint, blocks })
        };
        let near_n = (head[2] * head[2]) as usize;
        let near_cols: Vec<Option<Col>> = lines.by_ref().take(near_n).map(col).collect();
        let far_cols: Vec<Option<Col>> = lines.map(col).collect();
        assert_eq!(far_cols.len(), (head[5] * head[5]) as usize);
        let deep = std::env::var_os("WILDS_SAVED_DEEP").is_some();
        Self { near: [head[0], head[1], head[2]], far: [head[3], head[4], head[5], head[6]], y0: head[7], names, classes, near_cols, far_cols, looks, deep }
    }

    fn in_near(&self, [x, z]: [i32; 2]) -> bool {
        let [x0, z0, n] = self.near;
        (x0..x0 + n).contains(&x) && (z0..z0 + n).contains(&z)
    }

    /// The column at x z: the near square's own, or past it the far lattice's column of its cell.
    fn col(&self, [x, z]: [i32; 2]) -> Option<&Col> {
        let [x0, z0, n] = self.near;
        if self.in_near([x, z]) {
            return self.near_cols[((z - z0) * n + x - x0) as usize].as_ref();
        }
        let [fx, fz, side, cell] = self.far;
        let (i, j) = ((x - fx).div_euclid(cell), (z - fz).div_euclid(cell));
        if !(0..side).contains(&i) || !(0..side).contains(&j) {
            return None;
        }
        self.far_cols[(j * side + i) as usize].as_ref()
    }

    fn id(&self, [x, y, z]: [i32; 3]) -> u16 {
        self.col([x, z]).and_then(|c| c.blocks.get(usize::try_from(y - self.y0).ok()?)).copied().unwrap_or(0)
    }

    fn tint(&self, [x, z]: [i32; 2]) -> [f32; 3] {
        self.col([x, z]).map_or(crate::water::PLAIN_TINT, |c| c.tint)
    }

    /// The height of the water's surface at corner x z of the blocks round it at y, as the game's is: 1 if any of
    /// them has water over it, else the mean of theirs (a source's counted ten times).
    fn corner(&self, x: i32, y: i32, z: i32) -> f32 {
        let (mut sum, mut weight) = (0.0, 0.0);
        for (dx, dz) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
            let at = [x + dx, y, z + dz];
            let look = self.looks[usize::from(self.id(at))];
            let Some(h) = look.water else { continue };
            if self.looks[usize::from(self.id([at[0], y + 1, at[2]]))].water.is_some() {
                return 1.0;
            }
            let w = if look.source { 10.0 } else { 1.0 };
            sum += h * w;
            weight += w;
        }
        if weight > 0.0 { sum / weight } else { 0.0 }
    }

    /// The light through the near square, block by block, as the game spreads it (a save keeps its light, but not
    /// one `save_scene.py` reads): the sky's, 15 straight down through the open blocks from the sky, a block of water
    /// or leaves taking 1 off it, and from there out into the blocks beside, 1 less each block; and a torch's, lava's
    /// and the like (`glow_of`), spread the same way from the block giving it. Each block the more of the two.
    fn sky_light(&self) -> SkyLight {
        let [x0, z0, n] = self.near;
        let h = self.near_cols.iter().flatten().map(|c| c.blocks.len() as i32).max().unwrap_or(0) + 1;
        let index = |i: i32, y: i32, j: i32| ((y * n + j) * n + i) as usize;
        // (what a block takes off the light passing through it: None, all of it)
        let loss = |i: i32, y: i32, j: i32| {
            let l = self.looks[usize::from(self.id([x0 + i, self.y0 + y, z0 + j]))];
            if l.opaque { None } else if l.water.is_some() || l.leaves { Some(1u8) } else { Some(0) }
        };
        let mut levels = vec![0u8; (n * n * h) as usize];
        let mut queue = std::collections::VecDeque::new();
        for j in 0..n {
            for i in 0..n {
                let mut level = 15u8;
                for y in (0..h).rev() {
                    let Some(l) = loss(i, y, j) else { break };
                    level = level.saturating_sub(l);
                    if level == 0 {
                        break;
                    }
                    levels[index(i, y, j)] = level;
                    queue.push_back((i, y, j));
                }
            }
        }
        while let Some((i, y, j)) = queue.pop_front() {
            let level = levels[index(i, y, j)];
            for (di, dy, dj) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                let (a, b, c) = (i + di, y + dy, j + dj);
                if !(0..n).contains(&a) || !(0..h).contains(&b) || !(0..n).contains(&c) {
                    continue;
                }
                let Some(l) = loss(a, b, c) else { continue };
                let next = level.saturating_sub(l.max(1));
                if next > levels[index(a, b, c)] {
                    levels[index(a, b, c)] = next;
                    queue.push_back((a, b, c));
                }
            }
        }
        // the blocks' own light
        let mut glow = vec![0u8; (n * n * h) as usize];
        for j in 0..n {
            for i in 0..n {
                for y in 0..h {
                    let level = glow_of(&self.names[usize::from(self.id([x0 + i, self.y0 + y, z0 + j]))]);
                    if level > 0 {
                        glow[index(i, y, j)] = level;
                        queue.push_back((i, y, j));
                    }
                }
            }
        }
        while let Some((i, y, j)) = queue.pop_front() {
            let level = glow[index(i, y, j)];
            for (di, dy, dj) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                let (a, b, c) = (i + di, y + dy, j + dj);
                if !(0..n).contains(&a) || !(0..h).contains(&b) || !(0..n).contains(&c) {
                    continue;
                }
                let Some(l) = loss(a, b, c) else { continue };
                let next = level.saturating_sub(l.max(1));
                if next > glow[index(a, b, c)] {
                    glow[index(a, b, c)] = next;
                    queue.push_back((a, b, c));
                }
            }
        }
        levels.iter_mut().zip(&glow).for_each(|(l, g)| *l = (*l).max(*g));
        SkyLight { origin: [x0, self.y0, z0], side: n, height: h, levels }
    }

    /// The near square, block by block: each block's faces open to what isn't a full block, its water's surface
    /// sloped as the game's, a lily pad flat on the water. Under the land only as deep as a column's lowest
    /// neighbour shows. Each face lit by the sky's light in the block it faces (`sky_light`).
    fn near_scene(&self, s: &mut Scene) {
        let [x0, z0, n] = self.near;
        let height = |x: i32, z: i32| self.col([x, z]).map_or(0, |c| c.blocks.len() as i32);
        let look = |p: [i32; 3]| self.looks[usize::from(self.id(p))];
        let sky = self.sky_light();
        for z in z0..z0 + n {
            for x in x0..x0 + n {
                let Some(col) = self.col([x, z]) else { continue };
                let mut low = col.blocks.len() as i32;
                for (dx, dz) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    low = low.min(height(x + dx, z + dz));
                }
                // (down to its lowest neighbour's top, and 16 under its own: a cliff's face, an overhang's walls; and
                // to the lowest gap within 24 of its top, so the water under a thick ledge and the ledge's underside
                // are drawn, as the game draws them)
                let len = col.blocks.len() as i32;
                let mut from = if self.deep { 0 } else { (low - 6).min(len - 16).max(0) };
                for yi in (len - 24).max(0)..len {
                    let it = self.looks[usize::from(col.blocks[yi as usize])];
                    if !it.opaque || it.water.is_some() {
                        from = from.min(yi - 2).max(0);
                        break;
                    }
                }
                for yi in from..col.blocks.len() as i32 {
                    let y = self.y0 + yi;
                    let me = self.looks[usize::from(col.blocks[yi as usize])];
                    let (fx, fy, fz) = (x as f32, y as f32, z as f32);
                    if me.water.is_some() {
                        let above = look([x, y + 1, z]);
                        let c = [self.corner(x, y, z), self.corner(x + 1, y, z), self.corner(x + 1, y, z + 1), self.corner(x, y, z + 1)];
                        s.dark = sky.dark([x, y, z]).min(sky.dark([x, y + 1, z]));
                        if above.water.is_none() {
                            s.quad([[fx, fy + c[0], fz], [fx + 1.0, fy + c[1], fz], [fx + 1.0, fy + c[2], fz + 1.0], [fx, fy + c[3], fz + 1.0]], kind::WATER);
                        }
                        // (its sides open to the air, as high as its surface there)
                        for (dx, dz, a, b) in [(1, 0, 1, 2), (-1, 0, 0, 3), (0, 1, 3, 2), (0, -1, 0, 1)] {
                            let them = look([x + dx, y, z + dz]);
                            if them.water.is_some() || them.opaque {
                                continue;
                            }
                            let corner = |k: usize| match k {
                                0 => [fx, fz],
                                1 => [fx + 1.0, fz],
                                2 => [fx + 1.0, fz + 1.0],
                                _ => [fx, fz + 1.0],
                            };
                            let (ca, cb) = (corner(a), corner(b));
                            s.dark = sky.dark([x + dx, y, z + dz]).min(sky.dark([x, y, z]));
                            s.quad([[ca[0], fy, ca[1]], [cb[0], fy, cb[1]], [cb[0], fy + c[b], cb[1]], [ca[0], fy + c[a], ca[1]]], kind::WATER);
                        }
                        if look([x, y - 1, z]).top.is_none() && look([x, y - 1, z]).water.is_none() {
                            s.dark = sky.dark([x, y - 1, z]);
                            s.floor([fx, fx + 1.0], [fz, fz + 1.0], fy, kind::WATER);
                        }
                        if let Some((lo, hi, k)) = me.inner {
                            s.dark = sky.dark([x, y, z]);
                            s.cube([fx + lo[0], fy + lo[1], fz + lo[2]], [fx + hi[0], fy + hi[1], fz + hi[2]], k);
                        }
                        continue;
                    }
                    let Some(top) = me.top else { continue };
                    if me.lily {
                        s.dark = sky.dark([x, y, z]);
                        s.floor([fx + 0.03, fx + 0.97], [fz + 0.03, fz + 0.97], fy + 0.015, top);
                        continue;
                    }
                    let open = |them: Look| !them.opaque && !(me.leaves && them.leaves);
                    if open(look([x, y + 1, z])) {
                        s.dark = sky.dark([x, y + 1, z]);
                        s.floor([fx, fx + 1.0], [fz, fz + 1.0], fy + 1.0, top);
                    }
                    if open(look([x, y - 1, z])) {
                        s.dark = sky.dark([x, y - 1, z]);
                        s.floor([fx, fx + 1.0], [fz, fz + 1.0], fy, me.side);
                    }
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        if !open(look([x + dx, y, z + dz])) {
                            continue;
                        }
                        let (ax, az, bx, bz) = match (dx, dz) {
                            (1, 0) => (fx + 1.0, fz, fx + 1.0, fz + 1.0),
                            (-1, 0) => (fx, fz, fx, fz + 1.0),
                            (0, 1) => (fx, fz + 1.0, fx + 1.0, fz + 1.0),
                            _ => (fx, fz, fx + 1.0, fz),
                        };
                        s.dark = sky.dark([x + dx, y, z + dz]);
                        s.quad([[ax, fy, az], [bx, fy, bz], [bx, fy + 1.0, bz], [ax, fy + 1.0, az]], me.side);
                    }
                }
            }
        }
    }

    /// Past the near square, lit as under the open sky: a cell of four blocks by its lattice column: its top (over water its bed and the
    /// water's surface), and its sides down to its lower neighbours'.
    fn far_scene(&self, s: &mut Scene) {
        s.dark = 0.0;
        let [fx, fz, side, cell] = self.far;
        let read = |i: i32, j: i32| -> Option<(f32, f32, Option<f32>)> {
            if !(0..side).contains(&i) || !(0..side).contains(&j) {
                return None;
            }
            let at = [fx + i * cell + cell / 2, fz + j * cell + cell / 2];
            let c = scan::column_at(self, &self.classes, at)?;
            if c.water {
                let bed = c.bed.unwrap_or(c.ground_top - 3);
                let k = self.looks[usize::from(self.id([at[0], bed, at[1]]))].top.unwrap_or(kind::SAND);
                Some(((bed + 1) as f32, k, Some(c.ground_top as f32 + crate::water::SURFACE)))
            } else {
                let k = self.looks[usize::from(self.id([at[0], c.ground_top, at[1]]))].top.unwrap_or(kind::ROCK);
                Some(((c.ground_top + 1) as f32, k, None))
            }
        };
        let cells: Vec<Option<(f32, f32, Option<f32>)>> = (0..side * side).map(|k| read(k % side, k / side)).collect();
        let at = |i: i32, j: i32| if (0..side).contains(&i) && (0..side).contains(&j) { cells[(j * side + i) as usize] } else { None };
        let c = cell as f32;
        for j in 0..side {
            for i in 0..side {
                let (x0, z0) = (fx + i * cell, fz + j * cell);
                if self.in_near([x0, z0]) {
                    continue;
                }
                let Some((top, k, water)) = at(i, j) else { continue };
                let (ax, az) = (x0 as f32, z0 as f32);
                s.floor([ax, ax + c], [az, az + c], top, k);
                if let Some(y) = water {
                    s.floor([ax, ax + c], [az, az + c], y, kind::WATER);
                }
                let side_kind = if k == kind::LAWN { kind::DIRT } else { k };
                for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let Some((theirs, _, _)) = at(i + di, j + dj) else { continue };
                    if theirs >= top {
                        continue;
                    }
                    let (px, pz, qx, qz) = match (di, dj) {
                        (1, 0) => (ax + c, az, ax + c, az + c),
                        (-1, 0) => (ax, az, ax, az + c),
                        (0, 1) => (ax, az + c, ax + c, az + c),
                        _ => (ax, az, ax + c, az),
                    };
                    s.quad([[px, theirs, pz], [qx, theirs, qz], [qx, top, qz], [px, top, pz]], side_kind);
                }
            }
        }
    }

    /// The nearest fall to `eye` (within 48 blocks) as the game's senses would give it: its foot, how hard it
    /// falls, how wide it is.
    fn fall_near(&self, eye: [f64; 3]) -> Option<([f64; 3], f32, f32)> {
        let [x0, z0, n] = self.near;
        let falling = |p: [i32; 3]| {
            let name = &self.names[usize::from(self.id(p))];
            name.starts_with("minecraft:water[") && name.contains("level=") && name.split("level=").nth(1).and_then(|l| l.trim_end_matches(']').parse::<u32>().ok()).is_some_and(|l| l >= 8)
        };
        let mut best: Option<([i32; 3], f64)> = None;
        for z in z0..z0 + n {
            for x in x0..x0 + n {
                let Some(col) = self.col([x, z]) else { continue };
                for yi in 0..col.blocks.len() as i32 {
                    let p = [x, self.y0 + yi, z];
                    if falling(p) && !falling([x, p[1] - 1, z]) {
                        let d = (f64::from(x) + 0.5 - eye[0]).hypot(f64::from(z) + 0.5 - eye[2]);
                        if d < 48.0 && best.is_none_or(|b| d < b.1) {
                            best = Some((p, d));
                        }
                    }
                }
            }
        }
        let (foot, _) = best?;
        let mut top = foot[1];
        while falling([foot[0], top + 1, foot[2]]) {
            top += 1;
        }
        let drop = (top - foot[1] + 1) as f32;
        let mut width = 0;
        for dz in -4..=4 {
            for dx in -4..=4 {
                width += i32::from((foot[1] - 2..=foot[1] + 2).any(|y| falling([foot[0] + dx, y, foot[2] + dz])));
            }
        }
        Some(([f64::from(foot[0]) + 0.5, f64::from(foot[1]), f64::from(foot[2]) + 0.5], drop, (width as f32).sqrt().max(1.0)))
    }
}

impl World for Saved {
    fn block(&self, p: [i32; 3]) -> u32 {
        u32::from(self.id(p))
    }
    fn biome(&self, _: [i32; 3]) -> Option<u16> {
        None
    }
    fn top(&self, column: [i32; 2]) -> i32 {
        self.col(column).map_or(self.y0, |c| self.y0 + c.blocks.len() as i32)
    }
    fn bottom(&self) -> i32 {
        self.y0
    }
}

/// The water map's land, as lib.rs's `Shore` gives it: the read columns, the biome's tint.
struct Land<'a> {
    read: &'a Read,
    saved: &'a Saved,
}
impl Terrain for Land<'_> {
    fn column(&self, x: i32, z: i32) -> Option<Column> {
        self.read.column(x, z)
    }
    fn bed(&self, x: i32, z: i32) -> Option<i32> {
        self.read.bed(x, z)
    }
    fn bed_light(&self, x: i32, z: i32) -> Option<f32> {
        self.read.bed_light(x, z)
    }
    fn water_tint(&self, x: i32, z: i32) -> Option<[f32; 3]> {
        Some(self.saved.tint([x, z]))
    }
    fn covered(&self, x: i32, z: i32) -> Option<crate::motes::Covered> {
        self.read.covered(x, z)
    }
    /// A stand-in for Ranges' current, which a saved world doesn't carry: with `WILDS_SAVED_FLOW` set ("dx,dz,speed":
    /// the way downstream, roughly, and blocks a second), water in a channel runs along the channel (the long way of
    /// the water within six blocks), downstream as that way has it; a lake or the sea (water nearly all round) none.
    fn flow(&self, x: f64, z: f64) -> Option<[f32; 3]> {
        let [hx, hz, speed] = saved_flow()?;
        let (x, z) = (x.floor() as i32, z.floor() as i32);
        let wet = |x: i32, z: i32| self.read.column(x, z).is_some_and(|c| c.water);
        if !wet(x, z) {
            return None;
        }
        const R: i32 = 6;
        let (mut n, mut cxx, mut czz, mut cxz) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for dz in -R..=R {
            for dx in -R..=R {
                if dx * dx + dz * dz <= R * R && wet(x + dx, z + dz) {
                    let (fx, fz) = (dx as f32, dz as f32);
                    n += 1.0;
                    (cxx, czz, cxz) = (cxx + fx * fx, czz + fz * fz, cxz + fx * fz);
                }
            }
        }
        if n > 0.8 * std::f32::consts::PI * (R * R) as f32 {
            return None;
        }
        let angle = 0.5 * (2.0 * cxz).atan2(cxx - czz);
        let (mut ax, mut az) = (angle.cos(), angle.sin());
        if ax * hx + az * hz < 0.0 {
            (ax, az) = (-ax, -az);
        }
        Some([ax * speed, az * speed, 0.25])
    }
}

/// `WILDS_SAVED_FLOW` read (Land's `flow`).
fn saved_flow() -> Option<[f32; 3]> {
    let v: Vec<f32> = std::env::var("WILDS_SAVED_FLOW").ok()?.split(',').filter_map(|v| v.trim().parse().ok()).collect();
    (v.len() == 3).then(|| [v[0], v[1], v[2]])
}

struct View {
    name: String,
    eye: [f64; 3],
    look: [f32; 3],
    seconds: f32,
}

/// A made-up world for the caves (`a_cave_under_a_river_is_rock_and_its_lake_the_caves`), as `save_scene.py` writes
/// one: land at 60 with a river three deep across it (z 20 to 23); under it, 30 to 38 down, a cave lit by glowstone in
/// its roof and floor, its floor a step two blocks higher from x 24 on (the step's face running on under the river),
/// its roof lower under the river from x 26 to 39; and a lake in the cave (x 6 to 17, z 10 to 29), its water's top at 21.9,
/// forty blocks under the land.
/// (`tint` the cave's water's colour, its biome's, as hex; the river's over the land the game's plain blue, save over
/// the lake, where a column has one tint for all of it)
fn cave_scene_text(tint: &str) -> String {
    const N: i32 = 48;
    let mut out = format!("scene 0 0 {N} 0 0 0 4 0\npalette 5\nminecraft:air\nminecraft:stone\nminecraft:water\nminecraft:grass_block\nminecraft:glowstone\n");
    for z in 0..N {
        for x in 0..N {
            let river = (20..24).contains(&z);
            let mut blocks: Vec<u8> = (0..=60).map(|y| if y == 60 { 3 } else { 1 }).collect();
            if river {
                blocks.truncate(60);
                (57..60).for_each(|y| blocks[y] = 2);
            }
            if (4..44).contains(&x) && (6..42).contains(&z) {
                let floor = if x < 24 { 20 } else { 22 };
                let roof = if (26..40).contains(&x) && (18..26).contains(&z) { 27 } else { 30 };
                (floor + 1..roof).for_each(|y| blocks[y as usize] = 0);
                if x % 4 == 0 && z % 4 == 0 {
                    blocks[roof as usize - 1] = 4;
                }
                if x % 5 == 2 && z % 5 == 2 && !((5..19).contains(&x) && (9..31).contains(&z)) {
                    blocks[floor as usize] = 4;
                }
                if (6..18).contains(&x) && (10..30).contains(&z) {
                    (19..=21).for_each(|y| blocks[y] = 2);
                }
            }
            let mut runs: Vec<(u8, usize)> = Vec::new();
            for b in blocks {
                match runs.last_mut() {
                    Some((id, n)) if *id == b => *n += 1,
                    _ => runs.push((b, 1)),
                }
            }
            let runs: Vec<String> = runs.iter().map(|(id, n)| if *n == 1 { id.to_string() } else { format!("{id}*{n}") }).collect();
            let lake = (6..18).contains(&x) && (10..30).contains(&z);
            out += &format!("{} {}\n", if river && !lake { "3f76e4" } else { tint }, runs.join(" "));
        }
    }
    out
}

/// James's caves (the caves' playtest, 84daa99): pale sheets of a fall drawn on a cave's rock (along a step in its
/// floor, hanging from its roof) where a river runs over the land far above it, and a lake deep in the cave left as
/// the game's own water. In the made-up cave (`cave_scene_text`): the rock as the game draws it, nothing of the
/// river's over it; the lake toned as the cave's water (greyed toward the light that's there).
#[test]
fn a_cave_under_a_river_is_rock_and_its_lake_the_caves() {
    let Some(mut kit) = Kit::new() else {
        eprintln!("no GPU here: the cave was not drawn");
        return;
    };
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("scenes");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cave-scene.txt");
    std::fs::write(&path, cave_scene_text("3f76e4")).unwrap();
    let mut saved = Saved::load(path.to_str().unwrap());
    saved.deep = true;
    let mut world = Scene::new([0.0; 3], [0.0, 0.0, 1.0]);
    saved.near_scene(&mut world);
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    let centre = [30, 16];
    let read = Read::new(&saved, &saved.classes, centre);
    let map = Arc::new(WaterMap::build(&Land { read: &read, saved: &saved }, centre, [0.3, 1.0]));
    assert!(map.wet && map.caved);
    let sea = Sea { wind: [0.3, 1.0, 0.25, 0.0], ..crate::render::CALM };
    let mut lake = None;
    // (the step's face and the lower roof's from the cave's low side, under the river; the lake from above its shore)
    for (name, eye, look) in [("step", [16.5, 23.1, 36.5], [0.45f32, -0.1, -0.88]), ("lake", [27.5, 26.6, 21.5], [-0.9f32, -0.45, -0.1])] {
        let mut scene = Scene::new(eye, look);
        scene.verts.clone_from(&world.verts);
        scene.tint = saved.tint([eye[0] as i32, eye[2] as i32]);
        let mut on = waves_frame(&map, VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed), 20.0, sea, Vec::new());
        (on.look, on.sun) = (true, scene.sun);
        let mut off = waves_frame(&map, VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed), 20.0, sea, Vec::new());
        (off.waves, off.look, off.sun) = (false, false, scene.sun);
        let (drawn, bare) = (kit.draw(&scene, &on), kit.draw(&scene, &off));
        let (sw, sh, sheet) = sheet(&[bare.clone(), drawn.clone()], 2);
        save(&format!("cave-under-a-river-{name}.png"), sw, sh, &sheet);
        // (the game's water: blue over its red and green; anything else is the cave's rock and its lights)
        let is_water = |p: &[u8]| i32::from(p[2]) > i32::from(p[0]) + 20 && p[2] > p[1];
        let sat = |p: &[u8]| {
            let (hi, lo) = (p[..3].iter().max().copied().unwrap(), p[..3].iter().min().copied().unwrap());
            if hi == 0 { 0.0 } else { f64::from(hi - lo) / f64::from(hi) }
        };
        let (mut rock, mut rock_changed, mut water, mut sat_bare, mut sat_drawn) = (0usize, 0usize, 0usize, 0.0f64, 0.0f64);
        for (a, b) in drawn.chunks(4).zip(bare.chunks(4)) {
            if is_water(b) {
                water += 1;
                sat_bare += sat(b);
                sat_drawn += sat(a);
            } else {
                rock += 1;
                rock_changed += usize::from((0..3).any(|c| a[c].abs_diff(b[c]) > 12));
            }
        }
        let (sat_bare, sat_drawn) = (sat_bare / water.max(1) as f64, sat_drawn / water.max(1) as f64);
        eprintln!("cave {name}: {rock_changed} of {rock} pixels of rock changed; {water} of the game's water, its saturation {sat_bare:.3} -> {sat_drawn:.3}");
        assert!(rock_changed * 1000 < rock, "cave {name}: the rock drawn over, {rock_changed} pixels (a fall's sheets where there is none)");
        if name == "lake" {
            assert!(water * 50 > w * h, "the lake is in view: {water} pixels");
            // (darker and calmer than the game's, still water: about 0.43 of its saturation, never the stone's grey)
            assert!(sat_drawn < 0.6 * sat_bare && sat_drawn > 0.3 * sat_bare, "the lake deep in the cave toned as the cave's water: {sat_bare:.3} -> {sat_drawn:.3}");
            lake = Some((eye, look, bare.iter().copied().collect::<Vec<u8>>()));
        }
    }
    // each cave's water its own colour (the deep caves' biomes, claude/ranges-caves 8c35193; vanilla's for the lush
    // caves): its hue kept, only its saturation and brightness lowered. The lake's pixels as the vanilla water's.
    // (Hydrology, 2026-12-13: the toned lake read as stone at 0.16; kept water, about 0.25 to 0.3 of the game's 0.64)
    let (eye, look, plain) = lake.unwrap();
    let in_lake: Vec<bool> = plain.chunks(4).map(|p| i32::from(p[2]) > i32::from(p[0]) + 20 && p[2] > p[1]).collect();
    let hue = |c: [f64; 3]| {
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let d = (hi - lo).max(1e-9);
        let h = if hi == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.0) } else if hi == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 };
        (h * 60.0, (hi - lo) / hi.max(1e-9))
    };
    for (biome, tint) in [("crystal", "8f80e0"), ("mushroom", "6b5873"), ("copper", "3da890"), ("ice", "3938c9"), ("vanilla (lush caves)", "3f76e4")] {
        std::fs::write(&path, cave_scene_text(tint)).unwrap();
        let mut saved = Saved::load(path.to_str().unwrap());
        saved.deep = true;
        let mut world = Scene::new([0.0; 3], [0.0, 0.0, 1.0]);
        saved.near_scene(&mut world);
        let read = Read::new(&saved, &saved.classes, centre);
        let map = Arc::new(WaterMap::build(&Land { read: &read, saved: &saved }, centre, [0.3, 1.0]));
        let mut scene = Scene::new(eye, look);
        scene.verts.clone_from(&world.verts);
        // (the game's water drawn in the lake's colour: the harness's one tint, the eye's column's, is the river's)
        scene.tint = saved.tint([10, 15]);
        let mut on = waves_frame(&map, VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed), 20.0, sea, Vec::new());
        (on.look, on.sun) = (true, scene.sun);
        // (the cave's own biome's water colour, as lib.rs gives it deep in a cave)
        let rgb = u32::from_str_radix(tint, 16).unwrap();
        on.cave_tint = [(rgb >> 16 & 0xFF) as f32 / 255.0, (rgb >> 8 & 0xFF) as f32 / 255.0, (rgb & 0xFF) as f32 / 255.0, 1.0];
        let mut off = waves_frame(&map, VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed), 20.0, sea, Vec::new());
        (off.waves, off.look, off.sun) = (false, false, scene.sun);
        let (drawn, bare) = (kit.draw(&scene, &on), kit.draw(&scene, &off));
        let (sw, sh, sheet) = sheet(&[bare.clone(), drawn.clone()], 2);
        save(&format!("cave-lake-{}.png", biome.split(' ').next().unwrap()), sw, sh, &sheet);
        let mean = |img: &[u8]| {
            let (mut sum, mut n) = ([0.0f64; 3], 0.0f64);
            for (p, &l) in img.chunks(4).zip(&in_lake) {
                if l {
                    (0..3).for_each(|c| sum[c] += f64::from(p[c]));
                    n += 1.0;
                }
            }
            sum.map(|v| v / n.max(1.0))
        };
        // (the hue of the lake's mean colour; its saturation each pixel's, averaged)
        let sat = |img: &[u8]| {
            let (mut sum, mut n) = (0.0f64, 0.0f64);
            for (p, &l) in img.chunks(4).zip(&in_lake) {
                if l {
                    sum += hue([f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]).1;
                    n += 1.0;
                }
            }
            sum / n.max(1.0)
        };
        let (h0, h1) = (hue(mean(&bare)).0, hue(mean(&drawn)).0);
        let (s0, s1) = (sat(&bare), sat(&drawn));
        let turned = ((h1 - h0 + 540.0).rem_euclid(360.0) - 180.0).abs();
        eprintln!("cave water, {biome}: the game's hue {h0:.0} sat {s0:.2}; drawn hue {h1:.0} sat {s1:.2} (turned {turned:.0} degrees)");
        assert!(turned < 15.0, "{biome}: its colour kept (hue {h0:.0} -> {h1:.0})");
        // (the tops toned to 0.43 of the game's saturation; the sides of a paler water left as the game's, as the
        // block sides of its cave are the same colour (amethyst's, oxidised copper's): `look.wgsl`)
        assert!(s1 > 0.3 * s0 && s1 < 0.8 * s0, "{biome}: calmer, still water ({s0:.2} -> {s1:.2})");
    }
}

#[test]
fn saved_places() {
    let (Ok(path), Ok(views)) = (std::env::var("WILDS_SAVED_SCENE"), std::env::var("WILDS_SAVED_VIEWS")) else {
        eprintln!("(no WILDS_SAVED_SCENE and WILDS_SAVED_VIEWS: James's world was not drawn)");
        return;
    };
    let Some(mut kit) = Kit::new() else {
        eprintln!("no GPU here: James's world was not drawn");
        return;
    };
    let started = std::time::Instant::now();
    let saved = Saved::load(&path);
    let mut world = Scene::new([0.0; 3], [0.0, 0.0, 1.0]);
    saved.near_scene(&mut world);
    saved.far_scene(&mut world);
    eprintln!("saved world {path}: {} states, {} vertices, made in {:.1} s", saved.names.len(), world.verts.len(), started.elapsed().as_secs_f64());
    let views: Vec<View> = std::fs::read_to_string(&views)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let v: Vec<&str> = l.split_whitespace().collect();
            let f = |k: usize| v[k].parse::<f64>().unwrap();
            View { name: v[0].to_owned(), eye: [f(1), f(2), f(3)], look: [f(4) as f32, f(5) as f32, f(6) as f32], seconds: v.get(7).map_or(30.0, |s| s.parse().unwrap()) }
        })
        .collect();
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    let version = || VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut walk: Option<[i32; 2]> = None;
    let mut walk_map: Option<(Arc<WaterMap>, u64)> = None;
    let mut walked = Vec::new();
    let mut checked = false;
    for view in &views {
        let here = [view.eye[0].floor() as i32, view.eye[2].floor() as i32];
        let wind = [0.3f32, 1.0];
        let is_walk = view.name.starts_with("walk");
        // (the map made again as the game makes it: on a walk, only 12 blocks on from where it was last made)
        let centre = match walk {
            Some(c) if is_walk && ((c[0] - here[0]) as f32).hypot((c[1] - here[1]) as f32) < 12.0 => c,
            _ => here,
        };
        let (map, map_version) = match &walk_map {
            Some((m, v)) if is_walk && walk == Some(centre) => (m.clone(), *v),
            _ => {
                let made = std::time::Instant::now();
                let read = Read::new(&saved, &saved.classes, centre);
                let map = Arc::new(WaterMap::build(&Land { read: &read, saved: &saved }, centre, wind));
                eprintln!("  {}: water map round {centre:?} in {:.1} ms: {:?}", view.name, made.elapsed().as_secs_f64() * 1000.0, map.columns());
                (map, version())
            }
        };
        if is_walk {
            walk = Some(centre);
            walk_map = Some((map.clone(), map_version));
        }
        let made = std::time::Instant::now();
        let far = Arc::new(crate::water::FarMap::build(&saved, &saved.classes, here, &|[x, _, z]| Some(saved.tint([x, z]))));
        let (mut deep, mut shallow) = (0, 0);
        for j in 0..crate::water::FAR_SIDE {
            for i in 0..crate::water::FAR_SIDE {
                if let Some((_, depth, ..)) = far.cell([i, j]).filter(|c| c.3 >= crate::water::far_kind::STILL) {
                    if depth > 6.0 { deep += 1 } else { shallow += 1 }
                }
            }
        }
        eprintln!("  {}: far map at {:?} in {:.1} ms, {} cells of water ({deep} over 6 deep, {shallow} shallower)", view.name, far.origin, made.elapsed().as_secs_f64() * 1000.0, far.water);
        let mut scene = Scene::new(view.eye, view.look);
        scene.verts.clone_from(&world.verts);
        scene.tint = saved.tint(here);
        scene.seconds = view.seconds;
        // (WILDS_SAVED_NIGHT: the same place by night, under the moon, as the lake by night)
        if std::env::var_os("WILDS_SAVED_NIGHT").is_some() {
            (scene.sun, scene.light, scene.sky) = ([-0.15, -0.3, -0.94, 0.0], [0.13, 0.15, 0.24], [0.03, 0.04, 0.09]);
        }
        let mut sea = Sea { wind: [wind[0], wind[1], 0.25, 0.0], swell: 0.6, ..crate::render::CALM };
        let mut motes = Vec::new();
        if let Some((foot, drop, width)) = saved.fall_near(view.eye) {
            let white = crate::env::fall_white(drop, width);
            sea.fall = [foot[0], foot[1], foot[2], f64::from(white)];
            sea.pool = width * 0.6 + 1.0;
            eprintln!("  {}: a fall at {foot:?}, {drop} high, {width:.1} wide", view.name);
            let read = Read::new(&saved, &saved.classes, here);
            let land = Land { read: &read, saved: &saved };
            let env = Env { foam: 1.0, white, fall_at: foot, fall_width: width, sun: 1.0, waves: true, ..Env::default() };
            motes = simulate(&env, &land, view.eye, view.look, view.seconds.min(20.0));
        }
        // (WILDS_SAVED_VENT="x,y,z,size[,column]": a hot spring's vent there (column 1 for a geyser's, 0 none; by
        // default a big spring's, as the game has it), as Ranges' senses give it (its pool's middle, the
        // top of its pool, how wide it is): its steam, as the game's motes have it, cold still air)
        if let Some(v) = std::env::var("WILDS_SAVED_VENT").ok().map(|v| v.split(',').filter_map(|n| n.trim().parse::<f64>().ok()).collect::<Vec<_>>()).filter(|v| v.len() == 4 || v.len() == 5) {
            let read = Read::new(&saved, &saved.classes, here);
            let land = Land { read: &read, saved: &saved };
            let env = Env { springs: 1.0, vent: [v[0], v[1], v[2]], vent_size: v[3] as f32, vent_column: v.get(4).map_or(v[3] as f32 >= crate::env::COLUMN_POOL, |&c| c > 0.5), sun: 1.0, wind: [0.8, 0.6], wind_speed: 0.2, ..Env::default() };
            let steam = simulate(&env, &land, view.eye, view.look, 25.0);
            eprintln!("  {}: a vent at {:?}, {} wide: {} motes of steam", view.name, &v[..3], v[3], steam.len());
            motes.extend(steam);
        }
        // (WILDS_SAVED_VOLCANO=on: a volcano's crater found in the land as the game finds it (volcano.rs), its smoke
        // and embers as the game's motes have them, in a breeze; or "x,y,z,size", a crater there (as a sense would
        // tell it, or one further off than the read round the eye reaches))
        if let Ok(v) = std::env::var("WILDS_SAVED_VOLCANO") {
            let read = Read::new(&saved, &saved.classes, here);
            let land = Land { read: &read, saved: &saved };
            let given: Vec<f64> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            let crater = if given.len() == 4 { Some(([given[0], given[1], given[2]], given[3] as f32)) } else { crate::volcano::find(&land, view.eye) };
            match crater {
                Some((at, size)) => {
                    let env = Env { volcano: at, volcano_size: size, volcano_active: true, sun: 1.0, wind: [0.8, 0.6], wind_speed: 0.35, ..Env::default() };
                    let smoke = simulate(&env, &land, view.eye, view.look, 60.0);
                    let embers = smoke.iter().filter(|d| d.glow == crate::motes::light::OWN).count() / 2;
                    eprintln!("  {}: a crater at {at:?}, {size:.1} wide: {} motes of smoke and embers, {embers} embers", view.name, smoke.len());
                    motes.extend(smoke);
                }
                None => eprintln!("  {}: no crater found", view.name),
            }
        }
        // (what the sea has left on its beaches, as the game draws them with the setting on; WILDS_SAVED_BEACH=off
        // leaves them out)
        if std::env::var("WILDS_SAVED_BEACH").map_or(true, |v| v != "off") {
            let before = motes.len();
            crate::beach::draw(&map.finds, view.eye, &mut motes);
            eprintln!("  {}: {} finds on the map's beaches, {} drawn", view.name, map.finds.len(), motes.len() - before);
        }
        let mut f = waves_frame(&map, map_version, view.seconds, sea, motes.clone());
        f.look = true;
        f.sun = scene.sun;
        f.far = Some(far.clone());
        f.far_version = version();
        let picture = kit.draw(&scene, &f);
        save(&format!("saved-{}.png", view.name), w, h, &picture);
        if is_walk {
            // the same spot walked through, the camera bobbing as the game's does (four moments of a stride),
            // against standing there: the water the passes drew (where they changed the picture) must keep its colour
            let mut off = waves_frame(&map, map_version, view.seconds, sea, motes.clone());
            (off.waves, off.look, off.sun) = (false, false, scene.sun);
            let bare = kit.draw(&scene, &off);
            let water: Vec<bool> = picture.chunks(4).zip(bare.chunks(4)).map(|(a, b)| a != b).collect();
            let mean = |p: &[u8], mask: &[bool]| {
                let (mut sum, mut n) = ([0.0f64; 3], 0.0f64);
                for (px, _) in p.chunks(4).zip(mask).filter(|(_, m)| **m) {
                    (0..3).for_each(|c| sum[c] += f64::from(px[c]));
                    n += 1.0;
                }
                sum.map(|v| v / n.max(1.0))
            };
            let still = mean(&picture, &water);
            let mut bobbed = Vec::new();
            let mut worst_same = (0.0f64, 0usize);
            for (k, phase) in [0.25f32, 0.5, 0.75, 1.0].into_iter().enumerate() {
                let mut moving = Scene::new(view.eye, view.look);
                moving.verts.clone_from(&scene.verts);
                (moving.tint, moving.seconds) = (scene.tint, scene.seconds);
                moving.bobbing(phase, 0.1);
                let p = kit.draw(&moving, &f);
                let p_bare = kit.draw(&moving, &off);
                let mask: Vec<bool> = p.chunks(4).zip(p_bare.chunks(4)).map(|(a, b)| a != b).collect();
                let m = mean(&p, &mask);
                eprintln!(
                    "saved {} bobbing {k}: the water's mean colour {:.1} {:.1} {:.1} over {} pixels (standing: {:.1} {:.1} {:.1} over {}); differs by {:.1} {:.1} {:.1}",
                    view.name, m[0], m[1], m[2], mask.iter().filter(|m| **m).count(), still[0], still[1], still[2], water.iter().filter(|m| **m).count(),
                    m[0] - still[0], m[1] - still[1], m[2] - still[2]
                );
                // the same eye and the same way, as a camera standing there (its pose not in the projection): the
                // passes must draw just what they draw for the bobbing one
                let (turn, _) = bob_pose(phase, 0.1);
                let look = glam::Vec3::from(view.look).normalize();
                let eye = (moving.pose * glam::Mat4::look_to_rh(glam::Vec3::ZERO, look, glam::Vec3::Y)).inverse().transform_point3(glam::Vec3::ZERO);
                let mut standing = Scene::new([view.eye[0] + f64::from(eye.x), view.eye[1] + f64::from(eye.y), view.eye[2] + f64::from(eye.z)], view.look);
                standing.verts.clone_from(&scene.verts);
                (standing.tint, standing.seconds, standing.pose) = (scene.tint, scene.seconds, turn);
                let q = kit.draw(&standing, &f);
                let q_bare = kit.draw(&standing, &off);
                let q_mask: Vec<bool> = q.chunks(4).zip(q_bare.chunks(4)).map(|(a, b)| a != b).collect();
                let n = mean(&q, &q_mask);
                let apart = p.chunks(4).zip(q.chunks(4)).filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 12)).count();
                let gap = (0..3).map(|c| (m[c] - n[c]).abs()).fold(0.0, f64::max);
                eprintln!(
                    "saved {} bobbing {k} against the same eye standing: the water's mean colour {:.1} {:.1} {:.1} against {:.1} {:.1} {:.1} (differs by at most {gap:.2}); {apart} pixels differ by more than 12",
                    view.name, m[0], m[1], m[2], n[0], n[1], n[2]
                );
                worst_same = (worst_same.0.max(gap), worst_same.1.max(apart));
                if k == 1 {
                    save(&format!("saved-{}-bob.png", view.name), w, h, &p);
                }
                if k == 0 {
                    save(&format!("saved-{}-bob0.png", view.name), w, h, &p);
                    save(&format!("saved-{}-bob0-camera.png", view.name), w, h, &q);
                }
                bobbed.push(m);
            }
            let worst = bobbed.iter().map(|m| (0..3).map(|c| (m[c] - still[c]).abs()).fold(0.0, f64::max)).fold(0.0, f64::max);
            eprintln!("saved {}: walking against standing, the water's colour differs by at most {worst:.1} (of 255)", view.name);
            eprintln!(
                "saved {}: the bobbing eye against a camera standing there, the water's colour differs by at most {:.2}, at most {} pixels by more than 12",
                view.name, worst_same.0, worst_same.1
            );
            walked.push(picture);
        } else {
            // (what it costs at James's size, the passes alone)
            let big = [2560, 1417];
            let mut off = waves_frame(&map, map_version, view.seconds, sea, motes.clone());
            (off.waves, off.look, off.sun) = (false, false, scene.sun);
            let _ = kit.draw_at(&scene, &f, big, 2);
            let cost = |kit: &mut Kit, f: &Frame| (0..3).map(|_| kit.draw_at(&scene, f, big, 12).1).fold(f64::MAX, f64::min);
            let mut look_only = waves_frame(&map, map_version, view.seconds, sea, motes.clone());
            (look_only.waves, look_only.look, look_only.sun, look_only.far, look_only.far_version) = (false, true, scene.sun, f.far.clone(), f.far_version);
            let (with, without, looked) = (cost(&mut kit, &f), cost(&mut kit, &off), cost(&mut kit, &look_only));
            eprintln!("saved cost {}: {:.3} ms a frame for the waves and the look ({with:.3} drawn and waited for, {without:.3} with both off), at 2560x1417", view.name, with - without);
            // (pass by pass, as each adds to the frame: the look's full-screen pass, then the moving surface over it)
            eprintln!("saved cost {} by pass: the look {:.3} ms, the moving surface {:.3} ms", view.name, looked - without, with - looked);
            save(&format!("saved-{}-off.png", view.name), w, h, &kit.draw(&scene, &off));
            if !checked {
                checked = true;
                let vanilla = kit.draw_bare(&scene, &frame(Vec::new(), motes.clone(), view.seconds, [0.0, 1.0, 0.3, 0.4], [0.0; 3]));
                let picture = kit.draw(&scene, &off);
                let differ = picture.chunks(4).zip(vanilla.chunks(4)).filter(|(a, b)| a != b).count();
                save(&format!("saved-{}-vanilla.png", view.name), w, h, &vanilla);
                eprintln!("saved {}: waves and look off, {differ} pixels differ from the game's picture", view.name);
                assert_eq!(differ, 0, "{}: the waves and the look off changed the picture", view.name);
            }
        }
    }
    if !walked.is_empty() {
        let (sw, sh, picture) = sheet(&walked, walked.len().min(3));
        save("saved-walk.png", sw, sh, &picture);
    }
}
