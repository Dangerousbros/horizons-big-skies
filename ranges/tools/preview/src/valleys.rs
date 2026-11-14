//! River valleys and waterfalls drawn without the game: a cross-section through the ground as the engine would build
//! it (the channel cut and banks built, the densities interpolated on its 4x8x4 lattice, the map's water filled into
//! the air), and a long profile down a river's centre line.
use crate::continents::{
    self, Column, DRY,
    tile::{SIZE, Segment, Tile},
};
use std::{collections::HashMap, error::Error, fs::File, io::BufWriter, path::Path, sync::Arc};

const SKY: [u8; 3] = [180, 211, 236];
const EARTH: [u8; 3] = [130, 97, 70];
const WATER: [u8; 3] = [51, 127, 188];
const MAP: [u8; 3] = [230, 60, 40];
const FLOOR: [u8; 3] = [250, 220, 60];

/// The engine's density at a block, roughly: the map's ground, cut down to a river's floor, built up to its bank
/// (as terrain.rs combines them; vanilla's terrain taken as falling 1/16 a block above the ground).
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

struct Columns<'a> {
    world: &'a Arc<continents::World>,
    seen: HashMap<(i32, i32), Column>,
}

impl Columns<'_> {
    fn at(&mut self, x: i32, z: i32) -> Column {
        let w = self.world;
        *self.seen.entry((x, z)).or_insert_with(|| w.column(x, z))
    }

    /// Solid at a block, from the densities at the lattice's corners about it (4 across, 8 up).
    fn solid(&mut self, x: i32, y: i32, z: i32) -> bool {
        let (x0, y0, z0) = (x.div_euclid(4) * 4, y.div_euclid(8) * 8, z.div_euclid(4) * 4);
        let (fx, fy, fz) = (f64::from(x - x0) / 4.0, f64::from(y - y0) / 8.0, f64::from(z - z0) / 4.0);
        let mut d = 0.0;
        for (dx, wx) in [(0, 1.0 - fx), (4, fx)] {
            for (dz, wz) in [(0, 1.0 - fz), (4, fz)] {
                let c = self.at(x0 + dx, z0 + dz);
                for (dy, wy) in [(0, 1.0 - fy), (8, fy)] {
                    d += wx * wz * wy * density(&c, f64::from(y0 + dy));
                }
            }
        }
        d > 0.0
    }
}

fn save(out: &Path, image: &[u8], width: usize, height: usize) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(out)?), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(image)?;
    Ok(())
}

/// A section from one point to another, drawn `scale` pixels a block between heights `lo` and `hi`: the ground as
/// the engine builds it, the water filled into its air, the map's own floor (yellow) and ground (red) marked.
pub fn section(
    world: &Arc<continents::World>,
    from: [f64; 2],
    to: [f64; 2],
    lo: i32,
    hi: i32,
    scale: usize,
    out: &Path,
) -> Result<(), Box<dyn Error>> {
    let mut cols = Columns { world, seen: HashMap::new() };
    let delta = [to[0] - from[0], to[1] - from[1]];
    let length = delta[0].hypot(delta[1]);
    let n = length.floor() as usize + 1;
    let (width, height) = (n * scale, (hi - lo + 1) as usize * scale);
    let mut image = vec![0u8; width * height * 3];
    for i in 0..n {
        let t = i as f64 / length.max(1.0);
        let (x, z) = ((from[0] + delta[0] * t).floor() as i32, (from[1] + delta[1] * t).floor() as i32);
        let c = cols.at(x, z);
        for y in lo..=hi {
            let solid = cols.solid(x, y, z);
            let wet = c.water != DRY && y >= c.bottom.floor() as i32 && y < c.water.ceil() as i32;
            let mut color = if solid {
                EARTH
            } else if wet || (y < 63 && f64::from(y) + 0.5 < 63.0 && c.ground < 63.0) {
                WATER
            } else {
                SKY
            };
            if y == c.ground.floor() as i32 {
                color = MAP;
            }
            if c.floor < f32::MAX && y == c.floor.floor() as i32 && c.floor < c.ground {
                color = FLOOR;
            }
            for py in 0..scale {
                for px in 0..scale {
                    let o = (((hi - y) as usize * scale + py) * width + i * scale + px) * 3;
                    image[o..o + 3].copy_from_slice(&color);
                }
            }
        }
    }
    save(out, &image, width, height)
}

/// The stretches (each its pieces) running into and out of the one nearest a map point, in order downstream:
/// `up` stretches above it and `down` below it, following the main stream up.
pub fn course(t: &Tile, p: [f64; 2], up: usize, down: usize) -> Vec<&[Segment]> {
    let stretches: Vec<&[Segment]> =
        t.links.iter().map(|l| &t.segments[l.first as usize..l.last as usize]).filter(|s| !s[0].still).collect();
    let near = |s: &[Segment]| {
        s.iter()
            .map(|g| {
                let m = [f64::from(g.a[0] + g.b[0]) / 2.0, f64::from(g.a[1] + g.b[1]) / 2.0];
                (m[0] - p[0]).hypot(m[1] - p[1])
            })
            .fold(f64::MAX, f64::min)
    };
    let Some(&here) = stretches.iter().min_by(|a, b| near(a).total_cmp(&near(b))) else { return Vec::new() };
    let close = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 1.0;
    let mut list = vec![here];
    for _ in 0..up {
        let head = list[0][0].a;
        // the largest flowing in
        let above = stretches
            .iter()
            .filter(|s| close(s[s.len() - 1].b, head) && !s[0].dry)
            .max_by(|a, b| a[0].flow.total_cmp(&b[0].flow));
        match above {
            Some(&s) => list.insert(0, s),
            None => break,
        }
    }
    for _ in 0..down {
        let tail = list[list.len() - 1];
        let end = tail[tail.len() - 1].b;
        match stretches.iter().find(|s| close(s[0].a, end) && s[0].level <= tail[0].level) {
            Some(&s) => list.push(s),
            None => break,
        }
    }
    list
}

/// Points down a course's centre line a block apart (map points), with the stretch each lies on.
pub fn walk<'a>(course: &[&'a [Segment]]) -> Vec<([f64; 2], &'a Segment, usize)> {
    let mut points = Vec::new();
    for (k, s) in course.iter().enumerate() {
        for g in s.iter() {
            let (a, b) = ([f64::from(g.a[0]), f64::from(g.a[1])], [f64::from(g.b[0]), f64::from(g.b[1])]);
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let steps = len.ceil().max(1.0) as usize;
            for i in 0..steps {
                let t = i as f64 / steps as f64;
                points.push(([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], g, k));
            }
        }
    }
    points
}

/// A long profile down the river nearest a world point: the ground beside it and under it, its bed and its water,
/// `scale_x` blocks a pixel along and `scale_y` pixels a block up.
pub fn profile(
    world: &Arc<continents::World>,
    x: i32,
    z: i32,
    up: usize,
    down: usize,
    out: &Path,
) -> Result<(), Box<dyn Error>> {
    let (px, pz) = world.map_point(x, z);
    let (tx, tz) = (((px + SIZE / 2.0) / SIZE).floor(), ((pz + SIZE / 2.0) / SIZE).floor());
    let cell = world.tile(tx as i32, tz as i32);
    let t = cell.get().ok_or("no tile")?;
    let course = course(t, [px - tx * SIZE, pz - tz * SIZE], up, down);
    let points = walk(&course);
    let place = |p: [f32; 2]| world.unwarp(f64::from(p[0]) + tx * SIZE, f64::from(p[1]) + tz * SIZE);
    for s in &course {
        let (a, b) = (place(s[0].a), place(s[s.len() - 1].b));
        println!(
            "stretch {:.0} {:.0} -> {:.0} {:.0}: level {} drop {} half {:.1} flow {:.0} wall {:.2} speed {:.2}",
            a.0, a.1, b.0, b.1, s[0].level, s[0].drop, s[0].half, s[0].flow, s[0].wall, s[0].speed
        );
    }
    if points.is_empty() {
        return Err("no river near".into());
    }
    // each block along: the world column at the centre line, and the ground 3 half-widths out to either side
    let mut rows = Vec::new();
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    let (mut dry, mut run, mut worst) = (0, 0, 0);
    for (i, &(p, g, _)) in points.iter().enumerate() {
        let next = points.get(i + 1).map_or(p, |q| q.0);
        let (dx, dz) = (next[0] - p[0], next[1] - p[1]);
        let l = dx.hypot(dz).max(1e-9);
        let side = |o: f64| {
            let q = [p[0] - dz / l * o + tx * SIZE, p[1] + dx / l * o + tz * SIZE];
            let (wx, wz) = world.unwarp(q[0], q[1]);
            world.column(wx.round() as i32, wz.round() as i32)
        };
        let c = side(0.0);
        let out = f64::from(g.half) * 3.0 + 24.0;
        let banks = [side(-out), side(out)];
        let edge = |c: &Column| f64::from(c.ground.min(c.floor).max(c.bank));
        let bed = edge(&c);
        let water = if c.water == DRY { f64::NAN } else { f64::from(c.water) };
        if water.is_nan() || water <= bed {
            dry += 1;
            run += 1;
            worst = worst.max(run);
        } else {
            run = 0;
        }
        let beside = (edge(&banks[0]) + edge(&banks[1])) / 2.0;
        for v in [bed, beside, f64::from(g.level)] {
            lo = lo.min(v);
            hi = hi.max(v);
        }
        rows.push((bed, water, beside, f64::from(g.level), f64::from(g.drop)));
    }
    println!(
        "{} stretches, {} blocks; {} dry blocks on the centre line, the longest run {}",
        course.len(),
        points.len(),
        dry,
        worst
    );
    let (lo, hi) = ((lo - 6.0).floor() as i32, (hi + 6.0).ceil() as i32);
    let sy = 4usize;
    let sx = (points.len() / 1600).max(1);
    let (width, height) = (points.len() / sx + 1, (hi - lo + 1) as usize * sy);
    let mut image = vec![0u8; width * height * 3];
    for (i, &(bed, water, beside, _, _)) in rows.iter().enumerate().step_by(sx) {
        let col = i / sx;
        for py in 0..height {
            let y = f64::from(hi) - py as f64 / sy as f64;
            let color = if y < bed {
                EARTH
            } else if !water.is_nan() && y < water {
                WATER
            } else if y < beside {
                [190, 160, 120]
            } else {
                SKY
            };
            let o = (py * width + col) * 3;
            image[o..o + 3].copy_from_slice(&color);
        }
    }
    save(out, &image, width, height)
}
