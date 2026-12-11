//! Small and medium landforms (stage 5, docs/landforms.md): something to look at every couple of hundred blocks, and
//! a landmark every 600-800, each where the land explains it.
//!
//! Sites sit on two grids of the *map* (so near terrain, far terrain, water and biomes, which all read `column()`,
//! agree): a common site in some of the COMMON-block cells and a landmark in some of the LANDMARK-block cells. A site
//! keeps its reach inside its own cell, so a column asks only its own two cells. Each cell's site is chosen and sized
//! from the land without landforms (`World::base_at_map`), read once a thread and kept: what stands there (sea off a
//! cliff, a flat valley floor, a ridge, a high hollow, dry country...) picks the kind, and the ground about it sizes
//! it. Then `shape` builds it into the column, after the rock's strata and before the lip clamp, never within reach
//! of a stream (sites keep clear of them), so the drainage holds: no fins, no water over its banks, mouths open.
//!
//! The kinds (`Kind`), by family:
//! - coast: sea stacks off cliffed headlands, skerries off low coasts (with a tombolo of sand to the shore when
//!   near), and salt-marsh flats at sheltered inlet heads (`cover`);
//! - water: ponds and marsh pools on flat floors, tarns in high hollows, spring pools at the heads of streams, lakes
//!   in benches walled by the strata (landmarks), hot pools in the volcanic country (rare), and islands in the small
//!   rivers (`island`, no site);
//! - rock: tors on ridges, lone erratics and boulder fields (`scatter`, data features), hoodoo clusters and buttes
//!   or mesas in the dry country, basalt crags in the volcanic country, and crag detail on steep ground everywhere
//!   (`crag`);
//! - cold: ice tongues down high hollows above the snow line, frozen tarns (tarns freeze in the cold), and
//!   wind-scoured ridges (`cover`).
use super::{Column, DRY, World, ops, smooth};
use std::{cell::RefCell, collections::HashMap};

/// The common grid and the largest reach of a common site (its centre stays this far inside its cell).
pub const COMMON: f64 = 128.0;
const COMMON_REACH: f64 = 28.0;
/// The landmark grid and a landmark's reach.
pub const LANDMARK: f64 = 576.0;
const LANDMARK_REACH: f64 = 96.0;
/// The share of cells holding a site (where the land offers one).
const COMMON_CHANCE: f64 = 0.45;
const LANDMARK_CHANCE: f64 = 0.97;
/// Candidate points tried in a landmark's cell; and from which try on any knoll or open ground will do.
const LANDMARK_TRIES: u64 = 18;
const LANDMARK_ANY: u64 = 10;
/// Sites keep this far (blocks, past their reach) from any stream, and the sea's sites from any mouth.
const STREAM_CLEAR: f64 = 8.0;
const MOUTH_CLEAR: f64 = 30.0;
/// On a plain (mod.rs PLAINS) the flat ground would make nearly every site a pond, and every landmark by a rise a bench
/// lake: there a pond is passed over PLAIN_THIN.0 of the time, a bench lake PLAIN_THIN.1 (full from half a plain's
/// weight, `plain_thin`), so the still waters stay about as common as before the plains (237 / 278 ponds on 20261112
/// / 777, from 170 / 316; 637 without this) and the rock's forms keep their share.
const PLAIN_THIN: (f64, f64) = (0.85, 0.95);

/// How often a still water is passed over here (PLAIN_THIN): `most` of the time on a plain, fading out at its edges.
fn plain_thin(world: &World, x: f64, z: f64, most: f64) -> f64 {
    most * smooth(0.0, 0.5, world.plain_at(x, z))
}

/// A site's own draw in 0..1 for `salt`, apart from its sequence (so the sites off the plains are as they were).
fn draw(s: u64, salt: u64) -> f64 {
    (ops::mix(&[s, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    // coast
    Stack,
    Skerry,
    Marsh,
    Spit,
    Fan,
    // water
    Pond,
    Tarn,
    Spring,
    Lake,
    HotPool,
    Oxbow,
    // rock
    Tor,
    Outcrop,
    Erratic,
    Boulders,
    Hoodoos,
    Butte,
    Mesa,
    Basalt,
    // cold
    IceTongue,
    Scoured,
}

impl Kind {
    pub fn family(self) -> &'static str {
        match self {
            Kind::Stack | Kind::Skerry | Kind::Marsh | Kind::Spit | Kind::Fan => "coast",
            Kind::Pond | Kind::Tarn | Kind::Spring | Kind::Lake | Kind::HotPool | Kind::Oxbow => "water",
            Kind::Tor
            | Kind::Outcrop
            | Kind::Erratic
            | Kind::Boulders
            | Kind::Hoodoos
            | Kind::Butte
            | Kind::Mesa
            | Kind::Basalt => "rock",
            Kind::IceTongue | Kind::Scoured => "cold",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Stack => "sea stacks",
            Kind::Skerry => "skerry",
            Kind::Marsh => "salt marsh",
            Kind::Spit => "spit",
            Kind::Fan => "river fan",
            Kind::Oxbow => "ox-bow",
            Kind::Pond => "pond",
            Kind::Tarn => "tarn",
            Kind::Spring => "spring pool",
            Kind::Lake => "bench lake",
            Kind::HotPool => "hot pool",
            Kind::Tor => "tor",
            Kind::Outcrop => "outcrop",
            Kind::Erratic => "erratic",
            Kind::Boulders => "boulder field",
            Kind::Hoodoos => "hoodoos",
            Kind::Butte => "butte",
            Kind::Mesa => "mesa",
            Kind::Basalt => "basalt crag",
            Kind::IceTongue => "ice tongue",
            Kind::Scoured => "scoured ridge",
        }
    }
}

/// One site: its kind, centre (map point), size, and what it was sized from.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub kind: Kind,
    pub landmark: bool,
    pub x: f64,
    pub z: f64,
    /// Its radius (blocks), and its height (a stack's, a tor's...) or depth (a pond's).
    pub r: f64,
    pub h: f64,
    /// The ground its form stands on (a stack: the sea floor; a tor or butte: the ground at its foot), and a still
    /// water's level.
    pub base: f64,
    pub level: f64,
    /// A direction (a tombolo's, toward the shore; an ice tongue's, downhill), a unit vector; and the distance to the
    /// shore along it.
    pub dir: [f64; 2],
    pub reach: f64,
    pub seed: u64,
}

/// What `column()` knows of a column when it shapes the landforms.
pub struct Here {
    pub px: f64,
    pub pz: f64,
    /// The map's height over the sea, and the ground so far (absolute y).
    pub hs: f64,
    pub ground: f64,
    pub to_stream: f64,
    pub to_mouth: f64,
    /// How far the ground stands over the water below it (the detail's room).
    pub room: f64,
    pub temperature: f64,
    pub humidity: f64,
}

pub struct Shaped {
    pub ground: f64,
    /// Still water here: its level and the bed's code.
    pub water: Option<(f64, u8)>,
    /// Where a still water's rim is held (within a few blocks of its edge): the ground's least there, which nothing cut
    /// after the landforms (an undercut's open floor, carve.rs) may take it under; NEG_INFINITY elsewhere.
    pub rim: f64,
}

fn unit(seed: u64, a: i64, b: i64, salt: u64) -> f64 {
    (ops::mix(&[seed, a as u64, b as u64, salt]) >> 11) as f64 / (1u64 << 53) as f64
}

/// How dry the country is (0..1), as mod.rs's `arid`.
fn arid(t: f64, h: f64) -> f64 {
    smooth(-0.15, -0.55, h) * (0.35 + 0.65 * smooth(0.0, 0.45, t))
}

/// The volcanic rock country (surface.rs's second cold suite: deepslate, basalt and tuff).
pub fn volcanic(seed: u64, wx: f64, wz: f64, t: f64) -> bool {
    t < -0.2 && ops::fbm(seed ^ 0x57AA, wx, wz, 2500.0, 2) > 0.1
}

/// How cliffed the coast is (0 a beach, 1 cliffs), as mod.rs's sea cliffs.
fn cliffed(seed: u64, px: f64, pz: f64) -> f64 {
    smooth(0.0, 0.35, ops::fbm(seed ^ 0xC058, px, pz, 2000.0, 2))
}

/// The snow line at a temperature (surface.rs).
fn snow_line(t: f64) -> f64 {
    178.0 + 115.0 * t.clamp(-0.8, 0.9)
}

type Cache = HashMap<(u64, bool, i64, i64), Option<Site>>;
thread_local! {
    static SITES: RefCell<Cache> = RefCell::new(HashMap::new());
}

/// The site of a cell (a common cell, or a landmark's), made once a thread.
pub fn site(world: &World, landmark: bool, cx: i64, cz: i64) -> Option<Site> {
    let key = (world.seed(), landmark, cx, cz);
    if let Some(s) = SITES.with_borrow(|m| m.get(&key).copied()) {
        return s;
    }
    let s = ops::prof::time(13, || if landmark { find_landmark(world, cx, cz) } else { find_common(world, cx, cz) });
    SITES.with_borrow_mut(|m| {
        if m.len() > 50_000 {
            m.clear();
        }
        m.insert(key, s);
    });
    s
}

/// The land about a point: the base column, and the mean and lowest ground of a ring about it.
struct Look {
    c: Column,
    ring_mean: f64,
    ring_min: f64,
    ring_max: f64,
}

fn look(world: &World, x: f64, z: f64, r: f64) -> Look {
    let c = world.base_at_map(x, z);
    let (mut sum, mut lo, mut hi) = (0.0, f64::INFINITY, f64::NEG_INFINITY);
    for k in 0..12 {
        let a = k as f64 * std::f64::consts::TAU / 12.0;
        let g = surface_of(&world.base_at_map(x + r * a.cos(), z + r * a.sin()));
        sum += g;
        lo = lo.min(g);
        hi = hi.max(g);
    }
    Look { c, ring_mean: sum / 12.0, ring_min: lo, ring_max: hi }
}

/// The surface at a column: its water's, or its ground's (the sea's at 63 where the ground is under it).
fn surface_of(c: &Column) -> f64 {
    if c.water != DRY { f64::from(c.water) } else { f64::from(c.ground).max(63.0) }
}

/// Clear of streams and mouths by `r` + STREAM_CLEAR over a ring.
fn clear(world: &World, x: f64, z: f64, r: f64) -> bool {
    let c = world.base_at_map(x, z);
    if c.water != DRY || f64::from(c.to_water) < r + STREAM_CLEAR && f64::from(c.to_water) < f64::from(c.to_sea) - 1.0 {
        return false;
    }
    (0..8).all(|k| {
        let a = k as f64 * std::f64::consts::TAU / 8.0;
        let e = world.base_at_map(x + r * a.cos(), z + r * a.sin());
        e.water == DRY || f64::from(e.to_sea) <= 0.0 && e.ground < 63.0
    })
}

fn find_common(world: &World, cx: i64, cz: i64) -> Option<Site> {
    let seed = world.seed();
    if unit(seed, cx, cz, 0x1A0) >= COMMON_CHANCE {
        return None;
    }
    let span = COMMON - 2.0 * COMMON_REACH;
    for t in 0..8u64 {
        let x = cx as f64 * COMMON + COMMON_REACH + span * unit(seed, cx, cz, 0x1A1 + t);
        let z = cz as f64 * COMMON + COMMON_REACH + span * unit(seed, cx, cz, 0x1A5 + t);
        let s = ops::mix(&[seed, cx as u64, cz as u64, 0x1AA + t]);
        if let Some(site) = common_at(world, x, z, s) {
            return Some(site);
        }
    }
    None
}

fn common_at(world: &World, x: f64, z: f64, s: u64) -> Option<Site> {
    let seed = world.seed();
    let mut r = ops::Rng::new(s);
    let c = world.base_at_map(x, z);
    // (none on a tropical island, which takes no landform: a pond's site had stood on one, dry)
    if c.isle {
        return None;
    }
    let g = f64::from(c.ground);
    let (t, h) = (f64::from(c.temperature), f64::from(c.humidity));
    let mk = |kind, rad: f64, hh: f64, base: f64, level: f64, dir: [f64; 2], reach: f64| Site {
        kind,
        landmark: false,
        x,
        z,
        r: rad,
        h: hh,
        base,
        level,
        dir,
        reach,
        seed: s,
    };
    // the sea: a stack off a cliffed headland, a skerry off a low coast; a fan of sand off a small river's mouth
    if g < 63.0 && g > 57.0 && c.water == DRY && cliffed(seed, x, z) < 0.4 {
        // (the mouth kept in `base` and `level` as x and z, the site where it was found: inside its cell)
        if let Some((mx, mz, dir, half)) = world.mouth_near(x, z, 10.0)
            && half <= 8.0
            && r.f64() < 0.7
        {
            return Some(Site { base: mz, level: mx, ..mk(Kind::Fan, r.uniform(10.0, 16.0), r.uniform(0.6, 1.4), g, 0.0, dir, half) });
        }
    }
    if g < 61.0 && c.water == DRY {
        if f64::from(c.to_water) > 0.0 && g > 63.0 - 14.0 {
            // the shore: the nearest land within 40 blocks, and how high it stands
            let mut best: Option<(f64, [f64; 2], f64)> = None;
            for k in 0..16 {
                let a = k as f64 * std::f64::consts::TAU / 16.0;
                let dir = [a.cos(), a.sin()];
                for d in [8.0, 14.0, 20.0, 28.0, 36.0] {
                    let e = world.base_at_map(x + dir[0] * d, z + dir[1] * d);
                    if e.ground >= 63.0 {
                        if e.water != DRY {
                            break;
                        }
                        if best.is_none_or(|b| d < b.0) {
                            let top = (1..=4)
                                .map(|j| world.base_at_map(x + dir[0] * (d + 6.0 * j as f64), z + dir[1] * (d + 6.0 * j as f64)).ground)
                                .fold(e.ground, f32::max);
                            best = Some((d, dir, f64::from(top)));
                        }
                        break;
                    }
                }
            }
            let (d, dir, top) = best?;
            if d < 10.0 || world_mouth_near(world, x, z) {
                return None;
            }
            let cliff = cliffed(seed, x, z);
            // across an inlet's mouth on a low coast: a spit of sand from one shore most of the way to the other
            if cliff < 0.4 && r.f64() < 0.6 {
                let back = [-dir[0], -dir[1]];
                let far = [16.0, 24.0, 32.0, 44.0, 56.0, 70.0].into_iter().find(|&e| {
                    let c = world.base_at_map(x + back[0] * e, z + back[1] * e);
                    c.ground >= 63.0 && c.water == DRY
                });
                // (after playtest 5: off an open shore too, now and then, a shorter spit hooked round at its end)
                // (its own draws, from the site's place: the site's stream of draws, and every other site, as before)
                let own = |k: u64| (ops::mix(&[seed, x.to_bits(), z.to_bits(), 0x5917, k]) % 10_000) as f64 / 10_000.0;
                // (after playtest 37: 0.4 before, a spit a rarity)
                let free = far.is_none() && own(0) < 0.7;
                let hooked = (0.3 + 0.25 * own(1)) * if own(2) < 0.5 { -1.0 } else { 1.0 };
                let far = far.or(free.then(|| 30.0 + 20.0 * own(3)));
                if let Some(e) = far {
                    let gap = d + e;
                    // (all of it inside the site's cell: from the shore at d to len back across)
                    let len = (gap * r.uniform(0.55, 0.75)).min(d + COMMON_REACH - 5.0);
                    // (no stream's water near its line: it never closes a mouth)
                    let clear = (0..=(len / 8.0) as i32).all(|j| {
                        let t = d - j as f64 * 8.0;
                        let (sx, sz) = (x + dir[0] * t, z + dir[1] * t);
                        (0..8).all(|k| {
                            let a = k as f64 * std::f64::consts::TAU / 8.0;
                            world.base_at_map(sx + 24.0 * a.cos(), sz + 24.0 * a.sin()).water == DRY
                        })
                    });
                    if clear && gap > 30.0 && d < COMMON_REACH - 4.0 {
                        let hook = if free { hooked } else { r.uniform(-0.25, 0.25) };
                        return Some(Site { h: hook, ..mk(Kind::Spit, r.uniform(2.5, 4.0), 0.0, g, 0.0, dir, d) }).map(|s| Site { level: len, ..s });
                    }
                }
            }
            if cliff > 0.35 && top > 68.0 {
                let height = (top - 63.0) * r.uniform(0.55, 1.0);
                return Some(mk(Kind::Stack, r.uniform(3.0, 6.5), height.clamp(6.0, 30.0), g, 0.0, dir, d));
            }
            if cliff < 0.4 {
                return Some(mk(Kind::Skerry, r.uniform(3.5, 7.0), r.uniform(1.0, 3.0), g, 0.0, dir, d));
            }
        }
        return None;
    }
    if c.water != DRY || g < 63.5 {
        return None;
    }
    let to_sea = f64::from(c.to_sea);
    let dry = arid(t, h);
    let slope = f64::from(c.slope);
    let above_snow = g > snow_line(t) - 10.0;
    // salt marsh: low, flat ground by the sea at the head of an inlet (sea on three sides is a headland: here the
    // land wraps the water instead)
    if g < 66.5 && to_sea < 30.0 && slope < 0.05 && dry < 0.4 && t > -0.5 {
        return Some(mk(Kind::Marsh, r.uniform(12.0, 24.0), 0.0, g, 0.0, [1.0, 0.0], 0.0));
    }
    // a spring at a stream's head within reach
    if let Some((hx, hz, level)) = world.spring_near(x, z, COMMON_REACH - 6.0)
        && dry < 0.5
        && (0..12).all(|k| {
            // (well inland: no sea within its reach)
            let a = k as f64 * std::f64::consts::TAU / 12.0;
            world.base_at_map(hx + 10.0 * a.cos(), hz + 10.0 * a.sin()).ground >= 64.0
        })
    {
        return Some(Site { x: hx, z: hz, ..mk(Kind::Spring, r.uniform(2.5, 4.5), 1.5, level, level, [1.0, 0.0], 0.0) });
    }
    let l = look(world, x, z, 16.0);
    let hollow = l.ring_mean - g;
    // a still water: a pond on a flat floor, a tarn in a high hollow (they freeze in the cold), a hot pool in the
    // volcanic country
    let pond_ok = |rad: f64| slope < 0.12 && clear(world, x, z, 1.7 * rad + 4.0) && to_sea > rad + 24.0;
    if (above_snow || f64::from(c.tier) > 100.0) && hollow > 1.0 && dry < 0.5 {
        let rad = r.uniform(6.0, 11.0);
        if pond_ok(rad) {
            return still(world, mk(Kind::Tarn, rad, r.uniform(2.0, 4.0), g, 0.0, [1.0, 0.0], 0.0));
        }
    }
    if above_snow && slope > 0.15 && hollow > 1.0 {
        // an ice tongue down the hollow
        let gx = world.base_at_map(x + 4.0, z).ground - world.base_at_map(x - 4.0, z).ground;
        let gz = world.base_at_map(x, z + 4.0).ground - world.base_at_map(x, z - 4.0).ground;
        let len = f64::from(gx.hypot(gz)).max(1e-6);
        return Some(mk(Kind::IceTongue, r.uniform(4.0, 7.0), 0.0, g, 0.0, [-f64::from(gx) / len, -f64::from(gz) / len], r.uniform(14.0, 24.0)));
    }
    // an ox-bow: a crescent of still water cut off on the flat floor beside a wide river
    if slope < 0.12
        && dry < 0.5
        && g < 140.0
        && let Some((dist_r, half)) = world.river_near(x, z, 48.0)
        && half >= 2.5
        && dist_r > 20.0
    {
        let width = r.uniform(2.5, 4.0);
        let rad = r.uniform(8.0, (dist_r - width - STREAM_CLEAR - 1.0).min(16.0).max(8.5));
        if clear(world, x, z, rad + width) && to_sea > rad + 30.0 {
            let a = r.uniform(0.0, std::f64::consts::TAU);
            let site = Site { dir: [a.cos(), a.sin()], reach: width, ..mk(Kind::Oxbow, rad + width, 1.5, g, 0.0, [1.0, 0.0], 0.0) };
            if let Some(s) = still(world, site) {
                return Some(s);
            }
        }
    }
    if slope < 0.1 && dry < 0.45 && g < 150.0 && hollow > -4.0 && draw(s, 0x9A1D) >= plain_thin(world, x, z, PLAIN_THIN.0) {
        let rad = r.uniform(5.0, 10.0);
        if pond_ok(rad) {
            let hot = volcanic(seed, x, z, t) && r.f64() < 0.25;
            let kind = if hot { Kind::HotPool } else { Kind::Pond };
            return still(world, mk(kind, rad, r.uniform(1.5, 3.0), g, 0.0, [1.0, 0.0], 0.0));
        }
    }
    let ridge = g - l.ring_mean;
    // the dry country: a cluster of hoodoos
    if dry > 0.55 && r.f64() < 0.6 && clear(world, x, z, 12.0) {
        return Some(mk(Kind::Hoodoos, r.uniform(7.0, 12.0), r.uniform(10.0, 18.0), l.ring_min.min(g), 0.0, [1.0, 0.0], 0.0));
    }
    // a ridge: a tor (a basalt crag in the volcanic country), or wind-scoured rock above the snow line
    if ridge > 2.0 && clear(world, x, z, 8.0) {
        if above_snow {
            return Some(mk(Kind::Scoured, r.uniform(10.0, 18.0), 0.0, g, 0.0, [1.0, 0.0], 0.0));
        }
        let kind = if volcanic(seed, x, z, t) { Kind::Basalt } else { Kind::Tor };
        return Some(mk(kind, r.uniform(4.0, 8.0), r.uniform(4.0, 9.0), g, 0.0, [1.0, 0.0], 0.0));
    }
    if !clear(world, x, z, 6.0) {
        return None;
    }
    // open ground, now and then: a low outcrop of the rock, a lone erratic, or a field of boulders (stage 6: fewer
    // of the last two, which were most of the finds)
    let u = r.f64();
    if u < 0.13 && slope < 0.6 {
        let kind = if volcanic(seed, x, z, t) { Kind::Basalt } else { Kind::Outcrop };
        return Some(mk(kind, r.uniform(4.0, 7.0), r.uniform(1.5, 3.5), g, 0.0, [1.0, 0.0], 0.0));
    }
    if u < 0.25 && slope < 0.5 {
        return Some(mk(Kind::Erratic, r.uniform(2.0, 3.5), r.uniform(2.5, 4.5), g, 0.0, [1.0, 0.0], 0.0));
    }
    if u < 0.37 {
        return Some(mk(Kind::Boulders, r.uniform(10.0, 18.0), 0.0, g, 0.0, [1.0, 0.0], 0.0));
    }
    None
}

/// A still water's level: a block under the lowest ground of three rings about it (so the water never stands over
/// its rim), and never over its centre's ground less a block; None where that leaves no water.
fn still(world: &World, mut site: Site) -> Option<Site> {
    let mut rim = f64::INFINITY;
    // (every 1.5 blocks or so round, so a hummock can't dip between the samples)
    for ring in [0.0, 1.5, 3.0, 4.5] {
        for k in 0..40 {
            let a = k as f64 * std::f64::consts::TAU / 40.0;
            let r = site.r * wob(&site, a, still_wobble(site.kind)) + ring;
            let e = world.base_at_map(site.x + r * a.cos(), site.z + r * a.sin());
            // (no stream nor sea at its rim)
            if e.water != DRY || e.ground < 64.0 {
                return None;
            }
            rim = rim.min(f64::from(e.ground));
        }
    }
    let level = (rim - 1.0).floor().min((site.base - 1.0).floor());
    if level <= 64.0 {
        return None;
    }
    site.level = level;
    Some(site)
}

fn world_mouth_near(world: &World, x: f64, z: f64) -> bool {
    (0..8).any(|k| {
        let a = k as f64 * std::f64::consts::TAU / 8.0;
        let e = world.base_at_map(x + MOUTH_CLEAR * a.cos(), z + MOUTH_CLEAR * a.sin());
        e.water != DRY
    }) || world.base_at_map(x, z).water != DRY
}

fn find_landmark(world: &World, cx: i64, cz: i64) -> Option<Site> {
    let seed = world.seed();
    if unit(seed, cx, cz, 0x2A0) >= LANDMARK_CHANCE {
        return None;
    }
    let span = LANDMARK - 2.0 * LANDMARK_REACH;
    for t in 0..LANDMARK_TRIES {
        let x = cx as f64 * LANDMARK + LANDMARK_REACH + span * unit(seed, cx, cz, 0x2A1 + t);
        let z = cz as f64 * LANDMARK + LANDMARK_REACH + span * unit(seed, cx, cz, 0x2B1 + t);
        let s = ops::mix(&[seed, cx as u64, cz as u64, 0x2C1 + t]);
        if let Some(site) = landmark_at(world, x, z, s, t >= LANDMARK_ANY) {
            return Some(Site { landmark: true, ..site });
        }
    }
    None
}

fn landmark_at(world: &World, x: f64, z: f64, s: u64, late: bool) -> Option<Site> {
    let seed = world.seed();
    let mut r = ops::Rng::new(s);
    let c = world.base_at_map(x, z);
    if c.isle {
        return None;
    }
    let g = f64::from(c.ground);
    let (t, h) = (f64::from(c.temperature), f64::from(c.humidity));
    // off a cliffed headland: a great stack and its fellows
    if g < 61.0 {
        let site = common_at(world, x, z, s)?;
        return (site.kind == Kind::Stack).then(|| Site { r: site.r * 1.5, h: (site.h * 1.3).min(42.0), ..site });
    }
    if c.water != DRY || g < 66.0 {
        return None;
    }
    let mk = |kind, rad: f64, hh: f64, base: f64| Site {
        kind,
        landmark: true,
        x,
        z,
        r: rad,
        h: hh,
        base,
        level: 0.0,
        dir: [1.0, 0.0],
        reach: 0.0,
        seed: s,
    };
    let dry = arid(t, h);
    let slope = f64::from(c.slope);
    // a butte or mesa in the dry country, standing over flat ground (a mesa broad, its sides stepped, the streams
    // through it in ravines)
    if dry > 0.5 && slope < 0.25 {
        if r.f64() < 0.5 && clear(world, x, z, 16.0) && f64::from(c.to_sea) > 90.0 {
            let rad = r.uniform(42.0, 72.0);
            let l = look(world, x, z, rad);
            return Some(mk(Kind::Mesa, rad, r.uniform(18.0, 34.0), l.ring_min.min(g)));
        }
        let rad = r.uniform(16.0, 34.0);
        if clear(world, x, z, rad + 6.0) {
            let l = look(world, x, z, rad + 4.0);
            return Some(mk(Kind::Butte, rad, r.uniform(16.0, 32.0), l.ring_min.min(g)));
        }
        return None;
    }
    // a lake on a bench: flat ground walled on one side by the strata
    if slope < 0.08 && dry < 0.5 && g < 200.0 && draw(s, 0x9A1E) >= plain_thin(world, x, z, PLAIN_THIN.1) {
        let rad = r.uniform(16.0, 28.0);
        let l = look(world, x, z, rad + 10.0);
        if l.ring_max - g > 8.0 && clear(world, x, z, 1.7 * rad + 4.0) && f64::from(c.to_sea) > rad + 40.0 {
            let lake = still(world, mk(Kind::Lake, rad, r.uniform(3.0, 6.0), g));
            if lake.is_some() {
                return lake;
            }
        }
    }
    // a great tor or basalt crag on a high ridge
    let l = look(world, x, z, 24.0);
    if g - l.ring_mean > 5.0 && f64::from(c.tier) > 70.0 && clear(world, x, z, 12.0) {
        let kind = if volcanic(seed, x, z, t) { Kind::Basalt } else { Kind::Tor };
        return Some(mk(kind, r.uniform(8.0, 14.0), r.uniform(9.0, 16.0), g));
    }
    // (stage 6) in the snows: a great ice tongue down a high hollow
    if g > snow_line(t) - 10.0 && slope > 0.12 && l.ring_mean - g > 1.0 {
        let gx = world.base_at_map(x + 4.0, z).ground - world.base_at_map(x - 4.0, z).ground;
        let gz = world.base_at_map(x, z + 4.0).ground - world.base_at_map(x, z - 4.0).ground;
        let len = f64::from(gx.hypot(gz)).max(1e-6);
        let dir = [-f64::from(gx) / len, -f64::from(gz) / len];
        return Some(Site { dir, reach: r.uniform(45.0, 80.0), ..mk(Kind::IceTongue, r.uniform(8.0, 13.0), 0.0, g) });
    }
    if !late {
        return None;
    }
    // and where nothing else stands in a landmark's cell: a great tor on a knoll
    if g - l.ring_mean > 2.5 && clear(world, x, z, 12.0) {
        let kind = if volcanic(seed, x, z, t) { Kind::Basalt } else { Kind::Tor };
        return Some(mk(kind, r.uniform(7.0, 11.0), r.uniform(8.0, 13.0), g));
    }
    None
}

impl World {
    /// The nearest stream water within `reach` of map point x z: (its distance from the water's edge, its half
    /// width).
    pub fn river_near(&self, x: f64, z: f64, reach: f64) -> Option<(f64, f64)> {
        let (tx, tz, lx, lz) = Self::locate(x, z);
        let cell = self.tile(tx, tz);
        let tile = cell.get()?;
        let mut best: Option<(f64, f64)> = None;
        for (_, pieces) in tile.near(super::tile::Tile::cell_at(lx, lz), lx, lz) {
            for p in pieces {
                let (_, d, _) = super::tile::cone(p, lx, lz);
                let edge = d - f64::from(p.half);
                if edge <= reach && best.is_none_or(|b| edge < b.0) {
                    best = Some((edge, f64::from(p.half)));
                }
            }
        }
        best
    }

    /// A stream's mouth (the end of a channel into the sea) within `reach` of map point x z: (x, z, its direction
    /// out to sea, its half width).
    pub fn mouth_near(&self, x: f64, z: f64, reach: f64) -> Option<(f64, f64, [f64; 2], f64)> {
        let (tx, tz, lx, lz) = Self::locate(x, z);
        let cell = self.tile(tx, tz);
        let tile = cell.get()?;
        let (ox, oz) = (x - lx, z - lz);
        let mut best: Option<(f64, f64, f64, [f64; 2], f64)> = None;
        for (k, pieces) in tile.near(super::tile::Tile::cell_at(lx, lz), lx, lz) {
            let Some(last) = pieces.last() else { continue };
            if tile.links[k as usize].down != u32::MAX || last.level > 63.5 {
                continue;
            }
            let (bx, bz) = (f64::from(last.b[0]), f64::from(last.b[1]));
            let (dx, dz) = (bx - f64::from(last.a[0]), bz - f64::from(last.a[1]));
            let len = dx.hypot(dz).max(1e-6);
            let d = (bx - lx).hypot(bz - lz);
            if d <= reach && best.is_none_or(|b| d < b.0) {
                best = Some((d, bx + ox, bz + oz, [dx / len, dz / len], f64::from(last.half)));
            }
        }
        best.map(|(_, x, z, dir, h)| (x, z, dir, h))
    }

    /// The head of a stream (its first piece's start) within `reach` of map point x z: (x, z, its level).
    pub fn spring_near(&self, x: f64, z: f64, reach: f64) -> Option<(f64, f64, f64)> {
        let (tx, tz, lx, lz) = Self::locate(x, z);
        let cell = self.tile(tx, tz);
        let tile = cell.get()?;
        let (ox, oz) = (x - lx, z - lz);
        let near: Vec<(u32, &[super::tile::Piece])> = tile.near(super::tile::Tile::cell_at(lx, lz), lx, lz).collect();
        let mut best: Option<(f64, f64, f64, f64)> = None;
        for (k, pieces) in &near {
            let link = &tile.links[*k as usize];
            if link.order != 1 || pieces.is_empty() {
                continue;
            }
            // a head: no link nearby runs into it
            if near.iter().any(|(j, _)| tile.links[*j as usize].down == *k) {
                continue;
            }
            let first = &tile.pieces[link.first as usize];
            let (hx, hz) = (f64::from(first.a[0]), f64::from(first.a[1]));
            let d = (hx - lx).hypot(hz - lz);
            if d <= reach && first.level > 66.0 && best.is_none_or(|b| d < b.0) {
                best = Some((d, hx + ox, hz + oz, f64::from(first.level)));
            }
        }
        best.map(|(_, x, z, l)| (x, z, l))
    }
}

/// The sites whose cells hold the map point (the common one and the landmark).
fn sites_at(world: &World, px: f64, pz: f64) -> [Option<Site>; 2] {
    let c = site(world, false, (px / COMMON).floor() as i64, (pz / COMMON).floor() as i64);
    let l = site(world, true, (px / LANDMARK).floor() as i64, (pz / LANDMARK).floor() as i64);
    [c, l]
}

/// A superellipse-ish distance from a site's centre, in units of its radius, wobbled by a noise so no two are
/// round.
fn dist(site: &Site, px: f64, pz: f64, wobble: f64) -> f64 {
    let (dx, dz) = (px - site.x, pz - site.z);
    let d = dx.hypot(dz);
    d / (site.r * wob(site, dz.atan2(dx), wobble))
}

/// A site's outline at an angle, in units of its radius.
fn wob(site: &Site, a: f64, wobble: f64) -> f64 {
    1.0 + wobble * ops::perlin(site.seed, a.cos() * 1.3 + 3.1, a.sin() * 1.3 + 7.7)
        + 0.4 * wobble * ops::perlin(site.seed ^ 1, a.cos() * 3.1 + 5.3, a.sin() * 3.1 + 1.9)
}

/// How irregular a still water's outline is.
fn still_wobble(kind: Kind) -> f64 {
    if kind == Kind::Spring { 0.25 } else { 0.5 }
}

/// Whether a family's landforms are on: `RANGES_LANDFORMS=off` turns them all off, and a list of families
/// (`RANGES_LANDFORMS=-coast,-rock`) turns those off, to measure what each costs.
pub fn on(family: &str) -> bool {
    static OFF: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let off = OFF.get_or_init(|| std::env::var("RANGES_LANDFORMS").unwrap_or_default());
    off.trim() != "off" && !off.split(',').any(|f| f.trim().strip_prefix('-') == Some(family))
}

/// The landforms built into a column.
pub fn shape(world: &World, here: &Here) -> Shaped {
    ops::prof::time(12, || shape_inner(world, here))
}

fn shape_inner(world: &World, here: &Here) -> Shaped {
    let mut out = Shaped { ground: here.ground, water: None, rim: f64::NEG_INFINITY };
    if !on("all") {
        return out;
    }
    // dunes in the dry country: long ridges across the wind, their line wandering
    let dry = arid(here.temperature, here.humidity);
    if dry > 0.6 && here.room > 1.5 && on("rock") {
        let seed = world.seed();
        // (stage 6's audit: straight stripes at one spacing across whole squares; now the wind's direction, the
        // spacing and the crests wander more, and the dunes come in fields with bare ground between)
        let a = 0.6 + 1.2 * ops::fbm(seed ^ 0xD0E1, here.px, here.pz, 900.0, 1);
        let spacing = 18.0 + 9.0 * ops::fbm(seed ^ 0xD0E4, here.px, here.pz, 450.0, 1);
        let d = (here.px * a.cos() + here.pz * a.sin()) / spacing
            + 2.4 * ops::fbm(seed ^ 0xD0E2, here.px, here.pz, 70.0, 2)
            + 0.8 * ops::fbm(seed ^ 0xD0E5, here.px, here.pz, 25.0, 1);
        let ridge = (1.0 - (std::f64::consts::PI * d).sin().abs()).powi(2);
        let field = smooth(-0.15, 0.25, ops::fbm(seed ^ 0xD0E6, here.px, here.pz, 300.0, 2));
        let amp = 3.0 * smooth(0.6, 0.8, dry) * field * (0.6 + 0.4 * ops::fbm(seed ^ 0xD0E3, here.px, here.pz, 200.0, 1));
        out.ground += (amp * ridge).min(0.4 * here.room);
    }
    let sites: Vec<Site> = sites_at(world, here.px, here.pz).into_iter().flatten().filter(|s| on(s.kind.family())).collect();
    for site in &sites {
        build(site, here, &mut out);
    }
    // (stage 6: where two still waters' sites overlap, each one's rim still holds its level, whatever bowl was cut
    // after it, and the higher water is the one that stands)
    for site in sites.iter().filter(|s| matches!(s.kind, Kind::Pond | Kind::Tarn | Kind::Lake | Kind::HotPool | Kind::Spring)) {
        let d = dist(site, here.px, here.pz, still_wobble(site.kind));
        if d < 1.0 {
            // (as high: another's rim may have been raised over it in `build`, and is cut back to this bowl)
            if out.water.is_none_or(|(level, _)| level <= site.level) {
                let mut alone = Shaped { ground: out.ground, water: None, rim: f64::NEG_INFINITY };
                build(site, here, &mut alone);
                out.ground = alone.ground;
                out.water = alone.water.or(out.water);
            }
        } else if d < 1.0 + 4.0 / site.r && out.water.is_none_or(|(level, _)| level < site.level) {
            // (a rim lying in another still water as high is that water: the two are one pool)
            out.ground = out.ground.max(site.level + 0.5);
            out.rim = out.rim.max(site.level + 0.5);
        }
    }
    out
}

fn build(site: &Site, here: &Here, out: &mut Shaped) {
    let (px, pz) = (here.px, here.pz);
    let seed = site.seed;
    match site.kind {
        Kind::Stack => {
            // one stack and a smaller one or two beside it, sheer, their tops ragged
            let mut top = f64::NEG_INFINITY;
            let mut r = ops::Rng::new(seed);
            let n = 1 + r.int(0, 3) as usize;
            for i in 0..n {
                let (ox, oz) = if i == 0 { (0.0, 0.0) } else { (r.uniform(-10.0, 10.0), r.uniform(-10.0, 10.0)) };
                let rad = if i == 0 { site.r } else { site.r * r.uniform(0.35, 0.7) };
                let hh = if i == 0 { site.h } else { site.h * r.uniform(0.3, 0.8) };
                let sub = Site { x: site.x + ox, z: site.z + oz, r: rad, ..*site };
                let d = dist(&sub, px, pz, 0.3);
                if d < 1.0 {
                    let crown = 63.0 + hh * (1.0 - 0.25 * d * d) + 1.5 * ops::perlin(seed ^ i as u64, px / 4.0, pz / 4.0);
                    top = top.max(crown);
                }
            }
            if top > out.ground {
                out.ground = top;
            }
        }
        Kind::Skerry => {
            let d = dist(site, px, pz, 0.45);
            if d < 1.0 {
                let crown = 62.5 + site.h * (1.0 - d * d) + ops::perlin(seed, px / 3.0, pz / 3.0);
                out.ground = out.ground.max(crown);
            }
            // a tombolo: a low bar of sand from the skerry to the shore, where it is near
            if site.reach < 20.0 {
                let (dx, dz) = (px - site.x, pz - site.z);
                let along = dx * site.dir[0] + dz * site.dir[1];
                let across = (-dx * site.dir[1] + dz * site.dir[0]).abs();
                let w = 2.5 + 1.0 * ops::perlin(seed ^ 3, along / 9.0, 0.5);
                if (0.0..=site.reach + 4.0).contains(&along) && across < w {
                    out.ground = out.ground.max(63.0 + 0.6 * (1.0 - across / w));
                }
            }
        }
        Kind::Marsh => {}
        Kind::Oxbow => {
            // a crescent: a ring of the site's radius less its width, open on the side its direction points to
            let (dx, dz) = (px - site.x, pz - site.z);
            let d = dx.hypot(dz);
            let mid = site.r - site.reach;
            let wobble = 1.0 + 0.15 * ops::perlin(seed, dz.atan2(dx) * 1.5, 0.7);
            let off = (d - mid * wobble).abs() / site.reach;
            let facing = if d > 0.0 { (dx * site.dir[0] + dz * site.dir[1]) / d } else { 1.0 };
            // (tapering to its two horns)
            let horn = 1.0 - smooth(-0.1, 0.35, facing);
            if off < horn {
                let bottom = (site.level - 0.6 - site.h * (1.0 - (off / horn.max(1e-6)).powi(2))).max(63.5);
                out.ground = out.ground.min(bottom);
                let bed = if ops::fbm(seed, px, pz, 9.0, 1) > 0.0 { super::MUD } else { super::CLAY };
                out.water = Some((site.level, bed));
            } else if off < horn + 1.5 && horn > 0.0 {
                out.ground = out.ground.max(site.level + 0.5);
            }
        }
        Kind::Fan => {
            // lobes of sand and gravel spreading out to sea from the mouth (dir: seaward), just over the water and
            // just under it, the channels between them the sea's
            let (dx, dz) = (px - site.level, pz - site.base);
            let along = dx * site.dir[0] + dz * site.dir[1];
            let d = dx.hypot(dz);
            let across = (-dx * site.dir[1] + dz * site.dir[0]).abs();
            // (the river's own way out kept open: its channel's line on out)
            if along > 0.0 && d < site.r && across > site.reach + 2.0 {
                let lobe = ops::fbm(seed, px, pz, 7.0, 2) + 0.5 * (1.0 - d / site.r);
                let top = 62.3 + site.h * lobe;
                out.ground = out.ground.max(top.min(63.4));
            }
        }
        Kind::Spit => {
            // from the shore (reach along dir) back across the inlet for its length (level), curving to a hook
            // (h); a low ridge of sand a block or so over the sea, narrowing to its tip
            let (sx, sz) = (site.x + site.dir[0] * site.reach, site.z + site.dir[1] * site.reach);
            let (dx, dz) = (px - sx, pz - sz);
            let along = -(dx * site.dir[0] + dz * site.dir[1]);
            if (-4.0..=site.level).contains(&along) {
                let t = (along / site.level).max(0.0);
                let bend = site.h * site.level * t * t;
                let across = (-dx * site.dir[1] + dz * site.dir[0]) - bend;
                let w = site.r * (1.0 - 0.5 * t) * (1.0 + 0.3 * ops::perlin(seed ^ 5, along / 11.0, 0.3));
                if across.abs() < w {
                    let k = 1.0 - (across / w).powi(2);
                    out.ground = out.ground.max(62.6 + 1.0 * k * (1.0 - 0.6 * t));
                }
            }
        }
        Kind::Pond | Kind::Tarn | Kind::Lake | Kind::HotPool | Kind::Spring => {
            let d = dist(site, px, pz, still_wobble(site.kind));
            if d < 1.0 {
                // a bowl to its depth, shelving at the edge
                // (its floor kept over the sea's level: a pond is never mistaken for the sea floor)
                let bottom = (site.level - 0.6 - site.h * (1.0 - d * d).max(0.0)).max(63.5);
                if bottom < out.ground {
                    out.ground = bottom;
                }
                let bed = match site.kind {
                    Kind::HotPool => MAGMA,
                    Kind::Tarn | Kind::Lake => super::GRAVEL,
                    Kind::Spring => super::GRAVEL,
                    _ => {
                        if ops::fbm(seed, px, pz, 9.0, 1) > 0.0 { super::MUD } else { super::CLAY }
                    }
                };
                out.water = Some((site.level, bed));
            } else if d < 1.0 + 4.0 / site.r {
                // the rim never under the water's level
                out.ground = out.ground.max(site.level + 0.5);
            }
        }
        Kind::Tor | Kind::Basalt | Kind::Outcrop => {
            // a few blocky stacks of rock: each a rounded square, its top stepped
            let mut r = ops::Rng::new(seed);
            let n = 2 + r.int(0, 3) as usize;
            let cell = if site.kind == Kind::Basalt { 4.0 } else { 3.0 };
            for i in 0..n {
                let (ox, oz) = if i == 0 { (0.0, 0.0) } else { (r.uniform(-0.6, 0.6) * site.r, r.uniform(-0.6, 0.6) * site.r) };
                let rad = site.r * if i == 0 { 0.6 } else { r.uniform(0.25, 0.5) };
                let hh = site.h * if i == 0 { 1.0 } else { r.uniform(0.4, 0.85) };
                let (dx, dz) = ((px - site.x - ox).abs(), (pz - site.z - oz).abs());
                let sq = (dx.powi(4) + dz.powi(4)).powf(0.25) / rad;
                if sq < 1.0 {
                    // basalt: columns a cell across, each its own height
                    let jag = if site.kind == Kind::Basalt {
                        let (u, v) = ((px / cell).floor(), (pz / cell).floor());
                        3.0 * unit(seed, u as i64, v as i64, 0xBA5)
                    } else {
                        (2.0 * ops::perlin(seed ^ i as u64, px / 3.5, pz / 3.5)).round()
                    };
                    let top = site.base + (hh * (1.0 - 0.3 * sq * sq) + jag).floor();
                    out.ground = out.ground.max(top);
                }
            }
        }
        Kind::Erratic => {
            let d = dist(site, px, pz, 0.35);
            if d < 1.0 {
                let top = site.base + site.h * (1.0 - d * d).sqrt();
                out.ground = out.ground.max(top);
            }
        }
        Kind::Boulders | Kind::IceTongue | Kind::Scoured => {}
        Kind::Hoodoos => {
            // a cluster of thin pillars of the banded soft rock, each on a low flared foot
            let mut r = ops::Rng::new(seed);
            let n = 3 + r.int(0, 5) as usize;
            for i in 0..n {
                let a = r.uniform(0.0, std::f64::consts::TAU);
                let off = if i == 0 { 0.0 } else { r.uniform(0.3, 1.0) * site.r };
                let (cx, cz) = (site.x + off * a.cos(), site.z + off * a.sin());
                // (no thinner than the terrain's 4-block lattice holds cleanly)
                let rad = r.uniform(2.0, 3.2);
                let hh = site.h * r.uniform(0.5, 1.0);
                let d = (px - cx).hypot(pz - cz);
                if d < rad {
                    out.ground = out.ground.max(site.base + hh);
                } else if d < rad + 2.0 {
                    out.ground = out.ground.max(site.base + 0.3 * hh * (1.0 - (d - rad) / 2.0));
                }
            }
        }
        Kind::Mesa => {
            // two or three tiers of sheer banded rock, each set back from the one below, to a broad top; a talus
            // skirt; a stream through it in a ravine (the rise fading to nothing a few blocks from its water)
            let tiers = 2 + (seed % 2) as usize;
            let d = dist(site, px, pz, 0.3);
            let ravine = smooth(1.5, 7.0, here.to_stream);
            let mut rise = 0.0;
            for i in 0..tiers {
                let outline = 1.0 - 0.16 * i as f64 * (1.0 + 0.3 * ops::perlin(seed ^ i as u64, px / 40.0, pz / 40.0));
                if d < outline {
                    rise = site.h * (i + 1) as f64 / tiers as f64;
                }
            }
            if rise > 0.0 {
                let top = site.base + (rise + 0.8 * ops::perlin(seed, px / 12.0, pz / 12.0)) * ravine;
                out.ground = out.ground.max(top.floor());
            } else if d < 1.0 + 10.0 / site.r {
                let k = (1.0 + 10.0 / site.r - d) / (10.0 / site.r);
                out.ground = out.ground.max(site.base + site.h / tiers as f64 * 0.4 * k * k * ravine);
            }
        }
        Kind::Butte => {
            // sheer walls of banded rock to a flat top, the top a little uneven; a skirt of talus at the foot
            let d = dist(site, px, pz, 0.35);
            if d < 1.0 {
                let top = site.base + site.h + 0.8 * ops::perlin(seed, px / 10.0, pz / 10.0);
                out.ground = out.ground.max(top.floor());
            } else if d < 1.0 + 8.0 / site.r {
                let k = (1.0 + 8.0 / site.r - d) / (8.0 / site.r);
                out.ground = out.ground.max(site.base + site.h * 0.35 * k * k);
            }
        }
    }
}

/// The bed code of a hot pool (magma, under the water; surface rule code 19).
pub const MAGMA: u8 = 19;

/// An island in a small river at a point of its water: the island's top over the water's level (a block or so),
/// where a slow noise lifts the middle of a wide reach clear of it; None for open water.
pub fn island(seed: u64, px: f64, pz: f64, d: f64, p: &super::tile::Piece) -> Option<f64> {
    if !on("all") || !on("water") {
        return None;
    }
    if p.half < 3.5 || p.notch != 0.0 || p.step > 0.0 || p.level <= 64.5 {
        return None;
    }
    let half = f64::from(p.half);
    let n = ops::fbm(seed ^ 0x15A1, px, pz, 34.0, 2);
    let w = half * (n - 0.12) * 1.8;
    if d < w.min(half - 2.0) {
        Some(if n > 0.3 { 1.0 } else { 0.3 })
    } else {
        None
    }
}

/// Crag detail on steep ground (the foundation's slopes run flatter than Eulyxian's, median 0.5 and a fifth of the
/// land steeper than 1): ridged steps across steep faces, more on steeper ground; and over all the land a fine
/// roughness a block or so high, so open ground is not left as smooth terraces. Never more than part of the way down
/// to the water below (`room`), either way. The fine roughness times `calm` (1, less on a plain: mod.rs PLAINS).
pub fn crag(seed: u64, px: f64, pz: f64, slope: f64, room: f64, calm: f64) -> f64 {
    if !on("all") || !on("rock") {
        return 0.0;
    }
    let k = smooth(0.12, 0.5, slope);
    let mut v = 0.0;
    if k > 0.0 {
        let ridged = 1.0 - 2.0 * ops::fbm(seed ^ 0xC2A6, px, pz, 16.0, 2).abs();
        let step = (ridged * 3.0).floor() / 3.0;
        v += 7.0 * k * if step < 0.0 { CRAG_CUT * step } else { step };
    }
    v += ROUGH.0 * calm * ops::fbm(seed ^ 0xC2A7, px, pz, ROUGH.1, 2) * smooth(0.0, 4.0, room);
    v.clamp(-0.4 * room, 0.4 * room)
}

/// The crags' steps down cut this share as deep as their steps up (after playtest 6): where the map's cells read
/// steep but the ground stands level, as on a bench of the strata in a glacial trough, steps down had cut closed
/// hollows into it.
const CRAG_CUT: f64 = 0.35;

/// The fine roughness over all the land: how far it moves the ground (blocks) and its period.
const ROUGH: (f64, f64) = (1.25, 12.0);

/// Cover a site lays (surface.rs `land_cover`, a cover code), at a map point; None for none.
pub fn cover(world: &World, px: f64, pz: f64, ground: f64) -> Option<f64> {
    if !on("all") {
        return None;
    }
    for site in sites_at(world, px, pz).into_iter().flatten().filter(|s| on(s.kind.family())) {
        let d = dist(&site, px, pz, 0.4);
        match site.kind {
            Kind::Fan if (px - site.level).hypot(pz - site.base) < site.r && (62.4..64.0).contains(&ground) => {
                return Some(if ops::fbm(site.seed ^ 2, px, pz, 5.0, 1) > 0.3 { 3.0 } else { 4.0 });
            }
            Kind::Oxbow if d < 1.3 && ground > site.level => {
                let n = ops::fbm(site.seed, px, pz, 6.0, 2);
                if n > 0.3 {
                    return Some(6.0);
                }
                if n < -0.4 {
                    return Some(1.0);
                }
            }
            Kind::Spit => {
                let (sx, sz) = (site.x + site.dir[0] * site.reach, site.z + site.dir[1] * site.reach);
                let along = -((px - sx) * site.dir[0] + (pz - sz) * site.dir[1]);
                if (-4.0..=site.level + 2.0).contains(&along) && ground >= 62.5 && ground < 65.0 {
                    // (a cold coast's spit is shingle: gravel)
                    return Some(if world.base_at_map(site.x, site.z).temperature < -0.15 { 3.0 } else { 4.0 });
                }
            }
            Kind::Marsh if d < 1.0 => {
                let n = ops::fbm(site.seed, px, pz, 7.0, 2);
                return Some(if n > 0.15 { 6.0 } else if n < -0.35 { 5.0 } else { 1.0 });
            }
            // (a mesa's broad top keeps its country's ground: only its tiers' faces and skirt are rock)
            Kind::Mesa if d < 0.62 => {}
            Kind::Tor | Kind::Outcrop | Kind::Basalt | Kind::Erratic | Kind::Butte | Kind::Mesa | Kind::Hoodoos | Kind::Stack
                if d < 1.6 && ground > site.base + 1.5 =>
            {
                return Some(if site.kind == Kind::Basalt { 23.0 } else { 22.0 });
            }
            Kind::Spring if d < 2.2 => {
                let n = ops::fbm(site.seed, px, pz, 4.0, 2);
                return Some(if n > 0.2 { 3.0 } else if n < -0.2 { 6.0 } else { 1.0 });
            }
            Kind::IceTongue => {
                let (dx, dz) = (px - site.x, pz - site.z);
                let along = dx * site.dir[0] + dz * site.dir[1];
                let across = (-dx * site.dir[1] + dz * site.dir[0]).abs();
                let w = site.r * (1.0 - 0.6 * (along / site.reach).clamp(0.0, 1.0));
                if (-site.r..=site.reach).contains(&along) && across < w {
                    // blue ice down the middle, packed ice at the edges, crevasses of snow
                    let crack = ops::perlin(site.seed, along / 2.5, across / 6.0);
                    return Some(if crack > 0.45 { -1.0 } else if across < w * 0.45 { 21.0 } else { 14.0 });
                }
            }
            Kind::Scoured if d < 1.0 => {
                let n = ops::fbm(site.seed, px, pz, 5.0, 2);
                return Some(if n > 0.1 { 18.0 } else if n > -0.3 { 3.0 } else { -1.0 });
            }
            _ => {}
        }
    }
    None
}

/// Whether a boulder field's (or an erratic's apron of smaller stones) scatter belongs at a map point.
pub fn scatter(world: &World, px: f64, pz: f64) -> f32 {
    if !on("all") || !on("rock") {
        return 0.0;
    }
    for site in sites_at(world, px, pz).into_iter().flatten() {
        let d = dist(&site, px, pz, 0.5);
        match site.kind {
            Kind::Boulders if d < 1.0 => return 0.9,
            Kind::Erratic if d < 3.0 => return 0.25,
            Kind::Tor | Kind::Basalt | Kind::Outcrop if d < 1.6 => return 0.5,
            _ => {}
        }
    }
    0.0
}

/// All the sites with cells meeting a map square (for the measures and the preview).
pub fn sites(world: &World, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<Site> {
    let mut out = Vec::new();
    for (landmark, size) in [(false, COMMON), (true, LANDMARK)] {
        for cz in (z0 / size).floor() as i64..=(z1 / size).floor() as i64 {
            for cx in (x0 / size).floor() as i64..=(x1 / size).floor() as i64 {
                out.extend(site(world, landmark, cx, cz));
            }
        }
    }
    out
}
