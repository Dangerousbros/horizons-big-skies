//! Horizon Rivers: rivers that run.
//!
//! Minecraft's water is level. In a Continents world a river is a chain of still pools, one below the next, and the
//! map behind the world knows which way each river runs and how fast (about 2 blocks a second on the big lowland
//! rivers, up to 4 in the mountains, slower at the banks): the world's density functions
//! `horizon:continents/current_x` and `current_z`, read with `world.read-density`. Anywhere else (vanilla's
//! terrain, Ranges) the rivers are level with the sea, and the mod works out which way each one runs from the
//! biomes round it: toward the sea, along the river (`seaward`).
//!
//! While the player is at a river's surface, swimming or in a boat, the mod pushes them downstream
//! (`world.push-player`, which pushes the boat a player rides). The push only nudges: a boat drifts up to the
//! river's speed in a few seconds, and can be paddled against it. The current round the player also goes to the
//! game (`render.set-water-flow`), which draws the rivers' still water as flowing water heading downstream.

mod seaward;

use horizon_mod_sdk::{Mod, Registration, commands, game, render, storage, world};
use seaward::{LOCAL, LOCAL_STEP, Seaward};

/// The density functions read, in tag order.
const FIELDS: [&str; 3] = ["horizon:continents/current_x", "horizon:continents/current_z", "horizon:continents/water_level"];
/// Tags of the Continents current map's reads (x, z), and of the water surface's (seaward).
const TAG_MAP_X: u32 = 5;
const TAG_MAP_Z: u32 = 6;
const TAG_SURFACE: u32 = 20;
const TAG_FLOOR: u32 = 21;
/// Ticks between reads where the player is.
const READ_EVERY: u64 = 4;
/// The push a tick for a current of one block a second. A boat on water keeps about nine tenths of its speed a tick,
/// so a steady push p carries it at about 9p blocks a tick (measured: 0.02 a tick, 3.8 blocks a second).
const PUSH_PER_SPEED: f32 = 1.0 / 180.0;
/// How far below and above the water's surface the player's feet may be to be carried: a boat's rider sits a little
/// below it, a swimmer's feet hang lower.
const BELOW: f64 = 2.5;
const ABOVE: f64 = 0.6;
/// The water level where there is none.
const DRY: f32 = -9000.0;

/// Where the current comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Source {
    /// Not known yet: the first Continents read is out.
    Asking,
    /// A Continents world's map.
    Continents,
    /// Toward the sea, from the biomes.
    Seaward,
}

struct Rivers {
    on: bool,
    /// How strong the current is, 1 as the map (or the sea) has it.
    strength: f32,
    ticks: u64,
    source: Source,
    /// The latest answers: current x and z, blocks a second, and the water level, at the player's column.
    current: [f32; 2],
    level: Option<f32>,
    /// The column they were read at.
    read_at: Option<(i32, i32)>,
    /// When the next read may go out.
    next_read: u64,
    /// Ticks this session the player was carried.
    carried: u64,
    sea: Seaward,
    /// Seaward's water surface reads at the player's column: world surface and ocean floor.
    surface: [Option<i32>; 2],
    /// The Continents current map round the player: its corner, and the x and z answers as they come.
    map_at: Option<(i32, i32)>,
    map_asked: Option<(i32, i32)>,
    map: [Option<Vec<f32>>; 2],
    /// A flow map was given to the game.
    drawing: bool,
}

impl Rivers {
    fn read_continents(&mut self, x: i32, y: i32, z: i32) {
        for (tag, name) in FIELDS.iter().enumerate() {
            world::read_density(tag as u32, name, &[(x, y, z)]);
        }
    }

    fn take_answers(&mut self) {
        for answer in world::poll_density() {
            let v = answer.values.first().copied().flatten();
            match answer.tag {
                0 => self.current[0] = v.unwrap_or(0.0),
                1 => self.current[1] = v.unwrap_or(0.0),
                2 => {
                    if v.is_none() {
                        // no Continents map here: the sea shows the way
                        if self.source != Source::Seaward {
                            self.source = Source::Seaward;
                            self.current = [0.0; 2];
                            self.level = None;
                        }
                    } else {
                        self.source = Source::Continents;
                        self.level = v.filter(|l| *l > DRY);
                    }
                }
                TAG_MAP_X | TAG_MAP_Z => {
                    let k = (answer.tag - TAG_MAP_X) as usize;
                    self.map[k] = Some(answer.values.iter().map(|v| v.unwrap_or(0.0)).collect());
                    if let (Some(xs), Some(zs), Some(at)) = (&self.map[0], &self.map[1], self.map_asked) {
                        let flow: Vec<f32> = xs.iter().zip(zs).flat_map(|(x, z)| [*x, *z]).collect();
                        if self.on {
                            render::set_water_flow(at.0, at.1, LOCAL_STEP as u32, LOCAL as u32, &flow);
                            self.drawing = true;
                        }
                        self.map_at = Some(at);
                        self.map = [None, None];
                        self.map_asked = None;
                    }
                }
                _ => {}
            }
        }
        if self.source == Source::Seaward {
            for answer in world::poll_climate() {
                self.sea.answer(answer.tag, &answer.biomes, &answer.columns);
            }
            self.sea.work();
            for answer in world::poll_surface_heights() {
                let k = match answer.tag {
                    TAG_SURFACE => 0,
                    TAG_FLOOR => 1,
                    _ => continue,
                };
                self.surface[k] = answer.heights.first().copied().flatten();
            }
            // the water's surface where the surface is water: the top of the last water block
            self.level = match self.surface {
                [Some(top), Some(floor)] if top > floor => Some(top as f32 - 0.11),
                _ => None,
            };
        }
    }

    /// Seaward: the current where the player is, and the flow map for the game when it changed.
    fn seaward(&mut self, x: f64, z: f64) {
        let Some(current) = self.sea.current.as_ref() else {
            self.current = [0.0; 2];
            return;
        };
        self.current = current.at(x, z).unwrap_or([0.0; 2]);
        if std::mem::take(&mut self.sea.changed) && self.on {
            let flow: Vec<f32> = current.flow.iter().flat_map(|v| *v).collect();
            render::set_water_flow(current.origin.0, current.origin.1, LOCAL_STEP as u32, LOCAL as u32, &flow);
            self.drawing = true;
        }
    }

    /// Continents: the current map round the player, read again once they have moved on.
    fn continents_map(&mut self, x: f64, z: f64) {
        if self.map_asked.is_some() {
            return;
        }
        let half = LOCAL * LOCAL_STEP / 2;
        let corner = |v: f64| (v / f64::from(LOCAL_STEP)).round() as i32 * LOCAL_STEP - half;
        let (cx, cz) = (corner(x), corner(z));
        if self.map_at.is_some_and(|(mx, mz)| (mx - cx).abs() < 64 && (mz - cz).abs() < 64) {
            return;
        }
        let cells: Vec<(i32, i32, i32)> = (0..LOCAL)
            .flat_map(|j| (0..LOCAL).map(move |i| (cx + i * LOCAL_STEP + LOCAL_STEP / 2, 64, cz + j * LOCAL_STEP + LOCAL_STEP / 2)))
            .collect();
        world::read_density(TAG_MAP_X, FIELDS[0], &cells);
        world::read_density(TAG_MAP_Z, FIELDS[1], &cells);
        self.map_asked = Some((cx, cz));
    }

    fn stop_drawing(&mut self) {
        if self.drawing {
            render::clear_water_flow();
            self.drawing = false;
        }
    }

    fn status(&self) -> String {
        if !self.on {
            return "The river current is off: /rivers on".to_owned();
        }
        let Some(level) = self.level else {
            return match self.source {
                Source::Seaward if self.sea.inland => "No water here, and no sea within 8 km for rivers to run to.".to_owned(),
                _ => "No water here.".to_owned(),
            };
        };
        let speed = self.current[0].hypot(self.current[1]);
        if speed < 0.05 {
            return format!("Still water here, level y {level:.0}.");
        }
        let toward = compass(self.current[0], self.current[1]);
        let to_sea = match (self.source, self.read_at) {
            (Source::Seaward, Some((x, z))) => self
                .sea
                .sea_distance(f64::from(x), f64::from(z))
                .map(|d| format!(", toward the sea (about {:.1} km by river)", d / 1000.0))
                .unwrap_or_default(),
            _ => String::new(),
        };
        format!(
            "The river runs {toward} here at {:.1} blocks a second (strength {:.1}){to_sea}, level y {level:.0}.",
            speed * self.strength,
            self.strength
        )
    }
}

/// The compass direction of a horizontal vector (z is south).
fn compass(x: f32, z: f32) -> &'static str {
    const NAMES: [&str; 8] = ["east", "southeast", "south", "southwest", "west", "northwest", "north", "northeast"];
    let a = z.atan2(x).to_degrees().rem_euclid(360.0);
    NAMES[((a + 22.5) / 45.0) as usize % 8]
}

impl Mod for Rivers {
    fn init() -> Result<(Self, Registration), String> {
        let m = Rivers {
            on: true,
            // kept by `/rivers strength` and its button (Options > Mods)
            strength: storage::get("strength")
                .and_then(|b| String::from_utf8(b).ok())
                .and_then(|t| t.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && (0.0..=3.0).contains(v))
                .unwrap_or(1.0),
            ticks: 0,
            source: Source::Asking,
            current: [0.0; 2],
            level: None,
            read_at: None,
            next_read: 0,
            carried: 0,
            sea: Seaward::default(),
            surface: [None; 2],
            map_at: None,
            map_asked: None,
            map: [None, None],
            drawing: false,
        };
        commands::usage("rivers", &["status", "on", "off", "strength <0-3>", "stats"].map(String::from));
        Ok((m, Registration::new().command("rivers").on_tick()))
    }

    fn tick(&mut self, _tick: u64) {
        self.ticks += 1;
        self.take_answers();
        let Some(p) = game::get_player() else { return };
        if p.dimension != "minecraft:overworld" {
            self.level = None;
            self.stop_drawing();
            self.sea.forget();
            self.map_at = None;
            return;
        }
        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
        if self.ticks >= self.next_read {
            match self.source {
                Source::Seaward => {
                    world::surface_height(TAG_SURFACE, &[(x, z)], world::Heightmap::WorldSurface);
                    world::surface_height(TAG_FLOOR, &[(x, z)], world::Heightmap::OceanFloor);
                }
                _ => self.read_continents(x, p.y.floor() as i32, z),
            }
            self.read_at = Some((x, z));
            self.next_read = self.ticks + READ_EVERY;
        }
        match self.source {
            Source::Seaward => {
                self.sea.ask(p.x, p.z, &mut |tag, cols| world::read_climate(tag, cols));
                self.seaward(p.x, p.z);
            }
            Source::Continents => self.continents_map(p.x, p.z),
            Source::Asking => {}
        }
        if !self.on {
            return;
        }
        // only where the answers are for (or next to) the player's column: a teleport waits for its own
        let near = self.read_at.is_some_and(|(rx, rz)| (rx - x).abs() <= 2 && (rz - z).abs() <= 2);
        let Some(level) = self.level.filter(|_| near) else { return };
        let level = f64::from(level);
        if p.y < level - BELOW || p.y > level + ABOVE {
            return;
        }
        let k = PUSH_PER_SPEED * self.strength;
        let (px, pz) = (self.current[0] * k, self.current[1] * k);
        if px != 0.0 || pz != 0.0 {
            world::push_player(px, 0.0, pz);
            self.carried += 1;
        }
    }

    fn command(&mut self, _name: &str, args: &str) -> Result<Option<String>, String> {
        let mut it = args.split_whitespace();
        match it.next().unwrap_or("status") {
            "status" | "here" => Ok(Some(self.status())),
            "on" => {
                self.on = true;
                // the flow map goes to the game again
                self.sea.changed = self.sea.current.is_some();
                self.map_at = None;
                Ok(Some("The river current is on.".to_owned()))
            }
            "off" => {
                self.on = false;
                self.stop_drawing();
                Ok(Some("The river current is off.".to_owned()))
            }
            "strength" => {
                let s = it
                    .next()
                    .and_then(|v| v.parse::<f32>().ok())
                    .filter(|v| v.is_finite() && (0.0..=3.0).contains(v))
                    .ok_or("/rivers strength 0 to 3 (1 is the river's own speed)")?;
                self.strength = s;
                let _ = storage::set("strength", s.to_string().as_bytes());
                Ok(Some(format!("River current strength {s:.1}.")))
            }
            // what Options > Mods' button shows (glue.rs `settings`)
            "state" => Ok(Some(format!("strength={}", self.strength))),
            "stats" => Ok(Some(format!(
                "Carried {} ticks this session; current from {:?}.",
                self.carried, self.source
            ))),
            _ => Err("/rivers [status | on | off | strength S]".to_owned()),
        }
    }
}

horizon_mod_sdk::export_mod!(Rivers);
