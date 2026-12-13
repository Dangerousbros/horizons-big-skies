//! How far in under the land a place is, 0 under the open sky to 1 in a cave: water there is lit by the light that is
//! there (the game's, as its picture has it), not the sky's and the sun's (water.rs's map, the shaders' `cave_now`;
//! the foam and the spray, motes.rs).

/// How far round a place the land is looked at, in blocks.
pub const REACH: f64 = 24.0;
/// How far out along each way the land is looked at: close together near, where a wall's height matters most.
const STEPS: [f64; 13] = [1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.5, 8.0, 10.0, 13.0, 16.0, 20.0, REACH];
/// How many ways round it the land is looked at.
const WAYS: usize = 12;

/// How far in under the land `at` is (a point, in blocks), 0 under the open sky to 1 in a cave. From how much of the
/// sky's light would reach a flat surface there over the land round it: along each way, the steepest the land
/// stands over it (`top(x, z)`: the height of the top of column x z's highest ground, the sky-holding block; None
/// where nothing is known of it, taken as open). Its own column isn't counted: water under a lily pad or a ledge's
/// lip is lit from round it. Trees don't count (their leaves and logs aren't ground), so a stream under a wood is
/// under the sky; a gorge open along its length is too, however deep. Down a shaft open to the sky, the less of the
/// sky it sees, the more it is in a cave: at its foot fully, half way up half.
pub fn cave(top: &dyn Fn(i32, i32) -> Option<f32>, at: [f64; 3]) -> f32 {
    let mut sky = 0.0;
    for w in 0..WAYS {
        // (turned off the block grid a little, so no way runs straight along a row of columns)
        let a = (w as f64 + 0.3) * std::f64::consts::TAU / WAYS as f64;
        let (dx, dz) = (a.cos(), a.sin());
        let mut rise = 0.0f64;
        for d in STEPS {
            if let Some(h) = top((at[0] + dx * d).floor() as i32, (at[2] + dz * d).floor() as i32) {
                rise = rise.max((f64::from(h) - at[1]) / d);
            }
            if rise > 12.0 {
                break;
            }
        }
        // (the light from the sky over a horizon standing `rise` high, on a flat surface: cos² of its angle)
        sky += 1.0 / (1.0 + rise * rise);
    }
    // (a gorge twenty deep and six wide still sees 0.14 of the sky, a shaft three wide half way down 0.07, its foot
    // 0.03: so its foot and the cave beside it are in a cave, its lip and any gorge open along its length aren't)
    let seen = (sky / WAYS as f64) as f32;
    1.0 - smoothstep(0.03, 0.12, seen)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A column's cave (at its top) and its foot's (where it falls, the foot of the fall: else the same), as the
/// shaders read them from one number (`cave_of`): each to 31 steps, the foot's times 32.
pub fn pack(top: f32, foot: f32) -> f32 {
    (top.clamp(0.0, 1.0) * 31.0).round() + 32.0 * (foot.clamp(0.0, 1.0) * 31.0).round()
}

/// A cave's pool under the land (water the map doesn't take for its own: under the rock, `water::covered_at`), its
/// cave `cave` and its block's `y`: as `pack`'s, and over 1024 its y (128 under the world's bottom and up).
pub fn pack_pool(cave: f32, y: i32) -> f32 {
    pack(cave, cave) + 1024.0 * (y + 128).max(1) as f32
}

/// A column of land with no cave's pool found under it, its cave `cave` and the y of its ground's top (`ground`: the
/// y of the air over its top block): as `pack`'s, and over 1024 its ground (512 on, so as never to be a pool's y).
/// Water far under it (a lake, a river deep in a cave) is the cave's.
pub fn pack_ground(cave: f32, ground: i32) -> f32 {
    pack(cave, cave) + 1024.0 * (512 + (ground + 128).clamp(0, 511)) as f32
}

/// `pack` or `pack_pool` undone: the top's and the foot's.
pub fn unpack(v: f32) -> (f32, f32) {
    let v = v.max(0.0) - 1024.0 * (v.max(0.0) / 1024.0 + 0.0001).floor();
    let foot = (v / 32.0 + 0.001).floor();
    ((v - 32.0 * foot) / 31.0, foot / 31.0)
}

/// `pack_pool`'s y, if it is one.
pub fn pool(v: f32) -> Option<i32> {
    let n = (v.max(0.0) / 1024.0 + 0.0001).floor() as i32;
    (n > 0 && n < 512).then_some(n - 128)
}

/// `pack_ground`'s ground, if it is one.
pub fn ground(v: f32) -> Option<i32> {
    let n = (v.max(0.0) / 1024.0 + 0.0001).floor() as i32;
    (n >= 512).then_some(n - 512 - 128)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Land at `ground` everywhere but where `open` says (there `low`), seen from `y`.
    fn ground(open: impl Fn(i32, i32) -> bool, ground: f32, low: f32) -> impl Fn(i32, i32) -> Option<f32> {
        move |x, z| Some(if open(x, z) { low } else { ground })
    }

    #[test]
    fn open_water_is_under_the_sky() {
        // a lake on a plain; a river under a cliff on one side; a river in a gorge ten deep, eight wide, open along
        // its length; a pool under a lily pad (its own column covered)
        let plain = |_: i32, _: i32| Some(63.0);
        assert_eq!(cave(&plain, [0.5, 62.9, 0.5]), 0.0);
        let cliff = |x: i32, _: i32| Some(if x < 3 { 63.0 } else { 100.0 });
        assert_eq!(cave(&cliff, [0.5, 62.9, 0.5]), 0.0);
        let gorge = ground(|x, _| (-4..4).contains(&x), 73.0, 63.0);
        assert_eq!(cave(&gorge, [0.5, 62.9, 0.5]), 0.0);
        // (and twenty deep, six wide)
        let slot = ground(|x, _| (-3..3).contains(&x), 83.0, 63.0);
        assert_eq!(cave(&slot, [0.5, 62.9, 0.5]), 0.0);
        let lily = |x: i32, z: i32| Some(if (x, z) == (0, 0) { 64.0 } else { 63.0 });
        assert_eq!(cave(&lily, [0.5, 62.9, 0.5]), 0.0);
        // nothing known round it: the open sky
        assert_eq!(cave(&|_, _| None, [0.5, 62.9, 0.5]), 0.0);
    }

    #[test]
    fn water_under_the_land_is_in_a_cave() {
        // a pool in a chamber twelve under the land; one beside a shaft three wide down to it (James's cave fall at
        // 1957 1679: a pit three wide, the land 13 over its floor)
        let chamber = |_: i32, _: i32| Some(76.0);
        assert_eq!(cave(&chamber, [0.5, 61.9, 0.5]), 1.0);
        let pit = ground(|x, z| (-1..=1).contains(&x) && (-3..=0).contains(&z), 76.0, 63.0);
        assert_eq!(cave(&pit, [0.5, 61.9, 2.5]), 1.0);
        // down the shaft: in a cave at its foot, half in one half way up, under the sky at its lip (a block or two
        // under the land)
        assert_eq!(cave(&pit, [0.5, 63.0, 0.5]), 1.0);
        assert!(cave(&pit, [0.5, 66.0, 0.5]) > 0.75);
        let half = cave(&pit, [0.5, 68.0, 0.5]);
        assert!((0.3..0.7).contains(&half), "{half}");
        assert_eq!(cave(&pit, [0.5, 74.9, 0.5]), 0.0);
    }

    #[test]
    fn a_columns_caves_pack_into_one_number() {
        for (top, foot) in [(0.0, 0.0), (1.0, 1.0), (0.0, 1.0), (1.0, 0.0), (0.4, 0.8)] {
            let (t, f) = unpack(pack(top, foot));
            assert!((t - top).abs() < 0.02 && (f - foot).abs() < 0.02, "{top} {foot}: {t} {f}");
        }
        assert_eq!(pack(0.0, 0.0), 0.0);
        assert_eq!(pool(pack(1.0, 1.0)), None);
        for y in [-64, 0, 62, 319] {
            let v = pack_ground(0.8, y);
            assert_eq!((pool(v), super::ground(v)), (None, Some(y)));
            let v = pack_pool(0.8, y);
            assert_eq!(super::ground(v), None);
            assert_eq!(pool(v), Some(y));
            let (t, f) = unpack(v);
            assert!((t - 0.8).abs() < 0.02 && (f - 0.8).abs() < 0.02, "{y}: {t} {f}");
        }
    }
}
