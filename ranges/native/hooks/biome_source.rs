fn ranges_biome_source(
    definition: &BiomeSourceDefinition,
    presets: &BTreeMap<String, String>,
) -> core::ops::ControlFlow<Result<ResolvedBiomeSource, BiomeSourceError>> {
    use crate::worldgen::climate::{Parameter, ParameterPoint};
    use crate::worldgen::ranges_terrain::{building, clone_of, own_biomes};
    use core::ops::ControlFlow;
    if !building() {
        return ControlFlow::Continue(());
    }
    let source = match definition {
        BiomeSourceDefinition::MultiNoise(entries) => MultiNoiseBiomeSource::new(entries.clone()),
        BiomeSourceDefinition::Preset { name, .. } => match presets.get(name) {
            Some(json) => MultiNoiseBiomeSource::from_quantized_json(json),
            None => return ControlFlow::Continue(()),
        },
        _ => return ControlFlow::Continue(()),
    };
    let Ok(source) = source else {
        return ControlFlow::Continue(());
    };
    // (vanilla's own table, kept: the caves never take a cell it gives the deep dark)
    crate::worldgen::ranges_terrain::keep_vanilla_climate(source.parameters().entries());
    // vanilla's entries, its biomes that Ranges copies swapped for the copies ("swap")...
    let mut entries: Vec<(ParameterPoint, String)> = source
        .parameters()
        .entries()
        .iter()
        .map(|(point, name)| (*point, clone_of(name).map_or_else(|| name.clone(), str::to_owned)))
        .collect();
    // ...and one entry for each of Ranges' own biomes ("rule"), at the temperature code the map reads where it chooses
    // that biome (continents::ecology): out of every vanilla entry's reach, and the nearest there
    let any = Parameter { min: -100_000, max: 100_000 };
    for (name, code) in own_biomes() {
        let at = (code * 10_000.0) as i64;
        entries.push((
            ParameterPoint { coordinates: [Parameter { min: at, max: at }, any, any, any, any, any], offset: 0 },
            name.to_owned(),
        ));
    }
    ControlFlow::Break(
        MultiNoiseBiomeSource::new(entries).map(ResolvedBiomeSource::MultiNoise).map_err(BiomeSourceError::from),
    )
}
