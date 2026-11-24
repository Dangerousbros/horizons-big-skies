//! The streams' form, over the tile at the origin: banks the land itself holds (not raised to the water), no fins,
//! no two channels close alongside at different levels, every mouth open to the sea, and widths by catchment.
use crate::continents::{DRY, World, tile::Tile};

/// How far beside a channel's water its banks are checked (blocks past its edge), and how far below its water the
/// land there may lie (a block: the water's surface block stands on the ground beside it).
pub const BANK: usize = 4;
pub const TOLERANCE: f64 = 1.0;
/// Two channels closer than this (centre lines, blocks) are at the same level, within LEVELS.
pub const APART: f64 = 10.0;
pub const LEVELS: f64 = 2.0;
/// A bank column standing more than this over its neighbours on both sides across the bank is a ridge (a fin).
pub const RIDGE: f64 = 1.5;

#[derive(Default, Debug)]
pub struct Report {
    pub pieces: usize,
    /// Pieces with land under the water beside them within BANK on one side, on both (a fin), and the first few.
    pub sides: usize,
    pub fins: usize,
    pub examples: Vec<(i32, i32, f32, f32)>,
    /// Bank columns raised by the lip clamp more than 1 block (and in all).
    pub raised: usize,
    /// Bank columns standing more than RIDGE over the surface (ground or water) on both sides across the bank.
    pub ridges: usize,
    pub banks_checked: usize,
    /// Pairs of pieces of different channels closer than APART at levels more than LEVELS apart.
    pub close: usize,
    pub close_examples: Vec<(i32, i32, f32, f32)>,
    /// Channels reaching the sea, and those whose water has no sea-level path to the open sea.
    pub mouths: usize,
    pub blocked: usize,
    pub blocked_examples: Vec<(i32, i32)>,
    /// Channel length (blocks) by water width: 1, 2, 3, 4-6, 7-12, wider; and depth by the same.
    pub widths: [f64; 6],
    pub depth: [f64; 6],
}

fn width_class(w: f32) -> usize {
    match w.round() as i32 {
        ..=1 => 0,
        2 => 1,
        3 => 2,
        4..=6 => 3,
        7..=12 => 4,
        _ => 5,
    }
}

/// Whether link `a` runs on (within a few links) into `b`, or `b` into `a`.
fn related(t: &Tile, a: u32, b: u32) -> bool {
    let into = |from: u32, to: u32| {
        let mut k = from;
        for _ in 0..6 {
            if k == u32::MAX {
                return false;
            }
            if k == to {
                return true;
            }
            k = t.links[k as usize].down;
        }
        false
    };
    into(a, b) || into(b, a)
}

pub fn report(world: &World, step: usize) -> Report {
    world.home();
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let mut r = Report::default();
    // the link of each piece
    let mut link_of_piece = vec![u32::MAX; t.pieces.len()];
    for (k, l) in t.links.iter().enumerate() {
        for i in l.first..l.last {
            link_of_piece[i as usize] = k as u32;
        }
    }
    // widths by length
    for (i, p) in t.pieces.iter().enumerate() {
        let len = f64::from((p.b[0] - p.a[0]).hypot(p.b[1] - p.a[1]));
        let k = width_class(2.0 * p.half);
        r.widths[k] += len;
        r.depth[k] += len * f64::from(p.depth);
        let _ = i;
    }
    for k in 0..6 {
        if r.widths[k] > 0.0 {
            r.depth[k] /= r.widths[k];
        }
    }
    // the banks: perpendicular to every `step`th piece at its middle, out to BANK past its edge on each side
    let threads = std::thread::available_parallelism().map_or(4, |t| t.get());
    let picks: Vec<usize> = (0..t.pieces.len()).step_by(step.max(1)).collect();
    let chunk = picks.len().div_ceil(threads).max(1);
    let results: Vec<(usize, usize, usize, usize, usize, Vec<(i32, i32, f32, f32)>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = picks
            .chunks(chunk)
            .map(|ids| {
                let link_of_piece = &link_of_piece;
                scope.spawn(move || {
                    let (mut sides, mut fins, mut raised, mut checked, mut ridges) = (0, 0, 0, 0, 0);
                    let mut ex = Vec::new();
                    for &i in ids {
                        let p = &t.pieces[i];
                        let k = link_of_piece[i];
                        let (dx, dz) = (f64::from(p.b[0] - p.a[0]), f64::from(p.b[1] - p.a[1]));
                        let len = dx.hypot(dz).max(1e-6);
                        let (nx, nz) = (-dz / len, dx / len);
                        let m = [f64::from(p.a[0] + p.b[0]) / 2.0, f64::from(p.a[1] + p.b[1]) / 2.0];
                        let level = f64::from(p.level);
                        let mut bad = [false; 2];
                        for (side, sgn) in [(0, 1.0), (1, -1.0)] {
                            // the surface across the bank (water's or ground's), from the water's edge out
                            let surface: Vec<f64> = (0..=BANK + 1)
                                .map(|off| {
                                    let o = f64::from(p.half) + off as f64;
                                    let (x, z) = world.unwarp(m[0] + sgn * nx * o, m[1] + sgn * nz * o);
                                    let c = world.column(x.round() as i32, z.round() as i32);
                                    f64::from(if c.water != DRY { c.water } else { c.ground.max(62.0) })
                                })
                                .collect();
                            for off in 1..=BANK {
                                if surface[off] - surface[off - 1].max(surface[off + 1]) > RIDGE {
                                    ridges += 1;
                                    if std::env::var("STREAMS_WHY").is_ok() && ridges <= 3 {
                                        let o = f64::from(p.half) + off as f64;
                                        let (x, z) = world.unwarp(m[0] + sgn * nx * o, m[1] + sgn * nz * o);
                                        let c = world.column(x.round() as i32, z.round() as i32);
                                        eprintln!("ridge at {:.0} {:.0} off {off}: level {} half {} surface {:?} raised {} water {}", x, z, p.level, p.half, surface, c.raised, c.water);
                                    }
                                }
                            }
                            for off in 1..=BANK {
                                let o = f64::from(p.half) + off as f64;
                                let (x, z) = world.unwarp(m[0] + sgn * nx * o, m[1] + sgn * nz * o);
                                let c = world.column(x.round() as i32, z.round() as i32);
                                if c.water != DRY {
                                    // its own water, or a channel it joins or that joins it, no higher
                                    if c.channel == k || related(t, k, c.channel) || c.water <= p.level {
                                        continue;
                                    }
                                }
                                let natural = f64::from(c.ground - c.raised);
                                if natural < 63.0 && level <= 64.0 {
                                    continue; // the sea at a mouth
                                }
                                checked += 1;
                                if c.raised > 1.0 {
                                    raised += 1;
                                }
                                if natural.ceil() < level - TOLERANCE {
                                    bad[side] = true;
                                    if ex.len() < 4 {
                                        ex.push((x.round() as i32, z.round() as i32, p.level, natural as f32));
                                        if std::env::var("STREAMS_WHY").is_ok() {
                                            let (mx, mz) = (m[0] + sgn * nx * o, m[1] + sgn * nz * o);
                                            let mut best = (f64::INFINITY, 0u32, 0.0, 0.0f32, 0.0f32, 0.0f32);
                                            for (kk, ps) in t.near(Tile::cell_at(mx, mz), mx, mz) {
                                                for q in ps {
                                                    let (v, d, al) = crate::continents::tile::cone(q, mx, mz);
                                                    if v < best.0 {
                                                        best = (v, kk, d, q.level, q.step, al as f32);
                                                    }
                                                }
                                            }
                                            eprintln!(
                                                "why {} {}: piece lev {} half {} step {} wall {} | env {:.1} from link {} (own {}, related {}) lev {} d {:.1} along {:.2} step {} | ground {:.1} raised {:.1} water {}",
                                                x.round(), z.round(), p.level, p.half, p.step, p.wall, best.0, best.1, best.1 == k, related(t, k, best.1), best.3, best.2, best.5, best.4, c.ground, c.raised, c.water
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        sides += usize::from(bad[0] || bad[1]);
                        fins += usize::from(bad[0] && bad[1]);
                    }
                    (sides, fins, raised, checked, ridges, ex)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    r.pieces = picks.len();
    for (s, f, ra, ch, ri, ex) in results {
        r.ridges += ri;
        r.sides += s;
        r.fins += f;
        r.raised += ra;
        r.banks_checked += ch;
        if r.examples.len() < 6 {
            r.examples.extend(ex);
        }
    }
    // channels close alongside at different levels: a grid of piece middles
    let g = APART;
    let key = |x: f32, z: f32| ((f64::from(x) / g).floor() as i32, (f64::from(z) / g).floor() as i32);
    let mut grid: std::collections::HashMap<(i32, i32), Vec<usize>> = std::collections::HashMap::new();
    let mid = |p: &crate::continents::tile::Piece| ((p.a[0] + p.b[0]) / 2.0, (p.a[1] + p.b[1]) / 2.0);
    for (i, p) in t.pieces.iter().enumerate() {
        let (x, z) = mid(p);
        grid.entry(key(x, z)).or_default().push(i);
    }
    for (i, p) in t.pieces.iter().enumerate() {
        let (x, z) = mid(p);
        let (kx, kz) = key(x, z);
        for dz in -1..=1 {
            for dx in -1..=1 {
                let Some(near) = grid.get(&(kx + dx, kz + dz)) else { continue };
                for &j in near {
                    if j <= i || link_of_piece[j] == link_of_piece[i] {
                        continue;
                    }
                    // (one course running on into the link below its junction, stepping down within a few pieces
                    // of it, is one channel, not two alongside)
                    let on_course = |a: usize, b: usize| {
                        if link_of_piece[a] == u32::MAX || link_of_piece[b] == u32::MAX {
                            return false;
                        }
                        let (la, lb) = (&t.links[link_of_piece[a] as usize], &t.links[link_of_piece[b] as usize]);
                        la.down == link_of_piece[b] && (la.last as usize - 1 - a) + (b - lb.first as usize) < 4
                    };
                    if on_course(i, j) || on_course(j, i) {
                        continue;
                    }
                    let q = &t.pieces[j];
                    let (qx, qz) = mid(q);
                    let d = f64::from((qx - x).hypot(qz - z));
                    if d < APART && f64::from((p.level - q.level).abs()) > LEVELS {
                        r.close += 1;
                        if r.close_examples.len() < 4 {
                            let (wx, wz) = world.unwarp(f64::from(x), f64::from(z));
                            r.close_examples.push((wx.round() as i32, wz.round() as i32, p.level, q.level));
                        }
                    }
                }
            }
        }
    }
    // the mouths: from the channel's last water a path of sea-level water to the open sea
    for (k, l) in t.links.iter().enumerate() {
        if l.down != u32::MAX {
            continue;
        }
        r.mouths += 1;
        // the last of its pieces whose middle is this channel's water (or already the sea)
        let mut start = None;
        for i in (l.first..l.last).rev() {
            let p = &t.pieces[i as usize];
            let (mx, mz) = mid(p);
            let (x, z) = world.unwarp(f64::from(mx), f64::from(mz));
            let (x, z) = (x.round() as i32, z.round() as i32);
            let c = world.column(x, z);
            if (c.cut && c.channel == k as u32) || (c.water == DRY && c.ground < 63.0) {
                start = Some((x, z));
                break;
            }
        }
        let Some((x0, z0)) = start else {
            r.blocked += 1;
            continue;
        };
        let open = |c: &crate::continents::Column| c.water == DRY && c.ground < 60.0;
        let passable = |c: &crate::continents::Column| (c.water != DRY && c.water <= 64.5) || (c.water == DRY && c.ground < 63.0);
        let mut seen = std::collections::HashSet::new();
        let mut queue = std::collections::VecDeque::new();
        queue.push_back((x0, z0));
        seen.insert((x0, z0));
        let mut found = false;
        while let Some((x, z)) = queue.pop_front() {
            let c = world.column(x, z);
            if found || open(&c) {
                found = true;
                break;
            }
            if seen.len() > 200_000 {
                break;
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = (x + dx, z + dz);
                if (a - x0).abs() > 200 || (b - z0).abs() > 200 {
                    // (sea-level water running on out past 200 blocks: a bay of the open sea)
                    found = true;
                    break;
                }
                if !seen.insert((a, b)) {
                    continue;
                }
                if passable(&world.column(a, b)) {
                    queue.push_back((a, b));
                }
            }
        }
        if !found {
            if std::env::var("STREAMS_WHY").is_ok() {
                let far = seen.iter().map(|&(a, b): &(i32, i32)| (a - x0).abs().max((b - z0).abs())).max();
                eprintln!("blocked at {x0} {z0}: seen {} reach {:?} start {:?}", seen.len(), far, world.column(x0, z0));
            }
            r.blocked += 1;
            if r.blocked_examples.len() < 6 {
                r.blocked_examples.push((x0, z0));
                if std::env::var("STREAMS_WHY").is_ok() && r.blocked_examples.len() <= 3 {
                    // a map around it: water (its level's last digit), sea, open sea, land (its height over the sea)
                    eprintln!("mouth at {x0} {z0} (link {k}, last level {})", t.pieces[l.last as usize - 1].level);
                    for i in l.first.max(l.last.saturating_sub(40))..l.last {
                        let p = &t.pieces[i as usize];
                        let (mx, mz) = mid(p);
                        let (x, z) = world.unwarp(f64::from(mx), f64::from(mz));
                        let c = world.column(x.round() as i32, z.round() as i32);
                        eprintln!("  piece {i}: at {:.0} {:.0} level {} half {} | ground {:.1} water {} cut {} channel {}", x, z, p.level, p.half, c.ground, c.water, c.cut, c.channel);
                    }
                    for z in (z0 - 24)..=(z0 + 24) {
                        let row: String = ((x0 - 40)..=(x0 + 40))
                            .map(|x| {
                                let c = world.column(x, z);
                                if (x, z) == (x0, z0) {
                                    '@'
                                } else if c.water != DRY {
                                    if c.water <= 64.5 { '~' } else { 'w' }
                                } else if c.ground < 60.0 {
                                    'o'
                                } else if c.ground < 63.0 {
                                    's'
                                } else {
                                    let h = (c.ground - 63.0) as i32;
                                    if h < 10 { char::from(b'0' + h as u8) } else { '#' }
                                }
                            })
                            .collect();
                        eprintln!("{row}");
                    }
                }
            }
        }
    }
    r
}

pub fn print(seed: i64, r: &Report) {
    println!("seed {seed}: streams of tile 0 0");
    println!(
        "  banks: {} pieces checked ({} bank columns): land under the water within {BANK} on one side {}, on both (fins) {}; bank columns raised more than a block {}, ridges {}",
        r.pieces, r.banks_checked, r.sides, r.fins, r.raised, r.ridges
    );
    for e in &r.examples {
        println!("    at {} {}: water {:.1}, land {:.1}", e.0, e.1, e.2, e.3);
    }
    println!("  channels within {APART} of another at more than {LEVELS} apart in level: {} pairs", r.close);
    for e in &r.close_examples {
        println!("    at {} {}: {:.1} and {:.1}", e.0, e.1, e.2, e.3);
    }
    println!("  mouths: {} reach the sea, {} blocked from it", r.mouths, r.blocked);
    for e in &r.blocked_examples {
        println!("    blocked mouth at {} {}", e.0, e.1);
    }
    let total: f64 = r.widths.iter().sum();
    let names = ["1", "2", "3", "4-6", "7-12", ">12"];
    println!(
        "  width by length: {}",
        (0..6)
            .map(|k| format!("{} {:.1}% (depth {:.1})", names[k], 100.0 * r.widths[k] / total.max(1.0), r.depth[k]))
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// A map around a point: water as the last digit of its level (capitals where cut a channel's: no, `~` at the sea),
/// land as its height over the water level `base` (a letter past 9), `@` the point.
pub fn map(world: &World, x0: i32, z0: i32, r: i32, step: usize) {
    world.home();
    let base = world.column(x0, z0);
    let base = if base.water != DRY { base.water } else { base.ground }.floor();
    println!("around {x0} {z0}: base {base}; water as '=' at base, '-' below, '+' above; land its height over base");
    for z in ((z0 - r)..=(z0 + r)).step_by(step) {
        let row: String = ((x0 - r)..=(x0 + r))
            .step_by(step)
            .map(|x| {
                let c = world.column(x, z);
                if (x, z) == (x0, z0) {
                    '@'
                } else if c.water != DRY {
                    match c.water.partial_cmp(&base) {
                        Some(std::cmp::Ordering::Less) => '-',
                        Some(std::cmp::Ordering::Equal) => '=',
                        _ => '+',
                    }
                } else if c.ground < 63.0 {
                    '~'
                } else {
                    let h = (c.ground - base).floor() as i32;
                    match h {
                        ..0 => '.',
                        0..=9 => char::from(b'0' + h as u8),
                        _ => char::from(b'a' + (h - 10).min(25) as u8),
                    }
                }
            })
            .collect();
        println!("{row}");
    }
}

/// Places to look at the streams in game, nearest the origin first (world x, ground y, z): junctions of two
/// brooks or larger at grade, falls with their pools, small rivers, and mouths.
pub fn places(world: &World) {
    world.home();
    let cell = world.tile(0, 0);
    let t = cell.get().unwrap();
    let at = |p: &crate::continents::tile::Piece| {
        let (x, z) = world.unwarp(f64::from(p.a[0] + p.b[0]) / 2.0, f64::from(p.a[1] + p.b[1]) / 2.0);
        let (x, z) = (x.round() as i32, z.round() as i32);
        let c = world.column(x, z);
        (x, z, c.water.max(c.ground).round() as i32, f64::from(x).hypot(f64::from(z)))
    };
    let mut kinds: Vec<(&str, Vec<(i32, i32, i32, f64, String)>)> = Vec::new();
    // junctions: a link whose stream is joined by another; both at least 2 wide, meeting at the same level
    let mut j = Vec::new();
    // (a tributary: the smaller of two or more links running into the same one)
    let mut biggest = vec![0.0f32; t.links.len()];
    let mut count = vec![0u32; t.links.len()];
    for l in &t.links {
        if l.down != u32::MAX {
            biggest[l.down as usize] = biggest[l.down as usize].max(l.area);
            count[l.down as usize] += 1;
        }
    }
    for l in &t.links {
        if l.down == u32::MAX || l.last <= l.first || count[l.down as usize] < 2 || l.area >= biggest[l.down as usize] {
            continue;
        }
        let d = &t.links[l.down as usize];
        let (end, into) = (&t.pieces[l.last as usize - 1], &t.pieces[d.first as usize]);
        if end.half >= 1.0 && into.half >= 1.5 && (end.level - into.level).abs() < 0.5 {
            let (x, z, y, r) = at(end);
            j.push((x, z, y, r, format!("{} wide into {} wide", 2.0 * end.half, 2.0 * into.half)));
        }
    }
    kinds.push(("junction", j));
    let mut f = Vec::new();
    for p in &t.pieces {
        if p.step >= 6.0 {
            let (x, z, y, r) = at(p);
            f.push((x, z, y, r, format!("fall of {} into a pool, {} wide", p.step, 2.0 * p.half)));
        }
    }
    kinds.push(("fall", f));
    let mut v = Vec::new();
    for p in &t.pieces {
        if p.half >= 4.0 && p.level > 66.0 {
            let (x, z, y, r) = at(p);
            v.push((x, z, y, r, format!("river {:.0} wide, {} deep", 2.0 * p.half, p.depth)));
        }
    }
    kinds.push(("river", v));
    let mut m = Vec::new();
    for l in &t.links {
        if l.down != u32::MAX || l.last <= l.first {
            continue;
        }
        let p = &t.pieces[l.last as usize - 1];
        let (x, z, y, r) = at(p);
        m.push((x, z, y, r, format!("mouth {:.0} wide", 2.0 * p.half)));
    }
    kinds.push(("mouth", m));
    for (name, mut list) in kinds {
        list.sort_by(|a, b| a.3.total_cmp(&b.3));
        for (x, z, y, _, what) in list.iter().take(4) {
            println!("{name}: {x} {y} {z}  ({what})");
        }
    }
}
