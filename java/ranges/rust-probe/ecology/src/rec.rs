//! The ecology's calls into the landforms' code (build.rs routes them here): the real answer when the forms are on,
//! "nothing" when they are off, as the Java stubs answer until the landforms port is merged.
use crate::continents::{World, arch, landform};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

static FORMS: AtomicBool = AtomicBool::new(false);

/// Whether the columns carry the landforms (set once at start, before any column is read).
pub fn forms() -> bool {
    FORMS.load(Ordering::Relaxed)
}

pub fn set_forms(on: bool) {
    FORMS.store(on, Ordering::Relaxed);
}

pub fn form_cover(world: &World, px: f64, pz: f64, ground: f64) -> Option<f64> {
    if forms() { landform::cover(world, px, pz, ground) } else { None }
}

pub fn scatter(world: &World, px: f64, pz: f64) -> f32 {
    if forms() { landform::scatter(world, px, pz) } else { 0.0 }
}

pub fn arch_near(world: &Arc<World>, x: i32, z: i32) -> Option<arch::Arch> {
    if forms() { arch::near(world, x, z) } else { None }
}
