fn ranges_decoration(
    data: &Arc<GeneratorData>,
    source_json: &str,
    source: &ResolvedBiomeSource,
) -> core::ops::ControlFlow<Result<Option<Arc<super::generator_decoration::Decoration>>, GeneratorError>> {
    use core::ops::ControlFlow;
    use crate::worldgen::ranges_terrain as ranges;
    const TAG: &str = "#ranges:continents";
    if !ranges::building() || source_json.ends_with(TAG) {
        return ControlFlow::Continue(());
    }
    // planned with the biomes as Ranges has them (their trees: ranges_terrain::continents_biome)
    ControlFlow::Break(ranges::decorating(|| data.decoration_for(&format!("{source_json}{TAG}"), source)))
}
