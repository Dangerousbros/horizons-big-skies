//! What Horizon Wilds hears of the streams (its river sound goes by width and current: horizon-wilds rivers.rs):
//! the widths Ranges' senses report for them (senses.rs `width_for`, by the area a channel drains), the water's own
//! width, and the channels' currents, by length along the river network of tile 0 0; its falls' drops; and the
//! streams and falls the senses report round a place (a camera: how far off each is).
use crate::continents::{World, senses, tile::Tile};
use std::sync::Arc;

/// senses.rs `width_for` (private there): a stream's width (blocks) for the area it drains (km2).
fn width_for(area: f32) -> f32 {
    (1.0 + 14.0 * area.max(0.0).sqrt()).min(24.0)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How wide Wilds hears a stream (a copy of horizon-wilds rivers.rs `gorge`: a fast river heard wider, a still one
/// narrower), and where its beds cross (`RUSH`, `ROAR` there): keep them in step.
fn heard(width: f32, speed: f32) -> f32 {
    width * (1.0 + 0.35 * smoothstep(0.8, 2.0, speed) * smoothstep(4.0, 6.0, width) - 0.1 * (1.0 - smoothstep(0.3, 0.8, speed)))
}
const RUSH: (f32, f32) = (3.4, 4.6);
const ROAR: (f32, f32) = (4.7, 6.15);

/// The value at each share `qs` of the total weight, of `(value, weight)` pairs.
fn percentiles(mut v: Vec<(f32, f64)>, qs: &[f64]) -> Vec<f32> {
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = v.iter().map(|p| p.1).sum();
    qs.iter()
        .map(|q| {
            let mut run = 0.0;
            for &(x, w) in &v {
                run += w;
                if run >= q * total {
                    return x;
                }
            }
            v.last().map_or(0.0, |p| p.0)
        })
        .collect()
}

const QS: [f64; 7] = [0.25, 0.5, 0.75, 0.85, 0.9, 0.95, 0.99];

fn line(name: &str, v: Vec<(f32, f64)>) {
    let max = v.iter().map(|p| p.0).fold(f32::MIN, f32::max);
    let p = percentiles(v, &QS);
    println!(
        "  {name:<34} p25 {:5.2}  p50 {:5.2}  p75 {:5.2}  p85 {:5.2}  p90 {:5.2}  p95 {:5.2}  p99 {:5.2}  max {max:5.2}",
        p[0], p[1], p[2], p[3], p[4], p[5], p[6]
    );
}

pub fn run(world: &Arc<World>, at: &[(f64, Option<f64>, f64)]) {
    world.home();
    let cell = world.tile(0, 0);
    let t: &Tile = cell.get().unwrap();
    // each piece's length, the width the senses report for its link, its water's width, its link's current
    let mut pieces = Vec::new();
    for l in &t.links {
        for p in &t.pieces[l.first as usize..l.last as usize] {
            let len = f64::from((p.b[0] - p.a[0]).hypot(p.b[1] - p.a[1]));
            pieces.push((len, width_for(l.area), 2.0 * p.half, l.speed, l.area));
        }
    }
    let km: f64 = pieces.iter().map(|p| p.0).sum::<f64>() / 1000.0;
    println!("river network of tile 0 0: {} pieces, {km:.1} km (weights: length)", pieces.len());
    line("width the senses report (blocks)", pieces.iter().map(|p| (p.1, p.0)).collect());
    line("water's own width (blocks)", pieces.iter().map(|p| (p.2, p.0)).collect());
    line("current (blocks a second)", pieces.iter().map(|p| (p.3, p.0)).collect());
    line("width Wilds hears (by the current)", pieces.iter().map(|p| (heard(p.1, p.3), p.0)).collect());
    let total = km * 1000.0;
    let part = |f: &dyn Fn(f32) -> bool| 100.0 * pieces.iter().filter(|p| f(heard(p.1, p.3))).map(|p| p.0).sum::<f64>() / total;
    println!(
        "  heard: babble only {:.1}%, babble to rush {:.1}%, rush only {:.1}%, rush to roar {:.1}%, roar in full {:.1}% (of the length)",
        part(&|w| w <= RUSH.0),
        part(&|w| w > RUSH.0 && w < RUSH.1),
        part(&|w| w >= RUSH.1 && w <= ROAR.0),
        part(&|w| w > ROAR.0 && w < ROAR.1),
        part(&|w| w >= ROAR.1)
    );
    for (lo, hi) in [(0.0, 2.5), (2.5, 5.0), (5.0, 9.0), (9.0, 13.0), (13.0, 99.0)] {
        let sel: Vec<_> = pieces.iter().filter(|p| p.1 >= lo && p.1 < hi).collect();
        if sel.is_empty() {
            println!("  reported width {lo:>4}-{hi:<4}: none");
            continue;
        }
        let len: f64 = sel.iter().map(|p| p.0).sum();
        let speed = percentiles(sel.iter().map(|p| (p.3, p.0)).collect(), &[0.1, 0.5, 0.9]);
        let own = percentiles(sel.iter().map(|p| (p.2, p.0)).collect(), &[0.5]);
        println!(
            "  reported width {lo:>4}-{hi:<4}: {:5.1}% of the length; current p10 {:.2} p50 {:.2} p90 {:.2}; water's own width p50 {:.1}",
            100.0 * len / (km * 1000.0),
            speed[0],
            speed[1],
            speed[2],
            own[0]
        );
    }
    let share = |w: f32| 100.0 * pieces.iter().filter(|p| p.1 >= w).map(|p| p.0).sum::<f64>() / total;
    println!(
        "  length at least this wide (reported): {}",
        [2.5f32, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 16.0]
            .map(|w| format!("{w}: {:.1}%", share(w)))
            .join(", ")
    );
    // the fastest of the mid rivers (a gorge), and how fast a lowland one of their width runs
    let mut mid: Vec<_> = pieces.iter().filter(|p| (6.0..=8.5).contains(&p.1)).collect();
    mid.sort_by(|a, b| b.3.total_cmp(&a.3));
    if let Some(p) = mid.first() {
        println!("  fastest reported 6-8.5 wide: current {:.2}, width {:.1}, area {:.3} km2", p.3, p.1, p.4);
    }
    // the falls (tile.falls: drops of 4 blocks or more; the senses tell those of 10 or more), by count
    let drops: Vec<(f32, f64)> = t.falls.iter().map(|f| (f[3], 1.0)).collect();
    println!("falls of tile 0 0: {} (drop 4 or more), {} of 10 or more", drops.len(), drops.iter().filter(|d| d.0 >= 10.0).count());
    line("drop (blocks), every fall", drops.clone());
    line("drop (blocks), 10 or more", drops.iter().copied().filter(|d| d.0 >= 10.0).collect());
    let n = drops.len().max(1) as f64;
    println!(
        "  falls at least this tall: {}",
        [4.0f32, 5.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 40.0]
            .map(|h| format!("{h}: {:.1}%", 100.0 * drops.iter().filter(|d| d.0 >= h).count() as f64 / n))
            .join(", ")
    );
    for &(x, y, z) in at {
        let (xi, zi) = (x.floor() as i32, z.floor() as i32);
        let s = senses::senses(world, xi, zi);
        let here = world.cached_column(xi, zi);
        println!(
            "senses at {x} {} {z}: {} streams, {} falls; the ground here {:.1}, water {:.1}",
            y.map_or("-".into(), |y| y.to_string()),
            s.streams.len(),
            s.falls.len(),
            here.ground,
            here.water
        );
        for st in &s.streams {
            let d = (st.x - x as f32).hypot(st.z - z as f32);
            let dy = y.map_or(0.0, |y| st.y - y as f32);
            println!("  stream {d:5.0} blocks off (3d {:5.0}) at {:.0} {:.0} {:.0}: width {:.1}, current {:.2}, area {:.3} km2", d.hypot(dy), st.x, st.y, st.z, st.width, st.speed, st.area);
        }
        for f in s.falls.iter().take(6) {
            let d = (f.x - x as f32).hypot(f.z - z as f32);
            let dy = y.map_or(0.0, |y| f.y - y as f32);
            // (from the camera to the middle of the plunge: how far the ground stands over that line at most)
            let blocked = y.map(|y| {
                let mid = f.y + 0.5 * f.drop;
                (1..64)
                    .map(|i| {
                        let u = i as f64 / 64.0;
                        let (px, pz) = (x + (f64::from(f.x) - x) * u, z + (f64::from(f.z) - z) * u);
                        let line = y + (f64::from(mid) - y) * u;
                        f64::from(world.cached_column(px.floor() as i32, pz.floor() as i32).ground) - line
                    })
                    .fold(f64::MIN, f64::max)
            });
            println!(
                "  fall {d:6.0} blocks off (3d {:6.0}) at {:.0} {:.0} {:.0} (foot): drop {:.0}, width {:.1}{}",
                d.hypot(dy),
                f.x,
                f.y,
                f.z,
                f.drop,
                f.width,
                blocked.map_or(String::new(), |b| format!("; the ground at most {b:+.1} over the line to it"))
            );
        }
    }
}
