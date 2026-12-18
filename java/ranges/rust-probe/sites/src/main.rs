//! Goldens for the Java port of the structure sites (`horizons.ranges.map.Sites`, check `SitesChoiceCheck`).
//!
//! `sites.rs` beside this crate is a copy of `ranges/native/continents/sites.rs` from the branch
//! `claude/ranges-structure-sites` (this tree has no sites.rs); the rest of the map is this tree's
//! `ranges/native/continents/`. The copy is compiled unchanged inside a small module (`shim`) whose `World` hands it
//! the map's columns, so it can be fed either:
//!
//! - `base`: the column without the landforms (`World::base_at_map` at the column's map point), the part of the column
//!   the Java port has today (and will keep as `World.baseAtMap`); the default, and what the check compares now;
//! - `full`: the full column (`World::cached_column`, with the landforms), for when the Java World has them.
//!
//! ranges-sites-probe [base|full] OUT
//!
//! Every line is one fact the Java check recomputes and compares as text: vanilla's chunk in a placement cell and the
//! choice (keep / move / drop) for 7 kinds over two seeds, the measures of the ground at vanilla's chunk and at the
//! chosen one, a `judge` at points off the chunk grid, and the preview's tally per kind. Floats are written as
//! floor(v * 1024) (they pass through the map's noise, whose libm last bits may differ between Rust and Java).

#[path = "../../../../../ranges/native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

/// What `sites.rs` sees as `super`: the map's Column and DRY, and a World of our own that reads base or full columns.
mod shim {
    pub use crate::continents::{Column, DRY};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::sync::Arc;

    pub struct World {
        pub inner: Arc<crate::continents::World>,
        pub full: bool,
        cache: RefCell<HashMap<(i32, i32), Column>>,
    }

    // (the probe is single-threaded; Arc<World> is only how sites.rs holds it)
    unsafe impl Sync for World {}
    unsafe impl Send for World {}

    impl World {
        pub fn new(seed: i64, full: bool) -> Arc<World> {
            Arc::new(World { inner: crate::continents::world(seed), full, cache: RefCell::new(HashMap::new()) })
        }

        pub fn cached_column(&self, x: i32, z: i32) -> Column {
            if self.full {
                return self.inner.cached_column(x, z);
            }
            *self.cache.borrow_mut().entry((x, z)).or_insert_with(|| {
                let (px, pz) = self.inner.map_point(x, z);
                self.inner.base_at_map(px, pz)
            })
        }
    }

    #[path = "../../sites.rs"]
    #[allow(dead_code)]
    pub mod sites;
}

use shim::sites::{self, Choice, Kind, Site};
use std::fmt::Write as _;

pub const SEEDS: [i64; 2] = [20261112, 7932];
/// Cells over +-HALF blocks (the preview's `sites` measure, smaller).
pub const HALF: i32 = 1600;

fn q(v: f32) -> i64 {
    (v as f64 * 1024.0).floor() as i64
}

fn site_line(s: &Site) -> String {
    format!(
        "{} {} {} {} {} {} {} {} {}",
        q(s.mean),
        q(s.spread),
        q(s.slope),
        q(s.steepest),
        q(s.to_water),
        s.stream as u8,
        s.wet as u8,
        q(s.edge),
        q(s.hollow)
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (mode, out) = match args.as_slice() {
        [_, mode, out] if mode == "base" || mode == "full" => (mode.clone(), out.clone()),
        _ => {
            eprintln!("usage: ranges-sites-probe base|full OUT");
            std::process::exit(2);
        }
    };
    let full = mode == "full";
    let mut s = String::new();
    writeln!(s, "# structure sites goldens (java/ranges/rust-probe/sites): ranges-sites-probe {mode}").unwrap();
    writeln!(s, "mode {mode}").unwrap();
    for (kind, salt, spacing, separation) in sites::SETS {
        writeln!(s, "set {} {salt} {spacing} {separation}", kind.name()).unwrap();
    }
    for seed in SEEDS {
        let world = shim::World::new(seed, full);
        writeln!(s, "seed {seed}").unwrap();
        for (kind, salt, spacing, separation) in sites::SETS {
            let rule = kind.rule();
            let cells = (HALF * 2 / (spacing * 16)).max(1) + 1;
            let g0 = (-HALF).div_euclid(spacing * 16);
            let (mut kept, mut moved, mut dropped) = (0, 0, 0);
            for gz in g0..g0 + cells {
                for gx in g0..g0 + cells {
                    let v = sites::potential_chunk(seed, salt, spacing, separation, gx, gz);
                    let cell = [gx * spacing, gz * spacing];
                    let choice = sites::choose(&world, kind, cell, spacing - separation, v);
                    let what = match choice {
                        Choice::Keep => {
                            kept += 1;
                            "keep".to_string()
                        }
                        Choice::Move([x, z]) => {
                            moved += 1;
                            format!("move {x} {z}")
                        }
                        Choice::Drop => {
                            dropped += 1;
                            "drop".to_string()
                        }
                    };
                    writeln!(s, "cell {} {gx} {gz} vanilla {} {} {what}", kind.name(), v[0], v[1]).unwrap();
                    let [x, z] = sites::centre(v);
                    let before = sites::survey(&world, x, z, rule.radius);
                    writeln!(s, "site {} {} {} {} {}", kind.name(), x, z, sites::passes(&before, &rule) as u8, site_line(&before))
                        .unwrap();
                    if let Choice::Move(m) = choice {
                        let [x, z] = sites::centre(m);
                        let after = sites::survey(&world, x, z, rule.radius);
                        writeln!(s, "site {} {} {} {} {}", kind.name(), x, z, sites::passes(&after, &rule) as u8, site_line(&after))
                            .unwrap();
                    }
                }
            }
            writeln!(s, "tally {} {seed} kept {kept} moved {moved} dropped {dropped}", kind.name()).unwrap();
            // judge at points off the chunk grid (another mod's question)
            for i in 0..8 {
                let (x, z) = (-1500 + i * 397, 1400 - i * 353);
                let (ok, site) = sites::judge(&world, kind, x, z);
                writeln!(s, "judge {} {x} {z} {} {}", kind.name(), ok as u8, site_line(&site)).unwrap();
            }
        }
    }
    // the kinds' names both ways
    for kind in Kind::ALL {
        writeln!(s, "kind {}", kind.name()).unwrap();
    }
    for name in ["minecraft:villages", "minecraft:pillager_outposts", "minecraft:desert_pyramids", "minecraft:jungle_temples",
        "minecraft:igloos", "minecraft:swamp_huts", "minecraft:abandoned_camp", "minecraft:strongholds", "minecraft:mineshafts"]
    {
        writeln!(s, "of_set {name} {}", Kind::of_set(name).map_or("none", |k| k.name())).unwrap();
    }
    for name in ["minecraft:village_taiga", "village_plains", "minecraft:pillager_outpost", "minecraft:desert_pyramid",
        "minecraft:jungle_pyramid", "minecraft:igloo", "minecraft:swamp_hut", "minecraft:abandoned_camp_taiga",
        "minecraft:stronghold", "minecraft:trail_ruins"]
    {
        writeln!(s, "of_structure {name} {}", Kind::of_structure(name).map_or("none", |k| k.name())).unwrap();
    }
    // vanilla's placement over many cells (exact)
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (_, salt, spacing, separation) in sites::SETS {
        for gz in -40..40 {
            for gx in -40..40 {
                let [x, z] = sites::potential_chunk(SEEDS[0], salt, spacing, separation, gx, gz);
                for v in [x, z] {
                    for b in v.to_le_bytes() {
                        h ^= b as u64;
                        h = h.wrapping_mul(0x100_0000_01b3);
                    }
                }
            }
        }
    }
    writeln!(s, "potential {h:016x}").unwrap();
    std::fs::write(&out, s).expect("write");
    println!("wrote {out}");
}
