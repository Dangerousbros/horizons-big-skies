//! Nothing of the tier's that falls is left over a hole (James: "No floating sand or gravel: everything that falls
//! needs support"). The desert caves' sand, the sinkholes' and halls' rubble (its gravel): at decoration, on the
//! finished blocks (vanilla's carvers and caves come after the tier's fill and may open under them), each such block
//! left standing over air, water or lava is set in stone: sand to sandstone, red sand to red sandstone, gravel to
//! andesite. From the lowest up, so a block over one set rests on it.
use super::super::super::World;
use super::super::Cell;
use super::{Mat, Span, desert, halls, karst};
use std::sync::Arc;

/// What a block that falls is set as.
fn set(name: &str) -> Option<&'static str> {
    match name.split('[').next().unwrap_or(name) {
        "minecraft:sand" => Some("minecraft:sandstone"),
        "minecraft:red_sand" => Some("minecraft:red_sandstone"),
        "minecraft:gravel" => Some("minecraft:andesite"),
        _ => None,
    }
}

pub fn decorate(world: &Arc<World>, x0: i32, z0: i32, look: &mut dyn FnMut([i32; 3]) -> Cell, plan: &mut Vec<([i32; 3], &'static str)>) {
    let dn = desert::near(world, x0, z0);
    let kn = karst::near(world, x0, z0);
    let hn = halls::near(world, x0, z0);
    let seed = world.seed();
    let mut spans: Vec<Span> = Vec::new();
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx, z0 + dz);
            let c = world.cached_column(x, z);
            spans.clear();
            desert::column(world, &dn, x, z, &c, &mut spans);
            karst::column(world, &kn, x, z, &c, &mut spans);
            halls::column(world, &hn, x, z, &c, &mut spans);
            let falls = |m: Mat| matches!(m, Mat::Block("minecraft:sand" | "minecraft:red_sand" | "minecraft:gravel") | Mat::Rubble | Mat::PoolBed);
            let mut ys: Vec<(i32, &'static str)> = Vec::new();
            for s in spans.iter().filter(|s| falls(s.mat)) {
                for y in s.lo..s.hi {
                    if let Some(to) = set(s.mat.block(seed, x, y, z)) {
                        ys.push((y, to));
                    }
                }
            }
            ys.sort_unstable();
            ys.dedup_by_key(|p| p.0);
            let mut set_at: Vec<i32> = Vec::new();
            for (y, to) in ys {
                if look([x, y, z]) != Cell::Solid || set_at.contains(&(y - 1)) {
                    continue;
                }
                if matches!(look([x, y - 1, z]), Cell::Air | Cell::Water | Cell::Lava) {
                    plan.push(([x, y, z], to));
                    set_at.push(y);
                }
            }
        }
    }
}
