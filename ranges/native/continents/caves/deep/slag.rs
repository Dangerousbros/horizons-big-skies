//! The copper regions' slag streams (docs/caves.md 11): lava channels let into the caves' floors, as if the old
//! machine still ran its slag out. A stream wells up at a fissure (a magma block in the floor), runs along the floor
//! in a channel of basalt, and ends in a small pool; now and then a block of raw copper or raw iron lies at its end,
//! a small reward for following it.
//!
//! Safe to walk beside, and kept where it is:
//! - the lava is the floor's own level, never higher (nothing at head height);
//! - every block round each lava block, beside it and under it, is rock or the channel's rim (smooth basalt or
//!   blackstone, set where the floor was, or built up where the floor fell away, on rock), so no lava can flow;
//! - over it is air or rock; no water is beside it, over it or under it;
//! - it is wholly inside its chunk (two blocks from the sides at the least), and no structure (its box and the guard's
//!   margin) is within lava's fire reach (three aside, four up), so no mineshaft's wood can catch;
//! - it is set as worldgen sets it: no fluid ticks.

use super::super::Cell;
use super::hash3;
use super::region::Pen;

const LAVA: &str = "minecraft:lava";
const RIMS: [&str; 3] = ["minecraft:smooth_basalt", "minecraft:blackstone", "minecraft:smooth_basalt"];
const DIRS: [[i32; 3]; 4] = [[1, 0, 0], [0, 0, 1], [-1, 0, 0], [0, 0, -1]];

fn rock(pen: &Pen, q: [i32; 3]) -> bool {
    matches!(pen.vol.at(q[0], q[1], q[2]), Cell::Solid | Cell::Ore) && !pen.vol.guard_at(q)
}

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn inner(q: [i32; 3]) -> bool {
    (2..=13).contains(&q[0]) && (2..=13).contains(&q[2])
}

/// Whether local q may hold lava: rock now (so the channel is cut in the floor), rock under it, air or rock over
/// it, and no water beside, over or under it.
fn may_hold(pen: &Pen, q: [i32; 3]) -> bool {
    if !inner(q) || !rock(pen, q) || !rock(pen, add(q, [0, -1, 0])) {
        return false;
    }
    let over = pen.vol.at(q[0], q[1] + 1, q[2]);
    if !matches!(over, Cell::Air | Cell::Solid | Cell::Ore) || pen.vol.guard_at(add(q, [0, 1, 0])) {
        return false;
    }
    if !super::region::SIX.iter().all(|d| pen.vol.at(q[0] + d[0], q[1] + d[1], q[2] + d[2]) != Cell::Water) {
        return false;
    }
    // lava sets fire up to three blocks aside and four up: no structure (its box and the guard's margin round it)
    // within that reach, so no mineshaft's wood can catch
    for dy in 0..=4 {
        for dz in -3..=3 {
            for dx in -3..=3 {
                let r = [q[0] + dx, q[1] + dy, q[2] + dz];
                if (0..16).contains(&r[0]) && (0..16).contains(&r[2]) && pen.vol.guard_at(r) {
                    return false;
                }
            }
        }
    }
    true
}

/// The slag streams of a chunk of a copper region: `floors` its floor blocks (local), `near` how near the chamber
/// (0 far out, 1 at it). Returns the streams made and the raw blocks at their ends.
pub(super) fn streams(pen: &mut Pen, seed: u64, floors: &[[i32; 3]], near: f64) -> (usize, usize) {
    let (x0, z0) = (pen.chunk.x0, pen.chunk.z0);
    let roll = |salt: i32| hash3(seed, x0, salt, z0, 0xE100);
    // one stream in most chunks near the chamber, one in five far out
    let want = usize::from(roll(1) < 0.2 + 0.5 * near) + usize::from(roll(2) < near - 0.6);
    let (mut made, mut raw) = (0, 0);
    for &p in floors {
        if made >= want {
            break;
        }
        if let Some(r) = stream(pen, seed, p, [x0 + p[0], z0 + p[2]]) {
            made += 1;
            raw += usize::from(r);
        }
    }
    (made, raw)
}

/// A stream from the floor block at local p, if one fits: Some(whether a raw block lies at its end).
fn stream(pen: &mut Pen, seed: u64, p: [i32; 3], [wx, wz]: [i32; 2]) -> Option<bool> {
    let h = |s: u64| hash3(seed, wx, p[1], wz, s);
    // the air over the head, to see it by
    if !may_hold(pen, p) || pen.vol.headroom(p[0], p[1] + 1, p[2]) < 3 {
        return None;
    }
    let mut dir = (h(0xE101) * 4.0) as usize % 4;
    let len = 5 + (h(0xE102) * 9.0) as i32;
    let mut lava = vec![p];
    let mut cur = p;
    for k in 1..len {
        // a bend now and then, never back on itself
        if k > 2 && hash3(seed, wx, k, wz, 0xE103) < 0.25 {
            dir = if hash3(seed, wx, k, wz, 0xE104) < 0.5 { (dir + 1) % 4 } else { (dir + 3) % 4 };
        }
        let next = add(cur, DIRS[dir]);
        // the channel keeps its level, and never meets itself
        if !may_hold(pen, next) || lava.iter().any(|&q| (q[0] - next[0]).abs() + (q[2] - next[2]).abs() <= 1 && q != cur) {
            break;
        }
        lava.push(next);
        cur = next;
    }
    if lava.len() < 5 {
        return None;
    }
    // the end pool: the last block widened to either side
    let end = cur;
    let side = DIRS[(dir + 1) % 4];
    for q in [add(end, side), add(end, [-side[0], 0, -side[2]])] {
        if may_hold(pen, q) && !lava.contains(&q) {
            lava.push(q);
        }
    }
    // the fissure at the head: a magma block in the floor behind it
    let back = DIRS[(dir_at_head(&lava)) % 4];
    let fissure = [p[0] - back[0], p[1], p[2] - back[2]];
    if !inner(fissure) || !rock(pen, fissure) || lava.contains(&fissure) {
        return None;
    }
    // the rim: every block beside the lava at its level that isn't lava, rock now or built up on rock
    let mut rim: Vec<[i32; 3]> = Vec::new();
    for &q in &lava {
        for d in DIRS {
            let r = add(q, d);
            if lava.contains(&r) || r == fissure || rim.contains(&r) {
                continue;
            }
            let ok = rock(pen, r) || pen.vol.free(r[0], r[1], r[2]) && rock(pen, add(r, [0, -1, 0]));
            if !ok || !(1..=14).contains(&r[0]) || !(1..=14).contains(&r[2]) {
                return None;
            }
            rim.push(r);
        }
    }
    // the raw block at the end, sitting on the rim ahead of the pool (now and then)
    let ahead = add(end, DIRS[dir]);
    let over = add(ahead, [0, 1, 0]);
    let mut reward = h(0xE105) < 0.4 && rim.contains(&ahead) && pen.vol.free(over[0], over[1], over[2]) && rock(pen, ahead);
    // set it all
    pen.put(fissure[0], fissure[1], fissure[2], "minecraft:magma_block", Cell::Other);
    for (k, &r) in rim.iter().enumerate() {
        let b = RIMS[(hash3(seed, wx + k as i32, r[1], wz, 0xE106) * 3.0) as usize % 3];
        if pen.vol.at(r[0], r[1], r[2]) != Cell::Ore {
            pen.put(r[0], r[1], r[2], b, Cell::Solid);
        }
    }
    for &q in &lava {
        pen.put(q[0], q[1], q[2], LAVA, Cell::Lava);
    }
    if reward {
        let b = if h(0xE107) < 0.6 { "minecraft:raw_copper_block" } else { "minecraft:raw_iron_block" };
        reward = pen.put(over[0], over[1], over[2], b, Cell::Ore);
    }
    Some(reward)
}

/// The way the stream leaves its head (from its first block to its second).
fn dir_at_head(lava: &[[i32; 3]]) -> usize {
    let d = [lava[1][0] - lava[0][0], 0, lava[1][2] - lava[0][2]];
    DIRS.iter().position(|&e| e == d).unwrap_or(0)
}
