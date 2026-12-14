// `/skies`' command tree: every usage the chat box colours and completes (glue.rs `register_commands`).
//
// The engine builds the tree from usages, words and `<name:kind>` arguments, merging usages that share their words
// (native_server.rs `command_tree`). Its `integer` and `number` arguments carry no range and no suggestions, so a
// number completes the way vanilla's `/time set` does: its usual values are literal words beside the argument
// (`/skies speed` offers 1 2 5 ...), and the argument's name carries the range (`<times_0-60>`). Any value in the
// range is still taken: the mod clamps it.
//
// Plain std, no game types, so the tree is checked on its own (tools/commands/command_trees.rs). A support module
// can't carry `//!` docs.

/// The values `/skies` offers for a number, and the range the mod clamps it to.
const KM: &[&str] = &["4", "8", "16", "30", "45"];
const WIND_FROM: &[&str] = &["north", "east", "south", "west", "n", "e", "s", "w"];
const METRES_PER_SECOND: &[&str] = &["0", "4", "8", "12", "20", "30", "40"];
const SPEED: &[&str] = &["0", "1", "2", "5", "10", "20", "60"];
const BOLT_METRES: &[&str] = &["100", "500", "1000", "2000", "5000", "10000", "30000"];
const STORM_FORMS: &[&str] = &["cell", "cluster", "line", "pulse"];
/// What `/skies weather` holds the days at (`Regime::name`).
const WEATHER: &[&str] = &["auto", "clear", "fair", "showery", "thundery", "overcast", "rainy"];
const QUALITY: &[&str] = &["low", "medium", "high"];
/// The systems a distance in kilometres places, 0 to 45 (`here` is 0).
const PLACED: &[&str] = &["shower", "front", "overcast", "fair"];
/// The commands without arguments.
const PLAIN: &[&str] = &["status", "clear", "dawn", "fog", "aurora", "rainbow", "falls", "on", "off", "reset"];

/// The words of `/skies` that change the world's weather, its sky or its clock (vanilla's weather follows the sky,
/// and `dawn` sets the time): an operator's only, at OPS_LEVEL as vanilla's `/weather` and `/time` (in a single
/// player world, with cheats on). The rest only print (`status`, `falls`) or change what this player's own screen
/// draws (`on`, `off`, `quality`), and stay everyone's.
pub const FOR_OPS: &[&str] = &[
    "storm", "shower", "front", "overcast", "fair", "deck", "clear", "weather", "mood", "day", "wind", "speed",
    "timelapse", "dawn", "fog", "aurora", "rainbow", "bolt", "sync", "reset",
];
pub const OPS_LEVEL: u8 = 2;

/// Whether `/skies <args>` (the words after `skies`) is an operator's (FOR_OPS).
pub fn for_ops(args: &str) -> bool {
    args.split_whitespace().next().is_some_and(|w| FOR_OPS.contains(&w))
}

/// `base`, then `base` with each value after it, then `base <name:number>` beside them.
fn numbers(out: &mut Vec<String>, base: &str, name: &str, values: &[&str]) {
    out.push(format!("{base} <{name}:number>"));
    out.extend(values.iter().map(|v| format!("{base} {v}")));
}

/// A distance in kilometres after `base`: `here`, the usual values, or any number from 0 to 45.
fn distance(out: &mut Vec<String>, base: &str) {
    out.push(base.to_owned());
    out.push(format!("{base} here"));
    numbers(out, base, "km_0-45", KM);
}

/// Every usage of `/skies`, as the engine's `NativeCommand::new` (or `op`, for `for_ops`' words) takes them.
pub fn usages() -> Vec<String> {
    let mut out = vec!["skies".to_owned()];
    out.extend(PLAIN.iter().map(|w| format!("skies {w}")));
    // a storm's form is optional: `/skies storm [cell|cluster|line|pulse] [here|<km>]`
    distance(&mut out, "skies storm");
    for form in STORM_FORMS {
        distance(&mut out, &format!("skies storm {form}"));
    }
    for kind in PLACED {
        distance(&mut out, &format!("skies {kind}"));
    }
    out.extend(WEATHER.iter().map(|w| format!("skies weather {w}")));
    // the wind: held from a compass point or from degrees (the mod counts 0 east, 90 south, 180 west, 270 north),
    // with its speed after
    out.push("skies wind auto".to_owned());
    for from in WIND_FROM {
        out.push(format!("skies wind {from}"));
        numbers(&mut out, &format!("skies wind {from}"), "m/s_0-40", METRES_PER_SECOND);
    }
    out.push("skies wind <degrees_0-360:number>".to_owned());
    numbers(&mut out, "skies wind <degrees_0-360:number>", "m/s_0-40", METRES_PER_SECOND);
    numbers(&mut out, "skies speed", "times_0-60", SPEED);
    out.push("skies bolt".to_owned());
    numbers(&mut out, "skies bolt", "metres_20-30000", BOLT_METRES);
    for word in ["on", "off"] {
        out.push(format!("skies sync {word}"));
    }
    out.extend(QUALITY.iter().map(|w| format!("skies quality {w}")));
    out
}

// ---- Options > Mods: the buttons (glue.rs `settings` and `settings_click`) --------------------------------------------
//
// Seven buttons over the values the commands above set. The mod keeps them (its saved state); a click runs the same
// command a player would type, and the labels are read back from the mod (`/skies state`, which is not in the chat's
// tree), so the page and the chat always show one value.

/// What the mod says its settings are (`/skies state`: `weather=auto wind=270.0:8.0 speed=1 sync=on quality=medium`).
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// `auto`, or the regime the days are held at.
    pub weather: String,
    /// The wind held, as the degrees it blows from and its speed in m/s; None while it follows the weather.
    pub wind: Option<(f32, f32)>,
    pub speed: f32,
    pub sync: bool,
    pub quality: String,
}

impl State {
    pub fn parse(line: &str) -> Option<State> {
        let get = |key: &str| line.split_whitespace().find_map(|w| w.strip_prefix(key)?.strip_prefix('='));
        let wind = match get("wind")? {
            "auto" => None,
            held => {
                let (from, speed) = held.split_once(':')?;
                Some((from.parse().ok()?, speed.parse().ok()?))
            }
        };
        Some(State {
            weather: get("weather")?.to_owned(),
            wind,
            speed: get("speed")?.parse().ok()?,
            sync: get("sync")? == "on",
            quality: get("quality")?.to_owned(),
        })
    }
}

/// The wind the buttons remember while it follows the weather, so that holding it again starts from the last choice
/// (the mod keeps nothing of a wind that isn't held).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub from: f32,
    pub speed: f32,
}

impl Default for Held {
    fn default() -> Self {
        Held { from: 180.0, speed: 8.0 }
    }
}

/// The compass points a direction button steps through, clockwise from the north, as degrees the wind blows *from*
/// (the mod counts 0 east, 90 south, 180 west, 270 north).
pub const POINTS: [(f32, &str); 8] =
    [(270.0, "North"), (315.0, "North-east"), (0.0, "East"), (45.0, "South-east"), (90.0, "South"), (135.0, "South-west"), (180.0, "West"), (225.0, "North-west")];
/// What the wind-speed button steps through, in m/s.
pub const WIND_SPEEDS: [f32; 7] = [0.0, 4.0, 8.0, 12.0, 20.0, 30.0, 40.0];
/// What the weather-speed button steps through, ascending, and back to 0 (frozen).
pub const SPEEDS: [f32; 8] = [0.0, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 60.0];

fn gap(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// The compass point nearest `from`, and how far off it is.
fn nearest_point(from: f32) -> (usize, f32) {
    let (i, _) = POINTS.iter().enumerate().min_by(|a, b| gap(a.1.0, from).total_cmp(&gap(b.1.0, from))).expect("points");
    (i, gap(POINTS[i].0, from))
}

/// The value after `now` in `steps` (ascending): the next one above it, or the first.
fn step_up(steps: &[f32], now: f32) -> f32 {
    steps.iter().copied().find(|s| *s > now + 0.01).unwrap_or(steps[0])
}

fn number(v: f32) -> String {
    format!("{v}")
}

fn capital(word: &str) -> String {
    let mut c = word.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The held wind, once it is one (else what was remembered).
fn remember(state: &State, held: &mut Held) {
    if let Some((from, speed)) = state.wind {
        *held = Held { from, speed };
    }
}

/// The button labels, in order: weather, wind mode, wind direction, wind speed, weather speed, sync, quality.
pub fn labels(state: &State, held: &mut Held) -> Vec<String> {
    remember(state, held);
    let (direction, speed) = match state.wind {
        Some((from, speed)) => {
            let (i, off) = nearest_point(from);
            (if off < 1.0 { POINTS[i].1.to_owned() } else { format!("{} ({from:.0} degrees)", POINTS[i].1) }, format!("{} m/s", number(speed.round())))
        }
        None => ("Automatic".to_owned(), "Automatic".to_owned()),
    };
    vec![
        format!("Weather: {}", if state.weather == "auto" { "Automatic".to_owned() } else { capital(&state.weather) }),
        format!("Wind: {}", if state.wind.is_some() { "Held" } else { "Automatic" }),
        format!("Wind from: {direction}"),
        format!("Wind speed: {speed}"),
        format!("Weather speed: {}", if state.speed <= 0.0 { "Paused".to_owned() } else { format!("{}x", number(state.speed)) }),
        format!("Vanilla weather sync: {}", if state.sync { "On" } else { "Off" }),
        format!("Sky quality: {}", capital(&state.quality)),
    ]
}

/// What a click on button `button` does: the words after `/skies` of the command it runs (None for no such button).
pub fn click(state: &State, held: &mut Held, button: usize) -> Option<String> {
    remember(state, held);
    let wind = |from: f32, speed: f32| format!("wind {from:.0} {}", number(speed));
    Some(match button {
        0 => {
            let at = WEATHER.iter().position(|w| *w == state.weather).unwrap_or(0);
            format!("weather {}", WEATHER[(at + 1) % WEATHER.len()])
        }
        1 if state.wind.is_some() => "wind auto".to_owned(),
        1 => wind(held.from, held.speed),
        2 => {
            let (at, _) = nearest_point(held.from);
            wind(POINTS[(at + 1) % POINTS.len()].0, held.speed)
        }
        3 => wind(held.from, step_up(&WIND_SPEEDS, held.speed)),
        4 => format!("speed {}", number(step_up(&SPEEDS, state.speed))),
        5 => format!("sync {}", if state.sync { "off" } else { "on" }),
        6 => {
            let at = QUALITY.iter().position(|q| *q == state.quality).unwrap_or(1);
            format!("quality {}", QUALITY[(at + 1) % QUALITY.len()])
        }
        _ => return None,
    })
}

/// Where the sky of the world named `key` (the server half's answer) is kept: `local`, the world's own folder, when its
/// server runs in this game (singleplayer, a LAN host); else `worlds/<key>` in the mod's own folder (`data_dir`), for a
/// server elsewhere, so nothing is ever written to the player's own saves for it. None for a key that is not one
/// (1 to 32 hex digits): a server elsewhere may send anything, and the key becomes a folder's name.
pub fn world_folder(key: &str, local: Option<std::path::PathBuf>, data_dir: &std::path::Path) -> Option<std::path::PathBuf> {
    if key.is_empty() || key.len() > 32 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(local.unwrap_or_else(|| data_dir.join("worlds").join(key)))
}
