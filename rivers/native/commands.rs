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
