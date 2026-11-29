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
const METRES_PER_SECOND: &[&str] = &["0", "5", "10", "20", "30", "40"];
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

/// Every usage of `/skies`, as the engine's `NativeCommand::new` takes them.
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
