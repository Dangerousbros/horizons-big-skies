fn ranges_far_trees(vegetation: &Vegetation, x: i32, z: i32) -> core::ops::ControlFlow<()> {
    use core::ops::ControlFlow;
    // a Continents world's trees stand in its groves: none drawn outside them (ecology::far_trees)
    match horizon_world::worldgen::ranges_terrain::far_trees(vegetation.seed as i64, x, z) {
        Some(false) => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    }
}
