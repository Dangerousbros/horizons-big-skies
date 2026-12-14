//! The settings of Big Skies and Rivers, on the mods' real engine crates (run_tests.py builds them with rustc and
//! a stand-in `log`): the page's buttons and the chat commands change one saved value, so each always shows what the
//! other set, and what is set is kept for the next start.
//!
//! The glue (`skies_glue::settings`, `settings_click`) does exactly this: it reads the mod's `state`, makes the
//! labels (commands.rs `labels`), and on a click runs the command `click` gives through the mod's `command`. A restart
//! is `init` again over the same data folder.
#![allow(dead_code)]

#[path = "../../rivers/native/commands.rs"]
mod rivers_commands;
#[path = "../../skies/native/commands.rs"]
mod skies_commands;

use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("horizons-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Big Skies as the glue runs it.
mod sky {
    use super::*;
    use horizon_skies::{__EXPORTS as MOD, horizon_sdk::__host};

    /// The mod starts (or starts again, as after a restart) with its data folder set, and the player joins a world
    /// (its folder `world` in the data folder's).
    pub fn start(dir: &Path) {
        __host::with(|s| {
            s.id = "big_skies".into();
            s.name = "Big Skies".into();
            s.data_dir = dir.to_path_buf();
            s.world = None;
        });
        (MOD.init)().expect("Big Skies starts");
        enter(Some(("00000000000000aa", &dir.join("world"))));
    }
    /// The player joins the world of `key` kept in `folder` (as the glue says it, from the server half's answer), or
    /// leaves the world (None); the mod's tick follows.
    pub fn enter(world: Option<(&str, &Path)>) {
        __host::with(|s| s.world = world.map(|(k, d)| (k.to_owned(), d.to_path_buf())));
        (MOD.tick)(1);
    }
    pub fn run(args: &str) -> Result<Option<String>, String> {
        (MOD.command)("skies", args)
    }
    pub fn state() -> skies_commands::State {
        let line = run("state").expect("state").expect("a line");
        skies_commands::State::parse(&line).unwrap_or_else(|| panic!("`{line}` is not a state"))
    }
}

/// Rivers as the glue runs it.
mod river {
    use super::*;
    use horizon_rivers::{__EXPORTS as MOD, horizon_sdk::__host};

    pub fn start(dir: &Path) {
        __host::with(|s| {
            s.id = "rivers".into();
            s.name = "Rivers".into();
            s.data_dir = dir.to_path_buf();
        });
        (MOD.init)().expect("Rivers starts");
    }
    pub fn run(args: &str) -> Result<Option<String>, String> {
        (MOD.command)("rivers", args)
    }
    pub fn strength() -> f32 {
        rivers_commands::parse_state(&run("state").expect("state").expect("a line")).expect("a strength")
    }
}

/// One click of button `button` on Big Skies' page, as the glue does it; the labels after it.
fn click(button: usize, held: &mut skies_commands::Held) -> Vec<String> {
    let state = sky::state();
    let line = skies_commands::click(&state, held, button).expect("a button");
    sky::run(&line).unwrap_or_else(|e| panic!("`/skies {line}`: {e}"));
    skies_commands::labels(&sky::state(), held)
}

fn labels(held: &mut skies_commands::Held) -> Vec<String> {
    skies_commands::labels(&sky::state(), held)
}

#[test]
fn skies_starts_on_its_defaults_and_the_page_says_so() {
    sky::start(&folder("defaults"));
    let mut held = skies_commands::Held::default();
    assert_eq!(
        labels(&mut held),
        [
            "Weather: Automatic",
            "Wind: Automatic",
            "Wind from: Automatic",
            "Wind speed: Automatic",
            "Weather speed: 1x",
            "Vanilla weather sync: On",
            "Sky quality: Medium"
        ]
    );
}

#[test]
fn what_a_command_sets_the_page_shows() {
    sky::start(&folder("commands"));
    let mut held = skies_commands::Held::default();
    for line in ["weather thundery", "wind north 12", "speed 5", "sync off", "quality high"] {
        sky::run(line).unwrap();
    }
    assert_eq!(
        labels(&mut held),
        [
            "Weather: Thundery",
            "Wind: Held",
            "Wind from: North",
            "Wind speed: 12 m/s",
            "Weather speed: 5x",
            "Vanilla weather sync: Off",
            "Sky quality: High"
        ]
    );
    sky::run("wind 100 30").unwrap();
    assert_eq!(labels(&mut held)[2..4], ["Wind from: South (100 degrees)", "Wind speed: 30 m/s"], "off the compass points, in degrees");
    // the reply names the direction, whether it was given as a word or as degrees (a lone number is degrees)
    for (line, said) in [
        ("wind 1", "Wind held from east (1 degrees) at 8 m/s"),
        ("wind 270 8", "Wind held from north at 8 m/s"),
        ("wind n 8", "Wind held from north at 8 m/s"),
        ("wind 315 12", "Wind held from north-east at 12 m/s"),
        ("wind s 15", "Wind held from south at 15 m/s"),
        ("wind 360 4", "Wind held from east at 4 m/s"),
    ] {
        assert_eq!(sky::run(line).unwrap().as_deref(), Some(said), "/skies {line}");
    }
    sky::run("wind auto").unwrap();
    assert_eq!(labels(&mut held)[1..4], ["Wind: Automatic", "Wind from: Automatic", "Wind speed: Automatic"]);
    sky::run("speed 0").unwrap();
    assert_eq!(labels(&mut held)[4], "Weather speed: Paused");
    sky::run("clear").unwrap();
    assert_eq!(labels(&mut held)[0], "Weather: Clear", "/skies clear holds the weather at clear, and the page says so");
}

#[test]
fn what_a_button_sets_the_commands_show() {
    sky::start(&folder("buttons"));
    let mut held = skies_commands::Held::default();
    // weather: through the seven, back to automatic
    let seen: Vec<String> = (0..7).map(|_| click(0, &mut held)[0].clone()).collect();
    assert_eq!(seen, ["Weather: Clear", "Weather: Fair", "Weather: Showery", "Weather: Thundery", "Weather: Overcast", "Weather: Rainy", "Weather: Automatic"]);
    // the wind: the mode holds what was remembered, then each value steps; /skies wind says the same
    assert_eq!(click(1, &mut held)[1..4], ["Wind: Held", "Wind from: West", "Wind speed: 8 m/s"]);
    assert_eq!(sky::state().wind, Some((180.0, 8.0)));
    let from: Vec<String> = (0..8).map(|_| click(2, &mut held)[2].clone()).collect();
    assert_eq!(
        from,
        ["Wind from: North-west", "Wind from: North", "Wind from: North-east", "Wind from: East", "Wind from: South-east", "Wind from: South", "Wind from: South-west", "Wind from: West"]
    );
    let speeds: Vec<String> = (0..7).map(|_| click(3, &mut held)[3].clone()).collect();
    assert_eq!(speeds, ["Wind speed: 12 m/s", "Wind speed: 20 m/s", "Wind speed: 30 m/s", "Wind speed: 40 m/s", "Wind speed: 0 m/s", "Wind speed: 4 m/s", "Wind speed: 8 m/s"]);
    assert_eq!(click(1, &mut held)[1..4], ["Wind: Automatic", "Wind from: Automatic", "Wind speed: Automatic"]);
    // while it follows the weather the buttons remember the last wind: holding it again starts there
    sky::run("wind east 20").unwrap();
    click(1, &mut held);
    assert_eq!(click(1, &mut held)[1..4], ["Wind: Held", "Wind from: East", "Wind speed: 20 m/s"]);
    // the weather speed, up through the presets and round to frozen
    let speeds: Vec<String> = (0..8).map(|_| click(4, &mut held)[4].clone()).collect();
    assert_eq!(
        speeds,
        ["Weather speed: 2x", "Weather speed: 5x", "Weather speed: 10x", "Weather speed: 20x", "Weather speed: 60x", "Weather speed: Paused", "Weather speed: 0.5x", "Weather speed: 1x"]
    );
    assert_eq!(click(5, &mut held)[5], "Vanilla weather sync: Off");
    assert_eq!(click(5, &mut held)[5], "Vanilla weather sync: On");
    let quality: Vec<String> = (0..3).map(|_| click(6, &mut held)[6].clone()).collect();
    assert_eq!(quality, ["Sky quality: High", "Sky quality: Low", "Sky quality: Medium"]);
    // a value between two presets goes on to the next one
    sky::run("speed 3").unwrap();
    assert_eq!(click(4, &mut held)[4], "Weather speed: 5x");
}

#[test]
fn every_setting_is_kept_for_the_next_start() {
    let dir = folder("kept");
    sky::start(&dir);
    let mut held = skies_commands::Held::default();
    // some by command, some by button
    sky::run("weather rainy").unwrap();
    sky::run("wind south 20").unwrap();
    click(4, &mut held); // 1x -> 2x
    click(5, &mut held); // sync off
    click(6, &mut held); // quality high
    let before = sky::state();
    assert_eq!(
        before,
        skies_commands::State { weather: "rainy".into(), wind: Some((90.0, 20.0)), speed: 2.0, sync: false, quality: "high".into() }
    );
    sky::start(&dir); // a new start over the same folder
    assert_eq!(sky::state(), before);
    let mut fresh = skies_commands::Held::default();
    assert_eq!(
        labels(&mut fresh),
        ["Weather: Rainy", "Wind: Held", "Wind from: South", "Wind speed: 20 m/s", "Weather speed: 2x", "Vanilla weather sync: Off", "Sky quality: High"]
    );
    // and "automatic" is kept too
    sky::run("weather auto").unwrap();
    sky::run("wind auto").unwrap();
    sky::start(&dir);
    assert_eq!((sky::state().weather, sky::state().wind), ("auto".to_owned(), None));
}

/// James, on RC1: a new world or another save kept the old one's weather, and a change in one world reached the next.
/// Each world now keeps its own weather (in its own folder), a new world starts a fresh sky, and only the player's own
/// settings (quality, sync) are the same everywhere.
#[test]
fn each_world_keeps_its_own_weather() {
    let dir = folder("worlds");
    let (a, b, c) = (dir.join("saves/a/big_skies"), dir.join("saves/b/big_skies"), dir.join("saves/c/big_skies"));
    sky::start(&dir);
    sky::enter(Some(("000000000000000a", &a)));
    sky::run("weather rainy").unwrap();
    sky::run("wind south 20").unwrap();
    sky::run("speed 2").unwrap();
    sky::run("quality high").unwrap();
    sky::run("sync off").unwrap();
    let in_a = sky::state();
    assert_eq!(in_a, skies_commands::State { weather: "rainy".into(), wind: Some((90.0, 20.0)), speed: 2.0, sync: false, quality: "high".into() });
    assert!(a.join("sky.dat").exists(), "world A's weather is in A's folder");

    // leaving A and joining B: B's own sky, fresh; the player's settings come along
    sky::enter(None);
    assert!(sky::run("weather clear").is_err(), "out of a world, the weather can't be set");
    sky::enter(Some(("000000000000000b", &b)));
    let fresh = skies_commands::State { weather: "auto".into(), wind: None, speed: 1.0, sync: false, quality: "high".into() };
    assert_eq!(sky::state(), fresh, "a world joined after A has none of A's weather");
    sky::run("weather clear").unwrap();
    sky::run("wind north 5").unwrap();

    // back in A: A's weather, untouched by what was done in B
    sky::enter(None);
    sky::enter(Some(("000000000000000a", &a)));
    assert_eq!(sky::state(), in_a, "world A's weather comes back with A, and B's commands did not reach it");

    // straight from A to a new world C, without a tick between: C fresh, and A saved on the way out
    sky::run("speed 3").unwrap();
    sky::enter(Some(("000000000000000c", &c)));
    assert_eq!(sky::state(), fresh, "a new world starts a fresh sky");

    // and after a restart of the game, each world's own again
    sky::start(&dir);
    sky::enter(Some(("000000000000000b", &b)));
    assert_eq!((sky::state().weather, sky::state().wind), ("clear".to_owned(), Some((270.0, 5.0))));
    sky::enter(Some(("000000000000000a", &a)));
    assert_eq!(sky::state(), skies_commands::State { speed: 3.0, ..in_a });
    assert_eq!(sky::state().quality, "high", "the player's settings are kept for every world");
}

/// A server elsewhere (a LAN or online world): its key names a folder in the mod's own, never one in the player's saves,
/// and a key that is not one (a server may send anything) names none.
#[test]
fn a_server_elsewhere_keeps_its_sky_in_the_mods_folder() {
    let data = Path::new("mods-data/big_skies");
    let local = PathBuf::from("saves/World/big_skies");
    assert_eq!(skies_commands::world_folder("00ab12cd34ef5678", Some(local.clone()), data), Some(local), "a world of this game: its own folder");
    assert_eq!(skies_commands::world_folder("00ab12cd34ef5678", None, data), Some(data.join("worlds").join("00ab12cd34ef5678")));
    for bad in ["", "../../saves/World", "..", "C:\\x", "zz", "0123456789abcdef0123456789abcdef0"] {
        assert_eq!(skies_commands::world_folder(bad, None, data), None, "{bad:?} is not a key");
    }
}

/// A world whose folder can't be written (read-only, a full disk) keeps its sky, unsaved; a sky file it can't read (a
/// broken one, or another version's) gives a fresh sky rather than an error.
#[test]
fn a_world_that_cant_be_written_or_read_still_has_a_sky() {
    let dir = folder("unwritable");
    sky::start(&dir);
    // (the sky's file can't be put in place: a folder stands where it goes)
    let locked = dir.join("saves/locked/big_skies");
    std::fs::create_dir_all(locked.join("sky.dat")).unwrap();
    sky::enter(Some(("00000000000000d1", &locked)));
    assert_eq!(sky::state().weather, "auto");
    sky::run("weather rainy").expect("the weather still changes");
    assert_eq!(sky::state().weather, "rainy");
    sky::enter(None);
    sky::enter(Some(("00000000000000d1", &locked)));
    assert_eq!(sky::state().weather, "rainy", "kept in memory for the session");

    for (name, bytes) in [("broken", b"SKY2\x01\x02".to_vec()), ("another-version", b"SKY9 a later format".to_vec()), ("empty", Vec::new())] {
        let world = dir.join("saves").join(name).join("big_skies");
        std::fs::create_dir_all(&world).unwrap();
        std::fs::write(world.join("sky.dat"), &bytes).unwrap();
        sky::enter(Some(("00000000000000d2", &world)));
        assert_eq!(sky::state().weather, "auto", "{name}: a fresh sky");
        sky::run("weather fair").expect("and it runs");
        sky::enter(Some(("00000000000000d3", &dir.join("saves/other/big_skies"))));
    }
}

#[test]
fn every_click_is_a_command_the_chat_completes() {
    // the buttons run only commands the command tree offers (command_trees.rs checks the tree itself)
    let usages = skies_commands::usages();
    let known = |line: &str| {
        let words: Vec<&str> = line.split_whitespace().collect();
        usages.iter().any(|u| {
            let u: Vec<&str> = u.split_whitespace().collect();
            u.len() == words.len() + 1 && u[1..].iter().zip(&words).all(|(a, b)| a == b || a.starts_with('<'))
        })
    };
    sky::start(&folder("tree"));
    let mut held = skies_commands::Held::default();
    for button in 0..7 {
        for _ in 0..10 {
            let line = skies_commands::click(&sky::state(), &mut held, button).unwrap();
            assert!(known(&line), "button {button} runs `/skies {line}`, which the chat does not offer");
            sky::run(&line).unwrap();
        }
    }
    assert!(skies_commands::click(&sky::state(), &mut held, 7).is_none());
}

#[test]
fn rivers_strength_is_the_same_for_the_button_and_the_command() {
    let dir = folder("rivers");
    river::start(&dir);
    assert_eq!(river::strength(), 1.0);
    assert_eq!(rivers_commands::labels(river::strength()), ["River strength: 1.0"]);
    let mut seen = Vec::new();
    for _ in 0..6 {
        let line = rivers_commands::click(river::strength(), 0).unwrap();
        river::run(&line).unwrap();
        seen.push(rivers_commands::labels(river::strength())[0].clone());
    }
    assert_eq!(
        seen,
        ["River strength: 1.5", "River strength: 2.0", "River strength: 3.0", "River strength: 0.0", "River strength: 0.5", "River strength: 1.0"]
    );
    assert!(rivers_commands::click(1.0, 1).is_none());
    // the command sets it, the page shows it
    river::run("strength 1.3").unwrap();
    assert_eq!(rivers_commands::labels(river::strength()), ["River strength: 1.3"]);
    assert_eq!(rivers_commands::click(river::strength(), 0).unwrap(), "strength 1.5", "between two presets: on to the next");
    assert!(river::run("strength 9").is_err() && river::strength() == 1.3, "a value out of range changes nothing");
}

#[test]
fn rivers_strength_is_kept_for_the_next_start() {
    let dir = folder("rivers-kept");
    river::start(&dir);
    river::run("strength 2").unwrap();
    river::start(&dir);
    assert_eq!(river::strength(), 2.0, "by command");
    let line = rivers_commands::click(river::strength(), 0).unwrap();
    river::run(&line).unwrap();
    river::start(&dir);
    assert_eq!(river::strength(), 3.0, "by button");
    // a damaged or out-of-range file is no strength at all: the river's own speed
    for bad in ["lots", "9", "-1", "NaN", ""] {
        std::fs::write(dir.join("strength"), bad).unwrap();
        river::start(&dir);
        assert_eq!(river::strength(), 1.0, "`{bad}` in the file");
    }
}
