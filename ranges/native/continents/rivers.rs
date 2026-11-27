//! River detail (docs/small-scale.md item 6), built at decoration (detail.rs): what a stream's bends, shallows and
//! banks hold. The water itself is never moved: its surface stays the map's (the water probe's checks), and nothing
//! grown lies in it.
//!
//! - Gravel bars on the inside of a bend: the bed raised to a block under the water near the inner bank (seen through
//!   the shallows), and the inner bank's ground gravel for a few blocks up from the water.
//! - Riffles: where the current runs fast over a shallow bed, its bed cobbles and stones standing on it under the water.
//! - Driftwood: stripped logs stranded on the bars, along the flow.
//! - Margin ice in the cold country: the water's top frozen along the bank on the south of a stream (the bank shades
//!   it from the sun) where the country is cold but not frozen over.
use super::{Column, DRY, World, ecology, ops};
use std::sync::Arc;

/// A bend: the turn of the current over BEND.0 blocks downstream it needs (the cross product of the two unit
/// currents); a bar lies within BEND.1 blocks of the inner bank.
const BEND: (f64, f64, f64) = (5.0, 0.12, 2.5);
/// Riffles: the current's speed they need (blocks a second), and the depth at most.
const RIFFLE: (f32, f32) = (0.55, 2.5);

fn unit(seed: u64, x: i32, z: i32, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0x41E4, x as u64, z as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

fn stream(c: &Column) -> bool {
    c.water > DRY && c.channel != u32::MAX && c.to_sea > 0.0 && c.water > 64.0
}

/// The turn of the stream at a column: (how much, the inner side's unit vector), if it bends.
fn bend(world: &Arc<World>, x: i32, z: i32, c: &Column) -> Option<(f64, [f64; 2])> {
    let (ux, uz) = (f64::from(c.current[0]), f64::from(c.current[1]));
    let l = ux.hypot(uz);
    if l < 1e-3 {
        return None;
    }
    let (dx, dz) = (ux / l, uz / l);
    let d = world.cached_column(x + (dx * BEND.0).round() as i32, z + (dz * BEND.0).round() as i32);
    let (vx, vz) = (f64::from(d.current[0]), f64::from(d.current[1]));
    let m = vx.hypot(vz);
    if !stream(&d) || m < 1e-3 {
        return None;
    }
    let cross = dx * vz / m - dz * vx / m;
    (cross.abs() > BEND.1).then(|| {
        let s = cross.signum();
        (cross.abs(), [-dz * s, dx * s])
    })
}

/// The river detail's blocks in the chunk at x0 z0: `block` (0 open, 1 water, 2 solid), `ground` (a dry column's
/// ground's top block).
pub fn build(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    ground: &mut dyn FnMut(i32, i32) -> Option<i32>,
    block: &mut dyn FnMut([i32; 3]) -> u8,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    let seed = world.seed();
    // (no stream near the chunk: nothing to do)
    if ![(0, 0), (15, 0), (0, 15), (15, 15), (8, 8)].iter().any(|&(dx, dz)| world.cached_column(x0 + dx, z0 + dz).to_water < 24.0) {
        return;
    }
    let inside = |x: i32, z: i32| (x0..x0 + 16).contains(&x) && (z0..z0 + 16).contains(&z);
    for lz in 0..16 {
        for lx in 0..16 {
            let (x, z) = (x0 + lx, z0 + lz);
            let c = world.cached_column(x, z);
            if !stream(&c) {
                continue;
            }
            // the surface and the bed (the first solid block down)
            let wt = c.water.ceil() as i32 - 1;
            if block([x, wt, z]) != 1 {
                continue;
            }
            let mut bed = wt;
            while bed > wt - 12 && block([x, bed, z]) == 1 {
                bed -= 1;
            }
            let depth = wt - bed;
            let speed = c.current[0].hypot(c.current[1]);
            let cold = ecology::class(&c) <= 1 && !ecology::stand(world, x, z).snowy;
            // margin ice: the bank to the south stands over the water (it shades the margin)
            if cold && c.temperature < -0.25 {
                let s = world.cached_column(x, z + 1);
                if !stream(&s) && s.water <= DRY && s.ground > c.water + 0.5 && unit(seed, x, z, 1) < 0.85 {
                    out.push(([x, wt, z], "minecraft:ice"));
                    // (and a second block out where the bank is high)
                    let n = world.cached_column(x, z - 1);
                    if s.ground > c.water + 3.0 && stream(&n) && unit(seed, x, z, 2) < 0.6 && inside(x, z - 1) && block([x, wt, z - 1]) == 1 {
                        out.push(([x, wt, z - 1], "minecraft:ice"));
                    }
                }
            }
            // a gravel bar: near the inner bank of a bend
            if let Some((turn, inner)) = bend(world, x, z, &c) {
                let mut to_bank = None;
                for d in 1..=3 {
                    let b = world.cached_column(x + (inner[0] * f64::from(d)).round() as i32, z + (inner[1] * f64::from(d)).round() as i32);
                    if !stream(&b) {
                        to_bank = Some(d);
                        break;
                    }
                }
                let bar = ops::perlin(seed ^ 0x6A4B, f64::from(x) / 9.0, f64::from(z) / 9.0) > -0.2;
                if let Some(d) = to_bank
                    && bar
                    && f64::from(d) <= BEND.2 + 2.0 * turn
                    && depth >= 2
                {
                    for y in bed + 1..wt {
                        out.push(([x, y, z], "minecraft:gravel"));
                    }
                    if block([x, bed, z]) == 2 {
                        out.push(([x, bed, z], "minecraft:gravel"));
                    }
                    // the inner bank's ground gravel up from the water, and driftwood stranded on it
                    for k in 1..=3 {
                        let (bx, bz) = (x + (inner[0] * f64::from(d + k - 1)).round() as i32, z + (inner[1] * f64::from(d + k - 1)).round() as i32);
                        if !inside(bx, bz) {
                            continue;
                        }
                        let bc = world.cached_column(bx, bz);
                        if stream(&bc) || bc.water > DRY || bc.ground > c.water + 2.5 {
                            continue;
                        }
                        let Some(g) = ground(bx, bz) else { continue };
                        if g > wt + 2 {
                            continue;
                        }
                        out.push(([bx, g, bz], "minecraft:gravel"));
                        if k == 1 && unit(seed, bx, bz, 3) < 0.05 && block([bx, g + 1, bz]) == 0 {
                            // a stripped log along the flow, two or three long, as far as the chunk and the bank allow
                            let (fx, fz) = (f64::from(c.current[0]), f64::from(c.current[1]));
                            let spruce = c.temperature < -0.1;
                            let (ax, az, name) = match (fx.abs() > fz.abs(), spruce) {
                                (true, false) => (1, 0, "minecraft:stripped_oak_log[axis=x]"),
                                (false, false) => (0, 1, "minecraft:stripped_oak_log[axis=z]"),
                                (true, true) => (1, 0, "minecraft:stripped_spruce_log[axis=x]"),
                                (false, true) => (0, 1, "minecraft:stripped_spruce_log[axis=z]"),
                            };
                            for s in 0..2 + i32::from(unit(seed, bx, bz, 4) < 0.5) {
                                let (lx2, lz2) = (bx + s * ax, bz + s * az);
                                if !inside(lx2, lz2) {
                                    break;
                                }
                                let lc = world.cached_column(lx2, lz2);
                                if lc.water > DRY {
                                    break;
                                }
                                let Some(lg) = ground(lx2, lz2) else { break };
                                if lg != g || block([lx2, lg + 1, lz2]) != 0 {
                                    break;
                                }
                                out.push(([lx2, lg + 1, lz2], name));
                            }
                        }
                    }
                    continue;
                }
            }
            // a riffle: fast and shallow, cobbles on the bed and stones standing under the water
            if speed > RIFFLE.0 && depth as f32 <= RIFFLE.1 + 0.5 && depth >= 2 {
                let r = ops::perlin(seed ^ 0x41FF, f64::from(x) / 4.0, f64::from(z) / 4.0);
                if r > -0.1 && block([x, bed, z]) == 2 {
                    out.push(([x, bed, z], if unit(seed, x, z, 5) < 0.4 { "minecraft:mossy_cobblestone" } else { "minecraft:cobblestone" }));
                    if r > 0.3 && wt - (bed + 1) >= 1 {
                        out.push(([x, bed + 1, z], if unit(seed, x, z, 6) < 0.5 { "minecraft:cobblestone" } else { "minecraft:stone" }));
                    }
                }
            }
        }
    }
}
