//! The soundscape, made as it plays: nothing is recorded. Wind is noise shaped by the gusts (a hiss in leaves, a
//! moan over a ridge, a low breath in a cave); a brook is hundreds of little bubbles; a shore is slow washes;
//! crickets chirp at a rate that follows the temperature; birds, owls and frogs sing phrases put together note by
//! note from a few rules a species, each from its own place round the listener. Every layer follows the `Scene` the
//! game gives it many times a second, so the sound moves with the player: under the trees, out on the ridge, into
//! the cave, without a seam.
//!
//! Nothing here touches the game or the sound card: `render` fills a buffer, and the tests and the preview tool
//! listen to it.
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
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n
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

/// One cricket: three quick pulses, a pause, again; its own pitch, pace and place.
#[derive(Default, Clone, Copy)]
struct Cricket {
    hz: f32,
    pace: f32,
    /// Seconds into its chirp's cycle.
    at: f32,
    phase: f32,
    amp: f32,
    dir: [f32; 2],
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
    /// Brighter: more overtones (a gull, a jungle bird).
    Reed,
    /// A crow: a buzz with breath in it.
    Caw,
    /// A frog: a low tone chopped thirty times a second.
    Croak,
    /// An owl: a pure low note with breath round it.
    Hoot,
    /// A drop of water: struck, then gone.
    Drop,
}

/// A phrase being sung: a bird's, an owl's, a frog's, or a single drop.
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
    filter: Svf,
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
const CRICKETS: usize = 6;
const VOICES: usize = 14;

pub struct Synth {
    rate: f32,
    rng: Rng,
    /// The scene as heard: it follows the scene given over a moment, so nothing steps.
    now: Scene,
    time: f64,
    // wind
    wind_pink: [Pink; 2],
    wind_body: [Svf; 2],
    howl: Svf,
    howl_pink: Pink,
    leaves_high: [Svf; 2],
    leaves_band: [Svf; 2],
    cave: f32,
    cave_low: Svf,
    /// A slow wander of its own, for the moan's pitch.
    drift: f32,
    // water
    blips: [Blip; BLIPS],
    hiss_pink: Pink,
    hiss: Svf,
    roar_pink: Pink,
    roar: Svf,
    wash_pink: [Pink; 2],
    wash: [Svf; 2],
    /// Seconds into the wave on the shore, and how long this one is.
    wave_at: f32,
    wave_every: f32,
    // insects
    crickets: [Cricket; CRICKETS],
    cricket_wash: Svf,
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
    pack: Pack,
}

/// The layers the pack's other mods bring (Scene's last part): the big water, the hot ground, the ice, the rain on
/// what it falls on. None of them is in vanilla's sounds or Big Skies' (no thunder here: the sky plays its own).
#[derive(Default)]
struct Pack {
    river_pink: [Pink; 2],
    river_low: [Svf; 2],
    river_band: [Svf; 2],
    surf_pink: [Pink; 2],
    surf_low: [Svf; 2],
    surf_at: f32,
    surf_every: f32,
    hiss_pink: Pink,
    hiss: Svf,
    bubbles: [Blip; 10],
    geyser_pink: [Pink; 2],
    geyser_band: [Svf; 2],
    geyser_low: Svf,
    /// The creak sounding: its pitch, phase, seconds left and long; the wait for the next; a crack's burst.
    creak_hz: f32,
    creak_phase: f32,
    creak_left: f32,
    creak_len: f32,
    creak_wait: f32,
    creak_body: Svf,
    crack: f32,
    crack_band: Svf,
    /// The drops: each ear's tap (a decaying click), filtered bright for leaves and sharp for rock.
    tap: [[f32; 2]; 2],
    patter_band: [[Svf; 2]; 2],
}

impl Pack {
    #[allow(clippy::too_many_arguments)]
    fn block(&mut self, rng: &mut Rng, now: &Scene, rate: f32, frames: usize, left: &mut [f32], right: &mut [f32], send: &mut [f32]) {
        let dt = frames as f32 / rate;
        let open = 1.0 - now.enclosed;
        let pan = |p: f32| ears([p, 0.0], [1.0, 0.0]);
        // ---- a big river: a deep, steady roar, the more of it the bigger the river
        if now.river > 0.003 {
            let (l, r) = pan(now.river_pan);
            let gain = now.river * 0.22 * (0.4 + 0.6 * open);
            for side in 0..2 {
                self.river_low[side].tune(210.0 + side as f32 * 25.0, 0.7, rate);
                self.river_band[side].tune(620.0 + side as f32 * 60.0, 0.6, rate);
            }
            for i in 0..frames {
                for side in 0..2 {
                    let pink = self.river_pink[side].next(rng.signed());
                    let (low, _, _) = self.river_low[side].run(pink);
                    let (_, band, _) = self.river_band[side].run(pink);
                    let s = (low * 1.6 + band * 0.5) * gain;
                    if side == 0 { left[i] += s * (0.35 + 0.65 * l) } else { right[i] += s * (0.35 + 0.65 * r) }
                }
            }
        }
        // ---- surf on a cliffed coast: slow heavy waves that boom against the rock and fall back hissing
        if now.surf > 0.003 {
            if self.surf_every <= 0.0 {
                self.surf_every = 10.0;
            }
            self.surf_at += dt;
            if self.surf_at > self.surf_every {
                self.surf_at = 0.0;
                self.surf_every = rng.range(8.0, 13.0);
            }
            let t = self.surf_at;
            // (a thump as it strikes, then the wash back over a few seconds)
            let boom = (-(t - 0.4).max(0.0) / 0.5).exp() * (t / 0.4).min(1.0);
            let wash = (t / 1.2).min(1.0) * (-(t - 1.2).max(0.0) / 2.6).exp();
            let (l, r) = pan(now.surf_pan);
            let gain = now.surf * (0.03 + 0.42 * boom + 0.14 * wash) * (0.45 + 0.55 * open);
            for side in 0..2 {
                self.surf_low[side].tune(110.0 + 900.0 * wash * (1.0 - boom) + side as f32 * 30.0, 0.55, rate);
            }
            for i in 0..frames {
                for side in 0..2 {
                    let pink = self.surf_pink[side].next(rng.signed());
                    let (low, _, _) = self.surf_low[side].run(pink);
                    let s = low * gain * 2.0;
                    if side == 0 { left[i] += s * (0.4 + 0.6 * l) } else { right[i] += s * (0.4 + 0.6 * r) }
                }
            }
        }
        // ---- hot springs: a steady hiss of steam and the slow plop of bubbles breaking in the pools
        if now.springs > 0.003 {
            let (l, r) = pan(now.springs_pan);
            let births = now.springs * 9.0 * dt;
            let mut owed = births.floor() as u32 + u32::from(rng.unit() < births.fract());
            for b in &mut self.bubbles {
                if owed == 0 {
                    break;
                }
                if b.amp < 0.0008 {
                    owed -= 1;
                    let hz = rng.range(140.0, 420.0);
                    let seconds = rng.range(0.04, 0.12);
                    let side = rng.signed() * 0.4;
                    *b = Blip {
                        phase: 0.0,
                        step: hz / rate,
                        rise: 1.0 + rng.range(0.5, 1.5) / (seconds * 2.0 * rate),
                        amp: rng.range(0.05, 0.13),
                        decay: (-1.0 / (seconds * rate)).exp(),
                        left: (l * (1.0 - side)).clamp(0.0, 1.2),
                        right: (r * (1.0 + side)).clamp(0.0, 1.2),
                    };
                }
            }
            self.hiss.tune(4200.0, 0.6, rate);
            let hiss = now.springs * 0.07;
            for i in 0..frames {
                let (_, band, _) = self.hiss.run(self.hiss_pink.next(rng.signed()));
                let (mut sl, mut sr) = (band * hiss * l, band * hiss * r);
                for b in &mut self.bubbles {
                    if b.amp < 0.0008 {
                        continue;
                    }
                    let s = (b.phase * TAU).sin() * b.amp * now.springs.sqrt();
                    b.phase = (b.phase + b.step).fract();
                    b.step *= b.rise;
                    b.amp *= b.decay;
                    sl += s * b.left;
                    sr += s * b.right;
                }
                left[i] += sl * (0.5 + 0.5 * open);
                right[i] += sr * (0.5 + 0.5 * open);
            }
        }
        // ---- a geyser playing: a roar of water and steam, rough and gusting
        if now.geyser > 0.003 {
            let (l, r) = pan(now.geyser_pan);
            for side in 0..2 {
                self.geyser_band[side].tune(900.0 + side as f32 * 120.0, 0.5, rate);
            }
            self.geyser_low.tune(140.0, 0.8, rate);
            let gain = now.geyser * 0.5 * (0.45 + 0.55 * open);
            for i in 0..frames {
                let rough = 0.75 + 0.25 * rng.signed();
                let (low, _, _) = self.geyser_low.run(rng.signed());
                for side in 0..2 {
                    let pink = self.geyser_pink[side].next(rng.signed());
                    let (_, band, _) = self.geyser_band[side].run(pink);
                    let s = (band * 1.2 + low * 0.5) * gain * rough;
                    if side == 0 { left[i] += s * (0.3 + 0.7 * l) } else { right[i] += s * (0.3 + 0.7 * r) }
                }
            }
        }
        // ---- glacier ice: now and then a long low creak, sometimes a sharp crack far off in it
        if now.creak > 0.003 {
            if self.creak_left <= 0.0 {
                self.creak_wait -= dt;
                if self.creak_wait <= 0.0 {
                    self.creak_wait = rng.range(3.0, 9.0) / now.creak.max(0.5);
                    // (the first a creak: a crack alone is over in a moment)
                    if self.creak_hz > 0.0 && rng.unit() < 0.3 {
                        self.crack = rng.range(0.5, 1.0);
                    } else {
                        self.creak_len = rng.range(0.6, 1.8);
                        self.creak_left = self.creak_len;
                        self.creak_hz = rng.range(55.0, 120.0);
                    }
                }
            }
            self.creak_body.tune(self.creak_hz * 2.5, 3.0, rate);
            self.crack_band.tune(2400.0, 0.8, rate);
            let gain = now.creak * 0.16;
            for i in 0..frames {
                let mut s = 0.0;
                if self.creak_left > 0.0 {
                    self.creak_left -= 1.0 / rate;
                    let u = 1.0 - self.creak_left / self.creak_len;
                    let shape = (u * PI).sin();
                    // (a stick-slip: the pitch wavers and the strain judders)
                    let hz = self.creak_hz * (1.0 + 0.2 * u + 0.05 * rng.signed());
                    self.creak_phase = (self.creak_phase + hz / rate).fract();
                    let buzz = (self.creak_phase * TAU).sin() + 0.5 * (self.creak_phase * 2.0 - 1.0);
                    let (_, band, _) = self.creak_body.run(buzz * (0.6 + 0.4 * rng.signed().abs()));
                    s += band * shape * gain;
                }
                if self.crack > 0.0005 {
                    let (_, band, _) = self.crack_band.run(rng.signed());
                    s += band * self.crack * gain * 1.6;
                    self.crack *= 0.9985;
                }
                left[i] += s;
                right[i] += s;
                send[i] += s * 0.5;
            }
        }
        // ---- rain on what it falls on: a soft bright patter on leaves, sharper ticks on rock (vanilla's rain plays the
        // rest: these are the drops close by)
        for (k, amount) in [(0usize, now.patter_leaves), (1usize, now.patter_rock)] {
            if amount < 0.003 {
                continue;
            }
            let (hz, q, decay, per_second, gain) =
                if k == 0 { (5200.0, 0.9, 0.9, 900.0, 0.12) } else { (3200.0, 1.6, 0.82, 380.0, 0.16) };
            for side in 0..2 {
                self.patter_band[k][side].tune(hz + side as f32 * 300.0, q, rate);
            }
            let p = amount * per_second / rate;
            for i in 0..frames {
                for side in 0..2 {
                    if rng.unit() < p {
                        self.tap[k][side] = rng.range(0.3, 1.0);
                    }
                    let tap = self.tap[k][side];
                    self.tap[k][side] *= decay;
                    let (_, band, _) = self.patter_band[k][side].run(rng.signed() * tap);
                    let s = band * gain * amount.sqrt() * open;
                    if side == 0 { left[i] += s } else { right[i] += s }
                }
            }
        }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// How much of a sound from `dir` each ear gets, the listener's right-hand side being `right`.
fn ears(dir: [f32; 2], right: [f32; 2]) -> (f32, f32) {
    let pan = (dir[0] * right[0] + dir[1] * right[1]).clamp(-1.0, 1.0) * 0.85;
    let angle = (pan + 1.0) * PI * 0.25;
    (angle.cos(), angle.sin())
}

impl Synth {
    pub fn new(rate: f32) -> Self {
        let mut rng = Rng(0x9E37_79B9);
        let mut crickets = [Cricket::default(); CRICKETS];
        for c in &mut crickets {
            let angle = rng.unit() * TAU;
            *c = Cricket {
                hz: rng.range(4100.0, 5000.0),
                pace: rng.range(0.85, 1.2),
                at: rng.unit(),
                phase: 0.0,
                amp: rng.range(0.45, 1.0),
                dir: [angle.cos(), angle.sin()],
            };
        }
        Self {
            rate,
            now: Scene { right: [1.0, 0.0], ..Scene::default() },
            time: 0.0,
            wind_pink: Default::default(),
            wind_body: Default::default(),
            howl: Svf::default(),
            howl_pink: Pink::default(),
            leaves_high: Default::default(),
            leaves_band: Default::default(),
            cave: 0.0,
            cave_low: Svf::default(),
            drift: 0.5,
            blips: [Blip::default(); BLIPS],
            hiss_pink: Pink::default(),
            hiss: Svf::default(),
            roar_pink: Pink::default(),
            roar: Svf::default(),
            wash_pink: Default::default(),
            wash: Default::default(),
            wave_at: 0.0,
            wave_every: 6.0,
            crickets,
            cricket_wash: Svf::default(),
            cicada: Default::default(),
            cicada_at: [0.0, 4.0],
            cicada_shape: [[2.5, 6.0, 2.0, 5.0], [3.0, 8.0, 2.5, 7.0]],
            voices: [Voice::default(); VOICES],
            echo: [Echo::new(rate, 0.0), Echo::new(rate, 0.9)],
            muffle: [0.0; 2],
            left: [0.0; BLOCK],
            right: [0.0; BLOCK],
            send: [0.0; BLOCK],
            pack: Pack::default(),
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
        self.drift += (self.rng.unit() - self.drift) * (dt * 0.25).min(1.0);

        // ---- wind: a body of low noise that swells with the gusts, a hiss in the leaves, a moan on high ground
        let body = now.wind.powf(1.5) * (0.3 + 0.7 * gust) * 0.44 * (0.25 + 0.75 * open);
        let hiss = now.leaves * now.wind.powf(1.2) * (0.12 + 0.88 * gust * gust) * 0.3 * open;
        let moan = now.howl * now.wind * now.wind * gust * 0.2 * open;
        let breath = now.enclosed * 0.11 * (0.75 + 0.25 * (self.time as f32 * 0.8).sin());
        for side in 0..2 {
            let offset = side as f32 * 40.0;
            self.wind_body[side].tune(150.0 + offset + 480.0 * gust * now.wind + 140.0 * now.wind, 0.6, rate);
            self.leaves_high[side].tune(2200.0, 0.5, rate);
            self.leaves_band[side].tune(5000.0 + offset * 8.0 + 1600.0 * gust, 0.7, rate);
        }
        self.howl.tune(360.0 + 240.0 * self.drift + 90.0 * gust, 9.0, rate);
        self.cave_low.tune(95.0, 0.7, rate);
        for i in 0..frames {
            if body > 0.0005 || hiss > 0.0005 {
                for side in 0..2 {
                    let white = self.rng.signed();
                    let pink = self.wind_pink[side].next(white);
                    let (_, band, _) = self.wind_body[side].run(pink);
                    let (_, _, high) = self.leaves_high[side].run(white);
                    let (_, leaf, _) = self.leaves_band[side].run(high);
                    let s = band * body * 2.4 + leaf * hiss * 0.5;
                    if side == 0 { self.left[i] += s } else { self.right[i] += s }
                }
            }
            if moan > 0.0005 {
                let pink = self.howl_pink.next(self.rng.signed());
                let (_, band, _) = self.howl.run(pink);
                self.left[i] += band * moan;
                self.right[i] += band * moan;
            }
            if breath > 0.0005 {
                self.cave = self.cave * 0.995 + self.rng.signed() * 0.05;
                let (low, _, _) = self.cave_low.run(self.cave);
                self.left[i] += low * breath;
                self.right[i] += low * breath;
                self.send[i] += low * breath * 0.3;
            }
        }

        // ---- water: bubbles for a brook, a roar for a fall, slow washes for a shore
        let water_ears = ears([now.water_pan, 0.0], [1.0, 0.0]);
        let running = (now.brook + now.falls).min(1.5);
        if running > 0.003 {
            let births = running * 70.0 * dt;
            let mut owed = births.floor() as u32 + u32::from(self.rng.unit() < births.fract());
            for blip in &mut self.blips {
                if owed == 0 {
                    break;
                }
                if blip.amp < 0.0008 {
                    owed -= 1;
                    let hz = 380.0 * 2f32.powf(self.rng.unit() * 3.1) * (1.0 - 0.35 * now.falls.min(1.0));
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
        self.roar.tune(420.0, 0.45, rate);
        let (brook_hiss, fall_roar) = (now.brook * 0.09, now.falls * 0.45);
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
            if fall_roar > 0.0005 {
                let (_, band, _) = self.roar.run(self.roar_pink.next(self.rng.signed()));
                l += band * fall_roar * water_ears.0;
                r += band * fall_roar * water_ears.1;
            }
            self.left[i] += l * running.min(1.0).sqrt() * water_open;
            self.right[i] += r * running.min(1.0).sqrt() * water_open;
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

        // ---- the pack's layers: the big water, the hot ground, the ice, the rain on what it falls on
        self.pack.block(&mut self.rng, &now, rate, frames, &mut self.left, &mut self.right, &mut self.send);

        // ---- insects: crickets by night (faster when it is warm), cicadas in the heat of the day
        if now.crickets > 0.003 {
            // a chirp of three pulses; as many chirps a second as the warmth gives
            let chirps = 1.1 + 2.7 * now.temp;
            let (pulse, rest) = (0.017, 0.013);
            self.cricket_wash.tune(4600.0, 6.0, rate);
            let wash = now.crickets * 0.02 * open;
            for (n, cricket) in self.crickets.iter_mut().enumerate() {
                let level = (now.crickets * CRICKETS as f32 - n as f32).clamp(0.0, 1.0) * cricket.amp * 0.05 * open;
                let cycle = 1.0 / (chirps * cricket.pace);
                let step = cricket.hz / rate;
                let (l, r) = ears(cricket.dir, now.right);
                for i in 0..frames {
                    cricket.at += 1.0 / rate;
                    if cricket.at >= cycle {
                        cricket.at -= cycle;
                    }
                    let within = cricket.at % (pulse + rest);
                    if level > 0.0003 && cricket.at < 3.0 * (pulse + rest) && within < pulse {
                        let window = (within / pulse * PI).sin();
                        cricket.phase = (cricket.phase + step).fract();
                        let s = (cricket.phase * TAU).sin() * window * window * level;
                        self.left[i] += s * l;
                        self.right[i] += s * r;
                    }
                }
            }
            let throb = self.time as f32 * 27.0 * TAU;
            for i in 0..frames {
                let (_, band, _) = self.cricket_wash.run(self.rng.signed());
                let s = band * wash * (0.55 + 0.45 * (throb + i as f32 / rate * 27.0 * TAU).sin());
                self.left[i] += s;
                self.right[i] += s;
            }
        }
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
        let birdsong = now.birdsong;
        start(&mut self.rng, &mut self.voices, 0.5 * now.birds, &|rng| bird(rng, birdsong));
        start(&mut self.rng, &mut self.voices, 0.04 * now.owls, &owl);
        start(&mut self.rng, &mut self.voices, 0.45 * now.frogs, &croak);
        start(&mut self.rng, &mut self.voices, 0.1 * now.frogs, &peeper);
        start(&mut self.rng, &mut self.voices, 0.4 * now.drips, &drop);
        let woods = (0.1 + 0.25 * now.leaves).min(0.35);
        for voice in &mut self.voices {
            if !voice.on {
                continue;
            }
            let (l, r) = ears(voice.dir, now.right);
            if voice.timbre == Timbre::Caw {
                voice.filter.tune(1500.0, 2.0, rate);
            }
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
                        Timbre::Reed => p.sin() + 0.45 * (2.0 * p).sin() + 0.25 * (3.0 * p).sin(),
                        Timbre::Hoot => p.sin() + 0.08 * (2.0 * p).sin() + 0.05 * self.rng.signed(),
                        Timbre::Caw => {
                            let buzz = voice.phase * 2.0 - 1.0 + 0.5 * self.rng.signed();
                            voice.filter.run(buzz).1 * 1.6
                        }
                        Timbre::Croak => {
                            let chop = (t * 30.0 * TAU).sin().max(0.0);
                            (p.sin() + 0.6 * (2.0 * p + 0.5).sin()) * chop * chop
                        }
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

fn bird(rng: &mut Rng, song: Birdsong) -> Voice {
    // which songs a place has, and how often each
    let songs: &[(u8, u32)] = match song {
        Birdsong::Woodland => &[(0, 4), (1, 3), (2, 4), (3, 1), (4, 3)],
        Birdsong::Open => &[(4, 5), (1, 3), (0, 2), (2, 1)],
        Birdsong::Northern => &[(5, 3), (0, 2), (4, 1)],
        Birdsong::Jungle => &[(6, 4), (1, 3), (2, 3), (7, 2)],
        Birdsong::Coast => &[(8, 5), (4, 1)],
    };
    let total: u32 = songs.iter().map(|s| s.1).sum();
    let mut pick = rng.below(total);
    let mut kind = songs[0].0;
    for &(k, share) in songs {
        kind = k;
        if pick < share {
            break;
        }
        pick -= share;
    }
    // each bird sings a little higher or lower than the next
    let key = rng.range(0.88, 1.14);
    let mut notes = [Note::default(); 16];
    let (timbre, count) = match kind {
        // a tit: two notes, see-saw
        0 => {
            let n = 2 + 2 * rng.below(3) as usize;
            let (high, low) = (4300.0 * key, 3350.0 * key);
            let pace = rng.range(0.09, 0.13);
            for (i, slot) in notes[..n].iter_mut().enumerate() {
                let hz = if i % 2 == 0 { high } else { low };
                *slot = note(hz, hz * 0.985, pace, pace * 0.5);
            }
            (Timbre::Whistle, n)
        }
        // a warbler: a quick falling trill
        1 => {
            let n = 8 + rng.below(8) as usize;
            let (top, bottom) = (5900.0 * key, rng.range(3800.0, 4600.0) * key);
            for (i, slot) in notes[..n].iter_mut().enumerate() {
                let hz = lerp(top, bottom, i as f32 / (n - 1) as f32);
                *slot = Note { amp: 0.16, ..note(hz * 1.09, hz, 0.036, 0.022) };
            }
            (Timbre::Whistle, n)
        }
        // a thrush: slow, fluting, each note sliding into place
        2 => {
            const SCALE: [f32; 6] = [1760.0, 1976.0, 2217.0, 2637.0, 2960.0, 3322.0];
            let n = 3 + rng.below(4) as usize;
            for slot in &mut notes[..n] {
                let hz = SCALE[rng.below(6) as usize] * key;
                *slot = Note { vibrato: 0.012, amp: 0.22, ..note(hz * rng.range(0.9, 1.12), hz, rng.range(0.14, 0.3), rng.range(0.05, 0.13)) };
            }
            (Timbre::Whistle, n)
        }
        // a cuckoo, far off
        3 => {
            let n = 2 * (1 + rng.below(3) as usize);
            for pair in notes[..n].chunks_mut(2) {
                pair[0] = Note { amp: 0.3, ..note(668.0 * key, 660.0 * key, 0.2, 0.13) };
                pair[1] = Note { amp: 0.3, ..note(528.0 * key, 520.0 * key, 0.28, 0.75) };
            }
            (Timbre::Whistle, n)
        }
        // a sparrow: quick rising chirps
        4 => {
            let n = 1 + rng.below(4) as usize;
            for slot in &mut notes[..n] {
                *slot = note(2800.0 * key, rng.range(4200.0, 4900.0) * key, rng.range(0.045, 0.07), rng.range(0.07, 0.16));
            }
            (Timbre::Whistle, n)
        }
        // a crow
        5 => {
            let n = 2 + rng.below(2) as usize;
            for slot in &mut notes[..n] {
                let hz = rng.range(500.0, 610.0);
                *slot = Note { amp: 0.34, ..note(hz, hz * 0.9, rng.range(0.2, 0.3), 0.16) };
            }
            (Timbre::Caw, n)
        }
        // a jungle bird: rising whoops
        6 => {
            let n = 1 + rng.below(3) as usize;
            for slot in &mut notes[..n] {
                *slot = Note { amp: 0.22, ..note(720.0 * key, 1500.0 * key, 0.3, 0.22) };
            }
            (Timbre::Reed, n)
        }
        // a jungle bird: one long, slow trill
        7 => {
            let n = 12 + rng.below(4) as usize;
            let hz = rng.range(2300.0, 3000.0) * key;
            for slot in &mut notes[..n] {
                *slot = Note { amp: 0.17, ..note(hz, hz * 1.12, 0.06, 0.05) };
            }
            (Timbre::Reed, n)
        }
        // a gull: a rising cry, then falling ones
        _ => {
            let n = 2 + rng.below(3) as usize;
            notes[0] = Note { amp: 0.2, ..note(1050.0 * key, 1650.0 * key, 0.2, 0.08) };
            for slot in &mut notes[1..n] {
                *slot = Note { amp: 0.2, ..note(1650.0 * key, 1100.0 * key, 0.26, 0.12) };
            }
            (Timbre::Reed, n)
        }
    };
    let mut v = voice(rng, timbre, &notes[..count], 5.0, 45.0);
    v.gain *= 1.3;
    v
}

fn owl(rng: &mut Rng) -> Voice {
    let hz = rng.range(320.0, 370.0);
    let hoot = |seconds: f32, gap: f32| Note { amp: 0.5, ..note(hz, hz * 0.96, seconds, gap) };
    voice(rng, Timbre::Hoot, &[hoot(0.3, 0.14), hoot(0.15, 0.07), hoot(0.15, 0.32), hoot(0.5, 0.0)], 14.0, 50.0)
}

fn croak(rng: &mut Rng) -> Voice {
    let hz = rng.range(380.0, 560.0);
    let n = 1 + rng.below(3) as usize;
    let mut notes = [Note::default(); 16];
    for slot in &mut notes[..n] {
        *slot = Note { amp: 0.3, ..note(hz, hz * 0.93, rng.range(0.22, 0.4), rng.range(0.15, 0.3)) };
    }
    voice(rng, Timbre::Croak, &notes[..n], 4.0, 28.0)
}

fn peeper(rng: &mut Rng) -> Voice {
    let hz = rng.range(2400.0, 2800.0);
    let n = 4 + rng.below(8) as usize;
    let pace = rng.range(0.4, 0.7);
    let mut notes = [Note::default(); 16];
    for slot in &mut notes[..n] {
        *slot = Note { amp: 0.13, ..note(hz, hz * 1.2, 0.1, pace) };
    }
    voice(rng, Timbre::Whistle, &notes[..n], 6.0, 30.0)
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
            ("brook", Scene { brook: 0.8, ..quiet }),
            ("falls", Scene { falls: 0.8, ..quiet }),
            ("shore", Scene { shore: 0.8, ..quiet }),
            ("crickets", Scene { crickets: 0.8, ..quiet }),
            ("cicadas", Scene { cicadas: 0.8, ..quiet }),
            ("cave", Scene { enclosed: 1.0, drips: 1.0, ..quiet }),
            ("river", Scene { river: 0.8, ..quiet }),
            ("surf", Scene { surf: 0.8, ..quiet }),
            ("springs", Scene { springs: 0.8, ..quiet }),
            ("geyser", Scene { geyser: 0.8, ..quiet }),
            ("ice", Scene { creak: 1.0, ..quiet }),
            ("rain on leaves", Scene { patter_leaves: 0.8, ..quiet }),
            ("rain on rock", Scene { patter_rock: 0.8, ..quiet }),
        ] {
            let level = rms(&play(&scene, 8.0)[48_000 * 2..]);
            assert!(level > 0.0008, "{name}: {level}");
        }
    }

    /// The pack's layers sit among the others (docs/modpack-synergy.md): each at full is heard, none louder than
    /// twice a waterfall up close (the loudest layer there was), and all of them at once with everything else still
    /// fits under full scale.
    #[test]
    fn the_pack_layers_are_balanced_with_the_rest() {
        let quiet = Scene { master: 1.0, temp: 0.6, right: [1.0, 0.0], ..Scene::default() };
        let level = |scene: Scene| rms(&play(&scene, 24.0)[48_000 * 4..]);
        let falls = level(Scene { falls: 1.0, ..quiet });
        let mut report = vec![("falls", falls)];
        for (name, scene) in [
            ("river", Scene { river: 1.0, ..quiet }),
            ("surf", Scene { surf: 1.0, ..quiet }),
            ("springs", Scene { springs: 1.0, ..quiet }),
            ("geyser", Scene { geyser: 1.0, ..quiet }),
            ("ice", Scene { creak: 1.0, ..quiet }),
            ("rain on leaves", Scene { patter_leaves: 1.0, ..quiet }),
            ("rain on rock", Scene { patter_rock: 1.0, ..quiet }),
        ] {
            let l = level(scene);
            report.push((name, l));
            assert!(l > 0.05 * falls && l < 2.0 * falls, "{name} {l} against falls {falls}");
        }
        println!("loudness (rms, full): {report:?}");
        let all = Scene {
            wind: 1.0, gust: 1.0, leaves: 1.0, falls: 1.0, brook: 1.0, birds: 1.0, river: 1.0, surf: 1.0, springs: 1.0,
            geyser: 1.0, creak: 1.0, patter_leaves: 1.0, patter_rock: 1.0, ..quiet
        };
        assert!(play(&all, 10.0).iter().all(|s| s.is_finite() && s.abs() < 1.0));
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
