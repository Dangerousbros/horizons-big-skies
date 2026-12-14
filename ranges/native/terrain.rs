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
/// The factor's floor (`calm`): its value by the water and on the low coast, the distance from water (blocks) over
/// which it fades, and the ground's height over which it fades on the coast. Vanilla's factor runs from about 0.6
/// by the sea to 6 or more inland; its 3D noise moves the ground by roughly its amplitude over the factor.
const CALM: (f32, f64, f64, f64, f64) = (32.0, 6.0, 20.0, 66.0, 76.0);
/// The cover over the caves: vanilla's big caves (cheese) stay this many blocks under the map's ground. Vanilla
/// keeps them under the near-surface switch of `sloped_cheese` (1.5625), which with its factor of about 4 lies some
/// 12 blocks down; the calm factor by the water (32) would bring it up to under 2, and the caves open to the sky in
/// great pits under the banks and the low coast.
const COVER: f64 = 12.0;
/// The throat of vanilla's cave entrances: added to the near-surface regime's density (its `5 * entrances`) under
/// the map's ground, from nothing 2 blocks down (the surface itself stays as it was) to full 4 down and gone COVER
/// blocks down, so an entrance opens to the sky only
/// where its noise is strongest: a narrow mouth on a hillside or in a hollow, not a broad shaft out of the flat.
const THROAT: f64 = 1.0;
/// More throat on gentle ground: THROAT_FLAT.0 more where the map's slope is under THROAT_FLAT.1.0, fading out by
/// THROAT_FLAT.1.1. An entrance on the flat (a plain's, whose ground is lowered toward vanilla's caves) is a shaft out
/// of open ground; on a slope it is a mouth in the hillside.
const THROAT_FLAT: (f64, (f64, f64)) = (1.0, (0.1, 0.4));
/// The throat fades out by the water (to_water 2..6), where the cover alone keeps the caves shut: across the
/// engine's 4-block cells a bank's throat would otherwise spill a block-thick lid over the stream beside it.
const THROAT_FADE: (f64, f64) = (2.0, 6.0);
/// How much a volcano's cone adds to the throat (fully in its cone): vanilla's entrances shut there.
const VOLCANO_THROAT: f64 = 6.0;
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

/// What kind of world Ranges makes a new world of the Default type: `continents` while the mod is on (`on`: the
/// create screen's World Type list is the game's own and takes no entry from a mod, so the Default type is Ranges' own
/// then; Superflat, Large Biomes, Amplified and Single Biome stay vanilla's), `vanilla` when it is off. The environment's
/// `RANGES_NEW_WORLDS=vanilla` turns it off for a test run. Nothing else does: a `new_worlds=vanilla` left in an old
/// ranges.txt is not read.
pub fn new_worlds(on: bool) -> &'static str {
    let off = !on || std::env::var("RANGES_NEW_WORLDS").is_ok_and(|v| v.trim() == "vanilla");
    if off { "vanilla" } else { "continents" }
}

/// Whether a new world of the Default type is a Continents world (the MODIFY_VARIABLE on `overworld` in
/// `save::write_world_gen_settings_with` names it so), given whether Ranges is on.
pub fn new_worlds_continents(on: bool) -> bool {
    let continents = new_worlds(on) == "continents";
    if continents {
        log::info!("Ranges: making a Continents world");
    }
    continents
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
            for def in biome_defs() {
                if base.contains_key(def.name) {
                    continue;
                }
                match base.get(&def.copy_of).and_then(|v| def.make(v)) {
                    Some(json) => {
                        base.insert(def.name.to_owned(), json);
                    }
                    None => log::warn!("Ranges: couldn't make {} from {}", def.name, def.copy_of),
                }
            }
        }
        // Ranges' configured and placed features (native/worldgen/feature, placed_feature): only Ranges' biomes name
        // them, so in a vanilla world they are there unused
        "features" | "placed_features" => {
            let kind = if bundle == "features" { "feature" } else { "placed_feature" };
            for (k, name, json) in WORLDGEN {
                if *k == kind {
                    base.entry((*name).to_owned()).or_insert_with(|| (*json).to_owned());
                }
            }
            // vanilla's tree features, copied under Ranges' names for the stands' rule (ecology `Rule::Stock`)
            if kind == "placed_feature" {
                for vanilla in continents::trees::STOCK {
                    if let Some(json) = base.get(*vanilla).cloned() {
                        base.entry(stock_name(vanilla)).or_insert(json);
                    }
                }
            }
        }
        // a copy is a member of every tag its vanilla biome is
        "biome_tags" => {
            for text in base.values_mut() {
                let Ok(mut v) = serde_json::from_str::<Value>(text) else { continue };
                let Some(values) = v.get_mut("values").and_then(Value::as_array_mut) else { continue };
                let mut added = Vec::new();
                for def in biome_defs() {
                    let (vanilla, ours) = (def.copy_of.as_str(), def.name);
                    if values.iter().any(|m| m.as_str() == Some(vanilla)) && !values.iter().any(|m| m.as_str() == Some(ours)) {
                        added.push(Value::from(ours));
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

// ---- Ranges' biomes and features ----------------------------------------------------------------------------------
//
// Data in native/worldgen (build_native.py joins it in below as `WORLDGEN`):
// - feature/NAME.json, placed_feature/NAME.json: configured and placed features, as ranges:NAME (vanilla's formats);
// - biome/NAME.json: a biome ranges:NAME, a copy of a vanilla biome (`copy_of`: the same climate, colours, sounds,
//   mobs, carvers and tags) with placed features added to its decoration steps (`prepend`, `append`, by step name);
//   `chosen` says where a Continents world has it: "swap", wherever vanilla's picker chooses `copy_of` (the biome
//   source's entries are renamed, `biome_source`), "rule", where continents::ecology chooses it from the map, or
//   "cave", where the caves choose it (continents::caves::biome: their regions and caverns, in their own cells).
//   `remove` takes placed features out of the copy, `swap` puts one in another's place, and `merge` sets keys over
//   the copy's (its water colour).
// A vanilla world never names any of them, so it stays vanilla.

/// Vanilla's decoration steps (`GenerationStep.Decoration`), by the names biome files use.
const STEPS: [&str; 11] = [
    "raw_generation",
    "lakes",
    "local_modifications",
    "underground_structures",
    "surface_structures",
    "strongholds",
    "underground_ores",
    "underground_decoration",
    "fluid_springs",
    "vegetal_decoration",
    "top_layer_modification",
];

/// One of Ranges' biomes (native/worldgen/biome).
struct BiomeDef {
    name: &'static str,
    copy_of: String,
    /// Wherever vanilla chooses `copy_of` (else only where continents::ecology chooses it).
    swap: bool,
    /// Placed features added before and after each step's own.
    prepend: Vec<(usize, Vec<String>)>,
    append: Vec<(usize, Vec<String>)>,
    /// Placed features taken out of every step (the caves' biomes: a copy of the dripstone caves without its dripstone).
    remove: Vec<String>,
    /// Placed features swapped for others in their place (in place, so the steps keep vanilla's order).
    swaps: Vec<(String, String)>,
    /// Keys set over the copy's own, object into object (the caves' biomes: their water colour).
    merge: Value,
}

impl BiomeDef {
    fn parse(name: &'static str, json: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(json).ok()?;
        let steps = |key: &str| -> Option<Vec<(usize, Vec<String>)>> {
            let Some(map) = v.get(key) else { return Some(Vec::new()) };
            map.as_object()?
                .iter()
                .map(|(step, list)| {
                    let i = STEPS.iter().position(|s| s == step)?;
                    let names = list.as_array()?.iter().map(|n| n.as_str().map(str::to_owned)).collect::<Option<_>>()?;
                    Some((i, names))
                })
                .collect()
        };
        Some(BiomeDef {
            name,
            copy_of: v.get("copy_of")?.as_str()?.to_owned(),
            swap: match v.get("chosen")?.as_str()? {
                "swap" => true,
                "rule" | "cave" => false,
                _ => return None,
            },
            prepend: steps("prepend")?,
            append: steps("append")?,
            remove: match v.get("remove") {
                None => Vec::new(),
                Some(list) => list.as_array()?.iter().map(|n| n.as_str().map(str::to_owned)).collect::<Option<_>>()?,
            },
            merge: v.get("merge").cloned().unwrap_or(Value::Null),
            swaps: match v.get("swap") {
                None => Vec::new(),
                Some(map) => map.as_object()?.iter().map(|(a, b)| b.as_str().map(|b| (a.clone(), b.to_owned()))).collect::<Option<_>>()?,
            },
        })
    }

    /// The copy of `vanilla` (its JSON), with the features added.
    fn make(&self, vanilla: &str) -> Option<String> {
        let mut v: Value = serde_json::from_str(vanilla).ok()?;
        fn merge(into: &mut Value, from: &Value) {
            match (into, from) {
                (Value::Object(a), Value::Object(b)) => {
                    for (k, w) in b {
                        merge(a.entry(k.clone()).or_insert(Value::Null), w);
                    }
                }
                (slot, w) => *slot = w.clone(),
            }
        }
        if !self.merge.is_null() {
            merge(&mut v, &self.merge);
        }
        let steps = v.get_mut("features")?.as_array_mut()?;
        for step in steps.iter_mut() {
            for (from, to) in &self.swaps {
                match step {
                    Value::Array(list) => list.iter_mut().filter(|n| n.as_str() == Some(from.as_str())).for_each(|n| *n = Value::from(to.as_str())),
                    Value::String(n) if n == from => *step = Value::from(to.as_str()),
                    _ => {}
                }
            }
        }
        if !self.remove.is_empty() {
            for step in steps.iter_mut() {
                if let Some(list) = step.as_array_mut() {
                    list.retain(|n| n.as_str().is_none_or(|n| !self.remove.iter().any(|r| r == n)));
                } else if step.as_str().is_some_and(|n| self.remove.iter().any(|r| r == n)) {
                    *step = json!([]);
                }
            }
        }
        for (i, _) in self.prepend.iter().chain(&self.append) {
            while steps.len() <= *i {
                steps.push(json!([]));
            }
            // a step is a list of IDs (or one ID or tag, made a list)
            if !steps[*i].is_array() {
                steps[*i] = json!([steps[*i].take()]);
            }
        }
        for (i, names) in &self.prepend {
            let step = steps[*i].as_array_mut()?;
            step.splice(0..0, names.iter().map(|n| Value::from(n.as_str())));
        }
        for (i, names) in &self.append {
            steps[*i].as_array_mut()?.extend(names.iter().map(|n| Value::from(n.as_str())));
        }
        Some(v.to_string())
    }
}

fn biome_defs() -> &'static [BiomeDef] {
    static DEFS: std::sync::OnceLock<Vec<BiomeDef>> = std::sync::OnceLock::new();
    DEFS.get_or_init(|| {
        WORLDGEN
            .iter()
            .filter(|(k, _, _)| *k == "biome")
            .filter_map(|(_, name, json)| {
                let def = BiomeDef::parse(name, json);
                if def.is_none() {
                    log::warn!("Ranges: couldn't read the biome {name}");
                }
                def
            })
            .collect()
    })
}

/// The vanilla biome's copy that a Continents world has in its place ("swap"), if Ranges has one.
pub fn clone_of(biome: &str) -> Option<&'static str> {
    biome_defs().iter().find(|d| d.swap && d.copy_of == biome).map(|d| d.name)
}

/// The biomes Ranges chooses (continents::ecology's palette) and the temperature code that selects each, for the
/// Continents biome source: vanilla's own biomes by name, and Ranges' copies that have a "rule" definition.
pub fn own_biomes() -> impl Iterator<Item = (&'static str, f32)> {
    continents::ecology::biomes()
        .filter(|(name, _)| {
            proof_on() && (name.starts_with("minecraft:") || biome_defs().iter().any(|d| !d.swap && d.name == *name))
        })
        // and the caves' (continents::caves::biome: the sulfur caves, the ice caverns, the deep regions)
        .chain(continents::caves::biome::cave_biomes().filter(|_| proof_on()))
}

/// The temperature field's value at a column's block y below its surface biome: a cave biome's code where the caves
/// choose one (`bands`: continents::caves::biome), else `value`. Never where vanilla's own table gives the deep dark
/// (its ancient cities, and the structures it turns away, stay as they are): the regions keep clear of it already
/// (continents::caves::deep::region `dark_top`), this makes sure.
fn cave_code(c: &continents::Column, bands: &continents::caves::biome::Bands, y: i32, value: f32) -> f32 {
    match bands.code(c, y) {
        Some(code) if !vanilla_deep_dark(c, y, value) => code,
        _ => value,
    }
}

/// Vanilla's multi-noise table (its biome names; Ranges' copies not swapped in), as the biome source last found it.
static VANILLA_CLIMATE: std::sync::RwLock<Option<Arc<crate::worldgen::climate::ClimateIndex<bool>>>> = std::sync::RwLock::new(None);

/// Keeps vanilla's table (each entry: whether it is the deep dark), for `vanilla_deep_dark`.
pub fn keep_vanilla_climate(entries: &[(crate::worldgen::climate::ParameterPoint, String)]) {
    let marked = entries.iter().map(|(p, n)| (*p, n == "minecraft:deep_dark")).collect();
    if let Ok(index) = crate::worldgen::climate::ClimateIndex::new(marked)
        && let Ok(mut kept) = VANILLA_CLIMATE.write()
    {
        *kept = Some(Arc::new(index));
    }
}

/// Whether vanilla's table gives the deep dark at a column's block y, the temperature there being `temperature`
/// (the climate as the router gives it: the map's fields, and the depth (ground - y) / 128 by the map's offset).
fn vanilla_deep_dark(c: &continents::Column, y: i32, temperature: f32) -> bool {
    let Ok(kept) = VANILLA_CLIMATE.read() else { return false };
    let Some(index) = kept.as_ref() else { return false };
    let offset = Field::Offset.column_value(*c, y);
    let depth = offset + 1.5 - 3.0 * (y as f32 + 64.0) / 384.0;
    let target = crate::worldgen::climate::TargetPoint::from_values([temperature, c.humidity, c.continentalness, c.erosion, depth, c.weirdness]);
    index.searcher().find(target).is_ok_and(|dark| *dark)
}

/// Whether Ranges chooses its own biomes (continents::ecology). `RANGES_OWN_BIOMES=off` turns it off for the whole
/// game, to measure what it costs (docs/features-proof.md): the map's temperature is then the plain temperature and
/// no Ranges biome is chosen by rule.
fn proof_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("RANGES_OWN_BIOMES").map_or(true, |v| v.trim() != "off"))
}

/// The HEAD on the decoration's biome filter (`minecraft:biome`): whether Ranges' placed feature `name` may be placed
/// at `position` in the world with this seed, by its rule on the map (continents::ecology); None where it has no rule
/// or the world isn't a Continents world (the biome check alone decides).
pub fn feature_allowed(name: &str, seed: i64, [x, _, z]: [i32; 3]) -> Option<bool> {
    let rule = continents::ecology::placement(name)?;
    let world = continents_world(seed)?;
    // (a species' builder finds its own spot in the chunk, and keeps out of the water itself)
    if !continents::species::is_species(name) && in_water(&world, rule, name, x, z) {
        return Some(false);
    }
    let ok = continents::ecology::allows(rule, &world, x, z);
    if ok && TALLY.load(Ordering::Relaxed) && matches!(rule, continents::ecology::Rule::Tree(_) | continents::ecology::Rule::Stock) {
        if let Ok(mut t) = TALLIED.lock() {
            t.push((name.to_owned(), x, z));
        }
    }
    Some(ok)
}

/// Whether a feature would stand in the map's water: a tree, a rock or a land plant on a stream's or a pond's water
/// or bed (a tree not even a block from it, since its trunk and roots would stand in the channel's edge; a mangrove
/// not within 3), or a tree in the sea (mangroves excepted). Water plants go where they like.
fn in_water(world: &Arc<World>, rule: continents::ecology::Rule, name: &str, x: i32, z: i32) -> bool {
    use continents::ecology::Rule;
    let reach = match rule {
        Rule::Tree(_) | Rule::Stock => 1,
        Rule::Plant(i) => {
            let water_plant = continents::plants::PLANTS
                .get(i as usize)
                .is_some_and(|p| p.1 == continents::plants::Community::Water);
            if water_plant {
                return false;
            }
            0
        }
        _ => 0,
    };
    let tree = matches!(rule, Rule::Tree(_) | Rule::Stock);
    let mangrove = name.contains("mangrove");
    // (a mangrove's roots reach out a few blocks from its trunk)
    let reach = if tree && mangrove { 3 } else { reach };
    // (and a fallen log lies several blocks along the ground from where it's placed)
    let reach = if name.contains("fallen") { 6 } else { reach };
    (-reach..=reach).any(|dz| {
        (-reach..=reach).any(|dx| {
            let c = world.cached_column(x + dx, z + dz);
            let stream = c.water > continents::DRY && c.water > c.bottom;
            stream || (dx == 0 && dz == 0 && c.ground < 63.0 && (tree && !mangrove || !tree))
        })
    })
}

/// A tree species' blocks (continents::species) where its placed feature (ranges:tree/WOOD/NAME, a no_op) is kept in
/// the chunk holding `position`: the decoration hook writes them. The species' spots in that chunk are tried best first
/// (continents::ecology `landmark_spots`), each from the ground found under it (down through air, plants, leaves and
/// water, as the OCEAN_FLOOR heightmap would but past other trees' crowns), until one holds it. None for any other
/// feature, or where no spot does.
pub fn species_plan(
    name: &str,
    seed: i64,
    position: [i32; 3],
    look: &mut dyn FnMut([i32; 3]) -> continents::species::Cell,
) -> Option<Vec<([i32; 3], &'static str)>> {
    use continents::species::Cell;
    if !continents::species::is_species(name) || SPECIES_OFF.load(Ordering::Relaxed) {
        return None;
    }
    let world = continents_world(seed)?;
    let i = continents::trees::FORMS.iter().position(|f| f.0 == name)?;
    // (a grove: up to `per` trees in the chunk, `spacing` apart, each seeing the ones planned before it)
    let (_, _, per, spacing) = continents::ecology::landmark_patch(i).unwrap_or((0, 0.0, 1, 0));
    let mut planned: std::collections::HashMap<[i32; 3], &'static str> = std::collections::HashMap::new();
    let mut origins: Vec<[i32; 3]> = Vec::new();
    for (x, z, _) in continents::ecology::landmark_spots(&world, i, position[0] >> 4, position[2] >> 4) {
        let sp = i32::from(spacing);
        if origins.iter().any(|o| (o[0] - x).pow(2) + (o[2] - z).pow(2) < sp * sp) {
            continue;
        }
        // (none on a shore's low bare ground, after playtest 40: a Monterey cypress had leaned out over the rock pools'
        // shelf from its gravel; a cliff's top keeps them)
        if continents::ecology::shore_ground(&world, x, z) || continents::ecology::on_cone(&world, x, z) || world.cached_column(x, z).peak == 1 {
            continue;
        }
        let mut see = |p: [i32; 3]| planned.get(&p).map_or_else(|| look(p), |b| continents::species::cell(b));
        let g = world.cached_column(x, z).ground as i32;
        let mut y = g + 24;
        let mut found = false;
        for _ in 0..72 {
            match see([x, y - 1, z]) {
                Cell::Air | Cell::Plant | Cell::Leaves | Cell::Water => y -= 1,
                _ => {
                    found = true;
                    break;
                }
            }
        }
        if !found {
            continue;
        }
        let Some(plan) = continents::species::plan(name, seed as u64, [x, y, z], &mut see) else { continue };
        for (p, b) in plan {
            // (where two trees meet, wood over leaves)
            let wood = !b.contains("_leaves");
            if wood || !planned.get(&p).is_some_and(|o| !o.contains("_leaves")) {
                planned.insert(p, b);
            }
        }
        if let Ok(mut b) = BUILT.lock() {
            b.push((name.to_string(), [x, y, z]));
        }
        origins.push([x, y, z]);
        if origins.len() >= usize::from(per.max(1)) {
            break;
        }
    }
    if planned.is_empty() {
        return None;
    }
    let mut out: Vec<([i32; 3], &'static str)> = planned.into_iter().collect();
    // (logs before leaves before what hangs; then by place, so the order is the same every time)
    out.sort_by_key(|(p, b)| (!b.contains("_log") && !b.contains("_wood"), b.contains("hanging"), p[1], p[0], p[2]));
    Some(out)
}

/// For the probes: where species were built (name, origin), since last asked; cleared on asking.
pub fn species_built() -> Vec<(String, [i32; 3])> {
    BUILT.lock().map(|mut b| std::mem::take(&mut *b)).unwrap_or_default()
}
static BUILT: Mutex<Vec<(String, [i32; 3])>> = Mutex::new(Vec::new());

/// Leave the species out (a probe's switch: tools/probe/tree_probe.rs draws a species as what differs with it).
pub fn species_off(off: bool) {
    SPECIES_OFF.store(off, Ordering::Relaxed);
}
static SPECIES_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What a block (by name) is to a tree species being built over it.
pub fn species_cell(name: &str) -> continents::species::Cell {
    continents::species::cell(name)
}

/// Whether vanilla's own decoration (`name`, not one of Ranges') would put a tree, a fallen log or a land plant in
/// the water of a Continents world's stream or pond, at block x z (a tree not even a block from it, a fallen log not
/// within 6). Only
/// the overworld's surface features are named, so a vanilla world, and the other dimensions, are never asked.
///
/// Vanilla's icebergs too, in a Continents world (after playtest 40): its cut-outs had carved Ranges' own bergs
/// (continents::shores) into floating blocks, thin legs and arches; the frozen seas' bergs are Ranges' alone.
pub fn vanilla_feature_in_water(name: &str, seed: i64, [x, _, z]: [i32; 3]) -> bool {
    if name.starts_with("minecraft:iceberg") {
        return continents_world(seed).is_some();
    }
    // nothing of vanilla's in a volcano's crater but its ores (review of ff087c1: moss and grass had grown on a ledge in
    // one): the crater is cut block-exact in fill_proto, bare rock, sulfur and lava
    if name.starts_with("minecraft:")
        && !name.starts_with("minecraft:ore_")
        && let Some(world) = continents_world(seed)
        && world.cached_column(x, z).volcano.crater
    {
        return true;
    }
    const WOODY: &[&str] = &["fallen_", "trees_", "tree", "bamboo"];
    const PLANTS: &[&str] = &[
        "flower", "patch_grass", "patch_tall_grass", "patch_large_fern", "patch_bush", "patch_berry", "patch_pumpkin",
        "patch_melon", "patch_dead_bush", "patch_leaf_litter", "patch_dry_grass", "patch_firefly", "mushroom_normal",
        "forest_rock",
    ];
    let woody = WOODY.iter().any(|w| name.contains(w));
    if !name.starts_with("minecraft:") || !(woody || PLANTS.iter().any(|p| name.contains(p))) {
        return false;
    }
    let Some(world) = continents_world(seed) else { return false };
    // no vanilla tree on a shore's low bare ground (after playtest 40: a spruce had stood on the rock pools' shelf;
    // only Ranges' palms stand there)
    if woody && continents::ecology::shore_ground(&world, x, z) {
        return true;
    }
    // nor on a volcano's bare cone (continents::peaks)
    if continents::ecology::on_cone(&world, x, z) || (woody && world.cached_column(x, z).peak == 1) {
        return true;
    }
    // (a fallen log lies several blocks along the ground from where it's placed)
    let reach = if name.contains("fallen_") { 6 } else if woody { 1 } else { 0 };
    (-reach..=reach).any(|dz| {
        (-reach..=reach).any(|dx| {
            let c = world.cached_column(x + dx, z + dz);
            c.water > continents::DRY && c.water > c.bottom
        })
    })
}

// ---- springs, lava and the geothermal patches (docs/features-geothermal.md) ---------------------------------------

/// Whether vanilla's spring or lava feature `name` may go at `position` in a Continents world, from the sky's height
/// about it (`surface`: the WORLD_SURFACE_WG heightmap's first free y at a column); None for every other feature, and
/// in a vanilla world. In a Continents world:
/// - no lava under the sky: a lava spring or an underground lava lake near the surface is dropped, and the surface
///   lava lakes are gone (underground lava, deep under the ground, stays: the ruined portals' and the geothermal
///   patches' own lava are the only lava in the open);
/// - a water spring that would come out of a cliff face (its block at or over the sky's height beside it) is kept only
///   now and then: SPRING_BY_WATER near a stream, a pond or the sea, where its water runs into them, SPRING_DRY
///   elsewhere. Springs inside the ground stay.
pub fn vanilla_fluid_allowed(name: &str, seed: i64, [x, y, z]: [i32; 3], surface: &mut dyn FnMut(i32, i32) -> i32) -> Option<bool> {
    const FLUIDS: [&str; 5] = [
        "minecraft:spring_water",
        "minecraft:spring_lava",
        "minecraft:spring_lava_frozen",
        "minecraft:lake_lava_surface",
        "minecraft:lake_lava_underground",
    ];
    if !FLUIDS.contains(&name) {
        return None;
    }
    let world = continents_world(seed)?;
    if !fluids_on() {
        return None;
    }
    let sky = |surface: &mut dyn FnMut(i32, i32) -> i32, r: i32, step: usize| {
        let mut lo = i32::MAX;
        for dz in (-r..=r).step_by(step) {
            for dx in (-r..=r).step_by(step) {
                lo = lo.min(surface(x + dx, z + dz));
            }
        }
        lo
    };
    let ok = match name {
        "minecraft:lake_lava_surface" => false,
        // (a lake's basin is 16 across and reaches 4 over its origin; kept well under the sky's height)
        "minecraft:lake_lava_underground" => y + 12 < sky(surface, 8, 4),
        "minecraft:spring_lava" | "minecraft:spring_lava_frozen" => y + 6 < sky(surface, 2, 1),
        _ => {
            if y + 1 < sky(surface, 1, 1) {
                true
            } else {
                let c = world.cached_column(x, z);
                let near = c.to_water < SPRING_NEAR || c.to_sea < SPRING_NEAR;
                let keep = if near { SPRING_BY_WATER } else { SPRING_DRY };
                let u = (continents::ops::mix(&[world.seed() ^ 0x5B12_6A00, x as u64, y as u64, z as u64]) >> 40) as f32
                    / (1u64 << 24) as f32;
                u < keep
            }
        }
    };
    if FLUID_TALLY.load(Ordering::Relaxed)
        && let Ok(mut t) = FLUID_TALLIED.lock()
    {
        let e = t.entry(name.to_owned()).or_default();
        e.0 += 1;
        e.1 += usize::from(ok);
    }
    Some(ok)
}

/// An exposed spring is kept with this chance near water (within SPRING_NEAR blocks of a stream, a pond or the sea),
/// and with this one elsewhere.
const SPRING_NEAR: f32 = 10.0;
const SPRING_BY_WATER: f32 = 0.5;
const SPRING_DRY: f32 = 0.12;

/// `RANGES_FLUIDS=off`: vanilla's springs and lava as they were (for the measure, docs/features-geothermal.md).
fn fluids_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("RANGES_FLUIDS").map_or(true, |v| v.trim() != "off"))
}

/// For the measure (tools/probe/fluid_probe.rs): spring and lava candidates asked and kept, by feature, while on.
static FLUID_TALLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FLUID_TALLIED: Mutex<BTreeMap<String, (usize, usize)>> = Mutex::new(BTreeMap::new());

/// Starts or stops the fluid tally; returns (and clears) what it holds: name, (asked, kept).
pub fn fluid_tally(on: bool) -> BTreeMap<String, (usize, usize)> {
    FLUID_TALLY.store(on, Ordering::Relaxed);
    FLUID_TALLIED.lock().map(|mut t| std::mem::take(&mut *t)).unwrap_or_default()
}

/// The small-scale detail (continents::detail: boulders and the rest; a no_op placed once a chunk at the local step,
/// before the trees; Ranges builds its blocks there).
pub const DETAIL: &str = "ranges:ground/detail";

/// For the measure: the detail blocks set.
pub static DETAIL_BLOCKS: AtomicUsize = AtomicUsize::new(0);

/// The small-scale detail's blocks in the chunk holding `position` (in the order to set them), from `look` (what a
/// block is). None in a world that isn't a Continents world.
pub fn detail_plan(
    seed: i64,
    position: [i32; 3],
    look: &mut dyn FnMut([i32; 3]) -> continents::species::Cell,
) -> Option<Vec<([i32; 3], &'static str)>> {
    let world = continents_world(seed)?;
    let plan = continents::detail::plan(&world, position[0] & !15, position[2] & !15, look);
    DETAIL_BLOCKS.fetch_add(plan.len(), Ordering::Relaxed);
    Some(plan)
}

/// The caves' decoration (continents::caves::decorate: both tiers' things on finished walls; a no_op placed once a
/// chunk in the underground decoration step, Ranges builds its blocks there).
pub const CAVES: &str = "ranges:ground/caves";

/// The caves' decoration blocks in the chunk holding `position`, from `look` (what a block is). None in a world that
/// isn't a Continents world.
pub fn caves_plan(
    seed: i64,
    position: [i32; 3],
    look: &mut dyn FnMut([i32; 3]) -> continents::caves::Cell,
) -> Option<Vec<([i32; 3], &'static str)>> {
    let world = continents_world(seed)?;
    Some(continents::caves::decorate(&world, position[0] & !15, position[2] & !15, look))
}

/// What a block's name is to the caves.
pub fn caves_cell(name: &str) -> continents::caves::Cell {
    continents::caves::cell(name)
}

/// The geothermal feature (a no_op placed once a chunk; Ranges builds the patch's blocks there).
pub const GEOTHERMAL: &str = "ranges:ground/geothermal";

/// `RANGES_GEOTHERMAL=off`: no geothermal patches.
fn geothermal_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("RANGES_GEOTHERMAL").map_or(true, |v| v.trim() != "off"))
}

/// The geothermal patch's kind at block x z of the world with this seed, if any.
pub fn geothermal_at(seed: i64, x: i32, z: i32) -> Option<&'static str> {
    if !geothermal_on() {
        return None;
    }
    let world = continents_world(seed)?;
    continents::geothermal::at(&world, x, z).map(|k| k.name())
}

/// The geothermal sites (middle x, y, z, kind) whose middles lie in the square x0..x1, z0..z1.
pub fn geothermal_sites(seed: i64, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<([i32; 3], &'static str)> {
    let Some(world) = continents_world(seed) else { return Vec::new() };
    let c = continents::geothermal::CELL;
    let mut v = Vec::new();
    for cz in z0.div_euclid(c)..=z1.div_euclid(c) {
        for cx in x0.div_euclid(c)..=x1.div_euclid(c) {
            if let Some(s) = continents::geothermal::site(&world, cx, cz)
                && (x0..x1).contains(&(s.x as i32))
                && (z0..z1).contains(&(s.z as i32))
            {
                v.push(([s.x as i32, s.ground as i32, s.z as i32], s.kind.name()));
            }
        }
    }
    v
}

/// The kit (sub-features) of the site whose middle is at x z, and its pools (form, middle x, water level, z), for the
/// measures and the sheet.
pub fn geothermal_kit(seed: i64, x: i32, z: i32) -> (Vec<&'static str>, Vec<(String, [i32; 3])>) {
    let Some(world) = continents_world(seed) else { return (Vec::new(), Vec::new()) };
    continents::geothermal::sites_near(&world, x, z)
        .into_iter()
        .find(|s| s.x as i32 == x && s.z as i32 == z)
        .map(|s| {
            let pools = s.pools.iter().map(|p| (format!("{:?}", p.form), [p.x as i32, p.level, p.z as i32])).collect();
            (s.kit, pools)
        })
        .unwrap_or_default()
}

/// The lone hot springs (middle x, y, z, kind) in the square x0..x1, z0..z1.
pub fn geothermal_lone(seed: i64, x0: i32, z0: i32, x1: i32, z1: i32) -> Vec<([i32; 3], &'static str)> {
    let Some(world) = continents_world(seed) else { return Vec::new() };
    let c = continents::geothermal::LONE_CELL;
    let mut v = Vec::new();
    for cz in z0.div_euclid(c)..=z1.div_euclid(c) {
        for cx in x0.div_euclid(c)..=x1.div_euclid(c) {
            if let Some(s) = continents::geothermal::lone(&world, cx, cz)
                && (x0..x1).contains(&(s.x as i32))
                && (z0..z1).contains(&(s.z as i32))
            {
                v.push(([s.x as i32, s.ground as i32, s.z as i32], s.kind.name()));
            }
        }
    }
    v
}

/// Whether a tree (vanilla's, or a Ranges tree or species, or vanilla's bamboo, vines and fallen logs) placed at
/// block x z is refused by the treeline about a geothermal patch (continents::geothermal::tree_kept): none within a
/// crown's reach of its edge, so no crown hangs over its ground (trees in the chunks about a patch are placed after
/// its own chunk's patch is built), then thinning out towards it.
pub fn geothermal_blocks_tree(name: &str, seed: i64, [x, _, z]: [i32; 3]) -> bool {
    const WOODY: &[&str] = &["tree", "trees_", "bamboo", "vines", "cocoa", "mangrove", "fallen_", "huge_", "bush"];
    if !geothermal_on() {
        return false;
    }
    // Ranges' tree library, vanilla's trees as Ranges places them in the groves (ranges:stock/NAME), and vanilla's or
    // Ranges' own bushes and vines
    let woody = name.starts_with("ranges:tree/")
        || name.starts_with("ranges:stock/")
        || continents::species::is_species(name)
        || ((name.starts_with("minecraft:") || name.starts_with("ranges:plant/")) && WOODY.iter().any(|w| name.contains(w)));
    if !woody {
        return false;
    }
    let Some(world) = continents_world(seed) else { return false };
    // (most chunks lie far from any patch: no lookup of the sites for their trees)
    continents::detail::geo_near(&world, x, z) && !continents::geothermal::tree_kept(&world, x, z)
}

/// For the measure: the chunks a geothermal patch was built in, and how many had sulfur caves under them.
pub static GEOTHERMAL_CHUNKS: AtomicUsize = AtomicUsize::new(0);
pub static GEOTHERMAL_SULFUR: AtomicUsize = AtomicUsize::new(0);

/// The blocks of the geothermal patches in the chunk holding `position` (in the order to set them), from `look` (what
/// a block is); `sulfur`: sulfur caves lie under the chunk. Trees, plants and snow over a patch's ground are cleared
/// off it. None where no patch reaches the chunk.
pub fn geothermal_plan(
    seed: i64,
    position: [i32; 3],
    sulfur: bool,
    look: &mut dyn FnMut([i32; 3]) -> continents::species::Cell,
) -> Option<Vec<([i32; 3], &'static str)>> {
    use continents::species::Cell;
    if !geothermal_on() {
        return None;
    }
    let world = continents_world(seed)?;
    let (x0, z0) = (position[0] & !15, position[2] & !15);
    let sites = continents::geothermal::sites_near(&world, x0 + 8, z0 + 8);
    if sites.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for lz in 0..16 {
        for lx in 0..16 {
            let (x, z) = (x0 + lx, z0 + lz);
            let Some(s) = sites.iter().find(|s| continents::geothermal::reach(world.seed(), s, f64::from(x), f64::from(z)) < 1.0)
            else {
                continue;
            };
            // the ground's top block, down through what stands on it: trees whole (logs, leaves, vines, cocoa,
            // propagules, nests), plants and snow; nor is any other block but soil, sand and stone more than 4 over
            // the map's ground
            let g0 = world.cached_column(x, z).ground as i32;
            let mut y = g0 + 72;
            let mut clear = Vec::new();
            let mut found = None;
            for _ in 0..130 {
                match look([x, y, z]) {
                    Cell::Air => {}
                    Cell::Plant | Cell::Leaves | Cell::Log => clear.push(y),
                    Cell::Water => break,
                    Cell::Other if y > g0 + 4 => clear.push(y),
                    _ => {
                        found = Some(y);
                        break;
                    }
                }
                y -= 1;
            }
            // (cleared over water too: a crown over a map stream that crosses the patch)
            for c in clear {
                out.push(([x, c, z], "minecraft:air"));
            }
            let Some(g) = found else { continue };
            let to_water = world.cached_column(x, z).to_water;
            for (y, b) in continents::geothermal::column(world.seed(), s, x, z, g, sulfur, to_water) {
                out.push(([x, y, z], b));
            }
        }
    }
    if out.is_empty() {
        return None;
    }
    GEOTHERMAL_CHUNKS.fetch_add(1, Ordering::Relaxed);
    if sulfur {
        GEOTHERMAL_SULFUR.fetch_add(1, Ordering::Relaxed);
    }
    Some(out)
}

/// For the measure (tools/probe/tree_probe.rs): the tree candidates the rule keeps (name, x, z), while on.
static TALLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TALLIED: Mutex<Vec<(String, i32, i32)>> = Mutex::new(Vec::new());

/// Starts or stops keeping the tally; returns (and clears) what it holds.
pub fn tree_tally(on: bool) -> Vec<(String, i32, i32)> {
    TALLY.store(on, Ordering::Relaxed);
    TALLIED.lock().map(|mut t| std::mem::take(&mut *t)).unwrap_or_default()
}

/// Whether Ranges plants its trees (stage 3). `RANGES_TREES=off` turns it off for the whole game, to measure what
/// it costs: the biomes' decoration is then vanilla's.
fn trees_on() -> bool {
    continents::ecology::trees_on()
}

// ---- trees (stage 3, docs/trees.md) -------------------------------------------------------------------------------
//
// A Continents world's decoration is planned apart from vanilla's (the HEAD on `decoration_for`); while it is
// (`decorating`), each biome's JSON the planner reads (the HEAD on `GeneratorData::biome_json`) is Ranges' version:
// vanilla's own tree features renamed ranges:stock/NAME (the same features, placed only in the groves) and the tree
// library's forms for the biome added at the end of its vegetal step (continents::trees::BIOMES). The biomes keep
// their names, tags, mobs and everything else, and a vanilla world never sees any of it.

thread_local! {
    static DECORATING: Cell<bool> = const { Cell::new(false) };
}

/// Runs `plan` (planning a Continents world's decoration) with the biomes' JSON Ranges' (`continents_biome`).
pub fn decorating<R>(plan: impl FnOnce() -> R) -> R {
    let was = DECORATING.with(|d| d.replace(true));
    let r = plan();
    DECORATING.with(|d| d.set(was));
    r
}

/// The HEAD on `GeneratorData::biome_json`: Ranges' version of biome `name` (vanilla's JSON `vanilla`) while a
/// Continents world's decoration is planned; None otherwise, or for a biome Ranges leaves alone.
pub fn continents_biome(name: &str, vanilla: &str) -> Option<&'static str> {
    if !DECORATING.with(Cell::get) || !trees_on() {
        return None;
    }
    static MADE: Mutex<BTreeMap<(String, u64), Option<&'static str>>> = Mutex::new(BTreeMap::new());
    let key = (name.to_owned(), {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        vanilla.hash(&mut h);
        h.finish()
    });
    let mut made = MADE.lock().ok()?;
    *made.entry(key).or_insert_with(|| {
        let ours = with_trees(name, vanilla);
        ours.map(|s| &*Box::leak(s.into_boxed_str()))
    })
}

/// ranges:stock/NAME for vanilla's minecraft:NAME.
fn stock_name(vanilla: &str) -> String {
    format!("ranges:stock/{}", vanilla.trim_start_matches("minecraft:"))
}

/// Biome `name`'s JSON with Ranges' trees: vanilla's tree features renamed to their stock copies, and the forms the
/// biome has added to the vegetal step (in `trees::FORMS` order, the same in every biome, so the steps' order is one).
fn with_trees(name: &str, vanilla: &str) -> Option<String> {
    const VEGETAL: usize = 9;
    let forms = continents::trees::BIOMES.iter().find(|(n, _, _)| *n == name).map(|(_, _, f)| *f);
    let plants = continents::plants::BIOMES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, p)| *p)
        .filter(|_| continents::ecology::plants_on());
    let mut v: Value = serde_json::from_str(vanilla).ok()?;
    let steps = v.get_mut("features")?.as_array_mut()?;
    let mut changed = false;
    for step in steps.iter_mut() {
        let Some(list) = step.as_array_mut() else { continue };
        for f in list.iter_mut() {
            if let Some(s) = f.as_str()
                && continents::trees::STOCK.contains(&s)
            {
                *f = Value::from(stock_name(s));
                changed = true;
            }
        }
    }
    if let Some(forms) = forms.filter(|f| !f.is_empty()) {
        while steps.len() <= VEGETAL {
            steps.push(json!([]));
        }
        if !steps[VEGETAL].is_array() {
            steps[VEGETAL] = json!([steps[VEGETAL].take()]);
        }
        let step = steps[VEGETAL].as_array_mut()?;
        let mut sorted: Vec<u16> = forms.iter().map(|(i, _)| *i).collect();
        sorted.sort_unstable();
        step.extend(sorted.into_iter().map(|i| Value::from(continents::trees::FORMS[i as usize].0)));
        changed = true;
    }
    // the plant library after the trees, in one global order
    if let Some(palette) = plants.filter(|p| !p.is_empty()) {
        while steps.len() <= VEGETAL {
            steps.push(json!([]));
        }
        if !steps[VEGETAL].is_array() {
            steps[VEGETAL] = json!([steps[VEGETAL].take()]);
        }
        let step = steps[VEGETAL].as_array_mut()?;
        let mut sorted: Vec<u16> = palette.iter().map(|(i, _)| *i).collect();
        sorted.sort_unstable();
        step.extend(sorted.into_iter().map(|i| Value::from(continents::plants::PLANTS[i as usize].0)));
        changed = true;
    }
    // the small-scale detail (continents::detail: the boulders, which replace the landforms' old cobble blobs), with
    // vanilla's forest rocks, before the trees (every overworld biome: the biome at a chunk's corner decides whether
    // the chunk is asked)
    if !NOT_OVERWORLD.iter().any(|n| name.contains(n)) {
        const LOCAL: usize = 3;
        while steps.len() <= LOCAL {
            steps.push(json!([]));
        }
        if !steps[LOCAL].is_array() {
            steps[LOCAL] = json!([steps[LOCAL].take()]);
        }
        steps[LOCAL].as_array_mut()?.push(Value::from(DETAIL));
        // the caves' decoration (continents::caves), in the underground decoration step
        const UNDERGROUND: usize = 7;
        while steps.len() <= UNDERGROUND {
            steps.push(json!([]));
        }
        if !steps[UNDERGROUND].is_array() {
            steps[UNDERGROUND] = json!([steps[UNDERGROUND].take()]);
        }
        steps[UNDERGROUND].as_array_mut()?.push(Value::from(CAVES));
        changed = true;
    }
    // wind-scoured ground in the cold: after vanilla's freeze has laid its snow layer over everything, the layer is
    // lifted off bare rock and gravel (surface.rs `snowfield`), which no snow holds on in a gale
    if continents::surface::ground_on() && COLD.iter().any(|c| name.contains(c)) {
        while steps.len() <= TOP_LAYER {
            steps.push(json!([]));
        }
        if !steps[TOP_LAYER].is_array() {
            steps[TOP_LAYER] = json!([steps[TOP_LAYER].take()]);
        }
        steps[TOP_LAYER].as_array_mut()?.push(Value::from("ranges:ground/thaw"));
        changed = true;
    }
    // the geothermal patches (continents::geothermal), last of all: their pools are never frozen over, nor their ground
    // snowed on but at the rim (every overworld biome: the biome at a chunk's corner decides whether the chunk is asked)
    if !NOT_OVERWORLD.iter().any(|n| name.contains(n)) {
        while steps.len() <= TOP_LAYER {
            steps.push(json!([]));
        }
        if !steps[TOP_LAYER].is_array() {
            steps[TOP_LAYER] = json!([steps[TOP_LAYER].take()]);
        }
        steps[TOP_LAYER].as_array_mut()?.push(Value::from(GEOTHERMAL));
        changed = true;
    }
    changed.then(|| v.to_string())
}

/// The decoration step after the vegetation (vanilla's freeze), and the biomes that freeze (by name).
const TOP_LAYER: usize = 10;
const COLD: [&str; 7] = ["snowy", "frozen", "grove", "jagged", "ice_spikes", "windswept", "taiga"];
/// The other dimensions' biomes (by name), which never take the geothermal patches nor the detail.
const NOT_OVERWORLD: [&str; 11] = [
    "nether_wastes", "soul_sand_valley", "crimson_forest", "warped_forest", "basalt_deltas", "the_end", "end_highlands",
    "end_midlands", "small_end_islands", "end_barrens", "the_void",
];

/// What the far terrain draws in a 4-block cell of a Continents world: the share of the biome's stock trees kept
/// there, and each library form's expected trees a chunk there (an index into `trees::FORMS`, the count), as the near
/// terrain's rule keeps them (`ecology::stock_chance`, `ecology::tree_chance`). Forms the far terrain can't draw
/// (`trees::FAR` radius 0: fallen logs, stumps, mushrooms) are left out.
pub struct FarCell {
    pub stock: f32,
    pub forms: Vec<(u16, f32)>,
}

/// The far cell at cell cx cz (blocks cx*4.. cz*4..) of the world with this seed; None where the world isn't a
/// Continents world or Ranges' trees are off. Cached a thread.
pub fn far_cell(seed: i64, cx: i32, cz: i32) -> Option<std::rc::Rc<FarCell>> {
    continents::ops::prof::time(11, || far_cell_inner(seed, cx, cz))
}

fn far_cell_inner(seed: i64, cx: i32, cz: i32) -> Option<std::rc::Rc<FarCell>> {
    use continents::{ecology, trees};
    use std::{cell::RefCell, collections::HashMap, rc::Rc};
    thread_local! {
        static CELLS: RefCell<(i64, HashMap<(i32, i32), Rc<FarCell>>)> = RefCell::new((0, HashMap::new()));
    }
    if !trees_on() {
        return None;
    }
    let world = continents_world(seed)?;
    Some(CELLS.with_borrow_mut(|(s, cells)| {
        if *s != seed || cells.len() > 200_000 {
            *s = seed;
            cells.clear();
        }
        cells
            .entry((cx, cz))
            .or_insert_with(|| {
                let stand = ecology::stand(&world, cx * 4 + 2, cz * 4 + 2);
                let forms = (0..trees::FORMS.len())
                    .filter(|&i| trees::FAR[i].4 > 0)
                    .filter_map(|i| {
                        let n = trees::FORMS[i].3 as f32 * ecology::tree_chance(i, &stand);
                        (n > 0.0).then_some((i as u16, n))
                    })
                    .collect();
                Rc::new(FarCell { stock: ecology::stock_chance(&stand), forms })
            })
            .clone()
    }))
}

/// Wherever a material rule or condition names a vanilla biome Ranges copies (`biome_is`), it names the copy too, so
/// the copy's ground is the same.
fn clones_in_biome_lists(base: &mut BTreeMap<String, String>) {
    let copies_of = |vanilla: &str| -> Vec<&'static str> {
        biome_defs().iter().filter(|d| d.copy_of == vanilla).map(|d| d.name).collect()
    };
    for text in base.values_mut() {
        if !biome_defs().iter().any(|d| text.contains(d.copy_of.as_str())) {
            continue;
        }
        let Ok(mut v) = serde_json::from_str::<Value>(text) else { continue };
        let mut changed = false;
        walk(&mut v, &mut |o| {
            let Some(list) = o.get_mut("biome_is") else { return };
            if let Some(one) = list.as_str().map(str::to_owned) {
                let add = copies_of(&one);
                if !add.is_empty() {
                    let mut all = vec![Value::from(one)];
                    all.extend(add.into_iter().map(Value::from));
                    *list = Value::Array(all);
                    changed = true;
                }
            } else if let Some(names) = list.as_array_mut() {
                let add: Vec<Value> = names
                    .iter()
                    .filter_map(Value::as_str)
                    .flat_map(|n| copies_of(n))
                    .filter(|n| !names.iter().any(|m| m.as_str() == Some(*n)))
                    .map(Value::from)
                    .collect();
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
            "add_surface_depth": false, "secondary_depth_range": 0, "surface_type": "floor"}), strata.clone())),
        when(noise("cover", 7.5, 8.5, false), bed("minecraft:dirt")),
        when(noise("cover", 8.5, 9.5, false), bed("minecraft:coarse_dirt")),
        when(noise("cover", 9.5, 10.5, false), open_top("minecraft:podzol")),
        when(noise("cover", 10.5, 11.5, false), open_top("minecraft:rooted_dirt")),
        when(noise("cover", 11.5, 12.5, false), bed("minecraft:cobblestone")),
        when(noise("cover", 12.5, 13.5, false), bed("minecraft:mossy_cobblestone")),
        // stage 4's breaks in the snowfields and the deserts
        when(noise("cover", 13.5, 14.5, false), open_top("minecraft:packed_ice")),
        when(noise("cover", 14.5, 15.5, false), bed("minecraft:red_sand")),
        when(noise("cover", 15.5, 16.5, false), bed("minecraft:sandstone")),
        when(noise("cover", 16.5, 17.5, false), bed("minecraft:terracotta")),
        when(noise("cover", 17.5, 18.5, false), bed("minecraft:stone")),
        // stage 5's landforms: a hot pool's bed, a basalt crag's top, a glacier tongue's ice
        when(noise("cover", 18.5, 19.5, false), bed("minecraft:magma_block")),
        when(noise("cover", 19.5, 20.5, false), bed("minecraft:basalt")),
        when(noise("cover", 20.5, 21.5, false), open_top("minecraft:blue_ice")),
        // a landform's rock (tor, hoodoo, butte, erratic, stack): the strata's rock (or basalt) down its sides, not
        // the biome's soil under a cap
        when(noise("cover", 21.5, 22.5, false), when(json!({"type": "minecraft:stone_depth", "offset": 16,
            "add_surface_depth": false, "secondary_depth_range": 0, "surface_type": "floor"}), strata.clone())),
        when(noise("cover", 22.5, 23.5, false), when(json!({"type": "minecraft:stone_depth", "offset": 16,
            "add_surface_depth": false, "secondary_depth_range": 0, "surface_type": "floor"}), block("minecraft:basalt"))),
        // a volcano's rock down its sides (continents::peaks): tuff, blackstone, andesite
        when(noise("cover", 23.5, 24.5, false), when(json!({"type": "minecraft:stone_depth", "offset": 16,
            "add_surface_depth": false, "secondary_depth_range": 0, "surface_type": "floor"}), block("minecraft:tuff"))),
        when(noise("cover", 24.5, 25.5, false), when(json!({"type": "minecraft:stone_depth", "offset": 16,
            "add_surface_depth": false, "secondary_depth_range": 0, "surface_type": "floor"}), block("minecraft:blackstone"))),
        when(noise("cover", 25.5, 26.5, false), when(json!({"type": "minecraft:stone_depth", "offset": 16,
            "add_surface_depth": false, "secondary_depth_range": 0, "surface_type": "floor"}), block("minecraft:andesite"))),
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

/// The map's sea that the water fills itself, not vanilla's aquifers: map ground in [from, level).
const SHALLOW_SEA: (f64, f64) = (50.0, 63.0);

/// How deep the map's water fills at most, from its level down.
pub const DEEPEST: i32 = 64;

/// The water a map column holds: the highest and lowest y of its blocks of water, or None where it is dry.
pub fn water_span(c: &continents::Column) -> Option<(i32, i32)> {
    if c.water <= continents::DRY || c.water <= c.bottom {
        // shallow sea: vanilla's aquifers take the sea's level only where the surface lies 8 or more under it, and
        // can leave ground just under the sea dry (a hollow behind the beach that cuts a stream off from the sea)
        let ground = f64::from(c.ground);
        return (ground < SHALLOW_SEA.1 && ground >= SHALLOW_SEA.0)
            .then(|| (SHALLOW_SEA.1 as i32 - 1, ground.floor() as i32 + 1))
            .filter(|&(top, bottom)| bottom <= top);
    }
    // blocks y < level are water, down to the bottom
    let top = c.water.ceil() as i32 - 1;
    let bottom = (c.bottom.floor() as i32).max(top - DEEPEST);
    (bottom <= top).then_some((top, bottom))
}

/// How many blocks over a stream's water are cleared (the density's ground can stand a little over it, being
/// interpolated on a lattice coarser than a stream is wide).
const CLEAR_OVER: i32 = 2;
/// How far under a stream's water the dry ground beside it may lie and still be made up to it (blocks).
const BANK_FILL: i32 = 2;

/// How far from the map's water (blocks) the ground is made up to the map's height where the density's lattice left
/// it under: there the water must meet ground (a bank, a beach, the sea floor), never air or a drop.
const NEAR_WATER: usize = 3;
/// And on the coast: within this far of the sea (blocks), whether or not there's water beside.
const COAST: f32 = 32.0;
/// How deep a gap under the map's height is made up on dry ground (a deeper one is a cave's or a gorge's mouth, left
/// as it is), and under water (where every gap is filled: no cave opens under the sea or a stream).
const FILL_DRY: i32 = 16;
const FILL_WET: i32 = 48;
/// How many blocks under every water's floor are kept solid.
const SEAL: i32 = 6;
/// How far the lattice's ground may stand over the map's, by a stream, and be cut down to it (a higher run is a wall
/// or an arch, the map's own).
const OVERSHOOT: i32 = 8;
/// A bank beside a stream that the map has under this far over the water's surface (blocks) is a block over it.
const LOW_BANK: f32 = 2.0;

/// The RETURN on `GeneratorWorker::generate_proto`: a Continents overworld chunk's water made to agree with the map,
/// as its terrain is generated (after vanilla's noise, aquifers, surface and carvers).
/// - The ground near the water up to the map's height, where the density's 4-block lattice (or vanilla's caves and
///   carvers) left it under: the water then meets banks, beaches and a sea floor, not air.
/// - The sea: water from its floor up to the sea's level, and none of the lattice's ground standing over it; a
///   stream: its channel cut block by block (a stream is narrower than the lattice), water from its bottom up to its
///   level, air a couple of blocks over it, and the dry ground beside made up to its level.
/// - Under all of it, SEAL solid blocks; the caves under the sea flooded (as vanilla's aquifers flood them under deep
///   sea), and walled off in the columns beside, so the sea never runs into the dry caves under the land.
///
/// Where the water's surface stands over a lower neighbour (a fall's lip), the top block is marked for a fluid update,
/// so it pours over once the chunk is in place.
///
/// Then the chunk's two worldgen heightmaps (WORLD_SURFACE_WG, OCEAN_FLOOR_WG) are made again from its blocks. The
/// engine primed them before this fill, and from the Terrain stage on `set_block_worldgen` updates only the four final
/// maps, so without this they would still show the ground as it stood before the streams, banks, sea and caves were
/// made here; features (springs, lava, vanilla's own) and structure pieces that read them would stand a few blocks off
/// near the water. One pass over the chunk, and Continents worlds only: vanilla's chunks never come here.
pub fn fill_proto(
    context: (&str, i64, bool),
    data: &crate::worldgen::generator::GeneratorData,
    chunk: &mut crate::worldgen::generator::ProtoChunk,
) {
    let (dimension, seed, flat) = context;
    if flat || dimension != OVERWORLD || continents_world(seed).is_none() {
        return;
    }
    fill_proto_blocks(context, data, chunk);
    if !wg_heightmaps_left_stale() {
        use crate::heightmap::HeightmapType;
        let _ = chunk.terrain.prime_heightmaps(&[HeightmapType::WorldSurfaceWg, HeightmapType::OceanFloorWg]);
    }
}

/// `RANGES_WG_HEIGHTMAPS=stale`: the worldgen heightmaps left as the engine primed them, before the fill (for the
/// measure only: tools/probe/heightmap_probe.rs runs itself again with it to count what the re-prime changes).
fn wg_heightmaps_left_stale() -> bool {
    static STALE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *STALE.get_or_init(|| std::env::var("RANGES_WG_HEIGHTMAPS").is_ok_and(|v| v.trim() == "stale"))
}

/// The blocks of `fill_proto`.
fn fill_proto_blocks(
    (dimension, seed, flat): (&str, i64, bool),
    data: &crate::worldgen::generator::GeneratorData,
    chunk: &mut crate::worldgen::generator::ProtoChunk,
) {
    use crate::heightmap::HeightmapState;
    use crate::worldgen::generator::ProtoChunk;
    if flat || dimension != OVERWORLD {
        return;
    }
    let Some(world) = continents_world(seed) else { return };
    let registry = data.registry();
    let (Some(water), Some(air), Some(stone)) = (
        registry.default_state("minecraft:water"),
        registry.default_state("minecraft:air"),
        registry.default_state("minecraft:stone"),
    ) else {
        return;
    };
    let dirt = registry.default_state("minecraft:dirt").unwrap_or(stone);
    let pos = chunk.position();
    let (x0, z0) = (pos.x * 16, pos.z * 16);
    // the caves (continents::caves, both tiers), first: the crater and the water below still seal what lies under them
    fill_caves(&world, registry, chunk, x0, z0);
    // a volcano's crater cut block-exact (continents::peaks::crater_column): its air cleared, its floor laid and its
    // lava pool set in it, whatever the density's lattice left (review of ff087c1: the lattice had filled the island's
    // small crater over its lava's level, and left steps and spires in the inland one)
    let crater_near = [(0, 0), (15, 0), (0, 15), (15, 15), (8, 8)].iter().any(|&(dx, dz)| {
        let c = world.cached_column(x0 + dx, z0 + dz);
        c.peak == 2 && c.volcano.t < 0.35
    });
    if crater_near && let Some(lava) = registry.default_state("minecraft:lava") {
        use continents::peaks::CraterColumn;
        let (min_y, max_y) = (chunk.terrain.min_y(), chunk.terrain.min_y() + chunk.terrain.height() - 1);
        for dz in 0..16 {
            for dx in 0..16 {
                let (x, z) = (x0 + dx, z0 + dz);
                let Some(cc) = continents::peaks::crater_column(&world, x, z) else { continue };
                let (Some(top), Some(under)) = (registry.default_state(cc.top), registry.default_state(cc.under)) else {
                    continue;
                };
                let base = registry.default_state("minecraft:basalt").unwrap_or(under);
                let floor = cc.floor.clamp(min_y + CraterColumn::SEAL, max_y - 1);
                // under the floor: its blocks, and any gap the lattice or a cave left filled
                for y in floor - CraterColumn::SEAL..floor - CraterColumn::DEPTH {
                    if chunk.terrain.block(x, y, z) == air {
                        let _ = chunk.terrain.set_block_worldgen(x, y, z, base);
                    }
                }
                for y in floor - CraterColumn::DEPTH..floor {
                    let _ = chunk.terrain.set_block_worldgen(x, y, z, under);
                }
                let _ = chunk.terrain.set_block_worldgen(x, floor, z, top);
                let mut y = floor + 1;
                if let Some(lt) = cc.lava_top {
                    while y <= lt.min(max_y) {
                        let _ = chunk.terrain.set_block_worldgen(x, y, z, lava);
                        y += 1;
                    }
                }
                while y <= cc.clear_to.min(max_y) {
                    let _ = chunk.terrain.set_block_worldgen(x, y, z, air);
                    y += 1;
                }
            }
        }
    }
    // the map round the chunk (a ring NEAR_WATER wider): each column and its water
    const R: usize = NEAR_WATER;
    const N: usize = 16 + 2 * R;
    let mut cols = Vec::with_capacity(N * N);
    let mut any = false;
    for j in 0..N {
        for i in 0..N {
            let c = world.cached_column(x0 + i as i32 - R as i32, z0 + j as i32 - R as i32);
            let span = water_span(&c);
            any |= span.is_some() || c.to_sea < COAST || c.ground < 63.0;
            cols.push((c, span));
        }
    }
    if !any {
        return;
    }
    let at = |i: usize, j: usize| &cols[j * N + i];
    // the sea: no stream's or pond's water, the ground under the sea's level
    let is_sea = |c: &continents::Column| (c.water <= continents::DRY || c.water <= c.bottom) && c.ground < 63.0;
    let (min_y, max_y) = (chunk.terrain.min_y(), chunk.terrain.min_y() + chunk.terrain.height() - 1);
    for dz in 0..16 {
        for dx in 0..16 {
            let (i, j) = (dx + R, dz + R);
            let (x, z) = (x0 + dx as i32, z0 + dz as i32);
            let (c, span) = at(i, j);
            // an inner corner of a stream's water (water at one level on two sides at right angles, a stream's on
            // one of them): water too, down to the shallower bottom. A stream a block wide running on a diagonal joins
            // only at its corners on the map, and water doesn't flow across a corner (it would end there, a block
            // short of the sea or of its own next stretch)
            let span = (*span).or_else(|| {
                if c.hollow[0] < c.hollow[1] {
                    return None;
                }
                let side = |ii: usize, jj: usize| {
                    let (n, s) = at(ii, jj);
                    s.map(|s| (s, n.water > continents::DRY && n.water > n.bottom))
                };
                let lower = |a: Option<((i32, i32), bool)>, b: Option<((i32, i32), bool)>| match (a, b) {
                    (Some(a), Some(b)) => Some(if a.0.0 <= b.0.0 { a } else { b }),
                    (a, b) => a.or(b),
                };
                let across_x = lower(side(i - 1, j), side(i + 1, j));
                let across_z = lower(side(i, j - 1), side(i, j + 1));
                match (across_x, across_z) {
                    (Some(a), Some(b)) if (a.1 || b.1) && a.0.0 == b.0.0 => Some(if a.0.1 >= b.0.1 { a.0 } else { b.0 }),
                    _ => None,
                }
            });
            let sea = is_sea(c);
            let wet = span.is_some() || sea;
            // an undercut (an alcove, a sea cave) is the map's own air: left as it is
            let hollow = c.hollow[0] < c.hollow[1];
            let props = |chunk: &ProtoChunk, y: i32| chunk.terrain.block_properties(chunk.terrain.block(x, y, z));
            let solid = |chunk: &ProtoChunk, y: i32| {
                let p = props(chunk, y);
                p.blocks_motion_in_heightmap() && !p.has_fluid()
            };
            // the top of the ground as the map has it: under the water, or the map's height
            let target = span.map_or(c.ground.ceil() as i32 - 1, |(_, bottom)| bottom - 1).clamp(min_y + 1, max_y);
            let near_wet = (j - R..=j + R).any(|jj| (i - R..=i + R).any(|ii| at(ii, jj).1.is_some()));
            // a stream's water (not the sea's) within 2 blocks
            let near_stream = (j - 2..=j + 2).any(|jj| {
                (i - 2..=i + 2).any(|ii| {
                    let (n, s) = at(ii, jj);
                    s.is_some() && n.water > continents::DRY && n.water > n.bottom
                })
            });
            // a low bank right beside a stream's water (the map's within LOW_BANK of the water's surface) stands a
            // block over the water, not the two that rounding the map's height up to a whole block can give it
            let stream_beside = [(i, j - 1), (i, j + 1), (i - 1, j), (i + 1, j)]
                .into_iter()
                .filter_map(|(ii, jj)| {
                    let (n, s) = at(ii, jj);
                    s.filter(|_| n.water > continents::DRY && n.water > n.bottom).map(|(t, _)| t)
                })
                .max();
            let target = match stream_beside {
                Some(level) if !wet && c.ground < (level + 1) as f32 + LOW_BANK => target.min(level + 1),
                _ => target,
            };
            // (a natural bridge's rock is the map's own: never cut)
            let arch = near_stream && continents::arch::near(&world, x, z).is_some();
            // how many solid blocks stand over y in an unbroken run, if it ends within `most` (a wall or an arch
            // running on higher is the map's own, and left)
            let run_over = |chunk: &ProtoChunk, y: i32, most: i32| {
                let n = (1..=most + 1).take_while(|&k| y + k <= max_y && solid(chunk, y + k)).count() as i32;
                if n <= most { n } else { 0 }
            };
            // 1. the ground made up to the map's height with its own blocks: its top block on top (on dry ground),
            //    the block under that below
            if (near_wet || sea || c.to_sea < COAST) && !hollow {
                // (right beside water too: a ravine or a cave's mouth there would take the water in)
                let beside_water = (j - 1..=j + 1).any(|jj| (i - 1..=i + 1).any(|ii| at(ii, jj).1.is_some()));
                let deepest = if wet || beside_water { FILL_WET } else { FILL_DRY };
                let found = (target - deepest..=target).rev().find(|&y| y > min_y && solid(chunk, y));
                // (over a gap deeper than that under the water or beside it, a plug SEAL deep: no stream or sea runs
                // into a cave's mouth or over a shaft)
                let found = found.or_else(|| (wet || beside_water).then_some(target - SEAL).filter(|&y| y > min_y));
                if let Some(ys) = found
                    && ys < target
                {
                    let top = if solid(chunk, ys) { chunk.terrain.block(x, ys, z) } else { stone };
                    let sub = if solid(chunk, ys - 1) { chunk.terrain.block(x, ys - 1, z) } else { dirt };
                    for y in ys..target {
                        let _ = chunk.terrain.set_block_worldgen(x, y, z, sub);
                    }
                    // (under water the ground's own top block, grass and all, is no floor; ground level with the
                    // sea's surface, with no water over it, keeps it)
                    let dry_top = !wet || (span.is_none() && target >= 62);
                    let _ = chunk.terrain.set_block_worldgen(x, target, z, if dry_top { top } else { sub });
                }
            }
            // 1b. beside a stream, the lattice's ground standing over the map's (a bank several blocks over the water
            //     where the map has it level with it) cut down to the map's height, its top block kept on top
            if near_stream && !arch && !wet && !hollow && solid(chunk, target) {
                let n = run_over(chunk, target, OVERSHOOT);
                if n > 0 {
                    let top = chunk.terrain.block(x, target + n, z);
                    for y in target + 1..=target + n {
                        let _ = chunk.terrain.set_block_worldgen(x, y, z, air);
                    }
                    let _ = chunk.terrain.set_block_worldgen(x, target, z, top);
                }
            }
            // 2. the sea: water from its floor up to its level, and none of the lattice's ground over it (a ledge
            //    or a pillar of the land's blocks the map doesn't have)
            if sea && !hollow {
                for y in target + 1..=62.min(max_y) {
                    if !props(chunk, y).has_fluid() {
                        let _ = chunk.terrain.set_block_worldgen(x, y, z, water);
                    }
                }
                let mut y = 63;
                while y <= (63 + 12).min(max_y) && solid(chunk, y) {
                    let _ = chunk.terrain.set_block_worldgen(x, y, z, air);
                    y += 1;
                }
            }
            match span {
                // 3. a stream's (or the shallow sea's) water, its bed under it, air over it
                Some((top, bottom)) => {
                    let under = bottom - 1;
                    if (min_y..=max_y).contains(&under)
                        && props(chunk, under).blocks_motion_in_heightmap()
                        && let Some(name) = bed_block(c.bed)
                        && let Some(state) = registry.default_state(name)
                    {
                        let _ = chunk.terrain.set_block_worldgen(x, under, z, state);
                    }
                    let mut top_placed = false;
                    for y in (bottom.max(min_y)..=top.min(max_y)).rev() {
                        if chunk.terrain.set_block_worldgen(x, y, z, water).is_ok() {
                            top_placed |= y == top;
                        }
                    }
                    // over it: CLEAR_OVER blocks, and the rest of the lattice's ground standing in an unbroken run over
                    // the water (with the surface's bed cover on top, it would stand as a slab over the water)
                    let over = if sea || arch { 0 } else { run_over(chunk, top, OVERSHOOT) };
                    for y in top + 1..=(top + CLEAR_OVER.max(over)).min(max_y) {
                        let state = props(chunk, y);
                        if !state.is_air() && !state.has_fluid() {
                            let _ = chunk.terrain.set_block_worldgen(x, y, z, air);
                        }
                    }
                    let near = [at(i, j - 1).1, at(i, j + 1).1, at(i - 1, j).1, at(i + 1, j).1];
                    let lower = |s: Option<(i32, i32)>| s.is_none_or(|(t, _)| t < top);
                    if top_placed && near.into_iter().any(lower) {
                        chunk.terrain.mark_postprocessing(x, top, z);
                    }
                }
                // 4. dry ground beside a stream: up to the highest water beside it, where it's still a block or two
                //    under (step 1 made it up to the map's height; this evens out what the map itself leaves)
                None => {
                    let near = [at(i, j - 1).1, at(i, j + 1).1, at(i - 1, j).1, at(i + 1, j).1];
                    // (never the sea's: a stream's water beside it is the stream's own business, the sea stays at
                    // its level)
                    if let Some(level) = near.iter().flatten().map(|&(t, _)| t).max()
                        && !hollow
                        && !sea
                    {
                        let mut y = level.min(max_y);
                        while y >= (level - BANK_FILL).max(min_y) {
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
                    }
                }
            }
            // 5. under the water, SEAL solid blocks under its floor (no cave opening under it)
            if wet && !hollow {
                let floor_top = span.map_or(62, |(_, bottom)| bottom - 1).min(max_y);
                if let Some(f) = (floor_top - FILL_WET..=floor_top).rev().find(|&y| y > min_y && solid(chunk, y)) {
                    for y in (f - SEAL).max(min_y + 1)..f {
                        if !solid(chunk, y) && !props(chunk, y).has_fluid() {
                            let _ = chunk.terrain.set_block_worldgen(x, y, z, stone);
                        }
                    }
                    // 6. the caves under the sea flooded, as vanilla's aquifers flood them under deep sea
                    if sea {
                        for y in min_y + 1..f - SEAL {
                            if props(chunk, y).is_air() {
                                let _ = chunk.terrain.set_block_worldgen(x, y, z, water);
                            }
                        }
                    }
                }
            }
            // 7. beside the sea, the dry caves under the sea's level walled off (so the flooded caves don't pour
            //    into them); a sea cave's floor under the sea's level takes the sea's water
            if !sea && (j - 1..=j + 1).any(|jj| (i - 1..=i + 1).any(|ii| is_sea(&at(ii, jj).0))) {
                for y in min_y + 1..=62.min(max_y) {
                    if props(chunk, y).is_air() {
                        let into_hollow = hollow && (y as f32) >= c.hollow[0].floor() && (y as f32) < c.hollow[1];
                        let _ = chunk.terrain.set_block_worldgen(x, y, z, if into_hollow { water } else { stone });
                    }
                }
            }
        }
    }
}

/// The block of a stream's bed (`Column::bed`), None for the ground's own (bare rock, or none given).
/// The caves' blocks in a chunk (continents::caves::fill_chunk), through the chunk's own blocks, with the structures
/// reaching into it kept out.
fn fill_caves(
    world: &Arc<World>,
    registry: &crate::registry::BlockRegistry,
    chunk: &mut crate::worldgen::generator::ProtoChunk,
    x0: i32,
    z0: i32,
) {
    use std::collections::HashMap;
    // the structures' whole boxes, which no cave cuts into; and for the deep rivers' water only the pieces' own boxes (a
    // start's box takes in all its pieces: a mineshaft's is some 150 blocks across, and a river under it lost all its
    // water there), those that come within the caves' margins of the chunk
    let boxes: Vec<([i32; 3], [i32; 3])> = chunk.structures().into_iter().map(|(_, _, a, b)| (a, b)).collect();
    let near = |b: &crate::worldgen::structure::BoundingBox| {
        let m = 8;
        b.max[0] >= x0 - m && b.min[0] <= x0 + 15 + m && b.max[2] >= z0 - m && b.min[2] <= z0 + 15 + m
    };
    let pieces: Vec<([i32; 3], [i32; 3])> = chunk
        .structure_starts
        .iter()
        .flat_map(|s| s.pieces.iter().map(|p| p.bounding_box()))
        .filter(|b| near(b))
        .map(|b| (b.min, b.max))
        .collect();
    let (min_y, max_y) = (chunk.terrain.min_y(), chunk.terrain.min_y() + chunk.terrain.height() - 1);
    let chunk = RefCell::new(chunk);
    let mut cells: HashMap<crate::registry::BlockStateId, continents::caves::Cell> = HashMap::new();
    let mut look = |[x, y, z]: [i32; 3]| {
        let id = chunk.borrow().terrain.block(x, y, z);
        *cells.entry(id).or_insert_with(|| continents::caves::cell(registry.state(id).map_or("", |s| s.name.as_str())))
    };
    let mut ids: HashMap<&'static str, Option<crate::registry::BlockStateId>> = HashMap::new();
    let mut set = |[x, y, z]: [i32; 3], d: &'static str| {
        let id = *ids.entry(d).or_insert_with(|| {
            let (n, props) = d.split_once('[').map_or((d, ""), |(n, r)| (n, r.trim_end_matches(']')));
            if props.is_empty() {
                return registry.default_state(n);
            }
            let properties: crate::chunk::BlockProperties = props
                .split(',')
                .filter_map(|kv| kv.split_once('='))
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            registry.resolve(&crate::chunk::BlockState { name: n.to_string(), properties }).ok()
        });
        if let Some(id) = id {
            let _ = chunk.borrow_mut().terrain.set_block_worldgen(x, y, z, id);
        }
    };
    let mut pour = |[x, y, z]: [i32; 3]| chunk.borrow_mut().terrain.mark_postprocessing(x, y, z);
    let mut c = continents::caves::Chunk {
        x0,
        z0,
        min_y,
        max_y,
        look: &mut look,
        set: &mut set,
        pour: &mut pour,
        boxes: &boxes,
    };
    continents::caves::deep::with_pieces(pieces, || continents::caves::fill_chunk(world, &mut c));
}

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
        // vanilla's factor, but at least the map's calm by the water and on the low coast: there vanilla's 3D noise
        // (which moves the ground by about its amplitude over the factor) would otherwise lift or sink the ground by
        // several blocks, closing mouths and dropping banks under the streams' water
        "factor" => json!({"type": "minecraft:max", "right": field("calm"),
            "left": serde_json::from_str::<Value>(&rename(&vanilla(&format!("{VANILLA}factor"))?)).ok()?}),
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
            // the big caves' switch read through the map's cover: under the near-surface regime within COVER blocks
            // of the map's ground, whatever the factor
            let mut covered = 0;
            walk(&mut d, &mut |o| {
                if o.get("type").and_then(Value::as_str) == Some("minecraft:range_choice")
                    && o.get("input").and_then(Value::as_str).is_some_and(|i| i.ends_with("/sloped_cheese"))
                {
                    let input = o["input"].clone();
                    o.insert("input".into(), json!({"type": "minecraft:min", "left": input, "right": field("cover")}));
                    if let Some(near) = o.get("when_in_range").cloned() {
                        o.insert("when_in_range".into(), json!({"type": "minecraft:add", "left": near, "right": field("throat")}));
                    }
                    covered += 1;
                }
            });
            if covered == 0 {
                log::warn!("Ranges: vanilla's final density has no sloped_cheese switch; caves may open by the water");
            }
            // vanilla's noodle caves (outside the switch): floored by the map's solid, so none in a volcano's cone
            let noodle = format!("{PREFIX}caves/noodle");
            let mut floored = 0;
            let solid = field("solid");
            walk(&mut d, &mut |o| {
                // (not the floor just made: walk goes on into it)
                if o.get("right") == Some(&solid) {
                    return;
                }
                for v in o.values_mut() {
                    if v.as_str() == Some(noodle.as_str()) {
                        *v = json!({"type": "minecraft:max", "left": noodle.clone(), "right": field("solid")});
                        floored += 1;
                    }
                }
            });
            if floored == 0 {
                log::warn!("Ranges: vanilla's final density has no noodle caves to floor");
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
    /// A floor for vanilla's factor: high by the water and on the low coast, 0 elsewhere.
    Calm,
    /// The depth under the map's ground on `sloped_cheese`'s scale: 1.5625 (the caves' switch) COVER blocks down.
    Cover,
    /// The throat of the cave entrances (THROAT): 0 over the map's ground and COVER blocks under it.
    Throat,
    /// A floor under vanilla's noodle caves: past them (no effect) but in a volcano, where it rises over them
    /// (continents::caves::upper::volcano_solid).
    Solid,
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
            "calm" => Self::Calm,
            "cover" => Self::Cover,
            "throat" => Self::Throat,
            "solid" => Self::Solid,
            _ => return None,
        })
    }
    /// The coordinates it depends on (x 1, y 2, z 4).
    fn axes(self) -> u8 {
        match self {
            // the temperature carries Ranges' own biome's code near the surface (continents::ecology)
            Self::Arch | Self::Opening | Self::Temperature | Self::Cover | Self::Throat => 0b111,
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
            Self::Temperature => (-1.0, 8.0),
            Self::Calm => (0.0, CALM.0),
            Self::Cover => (-8.0, 8.0),
            Self::Throat => (0.0, (THROAT + THROAT_FLAT.0 + VOLCANO_THROAT) as f32),
            Self::Solid => (-1.5, 0.5),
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
    fn column_value(self, c: continents::Column, y: i32) -> f32 {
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
            Field::Calm => {
                let near_water = 1.0 - continents::smooth(CALM.1, CALM.2, f64::from(c.to_water));
                let low_coast = 1.0 - continents::smooth(CALM.3, CALM.4, f64::from(c.ground));
                (CALM.0 as f64 * near_water.max(low_coast)) as f32
            }
            Field::Cover => {
                // (in a volcano the cover reaches down to y 0: no big cave in the cone, faded over its foot)
                let w = continents::caves::upper::volcano_solid(&c);
                let cover = COVER + w * (f64::from(c.ground) - COVER).max(0.0);
                ((f64::from(c.ground) - (f64::from(y) + 0.5)) * (1.5625 / cover)).clamp(-8.0, 8.0) as f32
            }
            Field::Throat => {
                let d = f64::from(c.ground) - (f64::from(y) + 0.5);
                if d <= 2.0 {
                    return 0.0;
                }
                // (in a volcano the entrances are shut too, down to y 0)
                let w = continents::caves::upper::volcano_solid(&c);
                let shut = w * VOLCANO_THROAT * ((d - 2.0) / 2.0).min(1.0) * continents::smooth(-8.0, 0.0, f64::from(y));
                if d >= COVER {
                    return shut as f32;
                }
                let room = continents::smooth(THROAT_FADE.0, THROAT_FADE.1, f64::from(c.to_water));
                let flat = 1.0 - continents::smooth(THROAT_FLAT.1.0, THROAT_FLAT.1.1, f64::from(c.slope));
                ((THROAT + THROAT_FLAT.0 * flat) * ((d - 2.0) / 2.0).min(1.0) * (1.0 - d / COVER) * room + shut) as f32
            }
            Field::Solid => {
                let w = continents::caves::upper::volcano_solid(&c);
                (2.0 * w - 1.5) as f32
            }
            Field::Arch | Field::Opening => unreachable!("arch fields use site geometry"),
        }
    }
}

/// The undercut in a column (carve.rs) as a density: negative (air) in it.
fn hollow_value(c: &continents::Column, y: i32) -> f32 {
    let [lo, hi] = c.hollow;
    if lo >= hi {
        return 64.0;
    }
    let y = y as f32 + 0.5;
    ((lo - y).max(y - hi) / 8.0).clamp(-64.0, 64.0)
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
            Field::Arch => arch_value(self.field, continents::arch::near(world, x, z), x, y, z),
            Field::Opening => arch_value(self.field, continents::arch::near(world, x, z), x, y, z)
                .min(hollow_value(&world.cached_column(x, z), y)),
            Field::Temperature if proof_on() => {
                let c = world.cached_column(x, z);
                let value = continents::ecology::temperature_field(world, x, z, &c, y);
                // (the cave biomes only in their bands, under the surface biome's reach)
                if y as f32 >= c.ground - continents::ecology::SURFACE_DEPTH {
                    return Ok(value);
                }
                cave_code(&c, &continents::caves::biome::bands(world, x, z, &c), y, value)
            }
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
                    // (the opening: an arch's hole and the column's undercut)
                    let column = (self.field == Field::Opening).then(|| world.cached_column(x, z));
                    let hollow = column.is_some_and(|c| c.hollow[0] < c.hollow[1]);
                    if arch.is_none() && !hollow {
                        out.fill(arch_value(self.field, None, x, 0, z));
                    } else {
                        for (iy, value) in out.iter_mut().enumerate() {
                            let y = volume.block(Axis::Y, iy).unwrap();
                            let mut v = arch_value(self.field, arch, x, y, z);
                            if let Some(c) = &column {
                                v = v.min(hollow_value(c, y));
                            }
                            *value = v;
                        }
                    }
                }
                Field::Temperature if proof_on() => {
                    // the palette's choice once a column, then the code near the surface, the temperature below
                    let c = world.cached_column(x, z);
                    let chosen = continents::ecology::surface(world, x, z, &c);
                    let low = volume.block(Axis::Y, 0).unwrap();
                    let bands = if low as f32 <= c.ground - continents::ecology::SURFACE_DEPTH {
                        continents::caves::biome::bands(world, x, z, &c)
                    } else {
                        continents::caves::biome::Bands::default()
                    };
                    for (iy, value) in out.iter_mut().enumerate() {
                        let y = volume.block(Axis::Y, iy).unwrap();
                        *value = cave_code(&c, &bands, y, continents::ecology::field_value(&c, chosen, y));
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
