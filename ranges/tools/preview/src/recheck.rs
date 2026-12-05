//! `ranges-preview recheck SEED FILE`: the playtest's go.cmd places checked against this build's map. Each line of
//! FILE is `name kind x y z yaw pitch` (a go.ps1 camera and what it should show). The camera's target is where its
//! view meets the ground; the nearest thing of its kind to that target on this build is found, and the camera moved
//! with it (the same offset from it, the same height over its ground). Kinds: a landform's name with `_` for spaces
//! (`sand_spit`, `bench_lake`...), `bridge`, `arch`, `alcove`, `seacave`, `fall` (4+), `cascade` (12+ in all over a
//! few pieces), `seafall`, `cliff` (a plunging sea cliff), `stream`, `river` (7+ wide), `view` (left as it is).
use crate::continents::{DRY, World, arch, landform, tile::SIZE};
use std::sync::Arc;

/// How far to look for a place's kind (blocks); `RP_REACH` sets it.
fn reach() -> f64 {
    std::env::var("RP_REACH").ok().and_then(|v| v.parse().ok()).unwrap_or(900.0)
}

fn ground(world: &World, x: f64, z: f64) -> f64 {
    let c = world.column(x.floor() as i32, z.floor() as i32);
    f64::from(c.ground.max(if c.water > DRY { c.water } else { c.ground }))
}

/// Where a camera's view meets the ground (yaw 0 faces south, 90 west).
fn target(world: &World, [x, y, z]: [f64; 3], yaw: f64, pitch: f64) -> [f64; 3] {
    let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians().max(0.02));
    let d = [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()];
    let mut p = [x, y, z];
    for _ in 0..4000 {
        p = [p[0] + d[0] * 0.5, p[1] + d[1] * 0.5, p[2] + d[2] * 0.5];
        if p[1] <= ground(world, p[0], p[2]) {
            break;
        }
    }
    [p[0], ground(world, p[0], p[2]), p[2]]
}

/// The nearest candidate (world x z) to a point.
fn nearest(at: [f64; 3], cands: impl IntoIterator<Item = [f64; 2]>) -> Option<[f64; 2]> {
    cands
        .into_iter()
        .map(|c| ((c[0] - at[0]).hypot(c[1] - at[2]), c))
        .filter(|(d, _)| *d <= reach())
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c)| c)
}

fn find(world: &Arc<World>, kind: &str, at: [f64; 3]) -> Option<[f64; 2]> {
    let (mx, mz) = world.map_point(at[0] as i32, at[2] as i32);
    let box_ = |r: f64| (mx - r, mz - r, mx + r, mz + r);
    let (x0, z0, x1, z1) = (at[0] - reach(), at[2] - reach(), at[0] + reach(), at[2] + reach());
    // a grid of world columns about the target
    let grid = |step: usize, keep: &dyn Fn(i32, i32) -> bool| -> Vec<[f64; 2]> {
        let mut out = Vec::new();
        let r = 400;
        for z in (at[2] as i32 - r..at[2] as i32 + r).step_by(step) {
            for x in (at[0] as i32 - r..at[0] as i32 + r).step_by(step) {
                if keep(x, z) {
                    out.push([f64::from(x), f64::from(z)]);
                }
            }
        }
        out
    };
    match kind {
        "view" => Some([at[0], at[2]]),
        "bridge" | "arch" => {
            let a = arch::sites(world, x0 as i32, z0 as i32, x1 as i32, z1 as i32);
            nearest(at, a.iter().filter(|a| kind == "arch" || a.kind == arch::Kind::Bridge).map(|a| a.centre))
        }
        "alcove" | "seacave" => {
            let sea = kind == "seacave";
            nearest(at, grid(4, &|x, z| {
                let c = world.column(x, z);
                c.hollow[0] < c.hollow[1] && ((c.hollow[0] < 62.5) == sea)
            }))
        }
        "stream" | "river" => {
            let wide = kind == "river";
            nearest(at, grid(4, &|x, z| {
                let c = world.column(x, z);
                c.channel != u32::MAX && c.water > DRY && c.water > 64.0 && (!wide || c.to_water < -3.0 || {
                    // 7+ wide: water 3 blocks off on both sides across
                    let w = |dx: i32, dz: i32| world.column(x + dx, z + dz).water > DRY;
                    (w(3, 0) && w(-3, 0)) || (w(0, 3) && w(0, -3))
                })
            }))
        }
        "boulders" | "shingle" | "rocky" | "sandy" => {
            let want = match kind {
                "boulders" => crate::continents::Shore::Boulders,
                "shingle" => crate::continents::Shore::Shingle,
                "rocky" => crate::continents::Shore::Rocky,
                _ => crate::continents::Shore::Sand,
            };
            nearest(at, grid(4, &|x, z| {
                let c = world.column(x, z);
                if !(c.water <= DRY && c.ground >= 63.0 && c.ground < 66.0 && c.to_sea <= 4.0) {
                    return false;
                }
                let (px, pz) = world.map_point(x, z);
                crate::continents::shore_kind(world.seed(), px, pz, c.temperature) == want
            }))
        }
        "plain" => {
            let cell = world.tile(0, 0);
            let t = cell.get().unwrap();
            nearest(at, t.pieces.iter().filter(|p| p.plain >= 25.0).map(|p| {
                let (x, z) = world.unwarp(f64::from(p.a[0]), f64::from(p.a[1]));
                [x, z]
            }))
        }
        "cliff" => nearest(at, grid(4, &|x, z| {
            let c = world.column(x, z);
            c.water <= DRY && c.ground >= 71.0 && c.to_sea <= 3.0
        })),
        "fall" | "seafall" | "cascade" => {
            let cell = world.tile(0, 0);
            let t = cell.get().unwrap();
            // a cascade: the top of three steps within 30 blocks, 12 or more in all
            let steps = |f: &[f32; 4]| -> (usize, f32) {
                let near: Vec<&[f32; 4]> = t.falls.iter().filter(|g| (g[0] - f[0]).hypot(g[1] - f[1]) <= 30.0 && g[2] <= f[2]).collect();
                (near.len(), near.iter().map(|g| g[3]).sum())
            };
            let pick = |f: &[f32; 4]| match kind {
                "seafall" => f[3] >= 6.0 && f[2] - f[3] <= 63.5,
                "cascade" => f[3] >= 4.0 && { let (n, d) = steps(f); n >= 3 && d >= 12.0 },
                _ => f[3] >= 4.0,
            };
            let found = nearest(at, t.falls.iter().filter(|f| pick(f)).map(|f| {
                let (x, z) = world.unwarp(f64::from(f[0]), f64::from(f[1]));
                [x, z]
            }));
            // (a cascade's steps: where each is, its lip's level and its drop)
            if let (Some(p), "cascade") = (found, kind) {
                for f in &t.falls {
                    let (x, z) = world.unwarp(f64::from(f[0]), f64::from(f[1]));
                    if (x - p[0]).hypot(z - p[1]) <= 30.0 {
                        eprintln!("    step at {x:.0} {z:.0}: lip {:.0}, drop {:.0}", f[2], f[3]);
                    }
                }
            }
            found
        }
        name => {
            let name = name.replace('_', " ");
            let landmark = name.ends_with(" landmark");
            let name = name.trim_end_matches(" landmark");
            let (a, b, c, d) = box_(reach());
            let s = landform::sites(world, a, b, c, d);
            nearest(at, s.iter().filter(|s| s.kind.name() == name && (!landmark || s.landmark)).map(|s| {
                let (x, z) = world.unwarp(s.x, s.z);
                [x, z]
            }))
        }
    }
}

pub fn run(seed: i64, file: &str) -> Result<(), Box<dyn std::error::Error>> {
    let world = crate::continents::world(seed);
    let _ = SIZE;
    for line in std::fs::read_to_string(file)?.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.first().is_none_or(|w| w.starts_with('#')) {
            continue;
        }
        // a new place: `name kind x z [distance height]`: the nearest of its kind, a camera south-east of it
        if f.len() < 7 {
            let n = |i: usize, d: f64| f.get(i).map_or(d, |v| v.parse::<f64>().unwrap());
            let (name, kind) = (f[0], f[1]);
            let at = [n(2, 0.0), 0.0, n(3, 0.0)];
            let at = [at[0], ground(&world, at[0], at[2]), at[2]];
            let (dist, high) = (n(4, 40.0), n(5, 24.0));
            match find(&world, kind, at) {
                Some(p) => {
                    let g = ground(&world, p[0], p[1]);
                    let (cx, cz) = (p[0] + dist / 2f64.sqrt(), p[1] + dist / 2f64.sqrt());
                    let cy = (g + high).max(ground(&world, cx, cz) + 6.0);
                    let pitch = ((cy - g) / dist).atan().to_degrees();
                    println!("{name:16} {kind:14} near {:.0} {:.0} -> {:.0} {:.0} {:.0}	    \"{name}\" = \"{cx:.1} {cy:.1} {cz:.1} 135.0 {pitch:.1}\"", at[0], at[2], p[0], g, p[1]);
                }
                None => println!("{name:16} {kind:14} near {:.0} {:.0}: NONE within {}", at[0], at[2], reach()),
            }
            continue;
        }
        let n = |i: usize| f[i].parse::<f64>().unwrap();
        let (name, kind, cam, yaw, pitch) = (f[0], f[1], [n(2), n(3), n(4)], n(5), n(6));
        let t = target(&world, cam, yaw, pitch);
        match find(&world, kind, t) {
            Some(p) => {
                let shift = (p[0] - t[0]).hypot(p[1] - t[2]);
                let g = ground(&world, p[0], p[1]);
                let (cx, cz) = (p[0] + cam[0] - t[0], p[1] + cam[2] - t[2]);
                // (the camera at least its old height over the ground under it, and over the target's)
                let cy = (g + cam[1] - t[1]).max(ground(&world, cx, cz) + 4.0);
                let line = if shift < 12.0 {
                    format!("    \"{name}\" = \"{} {} {} {yaw:.1} {pitch:.1}\"", cam[0], cam[1], cam[2])
                } else {
                    format!("    \"{name}\" = \"{cx:.1} {cy:.1} {cz:.1} {yaw:.1} {pitch:.1}\"")
                };
                println!("{name:16} {kind:14} target {:.0} {:.0} {:.0} -> {:.0} {:.0} {:.0}, moved {shift:.0}\t{line}", t[0], t[1], t[2], p[0], g, p[1]);
            }
            None => println!("{name:16} {kind:14} target {:.0} {:.0} {:.0}: NONE within {}", t[0], t[1], t[2], reach()),
        }
    }
    Ok(())
}
