//! Landforms the map's cells (250 blocks) are too coarse for, laid over its smooth height at each column:
//!
//! - mountains: the high ground carved into ridges, summits and the deep valleys between them (ridged noise),
//!   mostly cut down rather than built up, so the summits stay under the build limit;
//! - plateaus: in broad regions of the middle heights, the ground stepped into benches with steep risers;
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

/// How cliffed the coast is at a map point (0 a beach, 1 cliffs), away from rivers.
pub fn cliffed(seed: u64, x: f64, z: f64) -> f64 {
    smooth(0.0, 0.35, ops::fbm(seed ^ 0xC058, x, z, 5000.0, 2))
}

/// The ground's height above sea level at a world point (x z, the map's own coordinates), from the map's smooth
/// height `h` (blocks above sea level). `quiet` is 0 at a river or lake, 1 well away from them.
pub fn shape(seed: u64, x: f64, z: f64, h: f64, quiet: f64) -> f64 {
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
