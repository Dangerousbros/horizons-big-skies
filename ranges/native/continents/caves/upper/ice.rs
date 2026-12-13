//! Ice caves (docs/caves-upper.md 3.3), at decoration: the glaciers' ice is laid at the local step (glaciers.rs),
//! before this.
//! - **Glacier caves**: along a valley glacier's middle line (where its ice is thickest across the flow), a meltwater
//!   tunnel at its bed, up to 4 high, a gravel floor, the ice its roof and walls with blue ice banded in the roof. It
//!   runs out to the snout, where the ice thins and its mouth opens: the portal.
//! - **The cold country's caves**: within ICED blocks of the ground over the snow line, the stone about a cave's air
//!   iced over (packed ice, blue ice deeper in), and cave water under air frozen at its top.

use super::super::super::{World, glaciers, surface};
use super::hash;
use super::super::Cell;
use std::sync::Arc;

/// How far down the cold country's caves are iced (blocks under the map's ground).
const ICED: i32 = 24;
/// The glacier tunnel's greatest height, and the least ice over its roof.
const TUNNEL: f64 = 4.0;
const ROOF: f64 = 1.5;
/// How far across the flow the middle line is looked for.
const ACROSS: f64 = 5.0;

/// The glacier tunnel's height at column x z (blocks over its bed, the ground's top), if it runs there: along a valley
/// glacier's middle line, where its ice is thickest across the flow.
pub fn tunnel(world: &Arc<World>, x: i32, z: i32) -> Option<f64> {
    let (t, valley) = glaciers::ice(world, x, z);
    if !valley || t < 2.0 {
        return None;
    }
    let c = world.cached_column(x, z);
    let (ax, az) = (f64::from(c.aspect.cos()), f64::from(c.aspect.sin()));
    let side = |k: f64| glaciers::ice(world, x + (-az * k * ACROSS) as i32, z + (ax * k * ACROSS) as i32).0;
    // (the ridge of the ice across the flow: no thinner than either side ACROSS off, and a block thicker than the
    // thinner side twice as far: broad even ice has no middle line, and no tunnel)
    let ridge = t >= side(1.0).max(side(-1.0)) && t >= side(2.0).min(side(-2.0)) + 1.0;
    ridge.then(|| (t - ROOF).clamp(2.0, TUNNEL))
}

/// The cold country's ice over a cave's rock at p, `depth` under the ground: broad masses of it (low, smooth noise),
/// layered in bands by height (blue ice deeper), and the rock showing between them; never a block-by-block speckle.
pub fn sheath(seed: u64, [x, y, z]: [i32; 3], depth: i32) -> Option<&'static str> {
    use super::super::super::ops::perlin;
    let (fx, fy, fz) = (f64::from(x), f64::from(y), f64::from(z));
    // the masses: where they lie (in 3D, leaning with height), thicker deeper down
    let mass = perlin(seed ^ 0x1CE3, fx / 13.0 + fy / 29.0, fz / 13.0 - fy / 23.0)
        + 0.5 * perlin(seed ^ 0x1CE4, fx / 5.0 + fy / 11.0, fz / 5.0);
    if mass < 0.25 - 0.012 * f64::from(depth) {
        return None;
    }
    // the bands: level layers, warped a little across the rock
    let band = (fy / 2.3 + 2.2 * perlin(seed ^ 0x1CE5, fx / 21.0, fz / 21.0)).sin();
    // (packed ice and blue ice only: plain ice melts by the light of a torch)
    Some(if band > 0.55 && depth > 8 { "minecraft:blue_ice" } else { "minecraft:packed_ice" })
}

pub fn decorate(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    look: &mut dyn FnMut([i32; 3]) -> Cell,
    plan: &mut Vec<([i32; 3], &'static str)>,
) {
    let seed = world.seed();
    // (only where the country is high and cold about the chunk)
    let cold = [(0, 0), (15, 0), (0, 15), (15, 15), (8, 8)].iter().any(|&(dx, dz)| {
        let c = world.cached_column(x0 + dx, z0 + dz);
        f64::from(c.ground) > surface::snow_line(f64::from(c.temperature)) - 12.0
    });
    if !cold {
        return;
    }
    // each column's open air from the sky down: the lowest y of its unbroken run of air under the map's ground + 24
    // (a cave's air near a column open to the sky is the open air by a cliff, not a cave: it is not iced)
    let mut sky = [[i32::MAX; 16]; 16];
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx, z0 + dz);
            let top = world.cached_column(x, z).ground as i32 + 24;
            let mut y = top;
            while y > super::FLOOR_MIN as i32 && look([x, y - 1, z]) == Cell::Air {
                y -= 1;
            }
            sky[dz as usize][dx as usize] = y;
        }
    }
    let by_sky = |dx: i32, dz: i32, y: i32| {
        (-4..=4).any(|i| {
            (-4..=4).any(|k| {
                let (a, b) = (dx + i, dz + k);
                (0..16).contains(&a) && (0..16).contains(&b) && sky[b as usize][a as usize] <= y + 2
            })
        })
    };
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx, z0 + dz);
            let c = world.cached_column(x, z);
            let ground = f64::from(c.ground);
            // the glacier tunnel
            if let Some(h) = tunnel(world, x, z) {
                // the bed: the top of the ground under the ice
                let mut g = ground as i32 + 2;
                while g > ground as i32 - 6 && !matches!(look([x, g, z]), Cell::Solid | Cell::Ore) {
                    g -= 1;
                }
                let top = g + h.round() as i32;
                for y in g + 1..=top {
                    if look([x, y, z]) == Cell::Ice {
                        plan.push(([x, y, z], "minecraft:air"));
                    }
                }
                if look([x, g, z]) == Cell::Solid {
                    plan.push(([x, g, z], "minecraft:gravel"));
                }
                if look([x, top + 1, z]) == Cell::Ice && hash(seed ^ 0x1CE1, x, top + 1, z) < 0.35 {
                    plan.push(([x, top + 1, z], "minecraft:blue_ice"));
                }
            }
            // the cold country's caves, iced
            if ground <= surface::snow_line(f64::from(c.temperature)) - 12.0 {
                continue;
            }
            let g = ground as i32;
            // (air with a roof: a cave's, not the open air by a cliff, whose face the map's ground may stand behind)
            let mut roofed = false;
            for y in ((g - ICED).max(super::FLOOR_MIN as i32)..g + 16).rev() {
                let cell = look([x, y, z]);
                if cell != Cell::Air {
                    roofed = true;
                }
                if y >= g - 2 {
                    continue;
                }
                match cell {
                    Cell::Air if roofed && !by_sky(dx, dz, y) => {
                        for (ox, oy, oz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                            let p = [x + ox, y + oy, z + oz];
                            if p[0] >> 4 != x0 >> 4 || p[2] >> 4 != z0 >> 4 || look(p) != Cell::Solid {
                                continue;
                            }
                            if let Some(b) = sheath(seed, p, g - p[1]) {
                                plan.push((p, b));
                            }
                        }
                    }
                    // (a pool's skin frozen as packed ice, which doesn't melt)
                    Cell::Water if look([x, y + 1, z]) == Cell::Air => plan.push(([x, y, z], "minecraft:packed_ice")),
                    _ => {}
                }
            }
        }
    }
}
