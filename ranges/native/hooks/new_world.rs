fn ranges_new_world(value: Tag, options: &WorldGen, dir: &Path) -> Tag {
    if !matches!(options.preset, WorldPreset::Normal) {
        return value;
    }
    // (only the Default type: Superflat, Large Biomes, Amplified and Single Biome above stay vanilla's)
    let _ = dir;
    if !horizon_world::worldgen::ranges_terrain::new_worlds_continents() {
        return value;
    }
    Tag::compound([
        ("type", string("minecraft:overworld")),
        (
            "generator",
            Tag::compound([
                ("type", string("minecraft:noise")),
                ("settings", string(horizon_world::worldgen::ranges_terrain::SETTINGS)),
                (
                    "biome_source",
                    Tag::compound([
                        ("type", string("minecraft:multi_noise")),
                        ("preset", string("minecraft:overworld")),
                    ]),
                ),
            ]),
        ),
    ])
}
