fn ranges_water_proto(
    value: Result<ProtoChunk, GeneratorError>,
    worker: &GeneratorWorker,
) -> Result<ProtoChunk, GeneratorError> {
    let mut value = value;
    if let Ok(chunk) = &mut value {
        let pipeline = &*worker.pipeline;
        crate::worldgen::ranges_terrain::fill_proto(pipeline.native_context(), pipeline.data(), chunk);
    }
    value
}
