//! The wind made visible ("Wind in plants", on by default): the undergrowth leaning downwind with gusts rippling
//! across it (flora.wgsl), leaves torn off the trees and carried downwind, fluttering and lifted in the gusts, and the
//! light motes (pollen, seed fluff, dust, sand, snow) riding the same air.
//!
//! Everything reads one field of gusts, the same here and in wind.wgsl: patches of stronger air, longer across the
//! wind than along it, travelling downwind at about the wind's own speed, so a gust is seen to cross a meadow, bend
//! its grass and strip a tree's leaves as it goes. The air is Big Skies' wind in the pack; without it, the game's own
//! weather: still air when it is clear, a breeze in rain, a gale in a thunderstorm.
//!
//! The game's own plants and leaf particles are not the mod's to move: Horizon fdc87ae lets a native mod neither
//! displace the terrain's vertices (only a shader pack's `[vertex]` stage can) nor read or steer the game's particles.
//! The leaves here are the mod's own, drawn with the game's own leaf sprites (`particle/leaf_*`, `cherry_*`,
//! `pale_oak_*`, the poplars'), tinted as the game tints them.
//!
//! Nothing here touches the game.
use crate::env::{Env, smoothstep};
use crate::motes::{Drawn, Terrain, light};
use crate::scan::ChunkInfo;
use std::sync::Arc;

/// How fast a gust travels, blocks a second, for the wind's strength (0 calm to 1 a gale, about 18 m/s): about the
/// wind's own speed. (wind.wgsl's `GUST_SPEED`.)
pub fn gust_speed(strength: f32) -> f32 {
    2.0 + 16.0 * strength.clamp(0.0, 1.0)
}

/// The distance the gusts have travelled, kept in [0, `TRAVEL_WRAP`): the noise repeats over it along the wind (its
/// lattices, 11 and 4.5 blocks apart along the wind, both fit it a whole number of times), so the wrap doesn't show.
pub const TRAVEL_WRAP: f32 = 7920.0;
const PERIOD_A: i32 = 720; // TRAVEL_WRAP / 11
const PERIOD_B: i32 = 1760; // TRAVEL_WRAP / 4.5

/// Places are taken modulo this (the world's x and z), here and on the GPU, so the field stays precise far out.
pub const PLACE_WRAP: i32 = 1024;

fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ 0x2C1B_3C6D;
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65_535.0
}

/// Smooth value noise on a lattice whose first coordinate repeats every `period`.
fn vnoise(x: f32, y: f32, period: i32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (ix, iy) = (fx as i32, fy as i32);
    let at = |dx: i32, dy: i32| hash2((ix + dx).rem_euclid(period), iy + dy);
    let a = at(0, 0) + (at(1, 0) - at(0, 0)) * sx;
    let b = at(0, 1) + (at(1, 1) - at(0, 1)) * sx;
    a + (b - a) * sy
}

/// The air as everything visible reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// The way it blows (x, z), a unit vector.
    pub dir: [f32; 2],
    /// How hard: 0 still, 1 a gale.
    pub strength: f32,
    /// The gust of the moment over the whole place, 0 to 1 (env.rs `wind`'s).
    pub gust: f32,
    /// How far the gusts have travelled, blocks (`TRAVEL_WRAP`).
    pub travel: f32,
    /// Seconds (the frame's clock): the gusts change shape slowly as they go.
    pub seconds: f32,
}

impl Air {
    /// The air from the place: Big Skies' wind (`env.wind`, `env.wind_speed`) when `sky` is said, else the game's own
    /// weather.
    pub fn of(env: &Env, sky: bool) -> Self {
        Self { dir: env.wind, strength: strength(env, sky), gust: env.gust, travel: 0.0, seconds: 0.0 }
    }

    /// The gust here (world x z, blocks), 0 (the lull between) to 1 (the heart of one).
    pub fn gust_at(&self, x: f64, z: f64) -> f32 {
        let (px, pz) = (x.rem_euclid(f64::from(PLACE_WRAP)) as f32, z.rem_euclid(f64::from(PLACE_WRAP)) as f32);
        gust_field([px, pz], self.dir, self.travel, self.seconds)
    }

    /// The air's velocity here, blocks a second: downwind at the wind's speed, stronger in a gust, with the lift a gust
    /// gives as it arrives.
    pub fn velocity_at(&self, x: f64, y: f64, z: f64) -> [f32; 3] {
        let g = self.gust_at(x, z);
        // (a gust's front lifts: the field a little upwind is weaker than here)
        let back = self.gust_at(x - f64::from(self.dir[0]) * 3.0, z - f64::from(self.dir[1]) * 3.0);
        // (light airs barely carry anything: what falls in them falls nearly straight)
        let s = self.strength * smoothstep(0.04, 0.25, self.strength);
        let speed = 18.0 * s * (0.45 + 0.75 * g) * (0.8 + 0.4 * self.gust);
        // (and inside a gust the air tumbles: it lifts more than it presses down)
        let lift = (g - back).max(0.0) * 3.5 * s + s * g * (0.25 + 0.6 * (self.seconds * 1.7 + (y as f32) * 0.6 + (x + z) as f32 * 0.3).sin());
        [self.dir[0] * speed, lift, self.dir[1] * speed]
    }
}

/// The wind's strength for what is seen, 0 to 1: Big Skies' (`sky`), or else the game's weather alone: still air when
/// it is clear (no more than light airs), a breeze in rain, a gale in a thunderstorm. Under ground, none.
pub fn strength(env: &Env, sky: bool) -> f32 {
    if !env.habitat.overworld() {
        return 0.0;
    }
    if sky {
        return env.wind_speed.clamp(0.0, 1.0);
    }
    let airs = 0.04 + 0.06 * env.gust;
    (airs + 0.32 * env.rain + 0.5 * env.thunder + 0.2 * env.altitude * (env.rain + env.thunder).min(1.0)).clamp(0.0, 1.0)
}

/// The field itself (wind.wgsl's `gust_field`): `p` a place (wrapped by `PLACE_WRAP`), `dir` the wind's way.
pub fn gust_field(p: [f32; 2], dir: [f32; 2], travel: f32, seconds: f32) -> f32 {
    let along = p[0] * dir[0] + p[1] * dir[1] - travel;
    let across = -p[0] * dir[1] + p[1] * dir[0];
    let a = vnoise(along / 11.0, across / 17.0 + seconds * 0.12, PERIOD_A);
    let b = vnoise(along / 4.5 + 37.0, across / 6.0 - seconds * 0.13, PERIOD_B);
    smoothstep(0.34, 0.76, 0.68 * a + 0.32 * b)
}

// ---- the leaves -------------------------------------------------------------------------------------------------

/// Which leaves a tree sheds (the game's own falling leaves, by block).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Leaf {
    /// Not a leaf that falls (spruce, or not leaves).
    None = 0,
    /// A green leaf tinted as the block is (the biome's foliage, birch's, azalea's).
    Tinted = 1,
    /// Cherry petals.
    Cherry = 2,
    PaleOak = 3,
    RedPoplar = 4,
    OrangePoplar = 5,
    YellowPoplar = 6,
}

impl Leaf {
    /// What a leaf block sheds, by its name (`minecraft:oak_leaves`).
    pub fn of(name: &str) -> Leaf {
        let path = name.rsplit(':').next().unwrap_or(name);
        match path {
            "oak_leaves" | "birch_leaves" | "jungle_leaves" | "acacia_leaves" | "dark_oak_leaves" | "mangrove_leaves"
            | "azalea_leaves" | "flowering_azalea_leaves" => Leaf::Tinted,
            "cherry_leaves" => Leaf::Cherry,
            "pale_oak_leaves" => Leaf::PaleOak,
            "red_poplar_leaves" => Leaf::RedPoplar,
            "orange_poplar_leaves" => Leaf::OrangePoplar,
            "yellow_poplar_leaves" => Leaf::YellowPoplar,
            _ => Leaf::None,
        }
    }
    fn from_u8(v: u8) -> Leaf {
        match v {
            1 => Leaf::Tinted,
            2 => Leaf::Cherry,
            3 => Leaf::PaleOak,
            4 => Leaf::RedPoplar,
            5 => Leaf::OrangePoplar,
            6 => Leaf::YellowPoplar,
            _ => Leaf::None,
        }
    }
    /// How readily it lets go, against the game's own chances (cherry sheds ten times an oak's).
    fn shedding(self) -> f32 {
        match self {
            Leaf::None => 0.0,
            Leaf::Cherry => 4.0,
            Leaf::PaleOak => 1.5,
            _ => 1.0,
        }
    }
    /// Its cells of the motes' sheet (sprites.rs), and how many.
    fn cells(self) -> (f32, u32) {
        use crate::sprites::leaf as l;
        match self {
            Leaf::None | Leaf::Tinted => (l::TINTED, l::TINTED_N),
            Leaf::Cherry => (l::CHERRY, l::CHERRY_N),
            Leaf::PaleOak => (l::PALE_OAK, 1),
            Leaf::RedPoplar => (l::RED_POPLAR, 1),
            Leaf::OrangePoplar => (l::ORANGE_POPLAR, 1),
            Leaf::YellowPoplar => (l::YELLOW_POPLAR, 1),
        }
    }
}

/// Where leaves may let go: open air under a leaf block, with its kind and its tint (0xRRGGBB, for `Tinted`).
#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub at: [i32; 3],
    pub leaf: u8,
    pub tint: u32,
}

#[derive(Clone, Copy, Debug)]
struct Falling {
    pos: [f64; 3],
    vel: [f32; 3],
    age: f32,
    life: f32,
    /// Lying on the ground since (seconds of its age), or not yet.
    landed: Option<f32>,
    leaf: Leaf,
    cell: f32,
    color: [f32; 3],
    size: f32,
    /// Its turn in the picture, how fast it turns, and the phase and rate of its flutter (it turns edge on and back).
    roll: f32,
    spin: f32,
    flip: f32,
    flip_rate: f32,
    seed: f32,
}

/// The most leaves in the air (and lying) at once.
pub const MAX_LEAVES: usize = 420;
const RADIUS: f32 = 40.0;

pub struct Leaves {
    list: Vec<Falling>,
    rng: u32,
    owed: f32,
}

impl Default for Leaves {
    fn default() -> Self {
        Self::new()
    }
}

impl Leaves {
    pub fn new() -> Self {
        Self { list: Vec::with_capacity(MAX_LEAVES), rng: 0x1EAF_5EED, owed: 0.0 }
    }
    pub fn len(&self) -> usize {
        self.list.len()
    }
    pub fn clear(&mut self) {
        self.list.clear();
        self.owed = 0.0;
    }
    fn unit(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / 16_777_216.0
    }

    /// How many leaves a second let go from `sources` leaf undersides (each standing for many) in this air: a few in
    /// still air (the game's own leaves fall then, and these barely add to them), more and more as the wind rises,
    /// and in bursts as the gusts strike.
    pub fn rate(air: &Air, sources: usize) -> f32 {
        let s = air.strength;
        let n = sources as f32;
        n * (0.004 + 0.32 * smoothstep(0.1, 0.9, s).powf(1.4) * (0.5 + 0.9 * air.gust))
    }

    /// A step of `dt` seconds round the camera `eye`: leaves let go from `sources`, ride the air and land.
    /// `amount` is the motes' setting.
    pub fn step(&mut self, dt: f32, eye: [f64; 3], air: &Air, sources: &[Source], amount: f32, terrain: &dyn Terrain) {
        let dt = dt.clamp(0.0, 0.1);
        let s = air.strength;
        self.list.retain_mut(|f| {
            f.age += dt;
            if let Some(at) = f.landed {
                // (lying: turned over by a strong gust now and then, else still, fading)
                if f.age - at > 3.0 + 3.0 * f.seed {
                    return false;
                }
                return true;
            }
            let wind = air.velocity_at(f.pos[0], f.pos[1], f.pos[2]);
            // a leaf falls slowly (it glides as a plate), swinging side to side as it falls; in still air nearly
            // straight down
            let t = f.age;
            let swing = (t * f.flip_rate * 0.5 + f.seed * 6.0).sin();
            let across = [-air.dir[1], air.dir[0]];
            let calm = 1.0 - smoothstep(0.05, 0.35, s);
            let wander = [(f.seed * 13.0).cos(), (f.seed * 13.0).sin()];
            let sway = 0.28 + 0.5 * s;
            let side = [
                across[0] * swing * sway * (1.0 - calm) + wander[0] * swing * 0.22 * calm,
                across[1] * swing * sway * (1.0 - calm) + wander[1] * swing * 0.22 * calm,
            ];
            // (it rides the air at most at the air's own speed, and catches up with it over a second or so)
            // (and a leaf in a strong gust is held up by it, as a plate is in fast air: it sinks the slower)
            let held = 1.0 - 0.6 * s * air.gust_at(f.pos[0], f.pos[2]);
            let fall = (0.95 + 0.35 * f.seed - 0.25 * swing.abs()) * held;
            let target = [wind[0] + side[0], wind[1] - fall, wind[2] + side[1]];
            let k = (dt * if f.leaf == Leaf::Cherry { 2.4 } else { 1.7 }).min(1.0);
            for i in 0..3 {
                f.vel[i] += (target[i] - f.vel[i]) * k;
            }
            f.roll += f.spin * dt * (1.0 + 2.0 * s);
            f.flip += f.flip_rate * dt * (1.0 + 1.5 * s);
            for i in 0..3 {
                f.pos[i] += f64::from(f.vel[i] * dt);
            }
            // landing on the ground (or the water)
            if let Some(col) = terrain.column(f.pos[0].floor() as i32, f.pos[2].floor() as i32) {
                let top = f64::from(col.ground_top) + 1.0;
                if f.pos[1] <= top + 0.02 && f.pos[1] > top - 1.5 {
                    f.pos[1] = top + 0.02;
                    f.landed = Some(f.age);
                    f.vel = [0.0; 3];
                }
            }
            let d = [(f.pos[0] - eye[0]) as f32, (f.pos[1] - eye[1]) as f32, (f.pos[2] - eye[2]) as f32];
            f.age < f.life && d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < (RADIUS + 6.0) * (RADIUS + 6.0)
        });

        let cap = (MAX_LEAVES as f32 * amount.clamp(0.0, 1.5) / 1.5) as usize;
        if sources.is_empty() || cap == 0 {
            self.owed = 0.0;
            return;
        }
        self.owed += Self::rate(air, sources.len()) * amount.clamp(0.0, 2.0) * dt;
        let mut tries = 0;
        while self.owed >= 1.0 && tries < 32 {
            tries += 1;
            self.owed -= 1.0;
            if self.list.len() >= cap {
                continue;
            }
            let src = sources[(self.unit() * sources.len() as f32) as usize % sources.len()];
            let leaf = Leaf::from_u8(src.leaf);
            if leaf == Leaf::None {
                continue;
            }
            // (each kind as readily as it lets go; and where a gust is, now, more)
            let (x, y, z) = (f64::from(src.at[0]) + f64::from(self.unit()), f64::from(src.at[1]) + 0.95, f64::from(src.at[2]) + f64::from(self.unit()));
            let here = air.gust_at(x, z);
            let keep = leaf.shedding() / 4.0 * (0.35 + 0.65 * (here + 1.0 - smoothstep(0.1, 0.5, s)).min(1.0));
            if self.unit() > keep.min(1.0) {
                continue;
            }
            if (x - eye[0]).powi(2) + (y - eye[1]).powi(2) + (z - eye[2]).powi(2) > f64::from(RADIUS * RADIUS) {
                continue;
            }
            let (cell, n) = leaf.cells();
            let cell = cell + (self.unit() * n as f32).floor().min(n as f32 - 1.0);
            let color = if leaf == Leaf::Tinted {
                let c = src.tint;
                [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
            } else {
                [1.0; 3]
            };
            // the game's own sizes: a cherry petal a little smaller, the rest 0.1 or 0.15 blocks
            let size = if leaf == Leaf::Cherry { 0.1 } else if self.unit() < 0.5 { 0.12 } else { 0.17 };
            let seed = self.unit();
            let spin = (if self.unit() < 0.5 { -1.0 } else { 1.0 }) * (0.5 + 1.5 * self.unit());
            let flip_rate = 2.2 + 2.5 * self.unit();
            let roll = self.unit() * std::f32::consts::TAU;
            let life = 9.0 + 7.0 * self.unit();
            self.list.push(Falling {
                pos: [x, y - 0.02, z],
                vel: [0.0, -0.2, 0.0],
                age: 0.0,
                life,
                landed: None,
                leaf,
                cell,
                color,
                size,
                roll,
                spin,
                flip: seed * 6.0,
                flip_rate,
                seed,
            });
        }
        self.owed = self.owed.min(4.0);
    }

    /// The leaves as sprites, added to `out`.
    pub fn draw(&self, eye: [f64; 3], out: &mut Vec<Drawn>) {
        for f in &self.list {
            let d = [(f.pos[0] - eye[0]) as f32, (f.pos[1] - eye[1]) as f32, (f.pos[2] - eye[2]) as f32];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let far = 1.0 - ((dist - RADIUS * 0.7) / (RADIUS * 0.3)).clamp(0.0, 1.0);
            let near = smoothstep(0.3, 0.9, dist);
            let fade_in = (f.age / 0.25).min(1.0);
            let fade_out = match f.landed {
                Some(at) => 1.0 - smoothstep(2.0 + 3.0 * f.seed, 3.0 + 3.0 * f.seed, f.age - at),
                None => ((f.life - f.age) / 1.0).clamp(0.0, 1.0),
            };
            let alpha = fade_in * fade_out * far * near;
            if alpha <= 0.01 {
                continue;
            }
            // (fluttering: seen edge on and back, never quite to nothing; landed, lying flat on the ground)
            let flat = if f.landed.is_some() { 1.0 } else { -(0.25 + 0.75 * f.flip.cos().abs()) };
            out.push(Drawn {
                pos: f.pos,
                size: f.size,
                sprite: f.cell,
                color: [f.color[0], f.color[1], f.color[2], alpha],
                glow: light::LEAF,
                spin: f.roll,
                flat,
            });
        }
    }

    /// The leaves in the air: where each is, and how fast it goes (for tests and the frame strips).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn airborne(&self) -> Vec<([f64; 3], [f32; 3])> {
        self.list.iter().filter(|f| f.landed.is_none()).map(|f| (f.pos, f.vel)).collect()
    }
}

// ---- the whole of it, as lib.rs keeps it ----------------------------------------------------------------------

/// The wind in plants as the mod keeps it from frame to frame: the leaves in the air, how far the gusts have
/// travelled, what each block state sheds, and the game's own leaf sprites.
pub struct Breeze {
    pub leaves: Leaves,
    pub travel: f32,
    /// Big Skies' wind is the wind (else the game's weather says how hard it blows).
    pub sky: bool,
    /// Each block state's leaf (`Leaf as u8`) and the colour it is tinted whatever the biome (0: the biome's).
    table: Vec<(u8, u32)>,
    /// The game's leaf sprites for the sheet (sprites.rs `leaf_art`), and their version.
    pub art: Option<(u64, Arc<Vec<u8>>)>,
    sources: Vec<Source>,
    /// Seconds until the sources are gathered again.
    gather_in: f32,
}

impl Default for Breeze {
    fn default() -> Self {
        Self { leaves: Leaves::new(), travel: 0.0, sky: false, table: Vec::new(), art: None, sources: Vec::new(), gather_in: 0.0 }
    }
}

impl Breeze {
    /// What each block state sheds, from its name (`names`: state id and block name, `len` states in all).
    pub fn read_blocks<'a>(&mut self, len: usize, names: impl Iterator<Item = (usize, &'a str)>) {
        self.table = vec![(0, 0); len];
        for (id, name) in names {
            let leaf = Leaf::of(name);
            let path = name.rsplit(':').next().unwrap_or(name);
            let fixed = match path {
                "birch_leaves" => 0x80_A7_55,
                "azalea_leaves" | "flowering_azalea_leaves" => 0x70_92_2D,
                _ => 0,
            };
            if let Some(slot) = self.table.get_mut(id) {
                *slot = (leaf as u8, fixed);
            }
        }
    }

    /// The game's own leaf sprites, by name (`particle/leaf_0`) to width, height and RGBA.
    pub fn read_art(&mut self, texture: &dyn Fn(&str) -> Option<(u32, u32, Vec<u8>)>) {
        let version = self.art.as_ref().map_or(1, |a| a.0 + 1);
        self.art = Some((version, Arc::new(crate::sprites::leaf_art(texture))));
    }

    pub fn clear(&mut self) {
        self.leaves.clear();
        self.sources.clear();
        self.gather_in = 0.0;
    }

    /// The air this frame, the gusts moved on by `dt`, `seconds` the frame's clock.
    pub fn air(&mut self, env: &Env, dt: f32, seconds: f32) -> Air {
        let mut air = Air::of(env, self.sky);
        self.travel = (self.travel + gust_speed(air.strength) * dt) % TRAVEL_WRAP;
        air.travel = self.travel;
        air.seconds = seconds;
        air
    }

    /// A step of the leaves round `eye`: from the leaves of `chunks` (the scan's), gathered again twice a second.
    pub fn step<'a>(&mut self, dt: f32, eye: [f64; 3], air: &Air, amount: f32, chunks: impl Iterator<Item = &'a ChunkInfo>, terrain: &dyn Terrain) {
        self.gather_in -= dt;
        if self.gather_in <= 0.0 {
            self.gather_in = 0.5;
            self.sources.clear();
            let (cx, cz) = ((eye[0].floor() as i32) >> 4, (eye[2].floor() as i32) >> 4);
            for info in chunks {
                if (info.pos[0] - cx).abs() > 2 || (info.pos[1] - cz).abs() > 2 {
                    continue;
                }
                for &(at, state, foliage) in &info.wind_leaves {
                    // (none from leaves under the land: an azalea's in a lush cave, out of the wind)
                    if terrain.column(at[0], at[2]).is_some_and(|c| c.ground_top > at[1] + 1) {
                        continue;
                    }
                    let (leaf, fixed) = self.table.get(state as usize).copied().unwrap_or((0, 0));
                    if leaf != Leaf::None as u8 {
                        self.sources.push(Source { at, leaf, tint: if fixed != 0 { fixed } else { foliage } });
                    }
                }
            }
        }
        self.leaves.step(dt, eye, air, &self.sources, amount, terrain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motes::Column;
    use crate::scan::class;

    struct Flat(i32);
    impl Terrain for Flat {
        fn column(&self, _x: i32, _z: i32) -> Option<Column> {
            Some(Column { ground_top: self.0, ground: class::GROUND, water: false, flowing: false })
        }
    }

    #[test]
    fn the_gusts_travel_downwind_at_about_the_winds_speed() {
        // the field at a place now is the field a gust's travel downwind later
        let dir = [0.6f32, 0.8];
        let mut worst = 0.0f32;
        for i in 0..200 {
            let p = [100.0 + i as f32 * 1.7, 300.0 - i as f32 * 0.9];
            let now = gust_field(p, dir, 50.0, 10.0);
            let later = gust_field([p[0] + dir[0] * 12.0, p[1] + dir[1] * 12.0], dir, 62.0, 10.0);
            worst = worst.max((now - later).abs());
        }
        assert!(worst < 1e-3, "{worst}");
        // gusts and lulls both: neither all calm nor all gust
        let samples: Vec<f32> = (0..2000).map(|i| gust_field([(i % 50) as f32 * 3.1, (i / 50) as f32 * 2.3], dir, 0.0, 0.0)).collect();
        let strong = samples.iter().filter(|g| **g > 0.7).count();
        let lull = samples.iter().filter(|g| **g < 0.2).count();
        assert!(strong > 150 && lull > 300, "strong {strong}, lull {lull}");
        // and the wrap doesn't show
        let a = gust_field([10.0, 20.0], dir, TRAVEL_WRAP - 0.001, 3.0);
        let b = gust_field([10.0, 20.0], dir, 0.0, 3.0);
        assert!((a - b).abs() < 2e-3);
        assert!((gust_speed(0.5) - 10.0).abs() < 1e-6);
    }

    #[test]
    fn the_weather_says_how_hard_it_blows_without_big_skies() {
        let clear = Env { rain: 0.0, thunder: 0.0, gust: 1.0, ..Env::default() };
        let rain = Env { rain: 1.0, ..clear };
        let storm = Env { rain: 1.0, thunder: 1.0, ..clear };
        assert!(strength(&clear, false) <= 0.1);
        assert!((0.25..0.5).contains(&strength(&rain, false)));
        assert!(strength(&storm, false) > 0.75);
        // with the sky's wind, the sky's
        assert_eq!(strength(&Env { wind_speed: 0.66, ..clear }, true), 0.66);
    }

    fn fall(strength: f32, seconds: f32) -> (Vec<([f64; 3], [f32; 3])>, Leaves) {
        let air = Air { dir: [1.0, 0.0], strength, gust: 0.6, travel: 0.0, seconds: 0.0 };
        let sources: Vec<Source> = (0..12).map(|i| Source { at: [i % 4, 70, i / 4], leaf: Leaf::Tinted as u8, tint: 0x48B518 }).collect();
        let mut leaves = Leaves::new();
        let mut air = air;
        let steps = (seconds / 0.05) as usize;
        for i in 0..steps {
            air.travel = (air.travel + gust_speed(strength) * 0.05) % TRAVEL_WRAP;
            air.seconds = i as f32 * 0.05;
            // (many sources, so a still air sheds a few too)
            leaves.step(0.05, [0.0, 66.0, 0.0], &air, &sources.repeat(40), 1.0, &Flat(63));
        }
        (leaves.airborne(), leaves)
    }

    #[test]
    fn leaves_fall_straight_in_still_air_and_blow_downwind_in_a_gale() {
        let (calm, _) = fall(0.0, 12.0);
        let (gale, leaves) = fall(0.9, 6.0);
        assert!(!calm.is_empty() && !gale.is_empty());
        assert!(gale.len() > calm.len() * 3, "{} {}", gale.len(), calm.len());
        let mean = |v: &[([f64; 3], [f32; 3])], i: usize| v.iter().map(|l| l.1[i]).sum::<f32>() / v.len() as f32;
        // still: down, hardly across
        assert!(mean(&calm, 1) < -0.5 && mean(&calm, 0).abs() < 0.2, "{} {}", mean(&calm, 0), mean(&calm, 1));
        // a gale: downwind, fast
        assert!(mean(&gale, 0) > 5.0, "{}", mean(&gale, 0));
        assert!(mean(&gale, 0).abs() > 4.0 * mean(&gale, 2).abs());
        // some rising in the gusts
        assert!(gale.iter().any(|l| l.1[1] > 0.2));
        let mut out = Vec::new();
        leaves.draw([0.0, 66.0, 0.0], &mut out);
        assert!(!out.is_empty() && out.iter().all(|d| d.glow == light::LEAF && d.flat != 0.0));
    }

    #[test]
    fn each_tree_sheds_its_own() {
        assert_eq!(Leaf::of("minecraft:oak_leaves"), Leaf::Tinted);
        assert_eq!(Leaf::of("minecraft:cherry_leaves"), Leaf::Cherry);
        assert_eq!(Leaf::of("minecraft:orange_poplar_leaves"), Leaf::OrangePoplar);
        assert_eq!(Leaf::of("minecraft:spruce_leaves"), Leaf::None);
        assert_eq!(Leaf::of("minecraft:stone"), Leaf::None);
    }
}
