fn ranges_far_generator(value: Option<&'static Value>, seed: i64, dimension: &str) -> Option<&'static Value> {
    // A Continents world's overworld built with no saved stem (the far decoration's own generator): built from the
    // world's saved stem, as the world's own generator was. Worlds are told apart by seed (the same-seed caveat in
    // terrain::is_continents).
    value.or_else(|| crate::worldgen::ranges_terrain::saved_stem(seed, dimension))
}
