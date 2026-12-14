//! The heart of a deep region (docs/caves.md 9): one colossal cavern at the region's middle, its floor near the deep
//! tier's foot and its vault near its top, open to every vanilla cave that runs into it (its shell keeps fluids out,
//! never air).
//!
//! - **Lush**: a forest under a far vault, round an underground lake: giant trees of jungle and mangrove logs on
//!   buttress roots, crowned with leaves hung with glow berries and roots, giant mushrooms among them, moss and azalea
//!   underfoot, and a sky of glowstone and shroomlight overhead, with hanging suns.
//! - **Crystal**: huge leaning shards of stained and clear glass, dozens of blocks long, each lit from inside by a
//!   core of froglight or sea lantern; calcite and smooth basalt round them, amethyst only at their feet.
//! - **Mushroom**: a forest of giant mushrooms in layered canopies on mycelium and podzol, shroomlight under every cap,
//!   spore blossoms hanging from caps and vault (their drifting spores the haze), its glow turned down till a share of
//!   the floor stays dark for vanilla's monsters.

use super::super::super::{World, ops};
use super::region::Style;
use super::{FLOOR, Put, TOP, clear_of_structures, fbm3, hash3, no, noise3, state};
use std::f64::consts::TAU;
use std::sync::Arc;

/// A thing standing in the cavern, drawn block by block: its box (x0 z0 x1 z1, y0 y1) and what it is.
#[derive(Clone, Debug)]
enum Thing {
    Tree(Tree),
    Mush(Mush),
    Shard(Shard),
    Sun(Sun),
}

impl Thing {
    fn bbox(&self) -> ([i32; 2], [i32; 2], [i32; 2]) {
        match self {
            Thing::Tree(t) => {
                let r = t.reach();
                ([(t.x - r).floor() as i32, (t.x + r).ceil() as i32], [(t.z - r).floor() as i32, (t.z + r).ceil() as i32], [t.base - 2, t.base + t.h + 9])
            }
            Thing::Mush(m) => {
                let r = m.caps.iter().map(|c| c.r).fold(m.stem, f64::max) + 1.0;
                ([(m.x - r).floor() as i32, (m.x + r).ceil() as i32], [(m.z - r).floor() as i32, (m.z + r).ceil() as i32], [m.base - 1, m.crown() + 2])
            }
            Thing::Shard(s) => {
                let b = s.tip();
                let w = s.w + 1.0;
                let lo = [s.a[0].min(b[0]) - w, s.a[1].min(b[1]) - w, s.a[2].min(b[2]) - w];
                let hi = [s.a[0].max(b[0]) + w, s.a[1].max(b[1]) + w, s.a[2].max(b[2]) + w];
                ([lo[0].floor() as i32, hi[0].ceil() as i32], [lo[2].floor() as i32, hi[2].ceil() as i32], [lo[1].floor() as i32, hi[1].ceil() as i32])
            }
            Thing::Sun(s) => {
                let r = s.r + 1.0;
                ([(s.c[0] - r).floor() as i32, (s.c[0] + r).ceil() as i32], [(s.c[2] - r).floor() as i32, (s.c[2] + r).ceil() as i32], [(s.c[1] - r).floor() as i32, (s.c[1] + r).ceil() as i32])
            }
        }
    }

    fn at(&self, seed: u64, x: i32, y: i32, z: i32) -> Option<&'static str> {
        match self {
            Thing::Tree(t) => t.at(seed, x, y, z),
            Thing::Mush(m) => m.at(seed, x, y, z),
            Thing::Shard(s) => s.at(x, y, z),
            Thing::Sun(s) => s.at(seed, x, y, z),
        }
    }
}

// ---- giant trees ------------------------------------------------------------------------------------------------------

/// A giant tree: its trunk's middle, foot, height and radius, its wood, and its branches (way, rise and length) with
/// a crown of leaves at each end and one at the top.
#[derive(Clone, Debug)]
struct Tree {
    x: f64,
    z: f64,
    base: i32,
    h: i32,
    r: f64,
    mangrove: bool,
    branches: Vec<(f64, f64, f64, f64)>,
    crowns: Vec<([f64; 3], f64, f64)>,
}

impl Tree {
    fn reach(&self) -> f64 {
        self.crowns.iter().map(|(c, rx, _)| (c[0] - self.x).hypot(c[2] - self.z) + rx).fold(self.r + 4.0, f64::max) + 1.0
    }

    fn log(&self, axis: &str) -> &'static str {
        state(format!("minecraft:{}_log[axis={axis}]", if self.mangrove { "mangrove" } else { "jungle" }))
    }

    fn at(&self, seed: u64, x: i32, y: i32, z: i32) -> Option<&'static str> {
        let (fx, fy, fz) = (f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5);
        let (dx, dz) = (fx - self.x, fz - self.z);
        let rho = dx.hypot(dz);
        let up = y - self.base;
        // the trunk, thinning a little upward
        if (-2..self.h).contains(&up) && rho <= self.r * (1.0 - 0.25 * f64::from(up.max(0)) / f64::from(self.h)) {
            return Some(self.log("y"));
        }
        // buttress roots: lobes flaring out over the foot
        if (-1..4).contains(&up) {
            let lobes = (5.0 * dz.atan2(dx) + self.x).cos();
            let reach = self.r + 3.5 * (1.0 - f64::from(up + 1) / 5.0) * (0.5 + 0.5 * lobes);
            if rho <= reach && lobes > -0.2 {
                return Some("minecraft:mangrove_roots[waterlogged=false]");
            }
        }
        // the branches: a log line from the trunk out and up
        for &(at, way, rise, len) in &self.branches {
            let (wx, wz) = (way.cos(), way.sin());
            let along = dx * wx + dz * wz;
            if along < self.r * 0.5 || along > len {
                continue;
            }
            let side = (-dx * wz + dz * wx).abs();
            let by = f64::from(self.base) + at + along * rise;
            if side <= 0.9 && (fy - by).abs() <= 0.9 {
                return Some(self.log(if wx.abs() > wz.abs() { "x" } else { "z" }));
            }
        }
        // the crowns, and what hangs under them
        for &(c, rx, ry) in &self.crowns {
            let q = ((fx - c[0]) / rx).powi(2) + ((fz - c[2]) / rx).powi(2) + ((fy - c[1]) / ry).powi(2);
            if q <= 1.0 {
                let holes = noise3(seed ^ 0x1EAF, fx, fy, fz, 4.0) < -0.35 && q > 0.55;
                if holes {
                    return None;
                }
                let leaf = if self.mangrove { "mangrove_leaves" } else if hash3(seed, x, y, z, 0xA2) < 0.3 { "azalea_leaves" } else { "jungle_leaves" };
                return Some(state(format!("minecraft:{leaf}[distance=7,persistent=true,waterlogged=false]")));
            }
            let d2 = ((fx - c[0]) / rx).powi(2) + ((fz - c[2]) / rx).powi(2);
            if d2 < 0.85 {
                let bottom = c[1] - ry * (1.0 - d2).sqrt();
                let below = bottom - fy;
                if below > 0.0 {
                    let h = hash3(seed, x, 0, z, 0x7A1);
                    // long curtains of glow berries, to light the forest floor (kept 3 over the tree's foot)
                    let len = (6.0 + 16.0 * hash3(seed, x, 1, z, 0x7A2)).min(bottom - f64::from(self.base) - 3.0);
                    if h < 0.07 && below <= len {
                        // glow berries, to their tip
                        let tip = below + 1.0 > len;
                        let berries = hash3(seed, x, y, z, 0x7A3) < 0.45;
                        return Some(state(if tip { format!("minecraft:cave_vines[age=25,berries={berries}]") } else { format!("minecraft:cave_vines_plant[berries={berries}]") }));
                    }
                    if h > 0.93 && below <= 1.0 {
                        return Some("minecraft:hanging_roots[waterlogged=false]");
                    }
                }
            }
        }
        None
    }
}

// ---- giant mushrooms ----------------------------------------------------------------------------------------------------

/// A cap of a giant mushroom: its height, radius, and red (a dome) or brown (a flat plate).
#[derive(Clone, Copy, Debug)]
struct Cap {
    y: i32,
    r: f64,
    red: bool,
}

/// A giant mushroom: its stem (middle, foot, thickness) and its caps, from the top down (a canopy in layers), and how
/// much of it glows (1 the full share).
#[derive(Clone, Debug)]
struct Mush {
    x: f64,
    z: f64,
    base: i32,
    stem: f64,
    caps: Vec<Cap>,
    glow: f64,
}

impl Mush {
    /// The highest block of the mushroom: a red dome rises about 0.6 of its radius over its cap's y.
    fn crown(&self) -> i32 {
        self.caps.iter().map(|c| if c.red { c.y + (0.6 * c.r).ceil() as i32 } else { c.y }).max().unwrap_or(self.base)
    }

    /// The stem's top (exclusive): into the shell of the highest red dome, so the dome sits on it, else the top plate.
    fn stem_top(&self) -> i32 {
        self.caps
            .iter()
            .map(|c| if c.red { (f64::from(c.y) + 0.6 * c.r - 0.7).floor() as i32 + 1 } else { c.y })
            .max()
            .unwrap_or(self.base)
    }

    fn at(&self, seed: u64, x: i32, y: i32, z: i32) -> Option<&'static str> {
        let (dx, dz) = (f64::from(x) + 0.5 - self.x, f64::from(z) + 0.5 - self.z);
        let rho = dx.hypot(dz);
        for cap in &self.caps {
            if cap.red {
                let cy = f64::from(cap.y) - 0.4 * cap.r;
                let d = rho.hypot(f64::from(y) + 0.5 - cy);
                if d <= cap.r && d > cap.r - 1.4 && f64::from(y) + 0.5 >= cy - 0.1 * cap.r {
                    let low = f64::from(y) + 0.5 < cy + 0.25 * cap.r;
                    return Some(if low && hash3(seed, x, y, z, 0x611) < 0.18 * self.glow { "minecraft:shroomlight" } else { "minecraft:red_mushroom_block" });
                }
                // under a red cap, about its rim: spore blossoms hung from it
                if y == (cy - 0.1 * cap.r).floor() as i32 - 1 && rho > cap.r - 2.0 && rho <= cap.r - 1.0 && hash3(seed, x, y, z, 0x614) < 0.06 {
                    return Some("minecraft:spore_blossom");
                }
            } else {
                if y == cap.y && rho <= cap.r {
                    return Some("minecraft:brown_mushroom_block");
                }
                if y == cap.y - 1 && rho <= cap.r && rho > cap.r - 1.3 {
                    return Some("minecraft:brown_mushroom_block");
                }
                if y == cap.y - 1 && rho > self.stem + 0.4 && rho <= cap.r - 1.3 {
                    let h = hash3(seed, x, y, z, 0x613);
                    if h < 0.3 * self.glow {
                        return Some("minecraft:shroomlight");
                    }
                    if h > 0.97 {
                        return Some("minecraft:spore_blossom");
                    }
                }
            }
        }
        (y >= self.base && y < self.stem_top() && rho <= self.stem).then_some("minecraft:mushroom_stem")
    }
}

// ---- crystal shards ------------------------------------------------------------------------------------------------------

/// A shard: its foot, its way (unit), length, half-width at the foot, its glass, and the light in its core (none for
/// a dark tinted one), and its faces' turn.
#[derive(Clone, Debug)]
struct Shard {
    a: [f64; 3],
    d: [f64; 3],
    len: f64,
    w: f64,
    glass: &'static str,
    core: Option<&'static str>,
    e: [[f64; 3]; 3],
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    [v[0] / l, v[1] / l, v[2] / l]
}

impl Shard {
    fn new(a: [f64; 3], d: [f64; 3], len: f64, w: f64, glass: &'static str, core: Option<&'static str>, turn: f64) -> Shard {
        let d = unit(d);
        let side = unit(cross(d, if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
        let other = cross(d, side);
        // three face normals 120 degrees apart about the axis (a six-sided prism)
        let e = [0.0, 1.0, 2.0].map(|k: f64| {
            let t = turn + k * TAU / 6.0;
            [side[0] * t.cos() + other[0] * t.sin(), side[1] * t.cos() + other[1] * t.sin(), side[2] * t.cos() + other[2] * t.sin()]
        });
        Shard { a, d, len, w, glass, core, e }
    }

    fn tip(&self) -> [f64; 3] {
        [self.a[0] + self.d[0] * self.len, self.a[1] + self.d[1] * self.len, self.a[2] + self.d[2] * self.len]
    }

    fn at(&self, x: i32, y: i32, z: i32) -> Option<&'static str> {
        let p = [f64::from(x) + 0.5 - self.a[0], f64::from(y) + 0.5 - self.a[1], f64::from(z) + 0.5 - self.a[2]];
        let along = p[0] * self.d[0] + p[1] * self.d[1] + p[2] * self.d[2];
        let t = along / self.len;
        if !(-0.12..=1.0).contains(&t) {
            return None;
        }
        let q = [p[0] - self.d[0] * along, p[1] - self.d[1] * along, p[2] - self.d[2] * along];
        let hex = self.e.iter().map(|e| (q[0] * e[0] + q[1] * e[1] + q[2] * e[2]).abs()).fold(0.0, f64::max);
        // full width to a third of the way, then to a point
        let w = self.w * if t < 0.35 { 1.0 } else { 1.0 - ((t - 0.35) / 0.65).powf(1.3) * 0.95 };
        if hex > w {
            return None;
        }
        let r = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
        if let Some(core) = self.core
            && r < 0.75
            && t < 0.8
        {
            return Some(core);
        }
        Some(self.glass)
    }
}

// ---- suns ----------------------------------------------------------------------------------------------------------

/// A hanging sun: a lumpy ball of glowstone with a shroomlight skin in places, hung from the vault.
#[derive(Clone, Debug)]
struct Sun {
    c: [f64; 3],
    r: f64,
}

impl Sun {
    fn at(&self, seed: u64, x: i32, y: i32, z: i32) -> Option<&'static str> {
        let p = [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5];
        let d = (p[0] - self.c[0]).hypot(p[1] - self.c[1]).hypot(p[2] - self.c[2]) + 0.8 * noise3(seed ^ 0x5A, p[0], p[1], p[2], 3.0);
        if d > self.r {
            return None;
        }
        Some(if d > self.r - 1.0 && hash3(seed, x, y, z, 0x5B) < 0.35 { "minecraft:shroomlight" } else { "minecraft:glowstone" })
    }
}

// ---- the cavern -------------------------------------------------------------------------------------------------------

pub struct Cavern {
    pub style: Style,
    seed: u64,
    pub c: [f64; 2],
    /// Its radii (x, z).
    pub a: [f64; 2],
    /// Its floor's base height, and the vault's height over it at the middle.
    pub yf: i32,
    h: f64,
    /// The lake's level (its water's top), if it has one.
    pub lake: Option<i32>,
    things: Vec<Thing>,
}

/// The share of a mushroom cavern's floor kept dark (block light 0) for vanilla's monsters, at least.
pub const MUSHROOM_DARK_FLOOR: f64 = 0.3;

impl Cavern {
    /// How far out in its footprint a column is (under 1 inside), with a lumpy edge.
    fn reach(&self, fx: f64, fz: f64) -> f64 {
        let v = (((fx - self.c[0]) / self.a[0]).powi(2) + ((fz - self.c[1]) / self.a[1]).powi(2)).sqrt();
        v + 0.12 * fbm3(self.seed ^ 0xED6E, fx, 0.0, fz, 40.0)
    }

    fn lake_field(&self, fx: f64, fz: f64, v: f64) -> f64 {
        fbm3(self.seed ^ 0x1A4E, fx, 0.0, fz, 55.0) + 0.9 * v - 0.35
    }

    /// The floor's top block over a column inside (v under 1): terraced, rising toward the walls; under the lake its
    /// bed.
    fn floor(&self, fx: f64, fz: f64, v: f64) -> i32 {
        let f = self.yf + (2.5 * fbm3(self.seed ^ 0xF100, fx, 0.0, fz, 30.0)).round() as i32 + (7.0 * v.powi(4)).round() as i32;
        match self.lake {
            Some(l) if v < 0.72 && self.lake_field(fx, fz, v) < 0.0 => {
                let deep = (1.0 + 5.0 * (-self.lake_field(fx, fz, v)).min(0.6) / 0.6).round() as i32;
                (l - deep).max(FLOOR - 1)
            }
            Some(l) => f.max(l),
            None => f,
        }
    }

    /// The vault's highest air over a column inside.
    fn roof(&self, fx: f64, fz: f64, v: f64, floor: i32) -> i32 {
        let r = f64::from(self.yf) + self.h * (1.0 - v * v).max(0.0).powf(0.3) + 2.5 * fbm3(self.seed ^ 0x500F, fx, 0.0, fz, 18.0);
        (r.floor() as i32).min(TOP - 2).max(floor + 3)
    }

    fn floor_block(&self, x: i32, y: i32, z: i32, fx: f64, fz: f64, under_water: bool) -> &'static str {
        let n = noise3(self.seed ^ 0xF10, fx, 0.0, fz, 9.0);
        let h = hash3(self.seed, x, y, z, 0xF11);
        match self.style {
            Style::Lush => {
                if under_water {
                    // mostly clay, the axolotls' bed (`axolotls_spawnable_on`)
                    if n > -0.25 { "minecraft:clay" } else if n > -0.5 { "minecraft:sand" } else { "minecraft:gravel" }
                } else if n > 0.55 {
                    "minecraft:rooted_dirt"
                } else if n < -0.6 {
                    "minecraft:clay"
                } else {
                    "minecraft:moss_block"
                }
            }
            Style::Crystal => {
                if n > 0.62 && h < 0.7 {
                    "minecraft:amethyst_block"
                } else if n < -0.35 {
                    "minecraft:smooth_basalt"
                } else if h < 0.12 {
                    "minecraft:tuff"
                } else {
                    "minecraft:calcite"
                }
            }
            Style::Mushroom => {
                if n > 0.15 {
                    "minecraft:mycelium[snowy=false]"
                } else if n > -0.55 {
                    "minecraft:podzol[snowy=false]"
                } else {
                    "minecraft:mud"
                }
            }
            Style::Copper => "minecraft:tuff",
        }
    }

    /// The vault's own block over a column (its lights among it).
    fn vault_block(&self, x: i32, y: i32, z: i32, fx: f64, fz: f64, v: f64) -> &'static str {
        let n = noise3(self.seed ^ 0x7A17, fx, 0.0, fz, 7.0);
        let h = hash3(self.seed, x, y, z, 0x7A18);
        match self.style {
            Style::Lush => {
                // a sky of glowstone and shroomlight clusters, thickest over the middle
                let sky = n + 0.35 * (1.0 - v);
                if sky > 0.62 {
                    "minecraft:glowstone"
                } else if sky > 0.52 {
                    "minecraft:shroomlight"
                } else if h < 0.35 {
                    "minecraft:rooted_dirt"
                } else {
                    "minecraft:moss_block"
                }
            }
            Style::Crystal => {
                if n > 0.66 { "minecraft:amethyst_block" } else if n < -0.2 { "minecraft:smooth_basalt" } else { "minecraft:calcite" }
            }
            Style::Mushroom => {
                if h < 0.03 * self.glow_share() {
                    "minecraft:shroomlight"
                } else if n > 0.25 {
                    "minecraft:brown_mushroom_block"
                } else if n < -0.45 {
                    "minecraft:mushroom_stem"
                } else {
                    "minecraft:deepslate"
                }
            }
            Style::Copper => "minecraft:tuff_bricks",
        }
    }

    fn glow_share(&self) -> f64 {
        self.things.iter().find_map(|t| if let Thing::Mush(m) = t { Some(m.glow) } else { None }).unwrap_or(1.0)
    }

    /// A small thing on the floor (none on most columns).
    fn floor_plant(&self, x: i32, y: i32, z: i32, floor_block: &str) -> Option<&'static str> {
        let h = hash3(self.seed, x, y, z, 0xF1A);
        match self.style {
            Style::Lush if floor_block == "minecraft:moss_block" => {
                if h < 0.30 {
                    Some("minecraft:moss_carpet")
                } else if h < 0.33 {
                    Some("minecraft:azalea")
                } else if h < 0.35 {
                    Some("minecraft:flowering_azalea")
                } else if h < 0.40 {
                    Some("minecraft:fern")
                } else if h < 0.45 {
                    Some("minecraft:short_grass")
                } else if h < 0.48 {
                    Some("minecraft:glow_lichen[down=true,east=false,north=false,south=false,up=false,waterlogged=false,west=false]")
                } else if h < 0.492 {
                    // the ancient plants: torchflowers, and pitcher plants (their upper half set by `column`)
                    Some("minecraft:torchflower")
                } else if h < 0.498 {
                    Some("minecraft:pitcher_plant[half=lower]")
                } else {
                    None
                }
            }
            Style::Crystal if floor_block == "minecraft:amethyst_block" => {
                if h < 0.12 {
                    Some("minecraft:amethyst_cluster[facing=up,waterlogged=false]")
                } else if h < 0.2 {
                    Some("minecraft:large_amethyst_bud[facing=up,waterlogged=false]")
                } else {
                    None
                }
            }
            Style::Mushroom if floor_block != "minecraft:mud" => {
                if h < 0.07 {
                    Some("minecraft:brown_mushroom")
                } else if h < 0.11 {
                    Some("minecraft:red_mushroom")
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// What hangs from the vault over a column, from its top down (none on most).
    fn hanging(&self, x: i32, roof: i32, z: i32, vault: &str, out: &mut Vec<(i32, Put)>) {
        let h = hash3(self.seed, x, roof, z, 0x4A9);
        match self.style {
            Style::Lush => {
                if vault == "minecraft:rooted_dirt" && h < 0.5 {
                    out.push((roof, Put::Set("minecraft:hanging_roots[waterlogged=false]")));
                } else if vault == "minecraft:moss_block" && h < 0.05 {
                    let len = 3 + (hash3(self.seed, x, roof, z, 0x4AA) * 9.0) as i32;
                    for k in 0..len {
                        let berries = hash3(self.seed, x, roof - k, z, 0x4AB) < 0.4;
                        let b = if k + 1 == len { format!("minecraft:cave_vines[age=25,berries={berries}]") } else { format!("minecraft:cave_vines_plant[berries={berries}]") };
                        out.push((roof - k, Put::Set(state(b))));
                    }
                } else if h > 0.992 {
                    out.push((roof, Put::Set("minecraft:spore_blossom")));
                }
            }
            Style::Mushroom => {
                if h < 0.025 && vault != "minecraft:shroomlight" {
                    out.push((roof, Put::Set("minecraft:spore_blossom")));
                }
            }
            Style::Crystal => {
                if vault == "minecraft:amethyst_block" && h < 0.15 {
                    out.push((roof, Put::Set("minecraft:amethyst_cluster[facing=down,waterlogged=false]")));
                }
            }
            Style::Copper => {}
        }
    }

    pub fn column(&self, x: i32, z: i32, out: &mut Vec<(i32, Put)>) {
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        let v = self.reach(fx, fz);
        let shell = 4.0 / self.a[0].min(self.a[1]);
        let rock = if self.style == Style::Crystal { "minecraft:smooth_basalt" } else { "minecraft:deepslate" };
        if v < 1.0 {
            let f = self.floor(fx, fz, v);
            let roof = self.roof(fx, fz, v, f);
            // sealed under its floor, so no cave under it drains the lake or opens a pit
            for y in (f - 6).max(FLOOR - 6)..f - 2 {
                out.push((y, Put::Seal(rock)));
            }
            let level = self.lake.filter(|l| f < *l);
            for y in f - 2..=f {
                out.push((y, Put::Set(self.floor_block(x, y, z, fx, fz, level.is_some()))));
            }
            let mut top = f;
            if let Some(l) = level {
                for y in f + 1..=l {
                    out.push((y, Put::Set("minecraft:water")));
                }
                top = l;
            }
            for y in top + 1..=roof {
                out.push((y, Put::Set("minecraft:air")));
            }
            if level.is_some() {
                let h = hash3(self.seed, x, top, z, 0x111);
                if h < 0.05 {
                    out.push((top + 1, Put::Set("minecraft:lily_pad")));
                }
                // sea pickles glowing on the lake's bed
                if h > 0.95 {
                    let n = 1 + ((h - 0.95) / 0.0125) as i32;
                    out.push((f + 1, Put::Set(state(format!("minecraft:sea_pickle[pickles={},waterlogged=true]", n.min(4))))));
                }
            } else if let Some(p) = self.floor_plant(x, f + 1, z, self.floor_block(x, f, z, fx, fz, false)) {
                if p == "minecraft:pitcher_plant[half=lower]" {
                    // two blocks tall: only where the cavern has the room
                    if roof > f + 3 {
                        out.push((f + 1, Put::Set(p)));
                        out.push((f + 2, Put::Set("minecraft:pitcher_plant[half=upper]")));
                    }
                } else {
                    out.push((f + 1, Put::Set(p)));
                }
            }
            let vault = self.vault_block(x, roof + 1, z, fx, fz, v);
            out.push((roof + 1, Put::Set(vault)));
            for y in roof + 2..=(roof + 3).min(TOP) {
                out.push((y, Put::Damp(rock)));
            }
            self.hanging(x, roof, z, vault, out);
        } else if v < 1.0 + shell {
            // the shell: fluids kept out, air left (vanilla's caves open into the cavern)
            for y in (self.yf - 6).max(FLOOR - 6)..=TOP {
                out.push((y, Put::Damp(rock)));
            }
        }
        // the things, last
        for t in &self.things {
            let (bx, bz, by) = t.bbox();
            if x < bx[0] || x > bx[1] || z < bz[0] || z > bz[1] {
                continue;
            }
            for y in by[0].max(FLOOR - 6)..=by[1].min(TOP - 1) {
                if let Some(b) = t.at(self.seed, x, y, z) {
                    out.push((y, Put::Set(b)));
                }
            }
        }
    }

    /// The box the cavern writes in (inclusive).
    pub fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let (ax, az) = (self.a[0] * 1.25 + 6.0, self.a[1] * 1.25 + 6.0);
        let mut lo = [(self.c[0] - ax).floor() as i32, (self.yf - 6).max(FLOOR - 6), (self.c[1] - az).floor() as i32];
        let mut hi = [(self.c[0] + ax).ceil() as i32, TOP, (self.c[1] + az).ceil() as i32];
        for t in &self.things {
            let (bx, bz, _) = t.bbox();
            lo[0] = lo[0].min(bx[0]);
            hi[0] = hi[0].max(bx[1]);
            lo[2] = lo[2].min(bz[0]);
            hi[2] = hi[2].max(bz[1]);
        }
        (lo, hi)
    }

    /// The share of the floor at block light 0 over its box (the tests, and the mushroom's glow).
    pub fn dark_share(&self) -> f64 {
        let b = self.bounds();
        super::rooms::dark_floor(b, &|x, z, out| self.column(x, z, out), &|name| match name {
            "minecraft:air" | "minecraft:water" => Some(0),
            "minecraft:shroomlight" | "minecraft:glowstone" | "minecraft:sea_lantern" => Some(15),
            n if n.contains("froglight") => Some(15),
            n if n.starts_with("minecraft:cave_vines") && n.contains("berries=true") => Some(14),
            n if n.starts_with("minecraft:amethyst_cluster") => Some(5),
            n if n.contains("glass") || n.contains("leaves") || n.contains("cave_vines") || n.contains("roots") || n.contains("spore") => Some(0),
            _ => None,
        })
    }
}

/// The cavern at a region's middle, if the ground and the structures there allow one.
pub fn plan(world: &Arc<World>, style: Style, rng: &mut ops::Rng, at: [f64; 2]) -> Option<Cavern> {
    let seed = ops::mix(&[world.seed(), rng.next_u64()]);
    let (a0, yf) = match style {
        Style::Lush => (rng.uniform(62.0, 82.0), rng.int(i64::from(FLOOR) + 5, i64::from(FLOOR) + 8) as i32),
        Style::Crystal => (rng.uniform(46.0, 60.0), rng.int(i64::from(FLOOR) + 3, i64::from(FLOOR) + 7) as i32),
        Style::Mushroom => (rng.uniform(52.0, 66.0), rng.int(i64::from(FLOOR) + 2, i64::from(FLOOR) + 6) as i32),
        Style::Copper => return no("copper has no cavern"),
    };
    let a = [a0, a0 * rng.uniform(0.7, 0.95)];
    let a = if rng.f64() < 0.5 { a } else { [a[1], a[0]] };
    let h = f64::from(TOP - 2 - yf) - 1.0;
    // land over it all round, clear of the sea
    for k in 0..13 {
        let (px, pz) = if k == 0 {
            (at[0], at[1])
        } else {
            let t = f64::from(k) * TAU / 12.0;
            (at[0] + (a[0] + 16.0) * t.cos(), at[1] + (a[1] + 16.0) * t.sin())
        };
        let c = world.cached_column(px as i32, pz as i32);
        if c.to_sea < super::SEA_CLEAR || c.ground < 30.0 {
            return no("sea");
        }
    }
    let reach = a[0].max(a[1]) * 1.25 + 8.0;
    let bbox = [at[0] - reach, at[1] - reach, at[0] + reach, at[1] + reach];
    if !clear_of_structures(world, bbox, &[at], reach) {
        return no("structures");
    }
    let lake = (style == Style::Lush).then_some(yf + 1);
    let mut cav = Cavern { style, seed, c: at, a, yf, h, lake, things: Vec::new() };
    // the things, kept apart, on dry floor
    let mut placed: Vec<([f64; 2], f64)> = Vec::new();
    let spot = |rng: &mut ops::Rng, cav: &Cavern, gap: f64, out: f64, placed: &mut Vec<([f64; 2], f64)>| -> Option<([f64; 2], i32)> {
        for _ in 0..40 {
            let (t, r) = (rng.uniform(0.0, TAU), out * rng.f64().sqrt());
            let p = [at[0] + a[0] * r * t.cos(), at[1] + a[1] * r * t.sin()];
            let v = cav.reach(p[0], p[1]);
            if v > out {
                continue;
            }
            let f = cav.floor(p[0], p[1], v);
            if cav.lake.is_some_and(|l| f < l) || cav.lake.is_some_and(|_| cav.lake_field(p[0], p[1], v) < 0.25 && v < 0.8) {
                continue;
            }
            if placed.iter().any(|(q, g)| (q[0] - p[0]).hypot(q[1] - p[1]) < g + gap) {
                continue;
            }
            placed.push((p, gap));
            return Some((p, f));
        }
        None
    };
    match style {
        Style::Lush => {
            for _ in 0..rng.int(8, 13) {
                let Some((p, f)) = spot(rng, &cav, 11.0, 0.85, &mut placed) else { continue };
                let v = cav.reach(p[0], p[1]);
                let room = f64::from(cav.roof(p[0], p[1], v, f) - f);
                let tall = (room * rng.uniform(0.6, 0.82)).min(34.0);
                if tall < 14.0 {
                    continue;
                }
                let r = rng.uniform(1.4, 2.6);
                let mut branches = Vec::new();
                let mut crowns = Vec::new();
                for _ in 0..rng.int(3, 6) {
                    let at = tall * rng.uniform(0.5, 0.85);
                    let way = rng.uniform(0.0, TAU);
                    let rise = rng.uniform(0.15, 0.5);
                    let len = rng.uniform(5.0, 10.0);
                    branches.push((at, way, rise, len));
                    crowns.push(([p[0] + len * way.cos(), f64::from(f + 1) + at + len * rise + 1.0, p[1] + len * way.sin()], rng.uniform(3.5, 6.0), rng.uniform(2.2, 3.2)));
                }
                crowns.push(([p[0], f64::from(f + 1) + tall + 1.0, p[1]], rng.uniform(5.5, 8.0), rng.uniform(2.8, 3.8)));
                cav.things.push(Thing::Tree(Tree { x: p[0].floor() + 0.5, z: p[1].floor() + 0.5, base: f + 1, h: tall as i32, r, mangrove: rng.f64() < 0.35, branches, crowns }));
            }
            for _ in 0..rng.int(6, 10) {
                let Some((p, f)) = spot(rng, &cav, 8.0, 0.9, &mut placed) else { continue };
                let v = cav.reach(p[0], p[1]);
                let room = cav.roof(p[0], p[1], v, f) - f;
                let tall = (f64::from(room) * rng.uniform(0.35, 0.6)) as i32;
                if tall < 8 {
                    continue;
                }
                let red = rng.f64() < 0.55;
                let r = rng.uniform(4.0, 7.5);
                cav.things.push(Thing::Mush(Mush { x: p[0].floor() + 0.5, z: p[1].floor() + 0.5, base: f + 1, stem: rng.uniform(0.8, 1.5), caps: vec![Cap { y: f + 1 + tall, r, red }], glow: 1.0 }));
            }
            // the suns, hung from the high middle of the vault
            for _ in 0..rng.int(4, 8) {
                let (t, r) = (rng.uniform(0.0, TAU), 0.55 * rng.f64().sqrt());
                let p = [at[0] + a[0] * r * t.cos(), at[1] + a[1] * r * t.sin()];
                let v = cav.reach(p[0], p[1]);
                let f = cav.floor(p[0], p[1], v);
                let roof = f64::from(cav.roof(p[0], p[1], v, f));
                let sr = rng.uniform(2.5, 4.2);
                cav.things.push(Thing::Sun(Sun { c: [p[0], roof - 0.3 * sr, p[1]], r: sr }));
            }
        }
        Style::Crystal => {
            // the great shards: from the floor leaning up, from the vault down, out of the walls in
            for k in 0..rng.int(14, 22) {
                let (t, r) = (rng.uniform(0.0, TAU), rng.f64().sqrt());
                let from = if k % 4 == 3 { 2 } else if k % 4 == 2 { 1 } else { 0 };
                let r = if from == 2 { 0.96 } else { 0.9 * r };
                let p = [at[0] + a[0] * r * t.cos(), at[1] + a[1] * r * t.sin()];
                let v = cav.reach(p[0], p[1]);
                let f = cav.floor(p[0], p[1], v);
                let roof = cav.roof(p[0], p[1], v, f);
                let inward = [at[0] - p[0], at[1] - p[1]];
                let il = inward[0].hypot(inward[1]).max(1e-6);
                let (ix, iz) = (inward[0] / il, inward[1] / il);
                let lean = rng.uniform(0.15, 0.7);
                let turn = rng.uniform(0.0, TAU);
                let (foot, d) = match from {
                    0 => ([p[0], f64::from(f) - 2.0, p[1]], [ix * lean + rng.normal() * 0.2, 1.0, iz * lean + rng.normal() * 0.2]),
                    1 => ([p[0], f64::from(roof) + 3.0, p[1]], [ix * lean * 0.6 + rng.normal() * 0.15, -1.0, iz * lean * 0.6 + rng.normal() * 0.15]),
                    _ => ([p[0], f64::from(f) + rng.uniform(4.0, f64::from(roof - f).max(6.0) * 0.7), p[1]], [ix, rng.uniform(0.1, 0.7), iz]),
                };
                let len = match from {
                    0 => rng.uniform(18.0, 44.0),
                    1 => rng.uniform(10.0, 22.0),
                    _ => rng.uniform(16.0, 34.0),
                };
                let w = (len / 9.0).clamp(1.8, 4.6) * rng.uniform(0.85, 1.15);
                let pick = rng.f64();
                let (glass, core) = if pick < 0.34 {
                    ("minecraft:purple_stained_glass", Some("minecraft:pearlescent_froglight[axis=y]"))
                } else if pick < 0.6 {
                    ("minecraft:light_blue_stained_glass", Some("minecraft:sea_lantern"))
                } else if pick < 0.8 {
                    ("minecraft:magenta_stained_glass", Some("minecraft:pearlescent_froglight[axis=y]"))
                } else if pick < 0.9 {
                    ("minecraft:glass", Some("minecraft:sea_lantern"))
                } else {
                    ("minecraft:tinted_glass", None)
                };
                cav.things.push(Thing::Shard(Shard::new(foot, d, len, w, glass, core, turn)));
                // amethyst at a floor shard's foot
                if from == 0 {
                    cav.things.push(Thing::Shard(Shard::new([p[0], f64::from(f) - 1.0, p[1]], [0.0, 1.0, 0.0], 1.6, w + 1.2, "minecraft:amethyst_block", None, turn)));
                }
            }
            // and a scatter of small ones
            for _ in 0..rng.int(20, 34) {
                let (t, r) = (rng.uniform(0.0, TAU), 0.92 * rng.f64().sqrt());
                let p = [at[0] + a[0] * r * t.cos(), at[1] + a[1] * r * t.sin()];
                let v = cav.reach(p[0], p[1]);
                let f = cav.floor(p[0], p[1], v);
                let d = [rng.normal() * 0.5, 1.0, rng.normal() * 0.5];
                let glass = if rng.f64() < 0.5 { "minecraft:purple_stained_glass" } else { "minecraft:light_blue_stained_glass" };
                cav.things.push(Thing::Shard(Shard::new([p[0], f64::from(f), p[1]], d, rng.uniform(4.0, 9.0), rng.uniform(0.9, 1.5), glass, Some("minecraft:pearlescent_froglight[axis=y]"), rng.uniform(0.0, TAU))));
            }
        }
        Style::Mushroom => {
            for _ in 0..rng.int(16, 24) {
                let Some((p, f)) = spot(rng, &cav, 9.0, 0.88, &mut placed) else { continue };
                let v = cav.reach(p[0], p[1]);
                let room = cav.roof(p[0], p[1], v, f) - f;
                let tall = (f64::from(room) * rng.uniform(0.45, 0.88)) as i32;
                if tall < 10 {
                    continue;
                }
                let red = rng.f64() < 0.45;
                let r = (f64::from(tall) * rng.uniform(0.3, 0.45)).clamp(5.0, 14.0);
                let mut caps = vec![Cap { y: f + 1 + tall, r, red }];
                // lower canopies on the tall ones
                if tall >= 18 {
                    caps.push(Cap { y: f + 1 + (f64::from(tall) * rng.uniform(0.5, 0.62)) as i32, r: r * rng.uniform(0.55, 0.75), red: false });
                }
                if tall >= 26 && rng.f64() < 0.6 {
                    caps.push(Cap { y: f + 1 + (f64::from(tall) * rng.uniform(0.28, 0.38)) as i32, r: r * rng.uniform(0.4, 0.55), red: false });
                }
                cav.things.push(Thing::Mush(Mush { x: p[0].floor() + 0.5, z: p[1].floor() + 0.5, base: f + 1, stem: (r / 5.0).clamp(1.2, 2.8), caps, glow: 1.0 }));
            }
            // dark enough: the glow turned down till MUSHROOM_DARK_FLOOR of the floor is dark
            for _ in 0..6 {
                if cav.dark_share() >= MUSHROOM_DARK_FLOOR {
                    break;
                }
                for t in &mut cav.things {
                    if let Thing::Mush(m) = t {
                        m.glow *= 0.65;
                    }
                }
            }
        }
        Style::Copper => {}
    }
    Some(cav)
}
