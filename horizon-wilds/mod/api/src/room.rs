//! The space round the listener, for the echo (synth.rs `Reverb`): how big, how open to the sky, how hard its walls.
//!
//! James (the caves' playtest): "a general reverb ... corresponding to the size of the cavern". Rays from the head in
//! every direction through the blocks loaded, each to the first thing it meets: the further they go, the bigger the
//! space; the more that never meet anything, the more open (out on the land most go up into the sky and are lost); and
//! what they meet, rock and ice ringing, earth, moss, sand, snow and leaves soaking it up. Worked out twice a second
//! (`State::sense`), a couple of thousand block lookups.

use crate::scan::class;

/// The space round the listener.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// The mean free path (blocks): how far a sound goes, wall to wall. A tunnel 2 or 3, a cave's hall 10, a great
    /// cavern 25 and more.
    pub size: f32,
    /// The share of rays that met nothing (0 a closed room, about 0.5 out on open land: the sky).
    pub open: f32,
    /// What the walls are: 1 all rock and ice (ringing), 0 all earth, moss, snow, leaves (soaking it up).
    pub hard: f32,
}

impl Default for Room {
    /// Out on the land.
    fn default() -> Self {
        Room { size: 8.0, open: 0.6, hard: 0.5 }
    }
}

/// How far a ray looks (blocks): past it, the space is open.
pub const REACH: f32 = 48.0;
/// Rays, spread evenly over the sphere.
const RAYS: usize = 40;
/// The step along a ray (blocks): fine enough not to pass through a wall one block thick diagonally.
const STEP: f32 = 0.5;

fn directions() -> [[f32; 3]; RAYS] {
    // (a Fibonacci sphere: even, no pole crowded)
    let golden = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
    std::array::from_fn(|i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / RAYS as f32;
        let r = (1.0 - y * y).sqrt();
        let a = golden * i as f32;
        [r * a.cos(), y, r * a.sin()]
    })
}

/// What a class does to sound: `None` lets it through (air, plants, flowers), else how hard it is (1 rings, 0 soaks).
fn wall(c: u8) -> Option<f32> {
    match c {
        class::AIR | class::PLANT | class::FLOWER => None,
        // (water's surface rings; lava's too)
        class::WATER | class::FLOWING | class::LAVA => Some(0.9),
        c if class::is_leaves(c) => Some(0.0),
        class::LOG => Some(0.5),
        class::SOLID => Some(1.0),
        c if c >= class::GROUND => {
            use crate::habitat::Ground;
            match Ground::from_index(c - class::GROUND) {
                Ground::Stone | Ground::Gravel => Some(0.85),
                Ground::Sand | Ground::RedSand => Some(0.35),
                Ground::Snow => Some(0.1),
                _ => Some(0.2),
            }
        }
        _ => Some(1.0),
    }
}

/// The room round `eye`, by `class_at` (the blocks loaded; `None` where nothing is loaded: the ray goes free) and
/// `land` (the land's top over a column, the scan's `sky_top + 1`). A ray that meets nothing within `REACH` is out
/// under the sky if it ends over the land's top; else (a great cavern's far wall past its reach) a wall at the reach.
pub fn measure(class_at: &dyn Fn([i32; 3]) -> Option<u8>, land: &dyn Fn(i32, i32) -> Option<f32>, eye: [f64; 3]) -> Room {
    let (mut walls, mut path, mut hard, mut sky) = (0usize, 0.0f32, 0.0f32, 0usize);
    for d in directions() {
        let at = |t: f32| [eye[0] + f64::from(d[0] * t), eye[1] + f64::from(d[1] * t), eye[2] + f64::from(d[2] * t)];
        let mut t = STEP;
        let mut met = None;
        while t < REACH {
            let p = at(t);
            let Some(c) = class_at([p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32]) else { break };
            if let Some(h) = wall(c) {
                met = Some(h);
                break;
            }
            t += STEP;
        }
        match met {
            Some(h) => {
                walls += 1;
                path += t;
                hard += h;
            }
            None => {
                let p = at(t.min(REACH));
                let top = land(p[0].floor() as i32, p[2].floor() as i32);
                if top.is_none_or(|top| p[1] as f32 >= top) {
                    sky += 1;
                } else {
                    // (a wall past the reach: rock, as a cave's is)
                    walls += 1;
                    path += REACH;
                    hard += 1.0;
                }
            }
        }
    }
    // (the mean free path, wall to wall: twice a ray's way from a point inside, for a room seen from its middle; the
    // sky's rays count as the reach)
    let free = (path + sky as f32 * REACH) / RAYS as f32;
    Room { size: (2.0 * free).min(2.0 * REACH), open: sky as f32 / RAYS as f32, hard: if walls == 0 { 0.5 } else { hard / walls as f32 } }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of `inside` blocks hollowed out of `stuff`, its floor at y 0, with the sky over it if `roofless`.
    fn hollow(size: [i32; 3], stuff: u8, roofless: bool) -> impl Fn([i32; 3]) -> Option<u8> {
        move |p: [i32; 3]| {
            let inside = (0..size[0]).contains(&p[0]) && (0..size[1]).contains(&p[1]) && (0..size[2]).contains(&p[2]);
            if inside || roofless && p[1] >= size[1] && (0..size[0]).contains(&p[0]) && (0..size[2]).contains(&p[2]) {
                return if p[1] > 300 { None } else { Some(class::AIR) };
            }
            if roofless && p[1] >= size[1] {
                return if p[1] > 300 { None } else { Some(class::AIR) };
            }
            Some(stuff)
        }
    }

    #[test]
    fn a_room_is_as_big_and_open_as_it_is() {
        let at = |size: [i32; 3], stuff: u8, roofless: bool| {
            let eye = [size[0] as f64 / 2.0, (size[1] as f64 / 2.0).min(1.6), size[2] as f64 / 2.0];
            // (the land's top: over the box's roof, or the open ground's)
            let top = if roofless { 0.0 } else { size[1] as f32 + 20.0 };
            measure(&hollow(size, stuff, roofless), &|_, _| Some(top), eye)
        };
        let tunnel = at([30, 3, 3], class::SOLID, false);
        let hall = at([20, 12, 20], class::SOLID, false);
        let cavern = at([60, 40, 60], class::SOLID, false);
        let outside = at([200, 0, 200], class::GROUND, true);
        println!("tunnel {tunnel:?}\nhall {hall:?}\ncavern {cavern:?}\noutside {outside:?}");
        assert!(tunnel.size < 6.0 && tunnel.open == 0.0 && tunnel.hard > 0.99, "{tunnel:?}");
        assert!(hall.size > 2.0 * tunnel.size && hall.size < cavern.size && cavern.size > 25.0, "{hall:?} {cavern:?}");
        assert_eq!(cavern.open, 0.0, "a great cavern's far walls are walls, not the sky");
        assert!(outside.open > 0.4, "{outside:?}");
        // (earth soaks it up)
        let earth = at([20, 12, 20], class::GROUND + crate::habitat::Ground::Dirt as u8, false);
        assert!(earth.hard < 0.3 && (earth.size - hall.size).abs() < 0.5, "{earth:?}");
    }
}
