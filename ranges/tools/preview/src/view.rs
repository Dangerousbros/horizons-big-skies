//! Views inside the upper tier's caves (docs/caves-upper.md 7): a perspective picture at eye height, ray-cast
//! through the blocks and lit as the game lights them without a shader. Block light from the blocks that give it
//! (sea lanterns, lava, ...), spread a level a block through air and through what lets light by (clear ice, snow
//! layers, dripstone); daylight straight down from the sky through the same, then spread the same way. Clear ice is
//! drawn see-through (tinted), as the game draws it.
//!
//! The blocks are the map's own (the tier's spans over plain stone, with the tier's decoration), or an engine dump
//! (`cave_probe` with CAVE_PROBE_DUMP: "x y z name" lines, stone and deepslate left out), which has vanilla's caves
//! and everything else the game places.
use crate::continents::{self, World, caves};
use crate::render::write_png;
use std::collections::{HashMap, VecDeque};
use std::error::Error;
use std::path::Path;
use std::sync::Arc;

/// A block's colour, the light it gives, whether light passes it, and how see-through it is drawn (0 opaque).
fn look(name: &str) -> ([f32; 3], u8, bool, f32) {
    let n = name.trim_start_matches("minecraft:");
    let base = n.split('[').next().unwrap_or(n);
    let c = |r: f32, g: f32, b: f32| [r, g, b];
    match base {
        "air" | "cave_air" | "void_air" => (c(0.0, 0.0, 0.0), 0, true, 1.0),
        "ice" => (c(150.0, 190.0, 250.0), 0, true, 0.55),
        "packed_ice" => (c(140.0, 175.0, 230.0), 0, false, 0.0),
        "blue_ice" => (c(95.0, 150.0, 235.0), 0, false, 0.0),
        "snow_block" | "powder_snow" => (c(240.0, 246.0, 250.0), 0, false, 0.0),
        "snow" => (c(240.0, 246.0, 250.0), 0, true, 0.0),
        "sea_lantern" => (c(215.0, 235.0, 230.0), 15, false, 0.0),
        "lava" => (c(207.0, 92.0, 20.0), 15, false, 0.0),
        "magma_block" => (c(142.0, 63.0, 31.0), 3, false, 0.0),
        "glow_lichen" => (c(112.0, 131.0, 120.0), 7, true, 0.0),
        "torch" | "wall_torch" | "lantern" => (c(250.0, 210.0, 120.0), 14, true, 0.0),
        "water" => (c(40.0, 70.0, 200.0), 0, true, 0.75),
        "stone" => (c(125.0, 125.0, 125.0), 0, false, 0.0),
        "deepslate" | "cobbled_deepslate" | "tuff" => (c(80.0, 80.0, 85.0), 0, false, 0.0),
        "andesite" => (c(136.0, 136.0, 137.0), 0, false, 0.0),
        "diorite" | "calcite" => (c(210.0, 210.0, 210.0), 0, false, 0.0),
        "granite" => (c(150.0, 105.0, 85.0), 0, false, 0.0),
        "gravel" => (c(131.0, 127.0, 126.0), 0, false, 0.0),
        "dirt" | "coarse_dirt" => (c(134.0, 96.0, 67.0), 0, false, 0.0),
        "grass_block" => (c(95.0, 140.0, 60.0), 0, false, 0.0),
        "sand" => (c(219.0, 207.0, 163.0), 0, false, 0.0),
        "red_sand" => (c(190.0, 102.0, 33.0), 0, false, 0.0),
        "sandstone" | "cut_sandstone" | "chiseled_sandstone" => (c(216.0, 201.0, 150.0), 0, false, 0.0),
        "smooth_sandstone" => (c(224.0, 212.0, 166.0), 0, false, 0.0),
        "red_sandstone" => (c(186.0, 99.0, 29.0), 0, false, 0.0),
        "terracotta" => (c(152.0, 94.0, 67.0), 0, false, 0.0),
        "orange_terracotta" => (c(161.0, 83.0, 37.0), 0, false, 0.0),
        "yellow_terracotta" => (c(186.0, 133.0, 35.0), 0, false, 0.0),
        "brown_terracotta" => (c(77.0, 51.0, 35.0), 0, false, 0.0),
        "red_terracotta" => (c(143.0, 61.0, 46.0), 0, false, 0.0),
        "white_terracotta" => (c(209.0, 178.0, 161.0), 0, false, 0.0),
        "light_gray_terracotta" => (c(135.0, 106.0, 97.0), 0, false, 0.0),
        "clay" => (c(160.0, 166.0, 179.0), 0, false, 0.0),
        "mud" => (c(60.0, 57.0, 60.0), 0, false, 0.0),
        "podzol" => (c(91.0, 63.0, 24.0), 0, false, 0.0),
        "moss_block" => (c(89.0, 109.0, 45.0), 0, false, 0.0),
        "bone_block" => (c(229.0, 225.0, 207.0), 0, false, 0.0),
        "cactus" => (c(85.0, 127.0, 43.0), 0, true, 0.0),
        "dead_bush" => (c(107.0, 79.0, 41.0), 0, true, 0.0),
        "sugar_cane" => (c(148.0, 192.0, 101.0), 0, true, 0.0),
        "lily_pad" => (c(32.0, 128.0, 48.0), 0, true, 0.0),
        "azalea" | "flowering_azalea" => (c(101.0, 124.0, 47.0), 0, true, 0.0),
        "jungle_log" => (c(85.0, 67.0, 25.0), 0, false, 0.0),
        "jungle_leaves" => (c(48.0, 118.0, 28.0), 0, true, 0.0),
        "pointed_dripstone" => (c(130.0, 100.0, 80.0), 0, true, 0.0),
        "dripstone_block" => (c(134.0, 107.0, 92.0), 0, false, 0.0),
        "basalt" | "smooth_basalt" => (c(72.0, 72.0, 78.0), 0, false, 0.0),
        "blackstone" => (c(42.0, 36.0, 44.0), 0, false, 0.0),
        b if b.ends_with("_ore") => (c(150.0, 120.0, 110.0), 0, false, 0.0),
        b if b.contains("leaves") || b.contains("grass") || b.contains("fern") => (c(60.0, 120.0, 50.0), 0, true, 0.0),
        b if b.contains("log") || b.contains("wood") => (c(100.0, 80.0, 50.0), 0, false, 0.0),
        _ => (c(128.0, 128.0, 128.0), 0, false, 0.0),
    }
}

/// A box of blocks: their names (by index), and light.
struct Volume {
    o: [i32; 3],
    n: [i32; 3],
    ids: Vec<u16>,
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

    fn from_blocks(o: [i32; 3], n: [i32; 3], mut block: impl FnMut([i32; 3]) -> String) -> Self {
        let mut names: Vec<String> = Vec::new();
        let mut by: HashMap<String, u16> = HashMap::new();
        let mut ids = vec![0u16; (n[0] * n[1] * n[2]) as usize];
        for y in 0..n[1] {
            for z in 0..n[2] {
                for x in 0..n[0] {
                    let name = block([o[0] + x, o[1] + y, o[2] + z]);
                    let id = *by.entry(name.clone()).or_insert_with(|| {
                        names.push(name);
                        (names.len() - 1) as u16
                    });
                    ids[((y * n[2] + z) * n[0] + x) as usize] = id;
                }
            }
        }
        let mut v = Volume { o, n, ids, names, light: Vec::new() };
        v.light_up();
        v
    }

    /// Torches set at the given spots (where there is air), and the light worked out again: for the views of caves
    /// that no daylight reaches, as a player with torches sees them.
    fn torches(&mut self, at: &[[i32; 3]]) {
        let id = self.names.iter().position(|n| n == "minecraft:torch").unwrap_or_else(|| {
            self.names.push("minecraft:torch".to_owned());
            self.names.len() - 1
        }) as u16;
        for &p in at {
            if let Some(i) = self.idx(p)
                && look(&self.names[self.ids[i] as usize]).3 >= 1.0
            {
                self.ids[i] = id;
            }
        }
        self.light_up();
    }

    /// Block light and daylight, each spread a level a block through what lets light by.
    fn light_up(&mut self) {
        let looks: Vec<_> = self.names.iter().map(|n| look(n)).collect();
        let pass: Vec<bool> = looks.iter().map(|l| l.2).collect();
        let (nx, ny, nz) = (self.n[0] as usize, self.n[1] as usize, self.n[2] as usize);
        let mut light = vec![0u8; self.ids.len()];
        let mut queue = VecDeque::new();
        for (i, &id) in self.ids.iter().enumerate() {
            if looks[id as usize].1 > 0 {
                light[i] = looks[id as usize].1;
                queue.push_back(i);
            }
        }
        // daylight: straight down each column from the top until something stops it
        for z in 0..nz {
            for x in 0..nx {
                for y in (0..ny).rev() {
                    let i = (y * nz + z) * nx + x;
                    if !pass[self.ids[i] as usize] {
                        break;
                    }
                    light[i] = 15;
                    queue.push_back(i);
                }
            }
        }
        while let Some(i) = queue.pop_front() {
            let l = light[i];
            if l <= 1 {
                continue;
            }
            let (x, rest) = (i % nx, i / nx);
            let (z, y) = (rest % nz, rest / nz);
            let mut go = |j: usize| {
                if pass[self.ids[j] as usize] && light[j] < l - 1 {
                    light[j] = l - 1;
                    queue.push_back(j);
                }
            };
            if x > 0 {
                go(i - 1)
            }
            if x + 1 < nx {
                go(i + 1)
            }
            if z > 0 {
                go(i - nx)
            }
            if z + 1 < nz {
                go(i + nx)
            }
            if y > 0 {
                go(i - nx * nz)
            }
            if y + 1 < ny {
                go(i + nx * nz)
            }
        }
        self.light = light;
    }
}

/// Vanilla's light curve with the brightness slider at its middle (a level 0..15 to 0..1).
fn bright(level: u8) -> f32 {
    let f = f32::from(level) / 15.0;
    let v = f / (4.0 - 3.0 * f);
    (v + (1.0 - (1.0 - v).powi(4)) * 0.5) / 1.5 * 0.96 + 0.04
}

/// The map's blocks in a box: the tier's spans over stone (air over the map's ground), and the tier's decoration.
fn map_volume(world: &Arc<World>, o: [i32; 3], mut n: [i32; 3]) -> Volume {
    // (up to the sky over the box's highest ground, so daylight comes down whatever opens to it: a shaft, a crevasse)
    let mut top = o[1] + n[1];
    for z in (o[2]..o[2] + n[2]).step_by(4) {
        for x in (o[0]..o[0] + n[0]).step_by(4) {
            top = top.max(world.cached_column(x, z).ground.ceil() as i32 + 16);
        }
    }
    n[1] = (top - o[1]).min(320 - o[1]).max(n[1]);
    let mut cols: HashMap<(i32, i32), (f32, Vec<Option<(&'static str, caves::Kind)>>)> = HashMap::new();
    for z in o[2] - 1..o[2] + n[2] + 1 {
        for x in o[0] - 1..o[0] + n[0] + 1 {
            let g = world.cached_column(x, z).ground;
            cols.insert((x, z), (g, caves::upper::column_blocks(world, x, z, o[1], o[1] + n[1])));
        }
    }
    let base = |p: [i32; 3]| -> &'static str {
        match cols.get(&(p[0], p[2])) {
            Some((g, b)) => {
                let i = p[1] - o[1];
                if i >= 0 && (i as usize) < b.len() && let Some((name, _)) = b[i as usize] {
                    return name;
                }
                if (p[1] as f32) < *g { "minecraft:stone" } else { "minecraft:air" }
            }
            None => "minecraft:stone",
        }
    };
    let mut deco: HashMap<[i32; 3], &'static str> = HashMap::new();
    for cz in o[2].div_euclid(16)..=(o[2] + n[2]).div_euclid(16) {
        for cx in o[0].div_euclid(16)..=(o[0] + n[0]).div_euclid(16) {
            let mut look = |p: [i32; 3]| caves::cell(base(p).split('[').next().unwrap_or(""));
            let mut plan = Vec::new();
            caves::upper::decorate(world, cx * 16, cz * 16, &mut look, &mut plan);
            for (p, b) in plan {
                deco.insert(p, b);
            }
        }
    }
    Volume::from_blocks(o, n, |p| deco.get(&p).copied().unwrap_or_else(|| base(p)).to_owned())
}

/// An engine dump's blocks in a box (stone where the dump has none).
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
    Ok(Volume::from_blocks(lo, n, |p| blocks.remove(&p).unwrap_or_else(|| "minecraft:stone".to_owned())))
}

/// A dump with the 50ff1db build's cold-cave icing laid over it (for the glacier face's "before": the old rule, a
/// random 40% packed ice and 6% blue ice on every rock face by air under the map's ground, cliffs included).
fn old_icing(world: &Arc<World>, path: &Path, out: &Path) -> Result<(), Box<dyn Error>> {
    let text = std::fs::read_to_string(path)?;
    let mut blocks: HashMap<[i32; 3], String> = HashMap::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let (Some(x), Some(y), Some(z), Some(name)) = (it.next(), it.next(), it.next(), it.next()) else { continue };
        blocks.insert([x.parse()?, y.parse()?, z.parse()?], name.to_owned());
    }
    let seed = world.seed();
    let is_air = |b: Option<&String>| b.is_some_and(|n| n == "minecraft:air" || n == "minecraft:cave_air");
    let solid = |b: Option<&String>| b.is_none_or(|n| n == "minecraft:stone" || n == "minecraft:andesite" || n == "minecraft:diorite" || n == "minecraft:granite" || n == "minecraft:tuff" || n == "minecraft:deepslate");
    let mut put = Vec::new();
    for (&[x, y, z], name) in &blocks {
        if name != "minecraft:air" && name != "minecraft:cave_air" {
            continue;
        }
        let (x0, z0) = (x & !15, z & !15);
        let cold = [(0, 0), (15, 0), (0, 15), (15, 15), (8, 8)].iter().any(|&(dx, dz)| {
            let c = world.cached_column(x0 + dx, z0 + dz);
            f64::from(c.ground) > continents::surface::snow_line(f64::from(c.temperature)) - 12.0
        });
        let c = world.cached_column(x, z);
        if !cold || f64::from(c.ground) <= continents::surface::snow_line(f64::from(c.temperature)) - 12.0 {
            continue;
        }
        let g = c.ground as i32;
        if y >= g - 2 || y < g - 48 {
            continue;
        }
        let depth = g - y;
        for (ox, oy, oz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
            let p = [x + ox, y + oy, z + oz];
            if p[0] >> 4 != x >> 4 || p[2] >> 4 != z >> 4 || !solid(blocks.get(&p)) {
                continue;
            }
            let u = caves::upper::hash(seed ^ 0x1CE2, p[0], p[1], p[2]);
            if depth > 14 && u < 0.06 {
                put.push((p, "minecraft:blue_ice"));
            } else if u < 0.4 {
                put.push((p, "minecraft:packed_ice"));
            }
        }
    }
    let _ = is_air;
    for (p, b) in put {
        blocks.insert(p, b.to_owned());
    }
    let mut text = String::new();
    for (p, b) in &blocks {
        text.push_str(&format!("{} {} {} {b}\n", p[0], p[1], p[2]));
    }
    std::fs::write(out, text)?;
    Ok(())
}

/// A view from a point, looking along yaw (degrees from +x toward +z) and pitch (degrees up), 960 by 600.
fn render(v: &Volume, eye: [f64; 3], yaw: f64, pitch: f64, out: &Path) -> Result<(), Box<dyn Error>> {
    let (w, h) = (960usize, 600usize);
    let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
    let fwd = [yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos()];
    let right = [-yaw.sin(), 0.0, yaw.cos()];
    let up = [
        right[1] * fwd[2] - right[2] * fwd[1],
        right[2] * fwd[0] - right[0] * fwd[2],
        right[0] * fwd[1] - right[1] * fwd[0],
    ];
    let tan = (80f64.to_radians() / 2.0).tan();
    let looks: Vec<_> = v.names.iter().map(|n| look(n)).collect();
    let mut rgb = vec![0u8; w * h * 3];
    for j in 0..h {
        for i in 0..w {
            let sx = (2.0 * (i as f64 + 0.5) / w as f64 - 1.0) * tan;
            let sy = (1.0 - 2.0 * (j as f64 + 0.5) / h as f64) * tan * h as f64 / w as f64;
            let mut d = [fwd[0] + right[0] * sx + up[0] * sy, fwd[1] + right[1] * sx + up[1] * sy, fwd[2] + right[2] * sx + up[2] * sy];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            d = [d[0] / l, d[1] / l, d[2] / l];
            let px = cast(v, &looks, eye, d);
            for k in 0..3 {
                rgb[(j * w + i) * 3 + k] = (px[k] * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
    write_png(out, w, h, &rgb)
}

/// One ray: through air, through clear ice and water (each tinting and adding a little of its own lit colour), to the
/// first opaque face; its colour lit by the light in front of it. Out of the box: the sky (where it is lit) or dark.
fn cast(v: &Volume, looks: &[([f32; 3], u8, bool, f32)], eye: [f64; 3], d: [f64; 3]) -> [f32; 3] {
    let mut p = [eye[0].floor() as i32, eye[1].floor() as i32, eye[2].floor() as i32];
    let step = [d[0].signum() as i32, d[1].signum() as i32, d[2].signum() as i32];
    let inv = [1.0 / d[0].abs().max(1e-9), 1.0 / d[1].abs().max(1e-9), 1.0 / d[2].abs().max(1e-9)];
    let mut t = [0.0; 3];
    for k in 0..3 {
        let frac = eye[k] - eye[k].floor();
        t[k] = if d[k] > 0.0 { (1.0 - frac) * inv[k] } else { frac * inv[k] };
    }
    let mut acc = [0.0f32; 3];
    let mut keep = 1.0f32;
    let mut last = p;
    let mut prev_id = None;
    let shade = |face: usize, s: i32| match (face, s) {
        (1, -1) => 1.0,
        (1, _) => 0.55,
        (0, _) => 0.8,
        _ => 0.68,
    };
    for _ in 0..600 {
        let k = if t[0] < t[1] && t[0] < t[2] { 0 } else if t[1] < t[2] { 1 } else { 2 };
        let before = p;
        p[k] += step[k];
        t[k] += inv[k];
        let Some(i) = v.idx(p) else {
            // (out of the box: sky if the last block was lit by day, else dark)
            let lit = v.idx(last).map_or(0, |i| v.light[i]);
            let sky = if lit >= 14 && d[1] > -0.2 { [0.62, 0.78, 0.95] } else { [0.0, 0.0, 0.0] };
            return [acc[0] + keep * sky[0], acc[1] + keep * sky[1], acc[2] + keep * sky[2]];
        };
        let id = v.ids[i];
        let (c, emit, _, through) = looks[id as usize];
        if through >= 1.0 {
            last = p;
            prev_id = None;
            continue;
        }
        let lit_level = if emit > 0 { emit } else { v.idx(before).map_or(0, |b| v.light[b]).max(v.light[i]) };
        let lit = bright(lit_level) * if emit > 0 { 1.0 } else { shade(k, step[k]) };
        if through > 0.0 {
            // a see-through block: only its faces show (inside a run of it, it only tints)
            if prev_id != Some(id) {
                let a = (1.0 - through) * keep;
                for q in 0..3 {
                    acc[q] += a * c[q] / 255.0 * lit;
                }
                keep *= through;
            } else {
                keep *= 0.97;
            }
            prev_id = Some(id);
            last = p;
            if keep < 0.03 {
                return acc;
            }
            continue;
        }
        for q in 0..3 {
            acc[q] += keep * c[q] / 255.0 * lit;
        }
        return acc;
    }
    acc
}

/// The roomiest spot near x z: the column with the most air between floor and roof at y, and its floor.
fn eye_near(v: &Volume, x: i32, y: i32, z: i32) -> [f64; 3] {
    let open = |p: [i32; 3]| v.idx(p).is_some_and(|i| look(&v.names[v.ids[i] as usize]).3 >= 1.0);
    let mut best = (i32::MIN, [x, y, z]);
    for dz in -6..=6 {
        for dx in -6..=6 {
            let (cx, cz) = (x + dx, z + dz);
            if !open([cx, y, cz]) || open([cx, y - 6, cz]) && open([cx, y - 7, cz]) {
                continue;
            }
            let mut f = y;
            while f > v.o[1] && f > y - 6 && open([cx, f - 1, cz]) {
                f -= 1;
            }
            let mut r = y;
            while r < v.o[1] + v.n[1] - 1 && open([cx, r + 1, cz]) {
                r += 1;
            }
            // (room about it at eye height: no block within 3 across)
            let clear = (-3..=3).flat_map(|i| (-3..=3).map(move |k| (i, k))).filter(|&(i, k)| open([cx + i, f + 1, cz + k])).count() as i32;
            let score = (r - f).min(40) + 2 * clear - dx.abs() - dz.abs();
            if score > best.0 {
                best = (score, [cx, f, cz]);
            }
        }
    }
    [f64::from(best.1[0]) + 0.5, f64::from(best.1[1]) + 1.62, f64::from(best.1[2]) + 0.5]
}

/// The nearest ice cavern's showpieces, each a view: down the hall into the great chamber, across a chasm's bridge,
/// up into the pillar forest, into a grotto, and through a narrows.
fn tour(world: &Arc<World>, x: i32, z: i32, prefix: &str) -> Result<(), Box<dyn Error>> {
    use caves::upper::cavern;
    let c = cavern::caverns_near(world, x, z, 1200)
        .into_iter()
        .min_by(|a, b| {
            let d = |c: &cavern::Cavern| (c.pts[0][0] - f64::from(x)).hypot(c.pts[0][1] - f64::from(z));
            d(a).total_cmp(&d(b))
        })
        .ok_or("no ice cavern near")?;
    let n = c.pts.len();
    let m = (0..n).max_by(|&a, &b| c.pts[a][5].total_cmp(&c.pts[b][5])).unwrap();
    let dir = |k: usize| {
        let (a, b) = if k + 1 < n { (c.pts[k], c.pts[k + 1]) } else { (c.pts[k - 1], c.pts[k]) };
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dz).max(1e-9);
        (dx / l, dz / l)
    };
    let yaw_to = |from: [f64; 2], to: [f64; 2]| (to[1] - from[1]).atan2(to[0] - from[0]).to_degrees();
    let mut shots: Vec<(String, [f64; 3], f64, f64)> = Vec::new();
    // down the hall into the chamber, and the chamber from a ledge at its end
    let k0 = m.saturating_sub(12).max(2);
    let p = c.pts[k0];
    shots.push(("hall".into(), [p[0], p[2] + 3.0, p[1]], yaw_to([p[0], p[1]], [c.pts[m][0], c.pts[m][1]]), 4.0));
    let k1 = m.saturating_sub(5).max(2);
    let p = c.pts[k1];
    let far = c.pts[(m + 5).min(n - 1)];
    shots.push(("chamber".into(), [p[0], p[2] + 3.0, p[1]], yaw_to([p[0], p[1]], [far[0], far[1]]), 10.0));
    // across a bridge of the chamber's chasm, from its end
    if let Some(ch) = c.chasms.iter().min_by_key(|ch| ch.a.abs_diff(m)) {
        let bp = ch.bridges[0];
        let k = bp.floor() as usize;
        let t = bp - k as f64;
        let q: Vec<f64> = (0..5).map(|i| c.pts[k][i] + t * (c.pts[k + 1][i] - c.pts[k][i])).collect();
        let (dx, dz) = dir(k);
        let (nx, nz) = (-dz, dx);
        let off = q[4] * 0.62;
        let e = [q[0] - nx * off, q[2] + 3.0, q[1] - nz * off];
        shots.push(("bridge".into(), e, yaw_to([e[0], e[2]], [q[0], q[1]]), -14.0));
        // and along the chasm from its rim, down into the gallery
        let e2 = [q[0] - nx * q[4] * 0.45 - dx * 10.0, q[2] + 3.0, q[1] - nz * q[4] * 0.45 - dz * 10.0];
        shots.push(("chasm".into(), e2, yaw_to([e2[0], e2[2]], [q[0] + dx * 8.0, q[1] + dz * 8.0]), -32.0));
    }
    // up into the pillar forest, off the middle of the chamber
    let k = (m + 4).min(n - 2);
    let (dx, dz) = dir(k);
    let p = c.pts[k];
    let e = [p[0] + dz * p[4] * 0.45, p[2] + 6.0, p[1] - dx * p[4] * 0.45];
    shots.push(("pillars".into(), e, yaw_to([e[0], e[2]], [c.pts[m][0], c.pts[m][1]]), 32.0));
    // a shaft of daylight in the chamber, from the floor 14 blocks off, looking at where its light falls and up it
    if let Some(sh) = c.shafts.iter().filter(|q| q[2] >= 3.0 && q[3] >= c.pts[m][2] - 1.0).min_by(|a, b| {
        let d = |q: &&[f64; 4]| (q[0] - c.pts[m][0]).hypot(q[1] - c.pts[m][1]);
        d(a).total_cmp(&d(b))
    }) {
        let (dx, dz) = dir(m);
        let e = [sh[0] - dx * 14.0, sh[3] + 3.0, sh[1] - dz * 14.0];
        let yaw = yaw_to([e[0], e[2]], [sh[0], sh[1]]);
        shots.push(("shaft".into(), e, yaw, 12.0));
        shots.push(("shaft-up".into(), e, yaw, 48.0));
    }
    // into a grotto, from the hall
    if let Some(g) = c.grottos.first() {
        let k = (0..n).min_by(|&a, &b| {
            let d = |k: usize| (c.pts[k][0] - g[0]).hypot(c.pts[k][1] - g[1]);
            d(a).total_cmp(&d(b))
        }).unwrap();
        let p = c.pts[k];
        shots.push(("grotto".into(), [p[0], p[2] + 3.0, p[1]], yaw_to([p[0], p[1]], [g[0], g[1]]), 4.0));
    }
    // through a narrows
    if let Some(k) = (0..n).max_by(|&a, &b| c.pts[a][6].total_cmp(&c.pts[b][6])).filter(|&k| c.pts[k][6] > 0.5) {
        let k0 = k.saturating_sub(4);
        let p = c.pts[k0];
        shots.push(("narrows".into(), [p[0], p[2] + 3.0, p[1]], yaw_to([p[0], p[1]], [c.pts[k][0], c.pts[k][1]]), 4.0));
    }
    // every shaft into the chamber and the chasm, each from the spot on the floor 14 to 30 off with the clearest
    // view of the light falling to its foot (a free line to it, through no pillar)
    for (si, sh) in c.shafts.iter().enumerate().filter(|(_, q)| q[2] >= 3.0) {
        let (sx, sy, sz) = (sh[0] as i32, sh[3] as i32, sh[1] as i32);
        let v = map_volume(world, [sx - 48, sy - 24, sz - 48], [96, 96, 96]);
        let free = |p: [i32; 3]| v.idx(p).is_some_and(|i| look(&v.names[v.ids[i] as usize]).3 >= 1.0);
        let mut best: Option<(f64, [f64; 3])> = None;
        for k in 0..24 {
            let a = f64::from(k) * std::f64::consts::TAU / 24.0;
            for dist in [30.0, 24.0, 18.0, 14.0] {
                let (ex, ez) = (sh[0] + a.cos() * dist, sh[1] + a.sin() * dist);
                // its floor: the first air over solid, near the shaft's foot's height
                let Some(fy) = (sy - 12..sy + 24).find(|&y| !free([ex as i32, y - 1, ez as i32]) && free([ex as i32, y, ez as i32]) && free([ex as i32, y + 1, ez as i32]) && free([ex as i32, y + 2, ez as i32])) else {
                    continue;
                };
                let eye = [ex, f64::from(fy) + 1.6, ez];
                let to = [sh[0], sh[3] + 5.0, sh[1]];
                let steps = (dist * 2.0) as i32;
                let clear = (1..steps).all(|t| {
                    let f = f64::from(t) / f64::from(steps);
                    free([(eye[0] + (to[0] - eye[0]) * f).floor() as i32, (eye[1] + (to[1] - eye[1]) * f).floor() as i32, (eye[2] + (to[2] - eye[2]) * f).floor() as i32])
                });
                if clear && best.is_none_or(|b| dist > b.0) {
                    best = Some((dist, eye));
                }
            }
        }
        if let Some((dist, eye)) = best {
            let yaw = yaw_to([eye[0], eye[2]], [sh[0], sh[1]]);
            let pitch = ((sh[3] + 14.0 - eye[1]) / dist).atan().to_degrees();
            let out = format!("{prefix}light-{si}.png");
            render(&v, eye, yaw, pitch, Path::new(&out))?;
            println!("light-{si}: shaft at {sx} {sz} r {:.0} onto {sy}, eye {:.0} {:.0} {:.0}, yaw {yaw:.0}, pitch {pitch:.0}", sh[2], eye[0], eye[1], eye[2]);
        } else {
            println!("light-{si}: shaft at {sx} {sz}: no clear view");
        }
        // and up it, from its foot's edge
        let a = (sh[1] - c.pts[m][1]).atan2(sh[0] - c.pts[m][0]);
        let e = [sh[0] + a.cos() * (sh[2] + 1.5), sh[3] + 3.0, sh[1] + a.sin() * (sh[2] + 1.5)];
        let eye = eye_near(&v, e[0] as i32, e[1] as i32, e[2] as i32);
        let yaw = yaw_to([eye[0], eye[2]], [sh[0], sh[1]]);
        let out = format!("{prefix}sky-{si}.png");
        render(&v, eye, yaw, 72.0, Path::new(&out))?;
        println!("sky-{si}: eye {:.0} {:.0} {:.0}, yaw {yaw:.0}, pitch 72", eye[0], eye[1], eye[2]);
    }
    for (name, e, yaw, pitch) in shots {
        let (ex, ey, ez) = (e[0] as i32, e[1] as i32, e[2] as i32);
        let v = map_volume(world, [ex - 96, ey - 56, ez - 96], [192, 136, 192]);
        let eye = eye_near(&v, ex, ey, ez);
        let out = format!("{prefix}{name}.png");
        render(&v, eye, yaw, pitch, Path::new(&out))?;
        println!("{name}: eye {:.0} {:.0} {:.0}, yaw {yaw:.0}, pitch {pitch:.0} -> {out}", eye[0], eye[1], eye[2]);
    }
    Ok(())
}

pub fn run(args: &[&str]) -> Result<(), Box<dyn Error>> {
    let num = |s: &str| -> Result<i32, Box<dyn Error>> { s.parse::<i32>().map_err(|_| format!("not a number: {s}").into()) };
    match args {
        // a view in the map's blocks: the box is 192 wide and 128 tall round the eye
        [seed, x, y, z, yaw, pitch, out] => {
            let world = continents::world(seed.parse::<i64>()?);
            let (x, y, z) = (num(x)?, num(y)?, num(z)?);
            let v = map_volume(&world, [x - 96, y - 48, z - 96], [192, 128, 192]);
            let eye = eye_near(&v, x, y, z);
            println!("eye {:.1} {:.1} {:.1}", eye[0], eye[1], eye[2]);
            render(&v, eye, num(yaw)?.into(), num(pitch)?.into(), Path::new(out))?;
        }
        ["dump", dump, x, y, z, yaw, pitch, out] => {
            let v = dump_volume(Path::new(dump))?;
            let (x, y, z) = (num(x)?, num(y)?, num(z)?);
            render(&v, [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5], num(yaw)?.into(), num(pitch)?.into(), Path::new(out))?;
        }
        ["tour", seed, x, z, prefix] => tour(&continents::world(seed.parse::<i64>()?), num(x)?, num(z)?, prefix)?,
        ["desert", seed, x, z, prefix] => desert_tour(&continents::world(seed.parse::<i64>()?), num(x)?, num(z)?, prefix)?,
        ["old-icing", seed, dump, out] => old_icing(&continents::world(seed.parse::<i64>()?), Path::new(dump), Path::new(out))?,
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

pub const USAGE: &str = "ranges-preview inside SEED X Y Z YAW PITCH OUT.png   (in the map's blocks; the eye moved to the roomiest spot near)
ranges-preview inside dump DUMP.txt X Y Z YAW PITCH OUT.png
ranges-preview inside tour SEED X Z OUT_PREFIX   (the nearest ice cavern's showpieces)
ranges-preview inside old-icing SEED DUMP.txt OUT.txt
ranges-preview inside desert SEED X Z OUT_PREFIX   (the nearest desert caves: oasis, cactus pit, dune chamber, gallery)";

/// Views of the desert caves nearest x z (docs/caves-upper.md 0d): the nearest oasis (from its bank, over the pool
/// to the palms, and up at its skylight), cactus pit (from its rim), dune chamber and sandy gallery.
fn desert_tour(world: &Arc<World>, x: i32, z: i32, prefix: &str) -> Result<(), Box<dyn Error>> {
    use caves::upper::desert;
    let yaw_to = |e: [f64; 3], t: [f64; 2]| (t[1] - e[2]).atan2(t[0] - e[0]).to_degrees();
    // (torches: on the floor a step behind the eye and along the way it looks, every 8 blocks, as a player lights a
    // cave; none for the views lit by daylight)
    let lights = |e: [f64; 3], yaw: f64| -> Vec<[i32; 3]> {
        let (dx, dz) = (yaw.to_radians().cos(), yaw.to_radians().sin());
        [-1.0, 8.0, 16.0, 24.0, 32.0].iter().map(|&t| [(e[0] + dx * t) as i32, e[1] as i32 - 1, (e[2] + dz * t) as i32]).collect()
    };
    let shot = |name: &str, e: [f64; 3], yaw: f64, pitch: f64, torch: bool| -> Result<(), Box<dyn Error>> {
        let (ex, ey, ez) = (e[0] as i32, e[1] as i32, e[2] as i32);
        let mut v = map_volume(world, [ex - 72, ey - 40, ez - 72], [144, 96, 144]);
        if torch {
            v.torches(&lights(e, yaw));
        }
        let out = format!("{prefix}{name}.png");
        println!("{name}: eye {:.1} {:.1} {:.1} yaw {yaw:.0} pitch {pitch:.0} -> {out}", e[0], e[1], e[2]);
        render(&v, e, yaw, pitch, Path::new(&out))
    };
    let near = |a: f64, b: f64| (a - f64::from(x)).hypot(b - f64::from(z));
    if let Some(o) = desert::oases_near(world, x, z, 4000).into_iter().min_by(|a, b| near(a.x, a.z).total_cmp(&near(b.x, b.z))) {
        println!("oasis at {:.0} {:.0}: radius {:.0}, height {:.0}, floor {}, pool {:.0} {:.0} r {:.1}, skylight {:.0} {:.0}, {} palms",
            o.x, o.z, o.r, o.h, o.floor, o.pool[0], o.pool[1], o.pool[2], o.sky[0], o.sky[1], o.palms.len());
        // from the dome's side, square to the line from the pool to the skylight: the pool, the palms and the light
        let (ax, az) = (o.sky[0] - o.pool[0], o.sky[1] - o.pool[1]);
        let l = ax.hypot(az).max(1.0);
        let (px, pz) = (-az / l, ax / l);
        let e = [o.pool[0] + px * (o.pool[2] + 2.5), o.floor + 2.6, o.pool[1] + pz * (o.pool[2] + 2.5)];
        shot("oasis", e, yaw_to(e, [o.pool[0], o.pool[1]]), -12.0, false)?;
        let e2 = [o.pool[0] - ax / l * (o.pool[2] + 4.0), o.floor + 2.0, o.pool[1] - az / l * (o.pool[2] + 4.0)];
        shot("oasis-sky", e2, yaw_to(e2, [o.sky[0], o.sky[1]]), 30.0, false)?;
    }
    if let Some(p) = desert::pits_near(world, x, z, 4000).into_iter().min_by(|a, b| near(a.x, a.z).total_cmp(&near(b.x, b.z))) {
        println!("cactus pit at {:.0} {:.0}: radius {:.1}, depth {:.1}, ground {:.0}", p.x, p.z, p.r, p.depth, p.ground);
        let e = [p.x + p.r + 3.0, p.ground + 3.0, p.z + 0.5];
        shot("pit", e, 180.0, -28.0, false)?;
    }
    let mut best: Option<desert::Chamber> = None;
    let (ci, cj) = (x.div_euclid(desert::CHAMBER_CELL), z.div_euclid(desert::CHAMBER_CELL));
    for r in 0..40 {
        for j in cj - r..=cj + r {
            for i in ci - r..=ci + r {
                if (i - ci).abs().max((j - cj).abs()) != r {
                    continue;
                }
                if let Some(c) = desert::chamber_in(world, i, j)
                    && best.is_none_or(|b| c.r > b.r)
                {
                    best = Some(c);
                }
            }
        }
        if best.is_some_and(|b| b.r > 12.0) {
            break;
        }
    }
    if let Some(c) = best {
        println!("dune chamber at {:.0} {:.0}: radius {:.1}, height {:.1}, floor {}", c.x, c.z, c.r, c.h, c.floor);
        let e = [c.x - c.r * 0.75, c.floor + 3.5, c.z + 0.5];
        shot("dunes", e, 0.0, -4.0, true)?;
        // the gallery: from the chamber, the nearest column of a gallery's middle (its air the most of the level's)
        let mut g: Option<(i32, [f64; 3])> = None;
        for dz in (-160..=160).step_by(3) {
            for dx in (-160..=160).step_by(3) {
                let (gx, gz) = (c.x as i32 + dx, c.z as i32 + dz);
                if (f64::from(gx) - c.x).hypot(f64::from(gz) - c.z) < c.r + 6.0 {
                    continue;
                }
                let lvl = desert::level(world, gx, gz) as i32;
                let tall = caves::upper::column(world, gx, gz)
                    .iter()
                    .filter(|s| s.kind == caves::Kind::Desert && s.mode == caves::upper::Mode::Cut && s.lo == lvl)
                    .map(|s| s.hi - s.lo)
                    .max()
                    .unwrap_or(0);
                if tall >= 6 && g.is_none_or(|(t, _)| tall > t) {
                    g = Some((tall, [f64::from(gx) + 0.5, f64::from(lvl) + 2.6, f64::from(gz) + 0.5]));
                }
            }
        }
        if let Some((_, e)) = g {
            // (looking along the gallery: the way with the most air ahead)
            let mut v = map_volume(world, [e[0] as i32 - 72, e[1] as i32 - 40, e[2] as i32 - 72], [144, 96, 144]);
            let open = |p: [i32; 3]| v.idx(p).is_some_and(|i| look(&v.names[v.ids[i] as usize]).3 >= 1.0);
            let yaw = (0..16)
                .map(|k| f64::from(k) * 22.5)
                .max_by_key(|&a| {
                    let (dx, dz) = (a.to_radians().cos(), a.to_radians().sin());
                    (1..40).take_while(|&t| open([(e[0] + dx * f64::from(t)) as i32, e[1] as i32, (e[2] + dz * f64::from(t)) as i32])).count()
                })
                .unwrap_or(0.0);
            let out = format!("{prefix}gallery.png");
            println!("gallery: eye {:.1} {:.1} {:.1} yaw {yaw:.0} -> {out}", e[0], e[1], e[2]);
            v.torches(&lights(e, yaw));
            render(&v, e, yaw, -3.0, Path::new(&out))?;
        }
    }
    Ok(())
}
