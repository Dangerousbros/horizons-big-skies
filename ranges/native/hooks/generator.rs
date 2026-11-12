fn ranges_generator(data: &Arc<GeneratorData>, seed: i64, dimension: &str, saved_stem: Option<&Value>) {
    // a data pack's own dimension wins over the saved stem, as in the constructor
    let stem = saved_stem.filter(|_| !data.dimensions.contains_key(dimension));
    crate::worldgen::ranges_terrain::begin(seed, dimension, stem);
}
