//! The small things in the air: pollen in the daylight, seed fluff on the wind, fireflies, butterflies, gnats over
//! water, mist lying on a pond at daybreak, glints on snow, blown sand, dust in a cave (and over the arid country),
//! snow blown off the ice in a wind, steam drifting off a hot spring. A few hundred to a couple of
//! thousand of them live around the camera; each kind is as many as the place and the hour call for (`Env`), and
//! each moves in its own way. They are simulated here and drawn as one batch of sprites (render.rs).
//!
//! Nothing here touches the game: the ground is a trait.
use crate::env::Env;
use crate::scan::class;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Pollen = 0,
    Fluff = 1,
    Firefly = 2,
    Butterfly = 3,
    Gnat = 4,
    Mist = 5,
    Glint = 6,
    Sand = 7,
    Dust = 8,
    Spindrift = 9,
    Steam = 10,
}
const KINDS: usize = 11;
const ALL: [Kind; KINDS] = [
    Kind::Pollen,
    Kind::Fluff,
    Kind::Firefly,
    Kind::Butterfly,
    Kind::Gnat,
    Kind::Mist,
    Kind::Glint,
    Kind::Sand,
    Kind::Dust,
    Kind::Spindrift,
    Kind::Steam,
];

/// The cells of the sprite sheet (sprites.rs).
pub mod sprite {
    pub const SOLID: f32 = 0.0;
    pub const SOFT: f32 = 1.0;
    pub const FLUFF: f32 = 2.0;
    pub const WINGS_OPEN: f32 = 3.0;
    pub const WINGS_HALF: f32 = 4.0;
    pub const WINGS_SHUT: f32 = 5.0;
    pub const SPARKLE: f32 = 6.0;
    pub const MIST: f32 = 7.0;
}

/// A column of the land, as the motes need it.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    /// The y of the highest block that holds the sky off (the ground, a roof, or water).
    pub ground_top: i32,
    /// The class of that block (scan.rs).
    pub ground: u8,
    pub water: bool,
}

pub trait Terrain {
    /// None where the land isn't known yet.
    fn column(&self, x: i32, z: i32) -> Option<Column>;
}

#[derive(Clone, Copy, Debug)]
struct Mote {
    kind: Kind,
    pos: [f64; 3],
    vel: [f32; 3],
    /// Where it belongs: a gnat's swarm, a firefly's or a butterfly's height.
    home: [f64; 3],
    age: f32,
    life: f32,
    size: f32,
    seed: u32,
}

/// A mote as it is drawn this frame.
#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub pos: [f64; 3],
    /// Its width in blocks.
    pub size: f32,
    pub sprite: f32,
    /// Its colour and how solid it is, each 0 to 1.
    pub color: [f32; 4],
    /// 0: lit by the scene around it. 1: gives its own light.
    pub glow: f32,
    /// A turn about the view, in radians.
    pub spin: f32,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }
    /// 0 to 1.
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
}

/// How far from the camera motes live, and where they start to fade.
pub const RADIUS: f32 = 28.0;
const FADE_FROM: f32 = 21.0;

/// How many of a kind there are at full activity and the default amount, and how far out they spawn.
fn budget(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Pollen => (420.0, 22.0),
        Kind::Fluff => (26.0, 24.0),
        Kind::Firefly => (120.0, 26.0),
        Kind::Butterfly => (9.0, 20.0),
        Kind::Gnat => (72.0, 20.0),
        Kind::Mist => (30.0, 26.0),
        Kind::Glint => (80.0, 20.0),
        Kind::Sand => (240.0, 18.0),
        Kind::Dust => (130.0, 9.0),
        Kind::Spindrift => (280.0, 18.0),
        Kind::Steam => (36.0, 24.0),
    }
}

fn activity(kind: Kind, env: &Env) -> f32 {
    match kind {
        Kind::Pollen => env.pollen(),
        Kind::Fluff => env.fluff(),
        Kind::Firefly => env.fireflies(),
        Kind::Butterfly => env.butterflies(),
        Kind::Gnat => env.gnats(),
        Kind::Mist => env.mist(),
        Kind::Glint => env.glint(),
        Kind::Sand => env.sand(),
        Kind::Dust => env.dust(),
        Kind::Spindrift => env.spindrift(),
        Kind::Steam => env.steam() * (env.vent_size > 0.0) as u8 as f32,
    }
}

pub struct Motes {
    list: Vec<Mote>,
    rng: Rng,
    time: f32,
    /// Spawns owed to each kind, in fractions.
    owed: [f32; KINDS],
}

impl Default for Motes {
    fn default() -> Self {
        Self::new()
    }
}

impl Motes {
    pub fn new() -> Self {
        Self { list: Vec::with_capacity(2048), rng: Rng(0x2545_F491_4F6C_DD1D), time: 0.0, owed: [0.0; KINDS] }
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
    pub fn clear(&mut self) {
        self.list.clear();
        self.owed = [0.0; KINDS];
    }

    /// A step of `dt` seconds round the camera at `eye`, looking along `look` (a unit vector). `amount` is the
    /// player's setting (1 the default, 0 none).
    pub fn step(&mut self, dt: f32, eye: [f64; 3], look: [f32; 3], env: &Env, amount: f32, terrain: &dyn Terrain) {
        let dt = dt.clamp(0.0, 0.1);
        self.time += dt;
        let time = self.time;
        let wind = [env.wind[0] * env.wind_speed, env.wind[1] * env.wind_speed];
        let gust = 0.6 + 0.8 * env.gust;
        // move and age them
        self.list.retain_mut(|m| {
            m.age += dt;
            let s = m.seed as f32 * (1.0 / 4_294_967_296.0) * 100.0;
            match m.kind {
                Kind::Pollen | Kind::Dust => {
                    let drift = if m.kind == Kind::Pollen { 2.2 } else { 0.25 };
                    let target = [
                        wind[0] * drift * gust + 0.18 * (time * 0.7 + s).sin(),
                        -0.02 + 0.07 * (time * 0.45 + s * 1.7).sin(),
                        wind[1] * drift * gust + 0.18 * (time * 0.6 + s * 2.3).cos(),
                    ];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 1.5).min(1.0);
                    }
                }
                Kind::Fluff => {
                    let target = [
                        wind[0] * 3.0 * gust,
                        0.12 * (time * 0.8 + s).sin() - 0.05 + 0.25 * env.gust * (time * 0.31 + s).sin().max(0.0),
                        wind[1] * 3.0 * gust,
                    ];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 1.2).min(1.0);
                    }
                }
                Kind::Firefly => {
                    // a slow wander, kept near the height it started at
                    let target = [
                        0.45 * (time * 0.37 + s).sin() + 0.25 * (time * 0.83 + s * 3.1).sin(),
                        0.3 * (time * 0.51 + s * 1.3).sin() + ((m.home[1] - m.pos[1]) as f32) * 0.6,
                        0.45 * (time * 0.41 + s * 2.2).cos() + 0.25 * (time * 0.77 + s * 0.7).cos(),
                    ];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 2.0).min(1.0);
                    }
                }
                Kind::Butterfly => {
                    // a heading that keeps changing, a bobbing height, and now and then a dart
                    let heading = s + time * 0.6 + 1.8 * (time * 0.23 + s).sin() + 0.9 * (time * 1.1 + s * 2.0).sin();
                    let speed = 1.1 + 0.6 * (time * 0.9 + s).sin();
                    let bob = 0.9 * (time * 5.0 + s).sin() + ((m.home[1] - m.pos[1]) as f32) * 1.5;
                    let target = [heading.cos() * speed + wind[0], bob, heading.sin() * speed + wind[1]];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 4.0).min(1.0);
                    }
                }
                Kind::Gnat => {
                    // each circles its swarm's centre on its own little orbit
                    let (a, b, c) = (time * (2.1 + (s * 0.37).fract()) + s, time * (1.7 + (s * 0.61).fract()) + s * 2.0, time * 2.9 + s * 3.0);
                    let r = 0.25 + 0.35 * (s * 0.13).fract();
                    m.pos = [
                        m.home[0] + f64::from(a.cos() * r + wind[0] * 0.2),
                        m.home[1] + f64::from(c.sin() * r * 0.6),
                        m.home[2] + f64::from(b.sin() * r + wind[1] * 0.2),
                    ];
                    m.vel = [0.0; 3];
                }
                Kind::Mist => {
                    let target = [wind[0] * 0.8 + 0.05 * (time * 0.1 + s).sin(), 0.01 * (time * 0.2 + s).sin(), wind[1] * 0.8];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 0.5).min(1.0);
                    }
                }
                Kind::Glint => {}
                Kind::Spindrift => {
                    // skimming the snow fast, lifted in the gusts
                    let target = [wind[0] * 11.0 * gust, 0.35 * (time * 4.0 + s).sin() + 0.5 * env.gust - 0.15, wind[1] * 11.0 * gust];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 3.5).min(1.0);
                    }
                }
                Kind::Steam => {
                    // rising off the water, slowing as it cools, carried off by the wind
                    let t = m.age / m.life;
                    let target = [wind[0] * 1.6 + 0.12 * (time * 0.7 + s).sin(), 1.1 * (1.0 - 0.6 * t), wind[1] * 1.6 + 0.12 * (time * 0.6 + s).cos()];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 1.2).min(1.0);
                    }
                }
                Kind::Sand => {
                    let target = [wind[0] * 9.0 * gust, 0.25 * (time * 3.0 + s).sin(), wind[1] * 9.0 * gust];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 3.0).min(1.0);
                    }
                }
            }
            for i in 0..3 {
                m.pos[i] += f64::from(m.vel[i] * dt);
            }
            let d = [(m.pos[0] - eye[0]) as f32, (m.pos[1] - eye[1]) as f32, (m.pos[2] - eye[2]) as f32];
            m.age < m.life && d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < (RADIUS + 4.0) * (RADIUS + 4.0)
        });

        // bring each kind up to what the place and the hour call for, over a few seconds
        let mut counts = [0usize; KINDS];
        for m in &self.list {
            counts[m.kind as usize] += 1;
        }
        for kind in ALL {
            let k = kind as usize;
            let (full, reach) = budget(kind);
            let want = full * activity(kind, env).clamp(0.0, 1.0) * amount.clamp(0.0, 3.0);
            let have = counts[k] as f32;
            if want <= have {
                self.owed[k] = 0.0;
                continue;
            }
            // (sand and glints come and go fast; the rest take their time)
            let rate = match kind {
                Kind::Sand | Kind::Glint => want * 1.5,
                _ => (want * 0.25).max(4.0),
            };
            self.owed[k] = (self.owed[k] + rate * dt).min(want - have);
            let mut tries = 0;
            while self.owed[k] >= 1.0 && tries < 64 {
                tries += 1;
                if self.spawn(kind, eye, look, reach, env, terrain) {
                    self.owed[k] -= 1.0;
                }
            }
            if tries >= 64 {
                // (nowhere to put them just now)
                self.owed[k] = 0.0;
            }
        }
    }

    fn spawn(&mut self, kind: Kind, eye: [f64; 3], look: [f32; 3], reach: f32, env: &Env, terrain: &dyn Terrain) -> bool {
        let rng = &mut self.rng;
        // somewhere round the camera, more often ahead of it than behind
        let angle = rng.unit() * std::f32::consts::TAU;
        let r = reach * rng.unit().sqrt();
        let mut off = [angle.cos() * r, angle.sin() * r];
        if off[0] * look[0] + off[1] * look[2] < 0.0 && rng.unit() < 0.6 {
            off = [-off[0], -off[1]];
        }
        let (x, z) = (eye[0] + f64::from(off[0]), eye[2] + f64::from(off[1]));
        if kind == Kind::Dust {
            // anywhere in the still air round the camera
            let y = eye[1] + f64::from(rng.range(-3.0, 4.0));
            let (life, size, seed) = (rng.range(8.0, 16.0), rng.range(0.025, 0.045), rng.next());
            self.list.push(Mote { kind, pos: [x, y, z], vel: [0.0; 3], home: [x, y, z], age: 0.0, life, size, seed });
            return true;
        }
        if kind == Kind::Steam {
            // off the vent nearest (env.vent), over its water
            let r = 0.5 * env.vent_size.min(24.0) + 1.0;
            let (a, d) = (rng.unit() * std::f32::consts::TAU, r * rng.unit().sqrt());
            let pos = [env.vent[0] + f64::from(a.cos() * d), env.vent[1] + f64::from(rng.range(0.2, 1.2)), env.vent[2] + f64::from(a.sin() * d)];
            let off = [(pos[0] - eye[0]) as f32, (pos[1] - eye[1]) as f32, (pos[2] - eye[2]) as f32];
            if off[0] * off[0] + off[1] * off[1] + off[2] * off[2] > RADIUS * RADIUS {
                return false;
            }
            let (life, size, seed) = (rng.range(4.0, 8.0), rng.range(1.2, 2.6), rng.next());
            self.list.push(Mote { kind, pos, vel: [0.0; 3], home: pos, age: 0.0, life, size, seed });
            return true;
        }
        let Some(col) = terrain.column(x.floor() as i32, z.floor() as i32) else {
            return false;
        };
        let top = f64::from(col.ground_top) + 1.0;
        let sandy = col.ground == class::GROUND + crate::habitat::Ground::Sand as u8
            || col.ground == class::GROUND + crate::habitat::Ground::RedSand as u8;
        let snowy = col.ground == class::GROUND + crate::habitat::Ground::Snow as u8;
        let (y, life, size) = match kind {
            Kind::Pollen => (top + f64::from(0.3 + 9.0 * rng.unit() * rng.unit()), rng.range(7.0, 15.0), rng.range(0.03, 0.055)),
            Kind::Fluff => (top + f64::from(rng.range(0.5, 6.0)), rng.range(9.0, 18.0), rng.range(0.1, 0.15)),
            Kind::Firefly => (top + f64::from(rng.range(0.4, 2.6)), rng.range(9.0, 22.0), rng.range(0.07, 0.1)),
            Kind::Butterfly if !col.water => (top + f64::from(rng.range(0.6, 2.2)), rng.range(14.0, 30.0), rng.range(0.24, 0.32)),
            Kind::Gnat if col.water || env.habitat.wet > 0.9 => (top + f64::from(rng.range(0.8, 1.9)), rng.range(12.0, 24.0), 0.03),
            Kind::Mist if col.water || env.wetness > 0.3 || env.habitat.wet > 0.9 => {
                (top + f64::from(rng.range(0.2, 0.9)), rng.range(10.0, 20.0), rng.range(2.4, 4.6))
            }
            Kind::Glint if snowy => (top + 0.02, rng.range(0.25, 0.7), rng.range(0.1, 0.16)),
            Kind::Spindrift if snowy || env.ice > 0.4 && !col.water => {
                (top + f64::from(rng.range(0.05, 1.1)), rng.range(0.8, 2.0), rng.range(0.035, 0.06))
            }
            Kind::Sand if sandy => (top + f64::from(rng.range(0.05, 0.7)), rng.range(0.8, 1.8), rng.range(0.03, 0.05)),
            _ => return false,
        };
        // (not far above or below the camera: a cliff's top or a valley's floor is out of sight)
        if (y - eye[1]).abs() > 16.0 {
            return false;
        }
        let seed = rng.next();
        let mote = Mote { kind, pos: [x, y, z], vel: [0.0; 3], home: [x, y, z], age: 0.0, life, size, seed };
        if kind == Kind::Gnat {
            // a swarm at a time
            for _ in 0..18 {
                let seed = rng.next();
                self.list.push(Mote { seed, life: life + rng.range(-2.0, 2.0), ..mote });
            }
        } else {
            self.list.push(mote);
        }
        true
    }

    /// The motes as sprites, into `out` (cleared first). `eye` is the camera.
    pub fn draw(&self, eye: [f64; 3], env: &Env, out: &mut Vec<Drawn>) {
        out.clear();
        let time = self.time;
        for m in &self.list {
            let s = m.seed as f32 * (1.0 / 4_294_967_296.0);
            let d = [(m.pos[0] - eye[0]) as f32, (m.pos[1] - eye[1]) as f32, (m.pos[2] - eye[2]) as f32];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let far = 1.0 - ((dist - FADE_FROM) / (RADIUS - FADE_FROM)).clamp(0.0, 1.0);
            let t = m.age / m.life;
            // in over the first tenth of its life, out over the last quarter
            let envelope = (t / 0.1).min(1.0) * ((1.0 - t) / 0.25).min(1.0) * far;
            if envelope <= 0.003 {
                continue;
            }
            let plain = |color: [f32; 3], alpha: f32, sprite: f32| Drawn {
                pos: m.pos,
                size: m.size,
                sprite,
                color: [color[0], color[1], color[2], alpha * envelope],
                glow: 0.0,
                spin: 0.0,
            };
            match m.kind {
                Kind::Pollen => {
                    // (each catches the light now and then as it turns)
                    let twinkle = 0.55 + 0.45 * (time * (1.5 + s * 2.0) + s * 40.0).sin();
                    out.push(plain([1.0, 0.95, 0.72], 0.6 * twinkle, sprite::SOLID));
                }
                Kind::Dust => out.push(plain([0.92, 0.9, 0.84], 0.4, sprite::SOLID)),
                Kind::Sand => out.push(plain([0.87, 0.77, 0.56], 0.55, sprite::SOLID)),
                Kind::Fluff => out.push(Drawn { spin: time * (0.4 + s) + s * 6.0, ..plain([1.0, 1.0, 0.97], 0.85, sprite::FLUFF) }),
                Kind::Firefly => {
                    // long dark, then a slow pulse: each on its own clock
                    let period = 2.4 + 3.0 * s;
                    let phase = ((time + s * 31.0) / period).fract();
                    let pulse = (1.0 - (phase / 0.38)).max(0.0);
                    let lit = (pulse * (1.0 - pulse) * 4.0).powf(0.8) * envelope;
                    if lit > 0.01 {
                        let color = [0.78, 1.0, 0.3];
                        out.push(Drawn { pos: m.pos, size: m.size * 6.0, sprite: sprite::SOFT, color: [color[0], color[1], color[2], 0.3 * lit], glow: 1.0, spin: 0.0 });
                        out.push(Drawn { pos: m.pos, size: m.size, sprite: sprite::SOLID, color: [0.93, 1.0, 0.6, lit], glow: 1.0, spin: 0.0 });
                    } else {
                        // (the insect itself, barely seen)
                        out.push(plain([0.12, 0.12, 0.08], 0.5, sprite::SOLID));
                    }
                }
                Kind::Butterfly => {
                    const WINGS: [[f32; 3]; 6] = [
                        [1.0, 0.62, 0.12],
                        [1.0, 0.93, 0.35],
                        [0.98, 0.98, 0.95],
                        [0.45, 0.68, 1.0],
                        [0.95, 0.45, 0.3],
                        [0.75, 0.55, 0.95],
                    ];
                    let color = WINGS[(m.seed % 6) as usize];
                    let flap = (time * 17.0 + s * 9.0).sin();
                    let frame = if flap > 0.35 { sprite::WINGS_OPEN } else if flap > -0.35 { sprite::WINGS_HALF } else { sprite::WINGS_SHUT };
                    // turned the way it flies, as far as a flat picture can be
                    let spin = if m.vel[0] * m.vel[0] + m.vel[2] * m.vel[2] > 0.01 { 0.25 * (time * 2.0 + s).sin() } else { 0.0 };
                    out.push(Drawn { spin, ..plain(color, 1.0, frame) });
                }
                Kind::Gnat => out.push(plain([0.1, 0.1, 0.08], 0.75, sprite::SOLID)),
                Kind::Mist => {
                    let breathe = 0.8 + 0.2 * (time * 0.2 + s * 20.0).sin();
                    out.push(Drawn { spin: s * 6.0, ..plain([0.86, 0.9, 0.94], 0.075 * breathe * env.mist().sqrt().max(0.3), sprite::MIST) });
                }
                Kind::Spindrift => out.push(plain([0.96, 0.98, 1.0], 0.7, sprite::SOLID)),
                Kind::Steam => {
                    // (it spreads as it rises, and thins)
                    out.push(Drawn { size: m.size * (1.0 + 1.6 * t), spin: s * 6.0 + time * 0.1, ..plain([0.95, 0.96, 0.97], 0.16 * (1.0 - 0.5 * t), sprite::MIST) });
                }
                Kind::Glint => {
                    let flash = (t * std::f32::consts::PI).sin();
                    out.push(Drawn { pos: m.pos, size: m.size, sprite: sprite::SPARKLE, color: [1.0, 1.0, 1.0, flash * far], glow: 1.0, spin: s * 1.5 });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::habitat::{Ground, habitat};

    struct Lawn(u8, bool);
    impl Terrain for Lawn {
        fn column(&self, _x: i32, _z: i32) -> Option<Column> {
            Some(Column { ground_top: 63, ground: self.0, water: self.1 })
        }
    }

    fn run(env: &Env, terrain: &dyn Terrain, seconds: f32) -> (Motes, Vec<Drawn>) {
        let mut motes = Motes::new();
        let eye = [0.5, 65.6, 0.5];
        for _ in 0..(seconds * 60.0) as usize {
            motes.step(1.0 / 60.0, eye, [0.0, 0.0, 1.0], env, 1.0, terrain);
        }
        let mut drawn = Vec::new();
        motes.draw(eye, env, &mut drawn);
        (motes, drawn)
    }
    fn count(motes: &Motes, kind: Kind) -> usize {
        motes.list.iter().filter(|m| m.kind == kind).count()
    }

    #[test]
    fn a_sunny_meadow_fills_with_pollen_and_a_night_forest_with_fireflies() {
        let grass = class::GROUND + Ground::Grass as u8;
        let day = Env { habitat: habitat("minecraft:meadow"), sun: 1.0, ..Env::default() };
        let (motes, drawn) = run(&day, &Lawn(grass, false), 20.0);
        assert!(count(&motes, Kind::Pollen) > 300, "{}", count(&motes, Kind::Pollen));
        assert!(count(&motes, Kind::Butterfly) >= 5);
        assert_eq!(count(&motes, Kind::Firefly), 0);
        assert!(drawn.iter().all(|d| d.color.iter().all(|c| (0.0..=1.0).contains(c)) && d.size > 0.0));
        // all of them within reach of the camera, and above the ground
        assert!(motes.list.iter().all(|m| m.pos[1] > 63.5 && (m.pos[0] - 0.5).abs() < 40.0));

        let night = Env { habitat: habitat("minecraft:forest"), sun: 0.0, ..Env::default() };
        let (motes, _) = run(&night, &Lawn(grass, false), 20.0);
        assert!(count(&motes, Kind::Firefly) > 40);
        assert_eq!(count(&motes, Kind::Pollen), 0);
    }

    #[test]
    fn nothing_flies_in_the_rain_or_with_the_setting_at_none() {
        let grass = class::GROUND + Ground::Grass as u8;
        let rain = Env { habitat: habitat("minecraft:meadow"), sun: 1.0, rain: 1.0, wetness: 1.0, ..Env::default() };
        assert_eq!(run(&rain, &Lawn(grass, false), 10.0).0.len(), 0);
        let day = Env { habitat: habitat("minecraft:meadow"), sun: 1.0, ..Env::default() };
        let mut motes = Motes::new();
        for _ in 0..600 {
            motes.step(1.0 / 60.0, [0.5, 65.6, 0.5], [0.0, 0.0, 1.0], &day, 0.0, &Lawn(grass, false));
        }
        assert!(motes.is_empty());
    }

    #[test]
    fn spindrift_blows_over_the_ice_and_steam_rises_off_a_spring() {
        let windy = Env { habitat: habitat("minecraft:snowy_slopes"), ice: 1.0, wind_speed: 0.8, gust: 0.7, exposure: 0.8, ..Env::default() };
        let (motes, _) = run(&windy, &Lawn(class::SOLID, false), 5.0);
        assert!(count(&motes, Kind::Spindrift) > 60, "{}", count(&motes, Kind::Spindrift));
        let spring = Env { springs: 1.0, vent: [6.0, 63.0, 4.0], vent_size: 8.0, ..Env::default() };
        let (motes, drawn) = run(&spring, &Lawn(class::GROUND, false), 8.0);
        assert!(count(&motes, Kind::Steam) > 10, "{}", count(&motes, Kind::Steam));
        assert!(motes.list.iter().filter(|m| m.kind == Kind::Steam).all(|m| (m.pos[0] - 6.0).abs() < 30.0 && m.pos[1] > 63.0));
        assert!(drawn.iter().all(|d| d.color.iter().all(|c| (0.0..=1.0).contains(c))));
        // no vent known, no steam
        let (motes, _) = run(&Env { vent_size: 0.0, ..spring }, &Lawn(class::GROUND, false), 4.0);
        assert_eq!(count(&motes, Kind::Steam), 0);
    }

    #[test]
    fn sand_blows_only_over_sand() {
        let windy = Env { habitat: habitat("minecraft:desert"), sun: 1.0, wind_speed: 0.8, ..Env::default() };
        let sand = class::GROUND + Ground::Sand as u8;
        let (motes, _) = run(&windy, &Lawn(sand, false), 5.0);
        assert!(count(&motes, Kind::Sand) > 50);
        let (motes, _) = run(&windy, &Lawn(class::SOLID, false), 5.0);
        assert_eq!(count(&motes, Kind::Sand), 0);
    }
}
