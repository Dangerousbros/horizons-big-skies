//! Which way a river runs where the world has no map of its rivers (vanilla's terrain, Ranges): toward the sea.
//!
//! Vanilla's rivers are level with the sea, so nothing in the world says which way they run. This works it out from
//! the biomes, as the world's generator gives them at sea level (`world.read-climate`, generated or not):
//!
//! - `Far`, 127 by 127 cells 128 blocks wide (8 km each way): how far each cell is from the sea, the way water
//!   would go: along rivers at a block's cost a block, over land at three. Rivers that reach the sea get there
//!   along themselves.
//! - `Near`, the same 16 blocks wide (1 km each way): the same distances, finer, the edge taken from `Far`.
//! - `Local`, 64 by 64 cells 8 blocks wide round the player: which cells are river, the way each one runs (along
//!   the river, toward where the sea is nearer by river) and how fast (slower toward the banks and where the river
//!   runs along the coast rather than toward it). The current pushes the player and goes to the game to draw
//!   (`render.set-water-flow`).
//!
//! With no sea within 8 km a river is still.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Cells a side of `Far` and `Near` (127 * 127 fits one `read-climate`).
const GRID: i32 = 127;
const FAR_STEP: i32 = 128;
const NEAR_STEP: i32 = 16;
/// Cells a side of `Local`, and their width.
pub const LOCAL: i32 = 64;
pub const LOCAL_STEP: i32 = 8;
/// How far the player may go from a map's centre before it is read again.
const FAR_MOVE: i32 = 2048;
const NEAR_MOVE: i32 = 320;
const LOCAL_MOVE: i32 = 64;
/// A lowland river's current, blocks a second, mid-stream.
const SPEED: f32 = 1.5;
/// Tags of the three reads.
pub const TAG_FAR: u32 = 10;
pub const TAG_NEAR: u32 = 11;
pub const TAG_LOCAL: u32 = 12;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Sea,
    River,
    Shore,
    Land,
}

impl Kind {
    fn of(biome: &str) -> Self {
        if biome.contains("ocean") {
            Kind::Sea
        } else if biome.contains("river") {
            Kind::River
        } else if biome.contains("beach") || biome.contains("shore") || biome.contains("swamp") {
            Kind::Shore
        } else {
            Kind::Land
        }
    }
    /// What a block of it costs the water on its way to the sea.
    fn cost(self) -> f32 {
        match self {
            Kind::Sea => 0.0,
            Kind::River => 1.0,
            Kind::Shore => 2.0,
            Kind::Land => 3.0,
        }
    }
}

/// A square of cells round `centre` (blocks), row by row from the north-west.
#[derive(Clone)]
struct Square {
    centre: (i32, i32),
    step: i32,
    side: i32,
}

impl Square {
    fn new(x: f64, z: f64, step: i32, side: i32) -> Self {
        let snap = |v: f64| (v / f64::from(step)).round() as i32 * step;
        Square { centre: (snap(x), snap(z)), step, side }
    }
    fn half(&self) -> i32 {
        self.side / 2
    }
    /// The block column of cell (i, j).
    fn column(&self, i: i32, j: i32) -> (i32, i32) {
        (self.centre.0 + (i - self.half()) * self.step, self.centre.1 + (j - self.half()) * self.step)
    }
    fn columns(&self) -> Vec<(i32, i32)> {
        (0..self.side).flat_map(|j| (0..self.side).map(move |i| self.column(i, j))).collect()
    }
    /// Cell coordinates (fractional) of block column (x, z).
    fn cell(&self, x: f32, z: f32) -> (f32, f32) {
        (
            (x - self.centre.0 as f32) / self.step as f32 + self.half() as f32,
            (z - self.centre.1 as f32) / self.step as f32 + self.half() as f32,
        )
    }
    fn far_from(&self, x: f64, z: f64, reach: i32) -> bool {
        (x - f64::from(self.centre.0)).abs() > f64::from(reach) || (z - f64::from(self.centre.1)).abs() > f64::from(reach)
    }
}

/// Distances to the sea over a square, blocks (`f32::INFINITY`: none found).
struct Field {
    square: Square,
    dist: Vec<f32>,
}

impl Field {
    /// The distance at block column (x, z), between cells; none outside the square or where no sea was found.
    fn at(&self, x: f32, z: f32) -> Option<f32> {
        let (u, v) = self.square.cell(x, z);
        let s = self.square.side;
        if u < 0.0 || v < 0.0 || u > (s - 1) as f32 || v > (s - 1) as f32 {
            return None;
        }
        let (i, j) = ((u as i32).min(s - 2), (v as i32).min(s - 2));
        let (fu, fv) = (u - i as f32, v - j as f32);
        let d = |i: i32, j: i32| self.dist[(j * s + i) as usize];
        let a = d(i, j) * (1.0 - fu) + d(i + 1, j) * fu;
        let b = d(i, j + 1) * (1.0 - fu) + d(i + 1, j + 1) * fu;
        let v = a * (1.0 - fv) + b * fv;
        v.is_finite().then_some(v)
    }
}

/// A `Field` being worked out: Dijkstra's search from the sea, a few thousand cells a tick (a mod's tick has a
/// budget, and a whole map at once went over it).
struct Solver {
    square: Square,
    kinds: Vec<Kind>,
    dist: Vec<f32>,
    heap: BinaryHeap<(Reverse<u64>, usize)>,
}

/// Cells the search settles a tick, at most.
const STEPS_PER_TICK: usize = 6000;

fn key(d: f32) -> Reverse<u64> {
    Reverse((d * 16.0) as u64)
}

impl Solver {
    /// Starts from the sea cells, and from `edge` (distances already known past the square's edge cells).
    fn new(square: Square, kinds: Vec<Kind>, edge: impl Fn(i32, i32) -> Option<f32>) -> Self {
        let s = square.side;
        let mut dist = vec![f32::INFINITY; (s * s) as usize];
        let mut heap = BinaryHeap::new();
        for j in 0..s {
            for i in 0..s {
                let k = (j * s + i) as usize;
                let start = if kinds[k] == Kind::Sea {
                    Some(0.0)
                } else if i == 0 || j == 0 || i == s - 1 || j == s - 1 {
                    edge(i, j)
                } else {
                    None
                };
                if let Some(d) = start {
                    dist[k] = d;
                    heap.push((key(d), k));
                }
            }
        }
        Solver { square, kinds, dist, heap }
    }

    /// Settles up to `steps` cells; the field once all are.
    fn step(&mut self, steps: usize) -> Option<Field> {
        let s = self.square.side;
        let step = self.square.step as f32;
        for _ in 0..steps {
            let Some((Reverse(q), k)) = self.heap.pop() else {
                let dist = std::mem::take(&mut self.dist);
                return Some(Field { square: self.square.clone(), dist });
            };
            let d = self.dist[k];
            if (d * 16.0) as u64 != q {
                continue;
            }
            let (i, j) = (k as i32 % s, k as i32 / s);
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (ni, nj) = (i + di, j + dj);
                if ni < 0 || nj < 0 || ni >= s || nj >= s {
                    continue;
                }
                let nk = (nj * s + ni) as usize;
                let len = if di != 0 && dj != 0 { step * std::f32::consts::SQRT_2 } else { step };
                let nd = d + len * 0.5 * (self.kinds[k].cost() + self.kinds[nk].cost());
                if nd < self.dist[nk] {
                    self.dist[nk] = nd;
                    self.heap.push((key(nd), nk));
                }
            }
        }
        None
    }
}

/// The current round the player: each `Local` cell's (x, z), blocks a second (none off the rivers).
pub struct Current {
    pub origin: (i32, i32),
    pub flow: Vec<[f32; 2]>,
}

impl Current {
    /// The current at block column (x, z), between cell centres; none outside the map.
    pub fn at(&self, x: f64, z: f64) -> Option<[f32; 2]> {
        let u = (x as f32 - self.origin.0 as f32) / LOCAL_STEP as f32 - 0.5;
        let v = (z as f32 - self.origin.1 as f32) / LOCAL_STEP as f32 - 0.5;
        if u < 0.0 || v < 0.0 || u > (LOCAL - 1) as f32 || v > (LOCAL - 1) as f32 {
            return None;
        }
        let (i, j) = ((u as i32).min(LOCAL - 2), (v as i32).min(LOCAL - 2));
        let (fu, fv) = (u - i as f32, v - j as f32);
        let c = |i: i32, j: i32| self.flow[(j * LOCAL + i) as usize];
        let mut out = [0.0; 2];
        for k in 0..2 {
            let a = c(i, j)[k] * (1.0 - fu) + c(i + 1, j)[k] * fu;
            let b = c(i, j + 1)[k] * (1.0 - fu) + c(i + 1, j + 1)[k] * fu;
            out[k] = a * (1.0 - fv) + b * fv;
        }
        Some(out)
    }
}

/// The reads in flight and the maps made from them.
#[derive(Default)]
pub struct Seaward {
    far: Option<Field>,
    near: Option<Field>,
    /// The square each read in flight covers.
    asked: [Option<Square>; 3],
    local: Option<(Square, Vec<Kind>)>,
    /// The far or near map being worked out, and its tag.
    solving: Option<(u32, Solver)>,
    pub current: Option<Current>,
    /// The current changed: send it to the game.
    pub changed: bool,
    /// No sea within 8 km of the last far read.
    pub inland: bool,
}

impl Seaward {
    pub fn forget(&mut self) {
        *self = Seaward::default();
    }

    /// Asks for the maps the player's place needs (one read at a time, far first).
    pub fn ask(&mut self, x: f64, z: f64, read: &mut dyn FnMut(u32, &[(i32, i32)])) {
        if self.asked.iter().any(Option::is_some) || self.solving.is_some() {
            return;
        }
        let stale = |field: &Option<Field>, reach| field.as_ref().is_none_or(|f| f.square.far_from(x, z, reach));
        let (tag, square) = if stale(&self.far, FAR_MOVE) {
            (TAG_FAR, Square::new(x, z, FAR_STEP, GRID))
        } else if stale(&self.near, NEAR_MOVE) {
            (TAG_NEAR, Square::new(x, z, NEAR_STEP, GRID))
        } else if self.local.as_ref().is_none_or(|(s, _)| s.far_from(x, z, LOCAL_MOVE)) {
            // centred on cell corners: `LOCAL` even
            (TAG_LOCAL, Square::new(x, z, LOCAL_STEP, LOCAL))
        } else {
            return;
        };
        read(tag, &square.columns());
        self.asked[(tag - TAG_FAR) as usize] = Some(square);
    }

    /// Works on the map being worked out, a tick's share.
    pub fn work(&mut self) {
        let Some((tag, solver)) = self.solving.as_mut() else {
            return;
        };
        let Some(field) = solver.step(STEPS_PER_TICK) else {
            return;
        };
        let tag = *tag;
        self.solving = None;
        if tag == TAG_FAR {
            self.inland = field.dist.iter().all(|d| !d.is_finite());
            self.far = Some(field);
            self.near = None;
        } else {
            self.near = Some(field);
            self.flow();
        }
    }

    /// Takes one read's answer: each column's biome, an index into `names` (the biomes it met).
    pub fn answer(&mut self, tag: u32, names: &[String], columns: &[Option<u16>]) {
        let Some(square) = (TAG_FAR..=TAG_LOCAL)
            .contains(&tag)
            .then(|| self.asked[(tag - TAG_FAR) as usize].take())
            .flatten()
        else {
            return;
        };
        if columns.len() != (square.side * square.side) as usize || columns.iter().all(Option::is_none) {
            // no generator here (a remote server): try again later from scratch
            return;
        }
        // each biome's kind once, then each column's by its index
        let by_name: Vec<Kind> = names.iter().map(|n| Kind::of(n)).collect();
        let kinds: Vec<Kind> =
            columns.iter().map(|c| c.and_then(|i| by_name.get(i as usize).copied()).unwrap_or(Kind::Land)).collect();
        match tag {
            TAG_FAR => self.solving = Some((tag, Solver::new(square, kinds, |_, _| None))),
            TAG_NEAR => {
                let far = self.far.as_ref();
                let edge = |i, j| {
                    let (x, z) = square.column(i, j);
                    far?.at(x as f32, z as f32)
                };
                let solver = Solver::new(square.clone(), kinds, edge);
                self.solving = Some((tag, solver));
            }
            _ => {
                self.local = Some((square, kinds));
                self.flow();
            }
        }
    }

    /// The current over `Local`, from its rivers and `Near`'s distances.
    fn flow(&mut self) {
        let (Some((square, kinds)), Some(near)) = (&self.local, &self.near) else {
            return;
        };
        let n = LOCAL as usize;
        let river: Vec<bool> = kinds.iter().map(|k| *k == Kind::River).collect();
        // river, blurred over 2 cells each way: about 1 mid-stream, falling toward the banks
        let mask: Vec<f32> = river.iter().map(|r| if *r { 1.0 } else { 0.0 }).collect();
        let blur = box_blur(&box_blur(&mask, n, 1), n, 1);
        let at = |i: i32, j: i32| blur[(j.clamp(0, LOCAL - 1) * LOCAL + i.clamp(0, LOCAL - 1)) as usize];
        // the slope of the blurred river, and its outer products (the structure tensor): across the river
        let mut tensor = vec![[0.0f32; 3]; n * n];
        for j in 0..LOCAL {
            for i in 0..LOCAL {
                let gx = at(i + 1, j) - at(i - 1, j);
                let gz = at(i, j + 1) - at(i, j - 1);
                tensor[(j * LOCAL + i) as usize] = [gx * gx, gx * gz, gz * gz];
            }
        }
        let wide: [Vec<f32>; 3] =
            std::array::from_fn(|c| box_blur(&tensor.iter().map(|t| t[c]).collect::<Vec<_>>(), n, 3));
        let mut flow = vec![[0.0f32; 2]; n * n];
        for j in 0..LOCAL {
            for i in 0..LOCAL {
                let k = (j * LOCAL + i) as usize;
                if !river[k] {
                    continue;
                }
                let (x, z) = square.column(i, j);
                let (cx, cz) = (x as f32 + LOCAL_STEP as f32 / 2.0, z as f32 + LOCAL_STEP as f32 / 2.0);
                // toward the sea: down the distance
                let reach = 24.0;
                let (Some(e), Some(w), Some(s), Some(nn)) = (
                    near.at(cx + reach, cz),
                    near.at(cx - reach, cz),
                    near.at(cx, cz + reach),
                    near.at(cx, cz - reach),
                ) else {
                    continue;
                };
                let down = [(w - e) / (2.0 * reach), (nn - s) / (2.0 * reach)];
                let steep = down[0].hypot(down[1]);
                if steep < 0.05 {
                    continue;
                }
                // along the river: across its banks' slope, turned a quarter
                let (a, b, d) = (wide[0][k], wide[1][k], wide[2][k]);
                let mut along = if a + d > 1e-4 {
                    let across = 0.5 * (2.0 * b).atan2(a - d);
                    [-across.sin(), across.cos()]
                } else {
                    // mid-stream of a river wider than the window: the way to the sea
                    [down[0] / steep, down[1] / steep]
                };
                let toward = along[0] * down[0] + along[1] * down[1];
                if toward < 0.0 {
                    along = [-along[0], -along[1]];
                }
                // a river running along the coast barely runs; one heading for the sea runs at full speed
                let aligned = smoothstep(0.1, 0.5, toward.abs() / steep.max(1e-3));
                let bank = smoothstep(0.3, 0.8, blur[k]);
                let speed = SPEED * aligned * (0.35 + 0.65 * bank);
                flow[k] = [along[0] * speed, along[1] * speed];
            }
        }
        let origin = square.column(0, 0);
        self.current = Some(Current { origin, flow });
        self.changed = true;
    }

    /// The distance to the sea by water from block column (x, z), blocks, when known.
    pub fn sea_distance(&self, x: f64, z: f64) -> Option<f32> {
        self.near.as_ref()?.at(x as f32, z as f32)
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A box blur `r` cells each way over an `n` by `n` grid (edges clamped).
fn box_blur(v: &[f32], n: usize, r: i32) -> Vec<f32> {
    let n_i = n as i32;
    let pass = |v: &[f32], dx: i32, dz: i32| -> Vec<f32> {
        let mut out = vec![0.0; n * n];
        for j in 0..n_i {
            for i in 0..n_i {
                let mut sum = 0.0;
                for t in -r..=r {
                    let (a, b) = ((i + t * dx).clamp(0, n_i - 1), (j + t * dz).clamp(0, n_i - 1));
                    sum += v[(b * n_i + a) as usize];
                }
                out[(j * n_i + i) as usize] = sum / (2 * r + 1) as f32;
            }
        }
        out
    };
    pass(&pass(v, 1, 0), 0, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight river running east from x = 0 to the sea at x >= 600, z within 12 of 0.
    fn biome(x: i32, z: i32) -> Option<&'static str> {
        Some(if x >= 600 {
            "minecraft:ocean"
        } else if z.abs() <= 12 && x > -4000 {
            "minecraft:river"
        } else {
            "minecraft:plains"
        })
    }

    fn feed(s: &mut Seaward, x: f64, z: f64) {
        let names: Vec<String> = ["minecraft:ocean", "minecraft:river", "minecraft:plains"].map(String::from).into();
        for _ in 0..4 {
            let mut asked = None;
            s.ask(x, z, &mut |tag, cols| asked = Some((tag, cols.to_vec())));
            let Some((tag, cols)) = asked else { break };
            let columns: Vec<_> = cols
                .iter()
                .map(|&(x, z)| biome(x, z).and_then(|b| names.iter().position(|n| n == b)).map(|i| i as u16))
                .collect();
            s.answer(tag, &names, &columns);
            let mut ticks = 0;
            while s.solving.is_some() {
                s.work();
                ticks += 1;
            }
            assert!(ticks < 40, "a map takes {ticks} ticks");
        }
    }

    #[test]
    fn a_river_runs_toward_the_sea_along_itself() {
        let mut s = Seaward::default();
        feed(&mut s, 100.0, 0.0);
        let c = s.current.as_ref().expect("a current");
        let [fx, fz] = c.at(100.0, 2.0).expect("on the map");
        assert!(fx > 1.0 && fz.abs() < 0.3, "east, toward the sea: {fx} {fz}");
        assert_eq!(c.at(100.0, 60.0), Some([0.0, 0.0]));
        assert!(s.sea_distance(100.0, 0.0).unwrap() < s.sea_distance(-300.0, 0.0).unwrap());
    }

    #[test]
    fn a_river_far_from_any_sea_is_still() {
        let mut s = Seaward::default();
        // 20 km inland: no sea on the far map
        feed(&mut s, -20000.0, 0.0);
        assert!(s.inland);
        let c = s.current.as_ref().expect("a map, all of it still");
        assert!(c.flow.iter().all(|v| *v == [0.0, 0.0]));
    }
}
