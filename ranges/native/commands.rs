// `/ranges`' command tree: every usage the chat box colours and completes (glue.rs `register_commands`).
//
// `river` takes a block position as `/setblock` does, so the chat completes `~`, `~ ~ ~` and the block looked at; the
// answer is for that position's column (its x and z). `river <x> <z>` stays, as it was. `new` takes the two kinds of
// world. A support module can't carry `//!` docs.

/// What `/ranges new` makes new Default worlds (`ranges.txt`'s `new_worlds`).
const WORLDS: &[&str] = &["continents", "vanilla"];

/// Every usage of `/ranges`, as the engine's `NativeCommand::new` takes them.
pub fn usages() -> Vec<String> {
    let mut out: Vec<String> = ["ranges", "ranges status", "ranges river <pos:block_pos>", "ranges river <x:integer> <z:integer>"]
        .map(String::from)
        .into();
    out.extend(WORLDS.iter().map(|w| format!("ranges new {w}")));
    out
}

/// One coordinate of `/ranges river`, as `/setblock` takes it: a whole number, `~` (where the player stands) or `~`
/// and an offset (`~-40`, `~12.5`). `at` is the player's coordinate, None where no player runs the command (the console).
fn coordinate(word: &str, at: Option<f64>) -> Result<i32, String> {
    if let Some(offset) = word.strip_prefix('~') {
        let at = at.ok_or("`~` needs a player: give the coordinates")?;
        let offset = if offset.is_empty() { Some(0.0) } else { offset.parse::<f64>().ok().filter(|v| v.is_finite()) };
        let offset = offset.ok_or_else(|| format!("`{word}` is not a coordinate (a number, `~` or `~` and an offset)"))?;
        return Ok((at + offset).floor() as i32);
    }
    word.parse::<i32>().map_err(|_| format!("`{word}` is not a coordinate (a whole number, `~` or `~` and an offset)"))
}

/// The column `/ranges river` asks about from the words after `river`: `<x> <z>`, or `<x> <y> <z>` as a block position
/// (the height is read for its form and left out: the water's course is the column's). `at` is the player's x, y and z.
pub fn column(words: &[&str], at: Option<[f64; 3]>) -> Result<(i32, i32), String> {
    let (x, y, z) = match words {
        [x, z] => (x, None, z),
        [x, y, z] => (x, Some(y), z),
        _ => return Err("/ranges river <x> <z>  or  /ranges river <x> <y> <z>  (`~` is where you stand)".into()),
    };
    if let Some(y) = y {
        coordinate(y, at.map(|p| p[1]))?;
    }
    Ok((coordinate(x, at.map(|p| p[0]))?, coordinate(z, at.map(|p| p[2]))?))
}
