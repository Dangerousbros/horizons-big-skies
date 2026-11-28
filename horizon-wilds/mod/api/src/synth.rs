//! The soundscape. Most of it is recorded (`bank.rs`, `sampler.rs`; the files and their credits in `data/sounds`):
//! the wind and a blizzard, waterfalls near and far, a big river, surf on rock, hot springs and a geyser, glacier
//! ice, rain on leaves and on rock, crickets, frogs, and each place's birds. Those are looped beds that never repeat
//! the same way and one-shots placed round the listener (a woodpecker, a crow, gulls, a calving glacier, a geyser's
//! burst). What has no recording yet is still made as it plays: the hiss of leaves in the wind and a cave's breath,
//! a brook's bubbles and a shore's washes, cicadas, owls, and drips in a cave. Every layer follows the `Scene` the
//! game gives it many times a second, so the sound moves with the player: under the trees, out on the ridge, into
//! the cave, without a seam.
//!
//! Nothing here touches the game or the sound card: `render` fills a buffer, and the tests and the preview tool
//! listen to it.
use crate::sampler::{Bed, Dice, Fire, Place, Play, Shots, air, ears};
use std::f32::consts::{PI, TAU};

/// What the listener stands in, each 0 to 1 unless said.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scene {
    /// The loudness of it all (the player's setting, the game's volume, a pause): 0 is silence.
    pub master: f32,
    pub wind: f32,
    /// The gust of the moment, from the same wind the plants bend to.
    pub gust: f32,
    /// Leaves to hiss in the wind.
    pub leaves: f32,
    /// High, open ground for the wind to moan over.
    pub howl: f32,
    /// A roof of rock: the open-air layers fall away, and what is left echoes.
    pub enclosed: f32,
    /// The listener's head is under water.
    pub underwater: f32,
    pub brook: f32,
    pub falls: f32,
    pub shore: f32,
    /// Where the water is: -1 hard left, 1 hard right.
    pub water_pan: f32,
    pub birds: f32,
    pub crickets: f32,
    pub cicadas: f32,
    pub frogs: f32,
    pub owls: f32,
    pub drips: f32,
    /// 0 frozen, 0.5 temperate, 1 scorching: the crickets keep time by it.
    pub temp: f32,
    /// Which birds sing here.
    pub birdsong: Birdsong,
    /// The listener's right-hand side in the world (x, z), a unit vector: sounds keep their place as the head turns.
    pub right: [f32; 2],

    // ---- heard through the pack's other mods (docs/modpack-synergy.md): 0 without them ----
    /// A big river's deep roar, and where it is (-1 left .. 1 right).
    pub river: f32,
    pub river_pan: f32,
    /// Surf booming on a cliffed coast, and where.
    pub surf: f32,
    pub surf_pan: f32,
    /// Hot springs and steam vents hissing and bubbling, and where.
    pub springs: f32,
    pub springs_pan: f32,
    /// A geyser's roar as it plays, and where.
    pub geyser: f32,
    pub geyser_pan: f32,
    /// Glacier ice creaking and cracking.
    pub creak: f32,
    /// Rain pattering on the leaves overhead, and ticking on bare rock and stone.
    pub patter_leaves: f32,
    pub patter_rock: f32,
    /// Snow driving on the wind (Big Skies' snow).
    pub blizzard: f32,
}

/// The cast of birds a place has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Birdsong {
    /// Tits, warblers, thrushes, a cuckoo now and then.
    #[default]
    Woodland,
    /// Sparrows and larks.
    Open,
    /// Crows, and little else.
    Northern,
    /// Whoops and long trills.
    Jungle,
    /// Gulls.
    Coast,
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
    fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
}

/// Pink noise (Paul Kellett's economy filter).
#[derive(Default)]
struct Pink([f32; 3]);
impl Pink {
    fn next(&mut self, white: f32) -> f32 {
        self.0[0] = 0.99765 * self.0[0] + white * 0.099_046;
        self.0[1] = 0.963 * self.0[1] + white * 0.296_516_4;
        self.0[2] = 0.57 * self.0[2] + white * 1.052_691_3;
        (self.0[0] + self.0[1] + self.0[2] + white * 0.1848) * 0.2
    }
}

/// A state-variable filter (the trapezoidal one): low, band and high at once, steady when its tuning moves.
#[derive(Default, Clone, Copy)]
struct Svf {
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}
impl Svf {
    fn tune(&mut self, hz: f32, q: f32, rate: f32) {
        let g = (PI * (hz / rate).clamp(0.0005, 0.45)).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    /// (low, band, high)
    fn run(&mut self, x: f32) -> (f32, f32, f32) {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, v1, x - self.k * v1 - v2)
    }
}

/// A bubble in running water: a short sine whose pitch rises as it dies.
#[derive(Default, Clone, Copy)]
struct Blip {
    phase: f32,
    step: f32,
    rise: f32,
    amp: f32,
    decay: f32,
    left: f32,
    right: f32,
}

#[derive(Default, Clone, Copy)]
struct Note {
    from: f32,
    to: f32,
    seconds: f32,
    gap: f32,
    vibrato: f32,
    amp: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Timbre {
    /// A whistle: a sine and a little of its octave.
    #[default]
    Whistle,
    /// An owl: a pure low note with breath round it.
    Hoot,
    /// A drop of water: struck, then gone.
    Drop,
}

/// A phrase being sung: an owl's, or a single drop.
#[derive(Clone, Copy, Default)]
struct Voice {
    on: bool,
    notes: [Note; 16],
    count: usize,
    index: usize,
    /// Seconds into the note being sung.
    at: f32,
    phase: f32,
    timbre: Timbre,
    gain: f32,
    /// Where it sings from (x, z), a unit vector, and how much of it goes to the echo.
    dir: [f32; 2],
    echo: f32,
    /// A far voice is duller: the low-pass it is heard through.
    dull: f32,
    held: f32,
}

/// A comb filter of the echo, with its own damping.
struct Comb {
    line: Vec<f32>,
    at: usize,
    damp: f32,
}
impl Comb {
    fn new(seconds: f32, rate: f32) -> Self {
        Self { line: vec![0.0; (seconds * rate) as usize + 1], at: 0, damp: 0.0 }
    }
    fn run(&mut self, x: f32, feedback: f32) -> f32 {
        let out = self.line[self.at];
        self.damp = out * 0.72 + self.damp * 0.28;
        self.line[self.at] = x + self.damp * feedback;
        self.at = (self.at + 1) % self.line.len();
        out
    }
}
struct Allpass {
    line: Vec<f32>,
    at: usize,
}
impl Allpass {
    fn new(seconds: f32, rate: f32) -> Self {
        Self { line: vec![0.0; (seconds * rate) as usize + 1], at: 0 }
    }
    fn run(&mut self, x: f32) -> f32 {
        let delayed = self.line[self.at];
        let out = delayed - 0.5 * x;
        self.line[self.at] = x + 0.5 * delayed;
        self.at = (self.at + 1) % self.line.len();
        out
    }
}

/// One side of the echo: four combs side by side, then two all-passes.
struct Echo {
    combs: [Comb; 4],
    passes: [Allpass; 2],
}
impl Echo {
    fn new(rate: f32, spread: f32) -> Self {
        let comb = |ms: f32| Comb::new((ms + spread) / 1000.0, rate);
        Self {
            combs: [comb(35.3), comb(36.7), comb(33.8), comb(32.2)],
            passes: [Allpass::new((5.0 + spread * 0.3) / 1000.0, rate), Allpass::new(0.0017, rate)],
        }
    }
    fn run(&mut self, x: f32, feedback: f32) -> f32 {
        let mut sum = 0.0;
        for comb in &mut self.combs {
            sum += comb.run(x, feedback);
        }
        let mut out = sum * 0.25;
        for pass in &mut self.passes {
            out = pass.run(out);
        }
        out
    }
}

/// Frames worked out at a time: the scene is followed, the filters tuned and new voices started once a block.
const BLOCK: usize = 64;
const BLIPS: usize = 20;
const VOICES: usize = 14;

pub struct Synth {
    rate: f32,
    rng: Rng,
    /// The scene as heard: it follows the scene given over a moment, so nothing steps.
    now: Scene,
    time: f64,
    // wind: the leaves' hiss and a cave's breath (the wind itself is recorded)
    leaves_high: [Svf; 2],
    leaves_band: [Svf; 2],
    cave: f32,
    cave_low: Svf,
    // water: a brook's bubbles and hiss, a shore's washes (falls are recorded)
    blips: [Blip; BLIPS],
    hiss_pink: Pink,
    hiss: Svf,
    wash_pink: [Pink; 2],
    wash: [Svf; 2],
    /// Seconds into the wave on the shore, and how long this one is.
    wave_at: f32,
    wave_every: f32,
    // insects: cicadas (crickets are recorded)
    cicada: [Svf; 2],
    /// Each cicada's swell: seconds into it, and its rise, hold, fall and rest.
    cicada_at: [f32; 2],
    cicada_shape: [[f32; 4]; 2],
    voices: [Voice; VOICES],
    echo: [Echo; 2],
    /// The last low-pass before the ear: wide open in the air, shut down under water.
    muffle: [f32; 2],
    left: [f32; BLOCK],
    right: [f32; BLOCK],
    send: [f32; BLOCK],
    sampled: Sampled,
}

// ---- the recorded layers ----------------------------------------------------------------------------------------

/// The beds, by the file each loops (`data/sounds`).
const BEDS: [&str; 20] = [
    "wind_alpine", "snow_blizzard", "falls_near", "falls_far", "river_big", "surf_rocky", "rain_leaves", "rain_rock",
    "spring_hiss", "spring_bubbles", "mud_bubbles", "geyser_roar", "ice_fractures", "crickets", "jungle_night",
    "frogs_marsh", "birds_ambient", "jungle_day", "taiga_quiet", "steppe_quiet",
];
const WIND: usize = 0;
const BLIZZARD: usize = 1;
const FALLS_NEAR: usize = 2;
const FALLS_FAR: usize = 3;
const RIVER: usize = 4;
const SURF: usize = 5;
const RAIN_LEAVES: usize = 6;
const RAIN_ROCK: usize = 7;
const SPRING_HISS: usize = 8;
const SPRING_BUBBLES: usize = 9;
const MUD: usize = 10;
const GEYSER: usize = 11;
const ICE: usize = 12;
const CRICKETS: usize = 13;
const JUNGLE_NIGHT: usize = 14;
const FROGS: usize = 15;
const BIRDS: usize = 16;
const JUNGLE_DAY: usize = 17;
const TAIGA: usize = 18;
const STEPPE: usize = 19;

/// The one-shots, by the takes each picks from (`gull` is `gull_1` .. `gull_7` and `gull_big_*`).
const POOLS: [&str; 6] = ["calving", "blowhole", "woodpecker", "crow", "egret", "gull"];
const CALVING: usize = 0;
const BLOWHOLE: usize = 1;
const WOODPECKER: usize = 2;
const CROW: usize = 3;
const EGRET: usize = 4;
const GULL: usize = 5;

/// The level each recorded layer plays at, full: the files are all one loudness (`tools/sounds.py`), so these are
/// the mix, set to the generated layers' balance they replace (the loudness test prints where each lands).
mod gain {
    pub const WIND: f32 = 1.95;
    pub const MOAN: f32 = 0.5;
    pub const BLIZZARD: f32 = 0.9;
    pub const FALLS: f32 = 1.06;
    pub const RIVER: f32 = 1.5;
    pub const SURF: f32 = 1.27;
    pub const RAIN_LEAVES: f32 = 0.3;
    pub const RAIN_ROCK: f32 = 0.12;
    pub const SPRING_HISS: f32 = 0.46;
    pub const SPRING_BUBBLES: f32 = 0.39;
    pub const MUD: f32 = 0.22;
    pub const GEYSER: f32 = 0.7;
    pub const BURST: f32 = 0.8;
    pub const ICE: f32 = 0.08;
    pub const CALVING: f32 = 0.5;
    pub const CRICKETS: f32 = 0.25;
    pub const FROGS: f32 = 0.13;
    pub const BIRDS: f32 = 0.15;
    pub const OPEN_BIRDS: f32 = 0.1;
    pub const STEPPE: f32 = 0.12;
    pub const TAIGA: f32 = 0.06;
    pub const JUNGLE: f32 = 0.25;
    pub const CALLS: f32 = 0.45;
    /// (a crow is loud and near: less of it)
    pub const CROWS: f32 = 0.26;
}

/// One sound's takes, and the last played (never the same twice running).
#[derive(Clone, Copy, Default)]
struct Pool {
    ids: [u16; 12],
    n: u8,
    last: u8,
}

impl Pool {
    fn pick(&mut self, dice: &mut Dice) -> Option<u16> {
        match self.n {
            0 => None,
            1 => Some(self.ids[0]),
            n => {
                let mut k = (dice.next() % u32::from(n - 1)) as u8;
                if k >= self.last {
                    k += 1;
                }
                self.last = k;
                Some(self.ids[usize::from(k)])
            }
        }
    }
}

/// A geyser's eruption as heard: when its level climbs fast for its size it's going up, and when the climb levels
/// out the column is up, which is when the burst plays (at any distance: it's the climb that counts, not the level).
#[derive(Clone, Copy, Default)]
struct Onset {
    last: f32,
    rising: bool,
    /// Seconds before another burst may play.
    hold: f32,
}

struct Sampled {
    dice: Dice,
    /// Each bed's clip and each pool's takes, found once the bank is decoded.
    found: bool,
    beds: [Option<u16>; BEDS.len()],
    pools: [Pool; POOLS.len()],
    playing: [Bed; BEDS.len()],
    shots: Shots,
    /// The recordings' fade-in once they're decoded (0 to 1 over two seconds).
    ready: f32,
    /// Each bird cast's share (`Birdsong`'s order), following the place over a couple of seconds.
    cast: [f32; 5],
    /// Seconds to the next woodpecker, crow, gull, egret and calving.
    wait: [f32; 5],
    geyser: Onset,
    /// The geyser bursts played (for the tests).
    bursts: u32,
}

impl Sampled {
    fn new() -> Self {
        let mut dice = Dice(0x2545_F491);
        let wait = std::array::from_fn(|_| dice.range(0.5, 2.5));
        Self {
            dice,
            found: false,
            beds: [None; BEDS.len()],
            pools: [Pool::default(); POOLS.len()],
            playing: [Bed::default(); BEDS.len()],
            shots: Shots::default(),
            ready: 0.0,
            cast: [0.0; 5],
            wait,
            geyser: Onset::default(),
            bursts: 0,
        }
    }

    fn block(&mut self, now: &Scene, rate: f32, left: &mut [f32], right: &mut [f32], send: &mut [f32]) {
        let Some(bank) = crate::bank::ready() else {
            crate::bank::warm();
            return;
        };
        if !self.found {
            self.found = true;
            for (slot, name) in self.beds.iter_mut().zip(BEDS) {
                *slot = bank.find(name);
            }
            for (pool, name) in self.pools.iter_mut().zip(POOLS) {
                for id in bank.takes(name).take(pool.ids.len()) {
                    pool.ids[usize::from(pool.n)] = id;
                    pool.n += 1;
                }
                pool.last = pool.n;
            }
        }
        let dt = left.len() as f32 / rate;
        self.ready = (self.ready + dt / 2.0).min(1.0);
        let fade_in = self.ready * self.ready * (3.0 - 2.0 * self.ready);
        let open = 1.0 - now.enclosed;
        let echo = 0.2 * now.enclosed;
        let follow = 1.0 - (-dt / 2.0).exp();
        let cast_now = match now.birdsong {
            Birdsong::Woodland => 0,
            Birdsong::Open => 1,
            Birdsong::Northern => 2,
            Birdsong::Jungle => 3,
            Birdsong::Coast => 4,
        };
        for (i, w) in self.cast.iter_mut().enumerate() {
            *w += (f32::from(u8::from(i == cast_now)) - *w) * follow;
        }
        let [woods, open_country, northern, jungle, coast] = self.cast;

        // ---- the beds: how loud each is now, and from where
        let mut plays = [Play { l: 0.0, r: 0.0, wide: true, air: 0.0, send: 0.0, pitch: 1.0 }; BEDS.len()];
        let around = |g: f32| Play { l: g * fade_in, r: g * fade_in, wide: true, air: 0.0, send: echo, pitch: 1.0 };
        // (from somewhere: `level` is how much of it reaches here, so the lower, the further and the duller)
        let from = |g: f32, pan: f32, level: f32| {
            let (l, r) = ears([pan, 0.0], [1.0, 0.0]);
            Play { l: g * l * fade_in, r: g * r * fade_in, wide: false, air: air(level), send: echo, pitch: 1.0 }
        };
        let gust = now.gust;
        let wind = now.wind.powf(1.5) * (0.3 + 0.7 * gust) * gain::WIND + now.howl * now.wind * now.wind * gust * gain::MOAN;
        plays[WIND] = Play { pitch: 0.94 + 0.12 * gust, ..around(wind * (0.25 + 0.75 * open)) };
        plays[BLIZZARD] = Play { pitch: 0.96 + 0.08 * gust, ..around(now.blizzard * gain::BLIZZARD * (0.25 + 0.75 * open)) };
        let water_open = 0.35 + 0.65 * open;
        let falls = now.falls.powf(1.1) * gain::FALLS * water_open;
        let near = smooth(0.25, 0.7, now.falls);
        plays[FALLS_NEAR] = Play { air: 0.0, ..from(falls * near, now.water_pan, now.falls) };
        plays[FALLS_FAR] = from(falls * (1.0 - near), now.water_pan, now.falls);
        plays[RIVER] = from(now.river * gain::RIVER * (0.4 + 0.6 * open), now.river_pan, now.river);
        plays[SURF] = from(now.surf * gain::SURF * (0.45 + 0.55 * open), now.surf_pan, now.surf);
        plays[RAIN_LEAVES] = around(now.patter_leaves * gain::RAIN_LEAVES * open);
        plays[RAIN_ROCK] = around(now.patter_rock * gain::RAIN_ROCK * open);
        let hot = now.springs * (0.5 + 0.5 * open);
        plays[SPRING_HISS] = from(hot * gain::SPRING_HISS, now.springs_pan, now.springs);
        plays[SPRING_BUBBLES] = from(hot * gain::SPRING_BUBBLES, now.springs_pan, now.springs);
        plays[MUD] = from(hot * gain::MUD, now.springs_pan, now.springs);
        plays[GEYSER] = from(now.geyser * gain::GEYSER * (0.45 + 0.55 * open), now.geyser_pan, now.geyser.max(0.3));
        plays[ICE] = around(now.creak * gain::ICE);
        // (crickets keep time by the warmth: a warm night's chirp is quicker, and a little higher)
        let crickets = now.crickets * gain::CRICKETS * open;
        plays[CRICKETS] = Play { pitch: 0.88 + 0.24 * now.temp, ..around(crickets * (1.0 - jungle)) };
        plays[JUNGLE_NIGHT] = around(crickets * jungle);
        plays[FROGS] = around(now.frogs * gain::FROGS * open);
        let birds = now.birds * open;
        plays[BIRDS] = around(birds * (gain::BIRDS * woods + gain::OPEN_BIRDS * open_country));
        plays[STEPPE] = around(birds * gain::STEPPE * open_country);
        plays[TAIGA] = around(birds * gain::TAIGA * northern);
        plays[JUNGLE_DAY] = around(birds * gain::JUNGLE * jungle);
        for ((bed, clip), play) in self.playing.iter_mut().zip(self.beds).zip(plays) {
            if let Some(clip) = clip {
                bed.add(&bank.clips[usize::from(clip)], rate, play, &mut self.dice, left, right, send);
            }
        }

        // ---- the one-shots: the place's calls, a glacier calving, a geyser's burst
        let calls = [
            (WOODPECKER, birds * woods, (14.0, 40.0)),
            (CROW, birds * northern, (7.0, 22.0)),
            (GULL, birds * coast, (1.5, 6.0)),
            (EGRET, birds * coast, (25.0, 70.0)),
            (CALVING, now.creak, (25.0, 70.0)),
        ];
        for (k, (pool, level, (a, b))) in calls.into_iter().enumerate() {
            if level < 0.01 {
                continue;
            }
            self.wait[k] -= dt;
            if self.wait[k] > 0.0 {
                continue;
            }
            self.wait[k] = self.dice.range(a, b) / level.max(0.3);
            let Some(clip) = self.pools[pool].pick(&mut self.dice) else { continue };
            // (somewhere round about: further is quieter and duller)
            let angle = self.dice.unit() * TAU;
            let (distance, base, send) = match pool {
                CALVING => (self.dice.range(80.0, 300.0), gain::CALVING, 0.4),
                CROW => (self.dice.range(8.0, 50.0), gain::CROWS, 0.15),
                _ => (self.dice.range(8.0, 50.0), gain::CALLS, 0.15),
            };
            let reach = 1.0 / (1.0 + (distance / if pool == CALVING { 150.0 } else { 20.0 }).powi(2));
            let fire = Fire {
                clip,
                pitch: self.dice.range(0.93, 1.07),
                // (plus or minus 3 dB)
                gain: base * level.min(1.0) * reach.sqrt() * self.dice.range(0.71, 1.41) * fade_in,
                place: Place::World([angle.cos(), angle.sin()]),
                air: air(reach),
                send: send + echo,
            };
            self.shots.fire(&bank.clips, rate, fire);
        }
        let g = now.geyser;
        let onset = &mut self.geyser;
        onset.hold -= dt;
        let climb = (g - onset.last) / dt / g.max(0.02);
        if !onset.rising && g > 0.005 && climb > 1.0 {
            onset.rising = true;
        }
        if onset.rising && climb < 0.3 {
            onset.rising = false;
            if onset.hold <= 0.0 {
                onset.hold = 10.0;
                if let Some(clip) = self.pools[BLOWHOLE].pick(&mut self.dice) {
                    let fire = Fire {
                        clip,
                        pitch: self.dice.range(0.92, 1.04),
                        gain: g * gain::BURST * (0.45 + 0.55 * open) * fade_in,
                        place: Place::Pan(now.geyser_pan),
                        air: air(g.max(0.3)),
                        send: echo,
                    };
                    self.shots.fire(&bank.clips, rate, fire);
                    self.bursts += 1;
                }
            }
        }
        onset.last = g;
        self.shots.add(&bank.clips, now.right, open, left, right, send);
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Synth {
    pub fn new(rate: f32) -> Self {
        // (the recordings decode while the stream opens)
        crate::bank::warm();
        let rng = Rng(0x9E37_79B9);
        Self {
            rate,
            now: Scene { right: [1.0, 0.0], ..Scene::default() },
            time: 0.0,
            leaves_high: Default::default(),
            leaves_band: Default::default(),
            cave: 0.0,
            cave_low: Svf::default(),
            blips: [Blip::default(); BLIPS],
            hiss_pink: Pink::default(),
            hiss: Svf::default(),
            wash_pink: Default::default(),
            wash: Default::default(),
            wave_at: 0.0,
            wave_every: 6.0,
            cicada: Default::default(),
            cicada_at: [0.0, 4.0],
            cicada_shape: [[2.5, 6.0, 2.0, 5.0], [3.0, 8.0, 2.5, 7.0]],
            voices: [Voice::default(); VOICES],
            echo: [Echo::new(rate, 0.0), Echo::new(rate, 0.9)],
            muffle: [0.0; 2],
            left: [0.0; BLOCK],
            right: [0.0; BLOCK],
            send: [0.0; BLOCK],
            sampled: Sampled::new(),
            rng,
        }
    }

    /// Fills `out` (left and right by turns) with the next of the soundscape, heading for `scene`.
    pub fn render(&mut self, scene: &Scene, out: &mut [f32]) {
        for chunk in out.chunks_mut(BLOCK * 2) {
            let frames = chunk.len() / 2;
            self.block(scene, frames);
            for (i, frame) in chunk.chunks_exact_mut(2).enumerate() {
                frame[0] = self.left[i];
                frame[1] = self.right[i];
            }
        }
    }

    fn follow(&mut self, scene: &Scene, dt: f32) {
        let k = 1.0 - (-dt / 0.35).exp();
        let n = &mut self.now;
        for (now, to) in [
            (&mut n.wind, scene.wind),
            (&mut n.leaves, scene.leaves),
            (&mut n.howl, scene.howl),
            (&mut n.enclosed, scene.enclosed),
            (&mut n.brook, scene.brook),
            (&mut n.falls, scene.falls),
            (&mut n.shore, scene.shore),
            (&mut n.water_pan, scene.water_pan),
            (&mut n.birds, scene.birds),
            (&mut n.crickets, scene.crickets),
            (&mut n.cicadas, scene.cicadas),
            (&mut n.frogs, scene.frogs),
            (&mut n.owls, scene.owls),
            (&mut n.drips, scene.drips),
            (&mut n.temp, scene.temp),
            (&mut n.river, scene.river),
            (&mut n.river_pan, scene.river_pan),
            (&mut n.surf, scene.surf),
            (&mut n.surf_pan, scene.surf_pan),
            (&mut n.springs, scene.springs),
            (&mut n.springs_pan, scene.springs_pan),
            (&mut n.geyser_pan, scene.geyser_pan),
            (&mut n.creak, scene.creak),
            (&mut n.patter_leaves, scene.patter_leaves),
            (&mut n.patter_rock, scene.patter_rock),
            (&mut n.blizzard, scene.blizzard),
        ] {
            *now += (to - *now) * k;
        }
        // (quicker: a pause, a dive, a gust)
        let quick = 1.0 - (-dt / 0.08).exp();
        n.master += (scene.master - n.master) * quick;
        n.underwater += (scene.underwater - n.underwater) * quick;
        n.gust += (scene.gust - n.gust) * quick;
        n.geyser += (scene.geyser - n.geyser) * quick;
        n.birdsong = scene.birdsong;
        n.right = scene.right;
    }

    fn block(&mut self, scene: &Scene, frames: usize) {
        let rate = self.rate;
        let dt = frames as f32 / rate;
        self.follow(scene, dt);
        self.time += f64::from(dt);
        let now = self.now;
        self.left[..frames].fill(0.0);
        self.right[..frames].fill(0.0);
        self.send[..frames].fill(0.0);
        if now.master < 0.0005 && scene.master <= 0.0 {
            // silent: nothing to work out (the echo's tail is let go)
            return;
        }
        let open = 1.0 - now.enclosed;
        let gust = now.gust;

        // ---- wind: a hiss in the leaves, a low breath in a cave (the wind's own roar and moan are recorded)
        let hiss = now.leaves * now.wind.powf(1.2) * (0.12 + 0.88 * gust * gust) * 0.3 * open;
        let breath = now.enclosed * 0.11 * (0.75 + 0.25 * (self.time as f32 * 0.8).sin());
        for side in 0..2 {
            let offset = side as f32 * 40.0;
            self.leaves_high[side].tune(2200.0, 0.5, rate);
            self.leaves_band[side].tune(5000.0 + offset * 8.0 + 1600.0 * gust, 0.7, rate);
        }
        self.cave_low.tune(95.0, 0.7, rate);
        for i in 0..frames {
            if hiss > 0.0005 {
                for side in 0..2 {
                    let (_, _, high) = self.leaves_high[side].run(self.rng.signed());
                    let (_, leaf, _) = self.leaves_band[side].run(high);
                    let s = leaf * hiss * 0.5;
                    if side == 0 { self.left[i] += s } else { self.right[i] += s }
                }
            }
            if breath > 0.0005 {
                self.cave = self.cave * 0.995 + self.rng.signed() * 0.05;
                let (low, _, _) = self.cave_low.run(self.cave);
                self.left[i] += low * breath;
                self.right[i] += low * breath;
                self.send[i] += low * breath * 0.3;
            }
        }

        // ---- water: bubbles for a brook, slow washes for a shore (a fall is recorded)
        let water_ears = ears([now.water_pan, 0.0], [1.0, 0.0]);
        let running = now.brook.min(1.0);
        if running > 0.003 {
            let births = running * 70.0 * dt;
            let mut owed = births.floor() as u32 + u32::from(self.rng.unit() < births.fract());
            for blip in &mut self.blips {
                if owed == 0 {
                    break;
                }
                if blip.amp < 0.0008 {
                    owed -= 1;
                    let hz = 380.0 * 2f32.powf(self.rng.unit() * 3.1);
                    let seconds = self.rng.range(0.012, 0.05);
                    let side = self.rng.signed() * 0.5;
                    *blip = Blip {
                        phase: 0.0,
                        step: hz / rate,
                        rise: 1.0 + self.rng.range(0.25, 1.1) / (seconds * 3.0 * rate),
                        amp: self.rng.range(0.03, 0.09) * (900.0 / hz).sqrt().min(1.6),
                        decay: (-1.0 / (seconds * rate)).exp(),
                        left: (water_ears.0 * (1.0 - side)).clamp(0.0, 1.2),
                        right: (water_ears.1 * (1.0 + side)).clamp(0.0, 1.2),
                    };
                }
            }
        }
        self.hiss.tune(1500.0, 0.5, rate);
        let brook_hiss = now.brook * 0.09;
        let water_open = 0.35 + 0.65 * open;
        for i in 0..frames {
            let mut l = 0.0;
            let mut r = 0.0;
            for blip in &mut self.blips {
                if blip.amp < 0.0008 {
                    continue;
                }
                let s = (blip.phase * TAU).sin() * blip.amp;
                blip.phase = (blip.phase + blip.step).fract();
                blip.step *= blip.rise;
                blip.amp *= blip.decay;
                l += s * blip.left;
                r += s * blip.right;
            }
            if brook_hiss > 0.0005 {
                let (_, band, _) = self.hiss.run(self.hiss_pink.next(self.rng.signed()));
                l += band * brook_hiss * water_ears.0;
                r += band * brook_hiss * water_ears.1;
            }
            self.left[i] += l * running.sqrt() * water_open;
            self.right[i] += r * running.sqrt() * water_open;
            self.send[i] += (l + r) * 0.2 * now.enclosed;
        }
        if now.shore > 0.003 {
            self.wave_at += dt;
            if self.wave_at > self.wave_every {
                self.wave_at = 0.0;
                self.wave_every = self.rng.range(5.0, 8.5);
            }
            // (it runs up the sand in a second and a half and drains back over three)
            let t = self.wave_at;
            let swell = if t < 1.5 { (t / 1.5) * (t / 1.5) * (3.0 - 2.0 * t / 1.5) } else { (-(t - 1.5) / 1.6).exp() };
            let gain = now.shore * (0.022 + 0.19 * swell) * water_open;
            for side in 0..2 {
                self.wash[side].tune(320.0 + 1500.0 * swell + side as f32 * 70.0, 0.5, rate);
            }
            for i in 0..frames {
                for side in 0..2 {
                    let pink = self.wash_pink[side].next(self.rng.signed());
                    let (low, _, _) = self.wash[side].run(pink);
                    let ear = if side == 0 { water_ears.0 } else { water_ears.1 };
                    let s = low * gain * (0.5 + 0.7 * ear) * 2.0;
                    if side == 0 { self.left[i] += s } else { self.right[i] += s }
                }
            }
        }

        // ---- the recorded layers: wind, falls, the pack's big water, hot ground, ice and rain, crickets, frogs, birds
        self.sampled.block(&now, rate, &mut self.left[..frames], &mut self.right[..frames], &mut self.send[..frames]);

        // ---- insects: cicadas in the heat of the day (crickets are recorded)
        if now.cicadas > 0.003 {
            for side in 0..2 {
                self.cicada_at[side] += dt;
                let [rise, hold, fall, rest] = self.cicada_shape[side];
                let t = self.cicada_at[side];
                let swell = if t < rise {
                    t / rise
                } else if t < rise + hold {
                    1.0
                } else if t < rise + hold + fall {
                    1.0 - (t - rise - hold) / fall
                } else {
                    0.0
                };
                if t > rise + hold + fall + rest {
                    self.cicada_at[side] = 0.0;
                    self.cicada_shape[side] = [self.rng.range(2.0, 3.5), self.rng.range(4.0, 9.0), self.rng.range(1.5, 3.0), self.rng.range(2.0, 9.0)];
                }
                let gain = now.cicadas * swell * swell * 0.055 * open;
                if gain < 0.0003 {
                    continue;
                }
                self.cicada[side].tune(5900.0 + side as f32 * 700.0, 5.0, rate);
                let rattle = 92.0 + side as f32 * 11.0;
                let at = self.time as f32;
                for i in 0..frames {
                    let (_, band, _) = self.cicada[side].run(self.rng.signed());
                    let chop = ((at + i as f32 / rate) * rattle * TAU).sin();
                    let s = band * gain * (0.5 + 0.5 * chop.signum() * chop.abs().sqrt());
                    // (each a little to one side)
                    if side == 0 {
                        self.left[i] += s;
                        self.right[i] += s * 0.4;
                    } else {
                        self.left[i] += s * 0.4;
                        self.right[i] += s;
                    }
                }
            }
        }

        // ---- voices: new phrases as the place calls for them, then every one that is singing
        let start = |rng: &mut Rng, voices: &mut [Voice; VOICES], per_second: f32, make: &dyn Fn(&mut Rng) -> Voice| {
            if per_second > 0.0 && rng.unit() < per_second * dt {
                if let Some(slot) = voices.iter_mut().find(|v| !v.on) {
                    *slot = make(rng);
                }
            }
        };
        start(&mut self.rng, &mut self.voices, 0.04 * now.owls, &owl);
        start(&mut self.rng, &mut self.voices, 0.4 * now.drips, &drop);
        let woods = (0.1 + 0.25 * now.leaves).min(0.35);
        for voice in &mut self.voices {
            if !voice.on {
                continue;
            }
            let (l, r) = ears(voice.dir, now.right);
            for i in 0..frames {
                let note = voice.notes[voice.index];
                if voice.at >= note.seconds + note.gap {
                    voice.at = 0.0;
                    voice.index += 1;
                    if voice.index >= voice.count {
                        voice.on = false;
                        break;
                    }
                    continue;
                }
                let t = voice.at;
                voice.at += 1.0 / rate;
                let mut s = 0.0;
                if t < note.seconds {
                    let u = t / note.seconds;
                    let hz = note.from * (note.to / note.from).powf(u) * (1.0 + note.vibrato * (t * 24.0 * TAU).sin());
                    voice.phase = (voice.phase + hz / rate).fract();
                    let p = voice.phase * TAU;
                    let shape = match voice.timbre {
                        Timbre::Drop => (-u * 5.0).exp() * (u * 40.0).min(1.0),
                        Timbre::Hoot => (u / 0.25).min(1.0) * ((1.0 - u) / 0.4).min(1.0),
                        _ => (u / 0.15).min(1.0) * ((1.0 - u) / 0.3).min(1.0),
                    };
                    let tone = match voice.timbre {
                        Timbre::Whistle | Timbre::Drop => p.sin() + 0.18 * (2.0 * p).sin(),
                        Timbre::Hoot => p.sin() + 0.08 * (2.0 * p).sin() + 0.05 * self.rng.signed(),
                    };
                    s = tone * shape * shape * note.amp * voice.gain;
                }
                voice.held += (s - voice.held) * voice.dull;
                let heard = voice.held * open;
                self.left[i] += heard * l;
                self.right[i] += heard * r;
                self.send[i] += heard * (voice.echo + woods);
            }
        }
        // (a drop in a cave is heard in the cave)
        // ---- the echo, the last low-pass, and the loudness of it all
        let wet = 0.12 + 0.55 * now.enclosed;
        let feedback = 0.62 + 0.24 * now.enclosed;
        let cutoff = lerp(16_000.0, 650.0, now.underwater).min(rate * 0.45);
        let pole = 1.0 - (-TAU * cutoff / rate).exp();
        let master = now.master * lerp(1.0, 0.6, now.underwater);
        for i in 0..frames {
            let input = self.send[i] + (self.left[i] + self.right[i]) * 0.15 * now.enclosed;
            let l = self.left[i] + self.echo[0].run(input, feedback) * wet;
            let r = self.right[i] + self.echo[1].run(input, feedback) * wet;
            self.muffle[0] += (l - self.muffle[0]) * pole;
            self.muffle[1] += (r - self.muffle[1]) * pole;
            // (never past full scale, however much sings at once)
            let soft = |x: f32| x / (1.0 + x.abs());
            self.left[i] = soft(self.muffle[0] * master * 1.6);
            self.right[i] = soft(self.muffle[1] * master * 1.6);
        }
    }
}

// ---- who sings what ---------------------------------------------------------------------------------------------

fn voice(rng: &mut Rng, timbre: Timbre, notes: &[Note], near: f32, far: f32) -> Voice {
    let angle = rng.unit() * TAU;
    // how far off it is, in blocks: quieter and duller with distance
    let distance = rng.range(near, far);
    let mut v = Voice {
        on: true,
        count: notes.len().min(16),
        timbre,
        gain: 1.0 / (1.0 + distance / 7.0),
        dir: [angle.cos(), angle.sin()],
        echo: (distance / 60.0).min(0.5),
        dull: (1.0 - distance / 70.0).clamp(0.25, 1.0),
        ..Voice::default()
    };
    v.notes[..v.count].copy_from_slice(&notes[..v.count]);
    v
}

fn note(from: f32, to: f32, seconds: f32, gap: f32) -> Note {
    Note { from, to, seconds, gap, vibrato: 0.0, amp: 0.2 }
}

fn owl(rng: &mut Rng) -> Voice {
    let hz = rng.range(320.0, 370.0);
    let hoot = |seconds: f32, gap: f32| Note { amp: 0.5, ..note(hz, hz * 0.96, seconds, gap) };
    voice(rng, Timbre::Hoot, &[hoot(0.3, 0.14), hoot(0.15, 0.07), hoot(0.15, 0.32), hoot(0.5, 0.0)], 14.0, 50.0)
}

fn drop(rng: &mut Rng) -> Voice {
    let hz = rng.range(1300.0, 2700.0);
    let mut v = voice(rng, Timbre::Drop, &[Note { amp: 0.35, ..note(hz, hz * 0.72, 0.07, 0.0) }], 3.0, 18.0);
    v.echo = 0.6;
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(scene: &Scene, seconds: f32) -> Vec<f32> {
        crate::bank::get();
        let mut synth = Synth::new(48_000.0);
        let mut out = vec![0.0; (seconds * 48_000.0) as usize * 2];
        synth.render(scene, &mut out);
        out
    }
    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
    }
    fn forest() -> Scene {
        Scene { master: 1.0, wind: 0.35, gust: 0.5, leaves: 0.8, birds: 1.0, temp: 0.5, right: [1.0, 0.0], ..Scene::default() }
    }

    #[test]
    fn silence_when_the_master_is_down() {
        let out = play(&Scene { master: 0.0, ..forest() }, 2.0);
        assert!(out.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn a_forest_is_heard_and_never_clips() {
        let out = play(&forest(), 12.0);
        let level = rms(&out[48_000 * 2..]);
        assert!(level > 0.003 && level < 0.2, "{level}");
        assert!(out.iter().all(|s| s.is_finite() && s.abs() < 1.0));
    }

    #[test]
    fn everything_at_once_still_fits() {
        let all = Scene {
            master: 1.0, wind: 1.0, gust: 1.0, leaves: 1.0, howl: 1.0, enclosed: 0.5, brook: 1.0, falls: 1.0, shore: 1.0,
            birds: 1.6, crickets: 1.0, cicadas: 1.0, frogs: 1.0, owls: 1.0, drips: 1.0, temp: 1.0, right: [1.0, 0.0],
            ..Scene::default()
        };
        let out = play(&all, 10.0);
        assert!(out.iter().all(|s| s.is_finite() && s.abs() < 1.0));
    }

    #[test]
    fn each_layer_makes_a_sound_of_its_own() {
        let quiet = Scene { master: 1.0, temp: 0.6, right: [1.0, 0.0], ..Scene::default() };
        assert!(rms(&play(&quiet, 3.0)) < 1e-5);
        for (name, scene) in [
            ("wind", Scene { wind: 0.6, gust: 0.6, ..quiet }),
            ("leaves", Scene { wind: 0.6, gust: 0.8, leaves: 1.0, ..quiet }),
            ("blizzard", Scene { blizzard: 0.8, ..quiet }),
            ("brook", Scene { brook: 0.8, ..quiet }),
            ("falls", Scene { falls: 0.8, ..quiet }),
            ("falls far off", Scene { falls: 0.15, ..quiet }),
            ("shore", Scene { shore: 0.8, ..quiet }),
            ("crickets", Scene { crickets: 0.8, ..quiet }),
            ("crickets in the jungle", Scene { crickets: 0.8, birdsong: Birdsong::Jungle, ..quiet }),
            ("cicadas", Scene { cicadas: 0.8, ..quiet }),
            ("frogs", Scene { frogs: 0.8, ..quiet }),
            ("cave", Scene { enclosed: 1.0, drips: 1.0, ..quiet }),
            ("river", Scene { river: 0.8, ..quiet }),
            ("surf", Scene { surf: 0.8, ..quiet }),
            ("springs", Scene { springs: 0.8, ..quiet }),
            ("geyser", Scene { geyser: 0.8, ..quiet }),
            ("ice", Scene { creak: 1.0, ..quiet }),
            ("rain on leaves", Scene { patter_leaves: 0.8, ..quiet }),
            ("rain on rock", Scene { patter_rock: 0.8, ..quiet }),
            ("woodland birds", Scene { birds: 0.8, ..quiet }),
            ("open country's birds", Scene { birds: 0.8, birdsong: Birdsong::Open, ..quiet }),
            ("northern birds", Scene { birds: 0.8, birdsong: Birdsong::Northern, ..quiet }),
            ("jungle birds", Scene { birds: 0.8, birdsong: Birdsong::Jungle, ..quiet }),
            ("gulls", Scene { birds: 0.8, birdsong: Birdsong::Coast, ..quiet }),
        ] {
            let level = rms(&play(&scene, 8.0)[48_000 * 2..]);
            assert!(level > 0.0008, "{name}: {level}");
        }
    }

    /// Every layer sits among the others (docs/modpack-synergy.md). The pack's layers at full are each heard and none
    /// is louder than twice a waterfall up close; the recorded layers that replaced generated ones are within 4 dB
    /// of the level the generated one had (`was`, measured on it before it went); and everything at once still fits
    /// under full scale. `cargo test -- --nocapture` prints where each lands.
    #[test]
    fn the_pack_layers_are_balanced_with_the_rest() {
        let quiet = Scene { master: 1.0, temp: 0.6, right: [1.0, 0.0], ..Scene::default() };
        let level = |scene: Scene| rms(&play(&scene, 24.0)[48_000 * 4..]);
        let falls = level(Scene { falls: 1.0, ..quiet });
        let mut report = vec![("falls", falls, 0.0667)];
        // (`was` 0: a pack layer or a new one, held to the waterfall)
        for (name, scene, was) in [
            ("falls far off (0.3)", Scene { falls: 0.3, ..quiet }, 0.0182),
            ("river", Scene { river: 1.0, ..quiet }, 0.0),
            ("surf", Scene { surf: 1.0, ..quiet }, 0.0),
            ("springs", Scene { springs: 1.0, ..quiet }, 0.0),
            ("geyser", Scene { geyser: 1.0, ..quiet }, 0.0),
            ("ice", Scene { creak: 1.0, ..quiet }, 0.0),
            ("rain on leaves", Scene { patter_leaves: 1.0, ..quiet }, 0.0),
            ("rain on rock", Scene { patter_rock: 1.0, ..quiet }, 0.0),
            ("blizzard", Scene { blizzard: 1.0, ..quiet }, 0.0),
            ("wind (0.6, gusting 0.6)", Scene { wind: 0.6, gust: 0.6, ..quiet }, 0.0485),
            ("wind (full)", Scene { wind: 1.0, gust: 1.0, ..quiet }, 0.1247),
            ("wind on a ridge (full)", Scene { wind: 1.0, gust: 1.0, howl: 1.0, ..quiet }, 0.1569),
            ("crickets", Scene { crickets: 1.0, ..quiet }, 0.0228),
            ("frogs", Scene { frogs: 1.0, ..quiet }, 0.0123),
            ("birds, woodland", Scene { birds: 1.0, ..quiet }, 0.0158),
            ("birds, open", Scene { birds: 1.0, birdsong: Birdsong::Open, ..quiet }, 0.0113),
            ("birds, northern", Scene { birds: 1.0, birdsong: Birdsong::Northern, ..quiet }, 0.0109),
            ("birds, jungle", Scene { birds: 1.0, birdsong: Birdsong::Jungle, ..quiet }, 0.0208),
            ("birds, coast", Scene { birds: 1.0, birdsong: Birdsong::Coast, ..quiet }, 0.0209),
        ] {
            let l = level(scene);
            report.push((name, l, was));
            if was > 0.0 {
                let off = 20.0 * (l / was).log10();
                assert!(off.abs() < 4.0, "{name} {l}: {off:+.1} dB from the generated layer's {was}");
            } else {
                assert!(l > 0.05 * falls && l < 2.0 * falls, "{name} {l} against falls {falls}");
            }
        }
        for (name, l, was) in &report {
            let against = if *was > 0.0 { format!("  {:+.1} dB from the generated {was}", 20.0 * (l / was).log10()) } else { String::new() };
            println!("loudness (rms, full) {name:<26} {l:.4}  ({:5.1} dBFS){against}", 20.0 * l.log10());
        }
        let all = Scene {
            wind: 1.0, gust: 1.0, leaves: 1.0, howl: 1.0, falls: 1.0, brook: 1.0, birds: 1.0, crickets: 1.0, frogs: 1.0,
            river: 1.0, surf: 1.0, springs: 1.0, geyser: 1.0, creak: 1.0, patter_leaves: 1.0, patter_rock: 1.0,
            blizzard: 1.0, ..quiet
        };
        let out = play(&all, 10.0);
        let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        println!("everything at once: rms {:.4}, peak {peak:.3}", rms(&out[48_000 * 4..]));
        assert!(out.iter().all(|s| s.is_finite() && s.abs() < 1.0));
    }

    /// The geyser's burst plays once as its column goes up (the game's own block, through `geyser`), not while it
    /// plays on or rests.
    #[test]
    fn a_geyser_bursts_once_as_it_erupts() {
        crate::bank::get();
        let quiet = Scene { master: 1.0, temp: 0.6, right: [1.0, 0.0], ..Scene::default() };
        let mut synth = Synth::new(48_000.0);
        let run = |synth: &mut Synth, scene: Scene, seconds: usize| {
            let mut out = vec![0.0; 48_000 * 2];
            for _ in 0..seconds {
                synth.render(&scene, &mut out);
            }
        };
        let mut out = vec![0.0; 2 * 2400];
        run(&mut synth, quiet, 3);
        assert_eq!(synth.sampled.bursts, 0, "at rest");
        // (as `ranges::geyser` gives it: a climb over a second and a half, held while the block erupts)
        for step in 0..30 {
            let s = (step as f32 / 30.0).min(1.0);
            let scene = Scene { geyser: 0.4 * s * s * (3.0 - 2.0 * s), ..quiet };
            synth.render(&scene, &mut out);
        }
        run(&mut synth, Scene { geyser: 0.4, ..quiet }, 4);
        assert_eq!(synth.sampled.bursts, 1, "as it went up");
        run(&mut synth, Scene { geyser: 0.1, ..quiet }, 4);
        run(&mut synth, Scene { geyser: 0.0, ..quiet }, 4);
        assert_eq!(synth.sampled.bursts, 1, "as it fell back");
    }

    /// A sound from the right is louder on the right, and turning round puts it on the left.
    #[test]
    fn a_source_keeps_its_place_as_the_head_turns() {
        let energy = |out: &[f32], side: usize| out[48_000 * 4..].iter().skip(side).step_by(2).map(|s| s * s).sum::<f32>();
        let quiet = Scene { master: 1.0, temp: 0.6, right: [1.0, 0.0], ..Scene::default() };
        let right = play(&Scene { geyser: 0.8, geyser_pan: 1.0, ..quiet }, 8.0);
        assert!(energy(&right, 1) > 3.0 * energy(&right, 0), "the geyser on the right");
        let left = play(&Scene { geyser: 0.8, geyser_pan: -1.0, ..quiet }, 8.0);
        assert!(energy(&left, 0) > 3.0 * energy(&left, 1), "the geyser on the left");
    }

    /// Every shipped file decodes, the mix finds every one it plays, and NOTICE.md credits every one.
    #[test]
    fn every_recording_decodes_and_is_credited() {
        let bank = crate::bank::get();
        let notice = include_str!("../data/sounds/NOTICE.md");
        for clip in &bank.clips {
            assert!(clip.pcm.len() as f32 > 0.2 * clip.rate, "{} decoded", clip.name);
            assert!(clip.rate >= 22_050.0, "{} at {}", clip.name, clip.rate);
            assert!(notice.contains(&format!("`{}.ogg`", clip.name)), "{} in NOTICE.md", clip.name);
            assert!(clip.shot || clip.pcm.len() as f32 > 3.0 * clip.fade * clip.rate, "{}: long enough to loop", clip.name);
        }
        for name in BEDS {
            assert!(bank.find(name).is_some_and(|i| !bank.clips[usize::from(i)].shot), "the bed {name}");
        }
        for name in POOLS {
            assert!(bank.takes(name).count() > 0, "the one-shot {name}");
        }
    }

    #[test]
    fn under_water_is_duller_than_above() {
        let above = Scene { master: 1.0, brook: 1.0, right: [1.0, 0.0], ..Scene::default() };
        let below = Scene { underwater: 1.0, ..above };
        // (the energy in the difference of neighbouring samples: the treble)
        let treble = |out: &[f32]| out.windows(3).step_by(2).map(|w| (w[2] - w[0]).powi(2)).sum::<f32>();
        let (a, b) = (play(&above, 4.0), play(&below, 4.0));
        assert!(treble(&b[96_000..]) < 0.2 * treble(&a[96_000..]));
    }
}
