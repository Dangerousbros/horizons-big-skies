//! Scree cones (docs/small-scale.md item 4), built at decoration (detail.rs): the fans of fallen rock at the feet of
//! the walls and gullies. The map paints scree on a wall's foot (surface.rs), but with no body; here each cone stands
//! up against the wall.
//!
//! In each CELL cell the wall or gully foot with the most rise over it (RISE.0 at least within RISE.1 blocks, looked
//! for on a STEP-block grid, on level ground: TOE) takes a cone: its apex up against the wall, CONE.0 of the rise over the foot (CONE.1 at
//! most), its face falling at the scree's slope (CONE.2 a block) out to CONE.3..CONE.4 blocks from the foot, wider
//! down the fall line than across it, its blocks filling the open corner against the rock. Gravel, andesite,
//! cobble and tuff on its face, the country's rock in it, and a few big blocks rolled out past its toe.
use super::{Column, DRY, World, boulders, ops};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

const CELL: i32 = 24;
/// The grid (blocks) a cell's feet are looked for on.
const STEP: i32 = 4;
/// The rise over a foot (the highest ground RISE.1 blocks round, less its own) a cone needs, and the foot's slope at
/// most.
const RISE: (f64, f64, f32) = (8.0, 6.0, 0.35);
/// A cone: its apex over the foot (a share of the rise, at most), its face's fall a block, its reach (blocks from the
/// foot, least and most).
const CONE: (f64, f64, f64, f64, f64) = (0.6, 13.0, 0.75, 6.0, 20.0);
/// The ground out from a foot (blocks from it, away from the wall) that must lie within TOE.1 blocks of its level.
const TOE: ([f64; 3], f32) = ([6.0, 11.0, 16.0], 3.0);
/// The rise a grid step round a foot must show before the ring about it is looked at.
const PRE: f32 = 4.0;
/// How far into the wall the apex sits (blocks).
const APEX_IN: f64 = 2.5;

#[derive(Clone, Copy)]
struct Cone {
    x: f64,
    z: f64,
    base: f64,
    h: f64,
    r: f64,
    /// downhill, away from the wall
    dir: [f64; 2],
    seed: u64,
}

fn unit(seed: u64, i: i32, j: i32, salt: u64) -> f64 {
    (ops::mix(&[seed ^ 0x5C4EE, i as u64, j as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// The rise over a column and the way to the highest ground (a unit vector toward the wall).
fn rise(world: &Arc<World>, x: i32, z: i32, c: &Column) -> (f64, [f64; 2]) {
    let mut best = (f64::NEG_INFINITY, [1.0, 0.0]);
    for k in 0..12 {
        let a = f64::from(k) * std::f64::consts::TAU / 12.0;
        let (dx, dz) = (a.cos(), a.sin());
        let e = world.cached_column(x + (RISE.1 * dx).round() as i32, z + (RISE.1 * dz).round() as i32);
        let r = f64::from(e.ground - c.ground);
        if r > best.0 {
            best = (r, [dx, dz]);
        }
    }
    best
}

thread_local! {
    static CONES: RefCell<HashMap<(u64, i32, i32), Option<Cone>>> = RefCell::new(HashMap::new());
}

fn cone(world: &Arc<World>, i: i32, j: i32) -> Option<Cone> {
    let key = (world.seed(), i, j);
    if let Some(c) = CONES.with_borrow(|m| m.get(&key).copied()) {
        return c;
    }
    let found = find(world, i, j);
    CONES.with_borrow_mut(|m| {
        if m.len() > 40_000 {
            m.clear();
        }
        m.insert(key, found);
    });
    found
}

fn find(world: &Arc<World>, i: i32, j: i32) -> Option<Cone> {
    let seed = world.seed();
    let mut best: Option<(f64, i32, i32, [f64; 2], Column)> = None;
    let jit = |t: u64| (f64::from(STEP) * unit(seed, i, j, t)) as i32;
    let (ox, oz) = (jit(0), jit(1));
    for z in (j * CELL + oz % STEP..(j + 1) * CELL).step_by(STEP as usize) {
        for x in (i * CELL + ox % STEP..(i + 1) * CELL).step_by(STEP as usize) {
            let c = world.cached_column(x, z);
            // (none on a volcano's cone, peaks.rs: one had piled its rubble on a crater's floor, over the lava)
            if c.water > DRY || c.peak == 2 || c.ground < super::ecology::SEA + 2.0 || c.slope > RISE.2 || c.to_water < 3.0 || c.to_sea < 8.0 {
                continue;
            }
            // (no wall within reach: no ground a grid step round, already sampled, two blocks over this; the ring's
            // twelve columns are mostly sampled for nothing else)
            let near = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)]
                .iter()
                .map(|&(dx, dz)| world.cached_column(x + dx * STEP, z + dz * STEP).ground)
                .fold(f32::NEG_INFINITY, f32::max);
            if near < c.ground + PRE {
                continue;
            }
            let (r, toward) = rise(world, x, z, &c);
            if r < RISE.0 || best.as_ref().is_some_and(|b| r <= b.0) {
                continue;
            }
            // (a foot on level ground: the toe's way out from the wall no lower than TOE.1 under it, so no cone on a
            // ledge part way up a mountain)
            let level = TOE.0.iter().all(|&d| {
                let e = world.cached_column(x - (d * toward[0]).round() as i32, z - (d * toward[1]).round() as i32);
                e.ground >= c.ground - TOE.1 && e.ground <= c.ground + TOE.1
            });
            if level {
                best = Some((r, x, z, toward, c));
            }
        }
    }
    let (r, x, z, toward, c) = best?;
    if super::glaciers::ice(world, x, z).0 > 0.0 || super::detail::geo_near(world, x, z) && super::geothermal::at(world, x, z).is_some() {
        return None;
    }
    let k = 0.8 + 0.4 * unit(seed, i, j, 40);
    let h = (CONE.0 * r * k).min(CONE.1);
    Some(Cone {
        x: f64::from(x) + 0.5 + APEX_IN * toward[0],
        z: f64::from(z) + 0.5 + APEX_IN * toward[1],
        base: f64::from(c.ground),
        h,
        r: (h / CONE.2 + APEX_IN).clamp(CONE.3, CONE.4),
        dir: [-toward[0], -toward[1]],
        seed: ops::mix(&[seed, i as u64, j as u64, 0x5C]),
    })
}

impl Cone {
    /// The cone's face over column x z (an absolute height), or None off it.
    fn face(&self, x: i32, z: i32) -> Option<f64> {
        let (dx, dz) = (f64::from(x) + 0.5 - self.x, f64::from(z) + 0.5 - self.z);
        // (a fan: out down the fall line further than across it; behind the apex it is the wall's)
        let along = dx * self.dir[0] + dz * self.dir[1];
        let across = -dx * self.dir[1] + dz * self.dir[0];
        let d = (along.max(0.0).powi(2) + (1.5 * across).powi(2) + (1.5 * along.min(0.0)).powi(2)).sqrt();
        let lump = 0.1 * ops::perlin(self.seed, f64::from(x) / 3.0, f64::from(z) / 3.0)
            + 0.08 * ops::perlin(self.seed ^ 1, f64::from(x) / 9.0, f64::from(z) / 9.0);
        let k = 1.0 - d / self.r + lump;
        // (the face concave, as scree lies: steep under the apex, flattening to the toe)
        (k > 0.0).then(|| self.base + self.h * k.min(1.0).powf(1.4))
    }
}

/// The scree cones' blocks in the chunk at x0 z0.
pub fn build(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    ground: &mut dyn FnMut(i32, i32) -> Option<i32>,
    open: &mut dyn FnMut([i32; 3]) -> bool,
    out: &mut Vec<([i32; 3], &'static str)>,
) {
    let pad = CONE.4 as i32 + 4;
    let mut cones = Vec::new();
    for j in (z0 - pad).div_euclid(CELL)..=(z0 + 15 + pad).div_euclid(CELL) {
        for i in (x0 - pad).div_euclid(CELL)..=(x0 + 15 + pad).div_euclid(CELL) {
            if let Some(c) = cone(world, i, j) {
                cones.push(c);
            }
        }
    }
    if cones.is_empty() {
        return;
    }
    let seed = world.seed();
    for lz in 0..16 {
        for lx in 0..16 {
            let (x, z) = (x0 + lx, z0 + lz);
            let Some(face) = cones.iter().filter_map(|c| c.face(x, z)).max_by(|a, b| a.total_cmp(b))
            else {
                continue;
            };
            let c = world.cached_column(x, z);
            if c.water > DRY || c.to_water < 1.5 || c.volcano.crater {
                continue;
            }
            let Some(g) = ground(x, z) else { continue };
            let hi = (face - 0.5).floor() as i32;
            let (px, pz) = world.map_point(x, z);
            let (rock, weathered) = boulders::rock(world, &c, px, pz, false);
            // (no more than CONE.1 over the ground: a cone over a dip is no tower)
            let top = hi.min(g + CONE.1 as i32);
            for y in g + 1..=top {
                if !open([x, y, z]) {
                    continue;
                }
                let v = (ops::mix(&[seed ^ 0x5C4E, x as u64, y as u64, z as u64]) >> 40) % 20;
                // (the face: its top block, what is seen)
                let b = if y == top {
                    match v {
                        0..=8 => "minecraft:gravel",
                        9..=12 => "minecraft:andesite",
                        13..=15 => weathered,
                        16..=17 => "minecraft:tuff",
                        _ => rock,
                    }
                } else if v < 8 {
                    "minecraft:gravel"
                } else if v < 13 {
                    weathered
                } else {
                    rock
                };
                out.push(([x, y, z], b));
            }
            // the ground's top under the cone's thin edge: gravel too (only where the face meets it, not the wall behind)
            if hi <= g && g - hi <= 1 {
                out.push(([x, g, z], "minecraft:gravel"));
            }
        }
    }
    // the rolled blocks: a few past each cone's toe, down its fall line
    for cone in &cones {
        for k in 0..3u64 {
            let s = ops::mix(&[cone.seed, k]);
            let reach = cone.r * (1.05 + 0.35 * ((s >> 10) % 100) as f64 / 100.0);
            let a = (((s >> 20) % 100) as f64 / 100.0 - 0.5) * 1.2;
            let (dx, dz) = (cone.dir[0] * a.cos() - cone.dir[1] * a.sin(), cone.dir[0] * a.sin() + cone.dir[1] * a.cos());
            let (x, z) = ((cone.x + dx * reach).floor() as i32, (cone.z + dz * reach).floor() as i32);
            if !(x0..x0 + 16).contains(&x) || !(z0..z0 + 16).contains(&z) {
                continue;
            }
            let c = world.cached_column(x, z);
            if c.water > DRY || c.to_water < 2.0 {
                continue;
            }
            let Some(g) = ground(x, z) else { continue };
            let (px, pz) = world.map_point(x, z);
            let (rock, _) = boulders::rock(world, &c, px, pz, false);
            if open([x, g + 1, z]) {
                out.push(([x, g + 1, z], rock));
            }
        }
    }
}

/// For the scan: the cones whose middle lies in the square x0..x1 z0..z1 (x, z, height, radius, and their fall's
/// direction x and z).
pub fn cones_in(world: &Arc<World>, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<(f64, f64, f64, f64, f64, f64)> {
    let mut out = Vec::new();
    for j in z0.div_euclid(CELL)..=z1.div_euclid(CELL) {
        for i in x0.div_euclid(CELL)..=x1.div_euclid(CELL) {
            if let Some(c) = cone(world, i, j) {
                if c.x >= f64::from(x0) && c.x < f64::from(x1) && c.z >= f64::from(z0) && c.z < f64::from(z1) {
                    out.push((c.x, c.z, c.h, c.r, c.dir[0], c.dir[1]));
                }
            }
        }
    }
    out
}
