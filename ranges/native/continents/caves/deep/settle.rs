//! Settling a chunk after the deep tier has written it: nothing it wrote is left hanging in the air.
//!
//! James's playtest of 84daa99 found mud, rock and mushroom caps floating under the mushroom region's canopy, and
//! spore blossoms hanging from nothing. Each piece of the tier decides its blocks on its own (the widening a block at a
//! time, the hearts a thing at a time), so a piece can end up cut off from the rock round it. This pass runs once the
//! restyle, the hearts and the sites are in:
//! 1. A body of full blocks that touches no rock outside it (6-way, within the chunk) is cleared to cave air, if every
//!    block in it is plain ground or one the tier wrote. A body that reaches the chunk's sides, or holds an ore, a
//!    structure's block or any block the tier can't vouch for, stays: it may be held from the next chunk.
//! 2. Then each decoration block the tier wrote must have its support: a floor plant a full block under it, a hanging
//!    one a full block (or its own kind) over it, lichen and veins a full block on a face they cover, a bud the block it
//!    grows from. One that hasn't is cleared (to water where it was waterlogged).
//!
//! `faults` counts the same two faults over any volume of block names, for the probe and the tests.

use super::super::{Cell, Chunk};
use std::collections::HashMap;

/// How a block holds on, by its name (`name[props]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// A full block: it holds others, and is held by its body.
    Full,
    /// Stands on the block under it.
    Floor,
    /// Floats on water (a lily pad).
    OnWater,
    /// Hangs from the block over it (or from its own kind over it: vines, chains, roots).
    Hang,
    /// Clings to the faces its properties name (lichen, veins: `down=true` and so on).
    Faces,
    /// Grows from the block behind its `facing` (buds, clusters, wall torches).
    Facing,
    /// Needs nothing (air, fluids, lightning rods, which hold on by their ends).
    Free,
}

fn bare(name: &str) -> &str {
    name.trim_start_matches("minecraft:").split('[').next().unwrap_or("")
}

fn prop<'a>(name: &'a str, key: &str) -> Option<&'a str> {
    let props = name.split_once('[')?.1.trim_end_matches(']');
    props.split(',').find_map(|kv| kv.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| v))
}

/// How a block holds on.
pub fn hold(name: &str) -> Hold {
    let b = bare(name);
    match b {
        "air" | "cave_air" | "void_air" | "water" | "lava" | "bubble_column" | "lightning_rod" => return Hold::Free,
        "lily_pad" => return Hold::OnWater,
        "spore_blossom" | "cave_vines" | "cave_vines_plant" | "hanging_roots" | "weeping_vines" | "weeping_vines_plant"
        | "pale_hanging_moss" | "pointed_dripstone" => return Hold::Hang,
        "glow_lichen" | "sculk_vein" | "vine" | "resin_clump" => return Hold::Faces,
        "amethyst_cluster" | "large_amethyst_bud" | "medium_amethyst_bud" | "small_amethyst_bud" | "wall_torch"
        | "redstone_wall_torch" => return Hold::Facing,
        _ => {}
    }
    if b.ends_with("lightning_rod") {
        return Hold::Free;
    }
    if b.ends_with("chain") {
        return if prop(name, "axis").is_none_or(|a| a == "y") { Hold::Hang } else { Hold::Free };
    }
    if b.ends_with("lantern") {
        return if prop(name, "hanging") == Some("true") { Hold::Hang } else { Hold::Floor };
    }
    if b.ends_with("mushroom") && !b.ends_with("_block")
        || matches!(
            b,
            "short_grass" | "tall_grass" | "fern" | "large_fern" | "azalea" | "flowering_azalea" | "moss_carpet" | "pink_petals"
                | "sea_pickle" | "small_dripleaf" | "big_dripleaf" | "big_dripleaf_stem" | "sculk_sensor" | "sculk_shrieker"
                | "dead_bush" | "torch" | "candle" | "redstone_torch" | "redstone_wire" | "repeater" | "comparator"
                | "torchflower" | "pitcher_plant"
        )
        || b.ends_with("_carpet")
        || b.ends_with("_sapling")
        || b.ends_with("_rail")
        || b == "rail"
    {
        return Hold::Floor;
    }
    Hold::Full
}

/// Whether a block holds others up (a full block, or one that counts as one for what hangs and stands on it).
fn holds(name: &str) -> bool {
    hold(name) == Hold::Full
}

const SIDES: [([i32; 3], &str); 6] = [([0, -1, 0], "down"), ([0, 1, 0], "up"), ([1, 0, 0], "east"), ([-1, 0, 0], "west"), ([0, 0, 1], "south"), ([0, 0, -1], "north")];

/// Whether a block, at `p` and with what `at` gives about it, has its support. `None` from `at` is outside what is
/// known: taken as support.
fn supported(name: &str, p: [i32; 3], at: &dyn Fn([i32; 3]) -> Option<String>) -> bool {
    let off = |d: [i32; 3]| at([p[0] + d[0], p[1] + d[1], p[2] + d[2]]);
    let full = |d: [i32; 3]| off(d).is_none_or(|n| holds(&n));
    match hold(name) {
        Hold::Full | Hold::Free => true,
        Hold::Floor => {
            // a tall plant's upper half stands on its lower, a dripleaf on its stem
            let b = bare(name);
            off([0, -1, 0]).is_none_or(|n| {
                let below = bare(&n);
                holds(&n)
                    || (prop(name, "half") == Some("upper") && below == b)
                    || (b.starts_with("big_dripleaf") && below == "big_dripleaf_stem")
            })
        }
        Hold::OnWater => off([0, -1, 0]).is_none_or(|n| bare(&n) == "water"),
        Hold::Hang => {
            let b = bare(name);
            off([0, 1, 0]).is_none_or(|n| {
                let above = bare(&n);
                holds(&n)
                    || above == b
                    || (b.starts_with("cave_vines") && above.starts_with("cave_vines"))
                    || (b.starts_with("weeping_vines") && above.starts_with("weeping_vines"))
                    || (b.ends_with("chain") && above.ends_with("chain"))
                    || (b.ends_with("lantern") && above.ends_with("chain"))
            })
        }
        Hold::Faces => {
            let faces: Vec<[i32; 3]> = SIDES.iter().filter(|(_, k)| prop(name, k) == Some("true")).map(|(d, _)| *d).collect();
            // (with no faces named, any full neighbour will do)
            if faces.is_empty() { SIDES.iter().any(|(d, _)| full(*d)) } else { faces.iter().any(|d| full(*d)) }
        }
        Hold::Facing => {
            let back = match prop(name, "facing").unwrap_or("up") {
                "up" => [0, -1, 0],
                "down" => [0, 1, 0],
                "east" => [-1, 0, 0],
                "west" => [1, 0, 0],
                "south" => [0, 0, -1],
                _ => [0, 0, 1],
            };
            full(back)
        }
    }
}

/// Settles the chunk's y `lo`..=`hi` after the tier has written `written` (world position to block).
pub fn settle(chunk: &mut Chunk, written: &HashMap<[i32; 3], &'static str>, lo: i32, hi: i32) -> (usize, usize) {
    if written.is_empty() || lo > hi {
        return (0, 0);
    }
    let (x0, z0) = (chunk.x0, chunk.z0);
    let h = (hi - lo + 1) as usize;
    let at = |x: i32, y: i32, z: i32| ((y - lo) as usize * 16 + z as usize) * 16 + x as usize;
    // per block: 0 air or fluid or decoration, 1 full and removable, 2 full and anchored, 3 cleared here
    let mut grid = vec![0u8; 16 * 16 * h];
    for y in lo..=hi {
        for z in 0..16 {
            for x in 0..16 {
                let p = [x0 + x, y, z0 + z];
                grid[at(x, y, z)] = match written.get(&p) {
                    Some(n) if holds(n) => 1,
                    Some(_) => 0,
                    None => match (chunk.look)(p) {
                        Cell::Air | Cell::Water | Cell::Lava => 0,
                        Cell::Solid => 1,
                        // ore, ice, a structure's or any other block: never cleared, and it holds its body
                        Cell::Ore | Cell::Ice | Cell::Other => 2,
                    },
                };
            }
        }
    }
    // 1. bodies of full blocks, 6-way
    let mut seen = vec![false; grid.len()];
    let mut cleared = 0;
    let mut stack = Vec::new();
    let mut body = Vec::new();
    for y in lo..=hi {
        for z in 0..16 {
            for x in 0..16 {
                let i = at(x, y, z);
                if !matches!(grid[i], 1 | 2) || seen[i] {
                    continue;
                }
                seen[i] = true;
                stack.clear();
                body.clear();
                stack.push([x, y, z]);
                let mut held = false;
                while let Some([bx, by, bz]) = stack.pop() {
                    body.push([bx, by, bz]);
                    let j = at(bx, by, bz);
                    if grid[j] == 2 || bx == 0 || bx == 15 || bz == 0 || bz == 15 || by == lo || by == hi {
                        held = true;
                    }
                    for (d, _) in SIDES {
                        let (nx, ny, nz) = (bx + d[0], by + d[1], bz + d[2]);
                        if !(0..16).contains(&nx) || !(0..16).contains(&nz) || ny < lo || ny > hi {
                            continue;
                        }
                        let k = at(nx, ny, nz);
                        if matches!(grid[k], 1 | 2) && !seen[k] {
                            seen[k] = true;
                            stack.push([nx, ny, nz]);
                        }
                    }
                }
                if !held {
                    for &[bx, by, bz] in &body {
                        (chunk.set)([x0 + bx, by, z0 + bz], "minecraft:cave_air");
                        grid[at(bx, by, bz)] = 3;
                    }
                    cleared += body.len();
                }
            }
        }
    }
    // 2. the tier's decoration, hanging things top down and the rest bottom up, so a chain falls with its top
    let mut deco: Vec<([i32; 3], &'static str)> = written.iter().filter(|(_, n)| !holds(n) && hold(n) != Hold::Free).map(|(p, n)| (*p, *n)).collect();
    deco.sort_by_key(|(p, n)| if hold(n) == Hold::Hang { -p[1] } else { p[1] });
    let mut gone: HashMap<[i32; 3], &'static str> = HashMap::new();
    let mut dropped = 0;
    for (p, name) in deco {
        if p[1] < lo || p[1] > hi {
            continue;
        }
        let ok = {
            let grid = &grid;
            let gone = &gone;
            let look = std::cell::RefCell::new(&mut *chunk.look);
            let probe = |q: [i32; 3]| -> Option<String> {
                let (lx, lz) = (q[0] - x0, q[2] - z0);
                if !(0..16).contains(&lx) || !(0..16).contains(&lz) || q[1] < lo || q[1] > hi {
                    return None;
                }
                if let Some(n) = gone.get(&q) {
                    return Some((*n).to_owned());
                }
                if let Some(n) = written.get(&q) {
                    // a full block the first pass cleared reads as air
                    return Some(if holds(n) && grid[at(lx, q[1], lz)] == 3 { "minecraft:cave_air".to_owned() } else { (*n).to_owned() });
                }
                Some(match grid[at(lx, q[1], lz)] {
                    3 => "minecraft:cave_air".to_owned(),
                    0 => match (look.borrow_mut())(q) {
                        Cell::Water => "minecraft:water".to_owned(),
                        Cell::Lava => "minecraft:lava".to_owned(),
                        Cell::Air => "minecraft:cave_air".to_owned(),
                        // (a block of vanilla's that isn't full: taken as support)
                        _ => return None,
                    },
                    _ => "minecraft:stone".to_owned(),
                })
            };
            supported(name, p, &probe)
        };
        if !ok {
            let to = if prop(name, "waterlogged") == Some("true") { "minecraft:water" } else { "minecraft:cave_air" };
            (chunk.set)(p, to);
            gone.insert(p, to);
            dropped += 1;
        }
    }
    (cleared, dropped)
}

/// The faults in a volume of blocks (`name` gives each block's name, None outside the volume): bodies of full blocks
/// that touch nothing outside them and none of the volume's sides (their blocks, and the count of bodies), and blocks
/// without their support. Vanilla's blocks are counted alike, so a volume generated with the caves off gives the
/// baseline.
pub fn faults(min: [i32; 3], max: [i32; 3], name: &dyn Fn([i32; 3]) -> Option<String>) -> Faults {
    let size = [(max[0] - min[0] + 1) as usize, (max[1] - min[1] + 1) as usize, (max[2] - min[2] + 1) as usize];
    let idx = |p: [i32; 3]| (((p[1] - min[1]) as usize * size[2] + (p[2] - min[2]) as usize) * size[0]) + (p[0] - min[0]) as usize;
    let mut full = vec![false; size[0] * size[1] * size[2]];
    let mut names: Vec<(usize, [i32; 3], String)> = Vec::new();
    for y in min[1]..=max[1] {
        for z in min[2]..=max[2] {
            for x in min[0]..=max[0] {
                let p = [x, y, z];
                let n = name(p).unwrap_or_else(|| "minecraft:stone".to_owned());
                full[idx(p)] = holds(&n);
                if !holds(&n) && hold(&n) != Hold::Free {
                    names.push((idx(p), p, n));
                }
            }
        }
    }
    let mut out = Faults::default();
    let mut seen = vec![false; full.len()];
    let mut stack = Vec::new();
    for y in min[1]..=max[1] {
        for z in min[2]..=max[2] {
            for x in min[0]..=max[0] {
                let i = idx([x, y, z]);
                if !full[i] || seen[i] {
                    continue;
                }
                seen[i] = true;
                stack.push([x, y, z]);
                let (mut held, mut body) = (false, Vec::new());
                while let Some(p) = stack.pop() {
                    body.push(p);
                    if (0..3).any(|a| p[a] == min[a] || p[a] == max[a]) {
                        held = true;
                    }
                    for (d, _) in SIDES {
                        let q = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
                        if (0..3).any(|a| q[a] < min[a] || q[a] > max[a]) {
                            continue;
                        }
                        let k = idx(q);
                        if full[k] && !seen[k] {
                            seen[k] = true;
                            stack.push(q);
                        }
                    }
                }
                if !held {
                    out.bodies += 1;
                    for p in body {
                        *out.floating.entry(bare(&name(p).unwrap_or_default()).to_owned()).or_default() += 1;
                        if out.where_floating.len() < 8 {
                            out.where_floating.push(p);
                        }
                    }
                }
            }
        }
    }
    let inside = |q: [i32; 3]| (0..3).all(|a| q[a] >= min[a] && q[a] <= max[a]);
    for (_, p, n) in &names {
        let probe = |q: [i32; 3]| -> Option<String> { if inside(q) { Some(name(q).unwrap_or_else(|| "minecraft:stone".to_owned())) } else { None } };
        if !supported(n, *p, &probe) {
            *out.unsupported.entry(bare(n).to_owned()).or_default() += 1;
            if out.where_unsupported.len() < 8 {
                out.where_unsupported.push(*p);
            }
        }
    }
    out
}

/// What `faults` found.
#[derive(Debug, Default)]
pub struct Faults {
    pub bodies: usize,
    pub floating: std::collections::BTreeMap<String, usize>,
    pub unsupported: std::collections::BTreeMap<String, usize>,
    pub where_floating: Vec<[i32; 3]>,
    pub where_unsupported: Vec<[i32; 3]>,
}

impl Faults {
    pub fn floating_blocks(&self) -> usize {
        self.floating.values().sum()
    }
    pub fn unsupported_blocks(&self) -> usize {
        self.unsupported.values().sum()
    }
}
