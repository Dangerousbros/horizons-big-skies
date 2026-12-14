// Ranges' host in the game (horizon-client): what a Continents world needs besides its terrain.
//
// - Water. The map's lakes and river pools stand above the sea, where vanilla's aquifers put no water. They are
//   filled as the terrain is generated (terrain.rs `fill_proto`, `far_water`). Here is the fall-back for chunks made
//   before that (worlds made with an older Ranges): the server fills each overworld chunk once, the first time it
//   loads (`chunk_load`), in the overworld's own tick (`level_tick_post`), a few chunks a tick: each column's air, and
//   the plants decorated into a dry bed, from the water's bottom up to its level, with neighbour updates (at a fall's
//   lip it pours over). The chunks done are kept in the world's folder (ranges/water-filled.txt), so a chunk that
//   unloads, or a game that quits, before its turn is filled the next time it loads; a chunk generated with its water
//   is noted there as done (so water a player drains isn't filled again).
// - The rivers' current. The map knows which way each river runs and how fast: the window carries the player (or
//   the boat they ride) downstream while they (or it) are in a river's water, at its surface, reading the map at the
//   player's own column; and the rivers are drawn running (flow.rs).
//   The window asks the server once for the world's seed and reads the map itself, on a thread of its own.
// - New worlds. The Create World screen's World Type list is the game's own and takes no entry from a mod, so while Ranges
//   is on a new world of the Default type is a Continents world (new_world.rs, in `save::write_world_gen_settings_with`);
//   the other types are vanilla's. A world keeps the generator it was made with. The hook reads Ranges' switch from
//   horizon-mods.txt as the world is made.
// - `/ranges`: whether this is a Continents world, and the river of a column. The server runs it (`perform_command`);
//   its answer is shown in the window's chat.
use super::Game;
use horizon_client::text::{self, Text};
use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::io::Write;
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
/// Ticks between writing the chunks done to the world's folder.
const SAVE_EVERY: u64 = 100;
/// What the fill replaces besides air: the plants vanilla's decoration puts on dry ground (a bed that had no water
/// when it was decorated).
const REPLACEABLE: &[&str] = &[
    "minecraft:air",
    "minecraft:cave_air",
    "minecraft:short_grass",
    "minecraft:tall_grass",
    "minecraft:fern",
    "minecraft:large_fern",
    "minecraft:short_dry_grass",
    "minecraft:tall_dry_grass",
    "minecraft:dead_bush",
    "minecraft:bush",
    "minecraft:firefly_bush",
    "minecraft:leaf_litter",
    "minecraft:wildflowers",
    "minecraft:pink_petals",
    "minecraft:snow",
    "minecraft:dandelion",
    "minecraft:poppy",
    "minecraft:blue_orchid",
    "minecraft:allium",
    "minecraft:azure_bluet",
    "minecraft:red_tulip",
    "minecraft:orange_tulip",
    "minecraft:white_tulip",
    "minecraft:pink_tulip",
    "minecraft:oxeye_daisy",
    "minecraft:cornflower",
    "minecraft:lily_of_the_valley",
    "minecraft:sunflower",
    "minecraft:lilac",
    "minecraft:rose_bush",
    "minecraft:peony",
    "minecraft:brown_mushroom",
    "minecraft:red_mushroom",
    "minecraft:sweet_berry_bush",
];

// ---- for the other mods of the pack (docs/modpack-synergy.md) ---------------------------------------------------
// Ranges' `[api]` package (native/api, `ranges::` to the mods that depend on it) reads the map through these: an
// `[api]` package can't name `horizon_core`, but it can reach this module (made `pub` by the manifest) and what it
// re-exports.

/// The Continents map (continents/), for the `[api]` package.
pub use horizon_core::ranges_continents as map;

/// The seed of the Continents world the window plays, once its server has said (`ranges:map`); None before that and
/// for any other world.
static CLIENT_SEED: Mutex<Option<i64>> = Mutex::new(None);

/// The seed of the Continents world this window plays (see CLIENT_SEED).
pub fn client_seed() -> Option<i64> {
    *CLIENT_SEED.lock().unwrap_or_else(|e| e.into_inner())
}

/// For another mod's work on the server thread (Big Skies' climate answer, through Ranges' `[api]`): `read` at
/// column x z of the world of `seed`. In a Continents world it runs only where the map round the column is built,
/// reading only (`World::read_if_built`): no tile is built on the server thread, none waited for. False where it
/// didn't run, or met an unbuilt tile (what it read is then not the map's). Any other world: run as it is.
pub fn read_built(seed: i64, x: i32, z: i32, read: &mut dyn FnMut()) -> bool {
    match horizon_world::worldgen::ranges_terrain::continents_world(seed) {
        Some(world) => world.read_if_built(x, z, read),
        None => {
            read();
            true
        }
    }
}

/// The most sniffers within SNIFFER_REACH blocks of a spot for another to spawn there.
const SNIFFERS_NEAR: usize = 2;
const SNIFFER_REACH: f64 = 96.0;

/// The `potential_spawns` hook (server): sniffers in the deep lush regions (docs/caves.md 11). The engine gives a
/// sniffer no placement rule and no spawn rule (fdc87ae: `no_restrictions`, no `SpawnPlacements` entry), so it would
/// spawn wherever its box fits: in mid-air over a drop, in water. So it is offered only at a spot that suits it, and
/// the engine asks again at every spot of a group: a spot in a deep lush region (its own cells, in a Continents world)
/// with air at its feet and two blocks over them, on a 3 x 3 of moss, clay or dirt with the 3 x 3 over it clear for
/// the sniffer's wide body. It is offered among the ambient spawns (the bats'), whose cap counts bats only: the
/// creature cap is full of the land's own animals in any world, so a creature spawn would never come. As it counts
/// for no cap once spawned, a spot is offered it only while fewer than SNIFFERS_NEAR sniffers are near. The lush
/// caves' biome itself is vanilla's, unchanged.
pub(super) fn potential_spawns(game: &Game<'_>, dimension: &str, category: &str, pos: [i32; 3], entries: &mut Vec<horizon_client::biome::SpawnEntry>) {
    let [x, y, z] = pos;
    if category != "ambient" || dimension != OVERWORLD || y > horizon_core::ranges_continents::caves::deep::TOP {
        return;
    }
    let name = |q: [i32; 3]| game.native_block(q);
    let air = |q: [i32; 3]| matches!(name(q).as_str(), "minecraft:air" | "minecraft:cave_air");
    let clear = |q: [i32; 3]| matches!(name(q).as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:moss_carpet" | "minecraft:short_grass" | "minecraft:fern");
    let floor = |q: [i32; 3]| {
        matches!(name(q).as_str(), "minecraft:moss_block" | "minecraft:clay" | "minecraft:rooted_dirt" | "minecraft:dirt" | "minecraft:grass_block")
    };
    // the cheap reads first: most spots asked are in the rock
    if !air(pos) || !floor([x, y - 1, z]) || !air([x, y + 1, z]) || !air([x, y + 2, z]) {
        return;
    }
    if !game.native_on(ID) {
        return;
    }
    let Some(world) = map(game) else { return };
    let lush = horizon_core::ranges_continents::caves::deep::region::biome_band(&world, x, z)
        .is_some_and(|(style, lo, hi)| style == horizon_core::ranges_continents::caves::deep::region::Style::Lush && (lo..=hi).contains(&y));
    if !lush {
        return;
    }
    for dz in -1..=1 {
        for dx in -1..=1 {
            if !floor([x + dx, y - 1, z + dz]) || !clear([x + dx, y, z + dz]) || !clear([x + dx, y + 1, z + dz]) {
                return;
            }
        }
    }
    let (fx, fy, fz) = (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5);
    let near = game
        .mobs
        .iter()
        .filter(|m| {
            !m.removed
                && m.kind.id == "minecraft:sniffer"
                && (m.position.x - fx).powi(2) + (m.position.y - fy).powi(2) + (m.position.z - fz).powi(2) < SNIFFER_REACH * SNIFFER_REACH
        })
        .count();
    if near >= SNIFFERS_NEAR {
        return;
    }
    // one or two, rarely: the bats' weight is 10
    entries.push(horizon_client::biome::SpawnEntry { entity: "minecraft:sniffer".to_owned(), weight: 2, min: 1, max: 2, constant: false });
}

/// The fall-back fill's state, for the world open on this server.
static FILL: Mutex<Option<Fill>> = Mutex::new(None);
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
        description: "Continents: whole continents of ranges, plateaus, lakes and coasts. New worlds of the Default type are Continents worlds."
            .to_owned(),
        keys: Vec::new(),
    });
}

/// The fall-back fill of one world: the chunks whose water is in place (generated with it, or filled here), and the
/// chunks waiting their turn.
struct Fill {
    /// The world's folder for Ranges (None where the server has no world folder: kept in memory only).
    dir: Option<std::path::PathBuf>,
    done: HashSet<[i32; 2]>,
    /// Done since the last write to the folder.
    unsaved: Vec<[i32; 2]>,
    pending: VecDeque<[i32; 2]>,
    queued: HashSet<[i32; 2]>,
}

impl Fill {
    const FILE: &'static str = "water-filled.txt";

    fn open(dir: Option<std::path::PathBuf>) -> Self {
        let done = dir
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join(Self::FILE)).ok())
            .map(|text| {
                text.lines()
                    .filter_map(|l| {
                        let mut it = l.split_whitespace().map(str::parse::<i32>);
                        Some([it.next()?.ok()?, it.next()?.ok()?])
                    })
                    .collect()
            })
            .unwrap_or_default();
        Fill { dir, done, unsaved: Vec::new(), pending: VecDeque::new(), queued: HashSet::new() }
    }

    fn mark(&mut self, chunk: [i32; 2]) {
        if self.done.insert(chunk) {
            self.unsaved.push(chunk);
        }
    }

    /// The chunks done since the last write, added to the world's file.
    fn save(&mut self) {
        let Some(dir) = &self.dir else {
            self.unsaved.clear();
            return;
        };
        if self.unsaved.is_empty() {
            return;
        }
        let text: String = self.unsaved.iter().map(|[x, z]| format!("{x} {z}\n")).collect();
        let written = std::fs::create_dir_all(dir).and_then(|()| {
            std::fs::OpenOptions::new().create(true).append(true).open(dir.join(Self::FILE))?.write_all(text.as_bytes())
        });
        match written {
            Ok(()) => self.unsaved.clear(),
            Err(e) => log::warn!("[mod {ID}] couldn't note the chunks whose water is in place: {e}"),
        }
    }
}

/// The fall-back fill of the world open on this server, opened (from its folder) when the world changes.
fn with_fill<T>(game: &Game<'_>, f: impl FnOnce(&mut Fill) -> T) -> Option<T> {
    let dir = game.native_world_dir().map(|d| d.join(ID));
    let mut fill = FILL.lock().ok()?;
    if fill.as_ref().is_none_or(|f| f.dir != dir) {
        if let Some(old) = fill.as_mut() {
            old.save();
        }
        *fill = Some(Fill::open(dir));
    }
    fill.as_mut().map(f)
}

/// The `chunk_load` hook (server): an overworld chunk loading. One generated now has its water (terrain.rs
/// `fill_proto`); one made before, not filled yet, waits for the overworld's tick.
pub(super) fn chunk_load(game: &mut Game<'_>, dimension: &str, chunk: [i32; 2], new: bool) {
    if dimension != OVERWORLD || game.native_window() || !game.native_on(ID) || map(game).is_none() {
        return;
    }
    with_fill(game, |f| {
        if new {
            f.mark(chunk);
        } else if !f.done.contains(&chunk) && f.queued.insert(chunk) {
            f.pending.push_back(chunk);
        }
    });
}

/// The `level_tick_post` hook (server): fills the water of a few waiting chunks, with the overworld in place.
pub(super) fn level_tick(game: &mut Game<'_>, dimension: &str) {
    if dimension != OVERWORLD || game.native_window() {
        return;
    }
    let save = game.ticks % SAVE_EVERY == 0;
    let batch: Vec<[i32; 2]> = with_fill(game, |f| {
        if save {
            f.save();
        }
        let n = f.pending.len().min(CHUNKS_A_TICK);
        let batch: Vec<[i32; 2]> = f.pending.drain(..n).collect();
        for c in &batch {
            f.queued.remove(c);
        }
        batch
    })
    .unwrap_or_default();
    if batch.is_empty() {
        return;
    }
    let Some(world) = map(game) else { return };
    let Some(water) = game.pack.assets.registry.default_state("minecraft:water") else { return };
    let mut filled = 0usize;
    let mut done = Vec::new();
    for [cx, cz] in batch {
        // unloaded before its turn: not done, so it waits for its next load
        if !game.world.loaded(cx * 16, cz * 16) {
            continue;
        }
        for dx in 0..16 {
            for dz in 0..16 {
                let (x, z) = (cx * 16 + dx, cz * 16 + dz);
                let Some((top, bottom)) =
                    horizon_world::worldgen::ranges_terrain::water_span(&world.cached_column(x, z))
                else {
                    continue;
                };
                // blocks y < level are water, down to the bottom: air, and the plants of a dry bed, are filled
                for y in bottom..=top {
                    let here = game.native_block([x, y, z]);
                    if REPLACEABLE.contains(&here.as_str()) && game.native_set_block(OVERWORLD, [x, y, z], water, 3) {
                        filled += 1;
                    }
                }
            }
        }
        done.push([cx, cz]);
    }
    with_fill(game, |f| done.into_iter().for_each(|c| f.mark(c)));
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
            (format!("Ranges: this is {here}; new worlds of the Default type are {} worlds.", horizon_world::worldgen::ranges_terrain::new_worlds(game.native_on(ID))), false)
        }
        // (it was a choice kept in ranges.txt; now Ranges on means Continents for the Default type)
        ["new", ..] => ("Ranges: /ranges new is gone. While Ranges is on, new worlds of the Default type are Continents worlds; switch Ranges off in Options > Mods for vanilla ones.".into(), true),
        ["river", words @ ..] => match super::ranges_commands::column(words, game.native_acting_player().map(|p| p.position)) {
            Ok((x, z)) => match game.native_world_seed() {
                Some(seed) if horizon_world::worldgen::ranges_terrain::is_continents(seed) => {
                    let world = horizon_core::ranges_continents::world(seed);
                    (format!("Ranges: at {x} {z}: {}.", world.watershed(x, z)), false)
                }
                _ => ("Ranges: this is not a Continents world.".into(), true),
            },
            Err(why) => (format!("Ranges: {why}"), true),
        },
        _ => ("/ranges [status] | river <x> <z> | river <x> <y> <z>".into(), true),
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

/// The `register_commands` hook: `/ranges` in the server's command tree, so the chat sends and completes it.
pub(super) fn register_commands(game: &mut Game<'_>, commands: &mut Vec<crate::mod_api::NativeCommand>) {
    if game.native_on(ID) {
        commands.extend(super::ranges_commands::usages().iter().map(|u| crate::mod_api::NativeCommand::new(u)));
    }
}

// ---- the rivers' current (the window) ---------------------------------------------------------------------------

const HELLO: &str = "ranges:hello";
const SEED: &str = "ranges:map";
/// Ticks between asking the server for the world's seed, until it answers.
const ASK_EVERY: u64 = 40;
/// Ticks between reads of the columns round the player while they stay in one column (a new column is read at once).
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
    /// The columns round the player when last read: the middle one, and each one's water level and current; and a deep
    /// cave river's channel under the middle one (its level and current).
    here: Option<([i32; 2], Around, Option<(i32, [f32; 2])>)>,
    /// The column last asked for.
    asked: Option<[i32; 2]>,
    /// The current drawn (flow.rs has it too).
    flow: Option<horizon_client_render::ranges_flow::Map>,
}

/// The map, read on a thread of its own: the window sends where the player is, and takes what it found.
struct Worker {
    ask: mpsc::Sender<[i32; 2]>,
    found: mpsc::Receiver<Found>,
}

/// The water level and current of the 3 x 3 columns round one (x fastest), so the player's own column is known though
/// they move on a column before the answer comes back.
type Around = [(f32, [f32; 2]); 9];

enum Found {
    Here([i32; 2], Around, Option<(i32, [f32; 2])>),
    Flow(horizon_client_render::ranges_flow::Map),
}

/// The water level and current at column `p`, from what was read round `middle`: None outside it.
fn at(middle: [i32; 2], around: &Around, p: [i32; 2]) -> Option<(f32, [f32; 2])> {
    let (dx, dz) = (p[0] - middle[0], p[1] - middle[1]);
    ((-1..=1).contains(&dx) && (-1..=1).contains(&dz)).then(|| around[((dz + 1) * 3 + dx + 1) as usize])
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
                let mut around = [(horizon_core::ranges_continents::DRY, [0.0; 2]); 9];
                for (i, a) in around.iter_mut().enumerate() {
                    let c = world.cached_column(p[0] + i as i32 % 3 - 1, p[1] + i as i32 / 3 - 1);
                    *a = (c.water, c.current);
                }
                let deep = horizon_core::ranges_continents::caves::deep::channel(&world, p[0], p[1]);
                if tell.send(Found::Here(p, around, deep)).is_err() {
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
                // the deep caves' rivers: each cell's current where a channel crosses it (sampled every 2 blocks: a
                // channel is 3 to 6 across), none at all where no deep river runs round the player
                let mut deep = Vec::new();
                let span = FLOW_CELLS * FLOW_STEP;
                if horizon_core::ranges_continents::caves::deep::rivers_in(&world, corner[0], corner[1], corner[0] + span, corner[1] + span) {
                    deep.reserve((FLOW_CELLS * FLOW_CELLS * 2) as usize);
                    for j in 0..FLOW_CELLS {
                        for i in 0..FLOW_CELLS {
                            let c = (0..FLOW_STEP * FLOW_STEP / 4).find_map(|k| {
                                let (x, z) = (corner[0] + i * FLOW_STEP + (k % 4) * 2, corner[1] + j * FLOW_STEP + (k / 4) * 2);
                                horizon_core::ranges_continents::caves::deep::channel(&world, x, z)
                            });
                            deep.extend(c.map_or([0.0; 2], |c| c.1));
                        }
                    }
                }
                let map = horizon_client_render::ranges_flow::Map {
                    x: corner[0],
                    z: corner[1],
                    step: FLOW_STEP,
                    size: FLOW_CELLS,
                    flow,
                    deep,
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
    // carried only in water: the boat they ride on or in it, else the player touching it (standing on a bank or a
    // bar beside the river, or over it on a bridge, isn't)
    let wet = match game.riding {
        Some(id) => game.boats.iter().find(|b| b.id == id).is_some_and(|b| b.in_liquid()),
        None => game.player.as_ref().is_some_and(|p| p.fluids.was_touching_water),
    };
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
            r.asked = None;
            return None;
        }
        let ticks = r.ticks;
        let ask = ticks % READ_EVERY == 0 || r.asked != Some([bx, bz]);
        let worker = r.worker.as_ref()?;
        if ask {
            let _ = worker.ask.send([bx, bz]);
        }
        let found: Vec<Found> = worker.found.try_iter().collect();
        if ask {
            r.asked = Some([bx, bz]);
        }
        for f in found {
            match f {
                Found::Here(p, around, deep) => r.here = Some((p, around, deep)),
                Found::Flow(map) => {
                    r.flow = Some(map.clone());
                    drawn = Some(Some(map));
                }
            }
        }
        if !wet {
            return None;
        }
        // the player's own column, from the last read round them (a teleport waits for its own)
        let (middle, around, deep) = r.here.as_ref()?;
        // a deep cave river under the player, in its own band (the y of its water, not the map's river over it)
        if let Some((level, current)) = deep
            && *middle == [bx, bz]
            && y <= f64::from(horizon_client_render::ranges_flow::DEEP_Y) + ABOVE + 1.0
        {
            let level = f64::from(*level) + 1.0;
            return (y >= level - BELOW && y <= level + ABOVE).then_some([current[0] * PUSH_PER_SPEED, current[1] * PUSH_PER_SPEED]);
        }
        let (level, current) = at(*middle, around, [bx, bz])?;
        if level <= horizon_core::ranges_continents::DRY {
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
        *CLIENT_SEED.lock().unwrap_or_else(|e| e.into_inner()) = seed;
    });
}

/// The `client_level_unload` hook: leaving the world, the rivers are forgotten (the worker's thread ends).
pub(super) fn client_level_unload(game: &mut Game<'_>, _dimension: &str) {
    *CLIENT_SEED.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let had = RIVERS.with(|r| std::mem::take(&mut *r.borrow_mut()).flow.is_some());
    if had {
        draw(game, None);
    }
}
