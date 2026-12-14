//! Big Skies' weather run off-game: the mod's own `sim.rs` (and `noise.rs`), compiled here unchanged, stepped through
//! new worlds over many seeds, one biome all round at a time, as the game steps it. It measures what a player
//! standing still would see:
//!
//! - how long a new world goes before the first cloud, the first rain and the first rain overhead;
//! - how much of the time the sky in view holds no cloud, no rain;
//! - how often a storm is in view, and how much of the sky near the player is cloud.
//!
//!     cargo run --offline --release --manifest-path skies/tools/weather_stats/Cargo.toml [-- seeds days]
//!
//! "In view" is judged from the grid the mod hands the shader (`raster_rows`), with the shader's own cloud threshold
//! (`density` in skies.wgsl) applied to the shader's own noise volume: a cell's cover becomes the share of its sky the
//! drawn clouds hide. Rays from the player all round, 2 to 30 degrees up, meet the cloud layer over the cells they
//! reach; clouds are in view when VIEW_SKY of that band is cloud. Rain is in
//! view where a cell within RAIN_VIEW_KM rains as hard as vanilla's rain starts overhead (precip > 0.26, lib.rs).
#![allow(dead_code)]

#[path = "../../mod/src/noise.rs"]
mod noise;
#[path = "../../mod/src/sim.rs"]
mod sim;

/// What sim.rs takes from the rest of the mod (lib.rs, falls.rs): only the layout and the thunder's reach.
mod falls {
    pub const WORDS: usize = 4;
}
pub const THUNDER_RANGE: f64 = 12_000.0;

use noise::{hash, smooth};
use sim::{CELL, Climate, G, Land, NOISE_AT, Sim};

/// Clouds count as in view when at least this share of the low sky (2 to 30 degrees up, all round) is cloud: a
/// handful of distant cumulus.
const VIEW_SKY: f32 = 0.02;
/// A rain shaft counts as in view within this distance (km).
const RAIN_VIEW_KM: f64 = 25.0;
/// Vanilla's rain starts overhead above this (lib.rs).
const RAIN: f32 = 0.26;
/// "Near": the sky over the player, for how cloudy it is (km).
const NEAR_KM: f64 = 8.0;

struct Biome {
    name: &'static str,
    temperature: f32,
    downfall: f32,
    /// Ranges' share of arid country (land.rs): the deserts and badlands, half of a savanna.
    arid: f32,
    dry: bool,
}

const BIOMES: &[Biome] = &[
    Biome { name: "plains", temperature: 0.8, downfall: 0.4, arid: 0.0, dry: false },
    Biome { name: "forest", temperature: 0.7, downfall: 0.8, arid: 0.0, dry: false },
    Biome { name: "taiga", temperature: 0.25, downfall: 0.8, arid: 0.0, dry: false },
    Biome { name: "snowy_plains", temperature: 0.0, downfall: 0.5, arid: 0.0, dry: false },
    Biome { name: "jungle", temperature: 0.95, downfall: 0.9, arid: 0.0, dry: false },
    Biome { name: "swamp", temperature: 0.8, downfall: 0.9, arid: 0.0, dry: false },
    Biome { name: "ocean", temperature: 0.5, downfall: 0.5, arid: 0.0, dry: false },
    Biome { name: "savanna", temperature: 2.0, downfall: 0.0, arid: 0.5, dry: true },
    Biome { name: "desert", temperature: 2.0, downfall: 0.0, arid: 1.0, dry: true },
    Biome { name: "badlands", temperature: 2.0, downfall: 0.0, arid: 1.0, dry: true },
];

/// lib.rs's `convection`: how much the hour stirs up cumulus.
fn convection(day_time: u64) -> f32 {
    let f = (day_time % 24000) as f32 / 24000.0;
    if f < 0.62 { smooth(0.04, 0.3, f) * (1.0 - smooth(0.48, 0.62, f)) } else { 0.0 }
}

/// The share of a cell's sky the drawn cloud hides, by its cover byte: skies.wgsl's `density` for a heaped cloud,
/// over the shader's own noise volume, looked through from below (any of a column's eight heights in cloud).
fn cloud_table() -> [f32; 256] {
    let vol = noise::volume(0x5C1E_5C1E);
    let n = noise::VOL;
    let ch = |x: usize, y: usize, z: usize, k: usize| ((vol[((z % n) * n + (y % n)) * n + (x % n)] >> (8 * k)) & 0xff) as f32 / 255.0;
    let mut t = [0.0; 256];
    for (q, out) in t.iter_mut().enumerate() {
        let cov = q as f32 / 255.0;
        if cov < 0.004 {
            continue;
        }
        let thr = 1.0 - 0.88 * cov.sqrt();
        let (mut hit, mut all) = (0u32, 0u32);
        for z in 0..n {
            for x in 0..n {
                for y0 in (0..n).step_by(4) {
                    all += 1;
                    let seen = (0..8).any(|k| {
                        let y = y0 + k;
                        let h = (k as f32 + 0.5) / 8.0;
                        let heap = smooth(0.0, 0.06, h) * (1.0 - smooth(0.35, 1.0, h));
                        let (sx, sy) = (ch(x, y, z, 0), ch(x, y, z, 1));
                        let base = ((sx - (sy - 1.0)) / (2.0 - sy)).clamp(0.0, 1.0) * (1.0 - 0.35 * h);
                        let d = ((base * (0.6 + 0.4 * heap) - thr) / (1.0 - thr)).clamp(0.0, 1.0) * heap;
                        if d <= 0.0 {
                            return false;
                        }
                        // the billows (eight times finer), eating into the edges
                        let (dx, dy, dz) = (x * 8 + 3, y * 8 + 5, z * 8 + 7);
                        let fbm = ch(dx, dy, dz, 1) * 0.625 + ch(dx, dy, dz, 2) * 0.25 + ch(dx, dy, dz, 3) * 0.125;
                        let det = 1.0 - fbm;
                        let e = ((d - det * 0.38) / (1.0 - det * 0.38)).clamp(0.0, 1.0);
                        e > 0.05
                    });
                    hit += seen as u32;
                }
            }
        }
        *out = hit as f32 / all as f32;
    }
    t
}

/// A uniform climate round `(px, pz)`: one biome, flat land a little above the sea.
fn climate(b: &Biome, px: f64, pz: f64) -> Climate {
    let half = sim::CLIMATE_CELL * sim::CLIMATE_N as f64 / 2.0;
    let origin = (px - half, pz - half);
    let name = if b.name == "ocean" { "minecraft:ocean".to_string() } else { format!("minecraft:{}", b.name) };
    let cols = vec![Some(0u16); sim::CLIMATE_N * sim::CLIMATE_N];
    let mut c = Climate::from_answer(origin, &[name], &[b.temperature], &[b.downfall], &cols);
    if b.name != "ocean" {
        let snow_line = sim::freeze_at(b.temperature, 0.0);
        c.land = vec![Some(Land { mean: 72.0, high: 84.0, snow_line, arid: b.arid }); sim::CLIMATE_N * sim::CLIMATE_N];
    }
    c
}

#[derive(Default, Clone, Copy)]
struct View {
    /// share of the sky 2..30 degrees over the horizon, all round, that is drawn cloud
    sky: f32,
    /// share of the sky within NEAR_KM that is cloud
    near: f32,
    rain_in_view: bool,
    rain_here: bool,
    storm_in_view: bool,
}

fn look(sim: &mut Sim, px: f64, pz: f64, table: &[f32; 256], words: &mut [u32]) -> View {
    let mut r = sim.raster_begin(px, pz);
    while !sim.raster_rows(&mut r, G, 0.0, words) {}
    let (ox, oz) = r.origin;
    let cell = |x: f64, z: f64| -> Option<usize> {
        let (i, j) = (((x - ox) / CELL as f64).floor(), ((z - oz) / CELL as f64).floor());
        (i >= 0.0 && j >= 0.0 && i < G as f64 && j < G as f64).then(|| (j as usize * G + i as usize) * 4)
    };
    let seen = |k: usize| {
        let w = words[k];
        table[(w & 0xff) as usize].max(((w >> 8) & 0xff) as f32 / 255.0 * 0.8)
    };
    let mut v = View::default();
    // the sky as a player looks round it: rays every 5 degrees round, at heights over the horizon from 2 to 30
    // degrees (the band clouds in the distance sit in), each meeting the cloud layer over the cell it reaches
    let (mut sum, mut wsum) = (0.0f32, 0.0f32);
    for a in 0..72 {
        let az = (a as f64 * 5.0).to_radians();
        for e in [2.0f64, 3.0, 4.5, 6.0, 8.0, 10.0, 13.0, 16.0, 20.0, 25.0, 30.0] {
            let t = e.to_radians().tan();
            let mut h = 1100.0;
            let mut hit = 0.0;
            for _ in 0..2 {
                let d = h / t;
                let Some(k) = cell(px + az.cos() * d, pz + az.sin() * d) else { break };
                let base = (words[k + 1] & 0xffff) as f64;
                h = base.clamp(300.0, 3000.0) + 150.0;
                hit = seen(k);
            }
            let w = e.to_radians().cos() as f32;
            sum += hit * w;
            wsum += w;
        }
    }
    v.sky = sum / wsum;
    let (mut near_sum, mut near_n) = (0.0, 0.0);
    let mut here_best = f64::MAX;
    for j in 0..G {
        for i in 0..G {
            let x = ox + (i as f64 + 0.5) * CELL as f64;
            let z = oz + (j as f64 + 0.5) * CELL as f64;
            let d = ((x - px).powi(2) + (z - pz).powi(2)).sqrt() / 1000.0;
            let k = (j * G + i) * 4;
            let w = words[k];
            let (cov, precip, storm) = (w & 0xff, ((w >> 16) & 0xff) as f32 / 255.0, ((w >> 24) & 0xff) as f32 / 255.0);
            if d < NEAR_KM {
                near_sum += seen(k);
                near_n += 1.0;
            }
            if d < RAIN_VIEW_KM && precip > RAIN && cov > 20 {
                v.rain_in_view = true;
            }
            if d < RAIN_VIEW_KM && storm > 0.3 {
                v.storm_in_view = true;
            }
            if d < here_best {
                here_best = d;
                v.rain_here = precip > RAIN;
            }
        }
    }
    v.near = near_sum / near_n;
    v
}

#[derive(Default, Clone)]
struct Tally {
    worlds: u32,
    /// minutes (real) to the first cloud / rain in view / rain overhead / storm in view, per world (None: not seen)
    first: [Vec<Option<f32>>; 4],
    looks: f64,
    looks_day: f64,
    no_cloud: f64,
    no_cloud_day: f64,
    rain_view: f64,
    rain_here: f64,
    storm_view: f64,
    near: f64,
    near_day: f64,
    sky_day: f64,
    /// the first hour of a new world
    first_hour_looks: f64,
    first_hour_no_cloud: f64,
    first_hour_rain_view: f64,
    /// by the day's character (as it stands at the look): looks, no cloud, rain in view, rain overhead
    by_regime: [[f64; 4]; 6],
}

fn run(b: &Biome, seeds: u32, days: f64, any_time: bool, table: &[f32; 256]) -> Tally {
    let mut t = Tally::default();
    let mut words = vec![0u32; NOISE_AT];
    for s in 0..seeds {
        let seed = hash(s.wrapping_mul(0x9E37_79B9) ^ 0x5EED_5C1E);
        let px = ((hash(seed ^ 1) % 2_000_000) as f64) - 1_000_000.0;
        let pz = ((hash(seed ^ 2) % 2_000_000) as f64) - 1_000_000.0;
        let mut sim = Sim::new(seed);
        sim.climate = climate(b, px, pz);
        // a new world: 6:00 on the first day, as the mod's first run sets it up (lib.rs); or (any_time) a world Big
        // Skies has never seen, joined on any day at any hour
        let mut day_time: u64 = if any_time { u64::from(hash(seed ^ 3) % (60 * 24000)) } else { 0 };
        sim.day = day_time as f64 / 24000.0;
        sim.convection = convection(day_time);
        sim.populate(px, pz);
        let mut first = [None; 4];
        // one game second a step (the game steps a twentieth of one; spawns and drift don't mind), a look every
        // 10 s for the first hour, every 60 s after
        let total = (days * 1200.0) as u64;
        let dt = 1.0f32;
        let mut sec: u64 = 0;
        while sec <= total {
            let every = if sec < 3600 { 10 } else { 60 };
            if sec % every == 0 {
                let v = look(&mut sim, px, pz, table, &mut words);
                let minutes = sec as f32 / 60.0;
                let seen = [v.sky >= VIEW_SKY, v.rain_in_view, v.rain_here, v.storm_in_view];
                for k in 0..4 {
                    if seen[k] && first[k].is_none() {
                        first[k] = Some(minutes);
                    }
                }
                let w = every as f64;
                let daytime = (day_time % 24000) < 12000;
                t.looks += w;
                t.no_cloud += w * (v.sky < VIEW_SKY) as u8 as f64;
                t.rain_view += w * v.rain_in_view as u8 as f64;
                t.rain_here += w * v.rain_here as u8 as f64;
                t.storm_view += w * v.storm_in_view as u8 as f64;
                t.near += w * v.near as f64;
                if daytime {
                    t.looks_day += w;
                    t.no_cloud_day += w * (v.sky < VIEW_SKY) as u8 as f64;
                    t.near_day += w * v.near as f64;
                    t.sky_day += w * v.sky as f64;
                }
                let (a, b, f) = sim.regimes();
                let rg = if f < 0.5 { a } else { b }.index() as usize;
                for (k, on) in [true, v.sky < VIEW_SKY, v.rain_in_view, v.rain_here].into_iter().enumerate() {
                    t.by_regime[rg][k] += w * on as u8 as f64;
                }
                if sec < 3600 {
                    t.first_hour_looks += w;
                    t.first_hour_no_cloud += w * (v.sky < VIEW_SKY) as u8 as f64;
                    t.first_hour_rain_view += w * v.rain_in_view as u8 as f64;
                }
            }
            sim.step(dt, px, pz);
            sec += 1;
            day_time += 20;
            sim.day = day_time as f64 / 24000.0;
            sim.convection = convection(day_time);
        }
        t.worlds += 1;
        for k in 0..4 {
            t.first[k].push(first[k]);
        }
    }
    t
}

fn quantile(v: &[Option<f32>], q: f32, cap: f32) -> String {
    let mut x: Vec<f32> = v.iter().map(|m| m.unwrap_or(f32::INFINITY)).collect();
    x.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let i = ((x.len() as f32 - 1.0) * q).round() as usize;
    if x[i].is_finite() { format!("{:.1}", x[i]) } else { format!(">{cap:.0}") }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seeds: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(48);
    let days: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(6.0);
    // "any": the sky begun in a world already played (any day, any hour) rather than a new one
    let any_time = args.get(3).is_some_and(|s| s == "any");
    let cap = (days * 20.0) as f32;
    let table = cloud_table();
    println!("drawn cloud share by cover: {}", [0.05, 0.1, 0.2, 0.3, 0.5, 0.7, 1.0].map(|c| format!("{c:.2}->{:.2}", table[(c * 255.0) as usize])).join("  "));

    // the days' characters, over many seeds
    let mut counts = [0u32; 6];
    for s in 0..2000u32 {
        let mut sim = Sim::new(hash(s ^ 0xABCD));
        for d in 0..60 {
            counts[sim.regime_of(d).index() as usize] += 1;
        }
    }
    let total: u32 = counts.iter().sum();
    println!(
        "days (2000 seeds x 60): {}",
        sim::REGIMES.iter().zip(counts).map(|(r, c)| format!("{} {:.0}%", r.name(), 100.0 * c as f32 / total as f32)).collect::<Vec<_>>().join(", ")
    );
    let what = if any_time { "worlds never seen by Big Skies, joined at any day and hour" } else { "new worlds" };
    println!("{seeds} {what} a biome, {days} days each (minutes are real time; a day is 20)\n");

    let results: Vec<(usize, Tally)> = std::thread::scope(|sc| {
        let hs: Vec<_> = BIOMES.iter().enumerate().map(|(i, b)| { let table = &table; sc.spawn(move || (i, run(b, seeds, days, any_time, table))) }).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "{:<13} {:>14} {:>14} {:>14} {:>14} | {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} | {:>8} {:>8}",
        "biome", "1st cloud", "1st rain seen", "1st rain here", "1st storm", "noCloud", "noCl-day", "rainSeen", "rainHere", "stormSn", "sky-day", "near-day", "hr1 none", "hr1 rain"
    );
    println!("{:<13} {:>14} {:>14} {:>14} {:>14} |", "", "med / p90 min", "med / p90 min", "med / p90 min", "med / p90 min");
    let mut by = [[0.0f64; 4]; 6];
    for (i, t) in &results {
        if !BIOMES[*i].dry {
            for r in 0..6 {
                for k in 0..4 {
                    by[r][k] += t.by_regime[r][k];
                }
            }
        }
    }
    for (i, t) in results {
        let b = &BIOMES[i];
        let f = |k: usize| format!("{} / {}", quantile(&t.first[k], 0.5, cap), quantile(&t.first[k], 0.9, cap));
        let pc = |a: f64, n: f64| format!("{:.0}%", 100.0 * a / n.max(1.0));
        println!(
            "{:<13} {:>14} {:>14} {:>14} {:>14} | {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} | {:>8} {:>8}",
            format!("{}{}", b.name, if b.dry { "*" } else { "" }),
            f(0),
            f(1),
            f(2),
            f(3),
            pc(t.no_cloud, t.looks),
            pc(t.no_cloud_day, t.looks_day),
            pc(t.rain_view, t.looks),
            pc(t.rain_here, t.looks),
            pc(t.storm_view, t.looks),
            pc(t.sky_day, t.looks_day),
            pc(t.near_day, t.looks_day),
            pc(t.first_hour_no_cloud, t.first_hour_looks),
            pc(t.first_hour_rain_view, t.first_hour_looks),
        );
    }
    println!("\nby the day's character, green biomes (share of time; no cloud in view / rain in view / rain overhead):");
    let all: f64 = by.iter().map(|b| b[0]).sum();
    for (r, b) in by.iter().enumerate() {
        println!("  {:<9} {:>4.0}% of the time: {:>4.0}% {:>4.0}% {:>4.0}%", sim::REGIMES[r].name(), 100.0 * b[0] / all.max(1.0), 100.0 * b[1] / b[0].max(1.0), 100.0 * b[2] / b[0].max(1.0), 100.0 * b[3] / b[0].max(1.0));
    }
    println!("\n* dry biomes. noCloud: time with under {:.0}% of the low sky (2-30 degrees up) cloud; -day: 6:00-18:00.", VIEW_SKY * 100.0);
    println!("rainSeen: a shaft within {RAIN_VIEW_KM} km; rainHere: vanilla's rain overhead; stormSn: a storm within {RAIN_VIEW_KM} km;");
    println!("sky-day: mean share of that low sky that is cloud, by day; near-day: share of the sky within {NEAR_KM} km that is drawn cloud, by day; hr1: a new world's first hour.");
}
