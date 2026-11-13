fn ranges_decoration(
    data: &Arc<GeneratorData>,
    source_json: &str,
    source: &ResolvedBiomeSource,
) -> core::ops::ControlFlow<Result<Option<Arc<super::generator_decoration::Decoration>>, GeneratorError>> {
    use core::ops::ControlFlow;
    const TAG: &str = "#ranges:continents";
    if !crate::worldgen::ranges_terrain::building() || source_json.ends_with(TAG) {
        return ControlFlow::Continue(());
    }
    ControlFlow::Break(data.decoration_for(&format!("{source_json}{TAG}"), source))
}
