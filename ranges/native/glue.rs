// Ranges' host in the game (horizon-client): what a Continents world needs besides its terrain.
//
// - Water. The map's lakes and river pools stand above the sea, where vanilla's generator puts no water, and a
//   native mod can't reach into the generator's fill (it is generic code). So the server fills them as chunks are
//   first generated (`chunk_load` with `new`), in the overworld's own tick (`level_tick_post`), a few chunks a tick:
//   each column's air from the water's bottom up to its level. The water is placed with neighbour updates, so at a
//   fall's lip it pours over.
// - `/ranges`: whether this is a Continents world, and what kind Ranges makes new worlds of the Default type
//   (`/ranges new continents|vanilla`), kept in the game home's ranges.txt, which `save::write_world_gen_settings_with`
//   reads when a world is made. The server runs it (`perform_command`); its answer is shown in the window's chat.
use super::Game;
use horizon_client::text::{self, Text};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The mod's id on Horizon (its row on Options > Mods); its command is `/ranges`.
pub(super) const ID: &str = "ranges";
const COMMAND: &str = "ranges";
const NAME: &str = "Ranges";
const VERSION: &str = "@VERSION@";
const OVERWORLD: &str = "minecraft:overworld";
/// Chunks filled a tick, at most.
const CHUNKS_A_TICK: usize = 4;
/// How deep a lake fills at most, from its level down.
const DEEPEST: i32 = 64;

/// New chunks of a Continents overworld whose water is still to fill.
static PENDING: Mutex<VecDeque<[i32; 2]>> = Mutex::new(VecDeque::new());
/// The server's answers to `/ranges`, for the window's chat: (line, an error).
static ANSWERS: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());
/// Blocks of water filled since the game started.
static FILLED: AtomicUsize = AtomicUsize::new(0);

/// The Continents map of the world this server runs, if it is a Continents world.
fn map(game: &Game<'_>) -> Option<std::sync::Arc<horizon_core::ranges_continents::World>> {
    let seed = game.native_world_seed()?;
    horizon_world::worldgen::ranges_terrain::is_continents(seed).then(|| horizon_core::ranges_continents::world(seed))
}

/// The `mods` hook: the mod's row on Options > Mods.
pub(super) fn mods(_game: &mut Game<'_>, mods: &mut Vec<super::native_hooks::NativeMod>) {
    mods.push(super::native_hooks::NativeMod {
        id: ID.to_owned(),
        title: format!("{NAME} {VERSION}"),
        description: "Continents: whole continents of ranges, plateaus, lakes and coasts (/ranges new continents)."
            .to_owned(),
        keys: Vec::new(),
    });
}

/// The `chunk_load` hook (server): a new overworld chunk's water waits for the overworld's tick.
pub(super) fn chunk_load(game: &mut Game<'_>, dimension: &str, chunk: [i32; 2], new: bool) {
    if !new || dimension != OVERWORLD || !game.native_on(ID) || map(game).is_none() {
        return;
    }
    if let Ok(mut p) = PENDING.lock() {
        p.push_back(chunk);
    }
}

/// The `level_tick_post` hook (server): fills the water of a few waiting chunks, with the overworld in place.
pub(super) fn level_tick(game: &mut Game<'_>, dimension: &str) {
    if dimension != OVERWORLD || game.native_window() {
        return;
    }
    let batch: Vec<[i32; 2]> = match PENDING.lock() {
        Ok(mut p) if !p.is_empty() => {
            let n = p.len().min(CHUNKS_A_TICK);
            p.drain(..n).collect()
        }
        _ => return,
    };
    let Some(world) = map(game) else { return };
    let Some(water) = game.pack.assets.registry.default_state("minecraft:water") else { return };
    let mut filled = 0usize;
    for [cx, cz] in batch {
        for dx in 0..16 {
            for dz in 0..16 {
                let (x, z) = (cx * 16 + dx, cz * 16 + dz);
                let c = world.cached_column(x, z);
                if c.water <= horizon_core::ranges_continents::DRY || c.water <= c.bottom {
                    continue;
                }
                // blocks y < level are water, down to the bottom; only air is filled
                let top = c.water.ceil() as i32 - 1;
                let bottom = (c.bottom.floor() as i32).max(top - DEEPEST);
                for y in bottom..=top {
                    if game.native_block([x, y, z]) == "minecraft:air" && game.native_set_block(OVERWORLD, [x, y, z], water, 3)
                    {
                        filled += 1;
                    }
                }
            }
        }
    }
    // a running count in the log, now and then
    let total = FILLED.fetch_add(filled, Ordering::Relaxed) + filled;
    if filled > 0 && total / 50_000 != (total - filled) / 50_000 {
        log::info!("[mod {ID}] {total} blocks of lake and river water filled so far");
    }
}

/// A line in chat, not through system_message.
fn chat(game: &mut Game<'_>, line: Text) {
    let focused = game.screen == super::Screen::Chat;
    game.ui.chat.add(&game.gui.atlas, line, None, horizon_client::chat::ChatSource::Client, game.ticks, focused);
}

/// The `tick` hook: the window shows the server's answers to `/ranges`.
pub(super) fn tick(game: &mut Game<'_>) {
    if !game.native_window() {
        return;
    }
    let answers = ANSWERS.lock().map(|mut a| std::mem::take(&mut *a)).unwrap_or_default();
    for (line, error) in answers {
        let line = Text::literal(line);
        chat(game, if error { line.with_color(text::RED) } else { line });
    }
}

/// The game home's ranges.txt: `new_worlds=continents` makes new worlds of the Default type Continents worlds.
fn config() -> std::path::PathBuf {
    std::env::current_dir().unwrap_or_default().join("ranges.txt")
}

fn new_worlds() -> String {
    horizon_world::worldgen::ranges_terrain::new_worlds(std::env::current_dir().ok().as_deref())
}

/// `/ranges …` on the server: its answer.
fn run(game: &Game<'_>, line: &str) -> (String, bool) {
    let args: Vec<&str> = line.split_whitespace().skip(1).collect();
    match args.as_slice() {
        [] | ["status"] => {
            let here = match game.native_world_seed() {
                Some(seed) if horizon_world::worldgen::ranges_terrain::is_continents(seed) => "a Continents world",
                Some(_) => "not a Continents world",
                None => "not known here",
            };
            (format!("Ranges: this is {here}; new Default worlds will be {}.", new_worlds()), false)
        }
        ["new", kind @ ("continents" | "vanilla")] => match std::fs::write(config(), format!("new_worlds={kind}\n")) {
            Ok(()) => (format!("Ranges: new Default worlds will be {kind}. Worlds made before keep their own."), false),
            Err(e) => (format!("Ranges: couldn't save that: {e}"), true),
        },
        _ => ("/ranges [status] | new continents|vanilla".into(), true),
    }
}

/// The `perform_command` hook (server): `/ranges`, reaching the server through its command tree.
pub(super) fn perform_command(game: &mut Game<'_>, command: &str, ran: &mut bool) {
    let line = command.trim_start_matches('/');
    if *ran || game.native_window() || !game.native_on(ID) || (line != COMMAND && !line.starts_with("ranges ")) {
        return;
    }
    let answer = run(game, line);
    log::info!("[mod {ID}] {}", answer.0);
    if let Ok(mut a) = ANSWERS.lock() {
        a.push(answer);
    }
    *ran = true;
}

const USAGES: &[&str] = &["ranges", "ranges status", "ranges new continents", "ranges new vanilla"];

/// The `register_commands` hook: `/ranges` in the server's command tree, so the chat sends and completes it.
pub(super) fn register_commands(game: &mut Game<'_>, commands: &mut Vec<crate::mod_api::NativeCommand>) {
    if game.native_on(ID) {
        commands.extend(USAGES.iter().map(|u| crate::mod_api::NativeCommand::new(u)));
    }
}
