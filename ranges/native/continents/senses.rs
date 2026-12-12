//! What the map says round a place, for the other mods of the pack (docs/modpack-synergy.md): Big Skies' weather and
//! Horizon Wilds' ambience read the terrain here rather than guessing it from the biome under the player.
//!
//! Nothing here changes the terrain: it only reads the map (columns, tiles, glaciers, geothermal sites), and is
//! called off the game's threads (glue.rs `senses`), since a tile can take seconds to build the first time.
//!
//! - `senses`: one place, in some detail: its climate as the land shows it (aridity, the snow line, ice), how
//!   exposed it stands, the coast and its cliffs, and the water and the hot ground within earshot: streams by the
//!   area they drain, falls by their drop, and the geothermal sites' springs, geysers and steam vents.
//! - `cell`: a square of land summed up (its lowest, mean and highest ground, its sea and water, its climate), for a
//!   weather grid or a fog layer that sits on the valley floors.

use super::{Column, DRY, World, ecology, geothermal, glaciers, surface, tile};
use std::sync::Arc;

const SEA: f32 = 63.0;
/// Streams are looked for this far round (blocks), on a lattice this fine.
const STREAM_REACH: i32 = 176;
const STREAM_STEP: i32 = 8;
/// Streams told, nearest first.
const STREAMS: usize = 8;
/// Falls and geothermal vents: how far they are told.
pub const FALL_REACH: f64 = 1500.0;
pub const VENT_REACH: f64 = 3000.0;
/// Volcanoes: how far they are told (their smoke stands high, seen from far).
pub const VOLCANO_REACH: f64 = 3000.0;
const FALLS: usize = 12;
const VENTS: usize = 48;
/// The least drop that is a waterfall here (Big Skies' own, falls.rs MIN_DROP).
const MIN_DROP: f32 = 10.0;

/// A stream within earshot: the nearest of its water to the place, the water's level there, the area it drains
/// (km2: its size), its current (blocks a second) and its width (blocks).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stream {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub area: f32,
    pub speed: f32,
    pub width: f32,
}

/// A waterfall: the middle of its plunge (on the pool's surface at its foot), its drop and its width.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fall {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub drop: f32,
    pub width: f32,
}

/// What a geothermal vent is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vent {
    /// A hot pool (a spring, a terrace's lobe): steam off it, bubbling.
    Spring,
    /// A geyser's cone: it plays now and then.
    Geyser,
    /// A steam vent in the ground (Iceland's).
    Steam,
    /// A lava fissure (Iceland's): heat haze and a little smoke.
    Fissure,
}

/// One vent: where (its middle, the ground or water there), what, and how big (blocks across).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hot {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vent: Vent,
    pub size: f32,
    /// The site's kind: 0 Yellowstone, 1 Iceland, 2 the Dead Sea (its rim is salt).
    pub site: u8,
    /// A geyser that plays all the time (lava under it), not now and then.
    pub steady: bool,
}

/// What a shore is at its waterline (the coasts pass: surface.rs's shore strip).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shore {
    #[default]
    None,
    /// A sand beach.
    Sand,
    /// The arid coast's red sand.
    RedSand,
    /// Shingle: gravel.
    Shingle,
    /// A rocky shore: bare rock, boulders.
    Rock,
    /// A mangrove's or a marsh's mud.
    Mud,
    /// A snowy shore.
    Snow,
    /// A cliff standing 8 or more over the water.
    Cliff,
}

/// The shore at a column at the waterline (dry land beside the sea).
pub fn shore_at(world: &Arc<World>, x: i32, z: i32) -> Shore {
    let c = world.cached_column(x, z);
    if c.ground >= SEA + 8.0 {
        return Shore::Cliff;
    }
    let snowy = ecology::surface(world, x, z, &c).is_some_and(|b| {
        [ecology::B::SnowyBeach, ecology::B::SnowyTaiga, ecology::B::SnowyPlains].iter().any(|&v| v as usize == b)
    });
    if snowy {
        return Shore::Snow;
    }
    if surface::slope(world, x, z) >= surface::STEEP {
        return Shore::Rock;
    }
    match surface::land_cover(world, x, z) as i32 {
        4 | 16 => Shore::Sand,
        15 => Shore::RedSand,
        3 => Shore::Shingle,
        5 | 6 => Shore::Mud,
        // (the biome's own ground: a beach's or a desert's sand, the badlands' red sand, a mangrove's mud)
        -1 => match ecology::surface(world, x, z, &c) {
            Some(b) if b == ecology::B::Beach as usize || b == ecology::B::Desert as usize => Shore::Sand,
            Some(b) if b == ecology::B::Badlands as usize => Shore::RedSand,
            Some(b) if b == ecology::B::MangroveSwamp as usize => Shore::Mud,
            _ => Shore::Rock,
        },
        _ => Shore::Rock,
    }
}

/// The place round one column.
#[derive(Clone, Debug, Default)]
pub struct Senses {
    pub x: i32,
    pub z: i32,
    pub ground: f32,
    /// The water's level here (DRY for none).
    pub water: f32,
    /// The air at sea level in vanilla's biome temperature (snow under 0.15, plains 0.8, desert 2), and how wet the
    /// land is (0 desert .. 1 rainforest and swamp): the map's rain, its rain shadows in it.
    pub temperature: f32,
    pub wetness: f32,
    /// How far into the arid country (ecology::aridity): under 0 outside it, 0 at its edge, about 0.3 deep in.
    pub aridity: f32,
    /// The snow line here (absolute y), and glacier ice: the share of the ground within about 40 blocks under ice,
    /// and whether the place itself is.
    pub snow_line: f32,
    pub ice: f32,
    pub on_ice: bool,
    /// How the ground stands over the land about it: 0 in a hollow or on a valley floor, 1 on a crest or summit.
    pub exposure: f32,
    /// How much of a glacial trough's (or fjord's) floor this is (0 to 1).
    pub trough: f32,
    /// The sea: how far (blocks), the way to it (a unit vector x z, zero when none within 160), and how much of the
    /// coast nearest is cliff (0 to 1: land standing 8 or more over the water within a few blocks of it).
    pub to_sea: f32,
    pub sea_dir: [f32; 2],
    pub cliffs: f32,
    /// The nearest coast's shore at its waterline straight toward the sea (none past 160 blocks), and its climate
    /// (0 frozen, 1 cold, 2 temperate, 3 warm, 4 hot): for the beach's own detail in Horizon Wilds (shells and
    /// starfish on a warm sand beach, none on rock or shingle).
    pub shore: Shore,
    pub shore_class: u8,
    /// Still water (a lake, a pond, a tarn) within about 32 blocks: 0 to 1.
    pub still: f32,
    pub streams: Vec<Stream>,
    /// How the water runs round the place, for the foam on it (Horizon Wilds).
    pub flow: Flow,
    pub falls: Vec<Fall>,
    pub vents: Vec<Hot>,
    /// The volcanoes within VOLCANO_REACH, nearest first (continents::peaks), for Horizon Wilds' smoke and embers.
    pub volcanoes: Vec<Volcano>,
    /// The caves under and about the place (caves/mod.rs: both tiers' lakes, falls and openings, at every depth).
    pub cave: super::caves::Sense,
}

/// A volcano: its crater's middle (world x z), its crater's radius (blocks) and rim (y), the lava's level in the
/// crater (y: its top block is a block under it) if it is active (None: dormant), whether it stands in the sea (a
/// volcanic island), and how far it is (blocks).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volcano {
    pub x: f32,
    pub z: f32,
    pub crater: f32,
    pub rim: f32,
    pub lava: Option<f32>,
    pub island: bool,
    pub distance: f32,
}

/// The streams' water round a place on a lattice FLOW_STEP blocks apart, FLOW_N a side (its north-west point at
/// `corner`): each point's current at the surface (blocks a second, x and z) and how rough the water runs there (0
/// to 1: the steeper its surface falls downstream and the faster it runs, the rougher), or None off a stream's water
/// (the sea and still water are none).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flow {
    pub corner: [i32; 2],
    pub points: Vec<Option<[f32; 3]>>,
}

pub const FLOW_STEP: i32 = 4;
pub const FLOW_N: usize = 21;

impl Flow {
    /// The point nearest x z: its current and roughness, if it is on a stream's water.
    pub fn at(&self, x: f64, z: f64) -> Option<[f32; 3]> {
        let step = f64::from(FLOW_STEP);
        let i = ((x - f64::from(self.corner[0])) / step).round();
        let j = ((z - f64::from(self.corner[1])) / step).round();
        let n = FLOW_N as f64;
        if !(0.0..n).contains(&i) || !(0.0..n).contains(&j) {
            return None;
        }
        *self.points.get(j as usize * FLOW_N + i as usize)?
    }
}

/// How the water runs at stream column `q` (world column x z): its current and roughness (`Flow`), or None.
fn flow_at(world: &Arc<World>, q: &Column, x: i32, z: i32) -> Option<[f32; 3]> {
    if !wet(q) || sea(q) || q.channel == u32::MAX {
        return None;
    }
    let [cx, cz] = q.current;
    let speed = cx.hypot(cz);
    if speed < 0.05 {
        return None;
    }
    // (how far its surface falls over the next 4 blocks downstream: a riffle, a rapid, a cascade)
    let (dx, dz) = (cx / speed * 4.0, cz / speed * 4.0);
    let below = world.cached_column(x + dx.round() as i32, z + dz.round() as i32);
    let fall = if wet(&below) && !sea(&below) { ((q.water - below.water) / 4.0).max(0.0) } else { 0.0 };
    let rough = (smooth(0.02, 0.2, fall) + 0.6 * smooth(0.8, 2.2, speed)).min(1.0);
    Some([cx, cz, rough])
}

/// Vanilla's biome temperature for the map's temperature (vanilla's multi-noise parameter, -1 to 1): at the middle of
/// each of its bands, that band's biomes' temperature (frozen about 0, cold 0.25, temperate 0.75, warm about 1, hot
/// 2), joined in straight lines (so snow, under 0.15, starts about the frozen band's edge, -0.45).
pub fn vanilla_temperature(t: f32) -> f32 {
    const AT: [(f32, f32); 6] = [(-1.0, -0.5), (-0.7, 0.0), (-0.3, 0.25), (0.025, 0.75), (0.375, 0.95), (0.775, 2.0)];
    if t <= AT[0].0 {
        return AT[0].1;
    }
    for w in AT.windows(2) {
        let ((a, va), (b, vb)) = (w[0], w[1]);
        if t <= b {
            return va + (vb - va) * (t - a) / (b - a);
        }
    }
    AT[AT.len() - 1].1
}

/// The map's temperature brought to sea level: the map cools its zones with the tier's height (tile::LAPSE).
pub fn sea_level(c: &Column) -> f32 {
    c.temperature + c.tier.max(0.0) / tile::LAPSE as f32
}

/// How wet the land is, 0 to 1, from the map's humidity, dry in the arid country.
pub fn wetness(c: &Column) -> f32 {
    let w = ((c.humidity + 0.6) / 1.4).clamp(0.0, 1.0);
    let a = ecology::aridity(c);
    if a > -0.1 { w.min((0.1 - a).clamp(0.0, 1.0) * 0.6) } else { w }
}

/// Open water in the column: over the ground, or in a channel cut into it (from `bottom` up to `water`).
fn wet(c: &Column) -> bool {
    c.water > DRY && (c.water > c.ground + 0.5 || c.bottom > DRY && c.bottom < c.water - 0.5)
}

fn sea(c: &Column) -> bool {
    c.to_sea <= 0.0 || (c.water > DRY && c.ground < SEA - 2.0 && c.to_sea < 8.0)
}

/// The tile holding the map point of world column x z, if it is built (the map's columns build it).
fn tile_of(world: &World, x: i32, z: i32) -> Option<(Arc<std::sync::OnceLock<tile::Tile>>, f64, f64)> {
    let (px, pz) = world.map_point(x, z);
    let tx = ((px + tile::SIZE / 2.0) / tile::SIZE).floor() as i32;
    let tz = ((pz + tile::SIZE / 2.0) / tile::SIZE).floor() as i32;
    Some((world.tile(tx, tz), f64::from(tx) * tile::SIZE, f64::from(tz) * tile::SIZE))
}

/// The area a channel drains (km2), from its tile's link.
fn area_of(world: &World, x: i32, z: i32, channel: u32) -> f32 {
    if channel == u32::MAX {
        return 0.0;
    }
    let Some((cell, _, _)) = tile_of(world, x, z) else { return 0.0 };
    cell.get().and_then(|t| t.links.get(channel as usize)).map_or(0.0, |l| l.area)
}

/// A stream's width (blocks) for the area it drains (km2: a brook starts at STREAM_CELLS cells, 0.014; a tile's
/// biggest rivers drain a few).
fn width_for(area: f32) -> f32 {
    (1.0 + 14.0 * area.max(0.0).sqrt()).min(24.0)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far round a place `senses` reads the map (blocks): the vents' sites (their middles within VENT_REACH and a
/// site's radius, under 200, and what is read round them) and the falls (FALL_REACH and the 400 kept round them).
pub const SENSES_REACH: f64 = VENT_REACH + 800.0;

/// `senses` if every tile it reads is built, else None: for the pack's reader, which builds no tile (mod.rs,
/// `read_only`).
pub fn senses_if_built(world: &Arc<World>, x: i32, z: i32) -> Option<Senses> {
    world.built_round(x, z, SENSES_REACH).then(|| senses(world, x, z))
}

/// `cell` if every tile it reads is built, else None (as `senses_if_built`).
pub fn cell_if_built(world: &Arc<World>, x: i32, z: i32, size: i32, n: i32) -> Option<Cell> {
    let half = f64::from(size) / 2.0;
    let mid = (x + size / 2, z + size / 2);
    world.built_round(mid.0, mid.1, half * std::f64::consts::SQRT_2).then(|| cell(world, x, z, size, n))
}

/// The place round column x z.
pub fn senses(world: &Arc<World>, x: i32, z: i32) -> Senses {
    let c = world.cached_column(x, z);
    let mut s = Senses {
        x,
        z,
        ground: c.ground,
        water: c.water,
        temperature: vanilla_temperature(sea_level(&c)),
        wetness: wetness(&c),
        aridity: ecology::aridity(&c),
        snow_line: surface::snow_line(f64::from(c.temperature)) as f32,
        trough: c.trough,
        to_sea: c.to_sea,
        ..Default::default()
    };

    // how it stands: over the mean of rings at 24, 64 and 160 blocks
    let ring = |r: f64| -> f32 {
        let n = 12;
        let sum: f32 = (0..n)
            .map(|k| {
                let a = f64::from(k) * std::f64::consts::TAU / f64::from(n);
                world.cached_column(x + (r * a.cos()) as i32, z + (r * a.sin()) as i32).ground
            })
            .sum();
        sum / n as f32
    };
    let (near, mid, far) = (ring(24.0), ring(64.0), ring(160.0));
    let rise = 0.5 * (c.ground - near) + 0.3 * (c.ground - mid) + 0.2 * (c.ground - far);
    s.exposure = smooth(-6.0, 24.0, rise);

    // ice: a 5 x 5 lattice 10 blocks apart
    let (mut iced, mut n) = (0, 0);
    for j in -2..=2 {
        for i in -2..=2 {
            let (t, _) = glaciers::ice(world, x + i * 10, z + j * 10);
            n += 1;
            if t > 0.0 {
                iced += 1;
            }
        }
    }
    s.ice = iced as f32 / n as f32;
    s.on_ice = glaciers::ice(world, x, z).0 > 0.0;

    // the sea: the way the distance to it falls, and the coast's cliffs along that way
    if c.to_sea < 160.0 {
        let d = |dx: i32, dz: i32| world.cached_column(x + dx, z + dz).to_sea;
        let (gx, gz) = (d(8, 0) - d(-8, 0), d(0, 8) - d(0, -8));
        let len = gx.hypot(gz);
        if len > 1e-3 {
            s.sea_dir = [-gx / len, -gz / len];
        }
        let mut cliff = 0.0;
        let rays = [-0.5f32, 0.0, 0.5];
        for turn in rays {
            let (cs, sn) = (turn.cos(), turn.sin());
            let dir = [s.sea_dir[0] * cs - s.sea_dir[1] * sn, s.sea_dir[0] * sn + s.sea_dir[1] * cs];
            let mut last_land = c.ground;
            let mut t = 0.0f32;
            while t < c.to_sea + 24.0 {
                let q = world.cached_column(x + (dir[0] * t) as i32, z + (dir[1] * t) as i32);
                if sea(&q) {
                    if last_land >= SEA + 8.0 {
                        cliff += 1.0;
                    }
                    // (the shore straight ahead: the last dry column before the sea's water, a block at a time from a
                    // little back, for the map's `to_sea` is 0 on the beach's seaward edge too)
                    if turn == 0.0 {
                        let wet = |q: &super::Column| q.ground < SEA && q.water <= DRY && q.to_sea <= 0.0;
                        let at = |b: f32| (x + (dir[0] * b) as i32, z + (dir[1] * b) as i32);
                        let mut b = (t - 3.0).max(0.0);
                        let end = t + 24.0;
                        while b < end {
                            let (wx, wz) = at(b + 1.0);
                            if wet(&world.cached_column(wx, wz)) {
                                break;
                            }
                            b += 1.0;
                        }
                        let (lx, lz) = at(b);
                        let l = world.cached_column(lx, lz);
                        if b < end && !wet(&l) && l.water <= DRY {
                            s.shore = shore_at(world, lx, lz);
                            s.shore_class = ecology::class(&l) as u8;
                        }
                    }
                    break;
                }
                last_land = q.ground;
                t += 3.0;
            }
        }
        s.cliffs = cliff / rays.len() as f32;
    }

    // streams and still water: a lattice round the place, each channel once (its water nearest the place)
    let mut streams: Vec<(f32, u32, Stream)> = Vec::new();
    let (mut still, mut still_n) = (0.0f32, 0.0f32);
    let r = STREAM_REACH / STREAM_STEP;
    for j in -r..=r {
        for i in -r..=r {
            let (qx, qz) = (x + i * STREAM_STEP, z + j * STREAM_STEP);
            let d = ((i * i + j * j) as f32).sqrt() * STREAM_STEP as f32;
            if d > STREAM_REACH as f32 {
                continue;
            }
            let q = world.cached_column(qx, qz);
            let wet = wet(&q);
            if d <= 32.0 {
                still_n += 1.0;
                if wet && !sea(&q) && q.current[0].hypot(q.current[1]) < 0.05 {
                    still += 1.0;
                }
            }
            if !wet || sea(&q) || q.channel == u32::MAX {
                continue;
            }
            let speed = q.current[0].hypot(q.current[1]);
            if speed < 0.05 {
                continue;
            }
            let found = Stream { x: qx as f32, y: q.water, z: qz as f32, area: 0.0, speed, width: 0.0 };
            match streams.iter_mut().find(|(_, ch, _)| *ch == q.channel) {
                Some(e) if e.0 > d => *e = (d, q.channel, found),
                Some(_) => {}
                None => streams.push((d, q.channel, found)),
            }
        }
    }
    s.still = if still_n > 0.0 { (still / still_n * 2.5).min(1.0) } else { 0.0 };
    streams.sort_by(|a, b| a.0.total_cmp(&b.0));
    streams.truncate(STREAMS);
    s.streams = streams
        .into_iter()
        .map(|(_, ch, mut st)| {
            st.area = area_of(world, st.x as i32, st.z as i32, ch);
            st.width = width_for(st.area);
            st
        })
        .collect();

    // the water's flow round the place, for its foam
    let half = (FLOW_N as i32 / 2) * FLOW_STEP;
    s.flow.corner = [x - half, z - half];
    s.flow.points = (0..FLOW_N * FLOW_N)
        .map(|k| {
            let (qx, qz) = (x - half + (k % FLOW_N) as i32 * FLOW_STEP, z - half + (k / FLOW_N) as i32 * FLOW_STEP);
            flow_at(world, &world.cached_column(qx, qz), qx, qz)
        })
        .collect();

    s.falls = falls_near(world, x, z, FALL_REACH);
    s.vents = vents_near(world, x, z, VENT_REACH);
    s.volcanoes = volcanoes_near(world, x, z, VOLCANO_REACH);
    s.cave = super::caves::sense(world, x, z);
    s
}

/// The volcanoes within `reach` of column x z, nearest first.
pub fn volcanoes_near(world: &Arc<World>, x: i32, z: i32, reach: f64) -> Vec<Volcano> {
    let (px, pz) = world.map_point(x, z);
    let mut out: Vec<Volcano> = super::peaks::volcanoes_near(world, px, pz, reach * 1.1)
        .into_iter()
        .filter_map(|p| {
            let (wx, wz) = world.unwarp(p.x, p.z);
            let distance = (wx - f64::from(x)).hypot(wz - f64::from(z));
            (distance <= reach).then(|| Volcano {
                x: wx as f32,
                z: wz as f32,
                crater: p.crater as f32,
                rim: super::peaks::rim_of(&p) as f32,
                lava: p.lava.map(|l| l as f32),
                island: p.kind == super::peaks::Kind::Island,
                distance: distance as f32,
            })
        })
        .collect();
    out.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    out
}

/// The map's waterfalls (tile.falls) with their foot within `reach` of column x z, nearest first.
pub fn falls_near(world: &Arc<World>, x: i32, z: i32, reach: f64) -> Vec<Fall> {
    let (px, pz) = world.map_point(x, z);
    let mut out: Vec<(f64, Fall)> = Vec::new();
    let half = tile::SIZE / 2.0;
    let (t0x, t1x) = (((px - reach + half) / tile::SIZE).floor() as i32, ((px + reach + half) / tile::SIZE).floor() as i32);
    let (t0z, t1z) = (((pz - reach + half) / tile::SIZE).floor() as i32, ((pz + reach + half) / tile::SIZE).floor() as i32);
    for tz in t0z..=t1z {
        for tx in t0x..=t1x {
            let cell = world.tile(tx, tz);
            let Some(t) = cell.get() else { continue };
            let (cx, cz) = (f64::from(tx) * tile::SIZE, f64::from(tz) * tile::SIZE);
            for f in &t.falls {
                let (mx, mz) = (cx + f64::from(f[0]), cz + f64::from(f[1]));
                // (the map's warp moves a point under 200 blocks: far ones are left before the costly unwarp)
                if (mx - px).hypot(mz - pz) > reach + 400.0 || f[3] < MIN_DROP {
                    continue;
                }
                let (wx, wz) = world.unwarp(mx, mz);
                let d = (wx - f64::from(x)).hypot(wz - f64::from(z));
                if d > reach {
                    continue;
                }
                let lip = world.cached_column(wx as i32, wz as i32);
                let width = width_for(area_of(world, wx as i32, wz as i32, lip.channel)).min(16.0);
                out.push((d, Fall { x: wx as f32, y: f[2] - f[3], z: wz as f32, drop: f[3], width }));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.truncate(FALLS);
    out.into_iter().map(|(_, f)| f).collect()
}

/// The geothermal vents of the sites within `reach` of column x z, nearest first.
pub fn vents_near(world: &Arc<World>, x: i32, z: i32, reach: f64) -> Vec<Hot> {
    let cells = (reach / f64::from(geothermal::CELL)).ceil() as i32 + 1;
    let (cx, cz) = (x.div_euclid(geothermal::CELL), z.div_euclid(geothermal::CELL));
    let mut out: Vec<(f64, Hot)> = Vec::new();
    for dz in -cells..=cells {
        for dx in -cells..=cells {
            // (a cell all further than the reach and a site's radius holds no vent told here: not read at all)
            let (x0, z0) = (f64::from((cx + dx) * geothermal::CELL), f64::from((cz + dz) * geothermal::CELL));
            let span = f64::from(geothermal::CELL);
            let near_x = (f64::from(x) - x0).clamp(0.0, span) + x0 - f64::from(x);
            let near_z = (f64::from(z) - z0).clamp(0.0, span) + z0 - f64::from(z);
            if near_x.hypot(near_z) > reach + 400.0 {
                continue;
            }
            let Some(site) = geothermal::site(world, cx + dx, cz + dz) else { continue };
            let d = (site.x - f64::from(x)).hypot(site.z - f64::from(z));
            if d > reach + site.r {
                continue;
            }
            let kind = match site.kind {
                geothermal::Kind::Yellowstone => 0,
                geothermal::Kind::Iceland => 1,
                geothermal::Kind::DeadSea => 2,
            };
            let before = out.len();
            let mut push = |px: f64, pz: f64, y: f32, vent: Vent, size: f32, steady: bool| {
                let d = (px - f64::from(x)).hypot(pz - f64::from(z));
                out.push((d, Hot { x: px as f32, y, z: pz as f32, vent, size, site: kind, steady }));
            };
            for p in &site.pools {
                let geyser = p.form == geothermal::Form::Geyser;
                let hot = p.hot || matches!(p.form, geothermal::Form::Magma | geothermal::Form::MudPot);
                if !hot && !geyser || p.form == geothermal::Form::Lake {
                    continue;
                }
                let vent = if geyser { Vent::Geyser } else { Vent::Spring };
                push(p.x, p.z, p.level as f32 + 1.0, vent, (2.0 * p.r) as f32, geyser && p.continuous);
            }
            for v in &site.steam {
                let g = world.cached_column(v[0] as i32, v[1] as i32).ground;
                push(v[0], v[1], g, Vent::Steam, 2.0, false);
            }
            for (a, b, level) in &site.fissures {
                let (mx, mz) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
                push(mx, mz, *level as f32, Vent::Fissure, (a[0] - b[0]).hypot(a[1] - b[1]) as f32, false);
            }
            // a site with no vents of its own (a cold one) still steams faintly at its middle
            if out.len() == before && kind != 2 {
                let d = (site.x - f64::from(x)).hypot(site.z - f64::from(z));
                let hot = Hot { x: site.x as f32, y: site.ground as f32 + 1.0, z: site.z as f32, vent: Vent::Steam, size: site.r as f32 * 0.3, site: kind, steady: false };
                out.push((d, hot));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.truncate(VENTS);
    out.into_iter().map(|(_, h)| h).collect()
}

/// A geyser's eruption as the game's own block was seen playing it (seconds of the world's clock, its game time / 20):
/// when it began, and when it ended (None while it plays).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eruption {
    pub began: f64,
    pub ended: Option<f64>,
}

/// How hard a geyser plays at `now` after the eruption its block was last seen in (None: never seen erupting): up in
/// a second and a half as the block erupts, 1 while it plays, falling away over four seconds when it stops, and a
/// tail of steam for twenty after. Between eruptions, 0.
pub fn geyser(e: Option<Eruption>, now: f64) -> f32 {
    let Some(e) = e else { return 0.0 };
    let smooth = |a: f64, b: f64, v: f64| {
        let k = ((v - a) / (b - a)).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let v = match e.ended {
        None => smooth(0.0, 1.5, now - e.began),
        Some(end) => {
            let peak = smooth(0.0, 1.5, end - e.began);
            let after = now - end;
            peak * if after < 4.0 { 1.0 - 0.75 * smooth(0.0, 4.0, after) } else { 0.25 * (1.0 - smooth(4.0, 24.0, after)) }
        }
    };
    v as f32
}

/// The geysers' own blocks, as watched for the pack: the game erupts a geyser by its potent sulfur block (its state
/// turns `erupting` for a few seconds, on a countdown the block keeps itself), and the sky's column and the ambience's
/// roar follow what that block is seen doing, so there is one clock, the game's. Ranges builds each geyser with its
/// sulfur under three blocks of water at the vent (geothermal.rs, `Form::Geyser`); where the block isn't loaded (out of
/// view) nothing is seen and the geyser only simmers.
#[derive(Debug, Default)]
pub struct Geysers {
    /// Each geyser by its column: the height its block was found at, the eruption last seen, when it was last asked.
    seen: std::collections::HashMap<[i32; 2], (Option<i32>, Option<Eruption>, f64)>,
}

impl Geysers {
    /// How hard the geyser `v` plays at `now`, from `read`: the `potent_sulfur_state` of the block at a place (None
    /// where there is no such block, or nothing loaded). Asked twice at the same `now` (one mod, then another), the
    /// same answer.
    pub fn see(&mut self, v: &Hot, now: f64, read: impl Fn([i32; 3]) -> Option<String>) -> f32 {
        if v.steady {
            return 1.0;
        }
        if self.seen.len() > 64 {
            self.seen.retain(|_, e| (now - e.2).abs() < 120.0);
        }
        let (x, z) = (v.x.floor() as i32, v.z.floor() as i32);
        let e = self.seen.entry([x, z]).or_insert((None, None, now));
        e.2 = now;
        // the world's clock ran back (another world, a reload): what was seen no longer holds
        if e.1.is_some_and(|w| now + 1.0 < w.began) {
            e.1 = None;
        }
        let mut state = e.0.and_then(|y| read([x, y, z]));
        if state.is_none() {
            // the sulfur sits four under the vent's top (v.y is the water's level + 1); look a little round it
            let top = v.y.floor() as i32;
            if let Some((y, s)) = (top - 9..=top).rev().find_map(|y| read([x, y, z]).map(|s| (y, s))) {
                e.0 = Some(y);
                state = Some(s);
            }
        }
        let playing = matches!(state.as_deref(), Some("erupting" | "continuous"));
        match (&mut e.1, playing) {
            (Some(w), true) if w.ended.is_none() => {}
            (_, true) => e.1 = Some(Eruption { began: now, ended: None }),
            (Some(w), false) if w.ended.is_none() => w.ended = Some(now),
            _ => {}
        }
        geyser(e.1, now)
    }
}

/// A square of land summed up, for a weather grid or a fog layer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    /// Its lowest, mean and highest ground (absolute y; the sea's floor counts as its surface, 63).
    pub low: f32,
    pub mean: f32,
    pub high: f32,
    /// The share of it that is sea, and that is open water of any kind.
    pub sea: f32,
    pub water: f32,
    /// The mean of `Senses::temperature` and `Senses::wetness` over it, its snow line (the lowest), and the share
    /// of it in the arid country.
    pub temperature: f32,
    pub wetness: f32,
    pub snow_line: f32,
    pub arid: f32,
}

/// The square of `size` blocks with its north-west corner at x z, read on an `n` x `n` lattice.
pub fn cell(world: &Arc<World>, x: i32, z: i32, size: i32, n: i32) -> Cell {
    let step = size as f32 / n as f32;
    let mut o = Cell { low: f32::MAX, high: f32::MIN, snow_line: f32::MAX, ..Default::default() };
    let count = (n * n) as f32;
    for j in 0..n {
        for i in 0..n {
            let (qx, qz) = (x + ((i as f32 + 0.5) * step) as i32, z + ((j as f32 + 0.5) * step) as i32);
            let q = world.cached_column(qx, qz);
            let top = if wet(&q) { q.water } else { q.ground };
            let top = if sea(&q) { SEA } else { top };
            o.low = o.low.min(top);
            o.high = o.high.max(top);
            o.mean += top / count;
            if sea(&q) {
                o.sea += 1.0 / count;
            }
            if wet(&q) {
                o.water += 1.0 / count;
            }
            o.temperature += vanilla_temperature(sea_level(&q)) / count;
            o.wetness += if sea(&q) { 0.75 } else { wetness(&q) } / count;
            o.snow_line = o.snow_line.min(surface::snow_line(f64::from(q.temperature)) as f32);
            if ecology::aridity(&q) >= 0.0 {
                o.arid += 1.0 / count;
            }
        }
    }
    o
}
