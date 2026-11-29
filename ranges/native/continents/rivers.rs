//! River detail (docs/small-scale.md item 6), built at decoration (detail.rs): what a stream's bends, shallows and
//! banks hold. The water itself is never moved: its surface stays the map's (the water probe's checks), and nothing
//! grown lies in it.
//!
//! - Gravel bars on the inside of a bend: the bed raised to a block under the water near the inner bank (seen through
//!   the shallows), and the inner bank's ground gravel for a few blocks up from the water.
//! - Riffles: where the current runs fast over a shallow bed, its bed cobbles and stones standing on it under the water.
//! - Driftwood: stripped logs stranded on the bars, along the flow.
//! - Log jams: rare (a JAM.0 cell, JAM.2 of the time), on a small stream (JAM.1 wide at most) through a wood whose
//!   trees stand on both banks: a fallen tree of the banks' wood lying on the water across the stream or slanting into
//!   it, its torn-up root plate on its bank; where the channel narrows or bends, two or three logs caught together.
//!   Moss, leaf litter or the crown's leaves on them. Nothing in the water: the stream runs on under them.
//! - Margin ice in the cold country: the water's top frozen along the bank on the south of a stream (the bank shades
//!   it from the sun) where the country is cold but not frozen over.
use super::{Column, DRY, World, ecology, ops};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// A bend: the turn of the current over BEND.0 blocks downstream it needs (the cross product of the two unit
/// currents); a bar lies within BEND.1 blocks of the inner bank.
const BEND: (f64, f64, f64) = (5.0, 0.12, 2.5);
/// Riffles: the current's speed they need (blocks a second), and the depth at most.
const RIFFLE: (f32, f32) = (0.55, 2.5);
/// Log jams: the cell (blocks), the stream's width at most, the share of cells with one, the grove both banks need,
/// and how far up and down the stream they need it.
const JAM: (i32, i32, f64, f32, i32) = (96, 4, 0.45, 0.5, 10);

/// A log jam: the stream column it lies across, the water's top there, the way across (unit, on the nearer axis) and
/// down the flow, the banks' distances either side (the first dry column), the banks' wood (its log), whether it is a
/// pile (two or three logs: the channel narrows or bends there).
#[derive(Clone, Copy)]
struct Jam {
    x: i32,
    z: i32,
    wt: i32,
    across: [i32; 2],
    along: [i32; 2],
    reach: (i32, i32),
    log: &'static str,
    pile: bool,
    seed: u64,
}

thread_local! {
    static JAMS: RefCell<HashMap<(u64, i32, i32), Option<Jam>>> = RefCell::new(HashMap::new());
}

/// The log jam in cell i j, if any: its cell's find, unless a neighbouring cell's ranks above it and lies within a cell
/// of it (so two never lie together).
fn jam(world: &Arc<World>, i: i32, j: i32) -> Option<Jam> {
    let q = found(world, i, j)?;
    let rank = |i: i32, j: i32| unit(world.seed(), i, j, 23);
    for (di, dj) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
        if rank(i + di, j + dj) > rank(i, j)
            && let Some(p) = found(world, i + di, j + dj)
            && (p.x - q.x).abs().max((p.z - q.z).abs()) < JAM.0
        {
            return None;
        }
    }
    Some(q)
}

fn found(world: &Arc<World>, i: i32, j: i32) -> Option<Jam> {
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

/// A stream column a jam may lie across: a small stream's, its banks dry and low (not far over the water). Its way
/// across and its banks' distances.
fn jam_spot(world: &Arc<World>, x: i32, z: i32) -> Option<([i32; 2], i32, i32)> {
    let c = world.cached_column(x, z);
    if !stream(&c) || ecology::class(&c) > 2 {
        return None;
    }
    let (ac, a, b) = across(world, x, z, &c, JAM.1)?;
    if a + b - 1 > JAM.1 {
        return None;
    }
    let bank = |s: i32, d: i32| world.cached_column(x + s * d * ac[0], z + s * d * ac[1]);
    let (ba, bb) = (bank(-1, a), bank(1, b));
    (ba.water <= DRY && bb.water <= DRY && ba.ground <= c.water + 2.5 && bb.ground <= c.water + 2.5).then_some((ac, a, b))
}

fn find_jam(world: &Arc<World>, i: i32, j: i32) -> Option<Jam> {
    let seed = world.seed();
    if unit(seed, i, j, 20) > JAM.2 {
        return None;
    }
    // (a stream near: one of the cell's sixteenths' middles within its reach of water)
    let q = JAM.0 / 4;
    if !(0..16).any(|k| world.cached_column(i * JAM.0 + (k % 4) * q + q / 2, j * JAM.0 + (k / 4) * q + q / 2).to_water < q as f32) {
        return None;
    }
    // the spots, ranked by a hash with the narrows and bends first; the first few tried for a wood on both banks
    let mut spots = Vec::new();
    for z in (j * JAM.0 + 2..(j + 1) * JAM.0 - 2).step_by(3) {
        for x in (i * JAM.0 + 2..(i + 1) * JAM.0 - 2).step_by(3) {
            let Some((ac, a, b)) = jam_spot(world, x, z) else { continue };
            let c = world.cached_column(x, z);
            let pinch = a + b - 1 <= 2 || bend(world, x, z, &c).is_some();
            spots.push((unit(seed, x, z, 21) + f64::from(u8::from(pinch)), x, z, ac, a, b, pinch, c.water));
        }
    }
    spots.sort_by(|p, q| q.0.total_cmp(&p.0));
    for &(_, x, z, across, a, b, pinch, water) in spots.iter().take(6) {
        // (not in or by a geothermal patch: its trees are cleared there)
        if super::detail::geo_near(world, x, z) && !super::geothermal::sites_near(world, x, z).is_empty() {
            continue;
        }
        let Some(log) = wooded(world, x, z, across, a, b) else { continue };
        // (and the wood along the stream either way, not a grove's edge or a clump)
        let along = [across[1], across[0]];
        let grove = |o: i32, s: i32, d: i32| {
            let st = ecology::stand(world, x + o * along[0] + s * d * across[0], z + o * along[1] + s * d * across[1]);
            st.grove >= JAM.3 && !st.burnt
        };
        if ![-JAM.4, JAM.4].iter().all(|&o| grove(o, -1, a + 2) && grove(o, 1, b + 2)) {
            continue;
        }
        let s = ops::mix(&[seed, i as u64, j as u64, 0x7A]);
        return Some(Jam {
            x,
            z,
            wt: water.ceil() as i32 - 1,
            across,
            along,
            reach: (a, b),
            log,
            pile: pinch && s % 5 < 3,
            seed: s,
        });
    }
    None
}

/// A log's name with its axis ('x' or 'z'), stripped (weathered, its bark gone) or not.
fn log_name(log: &str, stripped: bool, axis: char) -> &'static str {
    let wood = log.trim_start_matches("minecraft:");
    leak(format!("minecraft:{}{wood}[axis={axis}]", if stripped { "stripped_" } else { "" }))
}

/// One log of a jam, across the stream from `from` to `to` (blocks out from the jam's column across, negative the
/// first bank), `off` blocks down the flow and slanting a block further down it every `slant` blocks (0 not at all;
/// negative up the flow), `lift` over the water's top block. Its columns and their lifts.
fn trunk(q: &Jam, from: i32, to: i32, off: i32, slant: i32, lift: i32) -> Vec<(i32, i32, i32)> {
    let step = if to >= from { 1 } else { -1 };
    let at = |d: i32, o: i32| (q.x + d * q.across[0] + o * q.along[0], q.z + d * q.across[1] + o * q.along[1]);
    let mut v = Vec::new();
    let mut prev = None;
    let mut d = from;
    loop {
        let k = (d - from).abs();
        let o = off + if slant != 0 { k / slant.abs() * slant.signum() } else { 0 };
        // (at a jog the log's last column carried over too, so the log stays joined along its side)
        if let Some(p) = prev
            && p != o
        {
            let (x, z) = at(d, p);
            v.push((x, z, lift));
        }
        let (x, z) = at(d, o);
        v.push((x, z, lift));
        prev = Some(o);
        if d == to {
            break;
        }
        d += step;
    }
    v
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
    let pad = JAM.1 + 6;
    let inside = |x: i32, z: i32| (x0..x0 + 16).contains(&x) && (z0..z0 + 16).contains(&z);
    for j in (z0 - pad).div_euclid(JAM.0)..=(z0 + 15 + pad).div_euclid(JAM.0) {
        for i in (x0 - pad).div_euclid(JAM.0)..=(x0 + 15 + pad).div_euclid(JAM.0) {
            let Some(q) = jam(world, i, j) else { continue };
            if (q.x - x0 - 8).abs() > 8 + pad || (q.z - z0 - 8).abs() > 8 + pad {
                continue;
            }
            let r = |k: u64| ops::mix(&[q.seed, k]);
            let axis = if q.across[0] == 1 { 'x' } else { 'z' };
            // the fallen tree: its root end on one bank's first dry column (its root plate one out), across to the far
            // bank's (or one out); or, a time in three, slanting into the stream from its bank and ending in the water
            let root = if r(1) % 2 == 0 { -1 } else { 1 };
            let (near, far) = if root < 0 { (q.reach.0, q.reach.1) } else { (q.reach.1, q.reach.0) };
            let into = !q.pile && r(2) % 3 == 0;
            let from = root * near;
            let to = if into { -root * (far - 2).max(0) } else { -root * (far + (r(4) % 2) as i32) };
            let slant = match (into, r(5) % 6) {
                (true, k) => if k % 2 == 0 { 2 } else { -2 },
                (false, 0 | 1) => 0,
                (false, 2) => 2,
                (false, 3) => -2,
                (false, 4) => 3,
                (false, _) => -3,
            };
            // (an old one, weathered: stripped, and its root plate mostly gone)
            let old = r(7) % 4 == 0;
            let mut logs = vec![(trunk(&q, from, to, 0, slant, 1), log_name(q.log, old, axis))];
            if q.pile {
                // a second log caught against it on its upstream side, from the far bank part way across; perhaps a
                // third on the two, short, along the flow
                let back = -root * (far + (r(8) % 2) as i32);
                let reach = back + root * (q.reach.0 + q.reach.1 - 2).max(1);
                logs.push((trunk(&q, back, reach, -1, 0, 1), log_name(q.log, r(9) % 2 == 0, axis)));
                if r(10) % 2 == 0 {
                    let d = (r(11) % 3) as i32 - 1;
                    let a2 = if axis == 'x' { 'z' } else { 'x' };
                    let top: Vec<_> = (-1..=0)
                        .map(|o| (q.x + d * q.across[0] + o * q.along[0], q.z + d * q.across[1] + o * q.along[1], 2))
                        .collect();
                    logs.push((top, log_name(q.log, r(12) % 2 == 0, a2)));
                }
            }
            // on the tree: moss, or leaf litter, or (a fresh fall) its crown's leaves at its far end
            let leaves = leak(format!("{}[persistent=true]", q.log.replace("_log", "_leaves")));
            let cover = r(13) % 3;
            for (n, (cols, name)) in logs.iter().enumerate() {
                for (k, &(x, z, lift)) in cols.iter().enumerate() {
                    if !inside(x, z) {
                        continue;
                    }
                    let mut y = q.wt + lift;
                    if !stream(&world.cached_column(x, z)) {
                        // a bank: the log rests on it (a block up where the bank stands a block over the water), or
                        // runs into it
                        let Some(g) = ground(x, z) else { continue };
                        if g >= y {
                            if lift == 1 && g == y {
                                y = g + 1;
                            } else {
                                continue;
                            }
                        }
                        if g < y - 2 {
                            continue;
                        }
                    }
                    if block([x, y, z]) != 0 {
                        continue;
                    }
                    out.push(([x, y, z], name));
                    if n == 0 && block([x, y + 1, z]) == 0 {
                        let u = unit(q.seed, x, z, 22);
                        if cover == 0 && u < 0.5 {
                            out.push(([x, y + 1, z], "minecraft:moss_carpet"));
                        } else if cover == 1 && u < 0.3 {
                            out.push(([x, y + 1, z], "minecraft:leaf_litter[facing=north,segment_amount=3]"));
                        } else if cover == 2 && !into && !old && k + 2 >= cols.len() {
                            out.push(([x, y + 1, z], leaves));
                        }
                    }
                }
            }
            // the root plate on the root end's bank: rooted dirt two high, a column out past the log
            if !old || r(14) % 2 == 0 {
                let d = from + root;
                let (x, z) = (q.x + d * q.across[0], q.z + d * q.across[1]);
                if inside(x, z)
                    && !stream(&world.cached_column(x, z))
                    && let Some(g) = ground(x, z)
                    && g <= q.wt + 2
                {
                    for y in g + 1..=g + 2 {
                        if block([x, y, z]) == 0 {
                            out.push(([x, y, z], "minecraft:rooted_dirt"));
                        }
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

/// For the scan: why stream columns fail a jam (no current or too wide, a bank wet or high, no wood on both banks;
/// and those that pass), as counts.
pub fn jam_stats(world: &Arc<World>, x: i32, z: i32, n: &mut [usize; 5]) {
    let c = world.cached_column(x, z);
    if !stream(&c) {
        return;
    }
    n[0] += 1;
    let Some((ac, a, b)) = across(world, x, z, &c, JAM.1) else {
        n[1] += 1;
        return;
    };
    if a + b - 1 > JAM.1 {
        n[1] += 1;
    } else if jam_spot(world, x, z).is_none() {
        n[2] += 1;
    } else if wooded(world, x, z, ac, a, b).is_none() {
        n[3] += 1;
    } else {
        n[4] += 1;
    }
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

/// A stream column's way across the flow (on the nearer axis) and its banks' distances either side (the first dry
/// column), if both lie within `max`.
fn across(world: &Arc<World>, x: i32, z: i32, c: &Column, max: i32) -> Option<([i32; 2], i32, i32)> {
    let (ux, uz) = (f64::from(c.current[0]), f64::from(c.current[1]));
    if ux.hypot(uz) < 1e-3 {
        return None;
    }
    let across = if ux.abs() > uz.abs() { [0, 1] } else { [1, 0] };
    let side = |s: i32| (1..=max).find(|&d| !stream(&world.cached_column(x + s * d * across[0], z + s * d * across[1])));
    Some((across, side(-1)?, side(1)?))
}

/// The wood standing on both banks of a stream (its log), if it is a wood: the stand a block or two past either bank
/// a grove (so its trees stand there: ecology's stock_chance), neither burnt nor stony, and its biome a wood's (not a
/// plain, a meadow or a savanna with a tree or two).
fn wooded(world: &Arc<World>, x: i32, z: i32, across: [i32; 2], a: i32, b: i32) -> Option<&'static str> {
    let mut log = None;
    for (s, d) in [(-1, a), (1, b)] {
        for k in [1, 3] {
            let st = ecology::stand(world, x + s * (d + k) * across[0], z + s * (d + k) * across[1]);
            let name = ecology::NAMES[st.biome?];
            if st.grove < JAM.3 || st.burnt || st.stony || ["plains", "meadow", "savanna"].iter().any(|n| name.contains(n)) {
                return None;
            }
            log = log.or(super::forest::wood(name).map(|w| w.0));
        }
    }
    log
}

/// For the scan: the streams' length (km) in x0..x1 z0..z1, from a sample every 4 blocks (each stream column its
/// share of the stream's width across): all of them, the small ones (JAM.1 wide at most), and the small ones through
/// a wood (`wooded`); and the log jams lying there.
pub fn jam_survey(world: &Arc<World>, x0: i32, z0: i32, x1: i32, z1: i32) -> ([f64; 3], usize) {
    let mut km = [0.0; 3];
    for z in (z0..z1).step_by(4) {
        for x in (x0..x1).step_by(4) {
            let c = world.cached_column(x, z);
            if !stream(&c) {
                continue;
            }
            let Some((ac, a, b)) = across(world, x, z, &c, 24).or(Some(([1, 0], 12, 13))) else { continue };
            let w = a + b - 1;
            km[0] += 16.0 / f64::from(w) / 1e3;
            if w <= JAM.1 {
                km[1] += 16.0 / f64::from(w) / 1e3;
                if wooded(world, x, z, ac, a, b).is_some() {
                    km[2] += 16.0 / f64::from(w) / 1e3;
                }
            }
        }
    }
    let n = jams_in(world, x0.div_euclid(JAM.0), z0.div_euclid(JAM.0), x1.div_euclid(JAM.0), z1.div_euclid(JAM.0)).len();
    (km, n)
}
