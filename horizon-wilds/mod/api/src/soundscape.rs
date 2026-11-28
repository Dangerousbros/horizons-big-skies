//! From the place to its sound: the `Env` read as the synth's `Scene`.
//!
//! Nothing here touches the game.
use crate::env::Env;
use crate::habitat::Kind;
use crate::synth::{Birdsong, Scene};

/// The scene of `env` at loudness `volume` (0 to 1), the listener turned `yaw` degrees (the game's: 0 faces south,
/// 90 west).
pub fn scene(env: &Env, volume: f32, yaw: f32) -> Scene {
    let yaw = yaw.to_radians();
    // facing south (+z) the right hand is west (-x)
    let right = [-yaw.cos(), -yaw.sin()];
    let big_water = match env.habitat.kind {
        Kind::Beach | Kind::Ocean => 1.0,
        Kind::River | Kind::Swamp => 0.5,
        _ => 0.3,
    };
    let still = env.water * env.water * (1.0 - env.flowing);
    Scene {
        master: volume,
        wind: env.wind_speed,
        gust: env.gust,
        leaves: env.trees.max(env.canopy),
        howl: env.altitude * (1.0 - 0.7 * env.trees),
        enclosed: env.enclosed,
        underwater: if env.submerged { 1.0 } else { 0.0 },
        brook: (env.water * env.flowing * 1.4).min(1.0),
        falls: env.falls,
        shore: still * big_water,
        water_pan: env.water_dir[0] * right[0] + env.water_dir[1] * right[1],
        birds: env.birds(),
        crickets: env.crickets(),
        cicadas: env.cicadas(),
        frogs: env.frogs(),
        owls: env.owls(),
        drips: env.drips(),
        temp: env.habitat.temp,
        birdsong: match env.habitat.kind {
            Kind::Jungle => Birdsong::Jungle,
            Kind::Taiga | Kind::Snowy | Kind::Peaks => Birdsong::Northern,
            Kind::Beach | Kind::Ocean => Birdsong::Coast,
            Kind::Plains | Kind::Meadow | Kind::Savanna | Kind::Desert | Kind::Badlands => Birdsong::Open,
            _ => Birdsong::Woodland,
        },
        right,
    }
}

/// A place to listen to without the game: its name, its biome, the hour in ticks, and what else is so there.
#[allow(dead_code)]
pub type Preview = (&'static str, &'static str, i64, Box<dyn FnMut(&mut Env)>);

#[allow(dead_code)]
pub fn previews() -> Vec<Preview> {
    fn place(name: &'static str, biome: &'static str, hour: i64, tune: impl FnMut(&mut Env) + 'static) -> Preview {
        (name, biome, hour, Box::new(tune))
    }
    vec![
        place("forest-dawn", "minecraft:forest", 23_400, |e| {
            e.trees = 0.9;
            e.canopy = 0.7;
            e.wind_speed = 0.25;
        }),
        place("plains-night", "minecraft:plains", 18_000, |e| e.wind_speed = 0.2),
        place("swamp-night", "minecraft:swamp", 16_000, |e| {
            e.water = 0.8;
            e.trees = 0.4;
            e.wind_speed = 0.1;
        }),
        place("brook", "minecraft:river", 6000, |e| {
            e.water = 0.9;
            e.flowing = 0.9;
            e.water_dir = [1.0, 0.0];
            e.wind_speed = 0.15;
        }),
        place("shore", "minecraft:beach", 8000, |e| {
            e.water = 1.0;
            e.water_dir = [0.0, 1.0];
            e.wind_speed = 0.45;
        }),
        place("cave", "minecraft:dripstone_caves", 6000, |e| e.enclosed = 1.0),
        place("summit", "minecraft:jagged_peaks", 9000, |e| {
            e.altitude = 1.0;
            e.wind_speed = 0.85;
        }),
        place("jungle-day", "minecraft:jungle", 5000, |e| {
            e.trees = 1.0;
            e.canopy = 0.9;
            e.wind_speed = 0.2;
        }),
        place("savanna-noon", "minecraft:savanna", 6000, |e| e.wind_speed = 0.3),
        place("taiga-night", "minecraft:taiga", 17_000, |e| {
            e.trees = 0.9;
            e.wind_speed = 0.4;
        }),
        place("storm-woods", "minecraft:forest", 7000, |e| {
            e.trees = 1.0;
            e.rain = 1.0;
            e.thunder = 0.7;
            e.wetness = 1.0;
            e.wind_speed = 0.9;
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::habitat::habitat;

    #[test]
    fn water_to_the_west_is_on_the_left_when_facing_north() {
        // (yaw 180 faces north; west is -x)
        let env = Env { water: 1.0, water_dir: [-1.0, 0.0], ..Env::default() };
        assert!(scene(&env, 1.0, 180.0).water_pan < -0.99);
        assert!(scene(&env, 1.0, 0.0).water_pan > 0.99);
    }

    #[test]
    fn a_place_gets_its_own_birds() {
        let at = |biome| scene(&Env { habitat: habitat(biome), ..Env::default() }, 1.0, 0.0).birdsong;
        assert_eq!(at("minecraft:jungle"), Birdsong::Jungle);
        assert_eq!(at("minecraft:taiga"), Birdsong::Northern);
        assert_eq!(at("minecraft:beach"), Birdsong::Coast);
        assert_eq!(at("minecraft:plains"), Birdsong::Open);
        assert_eq!(at("minecraft:forest"), Birdsong::Woodland);
    }
}
