//! The command trees of Ranges, Big Skies and Rivers, checked without the game: each mod's `native/commands.rs` is
//! plain std, so this file reads them in and plays the engine's part (`command_tree` in the pinned source's
//! game/native_server.rs): it parses every usage as the engine does, merges them into one tree, and completes typed
//! words as a vanilla chat box does over that tree (a literal's name where it starts with the typed word, an
//! argument shown as `<name>`).
//!
//! Run it from the repository root, with no build cache made (rustc writes the one executable, into a scratch folder):
//!     rustc --edition 2021 --test tools/commands/command_trees.rs -o <scratch>/command_trees.exe
//!     <scratch>/command_trees.exe
#![allow(dead_code)]

#[path = "../../ranges/native/commands.rs"]
mod ranges;
#[path = "../../rivers/native/commands.rs"]
mod rivers;
#[path = "../../skies/native/commands.rs"]
mod skies;

use std::collections::BTreeMap;

/// The kinds the engine's usages take, and the brigadier parser each becomes (`parser` in native_server.rs).
fn parser(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "word" | "word?" | "player_name" => "brigadier:string:word",
        "text" | "text?" => "brigadier:string:greedy",
        "integer" => "brigadier:integer",
        "number" => "brigadier:double",
        "boolean" => "brigadier:bool",
        "player" => "minecraft:entity",
        "item" => "minecraft:item_stack",
        "block_pos" => "minecraft:block_pos",
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Literal,
    Argument(&'static str),
}

#[derive(Debug)]
struct Node {
    kind: Kind,
    executable: bool,
    children: BTreeMap<String, Node>,
}

/// `usage_nodes`: the words of a usage as (key, kind, optional), or why the engine leaves it out.
fn usage_nodes(usage: &str) -> Result<Vec<(String, Kind, bool)>, String> {
    let mut out: Vec<(String, Kind, bool)> = Vec::new();
    let (mut optional_seen, mut greedy_seen) = (false, false);
    for word in usage.split_whitespace() {
        if greedy_seen {
            return Err(format!("`{usage}`: a text argument must be last"));
        }
        let (inner, optional) = if let Some(w) = word.strip_prefix('<') {
            (w.strip_suffix('>'), false)
        } else if let Some(w) = word.strip_prefix('[') {
            (w.strip_suffix(']'), true)
        } else {
            if optional_seen {
                return Err(format!("`{usage}`: `{word}` follows an optional argument"));
            }
            let literal = !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-".contains(c));
            if !literal {
                return Err(format!("`{usage}`: `{word}` is not a command word"));
            }
            out.push((word.to_owned(), Kind::Literal, false));
            continue;
        };
        let Some((name, kind)) = inner.and_then(|w| w.split_once(':')) else {
            return Err(format!("`{usage}`: `{word}` is not `<name:kind>`"));
        };
        if optional_seen && !optional {
            return Err(format!("`{usage}`: `{word}` follows an optional argument"));
        }
        let Some(p) = parser(kind) else {
            return Err(format!("`{usage}`: unknown kind `{kind}`"));
        };
        optional_seen |= optional;
        greedy_seen |= p.ends_with("greedy");
        out.push((name.to_owned(), Kind::Argument(p), optional));
    }
    if out.first().is_none_or(|n| n.1 != Kind::Literal) {
        return Err(format!("`{usage}`: a command starts with its name"));
    }
    Ok(out)
}

/// `command_tree`: the usages merged into one tree, and what the engine would leave out.
fn tree(usages: &[String]) -> (BTreeMap<String, Node>, Vec<String>) {
    let mut root: BTreeMap<String, Node> = BTreeMap::new();
    let mut problems = Vec::new();
    for usage in usages {
        let nodes = match usage_nodes(usage) {
            Ok(n) => n,
            Err(e) => {
                problems.push(e);
                continue;
            }
        };
        let mut children = &mut root;
        for (i, (name, kind, _)) in nodes.iter().enumerate() {
            let runnable = nodes.get(i + 1).is_none_or(|n| n.2);
            let entry = children.entry(name.clone()).or_insert_with(|| Node { kind: kind.clone(), executable: false, children: BTreeMap::new() });
            if entry.kind != *kind {
                problems.push(format!("`{usage}`: `{name}` is another kind in an earlier usage"));
                break;
            }
            entry.executable |= runnable;
            children = &mut entry.children;
        }
    }
    (root, problems)
}

fn the_tree(usages: Vec<String>) -> BTreeMap<String, Node> {
    let (root, problems) = tree(&usages);
    assert!(problems.is_empty(), "the engine would leave out: {problems:#?}");
    root
}

/// The child a typed word takes: the literal of that name, else an argument that accepts it. (`block_pos` takes
/// three words, which `runs` handles.)
fn child_for<'a>(at: &'a Node, word: &str) -> Option<&'a Node> {
    if let Some(n) = at.children.get(word).filter(|n| n.kind == Kind::Literal) {
        return Some(n);
    }
    at.children.values().find(|n| match n.kind {
        Kind::Literal => false,
        Kind::Argument("brigadier:integer") => word.parse::<i32>().is_ok(),
        Kind::Argument("brigadier:double") => word.parse::<f64>().is_ok_and(f64::is_finite),
        Kind::Argument("minecraft:block_pos") => false,
        Kind::Argument(_) => true,
    })
}

/// The node the typed words (a command and what follows it) lead to, literals and plain arguments only.
fn node<'a>(root: &'a BTreeMap<String, Node>, words: &[&str]) -> Option<&'a Node> {
    let (first, rest) = words.split_first()?;
    let mut at = root.get(*first)?;
    for w in rest {
        at = child_for(at, w)?;
    }
    Some(at)
}

/// Whether `line` (without its slash) parses to the end on a node a command can run from, as the client colours it:
/// every child that takes the next word is tried, as brigadier's parse does (`river 5 64 ~` is `<pos>`, though `5 64`
/// would also fit `<x> <z>`).
fn runs(root: &BTreeMap<String, Node>, line: &str) -> bool {
    fn from(at: &Node, rest: &[&str]) -> bool {
        let Some((word, after)) = rest.split_first() else { return at.executable };
        let coordinate = |w: &str| w.parse::<i32>().is_ok() || w.strip_prefix('~').is_some_and(|o| o.is_empty() || o.parse::<f64>().is_ok());
        at.children.iter().any(|(name, n)| match n.kind {
            Kind::Literal => name == word && from(n, after),
            Kind::Argument("minecraft:block_pos") => rest.len() >= 3 && rest[..3].iter().all(|w| coordinate(w)) && from(n, &rest[3..]),
            Kind::Argument("brigadier:integer") => word.parse::<i32>().is_ok() && from(n, after),
            Kind::Argument("brigadier:double") => word.parse::<f64>().is_ok_and(f64::is_finite) && from(n, after),
            Kind::Argument(_) => from(n, after),
        })
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some((first, rest)) = words.split_first() else { return false };
    root.get(*first).is_some_and(|at| from(at, rest))
}

/// What the chat box offers after `typed` (the words before the one being typed, the command first) for the word
/// starting `prefix`: the literals that start with it, and the arguments there (shown as `<name>`).
fn complete(root: &BTreeMap<String, Node>, typed: &[&str], prefix: &str) -> (Vec<String>, Vec<String>) {
    let (mut words, mut args) = (Vec::new(), Vec::new());
    let Some(at) = node(root, typed) else { return (words, args) };
    for (name, n) in &at.children {
        match n.kind {
            Kind::Literal if name.starts_with(prefix) => words.push(name.clone()),
            Kind::Argument(_) => args.push(name.clone()),
            Kind::Literal => {}
        }
    }
    words.sort();
    (words, args)
}

fn set(words: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    v.sort();
    v
}

#[test]
fn every_usage_is_one_the_engine_takes() {
    for (name, usages) in [("skies", skies::usages()), ("rivers", rivers::usages()), ("ranges", ranges::usages())] {
        let (root, problems) = tree(&usages);
        assert!(problems.is_empty(), "{name}: {problems:#?}");
        assert_eq!(root.keys().collect::<Vec<_>>(), [name], "one command each");
        let mut seen = std::collections::HashSet::new();
        for u in &usages {
            assert!(seen.insert(u), "{name}: `{u}` twice");
        }
    }
}

#[test]
fn the_subcommands_complete() {
    let s = the_tree(skies::usages());
    let (words, args) = complete(&s, &["skies"], "");
    assert_eq!(
        words,
        set(&["status", "clear", "dawn", "fog", "aurora", "rainbow", "falls", "on", "off", "reset", "storm", "shower", "front", "overcast", "fair", "weather", "wind", "speed", "bolt", "sync", "quality"])
    );
    assert!(args.is_empty());
    assert_eq!(complete(&s, &["skies"], "st").0, set(&["status", "storm"]));
    assert_eq!(complete(&s, &["skies"], "o").0, set(&["on", "off", "overcast"]));
    let r = the_tree(rivers::usages());
    assert_eq!(complete(&r, &["rivers"], "").0, set(&["status", "on", "off", "stats", "strength"]));
    let g = the_tree(ranges::usages());
    assert_eq!(complete(&g, &["ranges"], "").0, set(&["status", "river"]));
}

#[test]
fn enum_arguments_complete_as_words() {
    let s = the_tree(skies::usages());
    assert_eq!(complete(&s, &["skies", "weather"], "").0, set(&["auto", "clear", "fair", "showery", "thundery", "overcast", "rainy"]));
    assert_eq!(complete(&s, &["skies", "quality"], "").0, set(&["low", "medium", "high"]));
    assert_eq!(complete(&s, &["skies", "sync"], "").0, set(&["on", "off"]));
    assert_eq!(complete(&s, &["skies", "storm"], "c").0, set(&["cell", "cluster"]));
    assert_eq!(complete(&s, &["skies", "wind"], "").0, set(&["auto", "north", "east", "south", "west", "n", "e", "s", "w"]));
    assert_eq!(complete(&s, &["skies", "wind"], "").1, ["degrees_0-360"]);
    assert_eq!(complete(&s, &["skies", "wind", "north"], "").1, ["m/s_0-40"]);
    assert_eq!(complete(&s, &["skies", "wind", "north"], "").0, set(&["0", "4", "8", "12", "20", "30", "40"]));
}

#[test]
fn numbers_offer_their_usual_values_and_name_their_range() {
    let s = the_tree(skies::usages());
    let (words, args) = complete(&s, &["skies", "speed"], "");
    assert_eq!(words, set(&["0", "1", "2", "5", "10", "20", "60"]));
    assert_eq!(args, ["times_0-60"]);
    let (words, args) = complete(&s, &["skies", "storm", "line"], "");
    assert_eq!(words, set(&["here", "4", "8", "16", "30", "45"]));
    assert_eq!(args, ["km_0-45"]);
    assert_eq!(complete(&s, &["skies", "bolt"], "2").0, ["2000"]);
    let r = the_tree(rivers::usages());
    assert_eq!(complete(&r, &["rivers", "strength"], "").0, set(&["0", "1", "2", "3"]));
    assert_eq!(complete(&r, &["rivers", "strength"], "").1, ["strength_0-3"]);
}

/// Every offered value is inside the range its argument's name gives (`<name_lo-hi>`), so a suggestion is never a
/// value the mod would clamp away.
#[test]
fn every_offered_value_is_in_the_range_named() {
    fn range(name: &str) -> Option<(f64, f64)> {
        let (lo, hi) = name.rsplit_once('_')?.1.split_once('-')?;
        Some((lo.parse().ok()?, hi.parse().ok()?))
    }
    fn walk(n: &Node, path: &str, checked: &mut usize) {
        let named = n.children.iter().filter(|(_, c)| matches!(c.kind, Kind::Argument(_))).find_map(|(name, _)| range(name));
        if let Some((lo, hi)) = named {
            for (name, c) in &n.children {
                if let (Kind::Literal, Ok(v)) = (&c.kind, name.parse::<f64>()) {
                    assert!((lo..=hi).contains(&v), "{path} {name} is outside {lo}..{hi}");
                    *checked += 1;
                }
            }
        }
        for (name, c) in &n.children {
            walk(c, &format!("{path} {name}"), checked);
        }
    }
    let mut checked = 0;
    for usages in [skies::usages(), rivers::usages()] {
        for (name, n) in &the_tree(usages) {
            walk(n, name, &mut checked);
        }
    }
    assert!(checked > 100, "{checked} values checked");
}

#[test]
fn what_the_mods_run_parses() {
    let s = the_tree(skies::usages());
    for line in [
        "skies", "skies status", "skies storm", "skies storm here", "skies storm 20", "skies storm 12.5", "skies storm line", "skies storm pulse here", "skies storm cluster 30",
        "skies shower 8", "skies front here", "skies overcast", "skies fair 45", "skies weather auto", "skies weather thundery", "skies wind auto", "skies wind west", "skies wind w 12",
        "skies wind north 30", "skies wind 90", "skies wind 135 7.5", "skies speed 10", "skies speed 0.5", "skies bolt", "skies bolt 800", "skies sync off", "skies quality high",
        "skies on", "skies off", "skies reset", "skies dawn", "skies falls",
    ] {
        assert!(runs(&s, line), "`{line}` does not run");
    }
    for line in ["skies storm sideways", "skies quality ultra", "skies speed fast", "skies weather stormy"] {
        assert!(!runs(&s, line), "`{line}` should not run");
    }
    let r = the_tree(rivers::usages());
    for line in ["rivers", "rivers on", "rivers strength 2", "rivers strength 1.5"] {
        assert!(runs(&r, line), "`{line}` does not run");
    }
    assert!(!runs(&r, "rivers strength") && !runs(&r, "rivers strength lots"));
    let g = the_tree(ranges::usages());
    for line in ["ranges", "ranges status", "ranges river 100 -300", "ranges river ~ ~ ~", "ranges river 5 64 ~-20", "ranges river ~10.5 ~ ~"] {
        assert!(runs(&g, line), "`{line}` does not run");
    }
    assert!(!runs(&g, "ranges river 100") && !runs(&g, "ranges river a b c") && !runs(&g, "ranges new vanilla"));
}

/// The subcommands a mod's own `command` matches are the ones its tree completes, so one added there without a
/// usage is caught here. An arm names a command and its aliases (`"status" | "forecast" =>`); every name that is not
/// a hidden alias must complete.
#[test]
fn every_subcommand_the_mods_match_completes() {
    const ALIASES: &[&str] = &["forecast", "deck", "squall", "waterfalls", "timelapse", "mood", "day", "here", "state"];
    fn matched(path: &str) -> Vec<String> {
        let source = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e} (run this from the repository root)"));
        let from = source.find("    fn command(&mut self").expect("the mod's command fn");
        let mut names = Vec::new();
        for line in source[from..].lines().skip(1) {
            if line.starts_with("    }") {
                break;
            }
            let Some(rest) = line.strip_prefix("            \"") else { continue };
            let Some((arm, _)) = rest.split_once("=>") else { continue };
            for name in format!("\"{arm}").split('|') {
                let name = name.trim().trim_matches('"');
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase()) {
                    names.push(name.to_owned());
                }
            }
        }
        names
    }
    for (command, path, usages) in [("skies", "skies/mod/src/lib.rs", skies::usages()), ("rivers", "rivers/mod/src/lib.rs", rivers::usages())] {
        let root = the_tree(usages);
        let offered = complete(&root, &[command], "").0;
        let names = matched(path);
        assert!(names.len() >= 4, "{command}: found {names:?} in {path}");
        for name in names.iter().filter(|n| !ALIASES.contains(&n.as_str())) {
            assert!(offered.contains(name), "{command} {name}: the mod runs it, the chat does not complete it ({offered:?})");
        }
    }
}

#[test]
fn river_coordinates_read_as_a_block_position_does() {
    let at = Some([100.7, 64.0, -20.2]);
    assert_eq!(ranges::column(&["10", "-30"], at), Ok((10, -30)));
    assert_eq!(ranges::column(&["10", "70", "-30"], at), Ok((10, -30)));
    assert_eq!(ranges::column(&["~", "~"], at), Ok((100, -21)), "floored, as the block you stand in");
    assert_eq!(ranges::column(&["~", "~", "~"], at), Ok((100, -21)));
    assert_eq!(ranges::column(&["~-40", "~12.5"], at), Ok((60, -8)));
    assert_eq!(ranges::column(&["5", "~", "~100"], at), Ok((5, 79)));
    assert!(ranges::column(&["~", "~"], None).unwrap_err().contains("needs a player"));
    assert_eq!(ranges::column(&["1", "2"], None), Ok((1, 2)), "the console gives numbers");
    for bad in [&["1"][..], &[], &["a", "2"], &["1", "b"], &["1", "x", "3"], &["~x", "~"], &["1", "2", "3", "4"], &["1.5", "2"]] {
        assert!(ranges::column(bad, at).is_err(), "{bad:?}");
    }
}

/// Every `/skies` word that changes the world's weather, its sky or its clock is an operator's, `dawn` above all;
/// the ones that only print or change this player's own screen stay everyone's; and every usage is one or the other.
#[test]
fn the_sky_s_weather_and_clock_are_for_operators() {
    for word in ["storm", "shower", "front", "overcast", "fair", "clear", "weather", "wind", "speed", "dawn", "fog", "aurora", "rainbow", "bolt", "sync", "reset"] {
        assert!(skies::for_ops(&format!(" {word}")), "{word}");
    }
    for open in ["", " status", " falls", " on", " off", " quality low"] {
        assert!(!skies::for_ops(open), "{open:?}");
    }
    let mut gated = 0;
    for usage in skies::usages() {
        let args = usage.strip_prefix("skies").unwrap();
        let word = args.split_whitespace().next().unwrap_or("");
        assert!(skies::FOR_OPS.contains(&word) || ["", "status", "falls", "on", "off", "quality"].contains(&word), "{usage}");
        gated += skies::for_ops(args) as usize;
    }
    assert!(gated > 50, "{gated}");
}
