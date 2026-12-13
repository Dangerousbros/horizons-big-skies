//! The great ice caverns (docs/caves-upper.md 3.3b): under the high cold country, now and then a frozen cavern a few
//! hundred blocks long, winding along a mountain's side under the ice. It swells and narrows along its length:
//! - a great chamber in its middle, 50 to 70 tall and 60 to 75 wide, with a forest of ice pillars;
//! - halls 25 to 40 tall either side of it, and one or two narrows where the ice nearly closes (curtains of frozen
//!   falls from both walls, a passage 6 wide between);
//! - chasms across its floor (one in the great chamber) with blue-ice bridges lit from beneath, and under each a lower gallery, wider
//!   than the chasm, seen through it;
//! - side grottos, domed, off its walls.
//!
//! Its walls and roof are sheathed in ice, packed ice and blue ice in level bands and broad masses, the rock showing
//! here and there (pointed dripstone hangs where it does). Icicles hang from the roof, frozen falls pour down the
//! walls, ledges run along them, and the floor is snow. It glows without shaders: whole patches of its walls and roof
//! are clear ice with sea lanterns behind (blue ice round them: blue ice stops light, clear ice lets it through), the
//! pillars have lanterns in their cores, and daylight falls through crevasses from the glacier over it. A passage
//! climbs from its upper end out to the hillside: the way in.
//!
//! Every shape is the map's (spans, as the other caves), so the preview and the chunk fill agree.

use super::super::super::{Column, DRY, World, ops, smooth, surface};
use super::super::{Cell, Kind, Sense, Site};
use super::{AIR, FLOOR_MIN, Mat, Mode, OVERCUT, Span, hash, unit};
use std::collections::HashMap;
use std::sync::Arc;

/// The caverns' cells (blocks), and the share of the cold cells that hold one.
pub const CELL: i32 = 1024;
const SHARE: f64 = 0.7;
/// A step along a cavern (blocks), and the most steps.
const STEP: f64 = 6.0;
const STEPS: usize = 64;
/// The fewest steps a cavern needs (a destination, not a tunnel).
const LEAST: usize = 28;
/// The rock over its roof, at the least (blocks under the lowest ground across it).
const ROOF: f64 = 12.0;
/// How far its floor may fall a step, and rise, as it is walked; and the steepest its floor's ramps are left.
const FALL: f64 = 5.0;
const RISE: f64 = 1.0;
const EASE: f64 = 3.0;

/// A point along a cavern: x, z, floor, height, half-width, how much of the great chamber it is (0..1), and how much
/// of a narrows.
pub type Pt = [f64; 7];

/// A chasm: the points it runs between, its bottom (the lower gallery's floor), and where its bridges cross (along).
#[derive(Clone, Debug)]
pub struct Chasm {
    pub a: usize,
    pub b: usize,
    pub bottom: f64,
    pub height: f64,
    pub bridges: Vec<f64>,
}

/// A cavern: its points, chasms, grottos ([x, z, floor, radius]), crevasses (point indices), daylight shafts, the
/// way in (unit x z from its first point, and length), and its box.
#[derive(Clone, Debug)]
pub struct Cavern {
    pub pts: Vec<Pt>,
    pub chasms: Vec<Chasm>,
    pub grottos: Vec<[f64; 4]>,
    pub crevasses: Vec<usize>,
    /// The daylight shafts: [x, z, radius, the floor they light] (down through the rock and the glacier from a
    /// sinkhole-like funnel, onto the great chamber, through the chasms into the galleries, and into the grottos).
    pub shafts: Vec<[f64; 4]>,
    pub adit: ([f64; 2], f64),
    pub min: [f64; 2],
    pub max: [f64; 2],
}

thread_local! {
    static CAVERNS: std::cell::RefCell<(u64, HashMap<(i32, i32), Option<Arc<Cavern>>>)> =
        std::cell::RefCell::new((0, HashMap::new()));
}

/// The cavern of cell (i, j), if it has one.
pub fn cavern_in(world: &Arc<World>, i: i32, j: i32) -> Option<Arc<Cavern>> {
    let seed = world.seed();
    if let Some(c) = CAVERNS.with_borrow(|(s, m)| if *s == seed { m.get(&(i, j)).cloned() } else { None }) {
        return c;
    }
    let c = make(world, i, j).map(Arc::new);
    CAVERNS.with_borrow_mut(|(s, m)| {
        if *s != seed || m.len() > 4096 {
            *s = seed;
            m.clear();
        }
        m.insert((i, j), c.clone());
    });
    c
}

fn cold(c: &Column) -> bool {
    f64::from(c.ground) > surface::snow_line(f64::from(c.temperature)) - 30.0
}

/// 1 at t = 0, falling smoothly to 0 at t = 1.
fn bump(t: f64) -> f64 {
    if t >= 1.0 { 0.0 } else { (t * std::f64::consts::FRAC_PI_2).cos().powi(2) }
}

/// The lowest ground across a cavern at point k, out to `reach` either side.
fn low_across(world: &Arc<World>, pts: &[Pt], k: usize, reach: f64) -> f64 {
    let (a, b) = if k + 1 < pts.len() { (pts[k], pts[k + 1]) } else { (pts[k - 1], pts[k]) };
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dz).max(1e-9);
    let (nx, nz) = (-dz / l, dx / l);
    let mut low = f64::MAX;
    for s in [-1.0, -0.66, -0.33, 0.0, 0.33, 0.66, 1.0] {
        for t in [-0.5, 0.5] {
            let (x, z) = (pts[k][0] + nx * s * reach + dx / l * t * STEP, pts[k][1] + nz * s * reach + dz / l * t * STEP);
            low = low.min(f64::from(world.cached_column(x as i32, z as i32).ground));
        }
    }
    low
}

/// The top of vanilla's deep dark under column `c` (the rule deep/region.rs `dark_top` keeps, there with its margin):
/// it wins past depth 1.05 + 5e² under the ground, e the erosion over -0.375, depth counted in 128s of blocks.
pub fn dark_top(c: &super::super::super::Column) -> f64 {
    let e = (f64::from(c.erosion) + 0.375 - 0.03).max(0.0);
    (f64::from(c.ground) - 128.0 * (1.05 - 0.04 + 5.0 * e * e)).floor()
}

/// The lowest floor a cavern may have: its biome band (floor - 2) clear of the deep dark by DARK_CLEAR, so no cell of
/// it is the deep dark's (whose cells the cave biomes never take: sculk would grow in the ice).
const DARK_CLEAR: f64 = 9.0;

/// The lowest floor a cavern may have across point k, `reach` either side: over the deep dark under all of it.
fn dark_across(world: &Arc<World>, pts: &[Pt], k: usize, reach: f64) -> f64 {
    let (a, b) = if k + 1 < pts.len() { (pts[k], pts[k + 1]) } else { (pts[k - 1], pts[k]) };
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dz).max(1e-9);
    let (nx, nz) = (-dz / l, dx / l);
    let mut top = f64::MIN;
    for s in [-1.0, -0.66, -0.33, 0.0, 0.33, 0.66, 1.0] {
        for t in [-0.5, 0.5] {
            let (x, z) = (pts[k][0] + nx * s * reach + dx / l * t * STEP, pts[k][1] + nz * s * reach + dz / l * t * STEP);
            top = top.max(dark_top(&world.cached_column(x as i32, z as i32)));
        }
    }
    top + DARK_CLEAR
}

fn make(world: &Arc<World>, i: i32, j: i32) -> Option<Cavern> {
    let s = world.seed();
    let u = |salt: u64| unit(s, i.into(), j.into(), 0xCA0 + salt);
    if u(0) > SHARE {
        return None;
    }
    let mut x = f64::from(i * CELL) + 160.0 + u(1) * f64::from(CELL - 320);
    let mut z = f64::from(j * CELL) + 160.0 + u(2) * f64::from(CELL - 320);
    let c0 = world.cached_column(x as i32, z as i32);
    if !cold(&c0) || c0.ground < 130.0 || c0.peak == 2 || c0.water > DRY || c0.to_sea < 96.0 {
        return None;
    }
    let size = u(3);
    let (h0, w0) = (24.0 + 14.0 * size, 12.0 + 7.0 * u(4));
    // along the mountain's side (across the way the ground falls, so the rock over it keeps its depth), wandering
    let way = if u(13) < 0.5 { 1.0 } else { -1.0 } * std::f64::consts::FRAC_PI_2;
    let mut heading = f64::from(c0.aspect) + way;
    let mut pts: Vec<Pt> = Vec::new();
    let mut floor = f64::MAX;
    for k in 0..STEPS {
        let env = 0.55 + 0.45 * ((k as f64 + 1.0) / 5.0).min(1.0);
        let swell = 1.0 + 0.25 * ops::perlin(s ^ 0xCA71, k as f64 / 6.0, f64::from(i * 7 + j));
        let (mut h, w) = (h0 * env * swell, (w0 * (0.6 + 0.4 * env) * swell).max(6.0));
        // the lowest ground across it, and no volcano over it, nor the sea near
        let (ax, az) = (heading.cos(), heading.sin());
        let mut low = f64::MAX;
        let mut dark = f64::MIN;
        for a in [-1.3, -0.6, 0.0, 0.6, 1.3] {
            let c = world.cached_column((x - az * a * w) as i32, (z + ax * a * w) as i32);
            // (a stream over it is fine: its roof keeps ROOF under the lowest ground, the stream's bed included)
            if c.peak == 2 || c.ground < 90.0 || f64::from(c.to_sea) < 48.0 {
                low = f64::MIN;
                break;
            }
            low = low.min(f64::from(c.ground));
            dark = dark.max(dark_top(&c) + DARK_CLEAR);
        }
        if low == f64::MIN {
            break;
        }
        let mut f = (low - ROOF - h).min(floor + RISE);
        if floor < f64::MAX && f < floor - FALL {
            f = floor - FALL;
            h = low - ROOF - f;
        }
        if h < 10.0 || f < FLOOR_MIN + 6.0 || f < dark {
            break;
        }
        floor = f.floor();
        pts.push([x, z, floor, h, w, 0.0, 0.0]);
        heading += 0.45 * ops::perlin(s ^ 0xCA72, k as f64 / 4.0, f64::from(j * 7 - i));
        // (back toward the level way along the slope, so it keeps under the mountain)
        let c = world.cached_column(x as i32, z as i32);
        let down = f64::from(c.aspect) + way;
        let turn = (down - heading + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        heading += 0.3 * turn;
        x += heading.cos() * STEP;
        z += heading.sin() * STEP;
    }
    if pts.len() < LEAST {
        return None;
    }
    let n = pts.len();
    let nf = n as f64;
    // its far end tapered
    for k in 0..4 {
        let t = (k as f64 + 1.0) / 5.0;
        pts[n - 1 - k][3] *= 0.4 + 0.6 * t;
        pts[n - 1 - k][4] *= 0.5 + 0.5 * t;
    }
    // the great chamber, and the narrows either side of it
    let m = nf * (0.42 + 0.16 * u(14));
    let half = (nf / 6.0).clamp(6.0, 9.0);
    let (hc, wc) = (52.0 + 18.0 * u(15), 31.0 + 6.0 * u(16));
    let mut narrows = Vec::new();
    for (q, at) in [m - half - 5.0 - 4.0 * u(17), m + half + 5.0 + 4.0 * u(18)].into_iter().enumerate() {
        if at > 5.0 && at < nf - 7.0 && (q == 0 || u(19) < 0.7) {
            narrows.push(at);
        }
    }
    let mut lift = vec![f64::MIN; n];
    for k in 0..n {
        let kf = k as f64;
        let room = bump((kf - m).abs() / half);
        let narrow = narrows.iter().map(|&a| bump((kf - a).abs() / 2.5)).fold(0.0, f64::max);
        {
            let p = &mut pts[k];
            p[3] += (hc - p[3]) * room;
            p[4] += (wc - p[4]) * room;
            p[3] += (11.0 - p[3]) * narrow;
            p[4] += (5.5 - p[4]) * narrow;
            p[5] = room;
            p[6] = narrow;
        }
        if room > 0.0 {
            // (its floor sunk so the roof keeps ROOF under the ground across its new width)
            let top = low_across(world, &pts, k, pts[k][4] * 1.2) - ROOF;
            let p = &mut pts[k];
            if p[2] + p[3] > top {
                p[2] = (top - p[3]).floor();
            }
            let mut least = (FLOOR_MIN + 6.0).max(dark_across(world, &pts, k, pts[k][4] * 1.2).ceil());
            // (over the deep dark by a chasm's depth too, where the roof leaves it 45 tall: room for its chasm)
            if top - (least + 12.0 * room) >= 45.0 && pts[k][2] < least + 12.0 * room {
                least += (12.0 * room).ceil();
            }
            lift[k] = least;
            let p = &mut pts[k];
            if p[2] < least {
                p[2] = least;
                p[3] = (top - p[2]).max(10.0);
            }
        }
    }
    // the floor eased into ramps no steeper than EASE a step (sunk, the roof kept where it was)
    for _ in 0..2 {
        for k in 1..n {
            let lim = pts[k - 1][2] + EASE;
            if pts[k][2] > lim {
                let d = pts[k][2] - lim;
                pts[k][2] -= d;
                pts[k][3] += d;
            }
        }
        for k in (0..n - 1).rev() {
            let lim = pts[k + 1][2] + EASE;
            if pts[k][2] > lim {
                let d = pts[k][2] - lim;
                pts[k][2] -= d;
                pts[k][3] += d;
            }
        }
    }
    // (and kept over the deep dark: a floor the easing sank into it raised again, its roof kept)
    let least: Vec<f64> = (0..n).map(|k| dark_across(world, &pts, k, pts[k][4] * 1.2).ceil()).collect();
    for k in 0..n {
        let p = &mut pts[k];
        let least = least[k].max(lift[k]);
        if p[2] < least {
            let d = least - p[2];
            p[2] += d;
            p[3] = (p[3] - d).max(8.0);
        }
    }
    // the chasms, with a gallery under each: one across the great chamber, and one more along the rest if it's long
    let mut chasms = Vec::new();
    let mut add = |a: usize, b: usize, depth: f64, bridges: Vec<f64>, pts: &[Pt]| {
        let (lo, hi) = (a.saturating_sub(5), (b + 5).min(n - 1));
        let floor = pts[lo..=hi].iter().map(|p| p[2]).fold(f64::MAX, f64::min);
        let own = pts[a..=b].iter().map(|p| p[2]).fold(f64::MAX, f64::min);
        // (the chasm itself over the deep dark; its galleries beyond, column by column, in `column`)
        let dark = least[a..=b].iter().copied().fold(f64::MIN, f64::max);
        let bottom = (floor.max(own - 6.0) - depth).max(FLOOR_MIN + 2.0).max(dark).floor();
        // (its galleries under the floor either side keep 5 of rock under it; over the deep dark there may be none)
        let height = (floor - bottom - 5.0).min(10.0);
        let height = if height >= 3.0 { height } else { 0.0 };
        // (8 deep at the least, where the deep dark under it allows no more)
        if own - bottom >= 8.0 && (height >= 5.0 || dark > FLOOR_MIN + 2.0) {
            chasms.push(Chasm { a, b, bottom, height, bridges });
        }
    };
    let (a, b) = ((m - 2.0).round() as usize, (m + 2.0).round() as usize);
    add(a, b, 18.0 + 6.0 * u(20), vec![a as f64 + 1.0, b as f64 - 1.0], &pts);
    if n >= 36 {
        let at = if u(21) < 0.5 { (nf * 0.18) as usize } else { (nf * 0.8) as usize };
        let (a, b) = (at, at + 3);
        if b + 4 < n && narrows.iter().all(|&q| (q - at as f64).abs() > 6.0) {
            add(a, b, 14.0 + 6.0 * u(22), vec![(a + b) as f64 / 2.0], &pts);
        }
    }
    // the grottos: three to five, off its walls, domed
    let mut grottos: Vec<[f64; 4]> = Vec::new();
    let want = 3 + (u(23) * 3.0) as usize;
    for t in 0..24 {
        if grottos.len() >= want {
            break;
        }
        let k = 5 + (unit(s, i.into(), j.into(), 0xCB0 + t) * (nf - 10.0)) as usize;
        let p = pts[k];
        if p[6] > 0.05 || chasms.iter().any(|c| k + 2 >= c.a && k <= c.b + 2) {
            continue;
        }
        let q = pts[k + 1];
        let (dx, dz) = (q[0] - p[0], q[1] - p[1]);
        let l = dx.hypot(dz).max(1e-9);
        let side = if unit(s, i.into(), j.into(), 0xCC0 + t) < 0.5 { 1.0 } else { -1.0 };
        let mut r = 7.0 + 5.0 * unit(s, i.into(), j.into(), 0xCD0 + t);
        let off = p[4] + 0.45 * r;
        let (gx, gz) = (p[0] - dz / l * side * off, p[1] + dx / l * side * off);
        let gf = p[2] + 1.0 + (2.0 * unit(s, i.into(), j.into(), 0xCE0 + t)).floor();
        let mut ground = f64::MAX;
        let mut dark = f64::MIN;
        for (ox, oz) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let c = world.cached_column((gx + ox * (r + 2.5)) as i32, (gz + oz * (r + 2.5)) as i32);
            ground = ground.min(f64::from(c.ground));
            dark = dark.max(dark_top(&c) + DARK_CLEAR);
        }
        if gf < dark {
            continue;
        }
        r = r.min((ground - ROOF - gf) / 1.1);
        if r < 5.0 || grottos.iter().any(|g| (g[0] - gx).hypot(g[1] - gz) < g[3] + r + 14.0) {
            continue;
        }
        grottos.push([gx, gz, gf, r]);
    }
    // the crevasses: two to four, where the roof is thinnest (and the rim is safe, as a shaft's)
    let mut crevasses = Vec::new();
    let mut order: Vec<usize> = (4..n - 4).filter(|&k| pts[k][6] < 0.05 && rim(world, pts[k][0], pts[k][1], 3.0).is_some()).collect();
    let roof = |k: usize| f64::from(world.cached_column(pts[k][0] as i32, pts[k][1] as i32).ground) - pts[k][2] - pts[k][3];
    order.sort_by(|&a, &b| roof(a).total_cmp(&roof(b)));
    for k in order {
        if crevasses.len() >= 2 + (u(12) * 3.0) as usize {
            break;
        }
        if crevasses.iter().all(|&c: &usize| c.abs_diff(k) >= 8) {
            crevasses.push(k);
        }
    }
    // the daylight shafts: three to five over the great chamber, off its middle, one over each chasm between its
    // bridges (the light falls past them into the gallery), and one into each grotto
    let mut shafts: Vec<[f64; 4]> = Vec::new();
    let try_shaft = |x: f64, z: f64, r: f64, floor: f64, roof: f64, shafts: &mut Vec<[f64; 4]>| {
        if shafts.iter().any(|q| (q[0] - x).hypot(q[1] - z) < q[2] + r + 3.0) {
            return;
        }
        if let Some(g) = rim(world, x, z, r)
            && g - roof >= 4.0
        {
            shafts.push([x, z, r, floor]);
        }
    };
    let at = |k: f64| {
        let i = (k.max(0.0) as usize).min(n - 2);
        let t = (k - i as f64).clamp(0.0, 1.0);
        let (a, b) = (pts[i], pts[i + 1]);
        let q: Vec<f64> = (0..5).map(|c| a[c] + t * (b[c] - a[c])).collect();
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dz).max(1e-9);
        (q, -dz / l, dx / l)
    };
    // (the chasms' first, so the light reaches their galleries: between the bridges, or either side of one)
    for ch in &chasms {
        let tries: Vec<f64> = if ch.bridges.len() >= 2 {
            vec![(ch.bridges[0] + ch.bridges[1]) / 2.0, ch.bridges[0] - 0.75, ch.bridges[1] + 0.75]
        } else {
            vec![ch.bridges[0] + 0.75, ch.bridges[0] - 0.75]
        };
        for mid in tries {
            let before = shafts.len();
            let (q, ..) = at(mid);
            try_shaft(q[0], q[1], 3.5, ch.bottom, q[2] + q[3], &mut shafts);
            if shafts.len() > before {
                break;
            }
        }
    }
    for (t, side) in [(-0.75, 0.3), (-0.45, -0.35), (-0.15, 0.4), (0.15, -0.4), (0.45, 0.35), (0.75, -0.3), (0.0, 0.0)] {
        let (q, nx, nz) = at(m + t * half);
        let r = 4.0 + 2.0 * unit(s, i.into(), j.into(), 0xCF0 + ((t + 1.0) * 10.0) as u64);
        let (x, z) = (q[0] + nx * side * q[4], q[1] + nz * side * q[4]);
        try_shaft(x, z, r, q[2], q[2] + q[3], &mut shafts);
    }
    for g in &grottos {
        try_shaft(g[0], g[1], 2.2, g[2], g[2] + g[3] * 1.1, &mut shafts);
    }
    // the way in: back up the valley from its first point, climbing out to the ground
    let (bx, bz) = (pts[0][0] - pts[1][0], pts[0][1] - pts[1][1]);
    let bl = bx.hypot(bz).max(1e-9);
    let rise = (f64::from(c0.ground) - pts[0][2]).max(0.0);
    let adit = ([bx / bl, bz / bl], rise * 1.7 + 12.0);
    let reach = adit.1 + 4.0;
    let mut min = [f64::MAX; 2];
    let mut max = [f64::MIN; 2];
    for p in &pts {
        for a in 0..2 {
            min[a] = min[a].min(p[a] - p[4] * 1.2 - 6.0);
            max[a] = max[a].max(p[a] + p[4] * 1.2 + 6.0);
        }
    }
    for g in &grottos {
        for a in 0..2 {
            min[a] = min[a].min(g[a] - g[3] - 6.0);
            max[a] = max[a].max(g[a] + g[3] + 6.0);
        }
    }
    for a in 0..2 {
        let e = pts[0][a] + adit.0[a] * reach;
        min[a] = min[a].min(e - 6.0);
        max[a] = max[a].max(e + 6.0);
    }
    Some(Cavern { pts, chasms, grottos, crevasses, shafts, adit, min, max })
}

/// Whether a shaft of radius r may open to the sky at x z, as a sinkhole may (karst.rs): no water or volcano at it,
/// water no nearer than 16 blocks, and gentle ground all round its funnel (no cut into a river, lake, coast or
/// crater). The ground at its middle, if so.
fn rim(world: &Arc<World>, x: f64, z: f64, r: f64) -> Option<f64> {
    let c = world.cached_column(x as i32, z as i32);
    if c.water > DRY || c.peak == 2 || c.to_water < 16.0 || f64::from(c.to_sea) < 48.0 {
        return None;
    }
    let g = f64::from(c.ground);
    let ring = r + 4.0;
    for k in 0..12 {
        let a = f64::from(k) * std::f64::consts::TAU / 12.0;
        let n = world.cached_column((x + a.cos() * ring) as i32, (z + a.sin() * ring) as i32);
        if n.water > DRY || n.peak == 2 || n.to_water < 10.0 || (f64::from(n.ground) - g).abs() > 9.0 {
            return None;
        }
    }
    Some(g)
}

pub struct Near {
    pub caverns: Vec<Arc<Cavern>>,
}

/// The caverns that may reach the chunk at x0 z0.
pub fn near(world: &Arc<World>, x0: i32, z0: i32) -> Near {
    let reach = (STEPS as f64 * STEP) as i32 + 300;
    let (i0, i1) = ((x0 - reach).div_euclid(CELL), (x0 + 16 + reach).div_euclid(CELL));
    let (j0, j1) = ((z0 - reach).div_euclid(CELL), (z0 + 16 + reach).div_euclid(CELL));
    let mut caverns = Vec::new();
    for j in j0..=j1 {
        for i in i0..=i1 {
            if let Some(c) = cavern_in(world, i, j)
                && c.max[0] >= f64::from(x0)
                && c.min[0] <= f64::from(x0 + 16)
                && c.max[1] >= f64::from(z0)
                && c.min[1] <= f64::from(z0 + 16)
            {
                caverns.push(c);
            }
        }
    }
    Near { caverns }
}

/// Along a cavern from x z: the nearest point's distance, its interpolated values, which segment (and how far
/// along it, 0..1), and the side (+1 left of the way, −1 right).
fn nearest(c: &Cavern, fx: f64, fz: f64) -> (f64, Pt, usize, f64, f64) {
    let mut best = (f64::MAX, [0.0; 7], 0, 0.0, 1.0);
    for (k, w) in c.pts.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let (vx, vz) = (b[0] - a[0], b[1] - a[1]);
        let u = (((fx - a[0]) * vx + (fz - a[1]) * vz) / (vx * vx + vz * vz).max(1e-9)).clamp(0.0, 1.0);
        let (ex, ez) = (fx - a[0] - u * vx, fz - a[1] - u * vz);
        let d = ex.hypot(ez);
        if d < best.0 {
            let mut q = [0.0; 7];
            for n in 0..7 {
                q[n] = a[n] + u * (b[n] - a[n]);
            }
            best = (d, q, k, u, if vx * ez - vz * ex >= 0.0 { 1.0 } else { -1.0 });
        }
    }
    best
}

/// How far column x z lies outside the nearest cavern's wall (blocks past its half-width; below 0 inside), and the
/// cavern's floor and height there: for the palette's fade into vanilla's caves (blend.rs) and the dripstone.
pub fn beyond(near: &Near, x: i32, z: i32) -> Option<(f64, f64, f64)> {
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    near.caverns
        .iter()
        .filter(|c| fx >= c.min[0] - 16.0 && fx <= c.max[0] + 16.0 && fz >= c.min[1] - 16.0 && fz <= c.max[1] + 16.0)
        .map(|c| {
            let (d, q, ..) = nearest(c, fx, fz);
            let mut out = (d - q[4], q[2], q[3]);
            for g in &c.grottos {
                let dg = (fx - g[0]).hypot(fz - g[1]) - g[3];
                if dg < out.0 {
                    out = (dg, g[2], g[3] * 1.1);
                }
            }
            if let Some(ch) = c.chasms.iter().find(|ch| out.0 < 0.0 && q[2] > ch.bottom && (d / q[4]) < 0.6) {
                let (lo, hi) = (ch.a as f64 - 5.0, ch.b as f64 + 5.0);
                let (_, _, k, u, _) = nearest(c, fx, fz);
                let along = k as f64 + u;
                if along >= lo && along <= hi {
                    out = (out.0, ch.bottom, out.1 + out.2 - ch.bottom);
                }
            }
            out
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The heights an ice cavern holds in column x z, from its lowest floor (a gallery's, under a chasm) to the top of its
/// roof, if one is there: for the cave biomes (deep/region.rs), as `cave_biome` gives its band. Cheap: the caverns
/// near the chunk are kept a chunk at a time.
pub fn band(world: &Arc<World>, x: i32, z: i32) -> Option<(i32, i32)> {
    thread_local! {
        static NEAR: std::cell::RefCell<(u64, i32, i32, Vec<Arc<Cavern>>)> = const { std::cell::RefCell::new((0, i32::MIN, 0, Vec::new())) };
    }
    let key = (world.seed(), x >> 4, z >> 4);
    let caverns = NEAR.with_borrow_mut(|(s, i, j, v)| {
        if (*s, *i, *j) != key {
            *v = near(world, x & !15, z & !15).caverns;
            (*s, *i, *j) = key;
        }
        v.clone()
    });
    if caverns.is_empty() {
        return None;
    }
    let (out, floor, h) = beyond(&Near { caverns }, x, z)?;
    // (a gallery's floor, where `beyond` gives one, but the gallery isn't cut over the deep dark: there, the hall's)
    let lo = floor.max(dark_top(&world.cached_column(x, z)) + DARK_CLEAR);
    (out < 0.0).then(|| ((lo - 2.0).floor() as i32, (floor + h + 3.0).ceil() as i32))
}

/// Whether block x y z lies in an ice cavern's air (its halls, chamber, galleries or grottos, within a block of
/// their floors and roofs): for the deep tier's cave biomes (deep/region.rs), so the caverns' cells get theirs.
pub fn inside(world: &Arc<World>, x: i32, y: i32, z: i32) -> bool {
    let near = near(world, x & !15, z & !15);
    match beyond(&near, x, z) {
        Some((out, floor, h)) => out < 0.0 && f64::from(y) >= floor - 1.0 && f64::from(y) <= floor + h + 2.0,
        None => false,
    }
}

/// The cavern's spans in column x z.
pub fn column(world: &Arc<World>, near: &Near, x: i32, z: i32, col: &Column, out: &mut Vec<Span>) {
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    let seed = world.seed();
    let ground = f64::from(col.ground);
    for c in &near.caverns {
        if fx < c.min[0] || fx > c.max[0] || fz < c.min[1] || fz > c.max[1] {
            continue;
        }
        adit(seed, c, fx, fz, ground, out);
        for g in &c.grottos {
            grotto(seed, g, x, z, fx, fz, out);
        }
        for sh in &c.shafts {
            shaft(seed, sh, fx, fz, ground, out);
        }
        let (d, q, k, u, side) = nearest(c, fx, fz);
        let [_, _, floor, h, w, room, narrow] = q;
        let along = k as f64 + u;
        // the walls wander, more in the great chamber
        let w = w * (1.0 + (0.18 + 0.1 * room) * ops::perlin(seed ^ 0xCA73, fx / 11.0, fz / 11.0));
        if d >= w + 3.0 {
            continue;
        }
        let e = (d / w).min(1.0);
        // the floor: a bowl, rising to the walls
        let mut f = floor + 2.5 * e * e + 0.8 * ops::perlin(seed ^ 0xCA74, fx / 7.0, fz / 7.0);
        let side_floor = f;
        let inside = d < w;
        // a chasm, dropping to its gallery; the gallery under the floor either side of it
        let mut bridge = false;
        let mut gallery = None;
        if let Some(ch) = c.chasms.iter().find(|ch| along >= ch.a as f64 - 5.0 && along <= ch.b as f64 + 5.0) {
            let (a, b) = (ch.a as f64, ch.b as f64);
            let ends = smooth(a - 0.5, a + 0.8, along) * (1.0 - smooth(b - 0.8, b + 0.5, along));
            let width = 0.42 + 0.1 * ops::perlin(seed ^ 0xCA75, fx / 9.0, fz / 9.0);
            let inner = (1.0 - (e / width).powi(2)).max(0.0).sqrt();
            let drop = (inner * 3.0).min(1.0) * ends;
            if drop > 0.0 && inside {
                f -= (f - ch.bottom - 0.5 * ops::perlin(seed ^ 0xCA7A, fx / 5.0, fz / 5.0)) * drop;
            }
            bridge = inner > 0.0 && ch.bridges.iter().any(|&bp| (along - bp).abs() * STEP < 1.6);
            let reach = smooth(a - 5.0, a - 2.0, along) * (1.0 - smooth(b + 2.0, b + 5.0, along));
            let gw = 0.58 * reach;
            let dark = dark_top(col) + DARK_CLEAR;
            if e < gw && inside && ch.bottom - 1.0 >= dark {
                let k2 = (1.0 - (e / gw).powi(2)).max(0.0).sqrt();
                let lf = ch.bottom + 0.6 * ops::perlin(seed ^ 0xCA7B, fx / 6.0, fz / 6.0);
                let lr = lf + ch.height * (0.45 + 0.55 * k2);
                out.extend(Span::new(lf, lr, Mode::Cut, AIR, Kind::Ice));
                gallery = Some((lf, lr));
            }
        }
        // the roof: a vault, highest over the middle, lumpy, more so in the great chamber
        let vault = (1.0 - e * e).max(0.0).sqrt();
        let roof = side_floor
            + h * (0.3 + 0.7 * vault)
            + (2.0 + 4.0 * room) * ops::perlin(seed ^ 0xCA76, fx / (8.0 + 8.0 * room), fz / (8.0 + 8.0 * room));
        if inside {
            out.extend(Span::new(f, roof, Mode::Cut, AIR, Kind::Ice));
        }
        // crevasses: slots across it up through the rock and the glacier to the sky
        let crevasse = inside
            && e < 0.55
            && c.crevasses.iter().any(|&i| {
                let off = (along - i as f64) * STEP + 1.2 * ops::perlin(seed ^ 0xCA77, fx / 5.0, fz / 5.0);
                off.abs() < 1.3
            });
        if crevasse {
            out.extend(Span::new(roof - 1.0, ground + OVERCUT, Mode::Cut, AIR, Kind::Ice));
        }
        // a snow drift under each shaft, where its light falls
        for sh in &c.shafts {
            let ds = (fx - sh[0]).hypot(fz - sh[1]);
            let cone = 2.5 - 0.45 * ds;
            if inside && cone > 0.0 {
                out.extend(Span::new(f, f + cone, Mode::Fill, Mat::Block("minecraft:snow_block"), Kind::Ice));
            }
        }
        if inside {
            let at = At { x, z, fx, fz, d, w, e, side, along, f, side_floor, roof, h, room, narrow, bridge };
            let from = out.len();
            features(seed, c, &at, gallery, out);
            // (under a shaft, no pillar, icicle or frozen fall in its light: it falls clear to the floor)
            if c.shafts.iter().any(|sh| (fx - sh[0]).hypot(fz - sh[1]) < sh[2] + 1.5) {
                let mut k = from;
                while k < out.len() {
                    if out[k].mode == Mode::Fill && matches!(out[k].mat, Mat::IcePillar | Mat::FrozenFall) {
                        out.remove(k);
                    } else {
                        k += 1;
                    }
                }
            }
        } else {
            glow_wall(seed, d, w, along, side_floor, side_floor + h * 0.3 + 3.0, out);
        }
        // the sheath: the roof's and walls' rock iced over (a column inside: its floor and roof; outside: its wall)
        let (lo, hi) = if inside { (f - 3.0, roof + 3.0) } else { (side_floor - 2.0, side_floor + h * 0.3 + 4.0) };
        if let Some((lf, _)) = gallery {
            out.extend(Span::new(lf - 2.0, lo, Mode::Line, Mat::IceWall, Kind::Ice));
        }
        out.extend(Span::new(lo, hi, Mode::Line, Mat::IceWall, Kind::Ice));
    }
}

/// Where a column inside a cavern is, and its shape there.
struct At {
    x: i32,
    z: i32,
    fx: f64,
    fz: f64,
    d: f64,
    w: f64,
    e: f64,
    side: f64,
    along: f64,
    f: f64,
    side_floor: f64,
    roof: f64,
    h: f64,
    room: f64,
    narrow: f64,
    bridge: bool,
}

/// A pillar of ice from `lo` up into the roof at `hi`, `r` across its middle and flaring at its foot and head, in a
/// column `dist` from its axis; lanterns in its core.
fn pillar(dist: f64, r: f64, lo: f64, hi: f64, out: &mut Vec<Span>) {
    if dist >= r + 2.5 {
        return;
    }
    let flare = |y: f64| {
        let t = ((y - lo) / (hi - lo).max(1.0)).clamp(0.0, 1.0);
        r + 2.5 * ((1.0 - t * 4.0).max(0.0).powi(2) + (t * 4.0 - 3.0).max(0.0).powi(2))
    };
    let mut y = lo;
    while y < hi {
        let top = (y + 2.0).min(hi);
        if dist < flare(y + 1.0) {
            out.extend(Span::new(y, top, Mode::Fill, Mat::IcePillar, Kind::Ice));
        }
        y = top;
    }
}

/// The pillars, icicles, frozen falls, ledges, bridges, curtains, lights and snow of a column inside the cavern.
fn features(seed: u64, c: &Cavern, a: &At, gallery: Option<(f64, f64)>, out: &mut Vec<Span>) {
    let (fx, fz) = (a.fx, a.fz);
    // the pillars along the halls: every 4 steps or so, off the middle
    let n = c.pts.len();
    for k in (3..n - 3).step_by(4) {
        let p = c.pts[k];
        if unit(seed, k as i64, 0, 0xCA80) > 0.8 || p[5] > 0.3 || p[6] > 0.1 {
            continue;
        }
        let (nx, nz) = (p[1] - c.pts[k + 1][1], c.pts[k + 1][0] - p[0]);
        let nl = nx.hypot(nz).max(1e-9);
        let off = (unit(seed, k as i64, 1, 0xCA81) - 0.5) * 1.2 * p[4];
        let (px, pz) = (p[0] + nx / nl * off, p[1] + nz / nl * off);
        let r = 2.5 + 2.5 * unit(seed, k as i64, 2, 0xCA82);
        pillar((fx - px).hypot(fz - pz), r, a.f, a.roof + 1.0, out);
    }
    // the great chamber's forest: a jittered lattice 14 apart, up to half its cells a pillar, 3 to 9 across
    if a.room > 0.2 {
        let (gi, gj) = ((fx / 14.0).floor() as i32, (fz / 14.0).floor() as i32);
        for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1), (-1, 0), (0, -1), (-1, -1), (1, -1), (-1, 1)] {
            let (ci, cj) = (gi + di, gj + dj);
            if hash(seed ^ 0xCA8E, ci, 0, cj) > 0.1 + 0.4 * a.room {
                continue;
            }
            let (cx, cz) = (
                f64::from(ci) * 14.0 + 3.0 + 8.0 * hash(seed ^ 0xCA8F, ci, 1, cj),
                f64::from(cj) * 14.0 + 3.0 + 8.0 * hash(seed ^ 0xCA8F, ci, 2, cj),
            );
            let r = 1.5 + 3.0 * hash(seed ^ 0xCA8F, ci, 3, cj).powi(2);
            pillar((fx - cx).hypot(fz - cz), r, a.f, a.roof + 1.0, out);
        }
    }
    // icicles: from the roof, on a 5-block lattice, the great ones under the high vault
    let (gi, gj) = ((fx / 5.0).floor() as i32, (fz / 5.0).floor() as i32);
    for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1), (-1, 0), (0, -1), (-1, -1), (1, -1), (-1, 1)] {
        let (ci, cj) = (gi + di, gj + dj);
        let k = hash(seed ^ 0xCA83, ci, 0, cj) / 0.45 * 0.25;
        if k > 0.25 {
            continue;
        }
        let (cx, cz) = (
            f64::from(ci) * 5.0 + 1.0 + 3.0 * hash(seed ^ 0xCA84, ci, 1, cj),
            f64::from(cj) * 5.0 + 1.0 + 3.0 * hash(seed ^ 0xCA85, ci, 2, cj),
        );
        let dist = (fx - cx).hypot(fz - cz);
        let base = 1.2 + (1.2 + 1.3 * a.room) * (k / 0.25);
        if dist < base {
            let len = (2.0 + (a.h * 0.4) * (k / 0.25).powi(3)) * (1.0 - dist / base);
            let len = len.min(a.roof - a.side_floor - 4.0);
            out.extend(Span::new(a.roof - len, a.roof + 1.0, Mode::Fill, Mat::IcePillar, Kind::Ice));
        }
    }
    // frozen falls: down one wall, every 9 steps or so, 5 wide, thickening to the floor (bigger in the chamber)
    let fall_k = (a.along / 9.0).round() * 9.0 + 3.0;
    let fall_side = if hash(seed ^ 0xCA86, fall_k as i32, 0, 0) < 0.5 { 1.0 } else { -1.0 };
    let span = 3.0 + 4.0 * a.room;
    if (a.along - fall_k).abs() * STEP < span && a.side == fall_side && fall_k < (n - 3) as f64 {
        let thick = (1.5 + 3.5 * a.room.max(0.3)) * (1.0 - (a.along - fall_k).abs() * STEP / span) + 1.0;
        let reach = a.w - a.d;
        if reach < thick {
            let t = 1.0 - reach / thick;
            let top = a.side_floor + a.h * 0.3 * t + a.h * 0.7 * t * t;
            out.extend(Span::new(a.f, a.roof.min(top.max(a.f + 3.0)) + 1.0, Mode::Fill, Mat::FrozenFall, Kind::Ice));
        }
    }
    // the narrows: curtains of ice from both walls, a passage 6 wide left between
    if a.narrow > 0.3 && a.e > 0.55 {
        out.extend(Span::new(a.f, a.roof + 1.0, Mode::Fill, Mat::FrozenFall, Kind::Ice));
    }
    // ledges along the walls, a third of the way up, where the noise says
    let ledge = ops::perlin(seed ^ 0xCA87, a.along / 3.0, a.side * 5.0);
    if a.e > 0.78 && ledge > 0.15 && a.narrow < 0.1 {
        let y = a.side_floor + a.h * (0.3 + 0.1 * ops::perlin(seed ^ 0xCA88, fx / 9.0, fz / 9.0));
        out.extend(Span::new(y, y + 1.0, Mode::Fill, Mat::Block("minecraft:packed_ice"), Kind::Ice));
        out.extend(Span::new(y + 1.0, y + 2.0, Mode::Fill, Mat::Block("minecraft:snow_block"), Kind::Ice));
    }
    // a bridge: blue ice under packed ice, snow on it, at the floor either side
    if a.bridge {
        out.extend(Span::new(a.side_floor - 2.0, a.side_floor - 1.0, Mode::Fill, Mat::Block("minecraft:blue_ice"), Kind::Ice));
        out.extend(Span::new(a.side_floor - 1.0, a.side_floor, Mode::Fill, Mat::Block("minecraft:packed_ice"), Kind::Ice));
        out.extend(Span::new(a.side_floor, a.side_floor + 1.0, Mode::Fill, Mat::Block("minecraft:snow[layers=2]"), Kind::Ice));
    }
    // the roof's accents: broad patches of blue ice in the packed ice
    let g = ops::perlin(seed ^ 0xCA90, fx / 10.0, fz / 10.0);
    let r0 = a.roof.floor();
    if g > 0.15 {
        out.extend(Span::new(r0, r0 + 2.0, Mode::Line, Mat::Block("minecraft:blue_ice"), Kind::Ice));
    }
    // the gallery under a chasm: a packed-ice floor, its roof hung with icicles
    if let Some((lf, lr)) = gallery {
        out.extend(Span::new(lf - 1.0, lf, Mode::Line, Mat::Block("minecraft:packed_ice"), Kind::Ice));
        if hash(seed ^ 0xCA92, a.x, 0, a.z) < 0.18 && lr < a.f - 1.0 {
            let len = 1.0 + 3.0 * hash(seed ^ 0xCA93, a.x, 0, a.z);
            out.extend(Span::new(lr - len, lr + 1.0, Mode::Fill, Mat::IcePillar, Kind::Ice));
        }
    }
    // the snow floor, drifted
    out.extend(Span::new(a.f - 1.0, a.f, Mode::Line, Mat::Block("minecraft:snow_block"), Kind::Ice));
    if ops::perlin(seed ^ 0xCA8B, fx / 6.0, fz / 6.0) > -0.1 {
        let layers = if ops::perlin(seed ^ 0xCA8C, fx / 3.0, fz / 3.0) > 0.3 { "minecraft:snow[layers=3]" } else { "minecraft:snow[layers=1]" };
        out.extend(Span::new(a.f, a.f + 1.0, Mode::Fill, Mat::Block(layers), Kind::Ice));
    }
}

/// A wall's accents, in a column just outside a cavern's (or grotto's) wall: broad patches of blue ice up its face.
fn glow_wall(seed: u64, d: f64, w: f64, along: f64, lo: f64, hi: f64, out: &mut Vec<Span>) {
    let depth = d - w;
    if depth >= 2.2 {
        return;
    }
    let mut y = lo.floor();
    while y < hi {
        let g = ops::perlin(seed ^ 0xCA91, along * STEP / 12.0, y / 8.0);
        if g > 0.1 && depth < 1.1 {
            out.extend(Span::new(y, y + 2.0, Mode::Line, Mat::Block("minecraft:blue_ice"), Kind::Ice));
        }
        y += 2.0;
    }
}

/// A daylight shaft's spans in a column: a throat straight down from the sky to under the cavern's roof (to its
/// floor's height, so it opens whatever the roof does), its rock lined with ice; a funnel round its top, a snow lip.
fn shaft(seed: u64, sh: &[f64; 4], fx: f64, fz: f64, ground: f64, out: &mut Vec<Span>) {
    let [sx, sz, r, floor] = *sh;
    let d = (fx - sx).hypot(fz - sz) * (1.0 + 0.1 * ops::perlin(seed ^ 0xCA99, fx / 4.0, fz / 4.0));
    let rim = r + 3.0;
    if d >= rim + 1.5 {
        return;
    }
    if d < r {
        out.extend(Span::new(floor + 2.0, ground + OVERCUT, Mode::Cut, AIR, Kind::Ice));
    } else if d < rim {
        let t = (d - r) / 3.0;
        let top = ground - 3.0 * (1.0 - t);
        out.extend(Span::new(top, ground + OVERCUT, Mode::Cut, AIR, Kind::Ice));
        out.extend(Span::new(top - 1.0, top, Mode::Line, Mat::Block("minecraft:snow_block"), Kind::Ice));
    }
    if d >= r && d < r + 1.6 {
        out.extend(Span::new(floor + 2.0, ground - 2.0, Mode::Line, Mat::IceWall, Kind::Ice));
    }
}

/// A grotto's spans in a column: a dome off the wall, its floor snow, its walls iced and glowing.
fn grotto(seed: u64, g: &[f64; 4], x: i32, z: i32, fx: f64, fz: f64, out: &mut Vec<Span>) {
    let [gx, gz, gf, r] = *g;
    let dg = (fx - gx).hypot(fz - gz) * (1.0 + 0.12 * ops::perlin(seed ^ 0xCA94, fx / 6.0, fz / 6.0));
    if dg >= r + 2.5 {
        return;
    }
    let k = (1.0 - (dg / r).powi(2)).max(0.0).sqrt();
    let floor = gf + 2.0 * (1.0 - k);
    let roof = gf + r * 1.1 * k;
    if dg < r {
        out.extend(Span::new(floor, roof, Mode::Cut, AIR, Kind::Ice));
        let r0 = roof.floor();
        if ops::perlin(seed ^ 0xCA95, fx / 5.0, fz / 5.0) > 0.1 {
            out.extend(Span::new(r0, r0 + 2.0, Mode::Line, Mat::Block("minecraft:blue_ice"), Kind::Ice));
        }
        if hash(seed ^ 0xCA96, x, 0, z) < 0.12 && roof - floor > 5.0 {
            let len = 1.0 + (roof - floor) * 0.4 * hash(seed ^ 0xCA97, x, 0, z);
            out.extend(Span::new(roof - len, roof + 1.0, Mode::Fill, Mat::IcePillar, Kind::Ice));
        }
        out.extend(Span::new(floor - 1.0, floor, Mode::Line, Mat::Block("minecraft:snow_block"), Kind::Ice));
    } else {
        glow_wall(seed, dg, r, (fx + fz) / STEP, gf, gf + r * 0.5, out);
    }
    out.extend(Span::new(floor - 2.0, roof + 3.0, Mode::Line, Mat::IceWall, Kind::Ice));
}

/// The way in: a passage from the cavern's first point back up the valley, climbing a block in 1.7 until it comes
/// out on the hillside.
fn adit(seed: u64, c: &Cavern, fx: f64, fz: f64, ground: f64, out: &mut Vec<Span>) {
    let p = c.pts[0];
    let (dx, dz) = (fx - p[0], fz - p[1]);
    let [ax, az] = c.adit.0;
    let along = dx * ax + dz * az;
    let across = (-dx * az + dz * ax).abs();
    if along < 0.0 || along > c.adit.1 {
        return;
    }
    let half = 2.6 + 0.6 * ops::perlin(seed ^ 0xCA8D, fx / 6.0, fz / 6.0);
    if across >= half + 2.0 {
        return;
    }
    let floor = p[2] + along / 1.7;
    let k = (1.0 - (across / half).powi(2)).max(0.0).sqrt();
    let roof = floor + 3.0 + 2.5 * k;
    if across < half {
        // (out past the ground where it comes out: its mouth)
        let top = if roof > ground - 1.0 { roof.max(ground + OVERCUT) } else { roof };
        out.extend(Span::new(floor, top, Mode::Cut, AIR, Kind::Ice));
        out.extend(Span::new(floor - 1.0, floor, Mode::Line, Mat::Block("minecraft:snow_block"), Kind::Ice));
    }
    out.extend(Span::new(floor - 2.0, roof + 2.0, Mode::Line, Mat::IceWall, Kind::Ice));
}

/// Pointed dripstone where the rock shows through the caverns' ice: hanging from bare stone in their roofs, and now
/// and then rising from bare stone underfoot.
pub fn decorate(
    world: &Arc<World>,
    x0: i32,
    z0: i32,
    look: &mut dyn FnMut([i32; 3]) -> Cell,
    plan: &mut Vec<([i32; 3], &'static str)>,
) {
    let near = near(world, x0, z0);
    if near.caverns.is_empty() {
        return;
    }
    let seed = world.seed();
    const DOWN: [&str; 3] = [
        "minecraft:pointed_dripstone[vertical_direction=down,thickness=base]",
        "minecraft:pointed_dripstone[vertical_direction=down,thickness=frustum]",
        "minecraft:pointed_dripstone[vertical_direction=down,thickness=tip]",
    ];
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx, z0 + dz);
            let Some((out, floor, h)) = beyond(&near, x, z) else { continue };
            if out > 0.0 {
                continue;
            }
            let (lo, hi) = (floor as i32 - 2, (floor + h) as i32 + 8);
            for y in lo..hi {
                if look([x, y, z]) != Cell::Solid {
                    continue;
                }
                let u = hash(seed ^ 0xCA98, x, y, z);
                if look([x, y - 1, z]) == Cell::Air && u < 0.35 {
                    // (1 to 3 long, as far as the air goes)
                    let mut len = 1 + (u * 8.0) as i32 % 3;
                    while len > 1 && (1..=len).any(|t| look([x, y - t, z]) != Cell::Air) {
                        len -= 1;
                    }
                    let parts: &[&str] = match len {
                        3 => &DOWN,
                        2 => &DOWN[1..],
                        _ => &DOWN[2..],
                    };
                    for (t, b) in parts.iter().enumerate() {
                        plan.push(([x, y - 1 - t as i32, z], b));
                    }
                } else if look([x, y + 1, z]) == Cell::Air && u < 0.06 {
                    plan.push(([x, y + 1, z], "minecraft:pointed_dripstone[vertical_direction=up,thickness=tip]"));
                }
            }
        }
    }
}

pub fn sites_near(world: &Arc<World>, x: i32, z: i32, r: i32, out: &mut Vec<Site>) {
    for c in near(world, x - r, z - r).caverns.iter().chain(near(world, x + r - 16, z + r - 16).caverns.iter()) {
        let lo = c.chasms.iter().map(|ch| ch.bottom).chain(c.pts.iter().map(|p| p[2])).fold(f64::MAX, f64::min) - 4.0;
        let hi = c.pts.iter().map(|p| p[2] + p[3]).fold(f64::MIN, f64::max) + 8.0;
        let site = Site { kind: Kind::Ice, min: [c.min[0] as i32, lo as i32, c.min[1] as i32], max: [c.max[0] as i32, hi as i32, c.max[1] as i32] };
        if !out.contains(&site) {
            out.push(site);
        }
    }
}

/// The crevasses and the way in, for Wilds: openings to the sky.
pub fn sense(world: &Arc<World>, x: i32, z: i32, r: i32, sense: &mut Sense) {
    for c in near(world, x - 8, z - 8).caverns {
        for sh in &c.shafts {
            if (sh[0] - f64::from(x)).hypot(sh[1] - f64::from(z)) <= f64::from(r) {
                let g = world.cached_column(sh[0] as i32, sh[1] as i32).ground;
                sense.openings.push(([sh[0] as f32, g, sh[1] as f32], sh[2] as f32, [0.0, 1.0, 0.0]));
            }
        }
        for &i in &c.crevasses {
            let p = c.pts[i];
            if (p[0] - f64::from(x)).hypot(p[1] - f64::from(z)) <= f64::from(r) {
                let g = world.cached_column(p[0] as i32, p[1] as i32).ground;
                sense.openings.push(([p[0] as f32, g, p[1] as f32], 3.0, [0.0, 1.0, 0.0]));
            }
        }
    }
}

/// Every cavern whose cell lies within r of x z (the preview's tour and the tests).
pub fn caverns_near(world: &Arc<World>, x: i32, z: i32, r: i32) -> Vec<Arc<Cavern>> {
    let mut v = Vec::new();
    for j in (z - r).div_euclid(CELL)..=(z + r).div_euclid(CELL) {
        for i in (x - r).div_euclid(CELL)..=(x + r).div_euclid(CELL) {
            v.extend(cavern_in(world, i, j));
        }
    }
    v
}
