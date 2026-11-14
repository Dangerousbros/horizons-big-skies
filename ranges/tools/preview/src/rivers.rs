//! The rivers of a tile in numbers: its stretches by kind, how much they wind, their orders and its largest basins.
use crate::continents::{
    self,
    tile::{self, Segment, Tile, N, RIVER, SIZE},
};
use std::{collections::HashMap, time::Instant};

/// How far a stretch runs along its pieces, and from its start to its end.
fn lengths(pieces: &[Segment]) -> (f64, f64) {
    let run: f64 = pieces.iter().map(|s| f64::from(s.b[0] - s.a[0]).hypot(f64::from(s.b[1] - s.a[1]))).sum();
    let (a, b) = (pieces[0].a, pieces[pieces.len() - 1].b);
    (run, f64::from(b[0] - a[0]).hypot(f64::from(b[1] - a[1])))
}

pub fn report(seed: i64, tx: i32, tz: i32) {
    let world = continents::world(seed);
    let now = Instant::now();
    let cell = world.tile(tx, tz);
    let t = cell.get().expect("tile");
    println!("tile {tx} {tz} of seed {seed}: made in {:.2} s", now.elapsed().as_secs_f64());
    // a point of the tile's map as a block of the world
    let place = |p: [f32; 2]| {
        let (x, z) = world.unwarp(f64::from(p[0]) + f64::from(tx) * SIZE, f64::from(p[1]) + f64::from(tz) * SIZE);
        format!("{:.0} {:.0}", x, z)
    };
    summary(t, &place);
}

pub fn summary(t: &Tile, place: &dyn Fn([f32; 2]) -> String) {
    let (mut rivers, mut streams, mut washes, mut braided, mut still, mut pools) = (0, 0, 0, 0, 0, 0);
    let (mut run, mut chord, mut big_run, mut big_chord) = (0.0, 0.0, 0.0, 0.0);
    let mut orders = [0usize; 12];
    for l in &t.links {
        let pieces = &t.segments[l.first as usize..l.last as usize];
        let s = &pieces[0];
        if s.still && s.order == 0 {
            still += 1;
            continue;
        }
        if s.dry {
            washes += 1;
        }
        if s.braid > 0.3 {
            braided += 1;
        }
        if s.pool > 0.0 {
            pools += 1;
        }
        if f64::from(s.flow) >= RIVER {
            rivers += 1;
        } else {
            streams += 1;
        }
        orders[(s.order as usize).min(11)] += 1;
        let (r, c) = lengths(pieces);
        run += r;
        chord += c;
        if f64::from(s.flow) >= RIVER && !s.still {
            big_run += r;
            big_chord += c;
        }
    }
    println!(
        "{} links, {} pieces ({:.1} a link); {streams} streams, {rivers} rivers, {washes} washes, {braided} braided, \
         {pools} plunge pools; {} oxbow lakes ({still} links); {} deltas; {} waterfalls",
        t.links.len(),
        t.segments.len(),
        t.segments.len() as f64 / t.links.len().max(1) as f64,
        t.oxbows,
        t.deltas.len(),
        t.waterfalls
    );
    println!(
        "sinuosity (run over straight line): all {:.3}, rivers {:.3}",
        run / chord.max(1.0),
        big_run / big_chord.max(1.0)
    );
    let shown: Vec<String> = orders.iter().enumerate().skip(1).filter(|&(_, &n)| n > 0).map(|(o, n)| format!("{o}:{n}")).collect();
    println!("links by Strahler order: {}", shown.join(" "));
    // the mouths: rivers reaching the sea, by flow, and the sea's depth (blocks) just off them
    let cell = |p: [f32; 2]| {
        let at = |v: f32| (f64::from(v) / tile::CELL + (N / 2) as f64).round().clamp(0.0, (N - 1) as f64) as usize;
        at(p[1]) * N + at(p[0])
    };
    let mut mouths: Vec<(f32, f32)> = Vec::new();
    for l in &t.links {
        let s = &t.segments[l.last as usize - 1];
        if s.level == 63.0 && !s.still && s.order > 0 && t.height[cell(s.b)] <= 0.0 {
            mouths.push((s.flow, t.height[cell(s.b)]));
        }
    }
    mouths.sort_by(|a, b| b.0.total_cmp(&a.0));
    let big: Vec<String> = mouths.iter().take(12).map(|(q, d)| format!("{q:.0}/{d:.1}")).collect();
    println!(
        "{} mouths; {} from 100 rain-km2, {} from 250; biggest (flow/sea depth): {}",
        mouths.len(),
        mouths.iter().filter(|m| m.0 >= 100.0).count(),
        mouths.iter().filter(|m| m.0 >= 250.0).count(),
        big.join(" ")
    );
    // the basins: cells draining to each mouth
    let mut area: HashMap<u32, usize> = HashMap::new();
    for (c, &b) in t.basin.iter().enumerate() {
        if t.height[c] > 0.0 && b as usize != c {
            *area.entry(b).or_default() += 1;
        }
    }
    let mut big: Vec<(usize, u32)> = area.into_iter().map(|(b, n)| (n, b)).collect();
    big.sort_unstable_by(|a, b| b.cmp(a));
    let km2 = (tile::CELL / 1000.0).powi(2);
    let top: Vec<String> = big
        .iter()
        .take(6)
        .map(|&(n, b)| {
            let (x, z) = ((b as usize % N) as f64 - (N / 2) as f64, (b as usize / N) as f64 - (N / 2) as f64);
            format!("{:.0} km2 at {}", n as f64 * km2, place([(x * tile::CELL) as f32, (z * tile::CELL) as f32]))
        })
        .collect();
    println!("{} basins; largest: {}", big.len(), top.join(", "));
    for d in &t.deltas {
        println!(
            "  delta apex at {}, toward {:.2} {:.2}, reach {:.0}, {} distributaries",
            place(d.apex),
            d.dir[0],
            d.dir[1],
            d.reach,
            d.links[1] - d.links[0]
        );
    }
    let oxbows: Vec<String> = t
        .links
        .iter()
        .filter(|l| t.segments[l.first as usize].still && t.segments[l.first as usize].order == 0)
        .take(8)
        .map(|l| place(t.segments[(l.first as usize + l.last as usize) / 2].a))
        .collect();
    println!("  oxbows at: {}", oxbows.join(", "));
    let some = |keep: &dyn Fn(&Segment) -> bool| {
        let all: Vec<&tile::Link> = t.links.iter().filter(|l| keep(&t.segments[l.first as usize])).collect();
        // spread through the list, not just its first
        let step = (all.len() / 8).max(1);
        all.iter().step_by(step).take(8).map(|l| place(t.segments[l.first as usize].a)).collect::<Vec<_>>().join(", ")
    };
    println!("  washes at: {}", some(&|s| s.dry));
    println!("  braided at: {}", some(&|s| s.braid > 0.5 && s.flow >= 40.0));
    println!("  canyons (hard walls, order 3+) at: {}", some(&|s| s.wall < tile::CANYON_WALL && s.order >= 3 && !s.still));
    let falls: Vec<String> = t.falls.iter().take(8).map(|f| format!("{} ({:.0} high)", place([f[0], f[1]]), f[3])).collect();
    println!("  tallest falls at: {}", falls.join(", "));
}
