//! From the place to its sound: the `Env` read as the synth's `Scene`.
//!
//! Nothing here touches the game.
use crate::env::Env;
use crate::habitat::Kind;
use crate::synth::{Birdsong, Cave, Scene};

/// The soundscape's gain at the player's setting of 100%: the old scale's 20% is this one's 50% (players found the
/// old default of 70% far too loud, and 20% right).
pub const SOUND_SCALE: f32 = 0.4;
/// The setting's default (lib.rs `Settings`): 50%, the old 20%.
pub const DEFAULT_SOUND: f32 = 0.5;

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
    // (a river wider than a brook near: the block scan's brook and the shore's lapping give way to its own beds)
    let narrow = 1.0 - env.wide.clamp(0.0, 1.0);
    // (the sea in a storm: how stormy, by Big Skies' storm or the game's thunder without it, times how near the open
    // sea is: Ranges' map, the nearer the more, else a beach or the sea itself, the more with water heard about; a
    // lake or a river never. The soundscape hears little of the game's water itself, as it did before the waves:
    // kelp and seagrass, so a beach is by its biome)
    let coast = match env.habitat.kind {
        Kind::Beach | Kind::Ocean => 0.7 + 0.3 * env.water,
        _ => 0.0,
    };
    let mapped = env.sea * env.sea;
    let storm_surf = env.storm.max(env.thunder).clamp(0.0, 1.0) * mapped.max(coast);
    let storm_pan = if mapped >= coast { pan(env.sea_way, right) } else { pan(env.water_dir, right) };
    let water_pan = if env.far_falls > env.falls { pan(env.falls_dir, right) } else { env.water_dir[0] * right[0] + env.water_dir[1] * right[1] };
    // (the land's top's own, faded out under it: its wind, its weather, its creatures, and the water Ranges' map says
    // is about, which is the land's top's (its rivers, the sea, its springs). Deep in a cave none of it; by a
    // skylight or a cave's mouth, some. The water the blocks show round the player is heard wherever it is)
    let surface = surface(env.under);
    Scene {
        master: volume,
        wind: env.wind_speed * surface,
        gust: env.gust,
        leaves: env.trees.max(env.canopy) * surface,
        howl: env.altitude.max(0.8 * env.exposure) * (1.0 - 0.7 * env.trees) * surface,
        enclosed: env.enclosed,
        room_size: env.room_size,
        room_open: env.room_open,
        room_hard: env.room_hard,
        underwater: if env.submerged { 1.0 } else { 0.0 },
        brook: (env.water * env.flowing * 1.4).min(1.0) * narrow,
        // (the falls the blocks show, or the map's out of sight: the louder, so never both; from where the fall
        // heard most is, else where the water is)
        falls: env.falls.max(env.far_falls * surface),
        falls_big: env.falls_big,
        falls_close: env.falls_close,
        falls_pan: if env.falls_dir == [0.0, 0.0] { water_pan } else { pan(env.falls_dir, right) },
        shore: still * big_water * narrow,
        water_pan,
        birds: env.birds() * surface,
        crickets: env.crickets() * surface,
        cicadas: env.cicadas() * surface,
        frogs: env.frogs() * surface,
        owls: env.owls() * surface,
        drips: env.drips(),
        temp: env.habitat.temp,
        dawn: env.dawn,
        dusk: env.dusk,
        birdsong: match env.habitat.kind {
            Kind::Jungle => Birdsong::Jungle,
            Kind::Taiga | Kind::Snowy | Kind::Peaks => Birdsong::Northern,
            Kind::Beach | Kind::Ocean => Birdsong::Coast,
            Kind::Desert | Kind::Badlands => Birdsong::Desert,
            Kind::Savanna => Birdsong::Savanna,
            Kind::Plains | Kind::Meadow => Birdsong::Open,
            _ => Birdsong::Woodland,
        },
        cave: match env.habitat.kind {
            Kind::DripCave => Cave::Drip,
            Kind::LushCave | Kind::DeepLush => Cave::Lush,
            Kind::DeepDark => Cave::Dark,
            Kind::Crystal => Cave::Crystal,
            Kind::MushroomCave => Cave::Mushroom,
            Kind::Copper => Cave::Copper,
            Kind::IceCave => Cave::Ice,
            Kind::CaveRiver => Cave::River,
            _ => Cave::Plain,
        },
        babble: env.babble * surface,
        babble_pan: pan(env.babble_dir, right),
        babble_far: env.babble_far,
        rush: env.rush * surface,
        rush_pan: pan(env.rush_dir, right),
        rush_far: env.rush_far,
        river: env.river * surface,
        river_pan: pan(env.river_dir, right),
        river_far: env.river_far,
        stream_slow: env.stream_slow,
        // (a river under the rock: its rush, `water_beds`)
        cave_water: env.running * env.under.clamp(0.0, 1.0),
        surf: env.surf * surface,
        surf_pan: pan(env.sea_dir, right),
        storm_surf: storm_surf * surface,
        storm_pan,
        springs: env.springs * surface,
        springs_pan: pan(env.springs_dir, right),
        vent_hiss: env.grate_hiss,
        vent_pan: pan(env.grate_dir, right),
        vent_burst: env.vent_burst,
        slag: env.slag,
        slag_pan: pan(env.slag_dir, right),
        geyser: env.geyser * surface,
        geyser_pan: pan(env.geyser_dir, right),
        // (a glacier's ice, out in the open; an ice cavern's, all round)
        creak: (env.ice * (1.0 - env.enclosed) * surface).max(if env.habitat.kind == Kind::IceCave { 0.6 * env.enclosed } else { 0.0 }),
        // (rain, not snow: a drop on the canopy over you, or on the bare rock round about)
        patter_leaves: env.rain * env.canopy.max(0.6 * env.trees) * (1.0 - env.snow) * surface,
        patter_rock: env.rain * (1.0 - env.trees) * (1.0 - env.canopy) * (0.4 + 0.6 * env.exposure.max(env.altitude)) * (1.0 - env.snow) * surface,
        // (snow on the wind: a hiss and a roar, the harder the more it blows; none of it heard in a cave)
        blizzard: env.snow * (0.3 + 0.7 * env.wind_speed.min(1.0)) * (1.0 - env.enclosed) * surface,
        flight: env.flight,
        aloft: env.aloft,
        airspeed: env.airspeed,
        right,
    }
}

/// How much of the land's top (its wind, its creatures, its weather) is heard `under` the land (`Env::under`): all of it
/// under the sky, a third by a skylight (0.4), a fifth half under, none from 0.7 in. A cave beside a pit or under a
/// skylight sees some of the sky but is a cave all the same, so the fade starts at once rather than straight down.
pub fn surface(under: f32) -> f32 {
    1.0 - crate::env::smoothstep(0.0, 0.7, under)
}

/// Where a sound from `dir` (x, z) is for a listener whose right-hand side is `right`: -1 left .. 1 right.
fn pan(dir: [f32; 2], right: [f32; 2]) -> f32 {
    (dir[0] * right[0] + dir[1] * right[1]).clamp(-1.0, 1.0)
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
        place("storm-beach", "minecraft:beach", 8000, |e| {
            e.water = 1.0;
            e.water_dir = [0.0, 1.0];
            e.rain = 1.0;
            e.thunder = 0.9;
            e.wetness = 1.0;
            e.wind_speed = 0.9;
            e.gust = 0.7;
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
        place("savanna-dusk", "minecraft:savanna", 12_400, |e| e.wind_speed = 0.25),
        place("savanna-night", "minecraft:savanna", 17_000, |e| e.wind_speed = 0.2),
        place("desert-noon", "minecraft:desert", 6000, |e| e.wind_speed = 0.35),
        place("desert-night", "minecraft:desert", 17_000, |e| e.wind_speed = 0.2),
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
        // (the pack's places: Ranges' land and Big Skies' weather read into the env)
        place("geyser-basin", "minecraft:plains", 7000, |e| {
            e.springs = 0.8;
            e.springs_dir = [1.0, 0.0];
            e.geyser = 0.7;
            e.geyser_dir = [0.0, 1.0];
            e.wind_speed = 0.25;
        }),
        place("big-river", "minecraft:forest", 9000, |e| {
            e.trees = 0.6;
            e.river = 0.8;
            e.river_dir = [-1.0, 0.0];
            e.wind_speed = 0.2;
        }),
        place("cliff-coast", "minecraft:stony_shore", 8000, |e| {
            e.surf = 0.9;
            e.sea_dir = [0.0, 1.0];
            e.exposure = 0.7;
            e.wind_speed = 0.55;
        }),
        place("glacier", "minecraft:snowy_slopes", 9000, |e| {
            e.ice = 1.0;
            e.exposure = 0.8;
            e.altitude = 0.8;
            e.wind_speed = 0.7;
        }),
        place("rain-canopy", "minecraft:forest", 7000, |e| {
            e.trees = 1.0;
            e.canopy = 0.9;
            e.rain = 0.8;
            e.wetness = 1.0;
            e.wind_speed = 0.4;
        }),
        // the rivers by their size (James's feedback 36), each heard from its bank to the east (rivers.rs): a
        // stream 2 blocks of water wide, a river 6 wide, one 20 wide (heard as the blocks show them,
        // `vanilla_heard`), a still pond (no stream: the blocks show none, and its lapping is the shore's), and a big
        // waterfall 30 blocks high and 8 wide, 20 blocks off; and two as Ranges' map gives them on James's seed
        // (20261112): the widest stream round the mouth at 268 326, 13 blocks of water that the map calls 5.9 wide,
        // running 0.6 a second, and the fastest of its 6 to 8.5 wide, 7.9 at 2.23 a second (steep: a gorge)
        place("river-stream-2", "minecraft:river", 6000, |e| stream(e, crate::rivers::vanilla_heard(2.0), 0.9, 5.0)),
        place("river-6", "minecraft:river", 6000, |e| stream(e, crate::rivers::vanilla_heard(6.0), 0.9, 6.0)),
        place("river-20", "minecraft:river", 6000, |e| stream(e, crate::rivers::vanilla_heard(20.0), 1.0, 8.0)),
        place("river-mouth-13", "minecraft:river", 6000, |e| stream(e, 5.9, 0.6, 6.0)),
        place("river-fast-gorge", "minecraft:river", 6000, |e| stream(e, 7.9, 2.23, 6.0)),
        place("river-pond", "minecraft:plains", 6000, |e| {
            e.wind_speed = 0.12;
            let pond = crate::rivers::Columns::painted(40, |x, z| if (x - 5) * (x - 5) + z * z <= 12 { crate::rivers::STILL } else { crate::rivers::DRY });
            e.hear_streams(&crate::rivers::stream_voices(crate::rivers::block_streams(&pond, [0.5, 65.6, 0.5])), 1.0);
            // (still water lapping, as the block scan hears it)
            e.water = 0.7;
            e.water_dir = [1.0, 0.0];
        }),
        place("river-falls-big", "minecraft:river", 6000, |e| fall(e, crate::rivers::fall_heard(30.0, 8.0, 20.0, [1.0, 0.0]))),
        // the seed's tallest fall as James stood by it (go.cmd rs-bigfall: 15 blocks from its foot, 16 high and 3.1
        // wide, as the map tells it, with the stream at its foot 9 blocks off, 3.1 wide and fast); and a step of a
        // cascade 5 blocks high and 2 wide, 3 blocks off, as the game's own falling water shows it
        place("river-bigfall-spot", "minecraft:river", 6000, |e| {
            stream(e, 3.1, 2.87, 9.0);
            fall(e, crate::rivers::fall_heard(16.0, 3.1, 15.0, [0.6, -0.8]));
        }),
        place("river-cascade-small", "minecraft:river", 6000, |e| {
            e.wind_speed = 0.12;
            let at = crate::rivers::fall_heard(5.0, 2.0, 3.0, [1.0, 0.0]);
            (e.falls, e.falls_dir, e.falls_big, e.falls_close) = (at.level, at.dir, at.size, at.close);
        }),
    ]
}

/// A fall of the map heard into `e` at once (as the pack's `read_land` and `hear_water` do); a light wind.
#[allow(dead_code)]
fn fall(e: &mut Env, at: crate::rivers::Fall) {
    e.wind_speed = 0.12;
    (e.far_falls, e.falls_dir, e.falls_big, e.falls_close) = (at.level, at.dir, at.size, at.close);
}

/// A stream heard `width` blocks wide (Ranges' scale, rivers.rs `tiers`) running at `speed` (blocks a second), its
/// water `distance` blocks to the east, heard into `e` at once; a light wind.
#[allow(dead_code)]
fn stream(e: &mut Env, width: f32, speed: f32, distance: f32) {
    e.wind_speed = 0.12;
    let water = crate::rivers::Water { width, speed, dir: [1.0, 0.0], distance, spacing: 1.0 };
    e.hear_streams(&crate::rivers::stream_voices([water]), 1.0);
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

    /// The sea in a storm is heard only in a storm and only by the open sea: on a beach or by Ranges' sea, by how
    /// stormy (Big Skies' storm or the game's thunder) and how near; never on a lake, a river or inland, and never in
    /// fair weather. The shore's own bed is the same with it or without.
    #[test]
    fn the_sea_storms_only_in_a_storm_by_the_sea() {
        let beach = Env { habitat: habitat("minecraft:beach"), water: 1.0, water_dir: [0.0, 1.0], ..Env::default() };
        let at = |e: Env| scene(&e, 1.0, 0.0);
        assert_eq!(at(beach).storm_surf, 0.0, "fair weather");
        let thunder = at(Env { thunder: 0.8, ..beach });
        assert!((thunder.storm_surf - 0.8).abs() < 1e-6, "the game's thunder: {}", thunder.storm_surf);
        assert_eq!(thunder.shore, at(beach).shore, "the shore's own bed unchanged");
        assert!((at(Env { storm: 0.6, ..beach }).storm_surf - 0.6).abs() < 1e-6, "Big Skies' storm");
        // (a beach with none of the game's water heard: still the sea's, a little less)
        let dry = at(Env { thunder: 0.8, water: 0.0, ..beach }).storm_surf;
        assert!(dry > 0.5 && dry < thunder.storm_surf, "a beach by its biome: {dry}");
        // a lake, a river, the woods: none
        for biome in ["minecraft:river", "minecraft:swamp", "minecraft:forest"] {
            let e = Env { habitat: habitat(biome), thunder: 1.0, storm: 1.0, ..beach };
            assert_eq!(at(e).storm_surf, 0.0, "{biome}");
        }
        // Ranges' sea: heard from inland by how near, from its way (to the south, facing south: ahead)
        let near = |sea: f32| at(Env { habitat: habitat("minecraft:plains"), thunder: 1.0, sea, sea_way: [0.0, 1.0], ..Env::default() });
        assert!(near(1.0).storm_surf > 0.99 && near(0.5).storm_surf < 0.3 && near(0.0).storm_surf == 0.0);
        let west = at(Env { habitat: habitat("minecraft:plains"), thunder: 1.0, sea: 1.0, sea_way: [-1.0, 0.0], ..Env::default() });
        assert!(west.storm_pan > 0.99, "facing south, the west is on the right: {}", west.storm_pan);
    }

    /// James (the caves' playtest): birds chirping in a cave, the land's top's sounds carried on under it. Deep in a
    /// cave (`Env::under` 1) none of the land's top is heard: its wind, birds and insects, its rivers and sea, its
    /// rain; the water the blocks show round the player still is. By a skylight, some of it. Each cave its own sound,
    /// by its biome; birds under the land only in the deep lush cave, by its skylights.
    #[test]
    fn under_the_land_the_land_is_not_heard() {
        let day = Env {
            habitat: habitat("minecraft:forest"),
            sun: 1.0,
            wind_speed: 0.7,
            trees: 0.9,
            rain: 0.5,
            babble: 0.8,
            river: 0.6,
            surf: 0.5,
            water: 0.7,
            flowing: 1.0,
            ..Env::default()
        };
        let open = scene(&day, 1.0, 0.0);
        assert!(open.birds > 0.1 && open.wind > 0.5 && open.river > 0.5 && open.patter_leaves > 0.1, "{open:?}");
        let deep = scene(&Env { under: 1.0, enclosed: 1.0, ..day }, 1.0, 0.0);
        for (name, v) in [("birds", deep.birds), ("crickets", deep.crickets), ("wind", deep.wind), ("leaves", deep.leaves), ("babble", deep.babble), ("river", deep.river), ("surf", deep.surf), ("rain", deep.patter_leaves.max(deep.patter_rock))] {
            assert_eq!(v, 0.0, "{name} deep in a cave");
        }
        assert!(deep.brook > 0.5, "a cave's own stream, the blocks': {}", deep.brook);
        let skylight = scene(&Env { under: 0.4, ..day }, 1.0, 0.0);
        assert!(skylight.wind > 0.3 * open.wind && skylight.wind < open.wind, "by a skylight, some of the wind");
        // each cave its own
        let cave = |biome| scene(&Env { habitat: habitat(biome), under: 1.0, enclosed: 1.0, ..Env::default() }, 1.0, 0.0);
        for (biome, kind) in [
            ("minecraft:dripstone_caves", Cave::Drip),
            ("minecraft:lush_caves", Cave::Lush),
            ("minecraft:deep_dark", Cave::Dark),
            ("ranges:deep_lush_caves", Cave::Lush),
            ("ranges:crystal_caves", Cave::Crystal),
            ("ranges:mushroom_caves", Cave::Mushroom),
            ("ranges:copper_caves", Cave::Copper),
            ("ranges:ice_caves", Cave::Ice),
            ("ranges:ice_caverns", Cave::Ice),
            ("ranges:cave_river", Cave::River),
            ("minecraft:plains", Cave::Plain),
        ] {
            assert_eq!(cave(biome).cave, kind, "{biome}");
        }
        assert!(cave("ranges:ice_caverns").creak > 0.5, "the ice cracking all round in an ice cavern");
        assert!(cave("minecraft:deep_dark").drips < cave("minecraft:dripstone_caves").drips);
        // birds under the land: only the deep lush cave's, only by its skylights, and never in a vanilla cave
        let lush = |under: f32| scene(&Env { habitat: habitat("ranges:deep_lush_caves"), sun: 1.0, under, enclosed: 0.5, ..Env::default() }, 1.0, 0.0).birds;
        assert!(lush(0.3) > 0.0 && lush(1.0) == 0.0, "{} {}", lush(0.3), lush(1.0));
        let vanilla = scene(&Env { habitat: habitat("minecraft:lush_caves"), sun: 1.0, under: 0.3, enclosed: 0.5, ..Env::default() }, 1.0, 0.0).birds;
        assert_eq!(vanilla, 0.0);
    }

    #[test]
    fn by_a_pit_or_a_skylight_a_cave_is_a_cave() {
        // the land's top at 90; a pit thirty wide and thirty deep (its floor at 60) and a tunnel off its foot going
        // east under the land; the head as `cave::cave` sees it (enclosed: a roof over the head in the tunnel)
        let pit = |x: i32, z: i32| Some(if (-15..15).contains(&x) && (-15..15).contains(&z) { 60.0 } else { 90.0 });
        let day = Env { habitat: habitat("minecraft:forest"), sun: 1.0, wind_speed: 0.7, trees: 0.9, rain: 0.3, ..Env::default() };
        let at = |land: &dyn Fn(i32, i32) -> Option<f32>, p: [f64; 3], roof: f32| {
            let (under, enclosed) = crate::cave::underground(crate::cave::cave(land, p), roof, 0.0);
            (under, scene(&Env { under, enclosed, ..day }, 1.0, 0.0))
        };
        let (_, floor) = at(&pit, [0.5, 61.6, 0.5], 0.0);
        assert!(floor.birds > 0.1 && floor.wind > 0.3, "the pit's floor is under the sky: {floor:?}");
        for x in [17.5, 19.5, 23.5] {
            let (under, s) = at(&pit, [x, 61.6, 0.5], 1.0);
            let rain = s.patter_leaves.max(s.patter_rock);
            assert!(s.birds < 0.02 && s.wind < 0.05 && s.leaves < 0.05 && rain < 0.02, "{x}: under {under}: {s:?}");
        }
        // half under the land (a cave's mouth on the pit, a skylight's edge): mostly quiet already
        assert!(surface(0.5) < 0.25 && surface(0.7) == 0.0 && surface(0.0) == 1.0);
        let half = scene(&Env { under: 0.5, enclosed: 0.5, ..day }, 1.0, 0.0);
        assert!(half.wind < 0.25 * floor.wind && half.birds < 0.1, "{half:?}");
        // a deep lush cave's chamber, its roof at 80 over a floor at 60, with a skylight twelve wide: under it some
        // birds and some wind (it is the cave's own skylit garden), five blocks in under the roof none
        let skylit = |x: i32, z: i32| Some(if (-6..6).contains(&x) && (-6..6).contains(&z) { 60.0 } else { 80.0 });
        let lush = Env { habitat: habitat("ranges:deep_lush_caves"), ..day };
        let lit = |p: [f64; 3], roof: f32| {
            let (under, enclosed) = crate::cave::underground(crate::cave::cave(&skylit, p), roof, 0.0);
            (under, scene(&Env { under, enclosed: enclosed.max(0.5), ..lush }, 1.0, 0.0))
        };
        let (u, below) = lit([0.5, 61.6, 0.5], 0.0);
        assert!(below.birds > 0.0 && below.wind > 0.05, "under the skylight: under {u}: {below:?}");
        let (u, inside) = lit([10.5, 61.6, 0.5], 1.0);
        assert!(inside.birds == 0.0 && inside.wind < 0.02, "five in under the roof: under {u}: {inside:?}");
    }

    #[test]
    fn a_place_gets_its_own_birds() {
        let at = |biome| scene(&Env { habitat: habitat(biome), ..Env::default() }, 1.0, 0.0).birdsong;
        assert_eq!(at("minecraft:jungle"), Birdsong::Jungle);
        assert_eq!(at("minecraft:taiga"), Birdsong::Northern);
        assert_eq!(at("minecraft:beach"), Birdsong::Coast);
        assert_eq!(at("minecraft:plains"), Birdsong::Open);
        assert_eq!(at("minecraft:desert"), Birdsong::Desert);
        assert_eq!(at("minecraft:badlands"), Birdsong::Desert);
        assert_eq!(at("minecraft:savanna"), Birdsong::Savanna);
        assert_eq!(at("minecraft:forest"), Birdsong::Woodland);
    }
}
