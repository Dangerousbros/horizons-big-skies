//! Playing the recorded sounds (`bank.rs`): beds looped without a seam, and one-shots placed round the listener.
//!
//! - A **bed** runs on a read head through its file. Near the end a second head starts at a random point in the
//!   file's first third, and the two cross over the file's `fade` seconds with equal-power gains, so a minute of
//!   recording never repeats the same way. A wide bed (wind, rain, insects, birds) runs two heads apart, one an ear,
//!   so it surrounds the listener. A bed from somewhere (a river, a fall, a geyser) is one head through `ears`, and
//!   the further off (the lower its level) the duller, the air taking the treble.
//! - A **one-shot** is played through once from a fixed pool of voices (the quietest is stolen when all are busy),
//!   each at its own pitch, gain, direction and distance.
//!
//! Files play at a fractional step (the file's rate over the device's, times the pitch) with 4-point Hermite
//! interpolation. Nothing here allocates: the audio thread runs it.
use crate::bank::Clip;

/// A small fast generator of its own (the synth's is private to it).
#[derive(Clone, Copy)]
pub struct Dice(pub u32);
impl Dice {
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
}

/// The sample at fractional position `at` (4-point, 3rd-order Hermite).
#[inline]
fn hermite(pcm: &[i16], at: f64) -> f32 {
    let i = at as usize;
    let t = (at - i as f64) as f32;
    let n = pcm.len();
    let s = |k: usize| f32::from(pcm[k.min(n - 1)]) * (1.0 / 32_768.0);
    let (xm, x0, x1, x2) = (s(i.saturating_sub(1)), s(i), s(i + 1), s(i + 2));
    let c1 = 0.5 * (x1 - xm);
    let c2 = xm - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
    let c3 = 0.5 * (x2 - xm) + 1.5 * (x0 - x1);
    ((c3 * t + c2) * t + c1) * t + x0
}

/// One read head looping a bed, with the crossfade to the next pass.
#[derive(Clone, Copy, Default)]
struct Head {
    on: bool,
    at: f64,
    /// The incoming head while crossing over, and how far through the crossing (0 to 1); `None` between.
    next: Option<(f64, f32)>,
}

impl Head {
    #[inline]
    fn sample(&mut self, clip: &Clip, step: f64, dice: &mut Dice) -> f32 {
        let len = clip.pcm.len() as f64;
        if len < 16.0 {
            return 0.0;
        }
        let fade = (f64::from(clip.fade) * f64::from(clip.rate)).clamp(16.0, len / 3.0);
        if !self.on {
            *self = Head { on: true, at: f64::from(dice.unit()) * len / 3.0, next: None };
        }
        let mut s = hermite(&clip.pcm, self.at);
        self.at += step;
        match &mut self.next {
            Some((b, u)) => {
                let angle = *u * std::f32::consts::FRAC_PI_2;
                s = s * angle.cos() + hermite(&clip.pcm, *b) * angle.sin();
                *b += step;
                *u += (step / fade) as f32;
                if *u >= 1.0 {
                    self.at = *b;
                    self.next = None;
                }
            }
            None if self.at >= len - fade - 3.0 => self.next = Some((f64::from(dice.unit()) * len / 3.0, 0.0)),
            None => {}
        }
        // (a pitch high enough to outrun the crossing: start over)
        if self.at >= len - 2.0 {
            self.at = f64::from(dice.unit()) * len / 3.0;
            self.next = None;
        }
        s
    }
}

/// A looped bed: its heads, the gains it last played at (ramped to the new ones over a block, so nothing steps),
/// the air's low-pass, and how long it has been silent (after a while it lets go, and starts afresh when it's heard).
#[derive(Clone, Copy, Default)]
pub struct Bed {
    heads: [Head; 2],
    gain: [f32; 2],
    low: [f32; 2],
    silent: f32,
}

/// What a bed plays at this block: the gain each ear gets, and the cutoff of the air (Hz; 0 for none).
#[derive(Clone, Copy)]
pub struct Play {
    pub l: f32,
    pub r: f32,
    pub wide: bool,
    pub air: f32,
    /// The part sent to the echo.
    pub send: f32,
    /// The pitch (1 as recorded).
    pub pitch: f32,
}

impl Bed {
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, clip: &Clip, rate: f32, play: Play, dice: &mut Dice, left: &mut [f32], right: &mut [f32], send: &mut [f32]) {
        let frames = left.len();
        let quiet = play.l.max(play.r) < 1e-4 && self.gain[0].max(self.gain[1]) < 1e-4;
        if quiet || clip.pcm.is_empty() {
            self.silent += frames as f32 / rate;
            self.gain = [0.0; 2];
            if self.silent > 2.0 {
                self.heads = [Head::default(); 2];
                self.low = [0.0; 2];
            }
            return;
        }
        self.silent = 0.0;
        let step = f64::from(clip.rate / rate * play.pitch);
        let pole = if play.air > 0.0 { 1.0 - (-std::f32::consts::TAU * play.air.min(rate * 0.45) / rate).exp() } else { 1.0 };
        let [l0, r0] = self.gain;
        let (dl, dr) = ((play.l - l0) / frames as f32, (play.r - r0) / frames as f32);
        for i in 0..frames {
            let (gl, gr) = (l0 + dl * (i + 1) as f32, r0 + dr * (i + 1) as f32);
            let a = self.heads[0].sample(clip, step, dice);
            let b = if play.wide { self.heads[1].sample(clip, step, dice) } else { a };
            self.low[0] += (a - self.low[0]) * pole;
            self.low[1] += (b - self.low[1]) * pole;
            let (sl, sr) = (self.low[0] * gl, self.low[1] * gr);
            left[i] += sl;
            right[i] += sr;
            send[i] += (sl + sr) * play.send;
        }
        self.gain = [play.l, play.r];
    }
}

/// Where a one-shot is: a direction in the world (x, z), heard through the listener's turning head, or a pan the
/// reading gave (-1 left .. 1 right), already the head's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    World([f32; 2]),
    Pan(f32),
    /// A direction in the world heard no more than `width` of the way to one side (1 as `World`): far off in a
    /// cave, a drip never in one ear alone.
    Within([f32; 2], f32),
}

#[derive(Clone, Copy)]
struct Shot {
    clip: u16,
    at: f64,
    step: f64,
    gain: f32,
    place: Place,
    pole: f32,
    low: f32,
    send: f32,
    /// Its attack (in samples of the clip: 0 as recorded), softened from nothing.
    attack: f64,
}

pub const SHOTS: usize = 32;

/// The one-shots playing.
pub struct Shots {
    voices: [Option<Shot>; SHOTS],
}

impl Default for Shots {
    fn default() -> Self {
        Self { voices: [None; SHOTS] }
    }
}

/// A one-shot to play: which clip, its pitch, gain, place, the air's cutoff (Hz; 0 for none) and its echo send.
#[derive(Clone, Copy)]
pub struct Fire {
    pub clip: u16,
    pub pitch: f32,
    pub gain: f32,
    pub place: Place,
    pub air: f32,
    pub send: f32,
    /// Its attack softened over this long (s; 0 as recorded): a drip far off, not a click in the ear.
    pub attack: f32,
}

impl Shots {
    pub fn fire(&mut self, clips: &[Clip], rate: f32, f: Fire) {
        let Some(clip) = clips.get(usize::from(f.clip)) else { return };
        if clip.pcm.is_empty() || f.gain < 1e-4 {
            return;
        }
        let pole = if f.air > 0.0 { 1.0 - (-std::f32::consts::TAU * f.air.min(rate * 0.45) / rate).exp() } else { 1.0 };
        let shot = Shot {
            clip: f.clip,
            at: 0.0,
            step: f64::from(clip.rate / rate * f.pitch),
            gain: f.gain,
            place: f.place,
            pole,
            low: 0.0,
            send: f.send,
            attack: f64::from(f.attack * clip.rate),
        };
        let slot = match self.voices.iter().position(Option::is_none) {
            Some(i) => i,
            // (all busy: the quietest gives way)
            None => (0..SHOTS).min_by(|&a, &b| self.voices[a].unwrap().gain.total_cmp(&self.voices[b].unwrap().gain)).unwrap(),
        };
        self.voices[slot] = Some(shot);
    }

    /// How many are playing (for the tests).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn playing(&self) -> usize {
        self.voices.iter().flatten().count()
    }

    pub fn add(&mut self, clips: &[Clip], right: [f32; 2], open: f32, out_l: &mut [f32], out_r: &mut [f32], send: &mut [f32]) {
        for slot in &mut self.voices {
            let Some(v) = slot else { continue };
            let clip = &clips[usize::from(v.clip)];
            let (l, r) = match v.place {
                Place::World(dir) => ears(dir, right),
                Place::Pan(p) => ears([p, 0.0], [1.0, 0.0]),
                Place::Within(dir, width) => {
                    let side = (dir[0] * right[0] + dir[1] * right[1]).clamp(-1.0, 1.0) * width.clamp(0.0, 1.0);
                    ears([side, 0.0], [1.0, 0.0])
                }
            };
            let end = clip.pcm.len() as f64 - 2.0;
            let g = v.gain * (0.35 + 0.65 * open);
            for i in 0..out_l.len() {
                if v.at >= end {
                    *slot = None;
                    break;
                }
                let mut s = hermite(&clip.pcm, v.at);
                if v.at < v.attack {
                    let t = (v.at / v.attack) as f32;
                    s *= t * t * (3.0 - 2.0 * t);
                }
                v.at += v.step;
                v.low += (s - v.low) * v.pole;
                let x = v.low * g;
                out_l[i] += x * l;
                out_r[i] += x * r;
                send[i] += x * v.send;
            }
        }
    }
}

/// How much of a sound from `dir` each ear gets, the listener's right-hand side being `right` (the synth's own).
pub fn ears(dir: [f32; 2], right: [f32; 2]) -> (f32, f32) {
    let pan = (dir[0] * right[0] + dir[1] * right[1]).clamp(-1.0, 1.0) * 0.85;
    let angle = (pan + 1.0) * std::f32::consts::PI * 0.25;
    (angle.cos(), angle.sin())
}

/// The air between: a sound `level` of its loudness up close (its distance's share) loses its treble, from 18 kHz
/// near to 1.5 kHz far.
pub fn air(level: f32) -> f32 {
    1500.0 * 12f32.powf(level.clamp(0.0, 1.0).sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(pcm: Vec<i16>, fade: f32) -> Clip {
        Clip { name: "test", pcm, rate: 48_000.0, shot: false, fade }
    }

    #[test]
    fn a_bed_crosses_over_without_a_dip() {
        // steady noise: the loop's crossing shows as a dip in level if the gains are wrong
        let mut d = Dice(7);
        let pcm: Vec<i16> = (0..48_000 * 3).map(|_| ((d.unit() * 2.0 - 1.0) * 16_000.0) as i16).collect();
        let c = clip(pcm, 0.5);
        let mut bed = Bed::default();
        let mut dice = Dice(3);
        let (mut l, mut r, mut s) = (vec![0.0; 480], vec![0.0; 480], vec![0.0; 480]);
        let mut levels = Vec::new();
        let play = Play { l: 1.0, r: 1.0, wide: false, air: 0.0, send: 0.0, pitch: 1.0 };
        for _ in 0..1000 {
            l.fill(0.0);
            bed.add(&c, 48_000.0, play, &mut dice, &mut l, &mut r, &mut s);
            levels.push((l.iter().map(|x| x * x).sum::<f32>() / l.len() as f32).sqrt());
        }
        // (past the first block's ramp)
        let body = &levels[2..];
        let mean = body.iter().sum::<f32>() / body.len() as f32;
        let low = body.iter().cloned().fold(f32::MAX, f32::min);
        assert!(20.0 * (low / mean).log10() > -2.5, "a dip of {:.1} dB", 20.0 * (low / mean).log10());
        assert!(l.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn a_shot_plays_once_from_its_side() {
        let c = clip((0..4800).map(|i| if i % 2 == 0 { 8000 } else { -8000 }).collect(), 0.0);
        let clips = [c];
        let mut shots = Shots::default();
        shots.fire(&clips, 48_000.0, Fire { clip: 0, pitch: 1.0, gain: 1.0, place: Place::World([1.0, 0.0]), air: 0.0, send: 0.0, attack: 0.0 });
        let (mut l, mut r, mut s) = (vec![0.0; 9600], vec![0.0; 9600], vec![0.0; 9600]);
        shots.add(&clips, [1.0, 0.0], 1.0, &mut l, &mut r, &mut s);
        let e = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
        assert!(e(&r) > 4.0 * e(&l), "from the right");
        assert_eq!(shots.playing(), 0, "over once played");
        assert!(l[6000..].iter().all(|x| *x == 0.0));
        // turning round puts it on the left
        shots.fire(&clips, 48_000.0, Fire { clip: 0, pitch: 1.0, gain: 1.0, place: Place::World([1.0, 0.0]), air: 0.0, send: 0.0, attack: 0.0 });
        let (mut l, mut r) = (vec![0.0; 9600], vec![0.0; 9600]);
        shots.add(&clips, [-1.0, 0.0], 1.0, &mut l, &mut r, &mut s);
        assert!(e(&l) > 4.0 * e(&r), "turned round");
    }
}
