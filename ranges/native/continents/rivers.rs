//! River detail (docs/small-scale.md item 6), built at decoration (detail.rs): what a stream's bends, shallows and
//! banks hold. The water itself is never moved: its surface stays the map's (the water probe's checks), and nothing
//! grown lies in it.
//!
//! - Gravel bars on the inside of a bend: the bed raised to a block under the water near the inner bank (seen through
//!   the shallows), and the inner bank's ground gravel for a few blocks up from the water.
//! - Riffles: where the current runs fast over a shallow bed, its bed cobbles and stones standing on it under the water.
//! - Driftwood: stripped logs stranded on the bars, along the flow.
//! - Log jams: in a JAM.0 cell, half the time, where a narrow stream (JAM.1 wide at most) runs through a grove, a pile
//!   of logs (the country's wood) lying on the water across it from bank to bank, a log or two crosswise on them.
//! - Margin ice in the cold country: the water's top frozen along the bank on the south of a stream (the bank shades
//!   it from the sun) where the country is cold but not frozen over.
use super::{Column, DRY, World, ecology, ops};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// A bend: the turn of the current over BEND.0 blocks downstream it needs (the cross product of the two unit
/// currents); a bar lies within BEND.1 blocks of the inner bank.
const BEND: (f64, f64, f64) = (5.0, 0.12, 2.5);
/// Riffles: the current's speed they need (blocks a second), and the depth at most.
const RIFFLE: (f32, f32) = (0.55, 2.5);
/// Log jams: the cell (blocks), the stream's width at most, the share of cells with one, the grove they need.
const JAM: (i32, i32, f64, f32) = (48, 7, 0.5, 0.35);

/// A log jam: the stream column it lies across, the water's top there, the way across (unit), and the banks' reach
/// either side (blocks).
#[derive(Clone, Copy)]
struct Jam {
    x: i32,
    z: i32,
    wt: i32,
    across: [i32; 2],
    reach: (i32, i32),
    spruce: bool,
    seed: u64,
}

thread_local! {
    static JAMS: RefCell<HashMap<(u64, i32, i32), Option<Jam>>> = RefCell::new(HashMap::new());
}

fn jam(world: &Arc<World>, i: i32, j: i32) -> Option<Jam> {
    let key = (world.seed(), i, j);
    if let Some(q) = JAMS.with_borrow(|m| m.get(&key).copied()) {
        return q;
    }
    let found = find_jam(world, i, j);
    JAMS.with_borrow_mut(|m| {
        if m.len() > 20_000 {
            m.clear();
        }
        m.insert(key, found);
    });
    found
}

fn find_jam(world: &Arc<World>, i: i32, j: i32) -> Option<Jam> {
    let seed = world.seed();
    if unit(seed, i, j, 20) > JAM.2 {
        return None;
    }
    let mid = world.cached_column(i * JAM.0 + JAM.0 / 2, j * JAM.0 + JAM.0 / 2);
    if mid.to_water > JAM.0 as f32 {
        return None;
    }
    for z in (j * JAM.0 + 2..(j + 1) * JAM.0).step_by(4) {
        for x in (i * JAM.0 + 2..(i + 1) * JAM.0).step_by(4) {
            let c = world.cached_column(x, z);
            if !stream(&c) || ecology::class(&c) > 2 {
                continue;
            }
            let (ux, uz) = (f64::from(c.current[0]), f64::from(c.current[1]));
            if ux.hypot(uz) < 1e-3 {
                continue;
            }
            // across the flow, on the nearer axis
            let across = if ux.abs() > uz.abs() { [0, 1] } else { [1, 0] };
            let side = |s: i32| (1..=JAM.1).find(|&d| !stream(&world.cached_column(x + s * d * across[0], z + s * d * across[1])));
            let (Some(a), Some(b)) = (side(-1), side(1)) else { continue };
            // (in a wood: the stand a few blocks out past either bank; a stream's own banks are open)
            let grove = |s: i32, d: i32| ecology::stand(world, x + s * d * across[0], z + s * d * across[1]).grove;
            if a + b - 1 > JAM.1 || grove(-1, a + 4).max(grove(1, b + 4)) < JAM.3 {
                continue;
            }
            // (dry banks, not far over the water)
            let bank = |s: i32, d: i32| world.cached_column(x + s * d * across[0], z + s * d * across[1]);
            let (ba, bb) = (bank(-1, a), bank(1, b));
            if ba.water > DRY || bb.water > DRY || ba.ground > c.water + 2.5 || bb.ground > c.water + 2.5 {
                continue;
            }
            return Some(Jam {
                x,
                z,
                wt: c.water.ceil() as i32 - 1,
                across,
                reach: (a + 1, b + 1),
                spruce: c.temperature < -0.1,
                seed: ops::mix(&[seed, i as u64, j as u64, 0x7A]),
            });
        }
    }
    None
}

/// The log jams' blocks in the chunk at x0 z0.
fn jams(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    ground: &mut dyn FnMut(i32, i32) -> Option<i32>,
    block: &mut dyn FnMut([i32; 3]) -> u8,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    let pad = JAM.1 + 4;
    for j in (z0 - pad).div_euclid(JAM.0)..=(z0 + 15 + pad).div_euclid(JAM.0) {
        for i in (x0 - pad).div_euclid(JAM.0)..=(x0 + 15 + pad).div_euclid(JAM.0) {
            let Some(q) = jam(world, i, j) else { continue };
            let wood = if q.spruce { "spruce" } else { "oak" };
            let (along, name, cross) = if q.across[0] == 1 {
                ([0, 1], format!("minecraft:{wood}_log[axis=x]"), format!("minecraft:{wood}_log[axis=z]"))
            } else {
                ([1, 0], format!("minecraft:{wood}_log[axis=z]"), format!("minecraft:{wood}_log[axis=x]"))
            };
            let (name, cross): (&'static str, &'static str) = (leak(name), leak(cross));
            // four to six logs across, side by side down the flow, each from a bank to the other and on up it a block
            // or two (or a little short)
            let n = 4 + (q.seed % 3) as i32;
            for k in 0..n {
                let s = ops::mix(&[q.seed, k as u64]);
                let (lo, hi) = (-q.reach.0 - 1 + (s % 2) as i32, q.reach.1 + 1 - ((s >> 4) % 2) as i32);
                for d in lo..=hi {
                    let (x, z) = (q.x + d * q.across[0] + k * along[0], q.z + d * q.across[1] + k * along[1]);
                    if !(x0..x0 + 16).contains(&x) || !(z0..z0 + 16).contains(&z) {
                        continue;
                    }
                    let c = world.cached_column(x, z);
                    let y = if stream(&c) {
                        q.wt + 1
                    } else {
                        match ground(x, z) {
                            Some(g) if g <= q.wt + 2 && g >= q.wt - 2 => g + 1,
                            _ => continue,
                        }
                    };
                    if block([x, y, z]) == 0 {
                        out.push(([x, y, z], name));
                    }
                    // logs crosswise on the pile, down the flow, two or three across it
                    let on = (0..3u64).any(|m| {
                        let s = ops::mix(&[q.seed, 0xC0 + m]);
                        m < 2 + q.seed % 2 && d == (s % (q.reach.0 + q.reach.1 - 1) as u64) as i32 - q.reach.0 + 1
                    });
                    if on && k < 4 && y == q.wt + 1 && block([x, y + 1, z]) == 0 {
                        out.push(([x, y + 1, z], cross));
                    }
                }
            }
        }
    }
}

fn leak(s: String) -> &'static str {
    // (a few names, interned once each)
    thread_local! {
        static NAMES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }
    NAMES.with_borrow_mut(|v| {
        if let Some(n) = v.iter().find(|n| **n == s) {
            return *n;
        }
        let n: &'static str = Box::leak(s.into_boxed_str());
        v.push(n);
        n
    })
}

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
    jams(world, x0, z0, ground, block, out);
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
            if cold {
                let s = world.cached_column(x, z + 1);
                if !stream(&s) && s.water <= DRY && s.ground > c.water + 0.8 && unit(seed, x, z, 1) < 0.85 {
                    out.push(([x, wt, z], "minecraft:ice"));
                    // (and a second block out where the bank is high, leaving the stream's middle open)
                    let n = world.cached_column(x, z - 1);
                    let nn = world.cached_column(x, z - 2);
                    if s.ground > c.water + 2.0
                        && stream(&n)
                        && stream(&nn)
                        && unit(seed, x, z, 2) < 0.6
                        && inside(x, z - 1)
                        && block([x, wt, z - 1]) == 1
                    {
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
                {
                    // (the bed raised where the water is deep enough to keep a block over it)
                    if depth >= 2 {
                        for y in bed + 1..wt {
                            out.push(([x, y, z], "minecraft:gravel"));
                        }
                    }
                    if block([x, bed, z]) == 2 {
                        out.push(([x, bed, z], "minecraft:gravel"));
                    }
                    // the bar's dry head: the inner bank's ground gravel up from the water, and driftwood stranded on it
                    for k in 1..=4 {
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
            if speed > RIFFLE.0 && depth as f32 <= RIFFLE.1 + 0.5 && depth >= 1 {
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

/// For the scan: what river detail a stream column may hold, from the map alone ("bar", "riffle", "ice"), and the
/// log jam in the cell about it ("jam" at its column).
pub fn site(world: &Arc<World>, x: i32, z: i32) -> Option<&'static str> {
    let c = world.cached_column(x, z);
    if !stream(&c) {
        return None;
    }
    if let Some(q) = jam(world, x.div_euclid(JAM.0), z.div_euclid(JAM.0))
        && (q.x - x).abs() <= 2
        && (q.z - z).abs() <= 2
    {
        return Some("jam");
    }
    let depth = c.water - c.bottom;
    // (a stream two blocks wide or more, on its own: not under a glacier)
    if !stream(&world.cached_column(x + 1, z)) && !stream(&world.cached_column(x - 1, z))
        || !stream(&world.cached_column(x, z + 1)) && !stream(&world.cached_column(x, z - 1))
        || [(0, 0), (16, 0), (-16, 0), (0, 16), (0, -16)].iter().any(|&(dx, dz)| super::glaciers::ice(world, x + dx, z + dz).0 > 0.0)
    {
        return None;
    }
    let cold = ecology::class(&c) <= 1 && !ecology::stand(world, x, z).snowy;
    if cold && c.temperature < -0.25 {
        let s = world.cached_column(x, z + 1);
        if !stream(&s) && s.water <= DRY && s.ground > c.water + 3.0 {
            return Some("ice");
        }
    }
    if let Some((turn, _)) = bend(world, x, z, &c)
        && turn > 0.3
        && depth >= 2.0
    {
        return Some("bar");
    }
    let speed = c.current[0].hypot(c.current[1]);
    (speed > RIFFLE.0 + 0.2 && depth <= RIFFLE.1 && depth >= 2.0).then_some("riffle")
}

/// For the scan: why stream columns fail a jam (width, grove, banks), as counts.
pub fn jam_stats(world: &Arc<World>, x: i32, z: i32, n: &mut [usize; 5]) {
    let c = world.cached_column(x, z);
    if !stream(&c) {
        return;
    }
    n[0] += 1;
    let (ux, uz) = (f64::from(c.current[0]), f64::from(c.current[1]));
    let across = if ux.abs() > uz.abs() { [0, 1] } else { [1, 0] };
    let side = |s: i32| (1..=JAM.1).find(|&d| !stream(&world.cached_column(x + s * d * across[0], z + s * d * across[1])));
    let (Some(a), Some(b)) = (side(-1), side(1)) else { n[1] += 1; return };
    if a + b - 1 > JAM.1 { n[1] += 1; return; }
    let grove = |s: i32, d: i32| ecology::stand(world, x + s * d * across[0], z + s * d * across[1]).grove;
    if grove(-1, a + 4).max(grove(1, b + 4)) < JAM.3 { n[2] += 1; return; }
    let bank = |s: i32, d: i32| world.cached_column(x + s * d * across[0], z + s * d * across[1]);
    let (ba, bb) = (bank(-1, a), bank(1, b));
    if ba.water > DRY || bb.water > DRY { n[3] += 1; return; }
    if ba.ground > c.water + 2.5 || bb.ground > c.water + 2.5 { n[4] += 1; }
}

/// For the scan: the log jams in the cells i0..i1 j0..j1.
pub fn jams_in(world: &Arc<World>, i0: i32, j0: i32, i1: i32, j1: i32) -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for j in j0..j1 {
        for i in i0..i1 {
            if let Some(q) = jam(world, i, j) {
                v.push((q.x, q.z));
            }
        }
    }
    v
}
