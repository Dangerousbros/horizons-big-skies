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

// ---- underground, for the sound: the land's own rock over the head, far enough in from the sky -----------------------

/// How many blocks of the land's own rock or soil, straight up over the head, make a cave's roof (James, RC2: "a
/// certain amount of stone above the player"). One or two is a house dug into a bank, or a ledge.
pub const THICK: u32 = 4;

/// Whether a block is the land's own (natural rock or soil: stone, deepslate, dirt, sand, ores, ice and the like),
/// rather than built (planks, glass, bricks, anything polished or cut) or growing (leaves, logs). Only the land's own
/// roofs a cave: a house's roof, a tree's crown, a glass dome never do.
pub fn natural(name: &str) -> bool {
    let path = name.rsplit(':').next().unwrap_or(name);
    // (the land's, unless it is cut, polished or laid: "stone" is in stone_bricks, "mud" in packed_mud)
    const BUILT: [&str; 27] = [
        "brick", "polished", "slab", "stairs", "_wall", "smooth_stone", "smooth_sandstone", "smooth_red_sandstone",
        "smooth_quartz", "cut_", "chiseled", "tiles", "planks", "glass", "concrete", "wool", "pillar", "lamp", "door",
        "fence", "packed_mud", "redstone_block", "lodestone", "stonecutter", "grindstone", "button", "pressure_plate",
    ];
    const LAND: [&str; 33] = [
        "stone", "deepslate", "_ore", "terracotta", "dirt", "clay", "gravel", "sand", "tuff", "calcite", "granite",
        "diorite", "andesite", "netherrack", "basalt", "ice", "snow", "mud", "moss_block", "amethyst", "obsidian",
        "magma_block", "grass_block", "podzol", "mycelium", "nylium", "soul_soil", "bedrock", "raw_", "sculk",
        "infested", "glowstone", "dripstone",
    ];
    LAND.iter().any(|l| path.contains(l)) && !BUILT.iter().any(|b| path.contains(b))
}

/// One ray straight up from round the head: how much it roofs a cave, 0 to 1. `first_natural`: the first block it
/// met that holds the sky off is the land's own (a built one is a house's roof, whatever is over it; leaves and logs
/// a tree's). `natural`: how many of the land's own blocks it met in all, the thicker the more a cave's (`THICK`).
pub fn ray_cover(first_natural: bool, natural: u32) -> f32 {
    if !first_natural {
        return 0.0;
    }
    ((natural as f32 - 1.0) / (THICK - 1) as f32).clamp(0.0, 1.0)
}

/// How much a place is someone's house rather than a cave (0 to 1), from `built` (the share of the walls, floor and
/// roof round the head that are built: planks, glass, a door, a chest; not the land's own) and `from_open` (how far
/// in from the open it is, `from_open`). James, RC2: no cave's sound "inside a house carved into a mountain". Near
/// the open only: a mineshaft's or a dungeon's walls are built too, but far under the land they are a cave's.
pub fn house(built: f32, from_open: f64) -> f32 {
    smoothstep(0.1, 0.3, built) * (1.0 - smoothstep(12.0, 20.0, from_open as f32))
}

/// Underground for the sound, from `sky` (`cave`: how little sky the head sees over the land round it), `cover`
/// (the rays' `ray_cover`, weighed: how much of the land's own rock is over it) and `house` (`house`): `(under,
/// enclosed)`. Under needs thick rock of the land's own over the head, the sky far off, and no house round it: so
/// under trees, in a house, in a house dug into a hillside, the head is on the surface. A skylight or a pit's foot
/// leaves most rays roofed, so a cave by one is still a cave (RC4). Enclosed (the cave's own sound, its echo, its
/// drips) is the rock over the head, as far in under the land as it is, and never a house's.
pub fn underground(sky: f32, cover: f32, house: f32) -> (f32, f32) {
    let home = 1.0 - house;
    let under = sky * smoothstep(0.3, 0.7, cover) * home;
    let enclosed = (cover * smoothstep(0.0, 0.5, sky) * home).max(under);
    (under, enclosed)
}

/// How far in `at` is from the open (blocks, up to `REACH`): along the ways round it, the nearest place where the
/// land (`top`, as `cave`'s) stands no higher than the head, so the head's height there is out under the sky: a
/// cave's mouth, a dug house's door, a pit's floor. Its own column isn't counted.
pub fn from_open(top: &dyn Fn(i32, i32) -> Option<f32>, at: [f64; 3]) -> f64 {
    let mut near = REACH;
    for w in 0..WAYS {
        let a = (w as f64 + 0.3) * std::f64::consts::TAU / WAYS as f64;
        let (dx, dz) = (a.cos(), a.sin());
        for d in STEPS.iter().copied().take_while(|d| *d < near) {
            let open = top((at[0] + dx * d).floor() as i32, (at[2] + dz * d).floor() as i32).is_none_or(|h| f64::from(h) <= at[1] + 1.0);
            if open {
                near = d;
                break;
            }
        }
    }
    near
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
    fn only_the_lands_own_rock_roofs_a_cave() {
        for n in ["minecraft:stone", "deepslate", "tuff", "dirt", "coarse_dirt", "sandstone", "yellow_terracotta", "iron_ore",
            "deepslate_redstone_ore", "packed_ice", "basalt", "smooth_basalt", "cobblestone", "gravel", "moss_block",
            "amethyst_block", "netherrack", "pointed_dripstone", "grass_block", "mud", "calcite"]
        {
            assert!(natural(n), "{n}");
        }
        for n in ["oak_planks", "glass", "white_stained_glass", "stone_bricks", "polished_andesite", "stone_slab",
            "cobblestone_wall", "smooth_stone", "cut_sandstone", "chiseled_deepslate", "deepslate_tiles", "packed_mud",
            "mud_bricks", "redstone_block", "oak_log", "oak_leaves", "white_wool", "white_concrete", "cut_copper",
            "waxed_copper_block", "spruce_door", "quartz_pillar"]
        {
            assert!(!natural(n), "{n}");
        }
        // (a built roof is a house's, whatever is over it; the land's own, the thicker the more a cave's)
        assert_eq!(ray_cover(false, 30), 0.0);
        assert_eq!(ray_cover(true, 1), 0.0);
        assert!(ray_cover(true, 2) < 0.5);
        assert_eq!(ray_cover(true, THICK), 1.0);
    }

    #[test]
    fn under_trees_or_a_roof_is_no_cave() {
        // James, RC2: "Standing under trees counts as being inside a cave ... so it doesnt play inside a house carved
        // into a mountain". The rays up meet leaves, or a roof built first: no cover, however little sky is seen
        for sky in [0.0, 0.5, 1.0] {
            assert_eq!(underground(sky, 0.0, 0.0), (0.0, 0.0), "{sky}");
        }
        // with only a block or two of soil over it (a dug-out under a bank, under its turf): on the surface
        let bank = |_: i32, _: i32| Some(67.0);
        let thin = (5.0 * ray_cover(true, 2) + 6.0 * ray_cover(true, 1)) / 11.0;
        let (under, enclosed) = underground(cave(&bank, [0.5, 64.6, 0.5]), thin, 0.0);
        assert!(under < 0.05 && enclosed < 0.2, "{thin}: {under} {enclosed}");
        // a house dug into a hillside (the valley's floor at 64, the hill's top at 90), its floor, walls and door
        // built a third of what is round the head: thick rock over it, the sky seen nowhere, and on the surface
        // however far back its rooms go, up to a dozen blocks in
        let hill = |x: i32, _: i32| Some(if x < 0 { 64.0 } else { 90.0 });
        for x in [1.5, 3.5, 6.5, 10.5] {
            let p = [x, 64.6, 0.5];
            let (under, enclosed) = underground(cave(&hill, p), 1.0, house(0.35, from_open(&hill, p)));
            assert!(under < 0.1 && enclosed < 0.1, "{x}: {under} {enclosed}");
        }
        // (a mineshaft far under the land is built too, but a cave's)
        let (under, _) = underground(1.0, 1.0, house(0.6, REACH));
        assert_eq!(under, 1.0);
    }

    #[test]
    fn under_thick_rock_a_cave_is_a_cave() {
        // a chamber twelve under the land: in a cave
        let chamber = |_: i32, _: i32| Some(76.0);
        let p = [0.5, 61.9, 0.5];
        assert_eq!(underground(cave(&chamber, p), 1.0, house(0.0, from_open(&chamber, p))), (1.0, 1.0));
        // by a skylight (its middle ray, three of the eleven weights, open to the sky) or at a shaft's foot: still
        let pit = ground(|x, z| (-1..=1).contains(&x) && (-3..=0).contains(&z), 76.0, 63.0);
        let (under, _) = underground(cave(&pit, [0.5, 63.0, 0.5]), 8.0 / 11.0, 0.0);
        assert_eq!(under, 1.0);
        // two blocks into a cave's mouth on a hillside, its walls the land's own (RC4): in it
        let hill = |x: i32, _: i32| Some(if x < 0 { 64.0 } else { 100.0 });
        for x in [2.5, 12.5, 30.5] {
            let p = [x, 64.6, 0.5];
            assert_eq!(underground(cave(&hill, p), 1.0, house(0.05, from_open(&hill, p))), (1.0, 1.0), "{x}");
        }
        // from the open: the hill's face in front
        assert_eq!(from_open(&hill, [3.5, 64.6, 0.5]), 4.0);
        assert_eq!(from_open(&|_, _| Some(100.0), [3.5, 64.6, 0.5]), REACH);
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
