//! Landforms the map's cells (250 blocks) are too coarse for, laid over its smooth height at each column:
//!
//! - mountains: the high ground carved into ridges, summits and the deep valleys between them (ridged noise),
//!   mostly cut down rather than built up, so the summits stay under the build limit;
//! - plateaus: in broad regions of the middle heights, the ground stepped into benches with steep risers;
//! - arid country (hot and dry): cap-rock tables in tiers with sheer risers, buttes broken off their edges, talus at
//!   their feet, and in places fins: thin parallel ridges along the rock's joints;
//! - savanna (warm and dry): inselbergs and kopjes, steep rounded domes of rock with boulders piled about them;
//! - coasts: coves and headlands along the shore, and where the coast is cliffed, a cliff at the water's edge and
//!   sea stacks standing off it.
//!
//! Each fades out toward a river or a lake (`quiet`), so their channels, banks and rims are the map's.
use super::ops;

/// The highest the ground goes: above SOFT_TOP the summits round off toward SOFT_TOP + SOFT_SPAN (absolute y).
const SOFT_TOP: f64 = 288.0;
const SOFT_SPAN: f64 = 24.0;

/// How mountainous the ground is, by its height above sea level: none under the first, all over the second.
const MOUNTAIN: (f64, f64) = (40.0, 175.0);
/// The relief carved into the mountains at most, blocks, and the ridges' spacing.
const RELIEF: f64 = 190.0;
const RIDGE_PERIOD: f64 = 800.0;

/// Plateau regions (a noise over this distance), the heights they stand at and their steps.
const PLATEAU_PERIOD: f64 = 7000.0;
const PLATEAU_HEIGHTS: (f64, f64, f64, f64) = (18.0, 40.0, 150.0, 200.0);
const STEP: f64 = 15.0;

/// The coast: the heights (blocks either side of sea level) shaped as shore, and the cliffs' heights.
const SHORE_BAND: (f64, f64) = (16.0, 36.0);
const CLIFF: (f64, f64) = (10.0, 26.0);
/// Arid country's tables: the first and second tiers' rises (blocks), and its fins' height.
const MESA: (f64, f64) = (22.0, 18.0);
const FIN: f64 = 16.0;
/// How far apart the joints that fins stand along are (blocks).
const JOINT: f64 = 26.0;
/// The levels a table's top steps between (blocks).
const BENCH: f64 = 7.0;
/// Savanna's domes: inselbergs' cell (blocks), radius and height (least, most), and kopjes'.
const BERG_CELL: f64 = 700.0;
const BERG_RADIUS: (f64, f64) = (45.0, 130.0);
const INSELBERG: (f64, f64) = (20.0, 55.0);
const KOPJE_CELL: f64 = 170.0;
const KOPJE_RADIUS: (f64, f64) = (9.0, 22.0);
const KOPJE: (f64, f64) = (5.0, 12.0);

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ridged noise, 0 in the valleys to 1 on the ridges: each octave's ridges sharpened and laid where the coarser
/// ones are high, so the fine ridges run along the big ones.
fn ridged(seed: u64, x: f64, z: f64, period: f64, octaves: u32) -> f64 {
    let (mut acc, mut norm, mut amp, mut f, mut weight) = (0.0, 0.0, 1.0, 1.0 / period, 1.0);
    for o in 0..octaves {
        let n = 1.0 - ops::perlin(seed.wrapping_add(o as u64 * 0x51ED), x * f, z * f).abs().min(1.0);
        let r = n * n * weight;
        acc += r * amp;
        norm += amp;
        weight = (r * 1.6).clamp(0.0, 1.0);
        amp *= 0.5;
        f *= 2.1;
    }
    acc / norm
}

/// How much the land at a map point is plateau country (0..1), whatever its height.
pub fn plateau_region(seed: u64, x: f64, z: f64) -> f64 {
    smooth(0.12, 0.4, ops::fbm(seed ^ 0x9B71, x, z, PLATEAU_PERIOD, 2))
}

/// Arid country's rise over the ground `g` at a point: tables in two tiers with flat tops and sheer risers, their
/// edges ragged, outliers broken off them standing as buttes, talus at their feet; fins along the joints in places.
/// `amount` (0..1) is how much the place is arid country: the less, the fewer tables.
fn mesa(seed: u64, x: f64, z: f64, g: f64, amount: f64) -> f64 {
    // ragged edges: the tables' outline warped at two scales
    let wx = x + 70.0 * ops::fbm(seed ^ 0xA21, x, z, 400.0, 2) + 12.0 * ops::fbm(seed ^ 0xA22, x, z, 60.0, 1);
    let wz = z + 70.0 * ops::fbm(seed ^ 0xA23, x, z, 400.0, 2) + 12.0 * ops::fbm(seed ^ 0xA24, x, z, 60.0, 1);
    // broad tables, and about their edges smaller outliers (buttes) and bays, where the finer part tips the field
    // over an edge; well inside a table it has no say, so the tops have no pits
    let scarce = 0.6 * (1.0 - amount);
    let broad = 0.65 * ops::fbm(seed ^ 0xA25, wx, wz, 1300.0, 3);
    let n = broad + 0.35 * ops::fbm(seed ^ 0xA26, wx, wz, 240.0, 2) * (1.0 - smooth(0.1, 0.3, broad - scarce));
    let edge = |at: f64| smooth(at + scarce, at + scarce + 0.02, n);
    let (one, two) = (edge(0.06), edge(0.3));
    let rise = MESA.0 * (1.0 + 0.3 * ops::fbm(seed ^ 0xA27, x, z, 3000.0, 1));
    let raised = g + rise * one + MESA.1 * two;
    // flat tops: on a table the height steps at absolute levels a few blocks apart, so the cap rock lies level
    // across the ground's gentle rolls, a low ledge where it crosses a level
    let k = raised / BENCH;
    let stepped = BENCH * (k.floor() + smooth(0.85, 1.0, k.fract()));
    let mut d = raised - g + (stepped - raised) * one;
    // talus at the foot of the risers
    d += rise * 0.3 * smooth(scarce - 0.08, scarce + 0.06, n) * (1.0 - one);
    // fins: in some districts, thin ridges along the joints (one direction across a district) by the tables' feet
    let district = smooth(0.25, 0.45, ops::fbm(seed ^ 0xA28, x, z, 2500.0, 2));
    if district > 0.0 {
        let a = joint_angle(seed);
        let (u, v) = (x * a.cos() + z * a.sin(), -x * a.sin() + z * a.cos());
        // joints JOINT blocks apart, wandering a little; each fin a few blocks thick, sheer-sided and flat-topped,
        // broken into lengths along the joint
        let w = v / JOINT + 0.25 * ops::fbm(seed ^ 0xA2A, x, z, 300.0, 2);
        let joint = w.floor();
        let across = (w - joint - 0.5).abs() * JOINT;
        let thick = 2.5 + 2.0 * (0.5 + 0.5 * ops::perlin(seed ^ 0xA2B, u / 70.0, joint * 7.3));
        let whole = smooth(-0.15, 0.05, ops::perlin(seed ^ 0xA2C, u / 110.0, joint * 3.1));
        let tall = FIN * (0.75 + 0.5 * (0.5 + 0.5 * ops::perlin(seed ^ 0xA2D, u / 200.0, joint * 5.7)));
        let fin = smooth(thick + 1.0, thick - 0.5, across) * whole;
        let foot = smooth(scarce - 0.1, scarce, n) * (1.0 - edge(0.04));
        d = d.max(tall * fin * smooth(0.0, 0.5, district * foot));
    }
    d
}

/// The direction fins run in (radians from the map's x axis): one joint set for the world, since an angle that varied
/// over the map would, turning about the origin, shear the fins far from it.
pub fn joint_angle(seed: u64) -> f64 {
    std::f64::consts::PI * (ops::mix(&[seed, 0xA29]) >> 11) as f64 / (1u64 << 53) as f64
}

/// Savanna's rise at a point: inselbergs (big domes of bare rock, steep-sided and rounded over) standing alone on
/// the plain, kopjes (small heaps of boulders), and boulders strewn about their feet.
/// `amount` (0..1) is how much the place is savanna: the less, the fewer domes.
fn domes(seed: u64, x: f64, z: f64, amount: f64) -> f64 {
    let (berg, near_berg) = bergs(seed ^ 0xB10, x, z, BERG_CELL, 0.45 * amount, BERG_RADIUS, INSELBERG);
    let (kop, near_kop) = bergs(seed ^ 0xB20, x, z, KOPJE_CELL, 0.4 * amount, KOPJE_RADIUS, KOPJE);
    // a kopje is a pile of boulders, its top broken into knobs
    let knobs = smooth(0.0, 0.5, ops::fbm(seed ^ 0xB04, x, z, 6.0, 2));
    let kop = kop * (0.65 + 0.5 * knobs);
    // boulders strewn about the feet of both
    let strewn = 2.5 * smooth(0.3, 0.6, ops::fbm(seed ^ 0xB05, x, z, 5.0, 1)) * near_berg.max(near_kop);
    berg.max(kop).max(strewn)
}

/// Rock domes sited one or none to a cell (`cell` blocks): the rise at a point, and how near it is to one (1 at its
/// foot, 0 a third of its radius out). `radius` and `height` are each the (least, most).
fn bergs(seed: u64, x: f64, z: f64, cell: f64, chance: f64, radius: (f64, f64), height: (f64, f64)) -> (f64, f64) {
    let (mut rise, mut near) = (0.0f64, 0.0f64);
    let (ci, cj) = ((x / cell).floor() as i64, (z / cell).floor() as i64);
    for cj in cj - 1..=cj + 1 {
        for ci in ci - 1..=ci + 1 {
            let mut rng = ops::Rng::new(ops::mix(&[seed, ci as u64, cj as u64]));
            if rng.f64() > chance {
                continue;
            }
            let cx = (ci as f64 + rng.uniform(0.2, 0.8)) * cell;
            let cz = (cj as f64 + rng.uniform(0.2, 0.8)) * cell;
            // most small, a few great
            let size = rng.f64().powi(2);
            let r = radius.0 + (radius.1 - radius.0) * size;
            let h = (height.0 + (height.1 - height.0) * size) * rng.uniform(0.8, 1.15);
            // elongated along one way, the outline lobed
            let (a, long) = (rng.uniform(0.0, std::f64::consts::PI), rng.uniform(1.0, 1.7));
            let (dx, dz) = (x - cx, z - cz);
            let (u, v) = (dx * a.cos() + dz * a.sin(), -dx * a.sin() + dz * a.cos());
            let lobes = 1.0 + 0.22 * ops::fbm(seed ^ 0xB30, x, z, r * 0.7, 2);
            let d = ((u / long).powi(2) + v * v).sqrt() / r * lobes;
            if d < 1.0 {
                // a sugarloaf: sheer at the foot, rounding over towards the top
                rise = rise.max(h * (1.0 - d.powf(2.2)).sqrt());
            }
            near = near.max(1.0 - smooth(1.0, 1.35, d));
        }
    }
    (rise, near)
}

/// How cliffed the coast is at a map point (0 a beach, 1 cliffs), away from rivers.
pub fn cliffed(seed: u64, x: f64, z: f64) -> f64 {
    smooth(0.0, 0.35, ops::fbm(seed ^ 0xC058, x, z, 5000.0, 2))
}

/// How much a climate is arid country (hot and dry: tables, buttes, fins), 0..1.
/// The game's hot band (desert, badlands) starts at 0.55, whatever the humidity.
pub fn arid(temperature: f64) -> f64 {
    smooth(0.48, 0.6, temperature)
}

/// How much a climate is savanna (warm and dry: inselbergs and kopjes), 0..1, less where it turns arid.
pub fn savanna(temperature: f64, humidity: f64) -> f64 {
    // the warm band (0.2..0.55) is savanna in its two driest humidity bands (under -0.1)
    smooth(0.14, 0.26, temperature) * (1.0 - smooth(-0.16, -0.04, humidity)) * (1.0 - arid(temperature))
}

/// The ground's height above sea level at a world point (x z, the map's own coordinates), from the map's smooth
/// height `h` (blocks above sea level) and the climate there. `quiet` is 0 at a river or lake, 1 well away from them.
pub fn shape(seed: u64, x: f64, z: f64, h: f64, quiet: f64, temperature: f64, humidity: f64) -> f64 {
    let quiet = quiet.clamp(0.0, 1.0);
    let mut g = h;

    // ---- mountains
    let m = smooth(MOUNTAIN.0, MOUNTAIN.1, h) * quiet;
    if m > 0.0 {
        let wx = x + 160.0 * ops::fbm(seed ^ 0x3A11, x, z, 600.0, 2);
        let wz = z + 160.0 * ops::fbm(seed ^ 0x3A12, x, z, 600.0, 2);
        // sharp ridges: arêtes and horns where they meet, broad valleys between
        let r = ridged(seed ^ 0x3A13, wx, wz, RIDGE_PERIOD, 6).powf(1.6);
        // crags on the upper slopes
        let crag = ridged(seed ^ 0x3A14, x, z, 160.0, 3);
        // the ridges about the map's height, the valleys well below it: the higher the ground, the more is cut
        let lift = 0.62 + 0.38 * smooth(MOUNTAIN.1 - 30.0, MOUNTAIN.1 + 60.0, h);
        g += RELIEF * m * (r - lift) + 22.0 * m * r * (crag - 0.5);
    }

    // ---- plateaus
    let (p0, p1, p2, p3) = PLATEAU_HEIGHTS;
    let region = plateau_region(seed, x, z);
    let p = region * smooth(p0, p1, g) * (1.0 - smooth(p2, p3, g)) * quiet;
    if p > 0.0 {
        // the benches' edges wander: the height stepped is the ground with a broad roll of its own
        let rolled = g + 22.0 * ops::fbm(seed ^ 0x9B72, x, z, 450.0, 3);
        let step = STEP * (1.0 + 0.4 * ops::fbm(seed ^ 0x9B73, x, z, 2500.0, 1));
        let k = rolled / step;
        let stepped = step * (k.floor() + smooth(0.78, 1.0, k.fract()));
        g += (stepped - rolled) * p;
    }

    // ---- arid country and savanna, on land clear of the shore and the mountains
    // (where the climate or the ground only half suits them they grow fewer, not lower)
    let inland = smooth(1.0, 6.0, g) * quiet * (1.0 - m);
    let arid = arid(temperature) * inland;
    if arid > 0.0 {
        g += smooth(0.0, 0.2, arid) * mesa(seed, x, z, g, arid);
    }
    let savanna = savanna(temperature, humidity) * inland;
    if savanna > 0.0 {
        g += smooth(0.0, 0.2, savanna) * domes(seed, x, z, savanna);
    }

    // ---- coasts
    let near = 1.0 - smooth(SHORE_BAND.0, SHORE_BAND.1, g.abs());
    if near > 0.0 {
        // coves and headlands
        let shore = g + 8.0 * ops::fbm(seed ^ 0xC057, x, z, 240.0, 3) * near * quiet.max(0.3);
        let cliffed = cliffed(seed, x, z) * quiet;
        let cliff = CLIFF.0 + (CLIFF.1 - CLIFF.0) * (0.5 + 0.5 * ops::fbm(seed ^ 0xC059, x, z, 1600.0, 2));
        // the map's shore is gentle (a few blocks a hundred), so a cliffed coast's sea deepens fast off it and its
        // cliff stands in the water: the face from under the sea up to the top within a block of shore height
        let sea = if shore < 0.0 { shore * (1.0 + 3.0 * cliffed) } else { shore };
        let mut c = sea + cliffed * cliff * smooth(-0.15, 0.25, shore);
        // sea stacks: islets of the cliff off a cliffed shore, in shallow water
        if (-14.0..0.0).contains(&shore) && cliffed > 0.0 {
            let blob = smooth(0.38, 0.5, ops::fbm(seed ^ 0xC05A, x, z, 55.0, 2));
            let off = smooth(-14.0, -4.0, shore) * (1.0 - smooth(-1.5, 0.0, shore));
            let stack = blob * off * cliffed * smooth(0.1, 0.4, ops::fbm(seed ^ 0xC05B, x, z, 900.0, 1));
            c = c + (cliff * 0.85 - c) * stack;
        }
        g = g + (c - g) * near;
    }

    // ---- the summits round off under the build limit
    let y = 63.0 + g;
    if y > SOFT_TOP {
        g = SOFT_TOP + SOFT_SPAN * ((y - SOFT_TOP) / SOFT_SPAN).tanh() - 63.0;
    }
    g
}
