fn ranges_decode(loader: &mut Loader, raw: &RawValue) -> core::ops::ControlFlow<Result<FunctionId, DecodeError>> {
    use core::ops::ControlFlow;
    match crate::worldgen::ranges_terrain::decode(raw.get()) {
        None => ControlFlow::Continue(()),
        Some(Err(e)) => ControlFlow::Break(Err(DecodeError::Registry(e))),
        Some(Ok((sampler, range, axes))) => ControlFlow::Break(loader.graph.bind(sampler, range, axes).map_err(Into::into)),
    }
}
