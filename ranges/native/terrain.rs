// Ranges' terrain, inside Horizon's world generator (horizon-world): the samplers Ranges binds in place of vanilla's
// own density functions. The generator asks for its functions by name while it loads a dimension's noise settings
// (`density::Loader::resolve`); for the ones Ranges replaces, `replace` gives a sampler, which the loader binds
// (`DensityGraph::bind`) as it would a function it decoded. Everything else stays vanilla's, and nothing of the
// game's data is copied: the sampler is code.
//
// Stage 0 (the spike): one replacement, `minecraft:overworld/offset` (the ground's base height), by a seeded
// pattern of broad ridges no vanilla world has, switched on by RANGES_SPIKE=1 so it can't touch a normal world.
use horizon_core::density::{DensitySampler, Interval, SampleError, SamplerContext};
use std::cell::Cell;
use std::sync::Arc;

thread_local! {
    /// The world being built on this thread (`for_world_with_settings`): its seed, and whether Ranges shapes it.
    static WORLD: Cell<(i64, bool)> = const { Cell::new((0, false)) };
}

/// The HEAD on `OverworldGenerator::for_world_with_settings`: the next functions loaded on this thread are for this
/// world and dimension.
pub fn begin(seed: i64, preset: &str, dimension: &str) {
    let on = dimension == "minecraft:overworld" && std::env::var("RANGES_SPIKE").is_ok_and(|v| v == "1");
    let _ = preset;
    WORLD.with(|w| w.set((seed, on)));
}

/// What Ranges binds in place of the vanilla function `name`, if anything: the sampler, its range and the axes it
/// varies on (bit 0 x, 1 y, 2 z).
pub fn replace(name: &str) -> Option<(Arc<dyn DensitySampler>, Interval, u8)> {
    let (seed, on) = WORLD.with(Cell::get);
    if !on {
        return None;
    }
    match name {
        "minecraft:overworld/offset" => {
            let ridges = Ridges::new(seed);
            let range = Interval::new(ridges.low(), ridges.high()).ok()?;
            Some((Arc::new(ridges), range, 0b101))
        }
        _ => None,
    }
}

/// The spike's ground: long ridges 1.5 km apart running north-west, rising and falling along their length, over a
/// floor a little below the sea. Seeded, so each world has its own.
#[derive(Debug)]
pub struct Ridges {
    ox: f64,
    oz: f64,
}

impl Ridges {
    const FLOOR: f32 = -0.12;
    const HEIGHT: f32 = 0.42;

    fn new(seed: i64) -> Self {
        let s = seed as u64;
        let a = s.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 11;
        let b = s.wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(17) >> 11;
        Self { ox: (a % 100_000) as f64, oz: (b % 100_000) as f64 }
    }
    fn low(&self) -> f32 {
        Self::FLOOR
    }
    fn high(&self) -> f32 {
        Self::FLOOR + Self::HEIGHT
    }
    fn at(&self, x: i32, z: i32) -> f32 {
        let (x, z) = (f64::from(x) + self.ox, f64::from(z) + self.oz);
        let across = (x + z) * std::f64::consts::TAU / 1500.0;
        let along = (x - z) * std::f64::consts::TAU / 4000.0;
        let ridge = across.cos().max(0.0).powf(1.5) * (0.6 + 0.4 * along.sin());
        (Self::FLOOR as f64 + Self::HEIGHT as f64 * ridge.clamp(0.0, 1.0)) as f32
    }
}

impl DensitySampler for Ridges {
    fn sample_value(&self, _context: &mut SamplerContext, position: [i32; 3]) -> Result<f32, SampleError> {
        Ok(self.at(position[0], position[2]))
    }
}
