//! Flying, and the place's biome held steady: what the tick makes of the player's way through the world before the
//! soundscape hears it (lib.rs `tick`).
//!
//! - **Flying** is being high over the ground or moving fast: creative flight, an elytra, a minecart, a boat. It
//!   comes on above ON_HEIGHT blocks over the ground or ON_SPEED blocks a second and goes off only below OFF_HEIGHT
//!   and OFF_SPEED (so it never flickers at the edge), easing over FADE seconds either way. Flying, the air rushes
//!   past by the speed, and the place below fades with the height (synth.rs).
//! - **The biome** heard is a vote of the land round about (the player's column twice, eight points on a ring), and a
//!   new winner must hold HOLD seconds before the place's sound turns to it; its amounts (birds, insects...) then
//!   glide over GLIDE seconds. Crossing a small patch of another biome changes nothing.
//!
//! Nothing here touches the game.
use crate::env::smoothstep;
use crate::habitat::Habitat;

/// The game's ticks a second.
const TPS: f32 = 20.0;
/// Flying comes on over this many blocks above the ground, or this fast (blocks a second)...
pub const ON_HEIGHT: f32 = 28.0;
pub const ON_SPEED: f32 = 10.0;
/// ...and goes off only below both of these.
pub const OFF_HEIGHT: f32 = 20.0;
pub const OFF_SPEED: f32 = 7.0;
/// Seconds to ease in or out of flying.
pub const FADE: f32 = 3.0;
/// The height over the ground (blocks) at which the place below is gone, flying.
pub const FAR_ABOVE: f32 = 96.0;
/// The speed (blocks a second) of the loudest rush.
pub const FULL_SPEED: f32 = 40.0;
/// A move this far in one tick is a teleport, not a speed.
const TELEPORT: f64 = 32.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Flight {
    on: bool,
    /// 0 on foot to 1 flying, eased.
    pub flight: f32,
    /// Blocks a second, smoothed over about half a second.
    pub speed: f32,
    /// Blocks over the ground (the last known when the ground under the player isn't read yet).
    pub height: f32,
    last: Option<[f64; 3]>,
}

impl Flight {
    /// One tick: where the feet are, and the top of the ground (or a roof, or the treetops) under them if known.
    /// Says whether the player was teleported.
    pub fn tick(&mut self, feet: [f64; 3], ground: Option<i32>) -> bool {
        let moved = self.last.map(|l| ((feet[0] - l[0]).powi(2) + (feet[1] - l[1]).powi(2) + (feet[2] - l[2]).powi(2)).sqrt());
        let teleported = moved.is_some_and(|m| m > TELEPORT);
        let dy = self.last.map_or(0.0, |l| feet[1] - l[1]) as f32;
        self.last = Some(feet);
        match moved {
            Some(m) if !teleported => self.speed += (m as f32 * TPS - self.speed) * 0.1,
            _ => self.speed = 0.0,
        }
        self.height = match ground {
            Some(g) => (feet[1] as f32 - (g + 1) as f32).max(0.0),
            // (not read yet: what it was, followed up or down)
            None if teleported => 0.0,
            None => (self.height + dy).max(0.0),
        };
        if self.height > ON_HEIGHT || self.speed > ON_SPEED {
            self.on = true;
        } else if self.height < OFF_HEIGHT && self.speed < OFF_SPEED {
            self.on = false;
        }
        let step = 1.0 / (FADE * TPS);
        self.flight = if self.on { (self.flight + step).min(1.0) } else { (self.flight - step).max(0.0) };
        teleported
    }

    /// How high over the ground, for the soundscape: 0 near it, 1 far above.
    pub fn aloft(&self) -> f32 {
        smoothstep(OFF_HEIGHT + 4.0, FAR_ABOVE, self.height)
    }

    /// How fast through the air, for the soundscape: 0 still, 1 at FULL_SPEED.
    pub fn airspeed(&self) -> f32 {
        (self.speed / FULL_SPEED).clamp(0.0, 1.0)
    }
}

/// Seconds a new biome must win the vote before it is heard.
pub const HOLD: f32 = 4.0;
/// Seconds over which the place's amounts glide to the new biome's.
pub const GLIDE: f32 = 3.0;

/// The biome heard, by vote.
#[derive(Clone, Debug, Default)]
pub struct Biomes {
    /// The biome heard now.
    pub current: Option<String>,
    /// The winner of the vote that isn't heard yet, and since when (seconds of votes).
    waiting: Option<(String, f32)>,
}

impl Biomes {
    /// A vote, `every` seconds after the last: the biomes round about, each with its weight. The biome to hear,
    /// once it changes (None while it stays). `at_once`: a teleport, a new world: no hold.
    pub fn vote(&mut self, samples: &[(String, f32)], every: f32, at_once: bool) -> Option<String> {
        let mut tally: Vec<(&str, f32)> = Vec::new();
        for (name, w) in samples {
            match tally.iter_mut().find(|(n, _)| n == name) {
                Some(t) => t.1 += w,
                None => tally.push((name, *w)),
            }
        }
        // (the first of the best: ties keep the player's own column, which is first)
        let winner = tally.iter().fold(None::<(&str, f32)>, |best, &(n, w)| match best {
            Some((_, bw)) if bw >= w => best,
            _ => Some((n, w)),
        })?;
        let winner = winner.0.to_owned();
        if self.current.as_deref() == Some(winner.as_str()) {
            self.waiting = None;
            return None;
        }
        if at_once || self.current.is_none() {
            self.waiting = None;
            self.current = Some(winner.clone());
            return Some(winner);
        }
        let held = match &self.waiting {
            Some((w, t)) if *w == winner => t + every,
            _ => every,
        };
        if held >= HOLD {
            self.waiting = None;
            self.current = Some(winner.clone());
            return Some(winner);
        }
        self.waiting = Some((winner, held));
        None
    }
}

/// The place's amounts a tick's step toward `to`'s (GLIDE seconds); its kind (which birds, which insects) at once,
/// the soundscape crossfading its casts itself.
pub fn glide(h: &mut Habitat, to: &Habitat) {
    let k = 1.0 - (-1.0 / (GLIDE * TPS)).exp();
    h.kind = to.kind;
    for (now, to) in [
        (&mut h.temp, to.temp),
        (&mut h.wet, to.wet),
        (&mut h.birds, to.birds),
        (&mut h.crickets, to.crickets),
        (&mut h.cicadas, to.cicadas),
        (&mut h.frogs, to.frogs),
        (&mut h.owls, to.owls),
        (&mut h.pollen, to.pollen),
        (&mut h.fireflies, to.fireflies),
        (&mut h.butterflies, to.butterflies),
        (&mut h.heat, to.heat),
    ] {
        *now += (to - *now) * k;
    }
}

/// The ring the biome vote reads, blocks from the player: wider the higher (the land heard from up there is wider).
pub fn ring(height: f32) -> f32 {
    24.0 + (height * 0.5).min(72.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fly(f: &mut Flight, ticks: usize, from: [f64; 3], step: [f64; 3], ground: i32) -> [f64; 3] {
        let mut at = from;
        for _ in 0..ticks {
            at = [at[0] + step[0], at[1] + step[1], at[2] + step[2]];
            f.tick(at, Some(ground));
        }
        at
    }

    #[test]
    fn walking_and_sprinting_are_not_flying() {
        let mut f = Flight::default();
        // sprinting, 5.6 blocks a second, for a minute
        fly(&mut f, 1200, [0.0, 65.0, 0.0], [0.28, 0.0, 0.0], 64);
        assert_eq!(f.flight, 0.0);
    }

    #[test]
    fn high_or_fast_is_flying_eased_in_and_out() {
        // creative flight 40 blocks up, slowly: on within FADE seconds
        let mut f = Flight::default();
        let at = fly(&mut f, 20, [0.0, 105.0, 0.0], [0.1, 0.0, 0.0], 64);
        assert!(f.flight > 0.2 && f.flight < 0.5, "{}", f.flight);
        let at = fly(&mut f, 60, at, [0.1, 0.0, 0.0], 64);
        assert_eq!(f.flight, 1.0);
        // a boat on ice, low but fast (40 blocks a second): on, the rush at full speed
        let mut b = Flight::default();
        fly(&mut b, 100, [0.0, 64.0, 0.0], [2.0, 0.0, 0.0], 63);
        assert_eq!(b.flight, 1.0);
        assert!(b.airspeed() > 0.95);
        // landing: off again over FADE seconds, not at once
        let at = fly(&mut f, 1, at, [0.0, -40.0 + 1.0, 0.0], 64);
        let _ = fly(&mut f, 20, at, [0.0, 0.0, 0.0], 64);
        assert!(f.flight > 0.5 && f.flight < 1.0, "{}", f.flight);
    }

    #[test]
    fn hovering_at_the_edge_never_flickers() {
        // up and down between 22 and 26 blocks over the ground (inside the hysteresis), slowly: after flying down
        // to it, stays on; climbing to it from the ground, stays off
        for (start, was) in [(40.0, 1.0), (0.0, 0.0)] {
            let mut f = Flight::default();
            let at = fly(&mut f, 100, [0.0, 64.0 + start, 0.0], [0.0, 0.0, 0.0], 63);
            let step = (24.0 - start) / 200.0;
            fly(&mut f, 200, at, [0.0, step, 0.0], 63);
            assert_eq!(f.flight, was, "start {start}, arriving");
            for t in 0..400 {
                let y = 64.0 + 24.0 + 2.0 * (t as f64 * 0.05).sin();
                f.tick([0.0, y, 0.0], Some(63));
                assert_eq!(f.flight, was, "start {start}, tick {t}");
            }
        }
    }

    #[test]
    fn a_teleport_is_no_speed() {
        let mut f = Flight::default();
        f.tick([0.0, 64.0, 0.0], Some(63));
        assert!(f.tick([5000.0, 64.0, 0.0], Some(63)));
        f.tick([5000.0, 64.0, 0.0], Some(63));
        assert!(f.speed < 1.0);
        assert_eq!(f.flight, 0.0);
    }

    #[test]
    fn a_small_patch_crossed_is_not_heard() {
        let vote = |b: &mut Biomes, names: &[(&str, f32)]| {
            let s: Vec<(String, f32)> = names.iter().map(|(n, w)| (n.to_string(), *w)).collect();
            b.vote(&s, 0.5, false)
        };
        let mut b = Biomes::default();
        assert_eq!(vote(&mut b, &[("forest", 2.0), ("forest", 8.0)]).as_deref(), Some("forest"));
        // walking over a plains patch: the column and two of the ring for 3 s
        for _ in 0..6 {
            assert_eq!(vote(&mut b, &[("plains", 2.0), ("plains", 2.0), ("forest", 6.0)]), None);
        }
        // out on the plains for good: heard once it has held 4 s
        let mut heard = None;
        for i in 0..12 {
            if let Some(n) = vote(&mut b, &[("plains", 2.0), ("plains", 7.0), ("forest", 1.0)]) {
                heard = Some((i, n));
                break;
            }
        }
        assert_eq!(heard, Some((7, "plains".to_owned())));
    }

    #[test]
    fn the_place_glides_to_a_new_biome() {
        use crate::habitat::habitat;
        let mut h = habitat("minecraft:forest");
        let to = habitat("minecraft:desert");
        glide(&mut h, &to);
        assert_eq!(h.kind, to.kind);
        let first = h.birds;
        for _ in 0..(GLIDE * TPS) as usize {
            glide(&mut h, &to);
        }
        assert!((first - to.birds).abs() > 0.0 || h.birds == to.birds);
        assert!((h.birds - to.birds).abs() < 0.4 * (habitat("minecraft:forest").birds - to.birds).abs() + 1e-6);
    }
}
