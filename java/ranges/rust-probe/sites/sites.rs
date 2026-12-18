//! Sites for vanilla's surface structures in a Continents world: whether a place suits a village, an outpost, a
//! temple, an igloo..., asked of the map alone (the ground's height and slope, the streams, lakes and sea), and, when a
//! structure set's own spot in its placement cell doesn't suit, a nearby one in the same cell that does.
//!
//! Nothing here changes the terrain or the structures: the engine still builds vanilla's structure, whole, from its
//! own data; Ranges only answers *where* (terrain.rs `structure_site`, through the HEAD on the engine's
//! `StructureRegistry::structure_chunk`). A vanilla world never asks.
//!
//! The question other mods can ask is [`judge`] (and [`is_good_site`]): "is the ground round block x z a good site for
//! a structure of this kind?", with the measures it read ([`Site`]). [`choose`] is the placement's own use of it.
//! docs/ranges-structure-sites.md has the measures behind the numbers.

use super::{Column, World};
use std::sync::Arc;

/// The kinds of structure Ranges finds sites for (by their vanilla structure set).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Village,
    Outpost,
    DesertPyramid,
    JungleTemple,
    Igloo,
    SwampHut,
    Camp,
}

impl Kind {
    pub const ALL: [Kind; 7] =
        [Kind::Village, Kind::Outpost, Kind::DesertPyramid, Kind::JungleTemple, Kind::Igloo, Kind::SwampHut, Kind::Camp];

    /// The kind whose sites Ranges chooses for a vanilla structure set, by the set's name; None for the others
    /// (strongholds, mineshafts, trial chambers, ancient cities, the ocean's, ruined portals, trail ruins: left as
    /// vanilla places them).
    pub fn of_set(set: &str) -> Option<Kind> {
        Some(match set {
            "minecraft:villages" => Kind::Village,
            "minecraft:pillager_outposts" => Kind::Outpost,
            "minecraft:desert_pyramids" => Kind::DesertPyramid,
            "minecraft:jungle_temples" => Kind::JungleTemple,
            "minecraft:igloos" => Kind::Igloo,
            "minecraft:swamp_huts" => Kind::SwampHut,
            "minecraft:abandoned_camp" => Kind::Camp,
            _ => return None,
        })
    }

    /// The kind of a vanilla structure, by its name (`minecraft:village_taiga`...).
    pub fn of_structure(name: &str) -> Option<Kind> {
        let n = name.strip_prefix("minecraft:").unwrap_or(name);
        Some(match n {
            _ if n.starts_with("village_") => Kind::Village,
            "pillager_outpost" => Kind::Outpost,
            "desert_pyramid" => Kind::DesertPyramid,
            "jungle_pyramid" => Kind::JungleTemple,
            "igloo" => Kind::Igloo,
            "swamp_hut" => Kind::SwampHut,
            _ if n.starts_with("abandoned_camp") => Kind::Camp,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Village => "village",
            Kind::Outpost => "outpost",
            Kind::DesertPyramid => "desert_pyramid",
            Kind::JungleTemple => "jungle_temple",
            Kind::Igloo => "igloo",
            Kind::SwampHut => "swamp_hut",
            Kind::Camp => "camp",
        }
    }

    /// What a site of this kind needs (see [`Rule`]).
    pub fn rule(self) -> Rule {
        match self {
            // a village's houses stand within some 40 blocks of its centre: the ground there must be gentle, dry and
            // away from a drop. Its paths and outer houses reach about 83 (the median; 90% within 94): no stream or
            // still water out to 72, however the ground lies (ranges-preview sites-villages: of the engine's villages,
            // streams under pieces 115 -> 57, the count about 8% under vanilla's; a flatter wide disc costs 20-37%)
            Kind::Village => Rule { radius: 40, spread: 12.0, slope: 0.32, steepest: 0.75, dry: 6.0, edge: 14.0, wet: false, shift: 7, reach: 72, reach_spread: f32::MAX },
            Kind::Outpost => Rule { radius: 20, spread: 9.0, slope: 0.35, steepest: 0.8, dry: 4.0, edge: 14.0, wet: false, shift: 5, reach: 0, reach_spread: 0.0 },
            Kind::DesertPyramid => Rule { radius: 14, spread: 6.0, slope: 0.30, steepest: 0.7, dry: 4.0, edge: 14.0, wet: false, shift: 5, reach: 0, reach_spread: 0.0 },
            Kind::JungleTemple => Rule { radius: 12, spread: 8.0, slope: 0.40, steepest: 0.9, dry: 4.0, edge: 16.0, wet: false, shift: 5, reach: 0, reach_spread: 0.0 },
            Kind::Igloo => Rule { radius: 8, spread: 4.0, slope: 0.35, steepest: 0.8, dry: 3.0, edge: 12.0, wet: false, shift: 5, reach: 0, reach_spread: 0.0 },
            // a swamp hut stands on its stilts in the swamp's water: only no stream's current under it
            Kind::SwampHut => Rule { radius: 8, spread: 5.0, slope: 0.35, steepest: 0.8, dry: 0.0, edge: 12.0, wet: true, shift: 5, reach: 0, reach_spread: 0.0 },
            Kind::Camp => Rule { radius: 12, spread: 6.0, slope: 0.35, steepest: 0.8, dry: 4.0, edge: 12.0, wet: false, shift: 5, reach: 0, reach_spread: 0.0 },
        }
    }
}

/// What a site of one kind needs, over the disc of `radius` blocks about its centre.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// The footprint's radius, blocks.
    pub radius: i32,
    /// The ground's height spread over it (highest less lowest), blocks, at most.
    pub spread: f32,
    /// Its slope (rise over run): nine in ten of its points at most this, and none over `steepest`.
    pub slope: f32,
    pub steepest: f32,
    /// How far all its points must be from water (a stream's edge, a lake, the sea), blocks.
    pub dry: f32,
    /// How far the ground may fall away just outside it (below its mean height), blocks: a cliff or a sea cliff's top.
    pub edge: f32,
    /// Whether still water under it is allowed (a swamp hut's): a stream's channel never is.
    pub wet: bool,
    /// How far (chunks, each way) the start may move from vanilla's spot in its placement cell to find a site.
    pub shift: i32,
    /// An outer ring out to `reach` blocks (0: none), where a structure's outer pieces (a village's paths and outer
    /// houses) stand: no stream's channel and no still water in it, and the ground's spread over the whole disc at most
    /// `reach_spread`.
    pub reach: i32,
    pub reach_spread: f32,
}

impl Rule {
    /// The outer ring's own rule, as a footprint: dry ground, no stream, the spread at most `reach_spread`.
    fn ring(&self) -> Rule {
        Rule {
            radius: self.reach,
            spread: self.reach_spread,
            slope: f32::MAX,
            steepest: f32::MAX,
            dry: 0.0,
            edge: f32::MAX,
            wet: false,
            shift: self.shift,
            reach: 0,
            reach_spread: 0.0,
        }
    }
}

/// What the map says about the ground round a site ([`survey`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct Site {
    /// The ground's mean height over the footprint, and its spread (highest less lowest).
    pub mean: f32,
    pub spread: f32,
    /// The slope (rise over run) nine in ten of its points are under, and its steepest.
    pub slope: f32,
    pub steepest: f32,
    /// The nearest water to any of its points, blocks (0: water in it).
    pub to_water: f32,
    /// Whether a stream's channel (running water) crosses it, and whether any of it is under still water (a lake, the
    /// sea, a marsh's pools).
    pub stream: bool,
    pub wet: bool,
    /// How far the ground falls below `mean` just outside the footprint (its rim), at most.
    pub edge: f32,
    /// How far the rim's mean height lies above `mean` (positive: in a hollow or a valley floor; negative: on a knoll
    /// or a ridge).
    pub hollow: f32,
}

/// The lattice the samples lie on (blocks): world-aligned, so neighbouring sites share their columns (and the map's
/// per-thread column cache serves them).
const STEP: i32 = 8;

/// What the map says about the disc of `radius` blocks about block x z (and its rim, 16 blocks further out).
pub fn survey(world: &Arc<World>, x: i32, z: i32, radius: i32) -> Site {
    let column = |x: i32, z: i32| -> Column { world.cached_column(x, z) };
    let r2 = (radius * radius) as i64;
    let (x0, x1) = ((x - radius).div_euclid(STEP), (x + radius).div_euclid(STEP) + 1);
    let (z0, z1) = ((z - radius).div_euclid(STEP), (z + radius).div_euclid(STEP) + 1);
    let mut grounds = Vec::new();
    let mut slopes = Vec::new();
    let mut site = Site { to_water: f32::MAX, ..Site::default() };
    for gz in z0..=z1 {
        for gx in x0..=x1 {
            let (px, pz) = (gx * STEP, gz * STEP);
            let (dx, dz) = ((px - x) as i64, (pz - z) as i64);
            if dx * dx + dz * dz > r2 {
                continue;
            }
            let c = column(px, pz);
            let water = c.water > super::DRY && c.water > c.bottom;
            // (a stream's cut channel: its ground is its bed; the sea or a lake: the ground under the water)
            site.stream |= water && c.cut;
            site.wet |= water || c.ground < 62.5;
            site.to_water = site.to_water.min(if water || c.ground < 62.5 { 0.0 } else { c.to_water });
            grounds.push(c.ground);
            slopes.push(c.slope);
        }
    }
    // (the centre, always: a footprint smaller than the lattice still reads its own ground)
    if grounds.is_empty() {
        let c = column(x, z);
        let water = c.water > super::DRY && c.water > c.bottom;
        site.stream = water && c.cut;
        site.wet = water || c.ground < 62.5;
        site.to_water = if site.wet { 0.0 } else { c.to_water };
        grounds.push(c.ground);
        slopes.push(c.slope);
    }
    let n = grounds.len() as f32;
    site.mean = grounds.iter().sum::<f32>() / n;
    let (lo, hi) = grounds.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &g| (lo.min(g), hi.max(g)));
    site.spread = hi - lo;
    slopes.sort_by(f32::total_cmp);
    site.steepest = *slopes.last().unwrap_or(&0.0);
    site.slope = slopes[((slopes.len() as f32 * 0.9) as usize).min(slopes.len() - 1)];
    // the rim: 16 points round a circle 16 blocks outside the footprint
    let rim = (radius + 16) as f32;
    let mut rim_sum = 0.0;
    site.edge = f32::MIN;
    for k in 0..16 {
        let a = k as f32 * std::f32::consts::TAU / 16.0;
        let (px, pz) = (x + (rim * a.cos()).round() as i32, z + (rim * a.sin()).round() as i32);
        // (on the lattice too, for the cache)
        let c = column(px.div_euclid(4) * 4, pz.div_euclid(4) * 4);
        // the sea's surface, not its floor: a beach falling into the sea is no cliff
        let g = c.ground.max(62.0);
        rim_sum += g;
        site.edge = site.edge.max(site.mean - g);
    }
    site.hollow = rim_sum / 16.0 - site.mean;
    site
}

/// A cheap first look at the disc `survey` reads: only its points on the 16-block lattice (every fourth of its own,
/// the same columns). A stream or water in them, water too near, their spread or their steepest slope already past the
/// rule fails the full survey too (more points only add water and widen the spread), so `choose` surveys in full only
/// the candidates this lets through: the same answers for a quarter of the map read.
fn may_pass(world: &Arc<World>, x: i32, z: i32, rule: &Rule) -> bool {
    const COARSE: i32 = 2 * STEP;
    let radius = rule.radius;
    let r2 = (radius * radius) as i64;
    let (x0, x1) = ((x - radius).div_euclid(COARSE), (x + radius).div_euclid(COARSE) + 1);
    let (z0, z1) = ((z - radius).div_euclid(COARSE), (z + radius).div_euclid(COARSE) + 1);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for gz in z0..=z1 {
        for gx in x0..=x1 {
            let (px, pz) = (gx * COARSE, gz * COARSE);
            let (dx, dz) = ((px - x) as i64, (pz - z) as i64);
            if dx * dx + dz * dz > r2 {
                continue;
            }
            let c = world.cached_column(px, pz);
            let water = c.water > super::DRY && c.water > c.bottom;
            let wet = water || c.ground < 62.5;
            if (water && c.cut) || (wet && !rule.wet) || (if wet { 0.0 } else { c.to_water }) < rule.dry {
                return false;
            }
            lo = lo.min(c.ground);
            hi = hi.max(c.ground);
            if hi - lo > rule.spread || c.slope > rule.steepest {
                return false;
            }
        }
    }
    true
}

/// Whether a surveyed site passes a kind's rule.
pub fn passes(site: &Site, rule: &Rule) -> bool {
    !site.stream
        && (rule.wet || !site.wet)
        && site.to_water >= rule.dry
        && site.spread <= rule.spread
        && site.slope <= rule.slope
        && site.steepest <= rule.steepest
        && site.edge <= rule.edge
}

/// How good a passing site is (lower is better): level, gentle ground first; a little for a valley floor or a terrace
/// over a knoll or a ridge's top.
pub fn score(site: &Site) -> f32 {
    site.spread + 12.0 * site.slope + 0.5 * site.edge.max(0.0) + 0.25 * (-site.hollow).max(0.0)
}

/// Whether the ground round block x z (a structure's centre) is a good site for a structure of `kind`, and what the
/// map says about it. The question another mod (Lost Realms Structures) can ask for its own structures, by the nearest
/// vanilla kind.
pub fn judge(world: &Arc<World>, kind: Kind, x: i32, z: i32) -> (bool, Site) {
    let rule = kind.rule();
    let site = survey(world, x, z, rule.radius);
    (passes(&site, &rule) && ring_passes(world, x, z, &rule), site)
}

/// Whether a rule's outer ring (if it has one) is clear round block x z.
fn ring_passes(world: &Arc<World>, x: i32, z: i32, rule: &Rule) -> bool {
    if rule.reach <= rule.radius {
        return true;
    }
    let ring = rule.ring();
    may_pass(world, x, z, &ring) && passes(&survey(world, x, z, ring.radius), &ring)
}

/// [`judge`]'s answer alone.
pub fn is_good_site(world: &Arc<World>, kind: Kind, x: i32, z: i32) -> bool {
    judge(world, kind, x, z).0
}

/// Where a structure set's start goes in one placement cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Vanilla's chunk suits it.
    Keep,
    /// That chunk doesn't, this one (in the same cell) does.
    Move([i32; 2]),
    /// No chunk near suits it: no start in this cell.
    Drop,
}

/// The block a structure started in chunk (cx, cz) is centred on, about: the chunk's middle.
pub fn centre(chunk: [i32; 2]) -> [i32; 2] {
    [chunk[0] * 16 + 8, chunk[1] * 16 + 8]
}

/// Where the start of a structure of `kind` goes in its random-spread cell: vanilla's chunk `vanilla` if it suits (or
/// if it is in the sea, where vanilla's own biome check decides),
/// else the best suitable chunk within `rule.shift` of it (nearest first: the first ring holding any), every
/// candidate kept to the cell's own spread (`cell` its first chunk, `limit` = spacing - separation, so starts keep
/// vanilla's separation), else none.
pub fn choose(world: &Arc<World>, kind: Kind, cell: [i32; 2], limit: i32, vanilla: [i32; 2]) -> Choice {
    choose_by(world, &kind.rule(), cell, limit, vanilla)
}

/// [`choose`] by a rule of the caller's (the preview's measures try other rules).
pub fn choose_by(world: &Arc<World>, rule: &Rule, cell: [i32; 2], limit: i32, vanilla: [i32; 2]) -> Choice {
    let rule = *rule;
    // the footprint alone (its score); the outer ring, wider and dearer, is read only for the best of these
    let judge_at = |chunk: [i32; 2]| -> Option<f32> {
        let [x, z] = centre(chunk);
        if !may_pass(world, x, z, &rule) {
            return None;
        }
        let site = survey(world, x, z, rule.radius);
        passes(&site, &rule).then(|| score(&site))
    };
    let ring_clear = |chunk: [i32; 2]| {
        let [x, z] = centre(chunk);
        ring_passes(world, x, z, &rule)
    };
    if judge_at(vanilla).is_some() && ring_clear(vanilla) {
        return Choice::Keep;
    }
    // vanilla's spot in the sea: its biome check turns the structure away there (no village in the ocean), so it is
    // left to vanilla, and no start is moved ashore where vanilla would have none
    let [x, z] = centre(vanilla);
    let c = world.cached_column(x, z);
    if c.ground < 62.5 && !(c.water > super::DRY && c.water > c.bottom) {
        return Choice::Keep;
    }
    let inside = |c: [i32; 2]| (0..limit).contains(&(c[0] - cell[0])) && (0..limit).contains(&(c[1] - cell[1]));
    for ring in 1..=rule.shift {
        let mut passing: Vec<(f32, [i32; 2])> = Vec::new();
        for dz in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs() != ring && dz.abs() != ring {
                    continue;
                }
                let c = [vanilla[0] + dx, vanilla[1] + dz];
                if !inside(c) {
                    continue;
                }
                if let Some(s) = judge_at(c) {
                    passing.push((s, c));
                }
            }
        }
        // the best score whose outer ring is clear (a stable sort: of equal scores, the first found, as before)
        passing.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let Some(&(_, c)) = passing.iter().find(|(_, c)| ring_clear(*c)) {
            return Choice::Move(c);
        }
    }
    Choice::Drop
}

/// Vanilla's random-spread placement (RandomSpreadStructurePlacement.getPotentialStructureChunk, linear spread), for
/// the preview's measures: the chunk the set `salt` with `spacing` and `separation` picks in cell (gx, gz). The engine
/// uses its own; the structure probe checks the two agree.
pub fn potential_chunk(seed: i64, salt: i32, spacing: i32, separation: i32, gx: i32, gz: i32) -> [i32; 2] {
    let mut r = JavaRandom::new(
        (gx as i64)
            .wrapping_mul(341873128712)
            .wrapping_add((gz as i64).wrapping_mul(132897987541))
            .wrapping_add(seed)
            .wrapping_add(salt as i64),
    );
    let limit = spacing - separation;
    let sx = r.next_int(limit);
    let sz = r.next_int(limit);
    [gx * spacing + sx, gz * spacing + sz]
}

/// java.util.Random, as far as the placement needs it.
struct JavaRandom(i64);

impl JavaRandom {
    fn new(seed: i64) -> Self {
        JavaRandom((seed ^ 0x5DEE_CE66D) & ((1 << 48) - 1))
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.0 = (self.0.wrapping_mul(0x5DEE_CE66D).wrapping_add(0xB)) & ((1 << 48) - 1);
        (self.0 >> (48 - bits)) as i32
    }

    fn next_int(&mut self, bound: i32) -> i32 {
        if bound & (bound - 1) == 0 {
            return ((bound as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }
}

/// Vanilla's random-spread sets whose sites Ranges chooses: (kind, salt, spacing, separation), for the preview.
pub const SETS: [(Kind, i32, i32, i32); 7] = [
    (Kind::Village, 10387312, 34, 8),
    (Kind::Outpost, 165745296, 32, 8),
    (Kind::DesertPyramid, 14357617, 32, 8),
    (Kind::Igloo, 14357618, 32, 8),
    (Kind::JungleTemple, 14357619, 32, 8),
    (Kind::SwampHut, 14357620, 32, 8),
    (Kind::Camp, 91231127, 37, 8),
];
