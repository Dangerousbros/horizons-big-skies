fn ranges_feature_terrain(
    world: &mut World<'_>,
    position: [i32; 3],
    feature: FeatureIdentity,
) -> core::ops::ControlFlow<Result<bool, PlacementQueryError>> {
    use core::ops::ControlFlow;
    // only Ranges' own placed features have rules (and only Ranges' biomes name them)
    let Some(name) = world.decoration.names.get(feature.0 as usize) else {
        return ControlFlow::Continue(());
    };
    if !name.starts_with("ranges:") {
        // vanilla's own trees, fallen logs and land plants kept out of a Continents world's streams
        if let Ok(seed) = world.world_seed()
            && crate::worldgen::ranges_terrain::vanilla_feature_in_water(name, seed, position)
        {
            return ControlFlow::Break(Ok(false));
        }
        return ControlFlow::Continue(());
    }
    let Ok(seed) = world.world_seed() else {
        return ControlFlow::Continue(());
    };
    match crate::worldgen::ranges_terrain::feature_allowed(name, seed, position) {
        // the rule fails: no biome check
        Some(false) => ControlFlow::Break(Ok(false)),
        // a tree species (continents::species): its placed feature is a no_op; Ranges builds the tree here, in vanilla
        // blocks, through the world's own set_block (a tree's usual flags), and the no_op is skipped
        Some(true) if horizon_core::ranges_continents::species::is_species(name) => {
            let name = name.to_string();
            let decoration = world.decoration;
            let registry = decoration.bindings.registry();
            let plan = {
                let mut look = |p: [i32; 3]| match world.block(p) {
                    Ok(id) => crate::worldgen::ranges_terrain::species_cell(registry.state(id).map_or("", |s| s.name.as_str())),
                    Err(_) => horizon_core::ranges_continents::species::Cell::Other,
                };
                crate::worldgen::ranges_terrain::species_plan(&name, seed, position, &mut look)
            };
            if let Some(plan) = plan {
                let mut ids: std::collections::HashMap<&'static str, Option<crate::registry::BlockStateId>> =
                    std::collections::HashMap::new();
                for (p, d) in plan {
                    let id = *ids.entry(d).or_insert_with(|| {
                        let (n, props) = d.split_once('[').map_or((d, ""), |(n, r)| (n, r.trim_end_matches(']')));
                        let properties: crate::chunk::BlockProperties = props
                            .split(',')
                            .filter_map(|kv| kv.split_once('='))
                            .map(|(k, v)| (k.to_string(), v.to_string()))
                            .collect();
                        registry.resolve(&crate::chunk::BlockState { name: n.to_string(), properties }).ok()
                    });
                    if let Some(id) = id {
                        let _ = world.set_block(p, id, 19);
                    }
                }
            }
            ControlFlow::Break(Ok(false))
        }
        // a tree library form's rule has read the palette's biome at the block itself (continents::ecology
        // `tree_chance`): it decides, rather than the biome lattice's coarser cell
        Some(true) if (name.starts_with("ranges:tree/") || name.starts_with("ranges:plant/") || name.starts_with("ranges:rock/")) => ControlFlow::Break(Ok(true)),
        // no rule, or it holds: the biome check decides
        _ => ControlFlow::Continue(()),
    }
}
