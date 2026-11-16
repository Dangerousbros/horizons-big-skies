fn ranges_biome_trees(data: &GeneratorData, id: BiomeId) -> core::ops::ControlFlow<&str> {
    use core::ops::ControlFlow;
    let (Some(name), Some(vanilla)) = (data.biome_names().get(id.0 as usize), data.biome_json.get(id.0 as usize))
    else {
        return ControlFlow::Continue(());
    };
    match crate::worldgen::ranges_terrain::continents_biome(name, vanilla) {
        Some(ours) => ControlFlow::Break(ours),
        None => ControlFlow::Continue(()),
    }
}
