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
    // no tree within 12 blocks of a geothermal patch (its crown would hang over the patch's ground)
    if let Ok(seed) = world.world_seed()
        && crate::worldgen::ranges_terrain::geothermal_blocks_tree(name, seed, position)
    {
        return ControlFlow::Break(Ok(false));
    }
    if !name.starts_with("ranges:") {
        // no pools of potent sulfur (a gameplay block) in a Continents world's sulfur caves: their sulfur stone and
        // spikes only (docs/caves-upper.md 3.7)
        if name == "minecraft:sulfur_pool"
            && let Ok(seed) = world.world_seed()
            && crate::worldgen::ranges_terrain::is_continents(seed)
        {
            return ControlFlow::Break(Ok(false));
        }
        // vanilla's springs and lava: none of its lava under the sky, few springs out of the cliffs (by the sky's height
        // about the spring: the WORLD_SURFACE_WG heightmap)
        if (name.contains("spring_") || name.contains("lake_lava"))
            && let Ok(seed) = world.world_seed()
        {
            let name = name.to_string();
            let mut surface = |x: i32, z: i32| world.height(HeightmapType::WorldSurfaceWg, x, z).unwrap_or(i32::MAX);
            if let Some(ok) = crate::worldgen::ranges_terrain::vanilla_fluid_allowed(&name, seed, position, &mut surface) {
                return if ok { ControlFlow::Continue(()) } else { ControlFlow::Break(Ok(false)) };
            }
            return ControlFlow::Continue(());
        }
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
    // the small-scale detail (continents::detail): a no_op once a chunk; Ranges builds its blocks in the chunk here
    if name == crate::worldgen::ranges_terrain::DETAIL {
        let decoration = world.decoration;
        let registry = decoration.bindings.registry();
        let plan = {
            let mut look = |p: [i32; 3]| match world.block(p) {
                Ok(id) => crate::worldgen::ranges_terrain::species_cell(registry.state(id).map_or("", |s| s.name.as_str())),
                Err(_) => horizon_core::ranges_continents::species::Cell::Other,
            };
            crate::worldgen::ranges_terrain::detail_plan(seed, position, &mut look)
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
                    let _ = world.set_block(p, id, 2);
                }
            }
        }
        return ControlFlow::Break(Ok(false));
    }
    // the caves' decoration (continents::caves): a no_op once a chunk; Ranges sets its blocks in the chunk here
    if name == crate::worldgen::ranges_terrain::CAVES {
        let decoration = world.decoration;
        let registry = decoration.bindings.registry();
        let plan = {
            let mut look = |p: [i32; 3]| match world.block(p) {
                Ok(id) => crate::worldgen::ranges_terrain::caves_cell(registry.state(id).map_or("", |s| s.name.as_str())),
                Err(_) => horizon_core::ranges_continents::caves::Cell::Other,
            };
            crate::worldgen::ranges_terrain::caves_plan(seed, position, &mut look)
        };
        // (nothing set in a structure's box: as the fill, which keeps out of them too)
        let starts = world.starts.clone();
        let plan = plan.map(|v| v.into_iter().filter(|(p, _)| !starts.iter().any(|s| s.bounding_box.is_inside(*p))).collect::<Vec<_>>());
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
                    let _ = world.set_block(p, id, 2);
                }
            }
        }
        return ControlFlow::Break(Ok(false));
    }
    // a geothermal patch (continents::geothermal): its placed feature is a no_op once a chunk; Ranges builds the
    // patch's blocks in the chunk here, with sulfur in it where sulfur caves lie under the chunk
    if name == crate::worldgen::ranges_terrain::GEOTHERMAL {
        let (cx, cz) = ((position[0] & !15) + 8, (position[2] & !15) + 8);
        let sulfur = (-48..=32).step_by(16).any(|y| {
            world
                .biome_identity([cx, y, cz])
                .ok()
                .and_then(|b| world.biome_names.get(b.0 as usize))
                .is_some_and(|n| &**n == "minecraft:sulfur_caves")
        });
        let decoration = world.decoration;
        let registry = decoration.bindings.registry();
        let plan = {
            let mut look = |p: [i32; 3]| match world.block(p) {
                Ok(id) => crate::worldgen::ranges_terrain::species_cell(registry.state(id).map_or("", |s| s.name.as_str())),
                Err(_) => horizon_core::ranges_continents::species::Cell::Other,
            };
            crate::worldgen::ranges_terrain::geothermal_plan(seed, position, sulfur, &mut look)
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
                    let _ = world.set_block(p, id, 2);
                }
            }
        }
        return ControlFlow::Break(Ok(false));
    }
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
