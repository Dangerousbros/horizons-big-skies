//! Horizon Rivers: the current of a Continents world's rivers.
//!
//! Minecraft's water is level, so a Continents river is a chain of still pools, one below the next. The map behind the
//! world knows which way each river runs and how fast (about 2 blocks a second on the big lowland rivers, up to 4 in
//! the mountains, slower at the banks), and gives it as the world's density functions `horizon:continents/current_x`
//! and `current_z`. A few times a second the mod asks the world for them where the player is (`world.read-density`);
//! while the player is at the water's surface it pushes them downstream (`world.push-player`, which pushes the boat a
//! player rides). The push only nudges: a boat drifts up to the river's speed in a few seconds, and can be paddled
//! against it.
//!
//! In a world without that map the answers are none and the mod does nothing.

use horizon_mod_sdk::{Mod, Registration, commands, game, world};

/// The density functions read, in tag order.
const FIELDS: [&str; 3] = ["horizon:continents/current_x", "horizon:continents/current_z", "horizon:continents/water_level"];
/// Ticks between reads where the player is.
const READ_EVERY: u64 = 4;
/// Ticks between reads where the world has no Continents map.
const IDLE_EVERY: u64 = 200;
/// The push a tick for a current of one block a second. A boat on water keeps about nine tenths of its speed a tick,
/// so a steady push p carries it at about 9p blocks a tick (measured: 0.02 a tick, 3.8 blocks a second).
const PUSH_PER_SPEED: f32 = 1.0 / 180.0;
/// How far below and above the water's surface the player's feet may be to be carried: a boat's rider sits a little
/// below it, a swimmer's feet hang lower.
const BELOW: f64 = 2.5;
const ABOVE: f64 = 0.6;
/// The water level where there is none.
const DRY: f32 = -9000.0;

struct Rivers {
    on: bool,
    /// How strong the current is, 1 as the map has it.
    strength: f32,
    ticks: u64,
    /// The latest answers: current x and z, blocks a second, and the water level, at the player's column.
    current: [f32; 2],
    level: Option<f32>,
    /// The column they were read at, and when.
    read_at: Option<(i32, i32)>,
    /// When the next read may go out; a world with no map is asked rarely.
    next_read: u64,
    /// Ticks this session the player was carried.
    carried: u64,
}

impl Rivers {
    fn read(&mut self, x: i32, y: i32, z: i32) {
        for (tag, name) in FIELDS.iter().enumerate() {
            world::read_density(tag as u32, name, &[(x, y, z)]);
        }
    }

    fn take_answers(&mut self) {
        let mut answered = false;
        let mut none = false;
        for answer in world::poll_density() {
            let v = answer.values.first().copied().flatten();
            match answer.tag {
                0 => self.current[0] = v.unwrap_or(0.0),
                1 => self.current[1] = v.unwrap_or(0.0),
                2 => {
                    answered = true;
                    none = v.is_none();
                    self.level = v.filter(|l| *l > DRY);
                }
                _ => {}
            }
        }
        if answered && none {
            // no Continents map here (another world, another dimension, a remote server)
            self.current = [0.0; 2];
            self.next_read = self.ticks + IDLE_EVERY;
        }
    }

    fn status(&self) -> String {
        if !self.on {
            return "The river current is off: /rivers on".to_owned();
        }
        let Some(level) = self.level else {
            return "No river here (the current runs in Continents worlds' rivers).".to_owned();
        };
        let speed = self.current[0].hypot(self.current[1]);
        if speed == 0.0 {
            return format!("Still water here, level y {level:.0}.");
        }
        let toward = compass(self.current[0], self.current[1]);
        format!(
            "The river runs {toward} here at {:.1} blocks a second (strength {:.1}), level y {level:.0}.",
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
            strength: 1.0,
            ticks: 0,
            current: [0.0; 2],
            level: None,
            read_at: None,
            next_read: 0,
            carried: 0,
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
            return;
        }
        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
        if self.ticks >= self.next_read {
            self.read(x, p.y.floor() as i32, z);
            self.read_at = Some((x, z));
            self.next_read = self.ticks + READ_EVERY;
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
                Ok(Some("The river current is on.".to_owned()))
            }
            "off" => {
                self.on = false;
                Ok(Some("The river current is off.".to_owned()))
            }
            "strength" => {
                let s = it
                    .next()
                    .and_then(|v| v.parse::<f32>().ok())
                    .filter(|v| v.is_finite() && (0.0..=3.0).contains(v))
                    .ok_or("/rivers strength 0 to 3 (1 is the map's own speed)")?;
                self.strength = s;
                Ok(Some(format!("River current strength {s:.1}.")))
            }
            "stats" => Ok(Some(format!("Carried {} ticks this session.", self.carried))),
            _ => Err("/rivers [status | on | off | strength S]".to_owned()),
        }
    }
}

horizon_mod_sdk::export_mod!(Rivers);
