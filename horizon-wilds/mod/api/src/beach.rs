//! What the sea leaves on a beach: shells, starfish, pebbles, bits of driftwood and kelp wrack, lying on the sand and
//! the gravel of a sea beach. Nothing in the world: each find is a small flat picture from the motes' sheet
//! (sprites.rs), drawn by the motes' pass where the land is, lit by the ground it lies on, so it is dark at night.
//!
//! Where they lie is the world's, not the player's: each column of beach is asked the same questions wherever the
//! player stands (a hash of its place), so nothing moves or is dealt again as you walk. Sparse, about one find in
//! twenty, most along the high-tide line a block or three back from the water and thinning inland; a few
//! starfish at the water's very edge and on the rock round a rock pool. A warm sea's beaches (its water's tint, the
//! biome's: warm and lukewarm oceans) have more shells and more colour; a cold one's mostly pebbles, mussels and wrack;
//! gravel mostly pebbles and cockles. None on grass, none by a river or a lake: only by the sea (the water map's open
//! still water at its commonest level, the sea's), within a few blocks of it.

use crate::motes::{Drawn, Terrain};
use crate::water::{SIDE, WaterMap, kind};

/// The sheet's cells for the finds (sprites.rs).
pub mod cell {
    pub const SCALLOP: f32 = 20.0;
    pub const CONCH: f32 = 21.0;
    pub const COCKLE: f32 = 22.0;
    pub const STARFISH: f32 = 23.0;
    pub const PEBBLE: f32 = 24.0;
    pub const MUSSEL: f32 = 25.0;
    pub const DRIFTWOOD: f32 = 26.0;
    pub const KELP: f32 = 27.0;
}

/// A find on the beach: where it lies (the middle of it, on its block's top), its cell, its colour, its width in
/// blocks, the way it points, and how many times longer than wide it lies (1 for most; driftwood long).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Find {
    pub pos: [f64; 3],
    pub sprite: f32,
    pub color: [f32; 3],
    pub size: f32,
    pub spin: f32,
    pub long: f32,
}

/// The sea's surface: the game's sea level, its water's top 8/9 up the block under it. A lake or a river's water
/// at any other level has no finds by it, however wide.
const SEA_SURFACE: f32 = 62.0 + crate::water::SURFACE;

/// How far off finds are drawn, and from how far they start to fade in.
pub const SHOWN: f64 = 44.0;
pub const FADE_FROM: f64 = 32.0;

fn hash(x: i32, z: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77) ^ salt.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

fn pick<T: Copy>(choices: &[(T, f32)], r: f32) -> T {
    let total: f32 = choices.iter().map(|c| c.1).sum();
    let mut at = r * total;
    for &(c, w) in choices {
        if at < w {
            return c;
        }
        at -= w;
    }
    choices[choices.len() - 1].0
}

/// Where the sea is near: for each column of the map, how many columns (four ways round) it is from the sea's
/// water (open still water, reaching 32 blocks or more, at the sea's level), up to `most`; past that, `most + 1`.
fn from_sea(map: &WaterMap, sea: f32, most: u8) -> Vec<u8> {
    let n = SIDE * SIDE;
    let mut d = vec![most + 1; n];
    let mut queue = std::collections::VecDeque::new();
    for k in 0..n {
        let (a, b) = (map.a[k], map.b[k]);
        if b[3] == kind::STILL && b[0] >= 32.0 && (a[0] - sea).abs() < 0.2 {
            d[k] = 0;
            queue.push_back(k);
        }
    }
    while let Some(k) = queue.pop_front() {
        if d[k] >= most {
            continue;
        }
        let (i, j) = (k % SIDE, k / SIDE);
        for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (ni, nj) = (i as i32 + di, j as i32 + dj);
            if (0..SIDE as i32).contains(&ni) && (0..SIDE as i32).contains(&nj) {
                let k2 = nj as usize * SIDE + ni as usize;
                if d[k2] > d[k] + 1 {
                    d[k2] = d[k] + 1;
                    queue.push_back(k2);
                }
            }
        }
    }
    d
}

/// The finds on the map's beaches (`land` for what each column's ground is).
pub fn finds(map: &WaterMap, land: &dyn Terrain) -> Vec<Find> {
    use crate::habitat::Ground;
    let Some(sea) = map.sea.filter(|s| (s - SEA_SURFACE).abs() < 0.3) else { return Vec::new() };
    let near_sea = from_sea(map, sea, 8);
    let mut out = Vec::new();
    for j in 0..SIDE {
        for i in 0..SIDE {
            let k = j * SIDE + i;
            if near_sea[k] > 8 {
                continue;
            }
            let (a, b, c) = (map.a[k], map.b[k], map.c[k]);
            let [x, z] = [map.origin[0] + i as i32, map.origin[1] + j as i32];
            let s = a[1];
            // a beach: soft shore (sand or gravel, not much over the water) by water at the sea's level; or the rock
            // round a rock pool (small still water near the sea, at about its level)
            let beach = b[3] == kind::SOFT && s < -0.3 && s > -7.0 && (a[0] - sea).abs() < 0.25;
            let rock_pool = b[3] == kind::HARD && s < -0.3 && s > -1.6 && (a[0] - sea).abs() < 2.5 && b[0] < 16.0 && near_sea[k] >= 2;
            if !beach && !rock_pool {
                continue;
            }
            let Some(col) = land.column(x, z) else { continue };
            if col.water || col.ground < crate::scan::class::GROUND {
                continue;
            }
            let ground = Ground::from_index(col.ground - crate::scan::class::GROUND);
            let gravel = ground == Ground::Gravel;
            if beach && !matches!(ground, Ground::Sand | Ground::RedSand | Ground::Gravel) {
                continue;
            }
            if rock_pool && ground != Ground::Stone {
                continue;
            }
            // (the sea's warmth by its water's tint, the biome's: a warm ocean's turquoise, a cold one's deep blue)
            let g = c[1];
            let warm = crate::env::smoothstep(0.5, 0.78, g);
            let cold = 1.0 - crate::env::smoothstep(0.3, 0.42, g);
            // how many lie here: most along the high-tide line, a block or three back, thinning inland
            let back = -s;
            let band = if back < 1.0 {
                0.55
            } else if back < 3.5 {
                1.0
            } else {
                (1.0 - (back - 3.5) / 3.5).max(0.0)
            };
            let chance = if rock_pool { 0.07 } else { 0.075 * band * (1.0 + 0.4 * warm) };
            if hash(x, z, 1) >= chance {
                continue;
            }
            let r = hash(x, z, 2);
            let by_water = back < 1.4;
            let what = if rock_pool {
                cell::STARFISH
            } else if gravel {
                pick(&[(cell::PEBBLE, 0.5), (cell::COCKLE, 0.3), (cell::MUSSEL, 0.2)], r)
            } else if cold > 0.5 {
                pick(&[(cell::PEBBLE, 0.4), (cell::MUSSEL, 0.25), (cell::KELP, 0.2), (cell::DRIFTWOOD, 0.1), (cell::COCKLE, 0.05)], r)
            } else {
                let star = if by_water { 0.3 } else { 0.04 } * (0.5 + warm);
                pick(
                    &[
                        (cell::SCALLOP, 0.35),
                        (cell::CONCH, 0.12 + 0.1 * warm),
                        (cell::COCKLE, 0.15),
                        (cell::STARFISH, star),
                        (cell::DRIFTWOOD, 0.1),
                        (cell::PEBBLE, 0.1 * (1.0 - warm)),
                        (cell::KELP, 0.06 * (1.0 - warm)),
                    ],
                    r,
                )
            };
            let hue = hash(x, z, 3);
            let color = colour(what, hue, warm);
            let (size, long) = match what {
                w if w == cell::STARFISH => (0.3 + 0.12 * hash(x, z, 4), 1.0),
                w if w == cell::PEBBLE => (0.17 + 0.08 * hash(x, z, 4), 1.0),
                w if w == cell::DRIFTWOOD => (0.22 + 0.08 * hash(x, z, 4), 2.6 + 1.2 * hash(x, z, 5)),
                w if w == cell::KELP => (0.35 + 0.15 * hash(x, z, 4), 1.6),
                w if w == cell::CONCH => (0.24 + 0.08 * hash(x, z, 4), 1.0),
                _ => (0.24 + 0.1 * hash(x, z, 4), 1.0),
            };
            let (fx, fz) = (0.2 + 0.6 * hash(x, z, 6), 0.2 + 0.6 * hash(x, z, 7));
            out.push(Find {
                pos: [f64::from(x) + f64::from(fx), f64::from(col.ground_top) + 1.0 + 0.004, f64::from(z) + f64::from(fz)],
                sprite: what,
                color,
                size,
                spin: hash(x, z, 8) * std::f32::consts::TAU,
                long,
            });
        }
    }
    out
}

/// A find's colour: shells cream, pink or white (a warm sea's pinker and brighter), a starfish orange, red or purple,
/// pebbles grey to fawn, a mussel blue-black, driftwood bleached grey-brown, wrack dark olive.
fn colour(what: f32, hue: f32, warm: f32) -> [f32; 3] {
    let shells: [[f32; 3]; 4] = [[0.96, 0.9, 0.78], [0.98, 0.8, 0.78], [0.97, 0.96, 0.93], [0.93, 0.78, 0.62]];
    let stars: [[f32; 3]; 3] = [[0.95, 0.5, 0.18], [0.82, 0.22, 0.18], [0.55, 0.25, 0.6]];
    let at = |n: usize| ((hue * n as f32) as usize).min(n - 1);
    match what {
        w if w == cell::STARFISH => stars[at(3)],
        w if w == cell::PEBBLE => {
            let t = hue;
            [0.55 + 0.2 * t, 0.53 + 0.15 * t, 0.5 + 0.08 * t]
        }
        w if w == cell::MUSSEL => [0.2, 0.22, 0.32],
        w if w == cell::DRIFTWOOD => [0.72, 0.66, 0.58],
        w if w == cell::KELP => [0.3, 0.32, 0.16],
        _ => {
            // (a warm sea's shells: the pink and the white more often)
            let i = if warm > 0.5 && hue < 0.5 { 1 + (hue * 4.0) as usize % 2 } else { at(4) };
            shells[i]
        }
    }
}

/// The finds as the motes' pass draws them, near `eye`: lying flat on their block, fading in from `SHOWN` to
/// `FADE_FROM` blocks off (never popping in), lit by the ground they lie on.
pub fn draw(finds: &[Find], eye: [f64; 3], out: &mut Vec<Drawn>) {
    for f in finds {
        let d = ((f.pos[0] - eye[0]).powi(2) + (f.pos[1] - eye[1]).powi(2) + (f.pos[2] - eye[2]).powi(2)).sqrt();
        if d >= SHOWN {
            continue;
        }
        let shown = (1.0 - ((d - FADE_FROM) / (SHOWN - FADE_FROM)).clamp(0.0, 1.0)) as f32;
        out.push(Drawn {
            pos: f.pos,
            size: f.size,
            sprite: f.sprite,
            color: [f.color[0], f.color[1], f.color[2], shown],
            glow: crate::motes::light::SCENE,
            spin: f.spin,
            flat: f.long,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motes::Column;
    use crate::scan::class;

    /// The sea at z 10 on (its top at 62, as the game's), a sand beach from z -6 to it, grass inland; or, `lake`, the
    /// same lying higher, at 70.
    struct Shore {
        lake: bool,
    }
    impl Terrain for Shore {
        fn column(&self, _x: i32, z: i32) -> Option<Column> {
            let up = if self.lake { 8 } else { 0 };
            let ground = |g: crate::habitat::Ground| class::GROUND + g as u8;
            Some(if z >= 10 {
                Column { ground_top: 62 + up, ground: class::WATER, water: true, flowing: false }
            } else if z >= -6 {
                Column { ground_top: 62 + up, ground: ground(crate::habitat::Ground::Sand), water: false, flowing: false }
            } else {
                Column { ground_top: 63 + up, ground: ground(crate::habitat::Ground::Grass), water: false, flowing: false }
            })
        }
        fn bed(&self, _x: i32, z: i32) -> Option<i32> {
            let bed = if z >= 10 { 61 - (z - 10) / 3 } else { 60 };
            Some(bed + if self.lake { 8 } else { 0 })
        }
    }

    #[test]
    fn finds_lie_sparse_on_the_sand_by_the_sea_and_not_on_the_grass() {
        let map = WaterMap::build(&Shore { lake: false }, [0, 0], [0.0, 0.0]);
        let finds = &map.finds;
        assert!(!finds.is_empty());
        for f in finds {
            let z = f.pos[2].floor() as i32;
            assert!((-6..10).contains(&z), "{f:?}");
            assert!((f.pos[1] - 63.004).abs() < 1e-6, "{f:?}");
        }
        // (about one in fifteen to thirty of the beach's columns within a few blocks of the water)
        let sand = (SIDE * 7) as f32;
        let per = sand / finds.len() as f32;
        assert!((12.0..32.0).contains(&per), "one find in {per} columns ({} finds)", finds.len());
    }

    #[test]
    fn finds_stay_where_they_lie_as_the_map_moves_round_the_player() {
        let here = WaterMap::build(&Shore { lake: false }, [0, 0], [0.0, 0.0]);
        let there = WaterMap::build(&Shore { lake: false }, [37, 3], [0.0, 0.0]);
        // (the columns both maps hold, away from either's edge)
        let inside = |f: &&Find| (-20.0..50.0).contains(&f.pos[0]);
        let a: Vec<&Find> = here.finds.iter().filter(inside).collect();
        let b: Vec<&Find> = there.finds.iter().filter(inside).collect();
        assert!(!a.is_empty());
        assert_eq!(a, b);
    }

    #[test]
    fn the_finds_take_the_sheets_last_cells() {
        assert_eq!(cell::SCALLOP as usize, crate::sprites::BEACH_FROM);
        assert_eq!(cell::KELP as usize, crate::sprites::CELLS - 1);
    }

    #[test]
    fn no_finds_by_a_lake() {
        let map = WaterMap::build(&Shore { lake: true }, [0, 0], [0.0, 0.0]);
        assert!(map.sea.is_some());
        assert!(map.finds.is_empty());
    }

    #[test]
    fn finds_fade_in_rather_than_pop_in() {
        let f = Find { pos: [0.5, 63.0, 0.5], sprite: cell::SCALLOP, color: [1.0; 3], size: 0.25, spin: 0.0, long: 1.0 };
        let alpha = |d: f64| {
            let mut out = Vec::new();
            draw(&[f], [0.5 + d, 63.0, 0.5], &mut out);
            out.first().map_or(0.0, |d| d.color[3])
        };
        assert_eq!(alpha(10.0), 1.0);
        assert!(alpha(38.0) > 0.3 && alpha(38.0) < 0.7);
        assert!(alpha(43.5) < 0.1);
        assert_eq!(alpha(50.0), 0.0);
    }
}
