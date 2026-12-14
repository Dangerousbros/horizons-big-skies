//! The old machine in a copper region's caves (docs/caves.md 9): the caves grew round it, and what shows of it is set in
//! their rock. Denser near the trial chamber, sparse far out.
//!
//! - **Gears.** Wheels standing on a floor half sunk in it, or laid flat on a wall or a vault: a rim of cut copper with teeth, spokes of copper, a
//!   lit copper bulb at the hub (in a chiseled copper boss on the bigger ones), and grate panels in every other
//!   sector near the chamber. A wheel is always the bright (exposed) copper, and lights itself.
//! - **Conduits.** Lightning rods standing from floor to vault against a wall, a grate collar every fourth block.
//! - **Bulbs.** A few copper bulbs set in the walls, lit or dark.
//! - **Steam vents.** An aged (exposed, weathered or oxidized) waxed copper grate in the floor (on a levelled pad, a
//!   ledge or at a wall's foot), a magma block under
//!   it and air over it. Wilds can find a vent by that alone: a trial chamber's own grates over magma are unaged and
//!   walled in under tuff bricks.
//! - **Redstone.** Veins of redstone blocks in the rock, and broken mechanisms on the floor: a run of dust ending in
//!   a repeater, a lone lit redstone torch. Nothing that powers anything: no dust, repeater or bulb lies within
//!   QUIET of a redstone block or torch, so no block changes when its neighbours update.
//!
//! Everything copper is waxed, so it never ages. Every block is set through the restyling's pen, so it keeps
//! STRUCTURE_MARGIN off every structure piece, and its copper counts against the chunk's budget.

use super::super::Cell;
use super::region::{COPPER_PER_CHUNK, Pen, Region, SIX, Style};
use super::{STAGES, copper, hash3, noise3, state};

/// No dust, repeater or bulb lies within this many blocks (on every axis) of a redstone block or a lit torch.
pub const QUIET: i32 = 3;

/// The copper the machine may add to a chunk, over COPPER_PER_CHUNK: this at a region's edge, MACHINE_NEAR more at the
/// chamber.
pub const MACHINE_COPPER: u32 = 16;
pub const MACHINE_NEAR: u32 = 56;

/// Whether a block gives redstone power.
fn source(b: &str) -> bool {
    b.contains("redstone_block") || b.contains("redstone_torch") || b.contains("redstone_wall_torch")
}

/// Whether a block changes when powered.
fn sensitive(b: &str) -> bool {
    b.contains("redstone_wire") || b.contains("repeater") || b.contains("comparator") || b.contains("copper_bulb")
}

/// The ways along a plane: two axes square to `d`.
fn plane(d: [i32; 3]) -> ([i32; 3], [i32; 3]) {
    if d[1] != 0 {
        ([1, 0, 0], [0, 0, 1])
    } else if d[0] != 0 {
        ([0, 0, 1], [0, 1, 0])
    } else {
        ([1, 0, 0], [0, 1, 0])
    }
}

/// Which of the wheel's sectors between its spokes u v lies in (8 sectors in a wheel of radius 4 or more, else 4).
fn sector(u: i32, v: i32, rad: i32) -> i32 {
    let n = if rad >= 4 { 8.0 } else { 4.0 };
    let a = f64::from(v).atan2(f64::from(u)) + std::f64::consts::PI;
    (a / std::f64::consts::TAU * n).floor() as i32
}

/// A full copper block, waxed (the unaged one is `copper_block`, the aged ones `exposed_copper` and so on).
fn copper_block(stage: usize) -> &'static str {
    if stage == 0 { "minecraft:waxed_copper_block" } else { copper("copper", stage, true) }
}

fn add(a: [i32; 3], b: [i32; 3], k: i32) -> [i32; 3] {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

impl Pen<'_, '_> {
    /// Whether a block may go at local p: a source with nothing sensitive within QUIET of it, or the other way round.
    pub(super) fn quiet(&self, p: [i32; 3], b: &str) -> bool {
        let (src, sen) = (source(b), sensitive(b));
        if !src && !sen {
            return true;
        }
        for dy in -QUIET..=QUIET {
            for dz in -QUIET..=QUIET {
                for dx in -QUIET..=QUIET {
                    if let Some(n) = self.names.get(&[p[0] + dx, p[1] + dy, p[2] + dz]) {
                        if src && sensitive(n) || sen && source(n) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }
}

/// The machine in a chunk of a copper region: run before the surfaces are dressed, so the gears have the copper first.
/// `surfaces` are (local x y z, the way to the air); `strength` a block's region and strength.
pub(super) fn machinery(
    pen: &mut Pen,
    regions: &[std::sync::Arc<Region>],
    seed: u64,
    surfaces: &[([i32; 3], [i32; 3])],
    strength: &dyn Fn(i32, i32, i32) -> Option<(usize, f64)>,
) {
    let (x0, z0) = (pen.chunk.x0, pen.chunk.z0);
    // the copper surfaces, well inside their region
    let ours: Vec<([i32; 3], [i32; 3], usize)> = surfaces
        .iter()
        .filter_map(|&(p, d)| {
            let (k, w) = strength(p[0], p[1], p[2])?;
            (regions[k].style == Style::Copper && w > 0.45).then_some((p, d, k))
        })
        .collect();
    let Some(&(_, _, k)) = ours.first() else { return };
    let r = &regions[k];
    let (cx, cz) = (f64::from(x0) + 8.0, f64::from(z0) + 8.0);
    let near = 1.0 - ((cx - r.c[0]).hypot(cz - r.c[1]) / r.r).min(1.0);
    let stage = if near > 0.6 { 1 } else if near > 0.3 { 2 } else { 3 };
    let dens = 0.2 + 0.8 * near;
    pen.cap = COPPER_PER_CHUNK + MACHINE_COPPER + (f64::from(MACHINE_NEAR) * near) as u32;
    let roll = |salt: u64| hash3(seed, x0, salt as i32, z0, 0xD000 + salt);
    // the candidates in a fixed shuffled order
    let mut order: Vec<usize> = (0..ours.len()).collect();
    order.sort_by(|&a, &b| {
        let h = |i: usize| hash3(seed, x0 + ours[i].0[0], ours[i].0[1], z0 + ours[i].0[2], 0xD1);
        h(a).total_cmp(&h(b))
    });
    let walls = || order.iter().map(|&i| ours[i]).filter(|o| o.1[1] == 0);

    // steam vents first, a grate each, so the gears' copper never leaves them none: in a floor, on a ledge or at a
    // wall's foot; two or three a chunk near the chamber, thinning outward
    // up to three near the chamber, one or none far out; every surface of the chunk is tried until they are placed
    let vents = usize::from(roll(6) < 0.3 + 0.7 * dens) + usize::from(roll(7) < near) + usize::from(roll(10) < near - 0.4);
    let mut placed = 0;
    for &i in order.iter().rev() {
        if placed >= vents {
            break;
        }
        let (p, d, _) = ours[i];
        // the floor block the vent takes: the surface itself on a floor, the floor in front of a wall's foot
        let f = if d == [0, 1, 0] {
            p
        } else if d[1] == 0 {
            [p[0] + d[0], p[1] - 1, p[2] + d[2]]
        } else {
            continue;
        };
        // near the chamber a vent has a chimney of grates over it, and a bed of magma round it
        let hv = hash3(seed, x0 + f[0], f[1], z0 + f[2], 0xDD);
        let chimney = if near > 0.5 { 1 + i32::from(hv < 0.45) } else { i32::from(hv < 0.3) };
        if vent(pen, f, stage, chimney, near > 0.3 || hv > 0.6) {
            placed += 1;
        }
    }

    // gears: one in most chunks near the chamber, two at its door; one in five far out
    let gears = usize::from(roll(1) < 0.15 + 0.8 * near) + usize::from(roll(2) < near - 0.45);
    let mut placed = 0;
    for (n, &i) in order.iter().enumerate() {
        if placed >= gears || n > 160 {
            break;
        }
        let (p, d, _) = ours[i];
        let wx = x0 + p[0];
        let wz = z0 + p[2];
        let rad = 3 + i32::from(hash3(seed, wx, p[1], wz, 0xD2) < 0.5) + i32::from(near > 0.55 && hash3(seed, wx, p[1], wz, 0xD3) < 0.35);
        // on a floor the wheel stands, half sunk, open between its spokes; on a wall or a vault it is laid on the rock
        let done = if d == [0, 1, 0] { standing(pen, seed, p, [wx, wz], rad, stage, false) } else { wheel(pen, seed, p, [wx, wz], d, rad, stage, near > 0.4) };
        if done {
            placed += 1;
        }
    }

    // slag streams in the floors, after the gears (which stand in them)
    let floors: Vec<[i32; 3]> = order.iter().map(|&i| ours[i]).filter(|o| o.1 == [0, 1, 0]).map(|o| o.0).collect();
    super::slag::streams(pen, seed, &floors, near);

    // conduits up the walls
    let conduits = usize::from(roll(3) < 0.25 + 0.6 * dens) + usize::from(roll(4) < near - 0.3);
    let mut placed = 0;
    for o in walls() {
        if placed >= conduits {
            break;
        }
        if conduit(pen, o.0, o.1, stage) {
            placed += 1;
        }
    }

    // bulbs in the walls
    let bulbs = (dens * 3.0 * roll(5)).round() as usize;
    let mut placed = 0;
    for o in walls().skip(7) {
        if placed >= bulbs {
            break;
        }
        let [x, y, z] = o.0;
        if !pen.vol.free(x + o.1[0], y, z + o.1[2]) || !pen.vol.free(x + o.1[0], y - 1, z + o.1[2]) {
            continue;
        }
        let lit = hash3(seed, x0 + x, y, z0 + z, 0xD4) < 0.7;
        let b = state(format!("{}[lit={lit},powered=false]", copper("copper_bulb", stage.min(2), true)));
        if pen.quiet([x, y, z], b) && pen.vol.at(x, y, z) == Cell::Solid && pen.put(x, y, z, b, Cell::Other) {
            placed += 1;
        }
    }

    // redstone veins in the rock
    let cap = (1.0 + 4.0 * dens) as usize;
    let mut placed = 0;
    for &([x, y, z], _, _) in &ours {
        if placed >= cap {
            break;
        }
        let (fx, fy, fz) = (f64::from(x0 + x), f64::from(y), f64::from(z0 + z));
        if noise3(r.seed ^ 0xD5, fx, fy * 1.3, fz, 9.0).abs() > 0.03 + 0.02 * near {
            continue;
        }
        let b = "minecraft:redstone_block";
        if pen.vol.at(x, y, z) == Cell::Solid && pen.quiet([x, y, z], b) && pen.put(x, y, z, b, Cell::Other) {
            placed += 1;
        }
    }

    // broken mechanisms on the floor
    let wrecks = usize::from(roll(8) < 0.15 + 0.7 * dens) + usize::from(roll(9) < near - 0.4);
    let mut placed = 0;
    for &i in order.iter().skip(3) {
        if placed >= wrecks {
            break;
        }
        let ([x, y, z], d, _) = ours[i];
        if d != [0, 1, 0] {
            continue;
        }
        if mechanism(pen, seed, [x, y, z], [x0 + x, z0 + z]) {
            placed += 1;
        }
    }
}

/// The block of a gear wheel of radius `rad` at u v from its hub, if any: a lit bulb at the hub (in a chiseled boss on
/// the bigger ones), copper spokes, a cut copper rim with teeth (`turn` sets where they fall), and grate panels in
/// every other sector where `panels`.
fn disc(u: i32, v: i32, rad: i32, stage: usize, panels: bool, turn: f64) -> Option<&'static str> {
    let teeth = (std::f64::consts::TAU * f64::from(rad) / 2.2).round();
    let rho = f64::from(u * u + v * v).sqrt();
    let ang = f64::from(v).atan2(f64::from(u)) + turn;
    let tooth = (ang * teeth / std::f64::consts::TAU).rem_euclid(1.0) < 0.5;
    let spoke = u == 0 || v == 0 || rad >= 4 && u.abs() == v.abs();
    Some(if rho < 0.8 {
        // every hub a lit bulb: the wheel shows in the dark
        state(format!("{}[lit=true,powered=false]", copper("copper_bulb", 1, true)))
    } else if rad >= 4 && rho < 1.6 {
        copper("chiseled_copper", stage, true)
    } else if rho <= f64::from(rad) + 0.4 && rho > f64::from(rad) - 0.8 {
        copper("cut_copper", stage, true)
    } else if rho <= f64::from(rad) + 1.4 && rho > f64::from(rad) + 0.4 && tooth {
        copper("cut_copper", stage, true)
    } else if rho <= f64::from(rad) - 0.8 && spoke {
        copper_block(stage)
    } else if panels && rho <= f64::from(rad) - 0.8 && sector(u, v, rad) % 2 == 0 {
        state(format!("{}[waterlogged=false]", copper("copper_grate", stage, true)))
    } else {
        return None;
    })
}

/// A gear wheel of radius `rad` standing on the floor at local p, half sunk in it, as if the cave grew round it: its
/// plane upright, across x or z, lit at its hub and in its upper rim. Set only in the air; its lower part stays in the rock, which holds it. Only where
/// the air over the floor takes nearly all its upper half.
#[allow(clippy::too_many_arguments)]
fn standing(pen: &mut Pen, seed: u64, p: [i32; 3], [wx, wz]: [i32; 2], rad: i32, stage: usize, panels: bool) -> bool {
    let stage = stage.min(1);
    let across = if hash3(seed, wx, p[1], wz, 0xDC) < 0.5 { [1, 0, 0] } else { [0, 0, 1] };
    let hub = [p[0], p[1] + 1, p[2]];
    let turn = hash3(seed, wx, p[1], wz, 0xD6);
    let mut plan: Vec<([i32; 3], &'static str)> = Vec::new();
    let (mut upper, mut free, mut held) = (0, 0, 0);
    for v in -rad - 1..=rad + 1 {
        for u in -rad - 1..=rad + 1 {
            let Some(block) = disc(u, v, rad, stage, panels, turn) else { continue };
            let q = add(add(hub, across, u), [0, 1, 0], v);
            let here = pen.vol.at(q[0], q[1], q[2]);
            if v >= 0 {
                upper += 1;
            }
            if pen.vol.free(q[0], q[1], q[2]) {
                free += usize::from(v >= 0);
                plan.push((q, block));
            } else if here == Cell::Solid && !pen.vol.guard_at(q) {
                held += 1;
            } else if v >= 0 {
                // the upper half meets something that is neither air nor rock (or kept clear): no wheel here
                return false;
            }
        }
    }
    // lit bulbs in the upper rim too (three on a big wheel, one at the top of a small one), so the whole wheel shows
    // across a hall
    let bulb = state(format!("{}[lit=true,powered=false]", copper("copper_bulb", 1, true)));
    let angles: &[f64] = if rad >= 4 { &[35.0, 90.0, 145.0] } else { &[90.0] };
    for a in angles {
        let (u, v) = ((f64::from(rad) * a.to_radians().cos()).round() as i32, (f64::from(rad) * a.to_radians().sin()).round() as i32);
        let q = add(add(hub, across, u), [0, 1, 0], v);
        if let Some(e) = plan.iter_mut().find(|(r, b)| *r == q && b.contains("cut_copper")) {
            e.1 = bulb;
        }
    }
    // nearly all the upper half in the air, the hub in it, and the rock holding the rest
    if free * 10 < upper * 9 || held < 4 || !plan.iter().any(|&(q, _)| q == hub) || !plan.iter().all(|&(q, b)| pen.quiet(q, b)) {
        return false;
    }
    // and a block of air on either face of it, so it stands clear of the walls
    let face = [across[2], 0, across[0]];
    if plan.iter().filter(|(q, _)| q[1] > hub[1]).any(|&(q, _)| !pen.vol.air(q[0] + face[0], q[1], q[2] + face[2]) || !pen.vol.air(q[0] - face[0], q[1], q[2] - face[2])) {
        return false;
    }
    for (q, b) in plan {
        pen.put(q[0], q[1], q[2], b, Cell::Other);
    }
    true
}

/// A gear wheel of radius `rad` laid on the rock face at local p, whose air is the way `d`: a wall's, a vault's or a
/// floor's. Laid only where nearly all of it finds rock within three blocks behind the face.
#[allow(clippy::too_many_arguments)]
fn wheel(pen: &mut Pen, seed: u64, p: [i32; 3], [wx, wz]: [i32; 2], d: [i32; 3], rad: i32, stage: usize, panels: bool) -> bool {
    // a wheel keeps the bright copper wherever it is (weathered green is lost against the tuff)
    let stage = stage.min(1);
    let (u_ax, v_ax) = plane(d);
    let mut plan: Vec<([i32; 3], &'static str)> = Vec::new();
    let (mut cells, mut fit) = (0, 0);
    let turn = hash3(seed, wx, p[1], wz, 0xD6);
    for v in -rad - 1..=rad + 1 {
        for u in -rad - 1..=rad + 1 {
            let Some(block) = disc(u, v, rad, stage, panels, turn) else { continue };
            cells += 1;
            // laid on the rock's face: from two blocks out in the air back to the first solid block, three in at most
            let start = add(add(add(p, u_ax, u), v_ax, v), d, 2);
            for k in 0..6 {
                let q = add(start, d, -k);
                match pen.vol.at(q[0], q[1], q[2]) {
                    Cell::Air if k < 5 => continue,
                    Cell::Solid if k >= 1 && !pen.vol.guard_at(q) => {
                        plan.push((q, block));
                        fit += 1;
                    }
                    _ => {}
                }
                break;
            }
        }
    }
    if cells == 0 || fit * 10 < cells * 8 || !plan.iter().all(|&(q, b)| pen.quiet(q, b)) {
        return false;
    }
    for (q, b) in plan {
        pen.put(q[0], q[1], q[2], b, Cell::Other);
    }
    true
}

/// A conduit up the wall at local p (the wall's air the way `d`): lightning rods standing from the floor to the vault
/// in the air against the wall, a grate collar every fourth block. Only where the air there runs 4 to 14 high.
fn conduit(pen: &mut Pen, p: [i32; 3], d: [i32; 3], stage: usize) -> bool {
    let (x, z) = (p[0] + d[0], p[2] + d[2]);
    let mut lo = p[1];
    while pen.vol.free(x, lo - 1, z) {
        lo -= 1;
    }
    let mut hi = p[1];
    while pen.vol.free(x, hi + 1, z) {
        hi += 1;
    }
    let h = hi - lo + 1;
    if !pen.vol.free(x, p[1], z) || !(4..=14).contains(&h) || pen.vol.at(x, lo - 1, z) != Cell::Solid || pen.vol.at(x, hi + 1, z) != Cell::Solid {
        return false;
    }
    // the wall behind it all the way up
    if (lo..=hi).any(|y| pen.vol.at(p[0], y, p[2]) != Cell::Solid) {
        return false;
    }
    let rod = state(format!("minecraft:waxed_{}lightning_rod[facing=up,powered=false,waterlogged=false]", STAGES[stage]));
    let grate = state(format!("{}[waterlogged=false]", copper("copper_grate", stage, true)));
    for y in lo..=hi {
        let b = if (y - lo) % 4 == 2 { grate } else { rod };
        pen.put(x, y, z, b, Cell::Other);
    }
    true
}

/// A steam vent at the floor block f (local): an aged grate there, a magma block under it, two blocks of air over
/// it. The floor round it is levelled into a small pad: a side a block lower is filled up with tuff where solid
/// ground holds it, and a side open to a drop is left open (a vent on a ledge), so long as two sides stay solid.
fn vent(pen: &mut Pen, [x, y, z]: [i32; 3], stage: usize, chimney: i32, bed: bool) -> bool {
    if pen.vol.at(x, y, z) != Cell::Solid || pen.vol.guard_at([x, y, z]) || pen.vol.at(x, y - 1, z) != Cell::Solid || pen.vol.guard_at([x, y - 1, z]) {
        return false;
    }
    if pen.vol.headroom(x, y + 1, z) < 2 {
        return false;
    }
    let (mut solid, mut fill) = (0, Vec::new());
    for s in SIX.iter().filter(|s| s[1] == 0) {
        let (sx, sz) = (x + s[0], z + s[2]);
        match pen.vol.at(sx, y, sz) {
            Cell::Solid => solid += 1,
            Cell::Air if pen.vol.at(sx, y - 1, sz) == Cell::Solid && !pen.vol.guard_at([sx, y, sz]) => {
                fill.push([sx, y, sz]);
                solid += 1;
            }
            Cell::Air => {}
            _ => return false,
        }
    }
    if solid < 2 {
        return false;
    }
    let grate = state(format!("{}[waterlogged=false]", copper("copper_grate", stage.max(1), true)));
    if !pen.put(x, y - 1, z, "minecraft:magma_block", Cell::Other) {
        return false;
    }
    if !pen.put(x, y, z, grate, Cell::Other) {
        pen.put(x, y - 1, z, "minecraft:tuff", Cell::Solid);
        return false;
    }
    for q in fill {
        pen.put(q[0], q[1], q[2], "minecraft:polished_tuff", Cell::Solid);
    }
    // a chimney: more grates over it, where the air over it is tall enough to leave two blocks over the top
    let room = pen.vol.headroom(x, y + 1, z);
    for k in 1..=chimney {
        if room < k + 2 || !pen.vol.free(x, y + k, z) || !pen.put(x, y + k, z, grate, Cell::Other) {
            break;
        }
    }
    // a bed of magma: the floor beside it, glowing
    if bed {
        for s in SIX.iter().filter(|s| s[1] == 0) {
            let (sx, sz) = (x + s[0], z + s[2]);
            if pen.vol.at(sx, y, sz) == Cell::Solid && !pen.vol.guard_at([sx, y, sz]) && pen.vol.air(sx, y + 1, sz) {
                pen.put(sx, y, sz, "minecraft:magma_block", Cell::Other);
            }
        }
    }
    true
}

/// A broken mechanism on the floor at local p: a run of dust along the floor ending in a repeater, or a lone lit
/// redstone torch. The run follows the floor up or down a block a step, as dust does; the repeater wants level
/// ground under it and the cell before it.
fn mechanism(pen: &mut Pen, seed: u64, [x, y, z]: [i32; 3], [wx, wz]: [i32; 2]) -> bool {
    let h = |s: u64| hash3(seed, wx, y, wz, s);
    if h(0xD7) < 0.12 {
        let b = "minecraft:redstone_torch[lit=true]";
        return pen.vol.free(x, y + 1, z) && pen.quiet([x, y + 1, z], b) && pen.grow(x, y + 1, z, b);
    }
    let along_x = h(0xD8) < 0.5;
    let step = if along_x { [1, 0, 0] } else { [0, 0, 1] };
    let len = 1 + (h(0xD9) * 4.0) as i32;
    // each cell the air over the floor, a block up or down from the last at most
    let on_floor = |c: [i32; 3]| pen.vol.free(c[0], c[1], c[2]) && pen.vol.at(c[0], c[1] - 1, c[2]) == Cell::Solid;
    let mut cells = vec![[x, y + 1, z]];
    if !on_floor(cells[0]) {
        return false;
    }
    for _ in 0..len {
        let last = *cells.last().unwrap();
        let next = add(last, step, 1);
        let Some(c) = [0, 1, -1].iter().map(|&dy| [next[0], next[1] + dy, next[2]]).find(|&c| on_floor(c)) else { return false };
        // over a step the dust needs the air over the lower of the two
        if c[1] > last[1] && !pen.vol.air(last[0], last[1] + 1, last[2]) || c[1] < last[1] && !pen.vol.air(c[0], c[1] + 1, c[2]) {
            return false;
        }
        cells.push(c);
    }
    let n = cells.len();
    if cells[n - 1][1] != cells[n - 2][1] {
        return false;
    }
    let dust = state(format!(
        "minecraft:redstone_wire[east={e},north={n},power=0,south={n},west={e}]",
        e = if along_x { "side" } else { "none" },
        n = if along_x { "none" } else { "side" }
    ));
    let rep = state(format!(
        "minecraft:repeater[delay={},facing={},locked=false,powered=false]",
        1 + (h(0xDA) * 4.0) as i32,
        if along_x { "west" } else { "north" }
    ));
    let plan: Vec<([i32; 3], &'static str)> = cells.iter().enumerate().map(|(k, &c)| (c, if k as i32 == len { rep } else { dust })).collect();
    if !plan.iter().all(|&(c, b)| pen.quiet(c, b)) {
        return false;
    }
    for (c, b) in plan {
        // a gap or two where the dust has worn away
        if b == dust && hash3(seed, wx + c[0] - x, c[1], wz + c[2] - z, 0xDB) < 0.15 {
            continue;
        }
        pen.grow(c[0], c[1], c[2], b);
    }
    true
}
