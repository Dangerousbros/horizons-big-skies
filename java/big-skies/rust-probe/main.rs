//! Big Skies' weather run through fixed scripts, printed exactly (every float as its bits), for the Java port's parity
//! check (`horizons.bigskies.headless.SimCheck` reads the output as `sim_golden.txt`). The mod's own `sim.rs` and
//! `noise.rs` are compiled here unchanged.
//!
//!     cargo run --offline --release --manifest-path java/big-skies/rust-probe/Cargo.toml > golden.txt
//!
//! Each run: a seed, a start on the game clock, a climate (none, biomes, or biomes with Ranges' land), a player who
//! walks slowly; one game day of ticks, stepped as lib.rs steps them (0.05 s a tick, `day` and `convection` set first).
#![allow(dead_code)]

#[path = "../../../skies/mod/src/noise.rs"]
mod noise;
#[path = "../../../skies/mod/src/sim.rs"]
mod sim;

/// What sim.rs takes from the rest of the mod: the waterfalls' share of the layout (falls.rs: 4 + MAX * FALL_WORDS)
/// and the thunder's reach (lib.rs).
mod falls {
    pub const WORDS: usize = 4 + 8 * 8;
}
pub const THUNDER_RANGE: f64 = 12_000.0;

mod fdlibm;

// The sines, cosines and arc tangents sim.rs takes from the C library, pinned to routines Java can give exactly.
// sim.rs's `f64::sin`/`cos` and `f32::sin`/`cos`/`sin_cos`/`atan2` compile to calls of the C library's `sin`, `cos`,
// `sinf`, `cosf` and `atan2f`; these definitions take the place of the Windows CRT's (the linker takes a symbol from
// the import library only when nothing else defines it).
//
// - `sin` and `cos` are fdlibm's (fdlibm.rs), which Java's `StrictMath` is specified to give. The CRT's double sine
//   and cosine are a unit off fdlibm's in the last place now and then (a spawn point's z differed by two units within
//   a game day).
// - `sinf` and `cosf` are those, rounded once to float: the correctly rounded f32 value but for a vanishing few
//   arguments. The CRT's f32 routines are not correctly rounded: over the floats in 0.001..8 they are a unit off in
//   the last place for about 6 in 10,000 arguments (`cosf` 67,442 and `sinf` 61,842 of 108,850,577), their code is not
//   published, and the CRT may pick a different code path by processor. Java has no f32 trigonometry; the port
//   rounds StrictMath's double result, which is what these give.
// - `atan2f` is the CRT's double `atan2`, rounded once to float (as Java's port rounds StrictMath.atan2); the two
//   double routines would have to differ right at a float rounding boundary to tell apart.
//
// With these the golden checks every other operation of sim.rs bit for bit. Build with `--features crt` to keep the
// CRT's own instead: the weather then differs from Java's only in the last bits of positions and drifts (every count,
// kind, seed, regime and random draw stays the same).
#[cfg(not(feature = "crt"))]
mod pinned {
    #[unsafe(no_mangle)]
    pub extern "C" fn sin(x: f64) -> f64 {
        crate::fdlibm::sin(x)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn cos(x: f64) -> f64 {
        crate::fdlibm::cos(x)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn sinf(x: f32) -> f32 {
        crate::fdlibm::sin(x as f64) as f32
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn cosf(x: f32) -> f32 {
        crate::fdlibm::cos(x as f64) as f32
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn atan2f(y: f32, x: f32) -> f32 {
        (y as f64).atan2(x as f64) as f32
    }
}

use noise::smooth;
use sim::{CLIMATE_CELL, CLIMATE_N, Climate, DATA, Land, Regime, Sim};

fn fnv(words: &[u32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for w in words {
        for b in w.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// lib.rs's `convection`, from the game clock.
fn convection(day_time: i64) -> f32 {
    let f = (day_time % 24000) as f32 / 24000.0;
    if f < 0.62 { smooth(0.04, 0.3, f) * (1.0 - smooth(0.48, 0.62, f)) } else { 0.0 }
}

const NAMES: [&str; 6] = ["minecraft:plains", "minecraft:jungle", "minecraft:desert", "minecraft:deep_ocean", "minecraft:snowy_slopes", "minecraft:taiga"];
const TEMPERATURES: [f32; 6] = [0.8, 0.95, 2.0, 0.5, -0.3, 0.25];
const DOWNFALLS: [f32; 6] = [0.4, 0.9, 0.0, 0.5, 0.9, 0.8];

/// A made-up world's answer: patches of six biomes, some columns unknown, one biome index the answer doesn't name.
fn columns() -> Vec<Option<u16>> {
    let n = CLIMATE_N;
    let mut c = Vec::with_capacity(n * n);
    for j in 0..n {
        for i in 0..n {
            c.push(if (i * 7 + j * 3) % 23 == 0 {
                None
            } else if (i + j * 5) % 31 == 0 {
                Some(9)
            } else {
                Some((((i / 6) + (j / 5) * 2) % 6) as u16)
            });
        }
    }
    c
}

fn climate(variant: u32, px: f64, pz: f64) -> Climate {
    if variant == 0 {
        return Climate::default();
    }
    let half = CLIMATE_CELL * CLIMATE_N as f64 / 2.0;
    let origin = (px - half, pz - half);
    let names: Vec<String> = NAMES.iter().map(|s| s.to_string()).collect();
    let cols = columns();
    let mut c = Climate::from_answer(origin, &names, &TEMPERATURES, &DOWNFALLS, &cols);
    if variant == 2 {
        let n = CLIMATE_N;
        c.land = (0..n * n)
            .map(|k| {
                let (i, j) = (k % n, k / n);
                if (i * 5 + j) % 29 == 0 {
                    return None;
                }
                let mean = 62.0 + ((i * 7 + j * 13) % 50) as f32 * 3.0;
                let arid = match cols[k] {
                    Some(2) => 1.0,
                    Some(0) => 0.25,
                    _ => 0.0,
                };
                Some(Land { mean, high: mean + ((i * 3 + j * 5) % 20) as f32 * 9.0, snow_line: 180.0 + ((i + j) % 12) as f32 * 12.0, arid })
            })
            .collect();
    }
    c
}

struct Run {
    seed: u32,
    day_time: i64,
    climate: u32,
    px: f64,
    pz: f64,
    speed: f32,
    regime_fix: Option<Regime>,
    wind_fix: Option<(f32, f32)>,
}

fn b32(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}
fn b64(v: f64) -> String {
    format!("{:016x}", v.to_bits())
}

fn checkpoint(out: &mut Vec<String>, sim: &mut Sim, tick: u32, px: f64, pz: f64) {
    out.push(format!(
        "t {} time {} real {} drift {} {} rng {:08x} systems {} empty {}",
        tick,
        b64(sim.time),
        b64(sim.real),
        b64(sim.drift.0),
        b64(sim.drift.1),
        sim.rng.0,
        sim.systems.len(),
        sim.empty_around(px, pz) as u8
    ));
    for s in &sim.systems {
        out.push(format!("  s {} {} {} {} {} {} {:08x}", s.kind as u8, b64(s.x), b64(s.z), b32(s.r), b32(s.age), b32(s.life), s.seed));
    }
    let (a, b, f) = sim.regimes();
    let (wa, ws) = sim.wind();
    let (bc, bb) = sim.background();
    out.push(format!("  regimes {} {} {} wind {} {} background {} {}", a.name(), b.name(), b32(f), b32(wa), b32(ws), b32(bc), b32(bb)));
    let s = sim.at(px, pz);
    out.push(format!(
        "  at {} {} {} {} {} {} {} {}",
        b32(s.cov),
        b32(s.base),
        b32(s.top),
        b32(s.precip),
        b32(s.storm),
        b32(s.high),
        b32(s.high_y),
        b32(s.layered)
    ));
    let (t, sea) = sim.air(px, pz);
    out.push(format!(
        "  freezing {} humidity {} air {} {}",
        b32(sim.freezing_level(px, pz)),
        b32(sim.humidity(px, pz)),
        b32(t),
        b32(sea)
    ));
    match &sim.strike {
        Some(k) => out.push(format!("  strike {} {} {} {:08x} thunder {}", b64(k.x), b64(k.z), b64(k.at), k.seed, sim.thunder.len())),
        None => out.push(format!("  strike none thunder {}", sim.thunder.len())),
    }
}

fn raster(out: &mut Vec<String>, sim: &mut Sim, px: f64, pz: f64) {
    let mut words = vec![0u32; DATA];
    let mut r = sim.raster_begin(px, pz);
    let mut passes = 0;
    while !sim.raster_rows(&mut r, 16, 0.3, &mut words) {
        passes += 1;
    }
    let tail: Vec<String> = words[sim::WORDS..sim::WORDS + sim::TAIL].iter().map(|w| format!("{:08x}", w)).collect();
    out.push(format!("  raster {} {} {} hash {:016x}", b64(r.origin.0), b64(r.origin.1), passes + 1, fnv(&words)));
    out.push(format!("  tail {}", tail.join(" ")));
}

fn main() {
    // `sim_probe trig`: fdlibm.rs against Java's StrictMath (a check of the port, not part of the golden): the table's
    // high words, then sin and cos of a spread of arguments, as bits.
    if std::env::args().nth(1).as_deref() == Some("trig") {
        for n in 1..=32 {
            let h = ((n as f64 * std::f64::consts::FRAC_PI_2).to_bits() >> 32) as u32;
            println!("hw {} {:08x}", n, h);
        }
        let mut r = noise::Rng(0x1234_5678);
        for k in 0..2_000_000u32 {
            let x = match k % 4 {
                0 => (r.next() as f64 / 4294967296.0 - 0.5) * 20.0,
                1 => r.range(-8.0, 8.0) as f64,
                2 => (k as f64) * std::f64::consts::FRAC_PI_2 / 1000.0,
                _ => f64::from_bits(((r.next() as u64) << 32 | r.next() as u64) & 0x401f_ffff_ffff_ffff),
            };
            println!("{:016x} {:016x} {:016x}", x.to_bits(), fdlibm::sin(x).to_bits(), fdlibm::cos(x).to_bits());
        }
        return;
    }
    let mut out = Vec::new();
    out.push(format!("noise {:016x}", fnv(&noise::volume(0x5C1E_5C1E))));
    let runs = [
        Run { seed: 1, day_time: 0, climate: 0, px: 0.0, pz: 0.0, speed: 1.0, regime_fix: None, wind_fix: None },
        Run { seed: 42, day_time: 30000, climate: 1, px: 1000.0, pz: -2000.0, speed: 1.0, regime_fix: None, wind_fix: None },
        Run { seed: 0x5EED_5C1E, day_time: 54000, climate: 2, px: -5000.0, pz: 3000.0, speed: 2.0, regime_fix: None, wind_fix: None },
        Run { seed: 20261112, day_time: 12000, climate: 1, px: 0.0, pz: 0.0, speed: 1.0, regime_fix: Some(Regime::Thundery), wind_fix: None },
        Run { seed: 7, day_time: 78000, climate: 2, px: 20000.0, pz: 20000.0, speed: 1.0, regime_fix: None, wind_fix: None },
        Run { seed: 99, day_time: 40000, climate: 2, px: 3000.0, pz: 0.0, speed: 1.0, regime_fix: Some(Regime::Rainy), wind_fix: None },
        Run { seed: 0xDEAD_BEEF, day_time: 100000, climate: 1, px: 0.0, pz: -9000.0, speed: 0.5, regime_fix: Some(Regime::Overcast), wind_fix: Some((1.0, 7.5)) },
    ];
    for run in &runs {
        out.push(format!("run seed {:08x} day_time {} climate {}", run.seed, run.day_time, run.climate));
        let mut sim = Sim::new(run.seed);
        let (mut px, mut pz) = (run.px, run.pz);
        let mut day_time = run.day_time;
        sim.speed = run.speed;
        sim.regime_fix = run.regime_fix;
        sim.wind_fix = run.wind_fix;
        sim.day = day_time as f64 / 24000.0;
        sim.convection = convection(day_time);
        sim.climate = climate(run.climate, px, pz);
        if let Some((cx, cz)) = sim.climate.centre() {
            out.push(format!("  centre {} {}", b64(cx), b64(cz)));
        }
        sim.populate(px, pz);
        for tick in 0..=24000u32 {
            if tick > 0 {
                day_time += 1;
                px += 0.25;
                pz -= 0.1;
                sim.day = day_time as f64 / 24000.0;
                sim.convection = convection(day_time);
                sim.step(0.05, px, pz);
            }
            if tick % 2000 == 0 {
                checkpoint(&mut out, &mut sim, tick, px, pz);
            }
            if tick % 8000 == 0 {
                raster(&mut out, &mut sim, px, pz);
            }
        }
    }
    println!("{}", out.join("\n"));
}
