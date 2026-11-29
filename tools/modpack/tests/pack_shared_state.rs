//! The pack's shared state is one (docs/modpack-synergy.md), in the crates the combined game links: what Ranges'
//! reader answers reaches Big Skies' sky through its bridge and Horizon Wilds through its inputs, the weather Big Skies
//! publishes reaches Wilds, and a geyser's eruption (the game's own block, through a stand-in host) is the same for
//! both. Any second copy of a crate's state (a duplicate `mod-ranges`, `mod-big-skies` or `horizon-skies` in the
//! build) would leave one side reading nothing, and this test fails.
//!
//! Staged into `crates/native-game/tests` and run by `python tools/build_modpack.py --test`: `mod_0` is Ranges'
//! package, `mod_1` Big Skies' bridge, `mod_2` Wilds, as the generated game names them; Big Skies' own code reads
//! the land through the SDK the glue re-exports (`skies_glue::sdk`, the one `horizon-skies` crate).
use horizon_client::game::skies_glue::sdk::world as sky;
use horizon_client::mod_api::{Host, NativeClock, NativePlayer};
use mod_0 as ranges;
use mod_1 as big_skies;
use mod_2 as wilds;
use std::time::{Duration, Instant};

/// The seed of the playtest world (ranges-playtest-5; Ranges' preview tests use it too).
const SEED: i64 = 20261112;
/// Beside a Yellowstone geyser (the checklist's mp-geyser).
const AT: [f64; 3] = [-2290.0, 112.0, -870.0];

/// The game as the mods see it on the window: the player, the clock, and the blocks of the geysers' sulfur.
struct Game {
    game_time: i64,
    sulfur: Option<([i32; 3], &'static str)>,
}

impl Host for Game {
    fn window(&self) -> bool {
        true
    }
    fn player(&self) -> Option<NativePlayer> {
        Some(NativePlayer { x: AT[0], y: AT[1], z: AT[2], yaw: 0.0, pitch: 0.0, dimension: "minecraft:overworld" })
    }
    fn clock(&self) -> Option<NativeClock> {
        Some(NativeClock { game_time: self.game_time, day_time: 1000 })
    }
    fn block_property(&self, pos: [i32; 3], key: &str) -> Option<String> {
        let (at, state) = self.sulfur?;
        (key == "potent_sulfur_state" && pos == at).then(|| state.to_string())
    }
}

/// What the game's world generation does as a player arrives: it builds the map's tiles under the land round them.
/// Ranges' reader builds none and reads only those built (docs/modpack-synergy.md, section 6), so a test without a
/// game builds them itself, on its own thread, before it asks: every tile within `reach` blocks of x z.
fn worldgen_round(x: f64, z: f64, reach: f64) {
    let map = horizon_client::game::ranges_glue::map::world(SEED);
    // (a lattice finer than a tile, 16384 blocks, past the reach by more than the map's warp moves a point)
    let r = reach + 1000.0;
    let steps = (2.0 * r / 2048.0).ceil() as i32;
    for j in 0..=steps {
        for i in 0..=steps {
            let (u, v) = (x - r + f64::from(i) * 2048.0, z - r + f64::from(j) * 2048.0);
            map.cached_column(u.min(x + r) as i32, v.min(z + r) as i32);
        }
    }
}

fn until(what: &str, secs: u64, mut f: impl FnMut() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(secs), "{what}: nothing after {secs} s");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_land_and_the_weather_are_one_for_the_whole_pack() {
    ranges::__test_seed(Some(SEED));
    // (the senses read the land within 4.6 km: the vents, the falls)
    worldgen_round(AT[0], AT[2], 4700.0);
    let senses = {
        let mut got = None;
        until("Ranges' senses", 600, || {
            got = ranges::senses(AT[0], AT[2]);
            got.is_some()
        });
        got.unwrap()
    };
    let geyser = senses
        .vents
        .iter()
        .filter(|v| v.vent == ranges::Vent::Geyser && !v.steady)
        .min_by(|a, b| {
            let d = |v: &ranges::Hot| (f64::from(v.x) - AT[0]).hypot(f64::from(v.z) - AT[2]);
            d(a).total_cmp(&d(b))
        })
        .cloned()
        .expect("a geyser by mp-geyser");
    println!("senses: aridity {:.2}, ground {:.0}, {} vents; the geyser at {:.0} {:.0} {:.0}", senses.aridity, senses.ground, senses.vents.len(), geyser.x, geyser.y, geyser.z);
    // Ranges builds the sulfur four under the vent's top; the game's block says it erupts
    let sulfur = [geyser.x.floor() as i32, geyser.y.floor() as i32 - 4, geyser.z.floor() as i32];
    let mut game = Game { game_time: 20 * 3000, sulfur: Some((sulfur, "erupting")) };

    // Big Skies' own code asks for the valley floors' grid, as land.rs does; the bridge answers through Ranges
    sky::ask_land(None, Some(sky::LandAsk { corner: [-2816, -1408], size: 128, n: 8, lattice: 32, reach: 600.0 }));
    until("the land in Big Skies' SDK", 600, || {
        big_skies::__feed(&mut game);
        game.game_time += 1;
        sky::with_land(|l| l.here.is_some() && l.floors.is_some() && !l.vents.is_empty())
    });
    // two seconds of the eruption
    for _ in 0..40 {
        big_skies::__feed(&mut game);
        game.game_time += 1;
    }
    let seconds = (game.game_time - 1) as f64 / 20.0;
    let (here, vents, floors) = sky::with_land(|l| (l.here.unwrap(), l.vents.clone(), l.floors.clone().unwrap()));
    // what the sky reads is what Ranges said
    assert_eq!((here.aridity, here.ground, here.to_sea), (senses.aridity, senses.ground, senses.to_sea));
    assert_eq!(vents.len(), senses.vents.len());
    assert_eq!((floors.n, floors.size, floors.cells.len()), (8, 128, 64));
    assert!(floors.cells.iter().any(Option::is_some));
    let column = vents.iter().find(|v| v.kind == 1 && v.x == geyser.x && v.z == geyser.z).expect("the geyser in the sky").strength;
    assert_eq!(column, 1.0, "the sky's column as the block erupts");
    // asked in the same tick, Ranges' watch says the same to anyone
    assert_eq!(ranges::geyser(&game, &geyser, seconds), column);

    // the weather Big Skies publishes, as its lib.rs does, is what the bridge hands Wilds
    let weather = sky::Weather {
        wind: [1.0, 0.0],
        wind_speed: 9.0,
        rain: 0.8,
        snow: 0.7,
        storm: 0.6,
        cover: 0.9,
        fog: 0.5,
        sea_fog: 0.0,
        freezing_level: 90.0,
        thunder: vec![sky::Heard { distance: 300.0, loudness: 1.0, at: 12.0 }],
        seconds: 20.0,
    };
    sky::publish_weather(Some(weather.clone()));
    assert_eq!(big_skies::weather(), Some(weather.clone()));

    // Wilds' inputs, read as its tick reads them: the same land, the same weather, the same eruption
    let erupting = wilds::__pack_inputs(&game, AT, seconds, 120);
    println!("wilds, erupting: {erupting:?}");
    // (Wilds hears it from the eye, its height too)
    let d = (f64::from(geyser.x) - AT[0]).hypot(f64::from(geyser.z) - AT[2]).hypot(f64::from(geyser.y) - AT[1]) as f32;
    let roar = 1.0 / (1.0 + (d / 45.0).powi(2));
    assert!(erupting.geyser >= roar * 0.9, "the roar {} for {roar} at {d:.0} blocks", erupting.geyser);
    assert!(erupting.springs > 0.0 && erupting.vent_size > 0.0, "the pools hiss, the steam rises");
    assert!((erupting.snow - 0.7).abs() < 0.01 && (erupting.storm - 0.6).abs() < 0.01 && (erupting.fog - 0.5).abs() < 0.01);

    // the block goes dormant: half a minute on, the sky's column and the roar are gone together
    game.sulfur = Some((sulfur, "dormant"));
    big_skies::__feed(&mut game);
    game.game_time += 20 * 30;
    big_skies::__feed(&mut game);
    let seconds = game.game_time as f64 / 20.0;
    let column = sky::with_land(|l| l.vents.iter().find(|v| v.kind == 1 && v.x == geyser.x && v.z == geyser.z).unwrap().strength);
    assert_eq!(column, 0.0, "the column after the eruption");
    let quiet = wilds::__pack_inputs(&game, AT, seconds, 120);
    let steady_near = senses.vents.iter().any(|v| v.vent == ranges::Vent::Geyser && v.steady);
    if !steady_near {
        assert!(quiet.geyser < 0.01, "the roar after the eruption: {}", quiet.geyser);
    }

    // off the Continents world: the sky's land is taken away, and Wilds reads nothing of Ranges'
    ranges::__test_seed(None);
    sky::publish_weather(None);
    big_skies::__feed(&mut game);
    assert!(sky::with_land(|l| l.here.is_none() && l.vents.is_empty()));
    let none = wilds::__pack_inputs(&game, AT, seconds, 120);
    assert_eq!((none.geyser, none.springs, none.snow, none.fog), (0.0, 0.0, 0.0, 0.0));
}
