//! The small things in the air: pollen in the daylight, seed fluff on the wind, fireflies, butterflies, gnats over
//! water, mist lying on a pond at daybreak, glints on snow, blown sand, dust in a cave (and over the arid country),
//! snow blown off the ice in a wind, steam rising off a hot spring in plumes; and on the water, foam: flecks and
//! streaks drifting down a stream at its current (Ranges' map, or the game's own running water), eddies turning
//! behind a rock, at a bend and where streams meet, white water on a rapid and at the foot of a fall, surf washing
//! up a shore wave by wave, and out on the sea the swell rolling in and whitecaps in a wind. A few hundred to a
//! couple of thousand of them live around the camera; each kind is as many as the place and the hour call for
//! (`Env`), and each moves in its own way. They are simulated here and drawn as one batch of sprites (render.rs).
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
    /// A puff of a spring's steam, rising in one of its columns, curling and thinning, carried by the wind.
    Steam = 10,
    /// Flecks and streaks of foam on a stream, drifting at its current: the more, the rougher it runs.
    Foam = 11,
    /// White water at the foot of a fall: spreading over its pool, and spray rising off it.
    WhiteWater = 12,
    /// Foam along a shore where the waves break, washing up and drawing back with each wave.
    Surf = 13,
    /// An eddy turning on a stream: behind a rock, at a bend, where streams meet.
    Eddy = 14,
    /// Churned white water on a rapid, riding the current.
    Rapids = 15,
    /// The swell on the open sea: a long, faint crest rolling in toward the shore.
    Swell = 16,
    /// A whitecap on the open sea in a wind: a patch of foam that breaks and fades.
    Whitecap = 17,
    /// The low haze lying over a hot spring's pools: hugging the water, drifting slowly, thinning as it rises.
    Haze = 18,
    /// A puff of a volcano's smoke: rising slowly off its crater, dark grey, drifting downwind and thinning as it
    /// goes; seen from far off.
    Smoke = 19,
    /// An ember rising from a crater's lava: a small glowing speck, gone within a few blocks.
    Ember = 20,
}
const KINDS: usize = 21;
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
    Kind::Foam,
    Kind::WhiteWater,
    Kind::Surf,
    Kind::Eddy,
    Kind::Rapids,
    Kind::Swell,
    Kind::Whitecap,
    Kind::Haze,
    Kind::Smoke,
    Kind::Ember,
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
    pub const FOAM: f32 = 8.0;
    pub const STREAK: f32 = 9.0;
    pub const PLUME: f32 = 10.0;
    pub const SWIRL: f32 = 11.0;
}

/// How a mote is lit (`Drawn::glow`, motes.wgsl).
pub mod light {
    /// By the picture behind it: it shines in a sunbeam and vanishes in the dark.
    pub const SCENE: f32 = 0.0;
    /// Its own light, added to the picture (a firefly, a glint).
    pub const OWN: f32 = 1.0;
    /// Vapour lit by the sun and the sky: bright on the sun's side, silvered against the sun, soft at night.
    pub const VAPOUR: f32 = 2.0;
    /// Foam: white in the light falling on the water, which its picture (dark water) understates.
    pub const FOAM: f32 = 3.0;
    /// A falling leaf (wind.rs): by the day's light, shaded where the picture behind it is in shadow, so it stays a
    /// leaf against the sky and in a wood's shade alike.
    pub const LEAF: f32 = 4.0;
}

/// A column of the land, as the motes need it.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    /// The y of the highest block that holds the sky off (the ground, a roof, or water).
    pub ground_top: i32,
    /// The class of that block (scan.rs).
    pub ground: u8,
    pub water: bool,
    /// Its water is the game's running water (not a source): it flows, whichever way its neighbours say.
    pub flowing: bool,
}

pub trait Terrain {
    /// None where the land isn't known yet.
    fn column(&self, x: i32, z: i32) -> Option<Column>;
    /// How a stream's water runs at x z (Ranges' map): its current (blocks a second, x and z) and how rough it runs
    /// (0 to 1); None off a stream, or without the map.
    fn flow(&self, _x: f64, _z: f64) -> Option<[f32; 3]> {
        None
    }
    /// The y of the top block under a column's water (its bed), where it is known.
    fn bed(&self, _x: i32, _z: i32) -> Option<i32> {
        None
    }
    /// The biome's tint of the water at x z (0 to 1, as the game tints it), where it is known.
    fn water_tint(&self, _x: i32, _z: i32) -> Option<[f32; 3]> {
        None
    }
    /// How light the bed under a column's water is (0 mud to 1 sand), where it is known.
    fn bed_light(&self, _x: i32, _z: i32) -> Option<f32> {
        None
    }
    /// Water under something at x z, where its top isn't water: under a lily pad, or under an overhang with air
    /// between (the water map takes it for water where it reaches open water at the same level).
    fn covered(&self, _x: i32, _z: i32) -> Option<Covered> {
        None
    }
}

/// Water under something (`Terrain::covered`): its top block, its bed (as `Terrain::bed`), how light the bed is,
/// whether it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Covered {
    pub top: i32,
    pub bed: Option<i32>,
    pub bed_light: f32,
    pub flowing: bool,
}

/// Ranges' current, kept by the world's column it was read at, from every lattice of it heard (`Senses::flow`).
///
/// Each lattice Ranges hands over is laid round the place last asked about (by this mod or by Big Skies), so its
/// points fall on different columns as the player moves; read point by point (the point nearest), the current at a
/// spot of a river changed with every step, and with it the river's look. What a column's current is doesn't change,
/// so every point heard is kept under its own column, with the lattice it came in (the first to reach it: a point
/// heard again keeps its first lattice). A column is read from the points round it of one lattice only, the first
/// heard of those round it, blended by nearness: so the lattices heard after it, their points falling between, never
/// change it, and a spot of a river reads the same whichever way the player came and however far they have gone. A
/// river once heard keeps its current when the player has gone on (the lattice reaches only forty blocks).
#[derive(Clone, Debug, Default)]
pub struct Currents {
    /// Each point heard: its current (None off a stream), and the lattice it came in.
    points: std::collections::HashMap<[i32; 2], (Option<[f32; 3]>, u32)>,
    /// The lattices heard.
    heard: u32,
}

impl Currents {
    /// How far round a column points are looked for (blocks): the lattice's spacing, corner to corner, and a little.
    const REACH: i32 = 3;
    /// Kept so many at most; past it, those furthest from the newest lattice go.
    const MOST: usize = 400_000;

    /// A lattice of points `step` blocks apart, `n` a side, its north-west point at `corner` (row by row).
    pub fn hear(&mut self, corner: [i32; 2], step: i32, n: usize, points: &[Option<[f32; 3]>]) {
        self.heard += 1;
        for (k, p) in points.iter().enumerate().take(n * n) {
            let at = [corner[0] + (k % n) as i32 * step, corner[1] + (k / n) as i32 * step];
            self.points.entry(at).or_insert((*p, self.heard));
        }
        if self.points.len() > Self::MOST {
            let middle = [corner[0] + step * n as i32 / 2, corner[1] + step * n as i32 / 2];
            let far = |p: &[i32; 2]| (p[0] - middle[0]).abs().max((p[1] - middle[1]).abs());
            let mut d: Vec<i32> = self.points.keys().map(far).collect();
            let limit = *d.select_nth_unstable(Self::MOST * 3 / 4).1;
            self.points.retain(|p, _| far(p) < limit);
        }
    }

    /// The current at x z (as `Terrain::flow`): the points round it of the first lattice heard there, blended (its
    /// own point counting most); None where nothing was heard round it, or where those points say more of it is off a
    /// stream than on one.
    pub fn at(&self, x: f64, z: f64) -> Option<[f32; 3]> {
        let c = [x.floor() as i32, z.floor() as i32];
        let round = || {
            (-Self::REACH..=Self::REACH)
                .flat_map(|dz| (-Self::REACH..=Self::REACH).map(move |dx| (dx, dz)))
                .filter_map(|(dx, dz)| self.points.get(&[c[0] + dx, c[1] + dz]).map(|p| (dx, dz, p)))
        };
        let first = round().map(|(_, _, p)| p.1).min()?;
        let (mut sum, mut on, mut off) = ([0.0f32; 3], 0.0f32, 0.0f32);
        for (dx, dz, (p, lattice)) in round() {
            if *lattice != first {
                continue;
            }
            let w = 1.0 / (0.5 + (dx * dx + dz * dz) as f32);
            match p {
                Some(f) => {
                    (0..3).for_each(|i| sum[i] += f[i] * w);
                    on += w;
                }
                None => off += w,
            }
        }
        (on > 0.0 && on >= off).then(|| sum.map(|v| v / on))
    }
}

/// Whether `x z`, on water running `cx cz`, is in the slack water by a bank: land within a block and a half across
/// the current.
fn by_bank(terrain: &dyn Terrain, x: f64, z: f64, cx: f32, cz: f32) -> bool {
    let speed = cx.hypot(cz);
    if speed < 0.05 {
        return false;
    }
    let (px, pz) = (f64::from(-cz / speed), f64::from(cx / speed));
    [1.5, -1.5].iter().any(|r| !terrain.column((x + px * r).floor() as i32, (z + pz * r).floor() as i32).is_some_and(|c| c.water))
}

/// How the water runs at x z, as the foam rides it: Ranges' current, read round the point and blended (its lattice
/// is four blocks apart and gives the point nearest, so a stream narrower than that would have its current only
/// here and there across it); where the map says nothing, the game's own running water, from its neighbours.
pub fn current(terrain: &dyn Terrain, x: f64, z: f64) -> Option<[f32; 3]> {
    let (mut sum, mut weight) = ([0.0f32; 3], 0.0f32);
    for (dx, dz, w) in [(0.0, 0.0, 2.0), (1.6, 0.0, 1.0), (-1.6, 0.0, 1.0), (0.0, 1.6, 1.0), (0.0, -1.6, 1.0)] {
        if let Some(f) = terrain.flow(x + dx, z + dz) {
            for i in 0..3 {
                sum[i] += f[i] * w;
            }
            weight += w;
        }
    }
    if weight > 0.0 {
        return Some(sum.map(|v| v / weight));
    }
    engine_flow(terrain, x.floor() as i32, z.floor() as i32)
}

/// The game's running water at block column x z: it runs away from still (source) water beside it, toward running
/// water and lower water beside it, and off an edge where the ground drops away (a fall). None for still water.
fn engine_flow(terrain: &dyn Terrain, x: i32, z: i32) -> Option<[f32; 3]> {
    let here = terrain.column(x, z).filter(|c| c.water && c.flowing)?;
    let mut v = [0.0f32; 2];
    let mut drop = 0.0f32;
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
        let Some(n) = terrain.column(x + dx, z + dz) else { continue };
        let len = ((dx * dx + dz * dz) as f32).sqrt();
        let push = if n.water {
            1.5 * (here.ground_top - n.ground_top) as f32 + if n.flowing { 0.3 } else { -0.6 }
        } else if n.ground_top < here.ground_top {
            drop = drop.max(1.0);
            1.0
        } else {
            0.0
        };
        v[0] += dx as f32 / len * push;
        v[1] += dz as f32 / len * push;
    }
    let speed = v[0].hypot(v[1]);
    (speed > 0.05).then(|| [v[0] / speed * 1.1, v[1] / speed * 1.1, 0.45 + 0.4 * drop])
}

#[derive(Clone, Copy, Debug)]
struct Mote {
    kind: Kind,
    pos: [f64; 3],
    vel: [f32; 3],
    /// Where it belongs: a gnat's swarm, a firefly's or a butterfly's height, a surf line's place on the water, the
    /// foot of a steam column.
    home: [f64; 3],
    age: f32,
    life: f32,
    size: f32,
    seed: u32,
    /// Two numbers of the kind's own: for surf the way inland (x, z); for an eddy its turn rate and its turn so far;
    /// for steam its spin rate and its column's strength; for the swell the way it rolls (x, z).
    more: [f32; 2],
    /// How far in a cave it is (`cave::cave`), for what is lit as the water is: below 0 until it is looked at.
    dark: f32,
    /// How far in out of the wind it is (`cave::cave` where it starts: 0 under the open sky, 1 in a cave, under the
    /// land), for what the wind carries; below 0 until it is looked at. The wind it rides is the open's share.
    sheltered: f32,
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
    /// How it is lit (`light`).
    pub glow: f32,
    /// A turn about the view, in radians; for one lying flat, the way it points (radians from east toward south).
    pub spin: f32,
    /// 0: it faces the camera. Above 0: it lies flat on the water, this many times longer (along `spin`) than wide.
    /// Below 0: it faces the camera, as wide across as its negative says (a leaf turned edge on is narrow).
    pub flat: f32,
}

/// How high over a water block's top foam lies (its surface is 1/9 under the top: a hair above it).
const ON_WATER: f64 = -0.09;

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

/// 0 to 1 from three integers and a salt.
fn hashed(x: i64, z: i64, salt: u64) -> f32 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ salt;
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h & 0xFF_FFFF) as f32 / 16_777_216.0
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    crate::env::smoothstep(a, b, x)
}

/// How far off a volcano's smoke is seen (it is drawn so far, fading out from `SMOKE_FADE`).
pub const SMOKE_RADIUS: f32 = 320.0;
const SMOKE_FADE: f32 = 220.0;

/// How far from the camera motes live, and where they start to fade.
pub const RADIUS: f32 = 28.0;
const FADE_FROM: f32 = 21.0;

/// The seconds a wave takes to come in, break, wash up and draw back.
const WAVE: f32 = 7.5;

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
        Kind::Steam => (150.0, 24.0),
        Kind::Haze => (340.0, 28.0),
        Kind::Smoke => (120.0, 28.0),
        Kind::Ember => (45.0, 28.0),
        Kind::Foam => (260.0, 24.0),
        Kind::WhiteWater => (220.0, 24.0),
        Kind::Surf => (380.0, 24.0),
        Kind::Eddy => (16.0, 24.0),
        Kind::Rapids => (110.0, 24.0),
        Kind::Swell => (46.0, 26.0),
        Kind::Whitecap => (90.0, 26.0),
    }
}

fn activity(kind: Kind, env: &Env) -> f32 {
    // (with the waves drawn, the foam on the water and the surf are theirs; the spray off a fall is still the motes')
    if env.waves && (on_water(kind) || kind == Kind::Surf) {
        return 0.0;
    }
    // (what lives on the land's top, out of sight and out of the wind over a cave's roof: none deep in one; by a
    // skylight or a cave's mouth, some)
    let surface = 1.0 - env.under;
    match kind {
        Kind::Pollen | Kind::Fluff | Kind::Firefly | Kind::Butterfly | Kind::Gnat | Kind::Mist | Kind::Glint | Kind::Sand | Kind::Spindrift => {
            surface * activity_open(kind, env)
        }
        _ => activity_open(kind, env),
    }
}

fn activity_open(kind: Kind, env: &Env) -> f32 {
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
        Kind::Steam => (env.steam() * env.steam_density() * (env.vent_size > 0.0 && env.vent_column) as u8 as f32).max(grate_steam(env)),
        Kind::Haze => env.steam() * env.steam_density() * (env.vent_size > 0.0) as u8 as f32,
        // (a dormant volcano: a faint wisp, no embers)
        Kind::Smoke => (env.volcano_size > 0.0) as u8 as f32 * if env.volcano_active { 1.0 } else { 0.12 },
        Kind::Ember => (env.volcano_size > 0.0 && env.volcano_active) as u8 as f32,
        Kind::Foam | Kind::Eddy | Kind::Rapids => env.foam,
        Kind::WhiteWater => env.white * (env.fall_width > 0.0) as u8 as f32,
        Kind::Surf => env.breakers,
        Kind::Swell => env.sea * (0.45 + 0.55 * env.wind_speed.min(1.0)),
        Kind::Whitecap => env.sea * crate::env::smoothstep(0.3, 0.85, env.wind_speed),
    }
}

/// Steam off a copper cave's vents (`Env::grates`): the more of the nearest within reach, a plume each, the thicker
/// the stiller and the colder the air (never under half: a cave's air is damp and still), and the whole of the
/// steam's share while one bursts (`Env::vent_bursting`, James 1.0: "more dramatic"). Never more than the steam's
/// budget (`budget`: 150 wisps), however many vents burst.
fn grate_steam(env: &Env) -> f32 {
    if env.grate_count == 0 {
        return 0.0;
    }
    let breath = (0.5 * f32::from(env.grate_count)).min(1.0) * env.steam_density().max(0.6);
    (breath * (0.55 + 0.45 * env.vent_bursting) + 0.6 * env.vent_bursting).min(1.0)
}

/// One of the columns of hot water the vent's rising steam comes off (`k`, one of a score, the same every time): a
/// column of the vent's own pool (env.vent: its middle and the top of its pool), found by trying a few places in the
/// pool's middle round it in turn, each a block in from its rim; the foot of the steam on the water there, and how
/// strongly it steams (the most near the middle). None if there is no such water (a steam vent in the rock, a
/// fissure, a point off its pool).
fn steam_column(env: &Env, terrain: &dyn Terrain, k: u32) -> Option<([f64; 3], f32)> {
    let (vx, vz) = (env.vent[0].floor() as i64, env.vent[2].floor() as i64);
    let pool = 0.5 * env.vent_size.min(24.0);
    let reach = 0.6 * pool + 1.0;
    for t in 0..16u64 {
        let salt = u64::from(k) * 16 + t;
        let (a, d) = (hashed(vx, vz, 0xA9 ^ salt) * std::f32::consts::TAU, reach * hashed(vx, vz, 0xD1 ^ salt).sqrt());
        let (x, z) = (env.vent[0] + f64::from(a.cos() * d), env.vent[2] + f64::from(a.sin() * d));
        // (the vent's own pool, at its height: not a terrace below it; and a block in from its rim)
        let Some((surface, _)) = hot_water(env, terrain, x, z).filter(|&(_, hot)| hot >= 1.0) else { continue };
        let inside = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
            .iter()
            .all(|(dx, dz)| hot_water(env, terrain, x + dx, z + dz).is_some_and(|(y, _)| (y - surface).abs() < 0.5));
        if !inside {
            continue;
        }
        let near = 1.0 / (1.0 + (d / (pool + 1.5)).powi(2) * 0.6);
        let strength = (0.55 + 0.45 * hashed(vx, vz, 0x57EA ^ salt)) * (0.6 + 0.4 * near);
        return Some(([x, surface + 0.05, z], strength));
    }
    None
}

/// A hot spring's water at (x, z), if any: the surface there, and how hot its pool reads, 1 at the vent's own pool's
/// height and less down each terrace step. Its pools are a field round the vent out to thirty blocks or so (its great
/// pool, its terraces, pools Ranges tells no vent of), at the vent's height or stepping down from it a dozen blocks;
/// never a river or the sea far under it, nor anything further off.
fn hot_water(env: &Env, terrain: &dyn Terrain, x: f64, z: f64) -> Option<(f64, f32)> {
    let reach = f64::from((0.5 * env.vent_size.min(24.0) + 6.0).max(30.0));
    if (x - env.vent[0]).hypot(z - env.vent[2]) > reach {
        return None;
    }
    let col = terrain.column(x.floor() as i32, z.floor() as i32).filter(|c| c.water)?;
    let surface = f64::from(col.ground_top) + 1.0 + ON_WATER;
    let down = (env.vent[1] - surface) as f32;
    if !(-1.5..12.0).contains(&down) {
        return None;
    }
    Some((surface, if down < 1.0 { 1.0 } else { 1.0 / (1.0 + (down - 0.5) / 2.0) }))
}

/// Whether the kind lies on the water and fades out when it drifts off it.
/// What the air carries when the wind in plants is on: how much of the air's speed it takes, how fast it catches up
/// with it (a second's fraction), and how much of a gust's lift. None for what moves its own way.
fn carried(kind: Kind) -> Option<(f32, f32, f32)> {
    match kind {
        Kind::Pollen => Some((0.85, 1.5, 1.0)),
        // (dust hangs in still corners: a cave has no wind, an open plain's dust goes with it)
        Kind::Dust => Some((0.35, 1.0, 0.5)),
        Kind::Fluff => Some((0.9, 1.2, 1.2)),
        Kind::Sand => Some((0.75, 3.0, 0.4)),
        Kind::Spindrift => Some((0.85, 3.5, 0.5)),
        _ => None,
    }
}

fn on_water(kind: Kind) -> bool {
    matches!(kind, Kind::Foam | Kind::Eddy | Kind::Rapids | Kind::Swell | Kind::Whitecap)
}

/// A wave's moment at a place on a shore, 0 to 1 (0 as it breaks): the same along a stretch of shore, so a wave
/// comes in along it together, a little apart from the next stretch.
fn wave_phase(time: f32, x: f64, z: f64) -> f32 {
    let stretch = hashed((x / 7.0).floor() as i64, (z / 7.0).floor() as i64, 0x5EA);
    (time / WAVE + 0.15 * stretch).fract()
}

/// How far up the shore a wave has washed at `phase`: it runs up fast, then draws back slowly.
fn wash(phase: f32) -> f32 {
    if phase < 0.3 { (phase / 0.3 * std::f32::consts::FRAC_PI_2).sin() } else { 1.0 - crate::env::smoothstep(0.3, 0.95, phase) }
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
        let air = env.air;
        let top = |x: i32, z: i32| terrain.column(x, z).map(|c| c.ground_top as f32 + 1.0);
        // move and age them
        self.list.retain_mut(|m| {
            m.age += dt;
            // (what is lit as the water is, in a cave lit by the light there: looked at once, where it starts)
            if m.dark < 0.0 {
                m.dark = if lit_as_water(m.kind) { crate::cave::cave(&top, m.pos) } else { 0.0 };
            }
            // (no wind in a cave: what the wind carries hangs there, or drifts its own way)
            if m.sheltered < 0.0 {
                m.sheltered = if lit_as_water(m.kind) { m.dark } else { crate::cave::cave(&top, m.pos) };
            }
            let open = 1.0 - m.sheltered;
            let wind = [wind[0] * open, wind[1] * open];
            let s = m.seed as f32 * (1.0 / 4_294_967_296.0) * 100.0;
            // (with the wind in plants on, what the air carries rides the gusts where it is, as the leaves do)
            let mut ridden = false;
            if let Some(air) = &air
                && let Some(carried) = carried(m.kind)
            {
                let v = air.velocity_at(m.pos[0], m.pos[1], m.pos[2]).map(|v| v * open);
                let (carry, rate, settle) = carried;
                let near_ground = m.kind == Kind::Sand || m.kind == Kind::Spindrift;
                let wander = 0.18 * (1.0 - air.strength);
                let bob = match m.kind {
                    Kind::Pollen => -0.02 + 0.07 * (time * 0.45 + s * 1.7).sin(),
                    Kind::Dust => -0.02 + 0.05 * (time * 0.45 + s * 1.7).sin(),
                    Kind::Fluff => 0.12 * (time * 0.8 + s).sin() - 0.05,
                    Kind::Sand => 0.25 * (time * 3.0 + s).sin() - 0.1,
                    _ => 0.35 * (time * 4.0 + s).sin() - 0.15,
                };
                let lift = if near_ground { v[1].min(0.8) } else { v[1] } * settle;
                let target = [
                    v[0] * carry + wander * (time * 0.7 + s).sin(),
                    bob + lift,
                    v[2] * carry + wander * (time * 0.6 + s * 2.3).cos(),
                ];
                for i in 0..3 {
                    m.vel[i] += (target[i] - m.vel[i]) * (dt * rate).min(1.0);
                }
                ridden = true;
            }
            match m.kind {
                _ if ridden => {}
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
                    // rising off the water in its column, slowing as it cools; curling as it goes (the turbulence
                    // swirls with height and time), and the higher it gets the more the wind takes it
                    let t = m.age / m.life;
                    let h = ((m.pos[1] - m.home[1]) as f32).max(0.0);
                    let strength = m.more[1];
                    let rise = (0.75 + 0.75 * strength) * (1.0 - 0.6 * t);
                    let curl = [
                        0.32 * (h * 1.3 + time * 0.9 + s).sin() + 0.14 * (time * 0.37 + s * 2.0).sin(),
                        0.32 * (h * 1.1 - time * 0.7 + s * 2.0).cos() + 0.14 * (time * 0.29 + s * 3.0).cos(),
                    ];
                    let carried = (0.35 + 0.3 * h.min(7.0)) * gust;
                    let target = [wind[0] * carried + curl[0], rise, wind[1] * carried + curl[1]];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 1.6).min(1.0);
                    }
                }
                Kind::Smoke => {
                    // rising slowly off the crater, slowing as it cools; the higher the more the wind takes it, so
                    // the plume leans downwind and spreads; a slow roll in it
                    let t = m.age / m.life;
                    let h = ((m.pos[1] - m.home[1]) as f32).max(0.0);
                    let rise = 2.2 * (1.0 - 0.6 * t) + 0.3;
                    let carried = (0.6 + 0.22 * h.min(45.0)) * gust;
                    let roll = [0.25 * (h * 0.3 + time * 0.2 + s * 9.0).sin(), 0.25 * (h * 0.27 - time * 0.17 + s * 7.0).cos()];
                    let target = [wind[0] * carried + roll[0], rise, wind[1] * carried + roll[1]];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 0.8).min(1.0);
                    }
                }
                Kind::Ember => {
                    // tossed up off the lava, flickering in the heat's turbulence, slowing as it cools
                    let jig = [0.9 * (time * 7.0 + s * 40.0).sin(), 0.9 * (time * 6.1 + s * 31.0).cos()];
                    let target = [wind[0] * 0.6 + jig[0], 0.6, wind[1] * 0.6 + jig[1]];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 1.2).min(1.0);
                    }
                }
                Kind::Haze => {
                    // drifting slowly over the water on the air, lifting a little as it goes and thinning
                    let h = ((m.pos[1] - m.home[1]) as f32).max(0.0);
                    let rise = 0.12 * (1.0 - smooth(1.2, 2.2, h)) + 0.04;
                    let target = [
                        wind[0] * 0.3 * gust + 0.1 * (time * 0.23 + s * 9.0).sin(),
                        rise,
                        wind[1] * 0.3 * gust + 0.1 * (time * 0.19 + s * 7.0).cos(),
                    ];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 0.8).min(1.0);
                    }
                }
                Kind::Sand => {
                    let target = [wind[0] * 9.0 * gust, 0.25 * (time * 3.0 + s).sin(), wind[1] * 9.0 * gust];
                    for i in 0..3 {
                        m.vel[i] += (target[i] - m.vel[i]) * (dt * 3.0).min(1.0);
                    }
                }
                Kind::Foam | Kind::Rapids => {
                    // carried at the current where it is, turning a little in the eddies, slower in the slack water
                    // by a bank; on still water it slows
                    match current(terrain, m.pos[0], m.pos[2]) {
                        Some([cx, cz, rough]) => {
                            let eddy = (0.12 + 0.3 * rough) * if m.kind == Kind::Rapids { 1.6 } else { 1.0 };
                            let slack = if by_bank(terrain, m.pos[0], m.pos[2], cx, cz) { 0.55 } else { 1.0 };
                            let (cx, cz) = (cx * slack, cz * slack);
                            let target = [cx + eddy * (time * 1.3 + s).sin(), 0.0, cz + eddy * (time * 1.1 + s * 1.7).cos()];
                            for i in [0, 2] {
                                m.vel[i] += (target[i] - m.vel[i]) * (dt * 2.5).min(1.0);
                            }
                        }
                        None => {
                            for i in [0, 2] {
                                m.vel[i] *= 1.0 - (dt * 0.6).min(1.0);
                            }
                        }
                    }
                }
                Kind::Eddy => {
                    // turning where it is, and drifting off downstream slowly
                    m.more[1] += m.more[0] * dt;
                    if let Some([cx, cz, _]) = current(terrain, m.pos[0], m.pos[2]) {
                        for (i, c) in [(0, cx), (2, cz)] {
                            m.vel[i] += (c * 0.3 - m.vel[i]) * (dt * 1.0).min(1.0);
                        }
                    }
                }
                Kind::WhiteWater => {
                    if m.home[1] > m.pos[1] {
                        // (spray: rising, thinning, carried off by the wind)
                        let target = [wind[0] * 1.2, 0.5, wind[1] * 1.2];
                        for i in 0..3 {
                            m.vel[i] += (target[i] - m.vel[i]) * (dt * 1.5).min(1.0);
                        }
                    } else {
                        // (spreading from the plunge, slowing as it goes)
                        m.vel[0] *= 1.0 - (dt * 0.5).min(1.0);
                        m.vel[2] *= 1.0 - (dt * 0.5).min(1.0);
                    }
                }
                Kind::Surf => {
                    // up the shore and back with the waves, from its place on the water
                    let reach = 1.2 + 1.6 * ((m.seed >> 8) & 255) as f32 / 255.0;
                    let w = wash(wave_phase(time, m.home[0], m.home[2])) * reach;
                    m.pos[0] = m.home[0] + f64::from(m.more[0] * w);
                    m.pos[2] = m.home[2] + f64::from(m.more[1] * w);
                    m.vel = [0.0; 3];
                }
                Kind::Swell => {
                    let speed = 1.4 + 0.8 * env.wind_speed;
                    m.vel = [m.more[0] * speed, 0.0, m.more[1] * speed];
                }
                Kind::Whitecap => {
                    m.vel = [wind[0] * 0.6, 0.0, wind[1] * 0.6];
                }
            }
            // (what keeps to the water fades out when it drifts onto land or off what is known)
            if on_water(m.kind) || m.kind == Kind::WhiteWater && m.home[1] <= m.pos[1] {
                let at = terrain.column(m.pos[0].floor() as i32, m.pos[2].floor() as i32);
                if !at.is_some_and(|c| c.water) {
                    m.age = m.age.max(m.life - 0.3);
                }
            }
            for i in 0..3 {
                m.pos[i] += f64::from(m.vel[i] * dt);
            }
            let d = [(m.pos[0] - eye[0]) as f32, (m.pos[1] - eye[1]) as f32, (m.pos[2] - eye[2]) as f32];
            let keep = if m.kind == Kind::Smoke { SMOKE_RADIUS + 16.0 } else { RADIUS + 4.0 };
            m.age < m.life && d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < keep * keep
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
            // (sand, glints and the water's foam come and go fast; the rest take their time)
            let rate = match kind {
                Kind::Sand | Kind::Glint => want * 1.5,
                Kind::Foam | Kind::Rapids | Kind::Surf | Kind::Whitecap | Kind::Steam | Kind::Haze => want * 0.6,
                // (a volcano's smoke comes off it steadily, about as fast as its puffs die, so the plume has puffs of
                // every age, from the crater up, not a cloud of them all born at once; its embers come and go fast)
                Kind::Smoke => want / 32.0,
                Kind::Ember => want * 1.5,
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
        let new = |kind, pos: [f64; 3], vel, home, life, size, seed, more| Mote { kind, pos, vel, home, age: 0.0, life, size, seed, more, dark: -1.0, sheltered: -1.0 };
        if kind == Kind::Dust {
            // anywhere in the still air round the camera
            let y = eye[1] + f64::from(rng.range(-3.0, 4.0));
            let (life, size, seed) = (rng.range(8.0, 16.0), rng.range(0.025, 0.045), rng.next());
            self.list.push(new(kind, [x, y, z], [0.0; 3], [x, y, z], life, size, seed, [0.0; 2]));
            return true;
        }
        if kind == Kind::WhiteWater {
            // round the foot of the fall nearest (env.fall_at), on its pool
            let r = 0.5 * env.fall_width.min(16.0) + 1.5;
            let (a, d) = (rng.unit() * std::f32::consts::TAU, r * rng.unit().sqrt());
            let (x, z) = (env.fall_at[0] + f64::from(a.cos() * d), env.fall_at[2] + f64::from(a.sin() * d));
            let Some(col) = terrain.column(x.floor() as i32, z.floor() as i32).filter(|c| c.water) else {
                return false;
            };
            let surface = f64::from(col.ground_top) + 1.0 + ON_WATER;
            let off = [(x - eye[0]) as f32, (surface - eye[1]) as f32, (z - eye[2]) as f32];
            if off[0] * off[0] + off[1] * off[1] + off[2] * off[2] > RADIUS * RADIUS {
                return false;
            }
            let seed = rng.next();
            // (spray and mist the more of it the harder the fall: rising from the plunge, higher and in bigger soft
            // clouds off a tall one)
            let spray = rng.unit() < 0.4 + 0.3 * env.white.min(1.0);
            let push = rng.range(0.8, 2.2) * (0.5 + env.white);
            let (vel, y, life, size) = if spray {
                let up = 0.8 + 2.4 * env.white.min(1.0);
                ([a.cos() * 0.3, 0.6, a.sin() * 0.3], surface + f64::from(rng.range(0.1, up)), rng.range(2.5, 5.0), rng.range(1.2, 2.0 + 1.8 * env.white.min(1.0)))
            } else {
                ([a.cos() * push, 0.0, a.sin() * push], surface, rng.range(1.5, 4.0), rng.range(0.35, 0.8))
            };
            // (spray's home is far over it, a fleck's under it: so each keeps its own way of moving)
            let home = [x, if spray { 1.0e9 } else { y - 1.0 }, z];
            self.list.push(new(kind, [x, y, z], vel, home, life, size, seed, [0.0; 2]));
            return true;
        }
        if kind == Kind::Smoke {
            // off the crater's lava, over its middle, a little above it; the puffs as big as the crater is wide, so a
            // great crater's plume is a broad column, not a string of puffs
            let spread = 0.25 * env.volcano_size.clamp(2.0, 60.0);
            let scale = (env.volcano_size / 9.0).sqrt().clamp(1.0, 2.6);
            let (a, d) = (rng.unit() * std::f32::consts::TAU, spread * rng.unit().sqrt());
            let foot = [env.volcano[0] + f64::from(a.cos() * d), env.volcano[1], env.volcano[2] + f64::from(a.sin() * d)];
            let pos = [foot[0], foot[1] + f64::from(rng.range(0.3, 2.0)), foot[2]];
            let off = [(pos[0] - eye[0]) as f32, (pos[1] - eye[1]) as f32, (pos[2] - eye[2]) as f32];
            if off[0] * off[0] + off[1] * off[1] + off[2] * off[2] > SMOKE_RADIUS * SMOKE_RADIUS {
                return false;
            }
            let (life, size, seed) = (rng.range(30.0, 46.0), rng.range(2.5, 4.0) * scale, rng.next());
            let (spin, shade) = (rng.range(-0.08, 0.08), rng.unit());
            self.list.push(new(kind, pos, [0.0, 1.0, 0.0], foot, life, size, seed, [spin, shade]));
            return true;
        }
        if kind == Kind::Ember {
            // from a column of the crater's lava (none off its rim), near enough to be seen
            let spread = 0.5 * env.volcano_size.clamp(2.0, 30.0) + 0.5;
            for _ in 0..4 {
                let (a, d) = (rng.unit() * std::f32::consts::TAU, spread * rng.unit().sqrt());
                let (x, z) = (env.volcano[0] + f64::from(a.cos() * d), env.volcano[2] + f64::from(a.sin() * d));
                let Some(col) = terrain.column(x.floor() as i32, z.floor() as i32) else { continue };
                if col.ground != class::LAVA || (f64::from(col.ground_top) + 0.9 - env.volcano[1]).abs() > 2.5 {
                    continue;
                }
                let pos = [x, f64::from(col.ground_top) + 1.0, z];
                let off = [(pos[0] - eye[0]) as f32, (pos[1] - eye[1]) as f32, (pos[2] - eye[2]) as f32];
                if off[0] * off[0] + off[1] * off[1] + off[2] * off[2] > RADIUS * RADIUS {
                    return false;
                }
                let (life, size, seed) = (rng.range(1.0, 2.4), rng.range(0.06, 0.1), rng.next());
                let vel = [rng.range(-0.4, 0.4), rng.range(1.4, 2.6), rng.range(-0.4, 0.4)];
                self.list.push(new(kind, pos, vel, pos, life, size, seed, [0.0, 0.0]));
                return true;
            }
            return false;
        }
        if kind == Kind::Haze {
            // a sheet of haze low over any of the spring's pools, wherever on their water (it covers them): a few
            // places tried round the vent; thickest on the vent's own pool, lighter on each terrace down
            for _ in 0..6 {
                let reach = (0.5 * env.vent_size.min(24.0) + 6.0).max(30.0);
                let (a, d) = (rng.unit() * std::f32::consts::TAU, reach * rng.unit().sqrt());
                let (x, z) = (env.vent[0] + f64::from(a.cos() * d), env.vent[2] + f64::from(a.sin() * d));
                let Some((surface, hot)) = hot_water(env, terrain, x, z) else { continue };
                // (a block in from the pool's rim, so the sheet lies over its water and not over the stone round it)
                let inside = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
                    .iter()
                    .all(|(dx, dz)| hot_water(env, terrain, x + dx, z + dz).is_some_and(|(y, _)| (y - surface).abs() < 0.5));
                if !inside {
                    continue;
                }
                // (and the further from the vent the lighter: its own pool the thickest)
                let hot = hot * (0.45 + 0.55 / (1.0 + (d / (0.5 * env.vent_size.min(24.0) + 3.0)).powi(2) * 0.25));
                if rng.unit() > 0.25 + 0.75 * hot {
                    return false;
                }
                let pos = [x, surface + f64::from(rng.range(0.3, 0.9)), z];
                let off = [(pos[0] - eye[0]) as f32, (pos[1] - eye[1]) as f32, (pos[2] - eye[2]) as f32];
                if off[0] * off[0] + off[1] * off[1] + off[2] * off[2] > RADIUS * RADIUS {
                    return false;
                }
                let life = rng.range(7.0, 12.0);
                let (size, seed) = (rng.range(1.8, 2.8), rng.next());
                let spin = rng.range(-0.12, 0.12);
                self.list.push(new(kind, pos, [0.0, 0.0, 0.0], [x, surface, z], life, size, seed, [spin, hot]));
                return true;
            }
            return false;
        }
        let off_grate = kind == Kind::Steam && grate_steam(env) > 0.0 && {
            let pool = env.steam() * env.steam_density() * (env.vent_size > 0.0 && env.vent_column) as u8 as f32;
            rng.unit() * (pool + grate_steam(env)) < grate_steam(env)
        };
        if off_grate {
            // a wisp breathing up through one of the nearest grates (its open top), rising and curling as a spring's
            // steam does; a bursting vent's the more often, jetting up hard and high, bigger
            let n = usize::from(env.grate_count);
            let bursts: Vec<f32> = env.grates[..n].iter().map(|g| crate::env::vent_burst(*g, env.clock)).collect();
            let total: f32 = bursts.iter().map(|b| 0.3 + 2.5 * b).sum();
            let mut pick = rng.unit() * total;
            let mut k = 0;
            while k + 1 < n && pick > 0.3 + 2.5 * bursts[k] {
                pick -= 0.3 + 2.5 * bursts[k];
                k += 1;
            }
            let (g, burst) = (env.grates[k], bursts[k]);
            let foot = [g[0] + 0.5, g[1] + 1.0, g[2] + 0.5];
            let (j, jd) = (rng.unit() * std::f32::consts::TAU, rng.range(0.0, 0.4));
            let pos = [foot[0] + f64::from(j.cos() * jd), foot[1] + f64::from(rng.range(0.0, 0.2)), foot[2] + f64::from(j.sin() * jd)];
            let off = [(pos[0] - eye[0]) as f32, (pos[1] - eye[1]) as f32, (pos[2] - eye[2]) as f32];
            if off[0] * off[0] + off[1] * off[1] + off[2] * off[2] > RADIUS * RADIUS {
                return false;
            }
            // (a taller, denser plume than a breath: some five blocks high, and a burst's twice that)
            let strength = rng.range(0.6, 0.95) + 0.75 * burst;
            let life = rng.range(3.5, 6.0) * (1.0 + 0.35 * burst);
            let (size, seed) = (rng.range(0.6, 0.95) * (1.0 + 0.6 * burst), rng.next());
            let spin = rng.range(-0.35, 0.35);
            self.list.push(new(kind, pos, [0.0, 1.0 + 2.6 * burst, 0.0], foot, life, size, seed, [spin, strength]));
            return true;
        }
        if kind == Kind::Steam {
            // rising from one of the vent's own pool's columns of water (the same few every time, each as strong as
            // it is: its column of steam), found on the water in the pool's middle round Ranges' point; never off
            // the rock, so none where no such water is found (the other pools lie under the haze alone)
            let Some((foot, strength)) = steam_column(env, terrain, rng.next() % 20) else {
                return false;
            };
            if rng.unit() > strength {
                return false;
            }
            let (j, jd) = (rng.unit() * std::f32::consts::TAU, rng.range(0.0, 0.45 + 0.25 * strength));
            let pos = [foot[0] + f64::from(j.cos() * jd), foot[1] + f64::from(rng.range(0.0, 0.3)), foot[2] + f64::from(j.sin() * jd)];
            let off = [(pos[0] - eye[0]) as f32, (pos[1] - eye[1]) as f32, (pos[2] - eye[2]) as f32];
            if off[0] * off[0] + off[1] * off[1] + off[2] * off[2] > RADIUS * RADIUS {
                return false;
            }
            let dense = env.steam_density();
            let life = rng.range(4.0, 7.5) * (0.7 + 0.6 * dense);
            let (size, seed) = (rng.range(0.8, 1.4) * (0.7 + 0.5 * strength), rng.next());
            let spin = rng.range(-0.35, 0.35);
            self.list.push(new(kind, pos, [0.0, 0.6, 0.0], foot, life, size, seed, [spin, strength]));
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
            // (on the water's surface; the rest is worked out below)
            Kind::Foam | Kind::Surf | Kind::Eddy | Kind::Rapids | Kind::Swell | Kind::Whitecap if col.water => (top + ON_WATER, 0.0, 0.0),
            _ => return false,
        };
        // (not far above or below the camera: a cliff's top or a valley's floor is out of sight)
        if (y - eye[1]).abs() > 16.0 {
            return false;
        }
        let seed = rng.next();
        let water = |dx: f64, dz: f64| terrain.column((x + dx).floor() as i32, (z + dz).floor() as i32).is_some_and(|c| c.water);
        match kind {
            Kind::Foam => {
                // on a stream's water, the more the rougher it runs
                // (gathering in the slack water along the banks; out in the stream only where it runs rough)
                let Some([cx, cz, rough]) = current(terrain, x, z) else { return false };
                let speed = cx.hypot(cz).max(1e-3);
                let (ux, uz) = (f64::from(cx / speed), f64::from(cz / speed));
                let behind = !water(-ux * 1.5, -uz * 1.5) || !water(-ux * 3.0, -uz * 3.0);
                let keep = if behind || by_bank(terrain, x, z, cx, cz) { 0.9 } else { 0.3 + 0.7 * rough };
                if rng.unit() > keep {
                    return false;
                }
                let (life, size) = (rng.range(4.0, 9.0), rng.range(0.6, 1.0) * (1.0 + 0.4 * rough));
                self.list.push(new(kind, [x, y, z], [cx, 0.0, cz], [x, y, z], life, size, seed, [0.0; 2]));
                true
            }
            Kind::Rapids => {
                // churned white water where it runs rough
                // (the roughness is the surface's fall downstream and the current's speed: white water only on a
                // steep or fast stretch, the more the steeper and faster)
                let Some([cx, cz, rough]) = current(terrain, x, z) else { return false };
                if rough < 0.55 || rng.unit() > (rough - 0.5) * 2.0 {
                    return false;
                }
                let (life, size) = (rng.range(0.8, 2.0), rng.range(0.25, 0.55) * (0.7 + 0.6 * rough));
                self.list.push(new(kind, [x, y, z], [cx, 0.0, cz], [x, y, z], life, size, seed, [0.0; 2]));
                true
            }
            Kind::Eddy => {
                // where the current breaks: behind something standing in it (no water just upstream), beside a bank
                // on fast water, or where it turns (a bend, two streams meeting)
                let Some([cx, cz, rough]) = current(terrain, x, z) else { return false };
                let speed = cx.hypot(cz);
                if speed < 0.35 {
                    return false;
                }
                let (ux, uz) = (f64::from(cx / speed), f64::from(cz / speed));
                // (just behind it: a short wake, not a blanket)
                let wake = !water(-ux * 1.2, -uz * 1.2) || !water(-ux * 2.0, -uz * 2.0);
                let shear = rough > 0.5 && (!water(-uz * 1.3, ux * 1.3) || !water(uz * 1.3, -ux * 1.3));
                let turn = current(terrain, x + ux * 3.0, z + uz * 3.0).is_some_and(|[a, b, _]| {
                    let s = a.hypot(b).max(1e-3);
                    (a * cx + b * cz) / (s * speed) < 0.9
                });
                if !(wake || turn || shear) || rng.unit() > 0.6 + 0.4 * rough {
                    return false;
                }
                let sense = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
                let (life, size) = (rng.range(2.5, 5.0), rng.range(0.6, 1.1) * (0.8 + 0.4 * speed.min(2.0)));
                let more = [sense * (1.3 + 1.6 * rough), rng.unit() * std::f32::consts::TAU];
                self.list.push(new(kind, [x, y, z], [cx * 0.3, 0.0, cz * 0.3], [x, y, z], life, size, seed, more));
                true
            }
            Kind::Surf => {
                // where the water meets the shore: the land the nearest of eight ways, up to three blocks off
                let (bx, bz) = (x.floor() as i32, z.floor() as i32);
                let mut shore = None;
                'look: for r in 1..=3 {
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                        if terrain.column(bx + dx * r, bz + dz * r).is_some_and(|c| !c.water && c.ground_top >= col.ground_top) {
                            shore = Some((dx, dz, r));
                            break 'look;
                        }
                    }
                }
                let Some((dx, dz, _)) = shore else { return false };
                let len = ((dx * dx + dz * dz) as f32).sqrt();
                let inland = [dx as f32 / len, dz as f32 / len];
                // (a little further out than where it was found, so its wash ends on the beach)
                let back = f64::from(rng.range(0.0, 1.5));
                let (hx, hz) = (x - f64::from(inland[0]) * back * 0.5, z - f64::from(inland[1]) * back * 0.5);
                let (life, size) = (rng.range(2.0, 4.0) * WAVE, rng.range(0.55, 1.0));
                self.list.push(new(kind, [hx, y, hz], [0.0; 3], [hx, y, hz], life, size, seed, inland));
                true
            }
            Kind::Swell | Kind::Whitecap => {
                // the open sea: still water (no current), no shore within a few blocks
                if current(terrain, x, z).is_some() || !(water(3.0, 0.0) && water(-3.0, 0.0) && water(0.0, 3.0) && water(0.0, -3.0)) {
                    return false;
                }
                if kind == Kind::Swell {
                    let way = env.sea_way;
                    let len = way[0].hypot(way[1]);
                    // (rolling in from the sea: against the way to it; with no sea known, with the wind)
                    let roll = if len > 0.1 { [-way[0] / len, -way[1] / len] } else { env.wind };
                    let (life, size) = (rng.range(6.0, 11.0), rng.range(1.1, 1.8));
                    self.list.push(new(kind, [x, y, z], [0.0; 3], [x, y, z], life, size, seed, roll));
                } else {
                    let (life, size) = (rng.range(1.4, 3.0), rng.range(0.5, 1.2) * (0.7 + 0.6 * env.wind_speed));
                    self.list.push(new(kind, [x, y, z], [0.0; 3], [x, y, z], life, size, seed, [0.0; 2]));
                }
                true
            }
            _ => {
                let mote = new(kind, [x, y, z], [0.0; 3], [x, y, z], life, size, seed, [0.0; 2]);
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
        }
    }

    /// The motes as sprites, into `out` (cleared first). `eye` is the camera.
    pub fn draw(&self, eye: [f64; 3], env: &Env, out: &mut Vec<Drawn>) {
        out.clear();
        let time = self.time;
        let dense = env.steam_density();
        // (each mote's drawn, lit as the water is, in a cave if it is: `in_cave`)
        let (mut from, mut dark) = (0, 0.0);
        for m in &self.list {
            in_cave(&mut out[from..], dark);
            (from, dark) = (out.len(), m.dark);
            let s = m.seed as f32 * (1.0 / 4_294_967_296.0);
            let d = [(m.pos[0] - eye[0]) as f32, (m.pos[1] - eye[1]) as f32, (m.pos[2] - eye[2]) as f32];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let far = match m.kind {
                Kind::Smoke => 1.0 - ((dist - SMOKE_FADE) / (SMOKE_RADIUS - SMOKE_FADE)).clamp(0.0, 1.0),
                _ => 1.0 - ((dist - FADE_FROM) / (RADIUS - FADE_FROM)).clamp(0.0, 1.0),
            };
            let t = m.age / m.life;
            // in over the first tenth of its life, out over the last quarter
            // (and gone before it reaches the camera: a speck at your eye would fill the view; a puff of smoke, wide
            // as it is, sooner)
            let near = if m.kind == Kind::Smoke { crate::env::smoothstep(2.0, 9.0, dist) } else { crate::env::smoothstep(0.35, 1.4, dist) };
            // (a volcano's smoke, long-lived as it is, shows within a second, so its plume rises out of the crater)
            let fade_in = if m.kind == Kind::Smoke { (m.age / 0.8).min(1.0) } else { (t / 0.1).min(1.0) };
            let envelope = fade_in * ((1.0 - t) / 0.25).min(1.0) * far * near;
            if envelope <= 0.003 {
                continue;
            }
            let plain = |color: [f32; 3], alpha: f32, sprite: f32| Drawn {
                pos: m.pos,
                size: m.size,
                sprite,
                color: [color[0], color[1], color[2], alpha * envelope],
                glow: light::SCENE,
                spin: 0.0,
                flat: 0.0,
            };
            const WHITE: [f32; 3] = [0.97, 0.98, 0.98];
            let foam = |alpha: f32, sprite: f32, spin: f32, flat: f32| Drawn { glow: light::FOAM, spin, flat, ..plain(WHITE, alpha, sprite) };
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
                        out.push(Drawn { pos: m.pos, size: m.size * 6.0, sprite: sprite::SOFT, color: [color[0], color[1], color[2], 0.3 * lit], glow: light::OWN, spin: 0.0, flat: 0.0 });
                        out.push(Drawn { pos: m.pos, size: m.size, sprite: sprite::SOLID, color: [0.93, 1.0, 0.6, lit], glow: light::OWN, spin: 0.0, flat: 0.0 });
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
                    // a wisp that spreads as it rises and thins out, turning slowly; quick to show at the water,
                    // the thicker the colder and stiller the air
                    let strength = m.more[1];
                    let born = (m.age / 0.6).min(1.0);
                    let alpha = 0.8 * (0.45 + 0.55 * dense) * (0.55 + 0.45 * strength) * (1.0 - t).powf(1.3) * born / envelope.max(1e-3) * far;
                    out.push(Drawn {
                        size: m.size * (1.0 + 2.8 * t.sqrt()),
                        spin: s * 6.0 + m.more[0] * m.age,
                        glow: light::VAPOUR,
                        ..plain([1.0, 1.0, 1.0], alpha.min(0.5), sprite::PLUME)
                    });
                }
                Kind::Smoke => {
                    // a dark grey puff, spreading as it rises and thinning out: thin enough that the plume is a plume,
                    // not a wall, however many lie behind each other
                    let grey = 0.42 + 0.14 * m.more[1];
                    // (as strong for most of its life, so the plume reads all the way up, not only at its foot)
                    let alpha = 0.13 * (1.0 - smooth(0.55, 1.0, t)) * if env.volcano_active { 1.0 } else { 0.6 };
                    out.push(Drawn {
                        size: m.size * (1.0 + 4.0 * t.sqrt()),
                        spin: s * 6.0 + m.more[0] * m.age,
                        glow: light::VAPOUR,
                        ..plain([grey, grey * 0.97, grey * 0.94], alpha, sprite::PLUME)
                    });
                }
                Kind::Ember => {
                    // a glowing speck, flickering, cooling from yellow-orange to dull red as it rises, with a faint
                    // glow round it
                    let flicker = 0.7 + 0.3 * (time * 23.0 + s * 50.0).sin();
                    let hot = (1.0 - t).max(0.0);
                    let color = [1.0, 0.3 + 0.4 * hot, 0.08 + 0.12 * hot];
                    let a = flicker * hot.sqrt() * envelope;
                    out.push(Drawn { pos: m.pos, size: m.size * 5.0, sprite: sprite::SOFT, color: [color[0], color[1], color[2], 0.3 * a], glow: light::OWN, spin: 0.0, flat: 0.0 });
                    out.push(Drawn { pos: m.pos, size: m.size, sprite: sprite::SOLID, color: [color[0], color[1], color[2], a], glow: light::OWN, spin: 0.0, flat: 0.0 });
                }
                Kind::Haze => {
                    // a broad soft sheet hugging the water, spreading and thinning as it lifts; the thicker the colder
                    // and stiller the air, and on the hotter pools
                    let hot = m.more[1];
                    let h = ((m.pos[1] - m.home[1]) as f32).max(0.0);
                    let thin = 1.0 - smooth(0.6, 2.4, h);
                    let alpha = 0.3 * (0.5 + 0.5 * dense) * (0.3 + 0.7 * hot) * thin;
                    out.push(Drawn {
                        size: m.size * (1.0 + 0.3 * t),
                        spin: s * 6.0 + m.more[0] * m.age,
                        glow: light::VAPOUR,
                        ..plain([1.0, 1.0, 1.0], alpha, sprite::MIST)
                    });
                }
                Kind::Glint => {
                    let flash = (t * std::f32::consts::PI).sin();
                    out.push(Drawn { pos: m.pos, size: m.size, sprite: sprite::SPARKLE, color: [1.0, 1.0, 1.0, flash * far], glow: light::OWN, spin: s * 1.5, flat: 0.0 });
                }
                Kind::Foam => {
                    // a small soft fleck, a short line of bubbles, or a faint thin streak drawn out the way it drifts
                    // (the longer the faster): each its own size and strength, so none line up as scratches
                    let speed = m.vel[0].hypot(m.vel[2]);
                    let heading = m.vel[2].atan2(m.vel[0]);
                    let (a, b) = (((m.seed >> 8) & 255) as f32 / 255.0, ((m.seed >> 16) & 255) as f32 / 255.0);
                    let strength = 0.4 + 0.4 * a;
                    match m.seed % 5 {
                        0 | 1 => out.push(Drawn {
                            size: m.size * (0.3 + 0.25 * b),
                            ..foam(strength + 0.15, sprite::FOAM, heading + s * 3.0, 1.0 + 0.6 * b)
                        }),
                        2 => {
                            let (c, d) = (heading.cos(), heading.sin());
                            for k in 0..3 {
                                let step = m.size * (0.22 + 0.1 * b) * (k as f32 - 1.0);
                                let pos = [m.pos[0] + f64::from(c * step), m.pos[1], m.pos[2] + f64::from(d * step)];
                                let size = m.size * (0.1 + 0.06 * ((k + 1) as f32 * 7.3 * a).fract());
                                out.push(Drawn { pos, size, ..foam(strength, sprite::FOAM, s * 5.0 + k as f32, 1.0) });
                            }
                        }
                        _ => {
                            let long = (2.5 + 4.0 * b) * (0.7 + 0.5 * speed.min(2.0));
                            out.push(Drawn { size: m.size * (0.14 + 0.1 * a), ..foam(strength, sprite::STREAK, heading + (b - 0.5) * 0.25, long) });
                        }
                    }
                }
                Kind::Rapids => {
                    let heading = m.vel[2].atan2(m.vel[0]);
                    let a = ((m.seed >> 8) & 255) as f32 / 255.0;
                    out.push(Drawn { size: m.size * (1.0 + 0.4 * t), ..foam(0.5 + 0.3 * s, sprite::FOAM, heading + (a - 0.5) * 0.5, 1.8 + 1.6 * a) });
                    if m.seed % 2 == 0 {
                        out.push(Drawn { size: m.size * 0.3, ..foam(0.55, sprite::STREAK, heading, 5.0 + 4.0 * a) });
                    }
                }
                Kind::Eddy => {
                    // the swirl itself, and three flecks riding round it so its turning shows
                    let turn = m.more[1];
                    out.push(foam(0.45, sprite::SWIRL, turn, 1.0));
                    for k in 0..3 {
                        let a = turn + k as f32 * 2.094 + s;
                        let r = m.size * (0.22 + 0.08 * k as f32);
                        let pos = [m.pos[0] + f64::from(a.cos() * r), m.pos[1], m.pos[2] + f64::from(a.sin() * r)];
                        out.push(Drawn { pos, size: m.size * 0.14, ..foam(0.6, sprite::STREAK, a + std::f32::consts::FRAC_PI_2 * m.more[0].signum(), 2.6) });
                    }
                }
                Kind::WhiteWater if m.home[1] > m.pos[1] => {
                    // (spray and mist: soft, see-through, swelling as it rises and thins)
                    out.push(Drawn { size: m.size * (1.0 + 1.3 * t), spin: s * 6.0, glow: light::VAPOUR, ..plain([1.0, 1.0, 1.0], 0.3 * (1.0 - 0.7 * t), sprite::PLUME) });
                }
                Kind::WhiteWater => {
                    // (white water driven out from the plunge: broken streaks along the way it goes, not round flecks)
                    let spin = m.vel[2].atan2(m.vel[0]);
                    out.push(Drawn { size: m.size * 0.55, ..foam(0.7, sprite::STREAK, spin, 3.2) });
                }
                Kind::Surf => {
                    // a line along the shore: bright as the wave breaks on it, spreading and thinning to lace as it
                    // washes up, and fading as it draws back
                    let phase = wave_phase(time, m.home[0], m.home[2]);
                    let breaking = crate::env::smoothstep(0.0, 0.06, phase) * (1.0 - crate::env::smoothstep(0.2, 0.85, phase));
                    let along = m.more[1].atan2(m.more[0]) + std::f32::consts::FRAC_PI_2;
                    let alpha = (0.15 + 0.85 * breaking) * envelope;
                    if alpha < 0.02 {
                        continue;
                    }
                    let mut d = foam(1.0, if m.seed % 4 == 0 { sprite::FOAM } else { sprite::STREAK }, along, if m.seed % 4 == 0 { 1.6 } else { 4.5 });
                    // (the lace left as it draws back: broken up, the line no longer whole)
                    if phase > 0.4 && m.seed % 3 == 1 {
                        d.sprite = sprite::FOAM;
                        d.flat = 1.6;
                    }
                    d.color[3] = alpha;
                    d.size = m.size * (1.0 + 0.6 * phase);
                    out.push(d);
                }
                Kind::Swell => {
                    // a long faint crest across the way it rolls, a little lighter than the water
                    let across = m.more[1].atan2(m.more[0]) + std::f32::consts::FRAC_PI_2;
                    let rise = (t * std::f32::consts::PI).sin();
                    out.push(Drawn { spin: across, flat: 9.0, ..plain([0.9, 0.95, 1.0], 0.22 * rise, sprite::STREAK) });
                }
                Kind::Whitecap => {
                    // it breaks white and fades to lace
                    let bell = (t * std::f32::consts::PI).sin().powf(0.6);
                    out.push(Drawn { size: m.size * (0.8 + 0.6 * t), ..foam(0.9 * bell, sprite::FOAM, s * 6.0, 1.4) });
                }
            }
        }
        in_cave(&mut out[from..], dark);
    }
}

/// Whether a kind is lit as the water is (foam, spray, mist, steam): in a cave by the light there, not the sky's.
fn lit_as_water(kind: Kind) -> bool {
    use Kind::*;
    matches!(kind, Mist | Spindrift | Steam | Foam | WhiteWater | Surf | Eddy | Rapids | Swell | Whitecap | Haze)
}

/// A mote's drawn, `dark` in a cave (`cave::cave`): what of it is lit by the sky's light (as foam, as vapour) told
/// so, by the fraction of its light (`light`), up to 0.4 of one, which motes.wgsl reads back.
fn in_cave(drawn: &mut [Drawn], dark: f32) {
    if dark <= 0.0 {
        return;
    }
    for d in drawn.iter_mut().filter(|d| d.glow == light::FOAM || d.glow == light::VAPOUR) {
        d.glow += 0.4 * dark.min(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the waves drawn, the foam on the water and the surf are theirs: none of those motes; the spray off a fall
    /// is still the motes'. With them off, the motes' light foam is back.
    #[test]
    fn the_waves_take_the_foam_on_the_water() {
        let wet = Env { foam: 1.0, white: 1.0, fall_width: 6.0, breakers: 1.0, sea: 1.0, wind_speed: 1.0, ..Env::default() };
        let waves = Env { waves: true, ..wet };
        for kind in [Kind::Foam, Kind::Eddy, Kind::Rapids, Kind::Surf, Kind::Swell, Kind::Whitecap] {
            assert!(activity(kind, &wet) > 0.0, "{kind:?}");
            assert_eq!(activity(kind, &waves), 0.0, "{kind:?}");
        }
        assert!(activity(Kind::WhiteWater, &waves) > 0.0);
    }
    use crate::habitat::{Ground, habitat};

    struct Lawn(u8, bool);
    impl Terrain for Lawn {
        fn column(&self, _x: i32, _z: i32) -> Option<Column> {
            Some(Column { ground_top: 63, ground: self.0, water: self.1, flowing: false })
        }
    }

    /// James (the caves' playtest): the wind's motes blowing in a cave. Dust hanging in the air round the camera in
    /// a strong wind: out on the land it goes with the wind; in a cave (the land's top 30 blocks over it) it hangs
    /// there, drifting only its own way; and nothing that lives on the land's top is there at all.
    #[test]
    fn in_a_cave_the_wind_carries_nothing() {
        let windy = Env { habitat: crate::habitat::habitat("minecraft:desert"), arid: 1.0, sun: 1.0, wind: [1.0, 0.0], wind_speed: 0.9, gust: 0.8, ..Env::default() };
        let drift = |env: &Env, terrain: &dyn Terrain| {
            let (motes, _) = run(env, terrain, 6.0);
            let dust: Vec<f64> = motes.list.iter().filter(|m| m.kind == Kind::Dust).map(|m| m.pos[0] - m.home[0]).collect();
            assert!(dust.len() > 5, "dust in the air: {}", dust.len());
            // (downwind, east: a wander either way averages out)
            dust.iter().sum::<f64>() / dust.len() as f64
        };
        let open = drift(&windy, &Lawn(class::SOLID, false));
        // (the camera at 65.6, the land's top at 96 all round: a cave)
        struct Roof;
        impl Terrain for Roof {
            fn column(&self, _x: i32, _z: i32) -> Option<Column> {
                Some(Column { ground_top: 95, ground: class::SOLID, water: false, flowing: false })
            }
        }
        let cave = Env { under: 1.0, enclosed: 1.0, ..windy };
        let still = drift(&cave, &Roof);
        assert!(open > 0.5 && still.abs() < 0.15 * open, "dust carried {open:.2} blocks downwind in the open, {still:.2} in a cave");
        assert_eq!(activity(Kind::Sand, &cave), 0.0);
        assert_eq!(activity(Kind::Pollen, &Env { under: 1.0, ..Env { habitat: crate::habitat::habitat("minecraft:plains"), sun: 1.0, ..Env::default() } }), 0.0);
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
    /// A stream running east at `speed` along z 0 to 8 (as rough as `rough`, and `west` west of x 0), banked by
    /// land either side.
    struct River {
        speed: f32,
        rough: f32,
        west: f32,
    }
    impl Terrain for River {
        fn column(&self, _x: i32, z: i32) -> Option<Column> {
            Some(Column { ground_top: 63, ground: class::GROUND, water: (0..8).contains(&z), flowing: false })
        }
        fn flow(&self, x: f64, z: f64) -> Option<[f32; 3]> {
            (0.0..8.0).contains(&z).then_some([self.speed, 0.0, if x < 0.0 { self.west } else { self.rough }])
        }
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

    /// A copper cave's steam vents (`Env::grates`, the blocks' grates over magma): thin wisps breathing up off each
    /// grate's top, deep under the land (none of the land's top's motes there), drawn with the game's own sprites (no
    /// shaders); none where no grate is.
    #[test]
    fn steam_breathes_up_off_a_copper_caves_vents() {
        let cave = Env {
            habitat: habitat("ranges:copper_caves"),
            under: 1.0,
            enclosed: 1.0,
            grates: [[3.0, 63.0, 2.0], [-4.0, 63.0, 5.0], [0.0; 3], [0.0; 3]],
            grate_count: 2,
            ..Env::default()
        };
        let (motes, drawn) = run(&cave, &Lawn(class::SOLID, false), 8.0);
        let steam: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::Steam).collect();
        assert!(steam.len() > 6, "{} wisps", steam.len());
        // (each off one of the grates: from its top up, within a few blocks of it across)
        for m in &steam {
            let near = cave.grates[..2].iter().any(|g| (m.pos[0] - g[0] - 0.5).hypot(m.pos[2] - g[2] - 0.5) < 6.0);
            assert!(near && m.pos[1] >= 64.0 && m.pos[1] < 80.0, "a wisp at {:?}", m.pos);
        }
        assert!(steam.iter().any(|m| m.pos[1] > 65.5), "risen");
        assert!(drawn.iter().any(|d| d.sprite == sprite::PLUME) && drawn.iter().all(|d| d.color.iter().all(|c| (0.0..=1.0).contains(c))));
        let tops = [Kind::Pollen, Kind::Fluff, Kind::Firefly, Kind::Butterfly, Kind::Gnat, Kind::Mist, Kind::Glint, Kind::Sand, Kind::Spindrift];
        assert_eq!(motes.list.iter().filter(|m| tops.contains(&m.kind)).count(), 0, "nothing of the land's top, deep in a cave");
        let (motes, _) = run(&Env { grate_count: 0, ..cave }, &Lawn(class::SOLID, false), 6.0);
        assert_eq!(count(&motes, Kind::Steam), 0, "no grate, no steam");
    }

    /// James (1.0): "steam vents could be more dramatic". Two vents, a minute of their beats: steady plumes some
    /// blocks high between bursts; on a burst more steam, rising twice as high; never more wisps than the steam's
    /// budget, whatever the motes setting (up to its 3).
    #[test]
    fn a_vent_bursts_now_and_then() {
        let mut cave = Env {
            habitat: habitat("ranges:copper_caves"),
            under: 1.0,
            enclosed: 1.0,
            grates: [[3.0, 63.0, 2.0], [-4.0, 63.0, 5.0], [0.0; 3], [0.0; 3]],
            grate_count: 2,
            ..Env::default()
        };
        let eye = [0.5, 65.6, 0.5];
        let mut motes = Motes::new();
        // (how many wisps there are, between bursts and in one; and how high each wisp has got as it dies, a
        // burst's, `strength` over 1, or not)
        let (mut calm, mut bursting) = ((0usize, 0u32), (0usize, 0u32));
        let (mut calm_tops, mut burst_tops) = (Vec::new(), Vec::new());
        let mut most = 0usize;
        for step in 0..60 * 60 {
            cave.clock = f64::from(step) / 60.0;
            (cave.vent_burst, cave.vent_bursting) = crate::env::vent_bursts(&cave, eye);
            motes.step(1.0 / 60.0, eye, [0.0, 0.0, 1.0], &cave, 1.0, &Lawn(class::SOLID, false));
            let steam: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::Steam).collect();
            most = most.max(steam.len());
            for m in steam.iter().filter(|m| m.age + 1.0 / 60.0 >= m.life) {
                let top = m.pos[1] - 64.0;
                if m.more[1] > 1.0 { burst_tops.push(top) } else { calm_tops.push(top) }
            }
            if step < 60 * 10 {
                continue;
            }
            let slot = if cave.vent_bursting > 0.9 { &mut bursting } else if cave.vent_bursting == 0.0 { &mut calm } else { continue };
            slot.0 += steam.len();
            slot.1 += 1;
        }
        let mean_n = |s: (usize, u32)| s.0 as f64 / f64::from(s.1.max(1));
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        let (calm_n, burst_n, calm_top, burst_top) = (mean_n(calm), mean_n(bursting), mean(&calm_tops), mean(&burst_tops));
        println!(
            "vents (motes setting 1): between bursts {calm_n:.0} wisps, each dying {calm_top:.1} blocks up; bursting \
             {burst_n:.0} wisps, a burst's dying {burst_top:.1} up ({} frames of bursts); the most at once {most}",
            bursting.1
        );
        assert!(bursting.1 > 60, "a burst or more in the minute");
        assert!(calm_top > 3.5, "a plume between bursts: {calm_top:.1}");
        assert!(burst_n > 1.3 * calm_n && burst_top > 1.4 * calm_top, "{calm_n:.0} {calm_top:.1} / {burst_n:.0} {burst_top:.1}");
        assert!(most as f32 <= budget(Kind::Steam).0 + 1.0, "{most}");
        // (and at the motes setting's most, 3, never more than its three budgets)
        let mut motes = Motes::new();
        let mut most = 0usize;
        for step in 0..60 * 40 {
            cave.clock = f64::from(step) / 60.0;
            (cave.vent_burst, cave.vent_bursting) = crate::env::vent_bursts(&cave, eye);
            motes.step(1.0 / 60.0, eye, [0.0, 0.0, 1.0], &cave, 3.0, &Lawn(class::SOLID, false));
            most = most.max(count(&motes, Kind::Steam));
        }
        println!("vents (motes setting 3): the most at once {most}");
        assert!(most as f32 <= budget(Kind::Steam).0 * 3.0 + 1.0, "{most}");
    }

    #[test]
    fn spindrift_blows_over_the_ice_and_steam_rises_off_a_spring() {
        let windy = Env { habitat: habitat("minecraft:snowy_slopes"), ice: 1.0, wind_speed: 0.8, gust: 0.7, exposure: 0.8, ..Env::default() };
        let (motes, _) = run(&windy, &Lawn(class::SOLID, false), 5.0);
        assert!(count(&motes, Kind::Spindrift) > 60, "{}", count(&motes, Kind::Spindrift));
        let spring = Env { springs: 1.0, vent: [6.0, 63.0, 4.0], vent_size: 8.0, vent_column: true, ..Env::default() };
        let (motes, drawn) = run(&spring, &Lawn(class::WATER, true), 8.0);
        assert!(count(&motes, Kind::Steam) > 10, "{}", count(&motes, Kind::Steam));
        assert!(motes.list.iter().filter(|m| m.kind == Kind::Steam).all(|m| (m.pos[0] - 6.0).abs() < 30.0 && m.pos[1] > 63.0));
        assert!(drawn.iter().all(|d| d.color.iter().all(|c| (0.0..=1.0).contains(c))));
        // no vent known, no steam
        let (motes, _) = run(&Env { vent_size: 0.0, ..spring }, &Lawn(class::WATER, true), 4.0);
        assert_eq!(count(&motes, Kind::Steam) + count(&motes, Kind::Haze), 0);
        // a small spring: its haze, no column; and no column off the rock where no water lies
        let (motes, _) = run(&Env { vent_column: false, ..spring }, &Lawn(class::WATER, true), 6.0);
        assert!(count(&motes, Kind::Steam) == 0 && count(&motes, Kind::Haze) > 10);
        let (motes, _) = run(&spring, &Lawn(class::GROUND, false), 4.0);
        assert_eq!(count(&motes, Kind::Steam), 0);
    }

    /// A spring's steam rises off its hot water, not beside it: its wisps off the vent's own pool though the vent's
    /// point (Ranges' pool middle) lies off the pool's middle; a low haze over all the site's pools, thickest over the
    /// vent's, lighter over the terrace stepping down; none off the rock round them, nor a lake further off.
    #[test]
    fn steam_rises_off_the_springs_water() {
        struct Terraces;
        impl Terrain for Terraces {
            fn column(&self, x: i32, z: i32) -> Option<Column> {
                Some(if (0..6).contains(&x) && (0..6).contains(&z) {
                    Column { ground_top: 70, ground: class::WATER, water: true, flowing: false }
                } else if (6..10).contains(&x) && (1..5).contains(&z) {
                    Column { ground_top: 68, ground: class::WATER, water: true, flowing: false }
                } else if (18..28).contains(&x) && (-4..6).contains(&z) {
                    // (the site's great pool, further off, at the vent's height)
                    Column { ground_top: 70, ground: class::WATER, water: true, flowing: false }
                } else if x >= 50 {
                    // (a lake well away from it, at its height: no steam)
                    Column { ground_top: 70, ground: class::WATER, water: true, flowing: false }
                } else {
                    Column { ground_top: 70, ground: class::SOLID, water: false, flowing: false }
                })
            }
        }
        let spring = Env { springs: 1.0, vent: [2.5, 71.0, 2.5], vent_size: 6.0, vent_column: true, ..Env::default() };
        let (motes, drawn) = run(&spring, &Terraces, 12.0);
        let on = |m: &&Mote| Terraces.column(m.home[0].floor() as i32, m.home[2].floor() as i32).is_some_and(|c| c.water);
        // (the rising wisps: all off the vent's own pool)
        let steam: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::Steam).collect();
        assert!(steam.len() > 10, "{}", steam.len());
        assert!(steam.iter().all(|m| on(m) && m.home[0] < 6.0 && m.home[1] > 70.5), "wisps off the vent's pool: {:?}", steam.iter().filter(|m| !(on(m) && m.home[0] < 6.0)).map(|m| m.home).collect::<Vec<_>>());
        // (the haze: over every pool's water, low, the thickest on the vent's pool for its size, none on the lake)
        let haze: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::Haze).collect();
        assert!(haze.len() > 40, "{}", haze.len());
        assert!(haze.iter().all(on), "haze off the rock: {:?}", haze.iter().filter(|m| !on(m)).map(|m| m.home).collect::<Vec<_>>());
        assert!(haze.iter().all(|m| m.pos[1] - m.home[1] < 3.0), "haze high off the water");
        let count = |x: std::ops::Range<f64>| haze.iter().filter(|m| x.contains(&m.home[0])).count() as f32;
        let (vent_pool, terrace, great) = (count(0.0..6.0) / 36.0, count(6.0..10.0) / 16.0, count(18.0..28.0) / 100.0);
        assert!(vent_pool > terrace && terrace > 0.0 && great > 0.0, "{vent_pool} a column over the vent's pool, {terrace} over the terrace, {great} over the great pool");
        assert!(haze.iter().all(|m| m.home[0] < 40.0), "haze off the lake");
        assert!(drawn.iter().filter(|d| d.sprite == sprite::MIST).all(|d| d.glow == light::VAPOUR && d.color[3] <= 0.4));
    }

    /// A volcano's smoke rises off its crater in a slow dark plume leaning downwind, seen from far off and thin
    /// enough not to be a wall; embers rise from its lava, only from its lava, and are gone within a few blocks; none
    /// of either without a crater.
    #[test]
    fn a_volcano_smokes_and_throws_up_embers() {
        struct Crater {
            at: [f64; 2],
            y: i32,
        }
        impl Terrain for Crater {
            fn column(&self, x: i32, z: i32) -> Option<Column> {
                let r = (f64::from(x) + 0.5 - self.at[0]).hypot(f64::from(z) + 0.5 - self.at[1]);
                Some(if r < 4.5 {
                    Column { ground_top: self.y, ground: class::LAVA, water: false, flowing: false }
                } else {
                    Column { ground_top: self.y + 3 - (r as i32 - 4) / 2, ground: class::SOLID, water: false, flowing: false }
                })
            }
        }
        let windy = |at: [f64; 2], y: i32| Env {
            volcano: [at[0], f64::from(y) + 0.9, at[1]],
            volcano_size: 9.0,
            volcano_active: true,
            wind: [1.0, 0.0],
            wind_speed: 0.4,
            ..Env::default()
        };
        // far off: its plume, no embers
        let (far, y) = ([90.0, 60.0], 140);
        let (motes, drawn) = run(&windy(far, y), &Crater { at: far, y }, 60.0);
        let smoke: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::Smoke).collect();
        assert!(smoke.len() > 60, "{}", smoke.len());
        assert_eq!(count(&motes, Kind::Ember), 0);
        let high: Vec<&&Mote> = smoke.iter().filter(|m| m.pos[1] > f64::from(y) + 12.0).collect();
        assert!(!high.is_empty() && smoke.iter().any(|m| m.pos[1] > f64::from(y) + 35.0));
        // (puffs of every age: some just off the crater, a minute on, so the plume rises out of it)
        let low = smoke.iter().filter(|m| m.pos[1] - m.home[1] < 5.0).count();
        assert!(low >= 3, "{low} puffs at the crater");
        let lean = high.iter().map(|m| m.pos[0] - m.home[0]).sum::<f64>() / high.len() as f64;
        assert!(lean > 8.0, "the plume leans downwind {lean}");
        let puffs: Vec<&Drawn> = drawn.iter().filter(|d| d.sprite == sprite::PLUME).collect();
        assert!(puffs.len() > 40 && puffs.iter().all(|d| d.color[3] <= 0.16 && d.color[0] < 0.6 && d.glow == light::VAPOUR));
        // close by: embers off the lava, gone within a few blocks
        let (near, y) = ([6.0, 8.0], 64);
        let (motes, drawn) = run(&windy(near, y), &Crater { at: near, y }, 6.0);
        let embers: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::Ember).collect();
        assert!(embers.len() > 10, "{}", embers.len());
        assert!(embers.iter().all(|m| (m.home[0] - near[0]).hypot(m.home[2] - near[1]) < 5.3 && m.pos[1] - m.home[1] < 6.0), "{:?}", embers.iter().map(|m| (m.home, m.pos[1] - m.home[1])).collect::<Vec<_>>());
        assert!(drawn.iter().any(|d| d.glow == light::OWN && d.color[0] == 1.0));
        // no crater, none
        let (motes, _) = run(&Env { volcano_size: 0.0, ..windy(near, y) }, &Crater { at: near, y }, 6.0);
        assert_eq!(count(&motes, Kind::Smoke) + count(&motes, Kind::Ember), 0);
        // a dormant one: no embers, a faint wisp of a few puffs
        let (motes, _) = run(&Env { volcano_active: false, ..windy(near, y) }, &Crater { at: near, y }, 60.0);
        let wisp = count(&motes, Kind::Smoke);
        assert!(count(&motes, Kind::Ember) == 0 && (1..=25).contains(&wisp), "{wisp}");
    }

    /// Foam drifts down a stream at its current, more where it runs rough, and none without the map's flow; white
    /// water spreads from a fall's foot; surf lies along a shore and washes in. All of it on the water, flat.
    #[test]
    fn foam_rides_the_water() {
        let flowing = Env { foam: 1.0, ..Env::default() };
        let (motes, drawn) = run(&flowing, &River { speed: 1.2, rough: 0.2, west: 0.2 }, 12.0);
        let foam: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::Foam).collect();
        assert!(foam.len() > 40, "{}", foam.len());
        assert!(foam.iter().all(|m| (0.0..8.0).contains(&m.pos[2]) && (m.pos[1] - 63.91).abs() < 0.01));
        let mean = foam.iter().map(|m| m.vel[0]).sum::<f32>() / foam.len() as f32;
        assert!((mean - 1.2).abs() < 0.3, "foam drifts at {mean}, the stream runs at 1.2");
        assert!(drawn.iter().filter(|d| d.flat > 1.0).count() > 40);
        assert!(drawn.iter().all(|d| d.color.iter().all(|c| (0.0..=1.0).contains(c))));
        // (a rapid to the west, smooth water to the east: the more foam on the rapid)
        let (rapid, _) = run(&Env { foam: 0.3, ..flowing }, &River { speed: 0.05, rough: 0.0, west: 1.0 }, 12.0);
        let side = |west: bool| rapid.list.iter().filter(|m| m.kind == Kind::Foam && (m.pos[0] < 0.0) == west).count();
        assert!(side(true) as f32 > 2.0 * side(false) as f32, "{} on the rapid, {} on the smooth", side(true), side(false));
        assert_eq!(count(&run(&flowing, &Lawn(class::GROUND, true), 6.0).0, Kind::Foam), 0);

        let fall = Env { white: 1.0, fall_at: [4.0, 63.0, 4.0], fall_width: 4.0, ..Env::default() };
        let (motes, _) = run(&fall, &River { speed: 0.5, rough: 0.5, west: 0.5 }, 6.0);
        let white: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::WhiteWater).collect();
        assert!(white.len() > 30, "{}", white.len());
        // (round the pool: a fleck that spreads onto the bank fades in a moment there)
        assert!(white.iter().all(|m| (m.pos[0] - 4.0).abs() < 12.0 && (-2.0..10.0).contains(&m.pos[2])));

        let shore = Env { breakers: 1.0, ..Env::default() };
        let (motes, drawn) = run(&shore, &River { speed: 0.0, rough: 0.0, west: 0.0 }, 8.0);
        let surf: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::Surf).collect();
        assert!(surf.len() > 20, "{}", surf.len());
        // (each washing toward the bank nearest it, and lying along it: the river runs east, its banks too)
        assert!(surf.iter().all(|m| (m.more[1] < 0.0) == (m.home[2] < 4.0) && m.more[0].abs() < 0.01));
        assert!(drawn.iter().filter(|d| d.flat == 4.5).count() > 10);
        assert!(drawn.iter().filter(|d| d.flat == 4.5).all(|d| d.spin.cos().abs() > 0.99));
    }

    /// Surf washes up the shore as a wave breaks and draws back after: the same line, further in and then out.
    #[test]
    fn surf_comes_in_with_the_waves() {
        assert!(wash(0.0) < 0.01 && wash(0.3) > 0.99 && wash(0.97) < 0.01);
        let shore = Env { breakers: 1.0, ..Env::default() };
        let (mut motes, _) = run(&shore, &River { speed: 0.0, rough: 0.0, west: 0.0 }, 6.0);
        let eye = [0.5, 65.6, 0.5];
        let mut furthest = 0.0f64;
        let mut least = f64::MAX;
        for _ in 0..(WAVE * 60.0) as usize {
            motes.step(1.0 / 60.0, eye, [0.0, 0.0, 1.0], &shore, 1.0, &River { speed: 0.0, rough: 0.0, west: 0.0 });
            let m = motes.list.iter().find(|m| m.kind == Kind::Surf).copied().unwrap();
            let inland = (m.pos[0] - m.home[0]) * f64::from(m.more[0]) + (m.pos[2] - m.home[2]) * f64::from(m.more[1]);
            furthest = furthest.max(inland);
            least = least.min(inland);
        }
        assert!(furthest > 1.0 && least < 0.05, "washed from {least} to {furthest}");
    }

    /// Eddies turn behind a rock standing in a stream, and not on smooth open water away from anything.
    #[test]
    fn eddies_turn_behind_a_rock() {
        /// A wide stream running east, a rock at x 0..2, z 4..6.
        struct Rocky(bool);
        impl Terrain for Rocky {
            fn column(&self, x: i32, z: i32) -> Option<Column> {
                let rock = self.0 && (0..2).contains(&x) && (4..6).contains(&z);
                Some(Column { ground_top: 63, ground: class::GROUND, water: !rock && (-20..30).contains(&z), flowing: false })
            }
            fn flow(&self, _x: f64, z: f64) -> Option<[f32; 3]> {
                (-20.0..30.0).contains(&z).then_some([1.4, 0.0, 0.3])
            }
        }
        let env = Env { foam: 1.0, ..Env::default() };
        let (motes, drawn) = run(&env, &Rocky(true), 10.0);
        let eddies: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::Eddy).collect();
        assert!(!eddies.is_empty());
        // (each just downstream of the rock: in its wake; turning)
        assert!(eddies.iter().all(|m| m.pos[0] > 1.0 && (m.pos[2] - 5.0).abs() < 4.0), "{:?}", eddies.iter().map(|m| m.pos).collect::<Vec<_>>());
        assert!(eddies.iter().all(|m| m.more[0].abs() > 1.0));
        assert!(drawn.iter().any(|d| d.sprite == sprite::SWIRL));
        let (motes, _) = run(&env, &Rocky(false), 10.0);
        assert_eq!(count(&motes, Kind::Eddy), 0);
    }

    /// The current is read across a stream narrower than Ranges' lattice, and the game's running water flows away
    /// from its source.
    #[test]
    fn the_current_is_known_across_a_narrow_stream_and_on_running_water() {
        /// Ranges' lattice (points four blocks apart, the nearest given) over a brook two blocks wide running
        /// north-east, so most points of the lattice miss it.
        struct Brook;
        fn wet(x: f64, z: f64) -> bool {
            (z - 0.6 * x - 4.0).abs() < 1.0
        }
        impl Terrain for Brook {
            fn column(&self, x: i32, z: i32) -> Option<Column> {
                Some(Column { ground_top: 63, ground: class::GROUND, water: wet(f64::from(x) + 0.5, f64::from(z) + 0.5), flowing: false })
            }
            fn flow(&self, x: f64, z: f64) -> Option<[f32; 3]> {
                let (px, pz) = ((x / 4.0).round() * 4.0, (z / 4.0).round() * 4.0);
                wet(px, pz).then_some([0.86, 0.51, 0.2])
            }
        }
        let along: Vec<(f64, f64)> = (0..80).map(|i| (i as f64 * 0.5, 0.6 * i as f64 * 0.5 + 4.0)).collect();
        let nearest = along.iter().filter(|(x, z)| Brook.flow(*x, *z).is_some()).count();
        let read = along.iter().filter(|(x, z)| current(&Brook, *x, *z).is_some()).count();
        assert!(read > nearest && read >= 72, "{read} of 80 read, {nearest} by the nearest point alone");
        /// A source at x 0, running water east of it.
        struct Spill;
        impl Terrain for Spill {
            fn column(&self, x: i32, _z: i32) -> Option<Column> {
                Some(Column { ground_top: 63, ground: class::WATER, water: true, flowing: x > 0 })
            }
        }
        let [cx, cz, _] = current(&Spill, 1.5, 0.5).unwrap();
        assert!(cx > 0.9 && cz.abs() < 0.1, "{cx} {cz}");
        assert!(current(&Spill, -3.5, 0.5).is_none());
    }

    /// Steam stands thick in cold still air and is mostly gone on a hot dry day; it rises in plumes, carried
    /// downwind.
    #[test]
    fn steam_is_thick_in_the_cold_and_thin_in_the_heat() {
        let cold = Env { habitat: habitat("minecraft:snowy_plains"), sun: 0.0, wind_speed: 0.05, ..Env::default() };
        let hot = Env { habitat: habitat("minecraft:desert"), sun: 1.0, wind_speed: 0.3, ..Env::default() };
        assert!(cold.steam_density() > 0.9 && hot.steam_density() < 0.25, "{} {}", cold.steam_density(), hot.steam_density());
        let spring = |e: Env| Env { springs: 1.0, vent: [6.0, 63.0, 4.0], vent_size: 8.0, vent_column: true, ..e };
        let (thick, _) = run(&spring(cold), &Lawn(class::WATER, true), 10.0);
        let (thin, _) = run(&spring(hot), &Lawn(class::WATER, true), 10.0);
        assert!(count(&thick, Kind::Steam) > 3 * count(&thin, Kind::Steam), "{} {}", count(&thick, Kind::Steam), count(&thin, Kind::Steam));
        let windy = spring(Env { wind: [1.0, 0.0], wind_speed: 0.7, ..cold });
        let (motes, drawn) = run(&windy, &Lawn(class::WATER, true), 10.0);
        let high: Vec<&Mote> = motes.list.iter().filter(|m| m.kind == Kind::Steam && m.pos[1] > 65.0).collect();
        assert!(!high.is_empty());
        assert!(high.iter().map(|m| m.pos[0] - m.home[0]).sum::<f64>() / high.len() as f64 > 0.5);
        assert!(drawn.iter().filter(|d| d.sprite == sprite::PLUME).all(|d| d.glow == light::VAPOUR));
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
