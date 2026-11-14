fn ranges_far_column(
    sampler: &mut VanillaLodSampler,
    x: i32,
    z: i32,
    width: i32,
    surface: &Option<SurfaceSample>,
    spans: &Vec<(i32, i32, BlockStateId)>,
) -> core::ops::ControlFlow<Column> {
    use core::ops::ControlFlow;
    use horizon_world::worldgen::ranges_terrain as ranges;
    let terrain = sampler.generator.clone();
    let context = (&*terrain.dimension, terrain.seed, terrain.is_flat());
    if !ranges::far_wet(context, x, z) {
        return ControlFlow::Continue(());
    }
    let (mut surface, mut spans) = (*surface, spans.clone());
    if !ranges::far_water(context, terrain.generator.data(), [x, z], &mut surface, &mut spans) {
        return ControlFlow::Continue(());
    }
    // made again with the water: this call's own hook finds it there and goes on
    ControlFlow::Break(sampler.preview_column(x, z, width, surface, spans))
}
