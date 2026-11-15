//! The foundation's acceptance measurements: the statistics measured from Eulyxian (eulyxian-analysis/stats.py),
//! taken the same way over generated land, and the drainage invariants.
use crate::continents::{
    DRY, World, ops,
    tile::{self, SIZE, Tile},
};
use crate::render::{heights, sample};

/// Distance bands to the nearest water (blocks) for the height curve, and Eulyxian's median height above sea in each.
pub const BANDS: [(f64, f64); 8] =
    [(0.0, 8.0), (8.0, 16.0), (16.0, 32.0), (32.0, 64.0), (64.0, 128.0), (128.0, 256.0), (256.0, 512.0), (512.0, 1024.0)];
pub const EULYXIAN_CURVE: [f64; 8] = [1.0, 2.0, 14.0, 27.0, 41.0, 73.0, 111.0, 176.0];

#[derive(Default, Debug, Clone)]
pub struct Stats {
    pub land_share: f64,
    pub to_sea: [f64; 3],
    pub to_water: [f64; 3],
    /// Median height above sea in each band (NaN where none), and the share of land in it.
    pub curve: [f64; 8],
    pub curve_share: [f64; 8],
    pub slope: [f64; 3],
    pub steep: f64,
    /// Shares of land flatter than 0.15 (a bench) and steeper than 2 (a wall).
    pub flat: f64,
    pub cliff: f64,
    pub relief: [f64; 2],
    pub height: [f64; 4],
    /// Of the water above sea level: its share of all water, and of land with it.
    pub upland_water: f64,
    pub land_columns: usize,
}

fn pct(v: &mut [f64], q: f64) -> f64 {
    ops::percentile(v, q)
}

/// The point of the map that is the world's origin's tile's centre, in world blocks: the tile's middle.
pub fn tile_centre(world: &World) -> (f64, f64) {
    let (x, z) = world.unwarp(0.0, 0.0);
    (x, z)
}

/// A max (or min) filter over a `size` square, separable, on an n x n grid.
fn filter(a: &[f64], n: usize, size: usize, max: bool) -> Vec<f64> {
    let r = size as i64 / 2;
    let pick = |x: f64, y: f64| if max { x.max(y) } else { x.min(y) };
    let init = if max { f64::MIN } else { f64::MAX };
    let mut tmp = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            let mut m = init;
            for t in (j as i64 - r).max(0)..=(j as i64 + r).min(n as i64 - 1) {
                m = pick(m, a[i * n + t as usize]);
            }
            tmp[i * n + j] = m;
        }
    }
    let mut out = vec![0.0; n * n];
    for j in 0..n {
        for i in 0..n {
            let mut m = init;
            for t in (i as i64 - r).max(0)..=(i as i64 + r).min(n as i64 - 1) {
                m = pick(m, tmp[t as usize * n + j]);
            }
            out[i * n + j] = m;
        }
    }
    out
}

/// Eulyxian's statistics over an n x n sample at `step` from (x0, z0), and the full-resolution slope over
/// `windows` (their corners, each `win` blocks across).
pub fn measure(world: &World, x0: f64, z0: f64, n: usize, step: f64, windows: &[(f64, f64)], win: usize) -> Stats {
    let cols = sample(world, x0, z0, n, step);
    let hw: Vec<(f64, f64)> = cols.iter().map(heights).collect();
    let wet: Vec<bool> = hw.iter().map(|(g, w)| w > g).collect();
    let sea: Vec<bool> = cols.iter().zip(&wet).map(|(c, &w)| w && !c.cut).collect();
    let land: Vec<bool> = wet.iter().map(|w| !w).collect();
    let mut st = Stats::default();
    let nl = land.iter().filter(|&&l| l).count();
    st.land_columns = nl;
    st.land_share = nl as f64 / (n * n) as f64;
    let not_sea: Vec<bool> = sea.iter().map(|s| !s).collect();
    let dsea = ops::distance(&not_sea, n);
    let dwat = ops::distance(&land, n);
    let mut a: Vec<f64> = (0..n * n).filter(|&k| land[k]).map(|k| dsea[k] * step).collect();
    st.to_sea = [pct(&mut a, 0.5), pct(&mut a, 0.9), a.iter().cloned().fold(0.0, f64::max)];
    let mut a: Vec<f64> = (0..n * n).filter(|&k| land[k]).map(|k| dwat[k] * step).collect();
    st.to_water = [pct(&mut a, 0.5), pct(&mut a, 0.9), pct(&mut a, 0.99)];
    for (b, &(lo, hi)) in BANDS.iter().enumerate() {
        let mut v: Vec<f64> = (0..n * n)
            .filter(|&k| land[k] && (lo..hi).contains(&(dwat[k] * step)))
            .map(|k| hw[k].0 - 63.0)
            .collect();
        st.curve_share[b] = v.len() as f64 / nl.max(1) as f64;
        st.curve[b] = if v.is_empty() { f64::NAN } else { pct(&mut v, 0.5) };
    }
    let g: Vec<f64> = hw.iter().map(|h| h.0).collect();
    let low: Vec<f64> = (0..n * n).map(|k| if wet[k] { 63.0 } else { g[k] }).collect();
    let size = (256.0 / step).round() as usize;
    let (mx, mn) = (filter(&g, n, size, true), filter(&low, n, size, false));
    let mut rel: Vec<f64> = (0..n * n).filter(|&k| land[k]).map(|k| mx[k] - mn[k]).collect();
    st.relief = [pct(&mut rel, 0.5), pct(&mut rel, 0.9)];
    let mut hts: Vec<f64> = (0..n * n).filter(|&k| land[k]).map(|k| g[k] - 63.0).collect();
    st.height = [pct(&mut hts, 0.5), pct(&mut hts, 0.9), pct(&mut hts, 0.99), hts.iter().cloned().fold(0.0, f64::max)];
    let water = wet.iter().filter(|&&w| w).count();
    let upland = (0..n * n).filter(|&k| wet[k] && hw[k].1 > 64.0).count();
    st.upland_water = upland as f64 / water.max(1) as f64;
    // slope at full resolution over the windows' land (numpy's gradient)
    let mut slopes = Vec::new();
    for &(wx, wz) in windows {
        let cols = sample(world, wx, wz, win, 1.0);
        let hw: Vec<(f64, f64)> = cols.iter().map(heights).collect();
        let at = |i: usize, j: usize| hw[i * win + j].0;
        for i in 0..win {
            for j in 0..win {
                if hw[i * win + j].1 > hw[i * win + j].0 {
                    continue;
                }
                let gx = if j == 0 {
                    at(i, 1) - at(i, 0)
                } else if j == win - 1 {
                    at(i, j) - at(i, j - 1)
                } else {
                    (at(i, j + 1) - at(i, j - 1)) / 2.0
                };
                let gz = if i == 0 {
                    at(1, j) - at(0, j)
                } else if i == win - 1 {
                    at(i, j) - at(i - 1, j)
                } else {
                    (at(i + 1, j) - at(i - 1, j)) / 2.0
                };
                slopes.push(gx.hypot(gz));
            }
        }
    }
    if !slopes.is_empty() {
        st.steep = slopes.iter().filter(|&&s| s > 1.0).count() as f64 / slopes.len() as f64;
        st.flat = slopes.iter().filter(|&&s| s < 0.15).count() as f64 / slopes.len() as f64;
        st.cliff = slopes.iter().filter(|&&s| s > 2.0).count() as f64 / slopes.len() as f64;
        st.slope = [pct(&mut slopes, 0.5), pct(&mut slopes, 0.75), pct(&mut slopes, 0.9)];
    }
    st
}

/// Windows for the slope: `count` squares `win` across, on land of the tile about (cx, cz), from a fixed sequence.
pub fn land_windows(world: &World, cx: f64, cz: f64, count: usize, win: usize) -> Vec<(f64, f64)> {
    let mut rng = ops::Rng::new(ops::mix(&[world.seed(), 0x51_0BE]));
    let mut out = Vec::new();
    for _ in 0..2000 {
        if out.len() == count {
            break;
        }
        let x = cx + rng.uniform(-SIZE * 0.4, SIZE * 0.4);
        let z = cz + rng.uniform(-SIZE * 0.4, SIZE * 0.4);
        // most of it land
        let land = (0..5)
            .flat_map(|i| (0..5).map(move |j| (i, j)))
            .filter(|&(i, j)| {
                let c = world.column((x + i as f64 * win as f64 / 4.0) as i32, (z + j as f64 * win as f64 / 4.0) as i32);
                let (g, w) = heights(&c);
                w <= g
            })
            .count();
        if land >= 20 {
            out.push((x, z));
        }
    }
    out
}

/// Eulyxian's own figures, as measured from the map (the foundation's brief).
pub fn eulyxian() -> Stats {
    Stats {
        land_share: 0.56,
        to_sea: [204.0, 672.0, 1200.0],
        to_water: [45.0, 160.0, 325.0],
        curve: EULYXIAN_CURVE,
        curve_share: [f64::NAN; 8],
        slope: [0.5, f64::NAN, f64::NAN],
        steep: 0.20,
        // (not in the brief's figures: unknown until measured from Eulyxian's data, mca.py's full.npz)
        flat: f64::NAN,
        cliff: f64::NAN,
        relief: [95.0, 188.0],
        height: [23.0, 110.0, f64::NAN, 255.0],
        upland_water: 0.014,
        land_columns: 0,
    }
}

pub fn print(label: &str, s: &Stats) {
    println!("{label}");
    println!("  land share {:.2}  ({} land samples)", s.land_share, s.land_columns);
    println!("  land to sea: median {:.0}, p90 {:.0}, max {:.0}", s.to_sea[0], s.to_sea[1], s.to_sea[2]);
    println!("  land to any water: median {:.0}, p90 {:.0}, p99 {:.0}", s.to_water[0], s.to_water[1], s.to_water[2]);
    println!("  median height above sea by distance to water:");
    for (b, &(lo, hi)) in BANDS.iter().enumerate() {
        println!(
            "    {:4.0}-{:4.0}: {:6.1}   (Eulyxian {:5.0}; {:4.1}% of land)",
            lo,
            hi,
            s.curve[b],
            EULYXIAN_CURVE[b],
            100.0 * s.curve_share[b]
        );
    }
    println!("  slope: median {:.2}, p75 {:.2}, p90 {:.2}; steeper than 1: {:.1}%", s.slope[0], s.slope[1], s.slope[2], 100.0 * s.steep);
    println!("  flatter than 0.15: {:.1}%; steeper than 2: {:.1}%", 100.0 * s.flat, 100.0 * s.cliff);
    println!("  relief within 256: median {:.0}, p90 {:.0}", s.relief[0], s.relief[1]);
    println!("  land height above sea: p50 {:.0}, p90 {:.0}, p99 {:.0}, max {:.0}", s.height[0], s.height[1], s.height[2], s.height[3]);
    println!("  water above sea level: {:.2}% of all water", 100.0 * s.upland_water);
}

/// Which of the brief's targets a measurement misses (empty when it meets them all).
pub fn misses(s: &Stats) -> Vec<String> {
    let mut out = Vec::new();
    let mut check = |ok: bool, what: String| {
        if !ok {
            out.push(what);
        }
    };
    check((30.0..=70.0).contains(&s.to_water[0]), format!("distance to water median {:.0} (30-70)", s.to_water[0]));
    check((0.35..=0.7).contains(&s.slope[0]), format!("slope median {:.2} (0.35-0.7)", s.slope[0]));
    check((0.12..=0.30).contains(&s.steep), format!("steeper than 1 {:.1}% (12-30%)", 100.0 * s.steep));
    check((70.0..=130.0).contains(&s.relief[0]), format!("relief median {:.0} (70-130)", s.relief[0]));
    check(s.to_sea[2] < 1500.0, format!("max distance to sea {:.0} (< 1500)", s.to_sea[2]));
    for (b, &e) in EULYXIAN_CURVE.iter().enumerate() {
        // the first two bands are a block or two: hold them to within two blocks rather than a share
        let ok = if e < 5.0 { (s.curve[b] - e).abs() <= 2.0 } else { (s.curve[b] / e - 1.0).abs() <= 0.4 };
        // a band with almost no land (the farthest) says little; skip it when under 0.5% of the land
        check(ok || s.curve_share[b] < 0.005, format!("height {:.0} at {:.0}-{:.0} from water (Eulyxian {e:.0})", s.curve[b], BANDS[b].0, BANDS[b].1));
    }
    out
}

// ---- the drainage invariants

#[derive(Default, Debug)]
pub struct Violations {
    /// Stream water standing over the ground beside it (an embankment or aqueduct): (x, z, water, ground).
    pub banks: Vec<(i32, i32, f32, f32)>,
    /// Water beside lower water of another channel than the one it runs on into.
    pub spills: Vec<(i32, i32, f32, f32)>,
    pub checked: usize,
}

/// Every stream column of a square at full resolution: each of its four neighbours holds its water (dry ground
/// whose surface is at least the water's), or is water of its own channel, or of the channel it runs on into (a
/// step down its own long profile), or the sea it reaches.
pub fn banks(world: &World, x0: i32, z0: i32, size: usize) -> Violations {
    let cols = sample(world, x0 as f64 - 1.0, z0 as f64 - 1.0, size + 2, 1.0);
    let n = size + 2;
    let mut v = Violations::default();
    for i in 1..n - 1 {
        for j in 1..n - 1 {
            let c = &cols[i * n + j];
            if !c.cut {
                continue;
            }
            v.checked += 1;
            let (x, z) = (x0 + j as i32 - 1, z0 + i as i32 - 1);
            for (a, b) in [(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)] {
                let o = &cols[a * n + b];
                if o.cut {
                    if o.water < c.water && o.channel != c.channel && !runs_into(world, x, z, c.channel, o.channel) {
                        v.spills.push((x, z, c.water, o.water));
                    }
                } else if o.water != DRY {
                    // (no other water than streams and the sea)
                } else if heights(o).0 < 63.0 {
                    // the sea: only where the stream reaches it
                    if !runs_into(world, x, z, c.channel, u32::MAX) && c.water > 63.0 {
                        v.spills.push((x, z, c.water, 63.0));
                    }
                } else if (o.ground.ceil()) < c.water {
                    v.banks.push((x, z, c.water, o.ground));
                }
            }
        }
    }
    v
}

/// The tile of a world column.
fn tile_of(world: &World, x: i32, z: i32) -> std::sync::Arc<std::sync::OnceLock<Tile>> {
    let (px, pz) = world.map_point(x, z);
    let tx = ((px + SIZE / 2.0) / SIZE).floor() as i32;
    let tz = ((pz + SIZE / 2.0) / SIZE).floor() as i32;
    world.tile(tx, tz)
}

/// Whether channel `from` runs on (within a few links) into `to` (u32::MAX: the sea).
fn runs_into(world: &World, x: i32, z: i32, from: u32, to: u32) -> bool {
    let cell = tile_of(world, x, z);
    let t = cell.get().unwrap();
    let mut k = from;
    for _ in 0..4 {
        if k == u32::MAX {
            return to == u32::MAX;
        }
        k = t.links[k as usize].down;
        if k == to {
            return true;
        }
    }
    false
}

/// The tile's channels: every one descends (its pieces' levels never rise downstream, nor into the channel it runs
/// on into) and reaches the sea. Errors as text.
pub fn descents(t: &Tile) -> Vec<String> {
    let mut out = Vec::new();
    for (k, l) in t.links.iter().enumerate() {
        let ps = &t.pieces[l.first as usize..l.last as usize];
        for w in ps.windows(2) {
            if w[1].level > w[0].level {
                out.push(format!("link {k} rises from {} to {}", w[0].level, w[1].level));
            }
        }
        if l.down != u32::MAX {
            let d = &t.links[l.down as usize];
            let next = t.pieces[d.first as usize].level;
            if next > ps[ps.len() - 1].level {
                out.push(format!("link {k} rises into link {} ({} to {next})", l.down, ps[ps.len() - 1].level));
            }
        }
        let mut j = k as u32;
        let mut hops = 0;
        while j != u32::MAX && hops < 10_000 {
            j = t.links[j as usize].down;
            hops += 1;
        }
        if j != u32::MAX {
            out.push(format!("link {k} never reaches the sea"));
        }
    }
    out
}

/// Channels on ridges: points of a channel's line where the map's ground at its centre stands above the ground to
/// both sides (water running along a crest or over a summit); and, apart, where the channel is cut deeper than `deep`
/// into the map's ground: each (x, z of the map point, the map's height there, the water level).
pub fn ridges(t: &Tile, deep: f64) -> (Vec<(f32, f32, f64, f64)>, Vec<(f32, f32, f64, f64)>, usize) {
    let hs = |x: f64, z: f64| {
        ops::bicubic(&t.height, tile::N, z / tile::CELL + (tile::N / 2) as f64, x / tile::CELL + (tile::N / 2) as f64)
    };
    let (mut out, mut cuts) = (Vec::new(), Vec::new());
    let mut checked = 0;
    for p in &t.pieces {
        let (mx, mz) = (f64::from(p.a[0] + p.b[0]) / 2.0, f64::from(p.a[1] + p.b[1]) / 2.0);
        let (dx, dz) = (f64::from(p.b[0] - p.a[0]), f64::from(p.b[1] - p.a[1]));
        let l = dx.hypot(dz).max(1e-6);
        let (nx, nz) = (-dz / l, dx / l);
        let level = f64::from(p.level) - 63.0;
        if level <= 0.0 {
            continue;
        }
        checked += 1;
        let centre = hs(mx, mz);
        let off = 16.0;
        let sides = hs(mx + nx * off, mz + nz * off).max(hs(mx - nx * off, mz - nz * off));
        if centre > sides + 2.0 {
            out.push((mx as f32, mz as f32, centre, level));
        } else if centre - level > deep {
            cuts.push((mx as f32, mz as f32, centre, level));
        }
    }
    (out, cuts, checked)
}

/// The longest run of channel from a source to the sea in a tile, blocks, and its start (x, z, blocks from the
/// tile's centre).
pub fn longest(t: &Tile) -> (f64, [f32; 2]) {
    let len = |k: usize| -> f64 {
        let l = &t.links[k];
        t.pieces[l.first as usize..l.last as usize].iter().map(|p| f64::from((p.b[0] - p.a[0]).hypot(p.b[1] - p.a[1]))).sum()
    };
    let mut best = (0.0, [0.0f32; 2]);
    let mut fed = vec![false; t.links.len()];
    for l in &t.links {
        if l.down != u32::MAX {
            fed[l.down as usize] = true;
        }
    }
    for k in 0..t.links.len() {
        if fed[k] {
            continue;
        }
        let (mut j, mut total) = (k as u32, 0.0);
        while j != u32::MAX {
            total += len(j as usize);
            j = t.links[j as usize].down;
        }
        if total > best.0 {
            best = (total, t.pieces[t.links[k].first as usize].a);
        }
    }
    best
}


/// Vanilla's temperature classes (its five bands: frozen, cold, temperate, warm, hot).
pub fn temperature_class(t: f32) -> usize {
    [-0.45, -0.15, 0.2, 0.55].iter().filter(|&&b| t >= b).count()
}

/// The climate's reach: over land sampled every `step` blocks in a square `size` across about (cx, cz), each land
/// point's distance (blocks) to the nearest land column of another temperature class (median, p90, and the share
/// farther than 1500), over all land and over the hot class alone; and the cold country's usable lowland, the share of
/// land colder than -0.15 that is under 25 blocks over the sea with a slope under 0.3 (and that land's share of all).
pub struct Climate {
    pub reach: [f64; 3],
    pub hot_reach: [f64; 3],
    /// The same to land of another family (cold: frozen or cold; temperate; warm: warm or hot), over all land and
    /// over the warm family.
    pub family_reach: [f64; 3],
    pub warm_family_reach: [f64; 3],
    pub classes: [f64; 5],
    pub cold_low: f64,
    pub cold_share: f64,
}

pub fn climate(world: &World, cx: f64, cz: f64, size: f64, step: f64) -> Climate {
    let n = (size / step) as usize;
    let cols = sample(world, cx - size / 2.0, cz - size / 2.0, n, step);
    let land: Vec<bool> = cols.iter().map(|c| {
        let (g, w) = heights(c);
        w <= g
    }).collect();
    let class: Vec<usize> = cols.iter().map(|c| temperature_class(c.temperature)).collect();
    let mut classes = [0.0; 5];
    for i in 0..n * n {
        if land[i] {
            classes[class[i]] += 1.0;
        }
    }
    let reach_of = |group: &dyn Fn(usize) -> usize| {
        let mut reach = vec![f64::INFINITY; n * n];
        for k in 0..5 {
            let mine: Vec<usize> = (0..n * n).filter(|&i| land[i] && group(class[i]) == k).collect();
            if mine.is_empty() {
                continue;
            }
            let other: Vec<bool> = (0..n * n).map(|i| !(land[i] && group(class[i]) != k)).collect();
            if other.iter().all(|&o| o) {
                continue;
            }
            let d = ops::distance(&other, n);
            for i in mine {
                reach[i] = d[i] * step;
            }
        }
        reach
    };
    let reach = reach_of(&|k| k);
    let family = |k: usize| [0, 0, 1, 2, 2][k];
    let freach = reach_of(&family);
    let total: f64 = classes.iter().sum();
    let stats = |v: Vec<f64>| -> [f64; 3] {
        if v.is_empty() {
            return [f64::NAN; 3];
        }
        let far = v.iter().filter(|&&d| d > 1500.0).count() as f64 / v.len() as f64;
        let mut v: Vec<f64> = v.into_iter().map(|d| d.min(1e6)).collect();
        [pct(&mut v, 0.5), pct(&mut v, 0.9), far]
    };
    let all: Vec<f64> = (0..n * n).filter(|&i| land[i]).map(|i| reach[i]).collect();
    let hot: Vec<f64> = (0..n * n).filter(|&i| land[i] && class[i] == 4).map(|i| reach[i]).collect();
    let fall: Vec<f64> = (0..n * n).filter(|&i| land[i]).map(|i| freach[i]).collect();
    let fwarm: Vec<f64> = (0..n * n).filter(|&i| land[i] && family(class[i]) == 2).map(|i| freach[i]).collect();
    let cold: Vec<usize> = (0..n * n).filter(|&i| land[i] && cols[i].temperature < -0.15).collect();
    let low = cold.iter().filter(|&&i| heights(&cols[i]).0 - 63.0 < 25.0 && cols[i].slope < 0.3).count();
    Climate {
        reach: stats(all),
        hot_reach: stats(hot),
        family_reach: stats(fall),
        warm_family_reach: stats(fwarm),
        classes: classes.map(|c| c / total.max(1.0)),
        cold_low: low as f64 / cold.len().max(1) as f64,
        cold_share: cold.len() as f64 / total.max(1.0),
    }
}

pub fn print_climate(c: &Climate) {
    println!(
        "  climate reach (to land of another temperature class): median {:.0}, p90 {:.0}, {:.1}% farther than 1500; hot land: median {:.0}, p90 {:.0}, {:.1}% farther than 1500",
        c.reach[0], c.reach[1], 100.0 * c.reach[2], c.hot_reach[0], c.hot_reach[1], 100.0 * c.hot_reach[2]
    );
    println!(
        "  family reach (cold / temperate / warm): median {:.0}, p90 {:.0}, {:.1}% farther than 1500; warm land: median {:.0}, p90 {:.0}, {:.1}% farther than 1500",
        c.family_reach[0], c.family_reach[1], 100.0 * c.family_reach[2], c.warm_family_reach[0], c.warm_family_reach[1], 100.0 * c.warm_family_reach[2]
    );
    println!(
        "  temperature classes (frozen..hot) of land: {}",
        c.classes.iter().map(|s| format!("{:.0}%", 100.0 * s)).collect::<Vec<_>>().join(" ")
    );
    println!(
        "  cold land (under -0.15, {:.0}% of land): {:.1}% under 25 over the sea with slope under 0.3",
        100.0 * c.cold_share, 100.0 * c.cold_low
    );
}
