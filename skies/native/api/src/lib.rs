//! The face Big Skies shows the other mods of the pack (docs/modpack-synergy.md).
//!
//! - [`weather`]: the weather where the player is, as the sky has it (the wind, what falls, the storm, the fog, the
//!   thunder lately heard), for Horizon Wilds' soundscape and wind. A mod that wants it names `big_skies` in its
//!   bundle's `[dependencies]` (optional) and calls it under `#[cfg(feature = "big_skies")]`.
//! - With Ranges installed (its `[api]`, an optional dependency here), each tick on the window hands the sky the land:
//!   the grids the mod asks for (its climate's cells and the valley floors round the player), the geothermal vents
//!   with each geyser's eruption as the game's own geyser block plays it, and the map's waterfalls (the SDK's `world::put_land`; the mod
//!   reads them in land.rs).
//!
//! Nothing here blocks: Ranges reads its map on a thread of its own and hands back the newest answer.
use horizon_client::game::skies_glue::sdk::world as sky;
use horizon_client::mod_api::{Hooks, Host, TickEvent};
use std::sync::Mutex;

pub use sky::{Heard, Weather};

/// The weather where the player is, as Big Skies last had it (None while it is off, or before it has started).
pub fn weather() -> Option<Weather> {
    sky::weather()
}

pub fn hooks() -> Box<dyn Hooks> {
    // the server half's climate answer reads Ranges' map only where it is built (no tile built on the server thread)
    #[cfg(feature = "ranges")]
    let _ = horizon_client::game::skies_glue::READ_BUILT.set(ranges::read_built);
    log::info!(
        target: "horizon_mod_big_skies",
        "[mod big_skies] the pack's face is on: the weather for Horizon Wilds (with Ranges' land: {})",
        if cfg!(feature = "ranges") { "yes" } else { "no" }
    );
    Box::new(Skies { bridge: Mutex::new(Bridge::default()) })
}

struct Skies {
    bridge: Mutex<Bridge>,
}

/// What was last handed over, so the grids are counted as changed only when they are.
#[derive(Default)]
struct Bridge {
    #[cfg(feature = "ranges")]
    climate: Option<std::sync::Arc<ranges::Cells>>,
    #[cfg(feature = "ranges")]
    floors: Option<std::sync::Arc<ranges::Cells>>,
    /// Land has been put in (and should be taken out when the world is not Ranges').
    put: bool,
}

impl Hooks for Skies {
    fn tick(&self, host: &mut dyn Host, _event: &mut TickEvent) {
        if !host.window() {
            return;
        }
        #[cfg(feature = "ranges")]
        let _watch = ranges::watch::enter("ranges", "the sky's bridge to Ranges");
        let Ok(mut bridge) = self.bridge.lock() else { return };
        bridge.feed(host);
    }
}

/// For the pack's own test (tools/modpack/tests): one window tick of the bridge, as `Hooks::tick` runs it (the
/// trait's event can't be made outside the game). The game never calls it.
#[doc(hidden)]
pub fn __feed(host: &mut dyn Host) {
    static BRIDGE: Mutex<Option<Bridge>> = Mutex::new(None);
    let mut b = BRIDGE.lock().unwrap_or_else(|e| e.into_inner());
    b.get_or_insert_with(Bridge::default).feed(host);
}

impl Bridge {
    #[cfg(not(feature = "ranges"))]
    fn feed(&mut self, _host: &mut dyn Host) {
        let _ = self.put;
    }

    #[cfg(feature = "ranges")]
    fn feed(&mut self, host: &mut dyn Host) {
        use std::sync::Arc;
        let player = host.player().filter(|p| p.dimension == "minecraft:overworld");
        let (Some(player), Some(_)) = (player, ranges::seed()) else {
            if self.put {
                // not a Continents world (or not in its overworld): the sky goes back to the biomes'
                *self = Bridge::default();
                sky::put_land(|l| {
                    let grids = l.grids + 1;
                    *l = sky::Land { grids, ..Default::default() };
                });
            }
            return;
        };
        let seconds = host.clock().map_or(0, |c| c.game_time) as f64 / 20.0;
        let (climate_ask, floors_ask) = sky::land_asks();
        let read = |key: u32, ask: Option<sky::LandAsk>| {
            let a = ask?;
            let half = f64::from(a.size) * a.n as f64 / 2.0;
            let grid = ranges::Grid {
                corner: a.corner,
                size: a.size,
                n: a.n,
                lattice: a.lattice,
                centre: [f64::from(a.corner[0]) + half, f64::from(a.corner[1]) + half],
                reach: a.reach,
            };
            ranges::cells(key, grid)
        };
        let climate = read(1, climate_ask);
        let floors = read(2, floors_ask);
        let same = |a: &Option<Arc<ranges::Cells>>, b: &Option<Arc<ranges::Cells>>| match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let fresh_climate = !same(&climate, &self.climate);
        let fresh_floors = !same(&floors, &self.floors);
        self.climate = climate.clone();
        self.floors = floors.clone();
        let senses = ranges::senses(player.x, player.z);
        self.put = true;
        sky::put_land(|l| {
            if fresh_climate {
                l.climate = climate.as_deref().map(|c| Arc::new(grid_of(c)));
            }
            if fresh_floors {
                l.floors = floors.as_deref().map(|c| Arc::new(grid_of(c)));
            }
            if fresh_climate || fresh_floors {
                l.grids += 1;
            }
            let Some(s) = senses else { return };
            l.here = Some(sky::LandHere {
                x: f64::from(s.x),
                z: f64::from(s.z),
                ground: s.ground,
                temperature: s.temperature,
                wetness: s.wetness,
                aridity: s.aridity,
                snow_line: s.snow_line,
                ice: s.ice,
                on_ice: s.on_ice,
                exposure: s.exposure,
                trough: s.trough,
                to_sea: s.to_sea,
                cliffs: s.cliffs,
                still: s.still,
            });
            l.vents = s
                .vents
                .iter()
                .map(|v| {
                    let kind = match v.vent {
                        ranges::Vent::Spring => 0,
                        ranges::Vent::Geyser => 1,
                        ranges::Vent::Steam => 2,
                        ranges::Vent::Fissure => 3,
                    };
                    let strength = if kind == 1 { ranges::geyser(&*host, v, seconds) } else { 1.0 };
                    sky::LandVent { x: v.x, y: v.y, z: v.z, kind, site: v.site, size: v.size, strength }
                })
                .collect();
            l.falls = s
                .falls
                .iter()
                .map(|f| sky::LandFall { x: f.x, y: f.y, z: f.z, drop: f.drop, width: f.width })
                .collect();
        });
    }
}

#[cfg(feature = "ranges")]
fn grid_of(c: &ranges::Cells) -> sky::LandGrid {
    sky::LandGrid {
        corner: c.grid.corner,
        size: c.grid.size,
        n: c.grid.n,
        cells: c
            .cells
            .iter()
            .map(|c| {
                c.map(|c| sky::LandCell {
                    low: c.low,
                    mean: c.mean,
                    high: c.high,
                    sea: c.sea,
                    water: c.water,
                    temperature: c.temperature,
                    wetness: c.wetness,
                    snow_line: c.snow_line,
                    arid: c.arid,
                })
            })
            .collect(),
    }
}
