//! The state of the place the player stands in, as everything else reads it: the hour, the weather, the wind, how
//! much canopy, rock and water is around, and from those how active each kind of life is. One `Env` drives the
//! sound, the motes and the shaders, so they always agree (the crickets stop when the fireflies do).
//!
//! In the pack (docs/modpack-synergy.md) the place is read further: Ranges' map says what is out of sight but within
//! earshot (a big river, a waterfall, surf on a cliffed coast, hot springs and geysers, glacier ice, how exposed a
//! ridge stands, how arid the country is), and Big Skies says the weather (its wind, rain or snow, the storm, the fog,
//! the thunder it played). Without them those parts stay at nothing and the rest reads as before.
//!
//! Nothing here touches the game.
use crate::habitat::{Habitat, Kind, habitat};

/// How much of the water `d` blocks off is heard (1 at hand, a half at 10 blocks): `Env::water` sums a chunk's water
/// blocks by it, over 45.
/// How much of a copper cave's steam vent `d` blocks off is heard (1 at hand, a half at 9 blocks, a tenth at 27).
pub fn vent_heard(d: f32) -> f32 {
    1.0 / (1.0 + (d / 9.0) * (d / 9.0))
}

/// How hard a copper cave's vent (the grate at block `g`) bursts at `seconds`, 0 to 1. James (1.0): "steam vents
/// could be more dramatic". Each vent keeps its own beat, a burst every 9 to 16 seconds: a rush up in a quarter of a
/// second, held a second, dying away over a second and a half.
pub fn vent_burst(g: [f64; 3], seconds: f64) -> f32 {
    let h = crate::scan::hash3(g[0] as i32, g[1] as i32, g[2] as i32, 0xB0257);
    let period = 9.0 + 7.0 * f64::from(h & 0xFFFF) / 65535.0;
    let phase = period * f64::from(h >> 16) / 65535.0;
    let t = (seconds + phase).rem_euclid(period) as f32;
    if t < 0.25 {
        t / 0.25
    } else if t < 1.25 {
        1.0
    } else {
        1.0 - smoothstep(1.25, 2.75, t)
    }
}

/// The nearest vents' bursts (`Env::grates`) at `env.clock`, from `eye`: heard (each as much as it is heard, over
/// all of them heard), and the hardest of them (for the steam).
pub fn vent_bursts(env: &Env, eye: [f64; 3]) -> (f32, f32) {
    let (mut heard, mut sum, mut hardest) = (0.0f32, 0.0f32, 0.0f32);
    for g in env.grates.iter().take(usize::from(env.grate_count)) {
        let b = vent_burst(*g, env.clock);
        let d = ((g[0] + 0.5 - eye[0]).powi(2) + (g[1] + 1.0 - eye[1]).powi(2) + (g[2] + 0.5 - eye[2]).powi(2)).sqrt() as f32;
        let w = vent_heard(d);
        heard += b * w;
        sum += w;
        hardest = hardest.max(b);
    }
    (if sum > 0.0 { heard / sum } else { 0.0 }, hardest)
}

/// The running water blocks heard (by `heard`) that make `Env::running` 1: a big river at hand.
pub const RUNNING: f32 = 220.0;

pub fn heard(d: f32) -> f32 {
    1.0 / (1.0 + (d / 10.0) * (d / 10.0))
}

#[derive(Clone, Copy, Debug)]
pub struct Env {
    pub habitat: Habitat,
    /// 0 at night, 1 in full daylight.
    pub sun: f32,
    /// 1 at sunrise and at sunset, 0 an hour either side.
    pub dawn: f32,
    pub dusk: f32,
    pub rain: f32,
    pub thunder: f32,
    /// 1 while it rains, drying over a few minutes after.
    pub wetness: f32,
    /// The way the wind blows (x, z), a unit vector, and how hard: 0 calm, 1 a gale.
    pub wind: [f32; 2],
    pub wind_speed: f32,
    /// The gust of the moment, 0 to 1, moving over a few seconds.
    pub gust: f32,
    /// How much of the sky overhead is leaves, and how much is rock (a cave, a house).
    pub canopy: f32,
    pub enclosed: f32,
    /// How far under the land the player is: 0 under the open sky, or by a skylight or a cave's mouth; 1 deep in a
    /// cave (`cave::cave` at the head, over the land's tops round about). The land's top's sounds and motes fade
    /// out with it.
    pub under: f32,
    /// The space round the listener (`room.rs`), for the echo: its size (blocks; 0 not yet known), how open to the
    /// sky, how hard its walls.
    pub room_size: f32,
    pub room_open: f32,
    pub room_hard: f32,
    /// Leaves within earshot, 0 to 1.
    pub trees: f32,
    /// Open water within earshot, 0 to 1; how much of it runs; water falling.
    pub water: f32,
    pub flowing: f32,
    /// Running water within earshot by how much and how near, not held at a brook's (`RUNNING` blocks heard, by
    /// `heard`, to 1): a river under the rock's rush.
    pub running: f32,
    pub falls: f32,
    /// Where the water is from the player, a unit vector (x, z); zero when all around or none.
    pub water_dir: [f32; 2],
    /// 0 at sea level, 1 on a high summit.
    pub altitude: f32,
    /// The camera is under water.
    pub submerged: bool,

    // ---- from the pack's other mods (0 without them) ----
    /// What falls is snow (Big Skies), 0 to 1, and how stormy it is.
    pub snow: f32,
    pub storm: f32,
    /// The fog round the player (Big Skies' valley fog and sea fog), 0 to 1.
    pub fog: f32,
    /// The cloud cover, 0 clear to 1 overcast (Big Skies'; without it, the rain's).
    pub cover: f32,
    /// A near thunderclap's start, fading over some seconds: the birds and the insects hush.
    pub startle: f32,
    /// The streams within earshot by size (`rivers::stream_voices`: Ranges' widths and currents in the pack, else
    /// what the blocks show): a small stream babbling, a mid river rushing, a big river's roar (the rush under it);
    /// each the loudest of its size, where it is (x, z, a unit vector) and how far (0 at its bank to 1 far off,
    /// what its distance takes of its loudness: the further the duller).
    pub babble: f32,
    pub babble_dir: [f32; 2],
    pub babble_far: f32,
    pub rush: f32,
    pub rush_dir: [f32; 2],
    pub rush_far: f32,
    pub river: f32,
    pub river_dir: [f32; 2],
    pub river_far: f32,
    /// How slow the stream heard most runs (0 fast to 1 still: the slower the duller), and how much of the water
    /// near is a river wider than a brook (0 to 1: the block scan's brook and the shore's lapping give way to it).
    pub stream_slow: f32,
    pub wide: f32,
    /// A waterfall of the map within earshot, by its drop and width; and where the fall heard most is (the map's or
    /// the blocks').
    pub far_falls: f32,
    pub falls_dir: [f32; 2],
    /// How big the fall heard is (0 a cascade, 1 a big fall: `rivers::fall_size`): the big waterfall's bed; and how
    /// close (0 to 1: its splash, the falls' near bed: `rivers::Fall::close`).
    pub falls_big: f32,
    pub falls_close: f32,
    /// Surf on a cliffed coast, and where the sea is.
    pub surf: f32,
    pub sea_dir: [f32; 2],
    /// Hot springs and steam vents hissing and bubbling within earshot, and where.
    pub springs: f32,
    pub springs_dir: [f32; 2],
    /// A geyser's roar now (its eruption on the world's clock, by distance), and where.
    pub geyser: f32,
    pub geyser_dir: [f32; 2],
    /// The nearest hot vent (its middle, and how big it is across): steam drifts off it.
    pub vent: [f64; 3],
    pub vent_size: f32,
    /// Whether it has a tall column of steam rising off its pool (a geyser's, a big spring's: `COLUMN_POOL`); every
    /// hot pool has its low haze.
    pub vent_column: bool,
    /// A copper cave's steam vents (scan.rs `class::GRATE`, the blocks'): their hiss within earshot and where, and the
    /// grates nearest (the block's corner; `grate_count` of them) the steam rises from.
    pub grate_hiss: f32,
    pub grate_dir: [f32; 2],
    pub grates: [[f64; 3]; 4],
    pub grate_count: u8,
    /// The vents' bursts (`vent_burst`): heard (the nearest grates' bursts, each as much as it is heard, over their
    /// hiss: 0 to 1), and seen (the hardest any of them is bursting: more steam, rising higher).
    pub vent_burst: f32,
    pub vent_bursting: f32,
    /// The slag (slag.rs: the copper caves' lava) heard, 0 to 1, and the way to it.
    pub slag: f32,
    pub slag_dir: [f32; 2],
    /// A clock for what keeps its own time (the vents' bursts), seconds; it runs only while the game does.
    pub clock: f64,
    /// The nearest volcano's crater (the middle of its lava's surface) and how wide its lava is across (0: none near,
    /// volcano.rs): smoke drifts off it and embers rise from its lava.
    pub volcano: [f64; 3],
    pub volcano_size: f32,
    /// Whether it is active (lava in its crater): a dormant one has no embers and at most a faint wisp of smoke.
    pub volcano_active: bool,
    /// Foam on the water (Ranges' flow round the player): how much a stream's foam there is (0 to 1, the more and
    /// the rougher the water within reach), white water at a fall's foot (0 to 1, by its drop) and where that is
    /// (its pool's middle, and the fall's width: 0 for none), and surf breaking on a shore (0 to 1, the more on a
    /// cliffed coast and in a wind).
    pub foam: f32,
    pub white: f32,
    pub fall_at: [f64; 3],
    pub fall_width: f32,
    pub breakers: f32,
    /// Glacier ice round about (1 standing on it): it creaks.
    pub ice: f32,
    /// How exposed the ground stands (0 a hollow, 1 a crest): the wind's moan on a ridge.
    pub exposure: f32,
    /// How deep into the arid country (0 its edge or outside, 1 deep in), and a salt pan's nearness.
    pub arid: f32,
    pub salt: f32,
    /// Still water round about (a lake, a marsh): midges dance over it.
    pub still: f32,
    /// The sea near enough to be seen (Ranges' map: 0 none, 1 at it), and the way to it (a unit vector x z, zero
    /// when none is near): its swell rolls in from there.
    pub sea: f32,
    pub sea_way: [f32; 2],
    /// The waves are drawn (the setting): the foam on the water is theirs, and the motes leave it be.
    pub waves: bool,
    /// The wind in plants (the setting, wind.rs): the air the motes ride, gusts and all; None, they drift as before.
    pub air: Option<crate::wind::Air>,
    /// The way to the sun (a unit vector, x east, y up), for what the sun lights (steam).
    pub sun_dir: [f32; 3],

    // ---- flying (lib.rs `Flight`) ----
    /// Flying, 0 on foot to 1 aloft: high over the ground or fast (creative flight, an elytra, a minecart, a boat),
    /// eased over a few seconds either way.
    pub flight: f32,
    /// How high over the ground: 0 up to 24 blocks, 1 at 96 and over. Flying, the place below fades and dulls.
    pub aloft: f32,
    /// How fast through the air: 0 still, 1 at 40 blocks a second and over.
    pub airspeed: f32,
}

impl Default for Env {
    fn default() -> Self {
        Self {
            habitat: habitat("minecraft:plains"),
            sun: 1.0,
            dawn: 0.0,
            dusk: 0.0,
            rain: 0.0,
            thunder: 0.0,
            room_size: 0.0,
            room_open: 0.0,
            room_hard: 0.0,
            wetness: 0.0,
            wind: [1.0, 0.0],
            wind_speed: 0.2,
            gust: 0.5,
            canopy: 0.0,
            enclosed: 0.0,
            under: 0.0,
            trees: 0.0,
            water: 0.0,
            flowing: 0.0,
            running: 0.0,
            falls: 0.0,
            water_dir: [0.0, 0.0],
            altitude: 0.0,
            submerged: false,
            snow: 0.0,
            storm: 0.0,
            fog: 0.0,
            cover: 0.0,
            startle: 0.0,
            babble: 0.0,
            babble_dir: [0.0, 0.0],
            babble_far: 0.0,
            rush: 0.0,
            rush_dir: [0.0, 0.0],
            rush_far: 0.0,
            river: 0.0,
            river_dir: [0.0, 0.0],
            river_far: 0.0,
            stream_slow: 0.0,
            wide: 0.0,
            far_falls: 0.0,
            falls_dir: [0.0, 0.0],
            falls_big: 0.0,
            falls_close: 0.0,
            surf: 0.0,
            sea_dir: [0.0, 0.0],
            springs: 0.0,
            springs_dir: [0.0, 0.0],
            geyser: 0.0,
            geyser_dir: [0.0, 0.0],
            vent: [0.0; 3],
            vent_size: 0.0,
            vent_column: false,
            grate_hiss: 0.0,
            grate_dir: [0.0, 0.0],
            grates: [[0.0; 3]; 4],
            grate_count: 0,
            vent_burst: 0.0,
            vent_bursting: 0.0,
            slag: 0.0,
            slag_dir: [0.0, 0.0],
            clock: 0.0,
            volcano: [0.0; 3],
            volcano_size: 0.0,
            volcano_active: false,
            foam: 0.0,
            white: 0.0,
            fall_at: [0.0; 3],
            fall_width: 0.0,
            breakers: 0.0,
            ice: 0.0,
            exposure: 0.0,
            arid: 0.0,
            salt: 0.0,
            still: 0.0,
            sea: 0.0,
            sea_way: [0.0, 0.0],
            waves: false,
            air: None,
            sun_dir: [0.0, 1.0, 0.0],
            flight: 0.0,
            aloft: 0.0,
            airspeed: 0.0,
        }
    }
}

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How wide a hot spring's pool is (blocks across, as Ranges tells it) before a tall column of steam rises off it as
/// well as its low haze: a small spring has the haze alone, as does a site with no hot pool at all (Ranges' faint
/// steam at its middle) and a steam vent or fissure in the rock. Geysers always have the column. (The vent pool at
/// `go hotspring`, its site's one hot pool, is 3.3 across and keeps its column.)
pub const COLUMN_POOL: f32 = 3.0;

/// How much white water and spray a fall of the game's own water throws up where it lands (`Env::white`), falling
/// `drop` blocks, `width` wide: a little even off a short step of a cascade, a great deal off a tall wide fall.
pub fn fall_white(drop: f32, width: f32) -> f32 {
    (0.2 + 0.8 * smoothstep(2.0, 18.0, drop)) * (0.6 + 0.4 * (width / 6.0).min(1.0)) * (drop >= 2.0) as u8 as f32
}

/// The way to the sun at `day_time` ticks: rising in the east (x), overhead at noon, setting in the west.
pub fn sun_dir(day_time: i64) -> [f32; 3] {
    let t = day_time.rem_euclid(24_000) as f32;
    let a = (t + 500.0) / 24_000.0 * std::f32::consts::TAU;
    [a.cos(), a.sin(), 0.0]
}

/// The sun's share of the day at `day_time` ticks (0 sunrise, 6000 noon): `(sun, dawn, dusk)`.
pub fn day_parts(day_time: i64) -> (f32, f32, f32) {
    let t = day_time.rem_euclid(24_000) as f32;
    // (vanilla's sun is on the horizon at 23,000 and 13,000, give or take)
    let elevation = ((t + 500.0) / 24_000.0 * std::f32::consts::TAU).sin();
    let sun = smoothstep(-0.12, 0.22, elevation);
    let around = |centre: f32, width: f32| {
        let d = (t - centre).rem_euclid(24_000.0);
        let d = d.min(24_000.0 - d);
        (-(d / width) * (d / width)).exp()
    };
    (sun, around(23_300.0, 1100.0), around(12_700.0, 1100.0))
}

fn hash1(i: i64, seed: u32) -> f32 {
    let mut h = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (u64::from(seed) << 32 | u64::from(seed));
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    (h & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// Smooth noise along a line, 0 to 1, one feature a unit.
pub fn noise1(x: f64, seed: u32) -> f32 {
    let i = x.floor();
    let t = (x - i) as f32;
    let s = t * t * (3.0 - 2.0 * t);
    let (a, b) = (hash1(i as i64, seed), hash1(i as i64 + 1, seed));
    a + (b - a) * s
}

/// The wind at `seconds` of the world's own time (so every player of a world has the same wind): the way it blows,
/// how hard, and the gust of the moment. Rain and thunder freshen it, and so does height.
pub fn wind(seconds: f64, rain: f32, thunder: f32, altitude: f32) -> ([f32; 2], f32, f32) {
    // it backs and veers over ten minutes or so, and freshens and drops over a few
    let angle = (noise1(seconds / 620.0, 11) + 0.5 * noise1(seconds / 170.0, 12)) * std::f32::consts::TAU * 1.5;
    let base = 0.1 + 0.34 * noise1(seconds / 210.0, 13) * (0.5 + noise1(seconds / 47.0, 14));
    let speed = (base + 0.25 * rain + 0.3 * thunder + 0.3 * altitude * (0.5 + base)).clamp(0.0, 1.0);
    let gust = (noise1(seconds / 6.5, 15) * 0.65 + noise1(seconds / 1.9, 16) * 0.35).clamp(0.0, 1.0);
    ([angle.cos(), angle.sin()], speed, gust)
}

/// The wind from Big Skies' weather: the way it blows toward (a unit vector) and its speed in m/s, made this mod's
/// 0 (calm) to 1 (a gale) and freshened by height and an exposed crest; the gust of the moment stays this mod's own
/// (`wind`'s third part).
pub fn sky_wind(toward: [f32; 2], metres: f32, altitude: f32, exposure: f32) -> ([f32; 2], f32) {
    let len = (toward[0] * toward[0] + toward[1] * toward[1]).sqrt();
    let dir = if len > 1e-4 { [toward[0] / len, toward[1] / len] } else { [1.0, 0.0] };
    let base = (metres / 18.0).clamp(0.0, 1.0);
    let speed = (base + 0.25 * altitude * (0.5 + base) + 0.2 * exposure * base).clamp(0.0, 1.0);
    (dir, speed)
}

impl Env {
    /// The streams heard (`rivers::stream_voices`) into the env, each part moving `k` of the way to them (1: at
    /// once); a way turns only while its stream is heard.
    pub fn hear_streams(&mut self, v: &crate::rivers::Voices, k: f32) {
        let follow = |now: &mut f32, to: f32| *now += (to.min(1.0) - *now) * k;
        let turn = |now: &mut [f32; 2], to: [f32; 2], level: f32| {
            if level > 0.01 {
                now[0] += (to[0] - now[0]) * k;
                now[1] += (to[1] - now[1]) * k;
            }
        };
        for (level, dir, far, voice) in [
            (&mut self.babble, &mut self.babble_dir, &mut self.babble_far, v.babble),
            (&mut self.rush, &mut self.rush_dir, &mut self.rush_far, v.rush),
            (&mut self.river, &mut self.river_dir, &mut self.river_far, v.roar),
        ] {
            follow(level, voice.level);
            turn(dir, voice.dir, voice.level);
            // (how far: held while nothing is heard, so a stream fading out doesn't brighten)
            if voice.level > 0.01 {
                follow(far, 1.0 - voice.near);
            }
        }
        if v.babble.level.max(v.rush.level).max(v.roar.level) > 0.01 {
            follow(&mut self.stream_slow, 1.0 - v.flow);
        }
        follow(&mut self.wide, v.wide);
    }

    /// How warm it is for things that need warmth: none in the cold, all from temperate up.
    fn warm(&self) -> f32 {
        smoothstep(0.2, 0.45, self.habitat.temp)
    }
    fn open(&self) -> f32 {
        1.0 - self.enclosed
    }
    fn night(&self) -> f32 {
        1.0 - self.sun
    }
    fn above_water(&self) -> f32 {
        if self.submerged { 0.0 } else { 1.0 }
    }

    /// Birdsong: by day, loudest at dawn, hushed by rain and by a roof.
    pub fn birds(&self) -> f32 {
        let hour = (self.sun * (0.55 + 0.45 * self.dusk) + 1.2 * self.dawn).min(1.6);
        self.habitat.birds * hour * (1.0 - 0.85 * self.rain) * self.open() * self.above_water() * self.hush()
    }
    /// What a near thunderclap leaves of the birds' and insects' song for a while.
    fn hush(&self) -> f32 {
        1.0 - 0.85 * self.startle.clamp(0.0, 1.0)
    }
    /// Crickets: from dusk through the night, where it is warm.
    pub fn crickets(&self) -> f32 {
        let hour = (self.night() + 0.6 * self.dusk).min(1.0);
        self.habitat.crickets * hour * self.warm() * (1.0 - 0.7 * self.rain) * self.open() * self.above_water() * self.hush()
    }
    /// Cicadas: in the heat of the day.
    pub fn cicadas(&self) -> f32 {
        self.habitat.cicadas * self.sun * self.sun * (1.0 - self.rain) * self.open() * self.above_water() * self.hush()
    }
    /// Frogs: at night and in the rain, near water.
    pub fn frogs(&self) -> f32 {
        let hour = (self.night() + 0.5 * self.rain + 0.3 * self.dusk).min(1.0);
        let wet = (0.35 + 0.65 * self.water.max(self.rain).max(self.still)).min(1.0);
        self.habitat.frogs * hour * wet * self.warm() * self.open() * self.above_water()
    }
    pub fn owls(&self) -> f32 {
        self.habitat.owls * self.night() * (1.0 - self.rain) * self.open() * self.above_water()
    }
    /// Water dripping in a cave.
    pub fn drips(&self) -> f32 {
        let wet = match self.habitat.kind {
            Kind::DripCave | Kind::LushCave | Kind::DeepLush => 1.0,
            Kind::MushroomCave => 0.9,
            Kind::CaveRiver => 0.8,
            Kind::Crystal => 0.7,
            Kind::Copper => 0.6,
            Kind::IceCave => 0.5,
            Kind::DeepDark => 0.4,
            _ => 0.35 + 0.65 * self.wetness,
        };
        self.enclosed * self.enclosed * wet * self.above_water()
    }

    /// Pollen and dust in the daylight.
    pub fn pollen(&self) -> f32 {
        self.habitat.pollen * self.sun * (1.0 - self.rain) * (1.0 - 0.6 * self.wetness) * self.above_water()
    }
    pub fn fluff(&self) -> f32 {
        let meadow = matches!(self.habitat.kind, Kind::Plains | Kind::Meadow | Kind::Cherry) as u8 as f32;
        meadow * self.sun * (1.0 - self.rain) * smoothstep(0.12, 0.4, self.wind_speed) * self.above_water()
    }
    pub fn fireflies(&self) -> f32 {
        let mut hour = (self.night() * (1.0 - self.dawn)).max(0.5 * self.dusk * self.night());
        // (a swamp's are out as the light goes, over its still water most)
        if self.habitat.kind == Kind::Swamp {
            hour = hour.max(self.dusk * (0.75 + 0.25 * self.still.max(self.water)));
        }
        self.habitat.fireflies * hour * self.warm() * (1.0 - self.rain) * self.above_water()
    }
    pub fn butterflies(&self) -> f32 {
        let calm = 1.0 - smoothstep(0.45, 0.7, self.wind_speed);
        self.habitat.butterflies * self.sun * (1.0 - self.rain) * calm * self.warm() * self.above_water()
    }
    /// Gnats dancing over water in the evening.
    pub fn gnats(&self) -> f32 {
        let hour = (self.dusk + 0.5 * self.dawn + 0.25 * self.sun).min(1.0);
        let water = self.water.max(self.still * (1.0 - smoothstep(0.25, 0.5, self.wind_speed)));
        self.habitat.wet.max(0.5 * self.still) * water.min(1.0) * hour * self.warm() * (1.0 - self.rain) * self.above_water()
    }
    /// Mist lying on water and wet ground at daybreak (and all night in a swamp), until the wind takes it.
    pub fn mist(&self) -> f32 {
        let swamp = (self.habitat.kind == Kind::Swamp) as u8 as f32;
        let hour = (self.dawn + 0.45 * swamp * self.night()).min(1.0);
        let damp = (self.water + 0.5 * self.wetness).min(1.0) * self.habitat.wet;
        hour * damp * (1.0 - smoothstep(0.25, 0.55, self.wind_speed)) * (1.0 - self.rain) * self.above_water()
    }
    /// Sunlight glinting off snow.
    pub fn glint(&self) -> f32 {
        let snowy = (self.habitat.temp < 0.15) as u8 as f32;
        snowy * self.sun * (1.0 - self.rain) * self.open() * self.above_water()
    }
    /// Sand lifted by the wind.
    pub fn sand(&self) -> f32 {
        let dry = matches!(self.habitat.kind, Kind::Desert | Kind::Badlands | Kind::Beach) as u8 as f32;
        dry * smoothstep(0.3, 0.6, self.wind_speed) * (1.0 - self.rain) * self.open() * self.above_water()
    }
    /// Dust hanging in still air under a roof, and fine dust drifting over the arid country by day.
    pub fn dust(&self) -> f32 {
        let here = self.habitat.overworld() as u8 as f32;
        let desert = self.arid.max(0.6 * self.salt) * (0.3 + 0.7 * self.sun) * (1.0 - self.rain) * (1.0 - self.wetness) * self.open();
        here * smoothstep(0.5, 0.9, self.enclosed).max(0.55 * desert) * self.above_water()
    }
    /// Snow blown off the ground in a wind: over glacier ice and snowfields, most on an exposed crest.
    pub fn spindrift(&self) -> f32 {
        let snowy = self.ice.max(if self.habitat.temp < 0.15 { 0.6 } else { 0.0 }).max(self.snow * 0.8);
        let blow = smoothstep(0.3, 0.65, self.wind_speed * (0.75 + 0.5 * self.exposure + 0.5 * self.gust));
        snowy * blow * (1.0 - 0.6 * self.rain * (1.0 - self.snow)) * self.open() * self.above_water()
    }
    /// How thick a spring's steam stands in this air, 0.1 to 1: thick in cold air, at night and in damp or foggy
    /// weather, thinned by a wind that carries it off, and mostly gone on a hot, dry, sunny day (the vapour
    /// condenses only where the air is cooler than the water).
    pub fn steam_density(&self) -> f32 {
        // (the habitat's warmth: 0 frozen, 0.5 temperate, 1 scorching)
        let cold = 1.0 - smoothstep(0.15, 0.85, self.habitat.temp);
        let damp = self.wetness.max(self.rain).max(self.fog).max(self.habitat.wet * 0.5);
        let calm = 1.0 - 0.45 * self.wind_speed.clamp(0.0, 1.0);
        ((0.22 + 0.75 * cold + 0.3 * (1.0 - self.sun) + 0.35 * damp) * calm).clamp(0.1, 1.0)
    }

    /// Steam drifting off a hot spring or vent close by.
    pub fn steam(&self) -> f32 {
        (self.springs * 1.6).min(1.0).max(self.geyser) * self.above_water()
    }
    /// The air shimmering over hot ground (not drawn for now: lib.rs `frame`).
    #[allow(dead_code)]
    pub fn shimmer(&self) -> f32 {
        if self.habitat.kind == Kind::Nether {
            return self.habitat.heat;
        }
        let heat = self.habitat.heat.max(self.arid).max(0.9 * self.salt);
        heat * self.sun * self.sun * (1.0 - self.rain) * (1.0 - self.wetness) * self.open()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_has_its_parts() {
        let (noon, _, _) = day_parts(6000);
        let (midnight, _, _) = day_parts(18_000);
        assert!(noon > 0.99 && midnight < 0.01);
        let (_, dawn, dusk) = day_parts(23_300);
        assert!(dawn > 0.99 && dusk < 0.01);
        let (_, dawn, dusk) = day_parts(12_700 + 24_000 * 3);
        assert!(dusk > 0.99 && dawn < 0.01);
        // (a negative clock, after `/time set`)
        let (sun, _, _) = day_parts(-18_000);
        assert!(sun > 0.99);
    }

    #[test]
    fn the_wind_is_steady_from_tick_to_tick() {
        let mut last = wind(1000.0, 0.0, 0.0, 0.0);
        for i in 1..2000 {
            let now = wind(1000.0 + f64::from(i) * 0.05, 0.0, 0.0, 0.0);
            assert!((now.1 - last.1).abs() < 0.01 && (now.2 - last.2).abs() < 0.05);
            assert!((0.0..=1.0).contains(&now.1) && (0.0..=1.0).contains(&now.2));
            assert!(((now.0[0] * now.0[0] + now.0[1] * now.0[1]) - 1.0).abs() < 1e-4);
            last = now;
        }
    }

    #[test]
    fn night_and_day_swap_the_cast() {
        let day = Env { habitat: habitat("minecraft:forest"), sun: 1.0, ..Env::default() };
        let night = Env { sun: 0.0, ..day };
        assert!(day.birds() > 0.3 && night.birds() == 0.0);
        assert!(night.crickets() > 0.3 && day.crickets() == 0.0);
        assert!(night.fireflies() > 0.3 && day.fireflies() == 0.0);
        assert!(day.pollen() > 0.3 && night.pollen() == 0.0);
        let cave = Env { enclosed: 1.0, ..day };
        assert!(cave.birds() == 0.0 && cave.drips() > 0.0 && cave.dust() > 0.9);
        let storm = Env { rain: 1.0, wetness: 1.0, ..day };
        assert!(storm.birds() < 0.2 * day.birds() && storm.pollen() == 0.0);
    }

    #[test]
    fn the_land_and_the_sky_of_the_pack_are_read() {
        // a thunderclap hushes the birds
        let day = Env { habitat: habitat("minecraft:forest"), sun: 1.0, ..Env::default() };
        assert!(Env { startle: 1.0, ..day }.birds() < 0.2 * day.birds());
        // a swamp's fireflies are out at dusk; midges dance over still water
        let dusk = Env { habitat: habitat("minecraft:swamp"), sun: 0.3, dusk: 1.0, still: 1.0, ..Env::default() };
        assert!(dusk.fireflies() > 0.6, "{}", dusk.fireflies());
        assert!(dusk.gnats() > 0.5, "{}", dusk.gnats());
        // the desert's dust and shimmer, from the map's aridity even where the biome says otherwise
        let arid = Env { habitat: habitat("minecraft:plains"), sun: 1.0, arid: 1.0, ..Env::default() };
        assert!(arid.dust() > 0.4 && arid.shimmer() > 0.9);
        assert!(Env { arid: 0.0, ..arid }.shimmer() < 0.2);
        // spindrift over the ice in a wind, not in a calm
        let ice = Env { habitat: habitat("minecraft:snowy_slopes"), ice: 1.0, wind_speed: 0.7, gust: 0.6, exposure: 0.8, ..Env::default() };
        assert!(ice.spindrift() > 0.8);
        assert!(Env { wind_speed: 0.1, ..ice }.spindrift() < 0.05);
        // Skies' wind: a gale is a gale, calm is calm, and it blows the way the sky says
        let (dir, speed) = sky_wind([0.0, 2.0], 20.0, 0.0, 0.0);
        assert!((dir[1] - 1.0).abs() < 1e-5 && speed > 0.99);
        assert!(sky_wind([1.0, 0.0], 1.0, 0.0, 0.0).1 < 0.1);
    }

    /// Every stream is heard at its bank, in the voice of its size, the louder the wider and the faster, and less
    /// the further off.
    #[test]
    fn every_stream_is_heard_by_its_size_and_flow() {
        use crate::rivers::{Water, stream_voices};
        let at = |width: f32, speed: f32, distance: f32| {
            stream_voices([Water { width, speed, dir: [1.0, 0.0], distance, spacing: 8.0 }]).levels()
        };
        let voice = |v: [f32; 3]| (0..3).max_by(|&a, &b| v[a].total_cmp(&v[b])).unwrap();
        // (a trickle, a stream, a river, a big one, on Ranges' widths: each in its own voice, plainly heard from its
        // bank)
        for (width, want) in [(1.0, 0), (3.2, 0), (4.65, 1), (5.0, 1), (7.0, 2), (11.0, 2)] {
            let v = at(width, 0.8, 4.0);
            assert_eq!(voice(v), want, "a stream {width} wide: {v:?}");
            assert!(v[want] > 0.3, "a stream {width} wide barely heard at its bank: {v:?}");
        }
        // (the bigger the louder within a voice, and the faster)
        assert!(at(3.2, 0.8, 4.0)[0] > at(1.0, 0.8, 4.0)[0]);
        assert!(at(5.0, 0.8, 4.0)[1] > at(4.0, 0.8, 4.0)[1]);
        assert!(at(6.0, 2.0, 4.0)[2] > at(6.0, 0.3, 4.0)[2] * 1.8);
        // (a brook is a few blocks' sound, a big river is heard far off)
        assert!(at(1.5, 0.8, 40.0)[0] < 0.1 * at(1.5, 0.8, 4.0)[0]);
        assert!(at(11.0, 0.8, 60.0)[2] > 0.3);
        // (the loudest of each size, and the way to it)
        let two = stream_voices([
            Water { width: 2.0, speed: 0.8, dir: [1.0, 0.0], distance: 30.0, spacing: 8.0 },
            Water { width: 2.0, speed: 0.8, dir: [0.0, 1.0], distance: 6.0, spacing: 8.0 },
        ]);
        assert_eq!(two.babble.dir, [0.0, 1.0]);
        // (heard into the env: at once, and a way kept while nothing is heard)
        let mut e = Env::default();
        e.hear_streams(&two, 1.0);
        assert_eq!((e.babble, e.babble_dir), (two.babble.level, [0.0, 1.0]));
        e.hear_streams(&crate::rivers::Voices::default(), 1.0);
        assert_eq!((e.babble, e.babble_dir), (0.0, [0.0, 1.0]));
    }
}
