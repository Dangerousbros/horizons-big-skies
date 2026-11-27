//! Playtest 5's terrain measures (`ranges-preview terrain SEED...`), over the middle 8 km of tile 0 0 at 4 blocks:
//! - **pits**: dry closed hollows in the map's ground (filled from the water and the square's edge, the hollows 3+
//!   blocks deep), and how sheer their sides are;
//! - **raised channels**: stream columns (over 66) whose water's surface stands more than a block over the median
//!   ground 8–24 blocks out to one side (across the current), or to both;
//! - **summits**: peaks (highest within 64 blocks, 60+ over the sea) and how many are flat-topped (the ground within
//!   3 blocks of the top covers 1600 m² or more), and how many stand at the cap;
//! - **relief variety**: the relief within 64 blocks at each land point (flat under 4, rolling 4–12, hilly 12–32,
//!   steep over 32), and the spread of its median between 512-block regions;
//! - **coasts**: land points on the sea's edge by kind (plunging cliffs 8+ over the sea with water 2+ deep at their
//!   foot, high shores, low shores) and by cover (sand, gravel, rock).
use crate::continents::{self, Column, DRY, World, ops, surface};
use crate::render::sample;
use std::collections::BinaryHeap;
use std::sync::Arc;

const SIZE: f64 = 8192.0;
const STEP: f64 = 4.0;

pub struct Report {
    pub pits: usize,
    pub pit_area: f64,
    pub pit_sheer: usize,
    pub pit_deep: usize,
    /// The tile's links, its stream heads (links nothing runs into) and the catchments (cells) of its mouths p50, p90, max.
    pub links: usize,
    /// falls (6+) straight into the sea, and where (world x z, drop)
    pub sea_falls: usize,
    pub sea_falls_at: Vec<(i32, i32, f32)>,
    pub heads: usize,
    pub mouths: [f32; 3],
    pub deep_at: Vec<(i32, i32, f64, f64)>,
    pub pits_at: Vec<(i32, i32, f64, f64)>,
    pub streams: usize,
    pub raised_one: usize,
    pub raised_both: usize,
    pub raised_at: Vec<(i32, i32, f64)>,
    pub summits: usize,
    pub flat_tops: usize,
    /// The same, counting what the shattered summits (continents::summits) stand on the tops.
    pub flat_tops_detail: usize,
    pub capped: usize,
    pub flat_at: Vec<(i32, i32, f64, f64)>,
    pub summit_area: [f64; 3],
    pub relief_classes: [f64; 4],
    pub region_relief: [f64; 3],
    pub region_mix: f64,
    pub coast: [usize; 4],
    pub coast_cover: [usize; 4],
    pub cliffs_at: Vec<(i32, i32)>,
}

fn pct(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() { f64::NAN } else { ops::percentile(v, q) }
}

fn note<T>(v: &mut Vec<T>, item: T, far: impl Fn(&T) -> bool) {
    if v.len() < 8 && v.iter().all(far) {
        v.push(item);
    }
}

pub fn report(world: &Arc<World>) -> Report {
    let (cx, cz) = crate::measure::tile_centre(world);
    let n = (SIZE / STEP) as usize;
    let (x0, z0) = (cx - SIZE / 2.0, cz - SIZE / 2.0);
    let cols = sample(world, x0, z0, n, STEP);
    let at = |k: usize| ((x0 + (k % n) as f64 * STEP).floor() as i32, (z0 + (k / n) as f64 * STEP).floor() as i32);
    let wet: Vec<bool> = cols.iter().map(|c| c.water != DRY || c.ground < 63.0).collect();
    let g: Vec<f64> = cols.iter().map(|c| f64::from(c.ground)).collect();
    // the water's level where wet (the sea's 63), the ground elsewhere
    let surf: Vec<f64> = cols.iter().zip(&wet).map(|(c, &w)| if !w { f64::from(c.ground) } else if c.water != DRY { f64::from(c.water) } else { 63.0 }).collect();
    let mut r = Report {
        pits: 0, pit_area: 0.0, pit_sheer: 0, links: 0, sea_falls: 0, sea_falls_at: vec![], heads: 0, mouths: [0.0; 3], pit_deep: 0, deep_at: vec![], pits_at: vec![], streams: 0, raised_one: 0, raised_both: 0, raised_at: vec![],
        summits: 0, flat_tops: 0, flat_tops_detail: 0, capped: 0, flat_at: vec![], summit_area: [0.0; 3], relief_classes: [0.0; 4],
        region_relief: [0.0; 3], region_mix: 0.0, coast: [0; 4], coast_cover: [0; 4], cliffs_at: vec![],
    };

    // ---- pits: a priority flood from the water and the edge; dry hollows 3+ deep
    {
        #[derive(PartialEq)]
        struct Q(f64, usize);
        impl Eq for Q {}
        impl PartialOrd for Q {
            fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) }
        }
        impl Ord for Q {
            fn cmp(&self, o: &Self) -> std::cmp::Ordering { o.0.total_cmp(&self.0).then(o.1.cmp(&self.1)) }
        }
        let mut filled = vec![f64::INFINITY; n * n];
        let mut heap = BinaryHeap::new();
        for k in 0..n * n {
            let (i, j) = (k / n, k % n);
            if wet[k] || i == 0 || j == 0 || i == n - 1 || j == n - 1 {
                filled[k] = surf[k];
                heap.push(Q(surf[k], k));
            }
        }
        while let Some(Q(h, k)) = heap.pop() {
            if h > filled[k] {
                continue;
            }
            let (i, j) = ((k / n) as i64, (k % n) as i64);
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (a, b) = (i + di, j + dj);
                if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                    continue;
                }
                let o = a as usize * n + b as usize;
                let v = surf[o].max(h);
                if v < filled[o] {
                    filled[o] = v;
                    heap.push(Q(v, o));
                }
            }
        }
        let mut seen = vec![false; n * n];
        for k in 0..n * n {
            if seen[k] || wet[k] || filled[k] - g[k] < 1.0 {
                continue;
            }
            let (mut stack, mut area, mut deepest, mut deep_k, mut sheer) = (vec![k], 0usize, 0.0f64, k, 0.0f64);
            seen[k] = true;
            while let Some(q) = stack.pop() {
                area += 1;
                let d = filled[q] - g[q];
                if d > deepest {
                    deepest = d;
                    deep_k = q;
                }
                let (i, j) = ((q / n) as i64, (q % n) as i64);
                for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (a, b) = (i + di, j + dj);
                    if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                        continue;
                    }
                    let o = a as usize * n + b as usize;
                    sheer = sheer.max((g[o] - g[q]).abs());
                    if !seen[o] && !wet[o] && filled[o] - g[o] >= 1.0 {
                        seen[o] = true;
                        stack.push(o);
                    }
                }
            }
            if deepest >= 3.0 && area >= 8 {
                r.pits += 1;
                r.pit_area += area as f64 * STEP * STEP;
                if sheer >= 8.0 {
                    r.pit_sheer += 1;
                }
                if deepest >= 8.0 {
                    r.pit_deep += 1;
                    let (x, z) = at(deep_k);
                    r.deep_at.push((x, z, deepest, area as f64 * STEP * STEP));
                }
                let (x, z) = at(deep_k);
                if std::env::var_os("RP_PITS").is_some() {
                    eprintln!("pit {x} {z} {deepest:.0} {:.0}", area as f64 * STEP * STEP);
                }
                r.pits_at.push((x, z, deepest, area as f64 * STEP * STEP));
            }
        }
    }

    r.pits_at.sort_by(|a, b| (b.3 * b.2).total_cmp(&(a.3 * a.2)));
    r.pits_at.truncate(10);
    r.deep_at.sort_by(|a, b| (b.3 * b.2).total_cmp(&(a.3 * a.2)));
    r.deep_at.truncate(10);
    // ---- raised channels: water over the median ground 8-24 blocks out to one side, or both
    {
        let stream_ks: Vec<usize> = (0..n * n)
            .filter(|&k| { let c = &cols[k]; c.channel != u32::MAX && c.water != DRY && c.water > 66.0 })
            .collect();
        let found: Vec<Option<(bool, bool)>> = par(&stream_ks, |&k| {
            let c = &cols[k];
            let len = c.current[0].hypot(c.current[1]);
            if len < 1e-4 {
                return None;
            }
            let (ux, uz) = (f64::from(c.current[0] / len), f64::from(c.current[1] / len));
            let (x, z) = at(k);
            let side = |s: f64| {
                let mut v: Vec<f64> = [8.0, 12.0, 16.0, 20.0, 24.0]
                    .iter()
                    .map(|&d| {
                        let o = world.column((f64::from(x) - uz * d * s).round() as i32, (f64::from(z) + ux * d * s).round() as i32);
                        if o.water != DRY { f64::from(o.water) } else { f64::from(o.ground) }
                    })
                    .collect();
                pct(&mut v, 0.5)
            };
            let w = f64::from(c.water);
            let (a, b) = (side(1.0) < w - 1.0, side(-1.0) < w - 1.0);
            Some((a || b, a && b))
        });
        for (&k, f) in stream_ks.iter().zip(found) {
            let Some((one, both)) = f else { continue };
            r.streams += 1;
            if one {
                r.raised_one += 1;
                let (x, z) = at(k);
                note(&mut r.raised_at, (x, z, f64::from(cols[k].water)), |p| (p.0 - x).abs() + (p.1 - z).abs() > 400);
            }
            if both {
                r.raised_both += 1;
            }
        }
    }

    // ---- summits and flat tops
    {
        let w = (64.0 / STEP) as usize;
        let mx = box_max(&g, n, 2 * w + 1);
        let mut taken = vec![false; n * n];
        let mut areas = Vec::new();
        for k in 0..n * n {
            if wet[k] || g[k] - 63.0 < 60.0 || g[k] < mx[k] || taken[k] {
                continue;
            }
            // the top: ground within 3 of the peak joined to it
            let top = g[k];
            let (mut stack, mut area) = (vec![k], 0usize);
            taken[k] = true;
            while let Some(q) = stack.pop() {
                area += 1;
                let (i, j) = ((q / n) as i64, (q % n) as i64);
                for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (a, b) = (i + di, j + dj);
                    if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                        continue;
                    }
                    let o = a as usize * n + b as usize;
                    if !taken[o] && !wet[o] && g[o] >= top - 3.0 && g[o] <= top + 0.01 {
                        taken[o] = true;
                        stack.push(o);
                    }
                }
            }
            let m2 = area as f64 * STEP * STEP;
            r.summits += 1;
            areas.push(m2);
            if m2 >= 1600.0 {
                r.flat_tops += 1;
                let (x, z) = at(k);
                note(&mut r.flat_at, (x, z, top, m2), |p| (p.0 - x).abs() + (p.1 - z).abs() > 600);
            }
            if top - 63.0 >= 245.0 {
                r.capped += 1;
            }
        }
        r.summit_area = [pct(&mut areas, 0.5), pct(&mut areas, 0.9), areas.iter().cloned().fold(0.0, f64::max)];
        // the same, over the ground with the summits' tors and frost-split blocks on it
        let g2: Vec<f64> = {
            let rows: Vec<usize> = (0..n).collect();
            let per: Vec<Vec<f64>> = std::thread::scope(|s| {
                let chunks: Vec<_> = rows
                    .chunks(n.div_ceil(16))
                    .map(|rs| {
                        let g = &g;
                        let wet = &wet;
                        s.spawn(move || {
                            rs.iter()
                                .flat_map(|&j| (0..n).map(move |i| j * n + i))
                                .map(|k| {
                                    if wet[k] || g[k] - 63.0 < 57.0 {
                                        return g[k];
                                    }
                                    let (x, z) = at(k);
                                    g[k] + continents::summits::height(world, x, z)
                                })
                                .collect::<Vec<f64>>()
                        })
                    })
                    .collect();
                chunks.into_iter().map(|h| h.join().unwrap()).collect()
            });
            per.into_iter().flatten().collect()
        };
        let mx2 = box_max(&g2, n, 2 * w + 1);
        let mut taken = vec![false; n * n];
        for k in 0..n * n {
            if wet[k] || g2[k] - 63.0 < 60.0 || g2[k] < mx2[k] || taken[k] {
                continue;
            }
            let top = g2[k];
            let (mut stack, mut area) = (vec![k], 0usize);
            taken[k] = true;
            while let Some(q) = stack.pop() {
                area += 1;
                let (i, j) = ((q / n) as i64, (q % n) as i64);
                for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (a, b) = (i + di, j + dj);
                    if a < 0 || b < 0 || a >= n as i64 || b >= n as i64 {
                        continue;
                    }
                    let o = a as usize * n + b as usize;
                    if !taken[o] && !wet[o] && g2[o] >= top - 3.0 && g2[o] <= top + 0.01 {
                        taken[o] = true;
                        stack.push(o);
                    }
                }
            }
            if area as f64 * STEP * STEP >= 1600.0 {
                r.flat_tops_detail += 1;
            }
        }
    }

    // ---- relief variety: within 64 blocks; regions of 512
    {
        let w = (64.0 / STEP) as usize + 1;
        let low: Vec<f64> = surf.iter().map(|&v| v).collect();
        let (mx, mn) = (box_max(&g, n, w), box_min(&low, n, w));
        let rel: Vec<f64> = (0..n * n).map(|k| mx[k] - mn[k]).collect();
        let land: Vec<usize> = (0..n * n).filter(|&k| !wet[k]).collect();
        let mut cls = [0usize; 4];
        for &k in &land {
            let v = rel[k];
            cls[if v < 4.0 { 0 } else if v < 12.0 { 1 } else if v < 32.0 { 2 } else { 3 }] += 1;
        }
        for i in 0..4 {
            r.relief_classes[i] = cls[i] as f64 / land.len().max(1) as f64;
        }
        let rs = (512.0 / STEP) as usize;
        let mut meds = Vec::new();
        let mut mixes = Vec::new();
        for ri in 0..n / rs {
            for rj in 0..n / rs {
                let mut v = Vec::new();
                let mut c = [0usize; 4];
                for i in ri * rs..(ri + 1) * rs {
                    for j in rj * rs..(rj + 1) * rs {
                        let k = i * n + j;
                        if !wet[k] {
                            v.push(rel[k]);
                            let x = rel[k];
                            c[if x < 4.0 { 0 } else if x < 12.0 { 1 } else if x < 32.0 { 2 } else { 3 }] += 1;
                        }
                    }
                }
                if v.len() * 2 < rs * rs {
                    continue;
                }
                meds.push(pct(&mut v, 0.5));
                // how mixed the region is: classes holding at least 10% of it
                mixes.push(c.iter().filter(|&&x| x * 10 >= v.len()).count() as f64);
            }
        }
        r.region_relief = [pct(&mut meds, 0.1), pct(&mut meds, 0.5), pct(&mut meds, 0.9)];
        r.region_mix = mixes.iter().sum::<f64>() / mixes.len().max(1) as f64;
    }

    // ---- coasts: land on the sea's edge
    {
        let sea = |k: usize| cols[k].water == DRY && cols[k].ground < 63.0;
        let edge: Vec<usize> = (0..n * n)
            .filter(|&k| {
                let (i, j) = (k / n, k % n);
                !wet[k] && i > 0 && j > 0 && i < n - 1 && j < n - 1 && [k - 1, k + 1, k - n, k + n].iter().any(|&o| sea(o))
            })
            .collect();
        let kinds: Vec<(usize, usize)> = par(&edge, |&k| {
            let c = &cols[k];
            let (x, z) = at(k);
            // the sea beside: its floor
            let floor = [k - 1, k + 1, k - n, k + n].iter().filter(|&&o| sea(o)).map(|&o| f64::from(cols[o].ground)).fold(f64::INFINITY, f64::min);
            let h = f64::from(c.ground) - 63.0;
            let kind = if h >= 8.0 && floor <= 61.0 { 0 } else if h >= 8.0 { 1 } else if h >= 3.0 { 2 } else { 3 };
            let code = surface::land_cover(world, x, z);
            let cover = if code < 0.0 {
                0
            } else if code == f64::from(continents::GRAVEL) || code == surface::COBBLESTONE || code == surface::MOSSY_COBBLESTONE {
                1
            } else if surface::stony(code) {
                2
            } else {
                3
            };
            (kind, cover)
        });
        for (&k, (kind, cover)) in edge.iter().zip(kinds) {
            r.coast[kind] += 1;
            r.coast_cover[cover] += 1;
            if kind == 0 {
                let (x, z) = at(k);
                note(&mut r.cliffs_at, (x, z), |p| (p.0 - x).abs() + (p.1 - z).abs() > 600);
            }
        }
    }
    {
        let cell = world.tile(0, 0);
        let t = cell.get().unwrap();
        let mut fed = vec![false; t.links.len()];
        for l in &t.links {
            if l.down != u32::MAX {
                fed[l.down as usize] = true;
            }
        }
        r.links = t.links.len();
        for f in &t.falls {
            if f[3] >= 6.0 && f[2] - f[3] <= 63.5 {
                r.sea_falls += 1;
                if r.sea_falls_at.len() < 8 {
                    let (x, z) = world.unwarp(f64::from(f[0]), f64::from(f[1]));
                    r.sea_falls_at.push((x as i32, z as i32, f[3]));
                }
            }
        }
        r.heads = fed.iter().filter(|f| !**f).count();
        let mut m: Vec<f32> = t.links.iter().filter(|l| l.down == u32::MAX).map(|l| l.area).collect();
        m.sort_by(f32::total_cmp);
        if !m.is_empty() {
            r.mouths = [m[m.len() / 2], m[m.len() * 9 / 10], m[m.len() - 1]];
        }
    }
    r
}

/// A max filter over a square `size` across (separable).
fn box_max(a: &[f64], n: usize, size: usize) -> Vec<f64> {
    box_pick(a, n, size, true)
}
fn box_min(a: &[f64], n: usize, size: usize) -> Vec<f64> {
    box_pick(a, n, size, false)
}
fn box_pick(a: &[f64], n: usize, size: usize, max: bool) -> Vec<f64> {
    let r = size / 2;
    let pick = |x: f64, y: f64| if max { x.max(y) } else { x.min(y) };
    let line = |src: &[f64], out: &mut [f64], stride: usize, base: usize| {
        // a deque-free sliding window: blocks of r (van Herk)
        let w = 2 * r + 1;
        let len = n;
        let get = |t: usize| src[base + t * stride];
        let init = if max { f64::MIN } else { f64::MAX };
        let mut g = vec![init; len + w];
        let mut h = vec![init; len + w];
        let padded = |t: i64| if t < 0 || t >= len as i64 { init } else { get(t as usize) };
        let total = len + w;
        for b in (0..total).step_by(w) {
            let mut m = init;
            for t in b..(b + w).min(total) {
                m = pick(m, padded(t as i64 - r as i64));
                g[t] = m;
            }
            let mut m = init;
            for t in (b..(b + w).min(total)).rev() {
                m = pick(m, padded(t as i64 - r as i64));
                h[t] = m;
            }
        }
        for t in 0..len {
            // window [t - r, t + r] in source = padded indices [t, t + 2r]
            out[base + t * stride] = pick(h[t], g[(t + 2 * r).min(total - 1)]);
        }
    };
    let mut tmp = vec![0.0; n * n];
    for i in 0..n {
        line(a, &mut tmp, 1, i * n);
    }
    let mut out = vec![0.0; n * n];
    for j in 0..n {
        line(&tmp, &mut out, n, j);
    }
    out
}

/// `f` over the items on all cores, in order.
fn par<T: Sync, R: Send + Default + Clone>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let mut out = vec![R::default(); items.len()];
    let threads = std::thread::available_parallelism().map_or(4, |t| t.get());
    let per = items.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (chunk, part) in out.chunks_mut(per).zip(items.chunks(per)) {
            let f = &f;
            s.spawn(move || {
                for (o, it) in chunk.iter_mut().zip(part) {
                    *o = f(it);
                }
            });
        }
    });
    out
}

pub fn print(seed: i64, r: &Report) {
    println!("seed {seed}: terrain (middle 8 km of tile 0 0, every 4 blocks)");
    println!("  streams (whole tile): {} links, {} heads; mouths' catchments p50 {:.4} p90 {:.4} max {:.4}", r.links, r.heads, r.mouths[0], r.mouths[1], r.mouths[2]);
    println!("  falls into the sea (6+, whole tile): {}   e.g. {:?}", r.sea_falls, r.sea_falls_at.iter().map(|f| format!("{} {} drop {:.0}", f.0, f.1, f.2)).collect::<Vec<_>>());
    println!("  dry pits in the map (3+ deep, 128+ m2): {} ({:.0} m2; {} with a sheer side; {} 8+ deep)   e.g. {:?}", r.pits, r.pit_area, r.pit_sheer, r.pit_deep,
        r.pits_at.iter().map(|p| format!("{} {} d{:.0} {:.0}m2", p.0, p.1, p.2, p.3)).collect::<Vec<_>>());
    println!("    8+ deep e.g. {:?}", r.deep_at.iter().map(|p| format!("{} {} d{:.0} {:.0}m2", p.0, p.1, p.2, p.3)).collect::<Vec<_>>());
    println!("  channels over their surroundings (water > median ground 8-24 out, by 1+): one side {} ({:.2}%), both {} ({:.2}%) of {} stream samples   e.g. {:?}",
        r.raised_one, 100.0 * r.raised_one as f64 / r.streams.max(1) as f64, r.raised_both, 100.0 * r.raised_both as f64 / r.streams.max(1) as f64, r.streams,
        r.raised_at.iter().map(|p| format!("{} {} w{:.0}", p.0, p.1, p.2)).collect::<Vec<_>>());
    println!("  summits (60+ over the sea, highest within 64): {}; flat-topped (1600+ m2 within 3 of the top): {} ({:.0}%; counting the shattered summits' tors and blocks {:.0}%); at the cap (245+): {}; top area median / p90 / max {:.0} / {:.0} / {:.0} m2   e.g. {:?}",
        r.summits, r.flat_tops, 100.0 * r.flat_tops as f64 / r.summits.max(1) as f64, 100.0 * r.flat_tops_detail as f64 / r.summits.max(1) as f64, r.capped, r.summit_area[0], r.summit_area[1], r.summit_area[2],
        r.flat_at.iter().map(|p| format!("{} {} y{:.0} {:.0}m2", p.0, p.1, p.2, p.3)).collect::<Vec<_>>());
    println!("  relief within 64: flat <4 {:.1}%, rolling 4-12 {:.1}%, hilly 12-32 {:.1}%, steep 32+ {:.1}%; 512-block regions' median p10 / p50 / p90 {:.0} / {:.0} / {:.0}; classes over 10% a region {:.2}",
        100.0 * r.relief_classes[0], 100.0 * r.relief_classes[1], 100.0 * r.relief_classes[2], 100.0 * r.relief_classes[3],
        r.region_relief[0], r.region_relief[1], r.region_relief[2], r.region_mix);
    let t = r.coast.iter().sum::<usize>().max(1) as f64;
    let tc = r.coast_cover.iter().sum::<usize>().max(1) as f64;
    println!("  coast edge: plunging cliffs {:.1}%, high shore over shallows {:.1}%, mid 3-8 {:.1}%, low {:.1}% ({} points); cover: biome (sand) {:.1}%, gravel/cobble {:.1}%, rock {:.1}%, other {:.1}%   cliffs e.g. {:?}",
        100.0 * r.coast[0] as f64 / t, 100.0 * r.coast[1] as f64 / t, 100.0 * r.coast[2] as f64 / t, 100.0 * r.coast[3] as f64 / t, t,
        100.0 * r.coast_cover[0] as f64 / tc, 100.0 * r.coast_cover[1] as f64 / tc, 100.0 * r.coast_cover[2] as f64 / tc, 100.0 * r.coast_cover[3] as f64 / tc,
        r.cliffs_at);
}

#[allow(dead_code)]
fn _unused(_: Column) {}
