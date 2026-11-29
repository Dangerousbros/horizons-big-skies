//! Glaciers (docs/small-scale.md item 2), built at decoration (detail.rs) on the generated ground: the map's 4-block
//! lattice can't hold a crevasse or a moraine's crest, and the ice is a body over the ground, not the ground.
//!
//! - Valley glaciers lie in the heads and upper reaches of the cold ranges' glacial troughs (tile::glacial_troughs):
//!   where a trough's floor (Column::trough) lies over the glacier's line (ELA, about the snow line, wavering by a slow
//!   noise), a tongue of ice over the floor, its margin a little way up the walls (where the floor share falls to
//!   WIDTH.0, wobbling), convex across (it thins faster than the walls rise), VALLEY.0 thick at the snout to VALLEY.2 at VALLEY.3 blocks of height
//!   up the valley, its surface falling down the valley with the floor, well under the trough's shoulders. The snout
//!   is lobed (LOBE: the line's own small wobble, in blocks along the floor) and steep. The lower trough stays open,
//!   with its stream, moraines and lake. Packed ice with blue ice deep in it (seen in the crevasses), snow on it over
//!   the snow line, grit on its tongue near the snout. The trough's stream runs under it: the ice takes the water's
//!   place, and the stream comes out of the snout's foot.
//! - Crevasses: slots across the flow, a block wide, CREVASSE.0 apart, down to CREVASSE.1 deep, where the ice is thick
//!   and the floor falls (it stretches there).
//! - Moraines: a bank of gravel, cobble and andesite along the ice's edge, MORAINE blocks out from it (laterals on the
//!   walls, a terminal across the floor in front of the snout), never on the stream.
//! - A proglacial lake below each snout: on the stream at its level there (so the stream runs into it and out of it
//!   with no fall), its bed pale clay, a bank of moraine gravel raised wherever its rim stands lower than its water.
//! - Cirque glaciers: in each CIRQUE_CELL cell, the deepest shaded (north-facing) bowl over the glacier line, off the
//!   troughs, holds a small glacier CIRQUE.2 blocks round, tucked into the bowl.
use super::{Column, DRY, World, ops, surface};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// The glacier's line under the snow line (blocks), and its noise (blocks, period).
const ELA: (f64, f64, f64) = (10.0, 10.0, 700.0);
/// A valley glacier: its snout's thickness (and how much that varies), its thickness at most, the height over the line
/// it reaches that in.
const VALLEY: (f64, f64, f64, f64) = (7.0, 3.0, 16.0, 45.0);
/// A valley glacier across its trough: the floor share (Column::trough) at its margin, and how much a noise moves that.
const WIDTH: (f64, f64) = (0.72, 0.1);
/// The snout's lobes: how far (blocks along the floor) a small noise moves the glacier's line.
const LOBE: f64 = 10.0;
/// The ice's surface is the mean of the ground plus its depth over this radius (blocks).
const SMOOTH: f64 = 4.0;
/// The trough floor share under which there is no valley ice.
const FLOOR: (f64, f64) = (0.45, 0.8);
/// The ring (blocks) a trough's floor level is found on, for the glacier's line.
const FLOOR_RING: f64 = 24.0;
/// The floor share is read up to WARP blocks off (a noise), so the ice's margin wanders.
const WARP: f64 = 14.0;
/// Crevasses: their spacing along the flow, their depth at most.
const CREVASSE: (f64, f64) = (8.0, 7.0);
/// A moraine's crest: how far out from the ice, its half width, its height.
const MORAINE: (f64, f64, f64) = (4.0, 2.5, 2.6);
/// A cirque glacier: the bowl's depth it needs (blocks under its 26-block ring's mean), its thickness at most, its
/// radius (least and most), how far its ice climbs the bowl's back (blocks over the bowl's floor).
const CIRQUE: (f64, f64, (f64, f64), f64) = (5.0, 7.0, (15.0, 38.0), 9.0);
/// The cells a cirque is looked for in (blocks).
const CIRQUE_CELL: i32 = 112;
/// A proglacial lake: its radius, how far below the snout its middle lies, how deep.
const LAKE: (f64, f64, f64) = (11.0, 13.0, 3.0);
/// The cells a snout is looked for in (blocks).
const SNOUT_CELL: i32 = 64;

/// The glacier's line at a column.
pub fn ela(world: &World, x: i32, z: i32, c: &Column) -> f64 {
    surface::snow_line(f64::from(c.temperature)) - ELA.0
        + ELA.1 * ops::fbm(world.seed() ^ 0x61AC, f64::from(x), f64::from(z), ELA.2, 2)
}

/// The ice at a column: its thickness over the ground (0 for none), and whether it is a valley glacier's.
pub fn ice(world: &Arc<World>, x: i32, z: i32) -> (f64, bool) {
    let c = world.cached_column(x, z);
    ice_at(world, x, z, &c)
}

fn ice_at(world: &Arc<World>, x: i32, z: i32, c: &Column) -> (f64, bool) {
    let Some(over) = over_line(world, x, z, c) else { return (0.0, false) };
    let t = valley_at(world, x, z, c, over);
    if t > 0.0 {
        return (t, true);
    }
    // a cirque glacier, tucked into its bowl
    if over > 0.0 && c.trough < 0.15 {
        let t = cirque_ice(world, x, z, c);
        if t > 0.0 {
            return (t, false);
        }
    }
    (0.0, false)
}

/// How far the ground stands over the glacier's line (None well under it, or low or near the sea).
fn over_line(world: &World, x: i32, z: i32, c: &Column) -> Option<f64> {
    // (the cold country only: a high top in the temperate country has no ice)
    if c.ground < 100.0 || c.to_sea < 64.0 || super::ecology::class(c) > 1 {
        return None;
    }
    let over = f64::from(c.ground) - ela(world, x, z, c);
    (over >= -12.0).then_some(over)
}

/// The valley ice's depth a column would have on its own (0 off a trough's floor, under the line, in the warm, or
/// out past the tongue's margin).
fn depth_at(world: &Arc<World>, x: i32, z: i32, c: &Column) -> f64 {
    if c.ground < 100.0 || c.to_sea < 64.0 || super::ecology::class(c) > 1 {
        return 0.0;
    }
    let (s, fx, fz) = (world.seed(), f64::from(x), f64::from(z));
    // the floor share read a little way off (a warp), so the margin wanders and never follows the map's cells
    let (wx, wz) = (
        WARP * ops::perlin(s ^ 0x1CE5, fx / 23.0, fz / 23.0),
        WARP * ops::perlin(s ^ 0x1CE6, fx / 23.0, fz / 23.0),
    );
    let trough = f64::from(world.cached_column(x + wx.round() as i32, z + wz.round() as i32).trough);
    if trough < FLOOR.0 {
        return 0.0;
    }
    // the line, its lobes a small noise moving it along the floor (by the floor's fall)
    let fall = f64::from(c.slope).clamp(0.03, 0.4);
    let line = ela(world, x, z, c) - LOBE * fall * ops::perlin(s ^ 0x1CE3, fx / 13.0, fz / 13.0);
    if f64::from(c.ground) < line {
        return 0.0;
    }
    // (the floor's height, not the column's: the ice up a trough's walls or a head's bowl is the floor's glacier's, so
    // none where the floor is under the line; the floor the mean of the lowest three of the column and a ring
    // FLOOR_RING round)
    let mut g = [0.0f64; 9];
    g[0] = f64::from(c.ground);
    for k in 0..8 {
        let a = k as f64 * std::f64::consts::FRAC_PI_4;
        g[k + 1] = f64::from(world.cached_column(x + (FLOOR_RING * a.cos()).round() as i32, z + (FLOOR_RING * a.sin()).round() as i32).ground);
    }
    g.sort_by(f64::total_cmp);
    let over = (g[0] + g[1] + g[2]) / 3.0 - line;
    if over < 0.0 {
        return 0.0;
    }
    let snout = VALLEY.0 + VALLEY.1 * ops::perlin(s ^ 0x1CE4, fx / 19.0, fz / 19.0);
    let core = snout + (VALLEY.2 - snout) * super::smooth(0.0, VALLEY.3, over);
    // across the trough: in full over its floor, thinning up its walls (the floor share falling) faster than they rise,
    // so its surface falls to its margins (convex across); the margin wobbling by a noise
    let edge = WIDTH.0
        + WIDTH.1 * ops::perlin(s ^ 0x1CE1, fx / 41.0, fz / 41.0)
        + 1.5 * WIDTH.1 * ops::perlin(s ^ 0x1CE2, fx / 10.0, fz / 10.0);
    let across = super::smooth(edge, edge + 0.2, trough).sqrt();
    if across <= 0.0 {
        return 0.0;
    }
    core * across
}

/// A valley glacier's thickness on a trough's floor (0 for none): its surface the mean over SMOOTH blocks round of
/// the ground plus the ice's depth there (none off the glacier), so the ice lies level over the ground's steps and
/// thins out toward its every edge, never standing as a wall over a drop.
fn valley_at(world: &Arc<World>, x: i32, z: i32, c: &Column, _over: f64) -> f64 {
    // (iced where it is itself or where most of its ring is: the stream's slot through the ice is roofed over)
    let d0 = depth_at(world, x, z, c);
    let mut sum = f64::from(c.ground) + d0;
    let mut iced = u32::from(d0 >= 1.5);
    for k in 0..8 {
        let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
        let (ex, ez) = (x + (SMOOTH * a.cos()).round() as i32, z + (SMOOTH * a.sin()).round() as i32);
        let e = world.cached_column(ex, ez);
        let d = depth_at(world, ex, ez, &e);
        iced += u32::from(d >= 1.5);
        sum += f64::from(e.ground) + d;
        if k == 3 && iced == 0 {
            return 0.0;
        }
    }
    if d0 < 1.5 && iced < 6 {
        return 0.0;
    }
    let t = sum / 9.0 - f64::from(c.ground);
    if t >= 2.0 { t.min(VALLEY.2 + 2.0) } else { 0.0 }
}

/// A valley glacier's thickness at a column (0 for none).
pub fn valley(world: &Arc<World>, x: i32, z: i32) -> f64 {
    let c = world.cached_column(x, z);
    over_line(world, x, z, &c).map_or(0.0, |o| valley_at(world, x, z, &c, o))
}

/// The mean ground on a ring about x z, and how much it rises to the south over the north (a rise over run: the
/// ground falls to the north, a shaded face).
fn ring(world: &Arc<World>, x: i32, z: i32, r: f64) -> (f64, f64) {
    let mut sum = 0.0;
    let mut tilt = 0.0;
    for k in 0..8 {
        let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
        let g = f64::from(world.cached_column(x + (r * a.cos()).round() as i32, z + (r * a.sin()).round() as i32).ground);
        sum += g;
        tilt += g * a.sin();
    }
    (sum / 8.0, tilt / (2.0 * r))
}

/// A cirque: its bowl's middle, floor, radius.
#[derive(Clone, Copy, Debug)]
struct Cirque {
    x: i32,
    z: i32,
    floor: f64,
    r: f64,
}

thread_local! {
    static CIRQUES: RefCell<HashMap<(u64, i32, i32), Option<Cirque>>> = RefCell::new(HashMap::new());
}

/// The cirque in cell i j: its deepest shaded bowl over the line, off the troughs, if any.
fn cirque(world: &Arc<World>, i: i32, j: i32) -> Option<Cirque> {
    let key = (world.seed(), i, j);
    if let Some(q) = CIRQUES.with_borrow(|m| m.get(&key).copied()) {
        return q;
    }
    let found = find_cirque(world, i, j);
    CIRQUES.with_borrow_mut(|m| {
        if m.len() > 20_000 {
            m.clear();
        }
        m.insert(key, found);
    });
    found
}

fn find_cirque(world: &Arc<World>, i: i32, j: i32) -> Option<Cirque> {
    let (x0, z0) = (i * CIRQUE_CELL, j * CIRQUE_CELL);
    let mid = world.cached_column(x0 + CIRQUE_CELL / 2, z0 + CIRQUE_CELL / 2);
    if mid.ground < 100.0 || f64::from(mid.ground) < ela(world, x0, z0, &mid) - 80.0 {
        return None;
    }
    let mut best: Option<(f64, Cirque)> = None;
    for z in (z0 + 4..z0 + CIRQUE_CELL).step_by(8) {
        for x in (x0 + 4..x0 + CIRQUE_CELL).step_by(8) {
            let c = world.cached_column(x, z);
            let Some(over) = over_line(world, x, z, &c) else { continue };
            if over < 4.0 || c.trough > 0.1 || c.slope > 0.8 || c.water > DRY {
                continue;
            }
            // (a bowl: low against the near ring and the far one, its ring falling to the north: shaded)
            let (far, north) = ring(world, x, z, 26.0);
            let bowl = far - f64::from(c.ground);
            let shade = super::smooth(0.08, 0.35, north);
            if bowl < CIRQUE.0 || shade <= 0.0 || ring(world, x, z, 12.0).0 - f64::from(c.ground) < 2.0 {
                continue;
            }
            let score = bowl * shade;
            if best.is_none_or(|(b, _)| score > b) {
                let u = (ops::mix(&[world.seed() ^ 0xC12E, x as u64, z as u64]) >> 11) as f64 / (1u64 << 53) as f64;
                let big = super::smooth(CIRQUE.0, 3.0 * CIRQUE.0, bowl).max(0.3);
                let r = CIRQUE.2.0 + (CIRQUE.2.1 - CIRQUE.2.0) * u * big;
                best = Some((score, Cirque { x, z, floor: f64::from(c.ground), r }));
            }
        }
    }
    best.map(|(_, q)| q)
}

/// A cirque glacier's thickness at a column (0 for none): within its bowl's wobbling outline, not far up its back.
fn cirque_ice(world: &Arc<World>, x: i32, z: i32, c: &Column) -> f64 {
    let reach = CIRQUE.2.1 as i32 * 2;
    let (i0, j0) = ((x - reach).div_euclid(CIRQUE_CELL), (z - reach).div_euclid(CIRQUE_CELL));
    let (i1, j1) = ((x + reach).div_euclid(CIRQUE_CELL), (z + reach).div_euclid(CIRQUE_CELL));
    let mut best: f64 = 0.0;
    for j in j0..=j1 {
        for i in i0..=i1 {
            let Some(q) = cirque(world, i, j) else { continue };
            let (dx, dz) = (f64::from(x - q.x), f64::from(z - q.z));
            if dx.abs() > 1.4 * q.r || dz.abs() > 1.4 * q.r {
                continue;
            }
            let a = dz.atan2(dx);
            let wob = 1.0
                + 0.3 * ops::perlin(world.seed() ^ 0xC12F, 2.5 * a.cos() + f64::from(q.x) / 31.0, 2.5 * a.sin() + f64::from(q.z) / 31.0);
            let d = dx.hypot(dz) / (q.r * wob);
            let rise = f64::from(c.ground) - q.floor;
            if d >= 1.0 || rise.abs() > CIRQUE.3 || c.slope > 1.3 {
                continue;
            }
            let t = (2.0 + (CIRQUE.1 - 2.0) * (1.0 - d * d)) * (1.0 - super::smooth(0.5 * CIRQUE.3, CIRQUE.3, rise));
            best = best.max(t);
        }
    }
    if best >= 2.0 { best } else { 0.0 }
}

/// A proglacial lake: its middle, radius, level (its water fills the blocks under it), and the stream's direction.
#[derive(Clone, Copy, Debug)]
pub struct Lake {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub level: i32,
}

impl Lake {
    /// Whether column x z is the lake's (before the cells beside the stream's other levels are left out).
    fn disc(&self, seed: u64, x: i32, z: i32) -> bool {
        let (dx, dz) = (f64::from(x) + 0.5 - self.x, f64::from(z) + 0.5 - self.z);
        let a = dz.atan2(dx);
        let k = 1.0 + 0.25 * ops::perlin(seed ^ 0x1A4E, 3.0 * a.cos() + self.x / 97.0, 3.0 * a.sin() + self.z / 97.0);
        dx.hypot(dz) < self.r * k
    }
}

/// The stream's level at a column (its water fills the blocks under it), or None off the stream (or at sea).
fn stream_level(c: &Column) -> Option<i32> {
    (c.water > DRY && c.to_sea > 0.0).then(|| c.water.ceil() as i32)
}

/// Whether column x z is in the lake: in its disc, dry or the stream at its level, its ground not far over or under
/// the water, no ice on it, and no stream at another level beside it.
fn lake_cell(world: &Arc<World>, lake: &Lake, x: i32, z: i32) -> bool {
    if !lake.disc(world.seed(), x, z) {
        return false;
    }
    let c = world.cached_column(x, z);
    match stream_level(&c) {
        Some(l) if l != lake.level => return false,
        Some(_) => {}
        None if c.water > DRY => return false,
        None => {
            let g = f64::from(c.ground);
            if g > f64::from(lake.level) + 4.0 || g < f64::from(lake.level) - 5.0 || ice_at(world, x, z, &c).0 > 0.0 {
                return false;
            }
        }
    }
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let e = world.cached_column(x + dx, z + dz);
        if e.water > DRY && stream_level(&e) != Some(lake.level) {
            return false;
        }
    }
    true
}

type Lakes = HashMap<(u64, i32, i32), Option<Lake>>;
thread_local! {
    static SNOUTS: RefCell<Lakes> = RefCell::new(HashMap::new());
}

/// The snout found in cell i j (a stream column with no ice on it and a valley glacier's ice just upstream), and the
/// lake below it.
fn snout(world: &Arc<World>, i: i32, j: i32) -> Option<Lake> {
    let key = (world.seed(), i, j);
    if let Some(l) = SNOUTS.with_borrow(|m| m.get(&key).copied()) {
        return l;
    }
    let found = find_snout(world, i, j);
    SNOUTS.with_borrow_mut(|m| {
        if m.len() > 20_000 {
            m.clear();
        }
        m.insert(key, found);
    });
    found
}

fn find_snout(world: &Arc<World>, i: i32, j: i32) -> Option<Lake> {
    let (x0, z0) = (i * SNOUT_CELL, j * SNOUT_CELL);
    let mid = world.cached_column(x0 + SNOUT_CELL / 2, z0 + SNOUT_CELL / 2);
    if mid.trough < 0.05 || f64::from(mid.ground) < ela(world, x0, z0, &mid) - 60.0 {
        return None;
    }
    for z in (z0..z0 + SNOUT_CELL).step_by(4) {
        for x in (x0..x0 + SNOUT_CELL).step_by(4) {
            let c = world.cached_column(x, z);
            // (on a trough's floor, not a gorge: the lake lies on the flat below the snout)
            if c.trough < 0.3 || c.slope > 0.3 {
                continue;
            }
            let Some(level) = stream_level(&c) else { continue };
            let (cx, cz) = (f64::from(c.current[0]), f64::from(c.current[1]));
            let len = cx.hypot(cz);
            if len < 1e-4 || ice_at(world, x, z, &c).0 > 0.0 {
                continue;
            }
            let (dx, dz) = (cx / len, cz / len);
            let up = |d: f64| valley(world, x - (dx * d).round() as i32, z - (dz * d).round() as i32) > 0.0;
            if !(up(6.0) || up(10.0)) {
                continue;
            }
            let r = LAKE.0 * (0.75 + 0.5 * (ops::mix(&[world.seed(), i as u64, j as u64, 0x1A]) >> 11) as f64 / (1u64 << 53) as f64);
            let (lx, lz) = (f64::from(x) + dx * LAKE.1, f64::from(z) + dz * LAKE.1);
            // the lake's level: the stream's at its middle (or here)
            let at = world.cached_column(lx as i32, lz as i32);
            let level = stream_level(&at).unwrap_or(level);
            return Some(Lake { x: lx, z: lz, r, level });
        }
    }
    None
}

/// The lakes whose reach touches the square x0..x1 z0..z1 (one a glacier: a snout's lake is dropped where a cell
/// before it, in the 3x3 about it, found one within 3 radii).
pub fn lakes_near(world: &Arc<World>, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<Lake> {
    let pad = (LAKE.0 * 1.6 + LAKE.1 + 2.0) as i32;
    let mut out = Vec::new();
    for j in (z0 - pad).div_euclid(SNOUT_CELL)..=(z1 + pad).div_euclid(SNOUT_CELL) {
        for i in (x0 - pad).div_euclid(SNOUT_CELL)..=(x1 + pad).div_euclid(SNOUT_CELL) {
            let Some(l) = snout(world, i, j) else { continue };
            let earlier = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).any(|(a, b)| {
                (b, a) < (0, 0)
                    && snout(world, i + a, j + b).is_some_and(|o| (o.x - l.x).hypot(o.z - l.z) < 3.0 * l.r.max(o.r))
            });
            if !earlier {
                out.push(l);
            }
        }
    }
    out
}

/// Whether a chunk may hold any glacier, moraine or lake (a quick test on its corners and middle).
fn maybe(world: &Arc<World>, x0: i32, z0: i32) -> bool {
    [(8, 8), (-24, -24), (40, -24), (-24, 40), (40, 40)].iter().any(|&(dx, dz)| {
        let c = world.cached_column(x0 + dx, z0 + dz);
        // (ice needs the cold country, class 1 or less; the class is read at the tier's height, so it changes
        // slowly: a warm or hot sample has none within reach)
        c.ground > 100.0 && super::ecology::class(&c) <= 2 && f64::from(c.ground) > ela(world, x0 + dx, z0 + dz, &c) - 40.0
    })
}

/// The glaciers' blocks in the chunk at x0 z0: `top` (a column's ground's top block, None under water), `block` (what
/// a block is: 0 open, 1 water, 2 solid).
pub fn build(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    top: &mut dyn FnMut(i32, i32) -> Option<i32>,
    block: &mut dyn FnMut([i32; 3]) -> u8,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    if !maybe(world, x0, z0) {
        return;
    }
    let seed = world.seed();
    let lakes = lakes_near(world, x0, z0, x0 + 15, z0 + 15);
    let in_lake = |x: i32, z: i32| lakes.iter().find(|l| lake_cell(world, l, x, z));
    // the valley ice over the chunk and PAD about it (for the moraines), once
    const PAD: i32 = 7;
    const W: i32 = 16 + 2 * PAD;
    let vice: Vec<bool> = (0..W * W).map(|k| valley(world, x0 - PAD + k % W, z0 - PAD + k / W) > 0.0).collect();
    if !vice.iter().any(|&v| v) && lakes.is_empty() {
        // (no valley ice near: only the cirques)
        for lz in 0..16 {
            for lx in 0..16 {
                let (x, z) = (x0 + lx, z0 + lz);
                let c = world.cached_column(x, z);
                let (t, is_valley) = ice_at(world, x, z, &c);
                if t > 0.0 {
                    ice_column(world, x, z, &c, t, is_valley, top, block, out);
                }
            }
        }
        return;
    }
    let valley_near = |x: i32, z: i32| {
        let (i, j) = (x - x0 + PAD, z - z0 + PAD);
        (0..W).contains(&i) && (0..W).contains(&j) && vice[(j * W + i) as usize]
    };
    for lz in 0..16 {
        for lx in 0..16 {
            let (x, z) = (x0 + lx, z0 + lz);
            let c = world.cached_column(x, z);
            // a lake's cell: its bed and water (the bank above its water cut away)
            if let Some(l) = in_lake(x, z) {
                lake_column(world, l, x, z, &c, block, out);
                continue;
            }
            let (t, is_valley) = ice_at(world, x, z, &c);
            if t > 0.0 {
                ice_column(world, x, z, &c, t, is_valley, top, block, out);
                continue;
            }
            // a lake's rim, lower than its water: a bank of moraine gravel up to it
            let rim = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter_map(|&(dx, dz)| in_lake(x + dx, z + dz)).map(|l| l.level).max();
            if let Some(level) = rim {
                if c.water <= DRY {
                    let g = top(x, z).unwrap_or(i32::MIN);
                    for y in g + 1..level.min(g + 12) {
                        if block([x, y, z]) != 2 {
                            out.push(([x, y, z], moraine_block(seed, x, y, z)));
                        }
                    }
                }
                continue;
            }
            // a moraine along the ice's edge
            if c.water > DRY || c.to_water < 2.5 || c.slope > 1.4 {
                continue;
            }
            let mut near = f64::INFINITY;
            for k in 0..12 {
                let a = f64::from(k) * std::f64::consts::TAU / 12.0;
                for d in [2.0, 4.0, 6.5] {
                    if d >= near {
                        break;
                    }
                    if valley_near(x + (d * a.cos()).round() as i32, z + (d * a.sin()).round() as i32) {
                        near = d;
                    }
                }
            }
            if near.is_finite() {
                let k = 1.0 - ((near - MORAINE.0) / MORAINE.1).powi(2);
                let h = MORAINE.2 * k.max(0.0) * (0.75 + 0.5 * ops::perlin(seed ^ 0x40BA, f64::from(x) / 7.0, f64::from(z) / 7.0)).max(0.35);
                let Some(g) = top(x, z) else { continue };
                let hi = g + h.round() as i32;
                for y in g + 1..=hi {
                    if block([x, y, z]) == 0 {
                        out.push(([x, y, z], moraine_block(seed, x, y, z)));
                    }
                }
                // (the ground's top under it, gravel too, so a low crest reads)
                if near <= MORAINE.0 + MORAINE.1 {
                    out.push(([x, g, z], moraine_block(seed, x, g, z)));
                }
            }
        }
    }
}

fn moraine_block(seed: u64, x: i32, y: i32, z: i32) -> &'static str {
    let v = (ops::mix(&[seed ^ 0x40BA, x as u64, y as u64, z as u64]) >> 40) % 10;
    match v {
        0..=4 => "minecraft:gravel",
        5..=7 => "minecraft:cobblestone",
        _ => "minecraft:andesite",
    }
}

#[allow(clippy::too_many_arguments)]
fn ice_column(
    world: &Arc<World>,
    x: i32,
    z: i32,
    c: &Column,
    t: f64,
    valley: bool,
    top: &mut dyn FnMut(i32, i32) -> Option<i32>,
    block: &mut dyn FnMut([i32; 3]) -> u8,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    let seed = world.seed();
    let (fx, fz) = (f64::from(x), f64::from(z));
    // the ground's top: under the stream's water where it runs (the ice takes the water's place)
    let g = match top(x, z) {
        Some(g) => g,
        None => {
            let mut y = c.water.ceil() as i32;
            while block([x, y, z]) != 2 && y > c.water as i32 - 12 {
                y -= 1;
            }
            y
        }
    };
    // (its surface a smooth height over the map's ground, not the blocks' own small roughness under it)
    let surface = f64::from(c.ground) + 1.0 + t;
    let hi = (surface.floor() as i32 - 1).max(g + 1);
    let line = ela(world, x, z, c);
    let snowy = f64::from(c.ground) + t > surface::snow_line(f64::from(c.temperature)) - 6.0
        + 6.0 * ops::perlin(seed ^ 0x5A0E, fx / 31.0, fz / 31.0);
    // a crevasse: across the flow, where the floor falls and the ice is thick
    let mut cut = hi + 1;
    if valley && t >= 5.0 {
        let (ax, az) = (f64::from(c.aspect.cos()), f64::from(c.aspect.sin()));
        let along = fx * ax + fz * az + 2.5 * ops::perlin(seed ^ 0xC4E7, fx / 17.0, fz / 17.0);
        let phase = (along / CREVASSE.0).rem_euclid(1.0);
        let field = ops::perlin(seed ^ 0xC4E8, fx / 40.0, fz / 40.0);
        if phase < 1.0 / CREVASSE.0 && field > 0.3 - 6.0 * f64::from(c.slope) {
            let depth = (CREVASSE.1 * (0.5 + 0.5 * ops::perlin(seed ^ 0xC4E9, fx / 6.0, fz / 6.0))).min(t - 2.0).max(2.0);
            cut = hi + 1 - depth.round() as i32;
        }
    }
    // grit on the tongue near its snout (out of the snows)
    let grit = !snowy && f64::from(c.ground) < line + 6.0 && ops::perlin(seed ^ 0x6417, fx / 5.0, fz / 5.0) > 0.25;
    let blue = |y: i32| hi - y >= 3 && ops::perlin(seed ^ 0xB1CE, fx / 9.0 + f64::from(y) * 0.21, fz / 9.0) > -0.2;
    for y in g + 1..=hi {
        if y >= cut {
            // (the crevasse's air: its walls are the ice either side)
            if block([x, y, z]) == 1 {
                out.push(([x, y, z], "minecraft:air"));
            }
            continue;
        }
        if block([x, y, z]) == 2 {
            continue;
        }
        let b = if y == cut - 1 && cut <= hi {
            if blue(y + 3) { "minecraft:blue_ice" } else { "minecraft:packed_ice" }
        } else if y == hi && snowy {
            "minecraft:snow_block"
        } else if y == hi && grit {
            "minecraft:gravel"
        } else if blue(y) {
            "minecraft:blue_ice"
        } else {
            "minecraft:packed_ice"
        };
        out.push(([x, y, z], b));
    }
}

fn lake_column(
    world: &Arc<World>,
    lake: &Lake,
    x: i32,
    z: i32,
    c: &Column,
    block: &mut dyn FnMut([i32; 3]) -> u8,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    let d = (f64::from(x) + 0.5 - lake.x).hypot(f64::from(z) + 0.5 - lake.z) / lake.r;
    let depth = (LAKE.2 * (1.0 - d * d).max(0.0)).round() as i32 + 1;
    let bed = lake.level - 1 - depth;
    // the bank over the water cut away, down from a little over the ground
    let g = c.ground.ceil() as i32 + 6;
    for y in (lake.level..=g).rev() {
        if block([x, y, z]) != 0 {
            out.push(([x, y, z], "minecraft:air"));
        }
    }
    for y in bed + 1..lake.level {
        if block([x, y, z]) != 1 {
            out.push(([x, y, z], "minecraft:water"));
        }
    }
    // its bed pale clay (the stream's own bed where it runs deeper), and no hollow under it
    if block([x, bed, z]) != 1 {
        out.push(([x, bed, z], "minecraft:clay"));
        for y in (bed - 6..bed).rev() {
            if block([x, y, z]) == 2 {
                break;
            }
            out.push(([x, y, z], "minecraft:gravel"));
        }
    }
    let _ = world;
}

/// For the scan: whether a point lies in a proglacial lake.
pub fn in_lake(world: &Arc<World>, x: i32, z: i32) -> bool {
    lakes_near(world, x, z, x, z).iter().any(|l| lake_cell(world, l, x, z))
}
