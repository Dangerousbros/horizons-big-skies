fn ranges_biome_source(
    definition: &BiomeSourceDefinition,
    presets: &BTreeMap<String, String>,
) -> core::ops::ControlFlow<Result<ResolvedBiomeSource, BiomeSourceError>> {
    use crate::worldgen::ranges_terrain::{building, clone_of};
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
    let entries = source.parameters().entries();
    if !entries.iter().any(|(_, name)| clone_of(name).is_some()) {
        return ControlFlow::Continue(());
    }
    let swapped = entries
        .iter()
        .map(|(point, name)| (*point, clone_of(name).map_or_else(|| name.clone(), str::to_owned)))
        .collect();
    ControlFlow::Break(
        MultiNoiseBiomeSource::new(swapped).map(ResolvedBiomeSource::MultiNoise).map_err(BiomeSourceError::from),
    )
}
