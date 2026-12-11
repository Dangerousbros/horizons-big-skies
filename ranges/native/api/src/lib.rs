//! The face Ranges shows the other mods of the pack (docs/modpack-synergy.md): what the Continents map says round a
//! place, for Big Skies' weather and Horizon Wilds' ambience. A mod that wants it names `ranges` in its bundle's
//! `[dependencies]` (optional, so it builds without Ranges) and calls these under `#[cfg(feature = "ranges")]`.
//!
//! Nothing here blocks: the map is read on a thread of its own, and each call hands back the newest answer there is,
//! asking for a newer one when the place has moved. That thread never competes with the game's world generation: it
//! runs at low priority, builds no tile of the map and waits for none (a tile takes seconds and half the cores to
//! build), but reads only the tiles the game has built already for its own terrain (`map::read_only`). What lies on
//! a tile not built yet is left unread (a grid's cell None, the senses not yet) and asked again a few seconds on.
//! Everything is the window's: the Continents world it plays (its server sends the seed, glue.rs `client_seed`).
use horizon_client::game::ranges_glue as glue;
use horizon_client::mod_api::{ClientLevelUnloadEvent, FrameEvent, Hooks, TickEvent};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub use glue::map::senses::{Cell, Eruption, FLOW_N, FLOW_STEP, Fall, Flow, Hot, Senses, Shore, Stream, Vent};
use glue::map::senses::Geysers;
use horizon_client::mod_api::Host;

static GEYSERS: Mutex<Option<Geysers>> = Mutex::new(None);

/// How hard the geyser `v` plays now (`seconds` of the world's clock, game time / 20): 0 between eruptions, 1 while the
/// game's own geyser block erupts (read from `host`, the block's `potent_sulfur_state`), a fall and a tail of steam
/// after; 1 always for a steady one. One watch for the whole pack: every mod asking about the same geyser in the same
/// tick hears the same answer, and it is the game's eruption, not a clock of the pack's own.
pub fn geyser(host: &dyn Host, v: &Hot, seconds: f64) -> f32 {
    let mut guard = GEYSERS.lock().unwrap_or_else(|e| e.into_inner());
    guard.get_or_insert_with(Geysers::default).see(v, seconds, |p| host.block_property(p, "potent_sulfur_state"))
}

/// The watch on the game's loop (watch.rs), for the pack's other mods too: `watch::enter("ranges", "the sky's bridge")`
/// (the name is this crate's watch, the hook says whose).
#[doc(hidden)]
pub mod watch;

const WHO: &str = "ranges";

/// The log's target: the game's log keeps a mod's info lines only under a `horizon` target.
const LOG: &str = "horizon_mod_ranges";

/// Ranges' trait half: the game's hooks are its mixins'; this only watches the window's loop for a stall (watch.rs).
pub fn hooks() -> Box<dyn Hooks> {
    log::info!(target: LOG, "[mod ranges] the pack's face is on: the map's senses for Big Skies and Horizon Wilds (read only from tiles the game has built), and a watch on the loop");
    Box::new(Ranges)
}

struct Ranges;
impl Hooks for Ranges {
    // (each tick and each frame: a paused game still draws its frames, and its ticks stop)
    fn tick(&self, host: &mut dyn Host, _event: &mut TickEvent) {
        if host.window() && host.player().is_some() {
            watch::beat(WHO);
        }
    }
    fn frame(&self, host: &mut dyn Host, _event: &mut FrameEvent) {
        if host.window() && host.player().is_some() {
            watch::beat(WHO);
        }
    }
    fn client_level_unload(&self, _host: &mut dyn Host, _event: &mut ClientLevelUnloadEvent<'_>) {
        watch::rest(WHO);
    }
}

/// The seed of the Continents world this window plays, once its server has said; None for any other world.
pub fn seed() -> Option<i64> {
    glue::client_seed().or(*TEST_SEED.lock().unwrap_or_else(|e| e.into_inner()))
}

static TEST_SEED: Mutex<Option<i64>> = Mutex::new(None);

/// For the pack's own test (tools/modpack/tests): play the Continents world of `seed` with no server to say so. The
/// game never calls it.
#[doc(hidden)]
pub fn __test_seed(seed: Option<i64>) {
    *TEST_SEED.lock().unwrap_or_else(|e| e.into_inner()) = seed;
}

/// A grid of cells asked for: its north-west corner, each cell's size (blocks), cells a side, the lattice each is
/// read on, and which are read (the rest left None): those whose middle lies within `reach` of `centre`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub corner: [i32; 2],
    pub size: i32,
    pub n: usize,
    pub lattice: i32,
    pub centre: [f64; 2],
    pub reach: f64,
}

/// A grid read: what was asked and its cells (rows, north to south). A cell within reach may be None too, while the
/// tiles under it aren't built (it is asked again).
#[derive(Clone, Debug)]
pub struct Cells {
    pub grid: Grid,
    pub cells: Vec<Option<Cell>>,
}

enum Ask {
    Senses(i64, [i32; 2]),
    Cells(i64, u32, Grid),
}

enum Found {
    Senses(i64, Arc<Senses>),
    /// The place's tiles aren't all built yet: asked again in a while.
    NotYet(i64),
    /// A grid read, and whether every cell asked for was (else asked again in a while).
    Cells(i64, u32, Arc<Cells>, bool),
}

/// Each caller's grid: the one asked for, whether it is on its way, the newest read of it, and when to ask again
/// for the same grid (some of its cells were on tiles not built yet).
type Asked = (Grid, bool, Option<Arc<Cells>>, Option<Instant>);

#[derive(Default)]
struct Service {
    seed: Option<i64>,
    ask: Option<Sender<Ask>>,
    found: Option<Receiver<Found>>,
    /// The place last asked for, and the newest answer.
    asked: Option<[i32; 2]>,
    senses: Option<Arc<Senses>>,
    /// When to ask for the place again although it hasn't moved (its tiles weren't all built).
    again: Option<Instant>,
    grids: HashMap<u32, Asked>,
}

static SERVICE: Mutex<Option<Service>> = Mutex::new(None);

/// How far the place moves before it is read again (blocks).
const MOVE: i32 = 10;

/// How long before what was left unread (on tiles not built yet) is asked for again.
const AGAIN: Duration = Duration::from_secs(5);

/// A grid's cells, each read only if the tiles under it are built (`map::read_only`); and whether all asked were.
fn read_grid(world: &Arc<glue::map::World>, g: &Grid) -> (Cells, bool) {
    let mut cells = Vec::with_capacity(g.n * g.n);
    let mut all = true;
    for j in 0..g.n {
        for i in 0..g.n {
            let (x, z) = (g.corner[0] + i as i32 * g.size, g.corner[1] + j as i32 * g.size);
            let mid = [f64::from(x) + f64::from(g.size) / 2.0, f64::from(z) + f64::from(g.size) / 2.0];
            if (mid[0] - g.centre[0]).hypot(mid[1] - g.centre[1]) > g.reach {
                cells.push(None);
                continue;
            }
            let missed = glue::map::misses();
            let cell = glue::map::senses::cell_if_built(world, x, z, g.size, g.lattice)
                .filter(|_| glue::map::misses() == missed);
            all &= cell.is_some();
            cells.push(cell);
        }
    }
    (Cells { grid: *g, cells }, all)
}

/// A read that took a while goes in the log, with where.
fn slow(what: &str, x: i32, z: i32, started: Instant) {
    let s = started.elapsed().as_secs_f32();
    if s >= 1.0 {
        log::info!(target: LOG, "[mod ranges] {what} round {x} {z} read in {s:.1} s (off the game's threads)");
    }
}

/// The reader: answers on a thread of its own, reading only (`serve`). When a read has met a tile not built (or the
/// tiles' table busy), that thread's own caches may hold some of it: it ends, and a fresh thread carries on.
fn worker(mut asks: Receiver<Ask>, mut found: Sender<Found>) {
    loop {
        let fresh = std::thread::Builder::new().name("ranges senses".into()).spawn(move || serve(asks, found));
        match fresh.map(|t| t.join()) {
            Ok(Ok(Some((a, f)))) => (asks, found) = (a, f),
            Ok(Ok(None)) => return,
            Ok(Err(_)) => {
                log::warn!(target: LOG, "[mod ranges] the senses' reader stopped");
                return;
            }
            Err(e) => {
                log::warn!(target: LOG, "[mod ranges] no thread for the senses: {e}");
                return;
            }
        }
    }
}

/// Answers asks until the channel closes (None), or until a read has met a tile not built (the channels handed back,
/// for a fresh thread).
fn serve(asks: Receiver<Ask>, found: Sender<Found>) -> Option<(Receiver<Ask>, Sender<Found>)> {
    glue::map::read_only();
    priority(LOW);
    // the map of a seed: looked up once (the table of maps is a lock worldgen takes too: not held at low priority)
    let mut map: Option<(i64, Arc<glue::map::World>)> = None;
    let mut world = |seed: i64| -> Arc<glue::map::World> {
        if let Some((s, w)) = &map
            && *s == seed
        {
            return w.clone();
        }
        priority(NORMAL);
        let w = glue::map::world(seed);
        priority(LOW);
        map = Some((seed, w.clone()));
        w
    };
    while let Ok(first) = asks.recv() {
        // everything waiting: only the newest place matters, and each caller's newest grid
        let mut place = None;
        let mut grids: Vec<(i64, u32, Grid)> = Vec::new();
        for ask in std::iter::once(first).chain(asks.try_iter()) {
            match ask {
                Ask::Senses(seed, at) => place = Some((seed, at)),
                Ask::Cells(seed, key, grid) => {
                    grids.retain(|g| g.1 != key);
                    grids.push((seed, key, grid));
                }
            }
        }
        if let Some((seed, [x, z])) = place {
            let started = Instant::now();
            let missed = glue::map::misses();
            let s = glue::map::senses::senses_if_built(&world(seed), x, z)
                .filter(|_| glue::map::misses() == missed);
            slow("the senses", x, z, started);
            let answer = match s {
                Some(s) => Found::Senses(seed, Arc::new(s)),
                None => Found::NotYet(seed),
            };
            found.send(answer).ok()?;
        }
        for (seed, key, grid) in grids {
            let started = Instant::now();
            let (cells, all) = read_grid(&world(seed), &grid);
            slow(if key == 1 { "a climate grid" } else { "a grid" }, grid.corner[0], grid.corner[1], started);
            found.send(Found::Cells(seed, key, Arc::new(cells), all)).ok()?;
        }
        if glue::map::misses() > 0 {
            return Some((asks, found));
        }
    }
    None
}

/// The reader's priorities: the lowest short of idle's, so the game's threads (its world generation's above all)
/// always come first; and the normal one, while it takes a lock the game's threads take too.
const LOW: i32 = -2;
const NORMAL: i32 = 0;

#[cfg(windows)]
fn priority(level: i32) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut core::ffi::c_void;
        fn SetThreadPriority(thread: *mut core::ffi::c_void, priority: i32) -> i32;
    }
    // SAFETY: the pseudo-handle of the calling thread, always valid; the call only changes how it is scheduled.
    if unsafe { SetThreadPriority(GetCurrentThread(), level) } == 0 {
        log::warn!(target: LOG, "[mod ranges] the senses' reader's priority unchanged");
    }
}

#[cfg(not(windows))]
fn priority(_level: i32) {}

fn with<T>(f: impl FnOnce(&mut Service, i64) -> T) -> Option<T> {
    let seed = seed()?;
    let mut guard = SERVICE.lock().unwrap_or_else(|e| e.into_inner());
    let s = guard.get_or_insert_with(Service::default);
    if s.seed != Some(seed) {
        // another world: start again (the old worker ends when its channel closes)
        *s = Service { seed: Some(seed), ..Service::default() };
    }
    if s.ask.is_none() {
        let (ask, asks) = channel();
        let (tell, found) = channel();
        if let Err(e) = std::thread::Builder::new().name("ranges reader".into()).spawn(move || worker(asks, tell)) {
            log::warn!(target: LOG, "[mod ranges] no thread for the senses: {e}");
            return None;
        }
        s.ask = Some(ask);
        s.found = Some(found);
    }
    let found: Vec<Found> = s.found.as_ref().map(|r| r.try_iter().collect()).unwrap_or_default();
    for f in found {
        match f {
            Found::Senses(fs, v) if fs == seed => {
                s.senses = Some(v);
                s.again = None;
            }
            Found::NotYet(fs) if fs == seed => s.again = Some(Instant::now() + AGAIN),
            Found::Cells(fs, key, v, all) if fs == seed => {
                if let Some(e) = s.grids.get_mut(&key)
                    && e.0 == v.grid
                {
                    e.1 = false;
                    e.2 = Some(v);
                    e.3 = (!all).then(|| Instant::now() + AGAIN);
                }
            }
            _ => {}
        }
    }
    Some(f(s, seed))
}

/// For a mod's work on the server thread: `read` at column x z of the world of `seed` only where Ranges' map round it
/// is built, reading only (a Continents world), so that no map tile is ever built on the server thread nor waited
/// for; true if it ran and read the map's own. Any other world: run as it is. (Big Skies' climate answer.)
pub fn read_built(seed: i64, x: i32, z: i32, read: &mut dyn FnMut()) -> bool {
    glue::read_built(seed, x, z, read)
}

/// What the map says round block x z (asked for afresh once the place has moved 10 blocks, or a few seconds on while
/// the tiles round it aren't built): the newest answer, which may be for a place a little way back; None before the
/// first, and off a Continents world.
pub fn senses(x: f64, z: f64) -> Option<Arc<Senses>> {
    with(|s, seed| {
        let at = [x.floor() as i32, z.floor() as i32];
        let moved = s.asked.is_none_or(|a| (a[0] - at[0]).abs().max((a[1] - at[1]).abs()) >= MOVE);
        let again = s.again.is_some_and(|t| Instant::now() >= t);
        if (moved || again) && let Some(ask) = &s.ask {
            let _ = ask.send(Ask::Senses(seed, at));
            s.asked = Some(at);
            s.again = None;
        }
        s.senses.clone()
    })
    .flatten()
}

/// `grid` summed up cell by cell, for the caller `key` (each caller its own key): asked for when it changes (and a
/// few seconds on while some of its cells lie on tiles not built), and the newest read handed back, which may be of
/// the grid asked for before this one (its `grid` says).
pub fn cells(key: u32, grid: Grid) -> Option<Arc<Cells>> {
    with(|s, seed| {
        let entry = s.grids.entry(key).or_insert((grid, false, None, None));
        let have = entry.2.as_ref().is_some_and(|c| c.grid == grid);
        let again = entry.3.is_some_and(|t| Instant::now() >= t);
        if entry.0 != grid || !entry.1 && (!have || again) {
            entry.0 = grid;
            entry.1 = true;
            entry.3 = None;
            if let Some(ask) = &s.ask {
                let _ = ask.send(Ask::Cells(seed, key, grid));
            }
        }
        entry.2.clone()
    })
    .flatten()
}
