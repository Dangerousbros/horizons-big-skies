//! Continents: an archipelago of mountainous islands in a sea, made rivers first, for Ranges' `ranges:continents`
//! density function. The map is laid out in tiles 16 km square (tile.rs), each the same wherever generation starts,
//! made on first use and shared by every thread. At each column it gives the ground's height and vanilla's five
//! climate values, and its streams' water, to the block.
//!
//! The ground is built from the streams outward. The map's height (eroded on 32-block cells) is read smoothly, and
//! every channel near cuts it down to a cone: the channel's water level plus a rise with distance from it (a narrow
//! floor a block over the water, then the valley's side, steep low down and easing up it). Each channel's level never
//! stands above the ground about its line (tile.rs), so the cones only ever lower the land: no bank is ever built.
//! The shore is made ragged at a finer scale than the map holds (away from the streams); fine detail (hummocks and
//! knolls) and, in the high country, ledges are laid on last, never deeper than part of the way down to the channel
//! below; and dry ground within a block and a half of a stream never stands below its water.
//!
//! What a column gives for the surface and biomes (`Column`): the ground's height (so its elevation band), vanilla's
//! five climate values, the distance to the nearest water (`to_water`, a stream's edge or the sea), the map's slope
//! and aspect, and at a stream its water level, bottom, current and bed.

pub mod arch;
pub mod carve;
pub mod climate;
pub mod ecology;
pub mod ops;
pub mod surface;
pub mod tile;
pub mod trees;
pub mod plants;
pub mod landform;
pub mod species;
pub mod geothermal;
pub mod boulders;
pub mod detail;
pub mod glaciers;
pub mod scree;
pub mod summits;
pub mod forest;
pub mod rivers;
pub mod isles;
pub mod shores;
pub mod senses;
pub mod peaks;
pub mod caves;

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};
use tile::{N, SIZE, Tile};

// ---- reading only what is built (the pack's reader, senses.rs) ---------------------------------------------------
//
// The other mods of the pack read the map on a thread of their own (Ranges' [api]). That thread must never compete
// with the game's worldgen: it builds no tile and waits for none, and only reads the tiles worldgen has built. On a
// thread marked `read_only`, `World::tile` hands back a tile only if it is built (an empty cell otherwise, which every
// caller already takes as "no map here") and counts each miss, so the reader can tell a read that met an unbuilt
// tile and throw it away. Such a thread takes no lock of the map's at all: it finds the built tiles in a list each is
// put in once built (`World::built`), read without a lock. (A low-priority thread holding a lock that worldgen's
// threads take for every column would stall them all whenever it is put aside: so it never holds one.)

thread_local! {
    static READ_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static MISSES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The built tiles this reading thread has found (seed, tile): looked up in the list once each.
    static SEEN: std::cell::RefCell<HashMap<(u64, i32, i32), Arc<OnceLock<Tile>>>> = std::cell::RefCell::new(HashMap::new());
}

/// From now on this thread reads only tiles already built (see above). Worldgen's threads never call it.
pub fn read_only() {
    READ_ONLY.set(true);
}

/// `read` on this thread reading only (as `read_only`), the thread put back as it was after; and whether it met no
/// unbuilt tile. For a thread that also does other work, such as the server's (Big Skies' climate answer: never a
/// tile built on the server thread).
pub fn read_only_in(read: impl FnOnce()) -> bool {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            READ_ONLY.set(self.0);
        }
    }
    let _back = Back(READ_ONLY.replace(true));
    let missed = misses();
    read();
    misses() == missed
}

/// How far round a column every tile must be built before `World::read_if_built` reads there: past the map's warp
/// and the sites a column looks at (arches, cirques, vents), so that a read there never meets an unbuilt tile, and
/// nothing a thread keeps in its caches comes from one.
pub const READ_MARGIN: f64 = 1024.0;

fn reading_only() -> bool {
    READ_ONLY.get()
}

/// Logs `what` to stderr the first time each message is seen in this process: for the rare fallbacks that skip a
/// piece of the map rather than panic (a seed the tests never met), so they are seen without flooding the log.
pub fn warn_once(what: &str) {
    static SEEN: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    let mut seen = SEEN.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if seen.insert(what.to_string()) {
        eprintln!("[ranges] {what}");
    }
}

/// How many times this thread, reading only, met a tile not built (or one being built).
pub fn misses() -> u64 {
    MISSES.get()
}

/// Where tiles join the map is open sea: these values over the last EDGE blocks of each tile, easing in over BLEND.
const EDGE: f64 = 300.0;
const BLEND: f64 = 500.0;
/// The open sea's floor where tiles join, blocks below sea level.
const EDGE_DEPTH: f64 = 26.0;
/// The domain warp that hides the map's cells: blocks, and its features' size.
const WARP: f64 = 28.0;
const WARP_PERIOD: f64 = 600.0;
/// Fine detail over the map: hummocks (their size, blocks) and knolls, and how far each moves the ground at most,
/// low and high.
const HUMMOCK_PERIOD: f64 = 14.0;
const HUMMOCK: (f64, f64) = (3.5, 5.5);
const KNOLL_PERIOD: f64 = 60.0;
const KNOLL: (f64, f64) = (4.0, 22.0);
/// How deep a knoll's hollow is, as a share of its rise's height.
const KNOLL_HOLLOW: f64 = 0.35;

/// The kinds of shore (after playtest 5), by a noise over SHORE_KIND.0 blocks: low bare rock, sand beaches, shingle and
/// boulders, with the noise's bounds between them by the sea's warmth (the coasts pass: SHORE_KIND.1 in the cold,
/// SHORE_KIND.2 in the warm, between over SHORE_WARM's temperatures): mostly sand in warm and temperate country, mostly
/// shingle, rock and boulders in the cold; and sand in the coves of a cliffed coast.
/// (After playtest 37: over 380 blocks, from 700: coves of sand between rocky points along a temperate coast.)
const SHORE_KIND: (f64, [f64; 3], [f64; 3]) = (380.0, [-0.3, -0.12, 0.25], [-0.6, 0.4, 0.55]);
const SHORE_WARM: (f64, f64) = (-0.35, 0.2);
/// A boulder shore's bumps: how high (blocks) and how big.
const BOULDERS: (f64, f64) = (2.5, 5.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shore {
    Sand,
    Shingle,
    Boulders,
    Rocky,
    Cove,
}

/// The kind of shore at a map point, its sea-level temperature given (`Column::temperature`).
pub fn shore_kind(seed: u64, px: f64, pz: f64, temperature: f32) -> Shore {
    if ops::fbm(seed ^ 0xC058, px, pz, 2000.0, 2) > CLIFFED.1 + 0.25 {
        return Shore::Cove;
    }
    let k = ops::fbm(seed ^ 0x5402, px, pz, SHORE_KIND.0, 2);
    let w = smooth(SHORE_WARM.0, SHORE_WARM.1, f64::from(temperature));
    let [a, b, c] = [0, 1, 2].map(|i| SHORE_KIND.1[i] + (SHORE_KIND.2[i] - SHORE_KIND.1[i]) * w);
    if k < a {
        Shore::Rocky
    } else if k < b {
        Shore::Sand
    } else if k < c {
        Shore::Shingle
    } else {
        Shore::Boulders
    }
}
/// The land's character: the detail (hummocks and knolls) times ROUGH.0 in the smoothest country to ROUGH.1 in the
/// roughest, over regions about ROUGH.2 blocks across.
const ROUGH: (f64, f64, f64) = (0.3, 1.5, 1100.0);
/// At most this share of the way down to the channel below may the detail dip.
const DETAIL_DOWN: f64 = 0.4;
/// Plains and tablelands (the relief pass after playtest 5): over regions of about PLAINS.0 blocks, where a field rises
/// from PLAINS.3.0 to PLAINS.3.1, the land's own relief is eased down by up to PLAINS.1 of itself toward a level a
/// little over the valley floors (PLAINS.6 of the way up to the country's broad rise: tile.rs `eased`), and the fine
/// detail (hummocks, knolls, the landforms' fine roughness, the shore's raggedness inland) damped by up to PLAINS.2:
/// broad plains on the lowland and level tablelands on the middle ground, with rolling and rugged country between and
/// gradual edges. None on the high ground (fading out over broad heights PLAINS.4 over the sea) nor by the coast
/// (PLAINS.5 blocks from it), so the mountain cores, the sea cliffs and the shores stay as they were. The streams'
/// levels come from the map, untouched, and a plain's ground is held up to them (PLAINS_FAN, PLAIN_FLOOR), so no
/// stream is left standing over its banks.
pub(crate) const PLAINS: (f64, f64, f64, (f64, f64), (f64, f64), (f64, f64), f64) =
    (1100.0, 1.0, 0.9, (-0.4, -0.1), (40.0, 90.0), (50.0, 150.0), 0.2);
/// The most a plain lowers the ground (blocks, at full weight): a hill standing higher over the plain keeps its top and
/// detail, lowered by this, and the country's relief stays near the foundation's (relief within 256, median 70+).
pub(crate) const PLAINS_DROP: f64 = 20.0;
/// How gently a plain rises to a stream coming down onto it: the eased ground never more than this a block under the
/// stream's own ground out from it (tile.rs `eased`, at the map's cells).
pub(crate) const PLAINS_FAN: f64 = 0.3;
/// And beside a channel, at full resolution: the ground no lower than its water less half a block, less PLAIN_FLOOR.1
/// a block out from its edge, less PLAIN_FLOOR.2 a block more for each block past PLAIN_FLOOR.0 (falling away
/// steadily, so it hands over to the fan with no step).
const PLAIN_FLOOR: (f64, f64, f64) = (16.0, 0.03, 0.02);
/// The shore's raggedness: how far it moves the ground up or down (blocks), at what period, and within what height of
/// the sea.
const COAST: (f64, f64, f64) = (11.0, 110.0, 26.0);
/// Sea cliffs' height (blocks over the sea, least and most).
const CLIFF: (f64, f64) = (8.0, 26.0);
/// How far the land rises over the sea (blocks, in the land without the cliff) across which a cliff stands up to its
/// full height, and how deep the sea is made at its foot.
const CLIFF_EDGE: f64 = 0.3;
const CLIFF_FOOT: f64 = 3.5;
/// How far in from the waterline (blocks) the sea cliff stands at its height, and where it has come down to the land.
const CLIFF_DEPTH: (f64, f64) = (14.0, 40.0);
/// A cliff stands no higher over the sea than the land half this far inland or this far (blocks), and this much.
const CLIFF_BACK: (f64, f64) = (48.0, 1.5);
/// The coast's cliffed stretches: the 2000-block noise over which the cliffs come in, and over which they stand in full.
const CLIFFED: (f64, f64) = (-0.3, 0.0);
/// Sea cliffs by relief (the coasts pass: they had stood on any coast in a cliffed stretch, the flattest lowland too,
/// as a sheer step of CLIFF_BACK.1 over a sea deepened at its foot, so the shore was bare rock nine places in ten): the
/// land's height over the sea CLIFF_RELIEF.2 and twice that inland, the higher; no cliff under CLIFF_RELIEF.0, in full
/// over CLIFF_RELIEF.1. The shore's raggedness counts CLIFF_RELIEF.3 a block of its noise toward it, so on a middling
/// coast the headlands stand cliffed and the bays between are beaches.
const CLIFF_RELIEF: (f64, f64, f64, f64) = (10.0, 30.0, 48.0, 18.0);
/// Beaches (the coasts pass): off the cliffs, the ground within about BEACH.0 of the sea's level eased flatter (the
/// slope at the waterline BEACH.1 of the land's), so the shore shelves gently into shallows and a beach lies along it;
/// under the water within about BEACH.2 only (a shelf a few blocks out, then the sea's own depth: eased as far as the
/// land, the whole coastal sea had stood a block or two deep, every low swell of the coast a bar of sand in it); and
/// the shore's raggedness lifts no sea floor out of the water where the map is BEACH.3 under the sea.
const BEACH: (f64, f64, f64, f64) = (6.0, 0.3, 2.5, 3.0);
/// How far in from the sea (the map's distance, blocks) the beach's easing reaches in full, and where it has faded out:
/// a low plain behind the shore keeps its own ground (the easing had flattened 50 blocks of it to the sea's level,
/// with ponds in its hollows).
const BEACH_IN: (f64, f64) = (10.0, 26.0);
/// The deep open sea a mushroom island stands in: the map's height under this at its middle and this far (blocks)
/// about it, and the sea-level temperatures it takes (temperate to warm).
const DEEP_SEA: (f64, f64, f64, f64) = (-14.0, 500.0, -0.2, 0.75);
/// Dunes behind a sand beach: their height at most (blocks), their size (blocks), and the band (the map's distance
/// from the sea) they stand in, rising from the first and gone past the last.
/// (After playtest 37: from 3 high, too low to see.)
const DUNES: (f64, f64, [f64; 4]) = (5.5, 12.0, [5.0, 12.0, 24.0, 38.0]);
/// Ground over the first eases toward the second (y), never reaching it.
/// Mouths: the coast's raggedness and sea cliffs fade in only past this far (blocks) from a channel at sea level, so
/// every stream reaching the sea stays open to it.
const MOUTH_CLEAR: (f64, f64) = (4.0, 24.0);
/// Bars: in a channel at least BAR.0 half wide, within BAR.1 of its edge, where the noise passes BAR.2.
const BAR: (f32, f64, f64) = (3.0, 2.5, 0.35);
/// How far a bench raises the ground over the map, as a share of its height over the channel below.
const STRATA_UP: f64 = 0.25;
/// How far past a channel's edge (blocks) its own valley side holds the rock's walls and the detail back from it
/// fully, how far at all, and how fast (blocks of height per block) the hold fades between.
const BANK_HOLD: (f64, f64, f64) = (4.0, 14.0, 0.7);
const CAP: (f64, f64) = (232.0, 314.0);
/// A perched stream's banks (its water over the land beside it, as at a fall's lip): held up to its water's level
/// over its edge, then tapering down this many blocks out at this many blocks of height per block, so no one-column
/// levee stands beside it (stage 5).
const HOLD: (f64, f64) = (6.0, 0.8);
const HOLD_FLAT: f64 = 2.5;
/// How far the strata's benches may cut the ground down toward the channel below, as a share of the way.
const STRATA_DOWN: f64 = 0.95;
/// The high country's lift: this share of the map's height over this many blocks over the sea.
const UPLIFT: (f64, f64) = (0.3, 20.0);
/// A valley's side up to the land, where its cone is still under it near REACH: its rise over the span (blocks a
/// block on average, the steepest half again as steep), and the span's least and most (blocks), ending where the cone's
/// fade begins. The land stands over the cone there in deep valleys of the high country.
const SIDE: (f64, f64, f64) = (1.6, 4.0, 36.0);
/// Tidal inlets: how far past a mouth's last piece its channel is cut on, how far out past its half width, and the
/// floor it is cut to. Coves: the shore noise under which the cliffs are gone, and over which they stand in full.
const INLET: (f64, f64, f64) = (48.0, 1.5, 61.0);
/// An inlet's banks: rising this many blocks a block out from its edge; and the ground it cuts through, in full under
/// the first height (y), not at all over the second.
const INLET_BANK: f64 = 1.0;
const INLET_LOW: (f64, f64) = (64.5, 68.0);
const COVE: (f64, f64) = (-0.3, 0.05);
/// Slot gorges: the least and most height of their sheer sides (blocks), the period of the noise choosing the
/// stretches, and the noise over which a stretch is a slot.
const GORGE: (f64, f64, f64, f64) = (6.0, 16.0, 420.0, 0.15);
/// The soft minimum's width where a channel's valley side meets the map's slope, blocks.
const SOFT: f64 = 6.0;
/// A stream's current at its banks, as a share less than at its middle.
const CURRENT_EDGE: f32 = 0.6;
/// No water, as a level.
pub const DRY: f32 = -10000.0;
/// What the bed of a stream is made of (the surface rule's `cover` values).
pub const GRAVEL: u8 = 3;
pub const SAND: u8 = 4;
pub const CLAY: u8 = 5;
pub const MUD: u8 = 6;
/// Bare rock (the surface rule lays the strata's rock).
pub const STONE: u8 = 7;
pub const DIRT: u8 = 8;
pub const COARSE_DIRT: u8 = 9;

/// What one column of the world is, from the map.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    /// The ground's height (an absolute y: the blocks under it are ground), with fine detail.
    pub ground: f32,
    /// Whether it is a tropical island's land (isles.rs): never arid; `to_sea` is its distance in from its waterline.
    pub isle: bool,
    /// Whether that island is a mushroom island (mushroom fields).
    pub mushroom: bool,
    pub temperature: f32,
    pub humidity: f32,
    pub continentalness: f32,
    pub erosion: f32,
    pub weirdness: f32,
    /// Water fills the blocks under this height (y < water), down to `bottom` (DRY where none).
    pub water: f32,
    pub bottom: f32,
    /// The water's channel is cut into the ground block by block as its chunk is generated (from `bottom` to
    /// `water`, whatever is there), since the engine's 4-block density lattice can't hold a stream a block or two
    /// wide.
    pub cut: bool,
    /// The stream's current at the surface, blocks a second east (x) and south (z): downstream along its channel,
    /// slower toward its banks; nothing out of the water.
    pub current: [f32; 2],
    /// What the stream's bed is made of: GRAVEL, SAND, CLAY, MUD, STONE, DIRT or COARSE_DIRT (0 for no bed).
    pub bed: u8,
    /// The channel (the link's index in its tile) whose water this is, or u32::MAX.
    pub channel: u32,
    /// For the surface and biomes: about how far the nearest water is (a stream's edge or the sea), blocks; and the
    /// map's slope (rise over run, over a few blocks) and the way it faces (radians from east toward south: the
    /// direction the ground falls).
    pub to_water: f32,
    pub slope: f32,
    pub aspect: f32,
    /// How far the sea is (blocks; 0 at sea), and the ground's *tier*: its height over the sea snapped to the strata
    /// bed it lies in (constant over a bench, stepping halfway up a wall; the height itself where the land isn't
    /// layered), for biomes chosen by height (continents::ecology).
    pub to_sea: f32,
    pub tier: f32,
    /// How far the ground was raised to stand level with the water beside it (the lip clamp): 0 where the land
    /// itself holds the stream; the preview's bank tests read the ground under it.
    pub raised: f32,
    /// The arid country's temperature and humidity (climate.rs DRY): the map's, with only a slow noise.
    pub dry: [f32; 2],
    /// An undercut in the ground (carve.rs): air from the first height to the second under the column's own ground
    /// (an alcove or shallow cave under a wall's cap, a sea cave under a cliff); none where the first isn't below
    /// the second.
    pub hollow: [f32; 2],
    /// How much of a glacial trough's floor this is (0 to 1, tile::glacial_troughs), for the glaciers (glaciers.rs).
    pub trough: f32,
    /// A peak raised here (peaks.rs): 0 none, 1 a horn's or pyramid's, 2 a volcano's; and where in a volcano it lies.
    pub peak: u8,
    pub volcano: peaks::At,
}

impl Default for Column {
    fn default() -> Self {
        Column {
            ground: 0.0,
            isle: false,
            mushroom: false,
            temperature: 0.0,
            humidity: 0.0,
            continentalness: 0.0,
            erosion: 0.0,
            weirdness: 0.0,
            water: DRY,
            bottom: DRY,
            cut: false,
            current: [0.0; 2],
            bed: 0,
            channel: u32::MAX,
            raised: 0.0,
            to_water: 0.0,
            slope: 0.0,
            aspect: 0.0,
            to_sea: 0.0,
            tier: 0.0,
            hollow: [0.0; 2],
            dry: [0.0, 1.0],
            trough: 0.0,
            peak: 0,
            volcano: peaks::At { t: 1.0, crater: false, lava: None },
        }
    }
}

pub struct World {
    seed: u64,
    tiles: Mutex<HashMap<(i32, i32), Arc<OnceLock<Tile>>>>,
    home: OnceLock<[f64; 2]>,
    /// The tiles built, each put in the first free slot once built (and never taken out: the world is kept while the
    /// program runs), for the threads reading only to find without a lock: reading a slot (`OnceLock::get`) never
    /// waits. Only worldgen's threads fill them.
    built: Box<[OnceLock<Built>]>,
}

/// A built tile in `World::built`: where, and the tile.
type Built = ((i32, i32), Arc<OnceLock<Tile>>);

/// How many built tiles the reading threads can find (each 16 km a side: 1024 of them are 512 km square).
const BUILT_SLOTS: usize = 1024;

static WORLDS: OnceLock<Mutex<HashMap<i64, Arc<World>>>> = OnceLock::new();

/// The continents of a world seed (one map a seed, kept while the program runs).
pub fn world(seed: i64) -> Arc<World> {
    let mut all = WORLDS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    let new = || {
        let built = (0..BUILT_SLOTS).map(|_| OnceLock::new()).collect();
        Arc::new(World { seed: seed as u64, tiles: Mutex::new(HashMap::new()), home: OnceLock::new(), built })
    };
    all.entry(seed).or_insert_with(new).clone()
}

/// The map of a seed let go (freed once no one holds it): for the tests that go through many seeds. The game never
/// calls it.
pub fn forget(seed: i64) {
    WORLDS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()).remove(&seed);
}

/// The best place to start, as a point of tile 0 0: the land cell nearest the tile's centre that is low (4 to 45
/// blocks up), some way from the sea, temperate and not on a stream. Failing that, the nearest land of any kind.
/// A tile 0 0 with no land at all (the tests have never met one) looks to the eight tiles round it the same way, the
/// best of them nearest tile 0 0's centre, rather than start a player on the open sea; only with no land in any of
/// the nine is it the centre.
fn find_home(world: &World, t: &Tile) -> [f64; 2] {
    let (best, any) = home_cells(t);
    if let Some((_, p)) = best.or(any) {
        return p;
    }
    let mut found: [Option<(i64, [f64; 2])>; 2] = [None, None];
    for tz in -1..=1 {
        for tx in -1..=1 {
            if (tx, tz) == (0, 0) {
                continue;
            }
            let cell = world.tile(tx, tz);
            let Some(near) = cell.get() else { continue };
            let (b, a) = home_cells(near);
            let shift = |(_, [x, z]): (i64, [f64; 2])| {
                let (x, z) = (x + f64::from(tx) * SIZE, z + f64::from(tz) * SIZE);
                ((x * x + z * z) as i64, [x, z])
            };
            for (slot, hit) in found.iter_mut().zip([b.map(shift), a.map(shift)]) {
                if hit.is_some_and(|h| slot.is_none_or(|s| h.0 < s.0)) {
                    *slot = hit;
                }
            }
        }
    }
    match found[0].or(found[1]) {
        Some((_, p)) => {
            warn_once("home: no land in tile 0 0; the world starts on a neighbouring tile's land");
            p
        }
        None => {
            warn_once("home: no land in tile 0 0 or the tiles round it; the world starts on the open sea");
            [0.0, 0.0]
        }
    }
}

/// The best and the nearest land cells of a tile, as (squared distance in cells, point from the tile's centre).
fn home_cells(t: &Tile) -> (Option<(i64, [f64; 2])>, Option<(i64, [f64; 2])>) {
    let n = N as i64;
    let mut best = (i64::MAX, n / 2, n / 2);
    let mut any = (i64::MAX, n / 2, n / 2);
    for i in 0..n {
        for j in 0..n {
            let c = (i * n + j) as usize;
            let d2 = (i - n / 2).pow(2) + (j - n / 2).pow(2);
            if t.height[c] <= 1.0 {
                continue;
            }
            if d2 < any.0 {
                any = (d2, i, j);
            }
            let ok = (4.0..45.0).contains(&t.height[c])
                && t.to_sea[c] >= 120.0
                && t.link_of[c] == u32::MAX
                && (-0.45..0.5).contains(&t.temperature[c]);
            if ok && d2 < best.0 {
                best = (d2, i, j);
            }
        }
    }
    let point = |(d2, i, j): (i64, i64, i64)| {
        (d2 < i64::MAX).then(|| (d2, [(j - n / 2) as f64 * tile::CELL, (i - n / 2) as f64 * tile::CELL]))
    };
    (point(best), point(any))
}

pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A soft minimum of a and b, blending over k (never above the lesser; at most k / 4 below it).
fn soft_min(a: f64, b: f64, k: f64) -> f64 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k / 4.0
}

/// How dry a climate is (0 .. 1): warm deserts most, cool dry country much less.
fn arid(temperature: f64, humidity: f64) -> f64 {
    smooth(-0.15, -0.55, humidity) * (0.35 + 0.65 * smooth(0.0, 0.45, temperature))
}

/// What a stream's bed is made of, from a noise (-1..1) and the reach: mostly the soil it cuts through, sand and
/// gravel where it runs gently, rock where it runs steep, mud and clay in the low wet country.
fn stream_bed(noise: f64, steep: bool, low: bool, temperature: f64, humidity: f64) -> u8 {
    let u = (0.5 + 0.5 * noise * 1.6).clamp(0.0, 1.0);
    if steep {
        return if u < 0.45 { STONE } else if u < 0.7 { GRAVEL } else { COARSE_DIRT };
    }
    if arid(temperature, humidity) > 0.5 {
        return if u < 0.7 { SAND } else { GRAVEL };
    }
    match u {
        u if u < 0.42 => DIRT,
        u if u < 0.55 => SAND,
        u if u < 0.64 => COARSE_DIRT,
        u if u < 0.71 => {
            if low {
                MUD
            } else {
                DIRT
            }
        }
        u if u < 0.77 => CLAY,
        u if u < 0.83 => GRAVEL,
        _ => STONE,
    }
}

impl World {
    /// The tile at (tx, tz), made the first time any thread asks (the others wait for it). On a thread reading only
    /// (`read_only`), the tile if it is built, else an empty cell (and a miss counted): nothing built, nothing waited
    /// for.
    pub fn tile(&self, tx: i32, tz: i32) -> Arc<OnceLock<Tile>> {
        if reading_only() {
            let cell = self.built_tile(tx, tz);
            if cell.is_none() {
                MISSES.set(MISSES.get() + 1);
            }
            return cell.unwrap_or_default();
        }
        let cell = self.tiles.lock().unwrap_or_else(|e| e.into_inner()).entry((tx, tz)).or_default().clone();
        let mut made = false;
        cell.get_or_init(|| {
            made = true;
            tile::generate(self.seed, tx, tz)
        });
        if made {
            self.publish(tx, tz, &cell);
        }
        cell
    }

    /// A tile just built, put in the list the reading threads look in.
    fn publish(&self, tx: i32, tz: i32, cell: &Arc<OnceLock<Tile>>) {
        let mut new = ((tx, tz), cell.clone());
        for slot in &self.built {
            match slot.set(new) {
                Ok(()) => return,
                // (taken: on to the next)
                Err(back) => new = back,
            }
        }
        // (every slot taken: the reading threads won't find this one, and read nothing on it)
    }

    /// The tile at (tx, tz) if it is built; None if not, or being built. No lock taken, nothing waited for.
    fn built_tile(&self, tx: i32, tz: i32) -> Option<Arc<OnceLock<Tile>>> {
        let key = (self.seed, tx, tz);
        if let Some(c) = SEEN.with_borrow(|seen| seen.get(&key).cloned()) {
            return Some(c);
        }
        for slot in &self.built {
            // (slots fill in order: the first empty one ends the list; one being filled this moment reads as empty,
            // and the tile is found next time)
            let (at, cell) = slot.get()?;
            if *at == (tx, tz) {
                if reading_only() {
                    SEEN.with_borrow_mut(|seen| seen.insert(key, cell.clone()));
                }
                return Some(cell.clone());
            }
        }
        None
    }

    /// Whether every tile under the world square of `reach` blocks round column x z is built (the map's warp moves a
    /// point under 200 blocks: a margin of 400 is kept). False until the first tile, which places the world, is.
    pub fn built_round(&self, x: i32, z: i32, reach: f64) -> bool {
        // (worldgen places the world as soon as the first tile is built: never this thread, which mustn't hold its
        // OnceLock either)
        let Some(&[hx, hz]) = self.home.get() else { return false };
        let (px, pz) = (f64::from(x) + hx, f64::from(z) + hz);
        let r = reach + 400.0;
        let (t0x, t0z, _, _) = Self::locate(px - r, pz - r);
        let (t1x, t1z, _, _) = Self::locate(px + r, pz + r);
        (t0z..=t1z).all(|tz| (t0x..=t1x).all(|tx| self.built_tile(tx, tz).is_some()))
    }

    /// `read` at column x z only if every tile within READ_MARGIN of it is built, and then reading only
    /// (`read_only_in`): true if it ran and met no unbuilt tile. Builds nothing, waits for nothing, takes no lock: for
    /// the server thread (Big Skies' climate answer).
    pub fn read_if_built(&self, x: i32, z: i32, read: impl FnOnce()) -> bool {
        self.built_round(x, z, READ_MARGIN) && read_only_in(read)
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// How many tiles are built (waits for the tiles' table: not for a reading thread).
    pub fn tiles_built(&self) -> usize {
        self.tiles.lock().unwrap_or_else(|e| e.into_inner()).values().filter(|c| c.get().is_some()).count()
    }

    /// The open sea where tiles join.
    fn edge_column(&self, z: f64) -> Column {
        Column {
            ground: (63.0 - EDGE_DEPTH) as f32,
            temperature: (tile::latitude(z) * (1.0 - 0.35)).clamp(-1.0, 1.0) as f32,
            humidity: 0.0,
            continentalness: -0.8,
            erosion: 0.0,
            weirdness: 0.3,
            to_water: 0.0,
            ..Default::default()
        }
    }

    fn warp(&self, x: f64, z: f64) -> (f64, f64) {
        let s = self.seed;
        (x + WARP * ops::fbm(s ^ 0x57A1, x, z, WARP_PERIOD, 2), z + WARP * ops::fbm(s ^ 0x57A2, x, z, WARP_PERIOD, 2))
    }

    /// Where in the world a point of the map is: the block position the domain warp moves onto it.
    pub fn unwarp(&self, mx: f64, mz: f64) -> (f64, f64) {
        let (mut x, mut z) = (mx, mz);
        for _ in 0..8 {
            let (wx, wz) = self.warp(x, z);
            x = mx - (wx - x);
            z = mz - (wz - z);
        }
        let [hx, hz] = self.home();
        (x - hx, z - hz)
    }

    /// The point of the map at the world's origin (see `find_home`), so vanilla's spawn search, which starts at 0 0,
    /// starts there.
    ///
    /// Never panics. A thread reading only (`read_only`) builds nothing and waits for nothing, so before worldgen
    /// has placed the world it gets the tile's centre (0 0), not kept, and a miss counted, so its read is thrown away
    /// like any other that met an unbuilt tile. Every other thread builds tile 0 0 if it must and gets the home point.
    pub fn home(&self) -> [f64; 2] {
        if let Some(home) = self.home.get() {
            return *home;
        }
        if reading_only() {
            MISSES.set(MISSES.get() + 1);
            return [0.0, 0.0];
        }
        let cell = self.tile(0, 0);
        match cell.get() {
            Some(t) => *self.home.get_or_init(|| find_home(self, t)),
            // (cannot happen: `tile` off a reading thread always builds; kept, not panicked on, and not cached)
            None => {
                warn_once("home: tile 0 0 not built; using its centre for now");
                [0.0, 0.0]
            }
        }
    }

    /// A map direction `v` at the world point `x z` (home added), turned into the world's through the inverse of the
    /// warp's local Jacobian, so a current along a channel's line runs along the channel in the world. Its length
    /// (the speed) is kept.
    fn unwarp_direction(&self, x: f64, z: f64, v: [f32; 2]) -> [f32; 2] {
        let speed = v[0].hypot(v[1]);
        if speed == 0.0 {
            return v;
        }
        const H: f64 = 2.0;
        let (ex, wx) = (self.warp(x + H, z), self.warp(x - H, z));
        let (ez, wz) = (self.warp(x, z + H), self.warp(x, z - H));
        let a = (ex.0 - wx.0) / (2.0 * H);
        let b = (ez.0 - wz.0) / (2.0 * H);
        let c = (ex.1 - wx.1) / (2.0 * H);
        let d = (ez.1 - wz.1) / (2.0 * H);
        let det = a * d - b * c;
        if det.abs() < 1e-6 {
            return v;
        }
        let (vx, vz) = (v[0] as f64, v[1] as f64);
        let (ux, uz) = ((d * vx - b * vz) / det, (a * vz - c * vx) / det);
        let len = ux.hypot(uz).max(1e-9);
        [(ux / len) as f32 * speed, (uz / len) as f32 * speed]
    }

    /// The map point of the world column x z: the world's position from the home point, warped.
    pub fn map_point(&self, x: i32, z: i32) -> (f64, f64) {
        let [hx, hz] = self.home();
        self.warp(x as f64 + hx, z as f64 + hz)
    }

    /// The tile (its index) and the point in it (blocks from its centre) of a map point.
    fn locate(px: f64, pz: f64) -> (i32, i32, f64, f64) {
        let tx = ((px + SIZE / 2.0) / SIZE).floor();
        let tz = ((pz + SIZE / 2.0) / SIZE).floor();
        (tx as i32, tz as i32, px - tx * SIZE, pz - tz * SIZE)
    }

    pub fn column(&self, x: i32, z: i32) -> Column {
        ops::prof::time(0, || self.column_inner(x, z))
    }

    fn column_inner(&self, x: i32, z: i32) -> Column {
        let [hx, hz] = self.home();
        let (x, z) = (x as f64 + hx, z as f64 + hz);
        let (px, pz) = self.warp(x, z);
        self.column_map(x, z, px, pz, true)
    }

    /// How much of a plain a map point is (PLAINS; tile.rs `calm`): 0 to 1.
    pub fn plain_at(&self, px: f64, pz: f64) -> f64 {
        let (tx, tz, lx, lz) = Self::locate(px, pz);
        let cell = self.tile(tx, tz);
        let Some(tile) = cell.get() else { return 0.0 };
        let half = (N / 2) as f64;
        ops::bilinear(&tile.calm, N, lz / tile::CELL + half, lx / tile::CELL + half).clamp(0.0, 1.0)
    }

    /// The column at a map point, without the landforms (`landform`): what they are sited and shaped from.
    /// How far map point px pz lies in the warm open sea that holds islands (0 to 1: isles.rs WARM and OPEN), from the
    /// map's temperature and height alone.
    fn warm_sea_at(&self, px: f64, pz: f64) -> f64 {
        let Some((temperature, hs)) = self.sea_climate(px, pz) else { return 0.0 };
        smooth(isles::WARM.0, isles::WARM.1, temperature) * smooth(isles::OPEN.0, isles::OPEN.1, hs)
    }

    /// Whether map point px pz lies far out on the deep open sea, temperate to warm, where a mushroom island may
    /// stand (isles.rs `mushroom_cell`): the map's height under DEEP_SEA.0 there and DEEP_SEA.1 blocks about it.
    pub(super) fn deep_sea_at(&self, px: f64, pz: f64) -> bool {
        let deep = |x: f64, z: f64| self.sea_climate(x, z).is_some_and(|(t, hs)| hs < DEEP_SEA.0 && (DEEP_SEA.2..DEEP_SEA.3).contains(&t));
        deep(px, pz) && (0..8).all(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 8.0;
            deep(px + DEEP_SEA.1 * a.cos(), pz + DEEP_SEA.1 * a.sin())
        })
    }

    /// The map's sea-level temperature and height at map point px pz (None at the map's edge).
    pub(super) fn sea_climate(&self, px: f64, pz: f64) -> Option<(f64, f64)> {
        let (tx, tz, lx, lz) = Self::locate(px, pz);
        if SIZE / 2.0 - lx.abs().max(lz.abs()) < EDGE {
            return None;
        }
        let cell = self.tile(tx, tz);
        let tile = cell.get()?;
        let half = (N / 2) as f64;
        let (mi, mj) = (lz / tile::CELL + half, lx / tile::CELL + half);
        let [temperature, ..] = climate::mosaic(self.seed, tile, px, pz, mi, mj);
        Some((temperature, ops::bicubic(&tile.height, N, mi, mj)))
    }

    /// The mushroom islands within r blocks (map) of px pz (for the preview's count).
    pub fn mushroom_isles(&self, px: f64, pz: f64, r: f64) -> Vec<(f64, f64)> {
        isles::mushrooms_near(self.seed, px, pz, r, &|x, z| self.deep_sea_at(x, z))
    }

    pub fn base_at_map(&self, px: f64, pz: f64) -> Column {
        self.column_map(px, pz, px, pz, false)
    }

    /// The column at map point px pz (world point x z, home added, for the current's direction), with the landforms
    /// or without.
    fn column_map(&self, x: f64, z: f64, px: f64, pz: f64, forms: bool) -> Column {
        let s = self.seed;
        let (tx, tz, lx, lz) = Self::locate(px, pz);
        let in_from_edge = SIZE / 2.0 - lx.abs().max(lz.abs());
        let edge = self.edge_column(pz);
        if in_from_edge < EDGE {
            return edge;
        }
        let blend = smooth(EDGE, EDGE + BLEND, in_from_edge);
        let cell = self.tile(tx, tz);
        let Some(tile) = cell.get() else { return edge };
        let half = (N / 2) as f64;
        let (mi, mj) = (lz / tile::CELL + half, lx / tile::CELL + half);
        let [temperature, humidity, weirdness, erosion, dry_t, dry_h] = climate::mosaic(s, tile, px, pz, mi, mj);
        let mut c = Column {
            temperature: temperature as f32,
            humidity: humidity as f32,
            continentalness: ops::bilinear(&tile.continentalness, N, mi, mj) as f32,
            erosion: erosion as f32,
            weirdness: weirdness as f32,
            dry: [dry_t as f32, dry_h as f32],
            ..Default::default()
        };
        let map = |dx: f64, dz: f64| ops::bicubic(&tile.height, N, mi + dz / tile::CELL, mj + dx / tile::CELL);
        let hs = map(0.0, 0.0);
        // the plains (PLAINS): the ground eased down there, and how much of a plain this is (its detail damped)
        let eased = ops::bicubic(&tile.eased, N, mi, mj).min(hs);
        // the land the streams' valleys are cut into, as `natural` lifts it below (UPLIFT), for their sides (SIDE)
        let land = 63.0 + eased + UPLIFT.0 * (eased - UPLIFT.1).max(0.0);
        let plain = ops::bilinear(&tile.calm, N, mi, mj).clamp(0.0, 1.0);
        // (and how much of a glacial trough's floor: no strata there, tile::glacial_troughs)
        let trough_floor = ops::bilinear(&tile.trough, N, mi, mj).clamp(0.0, 1.0);
        c.trough = trough_floor as f32;
        let sea = if hs < 0.0 { 0.0 } else { ops::bilinear(&tile.to_sea, N, mi, mj) };
        // the channels near: the lowest of their cones (and its channel's level and distance), and the water here
        let mut env = f64::INFINITY;
        let (mut raw_env, mut nearest) = (f64::INFINITY, f64::INFINITY);
        let (mut env_level, mut env_d, mut env_half) = (63.0f64, f64::INFINITY, 0.0f64);
        let mut to_stream = f64::INFINITY;
        // how far the nearest channel at sea level is (its mouth: the coast's raggedness and cliffs keep clear of it)
        let mut to_mouth = f64::INFINITY;
        // the highest water a channel holds within a block and a half (dry ground there is never below it)
        let mut lip = f64::NEG_INFINITY;
        // (the same from the pieces over the sea's level by more than a block and a half: not a mouth's)
        let mut lip_inland = f64::NEG_INFINITY;
        // the highest water a channel holds beside this column within BANK_HOLD of its edge: the rock's walls and the
        // fine detail never cut the ground below it (a channel lies in its own valley, a fall's lip in its wall)
        let mut bank = f64::NEG_INFINITY;
        let mut against = f64::NEG_INFINITY;
        let mut hold = f64::NEG_INFINITY;
        // the lowest a plain's ground may be eased to near a channel: its level, falling gently away from it (PLAINS)
        let mut floor = f64::NEG_INFINITY;
        // a tidal inlet (stage 6): a mouth's channel cut on out to the open sea through any bar across it, so no
        // mouth ends in a closed lagoon: the floor it is cut to here (after playtest 6: its banks sloping up from
        // its edge, and only through low ground, a bar or a beach; it had cut a sheer-walled box 48 blocks on
        // through whatever stood past the mouth, a headland or a cliff, as a square notch in the coast)
        let mut inlet = f64::INFINITY;
        // the water here: (prefer a piece the column lies beside rather than past an end, then the nearer)
        let mut wet: Option<(bool, f64, u32, &tile::Piece)> = None;
        // slot gorges (stage 6): in layered country, stretches of the small streams cut in sheer-sided slots, their
        // valley sides standing up to GORGE.1 blocks straight up from a block or two past the water's edge
        let gorge = if forms && landform::on("water") {
            let layered = smooth(-0.5, -0.1, ops::fbm(s ^ 0x57A7, px, pz, 2600.0, 2));
            let n = ops::fbm(s ^ 0x6026, px, pz, GORGE.2, 2);
            layered * smooth(GORGE.3, GORGE.3 + 0.25, n) * (GORGE.0 + (GORGE.1 - GORGE.0) * smooth(0.0, 0.6, n))
        } else {
            0.0
        };
        for (k, pieces) in tile.near(Tile::cell_at(lx, lz), lx, lz) {
            if forms
                && tile.links[k as usize].down == u32::MAX
                && let Some(last) = pieces.last()
                && last.level <= 63.5
            {
                let (ax, az) = (f64::from(last.a[0]), f64::from(last.a[1]));
                let (dx, dz) = (f64::from(last.b[0]) - ax, f64::from(last.b[1]) - az);
                let len = dx.hypot(dz).max(1e-6);
                let ahead = ((lx - ax) * dx + (lz - az) * dz) / len - len;
                let off = ((lx - ax) * dz - (lz - az) * dx).abs() / len;
                if (0.0..INLET.0).contains(&ahead) {
                    let side = (off - f64::from(last.half) - INLET.1).max(0.0);
                    inlet = inlet.min(INLET.2 + INLET_BANK * side);
                }
            }
            for p in pieces {
                let (mut v, d, along) = tile::cone(p, lx, lz);
                if gorge > 0.0 && p.half <= 3.0 && p.level > 75.0 && p.notch == 0.0 && p.step == 0.0 {
                    let ph = f64::from(p.half);
                    v += gorge * smooth(ph + 0.5, ph + 2.5, d) * (1.0 - smooth(ph + 12.0, ph + 30.0, d));
                }
                // (the cones without their fade, and the nearest channel, for the valleys' outer sides: SIDE)
                raw_env = raw_env.min(v - tile::reach_fade(d));
                nearest = nearest.min(d);
                let ph = f64::from(p.half);
                to_stream = to_stream.min(d - ph);
                if eased < hs && d < tile::REACH {
                    let fade = ((d - (tile::REACH - 10.0)) / 10.0).clamp(0.0, 1.0);
                    let out = (d - ph).max(0.0);
                    let fall = PLAIN_FLOOR.1 * out + PLAIN_FLOOR.2 * (out - PLAIN_FLOOR.0).max(0.0).powi(2);
                    floor = floor.max(f64::from(p.level) - 0.5 - fall - 400.0 * fade * fade);
                }
                if p.level <= 64.5 {
                    to_mouth = to_mouth.min(d - ph);
                }
                // (beside it: past its ends, as beside a step's lip, the column belongs to the water below)
                if d <= ph + 1.5 {
                    // (any water against it, past a piece's ends too: no cutting below it, though no raising)
                    against = against.max(f64::from(p.level) - 0.5);
                }
                // (not at a mouth: the sea's own banks are its shore)
                // (stage 6: level for HOLD_FLAT past the edge first, so the land within a few blocks of the water
                // never stands under it where the valley beside falls away fast)
                if d <= ph + 1.5 + HOLD_FLAT + HOLD.0 && p.level > 64.5 {
                    hold = hold.max(f64::from(p.level) - 0.5 - HOLD.1 * (d - ph - 1.5 - HOLD_FLAT).max(0.0));
                }
                if d <= ph + 1.5 && (-0.05..=1.05).contains(&along) {
                    lip = lip.max(f64::from(p.level));
                    if p.level > 64.5 {
                        lip_inland = lip_inland.max(f64::from(p.level));
                    }
                }
                if d <= ph + BANK_HOLD.1 && (-0.05..=1.05).contains(&along) {
                    // (fading out past BANK_HOLD.0, so the walls come in gradually, not as a step at its edge)
                    bank = bank.max(f64::from(p.level) - BANK_HOLD.2 * (d - ph - BANK_HOLD.0).max(0.0));
                }
                if v < env {
                    env = v;
                    env_level = f64::from(p.level);
                    env_d = d;
                    env_half = ph;
                }
                if d <= ph {
                    let inside = (0.0..=1.0).contains(&along);
                    let better = wet.is_none_or(|(i, wd, _, wp)| {
                        // (past the ends of both, as at a joint or a step's lip: the lower, the water below)
                        (inside && !i)
                            || (inside && i && (d < wd - 1e-6 || (d < wd + 1e-6 && p.level < wp.level)))
                            || (!inside && !i && (p.level < wp.level || (p.level == wp.level && d < wd)))
                    });
                    if better {
                        wet = Some((inside, d, k, p));
                    }
                }
            }
        }
        // the valleys' outer side: where the land still stands over the cones as the channels' reach ends, it rises
        // to the land no steeper than SIDE allows, from as far in as that needs, out from the nearest channel (after
        // playtest of e2773ec: a deep valley in the uplifted high country, its side far under the land at the cones'
        // reach, rose the rest in their fade, a wall of up to 70 blocks over 10 that the game's 4-block lattice drew
        // as a face of 1-block pillars, each its own height, the full height of the cliff). Within the valleys,
        // nearer a channel than that, the ground is as it was.
        let gap = land - raw_env;
        if gap > 0.0 && landform::on("sides") {
            let edge = tile::REACH - tile::FADE;
            let span = (gap / SIDE.0).clamp(SIDE.1, SIDE.2);
            env = env.max(raw_env + gap * smooth(edge - span, edge, nearest));
        }
        // the ground: the map cut down to the channels' cones, softly away from the water
        // the shore ragged at a finer scale than the map holds: coves, points and islets (away from the streams,
        // which keep their own mouths)
        let shore = (1.0 - smooth(0.0, COAST.2, hs.abs()))
            * smooth(env_half + 3.0, env_half + 12.0, env_d)
            * smooth(MOUTH_CLEAR.0, MOUTH_CLEAR.1, to_mouth);
        let (gx, gz) = ((map(2.0, 0.0) - map(-2.0, 0.0)) / 4.0, (map(0.0, 2.0) - map(0.0, -2.0)) / 4.0);
        let map_slope = gx.hypot(gz);
        // (stage 6) the high country lifted a little more over the lowlands (UPLIFT), so the streams' valleys cut
        // deeper into it: more relief, steeper sides, the cold lowlands as they were
        let lift = |h: f64| 63.0 + h + UPLIFT.0 * (h - UPLIFT.1).max(0.0);
        let ragged = shore * (COAST.0 * ops::fbm(s ^ 0xC0A5, px, pz, COAST.1, 3) + 0.4 * COAST.0 * ops::fbm(s ^ 0xC0A6, px, pz, COAST.1 / 3.0, 2));
        // (a plain: the shore's raggedness, which reaches the low ground well inland, damped with the detail; and the
        // ground never eased under a channel's floor, the raggedness included)
        let mut natural = (lift(eased) + ragged * (1.0 - PLAINS.2 * plain)).max(floor.min(lift(hs) + ragged));
        // sea cliffs: on a cliffed coast the land stands straight up out of the water (and the shore's islets are
        // stacks); beaches only where the coast isn't cliffed, as in coves
        let cliffy = smooth(CLIFFED.0, CLIFFED.1, ops::fbm(s ^ 0xC058, px, pz, 2000.0, 2)) * shore;
        // coves (stage 6): the cliffs drop away where the shore's raggedness bites in, leaving a pocket beach at
        // the cove's head between cliffed headlands
        let jag = ops::fbm(s ^ 0xC0A5, px, pz, COAST.1, 3);
        let cliffy = cliffy * smooth(COVE.0, COVE.1, jag);
        // (the land inland, uphill on the map: what a cliff stands no higher than, and what it needs behind it)
        let g = map_slope.max(1e-6);
        let inland = |d: f64| {
            let h = map(d * gx / g, d * gz / g);
            h + UPLIFT.0 * (h - UPLIFT.1).max(0.0)
        };
        let cliffy = if cliffy > 0.0 {
            let relief = inland(CLIFF_RELIEF.2).max(inland(2.0 * CLIFF_RELIEF.2)) + CLIFF_RELIEF.3 * jag;
            cliffy * smooth(CLIFF_RELIEF.0, CLIFF_RELIEF.1, relief)
        } else {
            0.0
        };
        // beaches: the shore off the cliffs eased flatter near the sea's level, above and below it
        let beach = shore * (1.0 - smooth(0.0, 0.5, cliffy)) * (1.0 - smooth(BEACH_IN.0, BEACH_IN.1, sea));
        if beach > 0.0 {
            // (out past the shoreline, the raggedness no longer lifts the sea's floor: on a beach coast it had raised
            // the shallow sea into wide low bars and flats of sand, with ponds between, 50 blocks out from the beach;
            // the cliffed coasts keep their stacks)
            natural -= beach * ragged.max(0.0) * smooth(0.0, BEACH.3, -hs);
            let u = natural - 63.0;
            let reach = if u < -1.0 { BEACH.2 } else { BEACH.0 };
            let flat = u * (BEACH.1 + (1.0 - BEACH.1) * u * u / (u * u + reach * reach));
            // (each column keeps its side of the waterline, ground 62: the easing had left a wide flat hovering
            // about it, where the map's coarse fields decided wet or dry, as straight-edged slivers of water, ponds
            // behind the beach and specks of sand in the shallows; the dry side's first block lies flush with the
            // water)
            let eased = u + (flat - u) * beach;
            natural = 63.0 + if u >= -1.0 { eased.max(-0.95) } else { eased.min(-1.05) };
            // dunes: low mounds of sand behind a sand beach, in temperate and warm country
            let [d0, d1, d2, d3] = DUNES.2;
            let band = smooth(d0, d1, sea) * (1.0 - smooth(d2, d3, sea));
            if band > 0.0 && natural > 63.0 && temperature > -0.15 && shore_kind(s, px, pz, temperature as f32) == Shore::Sand {
                let n = ops::fbm(s ^ 0xD0E5, px, pz, DUNES.1, 2);
                natural += beach * band * DUNES.0 * (2.0 * n).clamp(0.0, 1.0);
            }
        }
        // tropical islands (isles.rs): out on the warm open sea, the ground raised to an island's (no cliff, no
        // boulders, strata, crags or landforms on it: its slopes smooth); its land's distance in from its waterline
        // stands for the distance to the sea (a sand rim, grass and wood inside)
        let mut isle = false;
        let mut isle_in = None;
        // (after playtest 37: whether the warm open sea holds an island is judged at its middle, so it stands whole;
        // judged column by column, one had ended in a straight cut along the warm sea's edge)
        let mut mushroom = false;
        // a volcanic island (peaks.rs): its cone out of the deep sea, its crater in its top
        let mut volcano = None;
        let mut volcano_y = 0.0;
        if forms && hs < peaks::ISLAND.1 * 0.5
            && let Some((y, inland, at)) = peaks::island(self, px, pz)
            && y > natural
        {
            natural = y;
            volcano_y = y;
            isle = true;
            volcano = Some(at);
            isle_in = Some(if natural >= 62.0 { inland } else { 0.0 });
        }
        if volcano.is_none() && hs < -0.5 && temperature > DEEP_SEA.2 - 0.1 {
            // (in the mainland's near-shore water an island's land eases down to its shallows, so it never joins the
            // mainland or closes a river's mouth: one had)
            let cap = 61.9 + 40.0 * smooth(isles::OPEN.0, isles::OPEN.0 - 2.0, hs);
            if let Some((y, inland, m)) = isles::ground(s, px, pz, &|cx, cz| self.warm_sea_at(cx, cz) >= 0.35, &|cx, cz| self.deep_sea_at(cx, cz))
                .map(|(y, k, m)| (y.min(cap), k, m))
                // (and the lagoon and near shallows level even where the sea's own floor stands higher: it had
                // shown through as patches of stone and dirt)
                && (y > natural || (59.0..62.0).contains(&y))
                // (only over the sea's floor: never raised out of dry land, where a basin under the sea's level inland,
                // its pond, had stood under a high island's reach)
                && natural < 62.0
            {
                natural = y;
                isle = true;
                mushroom = m;
                if natural >= 62.0 {
                    isle_in = Some(inland);
                } else {
                    // (the shallows: wet, the island's edge clean; their floor the island's sand, surface.rs)
                    natural = natural.min(61.9);
                    isle_in = Some(0.0);
                }
            }
        }
        let cliffy = if isle { 0.0 } else { cliffy };
        // (the land as it stands without the boulders: what the cliff is raised from)
        let bare = natural;
        // a boulder shore's rocks on the beach, and awash in the shallows (after playtest 6: none under a cliff,
        // where the cliff had stood each one up to its own height, a palisade of pillars along the coast and out in
        // the water; and in the water none over its surface, where they had stood as lone blocks like debris)
        if !isle && shore > 0.0 && natural > 58.0 && natural < 68.0 && cliffy < 0.5 && shore_kind(s, px, pz, temperature as f32) == Shore::Boulders {
            let rock = shore * (1.0 - 2.0 * cliffy) * BOULDERS.0 * (2.0 * ops::fbm(s ^ 0x5403, px, pz, BOULDERS.1, 1)).max(0.0);
            natural = if natural < 62.5 { (natural + rock).min(62.0).max(natural) } else { natural + rock };
        }
        let shore_height = natural - 63.0;
        // (after playtest 5: the cliff stands up within a block or two of the waterline, with water 3 or 4 deep at
        // its foot: a plunging sea cliff, not a ramp up from a shelf; and it is laid on after the strata, which had
        // stepped the cliff-raised shore down into pits)
        let mut cliff_top = f64::NEG_INFINITY;
        if cliffy > 0.0 {
            if bare > 63.0 {
                let cliff = cliffy * (CLIFF.0 + (CLIFF.1 - CLIFF.0) * (0.5 + 0.5 * ops::fbm(s ^ 0xC059, px, pz, 300.0, 2)));
                // (never a ridge along the shore over lower land behind it: no higher than the land CLIFF_BACK.0
                // inland, uphill, and CLIFF_BACK.1)
                let back = inland(0.5 * CLIFF_BACK.0).max(inland(CLIFF_BACK.0));
                let cliff = cliff.min(back.max(0.0) + CLIFF_BACK.1);
                cliff_top = 63.0 + cliff * smooth(0.0, CLIFF_EDGE, bare - 63.0);
                // (and only along the shore: CLIFF_DEPTH blocks in from the waterline it comes down to the land behind,
                // so a cliffed low coast is a cliff and no wide raised strip walling a hollow off behind it)
                let d_in = (bare - 63.0) / map_slope.max(0.02);
                cliff_top -= (cliff_top - natural).max(0.0) * smooth(CLIFF_DEPTH.0, CLIFF_DEPTH.1, d_in);
            } else {
                natural -= CLIFF_FOOT * cliffy.min(0.5) * 2.0 * smooth(-8.0, -0.5, natural - 63.0);
            }
        }
        let k = SOFT * smooth(env_half + 2.0, env_half + 12.0, env_d);
        let mut ground = soft_min(natural, env, k);
        // fine detail, never more than part of the way down to the channel below (or to the sea)
        let below = (if env.is_finite() { env_level } else { 63.0 }).max(bank).max(against);
        let room = (ground - below).max(0.0);
        let high = smooth(10.0, 160.0, hs);
        // (stage 6: each takes its own share of the room, so the knolls' bigger reach no longer flattens the small
        // hummocks on low ground near the water)
        // (the hummocks fade back to stage 5's size beside a channel, so a bank never dips under the water)
        let by_water = 0.4 + 0.6 * smooth(env_half + 2.0, env_half + 10.0, env_d);
        let hummock = by_water * (HUMMOCK.0 + (HUMMOCK.1 - HUMMOCK.0) * high) * ops::fbm(s ^ 0xF1E1, px, pz, HUMMOCK_PERIOD, 2);
        // (after playtest 5: knolls are mostly rises; their hollows a third as deep, so they leave no closed bowls)
        let knoll = (KNOLL.0 + (KNOLL.1 - KNOLL.0) * high) * ops::fbm(s ^ 0xF1E2, px, pz, KNOLL_PERIOD, 2);
        let knoll = if knoll < 0.0 { KNOLL_HOLLOW * knoll } else { knoll };
        // (and together never more than DETAIL_DOWN of the room down, as before)
        // (the land's character: rolling country here, smooth plains there, at the scale of a day's walk)
        let rough = ROUGH.0 + (ROUGH.1 - ROUGH.0) * smooth(-0.35, 0.35, ops::fbm(s ^ 0xC4A7, px, pz, ROUGH.2, 2));
        let calm = 1.0 - PLAINS.2 * plain;
        let (hummock, knoll) = (hummock * rough * calm, knoll * rough * calm);
        let detail = (hummock * (0.75 * DETAIL_DOWN * room / HUMMOCK.1).min(1.0)
            + knoll * (0.5 * DETAIL_DOWN * room / KNOLL.1).min(1.0))
            .max(-DETAIL_DOWN * room);
        // layered rock: benches and walls (tile::strata), never cut more than most of the way down to the channel
        // (and a stream's own ground never raised over its water)
        // (after playtest 5: a dip in the detail steps the ground down no further than the smooth ground's own step
        // less the dip; a dip of a few blocks across a bed's edge had stepped it down a whole bed, a sheer-walled pit
        // 5 to 35 deep with no way out)
        // (and a patch the beds' warp dips under a bed's edge, with higher beds all about, lifted onto the bench above)
        let beds = if isle { None } else { tile::Beds::at(s, px, pz) };
        let mut lifted = false;
        let (stepped, tier, wall) = match beds {
            Some(b) => {
                let lift = b.lift(s, px, pz, ground - 63.0, gx, gz);
                lifted = lift.is_some();
                let h = lift.unwrap_or(ground - 63.0);
                let (st, tier, wall) = b.wall(h + detail);
                let floor = b.wall(h).0 + detail.min(0.0);
                if st < floor || lifted { (st.max(floor), tier, None) } else { (st, tier, wall) }
            }
            None => (ground + detail - 63.0, ground + detail - 63.0, None),
        };
        // (after playtest 6: a glacial trough's floor is the ice's work, worn smooth across the beds: their edges,
        // wandering over a floor near level for a km, had closed off dry hollows on it)
        let stepped = stepped + trough_floor * (ground + detail - 63.0 - stepped);
        let wall = if trough_floor > 0.5 { None } else { wall };
        ground += detail;
        let stepped = 63.0 + stepped;
        if stepped < ground {
            ground -= (ground - stepped).min(STRATA_DOWN * room);
        } else if wet.is_none() {
            // (and raised onto a bench only as far as the valley side's own rise here allows: no wall at the water;
            // a lifted pit away from the streams in full)
            let most = if lifted && bank == f64::NEG_INFINITY { f64::INFINITY } else { STRATA_UP * room };
            ground += (stepped - ground).min(most);
        }
        // the sea cliff over all of it, cut through by the streams' valleys as the land is
        if cliff_top > ground {
            ground = ground.max(soft_min(cliff_top + 0.5 * detail.max(0.0), env, k));
        }
        // the landforms (landform.rs): crags on steep ground and a fine roughness everywhere; then the sites, shaped
        // from the land without them, never at the streams
        let (mut pond, mut rim): (Option<(f64, u8)>, f64) = (None, f64::NEG_INFINITY);
        if forms && wet.is_none() && !isle {
            // (never cut below the water's floor beside it)
            ground = (ground + landform::crag(s, px, pz, map_slope * (1.0 - PLAINS.1 * plain), room, calm)).max(below.min(ground));
        }
        if forms && wet.is_none() && !isle {
            let here = landform::Here { px, pz, hs, ground, to_stream: to_stream.max(0.0), to_mouth, room, temperature, humidity };
            let shaped = landform::shape(self, &here);
            ground = shaped.ground;
            pond = shaped.water;
            rim = shaped.rim;
        }
        // undercuts (carve.rs): alcoves and shallow caves at the foot of the strata's walls, sea caves under cliffs
        // (never by a pond or other still water, whose rim must hold its level)
        if forms && wet.is_none() && pond.is_none() && !isle {
            let at = carve::At { px, pz, ground, to_stream: to_stream.max(0.0), to_mouth, map_slope, cliffy, shore_height };
            match carve::hollow(s, &at, wall) {
                Some(carve::Hollow::Roofed([lo, hi])) => c.hollow = [lo as f32, hi as f32],
                // (never under a still water's held rim beside it)
                Some(carve::Hollow::Open(floor)) => ground = ground.min(floor).max(rim.min(ground)),
                None => {}
            }
        }
        if inlet < ground && wet.is_none() {
            ground -= (ground - inlet) * (1.0 - smooth(INLET_LOW.0, INLET_LOW.1, ground));
        }
        if wet.is_none() {
            // its surface block level with the water beside it, at least, and a perched stream's bank tapering away
            // (`raised` is the lip clamp's alone, as the bank tests read it; the taper is the bank's own shape)
            // (never over the sea: a mouth's water at the coast is the sea's, and its banks are the shore, so ground
            // under the sea's level is raised only for a stream standing well over it)
            let lip = if ground < 63.0 || natural < 63.0 { lip_inland } else { lip };
            c.raised = (lip - 0.5 - ground).max(0.0) as f32;
            ground = ground.max((lip - 0.5).max(hold));
        }
        // the summits eased under the soft cap
        if ground > CAP.0 {
            ground = CAP.0 + (CAP.1 - CAP.0) * ((ground - CAP.0) / (CAP.1 - CAP.0)).tanh();
        }
        c.ground = ground as f32;
        // the peaks (peaks.rs): a horn's or a pyramid's rise over a high massif, faded out toward the streams; an
        // inland volcano's cone and crater (sited clear of them), blended into the land at its foot
        if forms && wet.is_none() && pond.is_none() && !isle
            && let Some(sh) = peaks::shape(self, px, pz)
        {
            let mut g = ground;
            // (a summit's faces may cut down into the massif: never by a stream, faded out toward it)
            if sh.add != 0.0 {
                let add = sh.add * smooth(4.0, 30.0, to_stream);
                g += add;
                // (its upper part bare: no tree on a raised summit)
                if add > 15.0 {
                    c.peak = 1;
                }
            }
            if let (Some((y, w)), Some(at)) = (sh.set, sh.volcano) {
                // (outside its crater a cone only raises the land: its foot never cuts a stream's bank down)
                let blended = g + (y - g) * w;
                g = if at.crater { blended } else { g.max(blended) };
                c.peak = 2;
                c.volcano = at;
            }
            let soft = peaks::TOP - 8.0;
            if g > soft {
                g = soft + 8.0 * ((g - soft) / 8.0).tanh();
            }
            c.ground = g as f32;
        }
        // a bar: a river's gravel or sand standing at its water's surface along its edges, here and there (never in a
        // fall's pool, nor against higher water)
        // (a mouth's piece over the sea's floor is the sea: no bar or island raised in it)
        // (the sea: the land here, without the stream, under the sea's level; the stream's own ground, cut to its
        // bed, says nothing)
        let at_sea = |p: &tile::Piece| p.level <= 64.5 && (ground < 63.0 || natural < 63.0);
        if let Some((_, d, _, p)) = wet
            && !at_sea(p)
            && p.half >= BAR.0
            && p.notch == 0.0
            && against <= f64::from(p.level) - 0.5
            && d > f64::from(p.half) - BAR.1
            && ops::fbm(s ^ 0xBA25, px, pz, 22.0, 2) > BAR.2
        {
            wet = None;
            c.ground = p.level;
            c.bed = if ops::fbm(s ^ 0xBA26, px, pz, 40.0, 1) > 0.0 { GRAVEL } else { SAND };
            c.to_water = 0.0;
        }
        // an island in a small river: a lens of gravel, sand or turf mid-stream, a block over the water (landform.rs)
        if forms
            && let Some((_, d, _, p)) = wet
            && !at_sea(p)
            && against <= f64::from(p.level) - 0.5
            && let Some(top) = landform::island(s, px, pz, d, p)
        {
            wet = None;
            c.ground = p.level + top as f32;
            c.bed = if top < 0.5 { GRAVEL } else { 0 };
            c.to_water = 0.0;
        }
        if let Some((_, d, k, p)) = wet {
            let link = &tile.links[k as usize];
            c.water = p.level;
            c.bottom = p.level - p.depth;
            c.cut = true;
            c.channel = k;
            let (dx, dz) = (p.b[0] - p.a[0], p.b[1] - p.a[1]);
            let len = dx.hypot(dz).max(1e-3);
            let speed = link.speed * (1.0 - CURRENT_EDGE * (d / f64::from(p.half)).min(1.0).powi(2) as f32);
            c.current = self.unwarp_direction(x, z, [dx / len * speed, dz / len * speed]);
            let noise = ops::fbm(s ^ 0xBED5, px, pz, 14.0, 2);
            let steep = p.step >= 2.0 || p.wall >= 6.0;
            c.bed = stream_bed(noise, steep, p.level < 63.0 + 12.0, temperature, humidity);
            if p.level <= 64.5 {
                // a mouth's bed: sand, gravel where the noise says
                c.bed = if noise > 0.25 { GRAVEL } else { SAND };
            }
            // a stream reaching the sea is the sea's water: at its mouth, over the sea's floor, it ends (its level
            // there is within a block and a half of the sea's, which would otherwise stand a block over the sea, on a
            // strip of its own bed out across the sea floor)
            // (and its floor under the sea's water: ground a few tenths under the sea's level is a dry flat flush
            // with it, which would close the mouth)
            if at_sea(p) {
                c.cut = false;
                c.water = DRY;
                c.bottom = DRY;
                c.bed = 0;
                c.current = [0.0; 2];
                c.ground = c.ground.min(INLET.2 as f32);
            }
        }
        // a pond's, a tarn's or a spring's still water
        if let Some((level, bed)) = pond
            && c.water == DRY
            && f64::from(c.ground) < level
            // (over the sea's map height, or on land raised over it: a strandflat's or shore's pond)
            && (hs > 0.0 || f64::from(c.ground) >= 63.5)
        {
            c.water = level as f32;
            c.bottom = c.ground;
            c.cut = true;
            c.channel = u32::MAX;
            c.bed = bed;
        }
        // for the surface and biomes: water near, slope and aspect
        c.to_water = if c.water != DRY { 0.0 } else { to_stream.max(0.0).min(sea) as f32 };
        c.to_sea = sea as f32;
        if let Some(at) = volcano {
            c.peak = 2;
            c.volcano = at;
            // (its crater block-exact, as the cone made it: no detail laid in it, review of ff087c1)
            if at.crater {
                c.ground = volcano_y as f32;
            }
        }
        if let Some(d) = isle_in {
            c.isle = true;
            c.mushroom = mushroom;
            c.to_sea = d as f32;
            if c.water == DRY && d > 0.0 {
                c.to_water = d as f32;
            }
        }
        c.tier = tier as f32;
        c.slope = (map_slope * (1.0 - PLAINS.1 * plain)) as f32;
        c.aspect = (-gz).atan2(-gx) as f32;
        if blend < 1.0 {
            let mix = |a: f32, b: f32| (a as f64 + (b as f64 - a as f64) * blend) as f32;
            c.ground = mix(edge.ground, c.ground);
            c.temperature = mix(edge.temperature, c.temperature);
            c.humidity = mix(edge.humidity, c.humidity);
            c.continentalness = mix(edge.continentalness, c.continentalness);
            c.erosion = mix(edge.erosion, c.erosion);
            c.weirdness = mix(edge.weirdness, c.weirdness);
        }
        // a hollow keeps a roof of 3 blocks or more, or isn't cut (the summits' soft cap and the tile edge's blend
        // can bring the ground down after the carve)
        if c.hollow[0] < c.hollow[1] && c.ground < c.hollow[1] + 3.0 {
            c.hollow = [0.0; 2];
        }
        c
    }

    /// The watershed at the world column x z, for `/ranges river`: the basin the column drains to (where it reaches
    /// the sea, as a world block, and its area) and the nearest channel.
    pub fn watershed(&self, x: i32, z: i32) -> String {
        let (px, pz) = self.map_point(x, z);
        let (tx, tz, lx, lz) = Self::locate(px, pz);
        let cell = self.tile(tx, tz);
        let Some(tile) = cell.get() else { return "no map here".into() };
        let c = Tile::cell_at(lx, lz);
        if tile.height[c] <= 0.0 {
            return "the sea".into();
        }
        let b = tile.basin[c] as usize;
        let area = tile.area[b] as f64 * (tile::CELL / 1000.0).powi(2);
        let (bx, bz) = (
            ((b % N) as f64 - (N / 2) as f64) * tile::CELL + f64::from(tx) * SIZE,
            ((b / N) as f64 - (N / 2) as f64) * tile::CELL + f64::from(tz) * SIZE,
        );
        let (mx, mz) = self.unwarp(bx, bz);
        let mut line = format!("basin {area:.2} km2, reaching the sea near {mx:.0} {mz:.0}");
        let mut best: Option<(f64, u32)> = None;
        for (k, pieces) in tile.near(c, lx, lz) {
            for p in pieces {
                let (_, d, _) = tile::cone(p, lx, lz);
                let d = d - f64::from(p.half);
                if best.is_none_or(|(e, _)| d < e) {
                    best = Some((d, k));
                }
            }
        }
        if let Some((d, k)) = best {
            let l = &tile.links[k as usize];
            line += &format!(
                "; a stream of order {} draining {:.2} km2, {:.1} blocks a second, {:.0} blocks away",
                l.order,
                l.area,
                l.speed,
                d.max(0.0)
            );
        }
        line
    }

    /// The column at (x, z), from a small per-thread cache: generation asks for each column's values many times.
    pub fn cached_column(self: &Arc<Self>, x: i32, z: i32) -> Column {
        const SLOTS: usize = 65536;
        thread_local! {
            static CACHE: RefCell<Vec<(usize, i32, i32, Column)>> = const { RefCell::new(Vec::new()) };
        }
        let id = Arc::as_ptr(self) as usize;
        let slot =
            (((x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77)) >> (32 - SLOTS.trailing_zeros())) as usize;
        CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.is_empty() {
                cache.resize(SLOTS, (0, 0, 0, Column::default()));
            }
            let e = &cache[slot];
            if e.0 == id && e.1 == x && e.2 == z {
                return e.3;
            }
            let missed = misses();
            let col = self.column(x, z);
            // (a column read past an unbuilt tile isn't the map's: not kept)
            if misses() == missed {
                cache[slot] = (id, x, z, col);
            }
            col
        })
    }
}

/// The plains' weight at a map point (PLAINS): 0 in rolling or rugged country, on the high ground and by the sea, to 1
/// in the middle of a plain or tableland.
pub fn plains(seed: u64, px: f64, pz: f64, broad: f64, to_sea: f64) -> f64 {
    let field = smooth(PLAINS.3.0, PLAINS.3.1, ops::fbm(seed ^ 0x9A1A5, px, pz, PLAINS.0, 2));
    if field <= 0.0 {
        return 0.0;
    }
    field * (1.0 - smooth(PLAINS.4.0, PLAINS.4.1, broad)) * smooth(PLAINS.5.0, PLAINS.5.1, to_sea)
}
