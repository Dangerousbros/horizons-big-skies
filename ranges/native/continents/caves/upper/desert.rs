//! Desert caves (research/biome-synergy.md part B; docs/caves-upper.md 0d): James, "we dont have any underground
//! desert biomes, would be cool to have sandy caves with dry winds and cacti pits. Underground oasis' and such also."
//!
//! Under a regional share of the arid country (`province`: desert and badlands, away from water and the sea):
//! - **Sandy galleries**: a wind-cut network on one level about 30 under the ground, 4 to 9 wide and 3 to 6 high,
//!   its floor drifted with sand up its sides; walls and roof sandstone in level bands (red sandstone and the
//!   terracotta's colours under badlands). Not stone with sand pasted on: a shell of the country's own rock.
//! - **Dune chambers** where the cells pick them: domes 16 to 30 across with dunes on their floor (a sandstone core
//!   under a skin of sand), and hollows weathered into their walls (tafoni).
//! - **Cactus pits**: sunken sandy bowls open to the sky, 12 to 24 across and 4 to 8 deep, cacti, dead bushes and
//!   bones in them; on gentle ground clear of water, as the karst's sinkholes are.
//! - **Oases**: under the desert (not badlands), a dome 30 to 48 across lit through a skylight fallen in from the
//!   sand above straight over its pool (daylight on the water and the banks, and whoever drops in lands in the water),
//!   the pool sealed, a spring falling into it, grass and sugar cane on its banks, and palms of jungle log leaning over
//!   the water.
//!
//! Sand never stands over air: floors are a sand skin on sandstone, roofs and walls sandstone, dunes built
//! up from their floors; and at decoration any sand of the tier's left over air (a vanilla cave carved under it, the
//! carvers come after the fill) is turned to sandstone. No chest, loot, spawner or mob: blocks only.

use super::super::super::ecology::{self, B};
use super::super::super::{Column, DRY, World, ops, smooth};
use super::super::{Cell, Kind, Sense, Site};
use super::{AIR, COVER, FLOOR_MIN, Mat, Mode, OVERCUT, Span, WATER, hash, unit};
use std::sync::Arc;

/// The galleries' network: a passage where a slow noise runs within NET of zero, at NET_SCALE.
const NET: f64 = 0.06;
const NET_SCALE: f64 = 90.0;
/// The gallery level: this many under the lowest ground about.
const DEPTH: f64 = 30.0;
/// The dune chambers' cells (blocks) and the share of them that hold one.
pub const CHAMBER_CELL: i32 = 80;
const CHAMBER_SHARE: f64 = 0.5;
/// The cactus pits' cells and share.
pub const PIT_CELL: i32 = 176;
const PIT_SHARE: f64 = 0.55;
/// The oases' cells and share.
pub const OASIS_CELL: i32 = 640;
const OASIS_SHARE: f64 = 0.8;
/// How much of the desert cave country a column is in (0 to 1; over 0.5 the caves run under it).
pub fn province(world: &World, x: i32, z: i32, c: &Column) -> f64 {
    if c.water > DRY || c.to_water < 12.0 || c.to_sea < 48.0 || c.peak == 2 || c.ground < 66.0 {
        return 0.0;
    }
    let a = f64::from(ecology::aridity(c));
    if a <= 0.0 {
        return 0.0;
    }
    let r = ops::fbm(world.seed() ^ 0xDE51, f64::from(x), f64::from(z), 2000.0, 2);
    smooth(-0.4, -0.2, r) * smooth(0.0, 0.05, a) * smooth(66.0, 72.0, f64::from(c.ground)) * smooth(12.0, 24.0, f64::from(c.to_water))
}

/// Whether a column is badlands (the red palette) rather than desert.
pub fn red(world: &Arc<World>, x: i32, z: i32, c: &Column) -> bool {
    matches!(ecology::surface(world, x, z, c), Some(b) if b == B::Badlands as usize || b == B::WoodedBadlands as usize || b == B::ErodedBadlands as usize)
}

/// The galleries' level at column x z (their floor): DEPTH under the lowest ground about, wandering a little.
pub fn level(world: &Arc<World>, x: i32, z: i32) -> f64 {
    let g = |dx: i32, dz: i32| f64::from(world.cached_column(x + dx, z + dz).ground);
    let low = [g(0, 0), g(20, 0), g(-20, 0), g(0, 20), g(0, -20)].into_iter().fold(f64::MAX, f64::min);
    (low - DEPTH + 4.0 * ops::fbm(world.seed() ^ 0xDE52, f64::from(x), f64::from(z), 180.0, 2)).floor()
}

/// The galleries' network at x z: how far in from a passage's edge (1 on its middle line, 0 at its wall, under 0
/// outside), or None away from any.
fn net(seed: u64, x: i32, z: i32) -> Option<f64> {
    let (fx, fz) = (f64::from(x), f64::from(z));
    let warp = 40.0 * ops::fbm(seed ^ 0xDE61, fx, fz, 220.0, 1);
    let n = ops::fbm(seed ^ 0xDE60, fx + warp, fz - warp, NET_SCALE, 2).abs();
    if n >= NET * 1.4 || ops::fbm(seed ^ 0xDE62, fx, fz, 320.0, 1) < -0.2 {
        return None;
    }
    Some(1.0 - n / NET)
}

/// A dune chamber: middle, radius, height, floor.
#[derive(Clone, Copy, Debug)]
pub struct Chamber {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub h: f64,
    pub floor: f64,
    /// Under badlands: the red palette (the whole chamber's, by its middle).
    pub red: bool,
}

/// A cactus pit: middle, radius, depth, the ground at its middle.
#[derive(Clone, Copy, Debug)]
pub struct Pit {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub depth: f64,
    pub ground: f64,
    pub red: bool,
}

/// An oasis: its dome (middle, radius, height, floor: the pool's water top is at floor - 1), its pool (x z radius
/// depth), its skylight (x z radius: over the pool), and its palms (x z height, lean x z).
#[derive(Clone, Debug)]
pub struct Oasis {
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub h: f64,
    pub floor: f64,
    pub pool: [f64; 4],
    pub sky: [f64; 3],
    pub palms: Vec<[i32; 5]>,
}

impl Oasis {
    /// The dome's floor at x z (flat over the pool's lawn, rising a little to the walls) and how far out (0 to 1).
    fn floor_at(&self, seed: u64, fx: f64, fz: f64) -> Option<(f64, f64)> {
        let wobble = 1.0 + 0.12 * ops::perlin(seed ^ 0xDE80, fx / 9.0, fz / 9.0);
        let d = (fx - self.x).hypot(fz - self.z) / (self.r * wobble);
        if d >= 1.25 {
            return None;
        }
        let lawn = (fx - self.pool[0]).hypot(fz - self.pool[1]) < self.pool[2] + 6.0;
        let f = if lawn { self.floor } else { self.floor + (1.5 * d * d).floor() };
        Some((f, d))
    }
}

pub fn chamber_in(world: &Arc<World>, i: i32, j: i32) -> Option<Chamber> {
    let s = world.seed();
    if unit(s, i.into(), j.into(), 0xD1) > CHAMBER_SHARE {
        return None;
    }
    let x = (i * CHAMBER_CELL) as f64 + 16.0 + unit(s, i.into(), j.into(), 0xD2) * (CHAMBER_CELL - 32) as f64;
    let z = (j * CHAMBER_CELL) as f64 + 16.0 + unit(s, i.into(), j.into(), 0xD3) * (CHAMBER_CELL - 32) as f64;
    let (bx, bz) = (x as i32, z as i32);
    let c = world.cached_column(bx, bz);
    if province(world, bx, bz, &c) < 0.5 {
        return None;
    }
    let u = unit(s, i.into(), j.into(), 0xD4);
    let r = 8.0 + 7.0 * u;
    let floor = level(world, bx, bz) - 3.0;
    let low = (0..8)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
            f64::from(world.cached_column(bx + (a.cos() * r) as i32, bz + (a.sin() * r) as i32).ground)
        })
        .fold(f64::from(c.ground), f64::min);
    let h = (8.0 + 6.0 * unit(s, i.into(), j.into(), 0xD5)).min(low - COVER - 2.0 - floor);
    let red = red(world, bx, bz, &c);
    (h >= 6.0 && floor >= FLOOR_MIN + 4.0).then_some(Chamber { x, z, r, h, floor, red })
}

/// Gentle, dry ground all round x z out to `reach`: no water within 16 (none at all at it), the sea far, no
/// volcano, the slope easy and the ground within `rise` of its middle's. The ground at the middle, if so. (The
/// karst's sinkhole rule, karst::sink_in.)
fn rim(world: &Arc<World>, x: f64, z: f64, reach: f64, rise: f64) -> Option<f64> {
    let c = world.cached_column(x as i32, z as i32);
    if c.water > DRY || c.to_water < 16.0 || c.to_sea < 64.0 || c.peak == 2 || c.slope > 0.3 {
        return None;
    }
    let g = f64::from(c.ground);
    for k in 0..12 {
        let a = f64::from(k) * std::f64::consts::TAU / 12.0;
        for f in [0.5, 1.0] {
            let n = world.cached_column((x + a.cos() * reach * f) as i32, (z + a.sin() * reach * f) as i32);
            if n.water > DRY || n.to_water < 10.0 || n.peak == 2 || n.slope > 0.35 || (f64::from(n.ground) - g).abs() > rise {
                return None;
            }
        }
    }
    Some(g)
}

pub fn pit_in(world: &Arc<World>, i: i32, j: i32) -> Option<Pit> {
    let s = world.seed();
    if unit(s, i.into(), j.into(), 0xE1) > PIT_SHARE {
        return None;
    }
    let x = (i * PIT_CELL) as f64 + 30.0 + unit(s, i.into(), j.into(), 0xE2) * (PIT_CELL - 60) as f64;
    let z = (j * PIT_CELL) as f64 + 30.0 + unit(s, i.into(), j.into(), 0xE3) * (PIT_CELL - 60) as f64;
    let c = world.cached_column(x as i32, z as i32);
    if province(world, x as i32, z as i32, &c) < 0.6 {
        return None;
    }
    let u = unit(s, i.into(), j.into(), 0xE4);
    let (r, depth) = (6.0 + 6.0 * u, 4.0 + 4.0 * unit(s, i.into(), j.into(), 0xE5));
    let ground = rim(world, x, z, r + 4.0, 4.0)?;
    Some(Pit { x, z, r, depth, ground, red: red(world, x as i32, z as i32, &c) })
}

pub fn oasis_in(world: &Arc<World>, i: i32, j: i32) -> Option<Oasis> {
    thread_local! {
        static CACHE: std::cell::RefCell<Vec<((u64, i32, i32), Option<Arc<Oasis>>)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let key = (world.seed(), i, j);
    if let Some(o) = CACHE.with_borrow(|v| v.iter().find(|(k, _)| *k == key).map(|(_, o)| o.clone())) {
        return o.map(|o| (*o).clone());
    }
    let o = make_oasis(world, i, j);
    CACHE.with_borrow_mut(|v| {
        if v.len() >= 64 {
            v.remove(0);
        }
        v.push((key, o.clone().map(Arc::new)));
    });
    o
}

fn make_oasis(world: &Arc<World>, i: i32, j: i32) -> Option<Oasis> {
    let s = world.seed();
    let u = |salt: u64| unit(s, i.into(), j.into(), salt);
    if u(0xF0) > OASIS_SHARE {
        return None;
    }
    // (up to four places in the cell, the first that holds)
    for t in 0..8u64 {
        let x = (i * OASIS_CELL) as f64 + 120.0 + u(0xF1 + 8 * t) * (OASIS_CELL - 240) as f64;
        let z = (j * OASIS_CELL) as f64 + 120.0 + u(0xF2 + 8 * t) * (OASIS_CELL - 240) as f64;
        let c = world.cached_column(x as i32, z as i32);
        if province(world, x as i32, z as i32, &c) < 0.5 || red(world, x as i32, z as i32, &c) {
            continue;
        }
        let r = 15.0 + 9.0 * u(0xF3 + 8 * t);
        let h = 14.0 + 4.0 * u(0xF4 + 8 * t);
        // the dome under the lowest ground round it, COVER under
        let mut low = f64::from(c.ground);
        let mut dry = true;
        for k in 0..16 {
            let a = f64::from(k) * std::f64::consts::TAU / 16.0;
            for f in [0.6, 1.0, 1.3] {
                let n = world.cached_column((x + a.cos() * r * f) as i32, (z + a.sin() * r * f) as i32);
                low = low.min(f64::from(n.ground));
                dry &= n.water <= DRY && n.to_water >= 12.0 && n.peak != 2;
            }
        }
        if !dry {
            continue;
        }
        let floor = (low - COVER - h).floor();
        if floor < FLOOR_MIN + 6.0 {
            continue;
        }
        // the pool off the dome's middle, the skylight over it where the ground above is gentle
        let a = u(0xF5 + 8 * t) * std::f64::consts::TAU;
        let pr = (r * (0.28 + 0.1 * u(0xF7 + 8 * t))).max(5.5);
        let (px, pz) = (x + a.cos() * r * 0.25, z + a.sin() * r * 0.25);
        let (sx, sz) = (px + a.cos() * pr * 0.25, pz + a.sin() * pr * 0.25);
        let sr = (3.5 + 1.5 * u(0xF6 + 8 * t)).min(pr * 0.75 - 1.0);
        if rim(world, sx, sz, sr + 4.0, 4.0).is_none() {
            continue;
        }
        let depth = 2.0 + (u(0xF8 + 8 * t) * 2.0).floor();
        // palms round the pool, leaning over it
        let n = 3 + (u(0xF9) * 5.0) as usize;
        let mut palms = Vec::new();
        for k in 0..n {
            let b = u(0x100 + k as u64) * 0.6 + (k as f64) * std::f64::consts::TAU / n as f64;
            let d = pr + 1.5 + 3.0 * u(0x110 + k as u64);
            let (bx, bz) = ((px + b.cos() * d).floor() as i32, (pz + b.sin() * d).floor() as i32);
            let height = 5 + (u(0x120 + k as u64) * 5.0) as i32;
            let (lx, lz) = if b.cos().abs() > b.sin().abs() { (-(b.cos().signum() as i32), 0) } else { (0, -(b.sin().signum() as i32)) };
            palms.push([bx, bz, height, lx, lz]);
        }
        return Some(Oasis { x, z, r, h, floor, pool: [px, pz, pr, depth], sky: [sx, sz, sr], palms });
    }
    None
}

/// The desert's shapes about one chunk.
pub struct Near {
    pub chambers: Vec<Chamber>,
    pub pits: Vec<Pit>,
    pub oases: Vec<Oasis>,
    /// Whether the desert caves lie about the chunk at all.
    pub any: bool,
}

pub fn near(world: &Arc<World>, x0: i32, z0: i32) -> Near {
    let any = [(0, 0), (15, 0), (0, 15), (15, 15), (8, 8), (-40, 8), (56, 8), (8, -40), (8, 56)]
        .iter()
        .any(|&(dx, dz)| province(world, x0 + dx, z0 + dz, &world.cached_column(x0 + dx, z0 + dz)) > 0.3);
    let mut out = Near { chambers: Vec::new(), pits: Vec::new(), oases: Vec::new(), any };
    if !any {
        return out;
    }
    let cells = |cell: i32, reach: i32| {
        let (i0, i1) = ((x0 - reach).div_euclid(cell), (x0 + 16 + reach).div_euclid(cell));
        let (j0, j1) = ((z0 - reach).div_euclid(cell), (z0 + 16 + reach).div_euclid(cell));
        (j0..=j1).flat_map(move |j| (i0..=i1).map(move |i| (i, j)))
    };
    for (i, j) in cells(CHAMBER_CELL, 20) {
        out.chambers.extend(chamber_in(world, i, j));
    }
    for (i, j) in cells(PIT_CELL, 20) {
        out.pits.extend(pit_in(world, i, j));
    }
    for (i, j) in cells(OASIS_CELL, 40) {
        if let Some(o) = oasis_in(world, i, j)
            && (o.x - f64::from(x0 + 8)).abs() < o.r * 1.3 + 30.0
            && (o.z - f64::from(z0 + 8)).abs() < o.r * 1.3 + 30.0
        {
            out.oases.push(o);
        }
    }
    out
}

/// A pile on a floor at `lo` up to under `top`: a core, then a skin of sand `skin` deep (one integer split between
/// them, so no gap opens under the sand).
fn pile(lo: f64, top: f64, skin: f64, core: Mat, sand: Mat, out: &mut Vec<Span>) {
    let (lo, top) = (lo.floor(), top.floor());
    if top <= lo {
        return;
    }
    let split = (top - skin).max(lo);
    out.extend(Span::new(lo, split, Mode::Fill, core, Kind::Desert));
    out.extend(Span::new(split, top, Mode::Fill, sand, Kind::Desert));
}

/// The walls, the sand and the sandstone: the desert's, or under badlands the red sandstone and terracotta's.
fn palette(red: bool) -> (Mat, Mat, Mat) {
    if red {
        (Mat::RedWall, Mat::Block("minecraft:red_sand"), Mat::Block("minecraft:red_sandstone"))
    } else {
        (Mat::SandWall, Mat::Block("minecraft:sand"), Mat::Block("minecraft:sandstone"))
    }
}

/// The desert's spans in column x z.
pub fn column(world: &Arc<World>, near: &Near, x: i32, z: i32, c: &Column, out: &mut Vec<Span>) {
    if !near.any {
        return;
    }
    let from = out.len();
    shapes(world, near, x, z, c, out);
    if out.len() > from {
        support(out, from);
    }
}

/// Sand that would hang over air (two of the shapes overlapping in a column, one's floor over the other's cut): a
/// sand floor's block there turned to sandstone, a pile's taken away.
fn support(out: &mut Vec<Span>, from: usize) {
    let cut = |out: &[Span], y: i32| out.iter().any(|s| s.mode == Mode::Cut && s.mat == AIR && y >= s.lo && y < s.hi);
    let filled = |out: &[Span], y: i32| out.iter().any(|s| s.mode == Mode::Fill && s.mat != AIR && y >= s.lo && y < s.hi);
    let sand = |m: Mat| matches!(m, Mat::Block("minecraft:sand" | "minecraft:red_sand"));
    let mut k = from;
    while k < out.len() {
        let s = out[k];
        if !sand(s.mat) || !matches!(s.mode, Mode::Fill | Mode::Line) {
            k += 1;
            continue;
        }
        // the first y of the span that hangs: everything from it up goes (a fill) or turns to sandstone (a line)
        let Some(y) = (s.lo..s.hi).find(|&y| cut(out, y - 1) && !filled(out, y - 1) && (s.mode == Mode::Fill || !cut(out, y))) else {
            k += 1;
            continue;
        };
        out[k].hi = y;
        if s.mode == Mode::Line {
            let stone = if s.mat == Mat::Block("minecraft:red_sand") { "minecraft:red_sandstone" } else { "minecraft:sandstone" };
            out.push(Span { lo: y, hi: y + 1, mode: Mode::Line, mat: Mat::Block(stone), kind: s.kind });
            if y + 1 < s.hi {
                out.push(Span { lo: y + 1, ..s });
            }
        }
        if out[k].hi <= out[k].lo {
            out.remove(k);
        } else {
            k += 1;
        }
    }
}

fn shapes(world: &Arc<World>, near: &Near, x: i32, z: i32, c: &Column, out: &mut Vec<Span>) {
    let seed = world.seed();
    let ground = f64::from(c.ground);
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    let p = province(world, x, z, c);
    let (wall, sand, sandstone) = palette(p > 0.3 && red(world, x, z, c));
    let k = Kind::Desert;
    // (no gallery or dune chamber through an oasis's pool or its banks: they may open into its dome)
    let garden = near.oases.iter().any(|o| (fx - o.pool[0]).hypot(fz - o.pool[1]) < o.pool[2] + 9.0);
    // the galleries
    if p > 0.5
        && !garden
        && let Some(q) = net(seed, x, z)
    {
        let floor = level(world, x, z);
        let top = floor + 3.0 + 3.5 * q.max(0.0).sqrt();
        if floor >= FLOOR_MIN && top <= ground - COVER - 4.0 {
            if q > 0.0 {
                // a wind-cut gallery: its roof arched, sand drifted up its sides
                let roof = top + 0.6 * ops::perlin(seed ^ 0xDE63, fx / 5.0, fz / 5.0);
                out.extend(Span::new(floor, roof, Mode::Cut, AIR, k));
                let drift = (1.0 - q) * 2.2 + 0.6 * ops::perlin(seed ^ 0xDE64, fx / 3.0, fz / 7.0);
                pile(floor, floor + drift.max(0.0), 9.0, sand, sand, out);
                out.extend(Span::new(floor - 1.0, floor, Mode::Line, sand, k));
                out.extend(Span::new(floor - 3.0, floor - 1.0, Mode::Line, sandstone, k));
                out.extend(Span::new(roof.floor(), roof + 2.0, Mode::Line, wall, k));
                // tafoni: hollows in the wall's foot
                if q < 0.2 && ops::perlin(seed ^ 0xDE65, fx / 4.0, fz / 4.0) > 0.35 {
                    out.extend(Span::new(floor + 1.0, floor + 3.0, Mode::Cut, AIR, k));
                }
            } else {
                // the wall: the country's own rock, banded
                out.extend(Span::new(floor - 3.0, floor + 9.0, Mode::Line, wall, k));
            }
        }
    }
    // the dune chambers
    for ch in near.chambers.iter().filter(|_| !garden) {
        let (wall, sand, sandstone) = palette(ch.red);
        let wobble = 1.0 + 0.15 * ops::perlin(seed ^ 0xDE70, fx / 7.0, fz / 7.0);
        let d = (fx - ch.x).hypot(fz - ch.z) / (ch.r * wobble);
        if d >= 1.25 {
            continue;
        }
        if d < 1.0 {
            let roof = ch.floor + ch.h * (1.0 - d * d).sqrt() + 1.0 * ops::perlin(seed ^ 0xDE71, fx / 6.0, fz / 6.0);
            out.extend(Span::new(ch.floor, roof, Mode::Cut, AIR, k));
            // dunes: ridged crests across the floor, a sandstone core under a skin of sand
            let ridge = 1.0 - ops::perlin(seed ^ 0xDE72, fx / 11.0 + 0.4 * ops::perlin(seed ^ 0xDE73, fx / 23.0, fz / 23.0), fz / 17.0).abs();
            let dune = 4.5 * ridge.powi(3) * (1.0 - d * d) + 1.2 * d * d;
            pile(ch.floor, ch.floor + dune, 2.0, sandstone, sand, out);
            out.extend(Span::new(ch.floor - 1.0, ch.floor, Mode::Line, sand, k));
            out.extend(Span::new(ch.floor - 3.0, ch.floor - 1.0, Mode::Line, sandstone, k));
            out.extend(Span::new(roof.floor(), roof + 2.0, Mode::Line, wall, k));
        } else {
            out.extend(Span::new(ch.floor - 3.0, ch.floor + ch.h * 0.6 + 2.0, Mode::Line, wall, k));
            // tafoni at the wall's foot
            if ops::perlin(seed ^ 0xDE74, fx / 3.0, fz / 3.0) > 0.3 && d < 1.12 {
                let y = ch.floor + 1.0 + (2.0 * hash(seed, x, 7, z)).floor();
                out.extend(Span::new(y, y + 2.0, Mode::Cut, AIR, k));
            }
        }
    }
    // the cactus pits
    for pt in &near.pits {
        let (_, sand, sandstone) = palette(pt.red);
        let wobble = 1.0 + 0.15 * ops::perlin(seed ^ 0xDE75, fx / 5.0, fz / 5.0);
        let d = (fx - pt.x).hypot(fz - pt.z) * wobble;
        if d >= pt.r + 2.0 {
            continue;
        }
        let t = (d / pt.r).min(1.0);
        // a bowl: deepest in its middle, its sides at the sand's slope, its rim softened into the ground
        let sag = pt.depth * (1.0 - t * t) + 1.0 * (1.0 - smooth(pt.r, pt.r + 2.0, d));
        let top = (pt.ground - sag).min(ground).floor();
        out.extend(Span::new(top, ground + OVERCUT, Mode::Cut, AIR, k));
        out.extend(Span::new(top - 1.0, top, Mode::Line, sand, k));
        out.extend(Span::new(top - 4.0, top - 1.0, Mode::Line, sandstone, k));
    }
    // the oases
    for o in &near.oases {
        oasis_column(seed, o, x, z, fx, fz, ground, out);
    }
}

#[allow(clippy::too_many_arguments)]
fn oasis_column(seed: u64, o: &Oasis, x: i32, z: i32, fx: f64, fz: f64, ground: f64, out: &mut Vec<Span>) {
    let k = Kind::Desert;
    let Some((f, d)) = o.floor_at(seed, fx, fz) else {
        return;
    };
    let wall = Mat::SandWall;
    let sand = Mat::Block("minecraft:sand");
    let sandstone = Mat::Block("minecraft:sandstone");
    let [px, pz, pr, depth] = o.pool;
    let [sx, sz, sr] = o.sky;
    let dp = (fx - px).hypot(fz - pz) * (1.0 + 0.1 * ops::perlin(seed ^ 0xDE81, fx / 5.0, fz / 5.0));
    let ds = (fx - sx).hypot(fz - sz) * (1.0 + 0.15 * ops::perlin(seed ^ 0xDE82, fx / 3.0, fz / 3.0));
    let w = o.floor; // the water's top is at w - 1
    // the skylight: the roof fallen in to the sky, a funnel in the sand about it
    if ds < sr {
        out.extend(Span::new(o.floor + 2.0, ground + OVERCUT, Mode::Cut, AIR, k));
    } else if ds < sr + 3.0 {
        let t = (ds - sr) / 3.0;
        let top = (ground - 2.5 * (1.0 - t)).floor();
        out.extend(Span::new(top, ground + OVERCUT, Mode::Cut, AIR, k));
        out.extend(Span::new(top - 1.0, top, Mode::Line, sand, k));
        out.extend(Span::new(top - 4.0, top - 1.0, Mode::Line, sandstone, k));
    }
    if ds >= sr && ds < sr + 1.6 {
        // (the throat's rock: sandstone, so no sand hangs in it)
        out.extend(Span::new(o.floor + o.h * 0.5, ground - 3.0, Mode::Line, wall, k));
    }
    if d >= 1.0 {
        // the dome's wall
        out.extend(Span::new(f - 3.0, o.floor + o.h * 0.7 + 2.0, Mode::Line, wall, k));
        // (a pool reaching under the wall: its basin)
        if dp < pr {
            out.extend(Span::new(w - 1.0 - depth, w, Mode::Cut, AIR, k));
            out.extend(Span::new(w - 1.0 - depth, w, Mode::Fill, WATER, k));
            out.extend(Span::new(w - 3.0 - depth, w - 1.0 - depth, Mode::Seal, sandstone, k));
            out.extend(Span::new(w - 2.0 - depth, w - 1.0 - depth, Mode::Line, Mat::PoolBed, k));
            out.extend(Span::new(w, w + 2.0, Mode::Line, wall, k));
        } else if dp < pr + 1.6 {
            out.extend(Span::new(w - 2.0 - depth, w + 1.0, Mode::Seal, sandstone, k));
            out.extend(Span::new(w - 2.0 - depth, w + 1.0, Mode::Line, sandstone, k));
        }
        return;
    }
    // the dome
    let roof = o.floor + o.h * (1.0 - d * d).sqrt() + 1.2 * ops::perlin(seed ^ 0xDE83, fx / 7.0, fz / 7.0);
    out.extend(Span::new(f, roof, Mode::Cut, AIR, k));
    out.extend(Span::new(roof.floor(), roof + 2.0, Mode::Line, wall, k));
    out.extend(Span::new(f - 3.0, f - 1.0, Mode::Line, sandstone, k));
    if dp < pr {
        // the pool: still water on a bed of sand, clay and mud, sealed in sandstone
        out.extend(Span::new(w - 1.0 - depth, f, Mode::Cut, AIR, k));
        out.extend(Span::new(w - 1.0 - depth, w, Mode::Fill, WATER, k));
        out.extend(Span::new(w - 3.0 - depth, w - 1.0 - depth, Mode::Seal, sandstone, k));
        out.extend(Span::new(w - 2.0 - depth, w - 1.0 - depth, Mode::Line, Mat::PoolBed, k));
        out.extend(Span::new(w - 4.0 - depth, w - 2.0 - depth, Mode::Line, sandstone, k));
        if dp < pr - 1.0 && hash(seed, x, 31, z) < 0.07 {
            out.extend(Span::new(w, w + 1.0, Mode::Fill, Mat::Block("minecraft:lily_pad"), k));
        }
        return;
    }
    // the banks: grass by the water, coarse dirt, podzol and moss beyond, then sand; no sand by the water
    let u = hash(seed, x, 32, z);
    let floor_block = if dp < pr + 4.0 {
        "minecraft:grass_block"
    } else if dp < pr + 6.5 {
        match u {
            v if v < 0.4 => "minecraft:coarse_dirt",
            v if v < 0.7 => "minecraft:grass_block",
            v if v < 0.85 => "minecraft:podzol",
            _ => "minecraft:moss_block",
        }
    } else {
        "minecraft:sand"
    };
    out.extend(Span::new(f - 1.0, f, Mode::Line, Mat::Block(floor_block), k));
    if dp < pr + 1.6 {
        out.extend(Span::new(w - 2.0 - depth, w - 1.0, Mode::Seal, sandstone, k));
        out.extend(Span::new(w - 2.0 - depth, w - 1.0, Mode::Line, sandstone, k));
    }
    // the palms: trunks of jungle log stepping once toward the water, a crown of fronds
    for &[bx, bz, height, lx, lz] in &o.palms {
        let base = w;
        let knee = height / 2;
        let (tx, tz) = (bx + lx, bz + lz);
        if (x, z) == (bx, bz) {
            out.extend(Span::new(base, base + f64::from(knee), Mode::Fill, Mat::Block("minecraft:jungle_log"), k));
        }
        if (x, z) == (tx, tz) {
            out.extend(Span::new(base + f64::from(knee), base + f64::from(height), Mode::Fill, Mat::Block("minecraft:jungle_log"), k));
        }
        let (ox, oz) = (x - tx, z - tz);
        let top = base + f64::from(height);
        let r2 = ox * ox + oz * oz;
        let leaves = Mat::Block("minecraft:jungle_leaves[persistent=true]");
        // (the crown at the top, fronds out along the eight ways, drooping at their tips)
        let way = ox == 0 || oz == 0 || ox.abs() == oz.abs();
        if r2 <= 2 {
            out.extend(Span::new(top, top + 1.0, Mode::Fill, leaves, k));
        } else if way && r2 <= 9 {
            out.extend(Span::new(top - 1.0 + f64::from(i32::from(r2 <= 4)), top + f64::from(i32::from(r2 <= 4)), Mode::Fill, leaves, k));
        } else if way && (ox == 0 || oz == 0) && r2 == 16 {
            out.extend(Span::new(top - 2.0, top - 1.0, Mode::Fill, leaves, k));
        }
    }
    let trunk = o.palms.iter().any(|p| (x, z) == (p[0], p[1]) || (x, z) == (p[0] + p[3], p[1] + p[4]));
    // the plants on the banks (sugar cane at the water's edge at decoration, where it has the water beside it): grass
    // and ferns on the lawn, azalea here and there
    let v = hash(seed, x, 33, z);
    if trunk || dp < pr + 1.5 {
    } else if floor_block == "minecraft:grass_block" {
        let plant = match v {
            v if v < 0.3 => Some("minecraft:short_grass"),
            v if v < 0.38 => Some("minecraft:fern"),
            v if v < 0.41 => Some("minecraft:azalea"),
            v if v < 0.43 => Some("minecraft:flowering_azalea"),
            _ => None,
        };
        if let Some(b) = plant {
            out.extend(Span::new(f, f + 1.0, Mode::Fill, Mat::Block(b), k));
        }
    }

}

/// The desert's decoration in the chunk at x0 z0, on its finished blocks: any sand of the tier's over air turned to
/// sandstone (vanilla's carvers come after the fill); cacti, dead bushes and bones in the pits and on the dunes; the
/// oasis's spring.
pub fn decorate(world: &Arc<World>, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell, plan: &mut Vec<([i32; 3], &'static str)>) {
    let near = near(world, x0, z0);
    if !near.any {
        return;
    }
    let seed = world.seed();
    let air = |c: Cell| c == Cell::Air;
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx, z0 + dz);
            let c = world.cached_column(x, z);
            let mut spans = Vec::new();
            column(world, &near, x, z, &c, &mut spans);
            if spans.is_empty() {
                continue;
            }
            let red = spans.iter().any(|s| s.mat == Mat::RedWall || s.mat == Mat::Block("minecraft:red_sand"));
            // sand over air: sandstone (from the lowest up, so the sand over it rests on it)
            let mut fixed: Vec<i32> = Vec::new();
            for s in spans.iter().filter(|s| matches!(s.mat, Mat::Block("minecraft:sand" | "minecraft:red_sand"))) {
                for y in s.lo..s.hi {
                    if air(look([x, y - 1, z])) && !fixed.contains(&(y - 1)) && look([x, y, z]) == Cell::Solid {
                        plan.push(([x, y, z], if red { "minecraft:red_sandstone" } else { "minecraft:sandstone" }));
                        fixed.push(y);
                    }
                }
            }
            // the pits' and the dunes' plants and bones: on a sand floor, open over it
            let pit = near.pits.iter().find(|p| (f64::from(x) + 0.5 - p.x).hypot(f64::from(z) + 0.5 - p.z) < p.r * 0.85);
            let dune = near.chambers.iter().any(|ch| (f64::from(x) + 0.5 - ch.x).hypot(f64::from(z) + 0.5 - ch.z) < ch.r * 0.8);
            let oasis_sand = near.oases.iter().any(|o| {
                let dp = (f64::from(x) + 0.5 - o.pool[0]).hypot(f64::from(z) + 0.5 - o.pool[1]);
                let d = (f64::from(x) + 0.5 - o.x).hypot(f64::from(z) + 0.5 - o.z);
                dp > o.pool[2] + 8.0 && d < o.r * 0.85
            });
            if pit.is_none() && !dune && !oasis_sand {
                continue;
            }
            let Some(floor) = spans
                .iter()
                .filter(|s| s.mode == Mode::Cut && s.mat == AIR)
                .map(|s| s.lo)
                .min()
                .and_then(|lo| (lo..lo + 8).find(|&y| air(look([x, y, z])) && !air(look([x, y - 1, z]))))
            else {
                continue;
            };
            let u = hash(seed, x, 41, z);
            // a cactus on a 4-block lattice, at 0 to 2 in its cell (so no two side by side, even across cells), with
            // air on its four sides all the way up
            let (cx, cz) = (x.div_euclid(4), z.div_euclid(4));
            let lattice = (x.rem_euclid(4), z.rem_euclid(4)) == ((hash(seed, cx, 42, cz) * 3.0) as i32, (hash(seed, cx, 43, cz) * 3.0) as i32);
            let share = if pit.is_some() { 0.55 } else { 0.12 };
            if lattice && u < share && !red {
                let tall = 1 + (hash(seed, x, 44, z) * 3.0) as i32;
                let clear = (floor..floor + tall + 1).all(|y| {
                    air(look([x, y, z])) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|&(ox, oz)| air(look([x + ox, y, z + oz])))
                });
                if clear && !air(look([x, floor - 2, z])) {
                    plan.push(([x, floor - 1, z], "minecraft:sand"));
                    for y in floor..floor + tall {
                        plan.push(([x, y, z], "minecraft:cactus"));
                    }
                    continue;
                }
            }
            let v = hash(seed, x, 45, z);
            let bones = if pit.is_some() { 0.05 } else { 0.012 };
            if v < 0.1 {
                plan.push(([x, floor, z], "minecraft:dead_bush"));
            } else if v < 0.1 + bones {
                let axis = if hash(seed, x, 46, z) < 0.5 { "minecraft:bone_block[axis=x]" } else { "minecraft:bone_block[axis=z]" };
                plan.push(([x, floor, z], axis));
            }
        }
    }
    // the oasis's spring: a notch in the dome's wall 2 to 4 over the pool, falling into it (springs.rs's fall); sugar
    // cane round the pool where its ground has the water beside it
    for o in &near.oases {
        spring(seed, o, x0, z0, look, plan);
        cane(seed, o, x0, z0, look, plan);
    }
}

fn cane(seed: u64, o: &Oasis, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell, plan: &mut Vec<([i32; 3], &'static str)>) {
    let w = o.floor as i32;
    let [px, pz, pr, _] = o.pool;
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx, z0 + dz);
            let dp = (f64::from(x) + 0.5 - px).hypot(f64::from(z) + 0.5 - pz);
            if dp < pr - 1.0 || dp > pr + 2.0 || hash(seed, x, 34, z) > 0.6 {
                continue;
            }
            let ground = look([x, w - 1, z]);
            if matches!(ground, Cell::Air | Cell::Water) || look([x, w, z]) != Cell::Air {
                continue;
            }
            if ![(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(ox, oz)| look([x + ox, w - 1, z + oz]) == Cell::Water) {
                continue;
            }
            let tall = 1 + (hash(seed, x, 35, z) * 3.0) as i32;
            for y in w..w + tall {
                if look([x, y, z]) != Cell::Air {
                    break;
                }
                plan.push(([x, y, z], "minecraft:sugar_cane"));
            }
        }
    }
}

fn spring(seed: u64, o: &Oasis, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell, plan: &mut Vec<([i32; 3], &'static str)>) {
    let rock = |c: Cell| matches!(c, Cell::Solid | Cell::Ore);
    let w = o.floor as i32;
    let lip = w + 2 + (hash(seed, o.x as i32, 51, o.z as i32) * 2.0) as i32;
    let [px, pz, pr, _] = o.pool;
    // the pool's columns in this chunk, by the wall (rock beside them from the water's top up past the lip)
    for dz in 1..15 {
        for dx in 1..15 {
            let (x, z) = (x0 + dx, z0 + dz);
            if (f64::from(x) + 0.5 - px).hypot(f64::from(z) + 0.5 - pz) >= pr - 0.5 || look([x, w - 1, z]) != Cell::Water {
                continue;
            }
            if !(w..=lip + 1).all(|y| look([x, y, z]) == Cell::Air) {
                continue;
            }
            for dir in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (wx, wz) = (x + dir.0, z + dir.1);
                let (sx, sz) = (dir.1, dir.0);
                if (w..=lip + 1).all(|y| rock(look([wx, y, wz])))
                    && rock(look([wx + dir.0, lip, wz + dir.1]))
                    && rock(look([wx + sx, lip, wz + sz]))
                    && rock(look([wx - sx, lip, wz - sz]))
                {
                    for y in w..lip {
                        plan.push(([x, y, z], "minecraft:water[level=8]"));
                    }
                    plan.push(([x, lip, z], "minecraft:water[level=1]"));
                    plan.push(([wx, lip, wz], "minecraft:water"));
                    return;
                }
            }
        }
    }
}

/// The desert's cave biomes' bands under a column: the oasis's (its dome, floor less 3 to its roof and 3 over) and
/// the desert caves' (the province's cave level: its galleries' and chambers' floors less 4 up to 14 over).
pub fn bands(world: &Arc<World>, x: i32, z: i32, c: &Column) -> (Option<(i32, i32)>, Option<(i32, i32)>) {
    thread_local! {
        static NEAR: std::cell::RefCell<((u64, i32, i32), Option<Arc<Near>>)> = const { std::cell::RefCell::new(((0, i32::MIN, 0), None)) };
    }
    let key = (world.seed(), x >> 4, z >> 4);
    let near = NEAR.with_borrow_mut(|(k, n)| {
        if *k != key || n.is_none() {
            *n = Some(Arc::new(near(world, x & !15, z & !15)));
            *k = key;
        }
        n.clone().unwrap()
    });
    if !near.any {
        return (None, None);
    }
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    let seed = world.seed();
    let oasis = near.oases.iter().find_map(|o| {
        let (f, d) = o.floor_at(seed, fx, fz)?;
        (d < 1.05).then(|| ((o.floor - 1.0 - o.pool[3] - 3.0).floor() as i32, (f + o.h + 3.0) as i32))
    });
    let desert = (province(world, x, z, c) > 0.5).then(|| {
        let l = level(world, x, z);
        ((l - 7.0) as i32, (l + 14.0) as i32)
    });
    (oasis, desert)
}

/// The desert caves' volumes within r of x z: the dune chambers and the oases.
pub fn sites_near(world: &Arc<World>, x: i32, z: i32, r: i32, out: &mut Vec<Site>) {
    let (i0, i1) = ((x - r).div_euclid(CHAMBER_CELL), (x + r).div_euclid(CHAMBER_CELL));
    let (j0, j1) = ((z - r).div_euclid(CHAMBER_CELL), (z + r).div_euclid(CHAMBER_CELL));
    for j in j0..=j1 {
        for i in i0..=i1 {
            if let Some(ch) = chamber_in(world, i, j) {
                out.push(Site {
                    kind: Kind::Desert,
                    min: [(ch.x - ch.r) as i32, ch.floor as i32, (ch.z - ch.r) as i32],
                    max: [(ch.x + ch.r) as i32, (ch.floor + ch.h) as i32 + 1, (ch.z + ch.r) as i32],
                });
            }
        }
    }
    for o in oases_near(world, x, z, r) {
        out.push(Site {
            kind: Kind::Desert,
            min: [(o.x - o.r) as i32, (o.floor - 1.0 - o.pool[3]) as i32, (o.z - o.r) as i32],
            max: [(o.x + o.r) as i32, (o.floor + o.h) as i32 + 1, (o.z + o.r) as i32],
        });
    }
}

/// The oases within r of x z.
pub fn oases_near(world: &Arc<World>, x: i32, z: i32, r: i32) -> Vec<Oasis> {
    let (i0, i1) = ((x - r).div_euclid(OASIS_CELL), (x + r).div_euclid(OASIS_CELL));
    let (j0, j1) = ((z - r).div_euclid(OASIS_CELL), (z + r).div_euclid(OASIS_CELL));
    let mut out = Vec::new();
    for j in j0..=j1 {
        for i in i0..=i1 {
            if let Some(o) = oasis_in(world, i, j)
                && (o.x - f64::from(x)).hypot(o.z - f64::from(z)) <= f64::from(r) + o.r
            {
                out.push(o);
            }
        }
    }
    out
}

/// The pits within r of x z.
pub fn pits_near(world: &Arc<World>, x: i32, z: i32, r: i32) -> Vec<Pit> {
    let (i0, i1) = ((x - r).div_euclid(PIT_CELL), (x + r).div_euclid(PIT_CELL));
    let (j0, j1) = ((z - r).div_euclid(PIT_CELL), (z + r).div_euclid(PIT_CELL));
    let mut out = Vec::new();
    for j in j0..=j1 {
        for i in i0..=i1 {
            if let Some(p) = pit_in(world, i, j)
                && (p.x - f64::from(x)).hypot(p.z - f64::from(z)) <= f64::from(r)
            {
                out.push(p);
            }
        }
    }
    out
}

/// The skylights and pits within r of x z (openings), and the oases' springs (falls), for Wilds.
pub fn sense(world: &Arc<World>, x: i32, z: i32, r: i32, sense: &mut Sense) {
    for o in oases_near(world, x, z, r) {
        let g = world.cached_column(o.sky[0] as i32, o.sky[1] as i32).ground;
        sense.openings.push(([o.sky[0] as f32, g, o.sky[1] as f32], o.sky[2] as f32, [0.0, 1.0, 0.0]));
        sense.lakes.push(([o.pool[0] as f32, o.floor as f32, o.pool[1] as f32], o.pool[2] as f32));
    }
    for p in pits_near(world, x, z, r) {
        sense.openings.push(([p.x as f32, (p.ground - p.depth) as f32, p.z as f32], p.r as f32, [0.0, 1.0, 0.0]));
    }
}
