fn ranges_bundle(bundle: &str, value: BTreeMap<String, String>) -> BTreeMap<String, String> {
    crate::worldgen::ranges_terrain::bundle(bundle, value)
}
