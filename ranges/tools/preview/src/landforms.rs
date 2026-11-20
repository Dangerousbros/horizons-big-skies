//! Stage 5's landform measures (docs/landforms.md): each kind's count per km2 of land over a tile, the distance from
//! a land point to the nearest notable thing (a landform site, an arch, a fall), and a few of each kind to visit.
use crate::continents::{DRY, World, arch, landform, ops, tile::SIZE};
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct Report {
    pub land_km2: f64,
    /// Each kind (family, name, landmark): its count, and a few world points.
    pub kinds: BTreeMap<(&'static str, &'static str, bool), (usize, Vec<[i32; 3]>)>,
    pub arches: usize,
    /// Arches by kind: sea, desert, natural bridge; and a few bridges' world points.
    pub arch_kinds: [usize; 3],
    pub bridges: Vec<[i32; 3]>,
    /// Undercuts (carve.rs) on an 8-block grid of world columns: alcoves' and sea caves' columns (km2 of their
    /// floor), and a few of each.
    pub alcove_km2: f64,
    pub sea_cave_km2: f64,
    pub alcoves: Vec<[i32; 3]>,
    /// The share of undercut columns open to the air (a way out at their height within 16 blocks).
    pub open: f64,
    pub sea_caves: Vec<[i32; 3]>,
    pub falls: usize,
    /// River islands (pieces whose middle holds one) and a few world points.
    pub islands: (usize, Vec<[i32; 3]>),
    /// Distance from a land point to the nearest notable thing: median, p90; and to the nearest landmark.
    pub nearest: [f64; 2],
    pub nearest_landmark: [f64; 2],
}

fn pct(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// The tile about the map's origin, its middle `share` across.
pub fn report(world: &Arc<World>, share: f64) -> Report {
    world.home();
    let half = SIZE * share / 2.0;
    let (x0, z0, x1, z1) = (-half, -half, half, half);
    // land, on a 32-block grid of the map
    let mut land = 0usize;
    let mut points = Vec::new();
    let mut rng = ops::Rng::new(ops::mix(&[world.seed(), 0x1A_4D]));
    let step = 32.0;
    let mut z = z0;
    while z < z1 {
        let mut x = x0;
        while x < x1 {
            let c = world.base_at_map(x, z);
            if c.water == DRY && c.ground >= 63.0 {
                land += 1;
                if rng.f64() < 0.05 {
                    points.push((x + rng.uniform(0.0, step), z + rng.uniform(0.0, step)));
                }
            }
            x += step;
        }
        z += step;
    }
    let land_km2 = land as f64 * step * step / 1e6;
    let sites = landform::sites(world, x0, z0, x1, z1);
    let mut kinds: BTreeMap<_, (usize, Vec<[i32; 3]>)> = BTreeMap::new();
    let mut notable: Vec<(f64, f64, bool)> = Vec::new();
    for s in &sites {
        let e = kinds.entry((s.kind.family(), s.kind.name(), s.landmark)).or_default();
        e.0 += 1;
        if e.1.len() < 6 {
            let (wx, wz) = world.unwarp(s.x, s.z);
            let g = world.column(wx as i32, wz as i32).ground;
            e.1.push([wx as i32, g as i32, wz as i32]);
        }
        notable.push((s.x, s.z, s.landmark));
    }
    // arches (world points; the map's are near enough for distances) and falls (tile 0's)
    let (wa, wb) = (world.unwarp(x0, z0), world.unwarp(x1, z1));
    let arches = arch::sites(world, wa.0 as i32, wa.1 as i32, wb.0 as i32, wb.1 as i32);
    let mut arch_kinds = [0usize; 3];
    let mut bridges = Vec::new();
    for a in &arches {
        let k = match a.kind {
            arch::Kind::Sea => 0,
            arch::Kind::Desert => 1,
            arch::Kind::Bridge => 2,
        };
        arch_kinds[k] += 1;
        if k == 2 && bridges.len() < 6 {
            bridges.push([a.centre[0] as i32, a.base as i32, a.centre[1] as i32]);
        }
        let (mx, mz) = world.map_point(a.centre[0] as i32, a.centre[1] as i32);
        notable.push((mx, mz, true));
    }
    let cell = world.tile(0, 0);
    let tile = cell.get().expect("tile 0 0");
    let mut falls = 0;
    for f in &tile.falls {
        let (fx, fz) = (f64::from(f[0]), f64::from(f[1]));
        if (x0..x1).contains(&fx) && (z0..z1).contains(&fz) && f[3] >= 6.0 {
            falls += 1;
            notable.push((fx, fz, f[3] >= 10.0));
        }
    }
    let mut islands = (0usize, Vec::new());
    for p in &tile.pieces {
        let (mx, mz) = (f64::from(p.a[0] + p.b[0]) / 2.0, f64::from(p.a[1] + p.b[1]) / 2.0);
        if (x0..x1).contains(&mx) && (z0..z1).contains(&mz) && landform::island(world.seed(), mx, mz, 0.0, p).is_some() {
            islands.0 += 1;
            if islands.1.len() < 6 && islands.0 % 7 == 1 {
                let (wx, wz) = world.unwarp(mx, mz);
                islands.1.push([wx as i32, p.level as i32, wz as i32]);
            }
        }
    }
    let (mut alcove, mut sea_cave, mut open) = (0usize, 0usize, 0usize);
    let open_at = |x: i32, z: i32, lo: f32, hi: f32| {
        (0..8).any(|k| {
            let a = k as f64 * std::f64::consts::TAU / 8.0;
            for s in 1..=16 {
                let (ex, ez) = (x + (a.cos() * s as f64).round() as i32, z + (a.sin() * s as f64).round() as i32);
                let e = world.column(ex, ez);
                if e.ground < hi - 1.0 {
                    return true;
                }
                if !(e.hollow[0] < e.hollow[1] && e.hollow[0] < hi - 1.0 && e.hollow[1] > lo + 1.0) {
                    return false;
                }
            }
            false
        })
    };
    let (mut alcoves, mut sea_caves) = (Vec::new(), Vec::new());
    let mut z = wa.1 as i32;
    while z < wb.1 as i32 {
        let mut x = wa.0 as i32;
        while x < wb.0 as i32 {
            let c = world.column(x, z);
            if c.hollow[0] < c.hollow[1] {
                let (n, at) = if c.hollow[0] < 63.0 { (&mut sea_cave, &mut sea_caves) } else { (&mut alcove, &mut alcoves) };
                *n += 1;
                if open_at(x, z, c.hollow[0], c.hollow[1]) {
                    open += 1;
                }
                if at.len() < 6 && *n % 40 == 1 {
                    at.push([x, c.hollow[0] as i32, z]);
                }
            }
            x += 8;
        }
        z += 8;
    }
    let nearest = |landmark: bool| {
        let mut d: Vec<f64> = points
            .iter()
            .map(|&(x, z)| {
                notable
                    .iter()
                    .filter(|n| !landmark || n.2)
                    .map(|n| (n.0 - x).hypot(n.1 - z))
                    .fold(f64::INFINITY, f64::min)
            })
            .collect();
        [pct(&mut d, 0.5), pct(&mut d, 0.9)]
    };
    Report {
        land_km2,
        kinds,
        arches: arches.len(),
        arch_kinds,
        bridges,
        alcove_km2: alcove as f64 * 64.0 / 1e6,
        sea_cave_km2: sea_cave as f64 * 64.0 / 1e6,
        alcoves,
        open: open as f64 / (alcove + sea_cave).max(1) as f64,
        sea_caves,
        falls, islands, nearest: nearest(false), nearest_landmark: nearest(true) }
}

pub fn print(seed: i64, r: &Report) {
    println!("seed {seed}: {:.0} km2 of land", r.land_km2);
    let mut family: BTreeMap<&str, usize> = BTreeMap::new();
    for ((f, name, landmark), (n, at)) in &r.kinds {
        *family.entry(f).or_default() += n;
        println!(
            "  {f:<6} {:<14}{} {:4}  {:6.2} a km2   e.g. {:?}",
            name,
            if *landmark { " (landmark)" } else { "           " },
            n,
            *n as f64 / r.land_km2,
            &at[..at.len().min(3)]
        );
    }
    for (f, n) in &family {
        println!("  family {f:<6} {:6.2} a km2", *n as f64 / r.land_km2);
    }
    println!("  arches {} ({:.2} a km2), falls of 6+ {} ({:.2} a km2)", r.arches, r.arches as f64 / r.land_km2, r.falls, r.falls as f64 / r.land_km2);
    println!(
        "  arches: sea {}, desert {}, natural bridges {} (e.g. {:?})",
        r.arch_kinds[0], r.arch_kinds[1], r.arch_kinds[2], &r.bridges[..r.bridges.len().min(3)]
    );
    println!(
        "  undercuts: {:.0}% open; alcoves {:.3} km2 of floor (e.g. {:?}), sea caves {:.3} km2 (e.g. {:?})",
        100.0 * r.open,
        r.alcove_km2,
        &r.alcoves[..r.alcoves.len().min(3)],
        r.sea_cave_km2,
        &r.sea_caves[..r.sea_caves.len().min(3)]
    );
    println!("  river island pieces {} (e.g. {:?})", r.islands.0, &r.islands.1[..r.islands.1.len().min(3)]);
    println!(
        "  nearest notable thing from a land point: median {:.0}, p90 {:.0} blocks; nearest landmark (or arch, or a fall of 10+): median {:.0}, p90 {:.0}",
        r.nearest[0], r.nearest[1], r.nearest_landmark[0], r.nearest_landmark[1]
    );
}
