//! Running water heard by its size (James, 2026-12-05: every river sounded like "water from a fountain flowing into a
//! pond"; rivers wider than a few blocks should roar).
//!
//! Each stream plays in three recorded beds by its width, crossfaded at equal power so a blend never dips: a small
//! stream babbles, a river rushes, a big river roars, with the rush kept under the roar 6 dB down so a big river has
//! its body (`tiers`). The widths are Ranges' (senses.rs, by the area a channel drains), and the crossings follow
//! what its rivers are (James's seed 20261112, by length along the network: half under 3.8 wide, a quarter over 5.1,
//! a tenth over 6.6, none over 11.3; heard by their currents, 3.75, 5.3, 6.8 and 13.2; `RUSH`, `ROAR`). A fast river is heard as a wider one (`gorge`: Ranges' current
//! is its slope as much as its size), so a steep one in a gorge roars where a lowland one of its width rushes; and the
//! faster the louder. A stream is heard from its bank (`stream_voices`); the slower the duller (`Voices::flow`, the
//! synth's low-pass) and the further the duller (`Voice::near`, the air). How much of the water near is wider than a
//! brook (`Voices::wide`) mutes the block scan's brook and keeps the shore's lapping off a river.
//!
//! The streams come from Ranges' map in the pack (its widths and currents), else from the blocks round the listener
//! (`block_streams`: a vanilla world, or Ranges' map not read yet): water long and narrow is a river, heard by how
//! wide it is across (`vanilla_heard`: a vanilla river is 6 to 12 blocks, and rushes, the roar coming in), running
//! water that isn't is a trickle, and standing water that isn't (a pond, a lake, the sea) is no river at all. A fall
//! is heard by its drop and width, loud within 30 blocks for the seed's tallest, a splash up close for a cascade; a
//! big one (from 9 blocks, or wide) in the big waterfall's bed (`fall_heard`, `BIG_FALL`). The map tells its falls of
//! 10 blocks or more; the game's own falling water, every fall of 3 or more close by (`block_fall`).
//!
//! Nothing here touches the game.
use crate::env::smoothstep;

/// A stream heard from where the listener stands: its width (blocks), its current (blocks a second), the way to it
/// (a unit vector x z), how far its water is (blocks: the nearest point of it read) and how far apart the points it
/// was read at are (blocks: the bank may be up to half that nearer).
#[derive(Clone, Copy, Debug)]
pub struct Water {
    pub width: f32,
    pub speed: f32,
    pub dir: [f32; 2],
    pub distance: f32,
    pub spacing: f32,
}

/// Running water heard, in blocks of its surface (each point `width` across and `spacing` along) by how far off
/// (`env::heard`), the quicker the more (a still-looking channel drawn running half as much as a quick one), and the
/// way to it (summed, not a unit). For a river under the rock (Ranges' deep river, its points from the caves'
/// senses): it joins the running water the blocks show (lib.rs `sense`, `Env::running`).
pub fn running_heard(waters: impl IntoIterator<Item = Water>) -> (f32, [f32; 2]) {
    let (mut blocks, mut toward) = (0.0f32, [0.0f32; 2]);
    for w in waters {
        let quick = 0.5 + 0.5 * crate::env::smoothstep(0.2, 1.5, w.speed);
        let heard = w.width.max(0.0) * w.spacing * crate::env::heard(w.distance) * quick;
        blocks += heard;
        toward[0] += w.dir[0] * heard;
        toward[1] += w.dir[1] * heard;
    }
    (blocks, toward)
}

/// How loud the rush stays under a big river's roar: -6 dB.
pub const BODY: f32 = 0.5;

/// Where the babble gives way to the rush (blocks wide, as Ranges reports them): a stream under 3.4 babbles, all of
/// the network's wider half rushes or roars (its median is 3.8: the brooks of the hills against the rivers).
pub const RUSH: (f32, f32) = (3.4, 4.6);
/// Where the rush gives way to the roar: in full from 6.15, the widest sixth of the network's length as heard (by
/// `gorge`: its 85th percentile 6.16, its 90th 6.8; 15% roars in full, 15% between); a river at its 75th (5.3)
/// rushes with the roar coming in.
pub const ROAR: (f32, f32) = (4.7, 6.15);

/// Each bed's share of a stream heard `width` blocks wide, as gains (babble, rush, roar): the babble giving way to
/// the rush across `RUSH` and the rush to the roar across `ROAR`, each crossing at equal power (the shares' squares
/// sum to 1), and the rush kept under the roar at `BODY`.
pub fn tiers(width: f32) -> [f32; 3] {
    let w = width.max(1.0);
    let up = smoothstep(RUSH.0, RUSH.1, w);
    let roar = smoothstep(ROAR.0, ROAR.1, w);
    let (babble, rush) = (1.0 - up, up * (1.0 - roar));
    [babble.sqrt(), rush.sqrt().max(BODY * roar.sqrt()), roar.sqrt()]
}

/// How much wider than it is a stream `width` wide running `speed` blocks a second sounds: a river (from 4 wide to 6)
/// a third again when fast (from 0.8 a second to 2), any stream a tenth less when it barely moves (under 0.3 to 0.8).
/// Ranges' current is a channel's slope as much as its size (senses.rs: 3 times the root of drop over run), so a
/// steep river in a gorge, 6 to 8 wide at 2 a second, roars like the widest where a lowland one of its width at 0.6
/// rushes more; a brook, steep or not, babbles (Ranges' brooks are its fastest water: half over 1.3 a second).
pub fn gorge(speed: f32, width: f32) -> f32 {
    1.0 + 0.35 * smoothstep(0.8, 2.0, speed) * smoothstep(4.0, 6.0, width) - 0.1 * (1.0 - smoothstep(0.3, 0.8, speed))
}

/// One bed's voice: how loud, the way to it (a unit vector x z) and how near (its distance's share of its loudness,
/// 1 at the bank: the further, the duller).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Voice {
    pub level: f32,
    pub dir: [f32; 2],
    pub near: f32,
}

/// What the streams round the listener sound like: the loudest of each bed and where; how fast the water heard most
/// runs (0 still to 1 fast: the slower the duller); and how much of the water near is wider than a brook (0 to 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Voices {
    pub babble: Voice,
    pub rush: Voice,
    pub roar: Voice,
    pub flow: f32,
    pub wide: f32,
}

impl Voices {
    #[allow(dead_code)]
    pub fn levels(&self) -> [f32; 3] {
        [self.babble.level, self.rush.level, self.roar.level]
    }
}

/// Every stream heard by its width and current (`gorge`, `tiers`) and its distance: the loudest of each bed and the
/// way to it. A brook is a few blocks' sound, a big river is heard far off.
pub fn stream_voices(streams: impl IntoIterator<Item = Water>) -> Voices {
    let mut out = Voices::default();
    let mut loudest = 0.0f32;
    for s in streams {
        let w = s.width.max(1.0) * gorge(s.speed, s.width);
        let [b, r, o] = tiers(w);
        // (a fast stream louder than a slow one of its size: Ranges' run from 0.3 to 3 a second, half of them over
        // 1.2)
        let flow = 0.55 + 0.45 * smoothstep(0.3, 2.2, s.speed);
        let bank = (s.distance - 0.5 * s.spacing).max(0.0);
        // (the louder the wider within each bed, and the further each carries)
        let beds = [
            (b * (0.55 + 0.45 * smoothstep(2.6, 3.6, w)), 4.0 + 1.5 * w),
            (r * (0.6 + 0.4 * smoothstep(4.0, 6.0, w)), 8.0 + 2.0 * w),
            (o * (0.75 + 0.25 * smoothstep(6.0, 9.5, w)), 12.0 + 5.0 * w),
        ];
        let mut total = 0.0;
        for (k, (size, reach)) in beds.into_iter().enumerate() {
            let near = 1.0 / (1.0 + (bank / reach).powi(2));
            let heard = size * flow * near;
            total += heard * heard;
            let voice = match k {
                0 => &mut out.babble,
                1 => &mut out.rush,
                _ => &mut out.roar,
            };
            if heard > voice.level {
                *voice = Voice { level: heard, dir: s.dir, near };
            }
        }
        if total > loudest {
            loudest = total;
            // (the slower the duller: still water dull, from 1.2 a second bright)
            out.flow = smoothstep(0.2, 1.2, s.speed);
        }
        let near = 1.0 / (1.0 + (bank / (8.0 + 2.0 * w)).powi(2));
        out.wide = out.wide.max(smoothstep(RUSH.0, RUSH.1, w) * near);
    }
    out
}

/// Where a fall plays the big waterfall's bed by its drop (blocks): coming in from 5.5, in full from 9. The seed's
/// falls (James's 20261112, `ranges-preview river-sound`: 2,760 of 4 blocks or more) are mostly steps: half 5 or
/// under, 17% 6 or more, under 1% 8 or more, 9 of 10 or more (the tallest 16). A 6-block step keeps the falls' own splash
/// with a little of the big bed; every fall the senses tell (10 or more) is big in full.
pub const BIG_FALL: (f32, f32) = (5.5, 9.0);

/// A fall heard: how loud (by its drop and width and how far), how big (`fall_size`: 0 a cascade's splash, 1 the
/// big waterfall's bed), how close (0 to 1: its splash heard up close, the falls' near bed, by how far against its
/// size) and the way to it (a unit vector x z).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fall {
    pub level: f32,
    pub size: f32,
    pub close: f32,
    pub dir: [f32; 2],
}

/// A fall `drop` blocks high and `width` wide heard `distance` blocks off (from the middle of its plunge) the way
/// `dir`: a 16-block fall loud and plain within 30 blocks (about 0.65 there) and heard to 60; a 5-block cascade a
/// splash of its own close by (about 0.45 at 3 blocks), gone within 30. Nothing hides it: no line of sight is read.
pub fn fall_heard(drop: f32, width: f32, distance: f32, dir: [f32; 2]) -> Fall {
    let power = (0.5 + 0.5 * smoothstep(3.0, 9.0, drop)) * (0.7 + 0.3 * smoothstep(1.0, 5.0, width));
    let level = power / (1.0 + (distance / (12.0 + 2.5 * drop)).powi(2));
    let close = 1.0 / (1.0 + (distance / (4.0 + 0.5 * drop)).powi(2));
    Fall { level, size: fall_size(drop, width), close, dir }
}

/// How big a fall is, 0 to 1: by its drop (`BIG_FALL`), or from 4 blocks wide to 10 where it drops 3 to 6 or more.
pub fn fall_size(drop: f32, width: f32) -> f32 {
    smoothstep(BIG_FALL.0, BIG_FALL.1, drop).max(smoothstep(4.0, 10.0, width) * smoothstep(3.0, 6.0, drop))
}

/// The least run of the game's running water falling under running water in one column that is a fall to the ear
/// (2: a drop of 3 blocks; a step of a block or two is a river's riffle).
pub const BLOCK_FALL_LEAST: u32 = 2;

/// The fall a chunk's blocks show (`ChunkInfo::drop_count`, `drop_tallest`): as high as its tallest column of
/// falling water and a block (the lip), as wide as its falling water over that, heard `distance` off (from the middle
/// of the falling water) the way `dir`; none under `BLOCK_FALL_LEAST`.
// (the game's blocks: the mod, not the preview)
#[allow(dead_code)]
pub fn block_fall(count: u32, tallest: u32, distance: f32, dir: [f32; 2]) -> Option<Fall> {
    if tallest < BLOCK_FALL_LEAST {
        return None;
    }
    let width = (count as f32 / tallest as f32).clamp(1.0, 16.0);
    Some(fall_heard(tallest as f32 + 1.0, width, distance, dir))
}

// ---- the water the blocks show ----------------------------------------------------------------------------------

/// A column's water on top, as the scan read it.
pub const DRY: u8 = 0;
pub const STILL: u8 = 1;
pub const RUNNING: u8 = 2;
/// Not read yet (a chunk not scanned): water is taken to stop there.
pub const UNKNOWN: u8 = 3;

/// The columns round the listener: `side` by `side` from `origin` (x, z), each its water (`DRY`, `STILL`,
/// `RUNNING`, `UNKNOWN`) and the top of it (y).
pub struct Columns {
    pub origin: [i32; 2],
    pub side: usize,
    pub water: Vec<u8>,
    pub top: Vec<i16>,
}

impl Columns {
    pub fn new(origin: [i32; 2], side: usize) -> Self {
        Self { origin, side, water: vec![UNKNOWN; side * side], top: vec![0; side * side] }
    }
    /// Made-up columns `side` across round x z 0 0, their water by `paint(x, z)`, its top at y 62 (the tests and the
    /// preview's places).
    #[allow(dead_code)]
    pub fn painted(side: usize, paint: impl Fn(i32, i32) -> u8) -> Self {
        let half = side as i32 / 2;
        let mut c = Self::new([-half, -half], side);
        for j in 0..side as i32 {
            for i in 0..side as i32 {
                let k = (j * side as i32 + i) as usize;
                c.water[k] = paint(i - half, j - half);
                c.top[k] = 62;
            }
        }
        c
    }
    fn wet(kind: u8) -> bool {
        matches!(kind, STILL | RUNNING)
    }
    /// For every column, the water in a line through it along `d` (counted in columns, itself among them), and
    /// whether that line runs into columns not read (or off the edge): then it may go on further. Two passes along
    /// the lines, one each way.
    fn runs(&self, d: [i32; 2]) -> (Vec<u16>, Vec<bool>) {
        let side = self.side as i32;
        let n = self.side * self.side;
        let mut count = vec![0u16; n];
        let mut open = vec![false; n];
        for sign in [1, -1] {
            let (dx, dz) = (sign * d[0], sign * d[1]);
            // (each column after the one behind it along the line)
            let mut back = vec![0u16; n];
            let mut back_open = vec![false; n];
            for jj in 0..side {
                let j = if dz >= 0 { jj } else { side - 1 - jj };
                for ii in 0..side {
                    let i = if dx >= 0 { ii } else { side - 1 - ii };
                    let k = (j * side + i) as usize;
                    if !Self::wet(self.water[k]) {
                        continue;
                    }
                    let (pi, pj) = (i - dx, j - dz);
                    let (before, was_open) = if (0..side).contains(&pi) && (0..side).contains(&pj) {
                        let p = (pj * side + pi) as usize;
                        match self.water[p] {
                            STILL | RUNNING => (back[p], back_open[p]),
                            DRY => (0, false),
                            _ => (0, true),
                        }
                    } else {
                        (0, true)
                    };
                    back[k] = before + 1;
                    back_open[k] = was_open;
                }
            }
            for k in 0..n {
                count[k] += back[k];
                open[k] |= back_open[k];
            }
        }
        // (the column itself was counted both ways)
        for c in &mut count {
            *c = c.saturating_sub(1);
        }
        (count, open)
    }
}

/// How far round the listener the blocks are read for streams.
const BLOCK_REACH: f32 = 32.0;
/// The widest water still taken for a river.
const RIVER_MOST: f32 = 24.0;
/// How wide a vanilla river `across` blocks sounds, on Ranges' scale (`tiers`): a vanilla river is 6 to 12 wide and
/// rushes at 6, the roar blending in to the full at 12; a 2-block stream babbles, 4 is half a rush. (Ranges' widths
/// are a channel's for the area it drains, its water often wider: 13 blocks of water at a mouth it calls 6.)
pub fn vanilla_heard(across: f32) -> f32 {
    const MAP: [(f32, f32); 7] = [(1.0, 2.7), (2.0, 3.0), (4.0, 4.0), (6.0, 4.95), (9.0, 5.5), (12.0, 6.3), (24.0, 8.0)];
    let a = across.clamp(MAP[0].0, MAP[MAP.len() - 1].0);
    let k = MAP.windows(2).position(|p| a <= p[1].0).unwrap_or(MAP.len() - 2);
    let ((x0, y0), (x1, y1)) = (MAP[k], MAP[k + 1]);
    y0 + (y1 - y0) * (a - x0) / (x1 - x0)
}

/// The current given a river whose water stands (a vanilla river's source blocks: it is a river all the same) and
/// running water's.
const STANDING_SPEED: f32 = 0.8;
const RUNNING_SPEED: f32 = 1.2;

/// The streams the blocks round `eye` show: at each column of water within reach, how wide it is across (the
/// shortest of four lines through it, the diagonals counted at their length) and how long it runs (the longest).
/// Water at least three times as long as it is wide (and 16 blocks) and at most `RIVER_MOST` across is a river of
/// that width (heard as `vanilla_heard` says), running or standing; running water that isn't is a trickle (2 blocks);
/// standing water that isn't is a pond, a lake or the sea, and none of it a stream. In a river the next shortest
/// line is at most about 1.4 times the shortest (a line square across it, and one at 45 degrees); a column by a
/// lake's corner, short across the corner only, isn't one. Where the shortest line runs into columns not read the
/// column says nothing (the sea at the edge of what's read is no river).
pub fn block_streams(cols: &Columns, eye: [f32; 3]) -> Vec<Water> {
    let diagonal = std::f32::consts::SQRT_2;
    let lines = [([1, 0], 1.0), ([0, 1], 1.0), ([1, 1], diagonal), ([1, -1], diagonal)].map(|(d, len)| (cols.runs(d), len));
    let side = cols.side as i32;
    let mut out = Vec::new();
    for j in 0..side {
        for i in 0..side {
            let k = (j * side + i) as usize;
            let kind = cols.water[k];
            if !Columns::wet(kind) {
                continue;
            }
            let (x, z) = (cols.origin[0] + i, cols.origin[1] + j);
            let (dx, dz) = (x as f32 + 0.5 - eye[0], z as f32 + 0.5 - eye[2]);
            let flat = (dx * dx + dz * dz).sqrt();
            if flat > BLOCK_REACH {
                continue;
            }
            let mut through = lines.each_ref().map(|((count, open), len)| (f32::from(count[k]) * len, open[k]));
            through.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (across, open) = through[0];
            let along = through[3].0;
            let river = across <= RIVER_MOST && through[1].0 <= 1.6 * across + 1.5 && along >= (3.0 * across).max(16.0);
            let found = if open {
                None
            } else if river {
                Some((across, if kind == RUNNING { RUNNING_SPEED } else { STANDING_SPEED }))
            } else if kind == RUNNING {
                Some((across.min(2.0), 1.0))
            } else {
                None
            };
            if let Some((width, speed)) = found {
                let dy = f32::from(cols.top[k]) + 1.0 - eye[1];
                let dir = if flat > 1e-3 { [dx / flat, dz / flat] } else { [0.0, 0.0] };
                let distance = (flat * flat + dy * dy).sqrt();
                out.push(Water { width: vanilla_heard(width), speed, dir, distance, spacing: 1.0 });
            }
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn land(side: usize, paint: impl Fn(i32, i32) -> u8) -> Columns {
        Columns::painted(side, paint)
    }
    /// A straight river `width` blocks wide running north-south, its near bank `off` blocks east of the listener.
    pub(crate) fn river(width: i32, off: i32, kind: u8) -> Columns {
        land(80, move |x, _| if (off..off + width).contains(&x) { kind } else { DRY })
    }
    pub(crate) const EYE: [f32; 3] = [0.5, 65.6, 0.5];

    #[test]
    fn each_width_has_its_tier_at_equal_power() {
        let power = |t: [f32; 3]| t[0] * t[0] + t[1] * t[1] + t[2] * t[2];
        // (one bed alone below 3.4, from 4.6 to 4.7, and from 6; the rush under the roar there)
        assert_eq!(tiers(3.0), [1.0, 0.0, 0.0]);
        assert_eq!(tiers(4.65), [0.0, 1.0, 0.0]);
        assert_eq!(tiers(7.0), [0.0, BODY, 1.0]);
        // (through each crossing the power holds: no dip)
        for w in [3.4f32, 3.8, 4.0, 4.4, 4.6, 4.7, 5.0] {
            assert!((power(tiers(w)) - 1.0).abs() < 1e-5, "{w}: {:?}", tiers(w));
        }
        // (the rush's body under a roar adds at most 1 dB)
        for w in [5.4f32, 5.7, 6.0, 11.0] {
            let p = power(tiers(w));
            assert!((1.0..1.26).contains(&p), "{w}: {p}");
        }
    }

    /// The widths Ranges' rivers are heard on James's seed (20261112, by length, by their currents: `ranges-preview
    /// river-sound`) each in the beds they should be: the median brook mostly babbling, a river of the widest quarter
    /// rushing with the roar coming in, the widest sixth roaring in full, the widest of all (13.2) no louder a bed.
    #[test]
    fn the_seed_s_rivers_fall_in_their_beds() {
        let [b, r, o] = tiers(3.75);
        assert!(b > 0.8 && r < 0.6 && o == 0.0, "p50: {b} {r} {o}");
        let [b, r, o] = tiers(5.27);
        assert!(b == 0.0 && r > 0.8 && (0.3..0.6).contains(&o), "p75: {b} {r} {o}");
        assert!(tiers(6.16)[2] > 0.99, "p85: {:?}", tiers(6.16));
        assert_eq!(tiers(6.77), [0.0, BODY, 1.0], "p90");
        assert_eq!(tiers(13.23), tiers(6.77));
        // (the narrowest Ranges reports, 2.7, babbles, slow or fast)
        assert_eq!(tiers(2.7 * gorge(0.0, 2.7)), [1.0, 0.0, 0.0]);
        assert_eq!(tiers(3.3 * gorge(3.0, 3.3)), [1.0, 0.0, 0.0]);
    }

    /// A river fast and steep roars where a slow one of its width rushes: the fastest of the seed's 6 to 8.5 wide
    /// (7.9 at 2.23 a second) against one at a lowland's 0.6.
    #[test]
    fn a_river_in_a_gorge_roars_more_than_a_lowland_one() {
        let at = |width: f32, speed: f32| stream_voices([Water { width, speed, dir: [1.0, 0.0], distance: 6.0, spacing: 8.0 }]);
        let (gorge, lowland) = (at(7.9, 2.23), at(7.9, 0.6));
        let db = |a: f32, b: f32| 20.0 * (a / b).log10();
        assert!(db(gorge.roar.level, lowland.roar.level) > 3.0, "{gorge:?} {lowland:?}");
        assert!(gorge.flow > 0.99 && lowland.flow < 0.5, "the slow one duller");
        // (one 6 wide: roaring fast, rushing as much as roaring slow, and its roar twice as loud fast)
        let (fast, slow) = (at(6.0, 2.0), at(6.0, 0.3));
        assert!(fast.roar.level > 1.6 * fast.rush.level, "{fast:?}");
        assert!(slow.rush.level > slow.roar.level, "{slow:?}");
        assert!(fast.roar.level > 2.0 * slow.roar.level, "{fast:?} {slow:?}");
    }

    #[test]
    fn a_river_wider_than_a_brook_mutes_the_brook() {
        let at = |width: f32, distance: f32| stream_voices([Water { width, speed: 0.8, dir: [1.0, 0.0], distance, spacing: 8.0 }]);
        assert!(at(3.0, 4.0).wide < 0.01, "a brook: {}", at(3.0, 4.0).wide);
        assert!(at(4.7, 4.0).wide > 0.95 && at(11.0, 10.0).wide > 0.9);
        // (a big river far off leaves a brook at hand alone)
        assert!(at(11.0, 150.0).wide < 0.1, "{}", at(11.0, 150.0).wide);
    }

    /// A vanilla river (6 to 12 blocks) rushes, the roar blending in: half and half at 9, the roar in full at 12; a
    /// 2-block stream babbles.
    #[test]
    fn a_vanilla_river_rushes_and_the_wider_roars() {
        let beds = |across: f32| tiers(vanilla_heard(across) * gorge(STANDING_SPEED, vanilla_heard(across)));
        let [b, r, o] = beds(2.0);
        assert!(b == 1.0 && r == 0.0 && o == 0.0);
        let [b, r, o] = beds(6.0);
        assert!(b == 0.0 && r > 0.95 && (0.1..0.4).contains(&o), "6: {r} {o}");
        let [_, r, o] = beds(9.0);
        assert!((0.55..0.85).contains(&r) && (0.55..0.85).contains(&o), "9: {r} {o}");
        assert_eq!(beds(12.0), [0.0, BODY, 1.0]);
        // (it only grows)
        let mut last = 0.0;
        for a in 0..30 {
            let h = vanilla_heard(a as f32);
            assert!(h >= last, "{a}");
            last = h;
        }
    }

    #[test]
    fn falls_are_big_by_their_drop_or_their_width() {
        // (big by the seed's falls: its tallest 16, every one the map tells from 10, in full; a 6-block step, its
        // tallest sixth, a little; a cascade's 5 none; a wide low one big)
        assert!(fall_size(16.0, 3.1) == 1.0 && fall_size(9.0, 2.0) == 1.0 && fall_size(5.0, 2.0) == 0.0);
        assert!(fall_size(6.0, 2.0) < 0.15, "{}", fall_size(6.0, 2.0));
        assert!(fall_size(5.0, 12.0) > 0.7, "a wide, low fall: {}", fall_size(5.0, 12.0));
        assert!(fall_size(1.0, 20.0) == 0.0, "a weir is no waterfall");
        // (the seed's tallest, at James's rs-bigfall: 16 high, 3.1 wide, the camera 15 blocks from it; loud and plain
        // to 30 blocks, heard to 60, its splash close by)
        let big = |d: f32| fall_heard(16.0, 3.1, d, [1.0, 0.0]);
        assert!(big(5.0).level > 0.8 && big(15.0).level > 0.75 && big(30.0).level > 0.6, "{:?} {:?}", big(15.0), big(30.0));
        assert!((0.3..0.45).contains(&big(60.0).level) && big(120.0).level < 0.2 * big(5.0).level);
        assert!(big(5.0).close > 0.8 && big(30.0).close < 0.2);
        // (a 5-block cascade: a splash at hand, gone within 30)
        let small = |d: f32| fall_heard(5.0, 2.0, d, [1.0, 0.0]);
        assert!(small(3.0).level > 0.4 && small(3.0).close > 0.8 && small(3.0).size == 0.0, "{:?}", small(3.0));
        assert!(small(30.0).level < 0.2 && small(30.0).close < 0.05);
    }

    /// The game's falling water: a fall as tall as its tallest column and a block, as wide as its water over that;
    /// a riffle (a block or two) none.
    #[test]
    fn the_blocks_show_falls_by_their_height() {
        let east = [1.0, 0.0];
        // (rs-bigfall's, 15 falling in a column, 2 wide: as the map's, a little narrower)
        let f = block_fall(30, 15, 15.0, east).unwrap();
        assert_eq!(f.size, 1.0);
        assert!(f.level > 0.65 && f.dir == east, "{f:?}");
        let map = fall_heard(16.0, 2.0, 15.0, east);
        assert!((f.level - map.level).abs() < 1e-6);
        // (a cascade's step, 4 high, and a riffle)
        let step = block_fall(9, 3, 3.0, east).unwrap();
        assert!(step.level > 0.35 && step.close > 0.75 && step.size == 0.0, "{step:?}");
        assert!(block_fall(16, 1, 3.0, east).is_none() && block_fall(0, 0, 3.0, east).is_none());
    }

    /// The blocks alone (no map): a river is as wide as it is across, standing or running; a trickle babbles; a
    /// pond, a lake and the sea are no stream.
    #[test]
    fn the_blocks_show_rivers_by_their_width() {
        let widest = |c: &Columns| block_streams(c, EYE).iter().map(|w| w.width).fold(0.0f32, f32::max);
        for (width, kind) in [(2, RUNNING), (6, STILL), (6, RUNNING), (12, STILL), (20, STILL)] {
            let c = river(width, 4, kind);
            let w = widest(&c);
            let (lo, hi) = (vanilla_heard(width as f32 - 0.6), vanilla_heard(width as f32 + 0.6));
            assert!((lo..=hi).contains(&w), "a river {width} wide heard as {w}");
            let near = block_streams(&c, EYE).iter().map(|w| w.distance).fold(f32::MAX, f32::min);
            assert!(near < 6.5, "its bank 4 blocks off read at {near}");
        }
        // (a river across the diagonal: no wider than it is)
        let diagonal = land(80, |x, z| if (x - z).abs() <= 4 { STILL } else { DRY });
        let w = widest(&diagonal);
        assert!((vanilla_heard(6.0)..=vanilla_heard(10.5)).contains(&w), "a diagonal river 9 across the axes, {:.1} square to its banks, read as {w}", 9.0 / 2f32.sqrt());
        // (a pond 7 across, a lake 30 by 40, the sea: none)
        let pond = land(80, |x, z| if (x - 6) * (x - 6) + z * z <= 12 { STILL } else { DRY });
        assert!(block_streams(&pond, EYE).is_empty());
        let lake = land(80, |x, z| if (3..33).contains(&x) && (-20..20).contains(&z) { STILL } else { DRY });
        assert!(block_streams(&lake, EYE).is_empty());
        let sea = land(80, |x, _| if x > 3 { STILL } else { DRY });
        assert!(block_streams(&sea, EYE).is_empty());
        // (a spring's water spreading down a slope: a trickle)
        let spill = land(80, |x, z| if (x - 6).abs() + z.abs() <= 5 { RUNNING } else { DRY });
        assert!(!block_streams(&spill, EYE).is_empty() && widest(&spill) <= vanilla_heard(2.0));
        // (what isn't read yet stops the water: a river not taken for a lake at the edge)
        let edge = land(80, |x, z| if z > 30 { UNKNOWN } else if (4..10).contains(&x) { STILL } else { DRY });
        assert!((vanilla_heard(5.4)..=vanilla_heard(6.6)).contains(&widest(&edge)));
    }
}
