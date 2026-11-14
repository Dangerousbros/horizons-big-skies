//! River valleys, waterfalls and beds: water runs unbroken over each fall (on the map and once the engine has
//! interpolated its densities), no one material makes most of the rivers' beds, and lowland rivers lie on floodplains.
#[path = "../../../native/continents/mod.rs"]
#[allow(dead_code)]
mod continents;

use continents::{
    Column, DRY,
    tile::{Segment, Tile},
    valley,
};
use std::collections::HashMap;

const SEED: i64 = 20261112;

fn column_at(world: &continents::World, p: [f64; 2]) -> (i32, i32, Column) {
    let (x, z) = world.unwarp(p[0], p[1]);
    let (x, z) = (x.round() as i32, z.round() as i32);
    (x, z, world.column(x, z))
}

/// The ground as the world has it at a column: down to a river's floor, up to its banks.
fn surface(c: &Column) -> f64 {
    let mut g = f64::from(c.ground);
    if c.floor < f32::MAX {
        g = g.min(f64::from(c.floor));
    }
    if c.bank != DRY {
        g = g.max(f64::from(c.bank));
    }
    g
}

/// The engine's density at a block of a column, roughly (terrain.rs: the terrain cut to the floor, built to the bank).
fn density(c: &Column, y: f64) -> f64 {
    let terrain = (f64::from(c.ground) - y) / 16.0;
    let carve = ((f64::from(c.floor).min(1000.0) - y) / 16.0).clamp(-64.0, 64.0);
    let bank = if c.bank == DRY {
        -64.0
    } else {
        ((f64::from(c.bank) - y).min(y - (f64::from(c.bank) - 12.0)) / 16.0).clamp(-64.0, 64.0)
    };
    terrain.min(carve).max(bank)
}

/// Whether a block is air once the densities are interpolated on the engine's 4x8x4 lattice.
fn open(world: &continents::World, seen: &mut HashMap<(i32, i32), Column>, x: i32, y: i32, z: i32) -> bool {
    let (x0, y0, z0) = (x.div_euclid(4) * 4, y.div_euclid(8) * 8, z.div_euclid(4) * 4);
    let (fx, fy, fz) = (f64::from(x - x0) / 4.0, f64::from(y - y0) / 8.0, f64::from(z - z0) / 4.0);
    let mut d = 0.0;
    for (dx, wx) in [(0, 1.0 - fx), (4, fx)] {
        for (dz, wz) in [(0, 1.0 - fz), (4, fz)] {
            let c = *seen.entry((x0 + dx, z0 + dz)).or_insert_with(|| world.column(x0 + dx, z0 + dz));
            for (dy, wy) in [(0, 1.0 - fy), (8, fy)] {
                d += wx * wz * wy * density(&c, f64::from(y0 + dy));
            }
        }
    }
    d <= 0.0
}

/// Points a block apart along pieces, from `from` blocks to `to` blocks of the way along them.
fn line(pieces: &[Segment], from: f64, to: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let mut run = 0.0;
    for g in pieces {
        let (a, b) = (g.a.map(f64::from), g.b.map(f64::from));
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let mut t = (from - run).max(0.0);
        while t < len && run + t < to {
            out.push([a[0] + (b[0] - a[0]) * t / len, a[1] + (b[1] - a[1]) * t / len]);
            t += 1.0;
        }
        run += len;
    }
    out
}

fn stretches(t: &Tile) -> impl Iterator<Item = &[Segment]> {
    t.links.iter().map(|l| &t.segments[l.first as usize..l.last as usize])
}

#[test]
fn water_runs_unbroken_over_falls() {
    let world = continents::world(SEED);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let close = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 1.0;
    let (mut falls, mut blocks, mut dry, mut shut, mut worst) = (0, 0, 0, 0, (0, String::new()));
    let mut seen = HashMap::new();
    // the tallest falls, whose water runs most of the way across a tile
    for f in t.falls.iter().take(80) {
        let lip = [f[0], f[1]];
        let Some(below) = stretches(t).find(|s| close(s[0].a, lip) && s[0].drop > 0.0 && !s[0].still) else {
            continue;
        };
        let Some(above) = stretches(t)
            .filter(|s| close(s[s.len() - 1].b, lip) && s[0].level > below[0].level && !s[0].dry)
            .max_by(|a, b| a[0].flow.total_cmp(&b[0].flow))
        else {
            continue;
        };
        falls += 1;
        let run: f64 = above.iter().map(|g| f64::from(g.b[0] - g.a[0]).hypot(f64::from(g.b[1] - g.a[1]))).sum();
        let points: Vec<[f64; 2]> = line(above, run - 60.0, run).into_iter().chain(line(below, 0.0, 60.0)).collect();
        let mut gap = 0;
        for p in points {
            let (x, z, c) = column_at(&world, p);
            blocks += 1;
            // water over the ground here, and air for it once the engine has built the ground
            let wet = c.water != DRY && f64::from(c.water) > surface(&c);
            let air = wet && open(&world, &mut seen, x, c.water.ceil() as i32 - 1, z);
            dry += usize::from(!wet);
            shut += usize::from(wet && !air);
            gap = if air { 0 } else { gap + 1 };
            if gap > worst.0 {
                worst = (gap, format!("at {x} {z} below the fall at {:?}: {c:?}", world.unwarp(lip[0].into(), lip[1].into())));
            }
        }
    }
    println!("{falls} falls, {blocks} blocks: {dry} dry, {shut} filled in, longest gap {} {}", worst.0, worst.1);
    assert!(falls >= 40, "only {falls} falls found");
    // the warp's inverse is approximate: a column can land on a channel's edge, but never a run of them
    assert!(worst.0 <= 3, "a gap of {} blocks {}", worst.0, worst.1);
    assert!((dry + shut) * 100 <= blocks * 2, "{dry} dry and {shut} filled of {blocks}");
}

#[test]
fn beds_are_mixed() {
    let world = continents::world(SEED);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let mut count = [0usize; 8];
    for (i, pieces) in stretches(t).enumerate() {
        if i % 7 != 0 || pieces[0].dry || pieces[0].still {
            continue;
        }
        for g in pieces.iter().step_by(3) {
            let (a, b) = (g.a.map(f64::from), g.b.map(f64::from));
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dz).max(1e-6);
            let half = f64::from(g.half).max(valley::MIN_HALF);
            for o in [-0.6, 0.0, 0.6] {
                let p = [(a[0] + b[0]) / 2.0 - dz / len * o * half, (a[1] + b[1]) / 2.0 + dx / len * o * half];
                let (_, _, c) = column_at(&world, p);
                if c.water != DRY && c.bed != 0 && f64::from(c.water) > surface(&c) {
                    count[c.bed as usize] += 1;
                }
            }
        }
    }
    let wet: usize = count.iter().sum();
    let names = ["", "", "", "gravel", "sand", "clay", "mud", "stone"];
    let shares: Vec<String> =
        (3..8).map(|b| format!("{} {:.0}%", names[b], 100.0 * count[b] as f64 / wet.max(1) as f64)).collect();
    println!("{wet} wet river columns: {}", shares.join(", "));
    assert!(wet > 5_000, "only {wet} wet columns");
    for b in 3..8 {
        assert!(count[b] * 10 <= wet * 6, "{} is {} of {wet} beds", names[b], count[b]);
    }
    for b in [continents::GRAVEL, continents::SAND, continents::CLAY] {
        assert!(count[b as usize] * 20 >= wet, "too little {}", names[b as usize]);
    }
}

#[test]
fn lowland_rivers_lie_on_floodplains() {
    let world = continents::world(SEED);
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let (mut checked, mut plains) = (0, 0);
    for pieces in stretches(t) {
        let g = &pieces[pieces.len() / 2];
        let plain = valley::floodplain(g);
        if g.still || g.dry || g.braid > 0.3 || f64::from(g.flow) < 25.0 || plain < 12.0 || g.level < 66.0 {
            continue;
        }
        let (a, b) = (g.a.map(f64::from), g.b.map(f64::from));
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dz).max(1e-6);
        let off = f64::from(g.half).max(valley::MIN_HALF) + 8.0 + 0.5 * plain;
        for side in [-1.0, 1.0] {
            let p = [(a[0] + b[0]) / 2.0 - dz / len * off * side, (a[1] + b[1]) / 2.0 + dx / len * off * side];
            let (_, _, c) = column_at(&world, p);
            if c.water != DRY {
                continue;
            }
            checked += 1;
            // a block or few over the water
            let rise = surface(&c) - f64::from(g.level);
            plains += usize::from((0.0..=4.0).contains(&rise));
        }
    }
    println!("{plains} of {checked} points beside lowland rivers on their floodplains");
    assert!(checked > 200, "only {checked} points");
    assert!(plains * 10 >= checked * 7, "{plains} of {checked} on a floodplain");
}
