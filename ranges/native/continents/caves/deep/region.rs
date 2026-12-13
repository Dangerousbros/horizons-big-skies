//! The deep regions (docs/caves.md 9): cave biomes hundreds of blocks across under the hand-over band. Inside one,
//! vanilla's own caves take its character: their walls widened, their floors, walls and vaults restyled, growths and
//! lights set in them; its edge blends out over BLEND blocks; and a colossal cavern (`cavern.rs`) at its heart.
//!
//! - **Lush, crystal and mushroom regions** lie on a jittered grid of REGION-block cells, one in most cells, each
//!   choosing its kind by the ground over it (crystal under high and volcanic country, mushroom and lush under wet).
//! - **Copper regions** lie round every trial chamber (their starts worked out from the seed as vanilla places them):
//!   the caves within COPPER_REACH of one turned to old works, with copper plating and veins in tuff, pipes along their
//!   vaults running toward the chamber, hanging lanterns, and gear wheels set in their walls. The chamber's own blocks
//!   (and STRUCTURE_MARGIN round every structure piece) are never touched.
//!
//! Nothing is restyled where vanilla's deep dark lies, nor where vanilla's lush caves lie under a region of another
//! kind. Only solid ground is restyled (never ore, never a structure's block), and walls are widened only where no
//! fluid lies within two blocks, so no aquifer drains into the caves.

use super::super::super::{World, ops};
use super::super::{Chunk, Cell};
use super::cavern::{self, Cavern};
use super::{FLOOR, SEA_CLEAR, TOP, TRIAL_CHAMBERS, Type, Under, copper, fbm3, hash3, noise3, spread_starts, state, unit, vanilla_under};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A deep region's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    Lush,
    Crystal,
    Mushroom,
    Copper,
}

impl Style {
    pub fn ty(self) -> Type {
        match self {
            Style::Lush => Type::Lush,
            Style::Crystal => Type::Crystal,
            Style::Mushroom => Type::Mushroom,
            Style::Copper => Type::Copper,
        }
    }
}

/// The cells the lush, crystal and mushroom regions are chosen on (blocks).
pub const REGION: f64 = 512.0;
/// The share of cells holding a region (before the sea and the deep dark turn some down).
pub const REGION_SHARE: f64 = 0.85;
/// A region's radius (blocks): the least and the most.
pub const RADIUS: (f64, f64) = (170.0, 230.0);
/// How far a region's edge blends out (blocks).
pub const BLEND: f64 = 48.0;
/// How far round a trial chamber's start its copper region reaches (blocks).
pub const COPPER_REACH: f64 = 150.0;
/// How far every structure piece's box is kept clear of the restyling (blocks).
pub const STRUCTURE_MARGIN: i32 = 3;
/// The most copper blocks (plating, pipes, bulbs, chains, lanterns, gears) the restyling sets in a chunk: about a third
/// of the copper vanilla's ores give a chunk (126.9 ores, measured).
pub const COPPER_PER_CHUNK: u32 = 48;
/// How far the edge's warp may push a region out (a share of its radius).
const WARP: f64 = 0.18;

pub struct Region {
    pub style: Style,
    pub c: [f64; 2],
    pub r: f64,
    seed: u64,
    pub heart: Option<Arc<Cavern>>,
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Region {
    /// The farthest the region reaches from its middle.
    pub fn reach(&self) -> f64 {
        self.r * (1.0 + WARP) + 1.0
    }

    /// How strongly column x z takes the region's character: 1 inside, 0 outside, blending over BLEND at its warped
    /// edge.
    pub fn weight(&self, x: f64, z: f64) -> f64 {
        let d = (x - self.c[0]).hypot(z - self.c[1]);
        if d >= self.reach() {
            return 0.0;
        }
        let warp = WARP * self.r * fbm3(self.seed ^ 0xB0D, x, 0.0, z, 110.0);
        smooth((self.r + warp - d) / BLEND)
    }
}

// ---- where the regions lie --------------------------------------------------------------------------------------------

type Cache = HashMap<(u64, i64, i64), Option<Arc<Region>>>;
thread_local! {
    static REGIONS: RefCell<Cache> = RefCell::new(HashMap::new());
}
static SHARED: Mutex<Option<Cache>> = Mutex::new(None);

/// The region of cell (i, j), chosen once (kept a thread, and shared).
pub fn region(world: &Arc<World>, i: i64, j: i64) -> Option<Arc<Region>> {
    let key = (world.seed(), i, j);
    if let Some(r) = REGIONS.with_borrow(|m| m.get(&key).cloned()) {
        return r;
    }
    let shared = SHARED.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(&key).cloned()));
    let r = match shared {
        Some(r) => r,
        None if super::super::super::reading_only() => return None,
        None => {
            let missed = super::super::super::misses();
            let r = choose(world, i, j).map(Arc::new);
            if super::super::super::misses() != missed {
                return r;
            }
            if let Ok(mut m) = SHARED.lock() {
                let m = m.get_or_insert_with(HashMap::new);
                if m.len() > 20_000 {
                    m.clear();
                }
                m.insert(key, r.clone());
            }
            r
        }
    };
    REGIONS.with_borrow_mut(|m| {
        if m.len() > 4_000 {
            m.clear();
        }
        m.insert(key, r.clone());
    });
    r
}

/// Whether vanilla's deep dark lies under a column within the deep tier.
/// The region's biome band reaches up to here (the deep tier's line) and down to the bottom of the world, but for
/// where the deep dark may lie.
pub const BAND_HI: i32 = TOP + 2;
pub const BAND_LO: i32 = -64;
/// Blocks kept between the deep dark and a region's cells, above it and beside it (its sculk spreads a few blocks).
pub const DARK_MARGIN: i32 = 6;
/// A column is a region's only where it may own at least this tall a band.
const MIN_BAND: i32 = 14;

/// The highest y at which the engine may find the deep dark under a column. The deep dark's entry (depth 1.1, erosion
/// up to -0.375, all else any) beats the nearest of vanilla's surface entries (depth 1, all else matched) where
/// e² + (depth - 1.1)² < (depth - 1)², e being how far the erosion is over -0.375: at depth over 1.05 + 5e². The depth
/// is (ground - y) / 128 (the map's offset). This errs wide of it by 0.04 of depth and 0.03 of erosion.
pub fn dark_top(c: &super::super::super::Column) -> i32 {
    let e = (f64::from(c.erosion) + 0.375 - 0.03).max(0.0);
    let depth = 1.05 - 0.04 + 5.0 * e * e;
    (f64::from(c.ground) - 128.0 * depth).floor() as i32
}

/// The lowest y a region may own under column x z: clear of the deep dark under it and under the columns round it.
/// Below, the cells stay vanilla's, so the deep dark and its ancient cities are as vanilla makes them.
pub fn owned_floor(world: &Arc<World>, x: i32, z: i32) -> i32 {
    let m = 2 * DARK_MARGIN;
    [(0, 0), (m, 0), (-m, 0), (0, m), (0, -m)]
        .iter()
        .map(|(dx, dz)| dark_top(&world.cached_column(x + dx, z + dz)))
        .max()
        .map_or(BAND_LO, |t| (t + DARK_MARGIN + 1).max(BAND_LO))
}

fn choose(world: &Arc<World>, i: i64, j: i64) -> Option<Region> {
    let seed = world.seed();
    if unit(seed, i, j, 0x5E61) > REGION_SHARE {
        return None;
    }
    // up to four places in the cell, the first over dry ground clear of the deep dark
    let (ox, oz) = (i as f64 * REGION, j as f64 * REGION);
    let (at, c) = (0..4u64).find_map(|t| {
        let at = [ox + REGION * (0.15 + 0.7 * unit(seed, i, j, 0x5E62 + 2 * t)), oz + REGION * (0.15 + 0.7 * unit(seed, i, j, 0x5E63 + 2 * t))];
        let c = world.cached_column(at[0] as i32, at[1] as i32);
        (c.to_sea >= 120.0 && c.ground >= 40.0 && owned_floor(world, at[0] as i32, at[1] as i32) <= FLOOR).then_some((at, c))
    })?;
    let mut rng = ops::Rng::new(ops::mix(&[seed, i as u64, j as u64, 0x5E64]));
    let g = f64::from(c.ground);
    let wet = f64::from(c.humidity);
    let lush = (-40..=-12).step_by(7).any(|y| vanilla_under(&c, f64::from(y)) == Some(Under::Lush));
    let volcanic = super::super::super::geothermal::sites_near(world, at[0] as i32, at[1] as i32)
        .iter()
        .any(|s| (s.x - at[0]).hypot(s.z - at[1]) < 500.0)
        || matches!(c.peak, 2);
    let weights = [
        (Style::Lush, 0.33 * if lush { 4.0 } else if wet > 0.3 { 1.8 } else if wet > -0.1 { 1.0 } else { 0.35 }),
        (Style::Crystal, 0.33 * if volcanic { 3.0 } else if g > 110.0 { 1.5 } else { 0.8 }),
        (Style::Mushroom, 0.33 * if wet > 0.1 { 1.5 } else if wet > -0.3 { 1.0 } else { 0.4 }),
    ];
    let total: f64 = weights.iter().map(|w| w.1).sum();
    let mut pick = rng.f64() * total;
    let style = weights.iter().find(|w| {
        pick -= w.1;
        pick <= 0.0
    })?.0;
    let r = rng.uniform(RADIUS.0, RADIUS.1);
    let rseed = ops::mix(&[seed, i as u64, j as u64, 0x5E65]);
    // the heart: at the middle, or near it
    let mut heart = None;
    for k in 0..7 {
        let p = if k == 0 {
            at
        } else {
            let (t, d) = (rng.uniform(0.0, std::f64::consts::TAU), rng.uniform(30.0, 100.0));
            [at[0] + d * t.cos(), at[1] + d * t.sin()]
        };
        if let Some(cav) = cavern::plan(world, style, &mut rng, p)
            && heart_clear(world, &cav)
        {
            heart = Some(Arc::new(cav));
            break;
        }
    }
    Some(Region { style, c: at, r, seed: rseed, heart })
}

/// The copper region round the trial chamber starting at block x z (None under the sea, or where the deep dark keeps
/// trial chambers out).
/// Whether the engine may find the deep dark where a trial chamber's start piece sits (y -40 to -20):
/// the only overworld biome that refuses one. Vanilla's surface biomes (depth 1) give way to the deep
/// dark (depth 1.1) at about depth 1.05, so this errs a little wide of it, leaving a start alone rather
/// than styling the caves round a chamber the engine never builds.
fn chamber_refused(c: &super::super::super::Column) -> bool {
    f64::from(c.erosion) <= -0.375 + 0.03 && (-44..=-16).step_by(4).any(|y| (f64::from(c.ground) - f64::from(y)) / 128.0 >= 1.0)
}

fn copper_region(world: &Arc<World>, s: [f64; 2]) -> Option<Region> {
    let c = world.cached_column(s[0] as i32, s[1] as i32);
    if c.to_sea < SEA_CLEAR {
        return None;
    }
    // the start piece sits at the chunk's corner, the centre column eight blocks in
    for [dx, dz] in [[-8, -8], [0, 0], [8, 8]] {
        if chamber_refused(&world.cached_column(s[0] as i32 + dx, s[1] as i32 + dz)) {
            return None;
        }
    }
    Some(Region { style: Style::Copper, c: s, r: COPPER_REACH, seed: ops::mix(&[world.seed(), s[0] as u64, s[1] as u64, 0xC0]), heart: None })
}

/// The regions (of every kind) whose reach meets the box x0 z0 .. x1 z1.
pub fn regions_in(world: &Arc<World>, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<Arc<Region>> {
    let far = RADIUS.1 * (1.0 + WARP) + 2.0;
    let (fx0, fz0, fx1, fz1) = (f64::from(x0), f64::from(z0), f64::from(x1), f64::from(z1));
    let meets = |r: &Region| {
        let (dx, dz) = ((r.c[0] - fx0.max(r.c[0].min(fx1))).abs(), (r.c[1] - fz0.max(r.c[1].min(fz1))).abs());
        dx.hypot(dz) < r.reach()
    };
    let mut out = Vec::new();
    for j in ((fz0 - far) / REGION).floor() as i64..=((fz1 + far) / REGION).floor() as i64 {
        for i in ((fx0 - far) / REGION).floor() as i64..=((fx1 + far) / REGION).floor() as i64 {
            if let Some(r) = region(world, i, j)
                && meets(&r)
            {
                out.push(r);
            }
        }
    }
    let seed = world.seed() as i64;
    let reach = COPPER_REACH * (1.0 + WARP) + 2.0;
    for s in spread_starts(seed, TRIAL_CHAMBERS, [fx0, fz0, fx1, fz1], reach) {
        if let Some(r) = copper_region(world, s)
            && meets(&r)
        {
            out.push(Arc::new(r));
        }
    }
    out
}

/// The region column x z lies most in, and how strongly (copper winning a tie).
pub fn strongest(regions: &[Arc<Region>], x: f64, z: f64) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64)> = None;
    for (k, r) in regions.iter().enumerate() {
        let w = r.weight(x, z);
        if w <= 0.0 {
            continue;
        }
        let better = match best {
            None => true,
            Some((b, bw)) => w > bw || (w == bw && r.style == Style::Copper && regions[b].style != Style::Copper),
        };
        if better {
            best = Some((k, w));
        }
    }
    best
}

/// The lowest y a region owns under column x z, if it may own the column at all: from clear of the deep dark up to
/// the tier's line. The region's cells are its biome (caves::biome), so vanilla's lush and dripstone caves never lie
/// in them.
pub fn suits(world: &Arc<World>, x: i32, z: i32) -> Option<i32> {
    let lo = owned_floor(world, x, z);
    (lo <= BAND_HI - MIN_BAND).then_some(lo)
}

/// Whether a heart lies wholly in cells a region may own: its floor clear of the deep dark everywhere under it.
fn heart_clear(world: &Arc<World>, cav: &Cavern) -> bool {
    let (a, b) = cav.bounds();
    (a[2]..=b[2]).step_by(12).chain([b[2]]).all(|z| (a[0]..=b[0]).step_by(12).chain([b[0]]).all(|x| owned_floor(world, x, z) <= a[1]))
}

/// The region's biome band under column x z: its kind and the y it owns from and to. (The regions about a chunk are
/// kept between calls: the biome source asks column by column.)
pub fn biome_band(world: &Arc<World>, x: i32, z: i32) -> Option<(Style, i32, i32)> {
    thread_local! {
        static NEAR: RefCell<(u64, i32, i32, Vec<Arc<Region>>)> = const { RefCell::new((u64::MAX, 0, 0, Vec::new())) };
    }
    let key = (world.seed(), x >> 4, z >> 4);
    let style = NEAR.with_borrow_mut(|near| {
        if (near.0, near.1, near.2) != key {
            let (x0, z0) = (key.1 * 16, key.2 * 16);
            *near = (key.0, key.1, key.2, regions_in(world, x0, z0, x0 + 15, z0 + 15));
        }
        strongest(&near.3, f64::from(x) + 0.5, f64::from(z) + 0.5).map(|(k, _)| near.3[k].style)
    })?;
    let lo = suits(world, x, z)?;
    Some((style, lo, BAND_HI))
}

/// The region kind and its strength under column x z, where it restyles the caves (the frames, Wilds).
pub fn at(world: &Arc<World>, x: i32, z: i32) -> Option<(Style, f64)> {
    let rs = regions_in(world, x, z, x, z);
    strongest(&rs, f64::from(x) + 0.5, f64::from(z) + 0.5).map(|(k, w)| (rs[k].style, w)).filter(|_| suits(world, x, z).is_some())
}

// ---- the restyling ---------------------------------------------------------------------------------------------------

/// The volume of the chunk the restyling reads and writes: x z 0..16, y LO..=HI.
const LO: i32 = FLOOR - 2;
const HI: i32 = TOP;
const NY: usize = (HI - LO + 1) as usize;

fn idx(x: i32, y: i32, z: i32) -> usize {
    ((y - LO) as usize * 16 + z as usize) * 16 + x as usize
}

/// The ways out of a block: (dx, dy, dz).
const SIX: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

struct Vol {
    cell: Vec<Cell>,
    /// Kept clear: within STRUCTURE_MARGIN of a structure piece.
    guard: Vec<bool>,
}

impl Vol {
    /// The cell at local x z and height y; outside the volume it is Other (unknown).
    fn at(&self, x: i32, y: i32, z: i32) -> Cell {
        if !(0..16).contains(&x) || !(0..16).contains(&z) || !(LO..=HI).contains(&y) {
            return Cell::Other;
        }
        self.cell[idx(x, y, z)]
    }

    fn air(&self, x: i32, y: i32, z: i32) -> bool {
        self.at(x, y, z) == Cell::Air
    }

    fn free(&self, x: i32, y: i32, z: i32) -> bool {
        self.air(x, y, z) && !self.guard[idx(x, y, z)]
    }

    /// The air over a block, counting up from it (0 if it is not air).
    fn headroom(&self, x: i32, y: i32, z: i32) -> i32 {
        let mut h = 0;
        while self.air(x, y + h, z) {
            h += 1;
        }
        h
    }
}

/// What the restyling writes, kept so the volume knows it and the copper is counted.
struct Pen<'a, 'b> {
    chunk: &'a mut Chunk<'b>,
    vol: Vol,
    copper: u32,
}

impl Pen<'_, '_> {
    /// Sets a block into local x y z (air or solid as `cell` says it becomes).
    fn put(&mut self, x: i32, y: i32, z: i32, block: &'static str, cell: Cell) -> bool {
        if !(0..16).contains(&x) || !(0..16).contains(&z) || !(LO + 1..=HI).contains(&y) || self.vol.guard[idx(x, y, z)] {
            return false;
        }
        if block.contains("copper") || block.contains("lightning_rod") {
            if self.copper >= COPPER_PER_CHUNK {
                return false;
            }
            self.copper += 1;
        }
        (self.chunk.set)([self.chunk.x0 + x, y, self.chunk.z0 + z], block);
        self.vol.cell[idx(x, y, z)] = cell;
        true
    }

    /// Sets a thing into air only.
    fn grow(&mut self, x: i32, y: i32, z: i32, block: &'static str) -> bool {
        self.vol.free(x, y, z) && self.put(x, y, z, block, Cell::Other)
    }

    /// Sets a block over solid ground only.
    fn paint(&mut self, x: i32, y: i32, z: i32, block: &'static str) -> bool {
        self.vol.at(x, y, z) == Cell::Solid && self.put(x, y, z, block, Cell::Other)
    }
}

/// The deep regions' restyling of vanilla's caves in a chunk (before the hearts and the sites are filled).
pub fn restyle(world: &Arc<World>, chunk: &mut Chunk) {
    let (x0, z0) = (chunk.x0, chunk.z0);
    let regions = regions_in(world, x0, z0, x0 + 15, z0 + 15);
    if regions.is_empty() {
        return;
    }
    // each column's region and strength
    let mut cols: Vec<Option<(usize, f64, i32)>> = vec![None; 256];
    let mut any = false;
    for z in 0..16 {
        for x in 0..16 {
            let (wx, wz) = (x0 + x, z0 + z);
            let Some((k, w)) = strongest(&regions, f64::from(wx) + 0.5, f64::from(wz) + 0.5) else { continue };
            let Some(lo) = suits(world, wx, wz) else { continue };
            cols[(z * 16 + x) as usize] = Some((k, w, lo));
            any = true;
        }
    }
    if !any {
        return;
    }
    // the chunk's volume, and what is kept clear of it
    let mut cell = vec![Cell::Other; 256 * NY];
    for y in LO.max(chunk.min_y + 1)..=HI.min(chunk.max_y) {
        for z in 0..16 {
            for x in 0..16 {
                cell[idx(x, y, z)] = (chunk.look)([x0 + x, y, z0 + z]);
            }
        }
    }
    let mut guard = vec![false; 256 * NY];
    let m = STRUCTURE_MARGIN;
    for (a, b) in chunk.boxes {
        let (xa, xb) = ((a[0] - m - x0).max(0), (b[0] + m - x0).min(15));
        let (za, zb) = ((a[2] - m - z0).max(0), (b[2] + m - z0).min(15));
        let (ya, yb) = ((a[1] - m).max(LO), (b[1] + m).min(HI));
        for y in ya..=yb {
            for z in za..=zb {
                for x in xa..=xb {
                    guard[idx(x, y, z)] = true;
                }
            }
        }
    }
    let seed = world.seed();
    let mut pen = Pen { chunk, vol: Vol { cell, guard }, copper: 0 };
    // the strength at a block: its column's, tapering out under the band
    let strength = |x: i32, y: i32, z: i32| -> Option<(usize, f64)> {
        let (k, w, lo) = cols[(z * 16 + x) as usize]?;
        if y < lo {
            return None;
        }
        let taper = smooth(f64::from(TOP - y) / 8.0) * smooth(f64::from(y - LO.max(lo)) / 3.0);
        Some((k, w * taper))
    };
    widen(&mut pen, seed, x0, z0, &strength);
    // the surfaces: (local x y z, the way to the air)
    let mut surfaces = Vec::new();
    for y in LO + 1..=HI - 1 {
        for z in 0..16 {
            for x in 0..16 {
                if pen.vol.at(x, y, z) != Cell::Solid || pen.vol.guard[idx(x, y, z)] {
                    continue;
                }
                // up first (a floor), then down (a vault), then the sides (a wall)
                let way = [[0, 1, 0], [0, -1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]]
                    .into_iter()
                    .find(|d| pen.vol.air(x + d[0], y + d[1], z + d[2]));
                if let Some(d) = way {
                    surfaces.push(([x, y, z], d));
                }
            }
        }
    }
    for &([x, y, z], d) in &surfaces {
        let Some((k, w)) = strength(x, y, z) else { continue };
        let (wx, wz) = (x0 + x, z0 + z);
        if hash3(seed, wx, y, wz, 0x9A) >= w * 1.2 {
            continue;
        }
        let r = &regions[k];
        dress(&mut pen, r, seed, [x, y, z], [wx, wz], d, w);
    }
}

/// By a chunk's sides the widening keeps this far from a fluid in the chunk, and keeps out at and under SIDE_LAVA.
const SIDE_DRY: u8 = 6;
const SIDE_LAVA: i32 = -50;

/// Widens the caves: solid ground within a block to three (more at the middle) of the caves' air becomes air, where no
/// fluid lies within two blocks and nothing is kept clear.
fn widen(pen: &mut Pen, seed: u64, x0: i32, z0: i32, strength: &dyn Fn(i32, i32, i32) -> Option<(usize, f64)>) {
    let n = 256 * NY;
    // steps from the air (up to 3), and from a fluid (up to 2), within the chunk
    let mut to_air = vec![u8::MAX; n];
    let mut to_wet = vec![u8::MAX; n];
    let mut qa = std::collections::VecDeque::new();
    let mut qw = std::collections::VecDeque::new();
    for y in LO..=HI {
        for z in 0..16 {
            for x in 0..16 {
                let i = idx(x, y, z);
                match pen.vol.cell[i] {
                    Cell::Air => {
                        to_air[i] = 0;
                        qa.push_back((x, y, z));
                    }
                    Cell::Water | Cell::Lava => {
                        to_wet[i] = 0;
                        qw.push_back((x, y, z));
                    }
                    _ => {}
                }
            }
        }
    }
    for (q, dist, cap) in [(&mut qa, &mut to_air, 3u8), (&mut qw, &mut to_wet, SIDE_DRY)] {
        while let Some((x, y, z)) = q.pop_front() {
            let d = dist[idx(x, y, z)];
            if d >= cap {
                continue;
            }
            for s in SIX {
                let (a, b, c) = (x + s[0], y + s[1], z + s[2]);
                if !(0..16).contains(&a) || !(0..16).contains(&c) || !(LO..=HI).contains(&b) {
                    continue;
                }
                let j = idx(a, b, c);
                if dist[j] > d + 1 {
                    dist[j] = d + 1;
                    q.push_back((a, b, c));
                }
            }
        }
    }
    for y in FLOOR + 1..=TOP - 2 {
        for z in 0..16 {
            for x in 0..16 {
                let i = idx(x, y, z);
                let d = to_air[i];
                if pen.vol.cell[i] != Cell::Solid || d == 0 || d > 3 || to_wet[i] <= 2 || pen.vol.guard[i] {
                    continue;
                }
                // by the chunk's sides the next chunk's fluids are out of sight: further from this chunk's (an aquifer's
                // pocket runs on across the side), and never in the lava's depths
                let side = x < 2 || x > 13 || z < 2 || z > 13;
                if side && (to_wet[i] <= SIDE_DRY || y <= SIDE_LAVA) {
                    continue;
                }
                let Some((_, w)) = strength(x, y, z) else { continue };
                let (fx, fy, fz) = (f64::from(x0 + x), f64::from(y), f64::from(z0 + z));
                // lumpy: a 3-D noise sets how far each wall goes back
                let k = w * (0.6 + 2.6 * (0.5 + 0.5 * noise3(seed ^ 0xCA4E, fx, fy * 1.4, fz, 13.0)));
                if f64::from(d) <= k {
                    pen.put(x, y, z, "minecraft:cave_air", Cell::Air);
                }
            }
        }
    }
}

/// One surface block of a region's caves restyled, and what grows on it: `d` the way to its air.
#[allow(clippy::too_many_arguments)]
fn dress(pen: &mut Pen, r: &Region, seed: u64, [x, y, z]: [i32; 3], [wx, wz]: [i32; 2], d: [i32; 3], w: f64) {
    let (fx, fy, fz) = (f64::from(wx), f64::from(y), f64::from(wz));
    let h = hash3(seed, wx, y, wz, 0x9B);
    let n = noise3(r.seed ^ 0x51, fx, fy, fz, 9.0);
    let floor = d == [0, 1, 0];
    let vault = d == [0, -1, 0];
    match r.style {
        Style::Lush => {
            if floor {
                let wet = pen.vol.at(x + 1, y + 1, z) == Cell::Water || pen.vol.at(x - 1, y + 1, z) == Cell::Water;
                pen.paint(x, y, z, if wet || n < -0.55 { "minecraft:clay" } else { "minecraft:moss_block" });
                pen.paint(x, y - 1, z, "minecraft:rooted_dirt");
                if pen.vol.free(x, y + 1, z) && !wet {
                    let p = if h < 0.32 {
                        Some("minecraft:moss_carpet")
                    } else if h < 0.35 {
                        Some("minecraft:azalea")
                    } else if h < 0.37 {
                        Some("minecraft:flowering_azalea")
                    } else if h < 0.43 {
                        Some("minecraft:short_grass")
                    } else if h < 0.47 {
                        Some("minecraft:fern")
                    } else {
                        None
                    };
                    if let Some(p) = p {
                        pen.grow(x, y + 1, z, p);
                    }
                    // a giant tree in the tunnel, now and then
                    if h > 1.0 - 0.006 * w {
                        tunnel_tree(pen, seed, [x, y, z], [wx, wz]);
                    }
                }
            } else if vault {
                let sky = noise3(r.seed ^ 0x5C, fx, 0.0, fz, 11.0);
                // a high vault (more than 7 blocks of air under it) takes the sky's lights
                let mut below = 0;
                while pen.vol.air(x, y - 1 - below, z) {
                    below += 1;
                }
                let open = below > 7;
                let b = if open && sky > 0.55 {
                    "minecraft:glowstone"
                } else if open && sky > 0.47 {
                    "minecraft:shroomlight"
                } else if n > 0.3 {
                    "minecraft:rooted_dirt"
                } else {
                    "minecraft:moss_block"
                };
                pen.paint(x, y, z, b);
                if b == "minecraft:rooted_dirt" && h < 0.5 {
                    pen.grow(x, y - 1, z, "minecraft:hanging_roots[waterlogged=false]");
                } else if b == "minecraft:moss_block" && h < 0.09 {
                    let len = 1 + (hash3(seed, wx, y, wz, 0x9C) * 7.0) as i32;
                    for k in 1..=len {
                        if !pen.vol.free(x, y - k, z) {
                            break;
                        }
                        let berries = hash3(seed, wx, y - k, wz, 0x9D) < 0.45;
                        let tip = k == len || !pen.vol.free(x, y - k - 1, z);
                        let b = if tip { format!("minecraft:cave_vines[age=25,berries={berries}]") } else { format!("minecraft:cave_vines_plant[berries={berries}]") };
                        pen.grow(x, y - k, z, state(b));
                        if tip {
                            break;
                        }
                    }
                } else if h > 0.995 {
                    pen.grow(x, y - 1, z, "minecraft:spore_blossom");
                }
            } else {
                pen.paint(x, y, z, if n > 0.45 { "minecraft:rooted_dirt" } else { "minecraft:moss_block" });
                if h < 0.05 {
                    let face = facing_from(d);
                    pen.grow(x + d[0], y, z + d[2], state(format!("minecraft:glow_lichen[{face}=true,waterlogged=false]")));
                }
            }
        }
        Style::Crystal => {
            let b = if n > 0.42 {
                "minecraft:amethyst_block"
            } else if n < -0.3 {
                "minecraft:smooth_basalt"
            } else {
                "minecraft:calcite"
            };
            pen.paint(x, y, z, b);
            let rate = if floor { 0.010 } else if vault { 0.014 } else { 0.007 };
            if h < rate * w {
                shard(pen, seed, [x, y, z], [wx, wz], d);
            } else if b == "minecraft:amethyst_block" && h > 0.88 {
                let way = dir_name(d);
                let bud = if h > 0.95 { "amethyst_cluster" } else { "large_amethyst_bud" };
                pen.grow(x + d[0], y + d[1], z + d[2], state(format!("minecraft:{bud}[facing={way},waterlogged=false]")));
            }
        }
        Style::Mushroom => {
            if floor {
                let b = if n > 0.1 { "minecraft:mycelium[snowy=false]" } else if n > -0.5 { "minecraft:podzol[snowy=false]" } else { "minecraft:mud" };
                pen.paint(x, y, z, b);
                pen.paint(x, y - 1, z, "minecraft:dirt");
                if b != "minecraft:mud" && pen.vol.free(x, y + 1, z) {
                    if h < 0.09 {
                        pen.grow(x, y + 1, z, "minecraft:brown_mushroom");
                    } else if h < 0.13 {
                        pen.grow(x, y + 1, z, "minecraft:red_mushroom");
                    } else if h > 1.0 - 0.012 * w {
                        tunnel_mushroom(pen, seed, [x, y, z], [wx, wz]);
                    }
                }
            } else if vault {
                let b = if h < 0.012 {
                    "minecraft:shroomlight"
                } else if n > 0.0 {
                    "minecraft:brown_mushroom_block"
                } else if n < -0.5 {
                    "minecraft:mushroom_stem"
                } else {
                    "minecraft:mycelium[snowy=false]"
                };
                pen.paint(x, y, z, b);
                if h > 0.975 {
                    pen.grow(x, y - 1, z, "minecraft:spore_blossom");
                }
            } else {
                let b = if n > 0.25 {
                    "minecraft:brown_mushroom_block"
                } else if n > -0.15 {
                    "minecraft:mushroom_stem"
                } else if n > -0.5 {
                    "minecraft:mycelium[snowy=false]"
                } else {
                    return;
                };
                pen.paint(x, y, z, b);
            }
        }
        Style::Copper => {
            // nearer the chamber, the brighter the copper
            let near = 1.0 - ((fx - r.c[0]).hypot(fz - r.c[1]) / r.r).min(1.0);
            let stage = if near > 0.6 { 1 } else if near > 0.3 { 2 } else { 3 };
            let vein = noise3(r.seed ^ 0xC1, fx, fy, fz, 10.0).abs() < 0.05;
            let tuff = noise3(r.seed ^ 0xC2, fx, fy, fz, 14.0) > -0.25;
            // the plating takes at most half the chunk's copper, so the pipes and their bulbs keep the rest
            if vein && !floor && pen.copper < COPPER_PER_CHUNK / 2 {
                pen.paint(x, y, z, copper("cut_copper", stage, true));
            } else if tuff {
                pen.paint(x, y, z, if floor && n > 0.35 { "minecraft:polished_tuff" } else { "minecraft:tuff" });
            }
            if vault {
                pipes(pen, r, [x, y, z], [wx, wz], stage);
                if h < 0.012 * w {
                    lantern(pen, [x, y, z], stage, (hash3(seed, wx, y, wz, 0xC3) * 3.0) as i32);
                }
            } else if !floor && h < 0.0016 * w && y > FLOOR + 6 && y < TOP - 6 {
                gear(pen, seed, [x, y, z], [wx, wz], d, stage);
            }
        }
    }
}

fn dir_name(d: [i32; 3]) -> &'static str {
    match d {
        [0, 1, 0] => "up",
        [0, -1, 0] => "down",
        [1, 0, 0] => "east",
        [-1, 0, 0] => "west",
        [0, 0, 1] => "south",
        _ => "north",
    }
}

/// The face of a thing set beside a wall that faces it (glow lichen's side: the way back to the wall).
fn facing_from(d: [i32; 3]) -> &'static str {
    dir_name([-d[0], -d[1], -d[2]])
}

/// A giant tree in a lush tunnel: a trunk of jungle logs from the floor to the vault, a crown of leaves under the vault,
/// mangrove roots at its foot.
fn tunnel_tree(pen: &mut Pen, seed: u64, [x, y, z]: [i32; 3], [wx, wz]: [i32; 2]) {
    if !(3..13).contains(&x) || !(3..13).contains(&z) {
        return;
    }
    let room = pen.vol.headroom(x, y + 1, z);
    if room < 7 {
        return;
    }
    let thick = room >= 11 && (0..2).all(|a| (0..2).all(|b| pen.vol.free(x + a, y + 1, z + b)));
    let top = y + room;
    for k in 1..room {
        for (a, b) in if thick { vec![(0, 0), (1, 0), (0, 1), (1, 1)] } else { vec![(0, 0)] } {
            pen.grow(x + a, y + k, z + b, "minecraft:jungle_log[axis=y]");
        }
    }
    for (a, b) in [(-1, 0), (1, 0), (0, -1), (0, 1), (2, 0), (2, 1), (0, 2), (1, 2), (-1, 1), (1, -1)] {
        if !thick && (a == 2 || b == 2 || a + b == 0 && a != 0) {
            continue;
        }
        if hash3(seed, wx + a, y, wz + b, 0x7E) < 0.7 {
            pen.grow(x + a, y + 1, z + b, "minecraft:mangrove_roots[waterlogged=false]");
        }
    }
    // the crown: under the vault, spreading
    let r = if thick { 4 } else { 3 };
    for dy in 1..=3 {
        for dz in -r..=r {
            for dx in -r..=r {
                let rr = f64::from(dx * dx + dz * dz).sqrt();
                if rr > f64::from(r) - f64::from(dy - 1) * 0.8 || hash3(seed, wx + dx, top - dy, wz + dz, 0x7F) < 0.15 {
                    continue;
                }
                pen.grow(x + dx, top - dy, z + dz, "minecraft:jungle_leaves[distance=7,persistent=true,waterlogged=false]");
            }
        }
    }
}

/// A giant mushroom in a mushroom tunnel.
fn tunnel_mushroom(pen: &mut Pen, seed: u64, [x, y, z]: [i32; 3], [wx, wz]: [i32; 2]) {
    if !(4..12).contains(&x) || !(4..12).contains(&z) {
        return;
    }
    let room = pen.vol.headroom(x, y + 1, z);
    if room < 7 {
        return;
    }
    let tall = (room - 2).min(5 + (hash3(seed, wx, y, wz, 0x61) * 8.0) as i32);
    let red = hash3(seed, wx, y, wz, 0x62) < 0.45;
    let r = if red { 2 } else { 3 + i32::from(tall > 8) };
    for k in 1..=tall {
        pen.grow(x, y + k, z, "minecraft:mushroom_stem");
    }
    let cap = y + tall + 1;
    if red {
        for dy in -2..=0 {
            for dz in -r..=r {
                for dx in -r..=r {
                    let edge = dx.abs() == r || dz.abs() == r;
                    if (dy == 0 && (dx.abs() == r && dz.abs() == r)) || (dy < 0 && !edge) || (dx.abs() == r && dz.abs() == r) {
                        continue;
                    }
                    pen.grow(x + dx, cap + dy, z + dz, "minecraft:red_mushroom_block");
                }
            }
        }
    } else {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs() == r && dz.abs() == r {
                    continue;
                }
                pen.grow(x + dx, cap, z + dz, "minecraft:brown_mushroom_block");
                let under = hash3(seed, wx + dx, cap, wz + dz, 0x63);
                if (dx, dz) != (0, 0) && under < 0.18 {
                    pen.grow(x + dx, cap - 1, z + dz, "minecraft:shroomlight");
                } else if (dx, dz) != (0, 0) && under > 0.94 {
                    pen.grow(x + dx, cap - 1, z + dz, "minecraft:spore_blossom");
                }
            }
        }
    }
}

/// A glass shard growing out of a crystal cave's surface, lit from a froglight or sea lantern sunk in the rock behind
/// its foot.
fn shard(pen: &mut Pen, seed: u64, [x, y, z]: [i32; 3], [wx, wz]: [i32; 2], d: [i32; 3]) {
    let (bx, by, bz) = (x - d[0], y - d[1], z - d[2]);
    if pen.vol.at(bx, by, bz) != Cell::Solid {
        return;
    }
    let h = |s: u64| hash3(seed, wx, y, wz, s);
    let pick = h(0xA1);
    let (glass, light) = if pick < 0.32 {
        ("minecraft:purple_stained_glass", "minecraft:pearlescent_froglight[axis=y]")
    } else if pick < 0.6 {
        ("minecraft:light_blue_stained_glass", "minecraft:sea_lantern")
    } else if pick < 0.82 {
        ("minecraft:magenta_stained_glass", "minecraft:pearlescent_froglight[axis=y]")
    } else if pick < 0.92 {
        ("minecraft:glass", "minecraft:sea_lantern")
    } else {
        ("minecraft:tinted_glass", "minecraft:calcite")
    };
    let len = 4.0 + 10.0 * h(0xA2).powf(1.5);
    // the lean: the surface's way, tipped up to 0.6 sideways
    let side = [h(0xA3) - 0.5, h(0xA4) - 0.5, h(0xA5) - 0.5].map(|v| v * 1.2);
    let mut dir = [f64::from(d[0]) + side[0], f64::from(d[1]) + side[1], f64::from(d[2]) + side[2]];
    let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    dir = dir.map(|v| v / l);
    pen.put(bx, by, bz, light, Cell::Other);
    pen.put(x, y, z, glass, Cell::Other);
    let mut t = 0.5;
    while t <= len {
        let p = [f64::from(x) + 0.5 + dir[0] * t, f64::from(y) + 0.5 + dir[1] * t, f64::from(z) + 0.5 + dir[2] * t];
        let (px, py, pz) = (p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32);
        if (px, py, pz) != (x, y, z) {
            let c = pen.vol.at(px, py, pz);
            if c != Cell::Air && c != Cell::Other {
                break;
            }
            pen.grow(px, py, pz, glass);
        }
        // thick at the foot
        if t < len * 0.4 {
            for s in SIX {
                if s[0] * d[0] + s[1] * d[1] + s[2] * d[2] != 0 {
                    continue;
                }
                pen.grow(px + s[0], py + s[1], pz + s[2], glass);
            }
        }
        t += 0.5;
    }
}

/// Copper pipes along a copper cave's vault, running toward the trial chamber: lightning rods laid end to end, a grate
/// at every sixth block and a lit bulb at every ninth.
fn pipes(pen: &mut Pen, r: &Region, [x, y, z]: [i32; 3], [wx, wz]: [i32; 2], stage: usize) {
    if !pen.vol.free(x, y - 1, z) {
        return;
    }
    if noise3(r.seed ^ 0xC4, f64::from(wx), 0.0, f64::from(wz), 26.0) < -0.25 {
        return;
    }
    let along_x = (r.c[0] - f64::from(wx)).abs() > (r.c[1] - f64::from(wz)).abs();
    let (across, along) = if along_x { (wz, wx) } else { (wx, wz) };
    let off = (r.seed % 7) as i32;
    if (across + off).rem_euclid(7) != 0 {
        return;
    }
    let block = if along.rem_euclid(9) == 4 {
        state(format!("{}[lit=true,powered=false]", copper("copper_bulb", stage.min(2), true)))
    } else if along.rem_euclid(6) == 0 {
        state(format!("{}[waterlogged=false]", copper("copper_grate", stage, true)))
    } else {
        state(format!("minecraft:waxed_{}lightning_rod[facing={},powered=false,waterlogged=false]", super::STAGES[stage], if along_x { "east" } else { "south" }))
    };
    pen.grow(x, y - 1, z, block);
}

/// A copper lantern hung on a chain from a copper cave's vault.
fn lantern(pen: &mut Pen, [x, y, z]: [i32; 3], stage: usize, chain: i32) {
    let mut k = 1;
    while k <= chain {
        if !pen.vol.free(x, y - k, z) || !pen.vol.free(x, y - k - 1, z) {
            return;
        }
        pen.grow(x, y - k, z, state(format!("{}[axis=y,waterlogged=false]", copper("copper_chain", stage, true))));
        k += 1;
    }
    if pen.vol.free(x, y - k, z) && pen.vol.free(x, y - k - 1, z) {
        pen.grow(x, y - k, z, state(format!("{}[hanging=true,waterlogged=false]", copper("copper_lantern", stage, true))));
    }
}

/// A gear wheel set in a copper cave's wall, laid on the rock's face: a rim with teeth, four spokes and a lit hub.
fn gear(pen: &mut Pen, seed: u64, [x, y, z]: [i32; 3], [wx, wz]: [i32; 2], d: [i32; 3], stage: usize) {
    if d[1] != 0 {
        return;
    }
    let rad = 3 + i32::from(hash3(seed, wx, y, wz, 0xC5) < 0.5);
    // the wheel's plane: up and the wall's own sideways
    let side = if d[0] != 0 { [0, 0, 1] } else { [1, 0, 0] };
    let (lo, hi) = (rad + 2, 15 - rad - 2);
    if d[0] != 0 && !(lo..=hi).contains(&z) || d[2] != 0 && !(lo..=hi).contains(&x) || !(2..14).contains(&x) || !(2..14).contains(&z) {
        return;
    }
    let teeth = (std::f64::consts::TAU * f64::from(rad) / 2.2).round();
    for v in -rad - 1..=rad + 1 {
        for u in -rad - 1..=rad + 1 {
            let rho = f64::from(u * u + v * v).sqrt();
            let ang = f64::from(v).atan2(f64::from(u));
            let tooth = (ang * teeth / std::f64::consts::TAU).rem_euclid(1.0) < 0.5;
            let block = if rho < 0.8 {
                state(format!("{}[lit=true,powered=false]", copper("copper_bulb", 1, true)))
            } else if rho <= f64::from(rad) + 0.4 && rho > f64::from(rad) - 0.8 {
                copper("cut_copper", stage, true)
            } else if rho <= f64::from(rad) + 1.4 && rho > f64::from(rad) + 0.4 && tooth {
                copper("cut_copper", stage, true)
            } else if rho <= f64::from(rad) - 0.8 && (u == 0 || v == 0) {
                copper("chiseled_copper", stage, true)
            } else {
                continue;
            };
            // laid on the rock's face: from the air side back to the first solid block
            let (bx, by, bz) = (x + side[0] * u + d[0] * 2, y + v, z + side[2] * u + d[2] * 2);
            for k in 0..6 {
                let (px, py, pz) = (bx - d[0] * k, by, bz - d[2] * k);
                match pen.vol.at(px, py, pz) {
                    Cell::Air => continue,
                    Cell::Solid => {
                        pen.put(px, py, pz, block, Cell::Other);
                        break;
                    }
                    _ => break,
                }
            }
        }
    }
}
