// `/rivers`' command tree: every usage the chat box colours and completes (glue.rs `register_commands`). Its numbers
// complete as `/skies`' do (skies/native/commands.rs): the usual values are literal words beside the argument, and the
// argument's name carries the range. A support module can't carry `//!` docs.

/// What `/rivers strength` offers (the mod takes any number from 0 to 3; 1 is the river's own speed).
const STRENGTH: &[&str] = &["0", "1", "2", "3"];

/// Every usage of `/rivers`, as the engine's `NativeCommand::new` takes them.
pub fn usages() -> Vec<String> {
    let mut out: Vec<String> = ["rivers", "rivers status", "rivers on", "rivers off", "rivers stats", "rivers strength <strength_0-3:number>"]
        .map(String::from)
        .into();
    out.extend(STRENGTH.iter().map(|v| format!("rivers strength {v}")));
    out
}

// ---- Options > Mods: the button (glue.rs `settings` and `settings_click`) ----------------------------------------------
//
// One button over `/rivers strength`. The mod keeps the value (its saved `strength`); a click runs the command a player
// would type, and the label is read back from the mod (`/rivers state`, which is not in the chat's tree).

/// What a click steps through, ascending, and back to the first (the river's own speed is 1).
pub const STRENGTHS: [f32; 6] = [0.0, 0.5, 1.0, 1.5, 2.0, 3.0];

/// The strength in `/rivers state` (`strength=1`).
pub fn parse_state(line: &str) -> Option<f32> {
    line.split_whitespace().find_map(|w| w.strip_prefix("strength=")?.parse().ok()).filter(|v: &f32| v.is_finite())
}

/// The button labels (one): `River strength: 1.0`.
pub fn labels(strength: f32) -> Vec<String> {
    vec![format!("River strength: {strength:.1}")]
}

/// What a click on button `button` does: the words after `/rivers` of the command it runs.
pub fn click(strength: f32, button: usize) -> Option<String> {
    (button == 0).then(|| {
        let next = STRENGTHS.iter().copied().find(|s| *s > strength + 0.01).unwrap_or(STRENGTHS[0]);
        format!("strength {next}")
    })
}
