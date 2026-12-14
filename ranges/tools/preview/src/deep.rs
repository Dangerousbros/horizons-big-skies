//! The deep caves off the game (continents::caves::deep, docs/caves.md): a census of the sites, a map of them, side
//! and level slices of their blocks, and a view inside one, ray-cast through the blocks and lit only by the blocks that
//! give light (vanilla's light levels, spread a level a block), as the game draws it without a shader.
//!
//! The planned blocks stand in solid deepslate (vanilla's own caves are not in the map: the engine probe's `volume`
//! dump, read with `--dump`, has them).
use crate::continents::{self, caves::deep};
use crate::render::write_png;
use std::collections::HashMap;
use std::error::Error;
use std::path::Path;
use std::sync::Arc;

/// A block's colour and the light it gives.
pub fn look(name: &str) -> ([f32; 3], u8) {
    let n = name.trim_start_matches("minecraft:");
    let (base, props) = n.split_once('[').map_or((n, ""), |(b, p)| (b, p));
    let stage = |b: &str| {
        let b = b.trim_start_matches("waxed_");
        if b.starts_with("exposed_") {
            1
        } else if b.starts_with("weathered_") {
            2
        } else if b.starts_with("oxidized_") {
            3
        } else {
            0
        }
    };
    const COPPER: [[f32; 3]; 4] = [[191.0, 107.0, 80.0], [161.0, 125.0, 103.0], [108.0, 153.0, 110.0], [82.0, 162.0, 132.0]];
    if base.contains("copper") && !base.contains("ore") || base.contains("lightning_rod") {
        let c = COPPER[stage(base)];
        if base.contains("copper_bulb") && props.contains("lit=true") {
            return ([c[0] * 1.2, c[1] * 1.1, c[2]], [15, 12, 8, 4][stage(base)]);
        }
        if base.contains("lantern") {
            return ([150.0, 220.0, 160.0], 15);
        }
        if base.contains("torch") {
            return ([140.0, 230.0, 150.0], 14);
        }
        let k = if base.contains("grate") { 0.8 } else if base.contains("chiseled") { 0.9 } else { 1.0 };
        return ([c[0] * k, c[1] * k, c[2] * k], 0);
    }
    let rgb = |r: f32, g: f32, b: f32| [r, g, b];
    match base {
        "air" | "cave_air" => (rgb(0.0, 0.0, 0.0), 0),
        "water" => (rgb(40.0, 70.0, 200.0), 0),
        "lava" => (rgb(207.0, 92.0, 20.0), 15),
        "deepslate" | "cobbled_deepslate" => (rgb(80.0, 80.0, 85.0), 0),
        "deepslate_copper_ore" => (rgb(110.0, 96.0, 86.0), 0),
        "tuff" => (rgb(108.0, 109.0, 102.0), 0),
        "tuff_bricks" => (rgb(98.0, 99.0, 92.0), 0),
        "polished_tuff" => (rgb(100.0, 104.0, 98.0), 0),
        "calcite" => (rgb(223.0, 224.0, 220.0), 0),
        "smooth_basalt" => (rgb(72.0, 72.0, 78.0), 0),
        "amethyst_block" | "budding_amethyst" => (rgb(133.0, 97.0, 191.0), 0),
        "tinted_glass" => (rgb(60.0, 48.0, 80.0), 0),
        "amethyst_cluster" => (rgb(170.0, 130.0, 210.0), 5),
        "large_amethyst_bud" => (rgb(165.0, 128.0, 205.0), 4),
        "medium_amethyst_bud" => (rgb(160.0, 125.0, 200.0), 2),
        "small_amethyst_bud" => (rgb(155.0, 120.0, 195.0), 1),
        "mycelium" => (rgb(113.0, 95.0, 107.0), 0),
        "mud" => (rgb(60.0, 57.0, 61.0), 0),
        "dirt" => (rgb(134.0, 96.0, 67.0), 0),
        "podzol" => (rgb(91.0, 63.0, 24.0), 0),
        "rooted_dirt" => (rgb(144.0, 104.0, 77.0), 0),
        "red_mushroom_block" => (rgb(200.0, 46.0, 45.0), 0),
        "brown_mushroom_block" => (rgb(149.0, 111.0, 81.0), 0),
        "mushroom_stem" => (rgb(203.0, 196.0, 185.0), 0),
        "shroomlight" => (rgb(240.0, 146.0, 70.0), 15),
        "glow_lichen" => (rgb(112.0, 131.0, 120.0), 7),
        "spore_blossom" => (rgb(206.0, 96.0, 158.0), 0),
        "shelf_mushroom" | "brown_mushroom" => (rgb(150.0, 110.0, 80.0), 0),
        "red_mushroom" => (rgb(200.0, 50.0, 50.0), 0),
        "moss_block" | "moss_carpet" => (rgb(89.0, 109.0, 45.0), 0),
        "clay" => (rgb(160.0, 166.0, 179.0), 0),
        "big_dripleaf" | "big_dripleaf_stem" => (rgb(112.0, 142.0, 46.0), 0),
        "azalea" | "flowering_azalea" => (rgb(101.0, 124.0, 47.0), 0),
        "hanging_roots" => (rgb(161.0, 115.0, 92.0), 0),
        "cave_vines" | "cave_vines_plant" => {
            if props.contains("berries=true") {
                (rgb(220.0, 150.0, 60.0), 14)
            } else {
                (rgb(90.0, 110.0, 40.0), 0)
            }
        }
        "sculk" => (rgb(12.0, 29.0, 36.0), 0),
        "sculk_vein" => (rgb(8.0, 48.0, 58.0), 0),
        "sculk_sensor" => (rgb(7.0, 70.0, 84.0), 1),
        "deepslate_bricks" | "cracked_deepslate_bricks" => (rgb(70.0, 70.0, 71.0), 0),
        "chiseled_deepslate" | "deepslate_tiles" => (rgb(54.0, 54.0, 55.0), 0),
        "sand" => (rgb(219.0, 207.0, 163.0), 0),
        "gravel" => (rgb(131.0, 127.0, 126.0), 0),
        "magma_block" => (rgb(142.0, 63.0, 31.0), 3),
        "redstone_block" => (rgb(175.0, 24.0, 5.0), 0),
        "redstone_wire" => (rgb(150.0, 20.0, 10.0), 0),
        "repeater" | "comparator" => (rgb(160.0, 157.0, 156.0), 0),
        "redstone_torch" | "redstone_wall_torch" => (rgb(220.0, 40.0, 20.0), 7),
        "stone" => (rgb(125.0, 125.0, 125.0), 0),
        "glowstone" => (rgb(255.0, 218.0, 140.0), 15),
        "pearlescent_froglight" => (rgb(240.0, 210.0, 228.0), 15),
        "verdant_froglight" => (rgb(210.0, 235.0, 190.0), 15),
        "ochre_froglight" => (rgb(245.0, 228.0, 160.0), 15),
        "sea_lantern" => (rgb(205.0, 235.0, 228.0), 15),
        "glass" => (rgb(205.0, 228.0, 238.0), 0),
        "purple_stained_glass" => (rgb(140.0, 62.0, 200.0), 0),
        "magenta_stained_glass" => (rgb(200.0, 72.0, 190.0), 0),
        "light_blue_stained_glass" => (rgb(100.0, 165.0, 225.0), 0),
        "jungle_log" => (rgb(88.0, 70.0, 28.0), 0),
        "mangrove_log" => (rgb(84.0, 62.0, 40.0), 0),
        "mangrove_roots" => (rgb(76.0, 60.0, 42.0), 0),
        "jungle_leaves" => (rgb(48.0, 118.0, 28.0), 0),
        "mangrove_leaves" => (rgb(70.0, 112.0, 30.0), 0),
        "azalea_leaves" => (rgb(92.0, 118.0, 44.0), 0),
        "lily_pad" => (rgb(40.0, 105.0, 40.0), 0),
        "fern" | "short_grass" => (rgb(78.0, 118.0, 48.0), 0),
        _ => (rgb(128.0, 128.0, 128.0), 0),
    }
}

/// Whether a block is thin (a face decal, a plant, a hanging thing): light passes it, and it covers part of a block.
pub fn thin(name: &str) -> bool {
    let n = name.trim_start_matches("minecraft:");
    let base = n.split('[').next().unwrap_or(n);
    base.ends_with("lichen")
        || base.ends_with("_vein")
        || base.starts_with("cave_vines")
        || base == "hanging_roots"
        || base.ends_with("_carpet")
        || base.ends_with("_mushroom") && !base.ends_with("mushroom_block")
        || base == "spore_blossom"
        || base.ends_with("amethyst_bud")
        || base == "amethyst_cluster"
        || base.ends_with("copper_chain")
        || base.ends_with("torch")
        || base.ends_with("lantern")
        || base.starts_with("big_dripleaf")
        || base.ends_with("azalea")
        || base == "lily_pad"
        || base == "fern"
        || base == "short_grass"
}

/// Whether light passes a whole block (glass but the tinted, leaves, mangrove roots).
pub fn clear(name: &str) -> bool {
    let n = name.trim_start_matches("minecraft:");
    let base = n.split('[').next().unwrap_or(n);
    base.ends_with("glass") && base != "tinted_glass" || base.ends_with("leaves") || base == "mangrove_roots"
}

fn kind_colour(t: deep::Type) -> [u8; 3] {
    match t {
        deep::Type::River => [60, 120, 255],
        deep::Type::Crystal => [170, 110, 230],
        deep::Type::Mushroom => [235, 80, 60],
        deep::Type::Copper => [90, 200, 150],
        deep::Type::Lush => [120, 200, 60],
        deep::Type::Dark => [20, 120, 140],
    }
}

/// A block of the volume: air, water or a solid (by its name).
#[derive(Clone, Copy, PartialEq)]
enum Vox {
    Air,
    Water,
    Solid(u16),
}

/// A box of blocks round a point, from the plan (in solid deepslate) or from an engine dump.
struct Volume {
    o: [i32; 3],
    n: [i32; 3],
    vox: Vec<Vox>,
    names: Vec<String>,
    light: Vec<u8>,
}

impl Volume {
    fn idx(&self, p: [i32; 3]) -> Option<usize> {
        let q = [p[0] - self.o[0], p[1] - self.o[1], p[2] - self.o[2]];
        if (0..3).any(|k| q[k] < 0 || q[k] >= self.n[k]) {
            return None;
        }
        Some(((q[1] * self.n[2] + q[2]) * self.n[0] + q[0]) as usize)
    }

    fn get(&self, p: [i32; 3]) -> Vox {
        self.idx(p).map_or(Vox::Solid(0), |i| self.vox[i])
    }

    fn from_blocks(o: [i32; 3], n: [i32; 3], mut block: impl FnMut([i32; 3]) -> Option<String>) -> Self {
        let mut names = vec!["minecraft:deepslate".to_owned()];
        let mut ids: HashMap<String, u16> = HashMap::new();
        let mut vox = vec![Vox::Solid(0); (n[0] * n[1] * n[2]) as usize];
        let mut v = Volume { o, n, vox: Vec::new(), names: Vec::new(), light: Vec::new() };
        for y in 0..n[1] {
            for z in 0..n[2] {
                for x in 0..n[0] {
                    let p = [o[0] + x, o[1] + y, o[2] + z];
                    let Some(name) = block(p) else { continue };
                    let base = name.split('[').next().unwrap_or("").trim_start_matches("minecraft:").to_owned();
                    let i = ((y * n[2] + z) * n[0] + x) as usize;
                    vox[i] = match base.as_str() {
                        "air" | "cave_air" | "void_air" => Vox::Air,
                        "water" => Vox::Water,
                        _ => {
                            let id = *ids.entry(name.clone()).or_insert_with(|| {
                                names.push(name.clone());
                                (names.len() - 1) as u16
                            });
                            Vox::Solid(id)
                        }
                    };
                }
            }
        }
        v.vox = vox;
        v.names = names;
        v.light();
        v
    }

    /// Block light: each light-giving block's level, spread a level less a block through air and water.
    fn light(&mut self) {
        let mut light = vec![0u8; self.vox.len()];
        let mut queue = std::collections::VecDeque::new();
        let levels: Vec<u8> = self.names.iter().map(|n| look(n).1).collect();
        let thin_ids: Vec<bool> = self.names.iter().map(|n| thin(n) || clear(n)).collect();
        for (i, v) in self.vox.iter().enumerate() {
            if let Vox::Solid(id) = v
                && levels[*id as usize] > 0
            {
                light[i] = levels[*id as usize];
                queue.push_back(i);
            }
        }
        let (nx, ny, nz) = (self.n[0] as usize, self.n[1] as usize, self.n[2] as usize);
        while let Some(i) = queue.pop_front() {
            let l = light[i];
            if l <= 1 {
                continue;
            }
            let (x, rest) = (i % nx, i / nx);
            let (z, y) = (rest % nz, rest / nz);
            let mut go = |j: usize| {
                let open = match self.vox[j] {
                    Vox::Solid(id) => thin_ids[id as usize],
                    _ => true,
                };
                if open && light[j] < l - 1 {
                    light[j] = l - 1;
                    queue.push_back(j);
                }
            };
            if x > 0 { go(i - 1) }
            if x + 1 < nx { go(i + 1) }
            if z > 0 { go(i - nx) }
            if z + 1 < nz { go(i + nx) }
            if y > 0 { go(i - nx * nz) }
            if y + 1 < ny { go(i + nx * nz) }
        }
        self.light = light;
    }

    fn light_at(&self, p: [i32; 3]) -> u8 {
        self.idx(p).map_or(0, |i| self.light[i])
    }
}

/// Vanilla's light curve with the brightness slider at its middle (a level 0..15 to 0..1).
fn bright(level: u8) -> f32 {
    let f = f32::from(level) / 15.0;
    let v = f / (4.0 - 3.0 * f);
    (v + (1.0 - (1.0 - v).powi(4)) * 0.5) / 1.5 * 0.96 + 0.04
}

/// The plan's volume round a point (deepslate wherever no site puts a block).
fn plan_volume(world: &Arc<continents::World>, o: [i32; 3], n: [i32; 3]) -> Volume {
    let sites = deep::sites_in(world, o[0], o[2], o[0] + n[0], o[2] + n[2]);
    let hearts: Vec<_> = deep::region::regions_in(world, o[0], o[2], o[0] + n[0], o[2] + n[2]).iter().filter_map(|r| r.heart.clone()).collect();
    let mut cols: HashMap<(i32, i32), HashMap<i32, &'static str>> = HashMap::new();
    let mut out = Vec::new();
    for z in o[2]..o[2] + n[2] {
        for x in o[0]..o[0] + n[0] {
            let mut col = HashMap::new();
            for h in &hearts {
                let (a, b) = h.bounds();
                if x < a[0] || x > b[0] || z < a[2] || z > b[2] {
                    continue;
                }
                out.clear();
                h.column(x, z, &mut out);
                for &(y, p) in &out {
                    match p {
                        deep::Put::Set(b) | deep::Put::Seal(b) => {
                            col.insert(y, b);
                        }
                        deep::Put::Damp(_) | deep::Put::Coat(_) => {
                            col.entry(y).or_insert("minecraft:deepslate");
                        }
                    }
                }
            }
            for s in &sites {
                if x < s.min[0] || x > s.max[0] || z < s.min[2] || z > s.max[2] {
                    continue;
                }
                out.clear();
                s.column(x, z, &mut out);
                for &(y, p) in &out {
                    match p {
                        deep::Put::Set(b) | deep::Put::Seal(b) => {
                            col.insert(y, b);
                        }
                        deep::Put::Damp(_) | deep::Put::Coat(_) => {
                            col.entry(y).or_insert("minecraft:deepslate");
                        }
                    }
                }
            }
            // what the decoration adds (the plan's own: lichen, buds, vines, lanterns) is not here
            cols.insert((x, z), col);
        }
    }
    let deco = decoration(world, o, n, &cols);
    Volume::from_blocks(o, n, |p| {
        if let Some(b) = deco.get(&p) {
            return Some((*b).to_owned());
        }
        cols.get(&(p[0], p[2])).and_then(|c| c.get(&p[1])).map(|b| (*b).to_owned())
    })
}

/// The deep tier's decoration over the plan's own blocks (its `look` reads the plan, deepslate elsewhere).
fn decoration(
    world: &Arc<continents::World>,
    o: [i32; 3],
    n: [i32; 3],
    cols: &HashMap<(i32, i32), HashMap<i32, &'static str>>,
) -> HashMap<[i32; 3], &'static str> {
    let mut deco = HashMap::new();
    let mut look = |p: [i32; 3]| -> continents::caves::Cell {
        match cols.get(&(p[0], p[2])).and_then(|c| c.get(&p[1])) {
            Some(b) => continents::caves::cell(b.split('[').next().unwrap_or("")),
            None => continents::caves::Cell::Solid,
        }
    };
    for cz in o[2].div_euclid(16)..=(o[2] + n[2]).div_euclid(16) {
        for cx in o[0].div_euclid(16)..=(o[0] + n[0]).div_euclid(16) {
            let mut plan = Vec::new();
            deep::decorate(world, cx * 16, cz * 16, &mut look, &mut plan);
            for (p, b) in plan {
                deco.insert(p, b);
            }
        }
    }
    deco
}

/// A volume from an engine dump (`fluid_probe ... volume`): lines "x y z name".
/// (The probe leaves deepslate and stone out, and writes air: a block missing from the dump is rock.)
fn dump_volume(path: &Path) -> Result<Volume, Box<dyn Error>> {
    let text = std::fs::read_to_string(path)?;
    let mut blocks: HashMap<[i32; 3], String> = HashMap::new();
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let (Some(x), Some(y), Some(z), Some(name)) = (it.next(), it.next(), it.next(), it.next()) else { continue };
        let (Ok(x), Ok(y), Ok(z)) = (x.parse::<i32>(), y.parse::<i32>(), z.parse::<i32>()) else { continue };
        for (k, v) in [x, y, z].into_iter().enumerate() {
            lo[k] = lo[k].min(v);
            hi[k] = hi[k].max(v);
        }
        blocks.insert([x, y, z], name.to_owned());
    }
    if blocks.is_empty() {
        return Err("empty dump".into());
    }
    let n = [hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1];
    Ok(Volume::from_blocks(lo, n, |p| Some(blocks.get(&p).cloned().unwrap_or_else(|| "minecraft:deepslate".to_owned()))))
}

/// A view from a point, looking along yaw (degrees from +x toward +z) and pitch (degrees up).
fn render_view(v: &Volume, eye: [f64; 3], yaw: f64, pitch: f64, ambient: u8, out: &Path) -> Result<(), Box<dyn Error>> {
    let (w, h) = (800usize, 500usize);
    let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
    let fwd = [yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos()];
    let right = [-yaw.sin(), 0.0, yaw.cos()];
    let up = [
        right[1] * fwd[2] - right[2] * fwd[1],
        right[2] * fwd[0] - right[0] * fwd[2],
        right[0] * fwd[1] - right[1] * fwd[0],
    ];
    let tan = (75f64.to_radians() / 2.0).tan();
    let mut rgb = vec![0u8; w * h * 3];
    // each block's colour, light, and how it covers: 0 whole, 1 thin, 2 see-through glass
    let colours: Vec<([f32; 3], u8, u8)> = v
        .names
        .iter()
        .map(|n| (look(n).0, look(n).1, if thin(n) { 1 } else if n.contains("glass") && !n.contains("tinted") { 2 } else { 0 }))
        .collect();
    for j in 0..h {
        for i in 0..w {
            let sx = (2.0 * (i as f64 + 0.5) / w as f64 - 1.0) * tan;
            let sy = (1.0 - 2.0 * (j as f64 + 0.5) / h as f64) * tan * h as f64 / w as f64;
            let mut d = [fwd[0] + right[0] * sx + up[0] * sy, fwd[1] + right[1] * sx + up[1] * sy, fwd[2] + right[2] * sx + up[2] * sy];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            d = [d[0] / l, d[1] / l, d[2] / l];
            let px = cast(v, &colours, eye, d, ambient);
            for k in 0..3 {
                rgb[(j * w + i) * 3 + k] = (px[k] * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
    write_png(out, w, h, &rgb)
}

/// One ray: through air (and water, tinting), to the first solid face; its colour lit by the light in front of it.
fn cast(v: &Volume, colours: &[([f32; 3], u8, u8)], eye: [f64; 3], d: [f64; 3], ambient: u8) -> [f32; 3] {
    let mut p = [eye[0].floor() as i32, eye[1].floor() as i32, eye[2].floor() as i32];
    let step = [d[0].signum() as i32, d[1].signum() as i32, d[2].signum() as i32];
    let inv = [1.0 / d[0].abs().max(1e-9), 1.0 / d[1].abs().max(1e-9), 1.0 / d[2].abs().max(1e-9)];
    let mut t = [0.0; 3];
    for k in 0..3 {
        let frac = eye[k] - eye[k].floor();
        t[k] = if d[k] > 0.0 { (1.0 - frac) * inv[k] } else { frac * inv[k] };
    }
    let mut tint = [1.0f32; 3];
    // what the glass passed through gave (its own lit colour, a share a pane)
    let mut glow = [0.0f32; 3];
    let mut last;
    let mut face;
    for _ in 0..400 {
        let k = if t[0] < t[1] && t[0] < t[2] { 0 } else if t[1] < t[2] { 1 } else { 2 };
        let k = k;
        last = p;
        p[k] += step[k];
        t[k] += inv[k];
        face = k;
        match v.get(p) {
            Vox::Air => {}
            Vox::Water => {
                tint = [tint[0] * 0.93, tint[1] * 0.95, tint[2] * 0.985];
            }
            Vox::Solid(id) => {
                if v.idx(p).is_none() {
                    break;
                }
                let (c, emit, cover) = colours[id as usize];
                if cover == 2 {
                    // glass: a share of its lit colour, and the ray goes on through it, coloured
                    let lit = bright(v.light_at(p).max(v.light_at(last)).max(ambient));
                    for q in 0..3 {
                        glow[q] += c[q] / 255.0 * lit * tint[q] * 0.32;
                        tint[q] *= 0.45 + 0.4 * c[q] / 255.0;
                    }
                    continue;
                }
                if cover == 1 {
                    // a thin thing covers about a third of the block: where the ray enters it, a coarse pattern
                    let tk = t[k] - inv[k];
                    let h = [eye[0] + d[0] * tk, eye[1] + d[1] * tk, eye[2] + d[2] * tk];
                    let cell = |q: f64| (q * 4.0).floor() as i64;
                    let m = (cell(h[0]) * 73_856_093) ^ (cell(h[1]) * 19_349_663) ^ (cell(h[2]) * 83_492_791);
                    if m.rem_euclid(3) != 0 {
                        continue;
                    }
                }
                let shade = match (face, step[face]) {
                    (1, -1) => 1.0,
                    (1, _) => 0.5,
                    (0, _) => 0.8,
                    _ => 0.65,
                };
                let lit = bright(emit.max(v.light_at(last)).max(ambient)) * if emit > 0 { 1.0 } else { shade };
                return [glow[0] + c[0] / 255.0 * lit * tint[0], glow[1] + c[1] / 255.0 * lit * tint[1], glow[2] + c[2] / 255.0 * lit * tint[2]];
            }
        }
    }
    glow
}

/// A small picture written k times larger (each block a k-by-k square).
fn write_big(out: &Path, w: usize, h: usize, rgb: &[u8], k: usize) -> Result<(), Box<dyn Error>> {
    let mut big = vec![0u8; w * h * k * k * 3];
    for j in 0..h * k {
        for i in 0..w * k {
            let (a, b) = ((j / k * w + i / k) * 3, (j * w * k + i) * 3);
            big[b..b + 3].copy_from_slice(&rgb[a..a + 3]);
        }
    }
    write_png(out, w * k, h * k, &big)
}

/// A slice of the planned blocks: along x z (a side view, `y` from `lo` to `hi`) or flat at one y.
fn slice(world: &Arc<continents::World>, from: [i32; 2], to: [i32; 2], lo: i32, hi: i32, out: &Path) -> Result<(), Box<dyn Error>> {
    let len = ((to[0] - from[0]) as f64).hypot((to[1] - from[1]) as f64).max(1.0);
    let w = len as usize + 1;
    let h = (hi - lo + 1) as usize;
    let mut rgb = vec![0u8; w * h * 3];
    let mut out_puts = Vec::new();
    for i in 0..w {
        let t = i as f64 / len;
        let x = (f64::from(from[0]) + f64::from(to[0] - from[0]) * t).floor() as i32;
        let z = (f64::from(from[1]) + f64::from(to[1] - from[1]) * t).floor() as i32;
        let mut col: HashMap<i32, &str> = HashMap::new();
        for s in deep::sites_in(world, x, z, x, z) {
            out_puts.clear();
            s.column(x, z, &mut out_puts);
            for &(y, p) in &out_puts {
                if matches!(p, deep::Put::Set(_) | deep::Put::Seal(_)) {
                    col.insert(y, p.block());
                }
            }
        }
        for y in lo..=hi {
            let c = match col.get(&y) {
                Some(b) if b.starts_with("minecraft:air") => [20.0, 20.0, 24.0],
                Some(b) => look(b).0,
                None => [55.0, 55.0, 60.0],
            };
            let j = (hi - y) as usize;
            for k in 0..3 {
                rgb[(j * w + i) * 3 + k] = c[k] as u8;
            }
        }
    }
    write_big(out, w, h, &rgb, 4)
}

fn level(world: &Arc<continents::World>, x0: i32, z0: i32, size: i32, y: i32, out: &Path) -> Result<(), Box<dyn Error>> {
    let n = size as usize;
    let mut rgb = vec![0u8; n * n * 3];
    let sites = deep::sites_in(world, x0, z0, x0 + size, z0 + size);
    let mut puts = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let (x, z) = (x0 + i as i32, z0 + j as i32);
            let mut b = None;
            for s in &sites {
                if x < s.min[0] || x > s.max[0] || z < s.min[2] || z > s.max[2] {
                    continue;
                }
                puts.clear();
                s.column(x, z, &mut puts);
                if let Some(&(_, p)) = puts.iter().rev().find(|(py, p)| *py == y && matches!(p, deep::Put::Set(_) | deep::Put::Seal(_))) {
                    b = Some(p.block());
                }
            }
            let c = match b {
                Some(b) if b.starts_with("minecraft:air") => [20.0, 20.0, 24.0],
                Some(b) => look(b).0,
                None => [55.0, 55.0, 60.0],
            };
            for k in 0..3 {
                rgb[(j * n + i) * 3 + k] = c[k] as u8;
            }
        }
    }
    write_big(out, n, n, &rgb, 4)
}

/// The map: the ground shaded, each site's box in its kind's colour, the rivers' courses drawn.
fn map(world: &Arc<continents::World>, x0: i32, z0: i32, size: i32, out: &Path) -> Result<(), Box<dyn Error>> {
    let n = 1024usize;
    let step = f64::from(size) / n as f64;
    let mut rgb = vec![0u8; n * n * 3];
    let mut heights = vec![0f64; n * n];
    for j in 0..n {
        for i in 0..n {
            let c = world.column(x0 + (i as f64 * step) as i32, z0 + (j as f64 * step) as i32);
            heights[j * n + i] = if c.ground < 63.0 { -1.0 } else { f64::from(c.ground) };
        }
    }
    for j in 0..n {
        for i in 0..n {
            let h = heights[j * n + i];
            let c = if h < 0.0 {
                [40u8, 60, 110]
            } else {
                let dx = heights[j * n + (i + 1).min(n - 1)] - h;
                let s = (0.55 + (-dx) * 0.04).clamp(0.2, 0.9);
                let g = (100.0 + (h - 63.0) * 0.6).min(220.0) * s;
                [g as u8, (g * 1.05).min(255.0) as u8, (g * 0.85) as u8]
            };
            rgb[(j * n + i) * 3..(j * n + i) * 3 + 3].copy_from_slice(&c);
        }
    }
    // the regions, tinted by their kind and strength where they restyle the caves
    let regions = deep::region::regions_in(world, x0, z0, x0 + size, z0 + size);
    for j in 0..n {
        for i in 0..n {
            let (x, z) = (f64::from(x0) + i as f64 * step, f64::from(z0) + j as f64 * step);
            if heights[j * n + i] < 0.0 {
                continue;
            }
            if let Some((k, w)) = deep::region::strongest(&regions, x, z)
                && deep::region::suits(world, x as i32, z as i32).is_some()
            {
                let c = kind_colour(regions[k].style.ty());
                let a = 0.55 * w;
                let px = &mut rgb[(j * n + i) * 3..(j * n + i) * 3 + 3];
                for q in 0..3 {
                    px[q] = (f64::from(px[q]) * (1.0 - a) + f64::from(c[q]) * a) as u8;
                }
            }
        }
    }
    let hearts: Vec<_> = regions.iter().filter_map(|r| r.heart.clone()).collect();
    let mut put = |x: f64, z: f64, c: [u8; 3]| {
        let (i, j) = (((x - f64::from(x0)) / step) as i64, ((z - f64::from(z0)) / step) as i64);
        if i >= 0 && j >= 0 && (i as usize) < n && (j as usize) < n {
            let k = (j as usize * n + i as usize) * 3;
            rgb[k..k + 3].copy_from_slice(&c);
        }
    };
    // each heart's outline, in white
    for h in &hearts {
        let mut t = 0.0;
        while t < std::f64::consts::TAU {
            put(h.c[0] + h.a[0] * t.cos(), h.c[1] + h.a[1] * t.sin(), [255, 255, 255]);
            t += step / h.a[0].max(h.a[1]);
        }
    }
    for s in deep::sites_in(world, x0, z0, x0 + size, z0 + size) {
        let c = kind_colour(s.ty);
        if let deep::Plan::River(r) = &s.plan {
            for p in r.points() {
                for d in -1..=1 {
                    put(p[0] + f64::from(d) * step, p[1], c);
                    put(p[0], p[1] + f64::from(d) * step, c);
                }
            }
            for &(k, _) in &r.cascades {
                let p = r.points()[k];
                for d in -2..=2 {
                    put(p[0] + f64::from(d) * step, p[1] + f64::from(d) * step, [255, 255, 255]);
                }
            }
        }
        let (a, b) = (s.min, s.max);
        let mut t = 0.0;
        while t <= 1.0 {
            for (x, z) in [
                (f64::from(a[0]) + t * f64::from(b[0] - a[0]), f64::from(a[2])),
                (f64::from(a[0]) + t * f64::from(b[0] - a[0]), f64::from(b[2])),
                (f64::from(a[0]), f64::from(a[2]) + t * f64::from(b[2] - a[2])),
                (f64::from(b[0]), f64::from(a[2]) + t * f64::from(b[2] - a[2])),
            ] {
                put(x, z, c);
            }
            t += step / f64::from((b[0] - a[0]).max(b[2] - a[2]).max(1));
        }
    }
    write_png(out, n, n, &rgb)
}

/// The census: the sites over a square (x z, half-size r), by kind, with each kind's figures.
fn census(world: &Arc<continents::World>, x: i32, z: i32, r: i32) {
    let sites = deep::sites_in(world, x - r, z - r, x + r, z + r);
    let area = (2.0 * f64::from(r) / 1000.0).powi(2);
    println!("{} deep sites over {:.0} km² ({:.2} a km²)", sites.len(), area, sites.len() as f64 / area);
    for t in deep::Type::ALL {
        let of: Vec<&deep::Deep> = sites.iter().filter(|s| s.ty == t).collect();
        println!("  {:9} {:3}", t.name(), of.len());
    }
    for s in &sites {
        let size = [s.max[0] - s.min[0] + 1, s.max[1] - s.min[1] + 1, s.max[2] - s.min[2] + 1];
        let extra = match &s.plan {
            deep::Plan::River(r) => format!(
                "length {} levels {}..{} cascades {:?}",
                r.points().len() * 4,
                r.levels().first().copied().unwrap_or(0),
                r.levels().last().copied().unwrap_or(0),
                r.cascades.iter().map(|c| c.1).collect::<Vec<_>>()
            ),
            _ => String::new(),
        };
        println!(
            "  {:9} at {} {} {} .. {} {} {} (size {}x{}x{}) {extra}",
            s.ty.name(),
            s.min[0],
            s.min[1],
            s.min[2],
            s.max[0],
            s.max[1],
            s.max[2],
            size[0],
            size[1],
            size[2]
        );
    }
}

/// Why each cell over a square has the site it has, or none, counted.
fn why(world: &Arc<continents::World>, x: i32, z: i32, r: i32) {
    let cell = |p: i32| ((f64::from(p) + continents::tile::SIZE / 2.0) / deep::CELL).floor() as i64;
    let mut count: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    for j in cell(z - r)..=cell(z + r) {
        for i in cell(x - r)..=cell(x + r) {
            // the map about the cell first (its columns' cost is the map's, not the caves')
            let (ox, oz) = (deep::origin(i), deep::origin(j));
            for k in 0..9 {
                let _ = world.cached_column((ox + deep::CELL * f64::from(k % 3) / 2.0) as i32, (oz + deep::CELL * f64::from(k / 3) / 2.0) as i32);
            }
            let t = std::time::Instant::now();
            let k = match deep::why(world, i, j) {
                Ok(s) => {
                    let ms = t.elapsed().as_secs_f64() * 1000.0;
                    println!("  {} cell {i} {j}: {ms:.0} ms", s.ty.name());
                    format!("ok {}", s.ty.name())
                }
                Err(e) => e,
            };
            *count.entry(k).or_default() += 1;
        }
    }
    for (k, n) in count {
        println!("{n:5}  {k}");
    }
}

/// A site's frames: the site whose box holds x z (or the n-th of a kind about it), cut through its roomiest column
/// both ways, a level through it at its roomiest height, and views from inside it four ways.
fn site_frames(world: &Arc<continents::World>, x: i32, z: i32, kind: Option<&str>, prefix: &str) -> Result<(), Box<dyn Error>> {
    let sites = deep::sites_in(world, x - 4096, z - 4096, x + 4096, z + 4096);
    let s = sites
        .iter()
        .filter(|s| kind.is_none_or(|k| s.ty.name() == k))
        .min_by_key(|s| {
            let (cx, cz) = ((s.min[0] + s.max[0]) / 2, (s.min[2] + s.max[2]) / 2);
            i64::from(cx - x).pow(2) + i64::from(cz - z).pow(2)
        })
        .ok_or("no site there")?;
    // the air in each column, and at each height
    let mut best = (0usize, [0i32; 2]);
    let mut by_y: HashMap<i32, usize> = HashMap::new();
    let mut puts = Vec::new();
    for pz in s.min[2]..=s.max[2] {
        for px in s.min[0]..=s.max[0] {
            puts.clear();
            s.column(px, pz, &mut puts);
            let mut col: HashMap<i32, &str> = HashMap::new();
            for &(y, p) in &puts {
                if matches!(p, deep::Put::Set(_) | deep::Put::Seal(_)) {
                    col.insert(y, p.block());
                }
            }
            let air: Vec<i32> = col.iter().filter(|(_, b)| b.starts_with("minecraft:air")).map(|(y, _)| *y).collect();
            for y in &air {
                *by_y.entry(*y).or_default() += 1;
            }
            if air.len() > best.0 {
                best = (air.len(), [px, pz]);
            }
        }
    }
    let [bx, bz] = best.1;
    let y = by_y.iter().max_by_key(|(_, n)| **n).map_or(-30, |(y, _)| *y);
    println!(
        "{} at {} {} {} .. {} {} {}; roomiest column {bx} {bz} ({} air), roomiest height {y}",
        s.ty.name(),
        s.min[0],
        s.min[1],
        s.min[2],
        s.max[0],
        s.max[1],
        s.max[2],
        best.0
    );
    slice(world, [s.min[0] - 4, bz], [s.max[0] + 4, bz], -64, 0, Path::new(&format!("{prefix}_x.png")))?;
    slice(world, [bx, s.min[2] - 4], [bx, s.max[2] + 4], -64, 0, Path::new(&format!("{prefix}_z.png")))?;
    let size = (s.max[0] - s.min[0]).max(s.max[2] - s.min[2]) + 8;
    level(world, s.min[0] - 4, s.min[2] - 4, size, y, Path::new(&format!("{prefix}_level.png")))?;
    // the eye: at the roomiest height, in the column with air there and over it nearest the roomiest column
    let v = plan_volume(world, [bx - 80, -64, bz - 80], [160, 72, 160]);
    let mut at = [bx, bz];
    let mut near = i64::MAX;
    for pz in bz - 60..=bz + 60 {
        for px in bx - 60..=bx + 60 {
            if v.get([px, y, pz]) == Vox::Air && v.get([px, y + 1, pz]) == Vox::Air && v.get([px, y + 2, pz]) == Vox::Air {
                let d = i64::from(px - bx).pow(2) + i64::from(pz - bz).pow(2);
                if d < near {
                    near = d;
                    at = [px, pz];
                }
            }
        }
    }
    let (bx, bz, eye) = (at[0], at[1], y - 1);
    let lights = v.vox.iter().filter(|x| matches!(x, Vox::Solid(id) if look(&v.names[*id as usize]).1 > 0)).count();
    let lit = v.light.iter().filter(|l| **l > 0).count();
    println!("eye {bx} {} {bz}; {} kinds of block, {lights} light sources, {lit} lit blocks", eye + 1, v.names.len());
    for (k, yaw) in [0, 90, 180, 270].into_iter().enumerate() {
        let e = [f64::from(bx) + 0.5, f64::from(eye) + 1.6, f64::from(bz) + 0.5];
        render_view(&v, e, f64::from(yaw), 0.0, 11, Path::new(&format!("{prefix}_shape{k}.png")))?;
        render_view(&v, e, f64::from(yaw), 0.0, 0, Path::new(&format!("{prefix}_view{k}.png")))?;
    }
    Ok(())
}

pub fn run(args: &[&str]) -> Result<(), Box<dyn Error>> {
    let num = |s: &str| -> Result<i32, Box<dyn Error>> { s.parse::<i32>().map_err(|_| format!("not a number: {s}").into()) };
    let world = |s: &str| -> Result<Arc<continents::World>, Box<dyn Error>> { Ok(continents::world(s.parse::<i64>()?)) };
    match args {
        ["census", seed, x, z, r] => census(&world(seed)?, num(x)?, num(z)?, num(r)?),
        ["regions", seed, x, z, r] => {
            let w = world(seed)?;
            let (x, z, r) = (num(x)?, num(z)?, num(r)?);
            let mut all = deep::region::regions_in(&w, x - r, z - r, x + r, z + r);
            all.sort_by(|a, b| (a.c[0] - f64::from(x)).hypot(a.c[1] - f64::from(z)).total_cmp(&(b.c[0] - f64::from(x)).hypot(b.c[1] - f64::from(z))));
            for g in all {
                let heart = g.heart.as_ref().map_or(String::from("no heart"), |h| {
                    format!("heart at {:.0} {:.0}, {:.0}x{:.0}, floor {}{}", h.c[0], h.c[1], 2.0 * h.a[0], 2.0 * h.a[1], h.yf, h.lake.map_or(String::new(), |l| format!(", lake at {l}")))
                });
                println!("{:9} at {:.0} {:.0}, radius {:.0}: {heart}", g.style.ty().name(), g.c[0], g.c[1], g.r);
            }
        }
        ["site", seed, x, z, prefix] => site_frames(&world(seed)?, num(x)?, num(z)?, None, prefix)?,
        ["site", seed, x, z, kind, prefix] => site_frames(&world(seed)?, num(x)?, num(z)?, Some(kind), prefix)?,
        ["why", seed, x, z, r] => why(&world(seed)?, num(x)?, num(z)?, num(r)?),
        ["map", seed, x, z, size, out] => map(&world(seed)?, num(x)?, num(z)?, num(size)?, Path::new(out))?,
        ["section", seed, x0, z0, x1, z1, out] => slice(&world(seed)?, [num(x0)?, num(z0)?], [num(x1)?, num(z1)?], -64, 0, Path::new(out))?,
        ["level", seed, x, z, size, y, out] => level(&world(seed)?, num(x)?, num(z)?, num(size)?, num(y)?, Path::new(out))?,
        ["view", seed, x, y, z, yaw, pitch, out] => {
            let w = world(seed)?;
            let (x, y, z) = (num(x)?, num(y)?, num(z)?);
            let v = plan_volume(&w, [x - 80, -64, z - 80], [160, 72, 160]);
            render_view(&v, [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5], num(yaw)?.into(), num(pitch)?.into(), 0, Path::new(out))?;
        }
        ["view-dump", dump, x, y, z, yaw, pitch, out] => {
            let v = dump_volume(Path::new(dump))?;
            let (x, y, z) = (num(x)?, num(y)?, num(z)?);
            // (VIEW_AMBIENT=N: a light level everywhere, as the game's brightness slider gives, to see shapes in the dark)
            let ambient = std::env::var("VIEW_AMBIENT").ok().and_then(|a| a.parse().ok()).unwrap_or(0);
            render_view(&v, [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5], num(yaw)?.into(), num(pitch)?.into(), ambient, Path::new(out))?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

pub const USAGE: &str = "ranges-preview deep census SEED X Z R
ranges-preview deep regions SEED X Z R
ranges-preview deep why SEED X Z R
ranges-preview deep site SEED X Z [KIND] OUT_PREFIX
ranges-preview deep map SEED X Z SIZE OUT.png
ranges-preview deep section SEED X0 Z0 X1 Z1 OUT.png
ranges-preview deep level SEED X Z SIZE Y OUT.png
ranges-preview deep view SEED X Y Z YAW PITCH OUT.png
ranges-preview deep view-dump DUMP.txt X Y Z YAW PITCH OUT.png";
