// Ranges' host in the game (horizon-client): what a Continents world needs besides its terrain.
//
// - Water. The map's lakes and river pools stand above the sea, where vanilla's generator puts no water, and a
//   native mod can't reach into the generator's fill (it is generic code). So the server fills them as chunks are
//   first generated (`chunk_load` with `new`), in the overworld's own tick (`level_tick_post`), a few chunks a tick:
//   each column's air from the water's bottom up to its level. The water is placed with neighbour updates, so at a
//   fall's lip it pours over.
// - The rivers' current. The map knows which way each river runs and how fast: the window carries the player (or
//   the boat they ride) downstream while they are at a river's surface, and the rivers are drawn running (flow.rs).
//   The window asks the server once for the world's seed and reads the map itself, on a thread of its own.
// - `/ranges`: whether this is a Continents world, and what kind Ranges makes new worlds of the Default type
//   (`/ranges new continents|vanilla`), kept in the game home's ranges.txt, which `save::write_world_gen_settings_with`
//   reads when a world is made. The server runs it (`perform_command`); its answer is shown in the window's chat.
use super::Game;
use horizon_client::text::{self, Text};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::{Mutex, mpsc};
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

/// The `tick` hook: the window shows the server's answers to `/ranges`, and runs the rivers.
pub(super) fn tick(game: &mut Game<'_>) {
    if !game.native_window() {
        return;
    }
    rivers(game);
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
        ["river", x, z] => match (x.parse::<i32>(), z.parse::<i32>(), game.native_world_seed()) {
            (Ok(x), Ok(z), Some(seed)) if horizon_world::worldgen::ranges_terrain::is_continents(seed) => {
                let world = horizon_core::ranges_continents::world(seed);
                (format!("Ranges: at {x} {z}: {}.", world.watershed(x, z)), false)
            }
            (Ok(_), Ok(_), _) => ("Ranges: this is not a Continents world.".into(), true),
            _ => ("/ranges river X Z".into(), true),
        },
        _ => ("/ranges [status] | river X Z | new continents|vanilla".into(), true),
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

const USAGES: &[&str] = &[
    "ranges",
    "ranges status",
    "ranges river <x:integer> <z:integer>",
    "ranges new continents",
    "ranges new vanilla",
];

/// The `register_commands` hook: `/ranges` in the server's command tree, so the chat sends and completes it.
pub(super) fn register_commands(game: &mut Game<'_>, commands: &mut Vec<crate::mod_api::NativeCommand>) {
    if game.native_on(ID) {
        commands.extend(USAGES.iter().map(|u| crate::mod_api::NativeCommand::new(u)));
    }
}

// ---- the rivers' current (the window) ---------------------------------------------------------------------------

const HELLO: &str = "ranges:hello";
const SEED: &str = "ranges:map";
/// Ticks between asking the server for the world's seed, until it answers.
const ASK_EVERY: u64 = 40;
/// Ticks between reads of the column under the player.
const READ_EVERY: u64 = 4;
/// The push a tick for a current of one block a second. A boat on water keeps about nine tenths of its speed a tick,
/// so a steady push p carries it at about 9p blocks a tick (Horizon Rivers measured it).
const PUSH_PER_SPEED: f32 = 1.0 / 180.0;
/// How far below and above a river's surface the player's feet may be to be carried: a boat's rider sits a little
/// below it, a swimmer's feet hang lower.
const BELOW: f64 = 2.5;
const ABOVE: f64 = 0.6;
/// The current drawn round the player: cells a side and blocks a cell (512 blocks across).
const FLOW_CELLS: i32 = 64;
const FLOW_STEP: i32 = 8;
/// How far the player goes before the drawn current is read again round them.
const FLOW_MOVE: i32 = 64;

thread_local! {
    static RIVERS: RefCell<Rivers> = RefCell::new(Rivers::default());
}

#[derive(Default)]
struct Rivers {
    /// The server's answer: a Continents world's seed, `Some(None)` for any other world, `None` before it answers.
    seed: Option<Option<i64>>,
    ticks: u64,
    worker: Option<Worker>,
    /// The column under the player when last read: where, the water's level and the current.
    here: Option<([i32; 2], f32, [f32; 2])>,
    /// The current drawn (flow.rs has it too).
    flow: Option<horizon_client_render::ranges_flow::Map>,
}

/// The map, read on a thread of its own: the window sends where the player is, and takes what it found.
struct Worker {
    ask: mpsc::Sender<[i32; 2]>,
    found: mpsc::Receiver<Found>,
}

enum Found {
    Here([i32; 2], f32, [f32; 2]),
    Flow(horizon_client_render::ranges_flow::Map),
}

impl Worker {
    fn start(seed: i64) -> Option<Self> {
        let (ask, asked) = mpsc::channel::<[i32; 2]>();
        let (tell, found) = mpsc::channel();
        let run = move || {
            let world = horizon_core::ranges_continents::world(seed);
            let mut drawn: Option<[i32; 2]> = None;
            while let Ok(mut p) = asked.recv() {
                // only the newest place matters
                while let Ok(q) = asked.try_recv() {
                    p = q;
                }
                let c = world.cached_column(p[0], p[1]);
                if tell.send(Found::Here(p, c.water, c.current)).is_err() {
                    return;
                }
                let half = FLOW_CELLS * FLOW_STEP / 2;
                let corner =
                    [p[0].div_euclid(FLOW_STEP) * FLOW_STEP - half, p[1].div_euclid(FLOW_STEP) * FLOW_STEP - half];
                if drawn.is_some_and(|d| (d[0] - corner[0]).abs() < FLOW_MOVE && (d[1] - corner[1]).abs() < FLOW_MOVE) {
                    continue;
                }
                drawn = Some(corner);
                let mut flow = Vec::with_capacity((FLOW_CELLS * FLOW_CELLS * 2) as usize);
                for j in 0..FLOW_CELLS {
                    for i in 0..FLOW_CELLS {
                        let (x, z) = (corner[0] + i * FLOW_STEP + FLOW_STEP / 2, corner[1] + j * FLOW_STEP + FLOW_STEP / 2);
                        flow.extend(world.column(x, z).current);
                    }
                }
                let map = horizon_client_render::ranges_flow::Map {
                    x: corner[0],
                    z: corner[1],
                    step: FLOW_STEP,
                    size: FLOW_CELLS,
                    flow,
                };
                if tell.send(Found::Flow(map)).is_err() {
                    return;
                }
            }
        };
        match std::thread::Builder::new().name("ranges rivers".into()).spawn(run) {
            Ok(_) => Some(Worker { ask, found }),
            Err(e) => {
                log::warn!("[mod {ID}] no thread for the rivers' current: {e}");
                None
            }
        }
    }
}

/// The window, each tick: asks for the seed, reads the map round the player, carries them downstream.
fn rivers(game: &mut Game<'_>) {
    if !game.native_on(ID) {
        return;
    }
    let Some((x, y, z, overworld)) = game.native_player().map(|p| (p.x, p.y, p.z, p.dimension == OVERWORLD)) else {
        return;
    };
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    let mut drawn = None;
    let mut hello = false;
    let push = RIVERS.with(|r| {
        let mut r = r.borrow_mut();
        r.ticks += 1;
        if r.seed.is_none() {
            hello = r.ticks % ASK_EVERY == 1;
            return None;
        }
        if !overworld {
            if r.flow.take().is_some() {
                drawn = Some(None);
            }
            r.here = None;
            return None;
        }
        let ticks = r.ticks;
        let worker = r.worker.as_ref()?;
        if ticks % READ_EVERY == 0 {
            let _ = worker.ask.send([bx, bz]);
        }
        let found: Vec<Found> = worker.found.try_iter().collect();
        for f in found {
            match f {
                Found::Here(p, level, current) => r.here = Some((p, level, current)),
                Found::Flow(map) => {
                    r.flow = Some(map.clone());
                    drawn = Some(Some(map));
                }
            }
        }
        // only where the read is for (or next to) the player's column: a teleport waits for its own
        let (p, level, current) = r.here?;
        if (p[0] - bx).abs() > 2 || (p[1] - bz).abs() > 2 || level <= horizon_core::ranges_continents::DRY {
            return None;
        }
        let level = f64::from(level);
        (y >= level - BELOW && y <= level + ABOVE && (current[0] != 0.0 || current[1] != 0.0))
            .then_some([current[0] * PUSH_PER_SPEED, current[1] * PUSH_PER_SPEED])
    });
    if hello {
        // (a server without Ranges never answers; the window keeps asking now and then)
        let _ = game.native_net_send_to_server(HELLO, &[1]);
    }
    if let Some(map) = drawn {
        draw(game, map);
    }
    if let Some([px, pz]) = push {
        carry(game, px, pz);
    }
}

/// The player (or the boat they ride: the rider only sits in it) carried a little downstream.
fn carry(game: &mut Game<'_>, x: f32, z: f32) {
    if game.player.as_ref().is_none_or(|p| p.spectator) {
        return;
    }
    let add =
        |v: horizon_core::geometry::Vec3| horizon_core::geometry::Vec3::new(v.x + f64::from(x), v.y, v.z + f64::from(z));
    let riding = game.riding;
    if let Some(b) = riding.and_then(|id| game.boats.iter_mut().find(|b| b.id == id)) {
        b.velocity = add(b.velocity);
    } else if let Some(p) = game.player.as_mut() {
        p.velocity = add(p.velocity);
    }
}

/// A new current for the fluid mesher, and the loaded sections round the rivers it or the last one ran through
/// meshed again.
fn draw(game: &mut Game<'_>, map: Option<horizon_client_render::ranges_flow::Map>) {
    use horizon_client_render::ranges_flow as flow;
    let old = flow::get();
    flow::set(map.clone());
    let layout = game.world.layout();
    let (min_y, sections) = (layout.min_y(), layout.sections() as i32);
    // the sections the rivers' surfaces are in: the sea to the highest tarns
    let (s0, s1) = (((40 - min_y) >> 4).clamp(0, sections - 1), ((260 - min_y) >> 4).clamp(0, sections - 1));
    let mut chunks: Vec<(i32, i32)> = game.world.chunks.keys().copied().collect();
    chunks.retain(|&(cx, cz)| {
        let (x0, z0) = (cx * 16, cz * 16);
        [&old, &map].into_iter().flatten().any(|m| m.runs_near(x0, z0, x0 + 15, z0 + 15, 1))
    });
    for (cx, cz) in chunks {
        for sy in s0..=s1 {
            game.world.dirty_sections.insert((cx, sy, cz));
        }
    }
}

/// The `net_from_client` hook (server): a window asks for the world's seed; a Continents world's goes back.
pub(super) fn from_client(game: &mut Game<'_>, player: u128, channel: &str, _data: &[u8]) {
    if channel != HELLO || game.native_window() || !game.native_on(ID) {
        return;
    }
    let answer = match game.native_world_seed() {
        Some(seed) if horizon_world::worldgen::ranges_terrain::is_continents(seed) => {
            let mut a = vec![1u8];
            a.extend_from_slice(&seed.to_le_bytes());
            a
        }
        Some(_) => vec![0u8],
        // not known here: the window asks again
        None => return,
    };
    if let Err(e) = game.native_net_send_to_player(player, SEED, &answer) {
        log::debug!("[mod {ID}] the seed waits: {e}");
    }
}

/// The `net_from_server` hook (window): the server's answer, and the map read from then on.
pub(super) fn from_server(game: &mut Game<'_>, channel: &str, data: &[u8]) {
    if channel != SEED || !game.native_window() {
        return;
    }
    let seed = match data {
        [1, rest @ ..] => <[u8; 8]>::try_from(rest).ok().map(i64::from_le_bytes),
        _ => None,
    };
    RIVERS.with(|r| {
        let mut r = r.borrow_mut();
        if r.seed.is_some() {
            return;
        }
        r.seed = Some(seed);
        r.worker = seed.and_then(Worker::start);
    });
}

/// The `client_level_unload` hook: leaving the world, the rivers are forgotten (the worker's thread ends).
pub(super) fn client_level_unload(game: &mut Game<'_>, _dimension: &str) {
    let had = RIVERS.with(|r| std::mem::take(&mut *r.borrow_mut()).flow.is_some());
    if had {
        draw(game, None);
    }
}
