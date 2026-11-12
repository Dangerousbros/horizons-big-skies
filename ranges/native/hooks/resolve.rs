fn ranges_resolve(loader: &mut Loader, name: &str) -> core::ops::ControlFlow<Result<FunctionId, DecodeError>> {
    use core::ops::ControlFlow;
    let Some((sampler, range, axes)) = crate::worldgen::ranges_terrain::replace(name) else {
        return ControlFlow::Continue(());
    };
    if let Some(id) = loader.graph.function(name) {
        return ControlFlow::Break(Ok(id));
    }
    let bound = match loader.graph.bind(sampler, range, axes) {
        Ok(id) => id,
        Err(e) => return ControlFlow::Break(Err(e.into())),
    };
    let reference = match loader.graph.register_function(name.to_owned(), bound) {
        Ok(id) => id,
        Err(e) => return ControlFlow::Break(Err(e.into())),
    };
    loader.values.insert(name.to_owned(), bound);
    ControlFlow::Break(Ok(reference))
}
