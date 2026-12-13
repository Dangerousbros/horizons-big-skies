//! The great ice caverns (docs/caves-upper.md 3.3b): under the high cold country, now and then a frozen cavern a few
//! hundred blocks long, 20 to 40 wide and as tall, winding along a mountain's side under the ice. Its walls and roof are
//! sheathed in ice, packed ice and blue ice in level bands and broad masses; great ice pillars stand floor to roof,
//! icicles hang from the roof, frozen falls pour down its walls, ledges run along them, and where its floor drops
//! into a chasm, ice bridges cross it. The floor is snow. It glows without shaders: sea lanterns sit behind ice
//! panes in its roof and floor and in the pillars' cores, and daylight falls through crevasses from the glacier over
//! it. A passage climbs from its upper end out to the hillside: the way in.
//!
//! Every shape is the map's (spans, as the other caves), so the preview and the chunk fill agree.

use super::super::super::{Column, DRY, World, ops, surface};
use super::{AIR, FLOOR_MIN, Mat, Mode, OVERCUT, Span, hash, unit};
use super::super::{Kind, Sense, Site};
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
/// How far its floor may fall a step, and rise.
const FALL: f64 = 5.0;
const RISE: f64 = 1.0;

/// A cavern: its points ([x, z, floor, height, half-width]), its chasms (point ranges and depths), crevasses (point
/// indices), the way in (unit x z from its first point, and length), and its box.
#[derive(Clone, Debug)]
pub struct Cavern {
    pub pts: Vec<[f64; 5]>,
    pub chasms: Vec<(usize, usize, f64)>,
    pub crevasses: Vec<usize>,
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
    let (h0, w0) = (22.0 + 16.0 * size, 11.0 + 8.0 * u(4));
    // along the mountain's side (across the way the ground falls, so the rock over it keeps its depth), wandering
    let way = if u(13) < 0.5 { 1.0 } else { -1.0 } * std::f64::consts::FRAC_PI_2;
    let mut heading = f64::from(c0.aspect) + way;
    let mut pts: Vec<[f64; 5]> = Vec::new();
    let mut floor = f64::MAX;
    for k in 0..STEPS {
        let env = 0.55 + 0.45 * ((k as f64 + 1.0) / 5.0).min(1.0);
        let swell = 1.0 + 0.25 * ops::perlin(s ^ 0xCA71, k as f64 / 6.0, f64::from(i * 7 + j));
        let (mut h, w) = (h0 * env * swell, (w0 * (0.6 + 0.4 * env) * swell).max(6.0));
        // the lowest ground across it, and no water or volcano over it
        let (ax, az) = (heading.cos(), heading.sin());
        let mut low = f64::MAX;
        for a in [-1.3, -0.6, 0.0, 0.6, 1.3] {
            let c = world.cached_column((x - az * a * w) as i32, (z + ax * a * w) as i32);
            // (a stream over it is fine: its roof keeps ROOF under the lowest ground, the stream's bed included)
            if c.peak == 2 || c.ground < 90.0 || f64::from(c.to_sea) < 48.0 {
                low = f64::MIN;
                break;
            }
            low = low.min(f64::from(c.ground));
        }
        if low == f64::MIN {
            break;
        }
        let mut f = (low - ROOF - h).min(floor + RISE);
        if floor < f64::MAX && f < floor - FALL {
            f = floor - FALL;
            h = low - ROOF - f;
        }
        if h < 10.0 || f < FLOOR_MIN + 6.0 {
            break;
        }
        floor = f.floor();
        pts.push([x, z, floor, h, w]);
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
    // its far end tapered
    let n = pts.len();
    for k in 0..4 {
        let t = (k as f64 + 1.0) / 5.0;
        pts[n - 1 - k][3] *= 0.4 + 0.6 * t;
        pts[n - 1 - k][4] *= 0.5 + 0.5 * t;
    }
    // the chasms: one or two stretches in its middle where the floor drops away (bridged)
    let mut chasms = Vec::new();
    let count = 1 + usize::from(u(5) < 0.6);
    for m in 0..count {
        let at = (n as f64 * (0.3 + 0.35 * m as f64 + 0.1 * u(6 + m as u64))) as usize;
        let len = 3 + (u(8 + m as u64) * 3.0) as usize;
        if at + len + 4 < n {
            chasms.push((at, at + len, 9.0 + 7.0 * u(10 + m as u64)));
        }
    }
    // the crevasses: two to four, where the roof is thinnest
    let mut crevasses = Vec::new();
    let mut order: Vec<usize> = (4..n - 4).collect();
    order.sort_by(|&a, &b| {
        let ra = f64::from(world.cached_column(pts[a][0] as i32, pts[a][1] as i32).ground) - pts[a][2] - pts[a][3];
        let rb = f64::from(world.cached_column(pts[b][0] as i32, pts[b][1] as i32).ground) - pts[b][2] - pts[b][3];
        ra.total_cmp(&rb)
    });
    for k in order {
        if crevasses.len() >= 2 + (u(12) * 3.0) as usize {
            break;
        }
        if crevasses.iter().all(|&c: &usize| c.abs_diff(k) >= 8) {
            crevasses.push(k);
        }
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
            min[a] = min[a].min(p[a] - p[4] - 6.0);
            max[a] = max[a].max(p[a] + p[4] + 6.0);
        }
    }
    for a in 0..2 {
        let e = pts[0][a] + adit.0[a] * reach;
        min[a] = min[a].min(e - 6.0);
        max[a] = max[a].max(e + 6.0);
    }
    Some(Cavern { pts, chasms, crevasses, adit, min, max })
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
fn nearest(c: &Cavern, fx: f64, fz: f64) -> (f64, [f64; 5], usize, f64, f64) {
    let mut best = (f64::MAX, [0.0; 5], 0, 0.0, 1.0);
    for (k, w) in c.pts.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let (vx, vz) = (b[0] - a[0], b[1] - a[1]);
        let u = (((fx - a[0]) * vx + (fz - a[1]) * vz) / (vx * vx + vz * vz).max(1e-9)).clamp(0.0, 1.0);
        let (ex, ez) = (fx - a[0] - u * vx, fz - a[1] - u * vz);
        let d = ex.hypot(ez);
        if d < best.0 {
            let mut q = [0.0; 5];
            for n in 0..5 {
                q[n] = a[n] + u * (b[n] - a[n]);
            }
            best = (d, q, k, u, if vx * ez - vz * ex >= 0.0 { 1.0 } else { -1.0 });
        }
    }
    best
}

/// How far column x z lies outside the nearest cavern's wall (blocks past its half-width), and the cavern's floor
/// and height there: for the palette's fade into vanilla's caves (blend.rs).
pub fn beyond(near: &Near, x: i32, z: i32) -> Option<(f64, f64, f64)> {
    let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    near.caverns
        .iter()
        .filter(|c| fx >= c.min[0] - 16.0 && fx <= c.max[0] + 16.0 && fz >= c.min[1] - 16.0 && fz <= c.max[1] + 16.0)
        .map(|c| {
            let (d, q, ..) = nearest(c, fx, fz);
            (d - q[4], q[2], q[3])
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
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
        let (d, q, k, u, side) = nearest(c, fx, fz);
        let [_, _, floor, h, w] = q;
        let along = k as f64 + u;
        // the walls wander
        let w = w * (1.0 + 0.18 * ops::perlin(seed ^ 0xCA73, fx / 11.0, fz / 11.0));
        if d >= w + 3.0 {
            continue;
        }
        let e = (d / w).min(1.0);
        // the floor: a bowl, rising to the walls; the chasms dropping away in the middle
        let mut f = floor + 2.5 * e * e + 0.8 * ops::perlin(seed ^ 0xCA74, fx / 7.0, fz / 7.0);
        let side_floor = f;
        let chasm = c.chasms.iter().find(|&&(a, b, _)| along >= a as f64 - 0.5 && along <= b as f64 + 0.5).copied();
        let mut bridge = false;
        if let Some((a, b, depth)) = chasm {
            let ends = super::super::super::smooth(a as f64 - 0.5, a as f64 + 0.8, along) * (1.0 - super::super::super::smooth(b as f64 - 0.8, b as f64 + 0.5, along));
            let width = 0.42 + 0.1 * ops::perlin(seed ^ 0xCA75, fx / 9.0, fz / 9.0);
            let inner = (1.0 - (e / width).powi(2)).max(0.0).sqrt();
            f -= depth * inner * ends;
            // a bridge over its middle, 3 wide
            let mid = (a + b) as f64 / 2.0;
            bridge = (along - mid).abs() * STEP < 1.6 && inner > 0.0;
        }
        // the roof: a vault, highest over the middle, its height swelling and the vault lumpy
        let vault = (1.0 - e * e).max(0.0).sqrt();
        let roof = side_floor + h * (0.3 + 0.7 * vault) + 2.0 * ops::perlin(seed ^ 0xCA76, fx / 8.0, fz / 8.0);
        let inside = d < w;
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
        if inside {
            features(seed, c, x, z, fx, fz, d, w, e, side, along, f, side_floor, roof, h, bridge, out);
        }
        // the sheath: the roof's and walls' rock iced over (a column inside: its floor and roof; outside: its wall)
        let (lo, hi) = if inside { (f - 3.0, roof + 3.0) } else { (side_floor - 2.0, side_floor + h * 0.3 + 4.0) };
        out.extend(Span::new(lo, hi, Mode::Line, Mat::IceWall, Kind::Ice));
    }
}

/// The pillars, icicles, frozen falls, ledges, bridges, lights and snow of a column inside the cavern.
#[allow(clippy::too_many_arguments)]
fn features(
    seed: u64,
    c: &Cavern,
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
    bridge: bool,
    out: &mut Vec<Span>,
) {
    let ice = Mat::Block("minecraft:ice");
    // the pillars: every 4 steps or so, off the middle, 2.5 to 5 across, flaring at foot and head
    let n = c.pts.len();
    for k in (3..n - 3).step_by(4) {
        let salt = k as u64;
        let sx = unit(seed, k as i64, 0, 0xCA80);
        if sx > 0.8 {
            continue;
        }
        let p = c.pts[k];
        let (nx, nz) = (p[1] - c.pts[k + 1][1], c.pts[k + 1][0] - p[0]);
        let nl = nx.hypot(nz).max(1e-9);
        let off = (unit(seed, k as i64, 1, 0xCA81) - 0.5) * 1.2 * p[4];
        let (px, pz) = (p[0] + nx / nl * off, p[1] + nz / nl * off);
        let r = 2.5 + 2.5 * unit(seed, k as i64, 2, 0xCA82);
        let dist = (fx - px).hypot(fz - pz);
        if dist < r + 2.5 {
            // (the radius at each height: r through the middle, flaring 2.5 more at the foot and the head)
            let (lo, hi) = (f, roof + 1.0);
            let flare = |y: f64| {
                let t = ((y - lo) / (hi - lo).max(1.0)).clamp(0.0, 1.0);
                r + 2.5 * ((1.0 - t * 4.0).max(0.0).powi(2) + (t * 4.0 - 3.0).max(0.0).powi(2))
            };
            // the core's lights, every 6 up (behind the ice round them)
            if dist < 0.9 {
                let mut y = lo + 3.0;
                while y < hi - 2.0 {
                    out.extend(Span::new(y, y + 1.0, Mode::Fill, Mat::Block("minecraft:sea_lantern"), Kind::Ice));
                    y += 6.0;
                }
            }
            // the pillar, a band of heights at a time where its flare reaches this column
            let mut y = lo;
            while y < hi {
                let top = (y + 2.0).min(hi);
                if dist < flare(y + 1.0) {
                    out.extend(Span::new(y, top, Mode::Fill, Mat::IcePillar, Kind::Ice));
                }
                y = top;
            }
            let _ = salt;
        }
    }
    // icicles: from the roof, on a 5-block lattice, the great ones under the high vault
    let (gi, gj) = ((fx / 5.0).floor() as i32, (fz / 5.0).floor() as i32);
    for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1), (-1, 0), (0, -1), (-1, -1), (1, -1), (-1, 1)] {
        let (ci, cj) = (gi + di, gj + dj);
        let k = hash(seed ^ 0xCA83, ci, 0, cj);
        if k > 0.45 {
            continue;
        }
        let (cx, cz) = (f64::from(ci) * 5.0 + 1.0 + 3.0 * hash(seed ^ 0xCA84, ci, 1, cj), f64::from(cj) * 5.0 + 1.0 + 3.0 * hash(seed ^ 0xCA85, ci, 2, cj));
        let dist = (fx - cx).hypot(fz - cz);
        let base = 1.2 + 1.2 * (k / 0.45);
        if dist < base {
            let len = (2.0 + (h * 0.45) * (k / 0.45).powi(2)) * (1.0 - dist / base);
            out.extend(Span::new(roof - len, roof + 1.0, Mode::Fill, Mat::IcePillar, Kind::Ice));
        }
    }
    // frozen falls: down one wall, every 9 steps or so, 5 wide, thickening to the floor
    let fall_k = (along / 9.0).round() * 9.0 + 3.0;
    let fall_side = if hash(seed ^ 0xCA86, fall_k as i32, 0, 0) < 0.5 { 1.0 } else { -1.0 };
    if (along - fall_k).abs() * STEP < 3.0 && side == fall_side && fall_k < (c.pts.len() - 3) as f64 {
        let thick = 1.5 + 3.5 * (1.0 - (along - fall_k).abs() * STEP / 3.0);
        let reach = w - d;
        if reach < thick {
            // up from the floor as far as the fall is this thick there
            let top = side_floor + h * 0.3 * (1.0 - reach / thick) + h * 0.7 * (1.0 - reach / thick).powi(2);
            out.extend(Span::new(f, roof.min(top.max(f + 3.0)) + 1.0, Mode::Fill, Mat::FrozenFall, Kind::Ice));
        }
    }
    // ledges along the walls, a third of the way up, where the noise says
    let ledge = ops::perlin(seed ^ 0xCA87, along / 3.0, side * 5.0);
    if e > 0.78 && ledge > 0.15 {
        let y = side_floor + h * (0.3 + 0.1 * ops::perlin(seed ^ 0xCA88, fx / 9.0, fz / 9.0));
        out.extend(Span::new(y, y + 1.0, Mode::Fill, Mat::Block("minecraft:packed_ice"), Kind::Ice));
        out.extend(Span::new(y + 1.0, y + 2.0, Mode::Fill, Mat::Block("minecraft:snow_block"), Kind::Ice));
    }
    // the bridge: blue ice, snow on it, at the floor either side
    if bridge {
        out.extend(Span::new(side_floor - 2.0, side_floor - 1.0, Mode::Fill, Mat::Block("minecraft:blue_ice"), Kind::Ice));
        out.extend(Span::new(side_floor - 1.0, side_floor, Mode::Fill, Mat::Block("minecraft:packed_ice"), Kind::Ice));
        out.extend(Span::new(side_floor, side_floor + 1.0, Mode::Fill, Mat::Block("minecraft:snow[layers=2]"), Kind::Ice));
    }
    // the lights: sea lanterns under ice panes, in the roof and in the floor (a 7-block lattice, a third of them)
    let (li, lj) = ((fx / 7.0).floor() as i32, (fz / 7.0).floor() as i32);
    let spot = |salt: u64| {
        let (sx, sz) = (li * 7 + 1 + (hash(seed ^ salt, li, 3, lj) * 5.0) as i32, lj * 7 + 1 + (hash(seed ^ salt, li, 4, lj) * 5.0) as i32);
        (sx, sz) == (x, z) && hash(seed ^ salt, li, 5, lj) < 0.35
    };
    if spot(0xCA89) {
        out.extend(Span::new(roof.floor(), roof.floor() + 1.0, Mode::Line, ice, Kind::Ice));
        out.extend(Span::new(roof.floor() + 1.0, roof.floor() + 2.0, Mode::Line, Mat::Block("minecraft:sea_lantern"), Kind::Ice));
    }
    if spot(0xCA8A) && e < 0.85 {
        out.extend(Span::new(f - 1.0, f, Mode::Line, ice, Kind::Ice));
        out.extend(Span::new(f - 2.0, f - 1.0, Mode::Line, Mat::Block("minecraft:sea_lantern"), Kind::Ice));
    }
    // the snow floor, drifted
    out.extend(Span::new(f - 1.0, f, Mode::Line, Mat::Block("minecraft:snow_block"), Kind::Ice));
    if ops::perlin(seed ^ 0xCA8B, fx / 6.0, fz / 6.0) > -0.1 {
        let layers = if ops::perlin(seed ^ 0xCA8C, fx / 3.0, fz / 3.0) > 0.3 { "minecraft:snow[layers=3]" } else { "minecraft:snow[layers=1]" };
        out.extend(Span::new(f, f + 1.0, Mode::Fill, Mat::Block(layers), Kind::Ice));
    }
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
        out.extend(Span::new(floor, if roof > ground - 1.0 { top } else { roof }, Mode::Cut, AIR, Kind::Ice));
        out.extend(Span::new(floor - 1.0, floor, Mode::Line, Mat::Block("minecraft:snow_block"), Kind::Ice));
    }
    out.extend(Span::new(floor - 2.0, roof + 2.0, Mode::Line, Mat::IceWall, Kind::Ice));
}

pub fn sites_near(world: &Arc<World>, x: i32, z: i32, r: i32, out: &mut Vec<Site>) {
    for c in near(world, x - r, z - r).caverns.iter().chain(near(world, x + r - 16, z + r - 16).caverns.iter()) {
        let lo = c.pts.iter().map(|p| p[2]).fold(f64::MAX, f64::min) - 20.0;
        let hi = c.pts.iter().map(|p| p[2] + p[3]).fold(f64::MIN, f64::max) + 2.0;
        let site = Site { kind: Kind::Ice, min: [c.min[0] as i32, lo as i32, c.min[1] as i32], max: [c.max[0] as i32, hi as i32, c.max[1] as i32] };
        if !out.contains(&site) {
            out.push(site);
        }
    }
}

/// The crevasses and the way in, for Wilds: openings to the sky.
pub fn sense(world: &Arc<World>, x: i32, z: i32, r: i32, sense: &mut Sense) {
    for c in near(world, x - 8, z - 8).caverns {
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
