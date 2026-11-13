fn ranges_noise(stack: &NoiseStack, x: f64, y: f64, z: f64) -> core::ops::ControlFlow<f32> {
    use core::ops::ControlFlow;
    match stack.layers.first() {
        Some(layer) if layer.amplitude > crate::ranges_continents::surface::MARK_FLOOR => {
            let id = crate::ranges_continents::surface::field_id(layer.frequency);
            ControlFlow::Break(crate::ranges_continents::surface::field(id, x, y, z))
        }
        _ => ControlFlow::Continue(()),
    }
}
