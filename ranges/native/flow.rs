// The rivers' running water in a Continents world, for the game's own fluid mesher (horizon-client-render). The glue
// gives it the map's current round the player (`set`); the mesher then draws a still water source's top where a river
// runs as vanilla draws flowing water: the flowing sprite, turned to head downstream (`neighbour`, on what the
// mesher's `flow_at` reads of the section). It doesn't depend on a shader. A section learns where it is from `section`
// (a HEAD on `Mesher::mesh_reusing`), on the mesher's own thread. From Horizon Rivers' native build (rivers/native).
use horizon_core::position::BlockPos;
use horizon_world::fluid::{FluidKind, FluidState};
use std::cell::Cell;
use std::sync::RwLock;

/// Slower than this (blocks a second), the water is drawn still, as before.
pub const MIN_SPEED: f32 = 0.2;

/// The current over a `size` x `size` grid of cells `step` blocks wide from (`x`, `z`): an (x, z) pair of blocks a
/// second a cell, row by row (z, then x).
#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    pub x: i32,
    pub z: i32,
    pub step: i32,
    pub size: i32,
    pub flow: Vec<f32>,
    /// The deep caves' rivers' current over the same grid (empty where none runs), for water under DEEP_Y.
    pub deep: Vec<f32>,
}

/// Water at or under this height takes the deep rivers' current (continents::caves::deep: every block of the deep
/// tier is under y -9), and none of a river's on the map over it.
pub const DEEP_Y: i32 = -9;

impl Map {
    /// The current at world point (`x`, `z`), between the centres of the four cells round it; none outside.
    pub fn at(&self, x: f64, z: f64) -> Option<[f32; 2]> {
        self.sample(&self.flow, x, z)
    }

    /// The deep rivers' current at world point (`x`, `z`), as `at`.
    pub fn deep_at(&self, x: f64, z: f64) -> Option<[f32; 2]> {
        if self.deep.is_empty() {
            return None;
        }
        self.sample(&self.deep, x, z)
    }

    fn sample(&self, flow: &[f32], x: f64, z: f64) -> Option<[f32; 2]> {
        let step = f64::from(self.step.max(1));
        let u = (x - f64::from(self.x)) / step - 0.5;
        let v = (z - f64::from(self.z)) / step - 0.5;
        let n = self.size;
        if !(u >= -0.5 && v >= -0.5 && u < f64::from(n) - 0.5 && v < f64::from(n) - 0.5) {
            return None;
        }
        let (i0, j0) = (u.floor() as i32, v.floor() as i32);
        let (fu, fv) = ((u - f64::from(i0)) as f32, (v - f64::from(j0)) as f32);
        let cell = |i: i32, j: i32| {
            let (i, j) = (i.clamp(0, n - 1), j.clamp(0, n - 1));
            let k = ((j * n + i) * 2) as usize;
            [flow.get(k).copied().unwrap_or(0.0), flow.get(k + 1).copied().unwrap_or(0.0)]
        };
        let (a, b, c, d) = (cell(i0, j0), cell(i0 + 1, j0), cell(i0, j0 + 1), cell(i0 + 1, j0 + 1));
        let mix = |k: usize| {
            let top = a[k] + (b[k] - a[k]) * fu;
            let bottom = c[k] + (d[k] - c[k]) * fu;
            top + (bottom - top) * fv
        };
        Some([mix(0), mix(1)])
    }

    /// Whether any cell within `pad` blocks of the box from (`x0`, `z0`) to (`x1`, `z1`) runs.
    pub fn runs_near(&self, x0: i32, z0: i32, x1: i32, z1: i32, pad: i32) -> bool {
        let step = self.step.max(1);
        let lo = |v: i32, o: i32| ((v - pad - o).div_euclid(step)).clamp(0, self.size - 1);
        let hi = |v: i32, o: i32| ((v + pad - o).div_euclid(step)).clamp(0, self.size - 1);
        if x1 + pad < self.x || z1 + pad < self.z || x0 - pad >= self.x + step * self.size || z0 - pad >= self.z + step * self.size {
            return false;
        }
        for j in lo(z0, self.z)..=hi(z1, self.z) {
            for i in lo(x0, self.x)..=hi(x1, self.x) {
                let k = ((j * self.size + i) * 2) as usize;
                for flow in [&self.flow, &self.deep] {
                    let (fx, fz) = (flow.get(k).copied().unwrap_or(0.0), flow.get(k + 1).copied().unwrap_or(0.0));
                    if fx.hypot(fz) >= MIN_SPEED {
                        return true;
                    }
                }
            }
        }
        false
    }
}

static MAP: RwLock<Option<Map>> = RwLock::new(None);

thread_local! {
    /// The world block the section being meshed on this thread starts at.
    static ORIGIN: Cell<[i32; 3]> = const { Cell::new([0; 3]) };
    /// The top `flow_at` is asking about on this thread, and which of its neighbours comes next.
    static TRACK: Cell<(BlockPos, usize)> = const { Cell::new((BlockPos { x: 0, y: i32::MIN, z: 0 }, 4)) };
}

/// The current the mesher has now.
pub fn get() -> Option<Map> {
    MAP.read().ok().and_then(|m| m.clone())
}

/// The current round the player, or none (all water still again). The glue remeshes what changed.
pub fn set(map: Option<Map>) {
    if let Ok(mut m) = MAP.write() {
        *m = map;
    }
}

/// The HEAD on `Mesher::mesh_reusing`: where the section about to be meshed is.
pub fn section(region: &[[Option<&crate::chunk::Chunk>; 3]; 3], sy: i32) {
    if let Some(c) = region[1][1] {
        ORIGIN.with(|o| o.set([c.x * 16, c.min_y() + sy * 16, c.z * 16]));
    }
}

/// What a water source's neighbour looks like to the fluid mesher's `flow_at` (vanilla's `FlowingFluid.getFlow`),
/// which turns a top's flowing sprite down the slope of its four neighbours' levels: x is the west neighbour's level
/// less the east one's, z the north one's less the south one's. Where a river runs, the neighbours downstream of a
/// still source look a little lower (flowing water, one to six steps of eight down), so vanilla's own code turns the
/// sprite downstream. Only the mesher sees them; the water's shape and its physics are vanilla's.
///
/// `flow_at` asks its neighbours north, east, south, west, each in the same layer (and under one that holds no
/// fluid, and more round a falling one, which is no source): the call order tells the centre. `p` is in the section;
/// `centre` reads the section's fluid there.
pub fn neighbour(p: BlockPos, n: FluidState, centre: impl Fn(BlockPos) -> FluidState) -> FluidState {
    const DIRS: [[i32; 2]; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];
    let at = |c: BlockPos, k: usize| BlockPos::new(c.x + DIRS[k][0], c.y, c.z + DIRS[k][1]);
    let (c, idx) = TRACK.with(Cell::get);
    let k = if idx < 4 && p == at(c, idx) {
        idx
    } else if idx > 0 && p == BlockPos::new(at(c, idx - 1).x, c.y - 1, at(c, idx - 1).z) {
        return n;
    } else {
        // the first neighbour, north, of the next top
        TRACK.with(|t| t.set((BlockPos::new(p.x, p.y, p.z + 1), 1)));
        return lower(BlockPos::new(p.x, p.y, p.z + 1), 0, n, &centre);
    };
    TRACK.with(|t| t.set((c, k + 1)));
    lower(c, k, n, &centre)
}

/// Neighbour `n` in direction `k` (north, east, south, west) of `c`, lowered as the river at `c` heads that way.
fn lower(c: BlockPos, k: usize, n: FluidState, centre: &impl Fn(BlockPos) -> FluidState) -> FluidState {
    const DIRS: [[f32; 2]; 4] = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]];
    if n.kind() != FluidKind::Water || !n.is_source() {
        return n;
    }
    let me = centre(c);
    if me.kind() != FluidKind::Water || !me.is_source() {
        return n;
    }
    let Ok(m) = MAP.read() else { return n };
    let Some(map) = m.as_ref() else { return n };
    let [ox, oy, oz] = ORIGIN.with(Cell::get);
    let (wx, wz) = (f64::from(ox + c.x) + 0.5, f64::from(oz + c.z) + 0.5);
    // under the deep tier's top only the deep rivers run (no surface river's current reaches down to them)
    let here = if oy + c.y <= DEEP_Y { map.deep_at(wx, wz) } else { map.at(wx, wz) };
    let Some([fx, fz]) = here else { return n };
    let speed = fx.hypot(fz);
    if speed < MIN_SPEED {
        return n;
    }
    let toward = (DIRS[k][0] * fx + DIRS[k][1] * fz) / speed;
    let steps = (toward * 6.0).round();
    if steps < 1.0 {
        return n;
    }
    FluidState::new(FluidKind::FlowingWater, 8 - steps.min(7.0) as u8, false)
}
