//! A river's valley, its waterfalls and its bed, for `World::column`.
//!
//! - The valley: before the channel is cut, the ground about a river is pulled toward a valley's profile, a nearly
//!   flat floodplain a block or two above its water (wider for a bigger and gentler river), then concave sides that
//!   ease into the land over a reach that grows with the river. A canyon (steep walls in hard rock) has no floodplain
//!   and short sides: its walls are cut as before.
//! - A waterfall is built, not left to the water to find: past its lip the stretch above has no say (its water ends
//!   at the lip, square across), the valley below starts there in a sheer headwall, and a curtain of water stands
//!   against the headwall from the pool below up to the pool above, so the map's water (filled into the air of each
//!   column) runs unbroken down the face.
//! - The engine builds the ground from densities on a lattice four blocks across, so a channel narrower than about
//!   two lattice cells falls between its points and fills in: channels are cut at least MIN_HALF to either side.
//! - The bed: rock and gravel where the river runs steep, gravel where it runs fast or braids, sand on its inner
//!   bends and in dry country, clay and mud where it runs slow, mixed in patches.
use super::{CLAY, GRAVEL, MUD, SAND, STONE, arid, smooth, tile::{self, Segment}};

/// The narrowest channel cut, as a half width (blocks).
pub const MIN_HALF: f64 = 3.0;
/// The shallowest a channel is cut in its middle (blocks under the water), for the same reason.
pub const MIN_DEPTH: f64 = 4.0;
/// How far a waterfall's curtain stands out from its headwall (blocks): within a lattice cell of the face, where
/// the densities leave the face's slope.
const CURTAIN: f64 = 3.5;
/// The floodplain's height over the water at the channel and at its outer edge (blocks).
const PLAIN_LOW: f64 = 1.2;
const PLAIN_HIGH: f64 = 2.4;
/// At most this many valleys pull on one column (the strongest kept).
const PULLS: usize = 6;

/// A stretch's gradient (blocks down a block along), from its speed and flow (tile.rs: speed is
/// 0.6 + 0.35 log10(flow) + 30 sqrt(gradient)); 0 for still water.
pub fn gradient(sg: &Segment) -> f64 {
    if sg.still {
        return 0.0;
    }
    let q = f64::from(sg.flow).max(1e-3);
    ((f64::from(sg.speed) - 0.6 - 0.35 * q.log10()) / 30.0).max(0.0).powi(2)
}

/// How gentle a stretch is (1 on a lowland river's gradient, 0 on a mountain stream's).
fn gentle(sg: &Segment) -> f64 {
    1.0 - smooth(1.0 / 2000.0, 1.0 / 150.0, gradient(sg))
}

/// How soft its rock is (0 in a canyon, 1 where the walls are gentlest).
fn soft(sg: &Segment) -> f64 {
    smooth(f64::from(tile::CANYON_WALL), 1.0, f64::from(sg.wall))
}

/// Whether a stretch has a valley at all: not still water (lakes and oxbows lie in others' valleys) and not at the
/// sea (a delta's plain is its own).
fn valleyed(sg: &Segment) -> bool {
    !sg.still && sg.level > 63.0
}

/// The floodplain's width past the water's edge, to one side (blocks).
pub fn floodplain(sg: &Segment) -> f64 {
    if !valleyed(sg) {
        return 0.0;
    }
    let size = (2.5 * f64::from(sg.half) + 5.0 * f64::from(sg.flow).sqrt()).min(300.0);
    size * gentle(sg) * soft(sg)
}

/// How far the valley's sides reach past its floodplain (blocks).
pub fn sides(sg: &Segment) -> f64 {
    if !valleyed(sg) {
        return 0.0;
    }
    (40.0 + 14.0 * f64::from(sg.flow).sqrt()).min(320.0) * (0.35 + 0.65 * soft(sg))
}

/// How far past its water a stretch shapes the ground (its valley, its walls and banks).
pub fn reach(sg: &Segment) -> f64 {
    (floodplain(sg) + sides(sg)).max(super::REACH)
}

/// The valleys pulling on one column: each a height and how much of the land's own height is kept (0 on the
/// floodplain .. 1 past the valley's sides). The ground is only ever lowered.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vale {
    n: usize,
    pulls: [(f64, f64); PULLS],
}

impl Vale {
    /// The pull of a stretch `off` blocks past its water's edge (`bump` a noise -1 .. 1 for the floodplain's swells).
    pub fn add(&mut self, sg: &Segment, off: f64, bump: impl FnOnce() -> f64) {
        let (plain, sides) = (floodplain(sg), sides(sg));
        let off = off.max(0.0);
        if sides <= 0.0 || off >= plain + sides {
            return;
        }
        let level = f64::from(sg.level);
        let across = if plain > 0.0 { (off / plain).min(1.0) } else { 1.0 };
        let top = level + PLAIN_LOW + (PLAIN_HIGH - PLAIN_LOW) * across + 0.6 * bump().max(0.0);
        let keep = smooth(0.0, 1.0, (off - plain) / sides);
        let pull = (top, keep);
        if self.n < PULLS {
            self.pulls[self.n] = pull;
            self.n += 1;
        } else if let Some(weakest) = self.pulls.iter_mut().max_by(|a, b| a.1.total_cmp(&b.1)) {
            if keep < weakest.1 {
                *weakest = pull;
            }
        }
    }

    /// The ground `g` brought down into the valleys.
    pub fn apply(&self, g: f64) -> f64 {
        self.pulls[..self.n].iter().fold(g, |out, &(top, keep)| out.min(top + (g - top).max(0.0) * keep))
    }
}

/// A fall at a stretch's start: its lip (blocks from the tile's centre), the way the water runs on from it, the
/// curtain's half width and the pools below and above.
#[derive(Clone, Copy, Debug, Default)]
struct Lip {
    at: [f64; 2],
    dir: [f64; 2],
    half: f64,
    low: f64,
    high: f64,
}

impl Lip {
    fn along(&self, p: [f64; 2]) -> f64 {
        (p[0] - self.at[0]) * self.dir[0] + (p[1] - self.at[1]) * self.dir[1]
    }
    fn across(&self, p: [f64; 2]) -> f64 {
        ((p[1] - self.at[1]) * self.dir[0] - (p[0] - self.at[0]) * self.dir[1]).abs()
    }
}

fn close(a: [f32; 2], b: [f64; 2]) -> bool {
    (f64::from(a[0]) - b[0]).hypot(f64::from(a[1]) - b[1]) < 1.0
}

/// The falls near a column.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lips {
    n: usize,
    lips: [Lip; 4],
}

impl Lips {
    /// A stretch that starts in a fall: its lip.
    pub fn add(&mut self, pieces: &[Segment]) {
        let first = &pieces[0];
        if first.drop <= 0.0 || first.still || first.dry || self.n == self.lips.len() {
            return;
        }
        let (a, b) = (first.a.map(f64::from), first.b.map(f64::from));
        let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
        let low = f64::from(first.level);
        self.lips[self.n] = Lip {
            at: a,
            dir: [(b[0] - a[0]) / len, (b[1] - a[1]) / len],
            half: f64::from(first.half).max(MIN_HALF),
            low,
            high: low + f64::from(first.drop),
        };
        self.n += 1;
    }

    pub fn any(&self) -> bool {
        self.n > 0
    }

    /// A stretch that ends at a lip from above: the curtain is as wide as the wider of it and the stretch below, and
    /// the lip lies square to the way the water turns there (between the two stretches' ways), so neither leaves a
    /// wedge uncut on the outside of a bend.
    pub fn widen(&mut self, pieces: &[Segment]) {
        let last = &pieces[pieces.len() - 1];
        for lip in &mut self.lips[..self.n] {
            if close(last.b, lip.at) && f64::from(last.level) > lip.low + 0.5 {
                lip.half = lip.half.max(f64::from(last.half).max(MIN_HALF));
                let (dx, dz) = (f64::from(last.b[0] - last.a[0]), f64::from(last.b[1] - last.a[1]));
                let len = dx.hypot(dz);
                let mean = [lip.dir[0] + dx / len.max(1e-6), lip.dir[1] + dz / len.max(1e-6)];
                let m = mean[0].hypot(mean[1]);
                if len > 1e-6 && m > 0.2 {
                    lip.dir = [mean[0] / m, mean[1] / m];
                }
            }
        }
    }

    /// Whether `p` lies behind the lip a stretch starts from (where it cuts nothing), None if it starts in no fall.
    pub fn behind(&self, pieces: &[Segment], p: [f64; 2]) -> Option<bool> {
        let first = &pieces[0];
        self.lips[..self.n]
            .iter()
            .find(|l| close(first.a, l.at) && (f64::from(first.level) - l.low).abs() < 0.01)
            .map(|l| l.along(p) < 0.0)
    }

    /// Whether `p` lies past the lip a stretch falls over: there the fall (its curtain and the valley below) shapes
    /// the ground, and the stretch above has no say.
    pub fn beyond(&self, pieces: &[Segment], p: [f64; 2]) -> bool {
        let last = &pieces[pieces.len() - 1];
        self.lips[..self.n]
            .iter()
            .any(|l| close(last.b, l.at) && f64::from(last.level) > l.low + 0.5 && l.along(p) >= 0.0)
    }

    /// A curtain of falling water at `p`: the pools above and below (the tallest fall's, where two meet).
    pub fn curtain(&self, p: [f64; 2]) -> Option<(f64, f64)> {
        self.lips[..self.n]
            .iter()
            .filter(|l| (0.0..CURTAIN).contains(&l.along(p)) && l.across(p) <= l.half)
            .map(|l| (l.high, l.low))
            .max_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// Whether `p` lies on the inner side of a bend at piece `k` (where a point bar of sand builds).
fn inner_bend(pieces: &[Segment], k: usize, p: [f64; 2]) -> bool {
    let dir = |s: &Segment| {
        let (dx, dz) = (f64::from(s.b[0] - s.a[0]), f64::from(s.b[1] - s.a[1]));
        let len = dx.hypot(dz).max(1e-6);
        [dx / len, dz / len]
    };
    let (prev, next) = (pieces[k.saturating_sub(1)], pieces[(k + 1).min(pieces.len() - 1)]);
    let (u, v) = (dir(&prev), dir(&next));
    let turn = u[0] * v[1] - u[1] * v[0];
    let s = &pieces[k];
    let side = dir(s)[0] * (p[1] - f64::from(s.a[1])) - dir(s)[1] * (p[0] - f64::from(s.a[0]));
    turn.abs() > 0.05 && turn * side > 0.0
}

/// What a river's bed is made of at `p`, `d` blocks from its middle (`half` to its edge): bare rock among boulders
/// where it runs steep in hard rock, gravel where it runs fast or braids (and on its bars), sand on its inner bends,
/// at its edges and in dry country, clay and mud where it runs slow (mud in the warm and wet). `noise` (-1 .. 1)
/// mixes them in patches.
#[allow(clippy::too_many_arguments)]
pub fn bed(
    pieces: &[Segment],
    k: usize,
    p: [f64; 2],
    d: f64,
    half: f64,
    bar: bool,
    temperature: f64,
    humidity: f64,
    noise: f64,
) -> u8 {
    let sg = &pieces[k];
    let swamp = smooth(0.25, 0.55, temperature) * smooth(0.0, 0.35, humidity);
    let edge = d / half.max(1e-6);
    if bar {
        return GRAVEL;
    }
    if sg.still {
        return if swamp > 0.5 {
            MUD
        } else if noise > 0.15 || edge > 0.8 {
            SAND
        } else {
            CLAY
        };
    }
    let s = gradient(sg);
    let hard = sg.wall < 0.8;
    // steep: scoured to rock, boulders and gravel in its hollows
    if s > 1.0 / 45.0 || (s > 1.0 / 90.0 && hard) {
        return if noise > 0.1 { GRAVEL } else { STONE };
    }
    if s > 1.0 / 150.0 {
        return if noise < -0.2 && hard {
            STONE
        } else if noise > 0.3 && edge > 0.5 {
            SAND
        } else {
            GRAVEL
        };
    }
    let inner = edge > 0.3 && f64::from(sg.half) >= 3.0 && inner_bend(pieces, k, p);
    if sg.braid > 0.3 {
        return if noise > 0.25 || (inner && noise > -0.1) { SAND } else { GRAVEL };
    }
    if inner {
        return SAND;
    }
    if arid(temperature, humidity) > 0.5 {
        return if s > 1.0 / 400.0 && noise < -0.15 { GRAVEL } else { SAND };
    }
    // slow: silt settles
    if s < 1.0 / 1200.0 {
        return if swamp > 0.5 {
            if noise > 0.25 { CLAY } else { MUD }
        } else if noise > 0.1 || (edge > 0.7 && noise > -0.25) {
            CLAY
        } else if noise < -0.25 {
            GRAVEL
        } else {
            SAND
        };
    }
    // middling: gravel down its middle, sand and clay toward its banks
    if edge < 0.55 {
        if noise > 0.15 { SAND } else { GRAVEL }
    } else if noise > 0.2 {
        CLAY
    } else if noise < -0.2 {
        GRAVEL
    } else {
        SAND
    }
}

/// What a lake's bed is made of: sand and gravel at its shore (sand in dry country), clay and mud in its deep.
pub fn lake_bed(deep: f64, temperature: f64, humidity: f64, noise: f64) -> u8 {
    let swamp = smooth(0.25, 0.55, temperature) * smooth(0.0, 0.35, humidity);
    if arid(temperature, humidity) > 0.5 {
        SAND
    } else if deep + 0.3 * noise > 0.45 {
        if swamp > 0.5 { MUD } else { CLAY }
    } else if noise > 0.0 {
        SAND
    } else {
        GRAVEL
    }
}
