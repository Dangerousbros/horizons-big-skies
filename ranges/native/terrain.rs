// Ranges' terrain inside Horizon's world generator (horizon-world), with no change to the game's code or data:
//
// - A world is a Continents world when its overworld's generator names the noise settings `ranges:continents`
//   (world_gen_settings, written so by `new_world` when Ranges makes new worlds Continents). Those settings are a
//   copy of vanilla's own overworld settings whose functions are Ranges' (`ranges:continents/...`), added as the game
//   reads its worldgen data (`bundle`); as a Continents world's generator is built, `begin` notes its seed.
// - Each of those is made (`bundle`, `definition`) from vanilla's function of the same name, reshaped, or from
//   the Continents map (horizon_core::ranges_continents): the ground's height and the five climate values, so
//   vanilla's own biomes, caves, ores, structures and surface follow the map; the river channels cut into the
//   final density; their water's level.
// - `{"type": "ranges:continents", "field": F}` decodes (`decode`) to a sampler of the map, bound into the graph.
//
// Vanilla's data is read from the game's own prepared copy as it loads; nothing of it is in the mod.
use horizon_core::density::{DensitySampler, Interval, SampleError, SamplerContext};
use horizon_core::{
    geometry::Axis,
    noise::{DensityError, DensityVolume},
};
use horizon_core::ranges_continents::{self as continents, World, surface};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The noise settings a Continents world's overworld names, and the prefix of its functions.
pub const SETTINGS: &str = "ranges:continents";
const OVERWORLD: &str = "minecraft:overworld";
const PREFIX: &str = "ranges:continents/";
const VANILLA: &str = "minecraft:overworld/";
/// The density type that reads the map.
const TYPE: &str = "ranges:continents";
/// Vanilla's jagged peaks, times this: the map has its own mountains; these are their crags.
const JAGGED: f64 = 0.4;
/// The terrain's top slide, from vanilla's 240..256 to this, so the highest summits round off under the build limit.
const TOP_SLIDE: (i64, i64) = (264, 316);

thread_local! {
    /// The seed of the Continents world whose generator this thread is building (`begin`), for `decode`.
    static BUILDING: Cell<Option<i64>> = const { Cell::new(None) };
    /// This thread's answer to `continents_world` for the last seed it asked about, and `EPOCH` then.
    static KNOWN: RefCell<Option<(i64, usize, Option<Arc<World>>)>> = const { RefCell::new(None) };
}
/// The Continents worlds built so far, by seed, with their saved level stem (for the glue's water, which runs on the
/// server's thread, the generation-time water, and the far decoration's own generator).
/// (A stem is kept for the game's life: one small JSON object a Continents world opened.)
static WORLDS: Mutex<Vec<(i64, &'static Value)>> = Mutex::new(Vec::new());
/// Bumped whenever `WORLDS` changes, so the threads' `KNOWN` answers are asked again.
static EPOCH: AtomicUsize = AtomicUsize::new(0);

/// Whether the world with this seed is a Continents world this game has built a generator for.
///
/// Known caveat: worlds are told apart by seed only. A vanilla world opened after a Continents world with the same
/// seed, in the same game, counts as a Continents world until its own overworld generator is built from its saved
/// stem (`begin` forgets the seed then); a data pack's own overworld never passes a stem, so it isn't told apart.
pub fn is_continents(seed: i64) -> bool {
    WORLDS.lock().is_ok_and(|w| w.iter().any(|(s, _)| *s == seed))
}

/// The map of the Continents world with this seed, or None; cheap on a hot path (a thread-local answer, asked again
/// only when the set of Continents worlds changes).
pub fn continents_world(seed: i64) -> Option<Arc<World>> {
    let epoch = EPOCH.load(Ordering::Acquire);
    KNOWN.with_borrow_mut(|known| match known {
        Some((s, e, world)) if *s == seed && *e == epoch => world.clone(),
        _ => {
            let world = is_continents(seed).then(|| continents::world(seed));
            *known = Some((seed, epoch, world.clone()));
            world
        }
    })
}

/// The saved level stem of the Continents world with this seed, if `dimension` is its overworld: what the far
/// decoration's generator is built from in place of vanilla's (the MODIFY_ARG on `OverworldGenerator::build`, which
/// `for_dimension` calls).
pub fn saved_stem(seed: i64, dimension: &str) -> Option<&'static Value> {
    if dimension != OVERWORLD {
        return None;
    }
    WORLDS.lock().ok()?.iter().find(|(s, _)| *s == seed).map(|(_, stem)| *stem)
}

/// What kind of world Ranges makes a new world of the Default type: `continents` or `vanilla`, from the environment
/// (`RANGES_NEW_WORLDS`), else the game home's ranges.txt (`new_worlds=...`), else vanilla.
pub fn new_worlds(home: Option<&std::path::Path>) -> String {
    if let Ok(v) = std::env::var("RANGES_NEW_WORLDS")
        && !v.trim().is_empty()
    {
        return v.trim().to_owned();
    }
    home.and_then(|h| std::fs::read_to_string(h.join("ranges.txt")).ok())
        .and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("new_worlds=").map(|v| v.trim().to_owned())))
        .unwrap_or_else(|| "vanilla".into())
}

/// Whether a new world of the Default type made in this game home is a Continents world (the MODIFY_VARIABLE on
/// `overworld` in `save::write_world_gen_settings_with` names it so).
pub fn new_worlds_continents(home: Option<&std::path::Path>) -> bool {
    let on = new_worlds(home) == "continents";
    if on {
        log::info!("Ranges: making a Continents world");
    }
    on
}

/// The RETURN on `overrides::WorldgenOverrides::apply`, as the game reads its worldgen data: the noise settings
/// (`bundle` "settings") get Ranges' own, `ranges:continents`, a copy of vanilla's overworld settings whose
/// functions are Ranges' (`ranges:continents/...`), and the density functions (`densities`) get those functions,
/// made from vanilla's of the same name (`definition`). The game builds every world's density registry from these,
/// so in a world that isn't a Continents world they are there unused, reading 0.
pub fn bundle(bundle: &str, mut base: BTreeMap<String, String>) -> BTreeMap<String, String> {
    match bundle {
        "settings" => {
            if let Some(vanilla) = base.get("minecraft:overworld")
                && !base.contains_key(SETTINGS)
            {
                let mut ours: Value = match serde_json::from_str(&rename(vanilla)) {
                    Ok(v) => v,
                    Err(e) => {
                        log::warn!("Ranges: couldn't read vanilla's overworld settings: {e}");
                        return base;
                    }
                };
                // the ground's material by Ranges' rule (`rules`), which runs vanilla's after its own
                ours["material_rule"] = SETTINGS.into();
                base.insert(SETTINGS.to_owned(), ours.to_string());
            }
        }
        "densities" => {
            let mut keys: Vec<String> =
                base.keys().filter_map(|k| k.strip_prefix(VANILLA)).map(str::to_owned).collect();
            keys.extend(EXTRA.iter().map(|k| (*k).to_owned()));
            let mut made = Vec::new();
            for key in keys {
                let name = format!("{PREFIX}{key}");
                if base.contains_key(&name) {
                    continue;
                }
                match definition(&name, |n| base.get(n).cloned()) {
                    Some(json) => made.push((name, json)),
                    None => log::warn!("Ranges: couldn't make {name}"),
                }
            }
            base.extend(made);
        }
        "noises" => {
            // the map's surface fields, as noises the rule reads (`continents::surface`; the hook on
            // NoiseStack::get3 knows them by their octave and amplitude)
            for (id, name) in surface::FIELDS.iter().enumerate() {
                let noise = json!({
                    "base_octave": surface::FIELD_OCTAVE + id as i32,
                    "base_amplitude": surface::MARK,
                    "normalize": false,
                });
                base.entry(format!("{PREFIX}{name}")).or_insert_with(|| noise.to_string());
            }
        }
        "biomes" => {
            for (vanilla, ours) in CLONES {
                if base.contains_key(*ours) {
                    continue;
                }
                match base.get(*vanilla).and_then(|v| clone_biome(ours, v)) {
                    Some(json) => {
                        base.insert((*ours).to_owned(), json);
                    }
                    None => log::warn!("Ranges: couldn't make {ours} from {vanilla}"),
                }
            }
        }
        "placed_features" => {
            for (name, json) in placed_features() {
                base.entry(name.to_owned()).or_insert_with(|| json.to_string());
            }
        }
        // a clone is a member of every tag its vanilla biome is
        "biome_tags" => {
            for text in base.values_mut() {
                let Ok(mut v) = serde_json::from_str::<Value>(text) else { continue };
                let Some(values) = v.get_mut("values").and_then(Value::as_array_mut) else { continue };
                let mut added = Vec::new();
                for (vanilla, ours) in CLONES {
                    if values.iter().any(|m| m.as_str() == Some(*vanilla)) && !values.iter().any(|m| m.as_str() == Some(*ours)) {
                        added.push(Value::from(*ours));
                    }
                }
                if !added.is_empty() {
                    values.extend(added);
                    *text = v.to_string();
                }
            }
        }
        "conditions" => clones_in_biome_lists(&mut base),
        "rules" => {
            clones_in_biome_lists(&mut base);
            if let Some(vanilla) = base.get(VANILLA_RULE)
                && !base.contains_key(SETTINGS)
            {
                match rule(vanilla) {
                    Some(ours) => {
                        base.insert(SETTINGS.to_owned(), ours);
                        base.insert(format!("{PREFIX}surface"), surface_rule().to_string());
                    }
                    None => log::warn!("Ranges: vanilla's overworld rule has no surface step; Ranges' rock and snow are off"),
                }
            }
        }
        _ => {}
    }
    base
}

/// The biomes a Continents world has in place of vanilla's: copies under Ranges' names (the same climate, colours,
/// sounds, mobs, carvers and tags) whose decoration Ranges adds to. A vanilla world never names them, so it stays
/// vanilla; in a Continents world's biome source (`biome_source`) every vanilla one here is swapped for its copy.
pub const CLONES: &[(&str, &str)] = &[
    ("minecraft:forest", "ranges:forest"),
    ("minecraft:flower_forest", "ranges:flower_forest"),
    ("minecraft:old_growth_birch_forest", "ranges:old_growth_birch_forest"),
    ("minecraft:meadow", "ranges:meadow"),
];
/// The decoration step vegetation is placed in (vanilla's `VEGETAL_DECORATION`).
const VEGETAL: usize = 9;

/// Ranges' placed features, added to its biomes' vegetation. Each comes in clumps where the biome-info noise is
/// high (`noise_threshold_count`), so a forest has groves of them rather than single trees everywhere.
fn placed_features() -> Vec<(&'static str, Value)> {
    let grove = |feature: &str, sapling: &str, level: f64, count: u32| {
        json!({"feature": feature, "placement": [
            {"type": "minecraft:noise_threshold_count", "noise_level": level, "below_noise": 0, "above_noise": count},
            {"type": "minecraft:in_square"},
            {"type": "minecraft:surface_water_depth_filter", "max_water_depth": 0},
            {"type": "minecraft:heightmap", "heightmap": "OCEAN_FLOOR"},
            {"type": "minecraft:biome"},
            {"type": "minecraft:block_predicate_filter",
                "predicate": {"type": "minecraft:would_survive", "state": sapling}},
        ]})
    };
    vec![
        // cherry trees (with bees now and then) in groves among the forest
        ("ranges:cherry_grove", grove("minecraft:cherry_bees_005", "minecraft:cherry_sapling", 0.5, 2)),
        // a few lone cherries over a meadow
        ("ranges:cherry_meadow", grove("minecraft:cherry_bees_005", "minecraft:cherry_sapling", 0.6, 1)),
        // stands of spruce among broadleaf trees
        ("ranges:spruce_stand", grove("minecraft:spruce", "minecraft:spruce_sapling", 0.3, 3)),
    ]
}

/// The features each of Ranges' biomes adds to its vegetation.
fn added_features(biome: &str) -> &'static [&'static str] {
    match biome {
        "ranges:forest" => &["ranges:cherry_grove", "ranges:spruce_stand"],
        "ranges:flower_forest" => &["ranges:cherry_grove", "ranges:spruce_stand"],
        "ranges:old_growth_birch_forest" => &["ranges:spruce_stand"],
        "ranges:meadow" => &["ranges:cherry_meadow"],
        _ => &[],
    }
}

/// A copy of a vanilla biome as Ranges' `ours`, with Ranges' features added to its vegetation.
fn clone_biome(ours: &str, vanilla: &str) -> Option<String> {
    let mut v: Value = serde_json::from_str(vanilla).ok()?;
    let steps = v.get_mut("features")?.as_array_mut()?;
    while steps.len() <= VEGETAL {
        steps.push(json!([]));
    }
    let step = steps[VEGETAL].as_array_mut()?;
    step.extend(added_features(ours).iter().map(|f| Value::from(*f)));
    Some(v.to_string())
}

/// The vanilla biome's copy, if Ranges has one.
pub fn clone_of(biome: &str) -> Option<&'static str> {
    CLONES.iter().find(|(v, _)| *v == biome).map(|(_, ours)| *ours)
}

/// Wherever a material rule or condition names a vanilla biome Ranges copies (`biome_is`), it names the copy too, so
/// the copy's ground is the same.
fn clones_in_biome_lists(base: &mut BTreeMap<String, String>) {
    for text in base.values_mut() {
        if !CLONES.iter().any(|(v, _)| text.contains(v)) {
            continue;
        }
        let Ok(mut v) = serde_json::from_str::<Value>(text) else { continue };
        let mut changed = false;
        walk(&mut v, &mut |o| {
            let Some(list) = o.get_mut("biome_is") else { return };
            if let Some(one) = list.as_str().map(str::to_owned)
                && let Some(name) = clone_of(&one)
            {
                *list = json!([one, name]);
                changed = true;
            } else if let Some(names) = list.as_array_mut() {
                let add: Vec<Value> = names.iter().filter_map(|n| n.as_str().and_then(clone_of)).map(Value::from).collect();
                changed |= !add.is_empty();
                names.extend(add);
            }
        });
        if changed {
            *text = v.to_string();
        }
    }
}

/// Whether this thread is building a Continents world's generator (since `begin`): its biome source gets Ranges'
/// biomes, and its decoration is planned apart from vanilla's.
pub fn building() -> bool {
    BUILDING.with(Cell::get).is_some()
}

/// Vanilla's overworld material rule (the bundle `rules`), whose surface step Ranges' runs before.
const VANILLA_RULE: &str = "minecraft:overworld";
const VANILLA_SURFACE: &str = "minecraft:overworld/surface";

/// Ranges' overworld material rule: vanilla's, with Ranges' surface (`ranges:continents/surface`) run first where
/// vanilla runs its surface.
fn rule(vanilla: &str) -> Option<String> {
    let mut v: Value = serde_json::from_str(vanilla).ok()?;
    let mut found = 0;
    walk(&mut v, &mut |o| {
        if o.get("then_run").and_then(Value::as_str) == Some(VANILLA_SURFACE) {
            o.insert(
                "then_run".into(),
                json!({"type": "minecraft:sequence", "sequence": [format!("{PREFIX}surface"), VANILLA_SURFACE]}),
            );
            found += 1;
        }
    });
    (found > 0).then(|| v.to_string())
}

/// Ranges' surface: banded rock where the ground is steep, snow above the snow line where it isn't.
fn surface_rule() -> Value {
    let noise = |field: &str, min: f64, max: f64, three: bool| {
        json!({"type": "minecraft:noise_threshold", "noise": format!("{PREFIX}{field}"),
            "min_threshold": min, "max_threshold": max, "is_3d": three})
    };
    let block = |name: &str| json!({"type": "minecraft:block", "result_state": name});
    let when = |cond: Value, then: Value| json!({"type": "minecraft:condition", "if_true": cond, "then_run": then});
    let beds: Vec<Value> = surface::ROCKS
        .iter()
        .enumerate()
        .map(|(k, rock)| when(noise("strata", k as f64 - 0.5, k as f64 + 0.5, true), block(rock)))
        .chain([block("minecraft:stone")])
        .collect();
    // the strata rock in its beds, for a river's stone bed as well as a steep face
    let strata = json!({"type": "minecraft:sequence", "sequence": beds.clone()});
    // the rock of a steep face, in its beds, through the outer blocks of the ground (so a face shows them
    // whichever way it is cut), and over the top of the face as well
    let outer = json!({"type": "minecraft:stone_depth", "offset": 24, "add_surface_depth": false,
        "secondary_depth_range": 0, "surface_type": "floor"});
    let rock = when(outer, when(noise("slope", surface::STEEP, f64::MAX, false),
        json!({"type": "minecraft:sequence", "sequence": beds})));
    // moss and turf on top of a sea arch (and its headland about it), above the sea; gravel, sand, clay, mud or stone
    // on the bed of map water and in a dry wash (surface.rs chooses)
    let bed = |b: &str| {
        when(json!({"type": "minecraft:stone_depth", "offset": 1, "add_surface_depth": false,
            "secondary_depth_range": 0, "surface_type": "floor"}), block(b))
    };
    let open_top = |b: &str| {
        let top = json!({"type": "minecraft:stone_depth", "offset": 0, "add_surface_depth": false,
            "secondary_depth_range": 0, "surface_type": "floor"});
        when(top, when("minecraft:not_underwater".into(), block(b)))
    };
    let cover = json!({"type": "minecraft:sequence", "sequence": [
        when(noise("cover", 0.5, 1.5, false), open_top("minecraft:moss_block")),
        when(noise("cover", 1.5, 2.5, false), open_top("minecraft:grass_block")),
        when(noise("cover", 2.5, 3.5, false), bed("minecraft:gravel")),
        when(noise("cover", 3.5, 4.5, false), bed("minecraft:sand")),
        when(noise("cover", 4.5, 5.5, false), bed("minecraft:clay")),
        when(noise("cover", 5.5, 6.5, false), bed("minecraft:mud")),
        // a stream's stone bed (steep reaches, below a fall): the strata's rock
        when(noise("cover", 6.5, 7.5, false), when(json!({"type": "minecraft:stone_depth", "offset": 1,
            "add_surface_depth": false, "secondary_depth_range": 0, "surface_type": "floor"}), strata)),
        when(noise("cover", 7.5, 8.5, false), bed("minecraft:dirt")),
        when(noise("cover", 8.5, 9.5, false), bed("minecraft:coarse_dirt")),
    ]});
    // snow on the ground (not under water) above the snow line
    let snow = when("minecraft:under_floor".into(), when(noise("snow", 0.0, f64::MAX, true),
        when("minecraft:not_underwater".into(), block("minecraft:snow_block"))));
    json!({"type": "minecraft:sequence", "sequence": [cover, rock, snow]})
}

/// Ranges' functions with no vanilla function of the same name.
const EXTRA: &[&str] = &["jaggedness_base", "terrain", "water_level", "water_bottom", "current_x", "current_z"];

/// The HEAD on `OverworldGenerator::for_world_with_settings`: whether the generator about to be built is a
/// Continents world's overworld (its stem names Ranges' noise settings), noted for `decode` with its seed.
pub fn begin(seed: i64, dimension: &str, stem: Option<&Value>) {
    let ours = dimension == OVERWORLD && stem.is_some_and(|s| s["generator"]["settings"].as_str() == Some(SETTINGS));
    BUILDING.with(|b| b.set(ours.then_some(seed)));
    if let Ok(mut w) = WORLDS.lock() {
        let had = w.iter().position(|(s, _)| *s == seed);
        let changed = match (ours, had, stem) {
            (true, None, Some(stem)) => {
                w.push((seed, Box::leak(Box::new(stem.clone()))));
                true
            }
            // a world's own overworld stem that isn't Ranges': a vanilla world with a Continents world's seed (an
            // overworld built with no stem, like vanilla's far decoration before Ranges' fix, says nothing)
            (false, Some(i), Some(_)) if dimension == OVERWORLD => {
                w.remove(i);
                log::info!("Ranges: seed {seed} is a vanilla world's now");
                true
            }
            _ => false,
        };
        if changed {
            EPOCH.fetch_add(1, Ordering::AcqRel);
        }
    }
    if ours {
        continents::surface::set_current(seed);
        log::info!("Ranges: building a Continents world (seed {seed})");
    }
}

// ---- the map's water, placed as the terrain is generated -------------------------------------------------------
//
// The map's streams stand above the sea, where vanilla's aquifers put no water. Horizon's aquifers
// (`NoiseBasedAquifer`, `DisabledAquifer`) and the generator (`Pipeline<R>`) are generic, which horizon-mixins can't
// target, and the fluid picker they ask (`<GlobalFluidPicker as FluidPicker>::compute`) is handed only y (its
// parameter is `[_, y, _]`), and only at the aquifer's cell centres. So the water is added where it can be reached:
// - each chunk as the generator finishes its terrain (RETURN on `GeneratorWorker::generate_proto`: noise, aquifers,
//   surface and carvers done, decoration not yet, so no plant grows in the river's bed), and
// - each far column the client draws from the generator's direct far sampling (`lod_grid`), as the client makes it
//   (cancellable HEAD on `VanillaLodSampler::preview_column`: `far_water` below). `native_generate::far_column`,
//   where the sample and its runs are made, can't be hooked (no HEAD reaches its `spans`, and an OVERWRITE refuses
//   its closures). The far tiles the far decoration fills from whole chunks come from `generate_proto`.

/// How deep the map's water fills at most, from its level down.
pub const DEEPEST: i32 = 64;

/// The water a map column holds: the highest and lowest y of its blocks of water, or None where it is dry.
pub fn water_span(c: &continents::Column) -> Option<(i32, i32)> {
    if c.water <= continents::DRY || c.water <= c.bottom {
        return None;
    }
    // blocks y < level are water, down to the bottom
    let top = c.water.ceil() as i32 - 1;
    let bottom = (c.bottom.floor() as i32).max(top - DEEPEST);
    (bottom <= top).then_some((top, bottom))
}

/// How many blocks over a stream's water are cleared (the density's ground can stand a little over it, being
/// interpolated on a lattice coarser than a stream is wide).
const CLEAR_OVER: i32 = 2;

/// The RETURN on `GeneratorWorker::generate_proto`: a Continents overworld chunk's streams cut and filled, as its
/// terrain is generated. A stream is narrower than the density's lattice, so its channel is cut here block by block:
/// water from its bottom up to its level (whatever stood there), air a couple of blocks over it; and the ground
/// beside it, where the lattice left it under the water, made up to the water's level with its own top block so the
/// water stays in its channel. Where the water's surface stands over a lower neighbour (a fall's lip), the top block
/// is marked for a fluid update, so it pours over once the chunk is in place.
pub fn fill_proto(
    (dimension, seed, flat): (&str, i64, bool),
    data: &crate::worldgen::generator::GeneratorData,
    chunk: &mut crate::worldgen::generator::ProtoChunk,
) {
    use crate::heightmap::HeightmapState;
    if flat || dimension != OVERWORLD {
        return;
    }
    let Some(world) = continents_world(seed) else { return };
    let Some(water) = data.registry().default_state("minecraft:water") else { return };
    let Some(air) = data.registry().default_state("minecraft:air") else { return };
    let pos = chunk.position();
    let (x0, z0) = (pos.x * 16, pos.z * 16);
    // the map's water round the chunk (a ring wider, for the lips and the banks)
    let mut spans = [[None; 18]; 18];
    let mut any = false;
    for (j, row) in spans.iter_mut().enumerate() {
        for (i, s) in row.iter_mut().enumerate() {
            *s = water_span(&world.cached_column(x0 + i as i32 - 1, z0 + j as i32 - 1));
            any |= s.is_some();
        }
    }
    if !any {
        return;
    }
    let (min_y, max_y) = (chunk.terrain.min_y(), chunk.terrain.min_y() + chunk.terrain.height() - 1);
    for dz in 0..16 {
        for dx in 0..16 {
            let (x, z) = (x0 + dx as i32, z0 + dz as i32);
            let near = [spans[dz][dx + 1], spans[dz + 2][dx + 1], spans[dz + 1][dx], spans[dz + 1][dx + 2]];
            let Some((top, bottom)) = spans[dz + 1][dx + 1] else {
                // dry ground beside a stream: up to the highest water beside it
                let Some(level) = near.iter().flatten().map(|&(t, _)| t).max() else { continue };
                let mut y = level.min(max_y);
                while y >= (level - 8).max(min_y) {
                    let block = chunk.terrain.block(x, y, z);
                    let state = chunk.terrain.block_properties(block);
                    if state.has_fluid() {
                        break;
                    }
                    if state.blocks_motion_in_heightmap() {
                        for up in y + 1..=level.min(max_y) {
                            let _ = chunk.terrain.set_block_worldgen(x, up, z, block);
                        }
                        break;
                    }
                    y -= 1;
                }
                continue;
            };
            // its bed, under the water: what the map chose (the strata's rock where it says bare rock)
            let under = bottom - 1;
            if (min_y..=max_y).contains(&under)
                && chunk.terrain.block_properties(chunk.terrain.block(x, under, z)).blocks_motion_in_heightmap()
                && let Some(name) = bed_block(world.cached_column(x, z).bed)
                && let Some(state) = data.registry().default_state(name)
            {
                let _ = chunk.terrain.set_block_worldgen(x, under, z, state);
            }
            let mut top_placed = false;
            for y in (bottom.max(min_y)..=top.min(max_y)).rev() {
                if chunk.terrain.set_block_worldgen(x, y, z, water).is_ok() {
                    top_placed |= y == top;
                }
            }
            for y in top + 1..=(top + CLEAR_OVER).min(max_y) {
                let state = chunk.terrain.block_properties(chunk.terrain.block(x, y, z));
                if !state.is_air() && !state.has_fluid() {
                    let _ = chunk.terrain.set_block_worldgen(x, y, z, air);
                }
            }
            let lower = |s: Option<(i32, i32)>| s.is_none_or(|(t, _)| t < top);
            if top_placed && near.into_iter().any(lower) {
                chunk.terrain.mark_postprocessing(x, top, z);
            }
        }
    }
}

/// The block of a stream's bed (`Column::bed`), None for the ground's own (bare rock, or none given).
fn bed_block(bed: u8) -> Option<&'static str> {
    Some(match bed {
        continents::GRAVEL => "minecraft:gravel",
        continents::SAND => "minecraft:sand",
        continents::CLAY => "minecraft:clay",
        continents::MUD => "minecraft:mud",
        continents::DIRT => "minecraft:dirt",
        continents::COARSE_DIRT => "minecraft:coarse_dirt",
        _ => return None,
    })
}

/// Whether the far column at x z of this world (dimension, seed, flat) has the map's water: a cheap test before
/// `far_water`.
pub fn far_wet((dimension, seed, flat): (&str, i64, bool), x: i32, z: i32) -> bool {
    !flat
        && dimension == OVERWORLD
        && continents_world(seed).is_some_and(|world| water_span(&world.cached_column(x, z)).is_some())
}

/// A far column of a Continents overworld (the cancellable HEAD on the client's `VanillaLodSampler::preview_column`)
/// gets the map's water over its ground: in its surface sample, and in its runs of blocks (descending, half-open, air
/// left out) the air between them from the water's bottom up to its level. Whether it changed anything.
pub fn far_water(
    (dimension, seed, flat): (&str, i64, bool),
    data: &crate::worldgen::generator::GeneratorData,
    [x, z]: [i32; 2],
    sample: &mut Option<crate::worldgen::generator::SurfaceSample>,
    spans: &mut Vec<(i32, i32, crate::registry::BlockStateId)>,
) -> bool {
    if flat || dimension != OVERWORLD {
        return false;
    }
    let Some(world) = continents_world(seed) else { return false };
    let Some((top, bottom)) = water_span(&world.cached_column(x, z)) else { return false };
    let Some(water) = data.registry().default_state("minecraft:water") else { return false };
    // the channel, as `fill_proto` cuts it: water in [bottom, top + 1), nothing else up to CLEAR_OVER over it
    let (lo, hi, clear) = (bottom, top + 1, top + 1 + CLEAR_OVER);
    // (whether anything changes matters: the hook makes the column again with the water, and that call's own hook
    // must find it already there and go on, or the two recurse until the stack runs out)
    let mut changed = false;
    if let Some(s) = sample.as_mut() {
        changed |= s.height > lo || s.water != Some((hi, water));
        s.height = s.height.min(lo);
        s.water = Some((hi, water));
    }
    let mut runs = Vec::with_capacity(spans.len() + 1);
    for &(a, b, state) in spans.iter() {
        if b <= lo || a >= clear {
            runs.push((a, b, state));
            continue;
        }
        if a < lo {
            runs.push((a, lo, state));
        }
        if b > clear {
            runs.push((clear, b, state));
        }
    }
    runs.push((lo, hi, water));
    runs.sort_by_key(|&(a, _, _)| std::cmp::Reverse(a));
    changed |= runs != *spans;
    *spans = runs;
    changed
}

/// Vanilla's overworld functions' names in a JSON text, as Ranges' own.
fn rename(text: &str) -> String {
    text.replace(&format!("\"{VANILLA}"), &format!("\"{PREFIX}"))
}

/// The definition of Ranges' function `name`, made from vanilla's (`vanilla`: its JSON) or from the map. None for
/// any other name.
pub fn definition(name: &str, vanilla: impl Fn(&str) -> Option<String>) -> Option<String> {
    let key = name.strip_prefix(PREFIX)?;
    let field = |f: &str| json!({"type": TYPE, "field": f});
    let cached = |f: &str| json!({"type": "minecraft:cache", "input": field(f)});
    let made = match key {
        "continents" => cached("continentalness"),
        "erosion" => cached("erosion"),
        "ridges" => cached("weirdness"),
        "temperature" => cached("temperature"),
        "vegetation" => cached("humidity"),
        "offset" => cached("offset"),
        "water_level" | "water_bottom" | "current_x" | "current_z" => field(key),
        "jaggedness" => json!({"type": "minecraft:cache", "input": {
            "type": "minecraft:mul", "left": JAGGED, "right": format!("{PREFIX}jaggedness_base")}}),
        "jaggedness_base" => serde_json::from_str(&rename(&vanilla(&format!("{VANILLA}jaggedness"))?)).ok()?,
        // the arches: the holes under them cut, their rock built (the streams are cut in `fill_proto`)
        "final_density" => json!({"type": "minecraft:max", "right": field("arch"), "left": {
            "type": "minecraft:min", "right": field("opening"), "left": format!("{PREFIX}terrain")}}),
        "terrain" => {
            let mut d: Value = serde_json::from_str(&rename(&vanilla(&format!("{VANILLA}final_density"))?)).ok()?;
            let mut moved = 0;
            walk(&mut d, &mut |o| {
                if o.get("type").and_then(Value::as_str) == Some("minecraft:gradient")
                    && o.get("from_coordinate").and_then(Value::as_i64) == Some(240)
                    && o.get("to_coordinate").and_then(Value::as_i64) == Some(256)
                {
                    o.insert("from_coordinate".into(), TOP_SLIDE.0.into());
                    o.insert("to_coordinate".into(), TOP_SLIDE.1.into());
                    moved += 1;
                }
            });
            if moved == 0 {
                log::warn!("Ranges: vanilla's final density has no 240..256 top slide; summits may be cut flat");
            }
            d
        }
        _ => serde_json::from_str(&rename(&vanilla(&format!("{VANILLA}{key}"))?)).ok()?,
    };
    Some(made.to_string())
}

fn walk(v: &mut Value, f: &mut impl FnMut(&mut serde_json::Map<String, Value>)) {
    match v {
        Value::Object(o) => {
            f(o);
            for c in o.values_mut() {
                walk(c, f);
            }
        }
        Value::Array(a) => {
            for c in a {
                walk(c, f);
            }
        }
        _ => {}
    }
}

/// The cancellable HEAD on `density::Loader::decode`: a `ranges:continents` node's sampler, its range and axes.
pub fn decode(raw: &str) -> Option<Result<(Arc<dyn DensitySampler>, Interval, u8), String>> {
    if !raw.starts_with('{') || !raw.contains(TYPE) {
        return None;
    }
    let v: Value = serde_json::from_str(raw).ok()?;
    if v.get("type").and_then(Value::as_str) != Some(TYPE) {
        return None;
    }
    let name = v.get("field").and_then(Value::as_str).unwrap_or_default();
    let Some(field) = Field::parse(name) else {
        return Some(Err(format!("unknown ranges:continents field: {name}")));
    };
    // outside a Continents world (every world's registry has Ranges' functions) the sampler reads 0
    let world = BUILDING.with(Cell::get).map(continents::world);
    let sampler = MapSampler { world, field };
    Some(Ok((Arc::new(sampler), field.range(), field.axes())))
}

/// What a `ranges:continents` node reads from the map at a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    /// The ground's height, as vanilla's overworld offset is (the ground at y = 128 + 128 * offset).
    Offset,
    Continentalness,
    Erosion,
    Weirdness,
    Temperature,
    Humidity,
    /// Where a stream's water fills: from its bottom up to under its level.
    WaterLevel,
    WaterBottom,
    /// The river's current, blocks a second east and south.
    CurrentX,
    CurrentZ,
    /// Densities: an arch's rock (solid in it), and the hole under it (air in it).
    Arch,
    Opening,
}

impl Field {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "offset" => Self::Offset,
            "continentalness" => Self::Continentalness,
            "erosion" => Self::Erosion,
            "weirdness" => Self::Weirdness,
            "temperature" => Self::Temperature,
            "humidity" => Self::Humidity,
            "water_level" => Self::WaterLevel,
            "water_bottom" => Self::WaterBottom,
            "current_x" => Self::CurrentX,
            "current_z" => Self::CurrentZ,
            "arch" => Self::Arch,
            "opening" => Self::Opening,
            _ => return None,
        })
    }
    /// The coordinates it depends on (x 1, y 2, z 4).
    fn axes(self) -> u8 {
        match self {
            Self::Arch | Self::Opening => 0b111,
            _ => 0b101,
        }
    }
    fn range(self) -> Interval {
        let (a, b) = match self {
            Self::Offset => (-1.5, 1.5),
            Self::Continentalness => (-1.2, 1.0),
            Self::Arch | Self::Opening => (-64.0, 64.0),
            Self::WaterLevel | Self::WaterBottom => (continents::DRY, 400.0),
            Self::CurrentX | Self::CurrentZ => (-16.0, 16.0),
            _ => (-1.0, 1.0),
        };
        Interval::new(a, b).unwrap_or(Interval::INFINITE)
    }
}

struct MapSampler {
    world: Option<Arc<World>>,
    field: Field,
}

impl std::fmt::Debug for MapSampler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ranges:continents({:?})", self.field)
    }
}

impl Field {
    fn column_value(self, c: continents::Column, _y: i32) -> f32 {
        match self {
            Field::Offset => ((c.ground - 128.0) / 128.0).clamp(-1.5, 1.5),
            Field::Continentalness => c.continentalness,
            Field::Erosion => c.erosion,
            Field::Weirdness => c.weirdness,
            Field::Temperature => c.temperature,
            Field::Humidity => c.humidity,
            Field::WaterLevel => c.water,
            Field::WaterBottom => c.bottom,
            Field::CurrentX => c.current[0].clamp(-16.0, 16.0),
            Field::CurrentZ => c.current[1].clamp(-16.0, 16.0),
            Field::Arch | Field::Opening => unreachable!("arch fields use site geometry"),
        }
    }
}

fn arch_value(field: Field, arch: Option<continents::arch::Arch>, x: i32, y: i32, z: i32) -> f32 {
    let Some(a) = arch else {
        return if field == Field::Arch { -64.0 } else { 64.0 };
    };
    let p = (f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5);
    let density = if field == Field::Arch { a.solid(p.0, p.1, p.2) } else { -a.opening(p.0, p.1, p.2) };
    (density / 8.0).clamp(-64.0, 64.0) as f32
}

impl DensitySampler for MapSampler {
    fn sample_value(&self, _: &mut SamplerContext, [x, y, z]: [i32; 3]) -> Result<f32, SampleError> {
        let Some(world) = &self.world else { return Ok(0.0) };
        Ok(match self.field {
            Field::Arch | Field::Opening => arch_value(self.field, continents::arch::near(world, x, z), x, y, z),
            field => field.column_value(world.cached_column(x, z), y),
        })
    }

    fn sample_volume(
        &self,
        _: &mut SamplerContext,
        buffer: &mut [f32],
        volume: DensityVolume,
    ) -> Result<(), SampleError> {
        let output = buffer.get_mut(..volume.size()).ok_or(DensityError::BufferTooShort)?;
        let Some(world) = &self.world else {
            output.fill(0.0);
            return Ok(());
        };
        let [sx, sy, _] = volume.sizes();
        // Native density buffers are Z/X/Y ordered. Hold the map column (or arch site) for the
        // entire Y span instead of asking the thread-local cache for the same value at every Y.
        for (index, out) in output.chunks_exact_mut(sy).enumerate() {
            let x = volume.block(Axis::X, index % sx).unwrap();
            let z = volume.block(Axis::Z, index / sx).unwrap();
            match self.field {
                Field::Arch | Field::Opening => {
                    let arch = continents::arch::near(world, x, z);
                    if arch.is_none() {
                        out.fill(arch_value(self.field, None, x, 0, z));
                    } else {
                        for (iy, value) in out.iter_mut().enumerate() {
                            let y = volume.block(Axis::Y, iy).unwrap();
                            *value = arch_value(self.field, arch, x, y, z);
                        }
                    }
                }
                field => {
                    let c = world.cached_column(x, z);
                    if field.axes() == 0b101 {
                        out.fill(field.column_value(c, 0));
                    } else {
                        for (iy, value) in out.iter_mut().enumerate() {
                            *value = field.column_value(c, volume.block(Axis::Y, iy).unwrap());
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
