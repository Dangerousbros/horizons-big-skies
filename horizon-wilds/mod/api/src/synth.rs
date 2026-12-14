//! The soundscape, all of it recorded (`bank.rs`, `sampler.rs`; the files and their credits in `data/sounds`): looped
//! beds that never repeat the same way (wind, leaves and gusts, a blizzard, a cave's air, brooks and mountain
//! streams, streams babbling, rivers rushing and roaring by their width, falls near, far and big, a shore, surf on rock, hot springs and a geyser, glacier ice, rain on
//! leaves and on rock, a temperate night's crickets, frogs, a desert's still air and its sand on the wind, a
//! savanna's grass in the wind, its day and its dusk, and each place's birds) and one-shots placed round the listener
//! (woodpeckers, crows, gulls, egrets, ducks, larks, owls, a desert's hawk, a savanna's hornbills, guineafowl,
//! spurfowl and weavers, cicadas in bursts, crickets and katydids at night, drips in a cave, ice cracking and
//! calving, a geyser's burst). No bed with voices in it is under 45 s, and insects come in bursts with gaps: a
//! short loop of them is heard at once, and grates.
//! Every layer follows the `Scene` the game gives it many times a second, so the sound moves with the player: under
//! the trees, out on the ridge, into the cave, without a seam. What's left here is the mix: the layers' levels, the
//! echo of a cave, the muffle under water, and the loudness of it all.
//!
//! Nothing here touches the game or the sound card: `render` fills a buffer, and the tests and the preview tool
//! listen to it.
use crate::env::smoothstep;
use crate::sampler::{Bed, Dice, Fire, Place, Play, Shots, air, ears};
use std::f32::consts::TAU;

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
    /// The space round the listener (`room.rs`), for the echo (`Echoing::of`): its size (the mean free path, blocks;
    /// 0 not known), how open to the sky (0 to 1), how hard its walls (1 rock and ice, 0 earth and leaves).
    pub room_size: f32,
    pub room_open: f32,
    pub room_hard: f32,
    /// The listener's head is under water.
    pub underwater: f32,
    /// Running water the block scan hears (a brook; a mountain stream on high open ground).
    pub brook: f32,
    pub falls: f32,
    /// How big the fall is (0 a cascade, 1 a big one: the big waterfall's bed); how close (0 to 1: its splash
    /// heard, the near bed, however loud); and where (-1 hard left, 1 hard right).
    pub falls_big: f32,
    pub falls_close: f32,
    pub falls_pan: f32,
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
    /// The hour of the dawn chorus (0 to 1).
    pub dawn: f32,
    /// The hour of dusk (0 to 1).
    pub dusk: f32,
    /// Which birds sing here.
    pub birdsong: Birdsong,
    /// What cave it is, for a cave's own sound (by the biome where the player is): heard as much as `enclosed`.
    pub cave: Cave,
    /// The listener's right-hand side in the world (x, z), a unit vector: sounds keep their place as the head turns.
    pub right: [f32; 2],

    // ---- heard through the pack's other mods (docs/modpack-synergy.md): 0 without them ----
    /// The streams by their width (rivers.rs: Ranges' map, else what the blocks show): a small stream babbling, a mid
    /// river rushing, a big river's roar (the rush under it), each where it is (-1 left .. 1 right) and how far off
    /// (0 at its bank, 1 far: the further the duller); and how slow the water heard most runs (0 fast, 1 still: the
    /// slower the duller).
    pub babble: f32,
    pub babble_pan: f32,
    pub babble_far: f32,
    pub rush: f32,
    pub rush_pan: f32,
    pub rush_far: f32,
    pub river: f32,
    pub river_pan: f32,
    pub river_far: f32,
    pub stream_slow: f32,
    /// Running water under the rock by how much and how near (`Env::running`, 0 out under the sky): its rush.
    pub cave_water: f32,
    /// Surf booming on a cliffed coast, and where.
    pub surf: f32,
    pub surf_pan: f32,
    /// The sea in a storm (Big Skies' storm, or the game's thunder), by how stormy and how near the open sea: under the
    /// shore's own bed, and where the sea is.
    pub storm_surf: f32,
    pub storm_pan: f32,
    /// Hot springs and steam vents hissing and bubbling, and where.
    pub springs: f32,
    pub springs_pan: f32,
    /// A copper cave's steam vents hissing (`Env::grate_hiss`), and where.
    pub vent_hiss: f32,
    pub vent_pan: f32,
    /// The vents bursting (`Env::vent_burst`, 0 to 1): their hiss the louder and a little higher.
    pub vent_burst: f32,
    /// Slag (the copper caves' lava, slag.rs) heard, and where: a slow thick bubbling and a soft hiss.
    pub slag: f32,
    pub slag_pan: f32,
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
    /// Flying (0 on foot, 1 aloft), how high over the ground (0 near, 1 far above) and how fast through the air (0
    /// still, 1 at 40 blocks a second): the air rushing past by the speed, the place below faded by the height and
    /// dulled under it.
    pub flight: f32,
    pub aloft: f32,
    pub airspeed: f32,
}

/// What a cave sounds like: its air (the room tone, deeper the bigger and emptier), its drips (how high they ring,
/// how often, how much they echo), and its own sounds besides (mud bubbling, the ice cracking, a groan in the rock).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cave {
    /// A cave with no biome of its own.
    #[default]
    Plain = 0,
    /// Dripstone: drips everywhere.
    Drip = 1,
    /// Lush caves, vanilla's and Ranges' deep lush lake: soft, quick drips on leaves, the air muffled.
    Lush = 2,
    /// The deep dark: near silence, the air low and vast, a drip now and then echoing a long way.
    Dark = 3,
    /// Ranges' crystal halls: drips ringing high off the crystals, long echoes.
    Crystal = 4,
    /// Ranges' giant mushrooms: low, soft drips, mud bubbling.
    Mushroom = 5,
    /// Ranges' copper round a trial chamber: the air a little lower, a groan in the rock now and then.
    Copper = 6,
    /// Ranges' ice caverns: the ice creaking and cracking, high cold drips.
    Ice = 7,
    /// Ranges' cave rivers: the river's own water (the block scan's) over a quieter air.
    River = 8,
}

const CAVES: usize = 9;

/// A cave's sound (`Cave`): its air's loudness and pitch; its single drips' pitch, how much rarer (over 1) or more
/// often (under 1), and their echo; its drip beds (a cave's drips all round, on leaves, soft); mud bubbling; a
/// crystal ringing; metal groaning and dripping.
#[derive(Clone, Copy)]
struct CaveMix {
    air: f32,
    air_pitch: f32,
    drip_pitch: f32,
    drip_every: f32,
    drip_send: f32,
    drips_bed: f32,
    lush: f32,
    soft: f32,
    mud: f32,
    crystal: f32,
    metal: f32,
}

#[rustfmt::skip]
const CAVE_MIX: [CaveMix; CAVES] = {
    const fn mix(air: f32, air_pitch: f32, drip_pitch: f32, drip_every: f32, drip_send: f32, beds: [f32; 3], mud: f32, crystal: f32, metal: f32) -> CaveMix {
        CaveMix { air, air_pitch, drip_pitch, drip_every, drip_send, drips_bed: beds[0], lush: beds[1], soft: beds[2], mud, crystal, metal }
    }
    [
        //   air  pitch  drip  every  echo   beds: drips lush soft   mud  crystal metal
        mix(1.0,  1.0,  1.0,  1.0,  0.6,  [0.3, 0.0, 0.0],  0.0,  0.0,  0.0), // Plain
        mix(1.0,  1.0,  1.0,  0.75, 0.6,  [0.85, 0.0, 0.0], 0.0,  0.0,  0.0), // Drip
        mix(0.75, 1.0,  1.12, 0.7,  0.4,  [0.15, 0.8, 0.0], 0.0,  0.0,  0.0), // Lush
        mix(0.55, 0.72, 0.85, 2.5,  0.9,  [0.08, 0.0, 0.0], 0.0,  0.0,  0.0), // Dark
        mix(0.9,  1.08, 1.6,  0.9,  0.95, [0.45, 0.0, 0.0], 0.0,  1.0,  0.0), // Crystal
        mix(0.8,  0.92, 0.78, 0.8,  0.5,  [0.1, 0.0, 0.8],  0.35, 0.0,  0.0), // Mushroom
        // (James, RC3: "a tad too loud": its room tone, drips bed and metal 0.6 of what they were, -4.4 dB)
        mix(0.6,  0.85, 0.95, 1.3,  0.6,  [0.18, 0.0, 0.0], 0.0,  0.0,  0.6), // Copper
        mix(0.9,  1.05, 1.2,  1.4,  0.7,  [0.2, 0.0, 0.0],  0.0,  0.0,  0.0), // Ice
        mix(0.6,  1.0,  1.0,  1.6,  0.6,  [0.2, 0.0, 0.0],  0.0,  0.0,  0.0), // River
    ]
};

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
    /// Next to nothing: the still air, sand on the wind, a hawk or a crow far off now and then, a cricket at night.
    Desert,
    /// Grass in the wind, hornbills, guineafowl, spurfowl and weavers through the day, a chorus at dusk and dawn,
    /// cicadas in the heat in bursts, crickets and a katydid at night.
    Savanna,
}

/// A comb filter of the echo, its length gliding with the room (read between samples), with its own damping.
struct Comb {
    line: Vec<f32>,
    at: usize,
    damp: f32,
}
impl Comb {
    fn new(longest: f32, rate: f32) -> Self {
        Self { line: vec![0.0; (longest * rate) as usize + 2], at: 0, damp: 0.0 }
    }
    /// `len` in samples (under the line's), `dark` how much of the treble each pass soaks up (0 none).
    fn run(&mut self, x: f32, len: f32, feedback: f32, dark: f32) -> f32 {
        let n = self.line.len();
        let back = self.at as f32 + n as f32 - len;
        let i = back as usize;
        let f = back - i as f32;
        let out = self.line[i % n] * (1.0 - f) + self.line[(i + 1) % n] * f;
        self.damp = out * (1.0 - dark) + self.damp * dark;
        self.line[self.at] = x + self.damp * feedback;
        self.at = (self.at + 1) % n;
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

/// The combs' lengths in a room of scale 1 (ms; Schroeder and Moorer's, as Freeverb has them): a small cave's.
const COMBS_MS: [f32; 8] = [25.3, 26.9, 29.0, 30.7, 32.2, 33.8, 35.3, 36.7];
/// The longest a room scales them (a great cavern's).
const SCALE_MAX: f32 = 2.6;
/// The longest the first reflection waits (s).
const PRE_MAX: f32 = 0.07;

/// The echo's room, as heard: how long its combs are (1 a small cave's, `COMBS_MS`), how long its tail rings (s, to
/// -60 dB), how much treble each pass soaks up, how long the first reflection waits (s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Echoing {
    pub scale: f32,
    pub ring: f32,
    pub dark: f32,
    pub pre: f32,
}

impl Echoing {
    /// From the space round the listener (`Scene::room_*`, `room.rs`): the bigger the longer its combs and the longer
    /// it rings (a tunnel about half a second, a hall a second and a half, a great cavern near four); rock and ice
    /// ringing on, earth, moss and snow soaking it up sooner and duller; the more open to the sky, the less of a room
    /// (out on the land, a third of a second). With no room known (`room_size` 0), as the echo ever was: by `enclosed`.
    pub fn of(now: &Scene) -> Echoing {
        if now.room_size <= 0.0 {
            return Echoing { scale: 1.0, ring: lerp(0.5, 1.5, now.enclosed), dark: 0.28, pre: 0.0 };
        }
        let size = now.room_size.clamp(1.0, 96.0);
        let hard = now.room_hard.clamp(0.0, 1.0);
        let closed = (0.15 + 0.075 * size).min(4.2) * lerp(0.55, 1.0, hard);
        let ring = lerp(closed, 0.35, smooth(0.0, 0.4, now.room_open));
        Echoing {
            scale: (0.55 + size / 26.0).clamp(0.7, SCALE_MAX),
            ring,
            dark: lerp(0.55, 0.2, hard),
            pre: (size / 343.0 * 0.5).min(PRE_MAX) * (1.0 - smooth(0.0, 0.4, now.room_open)),
        }
    }
}

/// One side of the echo: eight combs side by side, then four all-passes.
struct Echo {
    combs: [Comb; 8],
    passes: [Allpass; 4],
    /// Each comb's length at scale 1 (samples).
    lens: [f32; 8],
}
impl Echo {
    fn new(rate: f32, spread: f32) -> Self {
        let ms = COMBS_MS.map(|ms| ms + spread);
        Self {
            combs: ms.map(|ms| Comb::new(ms * SCALE_MAX / 1000.0, rate)),
            passes: [12.6, 10.0, 7.7, 5.1].map(|ms: f32| Allpass::new((ms + spread * 0.3) / 1000.0, rate)),
            lens: ms.map(|ms| ms / 1000.0 * rate),
        }
    }
    /// Becomes a copy of `other` (its lines, where they are and what they hold): the tail goes on in this one.
    fn copy_from(&mut self, other: &Echo) {
        for (a, b) in self.combs.iter_mut().zip(&other.combs) {
            a.line.copy_from_slice(&b.line);
            (a.at, a.damp) = (b.at, b.damp);
        }
        for (a, b) in self.passes.iter_mut().zip(&other.passes) {
            a.line.copy_from_slice(&b.line);
            a.at = b.at;
        }
    }
    /// `feedback` each comb's, for its length (`Reverb::feedbacks`).
    fn run(&mut self, x: f32, scale: f32, feedback: &[f32; 8], dark: f32) -> f32 {
        let mut sum = 0.0;
        for ((comb, len), g) in self.combs.iter_mut().zip(self.lens).zip(feedback) {
            sum += comb.run(x, len * scale, *g, dark);
        }
        let mut out = sum * 0.125;
        for pass in &mut self.passes {
            out = pass.run(out);
        }
        out
    }
}

/// How far the room may drift from the combs' length before they are set again (`Reverb::glide`), and how long the
/// old combs and the new cross over (s).
const ROOM_STEP: f32 = 0.08;
const ROOM_FADE: f32 = 1.0;

/// The echo: the first reflection's wait, then a side of combs and all-passes for each ear, its room gliding (over
/// two and a half seconds: from a tunnel into a great cavern, the tail opens out without a step).
///
/// The combs' lengths never move while they ring: a delay that changes inside a loop bends the pitch of everything
/// going round it a little more each time, so a river's rush in a cavern, the room measured afresh as the player
/// walks, came out as tones forever sliding up or down (James at the deep cave river, RC2: "a weird whirring
/// Shepard's tone"). The room's size is followed by sets: when it has drifted ROOM_STEP from the length the combs
/// are at, a second set takes over at the new length, a copy of the first (its tail goes on), the two crossing over
/// ROOM_FADE. How long it rings and how dark follow smoothly, as they bend nothing.
pub(crate) struct Reverb {
    rate: f32,
    pre: Vec<f32>,
    at: usize,
    sides: [Echo; 2],
    /// The combs' length now (the room's scale they were set at), and their feedback for it.
    set: f32,
    /// The set taking over, its length, and how far through the crossing (0 to 1); None between.
    next: [Echo; 2],
    next_set: f32,
    fading: Option<f32>,
    next_feedback: [f32; 8],
    /// The room as heard now, gliding to the one given.
    pub(crate) now: Echoing,
    feedback: [f32; 8],
    /// The tests' only: the combs gliding with the room, as they did before RC2 (to hear what it was).
    #[cfg(test)]
    pub(crate) bending: bool,
}

impl Reverb {
    pub(crate) fn new(rate: f32) -> Self {
        let room = Echoing { scale: 1.0, ring: 0.5, dark: 0.28, pre: 0.0 };
        let mut r = Self {
            rate,
            pre: vec![0.0; (PRE_MAX * rate) as usize + 2],
            at: 0,
            sides: [Echo::new(rate, 0.0), Echo::new(rate, 0.9)],
            set: room.scale,
            next: [Echo::new(rate, 0.0), Echo::new(rate, 0.9)],
            next_set: room.scale,
            fading: None,
            next_feedback: [0.0; 8],
            now: room,
            feedback: [0.0; 8],
            #[cfg(test)]
            bending: false,
        };
        r.feedbacks();
        r
    }
    /// Each comb's feedback for the tail to fall 60 dB in `ring` seconds, at its length (both sets').
    fn feedbacks(&mut self) {
        let ring = self.now.ring.max(0.05);
        let lens = self.sides[0].lens;
        for (set, feedback) in [(self.set, &mut self.feedback), (self.next_set, &mut self.next_feedback)] {
            for (g, len) in feedback.iter_mut().zip(lens) {
                let seconds = len * set / self.rate;
                *g = 10f32.powf(-3.0 * seconds / ring).min(0.97);
            }
        }
    }
    /// Glide toward `to` over `dt` seconds (once a block).
    pub(crate) fn glide(&mut self, to: Echoing, dt: f32) {
        let k = 1.0 - (-dt / 2.5).exp();
        let n = &mut self.now;
        n.scale += (to.scale - n.scale) * k;
        n.ring += (to.ring - n.ring) * k;
        n.dark += (to.dark - n.dark) * k;
        n.pre += (to.pre - n.pre) * k;
        #[cfg(test)]
        if self.bending {
            (self.set, self.fading) = (n.scale, None);
        }
        // (the room has drifted from the combs' length: a new set at the new length, a copy of the old, takes over)
        if self.fading.is_none() && (n.scale / self.set - 1.0).abs() > ROOM_STEP {
            self.next_set = n.scale;
            let [a, b] = &mut self.next;
            a.copy_from(&self.sides[0]);
            b.copy_from(&self.sides[1]);
            self.fading = Some(0.0);
        }
        self.feedbacks();
    }
    /// One frame: the echo of `input` for each ear.
    pub(crate) fn run(&mut self, input: f32) -> [f32; 2] {
        let n = self.pre.len();
        self.pre[self.at] = input;
        let back = self.at as f32 + n as f32 - self.now.pre * self.rate;
        let i = back as usize;
        let f = back - i as f32;
        let x = self.pre[i % n] * (1.0 - f) + self.pre[(i + 1) % n] * f;
        self.at = (self.at + 1) % n;
        let dark = self.now.dark;
        let (set, feedback) = (self.set, self.feedback);
        let old = [self.sides[0].run(x, set, &feedback, dark), self.sides[1].run(x, set, &feedback, dark)];
        let Some(u) = self.fading else { return old };
        let (set, feedback) = (self.next_set, self.next_feedback);
        let new = [self.next[0].run(x, set, &feedback, dark), self.next[1].run(x, set, &feedback, dark)];
        let u = u + 1.0 / (ROOM_FADE * self.rate);
        let a = u.min(1.0) * std::f32::consts::FRAC_PI_2;
        let out = [old[0] * a.cos() + new[0] * a.sin(), old[1] * a.cos() + new[1] * a.sin()];
        if u >= 1.0 {
            std::mem::swap(&mut self.sides, &mut self.next);
            (self.set, self.feedback) = (self.next_set, self.next_feedback);
            self.fading = None;
        } else {
            self.fading = Some(u);
        }
        out
    }
}

/// Frames worked out at a time: the scene is followed and the beds' gains set once a block.
const BLOCK: usize = 64;
/// The limiter, there only near full scale: the soft edge (`x / (1 + |x|)`, the mix as it was tuned by ear) is left as
/// it is until it would pass LIMIT_OUT of full scale, and only then is the mix turned down, on that very frame, held
/// down while the peak lasts (LIMIT_HOLD) and let back up over LIMIT_RELEASE. So nothing that peaks under LIMIT_OUT
/// changes by a single sample, and nothing ever comes out over it.
const LIMIT_OUT: f32 = 0.9;
/// What goes into the soft edge to come out at LIMIT_OUT.
const LIMIT: f32 = LIMIT_OUT / (1.0 - LIMIT_OUT);
const LIMIT_HOLD: f32 = 0.003;
const LIMIT_RELEASE: f32 = 0.35;

pub struct Synth {
    rate: f32,
    /// The scene as heard: it follows the scene given over a moment, so nothing steps.
    now: Scene,
    echo: Reverb,
    /// The tests' only: no echo, the sounds as placed (`a_caves_drips_are_never_in_one_ear`).
    #[cfg(test)]
    dry: bool,
    /// The last low-pass before the ear: wide open in the air, shut down under water.
    muffle: [f32; 2],
    /// The limiter's gain now (1: nothing taken off): `LIMIT`.
    limit: f32,
    /// The lowest gain a recent peak asked for, and for how many frames more it holds (LIMIT_HOLD).
    hold: f32,
    hold_for: usize,
    hold_frames: usize,
    /// The tests' only: no limiter at all, to show it changes nothing below LIMIT_OUT.
    #[cfg(test)]
    unlimited: bool,
    left: [f32; BLOCK],
    right: [f32; BLOCK],
    send: [f32; BLOCK],
    sampled: Sampled,
}

// ---- the recorded layers ----------------------------------------------------------------------------------------

/// The beds, by the file each loops (`data/sounds`).
const BEDS: [&str; 42] = [
    "wind_alpine", "snow_blizzard", "falls_near", "falls_far", "river_roar", "surf_rocky", "rain_leaves", "rain_rock",
    "spring_hiss", "spring_bubbles", "mud_bubbles", "geyser_roar", "ice_fractures", "crickets", "jungle_night",
    "frogs_marsh", "desert_still", "jungle_day", "taiga_quiet", "steppe_quiet", "leaves_wind", "gusts_trees",
    "cave_air", "brook", "mountain_stream", "shore_lapping", "sand_hiss", "songbirds", "dawn_chorus", "savanna_grass",
    "savanna_day", "savanna_dusk",
    // (flying: the air rushing past, the wind's bed again higher by the speed, and the snow's hiss as the air's edge)
    "wind_alpine", "snow_blizzard",
    // (the sea in a storm, under the shore)
    "surf_storm",
    // (the streams by their width: a small one babbling, a mid river rushing; a big waterfall)
    "river_babble", "river_rush", "falls_big",
    // (the caves': drips all round in a big cave, drips on leaves in a lush one, soft drips under the giant
    // mushrooms, a river running through the rock)
    "cave_drips", "lush_drips", "soft_drips", "cave_river",
];
const WIND: usize = 0;
const BLIZZARD: usize = 1;
const FALLS_NEAR: usize = 2;
const FALLS_FAR: usize = 3;
/// A big river's roar.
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
const DESERT_STILL: usize = 16;
const JUNGLE_DAY: usize = 17;
const TAIGA: usize = 18;
const STEPPE: usize = 19;
const LEAVES: usize = 20;
const GUSTS: usize = 21;
const CAVE: usize = 22;
const BROOK: usize = 23;
const STREAM: usize = 24;
const SHORE: usize = 25;
const SAND: usize = 26;
const SONGBIRDS: usize = 27;
const DAWN: usize = 28;
const GRASS: usize = 29;
const SAVANNA_DAY: usize = 30;
const SAVANNA_DUSK: usize = 31;
const AIR_RUSH: usize = 32;
const AIR_HISS: usize = 33;
const STORM_SURF: usize = 34;
const BABBLE: usize = 35;
const RUSH: usize = 36;
const CAVE_DRIPS: usize = 38;
const LUSH_DRIPS: usize = 39;
const SOFT_DRIPS: usize = 40;
const CAVE_RIVER: usize = 41;
const FALLS_BIG: usize = 37;

/// The one-shots, by the takes each picks from (`gull` is `gull_1` .. `gull_7`, `gull_big_*` and `gull_harbour_*`,
/// `crow` the crow and `crow_call_*`, `drip` `drip_a_*` and `drip_b_*`, `cicada` `cicada_*` and `cicada_b_*`,
/// `hornbill` `hornbill_*` and `hornbill_b`).
const POOLS: [&str; 23] = [
    "calving", "blowhole", "woodpecker", "crow", "egret", "gull", "duck", "owl", "drip", "crack", "lark", "hawk",
    "desert_bird", "hornbill", "guineafowl", "spurfowl", "weaver", "cicada", "chirp", "katydid", "serengeti",
    // (the caves': a crystal ringing, metal groaning and dripping round the copper)
    "crystal", "metal",
];
const CALVING: usize = 0;
const BLOWHOLE: usize = 1;
const WOODPECKER: usize = 2;
const CROW: usize = 3;
const EGRET: usize = 4;
const GULL: usize = 5;
const DUCK: usize = 6;
const OWL: usize = 7;
const DRIP: usize = 8;
const CRACK: usize = 9;
const LARK: usize = 10;
const HAWK: usize = 11;
const DESERT_BIRD: usize = 12;
const HORNBILL: usize = 13;
const GUINEAFOWL: usize = 14;
const SPURFOWL: usize = 15;
const WEAVER: usize = 16;
const CICADA: usize = 17;
const CHIRP: usize = 18;
const KATYDID: usize = 19;
const SERENGETI: usize = 20;
const CRYSTAL: usize = 21;
const METAL: usize = 22;

/// A strong wind held down: 1 up to a fresh breeze (`wind` 0.35, about 6 m/s), easing to `gain::STRONG_FLOOR` by
/// 0.85 (about 15 m/s; a gale is 1). The same curve on flying's airspeed (1 at FULL_SPEED).
pub(crate) fn strong(x: f32) -> f32 {
    1.0 - (1.0 - gain::STRONG_FLOOR) * smoothstep(0.35, 0.85, x)
}

/// The level each recorded layer plays at, full: the files are all one loudness (`tools/sounds.py`), so these are
/// the mix, set to the generated layers' balance they replaced (the loudness test prints where each lands).
mod gain {
    pub const WIND: f32 = 1.72;
    pub const MOAN: f32 = 0.5;
    pub const LEAVES: f32 = 0.36;
    pub const GUSTS: f32 = 0.36;
    pub const BLIZZARD: f32 = 0.9;
    /// Flying: the rush at full speed about a gale's wind on the ground, the hiss over it.
    pub const AIR_RUSH: f32 = 1.3;
    pub const AIR_HISS: f32 = 0.55;
    /// How far a strong wind's beds (and flying's rush at speed) are held under the level above: James found the
    /// wind loud at 15 m/s (2026-12-03). 0.52 is -5.7 dB at 15 m/s and a gale, nothing in a light breeze (`strong`).
    pub const STRONG_FLOOR: f32 = 0.52;
    pub const CAVE: f32 = 0.32;
    pub const FALLS: f32 = 1.06;
    /// A big waterfall up close: a little over the falls'.
    pub const FALLS_BIG: f32 = 1.25;
    pub const BROOK: f32 = 0.7;
    /// The streams by their width (rivers.rs): a small one babbling as a brook does, a mid river's rush, a big
    /// river's roar about a waterfall's (the rush 6 dB under it).
    pub const BABBLE: f32 = 0.7;
    pub const RUSH: f32 = 1.0;
    pub const ROAR: f32 = 1.3;
    pub const SHORE: f32 = 2.1;
    pub const SURF: f32 = 1.06;
    /// The sea in a storm at its height, on the beach: a storm on the beach a little above a windy one, never harsh
    /// (the loudness test).
    pub const STORM_SURF: f32 = 0.85;
    pub const RAIN_LEAVES: f32 = 0.14;
    pub const RAIN_ROCK: f32 = 0.09;
    pub const SPRING_HISS: f32 = 0.46;
    /// A copper cave's steam vents, one at hand: about as loud as the cave's own sound round it (its room tone and
    /// its metal), one 27 blocks off far under it. (RC3: down 0.6 with the cave's own beds, -4.4 dB: `CAVE_MIX`)
    pub const VENT_HISS: f32 = 0.51;
    pub const SPRING_BUBBLES: f32 = 0.39;
    pub const MUD: f32 = 0.22;
    /// Slag at hand (`Scene::slag` 1): the mud's bubbling pitched down to a slow thick glop, and a soft hiss over
    /// it, both under a copper cave's vents.
    pub const SLAG: f32 = 0.3;
    pub const SLAG_HISS: f32 = 0.1;
    /// How much louder a vent bursting hisses (James 1.0: "more dramatic"): twice, +6 dB, at its height; and the
    /// geyser's roar, higher, as its rush (by how much the vent is heard: only near it is it loud). Between bursts the
    /// vents are as they were.
    pub const VENT_BURST: f32 = 1.0;
    pub const VENT_ROAR: f32 = 0.85;
    pub const GEYSER: f32 = 0.7;
    pub const BURST: f32 = 0.8;
    pub const ICE: f32 = 0.08;
    pub const CALVING: f32 = 0.5;
    pub const CRACK: f32 = 0.3;
    pub const CRICKETS: f32 = 0.25;
    /// A burst of cicadas, a cricket's chirping, a katydid (one-shots, each as loud at its peak as the old beds were
    /// all the time, so a burst stands out a little and then is gone).
    pub const CICADAS: f32 = 0.5;
    pub const CHIRPS: f32 = 0.35;
    pub const KATYDID: f32 = 0.3;
    /// A night on the Serengeti, now and then (a whole recording, far off).
    pub const SERENGETI: f32 = 0.16;
    pub const FROGS: f32 = 0.13;
    pub const SONGBIRDS: f32 = 0.15;
    /// Open country's larks and sparrows (one-shots now).
    pub const LARKS: f32 = 0.55;
    pub const STEPPE: f32 = 0.075;
    pub const TAIGA: f32 = 0.06;
    pub const JUNGLE: f32 = 0.25;
    /// The desert's still air, and its sand hissing in the wind.
    pub const DESERT_STILL: f32 = 0.07;
    pub const SAND: f32 = 0.42;
    /// The savanna's dry grass in the wind, its day, its dusk and dawn.
    pub const GRASS: f32 = 0.4;
    pub const SAVANNA_DAY: f32 = 0.12;
    pub const SAVANNA_DUSK: f32 = 0.14;
    /// A hawk or crow over the desert: far off, so the more of it at the source.
    pub const HAWK: f32 = 0.8;
    pub const CALLS: f32 = 0.45;
    /// (a crow is loud and near: less of it)
    pub const CROWS: f32 = 0.4;
    pub const OWLS: f32 = 0.31;
    pub const DRIPS: f32 = 0.09;
    /// The caves' drip beds (a cave's drips all round, on leaves, soft under the mushrooms): under the cave's air.
    pub const CAVE_DRIPS: f32 = 0.2;
    /// A river running through a cave, heard over the block scan's brook (the same water: the brook gives way to it).
    pub const CAVE_RIVER: f32 = 0.42;
    /// A river under the rock: its rush (the mid river's bed) and its roar where much runs close, of the open
    /// river's (the rock round it holds it in: as loud as a mid river at its bank, the roar under).
    pub const CAVE_RUSH: f32 = 0.9;
    pub const CAVE_ROAR: f32 = 0.45;
    /// A crystal ringing, metal groaning round copper: now and then, far off and echoing.
    pub const CRYSTAL: f32 = 0.09;
    pub const METAL: f32 = 0.12;
}

/// One sound's takes, and the last played (never the same twice running).
#[derive(Clone, Copy, Default)]
struct Pool {
    ids: [u16; 16],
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

/// The one-shots that come and go on their own: which pool, how much of it the place has, the wait between (s, at
/// full), how far off (blocks) and the distance its loudness halves at, its gain, and its echo send.
struct Call {
    pool: usize,
    level: f32,
    every: (f32, f32),
    far: (f32, f32),
    half: f32,
    gain: f32,
    send: f32,
    /// Its takes' pitch (1 as recorded; each take a little either way of it).
    pitch: f32,
    /// How far to one side it is ever heard (1 all the way; a cave's sounds less: `Place::Within`), and its attack
    /// softened over this long (s; 0 as recorded).
    width: f32,
    attack: f32,
}

const CALLS: usize = 24;

/// How far to one side a cave's one-shots are heard (`Place::Within`): one ear at most 1.6 times the other.
const CAVE_WIDTH: f32 = 0.35;
/// A cave's drip beds (and its room tone, and the mushrooms' mud) are one place, the same in both ears, not a wide
/// bed's two heads, one an ear (each drip in them was in one ear alone): the room's echo spreads them round.
const CAVE_WIDE: bool = false;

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
    cast: [f32; 7],
    /// Each cave's share of the cave's sound now, gliding to the one the listener is in.
    caves: [f32; CAVES],
    /// Seconds to each call's next.
    wait: [f32; CALLS],
    geyser: Onset,
    /// The geyser bursts played (for the tests).
    bursts: u32,
}

impl Sampled {
    fn new() -> Self {
        let mut dice = Dice(0x2545_F491);
        // (the caves' own, added after the rest: their first waits not drawn, so the others' are as ever)
        let wait = std::array::from_fn(|k| if k < 21 { dice.range(0.5, 2.5) } else { 2.0 });
        Self {
            dice,
            found: false,
            beds: [None; BEDS.len()],
            pools: [Pool::default(); POOLS.len()],
            playing: [Bed::default(); BEDS.len()],
            shots: Shots::default(),
            ready: 0.0,
            cast: [0.0; 7],
            caves: { let mut c = [0.0; CAVES]; c[Cave::Plain as usize] = 1.0; c },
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
            Birdsong::Desert => 5,
            Birdsong::Savanna => 6,
        };
        for (i, w) in self.cast.iter_mut().enumerate() {
            *w += (f32::from(u8::from(i == cast_now)) - *w) * follow;
        }
        let [woods, open_country, northern, jungle, coast, desert, savanna] = self.cast;
        for (i, w) in self.caves.iter_mut().enumerate() {
            *w += (f32::from(u8::from(i == now.cave as usize)) - *w) * follow;
        }
        let total = self.caves.iter().sum::<f32>().max(1e-3);
        let blend = |f: fn(&CaveMix) -> f32| self.caves.iter().zip(&CAVE_MIX).map(|(w, m)| w * f(m)).sum::<f32>() / total;
        let cave = CaveMix {
            air: blend(|m| m.air),
            air_pitch: blend(|m| m.air_pitch),
            drip_pitch: blend(|m| m.drip_pitch),
            drip_every: blend(|m| m.drip_every),
            drip_send: blend(|m| m.drip_send),
            drips_bed: blend(|m| m.drips_bed),
            lush: blend(|m| m.lush),
            soft: blend(|m| m.soft),
            mud: blend(|m| m.mud),
            crystal: blend(|m| m.crystal),
            metal: blend(|m| m.metal),
        };
        // (the dry country's own insects are one-shots: no chorus bed there)
        let dry = desert + savanna;

        // ---- the beds: how loud each is now, and from where
        let mut plays = [Play { l: 0.0, r: 0.0, wide: true, air: 0.0, send: 0.0, pitch: 1.0 }; BEDS.len()];
        let around = |g: f32| Play { l: g * fade_in, r: g * fade_in, wide: true, air: 0.0, send: echo, pitch: 1.0 };
        // (from somewhere: `level` is how much of it reaches here, so the lower, the further and the duller)
        let from = |g: f32, pan: f32, level: f32| {
            let (l, r) = ears([pan, 0.0], [1.0, 0.0]);
            Play { l: g * l * fade_in, r: g * r * fade_in, wide: false, air: air(level), send: echo, pitch: 1.0 }
        };
        // wind: its roar (and moan on a ridge), the leaves in it and the gusts through them, snow driving on it
        let gust = now.gust;
        // (the roar, the gusts through the trees and the dry country's hiss, held down in a strong wind)
        let tame = strong(now.wind);
        let wind = tame * (now.wind.powf(1.5) * (0.3 + 0.7 * gust) * gain::WIND + now.howl * now.wind * now.wind * gust * gain::MOAN);
        plays[WIND] = Play { pitch: 0.94 + 0.12 * gust, ..around(wind * (0.25 + 0.75 * open)) };
        let leaves = now.leaves * now.wind.powf(1.2) * open;
        // (the dry country: sand hissing over the desert, the savanna's tall dry grass, each in the wind and the
        // gusts; the desert's still air under it all, so it is never quite silent)
        let breeze = tame * now.wind.powf(1.2) * (0.35 + 0.65 * gust) * open;
        plays[SAND] = Play { pitch: 0.96 + 0.08 * gust, ..around(breeze * desert * gain::SAND) };
        plays[GRASS] = Play { pitch: 0.97 + 0.06 * gust, ..around((0.15 + breeze) * savanna * gain::GRASS) };
        plays[DESERT_STILL] = around(desert * open * gain::DESERT_STILL);
        plays[LEAVES] = around(leaves * (0.3 + 0.7 * (1.0 - gust * gust)) * gain::LEAVES);
        plays[GUSTS] = around(tame * leaves * gust * gust * gain::GUSTS);
        plays[BLIZZARD] = Play { pitch: 0.96 + 0.08 * gust, ..around(now.blizzard * gain::BLIZZARD * (0.25 + 0.75 * open)) };
        // a cave's own air, the more of it the deeper in
        // (its room tone has drips and ticks of its own in it: one place, as the drip beds', `CAVE_WIDE`)
        plays[CAVE] = Play { send: 0.3, pitch: cave.air_pitch, wide: CAVE_WIDE, ..around(now.enclosed * gain::CAVE * cave.air) };
        // its drips all round, by how wet and closed in it is (`Env::drips`): a cave's, on leaves, soft
        // (each drip in both ears: `CAVE_WIDE`)
        let drips = |share: f32, send: f32| Play { send, wide: CAVE_WIDE, ..around(now.drips * now.enclosed * share * gain::CAVE_DRIPS) };
        plays[CAVE_DRIPS] = drips(cave.drips_bed, cave.drip_send);
        plays[LUSH_DRIPS] = drips(cave.lush, 0.35);
        plays[SOFT_DRIPS] = drips(cave.soft, 0.4);
        // water: the block scan's brook (a mountain stream on high open ground), the streams by their width, falls
        // near, far and big, a shore lapping (`water_beds`)
        let water_open = 0.35 + 0.65 * open;
        let beds = water_beds(&now);
        let wet = |w: Wet, send: f32| {
            let (l, r) = ears([w.pan, 0.0], [1.0, 0.0]);
            Play { l: w.gain * l * fade_in, r: w.gain * r * fade_in, wide: false, air: w.air, send, pitch: 1.0 }
        };
        let close = echo + 0.2 * now.enclosed;
        plays[BROOK] = wet(beds.brook, close);
        plays[CAVE_RIVER] = wet(beds.cave, close + 0.2);
        plays[STREAM] = wet(beds.stream, close);
        plays[BABBLE] = wet(beds.babble, close);
        plays[RUSH] = wet(beds.rush, echo);
        plays[RIVER] = wet(beds.roar, echo);
        plays[FALLS_NEAR] = wet(beds.falls_near, echo);
        plays[FALLS_FAR] = wet(beds.falls_far, echo);
        plays[FALLS_BIG] = wet(beds.falls_big, echo);
        plays[SHORE] = wet(beds.shore, echo);
        // (the sea in a storm, swelling in under the shore's lapping as the storm builds; the shore's own bed as ever)
        plays[STORM_SURF] = from(now.storm_surf * gain::STORM_SURF * water_open, now.storm_pan, now.storm_surf.max(0.4));
        plays[SURF] = from(now.surf * gain::SURF * (0.45 + 0.55 * open), now.surf_pan, now.surf);
        plays[RAIN_LEAVES] = around(now.patter_leaves * gain::RAIN_LEAVES * open);
        plays[RAIN_ROCK] = around(now.patter_rock * gain::RAIN_ROCK * open);
        let hot = now.springs * (0.5 + 0.5 * open);
        // (or a copper cave's steam vents, the louder: the same hiss through a grate, from where the vents are but
        // never in one ear alone, echoing round the cave)
        let vents = now.vent_hiss * gain::VENT_HISS * (1.0 + gain::VENT_BURST * now.vent_burst);
        // (and slag's soft hiss, lower, where no vent or spring is louder)
        let slag_hiss = now.slag * gain::SLAG_HISS;
        plays[SPRING_HISS] = if vents > hot * gain::SPRING_HISS && vents >= slag_hiss {
            Play { send: echo + 0.45, pitch: 1.0 + 0.06 * now.vent_burst, ..from(vents, now.vent_pan * CAVE_WIDTH, now.vent_hiss) }
        } else if slag_hiss > hot * gain::SPRING_HISS {
            Play { send: echo + 0.35, pitch: 0.8, ..from(slag_hiss, now.slag_pan * CAVE_WIDTH, now.slag) }
        } else {
            from(hot * gain::SPRING_HISS, now.springs_pan, now.springs)
        };
        plays[SPRING_BUBBLES] = from(hot * gain::SPRING_BUBBLES, now.springs_pan, now.springs);
        // (and in a cave of giant mushrooms, all round, softly)
        let mud_cave = now.enclosed * cave.mud;
        plays[MUD] = if mud_cave > hot { Play { wide: CAVE_WIDE, ..around(mud_cave * gain::MUD) } } else { from(hot * gain::MUD, now.springs_pan, now.springs) };
        // (or slag's, the louder: the same bubbling slowed to a thick molten glop, from where the slag is)
        let slag = now.slag * gain::SLAG;
        if slag > mud_cave.max(hot) * gain::MUD {
            plays[MUD] = Play { send: echo + 0.3, pitch: 0.62, ..from(slag, now.slag_pan * CAVE_WIDTH, now.slag) };
        }
        plays[GEYSER] = from(now.geyser * gain::GEYSER * (0.45 + 0.55 * open), now.geyser_pan, now.geyser.max(0.3));
        // (a vent bursting: the geyser's roar, higher and thinner, rushing up out of the grate, from where it is)
        let roar = now.vent_hiss * now.vent_burst * gain::VENT_ROAR;
        if roar > now.geyser * gain::GEYSER {
            plays[GEYSER] = Play { send: echo + 0.45, pitch: 1.25, ..from(roar, now.vent_pan * CAVE_WIDTH, now.vent_hiss) };
        }
        plays[ICE] = around(now.creak * gain::ICE);
        // insects: crickets keep time by the warmth (a warm night's chirp is quicker, and a little higher); the
        // jungle has its own night; cicadas in the heat of the day
        let crickets = now.crickets * gain::CRICKETS * open;
        plays[CRICKETS] = Play { pitch: 0.88 + 0.24 * now.temp, ..around(crickets * (1.0 - jungle - dry).max(0.0)) };
        plays[JUNGLE_NIGHT] = around(crickets * jungle);
        plays[FROGS] = around(now.frogs * gain::FROGS * open);
        // birds, by the place's cast: woodland songbirds (a dawn chorus at dawn), a steppe's quiet under open
        // country's larks (calls, below), the taiga's quiet, the jungle's day, the savanna's day and its chorus at
        // dusk and dawn; gulls over the water and the desert's few birds are calls only
        let birds = now.birds * open;
        plays[SONGBIRDS] = around(birds * woods * (1.0 - now.dawn) * gain::SONGBIRDS);
        plays[DAWN] = around(birds * woods * now.dawn * gain::SONGBIRDS);
        plays[STEPPE] = around(birds * gain::STEPPE * open_country);
        plays[TAIGA] = around(birds * gain::TAIGA * northern);
        plays[JUNGLE_DAY] = around(birds * gain::JUNGLE * jungle);
        let twilight = now.dawn.max(now.dusk);
        plays[SAVANNA_DAY] = around(birds * savanna * (1.0 - twilight) * gain::SAVANNA_DAY);
        plays[SAVANNA_DUSK] = around(birds * savanna * twilight * gain::SAVANNA_DUSK);
        // flying: the place below fades with the height and is dulled under the air rushing past, which grows with
        // the speed (a little of it hovering high up)
        let (below, dull) = aloft(&now);
        for (k, play) in plays.iter_mut().enumerate() {
            if !matches!(k, WIND | BLIZZARD) {
                play.l *= below;
                play.r *= below;
                play.air = dulled(play.air, dull);
            }
        }
        let flying = now.flight * open.max(0.3);
        let flying = flying * strong(now.airspeed);
        let rush = flying * (0.15 + 0.85 * now.airspeed.powf(1.3)) * gain::AIR_RUSH;
        plays[AIR_RUSH] = Play { send: 0.0, pitch: 0.85 + 0.4 * now.airspeed, ..around(rush) };
        let hiss = flying * now.airspeed * now.airspeed * gain::AIR_HISS;
        plays[AIR_HISS] = Play { send: 0.0, pitch: 1.05 + 0.25 * now.airspeed, ..around(hiss) };
        for ((bed, clip), play) in self.playing.iter_mut().zip(self.beds).zip(plays) {
            if let Some(clip) = clip {
                bed.add(&bank.clips[usize::from(clip)], rate, play, &mut self.dice, left, right, send);
            }
        }

        // ---- the one-shots: the place's calls, owls, drips in a cave, the ice cracking and calving
        let woods_echo = (0.1 + 0.25 * now.leaves).min(0.35);
        let call = |pool, level, every, gain| Call { pool, level, every, far: (8.0, 50.0), half: 20.0, gain, send: woods_echo, pitch: 1.0, width: 1.0, attack: 0.0 };
        // (a cave's sounds, far off round about in it, echoing: never in one ear alone, never a click; James: the lush
        // cave's drips "so stereo its like its popping in your ear")
        let in_cave = |c: Call| Call { width: CAVE_WIDTH, attack: 0.005, ..c };
        let calls: [Call; CALLS] = [
            call(WOODPECKER, birds * woods, (14.0, 40.0), gain::CALLS),
            call(CROW, birds * northern, (7.0, 22.0), gain::CROWS),
            call(GULL, birds * coast, (1.5, 6.0), gain::CALLS),
            call(EGRET, birds * coast, (25.0, 70.0), gain::CALLS),
            // (ducks on still water inland)
            call(DUCK, birds * now.shore * (1.0 - coast), (10.0, 30.0), gain::CALLS),
            Call { far: (14.0, 50.0), ..call(OWL, now.owls * open, (12.0, 40.0), gain::OWLS) },
            in_cave(Call {
                far: (6.0, 24.0),
                half: 12.0,
                send: cave.drip_send + 0.15,
                pitch: cave.drip_pitch,
                ..call(DRIP, now.drips, (0.8 * cave.drip_every, 4.0 * cave.drip_every), gain::DRIPS)
            }),
            Call {
                far: (5.0, 40.0),
                half: 25.0,
                send: 0.3 + 0.4 * now.enclosed,
                width: lerp(1.0, CAVE_WIDTH, now.enclosed),
                attack: 0.003 * now.enclosed,
                ..call(CRACK, now.creak, (5.0, 18.0), gain::CRACK)
            },
            // (a glacier calving is out in the open)
            Call { far: (80.0, 300.0), half: 150.0, send: 0.4, ..call(CALVING, now.creak * open, (25.0, 70.0), gain::CALVING) },
            // open country's larks and sparrows, here and there
            call(LARK, birds * open_country, (3.0, 12.0), gain::LARKS),
            // the desert: a hawk or a crow far off, rarely; a few birds at first light
            Call { far: (60.0, 200.0), half: 70.0, send: 0.0, ..call(HAWK, birds * desert, (60.0, 160.0), gain::HAWK) },
            Call { far: (50.0, 180.0), half: 70.0, send: 0.0, ..call(CROW, birds * desert, (80.0, 200.0), gain::HAWK) },
            Call { far: (25.0, 90.0), half: 40.0, send: 0.0, ..call(DESERT_BIRD, birds * desert * now.dawn, (25.0, 60.0), gain::CALLS) },
            // the savanna's birds through the day, each on its own time
            Call { far: (20.0, 90.0), half: 40.0, ..call(HORNBILL, birds * savanna, (20.0, 60.0), gain::CALLS) },
            Call { far: (15.0, 70.0), half: 35.0, ..call(GUINEAFOWL, birds * savanna, (25.0, 80.0), gain::CALLS) },
            Call { far: (15.0, 60.0), half: 30.0, ..call(SPURFOWL, birds * savanna, (30.0, 90.0), gain::CALLS) },
            Call { far: (10.0, 40.0), half: 25.0, ..call(WEAVER, birds * savanna * (1.0 - 0.6 * now.dusk), (12.0, 40.0), gain::CALLS) },
            // insects in bursts with gaps: cicadas in the heat (wherever the place has them), a cricket's chirping
            // and a katydid at night in the dry country (the temperate night's crickets are a bed), and now and
            // then a whole night on the Serengeti
            Call { far: (6.0, 35.0), half: 20.0, send: 0.0, ..call(CICADA, now.cicadas * open, (10.0, 35.0), gain::CICADAS) },
            Call { far: (4.0, 25.0), half: 12.0, send: 0.0, ..call(CHIRP, now.crickets * dry * open, (4.0, 14.0), gain::CHIRPS) },
            Call { far: (5.0, 30.0), half: 15.0, send: 0.0, ..call(KATYDID, now.crickets * savanna * open, (20.0, 60.0), gain::KATYDID) },
            Call { far: (30.0, 60.0), half: 40.0, send: 0.0, ..call(SERENGETI, now.crickets * savanna * open, (90.0, 240.0), gain::SERENGETI) },
            // the caves': a crystal ringing (and now and then a fifth up), metal groaning and dripping round copper
            in_cave(Call { far: (6.0, 30.0), half: 15.0, send: 0.95, ..call(CRYSTAL, now.enclosed * cave.crystal, (6.0, 20.0), gain::CRYSTAL) }),
            in_cave(Call { far: (6.0, 30.0), half: 15.0, send: 0.95, pitch: 1.5, ..call(CRYSTAL, now.enclosed * cave.crystal, (15.0, 45.0), gain::CRYSTAL) }),
            in_cave(Call { far: (10.0, 40.0), half: 20.0, send: 0.8, ..call(METAL, now.enclosed * cave.metal, (8.0, 28.0), gain::METAL) }),
        ];
        for (k, c) in calls.iter().enumerate() {
            if c.level < 0.01 {
                continue;
            }
            self.wait[k] -= dt;
            if self.wait[k] > 0.0 {
                continue;
            }
            self.wait[k] = self.dice.range(c.every.0, c.every.1) / c.level.max(0.3);
            let Some(clip) = self.pools[c.pool].pick(&mut self.dice) else { continue };
            // (somewhere round about: further is quieter and duller)
            let angle = self.dice.unit() * TAU;
            let distance = self.dice.range(c.far.0, c.far.1);
            let reach = 1.0 / (1.0 + (distance / c.half).powi(2));
            let fire = Fire {
                clip,
                pitch: self.dice.range(0.93, 1.07) * c.pitch,
                // (plus or minus 3 dB)
                gain: c.gain * c.level.min(1.0) * reach.sqrt() * self.dice.range(0.71, 1.41) * fade_in * below,
                place: if c.width < 1.0 { Place::Within([angle.cos(), angle.sin()], c.width) } else { Place::World([angle.cos(), angle.sin()]) },
                air: dulled(air(reach), dull),
                send: c.send + echo,
                attack: c.attack,
            };
            self.shots.fire(&bank.clips, rate, fire);
        }
        // ---- a geyser's burst as its column goes up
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
                        gain: g * gain::BURST * (0.45 + 0.55 * open) * fade_in * below,
                        place: Place::Pan(now.geyser_pan),
                        air: dulled(air(g.max(0.3)), dull),
                        send: echo,
                        attack: 0.0,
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

/// What a water bed plays at: its gain, where it is (-1 left .. 1 right) and the air's cutoff (Hz; 0 for none).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wet {
    pub gain: f32,
    pub pan: f32,
    pub air: f32,
}

/// The water's beds as the scene has them (before the recordings' fade-in and flying).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaterBeds {
    /// The block scan's brook, and its mountain stream on high open ground.
    pub brook: Wet,
    pub stream: Wet,
    /// The block scan's running water under a roof of rock: a river running through a cave (the brook giving way to
    /// it, the further in the more).
    pub cave: Wet,
    /// The streams by their width: a small one babbling, a mid river rushing, a big river's roar.
    pub babble: Wet,
    pub rush: Wet,
    pub roar: Wet,
    /// Falls near, far off, and big (by the fall's size, crossing at equal power from the other two).
    pub falls_near: Wet,
    pub falls_far: Wet,
    pub falls_big: Wet,
    pub shore: Wet,
}

/// How bright running water so slow sounds (0 fast to 1 still): its beds' low-pass, 18 kHz fast to 3 kHz still,
/// a stream at a walking pace still fairly bright (11 kHz half way).
fn running_air(slow: f32) -> f32 {
    let slow = slow.clamp(0.0, 1.0);
    18_000.0 * (3_000.0f32 / 18_000.0).powf(slow * slow)
}

/// The water's beds: the block scan's brook (a mountain stream on high ground), each stream bed by its level (the
/// width's share is in it: rivers.rs) and dulled by how far off it is and how slow the water heard most runs, the
/// falls near and far crossing to the big waterfall's bed by the fall's size, and the shore's lapping.
pub fn water_beds(now: &Scene) -> WaterBeds {
    let open = 1.0 - now.enclosed;
    let water_open = 0.35 + 0.65 * open;
    let brook = now.brook.powf(1.25) * gain::BROOK * water_open;
    let high = smooth(0.3, 0.7, now.howl);
    let under = smooth(0.4, 0.9, now.enclosed);
    let caved = now.brook.powf(1.25) * gain::CAVE_RIVER * under;
    let brook = brook * (1.0 - under);
    // (and its rush: a river's body under the rock, by how much runs near and how near (`Env::running`), a
    // roar under it where much runs close: James, "the underground river has no rush")
    let cave_rush = Wet { gain: gain::RUSH * gain::CAVE_RUSH * under * smooth(0.02, 0.6, now.cave_water).sqrt(), pan: now.water_pan * 0.7, air: 0.0 };
    let cave_roar = Wet { gain: gain::ROAR * gain::CAVE_ROAR * under * smooth(0.35, 1.0, now.cave_water), pan: now.water_pan * 0.7, air: air(0.6) };
    let louder = |a: Wet, b: Wet| {
        let gain = (a.gain * a.gain + b.gain * b.gain).sqrt();
        Wet { gain, ..if a.gain >= b.gain { a } else { b } }
    };
    let bright = running_air(now.stream_slow);
    let stream = |level: f32, g: f32, pan: f32, far: f32| Wet { gain: level * g, pan, air: air(1.0 - far).min(bright) };
    let falls = now.falls.powf(1.1) * gain::FALLS * water_open;
    // (the near bed's splash for a loud fall, and for any fall close by: a cascade at hand splashes)
    let near = smooth(0.25, 0.7, now.falls).max(now.falls_close.clamp(0.0, 1.0));
    let big = now.falls_big.clamp(0.0, 1.0);
    let (other, big) = ((1.0 - big).sqrt(), big.sqrt());
    WaterBeds {
        brook: Wet { gain: brook * (1.0 - high), pan: now.water_pan, air: 0.0 },
        stream: Wet { gain: brook * high, pan: now.water_pan, air: 0.0 },
        cave: Wet { gain: caved, pan: now.water_pan, air: 0.0 },
        babble: stream(now.babble, gain::BABBLE * water_open, now.babble_pan, now.babble_far),
        rush: louder(stream(now.rush, gain::RUSH * water_open, now.rush_pan, now.rush_far), cave_rush),
        roar: louder(stream(now.river, gain::ROAR * (0.4 + 0.6 * open), now.river_pan, now.river_far), cave_roar),
        falls_near: Wet { gain: falls * near * other, pan: now.falls_pan, air: 0.0 },
        falls_far: Wet { gain: falls * (1.0 - near) * other, pan: now.falls_pan, air: air(now.falls) },
        falls_big: Wet { gain: falls * big * gain::FALLS_BIG / gain::FALLS, pan: now.falls_pan, air: air(now.falls.max(near)) },
        shore: Wet { gain: now.shore * gain::SHORE * water_open, pan: now.water_pan, air: air(now.shore.max(0.5)) },
    }
}

/// Flying, how much of the place below is heard (1 on foot, fading with the height to none far above) and the
/// treble it keeps (Hz; 0 on foot, none taken): dulled under the rush even low down.
fn aloft(now: &Scene) -> (f32, f32) {
    let below = lerp(1.0, (1.0 - now.aloft).powi(2), now.flight);
    let dull = if now.flight > 0.01 { lerp(18_000.0, 900.0, now.flight * (0.45 + 0.55 * now.aloft)) } else { 0.0 };
    (below, dull)
}

/// A sound's treble cut (`Play::air`, 0 for none) with the flight's on it.
fn dulled(air: f32, dull: f32) -> f32 {
    match (air > 0.0, dull > 0.0) {
        (true, true) => air.min(dull),
        (false, true) => dull,
        _ => air,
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
        Self {
            rate,
            now: Scene { right: [1.0, 0.0], ..Scene::default() },
            echo: Reverb::new(rate),
            #[cfg(test)]
            dry: false,
            muffle: [0.0; 2],
            limit: 1.0,
            hold: 1.0,
            hold_for: 0,
            hold_frames: ((rate * LIMIT_HOLD) as usize).max(1),
            #[cfg(test)]
            unlimited: false,
            left: [0.0; BLOCK],
            right: [0.0; BLOCK],
            send: [0.0; BLOCK],
            sampled: Sampled::new(),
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
        // (a room first known is heard at once: not grown from nothing)
        if n.room_size <= 0.0 {
            (n.room_size, n.room_open, n.room_hard) = (scene.room_size, scene.room_open, scene.room_hard);
        }
        for (now, to) in [
            (&mut n.wind, scene.wind),
            (&mut n.leaves, scene.leaves),
            (&mut n.howl, scene.howl),
            (&mut n.enclosed, scene.enclosed),
            (&mut n.room_size, scene.room_size),
            (&mut n.room_open, scene.room_open),
            (&mut n.room_hard, scene.room_hard),
            (&mut n.brook, scene.brook),
            (&mut n.falls, scene.falls),
            (&mut n.falls_big, scene.falls_big),
            (&mut n.falls_close, scene.falls_close),
            (&mut n.falls_pan, scene.falls_pan),
            (&mut n.shore, scene.shore),
            (&mut n.water_pan, scene.water_pan),
            (&mut n.birds, scene.birds),
            (&mut n.crickets, scene.crickets),
            (&mut n.cicadas, scene.cicadas),
            (&mut n.frogs, scene.frogs),
            (&mut n.owls, scene.owls),
            (&mut n.drips, scene.drips),
            (&mut n.temp, scene.temp),
            (&mut n.dawn, scene.dawn),
            (&mut n.dusk, scene.dusk),
            (&mut n.babble, scene.babble),
            (&mut n.babble_pan, scene.babble_pan),
            (&mut n.babble_far, scene.babble_far),
            (&mut n.rush, scene.rush),
            (&mut n.rush_pan, scene.rush_pan),
            (&mut n.rush_far, scene.rush_far),
            (&mut n.river, scene.river),
            (&mut n.river_pan, scene.river_pan),
            (&mut n.river_far, scene.river_far),
            (&mut n.stream_slow, scene.stream_slow),
            (&mut n.cave_water, scene.cave_water),
            (&mut n.surf, scene.surf),
            (&mut n.surf_pan, scene.surf_pan),
            (&mut n.storm_surf, scene.storm_surf),
            (&mut n.storm_pan, scene.storm_pan),
            (&mut n.springs, scene.springs),
            (&mut n.springs_pan, scene.springs_pan),
            (&mut n.vent_hiss, scene.vent_hiss),
            (&mut n.vent_pan, scene.vent_pan),
            (&mut n.slag, scene.slag),
            (&mut n.slag_pan, scene.slag_pan),
            (&mut n.geyser_pan, scene.geyser_pan),
            (&mut n.creak, scene.creak),
            (&mut n.patter_leaves, scene.patter_leaves),
            (&mut n.patter_rock, scene.patter_rock),
            (&mut n.blizzard, scene.blizzard),
            (&mut n.flight, scene.flight),
            (&mut n.aloft, scene.aloft),
            (&mut n.airspeed, scene.airspeed),
        ] {
            *now += (to - *now) * k;
        }
        // (quicker: a pause, a dive, a gust)
        let quick = 1.0 - (-dt / 0.08).exp();
        n.master += (scene.master - n.master) * quick;
        n.underwater += (scene.underwater - n.underwater) * quick;
        n.gust += (scene.gust - n.gust) * quick;
        n.geyser += (scene.geyser - n.geyser) * quick;
        n.vent_burst += (scene.vent_burst - n.vent_burst) * quick;
        n.birdsong = scene.birdsong;
        n.cave = scene.cave;
        n.right = scene.right;
    }

    fn block(&mut self, scene: &Scene, frames: usize) {
        let rate = self.rate;
        let dt = frames as f32 / rate;
        self.follow(scene, dt);
        let now = self.now;
        self.left[..frames].fill(0.0);
        self.right[..frames].fill(0.0);
        self.send[..frames].fill(0.0);
        if now.master < 0.0005 && scene.master <= 0.0 {
            // silent: nothing to work out (the echo's tail is let go)
            return;
        }
        // ---- every layer: the recordings
        self.sampled.block(&now, rate, &mut self.left[..frames], &mut self.right[..frames], &mut self.send[..frames]);

        // ---- the echo, the last low-pass, and the loudness of it all
        let wet = 0.12 + 0.55 * now.enclosed;
        #[cfg(test)]
        let wet = if self.dry { 0.0 } else { wet };
        self.echo.glide(Echoing::of(&now), dt);
        let cutoff = lerp(16_000.0, 650.0, now.underwater).min(rate * 0.45);
        let pole = 1.0 - (-TAU * cutoff / rate).exp();
        let master = now.master * lerp(1.0, 0.6, now.underwater);
        let release = 1.0 - (-1.0 / (rate * LIMIT_RELEASE)).exp();
        for i in 0..frames {
            let input = self.send[i] + (self.left[i] + self.right[i]) * 0.15 * now.enclosed;
            let [el, er] = self.echo.run(input);
            let l = self.left[i] + el * wet;
            let r = self.right[i] + er * wet;
            self.muffle[0] += (l - self.muffle[0]) * pole;
            self.muffle[1] += (r - self.muffle[1]) * pole;
            let (l, r) = (self.muffle[0] * master * 1.6, self.muffle[1] * master * 1.6);
            if !(l.is_finite() && r.is_finite()) {
                // (never a broken sample held in the filter for good)
                (self.muffle, self.limit, self.hold, self.hold_for) = ([0.0; 2], 1.0, 1.0, 0);
                (self.left[i], self.right[i]) = (0.0, 0.0);
                continue;
            }
            // (the limiter: on the frame the louder side would pass LIMIT, down to just LIMIT; held there while the
            // peak lasts, then back up slowly)
            let peak = l.abs().max(r.abs());
            let want = if peak > LIMIT { LIMIT / peak } else { 1.0 };
            if want <= self.hold || self.hold_for == 0 {
                (self.hold, self.hold_for) = (want, self.hold_frames);
            } else {
                self.hold_for -= 1;
            }
            if self.hold < self.limit {
                self.limit = self.hold;
            } else {
                self.limit += (self.hold - self.limit) * release;
            }
            #[cfg(test)]
            if self.unlimited {
                self.limit = 1.0;
            }
            // (and never past full scale, however much sings at once: a soft edge, under 1 for anything finite)
            let soft = |x: f32| x / (1.0 + x.abs());
            self.left[i] = soft(l * self.limit);
            self.right[i] = soft(r * self.limit);
        }
    }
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
    /// James: "each cave biome needs its own soundscape". Deep in each kind of cave (closed in, wet), what plays: the
    /// deep dark the quietest; a crystal cave brighter than a plain one (its drips ring higher, the glass tones);
    /// none louder than twice a plain cave's, none under a quarter of it; and running water under a roof is the cave
    /// river's recording, not the brook's (in the open, the brook's). `--nocapture` prints each.
    #[test]
    fn each_cave_sounds_its_own() {
        let deep = |cave: Cave| Scene { master: 1.0, temp: 0.5, enclosed: 1.0, drips: 1.0, right: [1.0, 0.0], cave, ..Scene::default() };
        let measure = |cave: Cave| {
            let out = play(&deep(cave), 40.0);
            let mono: Vec<f32> = out[48_000 * 2 * 8..].chunks_exact(2).map(|f| 0.5 * (f[0] + f[1])).collect();
            // (how bright: the share of samples crossing zero)
            let crossings = mono.windows(2).filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0)).count() as f32 / mono.len() as f32;
            (rms(&mono), crossings)
        };
        let kinds = [Cave::Plain, Cave::Drip, Cave::Lush, Cave::Dark, Cave::Crystal, Cave::Mushroom, Cave::Copper, Cave::Ice, Cave::River];
        let got: Vec<(f32, f32)> = kinds.iter().map(|&k| measure(k)).collect();
        for (k, (l, z)) in kinds.iter().zip(&got) {
            println!("cave {k:?}: rms {l:.4} ({:.1} dBFS), crossings {z:.4}", 20.0 * l.log10());
        }
        let of = |k: Cave| got[kinds.iter().position(|&c| c == k).unwrap()];
        let plain = of(Cave::Plain).0;
        for (k, (l, _)) in kinds.iter().zip(&got) {
            assert!(*l > 0.25 * plain && *l < 2.0 * plain, "{k:?}: {l} against a plain cave's {plain}");
            if *k != Cave::Dark {
                assert!(of(Cave::Dark).0 < *l, "the deep dark the quietest: {k:?}");
            }
        }
        assert!(of(Cave::Crystal).1 > 1.5 * of(Cave::Plain).1, "a crystal cave brighter than a plain one");
        // (each its own: no two the same)
        for i in 0..kinds.len() {
            for j in i + 1..kinds.len() {
                let (a, b) = (got[i], got[j]);
                assert!((a.0 / b.0).log10().abs() > 0.01 || (a.1 - b.1).abs() > 0.002, "{:?} and {:?} alike", kinds[i], kinds[j]);
            }
        }
        // running water under a roof: the cave river's, not the brook's
        let water = |enclosed: f32| water_beds(&Scene { brook: 0.8, enclosed, ..Scene::default() });
        assert!(water(1.0).cave.gain > 0.1 && water(1.0).brook.gain == 0.0);
        assert!(water(0.0).cave.gain == 0.0 && water(0.0).brook.gain > 0.1);
    }

    /// James: "a general reverb ... corresponding to the size of the cavern". The echo's tail (an impulse's decay,
    /// to -60 dB, from its first 30 dB) by the room: a tunnel short and tight, a hall longer, a great cavern long; a
    /// hall of earth shorter than one of rock; out on the open land almost none. Moving from a tunnel into a great
    /// cavern, the tail grows without a step. And what it costs the audio thread. `--nocapture` prints each.
    #[test]
    fn the_echo_rings_as_long_as_the_room_is_big() {
        let rate = 48_000.0;
        let room = |size: f32, open: f32, hard: f32| Echoing::of(&Scene { room_size: size, room_open: open, room_hard: hard, enclosed: 1.0 - open, ..Scene::default() });
        let tail = |e: Echoing| {
            let mut r = Reverb::new(rate);
            r.now = e;
            r.feedbacks();
            let n = (rate * 8.0) as usize;
            let mut energy = Vec::with_capacity(n / 480 + 1);
            let mut acc = 0.0f64;
            for i in 0..n {
                let [l, rr] = r.run(if i == 0 { 1.0 } else { 0.0 });
                acc += f64::from(l * l + rr * rr);
                if i % 480 == 479 {
                    energy.push(acc);
                    acc = 0.0;
                }
            }
            // (Schroeder's backward integration: the decay from -5 to -35 dB, times two)
            let mut left: Vec<f64> = energy.iter().rev().scan(0.0, |s, e| { *s += e; Some(*s) }).collect();
            left.reverse();
            let total = left[0];
            let at = |db: f64| left.iter().position(|&e| 10.0 * (e / total).log10() < db).unwrap_or(left.len()) as f32 * 0.01;
            2.0 * (at(-35.0) - at(-5.0))
        };
        let tunnel = tail(room(6.0, 0.0, 1.0));
        let hall = tail(room(18.0, 0.0, 1.0));
        let cavern = tail(room(46.0, 0.0, 1.0));
        let earth = tail(room(18.0, 0.0, 0.15));
        let outside = tail(room(48.0, 0.5, 0.2));
        let unknown = tail(Echoing::of(&Scene::default()));
        for (name, t) in [("a tunnel", tunnel), ("a hall of rock", hall), ("a great cavern", cavern), ("a hall of earth", earth), ("out on the land", outside), ("no room known", unknown)] {
            println!("echo: {name:<16} rings {t:.2} s");
        }
        assert!(tunnel < 0.9 && tunnel > 0.3, "a tunnel: {tunnel}");
        assert!(hall > 1.3 * tunnel && cavern > 1.5 * hall && cavern > 2.5, "{tunnel} {hall} {cavern}");
        assert!(earth < 0.75 * hall, "earth {earth}, rock {hall}");
        assert!(outside < 0.6, "out on the land: {outside}");
        // the way from a tunnel into a great cavern: a block's step never more than a few percent
        let mut r = Reverb::new(rate);
        let (from, to) = (room(6.0, 0.0, 1.0), room(46.0, 0.0, 1.0));
        r.now = from;
        let dt = BLOCK as f32 / rate;
        let mut worst = 0.0f32;
        for _ in 0..(rate * 6.0 / BLOCK as f32) as usize {
            let was = r.now;
            r.glide(to, dt);
            worst = worst.max((r.now.ring / was.ring - 1.0).abs()).max((r.now.scale / was.scale - 1.0).abs());
        }
        assert!(worst < 0.01 && (r.now.ring - to.ring).abs() < 0.2 * to.ring, "worst step {worst}, got to {:?}", r.now);
        // its cost: the echo alone, and the whole synth deep in a cave
        let mut r = Reverb::new(rate);
        r.now = room(46.0, 0.0, 1.0);
        r.feedbacks();
        // (the best of five seconds, each timed alone: the other tests running beside it only ever slow it)
        let mut sink = 0.0;
        let mut echo = f32::MAX;
        for _ in 0..5 {
            let start = std::time::Instant::now();
            for i in 0..rate as usize {
                let [l, rr] = r.run((i as f32 * 0.37).sin() * 0.1);
                sink += l + rr;
            }
            echo = echo.min(start.elapsed().as_secs_f32());
        }
        let seconds = 10.0;
        crate::bank::get();
        let mut synth = Synth::new(rate);
        let cave = Scene { master: 1.0, enclosed: 1.0, drips: 1.0, room_size: 46.0, room_hard: 1.0, cave: Cave::Crystal, right: [1.0, 0.0], ..Scene::default() };
        let mut out = vec![0.0; (rate * seconds) as usize * 2];
        let start = std::time::Instant::now();
        synth.render(&cave, &mut out);
        let all = start.elapsed().as_secs_f32() / seconds;
        println!("cost: the echo {:.2}% of a core, the whole synth in a cave {:.2}% ({sink:.1})", echo * 100.0, all * 100.0);
        assert!(echo < 0.03, "the echo: {:.1}% of a core", echo * 100.0);
    }

    /// James: the lush cave's drips "so stereo its like its popping in your ear". Deep in each kind of cave with its
    /// drips and nothing else, over half a minute in 40 ms slices (a sound's span as the ear places it), the sounds
    /// as placed (the echo off): no slice with any of the sound in it is more than 1.7 times as loud in one ear as in
    /// the other (it was 20 times: a drip in one ear alone, the beds' two heads one an ear, the one-shots panned all
    /// the way). The room's echo spreads round both ears as a room's does (printed). And a cave's one-shot, from
    /// straight to one side, is at most 1.65 times as loud in the near ear.
    #[test]
    fn a_caves_drips_are_never_in_one_ear() {
        for width in [CAVE_WIDTH] {
            let (l, r) = {
                let side = 1.0 * width;
                crate::sampler::ears([side, 0.0], [1.0, 0.0])
            };
            assert!(r / l <= 1.65, "a one-shot hard to the right: {:.2} times the left", r / l);
        }
        for cave in [Cave::Lush, Cave::Drip, Cave::Crystal, Cave::Mushroom, Cave::Copper, Cave::Ice, Cave::River, Cave::Dark, Cave::Plain] {
            let scene = Scene { master: 1.0, temp: 0.5, enclosed: 1.0, drips: 1.0, right: [1.0, 0.0], cave, ..Scene::default() };
            let worst = |dry: bool| {
                crate::bank::get();
                let mut synth = Synth::new(48_000.0);
                synth.dry = dry;
                let mut out = vec![0.0; 32 * 48_000 * 2];
                synth.render(&scene, &mut out);
                let slices: Vec<(f32, f32)> = out[48_000 * 2 * 2..]
                    .chunks_exact(1920 * 2)
                    .map(|c| c.chunks_exact(2).fold((0.0, 0.0), |(l, r), f| (l + f[0] * f[0], r + f[1] * f[1])))
                    .collect();
                let loudest = slices.iter().map(|s| s.0.max(s.1)).fold(0.0f32, f32::max);
                slices
                    .iter()
                    .filter(|s| s.0.max(s.1) > 0.05 * loudest)
                    .map(|s| (s.0.max(s.1) / s.0.min(s.1).max(1e-12)).sqrt())
                    .fold(0.0f32, f32::max)
            };
            let (dry, echoing) = (worst(true), worst(false));
            println!(
                "drips in a {cave:?} cave: the most one ear ever has over the other {dry:.2} times ({:.1} dB); with the room's echo {echoing:.2}",
                20.0 * dry.log10()
            );
            assert!(dry <= 1.7, "{cave:?}: {dry:.2} times as loud in one ear");
        }
    }

    /// James: "the underground river has no rush". Under the rock, the running water the blocks show (`Env::water` by
    /// how many and how near, `env::heard`) plays the mid river's rush, more the more of it and the nearer, and a
    /// roar under it where much runs close; as loud as an open mid river at its bank for a big one at hand. Out in the
    /// open the same water is the brook's, no rush.
    #[test]
    fn a_river_under_the_rock_rushes_by_how_much_and_how_near() {
        use crate::env::{Env, heard};
        let at = |blocks: f32, d: f32, under: f32| {
            let e = Env { water: (blocks * heard(d) / 45.0).min(1.0), flowing: 1.0, running: (blocks * heard(d) / crate::env::RUNNING).min(1.0), under, enclosed: under, ..Env::default() };
            water_beds(&crate::soundscape::scene(&e, 1.0, 0.0))
        };
        let mut last = (0.0, 0.0);
        for blocks in [10.0, 30.0, 80.0, 200.0, 400.0] {
            let w = at(blocks, 6.0, 1.0);
            println!("under the rock, {blocks} blocks of running water 6 off: rush {:.3}, roar {:.3}", w.rush.gain, w.roar.gain);
            assert!(w.rush.gain > last.0 || w.roar.gain > last.1, "more water, more rush: {w:?}");
            last = (w.rush.gain, w.roar.gain);
        }
        let mut last = (f32::MAX, f32::MAX);
        for d in [3.0, 8.0, 16.0, 30.0] {
            let w = at(200.0, d, 1.0);
            println!("under the rock, 200 blocks of running water {d} off: rush {:.3}, roar {:.3}", w.rush.gain, w.roar.gain);
            assert!(w.rush.gain < last.0 || w.roar.gain < last.1, "further, less rush: {w:?}");
            last = (w.rush.gain, w.roar.gain);
        }
        let open_bank = water_beds(&Scene { rush: 1.0, ..Scene::default() }).rush.gain;
        let big = at(200.0, 4.0, 1.0);
        assert!(big.rush.gain > 0.75 * open_bank && big.roar.gain > 0.1, "a big river at hand under the rock: {big:?} (an open mid river's bank {open_bank})");
        assert!(at(30.0, 25.0, 1.0).rush.gain < 0.5 * big.rush.gain, "a little water far off: a little rush");
        assert_eq!(at(200.0, 4.0, 0.0).rush.gain, 0.0, "in the open, the brook's");
        // Ranges' deep river, as the caves' senses will tell of it (its points 4 blocks apart along its course, still
        // water drawn running at 1 block a second): its rush by how much of it is near and how near (lib.rs `sense`
        // adds `rivers::running_heard` of it to the running water the blocks show)
        let deep = |width: f32, points: usize, off: f32| {
            let waters = (0..points).map(|k| {
                let along = (k as f32 - points as f32 / 2.0) * 4.0;
                crate::rivers::Water { width, speed: 1.0, dir: [1.0, 0.0], distance: (off * off + along * along).sqrt(), spacing: 4.0 }
            });
            let (blocks, _) = crate::rivers::running_heard(waters);
            let e = Env { water: (blocks / 45.0).min(1.0), flowing: 1.0, running: (blocks / crate::env::RUNNING).min(1.0), under: 1.0, enclosed: 1.0, ..Env::default() };
            (blocks, water_beds(&crate::soundscape::scene(&e, 1.0, 0.0)))
        };
        let mut last = 0.0;
        for points in [2, 6, 12, 24] {
            let (blocks, w) = deep(5.0, points, 4.0);
            println!("a deep river 5 wide, {} blocks of it 4 off: {blocks:.0} blocks heard, rush {:.3}, roar {:.3}", points * 4, w.rush.gain, w.roar.gain);
            assert!(w.rush.gain + w.roar.gain > last, "more of it, more rush");
            last = w.rush.gain + w.roar.gain;
        }
        let mut last = f32::MAX;
        for off in [3.0, 10.0, 20.0, 40.0] {
            let (blocks, w) = deep(5.0, 24, off);
            println!("a deep river 5 wide, 96 blocks of it {off} off: {blocks:.0} blocks heard, rush {:.3}, roar {:.3}", w.rush.gain, w.roar.gain);
            assert!(w.rush.gain + w.roar.gain < last, "further, less");
            last = w.rush.gain + w.roar.gain;
        }
        assert!(deep(5.0, 24, 3.0).1.rush.gain > 0.75 * open_bank, "beside a deep river: a mid river's bank");
    }

    /// A copper cave's steam vents hiss (the springs' recording) from where they are, never in one ear alone, and as
    /// much as they are heard (`env::vent_heard`: none where there are none).
    #[test]
    fn a_copper_caves_vents_hiss_from_where_they_are() {
        use crate::env::vent_heard;
        let energy = |s: &Scene| {
            let out = play(s, 6.0);
            out[48_000 * 2 * 2..].chunks_exact(2).fold((0.0f32, 0.0f32), |(l, r), f| (l + f[0] * f[0], r + f[1] * f[1]))
        };
        // (the vent alone, in still air; and the copper cave's own sound round it, its room tone and its metal)
        let still = Scene { master: 1.0, temp: 0.5, right: [1.0, 0.0], ..Scene::default() };
        let (cl, cr) = energy(&Scene { enclosed: 1.0, cave: Cave::Copper, ..still });
        let mut last = f32::MAX;
        for d in [2.0, 9.0, 27.0] {
            let (l, r) = energy(&Scene { vent_hiss: vent_heard(d), vent_pan: 1.0, ..still });
            println!(
                "a vent {d} blocks off to the right: {:+.1} dB on the copper cave's own sound, the right ear {:.2} times the left",
                10.0 * ((l + r) / (cl + cr)).log10(),
                (r / l).sqrt()
            );
            assert!(l + r < last, "nearer, louder: {} at {d}", l + r);
            let db = 10.0 * ((l + r) / (cl + cr)).log10();
            assert!(if d < 3.0 { db > -2.0 } else if d > 20.0 { db < -12.0 } else { true }, "{db:.1} dB at {d}");
            assert!(r > l && (r / l).sqrt() < 1.8, "from the right, never in one ear alone: {:.2}", (r / l).sqrt());
            last = l + r;
        }
        let (l, r) = energy(&still);
        assert!(l + r < 1e-3 * (cl + cr), "no vent, no hiss");
    }

    /// A vent bursting hisses louder (by the copper cave's own sound: within its quieter mix); slag bubbles low from
    /// where it is, under the cave's air and under a vent at hand.
    #[test]
    fn a_vent_bursts_louder_and_slag_bubbles_low() {
        let energy = |s: &Scene| {
            let out = play(s, 6.0);
            out[48_000 * 2 * 2..].chunks_exact(2).fold((0.0f32, 0.0f32), |(l, r), f| (l + f[0] * f[0], r + f[1] * f[1]))
        };
        let still = Scene { master: 1.0, temp: 0.5, right: [1.0, 0.0], ..Scene::default() };
        let (cl, cr) = energy(&Scene { enclosed: 1.0, cave: Cave::Copper, ..still });
        let db = |(l, r): (f32, f32)| 10.0 * ((l + r) / (cl + cr)).log10();
        let at = |d: f32, burst: f32| db(energy(&Scene { vent_hiss: crate::env::vent_heard(d), vent_pan: 1.0, vent_burst: burst, ..still }));
        let (calm, burst) = (at(4.0, 0.0), at(4.0, 1.0));
        let (calm8, burst8) = (at(8.0, 0.0), at(8.0, 1.0));
        let far = at(24.0, 1.0);
        let (lo, ro) = energy(&Scene { slag: 0.8, slag_pan: -1.0, ..still });
        let slag = db((lo, ro));
        println!(
            "a vent on the copper cave's own sound: 4 blocks off {calm:+.1} dB, bursting {burst:+.1} dB; 8 off {calm8:+.1} \
             dB, bursting {burst8:+.1} dB; 24 off bursting {far:+.1} dB; slag at hand to the left {slag:+.1} dB, the left \
             ear {:.2} times the right",
            (lo / ro).sqrt()
        );
        // (a burst clearly heard within 8 blocks: some 8 dB up, over the cave's own sound; far off, faint)
        assert!(burst - calm > 7.0 && burst8 - calm8 > 7.0, "{calm:.1} -> {burst:.1}; {calm8:.1} -> {burst8:.1}");
        assert!(burst8 > 2.0 && burst < 12.0, "over the cave's sound at 8 blocks, never a blast at hand: {burst8:+.1} / {burst:+.1}");
        assert!(far < -8.0, "far off, faint: {far:+.1}");
        assert!(slag < calm && slag > -12.0, "slag heard, under a vent at hand: {slag:+.1}");
        assert!(lo > ro, "from the left");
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

    /// The limiter leaves the mix as it was tuned until it nears full scale: a storm on the coast with every layer at
    /// full (the sea in a storm, the surf, rain on rock and on leaves, a gale howling, a river roaring and falls close
    /// by, a blizzard and a geyser on top), the master at 1 (two and a half times the most the settings give:
    /// `/wilds sound 100` is 0.4 of it), peaks under 0.85 and comes out the same to the last sample with the
    /// limiter or without; so does a forest.
    #[test]
    fn the_limiter_leaves_the_tuned_mix_alone() {
        for (name, scene) in [("the loudest storm", loudest()), ("a forest", forest())] {
            let mut with = Synth::new(48_000.0);
            let mut without = Synth::new(48_000.0);
            without.unlimited = true;
            let (mut a, mut b) = (vec![0.0f32; 48_000 * 2 * 12], vec![0.0f32; 48_000 * 2 * 12]);
            crate::bank::get();
            with.render(&scene, &mut a);
            without.render(&scene, &mut b);
            let peak = b.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            println!("{name}: peak {peak:.3} ({:+.1} dBFS), rms {:.4}", 20.0 * peak.log10(), rms(&b[48_000 * 2 * 4..]));
            assert!(peak < 0.85, "{name}: {peak}");
            assert!(a == b, "{name}: the limiter changed a mix that peaks at {peak}");
        }
    }

    /// An overload made on purpose: every layer at full, the sea in a storm as thunder drives it (Skies' own thunder
    /// is the game's sound, not this mix), and the master at 4, 10 and 100. It never comes out over LIMIT_OUT (0.9),
    /// and never past 0.98.
    #[test]
    fn an_overload_never_clips() {
        for master in [4.0, 10.0, 100.0] {
            let scene = Scene { master, ..loudest() };
            crate::bank::get();
            let mut synth = Synth::new(48_000.0);
            let mut out = vec![0.0f32; 48_000 * 2 * 12];
            synth.render(&scene, &mut out);
            let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            println!("every layer at full, master {master}: peak {peak:.4} ({:+.2} dBFS), rms {:.4}, limiter at {:.3}", 20.0 * peak.log10(), rms(&out[48_000 * 2 * 4..]), synth.limit);
            assert!(out.iter().all(|s| s.is_finite()));
            assert!(peak <= LIMIT_OUT + 1e-4 && peak <= 0.98, "master {master}: {peak}");
        }
    }

    /// Every layer at full, the master at 1.
    fn loudest() -> Scene {
        Scene {
            master: 1.0, wind: 1.0, gust: 1.0, leaves: 1.0, howl: 1.0, brook: 1.0, falls: 1.0, falls_big: 1.0,
            falls_close: 1.0, shore: 1.0, babble: 1.0, rush: 1.0, river: 1.0, surf: 1.0, storm_surf: 1.0,
            patter_leaves: 1.0, patter_rock: 1.0, blizzard: 1.0, geyser: 1.0, springs: 1.0, creak: 1.0,
            birds: 1.6, crickets: 1.0, cicadas: 1.0, frogs: 1.0, owls: 1.0, temp: 0.6, right: [1.0, 0.0],
            ..Scene::default()
        }
    }

    /// The echo never bends the pitch of what rings in it, however the room changes round the listener (James at the
    /// deep cave river, RC2: "a weird whirring Shepard's tone"): a 1 kHz tone rung into a great cavern's echo, the
    /// room then growing and shrinking as a walk along the river would make it, still rings at 1 kHz.
    #[test]
    fn the_echo_never_bends_pitch() {
        let rate = 48_000.0;
        // how much of the tail's 700..1300 Hz is still at 1 kHz, 1.5 s to 3 s in, the room swinging by `swing`
        let held = |swing: f32| {
            let mut echo = Reverb::new(rate);
            let big = Echoing { scale: 2.0, ring: 4.0, dark: 0.2, pre: 0.02 };
            echo.now = big;
            echo.glide(big, 0.0);
            let (mut l, mut t) = (Vec::new(), 0usize);
            // the tone for a third of a second, then the tail while the room changes
            for block in 0..(3.0 * rate / 64.0) as usize {
                let secs = block as f32 * 64.0 / rate;
                let scale = 2.0 + swing * (TAU * secs / 2.0).sin();
                echo.glide(Echoing { scale, ..big }, 64.0 / rate);
                for _ in 0..64 {
                    let x = if t < (0.33 * rate) as usize { (TAU * 1000.0 * t as f32 / rate).sin() } else { 0.0 };
                    l.push(echo.run(x)[0]);
                    t += 1;
                }
            }
            let tail = &l[(1.5 * rate) as usize..];
            let power = |f: f32| {
                let (mut c, mut s) = (0.0f64, 0.0f64);
                for (i, v) in tail.iter().enumerate() {
                    let a = (TAU as f64) * f as f64 * i as f64 / rate as f64;
                    c += *v as f64 * a.cos();
                    s += *v as f64 * a.sin();
                }
                c * c + s * s
            };
            let total: f64 = (350..650).map(|k| power(k as f32 * 2.0)).sum();
            power(1000.0) / total
        };
        let (still, walked) = (held(0.0), held(0.4));
        println!("1 kHz holds {:.0}% of the tail in a still room, {:.0}% in one that changes", 100.0 * still, 100.0 * walked);
        assert!(walked > 0.8 * still, "the echo bent a 1 kHz tone: {walked} of it left at 1 kHz against {still}");
    }

    /// The deep cave river (James's rc-river, -34 under the land): its rush and roar in a hard cavern, the room
    /// measured larger and smaller as he walks, written to WILDS_WAV (a 16-bit stereo WAV) to listen to and to read
    /// as a spectrogram (`cargo test render_the_cave_river -- --ignored`).
    #[test]
    #[ignore]
    fn render_the_cave_river() {
        let path = std::env::var("WILDS_WAV").expect("WILDS_WAV: where to write the WAV");
        crate::bank::get();
        let rate = 48_000.0;
        let mut synth = Synth::new(rate);
        // WILDS_BENDING: the echo as it was before RC2, its combs gliding with the room
        synth.echo.bending = std::env::var("WILDS_BENDING").is_ok();
        let base = Scene {
            master: 0.4, enclosed: 1.0, cave: Cave::River, cave_water: 1.0, brook: 0.6, drips: 0.5, room_size: 40.0,
            room_hard: 1.0, room_open: 0.0, temp: 0.5, right: [1.0, 0.0], ..Scene::default()
        };
        // WILDS_DRIPS: the river quieter and the drips up, the room changing faster (the cavern 20 to 90 across
        // over six seconds), so the echo's tails, which ring as tones, stand out of the rush
        let drips = std::env::var("WILDS_DRIPS").is_ok();
        let base = if drips { Scene { cave_water: 0.3, brook: 0.2, drips: 1.0, ..base } } else { base };
        let (middle, swing, period) = if drips { (55.0, 35.0, 6.0) } else { (45.0, 20.0, 12.0) };
        let seconds = 30.0;
        let mut out = Vec::new();
        let mut block = vec![0.0f32; 2 * 480];
        for n in 0..(seconds * 100.0) as usize {
            let secs = n as f32 / 100.0;
            // (walking along the river: the cavern measured larger and smaller, back and forth)
            let scene = Scene { room_size: middle + swing * (TAU * secs / period).sin(), ..base };
            synth.render(&scene, &mut block);
            out.extend_from_slice(&block);
        }
        let mut wav = Vec::new();
        let data = (out.len() * 2) as u32;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data.to_le_bytes());
        for s in out {
            wav.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        std::fs::write(&path, wav).unwrap();
        println!("wrote {path}");
    }

    /// The mix keeps well ahead of the sound card with every layer playing, a callback's worth at a time, as the
    /// stream asks for it (a mix that fell behind would spin its thread and stutter). Here unoptimised, so the game's
    /// build is several times faster again.
    #[test]
    fn the_mix_keeps_up_with_the_sound_card() {
        let all = Scene {
            master: 1.0, wind: 1.0, gust: 1.0, leaves: 1.0, howl: 1.0, enclosed: 0.5, brook: 1.0, falls: 1.0, shore: 1.0,
            birds: 1.6, crickets: 1.0, cicadas: 1.0, frogs: 1.0, owls: 1.0, drips: 1.0, temp: 1.0, right: [1.0, 0.0],
            river: 1.0, surf: 1.0, springs: 1.0, geyser: 1.0, creak: 1.0, patter_leaves: 1.0, patter_rock: 1.0,
            blizzard: 1.0, dawn: 1.0, storm_surf: 1.0,
            ..Scene::default()
        };
        crate::bank::get();
        let mut synth = Synth::new(48_000.0);
        let mut block = vec![0.0f32; 2 * 480];
        let seconds = 10.0;
        let started = std::time::Instant::now();
        for _ in 0..(seconds * 100.0) as usize {
            synth.render(&all, &mut block);
        }
        let took = started.elapsed().as_secs_f32();
        println!("ten seconds of everything at once mixed in {took:.3} s: {:.0} times as fast as it plays", seconds / took);
        assert!(took < seconds / 2.0, "the mix took {took:.2} s for {seconds} s of sound");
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
            ("a stream babbling", Scene { babble: 0.8, ..quiet }),
            ("a river rushing", Scene { rush: 0.8, ..quiet }),
            ("a big waterfall", Scene { falls: 0.8, falls_big: 1.0, ..quiet }),
            ("surf", Scene { surf: 0.8, ..quiet }),
            ("the sea in a storm", Scene { storm_surf: 0.8, ..quiet }),
            ("springs", Scene { springs: 0.8, ..quiet }),
            ("geyser", Scene { geyser: 0.8, ..quiet }),
            ("ice", Scene { creak: 1.0, ..quiet }),
            ("rain on leaves", Scene { patter_leaves: 0.8, ..quiet }),
            ("rain on rock", Scene { patter_rock: 0.8, ..quiet }),
            ("woodland birds", Scene { birds: 0.8, ..quiet }),
            ("a dawn chorus", Scene { birds: 0.8, dawn: 1.0, ..quiet }),
            ("ducks", Scene { birds: 0.8, shore: 0.6, ..quiet }),
            ("owls", Scene { owls: 1.0, ..quiet }),
            ("drips", Scene { drips: 1.0, ..quiet }),
            ("a mountain stream", Scene { brook: 0.8, howl: 1.0, ..quiet }),
            ("open country's birds", Scene { birds: 0.8, birdsong: Birdsong::Open, ..quiet }),
            ("northern birds", Scene { birds: 0.8, birdsong: Birdsong::Northern, ..quiet }),
            ("jungle birds", Scene { birds: 0.8, birdsong: Birdsong::Jungle, ..quiet }),
            ("gulls", Scene { birds: 0.8, birdsong: Birdsong::Coast, ..quiet }),
            ("the desert's still air", Scene { birdsong: Birdsong::Desert, ..quiet }),
            ("sand on the wind", Scene { wind: 0.6, gust: 0.6, birdsong: Birdsong::Desert, ..quiet }),
            ("a cricket in the desert", Scene { crickets: 0.8, birdsong: Birdsong::Desert, ..quiet }),
            ("the savanna's grass", Scene { wind: 0.6, gust: 0.6, birdsong: Birdsong::Savanna, ..quiet }),
            ("the savanna's day", Scene { birds: 0.8, birdsong: Birdsong::Savanna, ..quiet }),
            ("the savanna's dusk", Scene { birds: 0.8, dusk: 1.0, birdsong: Birdsong::Savanna, ..quiet }),
            ("the savanna's night", Scene { crickets: 0.8, birdsong: Birdsong::Savanna, ..quiet }),
        ] {
            let level = rms(&play(&scene, 8.0)[48_000 * 2..]);
            assert!(level > 0.0008, "{name}: {level}");
        }
    }

    /// Every layer sits among the others (docs/modpack-synergy.md). The pack's layers at full are each heard and none
    /// is louder than twice a waterfall up close; the recorded layers that replaced generated ones are within 4 dB
    /// of the level the generated one had (`was`, measured on it before it went); and everything at once still fits
    /// under full scale. `cargo test -- --nocapture` prints where each lands.
    /// A strong wind is held 4-6 dB under where it was (James, 2026-12-03: loud at 15 m/s), a light breeze as it
    /// was; flying fast likewise, hovering as it was. `was`: the levels measured before (365e903 + the waves merge).
    #[test]
    fn a_strong_wind_is_held_down_and_a_breeze_left_alone() {
        let quiet = Scene { master: 1.0, temp: 0.6, right: [1.0, 0.0], ..Scene::default() };
        let level = |scene: Scene| rms(&play(&scene, 24.0)[48_000 * 4..]);
        let db = |a: f32, b: f32| 20.0 * (a / b).log10();
        // 15 m/s on open ground (sky_wind: 0.83), gusting; a gale; a gale on a ridge; the curve itself
        assert!((-6.0..=-4.0).contains(&db(strong(crate::env::sky_wind([1.0, 0.0], 15.0, 0.0, 0.0).1), 1.0)));
        assert!(db(strong(crate::env::sky_wind([1.0, 0.0], 6.0, 0.0, 0.0).1), 1.0) > -0.2, "a light breeze");
        assert_eq!(strong(0.2), 1.0);
        for (name, scene, was) in [
            ("wind (full)", Scene { wind: 1.0, gust: 1.0, ..quiet }, 0.1182),
            ("wind on a ridge (full)", Scene { wind: 1.0, gust: 1.0, howl: 1.0, ..quiet }, 0.1449),
        ] {
            let d = db(level(scene), was);
            println!("strong wind: {name:<24} {d:+.1} dB from before");
            assert!((-6.5..=-4.0).contains(&d), "{name}: {d:+.1} dB");
        }
        // a breeze (0.6, gusting 0.6: about 11 m/s) a little down; the woods in a breeze (0.35) not at all
        let d = db(level(Scene { wind: 0.6, gust: 0.6, ..quiet }), 0.0460);
        println!("strong wind: {:<24} {d:+.1} dB from before", "wind (0.6, gusting 0.6)");
        assert!((-3.0..=-1.0).contains(&d), "a fresh wind: {d:+.1} dB");
        assert_eq!(strong(0.35), 1.0);
        // flying: the rush at full speed held down, hovering as it was
        assert!((-6.0..=-4.0).contains(&db(strong(1.0), 1.0)));
        assert_eq!(strong(0.2), 1.0, "slow flight");
    }

    /// A storm on the beach (a gale, rain on the sand, the sea in a storm under the shore's lapping) sits a little
    /// above a windy beach, 1.5 to 5 dB (about 2 at `gain::STORM_SURF`), never harsh: the storm's sea alone under a
    /// waterfall up close. The gale is held down (`strong`), so it is the storm's sea that lifts the storm beach.
    #[test]
    fn a_storm_on_the_beach_sits_a_little_above_a_windy_one() {
        let quiet = Scene { master: 1.0, temp: 0.6, right: [1.0, 0.0], birdsong: Birdsong::Coast, ..Scene::default() };
        let level = |scene: Scene| rms(&play(&scene, 30.0)[48_000 * 4..]);
        let db = |a: f32, b: f32| 20.0 * (a / b).log10();
        // (the shore's lapping ahead, gulls about, a fresh wind: about 11 m/s)
        let windy = Scene { shore: 1.0, water_pan: 0.0, wind: 0.6, gust: 0.6, birds: 0.6, ..quiet };
        // (a gale gusting, rain on the open sand, few gulls, the sea in a storm from the same way)
        let storm = Scene { wind: 0.95, gust: 0.8, birds: 0.1, patter_rock: 0.45, storm_surf: 1.0, ..windy };
        let (w, s, bare) = (level(windy), level(storm), level(Scene { storm_surf: 0.0, ..storm }));
        let sea = level(Scene { storm_surf: 1.0, ..quiet });
        let falls = level(Scene { falls: 1.0, ..quiet });
        println!("a windy beach {w:.4}; a storm on it {s:.4} ({:+.1} dB), without the storm's sea {bare:.4} ({:+.1} dB)", db(s, w), db(bare, w));
        println!("the sea in a storm alone {sea:.4} ({:+.1} dB from a windy beach, {:+.1} dB from the falls up close)", db(sea, w), db(sea, falls));
        assert!((1.5..=5.0).contains(&db(s, w)), "a storm on the beach {:+.1} dB from a windy one", db(s, w));
        assert!(db(s, bare) > 0.75, "the storm's sea lifts the storm beach: {:+.1} dB", db(s, bare));
        assert!(db(sea, falls) < -1.5, "the sea in a storm {:+.1} dB from the falls", db(sea, falls));
    }

    #[test]
    fn the_pack_layers_are_balanced_with_the_rest() {
        let quiet = Scene { master: 1.0, temp: 0.6, right: [1.0, 0.0], ..Scene::default() };
        let level = |scene: Scene| rms(&play(&scene, 24.0)[48_000 * 4..]);
        let falls = level(Scene { falls: 1.0, ..quiet });
        let mut report = vec![("falls", falls, 0.0667)];
        // (`was` 0: a pack layer or a new one, held to the waterfall)
        for (name, scene, was) in [
            ("falls far off (0.3)", Scene { falls: 0.3, ..quiet }, 0.0182),
            ("a big river roaring", Scene { river: 1.0, ..quiet }, 0.0),
            ("a stream babbling", Scene { babble: 1.0, ..quiet }, 0.0),
            ("a river rushing", Scene { rush: 1.0, ..quiet }, 0.0),
            ("a big waterfall", Scene { falls: 1.0, falls_big: 1.0, ..quiet }, 0.0),
            ("surf", Scene { surf: 1.0, ..quiet }, 0.0),
            ("the sea in a storm", Scene { storm_surf: 1.0, ..quiet }, 0.0),
            ("springs", Scene { springs: 1.0, ..quiet }, 0.0),
            ("geyser", Scene { geyser: 1.0, ..quiet }, 0.0),
            ("ice", Scene { creak: 1.0, ..quiet }, 0.0),
            ("rain on leaves", Scene { patter_leaves: 1.0, ..quiet }, 0.0),
            ("rain on rock", Scene { patter_rock: 1.0, ..quiet }, 0.0),
            ("blizzard", Scene { blizzard: 1.0, ..quiet }, 0.0),
            ("brook", Scene { brook: 1.0, ..quiet }, 0.0498),
            ("shore", Scene { shore: 1.0, ..quiet }, 0.0750),
            ("cicadas (bursts)", Scene { cicadas: 1.0, ..quiet }, 0.0),
            ("owls", Scene { owls: 1.0, ..quiet }, 0.0174),
            ("drips (in the open)", Scene { drips: 1.0, ..quiet }, 0.0040),
            ("a cave", Scene { enclosed: 1.0, ..quiet }, 0.0462),
            ("wind in leaves (0.6, 0.8)", Scene { wind: 0.6, gust: 0.8, leaves: 1.0, ..quiet }, 0.0553),
            // (a gale: held STRONG_FLOOR under the generated level, 2026-12-03; the leaves' rustle isn't, so less)
            ("wind in leaves (full)", Scene { wind: 1.0, gust: 1.0, leaves: 1.0, ..quiet }, 0.1228 * gain::STRONG_FLOOR),
            ("wind (0.6, gusting 0.6)", Scene { wind: 0.6, gust: 0.6, ..quiet }, 0.0485),
            ("wind (full)", Scene { wind: 1.0, gust: 1.0, ..quiet }, 0.1247 * gain::STRONG_FLOOR),
            ("wind on a ridge (full)", Scene { wind: 1.0, gust: 1.0, howl: 1.0, ..quiet }, 0.1569 * gain::STRONG_FLOOR),
            ("crickets", Scene { crickets: 1.0, ..quiet }, 0.0228),
            ("frogs", Scene { frogs: 1.0, ..quiet }, 0.0123),
            ("birds, woodland", Scene { birds: 1.0, ..quiet }, 0.0158),
            ("birds, open (larks)", Scene { birds: 1.0, birdsong: Birdsong::Open, ..quiet }, 0.0),
            ("the desert, a breeze", Scene { wind: 0.4, gust: 0.4, birds: 0.35, birdsong: Birdsong::Desert, ..quiet }, 0.0),
            ("the savanna, a breeze", Scene { wind: 0.4, gust: 0.4, birds: 0.7, cicadas: 0.6, birdsong: Birdsong::Savanna, ..quiet }, 0.0),
            ("the savanna at dusk", Scene { wind: 0.3, gust: 0.3, birds: 0.9, dusk: 1.0, crickets: 0.4, birdsong: Birdsong::Savanna, ..quiet }, 0.0),
            ("birds, northern", Scene { birds: 1.0, birdsong: Birdsong::Northern, ..quiet }, 0.0109),
            ("birds, jungle", Scene { birds: 1.0, birdsong: Birdsong::Jungle, ..quiet }, 0.0208),
            ("birds, coast", Scene { birds: 1.0, birdsong: Birdsong::Coast, ..quiet }, 0.0209),
        ] {
            report.push((name, level(scene), was));
        }
        let mut off = Vec::new();
        for &(name, l, was) in &report {
            let against = if was > 0.0 { format!("  {:+.1} dB from the generated {was}", 20.0 * (l / was).log10()) } else { String::new() };
            println!("loudness (rms, full) {name:<26} {l:.4}  ({:5.1} dBFS){against}", 20.0 * l.log10());
            let fits = if was > 0.0 { (20.0 * (l / was).log10()).abs() < 4.0 } else { l > 0.05 * falls && l < 2.0 * falls };
            if !fits {
                off.push(name);
            }
        }
        assert!(off.is_empty(), "out of balance: {off:?}");
        // (the leaves' own share over the wind they're in, as the generated hiss had it: 0.0154)
        let wind = level(Scene { wind: 0.6, gust: 0.8, ..quiet });
        let in_leaves = report.iter().find(|r| r.0 == "wind in leaves (0.6, 0.8)").unwrap().1;
        let leaves = (in_leaves * in_leaves - wind * wind).max(0.0).sqrt();
        println!("loudness (rms, full) the leaves' own share     {leaves:.4}  {:+.1} dB from the generated 0.0154", 20.0 * (leaves / 0.0154).log10());
        assert!((20.0 * (leaves / 0.0154).log10()).abs() < 4.0, "the leaves {leaves} in the wind");
        let all = Scene {
            wind: 1.0, gust: 1.0, leaves: 1.0, howl: 1.0, falls: 1.0, brook: 1.0, birds: 1.0, crickets: 1.0, frogs: 1.0,
            shore: 1.0, cicadas: 1.0, owls: 1.0, drips: 1.0,
            river: 1.0, surf: 1.0, springs: 1.0, geyser: 1.0, creak: 1.0, patter_leaves: 1.0, patter_rock: 1.0,
            blizzard: 1.0, storm_surf: 1.0, ..quiet
        };
        let out = play(&all, 10.0);
        let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        println!("everything at once: rms {:.4}, peak {peak:.3}", rms(&out[48_000 * 4..]));
        assert!(out.iter().all(|s| s.is_finite() && s.abs() < 1.0));
    }

    /// No bed with voices in it (birds, insects, frogs, a place's air) loops in under 45 s: a shorter one is heard to
    /// repeat. `--nocapture` prints every bed's length (the water's and the hot springs' shorter ones are noise, with
    /// no voice to hear come round again).
    #[test]
    fn no_bed_with_voices_repeats_within_45_seconds() {
        let bank = crate::bank::get();
        let voices = [
            // (the taiga's quiet, 39.5 s, is a room tone with next to nothing in it: its recording goes no longer)
            "crickets", "jungle_night", "frogs_marsh", "desert_still", "jungle_day", "steppe_quiet",
            "sand_hiss", "songbirds", "dawn_chorus", "savanna_grass", "savanna_day", "savanna_dusk",
        ];
        let mut short = Vec::new();
        for name in BEDS {
            let clip = &bank.clips[usize::from(bank.find(name).unwrap_or_else(|| panic!("{name} not in the bank")))];
            let seconds = clip.pcm.len() as f32 / clip.rate;
            println!("bed {name:<16} {seconds:5.1} s{}", if seconds < 45.0 { "  (under 45 s)" } else { "" });
            if voices.contains(&name) && seconds < 45.0 {
                short.push(name);
            }
        }
        assert!(short.is_empty(), "beds with voices under 45 s: {short:?}");
        assert!(bank.find("cicadas").is_none() && bank.find("birds_ambient").is_none(), "an old short loop still ships");
    }

    /// The savanna's insects come in bursts with gaps (never a drone), and the desert and the savanna sound apart:
    /// the desert near silence, the savanna full of birds. `--nocapture` prints how each runs.
    #[test]
    fn insects_come_in_bursts_and_the_dry_country_sounds_apart() {
        let quiet = Scene { master: 1.0, temp: 0.8, right: [1.0, 0.0], ..Scene::default() };
        let seconds = 150.0;
        let envelope = |scene: Scene| {
            let out = play(&scene, seconds);
            out[48_000 * 2 * 2..].chunks(48_000 * 2).map(rms).collect::<Vec<f32>>()
        };
        // cicadas in the heat, alone: bursts, then quiet
        let e = envelope(Scene { cicadas: 0.6, birdsong: Birdsong::Savanna, ..quiet });
        let top = e.iter().fold(0.0f32, |m, &v| m.max(v));
        let gaps = e.iter().filter(|&&v| v < 0.1 * top).count() as f32 / e.len() as f32;
        let bursts = e.windows(2).filter(|w| w[0] < 0.3 * top && w[1] >= 0.3 * top).count();
        println!("cicadas: {bursts} bursts in {seconds} s, quiet {:.0}% of the time, at most {top:.4} rms", 100.0 * gaps);
        assert!(gaps > 0.3, "cicadas without gaps: quiet only {:.0}% of the time", 100.0 * gaps);
        assert!((2..=14).contains(&bursts), "{bursts} bursts of cicadas in {seconds} s");
        // a day in each
        let desert = Scene { wind: 0.35, gust: 0.4, birds: 0.35, birdsong: Birdsong::Desert, ..quiet };
        let savanna = Scene { wind: 0.35, gust: 0.4, birds: 0.7, cicadas: 0.6, birdsong: Birdsong::Savanna, ..quiet };
        let (d, s) = (envelope(desert), envelope(savanna));
        let mean = |e: &[f32]| (e.iter().map(|v| v * v).sum::<f32>() / e.len() as f32).sqrt();
        // (the wind blows in both alike: each place's own sound is what is over it)
        let wind = mean(&envelope(Scene { wind: 0.35, gust: 0.4, birdsong: Birdsong::Woodland, ..quiet }));
        let own = |e: &[f32]| (mean(e).powi(2) - wind * wind).max(0.0).sqrt();
        // (how much it moves: the spread of its seconds' loudness)
        let spread = |e: &[f32]| {
            let mut v: Vec<f32> = e.iter().map(|x| 20.0 * x.max(1e-6).log10()).collect();
            v.sort_by(f32::total_cmp);
            v[v.len() * 9 / 10] - v[v.len() / 10]
        };
        println!("a day in the desert:  rms {:.4} ({:5.1} dBFS), its seconds spread {:.1} dB", mean(&d), 20.0 * mean(&d).log10(), spread(&d));
        println!("a day on the savanna: rms {:.4} ({:5.1} dBFS), its seconds spread {:.1} dB", mean(&s), 20.0 * mean(&s).log10(), spread(&s));
        println!("over the wind ({wind:.4}): the desert's own {:.4}, the savanna's own {:.4}", own(&d), own(&s));
        assert!(own(&d) < 0.6 * own(&s), "the desert ({}) not much quieter than the savanna ({})", own(&d), own(&s));
        assert!(own(&d) > 0.002, "the desert silent under its wind: {}", own(&d));
        // a night in the desert: a cricket now and then, not a chorus
        // (the crickets' own share: the night with them over the night without)
        let crickets = |birdsong| {
            let night = |crickets| Scene { wind: 0.2, gust: 0.3, crickets, birdsong, ..quiet };
            (mean(&envelope(night(0.25))).powi(2) - mean(&envelope(night(0.0))).powi(2)).max(0.0).sqrt()
        };
        let (dry, chorus) = (crickets(Birdsong::Desert), crickets(Birdsong::Open));
        println!("crickets at night: the desert's {dry:.4}; the same in open country (the chorus) {chorus:.4}");
        assert!(dry < 0.7 * chorus, "the desert's night as full of crickets as the plains'");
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

    /// The default loudness is the old scale's 20% (the level players found right; the old default, 70%, was too
    /// loud): 3.5 times quieter than the old default, 11 dB, with the game's own volumes full. `--nocapture` prints
    /// where some places land at the default.
    #[test]
    fn the_default_plays_as_the_old_twenty_percent() {
        let default = crate::soundscape::DEFAULT_SOUND * crate::soundscape::SOUND_SCALE;
        assert!((default - 0.2).abs() < 1e-6, "the default plays at {default}, not the old 20%");
        let quiet = Scene { temp: 0.6, right: [1.0, 0.0], ..Scene::default() };
        let level = |scene: Scene| rms(&play(&scene, 16.0)[48_000 * 4..]);
        for (name, scene) in [
            ("a woodland in a breeze", Scene { wind: 0.6, gust: 0.8, leaves: 1.0, birds: 1.0, ..quiet }),
            ("by a waterfall", Scene { falls: 1.0, ..quiet }),
            ("a gale on a ridge", Scene { wind: 1.0, gust: 1.0, howl: 1.0, ..quiet }),
        ] {
            let (now, was) = (level(Scene { master: default, ..scene }), level(Scene { master: 0.7, ..scene }));
            println!(
                "loudness (rms) at the default: {name:<24} {now:.4} ({:5.1} dBFS), {:+.1} dB from the old default",
                20.0 * now.log10(),
                20.0 * (now / was).log10()
            );
            assert!(now < was * 0.4, "{name}: {now} against {was} at the old default");
            assert!(now > 0.002, "{name} barely heard at the default: {now}");
        }
    }

    /// Flying: the air's rush grows with the speed (a gale's loudness at full speed, not past it), and the place
    /// below fades with the height: low down still heard (dulled), far above gone.
    #[test]
    fn flying_rushes_with_the_speed_and_leaves_the_land_below() {
        let quiet = Scene { master: 0.2, temp: 0.6, right: [1.0, 0.0], ..Scene::default() };
        let level = |scene: Scene| rms(&play(&scene, 12.0)[48_000 * 4..]);
        let woods = Scene { wind: 0.3, gust: 0.5, leaves: 1.0, birds: 1.0, ..quiet };
        let gale = level(Scene { wind: 1.0, gust: 1.0, howl: 1.0, ..quiet });
        let slow = level(Scene { flight: 1.0, airspeed: 0.1, ..quiet });
        let fast = level(Scene { flight: 1.0, airspeed: 1.0, ..quiet });
        let db = |a: f32, b: f32| 20.0 * (a / b).log10();
        println!("flying: slow {:+.1} dB, fast {:+.1} dB against a gale on a ridge", db(slow, gale), db(fast, gale));
        assert!(fast > 2.0 * slow, "the rush grows with the speed: {slow} to {fast}");
        assert!(db(fast, gale) > -6.0 && db(fast, gale) < 3.0, "full speed about a gale: {:+.1} dB", db(fast, gale));
        let ground = level(woods);
        // (the woods' own part: what flying alone, the rush and the wind, adds taken off as energy)
        let below = |aloft: f32| {
            let with = level(Scene { flight: 1.0, aloft, ..woods });
            let air = level(Scene { flight: 1.0, aloft, ..Scene { wind: woods.wind, gust: woods.gust, ..quiet } });
            (with * with - air * air).max(0.0).sqrt()
        };
        let (low, high) = (below(0.1), below(1.0));
        println!("the woods below: low {:+.1} dB, far above {:+.1} dB", db(low, ground), db(high, ground));
        assert!(low > 0.3 * ground && low < ground, "low down the woods still heard, dulled");
        assert!(high < 0.35 * ground, "far above the woods all but gone (what is left is the rush and the wind)");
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

    /// James's five places (soundscape::previews, feedback 36), through the map's streams, the env and the scene to
    /// the water's beds: a stream 2 wide babbles and nothing else; a river 6 wide rushes; one 20 wide roars with the
    /// rush under it; a still pond laps (the shore) and plays no stream; a big waterfall plays the big falls' bed. No
    /// river's bed is the block scan's brook or the shore's lapping. `--nocapture` prints each bed's gain.
    #[test]
    fn each_river_plays_in_the_beds_of_its_size() {
        let mut places = std::collections::HashMap::new();
        for (name, biome, _, mut tune) in crate::soundscape::previews() {
            if name.starts_with("river-") {
                let mut e = crate::env::Env { habitat: crate::habitat::habitat(biome), ..crate::env::Env::default() };
                tune(&mut e);
                places.insert(name, (crate::soundscape::scene(&e, 1.0, 0.0), water_beds(&crate::soundscape::scene(&e, 1.0, 0.0))));
            }
        }
        println!("water beds (gain)   babble  rush   roar   brook  shore  f.near f.far  f.big");
        for name in ["river-stream-2", "river-6", "river-20", "river-pond", "river-falls-big", "river-mouth-13", "river-fast-gorge", "river-bigfall-spot", "river-cascade-small"] {
            let b = places[name].1;
            let g = [b.babble, b.rush, b.roar, b.brook, b.shore, b.falls_near, b.falls_far, b.falls_big].map(|w| w.gain);
            println!("{name:<18} {}", g.map(|x| format!("{x:6.3}")).join(" "));
        }
        let none = |w: Wet| w.gain < 1e-4;
        let (scene, b) = places["river-stream-2"];
        assert!(b.babble.gain > 0.2 && none(b.rush) && none(b.roar), "a stream 2 wide: {b:?}");
        assert!(scene.babble_far < 0.35 && scene.stream_slow < 0.5, "heard from its bank, running: {scene:?}");
        let (scene, b) = places["river-6"];
        assert!(b.rush.gain > 0.3 && none(b.babble), "a river 6 wide: {b:?}");
        assert!(b.roar.gain > 0.03 && scene.river < 0.5 * scene.rush, "a river 6 wide rushes, the roar coming in: {scene:?}");
        let (scene, b) = places["river-20"];
        assert!(b.roar.gain > 0.5 && none(b.babble), "a river 20 wide: {b:?}");
        // (the rush under the roar: 6 dB down at the source, a little more by its size and reach)
        let under = 20.0 * (scene.rush / scene.river).log10();
        assert!((-8.0..=-4.0).contains(&under), "the rush {under:+.1} dB under the roar");
        // (Ranges' widest round James's mouth mostly roars; its fastest mid river roars, brighter)
        let (mouth, b) = places["river-mouth-13"];
        assert!(b.roar.gain > 0.2 && mouth.river > 1.3 * mouth.rush && none(b.babble), "the mouth: {mouth:?} {b:?}");
        let (gorge, b) = places["river-fast-gorge"];
        assert!(b.roar.gain > 0.5 && gorge.river > 1.6 * gorge.rush && none(b.babble), "the gorge: {gorge:?} {b:?}");
        assert!(gorge.stream_slow < 0.05 && mouth.stream_slow > 0.4 && b.roar.air > water_beds(&mouth).roar.air, "{gorge:?} {mouth:?}");
        let (scene, b) = places["river-pond"];
        assert!(scene.babble + scene.rush + scene.river == 0.0, "a pond is no stream: {scene:?}");
        assert!(b.shore.gain > 0.1, "a pond laps: {b:?}");
        let (_, b) = places["river-falls-big"];
        assert!(b.falls_big.gain > 0.3 && b.falls_near.gain < 1e-3 && b.falls_far.gain < 1e-3, "a big fall: {b:?}");
        for name in ["river-stream-2", "river-6", "river-20", "river-falls-big", "river-mouth-13", "river-fast-gorge"] {
            let b = places[name].1;
            assert!(none(b.brook) && none(b.shore), "{name}: the brook or the shore under a river: {b:?}");
        }
        // (slow water and far water duller: the low-pass shut down from 18 kHz)
        let at = |far: f32, slow: f32| water_beds(&Scene { rush: 0.5, rush_far: far, stream_slow: slow, ..Scene::default() }).rush.air;
        assert!(at(0.0, 0.0) > 17_000.0 && at(0.0, 1.0) < 3_100.0 && at(0.9, 0.0) < 4_000.0, "{} {} {}", at(0.0, 0.0), at(0.0, 1.0), at(0.9, 0.0));
    }

    /// The seed's tallest fall (James's rs-bigfall: 16 high, 3.1 wide, a fast stream 3.1 wide at its foot) plays
    /// the big waterfall's bed, plainly over the stream, from beside it out to 30 blocks (`river-bigfall-spot`); a cascade's step 5 high
    /// splashes in the falls' near bed close by. (James heard nothing there on 3137861: the map's fall came in at
    /// 0.06, and the game's own falling water wasn't heard where the map is read.)
    #[test]
    fn a_big_fall_is_plain_and_a_cascade_splashes() {
        use crate::rivers::{Water, fall_heard, stream_voices};
        let beds = |fall: crate::rivers::Fall, stream: bool| {
            let mut e = crate::env::Env { habitat: crate::habitat::habitat("minecraft:river"), ..crate::env::Env::default() };
            if stream {
                let water = Water { width: 3.1, speed: 2.87, dir: [1.0, 0.0], distance: 9.0, spacing: 8.0 };
                e.hear_streams(&stream_voices([water]), 1.0);
            }
            (e.far_falls, e.falls_dir, e.falls_big, e.falls_close) = (fall.level, fall.dir, fall.size, fall.close);
            water_beds(&crate::soundscape::scene(&e, 1.0, 0.0))
        };
        println!("rs-bigfall (gain)  falls near  far    big    babble");
        let mut big = Vec::new();
        for d in [5.0f32, 15.0, 30.0, 60.0] {
            let b = beds(fall_heard(16.0, 3.1, d, [0.6, -0.8]), true);
            println!("{d:>4} blocks off      {:6.3} {:6.3} {:6.3} {:6.3}", b.falls_near.gain, b.falls_far.gain, b.falls_big.gain, b.babble.gain);
            big.push(b);
        }
        // (beside it and at the camera the big bed in full, 6 dB and more over the stream, at 30 still 3.5 dB over
        // it; heard at 60)
        for (b, (d, over)) in big.iter().zip([(5, 2.0), (15, 2.0), (30, 1.5)]) {
            assert!(b.falls_big.gain > 0.7 && b.falls_big.gain > over * b.babble.gain, "{d} blocks off: {b:?}");
            assert!(b.falls_near.gain < 1e-3 && b.falls_far.gain < 1e-3);
        }
        assert!(big[3].falls_big.gain > 0.3, "60 blocks off: {:?}", big[3]);
        // (a cascade's step, 5 high, 2 wide: its splash at hand, the far bed's hush under it, no big bed)
        println!("small cascade      falls near  far    big");
        for d in [3.0f32, 10.0, 30.0] {
            let b = beds(fall_heard(5.0, 2.0, d, [1.0, 0.0]), false);
            println!("{d:>4} blocks off      {:6.3} {:6.3} {:6.3}", b.falls_near.gain, b.falls_far.gain, b.falls_big.gain);
            if d == 3.0 {
                assert!(b.falls_near.gain > 0.3 && b.falls_near.gain > 3.0 * b.falls_far.gain && b.falls_big.gain < 1e-3, "{b:?}");
            }
            if d == 30.0 {
                assert!(b.falls_near.gain + b.falls_far.gain < 0.2, "{b:?}");
            }
        }
        // (and from where the fall is: west is the right hand facing south)
        let b = beds(fall_heard(16.0, 3.1, 15.0, [-1.0, 0.0]), false);
        assert!(b.falls_big.pan > 0.99, "{b:?}");
    }

    /// Without Ranges, the blocks show the rivers (rivers.rs `block_streams`): the same beds by the same widths, a
    /// river of standing source blocks as much as a running one; a pond nothing.
    #[test]
    fn the_blocks_alone_give_each_river_its_beds() {
        use crate::rivers::{RUNNING, STILL, block_streams, stream_voices, tests::{EYE, land, river}};
        let beds = |cols: &crate::rivers::Columns| {
            let mut e = crate::env::Env { habitat: crate::habitat::habitat("minecraft:river"), ..crate::env::Env::default() };
            e.hear_streams(&stream_voices(block_streams(cols, EYE)), 1.0);
            water_beds(&crate::soundscape::scene(&e, 1.0, 0.0))
        };
        let on = |w: Wet| w.gain > 0.05;
        for (name, cols, want) in [
            ("a stream 2 wide, running", river(2, 4, RUNNING), [true, false, false]),
            // (a vanilla river 6 wide rushes, the roar coming in; 20 wide roars over the rush)
            ("a river 6 wide, standing", river(6, 4, STILL), [false, true, true]),
            ("a river 20 wide, standing", river(20, 4, STILL), [false, true, true]),
        ] {
            let b = beds(&cols);
            println!("the blocks: {name:<26} babble {:.3} rush {:.3} roar {:.3}", b.babble.gain, b.rush.gain, b.roar.gain);
            assert_eq!([on(b.babble), on(b.rush), on(b.roar)], want, "{name}: {b:?}");
        }
        let pond = land(80, |x, z| if (x - 6) * (x - 6) + z * z <= 12 { STILL } else { crate::rivers::DRY });
        let b = beds(&pond);
        assert!(!on(b.babble) && !on(b.rush) && !on(b.roar), "a pond: {b:?}");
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
