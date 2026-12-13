//! The variants of vanilla's own cave biomes (docs/caves.md 2.5), only where vanilla already puts them, under the band:
//!
//! - **Lush gardens**: a domed hall on moss, with clay-floored pools stepped across by big dripleaf, rooted-dirt plugs in
//!   the vault hung with roots, cave vines with glow berries, azalea on the floor.
//! - **Deep dark rifts**: a crevasse 3 to 6 wide and 20 to 35 deep, lined with sculk, a few sculk sensors on its floor;
//!   and at one end a hall of sculk-wrapped ruins (a colonnade of deepslate bricks, lintels fallen). No shrieker, no
//!   catalyst: no warden comes of them.
//! - **The sculk fringe** (`fringe`): sculk and sculk veins reaching up to 24 blocks out of the deep dark into the caves
//!   beside it, thinning out, laid as the chunk is decorated.

use super::super::super::{World, ops};
use super::super::Cell;
use super::rooms::{Dome, Domes};
use super::{Deep, FLOOR, no, Planned, Put, SIDES, TOP, Type, Under, add, clear_of_structures, ground_suits, hash3, noise3, state, vanilla_under};
use std::f64::consts::TAU;
use std::sync::Arc;

// ---- lush gardens ----------------------------------------------------------------------------------------------------

pub struct Garden {
    seed: u64,
    domes: Domes,
}

impl Garden {
    /// Whether a column is a pool: a hollow of the terraces whose four neighbours' floors stand no lower.
    fn pool(&self, x: i32, z: i32, floor: i32) -> bool {
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        if self.domes.terrace(fx, fz) > -1 || noise3(self.seed ^ 0x9001, fx, 0.0, fz, 9.0) < -0.2 {
            return false;
        }
        [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dz)| self.domes.span(x + dx, z + dz).is_some_and(|(f, _)| f >= floor))
    }

    pub fn column(&self, x: i32, z: i32, out: &mut Vec<(i32, Put)>) {
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        let Some((floor, roof)) = self.domes.span(x, z) else {
            if let Some((r, d)) = self.domes.reach(fx, fz)
                && r < 1.15
            {
                for y in d.y0 - 4..=(d.y0 + d.h as i32 + 3).min(TOP) {
                    out.push((y, Put::Damp("minecraft:deepslate")));
                }
            }
            return;
        };
        for y in floor - 5..floor - 2 {
            out.push((y, Put::Seal("minecraft:deepslate")));
        }
        let pool = self.pool(x, z, floor);
        if pool {
            out.push((floor - 2, Put::Set("minecraft:clay")));
            out.push((floor - 1, Put::Set("minecraft:clay")));
            out.push((floor, Put::Set("minecraft:water")));
            // big dripleaf standing in the pool, a step across it
            let h = hash3(self.seed, x, floor, z, 0xD1);
            if h < 0.14 {
                let facing = ["north", "south", "east", "west"][(h * 1000.0) as usize % 4];
                out.push((floor, Put::Set(state(format!("minecraft:big_dripleaf_stem[facing={facing},waterlogged=true]")))));
                let tall = (hash3(self.seed, x, floor, z, 0xD2) * 3.0) as i32;
                for k in 1..=tall {
                    out.push((floor + k, Put::Set(state(format!("minecraft:big_dripleaf_stem[facing={facing},waterlogged=false]")))));
                }
                out.push((floor + tall + 1, Put::Set(state(format!("minecraft:big_dripleaf[facing={facing},tilt=none,waterlogged=false]")))));
            }
        } else {
            out.push((floor - 2, Put::Set("minecraft:dirt")));
            out.push((floor - 1, Put::Set("minecraft:dirt")));
            out.push((floor, Put::Set(if noise3(self.seed ^ 0xC1A, fx, 0.0, fz, 6.0) > 0.55 { "minecraft:clay" } else { "minecraft:moss_block" })));
        }
        let lowest = out.iter().filter(|(y, _)| *y > floor).map(|(y, _)| *y).max().unwrap_or(floor);
        for y in lowest.max(floor) + 1..=roof {
            out.push((y, Put::Set("minecraft:air")));
        }
        // rooted-dirt plugs in the vault (hung with roots in the decoration), moss elsewhere on it
        let (gx, gz) = (x.div_euclid(9), z.div_euclid(9));
        let plug = hash3(self.seed, gx, 0, gz, 0x2007) < 0.4 && (x - (gx * 9 + 4)).abs() + (z - (gz * 9 + 4)).abs() <= 2;
        out.push((roof + 1, Put::Set(if plug { "minecraft:rooted_dirt" } else { "minecraft:moss_block" })));
        out.push((roof + 2, Put::Set(if plug { "minecraft:rooted_dirt" } else { "minecraft:deepslate" })));
        out.push((roof + 3, Put::Damp("minecraft:deepslate")));
        // azalea on the moss
        if !pool && hash3(self.seed, x, floor, z, 0xA2A) < 0.02 {
            out.push((floor + 1, Put::Set(if hash3(self.seed, x, floor, z, 0xA2B) < 0.4 { "minecraft:flowering_azalea" } else { "minecraft:azalea" })));
        }
    }

    pub fn decorate(&self, site: &Deep, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell, plan: &mut Vec<([i32; 3], &'static str)>) {
        let planned = Planned::new(site, x0, z0, 0);
        for z in z0..z0 + 16 {
            for x in x0..x0 + 16 {
                let Some((floor, roof)) = self.domes.span(x, z) else { continue };
                let p = [x, roof, z];
                if look(p) != Cell::Air || look(add(p, [0, 1, 0])) == Cell::Air {
                    continue;
                }
                let h = hash3(self.seed, x, roof, z, 0xDEC0);
                if planned.at(add(p, [0, 1, 0])) == Some("minecraft:rooted_dirt") {
                    if h < 0.7 {
                        plan.push((p, "minecraft:hanging_roots[waterlogged=false]"));
                    }
                } else if h < 0.025 {
                    // cave vines, here and there (vanilla's own lush caves hang theirs too), glow berries on about a third
                    let len = 2 + (hash3(self.seed, x, roof, z, 0xDEC1) * 4.0) as i32;
                    let len = len.min(roof - floor - 3);
                    for k in 0..len {
                        let q = [x, roof - k, z];
                        if look(q) != Cell::Air {
                            break;
                        }
                        let berries = hash3(self.seed, x, roof - k, z, 0xDEC2) < 0.35;
                        let b = if k + 1 == len { format!("minecraft:cave_vines[age=25,berries={berries}]") } else { format!("minecraft:cave_vines_plant[berries={berries}]") };
                        plan.push((q, state(b)));
                    }
                } else if noise3(self.seed ^ 0x11C, f64::from(x), 0.0, f64::from(z), 7.0) > 0.0 && h < 0.75 {
                    // glow lichen in patches on the vault: its glow shows the vault, and vanilla's own lush cave vines,
                    // placed after these (their scan up stops at the lichen), hang fewer through the hall
                    plan.push((p, "minecraft:glow_lichen[down=false,east=false,north=false,south=false,up=true,waterlogged=false,west=false]"));
                }
                // moss carpet over the moss floor, here and there
                let f = [x, floor + 1, z];
                if planned.at([x, floor, z]) == Some("minecraft:moss_block") && look(f) == Cell::Air && hash3(self.seed, x, floor, z, 0xCA9) < 0.25 {
                    plan.push((f, "minecraft:moss_carpet"));
                }
            }
        }
    }
}

pub fn garden(world: &Arc<World>, rng: &mut ops::Rng, at: [f64; 2]) -> Option<(Garden, ([i32; 3], [i32; 3]))> {
    let seed = ops::mix(&[world.seed(), rng.next_u64()]);
    let c = world.cached_column(at[0] as i32, at[1] as i32);
    // the hall inside vanilla's lush caves at its height (their depth 0.2..0.9 under the map's ground), under the band
    let lowest = (f64::from(c.ground) - 0.9 * 128.0).ceil() as i32 + 2;
    let h = rng.uniform(12.0, 20.0);
    let hi = TOP - h as i32 - 4;
    let lo = lowest.max(FLOOR + 6);
    if lo > hi {
        return no("floor");
    }
    let y0 = rng.int(i64::from(lo), i64::from(hi) + 1) as i32;
    if vanilla_under(&c, f64::from(y0)) != Some(Under::Lush) || vanilla_under(&c, f64::from(y0) + h) != Some(Under::Lush) {
        return no("vanilla biome");
    }
    let r = [rng.uniform(18.0, 34.0), rng.uniform(18.0, 34.0)];
    let mut domes = vec![Dome { c: at, r, y0, h }];
    for _ in 0..rng.int(1, 4) {
        let a = rng.uniform(0.0, TAU);
        let gr = rng.uniform(7.0, 12.0);
        domes.push(Dome { c: [at[0] + (r[0] + gr * 0.3) * a.cos(), at[1] + (r[1] + gr * 0.3) * a.sin()], r: [gr, gr], y0, h: rng.uniform(7.0, 10.0) });
    }
    let domes = Domes { seed, domes };
    let reach = r[0].max(r[1]) + 16.0;
    if !ground_suits(world, Type::Lush, at, reach, y0, y0 + h as i32) {
        return no("ground");
    }
    let mut b = domes.bounds();
    if !clear_of_structures(world, [f64::from(b.0[0]), f64::from(b.0[2]), f64::from(b.1[0]), f64::from(b.1[2])], &[at], reach + 30.0) {
        return no("structures");
    }
    b.1[1] = b.1[1].min(TOP);
    Some((Garden { seed, domes }, b))
}

// ---- deep dark rifts -------------------------------------------------------------------------------------------------

pub struct Rift {
    seed: u64,
    pts: Vec<[f64; 2]>,
    top: i32,
    bottom: i32,
    half: f64,
    hall: Domes,
}

impl Rift {
    fn near(&self, x: f64, z: f64) -> (f64, f64) {
        let mut best = (f64::MAX, 0.0);
        let n = self.pts.len() - 1;
        for k in 0..n {
            let (a, b) = (self.pts[k], self.pts[k + 1]);
            let (vx, vz) = (b[0] - a[0], b[1] - a[1]);
            let t = (((x - a[0]) * vx + (z - a[1]) * vz) / (vx * vx + vz * vz)).clamp(0.0, 1.0);
            let d = (x - a[0] - t * vx).hypot(z - a[1] - t * vz);
            if d < best.0 {
                best = (d, (k as f64 + t) / n as f64);
            }
        }
        best
    }

    /// The rift's half-width at a share s along it and height y (a V, tapering at its ends).
    fn width(&self, s: f64, y: i32) -> f64 {
        let end = (s.min(1.0 - s) * 6.0).min(1.0);
        let v = f64::from(y - self.bottom) / f64::from(self.top - self.bottom);
        self.half * end * (0.3 + 0.7 * v.clamp(0.0, 1.0)) * (1.0 + 0.3 * noise3(self.seed, s * 40.0, f64::from(y), 0.0, 6.0))
    }

    /// A ruin's block at a hall block: a colonnade on a 5-block grid, 2 by 2 pillars, some broken short, lintels
    /// between the whole ones, a share wrapped in sculk.
    fn ruin(&self, x: i32, y: i32, z: i32, floor: i32, roof: i32) -> Option<&'static str> {
        let (gx, gz) = (x.div_euclid(6), z.div_euclid(6));
        let (lx, lz) = (x.rem_euclid(6), z.rem_euclid(6));
        let whole = |gx: i32, gz: i32| hash3(self.seed, gx, 0, gz, 0x9111) < 0.45;
        let height = |gx: i32, gz: i32| if whole(gx, gz) { roof - floor - 2 } else { 1 + (hash3(self.seed, gx, 1, gz, 0x9112) * 5.0) as i32 };
        let k = y - floor;
        let pillar = lx < 2 && lz < 2 && k >= 1 && k <= height(gx, gz);
        let lintel = whole(gx, gz) && k == roof - floor - 2 && ((lx < 2 && whole(gx, gz + 1)) || (lz < 2 && whole(gx + 1, gz)));
        if !(pillar || lintel) {
            return None;
        }
        let h = hash3(self.seed, x, y, z, 0x9113);
        Some(if h < 0.4 {
            "minecraft:sculk"
        } else if lintel {
            "minecraft:deepslate_tiles"
        } else if pillar && k == height(gx, gz) && whole(gx, gz) {
            "minecraft:chiseled_deepslate"
        } else if h < 0.6 {
            "minecraft:cracked_deepslate_bricks"
        } else {
            "minecraft:deepslate_bricks"
        })
    }

    pub fn column(&self, x: i32, z: i32, out: &mut Vec<(i32, Put)>) {
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        // the ruin hall
        if let Some((floor, roof)) = self.hall.span(x, z) {
            for y in floor - 3..floor {
                out.push((y, Put::Seal("minecraft:deepslate")));
            }
            out.push((floor, Put::Set(if hash3(self.seed, x, floor, z, 0x5C) < 0.5 { "minecraft:sculk" } else { "minecraft:deepslate_tiles" })));
            for y in floor + 1..=roof {
                out.push((y, Put::Set(self.ruin(x, y, z, floor, roof).unwrap_or("minecraft:air"))));
            }
            out.push((roof + 1, Put::Coat("minecraft:sculk")));
            out.push((roof + 2, Put::Damp("minecraft:deepslate")));
        }
        // the crevasse
        let (d, s) = self.near(fx, fz);
        if d > self.half + 2.0 {
            return;
        }
        for y in self.bottom - 1..=self.top {
            let w = self.width(s, y);
            if d <= w {
                let p = if y == self.bottom {
                    if hash3(self.seed, x, y, z, 0x5E) < 0.03 { Put::Set("minecraft:sculk_sensor") } else { Put::Set("minecraft:air") }
                } else if y < self.bottom {
                    Put::Set("minecraft:sculk")
                } else {
                    Put::Set("minecraft:air")
                };
                out.push((y, p));
            } else if d <= w + 1.2 {
                out.push((y, Put::Coat("minecraft:sculk")));
                out.push((y, Put::Seal("minecraft:deepslate")));
            }
        }
    }

    pub fn decorate(&self, site: &Deep, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell, plan: &mut Vec<([i32; 3], &'static str)>) {
        // sculk veins on the rift's lining where it meets the air
        let planned = Planned::new(site, x0, z0, 1);
        for (x, z, puts) in planned.in_chunk(x0, z0) {
            for &(y, put) in puts {
                let p = [x, y, z];
                if put != Put::Set("minecraft:air") || look(p) != Cell::Air || hash3(self.seed, x, y, z, 0x7E1) > 0.18 {
                    continue;
                }
                let mut faces = Vec::new();
                for (d, _) in SIDES {
                    if look(add(p, d)) == Cell::Solid {
                        faces.push(d);
                    }
                }
                if let Some(s) = veins(&faces) {
                    plan.push((p, s));
                }
            }
        }
    }
}

/// A sculk vein's state on the given solid sides.
fn veins(sides: &[[i32; 3]]) -> Option<&'static str> {
    if sides.is_empty() {
        return None;
    }
    let has = |d: [i32; 3]| sides.contains(&d);
    Some(state(format!(
        "minecraft:sculk_vein[down={},east={},north={},south={},up={},waterlogged=false,west={}]",
        has([0, -1, 0]),
        has([1, 0, 0]),
        has([0, 0, -1]),
        has([0, 0, 1]),
        has([0, 1, 0]),
        has([-1, 0, 0])
    )))
}

pub fn rift(world: &Arc<World>, rng: &mut ops::Rng, at: [f64; 2], cell: [f64; 4]) -> Option<(Rift, ([i32; 3], [i32; 3]))> {
    let seed = ops::mix(&[world.seed(), rng.next_u64()]);
    let c = world.cached_column(at[0] as i32, at[1] as i32);
    // inside vanilla's deep dark (depth 1.1 and more under the map's ground), under the band
    let dark_top = (f64::from(c.ground) - 1.1 * 128.0).floor() as i32 - 2;
    let top = dark_top.min(TOP - 2).min(-16);
    let depth = rng.int(20, 36) as i32;
    let bottom = (top - depth).max(FLOOR + 1);
    if top - bottom < 14 || vanilla_under(&c, f64::from(top)) != Some(Under::DeepDark) {
        return no("floor");
    }
    let n = rng.int(12, 26) as usize;
    let mut a = rng.uniform(0.0, TAU);
    let mut pts = vec![at];
    for _ in 1..n {
        let p = *pts.last()?;
        a += rng.normal() * 0.15;
        pts.push([p[0] + 4.0 * a.cos(), p[1] + 4.0 * a.sin()]);
    }
    for p in &pts {
        if p[0] < cell[0] + 40.0 || p[0] > cell[2] - 40.0 || p[1] < cell[1] + 40.0 || p[1] > cell[3] - 40.0 {
            return no("cell edge");
        }
        let pc = world.cached_column(p[0] as i32, p[1] as i32);
        if vanilla_under(&pc, f64::from(top)) != Some(Under::DeepDark) || pc.to_sea < super::SEA_CLEAR {
            return no("vanilla biome");
        }
    }
    let end = *pts.last()?;
    let hr = rng.uniform(12.0, 18.0);
    let hall_y = bottom + rng.int(4, 9) as i32;
    let hall_h = rng.uniform(10.0, 13.0).min(f64::from(top + 6 - hall_y));
    let hall = Domes { seed: seed ^ 0x4A11, domes: vec![Dome { c: [end[0] + a.cos() * hr * 0.7, end[1] + a.sin() * hr * 0.7], r: [hr, hr * rng.uniform(0.75, 1.0)], y0: hall_y, h: hall_h }] };
    if !ground_suits(world, Type::Dark, at, 20.0, bottom, top) {
        return no("ground");
    }
    let half = rng.uniform(1.5, 3.0);
    let (mut x0, mut z0, mut x1, mut z1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in &pts {
        x0 = x0.min(p[0]);
        z0 = z0.min(p[1]);
        x1 = x1.max(p[0]);
        z1 = z1.max(p[1]);
    }
    let hb = hall.bounds();
    let min = [((x0 - half - 4.0).floor() as i32).min(hb.0[0]), bottom - 2, ((z0 - half - 4.0).floor() as i32).min(hb.0[2])];
    let max = [((x1 + half + 4.0).ceil() as i32).max(hb.1[0]), top.max(hb.1[1]).min(TOP), ((z1 + half + 4.0).ceil() as i32).max(hb.1[2])];
    let sample: Vec<[f64; 2]> = pts.iter().step_by(3).copied().chain([hall.domes[0].c]).collect();
    if !clear_of_structures(world, [f64::from(min[0]), f64::from(min[2]), f64::from(max[0]), f64::from(max[2])], &sample, hr + 10.0) {
        return no("structures");
    }
    Some((Rift { seed, pts, top, bottom, half, hall }, (min, max)))
}

// ---- the sculk fringe ------------------------------------------------------------------------------------------------

/// How far (blocks) the sculk reaches out of the deep dark.
const FRINGE: f64 = 24.0;

/// The sculk fringe in the chunk at x0 z0: on the floors of vanilla's caves just above or beside the deep dark, sculk
/// veins and now and then sculk, thinning out over FRINGE blocks.
pub fn fringe(world: &Arc<World>, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell, plan: &mut Vec<([i32; 3], &'static str)>) {
    let mid = world.cached_column(x0 + 8, z0 + 8);
    // only near the deep dark: low erosion and deep ground
    if mid.erosion > -0.2 || mid.ground < 70.0 {
        return;
    }
    let seed = world.seed();
    // nothing near an ancient city (its own sculk is vanilla's)
    let box_ = [f64::from(x0), f64::from(z0), f64::from(x0 + 15), f64::from(z0 + 15)];
    if !super::clear_of_structures(world, box_, &[[f64::from(x0 + 8), f64::from(z0 + 8)]], 12.0) {
        return;
    }
    for z in z0..z0 + 16 {
        for x in x0..x0 + 16 {
            let c = world.cached_column(x, z);
            let dark_top = f64::from(c.ground) - 1.1 * 128.0;
            // how far out of the deep dark sideways (an erosion margin, in blocks), and the floor's height range
            let side = if c.erosion <= -0.375 { 0.0 } else { (f64::from(c.erosion) + 0.375) / 0.1 * FRINGE };
            if side >= FRINGE {
                continue;
            }
            let lo = (dark_top.floor() as i32 - if side > 0.0 { 8 } else { 0 }).max(-62);
            let hi = ((dark_top + FRINGE) as i32).min(TOP);
            for y in lo..=hi {
                let up = (f64::from(y) - dark_top).max(0.0);
                let out = up.max(side);
                if out >= FRINGE || (side == 0.0 && up == 0.0 && f64::from(y) < dark_top) {
                    continue;
                }
                let p = [x, y, z];
                let f = 1.0 - out / FRINGE;
                let h = hash3(seed, x, y, z, 0xF61);
                if h > 0.3 * f * f {
                    continue;
                }
                let below = add(p, [0, -1, 0]);
                if look(p) != Cell::Air || look(below) != Cell::Solid {
                    continue;
                }
                if h < 0.06 * f * f {
                    plan.push((below, "minecraft:sculk"));
                } else {
                    plan.push((p, veins(&[[0, -1, 0]]).unwrap_or("minecraft:sculk_vein")));
                }
            }
        }
    }
}
