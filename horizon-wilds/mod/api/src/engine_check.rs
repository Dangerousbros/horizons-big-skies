//! The land read against the game's own block states, loaded from prepared resources as the game loads them, and the
//! water map made from a saved world's real columns through the same path the game's chunks take (`water::Read`).
//! Ignored by default, since it needs the game's resources:
//!
//!   HORIZON_TEST_RESOURCES=<a prepared root, .local/horizon-client/26.3> cargo test ... engine_check -- --ignored
//!
//! and, for the saved columns, WILDS_SAVE_COLUMNS=<a file from tools/save_columns.py>.
use crate::{classes_of, heard_classes_of, scan, scan::class, water};
use horizon_client::{
    assets::Assets, biome::Biomes, block_sprites::parse_state, block_states::BlockStates, blocks::BlockFacts,
    light::LightTables, mesher::MeshTables, mod_api::{BlockStateId, FluidKind}, streaming::WorkerContext,
};
use std::{path::PathBuf, sync::Arc};

/// The game's block states, as `native_block_states` gives them to the mod.
/// With them, a state by its text (`water[level=3]`) as the game parses it.
fn game_states() -> (BlockStates, impl Fn(&str) -> Option<BlockStateId>) {
    let root = PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").expect("HORIZON_TEST_RESOURCES"));
    let assets = Arc::new(Assets::load(&root).unwrap());
    let render = Arc::new(assets.reload(&root).unwrap());
    let facts = BlockFacts::load(&root, assets.registry).unwrap();
    let collision = horizon_client::collisions::load(&root, assets.registry).unwrap();
    let visibility = horizon_client::models::load_visibility(&root, assets.registry).unwrap();
    let registry = assets.registry;
    let context = Arc::new(WorkerContext {
        light: Arc::new(LightTables::load(&root, assets.registry, &facts).unwrap()),
        tables: Arc::new(MeshTables::new(&assets, &render, &facts, visibility).unwrap()),
        assets,
        render,
        biomes: Arc::new(Biomes::load(&root).unwrap()),
    });
    (BlockStates::new(&facts, &collision, context, 2048), move |text: &str| parse_state(registry, text))
}

/// Saved columns (tools/save_columns.py) by the game's state ids.
struct Saved {
    origin: [i32; 2],
    side: i32,
    y0: i32,
    height: i32,
    air: u32,
    columns: Vec<Option<Vec<u32>>>,
    unknown: Vec<String>,
}

impl Saved {
    fn load(path: &str, parse: &dyn Fn(&str) -> Option<BlockStateId>) -> Self {
        let text = std::fs::read_to_string(path).unwrap();
        let mut lines = text.lines();
        let head: Vec<i32> = lines.next().unwrap().split(' ').map(|v| v.parse().unwrap()).collect();
        let count: usize = lines.next().unwrap().strip_prefix("palette ").unwrap().parse().unwrap();
        let air = parse("minecraft:air").unwrap().0;
        let mut unknown = Vec::new();
        let palette: Vec<u32> = (0..count)
            .map(|_| {
                let state = lines.next().unwrap();
                parse(state).map_or_else(
                    || {
                        unknown.push(state.to_owned());
                        air
                    },
                    |id| id.0,
                )
            })
            .collect();
        let columns = lines
            .map(|l| (l != "-").then(|| l.split(' ').map(|i| palette[i.parse::<usize>().unwrap()]).collect()))
            .collect();
        Self { origin: [head[0], head[1]], side: head[2], y0: head[3], height: head[4], air, columns, unknown }
    }

    fn column(&self, [x, z]: [i32; 2]) -> Option<&Vec<u32>> {
        let (i, j) = (x - self.origin[0], z - self.origin[1]);
        if !(0..self.side).contains(&i) || !(0..self.side).contains(&j) {
            return None;
        }
        self.columns[(j * self.side + i) as usize].as_ref()
    }
}

impl scan::World for Saved {
    fn block(&self, [x, y, z]: [i32; 3]) -> u32 {
        self.column([x, z]).and_then(|c| c.get(usize::try_from(y - self.y0).ok()?)).copied().unwrap_or(self.air)
    }
    fn biome(&self, _: [i32; 3]) -> Option<u16> {
        None
    }
    fn top(&self, column: [i32; 2]) -> i32 {
        if self.column(column).is_some() { self.y0 + self.height } else { self.y0 }
    }
    fn bottom(&self) -> i32 {
        self.y0
    }
}

#[test]
#[ignore = "requires prepared resources in HORIZON_TEST_RESOURCES"]
fn the_game_s_water_is_water_to_the_mod() {
    let (states, parse) = game_states();
    let classes = classes_of(&states);
    let id = |text: &str| parse(text).unwrap_or_else(|| panic!("{text}"));
    let class_of = |text: &str| classes[id(text).0 as usize];
    // (what the game says of water: it may collide, its collision being contextual; this is why it was solid)
    let water = states.get(id("water")).unwrap();
    assert_eq!(water.fluid.kind(), FluidKind::Water);
    assert!(water.collides, "the game now says water never collides: the classifier's special case is moot");
    assert_eq!(class_of("water"), class::WATER);
    assert_eq!(class_of("water[level=3]"), class::FLOWING);
    assert_eq!(class_of("water[level=8]"), class::FLOWING);
    assert_eq!(class_of("bubble_column"), class::WATER);
    assert_eq!(class_of("seagrass"), class::WATER);
    assert_eq!(class_of("tall_seagrass[half=upper]"), class::WATER);
    assert_eq!(class_of("kelp"), class::WATER);
    assert_eq!(class_of("kelp_plant"), class::WATER);
    // (a waterlogged block is water to the waves: the game draws its water's surface in it)
    assert_eq!(class_of("oak_stairs[waterlogged=true]"), class::WATER);
    assert_eq!(class_of("oak_fence[waterlogged=true]"), class::WATER);
    assert_eq!(class_of("oak_slab[type=bottom,waterlogged=true]"), class::WATER);
    assert_eq!(class_of("oak_stairs[waterlogged=false]"), class::SOLID);
    assert_eq!(class_of("lava"), class::LAVA);
    assert_eq!(class_of("sand"), class::GROUND + crate::habitat::Ground::Sand as u8);
    assert_eq!(class_of("short_grass"), class::PLANT);
    assert_eq!(class_of("air"), class::AIR);
    assert_eq!(class_of("cave_air"), class::AIR);
    // (no other state changed)
    let before = heard_classes_of(&states);
    let changed: Vec<String> = (0..states.len())
        .filter(|&i| before[i] != classes[i])
        .map(|i| states.get(BlockStateId(i as u32)).unwrap().name.to_string())
        .collect();
    // (and every waterlogged state, water to the waves, its own block to the sound)
    let waterlogged = |i: usize| states.get(BlockStateId(i as u32)).is_some_and(|f| f.waterlogged);
    assert!(
        (0..states.len()).filter(|&i| before[i] != classes[i]).all(|i| {
            let n = states.get(BlockStateId(i as u32)).unwrap().name.to_string();
            n == "minecraft:water" || n == "minecraft:bubble_column" || waterlogged(i)
        }),
        "{changed:?}"
    );
    println!("{} of {} states changed class, all water, bubble columns or waterlogged", changed.len(), states.len());

    let Ok(path) = std::env::var("WILDS_SAVE_COLUMNS") else {
        println!("(no WILDS_SAVE_COLUMNS: the saved columns are not read)");
        return;
    };
    let saved = Saved::load(&path, &parse);
    assert!(saved.unknown.is_empty(), "states the game doesn't know: {:?}", saved.unknown);
    let centre = [saved.origin[0] + 3 + water::SIDE as i32 / 2, saved.origin[1] + 3 + water::SIDE as i32 / 2];
    let map = |classes: &[u8]| {
        let read = water::Read::new(&saved, classes, centre);
        (water::WaterMap::build(&read, centre, [1.0, 0.0]), read.coverage())
    };
    let (old, _) = map(&before);
    let (new, coverage) = map(&classes);
    let (old, new) = (old.columns(), new.columns());
    println!("saved columns round {} {}: {coverage:?}", centre[0], centre[1]);
    println!("  before: {old:?}");
    println!("  now:    {new:?}");
    assert_eq!(coverage.read, coverage.columns);
    // (the save's own count, tools/coast_map-style: columns whose top is water, seagrass or kelp)
    let mut sea = 0;
    for z in centre[1] - 64..centre[1] + 64 {
        for x in centre[0] - 64..centre[0] + 64 {
            sea += usize::from(scan::column_at(&saved, &classes, [x, z]).is_some_and(|c| c.water));
        }
    }
    println!("  columns topped by water: {sea}");
    // (streams and rivers: water above the sea's level, as each set of classes reads it)
    let above = |classes: &[u8]| {
        let mut n = 0;
        for z in centre[1] - 64..centre[1] + 64 {
            for x in centre[0] - 64..centre[0] + 64 {
                n += usize::from(scan::column_at(&saved, classes, [x, z]).is_some_and(|c| c.water && c.ground_top > 63));
            }
        }
        n
    };
    let (streams_before, streams) = (above(&before), above(&classes));
    println!("  of them above y 63 (streams, rivers): {streams} (before: {streams_before})");
    assert!(new.still + new.running >= sea * 9 / 10, "{new:?} of {sea}");
    // (the soundscape hears the water as it did before: the scan's counts for it are the same whichever classes it
    // reads the land by)
    let mut heard = [0u32; 3];
    for cz in (saved.origin[1] >> 4) + 1..(saved.origin[1] + saved.side) >> 4 {
        for cx in (saved.origin[0] >> 4) + 1..(saved.origin[0] + saved.side) >> 4 {
            let mut biome = |_: u16, _: [i32; 2]| unreachable!("the saved columns have no biomes");
            let now = scan::scan_chunk(&saved, &classes, &before, [cx, cz], &mut biome, 7);
            let then = scan::scan_chunk(&saved, &before, &before, [cx, cz], &mut biome, 7);
            let counts = |i: &scan::ChunkInfo| (i.water_count, i.flowing_count, i.falling_count, i.water_center);
            assert_eq!(counts(&now), counts(&then), "chunk {cx} {cz}");
            heard[0] += now.water_count;
            heard[1] += now.flowing_count;
            heard[2] += now.falling_count;
        }
    }
    println!("  the water the soundscape hears (as before): {} still, {} running, {} falling", heard[0], heard[1], heard[2]);
}
