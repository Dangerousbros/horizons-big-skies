//! The climate at a column: the map's climate zones, broken into biomes.
//!
//! The map (tile.rs) sets the climate zones from the continents, the mountains and the wind, a few km across and
//! more. Its cells are 250 blocks, too coarse to give a biome its shape, and read alone they give biomes 5 to 25 km
//! across with straight edges where the zones follow the cells. Here, at each column:
//!
//! - the map's temperature and humidity are read through a domain warp (to about 500 blocks), so no zone's edge runs
//!   straight for long;
//! - noise about one of vanilla's bands wide (peak to peak), at 400 to 2,000 blocks, moves temperature, humidity and
//!   weirdness, so vanilla's biome list picks biomes a few hundred to 1,500 blocks across within each zone;
//! - the lie of the land moves humidity: drier on slopes falling away downwind (east, the map's wind is westerly),
//!   wetter in hollows and valley floors;
//! - a lasting river's water is vanilla's river biome (weirdness 0) with only a few blocks' fringe, and through dry
//!   country it has a riparian strip of wetter (and, in the hot band, milder) climate with a ragged edge.

use super::{
    ops, smooth,
    tile::{CELL, N, Tile},
    Column,
};

/// The domain warp of the temperature and humidity lookups: blocks, and its largest features' size.
const WARP: f64 = 500.0;
const WARP_PERIOD: f64 = 2500.0;
/// The mosaic: how far noise moves each value (times noise of about -0.7..0.7), and its largest features (blocks;
/// two more octaves halve them). Vanilla's temperature bands are about 0.3 to 0.35 wide, humidity's 0.2 to 0.25,
/// weirdness's 0.15 to 0.2 (its sign picks a biome's variant: plains or sunflower plains, forest or flower forest).
const TEMPERATURE: f64 = 0.45;
const TEMPERATURE_PERIOD: f64 = 1800.0;
const HUMIDITY: f64 = 0.34;
const HUMIDITY_PERIOD: f64 = 1500.0;
const WEIRDNESS: f64 = 0.55;
const WEIRDNESS_PERIOD: f64 = 1200.0;
/// Away from water weirdness stays at least this far from 0: vanilla's valley slice (under 0.05 either side) is its
/// river biome. (The map holds its cells this far from 0 too, but read between two cells of opposite sign it passed
/// through 0, laying a strip of river biome a cell wide across dry land wherever weirdness changed sign.)
const WEIRD_MIN: f64 = 0.06;
/// A lake's water is vanilla's river biome (weirdness 0), eased in over LAKE_FRINGE of lakeness (the share of the
/// four cells about a column that are lake: about 10 blocks) outside its shore.
const LAKE_FRINGE: f64 = 0.04;
/// Erosion: a little noise, so its contours (peaks and groves against forest, on the mountains' flanks) do not run
/// straight down a long slope. Small, as vanilla's terrain splines (factor, jaggedness) read erosion too.
const EROSION: f64 = 0.15;
const EROSION_PERIOD: f64 = 900.0;
/// Lee slopes: humidity falls by up to LEE where the map's ground falls eastward, fully at LEE_SLOPE (rise over run).
const LEE: f64 = 0.15;
const LEE_SLOPE: f64 = 0.04;
/// Hollows and valley floors: humidity rises by up to HOLLOW where the ground lies HOLLOW_DEPTH blocks below the ground
/// HOLLOW_RING cells (a km) about it.
const HOLLOW: f64 = 0.12;
const HOLLOW_DEPTH: f64 = 20.0;
const HOLLOW_RING: f64 = 4.0;
/// Vanilla's river biome (weirdness 0) on a lasting river's water and VALLEY_IN blocks past it, eased back to the
/// land's weirdness by VALLEY_OUT.
const VALLEY_IN: f64 = 2.0;
const VALLEY_OUT: f64 = 8.0;
/// The riparian strip along a lasting river: RIPARIAN blocks wide each side past the water at vanilla's river
/// threshold, RIPARIAN_GROWTH more each time its flow doubles, to RIPARIAN_MAX; its edge ragged by RIPARIAN_RAGGED of
/// its width. In it humidity is at least RIPARIAN_HUMIDITY (vanilla's middle band: forest, not plains or savanna) and
/// temperature at most RIPARIAN_TEMPERATURE (the warm band: gallery forest, not desert), and where it is more than
/// RIPARIAN_BASE strip weirdness is below 0 (vanilla's base biome there, forest, not its variant, plains).
const RIPARIAN: f64 = 40.0;
const RIPARIAN_GROWTH: f64 = 22.0;
const RIPARIAN_MAX: f64 = 150.0;
const RIPARIAN_RAGGED: f64 = 0.4;
const RIPARIAN_HUMIDITY: f64 = 0.0;
const RIPARIAN_TEMPERATURE: f64 = 0.45;
const RIPARIAN_BASE: f64 = 0.6;

/// Temperature, humidity, weirdness and erosion at the map point (px, pz), cell (mi, mj) of `tile`: the map's zones
/// with the mosaic laid over them, before any river.
pub fn mosaic(seed: u64, tile: &Tile, px: f64, pz: f64, mi: f64, mj: f64) -> [f64; 4] {
    let s = seed;
    let (wi, wj) = (
        mi + WARP / CELL * fbm(s ^ 0xC1A1, px, pz, WARP_PERIOD, 3),
        mj + WARP / CELL * fbm(s ^ 0xC1A2, px, pz, WARP_PERIOD, 3),
    );
    let at = |g: &[f32], i: f64, j: f64| ops::bilinear(g, N, i, j);
    let t = at(&tile.temperature, wi, wj) + TEMPERATURE * fbm(s ^ 0xC1A3, px, pz, TEMPERATURE_PERIOD, 3);
    let mut h = at(&tile.humidity, wi, wj) + HUMIDITY * fbm(s ^ 0xC1A4, px, pz, HUMIDITY_PERIOD, 3);
    // the lie of the land, on land
    let ground = at(&tile.height, mi, mj);
    let land = smooth(0.0, 3.0, ground);
    if land > 0.0 {
        let east = (at(&tile.height, mi, mj + 1.0) - at(&tile.height, mi, mj - 1.0)) / (2.0 * CELL);
        let r = HOLLOW_RING;
        let around = 0.25
            * (at(&tile.height, mi - r, mj)
                + at(&tile.height, mi + r, mj)
                + at(&tile.height, mi, mj - r)
                + at(&tile.height, mi, mj + r));
        h += land * (HOLLOW * smooth(0.0, HOLLOW_DEPTH, around - ground) - LEE * smooth(0.0, LEE_SLOPE, -east));
    }
    // weirdness unwarped, kept off 0 (a lake's water is brought to 0 by `lake`, where its shore is known)
    let w = at(&tile.weirdness, mi, mj) + WEIRDNESS * fbm(s ^ 0xC1A5, px, pz, WEIRDNESS_PERIOD, 3);
    let w = if w < 0.0 { w.min(-WEIRD_MIN) } else { w.max(WEIRD_MIN) };
    let e = at(&tile.erosion, mi, mj) + EROSION * fbm(s ^ 0xC1A7, px, pz, EROSION_PERIOD, 2);
    [t.clamp(-1.0, 1.0), h.clamp(-1.0, 1.0), w.clamp(-1.0, 1.0), e.clamp(-1.0, 1.0)]
}

/// Gradient noise (about -1..1) like `ops::perlin`, its gradients from a table of 16 directions rather than a cosine
/// and sine at each corner: the mosaic reads 17 octaves a column, and this is several times cheaper.
fn gradient(seed: u64, x: f64, z: f64) -> f64 {
    const DIRS: [(f64, f64); 16] = {
        let mut d = [(0.0, 0.0); 16];
        // cos and sin of k * 22.5 degrees
        let c = [1.0, 0.9238795, 0.70710677, 0.38268343, 0.0, -0.38268343, -0.70710677, -0.9238795];
        let mut k = 0;
        while k < 16 {
            let (a, b) = (k % 16, (k + 12) % 16);
            let cos = if a < 8 { c[a] } else { -c[a - 8] };
            let sin = if b < 8 { c[b] } else { -c[b - 8] };
            d[k] = (cos, sin);
            k += 1;
        }
        d
    };
    let (xf, zf) = (x.floor(), z.floor());
    let (xi, zi) = (xf as i64, zf as i64);
    let (fx, fz) = (x - xf, z - zf);
    let grad = |i: i64, k: i64, dx: f64, dz: f64| {
        let (gx, gz) = DIRS[(ops::mix(&[seed, i as u64, k as u64]) >> 60) as usize];
        gx * dx + gz * dz
    };
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (fade(fx), fade(fz));
    let g00 = grad(xi, zi, fx, fz);
    let a = g00 + u * (grad(xi + 1, zi, fx - 1.0, fz) - g00);
    let g01 = grad(xi, zi + 1, fx, fz - 1.0);
    let b = g01 + u * (grad(xi + 1, zi + 1, fx - 1.0, fz - 1.0) - g01);
    (a + v * (b - a)) * 1.414
}

/// Octaves of `gradient`, features about `period` across (as `ops::fbm`).
fn fbm(seed: u64, x: f64, z: f64, period: f64, octaves: u32) -> f64 {
    let (mut amp, mut norm, mut acc, mut f) = (1.0, 0.0, 0.0, 1.0 / period);
    for o in 0..octaves {
        acc += amp * gradient(seed.wrapping_add(u64::from(o) * 0x9E37), x * f, z * f);
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    acc / norm
}

/// A lake's part in a column's climate: vanilla's river biome on its water (`lakeness` at its `shore` or more) and a
/// few blocks out.
pub fn lake(c: &mut Column, lakeness: f64, shore: f64) {
    if lakeness > 0.0 {
        c.weirdness = (f64::from(c.weirdness) * (1.0 - smooth(shore - LAKE_FRINGE, shore, lakeness))) as f32;
    }
}
/// How much a column `off` blocks out from a lasting river's water (under 0 in it) is the river's valley (vanilla's
/// river biome), 0..1.
pub fn valley(off: f64) -> f64 {
    1.0 - smooth(VALLEY_IN, VALLEY_OUT, off)
}

/// How much a column `off` blocks out from a lasting river's water, at the map point (px, pz), is in its riparian
/// strip, 0..1.
pub fn riparian(seed: u64, px: f64, pz: f64, off: f64, flow: f32) -> f64 {
    let doublings = (f64::from(flow) / super::tile::RIVER).max(1.0).log2();
    let width = (RIPARIAN + RIPARIAN_GROWTH * doublings).min(RIPARIAN_MAX);
    if off > width * (1.0 + RIPARIAN_RAGGED) {
        return 0.0;
    }
    let width = width * (1.0 + RIPARIAN_RAGGED * fbm(seed ^ 0xC1A6, px, pz, 160.0, 2));
    1.0 - smooth(0.6 * width, width, off)
}

/// The rivers' part in a column's climate: the river biome on the water (`valley`), the riparian strip (`strip`).
pub fn rivers(c: &mut Column, valley: f64, strip: f64) {
    c.weirdness = (f64::from(c.weirdness) * (1.0 - valley)) as f32;
    if strip > 0.0 {
        if strip > RIPARIAN_BASE && valley < 1.0 {
            c.weirdness = -c.weirdness.abs();
        }
        let (t, h) = (f64::from(c.temperature), f64::from(c.humidity));
        c.humidity = (h + (h.max(RIPARIAN_HUMIDITY) - h) * strip) as f32;
        c.temperature = (t + (t.min(RIPARIAN_TEMPERATURE) - t) * strip) as f32;
    }
}

/// The sea's humidity near land, made the land's: vanilla's ocean biomes do not read humidity, but the warped lookup
/// in `mosaic` reads the sea's values onto land near the coast. Out to `cells` from land each sea cell takes the mean
/// of its neighbours already filled.
pub fn spread_to_sea(values: &mut [f32], land: &[bool], n: usize, cells: usize) {
    let mut filled = land.to_vec();
    for _ in 0..cells {
        let mut next = filled.clone();
        let mut out = values.to_vec();
        for i in 0..n {
            for j in 0..n {
                let c = i * n + j;
                if filled[c] {
                    continue;
                }
                let (mut sum, mut k) = (0.0f32, 0.0f32);
                for (di, dj) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                    let (a, b) = (i as i64 + di, j as i64 + dj);
                    if a >= 0 && b >= 0 && a < n as i64 && b < n as i64 && filled[a as usize * n + b as usize] {
                        sum += values[a as usize * n + b as usize];
                        k += 1.0;
                    }
                }
                if k > 0.0 {
                    out[c] = sum / k;
                    next[c] = true;
                }
            }
        }
        values.copy_from_slice(&out);
        filled = next;
    }
}
