//! The deep (fantasy) tier: the Fantasy caves session's (claude/ranges-caves). A stub here, so the shared hook
//! (caves/mod.rs) compiles on its own.

use super::{Cell, Chunk, Kind, Sense, Site};
use super::super::World;
use std::sync::Arc;

pub fn fill(_world: &Arc<World>, _chunk: &mut Chunk) {}

pub fn decorate(
    _world: &Arc<World>,
    _x0: i32,
    _z0: i32,
    _look: &mut dyn FnMut([i32; 3]) -> Cell,
    _plan: &mut Vec<([i32; 3], &'static str)>,
) {
}

pub fn sites_near(_world: &Arc<World>, _x: i32, _z: i32, _r: i32) -> Vec<Site> {
    Vec::new()
}

pub fn block(_world: &Arc<World>, _x: i32, _y: i32, _z: i32) -> Option<(&'static str, Kind)> {
    None
}

pub fn sense(_world: &Arc<World>, _x: i32, _z: i32, _sense: &mut Sense) {}
