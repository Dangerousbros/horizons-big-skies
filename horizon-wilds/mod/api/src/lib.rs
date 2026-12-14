//! Horizon Wilds: the life between the landmarks. A soundscape made as it plays, undergrowth that fills the bare
//! ground and bends in the wind, and the small things in the air, all following one reading of the place the player
//! stands in. No blocks, items or rules are added: everything is seen and heard on this client only.
//!
//! A trait mod (docs/native-mods.md, "Trait mods") on Horizon's hook points alone, so it builds on any Horizon
//! that has them:
//!
//! - `tick` reads the place (the biome, the hour, the weather, the land round the player from a worker's scan of
//!   the client's chunks) into an [`env::Env`], gives the soundscape its scene, and lets leaves and drops fall;
//! - `frame` moves the motes and hands the renderer the frame;
//! - the renderer's `world_drawn` draws the undergrowth and the motes (render.rs; its heat shimmer is off for now).
mod beach;
mod audio;
#[cfg(test)]
mod engine_check;
mod bank;
mod env;
mod flight;
mod habitat;
mod motes;
mod render;
mod rivers;
mod sampler;
mod scan;
mod soundscape;
mod sprites;
mod synth;
mod volcano;
mod cave;
mod room;
mod slag;
mod watch;
mod water;
mod wind;

use env::Env;
use habitat::{Ground, SPECIES};
use horizon_client::mod_api::{
    BlockStates, ClientLevelUnloadEvent, ClientStoppingEvent, CommandEvent, CommandsEvent, Flow, FluidKind, FrameEvent,
    Hooks, Host, ModsEvent, NativeBiomeId, NativeClientBiomes, NativeClientChunks, NativeMod, NativeScreenKind,
    ParticleOptions, ParticleType, RenderHooks, SettingsClickEvent, SettingsEvent, ShaderParamsEvent, Text, TickEvent,
};
use scan::{BiomeFacts, ChunkInfo, class};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ID: &str = "wilds";
const NAME: &str = "Horizon Wilds";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const COMMAND: &str = "wilds";
/// The undergrowth is the same for everyone in a world, and from one day to the next.
const SEED: u32 = 0x5749_4C44;
/// Ticks between looks at the land.
const LOOK_EVERY: u64 = 10;
/// Chunks handed to the worker at a time.
const SCAN_AT_ONCE: usize = 12;
const MAX_PLANTS: usize = 24_000;

pub fn hooks() -> Box<dyn Hooks> {
    log::info!(
        target: "horizon_mod_wilds",
        "[mod wilds] {} on: the soundscape, the undergrowth and the motes (with Ranges' map: {}; with Big Skies' weather: {})",
        env!("CARGO_PKG_VERSION"),
        if cfg!(feature = "ranges") { "yes" } else { "no" },
        if cfg!(feature = "big_skies") { "yes" } else { "no" },
    );
    Box::new(Wilds { state: Mutex::new(State::default()), renderer: render::Renderer::default() })
}

/// This mod's name for the watch (watch.rs).
const WHO: &str = "wilds";

struct Wilds {
    state: Mutex<State>,
    renderer: render::Renderer,
}

// ---- the player's settings ------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
struct Settings {
    on: bool,
    /// The soundscape's loudness, 0 to 1 (times `soundscape::SOUND_SCALE`: kept as `sound`, a new key, so a loudness saved on the
    /// old scale as `volume` isn't read on this one).
    volume: f32,
    /// How many motes, and how thick the undergrowth: 0 none, 1 as made, 2 twice that.
    motes: f32,
    flora: f32,
    /// How far the undergrowth reaches, in blocks.
    reach: f32,
    /// The water drawn moving (water.rs, render.rs): waves on the sea and lakes breaking on the shore, ripples and
    /// foam on running water. Off, the game's own water is left as it is, with the motes' light foam on it.
    waves: bool,
    /// The water's own look (render.rs, look.wgsl): deep and dark over open sea, clear in the shallows, mirroring the
    /// sky and the shore when still, white where it runs shallow and fast. Off, the game's own water's colour.
    look: bool,
    /// The wind in plants (wind.rs): the undergrowth leaning and swaying in the gusts, leaves torn off the trees and
    /// carried downwind, the motes riding the gusts. Off, all as before.
    wind: bool,
    /// What the sea leaves on its beaches (beach.rs): shells, starfish, pebbles, driftwood and wrack lying on the sand
    /// and gravel by the sea. Off, nothing drawn.
    beach: bool,
}

/// The setting's steps: a tenth each, from silence to full.
const SOUND_STEP: f32 = 0.1;

impl Default for Settings {
    fn default() -> Self {
        Self { on: true, volume: soundscape::DEFAULT_SOUND, motes: 1.0, flora: 1.0, reach: 48.0, waves: true, look: true, wind: true, beach: true }
    }
}

impl Settings {
    fn load(host: &dyn Host) -> Self {
        let d = Self::default();
        let number = |key: &str, default: f32, max: f32| {
            host.setting(ID, key).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite()).map_or(default, |v| v.clamp(0.0, max))
        };
        let flag = |key: &str, default: bool| host.setting(ID, key).map_or(default, |v| v.trim() != "off");
        Self {
            on: flag("on", d.on),
            volume: number("sound", d.volume, 1.0),
            motes: number("motes", d.motes, 2.0),
            flora: number("flora", d.flora, scan::MAX_DENSITY),
            reach: number("reach", d.reach, 96.0).max(16.0),
            waves: flag("waves", d.waves),
            look: flag("look", d.look),
            wind: flag("wind", d.wind),
            beach: flag("beach", d.beach),
        }
    }
    fn save(&self, host: &dyn Host) {
        let flag = |on: bool| if on { "on" } else { "off" };
        host.set_setting(ID, "on", flag(self.on));
        host.set_setting(ID, "sound", &self.volume.to_string());
        host.set_setting(ID, "motes", &self.motes.to_string());
        host.set_setting(ID, "flora", &self.flora.to_string());
        host.set_setting(ID, "reach", &self.reach.to_string());
        host.set_setting(ID, "waves", flag(self.waves));
        host.set_setting(ID, "look", flag(self.look));
        host.set_setting(ID, "wind", flag(self.wind));
        host.set_setting(ID, "beach", flag(self.beach));
    }
}

/// The sound setting a step louder (`dir` 1) or quieter (-1), held between silence and full.
fn step_sound(v: f32, dir: f32) -> f32 {
    ((v / SOUND_STEP).round() + dir).clamp(0.0, 1.0 / SOUND_STEP) * SOUND_STEP
}

fn amount(v: f32) -> &'static str {
    match v {
        v if v <= 0.0 => "None",
        v if v < 0.75 => "Sparse",
        v if v < 1.25 => "Normal",
        _ => "Lush",
    }
}
fn next_amount(v: f32) -> f32 {
    match v {
        v if v <= 0.0 => 0.5,
        v if v < 0.75 => 1.0,
        v if v < 1.25 => 1.75,
        _ => 0.0,
    }
}

// ---- the worker that reads the land ---------------------------------------------------------------------------------

struct Job {
    chunks: Vec<[i32; 2]>,
    world: NativeClientChunks,
    biomes: NativeClientBiomes,
    classes: Arc<Vec<u8>>,
    heard: Arc<Vec<u8>>,
    /// The level the job is of: an answer for another is dropped.
    level: u64,
}

struct Snapshot<'a>(&'a NativeClientChunks);
impl scan::World for Snapshot<'_> {
    fn block(&self, pos: [i32; 3]) -> u32 {
        self.0.block(pos).0
    }
    fn biome(&self, pos: [i32; 3]) -> Option<u16> {
        self.0.biome(pos).map(|b| b.0)
    }
    fn top(&self, column: [i32; 2]) -> i32 {
        self.0.section_top(column)
    }
    fn bottom(&self) -> i32 {
        self.0.height().start
    }
}

fn worker(jobs: Receiver<Job>, done: Sender<(u64, ChunkInfo)>) {
    for job in jobs {
        let mut habitats: HashMap<u16, habitat::Habitat> = HashMap::new();
        let mut facts = |biome: u16, column: [i32; 2]| {
            let id = NativeBiomeId(biome);
            let colors = job.biomes.colors(id, column);
            BiomeFacts {
                habitat: *habitats.entry(biome).or_insert_with(|| habitat::habitat(job.biomes.name(id))),
                grass: colors.grass,
                foliage: colors.foliage,
            }
        };
        for chunk in &job.chunks {
            let info = scan::scan_chunk(&Snapshot(&job.world), &job.classes, &job.heard, *chunk, &mut facts, SEED);
            if done.send((job.level, info)).is_err() {
                return;
            }
        }
    }
}

// ---- the mod's state ------------------------------------------------------------------------------------------------

/// The land as the motes see it: the client's chunks, and how the water runs (Ranges' current, as heard).
struct Land<'a> {
    chunks: &'a HashMap<[i32; 2], Arc<ChunkInfo>>,
    #[cfg(feature = "ranges")]
    flow: Option<&'a motes::Currents>,
}
impl motes::Terrain for Land<'_> {
    #[cfg(feature = "ranges")]
    fn flow(&self, x: f64, z: f64) -> Option<[f32; 3]> {
        self.flow?.at(x, z)
    }
    fn bed(&self, x: i32, z: i32) -> Option<i32> {
        let info = self.chunks.get(&[x >> 4, z >> 4])?;
        let y = info.bed[info.column(x, z)];
        (y != scan::NO_Y).then_some(i32::from(y))
    }
    fn column(&self, x: i32, z: i32) -> Option<motes::Column> {
        let info = self.chunks.get(&[x >> 4, z >> 4])?;
        let c = info.column(x, z);
        (info.ground_top[c] != scan::NO_Y).then(|| motes::Column {
            ground_top: i32::from(info.ground_top[c]),
            ground: info.ground[c],
            water: info.flags[c] & scan::COLUMN_WATER != 0,
            flowing: info.flags[c] & scan::COLUMN_FLOWING != 0,
        })
    }
}

/// Every block state's class by its id, from what the game says of each (`scan::classify`).
fn classes_of(states: &BlockStates) -> Vec<u8> {
    let mut classes = vec![class::SOLID; states.len()];
    for (id, facts) in states.iter() {
        let kind = facts.fluid.kind();
        let water = matches!(kind, FluidKind::Water | FluidKind::FlowingWater).then(|| facts.fluid.is_source());
        let lava = matches!(kind, FluidKind::Lava | FluidKind::FlowingLava);
        if let Some(slot) = classes.get_mut(id.0 as usize) {
            *slot = scan::classify(&facts.name, facts.air, water, lava, facts.collides);
        }
    }
    classes
}

/// The classes the soundscape hears the water by: as `classes_of`, but the game's water (which may collide, its
/// collision being contextual) solid, as the mod read it before the waves, when only seagrass and kelp at the surface
/// were water to it. James found the coast as it sounded then good, and the lapping the water's being heard added
/// not, so the sound keeps to it (`scan_chunk`, `State::sense`); the waves and the scan see the water as it is.
fn heard_classes_of(states: &BlockStates) -> Vec<u8> {
    let mut classes = vec![class::SOLID; states.len()];
    for (id, facts) in states.iter() {
        let kind = facts.fluid.kind();
        let water = matches!(kind, FluidKind::Water | FluidKind::FlowingWater).then(|| facts.fluid.is_source());
        let lava = matches!(kind, FluidKind::Lava | FluidKind::FlowingLava);
        if let Some(slot) = classes.get_mut(id.0 as usize) {
            *slot = if water.is_some() && facts.collides {
                scan::classify(&facts.name, facts.air, None, lava, true)
            } else {
                scan::classify(&facts.name, facts.air, water, lava, facts.collides)
            };
        }
    }
    classes
}

/// Each block state's lava: how full (8 a source, 1 to 7 running), 0 for none.
fn lava_of(states: &BlockStates) -> Vec<u8> {
    let mut lava = vec![0u8; states.len()];
    for (id, facts) in states.iter() {
        if matches!(facts.fluid.kind(), FluidKind::Lava | FluidKind::FlowingLava)
            && let Some(slot) = lava.get_mut(id.0 as usize)
        {
            *slot = facts.fluid.amount().max(1);
        }
    }
    lava
}

/// Each block state: the land's own rock or soil (`cave::natural`), by its id.
fn natural_of(states: &BlockStates) -> Vec<bool> {
    let mut natural = vec![false; states.len()];
    for (id, facts) in states.iter() {
        if let Some(slot) = natural.get_mut(id.0 as usize) {
            *slot = facts.collides && cave::natural(&facts.name);
        }
    }
    natural
}

/// The water map's land, read straight from the client's chunks (water.rs), and how the water runs (Ranges' flow).
struct Shore<'a> {
    read: &'a water::Read,
    /// The client's chunks and biomes, for the water's tint.
    chunks: &'a NativeClientChunks,
    biomes: Option<&'a NativeClientBiomes>,
    #[cfg(feature = "ranges")]
    flow: Option<&'a motes::Currents>,
}
impl motes::Terrain for Shore<'_> {
    #[cfg(feature = "ranges")]
    fn flow(&self, x: f64, z: f64) -> Option<[f32; 3]> {
        self.flow?.at(x, z)
    }
    fn bed(&self, x: i32, z: i32) -> Option<i32> {
        self.read.bed(x, z)
    }
    fn column(&self, x: i32, z: i32) -> Option<motes::Column> {
        self.read.column(x, z)
    }
    fn bed_light(&self, x: i32, z: i32) -> Option<f32> {
        self.read.bed_light(x, z)
    }
    fn covered(&self, x: i32, z: i32) -> Option<motes::Covered> {
        self.read.covered(x, z)
    }
    fn water_tint(&self, x: i32, z: i32) -> Option<[f32; 3]> {
        let y = self.read.column(x, z)?.ground_top;
        let biome = self.chunks.biome([x, y, z])?;
        let rgb = self.biomes?.colors(biome, [x, z]).water;
        Some([(rgb >> 16 & 0xFF) as f32 / 255.0, (rgb >> 8 & 0xFF) as f32 / 255.0, (rgb & 0xFF) as f32 / 255.0])
    }
}

/// The map's columns in words, for the log and `/wilds waves status`.
fn water_columns(map: &water::WaterMap, coverage: Option<water::Coverage>) -> String {
    let c = map.columns();
    let read = match coverage {
        Some(v) => format!(
            "{} of {} columns read ({:.0}%; {} of {} chunks loaded)",
            v.read,
            v.columns,
            100.0 * v.read as f32 / v.columns.max(1) as f32,
            v.chunks_read,
            v.chunks
        ),
        None => "read from the scan's chunks".to_owned(),
    };
    format!(
        "{read}; {} still water, {} running, {} shore ({} soft, {} hard), {} land near it, {} unread taken for open sea, {} far from water or unread; wet {}",
        c.still,
        c.running,
        c.soft + c.hard,
        c.soft,
        c.hard,
        c.land,
        c.guessed,
        c.unknown,
        map.wet
    )
}

/// The water's clock and the block its patterns are measured from, taken back (the clock by hours, the block to the
/// nearest 1024 below the map's corner) only when no one sees the water's look jump for it: with the game paused or
/// no water near (`unseen`), once the clock has passed an hour or the map has gone 1024 blocks from the block; or, if
/// that moment never comes, past four hours or 8192 blocks, before the numbers grow too coarse for the patterns.
fn rebase_unseen(seconds: f32, anchor: Option<[i32; 2]>, origin: Option<[i32; 2]>, unseen: bool) -> (f32, Option<[i32; 2]>) {
    let seconds = if (seconds >= 3600.0 && unseen) || seconds >= 14_400.0 { seconds % 3600.0 } else { seconds };
    let Some(origin) = origin else { return (seconds, anchor) };
    let snapped = [origin[0].div_euclid(1024) * 1024, origin[1].div_euclid(1024) * 1024];
    let anchor = match anchor {
        Some(a) => {
            let gone = (origin[0] - a[0]).abs().max((origin[1] - a[1]).abs());
            if (gone >= 1024 + 256 && unseen) || gone >= 8192 { snapped } else { a }
        }
        None => snapped,
    };
    (seconds, Some(anchor))
}

struct State {
    settings: Option<Settings>,
    env: Env,
    /// Whether the wilds are running: the mod is on and a world is shown.
    running: bool,
    ticks: u64,
    /// The world's clock at the last tick, and how many ticks it has stood still (a paused game).
    game_time: i64,
    stopped: u32,
    /// Counts the levels joined, so a scan of the last one isn't taken for this one's.
    level: u64,
    // what the game's resources say, read again when they load
    resources: Option<u64>,
    classes: Arc<Vec<u8>>,
    /// The classes the soundscape hears the water by (`heard_classes_of`).
    heard: Arc<Vec<u8>>,
    /// Each block state: the land's own rock or soil, a cave's roof (`cave::natural`)?
    natural: Vec<bool>,
    layers: [Option<u32>; SPECIES.len()],
    albedo: [[f32; 3]; Ground::COUNT],
    // the land
    chunks: HashMap<[i32; 2], Arc<ChunkInfo>>,
    pending: HashSet<[i32; 2]>,
    snapshot: Option<NativeClientChunks>,
    jobs: Option<Sender<Job>>,
    done: Option<Receiver<(u64, ChunkInfo)>>,
    // the undergrowth as last given to the renderer
    plants_stale: bool,
    plants_anchor: [i32; 3],
    plants_version: u64,
    plants_count: usize,
    /// The water round the player as last given to the renderer (water.rs), where and with what wind it was made,
    /// how long ago (seconds), and whether the land has changed since.
    water: Option<Arc<water::WaterMap>>,
    water_at: [i32; 2],
    water_wind: [f32; 2],
    water_age: f32,
    water_stale: bool,
    water_version: u64,
    /// A map being made on a thread of its own (it reads a few thousand columns and the current at each).
    water_job: Option<std::sync::mpsc::Receiver<(water::WaterMap, Duration, Option<water::Coverage>)>>,
    /// When the map was last made and how long that took, how much of its square was read (None: made from the
    /// scan's chunks, the client's own not to be had), when the job was started, and whether a map, and one with
    /// water on it, has been made in this level yet (each first is logged).
    water_built: Option<(Instant, Duration)>,
    water_coverage: Option<water::Coverage>,
    water_started: Option<Instant>,
    water_logged: (bool, bool),
    /// The client's chunks under the map as last read for it: when any has changed since, it is made again.
    water_snapshot: Option<NativeClientChunks>,
    /// The water out to the render distance, coarsely, for the look past the map (water.rs `FarMap`): as last given
    /// to the renderer, being made, where (its corner), how long ago, and the chunks it was read from.
    far: Option<Arc<water::FarMap>>,
    far_job: Option<std::sync::mpsc::Receiver<water::FarMap>>,
    far_origin: Option<[i32; 2]>,
    far_age: f32,
    /// How long since the land was last looked over for a volcano's crater (volcano.rs).
    volcano_age: f32,
    /// The nearest volcano Ranges tells of (its crater's middle on its lava, or under its rim if dormant; how wide;
    /// whether active), None if none is near; unset without Ranges' senses, when the land is looked over instead.
    sensed_volcano: Option<Option<([f64; 3], f32, bool)>>,
    /// Whether that volcano's crater was last seen to hold lava in the land (`volcano::lava_in`), and which crater.
    volcano_lava: bool,
    volcano_checked: Option<[f64; 3]>,
    far_version: u64,
    far_snapshot: Option<NativeClientChunks>,
    /// The slag round the player (slag.rs), its job, where and how long ago it was made, its version for the frame;
    /// and each block state's lava (its amount, 0 for none) to make it by.
    slag: Option<Arc<slag::SlagMap>>,
    slag_job: Option<std::sync::mpsc::Receiver<slag::SlagMap>>,
    slag_at: Option<[i32; 3]>,
    slag_age: f32,
    slag_version: u64,
    slag_snapshot: Option<NativeClientChunks>,
    lava: Arc<Vec<u8>>,
    /// Each block state: a slag stream's rim (smooth basalt, blackstone: Ranges' caves.md 11)?
    slag_rim: Arc<Vec<bool>>,
    /// Chunks the scan has read that have changed since, not yet read again (so a change is never lost to the scan's
    /// pace: it reads only so many chunks at a time, and none while it is still reading the same one).
    dirty: HashSet<[i32; 2]>,
    motes: motes::Motes,
    drawn: Vec<motes::Drawn>,
    /// The wind in plants: the leaves in the air, the gusts (wind.rs).
    breeze: wind::Breeze,
    /// The clock the water, the undergrowth and the motes move by: let run past the hour, and taken back by hours only
    /// when no one would see everything jump (`rebase_unseen`).
    seconds: f32,
    /// The block the water's patterns are measured from (render.rs `Frame::noise_anchor`).
    noise_anchor: Option<[i32; 2]>,
    /// Deep in a cave, its biome's water colour (render.rs `Frame::cave_tint`).
    cave_tint: [f32; 4],
    audio: Option<audio::Audio>,
    /// The game's Master times Ambient volume, read from its options now and then.
    game_volume: f32,
    /// The newest thunder heard (Big Skies' clock), and how near the sea is (Ranges: for its fog).
    heard_at: f64,
    near_sea: f32,
    /// The streams heard (rivers.rs): from Ranges' map while it is read, else from the blocks round about; and the
    /// fall heard most of each, the map's (out of sight) and the blocks' (the game's own falling water, Ranges' falls
    /// or not): the louder is heard (`hear_water`).
    map_streams: Option<rivers::Voices>,
    map_fall: rivers::Fall,
    /// A river under the rock the caves' senses tell of (Ranges' deep river: still source water drawn running, so the
    /// blocks show it still): its running water heard and the way to it (`rivers::running_heard`), set by `read_land`.
    cave_river: (f32, [f32; 2]),
    block_streams: rivers::Voices,
    block_fall: rivers::Fall,
    /// The newest of Ranges' senses round the player (its flow, for the foam).
    #[cfg(feature = "ranges")]
    senses: Option<Arc<ranges::Senses>>,
    /// Ranges' current by the world's column, from every one of its senses heard (motes.rs `Currents`), and the
    /// senses heard last.
    #[cfg(feature = "ranges")]
    currents: Arc<motes::Currents>,
    #[cfg(feature = "ranges")]
    senses_heard: Option<Arc<ranges::Senses>>,
    rng: u64,
    /// Flying (high or fast), and the biome heard, by a vote held a few seconds (flight.rs).
    flight: flight::Flight,
    /// Riding something, as last looked for (only while in the air: flight.rs `Cues::held`).
    riding: bool,
    biomes: flight::Biomes,
    habitat_to: Option<habitat::Habitat>,
}

/// Whether the player rides something: a boat, a minecart, a horse... whose place is under the feet (the own player
/// isn't in `client_entities`, so this is the one near where it sits).
fn riding(host: &dyn Host, feet: [f64; 3]) -> bool {
    const RIDDEN: [&str; 12] =
        ["boat", "raft", "minecart", "horse", "donkey", "mule", "camel", "llama", "pig", "strider", "nautilus", "ghast"];
    host.client_entities().iter().any(|e| {
        let [dx, dy, dz] = [e.position[0] - feet[0], feet[1] - e.position[1], e.position[2] - feet[2]];
        dx * dx + dz * dz < 1.5 * 1.5 && (-0.5..4.5).contains(&dy) && RIDDEN.iter().any(|k| e.kind.contains(k))
    })
}

/// On a ladder, a vine or scaffolding (climbing, not flying).
fn climbing(host: &dyn Host, feet: [f64; 3]) -> bool {
    let b = host.block([feet[0].floor() as i32, feet[1].floor() as i32, feet[2].floor() as i32]);
    ["ladder", "vine", "scaffolding"].iter().any(|k| b.contains(k))
}

/// The rivers under the rock Ranges' caves' senses tell of near the place (`caves::Sense::rivers`: a point on the
/// water's surface, its width and its speed, on the course's points 4 blocks apart), as `rivers::Water` (`from`: the
/// way and the distance to a point). The only place Wilds names the field (claude/ranges-caves df19c19).
#[cfg(feature = "ranges")]
fn cave_rivers(s: &ranges::Senses, from: impl Fn(f32, f32, f32) -> ([f32; 2], f32)) -> Vec<rivers::Water> {
    s.cave
        .rivers
        .iter()
        .map(|&([x, y, z], width, speed)| {
            let (dir, distance) = from(x, y, z);
            rivers::Water { width, speed, dir, distance, spacing: 4.0 }
        })
        .collect()
}

/// What Wilds made of the pack's land and sky, for the pack's own test (tools/modpack/tests): its inputs read
/// `ticks` times at `eye` as the tick reads them (`read_land`, `read_sky`). The game never calls it.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PackInputs {
    pub river: f32,
    pub far_falls: f32,
    pub springs: f32,
    pub geyser: f32,
    pub arid: f32,
    pub salt: f32,
    pub exposure: f32,
    pub snow: f32,
    pub storm: f32,
    pub fog: f32,
    /// The vent the steam motes rise from, and its size (0: none near).
    pub vent: [f64; 3],
    pub vent_size: f32,
}

#[doc(hidden)]
#[allow(unused_variables)]
pub fn __pack_inputs(host: &dyn Host, eye: [f64; 3], seconds: f64, ticks: usize) -> PackInputs {
    let mut state = State::default();
    for _ in 0..ticks {
        #[cfg(feature = "ranges")]
        state.read_land(host, eye, seconds);
        #[cfg(feature = "big_skies")]
        state.read_sky(big_skies::weather().as_ref());
        state.hear_water();
    }
    let e = &state.env;
    PackInputs {
        river: e.river,
        far_falls: e.far_falls,
        springs: e.springs,
        geyser: e.geyser,
        arid: e.arid,
        salt: e.salt,
        exposure: e.exposure,
        snow: e.snow,
        storm: e.storm,
        fog: e.fog,
        vent: e.vent,
        vent_size: e.vent_size,
    }
}

impl Default for State {
    fn default() -> Self {
        Self {
            settings: None,
            env: Env::default(),
            running: false,
            ticks: 0,
            game_time: 0,
            stopped: 0,
            level: 0,
            resources: None,
            classes: Arc::new(Vec::new()),
            heard: Arc::new(Vec::new()),
            natural: Vec::new(),
            layers: [None; SPECIES.len()],
            albedo: [[0.5; 3]; Ground::COUNT],
            chunks: HashMap::new(),
            pending: HashSet::new(),
            snapshot: None,
            jobs: None,
            done: None,
            plants_stale: true,
            plants_anchor: [0; 3],
            plants_version: 0,
            plants_count: 0,
            water: None,
            water_at: [0; 2],
            water_wind: [1.0, 0.0],
            water_age: 0.0,
            water_stale: true,
            water_version: 0,
            water_job: None,
            water_built: None,
            water_coverage: None,
            water_started: None,
            water_logged: (false, false),
            far: None,
            far_job: None,
            far_origin: None,
            far_age: 0.0,
            volcano_age: f32::MAX,
            sensed_volcano: None,
            volcano_lava: false,
            volcano_checked: None,
            far_version: 0,
            far_snapshot: None,
            slag: None,
            slag_job: None,
            slag_at: None,
            slag_age: 0.0,
            slag_version: 0,
            slag_snapshot: None,
            lava: Arc::new(Vec::new()),
            slag_rim: Arc::new(Vec::new()),
            water_snapshot: None,
            dirty: HashSet::new(),
            motes: motes::Motes::new(),
            drawn: Vec::new(),
            breeze: wind::Breeze::default(),
            seconds: 0.0,
            noise_anchor: None,
            cave_tint: [0.0; 4],
            audio: None,
            game_volume: 1.0,
            heard_at: 0.0,
            near_sea: 0.0,
            map_streams: None,
            map_fall: rivers::Fall::default(),
            block_streams: rivers::Voices::default(),
            cave_river: (0.0, [0.0, 0.0]),
            block_fall: rivers::Fall::default(),
            #[cfg(feature = "ranges")]
            senses: None,
            #[cfg(feature = "ranges")]
            currents: Arc::new(motes::Currents::default()),
            #[cfg(feature = "ranges")]
            senses_heard: None,
            rng: 0x853C_49E6_748F_EA9B,
            flight: flight::Flight::default(),
            riding: false,
            biomes: flight::Biomes::default(),
            habitat_to: None,
        }
    }
}

fn rgb(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

/// The game's Master and Ambient volumes multiplied (`options.txt` in the game's folder), 1 where they aren't said.
fn game_volume(host: &dyn Host) -> f32 {
    let Ok(text) = std::fs::read_to_string(host.instance_dir().join("options.txt")) else {
        return 1.0;
    };
    let value = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(':')?.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .map_or(1.0, |v| v.clamp(0.0, 1.0))
    };
    value("soundCategory_master") * value("soundCategory_ambient")
}

impl State {
    fn settings(&mut self, host: &dyn Host) -> Settings {
        *self.settings.get_or_insert_with(|| Settings::load(host))
    }

    fn unit(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        ((self.rng >> 40) as f32) / 16_777_216.0
    }

    /// Stops everything seen and heard (the mod turned off, the world left).
    fn rest(&mut self) {
        if !self.running {
            return;
        }
        self.running = false;
        if let Some(audio) = &self.audio {
            audio.set(synth::Scene::default());
        }
        if let Ok(mut frame) = render::FRAME.lock() {
            frame.on = false;
            frame.motes.clear();
        }
    }

    /// Forgets the land (another level, another world).
    fn forget(&mut self) {
        self.level += 1;
        self.chunks.clear();
        self.pending.clear();
        self.snapshot = None;
        self.motes.clear();
        self.breeze.clear();
        self.plants_stale = true;
        self.water = None;
        self.water_stale = true;
        self.water_job = None;
        self.water_started = None;
        self.water_logged = (false, false);
        self.water_snapshot = None;
        self.water_coverage = None;
        self.far = None;
        self.far_job = None;
        self.far_origin = None;
        self.far_snapshot = None;
        self.slag = None;
        self.slag_job = None;
        self.slag_at = None;
        self.slag_snapshot = None;
        self.dirty.clear();
        if let Ok(mut frame) = render::FRAME.lock() {
            frame.water = None;
        }
        self.env = Env::default();
        self.flight = flight::Flight::default();
        self.biomes = flight::Biomes::default();
        self.habitat_to = None;
    }

    /// What the game's resources say of blocks and textures: each block state's class, each plant's texture layer,
    /// each ground's colour in plain light. Read when they load (a resource pack turned on moves the layers).
    fn read_resources(&mut self, host: &dyn Host) {
        let version = host.block_sprites_version();
        if self.resources == Some(version) {
            return;
        }
        self.resources = Some(version);
        let states = host.block_states();
        self.classes = Arc::new(classes_of(&states));
        self.heard = Arc::new(heard_classes_of(&states));
        self.natural = natural_of(&states);
        self.lava = Arc::new(lava_of(&states));
        let mut rim = vec![false; states.len()];
        for (id, facts) in states.iter() {
            let path = facts.name.rsplit(':').next().unwrap_or("");
            if matches!(path, "smooth_basalt" | "blackstone")
                && let Some(slot) = rim.get_mut(id.0 as usize)
            {
                *slot = true;
            }
        }
        self.slag_rim = Arc::new(rim);
        self.breeze.read_blocks(states.len(), states.iter().map(|(id, facts)| (id.0 as usize, &*facts.name)));
        let names: Vec<&str> = SPECIES.iter().map(|s| s.texture).collect();
        for (layer, sprite) in self.layers.iter_mut().zip(host.texture_sprites(&names)) {
            // (every vanilla texture is in the first array; one past it is left out rather than drawn wrong)
            *layer = sprite.filter(|s| s.array == 0).map(|s| s.layer);
        }
        let resources = host.client_resources();
        // (the game's own falling leaves, for the wind's)
        self.breeze.read_art(&|name| resources.texture(name).map(|t| (t.width, t.height, t.rgba)));
        for g in 0..Ground::COUNT {
            let Some(pixels) = resources.texture(Ground::from_index(g as u8).texture()) else {
                continue;
            };
            // (an animated texture is its frames one under another: the first will do)
            let frame = (pixels.width * pixels.width.min(pixels.height)) as usize * 4;
            let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
            for p in pixels.rgba[..frame.min(pixels.rgba.len())].chunks_exact(4).filter(|p| p[3] > 127) {
                for c in 0..3 {
                    sum[c] += f32::from(p[c]) / 255.0;
                }
                n += 1.0;
            }
            if n > 0.0 {
                self.albedo[g] = sum.map(|s| s / n);
            }
        }
        // (the layers moved: every plant is placed again, and the land read again with the new classes)
        self.forget();
    }

    /// Takes the worker's answers, and gives it the chunks round `at` (a block) that are new or have changed.
    fn look_at_the_land(&mut self, host: &dyn Host, at: [i32; 3], reach: f32) {
        if let Some(done) = &self.done {
            while let Ok((level, info)) = done.try_recv() {
                self.pending.remove(&info.pos);
                if level == self.level {
                    self.chunks.insert(info.pos, Arc::new(info));
                    self.plants_stale = true;
                    self.water_stale = true;
                }
            }
        }
        let centre = [at[0] >> 4, at[2] >> 4];
        let radius = (reach / 16.0).ceil() as i32 + 1;
        let Ok(world) = host.client_chunks([centre[0] - radius, centre[1] - radius], [centre[0] + radius, centre[1] + radius]) else {
            return;
        };
        // what was written to since the last look (kept until it is read again), and what has come into reach since
        if let Some(old) = &self.snapshot {
            let changed = host.client_chunks_changed(old);
            self.dirty.extend(changed.into_iter().filter(|c| self.chunks.contains_key(c) || self.pending.contains(c)));
        }
        let mut wanted: Vec<[i32; 2]> = self.dirty.iter().copied().collect();
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let chunk = [centre[0] + dx, centre[1] + dz];
                if !self.chunks.contains_key(&chunk) && !wanted.contains(&chunk) {
                    wanted.push(chunk);
                }
            }
        }
        let near = |c: &[i32; 2]| (c[0] - centre[0]).abs().max((c[1] - centre[1]).abs());
        wanted.retain(|c| near(c) <= radius && !self.pending.contains(c));
        // (a chunk no longer there takes its plants with it)
        wanted.retain(|c| {
            let loaded = world.loaded([c[0] * 16, c[1] * 16]);
            if !loaded && self.chunks.remove(c).is_some() {
                self.plants_stale = true;
            }
            loaded
        });
        self.chunks.retain(|c, _| near(c) <= radius + 2);
        let (chunks, pending) = (&self.chunks, &self.pending);
        self.dirty.retain(|c| near(c) <= radius + 2 && (chunks.contains_key(c) || pending.contains(c)));
        wanted.sort_by_key(near);
        wanted.truncate(SCAN_AT_ONCE);
        if !wanted.is_empty() && self.pending.len() < SCAN_AT_ONCE * 2 {
            if self.jobs.is_none() {
                let (jobs, for_worker) = channel();
                let (from_worker, done) = channel();
                match std::thread::Builder::new().name("wilds-land".to_owned()).spawn(move || worker(for_worker, from_worker)) {
                    Ok(_) => (self.jobs, self.done) = (Some(jobs), Some(done)),
                    Err(e) => log::warn!(target: "horizon_mod_wilds", "[mod wilds] no worker to read the land: {e}"),
                }
            }
            if let (Some(jobs), Some(biomes)) = (&self.jobs, host.client_biomes()) {
                self.pending.extend(wanted.iter().copied());
                for c in &wanted {
                    self.dirty.remove(c);
                }
                let job = Job { chunks: wanted, world: world.clone(), biomes, classes: self.classes.clone(), heard: self.heard.clone(), level: self.level };
                if jobs.send(job).is_err() {
                    (self.jobs, self.done) = (None, None);
                    self.pending.clear();
                }
            }
        }
        self.snapshot = Some(world);
    }

    /// Big Skies' weather into the env (the pack): snow falling, the storm, the fog round the player (the sea fog only
    /// near the sea), and a near thunderclap of those it played, which hushes the birds and the insects a while. The
    /// thunder itself is the sky's to play: none is made here.
    #[cfg(feature = "big_skies")]
    fn read_sky(&mut self, sky: Option<&big_skies::Weather>) {
        let near_sea = self.near_sea;
        let e = &mut self.env;
        e.startle = (e.startle - 1.0 / 160.0).max(0.0);
        let Some(w) = sky else {
            (e.snow, e.storm, e.fog) = (0.0, 0.0, 0.0);
            e.cover = e.rain * 0.9;
            return;
        };
        let k = 0.05;
        e.cover += (w.cover.clamp(0.0, 1.0).max(e.rain * 0.9) - e.cover) * k;
        let snowing = w.snow * env::smoothstep(0.04, 0.3, w.rain);
        e.snow += (snowing - e.snow) * k;
        e.storm += (w.storm - e.storm) * k;
        e.fog += (w.fog.max(w.sea_fog * near_sea).clamp(0.0, 1.0) - e.fog) * k;
        if w.seconds + 5.0 < self.heard_at {
            // (the sky started again: a new world)
            self.heard_at = 0.0;
        }
        for h in &w.thunder {
            if h.at > self.heard_at {
                self.heard_at = h.at;
                let near = (1.0 - h.distance / 2500.0).clamp(0.0, 1.0);
                e.startle = e.startle.max(near * h.loudness.clamp(0.4, 1.0));
            }
        }
    }

    /// What Ranges' map says round the player (the pack) into the env: the big water out of sight but within
    /// earshot (a river by the area it drains, a waterfall by its drop, surf where the coast is cliff), the hot ground
    /// (springs and vents hissing, a geyser roaring as the game's own geyser block erupts, as Big Skies' column rises), the
    /// glacier ice, how the ground stands, how arid the country is, still water.
    #[cfg(feature = "ranges")]
    fn read_land(&mut self, host: &dyn Host, eye: [f64; 3], seconds: f64) {
        let e = &mut self.env;
        let k = 0.1;
        // (the map is the overworld's: in the Nether or the End its sea and rivers at the same x z aren't there)
        let Some(s) = e.habitat.overworld().then(|| ranges::senses(eye[0], eye[2])).flatten() else {
            for v in [&mut e.sea, &mut e.foam, &mut e.white, &mut e.breakers, &mut e.far_falls, &mut e.surf, &mut e.springs, &mut e.geyser, &mut e.ice, &mut e.exposure, &mut e.arid, &mut e.salt, &mut e.still] {
                *v *= 1.0 - k;
            }
            // (the streams the blocks show are heard instead: `hear_water`)
            self.map_streams = None;
            self.map_fall = rivers::Fall::default();
            self.cave_river = (0.0, [0.0, 0.0]);
            self.near_sea = 0.0;
            self.senses = None;
            self.sensed_volcano = None;
            return;
        };
        let from = |x: f32, y: f32, z: f32| {
            let d = [x - eye[0] as f32, z - eye[2] as f32];
            let flat = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-3);
            let dy = y - eye[1] as f32;
            ([d[0] / flat, d[1] / flat], (flat * flat + dy * dy).sqrt())
        };
        // every stream of the map, by its size and its current: babbling, rushing, roaring (heard: `hear_water`;
        // the map's points are on a lattice 8 blocks apart)
        self.map_streams = Some(rivers::stream_voices(s.streams.iter().map(|st| {
            let (dir, distance) = from(st.x, st.y, st.z);
            rivers::Water { width: st.width, speed: st.speed, dir, distance, spacing: 8.0 }
        })));
        // (the fall heard most, from the middle of its plunge: how loud, how big, how close and where)
        let mut fall = rivers::Fall::default();
        for f in &s.falls {
            let (dir, d) = from(f.x, f.y + 0.5 * f.drop, f.z);
            let heard = rivers::fall_heard(f.drop, f.width, d, dir);
            if heard.level > fall.level {
                fall = heard;
            }
        }
        self.map_fall = fall;
        self.cave_river = rivers::running_heard(cave_rivers(&s, |x, y, z| from(x, y, z)));
        let (mut springs, mut geyser, mut salt) = ((0.0f32, [0.0f32; 2]), (0.0f32, [0.0f32; 2]), 0.0f32);
        let mut vent: Option<(f32, [f64; 3], f32, bool)> = None;
        for v in &s.vents {
            let (dir, d) = from(v.x, v.y, v.z);
            if v.site == 2 {
                salt = salt.max(1.0 / (1.0 + (d / 150.0).powi(2)));
            }
            let hiss = match v.vent {
                ranges::Vent::Geyser => {
                    let g = ranges::geyser(host, v, seconds);
                    let roar = g / (1.0 + (d / 45.0).powi(2));
                    if roar > geyser.0 {
                        geyser = (roar, dir);
                    }
                    // (its pool simmers between eruptions)
                    0.45
                }
                ranges::Vent::Spring | ranges::Vent::Steam => if v.site == 2 { 0.1 } else { 1.0 },
                ranges::Vent::Fissure => 0.5,
            };
            let heard = hiss / (1.0 + (d / (6.0 + v.size.min(30.0))).powi(2));
            if heard > springs.0 {
                springs = (heard, dir);
            }
            // (the steam's vent: the nearest hot pool, a spring's or a geyser's, before a steam vent or a fissure in the
            // rock beside it, which would have the spring's steam rise off the rock)
            let rank = d + if matches!(v.vent, ranges::Vent::Steam | ranges::Vent::Fissure) { 24.0 } else { 0.0 };
            if v.site != 2 && d < 80.0 && vent.is_none_or(|(n, _, _, _)| rank < n) {
                // (a tall column only off a geyser's pool or a big spring's; the rest have their haze alone)
                let column = match v.vent {
                    ranges::Vent::Geyser => true,
                    ranges::Vent::Spring => v.size >= env::COLUMN_POOL,
                    ranges::Vent::Steam | ranges::Vent::Fissure => false,
                };
                vent = Some((rank, [f64::from(v.x), f64::from(v.y), f64::from(v.z)], v.size, column));
            }
        }
        let surf = s.cliffs / (1.0 + (s.to_sea / 35.0).powi(2)) * (0.55 + 0.45 * e.wind_speed);
        let follow = |now: &mut f32, to: f32| *now += (to - *now) * k;
        let turn = |now: &mut [f32; 2], to: [f32; 2], w: f32| {
            if w > 0.01 {
                now[0] += (to[0] - now[0]) * k;
                now[1] += (to[1] - now[1]) * k;
            }
        };
        follow(&mut e.far_falls, fall.level.min(1.0));
        follow(&mut e.surf, surf.min(1.0));
        turn(&mut e.sea_dir, s.sea_dir, surf);
        follow(&mut e.springs, springs.0.min(1.0));
        turn(&mut e.springs_dir, springs.1, springs.0);
        // (a geyser's roar comes up in a second, not over several)
        e.geyser += (geyser.0.min(1.0) - e.geyser) * 0.35;
        turn(&mut e.geyser_dir, geyser.1, geyser.0);
        if let Some((_, at, size, column)) = vent {
            (e.vent, e.vent_size, e.vent_column) = (at, size, column);
        } else {
            (e.vent_size, e.vent_column) = (0.0, false);
        }
        // (the nearest volcano Ranges tells of, as far as its smoke is seen: its crater, and its lava if it is active)
        self.sensed_volcano = Some(s.volcanoes.iter().filter(|v| v.distance < motes::SMOKE_RADIUS).min_by(|a, b| a.distance.total_cmp(&b.distance)).map(|v| {
            let y = v.lava.map_or(v.rim - 1.5, |l| l - 0.1);
            ([f64::from(v.x), f64::from(y), f64::from(v.z)], 2.0 * v.crater, v.lava.is_some())
        }));
        follow(&mut e.ice, if s.on_ice { 1.0 } else { s.ice });
        follow(&mut e.exposure, s.exposure);
        follow(&mut e.arid, if s.aridity > 0.0 { (s.aridity / 0.3).clamp(0.0, 1.0) } else { 0.0 });
        follow(&mut e.salt, salt);
        follow(&mut e.still, s.still);
        self.near_sea = 1.0 / (1.0 + (s.to_sea / 300.0).powi(2));
        // (the sea in sight, for its swell and its whitecaps, and the way to it)
        follow(&mut e.sea, 1.0 / (1.0 + (s.to_sea / 60.0).powi(2)));
        if s.sea_dir != [0.0, 0.0] {
            e.sea_way = s.sea_dir;
        }

        // foam on the water: a stream's, the more of its water within reach and the rougher it runs; white water at
        // the foot of the map's nearest fall, by its drop; surf where the waves break on a shore, the more on a
        // cliffed coast and in a wind
        let (mut foam, reach) = (0.0f32, f64::from(motes::RADIUS));
        for (k, p) in s.flow.points.iter().enumerate() {
            let Some([_, _, rough]) = p else { continue };
            let (step, n) = (ranges::FLOW_STEP, ranges::FLOW_N);
            let (x, z) = (f64::from(s.flow.corner[0] + (k % n) as i32 * step), f64::from(s.flow.corner[1] + (k / n) as i32 * step));
            if (x - eye[0]).hypot(z - eye[2]) <= reach {
                // (a calm stream shows a little foam, a rough one a lot)
                foam += 0.2 + 0.8 * rough;
            }
        }
        follow(&mut e.foam, (foam / 10.0).min(1.0));
        let fall = s.falls.iter().map(|f| (f, from(f.x, f.y, f.z).1)).filter(|(_, d)| *d < 48.0).min_by(|a, b| a.1.total_cmp(&b.1));
        match fall {
            Some((f, _)) => {
                follow(&mut e.white, env::smoothstep(3.0, 25.0, f.drop) * (0.5 + 0.5 * (f.width / 6.0).min(1.0)));
                (e.fall_at, e.fall_width) = ([f64::from(f.x), f64::from(f.y), f64::from(f.z)], f.width.max(1.0));
            }
            None => {
                follow(&mut e.white, 0.0);
                e.fall_width = 0.0;
            }
        }
        let breakers = (0.3 + 0.7 * s.cliffs) / (1.0 + (s.to_sea / 24.0).powi(2)) * (0.45 + 0.55 * e.wind_speed.min(1.0));
        follow(&mut e.breakers, breakers.min(1.0));
        if !self.senses_heard.as_ref().is_some_and(|h| Arc::ptr_eq(h, &s)) {
            Arc::make_mut(&mut self.currents).hear(s.flow.corner, ranges::FLOW_STEP, ranges::FLOW_N, &s.flow.points);
            self.senses_heard = Some(s.clone());
        }
        self.senses = Some(s);
    }

    /// Reads what is round the player's head at `eye` into the env's slower parts: the canopy and the rock overhead,
    /// the leaves and the water within earshot.
    fn sense(&mut self, eye: [f64; 3]) {
        let Some(world) = &self.snapshot else { return };
        // (as the soundscape always heard it: `heard_classes_of`)
        let classes = &self.heard;
        let class_at = |pos: [i32; 3]| classes.get(world.block(pos).0 as usize).copied().unwrap_or(class::SOLID);
        let head = [eye[0].floor() as i32, eye[1].floor() as i32, eye[2].floor() as i32];
        let natural = &self.natural;
        let natural_at = |pos: [i32; 3]| natural.get(world.block(pos).0 as usize).copied().unwrap_or(false);
        // straight up from nine points round the head: leaves, a roof, or sky? And a roof, how much of the land's own
        // rock over it (a cave's) or none (a house's: its first block built): `cave::ray_cover`
        let (mut canopy, mut cover, mut weight) = (0.0f32, 0.0f32, 0.0f32);
        for dz in [-3, 0, 3] {
            for dx in [-3, 0, 3] {
                let (x, z) = (head[0] + dx, head[2] + dz);
                let top = world.section_top([x, z]).min(head[1] + 48);
                let w = if dx == 0 && dz == 0 { 3.0 } else { 1.0 };
                weight += w;
                let mut first = None;
                let mut rock = 0u32;
                for y in head[1] + 1..top {
                    let c = class_at([x, y, z]);
                    if first.is_none() {
                        if class::is_leaves(c) || c == class::LOG {
                            canopy += w;
                            break;
                        }
                        if c < class::SOLID {
                            continue;
                        }
                        first = Some(natural_at([x, y, z]));
                        if first == Some(false) {
                            break;
                        }
                    }
                    if c >= class::SOLID && natural_at([x, y, z]) {
                        rock += 1;
                        if rock >= cave::THICK {
                            break;
                        }
                    }
                }
                cover += w * cave::ray_cover(first == Some(true), rock);
            }
        }
        let (mut leaves, mut water, mut flowing, mut falling) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let mut toward = [0.0f32; 2];
        let centre = [head[0] >> 4, head[2] >> 4];
        // (the game's own water, as the waves see it, for the streams and falls the blocks show: rivers.rs)
        let mut cols = rivers::Columns::new([(centre[0] - 2) * 16, (centre[1] - 2) * 16], 80);
        let mut block_fall = rivers::Fall::default();
        // (water under a roof, a cave's, heard as much as the head is under the land: below)
        let (mut cave_water, mut cave_flowing, mut cave_toward) = (0.0f32, 0.0f32, [0.0f32; 2]);
        // (a copper cave's steam vents: their hiss, and the nearest few for the steam)
        let (mut hiss, mut hiss_toward, mut grates) = (0.0f32, [0.0f32; 2], Vec::<(f32, [f64; 3])>::new());
        for dz in -2..=2 {
            for dx in -2..=2 {
                let Some(info) = self.chunks.get(&[centre[0] + dx, centre[1] + dz]) else { continue };
                for (c, (&flags, &top)) in info.flags.iter().zip(&info.ground_top).enumerate() {
                    let k = ((dz + 2) * 16 + c as i32 / 16) as usize * 80 + ((dx + 2) * 16 + c as i32 % 16) as usize;
                    cols.water[k] = match (flags & scan::COLUMN_WATER != 0, flags & scan::COLUMN_FLOWING != 0) {
                        (false, _) => rivers::DRY,
                        (true, false) => rivers::STILL,
                        (true, true) => rivers::RUNNING,
                    };
                    cols.top[k] = top;
                }
                // (the game's own falls, Ranges' or a vanilla world's: running water falling under running water, the
                // loudest heard; the map's own are heard out of sight, `read_land`)
                if info.drop_count > 0 {
                    let from = [info.drop_center[0] - eye[0] as f32, info.drop_center[1] - eye[1] as f32, info.drop_center[2] - eye[2] as f32];
                    let d = (from[0] * from[0] + from[1] * from[1] + from[2] * from[2]).sqrt();
                    let flat = (from[0] * from[0] + from[2] * from[2]).sqrt().max(1e-3);
                    if let Some(f) = rivers::block_fall(info.drop_count, info.drop_tallest, d, [from[0] / flat, from[2] / flat]) {
                        if f.level > block_fall.level {
                            block_fall = f;
                        }
                    }
                }
                // (the middle of the chunk for its leaves, the middle of its water for its water)
                let middle = [(info.pos[0] * 16 + 8) as f32 - eye[0] as f32, (info.pos[1] * 16 + 8) as f32 - eye[2] as f32];
                let d = (middle[0] * middle[0] + middle[1] * middle[1]).sqrt();
                leaves += info.leaf_count as f32 / (1.0 + (d / 18.0) * (d / 18.0));
                if info.water_count + info.falling_count > 0 {
                    let from = [info.water_center[0] - eye[0] as f32, info.water_center[1] - eye[1] as f32, info.water_center[2] - eye[2] as f32];
                    let d = (from[0] * from[0] + from[1] * from[1] + from[2] * from[2]).sqrt();
                    let heard = env::heard(d);
                    let amount = info.water_count as f32 * heard;
                    water += amount;
                    flowing += info.flowing_count as f32 * heard;
                    falling += info.falling_count as f32 * heard;
                    let flat = (from[0] * from[0] + from[2] * from[2]).sqrt().max(0.001);
                    toward[0] += from[0] / flat * amount;
                    toward[1] += from[2] / flat * amount;
                }
                if info.cave_water_count > 0 {
                    let c = info.cave_water_center;
                    let from = [c[0] - eye[0] as f32, c[1] - eye[1] as f32, c[2] - eye[2] as f32];
                    let heard = env::heard((from[0] * from[0] + from[1] * from[1] + from[2] * from[2]).sqrt());
                    let amount = info.cave_water_count as f32 * heard;
                    cave_water += amount;
                    cave_flowing += info.cave_flowing_count as f32 * heard;
                    let flat = (from[0] * from[0] + from[2] * from[2]).sqrt().max(0.001);
                    cave_toward[0] += from[0] / flat * amount;
                    cave_toward[1] += from[2] / flat * amount;
                }
                for v in &info.vents {
                    let from = [v[0] as f32 + 0.5 - eye[0] as f32, v[1] as f32 + 1.0 - eye[1] as f32, v[2] as f32 + 0.5 - eye[2] as f32];
                    let d = (from[0] * from[0] + from[1] * from[1] + from[2] * from[2]).sqrt();
                    let heard = env::vent_heard(d);
                    hiss += heard;
                    let flat = (from[0] * from[0] + from[2] * from[2]).sqrt().max(0.001);
                    hiss_toward[0] += from[0] / flat * heard;
                    hiss_toward[1] += from[2] / flat * heard;
                    grates.push((d, [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]));
                }
            }
        }
        // how far under the land: the sky seen from the head over the land's tops round about (the scan's), as the
        // water in a cave is lit (`cave::cave`): deep in a cave 1, however high its roof (the rays straight up reach
        // only 48); by a skylight or a cave's mouth, less
        let chunks = &self.chunks;
        let land = |x: i32, z: i32| {
            let info = chunks.get(&[x >> 4, z >> 4])?;
            let top = info.sky_top[info.column(x, z)];
            (top != scan::NO_Y).then(|| f32::from(top) + 1.0)
        };
        // (the land's own tops for it: the ground's, not a tree's crown, which `land`'s sky_top is)
        let ground = |x: i32, z: i32| {
            let info = chunks.get(&[x >> 4, z >> 4])?;
            let top = info.ground_top[info.column(x, z)];
            (top != scan::NO_Y).then(|| f32::from(top) + 1.0)
        };
        // (and under only with the land's own rock thick over the head: never under trees or a roof, `underground`)
        // (what is round the head, near: the land's own rock, or someone's house, built of planks or logs, glass, a
        // door, a chest; rays out to the first thing each meets, leaves passed over)
        let (mut built, mut met) = (0u32, 0u32);
        for d in [-1i32, 0, 1].iter().flat_map(|&x| [-1i32, 0, 1].iter().flat_map(move |&y| [-1i32, 0, 1].map(move |z| [x, y, z]))) {
            if d == [0, 0, 0] {
                continue;
            }
            let n = f64::from(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            for step in 1..=12 {
                let t = f64::from(step) * 0.5 / n;
                let p = [(eye[0] + f64::from(d[0]) * t).floor() as i32, (eye[1] + f64::from(d[1]) * t).floor() as i32, (eye[2] + f64::from(d[2]) * t).floor() as i32];
                let c = class_at(p);
                if c == class::LOG || c >= class::SOLID {
                    met += 1;
                    built += u32::from(!(natural_at(p) || c == class::GRATE || c == class::MAGMA));
                    break;
                }
            }
        }
        let built = if met == 0 { 0.0 } else { built as f32 / met as f32 };
        let house = cave::house(built, cave::from_open(&ground, eye));
        let (under, enclosed) = cave::underground(cave::cave(&ground, eye), cover / weight, house);
        // (a cave's water, as much as the head is under the land: none heard through the land from its top)
        water += cave_water * under;
        flowing += cave_flowing * under;
        toward[0] += cave_toward[0] * under;
        toward[1] += cave_toward[1] * under;
        // (and a river under the rock the caves' senses tell of, its still water drawn running: `cave_river`)
        let (river, river_toward) = self.cave_river;
        water += river * under;
        flowing += river * under;
        toward[0] += river_toward[0] * under;
        toward[1] += river_toward[1] * under;
        // the space round the head, for the echo: rays through the blocks loaded (room.rs)
        let block_at = |p: [i32; 3]| world.loaded([p[0], p[2]]).then(|| class_at(p));
        let room = room::measure(&block_at, &land, eye);
        let k = 0.2;
        let e = &mut self.env;
        if e.room_size <= 0.0 {
            (e.room_size, e.room_open, e.room_hard) = (room.size, room.open, room.hard);
        }
        e.room_size += (room.size - e.room_size) * 0.5;
        e.room_open += (room.open - e.room_open) * 0.5;
        e.room_hard += (room.hard - e.room_hard) * 0.5;
        e.canopy += (canopy / weight - e.canopy) * k;
        // (going under, quickly, so the birds and the wind don't follow the player into a cave; coming out as slowly)
        let k_in = |now: f32, target: f32| if target > now { 0.5 } else { k };
        e.under += (under - e.under) * k_in(e.under, under);
        e.enclosed += (enclosed - e.enclosed) * k_in(e.enclosed, enclosed);
        e.trees += ((leaves / 1500.0).min(1.0) - e.trees) * k;
        e.water += ((water / 45.0).min(1.0) - e.water) * k;
        e.flowing += ((if water > 0.5 { (flowing / water).min(1.0) } else { 0.0 }) - e.flowing) * k;
        e.running += ((flowing / env::RUNNING).min(1.0) - e.running) * k;
        // (falling water: the soundscape's own, or the game's as the waves see it)
        e.falls += ((falling / 30.0).max(block_fall.level).min(1.0) - e.falls) * k;
        // (water all round is in no one direction: the pull toward it is how one-sided it is)
        let pull = (toward[0] * toward[0] + toward[1] * toward[1]).sqrt();
        let target = if water > 0.5 { [toward[0] / water.max(pull), toward[1] / water.max(pull)] } else { [0.0, 0.0] };
        e.water_dir[0] += (target[0] - e.water_dir[0]) * k;
        e.water_dir[1] += (target[1] - e.water_dir[1]) * k;
        e.submerged = class::is_water(class_at(head));
        e.grate_hiss += (hiss.min(1.0) - e.grate_hiss) * k;
        if hiss > 0.01 {
            let pull = (hiss_toward[0] * hiss_toward[0] + hiss_toward[1] * hiss_toward[1]).sqrt().max(1e-3);
            let to = [hiss_toward[0] / pull, hiss_toward[1] / pull];
            e.grate_dir[0] += (to[0] - e.grate_dir[0]) * k;
            e.grate_dir[1] += (to[1] - e.grate_dir[1]) * k;
        }
        grates.sort_by(|a, b| a.0.total_cmp(&b.0));
        e.grate_count = grates.len().min(4) as u8;
        for (slot, g) in e.grates.iter_mut().zip(&grates) {
            *slot = g.1;
        }
        // the streams the blocks show, heard where Ranges' map isn't read (`hear_water`); never on the coast, which
        // keeps the sound James approved (the sea is no river anyway: too wide)
        let coast = matches!(e.habitat.kind, habitat::Kind::Beach | habitat::Kind::Ocean);
        let eye = [eye[0] as f32, eye[1] as f32, eye[2] as f32];
        self.block_streams = if coast || self.map_streams.is_some() {
            rivers::Voices::default()
        } else {
            rivers::stream_voices(rivers::block_streams(&cols, eye))
        };
        self.block_fall = block_fall;
    }

    /// The streams heard into the env, each tick: Ranges' map's while it is read, else what the blocks show; and how
    /// big, how close and where the fall heard most is (the map's out of sight, or the blocks').
    fn hear_water(&mut self) {
        let k = 0.1;
        let voices = self.map_streams.unwrap_or(self.block_streams);
        let e = &mut self.env;
        e.hear_streams(&voices, k);
        let fall = if e.far_falls > e.falls { self.map_fall } else { self.block_fall };
        e.falls_big += (fall.size - e.falls_big) * k;
        e.falls_close += (fall.close - e.falls_close) * k;
        if fall.level > 0.01 {
            e.falls_dir[0] += (fall.dir[0] - e.falls_dir[0]) * k;
            e.falls_dir[1] += (fall.dir[1] - e.falls_dir[1]) * k;
        }
    }

    /// The undergrowth within reach of `feet`, for the renderer, when the land or the player has moved enough.
    fn plant(&mut self, feet: [f64; 3], settings: &Settings) {
        let here = [feet[0].floor() as i32, feet[1].floor() as i32, feet[2].floor() as i32];
        let moved = (0..3).map(|i| (here[i] - self.plants_anchor[i]).abs()).max().unwrap_or(0);
        if !self.plants_stale && moved < 6 {
            return;
        }
        self.plants_stale = false;
        self.plants_anchor = here;
        // (a little past where they are drawn, so a few steps don't show the edge before the next planting)
        let reach = settings.reach + 8.0;
        let mut plants = Vec::new();
        if settings.flora > 0.0 {
            for info in self.chunks.values() {
                // (chunks wholly out of reach)
                let middle = [(info.pos[0] * 16 + 8 - here[0]) as f32, (info.pos[1] * 16 + 8 - here[2]) as f32];
                if middle[0].abs() > reach + 12.0 || middle[1].abs() > reach + 12.0 {
                    continue;
                }
                for f in &info.flora {
                    let Some(layer) = self.layers[f.species as usize] else { continue };
                    if f.roll >= f.density * settings.flora {
                        continue;
                    }
                    let d = [(f.pos[0] - here[0]) as f32, (f.pos[1] - here[1]) as f32, (f.pos[2] - here[2]) as f32];
                    if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > reach * reach {
                        continue;
                    }
                    let species = &SPECIES[f.species as usize];
                    // four numbers of its own, 0 to 1, from the plant's seed
                    let n = |shift: u32| ((f.seed >> shift) & 255) as f32 / 255.0;
                    let tint = rgb(f.tint);
                    let ground = rgb(f.ground_tint);
                    let albedo = self.albedo[(f.ground as usize).min(Ground::COUNT - 1)];
                    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    plants.push(render::Plant {
                        at: [d[0] + 0.5 + (n(0) - 0.5) * 0.56, d[1], d[2] + 0.5 + (n(8) - 0.5) * 0.56, species.height * (1.0 + species.vary * (n(16) * 2.0 - 1.0))],
                        tint: [byte(tint[0]), byte(tint[1]), byte(tint[2]), byte(species.sway)],
                        ground: [byte(albedo[0] * ground[0]), byte(albedo[1] * ground[1]), byte(albedo[2] * ground[2]), 255],
                        more: [layer as f32, n(24) * std::f32::consts::PI, n(4), 0.0],
                    });
                }
            }
        }
        plants.truncate(MAX_PLANTS);
        self.plants_count = plants.len();
        self.plants_version += 1;
        if let Ok(mut frame) = render::FRAME.lock() {
            frame.plants = plants;
            frame.plants_version = self.plants_version;
            frame.anchor = here;
        }
    }

    /// Leaves let go in a gust, and drops fall from wet leaves after rain: vanilla's own particles, where the
    /// scan found leaves over open air.
    /// (With the wind in plants on, the leaves are the wind's own, wind.rs, and only the drops fall here.)
    fn shed(&mut self, host: &mut dyn Host, eye: [f64; 3], amount: f32, wind: bool) {
        let env = self.env;
        let gusts = if wind { 0.0 } else { env.wind_speed * env.gust * 1.4 * amount };
        let drops = if env.rain < 0.5 { env.wetness * 0.5 * amount } else { 0.0 };
        for (chance, drop) in [(gusts, false), (drops, true)] {
            if chance <= 0.0 || self.unit() >= chance {
                continue;
            }
            // one of the chunks round the player, then one of its leaves
            let pick = [(eye[0].floor() as i32 >> 4) + (self.unit() * 3.0) as i32 - 1, (eye[2].floor() as i32 >> 4) + (self.unit() * 3.0) as i32 - 1];
            let Some(info) = self.chunks.get(&pick).cloned() else { continue };
            if info.leaves.is_empty() {
                continue;
            }
            let (pos, tint) = info.leaves[(self.unit() * info.leaves.len() as f32) as usize % info.leaves.len()];
            let at = [f64::from(pos[0]) + f64::from(self.unit()), f64::from(pos[1]) + 0.92, f64::from(pos[2]) + f64::from(self.unit())];
            if (0..3).map(|i| (at[i] - eye[i]) * (at[i] - eye[i])).sum::<f64>() > 30.0 * 30.0 {
                continue;
            }
            if drop {
                host.add_particle(&ParticleOptions::simple(ParticleType::DrippingWater), at, [0.0; 3]);
            } else {
                let c = rgb(tint);
                let leaf = ParticleOptions { color: [c[0], c[1], c[2], 1.0], ..ParticleOptions::simple(ParticleType::TintedLeaves) };
                host.add_particle(&leaf, at, [0.0; 3]);
            }
        }
    }

    /// `/wilds waves status`: each step from the land to the picture, so what stops the waves shows (in the action bar,
    /// and in full in the log).
    fn waves_status(&self, settings: &Settings, host: &dyn Host) -> String {
        let ago = |at: Option<Instant>| at.map_or("never".to_owned(), |at| format!("{:.1}s ago", at.elapsed().as_secs_f32()));
        let player = render::FRAME.lock().map_or([0.0; 3], |f| f.player);
        let map = match (&self.water, self.water_built) {
            (Some(map), Some((at, took))) => format!(
                "map round {} {} (player {:.0} {:.0}): {}; made {} in {} ms; the scan holds {} chunks",
                map.origin[0] + water::SIDE as i32 / 2,
                map.origin[1] + water::SIDE as i32 / 2,
                player[0],
                player[2],
                water_columns(map, self.water_coverage),
                ago(Some(at)),
                took.as_millis(),
                self.chunks.len(),
            ),
            _ => "no map".to_owned(),
        };
        let making = match self.water_started.filter(|_| self.water_job.is_some()) {
            Some(at) => format!("making one for {:.1}s", at.elapsed().as_secs_f32()),
            None => "not making one".to_owned(),
        };
        let (under, wind) = render::FRAME.lock().map_or((false, 0.0), |f| (f.sea.under, f.sea.wind[2]));
        let drawing = match render::SEEN.lock() {
            Ok(seen) => {
                let made = match &seen.made {
                    None => "pipelines not made".to_owned(),
                    Some(Ok((format, true))) => format!("pipelines made ({format}), counted"),
                    Some(Ok((format, false))) => format!("pipelines made ({format}), not counted"),
                    Some(Err(error)) => format!("pipelines FAILED: {error}"),
                };
                let last = match seen.not_drawn {
                    None => "drawn last frame".to_owned(),
                    Some(why) => format!("not drawn last frame: {why}"),
                };
                let [sea, found, behind, river] = seen.counts.map(|c| u64::from(c) * 64);
                format!(
                    "{made}; hook {}; {last}; {} frames drawn, last {}; picture {}x{}, depth {}x{}; last count {}: sea ~{sea} px \
                     (game water found in depth under ~{found}), ~{behind} hidden behind, river ~{river} px; depth found {}",
                    ago(seen.hooked),
                    seen.frames,
                    ago(seen.drawn_at),
                    seen.size[0],
                    seen.size[1],
                    seen.depth_size[0],
                    seen.depth_size[1],
                    ago(seen.counted_at),
                    ago(seen.found_at),
                )
            }
            Err(_) => "drawing unknown".to_owned(),
        };
        let column = self.column_under(host, player);
        let full = format!(
            "Wilds waves {} (mod {}): {column}; {map}; {making}; wind {:.0}%, under water {under}; {drawing}",
            if settings.waves { "on" } else { "off" },
            if self.running { "running" } else { "resting" },
            wind * 100.0,
        );
        log::info!(target: "horizon_mod_wilds", "[mod wilds] {full}");
        full
    }

    /// The column under `at` (the player) as the water map reads it: the first block down that isn't air (its name,
    /// fluid, y, and class with the reason for it, and the mod's table's class if that differs), the ground the map
    /// takes from the column, and what the map made of it.
    fn column_under(&self, host: &dyn Host, at: [f64; 3]) -> String {
        let [x, z] = [at[0].floor() as i32, at[2].floor() as i32];
        let Ok(chunks) = host.client_chunks([x >> 4, z >> 4], [x >> 4, z >> 4]) else {
            return format!("column {x} {z} under the player: no client world");
        };
        if !chunks.loaded([x, z]) {
            return format!("column {x} {z} under the player: its chunk isn't loaded");
        }
        let states = host.block_states();
        let world = Snapshot(&chunks);
        let (bottom, mut y) = (scan::World::bottom(&world), scan::World::top(&world, [x, z]) - 1);
        while y >= bottom && states.get(chunks.block([x, y, z])).is_some_and(|f| f.air) {
            y -= 1;
        }
        let surface = if y < bottom {
            "all air".to_owned()
        } else {
            let id = chunks.block([x, y, z]);
            match states.get(id) {
                Some(f) => {
                    let kind = f.fluid.kind();
                    let water = matches!(kind, FluidKind::Water | FluidKind::FlowingWater).then(|| f.fluid.is_source());
                    let lava = matches!(kind, FluidKind::Lava | FluidKind::FlowingLava);
                    let (class, why) = scan::classify_why(&f.name, f.air, water, lava, f.collides);
                    let held = match self.classes.get(id.0 as usize) {
                        Some(&c) if c == class => String::new(),
                        Some(&c) => format!(" (the mod's table says {})", class::label(c)),
                        None => " (past the mod's table)".to_owned(),
                    };
                    format!(
                        "{} at y {y}, fluid {:?}{}, collides {}: {} because {why}{held}",
                        f.name,
                        kind,
                        if f.waterlogged { " (waterlogged)" } else { "" },
                        f.collides,
                        class::label(class),
                    )
                }
                None => format!("state {} at y {y}, past the game's states", id.0),
            }
        };
        let read = match scan::column_at(&world, &self.classes, [x, z]) {
            Some(r) => format!(
                "ground {} at y {}{}",
                class::label(r.ground),
                r.ground_top,
                r.bed.map_or(String::new(), |b| format!(" over a bed at y {b}"))
            ),
            None => "no ground".to_owned(),
        };
        let map = self.water.as_ref().and_then(|m| m.describe(x, z)).unwrap_or("off the map");
        format!("column {x} {z} under the player: top {surface}; read as {read}; on the map {map}")
    }

    fn status(&self, settings: &Settings) -> String {
        let e = &self.env;
        format!(
            "{:?}: wind {:.0}%, {} plants, {} motes, canopy {:.0}%, roof {:.0}%, water {:.0}%; sound {:.0}%, motes {}, undergrowth {}",
            e.habitat.kind,
            e.wind_speed * 100.0,
            self.plants_count,
            self.motes.len(),
            e.canopy * 100.0,
            e.enclosed * 100.0,
            e.water * 100.0,
            settings.volume * 100.0,
            amount(settings.motes).to_lowercase(),
            amount(settings.flora).to_lowercase(),
        )
    }
}

// ---- the hooks ------------------------------------------------------------------------------------------------------

impl Hooks for Wilds {
    fn render(&self) -> Option<&dyn RenderHooks> {
        Some(&self.renderer)
    }

    fn mods(&self, _host: &mut dyn Host, event: &mut ModsEvent<'_>) {
        event.mods.push(NativeMod {
            id: ID.to_owned(),
            title: format!("{NAME} {VERSION}"),
            description: "Living ambience: a soundscape made as it plays, undergrowth in the wind, and the small things in the air."
                .to_owned(),
            keys: Vec::new(),
        });
    }

    fn settings(&self, host: &mut dyn Host, event: &mut SettingsEvent<'_>) {
        if event.mod_id != ID {
            return;
        }
        let Ok(mut state) = self.state.lock() else { return };
        let s = state.settings(host);
        // (a native mod's page has buttons only, no slider: "Volume: N%   +" and "Volume   -", a tenth a click; the game's own
        // Ambient slider, under Music & Sounds, turns the wilds up and down too)
        event.buttons.extend([
            format!("Volume: {:.0}%   +", s.volume * 100.0),
            "Volume   -".to_owned(),
            format!("Motes: {}", amount(s.motes)),
            format!("Undergrowth: {}", amount(s.flora)),
            format!("Undergrowth reach: {:.0} blocks", s.reach),
            format!("Waves: {}", if s.waves { "On" } else { "Off" }),
            format!("Water look: {}", if s.look { "On" } else { "Off" }),
            format!("Wind in plants: {}", if s.wind { "On" } else { "Off" }),
            format!("Beach finds: {}", if s.beach { "On" } else { "Off" }),
        ]);
    }

    fn settings_click(&self, host: &mut dyn Host, event: &mut SettingsClickEvent<'_>) {
        if event.mod_id != ID {
            return;
        }
        let Ok(mut state) = self.state.lock() else { return };
        let mut s = state.settings(host);
        match event.button {
            0 => s.volume = step_sound(s.volume, 1.0),
            1 => s.volume = step_sound(s.volume, -1.0),
            2 => s.motes = next_amount(s.motes),
            3 => s.flora = next_amount(s.flora),
            4 => s.reach = if s.reach >= 80.0 { 32.0 } else { s.reach + 16.0 },
            5 => s.waves = !s.waves,
            6 => s.look = !s.look,
            7 => s.wind = !s.wind,
            8 => s.beach = !s.beach,
            _ => return,
        }
        s.save(host);
        state.settings = Some(s);
        state.plants_stale = true;
    }

    fn commands(&self, _host: &mut dyn Host, event: &mut CommandsEvent<'_>) {
        event.commands.push(COMMAND);
    }

    /// `/wilds`, `/wilds on|off`, `/wilds sound <0-100>`, `/wilds motes|undergrowth <0-200>`, `/wilds reach <16-96>`,
    /// `/wilds waves on|off|status`, `/wilds look on|off`, `/wilds wind on|off`, `/wilds beach on|off`.
    fn command(&self, host: &mut dyn Host, event: &mut CommandEvent<'_>) -> Flow {
        let mut words = event.command.trim_start_matches('/').split_whitespace();
        if words.next() != Some(COMMAND) || !host.window() {
            return Flow::Continue;
        }
        let Ok(mut state) = self.state.lock() else { return Flow::Continue };
        let mut s = state.settings(host);
        let (what, value) = (words.next(), words.next());
        let percent = value.and_then(|v| v.trim_end_matches('%').parse::<f32>().ok()).filter(|v| v.is_finite());
        let switch = match value {
            Some("on") => Some(true),
            Some("off") => Some(false),
            _ => None,
        };
        let answer = match (what, percent, switch) {
            (None | Some("status"), _, _) => state.status(&s),
            (Some("on"), _, _) => {
                s.on = true;
                "Wilds on".to_owned()
            }
            (Some("off"), _, _) => {
                s.on = false;
                "Wilds off".to_owned()
            }
            (Some("sound" | "volume"), Some(p), _) => {
                s.volume = (p / 100.0).clamp(0.0, 1.0);
                format!("Wilds sound {:.0}%", s.volume * 100.0)
            }
            (Some("motes"), Some(p), _) => {
                s.motes = (p / 100.0).clamp(0.0, 2.0);
                format!("Wilds motes {:.0}%", s.motes * 100.0)
            }
            (Some("undergrowth" | "flora"), Some(p), _) => {
                s.flora = (p / 100.0).clamp(0.0, scan::MAX_DENSITY);
                format!("Wilds undergrowth {:.0}%", s.flora * 100.0)
            }
            (Some("waves"), _, None) if value.is_none_or(|v| v == "status") => state.waves_status(&s, &*host),
            (Some("waves"), _, Some(on)) => {
                s.waves = on;
                format!("Wilds waves {}", if on { "on" } else { "off" })
            }
            (Some("look"), _, Some(on)) => {
                s.look = on;
                format!("Wilds water look {}", if on { "on" } else { "off" })
            }
            (Some("wind"), _, Some(on)) => {
                s.wind = on;
                format!("Wilds wind in plants {}", if on { "on" } else { "off" })
            }
            (Some("beach"), _, Some(on)) => {
                s.beach = on;
                format!("Wilds beach finds {}", if on { "on" } else { "off" })
            }
            (Some("reach"), Some(p), _) => {
                s.reach = p.clamp(16.0, 96.0);
                format!("Wilds undergrowth reach {:.0} blocks", s.reach)
            }
            _ => "/wilds [on|off|status] | sound <0-100> | motes|undergrowth <0-200> | reach <16-96> | waves on|off|status | look on|off | wind on|off | beach on|off".to_owned(),
        };
        if Some(s) != state.settings {
            s.save(host);
            state.settings = Some(s);
            state.plants_stale = true;
        }
        host.client_action_bar(Text::literal(answer), false);
        Flow::Cancel
    }

    fn tick(&self, host: &mut dyn Host, _event: &mut TickEvent) {
        if !host.window() {
            return;
        }
        let _watch = watch::enter(WHO, "the wilds' tick");
        let Ok(mut guard) = self.state.lock() else { return };
        let state = &mut *guard;
        let settings = state.settings(host);
        let (Some(player), true) = (host.player(), host.on(ID) && settings.on) else {
            state.rest();
            return;
        };
        if !state.running {
            state.running = true;
            state.plants_stale = true;
        }
        state.ticks += 1;
        state.read_resources(host);

        // the hour and the weather
        let clock = host.clock();
        let game_time = clock.map_or(0, |c| c.game_time);
        state.stopped = if game_time == state.game_time { state.stopped + 1 } else { 0 };
        state.game_time = game_time;
        let feet = [player.x, player.y, player.z];
        let eye = host.camera().map_or([feet[0], feet[1] + 1.62, feet[2]], |c| c.position);
        let block = [feet[0].floor() as i32, eye[1].floor() as i32, feet[2].floor() as i32];
        // flying: high over the ground (its top under the feet, as the scan read it) or fast
        let ground = state.chunks.get(&[block[0] >> 4, block[2] >> 4]).and_then(|info| {
            let top = info.sky_top[info.column(block[0], block[2])];
            (top != scan::NO_Y).then_some(i32::from(top))
        });
        // real flight only (flight.rs): an elytra by the eyes' height, creative flight by the motion; riding and
        // climbing never (looked for only while in the air, the riding every half second)
        let low_eyes = host.client_state().and_then(|c| c.eye_position).is_some_and(|e| e[1] - feet[1] < 0.8);
        let aloft = state.flight.floating() || state.flight.in_flight() || low_eyes;
        if !aloft {
            state.riding = false;
        } else if state.ticks % 10 == 0 {
            state.riding = riding(host, feet);
        }
        let held = aloft && (state.riding || climbing(host, feet));
        let teleported = state.flight.tick(feet, ground, flight::Cues { low_eyes, held });
        // the biome heard: a vote of the land round about every half second, held a few seconds before it changes
        // (a teleport, a new world: at once); the place's amounts glide to it
        if state.ticks % 10 == 1 || teleported || state.habitat_to.is_none() {
            let r = flight::ring(state.flight.height) as f64;
            // (deep in a cave, the cave's own biome where the player is: not the land's over its roof)
            let y = if state.env.under > 0.5 { block[1] } else { ground.map_or(block[1], |g| g.max(block[1] - 256)) };
            let mut samples = Vec::with_capacity(9);
            for k in 0..9 {
                let (dx, dz, w) = if k == 0 {
                    (0.0, 0.0, 2.0)
                } else {
                    let a = (k - 1) as f64 * std::f64::consts::FRAC_PI_4;
                    (a.cos() * r, a.sin() * r, 1.0)
                };
                let at = [(feet[0] + dx).floor() as i32, y, (feet[2] + dz).floor() as i32];
                if let Some(b) = host.biome(at) {
                    samples.push((b, w));
                }
            }
            // (deep in a cave, its biome's water colour, for the cave's water: render.rs `Frame::cave_tint`)
            state.cave_tint = if state.env.under > 0.5
                && let Some(b) = state.snapshot.as_ref().and_then(|w| w.biome(block))
                && let Some(biomes) = host.client_biomes()
            {
                let rgb = biomes.colors(b, [block[0], block[2]]).water;
                [(rgb >> 16 & 0xFF) as f32 / 255.0, (rgb >> 8 & 0xFF) as f32 / 255.0, (rgb & 0xFF) as f32 / 255.0, 1.0]
            } else {
                [0.0; 4]
            };
            let at_once = teleported || state.habitat_to.is_none();
            if let Some(name) = state.biomes.vote(&samples, 0.5, at_once) {
                let h = habitat::habitat(&name);
                if at_once {
                    state.env.habitat = h;
                }
                state.habitat_to = Some(h);
            }
        }
        if let Some(to) = state.habitat_to {
            flight::glide(&mut state.env.habitat, &to);
        }
        let sky = state.env.habitat.overworld();
        let (sun, dawn, dusk) = if sky { env::day_parts(clock.map_or(6000, |c| c.day_time)) } else { (0.0, 0.0, 0.0) };
        let (rain, thunder) = host.weather();
        // (in the pack, the sky's own weather: what falls here, and the storm)
        #[cfg(feature = "big_skies")]
        let weather = big_skies::weather();
        #[cfg(feature = "big_skies")]
        let (rain, thunder) = weather.as_ref().map_or((rain, thunder), |w| (w.rain * (1.0 - w.snow), w.storm));
        // (it doesn't rain on a desert, and what falls on the cold country is snow, which only hushes)
        let rain = match state.env.habitat.kind {
            habitat::Kind::Desert | habitat::Kind::Badlands | habitat::Kind::Savanna => 0.0,
            _ if state.env.habitat.temp < 0.15 => rain * 0.5,
            _ => rain,
        };
        let altitude = ((feet[1] as f32 - 90.0) / 130.0).clamp(0.0, 1.0);
        #[allow(unused_mut)]
        let (mut wind, mut speed, gust) = env::wind(game_time as f64 / 20.0, rain, thunder, altitude);
        // (in the pack, the wind the clouds move on; the gusts stay this mod's)
        #[cfg(feature = "big_skies")]
        if let Some(w) = &weather {
            (wind, speed) = env::sky_wind(w.wind, w.wind_speed, altitude, state.env.exposure);
        }
        // (the wind in plants blows as hard as Big Skies says; without it, as the game's weather says)
        #[cfg(feature = "big_skies")]
        {
            state.breeze.sky = weather.is_some();
        }
        let e = &mut state.env;
        (e.sun, e.dawn, e.dusk) = (sun, dawn, dusk);
        e.sun_dir = env::sun_dir(clock.map_or(6000, |c| c.day_time));
        e.rain += (rain - e.rain) * 0.05;
        e.thunder += (thunder - e.thunder) * 0.05;
        // wet at once in the rain, dry three minutes after it
        e.wetness = if e.rain > e.wetness { e.rain } else { (e.wetness - 1.0 / 3600.0).max(e.rain) };
        (e.wind, e.gust, e.altitude) = (wind, gust, altitude);
        (e.flight, e.aloft, e.airspeed) = (state.flight.flight, state.flight.aloft(), state.flight.airspeed());
        e.wind_speed = if sky { speed } else { 0.0 };
        #[cfg(feature = "ranges")]
        state.read_land(&*host, eye, game_time as f64 / 20.0);
        #[cfg(feature = "big_skies")]
        state.read_sky(weather.as_ref());

        // the land
        if state.ticks % LOOK_EVERY == 1 {
            state.look_at_the_land(host, block, settings.reach);
            state.sense(eye);
        }
        state.hear_water();
        state.plant(feet, &settings);
        if state.stopped == 0 {
            state.shed(host, eye, settings.motes.min(1.5), settings.wind);
        }

        // the sound
        if state.ticks % 100 == 1 {
            state.game_volume = game_volume(host);
        }
        let screen = host.client_state().map_or(NativeScreenKind::Playing, |c| c.screen);
        // (a paused game is silent; a screen over a running one only turns it down)
        let heard = match screen {
            _ if state.stopped > 10 => 0.0,
            NativeScreenKind::Playing | NativeScreenKind::Chat => 1.0,
            _ => 0.6,
        };
        let volume = settings.volume * soundscape::SOUND_SCALE * state.game_volume * heard;
        if volume > 0.0 && state.audio.is_none() {
            state.audio = Some(audio::Audio::start());
        }
        if let Some(audio) = &state.audio {
            audio.set(soundscape::scene(&state.env, volume, player.yaw));
        }
    }

    fn frame(&self, host: &mut dyn Host, event: &mut FrameEvent) {
        if !host.window() {
            return;
        }
        let _watch = watch::enter(WHO, "the wilds' frame");
        let Ok(mut guard) = self.state.lock() else { return };
        let state = &mut *guard;
        if !state.running {
            return;
        }
        let (Some(camera), Some(player), Some(settings)) = (host.camera(), host.player(), state.settings) else {
            state.rest();
            return;
        };
        // (a paused game holds still)
        let dt = if state.stopped > 10 { 0.0 } else { event.elapsed.as_secs_f32().min(0.1) };
        state.seconds += dt;
        // (the vents' bursts, by a clock of their own that never jumps: heard and seen, `env::vent_bursts`)
        state.env.clock += f64::from(dt);
        (state.env.vent_burst, state.env.vent_bursting) = env::vent_bursts(&state.env, camera.position);
        let wet = state.water.as_ref().is_some_and(|m| m.wet);
        (state.seconds, state.noise_anchor) =
            rebase_unseen(state.seconds, state.noise_anchor, state.water.as_ref().map(|m| m.origin), state.stopped > 10 || !wet);
        let (yaw, pitch) = (camera.yaw.to_radians(), camera.pitch.to_radians());
        let look = [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()];
        let land = Land {
            chunks: &state.chunks,
            #[cfg(feature = "ranges")]
            flow: Some(&*state.currents),
        };
        state.env.waves = settings.waves;
        // the wind in plants: the air the motes ride, and the leaves it tears off the trees
        let air = settings.wind.then(|| state.breeze.air(&state.env, dt, state.seconds));
        state.env.air = air;
        if let Some(air) = &air {
            state.breeze.step(dt, camera.position, air, settings.motes, state.chunks.values().map(|c| &**c), &land);
        } else if state.breeze.leaves.len() > 0 {
            state.breeze.clear();
        }
        // (a fall the water map shows near, the game's own falling water, where Ranges' map has none nearer: its spray,
        // its mist and its pool's boil as Ranges' falls have them)
        if let Some(map) = state.water.as_ref().filter(|_| settings.waves || settings.look) {
            let eye = camera.position;
            let from = |at: [f64; 3]| (at[0] - eye[0]).hypot(at[2] - eye[2]);
            let near = map
                .falls
                .iter()
                .filter(|f| f.drop >= 2.0)
                .map(|f| (f, from([f64::from(f.foot[0]), f64::from(f.foot[1]), f64::from(f.foot[2])])))
                .filter(|(_, d)| *d < 40.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((f, d)) = near
                && (state.env.fall_width <= 0.0 || d + 4.0 < from(state.env.fall_at))
            {
                state.env.fall_at = [f64::from(f.foot[0]), f64::from(f.foot[1]), f64::from(f.foot[2])];
                state.env.fall_width = f.width.max(1.0);
                state.env.white = env::fall_white(f.drop, f.width);
            }
        }
        // (a volcano's crater round the player, its smoke and embers the motes': the one Ranges tells of, or without
        // Ranges' senses, one found in the land, looked for every few seconds)
        state.volcano_age += event.elapsed.as_secs_f32().min(1.0);
        if let Some(sensed) = state.sensed_volcano {
            // (only an active one, and only once lava is seen in its crater in the land as loaded: looked for every
            // few seconds; an empty crater, or one whose chunks aren't loaded yet, has none, not even a wisp)
            let active = sensed.filter(|v| v.2);
            if state.volcano_age > 3.0 || active.map(|v| v.0) != state.volcano_checked {
                state.volcano_age = 0.0;
                state.volcano_checked = active.map(|v| v.0);
                state.volcano_lava = active.is_some_and(|(at, size, _)| volcano::lava_in(&land, at, 0.5 * size) == Some(true));
            }
            (state.env.volcano, state.env.volcano_size, state.env.volcano_active) = match active {
                Some((at, size, _)) if state.volcano_lava => (at, size, true),
                _ => ([0.0; 3], 0.0, false),
            };
        } else if state.volcano_age > 3.0 {
            state.volcano_age = 0.0;
            (state.env.volcano, state.env.volcano_size, state.env.volcano_active) =
                volcano::find(&land, camera.position).map_or(([0.0; 3], 0.0, false), |(at, size)| (at, size, true));
        }
        state.motes.step(dt, camera.position, look, &state.env, settings.motes, &land);
        // the water round the player, for the waves: made again, on a thread of its own, when the land has changed,
        // the player has gone a way or the wind has turned (not more than once a second, so a stream of new chunks
        // doesn't make it over and over)
        state.water_age += event.elapsed.as_secs_f32().min(1.0);
        let mut new_water = false;
        if let Some(job) = &state.water_job {
            match job.try_recv() {
                Ok((map, took, coverage)) => {
                    let (first, first_wet) = state.water_logged;
                    if !first || (!first_wet && map.wet) {
                        state.water_logged = (true, first_wet || map.wet);
                        log::info!(
                            target: "horizon_mod_wilds",
                            "[mod wilds] waves: the first map of the water here{} made in {} ms, round {} {}: {}",
                            if first { " with water on it" } else { "" },
                            took.as_millis(),
                            map.origin[0] + water::SIDE as i32 / 2,
                            map.origin[1] + water::SIDE as i32 / 2,
                            water_columns(&map, coverage),
                        );
                    }
                    state.water_coverage = coverage;
                    state.water_built = Some((Instant::now(), took));
                    state.water = Some(Arc::new(map));
                    state.water_version += 1;
                    state.water_job = None;
                    new_water = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => state.water_job = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        // (the map for the waves, and for the water's look: its depth, its tint, how it runs; and for the beach's
        // finds, which it makes, with the waves and the look both off too)
        if settings.waves || settings.look || settings.beach {
            let here = [player.x.floor() as i32, player.z.floor() as i32];
            let wind = state.env.wind;
            let moved = (here[0] - state.water_at[0]).abs().max((here[1] - state.water_at[1]).abs()) >= 12;
            let turned = wind[0] * state.water_wind[0] + wind[1] * state.water_wind[1] < 0.94;
            // (the client's chunks under it changed: chunks loaded since, or written to)
            let changed = || state.water_snapshot.as_ref().is_none_or(|s| !host.client_chunks_changed(s).is_empty());
            let due = state.water.is_none()
                || (state.water_age >= 1.0 && (state.water_stale || moved || turned || state.water_job.is_none() && changed()));
            // (not before the game's blocks are known: every column would read as solid)
            if due && state.water_job.is_none() && !state.classes.is_empty() {
                // the client's own chunks under the map, read on the thread column by column (Ranges' current with
                // them); without them, the scan's
                let margin = water::SIDE as i32 / 2 + 4;
                let snapshot = host
                    .client_chunks([(here[0] - margin) >> 4, (here[1] - margin) >> 4], [(here[0] + margin) >> 4, (here[1] + margin) >> 4])
                    .ok();
                let classes = state.classes.clone();
                let biomes = host.client_biomes();
                let reach = water::SIDE as i32 / 32 + 1;
                let chunks: HashMap<[i32; 2], Arc<ChunkInfo>> = if snapshot.is_some() {
                    HashMap::new()
                } else {
                    state
                        .chunks
                        .iter()
                        .filter(|(k, _)| (k[0] - (here[0] >> 4)).abs() <= reach && (k[1] - (here[1] >> 4)).abs() <= reach)
                        .map(|(k, v)| (*k, v.clone()))
                        .collect()
                };
                state.water_snapshot = snapshot.clone();
                #[cfg(feature = "ranges")]
                let currents = state.currents.clone();
                let (send, receive) = std::sync::mpsc::channel();
                let started = std::thread::Builder::new().name("wilds water".to_owned()).spawn(move || {
                    let started = Instant::now();
                    #[cfg(feature = "ranges")]
                    let flow = Some(&*currents);
                    let (map, coverage) = match &snapshot {
                        Some(snapshot) => {
                            let read = water::Read::new(&Snapshot(snapshot), &classes, here);
                            let shore = Shore {
                                read: &read,
                                chunks: snapshot,
                                biomes: biomes.as_ref(),
                                #[cfg(feature = "ranges")]
                                flow,
                            };
                            (water::WaterMap::build(&shore, here, wind), Some(read.coverage()))
                        }
                        None => {
                            let land = Land {
                                chunks: &chunks,
                                #[cfg(feature = "ranges")]
                                flow,
                            };
                            (water::WaterMap::build(&land, here, wind), None)
                        }
                    };
                    let _ = send.send((map, started.elapsed(), coverage));
                });
                if started.is_ok() {
                    state.water_job = Some(receive);
                    state.water_started = Some(Instant::now());
                    (state.water_at, state.water_wind, state.water_age, state.water_stale) = (here, wind, 0.0, false);
                }
            }
        } else if state.water.is_some() || state.water_job.is_some() {
            state.water = None;
            state.water_job = None;
            new_water = true;
        }
        // (and the water out to the render distance, coarsely, for the look past the map: made again when the player
        // has gone far enough that its snapped corner moves, or every few seconds while chunks under it change)
        state.far_age += event.elapsed.as_secs_f32().min(1.0);
        let mut new_far = false;
        if let Some(job) = &state.far_job {
            match job.try_recv() {
                Ok(far) => {
                    state.far = Some(Arc::new(far));
                    state.far_version += 1;
                    state.far_job = None;
                    new_far = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => state.far_job = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if settings.look {
            let here = [player.x.floor() as i32, player.z.floor() as i32];
            let origin = water::FarMap::origin_for(here);
            let changed = || state.far_snapshot.as_ref().is_none_or(|s| !host.client_chunks_changed(s).is_empty());
            let due = state.far_origin != Some(origin) || (state.far_age >= 4.0 && changed());
            if due && state.far_job.is_none() && !state.classes.is_empty() {
                let span = water::FAR_SIDE as i32 * water::FAR_CELL;
                let snapshot = host.client_chunks([origin[0] >> 4, origin[1] >> 4], [(origin[0] + span - 1) >> 4, (origin[1] + span - 1) >> 4]).ok();
                if let Some(snapshot) = snapshot {
                    state.far_snapshot = Some(snapshot.clone());
                    let classes = state.classes.clone();
                    let biomes = host.client_biomes();
                    let (send, receive) = std::sync::mpsc::channel();
                    let started = std::thread::Builder::new().name("wilds far water".to_owned()).spawn(move || {
                        let tint = |[x, y, z]: [i32; 3]| {
                            let biome = snapshot.biome([x, y, z])?;
                            let rgb = biomes.as_ref()?.colors(biome, [x, z]).water;
                            Some([(rgb >> 16 & 0xFF) as f32 / 255.0, (rgb >> 8 & 0xFF) as f32 / 255.0, (rgb & 0xFF) as f32 / 255.0])
                        };
                        let _ = send.send(water::FarMap::build(&Snapshot(&snapshot), &classes, here, &tint));
                    });
                    if started.is_ok() {
                        state.far_job = Some(receive);
                        (state.far_origin, state.far_age) = (Some(origin), 0.0);
                    }
                }
            }
        } else if state.far.is_some() || state.far_job.is_some() {
            state.far = None;
            state.far_job = None;
            state.far_origin = None;
            new_far = true;
        }
        // (and the slag round the player, in the overworld's caves: made again when the player has moved a few blocks,
        // or every two seconds while chunks under it change; none outside the overworld, none with the look off)
        state.slag_age += event.elapsed.as_secs_f32().min(1.0);
        let mut new_slag = false;
        if let Some(job) = &state.slag_job {
            match job.try_recv() {
                Ok(map) => {
                    state.slag = Some(Arc::new(map));
                    state.slag_version += 1;
                    state.slag_job = None;
                    new_slag = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => state.slag_job = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let overworld = state.habitat_to.as_ref().unwrap_or(&state.env.habitat).overworld();
        if settings.look && overworld && state.env.under > 0.3 {
            let here = [player.x.floor() as i32, (player.y + 1.62).floor() as i32, player.z.floor() as i32];
            let moved = state.slag_at.is_none_or(|a| (0..3).any(|i| (a[i] - here[i]).abs() >= 4));
            let changed = || state.slag_snapshot.as_ref().is_none_or(|s| !host.client_chunks_changed(s).is_empty());
            let due = moved || (state.slag_age >= 2.0 && changed());
            if due && state.slag_job.is_none() && !state.classes.is_empty() {
                let origin = slag::SlagMap::origin_for([here[0], here[2]]);
                let span = slag::SIDE as i32;
                let snapshot = host.client_chunks([origin[0] >> 4, origin[1] >> 4], [(origin[0] + span - 1) >> 4, (origin[1] + span - 1) >> 4]).ok();
                if let (Some(snapshot), Some(biomes)) = (snapshot, host.client_biomes()) {
                    state.slag_snapshot = Some(snapshot.clone());
                    let (classes, lava, rim) = (state.classes.clone(), state.lava.clone(), state.slag_rim.clone());
                    let (send, receive) = std::sync::mpsc::channel();
                    let started = std::thread::Builder::new().name("wilds slag".to_owned()).spawn(move || {
                        let slag_biome = |b: u16| biomes.name(NativeBiomeId(b)) == slag::BIOME;
                        let amount = |id: u32| lava.get(id as usize).copied().unwrap_or(0);
                        let rim = |id: u32| rim.get(id as usize).copied().unwrap_or(false);
                        let _ = send.send(slag::SlagMap::build(&Snapshot(&snapshot), &classes, &amount, &rim, &slag_biome, here));
                    });
                    if started.is_ok() {
                        state.slag_job = Some(receive);
                        (state.slag_at, state.slag_age) = (Some(here), 0.0);
                    }
                }
            }
        } else if state.slag.is_some() || state.slag_job.is_some() {
            state.slag = None;
            state.slag_job = None;
            state.slag_at = None;
            new_slag = true;
        }
        // (heard: the slag bubbling, from where it is)
        let (slag_heard, slag_way) = state.slag.as_ref().map_or((0.0, [0.0, 0.0]), |m| m.heard(camera.position));
        state.env.slag += (slag_heard - state.env.slag) * 0.1;
        if slag_heard > 0.01 {
            state.env.slag_dir = slag_way;
        }
        state.motes.draw(camera.position, &state.env, &mut state.drawn);
        if settings.wind {
            state.breeze.leaves.draw(camera.position, &mut state.drawn);
        }
        if settings.beach
            && let Some(map) = &state.water
        {
            beach::draw(&map.finds, camera.position, &mut state.drawn);
        }
        // (in fog the far motes fade into it)
        let fog = state.env.fog;
        if fog > 0.01 {
            for d in &mut state.drawn {
                let off = [d.pos[0] - camera.position[0], d.pos[1] - camera.position[1], d.pos[2] - camera.position[2]];
                let far = ((off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt() as f32 / motes::RADIUS).min(1.0);
                d.color[3] *= 1.0 - 0.7 * fog * far;
            }
        }
        let env = &state.env;
        if let Ok(mut frame) = render::FRAME.lock() {
            frame.on = true;
            std::mem::swap(&mut frame.motes, &mut state.drawn);
            frame.seconds = state.seconds;
            frame.noise_anchor = state.noise_anchor;
            frame.cave_tint = state.cave_tint;
            frame.wind = match &env.air {
                Some(air) => [air.dir[0], air.dir[1], air.strength, air.gust],
                None => [env.wind[0], env.wind[1], env.wind_speed, env.gust],
            };
            frame.breeze.on = env.air.is_some();
            frame.breeze.travel = state.breeze.travel;
            if frame.breeze.leaf_art.as_ref().map(|a| a.0) != state.breeze.art.as_ref().map(|a| a.0) {
                frame.breeze.leaf_art = state.breeze.art.clone();
            }
            frame.sun = [env.sun_dir[0], env.sun_dir[1], env.sun_dir[2], env.sun];
            frame.player = [player.x, player.y, player.z];
            // (and the undergrowth, nearer)
            frame.reach = settings.reach * (1.0 - 0.55 * env.fog.clamp(0.0, 1.0));
            // (the heat shimmer is off for now: James's call, 2026-11-29; render.rs keeps it for when it returns)
            frame.shimmer = 0.0;
            frame.waves = settings.waves;
            frame.look = settings.look;
            // (the water's drawing is the overworld's: by where the biome is going, at once on a portal's far side)
            frame.overworld = state.habitat_to.as_ref().unwrap_or(&env.habitat).overworld();
            if new_water {
                frame.water = state.water.clone();
                frame.water_version = state.water_version;
            }
            if new_far {
                frame.far = state.far.clone();
                frame.far_version = state.far_version;
            }
            if new_slag {
                frame.slag = state.slag.clone();
                frame.slag_version = state.slag_version;
            }
            // what moves the water: the wind and the storm (Big Skies', or the game's own weather), the sea near
            // (Ranges'), the fall near; and the camera under the water, where none is drawn
            let eye = camera.position;
            let under_by = state
                .water
                .as_ref()
                .and_then(|m| m.at(eye[0].floor() as i32, eye[2].floor() as i32))
                .filter(|(a, b)| (b[3] == water::kind::STILL || b[3] == water::kind::RUNNING) && (eye[1] as f32) < a[0] && (eye[1] as f32) > a[0] - 64.0)
                .map(|(a, _)| a[0] - eye[1] as f32);
            let under = under_by.is_some();
            let falling = if env.fall_width > 0.0 { env.white } else { 0.0 };
            frame.sea = render::Sea {
                wind: [env.wind[0], env.wind[1], env.wind_speed, (env.thunder + 0.4 * env.rain).min(1.0)],
                swell: env.sea,
                fall: [env.fall_at[0], env.fall_at[1], env.fall_at[2], f64::from(falling)],
                pool: env.fall_width * 0.6 + 1.0,
                under,
                under_by: under_by.unwrap_or(0.0),
                rain: env.rain * (1.0 - env.snow),
                cover: env.cover.max(env.rain * 0.9),
            };
        }
    }

    /// For a shader pack that wants them (`frame.mods[4]` and `[5]`; Big Skies writes 0 to 2): the wind (the way it
    /// blows x and z, how hard, the gust of the moment), and how wet the ground is, how much canopy and rock is
    /// overhead, and 1 (the wilds are here).
    fn shader_params(&self, _host: &dyn Host, event: &mut ShaderParamsEvent<'_>) {
        let Ok(state) = self.state.lock() else { return };
        if !state.running {
            return;
        }
        let e = &state.env;
        event.params[4] = [e.wind[0], e.wind[1], e.wind_speed, e.gust];
        event.params[5] = [e.wetness, e.canopy, e.enclosed, 1.0];
    }

    fn client_level_unload(&self, _host: &mut dyn Host, _event: &mut ClientLevelUnloadEvent<'_>) {
        if let Ok(mut state) = self.state.lock() {
            state.rest();
            state.forget();
        }
    }

    fn client_stopping(&self, _host: &dyn Host, _event: &mut ClientStoppingEvent) {
        if let Ok(mut state) = self.state.lock() {
            state.rest();
            state.audio = None;
        }
    }
}

#[cfg(test)]
mod rebase_tests {
    use super::rebase_unseen;

    #[test]
    fn the_waters_clock_and_patterns_are_taken_back_only_when_no_one_sees_them_jump() {
        // a first map: measured from the 1024 below its corner, as before
        assert_eq!(rebase_unseen(10.0, None, Some([1500, -30]), false), (10.0, Some([1024, -1024])));
        // past the hour and 1024 blocks on, with water in sight: nothing jumps
        assert_eq!(rebase_unseen(3700.0, Some([1024, -1024]), Some([2400, -30]), false), (3700.0, Some([1024, -1024])));
        // the same with none in sight: both taken back
        assert_eq!(rebase_unseen(3700.0, Some([1024, -1024]), Some([2400, -30]), true), (100.0, Some([2048, -1024])));
        // never unseen: taken back anyway before the numbers grow too coarse
        assert_eq!(rebase_unseen(14_400.5, Some([0, 0]), Some([8200, 0]), false), (0.5, Some([8192, 0])));
        // no map: the block kept
        assert_eq!(rebase_unseen(5.0, Some([0, 0]), None, true), (5.0, Some([0, 0])));
    }
}
