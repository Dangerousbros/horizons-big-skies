fn rivers_flow_neighbour(
    value: Result<FluidState, Infallible>,
    view: &FlowView<'_>,
    p: horizon_core::position::BlockPos,
) -> Result<FluidState, Infallible> {
    let n = match value {
        Ok(n) => n,
    };
    Ok(crate::rivers_flow::neighbour(p, n, |c| view.info[view.id(c) as usize].fluid))
}
