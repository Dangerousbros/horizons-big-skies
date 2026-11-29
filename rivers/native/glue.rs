// Horizon Rivers' host on native Horizon: the fork's game/mods.rs for one native mod, driving its SDK
// (`horizon_rivers::horizon_sdk::__host`) through upstream Horizon's hooks and helpers. A client half on the window
// runs the mod and carries the player (or the boat they ride) downstream; a server half, in the level being ticked,
// reads what the mod asks of the world (the biomes from the world's generator, the water's surface where the player
// is), the two talking over mod messages (`rivers:work`, `rivers:answer`).
//
// Built as Horizon Skies' native glue is (skies/native/glue.rs), which is adapted from Orbital Laser's native glue
// (github.com/Stink-O/orbital-laser, MIT License, Copyright (c) 2026 Stink-O).
use super::Game;
use super::native_world_edit::NativeHeightmap;
use horizon_client::text::{self, Text};
use horizon_rivers::horizon_sdk::{__host as host, game as g, world};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

pub(super) const ID: &str = "rivers";
const NAME: &str = "Horizon Rivers";
const VERSION: &str = "@VERSION@";
const WORK: &str = "rivers:work";
const ANSWER: &str = "rivers:answer";
/// A message's bytes at most (the channel's 30 000, less room for its header).
const MESSAGE: usize = 28_000;
/// Columns a read asks in one message (8 bytes each).
const READ_COLUMNS: usize = 3000;

thread_local! {
    /// Started (its `init` ran) on this thread: the window's.
    static STARTED: Cell<Option<bool>> = const { Cell::new(None) };
    static TICKS: Cell<u64> = const { Cell::new(0) };
    static CLIENT: RefCell<Client> = RefCell::new(Client::default());
    static SERVER: RefCell<Server> = RefCell::new(Server::default());
}
/// `/rivers …` heard on the server thread (`horizon-ctl command`): the mod runs on the window's.
static SERVER_COMMANDS: Mutex<Vec<String>> = Mutex::new(Vec::new());

// ---- the client half's state ------------------------------------------------------------------------------------

#[derive(Default)]
struct Client {
    /// Work for the server half, in order, as messages.
    out: VecDeque<Vec<u8>>,
    /// Climate reads coming back in pieces, by tag.
    climate: BTreeMap<u32, Climate>,
    /// The client level last loaded (`client_level_load`).
    level: Option<String>,
    /// The flow map the mesher has (`render.set-water-flow`).
    flow: Option<host::WaterFlow>,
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
    let on = match (horizon_rivers::__EXPORTS.init)() {
        Ok(_) => true,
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

/// `show_mod_output`: what the mod asked of the game.
fn show_output(game: &mut Game<'_>) {
    let out = host::with(|s| std::mem::take(&mut s.out));
    for output in out {
        match output {
            host::Output::Chat { name, text: t } => {
                let mut line = Text::literal(format!("[{name}] ")).with_color(text::GRAY);
                line.push(Text::literal(t));
                chat(game, line);
            }
            host::Output::Climate { tag, columns } => send_climate(tag, &columns),
            host::Output::Surface { tag, columns, heightmap: h } => send_surface(tag, &columns, heightmap(h)),
            // Upstream Horizon's generator has no Continents map (it is the fork's, engine patches 0014 and 0015):
            // no world has these functions, and the mod finds its rivers by the sea.
            host::Output::Density { tag, points, .. } => host::with(|s| {
                s.density.push(world::DensityValues { tag, values: vec![None; points.len()] })
            }),
            host::Output::Push { velocity } => push(game, velocity),
            // (Rivers asks nothing else of the game)
            _ => {}
        }
    }
}

/// `render.set-water-flow`: a new flow map goes to the fluid mesher (horizon_client_render::rivers_flow), and the
/// loaded sections round the rivers it or the last one ran through are meshed again.
fn update_flow(game: &mut Game<'_>) {
    let now = host::with(|s| s.water_flow.clone());
    let before = CLIENT.with(|c| {
        let mut c = c.borrow_mut();
        if c.flow == now {
            return None;
        }
        Some(std::mem::replace(&mut c.flow, now.clone()))
    });
    let Some(before) = before else { return };
    use horizon_client_render::rivers_flow::{self as flow, Map};
    let map = |f: &host::WaterFlow| Map { x: f.x, z: f.z, step: f.step as i32, size: f.size as i32, flow: f.flow.clone() };
    let (old, new) = (before.as_ref().map(map), now.as_ref().map(map));
    flow::set(new.clone());
    // the sections the rivers' surfaces are in (sea level to the Ranges' highest rivers)
    let layout = game.world.layout();
    let (min_y, sections) = (layout.min_y(), layout.sections() as i32);
    let (s0, s1) = (((40 - min_y) >> 4).clamp(0, sections - 1), ((200 - min_y) >> 4).clamp(0, sections - 1));
    let mut chunks: Vec<(i32, i32)> = game.world.chunks.keys().copied().collect();
    chunks.retain(|&(cx, cz)| {
        let (x0, z0) = (cx * 16, cz * 16);
        [&old, &new].into_iter().flatten().any(|m| m.runs_near(x0, z0, x0 + 15, z0 + 15, 1))
    });
    for (cx, cz) in chunks {
        for sy in s0..=s1 {
            game.world.dirty_sections.insert((cx, sy, cz));
        }
    }
}

/// `world.push-player`, as the fork's engine patch 0013 has it: added to the local player's velocity, or to the
/// boat's they ride (the rider only sits in it, set in the seat each tick), so a current carries both.
fn push(game: &mut Game<'_>, [x, y, z]: [f32; 3]) {
    let spectator = game.player.as_ref().is_none_or(|p| p.spectator);
    if spectator {
        return;
    }
    let add = |v: horizon_core::geometry::Vec3| {
        horizon_core::geometry::Vec3::new(v.x + f64::from(x), v.y + f64::from(y), v.z + f64::from(z))
    };
    let riding = game.riding;
    if let Some(b) = riding.and_then(|id| game.boats.iter_mut().find(|b| b.id == id)) {
        b.velocity = add(b.velocity);
    } else if let Some(p) = game.player.as_mut() {
        p.velocity = add(p.velocity);
    }
}

/// A line in chat, not through system_message (a mod must not hear its own lines).
fn chat(game: &mut Game<'_>, line: Text) {
    let focused = game.screen == super::Screen::Chat;
    game.ui.chat.add(&game.gui.atlas, line, None, horizon_client::chat::ChatSource::Client, game.ticks, focused);
}

// ---- the wire: requests (kind 5, 6) and answers (12, 13) ------------------------------------------------------------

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
/// `world.read-climate`, in pieces of `READ_COLUMNS` columns.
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
/// `world.surface-height`: a few columns, in one message.
fn send_surface(tag: u32, columns: &[(i32, i32)], h: u8) {
    let columns = &columns[..columns.len().min(READ_COLUMNS)];
    let mut w = Writer::new(6);
    w.u32(tag);
    w.0.push(h);
    w.u32(columns.len() as u32);
    for &(x, z) in columns {
        w.i32(x);
        w.i32(z);
    }
    send(w.0);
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
                let tag = r.u32()?;
                let n = r.u32()? as usize;
                let mut heights = Vec::with_capacity(n);
                for _ in 0..n {
                    let has = r.u8()?;
                    let y = r.i32()?;
                    heights.push((has == 1).then_some(y));
                }
                host::with(|s| s.surface.push(world::SurfaceHeights { tag, heights }));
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
                if serve(game, player, dimension, request).is_none() {
                    log::warn!("[mod {ID}] a bad request");
                }
            }
        }
    }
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

fn answer(player: u128, message: Vec<u8>) {
    SERVER.with(|s| s.borrow_mut().answers.entry(player).or_default().push_back(message));
}

fn serve(game: &mut Game<'_>, player: u128, dimension: &str, request: &[u8]) -> Option<()> {
    let mut r = Reader(request);
    match r.u8()? {
        5 => {
            let (tag, offset, total) = (r.u32()?, r.u32()?, r.u32()?);
            let columns = r.columns()?;
            let (names, info, biome_of) = climate(game, &columns);
            // u16::MAX: none
            let mut w = Writer::new(12);
            w.u32(tag);
            w.u32(offset);
            w.u32(total);
            w.strs(&names);
            for (t, d) in info {
                w.f32(t);
                w.f32(d);
            }
            w.u32(biome_of.len() as u32);
            for b in biome_of {
                w.0.extend_from_slice(&b.unwrap_or(u16::MAX).to_le_bytes());
            }
            answer(player, w.0);
        }
        6 => {
            let (tag, h) = (r.u32()?, r.u8()?);
            let columns = r.columns()?;
            let heights = game
                .native_surface_heights(dimension, &columns, heightmap_of(h)?)
                .unwrap_or_else(|_| vec![None; columns.len()]);
            let mut w = Writer::new(13);
            w.u32(tag);
            w.u32(heights.len() as u32);
            for y in heights {
                w.0.push(u8::from(y.is_some()));
                w.i32(y.unwrap_or(0));
            }
            answer(player, w.0);
        }
        _ => return None,
    }
    Some(())
}

/// The fork's `world.read-climate`: the biome of each column at sea level from the level's generator (loaded or not,
/// as a map's preview reads it), with each biome's temperature and downfall; none where the level has none.
fn climate(game: &Game<'_>, columns: &[(i32, i32)]) -> (Vec<String>, Vec<(f32, f32)>, Vec<Option<u16>>) {
    let mut names = Vec::new();
    let mut info = Vec::new();
    let mut out = vec![None; columns.len()];
    let Some(terrain) = game.end.locator() else {
        return (names, info, out);
    };
    let quarts: Vec<[i32; 3]> = columns.iter().map(|&(x, z)| [x >> 2, 63 >> 2, z >> 2]).collect();
    let found = terrain.noise_biomes(&quarts);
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
        description: "Rivers that run: boats and swimmers drift downstream, toward the sea.".to_owned(),
        keys: Vec::new(),
    });
}

pub(super) fn tick(game: &mut Game<'_>) {
    if !running(game) {
        return;
    }
    let heard: Vec<String> = SERVER_COMMANDS.lock().map(|mut c| std::mem::take(&mut *c)).unwrap_or_default();
    for c in heard {
        run_command(game, &c);
    }
    snapshot(game);
    let ticks = TICKS.with(|t| {
        t.set(t.get() + 1);
        t.get()
    });
    (horizon_rivers::__EXPORTS.tick)(ticks);
    show_output(game);
    update_flow(game);
    flush_work(game);
}

/// `/rivers …`: true when it is the mod's.
pub(super) fn command(game: &mut Game<'_>, command: &str) -> bool {
    let line = command.trim_start_matches('/');
    if line != ID && !line.starts_with("rivers ") {
        return false;
    }
    if !game.native_window() {
        if let Ok(mut c) = SERVER_COMMANDS.lock() {
            c.push(line.to_owned());
        }
        return true;
    }
    if !running(game) {
        return false;
    }
    run_command(game, line);
    true
}

fn run_command(game: &mut Game<'_>, line: &str) {
    snapshot(game);
    let args = line.strip_prefix(ID).unwrap_or("").trim_start();
    match (horizon_rivers::__EXPORTS.command)(ID, args) {
        Ok(Some(t)) => chat(game, Text::literal(t)),
        Ok(None) => {}
        Err(t) => chat(game, Text::literal(t).with_color(text::RED)),
    }
    show_output(game);
    update_flow(game);
}

// ---- Options > Mods: the button -----------------------------------------------------------------------------------

/// The strength the mod holds, or None while it isn't running.
fn read_strength(game: &mut Game<'_>) -> Option<f32> {
    if !running(game) {
        return None;
    }
    match (horizon_rivers::__EXPORTS.command)(ID, "state") {
        Ok(Some(t)) => super::rivers_commands::parse_state(&t),
        _ => None,
    }
}

/// The `settings` hook: the button of the mod's page on Options > Mods, labelled with the strength it holds now.
pub(super) fn settings(game: &mut Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == ID {
        if let Some(strength) = read_strength(game) {
            buttons.extend(super::rivers_commands::labels(strength));
        }
    }
}

/// The `settings_click` hook: the button runs `/rivers strength` with the next value (the mod keeps it).
pub(super) fn settings_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    let Some(line) = read_strength(game).and_then(|s| super::rivers_commands::click(s, button)) else { return };
    snapshot(game);
    if let Err(e) = (horizon_rivers::__EXPORTS.command)(ID, &line) {
        log::warn!("[mod {ID}] settings button {button} ({line}): {e}");
    }
    show_output(game);
}

/// The `register_commands` hook: `/rivers` and its usages in the server's command tree, so the chat box colours and
/// completes them (commands.rs).
pub(super) fn register_commands(game: &mut Game<'_>, commands: &mut Vec<crate::mod_api::NativeCommand>) {
    if game.native_on(ID) {
        commands.extend(super::rivers_commands::usages().iter().map(|u| crate::mod_api::NativeCommand::new(u)));
    }
}

/// The `client_level_load` hook.
pub(super) fn client_level_load(_game: &mut Game<'_>, dimension: &str) {
    CLIENT.with(|c| c.borrow_mut().level = Some(dimension.to_owned()));
}

/// The `client_level_unload` hook: leaving the world, the work waiting is dropped.
pub(super) fn client_level_unload(_game: &mut Game<'_>, dimension: &str) {
    CLIENT.with(|c| {
        let mut c = c.borrow_mut();
        if c.level.as_deref() == Some(dimension) {
            c.level = None;
            c.out.clear();
            c.climate.clear();
            c.flow = None;
            horizon_client_render::rivers_flow::set(None);
        }
    });
}

/// The `perform_command` hook: `/rivers` reaching the server through its command tree (the owner's console,
/// `horizon-ctl command`), handed to the window as the `command` hook hands it.
pub(super) fn perform_command(game: &mut Game<'_>, command: &str, ran: &mut bool) {
    let line = command.trim_start_matches('/');
    if *ran || game.native_window() || (line != ID && !line.starts_with("rivers ")) {
        return;
    }
    if let Ok(mut c) = SERVER_COMMANDS.lock() {
        c.push(line.to_owned());
    }
    *ran = true;
}
