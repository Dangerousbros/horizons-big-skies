//! The land under the sky, from the pack's terrain mod (Ranges, docs/modpack-synergy.md), on the native build only:
//! Big Skies' `[api]` package puts what Ranges' map says into the SDK (`world::with_land`), and here it becomes the
//! weather's:
//!
//! - the climate grid's cells near the player take the land's own air (its temperature at sea level, its wetness with
//!   the rain shadows in it, its sea), and its ground: the high ground lifts the air on a windward slope into cloud
//!   and rain, and dries it in the lee; the snow line sets the freezing level; the arid country stays clear;
//! - a grid of the valley floors round the player (128-block cells): the morning fog lies on the floors, however
//!   high, as deep as each valley is; a low mist fills the deep troughs and fjords on damp days; sea fog lies over a
//!   cold sea and its shore;
//! - the geothermal vents' steam (and a geyser's eruption) for the shader's plumes, and the map's waterfalls for the
//!   falls' spray beyond the blocks the mod reads.
//!
//! Without the land (the fork, or a world that isn't Ranges'), none of this is drawn and the weather is the biomes'.

use crate::falls::Fall;
use crate::noise::smooth;
use crate::sim;
use horizon_mod_sdk::world::{LandAsk, LandCell, LandGrid, LandVent};

/// The valley floors' grid: its cells (blocks), cells a side (8 km across), and the lattice each is read on.
pub const FLOOR_CELL: i32 = 128;
pub const FLOOR_N: usize = 64;
const FLOOR_LATTICE: i32 = 3;
/// The floors' grid is moved in steps this long (blocks), so it is read again only after a walk.
const FLOOR_SNAP: i32 = 1024;
/// How far round the player the climate's cells are the land's (blocks); further out they stay the biomes'.
const CLIMATE_REACH: f64 = 14_000.0;
const CLIMATE_LATTICE: i32 = 4;

/// Words in the shader's data: the floors (a head, then a word a cell) and the vents (a count and three spare, then
/// VENT_WORDS floats each).
pub const FLOORS_HEAD: usize = 8;
pub const FLOORS_WORDS: usize = FLOORS_HEAD + FLOOR_N * FLOOR_N;
pub const VENTS_MAX: usize = 16;
pub const VENT_WORDS: usize = 8;
pub const VENTS_WORDS: usize = 4 + VENTS_MAX * VENT_WORDS;
const _: () = assert!(FLOORS_WORDS == sim::FLOORS_WORDS && VENTS_WORDS == sim::VENTS_WORDS);
/// Vents further than this are not drawn (blocks).
const VENT_SEEN: f32 = 4500.0;

/// The climate's grid, as the land should be read for it: the same cells as the biomes' (`sim::Climate`).
pub fn climate_ask(origin: (f64, f64)) -> LandAsk {
    LandAsk {
        corner: [origin.0.round() as i32, origin.1.round() as i32],
        size: sim::CLIMATE_CELL as i32,
        n: sim::CLIMATE_N,
        lattice: CLIMATE_LATTICE,
        reach: CLIMATE_REACH,
    }
}

/// The floors' grid round the player.
pub fn floors_ask(px: f64, pz: f64) -> LandAsk {
    let half = FLOOR_CELL as f64 * FLOOR_N as f64 / 2.0;
    let snap = |v: f64| ((v - half) / FLOOR_SNAP as f64).round() as i32 * FLOOR_SNAP;
    LandAsk { corner: [snap(px), snap(pz)], size: FLOOR_CELL, n: FLOOR_N, lattice: FLOOR_LATTICE, reach: 1.0e9 }
}

/// The climate's cells with the land's where it has been read (it must be the same grid): true if any were.
pub fn apply_climate(c: &mut sim::Climate, g: &LandGrid) -> bool {
    let n = sim::CLIMATE_N;
    if c.cells.len() != n * n || g.n != n || g.size != sim::CLIMATE_CELL as i32 {
        return false;
    }
    if g.corner != [c.origin.0.round() as i32, c.origin.1.round() as i32] {
        return false;
    }
    c.land = vec![None; n * n];
    let mut any = false;
    for (k, cell) in g.cells.iter().enumerate() {
        let Some(l) = cell else { continue };
        any = true;
        // (the land's air is measured, not guessed from a biome's name: no smoothing of its own)
        c.cells[k] = [l.temperature.clamp(-1.0, 2.0), l.wetness.clamp(0.0, 1.0), l.sea.clamp(0.0, 1.0)];
        c.land[k] = Some(sim::Land { mean: l.mean, high: l.high, snow_line: l.snow_line, arid: l.arid });
    }
    any
}

fn cell_at(g: &LandGrid, i: i32, j: i32) -> Option<&LandCell> {
    if i < 0 || j < 0 || i >= g.n as i32 || j >= g.n as i32 {
        return None;
    }
    g.cells.get(j as usize * g.n + i as usize)?.as_ref()
}

/// One floor cell's word: its floor (y + 64, 12 bits; 0 for none), the fog's depth over it (blocks, 8 bits), how much
/// low mist it holds on a damp day (6 bits: deep troughs and fjords) and how much sea fog (6 bits: a cold sea and its
/// shore).
pub fn floor_word(floor: f32, depth: f32, mist: f32, sea: f32) -> u32 {
    let y = ((floor + 64.0).round().clamp(1.0, 4095.0)) as u32;
    let d = depth.round().clamp(0.0, 255.0) as u32;
    let q = |v: f32| (v.clamp(0.0, 1.0) * 63.0).round() as u32;
    y | d << 12 | q(mist) << 20 | q(sea) << 26
}

/// The floors' part of the shader's data: a head (corner x, z, cell size, cells a side, the sea fog's and the mist's
/// amounts now, the highest fog top and the lowest fog floor), then a word a cell (`floor_word`). Empty (cells 0)
/// without the land.
pub fn write_floors(out: &mut [u32], g: Option<&LandGrid>, sea_fog: f32, mist: f32) {
    out.fill(0);
    let Some(g) = g else { return };
    if g.n != FLOOR_N || out.len() < FLOORS_WORDS {
        return;
    }
    let n = g.n as i32;
    let (mut top_max, mut bot_min) = (f32::MIN, f32::MAX);
    for j in 0..n {
        for i in 0..n {
            let Some(c) = cell_at(g, i, j) else { continue };
            // the valley round the cell (about 900 blocks): its lowest floor and how high its sides stand (the
            // upper quartile of the cells' mean ground); the fog's top is level across the valley, the lowest floor
            // plus some of the valley's depth, so the fog fills the floor and laps up its sides
            let (mut lows, mut means, mut sea_near) = (f32::MAX, Vec::with_capacity(49), 0.0f32);
            for dj in -3..=3 {
                for di in -3..=3 {
                    if let Some(q) = cell_at(g, i + di, j + dj) {
                        lows = lows.min(q.low);
                        means.push(q.mean);
                        let r = ((di * di + dj * dj) as f32).sqrt();
                        if r <= 2.9 {
                            sea_near = sea_near.max(q.sea * (1.0 - 0.3 * r / 2.9));
                        }
                    }
                }
            }
            means.sort_by(f32::total_cmp);
            let sides = means[(means.len() * 3 / 4).min(means.len() - 1)];
            let depth = (sides - c.low).max(0.0);
            let top = lows + (0.45 * (sides - lows)).clamp(6.0, 60.0);
            let fog_depth = (top - c.low).max(0.0);
            // low mist in the deep troughs and fjords (more over their water)
            let mist_w = smooth(25.0, 70.0, depth) * (0.45 + 0.55 * (c.water * 4.0).min(1.0));
            // sea fog over a cold sea and the low shore beside it
            let cold = 1.0 - smooth(0.35, 0.8, c.temperature);
            let low_shore = 1.0 - smooth(75.0, 100.0, c.low);
            let sea_w = cold * c.sea.max(0.6 * sea_near * low_shore);
            let word = floor_word(c.low, fog_depth, mist_w, sea_w);
            out[FLOORS_HEAD + (j * n + i) as usize] = word;
            top_max = top_max.max(c.low + fog_depth.max(if sea_w > 0.0 { 35.0 } else { 0.0 }));
            bot_min = bot_min.min(c.low - 10.0);
        }
    }
    if top_max < bot_min {
        return;
    }
    out[0] = g.corner[0] as u32;
    out[1] = g.corner[1] as u32;
    out[2] = g.size as u32;
    out[3] = g.n as u32;
    out[4] = sea_fog.to_bits();
    out[5] = mist.to_bits();
    out[6] = top_max.to_bits();
    out[7] = bot_min.to_bits();
}

/// The vents' part of the shader's data: the nearest of them (within VENT_SEEN), each x, y, z, size, kind (0 spring,
/// 1 geyser, 2 steam vent, 3 fissure), how hard it plays, a seed, and the site's kind (0 Yellowstone, 1 Iceland,
/// 2 the Dead Sea).
pub fn write_vents(out: &mut [u32], vents: &[LandVent], player: (f64, f64)) {
    out.fill(0);
    if out.len() < VENTS_WORDS {
        return;
    }
    let d2 = |v: &LandVent| (v.x as f64 - player.0).powi(2) + (v.z as f64 - player.1).powi(2);
    let mut near: Vec<&LandVent> = vents.iter().filter(|v| d2(v) < (VENT_SEEN as f64).powi(2)).collect();
    near.sort_by(|a, b| d2(a).total_cmp(&d2(b)));
    near.truncate(VENTS_MAX);
    out[0] = near.len() as u32;
    for (k, v) in near.iter().enumerate() {
        let seed = ((v.x.floor() as i32).wrapping_mul(73_856_093) ^ (v.z.floor() as i32).wrapping_mul(19_349_663)) as u32 % 1000;
        let vals = [v.x, v.y, v.z, v.size, f32::from(v.kind), v.strength, seed as f32, f32::from(v.site)];
        for (i, x) in vals.iter().enumerate() {
            out[4 + k * VENT_WORDS + i] = x.to_bits();
        }
    }
}

/// The map's waterfalls as the falls' own, for their spray beyond the blocks read (falls.rs `write_with`).
pub fn map_falls(falls: &[horizon_mod_sdk::world::LandFall]) -> Vec<Fall> {
    falls.iter().map(|f| Fall { x: f.x, z: f.z, pool: f.y, drop: f.drop, width: f.width.max(1.0) }).collect()
}

/// The low mist's amount now (0..1): damp air over the player, more in rain and under a grey sky, blown away by a
/// wind. `humidity` 0..1, `precip` and `layered` the sky overhead, `wind` m/s.
pub fn mist_amount(humidity: f32, precip: f32, layered: f32, wind: f32) -> f32 {
    smooth(0.55, 0.85, humidity) * (0.3 + 0.7 * (precip * 2.0).max(layered).min(1.0)) * (1.0 - smooth(6.0, 14.0, wind)) * 0.8
}

/// Sea fog's amount now (0..1): on about a day in three of fair, clear or grey weather, thickest in the morning and
/// the evening, thinned by a breeze.
pub fn sea_fog_amount(day: u64, seed: u32, regime: sim::Regime, hour: f32, wind: f32) -> f32 {
    let foggy = matches!(regime, sim::Regime::Clear | sim::Regime::Fair | sim::Regime::Overcast);
    let roll = crate::noise::hash(seed ^ (day as u32).wrapping_mul(0x9E37_79B9) ^ 0x5EA_F06) as f32 / u32::MAX as f32;
    if !foggy || roll > 0.33 {
        return 0.0;
    }
    // (hour 0 is sunrise as the mod counts it, 0.5 sunset)
    let morning = 1.0 - smooth(0.05, 0.3, hour);
    let evening = smooth(0.42, 0.55, hour) * (1.0 - smooth(0.7, 0.85, hour));
    (0.45 + 0.55 * morning.max(evening)) * (1.0 - smooth(5.0, 12.0, wind)) * (0.6 + 1.2 * (0.33 - roll))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(f: impl Fn(i32, i32) -> LandCell) -> LandGrid {
        let n = FLOOR_N as i32;
        let cells = (0..n * n).map(|k| Some(f(k % n, k / n))).collect();
        LandGrid { corner: [-4096, -4096], size: FLOOR_CELL, n: FLOOR_N, cells }
    }

    #[test]
    fn a_floor_word_holds_its_parts() {
        let w = floor_word(140.0, 37.0, 0.5, 1.0);
        assert_eq!(w & 0xfff, 204);
        assert_eq!(w >> 12 & 0xff, 37);
        assert_eq!(w >> 20 & 63, 32);
        assert_eq!(w >> 26, 63);
    }

    #[test]
    fn fog_lies_deeper_in_a_deep_valley_than_on_a_plain() {
        // a trough running north-south down the middle, floor 140, walls 260; a plain elsewhere at 70
        let g = grid(|i, _| {
            let d = (i - 32).abs();
            let (low, mean) = if d <= 1 { (140.0, 150.0) } else if d < 8 { (260.0, 260.0) } else { (70.0, 72.0) };
            LandCell { low, mean, high: mean + 5.0, temperature: 0.7, wetness: 0.6, snow_line: 200.0, ..Default::default() }
        });
        let mut out = vec![0u32; FLOORS_WORDS];
        write_floors(&mut out, Some(&g), 0.0, 0.0);
        let at = |i: usize, j: usize| out[FLOORS_HEAD + j * FLOOR_N + i];
        let trough = at(32, 32);
        let plain = at(50, 32);
        assert_eq!(trough & 0xfff, 204, "the trough's floor, 140");
        assert!(trough >> 12 & 0xff >= 40, "deep fog in the trough: {}", trough >> 12 & 0xff);
        assert!(plain >> 12 & 0xff <= 8, "a thin layer on the plain: {}", plain >> 12 & 0xff);
        assert!(trough >> 20 & 63 > plain >> 20 & 63, "mist in the trough, not on the plain");
        assert!(f32::from_bits(out[6]) >= 180.0 && f32::from_bits(out[7]) <= 60.0);
    }

    #[test]
    fn sea_fog_needs_a_cold_sea() {
        let coast = |t: f32| {
            grid(move |i, _| {
                let sea = if i < 32 { 1.0 } else { 0.0 };
                LandCell { low: if sea > 0.0 { 63.0 } else { 70.0 }, mean: 70.0, high: 75.0, sea, temperature: t, snow_line: 200.0, ..Default::default() }
            })
        };
        for (t, fog) in [(0.2, true), (1.2, false)] {
            let mut out = vec![0u32; FLOORS_WORDS];
            write_floors(&mut out, Some(&coast(t)), 1.0, 0.0);
            let sea = out[FLOORS_HEAD + 32 * FLOOR_N + 20] >> 26;
            let shore = out[FLOORS_HEAD + 32 * FLOOR_N + 33] >> 26;
            assert_eq!(sea > 40, fog, "sea at temperature {t}: {sea}");
            assert_eq!(shore > 10, fog, "shore at temperature {t}: {shore}");
        }
    }

    #[test]
    fn the_nearest_vents_are_drawn() {
        let vents: Vec<LandVent> =
            (0..40).map(|k| LandVent { x: k as f32 * 200.0, y: 80.0, z: 0.0, kind: 1, size: 3.0, strength: 0.5, ..Default::default() }).collect();
        let mut out = vec![0u32; VENTS_WORDS];
        write_vents(&mut out, &vents, (0.0, 0.0));
        assert_eq!(out[0] as usize, VENTS_MAX);
        assert_eq!(f32::from_bits(out[4]), 0.0);
        assert_eq!(f32::from_bits(out[4 + (VENTS_MAX - 1) * VENT_WORDS]), (VENTS_MAX - 1) as f32 * 200.0);
        assert_eq!(f32::from_bits(out[4 + 5]), 0.5);
    }

    /// The sky over a range lying north-south across a westerly: a band of 2 km cells 300 high in the middle of a plain
    /// at 70, on a grey, damp day with no systems about. Returns (cover, base, precip, freezing level) of a column.
    fn sky_over_a_range(arid: bool) -> impl Fn(usize) -> (f32, f32, f32, f32) {
        let n = sim::CLIMATE_N;
        let mut sim = sim::Sim::new(11);
        sim.systems.clear();
        sim.regime_fix = Some(sim::Regime::Overcast);
        sim.wind_fix = Some((0.0, 8.0)); // blowing toward +x: from the west
        sim.convection = 0.5;
        let origin = (-(n as f64) * sim::CLIMATE_CELL / 2.0, -(n as f64) * sim::CLIMATE_CELL / 2.0);
        let wet = if arid { 0.05 } else { 0.85 };
        let mut c = sim::Climate { origin, cells: vec![[0.8, wet, 0.0]; n * n], land: Vec::new() };
        let ask = climate_ask(origin);
        let cells = (0..n * n)
            .map(|k| {
                let i = (k % n) as i32 - n as i32 / 2;
                let high = if (0..=1).contains(&i) { 300.0 } else { 70.0 };
                Some(LandCell { low: 65.0, mean: high - 10.0, high, temperature: 0.8, wetness: wet, snow_line: 230.0, arid: if arid { 1.0 } else { 0.0 }, ..Default::default() })
            })
            .collect();
        let g = LandGrid { corner: ask.corner, size: ask.size, n, cells };
        assert!(apply_climate(&mut c, &g));
        sim.climate = c;
        let mut words = vec![0u32; sim::DATA];
        let mut r = sim.raster_begin(0.0, 0.0);
        while !sim.raster_rows(&mut r, 16, 0.0, &mut words) {}
        let origin = r.origin;
        move |gi: usize| {
            // the grid cell gi along the row through the middle (x from the raster's corner)
            let k = (sim::G / 2 * sim::G + gi) * 4;
            let cov = (words[k] & 0xff) as f32 / 255.0;
            let precip = (words[k] >> 16 & 0xff) as f32 / 255.0;
            let base = (words[k + 1] & 0xffff) as f32;
            let freeze = (words[k + 3] & 0xffff) as f32 - 64.0;
            let _ = origin;
            (cov, base, precip, freeze)
        }
    }

    #[test]
    fn a_windward_slope_clouds_over_and_its_lee_clears() {
        let at = sky_over_a_range(false);
        // the raster's cells are 512 m from x -32768; the range's two climate cells run x 0 to 4096, its windward
        // slope rising from x -2048 (cells 60 to 63 of the raster), its lee falling past x 4096
        let x_to_cell = |x: f64| ((x + sim::G as f64 / 2.0 * sim::CELL as f64) / sim::CELL as f64) as usize;
        let windward = at(x_to_cell(-500.0));
        let lee = at(x_to_cell(6500.0));
        let plain = at(x_to_cell(-14000.0));
        assert!(windward.0 > plain.0 + 0.1, "windward {windward:?} vs plain {plain:?}");
        assert!(windward.0 > lee.0 + 0.15, "windward {windward:?} vs lee {lee:?}");
        assert!(windward.2 > lee.2, "rain on the windward side: {windward:?} vs lee {lee:?}");
        assert!(windward.1 < plain.1 - 200.0, "cloud down on the windward slopes: {windward:?} vs plain {plain:?}");
        // the freezing level follows the land's snow line (230), not the air's warmth (0.8 freezes about y 214 + shift)
        assert!((windward.3 - 205.0).abs() < 40.0, "freezing level {windward:?}");
    }

    #[test]
    fn the_arid_country_stays_clear() {
        let wet = sky_over_a_range(false);
        let dry = sky_over_a_range(true);
        let x = ((-14000.0 + sim::G as f64 / 2.0 * sim::CELL as f64) / sim::CELL as f64) as usize;
        assert!(dry(x).0 < 0.3 * wet(x).0 + 0.01, "arid {:?} vs green {:?}", dry(x), wet(x));
    }

    #[test]
    fn mist_and_sea_fog_follow_the_weather() {
        assert!(mist_amount(0.9, 0.5, 0.8, 2.0) > 0.5);
        assert!(mist_amount(0.3, 0.5, 0.8, 2.0) < 0.01, "dry air holds none");
        assert!(mist_amount(0.9, 0.5, 0.8, 16.0) < 0.01, "a gale blows it away");
        let days: Vec<f32> = (0..300).map(|d| sea_fog_amount(d, 7, sim::Regime::Fair, 0.1, 2.0)).collect();
        let foggy = days.iter().filter(|&&v| v > 0.0).count();
        assert!((60..140).contains(&foggy), "about a day in three: {foggy} of 300");
        assert!(sea_fog_amount(3, 7, sim::Regime::Thundery, 0.1, 2.0) == 0.0);
    }
}
