//! Volcanoes: a crater of lava on a summit, found from the land as the motes see it (the client's chunks), for the
//! smoke drifting off it and the embers rising from its lava (motes.rs). The game's own blocks only: a pool of lava
//! well above the sea, walled in by a rim, on a peak the land falls away from all round. A lava lake lying on the
//! ground (a vanilla surface lake, a lake on a plateau) is no volcano and never smokes like one.

use crate::motes::Terrain;
use crate::scan::class;

/// The sea's level: a crater lies well above it.
const SEA: i32 = 63;
/// How far round the player craters are looked for (blocks): most of the way the smoke is seen.
pub const REACH: i32 = 256;

/// The nearest crater round `eye`: its middle on the lava's surface, and how wide its lava is across (blocks).
pub fn find(terrain: &dyn Terrain, eye: [f64; 3]) -> Option<([f64; 3], f32)> {
    let (ex, ez) = (eye[0].floor() as i32, eye[2].floor() as i32);
    let mut tried: Vec<[i32; 2]> = Vec::new();
    let mut best: Option<(f64, [f64; 3], f32)> = None;
    for gz in (-REACH..=REACH).step_by(3) {
        for gx in (-REACH..=REACH).step_by(3) {
            if gx * gx + gz * gz > REACH * REACH {
                continue;
            }
            let (x, z) = (ex + gx, ez + gz);
            let Some(c) = terrain.column(x, z) else { continue };
            if c.ground != class::LAVA || c.ground_top < SEA + 30 {
                continue;
            }
            // (a crater's lava is looked at once, from the first of its columns found)
            if tried.iter().any(|t| (t[0] - x).abs() < 20 && (t[1] - z).abs() < 20) {
                continue;
            }
            tried.push([x, z]);
            if let Some((at, size)) = crater_at(terrain, x, z, c.ground_top) {
                let d = (at[0] - eye[0]).hypot(at[2] - eye[2]);
                if best.is_none_or(|(n, _, _)| d < n) {
                    best = Some((d, at, size));
                }
            }
        }
    }
    best.map(|(_, at, size)| (at, size))
}

/// Whether the lava at (x, z), its top at `y`, is a crater's: its pool (the lava at that height round it), walled in
/// by a rim at or above it nearly all round, on a summit the land falls well below further out. Its middle on the
/// lava's surface and how wide its lava is.
fn crater_at(terrain: &dyn Terrain, x: i32, z: i32, y: i32) -> Option<([f64; 3], f32)> {
    const WINDOW: i32 = 16;
    let lava = |px: i32, pz: i32| terrain.column(px, pz).is_some_and(|c| c.ground == class::LAVA && (c.ground_top - y).abs() <= 2);
    let (mut n, mut sx, mut sz) = (0u32, 0i64, 0i64);
    for dz in -WINDOW..=WINDOW {
        for dx in -WINDOW..=WINDOW {
            if lava(x + dx, z + dz) {
                n += 1;
                sx += i64::from(x + dx);
                sz += i64::from(z + dz);
            }
        }
    }
    if n < 4 {
        return None;
    }
    let (cx, cz) = (sx as f64 / f64::from(n) + 0.5, sz as f64 / f64::from(n) + 0.5);
    // (how far its lava reaches from its middle, as an even pool of that many columns would)
    let r = (f64::from(n) / std::f64::consts::PI).sqrt();
    let top = |d: [f64; 2], at: f64| terrain.column((cx + d[0] * at).floor() as i32, (cz + d[1] * at).floor() as i32);
    let (mut walled, mut fallen, mut known) = (0, 0, 0);
    for k in 0..16 {
        let a = k as f64 * std::f64::consts::TAU / 16.0;
        let d = [a.cos(), a.sin()];
        // walled in: past the lava, the ground stands at or above it before long
        let mut wall = false;
        let mut at = 1.0;
        while at < r + 8.0 {
            if let Some(c) = top(d, at)
                && c.ground != class::LAVA
            {
                wall = c.ground_top >= y;
                break;
            }
            at += 1.0;
        }
        walled += wall as u32;
        // on a summit: well out, the land lies far below it
        if let Some(c) = top(d, r + 40.0) {
            known += 1;
            fallen += (c.ground_top <= y - 12) as u32;
        }
    }
    (walled >= 13 && known >= 8 && fallen * 4 >= known * 3).then(|| ([cx, f64::from(y) + 0.9, cz], (2.0 * r) as f32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motes::Column;

    /// A volcano: a cone rising to a rim at 150 round a crater of lava at 146 (`lava` blocks across), its flanks
    /// falling away a block for every two out.
    pub struct Cone {
        pub at: [i32; 2],
        pub lava: f64,
    }
    impl Terrain for Cone {
        fn column(&self, x: i32, z: i32) -> Option<Column> {
            let r = f64::from(x - self.at[0]).hypot(f64::from(z - self.at[1]));
            let lava = self.lava / 2.0;
            Some(if r < lava {
                Column { ground_top: 146, ground: class::LAVA, water: false, flowing: false }
            } else if r < lava + 4.0 {
                Column { ground_top: 150, ground: class::SOLID, water: false, flowing: false }
            } else {
                Column { ground_top: (150.0 - (r - lava - 4.0) * 0.5).max(70.0) as i32, ground: class::SOLID, water: false, flowing: false }
            })
        }
    }

    #[test]
    fn a_crater_on_a_summit_is_found() {
        let cone = Cone { at: [60, -40], lava: 9.0 };
        let (at, size) = find(&cone, [0.0, 80.0, 0.0]).expect("the crater");
        assert!((at[0] - 60.5).abs() < 1.0 && (at[2] + 39.5).abs() < 1.0 && (at[1] - 146.9).abs() < 0.2, "{at:?}");
        assert!((7.0..11.0).contains(&size), "{size}");
        // too far, or none
        assert!(find(&cone, [500.0, 80.0, 0.0]).is_none());
    }

    #[test]
    fn a_lava_lake_on_the_ground_is_no_volcano() {
        // a lake of lava in a hollow of flat land, well above the sea (a plateau): walled in, but no summit
        struct Plateau;
        impl Terrain for Plateau {
            fn column(&self, x: i32, z: i32) -> Option<Column> {
                let r = f64::from(x).hypot(f64::from(z));
                Some(if r < 5.0 {
                    Column { ground_top: 110, ground: class::LAVA, water: false, flowing: false }
                } else {
                    Column { ground_top: 111, ground: class::GROUND, water: false, flowing: false }
                })
            }
        }
        assert!(find(&Plateau, [10.0, 112.0, 10.0]).is_none());
        // a lake low by the sea, on a hill or not
        struct Low;
        impl Terrain for Low {
            fn column(&self, x: i32, z: i32) -> Option<Column> {
                Some(if f64::from(x).hypot(f64::from(z)) < 5.0 {
                    Column { ground_top: 70, ground: class::LAVA, water: false, flowing: false }
                } else {
                    Column { ground_top: 71, ground: class::SOLID, water: false, flowing: false }
                })
            }
        }
        assert!(find(&Low, [10.0, 72.0, 10.0]).is_none());
        // lava spilling down a mountain's side, not walled in
        struct Spill;
        impl Terrain for Spill {
            fn column(&self, x: i32, z: i32) -> Option<Column> {
                let h = (160.0 - f64::from(x) * 0.8).max(70.0) as i32;
                Some(if (0..12).contains(&x) && (-2..3).contains(&z) {
                    Column { ground_top: h, ground: class::LAVA, water: false, flowing: false }
                } else {
                    Column { ground_top: h, ground: class::SOLID, water: false, flowing: false }
                })
            }
        }
        assert!(find(&Spill, [0.0, 160.0, 30.0]).is_none());
    }
}
