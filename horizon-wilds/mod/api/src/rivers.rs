//! Running water heard by its size (James, 2026-12-05: every river sounded like "water from a fountain flowing into a
//! pond"; rivers wider than a few blocks should roar).
//!
//! Each stream plays in three recorded beds by its width, crossfaded at equal power so a blend never dips: a small
//! stream babbles (under about 2.5 blocks), a mid river rushes (from 5), a big river roars (from 16, blending in from
//! 9), with the rush kept under the roar 6 dB down so a big river has its body (`tiers`). A stream is the louder the
//! wider and the faster, heard from its bank (`stream_voices`); the slower the duller (`Voices::flow`, the synth's
//! low-pass) and the further the duller (`Voice::near`, the air). How much of the water near is wider than a brook
//! (`Voices::wide`) mutes the block scan's brook and keeps the shore's lapping off a river.
//!
//! The streams come from Ranges' map in the pack (its widths and currents), else from the blocks round the listener
//! (`block_streams`: a vanilla world, or Ranges' map not read yet): water long and narrow is a river as wide as it
//! is across, running water that isn't is a trickle, and standing water that isn't (a pond, a lake, the sea) is no
//! river at all. A fall is heard by its drop and width; a big one (tall, or tall enough and wide) in the big
//! waterfall's bed (`fall_heard`, `block_fall_size`).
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

/// How loud the rush stays under a big river's roar: -6 dB.
pub const BODY: f32 = 0.5;

/// Each bed's share of a stream `width` blocks wide, as gains (babble, rush, roar): the babble giving way to the rush
/// from 2.5 to 5 blocks and the rush to the roar from 9 to 16, each crossing at equal power (the shares' squares sum
/// to 1), and the rush kept under the roar at `BODY`.
pub fn tiers(width: f32) -> [f32; 3] {
    let w = width.max(1.0);
    let up = smoothstep(2.5, 5.0, w);
    let roar = smoothstep(9.0, 16.0, w);
    let (babble, rush) = (1.0 - up, up * (1.0 - roar));
    [babble.sqrt(), rush.sqrt().max(BODY * roar.sqrt()), roar.sqrt()]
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

/// Every stream heard by its width (`tiers`), its current and its distance: the loudest of each bed and the way to
/// it. A brook is a few blocks' sound, a big river is heard far off.
pub fn stream_voices(streams: impl IntoIterator<Item = Water>) -> Voices {
    let mut out = Voices::default();
    let mut loudest = 0.0f32;
    for s in streams {
        let w = s.width.max(1.0);
        let [b, r, o] = tiers(w);
        // (a fast stream louder than a slow one of its size)
        let fast = smoothstep(0.1, 1.5, s.speed);
        let flow = 0.35 + 0.65 * fast;
        let bank = (s.distance - 0.5 * s.spacing).max(0.0);
        // (the louder the wider within each bed, and the further each carries)
        let beds = [
            (b * (0.55 + 0.45 * smoothstep(1.0, 3.0, w)), 4.0 + 1.5 * w),
            (r * (0.6 + 0.4 * smoothstep(4.0, 9.0, w)), 8.0 + 2.0 * w),
            (o * (0.75 + 0.25 * smoothstep(16.0, 24.0, w)), 12.0 + 2.5 * w),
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
            out.flow = fast;
        }
        let near = 1.0 / (1.0 + (bank / (8.0 + 2.0 * w)).powi(2));
        out.wide = out.wide.max(smoothstep(2.5, 5.0, w) * near);
    }
    out
}

/// A fall heard: how loud (by its drop, its width and how far) and how big (0 a cascade, 1 a big fall: tall, or
/// tall enough and wide), for the falls' beds.
// (the map's falls: in the pack, and the preview's places)
#[allow(dead_code)]
pub fn fall_heard(drop: f32, width: f32, distance: f32) -> (f32, f32) {
    let power = smoothstep(8.0, 50.0, drop) * (0.4 + 0.6 * (width / 6.0).min(1.0));
    let heard = power / (1.0 + (distance / (20.0 + 1.5 * drop)).powi(2));
    (heard, fall_size(drop, width))
}

/// How big a fall is, 0 to 1: from 10 blocks' drop to 28, or from 4 blocks wide to 10 where it drops 3 or more.
pub fn fall_size(drop: f32, width: f32) -> f32 {
    smoothstep(10.0, 28.0, drop).max(smoothstep(4.0, 10.0, width) * smoothstep(3.0, 8.0, drop))
}

/// How big the falls the blocks show are (a vanilla world), by the most running water falling under running water
/// in one chunk round the listener (`ChunkInfo::drop_count`): a fall 20 blocks high and 6 wide is big.
pub fn block_fall_size(most_in_a_chunk: u32) -> f32 {
    smoothstep(30.0, 120.0, most_in_a_chunk as f32)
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
/// The current given a river whose water stands (a vanilla river's source blocks: it is a river all the same) and
/// running water's.
const STANDING_SPEED: f32 = 0.8;
const RUNNING_SPEED: f32 = 1.2;

/// The streams the blocks round `eye` show: at each column of water within reach, how wide it is across (the
/// shortest of four lines through it, the diagonals counted at their length) and how long it runs (the longest).
/// Water at least three times as long as it is wide (and 16 blocks) and at most `RIVER_MOST` across is a river of
/// that width, running or standing; running water that isn't is a trickle (2 blocks); standing water that isn't is a
/// pond, a lake or the sea, and none of it a stream. In a river the next shortest line is at most about 1.4 times
/// the shortest (a line square across it, and one at 45 degrees); a column by a lake's corner, short across the
/// corner only, isn't one. Where the shortest line runs into columns not read the column says nothing (the sea at
/// the edge of what's read is no river).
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
                out.push(Water { width, speed, dir, distance, spacing: 1.0 });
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
        // (one bed alone below 2.5, from 5 to 9, and from 16; the rush under the roar there)
        assert_eq!(tiers(2.0), [1.0, 0.0, 0.0]);
        assert_eq!(tiers(6.0), [0.0, 1.0, 0.0]);
        assert_eq!(tiers(20.0), [0.0, BODY, 1.0]);
        // (through each crossing the power holds: no dip)
        for w in [2.5f32, 3.0, 3.75, 4.5, 5.0, 9.0, 10.0, 11.0] {
            assert!((power(tiers(w)) - 1.0).abs() < 1e-5, "{w}: {:?}", tiers(w));
        }
        // (the rush's body under a roar adds at most 1 dB)
        for w in [12.0f32, 14.0, 16.0, 30.0] {
            let p = power(tiers(w));
            assert!((1.0..1.26).contains(&p), "{w}: {p}");
        }
    }

    #[test]
    fn a_river_wider_than_a_brook_mutes_the_brook() {
        let at = |width: f32, distance: f32| stream_voices([Water { width, speed: 0.8, dir: [1.0, 0.0], distance, spacing: 8.0 }]);
        assert!(at(2.0, 4.0).wide < 0.01, "a brook: {}", at(2.0, 4.0).wide);
        assert!(at(6.0, 4.0).wide > 0.95 && at(20.0, 10.0).wide > 0.9);
        // (a big river far off leaves a brook at hand alone)
        assert!(at(20.0, 150.0).wide < 0.1, "{}", at(20.0, 150.0).wide);
    }

    #[test]
    fn falls_are_big_by_their_drop_or_their_width() {
        assert!(fall_size(30.0, 2.0) > 0.99 && fall_size(5.0, 2.0) < 0.01);
        assert!(fall_size(6.0, 12.0) > 0.4, "a wide, low fall: {}", fall_size(6.0, 12.0));
        assert!(fall_size(1.0, 20.0) < 0.01, "a weir is no waterfall");
        let (near, _) = fall_heard(30.0, 6.0, 10.0);
        let (far, _) = fall_heard(30.0, 6.0, 160.0);
        assert!(near > 0.5 && far < 0.2 * near, "{near} {far}");
        assert!(block_fall_size(120) > 0.99 && block_fall_size(10) == 0.0);
    }

    /// The blocks alone (no map): a river is as wide as it is across, standing or running; a trickle babbles; a
    /// pond, a lake and the sea are no stream.
    #[test]
    fn the_blocks_show_rivers_by_their_width() {
        let widest = |c: &Columns| block_streams(c, EYE).iter().map(|w| w.width).fold(0.0f32, f32::max);
        for (width, kind) in [(2, RUNNING), (6, STILL), (6, RUNNING), (12, STILL), (20, STILL)] {
            let c = river(width, 4, kind);
            let w = widest(&c);
            assert!((w - width as f32).abs() < 0.6, "a river {width} wide read as {w}");
            let near = block_streams(&c, EYE).iter().map(|w| w.distance).fold(f32::MAX, f32::min);
            assert!(near < 6.5, "its bank 4 blocks off read at {near}");
        }
        // (a river across the diagonal: no wider than it is)
        let diagonal = land(80, |x, z| if (x - z).abs() <= 4 { STILL } else { DRY });
        let w = widest(&diagonal);
        assert!((6.0..=10.5).contains(&w), "a diagonal river 9 across the axes, {:.1} square to its banks, read as {w}", 9.0 / 2f32.sqrt());
        // (a pond 7 across, a lake 30 by 40, the sea: none)
        let pond = land(80, |x, z| if (x - 6) * (x - 6) + z * z <= 12 { STILL } else { DRY });
        assert!(block_streams(&pond, EYE).is_empty());
        let lake = land(80, |x, z| if (3..33).contains(&x) && (-20..20).contains(&z) { STILL } else { DRY });
        assert!(block_streams(&lake, EYE).is_empty());
        let sea = land(80, |x, _| if x > 3 { STILL } else { DRY });
        assert!(block_streams(&sea, EYE).is_empty());
        // (a spring's water spreading down a slope: a trickle)
        let spill = land(80, |x, z| if (x - 6).abs() + z.abs() <= 5 { RUNNING } else { DRY });
        assert!(!block_streams(&spill, EYE).is_empty() && widest(&spill) <= 2.0);
        // (what isn't read yet stops the water: a river not taken for a lake at the edge)
        let edge = land(80, |x, z| if z > 30 { UNKNOWN } else if (4..10).contains(&x) { STILL } else { DRY });
        assert!((widest(&edge) - 6.0).abs() < 0.6);
    }
}
