//! The face Ranges shows the other mods of the pack (docs/modpack-synergy.md): what the Continents map says round a
//! place, for Big Skies' weather and Horizon Wilds' ambience. A mod that wants it names `ranges` in its bundle's
//! `[dependencies]` (optional, so it builds without Ranges) and calls these under `#[cfg(feature = "ranges")]`.
//!
//! Nothing here blocks: the map is read on a thread of its own (a tile of it can take seconds to build the first
//! time), and each call hands back the newest answer there is, asking for a newer one when the place has moved.
//! Everything is the window's: the Continents world it plays (its server sends the seed, glue.rs `client_seed`).
use horizon_client::game::ranges_glue as glue;
use horizon_client::mod_api::{ClientLevelUnloadEvent, FrameEvent, Hooks, TickEvent};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

pub use glue::map::senses::{Cell, Eruption, Fall, Hot, Senses, Stream, Vent};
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

/// Ranges' trait half: the game's hooks are its mixins'; this only watches the window's loop for a stall (watch.rs).
pub fn hooks() -> Box<dyn Hooks> {
    log::info!("[mod ranges] the pack's face is on: the map's senses for Big Skies and Horizon Wilds, and a watch on the loop");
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

/// A grid read: what was asked and its cells (rows, north to south).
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
    Cells(i64, u32, Arc<Cells>),
}

#[derive(Default)]
struct Service {
    seed: Option<i64>,
    ask: Option<Sender<Ask>>,
    found: Option<Receiver<Found>>,
    /// The place last asked for, and the newest answer.
    asked: Option<[i32; 2]>,
    senses: Option<Arc<Senses>>,
    /// Each caller's grid: the one asked for (and whether it is on its way), and the newest read of it.
    grids: HashMap<u32, (Grid, bool, Option<Arc<Cells>>)>,
}

static SERVICE: Mutex<Option<Service>> = Mutex::new(None);

/// How far the place moves before it is read again (blocks).
const MOVE: i32 = 10;

fn read_grid(seed: i64, g: &Grid) -> Cells {
    let world = glue::map::world(seed);
    let mut cells = Vec::with_capacity(g.n * g.n);
    for j in 0..g.n {
        for i in 0..g.n {
            let (x, z) = (g.corner[0] + i as i32 * g.size, g.corner[1] + j as i32 * g.size);
            let mid = [f64::from(x) + f64::from(g.size) / 2.0, f64::from(z) + f64::from(g.size) / 2.0];
            let within = (mid[0] - g.centre[0]).hypot(mid[1] - g.centre[1]) <= g.reach;
            cells.push(within.then(|| glue::map::senses::cell(&world, x, z, g.size, g.lattice)));
        }
    }
    Cells { grid: *g, cells }
}

/// A read that took a while (a tile of the map built for it, the first time) goes in the log, with where.
fn slow(what: &str, x: i32, z: i32, started: std::time::Instant) {
    let s = started.elapsed().as_secs_f32();
    if s >= 1.0 {
        log::info!("[mod ranges] {what} round {x} {z} read in {s:.1} s (off the game's threads)");
    }
}

fn worker(asks: Receiver<Ask>, found: Sender<Found>) {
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
            let started = std::time::Instant::now();
            let s = glue::map::senses::senses(&glue::map::world(seed), x, z);
            slow("the senses", x, z, started);
            if found.send(Found::Senses(seed, Arc::new(s))).is_err() {
                return;
            }
        }
        for (seed, key, grid) in grids {
            let started = std::time::Instant::now();
            let cells = read_grid(seed, &grid);
            slow(if key == 1 { "a climate grid" } else { "a grid" }, grid.corner[0], grid.corner[1], started);
            if found.send(Found::Cells(seed, key, Arc::new(cells))).is_err() {
                return;
            }
        }
    }
}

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
        if let Err(e) = std::thread::Builder::new().name("ranges senses".into()).spawn(move || worker(asks, tell)) {
            log::warn!("[mod ranges] no thread for the senses: {e}");
            return None;
        }
        s.ask = Some(ask);
        s.found = Some(found);
    }
    let found: Vec<Found> = s.found.as_ref().map(|r| r.try_iter().collect()).unwrap_or_default();
    for f in found {
        match f {
            Found::Senses(fs, v) if fs == seed => s.senses = Some(v),
            Found::Cells(fs, key, v) if fs == seed => {
                if let Some(e) = s.grids.get_mut(&key)
                    && e.0 == v.grid
                {
                    e.1 = false;
                    e.2 = Some(v);
                }
            }
            _ => {}
        }
    }
    Some(f(s, seed))
}

/// What the map says round block x z (asked for afresh once the place has moved 10 blocks): the newest answer, which
/// may be for a place a little way back; None before the first, and off a Continents world.
pub fn senses(x: f64, z: f64) -> Option<Arc<Senses>> {
    with(|s, seed| {
        let at = [x.floor() as i32, z.floor() as i32];
        let moved = s.asked.is_none_or(|a| (a[0] - at[0]).abs().max((a[1] - at[1]).abs()) >= MOVE);
        if moved && let Some(ask) = &s.ask {
            let _ = ask.send(Ask::Senses(seed, at));
            s.asked = Some(at);
        }
        s.senses.clone()
    })
    .flatten()
}

/// `grid` summed up cell by cell, for the caller `key` (each caller its own key): asked for when it changes, and the
/// newest read handed back, which may be of the grid asked for before this one (its `grid` says).
pub fn cells(key: u32, grid: Grid) -> Option<Arc<Cells>> {
    with(|s, seed| {
        let entry = s.grids.entry(key).or_insert((grid, false, None));
        let have = entry.2.as_ref().is_some_and(|c| c.grid == grid);
        if entry.0 != grid || !have && !entry.1 {
            entry.0 = grid;
            entry.1 = true;
            if let Some(ask) = &s.ask {
                let _ = ask.send(Ask::Cells(seed, key, grid));
            }
        }
        entry.2.clone()
    })
    .flatten()
}
