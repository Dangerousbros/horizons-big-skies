use crate::{
    continents::{
        self, Column, World,
        tile::{CELL, N, RIVER, SIZE},
    },
    render::{ground, surface},
};
use serde_json::{Value, json};
use std::{
    error::Error,
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

const KINDS: [&str; 5] = ["peak", "plateau", "cliffed_coast", "alpine_lake", "river_mouth"];
const DIRECTIONS: [(i32, i32); 8] = [(0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1)];

#[derive(Clone, Copy)]
pub struct Point {
    pub x: i32,
    pub z: i32,
    pub ground: f32,
    score: f64,
}

impl Point {
    fn new(x: i32, z: i32, c: Column, score: f64) -> Self {
        Self {
            x,
            z,
            ground: c.ground,
            score,
        }
    }
}

pub struct Scan {
    pub high: Point,
    groups: [Vec<Point>; 5],
}

impl Scan {
    pub fn points(&self, kind: &str) -> Vec<(i32, i32, i32)> {
        let i = KINDS.iter().position(|&k| k == kind).unwrap();
        self.groups[i].iter().map(|p| (p.x, p.z, p.ground as i32)).collect()
    }

    pub fn write(&self, seed: i64, out: &Path) -> Result<(), Box<dyn Error>> {
        let world = continents::world(seed);
        let mut spots = Vec::new();
        for (kind, points) in KINDS.iter().zip(&self.groups) {
            if points.len() < 3 {
                eprintln!("{kind}: found {} of 3, try a larger radius for more", points.len());
            }
            for p in points {
                spots.push(json!({
                    "kind": kind,
                    "target": { "x": p.x, "y": target_y(&world, *p), "z": p.z },
                    "camera": camera(&world, *p, *kind),
                }));
            }
        }
        if spots.is_empty() {
            return Err("no tour stops found, try a larger radius".into());
        }
        let mut writer = BufWriter::new(File::create(out)?);
        serde_json::to_writer_pretty(&mut writer, &json!({ "seed": seed, "spots": spots }))?;
        writeln!(writer)?;
        writer.flush()?;
        println!("wrote {}: {} spots", out.display(), spots.len());
        Ok(())
    }
}

fn tile_id(x: f64) -> i32 {
    ((x + SIZE / 2.0) / SIZE).floor() as i32
}

pub fn scan(seed: i64, radius: i32) -> Result<Scan, Box<dyn Error>> {
    if !(64..=128_000).contains(&radius) {
        return Err("radius must be between 64 and 128000 blocks".into());
    }
    let world = continents::world(seed);
    let mut high = Point::new(0, 0, world.column(0, 0), 0.0);
    let mut groups: [Vec<Point>; 5] = Default::default();
    for z in (-radius..=radius).step_by(64) {
        for x in (-radius..=radius).step_by(64) {
            let c = world.column(x, z);
            let g = f64::from(c.ground);
            let mild = (-0.3..=0.35).contains(&c.temperature);
            if c.ground > high.ground {
                high = Point::new(x, z, c, g);
            }
            if mild && g > 230.0 {
                groups[0].push(Point::new(x, z, c, g));
            }
            if mild && (100.0..220.0).contains(&g) {
                let (mx, mz) = world.map_point(x, z);
                let plateau = continents::landform::plateau_region(seed as u64, mx, mz);
                if plateau > 0.8 {
                    let relief = DIRECTIONS
                        .iter()
                        .map(|(dx, dz)| (g - f64::from(world.column(x + dx * 48, z + dz * 48).ground)).abs())
                        .fold(0.0, f64::max);
                    if relief < 12.0 {
                        groups[1].push(Point::new(x, z, c, plateau * 10.0 - relief + g / 50.0));
                    }
                }
            }
            if mild && (77.0..120.0).contains(&g) {
                let slope = DIRECTIONS
                    .iter()
                    .filter_map(|(dx, dz)| {
                        let sea = world.column(x + dx * 56, z + dz * 56);
                        (sea.ground < 63.0 && sea.water < 63.0)
                            .then_some((g - 63.0) / f64::from(*dx).hypot(f64::from(*dz)))
                    })
                    .fold(0.0, f64::max);
                if slope > 12.0 {
                    groups[2].push(Point::new(x, z, c, slope));
                }
            }
        }
    }
    let [_, _, _, lakes, mouths] = &mut groups;
    find_water_features(&world, radius, lakes, mouths);
    for points in &mut groups {
        points.sort_unstable_by(|a, b| b.score.total_cmp(&a.score).then(a.x.cmp(&b.x)).then(a.z.cmp(&b.z)));
        let mut picks: Vec<Point> = Vec::new();
        for point in points.drain(..) {
            // Take a different feature before picking more points along the same ridge or shore.
            if picks
                .iter()
                .all(|p| i64::from(p.x - point.x).pow(2) + i64::from(p.z - point.z).pow(2) >= 1500_i64.pow(2))
            {
                picks.push(point);
                if picks.len() == 3 {
                    break;
                }
            }
        }
        *points = picks;
    }
    Ok(Scan { high, groups })
}

fn find_water_features(world: &World, radius: i32, lakes: &mut Vec<Point>, mouths: &mut Vec<Point>) {
    // A coarse grid often misses river channels. Follow the map's own low river segments towards the sea.
    let r = f64::from(radius) + 100.0;
    let [hx, hz] = world.home();
    let tiles =
        (tile_id(hx - r)..=tile_id(hx + r)).flat_map(|tx| (tile_id(hz - r)..=tile_id(hz + r)).map(move |tz| (tx, tz)));
    for (tx, tz) in tiles {
        let tile = world.tile(tx, tz);
        let tile = tile.get().unwrap();
        let local =
            |[x, z]: [f32; 2]| world.unwarp(f64::from(tx) * SIZE + f64::from(x), f64::from(tz) * SIZE + f64::from(z));
        let centre = |i: usize| (i as f64 - (N / 2) as f64) * CELL;
        let coord = |p: f32| {
            (f64::from(p) / CELL + (N / 2) as f64)
                .round()
                .clamp(0.0, (N - 1) as f64) as usize
        };
        for (i, &level) in tile.lake.iter().enumerate() {
            if level <= 120 - 63 {
                continue;
            }
            let (x, z) = local([centre(i % N) as f32, centre(i / N) as f32]);
            if x.abs().max(z.abs()) <= f64::from(radius) {
                let (x, z) = (x.round() as i32, z.round() as i32);
                let c = world.column(x, z);
                if c.water > 120.0 && c.bottom == c.water - 48.0 && ground(c) < f64::from(c.water) {
                    lakes.push(Point::new(x, z, c, f64::from(c.water)));
                }
            }
        }
        for l in &tile.links {
            let s = &tile.segments[l.last as usize - 1];
            let a = tile.segments[l.first as usize].a;
            let destination = coord(s.b[1]) * N + coord(s.b[0]);
            if f64::from(s.flow) < RIVER || s.level != 63.0 || s.still || tile.height[destination] > 0.0 {
                continue;
            }
            let (ax, az) = local(a);
            let (bx, bz) = local(s.b);
            if bx.abs().max(bz.abs()) > f64::from(radius) {
                continue;
            }
            let (dx, dz) = (bx - ax, bz - az);
            let (x, z) = (bx.round() as i32, bz.round() as i32);
            let here = world.column(x, z);
            let (sea_x, sea_z) = ((bx + dx * 0.7).round() as i32, (bz + dz * 0.7).round() as i32);
            let sea = world.column(sea_x, sea_z);
            if sea.ground < 62.0 && sea.water <= 63.0 && here.current != [0.0; 2] {
                mouths.push(Point::new(x, z, here, f64::from(s.flow)));
            }
        }
    }
}

fn target_y(world: &World, p: Point) -> f64 {
    surface(world.column(p.x, p.z)) + 2.0
}

fn camera(world: &World, p: Point, kind: &str) -> Value {
    let target_y = target_y(world, p);
    let mut best = (f64::INFINITY, 0.0, 0, 0);
    for (dx, dz) in DIRECTIONS {
        let (x, z) = (p.x + dx * 180, p.z + dz * 180);
        let local = surface(world.column(x, z));
        let mut y = (local + 28.0).max(target_y + 14.0);
        // Work backwards from the target so the sightline clears ridges even near the feature.
        for i in 1..=24 {
            let t = f64::from(i) / 24.0;
            let h = surface(world.column(p.x + dx * 180 * i / 24, p.z + dz * 180 * i / 24));
            y = y.max(target_y + (h + 2.0 - target_y) / t);
        }
        let sea_view = matches!(kind, "cliffed_coast" | "river_mouth") && local <= 63.0;
        let cost = y + if sea_view { -50.0 } else { 0.0 };
        if cost < best.0 {
            best = (cost, y, x, z);
        }
    }
    let (_, y, x, z) = best;
    let y = y.ceil();
    let (dx, dz) = (f64::from(p.x - x), f64::from(p.z - z));
    json!({
        "x": x,
        "y": y,
        "z": z,
        "yaw": (-dx).atan2(dz).to_degrees(),
        "pitch": (y - target_y).atan2(dx.hypot(dz)).to_degrees(),
    })
}
