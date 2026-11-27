//! The climate at a column: the map's climate zones, broken into biomes.
//!
//! The map (tile.rs) sets the climate zones: temperature by latitude (cold to warm over 12 km, evenly), milder by the
//! sea, in districts a few km across and colder with height (a band each 60 blocks or so, so a warm coast has
//! temperate uplands and a cold one frozen tops within a km or so), and rain from a westerly wind with rain shadows
//! behind the massifs. Its cells are 32 blocks; here, at each column:
//!
//! - the map's temperature and humidity are read through a domain warp (to about 180 blocks), so no zone's edge runs
//!   straight for long;
//! - noise at 300 to 700 blocks moves temperature (by under one of vanilla's bands: its zones come from the map's
//!   fields), humidity and weirdness, so vanilla's biome list picks biomes a few hundred blocks across within each
//!   zone;
//! - the lie of the land moves humidity: drier on slopes falling away downwind (east, the map's wind is westerly),
//!   wetter in hollows and valley floors.

use super::{
    ops, smooth,
    tile::{CELL, N, Tile},
};

/// The domain warp of the temperature and humidity lookups: blocks, and its largest features' size.
const WARP: f64 = 180.0;
const WARP_PERIOD: f64 = 900.0;
/// The mosaic: how far noise moves each value (times noise of about -0.7..0.7), and its largest features (blocks;
/// two more octaves halve them). Vanilla's temperature bands are about 0.3 to 0.35 wide, humidity's 0.2 to 0.25,
/// weirdness's 0.15 to 0.2 (its sign picks a biome's variant: plains or sunflower plains, forest or flower forest).
const TEMPERATURE: f64 = 0.15;
const TEMPERATURE_PERIOD: f64 = 700.0;
const HUMIDITY: f64 = 0.2;
const HUMIDITY_PERIOD: f64 = 600.0;
const WEIRDNESS: f64 = 0.55;
const WEIRDNESS_PERIOD: f64 = 500.0;
/// Away from water weirdness stays at least this far from 0: vanilla's valley slice (under 0.05 either side) is its
/// river biome. (The map holds its cells this far from 0 too, but read between two cells of opposite sign it passed
/// through 0, laying a strip of river biome a cell wide across dry land wherever weirdness changed sign.)
const WEIRD_MIN: f64 = 0.06;
/// Erosion: a little noise, so its contours (peaks and groves against forest, on the mountains' flanks) do not run
/// straight down a long slope. Small, as vanilla's terrain splines (factor, jaggedness) read erosion too.
const EROSION: f64 = 0.15;
const EROSION_PERIOD: f64 = 400.0;
/// The arid country's climate (after playtest 6): the map's temperature and humidity through the same warp, but with
/// only a slow noise (DRY.2 blocks, moving them by DRY.0 and DRY.1) and not the mosaic's few-hundred-block one, so a
/// desert is one broad country with a dry fringe about it, not a scatter of patches wherever the mosaic dips.
const DRY: (f64, f64, f64) = (0.05, 0.08, 2400.0);
/// The arid country's humidity read through a warp of its own (DRY_WARP blocks, its largest features DRY_WARP.1) and
/// moved by a middle noise (DRY_MID.0 at DRY_MID.1 blocks): the map's humidity is its rain smoothed over a few hundred
/// blocks, round about each range, and its contour around a lone massif had drawn the arid country's edge as a near
/// perfect circle (after playtest 6). Broad enough still to keep a desert one country.
const DRY_WARP: (f64, f64) = (420.0, 1500.0);
const DRY_MID: (f64, f64) = (0.07, 650.0);
/// Lee slopes: humidity falls by up to LEE where the map's ground falls eastward, fully at LEE_SLOPE (rise over run).
const LEE: f64 = 0.15;
const LEE_SLOPE: f64 = 0.15;
/// Hollows and valley floors: humidity rises by up to HOLLOW where the ground lies HOLLOW_DEPTH blocks below the ground
/// HOLLOW_RING cells (about 200 blocks) about it.
const HOLLOW: f64 = 0.12;
const HOLLOW_DEPTH: f64 = 40.0;
const HOLLOW_RING: f64 = 6.0;
/// Temperature, humidity, weirdness and erosion at the map point (px, pz), cell (mi, mj) of `tile`: the map's zones
/// with the mosaic laid over them, before any river; and the arid country's temperature and humidity (DRY).
pub fn mosaic(seed: u64, tile: &Tile, px: f64, pz: f64, mi: f64, mj: f64) -> [f64; 6] {
    let s = seed;
    let (wi, wj) = (
        mi + WARP / CELL * fbm(s ^ 0xC1A1, px, pz, WARP_PERIOD, 3),
        mj + WARP / CELL * fbm(s ^ 0xC1A2, px, pz, WARP_PERIOD, 3),
    );
    let at = |g: &[f32], i: f64, j: f64| ops::bilinear(g, N, i, j);
    let (map_t, map_h) = (at(&tile.temperature, wi, wj), at(&tile.humidity, wi, wj));
    let t = map_t + TEMPERATURE * fbm(s ^ 0xC1A3, px, pz, TEMPERATURE_PERIOD, 3);
    let mut h = map_h + HUMIDITY * fbm(s ^ 0xC1A4, px, pz, HUMIDITY_PERIOD, 3);
    let dry_t = map_t + DRY.0 * fbm(s ^ 0xC1A8, px, pz, DRY.2, 2);
    let (hi, hj) = (
        wi + DRY_WARP.0 / CELL * fbm(s ^ 0xC1AD, px, pz, DRY_WARP.1, 3),
        wj + DRY_WARP.0 / CELL * fbm(s ^ 0xC1AE, px, pz, DRY_WARP.1, 3),
    );
    let mut dry_h = at(&tile.humidity, hi, hj) + DRY.1 * fbm(s ^ 0xC1A9, px, pz, DRY.2, 2)
        + DRY_MID.0 * fbm(s ^ 0xC1AC, px, pz, DRY_MID.1, 3);
    // the lie of the land, on land
    let ground = at(&tile.height, mi, mj);
    let land = smooth(0.0, 3.0, ground);
    if land > 0.0 {
        // (the fall of the land over a few hundred blocks: a range's lee, not each ridge's)
        let east = (at(&tile.height, mi, mj + 4.0) - at(&tile.height, mi, mj - 4.0)) / (8.0 * CELL);
        let r = HOLLOW_RING;
        let around = 0.25
            * (at(&tile.height, mi - r, mj)
                + at(&tile.height, mi + r, mj)
                + at(&tile.height, mi, mj - r)
                + at(&tile.height, mi, mj + r));
        let lee = LEE * smooth(0.0, LEE_SLOPE, -east);
        h += land * (HOLLOW * smooth(0.0, HOLLOW_DEPTH, around - ground) - lee);
        dry_h -= land * lee;
    }
    // weirdness unwarped, kept off 0 (a lake's water is brought to 0 by `lake`, where its shore is known)
    let w = at(&tile.weirdness, mi, mj) + WEIRDNESS * fbm(s ^ 0xC1A5, px, pz, WEIRDNESS_PERIOD, 3);
    let w = if w < 0.0 { w.min(-WEIRD_MIN) } else { w.max(WEIRD_MIN) };
    let e = at(&tile.erosion, mi, mj) + EROSION * fbm(s ^ 0xC1A7, px, pz, EROSION_PERIOD, 2);
    [t.clamp(-1.0, 1.0), h.clamp(-1.0, 1.0), w.clamp(-1.0, 1.0), e.clamp(-1.0, 1.0), dry_t.clamp(-1.0, 1.0), dry_h.clamp(-1.0, 1.0)]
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
