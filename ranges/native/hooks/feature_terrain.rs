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
        // a tree library form's rule has read the palette's biome at the block itself (continents::ecology
        // `tree_chance`): it decides, rather than the biome lattice's coarser cell
        Some(true) if (name.starts_with("ranges:tree/") || name.starts_with("ranges:plant/") || name.starts_with("ranges:rock/")) => ControlFlow::Break(Ok(true)),
        // no rule, or it holds: the biome check decides
        _ => ControlFlow::Continue(()),
    }
}
