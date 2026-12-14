// Big Skies' host on native Horizon: the fork's game/mods.rs (tick_mods, mods_frame, mod_command,
// show_mod_output) for one native mod, driving its SDK (`horizon_skies::horizon_sdk::__host`) through upstream
// Horizon's hooks and helpers. A client half on the window runs the mod; a server half, in the level being ticked,
// does its world work (vanilla's weather kept in step, the snow round the player, the climate from the world's
// generator), the two talking over mod messages (`skies:work`, `skies:answer`).
//
// Adapted from Orbital Laser's native glue (github.com/Stink-O/orbital-laser, MIT License, Copyright (c) 2026 Stink-O):
// the wire, the two halves and the hooks are its; the climate is Skies' own.
use super::Game;
use super::native_world_columns::NativeColumnBlocks;
use super::native_world_edit::NativeHeightmap;
use horizon_client::text::{self, Text};
use horizon_skies::horizon_sdk::{__host as host, game as g, world};
/// The mod's SDK, for Big Skies' `[api]` package (the land handed in, the weather handed out: docs/modpack-synergy.md).
pub use horizon_skies::horizon_sdk as sdk;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

/// The mod's id on Horizon (its settings, its data folder, its row on Options > Mods); its command is `/skies`.
pub(super) const ID: &str = "big_skies";
const COMMAND: &str = "skies";
const NAME: &str = "Big Skies";
const VERSION: &str = "@VERSION@";
const WORK: &str = "skies:work";
const ANSWER: &str = "skies:answer";
/// A message's bytes at most (the channel's 30 000, less room for its header).
const MESSAGE: usize = 28_000;
/// Columns a read asks in one message (8 bytes each); the answers are split by their own size.
const READ_COLUMNS: usize = 3000;

thread_local! {
    /// Started (its `init` ran) on this thread: the window's.
    static STARTED: Cell<Option<bool>> = const { Cell::new(None) };
    static TICKS: Cell<u64> = const { Cell::new(0) };
    static CLIENT: RefCell<Client> = RefCell::new(Client::default());
    static SERVER: RefCell<Server> = RefCell::new(Server::default());
    /// Whether the game's own clouds, fog and weather are off for the sky (None: not yet read from VANILLA_SKY).
    static VANILLA_OFF: Cell<Option<bool>> = const { Cell::new(None) };
}
/// The file in the mod's data folder that says Skies turned the game's clouds, fog and weather off, and the clouds'
/// mode to bring back.
const VANILLA_SKY: &str = "vanilla-sky.txt";
/// `/skies …` heard on the server thread (`horizon-ctl command`): the mod runs on the window's.
static SERVER_COMMANDS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The worlds whose server runs in this game (singleplayer, a LAN host), by the key the server half gives them: the
/// folder in each where the sky is kept (`<world>/big_skies`). The window takes its world's folder from here; a key
/// not here is a server elsewhere, whose sky the window keeps in the mod's own folder (`worlds/<key>`).
static WORLDS: Mutex<BTreeMap<String, std::path::PathBuf>> = Mutex::new(BTreeMap::new());
/// Ticks the window waits for the server half to say which world it is before taking it for a server without Big
/// Skies (whose sky is then kept under one key for all such servers).
const WORLD_WAIT: u64 = 200;
/// That key.
const NO_SERVER_HALF: &str = "server-without-big-skies";

/// With Ranges in the game: how the server half reads the world's generator at a column without building any of
/// Ranges' map (`ranges::read_built`, set by Big Skies' `[api]` at start: api/src/lib.rs). In a Continents world it
/// runs the read only where the map round the column is built, and says whether it did; None without Ranges.
/// (The climate grid's points lie 2 km apart over 98 km: read straight, a new world's first answer built some 49 of
/// the map's 16 km tiles on the server thread, one after another, and the game's loop waited on it.)
pub static READ_BUILT: std::sync::OnceLock<fn(i64, i32, i32, &mut dyn FnMut()) -> bool> = std::sync::OnceLock::new();
/// The server thread's time each level tick for the climate's answers: their points are read a slice a tick.
const CLIMATE_BUDGET: std::time::Duration = std::time::Duration::from_micros(400);

// ---- the client half's state ------------------------------------------------------------------------------------

#[derive(Default)]
struct Client {
    /// Work for the server half, in order, as messages.
    out: VecDeque<Vec<u8>>,
    /// Answers coming back in pieces: column reads and climate reads by tag.
    columns: BTreeMap<u32, Columns>,
    climate: BTreeMap<u32, Climate>,
    /// The client level last loaded (`client_level_load`).
    level: Option<String>,
    /// The tick the window asked the server half which world this is, until it answered.
    world_asked: Option<u64>,
}

/// A column read coming back in pieces.
#[derive(Default)]
struct Columns {
    total: usize,
    got: usize,
    span: usize,
    palette: Vec<String>,
    index: BTreeMap<String, u16>,
    bases: Vec<Option<i32>>,
    blocks: Vec<u16>,
    tints: Vec<u32>,
}

/// A climate read coming back in pieces.
#[derive(Default)]
struct Climate {
    total: usize,
    got: usize,
    biomes: Vec<String>,
    temperatures: Vec<f32>,
    downfalls: Vec<f32>,
    index: BTreeMap<String, u16>,
    columns: Vec<Option<u16>>,
}

// ---- starting -----------------------------------------------------------------------------------------------------

fn running(game: &mut Game<'_>) -> bool {
    if !game.native_window() || !game.native_on(ID) {
        return false;
    }
    if let Some(on) = STARTED.with(Cell::get) {
        return on;
    }
    let dir = game.native_data_dir(ID);
    host::with(|s| {
        s.id = ID.to_owned();
        s.name = NAME.to_owned();
        s.data_dir = dir;
    });
    let on = match (horizon_skies::__EXPORTS.init)() {
        Ok(_) => {
            log::info!("[mod {ID}] {NAME} {VERSION} on (the sky, the weather and the light)");
            true
        }
        Err(e) => {
            log::warn!("mod {ID} did not start: {e}");
            false
        }
    };
    STARTED.with(|s| s.set(Some(on)));
    show_output(game);
    on
}

/// What the mod reads of the game this tick: where the player is, and the clock.
fn snapshot(game: &mut Game<'_>) {
    let snapshot = host::Snapshot {
        player: game.native_player().map(|p| g::Player {
            x: p.x,
            y: p.y,
            z: p.z,
            yaw: p.yaw,
            pitch: p.pitch,
            health: 20.0,
            food: 20,
            dimension: p.dimension.to_owned(),
        }),
        // (the SDK keeps the fork's unsigned clock)
        clock: game.native_clock().map(|c| g::Clock {
            game_time: c.game_time.max(0) as u64,
            day_time: c.day_time.max(0) as u64,
        }),
        ..host::Snapshot::default()
    };
    host::with(|s| s.snapshot = snapshot);
}

fn heightmap(h: world::Heightmap) -> u8 {
    match h {
        world::Heightmap::WorldSurface => 1,
        world::Heightmap::MotionBlocking => 2,
        world::Heightmap::MotionBlockingNoLeaves => 3,
        world::Heightmap::OceanFloor => 4,
    }
}
fn heightmap_of(h: u8) -> Option<NativeHeightmap> {
    Some(match h {
        1 => NativeHeightmap::WorldSurface,
        2 => NativeHeightmap::MotionBlocking,
        3 => NativeHeightmap::MotionBlockingNoLeaves,
        4 => NativeHeightmap::OceanFloor,
        _ => return None,
    })
}

/// `show_mod_output`, and the post pass the mod keeps.
fn show_output(game: &mut Game<'_>) {
    let (out, post, params, data) =
        host::with(|s| (std::mem::take(&mut s.out), s.post_source.clone(), s.post_params, s.post_data.clone()));
    for output in out {
        match output {
            host::Output::Sound { event, at, volume, pitch } => {
                if game.native_window() {
                    game.audio.play(&event, at, volume, pitch);
                }
            }
            host::Output::Commands { commands } => send_commands(&commands),
            host::Output::Chat { name, text: t } => {
                let mut line = Text::literal(format!("[{name}] ")).with_color(text::GRAY);
                line.push(Text::literal(t));
                chat(game, line);
            }
            host::Output::Columns { tag, columns, heightmap: h, below, above } => {
                send_columns(tag, &columns, heightmap(h), below, above)
            }
            host::Output::Climate { tag, columns } => send_climate(tag, &columns),
            // (Skies asks nothing else of the game)
            _ => {}
        }
    }
    // the pass, while there is a world to draw it over
    let day_time = game.native_clock().map_or(0, |c| c.day_time.max(0) as u64);
    let pass = match (post, params) {
        (Some((source, version)), Some(params)) if game.native_player().is_some() => {
            Some(horizon_client_render::skies_post::Pass { source, version, params, data, day_time })
        }
        _ => None,
    };
    horizon_client_render::skies_post::set(pass);
}

/// A line in chat, not through system_message (a mod must not hear its own lines).
fn chat(game: &mut Game<'_>, line: Text) {
    let focused = game.screen == super::Screen::Chat;
    game.ui.chat.add(&game.gui.atlas, line, None, horizon_client::chat::ChatSource::Client, game.ticks, focused);
}

// ---- the wire: requests (kind 0, 3, 5) and answers (11, 12) --------------------------------------------------------

struct Writer(Vec<u8>);
impl Writer {
    fn new(kind: u8) -> Self {
        Self(vec![kind])
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn strs(&mut self, v: &[String]) {
        self.u32(v.len() as u32);
        for s in v {
            self.str(s);
        }
    }
}
struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        if self.0.len() < n {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes(b.try_into().unwrap()))
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    }
    fn i32(&mut self) -> Option<i32> {
        self.take(4).map(|b| i32::from_le_bytes(b.try_into().unwrap()))
    }
    fn f32(&mut self) -> Option<f32> {
        self.take(4).map(|b| f32::from_le_bytes(b.try_into().unwrap()))
    }
    fn str(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        self.take(n).and_then(|b| String::from_utf8(b.to_vec()).ok())
    }
    fn strs(&mut self) -> Option<Vec<String>> {
        let n = self.u32()? as usize;
        (0..n).map(|_| self.str()).collect()
    }
    fn columns(&mut self) -> Option<Vec<(i32, i32)>> {
        let n = self.u32()? as usize;
        (0..n).map(|_| Some((self.i32()?, self.i32()?))).collect()
    }
}

fn send(message: Vec<u8>) {
    CLIENT.with(|c| c.borrow_mut().out.push_back(message));
}
/// Commands, as many to a message as fit.
fn send_commands(commands: &[String]) {
    for part in commands.chunks(64) {
        let mut w = Writer::new(0);
        w.strs(part);
        send(w.0);
    }
}
fn send_columns(tag: u32, columns: &[(i32, i32)], h: u8, below: u32, above: u32) {
    let parts: Vec<&[(i32, i32)]> = if columns.is_empty() { vec![&[]] } else { columns.chunks(READ_COLUMNS).collect() };
    for (i, part) in parts.into_iter().enumerate() {
        let mut w = Writer::new(3);
        w.u32(tag);
        w.0.push(h);
        w.u32(below);
        w.u32(above);
        w.u32((i * READ_COLUMNS) as u32);
        w.u32(columns.len() as u32);
        w.u32(part.len() as u32);
        for &(x, z) in part {
            w.i32(x);
            w.i32(z);
        }
        send(w.0);
    }
}
/// `world.read-climate`, split as a column read is.
fn send_climate(tag: u32, columns: &[(i32, i32)]) {
    let parts: Vec<&[(i32, i32)]> = if columns.is_empty() { vec![&[]] } else { columns.chunks(READ_COLUMNS).collect() };
    for (i, part) in parts.into_iter().enumerate() {
        let mut w = Writer::new(5);
        w.u32(tag);
        w.u32((i * READ_COLUMNS) as u32);
        w.u32(columns.len() as u32);
        w.u32(part.len() as u32);
        for &(x, z) in part {
            w.i32(x);
            w.i32(z);
        }
        send(w.0);
    }
}

/// The client half: the work waiting goes to the server half, as much as the channel takes this tick, the requests
/// packed into as few messages as they fit (a message, kind 9: requests, each its length then its bytes).
fn flush_work(game: &mut Game<'_>) {
    CLIENT.with(|c| {
        let mut c = c.borrow_mut();
        while !c.out.is_empty() {
            let mut batch = vec![9u8];
            let mut taken = 0;
            for m in c.out.iter() {
                if taken > 0 && batch.len() + 4 + m.len() > MESSAGE {
                    break;
                }
                batch.extend_from_slice(&(m.len() as u32).to_le_bytes());
                batch.extend_from_slice(m);
                taken += 1;
            }
            if let Err(e) = game.native_net_send_to_server(WORK, &batch) {
                if c.out.len() > 512 {
                    static SAID: std::sync::Once = std::sync::Once::new();
                    SAID.call_once(|| log::warn!("[mod {ID}] world work waiting: {e}"));
                    // (a server without the mod never takes it: keep the newest only)
                    let excess = c.out.len() - 256;
                    c.out.drain(..excess);
                }
                break;
            }
            c.out.drain(..taken);
        }
    });
}

/// The `net_from_server` hook: answers from the server half.
pub(super) fn from_server(game: &mut Game<'_>, channel: &str, data: &[u8]) {
    if channel != ANSWER || !game.native_window() {
        return;
    }
    let mut r = Reader(data);
    let Some(kind) = r.u8() else { return };
    let done = CLIENT.with(|c| -> Option<()> {
        let mut c = c.borrow_mut();
        match kind {
            11 => {
                let (tag, offset, total, span) = (r.u32()?, r.u32()? as usize, r.u32()? as usize, r.u32()? as usize);
                let palette = r.strs()?;
                let n = r.u32()? as usize;
                let entry = c.columns.entry(tag).or_insert_with(|| Columns {
                    total,
                    span,
                    bases: vec![None; total],
                    blocks: vec![0; total * span],
                    tints: vec![0; total * 3],
                    ..Columns::default()
                });
                // this piece's palette, as indexes into the whole answer's
                let map: Vec<u16> = palette
                    .into_iter()
                    .map(|name| {
                        if let Some(&i) = entry.index.get(&name) {
                            return i;
                        }
                        let i = entry.palette.len() as u16;
                        entry.palette.push(name.clone());
                        entry.index.insert(name, i);
                        i
                    })
                    .collect();
                for i in 0..n {
                    let k = offset + i;
                    let has = r.u8()?;
                    let base = r.i32()?;
                    if k < entry.total {
                        entry.bases[k] = (has == 1).then_some(base);
                    }
                    for j in 0..entry.span {
                        let b = r.u16()? as usize;
                        if k < entry.total {
                            entry.blocks[k * entry.span + j] = map.get(b).copied().unwrap_or(0);
                        }
                    }
                    for t in 0..3 {
                        let v = r.u32()?;
                        if k < entry.total {
                            entry.tints[k * 3 + t] = v;
                        }
                    }
                }
                entry.got += n;
                if entry.got >= entry.total {
                    let e = c.columns.remove(&tag)?;
                    host::with(|s| {
                        s.columns.push(world::ColumnBlocks {
                            tag,
                            palette: e.palette,
                            bases: e.bases,
                            blocks: e.blocks,
                            tints: e.tints,
                        })
                    });
                }
            }
            12 => {
                let (tag, offset, total) = (r.u32()?, r.u32()? as usize, r.u32()? as usize);
                let names = r.strs()?;
                let mut info = Vec::with_capacity(names.len());
                for _ in 0..names.len() {
                    info.push((r.f32()?, r.f32()?));
                }
                let n = r.u32()? as usize;
                let entry = c
                    .climate
                    .entry(tag)
                    .or_insert_with(|| Climate { total, columns: vec![None; total], ..Climate::default() });
                let map: Vec<u16> = names
                    .into_iter()
                    .zip(info)
                    .map(|(name, (t, d))| {
                        if let Some(&i) = entry.index.get(&name) {
                            return i;
                        }
                        let i = entry.biomes.len() as u16;
                        entry.biomes.push(name.clone());
                        entry.temperatures.push(t);
                        entry.downfalls.push(d);
                        entry.index.insert(name, i);
                        i
                    })
                    .collect();
                for i in 0..n {
                    let b = r.u16()?;
                    if let Some(slot) = entry.columns.get_mut(offset + i) {
                        *slot = map.get(usize::from(b)).copied();
                    }
                }
                entry.got += n;
                if entry.got >= entry.total {
                    let e = c.climate.remove(&tag)?;
                    host::with(|s| {
                        s.climate.push(world::BiomeClimate {
                            tag,
                            biomes: e.biomes,
                            temperatures: e.temperatures,
                            downfalls: e.downfalls,
                            columns: e.columns,
                        })
                    });
                }
            }
            13 => {
                // which world this is: its folder, when its server runs in this game; else one of the mod's own
                let key = r.str()?;
                if key.is_empty() || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                c.world_asked = None;
                let dir = WORLDS.lock().ok().and_then(|w| w.get(&key).cloned());
                let dir = dir.unwrap_or_else(|| game.native_data_dir(ID).join("worlds").join(&key));
                host::with(|s| s.world = Some((key, dir)));
            }
            _ => {}
        }
        Some(())
    });
    if done.is_none() {
        log::warn!("[mod {ID}] a bad answer from the server half");
    }
}

// ---- the server half ----------------------------------------------------------------------------------------------

#[derive(Default)]
struct Server {
    /// Each player's requests, in the order they came.
    work: BTreeMap<u128, VecDeque<Vec<u8>>>,
    /// Answers waiting for the channel, by player.
    answers: BTreeMap<u128, VecDeque<Vec<u8>>>,
    /// Climate reads under way, a slice each level tick (CLIMATE_BUDGET).
    climate: VecDeque<ClimateJob>,
}

/// A `world.read-climate` being answered: the biome at each column, read so far.
struct ClimateJob {
    player: u128,
    dimension: String,
    tag: u32,
    offset: u32,
    total: u32,
    columns: Vec<(i32, i32)>,
    found: Vec<Option<String>>,
}

/// The `net_from_client` hook: a player's request, kept for the tick of their level.
pub(super) fn from_client(game: &mut Game<'_>, player: u128, channel: &str, data: &[u8]) {
    if channel != WORK || game.native_window() || !game.native_on(ID) {
        return;
    }
    SERVER.with(|s| s.borrow_mut().work.entry(player).or_default().push_back(data.to_vec()));
}

/// The `level_tick_post` hook: the requests of the players in this level, in order, and the answers that fit.
pub(super) fn level_tick(game: &mut Game<'_>, dimension: &str) {
    if game.native_window() || !game.native_on(ID) {
        return;
    }
    let players = game.native_server_players();
    // (the world's host: the first to join. Only theirs keeps the world's weather; anyone may read.)
    let host_player = players.first().map(|p| p.uuid);
    let mine: Vec<u128> = players.iter().filter(|p| p.dimension == dimension).map(|p| p.uuid).collect();
    for player in mine {
        let work = SERVER.with(|s| s.borrow_mut().work.remove(&player)).unwrap_or_default();
        for batch in work {
            let mut r = Reader(&batch);
            if r.u8() != Some(9) {
                continue;
            }
            while let Some(n) = r.u32() {
                let Some(request) = r.take(n as usize) else { break };
                if serve(game, player, Some(player) == host_player, dimension, request).is_none() {
                    log::warn!("[mod {ID}] a bad request");
                }
            }
        }
    }
    // the climate, a slice a tick (the reads of players gone dropped)
    SERVER.with(|s| s.borrow_mut().climate.retain(|j| players.iter().any(|p| p.uuid == j.player)));
    climate_slices(game, dimension);
    // answers leave as the channel allows, the rest next tick
    let ids: Vec<u128> = SERVER.with(|s| s.borrow().answers.keys().copied().collect());
    for player in ids {
        loop {
            let Some(m) = SERVER.with(|s| s.borrow_mut().answers.get_mut(&player).and_then(|q| q.pop_front())) else {
                break;
            };
            if m.len() > 30_000 {
                log::warn!("[mod {ID}] an answer of {} bytes left out", m.len());
                continue;
            }
            if let Err(e) = game.native_net_send_to_player(player, ANSWER, &m) {
                log::debug!("[mod {ID}] answers waiting: {e}");
                SERVER.with(|s| s.borrow_mut().answers.entry(player).or_default().push_front(m));
                break;
            }
        }
    }
    SERVER.with(|s| s.borrow_mut().answers.retain(|_, q| !q.is_empty()));
}

/// A world's key: its seed and its folder, hashed (FNV-1a, 64 bits), in hex.
fn world_key(seed: i64, dir: &std::path::Path) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in seed.to_le_bytes().into_iter().chain(dir.to_string_lossy().bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn answer(player: u128, message: Vec<u8>) {
    SERVER.with(|s| s.borrow_mut().answers.entry(player).or_default().push_back(message));
}

/// Whether `line` is one of the commands Skies runs: vanilla's weather, kept in step with the sky overhead.
fn weather_command(line: &str) -> bool {
    let mut words = line.trim_start_matches('/').split_whitespace();
    words.next() == Some("weather")
        && matches!(words.next(), Some("clear" | "rain" | "thunder"))
        && words.next().is_none_or(|n| n.parse::<u32>().is_ok())
        && words.next().is_none()
}

fn serve(game: &mut Game<'_>, player: u128, host_player: bool, dimension: &str, request: &[u8]) -> Option<()> {
    let mut r = Reader(request);
    match r.u8()? {
        7 => {
            // which world this is: a key from its seed and folder (a new world in an old one's folder is another
            // world), and its folder for a window in this game
            let (Some(seed), Some(dir)) = (game.native_world_seed(), game.native_world_dir()) else {
                return Some(());
            };
            let key = world_key(seed, &dir);
            if let Ok(mut w) = WORLDS.lock() {
                w.insert(key.clone(), dir.join(ID));
            }
            let mut w = Writer::new(13);
            w.str(&key);
            answer(player, w.0);
        }
        0 => {
            // the world's weather, as the console runs it: the host's only, and only weather
            for line in r.strs()? {
                if host_player && weather_command(&line) {
                    game.native_run_command(line.trim_start_matches('/'));
                }
            }
        }
        3 => {
            let (tag, h, below, above, offset, total) = (r.u32()?, r.u8()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
            let columns = r.columns()?;
            let (below, above) = (below.min(64), above.min(64));
            let span = (below + above) as usize;
            let read = game
                .native_read_columns(dimension, &columns, heightmap_of(h)?, (below, above))
                .unwrap_or_else(|_| NativeColumnBlocks {
                    bases: vec![None; columns.len()],
                    blocks: vec![0; columns.len() * span],
                    tints: vec![0; columns.len() * 3],
                    ..NativeColumnBlocks::default()
                });
            let palette_bytes: usize = read.palette.iter().map(|p| p.len() + 4).sum();
            let per = ((MESSAGE.saturating_sub(palette_bytes + 32)) / (5 + 2 * span + 12)).max(1);
            for start in (0..columns.len().max(1)).step_by(per) {
                let end = (start + per).min(columns.len());
                let mut w = Writer::new(11);
                w.u32(tag);
                w.u32(offset + start as u32);
                w.u32(total);
                w.u32(span as u32);
                w.strs(&read.palette);
                w.u32((end.saturating_sub(start)) as u32);
                for i in start..end {
                    let base = read.bases.get(i).copied().flatten();
                    w.0.push(u8::from(base.is_some()));
                    w.i32(base.unwrap_or(0));
                    for j in 0..span {
                        w.0.extend_from_slice(&read.blocks.get(i * span + j).copied().unwrap_or(0).to_le_bytes());
                    }
                    for t in 0..3 {
                        w.u32(read.tints.get(i * 3 + t).copied().unwrap_or(0));
                    }
                }
                answer(player, w.0);
            }
        }
        5 => {
            let (tag, offset, total) = (r.u32()?, r.u32()?, r.u32()?);
            let columns = r.columns()?;
            // read a slice a tick (climate_slices); the same read asked again takes the old one's place
            SERVER.with(|s| {
                let mut s = s.borrow_mut();
                s.climate.retain(|j| !(j.player == player && j.tag == tag && j.offset == offset));
                s.climate.push_back(ClimateJob {
                    player,
                    dimension: dimension.to_owned(),
                    tag,
                    offset,
                    total,
                    found: Vec::with_capacity(columns.len()),
                    columns,
                });
            });
        }
        _ => return None,
    }
    Some(())
}

/// The climate reads of the players in this level, a slice of their points this tick (CLIMATE_BUDGET, at least one
/// point), each answered once all its points are read.
fn climate_slices(game: &Game<'_>, dimension: &str) {
    let started = std::time::Instant::now();
    let seed = game.native_world_seed();
    let read_built = READ_BUILT.get().copied();
    loop {
        let Some(mut job) = SERVER.with(|s| {
            let mut s = s.borrow_mut();
            let at = s.climate.iter().position(|j| j.dimension == dimension)?;
            s.climate.remove(at)
        }) else {
            return;
        };
        let Some(terrain) = game.end.locator() else {
            // (no generator: none anywhere)
            job.found.resize(job.columns.len(), None);
            climate_answer(game, job);
            continue;
        };
        while job.found.len() < job.columns.len() {
            let (x, z) = job.columns[job.found.len()];
            let quart = [x >> 2, 63 >> 2, z >> 2];
            let mut got = None;
            let mut read = || got = terrain.noise_biomes(std::slice::from_ref(&quart)).pop().flatten();
            // (with Ranges, a Continents map is read only where it is built: none here yet is none, asked again)
            let mine = match (read_built, seed) {
                (Some(f), Some(seed)) => f(seed, x, z, &mut read),
                _ => {
                    read();
                    true
                }
            };
            job.found.push(got.filter(|_| mine));
            if started.elapsed() >= CLIMATE_BUDGET {
                break;
            }
        }
        if job.found.len() < job.columns.len() {
            SERVER.with(|s| s.borrow_mut().climate.push_front(job));
            return;
        }
        climate_answer(game, job);
        if started.elapsed() >= CLIMATE_BUDGET {
            return;
        }
    }
}

/// A climate read's answer (kind 12): the biomes met, each one's temperature and downfall, and the biome of each
/// column (u16::MAX: none).
fn climate_answer(game: &Game<'_>, job: ClimateJob) {
    let (names, info, biome_of) = climate(game, job.found);
    let mut w = Writer::new(12);
    w.u32(job.tag);
    w.u32(job.offset);
    w.u32(job.total);
    w.strs(&names);
    for (t, d) in info {
        w.f32(t);
        w.f32(d);
    }
    w.u32(biome_of.len() as u32);
    for b in biome_of {
        w.0.extend_from_slice(&b.unwrap_or(u16::MAX).to_le_bytes());
    }
    answer(job.player, w.0);
}

/// The fork's `world.read-climate`: the biome of each column at sea level from the level's generator (loaded or not,
/// as a map's preview reads it; read by `climate_slices`), with each biome's temperature and downfall; none where
/// the level has none, or Ranges' map isn't built yet.
fn climate(game: &Game<'_>, found: Vec<Option<String>>) -> (Vec<String>, Vec<(f32, f32)>, Vec<Option<u16>>) {
    let mut names = Vec::new();
    let mut info = Vec::new();
    let mut out = vec![None; found.len()];
    let biomes = game.res.biomes();
    let mut seen: BTreeMap<String, u16> = BTreeMap::new();
    for (slot, name) in out.iter_mut().zip(found) {
        let Some(name) = name else { continue };
        let index = match seen.get(&name) {
            Some(&i) => i,
            None => {
                let b = biomes.get(biomes.id(&name));
                let i = names.len() as u16;
                info.push((b.temperature, b.downfall));
                names.push(name.clone());
                seen.insert(name, i);
                i
            }
        };
        *slot = Some(index);
    }
    (names, info, out)
}

// ---- the hooks ----------------------------------------------------------------------------------------------------

/// The `mods` hook: the mod's row on Options > Mods.
pub(super) fn mods(game: &mut Game<'_>, mods: &mut Vec<super::native_hooks::NativeMod>) {
    running(game);
    mods.push(super::native_hooks::NativeMod {
        id: ID.to_owned(),
        title: format!("{NAME} {VERSION}"),
        description: "Regional weather: storms, fronts and showers that live and drift across the world.".to_owned(),
        keys: Vec::new(),
    });
}

pub(super) fn tick(game: &mut Game<'_>) {
    if !running(game) {
        if game.native_window() {
            vanilla_sky(game, false);
        }
        return;
    }
    let _watch = watch::enter("big_skies", "the sky's tick");
    let heard: Vec<String> = SERVER_COMMANDS.lock().map(|mut c| std::mem::take(&mut *c)).unwrap_or_default();
    for c in heard {
        run_command(game, &c);
    }
    snapshot(game);
    let ticks = TICKS.with(|t| {
        t.set(t.get() + 1);
        t.get()
    });
    // the world asked of the server half on joining (client_level_load); a server without it never says
    let unanswered = CLIENT.with(|c| {
        let mut c = c.borrow_mut();
        match c.world_asked {
            // (asked on joining, timed from this tick)
            Some(0) => {
                c.world_asked = Some(ticks);
                false
            }
            Some(at) if c.level.is_some() && ticks > at + WORLD_WAIT => {
                c.world_asked = None;
                true
            }
            _ => false,
        }
    });
    if unanswered && host::with(|s| s.world.is_none()) {
        let dir = game.native_data_dir(ID).join("worlds").join(NO_SERVER_HALF);
        host::with(|s| s.world = Some((NO_SERVER_HALF.to_owned(), dir)));
    }
    (horizon_skies::__EXPORTS.tick)(ticks);
    show_output(game);
    flush_work(game);
    let drawing = host::with(|s| s.post_source.is_some());
    vanilla_sky(game, drawing);
}

/// The game's own clouds, fog and weather: off while the sky's pass draws (or the distance gets two hazes, and the
/// sky two lots of clouds and rain), back on when it stops (`/skies off`, the Nether or the End, where vanilla's fog is
/// the dimension's look, the mod turned off on Options > Mods). Only on a change, so an option the player sets by
/// hand meanwhile stays; saved to the options files at once, with a file in the mod's data folder saying Skies did
/// it, so they come back after a crash or with the mod gone. Back on is on: an off found when the sky starts is taken
/// for an older install's hand setting (the README's), not the player's taste.
fn vanilla_sky(game: &mut Game<'_>, sky: bool) {
    let off = VANILLA_OFF.with(Cell::get);
    let off = match off {
        Some(off) => off,
        None => game.native_data_dir(ID).join(VANILLA_SKY).exists(),
    };
    VANILLA_OFF.with(|v| v.set(Some(off)));
    if off == sky {
        return;
    }
    let marker = game.native_data_dir(ID).join(VANILLA_SKY);
    let settings = &mut game.settings;
    if sky {
        let clouds = if settings.clouds == "false" { "true" } else { settings.clouds.as_str() }.to_owned();
        if let Some(dir) = marker.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(&marker, format!("renderClouds={clouds}\n")) {
            log::warn!("[mod {ID}] {VANILLA_SKY} not written: {e}");
        }
        settings.horizon.fog = false;
        settings.horizon.weather = false;
        settings.clouds = "false".to_owned();
        log::info!("[mod {ID}] the game's clouds, fog and weather off while the sky draws its own");
    } else {
        let kept = std::fs::read_to_string(&marker).unwrap_or_default();
        let clouds = kept
            .lines()
            .find_map(|l| l.strip_prefix("renderClouds="))
            .map(str::trim)
            .filter(|c| !c.is_empty() && *c != "false")
            .unwrap_or("true")
            .to_owned();
        settings.horizon.fog = true;
        settings.horizon.weather = true;
        settings.clouds = clouds;
        if let Err(e) = std::fs::remove_file(&marker) {
            log::warn!("[mod {ID}] {VANILLA_SKY} not removed: {e}");
        }
        log::info!("[mod {ID}] the game's clouds, fog and weather back on");
    }
    game.settings.save(&Game::options_path());
    VANILLA_OFF.with(|v| v.set(Some(sky)));
}

pub(super) fn frame(game: &mut Game<'_>, elapsed: std::time::Duration) {
    if STARTED.with(Cell::get) != Some(true) || !game.native_window() {
        return;
    }
    let _watch = watch::enter("big_skies", "the sky's frame");
    (horizon_skies::__EXPORTS.frame)(elapsed.as_secs_f32());
    show_output(game);
}

/// A watch on the mod's hooks (the same as Ranges' [api] has, ranges/native/api/src/watch.rs, copied here since
/// the glue is the game's own module): silent while all is well; says when a hook of Big Skies' has run a second or
/// more, and which.
#[allow(dead_code)]
mod watch {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};

    struct Watch {
        who: &'static str,
        /// The hook running now and when it began (None between hooks).
        inside: Mutex<Option<(&'static str, Instant)>>,
        /// Milliseconds since `start` at the newest window tick (0: none yet).
        beat: AtomicU64,
        start: Instant,
    }

    static WATCH: Mutex<Option<&'static Watch>> = Mutex::new(None);

    fn watch(who: &'static str) -> &'static Watch {
        let mut w = WATCH.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(w) = *w {
            return w;
        }
        let new: &'static Watch =
            Box::leak(Box::new(Watch { who, inside: Mutex::new(None), beat: AtomicU64::new(0), start: Instant::now() }));
        *w = Some(new);
        let spawned = std::thread::Builder::new().name(format!("{who} watch")).spawn(move || look(new));
        if let Err(e) = spawned {
            log::warn!("[{who} watch] no thread to watch from: {e}");
        }
        new
    }

    fn look(w: &'static Watch) {
        let (mut long, mut stalled): (Option<(&str, f32)>, Option<f32>) = (None, None);
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let inside = *w.inside.lock().unwrap_or_else(|e| e.into_inner());
            match (inside, long) {
                (Some((hook, at)), _) if at.elapsed() >= Duration::from_secs(1) => {
                    let s = at.elapsed().as_secs_f32();
                    // (said at once, then every five seconds while it lasts)
                    if long.is_none_or(|(h, said)| h != hook || s - said >= 5.0) {
                        log::warn!("[{} watch] still in {hook} after {s:.1} s", w.who);
                        long = Some((hook, s));
                    }
                }
                (None, Some((hook, s))) => {
                    log::warn!("[{} watch] {hook} came back (it ran over {s:.1} s)", w.who);
                    long = None;
                }
                _ => {}
            }
            let beat = w.beat.load(Ordering::Relaxed);
            if beat == 0 {
                continue;
            }
            let gap = (w.start.elapsed().as_millis() as u64).saturating_sub(beat) as f32 / 1000.0;
            match stalled {
                None if gap >= 3.0 => {
                    let held = inside.map_or_else(|| "no hook of this mod's".to_owned(), |(h, _)| format!("in {h}"));
                    log::warn!("[{} watch] no frame or tick for {gap:.1} s ({held}): the game's loop is held (or the window is minimised)", w.who);
                    stalled = Some(gap);
                }
                Some(_) if gap < 1.0 => {
                    log::warn!("[{} watch] the game's loop runs again", w.who);
                    stalled = None;
                }
                _ => {}
            }
        }
    }

    /// Marks this mod as running `hook` until the guard drops.
    pub fn enter(who: &'static str, hook: &'static str) -> Inside {
        let w = watch(who);
        *w.inside.lock().unwrap_or_else(|e| e.into_inner()) = Some((hook, Instant::now()));
        Inside(w)
    }

    pub struct Inside(&'static Watch);

    impl Drop for Inside {
        fn drop(&mut self) {
            *self.0.inside.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }

    /// A window tick came in a world: the loop is moving.
    pub fn beat(who: &'static str) {
        let w = watch(who);
        w.beat.store((w.start.elapsed().as_millis() as u64).max(1), Ordering::Relaxed);
    }

    /// Out of the world (its ticks may stop for good): the ticks aren't watched until `beat` again.
    #[allow(dead_code)]
    pub fn rest(who: &'static str) {
        watch(who).beat.store(0, Ordering::Relaxed);
    }
}

/// The `shader_params` hook: what the sky lets through, for a Horizon shader pack (`render.set-lighting` as the
/// mod gives it): [0] how much of the sun's light gets through the clouds here, and its colour; [1] the sky's colour
/// at the horizon, and 1 (Skies is here); [2] the sky's colour overhead. A pack reads them as `frame.mods`.
pub(super) fn shader_params(game: &Game<'_>, params: &mut [[f32; 4]; 8]) {
    if !game.native_window() || !game.native_on(ID) {
        return;
    }
    let Some(l) = host::with(|s| s.lighting) else { return };
    params[0] = [l.direct, l.light.0, l.light.1, l.light.2];
    params[1] = [l.horizon.0, l.horizon.1, l.horizon.2, 1.0];
    params[2] = [l.zenith.0, l.zenith.1, l.zenith.2, 0.0];
}

/// Whether `/skies <args>` may run at operator level `level` (commands.rs `for_ops`: the weather, the sky's effects
/// and the clock are an operator's).
fn allowed(level: u8, line: &str) -> bool {
    let args = line.strip_prefix(COMMAND).unwrap_or(line);
    level >= super::skies_commands::OPS_LEVEL || !super::skies_commands::for_ops(args)
}

/// What a player who may not change the sky is told.
fn not_allowed() -> Text {
    Text::literal("Only an operator can change the weather or the clock (in a single player world, turn cheats on)")
        .with_color(text::RED)
}

/// The level of the command's sender on the server: a guest's own (inside their command), else the console's (4).
fn server_level(game: &Game<'_>) -> u8 {
    game.lan_acting_permission.unwrap_or(4)
}

/// `/skies …`: true when it is the mod's.
pub(super) fn command(game: &mut Game<'_>, command: &str) -> bool {
    let line = command.trim_start_matches('/');
    if line != COMMAND && !line.starts_with("skies ") {
        return false;
    }
    if !game.native_window() {
        if allowed(server_level(game), line) {
            if let Ok(mut c) = SERVER_COMMANDS.lock() {
                c.push(line.to_owned());
            }
        } else {
            log::info!("[mod {ID}] /{line} refused: not an operator");
        }
        return true;
    }
    if !running(game) {
        return false;
    }
    // (the window runs `/skies` before the server sees it, so the operator's gate is here too: the level the server
    // gave this player, which in a single player world is the owner's cheats)
    if !allowed(game.ui.registries.permission, line) {
        chat(game, not_allowed());
        return true;
    }
    run_command(game, line);
    true
}

fn run_command(game: &mut Game<'_>, line: &str) {
    snapshot(game);
    let args = line.strip_prefix(COMMAND).unwrap_or("").trim_start();
    match (horizon_skies::__EXPORTS.command)(COMMAND, args) {
        Ok(Some(t)) => chat(game, Text::literal(t)),
        Ok(None) => {}
        Err(t) => chat(game, Text::literal(t).with_color(text::RED)),
    }
    show_output(game);
}

// ---- Options > Mods: the buttons ----------------------------------------------------------------------------------

thread_local! {
    /// The wind the buttons remember while it follows the weather (commands.rs `Held`).
    static HELD: Cell<super::skies_commands::Held> = const { Cell::new(super::skies_commands::Held { from: 180.0, speed: 8.0 }) };
}

/// What the mod says its settings are, or None while it isn't running.
fn read_state(game: &mut Game<'_>) -> Option<super::skies_commands::State> {
    if !running(game) {
        return None;
    }
    match (horizon_skies::__EXPORTS.command)(COMMAND, "state") {
        Ok(Some(t)) => super::skies_commands::State::parse(&t),
        _ => None,
    }
}

/// The `settings` hook: the seven buttons of the mod's page on Options > Mods, labelled with what the mod holds now.
pub(super) fn settings(game: &mut Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id != ID {
        return;
    }
    if let Some(state) = read_state(game) {
        buttons.extend(HELD.with(|h| {
            let mut held = h.get();
            let labels = super::skies_commands::labels(&state, &mut held);
            h.set(held);
            labels
        }));
    }
}

/// The `settings_click` hook: a button runs the command it stands for (the page asks `settings` again after it).
pub(super) fn settings_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    let Some(state) = read_state(game) else { return };
    let line = HELD.with(|h| {
        let mut held = h.get();
        let line = super::skies_commands::click(&state, &mut held, button);
        h.set(held);
        line
    });
    if let Some(line) = line {
        if !allowed(game.ui.registries.permission, &line) {
            chat(game, not_allowed());
            return;
        }
        snapshot(game);
        if let Err(e) = (horizon_skies::__EXPORTS.command)(COMMAND, &line) {
            log::warn!("[mod {ID}] settings button {button} ({line}): {e}");
        }
        show_output(game);
    }
}

/// The `register_commands` hook: `/skies` and its usages in the server's command tree, so the chat box colours and
/// completes them as the game's own (commands.rs; the window's `command` hook still runs them).
pub(super) fn register_commands(game: &mut Game<'_>, commands: &mut Vec<crate::mod_api::NativeCommand>) {
    if game.native_on(ID) {
        use super::skies_commands::{OPS_LEVEL, for_ops};
        commands.extend(super::skies_commands::usages().iter().map(|u| {
            if for_ops(u.strip_prefix(COMMAND).unwrap_or(u)) {
                crate::mod_api::NativeCommand::op(u, OPS_LEVEL)
            } else {
                crate::mod_api::NativeCommand::new(u)
            }
        }));
    }
}

/// The `client_level_load` hook.
pub(super) fn client_level_load(_game: &mut Game<'_>, dimension: &str) {
    CLIENT.with(|c| {
        let mut c = c.borrow_mut();
        c.level = Some(dimension.to_owned());
        // (the tick it was asked is set by the next tick: 0 for now)
        c.world_asked = Some(0);
    });
    // which world this is, from the server half (answer 13)
    send(Writer::new(7).0);
}

/// The `client_level_unload` hook: leaving the world, the pass stops and the work waiting is dropped (the mod saves
/// its state as it always does, every minute).
pub(super) fn client_level_unload(game: &mut Game<'_>, dimension: &str) {
    let left = CLIENT.with(|c| {
        let mut c = c.borrow_mut();
        let left = c.level.as_deref() == Some(dimension);
        if left {
            c.level = None;
            c.out.clear();
            c.columns.clear();
            c.climate.clear();
            c.world_asked = None;
        }
        left
    });
    if left {
        // out of the world: the mod saves its weather there and stops the sky (lib.rs `follow_world`); the next
        // world (or this one, after another dimension) is asked for on joining
        host::with(|s| s.world = None);
    }
    if left && game.native_window() {
        horizon_client_render::skies_post::set(None);
    }
}

/// The `perform_command` hook: `/skies` reaching the server through its command tree (the owner's console,
/// `horizon-ctl command`), handed to the window as the `command` hook hands it.
pub(super) fn perform_command(game: &mut Game<'_>, command: &str, ran: &mut bool) {
    let line = command.trim_start_matches('/');
    if *ran || game.native_window() || (line != COMMAND && !line.starts_with("skies ")) {
        return;
    }
    *ran = true;
    if !allowed(server_level(game), line) {
        log::info!("[mod {ID}] /{line} refused: not an operator");
        game.native_feedback(not_allowed());
        return;
    }
    if let Ok(mut c) = SERVER_COMMANDS.lock() {
        c.push(line.to_owned());
    }
}
